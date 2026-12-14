//! Window caption and adaptive navigation pane.
use crate::{
    Action, Env, Page, View,
    catalog::{self, FAMILIES},
    samples::SAMPLES,
};
use mica_core::{draw::*, layout::Align, layout::Track, rgb, text::SearchBox, uia::Kind};
use mica_fluent::{draw::*, widget};

pub(crate) const TOP: f32 = 48.;
const PANE: f32 = 238.;

#[derive(Clone, Copy)]
pub(crate) struct Layout {
    pub pane: f32,
    pub pad: f32,
}
impl Layout {
    pub fn new(width: f32, open: Option<bool>) -> Self {
        Self {
            pane: if open.unwrap_or(width >= 942.) {
                PANE
            } else {
                52.
            },
            pad: if width >= 1030. { 32. } else { 20. },
        }
    }
    pub fn content(self, width: f32) -> f32 {
        width - self.pane - self.pad * 2.
    }
    pub fn expanded(self) -> bool {
        self.pane > 60.
    }
}

pub(crate) fn search_bounds(width: f32) -> (f32, f32) {
    let w = (width - 448.).clamp(210., 352.);
    (((width - w) * 0.5).max(235.), w)
}

pub(crate) fn icon_button<'a>(
    icon: &'static str,
    label: &'static str,
    action: Action,
    kind: Kind,
) -> View<'a> {
    if kind == Kind::DisabledButton {
        return View::visual(move |s, r| {
            draw_fluent_icon(s.rt, s.dw, icon, r, 16., s.pal.text_disabled);
        })
        .passive(action, label, kind)
        .sized(36., 32.);
    }
    let active = kind == Kind::ToggleButton(true);
    View::interactive(action, label, kind, move |s, r, over, down| {
        if down || over > 0. {
            let mut ink = s.pal.subtle_hover;
            ink.a *= if down { 1. } else { over };
            fill_rounded_rect(s.rt, r, 4., ink);
        }
        let fg = if active {
            s.pal.accent
        } else {
            s.pal.text_primary
        };
        draw_fluent_icon(s.rt, s.dw, icon, r, 16., fg);
    })
    .sized(36., 32.)
}

fn row<'a>(page: Page, icon: &'static str, selected: bool, pitch: f32) -> View<'a> {
    let title = catalog::title(page);
    let item = View::interactive(
        Action::Page(page),
        title,
        Kind::Choice(selected),
        move |s, area, over, down| {
            let p = s.pal;
            if selected || over > 0. || down {
                let mut color = if selected {
                    if p.high_contrast {
                        p.accent
                    } else {
                        p.selected_bg
                    }
                } else {
                    p.subtle_hover
                };
                if !selected && !down {
                    color.a *= over;
                }
                fill_rounded_rect(s.rt, area, 5., color);
            }
            let ink = if selected && p.high_contrast {
                p.accent_text
            } else {
                p.text_primary
            };
            draw_fluent_icon(
                s.rt,
                s.dw,
                icon,
                rect_f(area.left + 9., area.top, 24., area.bottom - area.top),
                16.,
                ink,
            );
            if area.right - area.left > 50. {
                s.label(
                    title,
                    rect_f(
                        area.left + 44.,
                        area.top,
                        area.right - area.left - 45.,
                        area.bottom - area.top,
                    ),
                    14.,
                    ink,
                );
            }
        },
    );
    let link = if selected {
        let mark = widget::navigation_indicator()
            .sized(3., 16.)
            .align(Align::Start, Align::Center)
            .inset([1., 0., 0., 0.]);
        View::overlay([item, mark])
    } else {
        item
    };
    link.inset([5., 2., 5., 2.]).sized(0., pitch)
}

fn section<'a>(title: &'static str) -> View<'a> {
    View::visual(move |s, r| {
        if r.right - r.left > 35. {
            draw_text(
                s.rt,
                s.dw,
                title,
                r,
                13.,
                WEIGHT_SEMIBOLD,
                s.pal.text_secondary,
                ALIGN_LEFT,
            );
        } else {
            fill_rect(
                s.rt,
                rect_f(r.left - 5., r.top + 13., 28., 1.),
                s.pal.control_border,
            );
        }
    })
    .inset([17., 3., 8., 0.])
    .sized(0., 34.)
}

pub(crate) fn chrome<'a>(
    env: &Env,
    layout: Layout,
    page: Page,
    search: &'a SearchBox,
    can_back: bool,
) -> View<'a> {
    let back = icon_button(
        "\u{E72B}",
        "Back",
        Action::Back,
        if can_back {
            Kind::Button
        } else {
            Kind::DisabledButton
        },
    );
    let menu = icon_button(
        "\u{E700}",
        "Navigation pane",
        Action::Pane,
        Kind::Toggle(layout.expanded()),
    );
    let logo = View::visual(|s, r| {
        let p = s.pal;
        let (bg, fg) = if p.high_contrast {
            (p.accent, p.accent_text)
        } else {
            (rgb(0x0878d5), rgb(0xffffff))
        };
        fill_rounded_rect(s.rt, r, 4., bg);
        draw_fluent_icon(s.rt, s.dw, "\u{E943}", r, 13., fg);
    })
    .inset([16., 15., 12., 15.]);
    let title = widget::caption("Mica Gallery", 12., env.pal.text_primary);
    let (x, w) = search_bounds(env.width);
    let search = widget::search_box(
        Action::Search,
        Action::ClearSearch,
        "Search controls and samples…",
        search,
    )
    .inset([0., 8., 0., 8.]);
    let caption = View::row(
        0.,
        [
            (Track::fixed(40.), back.inset([4., 8., 0., 8.])),
            (Track::fixed(40.), menu.inset([4., 8., 0., 8.])),
            (Track::fixed(46.), logo),
            (Track::fixed(x - 126.), title),
            (Track::fixed(w), search),
        ],
    );
    let pitch = ((env.height - TOP - 164.) / 10.).clamp(30., 40.);
    let selected = if let Page::Details(i) = page {
        Page::Group(SAMPLES[i].family)
    } else {
        page
    };
    let link = |page, icon| row(page, icon, page == selected, pitch);
    let mut links = vec![
        link(Page::Home, "\u{E80F}"),
        link(Page::All, "\u{E71D}"),
        section("Control categories"),
    ];
    links.extend(FAMILIES.map(|(family, _, glyph)| link(Page::Group(family), glyph)));
    links.extend([
        section("Examples"),
        link(Page::Basics, "\u{E8A5}"),
        link(Page::Picker, "\u{E790}"),
        link(Page::More, "\u{E74C}"),
    ]);
    let separator =
        View::visual(|s, r| fill_rect(s.rt, r, s.pal.control_border)).inset([12., 0., 12., 4.]);
    let sidebar = View::column(
        0.,
        [
            (
                Track::flex(1.),
                View::stack(0., links).inset([0., 3., 0., 0.]),
            ),
            (Track::fixed(5.), separator),
            (
                Track::fixed(40.),
                row(
                    Page::Performance,
                    "\u{E9D9}",
                    page == Page::Performance,
                    40.,
                ),
            ),
            (
                Track::fixed(40.),
                row(Page::Settings, "\u{E713}", page == Page::Settings, 40.),
            ),
        ],
    )
    .selection_group(true)
    .inset([0., 0., 0., 6.])
    .sized(layout.pane, 0.)
    .align(Align::Start, Align::Stretch);
    View::column(
        0.,
        [(Track::fixed(TOP), caption), (Track::flex(1.), sidebar)],
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn title_search_and_content_fit_on_small_displays() {
        for width in [780., 840., 940., 1220., 2000.] {
            let (x, w) = search_bounds(width);
            assert!(x >= 232. && x + w <= width - 150.);
            assert!(Layout::new(width, Some(true)).content(width) >= 470.);
        }
    }
}
