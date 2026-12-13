//! Descriptions, layout metrics and complete, copyable Rust paint functions.
use super::{Family, Sample};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Example {
    Button,
    CheckBox,
    RadioButtons,
    ToggleSwitch,
    ComboBox,
    Slider,
    NumberBox,
    RatingControl,
    HyperlinkButton,
    ColorSpectrum,
    ListView,
    GridView,
    TreeView,
    TabView,
    BreadcrumbBar,
    Chip,
    InfoBar,
    InfoBadge,
    ProgressBar,
    ProgressRing,
    SettingsCard,
    SettingsExpander,
    Segmented,
    SearchBox,
    ToggleButton,
    DropDownButton,
    SplitButton,
    CommandBar,
}

macro_rules! sample {
    ($kind:ident,$family:ident,$icon:literal,$description:literal,$heading:literal,$body:literal,$source:literal $(,)?) => {
        Sample {
            title: stringify!($kind),
            family: Family::$family,
            kind: Example::$kind,
            icon: $icon,
            description: $description,
            heading: $heading,
            body: $body,
            code: concat!(
                "fn example(ui: &mut fluent_ui::Ui<'_, u8, u8>) {\n",
                $source,
                "\n}",
            ),
        }
    };
}

pub(super) const ITEMS: &[Sample] = &[
    sample!(
        Button,
        Basic,
        "\u{E8A7}",
        "Runs a command when pressed.",
        "Primary and secondary buttons",
        96.,
        r#"    use fluent_ui::draw::rect_f;
    use fluent_ui::{layout::Track, rendering::View};
    let r = rect_f(ui.left, 0., 216., 32.);
    ui.mount("buttons", r, || View::row(8., [
        (Track::fixed(104.),
         View::button("Add", 1).accent()),
        (Track::fixed(104.), View::button("Reset", 2)),
    ]));"#,
    ),
    sample!(
        CheckBox,
        Basic,
        "\u{E73A}",
        "Selects one or more independent options.",
        "A parent check box with a mixed state",
        144.,
        r#"    use fluent_ui::draw::rect_f;
    use fluent_ui::{layout::Track, rendering::View};
    let r = rect_f(ui.left, 0., 180., 96.);
    ui.mount("choices", r, || View::column(0., [
        (Track::fixed(32.),
         View::checkbox("Select all", 1, None)),
        (Track::fixed(32.),
         View::checkbox("Music", 2, true)),
        (Track::fixed(32.),
         View::checkbox("Photos", 3, false)),
    ]));"#,
    ),
    sample!(
        RadioButtons,
        Basic,
        "\u{ECCA}",
        "Selects one option from a visible group.",
        "Choose a delivery method",
        144.,
        r#"    use fluent_ui::draw::rect_f;
    let selected = 0;
    let names = ["Email", "Text message", "Push"];
    for (i, name) in names.iter().enumerate() {
        let y = 32. * i as f32;
        let r = rect_f(ui.left, y, 180., 32.);
        ui.radio(r, name, i as u8, i == selected);
    }"#,
    ),
    sample!(
        ToggleSwitch,
        Basic,
        "\u{E9F3}",
        "Turns a setting on or off immediately.",
        "A switch with a state label",
        96.,
        r#"    use fluent_ui::ToggleLabels;

    ui.toggle((ui.left + 100., 16.), 1,
        ("Notifications", true),
        ToggleLabels { on: "On", off: "Off" },
    );"#,
    ),
    sample!(
        ComboBox,
        Basic,
        "\u{E70D}",
        "Picks a value from a drop-down list.",
        "Select a text size",
        96.,
        r#"    use fluent_ui::draw::rect_f;
    let sizes = [("Small", 1), ("Medium", 2),
                 ("Large", 3)];
    let r = rect_f(ui.left, 0., 160., 32.);
    ui.combo_box(r, "Text size", 0, &sizes, 2);"#,
    ),
    sample!(
        Slider,
        Basic,
        "\u{E9E9}",
        "Adjusts a value within a range.",
        "Set a volume from 0 to 100",
        96.,
        r#"    use fluent_ui::draw::rect_f;
    use fluent_ui::number::Slider;

    let r = rect_f(ui.left + 12., 6., 200., 20.);
    ui.slider(r, Slider {
        action: 1,
        name: "Volume",
        bounds: (0, 100),
        value: 45,
    });"#,
    ),
    sample!(
        NumberBox,
        Basic,
        "\u{F7E4}",
        "Accepts a number within a given range.",
        "Edit a percentage and press Enter to apply",
        96.,
        r#"    use fluent_ui::draw::rect_f;
    use fluent_ui::number::NumberBox;

    let r = rect_f(ui.left, 0., 96., 32.);
    ui.number_box(r, NumberBox {
        action: 1,
        name: "Zoom",
        bounds: (0, 100),
        value: 45,
        unit: "%",
        edit: None,
    });"#,
    ),
    sample!(
        RatingControl,
        Basic,
        "\u{E734}",
        "Captures a rating on a scale.",
        "Rate an item with up to five stars",
        96.,
        r#"    use fluent_ui::draw::rect_f;
    let r = rect_f(ui.left, 0., 160., 32.);
    let stars = [1, 2, 3, 4, 5];
    ui.rating(r, "Rating", 3, &stars);"#,
    ),
    sample!(
        HyperlinkButton,
        Basic,
        "\u{E71B}",
        "Displays an action as a text link.",
        "A link that reveals additional information",
        96.,
        r#"    use fluent_ui::draw::rect_f;
    let r = rect_f(ui.left, 0., 144., 32.);
    ui.hyperlink(r, "Show details", 1);"#,
    ),
    sample!(
        ColorSpectrum,
        Basic,
        "\u{E790}",
        "Picks saturation and brightness for a hue.",
        "Drag in the spectrum or use the arrow keys",
        200.,
        r#"    use fluent_ui::draw::rect_f;
    use fluent_ui::picker::{PickerColor, Spectrum};

    let mut cache = Spectrum::default();
    let color = PickerColor::from_argb(0xff0067c0);
    let r = rect_f(ui.left, 0., 200., 144.);
    ui.color_spectrum(r, 1, "Color", color, &mut cache);"#,
    ),
    sample!(
        ListView,
        Collections,
        "\u{E8FD}",
        "Shows selectable items in a vertical list.",
        "Select a folder in a list",
        152.,
        r#"    use fluent_ui::draw::rect_f;
    let folders = ["Documents", "Music", "Pictures"];
    for (i, name) in folders.iter().enumerate() {
        let y = 36. * i as f32;
        let r = rect_f(ui.left, y, 220., 34.);
        ui.list_row(r, name, i as u8, i == 0);
    }"#,
    ),
    sample!(
        GridView,
        Collections,
        "\u{E80A}",
        "Arranges selectable items in a grid.",
        "Select an item in an icon grid",
        224.,
        r#"    use fluent_ui::draw::rect_f;
    use fluent_ui::draw::draw_fluent_icon;

    let names = ["Documents", "Music", "Pictures"];
    for (i, name) in names.iter().enumerate() {
        let x = ui.left + i as f32 * 120.;
        let r = rect_f(x, 0., 112., 88.);
        ui.grid_tile(r, name, i as u8, i == 0,
            |ui, slot, ink| {
                draw_fluent_icon(ui.rt, ui.dw,
                    "\u{E8B7}", slot, 24., ink);
            });
    }"#,
    ),
    sample!(
        TreeView,
        Collections,
        "\u{E8B7}",
        "Groups nested items under expandable rows.",
        "Expand a folder to see its contents",
        152.,
        r#"    use fluent_ui::draw::rect_f;
    use fluent_ui::collections::TreeItem;

    let r = rect_f(ui.left, 0., 220., 34.);
    ui.tree_item(r, TreeItem {
        name: "Library",
        id: 1,
        depth: 0,
        selected: true,
        expand: Some((2, true)),
    });"#,
    ),
    sample!(
        TabView,
        Navigation,
        "\u{E8E5}",
        "Switches between related views.",
        "A tab strip with a shared content area",
        128.,
        r#"    use fluent_ui::draw::rect_f;
    use fluent_ui::navigation::Tab;

    let tabs = [
        Tab { title: "Overview", id: 1, close: None },
        Tab { title: "Activity", id: 2, close: None },
    ];
    let r = rect_f(ui.left, 0., 280., 32.);
    ui.tab_strip(r, &tabs, 1);"#,
    ),
    sample!(
        BreadcrumbBar,
        Navigation,
        "\u{E7C1}",
        "Shows a path through a hierarchy.",
        "Go to an ancestor, then restore the full path",
        96.,
        r#"    use fluent_ui::draw::rect_f;
    let r = rect_f(ui.left, 0., 300., 32.);
    let path = [("Home", 1), ("Photos", 2),
                ("Trips", 3)];
    ui.breadcrumb(r, &path, ("More", 4));"#,
    ),
    sample!(
        Chip,
        Collections,
        "\u{E8EC}",
        "Represents a removable tag or filter.",
        "Select or remove a filter",
        96.,
        r#"    use fluent_ui::draw::rect_f;
    use fluent_ui::navigation::Tab;

    let r = rect_f(ui.left, 0., 132., 32.);
    ui.chip(r, Tab {
        title: "Favorites",
        id: 1,
        close: Some((2, "Remove filter")),
    }, true);"#,
    ),
    sample!(
        InfoBar,
        Feedback,
        "\u{E946}",
        "Shows an inline status message.",
        "Change the severity or dismiss the message",
        164.,
        r#"    use fluent_ui::draw::rect_f;
    use fluent_ui::feedback::{InfoBar, Severity};

    let r = rect_f(ui.left, 0., ui.card_width(), 68.);
    ui.info_bar(r, InfoBar {
        id: 1,
        title: "Success",
        severity: Severity::Success,
        message: "Changes saved.",
        dismiss: Some((2, "Dismiss message")),
    });"#,
    ),
    sample!(
        InfoBadge,
        Feedback,
        "\u{E715}",
        "Highlights a count or notification.",
        "Track unread messages",
        96.,
        r#"    use fluent_ui::feedback::Badge;

    let center = (ui.left + 24., 16.);
    ui.info_badge(center, "Unread", 1, Badge::Count(3));"#,
    ),
    sample!(
        ProgressBar,
        Feedback,
        "\u{E9F5}",
        "Shows task progress along a track.",
        "Determinate and indeterminate progress",
        128.,
        r#"    use fluent_ui::draw::rect_f;
    use fluent_ui::feedback::Progress;

    let r = rect_f(ui.left, 0., 240., 12.);
    ui.progress_bar(r, "Transfer", 1,
                    Progress::Percent(45));"#,
    ),
    sample!(
        ProgressRing,
        Feedback,
        "\u{E895}",
        "Shows task progress in a circle.",
        "Determinate and indeterminate progress",
        144.,
        r#"    use fluent_ui::draw::rect_f;
    use fluent_ui::feedback::Progress;

    let r = rect_f(ui.left, 0., 44., 44.);
    ui.progress_ring(r, "Transfer", 1,
                     Progress::Percent(45));"#,
    ),
    sample!(
        SettingsCard,
        Settings,
        "\u{E713}",
        "Pairs a setting with its control.",
        "A setting with an icon and a description",
        116.,
        r#"    use fluent_ui::{SettingsCard, ToggleLabels};

    let row = SettingsCard::new("\u{EA8F}", "Alerts")
        .description("Show desktop notifications")
        .toggle(1, true);
    let labels = ToggleLabels { on: "On", off: "Off" };
    ui.toggle_row(0., row, labels);"#,
    ),
    sample!(
        SettingsExpander,
        Settings,
        "\u{E8B5}",
        "Shows related settings on demand.",
        "Group notification settings in an expander",
        116.,
        r#"    use fluent_ui::{SettingsCard, ToggleLabels};

    let card = SettingsCard::new("\u{EA8F}", "Alerts");
    ui.settings_expander(0., card, 1, true, |ui, y| {
        let row = SettingsCard::new("", "Sound")
            .compact().toggle(2, true);
        let labels = ToggleLabels {
            on: "On", off: "Off",
        };
        ui.toggle_row(y, row, labels);
        y + fluent_ui::ROW
    });"#,
    ),
    sample!(
        Segmented,
        Settings,
        "\u{E8EF}",
        "Picks a single option from a compact row.",
        "Choose a calendar view",
        96.,
        r#"    use fluent_ui::draw::rect_f;
    let r = rect_f(ui.left, 0., 240., 32.);
    let views = [("Day", 1), ("Week", 2), ("Month", 3)];
    ui.segments(r, &views, 2);"#,
    ),
    sample!(
        SearchBox,
        Basic,
        "\u{E721}",
        "Filters a list as you type.",
        "Search folders by name",
        196.,
        r#"    use fluent_ui::draw::rect_f;
    use fluent_ui::search::SearchBox;

    let state = SearchBox::default();
    let r = rect_f(ui.left, 0., 240., 32.);
    ui.search_box(r, 1, 2, "Find a folder", &state);"#,
    ),
    sample!(
        ToggleButton,
        Basic,
        "\u{E718}",
        "Keeps a button pressed until toggled off.",
        "Pin and unpin an item",
        128.,
        r#"    use fluent_ui::{CommandItem, draw::rect_f};

    let pinned = false;
    let disabled = false;
    let button = CommandItem::new("Pin", 1)
        .icon("\u{E718}").enabled(!disabled);
    let r = rect_f(ui.left, 0., 120., 32.);
    ui.command_toggle(r, button, pinned);
    let r = rect_f(ui.left, 44., 188., 32.);
    ui.checkbox(r, "Disable button", 2, disabled);"#,
    ),
    sample!(
        DropDownButton,
        Basic,
        "\u{E8CB}",
        "Opens a menu of related commands.",
        "Choose a sort order",
        96.,
        r#"    use fluent_ui::{CommandItem as Item, draw::rect_f};
    let r = rect_f(ui.left, 0., 144., 32.);
    let sort = Item::new("Sort by", 1).icon("\u{E8CB}");
    ui.drop_down_button(r, sort, &[
        Item::new("Name", 2),
        Item::new("Date modified", 3),
        Item::new("Size", 4),
        Item::new("Relevance", 5).enabled(false),
    ]);"#,
    ),
    sample!(
        SplitButton,
        Basic,
        "\u{E790}",
        "Pairs a primary action with a menu.",
        "Choose a color, then apply it",
        96.,
        r#"    use fluent_ui::{CommandItem as Item, draw::rect_f};
    let r = rect_f(ui.left, 0., 176., 32.);
    let choices = [
        Item::new("Accent", 3),
        Item::new("Success", 4),
        Item::new("Warning", 5),
    ];
    ui.split_button(r,
        Item::new("Apply accent", 1).icon("\u{E790}"),
        Item::new("Choose color", 2),
        &choices,
    );"#,
    ),
    sample!(
        CommandBar,
        Basic,
        "\u{E712}",
        "Moves extra actions into an overflow menu.",
        "A file toolbar that adapts to the available width",
        112.,
        r#"    use fluent_ui::{CommandItem as Item, draw::rect_f};
    let r = rect_f(ui.left, 0., ui.card_width(), 56.);
    let actions = [
        Item::new("New", 1).icon("\u{E710}"),
        Item::new("Open", 2).icon("\u{E8E5}"),
        Item::new("Save", 3).icon("\u{E74E}"),
        Item::new("Print", 4).icon("\u{E749}"),
    ];
    let more = Item::new("More commands", 5);
    ui.command_bar(r, "File", &actions, more, &[
        Item::new("Share", 6).icon("\u{E72D}"),
        Item::new("Details", 7).icon("\u{E946}"),
    ]);"#,
    ),
];
