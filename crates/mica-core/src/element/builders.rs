//! Composable declarations. Builders are consumed as children are inserted, so
//! layout, input, and rendering share the same [Element] tree.
use crate::{
    Element,
    element::Rect,
    layout::{Align, Constraints, Justify, Size},
};

/// A component can return `impl IntoElement<'a, Action>` to hide its builder.
/// Elements themselves pass through without another allocation or wrapper.
pub trait IntoElement<'a, A, P = ()> {
    fn into_element(self) -> Element<'a, A, P>;
}

impl<'a, A, P> IntoElement<'a, A, P> for Element<'a, A, P> {
    fn into_element(self) -> Self {
        self
    }
}

/// A vertical list with natural heights. Its children use the same retained
/// projection as children in grids, overlays and other panels.
pub fn column<'a, A, P>() -> Flow<'a, A, P> {
    Flow::new(true)
}

/// A horizontal list using the preferred width of each child. Narrow rows
/// shrink proportionally and remeasure wrapping children at their final width.
/// Use [Element::row] for explicit fixed, content, or weighted tracks.
pub fn row<'a, A, P>() -> Flow<'a, A, P> {
    Flow::new(false)
}

#[must_use = "add the flow to a parent or call into_element"]
pub struct Flow<'a, A, P> {
    vertical: bool,
    align: Align,
    justify: Justify,
    gap: f32,
    padding: f32,
    children: Vec<Element<'a, A, P>>,
}

impl<'a, A, P> Flow<'a, A, P> {
    fn new(vertical: bool) -> Self {
        Self {
            vertical,
            align: Align::Stretch,
            justify: Justify::Start,
            gap: 0.,
            padding: 0.,
            children: Vec::new(),
        }
    }

    pub fn child(mut self, child: impl IntoElement<'a, A, P>) -> Self {
        self.children.push(child.into_element());
        self
    }

    pub fn children<C: IntoElement<'a, A, P>>(
        mut self,
        children: impl IntoIterator<Item = C>,
    ) -> Self {
        self.children
            .extend(children.into_iter().map(IntoElement::into_element));
        self
    }

    pub fn gap(mut self, gap: f32) -> Self {
        self.gap = gap.max(0.);
        self
    }

    pub fn padding(mut self, padding: f32) -> Self {
        self.padding = padding.max(0.);
        self
    }

    /// Position or stretch each child along the cross axis.
    pub fn align(mut self, align: Align) -> Self {
        self.align = align;
        self
    }

    /// Distribute extra space along the main axis, preserving the minimum gap.
    pub fn justify(mut self, justify: Justify) -> Self {
        self.justify = justify;
        self
    }
}

impl<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a> IntoElement<'a, A, P>
    for Flow<'a, A, P>
{
    fn into_element(self) -> Element<'a, A, P> {
        let Self {
            vertical,
            align,
            justify,
            gap,
            padding,
            children,
        } = self;
        let flow = Element::panel(children, move |c, nodes| {
            if vertical {
                stack(c, nodes, gap, align, justify)
            } else {
                horizontal(c, nodes, gap, align, justify)
            }
        });
        if padding > 0. {
            flow.inset([padding; 4])
        } else {
            flow
        }
    }
}

fn stack<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    c: Constraints,
    nodes: &[Element<'a, A, P>],
    gap: f32,
    align: Align,
    justify: Justify,
) -> (Size, Vec<Rect>) {
    let max = c.max_size();
    let height = if max.height == 0. { 0. } else { f32::INFINITY };
    let limits = Constraints::new(
        Size::new(align.minimum(c.min_size().width), 0.),
        Size::new(max.width, height),
    );
    let mut natural = Size::default();
    let mut cells = Vec::with_capacity(nodes.len());
    let mut count: usize = 0;
    for child in nodes {
        let size = child.measure(limits);
        count += usize::from(size.height > 0.);
        natural.width = natural.width.max(size.width);
        natural.height += size.height;
        cells.push(size.at(0., 0.));
    }
    natural.height += gap * count.saturating_sub(1) as f32;
    let size = c.constrain(natural);
    let (mut y, gap) = justify.spacing(size.height - natural.height, gap, count);
    for cell in &mut cells {
        if align == Align::Stretch {
            cell.right = size.width;
        } else {
            cell.left = align.offset(size.width - cell.right);
            cell.right += cell.left;
        }
        cell.top = y;
        cell.bottom += y;
        if cell.bottom > cell.top {
            y = cell.bottom + gap;
        }
    }
    (size, cells)
}

fn horizontal<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    c: Constraints,
    nodes: &[Element<'a, A, P>],
    gap: f32,
    align: Align,
    justify: Justify,
) -> (Size, Vec<Rect>) {
    let max = c.max_size();
    let limits = Constraints::new(Size::default(), max);
    // Use the grid's zero-height width probe for nested layouts. Resolving
    // wrapping at every tentative width doubles the work at each row depth.
    let probe = Constraints::new(Size::default(), Size::new(max.width, 0.));
    let can_shrink = nodes.len() > 1 && max.width.is_finite();
    let defer = |node: &Element<'a, A, P>| can_shrink && node.can_measure_children();
    let mut cells = Vec::with_capacity(nodes.len());
    let mut required = 0.;
    for node in nodes {
        let size = node.measure(if defer(node) { probe } else { limits });
        required += size.width;
        cells.push(size.at(0., 0.));
    }
    let count = cells.iter().filter(|cell| cell.right > 0.).count();
    let gaps = count.saturating_sub(1) as f32;
    let gap = gap.min(max.width / gaps.max(1.));
    let width = (required + gap * gaps).clamp(c.min_size().width, max.width);
    let available = (width - gap * gaps).max(0.);
    let scale = if required > available {
        available / required
    } else {
        1.
    };
    let (mut x, gap) = justify.spacing(available - required, gap, count);
    let mut height = c.min_size().height;
    for (node, cell) in nodes.iter().zip(&mut cells) {
        let w = (cell.right * scale).min((width - x).max(0.));
        if max.height > 0.
            && (align != Align::Stretch || height < max.height)
            && (defer(node) || w < cell.right)
        {
            cell.bottom = node
                .measure(Constraints::new(Size::new(w, 0.), Size::new(w, max.height)))
                .height;
        }
        cell.left = x;
        cell.right = (x + w).min(width);
        if w > 0. {
            x = (cell.right + gap).min(width);
        }
        height = height.max(cell.bottom);
    }
    for cell in &mut cells {
        if align != Align::Stretch {
            cell.top = align.offset(height - cell.bottom);
            cell.bottom += cell.top;
        } else {
            cell.bottom = height;
        }
    }
    (Size::new(width, height), cells)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw::rect_f;

    type View = Element<'static, u8>;

    #[test]
    fn flow_alignment_and_justification_skip_collapsed_items_on_both_axes() {
        let cells = || {
            [
                View::empty().sized(40., 20.).key("first"),
                View::empty(),
                View::empty().sized(20., 30.).key("last"),
            ]
        };
        let frame = rect_f(18., 12., 120., 96.);
        let buttons = row()
            .align(Align::End)
            .justify(Justify::SpaceBetween)
            .gap(8.)
            .children(cells())
            .into_element();
        assert_eq!(
            buttons.section("first".into(), frame),
            Some(rect_f(18., 88., 40., 20.))
        );
        assert_eq!(
            buttons.section("last".into(), frame),
            Some(rect_f(118., 78., 20., 30.))
        );
        assert_eq!(
            buttons.measure(Constraints::new(Size::default(), Size::new(200., 200.))),
            Size::new(68., 30.)
        );

        let list = column()
            .align(Align::End)
            .justify(Justify::SpaceEvenly)
            .gap(4.)
            .children(cells())
            .into_element();
        assert_eq!(
            list.section("first".into(), frame),
            Some(rect_f(98., 26., 40., 20.))
        );
        assert_eq!(
            list.section("last".into(), frame),
            Some(rect_f(118., 64., 20., 30.))
        );
    }

    #[test]
    fn aligned_content_reflows_and_never_shrinks_past_the_parent() {
        let paragraph = View::empty()
            .measured(|c| Size::new(110., if c.max_size().width < 100. { 60. } else { 30. }))
            .key("paragraph")
            .align(Align::Stretch, Align::Center);
        let area = rect_f(12., 8., 80., 100.);
        assert_eq!(paragraph.height_for(80.), 60.);
        assert_eq!(
            paragraph.section("paragraph".into(), area),
            Some(rect_f(12., 28., 80., 60.))
        );
        let short = rect_f(12., 8., 80., 20.);
        assert_eq!(paragraph.section("paragraph".into(), short), Some(short));
        for (justify, x) in [
            (Justify::Center, 30.),
            (Justify::End, 60.),
            (Justify::SpaceBetween, 0.),
        ] {
            let button = row()
                .justify(justify)
                .child(View::empty().sized(40., 12.).key("one"))
                .into_element();
            assert_eq!(
                button.section("one".into(), rect_f(0., 0., 100., 20.)),
                Some(rect_f(x, 0., 40., 20.))
            );
        }
    }

    #[test]
    fn nested_shrinking_rows_defer_height_until_width_is_known() {
        let visits = std::cell::Cell::new(0);
        let mut child = Element::<u8>::empty().measured(|c| {
            visits.set(visits.get() + 1);
            Size::new(256., if c.max_size().width < 1. { 40. } else { 20. })
        });
        for _ in 0..10 {
            child = row()
                .child(column().align(Align::Center).child(child))
                .child(Element::empty().sized(256., 8.))
                .into_element();
        }
        assert_eq!(child.height_for(128.), 40.);
        assert!(visits.get() <= 11, "{} leaf measurements", visits.get());
    }

    #[test]
    fn narrow_row_remeasures_wrapping_content_and_centers_the_shorter_child() {
        let wrap = View::empty()
            .measured(|c| Size::new(120., if c.max_size().width >= 100. { 20. } else { 40. }));
        let children = [wrap, View::empty().sized(80., 20.)];
        let (size, cells) = horizontal(
            Constraints::for_width(160.),
            &children,
            10.,
            Align::Center,
            Justify::Start,
        );
        assert_eq!(size, Size::new(160., 40.));
        assert_eq!(
            cells,
            [rect_f(0., 0., 90., 40.), rect_f(100., 10., 60., 20.)]
        );
    }

    #[test]
    fn nested_builders_account_for_padding_gaps_and_collapsed_children() {
        fn pair() -> impl IntoElement<'static, u8> {
            row()
                .gap(4.)
                .children([View::empty().sized(30., 12.), View::empty().sized(20., 20.)])
        }
        let view = column()
            .padding(10.)
            .align(Align::Center)
            .gap(8.)
            .child(pair())
            .child(View::empty())
            .child(pair())
            .into_element();
        assert_eq!(
            view.measure(Constraints::new(Size::default(), Size::new(200., 200.))),
            Size::new(74., 68.)
        );
    }
}
