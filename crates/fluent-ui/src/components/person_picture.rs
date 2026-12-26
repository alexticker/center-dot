//! Official Microsoft WinUI 3 `PersonPicture` / Fluent 2 Avatar (`PersonPicture.xaml` &
//! `PersonPicture_themeresources.xaml`).
//!
//! Fidelity guarantees:
//! - Circular `size × size` avatar (`48px` default when `size <= 0.0` or non-finite, clamped to
//!   `24px..=96px`) rendered with Direct2D `InnerBorderEdge` interior fill and crisp `1px`
//!   `EvenOdd` `CardStrokeColorDefault` outer ring (`PersonPictureEllipseStrokeThickness = 1`,
//!   `PersonPictureEllipseFillStrokeBrush = CardStrokeColorDefaultBrush`).
//! - Smart UTF-8-safe initials extraction ([`extract_initials`]):
//!   - Multi-word Latin names -> uppercase first + last initial (e.g. `"Alex Ticker"` -> `"AT"`).
//!   - Single-word Latin names -> uppercase first initial (e.g. `"Alex"` -> `"A"`).
//!   - CJK names -> last 1–2 characters (e.g. `"张三"` -> `"张三"`, `"李小明"` -> `"小明"`,
//!     `"王"` -> `"王"`).
//!   - Empty, whitespace-only, or pure-symbol/emoji strings -> empty string, falling back cleanly
//!     to a centered [`SegoeGlyph::Contact`] (`U+E77B`, `50%` avatar diameter).
//! - Default neutral WinUI 3 `PersonPictureEllipseFill` (`#E5E5E5` Light / `#454545` Dark) with
//!   `FontWeight::NORMAL` initials in `TextFillColorPrimary` (while [`person_picture_with_initials`]
//!   still supports explicit `Option<AdaptiveColor>` overrides for custom colored avatars).
//! - Optional bottom-right [`PresenceStatus`] indicator dot (`~28%` of avatar size, minimum `8px`,
//!   surrounded by a crisp `2px` cutout border ring matching `SolidBackgroundFillColorBase`).

use crate::{
    primitives::{
        segoe_glyphs::{SegoeGlyph, paint_segoe_glyph},
        surface::paint_inner_border_edge_chrome,
    },
    tokens::{FluentColors, STROKE_THICK},
};
use nsh_core::{
    AccessibilityRole,
    color::{rgb, rgba},
    element::{
        AdaptiveColor, FontWeight, IntoReactive, Painter, Reactive, canvas, color as resolve_color,
    },
    geometry::{Bounds, Point, Size, px},
    prelude::*,
};

/// Default avatar diameter in DIPs when callers pass `size <= 0.0` or non-finite.
const DEFAULT_AVATAR_SIZE: f32 = 48.0;
/// Minimum supported avatar diameter in DIPs.
const MIN_AVATAR_SIZE: f32 = 24.0;
/// Maximum supported avatar diameter in DIPs.
const MAX_AVATAR_SIZE: f32 = 96.0;
/// WinUI 3 `PersonPicture.xaml` font-size ratio (`40px` at `96px` diameter ≈ `0.417`).
const INITIALS_FONT_RATIO: f32 = 40.0 / 96.0;
/// Slightly tighter font ratio for 2-character CJK initials so wide ideographs sit cleanly inside.
const CJK_TWO_CHAR_FONT_RATIO: f32 = 0.34;
/// Compact font ratio for 2-character CJK initials on small avatars (`size <= 38px`).
const CJK_TWO_CHAR_SMALL_AVATAR_THRESHOLD: f32 = 38.0;
const CJK_TWO_CHAR_SMALL_FONT_RATIO: f32 = 0.31;
/// Minimum readable initials font size in DIPs.
const MIN_INITIALS_FONT_SIZE: f32 = 10.0;
/// Fallback [`SegoeGlyph::Contact`] ratio (`~50%` of avatar diameter).
const CONTACT_GLYPH_RATIO: f32 = 0.5;
/// Presence indicator dot diameter ratio (`~28%` of avatar diameter, minimum `8px`).
const PRESENCE_DOT_RATIO: f32 = 0.28;
/// Minimum presence indicator inner dot diameter in DIPs.
const PRESENCE_DOT_MIN_SIZE: f32 = 8.0;
/// Crisp `2px` cutout border ring thickness around the presence dot.
const PRESENCE_RING_THICKNESS: f32 = STROKE_THICK;

/// Fluent 2 deterministic avatar surface palette (Light pastel / Dark deep tint pairs).
///
/// Every pair is calibrated for >= 7:1 contrast against `TextFillColorPrimary`
/// (`#000000E4` Light / `#FFFFFFFF` Dark).
#[allow(dead_code)]
const AVATAR_PALETTE: [(u32, u32); 10] = [
    (0xD6E4FF, 0x1C3A5E), // Cornflower / Blue
    (0xCEF0EC, 0x184342), // Teal
    (0xD4F0D7, 0x1F4324), // Forest / Green
    (0xF3D9F0, 0x4B2547), // Berry / Plum
    (0xE3DDFB, 0x332B59), // Orchid / Lavender
    (0xFADBD8, 0x562528), // Cranberry / Red
    (0xFCE2CE, 0x54321E), // Peach / Pumpkin
    (0xF9EECC, 0x4D3D19), // Gold / Marigold
    (0xDCE6F0, 0x2A394A), // Steel / Slate
    (0xD3F0E6, 0x1B4439), // Seafoam
];

/// Presence badge status displayed at the bottom-right corner of a [`person_picture`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PresenceStatus {
    None,
    Available,
    Away,
    Busy,
    DoNotDisturb,
    Offline,
}

impl PresenceStatus {
    /// Returns the semantic Fluent 2 status color for this presence, or `None` when absent.
    #[inline]
    fn indicator_color(self) -> Option<AdaptiveColor> {
        match self {
            Self::None => None,
            Self::Available => Some(FluentColors::status_success()),
            Self::Away => Some(FluentColors::status_caution()),
            Self::Busy | Self::DoNotDisturb => Some(FluentColors::status_critical()),
            Self::Offline => Some(FluentColors::status_neutral()),
        }
    }

    /// Human-readable status text appended to the avatar's UIA accessibility label.
    #[inline]
    const fn accessibility_text(self) -> Option<&'static str> {
        match self {
            Self::None => None,
            Self::Available => Some("Available"),
            Self::Away => Some("Away"),
            Self::Busy => Some("Busy"),
            Self::DoNotDisturb => Some("Do not disturb"),
            Self::Offline => Some("Offline"),
        }
    }
}

/// Resolves an avatar diameter (`48px` when `size <= 0.0` or non-finite, clamped `24..=96`).
#[inline]
fn resolve_avatar_size(size: f32) -> f32 {
    if !size.is_finite() || size <= 0.0 {
        DEFAULT_AVATAR_SIZE
    } else {
        size.clamp(MIN_AVATAR_SIZE, MAX_AVATAR_SIZE)
    }
}

/// Computes the presence indicator inner dot diameter (`~28%` of avatar size, minimum `8px`).
#[inline]
fn presence_dot_size(avatar_size: f32) -> f32 {
    (avatar_size * PRESENCE_DOT_RATIO)
        .round()
        .max(PRESENCE_DOT_MIN_SIZE)
}

/// Returns `true` if `c` is a CJK ideograph, Kana, or Hangul syllable.
#[inline]
fn is_cjk(c: char) -> bool {
    matches!(
        c,
        '\u{3400}'..='\u{4DBF}'
            | '\u{4E00}'..='\u{9FFF}'
            | '\u{F900}'..='\u{FAFF}'
            | '\u{3040}'..='\u{309F}'
            | '\u{30A0}'..='\u{30FF}'
            | '\u{AC00}'..='\u{D7AF}'
            | '\u{20000}'..='\u{2A6DF}'
    )
}

/// UTF-8-safe smart initials extraction matching WinUI 3 / Fluent 2 avatar conventions:
/// - Empty, whitespace-only, or pure-punctuation/emoji strings return `""` (triggering the
///   [`SegoeGlyph::Contact`] silhouette fallback).
/// - CJK names (no Latin letters) return the last 1–2 CJK characters (e.g. `"张三"` -> `"张三"`,
///   `"李小明"` -> `"小明"`, `"王"` -> `"王"`).
/// - Latin / alphabetic multi-word names return the uppercase first initial of the first word and
///   last word (e.g. `"Alex Ticker"` -> `"AT"`, `"Alex Middle Ticker"` -> `"AT"`).
/// - Single-word Latin names return the uppercase first alphanumeric character (`"Alex"` -> `"A"`).
pub(crate) fn extract_initials(name: &str) -> String {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return String::new();
    }

    let has_cjk = trimmed.chars().any(is_cjk);
    let has_non_cjk_alnum = trimmed.chars().any(|c| c.is_alphanumeric() && !is_cjk(c));

    // Pure CJK name (e.g. "张三", "李小明", "张 小明"): take the last 1-2 CJK characters.
    if has_cjk && !has_non_cjk_alnum {
        let cjk_chars: Vec<char> = trimmed.chars().filter(|&c| is_cjk(c)).collect();
        let start = cjk_chars.len().saturating_sub(2);
        return cjk_chars[start..].iter().collect();
    }

    // Collect the first alphanumeric character of each whitespace-delimited token.
    let word_initials: Vec<char> = trimmed
        .split_whitespace()
        .filter_map(|word| word.chars().find(|c| c.is_alphanumeric()))
        .collect();

    match word_initials.as_slice() {
        [] => String::new(),
        [only] => only.to_uppercase().collect(),
        [first, .., last] => {
            let mut out = String::with_capacity(4);
            for c in first.to_uppercase() {
                out.push(c);
            }
            for c in last.to_uppercase() {
                out.push(c);
            }
            out
        }
    }
}

/// Official WinUI 3 neutral `PersonPictureEllipseFill` (`#E5E5E5` Light / `#454545` Dark).
#[inline]
pub(crate) fn default_ellipse_fill() -> AdaptiveColor {
    AdaptiveColor::new(rgba(0xE5E5E5FF), rgba(0x454545FF))
}

/// Deterministic 64-bit FNV-1a hash (stable across Rust toolchains and target platforms).
#[allow(dead_code)]
#[inline]
fn fnv1a_64(input: &str) -> u64 {
    const OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
    const PRIME: u64 = 0x0000_0100_0000_01b3;
    let mut hash = OFFSET_BASIS;
    for byte in input.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(PRIME);
    }
    hash
}

/// Deterministically selects a Fluent 2 avatar surface fill for `key`, or WinUI 3's
/// `ControlAltFillColorQuarternary` (`PersonPictureEllipseFillThemeBrush`) when empty.
#[allow(dead_code)]
pub(crate) fn deterministic_avatar_color(key: &str) -> AdaptiveColor {
    let trimmed = key.trim();
    if trimmed.is_empty() {
        return FluentColors::control_alt_quarternary();
    }
    let idx = (fnv1a_64(trimmed) as usize) % AVATAR_PALETTE.len();
    let (light_hex, dark_hex) = AVATAR_PALETTE[idx];
    AdaptiveColor::new(rgb(light_hex), rgb(dark_hex))
}

/// Computes the initials font size scaled proportionally to `avatar_size`.
#[inline]
fn initials_font_size(avatar_size: f32, initials: &str) -> f32 {
    let cjk_pair = initials.chars().count() >= 2 && initials.chars().any(is_cjk);
    let ratio = if cjk_pair {
        if avatar_size <= CJK_TWO_CHAR_SMALL_AVATAR_THRESHOLD {
            CJK_TWO_CHAR_SMALL_FONT_RATIO
        } else {
            CJK_TWO_CHAR_FONT_RATIO
        }
    } else {
        INITIALS_FONT_RATIO
    };
    (avatar_size * ratio).round().max(MIN_INITIALS_FONT_SIZE)
}

/// Builds a reactive getter `Memo<SharedString>` from an [`IntoReactive<SharedString>`].
fn reactive_shared_string(input: impl IntoReactive<SharedString>) -> Memo<SharedString> {
    let r = input.into_reactive();
    computed(move || match &r {
        Reactive::Static(s) => s.clone(),
        Reactive::Bound(f) => f(),
    })
}

/// Renders the optional bottom-right [`PresenceStatus`] circular indicator dot with a crisp `2px`
/// surface-colored cutout border ring (plus a subtle centered bar for `DoNotDisturb`).
fn presence_badge(avatar_size: f32, presence: PresenceStatus) -> impl IntoElement {
    let Some(status_color) = presence.indicator_color() else {
        return view().hidden().into_element();
    };
    let dot = presence_dot_size(avatar_size);
    let total = dot + PRESENCE_RING_THICKNESS * 2.0;
    let is_dnd = presence == PresenceStatus::DoNotDisturb;

    let badge_canvas = canvas(move || {
        let cutout = resolve_color(FluentColors::surface_base());
        let fill = resolve_color(status_color);
        let outer = Bounds::new(
            Point::new(px(0.0), px(0.0)),
            Size::new(px(total), px(total)),
        );
        let inner = Bounds::new(
            Point::new(px(PRESENCE_RING_THICKNESS), px(PRESENCE_RING_THICKNESS)),
            Size::new(px(dot), px(dot)),
        );
        let mut p = Painter::new()
            .begin_path()
            .round_rect(outer, px(total * 0.5))
            .fill_color(cutout)
            .fill()
            .begin_path()
            .round_rect(inner, px(dot * 0.5))
            .fill_color(fill)
            .fill();

        if is_dnd {
            let bar_w = (dot * 0.55).max(4.0);
            let bar_h = (dot * 0.18).clamp(1.5, 2.5);
            let bar_x = (total - bar_w) * 0.5;
            let bar_y = (total - bar_h) * 0.5;
            p = p
                .begin_path()
                .round_rect(
                    Bounds::new(
                        Point::new(px(bar_x), px(bar_y)),
                        Size::new(px(bar_w), px(bar_h)),
                    ),
                    px(bar_h * 0.5),
                )
                .fill_color(resolve_color(FluentColors::text_on_accent_primary()))
                .fill();
        }
        p
    })
    .size(px(total))
    .pointer_events(PointerEvents::None);

    view()
        .absolute()
        .right(px(-1.0))
        .bottom(px(-1.0))
        .size(px(total))
        .pointer_events(PointerEvents::None)
        .child(badge_canvas)
        .into_element()
}

/// Core WinUI 3 `PersonPicture` layout shared by [`person_picture`] and
/// [`person_picture_with_initials`].
fn person_picture_inner(
    initials_memo: Memo<SharedString>,
    bg_memo: Memo<AdaptiveColor>,
    a11y_label_memo: Memo<SharedString>,
    size: f32,
    presence: PresenceStatus,
) -> impl IntoElement {
    let eff_size = resolve_avatar_size(size);
    let glyph_size = (eff_size * CONTACT_GLYPH_RATIO).round().max(12.0);
    let has_initials = computed(move || !initials_memo.get().is_empty());

    // Direct2D InnerBorderEdge circular fill + crisp 1px CardStrokeColorDefault ring.
    let circle_chrome = canvas(move || {
        let fill = resolve_color(bg_memo.get());
        let stroke = resolve_color(FluentColors::card_stroke());
        paint_inner_border_edge_chrome(
            Painter::new(),
            eff_size,
            eff_size,
            eff_size * 0.5,
            fill,
            stroke,
        )
    })
    .absolute()
    .inset(px(0.0))
    .size(px(eff_size))
    .pointer_events(PointerEvents::None);

    // Centered initials label (shown when non-empty).
    let initials_label = text(move || initials_memo.get())
        .text_size(move || px(initials_font_size(eff_size, initials_memo.get().as_str())))
        .font_weight(FontWeight::NORMAL)
        .text_color(FluentColors::text_primary())
        .pointer_events(PointerEvents::None)
        .style_when(move || !has_initials.get(), |s| s.hidden());

    // Centered WinUI 3 Contact silhouette fallback (shown when initials are empty).
    let fallback_glyph = canvas(move || {
        paint_segoe_glyph(
            SegoeGlyph::Contact,
            glyph_size,
            resolve_color(FluentColors::text_primary()),
        )
    })
    .size(px(glyph_size))
    .pointer_events(PointerEvents::None)
    .style_when(move || has_initials.get(), |s| s.hidden());

    let avatar_body = view()
        .relative()
        .size(px(eff_size))
        .rounded_full()
        .overflow_hidden()
        .items_center()
        .justify_center()
        .pointer_events(PointerEvents::None)
        .child(circle_chrome)
        .child(initials_label)
        .child(fallback_glyph);

    let mut root = view()
        .relative()
        .size(px(eff_size))
        .flex_shrink(0.0)
        .accessible(true)
        .role(AccessibilityRole::Image)
        .label(move || a11y_label_memo.get())
        .child(avatar_body);

    if presence != PresenceStatus::None {
        root = root.child(presence_badge(eff_size, presence));
    }

    root
}

/// Official WinUI 3 `PersonPicture` / Fluent 2 Avatar driven by a user's `display_name`.
///
/// Automatically extracts smart Latin/CJK initials (falling back to [`SegoeGlyph::Contact`] when
/// empty), uses WinUI 3's neutral `PersonPictureEllipseFill`, and optionally renders a
/// bottom-right [`PresenceStatus`] badge.
pub fn person_picture(
    display_name: impl IntoReactive<SharedString>,
    size: f32,
    presence: PresenceStatus,
) -> impl IntoElement {
    let name_memo = reactive_shared_string(display_name);
    let initials_memo = computed(move || SharedString::from(extract_initials(&name_memo.get())));
    let bg_memo = computed(default_ellipse_fill);
    let a11y_label_memo = computed(move || {
        let name = name_memo.get();
        let trimmed = name.trim();
        match (trimmed.is_empty(), presence.accessibility_text()) {
            (true, None) => SharedString::new_static("Person"),
            (true, Some(status)) => SharedString::from(format!("Person, {status}")),
            (false, None) => SharedString::from(trimmed.to_owned()),
            (false, Some(status)) => SharedString::from(format!("{trimmed}, {status}")),
        }
    });

    person_picture_inner(initials_memo, bg_memo, a11y_label_memo, size, presence)
}

/// Official WinUI 3 `PersonPicture` / Fluent 2 Avatar with explicit `initials` and optional
/// custom `bg_color` override (defaults to WinUI 3's neutral `PersonPictureEllipseFill` when
/// `None`).
pub fn person_picture_with_initials(
    initials: impl IntoReactive<SharedString>,
    size: f32,
    bg_color: Option<AdaptiveColor>,
    presence: PresenceStatus,
) -> impl IntoElement {
    let raw_initials = reactive_shared_string(initials);
    let initials_memo = computed(move || SharedString::from(raw_initials.get().trim().to_owned()));
    let bg_memo = computed(move || bg_color.unwrap_or_else(default_ellipse_fill));
    let a11y_label_memo = computed(move || {
        let init = initials_memo.get();
        match (init.is_empty(), presence.accessibility_text()) {
            (true, None) => SharedString::new_static("Person"),
            (true, Some(status)) => SharedString::from(format!("Person, {status}")),
            (false, None) => init,
            (false, Some(status)) => SharedString::from(format!("{init}, {status}")),
        }
    });

    person_picture_inner(initials_memo, bg_memo, a11y_label_memo, size, presence)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extract_initials_handles_english_names() {
        assert_eq!(extract_initials("Alex Ticker"), "AT");
        assert_eq!(extract_initials("alex middle ticker"), "AT");
        assert_eq!(extract_initials("  Jane   Doe  "), "JD");
        assert_eq!(extract_initials("Alex"), "A");
        assert_eq!(extract_initials("a"), "A");
        assert_eq!(extract_initials("Émile Zola"), "ÉZ");
    }

    #[test]
    fn extract_initials_handles_cjk_names_safely() {
        assert_eq!(extract_initials("张三"), "张三");
        assert_eq!(extract_initials("李小明"), "小明");
        assert_eq!(extract_initials("欧阳修远"), "修远");
        assert_eq!(extract_initials("王"), "王");
        assert_eq!(extract_initials(" 张 小明 "), "小明");
    }

    #[test]
    fn extract_initials_handles_empty_whitespace_and_emoji_without_panic() {
        assert_eq!(extract_initials(""), "");
        assert_eq!(extract_initials("   \t\n  "), "");
        assert_eq!(extract_initials("😀"), "");
        assert_eq!(extract_initials("🚀 🌟"), "");
        assert_eq!(extract_initials("---"), "");
        assert_eq!(extract_initials("Alex 🚀"), "A");
        assert_eq!(extract_initials("🚀 Alex Ticker 🎉"), "AT");
    }

    #[test]
    fn deterministic_avatar_color_is_stable_and_handles_empty() {
        let c1 = deterministic_avatar_color("Alex Ticker");
        let c2 = deterministic_avatar_color("Alex Ticker");
        let c3 = deterministic_avatar_color("  Alex Ticker  ");
        assert_eq!(c1, c2);
        assert_eq!(c1, c3);

        // Empty falls back to WinUI 3 ControlAltFillColorQuarternary.
        assert_eq!(
            deterministic_avatar_color(""),
            FluentColors::control_alt_quarternary()
        );
        assert_eq!(
            deterministic_avatar_color("   "),
            FluentColors::control_alt_quarternary()
        );

        // Distinct names spread across the palette.
        let distinct: std::collections::HashSet<_> = [
            "Alice",
            "Bob",
            "Charlie",
            "Diana",
            "Eve",
            "Frank",
            "Grace",
            "Heidi",
            "Ivan",
            "Judy",
            "张三",
            "李小明",
        ]
        .iter()
        .map(|n| deterministic_avatar_color(n))
        .collect();
        assert!(distinct.len() >= 4);
    }

    #[test]
    fn avatar_and_presence_geometry_clamping() {
        assert_eq!(resolve_avatar_size(0.0), 48.0);
        assert_eq!(resolve_avatar_size(-12.0), 48.0);
        assert_eq!(resolve_avatar_size(f32::NAN), 48.0);
        assert_eq!(resolve_avatar_size(12.0), 24.0);
        assert_eq!(resolve_avatar_size(48.0), 48.0);
        assert_eq!(resolve_avatar_size(200.0), 96.0);

        assert_eq!(presence_dot_size(24.0), 8.0);
        assert_eq!(presence_dot_size(48.0), 13.0);
        assert_eq!(presence_dot_size(96.0), 27.0);

        assert!(PresenceStatus::None.indicator_color().is_none());
        assert_eq!(
            PresenceStatus::Available.indicator_color(),
            Some(FluentColors::status_success())
        );
        assert_eq!(
            PresenceStatus::Away.indicator_color(),
            Some(FluentColors::status_caution())
        );
        assert_eq!(
            PresenceStatus::Busy.indicator_color(),
            Some(FluentColors::status_critical())
        );
        assert_eq!(
            PresenceStatus::DoNotDisturb.indicator_color(),
            Some(FluentColors::status_critical())
        );
        assert_eq!(
            PresenceStatus::Offline.indicator_color(),
            Some(FluentColors::status_neutral())
        );

        assert_eq!(
            default_ellipse_fill(),
            AdaptiveColor::new(rgba(0xE5E5E5FF), rgba(0x454545FF))
        );
        assert_eq!(initials_font_size(36.0, "张伟"), 11.0);
        assert_eq!(initials_font_size(48.0, "晓明"), 16.0);
        assert_eq!(initials_font_size(48.0, "AT"), 20.0);
    }
}
