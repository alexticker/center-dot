//! Selection, feedback and collection demos.
use super::{Collection, Command, Components, GAP, ITEM_COUNT, NOTICES, PITCH, TILE};
use crate::{Action::Extra, Env, View};
use mica_core::{
    layout::Align, layout::Grid, layout::GridCell, layout::Track, prelude::IntoElement,
    prelude::column,
};
use mica_fluent::{
    collections::TreeItem, draw::draw_fluent_card, draw::draw_fluent_icon, feedback::Badge,
    feedback::InfoBar, feedback::Progress, navigation::Tab, prelude::button, prelude::checkbox,
    prelude::text, widget,
};

const TITLES: [&str; 3] = ["Workspace", "Documents", "Photos"];

fn card<'a>(body: View<'a>, height: f32) -> View<'a> {
    View::overlay([
        View::visual(|s, r| draw_fluent_card(s.rt, r, 0., false, s.pal)),
        body,
    ])
    .sized(0., height)
}

impl Components {
    pub(crate) fn show(&self, env: &Env, scroll: f32) -> View<'_> {
        let panels = column()
            .child(self.selection())
            .child(widget::section_title("Status").inset([0., 8., 0., 2.]))
            .child(self.status())
            .child(widget::section_title("Collections").inset([0., 10., 0., 4.]))
            .child(self.collections(env))
            .child(self.tree(env).inset([0., 16., 0., 0.]))
            .into_element();
        // Keyboard navigation uses exactly the slot assigned after the panels
        // above have measured, even when the workspace tree is collapsed.
        let items = self.items(scroll).scope(|items, ui, r| {
            self.viewport.set((r.top, r.right - r.left));
            items.present(ui, r);
        });
        View::stack(super::COLLECTION_GAP, [panels, items])
    }

    fn selection(&self) -> View<'_> {
        let all = (self.parts[0] == self.parts[1]).then_some(self.parts[0]);
        let choices = View::row(
            0.,
            [
                (
                    Track::flex(1.),
                    checkbox("Select all")
                        .checked(all)
                        .on_change(Extra(Command::All)),
                ),
                (
                    Track::flex(1.),
                    checkbox("Documents")
                        .checked(self.parts[0])
                        .on_change(Extra(Command::Part(0))),
                ),
                (
                    Track::flex(1.),
                    checkbox("Photos")
                        .checked(self.parts[1])
                        .on_change(Extra(Command::Part(1))),
                ),
            ],
        );
        card(choices.inset([16., 10., 16., 10.]), 52.)
    }

    fn status(&self) -> View<'_> {
        let severities = View::row(
            0.,
            std::array::from_fn::<_, { NOTICES.len() }, _>(|index| {
                (
                    Track::flex(1.),
                    widget::radio(
                        NOTICES[index].0,
                        Extra(Command::Severity(index)),
                        index == self.severity,
                    ),
                )
            }),
        )
        .selection_group(false);
        let notice = if self.dismissed {
            widget::hyperlink("Show message", Extra(Command::Restore)).inset([0., 6., 0., 30.])
        } else {
            let (title, severity, message) = NOTICES[self.severity];
            widget::info_bar(InfoBar {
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
        let indicator = column()
            .gap(4.)
            .child(text(caption).single_line())
            .child(widget::progress_bar(
                "Progress",
                Extra(Command::Bar),
                progress,
            ))
            .into_element();
        let controls = View::row(
            16.,
            [
                (
                    Track::fixed(36.),
                    widget::progress_ring("Ring", Extra(Command::Ring), progress)
                        .inset([0., 2., 0., 2.]),
                ),
                (Track::flex(1.), indicator),
                (
                    Track::fixed(96.),
                    checkbox("Busy")
                        .checked(self.busy.is_some())
                        .on_change(Extra(Command::Busy))
                        .inset([0., 4., 0., 4.]),
                ),
                (
                    Track::fixed(80.),
                    button("+10%")
                        .on_click(Extra(Command::Next))
                        .inset([0., 4., 0., 4.]),
                ),
            ],
        );
        column()
            .gap(8.)
            .child(card(severities.inset([16., 10., 16., 10.]), 52.))
            .child(notice)
            .child(card(controls.inset([16., 16., 16., 16.]), 72.).inset([0., 4., 0., 0.]))
            .into_element()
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
            widget::chip(
                Tab {
                    title: "Favorites",
                    id: Extra(Command::Chip),
                    close: Some((Extra(Command::RemoveChip), "Remove Favorites")),
                },
                active,
            )
            .inset([2., 1., 4., 1.])
        } else {
            widget::hyperlink("Restore tag", Extra(Command::Chip))
        };
        let choices = [1, 2, 3, 4, 5].map(|i| Extra(Command::Rate(i)));
        let rating = View::row(
            8.,
            [
                (Track::fixed(130.), tag),
                (Track::flex(1.), View::empty()),
                (
                    Track::fixed(160.),
                    widget::rating("Rating", self.rating, choices),
                ),
                (
                    Track::fixed(42.),
                    widget::caption(format!("{} / 5", self.rating), 14., env.pal.text_secondary),
                ),
            ],
        );
        let content = column()
            .gap(6.)
            .child(widget::tab_strip(tabs, Extra(Command::Tab(self.folder))))
            .child(widget::breadcrumb(path, ("Home", Extra(Command::Overflow))))
            .child(rating.inset([0., 7., 0., 0.]))
            .into_element();
        card(content.inset([12., 12., 12., 12.]), 144.)
    }

    fn tree(&self, env: &Env) -> View<'_> {
        let count = if self.expanded { TITLES.len() } else { 1 };
        let rows = TITLES
            .iter()
            .take(count)
            .enumerate()
            .map(move |(i, title)| TreeItem {
                name: title,
                depth: usize::from(i > 0),
                id: Extra(Command::Folder(i)),
                selected: self.folder == i,
                expand: (i == 0).then_some((Extra(Command::OpenFolder), self.expanded)),
            });
        let grid_link = widget::hyperlink(
            if self.collection == Collection::Grid {
                "Hide grid"
            } else {
                "Show grid"
            },
            Extra(Command::OpenGrid),
        );
        let list_link = widget::hyperlink(
            if self.collection == Collection::List {
                "Hide virtual list"
            } else {
                "Show virtual list"
            },
            Extra(Command::OpenList),
        );
        // The open collection's link precedes its first item in tab order.
        let mut links = [
            (GridCell::new(0, 0), list_link),
            (GridCell::new(0, 2), grid_link),
            (
                GridCell::new(0, 1),
                widget::info_badge(
                    "Items",
                    Extra(Command::Count),
                    Badge::Count(ITEM_COUNT as u32),
                )
                .sized(20., 20.)
                .align(Align::Center, Align::Center),
            ),
            (
                GridCell::new(0, 3),
                widget::caption(
                    format!("Selected item {}", self.selected + 1),
                    14.,
                    env.pal.text_secondary,
                )
                .sized(152., 32.)
                .align(Align::End, Align::Center),
            ),
        ];
        if self.collection == Collection::List {
            links.swap(0, 1);
        }
        let grid = Grid::new(
            [
                Track::fixed(144.),
                Track::fixed(48.),
                Track::fixed(100.),
                Track::flex(1.),
            ],
            [Track::fixed(32.)],
        );
        let controls = View::stack(
            12.,
            [
                widget::tree("workspace", "Workspace folders", rows),
                View::grid(grid, links),
            ],
        )
        .inset([8., 10., 8., 10.]);
        View::overlay([
            View::visual(|s, r| draw_fluent_card(s.rt, r, 0., false, s.pal)),
            controls,
        ])
    }

    fn items(&self, scroll: f32) -> View<'_> {
        let selected = self.selected;
        match self.collection {
            Collection::Grid => widget::virtual_grid(ITEM_COUNT, TILE, GAP, scroll, move |index| {
                widget::grid_tile(
                    format!("Item {:04}", index + 1),
                    Extra(Command::Tile(index)),
                    index == selected,
                    move |s, slot, ink| {
                        let glyphs = ["\u{E8A5}", "\u{E91B}", "\u{E8B7}", "\u{E734}", "\u{E8BD}"];
                        draw_fluent_icon(s.rt, s.dw, glyphs[index % glyphs.len()], slot, 24., ink);
                    },
                )
            }),
            Collection::List => widget::virtual_list(ITEM_COUNT, PITCH, scroll, move |index| {
                widget::list_row(
                    format!("Item {:04}", index + 1),
                    Extra(Command::Row(index)),
                    selected == index,
                )
            }),
            Collection::Closed => View::empty(),
        }
    }
}
