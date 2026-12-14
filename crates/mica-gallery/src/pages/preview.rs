//! Non-interactive thumbnails. Only the containing card is a UIA and hit target.
use super::super::samples::Example;
use super::{Color, Rect};
use mica_fluent::{Surface, draw::*, feedback::Progress, paint::*, rgb};
use std::sync::LazyLock;

// Keep the color spectrum small enough to share one cached upload at any scale.
static SPECTRUM: LazyLock<Vec<u32>> = LazyLock::new(|| {
    (0..48)
        .flat_map(|y| {
            (0..120).map(move |x| {
                let hue = x as f32 / 120. * 6.;
                let channel = |n: f32| {
                    let k = ((hue + n).rem_euclid(6.) - 3.).abs();
                    let saturation = 0.18 + 0.82 * y as f32 / 47.;
                    (255. * (1. - saturation * (2. - k).clamp(0., 1.))) as u32
                };
                0xff000000 | (channel(0.) << 16) | (channel(4.) << 8) | channel(2.)
            })
        })
        .collect()
});

pub(super) fn paint(ui: Surface<'_>, r: Rect, kind: Example, hover: f32, pressed: bool) {
    use Example::*;
    let rt = ui.rt;
    let p = ui.pal;
    let accent = p.accent;
    let fg = p.text_primary;
    let muted = p.text_secondary;
    let x = ((r.left + r.right) * 0.5).round();
    let y = r.top + 36. + if pressed { 1. } else { -hover * 2. };
    let tone = match kind {
        GridView | ListView | TreeView | CheckBox | ToggleSwitch | InfoBar => 0x1aa887,
        RatingControl | InfoBadge | ProgressRing | ToggleButton => 0xe59922,
        SplitButton | ColorSpectrum | RadioButtons | Slider | Segmented | TabView | CommandBar => {
            0x8567db
        }
        _ => 0x3087db,
    };
    let paper = if p.high_contrast {
        p.window_bg
    } else if p.is_dark {
        rgb(0x39393c)
    } else {
        rgb(0xffffff)
    };
    let backdrop = if p.high_contrast {
        paper
    } else {
        lerp_color(
            paper,
            rgb(tone),
            if p.is_dark {
                0.16 + hover * 0.06
            } else {
                0.10 + hover * 0.04
            },
        )
    };
    fill_rounded_rect(
        rt,
        rect_f(r.left, r.top, r.right - r.left, 72.),
        8.,
        backdrop,
    );
    fill_rect(
        rt,
        rect_f(r.left, r.top + 64., r.right - r.left, 8.),
        backdrop,
    );
    let center = |w: f32, h: f32| rect_f(x - w * 0.5, y - h * 0.5, w, h);
    let icon = |glyph: &str, dx: f32, dy: f32, size: f32, c: Color| {
        draw_fluent_icon(
            rt,
            ui.dw,
            glyph,
            rect_f(x + dx - 12., y + dy - 12., 24., 24.),
            size,
            c,
        )
    };
    let plate = |w: f32, h: f32| {
        let area = center(w, h);
        fill_rounded_rect(rt, area, 5., paper);
        stroke_rounded_rect(rt, area, 5., 1., p.control_border);
    };
    let line = |dx, dy, w, color| fill_rounded_rect(rt, rect_f(x + dx, y + dy, w, 3.), 1.5, color);
    match kind {
        Button => draw_fluent_button(
            rt,
            ui.dw,
            center(96., 32.),
            "Button",
            true,
            hover,
            pressed,
            p,
        ),
        Slider => draw_fluent_slider(rt, center(136., 20.), 0.58, hover, 0., p, None),
        ToggleSwitch => draw_fluent_toggle_animated(
            rt,
            ui.dw,
            rect_f(x - 3., y - 10., 40., 20.),
            "On",
            1.,
            hover,
            0.,
            p,
        ),
        RatingControl => {
            for i in 0..5 {
                let filled = i < 4;
                let c = if !filled {
                    muted
                } else if p.high_contrast {
                    accent
                } else if p.is_dark {
                    rgb(0xffcf65)
                } else {
                    rgb(0xcb7400)
                };
                icon(
                    if filled { "\u{E735}" } else { "\u{E734}" },
                    (i - 2) as f32 * 24.,
                    0.,
                    19.,
                    c,
                );
            }
        }
        ColorSpectrum => {
            if p.high_contrast {
                icon("\u{E790}", 0., 0., 23., accent);
            } else {
                draw_pixels(rt, &SPECTRUM, (120, 48), center(126., 44.));
                stroke_rounded_rect(
                    rt,
                    rect_f(x + 24., y + 1., 11., 11.),
                    5.5,
                    2.,
                    rgb(0xffffff),
                );
            }
        }
        SplitButton | DropDownButton | ComboBox | SearchBox | NumberBox => {
            let primary = kind == SplitButton;
            let ink = if primary { p.accent_text } else { fg };
            if primary {
                fill_rounded_rect(rt, center(112., 32.), 4., accent);
                fill_rect(
                    rt,
                    rect_f(x + 24., y - 12., 1., 24.),
                    lerp_color(accent, ink, 0.45),
                );
            } else {
                plate(112., 32.);
            }
            let text = match kind {
                SplitButton => "Apply",
                DropDownButton => "Sort by",
                ComboBox => "Medium",
                NumberBox => "42",
                _ => "Search",
            };
            ui.centered(
                text,
                rect_f(x - 54., y - 15., 78., 30.),
                14.,
                if kind == SearchBox { muted } else { ink },
            );
            if kind == NumberBox {
                icon("\u{E70E}", 39., -6., 10., ink);
                icon("\u{E70D}", 39., 6., 10., ink);
            } else {
                icon(
                    if kind == SearchBox {
                        "\u{E721}"
                    } else {
                        "\u{E70D}"
                    },
                    39.,
                    0.,
                    12.,
                    ink,
                );
            }
        }
        ItemsRepeater => {
            plate(128., 54.);
            let mut top = -23.;
            for (height, length) in [(10., 42.), (18., 76.), (12., 60.)] {
                let bg = if height == 18. {
                    p.nav_selected_bg
                } else {
                    backdrop
                };
                fill_rounded_rect(rt, rect_f(x - 60., y + top, 120., height), 2., bg);
                fill_rounded_rect(
                    rt,
                    rect_f(x - 55., y + top + 3., 4., height - 6.),
                    1.,
                    accent,
                );
                line(-46., top + height / 2. - 1., length, muted);
                top += height + 3.;
            }
        }
        TextBox => {
            plate(126., 48.);
            line(-52., -12., 91., muted);
            line(-52., -2., 72., muted);
            line(-52., 8., 41., muted);
            fill_rect(rt, rect_f(x - 6., y + 4., 1., 12.), accent);
            fill_rounded_rect(rt, rect_f(x - 62., y + 22., 124., 2.), 1., accent);
        }
        AutoSuggestBox => {
            plate(128., 54.);
            ui.label("Tab", rect_f(x - 55., y - 25., 90., 20.), 12., fg);
            icon("\u{E721}", 50., -15., 11., muted);
            line(-63., -4., 126., accent);
            fill_rounded_rect(
                rt,
                rect_f(x - 60., y + 1., 120., 22.),
                3.,
                p.nav_selected_bg,
            );
            ui.label("TabView", rect_f(x - 55., y + 1., 100., 22.), 12., fg);
        }
        TeachingTip => {
            plate(140., 52.);
            icon("\u{E946}", -54., -9., 13., accent);
            icon("\u{E711}", 54., -13., 10., muted);
            line(-41., -15., 54., fg);
            line(-41., -6., 78., muted);
            fill_rounded_rect(rt, rect_f(x - 41., y + 6., 46., 12.), 3., accent);
            stroke_rounded_rect(
                rt,
                rect_f(x + 10., y + 6., 46., 12.),
                3.,
                1.,
                p.control_border,
            );
        }
        GridView => {
            for i in 0..6 {
                let shade = if p.high_contrast || i == 1 {
                    accent
                } else {
                    lerp_color(paper, accent, 0.2 + 0.075 * i as f32)
                };
                let square = rect_f(
                    x - 40. + (i % 3) as f32 * 28.,
                    y - 23. + (i / 3) as f32 * 25.,
                    24.,
                    21.,
                );
                fill_rounded_rect(rt, square, 4., shade);
            }
            icon("\u{E73E}", 0., -12., 12., p.accent_text);
        }
        CheckBox | RadioButtons => {
            let radio = kind == RadioButtons;
            for i in 0..2 {
                let cy = y - 12. + 24. * i as f32;
                let area = rect_f(x - 45., cy - 9., 18., 18.);
                let rad = if radio { 9. } else { 4. };
                if i == 0 {
                    fill_rounded_rect(rt, area, rad, accent);
                    if radio {
                        fill_rounded_rect(rt, rect_f(x - 40., cy - 4., 8., 8.), 4., p.accent_text);
                    } else {
                        icon("\u{E73E}", -36., -12., 12., p.accent_text);
                    }
                } else {
                    stroke_rounded_rect(rt, area, rad, 1., muted);
                }
                ui.label(
                    if i == 0 { "Music" } else { "Photos" },
                    rect_f(x - 17., cy - 12., 75., 24.),
                    13.,
                    fg,
                );
            }
        }
        ListView | TreeView => {
            plate(126., 52.);
            for i in 0..3 {
                let dy = 15. * (i - 1) as f32;
                let dx = if kind == TreeView && i > 0 {
                    -27.
                } else {
                    -42.
                };
                if i == 1 {
                    fill_rounded_rect(
                        rt,
                        rect_f(x - 59., y + dy - 7., 118., 14.),
                        3.,
                        p.nav_selected_bg,
                    );
                    fill_rounded_rect(rt, rect_f(x - 59., y + dy - 5., 2., 10.), 1., accent);
                }
                if kind == TreeView && i == 0 {
                    icon("\u{E70D}", -50., dy, 9., fg);
                } else {
                    fill_rounded_rect(rt, rect_f(x + dx - 7., y + dy - 3., 6., 6.), 1., accent);
                }
                line(dx + 7., dy - 1.5, if i == 1 { 66. } else { 50. }, muted);
            }
        }
        SettingsCard | SettingsExpander => {
            plate(152., 40.);
            icon("\u{E767}", -54., 0., 17., fg);
            ui.label("Sound", rect_f(x - 35., y - 14., 68., 28.), 13., fg);
            if kind == SettingsCard {
                draw_fluent_toggle_animated(
                    rt,
                    ui.dw,
                    rect_f(x + 23., y - 10., 40., 20.),
                    "",
                    1.,
                    0.,
                    0.,
                    p,
                );
            } else {
                icon("\u{E70D}", 55., 0., 12., fg);
            }
        }
        InfoBar => {
            plate(152., 36.);
            icon("\u{E73E}", -58., 0., 14., p.success);
            ui.centered("Changes saved", center(102., 28.), 13., fg);
            icon("\u{E711}", 61., 0., 10., muted);
        }
        CommandBar => {
            plate(158., 38.);
            for (i, glyph) in ["\u{E710}", "\u{E8C8}", "\u{E74D}", "\u{E712}"]
                .iter()
                .enumerate()
            {
                icon(glyph, -54. + i as f32 * 36., 0., 16., fg);
            }
        }
        InfoBadge => {
            icon("\u{EA8F}", -3., 2., 23., fg);
            let b = rect_f(x + 3., y - 19., 19., 19.);
            fill_rounded_rect(rt, b, 10., accent);
            ui.centered("3", b, 12., p.accent_text);
        }
        ProgressBar => ui.paint_progress_bar(center(142., 4.), Progress::Percent(68), false),
        ProgressRing => ui.paint_progress_ring(center(38., 38.), Progress::Percent(72), false),
        HyperlinkButton => ui.centered("Learn more", center(130., 30.), 14., accent),
        Chip => {
            fill_rounded_rect(rt, center(99., 30.), 15., paper);
            stroke_rounded_rect(rt, center(99., 30.), 15., 1., p.control_border);
            ui.centered("Design", rect_f(x - 44., y - 15., 62., 30.), 13., fg);
            icon("\u{E711}", 31., 0., 10., fg);
        }
        ToggleButton => {
            fill_rounded_rect(rt, center(106., 32.), 4., accent);
            icon("\u{E718}", -34., 0., 14., p.accent_text);
            ui.centered(
                "Pinned",
                rect_f(x - 22., y - 15., 69., 30.),
                14.,
                p.accent_text,
            );
        }
        TabView | Segmented | BreadcrumbBar => {
            if kind != BreadcrumbBar {
                plate(150., 32.);
                if kind == Segmented {
                    fill_rounded_rect(
                        rt,
                        rect_f(x - 75., y - 16., 74., 32.),
                        4.,
                        p.nav_selected_bg,
                    );
                }
                line(-50., 13., 26., accent);
            } else {
                icon("\u{E76C}", 0., 0., 11., muted);
            }
            for (dx, text) in [(-38., "Home"), (38., "Work")] {
                ui.centered(
                    text,
                    rect_f(x + dx - 31., y - 15., 62., 30.),
                    13.,
                    if dx < 0. { fg } else { muted },
                );
            }
        }
    }
}
