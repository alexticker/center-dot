//! Selection, feedback and collection demos.
use super::{Collection, Command, Components, ITEM_COUNT, LIST_TOP, NOTICES, PITCH, grid_view};
use crate::{Action::Extra, Env, View};
use fluent_ui::{
    collections::TreeItem,
    draw::{draw_fluent_card, draw_fluent_icon, rect_f},
    feedback::{Badge, InfoBar, Progress},
    layout::Track,
    navigation::Tab,
};

const TITLES: [&str; 3] = ["Workspace", "Documents", "Photos"];

fn card<'a>(body: View<'a>, height: f32) -> View<'a> {
    View::overlay([
        View::canvas(|s, r| draw_fluent_card(s.rt, r, 0., false, s.pal)),
        body,
    ])
    .sized(0., height)
}

impl Components {
    pub(crate) fn show(&self, env: &Env, scroll: f32) -> View<'_> {
        let panels = View::stack(
            0.,
            [
                self.selection(),
                View::section_title("Status").inset([0., 8., 0., 2.]),
                self.status(env),
                View::section_title("Collections").inset([0., 10., 0., 4.]),
                self.collections(env),
                self.tree(env).inset([0., 16., 0., 0.]),
            ],
        );
        View::overlay([
            panels.at(rect_f(env.left, 64., env.card_width(), LIST_TOP - 64.)),
            self.items(env, scroll),
        ])
        .inset([0., 0., 0., 16.])
    }

    fn selection(&self) -> View<'_> {
        let all = (self.parts[0] == self.parts[1]).then_some(self.parts[0]);
        let choices = View::row(
            0.,
            [
                (
                    Track::flex(1.),
                    View::checkbox("Select all", Extra(Command::All), all),
                ),
                (
                    Track::flex(1.),
                    View::checkbox("Documents", Extra(Command::Part(0)), self.parts[0]),
                ),
                (
                    Track::flex(1.),
                    View::checkbox("Photos", Extra(Command::Part(1)), self.parts[1]),
                ),
            ],
        );
        card(choices.inset([16., 10., 16., 10.]), 52.)
    }

    fn status(&self, env: &Env) -> View<'_> {
        let severities = View::row(
            0.,
            std::array::from_fn::<_, { NOTICES.len() }, _>(|index| {
                (
                    Track::flex(1.),
                    View::radio(
                        NOTICES[index].0,
                        Extra(Command::Severity(index)),
                        index == self.severity,
                    ),
                )
            }),
        )
        .selection_group(false);
        let notice = if self.dismissed {
            View::hyperlink("Show message", Extra(Command::Restore)).inset([0., 6., 0., 30.])
        } else {
            let (title, severity, message) = NOTICES[self.severity];
            View::info_bar(InfoBar {
                id: Extra(Command::Notice),
                title,
                severity,
                message,
                dismiss: Some((Extra(Command::Close), "Dismiss message")),
            })
        };
        let (progress, caption) = match self.busy {
            Some(start) => (Progress::Busy(start), "Working…".to_owned()),
            _ => (
                Progress::Percent(self.progress),
                format!("{}%", self.progress),
            ),
        };
        let indicator = View::stack(
            4.,
            [
                View::caption(caption, 14., env.pal.text_primary),
                View::progress_bar("Progress", Extra(Command::Bar), progress),
            ],
        );
        let controls = View::row(
            16.,
            [
                (
                    Track::fixed(36.),
                    View::progress_ring("Ring", Extra(Command::Ring), progress)
                        .inset([0., 2., 0., 2.]),
                ),
                (Track::flex(1.), indicator),
                (
                    Track::fixed(96.),
                    View::checkbox("Busy", Extra(Command::Busy), self.busy.is_some())
                        .inset([0., 4., 0., 4.]),
                ),
                (
                    Track::fixed(80.),
                    View::button("+10%", Extra(Command::Next), false).inset([0., 4., 0., 4.]),
                ),
            ],
        );
        View::stack(
            8.,
            [
                card(severities.inset([16., 10., 16., 10.]), 52.),
                notice,
                card(controls.inset([16., 16., 16., 16.]), 72.).inset([0., 4., 0., 0.]),
            ],
        )
    }

    fn collections(&self, env: &Env) -> View<'_> {
        let tabs = std::array::from_fn::<_, 3, _>(|i| Tab {
            id: Extra(Command::Tab(i)),
            title: TITLES[i],
            close: None,
        });
        let mut path = vec![(TITLES[0], Extra(Command::Crumb(0)))];
        if self.folder > 0 {
            path.push((TITLES[self.folder], Extra(Command::Crumb(self.folder))));
        }
        let tag = if let Some(active) = self.chip {
            View::chip(
                Tab {
                    title: "Favorites",
                    id: Extra(Command::Chip),
                    close: Some((Extra(Command::RemoveChip), "Remove Favorites")),
                },
                active,
            )
            .inset([2., 1., 4., 1.])
        } else {
            View::hyperlink("Restore tag", Extra(Command::Chip))
        };
        let choices = [1, 2, 3, 4, 5].map(|i| Extra(Command::Rate(i)));
        let rating = View::row(
            8.,
            [
                (Track::fixed(130.), tag),
                (Track::flex(1.), View::empty()),
                (
                    Track::fixed(160.),
                    View::rating("Rating", self.rating, choices),
                ),
                (
                    Track::fixed(42.),
                    View::caption(format!("{} / 5", self.rating), 14., env.pal.text_secondary),
                ),
            ],
        );
        let content = View::stack(
            6.,
            [
                View::tab_strip(tabs, Extra(Command::Tab(self.folder))),
                View::breadcrumb(path, ("Home", Extra(Command::Overflow))),
                rating.inset([0., 7., 0., 0.]),
            ],
        );
        card(content.inset([12., 12., 12., 12.]), 144.)
    }

    fn tree(&self, env: &Env) -> View<'_> {
        let x = env.left;
        let w = env.card_width();
        let count = if self.expanded { TITLES.len() } else { 1 };
        let rows = TITLES
            .iter()
            .take(count)
            .enumerate()
            .map(move |(i, title)| {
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
        let grid_link = View::hyperlink(
            if self.collection == Collection::Grid {
                "Hide grid"
            } else {
                "Show grid"
            },
            Extra(Command::OpenGrid),
        )
        .at(rect_f(x + 206., 708., 100., 32.));
        let list_link = View::hyperlink(
            if self.collection == Collection::List {
                "Hide virtual list"
            } else {
                "Show virtual list"
            },
            Extra(Command::OpenList),
        )
        .at(rect_f(x + 8., 708., 144., 32.));
        // The open collection's link precedes its first item in tab order.
        let links = if self.collection == Collection::List {
            [grid_link, list_link]
        } else {
            [list_link, grid_link]
        };
        card(
            View::overlay([
                View::tree_view("workspace", "Workspace folders", rows),
                View::overlay(links),
                View::info_badge(
                    "Items",
                    Extra(Command::Count),
                    Badge::Count(ITEM_COUNT as u32),
                )
                .at(rect_f(x + 167., 714., 20., 20.)),
                View::caption(
                    format!("Selected item {}", self.selected + 1),
                    14.,
                    env.pal.text_secondary,
                )
                .at(rect_f(env.right() - 160., 708., 152., 32.)),
            ]),
            174.,
        )
    }

    fn items(&self, env: &Env, scroll: f32) -> View<'_> {
        let x = env.left;
        let w = env.card_width();
        let selected = self.selected;
        match self.collection {
            Collection::Grid => View::virtual_grid(grid_view(x, w), scroll, move |index| {
                View::grid_tile(
                    format!("Item {:04}", index + 1),
                    Extra(Command::Tile(index)),
                    index == selected,
                    move |s, slot, ink| {
                        let glyphs = ["\u{E8A5}", "\u{E91B}", "\u{E8B7}", "\u{E734}", "\u{E8BD}"];
                        draw_fluent_icon(s.rt, s.dw, glyphs[index % glyphs.len()], slot, 24., ink);
                    },
                )
            }),
            Collection::List => View::virtual_list(ITEM_COUNT, PITCH, scroll, move |index| {
                View::list_row(
                    format!("Item {:04}", index + 1),
                    Extra(Command::Row(index)),
                    selected == index,
                )
            })
            .at(rect_f(x, LIST_TOP, w, ITEM_COUNT as f32 * PITCH)),
            Collection::Closed => View::empty(),
        }
    }
}
