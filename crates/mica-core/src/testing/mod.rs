//! Drive a real Element tree with an isolated, software-rendered window
//! surface. No HWND, system clipboard or global input is required.
//!
//! ```
//! use mica_core::{Element, testing::TestApp, uia::Kind};
//! let mut window = TestApp::new(140., 32., |_| Element::interactive(1,"Save",Kind::Button, |_,_,_,_| {}));
//! assert_eq!(window.click(64., 16.), Some(1));
//! ```

use crate::{
    Element, Frame, FrameStats, NodeId, Pointer, Surface, ViewContext, WindowRuntime,
    draw::{D2dCanvas, DamageSet},
    input::{Navigation, Phase},
    reactive::Runtime,
    theme::ThemePalette,
    uia,
    window::Event,
};
use std::{cell::Cell, rc::Rc, time::Duration};
use windows::Win32::{
    Foundation::RECT,
    Graphics::Gdi::{GdiFlush, GetPixel},
    UI::Input::KeyboardAndMouse::{VK_RETURN, VK_TAB},
};

type ViewFn<M, A, P> = dyn for<'m> FnMut(&'m mut M, ViewContext<A>) -> Element<'m, A, P>;

/// The model and borrowed view have the same lifetimes as in Application.
/// Signal writes schedule their own damage. Call redraw for plain model edits.
pub type TestApp<A, M = (), P = ()> = TestHost<A, M, P, ThemePalette>;

/// A component library can give its test host the same colors as its windows.
pub trait TestTheme {
    fn palette() -> ThemePalette;
}

impl TestTheme for ThemePalette {
    fn palette() -> ThemePalette {
        ThemePalette::standard(false, crate::rgb(0x005fb8))
    }
}

pub struct TestHost<A, M, P, T> {
    theme: std::marker::PhantomData<T>,
    pub model: M,
    view: Box<ViewFn<M, A, P>>,
    event: fn(&mut M, Event<A>) -> bool,
    input: WindowRuntime<A, P>,
    canvas: D2dCanvas,
    target: D2dCanvas,
    palette: ThemePalette,
    pending: Rc<Cell<Option<DamageSet>>>,
    size: (f32, f32),
    scroll: f32,
    fixed: fn(A) -> bool,
    dpi: u32,
    last: DamageSet,
    now: std::time::Instant,
    clipboard: String,
    passes: usize,
}

impl<A: Copy + PartialEq + 'static, T: TestTheme> TestHost<A, (), (), T> {
    pub fn new(
        width: f32,
        height: f32,
        mut view: impl FnMut(&Runtime) -> Element<'static, A> + 'static,
    ) -> Self {
        Self::with_model(
            width,
            height,
            (),
            move |_, env| view(&env.runtime),
            |_, _| false,
        )
    }
}

impl<A: Copy + PartialEq + 'static, M: 'static, P: Copy + PartialEq + 'static, T: TestTheme>
    TestHost<A, M, P, T>
{
    pub fn with_model(
        width: f32,
        height: f32,
        model: M,
        view: impl for<'m> FnMut(&'m mut M, ViewContext<A>) -> Element<'m, A, P> + 'static,
        event: fn(&mut M, Event<A>) -> bool,
    ) -> Self {
        let input = WindowRuntime::default();
        let pending = Rc::new(Cell::new(None::<DamageSet>));
        let wake = pending.clone();
        input.set_damage_waker(move |damage| {
            let mut areas = wake.take().unwrap_or_default();
            if let Some(d) = damage {
                areas.extend(d)
            } else {
                areas.insert(RECT {
                    left: 0,
                    top: 0,
                    right: i32::MAX,
                    bottom: i32::MAX,
                });
            }
            wake.set(Some(areas));
        });
        let mut app = Self {
            model,
            view: Box::new(view),
            event,
            input,
            canvas: D2dCanvas::new().expect("Direct2D software canvas"),
            target: D2dCanvas::new().expect("offscreen bitmap"),
            theme: std::marker::PhantomData,
            palette: T::palette(),
            pending,
            size: (0., 0.),
            scroll: 0.,
            fixed: |_| false,
            dpi: 96,
            last: Default::default(),
            passes: 0,
            now: std::time::Instant::now(),
            clipboard: String::new(),
        };
        app.resize(width, height);
        app
    }
    pub fn theme(&mut self, palette: ThemePalette, dpi: u32) {
        self.palette = palette;
        self.dpi = dpi.max(1);
        self.redraw();
    }
    /// Match Application::fixed when testing a page with pinned controls.
    pub fn set_fixed(&mut self, fixed: fn(A) -> bool) {
        self.fixed = fixed;
        self.redraw();
    }
    pub fn resize(&mut self, width: f32, height: f32) -> bool {
        assert!(width.is_finite() && width >= 0. && height.is_finite() && height >= 0.);
        if self.size == (width, height) {
            return self.refresh();
        }
        self.size = (width, height);
        self.redraw();
        true
    }
    fn pixels(&self) -> (i32, i32) {
        let scale = self.dpi as f32 / 96.;
        (
            (self.size.0 * scale).ceil() as i32,
            (self.size.1 * scale).ceil() as i32,
        )
    }
    pub fn redraw(&mut self) {
        self.request_redraw();
        self.refresh();
    }
    fn request_redraw(&self) {
        let (right, bottom) = self.pixels();
        self.pending.set(Some(
            RECT {
                right,
                bottom,
                ..Default::default()
            }
            .into(),
        ));
    }
    pub fn refresh(&mut self) -> bool {
        let Some(damage) = self.pending.take() else {
            return false;
        };
        let size = self.pixels();
        self.last = damage.clipped(size);
        // Explicit paint requests can miss the client completely. Bound
        // accessibility updates have already supplied a visible wake region.
        if size.0 > 0 && size.1 > 0 && self.last.rects().is_empty() {
            return false;
        }
        self.passes += 1;
        if size.0 == 0 || size.1 == 0 {
            self.input.begin_pass(true);
            self.input.end_pass();
            return true;
        }
        assert!(self.target.ensure_size(size.0, size.1));
        self.input
            .begin_offscreen_regions(true, self.dpi, self.last);
        self.input.clock = Some(self.now);
        let scale = self.dpi as f32 / 96.;
        assert!(self.canvas.render_regions(
            self.target.device_context(),
            size,
            self.dpi,
            Some(self.palette.window_bg),
            self.last,
            |rt, dw, _, width, height| {
                let frame = Frame::new(
                    Surface {
                        rt,
                        dw,
                        pal: &self.palette,
                    },
                    &mut self.input,
                    width,
                    height,
                    scale,
                );
                frame.show(self.scroll, self.fixed, |env| {
                    (self.view)(&mut self.model, env)
                });
            }
        ));
        self.scroll = self.input.scroll_position();
        true
    }
    pub fn dispatch(&mut self, event: Event<A>) -> bool {
        let layer = self.input.top_layer();
        if layer.is_some() && event.page_input() {
            return true;
        }
        if let Event::Activate(action) = event
            && self.input.activate_control(action)
        {
            self.redraw();
            return true;
        }
        // Choosing an item can dismiss the layer while forwarding the
        // choice to the model. Repaint even if the model declines it.
        if layer != self.input.top_layer() {
            self.request_redraw();
        }
        let runtime = self.input.reactive().clone();
        let used = runtime.window_event(|| (self.event)(&mut self.model, event), false);
        self.refresh();
        used
    }
    pub fn advance(&mut self, elapsed: Duration) {
        self.now += elapsed;
        self.input.motion.enabled = true;
        self.redraw();
    }
    pub fn set_clipboard(&mut self, text: impl Into<String>) {
        self.clipboard = text.into();
    }
    pub fn paste(&mut self, action: A) -> bool {
        self.dispatch(Event::Text(action, self.clipboard.clone()))
    }
    fn bar(&self) -> crate::ScrollBar {
        self.input.scrollbar(self.size.1, self.scroll)
    }
    fn scroll_to(&mut self, offset: f32) {
        let next = offset.clamp(0., self.bar().limit);
        if self.scroll != next {
            self.scroll = next;
            self.redraw();
        } else {
            self.refresh();
        }
    }
    fn reveal(&mut self, hit: crate::Hit<A>) {
        if !(self.fixed)(hit.action) && self.input.top_layer().is_none() {
            let area = self.input.reveal_nested(hit);
            self.scroll_to(self.bar().reveal(self.scroll, self.size.1, area));
        }
    }
    /// Route wheel movement in DIPs through nested and root viewports.
    /// Returns the distance left after all visible scroll ranges are exhausted.
    pub fn wheel(&mut self, point: (f32, f32), delta: f32) -> f32 {
        self.refresh();
        if self.input.captured() {
            return delta;
        }
        if self.input.top_layer().is_some() {
            // A downward scroll is positive in DIPs, negative in Win32.
            if delta != 0. && self.input.layer_wheel(if delta > 0. { -120 } else { 120 }) {
                self.redraw();
                return 0.;
            }
            return delta;
        }
        let rest = self.input.wheel(point, delta);
        let previous = self.scroll;
        self.scroll_to(previous + rest);
        rest - (self.scroll - previous)
    }
    pub fn snapshot(&mut self, key: impl Fn(A) -> String) -> Snapshot {
        let nodes = self.semantics(key);
        let size = self.pixels();
        let pixels = if size.0 == 0 || size.1 == 0 {
            Vec::new()
        } else {
            self.target.snapshot_pixels()
        };
        let hits = (0..)
            .map_while(|i| self.input.get(i))
            .map(|hit| hit.area)
            .collect();
        Snapshot {
            dpi: self.dpi,
            size,
            nodes,
            pixels,
            hits,
        }
    }
    pub fn last_damage(&self) -> DamageSet {
        self.last
    }
    pub fn stats(&self) -> FrameStats {
        self.input.frame_stats()
    }
    pub fn passes(&self) -> usize {
        self.passes
    }
    pub fn pixel(&self, x: i32, y: i32) -> u32 {
        let (w, h) = self.pixels();
        assert!(x >= 0 && y >= 0 && x < w && y < h);
        unsafe {
            let _ = GdiFlush();
            GetPixel(self.target.device_context(), x, y).0.swap_bytes() >> 8
        }
    }
    pub fn automation(
        &mut self,
        id: NodeId,
        request: uia::Request,
    ) -> Option<(crate::Hit<A>, uia::Request)> {
        self.refresh();
        let index = self.input.index_of(id)?;
        if !self
            .input
            .semantic_target(index, &|_| String::new(), &self.fixed, &|_| None)
            .accepts(&request)
        {
            return None;
        }
        self.input.apply_request(index, request, false)
    }
    /// Dispatch a validated provider request to the application. Requests to
    /// removed or disabled controls are rejected before invoking the model.
    pub fn request(&mut self, id: NodeId, request: uia::Request) -> bool {
        let Some((hit, request)) = self.automation(id, request) else {
            return false;
        };
        self.reveal(hit);
        let event = match request {
            uia::Request::Set(n) => Event::Set(hit.action, n),
            uia::Request::Activate => Event::Activate(hit.action),
            uia::Request::Focus => Event::Focus(Some(hit.action)),
            uia::Request::Text(s) => Event::Text(hit.action, s),
            uia::Request::TextSelection(range, _) => Event::TextSelection(hit.action, range),
            uia::Request::Scroll | uia::Request::TextScroll(..) => {
                self.refresh();
                return true;
            }
        };
        self.dispatch(event);
        true
    }
    pub fn find(&mut self, key: impl Fn(A) -> String, id: &str) -> Option<NodeId> {
        let index = self
            .semantics(key)
            .iter()
            .position(|node| node.automation_id() == id)?;
        self.node_at(index)
    }
    /// The same semantic projection sent to a native host, without COM.
    pub fn semantics(&mut self, key: impl Fn(A) -> String) -> Vec<uia::Node> {
        self.refresh();
        self.input.semantic_nodes(key, self.fixed, |_| None)
    }

    /// Inspect the most recent projection without mutating input state.
    pub fn runtime(&self) -> &WindowRuntime<A, P> {
        &self.input
    }

    /// Index into the most recent projection, including accessible, passive
    /// labels. Call [Self::refresh] after changing a keyed collection before
    /// inspecting its new order. Retained controls keep their [NodeId].
    pub fn node_at(&self, index: usize) -> Option<NodeId> {
        self.input.node_at(index)
    }

    pub fn focused_node(&self) -> Option<NodeId> {
        self.input.focused_node()
    }

    pub fn focus_node(&mut self, id: NodeId) -> bool {
        self.refresh();
        self.input.focus_node(id)
    }

    pub fn key(&mut self, code: u32, shift: bool) -> Navigation<A> {
        self.refresh();
        let layer = self.input.top_layer();
        if layer.is_none()
            && self.dispatch(Event::Key {
                code,
                shift,
                ctrl: false,
            })
        {
            return Navigation::Handled;
        }
        let navigation = self.input.navigate(code, shift);
        if layer != self.input.top_layer() || navigation == Navigation::Handled {
            self.request_redraw();
        }
        if matches!(
            navigation,
            Navigation::Focus(Some(_)) | Navigation::Select(_)
        ) && let Some(hit) = self.input.focused()
        {
            self.reveal(hit);
        }
        match navigation {
            Navigation::Activate(a) | Navigation::Select(a) => {
                self.dispatch(Event::Activate(a));
            }
            Navigation::Set(a, n) => {
                self.dispatch(Event::Set(a, n));
            }
            Navigation::Focus(focus) => {
                self.dispatch(Event::Focus(focus));
            }
            Navigation::Page(dir) => {
                self.scroll_to(self.scroll + dir as f32 * self.bar().page_step())
            }
            Navigation::Start => self.scroll_to(0.),
            Navigation::End => self.scroll_to(self.bar().limit),
            _ => {}
        }
        self.refresh();
        navigation
    }

    pub fn tab(&mut self) -> Option<NodeId> {
        self.key(VK_TAB.0.into(), false);
        self.focused_node()
    }

    pub fn shift_tab(&mut self) -> Option<NodeId> {
        self.key(VK_TAB.0.into(), true);
        self.focused_node()
    }

    pub fn enter(&mut self) -> Option<A> {
        match self.key(VK_RETURN.0.into(), false) {
            Navigation::Activate(action) => Some(action),
            _ => None,
        }
    }

    pub fn cancel_capture(&mut self) {
        self.input.cancel_capture();
        self.refresh();
    }

    pub fn pointer(&mut self, phase: Phase, x: f32, y: f32) -> Pointer<A> {
        self.refresh();
        let bar = self.bar();
        let layer = self.input.top_layer();
        let hover = self.input.hovered_node();
        let outcome = self
            .input
            .pointer(phase, (x, y), Some((bar, self.size.0)), self.fixed);
        if layer.is_some() && (phase != Phase::Move || hover != self.input.hovered_node()) {
            self.request_redraw();
        }
        match outcome {
            Pointer::Activate(a) => {
                self.dispatch(Event::Activate(a));
            }
            Pointer::Set(a, n) => {
                self.dispatch(Event::Set(a, n));
            }
            Pointer::Point(a, x, y) => {
                self.dispatch(Event::Point(a, x, y));
            }
            Pointer::Scroll(offset) => self.scroll_to(offset),
            Pointer::Idle => {
                self.refresh();
            }
        }
        outcome
    }

    /// Move to the point, then press and release there.
    pub fn click(&mut self, x: f32, y: f32) -> Option<A> {
        self.pointer(Phase::Move, x, y);
        self.pointer(Phase::Down, x, y);
        match self.pointer(Phase::Up, x, y) {
            Pointer::Activate(action) => Some(action),
            _ => None,
        }
    }
}

/// A detached result. Compare a partial frame with a freshly built full
/// reference, without comparing incidental allocation or runtime IDs.
pub struct Snapshot {
    pub dpi: u32,
    pub size: (i32, i32),
    pub nodes: Vec<uia::Node>,
    pub pixels: Vec<u32>,
    pub hits: Vec<crate::element::Rect>,
}
/// Coalesced automation notifications by automation ID, in tree order.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct SemanticChanges {
    pub structure: bool,
    pub focus: Option<String>,
    pub properties: Vec<String>,
}
impl Snapshot {
    /// Both frames must come from the same test window. Compare the
    /// resulting changes between independent full and incremental replays.
    pub fn changes_since(&self, prior: &Self) -> SemanticChanges {
        uia::compare_frames(prior, self)
    }

    #[track_caller]
    pub fn assert_matches(&self, other: &Self) {
        assert_eq!(self.dpi, other.dpi);
        assert_eq!(self.size, other.size);
        assert_eq!(self.hits, other.hits, "hit order or bounds");
        assert_eq!(self.nodes.len(), other.nodes.len(), "semantic node count");
        for (i, (a, b)) in self.nodes.iter().zip(&other.nodes).enumerate() {
            assert_eq!(
                a.editor.as_ref().map(|e| (&e.selection, e.policy)),
                b.editor.as_ref().map(|e| (&e.selection, e.policy)),
                "editor {i}"
            );
            assert_eq!(
                (a.collection, a.item),
                (b.collection, b.item),
                "collection {i}"
            );
            assert_eq!(
                (
                    a.automation_id(),
                    a.name(),
                    a.kind(),
                    a.bounds(),
                    a.focused(),
                    a.parent_index()
                ),
                (
                    b.automation_id(),
                    b.name(),
                    b.kind(),
                    b.bounds(),
                    b.focused(),
                    b.parent_index()
                ),
                "semantic node {i}"
            );
        }
        assert_eq!(self.pixels.len(), other.pixels.len());
        if let Some(i) = self
            .pixels
            .iter()
            .zip(&other.pixels)
            .position(|(a, b)| a != b)
        {
            let width = self.size.0 as usize;
            panic!(
                "first pixel difference at ({}, {}): {:08x} vs {:08x}",
                i % width,
                i / width,
                self.pixels[i],
                other.pixels[i]
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        draw::fill_rect,
        element::Rect,
        layout::{Constraints, Size},
        rendering::{Interaction, Retained},
    };

    #[derive(Clone, PartialEq)]
    struct Toggle(bool);

    impl Retained for Toggle {
        type Visual = f32;

        fn measure(&self, _: Constraints) -> Size {
            Size::new(100., 24.)
        }
        fn describe(&self) -> (String, uia::Kind) {
            ("Toggle".into(), uia::Kind::Toggle(self.0))
        }
        fn project(&self, input: &mut dyn Interaction) -> f32 {
            input.toggle(self.0).position
        }
        fn paint(&self, position: &f32, surface: Surface<'_>, mut area: Rect) {
            area.right = area.left + (area.right - area.left) * position;
            fill_rect(surface.rt, area, crate::rgb(0x336699));
        }
    }

    #[test]
    fn a_bound_animation_starts_on_the_update_frame_after_idle() {
        let mut app = TestApp::with_model(
            100.,
            100.,
            None,
            |model, env| {
                let value = model
                    .get_or_insert_with(|| env.runtime.signal(false))
                    .clone();
                Element::<u8>::stack(
                    0.,
                    [Element::bound("toggle", 1, move || Toggle(value.get()))],
                )
            },
            |_, _| false,
        );
        app.advance(Duration::ZERO);
        let background = app.pixel(90, 12);
        // No intervening paint while this window sits idle.
        app.now += Duration::from_secs(1);
        app.model.as_ref().unwrap().set(true);
        assert!(app.refresh());
        assert_eq!(app.stats().built, 0);
        app.advance(Duration::from_millis(16));
        assert_ne!(app.pixel(10, 12), background);
        assert_eq!(app.pixel(90, 12), background);
        app.advance(Duration::from_millis(200));
        assert_ne!(app.pixel(90, 12), background);
        assert!(!app.runtime().motion.active);
    }
}
