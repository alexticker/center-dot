//! Directory geometry is shared by card rendering, scrolling and keyboard search.
pub(super) mod inputs;
pub(super) mod picker;
mod preview;
pub(super) mod settings;
use super::{
    Action, Env, Gallery, Page, View,
    catalog::{self, Shelf},
    samples::SAMPLES,
    shell::icon_button,
};
use mica_core::{Surface, draw::*, layout::Align, layout::Size, layout::Track, rgb, uia::Kind};
use mica_fluent::{draw::*, prelude::button, widget};
use windows::Win32::Graphics::Direct2D::Common::{D2D_RECT_F as Rect, D2D1_COLOR_F as Color};

pub(super) fn background(ui: &Env) -> Color {
    if ui.pal.high_contrast {
        ui.pal.window_bg
    } else if ui.pal.is_dark {
        rgb(0x27272a)
    } else {
        rgb(0xf7f8fa)
    }
}

const GAP: f32 = 12.;
const BANNER: f32 = 204.;
pub(crate) const HEADING: f32 = 64.;
const TOOLBAR: f32 = 76.;

#[derive(Clone, Copy)]
struct Directory {
    cols: usize,
    width: f32,
    height: f32,
    gap: f32,
}
impl Directory {
    fn new(width: f32, list: bool) -> Self {
        let cols = if list {
            1
        } else {
            ((width + GAP) / 242.).floor().clamp(1., 6.) as usize
        };
        let width = ((width + GAP) / cols as f32 - GAP).max(1.);
        Self {
            cols,
            width,
            height: if list {
                56.
            } else if width < 264. {
                156.
            } else {
                140.
            },
            gap: if list { 4. } else { GAP },
        }
    }
    fn rect(self, i: usize) -> Rect {
        rect_f(
            (i % self.cols) as f32 * (self.width + GAP),
            (i / self.cols) as f32 * (self.height + self.gap),
            self.width,
            self.height,
        )
    }

    fn cards<'a>(list: bool, children: impl IntoIterator<Item = View<'a>>) -> View<'a> {
        View::custom_panel(children, move |limits, nodes| {
            let width = limits.max_size().width;
            let grid = Self::new(width, list);
            let slots: Vec<_> = (0..nodes.len()).map(|i| grid.rect(i)).collect();
            let height = slots.last().map_or(0., |r| r.bottom);
            (Size::new(width, height), slots)
        })
    }
}

fn label(ui: Surface<'_>, s: &str, area: Rect, size: f32, ink: Color) {
    draw_ellipsized_text(ui.rt, ui.dw, s, area, size, WEIGHT_SEMIBOLD, ink);
}

fn description(ui: Surface<'_>, s: &str, r: Rect) {
    let width = r.right - r.left;
    let mut line = s;
    if r.bottom - r.top > 24. && measure_text(ui.dw, s, 13., WEIGHT_NORMAL).0 > width {
        let mut split = s.len();
        while let Some(space) = s[..split].rfind(' ') {
            split = space;
            if measure_text(ui.dw, &s[..space], 13., WEIGHT_NORMAL).0 <= width {
                break;
            }
        }
        if split < s.len() {
            ui.label(
                &s[..split],
                rect_f(r.left, r.top, width, 18.),
                13.,
                ui.pal.text_secondary,
            );
            line = &s[split + 1..];
        }
    }
    let y = if line.len() != s.len() {
        r.top + 18.
    } else {
        r.top
    };
    draw_ellipsized_text(
        ui.rt,
        ui.dw,
        line,
        rect_f(r.left, y, width, 19.),
        13.,
        WEIGHT_NORMAL,
        ui.pal.text_secondary,
    );
}

impl Gallery {
    pub(super) fn reveal_result(&self, c: &mut mica_core::window::Context<Self>, index: usize) {
        let grid = Directory::new(self.layout(c.width).content(c.width), self.list_mode);
        let r = grid.rect(index);
        let bottom = (TOOLBAR + r.bottom + 12. - (c.height - super::shell::TOP)).max(0.);
        c.scroll = c.scroll.min(TOOLBAR + r.top - 12.).max(bottom);
    }
    fn home(&self, env: &Env) -> View<'_> {
        let p = env.pal;
        let compact = env.content_width() < 635.;
        let subtitle = if compact {
            format!("{} controls with Rust examples", SAMPLES.len())
        } else {
            format!(
                "Explore {} interactive controls with Rust examples.",
                SAMPLES.len()
            )
        };

        let selected = match self.library.shelf {
            Shelf::Featured => Action::Featured,
            Shelf::Recent => Action::HomeTab(false),
            Shelf::Favorites => Action::HomeTab(true),
        };
        let contents = View::stack(
            2.,
            [
                View::visual(move |s, r| {
                    label(
                        s,
                        "Mica Gallery",
                        r,
                        if compact { 29. } else { 34. },
                        s.pal.text_primary,
                    )
                })
                .sized(0., 50.),
                widget::caption(subtitle, 14., p.text_secondary).sized(0., 24.),
                button("Browse all controls")
                    .accent()
                    .on_click(Action::Link(Page::All))
                    .sized(150., 34.)
                    .align(Align::Start, Align::Stretch)
                    .inset([0., 19., 0., 0.]),
            ],
        )
        .inset([env.padding, 26., env.padding, 0.]);
        let banner = View::overlay([self.banner.view(env), contents]).sized(0., BANNER);
        let tabs = widget::selector_bar(
            "Library",
            [
                ("Featured", Action::Featured),
                ("Recent", Action::HomeTab(false)),
                ("Favorites", Action::HomeTab(true)),
            ],
            selected,
        );
        let tools = View::row(
            18.,
            [
                (Track::flex(1.), tabs),
                (Track::fixed(76.), self.view_selector()),
            ],
        )
        .sized(0., 40.)
        .inset([env.padding, 6., env.padding, 18.]);
        View::stack(0., [banner, tools]).inset([env.left - env.padding, 0., 0., 0.])
    }

    pub(super) fn heading<'a>(&self, env: &Env) -> View<'a> {
        let title = catalog::title(self.page);
        let Page::Details(i) = self.page else {
            return View::visual(move |s, r| label(s, title, r, 28., s.pal.text_primary))
                .inset([0., 10., 0., 4.])
                .sized(0., HEADING);
        };
        let family = SAMPLES[i].family;
        let name = catalog::family_title(family);
        let size = if env.content_width() < 585. { 19. } else { 24. };
        let width = label_width(name, size, WEIGHT_SEMIBOLD) + 2.;
        let link = View::interactive(
            Action::Link(Page::Group(family)),
            name,
            Kind::Link,
            move |s, r, hover, down| {
                let ink = lerp_color(
                    s.pal.text_secondary,
                    s.pal.text_primary,
                    if down { 0.3 } else { hover },
                );
                label(s, name, r, size, ink);
            },
        );
        let chevron = View::visual(|s, r| {
            draw_fluent_icon(s.rt, s.dw, "\u{E76C}", r, 14., s.pal.text_secondary)
        });
        let saved = self.library.favorites.contains(&i);
        let star = icon_button(
            if saved { "\u{E735}" } else { "\u{E734}" },
            if saved {
                "Remove from favorites"
            } else {
                "Add to favorites"
            },
            Action::Star(i),
            Kind::ToggleButton(saved),
        );
        let title = View::visual(move |s, r| label(s, title, r, size, s.pal.text_primary));
        View::row(
            4.,
            [
                (Track::fixed(width), link),
                (Track::fixed(24.), chevron),
                (Track::flex(1.), title),
                (Track::fixed(36.), star.align(Align::Stretch, Align::Center)),
            ],
        )
        .inset([0., 14., 0., 10.])
        .sized(0., HEADING)
    }

    fn view_selector<'a>(&self) -> View<'a> {
        widget::icon_selector(
            "View",
            [
                ("Grid view", "\u{ECA5}", Action::ListMode(false)),
                ("List view", "\u{EA37}", Action::ListMode(true)),
            ],
            Action::ListMode(self.list_mode),
        )
        .sized(76., 32.)
        .align(Align::Stretch, Align::Center)
    }

    fn toolbar<'a>(&self, env: &Env) -> View<'a> {
        let width = label_width(catalog::title(self.page), 28., WEIGHT_SEMIBOLD);
        let title = if width + 184. < env.content_width() {
            let n = self.results.len();
            let count = if n == 1 {
                "1 control".to_owned()
            } else {
                format!("{n} controls")
            };
            View::row(
                16.,
                [
                    (Track::fixed(width + 2.), self.heading(env)),
                    (
                        Track::flex(1.),
                        widget::caption(count, 13., env.pal.text_secondary)
                            .inset([0., 14., 0., 0.]),
                    ),
                ],
            )
        } else {
            self.heading(env)
        };
        View::row(
            8.,
            [
                (Track::flex(1.), title),
                (
                    Track::fixed(76.),
                    self.view_selector().inset([0., 6., 0., 0.]),
                ),
            ],
        )
        .inset([env.left, 0., env.padding, TOOLBAR - HEADING])
        .sized(0., TOOLBAR)
    }

    pub(super) fn directory(&self, env: &Env) -> View<'_> {
        let home = self.page == Page::Home;
        let header = if home {
            self.home(env)
        } else {
            self.toolbar(env)
        };
        let results = if self.results.is_empty() {
            let (icon, hint) = match (home, self.library.shelf) {
                (true, Shelf::Favorites) => (
                    "\u{E734}",
                    "Select the star on a control page to save it here.",
                ),
                (true, Shelf::Recent) => ("\u{E81C}", "Open a control to see it here."),
                _ => ("\u{E721}", "No matches. Try a control name or category."),
            };

            View::stack(
                4.,
                [
                    View::visual(move |s, r| {
                        draw_fluent_icon(s.rt, s.dw, icon, r, 28., s.pal.text_secondary)
                    })
                    .sized(0., 40.),
                    widget::centered(hint, 14., env.pal.text_secondary).sized(0., 30.),
                ],
            )
            .inset([0., 12., 0., 0.])
        } else {
            let list = self.list_mode;
            Directory::cards(
                list,
                self.results.iter().enumerate().map(|(position, &index)| {
                    let sample = &SAMPLES[index];
                    let selected = self.cursor == Some(position);
                    let saved = self.library.favorites.contains(&index);
                    // A card remains a single UIA and keyboard target even when clipped.
                    View::interactive(
                        Action::Open(index),
                        sample.title,
                        Kind::Button,
                        move |ui, r, over, down| {
                            let p = ui.pal;
                            let ink = if selected || (p.high_contrast && over > 0.) {
                                p.accent
                            } else {
                                p.surface_border
                            };
                            let base = if p.high_contrast {
                                p.window_bg
                            } else if p.is_dark {
                                rgb(0x323235)
                            } else {
                                rgb(0xffffff)
                            };
                            let fill = if p.high_contrast {
                                base
                            } else {
                                lerp_color(base, p.accent, if down { 0.10 } else { 0.035 * over })
                            };
                            let x = r.left;
                            let y = r.top;
                            let w = r.right - r.left;
                            let height = r.bottom - r.top;
                            fill_rounded_rect(ui.rt, r, 8., fill);
                            if list {
                                draw_fluent_icon(
                                    ui.rt,
                                    ui.dw,
                                    sample.icon,
                                    rect_f(x + 12., y, 32., height),
                                    18.,
                                    p.accent,
                                );
                                label(
                                    ui,
                                    sample.title,
                                    rect_f(x + 56., y, 156., height),
                                    14.,
                                    p.text_primary,
                                );
                                description(
                                    ui,
                                    sample.description,
                                    rect_f(x + 216., y + 18., w - 264., 19.),
                                );
                            } else {
                                preview::paint(ui, r, sample.kind, over, down);
                                label(
                                    ui,
                                    sample.title,
                                    rect_f(x + 16., y + 81., w - 54., 23.),
                                    15.,
                                    p.text_primary,
                                );
                                description(
                                    ui,
                                    sample.description,
                                    rect_f(x + 16., y + 105., w - 32., height - 115.),
                                );
                            }
                            if saved {
                                draw_fluent_icon(
                                    ui.rt,
                                    ui.dw,
                                    "\u{E735}",
                                    rect_f(
                                        r.right - 35.,
                                        y + if list { 18. } else { 83. },
                                        20.,
                                        20.,
                                    ),
                                    14.,
                                    p.accent,
                                );
                            }
                            stroke_rounded_rect(ui.rt, r, 8., if selected { 2. } else { 1. }, ink);
                        },
                    )
                }),
            )
        };
        View::stack(
            0.,
            [header, results.inset([env.left, 0., env.padding, 20.])],
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn measured_rows_cover_the_last_item_at_every_breakpoint() {
        for width in [486., 628., 688., 900., 1260., 2400.] {
            for list in [false, true] {
                let grid = Directory::new(width, list);
                for count in 1..=64 {
                    let last = grid.rect(count - 1);
                    let rows = Directory::cards(list, (0..count).map(|_| View::empty()));
                    assert!((rows.height_for(width) - last.bottom).abs() < 0.01);
                    assert!(last.right <= width + 0.01);
                    if count > grid.cols {
                        assert!(last.top > grid.rect(count - 1 - grid.cols).bottom);
                    }
                }
            }
        }
    }
}
