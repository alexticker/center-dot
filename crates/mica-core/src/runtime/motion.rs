use crate::damage::Damage;
pub const FASTER: f32 = 0.083;
pub const FAST: f32 = 0.167;
pub const NORMAL: f32 = 0.250;
pub const SLOW: f32 = 0.333;
use std::sync::{Arc, Mutex};
use std::{
    sync::mpsc::{SyncSender, sync_channel},
    thread,
    time::{Duration, Instant},
};
use windows::Win32::{Foundation::HWND, Graphics::Dwm::DwmFlush, UI::WindowsAndMessaging::*};

pub fn enabled() -> bool {
    let mut value = windows_core::BOOL(0);
    unsafe {
        let _ = SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some((&raw mut value).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        );
    }
    value.as_bool()
}

// The UI thread only requests a frame while something is moving. The worker
// sleeps on the channel between transitions, including while the app is hidden.
pub fn frames(hwnd: HWND) -> SyncSender<()> {
    frame_worker(hwnd, || Damage::Full)
}

/// Coalesce damage while the worker waits for the compositor. A second
/// invalidation during DwmFlush must not overwrite the first one.
pub struct FrameQueue {
    tx: SyncSender<()>,
    pending: Arc<Mutex<Damage>>,
}

impl FrameQueue {
    pub fn new(hwnd: HWND) -> Self {
        let pending = Arc::new(Mutex::new(Damage::Empty));
        let slot = Arc::downgrade(&pending);
        let tx = frame_worker(hwnd, move || {
            slot.upgrade().map_or(Damage::Empty, |pending| {
                std::mem::take(&mut *pending.lock().unwrap())
            })
        });
        Self { tx, pending }
    }

    pub(crate) fn request(&self, damage: Damage) {
        if damage == Damage::Empty {
            return;
        }
        let mut pending = self.pending.lock().unwrap();
        let idle = *pending == Damage::Empty;
        pending.include(damage);
        if idle {
            let _ = self.tx.try_send(());
        }
    }
}

fn frame_worker(hwnd: HWND, take: impl Fn() -> Damage + Send + 'static) -> SyncSender<()> {
    let (tx, rx) = sync_channel(1);
    let handle = hwnd.0 as usize;
    thread::spawn(move || {
        while rx.recv().is_ok() {
            if unsafe { DwmFlush() }.is_err() {
                thread::sleep(Duration::from_millis(16));
            }
            crate::platform::wake::invalidate(HWND(handle as _), take());
        }
    });
    tx
}

#[derive(PartialEq, Clone, Copy)]
pub enum Track<A> {
    Hover(A),
    Position(A),
    Press(A),
    SliderPress(A),
    Reveal(A),
    Scrollbar,
    Top,
    Bottom,
}

/// WinUI ControlFastOutSlowInKeySpline (0,0,0,1). Its x coordinate
/// is u³, so the inverse has a closed form even near zero.
fn ease(t: f32) -> f32 {
    crate::animation::Easing::Control.sample(t)
}

// All tracks of a node share one short chain. Slot zero in the index
// belongs to window-wide animations. Check the full ID on lookup, since
// a recycled arena slot may still have an outgoing animation this frame.
const END: usize = usize::MAX;
#[derive(Default)]
struct TrackIndex(Vec<usize>);

impl TrackIndex {
    fn bucket(node: Option<crate::NodeId>) -> usize {
        node.map_or(0, |id| id.slot() + 1)
    }
    fn first(&self, node: Option<crate::NodeId>) -> usize {
        self.0.get(Self::bucket(node)).copied().unwrap_or(END)
    }
    fn link(&mut self, node: Option<crate::NodeId>, index: usize) -> usize {
        let key = Self::bucket(node);
        if key >= self.0.len() {
            self.0.resize(key + 1, END);
        }
        std::mem::replace(&mut self.0[key], index)
    }
}

struct Tween<A> {
    next: usize,
    node: Option<crate::NodeId>,
    id: Track<A>,
    start: Instant,
    from: f32,
    target: f32,
    current: f32,
    seen: bool,
    scheduled: bool,
}

impl<A: Copy> Tween<A> {
    fn value(&self, now: Instant) -> f32 {
        let increasing = self.target > self.from;
        let duration = match self.id {
            Track::Top if increasing => SLOW,
            Track::Bottom if !increasing => SLOW,
            Track::Top | Track::Bottom => FAST,
            Track::Press(_) => FASTER,
            Track::Position(_) | Track::Scrollbar => FAST,
            Track::Reveal(_) => {
                if increasing {
                    SLOW
                } else {
                    FAST
                }
            }
            Track::Hover(_) | Track::SliderPress(_) => {
                if increasing {
                    NORMAL
                } else {
                    FAST
                }
            }
        };
        let t = now.saturating_duration_since(self.start).as_secs_f32() / duration;
        if t >= 1. {
            return self.target;
        }
        let f = if matches!(self.id, Track::Reveal(_)) && !increasing {
            1. - ease(1. - t)
        } else {
            ease(t)
        };
        self.from + (self.target - self.from) * f
    }
}

pub struct Motion<A, P> {
    pub enabled: bool,
    pub active: bool,
    now: Instant,
    page: Option<P>,
    entered: Option<Instant>,
    tracks: Vec<Tween<A>>,
    // Settled positions can outnumber moving tracks by thousands.
    running: Vec<usize>,
    index: TrackIndex,
}

impl<A, P> Default for Motion<A, P> {
    fn default() -> Self {
        Self {
            enabled: false,
            active: false,
            now: Instant::now(),
            page: None,
            entered: None,
            tracks: vec![],
            running: vec![],
            index: TrackIndex::default(),
        }
    }
}

impl<A: Copy + PartialEq, P: Copy + PartialEq> Motion<A, P> {
    /// Timestamp shared by every sample during this frame.
    pub fn now(&self) -> Instant {
        self.now
    }

    /// Call once per paint, before sampling any controls. Unseen tracks expire
    /// after one frame so recycling virtual rows does not grow memory usage.
    pub fn begin(&mut self, page: P, is_navigation: impl Fn(A) -> bool) -> (f32, f32) {
        self.begin_at(page, is_navigation, Instant::now())
    }
    fn begin_at(&mut self, page: P, is_navigation: impl Fn(A) -> bool, now: Instant) -> (f32, f32) {
        self.start_frame(now);
        self.transition(page, is_navigation)
    }

    /// Every root advances control animation, including a single unpaged form.
    pub(crate) fn start_frame(&mut self, now: Instant) {
        self.running.clear();
        self.now = now;
        self.active = false;
        if !self.enabled {
            self.entered = None;
            self.index.0.clear();
            self.tracks.clear();
            return;
        }
        self.reindex(|t| t.seen);
    }

    /// Retarget changed controls at the current time. Untouched siblings
    /// keep their tracks and are not sampled during this projection.
    pub(crate) fn start_patch(&mut self, now: Instant) {
        self.now = now;
    }

    /// Unrelated signal damage can arrive between two animation frames.
    /// A track outside that damage must remain scheduled until painted.
    pub(crate) fn finish_patch(&mut self) {
        self.running.retain(|&i| {
            let t = &mut self.tracks[i];
            t.scheduled = t.seen && t.current != t.target;
            t.scheduled
        });
        self.active = !self.running.is_empty();
    }

    fn reindex(&mut self, keep: impl Fn(&Tween<A>) -> bool) {
        self.running.clear();
        self.index.0.clear();
        let mut retained = 0;
        self.tracks.retain_mut(|t| {
            if !keep(t) {
                return false;
            }
            t.next = self.index.link(t.node, retained);
            retained += 1;
            t.seen = false;
            t.scheduled = false;
            true
        });
    }

    pub fn transition(&mut self, page: P, is_navigation: impl Fn(A) -> bool) -> (f32, f32) {
        let now = self.now;
        if self.page != Some(page) {
            self.page = Some(page);
            self.entered = self.enabled.then_some(now);
            self.reindex(|t| {
                matches!(t.id, Track::Top | Track::Bottom)
                    || matches!(t.id,Track::Hover(a) if is_navigation(a))
            });
        }
        let t = self.entered.map_or(1., |s| {
            now.saturating_duration_since(s).as_secs_f32() / NORMAL
        });
        self.active = t < 1.;
        if !self.active {
            self.entered = None;
            return (0., 1.);
        }
        (24. * (1. - ease(t)), (t * NORMAL / FAST).min(1.))
    }
    pub(crate) fn visit_active(&self, mut visit: impl FnMut(Option<crate::NodeId>)) {
        if self.entered.is_some() {
            visit(None);
            return;
        }
        for &i in &self.running {
            let t = &self.tracks[i];
            if t.seen && t.current != t.target {
                // An expander's reveal changes its entire child subtree.
                visit(if matches!(t.id, Track::Reveal(_)) {
                    None
                } else {
                    t.node
                });
            }
        }
    }

    /// Retargeting starts from the last painted value to avoid snapping on
    /// rapid activation, hover reversal, or page navigation.
    pub fn sample(&mut self, id: Track<A>, target: f32) -> f32 {
        self.sample_at(None, id, target)
    }
    pub fn sample_node(&mut self, node: crate::NodeId, id: Track<A>, target: f32) -> f32 {
        self.sample_at(Some(node), id, target)
    }
    fn sample_at(&mut self, node: Option<crate::NodeId>, id: Track<A>, target: f32) -> f32 {
        if !self.enabled {
            return target;
        }
        let idle_zero = matches!(
            id,
            Track::Hover(_) | Track::Press(_) | Track::SliderPress(_)
        );
        let mut i = self.index.first(node);
        while i != END {
            let track = &self.tracks[i];
            if track.node == node && track.id == id {
                break;
            }
            i = track.next;
        }
        if i == END {
            if idle_zero && target == 0. {
                return 0.;
            }
            let initial = if idle_zero { 0. } else { target };
            i = self.tracks.len();
            self.tracks.push(Tween {
                next: self.index.link(node, i),
                node,
                id,
                start: self.now,
                from: initial,
                target: initial,
                current: initial,
                seen: true,
                scheduled: false,
            });
        }
        let t = &mut self.tracks[i];
        if t.target != target {
            t.start = self.now;
            t.from = t.current;
            t.target = target;
        }
        if t.current != target {
            t.current = t.value(self.now);
            if t.current != target {
                self.active = true;
                if !t.scheduled {
                    self.running.push(i);
                    t.scheduled = true;
                }
            }
        }
        t.seen = !(idle_zero && t.current == 0. && target == 0.);
        t.current
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn motion_settles_and_honors_reduced_motion() {
        let mut m = Motion::<u8, u8>::default();
        let now = Instant::now();
        assert_eq!(m.begin_at(0, |_| false, now), (0., 1.));
        assert_eq!(m.sample(Track::Top, 28.), 28.);
        m.enabled = true;
        assert_eq!(m.begin_at(1, |_| false, now), (24., 0.));
        assert_eq!(m.sample(Track::Top, 28.), 28.);
        m.sample(Track::Top, 70.);
        m.begin_at(1, |_| false, now + Duration::from_millis(50));
        assert!((28.1..69.9).contains(&m.sample(Track::Top, 70.)));
        m.begin_at(1, |_| false, now + Duration::from_millis(334));
        assert_eq!(m.sample(Track::Top, 70.), 70.);
        assert!(!m.active);
        m.enabled = false;
        assert_eq!(m.begin_at(2, |_| false, now), (0., 1.));
        assert_eq!(m.sample(Track::Top, 28.), 28.);
        assert!(m.tracks.is_empty());
    }

    #[test]
    fn virtual_row_hover_history_stays_bounded() {
        let mut m = Motion::<usize, u8> {
            enabled: true,
            ..Default::default()
        };
        for i in 0..1000 {
            m.begin(0, |_| false);
            m.sample(Track::Hover(i), 1.);
            for j in 1..10 {
                m.sample(Track::Hover(i + j), 0.);
            }
            assert!(m.tracks.len() <= 2);
        }
    }
    #[test]
    fn compaction_and_slot_reuse_keep_animation_owners_separate() {
        use crate::runtime::{Identity, InputRole, Tree};
        let mut tree = Tree::<u8>::default();
        let mut m = Motion::<u8, ()> {
            enabled: true,
            ..Default::default()
        };
        let now = Instant::now();
        let a = tree.visit(None, Identity::Control(1, InputRole::Button));
        let b = tree.visit(None, Identity::Control(2, InputRole::Button));
        let pos = Track::Position(1);
        m.begin_at((), |_| false, now);
        m.sample_node(a, pos, 0.);
        m.sample_node(b, pos, 1.);
        m.sample_node(b, Track::Press(1), 1.);
        tree.begin();
        tree.visit(None, Identity::Control(2, InputRole::Button));
        tree.finish();
        let c = tree.visit(None, Identity::Control(3, InputRole::Button));
        assert_eq!(a.slot(), c.slot());
        m.begin_at((), |_| false, now);
        assert_eq!(m.sample_node(c, pos, 1.), 1.);
        assert_eq!(m.sample_node(b, pos, 0.), 1.);
        m.begin_at((), |_| false, now + Duration::from_millis(30));
        assert_eq!(m.tracks.len(), 2);
        assert!((0.01..0.99).contains(&m.sample_node(b, pos, 0.)));
        assert_eq!(m.sample_node(c, pos, 1.), 1.);
    }
    #[test]
    fn slider_reversal_uses_current_value_and_fast_return() {
        let mut m = Motion::<u8, u8> {
            enabled: true,
            ..Default::default()
        };
        let now = Instant::now();
        m.begin_at(0, |_| false, now);
        let id = Track::SliderPress(2);
        assert_eq!(m.sample(id, 1.), 0.);
        m.begin_at(0, |_| false, now + Duration::from_millis(50));
        let part = m.sample(id, 1.);
        assert!(part > 0. && part < 1.);
        assert_eq!(m.sample(id, 0.), part);
        m.begin_at(0, |_| false, now + Duration::from_millis(218));
        assert_eq!(m.sample(id, 0.), 0.);
    }
}
