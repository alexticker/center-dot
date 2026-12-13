//! Selection, feedback and collection demos.
use super::{Collection, Command, Components, ITEM_COUNT, LIST_TOP, NOTICES, PITCH, grid_view};
use crate::{Action::Extra, View};
use fluent_ui::{
    collections::TreeItem,
    draw::{draw_fluent_card, draw_fluent_icon, rect_f},
    feedback::{Badge, InfoBar, Progress},
    navigation::Tab,
};

const TITLES: [&str; 3] = ["Workspace", "Documents", "Photos"];

fn card(ui: &View<'_>, y: f32, height: f32) {
    draw_fluent_card(
        ui.rt,
        rect_f(ui.left, y, ui.card_width(), height),
        0.,
        false,
        ui.pal,
    )
}

impl Components {
    pub(crate) fn show(&self, ui: &mut View<'_>, scroll: f32) {
        self.selection(ui);
        self.status(ui);
        self.collections(ui);
        self.tree(ui);
        self.items(ui, scroll);
    }

    fn selection(&self, ui: &mut View<'_>) {
        let x = ui.left;
        let w = ui.card_width();
        card(ui, 64., 52.);
        let part_width = (w - 32.) / 3.;
        let all = if self.parts[0] == self.parts[1] {
            Some(self.parts[0])
        } else {
            None
        };
        ui.checkbox_state(
            rect_f(x + 16., 74., part_width, 32.),
            "Select all",
            Extra(Command::All),
            all,
        );
        for (index, title) in ["Documents", "Photos"].iter().enumerate() {
            let left = x + 16. + (index + 1) as f32 * part_width;
            ui.checkbox(
                rect_f(left, 74., part_width, 32.),
                title,
                Extra(Command::Part(index)),
                self.parts[index],
            );
        }
    }
    fn status(&self, ui: &mut View<'_>) {
        let x = ui.left;
        let w = ui.card_width();
        let right = ui.right();
        ui.section_title(124., "Status");
        card(ui, 160., 52.);
        let radio_width = (w - 32.) / 4.;
        for (index, (title, _, _)) in NOTICES.iter().enumerate() {
            let left = x + 16. + index as f32 * radio_width;
            ui.radio(
                rect_f(left, 170., radio_width, 32.),
                title,
                Extra(Command::Severity(index)),
                index == self.severity,
            );
        }
        if self.dismissed {
            ui.hyperlink(
                rect_f(x, 226., 136., 32.),
                "Show message",
                Extra(Command::Restore),
            );
        } else {
            let (title, severity, message) = NOTICES[self.severity];
            ui.info_bar(
                rect_f(x, 220., w, 68.),
                InfoBar {
                    id: Extra(Command::Notice),
                    title,
                    severity,
                    message,
                    dismiss: Some((Extra(Command::Close), "Dismiss message")),
                },
            );
        }

        card(ui, 300., 72.);
        let progress = match self.busy {
            Some(start) => Progress::Busy(start),
            _ => Progress::Percent(self.progress),
        };
        ui.progress_ring(
            rect_f(x + 16., 318., 36., 36.),
            "Ring",
            Extra(Command::Ring),
            progress,
        );
        let caption = if self.busy.is_some() {
            "Working…".to_string()
        } else {
            format!("{}%", self.progress)
        };
        ui.label(
            &caption,
            rect_f(x + 68., 311., w - 300., 22.),
            14.,
            ui.pal.text_primary,
        );
        ui.progress_bar(
            rect_f(x + 68., 337., w - 300., 14.),
            "Progress",
            Extra(Command::Bar),
            progress,
        );
        ui.checkbox(
            rect_f(right - 208., 320., 108., 32.),
            "Busy",
            Extra(Command::Busy),
            self.busy.is_some(),
        );
        ui.button(
            rect_f(right - 96., 320., 80., 32.),
            "+10%",
            Extra(Command::Next),
            false,
        );
    }
    fn collections(&self, ui: &mut View<'_>) {
        let x = ui.left;
        let w = ui.card_width();
        let right = ui.right();
        ui.section_title(382., "Collections");
        card(ui, 420., 144.);

        let tabs = std::array::from_fn::<_, 3, _>(|i| Tab {
            id: Extra(Command::Tab(i)),
            title: TITLES[i],
            close: None,
        });
        ui.tab_strip(
            rect_f(x + 12., 432., w - 24., 32.),
            &tabs,
            Extra(Command::Tab(self.folder)),
        );
        let path = [
            (TITLES[0], Extra(Command::Crumb(0))),
            (TITLES[self.folder], Extra(Command::Crumb(self.folder))),
        ];
        ui.breadcrumb(
            rect_f(x + 12., 470., w - 24., 32.),
            &path[..if self.folder == 0 { 1 } else { 2 }],
            ("Home", Extra(Command::Overflow)),
        );
        if let Some(active) = self.chip {
            ui.chip(
                rect_f(x + 14., 516., 124., 30.),
                Tab {
                    title: "Favorites",
                    id: Extra(Command::Chip),
                    close: Some((Extra(Command::RemoveChip), "Remove Favorites")),
                },
                active,
            );
        } else {
            ui.hyperlink(
                rect_f(x + 12., 515., 130., 32.),
                "Restore tag",
                Extra(Command::Chip),
            );
        }
        let choices = [1, 2, 3, 4, 5].map(|i| Extra(Command::Rate(i)));
        ui.rating(
            rect_f(right - 222., 515., 160., 32.),
            "Rating",
            self.rating,
            &choices,
        );
        ui.label(
            &format!("{} / 5", self.rating),
            rect_f(right - 54., 515., 50., 32.),
            14.,
            ui.pal.text_secondary,
        );
    }
    fn tree(&self, ui: &mut View<'_>) {
        let x = ui.left;
        let w = ui.card_width();
        let right = ui.right();
        card(ui, 580., 174.);
        let count = if self.expanded { TITLES.len() } else { 1 };
        let rows = TITLES.iter().take(count).enumerate().map(|(i, title)| {
            (
                rect_f(x + 8., 587. + i as f32 * 36., w - 16., 34.),
                TreeItem {
                    name: title,
                    depth: usize::from(i > 0),
                    id: Extra(Command::Folder(i)),
                    selected: self.folder == i,
                    expand: (i == 0).then_some((Extra(Command::OpenFolder), self.expanded)),
                },
            )
        });
        ui.tree_view("workspace", "Workspace folders", rows);
        let grid_link = |ui: &mut View<'_>| {
            ui.hyperlink(
                rect_f(x + 206., 708., 100., 32.),
                if self.collection == Collection::Grid {
                    "Hide grid"
                } else {
                    "Show grid"
                },
                Extra(Command::OpenGrid),
            );
        };
        // The disclosure for the open collection precedes its first tile in tab order.
        if self.collection == Collection::List {
            grid_link(ui);
        }
        ui.hyperlink(
            rect_f(x + 8., 708., 144., 32.),
            if self.collection == Collection::List {
                "Hide virtual list"
            } else {
                "Show virtual list"
            },
            Extra(Command::OpenList),
        );
        if self.collection != Collection::List {
            grid_link(ui);
        }
        ui.info_badge(
            (x + 177., 724.),
            "Items",
            Extra(Command::Count),
            Badge::Count(ITEM_COUNT as u32),
        );
        ui.label(
            &format!("Selected item {}", self.selected + 1),
            rect_f(right - 160., 708., 152., 32.),
            14.,
            ui.pal.text_secondary,
        );
    }
    fn items(&self, ui: &mut View<'_>, scroll: f32) {
        let x = ui.left;
        let w = ui.card_width();
        if self.collection == Collection::Grid {
            ui.virtual_grid(grid_view(x, w), scroll, |ui, index, r| {
                ui.grid_tile(
                    r,
                    &format!("Item {:04}", index + 1),
                    Extra(Command::Tile(index)),
                    index == self.selected,
                    |ui, slot, ink| {
                        let glyphs = ["\u{E8A5}", "\u{E91B}", "\u{E8B7}", "\u{E734}", "\u{E8BD}"];
                        draw_fluent_icon(
                            ui.rt,
                            ui.dw,
                            glyphs[index % glyphs.len()],
                            slot,
                            24.,
                            ink,
                        );
                    },
                );
            });
        } else if self.collection == Collection::List {
            ui.virtual_list(
                rect_f(x, LIST_TOP, w, ITEM_COUNT as f32 * PITCH),
                ITEM_COUNT,
                PITCH,
                scroll,
                |ui, index, r| {
                    ui.list_row(
                        r,
                        &format!("Item {:04}", index + 1),
                        Extra(Command::Row(index)),
                        self.selected == index,
                    );
                },
            );
        }
    }
}
