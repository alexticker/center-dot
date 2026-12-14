use super::{
    Constraints, Rect, Size,
    engine::{Child, bounded, layout},
};
use taffy::{self as t, Display, Style, prelude::length};

/// How a child occupies its slot on one axis.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Align {
    Start,
    Center,
    End,
    #[default]
    Stretch,
}

impl Align {
    pub(crate) fn minimum(self, min: f32) -> f32 {
        if self == Self::Stretch { min } else { 0. }
    }
    pub(crate) fn offset(self, free: f32) -> f32 {
        match self {
            Self::Start | Self::Stretch => 0.,
            Self::Center => free * 0.5,
            Self::End => free,
        }
    }
}

/// Distribution of remaining space on a row or column's main axis.
/// Collapsed children consume neither space nor an extra gap.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Justify {
    #[default]
    Start,
    Center,
    End,
    /// Distribute surplus between children. A single child stays at the start.
    SpaceBetween,
    /// Allocate equal surplus between children and at each end.
    SpaceEvenly,
}

#[derive(Default)]
pub(crate) struct FlowLayout {
    pub vertical: bool,
    pub gap: f32,
    pub align: Align,
    pub justify: Justify,
    pub styles: Vec<(usize, Style)>,
}

impl FlowLayout {
    pub fn arrange(
        &self,
        limits: Constraints,
        count: usize,
        nested: impl Fn(usize) -> bool,
        mut measure: impl FnMut(usize, Constraints) -> Size,
    ) -> (Size, Vec<Rect>) {
        let max = limits.max_size();
        let probe = Constraints::new(Size::default(), Size::new(max.width, 0.));
        let intrinsic = if self.vertical && max.height > 0. {
            Constraints::new(
                Size::new(self.align.minimum(limits.min_size().width), 0.),
                Size::new(max.width, f32::INFINITY),
            )
        } else {
            Constraints::new(Size::default(), max)
        };
        let ordinary = Style {
            min_size: length(0.),
            flex_shrink: if self.vertical { 0. } else { 1. },
            ..Style::default()
        };
        let collapsed = Style {
            display: Display::None,
            ..Style::default()
        };
        let mut styles = self.styles.iter().peekable();
        let mut visible = 0usize;
        let children = (0..count)
            .map(|i| {
                if let Some((_, style)) = styles.next_if(|(index, _)| *index == i) {
                    visible += usize::from(!style.position.is_out_of_flow());
                    return Child::styled(style);
                }
                // Width probes stop recursive height calculations at every
                // tentative width of a nested shrinking row.
                let defer = !self.vertical && count > 1 && max.width.is_finite() && nested(i);
                let size = measure(i, if defer { probe } else { intrinsic });
                let hidden = if self.vertical && max.height > 0. {
                    size.height == 0.
                } else {
                    size.width == 0.
                };
                visible += usize::from(!hidden);
                Child::intrinsic(if hidden { &collapsed } else { &ordinary }, size, defer)
            })
            .collect();
        let gap = if self.vertical {
            self.gap
        } else {
            self.gap
                .min(max.width / visible.saturating_sub(1).max(1) as f32)
        };
        let style = Style {
            flex_direction: if self.vertical {
                t::FlexDirection::Column
            } else {
                t::FlexDirection::Row
            },
            gap: length(gap),
            align_items: match self.align {
                Align::Start => t::AlignItems::START,
                Align::Center => t::AlignItems::CENTER,
                Align::End => t::AlignItems::END,
                Align::Stretch => t::AlignItems::STRETCH,
            },
            justify_content: match self.justify {
                Justify::Start => t::JustifyContent::START,
                Justify::End => t::JustifyContent::END,
                Justify::Center => t::JustifyContent::CENTER,
                Justify::SpaceBetween => t::JustifyContent::SPACE_BETWEEN,
                Justify::SpaceEvenly => t::JustifyContent::SPACE_EVENLY,
            },
            ..bounded(limits)
        };
        layout(limits, &style, children, &mut measure)
    }
}
