//! A panel is a one-level Taffy tree. Its direct children are measured by the
//! retained element tree, which owns identity, caching and coordinate transforms.
//! No parallel TaffyTree, persistent node map or device-pixel rounding is needed.
use super::{Constraints, Rect, Size};
use taffy::{
    self as t, AvailableSpace, Display, LayoutInput, LayoutOutput, NodeId, RunMode, Style,
    prelude::length,
};

pub(super) fn bounded(limits: Constraints) -> Style {
    let min = limits.min_size();
    let max = limits.max_size();
    let dimension = |value: f32| {
        if value.is_finite() {
            length(value)
        } else {
            t::LengthPercentageAuto::auto()
        }
    };
    Style {
        min_size: t::Size {
            width: dimension(min.width),
            height: dimension(min.height),
        },
        max_size: t::Size {
            width: dimension(max.width),
            height: dimension(max.height),
        },
        ..Style::default()
    }
}

pub(crate) fn arrange_taffy(
    limits: Constraints,
    style: &Style,
    items: &[Style],
    mut measure: impl FnMut(usize, Constraints) -> Size,
) -> (Size, Vec<Rect>) {
    layout(
        limits,
        style,
        items.iter().map(Child::styled).collect(),
        &mut measure,
    )
}

pub(super) struct Child<'a> {
    style: &'a Style,
    measurement: Measurement,
}

enum Measurement {
    Intrinsic { size: Size, defer: bool },
    // A loose CSS container may need a second pass after hitting the
    // available width. Avoid recursively repeating intrinsic probes.
    Styled { last: Option<(Constraints, Size)> },
}

impl<'a> Child<'a> {
    pub(super) fn intrinsic(style: &'a Style, size: Size, defer: bool) -> Self {
        Self {
            style,
            measurement: Measurement::Intrinsic { size, defer },
        }
    }
    pub(super) fn styled(style: &'a Style) -> Self {
        Self {
            style,
            measurement: Measurement::Styled { last: None },
        }
    }
}

struct Panel<'a> {
    style: &'a Style,
    children: Vec<Child<'a>>,
    slots: Vec<Rect>,
    measure: &'a mut dyn FnMut(usize, Constraints) -> Size,
    max: Size,
}

pub(super) fn layout(
    limits: Constraints,
    style: &Style,
    children: Vec<Child<'_>>,
    measure: &mut dyn FnMut(usize, Constraints) -> Size,
) -> (Size, Vec<Rect>) {
    let slots = vec![Rect::default(); children.len()];
    let root = NodeId::from(children.len());
    let min = limits.min_size();
    let max = limits.max_size();
    let parent = t::Size {
        width: max.width.is_finite().then_some(max.width),
        height: max.height.is_finite().then_some(max.height),
    };
    let mut panel = Panel {
        style,
        children,
        slots,
        measure,
        max,
    };
    let mut inputs = LayoutInput {
        run_mode: RunMode::PerformLayout,
        known_dimensions: t::Size {
            width: (min.width == max.width).then_some(max.width),
            height: (min.height == max.height).then_some(max.height),
        },
        parent_size: parent,
        available_space: parent
            .map(|value| value.map_or(AvailableSpace::MaxContent, AvailableSpace::Definite)),
        ..LayoutInput::HIDDEN
    };
    let compute = |panel: &mut Panel<'_>, inputs| {
        if style.display == Display::Grid {
            t::compute_grid_layout(panel, root, inputs)
        } else {
            t::compute_flexbox_layout(panel, root, inputs)
        }
    };
    let mut result = compute(&mut panel, inputs);
    let width = result.size.width.clamp(min.width, max.width);
    if width != result.size.width {
        inputs.known_dimensions.width = Some(width);
        result = compute(&mut panel, inputs);
    }
    let height = result.size.height.clamp(min.height, max.height);
    if height != result.size.height {
        inputs.known_dimensions.height = Some(height);
        result = compute(&mut panel, inputs);
    }
    // Each Mica panel is the containing block for its direct child slots,
    // including overlays. There is no CSS ancestor outside this panel.
    if !result.oof_candidates.is_empty()
        && let Some(area) = result.oof_positioning_area
    {
        t::compute_oof_layout_for_area(
            &mut panel,
            root,
            result.oof_candidates.as_slice(),
            area,
            style.direction,
            t::ContainingBlockClaims::ALL,
        );
    }
    (Size::new(width, height), panel.slots)
}

impl t::TraversePartialTree for Panel<'_> {
    type ChildIter<'a>
        = std::iter::Map<std::ops::Range<usize>, fn(usize) -> NodeId>
    where
        Self: 'a;
    fn child_ids(&self, parent: NodeId) -> Self::ChildIter<'_> {
        (0..self.child_count(parent)).map(NodeId::from)
    }
    fn child_count(&self, parent: NodeId) -> usize {
        if usize::from(parent) == self.children.len() {
            self.children.len()
        } else {
            0
        }
    }
    fn get_child_id(&self, _: NodeId, index: usize) -> NodeId {
        index.into()
    }
}

impl t::LayoutPartialTree for Panel<'_> {
    type CustomIdent = String;
    type CoreContainerStyle<'a>
        = &'a Style
    where
        Self: 'a;
    fn get_core_container_style(&self, id: NodeId) -> &Style {
        self.children
            .get(usize::from(id))
            .map_or(self.style, |child| child.style)
    }
    fn set_unrounded_layout(&mut self, id: NodeId, layout: &t::Layout) {
        self.slots[usize::from(id)] =
            Size::new(layout.content_box_width(), layout.content_box_height())
                .at(layout.content_box_x(), layout.content_box_y());
    }
    fn compute_child_layout(&mut self, id: NodeId, input: LayoutInput) -> LayoutOutput {
        let i = usize::from(id);
        let child = &mut self.children[i];
        if input.run_mode == RunMode::PerformHiddenLayout || child.style.display == Display::None {
            return LayoutOutput::HIDDEN;
        }
        let known = input.known_dimensions;
        if let (Some(width), Some(height)) = (known.width, known.height) {
            return LayoutOutput::from_outer_size(t::Size { width, height });
        }
        let last = match &mut child.measurement {
            Measurement::Styled { last } => last,
            Measurement::Intrinsic {
                size: natural,
                defer,
            } => {
                let width = known.width.unwrap_or(natural.width);
                let height = if let Some(h) = known.height {
                    h
                } else if self.max.height > 0.
                    && known.width.is_some()
                    && (*defer || width < natural.width)
                {
                    (self.measure)(
                        i,
                        Constraints::new(Size::new(width, 0.), Size::new(width, self.max.height)),
                    )
                    .height
                } else {
                    natural.height
                };
                return LayoutOutput::from_outer_size(t::Size { width, height });
            }
        };
        t::compute_leaf_layout(
            input,
            child.style,
            |_, _| 0.,
            |known, available| {
                let bound = |space, limit: f32| match space {
                    AvailableSpace::Definite(px) => px,
                    AvailableSpace::MinContent => 0.,
                    AvailableSpace::MaxContent => limit,
                };
                // Taffy supplies border-box dimensions in `known`, but has
                // already subtracted padding and borders from `available`.
                let width = bound(available.width, self.max.width);
                let height = if input.axis == t::RequestedAxis::Horizontal || self.max.height == 0.
                {
                    0.
                } else {
                    bound(available.height, self.max.height)
                };
                let min = Size::new(
                    known.width.map_or(0., |_| width),
                    known.height.map_or(0., |_| height),
                );
                let limits = Constraints::new(min, Size::new(width, height));
                let size = if limits.min_size() == limits.max_size() {
                    limits.min_size()
                } else if let Some((key, value)) = *last
                    && key == limits
                {
                    value
                } else {
                    let size = (self.measure)(i, limits);
                    *last = Some((limits, size));
                    size
                };
                t::Size {
                    width: size.width,
                    height: size.height,
                }
            },
        )
    }
}

impl t::LayoutContainingBlock for Panel<'_> {
    type OofItemStyle<'a>
        = &'a Style
    where
        Self: 'a;
    fn get_oof_item_style(&self, id: NodeId) -> &Style {
        self.children[usize::from(id)].style
    }
    // Only direct child slots participate. Mica owns the nested contents.
    fn clear_hoisted_children(&mut self, _: NodeId) {}
    fn add_hoisted_children(&mut self, _: NodeId, _: &[NodeId]) {}
}

impl t::LayoutFlexboxContainer for Panel<'_> {
    type FlexboxContainerStyle<'a>
        = &'a Style
    where
        Self: 'a;
    type FlexboxItemStyle<'a>
        = &'a Style
    where
        Self: 'a;
    fn get_flexbox_container_style(&self, _: NodeId) -> &Style {
        self.style
    }
    fn get_flexbox_child_style(&self, id: NodeId) -> &Style {
        self.children[usize::from(id)].style
    }
}

impl t::LayoutGridContainer for Panel<'_> {
    type GridContainerStyle<'a>
        = &'a Style
    where
        Self: 'a;
    type GridItemStyle<'a>
        = &'a Style
    where
        Self: 'a;
    fn get_grid_container_style(&self, _: NodeId) -> &Style {
        self.style
    }
    fn get_grid_child_style(&self, id: NodeId) -> &Style {
        self.children[usize::from(id)].style
    }
}
