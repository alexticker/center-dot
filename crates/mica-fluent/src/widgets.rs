use crate::draw::{WEIGHT_NORMAL, draw_text, fill_rounded_rect, rect_f, stroke_rounded_rect};
use crate::{
    theme::{ThemePalette, rgba},
    tokens::*,
};
/// Draw the Windows 11 icon font with the same cache as application text.
pub fn draw_fluent_icon(
    rt: &ID2D1RenderTarget,
    dwrite: &IDWriteFactory,
    glyph: &str,
    rect: D2D_RECT_F,
    size: f32,
    color: Color,
) {
    mica_core::draw::draw_icon_glyph(rt, dwrite, "Segoe Fluent Icons", glyph, rect, size, color);
}
use windows::Win32::Graphics::{
    Direct2D::{
        Common::{D2D_RECT_F, D2D1_COLOR_F as Color},
        ID2D1RenderTarget,
    },
    DirectWrite::{DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_TRAILING, IDWriteFactory},
};

fn inset(r: D2D_RECT_F, p: f32) -> D2D_RECT_F {
    D2D_RECT_F {
        left: r.left + p,
        top: r.top + p,
        right: r.right - p,
        bottom: r.bottom - p,
    }
}

fn border(rt: &ID2D1RenderTarget, r: D2D_RECT_F, radius: f32, color: Color) {
    // Direct2D straddles the given path. Keep strokes inside the allocated bounds.
    stroke_rounded_rect(rt, inset(r, 0.5), radius - 0.5, CONTROL_BORDER, color);
}

/// WinUI CardBackgroundFillColorDefault and CardStrokeColorDefault at rest.
/// Use ControlFillColorSecondary and ControlFillColorTertiary for feedback.
pub fn draw_fluent_card(
    rt: &ID2D1RenderTarget,
    rect: D2D_RECT_F,
    hover_t: f32,
    pressed: bool,
    pal: &ThemePalette,
) {
    let bg = if pressed && !pal.high_contrast {
        pal.control_pressed
    } else {
        lerp_color(pal.surface_bg, pal.surface_hover, hover_t)
    };
    fill_rounded_rect(rt, rect, CONTROL_RADIUS, bg);
    border(rt, rect, CONTROL_RADIUS, pal.surface_border);
}

#[derive(Clone, Copy)]
struct ButtonStyle {
    fill: Color,
    text: Color,
    stroke: Option<Color>,
    edge: Option<Color>,
}

fn button_style(
    p: &ThemePalette,
    accent: bool,
    hover: f32,
    pressed: bool,
    disabled: bool,
) -> ButtonStyle {
    if p.high_contrast {
        let active = !disabled && (accent || pressed || hover > 0.5);
        return ButtonStyle {
            fill: if active { p.accent } else { p.control_fill },
            text: if disabled {
                p.text_disabled
            } else if active {
                p.accent_text
            } else {
                p.control_border
            },
            stroke: Some(if disabled {
                p.text_disabled
            } else {
                p.control_border
            }),
            edge: None,
        };
    }
    if disabled {
        return ButtonStyle {
            fill: if accent {
                p.accent_disabled
            } else {
                p.control_disabled
            },
            text: if accent {
                p.accent_text_disabled
            } else {
                p.text_disabled
            },
            stroke: (!accent).then_some(p.control_border),
            edge: None,
        };
    }
    if accent {
        ButtonStyle {
            fill: if pressed {
                p.accent_pressed
            } else {
                lerp_color(p.accent, p.accent_hover, hover)
            },
            text: if pressed {
                p.accent_text_pressed
            } else {
                p.accent_text
            },
            stroke: (!pressed).then_some(rgba(255, 255, 255, 20. / 255.)),
            edge: (!pressed).then_some(rgba(
                0,
                0,
                0,
                if p.is_dark { 35. / 255. } else { 102. / 255. },
            )),
        }
    } else {
        ButtonStyle {
            fill: if pressed {
                p.control_pressed
            } else {
                lerp_color(p.control_fill, p.control_hover, hover)
            },
            text: if pressed {
                p.text_secondary
            } else {
                p.text_primary
            },
            stroke: Some(p.control_border),
            edge: (!pressed).then_some(p.control_elevation_edge),
        }
    }
}

fn paint_button(
    rt: &ID2D1RenderTarget,
    dwrite: &IDWriteFactory,
    r: D2D_RECT_F,
    label: &str,
    style: ButtonStyle,
    top_edge: bool,
) {
    fill_rounded_rect(rt, r, CONTROL_RADIUS, style.fill);
    if let Some(c) = style.stroke {
        border(rt, r, CONTROL_RADIUS, c);
    }
    if let Some(c) = style.edge {
        let y = if top_edge { r.top } else { r.bottom - 1. };
        let width = r.right - r.left - 2. * CONTROL_RADIUS;
        if width > 0. {
            fill_rounded_rect(rt, rect_f(r.left + CONTROL_RADIUS, y, width, 1.), 0.5, c);
        }
    }
    // Center in the content area. Short fixed-width buttons can use less
    // horizontal padding so a translated label can still use the available width.
    let [_, top, _, bottom] = BUTTON_PADDING;
    let text_rect = D2D_RECT_F {
        top: r.top + top,
        bottom: r.bottom - bottom,
        ..r
    };
    draw_text(
        rt,
        dwrite,
        label,
        text_rect,
        BODY,
        WEIGHT_NORMAL,
        style.text,
        DWRITE_TEXT_ALIGNMENT_CENTER,
    );
}

#[allow(clippy::too_many_arguments)]
pub fn draw_fluent_button(
    rt: &ID2D1RenderTarget,
    dwrite: &IDWriteFactory,
    rect: D2D_RECT_F,
    label: &str,
    accent: bool,
    hover_t: f32,
    pressed: bool,
    pal: &ThemePalette,
) {
    paint_button(
        rt,
        dwrite,
        rect,
        label,
        button_style(pal, accent, hover_t, pressed, false),
        pal.is_dark && !accent,
    );
}

pub fn draw_fluent_disabled_button(
    rt: &ID2D1RenderTarget,
    dwrite: &IDWriteFactory,
    rect: D2D_RECT_F,
    label: &str,
    accent: bool,
    pal: &ThemePalette,
) {
    paint_button(
        rt,
        dwrite,
        rect,
        label,
        button_style(pal, accent, 0., false, true),
        false,
    );
}

fn slider_inner_radius(hover: f32, press: f32) -> f32 {
    let scale = lerp(
        lerp(SLIDER_NORMAL_SCALE, SLIDER_HOVER_SCALE, hover),
        SLIDER_PRESSED_SCALE,
        press,
    );
    SLIDER_INNER_DIAMETER * 0.5 * scale
}

/// The supplied track describes the thumb's travel. The rail extends to
/// either edge of the 18 DIP thumb bounds, including at the endpoints.
pub fn draw_fluent_slider(
    rt: &ID2D1RenderTarget,
    track_rect: D2D_RECT_F,
    fraction: f32,
    hovered: f32,
    dragging: f32,
    pal: &ThemePalette,
    fill_color_override: Option<Color>,
) {
    let cy = (track_rect.top + track_rect.bottom) * 0.5;
    let track_h = if pal.high_contrast {
        SLIDER_TRACK_CONTRAST
    } else {
        SLIDER_TRACK
    };
    let thumb_x = lerp(track_rect.left, track_rect.right, fraction.clamp(0., 1.));
    let hover = hovered.clamp(0., 1.);
    let press = dragging.clamp(0., 1.);
    let accent = fill_color_override
        .filter(|_| !pal.high_contrast)
        .unwrap_or_else(|| {
            lerp_color(
                lerp_color(pal.accent, pal.accent_hover, hover),
                pal.accent_pressed,
                press,
            )
        });

    let left = track_rect.left - SLIDER_THUMB_INSET;
    let right = track_rect.right + SLIDER_THUMB_INSET;
    let rail = |start: f32, end: f32, color| {
        if end > start {
            fill_rounded_rect(
                rt,
                rect_f(start, cy - track_h / 2., end - start, track_h),
                track_h / 2.,
                color,
            );
        }
    };
    rail(left, thumb_x, accent);
    rail(thumb_x, right, pal.control_strong_border);

    let centered = |r: f32| rect_f(thumb_x - r, cy - r, r * 2., r * 2.);
    let outer = centered(SLIDER_THUMB_OUTER);
    let thumb = if pal.high_contrast {
        pal.control_strong_border
    } else {
        pal.control_solid
    };
    fill_rounded_rect(rt, outer, SLIDER_THUMB_RADIUS, thumb);
    if !pal.high_contrast {
        border(rt, outer, SLIDER_THUMB_RADIUS, pal.control_border);
    }
    let radius = slider_inner_radius(hover, press);
    let dot = if pal.high_contrast {
        pal.control_fill
    } else {
        accent
    };
    fill_rounded_rect(rt, centered(radius), radius, dot);
}

fn knob_bounds(track: D2D_RECT_F, pos: f32, hover: f32, press: f32) -> D2D_RECT_F {
    let h = lerp(TOGGLE_KNOB, TOGGLE_KNOB_HOVER, hover.max(press));
    let w = lerp(h, TOGGLE_KNOB_PRESSED, press);
    let r = (track.bottom - track.top) / 2.;
    let center = lerp(track.left + r, track.right - r, pos);
    let offset = (1. - 2. * pos) * (TOGGLE_KNOB_PRESSED - TOGGLE_KNOB_HOVER) * press;
    rect_f(center + offset - w / 2., track.top + r - h / 2., w, h)
}

#[allow(clippy::too_many_arguments)]
pub fn draw_fluent_toggle_animated(
    rt: &ID2D1RenderTarget,
    dwrite: &IDWriteFactory,
    toggle_rect: D2D_RECT_F,
    state_label: &str,
    pos: f32,
    hover_t: f32,
    press_t: f32,
    pal: &ThemePalette,
) {
    let label_width = crate::style::toggle_label_width();
    let label_height = crate::style::text_size(20.).max(20.) + 4.;
    draw_text(
        rt,
        dwrite,
        state_label,
        rect_f(
            toggle_rect.left - TOGGLE_LABEL_GAP - label_width,
            (toggle_rect.top + toggle_rect.bottom - label_height) * 0.5,
            label_width,
            label_height,
        ),
        BODY,
        WEIGHT_NORMAL,
        pal.text_primary,
        DWRITE_TEXT_ALIGNMENT_TRAILING,
    );
    let p = pos.clamp(0., 1.);
    let hover = hover_t.clamp(0., 1.);
    let press = press_t.clamp(0., 1.);
    let radius = (toggle_rect.bottom - toggle_rect.top) / 2.;
    let off = lerp_color(
        lerp_color(pal.control_alt, pal.control_alt_hover, hover),
        pal.control_alt_pressed,
        press,
    );
    let on = lerp_color(
        lerp_color(pal.accent, pal.accent_hover, hover),
        pal.accent_pressed,
        press,
    );
    fill_rounded_rect(rt, toggle_rect, radius, lerp_color(off, on, p));

    let mut stroke = pal.control_strong_border;
    if !pal.high_contrast {
        stroke.a *= 1. - p;
    }
    if stroke.a > 0. {
        border(rt, toggle_rect, radius, stroke);
    }

    let knob = knob_bounds(toggle_rect, p, hover, press);
    let off_knob = if pal.high_contrast {
        pal.control_border
    } else {
        pal.text_secondary
    };
    let knob_color = lerp_color(off_knob, pal.accent_text, p);
    fill_rounded_rect(rt, knob, (knob.bottom - knob.top) / 2., knob_color);
}

#[inline]
pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

#[inline]
pub fn lerp_color(a: Color, b: Color, t: f32) -> Color {
    let f = t.clamp(0., 1.);
    Color {
        r: lerp(a.r, b.r, f),
        g: lerp(a.g, b.g, f),
        b: lerp(a.b, b.b, f),
        a: lerp(a.a, b.a, f),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn switch_knob_expands_symmetrically_and_stays_inside_track() {
        let track = rect_f(0., 0., TOGGLE_WIDTH, TOGGLE_HEIGHT);
        for (hover, press, w, h) in [(0., 0., 12., 12.), (1., 0., 14., 14.), (1., 1., 17., 14.)] {
            let off = knob_bounds(track, 0., hover, press);
            let on = knob_bounds(track, 1., hover, press);
            assert_eq!(off.right - off.left, w);
            assert_eq!(off.bottom - off.top, h);
            assert_eq!(off.left, track.right - on.right);
            assert!(off.left >= 0. && on.right <= track.right);
        }
    }

    #[test]
    fn slider_uses_three_thumb_scales() {
        for (hover, press, scale) in [(0., 0., 0.86), (1., 0., 1.167), (1., 1., 0.71)] {
            assert!((slider_inner_radius(hover, press) - 6. * scale).abs() < 1e-5);
        }
    }
    #[test]
    fn disabled_buttons_have_distinct_text_and_no_elevation() {
        for dark in [true, false] {
            let p = crate::theme::standard(dark, rgba(16, 95, 199, 1.));
            assert_eq!(
                button_style(&p, false, 0., false, false).fill,
                p.control_fill
            );
            assert_eq!(
                button_style(&p, false, 1., true, false).text,
                p.text_secondary
            );
            assert_eq!(
                button_style(&p, true, 1., true, false).fill,
                p.accent_pressed
            );
            let disabled = button_style(&p, false, 0., false, true);
            assert_eq!(disabled.text, p.text_disabled);
            assert_eq!(disabled.fill, p.control_disabled);
            assert!(disabled.edge.is_none());
        }
    }
}
