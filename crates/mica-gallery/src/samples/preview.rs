//! Live instances of the controls. Values and actions are local to the current page.
use super::{
    Action::Demo as Act,
    Command::{self, *},
    Demo, Env, Example, Kind, PERCENT, TOP, View,
};
use mica_fluent::{
    CommandItem as Item, SettingsCard, ToggleLabels,
    collections::TreeItem,
    draw::{draw_fluent_icon, fill_rect, rect_f},
    feedback::{Badge, InfoBar, Progress, Severity},
    layout::Track,
    navigation::Tab,
    picker::Channel,
    prelude::{IntoElement, bind, button, checkbox, column, slider, text, toggle_switch},
    reactive::Signal,
    widget,
};

const LABELS: ToggleLabels<'static> = ToggleLabels {
    on: "On",
    off: "Off",
};
const FOLDERS: [&str; 3] = ["Documents", "Music", "Pictures"];

fn result<'a>(env: &Env, height: f32, title: &'static str, value: &str) -> View<'a> {
    let x = env.right() - 165.;
    let top = TOP + (height - 44.) * 0.5;
    View::overlay([
        View::canvas(|s, r| fill_rect(s.rt, r, s.pal.surface_border))
            .at(rect_f(x, TOP, 1., height)),
        widget::caption(title, 12., env.pal.text_secondary).at(rect_f(x + 20., top, 138., 18.)),
        widget::caption(value.to_owned(), 14., env.pal.text_primary)
            .passive(Act(Result), format!("{title}: {value}"), Kind::Label)
            .at(rect_f(x + 20., top + 20., 138., 24.)),
    ])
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

fn with_summary(
    body: View<'static>,
    title: &'static str,
    height: f32,
    value: impl FnMut() -> String + 'static,
) -> View<'static> {
    let inset = (height - 44.) * 0.5;
    let summary = View::column(
        2.,
        [
            (
                Track::fixed(18.),
                View::canvas(move |s, r| s.label(title, r, 12., s.pal.text_secondary)),
            ),
            (
                Track::fixed(24.),
                View::observe(title, value, move |label| {
                    let name = format!("{title}: {label}");
                    text(label)
                        .single_line()
                        .into_element()
                        .passive(Act(Result), name, Kind::Label)
                }),
            ),
        ],
    )
    .inset([19., inset, 7., inset]);
    View::row(
        0.,
        [
            (Track::flex(1.), body),
            (
                Track::fixed(1.),
                View::canvas(|s, r| fill_rect(s.rt, r, s.pal.surface_border)),
            ),
            (Track::fixed(164.), summary),
        ],
    )
}

impl Demo {
    pub(super) fn preview(&mut self, env: &Env, kind: Example) -> View<'_> {
        use Example::*;
        let x = env.left + 24.;
        let w = env.content_width() - 48.;
        let mini = |width| rect_f(x, TOP + 32., width, 32.);
        let text = env.pal.text_primary;
        let selected = Act(Choice(self.selected));
        match kind {
            ItemsRepeater | AutoSuggestBox | TextBox | TeachingTip => {
                self.advanced.preview(env, kind)
            }
            ToggleButton => View::overlay([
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
                    .at(rect_f(x, TOP + 24., 188., 76.)),
                result(
                    env,
                    128.,
                    "Status",
                    if self.checked { "Pinned" } else { "Unpinned" },
                ),
            ]),
            DropDownButton => {
                let items = [
                    Item::new("Name", Act(Choice(0))),
                    Item::new("Date modified", Act(Choice(1))),
                    Item::new("Size", Act(Choice(2))),
                    Item::new("Relevance", Act(Choice(3))).enabled(false),
                ];
                View::overlay([
                    widget::drop_down_button(
                        Item::new("Sort by", Act(Menu)).icon("\u{E8CB}"),
                        items,
                    )
                    .at(mini(144.)),
                    result(env, 96., "Sort by", items[self.selected].label),
                ])
            }
            SplitButton => {
                let choices = [
                    Item::new("Accent", Act(Choice(0))),
                    Item::new("Success", Act(Choice(1))),
                    Item::new("Warning", Act(Choice(2))),
                ];
                let label = ["Apply accent", "Apply success", "Apply warning"][self.selected];
                let name = self.applied.map_or("None", |i| choices[i].label);
                let mut children = vec![
                    widget::split_button(
                        Item::new(label, Act(Add)).icon("\u{E790}"),
                        Item::new("Choose color", Act(Menu)),
                        choices,
                    )
                    .at(mini(176.)),
                    result(env, 96., "Applied color", name),
                ];
                if let Some(i) = self.applied {
                    children.push(
                        View::canvas(move |s, r| {
                            draw_fluent_icon(
                                s.rt,
                                s.dw,
                                "\u{EA3B}",
                                r,
                                16.,
                                [s.pal.accent, s.pal.success, s.pal.caution][i],
                            )
                        })
                        .at(rect_f(
                            env.right() - 44.,
                            TOP + 46.,
                            24.,
                            24.,
                        )),
                    );
                }
                View::overlay(children)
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
                let r = rect_f(x, TOP + 28., (env.right() - x - 189.).clamp(0., 316.), 56.);
                let label = self
                    .applied
                    .and_then(|i| commands.get(i))
                    .map_or("None", |item| item.label);
                let [new, open, save, print, share, details] = commands;
                View::overlay([
                    widget::command_bar(
                        "File",
                        [new, open, save, print],
                        Item::new("More commands", Act(Menu)),
                        [share, details],
                    )
                    .at(r),
                    result(env, 112., "Last command", label),
                ])
            }
            Button => {
                let clicks = self.clicks.get_or_insert_with(|| env.runtime.signal(0));
                buttons(clicks.clone()).key("button-example").at(rect_f(
                    x,
                    TOP,
                    env.right() - x,
                    96.,
                ))
            }
            CheckBox => {
                let selection = self
                    .check_selection
                    .get_or_insert_with(|| env.runtime.signal(self.parts));
                checkboxes(selection.clone())
                    .key("checkbox-example")
                    .at(rect_f(x, TOP, env.right() - x, 144.))
            }
            RadioButtons => {
                let labels = ["Email", "Text message", "Push"];
                View::overlay([
                    column()
                        .children(labels.into_iter().enumerate().map(|(i, title)| {
                            widget::radio(title, Act(Choice(i)), self.selected == i)
                        }))
                        .into_element()
                        .at(rect_f(x, TOP + 24., 196., 96.)),
                    result(env, 144., "Delivery", labels[self.selected]),
                ])
            }
            ToggleSwitch => View::overlay([
                widget::caption("Notifications", 14., text).at(mini(114.)),
                toggle_switch()
                    .name("Notifications")
                    .labels(LABELS)
                    .checked(self.checked)
                    .on_change(Act(Toggle))
                    .at(rect_f(x + 130., TOP + 32., 82., 32.)),
                result(
                    env,
                    96.,
                    "Status",
                    if self.checked { "Enabled" } else { "Disabled" },
                ),
            ]),
            ComboBox => {
                let sizes = [
                    ("Small", Act(Choice(0))),
                    ("Medium", Act(Choice(1))),
                    ("Large", Act(Choice(2))),
                ];
                let size = [12., 16., 22.][self.selected];
                View::overlay([
                    widget::combo_box("Text size", Act(Menu), sizes, selected).at(mini(164.)),
                    widget::caption("Sample", size, text)
                        .passive(Act(Result), format!("Sample, {size}"), Kind::Label)
                        .at(rect_f(env.right() - 142., TOP + 28., 132., 40.)),
                ])
            }
            Example::Slider => View::overlay([
                slider()
                    .name("Volume")
                    .range(PERCENT.0, PERCENT.1)
                    .value(self.value)
                    .on_change(Act(Command::Slider))
                    .at(rect_f(x + 3., TOP + 29., w - 158., 38.)),
                result(env, 96., "Volume", &format!("{}%", self.value)),
            ]),
            NumberBox => View::overlay([
                widget::number_box(mica_fluent::number::NumberBox {
                    name: "Zoom",
                    action: Act(Field),
                    bounds: PERCENT,
                    value: self.value,
                    unit: "%",
                    edit: self.edit.as_ref(),
                })
                .at(mini(96.)),
                result(env, 96., "Zoom", &format!("{}%", self.value)),
            ]),
            RatingControl => View::overlay([
                widget::rating(
                    "Rating",
                    self.selected + 1,
                    [0, 1, 2, 3, 4].map(|i| Act(Choice(i))),
                )
                .at(mini(160.)),
                result(env, 96., "Rating", &format!("{} of 5", self.selected + 1)),
            ]),
            HyperlinkButton => {
                let link = widget::hyperlink(
                    if self.checked {
                        "Hide details"
                    } else {
                        "Show details"
                    },
                    Act(Toggle),
                )
                .at(mini(128.));
                if self.checked {
                    let details = "Last updated yesterday";
                    View::overlay([
                        link,
                        widget::caption(details, 14., text)
                            .passive(Act(Result), details, Kind::Label)
                            .at(rect_f(x + 144., TOP + 32., w - 144., 32.)),
                    ])
                } else {
                    link
                }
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
                View::overlay([
                    widget::tab_strip(tabs, selected).at(rect_f(x, TOP + 22., w, 32.)),
                    widget::caption(label, 14., text)
                        .passive(Act(Result), label, Kind::Label)
                        .at(rect_f(x + 12., TOP + 68., w - 24., 32.)),
                ])
            }
            BreadcrumbBar => {
                const PATH: [(&str, super::Action); 3] = [
                    ("Home", Act(Choice(0))),
                    ("Photos", Act(Choice(1))),
                    ("Trips", Act(Choice(2))),
                ];
                let crumbs =
                    widget::breadcrumb(&PATH[..=self.selected], PATH[0]).at(mini(w - 116.));
                if self.selected < 2 {
                    View::overlay([
                        crumbs,
                        button("Restore").on_click(Act(Choice(2))).at(rect_f(
                            x + w - 102.,
                            TOP + 32.,
                            102.,
                            32.,
                        )),
                    ])
                } else {
                    crumbs
                }
            }
            Chip => View::overlay([
                if self.dismissed {
                    widget::hyperlink("Restore filter", Act(Dismiss)).at(mini(140.))
                } else {
                    widget::chip(
                        Tab {
                            title: "Favorites",
                            id: Act(Toggle),
                            close: Some((Act(Dismiss), "Remove filter")),
                        },
                        self.checked,
                    )
                    .at(mini(132.))
                },
                result(
                    env,
                    96.,
                    "Showing",
                    if !self.dismissed && self.checked {
                        "Favorites"
                    } else {
                        "All items"
                    },
                ),
            ]),
            InfoBar => self.notice(env),
            InfoBadge => {
                View::overlay([
                    View::canvas(move |s, r| {
                        draw_fluent_icon(s.rt, s.dw, "\u{E715}", r, 24., s.pal.text_primary)
                    })
                    .at(mini(40.)),
                    widget::info_badge("Unread", Act(Indicator), Badge::Count(self.count))
                        .at(rect_f(x + 28., TOP + 26., 20., 20.)),
                    View::row(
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
                    .at(rect_f(x + w - 232., TOP + 32., 232., 32.)),
                ])
            }
            ProgressBar | ProgressRing => self.progress(env, kind),
            SettingsCard | SettingsExpander => self.settings(env, kind),
            Segmented => {
                let views = [
                    ("Day", Act(Choice(0))),
                    ("Week", Act(Choice(1))),
                    ("Month", Act(Choice(2))),
                ];
                View::overlay([
                    widget::segments(views, selected).at(mini(236.)),
                    result(env, 96., "Calendar view", views[self.selected].0),
                ])
            }
        }
    }

    fn search(&self, env: &Env) -> View<'_> {
        let x = env.left + 24.;
        let width = env.content_width() - 212.;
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
        View::overlay([
            widget::search_box(Act(Query), Act(ClearQuery), "Find a folder", &self.query)
                .at(rect_f(x, TOP + 24., width, 32.)),
            column().gap(2.).children(rows).into_element().at(rect_f(
                x + 8.,
                TOP + 70.,
                width - 16.,
                100.,
            )),
            result(env, 196., "Matches", &matches),
        ])
    }

    fn color_controls(&mut self, env: &Env) -> View<'_> {
        let x = env.left + 24.;
        let w = env.content_width() - 48.;
        let edge = x + w - 190.;
        let hex = format!("#{:06X}", self.color.argb() & 0xffffff);
        let hue = self.color.channel(Channel::Hue);
        View::overlay([
            widget::color_spectrum(Act(Color), "Color", self.color, &mut self.spectrum).at(rect_f(
                x,
                TOP + 24.,
                w - 212.,
                152.,
            )),
            widget::color_preview(self.color).at(rect_f(edge, TOP + 30., 44., 44.)),
            widget::caption(hex.clone(), 14., env.pal.text_primary)
                .passive(Act(Result), hex, Kind::Label)
                .at(rect_f(edge + 56., TOP + 36., 134., 32.)),
            widget::caption(format!("Hue  {hue}°"), 14., env.pal.text_secondary).at(rect_f(
                edge,
                TOP + 96.,
                184.,
                28.,
            )),
            slider()
                .name("Hue")
                .range(0, 359)
                .value(hue)
                .on_change(Act(Hue))
                .at(rect_f(edge + 3., TOP + 127., 184., 38.)),
        ])
    }

    fn collection<'a>(&self, env: &Env, kind: Example) -> View<'a> {
        let x = env.left + 24.;
        let w = env.content_width() - 48.;
        if kind == Example::GridView {
            use mica_fluent::layout::{Grid, GridCell};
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
            return View::grid(grid, items).at(rect_f(x, TOP + 20., w, 184.));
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
                .map(move |(i, name)| {
                    (
                        rect_f(x, TOP + 23. + i as f32 * 36., w - 164., 34.),
                        TreeItem {
                            name,
                            depth: usize::from(i > 0),
                            selected: selected == i,
                            id: Act(Choice(i)),
                            expand: (i == 0).then_some((Act(Expand), expanded)),
                        },
                    )
                });
            widget::tree_view("library", "Library folders", rows)
        } else {
            let rows = labels.into_iter().enumerate().map(|(i, label)| {
                widget::list_row(label, Act(Choice(i)), i == self.selected).sized(0., 34.)
            });
            column()
                .gap(2.)
                .children(rows)
                .into_element()
                .at(rect_f(x, TOP + 23., w - 164., 106.))
        };
        View::overlay([
            content,
            result(env, 152., "Selected folder", labels[self.selected]),
        ])
    }

    fn notice<'a>(&self, env: &Env) -> View<'a> {
        let x = env.left + 24.;
        let w = env.content_width() - 48.;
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
            widget::hyperlink("Show message", Act(Dismiss)).at(rect_f(x, TOP + 88., 138., 32.))
        } else {
            let (title, severity, message) = notices[self.selected];
            widget::info_bar(InfoBar {
                id: Act(Indicator),
                severity,
                title,
                message,
                dismiss: Some((Act(Dismiss), "Dismiss message")),
            })
            .at(rect_f(x, TOP + 72., w, 68.))
        };
        View::overlay([
            View::row(0., choices).at(rect_f(x, TOP + 24., w, 32.)),
            banner,
        ])
    }

    fn progress<'a>(&self, env: &Env, kind: Example) -> View<'a> {
        let x = env.left + 24.;
        let w = env.content_width() - 48.;
        let progress = self
            .busy
            .map_or(Progress::Percent(self.value as u8), Progress::Busy);
        let status = match self.busy {
            Some(_) => "Working…".to_owned(),
            None => format!("{}%", self.value),
        };
        let (indicator, label, end) = if kind == Example::ProgressRing {
            (
                widget::progress_ring("Transfer", Act(Indicator), progress).at(rect_f(
                    x,
                    TOP + 20.,
                    44.,
                    44.,
                )),
                rect_f(x + 60., TOP + 26., 148., 32.),
                TOP + 88.,
            )
        } else {
            (
                widget::progress_bar("Transfer", Act(Indicator), progress).at(rect_f(
                    x,
                    TOP + 32.,
                    w - 94.,
                    12.,
                )),
                rect_f(x + w - 82., TOP + 22., 82., 32.),
                TOP + 72.,
            )
        };
        let mut nodes = vec![
            indicator,
            widget::caption(status, 14., env.pal.text_primary).at(label),
            checkbox("Indeterminate")
                .checked(self.busy.is_some())
                .on_change(Act(Busy))
                .at(rect_f(x, end, 156., 32.)),
        ];
        if self.busy.is_none() {
            nodes.push(
                slider()
                    .name("Progress")
                    .range(PERCENT.0, PERCENT.1)
                    .value(self.value)
                    .on_change(Act(Command::Slider))
                    .at(rect_f(x + 175., end - 3., w - 178., 38.)),
            );
        }
        View::overlay(nodes)
    }

    fn settings<'a>(&self, env: &Env, kind: Example) -> View<'a> {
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
        let width = env.content_width() - 48.;
        let height = contents.height_for(width);
        contents.at(rect_f(env.left + 24., TOP + 24., width, height))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use mica_fluent::testing::TestApp;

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
