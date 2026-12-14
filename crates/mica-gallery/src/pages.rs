//! Directory geometry is shared by card rendering, scrolling and keyboard search.
mod preview;
use super::{
    Action, Env, Gallery, Page, View,
    catalog::{self, Shelf},
    samples::SAMPLES,
    shell::icon_button,
};
use mica_fluent::{Surface, draw::*, prelude::button, rgb, uia::Kind, widget};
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
const TOOLBAR: f32 = BANNER + 6.;

#[derive(Clone, Copy)]
struct Directory {
    cols: usize,
    width: f32,
    top: f32,
    height: f32,
    gap: f32,
}
impl Directory {
    fn new(width: f32, home: bool, list: bool) -> Self {
        let cols = if list {
            1
        } else {
            ((width + GAP) / 242.).floor().clamp(1., 6.) as usize
        };
        let width = ((width + GAP) / cols as f32 - GAP).max(1.);
        Self {
            cols,
            width,
            top: if home { BANNER + 64. } else { 76. },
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
    fn rect(self, x: f32, i: usize) -> Rect {
        rect_f(
            x + (i % self.cols) as f32 * (self.width + GAP),
            self.top + (i / self.cols) as f32 * (self.height + self.gap),
            self.width,
            self.height,
        )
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
    fn directory_layout(&self, width: f32) -> Directory {
        Directory::new(width, self.page == Page::Home, self.list_mode)
    }
    pub(super) fn reveal_result(&self, c: &mut mica_fluent::window::Context<Self>, index: usize) {
        let grid = self.directory_layout(self.layout(c.width).content(c.width));
        let r = grid.rect(0., index);
        let bottom = (r.bottom + 12. - (c.height - super::shell::TOP)).max(0.);
        c.scroll = c.scroll.min(r.top - 12.).max(bottom);
    }
    fn home(&self, env: &Env) -> View<'_> {
        let x = env.left;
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
        View::overlay([
            self.banner.view(env, BANNER),
            View::canvas(move |s, r| {
                label(
                    s,
                    "Mica Gallery",
                    r,
                    if compact { 29. } else { 34. },
                    s.pal.text_primary,
                )
            })
            .at(rect_f(x, 26., 330., 50.)),
            widget::caption(subtitle, 14., p.text_secondary).at(rect_f(x, 78., 360., 24.)),
            button("Browse all controls")
                .accent()
                .on_click(Action::Link(Page::All))
                .at(rect_f(x, 123., 150., 34.)),
            widget::selector_bar(
                "Library",
                [
                    ("Featured", Action::Featured),
                    ("Recent", Action::HomeTab(false)),
                    ("Favorites", Action::HomeTab(true)),
                ],
                selected,
            )
            .at(rect_f(x, TOOLBAR, env.content_width() - 94., 40.)),
        ])
    }

    pub(super) fn heading<'a>(&self, env: &Env) -> View<'a> {
        let title = catalog::title(self.page);
        let x = env.left;
        let Page::Details(i) = self.page else {
            return View::canvas(move |s, r| label(s, title, r, 28., s.pal.text_primary))
                .at(rect_f(x, 10., env.content_width() - 48., 50.));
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
        )
        .at(rect_f(x, 14., width, 40.));
        let chevron = View::canvas(|s, r| {
            draw_fluent_icon(s.rt, s.dw, "\u{E76C}", r, 14., s.pal.text_secondary)
        })
        .at(rect_f(x + width + 4., 14., 24., 40.));
        let saved = self.library.favorites.contains(&i);
        let star = icon_button(
            (env.right() - 36., 18.),
            if saved { "\u{E735}" } else { "\u{E734}" },
            if saved {
                "Remove from favorites"
            } else {
                "Add to favorites"
            },
            Action::Star(i),
            Kind::ToggleButton(saved),
        );
        let x = x + width + 34.;
        let title = View::canvas(move |s, r| label(s, title, r, size, s.pal.text_primary))
            .at(rect_f(x, 14., env.right() - x - 40., 40.));
        View::overlay([link, chevron, star, title])
    }

    pub(super) fn directory(&self, env: &Env) -> View<'_> {
        let grid = self.directory_layout(env.content_width());
        let home = self.page == Page::Home;
        let mut children = Vec::with_capacity(3 + self.results.len());
        if home {
            children.push(self.home(env));
        } else {
            children.push(self.heading(env));
            let width = label_width(catalog::title(self.page), 28., WEIGHT_SEMIBOLD);
            if width + 184. < env.content_width() {
                let n = self.results.len();
                let count = if n == 1 {
                    "1 control".to_owned()
                } else {
                    format!("{n} controls")
                };
                children.push(
                    widget::caption(count, 13., env.pal.text_secondary).at(rect_f(
                        env.left + width + 16.,
                        24.,
                        100.,
                        30.,
                    )),
                );
            }
        }
        let list = self.list_mode;
        children.push(
            widget::icon_selector(
                "View",
                [
                    ("Grid view", "\u{ECA5}", Action::ListMode(false)),
                    ("List view", "\u{EA37}", Action::ListMode(true)),
                ],
                Action::ListMode(list),
            )
            .at(rect_f(
                env.right() - 76.,
                if home { TOOLBAR + 3. } else { 19. },
                76.,
                32.,
            )),
        );
        if self.results.is_empty() {
            let (icon, hint) = match (home, self.library.shelf) {
                (true, Shelf::Favorites) => (
                    "\u{E734}",
                    "Select the star on a control page to save it here.",
                ),
                (true, Shelf::Recent) => ("\u{E81C}", "Open a control to see it here."),
                _ => ("\u{E721}", "No matches. Try a control name or category."),
            };

            children.push(
                View::canvas(move |s, r| {
                    draw_fluent_icon(s.rt, s.dw, icon, r, 28., s.pal.text_secondary)
                })
                .at(rect_f(env.left, grid.top + 12., env.content_width(), 40.)),
            );
            children.push(
                widget::centered(hint, 14., env.pal.text_secondary).at(rect_f(
                    env.left,
                    grid.top + 56.,
                    env.content_width(),
                    30.,
                )),
            );
        }
        for (position, &index) in self.results.iter().enumerate() {
            let sample = &SAMPLES[index];
            let selected = self.cursor == Some(position);
            let saved = self.library.favorites.contains(&index);
            // A card remains a single UIA and keyboard target even when clipped.
            children.push(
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
                        let w = grid.width;
                        fill_rounded_rect(ui.rt, r, 8., fill);
                        if list {
                            draw_fluent_icon(
                                ui.rt,
                                ui.dw,
                                sample.icon,
                                rect_f(x + 12., y, 32., grid.height),
                                18.,
                                p.accent,
                            );
                            label(
                                ui,
                                sample.title,
                                rect_f(x + 56., y, 156., grid.height),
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
                                rect_f(x + 16., y + 105., w - 32., grid.height - 115.),
                            );
                        }
                        if saved {
                            draw_fluent_icon(
                                ui.rt,
                                ui.dw,
                                "\u{E735}",
                                rect_f(r.right - 35., y + if list { 18. } else { 83. }, 20., 20.),
                                14.,
                                p.accent,
                            );
                        }
                        stroke_rounded_rect(ui.rt, r, 8., if selected { 2. } else { 1. }, ink);
                    },
                )
                .at(grid.rect(env.left, position)),
            );
        }
        View::overlay(children).inset([0., 0., 0., 20.])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn measured_rows_cover_the_last_item_at_every_breakpoint() {
        for width in [486., 628., 688., 900., 1260., 2400.] {
            for home in [false, true] {
                for list in [false, true] {
                    let grid = Directory::new(width, home, list);
                    for count in 1..=64 {
                        let last = grid.rect(0., count - 1);
                        let rows =
                            View::overlay((0..count).map(|i| View::empty().at(grid.rect(0., i))));
                        assert!((rows.height_for(width) - last.bottom).abs() < 0.01);
                        assert!(last.right <= width + 0.01);
                        if count > grid.cols {
                            assert!(last.top > grid.rect(0., count - 1 - grid.cols).bottom);
                        }
                    }
                }
            }
        }
    }
}
