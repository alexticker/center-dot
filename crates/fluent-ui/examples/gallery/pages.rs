//! Responsive directory, home page and the shell around each live example.
use super::{
    Action, Gallery, Page, View, catalog,
    samples::{Family, SAMPLES},
    shell::icon_button,
};
use fluent_ui::{draw::*, rgb, uia::Kind};
use windows::Win32::Graphics::Direct2D::Common::{D2D_RECT_F as Rect, D2D1_COLOR_F as Color};

pub(super) fn background(ui: &View<'_>) -> Color {
    if ui.pal.high_contrast {
        ui.pal.window_bg
    } else if ui.pal.is_dark {
        rgb(0x27272a)
    } else {
        rgb(0xf7f8fa)
    }
}

const QUICK: [(Page, &str, &str, &str, u32); 4] = [
    (
        Page::Basics,
        "Getting started",
        "Try buttons, text input and sliders.",
        "\u{E943}",
        0x087dc5,
    ),
    (
        Page::Picker,
        "Color picker",
        "Explore RGB, HSV and opacity.",
        "\u{E790}",
        0x7454c8,
    ),
    (
        Page::More,
        "Components",
        "Try lists, trees and progress indicators.",
        "\u{E8A9}",
        0x0e9189,
    ),
    (
        Page::Settings,
        "Appearance",
        "Change the theme and motion settings.",
        "\u{E771}",
        0xcd5c26,
    ),
];

#[derive(Clone, Copy)]
struct Grid {
    columns: usize,
    width: f32,
    top: f32,
}
impl Grid {
    fn new(width: f32, home: bool) -> Self {
        let columns = ((width + 12.) / 274.).floor().clamp(1., 6.) as usize;
        let top = if home {
            if width < 780. { 484. } else { 448. }
        } else {
            80.
        };
        Self {
            columns,
            width: (width + 12.) / columns as f32 - 12.,
            top,
        }
    }
    fn height(self, len: usize) -> f32 {
        self.top + (len.max(1).div_ceil(self.columns) as f32) * 108. + 20.
    }
    fn rect(self, x: f32, index: usize) -> Rect {
        rect_f(
            x + (index % self.columns) as f32 * (self.width + 12.),
            self.top + (index / self.columns) as f32 * 108.,
            self.width,
            96.,
        )
    }
}

fn text(ui: &View<'_>, s: &str, r: Rect, size: f32, bold: bool) {
    draw_ellipsized_text(
        ui.rt,
        ui.dw,
        s,
        r,
        size,
        if bold { WEIGHT_SEMIBOLD } else { WEIGHT_NORMAL },
        ui.pal.text_primary,
    );
}
fn description(ui: &View<'_>, s: &str, x: f32, y: f32, width: f32) {
    let mut tail = s;
    for line in 0..2 {
        if tail.is_empty() {
            break;
        }
        let mut end = tail.len();
        if line == 0 {
            while measure_text(ui.dw, &tail[..end], 12., WEIGHT_NORMAL).0 > width - 2. {
                let Some(prev) = tail[..end].rfind(' ') else {
                    break;
                };
                end = prev;
            }
        }
        draw_ellipsized_text(
            ui.rt,
            ui.dw,
            &tail[..end],
            rect_f(x, y + line as f32 * 16., width, 17.),
            12.,
            WEIGHT_NORMAL,
            ui.pal.text_secondary,
        );
        tail = tail[end..].trim_start();
    }
}

fn card(ui: &mut View<'_>, r: Rect, a: Action, label: &str, selected: bool) -> bool {
    let (over, down) = ui.input.register(r, a, || (label.into(), Kind::Button));
    // Retain keyboard and UIA targets even for cards outside the viewport.
    if !ui.input.needs_paint(r) {
        return false;
    }
    let p = ui.pal;
    let base = if p.high_contrast {
        p.window_bg
    } else if p.is_dark {
        rgb(0x323235)
    } else {
        rgb(0xffffff)
    };
    let mut fill = if p.high_contrast {
        base
    } else {
        lerp_color(
            base,
            if p.is_dark {
                rgb(0x414145)
            } else {
                rgb(0xf4f8fe)
            },
            over,
        )
    };
    if !p.high_contrast {
        fill.a = if down { 0.65 } else { 0.9 };
        let mut shadow = rgb(0);
        shadow.a = if down { 0. } else { 0.03 + 0.04 * over };
        fill_rounded_rect(
            ui.rt,
            Rect {
                top: r.top + 1.,
                bottom: r.bottom + 1. + over,
                ..r
            },
            8.,
            shadow,
        );
    }
    fill_rounded_rect(ui.rt, r, 8., fill);
    let border = if selected || (p.high_contrast && over > 0.) {
        p.accent
    } else {
        p.card_border
    };
    stroke_rounded_rect(ui.rt, r, 8., if selected { 2. } else { 1. }, border);
    true
}
fn tile_icon(ui: &View<'_>, x: f32, y: f32, glyph: &str, hue: u32) {
    let c = if ui.pal.high_contrast {
        ui.pal.accent
    } else {
        rgb(hue)
    };
    let light = if ui.pal.high_contrast {
        c
    } else {
        lerp_color(c, rgb(0xffffff), 0.36)
    };
    fill_rounded_rect(ui.rt, rect_f(x + 4., y, 27., 27.), 6., light);
    fill_rounded_rect(ui.rt, rect_f(x, y + 4., 27., 27.), 5., c);
    draw_fluent_icon(
        ui.rt,
        ui.dw,
        glyph,
        rect_f(x, y + 4., 27., 27.),
        15.,
        if ui.pal.high_contrast {
            ui.pal.accent_text
        } else {
            rgb(0xffffff)
        },
    );
}

impl Gallery {
    pub(super) fn reveal_result(&self, c: &mut fluent_ui::window::Context<Self>, index: usize) {
        let grid = Grid::new(self.layout(c.width).content(c.width), false);
        let r = grid.rect(0., index);
        let bottom = (r.bottom + 12. - (c.height - super::shell::TOP)).max(0.);
        c.scroll = c.scroll.min(r.top - 12.).max(bottom);
    }
    pub(super) fn directory_height(&self, width: f32) -> f32 {
        Grid::new(width, self.page == Page::Home).height(self.results.len())
    }
    fn home(&mut self, ui: &mut View<'_>, grid: Grid) {
        self.banner.paint(ui, 0.);
        let w = ui.card_width();
        let x = ui.left;
        let compact = w < 780.;
        let title_size = if w < 650. {
            28.
        } else if compact {
            33.
        } else {
            38.
        };
        text(
            ui,
            "Rust for Windows",
            rect_f(x, 33., 245., 26.),
            17.,
            false,
        );
        text(
            ui,
            "Fluent UI Gallery",
            rect_f(x, 59., w.min(420.), 58.),
            title_size,
            true,
        );
        let cols = if compact { 2 } else { 4 };
        let cw = (w + 12.) / cols as f32 - 12.;
        for (i, (page, name, desc, glyph, color)) in QUICK.into_iter().enumerate() {
            let left = x + (i % cols) as f32 * (cw + 12.);
            let top = if compact {
                154. + (i / cols) as f32 * 101.
            } else {
                162.
            };
            let h = if compact { 89. } else { 148. };
            if !card(
                ui,
                rect_f(left, top, cw, h),
                Action::Link(page),
                name,
                false,
            ) {
                continue;
            }
            tile_icon(ui, left + 17., top + 18., glyph, color);
            let dx = if compact { 59. } else { 18. };
            let dy = if compact { 14. } else { 59. };
            text(
                ui,
                name,
                rect_f(left + dx, top + dy, cw - dx - 8., 21.),
                14.,
                true,
            );
            description(ui, desc, left + dx, top + dy + 23., cw - dx - 12.);
            if !compact {
                draw_fluent_icon(
                    ui.rt,
                    ui.dw,
                    "\u{E72A}",
                    rect_f(left + cw - 30., top + h - 27., 20., 20.),
                    12.,
                    ui.pal.text_secondary,
                );
            }
        }
        let middle = x + w / 2.;
        ui.selection_group(false, |ui| {
            for (i, (title, glyph)) in [("Recent", "\u{E81C}"), ("Favorites", "\u{E734}")]
                .into_iter()
                .enumerate()
            {
                let active = self.library.starred == (i == 1);
                let pill = rect_f(middle - 126. + i as f32 * 130., grid.top - 104., 122., 33.);
                let (over, down) = ui.input.register(pill, Action::HomeTab(i == 1), || {
                    (title.into(), Kind::TabItem(active))
                });
                let (bg, fg) = if active {
                    (
                        if down {
                            ui.pal.accent_pressed
                        } else {
                            lerp_color(ui.pal.accent, ui.pal.accent_hover, over)
                        },
                        ui.pal.accent_text,
                    )
                } else {
                    (
                        lerp_color(ui.pal.control_fill, ui.pal.control_hover, over),
                        ui.pal.text_primary,
                    )
                };
                fill_rounded_rect(ui.rt, pill, 16.5, bg);
                if !active {
                    stroke_rounded_rect(ui.rt, pill, 16.5, 1., ui.pal.control_border);
                }
                draw_fluent_icon(
                    ui.rt,
                    ui.dw,
                    glyph,
                    rect_f(pill.left + 17., pill.top, 18., 33.),
                    14.,
                    fg,
                );
                ui.centered(title, rect_f(pill.left + 33., pill.top, 77., 33.), 13., fg);
            }
        });
        let title = if self.library.starred {
            "Favorites"
        } else if self.library.recent.is_empty() {
            "Featured controls"
        } else {
            "Recently viewed"
        };
        text(
            ui,
            title,
            rect_f(x, grid.top - 42., w - 150., 34.),
            16.,
            true,
        );
        ui.hyperlink(
            rect_f(ui.right() - 124., grid.top - 42., 124., 32.),
            "All controls  →",
            Action::Link(Page::All),
        );
    }

    pub(super) fn heading(&self, ui: &mut View<'_>) {
        let width = ui.card_width();
        let title = catalog::title(self.page);
        text(ui, title, rect_f(ui.left, 10., width - 48., 50.), 28., true);
        if let Page::Details(index) = self.page {
            let saved = self.library.favorites.contains(&index);
            icon_button(
                ui,
                (ui.right() - 36., 19.),
                if saved { "\u{E735}" } else { "\u{E734}" },
                if saved {
                    "Remove from favorites"
                } else {
                    "Add to favorites"
                },
                Action::Star(index),
                Kind::ToggleButton(saved),
            );
        }
    }

    pub(super) fn directory(&mut self, ui: &mut View<'_>) {
        let home = self.page == Page::Home;
        let grid = Grid::new(ui.card_width(), home);
        if home {
            self.home(ui, grid)
        } else {
            self.heading(ui);
            let n = self.results.len();
            let label = if n == 1 {
                "1 control".to_owned()
            } else {
                format!("{n} controls")
            };
            draw_text(
                ui.rt,
                ui.dw,
                &label,
                rect_f(ui.right() - 95., 20., 95., 32.),
                13.,
                WEIGHT_NORMAL,
                ui.pal.text_secondary,
                windows::Win32::Graphics::DirectWrite::DWRITE_TEXT_ALIGNMENT_TRAILING,
            );
        }
        if self.results.is_empty() {
            let hint = if home {
                "Select the star on a control page to save it here."
            } else {
                "No matches. Try a control name or category."
            };
            ui.label(
                hint,
                rect_f(ui.left, grid.top, ui.card_width(), 40.),
                14.,
                ui.pal.text_secondary,
            );
        }
        for (i, &idx) in self.results.iter().enumerate() {
            let s = &SAMPLES[idx];
            let r = grid.rect(ui.left, i);
            let color = match s.family {
                Family::Basic => 0x0b78ce,
                Family::Navigation => 0x3161c7,
                Family::Settings => 0x256e82,
                Family::Feedback => 0xb4541b,
                Family::Collections => 0x077d75,
            };
            if !card(ui, r, Action::Open(idx), s.title, self.cursor == Some(i)) {
                continue;
            }
            tile_icon(ui, r.left + 16., r.top + 23., s.icon, color);
            let w = grid.width - 72.;
            let saved = self.library.favorites.contains(&idx);
            text(
                ui,
                s.title,
                rect_f(
                    r.left + 59.,
                    r.top + 14.,
                    w - if saved { 16. } else { 0. },
                    23.,
                ),
                14.,
                true,
            );
            description(ui, s.description, r.left + 59., r.top + 40., w);
            if saved {
                draw_fluent_icon(
                    ui.rt,
                    ui.dw,
                    "\u{E735}",
                    rect_f(r.right - 27., r.top + 16., 17., 18.),
                    12.,
                    ui.pal.accent,
                );
            }
        }
    }
}
