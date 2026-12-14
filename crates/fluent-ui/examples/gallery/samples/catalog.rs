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
    (@signature) => { "fn example() -> fluent_ui::Element<'static, u8> {" };
    (@signature $arg:literal) => {
        concat!("fn example(", $arg, ")\n    -> fluent_ui::Element<'_, u8> {")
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
                sample!(@signature $($param)?),
                "\n    use fluent_ui::Element as View;\n",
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
        r#"    use fluent_ui::layout::Track;
    let button = Track::fixed(104.);
    View::row(8., [
        (button, View::button("Add", 1, true)),
        (button, View::button("Reset", 2, false)),
    ])"#,
    ),
    sample!(
        CheckBox,
        Basic,
        "\u{E73A}",
        "Selects one or more independent options.",
        "A parent check box with a mixed state",
        144.,
        r#"    View::stack(0., [
        View::checkbox("Select all", 1, None),
        View::checkbox("Music", 2, true),
        View::checkbox("Photos", 3, false),
    ])"#,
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
    View::stack(0., rows.map(|(i, name)| {
        View::radio(name, i as u8, i == 0)
    })).selection_group(true)"#,
    ),
    sample!(
        ToggleSwitch,
        Basic,
        "\u{E9F3}",
        "Turns a setting on or off immediately.",
        "A switch with a state label",
        96.,
        r#"    use fluent_ui::ToggleLabels;
    let labels = ToggleLabels { on: "On", off: "Off" };
    View::toggle(1, ("Notifications", true), labels)"#,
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
    View::combo_box("Text size", 0, sizes, 2)"#,
    ),
    sample!(
        Slider,
        Basic,
        "\u{E9E9}",
        "Adjusts a value within a range.",
        "Set a volume from 0 to 100",
        96.,
        r#"    use fluent_ui::number::Slider;
    View::slider(Slider {
        action: 1,
        name: "Volume",
        bounds: (0, 100),
        value: 45,
    })"#,
    ),
    sample!(
        NumberBox,
        Basic,
        "\u{F7E4}",
        "Accepts a number within a given range.",
        "Edit a percentage and press Enter to apply",
        96.,
        r#"    use fluent_ui::number::NumberBox;
    View::number_box(NumberBox {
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
        r#"    View::rating("Rating", 3, [1, 2, 3, 4, 5])"#,
    ),
    sample!(
        HyperlinkButton,
        Basic,
        "\u{E71B}",
        "Displays an action as a text link.",
        "A link that reveals additional information",
        96.,
        r#"    View::hyperlink("Show details", 1)"#,
    ),
    sample!(
        ColorSpectrum,
        Basic,
        "\u{E790}",
        "Picks saturation and brightness for a hue.",
        "Drag in the spectrum or use the arrow keys",
        200.,
        r#"    use fluent_ui::picker::PickerColor;
    let color = PickerColor::from_argb(0xff0067c0);
    View::color_spectrum(1, "Color", color, cache)"#,
        "cache: &mut fluent_ui::picker::Spectrum",
    ),
    sample!(
        ListView,
        Collections,
        "\u{E8FD}",
        "Shows selectable items in a vertical list.",
        "Select a folder in a list",
        152.,
        r#"    let folders = ["Documents", "Music", "Pictures"];
    let rows = folders.into_iter().enumerate();
    View::stack(2., rows.map(|(i, name)| {
        View::list_row(name, i as u8, i == 0)
    }))"#,
    ),
    sample!(
        GridView,
        Collections,
        "\u{E80A}",
        "Arranges selectable items in a grid.",
        "Select an item in an icon grid",
        224.,
        r#"    use fluent_ui::draw::draw_fluent_icon;
    use fluent_ui::layout::Size;
    let names = ["Documents", "Music", "Pictures"];
    let tiles = names.into_iter().enumerate();
    View::wrap(Size::new(8., 8.), tiles.map(|(i, n)| {
        View::grid_tile(n, i as u8, i == 0,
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
        r#"    use fluent_ui::collections::TreeItem;
    View::tree_item(TreeItem {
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
        r#"    use fluent_ui::navigation::Tab;
    let tabs = [
        Tab { title: "Overview", id: 1, close: None },
        Tab { title: "Activity", id: 2, close: None },
    ];
    View::tab_strip(tabs, 1)"#,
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
    View::breadcrumb(path, ("More", 4))"#,
    ),
    sample!(
        Chip,
        Collections,
        "\u{E8EC}",
        "Represents a removable tag or filter.",
        "Select or remove a filter",
        96.,
        r#"    use fluent_ui::navigation::Tab;
    View::chip(Tab {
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
        r#"    use fluent_ui::feedback::{InfoBar, Severity};
    View::info_bar(InfoBar {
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
        r#"    use fluent_ui::feedback::Badge;
    View::info_badge("Unread", 1, Badge::Count(3))"#,
    ),
    sample!(
        ProgressBar,
        Feedback,
        "\u{E9F5}",
        "Shows task progress along a track.",
        "Determinate and indeterminate progress",
        128.,
        r#"    use fluent_ui::feedback::Progress;
    let value = Progress::Percent(45);
    View::progress_bar("Transfer", 1, value)"#,
    ),
    sample!(
        ProgressRing,
        Feedback,
        "\u{E895}",
        "Shows task progress in a circle.",
        "Determinate and indeterminate progress",
        144.,
        r#"    use fluent_ui::feedback::Progress;
    let value = Progress::Percent(45);
    View::progress_ring("Transfer", 1, value)"#,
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
    View::toggle_row(row, labels)"#,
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
    let row = SettingsCard::new("", "Sound")
        .compact().toggle(2, true);
    let labels = ToggleLabels { on: "On", off: "Off" };
    let child = View::toggle_row(row, labels);
    View::settings_expander(card, 1, true, child)"#,
    ),
    sample!(
        Segmented,
        Settings,
        "\u{E8EF}",
        "Picks a single option from a compact row.",
        "Choose a calendar view",
        96.,
        r#"    let views = [("Day", 1), ("Week", 2), ("Month", 3)];
    View::segments(views, 2)"#,
    ),
    sample!(
        SearchBox,
        Basic,
        "\u{E721}",
        "Filters a list as you type.",
        "Search folders by name",
        196.,
        r#"    View::search_box(1, 2, "Find a folder", state)"#,
        "state: &fluent_ui::search::SearchBox",
    ),
    sample!(
        ToggleButton,
        Basic,
        "\u{E718}",
        "Keeps a button pressed until toggled off.",
        "Pin and unpin an item",
        128.,
        r#"    use fluent_ui::CommandItem;
    let pinned = false;
    let disabled = false;
    let button = CommandItem::new("Pin", 1)
        .icon("\u{E718}").enabled(!disabled);
    View::stack(12., [
        View::command_toggle(button, pinned),
        View::checkbox("Disable button", 2, disabled),
    ])"#,
    ),
    sample!(
        DropDownButton,
        Basic,
        "\u{E8CB}",
        "Opens a menu of related commands.",
        "Choose a sort order",
        96.,
        r#"    use fluent_ui::CommandItem as Item;
    let sort = Item::new("Sort by", 1).icon("\u{E8CB}");
    View::drop_down_button(sort, [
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
        r#"    use fluent_ui::CommandItem as Item;
    let choices = [
        Item::new("Accent", 3),
        Item::new("Success", 4),
        Item::new("Warning", 5),
    ];
    View::split_button(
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
        r#"    use fluent_ui::CommandItem as Item;
    let actions = [
        Item::new("New", 1).icon("\u{E710}"),
        Item::new("Open", 2).icon("\u{E8E5}"),
        Item::new("Save", 3).icon("\u{E74E}"),
        Item::new("Print", 4).icon("\u{E749}"),
    ];
    let more = Item::new("More commands", 5);
    View::command_bar("File", actions, more, [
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
        r#"    View::items_repeater(
        "messages", "Messages", state,
        |i| i as u64,
        |i| View::list_row(
            format!("Message {}", i + 1), 1, false,
        ).sized(200., if i % 3 == 0 { 52. }
                     else { 36. }),
    ).sized(280., 200.)"#,
        "state: &mut fluent_ui::ItemsRepeater",
    ),
    sample!(
        AutoSuggestBox,
        Basic,
        "\u{E721}",
        "Offers suggestions as you type and cancels stale requests.",
        "Search for a control, then use arrows and Enter",
        168.,
        r#"    View::auto_suggest_box(
        1, 2, "Find a control", state,
        |index| 3 + index as u8,
    )"#,
        "state: &fluent_ui::AutoSuggestBox",
    ),
    sample!(
        TextBox,
        Basic,
        "\u{E70F}",
        "Edits multiple lines of text with selection, undo and IME input.",
        "Write a note and press Enter to insert a new line",
        208.,
        r#"    View::text_box(1, "Notes", editor)
        .sized(320., 112.)"#,
        "editor: &fluent_ui::text::TextEdit",
    ),
    sample!(
        TeachingTip,
        Feedback,
        "\u{E946}",
        "Explains a feature in a pop-up anchored to its control.",
        "Show a tip, try its action or press Esc",
        112.,
        r#"    View::teaching_tip(fluent_ui::TeachingTip {
        trigger: ("Show tip", 1),
        title: "Compact view",
        message: "Fit more rows into the list.",
        action: Some(("Try it", 2)),
        close: ("Close", 3),
    })"#,
    ),
];
