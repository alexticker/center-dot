use super::{
    Constraints, Rect, Size,
    engine::{Child, bounded, layout},
};
use taffy::{self as t, Style, prelude::length};

/// Lay out children from left to right and break before a child that would
/// exceed the available width. Each row is as tall as its tallest child.
/// Measure wrapping labels against the available width before calling this.
/// The returned rectangles are relative to the container's top-left corner.
pub fn wrap(limits: Constraints, gap: Size, children: &[Size]) -> (Size, Vec<Rect>) {
    let max = limits.max_size();
    let style = Style {
        flex_wrap: t::FlexWrap::Wrap,
        align_items: t::AlignItems::START,
        align_content: t::AlignContent::START,
        gap: t::Size {
            width: length(gap.width),
            height: length(gap.height),
        },
        ..bounded(limits)
    };
    let item = Style {
        flex_shrink: 0.,
        min_size: length(0.),
        ..Style::default()
    };
    let items = children
        .iter()
        .map(|size| {
            Child::intrinsic(
                &item,
                Size::new(size.width.min(max.width), size.height),
                false,
            )
        })
        .collect();
    let (size, mut cells) = layout(limits, &style, items, &mut |i, c| c.constrain(children[i]));
    for cell in &mut cells {
        cell.top = cell.top.min(max.height);
        cell.bottom = cell.bottom.min(max.height);
    }
    (size, cells)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flow_fits_exactly_then_breaks_and_clips_the_final_line() {
        let children = [
            Size::new(33., 20.),
            Size::new(63., 12.),
            Size::new(150., 36.),
        ];
        let (size, cells) = wrap(
            Constraints::new(Size::default(), Size::new(100., 42.)),
            Size::new(4., 6.),
            &children,
        );
        assert_eq!(size, Size::new(100., 42.));
        assert_eq!(cells[1], children[1].at(37., 0.));
        assert_eq!(cells[2], Size::new(100., 16.).at(0., 26.));
    }
}
