//! Live instances of the controls. Values and actions are local to the current page.
use super::{
    Action::Demo as Act,
    Command::{self, *},
    Demo, Example, Kind, PERCENT, TOP, View,
};
use fluent_ui::{
    CommandItem as Item, SettingsCard, ToggleLabels,
    collections::TreeItem,
    draw::{draw_fluent_icon, fill_rect, rect_f},
    feedback::{Badge, InfoBar, Progress, Severity},
    layout::Track,
    navigation::Tab,
    number::Slider as RangeSlider,
    picker::Channel,
    reactive::Signal,
    rendering::View as V,
};

const LABELS: ToggleLabels<'static> = ToggleLabels {
    on: "On",
    off: "Off",
};
const FOLDERS: [&str; 3] = ["Documents", "Music", "Pictures"];

fn result(ui: &mut View<'_>, y: f32, height: f32, title: &str, value: &str) {
    let x = ui.right() - 165.;
    fill_rect(ui.rt, rect_f(x, y, 1., height), ui.pal.card_border);
    let top = y + (height - 44.) * 0.5;
    ui.label(
        title,
        rect_f(x + 20., top, 138., 18.),
        12.,
        ui.pal.text_secondary,
    );
    let area = rect_f(x + 20., top + 20., 138., 24.);
    ui.label(value, area, 14., ui.pal.text_primary);
    ui.input.passive(area, Act(Result), || {
        (format!("{title}: {value}"), Kind::Label)
    });
}

fn buttons(clicks: Signal<u32>) -> V<super::Action> {
    let buttons = V::row(
        8.,
        [
            (Track::fixed(104.), V::button("Add", Act(Add)).accent()),
            (Track::fixed(104.), V::button("Reset", Act(Reset))),
        ],
    )
    .inset([0., 32., 0., 32.]);
    with_summary(buttons, "Button clicks", 96., move || {
        clicks.get().to_string()
    })
}

fn checkboxes(parts: Signal<[bool; 2]>) -> V<super::Action> {
    let all = parts.clone();
    let parent = V::checkbox("Select all", Act(Toggle), None)
        .bind_check_state(move || {
            let [music, photos] = all.get();
            (music == photos).then_some(music)
        })
        .inset([0., 0., 10., 0.]);
    let option = |i, name| {
        let selected = parts.clone();
        V::checkbox(name, Act(Part(i)), false)
            .bind_checked(move || selected.get()[i])
            .inset([24., 0., 0., 0.])
    };
    let choices = V::column(
        0.,
        [
            (Track::fixed(32.), parent),
            (Track::fixed(32.), option(0, "Music")),
            (Track::fixed(32.), option(1, "Photos")),
        ],
    )
    .inset([0., 24., 0., 24.]);
    let body = V::row(
        0.,
        [
            (Track::fixed(190.), choices),
            (Track::flex(1.), V::spacer()),
        ],
    );
    with_summary(body, "Selected", 144., move || {
        let count = parts.get().into_iter().filter(|v| *v).count();
        format!("{count} of 2")
    })
}

fn with_summary(
    body: V<super::Action>,
    title: &str,
    height: f32,
    value: impl FnMut() -> String + 'static,
) -> V<super::Action> {
    let count = V::text("").accessible(Act(Result), title).bind_text(value);
    let inset = (height - 44.) * 0.5;
    let summary = V::column(
        2.,
        [
            (Track::fixed(18.), V::text(title).caption()),
            (Track::fixed(24.), count),
        ],
    )
    .inset([19., inset, 7., inset]);
    V::row(
        0.,
        [
            (Track::flex(1.), body),
            (Track::fixed(1.), V::divider()),
            (Track::fixed(164.), summary),
        ],
    )
}

impl Demo {
    pub(super) fn preview(&mut self, ui: &mut View<'_>, kind: Example) {
        use Example::*;
        let x = ui.left + 24.;
        let w = ui.card_width() - 48.;
        let area = rect_f(x, TOP + 32., w, 32.);
        let mini = |width| rect_f(x, area.top, width, 32.);
        match kind {
            ToggleButton => {
                ui.command_toggle(
                    rect_f(x, TOP + 24., 120., 32.),
                    Item::new("Pin", Act(Toggle))
                        .icon("\u{E718}")
                        .enabled(!self.dismissed),
                    self.checked,
                );
                ui.checkbox(
                    rect_f(x, TOP + 68., 188., 32.),
                    "Disable button",
                    Act(Dismiss),
                    self.dismissed,
                );
                result(
                    ui,
                    TOP,
                    128.,
                    "Status",
                    if self.checked { "Pinned" } else { "Unpinned" },
                );
            }
            DropDownButton => {
                let items = [
                    Item::new("Name", Act(Choice(0))),
                    Item::new("Date modified", Act(Choice(1))),
                    Item::new("Size", Act(Choice(2))),
                    Item::new("Relevance", Act(Choice(3))).enabled(false),
                ];
                ui.drop_down_button(
                    mini(144.),
                    Item::new("Sort by", Act(Menu)).icon("\u{E8CB}"),
                    &items,
                );
                result(ui, TOP, 96., "Sort by", items[self.selected].label);
            }
            SplitButton => {
                let choices = [
                    Item::new("Accent", Act(Choice(0))),
                    Item::new("Success", Act(Choice(1))),
                    Item::new("Warning", Act(Choice(2))),
                ];
                let label = ["Apply accent", "Apply success", "Apply warning"][self.selected];
                ui.split_button(
                    mini(176.),
                    Item::new(label, Act(Add)).icon("\u{E790}"),
                    Item::new("Choose color", Act(Menu)),
                    &choices,
                );
                let name = self.applied.map_or("None", |i| choices[i].label);
                result(ui, TOP, 96., "Applied color", name);
                if let Some(i) = self.applied {
                    draw_fluent_icon(
                        ui.rt,
                        ui.dw,
                        "\u{EA3B}",
                        rect_f(ui.right() - 44., TOP + 46., 24., 24.),
                        16.,
                        [ui.pal.accent, ui.pal.success, ui.pal.caution][i],
                    );
                }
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
                let r = rect_f(x, TOP + 28., (ui.right() - x - 189.).clamp(0., 316.), 56.);
                ui.command_bar(
                    r,
                    "File",
                    &commands[..4],
                    Item::new("More commands", Act(Menu)),
                    &commands[4..],
                );
                let label = self
                    .applied
                    .and_then(|i| commands.get(i))
                    .map_or("None", |item| item.label);
                result(ui, TOP, 112., "Last command", label);
            }
            Button => {
                let clicks = self
                    .clicks
                    .get_or_insert_with(|| ui.input.reactive().signal(0));
                let body = rect_f(x, TOP, ui.right() - x, 96.);
                ui.mount("button-example", body, || buttons(clicks.clone()));
            }
            CheckBox => {
                let selection = self
                    .check_selection
                    .get_or_insert_with(|| ui.input.reactive().signal(self.parts));
                let body = rect_f(x, TOP, ui.right() - x, 144.);
                ui.mount("checkbox-example", body, || checkboxes(selection.clone()));
            }
            RadioButtons => {
                let labels = ["Email", "Text message", "Push"];
                for (i, title) in labels.iter().enumerate() {
                    ui.radio(
                        rect_f(x, TOP + 24. + 32. * i as f32, 196., 32.),
                        title,
                        Act(Choice(i)),
                        self.selected == i,
                    );
                }
                result(ui, TOP, 144., "Delivery", labels[self.selected]);
            }
            ToggleSwitch => {
                ui.label("Notifications", mini(114.), 14., ui.pal.text_primary);
                ui.toggle(
                    (x + 212., TOP + 48.),
                    Act(Toggle),
                    ("Notifications", self.checked),
                    LABELS,
                );
                result(
                    ui,
                    TOP,
                    96.,
                    "Status",
                    if self.checked { "Enabled" } else { "Disabled" },
                );
            }
            ComboBox => {
                ui.combo_box(
                    mini(164.),
                    "Text size",
                    Act(Menu),
                    &[
                        ("Small", Act(Choice(0))),
                        ("Medium", Act(Choice(1))),
                        ("Large", Act(Choice(2))),
                    ],
                    Act(Choice(self.selected)),
                );
                let size = [12., 16., 22.][self.selected];
                let sample = rect_f(ui.right() - 142., TOP + 28., 132., 40.);
                ui.label("Sample", sample, size, ui.pal.text_primary);
                ui.input.passive(sample, Act(Result), || {
                    (format!("Sample, {size}"), Kind::Label)
                });
            }
            Example::Slider => {
                ui.slider(
                    rect_f(x + 12., TOP + 38., w - 176., 20.),
                    RangeSlider {
                        name: "Volume",
                        action: Act(Command::Slider),
                        bounds: PERCENT,
                        value: self.value,
                    },
                );
                result(ui, TOP, 96., "Volume", &format!("{}%", self.value));
            }
            NumberBox => {
                ui.number_box(
                    mini(96.),
                    fluent_ui::number::NumberBox {
                        name: "Zoom",
                        action: Act(Field),
                        bounds: PERCENT,
                        value: self.value,
                        unit: "%",
                        edit: self.edit.as_ref(),
                    },
                );
                result(ui, TOP, 96., "Zoom", &format!("{}%", self.value));
            }
            RatingControl => {
                let stars = [0, 1, 2, 3, 4].map(|i| Act(Choice(i)));
                ui.rating(mini(160.), "Rating", self.selected + 1, &stars);
                result(
                    ui,
                    TOP,
                    96.,
                    "Rating",
                    &format!("{} of 5", self.selected + 1),
                );
            }
            HyperlinkButton => {
                ui.hyperlink(
                    mini(128.),
                    if self.checked {
                        "Hide details"
                    } else {
                        "Show details"
                    },
                    Act(Toggle),
                );
                if self.checked {
                    let details = rect_f(x + 144., area.top, w - 144., 32.);
                    ui.label("Last updated yesterday", details, 14., ui.pal.text_primary);
                    ui.input.passive(details, Act(Result), || {
                        ("Last updated yesterday".into(), Kind::Label)
                    });
                }
            }
            SearchBox => self.search(ui),
            ColorSpectrum => self.color_controls(ui),
            ListView | GridView | TreeView => self.collection(ui, kind),
            TabView => {
                let names = ["Overview", "Activity", "Members"];
                let tabs = std::array::from_fn::<_, 3, _>(|i| Tab {
                    title: names[i],
                    id: Act(Choice(i)),
                    close: None,
                });
                ui.tab_strip(
                    rect_f(x, TOP + 22., w, 32.),
                    &tabs,
                    Act(Choice(self.selected)),
                );
                let body = rect_f(x + 12., TOP + 68., w - 24., 32.);
                let text = [
                    "Project summary",
                    "Three changes this week",
                    "Four active members",
                ][self.selected];
                ui.label(text, body, 14., ui.pal.text_primary);
                ui.input
                    .passive(body, Act(Result), || (text.into(), Kind::Label));
            }
            BreadcrumbBar => {
                let path = [
                    ("Home", Act(Choice(0))),
                    ("Photos", Act(Choice(1))),
                    ("Trips", Act(Choice(2))),
                ];
                ui.breadcrumb(
                    mini(w - 116.),
                    &path[..=self.selected],
                    ("Home", Act(Choice(0))),
                );
                if self.selected < 2 {
                    ui.button(
                        rect_f(x + w - 102., area.top, 102., 32.),
                        "Restore",
                        Act(Choice(2)),
                        false,
                    );
                }
            }
            Chip => {
                if self.dismissed {
                    ui.hyperlink(mini(140.), "Restore filter", Act(Dismiss));
                } else {
                    ui.chip(
                        mini(132.),
                        Tab {
                            title: "Favorites",
                            id: Act(Toggle),
                            close: Some((Act(Dismiss), "Remove filter")),
                        },
                        self.checked,
                    );
                }
                result(
                    ui,
                    TOP,
                    96.,
                    "Showing",
                    if !self.dismissed && self.checked {
                        "Favorites"
                    } else {
                        "All items"
                    },
                );
            }
            InfoBar => self.notice(ui),
            InfoBadge => {
                draw_fluent_icon(
                    ui.rt,
                    ui.dw,
                    "\u{E715}",
                    mini(40.),
                    24.,
                    ui.pal.text_primary,
                );
                ui.info_badge(
                    (x + 38., TOP + 36.),
                    "Unread",
                    Act(Indicator),
                    Badge::Count(self.count),
                );
                ui.button(
                    rect_f(x + w - 232., area.top, 104., 32.),
                    "Add one",
                    Act(Add),
                    true,
                );
                ui.button(
                    rect_f(x + w - 120., area.top, 120., 32.),
                    "Mark all read",
                    Act(Reset),
                    false,
                );
            }
            ProgressBar | ProgressRing => self.progress(ui, kind),
            SettingsCard | SettingsExpander => self.settings(ui, kind),
            Segmented => {
                let views = [
                    ("Day", Act(Choice(0))),
                    ("Week", Act(Choice(1))),
                    ("Month", Act(Choice(2))),
                ];
                ui.segments(mini(236.), &views, Act(Choice(self.selected)));
                result(ui, TOP, 96., "Calendar view", views[self.selected].0);
            }
        }
    }

    fn search(&self, ui: &mut View<'_>) {
        let x = ui.left + 24.;
        let width = ui.card_width() - 212.;
        ui.search_box(
            rect_f(x, TOP + 24., width, 32.),
            Act(Query),
            Act(ClearQuery),
            "Find a folder",
            &self.query,
        );
        let filter = self.query.text().trim().to_lowercase();
        let mut rows = 0;
        for (i, folder) in FOLDERS.iter().enumerate() {
            if !folder.to_lowercase().contains(&filter) {
                continue;
            }
            let r = rect_f(x + 8., TOP + 70. + rows as f32 * 34., width - 16., 32.);
            ui.label(folder, r, 14., ui.pal.text_primary);
            ui.input
                .passive(r, Act(Match(i)), || (folder.to_string(), Kind::Label));
            rows += 1;
        }
        if rows == 0 {
            ui.label(
                "No matching folders",
                rect_f(x + 8., TOP + 70., width - 16., 32.),
                14.,
                ui.pal.text_secondary,
            );
        }
        result(
            ui,
            TOP,
            196.,
            "Matches",
            &format!("{rows} of {}", FOLDERS.len()),
        );
    }

    fn color_controls(&mut self, ui: &mut View<'_>) {
        let x = ui.left + 24.;
        let w = ui.card_width() - 48.;
        let edge = x + w - 190.;
        ui.color_spectrum(
            rect_f(x, TOP + 24., w - 212., 152.),
            Act(Color),
            "Color",
            self.color,
            &mut self.spectrum,
        );
        ui.color_preview(rect_f(edge, TOP + 30., 44., 44.), self.color);
        let hex = format!("#{:06X}", self.color.argb() & 0xffffff);
        let r = rect_f(edge + 56., TOP + 36., 134., 32.);
        ui.label(&hex, r, 14., ui.pal.text_primary);
        ui.input.passive(r, Act(Result), || (hex, Kind::Label));
        let hue = self.color.channel(Channel::Hue);
        ui.label(
            &format!("Hue  {hue}°"),
            rect_f(edge, TOP + 96., 184., 28.),
            14.,
            ui.pal.text_secondary,
        );
        ui.slider(
            rect_f(edge + 12., TOP + 136., 166., 20.),
            RangeSlider {
                name: "Hue",
                action: Act(Hue),
                bounds: (0, 359),
                value: hue,
            },
        );
    }

    fn collection(&self, ui: &mut View<'_>, kind: Example) {
        let x = ui.left + 24.;
        let w = ui.card_width() - 48.;
        if kind == Example::GridView {
            let width = (w - 16.) / 3.;
            for (i, (label, icon)) in [
                ("Documents", "\u{E8A5}"),
                ("Music", "\u{E8D6}"),
                ("Pictures", "\u{E91B}"),
                ("Downloads", "\u{E896}"),
                ("Videos", "\u{E714}"),
                ("Desktop", "\u{E7F4}"),
            ]
            .into_iter()
            .enumerate()
            {
                let r = rect_f(
                    x + (i % 3) as f32 * (width + 8.),
                    TOP + 20. + (i / 3) as f32 * 96.,
                    width,
                    88.,
                );
                ui.grid_tile(
                    r,
                    label,
                    Act(Choice(i)),
                    self.selected == i,
                    |ui, slot, ink| {
                        draw_fluent_icon(ui.rt, ui.dw, icon, slot, 24., ink);
                    },
                );
            }
            return;
        }
        let labels = if kind == Example::TreeView {
            ["Library", "Music", "Pictures"]
        } else {
            FOLDERS
        };
        let area = |i| rect_f(x, TOP + 23. + i as f32 * 36., w - 164., 34.);
        if kind == Example::TreeView {
            let count = if self.expanded { labels.len() } else { 1 };
            let rows = labels.iter().take(count).enumerate().map(|(i, label)| {
                (
                    area(i),
                    TreeItem {
                        name: label,
                        depth: usize::from(i > 0),
                        selected: self.selected == i,
                        id: Act(Choice(i)),
                        expand: (i == 0).then_some((Act(Expand), self.expanded)),
                    },
                )
            });
            ui.tree_view("library", "Library folders", rows);
        } else {
            for (i, label) in labels.iter().enumerate() {
                ui.list_row(area(i), label, Act(Choice(i)), self.selected == i);
            }
        }
        result(ui, TOP, 152., "Selected folder", labels[self.selected]);
    }

    fn notice(&self, ui: &mut View<'_>) {
        let x = ui.left + 24.;
        let w = ui.card_width() - 48.;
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
        for (i, (label, _, _)) in notices.iter().enumerate() {
            let width = w / 4.;
            ui.radio(
                rect_f(x + width * i as f32, TOP + 24., width, 32.),
                label,
                Act(Choice(i)),
                i == self.selected,
            );
        }
        if self.dismissed {
            ui.hyperlink(
                rect_f(x, TOP + 88., 138., 32.),
                "Show message",
                Act(Dismiss),
            );
        } else {
            let (title, severity, message) = notices[self.selected];
            ui.info_bar(
                rect_f(x, TOP + 72., w, 68.),
                InfoBar {
                    id: Act(Indicator),
                    severity,
                    title,
                    message,
                    dismiss: Some((Act(Dismiss), "Dismiss message")),
                },
            );
        }
    }

    fn progress(&self, ui: &mut View<'_>, kind: Example) {
        let x = ui.left + 24.;
        let w = ui.card_width() - 48.;
        let progress = self
            .busy
            .map_or(Progress::Percent(self.value as u8), Progress::Busy);
        let status = match self.busy {
            Some(_) => "Working…".to_owned(),
            None => format!("{}%", self.value),
        };
        let ring = kind == Example::ProgressRing;
        let end = if ring {
            ui.progress_ring(
                rect_f(x, TOP + 20., 44., 44.),
                "Transfer",
                Act(Indicator),
                progress,
            );
            ui.label(
                &status,
                rect_f(x + 60., TOP + 26., 148., 32.),
                14.,
                ui.pal.text_primary,
            );
            TOP + 88.
        } else {
            ui.progress_bar(
                rect_f(x, TOP + 32., w - 94., 12.),
                "Transfer",
                Act(Indicator),
                progress,
            );
            ui.label(
                &status,
                rect_f(x + w - 82., TOP + 22., 82., 32.),
                14.,
                ui.pal.text_primary,
            );
            TOP + 72.
        };
        ui.checkbox(
            rect_f(x, end, 156., 32.),
            "Indeterminate",
            Act(Busy),
            self.busy.is_some(),
        );
        if self.busy.is_none() {
            ui.slider(
                rect_f(x + 184., end + 6., w - 196., 20.),
                RangeSlider {
                    name: "Progress",
                    action: Act(Command::Slider),
                    bounds: PERCENT,
                    value: self.value,
                },
            );
        }
    }

    fn settings(&self, ui: &mut View<'_>, kind: Example) {
        let (left, padding) = (ui.left, ui.padding);
        ui.left += 24.;
        ui.padding += 24.;
        let row = SettingsCard::new("\u{EA8F}", "Alerts");
        if kind == Example::SettingsCard {
            ui.toggle_row(
                TOP + 24.,
                row.description("Show desktop notifications")
                    .toggle(Act(Toggle), self.checked),
                LABELS,
            );
        } else {
            ui.settings_expander(TOP + 24., row, Act(Expand), self.expanded, |ui, top| {
                for (i, label) in ["Sound", "Desktop banners"].iter().enumerate() {
                    let row = SettingsCard::new("", label)
                        .compact()
                        .toggle(Act(Part(i)), self.parts[i]);
                    ui.toggle_row(top + (fluent_ui::ROW + 1.) * i as f32, row, LABELS);
                }
                top + 2. * fluent_ui::ROW + 1.
            });
        }
        ui.left = left;
        ui.padding = padding;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fluent_ui::{reactive::Runtime, rendering::Scene};
    use std::{cell::Cell, rc::Rc};

    #[test]
    fn checkbox_selection_updates_the_parent_and_count_without_relayout() {
        use fluent_ui::testing::TestApp;
        let mut demo = Demo::default();
        let page = super::super::SAMPLES
            .iter()
            .position(|s| s.kind == Example::CheckBox)
            .unwrap();
        demo.select_page(page);
        let mut app = TestApp::new(446., 144., |rt| {
            let parts = rt.signal(demo.parts);
            demo.check_selection = Some(parts.clone());
            checkboxes(parts)
        });
        assert_eq!(app.commands()[0].area, rect_f(0., 24., 180., 32.));
        assert_eq!(app.commands()[1].area, rect_f(24., 56., 166., 32.));
        let nodes = app.semantics(|a| format!("{a:?}"));
        assert_eq!(nodes[0].kind(), &Kind::Mixed);
        assert_eq!(nodes[3].name(), "Selected: 1 of 2");
        assert_eq!(app.click(14., 38.), Some(Act(Toggle)));
        demo.activate(Toggle);
        let nodes = app.semantics(|a| format!("{a:?}"));
        assert!(nodes[..3].iter().all(|n| n.kind() == &Kind::Toggle(true)));
        assert_eq!(nodes[3].name(), "Selected: 2 of 2");
        assert_eq!(app.click(35., 104.), Some(Act(Part(1))));
        demo.activate(Part(1));
        let nodes = app.semantics(|a| format!("{a:?}"));
        assert_eq!(nodes[0].kind(), &Kind::Mixed);
        assert_eq!(nodes[3].name(), "Selected: 1 of 2");
        assert_eq!(app.stats().layouts, 1);
    }

    #[test]
    fn button_commands_preserve_geometry_and_update_the_result_in_place() {
        let runtime = Runtime::new();
        let wakes = Rc::new(Cell::new(0));
        runtime.set_waker({
            let wakes = wakes.clone();
            move || wakes.set(wakes.get() + 1)
        });
        let clicks = runtime.signal(0);
        let mut demo = Demo {
            clicks: Some(clicks.clone()),
            ..Demo::default()
        };
        let mut scene = Scene::new(&runtime, buttons(clicks.clone()));
        let area = rect_f(24., TOP, 446., 96.);
        let commands = scene.prepare(area);
        assert_eq!(commands[0].area, rect_f(24., TOP + 32., 104., 32.));
        assert_eq!(commands[1].area, rect_f(136., TOP + 32., 104., 32.));
        assert_eq!(commands[0].action, Some(Act(Add)));
        assert_eq!(commands[1].action, Some(Act(Reset)));
        assert_eq!(commands[4].area, rect_f(325., TOP + 46., 138., 24.));
        assert_eq!(commands[4].action, Some(Act(Result)));
        assert_eq!(commands[4].accessible_name(), "Button clicks: 0");
        assert_eq!(wakes.get(), 0);
        demo.activate(Add);
        assert_eq!(scene.prepare(area)[4].accessible_name(), "Button clicks: 1");
        demo.activate(Reset);
        assert_eq!(scene.prepare(area)[4].accessible_name(), "Button clicks: 0");
        assert_eq!(scene.stats().layouts, 1);
        assert_eq!(wakes.get(), 2);
        drop(scene);
        clicks.set(42);
        assert_eq!(wakes.get(), 2);
    }
}
