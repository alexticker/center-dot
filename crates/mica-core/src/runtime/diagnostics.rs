use std::cell::Cell;

use crate::WindowRuntime;

/// How the host produced this frame. A declaration may still paint only
/// a small part of the window, as reported by the damage rectangles.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FramePath {
    /// First frame or a redraw without a queued property change.
    #[default]
    Declare,
    /// Updated retained targets and replayed only intersecting visuals.
    Replay,
    /// A queued property change also needed a fresh declaration.
    Rebuild(RebuildReason),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum RebuildReason {
    /// A structural observation or explicitly invalidated model field changed.
    Structure,
    /// Damage covers the client, for example after a change in intrinsic size.
    FullDamage,
    /// A borrowed one-shot painter intersects the damage.
    ImmediatePaint,
    /// Size, DPI, scrolling, accessibility, theme or text metrics changed.
    Environment,
    /// Focus, hover, capture, animation, overlays or inspection require input projection.
    Interaction,
}

/// Work since the beginning of the last frame. A painted declaration
/// intersects the damage set. It can produce more than one Direct2D call.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FrameStats {
    pub path: FramePath,
    /// Number of replayable drawing commands retained after this frame.
    pub cached_commands: usize,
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
impl<A, P> WindowRuntime<A, P> {
    pub fn frame_stats(&self) -> FrameStats {
        self.frame.stats
    }
}

pub(super) struct Work {
    measured: usize,
    built: usize,
}
impl Work {
    pub(super) fn start() -> Self {
        Self {
            measured: MEASURES.get(),
            built: BUILDS.get(),
        }
    }
    pub(super) fn finish(self, stats: &mut FrameStats) {
        stats.measured = MEASURES.get().wrapping_sub(self.measured);
        stats.built = BUILDS.get().wrapping_sub(self.built);
    }
}
