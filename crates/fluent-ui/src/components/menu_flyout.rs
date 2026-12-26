//! Official Microsoft WinUI 3 `MenuFlyout` (`MenuFlyout_themeresources.xaml` &
//! `RadioMenuFlyoutItem_themeresources.xaml`).
//!
//! Fidelity guarantees:
//! - Surface: `OverlayCornerRadius = 8px`, `py = 2px` / `px = 0px` presenter padding (zero
//!   container gap), `MENU_MIN_WIDTH = 96px`, `AcrylicInAppFillColorDefaultBrush` fill + `1px`
//!   `SurfaceStrokeColorFlyoutBrush` flush `InnerBorderEdge` outline, and `32dp` Fluent 2 paired
//!   ambient + key elevation shadow ([`crate::tokens::ELEVATION_32`], scaling `+8dp` per nested
//!   submenu depth).
//! - Items: `mx = 4px`, `my = 2px`, narrow desktop padding (`11,4,11,5`, `min_h = 28px`),
//!   `ControlCornerRadius = 4px`, aligned leading check (`12px` left-aligned + `mr = 16px`,
//!   `TextFillColorSecondary` at rest switching to `TextFillColorPrimary` on hover/press) and
//!   `16px` icon columns, `12px` [`SegoeGlyph::CheckMark`] for [`MenuFlyoutEntry::Toggle`],
//!   `12px` [`SegoeGlyph::RadioBullet`] (`U+E915`) + optional leading icon for
//!   [`MenuFlyoutEntry::Radio`], right-aligned muted `12px` `TextFillColorSecondary` shortcut
//!   accelerator text, `12px` [`SegoeGlyph::ChevronRightMed`] (`ml = 24px, mb = -1px`, dimming
//!   to `TextFillColorTertiary` on press) for [`MenuFlyoutEntry::SubMenu`], and full-width
//!   edge-to-edge `1px` `DividerStrokeColorDefault` separator with `my = 1px`.
//! - Motion (`MenuPopupThemeTransition`): `250ms` `FAST_OUT_SLOW_IN` vertical clip reveal from
//!   `50%` (root) / `67%` (submenu) height with no open fade, and `83ms` linear fade-out before
//!   unmounting on close (`0ms` when `reduce_motion()`).
//! - Submenu cascade & keyboard: `400ms` hover-open delay (cancelled on leave), `400ms` hover-close
//!   delay on leave to empty space (cancelled on submenu/parent re-entry), `-4px` overlap,
//!   keyboard `Up`/`Down`/`Home`/`End`/`Right`/`Left`/`Esc`, `Tab` trapping, KeyDown pressed state
//!   with KeyUp activation for `Enter`/`Space`, initial focus on first enabled submenu item when
//!   opened via keyboard, and point-anchored `0px` offset for right-click context menus.

use crate::{
    icons::{IconSource, paint_icon},
    primitives::{
        segoe_glyphs::{SegoeGlyph, paint_segoe_glyph},
        surface::{acrylic_in_app_backdrop, focus_ring},
    },
    tokens::{
        CONTROL_CORNER_RADIUS, DURATION_FASTER_MS, DURATION_NORMAL_MS, FAST_OUT_SLOW_IN,
        FluentColors, FluentElevation, LINE_HEIGHT_CAPTION, OVERLAY_CORNER_RADIUS, SPACE_M,
        STROKE_THIN, TYPE_BODY, TYPE_CAPTION, elevation::THEME_SHADOW_32,
    },
};
use nsh_core::{
    AccessibilityState, Checked, ClipInset, ContextMenuEvent, KeyCapture, KeyEvent, MouseButton,
    MouseEvent, PointerType, PressEvent, TouchEvent, TouchPhase,
    animation::Easing,
    element::{AdaptiveColor, FontWeight, canvas, color as resolve_color, overlay, spawn},
    geometry::{Point, Points, percentage, px},
    keymap::{Keystroke, When},
    overlay::OverlayAnchor,
    prelude::*,
};
use std::{cell::Cell, fmt, rc::Rc, time::Duration};

const MENU_MIN_WIDTH: f32 = 96.0;
const MENU_PRESENTER_PAD_Y: f32 = 2.0;
const MENU_ITEM_MARGIN_X: f32 = 4.0;
const MENU_ITEM_MARGIN_Y: f32 = 2.0;
const MENU_ITEM_PAD_X: f32 = 11.0;
const MENU_ITEM_MIN_HEIGHT: f32 = 28.0;
const MENU_SEPARATOR_MARGIN_Y: f32 = 1.0;
const MENU_SLOT_SIZE: f32 = 16.0;
const MENU_CHECK_GLYPH_SIZE: f32 = 12.0;
const MENU_CHECK_GLYPH_MARGIN_RIGHT: f32 = 16.0;
const MENU_CHEVRON_SIZE: f32 = 12.0;
const MENU_CHEVRON_MARGIN_BOTTOM: f32 = -1.0;
const MENU_TRAILING_GAP: f32 = 28.0;
const MENU_OPEN_CLOSED_RATIO: f32 = 0.5;
const SUBMENU_OPEN_CLOSED_RATIO: f32 = 0.67;
const MENU_REVEAL_SLIDE_Y: f32 = 8.0;
const SUBMENU_REVEAL_SLIDE_Y: f32 = 5.0;
const MENU_FIRST_FRAME_FALLBACK_MS: u64 = 16;
const MENU_CLOSE_FADE_MS: f32 = DURATION_FASTER_MS;

thread_local! {
    /// Tracks whether a root [`menu_flyout_panel`] was constructed inside a host probe
    /// (e.g. `DropDownButton` / `SplitButton` `anchored_flyout`), preventing competing double
    /// open animations when a host wraps `menu_flyout_panel`.
    static MENU_OPEN_ANIM_CLAIMED: Cell<bool> = const { Cell::new(false) };
}

/// Runs `f` and reports whether a root [`menu_flyout_panel`] claimed its own
/// `MenuPopupThemeTransition` open animation during construction.
pub(crate) fn with_open_animation_probe<R>(f: impl FnOnce() -> R) -> (R, bool) {
    let prev = MENU_OPEN_ANIM_CLAIMED.with(|flag| flag.replace(false));
    let out = f();
    let claimed = MENU_OPEN_ANIM_CLAIMED.with(|flag| flag.replace(prev));
    (out, claimed)
}
const SUBMENU_SHOW_DELAY: Duration = Duration::from_millis(400);
const SUBMENU_CLOSE_DELAY: Duration = Duration::from_millis(400);
const SUBMENU_OVERLAP_OFFSET: f32 = -4.0;
const SUBMENU_ALIGN_OFFSET_Y: f32 = STROKE_THIN + MENU_PRESENTER_PAD_Y + MENU_ITEM_MARGIN_Y;
const SUBMENU_ELEVATION_STEP: f32 = 4.0;

/// Rich WinUI 3 `MenuFlyout` entry matching `MenuFlyoutItem`, `ToggleMenuFlyoutItem`,
/// `RadioMenuFlyoutItem`, `MenuFlyoutSeparator`, and `MenuFlyoutSubItem`.
#[derive(Clone)]
pub enum MenuFlyoutEntry {
    Item {
        label: SharedString,
        icon: Option<IconSource>,
        shortcut: Option<SharedString>,
        disabled: bool,
        on_click: Rc<dyn Fn()>,
    },
    Toggle {
        label: SharedString,
        icon: Option<IconSource>,
        shortcut: Option<SharedString>,
        checked: Rc<dyn Fn() -> bool>,
        disabled: bool,
        on_toggle: Rc<dyn Fn(bool)>,
    },
    Radio {
        label: SharedString,
        icon: Option<IconSource>,
        shortcut: Option<SharedString>,
        selected: Rc<dyn Fn() -> bool>,
        disabled: bool,
        on_select: Rc<dyn Fn()>,
    },
    Separator,
    SubMenu {
        label: SharedString,
        icon: Option<IconSource>,
        disabled: bool,
        items: Vec<MenuFlyoutEntry>,
    },
}

impl fmt::Debug for MenuFlyoutEntry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Item {
                label,
                icon,
                shortcut,
                disabled,
                ..
            } => f
                .debug_struct("Item")
                .field("label", label)
                .field("icon", icon)
                .field("shortcut", shortcut)
                .field("disabled", disabled)
                .finish_non_exhaustive(),
            Self::Toggle {
                label,
                icon,
                shortcut,
                disabled,
                ..
            } => f
                .debug_struct("Toggle")
                .field("label", label)
                .field("icon", icon)
                .field("shortcut", shortcut)
                .field("disabled", disabled)
                .finish_non_exhaustive(),
            Self::Radio {
                label,
                icon,
                shortcut,
                disabled,
                ..
            } => f
                .debug_struct("Radio")
                .field("label", label)
                .field("icon", icon)
                .field("shortcut", shortcut)
                .field("disabled", disabled)
                .finish_non_exhaustive(),
            Self::Separator => f.write_str("Separator"),
            Self::SubMenu {
                label,
                icon,
                disabled,
                items,
            } => f
                .debug_struct("SubMenu")
                .field("label", label)
                .field("icon", icon)
                .field("disabled", disabled)
                .field("items", items)
                .finish(),
        }
    }
}

impl MenuFlyoutEntry {
    /// Creates a standard clickable `MenuFlyoutItem`.
    pub fn item(label: impl Into<SharedString>, on_click: impl Fn() + 'static) -> Self {
        Self::Item {
            label: label.into(),
            icon: None,
            shortcut: None,
            disabled: false,
            on_click: Rc::new(on_click),
        }
    }

    /// Creates a `MenuFlyoutItem` with a leading `16px` icon.
    pub fn item_with_icon(
        label: impl Into<SharedString>,
        icon: impl Into<IconSource>,
        on_click: impl Fn() + 'static,
    ) -> Self {
        Self::Item {
            label: label.into(),
            icon: Some(icon.into()),
            shortcut: None,
            disabled: false,
            on_click: Rc::new(on_click),
        }
    }

    /// Creates a `MenuFlyoutItem` with right-aligned keyboard accelerator shortcut text.
    pub fn item_with_shortcut(
        label: impl Into<SharedString>,
        shortcut: impl Into<SharedString>,
        on_click: impl Fn() + 'static,
    ) -> Self {
        Self::Item {
            label: label.into(),
            icon: None,
            shortcut: Some(shortcut.into()),
            disabled: false,
            on_click: Rc::new(on_click),
        }
    }

    /// Creates a `ToggleMenuFlyoutItem` with reactive checked state and toggle callback.
    pub fn toggle(
        label: impl Into<SharedString>,
        checked: impl Fn() -> bool + 'static,
        on_toggle: impl Fn(bool) + 'static,
    ) -> Self {
        Self::Toggle {
            label: label.into(),
            icon: None,
            shortcut: None,
            checked: Rc::new(checked),
            disabled: false,
            on_toggle: Rc::new(on_toggle),
        }
    }

    /// Creates a `RadioMenuFlyoutItem` with reactive selected state and selection callback.
    pub fn radio(
        label: impl Into<SharedString>,
        selected: impl Fn() -> bool + 'static,
        on_select: impl Fn() + 'static,
    ) -> Self {
        Self::Radio {
            label: label.into(),
            icon: None,
            shortcut: None,
            selected: Rc::new(selected),
            disabled: false,
            on_select: Rc::new(on_select),
        }
    }

    /// Creates a `MenuFlyoutSeparator` horizontal divider.
    pub const fn separator() -> Self {
        Self::Separator
    }

    /// Creates a cascading `MenuFlyoutSubItem`.
    pub fn sub_menu(label: impl Into<SharedString>, items: Vec<MenuFlyoutEntry>) -> Self {
        Self::SubMenu {
            label: label.into(),
            icon: None,
            disabled: false,
            items,
        }
    }

    /// Attaches a leading `16px` icon when supported by the entry variant.
    pub fn with_icon(mut self, src: impl Into<IconSource>) -> Self {
        let src = Some(src.into());
        match &mut self {
            Self::Item { icon, .. }
            | Self::Toggle { icon, .. }
            | Self::Radio { icon, .. }
            | Self::SubMenu { icon, .. } => {
                *icon = src;
            }
            Self::Separator => {}
        }
        self
    }

    /// Attaches a right-aligned keyboard accelerator label when supported by the entry variant.
    pub fn with_shortcut(mut self, text: impl Into<SharedString>) -> Self {
        let text = Some(text.into());
        match &mut self {
            Self::Item { shortcut, .. }
            | Self::Toggle { shortcut, .. }
            | Self::Radio { shortcut, .. } => {
                *shortcut = text;
            }
            Self::Separator | Self::SubMenu { .. } => {}
        }
        self
    }

    /// Sets whether this entry is disabled.
    pub fn with_disabled(mut self, is_disabled: bool) -> Self {
        match &mut self {
            Self::Item { disabled, .. }
            | Self::Toggle { disabled, .. }
            | Self::Radio { disabled, .. }
            | Self::SubMenu { disabled, .. } => {
                *disabled = is_disabled;
            }
            Self::Separator => {}
        }
        self
    }

    /// Whether this entry can receive keyboard focus and be activated.
    pub fn is_interactive(&self) -> bool {
        match self {
            Self::Item { disabled, .. }
            | Self::Toggle { disabled, .. }
            | Self::Radio { disabled, .. }
            | Self::SubMenu { disabled, .. } => !*disabled,
            Self::Separator => false,
        }
    }

    /// Whether this entry is a [`MenuFlyoutEntry::SubMenu`].
    pub fn is_sub_menu(&self) -> bool {
        matches!(self, Self::SubMenu { .. })
    }
}

/// Column alignment metrics computed across all sibling entries in a single menu level.
///
/// Matches WinUI 3 `MenuFlyout`: icons and check/radio glyphs share a **single** `16px` leading
/// column (`has_leading_slot && !has_dual_columns`), reserving a second column ONLY when a single
/// `Toggle` or `Radio` entry in the same menu carries BOTH a check/bullet AND an explicit icon.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct MenuColumnLayout {
    has_leading_slot: bool,
    has_dual_columns: bool,
}

fn compute_column_layout(entries: &[MenuFlyoutEntry]) -> MenuColumnLayout {
    let mut has_leading_slot = false;
    let mut has_dual_columns = false;
    for entry in entries {
        match entry {
            MenuFlyoutEntry::Item { icon, .. } | MenuFlyoutEntry::SubMenu { icon, .. } => {
                if icon.is_some() {
                    has_leading_slot = true;
                }
            }
            MenuFlyoutEntry::Toggle { icon, .. } | MenuFlyoutEntry::Radio { icon, .. } => {
                has_leading_slot = true;
                if icon.is_some() {
                    has_dual_columns = true;
                }
            }
            MenuFlyoutEntry::Separator => {}
        }
    }
    MenuColumnLayout {
        has_leading_slot,
        has_dual_columns,
    }
}

fn first_enabled_index(entries: &[MenuFlyoutEntry]) -> Option<usize> {
    entries.iter().position(MenuFlyoutEntry::is_interactive)
}

fn last_enabled_index(entries: &[MenuFlyoutEntry]) -> Option<usize> {
    entries.iter().rposition(MenuFlyoutEntry::is_interactive)
}

fn next_enabled_index(entries: &[MenuFlyoutEntry], current: Option<usize>) -> Option<usize> {
    let len = entries.len();
    if len == 0 {
        return None;
    }
    let start = match current {
        Some(idx) => (idx + 1) % len,
        None => 0,
    };
    for offset in 0..len {
        let idx = (start + offset) % len;
        if entries[idx].is_interactive() {
            return Some(idx);
        }
    }
    None
}

fn prev_enabled_index(entries: &[MenuFlyoutEntry], current: Option<usize>) -> Option<usize> {
    let len = entries.len();
    if len == 0 {
        return None;
    }
    let start = match current {
        Some(0) | None => len - 1,
        Some(idx) => idx - 1,
    };
    for offset in 0..len {
        let idx = (start + len - offset) % len;
        if entries[idx].is_interactive() {
            return Some(idx);
        }
    }
    None
}

/// Computes the WinUI 3 native `ThemeShadow` depth for a menu presenter at `depth`
/// (`32dp` at root, scaling gently per nested submenu tier).
#[inline]
const fn menu_elevation_for_depth(depth: usize) -> FluentElevation {
    let extra = (depth as f32) * SUBMENU_ELEVATION_STEP;
    FluentElevation {
        ambient_blur: THEME_SHADOW_32.ambient_blur + extra * 0.25,
        key_offset_y: THEME_SHADOW_32.key_offset_y + extra * 0.5,
        key_blur: THEME_SHADOW_32.key_blur + extra,
    }
}

fn elevation_shadows(elev: FluentElevation) -> [BoxShadow; 2] {
    let ambient = resolve_color(FluentColors::shadow_ambient()).into();
    let key = resolve_color(FluentColors::shadow_key()).into();
    [
        BoxShadow {
            offset_x: px(0.0),
            offset_y: px(0.0),
            blur: px(elev.ambient_blur),
            spread: px(0.0),
            color: ambient,
            inset: false,
        },
        BoxShadow {
            offset_x: px(0.0),
            offset_y: px(elev.key_offset_y),
            blur: px(elev.key_blur),
            spread: px(0.0),
            color: key,
            inset: false,
        },
    ]
}

#[inline]
fn check_glyph_color(disabled: bool, active: bool) -> AdaptiveColor {
    if disabled {
        FluentColors::text_disabled()
    } else if active {
        FluentColors::text_primary()
    } else {
        FluentColors::text_secondary()
    }
}

#[inline]
fn submenu_chevron_color(disabled: bool, pressed: bool) -> AdaptiveColor {
    if disabled {
        FluentColors::text_disabled()
    } else if pressed {
        FluentColors::text_tertiary()
    } else {
        FluentColors::text_secondary()
    }
}

fn menu_key_capture() -> KeyCapture {
    KeyCapture::keys(
        ["enter", "space", "tab", "shift+tab"]
            .into_iter()
            .filter_map(|k| Keystroke::parse_with(k, false).ok()),
    )
}

fn render_leading_icon(src: Option<IconSource>, disabled: bool) -> AnyElement {
    let color = if disabled {
        FluentColors::text_disabled()
    } else {
        FluentColors::text_primary()
    };
    let mut slot = view()
        .w(px(MENU_SLOT_SIZE))
        .h(px(MENU_SLOT_SIZE))
        .mr(px(SPACE_M))
        .flex_shrink(0.0)
        .items_center()
        .justify_center();
    if let Some(icon_src) = src {
        let width = icon_src.width_for_size(MENU_SLOT_SIZE).min(MENU_SLOT_SIZE);
        let painter = canvas(move || paint_icon(icon_src, MENU_SLOT_SIZE, resolve_color(color)))
            .w(px(width))
            .h(px(MENU_SLOT_SIZE))
            .pointer_events(PointerEvents::None);
        slot = slot.child(painter);
    }
    slot.into_element()
}

fn render_shared_check_slot(
    check_kind: Option<CheckIndicator>,
    disabled: bool,
    is_active: impl Fn() -> bool + Copy + 'static,
) -> AnyElement {
    let mut slot = view()
        .w(px(MENU_SLOT_SIZE))
        .h(px(MENU_SLOT_SIZE))
        .mr(px(SPACE_M))
        .flex_shrink(0.0)
        .items_center()
        .justify_center();

    match check_kind {
        Some(CheckIndicator::Toggle(checked)) => {
            let mark = canvas(move || {
                if !checked() {
                    return Painter::new();
                }
                let color = check_glyph_color(disabled, is_active());
                paint_segoe_glyph(
                    SegoeGlyph::CheckMark,
                    MENU_CHECK_GLYPH_SIZE,
                    resolve_color(color),
                )
            })
            .size(px(MENU_CHECK_GLYPH_SIZE))
            .pointer_events(PointerEvents::None);
            slot = slot.child(mark);
        }
        Some(CheckIndicator::Radio(selected)) => {
            let bullet = canvas(move || {
                if !selected() {
                    return Painter::new();
                }
                let color = check_glyph_color(disabled, is_active());
                paint_segoe_glyph(
                    SegoeGlyph::RadioBullet,
                    MENU_CHECK_GLYPH_SIZE,
                    resolve_color(color),
                )
            })
            .size(px(MENU_CHECK_GLYPH_SIZE))
            .pointer_events(PointerEvents::None);
            slot = slot.child(bullet);
        }
        None => {}
    }

    slot.into_element()
}

fn render_check_slot(
    check_kind: Option<CheckIndicator>,
    disabled: bool,
    is_active: impl Fn() -> bool + Copy + 'static,
) -> AnyElement {
    let mut slot = view()
        .w(px(MENU_CHECK_GLYPH_SIZE))
        .h(px(MENU_CHECK_GLYPH_SIZE))
        .mr(px(MENU_CHECK_GLYPH_MARGIN_RIGHT))
        .flex_shrink(0.0)
        .items_center()
        .justify_start();

    match check_kind {
        Some(CheckIndicator::Toggle(checked)) => {
            let mark = canvas(move || {
                if !checked() {
                    return Painter::new();
                }
                let color = check_glyph_color(disabled, is_active());
                paint_segoe_glyph(
                    SegoeGlyph::CheckMark,
                    MENU_CHECK_GLYPH_SIZE,
                    resolve_color(color),
                )
            })
            .size(px(MENU_CHECK_GLYPH_SIZE))
            .pointer_events(PointerEvents::None);
            slot = slot.child(mark);
        }
        Some(CheckIndicator::Radio(selected)) => {
            let bullet = canvas(move || {
                if !selected() {
                    return Painter::new();
                }
                let color = check_glyph_color(disabled, is_active());
                paint_segoe_glyph(
                    SegoeGlyph::RadioBullet,
                    MENU_CHECK_GLYPH_SIZE,
                    resolve_color(color),
                )
            })
            .size(px(MENU_CHECK_GLYPH_SIZE))
            .pointer_events(PointerEvents::None);
            slot = slot.child(bullet);
        }
        None => {}
    }

    slot.into_element()
}

enum CheckIndicator {
    Toggle(Rc<dyn Fn() -> bool>),
    Radio(Rc<dyn Fn() -> bool>),
}

fn render_shortcut(shortcut: Option<SharedString>, disabled: bool) -> Option<AnyElement> {
    let shortcut = shortcut?;
    let color = if disabled {
        FluentColors::text_disabled()
    } else {
        FluentColors::text_secondary()
    };
    Some(
        text(shortcut)
            .ml(px(MENU_TRAILING_GAP))
            .flex_shrink(0.0)
            .text_right()
            .text_size(px(TYPE_CAPTION))
            .line_height(px(LINE_HEIGHT_CAPTION))
            .font_weight(FontWeight::NORMAL)
            .text_color(color)
            .into_element(),
    )
}

fn render_submenu_chevron(
    disabled: bool,
    is_pressed: impl Fn() -> bool + Copy + 'static,
) -> AnyElement {
    view()
        .ml(px(MENU_TRAILING_GAP))
        .mb(px(MENU_CHEVRON_MARGIN_BOTTOM))
        .w(px(MENU_CHEVRON_SIZE))
        .h(px(MENU_CHEVRON_SIZE))
        .flex_shrink(0.0)
        .items_center()
        .justify_center()
        .child(
            canvas(move || {
                let color = submenu_chevron_color(disabled, is_pressed());
                paint_segoe_glyph(
                    SegoeGlyph::ChevronRightMed,
                    MENU_CHEVRON_SIZE,
                    resolve_color(color),
                )
            })
            .size(px(MENU_CHEVRON_SIZE))
            .pointer_events(PointerEvents::None),
        )
        .into_element()
}

fn activate_entry(
    entries: &[MenuFlyoutEntry],
    idx: usize,
    on_close: &Rc<dyn Fn()>,
    open_submenu: Signal<Option<usize>>,
    submenu_from_keyboard: Signal<bool>,
) {
    let Some(entry) = entries.get(idx) else {
        return;
    };
    match entry {
        MenuFlyoutEntry::Item {
            disabled: false,
            on_click,
            ..
        } => {
            on_click();
            on_close();
        }
        MenuFlyoutEntry::Toggle {
            disabled: false,
            checked,
            on_toggle,
            ..
        } => {
            let next = !checked();
            on_toggle(next);
            on_close();
        }
        MenuFlyoutEntry::Radio {
            disabled: false,
            on_select,
            ..
        } => {
            on_select();
            on_close();
        }
        MenuFlyoutEntry::SubMenu {
            disabled: false, ..
        } => {
            submenu_from_keyboard.set(true);
            open_submenu.set(Some(idx));
        }
        _ => {}
    }
}

/// Reusable WinUI 3 `MenuFlyoutPresenter` surface that can be hosted directly inside
/// `drop_down_button`, `split_button`, or [`menu_flyout_trigger`].
pub fn menu_flyout_panel(entries: Vec<MenuFlyoutEntry>, on_close: Rc<dyn Fn()>) -> AnyElement {
    menu_flyout_panel_inner(
        entries,
        on_close,
        None,
        0,
        false,
        MENU_OPEN_CLOSED_RATIO,
        None,
        None,
    )
}

#[allow(clippy::too_many_arguments)]
fn menu_flyout_panel_inner(
    entries: Vec<MenuFlyoutEntry>,
    on_close: Rc<dyn Fn()>,
    on_close_submenu: Option<Rc<dyn Fn()>>,
    depth: usize,
    initial_focus_first: bool,
    closed_ratio: f32,
    on_subtree_enter: Option<Rc<dyn Fn()>>,
    on_subtree_leave: Option<Rc<dyn Fn()>>,
) -> AnyElement {
    let (x1, y1, x2, y2) = FAST_OUT_SLOW_IN;
    let elev = menu_elevation_for_depth(depth);
    let columns = compute_column_layout(&entries);
    let panel_ref = element_ref();
    let open_submenu: Signal<Option<usize>> = signal(None);
    let submenu_from_keyboard = signal(false);
    let active_idx: Signal<Option<usize>> = signal(None);
    let kbd_pressed_idx: Signal<Option<usize>> = signal(None);
    let open_timer: Stored<Option<Spawned<()>>> = stored(None);
    let close_timer: Stored<Option<Spawned<()>>> = stored(None);
    let reveal_raf: Stored<Option<Spawned<()>>> = stored(None);
    let reveal_fallback: Stored<Option<Spawned<()>>> = stored(None);
    let revealed = signal(reduce_motion());

    if depth == 0 {
        MENU_OPEN_ANIM_CLAIMED.with(|flag| flag.set(true));
    }

    if !revealed.get_untracked() {
        let trigger_reveal = move || {
            if !revealed.get_untracked() {
                revealed.set(true);
            }
        };
        reveal_raf.replace(Some(request_animation_frame(move |_| trigger_reveal())));
        reveal_fallback.replace(Some(set_timeout(
            Duration::from_millis(MENU_FIRST_FRAME_FALLBACK_MS),
            trigger_reveal,
        )));
    }

    let cancel_open_timer = move || {
        if let Some(task) = open_timer.try_with(Option::take).flatten() {
            task.cancel();
        }
    };
    let cancel_close_timer = move || {
        if let Some(task) = close_timer.try_with(Option::take).flatten() {
            task.cancel();
        }
    };
    cleanup(move || {
        if let Some(task) = open_timer.try_with(Option::take).flatten() {
            task.cancel();
        }
        if let Some(task) = close_timer.try_with(Option::take).flatten() {
            task.cancel();
        }
        if let Some(task) = reveal_raf.try_with(Option::take).flatten() {
            task.cancel();
        }
        if let Some(task) = reveal_fallback.try_with(Option::take).flatten() {
            task.cancel();
        }
    });

    let schedule_close_submenu = move || {
        cancel_close_timer();
        let task = set_timeout(SUBMENU_CLOSE_DELAY, move || {
            open_submenu.set(None);
        });
        close_timer.replace(Some(task));
    };

    let entries_rc = Rc::new(entries);
    let row_refs: Rc<Vec<Option<ElementRef>>> = Rc::new(
        entries_rc
            .iter()
            .map(|e| e.is_interactive().then(element_ref))
            .collect(),
    );

    // Move focus into this menu level on mount: focus first enabled item when opened via
    // keyboard (`Right`/`Enter`/`Space`), or focus the presenter container otherwise so
    // keyboard navigation/activation works seamlessly immediately after opening.
    {
        let entries_focus = Rc::clone(&entries_rc);
        let refs_focus = Rc::clone(&row_refs);
        request_animation_frame(move |_| {
            if initial_focus_first && let Some(first) = first_enabled_index(&entries_focus) {
                active_idx.set(Some(first));
                if let Some(Some(r)) = refs_focus.get(first) {
                    r.focus();
                }
                return;
            }
            panel_ref.focus();
        });
    }

    // Keyboard navigation for the currently active leaf menu panel.
    // Automatically suspends while a child submenu is open so arrows/Tab/Left target the submenu.
    // `Escape` is coordinated exclusively via each overlay's `on_cancel` stack so pressing `Esc`
    // in a submenu closes ONLY that submenu and restores focus to its parent `SubMenu` row.
    {
        let entries_key = Rc::clone(&entries_rc);
        let refs_key = Rc::clone(&row_refs);
        let on_close_sub_key = on_close_submenu.clone();

        effect(move || {
            if open_submenu.get().is_some() {
                kbd_pressed_idx.set(None);
                return;
            }
            let nav_opts = KeyOptions {
                when: When::Always,
                repeat: true,
                ..Default::default()
            };
            let act_opts = KeyOptions {
                when: When::Always,
                repeat: false,
                ..Default::default()
            };

            let focus_index = {
                let refs = Rc::clone(&refs_key);
                Rc::new(move |idx: usize| {
                    active_idx.set(Some(idx));
                    if let Some(Some(r)) = refs.get(idx) {
                        r.focus();
                    }
                })
            };

            {
                let entries = Rc::clone(&entries_key);
                let focus = Rc::clone(&focus_index);
                on_key_with("down", nav_opts, move |_| {
                    if let Some(next) = next_enabled_index(&entries, active_idx.get_untracked()) {
                        focus(next);
                    }
                });
            }
            {
                let entries = Rc::clone(&entries_key);
                let focus = Rc::clone(&focus_index);
                on_key_with("up", nav_opts, move |_| {
                    if let Some(prev) = prev_enabled_index(&entries, active_idx.get_untracked()) {
                        focus(prev);
                    }
                });
            }
            {
                let entries = Rc::clone(&entries_key);
                let focus = Rc::clone(&focus_index);
                on_key_with("home", act_opts, move |_| {
                    if let Some(first) = first_enabled_index(&entries) {
                        focus(first);
                    }
                });
            }
            {
                let entries = Rc::clone(&entries_key);
                let focus = Rc::clone(&focus_index);
                on_key_with("end", act_opts, move |_| {
                    if let Some(last) = last_enabled_index(&entries) {
                        focus(last);
                    }
                });
            }
            {
                let entries = Rc::clone(&entries_key);
                on_key_with("right", act_opts, move |_| {
                    if let Some(idx) = active_idx.get_untracked()
                        && entries
                            .get(idx)
                            .is_some_and(|e| e.is_interactive() && e.is_sub_menu())
                    {
                        cancel_open_timer();
                        cancel_close_timer();
                        submenu_from_keyboard.set(true);
                        open_submenu.set(Some(idx));
                    }
                });
            }
            if let Some(close_sub) = on_close_sub_key.clone() {
                on_key_with("left", act_opts, move |_| {
                    cancel_open_timer();
                    cancel_close_timer();
                    close_sub();
                });
            }
            // Trap `Tab` and `Shift+Tab` inside the open menu (`MenuFlyoutKeyPressProcess.h`).
            on_key_with("tab", act_opts, |_| {});
            on_key_with("shift+tab", act_opts, |_| {});
        });
    }

    let reveal_duration = if reduce_motion() {
        0.0
    } else {
        DURATION_NORMAL_MS
    };
    let reveal_slide_y = if depth == 0 {
        MENU_REVEAL_SLIDE_Y
    } else {
        SUBMENU_REVEAL_SLIDE_Y
    };

    let entries_down = Rc::clone(&entries_rc);
    let entries_up = Rc::clone(&entries_rc);
    let on_close_up = Rc::clone(&on_close);

    let mut items_wrap = view()
        .flex_col()
        .transition_transform()
        .duration(reveal_duration)
        .ease_bezier(x1, y1, x2, y2)
        .translate_y(move || {
            if revealed.get() {
                px(0.0)
            } else {
                px(-reveal_slide_y)
            }
        });

    for (idx, entry) in entries_rc.iter().enumerate() {
        match entry {
            MenuFlyoutEntry::Separator => {
                items_wrap = items_wrap.child(
                    view()
                        .role(AccessibilityRole::None)
                        .w_full()
                        .h(px(STROKE_THIN))
                        .my(px(MENU_SEPARATOR_MARGIN_Y))
                        .bg(FluentColors::divider_stroke())
                        .on_mouse_enter(move |_: &MouseEvent| {
                            cancel_open_timer();
                            if open_submenu.get_untracked().is_some() {
                                schedule_close_submenu();
                            }
                        }),
                );
            }
            MenuFlyoutEntry::Item {
                label,
                icon,
                shortcut,
                disabled,
                on_click,
            } => {
                let disabled = *disabled;
                let row_ref = row_refs[idx];
                let hovered = signal(false);
                let pressed = signal(false);
                let on_click = Rc::clone(on_click);
                let on_close = Rc::clone(&on_close);
                let fg = if disabled {
                    FluentColors::text_disabled()
                } else {
                    FluentColors::text_primary()
                };
                let is_pressed = move || pressed.get() || kbd_pressed_idx.get() == Some(idx);

                let mut row = view()
                    .role(AccessibilityRole::Menuitem)
                    .label(label.clone())
                    .accessibility_state(AccessibilityState {
                        disabled,
                        ..Default::default()
                    })
                    .focusable(!disabled)
                    .focus_visible(focus_ring)
                    .h(px(MENU_ITEM_MIN_HEIGHT))
                    .mx(px(MENU_ITEM_MARGIN_X))
                    .my(px(MENU_ITEM_MARGIN_Y))
                    .px(px(MENU_ITEM_PAD_X))
                    .rounded(px(CONTROL_CORNER_RADIUS))
                    .flex_row()
                    .items_center()
                    .bg(move || {
                        if disabled {
                            AdaptiveColor::TRANSPARENT
                        } else if is_pressed() {
                            FluentColors::subtle_tertiary()
                        } else if hovered.get() {
                            FluentColors::subtle_secondary()
                        } else {
                            AdaptiveColor::TRANSPARENT
                        }
                    })
                    .transition_colors()
                    .duration(if reduce_motion() {
                        0.0
                    } else {
                        DURATION_FASTER_MS
                    })
                    .ease_bezier(x1, y1, x2, y2)
                    .on_mouse_enter(move |_: &MouseEvent| {
                        cancel_open_timer();
                        if !disabled {
                            hovered.set(true);
                            active_idx.set(Some(idx));
                        }
                        if open_submenu.get_untracked().is_some() {
                            schedule_close_submenu();
                        }
                    })
                    .on_mouse_leave(move |_: &MouseEvent| {
                        hovered.set(false);
                        pressed.set(false);
                    })
                    .on_focus(move || {
                        if !disabled {
                            active_idx.set(Some(idx));
                        }
                    })
                    .on_press_down(move |_: &PressEvent| {
                        if !disabled {
                            pressed.set(true);
                        }
                    })
                    .on_press_up(move |_: &PressEvent| pressed.set(false))
                    .on_press(move || {
                        if !disabled {
                            pressed.set(false);
                            on_click();
                            on_close();
                        }
                    });
                if let Some(r) = row_ref {
                    row = row.element_ref(&r);
                }
                if columns.has_dual_columns {
                    row = row.child(render_check_slot(None, disabled, move || false));
                    row = row.child(render_leading_icon(*icon, disabled));
                } else if columns.has_leading_slot {
                    row = row.child(render_leading_icon(*icon, disabled));
                }
                row = row.child(
                    text(label.clone())
                        .flex_1()
                        .whitespace_nowrap()
                        .overflow_hidden()
                        .text_size(px(TYPE_BODY))
                        .line_height(px(19.0))
                        .font_weight(FontWeight::NORMAL)
                        .text_color(fg),
                );
                if let Some(sc) = render_shortcut(shortcut.clone(), disabled) {
                    row = row.child(sc);
                }
                items_wrap = items_wrap.child(row);
            }
            MenuFlyoutEntry::Toggle {
                label,
                icon,
                shortcut,
                checked,
                disabled,
                on_toggle,
            } => {
                let disabled = *disabled;
                let row_ref = row_refs[idx];
                let hovered = signal(false);
                let pressed = signal(false);
                let checked_a11y = Rc::clone(checked);
                let checked_press = Rc::clone(checked);
                let checked_glyph = Rc::clone(checked);
                let on_toggle = Rc::clone(on_toggle);
                let on_close = Rc::clone(&on_close);
                let fg = if disabled {
                    FluentColors::text_disabled()
                } else {
                    FluentColors::text_primary()
                };
                let is_pressed = move || pressed.get() || kbd_pressed_idx.get() == Some(idx);
                let is_active = move || hovered.get() || is_pressed();

                let mut row = view()
                    .role(AccessibilityRole::MenuItemCheckbox)
                    .label(label.clone())
                    .accessibility_state(move || AccessibilityState {
                        disabled,
                        checked: Some(if checked_a11y() {
                            Checked::True
                        } else {
                            Checked::False
                        }),
                        ..Default::default()
                    })
                    .focusable(!disabled)
                    .focus_visible(focus_ring)
                    .h(px(MENU_ITEM_MIN_HEIGHT))
                    .mx(px(MENU_ITEM_MARGIN_X))
                    .my(px(MENU_ITEM_MARGIN_Y))
                    .px(px(MENU_ITEM_PAD_X))
                    .rounded(px(CONTROL_CORNER_RADIUS))
                    .flex_row()
                    .items_center()
                    .bg(move || {
                        if disabled {
                            AdaptiveColor::TRANSPARENT
                        } else if is_pressed() {
                            FluentColors::subtle_tertiary()
                        } else if hovered.get() {
                            FluentColors::subtle_secondary()
                        } else {
                            AdaptiveColor::TRANSPARENT
                        }
                    })
                    .transition_colors()
                    .duration(if reduce_motion() {
                        0.0
                    } else {
                        DURATION_FASTER_MS
                    })
                    .ease_bezier(x1, y1, x2, y2)
                    .on_mouse_enter(move |_: &MouseEvent| {
                        cancel_open_timer();
                        if !disabled {
                            hovered.set(true);
                            active_idx.set(Some(idx));
                        }
                        if open_submenu.get_untracked().is_some() {
                            schedule_close_submenu();
                        }
                    })
                    .on_mouse_leave(move |_: &MouseEvent| {
                        hovered.set(false);
                        pressed.set(false);
                    })
                    .on_focus(move || {
                        if !disabled {
                            active_idx.set(Some(idx));
                        }
                    })
                    .on_press_down(move |_: &PressEvent| {
                        if !disabled {
                            pressed.set(true);
                        }
                    })
                    .on_press_up(move |_: &PressEvent| pressed.set(false))
                    .on_press(move || {
                        if !disabled {
                            pressed.set(false);
                            on_toggle(!checked_press());
                            on_close();
                        }
                    });
                if let Some(r) = row_ref {
                    row = row.element_ref(&r);
                }
                if columns.has_dual_columns {
                    row = row.child(render_check_slot(
                        Some(CheckIndicator::Toggle(checked_glyph)),
                        disabled,
                        is_active,
                    ));
                    row = row.child(render_leading_icon(*icon, disabled));
                } else {
                    row = row.child(render_shared_check_slot(
                        Some(CheckIndicator::Toggle(checked_glyph)),
                        disabled,
                        is_active,
                    ));
                }
                row = row.child(
                    text(label.clone())
                        .flex_1()
                        .whitespace_nowrap()
                        .overflow_hidden()
                        .text_size(px(TYPE_BODY))
                        .line_height(px(19.0))
                        .font_weight(FontWeight::NORMAL)
                        .text_color(fg),
                );
                if let Some(sc) = render_shortcut(shortcut.clone(), disabled) {
                    row = row.child(sc);
                }
                items_wrap = items_wrap.child(row);
            }
            MenuFlyoutEntry::Radio {
                label,
                icon,
                shortcut,
                selected,
                disabled,
                on_select,
            } => {
                let disabled = *disabled;
                let row_ref = row_refs[idx];
                let hovered = signal(false);
                let pressed = signal(false);
                let selected_a11y = Rc::clone(selected);
                let selected_bullet = Rc::clone(selected);
                let on_select = Rc::clone(on_select);
                let on_close = Rc::clone(&on_close);
                let fg = if disabled {
                    FluentColors::text_disabled()
                } else {
                    FluentColors::text_primary()
                };
                let is_pressed = move || pressed.get() || kbd_pressed_idx.get() == Some(idx);
                let is_active = move || hovered.get() || is_pressed();

                let mut row = view()
                    .role(AccessibilityRole::MenuItemRadio)
                    .label(label.clone())
                    .accessibility_state(move || AccessibilityState {
                        disabled,
                        checked: Some(if selected_a11y() {
                            Checked::True
                        } else {
                            Checked::False
                        }),
                        ..Default::default()
                    })
                    .focusable(!disabled)
                    .focus_visible(focus_ring)
                    .h(px(MENU_ITEM_MIN_HEIGHT))
                    .mx(px(MENU_ITEM_MARGIN_X))
                    .my(px(MENU_ITEM_MARGIN_Y))
                    .px(px(MENU_ITEM_PAD_X))
                    .rounded(px(CONTROL_CORNER_RADIUS))
                    .flex_row()
                    .items_center()
                    .bg(move || {
                        if disabled {
                            AdaptiveColor::TRANSPARENT
                        } else if is_pressed() {
                            FluentColors::subtle_tertiary()
                        } else if hovered.get() {
                            FluentColors::subtle_secondary()
                        } else {
                            AdaptiveColor::TRANSPARENT
                        }
                    })
                    .transition_colors()
                    .duration(if reduce_motion() {
                        0.0
                    } else {
                        DURATION_FASTER_MS
                    })
                    .ease_bezier(x1, y1, x2, y2)
                    .on_mouse_enter(move |_: &MouseEvent| {
                        cancel_open_timer();
                        if !disabled {
                            hovered.set(true);
                            active_idx.set(Some(idx));
                        }
                        if open_submenu.get_untracked().is_some() {
                            schedule_close_submenu();
                        }
                    })
                    .on_mouse_leave(move |_: &MouseEvent| {
                        hovered.set(false);
                        pressed.set(false);
                    })
                    .on_focus(move || {
                        if !disabled {
                            active_idx.set(Some(idx));
                        }
                    })
                    .on_press_down(move |_: &PressEvent| {
                        if !disabled {
                            pressed.set(true);
                        }
                    })
                    .on_press_up(move |_: &PressEvent| pressed.set(false))
                    .on_press(move || {
                        if !disabled {
                            pressed.set(false);
                            on_select();
                            on_close();
                        }
                    });
                if let Some(r) = row_ref {
                    row = row.element_ref(&r);
                }
                if columns.has_dual_columns {
                    row = row.child(render_check_slot(
                        Some(CheckIndicator::Radio(selected_bullet)),
                        disabled,
                        is_active,
                    ));
                    row = row.child(render_leading_icon(*icon, disabled));
                } else {
                    row = row.child(render_shared_check_slot(
                        Some(CheckIndicator::Radio(selected_bullet)),
                        disabled,
                        is_active,
                    ));
                }
                row = row.child(
                    text(label.clone())
                        .flex_1()
                        .whitespace_nowrap()
                        .overflow_hidden()
                        .text_size(px(TYPE_BODY))
                        .line_height(px(19.0))
                        .font_weight(FontWeight::NORMAL)
                        .text_color(fg),
                );
                if let Some(sc) = render_shortcut(shortcut.clone(), disabled) {
                    row = row.child(sc);
                }
                items_wrap = items_wrap.child(row);
            }
            MenuFlyoutEntry::SubMenu {
                label,
                icon,
                disabled,
                items,
            } => {
                let disabled = *disabled;
                let sub_row_ref = row_refs[idx].unwrap_or_else(element_ref);
                let hovered = signal(false);
                let pressed = signal(false);
                let sub_items = items.clone();
                let on_close_sub = Rc::clone(&on_close);
                let parent_enter = on_subtree_enter.clone();
                let parent_leave = on_subtree_leave.clone();
                let fg = if disabled {
                    FluentColors::text_disabled()
                } else {
                    FluentColors::text_primary()
                };
                let is_pressed = move || pressed.get() || kbd_pressed_idx.get() == Some(idx);

                let mut row = view()
                    .element_ref(&sub_row_ref)
                    .role(AccessibilityRole::Menuitem)
                    .label(label.clone())
                    .accessibility_state(move || AccessibilityState {
                        disabled,
                        has_popup: true,
                        expanded: Some(open_submenu.get() == Some(idx)),
                        ..Default::default()
                    })
                    .focusable(!disabled)
                    .focus_visible(focus_ring)
                    .h(px(MENU_ITEM_MIN_HEIGHT))
                    .mx(px(MENU_ITEM_MARGIN_X))
                    .my(px(MENU_ITEM_MARGIN_Y))
                    .px(px(MENU_ITEM_PAD_X))
                    .rounded(px(CONTROL_CORNER_RADIUS))
                    .flex_row()
                    .items_center()
                    .bg(move || {
                        if disabled {
                            AdaptiveColor::TRANSPARENT
                        } else if is_pressed() {
                            FluentColors::subtle_tertiary()
                        } else if hovered.get() || open_submenu.get() == Some(idx) {
                            FluentColors::subtle_secondary()
                        } else {
                            AdaptiveColor::TRANSPARENT
                        }
                    })
                    .transition_colors()
                    .duration(if reduce_motion() {
                        0.0
                    } else {
                        DURATION_FASTER_MS
                    })
                    .ease_bezier(x1, y1, x2, y2)
                    .on_mouse_enter(move |_: &MouseEvent| {
                        cancel_open_timer();
                        if !disabled {
                            hovered.set(true);
                            active_idx.set(Some(idx));
                            if open_submenu.get_untracked() == Some(idx) {
                                cancel_close_timer();
                            } else {
                                if open_submenu.get_untracked().is_some() {
                                    schedule_close_submenu();
                                }
                                let task = set_timeout(SUBMENU_SHOW_DELAY, move || {
                                    cancel_close_timer();
                                    submenu_from_keyboard.set(false);
                                    open_submenu.set(Some(idx));
                                });
                                open_timer.replace(Some(task));
                            }
                        }
                    })
                    .on_mouse_leave(move |_: &MouseEvent| {
                        hovered.set(false);
                        pressed.set(false);
                        cancel_open_timer();
                        if open_submenu.get_untracked() == Some(idx) {
                            schedule_close_submenu();
                        }
                    })
                    .on_focus(move || {
                        if !disabled {
                            active_idx.set(Some(idx));
                        }
                    })
                    .on_press_down(move |_: &PressEvent| {
                        if !disabled {
                            pressed.set(true);
                        }
                    })
                    .on_press_up(move |_: &PressEvent| pressed.set(false))
                    .on_press(move || {
                        if !disabled {
                            cancel_open_timer();
                            cancel_close_timer();
                            pressed.set(false);
                            submenu_from_keyboard.set(false);
                            open_submenu.set(Some(idx));
                        }
                    });
                if columns.has_dual_columns {
                    row = row.child(render_check_slot(None, disabled, move || false));
                    row = row.child(render_leading_icon(*icon, disabled));
                } else if columns.has_leading_slot {
                    row = row.child(render_leading_icon(*icon, disabled));
                }
                row = row
                    .child(
                        text(label.clone())
                            .flex_1()
                            .whitespace_nowrap()
                            .overflow_hidden()
                            .text_size(px(TYPE_BODY))
                            .line_height(px(19.0))
                            .font_weight(FontWeight::NORMAL)
                            .text_color(fg),
                    )
                    .child(render_submenu_chevron(disabled, is_pressed));

                // Submenu mount/exit lifecycle: `250ms` vertical clip reveal from `67%` height on
                // open (no open fade), `83ms` linear fade-out before unmount on close (`0ms` when
                // `reduce_motion()`).
                let sub_mounted = signal(false);
                let sub_exiting = signal(false);
                let sub_fade_opacity = animated_value(1.0_f32);
                let sub_gen = stored(0_u64);

                effect(move || {
                    let is_open = !disabled && open_submenu.get() == Some(idx);
                    if is_open {
                        let g = sub_gen.get().wrapping_add(1);
                        sub_gen.replace(g);
                        sub_exiting.set(false);
                        sub_fade_opacity.set(1.0);
                        sub_mounted.set(true);
                    } else if sub_mounted.get_untracked() && !sub_exiting.get_untracked() {
                        let g = sub_gen.get().wrapping_add(1);
                        sub_gen.replace(g);
                        if reduce_motion() {
                            sub_mounted.set(false);
                            sub_exiting.set(false);
                        } else {
                            sub_exiting.set(true);
                            let fade_end =
                                sub_fade_opacity.timing(0.0, MENU_CLOSE_FADE_MS, Easing::Linear);
                            spawn(async move {
                                let _ = fade_end.await;
                                if sub_gen.get() == g {
                                    sub_mounted.set(false);
                                    sub_exiting.set(false);
                                }
                            });
                        }
                    }
                });

                let enter_chain: Rc<dyn Fn()> = {
                    let p_enter = parent_enter.clone();
                    Rc::new(move || {
                        cancel_open_timer();
                        cancel_close_timer();
                        if let Some(cb) = &p_enter {
                            cb();
                        }
                    })
                };
                let leave_chain: Rc<dyn Fn()> = {
                    let p_leave = parent_leave.clone();
                    Rc::new(move || {
                        if open_submenu.get_untracked() == Some(idx) {
                            schedule_close_submenu();
                        }
                        if let Some(cb) = &p_leave {
                            cb();
                        }
                    })
                };

                let submenu_overlay = when(
                    move || sub_mounted.get(),
                    move || {
                        let close_all = Rc::clone(&on_close_sub);
                        let close_this: Rc<dyn Fn()> = Rc::new(move || {
                            cancel_open_timer();
                            cancel_close_timer();
                            open_submenu.set(None);
                            sub_row_ref.focus();
                        });
                        let on_enter_overlay = Rc::clone(&enter_chain);
                        let on_leave_overlay = Rc::clone(&leave_chain);
                        let on_enter_child = Rc::clone(&enter_chain);
                        let on_leave_child = Rc::clone(&leave_chain);
                        let focus_first = submenu_from_keyboard.get_untracked();

                        overlay()
                            .anchor_beside(&sub_row_ref, &panel_ref)
                            .placement(Placement::Right)
                            .align(Align::Start)
                            .offset(px(SUBMENU_OVERLAP_OFFSET))
                            .margin(px(8.0))
                            .translate_y(px(-SUBMENU_ALIGN_OFFSET_Y))
                            .closing(move || sub_exiting.get())
                            .bind_opacity(&sub_fade_opacity)
                            .style_with(move |s| {
                                if sub_exiting.get() {
                                    s.pointer_events(PointerEvents::None)
                                } else {
                                    s.pointer_events(PointerEvents::Auto)
                                }
                            })
                            .on_mouse_enter(move |_: &MouseEvent| {
                                on_enter_overlay();
                            })
                            .on_mouse_leave(move |_: &MouseEvent| {
                                on_leave_overlay();
                            })
                            .on_cancel(move || {
                                cancel_open_timer();
                                cancel_close_timer();
                                open_submenu.set(None);
                                sub_row_ref.focus();
                            })
                            .child(menu_flyout_panel_inner(
                                sub_items.clone(),
                                close_all,
                                Some(close_this),
                                depth + 1,
                                focus_first,
                                SUBMENU_OPEN_CLOSED_RATIO,
                                Some(on_enter_child),
                                Some(on_leave_child),
                            ))
                    },
                );

                items_wrap = items_wrap.child(view().flex_col().child(row).child(submenu_overlay));
            }
        }
    }

    // Live Direct2D In-App Acrylic frosted-glass interior (`7px` inner radius strictly inside the
    // `1px` outer `border_overlay` gutter so blur & tint never double-composite or bleed outside
    // the `8px` corners).
    let list = acrylic_in_app_backdrop(view())
        .rounded(px((OVERLAY_CORNER_RADIUS - STROKE_THIN).max(0.0)))
        .overflow_hidden()
        .element_ref(&panel_ref)
        .role(AccessibilityRole::Menu)
        .focusable(true)
        .capture_keys(menu_key_capture())
        .min_w(px(MENU_MIN_WIDTH))
        .py(px(MENU_PRESENTER_PAD_Y))
        .px(px(0.0))
        .flex_col()
        .on_key_down(move |ev: &KeyEvent| {
            if open_submenu.get_untracked().is_some() {
                return;
            }
            if is_trigger_activate_key(ev)
                && let Some(idx) = active_idx.get_untracked()
                && entries_down
                    .get(idx)
                    .is_some_and(MenuFlyoutEntry::is_interactive)
            {
                kbd_pressed_idx.set(Some(idx));
            }
        })
        .on_key_up(move |ev: &KeyEvent| {
            if open_submenu.get_untracked().is_some() {
                return;
            }
            if is_activate_key_release(ev)
                && let Some(idx) = kbd_pressed_idx.get_untracked()
            {
                kbd_pressed_idx.set(None);
                cancel_open_timer();
                cancel_close_timer();
                activate_entry(
                    &entries_up,
                    idx,
                    &on_close_up,
                    open_submenu,
                    submenu_from_keyboard,
                );
            }
        })
        .on_blur(move || {
            kbd_pressed_idx.set(None);
        })
        .child(items_wrap);

    // Unified WinUI 3 `MenuPopupThemeTransition`: frame 0 mounts cleanly at `closed_ratio`
    // (`50%` root / `67%` submenu), then `shadow_backdrop`, `acrylic_host_backdrop`,
    // `clipped_card`, `border_overlay`, and `items_wrap` animate simultaneously over `250ms`
    // `FAST_OUT_SLOW_IN` so the Acrylic interior, cross-HWND blur, `1px` outer border (including
    // the moving bottom edge!), and `32dp` elevation shadow unfold in lockstep with zero flash or
    // border pop-in.
    //
    // `shadow_bounds_reserve` locks the popup's untransformed final shadow extent into
    // `drawn_area` from Frame 0 so `NshPopup` allocates its final HWND rectangle once on open
    // and never calls `SetWindowPos` mid-unfold (eliminating the 1-frame vertical jump caused by
    // `shadow_backdrop`'s `scale_y` growing its shadow outset past `MOTION_ROOM`).
    let shadow_reserve_outset = (elev.key_offset_y.abs() + 1.5 * elev.key_blur).ceil() + 2.0;
    let shadow_bounds_reserve = view()
        .absolute()
        .inset(px(-shadow_reserve_outset))
        .pointer_events(PointerEvents::None);

    let shadow_backdrop = view()
        .absolute()
        .inset(px(0.0))
        .rounded(px(OVERLAY_CORNER_RADIUS))
        .origin_top()
        .pointer_events(PointerEvents::None)
        .style_with(move |s| s.shadow(elevation_shadows(elev)))
        .transition_transform()
        .duration(reveal_duration)
        .ease_bezier(x1, y1, x2, y2)
        .scale_y(move || {
            if revealed.get() {
                1.0_f32
            } else {
                closed_ratio
            }
        });

    let clipped_card = view()
        .p(px(STROKE_THIN))
        .rounded(px(OVERLAY_CORNER_RADIUS))
        .transition_clip_path()
        .duration(reveal_duration)
        .ease_bezier(x1, y1, x2, y2)
        .clip_path(move || {
            if revealed.get() {
                ClipInset::new().rounded(px(OVERLAY_CORNER_RADIUS))
            } else {
                ClipInset::new()
                    .bottom(percentage(1.0 - closed_ratio))
                    .rounded(px(OVERLAY_CORNER_RADIUS))
            }
        })
        .child(list);

    let border_overlay = view()
        .absolute()
        .inset(px(0.0))
        .z_index(1)
        .rounded(px(OVERLAY_CORNER_RADIUS))
        .border(px(STROKE_THIN))
        .border_color(FluentColors::surface_stroke_flyout())
        .origin_top()
        .pointer_events(PointerEvents::None)
        .transition_transform()
        .duration(reveal_duration)
        .ease_bezier(x1, y1, x2, y2)
        .scale_y(move || {
            if revealed.get() {
                1.0_f32
            } else {
                closed_ratio
            }
        });

    let mut panel = view()
        .relative()
        .child(shadow_bounds_reserve)
        .child(shadow_backdrop);

    #[cfg(windows)]
    {
        // Real Windows 11 Compositor cross-HWND Acrylic blur (`CreateHostBackdropBrush`) scaled in
        // lockstep with `border_overlay` and `shadow_backdrop` so its rounded corners stay strictly
        // inside the `1px` border on every intermediate frame of the `250ms` unfold animation.
        let acrylic_host_backdrop = view()
            .absolute()
            .inset(px(STROKE_THIN))
            .rounded(px((OVERLAY_CORNER_RADIUS - STROKE_THIN).max(0.0)))
            .origin_top()
            .pointer_events(PointerEvents::None)
            .windows_backdrop(nsh_core::WindowsBackdrop::default())
            .transition_transform()
            .duration(reveal_duration)
            .ease_bezier(x1, y1, x2, y2)
            .scale_y(move || {
                if revealed.get() {
                    1.0_f32
                } else {
                    closed_ratio
                }
            });
        panel = panel.child(acrylic_host_backdrop);
    }

    panel
        .child(clipped_card)
        .child(border_overlay)
        .into_element()
}

#[inline]
fn is_trigger_activate_key(ev: &KeyEvent) -> bool {
    !ev.repeat
        && !ev.modifiers.ctrl
        && !ev.modifiers.alt
        && !ev.modifiers.cmd
        && (ev.key.as_ref() == "Enter" || ev.key.as_ref() == " " || ev.code.as_ref() == "Space")
}

#[inline]
fn is_activate_key_release(ev: &KeyEvent) -> bool {
    ev.key.as_ref() == "Enter" || ev.key.as_ref() == " " || ev.code.as_ref() == "Space"
}

/// Wraps any `trigger` element so clicking or right-clicking (`ContextMenu`) opens an anchored
/// WinUI 3 `MenuFlyout` overlay with outside-press and `Esc` dismissal.
pub fn menu_flyout_trigger(
    trigger: impl IntoElement,
    entries: impl Fn() -> Vec<MenuFlyoutEntry> + 'static,
) -> impl IntoElement {
    let open = signal(false);
    let mounted = signal(false);
    let exiting = signal(false);
    let opened_by_keyboard = signal(false);
    let fade_opacity = animated_value(1.0_f32);
    let generation = stored(0_u64);
    let trigger_hovered = signal(false);
    let press_started_on_trigger = stored(false);
    let suppress_next_open = stored(false);
    let closed_by_outside = stored(false);
    let context_point: Signal<Option<Point<Points>>> = signal(None);
    let trigger_ref = element_ref();
    let overlay_ref = element_ref();
    let entries_fn = Rc::new(entries);

    effect(move || {
        if open.get() {
            let g = generation.get().wrapping_add(1);
            generation.replace(g);
            closed_by_outside.replace(false);
            exiting.set(false);
            fade_opacity.set(1.0);
            mounted.set(true);
        } else if mounted.get_untracked() && !exiting.get_untracked() {
            if !closed_by_outside.replace(false) {
                trigger_ref.focus_back(overlay_ref);
            }
            let g = generation.get().wrapping_add(1);
            generation.replace(g);
            if reduce_motion() {
                mounted.set(false);
                exiting.set(false);
            } else {
                exiting.set(true);
                let fade_end = fade_opacity.timing(0.0, MENU_CLOSE_FADE_MS, Easing::Linear);
                spawn(async move {
                    let _ = fade_end.await;
                    if generation.get() == g {
                        mounted.set(false);
                        exiting.set(false);
                    }
                });
            }
        }
    });

    let toggle_anchored = move |from_keyboard: bool| {
        let next = !open.get_untracked();
        if next {
            context_point.set(None);
            opened_by_keyboard.set(from_keyboard);
        }
        open.set(next);
    };

    let trigger_host = view()
        .element_ref(&trigger_ref)
        .accessibility_state(move || AccessibilityState {
            has_popup: true,
            expanded: Some(open.get()),
            ..Default::default()
        })
        .on_mouse_enter(move |_: &MouseEvent| trigger_hovered.set(true))
        .on_mouse_leave(move |_: &MouseEvent| {
            trigger_hovered.set(false);
            press_started_on_trigger.replace(false);
            suppress_next_open.replace(false);
        })
        .on_touch(move |ev: &TouchEvent| match ev.phase {
            TouchPhase::Start => {
                press_started_on_trigger.replace(true);
            }
            TouchPhase::End => {
                if ev
                    .points
                    .iter()
                    .any(|p| p.pointer_type == PointerType::Touch)
                {
                    let started_here = press_started_on_trigger.replace(false);
                    if !suppress_next_open.replace(false) && started_here {
                        toggle_anchored(false);
                    }
                } else {
                    press_started_on_trigger.replace(false);
                }
            }
            TouchPhase::Cancel => {
                press_started_on_trigger.replace(false);
            }
            TouchPhase::Move => {}
        })
        .on_mouse_up(move |ev: &MouseEvent| {
            if ev.button == Some(MouseButton::Left) {
                let started_here = press_started_on_trigger.replace(false);
                if suppress_next_open.replace(false) {
                    return;
                }
                if started_here {
                    toggle_anchored(false);
                }
            }
        })
        .on_key_down(move |ev: &KeyEvent| {
            if is_trigger_activate_key(ev) {
                suppress_next_open.replace(false);
                toggle_anchored(true);
            }
        })
        .on_context_menu(move |ev: &ContextMenuEvent| {
            press_started_on_trigger.replace(false);
            suppress_next_open.replace(false);
            if ev.pointer_type.is_some() {
                context_point.set(Some(ev.page_position));
                opened_by_keyboard.set(false);
            } else {
                context_point.set(None);
                opened_by_keyboard.set(true);
            }
            open.set(true);
        })
        .child(trigger);

    let menu_overlay = when(
        move || mounted.get(),
        move || {
            let items = entries_fn();
            let close_cb: Rc<dyn Fn()> = Rc::new(move || open.set(false));
            let focus_first = opened_by_keyboard.get_untracked();

            overlay()
                .element_ref(&overlay_ref)
                .anchor_to(move || {
                    if let Some(pt) = context_point.get() {
                        OverlayAnchor::Point(pt)
                    } else {
                        trigger_ref
                            .node()
                            .map_or(OverlayAnchor::None, OverlayAnchor::Content)
                    }
                })
                .placement(Placement::Bottom)
                .align(Align::Start)
                .offset(move || {
                    if context_point.get().is_some() {
                        px(0.0)
                    } else {
                        px(4.0)
                    }
                })
                .margin(px(8.0))
                .closing(move || exiting.get())
                .bind_opacity(&fade_opacity)
                .style_with(move |s| {
                    if exiting.get() {
                        s.pointer_events(PointerEvents::None)
                    } else {
                        s.pointer_events(PointerEvents::Auto)
                    }
                })
                .on_press_outside(move |_: &Point<Points>| {
                    if trigger_hovered.get_untracked() {
                        suppress_next_open.replace(true);
                    }
                    closed_by_outside.replace(true);
                    open.set(false);
                })
                .on_cancel(move || {
                    suppress_next_open.replace(false);
                    open.set(false);
                })
                .child(menu_flyout_panel_inner(
                    items,
                    close_cb,
                    None,
                    0,
                    focus_first,
                    MENU_OPEN_CLOSED_RATIO,
                    None,
                    None,
                ))
        },
    );

    view().child(trigger_host).child(menu_overlay)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_ICON: IconSource = IconSource::path("M2 2H18V18H2Z");

    #[test]
    fn menu_flyout_entry_builders_set_expected_fields() {
        let item = MenuFlyoutEntry::item("Copy", || {})
            .with_icon(SAMPLE_ICON)
            .with_shortcut("Ctrl+C")
            .with_disabled(true);
        match item {
            MenuFlyoutEntry::Item {
                label,
                icon,
                shortcut,
                disabled,
                ..
            } => {
                assert_eq!(label.as_ref(), "Copy");
                assert_eq!(icon, Some(SAMPLE_ICON));
                assert_eq!(shortcut.as_deref(), Some("Ctrl+C"));
                assert!(disabled);
            }
            other => panic!("expected Item, got {other:?}"),
        }

        let icon_item = MenuFlyoutEntry::item_with_icon("Cut", SAMPLE_ICON, || {});
        assert!(icon_item.is_interactive());

        let sc_item = MenuFlyoutEntry::item_with_shortcut("Paste", "Ctrl+V", || {});
        match sc_item {
            MenuFlyoutEntry::Item { shortcut, .. } => {
                assert_eq!(shortcut.as_deref(), Some("Ctrl+V"));
            }
            other => panic!("expected Item, got {other:?}"),
        }

        let toggle = MenuFlyoutEntry::toggle("Word wrap", || true, |_| {});
        assert!(toggle.is_interactive());

        let radio = MenuFlyoutEntry::radio("Medium", || false, || {});
        assert!(radio.is_interactive());
        match radio {
            MenuFlyoutEntry::Radio { icon, .. } => assert_eq!(icon, None),
            other => panic!("expected Radio, got {other:?}"),
        }

        let radio_with_icon =
            MenuFlyoutEntry::radio("Large", || true, || {}).with_icon(SAMPLE_ICON);
        match radio_with_icon {
            MenuFlyoutEntry::Radio { icon, .. } => assert_eq!(icon, Some(SAMPLE_ICON)),
            other => panic!("expected Radio, got {other:?}"),
        }

        let sep = MenuFlyoutEntry::separator();
        assert!(!sep.is_interactive());

        let sub = MenuFlyoutEntry::sub_menu("More", vec![MenuFlyoutEntry::item("About", || {})]);
        assert!(sub.is_interactive());
        assert!(sub.is_sub_menu());
    }

    #[test]
    fn column_layout_aligns_check_and_icon_columns_across_menu() {
        let plain = vec![
            MenuFlyoutEntry::item("Cut", || {}),
            MenuFlyoutEntry::separator(),
            MenuFlyoutEntry::item("Paste", || {}),
        ];
        assert_eq!(
            compute_column_layout(&plain),
            MenuColumnLayout {
                has_leading_slot: false,
                has_dual_columns: false,
            }
        );

        let with_icon = vec![
            MenuFlyoutEntry::item_with_icon("Copy", SAMPLE_ICON, || {}),
            MenuFlyoutEntry::item("Paste", || {}),
        ];
        assert_eq!(
            compute_column_layout(&with_icon),
            MenuColumnLayout {
                has_leading_slot: true,
                has_dual_columns: false,
            }
        );

        let with_radio = vec![
            MenuFlyoutEntry::radio("Small", || true, || {}),
            MenuFlyoutEntry::item("Reset", || {}),
        ];
        assert_eq!(
            compute_column_layout(&with_radio),
            MenuColumnLayout {
                has_leading_slot: true,
                has_dual_columns: false,
            }
        );

        // Mixed menu with icon items AND icon-less toggle/radio items shares ONE leading column.
        let mixed_shared = vec![
            MenuFlyoutEntry::item_with_icon("New", SAMPLE_ICON, || {}),
            MenuFlyoutEntry::toggle("Auto Save", || true, |_| {}),
            MenuFlyoutEntry::radio("Standard", || true, || {}),
        ];
        assert_eq!(
            compute_column_layout(&mixed_shared),
            MenuColumnLayout {
                has_leading_slot: true,
                has_dual_columns: false,
            }
        );

        let with_radio_icon = vec![
            MenuFlyoutEntry::radio("Small", || true, || {}).with_icon(SAMPLE_ICON),
            MenuFlyoutEntry::item("Reset", || {}),
        ];
        assert_eq!(
            compute_column_layout(&with_radio_icon),
            MenuColumnLayout {
                has_leading_slot: true,
                has_dual_columns: true,
            }
        );

        let with_both = vec![
            MenuFlyoutEntry::toggle("Pinned", || false, |_| {}).with_icon(SAMPLE_ICON),
            MenuFlyoutEntry::item("Plain", || {}),
        ];
        assert_eq!(
            compute_column_layout(&with_both),
            MenuColumnLayout {
                has_leading_slot: true,
                has_dual_columns: true,
            }
        );
    }

    #[test]
    fn keyboard_navigation_skips_separators_and_disabled_entries_and_wraps() {
        let entries = vec![
            MenuFlyoutEntry::item("Disabled top", || {}).with_disabled(true),
            MenuFlyoutEntry::item("First enabled", || {}),
            MenuFlyoutEntry::separator(),
            MenuFlyoutEntry::toggle("Second enabled", || false, |_| {}),
            MenuFlyoutEntry::radio("Disabled radio", || false, || {}).with_disabled(true),
            MenuFlyoutEntry::sub_menu("Sub", vec![]),
        ];

        assert_eq!(first_enabled_index(&entries), Some(1));
        assert_eq!(last_enabled_index(&entries), Some(5));

        assert_eq!(next_enabled_index(&entries, None), Some(1));
        assert_eq!(next_enabled_index(&entries, Some(1)), Some(3));
        assert_eq!(next_enabled_index(&entries, Some(3)), Some(5));
        assert_eq!(next_enabled_index(&entries, Some(5)), Some(1));

        assert_eq!(prev_enabled_index(&entries, None), Some(5));
        assert_eq!(prev_enabled_index(&entries, Some(5)), Some(3));
        assert_eq!(prev_enabled_index(&entries, Some(3)), Some(1));
        assert_eq!(prev_enabled_index(&entries, Some(1)), Some(5));

        let none_enabled = vec![
            MenuFlyoutEntry::separator(),
            MenuFlyoutEntry::item("Off", || {}).with_disabled(true),
        ];
        assert_eq!(first_enabled_index(&none_enabled), None);
        assert_eq!(last_enabled_index(&none_enabled), None);
        assert_eq!(next_enabled_index(&none_enabled, None), None);
        assert_eq!(prev_enabled_index(&none_enabled, None), None);
    }

    #[test]
    fn winui3_menu_flyout_metrics_and_glyphs_match_spec() {
        assert_eq!(OVERLAY_CORNER_RADIUS, 8.0);
        assert_eq!(CONTROL_CORNER_RADIUS, 4.0);
        assert_eq!(MENU_MIN_WIDTH, 96.0);
        assert_eq!(MENU_PRESENTER_PAD_Y, 2.0);
        assert_eq!(MENU_ITEM_MARGIN_X, 4.0);
        assert_eq!(MENU_ITEM_MARGIN_Y, 2.0);
        assert_eq!(MENU_ITEM_PAD_X, 11.0);
        assert_eq!(MENU_ITEM_MIN_HEIGHT, 28.0);
        assert_eq!(MENU_SEPARATOR_MARGIN_Y, 1.0);
        assert_eq!(MENU_SLOT_SIZE, 16.0);
        assert_eq!(MENU_CHECK_GLYPH_SIZE, 12.0);
        assert_eq!(MENU_CHECK_GLYPH_MARGIN_RIGHT, 16.0);
        assert_eq!(MENU_CHEVRON_SIZE, 12.0);
        assert_eq!(MENU_CHEVRON_MARGIN_BOTTOM, -1.0);
        assert_eq!(MENU_OPEN_CLOSED_RATIO, 0.5);
        assert_eq!(SUBMENU_OPEN_CLOSED_RATIO, 0.67);
        assert_eq!(MENU_REVEAL_SLIDE_Y, 8.0);
        assert_eq!(SUBMENU_REVEAL_SLIDE_Y, 5.0);
        assert_eq!(MENU_CLOSE_FADE_MS, 83.0);

        let (_, unclaimed) = with_open_animation_probe(|| 42);
        assert!(!unclaimed);
        let (_, claimed) = with_open_animation_probe(|| {
            MENU_OPEN_ANIM_CLAIMED.with(|flag| flag.set(true));
        });
        assert!(claimed);
        assert_eq!(SUBMENU_SHOW_DELAY, Duration::from_millis(400));
        assert_eq!(SUBMENU_CLOSE_DELAY, Duration::from_millis(400));
        assert_eq!(SUBMENU_OVERLAP_OFFSET, -4.0);
        assert_eq!(SUBMENU_ALIGN_OFFSET_Y, 5.0);
        assert_eq!(THEME_SHADOW_32.key_blur, 18.0);
        assert_eq!(menu_elevation_for_depth(0), THEME_SHADOW_32);
        assert_eq!(menu_elevation_for_depth(1).key_blur, 22.0);
        assert_eq!(
            check_glyph_color(false, false),
            FluentColors::text_secondary()
        );
        assert_eq!(check_glyph_color(false, true), FluentColors::text_primary());
        assert_eq!(check_glyph_color(true, true), FluentColors::text_disabled());
        assert_eq!(
            submenu_chevron_color(false, false),
            FluentColors::text_secondary()
        );
        assert_eq!(
            submenu_chevron_color(false, true),
            FluentColors::text_tertiary()
        );
        assert_eq!(SegoeGlyph::CheckMark.codepoint(), '\u{E73E}');
        assert_eq!(SegoeGlyph::RadioBullet.codepoint(), '\u{E915}');
        assert_eq!(SegoeGlyph::ChevronRightMed.codepoint(), '\u{E974}');
        assert!(!SegoeGlyph::CheckMark.path().is_empty());
        assert!(!SegoeGlyph::RadioBullet.path().is_empty());
        assert!(!SegoeGlyph::ChevronRightMed.path().is_empty());
    }

    #[test]
    fn trigger_activate_key_matches_enter_and_space_only() {
        let mut enter = KeyEvent::default();
        enter.key = SharedString::from("Enter");
        assert!(is_trigger_activate_key(&enter));
        assert!(is_activate_key_release(&enter));

        let mut space = KeyEvent::default();
        space.key = SharedString::from(" ");
        space.code = SharedString::from("Space");
        assert!(is_trigger_activate_key(&space));
        assert!(is_activate_key_release(&space));

        let mut repeat_enter = enter.clone();
        repeat_enter.repeat = true;
        assert!(!is_trigger_activate_key(&repeat_enter));

        let mut ctrl_enter = enter.clone();
        ctrl_enter.modifiers.ctrl = true;
        assert!(!is_trigger_activate_key(&ctrl_enter));

        let mut esc = KeyEvent::default();
        esc.key = SharedString::from("Escape");
        assert!(!is_trigger_activate_key(&esc));
        assert!(!is_activate_key_release(&esc));
    }
}
