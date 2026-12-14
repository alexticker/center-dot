//! Drive a retained view in DIPs without a window, message loop or drawing target.
//! Input methods return commands for the caller to handle, just like a native host.
//!
//! ```
//! use fluent_ui::{layout::Track, rendering::View, testing::TestApp};
//!
//! let mut app = TestApp::new(208., 32., |_| View::row(8., [
//!     (Track::flex(1.), View::button("First", 1)),
//!     (Track::flex(1.), View::button("Second", 1)),
//! ]));
//! let second = app.node_at(1).unwrap();
//! assert!(app.focus_node(second));
//! assert_eq!(app.enter(), Some(1));
//! assert_eq!(app.tab(), app.node_at(0));
//! assert_eq!(app.click(104., 16.), None); // gap
//! ```

#[cfg(test)]
mod tests;

use crate::{
    NodeId, Pointer, WindowRuntime,
    draw::rect_f,
    input::{Navigation, Phase},
    reactive::Runtime,
    rendering::{Command, Scene, Stats, View},
    uia,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{VK_RETURN, VK_TAB};

/// One mounted scene and its window-local projection. Coordinates and sizes
/// are in DIPs. Text measurement uses DirectWrite. The test host does not
/// create a window, render target or UI Automation provider.
pub struct TestApp<A> {
    input: WindowRuntime<A>,
    scene: Scene<A>,
    width: f32,
    height: f32,
    passes: usize,
}

impl<A: Copy + PartialEq> TestApp<A> {
    pub fn new(width: f32, height: f32, build: impl FnOnce(&Runtime) -> View<A>) -> Self {
        Self::with_state(width, height, |rt| (build(rt), ())).0
    }

    /// Return test-owned state, such as signal handles, from the same build
    /// that creates the view. Resizing never calls the builder again.
    ///
    /// ```
    /// use fluent_ui::{rendering::View, testing::TestApp};
    /// let (mut app, count) = TestApp::with_state(120., 32., |rt| {
    ///     let count = rt.signal(0);
    ///     let label = count.clone();
    ///     let button = View::button("0", 1).bind_text(move || label.get().to_string());
    ///     (button, count)
    /// });
    /// if app.click(16., 16.) == Some(1) {
    ///     count.update(|n| *n += 1);
    /// }
    /// assert_eq!(app.commands()[0].label, "1");
    /// assert_eq!(app.stats().layouts, 1);
    /// assert!(!app.refresh());
    /// ```
    pub fn with_state<S>(
        width: f32,
        height: f32,
        build: impl FnOnce(&Runtime) -> (View<A>, S),
    ) -> (Self, S) {
        let input = WindowRuntime::default();
        let (view, state) = build(input.reactive());
        let mut app = Self {
            scene: Scene::new(input.reactive(), view),
            input,
            width,
            height,
            passes: 0,
        };
        app.refresh();
        (app, state)
    }

    /// Apply pending bindings and project on size, property or collection changes.
    /// Returns whether a projection ran. Zero-size views have no input targets.
    pub fn resize(&mut self, width: f32, height: f32) -> bool {
        assert!(width.is_finite() && width >= 0. && height.is_finite() && height >= 0.);
        if (width, height) == (self.width, self.height) && !self.scene.is_dirty() {
            return false;
        }
        self.width = width;
        self.height = height;
        self.input.begin_pass(true);
        self.scene.replay(
            &mut self.input,
            rect_f(0., 0., width, height),
            None,
            |_, _| {},
        );
        self.input.end_pass();
        self.passes += 1;
        true
    }

    /// Flush pending changes now. Input and command inspection also do this.
    pub fn refresh(&mut self) -> bool {
        self.resize(self.width, self.height)
    }

    /// Layout and property updates, as of the last projection.
    pub fn stats(&self) -> Stats {
        self.scene.stats()
    }

    /// Count of input projections, including the initial one.
    pub fn passes(&self) -> usize {
        self.passes
    }

    /// All drawing commands, including dividers and unregistered text.
    pub fn commands(&mut self) -> &[Command<A>] {
        self.refresh();
        self.scene.commands()
    }

    /// The same semantic projection sent to a native host, without COM.
    pub fn semantics(&mut self, key: impl Fn(A) -> String) -> Vec<uia::Node> {
        self.refresh();
        self.input.semantic_nodes(key, |_| false, |_| None)
    }

    /// Inspect the most recent projection without mutating input state.
    pub fn runtime(&self) -> &WindowRuntime<A> {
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
        self.input.navigate(code, shift)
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

    pub fn pointer(&mut self, phase: Phase, x: f32, y: f32) -> Pointer<A> {
        self.refresh();
        self.input.pointer(phase, (x, y), None, |_| false)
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
