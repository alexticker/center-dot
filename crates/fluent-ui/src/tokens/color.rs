//! Official Microsoft WinUI 3 Light & Dark semantic color tokens (`Common_themeresources_any.xaml`)
//! backed by live Windows system accent slots ([`super::accent`]) and Fluent 2 (`DESIGN.md`)
//! elevation shadow alpha tokens.
//!
//! Where web Fluent 2 (`DESIGN.md`) and native Windows 11 WinUI 3 diverge (e.g., web opaque
//! `#242424`/`#D1D1D1`/`#0F6CBD` vs desktop Mica-translucent ink/fills/strokes and live Windows
//! `AccentPalette` Slot 4/1 with `#005FB8`/`#60CDFF` fallback), WinUI 3 desktop parity takes
//! precedence.

use super::accent::{AccentSlot, accent_fill_default, accent_slots_or, system_attention_accent};
use nsh_core::{
    color::{Hsla, rgb, rgba},
    element::AdaptiveColor,
};

/// Returns `c` with overridden Light and Dark alpha channels.
#[inline]
pub fn with_alpha(c: AdaptiveColor, light_a: f32, dark_a: f32) -> AdaptiveColor {
    AdaptiveColor::new(
        Hsla {
            a: light_a,
            ..c.light
        },
        Hsla {
            a: dark_a,
            ..c.dark
        },
    )
}

/// Official Microsoft WinUI 3 semantic color tokens (`AdaptiveColor` Light/Dark pairs).
pub struct FluentColors;

impl FluentColors {
    // ── Text Fill Colors ─────────────────────────────────────────────────
    /// `TextFillColorPrimary`: `#000000E4` Light / `#FFFFFFFF` Dark.
    pub fn text_primary() -> AdaptiveColor {
        AdaptiveColor::new(rgba(0x000000E4), rgba(0xFFFFFFFF))
    }

    /// `TextFillColorSecondary`: `#0000009E` Light / `#FFFFFFC5` Dark.
    pub fn text_secondary() -> AdaptiveColor {
        AdaptiveColor::new(rgba(0x0000009E), rgba(0xFFFFFFC5))
    }

    /// `TextFillColorTertiary`: `#00000072` Light / `#FFFFFF8B` Dark.
    pub fn text_tertiary() -> AdaptiveColor {
        AdaptiveColor::new(rgba(0x00000072), rgba(0xFFFFFF8B))
    }

    /// `TextFillColorDisabled`: `#0000005C` Light / `#FFFFFF5D` Dark.
    pub fn text_disabled() -> AdaptiveColor {
        AdaptiveColor::new(rgba(0x0000005C), rgba(0xFFFFFF5D))
    }

    /// `TextFillColorInverse` (`Common_themeresources_any.xaml`): `#FFFFFFFF` Light / `#000000E4` Dark.
    /// Used for status glyphs inside `InfoBar` severity badges.
    pub fn text_inverse() -> AdaptiveColor {
        AdaptiveColor::new(rgba(0xFFFFFFFF), rgba(0x000000E4))
    }

    /// `TextOnAccentFillColorPrimary`: `#FFFFFFFF` Light / `#000000FF` Dark.
    pub fn text_on_accent() -> AdaptiveColor {
        AdaptiveColor::new(rgba(0xFFFFFFFF), rgba(0x000000FF))
    }

    /// `TextOnAccentFillColorPrimary`: `#FFFFFFFF` Light / `#000000FF` Dark.
    pub fn text_on_accent_primary() -> AdaptiveColor {
        Self::text_on_accent()
    }

    /// `TextOnAccentFillColorSecondary`: `#FFFFFFB3` Light / `#00000080` Dark.
    pub fn text_on_accent_secondary() -> AdaptiveColor {
        AdaptiveColor::new(rgba(0xFFFFFFB3), rgba(0x00000080))
    }

    /// `TextOnAccentFillColorDisabled` (`Common_themeresources_any.xaml`):
    /// `#FFFFFFFF` Light / `#FFFFFF87` Dark.
    pub fn text_on_accent_disabled() -> AdaptiveColor {
        AdaptiveColor::new(rgba(0xFFFFFFFF), rgba(0xFFFFFF87))
    }

    // ── Accent Text Fill Colors (`Common_themeresources_any.xaml`) ───────
    /// `AccentTextFillColorPrimary`: `SystemAccentColorDark2` (Light) /
    /// `SystemAccentColorLight3` (Dark), used by resting `HyperlinkButton`.
    pub fn accent_text_primary() -> AdaptiveColor {
        accent_slots_or(
            AccentSlot::Dark2,
            AccentSlot::Light3,
            AdaptiveColor::new(rgb(0x00458A), rgb(0x99EBFF)),
        )
    }

    /// `AccentTextFillColorSecondary`: `SystemAccentColorDark3` (Light) /
    /// `SystemAccentColorLight3` (Dark), used by hovered `HyperlinkButton`.
    pub fn accent_text_secondary() -> AdaptiveColor {
        accent_slots_or(
            AccentSlot::Dark3,
            AccentSlot::Light3,
            AdaptiveColor::new(rgb(0x002B5C), rgb(0x99EBFF)),
        )
    }

    /// `AccentTextFillColorTertiary`: `SystemAccentColorDark1` (Light) /
    /// `SystemAccentColorLight2` (Dark), used by pressed `HyperlinkButton`.
    pub fn accent_text_tertiary() -> AdaptiveColor {
        accent_slots_or(
            AccentSlot::Dark1,
            AccentSlot::Light2,
            Self::fallback_accent(),
        )
    }

    /// `AccentTextFillColorDisabled` (`Common_themeresources_any.xaml`):
    /// `#0000005C` Light / `#FFFFFF5D` Dark.
    pub fn accent_text_disabled() -> AdaptiveColor {
        AdaptiveColor::new(rgba(0x0000005C), rgba(0xFFFFFF5D))
    }

    // ── Layer, Card & Surface Fill Colors (WinUI 3 two-layer Mica) ───────
    /// `LayerFillColorDefault`: Win11 Settings content pane layered over Mica.
    pub fn layer_default() -> AdaptiveColor {
        AdaptiveColor::new(rgba(0xFFFFFF80), rgba(0x3A3A3A4C))
    }

    /// `LayerFillColorAlt`: alternate elevated layer over Mica (`Common_themeresources_any.xaml`).
    pub fn layer_alt() -> AdaptiveColor {
        AdaptiveColor::new(rgba(0xFFFFFFFF), rgba(0xFFFFFF0D))
    }

    /// `LayerOnAcrylicFillColorDefault` (`Common_themeresources_any.xaml`):
    /// `#40FFFFFF` Light / `#09FFFFFF` Dark.
    pub fn layer_on_acrylic_default() -> AdaptiveColor {
        AdaptiveColor::new(rgba(0xFFFFFF40), rgba(0xFFFFFF09))
    }

    /// `LayerOnMicaBaseAltFillColorDefault` (`Common_themeresources_any.xaml:68,278`):
    /// `#B3FFFFFF` (`0xFFFFFFB3`) Light / `#733A3A3A` (`0x3A3A3A73`) Dark (`TabView` inactive pressed).
    pub fn layer_on_mica_base_alt_default() -> AdaptiveColor {
        AdaptiveColor::new(rgba(0xFFFFFFB3), rgba(0x3A3A3A73))
    }

    /// `LayerOnMicaBaseAltFillColorSecondary` (`Common_themeresources_any.xaml:67,277`):
    /// `#0A000000` (`0x0000000A`) Light / `#0FFFFFFF` (`0xFFFFFF0F`) Dark (`TabView` inactive hover).
    pub fn layer_on_mica_base_alt_secondary() -> AdaptiveColor {
        AdaptiveColor::new(rgba(0x0000000A), rgba(0xFFFFFF0F))
    }

    /// `SolidBackgroundFillColorBase`: primary opaque desktop canvas (`#F3F3F3` Light / `#202020` Dark).
    pub fn surface_base() -> AdaptiveColor {
        AdaptiveColor::new(rgba(0xF3F3F3FF), rgba(0x202020FF))
    }

    /// `SolidBackgroundFillColorSecondary`: crisp preview/diagram surface.
    pub fn surface_preview() -> AdaptiveColor {
        AdaptiveColor::new(rgba(0xF3F3F3FF), rgba(0x1C1C1CFF))
    }

    /// `SolidBackgroundFillColorTertiary`: elevated opaque surface (`#F9F9F9` Light / `#282828` Dark).
    pub fn surface_tertiary() -> AdaptiveColor {
        AdaptiveColor::new(rgba(0xF9F9F9FF), rgba(0x282828FF))
    }

    /// `SolidBackgroundFillColorQuarternary`: flyout/dialog opaque surface (`#FFFFFF` Light / `#2C2C2C` Dark).
    pub fn surface_quarternary() -> AdaptiveColor {
        AdaptiveColor::new(rgba(0xFFFFFFFF), rgba(0x2C2C2CFF))
    }

    /// `AcrylicInAppFillColorDefaultBrush` / `AcrylicBackgroundFillColorDefaultBrush` opaque
    /// fallback (`#FCFCFC` Light / `#2C2C2C` Dark): non-blurred fallback contexts.
    pub fn acrylic_in_app_default() -> AdaptiveColor {
        AdaptiveColor::new(rgba(0xFCFCFCFF), rgba(0x2C2C2CFF))
    }

    /// Translucent tint veil for live Direct2D In-App Acrylic frosted glass
    /// (`AcrylicInAppFillColorDefaultBrush` over `D2D1GaussianBlur`):
    /// `#FCFCFCD1` (~82% opaque `#FCFCFC`) Light / `#2C2C2CD1` (~82% opaque `#2C2C2C`) Dark,
    /// calibrated to match WinUI 3 `Common_themeresources_any.xaml` LuminosityOpacity + TintOpacity.
    pub fn acrylic_in_app_tint() -> AdaptiveColor {
        AdaptiveColor::new(rgba(0xFCFCFCD1), rgba(0x2C2C2CD1))
    }

    /// `CardBackgroundFillColorDefault`: WinUI 3 `SettingsCard` surface.
    pub fn card_default() -> AdaptiveColor {
        AdaptiveColor::new(rgba(0xFFFFFFB3), rgba(0xFFFFFF0D))
    }

    /// `CardBackgroundFillColorSecondary`: indented `SettingsExpander` sub-row.
    pub fn card_secondary() -> AdaptiveColor {
        AdaptiveColor::new(rgba(0xF6F6F680), rgba(0xFFFFFF08))
    }

    // ── Stroke & Elevation Border Colors ─────────────────────────────────
    /// `CardStrokeColorDefault`: 1px border around cards and content layer.
    pub fn card_stroke() -> AdaptiveColor {
        AdaptiveColor::new(rgba(0x0000000F), rgba(0x00000019))
    }

    /// `SurfaceStrokeColorDefault` (`Common_themeresources_any.xaml` lines 50 & 260):
    /// `#66757575` Light & Dark (`ContentDialog` & `TeachingTip` outer border).
    pub fn surface_stroke() -> AdaptiveColor {
        AdaptiveColor::new(rgba(0x75757566), rgba(0x75757566))
    }

    /// `SurfaceStrokeColorFlyoutBrush` (`Common_themeresources_any.xaml` lines 49 & 244):
    /// Light `#0F000000`, Dark `#33000000` (ToolTip, ComboBox popup, NumberBox popup).
    pub fn surface_stroke_flyout() -> AdaptiveColor {
        AdaptiveColor::new(rgba(0x0000000F), rgba(0x00000033))
    }

    /// `DividerStrokeColorDefault`: 1px horizontal divider inside card groups.
    pub fn divider_stroke() -> AdaptiveColor {
        AdaptiveColor::new(rgba(0x0000000F), rgba(0xFFFFFF15))
    }

    // ── Control Fill & Stroke Colors ─────────────────────────────────────
    /// `ControlFillColorDefault`: resting Button, TextBox, ComboBox surface.
    pub fn control_default() -> AdaptiveColor {
        AdaptiveColor::new(rgba(0xFFFFFFB3), rgba(0xFFFFFF0F))
    }

    /// `ControlFillColorSecondary`: hover Button, TextBox, ComboBox surface.
    pub fn control_secondary() -> AdaptiveColor {
        AdaptiveColor::new(rgba(0xF9F9F980), rgba(0xFFFFFF15))
    }

    /// `ControlFillColorTertiary`: pressed Button, TextBox, ComboBox surface.
    pub fn control_tertiary() -> AdaptiveColor {
        AdaptiveColor::new(rgba(0xF9F9F94D), rgba(0xFFFFFF08))
    }

    /// `ControlFillColorDisabled` (`Common_themeresources_any.xaml`).
    pub fn control_disabled() -> AdaptiveColor {
        AdaptiveColor::new(rgba(0xF9F9F94D), rgba(0xFFFFFF0B))
    }

    /// `ControlAltFillColorTransparent` (`Common_themeresources_any.xaml`):
    /// `#00FFFFFF` Light / `#00FFFFFF` Dark.
    pub fn control_alt_transparent() -> AdaptiveColor {
        AdaptiveColor::new(rgba(0xFFFFFF00), rgba(0xFFFFFF00))
    }

    /// `ControlAltFillColorSecondary` (`ToggleSwitchFillOff` & `CheckBox` unchecked fill).
    pub fn control_alt_secondary() -> AdaptiveColor {
        AdaptiveColor::new(rgba(0x00000006), rgba(0x00000019))
    }

    /// `ControlAltFillColorTertiary` (`ToggleSwitchFillOffPointerOver` & `CheckBox` hover fill).
    pub fn control_alt_tertiary() -> AdaptiveColor {
        AdaptiveColor::new(rgba(0x0000000F), rgba(0xFFFFFF0B))
    }

    /// `ControlAltFillColorQuarternary` (`ToggleSwitchFillOffPressed` & `CheckBox` pressed fill).
    pub fn control_alt_quarternary() -> AdaptiveColor {
        AdaptiveColor::new(rgba(0x00000018), rgba(0xFFFFFF12))
    }

    /// `ControlAltFillColorDisabled` (`Common_themeresources_any.xaml`):
    /// `#00FFFFFF` Light / `#00FFFFFF` Dark.
    pub fn control_alt_disabled() -> AdaptiveColor {
        AdaptiveColor::new(rgba(0xFFFFFF00), rgba(0xFFFFFF00))
    }

    /// `ControlFillColorInputActive`: focused TextBox / NumberBox fill.
    pub fn control_input_active() -> AdaptiveColor {
        AdaptiveColor::new(rgba(0xFFFFFFFF), rgba(0x1E1E1EB3))
    }

    /// `ControlStrongFillColorDefault`: slider rail & strong indicator fills.
    pub fn control_strong() -> AdaptiveColor {
        AdaptiveColor::new(rgba(0x00000072), rgba(0xFFFFFF8B))
    }

    /// `ControlStrongStrokeColorDefault`: ToggleSwitch Off outline, CheckBox/Radio border & TextBox bottom edge.
    pub fn control_strong_stroke() -> AdaptiveColor {
        Self::control_strong_stroke_default()
    }

    /// `ControlStrongStrokeColorDefault` (`Common_themeresources_any.xaml`):
    /// `#72000000` Light / `#8BFFFFFF` Dark.
    pub fn control_strong_stroke_default() -> AdaptiveColor {
        AdaptiveColor::new(rgba(0x00000072), rgba(0xFFFFFF8B))
    }

    /// `ControlStrongStrokeColorDisabled` (`Common_themeresources_any.xaml`):
    /// `#37000000` Light / `#28FFFFFF` Dark.
    pub fn control_strong_stroke_disabled() -> AdaptiveColor {
        AdaptiveColor::new(rgba(0x00000037), rgba(0xFFFFFF28))
    }

    /// `ControlStrokeColorDefault`: `#0F000000` Light / `#12FFFFFF` Dark.
    pub fn control_stroke_default() -> AdaptiveColor {
        AdaptiveColor::new(rgba(0x0000000F), rgba(0xFFFFFF12))
    }

    /// `ControlStrokeColorSecondary`: `#29000000` Light / `#18FFFFFF` Dark.
    pub fn control_stroke_secondary() -> AdaptiveColor {
        AdaptiveColor::new(rgba(0x00000029), rgba(0xFFFFFF18))
    }

    /// `ControlStrokeColorOnAccentDefault`: `#14FFFFFF` Light & Dark.
    pub fn control_stroke_on_accent() -> AdaptiveColor {
        AdaptiveColor::new(rgba(0xFFFFFF14), rgba(0xFFFFFF14))
    }

    /// `ControlStrokeColorOnAccentSecondary` (`Common_themeresources_any.xaml` lines 40 & 235):
    /// Light `#66000000`, Dark `#23000000`.
    pub fn control_stroke_on_accent_secondary() -> AdaptiveColor {
        AdaptiveColor::new(rgba(0x00000066), rgba(0x00000023))
    }

    /// `ControlStrokeColorOnAccentTertiary` (`Common_themeresources_any.xaml:43,253`):
    /// `#37000000` (`0x00000037`) Light & Dark (`SplitButton` checked/accent divider).
    pub fn control_stroke_on_accent_tertiary() -> AdaptiveColor {
        AdaptiveColor::new(rgba(0x00000037), rgba(0x00000037))
    }

    /// Legacy alias for `ControlStrokeColorOnAccentSecondary` bottom bevel.
    pub fn control_stroke_on_accent_bottom() -> AdaptiveColor {
        Self::control_stroke_on_accent_secondary()
    }

    /// Top 1px stop of `ControlElevationBorderBrush` (`Common_themeresources_any.xaml`):
    /// - Light (`ScaleY="-1"`): `ControlStrokeColorDefault` (`#0F000000`)
    /// - Dark (unflipped): `ControlStrokeColorSecondary` (`#18FFFFFF`)
    pub fn elevation_border_top() -> AdaptiveColor {
        AdaptiveColor::new(
            Self::control_stroke_default().light,
            Self::control_stroke_secondary().dark,
        )
    }

    /// Bottom 1px stop of `ControlElevationBorderBrush` (`Common_themeresources_any.xaml`):
    /// - Light (`ScaleY="-1"`): `ControlStrokeColorSecondary` (`#29000000`)
    /// - Dark (unflipped): `ControlStrokeColorDefault` (`#12FFFFFF`)
    pub fn elevation_border_bottom() -> AdaptiveColor {
        AdaptiveColor::new(
            Self::control_stroke_secondary().light,
            Self::control_stroke_default().dark,
        )
    }

    // ── Keyboard Focus Visual Strokes (`Common_themeresources_any.xaml`) ──
    /// `FocusStrokeColorOuter`: high-contrast 2px outer keyboard focus stroke.
    pub fn focus_stroke_outer() -> AdaptiveColor {
        AdaptiveColor::new(rgba(0x000000E4), rgba(0xFFFFFFFF))
    }

    /// `FocusStrokeColorInner`: 1px contrasting inner focus stroke offset.
    pub fn focus_stroke_inner() -> AdaptiveColor {
        AdaptiveColor::new(rgba(0xFFFFFFB3), rgba(0x000000B3))
    }

    // ── Subtle Fill Colors (Nav items, Subtle buttons, ComboBox items) ───
    /// `SubtleFillColorTransparent` (`Common_themeresources_any.xaml`):
    /// `#00FFFFFF` Light / `#00FFFFFF` Dark.
    pub fn subtle_transparent() -> AdaptiveColor {
        AdaptiveColor::new(rgba(0xFFFFFF00), rgba(0xFFFFFF00))
    }

    /// `SubtleFillColorSecondary` (`Common_themeresources_any.xaml` lines 26 & 218):
    /// Light `#09000000`, Dark `#0FFFFFFF`.
    pub fn subtle_secondary() -> AdaptiveColor {
        AdaptiveColor::new(rgba(0x00000009), rgba(0xFFFFFF0F))
    }

    /// `SubtleFillColorTertiary`: Light `#06000000`, Dark `#0AFFFFFF`.
    pub fn subtle_tertiary() -> AdaptiveColor {
        AdaptiveColor::new(rgba(0x00000006), rgba(0xFFFFFF0A))
    }

    /// `SubtleFillColorDisabled` (`Common_themeresources_any.xaml`):
    /// `#00FFFFFF` Light / `#00FFFFFF` Dark.
    pub fn subtle_disabled() -> AdaptiveColor {
        AdaptiveColor::new(rgba(0xFFFFFF00), rgba(0xFFFFFF00))
    }

    // ── Accent Fill Colors (Live Windows AccentPalette + Win11 Blue Fallback) ─
    /// Fallback Microsoft WinUI 3 blue accent (`#005FB8` Light / `#60CDFF` Dark).
    pub fn fallback_accent() -> AdaptiveColor {
        AdaptiveColor::new(rgba(0x005FB8FF), rgba(0x60CDFFFF))
    }

    /// `AccentFillColorDefault`: official Windows `SystemAccentColorDark1` (Slot 4, Light) and
    /// `SystemAccentColorLight2` (Slot 1, Dark), matching `Common_themeresources_any.xaml` 1:1.
    pub fn accent_default() -> AdaptiveColor {
        accent_fill_default(Self::fallback_accent())
    }

    /// `SystemFillColorAttentionBrush`: official Windows `SystemAccentColor` (Slot 3, Light) and
    /// `SystemAccentColorLight2` (Slot 1, Dark), used for `InfoBar` Informational badges.
    pub fn accent_attention() -> AdaptiveColor {
        system_attention_accent()
    }

    /// `AccentFillColorDisabled`: official neutral gray (`#37000000` Light / `#28FFFFFF` Dark).
    pub fn accent_disabled() -> AdaptiveColor {
        AdaptiveColor::new(rgba(0x00000037), rgba(0xFFFFFF28))
    }

    /// `AccentFillColorSecondary` (~90% opacity hover state).
    pub fn accent_secondary() -> AdaptiveColor {
        with_alpha(Self::accent_default(), 0.90, 0.90)
    }

    /// `AccentFillColorTertiary` (~80% opacity active/pressed state).
    pub fn accent_tertiary() -> AdaptiveColor {
        with_alpha(Self::accent_default(), 0.80, 0.80)
    }

    /// Subtle translucent accent wash for badges & recording states.
    pub fn accent_subtle() -> AdaptiveColor {
        with_alpha(Self::accent_default(), 0.11, 0.16)
    }

    // ── Control-Specific Surfaces ────────────────────────────────────────
    /// `ControlSolidFillColorDefault`: Slider & ColorPicker outer thumb cap.
    pub fn slider_thumb_outer() -> AdaptiveColor {
        AdaptiveColor::new(rgba(0xFFFFFFFF), rgba(0x454545FF))
    }

    /// Opaque visual equivalent of `ToggleSwitchKnobFillOff` (`TextFillColorSecondary`)
    /// composited over a Win11 `SettingsCard` Off track so multi-cap pills render seam-free.
    pub fn toggle_knob_off() -> AdaptiveColor {
        AdaptiveColor::new(rgb(0x5D5D5D), rgb(0xCECECE))
    }

    pub fn segmented_trough() -> AdaptiveColor {
        AdaptiveColor::new(rgba(0x00000007), rgba(0x00000026))
    }

    pub fn segmented_active() -> AdaptiveColor {
        AdaptiveColor::new(rgba(0xFFFFFFFF), rgba(0xFFFFFF18))
    }

    pub fn dialog_surface() -> AdaptiveColor {
        AdaptiveColor::new(rgba(0xFFFFFFFF), rgba(0x2C2C2CFF))
    }

    pub fn dialog_footer() -> AdaptiveColor {
        AdaptiveColor::new(rgba(0xF3F3F3FF), rgba(0x202020FF))
    }

    /// `SmokeFillColorDefault`: modal backdrop scrim.
    pub fn smoke_scrim() -> AdaptiveColor {
        AdaptiveColor::new(rgba(0x0000004D), rgba(0x00000066))
    }

    pub fn keycap_bg() -> AdaptiveColor {
        AdaptiveColor::new(rgba(0xFFFFFFCC), rgba(0xFFFFFF12))
    }

    /// Adaptive elevation shadow tint approximating WinUI 3 `ToolTip` `16dp` `ThemeShadow`.
    pub fn tooltip_shadow() -> AdaptiveColor {
        AdaptiveColor::new(rgba(0x0000001A), rgba(0x00000036))
    }

    /// Adaptive elevation shadow tint approximating WinUI 3 `NumberBox`/`Flyout` `16dp` `ThemeShadow`.
    pub fn flyout_shadow() -> AdaptiveColor {
        AdaptiveColor::new(rgba(0x00000024), rgba(0x00000045))
    }

    // ── System Status Colors (InfoBar, InfoBadge & ProgressBar) ──────────
    /// `SystemFillColorAttentionBrush` (`InfoBadge` Attention & `InfoBar` Informational):
    /// `SystemAccentColor` (Light) / `SystemAccentColorLight2` (Dark).
    pub fn status_attention() -> AdaptiveColor {
        Self::accent_attention()
    }

    /// `SystemFillColorSuccessBrush` (`InfoBadge` Success): `#0F7B0F` Light / `#6CCB5F` Dark.
    pub fn status_success() -> AdaptiveColor {
        Self::success()
    }

    /// `SystemFillColorCautionBrush` (`InfoBadge` Caution & `ProgressBar` Paused):
    /// `#9D5D00` Light / `#FCE100` Dark.
    pub fn status_caution() -> AdaptiveColor {
        Self::caution()
    }

    /// `SystemFillColorCriticalBrush` (`InfoBadge` Critical & `ProgressBar` Error):
    /// `#C42B1C` Light / `#FF99A4` Dark.
    pub fn status_critical() -> AdaptiveColor {
        Self::critical()
    }

    /// `SystemFillColorSolidNeutralBrush` (`Common_themeresources_any.xaml` &
    /// `InfoBadge_themeresources.xaml` Informational): `#8A8A8A` Light / `#9D9D9D` Dark.
    pub fn status_neutral() -> AdaptiveColor {
        AdaptiveColor::new(rgb(0x8A8A8A), rgb(0x9D9D9D))
    }

    pub fn success() -> AdaptiveColor {
        AdaptiveColor::new(rgb(0x0F7B0F), rgb(0x6CCB5F))
    }

    pub fn success_bg() -> AdaptiveColor {
        AdaptiveColor::new(rgb(0xDFF6DD), rgb(0x393D1B))
    }

    pub fn caution() -> AdaptiveColor {
        AdaptiveColor::new(rgb(0x9D5D00), rgb(0xFCE100))
    }

    pub fn caution_bg() -> AdaptiveColor {
        AdaptiveColor::new(rgb(0xFFF4CE), rgb(0x433519))
    }

    pub fn critical() -> AdaptiveColor {
        AdaptiveColor::new(rgb(0xC42B1C), rgb(0xFF99A4))
    }

    /// Hover fill for destructive action buttons.
    pub fn critical_secondary() -> AdaptiveColor {
        AdaptiveColor::new(rgb(0xB32619), rgb(0xFFAAB3))
    }

    /// Pressed fill for destructive action buttons.
    pub fn critical_tertiary() -> AdaptiveColor {
        AdaptiveColor::new(rgb(0x9E2115), rgb(0xE88893))
    }

    pub fn critical_bg() -> AdaptiveColor {
        AdaptiveColor::new(rgb(0xFDE7E9), rgb(0x442726))
    }

    pub fn critical_subtle() -> AdaptiveColor {
        AdaptiveColor::new(rgba(0xC42B1C14), rgba(0xFF99A41F))
    }

    /// `SystemFillColorAttentionBackground` (`Common_themeresources_any.xaml`):
    /// `#80F6F6F6` (`rgba(0xF6F6F680)`) Light / `#08FFFFFF` (`rgba(0xFFFFFF08)`) Dark.
    pub fn info_bg() -> AdaptiveColor {
        AdaptiveColor::new(rgba(0xF6F6F680), rgba(0xFFFFFF08))
    }

    // ── Elevation Shadow Alphas (WinUI 3 desktop `ThemeShadow` calibrated) ──
    /// `colorNeutralShadowAmbient`: `rgba(0,0,0,0.063)` Light / `rgba(0,0,0,0.141)` Dark.
    pub fn shadow_ambient() -> AdaptiveColor {
        AdaptiveColor::new(rgba(0x00000010), rgba(0x00000024))
    }

    /// `colorNeutralShadowKey`: `rgba(0,0,0,0.102)` Light / `rgba(0,0,0,0.220)` Dark.
    pub fn shadow_key() -> AdaptiveColor {
        AdaptiveColor::new(rgba(0x0000001A), rgba(0x00000038))
    }

    /// `colorNeutralShadowAmbientLighter`: `rgba(0,0,0,0.035)` Light / `rgba(0,0,0,0.078)` Dark.
    pub fn shadow_ambient_lighter() -> AdaptiveColor {
        AdaptiveColor::new(rgba(0x00000009), rgba(0x00000014))
    }

    /// `colorNeutralShadowKeyLighter`: `rgba(0,0,0,0.047)` Light / `rgba(0,0,0,0.102)` Dark.
    pub fn shadow_key_lighter() -> AdaptiveColor {
        AdaptiveColor::new(rgba(0x0000000C), rgba(0x0000001A))
    }

    /// `colorNeutralShadowAmbientDarker`: `rgba(0,0,0,0.20)` Light / `rgba(0,0,0,0.40)` Dark.
    pub fn shadow_ambient_darker() -> AdaptiveColor {
        AdaptiveColor::new(rgba(0x00000033), rgba(0x00000066))
    }

    /// `colorNeutralShadowKeyDarker`: `rgba(0,0,0,0.24)` Light / `rgba(0,0,0,0.48)` Dark.
    pub fn shadow_key_darker() -> AdaptiveColor {
        AdaptiveColor::new(rgba(0x0000003D), rgba(0x0000007A))
    }
}

/// Raw `0xRRGGBB` semantic palette for pixel-buffer renderers (diagrams, thumbnails).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FluentPalette {
    pub success: u32,
    pub caution: u32,
    pub critical: u32,
    pub text_secondary: u32,
}

impl FluentPalette {
    pub const LIGHT: Self = Self {
        success: 0x0F7B0F,
        caution: 0x9D5D00,
        critical: 0xC42B1C,
        text_secondary: 0x616161,
    };

    pub const DARK: Self = Self {
        success: 0x6CCB5F,
        caution: 0xFCE100,
        critical: 0xFF99A4,
        text_secondary: 0xC5C5C5,
    };

    pub const fn for_dark(dark: bool) -> Self {
        if dark { Self::DARK } else { Self::LIGHT }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fluent2_shadow_alpha_ladder_is_monotonic() {
        let amb_l = FluentColors::shadow_ambient_lighter();
        let amb = FluentColors::shadow_ambient();
        let amb_d = FluentColors::shadow_ambient_darker();
        assert!(amb_l.light.a < amb.light.a && amb.light.a < amb_d.light.a);
        assert!(amb_l.dark.a < amb.dark.a && amb.dark.a < amb_d.dark.a);
        assert!(amb.light.a < amb.dark.a);

        let key_l = FluentColors::shadow_key_lighter();
        let key = FluentColors::shadow_key();
        let key_d = FluentColors::shadow_key_darker();
        assert!(key_l.light.a < key.light.a && key.light.a < key_d.light.a);
        assert!(key_l.dark.a < key.dark.a && key.dark.a < key_d.dark.a);
        assert!(key.light.a < key.dark.a);
    }

    #[test]
    fn winui3_desktop_verified_tokens_preserved() {
        let fallback = FluentColors::fallback_accent();
        assert_eq!(fallback.light, Hsla::from(rgba(0x005FB8FF)));
        assert_eq!(fallback.dark, Hsla::from(rgba(0x60CDFFFF)));

        assert_eq!(
            FluentColors::text_inverse().light,
            Hsla::from(rgba(0xFFFFFFFF))
        );
        assert_eq!(
            FluentColors::text_inverse().dark,
            Hsla::from(rgba(0x000000E4))
        );

        assert_eq!(FluentColors::info_bg().light, Hsla::from(rgba(0xF6F6F680)));
        assert_eq!(FluentColors::info_bg().dark, Hsla::from(rgba(0xFFFFFF08)));

        assert_eq!(
            FluentColors::control_disabled().light,
            Hsla::from(rgba(0xF9F9F94D))
        );
        assert_eq!(
            FluentColors::control_disabled().dark,
            Hsla::from(rgba(0xFFFFFF0B))
        );

        assert_eq!(
            FluentColors::accent_disabled().light,
            Hsla::from(rgba(0x00000037))
        );
        assert_eq!(
            FluentColors::accent_disabled().dark,
            Hsla::from(rgba(0xFFFFFF28))
        );

        assert_eq!(
            FluentColors::text_on_accent_disabled().light,
            Hsla::from(rgba(0xFFFFFFFF))
        );
        assert_eq!(
            FluentColors::text_on_accent_disabled().dark,
            Hsla::from(rgba(0xFFFFFF87))
        );

        assert_eq!(
            FluentColors::surface_base().light,
            Hsla::from(rgba(0xF3F3F3FF))
        );
        assert_eq!(
            FluentColors::surface_base().dark,
            Hsla::from(rgba(0x202020FF))
        );
        assert_eq!(
            FluentColors::layer_alt().light,
            Hsla::from(rgba(0xFFFFFFFF))
        );
        assert_eq!(FluentColors::layer_alt().dark, Hsla::from(rgba(0xFFFFFF0D)));

        assert_eq!(
            FluentColors::layer_on_acrylic_default().light,
            Hsla::from(rgba(0xFFFFFF40))
        );
        assert_eq!(
            FluentColors::layer_on_acrylic_default().dark,
            Hsla::from(rgba(0xFFFFFF09))
        );

        assert_eq!(
            FluentColors::layer_on_mica_base_alt_default().light,
            Hsla::from(rgba(0xFFFFFFB3))
        );
        assert_eq!(
            FluentColors::layer_on_mica_base_alt_default().dark,
            Hsla::from(rgba(0x3A3A3A73))
        );
        assert_eq!(
            FluentColors::layer_on_mica_base_alt_secondary().light,
            Hsla::from(rgba(0x0000000A))
        );
        assert_eq!(
            FluentColors::layer_on_mica_base_alt_secondary().dark,
            Hsla::from(rgba(0xFFFFFF0F))
        );
        assert_eq!(
            FluentColors::acrylic_in_app_default().light,
            Hsla::from(rgba(0xFCFCFCFF))
        );
        assert_eq!(
            FluentColors::acrylic_in_app_default().dark,
            Hsla::from(rgba(0x2C2C2CFF))
        );
        assert_eq!(
            FluentColors::acrylic_in_app_tint().light,
            Hsla::from(rgba(0xFCFCFCD1))
        );
        assert_eq!(
            FluentColors::acrylic_in_app_tint().dark,
            Hsla::from(rgba(0x2C2C2CD1))
        );
        assert!(FluentColors::acrylic_in_app_tint().light.a < 0.86);
        assert!(FluentColors::acrylic_in_app_tint().light.a > 0.78);
        assert!(FluentColors::acrylic_in_app_tint().dark.a < 0.86);
        assert!(FluentColors::acrylic_in_app_tint().dark.a > 0.78);

        assert_eq!(
            FluentColors::surface_tertiary().light,
            Hsla::from(rgba(0xF9F9F9FF))
        );
        assert_eq!(
            FluentColors::surface_tertiary().dark,
            Hsla::from(rgba(0x282828FF))
        );
        assert_eq!(
            FluentColors::surface_stroke().light,
            Hsla::from(rgba(0x75757566))
        );
        assert_eq!(
            FluentColors::surface_stroke().dark,
            Hsla::from(rgba(0x75757566))
        );
        assert_eq!(
            FluentColors::control_stroke_on_accent_tertiary().light,
            Hsla::from(rgba(0x00000037))
        );
        assert_eq!(
            FluentColors::control_stroke_on_accent_tertiary().dark,
            Hsla::from(rgba(0x00000037))
        );

        assert_eq!(
            FluentColors::control_alt_transparent().light,
            Hsla::from(rgba(0xFFFFFF00))
        );
        assert_eq!(
            FluentColors::control_alt_disabled().dark,
            Hsla::from(rgba(0xFFFFFF00))
        );
        assert_eq!(
            FluentColors::control_strong_stroke_default(),
            FluentColors::control_strong_stroke()
        );
        assert_eq!(
            FluentColors::control_strong_stroke_disabled().light,
            Hsla::from(rgba(0x00000037))
        );
        assert_eq!(
            FluentColors::control_strong_stroke_disabled().dark,
            Hsla::from(rgba(0xFFFFFF28))
        );

        assert_eq!(
            FluentColors::subtle_transparent().light,
            Hsla::from(rgba(0xFFFFFF00))
        );
        assert_eq!(
            FluentColors::subtle_disabled().dark,
            Hsla::from(rgba(0xFFFFFF00))
        );

        assert_eq!(
            FluentColors::text_on_accent_primary(),
            FluentColors::text_on_accent()
        );
        assert_eq!(
            FluentColors::text_on_accent_secondary().light,
            Hsla::from(rgba(0xFFFFFFB3))
        );
        assert_eq!(
            FluentColors::text_on_accent_secondary().dark,
            Hsla::from(rgba(0x00000080))
        );

        assert_eq!(
            FluentColors::accent_text_disabled().light,
            Hsla::from(rgba(0x0000005C))
        );
        assert_eq!(
            FluentColors::accent_text_disabled().dark,
            Hsla::from(rgba(0xFFFFFF5D))
        );

        assert_eq!(FluentColors::status_success(), FluentColors::success());
        assert_eq!(FluentColors::status_caution(), FluentColors::caution());
        assert_eq!(FluentColors::status_critical(), FluentColors::critical());
        assert_eq!(
            FluentColors::status_neutral().light,
            Hsla::from(rgb(0x8A8A8A))
        );
        assert_eq!(
            FluentColors::status_neutral().dark,
            Hsla::from(rgb(0x9D9D9D))
        );
    }
}
