//! Composable declarations. Builders are consumed as children are inserted, so
//! layout, input, and rendering share the same [Element] tree.
use crate::{
    Element,
    element::Rect,
    layout::{Constraints, Size, Stack},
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

/// A vertical list with natural heights. For a column of bound controls this
/// compiles directly to the retained stack, with no intermediate panel.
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
    center: bool,
    gap: f32,
    padding: f32,
    children: Vec<Element<'a, A, P>>,
}

impl<'a, A, P> Flow<'a, A, P> {
    fn new(vertical: bool) -> Self {
        Self {
            vertical,
            center: false,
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

    /// Center children along the cross axis instead of stretching them.
    pub fn align_center(mut self) -> Self {
        self.center = true;
        self
    }
}

impl<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a> IntoElement<'a, A, P>
    for Flow<'a, A, P>
{
    fn into_element(self) -> Element<'a, A, P> {
        let Self {
            vertical,
            center,
            gap,
            padding,
            children,
        } = self;
        let flow = match (vertical, center) {
            (true, false) => Element::stack(gap, children),
            (true, true) => Element::custom_panel(children, move |c, nodes| {
                let max = c.max_size();
                let height = if max.height == 0. { 0. } else { f32::INFINITY };
                let limits = Constraints::new(Size::default(), Size::new(max.width, height));
                let mut stack = Stack::new(0., gap);
                let mut width = 0f32;
                let mut cells = Vec::with_capacity(nodes.len());
                for node in nodes {
                    let size = node.measure(limits);
                    width = width.max(size.width);
                    cells.push(size.at(0., stack.push(size.height)));
                }
                let size = c.constrain(Size::new(width, stack.bottom()));
                for cell in &mut cells {
                    cell.left = (size.width - cell.right) * 0.5;
                    cell.right += cell.left;
                }
                (size, cells)
            }),
            (false, _) => {
                Element::custom_panel(children, move |c, nodes| horizontal(c, nodes, gap, center))
            }
        };
        if padding > 0. {
            flow.inset([padding; 4])
        } else {
            flow
        }
    }
}

fn horizontal<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    c: Constraints,
    nodes: &[Element<'a, A, P>],
    gap: f32,
    center: bool,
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
    let gaps = nodes.len().saturating_sub(1) as f32;
    let gap = gap.min(max.width / gaps.max(1.));
    let width = (required + gap * gaps).clamp(c.min_size().width, max.width);
    let available = (width - gap * gaps).max(0.);
    let scale = if required > available {
        available / required
    } else {
        1.
    };
    let mut x = 0.;
    let mut height = c.min_size().height;
    for (node, cell) in nodes.iter().zip(&mut cells) {
        let w = (cell.right * scale).min((width - x).max(0.));
        if max.height > 0. && (center || height < max.height) && (defer(node) || w < cell.right) {
            cell.bottom = node
                .measure(Constraints::new(Size::new(w, 0.), Size::new(w, max.height)))
                .height;
        }
        cell.left = x;
        cell.right = (x + w).min(width);
        x = (cell.right + gap).min(width);
        height = height.max(cell.bottom);
    }
    for cell in &mut cells {
        if center {
            cell.top = (height - cell.bottom) * 0.5;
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
    fn nested_shrinking_rows_defer_height_until_width_is_known() {
        let visits = std::cell::Cell::new(0);
        let mut child = Element::<u8>::empty().measured(|c| {
            visits.set(visits.get() + 1);
            Size::new(256., if c.max_size().width < 1. { 40. } else { 20. })
        });
        for _ in 0..10 {
            child = row()
                .child(column().align_center().child(child))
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
        let (size, cells) = horizontal(Constraints::for_width(160.), &children, 10., true);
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
            .align_center()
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
