# `fluent-ui`

Native **Windows 11 Fluent Design 2 / WinUI 3** component library for Rust on [NSH](https://github.com/nicer-sh/nsh), shared identically across **Luma** and **CenterDot**.

`fluent-ui` renders pure typed-Rust WinUI 3 controls with Direct2D vector chrome, live Windows system accent color integration, exact `SegoeIcons.ttf` TrueType glyph outlines, and hardware-accelerated motion — with zero webview overhead and zero unused bloat.

---

## Crate Architecture

```text
crates/fluent-ui/
├── Cargo.toml
├── DESIGN.md                     # Official Fluent UI 2 / Fluent UI React v9 design specification
├── README.md                     # Crate guide, token system, component catalog, and examples
└── src/
    ├── lib.rs                    # Top-level modules & ergonomic re-exports
    ├── tokens/                   # Fluent 2 & WinUI 3 Design Token Layer
    │   ├── mod.rs                # Unified re-exports + FLUENT_THEME_JSON
    │   ├── accent.rs             # Single Win32 AccentPalette registry reader (7 slots) & reactive signal
    │   ├── color.rs              # WinUI 3 Light/Dark FluentColors & pixel-buffer FluentPalette
    │   ├── typography.rs         # Segoe UI Variable type ramp (sizes, line heights, font stacks)
    │   ├── shape.rs              # Corner radius scale, stroke scale & WinUI 3 control geometry
    │   ├── spacing.rs            # Fluent 2 2px–32px spacing ladder & component padding tokens
    │   ├── elevation.rs          # Fluent 2 shadow2–shadow64 overlay elevation ladder
    │   └── motion.rs             # WinUI 3 + Fluent 2 durations, curves, springs & presets
    ├── primitives/               # Shared Direct2D Chrome & Glyph Primitives
    │   ├── mod.rs
    │   ├── surface.rs            # Elevation border brushes, Inner/OuterBorderEdge & focus_ring
    │   └── segoe_glyphs.rs       # Cached SegoeIcons.ttf paths & 0°↔180° rotating chevron
    ├── icons/                    # Decoupled Standalone `.svg` & Path Icon System
    │   └── mod.rs                # WinUI 3 IconSource, zero-dep cached SVG parser, paint_icon, icon/icon_colored/icon_sized
    └── components/               # Production WinUI 3 Components (37 component modules)
        ├── mod.rs
        ├── auto_suggest_box.rs   # AutoSuggestBox (query icon + Acrylic suggestion flyout)
        ├── badge.rs              # InfoBadge (Dot, Value pill, Icon across 5 severities)
        ├── breadcrumb_bar.rs     # BreadcrumbBar (interactive path segments + chevron separators)
        ├── button.rs             # Button, ToggleButton, IconButton, ToolTip
        ├── card.rs               # FluentCard, InteractiveCard & FluentCardWithHeader (8px radius)
        ├── checkbox.rs           # CheckBox (2-state, tri-state Indeterminate, disabled)
        ├── color_picker.rs       # ColorPicker inside ContentDialog (HSV spectrum + Value slider)
        ├── combo_box.rs          # ComboBox (Acrylic flyout + animated selection pill)
        ├── command_bar.rs        # CommandBar (AppBarButton, AppBarToggleButton, Separator, overflow)
        ├── date_picker.rs        # CalendarDatePicker (Gregorian calendar grid + Acrylic flyout)
        ├── dialog.rs             # ContentDialog & animated ContentDialogHost
        ├── drop_down_button.rs   # DropDownButton & SplitButton with anchored flyouts
        ├── expander.rs           # WinUI 3 Expander (standalone collapsible header + body)
        ├── flyout.rs             # Flyout surface/trigger & TeachingTip card/overlay
        ├── hyperlink.rs          # HyperlinkButton (accent text link with subtle hover surface)
        ├── info_bar.rs           # InfoBar (Informational, Success, Warning, Error)
        ├── keycap.rs             # Keyboard shortcut keycap pills & chord rows
        ├── list_view.rs          # ListView (single-select & multi-select with selection indicator)
        ├── menu_flyout.rs        # MenuFlyout (Item, Toggle, Radio, Separator, nested SubMenu)
        ├── navigation.rs         # TitleBar, NavigationView pane, ContentSurface, PageContainer
        ├── number_box.rs         # NumberBox (Compact SpinButton + UpDownPopup)
        ├── password_box.rs       # PasswordBox (Peek / Hidden / Visible reveal button)
        ├── person_picture.rs     # PersonPicture (circular initials avatar, silhouette, presence badge)
        ├── pips_pager.rs         # PipsPager (sliding pagination dots + prev/next caret buttons)
        ├── progress.rs           # ProgressBar & ProgressRing (determinate, indeterminate, paused/error)
        ├── radio.rs              # RadioButton & RadioButtons group with roving keyboard focus
        ├── rating_control.rs     # RatingControl (interactive & read-only fractional star ratings)
        ├── scroll_bar.rs         # FluentScrollView (auto-expanding Win11 thin overlay scrollbars)
        ├── segmented.rs          # Segmented (GPU spring sliding-pill control)
        ├── selector_bar.rs       # SelectorBar (horizontal filter bar with sliding bottom indicator)
        ├── settings.rs           # SettingsCard, SettingsExpander, SettingsGroup, SectionHeader, Divider
        ├── slider.rs             # Slider
        ├── tab_view.rs           # TabView (closable/addable tabs joining seamlessly into TabPanel)
        ├── text_box.rs           # TextBox (InnerBorderEdge + curved focus bevel)
        ├── time_picker.rs        # TimePicker (24h/12h segmented trigger + looping wheel flyout)
        ├── toggle_switch.rs      # ToggleSwitch
        └── tree_view.rs          # TreeView (single/multi-select hierarchical tree with chevrons)
```

---

## Fluent 2 Design Token System

All visual constants live in `fluent_ui::tokens` (also re-exported flat at `fluent_ui::tokens::*`), organized along the official Fluent 2 taxonomy:

| Module | Purpose | Highlights |
| --- | --- | --- |
| `tokens::accent` | Live Windows 11 system accent | Single `#[cfg(windows)]` `advapi32::RegGetValueW` reader for `HKCU\...\Explorer\Accent\AccentPalette` (`AccentSlot::Light3`..`Dark3`) + reactive `reactive_accent_color()` subscription |
| `tokens::color` | Semantic Light/Dark palette | `FluentColors` (`text_*`, `text_on_accent_*`, `accent_text_*`, `layer_*`, `surface_*`, `card_*`, `control_*`, `control_alt_*`, `control_strong_stroke_*`, `subtle_*`, `accent_*`, `status_*`, `elevation_border_*`, `focus_stroke_*`, `success`/`caution`/`critical`/`info_bg`, `shadow_*`) + `FluentPalette` |
| `tokens::typography` | Segoe UI Variable type ramp | `TYPE_CAPTION_2` (`10px`) through `TYPE_DISPLAY` (`68px`), paired `LINE_HEIGHT_*`, `FONT_UI` (`Segoe UI Variable`), `FONT_MONO` (`Cascadia Code`), `FONT_ICONS` (`Segoe Fluent Icons`) |
| `tokens::shape` | Radii, strokes & control geometry | `RADIUS_NONE`..`RADIUS_CIRCULAR`, `CONTROL_CORNER_RADIUS` (`4px`), `OVERLAY_CORNER_RADIUS` (`8px`), `STROKE_THIN`..`STROKE_THICKEST` (`1–4px`), `CONTROL_HEIGHT` (`32px`), `CHECKBOX_SIZE`, `RADIO_SIZE`, `PROGRESS_*`, `BADGE_*`, `MENU_ITEM_HEIGHT`, `LIST_ITEM_HEIGHT`, `TAB_ITEM_HEIGHT`, `EXPANDER_HEADER_MIN_HEIGHT`, `SWITCH_*`, `SLIDER_*`, `SETTINGS_*`, `NAV_*` |
| `tokens::spacing` | Fluent 2 spacing ladder | `SPACE_XXS` (`2px`) through `SPACE_XXXL` (`32px`), `CONTROL_PAD_X` (`12px`), `SETTINGS_CARD_PAD_X` (`16px`), `DIALOG_PAD` (`24px`) |
| `tokens::elevation` | Overlay shadow ladder | `FluentElevation` (`ELEVATION_2`..`ELEVATION_64`) for tooltips, flyouts, popovers, and modal dialogs (flat controls carry no drop shadow) |
| `tokens::motion` | Durations, curves & springs | `50ms`–`500ms` ladder (WinUI 3 60Hz core `83`/`167`/`250`/`333ms`), `FAST_OUT_SLOW_IN`, `SLOW_OUT_FAST_IN`, `CURVE_*`, `bezier_easing()`, `switch_spring()`, `slider_thumb_spring()`, `nav_indicator_spring()`, `segmented_spring()`, `page_entrance()`, `expander_reveal()`, `dialog_enter()`, `dialog_exit()`, `scrim_fade()`, `scrim_fade_out()` |

### Native WinUI 3 Desktop vs. Web Fluent 2 (`DESIGN.md`)

`DESIGN.md` documents Microsoft's Fluent 2 / Fluent UI React v9 web specification (`#242424` opaque ink, `#D1D1D1` strokes, `#0F6CBD` static brand blue, `30px` web inputs). Where native **Windows 11 WinUI 3 XAML** (`Common_themeresources_any.xaml`) diverges from web Fluent 2, `fluent-ui` adopts the **Fluent 2 token taxonomy** while prioritizing **pixel-verified Windows 11 desktop parity**:

- **Surfaces & Ink**: Mica-aware translucent desktop brushes (`#000000E4` Light / `#FFFFFFFF` Dark ink, `#FFFFFFB3` / `#FFFFFF0F` control fills, `BackgroundSizing="InnerBorderEdge"` compositing).
- **Accent**: Live Windows `AccentPalette` (`Dark1` Slot 4 in Light, `Light2` Slot 1 in Dark; `Base` Slot 3 for `InfoBar` attention), falling back to Win11 `#005FB8` / `#60CDFF`.
- **Elevation Borders**: Directional `ControlElevationBorderBrush` (bottom bevel in Light, top specular highlight in Dark) and `AccentControlElevationBorderBrush` rendered via Direct2D `EvenOdd` linear gradients in `primitives::surface`.
- **Dimensions & Motion**: `32px` desktop buttons and text inputs, `22px` shadowless Slider thumbs, `68px` `SettingsCard` / `52px` `SettingsExpander` sub-rows, and 60Hz frame-aligned `83`/`167`/`250`/`333ms` timings.

---

## Component Catalog

`fluent-ui` provides **37 production WinUI 3 component modules** shared identically across **Luma** and **CenterDot** and visually audited side-by-side against native Microsoft WinUI 3 controls in Light and Dark themes.

| # | Component Family | Module | Key Exports | WinUI 3 Highlights |
| --- | --- | --- | --- | --- |
| 1 | **Button, ToggleButton, IconButton & ToolTip** | `components::button` | `ButtonVariant`, `fluent_button`, `fluent_button_stretch`, `accent_button`, `subtle_button`, `destructive_button`, `fluent_icon_button`, `fluent_toggle_button`, `fluent_tooltip` | `InnerBorderEdge` / `OuterBorderEdge`, `ControlElevationBorderBrush`, `ButtonPadding=11,5,11,6`, official disabled fills, `16dp` `ToolTip` |
| 2 | **HyperlinkButton** | `components::hyperlink` | `hyperlink_button`, `hyperlink_button_disabled` | `32px` min-height, `4px` corner radius, `SubtleFillColor*` surfaces, live `AccentTextFillColor*` foregrounds, UIA `Link` role |
| 3 | **DropDownButton & SplitButton** | `components::drop_down_button` | `drop_down_button`, `split_button` | All `ButtonVariant` styles, optional leading `16px` icon, `12×12` animated chevron (`+1.875px` press / `-0.75px` bounce-back), `SplitButton` `35px` segments + `1px` divider (`control_stroke_on_accent_tertiary` on Accent) + partial pressed bevel flattening, single-Tab-stop wrapper (`Space`/`Enter`/`Alt+Down`/`F4`), `250ms`/`83ms` anchored flyout |
| 4 | **CheckBox** | `components::checkbox` | `CheckState`, `checkbox`, `checkbox_tri_state`, `checkbox_disabled` | `20×20` box (`InnerBorderEdge` unchecked, `OuterBorderEdge` checked/indeterminate), Direct2D `AnimatedAcceptVisualSource` rounded-cap stroke draw-in (`317ms` `TrimEnd` / `67ms` `TrimStart`), `120px` min-width, `-7,-3,-7,-3` focus adorner, UIA `Checkbox` (`False`/`True`/`Mixed`), click/`Space` (`+`/`-` in 2-state) |
| 5 | **RadioButton & RadioButtons** | `components::radio` | `RadioOption`, `radio_button`, `radio_button_disabled`, `radio_group` | `20×20` ring (`InnerBorderEdge`), `12px` `InnerBorderEdge` inner dot (`12px` rest / `14px` hover / `10px` pressed, `4→10px` `167ms` unchecked pressed bloom, `14px` checked disabled), `8px` row spacing, `120px` min-width, single-Tab-stop clamped roving arrow-key navigation (`Ctrl+Arrow` focus-only) |
| 6 | **ToggleSwitch** | `components::toggle_switch` | `toggle_switch` | `40×20` track, `12px` thumb (`14px` hover, `17×14` pressed stretch), drag physics, hit slop, `ControlFastOutSlowIn` cubic-bezier timing |
| 7 | **Slider** | `components::slider` | `fluent_slider` | `4px` rail, `22×22` shadowless outer thumb + `12px` inner dot bloom/squish, zero-layout GPU `AnimatedValue` continuous drag physics (`bind_translate_x` + `ScaleX`), reactive accent |
| 8 | **NumberBox** | `components::number_box` | `fluent_number_box` | `Compact` mode, `SegoeIcons.ttf` `U+EC8F`/`U+E894`/`U+E70E`/`U+E70D` glyphs, `DeleteButton`, non-focus-stealing `UpDownPopup`, wheel & keyboard stepping |
| 9 | **TextBox** | `components::text_box` | `fluent_text_box`, `SubmitHandler` | `32px` `InnerBorderEdge` shell, resting `2px` bottom gradient, focused `2px` curved accent bevel with zero vertical jump |
| 10 | **PasswordBox** | `components::password_box` | `PasswordRevealMode`, `password_box` | `32px` `InnerBorderEdge` + curved focus bevel, native masked input, `28×24` non-focus-stealing `RevealButton` (`SegoeGlyph::RevealPassword`, gated on focused + typed text + `width > 70px`) with pure hold-to-peek & `Alt+F8`, auto-mask on release/blur/clear |
| 11 | **AutoSuggestBox** | `components::auto_suggest_box` | `auto_suggest_box` | `32px` text shell (`(4,4,0,0)` flush-merged with `(0,0,8,8)` `ELEVATION_32` Acrylic suggestion dropdown, `374px` max height, `36px` pills / `40px` stride), `DeleteButton`/`QueryButton`, `None`-stop Up/Down live preview + `Esc` restore |
| 12 | **ComboBox** | `components::combo_box` | `ComboBoxOption`, `combo_box`, `combo_box_sized` | `InnerBorderEdge` trigger, `U+E70D` chevron, `SurfaceStrokeColorFlyoutBrush` popup, animated `3×16` selection pill |
| 13 | **Segmented** | `components::segmented` | `segmented`, `segmented_reactive`, `segmented_compact` | Custom Fluent-styled GPU sliding-pill segmented control driven by `segmented_spring()` |
| 14 | **ProgressBar & ProgressRing** | `components::progress` | `ProgressState`, `progress_bar`, `progress_bar_indeterminate`, `progress_ring`, `progress_ring_indeterminate` | `3px` rounded pill over `1px` rail (`Running`/`Paused`/`Error` with `750ms`/`333ms` indeterminate pause/error bar slide), Direct2D round-cap `Painter::arc` ring (`32px` default, `0.5px` AA inset, `2000ms` / `1080°` travel / `180°` peak-sweep indeterminate choreography), UIA `Progressbar` |
| 15 | **InfoBadge** | `components::badge` | `BadgeSeverity`, `BadgeKind`, `info_badge`, `badge_dot`, `badge_dot_sized`, `badge_dot_small`, `badge_value`, `badge_icon`, `badge_icon_preset` | `4×4` default dot (`badge_dot`) & custom-sized dots (`badge_dot_sized`), `16px` numeric value pills (`11px` Regular), `16×16` icon badges with `8px` preset `SegoeGlyph` icons (`badge_icon_preset`) across 5 severities |
| 16 | **InfoBar** | `components::info_bar` | `InfoSeverity`, `info_bar` | `Informational`/`Success`/`Warning`/`Error`, `SegoeIcons.ttf` `U+F136` + `U+F13C`–`F13F` badges, live attention accent, `InnerBorderEdge` flush outline |
| 17 | **MenuFlyout** | `components::menu_flyout` | `MenuFlyoutEntry`, `menu_flyout_panel`, `menu_flyout_trigger` | `OverlayCornerRadius=8`, `acrylic_in_app_default()` + `ELEVATION_32` (`+8dp`/submenu tier), `250ms`/`83ms` `MenuPopupThemeTransition` clip reveal/fade, `RadioBullet` (`U+E915`) + optional icon, `400ms` submenu hover open/close delays, `-4px` overlap, full keyboard & stacked `Esc` navigation |
| 18 | **Flyout & TeachingTip** | `components::flyout` | `FlyoutPlacement`, `flyout_surface`, `flyout_trigger`, `TeachingTipSpec`, `teaching_tip_card`, `teaching_tip` | Anchored `Bottom`/`Top`/`Left`/`Right` Acrylic flyouts (`ELEVATION_32`, `456px` max-width, `20px` slide / `83ms` fade), `304–320px` `TeachingTip` (`Top` default, Direct2D `16×8` tail, `surface_tertiary()` / `surface_stroke()`, `300ms`/`200ms` tail-anchored scale, `on_close`, optional `LightDismiss`) |
| 19 | **SelectorBar** | `components::selector_bar` | `SelectorBarItemSpec`, `selector_bar` | `40px` transparent-surface filter items with optional `16px` icon, fixed `16×3px` `accent_default` GPU sliding bottom pill (`167ms` `FAST_OUT_SLOW_IN`), Left/Right/Home/End roving tab navigation |
| 20 | **TabView** | `components::tab_view` | `TabItemSpec`, `tab_view` | `40px` tab strip (`8px` top inset + `32px` equal-width `100–240px` tabs), opaque `surface_tertiary()` active tab with `4px` outward bottom fillets joining `TabPanel`, `32×24` `ChromeClose` & `Add` buttons, `Ctrl+F4`/`Ctrl+Tab`/middle-click |
| 21 | **BreadcrumbBar** | `components::breadcrumb_bar` | `BreadcrumbItem`, `breadcrumb_bar`, `breadcrumb_bar_sized` | `14px` (`TYPE_BODY`) default, transparent-surface interactive ancestor buttons (`text_primary`→`secondary`→`tertiary`), `Regular` current segment (`AccessibilityCurrent::Page`), `12px` `SegoeGlyph::ChevronRightMed` separators, single-Tab-stop roving focus |
| 22 | **NavigationView & TitleBar** | `components::navigation` | `NavItemSpec`, `title_bar`, `title_bar_with_icon`, `navigation_pane`, `content_surface`, `page_container` | `32px` title bar, `188px` left pane, `36px`/`40px` stride, `3×16` `ControlFastOutSlowIn` cubic-bezier indicator pill, `4×4` `InfoBadge`, `8px` top-left `InnerBorderEdge` content surface |
| 23 | **ListView** | `components::list_view` | `ListViewItemSpec`, `list_view`, `list_view_multi` | `40px` stride with `(4,2,4,2)` inset `36px` backplate pill, `3×16px` (or tall-row scaled) `ScaleY` + opacity `SelectionIndicator` (single) or inline `CheckBox` (multi), `SingleSelectionFollowsFocus`, roving Tab stop (`Ctrl+Arrow` focus-only) |
| 24 | **Expander** | `components::expander` | `expander`, `expander_with_header` | Standard WinUI 3 `Expander` (`48px` exact single-line `card_default()` header + `32×32` subtle chevron button + non-toggling trailing slot, `card_secondary()` collapsible body with `48px` min-height and lockstep `333ms`/`167ms` height+clip motion) |
| 25 | **SettingsCard & SettingsExpander** | `components::settings` | `section_header`, `divider`, `settings_group`, `settings_stack`, `settings_card_standalone`, `settings_card`, `settings_sub_row`, `settings_card_with_body`, `settings_expander`, `settings_expander_row` | `68px` cards, `52px` sub-rows (`58px` indent), full-header toggle, zero chevron hover box, smooth `0°↔180°` rotating chevron, lockstep `333ms`/`167ms` height+clip expand/collapse |
| 26 | **ContentDialog** | `components::dialog` | `content_dialog`, `content_dialog_host` | `OverlayCornerRadius=8`, `MinWidth=320`, `MaxWidth=548`, `24px` padding, `1px` `SurfaceStrokeColorDefault` flush outline, `50/50` footer, open/close scale+scrim animations |
| 27 | **ColorPickerDialog** | `components::color_picker` | `ColorPickerLabels`, `color_picker_dialog` | `240×240` Hue×Saturation bitmap + GPU brightness overlay, `44×240` preview bar, `22px` Value slider, `RGB`/`HSV` mode & `#RRGGBB` hex inputs, animated `More` channels |
| 28 | **Keycap** | `components::keycap` | `keycap`, `shortcut_keys` | `22px` shortcut keycap pills with `InnerBorderEdge` + `ControlElevationBorderBrush` bevel & `+`-separated chord layout |
| 29 | **TreeView** | `components::tree_view` | `TreeNode`, `tree_view`, `tree_view_multi` | Hierarchical single- & multi-select tree (`32px` rows, `16px` depth indent, animated `0°↔90°` expand chevron, `3×16px` accent `SelectionIndicator` or inline `CheckBox`, `Left`/`Right`/`Up`/`Down`/roving focus) |
| 30 | **CommandBar** | `components::command_bar` | `CommandBarItem`, `CommandBarLabelPosition`, `command_bar` | `Bottom` (`68×60`), `Right` (`40px`), and `Collapsed` (`40×40` + `ToolTip`) layouts, `AppBarButton`, `AppBarToggleButton`, `1×24px` `AppBarSeparator`, trailing `⋯` overflow `MenuFlyout` |
| 31 | **Card** | `components::card` | `CardVariant`, `fluent_card`, `interactive_card`, `fluent_card_with_header` | `OverlayCornerRadius=8px` Fluent 2 cards (`Default`, `Secondary`, `Elevated` with `ELEVATION_4`, `Subtle`), `InnerBorderEdge` flush stroke, interactive hover/press bevel & keyboard activation |
| 32 | **CalendarDatePicker** | `components::date_picker` | `CalendarDate`, `calendar_date_picker` | `32px` `InnerBorderEdge` trigger + `Calendar` glyph, anchored Acrylic `CalendarView` popup (`42`-cell Gregorian month grid, `Today` ring, selected accent circle, `min_date`/`max_date` bounds, month/year stepping) |
| 33 | **TimePicker** | `components::time_picker` | `ClockFormat`, `ClockTime`, `time_picker` | Segmented `32px` `Hour24`/`Hour12` trigger (`1px` internal dividers), anchored Acrylic `TimePickerFlyout` with looping hour/minute/AM-PM columns, configurable `minute_increment`, accept/dismiss footer |
| 34 | **PersonPicture** | `components::person_picture` | `PresenceStatus`, `person_picture`, `person_picture_with_initials` | Circular `24–96px` avatar (`InnerBorderEdge` + `1px` `card_stroke()`), UTF-8 Latin/CJK initials + `SegoeGlyph::Contact` fallback, deterministic FNV-1a palette, `PresenceStatus` badge with `2px` cutout ring |
| 35 | **RatingControl** | `components::rating_control` | `rating_control`, `rating_control_readonly` | `1–10` `FavoriteStar`/`FavoriteStarFill` stars (`24×24` hit targets), Direct2D fractional clip for read-only half-stars, hover preview, clearable toggle, arrow/`0–9` keys, UIA `Adjustable` |
| 36 | **PipsPager** | `components::pips_pager` | `pips_pager` | Sliding pip viewport (`max_visible_pips` default `5`), `167ms` GPU dot scaling (`6px` active/hover, `4px` normal, `2.5px` overflow edge pips), optional `20×20` caret nav buttons, `Left`/`Right`/`Home`/`End` keys |
| 37 | **FluentScrollView** | `components::scroll_bar` | `ScrollDirection`, `fluent_scroll_view` | `Vertical`/`Horizontal`/`Both` smooth desktop scroll container with Win11 auto-expanding overlay scrollbars (`2px` panning indicator → `6px` pill in `12px` Acrylic track + `8px` step carets, `2000ms` idle auto-hide, thumb drag) |

---

## Usage Examples

### 1. Theme Initialization & Semantic Colors

```rust
use fluent_ui::{FLUENT_THEME_JSON, FluentColors};
use nsh_core::{geometry::px, prelude::*};

// Validate or load the NSH base token JSON aligned with WinUI 3 desktop defaults.
let _base_tokens = nsh_base::tokens_of(Some(FLUENT_THEME_JSON)).expect("valid fluent theme JSON");

// Consume Light/Dark AdaptiveColor tokens directly in typed NSH views.
let surface = view()
    .bg(FluentColors::layer_default())
    .border(px(1.0))
    .border_color(FluentColors::card_stroke())
    .child(text("Hello, Fluent 2").text_color(FluentColors::text_primary()));
```

### 2. Decoupled `.svg` Icons (`IconSource`)

`fluent-ui` does **not** bundle app-specific icons (only internal WinUI 3 control chrome glyphs live in `primitives::segoe_glyphs`). Applications embed their own standalone `.svg` files with `include_str!` (or supply raw SVG path `d` strings) via [`IconSource`]:

- **Supported SVG elements**: `<path>` (`fill`, `fill-rule="evenodd"|"nonzero"`, `stroke`, `stroke-width`, `stroke-linecap`), `<circle>` (fill and/or stroke), `<line>` (stroke, `stroke-width`, `stroke-linecap`), `<rect>` (`rx`/`ry`, fill and/or stroke), plus `<g>` presentation inheritance.
- **`viewBox` aspect scaling**: `viewBox="minX minY w h"` (or fallback `width`/`height`, default `20×20`) translates by `(-minX, -minY)` and scales height to `size` while computing proportional width `size * (w / h)` (e.g. a `30×20` wide icon at `18px` renders at `27×18`).
- **Zero-dependency static cache**: each `&'static str` SVG or path string is parsed and compiled to Direct2D `Path`s **once** per process lifetime (keyed by `(ptr, len)`).

```rust
use fluent_ui::{IconSource, icon, icon_sized, FluentColors};

const SETTINGS_SVG: &str = include_str!("../assets/icons/settings.svg");

// `&'static str` converts directly into `IconSource::Svg`
let nav_icon = icon(SETTINGS_SVG);
let custom_path = icon_sized(
    IconSource::path_with_viewbox("M1 4H5V16H1Z", 30.0, 20.0),
    18.0,
    FluentColors::text_primary(),
);
```

### 3. SettingsExpander with NumberBox & Action Button

```rust
use fluent_ui::{
    ButtonVariant, FluentColors, IconSource, fluent_button, fluent_number_box,
    settings_expander, settings_expander_row,
};
use nsh_core::{geometry::px, prelude::*};

const MONITOR_SVG: IconSource = IconSource::svg(include_str!("../assets/icons/monitor.svg"));

let brightness = signal(75.0_f64);

let card = settings_expander(
    MONITOR_SVG,
    view()
        .flex_col()
        .child(text("Primary Display").text_color(FluentColors::text_primary()))
        .child(text("Adjust hardware luminance").text_color(FluentColors::text_secondary())),
    fluent_number_box(
        112.0,
        0.0,
        100.0,
        5.0,
        || SharedString::from("Brightness percentage"),
        move || brightness.get(),
        move |v| brightness.set(v.clamp(0.0, 100.0)),
        move || brightness.update(|v| *v = (*v - 5.0).clamp(0.0, 100.0)),
        move || brightness.update(|v| *v = (*v + 5.0).clamp(0.0, 100.0)),
    ),
    false,
    move || {
        settings_expander_row(
            "Reset to default (75%)",
            fluent_button(ButtonVariant::Standard, "Reset", false, move || {
                brightness.set(75.0);
            }),
        )
        .into_element()
    },
);
```

### 4. Selection, Progress, Flyout Menus & Expander

```rust
use fluent_ui::{
    BadgeSeverity, ButtonVariant, MenuFlyoutEntry, ProgressState, RadioOption, badge_value,
    checkbox, drop_down_button, expander, menu_flyout_panel, progress_bar, radio_group,
};
use nsh_core::{geometry::px, prelude::*};

let auto_save = signal(true);
let mode = signal(0_u8);
let progress = signal(0.65_f64);
let open = signal(false);

let panel = view()
    .flex_col()
    .gap(px(12.0))
    .child(checkbox("Auto-save", move || auto_save.get(), move |v| auto_save.set(v)))
    .child(radio_group(
        Some("Refresh rate"),
        vec![RadioOption::new(0_u8, "Auto"), RadioOption::new(1_u8, "120 Hz")],
        move || mode.get(),
        move |v| mode.set(v),
    ))
    .child(
        view()
            .flex_row()
            .items_center()
            .gap(px(8.0))
            .child(progress_bar(move || progress.get(), || ProgressState::Running))
            .child(badge_value(3, BadgeSeverity::Attention)),
    )
    .child(drop_down_button("File", ButtonVariant::Standard, None, move |close| {
        menu_flyout_panel(
            vec![
                MenuFlyoutEntry::item_with_shortcut("Save", "Ctrl+S", || {}),
                MenuFlyoutEntry::separator(),
                MenuFlyoutEntry::toggle(
                    "Auto-save",
                    move || auto_save.get(),
                    move |v| auto_save.set(v),
                ),
            ],
            close,
        )
    }))
    .child(expander(text("Advanced options"), open, || {
        text("Hardware-accelerated Direct2D rendering enabled.").into_element()
    }));
```

---

## Accessibility & Motion

- **ARIA Roles & States**: Interactive controls expose semantic NSH accessibility roles (`Button`, `Checkbox`, `Radio`, `Radiogroup`, `Switch`, `Spinbutton`, `Link`, `Progressbar`, `Menu`, `Menuitem`, `TabList`, `Tab`, `TabPanel`, `Navigation`, `Toolbar`, `Tree`, `TreeItem`, `Adjustable`, `Scrollbar`), checked/disabled states, value announcements, and localized accessibility labels.
- **Keyboard Focus Visuals**: Controls share `fluent_ui::primitives::surface::focus_ring`, rendering WinUI 3's two-tone focus indicator (`2px` `FocusStrokeColorOuter` + `1px` `FocusStrokeColorInner` offset) exclusively on `:focus-visible`.
- **Windows Reduce Motion**: Animated components (`ContentDialogHost`, `SettingsExpander`, `Expander`, `ColorPickerDialog`, `PageContainer`, `NavigationView`, `SelectorBar`, `RadioButton`, `ProgressBar`, `ProgressRing`, `MenuFlyout`, `Flyout`, `TreeView`, `CommandBar`, `PipsPager`, `FluentScrollView`) observe NSH's `reduce_motion()` signal and snap instantaneously to target states when Windows visual animations are disabled.

---

## Testing & Verification

Run the crate's unit tests (token monotonicity, Windows `AccentPalette` decoding, Direct2D chrome gradients, `SegoeIcons.ttf` & `IconSource` SVG parsing/caching, and component math):

```powershell
cargo test -p fluent-ui --locked
```

Run full workspace linting and tests with warnings denied:

```powershell
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --all-targets --locked
```
