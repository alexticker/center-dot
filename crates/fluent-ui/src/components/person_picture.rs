//! Official Microsoft WinUI 3 `PersonPicture` / Fluent 2 Avatar (`PersonPicture.xaml`,
//! `PersonPicture_themeresources.xaml`, `PersonPicture.cpp`, `InitialsGenerator.cpp`).
//!
//! Fidelity guarantees:
//! - Circular `size × size` avatar (`48px` default when `size <= 0.0` or non-finite, clamped to
//!   `24px..=96px`) rendered with Direct2D `InnerBorderEdge` interior fill and crisp `1px`
//!   `EvenOdd` `CardStrokeColorDefault` outer ring (`PersonPictureEllipseStrokeThickness = 1`,
//!   `PersonPictureEllipseFillStrokeBrush = CardStrokeColorDefaultBrush`) inside a `1px`-padded
//!   Direct2D canvas so per-primitive AA never flat-clips at the 4 cardinal points.
//! - Smart UTF-8-safe, zero-intermediate-`Vec` initials extraction ([`extract_initials`]) matching
//!   WinUI 3 `InitialsGenerator.cpp`:
//!   - Strips trailing org/role brackets (`"John Smith (OSG)"` -> `"JS"`) matching
//!     `InitialsGenerator::StripTrailingBrackets`.
//!   - Preserves Unicode combining diacritical marks (`"e\u{0301}mile zola"` -> `"E\u{0301}Z"`)
//!     matching `InitialsGenerator::GetFirstFullCharacter`.
//!   - Multi-word Latin/standard names -> uppercase first + last initial (`"Alex Ticker"` -> `"AT"`).
//!   - Single-word Latin/standard names -> uppercase first initial (`"Alex"` -> `"A"`).
//!   - Non-`Standard` scripts per `InitialsGenerator::GetCharacterType` — `Symbolic` (CJK
//!     ideographs, Kana, Hangul) and `Glyph` (Arabic, Hebrew, Devanagari/Indic, Thai, Lao) —
//!     as well as empty, whitespace/bidi-only, or pure-symbol/emoji strings -> empty string,
//!     falling back cleanly to a centered, AA-padded [`SegoeGlyph::Contact`] (`U+E77B`, `42%`
//!     avatar diameter per `PersonPicture.cpp:600`) while preserving the full display name for UIA
//!     accessibility. Callers who explicitly want CJK initials can pass them via
//!     [`person_picture_with_initials`].
//! - Default neutral WinUI 3 `PersonPictureEllipseFillThemeBrush`
//!   (`ControlAltFillColorQuarternary`) with `FontWeight::SEMIBOLD` initials (`PersonPicture.xaml:11`)
//!   in `TextFillColorPrimary` (while [`person_picture_with_initials`] supports explicit
//!   `Option<AdaptiveColor>` overrides for custom colored avatars).
//! - Optional bottom-right [`PresenceStatus`] badge (`~28%` of avatar size, minimum `8px`,
//!   surrounded by a crisp `2px` `SolidBackgroundFillColorBase` cutout ring with `1px` AA bleed
//!   pad, centered horizontal bar for `DoNotDisturb`, and hollow `EvenOdd` ring for `Offline`).
//! - Non-focusable (`focusable(false)`, `pointer_events(PointerEvents::None)`) with Windows UIA
//!   `AccessibilityRole::Image` and `display_name` + presence accessible label.

use crate::{
    primitives::{
        segoe_glyphs::SegoeGlyph,
        surface::{paint_inner_border_edge_chrome, pick_theme},
    },
    tokens::{FluentColors, STROKE_THICK},
};
use nsh_core::{
    AccessibilityRole,
    canvas::FillRule,
    color::rgb,
    element::{AdaptiveColor, FontWeight, IntoReactive, Painter, Reactive, canvas, dark},
    geometry::{Bounds, Point, Size, px},
    prelude::*,
};

/// Default avatar diameter in DIPs when callers pass `size <= 0.0` or non-finite.
const DEFAULT_AVATAR_SIZE: f32 = 48.0;
/// Minimum supported avatar diameter in DIPs.
const MIN_AVATAR_SIZE: f32 = 24.0;
/// Maximum supported avatar diameter in DIPs.
const MAX_AVATAR_SIZE: f32 = 96.0;
/// `1px` canvas bleed pad on all sides so Direct2D per-primitive AA never flat-clips circular
/// rings or full-em-box glyphs at the 4 cardinal points against the canvas axis-aligned clip rect.
const AVATAR_AA_PAD: f32 = 1.0;
/// WinUI 3 `PersonPicture.xaml` font-size ratio (`40px` at `96px` diameter ≈ `0.417`).
const INITIALS_FONT_RATIO: f32 = 40.0 / 96.0;
/// Slightly tighter font ratio for 2-character CJK initials so wide ideographs sit cleanly inside.
const CJK_TWO_CHAR_FONT_RATIO: f32 = 0.34;
/// Compact font ratio for 2-character CJK initials on small avatars (`size <= 38px`).
const CJK_TWO_CHAR_SMALL_AVATAR_THRESHOLD: f32 = 38.0;
const CJK_TWO_CHAR_SMALL_FONT_RATIO: f32 = 0.31;
/// Minimum readable Latin / 1-char initials font size in DIPs.
const MIN_INITIALS_FONT_SIZE: f32 = 10.0;
/// Minimum compact font size in DIPs for 2-char CJK on small (`24px`) avatars or 3+ char custom
/// initials so glyph corners never touch the circular border.
const MIN_COMPACT_INITIALS_FONT_SIZE: f32 = 8.0;
/// Fallback [`SegoeGlyph::Contact`] ratio matching WinUI 3 `PersonPicture.cpp:600` (`0.42` of
/// avatar diameter).
const CONTACT_GLYPH_RATIO: f32 = 0.42;
/// Minimum fallback [`SegoeGlyph::Contact`] diameter in DIPs.
const CONTACT_GLYPH_MIN_SIZE: f32 = 10.0;
/// Presence indicator dot diameter ratio (`~28%` of avatar diameter, minimum `8px`).
const PRESENCE_DOT_RATIO: f32 = 0.28;
/// Minimum presence indicator inner dot diameter in DIPs.
const PRESENCE_DOT_MIN_SIZE: f32 = 8.0;
/// Crisp `2px` cutout border ring thickness around the presence indicator.
const PRESENCE_RING_THICKNESS: f32 = STROKE_THICK;
/// Visual bottom-right overhang placing the presence indicator center on the avatar circumference.
const PRESENCE_EDGE_OFFSET: f32 = -1.0;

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

    /// Zero-allocation static fallback UIA label when the display name/initials are empty.
    #[inline]
    const fn default_accessibility_label(self) -> &'static str {
        match self {
            Self::None => "Person",
            Self::Available => "Person, Available",
            Self::Away => "Person, Away",
            Self::Busy => "Person, Busy",
            Self::DoNotDisturb => "Person, Do not disturb",
            Self::Offline => "Person, Offline",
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

/// Computes the hollow ring stroke thickness for [`PresenceStatus::Offline`] proportional to `dot`
/// while preserving an unmistakable hollow center across `24px..=96px` avatars.
#[inline]
fn offline_ring_thickness(dot: f32) -> f32 {
    (dot * 0.23)
        .clamp(1.75, 5.5)
        .min((dot - 3.0) * 0.5)
        .max(1.0)
}

/// Computes the centered horizontal bar `(width, height)` for [`PresenceStatus::DoNotDisturb`].
#[inline]
fn dnd_bar_metrics(dot: f32) -> (f32, f32) {
    let bar_w = (dot * 0.55).max(4.0);
    let bar_h = (dot * 0.18).clamp(1.5, 5.0);
    (bar_w, bar_h)
}

/// Returns `true` if `c` is whitespace or an invisible bidi/zero-width format character.
#[inline]
fn is_ignorable_name_char(c: char) -> bool {
    c.is_whitespace()
        || matches!(
            c,
            '\u{200B}'..='\u{200F}'
                | '\u{202A}'..='\u{202E}'
                | '\u{2060}'..='\u{2069}'
                | '\u{FEFF}'
        )
}

/// Trims leading and trailing Unicode whitespace and invisible bidi/zero-width format characters.
#[inline]
fn trim_display_text(s: &str) -> &str {
    s.trim_matches(is_ignorable_name_char)
}

/// Returns `true` if `c` is a Unicode Combining Diacritical Mark (`U+0300..=U+036F`), matching
/// WinUI 3 `InitialsGenerator::GetFirstFullCharacter`.
#[inline]
fn is_combining_diacritic(c: char) -> bool {
    matches!(c, '\u{0300}'..='\u{036F}')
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
            | '\u{20000}'..='\u{2B81F}'
            | '\u{2F800}'..='\u{2FA1F}'
    )
}

/// Returns `true` for RTL cursive/non-initializable scripts (Arabic, Hebrew, Devanagari/Indic,
/// Thai, Lao, IPA extensions) where WinUI 3 `InitialsGenerator::GetCharacterType` falls back to
/// the generic `Contact` silhouette instead of slicing letters out of shaped words.
#[inline]
fn is_non_initializable_script(c: char) -> bool {
    matches!(
        c,
        '\u{0250}'..='\u{02AF}'
            | '\u{0590}'..='\u{05FF}'
            | '\u{0600}'..='\u{06FF}'
            | '\u{0750}'..='\u{077F}'
            | '\u{08A0}'..='\u{08FF}'
            | '\u{0900}'..='\u{0EFF}'
            | '\u{A8E0}'..='\u{A8FF}'
            | '\u{FB50}'..='\u{FDFF}'
            | '\u{FE70}'..='\u{FEFE}'
    )
}

/// Strips trailing bracketed suffixes (`(...)`, `[...]`, `{...}`, `（...）`) when preceded by
/// non-empty content, matching WinUI 3 `InitialsGenerator::StripTrailingBrackets` (e.g.
/// `"John Smith (OSG)"` -> `"John Smith"`, `"张三 (设计)"` -> `"张三"`).
fn strip_trailing_brackets(input: &str) -> &str {
    let mut s = trim_display_text(input);
    while let Some(open) = s.chars().next_back().and_then(|close| match close {
        ')' => Some('('),
        ']' => Some('['),
        '}' => Some('{'),
        '）' => Some('（'),
        _ => None,
    }) {
        let Some(start) = s.rfind(open) else {
            break;
        };
        let candidate = trim_display_text(&s[..start]);
        if candidate.is_empty() {
            break;
        }
        s = candidate;
    }
    s
}

/// Returns the UTF-8 slice of the first alphanumeric character in `word` together with any
/// immediately following Unicode combining diacritical marks (`U+0300..=U+036F`).
fn first_alnum_cluster(word: &str) -> Option<&str> {
    let mut iter = word.char_indices();
    let (start, base) = iter.find(|&(_, c)| c.is_alphanumeric())?;
    let mut end = start + base.len_utf8();
    for (idx, c) in iter {
        if is_combining_diacritic(c) {
            end = idx + c.len_utf8();
        } else {
            break;
        }
    }
    Some(&word[start..end])
}

/// Appends the uppercased base character of `cluster` plus any preserved combining marks to `out`.
fn push_upper_cluster(out: &mut String, cluster: &str, single_base_char: bool) {
    let mut chars = cluster.chars();
    if let Some(base) = chars.next() {
        if single_base_char {
            if let Some(upper) = base.to_uppercase().next() {
                out.push(upper);
            }
        } else {
            for upper in base.to_uppercase() {
                out.push(upper);
            }
        }
    }
    for mark in chars {
        out.push(mark);
    }
}

/// UTF-8-safe, zero-intermediate-`Vec` smart initials extraction matching WinUI 3
/// `InitialsGenerator.cpp` (`InitialsFromDisplayName`):
/// - Strips trailing org/role brackets (`"John Smith (OSG)"` -> `"JS"`).
/// - Non-`Standard` scripts per `InitialsGenerator::GetCharacterType` — `Symbolic` (CJK
///   ideographs, Kana, Hangul) and `Glyph` (Arabic, Hebrew, Indic, Thai, Lao) — as well as empty,
///   whitespace/bidi-only, or pure-punctuation/emoji strings return `""` (triggering the
///   [`SegoeGlyph::Contact`] silhouette fallback).
/// - Latin / standard multi-word names return the uppercase first initial (preserving combining
///   diacritics) of the first and last word (`"Alex Ticker"` -> `"AT"`,
///   `"Alex Middle Ticker"` -> `"AT"`).
/// - Single-word Latin / standard names return the uppercase first alphanumeric cluster
///   (`"Alex"` -> `"A"`).
pub(crate) fn extract_initials(name: &str) -> String {
    let cleaned = strip_trailing_brackets(name);
    if cleaned.is_empty() {
        return String::new();
    }

    for c in cleaned.chars() {
        if is_ignorable_name_char(c) {
            continue;
        }
        // WinUI 3 `InitialsGenerator.cpp:77,114`: `InitialsFromDisplayName` only generates
        // initials when `GetCharacterType == CharacterType::Standard`; CJK (`Symbolic`) and
        // RTL/Indic (`Glyph`) scripts return `""` so the `Contact` silhouette is rendered.
        if is_non_initializable_script(c) || is_cjk(c) {
            return String::new();
        }
    }

    // First and last non-empty alphanumeric token clusters in a single allocation-free scan.
    let mut first_token: Option<&str> = None;
    let mut last_token: Option<&str> = None;
    let mut token_count = 0usize;

    for word in cleaned.split_whitespace() {
        if let Some(cluster) = first_alnum_cluster(word) {
            if first_token.is_none() {
                first_token = Some(cluster);
            }
            last_token = Some(cluster);
            token_count += 1;
        }
    }

    match (first_token, last_token, token_count) {
        (None, _, _) => String::new(),
        (Some(only), _, 1) => {
            let mut out = String::with_capacity(only.len());
            push_upper_cluster(&mut out, only, false);
            out
        }
        (Some(first), Some(last), _) => {
            let mut out = String::with_capacity(first.len() + last.len());
            push_upper_cluster(&mut out, first, true);
            push_upper_cluster(&mut out, last, true);
            out
        }
        _ => String::new(),
    }
}

/// Wraps [`extract_initials`] into a [`SharedString`], avoiding heap allocation when empty.
#[inline]
fn shared_initials(name: &str) -> SharedString {
    let extracted = extract_initials(name);
    if extracted.is_empty() {
        SharedString::new_static("")
    } else {
        SharedString::from(extracted)
    }
}

/// Trims caller-provided explicit initials without reallocating when already trimmed or empty.
#[inline]
fn normalize_explicit_initials(raw: &SharedString) -> SharedString {
    let trimmed = trim_display_text(raw.as_str());
    if trimmed.is_empty() {
        SharedString::new_static("")
    } else if trimmed.len() == raw.len() {
        raw.clone()
    } else {
        SharedString::from(trimmed.to_owned())
    }
}

/// Builds the UIA accessibility label (`"<name>"` or `"<name>, <status>"`, falling back to
/// `"Person"` / `"Person, <status>"`), avoiding heap allocations for empty or already-trimmed
/// names without presence.
fn format_a11y_label(raw: &SharedString, presence: PresenceStatus) -> SharedString {
    let trimmed = trim_display_text(raw.as_str());
    if trimmed.is_empty() {
        return SharedString::new_static(presence.default_accessibility_label());
    }
    match presence.accessibility_text() {
        None => {
            if trimmed.len() == raw.len() {
                raw.clone()
            } else {
                SharedString::from(trimmed.to_owned())
            }
        }
        Some(status) => {
            let mut out = String::with_capacity(trimmed.len() + 2 + status.len());
            out.push_str(trimmed);
            out.push_str(", ");
            out.push_str(status);
            SharedString::from(out)
        }
    }
}

/// Official WinUI 3 neutral `PersonPictureEllipseFillThemeBrush` (`PersonPicture_themeresources.xaml:8`):
/// `ControlAltFillColorQuarternary`.
#[inline]
pub(crate) fn default_ellipse_fill() -> AdaptiveColor {
    FluentColors::control_alt_quarternary()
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
    let trimmed = trim_display_text(key);
    if trimmed.is_empty() {
        return FluentColors::control_alt_quarternary();
    }
    let idx = (fnv1a_64(trimmed) as usize) % AVATAR_PALETTE.len();
    let (light_hex, dark_hex) = AVATAR_PALETTE[idx];
    AdaptiveColor::new(rgb(light_hex), rgb(dark_hex))
}

/// Computes the initials font size scaled proportionally to `avatar_size` across `24px..=96px`,
/// ignoring combining diacritical marks when measuring visual character count and compacting
/// 2-char CJK (`>= 8px` on `24px` avatars) and 3+ char custom initials so text stays cleanly
/// inside the circle.
#[inline]
fn initials_font_size(avatar_size: f32, initials: &str) -> f32 {
    let mut visual_count = 0usize;
    let mut has_cjk = false;
    for c in initials.chars() {
        if !is_combining_diacritic(c) {
            visual_count += 1;
        }
        if is_cjk(c) {
            has_cjk = true;
        }
    }

    if visual_count >= 3 {
        let base_ratio = if has_cjk {
            CJK_TWO_CHAR_FONT_RATIO
        } else {
            INITIALS_FONT_RATIO
        };
        let ratio = (base_ratio * 2.0 / visual_count as f32).max(0.20);
        return (avatar_size * ratio)
            .round()
            .max(MIN_COMPACT_INITIALS_FONT_SIZE);
    }

    if visual_count == 2 && has_cjk {
        let ratio = if avatar_size <= CJK_TWO_CHAR_SMALL_AVATAR_THRESHOLD {
            CJK_TWO_CHAR_SMALL_FONT_RATIO
        } else {
            CJK_TWO_CHAR_FONT_RATIO
        };
        return (avatar_size * ratio)
            .round()
            .max(MIN_COMPACT_INITIALS_FONT_SIZE);
    }

    (avatar_size * INITIALS_FONT_RATIO)
        .round()
        .max(MIN_INITIALS_FONT_SIZE)
}

/// Paints the avatar's circular `InnerBorderEdge` interior fill and `1px` `EvenOdd`
/// `CardStrokeColorDefault` outer ring translated by [`AVATAR_AA_PAD`] (`1px`) inside a
/// `(eff_size + 2) × (eff_size + 2)` canvas so Direct2D AA never clips at cardinal points.
fn paint_avatar_circle(eff_size: f32, bg_color: AdaptiveColor, is_dark: bool) -> Painter {
    let fill = pick_theme(bg_color, is_dark);
    let stroke = pick_theme(FluentColors::card_stroke(), is_dark);
    paint_inner_border_edge_chrome(
        Painter::new().translate(px(AVATAR_AA_PAD), px(AVATAR_AA_PAD)),
        eff_size,
        eff_size,
        eff_size * 0.5,
        fill,
        stroke,
    )
}

/// Paints the centered [`SegoeGlyph::Contact`] (`U+E77B`) silhouette translated by
/// [`AVATAR_AA_PAD`] (`1px`) inside a `(glyph_size + 2) × (glyph_size + 2)` canvas so top head
/// and bottom shoulder AA fringes never clip against the canvas edge.
fn paint_contact_glyph(glyph_size: f32, is_dark: bool) -> Painter {
    let ink = pick_theme(FluentColors::text_primary(), is_dark);
    let scale = glyph_size / SegoeGlyph::Contact.em_box();
    let mut p = Painter::new().translate(px(AVATAR_AA_PAD), px(AVATAR_AA_PAD));
    if (scale - 1.0).abs() > 1e-4 {
        p = p.scale(scale, scale);
    }
    p.fill_color(ink)
        .fill_path(SegoeGlyph::Contact.path(), FillRule::NonZero)
}

/// Paints the bottom-right [`PresenceStatus`] badge inside a `(total + 2) × (total + 2)` AA-padded
/// canvas:
/// - `2px` `SolidBackgroundFillColorBase` outer cutout ring.
/// - `Available` / `Away` / `Busy`: solid semantic status disc.
/// - `DoNotDisturb`: `status_critical` disc with centered horizontal bar in
///   `TextOnAccentFillColorPrimary`.
/// - `Offline`: `EvenOdd` hollow `status_neutral` ring with `SolidBackgroundFillColorBase` center.
fn paint_presence_badge(dot: f32, presence: PresenceStatus, is_dark: bool) -> Painter {
    let Some(status_color) = presence.indicator_color() else {
        return Painter::new();
    };
    let total = dot + PRESENCE_RING_THICKNESS * 2.0;
    let cutout = pick_theme(FluentColors::surface_base(), is_dark);
    let fill = pick_theme(status_color, is_dark);
    let outer = Bounds::new(
        Point::new(px(AVATAR_AA_PAD), px(AVATAR_AA_PAD)),
        Size::new(px(total), px(total)),
    );
    let inner_offset = AVATAR_AA_PAD + PRESENCE_RING_THICKNESS;
    let inner = Bounds::new(
        Point::new(px(inner_offset), px(inner_offset)),
        Size::new(px(dot), px(dot)),
    );

    let p = Painter::new()
        .begin_path()
        .round_rect(outer, px(total * 0.5))
        .fill_color(cutout)
        .fill();

    match presence {
        PresenceStatus::Offline => {
            let ring_w = offline_ring_thickness(dot);
            let hole_d = (dot - ring_w * 2.0).max(1.0);
            let hole_offset = inner_offset + ring_w;
            let hole = Bounds::new(
                Point::new(px(hole_offset), px(hole_offset)),
                Size::new(px(hole_d), px(hole_d)),
            );
            p.begin_path()
                .round_rect(inner, px(dot * 0.5))
                .round_rect(hole, px(hole_d * 0.5))
                .fill_color(fill)
                .fill_with(FillRule::EvenOdd)
        }
        PresenceStatus::DoNotDisturb => {
            let (bar_w, bar_h) = dnd_bar_metrics(dot);
            let bar_x = AVATAR_AA_PAD + (total - bar_w) * 0.5;
            let bar_y = AVATAR_AA_PAD + (total - bar_h) * 0.5;
            let bar_color = pick_theme(FluentColors::text_on_accent_primary(), is_dark);
            p.begin_path()
                .round_rect(inner, px(dot * 0.5))
                .fill_color(fill)
                .fill()
                .begin_path()
                .round_rect(
                    Bounds::new(
                        Point::new(px(bar_x), px(bar_y)),
                        Size::new(px(bar_w), px(bar_h)),
                    ),
                    px(bar_h * 0.5),
                )
                .fill_color(bar_color)
                .fill()
        }
        PresenceStatus::Available | PresenceStatus::Away | PresenceStatus::Busy => p
            .begin_path()
            .round_rect(inner, px(dot * 0.5))
            .fill_color(fill)
            .fill(),
        PresenceStatus::None => p,
    }
}

/// Renders the optional bottom-right [`PresenceStatus`] badge directly as a single AA-padded
/// Direct2D canvas (no redundant wrapper `View`).
fn presence_badge(avatar_size: f32, presence: PresenceStatus) -> impl IntoElement {
    let dot = presence_dot_size(avatar_size);
    let total = dot + PRESENCE_RING_THICKNESS * 2.0;
    let canvas_size = total + AVATAR_AA_PAD * 2.0;
    let edge_offset = PRESENCE_EDGE_OFFSET - AVATAR_AA_PAD;

    canvas(move || paint_presence_badge(dot, presence, dark()))
        .absolute()
        .right(px(edge_offset))
        .bottom(px(edge_offset))
        .size(px(canvas_size))
        .pointer_events(PointerEvents::None)
}

/// Resolved static or reactive text/accessibility payload for [`person_picture_inner`].
enum AvatarSource {
    Static {
        initials: SharedString,
        a11y_label: SharedString,
    },
    Reactive {
        initials: Memo<SharedString>,
        a11y_label: Memo<SharedString>,
    },
}

/// Core WinUI 3 `PersonPicture` layout shared by [`person_picture`] and
/// [`person_picture_with_initials`].
fn person_picture_inner(
    source: AvatarSource,
    bg_color: AdaptiveColor,
    size: f32,
    presence: PresenceStatus,
) -> impl IntoElement {
    let eff_size = resolve_avatar_size(size);
    let glyph_size = (eff_size * CONTACT_GLYPH_RATIO)
        .round()
        .max(CONTACT_GLYPH_MIN_SIZE);
    let chrome_canvas_size = eff_size + AVATAR_AA_PAD * 2.0;
    let glyph_canvas_size = glyph_size + AVATAR_AA_PAD * 2.0;

    let circle_chrome = canvas(move || paint_avatar_circle(eff_size, bg_color, dark()))
        .absolute()
        .left(px(-AVATAR_AA_PAD))
        .top(px(-AVATAR_AA_PAD))
        .size(px(chrome_canvas_size))
        .pointer_events(PointerEvents::None);

    let mut root = view()
        .relative()
        .size(px(eff_size))
        .flex_shrink(0.0)
        .items_center()
        .justify_center()
        .pointer_events(PointerEvents::None)
        .focusable(false)
        .accessible(true)
        .role(AccessibilityRole::Image)
        .child(circle_chrome);

    match source {
        AvatarSource::Static {
            initials,
            a11y_label,
        } => {
            root = root.label(a11y_label);
            if initials.is_empty() {
                let fallback_glyph = canvas(move || paint_contact_glyph(glyph_size, dark()))
                    .size(px(glyph_canvas_size))
                    .flex_shrink(0.0)
                    .pointer_events(PointerEvents::None);
                root = root.child(fallback_glyph);
            } else {
                let font_size = initials_font_size(eff_size, initials.as_str());
                let initials_label = text(initials)
                    .text_size(px(font_size))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(FluentColors::text_primary())
                    .text_center()
                    .whitespace_nowrap()
                    .select_none()
                    .pointer_events(PointerEvents::None);
                root = root.child(initials_label);
            }
        }
        AvatarSource::Reactive {
            initials,
            a11y_label,
        } => {
            let has_initials = computed(move || initials.with(|s| !s.is_empty()));
            let font_size =
                computed(move || initials.with(|s| initials_font_size(eff_size, s.as_str())));

            let initials_label = text(move || initials.get())
                .text_size(move || px(font_size.get()))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(FluentColors::text_primary())
                .text_center()
                .whitespace_nowrap()
                .select_none()
                .pointer_events(PointerEvents::None)
                .style_when(move || !has_initials.get(), |s| s.hidden());

            let fallback_glyph = canvas(move || {
                if has_initials.get() {
                    return Painter::new();
                }
                paint_contact_glyph(glyph_size, dark())
            })
            .size(px(glyph_canvas_size))
            .flex_shrink(0.0)
            .pointer_events(PointerEvents::None)
            .style_when(move || has_initials.get(), |s| s.hidden());

            root = root
                .label(move || a11y_label.get())
                .child(initials_label)
                .child(fallback_glyph);
        }
    }

    if presence != PresenceStatus::None {
        root = root.child(presence_badge(eff_size, presence));
    }

    root
}

/// Official WinUI 3 `PersonPicture` / Fluent 2 Avatar driven by a user's `display_name`.
///
/// Automatically extracts WinUI 3 `Standard`-script initials (falling back to
/// [`SegoeGlyph::Contact`] when empty, CJK/symbolic, or non-initializable per
/// `InitialsGenerator.cpp`), uses WinUI 3's neutral `ControlAltFillColorQuarternary` fill, and
/// optionally renders a bottom-right [`PresenceStatus`] badge.
pub fn person_picture(
    display_name: impl IntoReactive<SharedString>,
    size: f32,
    presence: PresenceStatus,
) -> impl IntoElement {
    let source = match display_name.into_reactive() {
        Reactive::Static(name) => AvatarSource::Static {
            initials: shared_initials(name.as_str()),
            a11y_label: format_a11y_label(&name, presence),
        },
        Reactive::Bound(getter) => {
            let name_memo = computed(move || getter());
            let initials = computed(move || name_memo.with(|n| shared_initials(n.as_str())));
            let a11y_label = computed(move || name_memo.with(|n| format_a11y_label(n, presence)));
            AvatarSource::Reactive {
                initials,
                a11y_label,
            }
        }
    };

    person_picture_inner(source, default_ellipse_fill(), size, presence)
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
    let bg = bg_color.unwrap_or_else(default_ellipse_fill);
    let source = match initials.into_reactive() {
        Reactive::Static(raw) => {
            let trimmed = normalize_explicit_initials(&raw);
            let a11y_label = format_a11y_label(&trimmed, presence);
            AvatarSource::Static {
                initials: trimmed,
                a11y_label,
            }
        }
        Reactive::Bound(getter) => {
            let initials_memo = computed(move || {
                let raw = getter();
                normalize_explicit_initials(&raw)
            });
            let a11y_label =
                computed(move || initials_memo.with(|s| format_a11y_label(s, presence)));
            AvatarSource::Reactive {
                initials: initials_memo,
                a11y_label,
            }
        }
    };

    person_picture_inner(source, bg, size, presence)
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
    fn extract_initials_returns_empty_for_cjk_matching_winui3() {
        // WinUI 3 `InitialsGenerator.cpp:77,114`: CJK/Kana/Hangul are `CharacterType::Symbolic`,
        // so `InitialsFromDisplayName` returns `""` and renders the `Contact` silhouette.
        assert_eq!(extract_initials("林晓明"), "");
        assert_eq!(extract_initials("张伟"), "");
        assert_eq!(extract_initials("张三"), "");
        assert_eq!(extract_initials("李小明"), "");
        assert_eq!(extract_initials("欧阳修远"), "");
        assert_eq!(extract_initials("王"), "");
        assert_eq!(extract_initials(" 张 小明 "), "");
        assert_eq!(extract_initials("张三 (设计)"), "");
        assert_eq!(extract_initials("李小明（产品）"), "");
        assert_eq!(extract_initials("山田太郎"), "");
        assert_eq!(extract_initials("김철수"), "");
        // Explicit CJK initials passed via `person_picture_with_initials` remain supported.
        assert_eq!(
            normalize_explicit_initials(&SharedString::new_static(" 晓明 ")).as_str(),
            "晓明"
        );
    }

    #[test]
    fn extract_initials_strips_trailing_brackets_and_preserves_diacritics() {
        assert_eq!(extract_initials("John Smith (OSG)"), "JS");
        assert_eq!(extract_initials("Jane Doe [Contractor]"), "JD");
        assert_eq!(extract_initials("Alex {Admin}"), "A");
        assert_eq!(extract_initials("Alex [ENG] (Remote)"), "A");
        assert_eq!(extract_initials("Alex (设计)"), "A");
        assert_eq!(extract_initials("(Alex)"), "A");
        assert_eq!(extract_initials("e\u{0301}mile zola"), "E\u{0301}Z");
        assert_eq!(extract_initials("ßeta ßmith"), "SS");
        assert_eq!(extract_initials("ß"), "SS");
    }

    #[test]
    fn extract_initials_handles_empty_whitespace_emoji_and_rtl_without_panic() {
        assert_eq!(extract_initials(""), "");
        assert_eq!(extract_initials("   \t\n  "), "");
        assert_eq!(extract_initials("\u{FEFF}\u{200F}\u{200B}  "), "");
        assert_eq!(extract_initials("😀"), "");
        assert_eq!(extract_initials("🚀 🌟"), "");
        assert_eq!(extract_initials("---"), "");
        assert_eq!(extract_initials("Alex 🚀"), "A");
        assert_eq!(extract_initials("🚀 Alex Ticker 🎉"), "AT");
        assert_eq!(extract_initials("\u{200F}Alex Ticker\u{200F}"), "AT");
        // Non-initializable RTL / Indic scripts fall back to Contact silhouette per WinUI 3.
        assert_eq!(extract_initials("محمد علي"), "");
        assert_eq!(extract_initials("דוד כהן"), "");
        assert_eq!(extract_initials("हिन्दी नाम"), "");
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
        assert_eq!(resolve_avatar_size(-0.0), 48.0);
        assert_eq!(resolve_avatar_size(-12.0), 48.0);
        assert_eq!(resolve_avatar_size(f32::NAN), 48.0);
        assert_eq!(resolve_avatar_size(f32::INFINITY), 48.0);
        assert_eq!(resolve_avatar_size(f32::NEG_INFINITY), 48.0);
        assert_eq!(resolve_avatar_size(f32::MIN_POSITIVE), 24.0);
        assert_eq!(resolve_avatar_size(12.0), 24.0);
        assert_eq!(resolve_avatar_size(24.0), 24.0);
        assert_eq!(resolve_avatar_size(48.0), 48.0);
        assert_eq!(resolve_avatar_size(96.0), 96.0);
        assert_eq!(resolve_avatar_size(200.0), 96.0);
        assert_eq!(resolve_avatar_size(f32::MAX), 96.0);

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

        assert_eq!(CONTACT_GLYPH_RATIO, 0.42);
        assert_eq!((36.0 * CONTACT_GLYPH_RATIO).round(), 15.0);
        assert_eq!((48.0 * CONTACT_GLYPH_RATIO).round(), 20.0);
        assert_eq!(
            default_ellipse_fill(),
            FluentColors::control_alt_quarternary()
        );
        assert_eq!(initials_font_size(24.0, "A"), 10.0);
        assert_eq!(initials_font_size(24.0, "AT"), 10.0);
        assert_eq!(initials_font_size(24.0, "张三"), 8.0);
        assert_eq!(initials_font_size(36.0, "张伟"), 11.0);
        assert_eq!(initials_font_size(48.0, "晓明"), 16.0);
        assert_eq!(initials_font_size(48.0, "AT"), 20.0);
        assert_eq!(initials_font_size(48.0, "E\u{0301}Z"), 20.0);
        assert_eq!(initials_font_size(48.0, "JFK"), 13.0);
        assert_eq!(initials_font_size(96.0, "AT"), 40.0);
        assert_eq!(initials_font_size(96.0, "张三"), 33.0);
    }

    #[test]
    fn presence_badge_and_avatar_paint_helpers_cover_all_statuses_and_themes() {
        for &size in &[24.0_f32, 48.0, 96.0] {
            let dot = presence_dot_size(size);
            let ring_w = offline_ring_thickness(dot);
            assert!(
                ring_w >= 1.5 && dot - ring_w * 2.0 >= 3.0,
                "Offline ring at {size}px (dot={dot}, ring_w={ring_w}) must leave a clear hollow center"
            );

            let (bar_w, bar_h) = dnd_bar_metrics(dot);
            assert!(bar_w > bar_h && bar_w < dot);
            assert!(bar_h >= 1.5);

            for &is_dark in &[false, true] {
                let _ = paint_avatar_circle(size, default_ellipse_fill(), is_dark);
                let glyph_size = (size * CONTACT_GLYPH_RATIO)
                    .round()
                    .max(CONTACT_GLYPH_MIN_SIZE);
                let _ = paint_contact_glyph(glyph_size, is_dark);

                for status in [
                    PresenceStatus::None,
                    PresenceStatus::Available,
                    PresenceStatus::Away,
                    PresenceStatus::Busy,
                    PresenceStatus::DoNotDisturb,
                    PresenceStatus::Offline,
                ] {
                    let _ = paint_presence_badge(dot, status, is_dark);
                }
            }
        }

        let (_, small_h) = dnd_bar_metrics(presence_dot_size(24.0));
        let (_, med_h) = dnd_bar_metrics(presence_dot_size(48.0));
        let (_, large_h) = dnd_bar_metrics(presence_dot_size(96.0));
        assert!(small_h < med_h && med_h < large_h);
    }

    #[test]
    fn accessibility_labels_normalize_names_and_append_presence() {
        assert_eq!(
            format_a11y_label(
                &SharedString::new_static("Alex Ticker"),
                PresenceStatus::None
            )
            .as_str(),
            "Alex Ticker"
        );
        assert_eq!(
            format_a11y_label(
                &SharedString::new_static("  Alex Ticker  "),
                PresenceStatus::Available
            )
            .as_str(),
            "Alex Ticker, Available"
        );
        assert_eq!(
            format_a11y_label(&SharedString::new_static(""), PresenceStatus::None).as_str(),
            "Person"
        );
        assert_eq!(
            format_a11y_label(
                &SharedString::new_static(" \u{200F}\u{200B} "),
                PresenceStatus::DoNotDisturb
            )
            .as_str(),
            "Person, Do not disturb"
        );
        assert_eq!(
            format_a11y_label(
                &SharedString::new_static("محمد علي"),
                PresenceStatus::Offline
            )
            .as_str(),
            "محمد علي, Offline"
        );
        assert_eq!(
            normalize_explicit_initials(&SharedString::new_static("  JD  ")).as_str(),
            "JD"
        );
        assert_eq!(
            normalize_explicit_initials(&SharedString::new_static("\u{200B}  ")).as_str(),
            ""
        );
    }
}
