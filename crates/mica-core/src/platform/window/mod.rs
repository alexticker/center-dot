//! Native windows sharing one UI thread. Each top-level window owns its
//! application, input state, rendering resources and accessibility tree.

mod frame;
mod hints;
pub use hints::{HintPainter, ToolTip};

/// Visual services inherited by all windows opened on this host.
#[derive(Clone, Copy)]
pub struct Appearance {
    pub palette: fn(bool) -> ThemePalette,
    pub hint: Option<fn() -> Box<dyn HintPainter>>,
}
impl Default for Appearance {
    fn default() -> Self {
        Self {
            palette: theme::current_palette,
            hint: None,
        }
    }
}
mod native;
use crate::primitives::text::Composition;
use crate::{
    Input, Pointer, ScrollBar, Ui,
    draw::*,
    motion,
    theme::{self, ThemePalette},
    uia,
};
pub use native::{run, run_many, run_with};
use std::fmt::Debug;
use windows::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::SystemServices::APPCOMMAND_BROWSER_BACKWARD,
    UI::{Controls::WM_MOUSELEAVE, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};

const TIP_TIMER: usize = 0x464C;

pub enum Event<A> {
    Activate(A),
    Back,
    Focus(Option<A>),
    Set(A, i32),
    Text(A, String),
    TextSelection(A, std::ops::Range<usize>),
    /// Materialize a requested virtual item on the UI thread.
    Realize(crate::Key, usize),
    Point(A, f32, f32),
    Key {
        code: u32,
        ctrl: bool,
        shift: bool,
    },
    Character(char),
    /// Preedit is transient. Only a commit changes the backing value.
    Composition(Composition),
    /// A press in an editor that already has focus. Return true to retain it.
    PlaceCaret {
        action: A,
        x: f32,
        y: f32,
        extend: bool,
    },
    Blur,
}
impl<A> Event<A> {
    /// Raw keyboard and navigation events belong to the page. The active
    /// layer handles its own navigation and forwards only targeted actions.
    pub(crate) fn page_input(&self) -> bool {
        matches!(
            self,
            Self::Back
                | Self::Character(_)
                | Self::Composition(_)
                | Self::PlaceCaret { .. }
                | Self::Key { .. }
        )
    }
}

pub trait Application: Sized + 'static {
    type Action: Copy + PartialEq + Debug;
    type Page: Copy + PartialEq;
    const TITLE: &'static str;
    /// Reserve F12 to toggle a paint-only layout inspector. F7 pins the
    /// pointer, F8 shows the requested damage and F9 shows element bounds.
    /// Overlay frames repaint the whole window and are excluded from presented().
    const INSPECTOR: bool = false;
    /// Client sizes in DIPs, including any custom title bar.
    const INITIAL_SIZE: (i32, i32) = (860, 630);
    const MIN_SIZE: (i32, i32) = (720, 410);
    const LEFT: f32 = 192.;
    /// Positive values extend the client area into the caption. Paint this
    /// region in DIPs and leave the upper-right system buttons unobstructed.
    const TITLE_BAR_HEIGHT: i32 = 0;
    /// Return true over title-bar controls. Other points drag the window.
    fn title_bar_hit(_x: f32, _y: f32, _width: f32) -> bool {
        false
    }
    /// Restrict wheel redraws to the scroll viewport (including the bar).
    /// Return None if any other part of the window depends on the offset.
    fn scroll_bounds(
        &self,
        _width: f32,
        _height: f32,
    ) -> Option<windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F> {
        None
    }

    fn fixed(_a: Self::Action) -> bool {
        false
    }
    fn id(a: Self::Action) -> String {
        format!("{a:?}")
    }
    fn tooltip(&self, _a: Self::Action) -> Option<&str> {
        None
    }
    /// Override to accept composition immediately on editor activation,
    /// even if WM_PAINT has not yet supplied the first caret position.
    fn editing(&self, input: &Input<Self::Action, Self::Page>) -> bool {
        input.text_caret().is_some()
    }

    /// Declare the whole window. The returned tree may borrow the model
    /// until the framework has finished layout and presentation.
    fn view(
        &mut self,
        env: crate::ViewContext<Self::Action>,
    ) -> crate::Element<'_, Self::Action, Self::Page>;
    /// Return true to consume keyboard input before default navigation.
    fn event(&mut self, ctx: &mut Context<Self>, event: Event<Self::Action>) -> bool;
    /// Observe a successful window presentation without scheduling a new frame.
    fn presented(&mut self, _report: &FrameReport) {}
}

type Modal<T> = Box<dyn FnOnce(HWND) -> Box<dyn FnOnce(&mut T)>>;
pub struct Context<T: Application> {
    pub input: Input<T::Action, T::Page>,
    pub scroll: f32,
    pub width: f32,
    pub height: f32,
    pub palette: ThemePalette,
    appearance: Appearance,
    pub locale: String,
    dark: Option<bool>,
    backdrop: bool,
    pub animate: bool,
    system_motion: bool,
    presentation: Option<Presentation>,
    hwnd: HWND,
    modal: Option<Modal<T>>,
}
impl<T: Application> Context<T> {
    pub fn toggle_inspector(&mut self) {
        if T::INSPECTOR {
            self.input.toggle_inspector();
            self.refresh();
        }
    }
    /// Apply new presentation options between frames with a full invalidation.
    pub fn set_presentation(&mut self, options: Presentation) {
        self.presentation = Some(options);
        self.refresh();
    }
    /// Force a full frame if an event changes ordinary data outside the
    /// regions already covered by its signal writes.
    pub fn refresh(&self) {
        self.input.reactive().wake(crate::damage::Damage::Full);
    }

    pub fn set_theme(&mut self, dark: Option<bool>) {
        self.dark = dark;
        self.refresh();
        self.palette =
            (self.appearance.palette)(dark.unwrap_or_else(|| !theme::system_apps_light_theme()));
        self.backdrop = apply_win11_backdrop(self.hwnd, self.palette.is_dark, false);
    }
    /// Open a native dialog only after releasing the application borrow.
    pub fn modal<R: 'static>(
        &mut self,
        run: impl FnOnce(HWND) -> R + 'static,
        complete: impl FnOnce(&mut T, R) + 'static,
    ) {
        self.modal = Some(Box::new(move |h| {
            let value = run(h);
            Box::new(move |app| complete(app, value))
        }));
    }
}
struct Host<T: Application> {
    app: T,
    invalidation: &'static str,
    tip: ToolTip<T::Action>,
    ctx: Context<T>,
    canvas: D2dCanvas,
    frames: motion::FrameQueue,
    ime: crate::ime::Ime,
    high_surrogate: Option<u16>,
    dpi: u32,
}
// Unicode windows receive supplementary characters in two WM_CHAR messages.
fn character(high: &mut Option<u16>, unit: u16) -> Option<char> {
    let previous = high.take();
    match unit {
        0xd800..=0xdbff => {
            *high = Some(unit);
            None
        }
        0xdc00..=0xdfff => char::decode_utf16([previous?, unit]).next()?.ok(),
        _ => char::from_u32(u32::from(unit)),
    }
}
fn repaint(h: HWND) {
    unsafe {
        let _ = InvalidateRect(Some(h), None, false);
    }
}
fn pressed(k: VIRTUAL_KEY) -> bool {
    unsafe { GetKeyState(k.0 as i32) < 0 }
}
impl<T: Application> Host<T> {
    fn dispatch(&mut self, e: Event<T::Action>) -> bool {
        if matches!(e, Event::Back) {
            self.cancel_composition();
        }
        if matches!(e, Event::Focus(_) | Event::Blur | Event::Back) {
            self.high_surrogate = None;
        }
        if self.ctx.input.top_layer().is_some() && e.page_input() {
            return true;
        }
        if let Event::Activate(a) = e
            && self.ctx.input.activate_control(a)
        {
            repaint(self.ctx.hwnd);
            return true;
        }
        let rt = self.ctx.input.reactive().clone();
        let fallback = !matches!(e, Event::Key { .. });
        let old = (self.ctx.scroll, self.ctx.input.focus, self.ctx.animate);
        rt.window_event(
            || {
                let handled = self.app.event(&mut self.ctx, e);
                if old != (self.ctx.scroll, self.ctx.input.focus, self.ctx.animate) {
                    self.ctx.refresh();
                }
                handled
            },
            fallback,
        )
    }
    fn bar(&self) -> ScrollBar {
        self.ctx.input.scrollbar(self.ctx.height, self.ctx.scroll)
    }
    fn paint(&mut self, dc: HDC, dirty: DamageSet) {
        let h = self.ctx.hwnd;
        let mut rc = RECT::default();
        unsafe {
            let _ = GetClientRect(h, &mut rc);
        }
        if rc.right < 1 || rc.bottom < 1 {
            return;
        }
        let scale = self.dpi as f32 / 96.;
        self.ctx.width = rc.right as f32 / scale;
        self.ctx.height = rc.bottom as f32 / scale;
        let offset = self.ctx.scroll;
        if let Some(options) = self.ctx.presentation.take() {
            self.canvas.configure(options);
        }
        self.canvas.set_locale(&self.ctx.locale);
        let input = &mut self.ctx.input;
        let pal = &self.ctx.palette;
        input.motion.enabled = self.ctx.animate && self.ctx.system_motion;
        self.tip.set_locale(&self.ctx.locale);
        let mut delay = None;
        let had_tip = self.tip.visible();
        let presented = self.canvas.render_window(
            WindowTarget {
                hwnd: Some(h),
                dc,
                size: (rc.right, rc.bottom),
                dpi: self.dpi,
                background: (pal.high_contrast || !self.ctx.backdrop).then_some(pal.window_bg),
            },
            dirty,
            |rt, dw, _, width, height, regions| {
                input.begin_paint_regions(h, self.dpi, regions);
                let mut ui = Ui {
                    rt,
                    dw,
                    width,
                    height,
                    scale,
                    pal,
                    input,
                    left: T::LEFT,
                    padding: 24.,
                };
                if T::INSPECTOR && ui.input.inspector_enabled() {
                    ui.inspect_view(T::fixed, |ui| {
                        ui.show(offset, T::fixed, |env| self.app.view(env))
                    });
                } else {
                    ui.show(offset, T::fixed, |env| self.app.view(env));
                }
                if ui.input.inspector_enabled()
                    || ui.input.top_layer().is_some()
                    || unsafe { GetFocus() } != h
                {
                    self.tip.reset();
                } else {
                    delay = self.tip.paint(&ui, T::fixed, |a| self.app.tooltip(a));
                }
            },
        );
        if !presented {
            if self.canvas.take_recovery_redraw() {
                repaint(h);
            }
            return;
        }
        unsafe {
            if let Some(ms) = delay {
                SetTimer(Some(h), TIP_TIMER, ms, None);
            } else {
                let _ = KillTimer(Some(h), TIP_TIMER);
            }
        }
        if had_tip != self.tip.visible() && dirty.rects() != [rc] {
            // The timer can expire during a small animation frame. Its
            // rounded hint and shadow may extend beyond the dirty tile.
            repaint(h);
        }
        self.ctx.scroll = input.scroll_position();
        input.publish_with_help(h, self.dpi, T::id, T::fixed, |a| self.app.tooltip(a));
        input.schedule_frame(&self.frames);
        let caret = if input.top_layer().is_none() && unsafe { GetFocus() } == h {
            input.text_caret()
        } else {
            None
        };
        self.ime.set_caret(h, caret);
        self.canvas.record_work(input.frame_stats());
        if !input.inspector_enabled() {
            self.app.presented(self.canvas.report());
        }
    }
    fn reveal(&mut self, hit: crate::Hit<T::Action>) {
        if !T::fixed(hit.action) && self.ctx.input.top_layer().is_none() {
            let area = self.ctx.input.reveal_nested(hit);
            self.ctx.scroll = self.bar().reveal(self.ctx.scroll, self.ctx.height, area);
        }
    }
    fn focus(&mut self, action: Option<T::Action>) {
        self.ctx.input.focus = action;
        if let Some(hit) = self.ctx.input.focused() {
            self.reveal(hit);
        }
        self.dispatch(Event::Focus(action));
    }
    fn key(&mut self, code: u32) -> bool {
        if code == 27 && self.tip.dismiss() {
            repaint(self.ctx.hwnd);
            return true;
        }
        use crate::input::Navigation;
        let shift = pressed(VK_SHIFT);
        if self.ctx.input.top_layer().is_none()
            && self.dispatch(Event::Key {
                code,
                ctrl: pressed(VK_CONTROL),
                shift,
            })
        {
            return true;
        }
        match self.ctx.input.navigate(code, shift) {
            Navigation::Pass => return false,
            Navigation::Handled => {}
            Navigation::Focus(action) => self.focus(action),
            Navigation::Activate(a) => {
                self.dispatch(Event::Activate(a));
                return true;
            }
            Navigation::Select(a) => {
                self.dispatch(Event::Activate(a));
                self.focus(Some(a));
            }
            Navigation::Set(a, v) => {
                self.dispatch(Event::Set(a, v));
                return true;
            }
            Navigation::Page(dir) => self.ctx.scroll += dir as f32 * self.bar().page_step(),
            Navigation::Start => self.ctx.scroll = 0.,
            Navigation::End => self.ctx.scroll = self.bar().limit,
        }
        repaint(self.ctx.hwnd);
        true
    }
    fn access(&mut self) {
        let h = self.ctx.hwnd;
        let Some((index, request)) = self.ctx.input.checked_request(h, T::id) else {
            return;
        };
        if !matches!(request, uia::Request::Scroll | uia::Request::TextScroll(..)) {
            self.cancel_composition();
        }
        let Some((hit, request)) = self.ctx.input.apply_request(index, request, false) else {
            return;
        };
        let a = hit.action;
        let old_scroll = self.ctx.scroll;
        self.reveal(hit);
        if self.ctx.scroll != old_scroll {
            repaint(h);
        }
        match request {
            uia::Request::Scroll | uia::Request::TextScroll(..) => repaint(h),
            uia::Request::Focus => {
                unsafe {
                    let _ = SetFocus(Some(h));
                }
                self.focus(Some(a));
            }
            uia::Request::Set(v) => {
                self.dispatch(Event::Set(a, v));
            }
            uia::Request::Text(s) => {
                self.dispatch(Event::Text(a, s));
            }
            uia::Request::TextSelection(range, _) => {
                self.dispatch(Event::TextSelection(a, range));
            }
            uia::Request::Activate => {
                self.dispatch(Event::Activate(a));
            }
        }
    }
    fn cancel_composition(&mut self) {
        if self.ime.cancel(self.ctx.hwnd) {
            self.dispatch(Event::Composition(Composition::Cancel));
        }
    }
    fn handle(&mut self, msg: u32, w: WPARAM, l: LPARAM) -> bool {
        let h = self.ctx.hwnd;
        match msg {
            WM_IME_STARTCOMPOSITION | WM_IME_COMPOSITION | WM_IME_ENDCOMPOSITION => {
                if !self.ime.composing()
                    && (self.ctx.input.top_layer().is_some() || !self.app.editing(&self.ctx.input))
                {
                    return false;
                }
                let Some(events) = self.ime.message(h, msg, w, l) else {
                    return false;
                };
                self.high_surrogate = None;
                for event in events {
                    self.dispatch(Event::Composition(event));
                }
            }
            uia::ACTION => self.access(),
            uia::REALIZE => {
                if let Some((key, index)) = self.ctx.input.take_realization(h)
                    && self.ctx.input.top_layer().is_none()
                {
                    self.dispatch(Event::Realize(key, index));
                }
            }
            WM_SETTINGCHANGE
            | WM_THEMECHANGED
            | WM_DWMCOLORIZATIONCOLORCHANGED
            | WM_SYSCOLORCHANGE => {
                self.ctx.set_theme(self.ctx.dark);
                self.ctx.system_motion = motion::enabled();
                repaint(h);
            }
            WM_FONTCHANGE => {
                self.canvas.clear_resources();
                repaint(h);
            }
            WM_SIZE | WM_SETFOCUS => repaint(h),
            WM_TIMER if w.0 == TIP_TIMER => {
                unsafe {
                    let _ = KillTimer(Some(h), TIP_TIMER);
                }
                repaint(h);
            }
            WM_MOUSEWHEEL if self.ctx.input.top_layer().is_some() => {
                if !self.ctx.input.captured() && self.ctx.input.layer_wheel((w.0 >> 16) as i16) {
                    repaint(h);
                }
            }
            WM_MOUSEWHEEL if !self.ctx.input.captured() => {
                let delta = -(f32::from((w.0 >> 16) as i16)) * 48. / WHEEL_DELTA as f32;
                let delta = self.ctx.input.wheel_message(h, l, self.dpi, delta);
                let next = (self.ctx.scroll + delta).clamp(0., self.bar().limit);
                if next != self.ctx.scroll {
                    self.ctx.scroll = next;
                    let input = &mut self.ctx.input;
                    if let Some(area) = self.app.scroll_bounds(self.ctx.width, self.ctx.height)
                        && !self.tip.visible()
                        && !input.scroll_hover
                    {
                        if let Some(id) = input.hovered_node() {
                            crate::platform::wake::invalidate(h, input.node_damage(id));
                        }
                        input.invalidate(area);
                    } else {
                        repaint(h);
                    }
                    input.mouse_leave();
                }
            }
            WM_LBUTTONUP | WM_LBUTTONDOWN | WM_MOUSEMOVE => {
                let scale = self.dpi as f32 / 96.;
                let xy = (l.0 as i16 as f32 / scale, (l.0 >> 16) as i16 as f32 / scale);
                if T::INSPECTOR && self.ctx.input.inspector_pointer(Some(xy)) {
                    // Schedule an overlay-only update without adding a fake
                    // rectangle to the application's invalidation region.
                    unsafe {
                        let _ = RedrawWindow(Some(h), None, None, RDW_INTERNALPAINT);
                    }
                }
                let open = self.ctx.input.top_layer().is_some();
                let scroll = (!open).then(|| (self.bar(), self.ctx.width));
                let previous = self.ctx.input.hovered_node();
                if msg == WM_LBUTTONDOWN && !open {
                    self.cancel_composition();
                    if let Some(hit) = self.ctx.input.at(xy.0, xy.1, T::fixed)
                        && self.ctx.input.focus == Some(hit.action)
                        && self.ctx.input.text_caret().is_some()
                        && self.dispatch(Event::PlaceCaret {
                            action: hit.action,
                            x: xy.0,
                            y: xy.1,
                            extend: pressed(VK_SHIFT),
                        })
                    {
                        return true;
                    }
                    self.ime.set_caret(h, None);
                }
                let result = self.ctx.input.mouse(h, msg, xy, scroll, T::fixed);
                if self.tip.visible() && previous != self.ctx.input.hovered_node() {
                    // The old hint extends outside its anchor.
                    repaint(h);
                }
                if msg == WM_LBUTTONDOWN && !open && !matches!(result, Pointer::Scroll(_)) {
                    self.dispatch(Event::Focus(None));
                }
                match result {
                    Pointer::Activate(a) => {
                        self.dispatch(Event::Activate(a));
                    }
                    Pointer::Set(a, v) => {
                        self.dispatch(Event::Set(a, v));
                    }
                    Pointer::Point(a, x, y) => {
                        self.dispatch(Event::Point(a, x, y));
                    }
                    Pointer::Scroll(s) => {
                        self.ctx.scroll = s;
                        repaint(h);
                    }
                    Pointer::Idle => {}
                }
            }
            WM_MOUSELEAVE => {
                if T::INSPECTOR {
                    self.ctx.input.inspector_pointer(None);
                }
                self.ctx.input.mouse_leave();
                repaint(h);
            }
            WM_CAPTURECHANGED => {
                self.ctx.input.cancel_capture();
                repaint(h);
            }
            WM_KILLFOCUS => {
                self.cancel_composition();
                self.ime.set_caret(h, None);
                self.tip.reset();
                self.ctx.input.dismiss_layers();
                self.ctx.input.cancel_capture();
                self.dispatch(Event::Blur);
                return false;
            }
            WM_SYSKEYDOWN if pressed(VK_MENU) && self.ctx.input.alt_key(w.0 as u32) => {
                repaint(h);
            }
            WM_SYSKEYDOWN if w.0 == VK_LEFT.0 as usize && pressed(VK_MENU) => {
                return self.dispatch(Event::Back);
            }
            WM_APPCOMMAND if (l.0 as u32 >> 16) & 0xfff == APPCOMMAND_BROWSER_BACKWARD.0 => {
                return self.dispatch(Event::Back);
            }
            WM_KEYDOWN if self.ime.composing() || w.0 == VK_PROCESSKEY.0 as usize => return false,
            WM_KEYDOWN
                if T::INSPECTOR && self.ctx.input.inspector_key(w.0, l.0 & (1 << 30) != 0) =>
            {
                if w.0 != VK_F12.0 as usize && self.ctx.input.inspector_enabled() {
                    unsafe {
                        let _ = RedrawWindow(Some(h), None, None, RDW_INTERNALPAINT);
                    }
                } else {
                    repaint(h)
                }
            }
            WM_KEYDOWN => return self.key(w.0 as u32),
            WM_CHAR => {
                if self.ctx.input.top_layer().is_some() {
                    self.high_surrogate = None;
                    return true;
                }
                if let Some(ch) = character(&mut self.high_surrogate, w.0 as u16)
                    && !ch.is_control()
                {
                    self.dispatch(Event::Character(ch));
                }
            }
            _ => return false,
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::{Event, character};
    #[test]
    fn wm_char_combines_surrogates_and_recovers_from_incomplete_pairs() {
        let mut high = None;
        let text: String = [0xde00, 0xd83d, 0xde00, 0xd83d, 0x4e2d, 0xde00]
            .into_iter()
            .filter_map(|u| character(&mut high, u))
            .collect();
        assert_eq!(text, "😀中");
        assert!(high.is_none());
    }

    #[test]
    fn a_modal_layer_blocks_raw_page_input_but_keeps_targeted_actions() {
        assert!(Event::<u8>::Character('a').page_input());
        assert!(Event::<u8>::Back.page_input());
        assert!(
            Event::<u8>::Key {
                code: 13,
                ctrl: false,
                shift: false
            }
            .page_input()
        );
        assert!(!Event::Activate(1).page_input());
        assert!(!Event::Text(1, "a".into()).page_input());
        assert!(!Event::Set(1, 5).page_input());
        assert!(!Event::<u8>::Blur.page_input());
    }
}
