//! Official Microsoft WinUI 3 `Flyout` (`FlyoutPresenter_themeresources.xaml`) and
//! `TeachingTip` (`TeachingTip.xaml` & `TeachingTip_themeresources.xaml`).
//!
//! Fidelity guarantees:
//! - `FlyoutPresenter`: `OverlayCornerRadius = 8px`, asymmetric `16,15,16,17` content padding,
//!   `96..456px` width, `40..758px` scrollable height, `AcrylicInAppFillColorDefaultBrush` fill +
//!   `1px` `SurfaceStrokeColorFlyoutBrush` flush `InnerBorderEdge` outline, `32dp` elevation
//!   shadow ([`crate::tokens::ELEVATION_32`]), `4px` anchor offset, `20px` `FAST_OUT_SLOW_IN`
//!   entrance slide + `83ms` linear exit fade before unmount, and focus enter/restore.
//! - `TeachingTip`: default `Top` placement, `is_light_dismiss = false` default, `304..320px`
//!   card width (`40..520px` height), `12px` content padding, `SurfaceStrokeColorDefaultBrush`
//!   border, `SolidBackgroundFillColorTertiaryBrush` fill (switching to
//!   `AcrylicInAppFillColorDefaultBrush` when `is_light_dismiss == true`), `32dp` elevation
//!   shadow, seam-free Direct2D `16×8` triangular tail/beak indicator (`0px` overlay offset),
//!   optional `20px` icon alongside a unified `Title` + `Subtitle` column (`0px` extra top
//!   margin), exact WinUI 3 `AlternateCloseButton` visibility matrix (hidden whenever
//!   `close_label.is_some() || is_light_dismiss`; flush top-right `40×40` with `4px` pad and
//!   `16px` [`SegoeGlyph::ChromeClose`] when shown), `ButtonVariant::Standard` default action
//!   button without auto-close, gated light-dismiss with `on_close` notification, and
//!   tail-anchored scale animation (`300ms` `CURVE_DECELERATE_MAX` open / `200ms`
//!   `(0.7, 0.0, 1.0, 0.5)` close, `0ms` when `reduce_motion()`).

use crate::{
    components::button::{ButtonVariant, fluent_button_stretch},
    icons::{IconSource, icon_sized},
    primitives::{
        segoe_glyphs::{SegoeGlyph, paint_segoe_glyph},
        surface::{acrylic_in_app_surface, focus_ring},
    },
    tokens::{
        CONTROL_CORNER_RADIUS, CURVE_DECELERATE_MAX, DURATION_FAST_MS, DURATION_FASTER_MS,
        DURATION_SLOW_MS, FAST_OUT_SLOW_IN, FluentColors, FluentElevation, OVERLAY_CORNER_RADIUS,
        SPACE_M, SPACE_S, STROKE_THIN, TYPE_BODY, TYPE_BODY_STRONG, bezier_easing,
        elevation::THEME_SHADOW_32,
    },
};
use nsh_core::{
    AccessibilityState, KeyEvent, MouseButton, MouseEvent, PointerType, PressEvent, TouchEvent,
    TouchPhase,
    animation::Easing,
    canvas::{Composite, LineJoin},
    color::{Hsla, rgba},
    element::{AdaptiveColor, FontWeight, canvas, color as resolve_color, overlay, spawn},
    geometry::{Bounds, Point, Points, px},
    prelude::*,
};
use std::{f32::consts, fmt, rc::Rc, time::Duration};

const FLYOUT_MIN_WIDTH: f32 = 96.0;
const FLYOUT_MAX_WIDTH: f32 = 456.0;
const FLYOUT_MIN_HEIGHT: f32 = 40.0;
const FLYOUT_MAX_HEIGHT: f32 = 758.0;
const FLYOUT_PAD_LEFT: f32 = 16.0;
const FLYOUT_PAD_TOP: f32 = 15.0;
const FLYOUT_PAD_RIGHT: f32 = 16.0;
const FLYOUT_PAD_BOTTOM: f32 = 17.0;
const FLYOUT_OFFSET: f32 = 8.0;
const FLYOUT_ENTER_SLIDE: f32 = 20.0;
const FLYOUT_EXIT_FADE_MS: f32 = DURATION_FASTER_MS;

const TEACHING_TIP_MIN_WIDTH: f32 = 304.0;
const TEACHING_TIP_MAX_WIDTH: f32 = 320.0;
const TEACHING_TIP_MIN_HEIGHT: f32 = 40.0;
const TEACHING_TIP_MAX_HEIGHT: f32 = 520.0;
const TEACHING_TIP_CONTENT_PAD: f32 = SPACE_M;
const TEACHING_TIP_CONTENT_PAD_TOP: f32 = 11.0;
const TEACHING_TIP_FOOTER_GAP_TOP: f32 = 10.0;
const TEACHING_TIP_ICON_SIZE: f32 = 20.0;
const TEACHING_TIP_CLOSE_BTN_OUTER: f32 = 40.0;
const TEACHING_TIP_CLOSE_BTN_PAD: f32 = 4.0;
const TEACHING_TIP_CLOSE_BTN_INNER: f32 = 32.0;
const TEACHING_TIP_CLOSE_GLYPH_SIZE: f32 = 16.0;
const TEACHING_TIP_TITLE_CLOSE_MARGIN: f32 = 28.0;
const TEACHING_TIP_OFFSET: f32 = 5.0;
const TEACHING_TIP_TAIL_BASE: f32 = 16.0;
const TEACHING_TIP_TAIL_HEIGHT: f32 = 8.0;
const TEACHING_TIP_TAIL_EDGE_MARGIN: f32 = 24.0;
/// Shadow canvas bleed padding around the unified card+tail silhouette (`THEME_SHADOW_32`:
/// `sigma = 9px`, `3*sigma = 27px`, `key_offset_y = 8px` -> `35px` downward reach) so the
/// unified Direct2D shadow is never clipped at the canvas boundary.
const TEACHING_TIP_SHADOW_PAD_X: f32 = 32.0;
const TEACHING_TIP_SHADOW_PAD_TOP: f32 = 28.0;
const TEACHING_TIP_SHADOW_PAD_BOTTOM: f32 = 40.0;

const TEACHING_TIP_OPEN_DURATION_MS: f32 = DURATION_SLOW_MS;
const TEACHING_TIP_CLOSE_DURATION_MS: f32 = 200.0;
const TEACHING_TIP_OPEN_CURVE: (f32, f32, f32, f32) = CURVE_DECELERATE_MAX;
const TEACHING_TIP_CLOSE_CURVE: (f32, f32, f32, f32) = (0.7, 0.0, 1.0, 0.5);
const TEACHING_TIP_CLOSED_SCALE: f32 = 0.0625;

/// Anchor placement side for [`flyout_trigger`] and [`teaching_tip`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlyoutPlacement {
    Bottom,
    Top,
    Left,
    Right,
}

impl FlyoutPlacement {
    /// Converts to NSH's overlay [`Placement`].
    #[inline]
    pub const fn to_nsh_placement(self) -> Placement {
        match self {
            Self::Bottom => Placement::Bottom,
            Self::Top => Placement::Top,
            Self::Left => Placement::Left,
            Self::Right => Placement::Right,
        }
    }

    /// Initial `(dx, dy)` slide offset in DIPs for the WinUI 3 `PopupThemeTransition` entrance.
    #[inline]
    const fn entrance_offset(self) -> (f32, f32) {
        match self {
            Self::Bottom => (0.0, -FLYOUT_ENTER_SLIDE),
            Self::Top => (0.0, FLYOUT_ENTER_SLIDE),
            Self::Left => (FLYOUT_ENTER_SLIDE, 0.0),
            Self::Right => (-FLYOUT_ENTER_SLIDE, 0.0),
        }
    }
}

impl From<FlyoutPlacement> for Placement {
    #[inline]
    fn from(value: FlyoutPlacement) -> Self {
        value.to_nsh_placement()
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

/// Renders an official WinUI 3 `FlyoutPresenter` surface (`OverlayCornerRadius = 8px`,
/// `16,15,16,17` asymmetric padding, `96..456px` width, `40..758px` scrollable height,
/// live Direct2D In-App Acrylic frosted-glass blur + `1px` `SurfaceStrokeColorFlyoutBrush`
/// flush `InnerBorderEdge` outline, and `32dp` elevation shadow).
pub fn flyout_surface(content: impl IntoElement) -> AnyElement {
    view()
        .p(px(STROKE_THIN))
        .rounded(px(OVERLAY_CORNER_RADIUS))
        .style_with(|s| s.shadow(elevation_shadows(THEME_SHADOW_32)))
        .child(
            acrylic_in_app_surface(OVERLAY_CORNER_RADIUS, FluentColors::surface_stroke_flyout())
                .role(AccessibilityRole::Dialog)
                .min_w(px(FLYOUT_MIN_WIDTH))
                .max_w(px(FLYOUT_MAX_WIDTH))
                .min_h(px(FLYOUT_MIN_HEIGHT))
                .max_h(px(FLYOUT_MAX_HEIGHT))
                .overflow_hidden()
                .flex_col()
                .child(
                    scroll()
                        .focusable(false)
                        .flex_shrink(1.0)
                        .min_h(px(0.0))
                        .max_h(px(FLYOUT_MAX_HEIGHT))
                        .child(
                            view()
                                .pl(px(FLYOUT_PAD_LEFT))
                                .pt(px(FLYOUT_PAD_TOP))
                                .pr(px(FLYOUT_PAD_RIGHT))
                                .pb(px(FLYOUT_PAD_BOTTOM))
                                .flex_col()
                                .child(content),
                        ),
                ),
        )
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

/// Wraps `trigger` so clicking it toggles an anchored [`flyout_surface`] overlay at `placement`,
/// dismissing on outside press or `Esc`, with WinUI 3 `PopupThemeTransition` entrance/exit motion
/// and focus enter/restore honoring `reduce_motion()`.
pub fn flyout_trigger(
    trigger: impl IntoElement,
    placement: FlyoutPlacement,
    content: impl Fn(Rc<dyn Fn()>) -> AnyElement + 'static,
) -> impl IntoElement {
    let fast_out_slow_in = bezier_easing(FAST_OUT_SLOW_IN);
    let open = signal(false);
    let mounted = signal(false);
    let exiting = signal(false);
    let fade_opacity = animated_value(0.0_f32);
    let slide_x = animated_value(0.0_f32);
    let slide_y = animated_value(0.0_f32);
    let generation = stored(0_u64);
    let trigger_hovered = signal(false);
    let press_started_on_trigger = stored(false);
    let suppress_next_open = stored(false);
    let closed_by_outside = stored(false);
    let trigger_ref = element_ref();
    let flyout_ref = element_ref();
    let content_fn = Rc::new(content);
    let (enter_dx, enter_dy) = placement.entrance_offset();

    effect(move || {
        if open.get() {
            let g = generation.get().wrapping_add(1);
            generation.replace(g);
            closed_by_outside.replace(false);
            let was_open = mounted.get_untracked() && !exiting.get_untracked();
            mounted.set(true);
            exiting.set(false);
            if !was_open {
                if reduce_motion() {
                    fade_opacity.set(1.0);
                    slide_x.set(0.0);
                    slide_y.set(0.0);
                } else {
                    fade_opacity.set(0.0);
                    slide_x.set(enter_dx);
                    slide_y.set(enter_dy);
                    let _ = fade_opacity.timing(1.0, DURATION_FAST_MS, fast_out_slow_in);
                    let _ = slide_x.timing(0.0, DURATION_FAST_MS, fast_out_slow_in);
                    let _ = slide_y.timing(0.0, DURATION_FAST_MS, fast_out_slow_in);
                }
                request_animation_frame(move |_| {
                    if open.get_untracked() {
                        flyout_ref.focus();
                    }
                });
            }
        } else if mounted.get_untracked() && !exiting.get_untracked() {
            if !closed_by_outside.replace(false) {
                trigger_ref.focus_back(flyout_ref);
            }
            let g = generation.get().wrapping_add(1);
            generation.replace(g);
            if reduce_motion() {
                mounted.set(false);
                exiting.set(false);
            } else {
                exiting.set(true);
                let fade_end = fade_opacity.timing(0.0, FLYOUT_EXIT_FADE_MS, Easing::Linear);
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

    let toggle = move || {
        open.set(!open.get_untracked());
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
                        toggle();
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
                    toggle();
                }
            }
        })
        .on_key_down(move |ev: &KeyEvent| {
            if is_trigger_activate_key(ev) {
                suppress_next_open.replace(false);
                toggle();
            }
        })
        .child(trigger);

    let flyout_overlay = when(
        move || mounted.get(),
        move || {
            let close_cb: Rc<dyn Fn()> = Rc::new(move || open.set(false));
            let body = content_fn(close_cb);

            overlay()
                .anchor_content(&trigger_ref)
                .placement(placement.to_nsh_placement())
                .align(Align::Center)
                .offset(px(FLYOUT_OFFSET))
                .margin(px(4.0))
                .closing(move || exiting.get())
                .bind_opacity(&fade_opacity)
                .bind_translate_x(&slide_x)
                .bind_translate_y(&slide_y)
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
                .child(
                    view()
                        .element_ref(&flyout_ref)
                        .focusable(true)
                        .child(flyout_surface(body)),
                )
        },
    );

    view().child(trigger_host).child(flyout_overlay)
}

/// Configuration specification for [`teaching_tip`] and [`teaching_tip_card`].
#[derive(Clone)]
pub struct TeachingTipSpec {
    pub title: SharedString,
    pub subtitle: SharedString,
    pub icon: Option<IconSource>,
    pub action_label: Option<SharedString>,
    pub on_action: Option<Rc<dyn Fn()>>,
    pub close_label: Option<SharedString>,
    pub placement: FlyoutPlacement,
    pub is_light_dismiss: bool,
    pub on_close: Option<Rc<dyn Fn()>>,
    pub action_accent: bool,
}

impl fmt::Debug for TeachingTipSpec {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TeachingTipSpec")
            .field("title", &self.title)
            .field("subtitle", &self.subtitle)
            .field("icon", &self.icon)
            .field("action_label", &self.action_label)
            .field("has_on_action", &self.on_action.is_some())
            .field("close_label", &self.close_label)
            .field("placement", &self.placement)
            .field("is_light_dismiss", &self.is_light_dismiss)
            .field("has_on_close", &self.on_close.is_some())
            .field("action_accent", &self.action_accent)
            .finish()
    }
}

impl TeachingTipSpec {
    /// Creates a new [`TeachingTipSpec`] anchored above its target (`FlyoutPlacement::Top`) with
    /// `is_light_dismiss = false` and `ButtonVariant::Standard` action styling by default,
    /// matching WinUI 3 `TeachingTip`.
    pub fn new(title: impl Into<SharedString>, subtitle: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            subtitle: subtitle.into(),
            icon: None,
            action_label: None,
            on_action: None,
            close_label: None,
            placement: FlyoutPlacement::Top,
            is_light_dismiss: false,
            on_close: None,
            action_accent: false,
        }
    }

    /// Sets an optional `20px` header icon.
    pub fn with_icon(mut self, icon: impl Into<IconSource>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// Sets the footer action button label and click handler.
    ///
    /// Per WinUI 3 `TeachingTip.cpp`, clicking the action button does not automatically close
    /// the tip; callers can set `open.set(false)` inside `on_action` when desired.
    pub fn with_action(
        mut self,
        label: impl Into<SharedString>,
        on_action: impl Fn() + 'static,
    ) -> Self {
        self.action_label = Some(label.into());
        self.on_action = Some(Rc::new(on_action));
        self
    }

    /// Sets the footer close button label (hiding the top-right `AlternateCloseButton` `×`).
    pub fn with_close_label(mut self, label: impl Into<SharedString>) -> Self {
        self.close_label = Some(label.into());
        self
    }

    /// Sets the preferred placement side relative to the anchor trigger.
    pub fn with_placement(mut self, placement: FlyoutPlacement) -> Self {
        self.placement = placement;
        self
    }

    /// Controls WinUI 3 `IsLightDismissEnabled` (default `false`). When `true`, clicking outside
    /// or pressing `Esc` dismisses the tip, switches the background to
    /// `AcrylicInAppFillColorDefaultBrush`, and hides the top-right `AlternateCloseButton` `×`.
    pub fn with_light_dismiss(mut self, enabled: bool) -> Self {
        self.is_light_dismiss = enabled;
        self
    }

    /// Registers a callback invoked whenever the tip is closed via the footer close button, the
    /// top-right `×` button, or light-dismiss.
    pub fn with_on_close(mut self, on_close: impl Fn() + 'static) -> Self {
        self.on_close = Some(Rc::new(on_close));
        self
    }

    /// Opts the footer action button into [`ButtonVariant::Accent`] instead of the default WinUI 3
    /// [`ButtonVariant::Standard`] (`DefaultButtonStyle`).
    pub fn with_action_accent(mut self, accent: bool) -> Self {
        self.action_accent = accent;
        self
    }
}

/// Official WinUI 3 `TeachingTip.cpp` (`UpdateButtonsState`) visibility matrix for the top-right
/// `AlternateCloseButton` (`×`): hidden whenever `close_label` is present OR `is_light_dismiss`
/// is enabled.
#[inline]
fn shows_alternate_close_button(spec: &TeachingTipSpec) -> bool {
    spec.close_label.is_none() && !spec.is_light_dismiss
}

#[inline]
fn teaching_tip_background(is_light_dismiss: bool) -> AdaptiveColor {
    if is_light_dismiss {
        FluentColors::acrylic_in_app_tint()
    } else {
        FluentColors::surface_tertiary()
    }
}

#[inline]
fn teaching_tip_action_variant(action_accent: bool) -> ButtonVariant {
    if action_accent {
        ButtonVariant::Accent
    } else {
        ButtonVariant::Standard
    }
}

/// Clamps the triangular beak tip offset along the active card edge (`card_w` for `Top`/`Bottom`,
/// `card_h` for `Left`/`Right`) so the `16px` tail base always sits cleanly on the flat segment
/// between the `8px` rounded corners (`[24.0, edge_len - 24.0]`).
#[inline]
fn clamp_teaching_tip_tail_pos(raw_pos: f32, edge_len: f32) -> f32 {
    if !raw_pos.is_finite() || edge_len <= 2.0 * TEACHING_TIP_TAIL_EDGE_MARGIN {
        return (edge_len * 0.5).max(0.0);
    }
    raw_pos.clamp(
        TEACHING_TIP_TAIL_EDGE_MARGIN,
        edge_len - TEACHING_TIP_TAIL_EDGE_MARGIN,
    )
}

/// Computes `(eff_half_base, eff_tail_height)` for a 45° isosceles beak inset perpendicularly
/// inward by `inset` DIPs relative to the already-inset card edge (`x + inset`, `y + inset`,
/// `x1 - inset`, `y1 - inset`).
///
/// Shifting both the card edge inward by `inset` and both 45° beak legs inward by `inset`
/// (axis shift `inset * √2`) pulls both the neck intersections along the shifted edge AND the
/// apex distance from the shifted edge inward by `inset * (√2 - 1)`, preserving exact 45°
/// parallel stroke legs so a `1px` `LineJoin::Miter` stroke at `inset = 0.5` meets the outer
/// fill apex `(±0.5 * √2)` flush with zero stub or white gap.
#[inline]
fn teaching_tip_beak_inset_extents(inset: f32) -> (f32, f32) {
    let bevel_inset = inset * (consts::SQRT_2 - 1.0);
    let eff_hb = (TEACHING_TIP_TAIL_BASE * 0.5 - bevel_inset).max(0.0);
    let eff_th = (TEACHING_TIP_TAIL_HEIGHT - bevel_inset).max(0.0);
    (eff_hb, eff_th)
}

/// Appends a single closed clockwise Direct2D silhouette combining the `8px`-rounded card
/// (`x0, y0, w, h`) and the integrated `16×8` `45°` triangular beak at `tail_pos` (measured
/// from `x0` for `Top`/`Bottom`, or `y0` for `Left`/`Right`).
///
/// Passing `inset = 0.0` traces the exact outer silhouette (for shadow & fill); passing
/// `inset = 0.5` offsets every straight edge, corner arc, and `45°` beak leg inward by exactly
/// `0.5px` perpendicular so a `1px` `LineJoin::Miter` stroke sits 100% flush right down to the
/// sharp 90° beak apex with zero neck seam or corner overhang.
#[allow(clippy::too_many_arguments)]
fn append_teaching_tip_path(
    p: Painter,
    x0: f32,
    y0: f32,
    w: f32,
    h: f32,
    placement: FlyoutPlacement,
    tail_pos: f32,
    inset: f32,
) -> Painter {
    let x = x0 + inset;
    let y = y0 + inset;
    let rw = (w - 2.0 * inset).max(0.0);
    let rh = (h - 2.0 * inset).max(0.0);
    let x1 = x + rw;
    let y1 = y + rh;
    let cr = (OVERLAY_CORNER_RADIUS - inset)
        .max(0.0)
        .min(rw * 0.5)
        .min(rh * 0.5);

    let (eff_hb, eff_th) = teaching_tip_beak_inset_extents(inset);

    let tx = (x0 + tail_pos).clamp(x + cr + eff_hb, (x1 - cr - eff_hb).max(x + cr));
    let ty = (y0 + tail_pos).clamp(y + cr + eff_hb, (y1 - cr - eff_hb).max(y + cr));

    let mut p = p.begin_path().move_to(px(x + cr), px(y));

    // Top edge (+ upward beak for Bottom placement).
    if placement == FlyoutPlacement::Bottom {
        p = p
            .line_to(px(tx - eff_hb), px(y))
            .line_to(px(tx), px(y - eff_th))
            .line_to(px(tx + eff_hb), px(y));
    }
    p = p.line_to(px(x1 - cr), px(y));

    // Top-right corner.
    if cr > 0.0 {
        p = p.arc(px(x1 - cr), px(y + cr), px(cr), -consts::FRAC_PI_2, 0.0_f32);
    }

    // Right edge (+ rightward beak for Left placement).
    if placement == FlyoutPlacement::Left {
        p = p
            .line_to(px(x1), px(ty - eff_hb))
            .line_to(px(x1 + eff_th), px(ty))
            .line_to(px(x1), px(ty + eff_hb));
    }
    p = p.line_to(px(x1), px(y1 - cr));

    // Bottom-right corner.
    if cr > 0.0 {
        p = p.arc(px(x1 - cr), px(y1 - cr), px(cr), 0.0_f32, consts::FRAC_PI_2);
    }

    // Bottom edge (+ downward beak for Top placement).
    if placement == FlyoutPlacement::Top {
        p = p
            .line_to(px(tx + eff_hb), px(y1))
            .line_to(px(tx), px(y1 + eff_th))
            .line_to(px(tx - eff_hb), px(y1));
    }
    p = p.line_to(px(x + cr), px(y1));

    // Bottom-left corner.
    if cr > 0.0 {
        p = p.arc(
            px(x + cr),
            px(y1 - cr),
            px(cr),
            consts::FRAC_PI_2,
            consts::PI,
        );
    }

    // Left edge (+ leftward beak for Right placement).
    if placement == FlyoutPlacement::Right {
        p = p
            .line_to(px(x), px(ty + eff_hb))
            .line_to(px(x - eff_th), px(ty))
            .line_to(px(x), px(ty - eff_hb));
    }
    p = p.line_to(px(x), px(y + cr));

    // Top-left corner.
    if cr > 0.0 {
        p = p.arc(px(x + cr), px(y + cr), px(cr), consts::PI, 1.5 * consts::PI);
    }

    p.close_path()
}

/// Paints the unified WinUI 3 `TeachingTip` outer silhouette (8px rounded card + integrated `16×8`
/// triangular beak) in ONE continuous Direct2D canvas pass:
/// 1. Unified `THEME_SHADOW_32` ambient + key drop shadows hugging BOTH the card AND the beak
///    with zero horizontal crease across the beak neck (interior cut out via `DestinationOut`
///    when translucent so light-dismiss Acrylic glass stays crisp).
/// 2. Unified interior fill (`SolidBackgroundFillColorTertiary` opaque or In-App Acrylic tint).
/// 3. Continuous `1px` `SurfaceStrokeColorDefault` border flowing uninterrupted around all four
///    rounded corners and both diagonal beak legs.
#[allow(clippy::too_many_arguments)]
fn paint_teaching_tip_chrome(
    x0: f32,
    y0: f32,
    card_w: f32,
    card_h: f32,
    placement: FlyoutPlacement,
    tail_pos: f32,
    fill_col: Hsla,
    border_col: Hsla,
    ambient_col: Hsla,
    key_col: Hsla,
) -> Painter {
    let opaque_mask: Hsla = rgba(0x000000FF).into();
    let transparent: Hsla = rgba(0x00000000).into();
    let tail_pos = tail_pos.round();
    let is_translucent = fill_col.a < 0.999;
    // Direct2D's `CLSID_D2D1Shadow` reads only alpha from the recorded shape, so opaque fills
    // can cast shadows directly with `fill_col` (avoiding any dark antialiased edge halo);
    // translucent fills cast with full alpha and cut out the interior via `DestinationOut`.
    let shadow_caster = if is_translucent {
        opaque_mask
    } else {
        fill_col
    };

    // 1. Unified ambient + key shadows around the entire closed card+beak silhouette.
    let mut p = Painter::new().save().shadow(
        ambient_col,
        px(THEME_SHADOW_32.ambient_blur),
        Point::new(px(0.0), px(0.0)),
    );
    p = append_teaching_tip_path(p, x0, y0, card_w, card_h, placement, tail_pos, 0.0)
        .fill_color(shadow_caster)
        .fill()
        .restore();

    p = p.save().shadow(
        key_col,
        px(THEME_SHADOW_32.key_blur),
        Point::new(px(0.0), px(THEME_SHADOW_32.key_offset_y)),
    );
    p = append_teaching_tip_path(p, x0, y0, card_w, card_h, placement, tail_pos, 0.0)
        .fill_color(shadow_caster)
        .fill()
        .restore();

    // 2. For translucent Acrylic glass, cut out the interior shadow strictly inside the
    // silhouette (matching `BoxShadow` `cut: true`) and paint the translucent tint once.
    if is_translucent {
        p = p
            .save()
            .shadow(transparent, px(0.0), Point::new(px(0.0), px(0.0)))
            .composite(Composite::DestinationOut);
        p = append_teaching_tip_path(p, x0, y0, card_w, card_h, placement, tail_pos, 0.0)
            .fill_color(opaque_mask)
            .fill()
            .restore();

        p = p
            .save()
            .shadow(transparent, px(0.0), Point::new(px(0.0), px(0.0)));
        p = append_teaching_tip_path(p, x0, y0, card_w, card_h, placement, tail_pos, 0.0)
            .fill_color(fill_col)
            .fill()
            .restore();
    }

    // 3. Continuous 1px outer border along the exact 0.5px-inset unified silhouette with crisp
    //    `LineJoin::Miter` so the 90° beak apex and 135° neck junctions meet flush without blunting.
    p = p
        .save()
        .shadow(transparent, px(0.0), Point::new(px(0.0), px(0.0)))
        .stroke_color(border_col)
        .line_width(px(STROKE_THIN))
        .line_join(LineJoin::Miter)
        .miter_limit(4.0);
    p = append_teaching_tip_path(
        p,
        x0,
        y0,
        card_w,
        card_h,
        placement,
        tail_pos,
        STROKE_THIN * 0.5,
    )
    .stroke()
    .restore();

    p
}

fn teaching_tip_close_button(on_close: Rc<dyn Fn()>) -> impl IntoElement {
    let (x1, y1, x2, y2) = FAST_OUT_SLOW_IN;
    let hovered = signal(false);
    let pressed = signal(false);

    let glyph = canvas(move || {
        let ink = resolve_color(if pressed.get() {
            FluentColors::text_secondary()
        } else {
            FluentColors::text_primary()
        });
        paint_segoe_glyph(SegoeGlyph::ChromeClose, TEACHING_TIP_CLOSE_GLYPH_SIZE, ink)
    })
    .size(px(TEACHING_TIP_CLOSE_GLYPH_SIZE))
    .pointer_events(PointerEvents::None);

    let inner_visual = view()
        .w(px(TEACHING_TIP_CLOSE_BTN_INNER))
        .h(px(TEACHING_TIP_CLOSE_BTN_INNER))
        .rounded(px(CONTROL_CORNER_RADIUS))
        .border(px(STROKE_THIN))
        .border_color(move || {
            if hovered.get() || pressed.get() {
                FluentColors::control_stroke_default()
            } else {
                AdaptiveColor::TRANSPARENT
            }
        })
        .bg(move || {
            if pressed.get() {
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
        .items_center()
        .justify_center()
        .pointer_events(PointerEvents::None)
        .child(glyph);

    view()
        .absolute()
        .top(px(0.0))
        .right(px(0.0))
        .z_index(2)
        .role(AccessibilityRole::Button)
        .label("Close")
        .focusable(true)
        .focus_visible(focus_ring)
        .w(px(TEACHING_TIP_CLOSE_BTN_OUTER))
        .h(px(TEACHING_TIP_CLOSE_BTN_OUTER))
        .p(px(TEACHING_TIP_CLOSE_BTN_PAD))
        .items_center()
        .justify_center()
        .on_mouse_enter(move |_: &MouseEvent| hovered.set(true))
        .on_mouse_leave(move |_: &MouseEvent| {
            hovered.set(false);
            pressed.set(false);
        })
        .on_press_down(move |_: &PressEvent| pressed.set(true))
        .on_press_up(move |_: &PressEvent| pressed.set(false))
        .on_press(move || {
            pressed.set(false);
            on_close();
        })
        .child(inner_visual)
}

/// Renders a standalone WinUI 3 `TeachingTip` card with its unified Direct2D `16×8` tail
/// (`304..320px` card width, `40..520px` height, `OverlayCornerRadius = 8px`, `12px` content
/// padding, continuous `1px` `SurfaceStrokeColorDefaultBrush` outline around card + tail,
/// `SolidBackgroundFillColorTertiaryBrush` or live In-App Acrylic fill, unified `32dp` elevation
/// shadow, optional `20px` icon beside the unified `Title` + `Subtitle` column, conditional flush
/// top-right `40×40` `ChromeClose` button, and optional 50/50 footer button row).
pub fn teaching_tip_card(spec: &TeachingTipSpec, on_close: Rc<dyn Fn()>) -> AnyElement {
    teaching_tip_card_inner(spec, on_close, None, None, None)
}

fn teaching_tip_card_inner(
    spec: &TeachingTipSpec,
    on_close: Rc<dyn Fn()>,
    card_host_ref: Option<ElementRef>,
    tail_offset: Option<Signal<Option<f32>>>,
    on_card_layout: Option<Rc<dyn Fn()>>,
) -> AnyElement {
    let title = spec.title.clone();
    let subtitle = spec.subtitle.clone();
    let icon = spec.icon;
    let action_label = spec.action_label.clone();
    let on_action = spec.on_action.clone();
    let close_label = spec.close_label.clone();
    let placement = spec.placement;
    let is_light_dismiss = spec.is_light_dismiss;
    let show_alt_close = shows_alternate_close_button(spec);
    let card_bg = teaching_tip_background(is_light_dismiss);
    let card_border = FluentColors::surface_stroke();
    let action_variant = teaching_tip_action_variant(spec.action_accent);
    let card_size = signal((0.0_f32, 0.0_f32));

    let mut titles_stack = view().flex_col().gap(px(1.0)).flex_1().min_w(px(0.0));
    if show_alt_close {
        titles_stack = titles_stack.mr(px(TEACHING_TIP_TITLE_CLOSE_MARGIN));
    }
    titles_stack = titles_stack.child(
        text(title.clone())
            .text_size(px(TYPE_BODY_STRONG))
            .line_height(px(18.0))
            .font_weight(FontWeight::MEDIUM)
            .text_color(FluentColors::text_primary()),
    );
    if !subtitle.is_empty() {
        titles_stack = titles_stack.child(
            text(subtitle)
                .text_size(px(TYPE_BODY))
                .line_height(px(18.0))
                .font_weight(FontWeight::NORMAL)
                .text_color(FluentColors::text_primary()),
        );
    }

    let mut content_row = view().w_full().flex_row().items_start();
    if let Some(src) = icon {
        content_row = content_row.child(
            view()
                .mr(px(SPACE_M))
                .flex_shrink(0.0)
                .items_center()
                .justify_center()
                .child(icon_sized(
                    src,
                    TEACHING_TIP_ICON_SIZE,
                    FluentColors::text_primary(),
                )),
        );
    }
    content_row = content_row.child(titles_stack);

    let extra_left = if placement == FlyoutPlacement::Right {
        TEACHING_TIP_TAIL_HEIGHT
    } else {
        0.0
    };
    let extra_right = if placement == FlyoutPlacement::Left {
        TEACHING_TIP_TAIL_HEIGHT
    } else {
        0.0
    };
    let extra_top = if placement == FlyoutPlacement::Bottom {
        TEACHING_TIP_TAIL_HEIGHT
    } else {
        0.0
    };
    let extra_bottom = if placement == FlyoutPlacement::Top {
        TEACHING_TIP_TAIL_HEIGHT
    } else {
        0.0
    };
    let origin_x = TEACHING_TIP_SHADOW_PAD_X + extra_left;
    let origin_y = TEACHING_TIP_SHADOW_PAD_TOP + extra_top;

    // Unified single-path Direct2D silhouette (rounded card + integrated 16×8 beak + ambient/key
    // drop shadow + continuous 1px border), padded generously so shadow is never clipped.
    let chrome_canvas = canvas(move || {
        let (w, h) = card_size.get();
        if w <= 2.0 || h <= 2.0 {
            return Painter::new();
        }
        let edge_len = match placement {
            FlyoutPlacement::Top | FlyoutPlacement::Bottom => w,
            FlyoutPlacement::Left | FlyoutPlacement::Right => h,
        };
        let raw_tail = tail_offset
            .and_then(|sig| sig.get())
            .unwrap_or(edge_len * 0.5);
        let tail_pos = clamp_teaching_tip_tail_pos(raw_tail, edge_len);
        paint_teaching_tip_chrome(
            origin_x,
            origin_y,
            w,
            h,
            placement,
            tail_pos,
            resolve_color(card_bg),
            resolve_color(card_border),
            resolve_color(FluentColors::shadow_ambient()),
            resolve_color(FluentColors::shadow_key()),
        )
    })
    .absolute()
    .left(px(-origin_x))
    .top(px(-origin_y))
    .w(move || {
        let (w, _) = card_size.get();
        px((w + extra_left + extra_right + 2.0 * TEACHING_TIP_SHADOW_PAD_X).max(0.0))
    })
    .h(move || {
        let (_, h) = card_size.get();
        px((h
            + extra_top
            + extra_bottom
            + TEACHING_TIP_SHADOW_PAD_TOP
            + TEACHING_TIP_SHADOW_PAD_BOTTOM)
            .max(0.0))
    })
    .pointer_events(PointerEvents::None);

    let mut card = view()
        .relative()
        .role(AccessibilityRole::Dialog)
        .label(title)
        .min_w(px(TEACHING_TIP_MIN_WIDTH))
        .max_w(px(TEACHING_TIP_MAX_WIDTH))
        .min_h(px(TEACHING_TIP_MIN_HEIGHT))
        .max_h(px(TEACHING_TIP_MAX_HEIGHT))
        .pl(px(TEACHING_TIP_CONTENT_PAD))
        .pr(px(TEACHING_TIP_CONTENT_PAD))
        .pt(px(TEACHING_TIP_CONTENT_PAD_TOP))
        .pb(px(TEACHING_TIP_CONTENT_PAD))
        .flex_col()
        .on_layout(move |b: &Bounds<Points>| {
            let w = b.size.width.0;
            let h = b.size.height.0;
            let (pw, ph) = card_size.get_untracked();
            if (pw - w).abs() > 0.1 || (ph - h).abs() > 0.1 {
                card_size.set((w, h));
            }
            if let Some(cb) = &on_card_layout {
                cb();
            }
        });

    if let Some(r) = card_host_ref {
        card = card.element_ref(&r);
    }

    // Light-dismiss TeachingTip uses real cross-HWND In-App Acrylic frosted-glass backdrop blur
    // clipped strictly inside the rounded card interior; non-light-dismiss remains opaque
    // `SolidBackgroundFillColorTertiary` per WinUI 3.
    if is_light_dismiss {
        let blur_layer = view()
            .absolute()
            .inset(px(STROKE_THIN))
            .rounded(px((OVERLAY_CORNER_RADIUS - STROKE_THIN).max(0.0)))
            .bg(AdaptiveColor::TRANSPARENT)
            .pointer_events(PointerEvents::None);
        #[cfg(windows)]
        let blur_layer = blur_layer.windows_backdrop(nsh_core::WindowsBackdrop::default());
        #[cfg(not(windows))]
        let blur_layer =
            blur_layer.backdrop_blur(px(crate::primitives::surface::ACRYLIC_IN_APP_BLUR_RADIUS));
        card = card.child(blur_layer);
    }

    card = card.child(chrome_canvas).child(content_row);

    if show_alt_close {
        card = card.child(teaching_tip_close_button(Rc::clone(&on_close)));
    }

    match (action_label, close_label) {
        (Some(act_label), Some(cls_label)) => {
            let on_close_btn = Rc::clone(&on_close);
            let act_btn = fluent_button_stretch(action_variant, act_label, false, move || {
                if let Some(cb) = &on_action {
                    cb();
                }
            });
            let cls_btn =
                fluent_button_stretch(ButtonVariant::Standard, cls_label, false, move || {
                    on_close_btn();
                });
            card = card.child(
                view()
                    .mt(px(TEACHING_TIP_FOOTER_GAP_TOP))
                    .w_full()
                    .flex_row()
                    .items_center()
                    .gap(px(SPACE_S))
                    .child(view().flex_1().child(act_btn))
                    .child(view().flex_1().child(cls_btn)),
            );
        }
        (Some(act_label), None) => {
            let act_btn = fluent_button_stretch(action_variant, act_label, false, move || {
                if let Some(cb) = &on_action {
                    cb();
                }
            });
            card = card.child(
                view()
                    .mt(px(TEACHING_TIP_FOOTER_GAP_TOP))
                    .w_full()
                    .child(act_btn),
            );
        }
        (None, Some(cls_label)) => {
            let on_close_btn = Rc::clone(&on_close);
            let cls_btn =
                fluent_button_stretch(ButtonVariant::Standard, cls_label, false, move || {
                    on_close_btn();
                });
            card = card.child(
                view()
                    .mt(px(TEACHING_TIP_FOOTER_GAP_TOP))
                    .w_full()
                    .child(cls_btn),
            );
        }
        (None, None) => {}
    }

    // Reserve exact layout space for the protruding 8px beak on the anchor-facing side so the
    // overlay positions the beak tip cleanly `TEACHING_TIP_OFFSET` away from the target control.
    match placement {
        FlyoutPlacement::Top => view()
            .pb(px(TEACHING_TIP_TAIL_HEIGHT))
            .child(card)
            .into_element(),
        FlyoutPlacement::Bottom => view()
            .pt(px(TEACHING_TIP_TAIL_HEIGHT))
            .child(card)
            .into_element(),
        FlyoutPlacement::Left => view()
            .pr(px(TEACHING_TIP_TAIL_HEIGHT))
            .child(card)
            .into_element(),
        FlyoutPlacement::Right => view()
            .pl(px(TEACHING_TIP_TAIL_HEIGHT))
            .child(card)
            .into_element(),
    }
}

/// Anchors a controlled WinUI 3 `TeachingTip` (`open: Signal<bool>`) to `anchor_trigger`, with
/// tail-anchored scale open/close motion (`300ms` `CURVE_DECELERATE_MAX` open / `200ms`
/// `(0.7, 0.0, 1.0, 0.5)` close, `0ms` when `reduce_motion()`) and gated light-dismiss when
/// `spec.is_light_dismiss == true`.
pub fn teaching_tip(
    open: Signal<bool>,
    anchor_trigger: impl IntoElement,
    spec: TeachingTipSpec,
) -> impl IntoElement {
    let open_ease = bezier_easing(TEACHING_TIP_OPEN_CURVE);
    let close_ease = bezier_easing(TEACHING_TIP_CLOSE_CURVE);
    let anchor_ref = element_ref();
    let spec_rc = Rc::new(spec);
    let placement = spec_rc.placement;
    let is_light_dismiss = spec_rc.is_light_dismiss;
    let initial_open = open.get_untracked();
    let mounted = signal(initial_open);
    let exiting = signal(false);
    let tip_scale = animated_value(if initial_open {
        1.0_f32
    } else {
        TEACHING_TIP_CLOSED_SCALE
    });
    let generation = stored(0_u64);
    let trigger_hovered = signal(false);
    let suppress_next_open = stored(false);
    let suppress_timer: Stored<Option<Spawned<()>>> = stored(None);

    let clear_suppress_timer = move || {
        if let Some(task) = suppress_timer.try_with(Option::take).flatten() {
            task.cancel();
        }
    };
    cleanup(move || {
        if let Some(task) = suppress_timer.try_with(Option::take).flatten() {
            task.cancel();
        }
    });

    let dismiss: Rc<dyn Fn()> = {
        let on_close_cb = spec_rc.on_close.clone();
        Rc::new(move || {
            if open.get_untracked() {
                open.set(false);
                if let Some(cb) = &on_close_cb {
                    cb();
                }
            }
        })
    };

    effect(move || {
        if open.get() {
            if suppress_next_open.replace(false) {
                clear_suppress_timer();
                open.set(false);
                return;
            }
            let g = generation.get().wrapping_add(1);
            generation.replace(g);
            let was_open = mounted.get_untracked() && !exiting.get_untracked();
            mounted.set(true);
            exiting.set(false);
            if !was_open {
                if reduce_motion() {
                    tip_scale.set(1.0);
                } else {
                    tip_scale.set(TEACHING_TIP_CLOSED_SCALE);
                    let _ = tip_scale.timing(1.0, TEACHING_TIP_OPEN_DURATION_MS, open_ease);
                }
            }
        } else if mounted.get_untracked() && !exiting.get_untracked() {
            let g = generation.get().wrapping_add(1);
            generation.replace(g);
            if reduce_motion() {
                mounted.set(false);
                exiting.set(false);
            } else {
                exiting.set(true);
                let scale_end = tip_scale.timing(
                    TEACHING_TIP_CLOSED_SCALE,
                    TEACHING_TIP_CLOSE_DURATION_MS,
                    close_ease,
                );
                spawn(async move {
                    let _ = scale_end.await;
                    if generation.get() == g {
                        mounted.set(false);
                        exiting.set(false);
                    }
                });
            }
        }
    });

    let anchor_host = view()
        .element_ref(&anchor_ref)
        .on_mouse_enter(move |_: &MouseEvent| trigger_hovered.set(true))
        .on_mouse_leave(move |_: &MouseEvent| {
            trigger_hovered.set(false);
            clear_suppress_timer();
            suppress_next_open.replace(false);
        })
        .child(anchor_trigger);

    let tip_overlay = when(
        move || mounted.get(),
        move || {
            let card_host_ref = element_ref();
            let tail_offset: Signal<Option<f32>> = signal(None);

            // Dynamically measure both the anchor trigger and the positioned card so the beak
            // tip always points dead-center at the anchor even when the 320px card shifts to
            // stay inside the viewport margin.
            let sync_tail_position: Rc<dyn Fn()> = Rc::new(move || {
                spawn(async move {
                    let anchor_m = anchor_ref.measure().await;
                    let card_m = card_host_ref.measure().await;
                    if let (Some(a), Some(c)) = (anchor_m, card_m) {
                        let (raw, edge_len) = match placement {
                            FlyoutPlacement::Top | FlyoutPlacement::Bottom => (
                                a.page.x.0 + a.frame.size.width.0 * 0.5 - c.page.x.0,
                                c.frame.size.width.0,
                            ),
                            FlyoutPlacement::Left | FlyoutPlacement::Right => (
                                a.page.y.0 + a.frame.size.height.0 * 0.5 - c.page.y.0,
                                c.frame.size.height.0,
                            ),
                        };
                        if edge_len > 2.0 {
                            let next = clamp_teaching_tip_tail_pos(raw, edge_len);
                            let unchanged = tail_offset
                                .get_untracked()
                                .is_some_and(|prev| (prev - next).abs() < 0.25);
                            if !unchanged {
                                tail_offset.set(Some(next));
                            }
                        }
                    }
                });
            });

            {
                let sync_mount = Rc::clone(&sync_tail_position);
                let raf = request_animation_frame(move |_| sync_mount());
                cleanup(move || raf.cancel());
            }

            let card = teaching_tip_card_inner(
                &spec_rc,
                Rc::clone(&dismiss),
                Some(card_host_ref),
                Some(tail_offset),
                Some(Rc::clone(&sync_tail_position)),
            );
            let animated_card = match placement {
                FlyoutPlacement::Top => view().origin_bottom(),
                FlyoutPlacement::Bottom => view().origin_top(),
                FlyoutPlacement::Left => view().origin_right(),
                FlyoutPlacement::Right => view().origin_left(),
            }
            .bind_scale(&tip_scale)
            .style_with(move |s| {
                if exiting.get() {
                    s.pointer_events(PointerEvents::None)
                } else {
                    s.pointer_events(PointerEvents::Auto)
                }
            })
            .child(card);

            let mut ov = overlay()
                .anchor_content(&anchor_ref)
                .placement(placement.to_nsh_placement())
                .align(Align::Center)
                .offset(px(TEACHING_TIP_OFFSET))
                .margin(px(8.0))
                .closing(move || exiting.get());

            if is_light_dismiss {
                let dismiss_outside = Rc::clone(&dismiss);
                let dismiss_cancel = Rc::clone(&dismiss);
                ov = ov
                    .on_press_outside(move |_: &Point<Points>| {
                        if trigger_hovered.get_untracked() {
                            suppress_next_open.replace(true);
                            clear_suppress_timer();
                            let task = set_timeout(Duration::from_millis(350), move || {
                                suppress_next_open.replace(false);
                            });
                            suppress_timer.replace(Some(task));
                        }
                        dismiss_outside();
                    })
                    .on_cancel(move || {
                        clear_suppress_timer();
                        suppress_next_open.replace(false);
                        dismiss_cancel();
                    });
            }

            ov.child(animated_card)
        },
    );

    view().child(anchor_host).child(tip_overlay)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    const SAMPLE_ICON: IconSource = IconSource::path("M2 2H18V18H2Z");

    #[test]
    fn flyout_placement_maps_to_nsh_placement_and_entrance_slide() {
        assert_eq!(
            FlyoutPlacement::Bottom.to_nsh_placement(),
            Placement::Bottom
        );
        assert_eq!(FlyoutPlacement::Top.to_nsh_placement(), Placement::Top);
        assert_eq!(FlyoutPlacement::Left.to_nsh_placement(), Placement::Left);
        assert_eq!(FlyoutPlacement::Right.to_nsh_placement(), Placement::Right);
        assert_eq!(Placement::from(FlyoutPlacement::Top), Placement::Top);

        assert_eq!(
            FlyoutPlacement::Bottom.entrance_offset(),
            (0.0, -FLYOUT_ENTER_SLIDE)
        );
        assert_eq!(
            FlyoutPlacement::Top.entrance_offset(),
            (0.0, FLYOUT_ENTER_SLIDE)
        );
        assert_eq!(
            FlyoutPlacement::Left.entrance_offset(),
            (FLYOUT_ENTER_SLIDE, 0.0)
        );
        assert_eq!(
            FlyoutPlacement::Right.entrance_offset(),
            (-FLYOUT_ENTER_SLIDE, 0.0)
        );
    }

    #[test]
    fn teaching_tip_spec_defaults_and_builders_match_winui3() {
        let default_spec = TeachingTipSpec::new("Tip", "Details");
        assert_eq!(default_spec.placement, FlyoutPlacement::Top);
        assert!(!default_spec.is_light_dismiss);
        assert!(default_spec.on_close.is_none());
        assert!(!default_spec.action_accent);
        assert!(shows_alternate_close_button(&default_spec));
        assert_eq!(
            teaching_tip_background(default_spec.is_light_dismiss),
            FluentColors::surface_tertiary()
        );
        assert_eq!(
            teaching_tip_action_variant(default_spec.action_accent),
            ButtonVariant::Standard
        );

        let closed = Rc::new(Cell::new(false));
        let closed_flag = Rc::clone(&closed);
        let spec = TeachingTipSpec::new("New shortcut", "Press Ctrl+K to open commands.")
            .with_icon(SAMPLE_ICON)
            .with_action("Try it", || {})
            .with_close_label("Got it")
            .with_placement(FlyoutPlacement::Bottom)
            .with_light_dismiss(true)
            .with_on_close(move || closed_flag.set(true))
            .with_action_accent(true);

        assert_eq!(spec.title.as_ref(), "New shortcut");
        assert_eq!(spec.subtitle.as_ref(), "Press Ctrl+K to open commands.");
        assert_eq!(spec.icon, Some(SAMPLE_ICON));
        assert_eq!(spec.action_label.as_deref(), Some("Try it"));
        assert!(spec.on_action.is_some());
        assert_eq!(spec.close_label.as_deref(), Some("Got it"));
        assert_eq!(spec.placement, FlyoutPlacement::Bottom);
        assert!(spec.is_light_dismiss);
        assert!(spec.on_close.is_some());
        assert!(spec.action_accent);
        assert!(!shows_alternate_close_button(&spec));
        assert_eq!(
            teaching_tip_background(spec.is_light_dismiss),
            FluentColors::acrylic_in_app_tint()
        );
        assert_eq!(
            teaching_tip_action_variant(spec.action_accent),
            ButtonVariant::Accent
        );

        if let Some(cb) = &spec.on_close {
            cb();
        }
        assert!(closed.get());
    }

    #[test]
    fn alternate_close_button_visibility_matrix_matches_winui3() {
        let bare = TeachingTipSpec::new("A", "B");
        assert!(shows_alternate_close_button(&bare));

        let with_action_only = TeachingTipSpec::new("A", "B").with_action("Go", || {});
        assert!(shows_alternate_close_button(&with_action_only));

        let with_close = TeachingTipSpec::new("A", "B").with_close_label("Got it");
        assert!(!shows_alternate_close_button(&with_close));

        let with_light_dismiss = TeachingTipSpec::new("A", "B").with_light_dismiss(true);
        assert!(!shows_alternate_close_button(&with_light_dismiss));

        let with_both = TeachingTipSpec::new("A", "B")
            .with_close_label("Got it")
            .with_light_dismiss(true);
        assert!(!shows_alternate_close_button(&with_both));
    }

    #[test]
    fn winui3_flyout_and_teaching_tip_metrics_and_tail_match_spec() {
        assert_eq!(OVERLAY_CORNER_RADIUS, 8.0);
        assert_eq!(CONTROL_CORNER_RADIUS, 4.0);
        assert_eq!(FLYOUT_MIN_WIDTH, 96.0);
        assert_eq!(FLYOUT_MAX_WIDTH, 456.0);
        assert_eq!(FLYOUT_MIN_HEIGHT, 40.0);
        assert_eq!(FLYOUT_MAX_HEIGHT, 758.0);
        assert_eq!(FLYOUT_PAD_LEFT, 16.0);
        assert_eq!(FLYOUT_PAD_TOP, 15.0);
        assert_eq!(FLYOUT_PAD_RIGHT, 16.0);
        assert_eq!(FLYOUT_PAD_BOTTOM, 17.0);
        assert_eq!(FLYOUT_OFFSET, 8.0);
        assert_eq!(FLYOUT_ENTER_SLIDE, 20.0);
        assert_eq!(FLYOUT_EXIT_FADE_MS, 83.0);

        assert_eq!(TEACHING_TIP_MIN_WIDTH, 304.0);
        assert_eq!(TEACHING_TIP_MAX_WIDTH, 320.0);
        assert_eq!(TEACHING_TIP_MIN_HEIGHT, 40.0);
        assert_eq!(TEACHING_TIP_MAX_HEIGHT, 520.0);
        assert_eq!(TEACHING_TIP_CONTENT_PAD, 12.0);
        assert_eq!(TEACHING_TIP_ICON_SIZE, 20.0);
        assert_eq!(TEACHING_TIP_CLOSE_BTN_OUTER, 40.0);
        assert_eq!(TEACHING_TIP_CLOSE_BTN_PAD, 4.0);
        assert_eq!(TEACHING_TIP_CLOSE_BTN_INNER, 32.0);
        assert_eq!(TEACHING_TIP_CLOSE_GLYPH_SIZE, 16.0);
        assert_eq!(TEACHING_TIP_TITLE_CLOSE_MARGIN, 28.0);
        assert_eq!(TEACHING_TIP_OFFSET, 5.0);
        assert_eq!(TEACHING_TIP_TAIL_BASE, 16.0);
        assert_eq!(TEACHING_TIP_TAIL_HEIGHT, 8.0);
        assert_eq!(TEACHING_TIP_OPEN_DURATION_MS, 300.0);
        assert_eq!(TEACHING_TIP_CLOSE_DURATION_MS, 200.0);
        assert_eq!(TEACHING_TIP_OPEN_CURVE, CURVE_DECELERATE_MAX);
        assert_eq!(TEACHING_TIP_CLOSE_CURVE, (0.7, 0.0, 1.0, 0.5));

        assert_eq!(THEME_SHADOW_32.key_blur, 18.0);
        assert_eq!(THEME_SHADOW_32.key_offset_y, 8.0);
        assert_eq!(SegoeGlyph::ChromeClose.codepoint(), '\u{E711}');
        assert!(!SegoeGlyph::ChromeClose.path().is_empty());

        assert_eq!(clamp_teaching_tip_tail_pos(120.0, 320.0), 120.0);
        assert_eq!(clamp_teaching_tip_tail_pos(5.0, 320.0), 24.0);
        assert_eq!(clamp_teaching_tip_tail_pos(315.0, 320.0), 296.0);
        assert_eq!(clamp_teaching_tip_tail_pos(f32::NAN, 320.0), 160.0);
        assert_eq!(clamp_teaching_tip_tail_pos(10.0, 30.0), 15.0);

        // Verify exact 45° perpendicular inset geometry for the 1px mitered beak stroke.
        assert_eq!(teaching_tip_beak_inset_extents(0.0), (8.0, 8.0));
        let (hb, th) = teaching_tip_beak_inset_extents(STROKE_THIN * 0.5);
        assert!(
            (hb - th).abs() < 1e-6,
            "inset beak legs must remain exactly 45°: hb={hb}, th={th}"
        );
        // With `y1 = y_bot - 0.5`, centerline apex is `y_bot - 0.5 + th`, and a 90° miter of
        // half-width `0.5` extends outward by `0.5 * √2`, landing flush at `y_bot + 8.0`.
        let outer_miter_apex = -0.5 + th + 0.5 * consts::SQRT_2;
        assert!(
            (outer_miter_apex - TEACHING_TIP_TAIL_HEIGHT).abs() < 1e-5,
            "outer miter tip must align flush with fill apex: got {outer_miter_apex}"
        );

        let opaque_bg = FluentColors::surface_tertiary();
        let acrylic_bg = FluentColors::acrylic_in_app_tint();
        let stroke = FluentColors::surface_stroke();
        let ambient = FluentColors::shadow_ambient();
        let key = FluentColors::shadow_key();
        for placement in [
            FlyoutPlacement::Top,
            FlyoutPlacement::Bottom,
            FlyoutPlacement::Left,
            FlyoutPlacement::Right,
        ] {
            let _ = paint_teaching_tip_chrome(
                32.0,
                28.0,
                320.0,
                128.0,
                placement,
                112.0,
                opaque_bg.light,
                stroke.light,
                ambient.light,
                key.light,
            );
            let _ = paint_teaching_tip_chrome(
                32.0,
                28.0,
                320.0,
                128.0,
                placement,
                112.0,
                acrylic_bg.dark,
                stroke.dark,
                ambient.dark,
                key.dark,
            );
        }
    }

    #[test]
    fn trigger_activate_key_matches_enter_and_space_only() {
        let mut enter = KeyEvent::default();
        enter.key = SharedString::from("Enter");
        assert!(is_trigger_activate_key(&enter));

        let mut space = KeyEvent::default();
        space.key = SharedString::from(" ");
        space.code = SharedString::from("Space");
        assert!(is_trigger_activate_key(&space));

        let mut repeat_enter = enter.clone();
        repeat_enter.repeat = true;
        assert!(!is_trigger_activate_key(&repeat_enter));

        let mut ctrl_enter = enter.clone();
        ctrl_enter.modifiers.ctrl = true;
        assert!(!is_trigger_activate_key(&ctrl_enter));

        let mut esc = KeyEvent::default();
        esc.key = SharedString::from("Escape");
        assert!(!is_trigger_activate_key(&esc));
    }
}
