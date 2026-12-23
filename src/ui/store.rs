//! Fine-grained NSH reactive application store with 350ms debounced disk saves and
//! single-pass shared `Arc<Bitmap>` rendering between the live preview and native Win32 overlay.
use crate::platform::tray::Tray;
use crate::{
    platform::{
        monitors,
        overlay_service::{OverlayService, ScreenInfo},
    },
    update::{self, UpdateEvent},
};
use center_dot::{
    config::{Config, MAX_OFFSET, Preset, Shape, Shortcut, Style, ThemeMode},
    i18n::{self, Locale, Strings},
    mark::{Bitmap, presets as builtin_presets},
};
use nsh_core::{
    element::{desktop, spawn, timer},
    prelude::*,
};
use std::{sync::Arc, time::Duration};

const SAVE_DEBOUNCE: Duration = Duration::from_millis(350);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColorTarget {
    Main,
    Outline,
    Center,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    Arm,
    Thickness,
    Gap,
    Diameter,
    Size,
    Opacity,
    Outline,
    X,
    Y,
}

impl Field {
    pub fn bounds(self) -> (i32, i32) {
        match self {
            Self::Size => (1, 48),
            Self::Opacity => (10, 100),
            Self::Outline => (1, 10),
            Self::Arm => (1, 48),
            Self::Thickness => (1, 10),
            Self::Gap => (0, 48),
            Self::Diameter => (1, 16),
            Self::X | Self::Y => (-MAX_OFFSET, MAX_OFFSET),
        }
    }

    /// Ergonomic symmetric slider range strictly inside the current monitor bounds so dragging
    /// a slider to either extreme never pushes the crosshair off-screen.
    pub fn slider_bounds(self, screen: &ScreenInfo) -> (i32, i32) {
        match self {
            Self::X => {
                let half = ((screen.width - 1) / 2).clamp(1, MAX_OFFSET);
                (-half, half)
            }
            Self::Y => {
                let half = ((screen.height - 1) / 2).clamp(1, MAX_OFFSET);
                (-half, half)
            }
            _ => self.bounds(),
        }
    }

    #[cfg(test)]
    pub fn get(self, c: &Config) -> i32 {
        match self {
            Self::Arm => c.style.cross.arm,
            Self::Thickness => c.style.cross.thickness,
            Self::Gap => c.style.cross.gap,
            Self::Diameter => c.style.cross.diameter,
            Self::Size => c.style.size,
            Self::Opacity => c.style.opacity,
            Self::Outline => c.style.outline,
            Self::X => c.x,
            Self::Y => c.y,
        }
    }

    pub fn get_style(self, s: &Style, offset: (i32, i32)) -> i32 {
        match self {
            Self::Arm => s.cross.arm,
            Self::Thickness => s.cross.thickness,
            Self::Gap => s.cross.gap,
            Self::Diameter => s.cross.diameter,
            Self::Size => s.size,
            Self::Opacity => s.opacity,
            Self::Outline => s.outline,
            Self::X => offset.0,
            Self::Y => offset.1,
        }
    }

    #[cfg(test)]
    pub fn set(self, c: &mut Config, value: i32) {
        let (min, max) = self.bounds();
        let field = match self {
            Self::Arm => &mut c.style.cross.arm,
            Self::Thickness => &mut c.style.cross.thickness,
            Self::Gap => &mut c.style.cross.gap,
            Self::Diameter => &mut c.style.cross.diameter,
            Self::Size => &mut c.style.size,
            Self::Opacity => &mut c.style.opacity,
            Self::Outline => &mut c.style.outline,
            Self::X => &mut c.x,
            Self::Y => &mut c.y,
        };
        *field = value.clamp(min, max);
    }

    pub fn unit(self) -> &'static str {
        if self == Self::Opacity { "%" } else { "px" }
    }

    pub fn name(self, s: &Strings) -> &'static str {
        match self {
            Self::Arm => s.field_arm,
            Self::Thickness => s.field_thickness,
            Self::Gap => s.field_gap,
            Self::Diameter => s.field_diameter,
            Self::Size => s.field_size,
            Self::Opacity => s.field_opacity,
            Self::Outline => s.field_outline,
            Self::X => s.field_x,
            Self::Y => s.field_y,
        }
    }
}

#[derive(Clone)]
pub struct SharedBitmap(pub Arc<Bitmap>);

impl PartialEq for SharedBitmap {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

#[derive(Clone, Copy)]
pub struct AppStore {
    // Fine-grained persisted config signals (prevent unrelated UI rebuilds on slider drag).
    pub style: Signal<Style>,
    pub presets: Signal<Vec<Preset>>,
    pub monitor: Signal<String>,
    pub offset: Signal<(i32, i32)>,
    pub theme: Signal<ThemeMode>,
    pub show_at_launch: Signal<bool>,
    pub auto_check_updates: Signal<bool>,
    pub shortcut: Signal<Option<Shortcut>>,
    pub locale: Signal<Locale>,
    custom_colors: Stored<[u32; 16]>,

    // Runtime & UI signals.
    pub visible: Signal<bool>,
    pub launch: Signal<bool>,
    pub key_ok: Signal<bool>,
    pub saved: Signal<bool>,
    pub overlay_ok: Signal<bool>,
    pub recording: Signal<bool>,
    pub update_state: Signal<update::State>,
    app_owner: Owner,
    pub screens: Signal<Vec<ScreenInfo>>,
    pub window_open: Signal<bool>,
    pub reveal_seq: Signal<u64>,
    pub color_modal: Signal<Option<(ColorTarget, u32)>>,

    // Single-pass memoized bitmap shared between preview card and native overlay.
    pub rendered_bitmap: Memo<SharedBitmap>,

    // Debounced disk save state.
    save_gen: Stored<u64>,
    dirty: Stored<bool>,
}

impl AppStore {
    pub fn init(open_on_launch: bool) -> Self {
        Self::from_config(Config::load(), open_on_launch)
    }

    pub(super) fn from_config(cfg: Config, open_on_launch: bool) -> Self {
        let screens_vec = OverlayService::global()
            .map(|s| s.screens())
            .unwrap_or_else(|| monitors().iter().map(ScreenInfo::from).collect());
        let overlay_ok = OverlayService::global().is_none_or(|s| s.is_ok());

        let style = signal(cfg.style);
        let presets = signal(cfg.presets);
        let monitor = signal(cfg.monitor);
        let offset = signal((cfg.x, cfg.y));
        let theme = signal(cfg.theme);
        let show_at_launch = signal(cfg.show_at_launch);
        let auto_check_updates = signal(cfg.auto_check_updates);
        let shortcut = signal(cfg.shortcut);
        let locale = signal(cfg.locale);
        let screens = signal(screens_vec);

        let rendered_bitmap = computed(move || {
            let st = style.get();
            let mon = monitor.get();
            let list = screens.get();
            let scr = list.iter().find(|m| m.name == mon).or_else(|| list.first());
            let (w, h) = scr.map_or((1920, 1080), |s| (s.width, s.height));
            SharedBitmap(Arc::new(Bitmap::render(&st, w, h)))
        });

        let store = Self {
            style,
            presets,
            monitor,
            offset,
            theme,
            show_at_launch,
            auto_check_updates,
            shortcut,
            locale,
            custom_colors: stored(cfg.custom_colors),
            visible: signal(cfg.show_at_launch),
            launch: signal(false),
            key_ok: signal(true),
            saved: signal(true),
            overlay_ok: signal(overlay_ok),
            recording: signal(false),
            update_state: signal(update::State::Idle),
            app_owner: Owner::current(),
            screens,
            window_open: signal(open_on_launch || !overlay_ok),
            reveal_seq: signal(if open_on_launch { 1 } else { 0 }),
            color_modal: signal(None),
            rendered_bitmap,
            save_gen: stored(0),
            dirty: stored(false),
        };

        // Sync native overlay reactively using the already-rendered shared `Arc<Bitmap>`.
        effect(move || {
            let bmp = store.rendered_bitmap.get().0;
            let _ = store.offset.get();
            let vis = store.visible.get();
            if let Some(svc) = OverlayService::global() {
                svc.sync_with_bitmap(store.snapshot_config_untracked(), vis, Some(bmp));
                store.overlay_ok.set(svc.is_ok());
            }
        });

        spawn(async move {
            let enabled = desktop::launch_at_login().await;
            store.launch.set(enabled);
        });

        if store.auto_check_updates.get_untracked() {
            store.run_update(false, true);
        }

        store
    }

    /// Active localized string table (subscribes reactively ONLY to `self.locale`).
    pub fn t(self) -> &'static Strings {
        i18n::strings(self.locale.get())
    }

    /// Untracked localized string table snapshot (for modal initializers and callbacks).
    pub fn t_untracked(self) -> &'static Strings {
        i18n::strings(self.locale.get_untracked())
    }

    pub fn snapshot_config_untracked(self) -> Config {
        let (x, y) = self.offset.get_untracked();
        Config {
            style: self.style.get_untracked(),
            presets: self.presets.get_untracked(),
            custom_colors: self.custom_colors.get(),
            monitor: self.monitor.get_untracked(),
            x,
            y,
            theme: self.theme.get_untracked(),
            show_at_launch: self.show_at_launch.get_untracked(),
            auto_check_updates: self.auto_check_updates.get_untracked(),
            shortcut: self.shortcut.get_untracked(),
            locale: self.locale.get_untracked(),
        }
    }

    /// Schedules a 350ms debounced disk save so rapid slider drags perform zero disk I/O.
    pub fn schedule_save(self) {
        self.dirty.replace(true);
        let seq = self.save_gen.get().wrapping_add(1);
        self.save_gen.replace(seq);
        spawn(async move {
            timer(SAVE_DEBOUNCE).await;
            if self.save_gen.get() == seq && self.dirty.get() {
                self.flush_save();
            }
        });
    }

    /// Immediately persists pending configuration changes to disk.
    pub fn flush_save(self) {
        if !self.dirty.replace(false) {
            return;
        }
        let ok = self.snapshot_config_untracked().save().is_ok();
        self.saved.set(ok);
    }

    /// Reads selected monitor while subscribing ONLY to `self.monitor` and `self.screens`.
    pub fn selected_screen(self) -> ScreenInfo {
        let mon = self.monitor.get();
        let list = self.screens.get();
        list.iter()
            .find(|m| m.name == mon)
            .or_else(|| list.first())
            .cloned()
            .unwrap_or(ScreenInfo {
                name: String::new(),
                left: 0,
                top: 0,
                width: 1920,
                height: 1080,
                primary: true,
            })
    }

    pub fn selected_screen_index(self) -> usize {
        let mon = self.monitor.get();
        self.screens
            .get()
            .iter()
            .position(|m| m.name == mon)
            .unwrap_or(0)
    }

    pub fn toggle_visible(self) {
        self.visible.set(!self.visible.get_untracked());
    }

    pub fn reveal_window(self) {
        self.refresh_screens();
        self.window_open.set(true);
        self.reveal_seq.update(|n| *n = n.wrapping_add(1));
    }

    pub fn hide_window(self) {
        self.recording.set(false);
        self.color_modal.set(None);
        self.flush_save();
        self.window_open.set(false);
    }

    pub fn refresh_screens(self) {
        let fresh = OverlayService::global()
            .map(|s| s.screens())
            .unwrap_or_else(|| monitors().iter().map(ScreenInfo::from).collect());
        if self.screens.get_untracked() != fresh {
            self.screens.set(fresh);
        }
    }

    pub fn mutate_style(self, f: impl FnOnce(&mut Style)) {
        self.style.update(f);
        self.schedule_save();
    }

    pub fn set_shape(self, shape: Shape) {
        self.mutate_style(|s| s.shape = shape);
    }

    pub fn set_color(self, target: ColorTarget, color: u32) {
        self.mutate_style(|s| match target {
            ColorTarget::Main => s.color = color,
            ColorTarget::Outline => s.outline_color = color,
            ColorTarget::Center => s.cross.dot_color = Some(color),
        });
    }

    pub fn open_color_picker(self, target: ColorTarget) {
        let s = self.style.get_untracked();
        let initial = match target {
            ColorTarget::Main => s.color,
            ColorTarget::Outline => s.outline_color,
            ColorTarget::Center => s.cross.dot_color.unwrap_or(s.color),
        };
        self.color_modal.set(Some((target, initial)));
    }

    pub fn set_field(self, field: Field, value: i32) {
        let (min, max) = field.bounds();
        let v = value.clamp(min, max);
        match field {
            Field::X => {
                let (cur_x, cur_y) = self.offset.get_untracked();
                if cur_x != v {
                    self.offset.set((v, cur_y));
                    self.schedule_save();
                }
            }
            Field::Y => {
                let (cur_x, cur_y) = self.offset.get_untracked();
                if cur_y != v {
                    self.offset.set((cur_x, v));
                    self.schedule_save();
                }
            }
            _ => {
                let cur = field.get_style(&self.style.get_untracked(), (0, 0));
                if cur != v {
                    self.mutate_style(|s| match field {
                        Field::Arm => s.cross.arm = v,
                        Field::Thickness => s.cross.thickness = v,
                        Field::Gap => s.cross.gap = v,
                        Field::Diameter => s.cross.diameter = v,
                        Field::Size => s.size = v,
                        Field::Opacity => s.opacity = v,
                        Field::Outline => s.outline = v,
                        Field::X | Field::Y => unreachable!(),
                    });
                }
            }
        }
    }

    pub fn reset_style(self) {
        self.style.set(Style::default());
        self.schedule_save();
    }

    pub fn use_preset(self, index: usize) {
        let cfg = self.snapshot_config_untracked();
        let builtins = builtin_presets::builtins(cfg.locale);
        let style = cfg
            .presets
            .get(index)
            .or_else(|| builtins.get(index.saturating_sub(cfg.presets.len())))
            .map(|p| p.style.clone());
        if let Some(style) = style {
            self.style.set(style);
            self.schedule_save();
        }
    }

    pub fn save_preset(self, index: Option<usize>, name: &str) {
        let mut cfg = self.snapshot_config_untracked();
        if cfg.save_preset(index, name) {
            self.presets.set(cfg.presets);
            self.flush_save();
        }
    }

    pub fn delete_preset(self, index: usize) {
        self.presets.update(|list| {
            if index < list.len() {
                list.remove(index);
            }
        });
        self.flush_save();
    }

    pub fn select_monitor(self, index: usize) {
        let list = self.screens.get_untracked();
        if let Some(screen) = list.get(index) {
            self.monitor.set(screen.name.clone());
            self.schedule_save();
        }
    }

    pub fn recenter(self) {
        if self.offset.get_untracked() != (0, 0) {
            self.offset.set((0, 0));
            self.schedule_save();
        }
    }

    pub fn toggle_launch(self) {
        let target = !self.launch.get_untracked();
        self.launch.set(target);
        spawn(async move {
            if desktop::set_launch_at_login(target).await.is_err() {
                let actual = desktop::launch_at_login().await;
                self.launch.set(actual);
            }
        });
    }

    pub fn toggle_show_at_launch(self) {
        self.show_at_launch
            .set(!self.show_at_launch.get_untracked());
        self.schedule_save();
    }

    pub fn toggle_auto_check_updates(self) {
        self.auto_check_updates
            .set(!self.auto_check_updates.get_untracked());
        self.schedule_save();
    }

    pub fn set_theme(self, theme: ThemeMode) {
        self.theme.set(theme);
        self.schedule_save();
    }

    pub fn set_locale(self, locale: Locale) {
        self.locale.set(locale);
        self.schedule_save();
    }

    pub fn set_shortcut(self, sc: Option<Shortcut>) {
        self.recording.set(false);
        self.shortcut.set(sc);
        self.flush_save();
    }

    pub fn run_update(self, install: bool, automatic: bool) {
        self.run_update_with(install, |pkg| update::spawn_job(pkg, automatic));
    }

    pub(super) fn run_update_with(
        self,
        install: bool,
        start: impl FnOnce(Option<update::Package>) -> update::AsyncRx<UpdateEvent>,
    ) {
        let current = self.update_state.get_untracked();
        if matches!(
            current,
            update::State::Checking | update::State::Downloading(_)
        ) {
            return;
        }
        let pkg = match current {
            update::State::Available(p) if install => Some(p),
            _ => None,
        };
        self.update_state.set(if pkg.is_some() {
            update::State::Downloading(0)
        } else {
            update::State::Checking
        });
        let rx = start(pkg);
        let receive = async move {
            while let Some(ev) = rx.next().await {
                match ev {
                    UpdateEvent::State(st) => self.update_state.set(st),
                    UpdateEvent::Installed => {
                        self.flush_save();
                        if let Some(svc) = Tray::global() {
                            svc.stop();
                        }
                        if let Some(svc) = OverlayService::global() {
                            svc.stop();
                        }
                        desktop::restart();
                        break;
                    }
                }
            }
        };
        // Entering the busy state replaces the button that started the job. Keep
        // its receiver alive with the app, even when the settings window closes.
        self.app_owner.run(|| spawn(receive));
    }

    pub fn quit(self) {
        self.flush_save();
        if let Some(svc) = Tray::global() {
            svc.stop();
        }
        if let Some(svc) = OverlayService::global() {
            svc.stop();
        }
        desktop::quit();
    }
}
