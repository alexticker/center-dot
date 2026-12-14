use super::*;
use crate::layout::{self, Align, Grid, GridCell, Track};

use std::cell::Cell;

#[derive(Clone, Copy)]
pub(super) enum Pass {
    Measure,
    Arrange,
}

thread_local! {
    static PRESENTING: Cell<bool> = const {Cell::new(false)};
}
pub(super) fn presenting() -> bool {
    PRESENTING.get()
}
pub(crate) fn during_presentation(f: impl FnOnce()) {
    struct Guard(bool);
    impl Drop for Guard {
        fn drop(&mut self) {
            PRESENTING.set(self.0);
        }
    }
    let _guard = Guard(PRESENTING.replace(true));
    f();
}

pub(super) enum Paint {
    Immediate,
    Retained,
    Children,
}

// Every declaration follows this protocol, including panels and bindings.
// Only presentation consumes it. Layout never registers input or draws.
pub(super) trait Node<A, P> {
    /// Transfer a supported owned leaf into a component's memo storage.
    /// Borrowing, stateful and composite nodes keep the normal frame path.
    fn memoize(
        &mut self,
        _runtime: &crate::reactive::Runtime,
    ) -> Option<super::retained::CachedLeaf<A>> {
        None
    }
    /// Unknown controls may present dynamic descendants. Opt out when
    /// the complete subtree is known to have no bound leaves.
    fn may_bind(&self) -> bool {
        true
    }
    fn prepare(
        &self,
        _input: &mut crate::WindowRuntime<A, P>,
        _parent: crate::input::mount::Parent,
    ) {
    }
    fn paint(&self) -> Paint {
        Paint::Immediate
    }
    fn can_measure_children(&self) -> bool {
        true
    }
    fn arrange(&self, _limits: Constraints) -> Vec<Rect> {
        Vec::new()
    }
    fn section(&self, _key: Key, _area: Rect) -> Option<Rect> {
        None
    }
    fn measure(&self, limits: Constraints) -> Size;
    fn present(
        self: Box<Self>,
        ui: &mut WidgetContext<'_, A, P>,
        area: Rect,
        _damage: crate::damage::Damage,
    );
}

struct Custom<T, M, F> {
    child: T,
    measure: M,
    present: F,
}
impl<A, P, T, M, F> Node<A, P> for Custom<T, M, F>
where
    M: Fn(&T, Constraints) -> Size,
    F: FnOnce(T, &mut WidgetContext<'_, A, P>, Rect),
{
    fn measure(&self, limits: Constraints) -> Size {
        (self.measure)(&self.child, limits)
    }
    fn present(
        self: Box<Self>,
        ui: &mut WidgetContext<'_, A, P>,
        area: Rect,
        _damage: crate::damage::Damage,
    ) {
        (self.present)(self.child, ui, area);
    }
}

struct Panel<'a, A, P, F> {
    may_bind: bool,
    children: Vec<Element<'a, A, P>>,
    arrange: F,
    cache: Cell<Option<LayoutCache>>,
}

struct LayoutCache {
    limits: Constraints,
    revision: u64,
    size: Size,
    slots: Vec<Rect>,
}

impl<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a, F> Panel<'a, A, P, F>
where
    F: for<'b> Fn(Constraints, &[Element<'b, A, P>]) -> (Size, Vec<Rect>),
{
    fn layout(&self, limits: Constraints, pass: Pass) -> (Size, Vec<Rect>) {
        if !presenting() {
            return (self.arrange)(limits, &self.children);
        }
        let revision = crate::draw::text_revision();
        let (size, slots) = match self.cache.take() {
            Some(cache) if (cache.limits, cache.revision) == (limits, revision) => {
                (cache.size, cache.slots)
            }
            _ => (self.arrange)(limits, &self.children),
        };
        if matches!(pass, Pass::Measure) {
            self.cache.set(Some(LayoutCache {
                limits,
                revision,
                size,
                slots,
            }));
            (size, Vec::new())
        } else {
            (size, slots)
        }
    }
    fn slots(&self, area: Rect) -> impl Iterator<Item = Rect> + use<A, P, F> {
        let size = Size::new(area.right - area.left, area.bottom - area.top);
        self.arrange(Constraints::tight(size))
            .into_iter()
            .map(move |mut rect| {
                rect.left += area.left;
                rect.right += area.left;
                rect.top += area.top;
                rect.bottom += area.top;
                rect
            })
    }
}

impl<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a, F> Node<A, P> for Panel<'a, A, P, F>
where
    F: for<'b> Fn(Constraints, &[Element<'b, A, P>]) -> (Size, Vec<Rect>),
{
    fn may_bind(&self) -> bool {
        self.may_bind
    }
    fn paint(&self) -> Paint {
        Paint::Children
    }
    fn prepare(&self, input: &mut crate::WindowRuntime<A, P>, parent: crate::input::mount::Parent) {
        for child in &self.children {
            child.prepare_under(input, parent);
        }
    }
    fn measure(&self, limits: Constraints) -> Size {
        self.layout(limits, Pass::Measure).0
    }
    fn arrange(&self, limits: Constraints) -> Vec<Rect> {
        self.layout(limits, Pass::Arrange).1
    }
    fn section(&self, key: Key, area: Rect) -> Option<Rect> {
        self.children
            .iter()
            .zip(self.slots(area))
            .find_map(|(child, slot)| child.section(key, slot))
    }
    fn present(
        self: Box<Self>,
        ui: &mut WidgetContext<'_, A, P>,
        area: Rect,
        _damage: crate::damage::Damage,
    ) {
        ui.input.frame.stats.arranged += 1;
        let slots = self.slots(area);
        for (child, slot) in self.children.into_iter().zip(slots) {
            child.present(ui, slot);
        }
    }
}

// A decorator retains its child structurally, including its intrinsic
// measurement, keyed descendants and component preparation.
struct Wrapper<'a, A, P, M, L, F> {
    child: Element<'a, A, P>,
    measure: M,
    locate: L,
    present: F,
    kind: WrapperKind,
}

enum WrapperKind {
    Immediate,
    Scope,
    Selection,
    Layer,
}
impl<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a, M, L, F> Node<A, P>
    for Wrapper<'a, A, P, M, L, F>
where
    M: Fn(&Element<'a, A, P>, Constraints) -> Size,
    L: Fn(&Element<'a, A, P>, Key, Rect) -> Option<Rect>,
    F: FnOnce(Element<'a, A, P>, &mut WidgetContext<'_, A, P>, Rect),
{
    // A wrapper callback can present siblings besides its measured child,
    // including bound page chrome. Keep the conservative node default.
    fn paint(&self) -> Paint {
        if matches!(self.kind, WrapperKind::Immediate) {
            Paint::Immediate
        } else {
            Paint::Children
        }
    }
    fn prepare(&self, input: &mut crate::WindowRuntime<A, P>, parent: crate::input::mount::Parent) {
        let parent = match self.kind {
            WrapperKind::Selection => {
                parent.child(input, crate::runtime::Identity::Group("selection".into()))
            }
            WrapperKind::Layer => return, // The live owner supplies the parent when the layer opens.
            _ => parent,
        };
        self.child.prepare_under(input, parent);
    }
    fn section(&self, key: Key, area: Rect) -> Option<Rect> {
        (self.locate)(&self.child, key, area)
    }
    fn measure(&self, limits: Constraints) -> Size {
        (self.measure)(&self.child, limits)
    }
    fn present(
        self: Box<Self>,
        ui: &mut WidgetContext<'_, A, P>,
        area: Rect,
        _damage: crate::damage::Damage,
    ) {
        (self.present)(self.child, ui, area)
    }
}

impl<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a> Element<'a, A, P> {
    // A panel or a measured wrapper may recursively measure another row.
    // Simple leaves can report both dimensions in one pass.
    pub(crate) fn can_measure_children(&self) -> bool {
        self.slot.is_none() && self.measure.is_none() && self.node.can_measure_children()
    }

    /// A custom control with borrowed state or multiple input targets.
    /// Measurement may run more than once. Only presentation registers targets.
    /// Use [Self::retained] for a single target with replayable paint.
    pub fn control<T: 'a>(
        child: T,
        measure: impl Fn(&T, Constraints) -> Size + 'a,
        present: impl FnOnce(T, &mut WidgetContext<'_, A, P>, Rect) + 'a,
    ) -> Self {
        Self::node(
            Custom {
                child,
                measure,
                present,
            },
            false,
        )
    }

    pub(super) fn node(node: impl Node<A, P> + 'a, pending: bool) -> Self {
        crate::diagnostics::build();
        Self {
            trace: Default::default(),
            pending: Cell::new(pending),
            may_bind: node.may_bind(),
            node: Box::new(node),
            key: None,
            slot: None,
            measure: None,
        }
    }

    /// Wrap a child with custom measurement and section lookup. Set
    /// `immediate` when this wrapper also draws its own background or content.
    pub fn wrap_child(
        self,
        measure: impl Fn(&Self, Constraints) -> Size + 'a,
        locate: impl Fn(&Self, Key, Rect) -> Option<Rect> + 'a,
        present: impl FnOnce(Self, &mut WidgetContext<'_, A, P>, Rect) + 'a,
        immediate: bool,
    ) -> Self {
        self.wrap_in(
            measure,
            locate,
            present,
            if immediate {
                WrapperKind::Immediate
            } else {
                WrapperKind::Scope
            },
        )
    }

    fn wrap_in(
        self,
        measure: impl Fn(&Self, Constraints) -> Size + 'a,
        locate: impl Fn(&Self, Key, Rect) -> Option<Rect> + 'a,
        present: impl FnOnce(Self, &mut WidgetContext<'_, A, P>, Rect) + 'a,
        kind: WrapperKind,
    ) -> Self {
        let pending = self.pending.get() || matches!(kind, WrapperKind::Selection);
        Self::node(
            Wrapper {
                child: self,
                measure,
                locate,
                present,
                kind,
            },
            pending,
        )
    }

    /// A layer does not occupy its owner's layout or mount when closed.
    pub fn layer(self, owner: crate::NodeId) -> Self {
        self.wrap_in(
            |_, _| Size::default(),
            |_, _, _| None,
            move |child, ui, r| {
                ui.layer(owner, |ui| child.present(ui, r));
            },
            WrapperKind::Layer,
        )
    }

    pub fn selection_group(self, vertical: bool) -> Self {
        self.wrap_in(
            Self::measure,
            Self::section,
            move |child, ui, r| ui.selection_group(vertical, |ui| child.present(ui, r)),
            WrapperKind::Selection,
        )
    }

    /// A wrapper that adds its own paint commands.
    pub fn decorate(
        self,
        present: impl FnOnce(Self, &mut WidgetContext<'_, A, P>, Rect) + 'a,
    ) -> Self {
        self.wrap_child(Self::measure, Self::section, present, true)
    }

    /// A layout or input scope with no additional drawing. If the scope
    /// paints chrome, declare that coverage with WindowRuntime::immediate_paint.
    pub fn scope(
        self,
        present: impl FnOnce(Self, &mut WidgetContext<'_, A, P>, Rect) + 'a,
    ) -> Self {
        self.wrap_child(Self::measure, Self::section, present, false)
    }

    /// Children share one rectangle from background to foreground. Its
    /// desired size includes the furthest edge of each absolute slot.
    pub fn overlay(children: impl IntoIterator<Item = Self>) -> Self {
        Self::panel(children.into_iter().collect(), |limits, nodes| {
            let mut size = limits.min_size();
            if size != limits.max_size() {
                for child in nodes {
                    let desired = match child.slot {
                        Some(slot) => limits.constrain(Size::new(slot.right, slot.bottom)),
                        None => child.measure(limits),
                    };
                    size.width = size.width.max(desired.width);
                    size.height = size.height.max(desired.height);
                }
            }
            (size, vec![size.at(0., 0.); nodes.len()])
        })
    }

    pub(super) fn panel(
        children: Vec<Self>,
        arrange: impl for<'b> Fn(Constraints, &[Element<'b, A, P>]) -> (Size, Vec<Rect>) + 'a,
    ) -> Self {
        let mut pending = false;
        let mut may_bind = false;
        for child in &children {
            pending |= child.pending.get();
            may_bind |= child.may_bind;
            if pending && may_bind {
                break;
            }
        }
        Self::node(
            Panel {
                may_bind,
                children,
                arrange,
                cache: Cell::new(None),
            },
            pending,
        )
    }

    /// Measure columns before wrapping content, including spanning cells.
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
        use super::builders::{IntoElement, column};
        column().gap(gap).children(items).into_element()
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
    /// Position this child at its measured size in the parent's slot. Stretch
    /// forwards the parent's minimum, so wrapped content sees its final width.
    pub fn align(self, horizontal: Align, vertical: Align) -> Self {
        if horizontal == Align::Stretch && vertical == Align::Stretch {
            return self;
        }
        Self::panel(vec![self], move |limits, nodes| {
            let min = limits.min_size();
            let child = nodes[0].measure(Constraints::new(
                Size::new(horizontal.minimum(min.width), vertical.minimum(min.height)),
                limits.max_size(),
            ));
            let size = limits.constrain(child);
            let slot = child.at(
                horizontal.offset(size.width - child.width),
                vertical.offset(size.height - child.height),
            );
            (size, vec![slot])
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
    use crate::{draw::rect_f, reactive::Runtime, rendering::tests::Label};
    use std::cell::Cell;

    type Item<'a> = Element<'a, u8>;

    fn slots(item: &Item<'_>, limits: Constraints) -> Vec<Rect> {
        item.node.arrange(limits)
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
    fn stack_reflows_a_bound_label_and_skips_empty_rows() {
        let runtime = Runtime::new();
        let value = runtime.signal(String::from("Ready"));
        let label = value.clone();

        let stack = Item::stack(
            6.,
            [
                Item::bound("message", 1, move || Label(label.get())),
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
    fn repeated_intrinsic_probes_share_a_layout_until_width_or_typography_changes() {
        let calls = Cell::new(0);
        let panel = Item::stack(
            0.,
            [Item::empty().measured(|_| {
                calls.set(calls.get() + 1);
                Size::new(60., 12. + crate::style::text_size(20.))
            })],
        );
        during_presentation(|| {
            for _ in 0..4 {
                assert_eq!(panel.height_for(160.), 32.);
            }
            assert_eq!(calls.get(), 1);
            crate::style::with_text_scale(2., || assert_eq!(panel.height_for(160.), 52.));
            assert_eq!(calls.get(), 2);
            assert_eq!(panel.height_for(200.), 32.);
            assert_eq!(slots(&panel, Constraints::for_width(200.)).len(), 1);
            assert_eq!(calls.get(), 3);
        });
        assert_eq!(panel.height_for(200.), 32.);
        assert_eq!(calls.get(), 4);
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
