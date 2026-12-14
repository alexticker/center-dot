use std::cell::Cell;

use crate::{Element, Input, Ui, ViewContext};
/// Work since the beginning of the last frame. A painted declaration
/// intersects the damage set. It can produce more than one Direct2D call.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FrameStats {
    pub built: usize,
    pub measured: usize,
    pub arranged: usize,
    pub visited: usize,
    pub projected: usize,
    pub painted: usize,
}
thread_local! {
    static MEASURES: Cell<usize> = const { Cell::new(0) };
    static BUILDS: Cell<usize> = const { Cell::new(0) };
}
pub(crate) fn measure() {
    MEASURES.set(MEASURES.get().wrapping_add(1));
}
pub(crate) fn build() {
    BUILDS.set(BUILDS.get().wrapping_add(1));
}
impl<A, P> Input<A, P> {
    pub fn frame_stats(&self) -> FrameStats {
        self.stats
    }
}

impl<A: Copy + PartialEq, P: Copy + PartialEq> Ui<'_, A, P> {
    pub(crate) fn show<'a>(
        &mut self,
        scroll: f32,
        fixed: fn(A) -> bool,
        view: impl FnOnce(ViewContext<A>) -> Element<'a, A, P>,
    ) where
        A: 'a,
        P: 'a,
    {
        let (measured, built) = (MEASURES.get(), BUILDS.get());
        crate::style::with_text_scale(self.pal.text_scale, || {
            if crate::element::live::update(self, fixed, scroll) {
                return;
            }
            let root = view(self.context(scroll));
            self.present(root, fixed);
        });
        self.input.stats.measured = MEASURES.get().wrapping_sub(measured);
        self.input.stats.built = BUILDS.get().wrapping_sub(built);
    }
}
