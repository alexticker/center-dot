#![windows_subsystem = "windows"]

mod autostart;
use center_dot::{config, mark};
mod color;
mod desktop;
mod draw;
mod edit;
mod icon;
mod island;
mod motion;
mod popup;

mod theme;
mod ui;
mod update;

use config::{Config, Shortcut};
use desktop::{Screen, monitors, selected, workarea};
use draw::{D2dCanvas, apply_win11_backdrop};
use std::cell::RefCell;
use ui::{Action, HEIGHT, Input, MENU_H, MENU_W, Painter, View, WIDTH};
use windows::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::{LibraryLoader::GetModuleHandleW, Threading::CreateMutexW},
    UI::{
        Controls::WM_MOUSELEAVE, HiDpi::*, Input::KeyboardAndMouse::*, Shell::NIN_SELECT,
        WindowsAndMessaging::*,
    },
};
use windows_core::{HSTRING, PCWSTR, Result, w};

const CLASS: PCWSTR = w!("CenterDot.Settings");
const OPEN: u32 = WM_APP + 2;
const RELOAD: u32 = WM_APP + 4;
const STARTUP_ERROR: u32 = WM_APP + 5;
const SAVE_TIMER: usize = 1;
const SHELL_TIMER: usize = 2;
const KEY_SELECT: u32 = NIN_SELECT | 1;

thread_local! { static APP:RefCell<Option<App>>=const{ RefCell::new(None) }; }

struct App {
    main: HWND,
    menu: HWND,
    dot: HWND,
    user: Input,
    frames: std::sync::mpsc::SyncSender<()>,
    popup: Input,
    slide: Option<popup::Slide>,
    view: View,
    xaml: Option<island::Host>,
    updates: update::Updates,
    cfg: Config,
    screens: Vec<Screen>,
    palette: theme::ThemePalette,
    canvas: D2dCanvas,
    caption_icon: Option<HICON>,
    task_icon: Option<HICON>,
    taskbar: u32,
    dirty: bool,
}

fn repaint(hwnd: HWND) {
    unsafe {
        let _ = InvalidateRect(Some(hwnd), None, false);
    }
}
fn hide(hwnd: HWND) {
    unsafe {
        let _ = ShowWindow(hwnd, SW_HIDE);
    }
}
fn reveal(hwnd: HWND) {
    unsafe {
        let _ = ShowWindow(
            hwnd,
            if IsIconic(hwnd).as_bool() {
                SW_RESTORE
            } else {
                SW_SHOW
            },
        );
        let _ = SetForegroundWindow(hwnd);
    }
    repaint(hwnd);
}
fn notify(target: HWND, msg: u32, value: usize) {
    unsafe {
        let _ = PostMessageW(Some(target), msg, WPARAM(value), LPARAM(0));
    }
}
fn pressed(vk: VIRTUAL_KEY) -> bool {
    unsafe { GetKeyState(vk.0 as i32) < 0 }
}
fn shortcut(key: u32) -> Shortcut {
    let mods =
        pressed(VK_MENU) as u32 + 2 * pressed(VK_CONTROL) as u32 + 4 * pressed(VK_SHIFT) as u32;
    Shortcut { mods, key }
}
fn dip(hwnd: HWND) -> u32 {
    unsafe { GetDpiForWindow(hwnd).max(96) }
}
fn client(hwnd: HWND) -> RECT {
    let mut r = RECT::default();
    unsafe {
        let _ = GetClientRect(hwnd, &mut r);
    }
    r
}

fn settings_style() -> WINDOW_STYLE {
    WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN
}

fn settings_bounds(width: i32, height: i32, dpi: u32) -> Result<POINT> {
    let px = |v: i32| (v * dpi as i32 + 48) / 96;
    let mut r = RECT {
        right: px(width),
        bottom: px(height),
        ..Default::default()
    };
    unsafe {
        AdjustWindowRectExForDpi(&mut r, settings_style(), false, WS_EX_APPWINDOW, dpi)?;
    }
    Ok(POINT {
        x: r.right - r.left,
        y: r.bottom - r.top,
    })
}

impl App {
    fn input(&mut self, h: HWND) -> &mut Input {
        if h == self.menu {
            &mut self.popup
        } else {
            &mut self.user
        }
    }
    fn draw_dpi(&self, h: HWND) -> u32 {
        let r = client(h);
        if h == self.menu {
            return dip(h)
                .min(((r.right * 96 + MENU_W / 2) / MENU_W).max(1) as u32)
                .min(((r.bottom * 96 + MENU_H / 2) / MENU_H).max(1) as u32);
        }
        // Only scale down on displays too narrow for the minimum layout.
        dip(h).min(((r.right * 96 + ui::MIN_WIDTH / 2) / ui::MIN_WIDTH).max(1) as u32)
    }

    fn viewport(&self) -> (f32, f32) {
        let r = client(self.main);
        let scale = self.draw_dpi(self.main) as f32 / 96.;
        (r.right as f32 / scale, r.bottom as f32 / scale)
    }

    fn resize(&mut self) {
        let dpi = self.draw_dpi(self.main);
        let (_, height) = self.viewport();
        if let Some(p) = &mut self.view.picker
            && let Some(island) = &p.island
            && (height < island::MIN_CLIENT_HEIGHT
                || dpi != dip(self.main)
                || island.position(dpi).is_err())
        {
            p.sync_native();
            p.island = None;
            self.user.focus = Some(Action::Hex);
            unsafe {
                let _ = SetFocus(Some(self.main));
            }
        }
        self.user.hover = None;
        repaint(self.main);
    }

    fn scroll_to(&mut self, offset: f32) {
        let bar = self.view.scrollbar(self.viewport().1);
        self.view.scroll = offset.clamp(0., bar.limit);
        self.user.hover = None;
        repaint(self.main);
    }

    fn paint(&mut self, h: HWND, dc: HDC) {
        let r = client(h);
        if r.right < 1 || r.bottom < 1 {
            return;
        }
        let is_menu = h == self.menu;
        let dpi = self.draw_dpi(h);
        if !is_menu {
            let height = r.bottom as f32 * 96. / dpi as f32;
            self.view.scroll = self.view.scroll.min(self.view.scrollbar(height).limit);
        }
        let input = if is_menu {
            &mut self.popup
        } else {
            &mut self.user
        };
        let p = &self.palette;
        self.canvas
            .render(dc, r.right, r.bottom, dpi, |rt, dw, _, width, height| {
                let mut painter = Painter {
                    rt,
                    dw,
                    pal: p,
                    input,
                    width,
                    height,
                    scale: dpi as f32 / 96.,
                };
                if is_menu {
                    painter.menu(&self.cfg, &self.view)
                } else {
                    painter.settings(&self.cfg, &self.view, &self.screens)
                }
            });
        if !is_menu && input.motion.active {
            let _ = self.frames.try_send(());
        }
    }
    fn theme(&mut self) {
        self.user.motion.enabled = motion::enabled();
        self.palette = theme::current_palette(self.cfg.theme);
        apply_win11_backdrop(self.main, self.palette.is_dark, false);
        apply_win11_backdrop(self.menu, self.palette.is_dark, true);
        self.refresh_icon();
        repaint(self.main);
        repaint(self.menu);
    }
    fn refresh_icon(&mut self) {
        let dpi = dip(self.main);
        let small = unsafe { GetSystemMetricsForDpi(SM_CXSMICON, dpi) }.clamp(16, 64);
        let task = ((24 * dpi + 48) / 96) as i32;
        for (kind, px, light, slot) in [
            (
                ICON_SMALL,
                small,
                !self.palette.is_dark,
                &mut self.caption_icon,
            ),
            (
                ICON_BIG,
                task,
                theme::system_taskbar_light_theme(),
                &mut self.task_icon,
            ),
        ] {
            if let Ok(icon) = icon::load(px, light, true) {
                unsafe {
                    SendMessageW(
                        self.main,
                        WM_SETICON,
                        Some(WPARAM(kind as usize)),
                        Some(LPARAM(icon.0 as isize)),
                    );
                    if let Some(old) = slot.replace(icon) {
                        let _ = DestroyIcon(old);
                    }
                }
            }
        }
    }
    fn tray(&self, add: bool) {
        let ok = desktop::tray(self.main, self.view.visible, &self.cfg, add).is_ok();
        unsafe {
            if ok {
                let _ = KillTimer(Some(self.main), SHELL_TIMER);
            } else {
                SetTimer(Some(self.main), SHELL_TIMER, 3000, None);
            }
        }
    }
    fn overlay(&mut self) {
        let mut preview = self.cfg.clone();
        if let Some(p) = &self.view.picker {
            p.apply(&mut preview.style);
        }
        self.view.overlay_ok = desktop::overlay(
            self.dot,
            selected(&self.screens, &self.cfg),
            &preview,
            self.view.visible,
        )
        .is_ok();
        repaint(self.main);
    }
    fn sync_key(&mut self) {
        self.view.recording = false;
        unsafe {
            let _ = UnregisterHotKey(Some(self.main), 1);
            self.view.key_ok = self.cfg.shortcut.is_none_or(|s| {
                RegisterHotKey(
                    Some(self.main),
                    1,
                    HOT_KEY_MODIFIERS(s.mods) | MOD_NOREPEAT,
                    s.key,
                )
                .is_ok()
            });
        }
        repaint(self.main);
    }
    fn save(&mut self) {
        unsafe {
            let _ = KillTimer(Some(self.main), SAVE_TIMER);
        }
        if self.dirty {
            self.view.saved = self.cfg.save().is_ok();
            self.dirty = !self.view.saved;
            repaint(self.main);
        }
    }
    fn changed(&mut self) {
        self.dirty = true;
        unsafe {
            SetTimer(Some(self.main), SAVE_TIMER, 250, None);
        }
        self.overlay();
    }
    fn action(&mut self, a: Action) {
        use Action::*;
        hide(self.menu);
        if self.view.recording && a != Record {
            self.sync_key();
        }
        let old = self.cfg.clone();
        match a {
            Show => {
                self.view.visible = !self.view.visible;
                self.overlay();
                self.tray(false);
            }
            Page(page) => {
                self.view.page = page;
                self.view.scroll = 0.;
                self.user.focus = None;
                self.user.hover = None;
            }
            Zoom => self.view.zoom = !self.view.zoom,
            Background => self.view.light = !self.view.light,
            Shape(s) if self.cfg.style.shape == s => {}
            Shape(s) => {
                self.cfg.style.shape = s;
                if s == config::Shape::Bullseye && self.cfg.style.size < 8 {
                    self.cfg.style.size = 10;
                }
                if s == config::Shape::Ring && self.cfg.style.size < 6 {
                    self.cfg.style.size = 8;
                }
            }
            Color(rgb) => self.cfg.style.color = rgb,
            Picker(border) => {
                let mut picker = color::Picker::new(&self.cfg.style, border);
                let dpi = self.draw_dpi(self.main);
                if dpi == dip(self.main) && self.viewport().1 >= island::MIN_CLIENT_HEIGHT {
                    if self.xaml.is_none() {
                        self.xaml = island::Host::new(self.main).ok();
                    }
                    if let Some(host) = &mut self.xaml {
                        picker.island = host
                            .open(dpi, self.palette.is_dark, self.cfg.english, picker.original)
                            .ok();
                    }
                }
                self.user.focus = picker.island.is_none().then_some(Hex);
                self.view.picker = Some(picker);
                self.user.hits.clear();
                self.user.hover = None;
            }
            Hue | Spectrum => {}
            Hex => {
                if let Some(p) = &mut self.view.picker {
                    p.hex.selected = true;
                    self.user.focus = Some(Hex);
                }
            }
            Accept | Cancel => {
                if a == Accept && self.view.picker.as_ref().is_some_and(|p| !p.valid()) {
                    return;
                }
                if let Some(mut p) = self.view.picker.take() {
                    if p.island.is_some() {
                        unsafe {
                            let _ = SetFocus(Some(self.main));
                        }
                    }
                    if a == Accept {
                        p.sync_native();
                        p.apply(&mut self.cfg.style);
                    }
                    self.user.focus = None;
                    self.user.hover = None;
                    self.user.hits.clear();
                    self.overlay();
                }
            }
            Step(f, d) => {
                let (lo, hi) = f.slider_bounds();
                f.set(&mut self.cfg, (f.get(&old) + d).clamp(lo, hi));
            }
            Slide(_) => {}
            Number(f) => {
                self.user.focus = Some(a);
                self.view.number = Some((f, edit::Edit::new(f.get(&self.cfg).to_string())));
            }
            Reset => self.cfg.style = Default::default(),
            Monitor(delta) => {
                let index = self
                    .screens
                    .iter()
                    .position(|m| m.name == self.cfg.monitor)
                    .unwrap_or(0);
                let index = (index as i32 + delta).rem_euclid(self.screens.len() as i32);
                self.cfg.monitor = self.screens[index as usize].name.clone();
            }
            Center => {
                self.cfg.x = 0;
                self.cfg.y = 0;
            }
            Launch => {
                if autostart::set_enabled(!self.view.launch) {
                    self.view.launch = !self.view.launch;
                } else {
                    notify(self.main, STARTUP_ERROR, 0);
                }
            }
            AutoCheck => self.cfg.auto_check_updates = !self.cfg.auto_check_updates,
            CheckUpdate | InstallUpdate => {
                if (a == InstallUpdate) != matches!(self.view.update, update::State::Available(_)) {
                    return;
                }
                self.save();
                self.updates.start(self.main, &mut self.view.update, false);
            }
            StartShown => self.cfg.show_at_launch = !self.cfg.show_at_launch,
            Theme(mode) => {
                self.cfg.theme = mode;
                self.theme();
            }
            English(e) => {
                self.cfg.english = e;
                self.tray(false);
            }
            Record => {
                if self.view.recording {
                    self.sync_key();
                } else {
                    unsafe {
                        let _ = UnregisterHotKey(Some(self.main), 1);
                    }
                    self.view.recording = true;
                }
            }
            ClearKey | ResetKey => {
                self.cfg.shortcut = if a == ResetKey {
                    Config::default().shortcut
                } else {
                    None
                };
                self.sync_key();
            }
            Open => reveal(self.main),
            Exit => unsafe {
                PostQuitMessage(0);
            },
        }
        if self.cfg != old {
            self.changed();
        }
        repaint(self.main);
    }
    fn adjust(&mut self, hit: ui::Hit, x: f32, y: f32) {
        if let Some(p) = &mut self.view.picker {
            let r = hit.area;
            let u = (x - r.left) / (r.right - r.left);
            match hit.action {
                Action::Spectrum => p.select(p.hue, u, (r.bottom - y) / (r.bottom - r.top)),
                Action::Hue => p.select(u, p.saturation, p.value),
                _ => return,
            }
            self.overlay();
            return;
        }
        if let Action::Slide(f) = hit.action {
            let value = hit.value(x);
            if value != f.get(&self.cfg) {
                f.set(&mut self.cfg, value);
                self.changed();
            }
        }
    }
    fn mouse(&mut self, h: HWND, msg: u32, l: LPARAM) {
        let scale = self.draw_dpi(h) as f32 / 96.;
        let x = l.0 as i16 as f32 / scale;
        let y = (l.0 >> 16) as i16 as f32 / scale;
        if h == self.main && self.view.picker.is_none() {
            let (width, height) = self.viewport();
            let bar = self.view.scrollbar(height);
            if msg == WM_LBUTTONDOWN && x >= width - 18. && bar.limit > 0. {
                self.view.scroll_grab = Some(bar.grab(y));
                unsafe {
                    SetCapture(h);
                }
            }
            if let Some(grab) = self.view.scroll_grab {
                self.scroll_to(bar.offset(y, grab));
                if msg == WM_LBUTTONUP {
                    self.view.scroll_grab = None;
                    unsafe {
                        let _ = ReleaseCapture();
                    }
                }
                return;
            }
        }
        let input = self.input(h);
        let hit = input.at(x, y);
        let over = hit.map(|h| h.action);
        if over != input.hover {
            input.hover = over;
            repaint(h);
        }
        match msg {
            WM_MOUSEMOVE => {
                let mut t = TRACKMOUSEEVENT {
                    cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: h,
                    dwHoverTime: 0,
                };
                unsafe {
                    let _ = TrackMouseEvent(&mut t);
                }
                if let Some(held) = input.down {
                    self.adjust(held, x, y);
                }
            }
            WM_LBUTTONDOWN => {
                if h == self.main {
                    self.finish_number(true);
                }
                let input = self.input(h);
                input.focus = None;
                input.down = hit;
                if let Some(hit) = hit {
                    unsafe {
                        SetCapture(h);
                    }
                    self.adjust(hit, x, y);
                }
                repaint(h);
            }
            WM_LBUTTONUP => {
                let held = input.down.take();
                unsafe {
                    let _ = ReleaseCapture();
                }
                if let Some(held) = held {
                    if matches!(
                        held.action,
                        Action::Slide(_) | Action::Spectrum | Action::Hue
                    ) {
                        self.adjust(held, x, y);
                    } else if Some(held.action) == over {
                        self.action(held.action);
                    }
                }
                repaint(h);
            }
            _ => {}
        }
    }

    fn finish_number(&mut self, apply: bool) {
        if let Some((f, e)) = self.view.number.take()
            && apply
            && let Ok(n) = e.text.parse::<i32>()
            && n != f.get(&self.cfg)
        {
            f.set(&mut self.cfg, n);
            self.changed();
        }
    }
    fn type_text(&mut self, text: &str) {
        if let Some(p) = &mut self.view.picker
            && self.user.focus == Some(Action::Hex)
        {
            p.insert(text);
            self.overlay();
        }
        if let Some((field, e)) = &mut self.view.number {
            e.number(text, field.bounds().0 < 0);
        }
        repaint(self.main);
    }
    fn picker_key(&mut self, key: u32) -> bool {
        use Action::*;
        let Some(p) = &mut self.view.picker else {
            return false;
        };
        let focus = self.user.focus;
        match key {
            27 => self.action(Cancel),
            9 => return false,
            13 => self.action(if focus == Some(Cancel) {
                Cancel
            } else {
                Accept
            }),
            32 if matches!(focus, Some(Accept | Cancel)) => return false,
            65 if focus == Some(Hex) && pressed(VK_CONTROL) => p.hex.selected = true,
            86 if focus == Some(Hex) && pressed(VK_CONTROL) => {
                if let Some(s) = edit::paste() {
                    self.type_text(s.trim());
                }
            }
            _ if focus == Some(Hex) => {
                if p.hex.key(key) {
                    p.read_hex();
                    self.overlay();
                }
            }
            37..=40 => {
                let d = if matches!(key, 37 | 40) { -1. } else { 1. };
                match focus {
                    Some(Hue) => p.select(p.hue + d / 360., p.saturation, p.value),
                    Some(Spectrum) if key == 37 || key == 39 => {
                        p.select(p.hue, p.saturation + d / 100., p.value)
                    }
                    Some(Spectrum) => p.select(p.hue, p.saturation, p.value + d / 100.),
                    _ => return true,
                }
                self.overlay();
            }
            _ => {}
        }
        true
    }
    fn edit_key(&mut self, key: u32) -> bool {
        let Some((f, e)) = &mut self.view.number else {
            return false;
        };
        match key {
            9 | 13 | 27 => {
                self.finish_number(key != 27);
                if key == 9 {
                    return false;
                }
                self.user.focus = None;
            }
            38 | 40 => {
                let (lo, hi) = f.bounds();
                let value = e.text.parse().unwrap_or_else(|_| f.get(&self.cfg));
                *e = edit::Edit::new(
                    (value + if key == 38 { 1 } else { -1 })
                        .clamp(lo, hi)
                        .to_string(),
                );
            }
            65 if pressed(VK_CONTROL) => e.selected = true,
            86 if pressed(VK_CONTROL) => {
                if let Some(s) = edit::paste() {
                    self.type_text(s.trim());
                }
            }
            _ => {
                e.key(key);
            }
        }
        true
    }
    fn key(&mut self, h: HWND, key: u32) -> bool {
        if h == self.main && (self.picker_key(key) || self.edit_key(key)) {
            repaint(h);
            return true;
        }
        if self.view.recording && h == self.main {
            match key {
                0x1b => self.sync_key(),
                0x10..=0x12 | 0x5b | 0x5c => {}
                _ => {
                    let s = shortcut(key);
                    if s.valid() {
                        self.cfg.shortcut = Some(s);
                        self.sync_key();
                        self.changed();
                    } else {
                        self.view.key_ok = false;
                        repaint(h);
                    }
                }
            }
            return true;
        }
        let menu = h == self.menu;
        let input = self.input(h);
        match key {
            0x1b => {
                hide(h);
                self.save();
            }
            9 => {
                input.advance(if pressed(VK_SHIFT) { -1 } else { 1 });
                let focus = input.focus;
                let target = input
                    .hits
                    .iter()
                    .find(|hit| Some(hit.action) == focus)
                    .copied();
                if !menu
                    && self.view.picker.is_none()
                    && let Some(hit) = target
                    && !matches!(hit.action, Action::Page(_))
                {
                    let height = self.viewport().1;
                    if hit.area.top < 6. {
                        self.scroll_to(self.view.scroll + hit.area.top - 6.);
                    } else if hit.area.bottom > height - 6. {
                        self.scroll_to(self.view.scroll + hit.area.bottom - height + 6.);
                    }
                }
                if let Some(a @ (Action::Number(_) | Action::Hex)) = focus {
                    self.action(a);
                }
            }
            33..=36 if !menu => {
                let step = self.viewport().1 - 48.;
                self.scroll_to(match key {
                    33 => self.view.scroll - step,
                    34 => self.view.scroll + step,
                    35 => f32::INFINITY,
                    _ => 0.,
                });
            }
            38 | 40 if menu => input.advance(if key == 38 { -1 } else { 1 }),
            13 | 32 => {
                if let Some(a) = input.focus {
                    self.action(a);
                }
            }
            37..=40 => {
                if let Some(Action::Slide(f)) = input.focus {
                    self.action(Action::Step(f, if matches!(key, 37 | 40) { -1 } else { 1 }));
                } else {
                    return false;
                }
            }
            _ => return false,
        }
        repaint(h);
        true
    }
}

fn point(value: isize) -> POINT {
    POINT {
        x: value as i16 as i32,
        y: (value >> 16) as i16 as i32,
    }
}

impl App {
    fn event(&mut self, h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> bool {
        if msg == self.taskbar && msg != 0 && h == self.main {
            self.tray(true);
            return true;
        }
        match msg {
            island::CHANGED if h == self.main => {
                if let Some(p) = &mut self.view.picker
                    && p.island.is_some()
                {
                    p.sync_native();
                    self.overlay();
                }
            }
            update::MESSAGE if h == self.main => {
                if self.updates.receive(&mut self.view.update) {
                    unsafe {
                        PostQuitMessage(0);
                    }
                }
                repaint(h);
            }
            desktop::TRAY => match l.0 as u16 as u32 {
                NIN_SELECT | KEY_SELECT => self.action(Action::Open),
                WM_CONTEXTMENU => {
                    self.popup = Input::default();
                    self.slide = popup::show(self.menu, point(w.0 as isize), self.palette.is_dark);
                }
                _ => {}
            },
            OPEN => self.action(Action::Open),
            WM_SIZE if h == self.main && w.0 != SIZE_MINIMIZED as usize => self.resize(),
            WM_MOUSEWHEEL
                if h == self.main
                    && self.view.picker.is_none()
                    && self.user.down.is_none()
                    && self.view.scroll_grab.is_none() =>
            {
                let delta = (w.0 >> 16) as i16 as f32;
                self.scroll_to(self.view.scroll - delta * 48. / WHEEL_DELTA as f32);
            }
            RELOAD => {
                if !unsafe { IsIconic(self.main).as_bool() } {
                    self.resize();
                }
                self.screens = monitors();
                self.refresh_icon();
                self.overlay();
                self.tray(false);
            }
            WM_DISPLAYCHANGE if h == self.main => notify(h, RELOAD, 0),
            WM_SETTINGCHANGE | WM_THEMECHANGED | WM_DWMCOLORIZATIONCOLORCHANGED
                if h == self.main =>
            {
                self.theme();
                self.tray(false);
            }
            WM_HOTKEY if w.0 == 1 => self.action(Action::Show),
            WM_TIMER if h == self.menu && w.0 == popup::ANIMATION_TIMER => {
                popup::tick(h, &mut self.slide)
            }
            WM_TIMER if w.0 == SAVE_TIMER => self.save(),
            WM_TIMER if w.0 == SHELL_TIMER => self.tray(true),
            WM_CLOSE => {
                if h == self.main {
                    self.finish_number(true);
                    if self.view.picker.is_some() {
                        self.action(Action::Cancel);
                    }
                }
                hide(h);
                self.canvas.release_bitmap();
                self.save();
                if self.view.recording {
                    self.sync_key();
                }
            }
            WM_ENDSESSION if w.0 != 0 => self.save(),
            WM_ACTIVATE if w.0 as u16 == 0 => {
                if h == self.menu {
                    hide(h);
                } else if self.view.recording {
                    self.sync_key();
                }
                if h == self.main && self.view.number.is_some() {
                    self.finish_number(true);
                    self.user.focus = None;
                    repaint(h);
                }
                self.input(h).down = None;
                return false;
            }
            WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONUP => self.mouse(h, msg, l),
            WM_MOUSELEAVE => {
                self.input(h).hover = None;
                repaint(h);
            }
            WM_CAPTURECHANGED => {
                if h == self.main {
                    self.view.scroll_grab = None;
                }
                self.input(h).down = None;
                repaint(h);
            }
            WM_CHAR
                if h == self.main && (self.view.number.is_some() || self.view.picker.is_some()) =>
            {
                if let Some(ch) = char::from_u32(w.0 as u32)
                    && !ch.is_control()
                {
                    self.type_text(&ch.to_string());
                }
            }
            WM_KEYDOWN | WM_SYSKEYDOWN => {
                if msg == WM_SYSKEYDOWN && (!self.view.recording || w.0 == 0x73) {
                    return false;
                }
                return self.key(h, w.0 as u32);
            }
            _ => return false,
        }
        true
    }
}

unsafe extern "system" fn window_proc(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_GETMINMAXINFO
                if GetWindowLongPtrW(h, GWL_EXSTYLE) & WS_EX_TOOLWINDOW.0 as isize == 0 =>
            {
                let result = DefWindowProcW(h, msg, w, l);
                if let Ok(mut size) = settings_bounds(ui::MIN_WIDTH, ui::MIN_HEIGHT, dip(h)) {
                    let mut info = MONITORINFO {
                        cbSize: size_of::<MONITORINFO>() as u32,
                        ..Default::default()
                    };
                    if GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut info)
                        .as_bool()
                    {
                        size.x = size.x.min(info.rcWork.right - info.rcWork.left);
                        size.y = size.y.min(info.rcWork.bottom - info.rcWork.top);
                    }
                    (*(l.0 as *mut MINMAXINFO)).ptMinTrackSize = size;
                }
                return result;
            }
            WM_ERASEBKGND => return LRESULT(1),
            WM_PAINT => {
                let mut paint = PAINTSTRUCT::default();
                let dc = BeginPaint(h, &mut paint);
                APP.with(|state| {
                    if let Ok(mut a) = state.try_borrow_mut() {
                        if let Some(app) = a.as_mut() {
                            app.paint(h, dc);
                        }
                    } else {
                        repaint(h);
                    }
                });
                let _ = EndPaint(h, &paint);
                return LRESULT(0);
            }
            WM_DPICHANGED => {
                // Popup bounds have already been scaled for the target monitor.
                if GetWindowLongPtrW(h, GWL_EXSTYLE) & WS_EX_TOOLWINDOW.0 as isize != 0 {
                    repaint(h);
                    return LRESULT(0);
                }
                let r = *(l.0 as *const RECT);
                let _ = SetWindowPos(
                    h,
                    None,
                    r.left,
                    r.top,
                    r.right - r.left,
                    r.bottom - r.top,
                    SWP_NOACTIVATE | SWP_NOZORDER,
                );
                repaint(h);
                notify(h, RELOAD, 0);
                return LRESULT(0);
            }
            STARTUP_ERROR => {
                let english = APP.with_borrow(|app| app.as_ref().is_some_and(|a| a.cfg.english));
                MessageBoxW(
                    Some(h),
                    if english {
                        w!("Could not change the startup setting.")
                    } else {
                        w!("无法更新开机启动设置。")
                    },
                    w!("CenterDot"),
                    MB_ICONWARNING,
                );
                return LRESULT(0);
            }
            _ => {}
        }
        let handled = APP.with(|state| {
            if let Ok(mut a) = state.try_borrow_mut() {
                a.as_mut().is_some_and(|app| app.event(h, msg, w, l))
            } else {
                false
            }
        });
        if handled {
            LRESULT(0)
        } else {
            DefWindowProcW(h, msg, w, l)
        }
    }
}
unsafe extern "system" fn overlay_proc(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
        WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_CLOSE => LRESULT(0),
        _ => unsafe { DefWindowProcW(h, msg, w, l) },
    }
}

fn create_app() -> Result<App> {
    unsafe {
        let instance: HINSTANCE = GetModuleHandleW(None)?.into();
        // Win32 MAKEINTRESOURCEW(1), the executable icon embedded by winresource.
        let icon = LoadIconW(Some(instance), PCWSTR(std::ptr::without_provenance(1)))?;
        let class = WNDCLASSW {
            hInstance: instance,
            lpfnWndProc: Some(window_proc),
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            hIcon: icon,
            lpszClassName: CLASS,
            ..Default::default()
        };
        let dot_class = WNDCLASSW {
            lpfnWndProc: Some(overlay_proc),
            lpszClassName: w!("CenterDot.Overlay"),
            ..class
        };
        if RegisterClassW(&class) == 0 || RegisterClassW(&dot_class) == 0 {
            return Err(windows_core::Error::from_thread());
        }
        let style = settings_style();
        let (work, dpi) = workarea(POINT::default());
        let sw = work.right - work.left;
        let sh = work.bottom - work.top;
        let size = settings_bounds(WIDTH, HEIGHT, dpi)?;
        let width = size.x.min(sw);
        let height = size.y.min(sh);
        // Keep the desktop center clear of the editor when the work area permits it.
        let x = if width + 18 < sw / 2 {
            (sw / 2 - width) / 2
        } else {
            (sw - width) / 2
        };
        let main = CreateWindowExW(
            WS_EX_APPWINDOW,
            CLASS,
            w!("CenterDot"),
            style,
            work.left + x,
            work.top + (sh - height) / 2,
            width,
            height,
            None,
            None,
            Some(instance),
            None,
        )?;
        let menu = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_LAYERED,
            CLASS,
            w!("CenterDot.Menu"),
            WS_POPUP,
            0,
            0,
            1,
            1,
            None,
            None,
            Some(instance),
            None,
        )?;
        let dot = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_LAYERED | WS_EX_TRANSPARENT,
            dot_class.lpszClassName,
            w!("CenterDot.Overlay"),
            WS_POPUP,
            0,
            0,
            1,
            1,
            None,
            None,
            Some(instance),
            None,
        )?;
        let cfg = Config::load();
        let mut app = App {
            main,
            menu,
            dot,
            user: Input::default(),
            frames: motion::frames(main),
            popup: Input::default(),
            slide: None,
            view: View::new(cfg.show_at_launch),
            xaml: None,
            updates: update::Updates::default(),
            screens: monitors(),
            palette: theme::current_palette(cfg.theme),
            cfg,
            canvas: D2dCanvas::new()?,
            caption_icon: None,
            task_icon: None,
            taskbar: desktop::taskbar_message(),
            dirty: false,
        };
        app.theme();
        app.sync_key();
        app.tray(true);
        app.overlay();
        Ok(app)
    }
}

fn run() -> Result<()> {
    unsafe {
        let previous = std::env::args_os()
            .nth(1)
            .filter(|s| s == "--updated")
            .and_then(|_| std::env::args_os().nth(2)?.to_str()?.parse::<u32>().ok());
        let mut retries = if previous.is_some() { 50 } else { 0 };
        let mutex = loop {
            let handle = CreateMutexW(None, false, w!(r"Local\CenterDot.SingleInstance"))?;
            if GetLastError() != ERROR_ALREADY_EXISTS {
                break handle;
            }
            let _ = CloseHandle(handle);
            if retries == 0 {
                if let Ok(h) = FindWindowW(CLASS, w!("CenterDot")) {
                    notify(h, OPEN, 0);
                }
                return Ok(());
            }
            retries -= 1;
            std::thread::sleep(std::time::Duration::from_millis(100));
        };
        if let Some(pid) = previous {
            update::clean_previous(pid);
        }
        let _apartment = island::Apartment::init().ok();
        let first = !Config::path().exists();
        let mut app = create_app()?;
        let main = app.main;
        let open = first || previous.is_some() || !app.view.key_ok || !app.view.overlay_ok;
        if first {
            app.dirty = true;
            app.save();
        }
        if app.cfg.auto_check_updates {
            app.updates.start(main, &mut app.view.update, true);
        }
        APP.with_borrow_mut(|state| *state = Some(app));
        if open {
            reveal(main);
        }
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
            let translator = APP.with_borrow(|state| {
                state
                    .as_ref()?
                    .view
                    .picker
                    .as_ref()?
                    .island
                    .as_ref()
                    .map(island::Island::translator)
            });
            if let Some(translate) = translator {
                if msg.message == WM_KEYDOWN
                    && matches!(msg.wParam.0, 13 | 27)
                    && IsChild(main, msg.hwnd).as_bool()
                {
                    let _ = PostMessageW(Some(main), WM_KEYDOWN, msg.wParam, msg.lParam);
                    continue;
                }
                if translate(&msg) {
                    continue;
                }
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        if let Some(mut app) = APP.with_borrow_mut(Option::take) {
            app.view.picker = None;
            app.xaml = None;
            app.save();
            desktop::remove_tray(main);
            let _ = UnregisterHotKey(Some(main), 1);
            for h in [app.dot, app.menu, main] {
                let _ = DestroyWindow(h);
            }
            for icon in [app.caption_icon, app.task_icon].into_iter().flatten() {
                let _ = DestroyIcon(icon);
            }
        }
        let _ = CloseHandle(mutex);
        Ok(())
    }
}
fn main() {
    if let Err(err) = run() {
        unsafe {
            MessageBoxW(
                None,
                &HSTRING::from(format!("CenterDot 启动失败\n{err}")),
                w!("CenterDot"),
                MB_ICONERROR,
            );
        }
    }
}
