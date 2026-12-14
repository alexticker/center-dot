use super::*;
use crate::layout::{self, Grid, GridCell, Track};
use crate::rendering::Scene;
use std::cell::RefCell;

// Keep the child and both operations together. Repeated measurement borrows
// the child and presentation consumes it, with no shared ownership or clones.
pub(super) trait Measured<A, P> {
    fn measure(&self, limits: Constraints) -> Size;
    fn present(self: Box<Self>, ui: &mut Ui<'_, A, P>, area: Rect);
}

struct Node<T, M, F> {
    child: T,
    measure: M,
    present: F,
}
impl<A, P, T, M, F> Measured<A, P> for Node<T, M, F>
where
    M: Fn(&T, Constraints) -> Size,
    F: FnOnce(T, &mut Ui<'_, A, P>, Rect),
{
    fn measure(&self, limits: Constraints) -> Size {
        (self.measure)(&self.child, limits)
    }
    fn present(self: Box<Self>, ui: &mut Ui<'_, A, P>, area: Rect) {
        (self.present)(self.child, ui, area);
    }
}

impl<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a> Element<'a, A, P> {
    pub(super) fn with_content<T: 'a>(
        child: T,
        measure: impl Fn(&T, Constraints) -> Size + 'a,
        present: impl FnOnce(T, &mut Ui<'_, A, P>, Rect) + 'a,
    ) -> Self {
        Self {
            content: Content::Measured(Box::new(Node {
                child,
                measure,
                present,
            })),
            key: None,
            slot: None,
            measure: None,
        }
    }

    pub(super) fn decorate(self, present: impl FnOnce(Self, &mut Ui<'_, A, P>, Rect) + 'a) -> Self {
        Self::with_content(self, Self::measure, present)
    }

    /// Include a model-owned retained scene in automatic layout. Create the
    /// scene with the window's runtime so label and structure changes wake
    /// the host and remeasure enclosing content tracks.
    pub fn scene(scene: &'a mut Scene<A>) -> Self {
        Self::with_content(
            RefCell::new(scene),
            |child, limits| child.borrow_mut().measure(limits),
            |child, ui, area| child.into_inner().paint(ui, area),
        )
    }

    /// Children share one rectangle from background to foreground. Its
    /// desired size is the maximum width and height of the children.
    pub fn overlay(children: impl IntoIterator<Item = Self>) -> Self {
        Self::with_content(
            children.into_iter().collect::<Vec<_>>(),
            |nodes, limits| {
                let mut size = limits.min_size();
                for child in nodes {
                    let desired = child.measure(limits);
                    size.width = size.width.max(desired.width);
                    size.height = size.height.max(desired.height);
                }
                size
            },
            |children, ui, r| {
                for child in children {
                    child.present(ui, r)
                }
            },
        )
    }

    fn panel(
        children: Vec<Self>,
        arrange: impl for<'b> Fn(Constraints, &[Element<'b, A, P>]) -> (Size, Vec<Rect>) + 'a,
    ) -> Self {
        Self {
            content: Content::Panel {
                children,
                arrange: Box::new(arrange),
            },
            measure: None,
            slot: None,
            key: None,
        }
    }

    /// Share the width-first layout engine with bound scenes. This also
    /// handles content tracks spanning multiple rows or columns.
    pub fn grid<const C: usize, const R: usize>(
        grid: Grid<C, R>,
        items: impl IntoIterator<Item = (GridCell, Self)>,
    ) -> Self {
        let (cells, children): (Vec<_>, _) = items.into_iter().unzip();
        Self::panel(children, move |limits, nodes| {
            let (size, positions) = grid.panel(limits, &cells, |i, c| nodes[i].measure(c));
            (
                size,
                cells
                    .iter()
                    .map(|&cell| positions.bounds(cell).unwrap_or_default())
                    .collect(),
            )
        })
    }
    pub fn row<const N: usize>(gap: f32, items: [(Track, Self); N]) -> Self {
        let tracks = items.each_ref().map(|(t, _)| *t);
        Self::grid(
            Grid::new(tracks, [Track::flex(1.)]).gap(gap, 0.),
            items
                .into_iter()
                .enumerate()
                .map(|(i, (_, c))| (GridCell::new(0, i), c)),
        )
    }
    pub fn column<const N: usize>(gap: f32, items: [(Track, Self); N]) -> Self {
        let tracks = items.each_ref().map(|(t, _)| *t);
        Self::grid(
            Grid::new([Track::flex(1.)], tracks).gap(0., gap),
            items
                .into_iter()
                .enumerate()
                .map(|(i, (_, c))| (GridCell::new(i, 0), c)),
        )
    }
    /// Natural-height vertical stack. The same measurement drives the
    /// scrollbar and the child offsets, including conditionally present rows.
    pub fn stack(gap: f32, items: impl IntoIterator<Item = Self>) -> Self {
        Self::panel(items.into_iter().collect(), move |c, nodes| {
            let mut size = Size::default();
            let max = c.max_size();
            let mut cells = Vec::with_capacity(nodes.len());
            let height = if max.height == 0. { 0. } else { f32::INFINITY };
            let limits = Constraints::new(
                Size::new(c.min_size().width, 0.),
                Size::new(max.width, height),
            );
            let mut stack = layout::Stack::new(0., gap);
            for child in nodes {
                let child_size = child.measure(limits);
                cells.push(child_size.at(0., stack.push(child_size.height)));
                size.width = size.width.max(child_size.width);
            }
            size.height = stack.bottom();
            size = c.constrain(size);
            for r in &mut cells {
                r.right = size.width;
            }
            (size, cells)
        })
    }
    pub fn wrap(gap: Size, items: impl IntoIterator<Item = Self>) -> Self {
        Self::panel(items.into_iter().collect(), move |limits, nodes| {
            let c = Constraints::new(Size::default(), limits.max_size());
            layout::wrap(
                limits,
                gap,
                &nodes.iter().map(|n| n.measure(c)).collect::<Vec<_>>(),
            )
        })
    }
    pub fn inset(self, padding: [f32; 4]) -> Self {
        let [l, t, r, b] = padding.map(|value| value.max(0.));
        Self::panel(vec![self], move |c, nodes| {
            let min = c.min_size();
            let max = c.max_size();
            let inner = |s: Size| Size::new(s.width - l - r, s.height - t - b);
            let size = if min == max {
                max
            } else {
                let s = nodes[0].measure(Constraints::new(inner(min), inner(max)));
                c.constrain(Size::new(s.width + l + r, s.height + t + b))
            };
            (
                size,
                vec![inner(size).at(l.min(size.width), t.min(size.height))],
            )
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{SettingsCard, rendering::View, uia::Kind};
    use std::cell::Cell;

    type Item<'a> = Element<'a, u8>;

    fn slots(item: &Item<'_>, limits: Constraints) -> Vec<Rect> {
        let Content::Panel { children, arrange } = &item.content else {
            panic!("expected a panel");
        };
        arrange(limits, children).1
    }

    #[test]
    fn row_measures_its_tallest_child_and_fills_the_assigned_height() {
        let row = Item::row(
            8.,
            [
                (Track::content(), Item::empty().sized(64., 20.)),
                (Track::flex(1.), Item::empty().sized(24., 30.)),
            ],
        );
        assert_eq!(row.height_for(200.), 30.);
        let cells = slots(&row, Constraints::tight(Size::new(200., 48.)));
        assert_eq!(
            cells,
            [rect_f(0., 0., 64., 48.), rect_f(72., 0., 128., 48.)]
        );
    }

    #[test]
    fn single_line_labels_reserve_their_natural_width_before_flexible_fields() {
        use crate::draw::{WEIGHT_MEDIUM, WEIGHT_NORMAL, label_width};
        let label = "显示设备";
        let value = "On";
        let ink = crate::rgb(0);
        let row = Item::row(
            8.,
            [
                (Track::content(), Item::caption(label, 14., ink)),
                (Track::flex(1.), Item::empty()),
                (Track::content(), Item::centered(value, 14., ink)),
            ],
        );
        let cells = slots(&row, Constraints::tight(Size::new(320., 32.)));
        assert_eq!(cells[0].right, label_width(label, 14., WEIGHT_NORMAL));
        assert_eq!(320. - cells[2].left, label_width(value, 14., WEIGHT_MEDIUM));
        assert!(cells[0].right > 0. && cells[2].left < 320.);
        assert_eq!(cells[0].right + 8., cells[1].left);
        assert_eq!(cells[1].right + 8., cells[2].left);
    }

    #[test]
    fn overlays_and_decorators_preserve_content_measurement_during_expansion() {
        let body = Item::overlay([Item::empty().sized(90., 22.), Item::empty().sized(60., 36.)])
            .selection_group(true)
            .passive(1, "Summary", Kind::Label);
        assert_eq!(
            body.measure(Constraints::new(Size::default(), Size::new(200., 150.))),
            Size::new(90., 36.)
        );
        let card = SettingsCard::new("i", "Details");
        let closed = Item::settings_expander(card, 2, false, Item::empty().sized(30., 120.));
        let open = Item::settings_expander(card, 2, true, body);
        for width in [320., 180., 320.] {
            assert_eq!(open.height_for(width), closed.height_for(width) + 1. + 36.);
        }
    }

    #[test]
    fn stack_reflows_a_bound_scene_and_skips_empty_rows() {
        let runtime = Runtime::new();
        let value = runtime.signal(String::from("Ready"));
        let label = value.clone();
        let mut scene = Scene::new(&runtime, View::text("").bind_text(move || label.get()));
        let stack = Item::stack(
            6.,
            [
                Item::scene(&mut scene),
                Item::empty(),
                Item::wrap(
                    Size::new(8., 4.),
                    [Item::empty().sized(88., 32.), Item::empty().sized(88., 32.)],
                ),
            ],
        );
        let narrow = Constraints::for_width(160.);
        let before = slots(&stack, narrow);
        assert!(before[0].bottom > 0.);
        assert_eq!(before[2].top, before[0].bottom + 6.);
        assert_eq!(before[2].bottom - before[2].top, 68.);
        assert_eq!(stack.height_for(184.), before[0].bottom + 6. + 32.);
        value.set("接入显示器后，使用推荐的分辨率。".repeat(3));
        let after = slots(&stack, narrow);
        assert!(after[0].bottom > before[0].bottom);
        assert_eq!(after[2].bottom, stack.height_for(160.));
    }

    #[test]
    fn nested_content_tracks_defer_height_until_width_is_known() {
        let visits = Cell::new(0);
        let mut child = Item::empty().measured(|_| {
            visits.set(visits.get() + 1);
            Size::new(60., 28.)
        });
        for _ in 0..10 {
            child = Item::grid(
                Grid::new([Track::content()], [Track::content()]),
                [(GridCell::new(0, 0), child)],
            );
        }
        assert_eq!(child.height_for(360.), 28.);
        assert!(
            visits.get() <= 11,
            "only the width pass recurses at each depth"
        );
    }
}
