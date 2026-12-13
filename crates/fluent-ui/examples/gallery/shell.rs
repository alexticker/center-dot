//! Window caption and adaptive navigation pane.
use super::{
    Action, Gallery, Page, View,
    catalog::{self, FAMILIES},
    samples::SAMPLES,
};
use fluent_ui::{draw::*, motion::Track, rgb, uia::Kind};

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

pub(super) fn icon_button(
    ui: &mut View<'_>,
    at: (f32, f32),
    icon: &str,
    label: &str,
    a: Action,
    kind: Kind,
) {
    let r = rect_f(at.0, at.1, 36., 32.);
    let p = ui.pal;
    let disabled = kind == Kind::DisabledButton;
    let active = kind == Kind::ToggleButton(true);
    if disabled {
        ui.input.passive(r, a, || (label.to_string(), kind));
    } else {
        let (over, down) = ui.input.register(r, a, || (label.to_string(), kind));
        if down || over > 0. {
            let mut ink = p.subtle_hover;
            ink.a *= if down { 1. } else { over };
            fill_rounded_rect(ui.rt, r, 4., ink);
        }
    }
    let fg = if disabled {
        p.text_disabled
    } else if active {
        p.accent
    } else {
        p.text_primary
    };
    draw_fluent_icon(ui.rt, ui.dw, icon, r, 16., fg);
}

fn row(ui: &mut View<'_>, page: Page, icon: &str, selected: bool, pane: f32, y: f32, pitch: f32) {
    let area = rect_f(5., y + 2., pane - 10., pitch - 4.);
    let title = catalog::title(page);
    let (over, down) = ui.input.register(area, Action::Page(page), || {
        (title.to_owned(), Kind::Choice(selected))
    });
    if !selected && !ui.input.needs_paint(area) {
        return;
    }
    let p = ui.pal;
    if selected || over > 0. || down {
        let mut color = if selected {
            p.nav_selected_bg
        } else {
            p.subtle_hover
        };
        if selected && p.high_contrast {
            color = p.accent;
        }
        if !selected && !down {
            color.a *= over;
        }
        fill_rounded_rect(ui.rt, area, 5., color);
    }
    let ink = if selected && p.high_contrast {
        p.accent_text
    } else {
        p.text_primary
    };
    draw_fluent_icon(ui.rt, ui.dw, icon, rect_f(14., y, 24., pitch), 16., ink);
    if pane > 60. {
        ui.label(title, rect_f(49., y, pane - 55., pitch), 14., ink);
    }
    if selected {
        let v = y + pitch / 2.;
        let top = ui.input.motion.sample(Track::Top, v - 8.);
        let bottom = ui.input.motion.sample(Track::Bottom, v + 8.);
        fill_rounded_rect(
            ui.rt,
            rect_f(6., top, 3., (bottom - top).max(3.)),
            1.5,
            if p.high_contrast { ink } else { p.accent },
        );
    }
}

impl Gallery {
    pub(super) fn chrome(&self, ui: &mut View<'_>, layout: Layout) {
        let p = ui.pal;
        icon_button(
            ui,
            (4., 8.),
            "\u{E72B}",
            "Back",
            Action::Back,
            if self.history.is_empty() {
                Kind::DisabledButton
            } else {
                Kind::Button
            },
        );
        icon_button(
            ui,
            (44., 8.),
            "\u{E700}",
            "Navigation pane",
            Action::Pane,
            Kind::Toggle(layout.expanded()),
        );
        let blue = if p.high_contrast {
            p.accent
        } else {
            rgb(0x0878d5)
        };
        fill_rounded_rect(ui.rt, rect_f(96., 15., 18., 18.), 4., blue);
        draw_fluent_icon(
            ui.rt,
            ui.dw,
            "\u{E943}",
            rect_f(96., 15., 18., 18.),
            13.,
            if p.high_contrast {
                p.accent_text
            } else {
                rgb(0xffffff)
            },
        );
        ui.label(
            "Fluent UI Gallery",
            rect_f(126., 0., 108., TOP),
            12.,
            p.text_primary,
        );
        let (x, w) = search_bounds(ui.width);
        ui.search_box(
            rect_f(x, 8., w, 32.),
            Action::Search,
            Action::ClearSearch,
            "Search controls and samples…",
            &self.search,
        );
        let pane = layout.pane;
        let pitch = ((ui.height - TOP - 164.) / 10.).clamp(30., 40.);
        let mut y = TOP + 3.;
        let selected = if let Page::Details(i) = self.page {
            Page::Group(SAMPLES[i].family)
        } else {
            self.page
        };
        let link = |ui: &mut View<'_>, y: &mut f32, page, icon| {
            row(ui, page, icon, page == selected, pane, *y, pitch);
            *y += pitch;
        };
        let section = |ui: &View<'_>, y: &mut f32, title: &str| {
            if layout.expanded() {
                draw_text(
                    ui.rt,
                    ui.dw,
                    title,
                    rect_f(17., *y + 3., pane - 25., 31.),
                    13.,
                    WEIGHT_SEMIBOLD,
                    p.text_secondary,
                    ALIGN_LEFT,
                );
            } else {
                fill_rect(ui.rt, rect_f(12., *y + 16., 28., 1.), p.control_border);
            }
            *y += 34.;
        };
        ui.selection_group(true, |ui| {
            link(ui, &mut y, Page::Home, "\u{E80F}");
            link(ui, &mut y, Page::All, "\u{E71D}");
            section(ui, &mut y, "Control categories");
            for (family, _, glyph) in FAMILIES {
                link(ui, &mut y, Page::Group(family), glyph);
            }
            section(ui, &mut y, "Examples");
            for (page, glyph) in [
                (Page::Basics, "\u{E8A5}"),
                (Page::Picker, "\u{E790}"),
                (Page::More, "\u{E74C}"),
            ] {
                link(ui, &mut y, page, glyph);
            }
            fill_rect(
                ui.rt,
                rect_f(12., ui.height - 91., pane - 24., 1.),
                p.control_border,
            );
            row(
                ui,
                Page::Performance,
                "\u{E9D9}",
                self.page == Page::Performance,
                pane,
                ui.height - 86.,
                40.,
            );
            row(
                ui,
                Page::Settings,
                "\u{E713}",
                self.page == Page::Settings,
                pane,
                ui.height - 46.,
                40.,
            );
        });
    }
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
