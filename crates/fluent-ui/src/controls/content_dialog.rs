//! Official Microsoft WinUI 3 `ContentDialog` (`ContentDialog_themeresources.xaml`):
//! - `OverlayCornerRadius = 8px`, `SurfaceStrokeColorDefault` 1px outer border
//! - `ContentDialogPadding = 24px`, `Title = 20px SemiBold` with `12px` bottom margin
//! - Top `LayerFillColorAlt` scrollable content panel separated by a 1px `CardStrokeColorDefault`
//!   divider from the bottom `SolidBackgroundFillColorBase` `CommandSpace` (50/50 stretched buttons)
//! - Verbatim `ContentDialog_themeresources.xaml` (`DialogShowingStates`):
//!   - **Open**: `LayoutRoot` opacity `0 → 1` (`83ms` Linear) + centered card scale `1.05 → 1.0`
//!     (`250ms` `ControlFastOutSlowIn`)
//!   - **Close**: `LayoutRoot` opacity `1 → 0` (`83ms` Linear) + centered card scale `1.0 → 1.05`
//!     (`167ms` `ControlFastOutSlowIn`), unmounting only after exit completes.

use crate::{
    motion::{DURATION_FAST_MS, DURATION_FASTER_MS, DURATION_NORMAL_MS},
    theme::{
        FluentColors,
        geometry::{OVERLAY_CORNER_RADIUS, TYPE_SUBTITLE},
    },
};
use nsh_core::{
    animation::Easing,
    element::{FontWeight, spawn},
    geometry::px,
    prelude::*,
};

const FAST_OUT_SLOW_IN_EASING: Easing = Easing::Bezier(0.0, 0.0, 0.0, 1.0);

/// Hosts an optional WinUI 3 `ContentDialog` with authentic open **and** close animations
/// (`DialogShowing` / `DialogHidden` from `ContentDialog_themeresources.xaml`).
pub fn content_dialog_host<T: Clone + PartialEq + 'static>(
    state: impl Fn() -> Option<T> + Copy + 'static,
    render: impl Fn(T) -> AnyElement + 'static,
) -> impl IntoElement {
    let initial = state();
    let mounted = signal(initial.clone());
    let exiting = signal(false);
    let root_opacity = animated_value(if initial.is_some() { 1.0 } else { 0.0 });
    let card_scale = animated_value(1.0);
    let generation = stored(0u64);

    effect(move || {
        let next = state();
        match next {
            Some(payload) => {
                let g = generation.get().wrapping_add(1);
                generation.replace(g);
                let was_open = mounted.get_untracked().is_some() && !exiting.get_untracked();
                mounted.set(Some(payload));
                exiting.set(false);
                if !was_open {
                    if reduce_motion() {
                        root_opacity.set(1.0);
                        card_scale.set(1.0);
                    } else {
                        root_opacity.set(0.0);
                        card_scale.set(1.05);
                        let _ = root_opacity.timing(1.0, DURATION_FASTER_MS, Easing::Linear);
                        let _ = card_scale.timing(1.0, DURATION_NORMAL_MS, FAST_OUT_SLOW_IN_EASING);
                    }
                }
            }
            None => {
                if mounted.get_untracked().is_some() && !exiting.get_untracked() {
                    let g = generation.get().wrapping_add(1);
                    generation.replace(g);
                    if reduce_motion() {
                        mounted.set(None);
                        exiting.set(false);
                    } else {
                        exiting.set(true);
                        let _ = root_opacity.timing(0.0, DURATION_FASTER_MS, Easing::Linear);
                        let scale_end =
                            card_scale.timing(1.05, DURATION_FAST_MS, FAST_OUT_SLOW_IN_EASING);
                        spawn(async move {
                            let _ = scale_end.await;
                            if generation.get() == g {
                                mounted.set(None);
                                exiting.set(false);
                            }
                        });
                    }
                }
            }
        }
    });

    dynamic(move || {
        let Some(payload) = mounted.get() else {
            return view().into_element();
        };

        view()
            .absolute()
            .inset(px(0.0))
            .bg(FluentColors::smoke_scrim())
            .items_center()
            .justify_center()
            .p(px(24.0))
            .z_index(50)
            .bind_opacity(&root_opacity)
            .style_with(move |s| {
                if exiting.get() {
                    s.pointer_events(PointerEvents::None)
                } else {
                    s.pointer_events(PointerEvents::Auto)
                }
            })
            .child(
                view()
                    .origin_center()
                    .max_h(relative(1.0))
                    .bind_scale(&card_scale)
                    .child(render(payload)),
            )
            .into_element()
    })
}

/// Renders an official WinUI 3 `ContentDialog` card with two equal-width stretched footer buttons.
///
/// Use inside [`content_dialog_host`] for full WinUI 3 `DialogShowing` + `DialogHidden` motion.
pub fn content_dialog(
    title: impl IntoReactive<SharedString>,
    body: impl IntoElement,
    primary_button: impl IntoElement,
    close_button: impl IntoElement,
) -> impl IntoElement {
    let inner_r = (OVERLAY_CORNER_RADIUS - 1.0).max(0.0);

    view()
        .flex_col()
        .min_w(px(344.0))
        .max_w(px(548.0))
        .max_h(relative(1.0))
        .rounded(px(OVERLAY_CORNER_RADIUS))
        .bg(FluentColors::dialog_footer())
        .border(px(1.0))
        .border_color(FluentColors::surface_stroke())
        .shadow_2xl()
        .overflow_hidden()
        .child(
            view()
                .flex_col()
                .flex_shrink(1.0)
                .min_h(px(0.0))
                .p(px(24.0))
                .rounded_tl(px(inner_r))
                .rounded_tr(px(inner_r))
                .bg(FluentColors::dialog_surface())
                .border_b(px(1.0))
                .border_b_color(FluentColors::card_stroke())
                .child(
                    text(title)
                        .text_size(px(TYPE_SUBTITLE))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(FluentColors::text_primary())
                        .flex_shrink(0.0)
                        .mb(px(12.0)),
                )
                .child(scroll().flex_shrink(1.0).min_h(px(0.0)).child(body)),
        )
        .child(
            view()
                .flex_shrink(0.0)
                .p(px(24.0))
                .rounded_bl(px(inner_r))
                .rounded_br(px(inner_r))
                .bg(FluentColors::dialog_footer())
                .flex_row()
                .items_center()
                .gap(px(8.0))
                .child(view().flex_1().child(primary_button))
                .child(view().flex_1().child(close_button)),
        )
}
