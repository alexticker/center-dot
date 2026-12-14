//! Live instances of the controls. Values and actions are local to the current page.
use super::{
    Action::Demo as Act,
    Command::{self, *},
    Demo, Env, Example, Kind, PERCENT, View,
};
use mica_core::{
    Surface, draw::fill_rect, element::Rect, layout::Align, layout::Constraints, layout::Size,
    layout::Track, prelude::IntoElement, prelude::bind, prelude::column, reactive::Signal,
    rendering::Interaction, rendering::Retained,
};
use mica_fluent::{
    CommandItem as Item, SettingsCard, ToggleLabels, collections::TreeItem, draw::draw_fluent_icon,
    feedback::Badge, feedback::InfoBar, feedback::Progress, feedback::Severity, navigation::Tab,
    picker::Channel, prelude::button, prelude::checkbox, prelude::slider, prelude::toggle_switch,
    widget,
};

const LABELS: ToggleLabels<'static> = ToggleLabels {
    on: "On",
    off: "Off",
};
const FOLDERS: [&str; 3] = ["Documents", "Music", "Pictures"];

fn result<'a>(env: &Env, title: &'static str, value: &str) -> View<'a> {
    View::stack(
        2.,
        [
            widget::caption(title, 12., env.pal.text_secondary).sized(0., 18.),
            widget::caption(value.to_owned(), 14., env.pal.text_primary)
                .passive(Act(Result), format!("{title}: {value}"), Kind::Label)
                .sized(0., 24.),
        ],
    )
}

// The sample can shrink independently. The output column keeps the same
// width across all pages, including previews updated through signals.
fn split<'a>(body: View<'a>, summary: View<'a>) -> View<'a> {
    View::row(
        0.,
        [
            (Track::flex(1.), body.inset([0., 0., 24., 0.])),
            (
                Track::fixed(1.),
                View::visual(|s, r| fill_rect(s.rt, r, s.pal.surface_border)),
            ),
            (
                Track::fixed(164.),
                summary
                    .align(Align::Stretch, Align::Center)
                    .inset([19., 0., 7., 0.]),
            ),
        ],
    )
}

fn compact<'a>(control: View<'a>, width: f32, summary: View<'a>) -> View<'a> {
    split(
        control.sized(width, 32.).align(Align::Start, Align::Center),
        summary,
    )
    .sized(0., 96.)
}

fn buttons(clicks: Signal<u32>) -> View<'static> {
    let buttons = View::row(
        8.,
        [
            (
                Track::fixed(104.),
                button("Add").accent().on_click(Act(Add)),
            ),
            (Track::fixed(104.), button("Reset").on_click(Act(Reset))),
        ],
    )
    .inset([0., 32., 0., 32.]);
    with_summary(buttons, "Button clicks", 96., move || {
        clicks.get().to_string()
    })
}

fn checkboxes(parts: Signal<[bool; 2]>) -> View<'static> {
    let all = parts.clone();
    let parent = checkbox("Select all")
        .checked(bind("all", move || {
            let [a, b] = all.get();
            (a == b).then_some(a)
        }))
        .on_change(Act(Toggle))
        .inset([0., 0., 10., 0.]);
    let option = |i, name: &'static str| {
        let selected = parts.clone();
        checkbox(name)
            .checked(bind(name, move || selected.get()[i]))
            .on_change(Act(Part(i)))
            .inset([24., 0., 0., 0.])
    };
    let choices = View::column(
        0.,
        [
            (Track::fixed(32.), parent),
            (Track::fixed(32.), option(0, "Music")),
            (Track::fixed(32.), option(1, "Photos")),
        ],
    )
    .inset([0., 24., 0., 24.]);
    let body = View::row(
        0.,
        [
            (Track::fixed(190.), choices),
            (Track::flex(1.), View::empty()),
        ],
    );
    with_summary(body, "Selected", 144., move || {
        let count = parts.get().into_iter().filter(|v| *v).count();
        format!("{count} of 2")
    })
}

/// A read-only result has a fixed one-line slot. Replaying its value also
/// updates its accessible name without rebuilding the command controls.
#[derive(Clone, PartialEq)]
struct Reading {
    title: &'static str,
    value: String,
}

impl Retained for Reading {
    type Visual = ();
    fn measure(&self, _: Constraints) -> Size {
        Size::new(138., 24.)
    }
    fn describe(&self) -> (String, Kind) {
        (format!("{}: {}", self.title, self.value), Kind::Label)
    }
    fn project(&self, _: &mut dyn Interaction) {}
    fn paint(&self, _: &(), s: Surface<'_>, area: Rect) {
        s.label(&self.value, area, 14., s.pal.text_primary);
    }
}

fn with_summary(
    body: View<'static>,
    title: &'static str,
    height: f32,
    mut value: impl FnMut() -> String + 'static,
) -> View<'static> {
    let summary = View::column(
        2.,
        [
            (
                Track::fixed(18.),
                View::visual(move |s, r| s.label(title, r, 12., s.pal.text_secondary)),
            ),
            (
                Track::fixed(24.),
                View::bound(title, Act(Result), move || Reading {
                    title,
                    value: value(),
                }),
            ),
        ],
    );
    split(body, summary.sized(0., 44.)).sized(0., height)
}

impl Demo {
    pub(super) fn preview(&mut self, env: &Env, kind: Example) -> View<'_> {
        use Example::*;
        let text = env.pal.text_primary;
        let selected = Act(Choice(self.selected));
        match kind {
            ItemsRepeater | AutoSuggestBox | TextBox | TeachingTip => {
                self.advanced.preview(env, kind)
            }
            ToggleButton => split(
                column()
                    .gap(12.)
                    .child(
                        widget::command_toggle(
                            Item::new("Pin", Act(Toggle))
                                .icon("\u{E718}")
                                .enabled(!self.dismissed),
                            self.checked,
                        )
                        .inset([0., 0., 68., 0.]),
                    )
                    .child(
                        checkbox("Disable button")
                            .checked(self.dismissed)
                            .on_change(Act(Dismiss)),
                    )
                    .into_element()
                    .sized(188., 76.)
                    .align(Align::Start, Align::Center),
                result(
                    env,
                    "Status",
                    if self.checked { "Pinned" } else { "Unpinned" },
                ),
            )
            .sized(0., 128.),
            DropDownButton => {
                let items = [
                    Item::new("Name", Act(Choice(0))),
                    Item::new("Date modified", Act(Choice(1))),
                    Item::new("Size", Act(Choice(2))),
                    Item::new("Relevance", Act(Choice(3))).enabled(false),
                ];
                compact(
                    widget::drop_down_button(
                        Item::new("Sort by", Act(Menu)).icon("\u{E8CB}"),
                        items,
                    ),
                    144.,
                    result(env, "Sort by", items[self.selected].label),
                )
            }
            SplitButton => {
                let choices = [
                    Item::new("Accent", Act(Choice(0))),
                    Item::new("Success", Act(Choice(1))),
                    Item::new("Warning", Act(Choice(2))),
                ];
                let label = ["Apply accent", "Apply success", "Apply warning"][self.selected];
                let name = self.applied.map_or("None", |i| choices[i].label);
                let control = widget::split_button(
                    Item::new(label, Act(Add)).icon("\u{E790}"),
                    Item::new("Choose color", Act(Menu)),
                    choices,
                );
                let mut children = vec![result(env, "Applied color", name)];
                if let Some(i) = self.applied {
                    children.push(
                        View::visual(move |s, r| {
                            draw_fluent_icon(
                                s.rt,
                                s.dw,
                                "\u{EA3B}",
                                r,
                                16.,
                                [s.pal.accent, s.pal.success, s.pal.caution][i],
                            )
                        })
                        .sized(24., 24.)
                        .align(Align::End, Align::End)
                        .inset([0., 0., 13., 0.]),
                    );
                }
                compact(control, 176., View::overlay(children))
            }
            CommandBar => {
                let commands = [
                    Item::new("New", Act(Choice(0))).icon("\u{E710}"),
                    Item::new("Open", Act(Choice(1))).icon("\u{E8E5}"),
                    Item::new("Save", Act(Choice(2))).icon("\u{E74E}"),
                    Item::new("Print", Act(Choice(3))).icon("\u{E749}"),
                    Item::new("Share", Act(Choice(4))).icon("\u{E72D}"),
                    Item::new("Details", Act(Choice(5))).icon("\u{E946}"),
                ];
                let label = self
                    .applied
                    .and_then(|i| commands.get(i))
                    .map_or("None", |item| item.label);
                let [new, open, save, print, share, details] = commands;
                split(
                    widget::command_bar(
                        "File",
                        [new, open, save, print],
                        Item::new("More commands", Act(Menu)),
                        [share, details],
                    )
                    .sized(316., 56.)
                    .align(Align::Start, Align::Center),
                    result(env, "Last command", label),
                )
                .sized(0., 112.)
            }
            Button => {
                let clicks = self.clicks.get_or_insert_with(|| env.runtime.signal(0));
                buttons(clicks.clone()).key("button-example")
            }
            CheckBox => {
                let selection = self
                    .check_selection
                    .get_or_insert_with(|| env.runtime.signal(self.parts));
                checkboxes(selection.clone()).key("checkbox-example")
            }
            RadioButtons => {
                let labels = ["Email", "Text message", "Push"];
                split(
                    column()
                        .children(labels.into_iter().enumerate().map(|(i, title)| {
                            widget::radio(title, Act(Choice(i)), self.selected == i)
                        }))
                        .into_element()
                        .sized(196., 96.)
                        .align(Align::Start, Align::Center),
                    result(env, "Delivery", labels[self.selected]),
                )
                .sized(0., 144.)
            }
            ToggleSwitch => compact(
                View::row(
                    16.,
                    [
                        (
                            Track::fixed(114.),
                            widget::caption("Notifications", 14., text),
                        ),
                        (
                            Track::fixed(82.),
                            toggle_switch()
                                .name("Notifications")
                                .labels(LABELS)
                                .checked(self.checked)
                                .on_change(Act(Toggle)),
                        ),
                    ],
                ),
                212.,
                result(
                    env,
                    "Status",
                    if self.checked { "Enabled" } else { "Disabled" },
                ),
            ),
            ComboBox => {
                let sizes = [
                    ("Small", Act(Choice(0))),
                    ("Medium", Act(Choice(1))),
                    ("Large", Act(Choice(2))),
                ];
                let size = [12., 16., 22.][self.selected];
                View::row(
                    0.,
                    [
                        (
                            Track::flex(1.),
                            widget::combo_box("Text size", Act(Menu), sizes, selected)
                                .sized(164., 32.)
                                .align(Align::Start, Align::Center),
                        ),
                        (
                            Track::fixed(142.),
                            widget::caption("Sample", size, text).passive(
                                Act(Result),
                                format!("Sample, {size}"),
                                Kind::Label,
                            ),
                        ),
                    ],
                )
                .sized(0., 96.)
            }
            Example::Slider => split(
                slider()
                    .name("Volume")
                    .range(PERCENT.0, PERCENT.1)
                    .value(self.value)
                    .on_change(Act(Command::Slider))
                    .inset([3., 29., 0., 29.]),
                result(env, "Volume", &format!("{}%", self.value)),
            )
            .sized(0., 96.),
            NumberBox => compact(
                widget::number_box(mica_fluent::number::NumberBox {
                    name: "Zoom",
                    action: Act(Field),
                    bounds: PERCENT,
                    value: self.value,
                    unit: "%",
                    edit: self.edit.as_ref(),
                }),
                96.,
                result(env, "Zoom", &format!("{}%", self.value)),
            ),
            RatingControl => compact(
                widget::rating(
                    "Rating",
                    self.selected + 1,
                    [0, 1, 2, 3, 4].map(|i| Act(Choice(i))),
                ),
                160.,
                result(env, "Rating", &format!("{} of 5", self.selected + 1)),
            ),
            HyperlinkButton => {
                let link = widget::hyperlink(
                    if self.checked {
                        "Hide details"
                    } else {
                        "Show details"
                    },
                    Act(Toggle),
                );
                let details = if self.checked {
                    let text_value = "Last updated yesterday";
                    widget::caption(text_value, 14., text).passive(
                        Act(Result),
                        text_value,
                        Kind::Label,
                    )
                } else {
                    View::empty()
                };
                View::row(
                    16.,
                    [(Track::fixed(128.), link), (Track::flex(1.), details)],
                )
                .inset([0., 32., 24., 32.])
                .sized(0., 96.)
            }
            SearchBox => self.search(env),
            ColorSpectrum => self.color_controls(env),
            ListView | GridView | TreeView => self.collection(env, kind),
            TabView => {
                let names = ["Overview", "Activity", "Members"];
                let tabs = std::array::from_fn::<_, 3, _>(|i| Tab {
                    title: names[i],
                    id: Act(Choice(i)),
                    close: None,
                });
                let label = [
                    "Project summary",
                    "Three changes this week",
                    "Four active members",
                ][self.selected];
                View::stack(
                    14.,
                    [
                        widget::tab_strip(tabs, selected).sized(0., 32.),
                        widget::caption(label, 14., text)
                            .passive(Act(Result), label, Kind::Label)
                            .sized(0., 32.)
                            .inset([12., 0., 12., 0.]),
                    ],
                )
                .inset([0., 22., 24., 28.])
            }
            BreadcrumbBar => {
                const PATH: [(&str, super::Action); 3] = [
                    ("Home", Act(Choice(0))),
                    ("Photos", Act(Choice(1))),
                    ("Trips", Act(Choice(2))),
                ];
                let crumbs = widget::breadcrumb(&PATH[..=self.selected], PATH[0]);
                let restore = if self.selected < 2 {
                    button("Restore").on_click(Act(Choice(2)))
                } else {
                    View::empty()
                };
                View::row(
                    14.,
                    [(Track::flex(1.), crumbs), (Track::fixed(102.), restore)],
                )
                .inset([0., 32., 24., 32.])
                .sized(0., 96.)
            }
            Chip => compact(
                if self.dismissed {
                    widget::hyperlink("Restore filter", Act(Dismiss))
                } else {
                    widget::chip(
                        Tab {
                            title: "Favorites",
                            id: Act(Toggle),
                            close: Some((Act(Dismiss), "Remove filter")),
                        },
                        self.checked,
                    )
                },
                if self.dismissed { 140. } else { 132. },
                result(
                    env,
                    "Showing",
                    if !self.dismissed && self.checked {
                        "Favorites"
                    } else {
                        "All items"
                    },
                ),
            ),
            InfoBar => self.notice(),
            InfoBadge => {
                let mail = View::overlay([
                    View::visual(move |s, r| {
                        draw_fluent_icon(s.rt, s.dw, "\u{E715}", r, 24., s.pal.text_primary)
                    })
                    .inset([0., 6., 8., 0.]),
                    widget::info_badge("Unread", Act(Indicator), Badge::Count(self.count))
                        .sized(20., 20.)
                        .align(Align::End, Align::Start),
                ])
                .sized(48., 38.)
                .align(Align::Start, Align::Center);
                let actions = View::row(
                    8.,
                    [
                        (
                            Track::fixed(104.),
                            button("Add one").accent().on_click(Act(Add)),
                        ),
                        (
                            Track::fixed(120.),
                            button("Mark all read").on_click(Act(Reset)),
                        ),
                    ],
                )
                .sized(232., 32.)
                .align(Align::End, Align::Center);
                View::row(0., [(Track::flex(1.), mail), (Track::fixed(232.), actions)])
                    .inset([0., 0., 24., 0.])
                    .sized(0., 96.)
            }
            ProgressBar | ProgressRing => self.progress(env, kind),
            SettingsCard | SettingsExpander => self.settings(kind),
            Segmented => {
                let views = [
                    ("Day", Act(Choice(0))),
                    ("Week", Act(Choice(1))),
                    ("Month", Act(Choice(2))),
                ];
                compact(
                    widget::segments(views, selected),
                    236.,
                    result(env, "Calendar view", views[self.selected].0),
                )
            }
        }
    }

    fn search(&self, env: &Env) -> View<'_> {
        let filter = self.query.text().trim().to_lowercase();
        let mut rows = Vec::new();
        for (i, folder) in FOLDERS.into_iter().enumerate() {
            if folder.to_lowercase().contains(&filter) {
                rows.push(
                    widget::caption(folder, 14., env.pal.text_primary)
                        .passive(Act(Match(i)), folder, Kind::Label)
                        .sized(0., 32.),
                );
            }
        }
        let matches = format!("{} of {}", rows.len(), FOLDERS.len());
        if rows.is_empty() {
            rows.push(
                widget::caption("No matching folders", 14., env.pal.text_secondary).sized(0., 32.),
            );
        }
        split(
            View::stack(
                14.,
                [
                    widget::search_box(Act(Query), Act(ClearQuery), "Find a folder", &self.query)
                        .sized(0., 32.),
                    column()
                        .gap(2.)
                        .children(rows)
                        .into_element()
                        .inset([8., 0., 8., 0.]),
                ],
            )
            .inset([0., 24., 0., 24.]),
            result(env, "Matches", &matches),
        )
        .sized(0., 196.)
    }

    fn color_controls(&mut self, env: &Env) -> View<'_> {
        let hex = format!("#{:06X}", self.color.argb() & 0xffffff);
        let hue = self.color.channel(Channel::Hue);
        let sample = View::row(
            12.,
            [
                (Track::fixed(44.), widget::color_preview(self.color)),
                (
                    Track::flex(1.),
                    widget::caption(hex.clone(), 14., env.pal.text_primary).passive(
                        Act(Result),
                        hex,
                        Kind::Label,
                    ),
                ),
            ],
        )
        .sized(0., 44.);
        let controls = View::stack(
            0.,
            [
                sample.inset([0., 6., 0., 22.]),
                widget::caption(format!("Hue  {hue}°"), 14., env.pal.text_secondary).sized(0., 28.),
                slider()
                    .name("Hue")
                    .range(0, 359)
                    .value(hue)
                    .on_change(Act(Hue))
                    .sized(0., 38.)
                    .inset([3., 3., 3., 0.]),
            ],
        );
        View::row(
            22.,
            [
                (
                    Track::flex(1.),
                    widget::color_spectrum(Act(Color), "Color", self.color, &mut self.spectrum),
                ),
                (Track::fixed(190.), controls),
            ],
        )
        .sized(0., 152.)
        .inset([0., 24., 24., 24.])
    }

    fn collection<'a>(&self, env: &Env, kind: Example) -> View<'a> {
        if kind == Example::GridView {
            use mica_core::{layout::Grid, layout::GridCell};
            let grid = Grid::new([Track::flex(1.); 3], [Track::fixed(88.); 2]).gap(8., 8.);
            let items = [
                ("Documents", "\u{E8A5}"),
                ("Music", "\u{E8D6}"),
                ("Pictures", "\u{E91B}"),
                ("Downloads", "\u{E896}"),
                ("Videos", "\u{E714}"),
                ("Desktop", "\u{E7F4}"),
            ]
            .into_iter()
            .enumerate()
            .map(|(i, (label, icon))| {
                let tile = widget::grid_tile(
                    label,
                    Act(Choice(i)),
                    i == self.selected,
                    move |s, slot, ink| draw_fluent_icon(s.rt, s.dw, icon, slot, 24., ink),
                );
                (GridCell::new(i / 3, i % 3), tile)
            });
            return View::grid(grid, items).inset([0., 20., 24., 20.]);
        }
        let labels = if kind == Example::TreeView {
            ["Library", "Music", "Pictures"]
        } else {
            FOLDERS
        };
        let content = if kind == Example::TreeView {
            let count = if self.expanded { labels.len() } else { 1 };
            let (selected, expanded) = (self.selected, self.expanded);
            let rows = labels
                .into_iter()
                .take(count)
                .enumerate()
                .map(move |(i, name)| TreeItem {
                    name,
                    depth: usize::from(i > 0),
                    selected: selected == i,
                    id: Act(Choice(i)),
                    expand: (i == 0).then_some((Act(Expand), expanded)),
                });
            widget::tree("library", "Library folders", rows)
        } else {
            let rows = labels.into_iter().enumerate().map(|(i, label)| {
                widget::list_row(label, Act(Choice(i)), i == self.selected).sized(0., 34.)
            });
            column().gap(2.).children(rows).into_element()
        };
        split(
            content.inset([0., 22., 0., 22.]),
            result(env, "Selected folder", labels[self.selected]),
        )
        .sized(0., 152.)
    }

    fn notice<'a>(&self) -> View<'a> {
        let notices = [
            (
                "Info",
                Severity::Info,
                "Changes will sync when you reconnect.",
            ),
            ("Success", Severity::Success, "Changes saved."),
            ("Caution", Severity::Caution, "Your storage is nearly full."),
            ("Error", Severity::Error, "Could not save changes."),
        ];
        let choices = std::array::from_fn::<_, 4, _>(|i| {
            (
                Track::flex(1.),
                widget::radio(notices[i].0, Act(Choice(i)), i == self.selected),
            )
        });
        let banner = if self.dismissed {
            widget::hyperlink("Show message", Act(Dismiss))
                .sized(138., 32.)
                .align(Align::Start, Align::Center)
        } else {
            let (title, severity, message) = notices[self.selected];
            widget::info_bar(InfoBar {
                id: Act(Indicator),
                severity,
                title,
                message,
                dismiss: Some((Act(Dismiss), "Dismiss message")),
            })
        };
        View::stack(
            16.,
            [View::row(0., choices).sized(0., 32.), banner.sized(0., 68.)],
        )
        .inset([0., 24., 24., 24.])
    }

    fn progress<'a>(&self, env: &Env, kind: Example) -> View<'a> {
        let progress = self
            .busy
            .map_or(Progress::Percent(self.value as u8), Progress::Busy);
        let status = match self.busy {
            Some(_) => "Working…".to_owned(),
            None => format!("{}%", self.value),
        };
        let status = widget::caption(status, 14., env.pal.text_primary);
        let display = if kind == Example::ProgressRing {
            View::row(
                16.,
                [
                    (
                        Track::fixed(44.),
                        widget::progress_ring("Transfer", Act(Indicator), progress),
                    ),
                    (Track::flex(1.), status),
                ],
            )
            .sized(0., 44.)
        } else {
            View::row(
                12.,
                [
                    (
                        Track::flex(1.),
                        widget::progress_bar("Transfer", Act(Indicator), progress)
                            .inset([0., 8., 0., 8.]),
                    ),
                    (Track::fixed(82.), status),
                ],
            )
            .sized(0., 28.)
        };
        let indeterminate = checkbox("Indeterminate")
            .checked(self.busy.is_some())
            .on_change(Act(Busy));
        let slider = if self.busy.is_none() {
            slider()
                .name("Progress")
                .range(PERCENT.0, PERCENT.1)
                .value(self.value)
                .on_change(Act(Command::Slider))
                .inset([3., 0., 3., 0.])
        } else {
            View::empty()
        };
        let options = View::row(
            16.,
            [
                (Track::fixed(156.), indeterminate.inset([0., 3., 0., 3.])),
                (Track::flex(1.), slider),
            ],
        )
        .sized(0., 38.);
        View::stack(21., [display, options]).inset([0., 20., 24., 21.])
    }

    fn settings<'a>(&self, kind: Example) -> View<'a> {
        let row = SettingsCard::new("\u{EA8F}", "Alerts");
        let contents = if kind == Example::SettingsCard {
            widget::toggle_row(
                row.description("Show desktop notifications")
                    .toggle(Act(Toggle), self.checked),
                LABELS,
            )
        } else {
            let rows = ["Sound", "Desktop banners"]
                .into_iter()
                .enumerate()
                .map(|(i, name)| {
                    widget::toggle_row(
                        SettingsCard::new("", name)
                            .compact()
                            .toggle(Act(Part(i)), self.parts[i]),
                        LABELS,
                    )
                });
            widget::settings_expander(
                row,
                Act(Expand),
                self.expanded,
                column().gap(1.).children(rows).into_element(),
            )
        };
        contents.inset([0., 24., 24., 24.])
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use mica_core::{draw::rect_f, testing::TestApp};

    #[test]
    fn checkbox_selection_updates_the_parent_and_count_without_relayout() {
        let mut demo = Demo::default();
        let page = super::super::SAMPLES
            .iter()
            .position(|s| s.kind == Example::CheckBox)
            .unwrap();
        demo.select_page(page);
        let mut app = TestApp::with_model(
            446.,
            144.,
            demo,
            |demo, env| {
                let parts = demo
                    .check_selection
                    .get_or_insert_with(|| env.runtime.signal(demo.parts))
                    .clone();
                checkboxes(parts)
            },
            |_, _| false,
        );
        assert_eq!(
            app.runtime().get(0).unwrap().area,
            rect_f(0., 24., 180., 32.)
        );
        assert_eq!(
            app.runtime().get(1).unwrap().area,
            rect_f(24., 56., 166., 32.)
        );
        let nodes = app.semantics(|a| format!("{a:?}"));
        assert_eq!(nodes[0].kind(), &Kind::Mixed);
        assert_eq!(nodes[3].name(), "Selected: 1 of 2");
        let controls = [0, 1, 2].map(|i| app.node_at(i).unwrap());
        assert_eq!(app.click(14., 38.), Some(Act(Toggle)));
        app.model.activate(Toggle);
        let nodes = app.semantics(|a| format!("{a:?}"));
        assert!(nodes[..3].iter().all(|n| n.kind() == &Kind::Toggle(true)));
        assert_eq!(nodes[3].name(), "Selected: 2 of 2");
        assert_eq!(app.click(35., 104.), Some(Act(Part(1))));
        app.model.activate(Part(1));
        let nodes = app.semantics(|a| format!("{a:?}"));
        assert_eq!(nodes[0].kind(), &Kind::Mixed);
        assert_eq!(nodes[3].name(), "Selected: 1 of 2");
        assert_eq!(controls, [0, 1, 2].map(|i| app.node_at(i).unwrap()));
        assert!(app.last_damage().area() < 446 * 144);
    }

    #[test]
    fn button_commands_preserve_geometry_and_update_the_result_in_place() {
        let mut app = TestApp::with_model(
            446.,
            96.,
            Demo::default(),
            |demo, env| {
                buttons(
                    demo.clicks
                        .get_or_insert_with(|| env.runtime.signal(0))
                        .clone(),
                )
            },
            |_, _| false,
        );
        assert_eq!(
            app.runtime().get(0).unwrap().area,
            rect_f(0., 32., 104., 32.)
        );
        assert_eq!(
            app.runtime().get(1).unwrap().area,
            rect_f(112., 32., 104., 32.)
        );
        let before = app.node_at(2);
        assert_eq!(
            app.semantics(|_| String::new())[2].name(),
            "Button clicks: 0"
        );
        app.model.activate(Add);
        assert_eq!(
            app.semantics(|_| String::new())[2].name(),
            "Button clicks: 1"
        );
        assert!(app.last_damage().area() < 446 * 96);
        app.model.activate(Reset);
        assert_eq!(
            app.semantics(|_| String::new())[2].name(),
            "Button clicks: 0"
        );
        assert_eq!(before, app.node_at(2));
    }
}
