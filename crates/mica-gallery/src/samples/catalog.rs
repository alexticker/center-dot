//! Descriptions, layout metrics and complete, copyable Rust view functions.
use super::{Family, Sample};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Example {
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
    ItemsRepeater,
    AutoSuggestBox,
    TextBox,
    TeachingTip,
}

macro_rules! sample {
    (@signature) => { "fn example() -> Element<'static, u8> {" };
    (@signature $arg:literal) => {
        concat!("fn example(", $arg, ")\n    -> Element<'_, u8> {")
    };
    ($kind:ident,$family:ident,$icon:literal,$description:literal,$heading:literal,$body:literal,$source:literal $(, $param:literal)? $(,)?) => {
        Sample {
            title: stringify!($kind),
            family: Family::$family,
            kind: Example::$kind,
            icon: $icon,
            description: $description,
            heading: $heading,
            body: $body,
            code: concat!(
                "use mica_fluent::prelude::*;\n\n",
                sample!(@signature $($param)?),
                "\n",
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
        r#"    row()
        .gap(8.)
        .child(button("Add").accent().on_click(1))
        .child(button("Reset").on_click(2))
        .into_element()"#,
    ),
    sample!(
        CheckBox,
        Basic,
        "\u{E73A}",
        "Selects one or more independent options.",
        "A parent check box with a mixed state",
        144.,
        r#"    let all = state.clone();
    let mixed = bind("all", move || {
        let [a, b] = all.get();
        (a == b).then_some(a)
    });
    let option = |i, name: &'static str, action| {
        let items = state.clone();
        checkbox(name)
            .checked(bind(name, move || items.get()[i]))
            .on_change(action)
    };
    column()
        .child(checkbox("All").checked(mixed)
            .on_change(1))
        .child(option(0, "Music", 2))
        .child(option(1, "Photos", 3))
        .into_element()"#,
        "state: &Signal<[bool; 2]>",
    ),
    sample!(
        RadioButtons,
        Basic,
        "\u{ECCA}",
        "Selects one option from a visible group.",
        "Choose a delivery method",
        144.,
        r#"    let names = ["Email", "Text message", "Push"];
    let rows = names.into_iter().enumerate();
    column()
        .children(rows.map(|(i, name)| {
            widget::radio(name, i as u8, i == 0)
        }))
        .into_element()
        .selection_group(true)"#,
    ),
    sample!(
        ToggleSwitch,
        Basic,
        "\u{E9F3}",
        "Turns a setting on or off immediately.",
        "A switch with a state label",
        96.,
        r#"    toggle_switch()
        .name("Notifications")
        .checked(true)
        .on_change(1)"#,
    ),
    sample!(
        ComboBox,
        Basic,
        "\u{E70D}",
        "Picks a value from a drop-down list.",
        "Select a text size",
        96.,
        r#"    let sizes = [
        ("Small", 1), ("Medium", 2), ("Large", 3),
    ];
    widget::combo_box("Text size", 0, sizes, 2)"#,
    ),
    sample!(
        Slider,
        Basic,
        "\u{E9E9}",
        "Adjusts a value within a range.",
        "Set a volume from 0 to 100",
        96.,
        r#"    slider()
        .name("Volume")
        .range(0, 100)
        .value(45)
        .on_change(1)"#,
    ),
    sample!(
        NumberBox,
        Basic,
        "\u{F7E4}",
        "Accepts a number within a given range.",
        "Edit a percentage and press Enter to apply",
        96.,
        r#"    use mica_fluent::number::NumberBox;
    widget::number_box(NumberBox {
        action: 1,
        name: "Zoom",
        bounds: (0, 100),
        value: 45,
        unit: "%",
        edit: None,
    })"#,
    ),
    sample!(
        RatingControl,
        Basic,
        "\u{E734}",
        "Captures a rating on a scale.",
        "Rate an item with up to five stars",
        96.,
        r#"    widget::rating("Rating", 3, [1, 2, 3, 4, 5])"#,
    ),
    sample!(
        HyperlinkButton,
        Basic,
        "\u{E71B}",
        "Displays an action as a text link.",
        "A link that reveals additional information",
        96.,
        r#"    widget::hyperlink("Show details", 1)"#,
    ),
    sample!(
        ColorSpectrum,
        Basic,
        "\u{E790}",
        "Picks saturation and brightness for a hue.",
        "Drag in the spectrum or use the arrow keys",
        200.,
        r#"    use mica_fluent::picker::PickerColor;
    let color = PickerColor::from_argb(0xff0067c0);
    widget::color_spectrum(1, "Color", color, cache)"#,
        "cache: &mut mica_fluent::picker::Spectrum",
    ),
    sample!(
        ListView,
        Collections,
        "\u{E8FD}",
        "Shows selectable items in a vertical list.",
        "Select a folder in a list",
        152.,
        r#"    let names = ["Documents", "Music", "Pictures"];
    let rows = names.into_iter().enumerate();
    column()
        .gap(2.)
        .children(rows.map(|(i, name)| {
            widget::list_row(name, i as u8, i == 0)
        }))
        .into_element()"#,
    ),
    sample!(
        GridView,
        Collections,
        "\u{E80A}",
        "Arranges selectable items in a grid.",
        "Select an item in an icon grid",
        224.,
        r#"    use mica_fluent::draw::draw_fluent_icon;
    use mica_fluent::layout::Size;
    let names = ["Documents", "Music", "Pictures"];
    let tiles = names.into_iter().enumerate();
    let gap = Size::new(8., 8.);
    Element::wrap(gap, tiles.map(|(i, n)| {
        widget::grid_tile(n, i as u8, i == 0,
            |s, slot, ink| {
                draw_fluent_icon(s.rt, s.dw,
                    "\u{E8B7}", slot, 24., ink);
            }).sized(112., 88.)
    }))"#,
    ),
    sample!(
        TreeView,
        Collections,
        "\u{E8B7}",
        "Groups nested items under expandable rows.",
        "Expand a folder to see its contents",
        152.,
        r#"    use mica_fluent::collections::TreeItem;
    widget::tree_item(TreeItem {
        name: "Library",
        id: 1,
        depth: 0,
        selected: true,
        expand: Some((2, true)),
    })"#,
    ),
    sample!(
        TabView,
        Navigation,
        "\u{E8E5}",
        "Switches between related views.",
        "A tab strip with a shared content area",
        128.,
        r#"    use mica_fluent::navigation::Tab;
    let tabs = [
        Tab { title: "Overview", id: 1, close: None },
        Tab { title: "Activity", id: 2, close: None },
    ];
    widget::tab_strip(tabs, 1)"#,
    ),
    sample!(
        BreadcrumbBar,
        Navigation,
        "\u{E7C1}",
        "Shows a path through a hierarchy.",
        "Go to an ancestor, then restore the full path",
        96.,
        r#"    let path = [("Home", 1), ("Photos", 2),
                ("Trips", 3)];
    widget::breadcrumb(path, ("More", 4))"#,
    ),
    sample!(
        Chip,
        Collections,
        "\u{E8EC}",
        "Represents a removable tag or filter.",
        "Select or remove a filter",
        96.,
        r#"    use mica_fluent::navigation::Tab;
    widget::chip(Tab {
        title: "Favorites",
        id: 1,
        close: Some((2, "Remove filter")),
    }, true)"#,
    ),
    sample!(
        InfoBar,
        Feedback,
        "\u{E946}",
        "Shows an inline status message.",
        "Change the severity or dismiss the message",
        164.,
        r#"    use mica_fluent::feedback::{InfoBar, Severity};
    widget::info_bar(InfoBar {
        id: 1,
        title: "Success",
        severity: Severity::Success,
        message: "Changes saved.",
        dismiss: Some((2, "Dismiss message")),
    })"#,
    ),
    sample!(
        InfoBadge,
        Feedback,
        "\u{E715}",
        "Highlights a count or notification.",
        "Track unread messages",
        96.,
        r#"    use mica_fluent::feedback::Badge;
    widget::info_badge("Unread", 1, Badge::Count(3))"#,
    ),
    sample!(
        ProgressBar,
        Feedback,
        "\u{E9F5}",
        "Shows task progress along a track.",
        "Determinate and indeterminate progress",
        128.,
        r#"    use mica_fluent::feedback::Progress;
    let value = Progress::Percent(45);
    widget::progress_bar("Transfer", 1, value)"#,
    ),
    sample!(
        ProgressRing,
        Feedback,
        "\u{E895}",
        "Shows task progress in a circle.",
        "Determinate and indeterminate progress",
        144.,
        r#"    use mica_fluent::feedback::Progress;
    let value = Progress::Percent(45);
    widget::progress_ring("Transfer", 1, value)"#,
    ),
    sample!(
        SettingsCard,
        Settings,
        "\u{E713}",
        "Pairs a setting with its control.",
        "A setting with an icon and a description",
        116.,
        r#"    settings_card("Alerts")
        .icon("\u{EA8F}")
        .description("Show desktop notifications")
        .content(
            toggle_switch()
                .name("Alerts")
                .checked(true)
                .on_change(1),
        )"#,
    ),
    sample!(
        SettingsExpander,
        Settings,
        "\u{E8B5}",
        "Shows related settings on demand.",
        "Group notification settings in an expander",
        116.,
        r#"    use mica_fluent::{SettingsCard, ToggleLabels};
    let card = SettingsCard::new("\u{EA8F}", "Alerts");
    let row = SettingsCard::new("", "Sound")
        .compact().toggle(2, true);
    let labels = ToggleLabels { on: "On", off: "Off" };
    let child = widget::toggle_row(row, labels);
    widget::settings_expander(card, 1, true, child)"#,
    ),
    sample!(
        Segmented,
        Settings,
        "\u{E8EF}",
        "Picks a single option from a compact row.",
        "Choose a calendar view",
        96.,
        r#"    let views = [("Day", 1), ("Week", 2), ("Month", 3)];
    widget::segments(views, 2)"#,
    ),
    sample!(
        SearchBox,
        Basic,
        "\u{E721}",
        "Filters a list as you type.",
        "Search folders by name",
        196.,
        r#"    widget::search_box(1, 2, "Find a folder", state)"#,
        "state: &mica_fluent::search::SearchBox",
    ),
    sample!(
        ToggleButton,
        Basic,
        "\u{E718}",
        "Keeps a button pressed until toggled off.",
        "Pin and unpin an item",
        128.,
        r#"    use mica_fluent::CommandItem;
    let pinned = false;
    let disabled = false;
    let pin = CommandItem::new("Pin", 1)
        .icon("\u{E718}").enabled(!disabled);
    column()
        .gap(12.)
        .child(widget::command_toggle(pin, pinned))
        .child(checkbox("Disable button")
            .checked(disabled).on_change(2))
        .into_element()"#,
    ),
    sample!(
        DropDownButton,
        Basic,
        "\u{E8CB}",
        "Opens a menu of related commands.",
        "Choose a sort order",
        96.,
        r#"    use mica_fluent::CommandItem as Item;
    let sort = Item::new("Sort by", 1).icon("\u{E8CB}");
    widget::drop_down_button(sort, [
        Item::new("Name", 2),
        Item::new("Date modified", 3),
        Item::new("Size", 4),
        Item::new("Relevance", 5).enabled(false),
    ])"#,
    ),
    sample!(
        SplitButton,
        Basic,
        "\u{E790}",
        "Pairs a primary action with a menu.",
        "Choose a color, then apply it",
        96.,
        r#"    use mica_fluent::CommandItem as Item;
    let choices = [
        Item::new("Accent", 3),
        Item::new("Success", 4),
        Item::new("Warning", 5),
    ];
    widget::split_button(
        Item::new("Apply accent", 1).icon("\u{E790}"),
        Item::new("Choose color", 2),
        choices,
    )"#,
    ),
    sample!(
        CommandBar,
        Basic,
        "\u{E712}",
        "Moves extra actions into an overflow menu.",
        "A file toolbar that adapts to the available width",
        112.,
        r#"    use mica_fluent::CommandItem as Item;
    let actions = [
        Item::new("New", 1).icon("\u{E710}"),
        Item::new("Open", 2).icon("\u{E8E5}"),
        Item::new("Save", 3).icon("\u{E74E}"),
        Item::new("Print", 4).icon("\u{E749}"),
    ];
    let more = Item::new("More commands", 5);
    widget::command_bar("File", actions, more, [
        Item::new("Share", 6).icon("\u{E72D}"),
        Item::new("Details", 7).icon("\u{E946}"),
    ])"#,
    ),
    sample!(
        ItemsRepeater,
        Collections,
        "\u{E8FD}",
        "Reuses visible rows of different heights in a long list or grid.",
        "Scroll a million items or use Home and End",
        300.,
        r#"    Element::items_repeater(
        "messages", "Messages", state,
        |i| i as u64,
        |i| widget::list_row(
            format!("Message {}", i + 1), 1, false,
        ).sized(200., if i % 3 == 0 { 52. }
                     else { 36. }),
    ).sized(280., 200.)"#,
        "state: &mut mica_fluent::ItemsRepeater",
    ),
    sample!(
        AutoSuggestBox,
        Basic,
        "\u{E721}",
        "Offers suggestions as you type and cancels stale requests.",
        "Search for a control, then use arrows and Enter",
        168.,
        r#"    widget::auto_suggest_box(
        1, 2, "Find a control", state,
        |index| 3 + index as u8,
    )"#,
        "state: &mica_fluent::AutoSuggestBox",
    ),
    sample!(
        TextBox,
        Basic,
        "\u{E70F}",
        "Edits multiple lines of text with selection, undo and IME input.",
        "Write a note and press Enter to insert a new line",
        208.,
        r#"    widget::text_box(1, "Notes", editor)
        .sized(320., 112.)"#,
        "editor: &mica_fluent::text::TextEdit",
    ),
    sample!(
        TeachingTip,
        Feedback,
        "\u{E946}",
        "Explains a feature in a pop-up anchored to its control.",
        "Show a tip, try its action or press Esc",
        112.,
        r#"    widget::teaching_tip(mica_fluent::TeachingTip {
        trigger: ("Show tip", 1),
        title: "Compact view",
        message: "Fit more rows into the list.",
        action: Some(("Try it", 2)),
        close: ("Close", 3),
    })"#,
    ),
];
