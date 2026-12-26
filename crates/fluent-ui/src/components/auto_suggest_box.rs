//! Official Microsoft WinUI 3 `AutoSuggestBox` (`AutoSuggestBox_themeresources.xaml`):
//! - Exact `32px` `BackgroundSizing="InnerBorderEdge"` `TextBox` shell + `2px` curved accent
//!   focus bevel via [`crate::components::text_box::text_control_shell_with_square_bottom`],
//!   switching outer corners between `(4,4,4,4)` and `(4,4,0,0)` (`KeepInteriorCornersSquare`)
//!   while the suggestion popup is open flush below (`offset = 0px`).
//! - Right-side inline `30×24` `DeleteButton` (`SegoeGlyph::Delete` `12px`, shown only while
//!   focused and non-empty, `focusable(false)`) and `30×22` `QueryButton` (`SegoeGlyph::Search`
//!   `12px`, `2px` left gap, `4px` right inset from outer shell, `focusable(false)`).
//! - Anchored flush `overlay()` suggestion dropdown when focused, query non-empty (or typed),
//!   and `suggestions(&user_typed_text)` is non-empty: `(0,0,8,8)` bottom corners,
//!   `AcrylicBackgroundFillColorDefaultBrush`, `1px` `SurfaceStrokeColorFlyoutBrush`,
//!   `ELEVATION_32` paired ambient + key shadow, `374px` max-height scrollable list, `36px`
//!   visible pills inside `40px` stride (`mx(4).my(2)`), crisp opacity-only reveal (`83ms`, `0ms`
//!   under `reduce_motion()`).
//! - WinUI 3 keyboard & pointer semantics: hover never mutates keyboard `highlighted`; `Down`/`Up`
//!   only cycle while popup is open, pass through a `None` stop restoring `user_typed_text`, and
//!   preview highlighted suggestions live; `Escape` restores `user_typed_text`, closes popup, and
//!   keeps focus; `Enter` on a highlighted suggestion or clicking a suggestion fires BOTH
//!   `on_suggestion_chosen` and `on_query_submitted` and closes the popup.

use crate::{
    components::text_box::text_control_shell_with_square_bottom,
    primitives::{
        segoe_glyphs::{SegoeGlyph, paint_segoe_glyph},
        surface::{acrylic_in_app_element, pick_theme},
    },
    tokens::{
        CONTROL_CORNER_RADIUS, DURATION_FASTER_MS, ELEVATION_32, FAST_OUT_SLOW_IN, FluentColors,
        LIST_ITEM_HEIGHT, OVERLAY_CORNER_RADIUS, STROKE_THIN, TYPE_BODY,
    },
};
use nsh_core::{
    AccessibilityRole, AccessibilityState, BoxShadow, MouseEvent, PressEvent,
    element::{AdaptiveColor, FontWeight, canvas, color as resolve_color, dark, input, overlay},
    geometry::{Bounds, Point, Points, px},
    keymap::When,
    prelude::*,
};
use std::rc::Rc;

const DELETE_BUTTON_WIDTH: f32 = 30.0;
const DELETE_BUTTON_HEIGHT: f32 = 24.0;
const DELETE_GLYPH_SIZE: f32 = 12.0; // AutoSuggestBoxIconFontSize = 12

const QUERY_BUTTON_WIDTH: f32 = 30.0;
const QUERY_BUTTON_HEIGHT: f32 = 22.0;
const QUERY_GLYPH_SIZE: f32 = 12.0; // AutoSuggestBoxIconFontSize = 12
const QUERY_BUTTON_GAP_LEFT: f32 = 2.0; // Margin="2,0,0,0"
const QUERY_BUTTON_MARGIN_RIGHT: f32 = 3.0; // 3px + 1px shell border = 4px outer right inset

const SUGGESTIONS_MAX_HEIGHT: f32 = 374.0; // AutoSuggestListMaxHeight = 374
const SUGGESTIONS_ROW_STRIDE: f32 = LIST_ITEM_HEIGHT; // 40px
const SUGGESTIONS_ROW_MARGIN_X: f32 = 4.0;
const SUGGESTIONS_ROW_MARGIN_Y: f32 = 2.0;
const SUGGESTIONS_ROW_HEIGHT: f32 = SUGGESTIONS_ROW_STRIDE - 2.0 * SUGGESTIONS_ROW_MARGIN_Y; // 36px
const SUGGESTIONS_ROW_PAD_LEFT: f32 = 12.0; // 4px backplate + 12px = 16px outer
const SUGGESTIONS_ROW_PAD_RIGHT: f32 = 8.0; // 4px backplate + 8px = 12px outer
const SUGGESTIONS_POPUP_PAD_Y: f32 = 2.0; // AutoSuggestListMargin="0,2,0,2"

/// Advances keyboard highlight index forward (`Down`) across `len` suggestions,
/// passing through a `None` stop after the last item (`None -> 0 -> ... -> len-1 -> None`)
/// so the user can cycle back to their raw `user_typed_text`.
fn step_highlight_down(current: Option<usize>, len: usize) -> Option<usize> {
    if len == 0 {
        return None;
    }
    match current {
        None => Some(0),
        Some(idx) if idx + 1 < len => Some(idx + 1),
        Some(_) => None,
    }
}

/// Advances keyboard highlight index backward (`Up`) across `len` suggestions,
/// passing through a `None` stop before the first item (`None -> len-1 -> ... -> 0 -> None`)
/// so the user can cycle back to their raw `user_typed_text`.
fn step_highlight_up(current: Option<usize>, len: usize) -> Option<usize> {
    if len == 0 {
        return None;
    }
    match current {
        None => Some(len - 1),
        Some(idx) if idx > 0 && idx < len => Some(idx - 1),
        Some(_) => None,
    }
}

/// Builds the paired ambient + key [`BoxShadow`] layers matching [`ELEVATION_32`] (`shadow32`).
fn elevation_32_shadows(is_dark: bool) -> [BoxShadow; 2] {
    [
        BoxShadow {
            offset_x: px(0.0),
            offset_y: px(0.0),
            blur: px(ELEVATION_32.ambient_blur),
            spread: px(0.0),
            color: pick_theme(FluentColors::shadow_ambient(), is_dark).into(),
            inset: false,
        },
        BoxShadow {
            offset_x: px(0.0),
            offset_y: px(ELEVATION_32.key_offset_y),
            blur: px(ELEVATION_32.key_blur),
            spread: px(0.0),
            color: pick_theme(FluentColors::shadow_key(), is_dark).into(),
            inset: false,
        },
    ]
}

/// Inline `30×24` `DeleteButton` (`SegoeGlyph::Delete` `12px`, `focusable(false)`) shown only
/// when focused and non-empty so clearing never steals focus from the text input.
fn delete_button(on_clear: impl Fn() + 'static) -> impl IntoElement {
    let (x1, y1, x2, y2) = FAST_OUT_SLOW_IN;
    let pressed = signal(false);

    let cross = canvas(move || {
        let ink = resolve_color(if pressed.get() {
            FluentColors::text_tertiary()
        } else {
            FluentColors::text_secondary()
        });
        paint_segoe_glyph(SegoeGlyph::Delete, DELETE_GLYPH_SIZE, ink)
    })
    .size(px(DELETE_GLYPH_SIZE))
    .pointer_events(PointerEvents::None);

    view()
        .focusable(false)
        .role(AccessibilityRole::Button)
        .label("Clear")
        .w(px(DELETE_BUTTON_WIDTH))
        .h(px(DELETE_BUTTON_HEIGHT))
        .rounded(px(CONTROL_CORNER_RADIUS))
        .flex_shrink(0.0)
        .items_center()
        .justify_center()
        .bg(AdaptiveColor::TRANSPARENT)
        .transition_colors()
        .duration(move || {
            if reduce_motion() {
                0.0
            } else {
                DURATION_FASTER_MS
            }
        })
        .ease_bezier(x1, y1, x2, y2)
        .hover(|s| s.bg(FluentColors::subtle_secondary()))
        .active(|s| s.bg(FluentColors::subtle_tertiary()))
        .on_press_down(move |_: &PressEvent| pressed.set(true))
        .on_press_up(move |_: &PressEvent| pressed.set(false))
        .on_press(move || {
            pressed.set(false);
            on_clear();
        })
        .child(cross)
}

/// Inline `30×22` `QueryButton` (`SegoeGlyph::Search` `12px`, `2px` left gap, `4px` right inset
/// from outer shell, `focusable(false)`).
fn query_button(on_submit: impl Fn() + 'static) -> impl IntoElement {
    let (x1, y1, x2, y2) = FAST_OUT_SLOW_IN;
    let pressed = signal(false);

    let mag = canvas(move || {
        let ink = resolve_color(if pressed.get() {
            FluentColors::text_tertiary()
        } else {
            FluentColors::text_secondary()
        });
        paint_segoe_glyph(SegoeGlyph::Search, QUERY_GLYPH_SIZE, ink)
    })
    .size(px(QUERY_GLYPH_SIZE))
    .pointer_events(PointerEvents::None);

    view()
        .focusable(false)
        .role(AccessibilityRole::Button)
        .label("Search")
        .w(px(QUERY_BUTTON_WIDTH))
        .h(px(QUERY_BUTTON_HEIGHT))
        .ml(px(QUERY_BUTTON_GAP_LEFT))
        .mr(px(QUERY_BUTTON_MARGIN_RIGHT))
        .rounded(px(CONTROL_CORNER_RADIUS))
        .flex_shrink(0.0)
        .items_center()
        .justify_center()
        .bg(AdaptiveColor::TRANSPARENT)
        .transition_colors()
        .duration(move || {
            if reduce_motion() {
                0.0
            } else {
                DURATION_FASTER_MS
            }
        })
        .ease_bezier(x1, y1, x2, y2)
        .hover(|s| s.bg(FluentColors::subtle_secondary()))
        .active(|s| s.bg(FluentColors::subtle_tertiary()))
        .on_press_down(move |_: &PressEvent| pressed.set(true))
        .on_press_up(move |_: &PressEvent| pressed.set(false))
        .on_press(move || {
            pressed.set(false);
            on_submit();
        })
        .child(mag)
}

/// Resolves an explicit finite width (`> 0.0`) or `None` (stretch `w_full()`).
#[inline]
fn resolve_width(width: f32) -> Option<f32> {
    (width.is_finite() && width > 0.0).then_some(width)
}

type SuggestionsProvider = Rc<dyn Fn(&str) -> Vec<SharedString>>;

/// Official Microsoft WinUI 3 `AutoSuggestBox` with `32px` flush-merging `TextBox` shell,
/// inline `DeleteButton` + `QueryButton`, and anchored scrollable suggestion flyout.
#[allow(clippy::too_many_arguments)]
pub fn auto_suggest_box(
    value: impl Fn() -> SharedString + 'static,
    placeholder: impl IntoReactive<SharedString>,
    suggestions: impl Fn(&str) -> Vec<SharedString> + 'static,
    width: f32,
    on_text_changed: impl Fn(SharedString) + 'static,
    on_suggestion_chosen: impl Fn(SharedString) + 'static,
    on_query_submitted: impl Fn(SharedString) + 'static,
) -> impl IntoElement {
    let value_fn: Rc<dyn Fn() -> SharedString> = Rc::new(value);
    let suggestions_fn: SuggestionsProvider = Rc::new(suggestions);
    let on_text_changed: Rc<dyn Fn(SharedString)> = Rc::new(on_text_changed);
    let on_suggestion_chosen: Rc<dyn Fn(SharedString)> = Rc::new(on_suggestion_chosen);
    let on_query_submitted: Rc<dyn Fn(SharedString)> = Rc::new(on_query_submitted);
    let placeholder_rx = placeholder.into_reactive();

    let focused = signal(false);
    let popup_allowed = signal(false);
    let highlighted: Signal<Option<usize>> = signal(None);
    let user_typed_text: Signal<SharedString> = signal(untracked(|| value_fn()));
    let preview_echo = stored(Option::<SharedString>::None);
    let explicit_width = resolve_width(width);
    let shell_width = signal(explicit_width.unwrap_or(240.0));

    let input_ref = element_ref();
    let shell_ref = element_ref();

    // Filter suggestions against `user_typed_text` while keyboard-previewing a suggestion so
    // `Down`/`Up` live text preview never re-filters or collapses the suggestion list.
    let current_suggestions = {
        let value_fn = Rc::clone(&value_fn);
        let suggestions_fn = Rc::clone(&suggestions_fn);
        computed(move || {
            let query = if highlighted.get().is_some() {
                user_typed_text.get()
            } else {
                value_fn()
            };
            suggestions_fn(query.as_ref())
        })
    };

    let popup_open = computed(move || {
        focused.get() && popup_allowed.get() && !current_suggestions.get().is_empty()
    });

    // Keep keyboard highlight within bounds whenever the filtered suggestion list shrinks.
    effect(move || {
        let len = current_suggestions.get().len();
        if let Some(idx) = highlighted.get_untracked()
            && idx >= len
        {
            highlighted.set(None);
        }
    });

    let apply_preview: Rc<dyn Fn(SharedString)> = {
        let on_text_changed = Rc::clone(&on_text_changed);
        Rc::new(move |next_text: SharedString| {
            preview_echo.replace(Some(next_text.clone()));
            on_text_changed(next_text);
        })
    };

    let restore_and_close: Rc<dyn Fn()> = {
        let apply_preview = Rc::clone(&apply_preview);
        Rc::new(move || {
            if highlighted.get_untracked().is_some() {
                let raw = user_typed_text.get_untracked();
                highlighted.set(None);
                apply_preview(raw);
            }
            popup_allowed.set(false);
        })
    };

    // Keyboard Up / Down / Escape while the AutoSuggestBox input holds focus.
    {
        let value_for_nav = Rc::clone(&value_fn);
        let apply_preview_down = Rc::clone(&apply_preview);
        let apply_preview_up = Rc::clone(&apply_preview);
        let restore_esc = Rc::clone(&restore_and_close);
        effect(move || {
            if !focused.get() {
                return;
            }
            let nav_opts = KeyOptions {
                when: When::Always,
                repeat: true,
                for_focus: true,
                ..Default::default()
            };
            let esc_opts = KeyOptions {
                when: When::Always,
                repeat: false,
                for_focus: true,
                ..Default::default()
            };

            {
                let value_fn = Rc::clone(&value_for_nav);
                let apply_preview = Rc::clone(&apply_preview_down);
                on_key_with("down", nav_opts, move |_| {
                    if !popup_open.get_untracked() {
                        return;
                    }
                    let items = current_suggestions.get_untracked();
                    let cur = highlighted.get_untracked();
                    if cur.is_none() {
                        user_typed_text.set(untracked(|| value_fn()));
                    }
                    let next = step_highlight_down(cur, items.len());
                    highlighted.set(next);
                    match next.and_then(|idx| items.get(idx).cloned()) {
                        Some(choice) => apply_preview(choice),
                        None => apply_preview(user_typed_text.get_untracked()),
                    }
                });
            }

            {
                let value_fn = Rc::clone(&value_for_nav);
                let apply_preview = Rc::clone(&apply_preview_up);
                on_key_with("up", nav_opts, move |_| {
                    if !popup_open.get_untracked() {
                        return;
                    }
                    let items = current_suggestions.get_untracked();
                    let cur = highlighted.get_untracked();
                    if cur.is_none() {
                        user_typed_text.set(untracked(|| value_fn()));
                    }
                    let next = step_highlight_up(cur, items.len());
                    highlighted.set(next);
                    match next.and_then(|idx| items.get(idx).cloned()) {
                        Some(choice) => apply_preview(choice),
                        None => apply_preview(user_typed_text.get_untracked()),
                    }
                });
            }

            {
                let restore_esc = Rc::clone(&restore_esc);
                on_key_with("escape", esc_opts, move |_| {
                    restore_esc();
                });
            }
        });
    }

    let value_for_input = Rc::clone(&value_fn);
    let value_for_focus = Rc::clone(&value_fn);
    let value_for_press = Rc::clone(&value_fn);
    let value_for_delete_vis = Rc::clone(&value_fn);
    let value_for_query_btn = Rc::clone(&value_fn);
    let on_change_input = Rc::clone(&on_text_changed);
    let on_clear_text = Rc::clone(&on_text_changed);
    let on_choose_submit = Rc::clone(&on_suggestion_chosen);
    let on_submit_chosen = Rc::clone(&on_query_submitted);
    let on_submit_enter = Rc::clone(&on_query_submitted);
    let on_submit_btn = Rc::clone(&on_query_submitted);
    let restore_key_press = Rc::clone(&restore_and_close);

    let text_field = input()
        .element_ref(&input_ref)
        .flex_1()
        .h_full()
        .min_w(px(0.0))
        .pl(px(10.0))
        .pr(px(2.0))
        .py(px(0.0))
        .text_size(px(TYPE_BODY))
        .text_color(FluentColors::text_primary())
        .placeholder(move || placeholder_rx.get().to_string())
        .placeholder_color(move || resolve_color(FluentColors::text_secondary()))
        .selection_color(move || resolve_color(FluentColors::accent_default()))
        .bg(AdaptiveColor::TRANSPARENT)
        .border(px(0.0))
        .value(move || value_for_input().to_string())
        .submit_behavior(SubmitBehavior::Submit)
        .accessibility_state(move || AccessibilityState {
            expanded: Some(popup_open.get()),
            has_popup: true,
            ..Default::default()
        })
        .on_focus(move || {
            let cur = untracked(|| value_for_focus());
            preview_echo.replace(None);
            user_typed_text.set(cur.clone());
            focused.set(true);
            highlighted.set(None);
            // WinUI 3 `OnGotFocus`: only auto-open suggestion list when query is non-empty.
            popup_allowed.set(!cur.is_empty());
        })
        .on_blur(move || {
            preview_echo.replace(None);
            focused.set(false);
            popup_allowed.set(false);
            highlighted.set(None);
        })
        .on_press(move || {
            if focused.get_untracked() && !untracked(|| value_for_press()).is_empty() {
                popup_allowed.set(true);
            }
        })
        .on_change(move |typed: &str| {
            if preview_echo.get().as_deref() == Some(typed) {
                preview_echo.replace(None);
                return;
            }
            preview_echo.replace(None);
            let next = SharedString::from(typed.to_owned());
            user_typed_text.set(next.clone());
            highlighted.set(None);
            popup_allowed.set(!typed.is_empty());
            on_change_input(next);
        })
        .on_submit(move |typed: &str| {
            preview_echo.replace(None);
            if popup_open.get_untracked()
                && let Some(idx) = highlighted.get_untracked()
                && let Some(chosen) = current_suggestions.get_untracked().get(idx).cloned()
            {
                user_typed_text.set(chosen.clone());
                popup_allowed.set(false);
                highlighted.set(None);
                on_choose_submit(chosen.clone());
                on_submit_chosen(chosen);
                return;
            }
            let query = SharedString::from(typed.to_owned());
            user_typed_text.set(query.clone());
            popup_allowed.set(false);
            highlighted.set(None);
            on_submit_enter(query);
        })
        .on_key_press(move |key: &str| {
            if key == "Escape" {
                restore_key_press();
            }
        });

    let body = view()
        .focusable(false)
        .size_full()
        .flex_row()
        .items_center()
        .on_press_down(move |_: &PressEvent| {
            if !focused.get_untracked() {
                input_ref.focus();
            }
        })
        .child(text_field)
        .child(when(
            move || focused.get() && !value_for_delete_vis().is_empty(),
            move || {
                let on_clear = Rc::clone(&on_clear_text);
                delete_button(move || {
                    input_ref.commit_composition();
                    preview_echo.replace(None);
                    user_typed_text.set(SharedString::from(""));
                    popup_allowed.set(false);
                    highlighted.set(None);
                    on_clear(SharedString::from(""));
                    if !focused.get_untracked() {
                        input_ref.focus();
                    }
                })
            },
        ))
        .child(query_button(move || {
            let query = untracked(|| value_for_query_btn());
            preview_echo.replace(None);
            user_typed_text.set(query.clone());
            popup_allowed.set(false);
            highlighted.set(None);
            on_submit_btn(query);
        }));

    let eff_width = explicit_width.unwrap_or(0.0);
    let shell =
        text_control_shell_with_square_bottom(focused, eff_width, move || popup_open.get(), body)
            .element_ref(&shell_ref)
            .on_layout(move |b: &Bounds<Points>| {
                let w = b.size.width.0;
                if w > 1.0 && (shell_width.get_untracked() - w).abs() > 0.5 {
                    shell_width.set(w);
                }
            });

    let (x1, y1, x2, y2) = FAST_OUT_SLOW_IN;
    let on_choose_popup = Rc::clone(&on_suggestion_chosen);
    let on_submit_popup = Rc::clone(&on_query_submitted);

    view().child(shell).child(when(
        move || popup_open.get(),
        move || {
            let entered = signal(reduce_motion());
            if !entered.get_untracked() {
                request_animation_frame(move |_| entered.set(true));
            }
            let on_choose = Rc::clone(&on_choose_popup);
            let on_submit = Rc::clone(&on_submit_popup);

            acrylic_in_app_element(
                overlay()
                    .anchor(&shell_ref)
                    .placement(Placement::Bottom)
                    .align(Align::Start)
                    .offset(px(0.0))
                    .margin(px(8.0))
                    .focusable(false)
                    .w(move || px(shell_width.get()))
                    .py(px(SUGGESTIONS_POPUP_PAD_Y))
                    .rounded_tl(px(0.0))
                    .rounded_tr(px(0.0))
                    .rounded_bl(px(OVERLAY_CORNER_RADIUS))
                    .rounded_br(px(OVERLAY_CORNER_RADIUS)),
            )
            .border(px(STROKE_THIN))
            .border_color(FluentColors::surface_stroke_flyout())
            .style_with(|s| s.shadow(elevation_32_shadows(dark())))
            .transition_opacity()
            .duration(move || {
                if reduce_motion() {
                    0.0
                } else {
                    DURATION_FASTER_MS
                }
            })
            .ease_bezier(x1, y1, x2, y2)
            .style_with(move |s| s.opacity(if entered.get() { 1.0 } else { 0.0 }))
            .on_press_outside(move |_: &Point<Points>| {
                popup_allowed.set(false);
                highlighted.set(None);
            })
            .on_cancel(move || {
                popup_allowed.set(false);
                highlighted.set(None);
            })
            .child(
                scroll()
                    .focusable(false)
                    .w_full()
                    .max_h(px(SUGGESTIONS_MAX_HEIGHT))
                    .child(dynamic(move || {
                        let items = current_suggestions.get();
                        let mut list = view()
                            .focusable(false)
                            .w_full()
                            .flex_col()
                            .gap(px(0.0))
                            .role(AccessibilityRole::Listbox);

                        for (idx, item) in items.into_iter().enumerate() {
                            let hovered = signal(false);
                            let pressed = signal(false);
                            let on_pick = Rc::clone(&on_choose);
                            let on_pick_submit = Rc::clone(&on_submit);
                            let label_text = item.clone();
                            let a11y_label = item.clone();

                            let pill = view()
                                .focusable(false)
                                .w_full()
                                .h(px(SUGGESTIONS_ROW_HEIGHT))
                                .pl(px(SUGGESTIONS_ROW_PAD_LEFT))
                                .pr(px(SUGGESTIONS_ROW_PAD_RIGHT))
                                .rounded(px(CONTROL_CORNER_RADIUS))
                                .flex_row()
                                .items_center()
                                .bg(move || {
                                    if pressed.get() {
                                        FluentColors::subtle_tertiary()
                                    } else if hovered.get() || highlighted.get() == Some(idx) {
                                        FluentColors::subtle_secondary()
                                    } else {
                                        AdaptiveColor::TRANSPARENT
                                    }
                                })
                                .transition_colors()
                                .duration(move || {
                                    if reduce_motion() {
                                        0.0
                                    } else {
                                        DURATION_FASTER_MS
                                    }
                                })
                                .ease_bezier(x1, y1, x2, y2)
                                .child(
                                    text(label_text)
                                        .text_size(px(TYPE_BODY))
                                        .font_weight(FontWeight::NORMAL)
                                        .text_color(FluentColors::text_primary()),
                                );

                            list = list.child(
                                view()
                                    .focusable(false)
                                    .w_full()
                                    .h(px(SUGGESTIONS_ROW_STRIDE))
                                    .px(px(SUGGESTIONS_ROW_MARGIN_X))
                                    .py(px(SUGGESTIONS_ROW_MARGIN_Y))
                                    .flex_col()
                                    .role(AccessibilityRole::Option)
                                    .label(a11y_label)
                                    .accessibility_state(move || AccessibilityState {
                                        selected: highlighted.get() == Some(idx),
                                        ..Default::default()
                                    })
                                    .on_mouse_enter(move |_: &MouseEvent| {
                                        hovered.set(true);
                                    })
                                    .on_mouse_leave(move |_: &MouseEvent| {
                                        hovered.set(false);
                                        pressed.set(false);
                                    })
                                    .on_press_down(move |_: &PressEvent| pressed.set(true))
                                    .on_press_up(move |_: &PressEvent| pressed.set(false))
                                    .on_press(move || {
                                        pressed.set(false);
                                        preview_echo.replace(None);
                                        user_typed_text.set(item.clone());
                                        popup_allowed.set(false);
                                        highlighted.set(None);
                                        on_pick(item.clone());
                                        on_pick_submit(item.clone());
                                    })
                                    .child(pill),
                            );
                        }

                        list.into_element()
                    })),
            )
        },
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tokens::CONTROL_HEIGHT;

    #[test]
    fn auto_suggest_box_metrics_and_glyphs_match_winui3_xaml() {
        assert_eq!(CONTROL_HEIGHT, 32.0);
        assert_eq!(DELETE_BUTTON_WIDTH, 30.0);
        assert_eq!(DELETE_BUTTON_HEIGHT, 24.0);
        assert_eq!(DELETE_GLYPH_SIZE, 12.0);
        assert_eq!(QUERY_BUTTON_WIDTH, 30.0);
        assert_eq!(QUERY_BUTTON_HEIGHT, 22.0);
        assert_eq!(QUERY_GLYPH_SIZE, 12.0);
        assert_eq!(QUERY_BUTTON_GAP_LEFT, 2.0);
        assert_eq!(QUERY_BUTTON_MARGIN_RIGHT + STROKE_THIN, 4.0);
        assert_eq!(OVERLAY_CORNER_RADIUS, 8.0);
        assert_eq!(SUGGESTIONS_MAX_HEIGHT, 374.0);
        assert_eq!(SUGGESTIONS_ROW_STRIDE, 40.0);
        assert_eq!(SUGGESTIONS_ROW_HEIGHT, 36.0);
        assert_eq!(SUGGESTIONS_POPUP_PAD_Y, 2.0);
        assert_eq!(ELEVATION_32.ambient_blur, 8.0);
        assert_eq!(ELEVATION_32.key_offset_y, 16.0);
        assert_eq!(ELEVATION_32.key_blur, 32.0);

        assert_eq!(SegoeGlyph::Delete.codepoint(), '\u{E894}');
        assert!(!SegoeGlyph::Delete.path().is_empty());
        assert_eq!(SegoeGlyph::Search.codepoint(), '\u{E721}');
        assert!(!SegoeGlyph::Search.path().is_empty());
    }

    #[test]
    fn elevation_32_shadow_layers_match_fluent_token() {
        let [ambient_light, key_light] = elevation_32_shadows(false);
        let [ambient_dark, key_dark] = elevation_32_shadows(true);

        assert_eq!(ambient_light.offset_x, px(0.0));
        assert_eq!(ambient_light.offset_y, px(0.0));
        assert_eq!(ambient_light.blur, px(ELEVATION_32.ambient_blur));
        assert!(!ambient_light.inset);

        assert_eq!(key_light.offset_x, px(0.0));
        assert_eq!(key_light.offset_y, px(ELEVATION_32.key_offset_y));
        assert_eq!(key_light.blur, px(ELEVATION_32.key_blur));
        assert!(!key_light.inset);

        assert_eq!(ambient_dark.blur, ambient_light.blur);
        assert_eq!(key_dark.blur, key_light.blur);
        assert_ne!(ambient_light.color, ambient_dark.color);
        assert_ne!(key_light.color, key_dark.color);
    }

    #[test]
    fn suggestion_highlight_navigation_passes_through_none_stop() {
        assert_eq!(step_highlight_down(None, 0), None);
        assert_eq!(step_highlight_up(None, 0), None);

        assert_eq!(step_highlight_down(None, 3), Some(0));
        assert_eq!(step_highlight_down(Some(0), 3), Some(1));
        assert_eq!(step_highlight_down(Some(1), 3), Some(2));
        assert_eq!(step_highlight_down(Some(2), 3), None);

        assert_eq!(step_highlight_up(None, 3), Some(2));
        assert_eq!(step_highlight_up(Some(2), 3), Some(1));
        assert_eq!(step_highlight_up(Some(1), 3), Some(0));
        assert_eq!(step_highlight_up(Some(0), 3), None);
    }

    #[test]
    fn width_resolution_rejects_non_finite_and_non_positive_values() {
        assert_eq!(resolve_width(320.0), Some(320.0));
        assert_eq!(resolve_width(0.0), None);
        assert_eq!(resolve_width(-40.0), None);
        assert_eq!(resolve_width(f32::NAN), None);
        assert_eq!(resolve_width(f32::INFINITY), None);
        assert_eq!(resolve_width(f32::NEG_INFINITY), None);
    }
}
