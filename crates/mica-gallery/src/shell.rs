//! Window caption and adaptive navigation pane.
use super::{
    Action, Env, Page, View,
    catalog::{self, FAMILIES},
    samples::SAMPLES,
};
use mica_fluent::{draw::*, rgb, search::SearchBox, uia::Kind, widget};

pub(super) const TOP: f32 = 48.;
const PANE: f32 = 238.;

#[derive(Clone, Copy)]
pub(super) struct Layout {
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

pub(super) fn search_bounds(width: f32) -> (f32, f32) {
    let w = (width - 448.).clamp(210., 352.);
    (((width - w) * 0.5).max(235.), w)
}

pub(super) fn icon_button<'a>(
    at: (f32, f32),
    icon: &'static str,
    label: &'static str,
    action: Action,
    kind: Kind,
) -> View<'a> {
    let area = rect_f(at.0, at.1, 36., 32.);
    if kind == Kind::DisabledButton {
        return View::canvas(move |s, r| {
            draw_fluent_icon(s.rt, s.dw, icon, r, 16., s.pal.text_disabled);
        })
        .passive(action, label, kind)
        .at(area);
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
    .at(area)
}

fn row<'a>(
    page: Page,
    icon: &'static str,
    selected: bool,
    pane: f32,
    y: f32,
    pitch: f32,
) -> View<'a> {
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
                        p.nav_selected_bg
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
            draw_fluent_icon(s.rt, s.dw, icon, rect_f(14., y, 24., pitch), 16., ink);
            if pane > 60. {
                s.label(title, rect_f(49., y, pane - 55., pitch), 14., ink);
            }
        },
    )
    .at(rect_f(5., y + 2., pane - 10., pitch - 4.));
    if selected {
        let mark = widget::navigation_indicator().at(rect_f(6., y + pitch / 2. - 8., 3., 16.));
        View::overlay([item, mark])
    } else {
        item
    }
}

fn section<'a>(pane: f32, y: f32, title: &'static str) -> View<'a> {
    View::canvas(move |s, r| {
        if pane > 60. {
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
            fill_rect(s.rt, rect_f(12., y + 16., 28., 1.), s.pal.control_border);
        }
    })
    .at(rect_f(17., y + 3., pane - 25., 31.))
}

pub(super) fn chrome<'a>(
    env: &Env,
    layout: Layout,
    page: Page,
    search: &'a SearchBox,
    can_back: bool,
) -> View<'a> {
    let back = icon_button(
        (4., 8.),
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
        (44., 8.),
        "\u{E700}",
        "Navigation pane",
        Action::Pane,
        Kind::Toggle(layout.expanded()),
    );
    let logo = View::canvas(|s, r| {
        let p = s.pal;
        let (bg, fg) = if p.high_contrast {
            (p.accent, p.accent_text)
        } else {
            (rgb(0x0878d5), rgb(0xffffff))
        };
        fill_rounded_rect(s.rt, r, 4., bg);
        draw_fluent_icon(s.rt, s.dw, "\u{E943}", r, 13., fg);
    })
    .at(rect_f(96., 15., 18., 18.));
    let title =
        widget::caption("Mica Gallery", 12., env.pal.text_primary).at(rect_f(126., 0., 108., TOP));
    let (x, w) = search_bounds(env.width);
    let search = widget::search_box(
        Action::Search,
        Action::ClearSearch,
        "Search controls and samples…",
        search,
    )
    .at(rect_f(x, 8., w, 32.));
    let pane = layout.pane;
    let pitch = ((env.height - TOP - 164.) / 10.).clamp(30., 40.);
    let selected = if let Page::Details(i) = page {
        Page::Group(SAMPLES[i].family)
    } else {
        page
    };
    let mut y = TOP + 3.;
    let mut links = Vec::new();
    let link = |y: &mut f32, page, icon| {
        let item = row(page, icon, page == selected, pane, *y, pitch);
        *y += pitch;
        item
    };
    links.push(link(&mut y, Page::Home, "\u{E80F}"));
    links.push(link(&mut y, Page::All, "\u{E71D}"));
    links.push(section(pane, y, "Control categories"));
    y += 34.;
    for (family, _, glyph) in FAMILIES {
        links.push(link(&mut y, Page::Group(family), glyph));
    }
    links.push(section(pane, y, "Examples"));
    y += 34.;
    for (page, glyph) in [
        (Page::Basics, "\u{E8A5}"),
        (Page::Picker, "\u{E790}"),
        (Page::More, "\u{E74C}"),
    ] {
        links.push(link(&mut y, page, glyph));
    }
    links.push(
        View::canvas(|s, r| fill_rect(s.rt, r, s.pal.control_border)).at(rect_f(
            12.,
            env.height - 91.,
            pane - 24.,
            1.,
        )),
    );
    links.push(row(
        Page::Performance,
        "\u{E9D9}",
        page == Page::Performance,
        pane,
        env.height - 86.,
        40.,
    ));
    links.push(row(
        Page::Settings,
        "\u{E713}",
        page == Page::Settings,
        pane,
        env.height - 46.,
        40.,
    ));
    View::overlay([
        back,
        menu,
        logo,
        title,
        search,
        View::overlay(links).selection_group(true),
    ])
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
