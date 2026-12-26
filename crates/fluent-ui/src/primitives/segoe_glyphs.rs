//! Single cached registry of exact Windows 11 `SegoeIcons.ttf` (`Segoe Fluent Icons`)
//! TrueType SVG glyph outlines plus the symmetric `16×16` Direct2D rotating chevron renderer.
//!
//! Every outline is parsed at most once via [`OnceLock<Path>`] and rendered through Direct2D
//! with zero font-hinting drift or cross-DPI subpixel jitter.

use nsh_core::{
    canvas::{FillRule, LineCap, LineJoin, Path, svg_path},
    color::Hsla,
    element::{AdaptiveColor, AnimatedValue, Painter, canvas, color as resolve_color},
    geometry::px,
    prelude::*,
};
use std::sync::OnceLock;

/// Exact Windows 11 `SegoeIcons.ttf` (`upem = 2048`, `ascender = 2048`, `descender = 0`)
/// glyph outlines shared across WinUI 3 controls (`NumberBox`, `ComboBox`, `InfoBar`,
/// `CheckBox`, `PasswordBox`, `AutoSuggestBox`, `BreadcrumbBar`, `MenuFlyout`, `TabView`,
/// `TeachingTip`, etc.).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum SegoeGlyph {
    /// `U+EC8F` — `NumberBox` compact `PopupIndicator` (`12×12` em-box, `9×12` ink).
    PopupIndicator = 0,
    /// `U+E70E` — `ChevronUp` (`16×16` em-box, `12×6.5` ink).
    ChevronUp,
    /// `U+E70D` — `ChevronDown` (`16×16` em-box, `12×6.5` ink; `ComboBox` & `NumberBox`).
    ChevronDown,
    /// `U+E894` — `Cancel` / `TextBox` `DeleteButton` (`12×12` em-box, `8.25×8.25` ink).
    Delete,
    /// `U+F136` — `StatusCircleOuter` (`16×16` em-box, `15×15` circle at `(0, 1)`).
    StatusCircle,
    /// `U+F13C` — `StatusCircleExclamation` (`16×16` em-box, `InfoBar` Warning glyph).
    StatusWarning,
    /// `U+F13D` — `StatusCircleErrorX` (`16×16` em-box, `InfoBar` Error glyph).
    StatusError,
    /// `U+F13E` — `StatusCircleCheckmark` (`16×16` em-box, `InfoBar` Success glyph).
    StatusSuccess,
    /// `U+F13F` — `StatusCircleInfo` (`16×16` em-box, `InfoBar` Informational glyph).
    StatusInfo,
    /// `U+E73E` — `CheckMark` (`12×12` em-box, `9×6.38` ink; `CheckBox_themeresources.xaml`
    /// `CheckBoxCheckedGlyph`, `MenuFlyout_themeresources.xaml` `CheckGlyph`, `ListViewItem`).
    CheckMark,
    /// `U+E738` — `Remove` / `Hyphen` (`12×12` em-box, `9.75×0.75` rounded dash; `CheckBox`
    /// indeterminate indicator matching Windows 11 `AnimatedAcceptVisualSource`).
    Hyphen,
    /// `U+E721` — `Search` (`16×16` em-box, `14×14` ink; `AutoSuggestBox` query icon).
    Search,
    /// `U+F78D` — `RevealPasswordMedium` (`12×12` em-box, `12×8` ink; exact codepoint from
    /// `PasswordBox_themeresources.xaml` `GlyphElement` at `PasswordBoxIconFontSize = 12`).
    RevealPassword,
    /// `U+E76C` — `ChevronRight` (`16×16` em-box, `6.5×12` ink; `BreadcrumbBar.xaml` &
    /// 90° sibling of `ChevronUp`/`ChevronDown`).
    ChevronRight,
    /// `U+E974` — `ChevronRightMed` (`12×12` em-box, `4.5×8` ink; `MenuFlyout_themeresources.xaml`
    /// `SubItemChevron` & `BreadcrumbBar_themeresources.xaml` `BreadcrumbBarChevronLeftToRight`).
    ChevronRightMed,
    /// `U+E710` — `Add` (`12×12` em-box, `9.75×9.75` ink; `TabView.xaml` `AddButton`).
    Add,
    /// `U+E711` — `Cancel` / close (`12×12` em-box, `8.25×8.25` ink; exact codepoint verified in
    /// both `TabView.xaml` `CloseButton` and `TeachingTip_themeresources.xaml`).
    ChromeClose,
    /// `U+E915` — `RadioBullet` (`12×12` em-box, `4.5×4.5` centered bullet;
    /// `RadioMenuFlyoutItem_themeresources.xaml`).
    RadioBullet,
    /// `U+EA38` — `InfoBadge` Attention preset (`16×16` em-box, `14×14` 8-pointed asterisk;
    /// `InfoBadge_themeresources.xaml`).
    BadgeAttention,
    /// `U+E8FB` — `Accept` (`16×16` em-box, `16×11` checkmark; `InfoBadge` Success icon preset).
    BadgeAccept,
    /// `U+E8C9` — `Important` (`16×16` em-box, `6×16` exclamation; `InfoBadge` Caution icon preset).
    BadgeImportant,
    /// `U+EDD9` — `CaretLeftSolid8` (`8×8` em-box, `6×8` rounded left caret;
    /// `TabView.xaml` `ScrollDecreaseButton` at `TabViewItemScrollButonFontSize = 8`).
    CaretLeftSolid8,
    /// `U+EDDA` — `CaretRightSolid8` (`8×8` em-box, `6×8` rounded right caret;
    /// `TabView.xaml` `ScrollIncreaseButton` at `TabViewItemScrollButonFontSize = 8`).
    CaretRightSolid8,
}

const GLYPH_COUNT: usize = 23;

const GLYPH_U_EC8F: &str = "M1.5 4.5C1.5 4.398 1.537 4.311 1.611 4.236L5.707 0.123C5.789 0.041 5.887 0 6 0C6.113 0 6.211 0.041 6.293 0.123L10.389 4.236C10.463 4.311 10.5 4.398 10.5 4.5C10.5 4.602 10.463 4.689 10.389 4.764C10.314 4.838 10.227 4.875 10.125 4.875C10.023 4.875 9.936 4.838 9.861 4.764L6 0.891L2.139 4.764C2.064 4.838 1.977 4.875 1.875 4.875C1.773 4.875 1.686 4.838 1.611 4.764C1.537 4.689 1.5 4.602 1.5 4.5ZM1.5 7.5C1.5 7.398 1.537 7.311 1.611 7.236C1.686 7.162 1.773 7.125 1.875 7.125C1.977 7.125 2.064 7.162 2.139 7.236L6 11.109L9.861 7.236C9.936 7.162 10.023 7.125 10.125 7.125C10.227 7.125 10.314 7.162 10.389 7.236C10.463 7.311 10.5 7.398 10.5 7.5C10.5 7.602 10.463 7.689 10.389 7.764L6.293 11.877C6.211 11.959 6.113 12 6 12C5.887 12 5.789 11.959 5.707 11.877L1.611 7.764C1.537 7.689 1.5 7.602 1.5 7.5Z";
const GLYPH_U_E70E: &str = "M2 10.5C2 10.365 2.049 10.247 2.148 10.148L7.648 4.648C7.747 4.549 7.865 4.5 8 4.5C8.135 4.5 8.253 4.549 8.352 4.648L13.852 10.148C13.951 10.247 14 10.365 14 10.5C14 10.635 13.951 10.753 13.852 10.852C13.753 10.951 13.635 11 13.5 11C13.365 11 13.247 10.951 13.148 10.852L8 5.711L2.852 10.852C2.753 10.951 2.635 11 2.5 11C2.365 11 2.247 10.951 2.148 10.852C2.049 10.753 2 10.635 2 10.5Z";
const GLYPH_U_E70D: &str = "M2 5.5C2 5.365 2.049 5.247 2.148 5.148C2.247 5.049 2.365 5 2.5 5C2.635 5 2.753 5.049 2.852 5.148L8 10.289L13.148 5.148C13.247 5.049 13.365 5 13.5 5C13.635 5 13.753 5.049 13.852 5.148C13.951 5.247 14 5.365 14 5.5C14 5.635 13.951 5.753 13.852 5.852L8.352 11.352C8.253 11.451 8.135 11.5 8 11.5C7.865 11.5 7.747 11.451 7.648 11.352L2.148 5.852C2.049 5.753 2 5.635 2 5.5Z";
const GLYPH_U_E894: &str = "M6.152 5.625L9.639 9.111C9.713 9.186 9.75 9.273 9.75 9.375C9.75 9.477 9.713 9.564 9.639 9.639C9.564 9.713 9.477 9.75 9.375 9.75C9.273 9.75 9.186 9.713 9.111 9.639L5.625 6.152L2.139 9.639C2.064 9.713 1.977 9.75 1.875 9.75C1.773 9.75 1.686 9.713 1.611 9.639C1.537 9.564 1.5 9.477 1.5 9.375C1.5 9.273 1.537 9.186 1.611 9.111L5.098 5.625L1.611 2.139C1.537 2.064 1.5 1.977 1.5 1.875C1.5 1.773 1.537 1.686 1.611 1.611C1.686 1.537 1.773 1.5 1.875 1.5C1.977 1.5 2.064 1.537 2.139 1.611L5.625 5.098L9.111 1.611C9.186 1.537 9.273 1.5 9.375 1.5C9.477 1.5 9.564 1.537 9.639 1.611C9.713 1.686 9.75 1.773 9.75 1.875C9.75 1.977 9.713 2.064 9.639 2.139Z";
const GLYPH_U_F136: &str = "M7.5 1A7.5 7.5 0 1 1 7.5 16A7.5 7.5 0 1 1 7.5 1Z";
const GLYPH_U_F13C: &str = "M7 8.5L7 6C7 5.865 7.049 5.747 7.148 5.648C7.247 5.549 7.365 5.5 7.5 5.5C7.635 5.5 7.753 5.549 7.852 5.648C7.951 5.747 8 5.865 8 6L8 8.5C8 8.635 7.951 8.753 7.852 8.852C7.753 8.951 7.635 9 7.5 9C7.365 9 7.247 8.951 7.148 8.852C7.049 8.753 7 8.635 7 8.5ZM6.75 11.25C6.75 11.042 6.823 10.865 6.969 10.719C7.115 10.573 7.292 10.5 7.5 10.5C7.708 10.5 7.885 10.573 8.031 10.719C8.177 10.865 8.25 11.042 8.25 11.25C8.25 11.458 8.177 11.635 8.031 11.781C7.885 11.927 7.708 12 7.5 12C7.292 12 7.115 11.927 6.969 11.781C6.823 11.635 6.75 11.458 6.75 11.25Z";
const GLYPH_U_F13D: &str = "M7.5 9.203L5.852 10.852C5.753 10.951 5.635 11 5.5 11C5.365 11 5.247 10.951 5.148 10.852C5.049 10.753 5 10.635 5 10.5C5 10.365 5.049 10.247 5.148 10.148L6.797 8.5L5.148 6.852C5.049 6.753 5 6.635 5 6.5C5 6.365 5.049 6.247 5.148 6.148C5.247 6.049 5.365 6 5.5 6C5.635 6 5.753 6.049 5.852 6.148L7.5 7.789L9.148 6.148C9.247 6.049 9.365 6 9.5 6C9.635 6 9.753 6.049 9.852 6.148C9.951 6.247 10 6.365 10 6.5C10 6.635 9.951 6.753 9.852 6.852L8.211 8.5L9.852 10.148C9.951 10.247 10 10.365 10 10.5C10 10.635 9.951 10.753 9.852 10.852C9.753 10.951 9.635 11 9.5 11C9.365 11 9.247 10.951 9.148 10.852Z";
const GLYPH_U_F13E: &str = "M4 8.5C4 8.365 4.049 8.247 4.148 8.148C4.247 8.049 4.365 8 4.5 8C4.635 8 4.753 8.049 4.852 8.148L6.5 9.789L10.148 6.148C10.247 6.049 10.365 6 10.5 6C10.635 6 10.753 6.049 10.852 6.148C10.951 6.247 11 6.365 11 6.5C11 6.635 10.951 6.753 10.852 6.852L6.852 10.852C6.753 10.951 6.635 11 6.5 11C6.365 11 6.247 10.951 6.148 10.852L4.148 8.852C4.049 8.753 4 8.635 4 8.5Z";
const GLYPH_U_F13F: &str = "M6.75 5.75C6.75 5.542 6.823 5.365 6.969 5.219C7.115 5.073 7.292 5 7.5 5C7.708 5 7.885 5.073 8.031 5.219C8.177 5.365 8.25 5.542 8.25 5.75C8.25 5.958 8.177 6.135 8.031 6.281C7.885 6.427 7.708 6.5 7.5 6.5C7.292 6.5 7.115 6.427 6.969 6.281C6.823 6.135 6.75 5.958 6.75 5.75ZM7 11L7 8.5C7 8.365 7.049 8.247 7.148 8.148C7.247 8.049 7.365 8 7.5 8C7.635 8 7.753 8.049 7.852 8.148C7.951 8.247 8 8.365 8 8.5L8 11C8 11.135 7.951 11.253 7.852 11.352C7.753 11.451 7.635 11.5 7.5 11.5C7.365 11.5 7.247 11.451 7.148 11.352C7.049 11.253 7 11.135 7 11Z";
const GLYPH_U_E73E: &str = "M1.5 6.375C1.5 6.273 1.537 6.186 1.611 6.111C1.686 6.037 1.773 6 1.875 6C1.977 6 2.064 6.037 2.139 6.111L4.5 8.467L9.861 3.111C9.936 3.037 10.023 3 10.125 3C10.227 3 10.314 3.037 10.389 3.111C10.463 3.186 10.5 3.273 10.5 3.375C10.5 3.477 10.463 3.564 10.389 3.639L4.764 9.264C4.689 9.338 4.602 9.375 4.5 9.375C4.398 9.375 4.311 9.338 4.236 9.264L1.611 6.639C1.537 6.564 1.5 6.477 1.5 6.375Z";
const GLYPH_U_E738: &str = "M1.125 6C1.023 6 0.936 5.963 0.861 5.889C0.787 5.814 0.75 5.727 0.75 5.625C0.75 5.523 0.787 5.436 0.861 5.361C0.936 5.287 1.023 5.25 1.125 5.25L10.125 5.25C10.227 5.25 10.314 5.287 10.389 5.361C10.463 5.436 10.5 5.523 10.5 5.625C10.5 5.727 10.463 5.814 10.389 5.889C10.314 5.963 10.227 6 10.125 6Z";
const GLYPH_U_E721: &str = "M15 14.5C15 14.635 14.951 14.753 14.852 14.852C14.753 14.951 14.635 15 14.5 15C14.365 15 14.247 14.951 14.148 14.852L10.016 10.719C9.526 11.13 8.978 11.447 8.371 11.668C7.764 11.889 7.141 12 6.5 12C5.995 12 5.508 11.935 5.039 11.805C4.57 11.674 4.133 11.49 3.727 11.25C3.32 11.01 2.949 10.723 2.613 10.387C2.277 10.051 1.99 9.68 1.75 9.273C1.51 8.867 1.326 8.43 1.195 7.961C1.065 7.492 1 7.005 1 6.5C1 5.995 1.065 5.508 1.195 5.039C1.326 4.57 1.51 4.133 1.75 3.727C1.99 3.32 2.277 2.949 2.613 2.613C2.949 2.277 3.32 1.99 3.727 1.75C4.133 1.51 4.57 1.326 5.039 1.195C5.508 1.065 5.995 1 6.5 1C7.005 1 7.492 1.065 7.961 1.195C8.43 1.326 8.867 1.51 9.273 1.75C9.68 1.99 10.051 2.277 10.387 2.613C10.723 2.949 11.01 3.32 11.25 3.727C11.49 4.133 11.674 4.57 11.805 5.039C11.935 5.508 12 5.995 12 6.5C12 7.141 11.889 7.764 11.668 8.371C11.447 8.978 11.13 9.526 10.719 10.016L14.852 14.148C14.951 14.247 15 14.365 15 14.5ZM11 6.5C11 6.089 10.947 5.691 10.84 5.309C10.733 4.926 10.582 4.568 10.387 4.234C10.191 3.901 9.956 3.596 9.68 3.32C9.404 3.044 9.099 2.809 8.766 2.613C8.432 2.418 8.074 2.267 7.691 2.16C7.309 2.053 6.911 2 6.5 2C5.88 2 5.297 2.118 4.75 2.355C4.203 2.592 3.727 2.914 3.32 3.32C2.914 3.727 2.592 4.203 2.355 4.75C2.118 5.297 2 5.88 2 6.5C2 7.125 2.117 7.711 2.352 8.258C2.586 8.805 2.906 9.281 3.312 9.688C3.719 10.094 4.195 10.414 4.742 10.648C5.289 10.883 5.875 11 6.5 11C7.12 11 7.703 10.882 8.25 10.645C8.797 10.408 9.273 10.086 9.68 9.68C10.086 9.273 10.408 8.797 10.645 8.25C10.882 7.703 11 7.12 11 6.5Z";
const GLYPH_U_F78D: &str = "M0 6.498C0 6.455 0.006 6.412 0.018 6.369C0.135 5.928 0.302 5.513 0.519 5.124C0.735 4.735 0.991 4.379 1.286 4.055C1.581 3.73 1.907 3.441 2.265 3.188C2.622 2.934 3.003 2.718 3.407 2.54C3.812 2.362 4.232 2.228 4.67 2.136C5.107 2.044 5.551 1.998 6 1.998C6.445 1.998 6.886 2.044 7.321 2.136C7.757 2.228 8.177 2.361 8.581 2.537C8.985 2.713 9.368 2.929 9.729 3.185C10.091 3.44 10.419 3.729 10.714 4.052C11.009 4.374 11.265 4.729 11.481 5.115C11.698 5.502 11.865 5.916 11.982 6.357C11.994 6.4 12 6.445 12 6.492C12 6.633 11.952 6.751 11.856 6.847C11.761 6.942 11.643 6.99 11.502 6.99C11.385 6.99 11.284 6.957 11.2 6.891C11.116 6.824 11.055 6.736 11.016 6.627C10.98 6.518 10.946 6.416 10.913 6.322C10.88 6.229 10.846 6.136 10.811 6.044C10.775 5.952 10.736 5.861 10.693 5.771C10.65 5.682 10.598 5.586 10.535 5.484C10.305 5.098 10.026 4.751 9.7 4.444C9.374 4.138 9.016 3.878 8.625 3.665C8.234 3.452 7.821 3.288 7.386 3.173C6.95 3.058 6.51 3 6.064 3L5.936 3C5.49 3 5.05 3.058 4.614 3.173C4.179 3.288 3.766 3.453 3.375 3.668C2.984 3.883 2.625 4.144 2.297 4.45C1.969 4.757 1.691 5.104 1.465 5.49C1.402 5.592 1.35 5.688 1.307 5.78C1.264 5.872 1.225 5.963 1.189 6.053C1.154 6.143 1.12 6.234 1.087 6.328C1.054 6.422 1.02 6.523 0.984 6.633C0.945 6.742 0.885 6.831 0.803 6.899C0.721 6.968 0.619 7.002 0.498 7.002C0.432 7.002 0.368 6.988 0.308 6.961C0.247 6.934 0.194 6.897 0.149 6.853C0.104 6.808 0.068 6.755 0.041 6.694C0.014 6.634 0 6.568 0 6.498ZM3 7.002L3 6.943C3 6.537 3.081 6.155 3.243 5.798C3.405 5.44 3.624 5.129 3.899 4.863C4.175 4.598 4.493 4.388 4.854 4.233C5.216 4.079 5.598 4.002 6 4.002C6.414 4.002 6.804 4.08 7.169 4.236C7.534 4.393 7.853 4.606 8.124 4.878C8.396 5.149 8.609 5.468 8.766 5.833C8.922 6.198 9 6.588 9 7.002C9 7.416 8.922 7.806 8.766 8.171C8.609 8.536 8.396 8.854 8.124 9.126C7.853 9.397 7.534 9.611 7.169 9.768C6.804 9.924 6.414 10.002 6 10.002C5.586 10.002 5.196 9.924 4.831 9.768C4.466 9.611 4.147 9.397 3.876 9.126C3.604 8.854 3.391 8.536 3.234 8.171C3.078 7.806 3 7.416 3 7.002ZM7.998 7.002L7.998 6.961C7.998 6.691 7.944 6.438 7.837 6.199C7.729 5.961 7.584 5.753 7.4 5.575C7.217 5.397 7.004 5.257 6.762 5.153C6.52 5.05 6.266 4.998 6 4.998C5.723 4.998 5.463 5.051 5.221 5.156C4.979 5.262 4.768 5.405 4.588 5.587C4.408 5.769 4.266 5.981 4.16 6.226C4.055 6.47 4.002 6.729 4.002 7.002C4.002 7.279 4.055 7.539 4.16 7.781C4.266 8.023 4.408 8.234 4.588 8.414C4.768 8.594 4.979 8.736 5.221 8.842C5.463 8.947 5.723 9 6 9C6.273 9 6.532 8.947 6.776 8.842C7.021 8.736 7.232 8.594 7.412 8.414C7.592 8.234 7.734 8.023 7.84 7.781C7.945 7.539 7.998 7.279 7.998 7.002Z";
const GLYPH_U_E76C: &str = "M5 13.5C5 13.365 5.049 13.247 5.148 13.148L10.289 8L5.148 2.852C5.049 2.753 5 2.635 5 2.5C5 2.365 5.049 2.247 5.148 2.148C5.247 2.049 5.365 2 5.5 2C5.635 2 5.753 2.049 5.852 2.148L11.352 7.648C11.451 7.747 11.5 7.865 11.5 8C11.5 8.135 11.451 8.253 11.352 8.352L5.852 13.852C5.753 13.951 5.635 14 5.5 14C5.365 14 5.247 13.951 5.148 13.852C5.049 13.753 5 13.635 5 13.5Z";
const GLYPH_U_E974: &str = "M4.002 9.498C4.002 9.361 4.051 9.244 4.148 9.146L7.295 6L4.148 2.854C4.051 2.756 4.002 2.639 4.002 2.502C4.002 2.365 4.05 2.247 4.146 2.147C4.241 2.048 4.359 1.998 4.5 1.998C4.637 1.998 4.754 2.047 4.852 2.145L8.355 5.648C8.453 5.746 8.502 5.863 8.502 6C8.502 6.137 8.453 6.254 8.355 6.352L4.852 9.855C4.754 9.953 4.637 10.002 4.5 10.002C4.359 10.002 4.241 9.952 4.146 9.853C4.05 9.753 4.002 9.635 4.002 9.498Z";
const GLYPH_U_E710: &str = "M10.5 5.625C10.5 5.727 10.463 5.814 10.389 5.889C10.314 5.963 10.227 6 10.125 6L6 6L6 10.125C6 10.227 5.963 10.314 5.889 10.389C5.814 10.463 5.727 10.5 5.625 10.5C5.523 10.5 5.436 10.463 5.361 10.389C5.287 10.314 5.25 10.227 5.25 10.125L5.25 6L1.125 6C1.023 6 0.936 5.963 0.861 5.889C0.787 5.814 0.75 5.727 0.75 5.625C0.75 5.523 0.787 5.436 0.861 5.361C0.936 5.287 1.023 5.25 1.125 5.25L5.25 5.25L5.25 1.125C5.25 1.023 5.287 0.936 5.361 0.861C5.436 0.787 5.523 0.75 5.625 0.75C5.727 0.75 5.814 0.787 5.889 0.861C5.963 0.936 6 1.023 6 1.125L6 5.25L10.125 5.25C10.227 5.25 10.314 5.287 10.389 5.361C10.463 5.436 10.5 5.523 10.5 5.625Z";
const GLYPH_U_E711: &str = "M6.152 5.625L9.639 9.111C9.713 9.186 9.75 9.273 9.75 9.375C9.75 9.477 9.713 9.564 9.639 9.639C9.564 9.713 9.477 9.75 9.375 9.75C9.273 9.75 9.186 9.713 9.111 9.639L5.625 6.152L2.139 9.639C2.064 9.713 1.977 9.75 1.875 9.75C1.773 9.75 1.686 9.713 1.611 9.639C1.537 9.564 1.5 9.477 1.5 9.375C1.5 9.273 1.537 9.186 1.611 9.111L5.098 5.625L1.611 2.139C1.537 2.064 1.5 1.977 1.5 1.875C1.5 1.773 1.537 1.686 1.611 1.611C1.686 1.537 1.773 1.5 1.875 1.5C1.977 1.5 2.064 1.537 2.139 1.611L5.625 5.098L9.111 1.611C9.186 1.537 9.273 1.5 9.375 1.5C9.477 1.5 9.564 1.537 9.639 1.611C9.713 1.686 9.75 1.773 9.75 1.875C9.75 1.977 9.713 2.064 9.639 2.139Z";
const GLYPH_U_E915: &str = "M3.75 6L3.75 5.953C3.75 5.648 3.811 5.362 3.932 5.095C4.053 4.827 4.217 4.594 4.424 4.395C4.631 4.195 4.87 4.038 5.142 3.923C5.413 3.808 5.699 3.75 6 3.75C6.312 3.75 6.605 3.809 6.879 3.926C7.152 4.043 7.391 4.203 7.594 4.406C7.797 4.609 7.957 4.848 8.074 5.121C8.191 5.395 8.25 5.688 8.25 6C8.25 6.312 8.191 6.605 8.074 6.879C7.957 7.152 7.797 7.391 7.594 7.594C7.391 7.797 7.152 7.957 6.879 8.074C6.605 8.191 6.312 8.25 6 8.25C5.688 8.25 5.395 8.191 5.121 8.074C4.848 7.957 4.609 7.797 4.406 7.594C4.203 7.391 4.043 7.152 3.926 6.879C3.809 6.605 3.75 6.312 3.75 6Z";
const GLYPH_U_EA38: &str = "M7.5 9.211L3.758 12.953C3.659 13.052 3.542 13.102 3.406 13.102C3.266 13.102 3.146 13.052 3.047 12.953C2.948 12.854 2.898 12.734 2.898 12.594C2.898 12.458 2.948 12.341 3.047 12.242L6.789 8.5L1.5 8.5C1.365 8.5 1.247 8.451 1.148 8.352C1.049 8.253 1 8.135 1 8C1 7.865 1.049 7.747 1.148 7.648C1.247 7.549 1.365 7.5 1.5 7.5L6.789 7.5L3.047 3.758C2.948 3.659 2.898 3.539 2.898 3.398C2.898 3.258 2.949 3.139 3.051 3.043C3.152 2.947 3.271 2.898 3.406 2.898C3.542 2.898 3.659 2.948 3.758 3.047L7.5 6.789L7.5 1.5C7.5 1.365 7.549 1.247 7.648 1.148C7.747 1.049 7.865 1 8 1C8.135 1 8.253 1.049 8.352 1.148C8.451 1.247 8.5 1.365 8.5 1.5L8.5 6.789L12.242 3.047C12.341 2.948 12.461 2.898 12.602 2.898C12.737 2.898 12.854 2.948 12.953 3.047C13.052 3.146 13.102 3.263 13.102 3.398C13.102 3.539 13.052 3.659 12.953 3.758L9.211 7.5L14.5 7.5C14.635 7.5 14.753 7.549 14.852 7.648C14.951 7.747 15 7.865 15 8C15 8.135 14.951 8.253 14.852 8.352C14.753 8.451 14.635 8.5 14.5 8.5L9.211 8.5L12.953 12.242C13.052 12.341 13.102 12.458 13.102 12.594C13.102 12.729 13.053 12.848 12.957 12.949C12.861 13.051 12.742 13.102 12.602 13.102C12.461 13.102 12.341 13.052 12.242 12.953L8.5 9.211L8.5 14.5C8.5 14.635 8.451 14.753 8.352 14.852C8.253 14.951 8.135 15 8 15C7.865 15 7.747 14.951 7.648 14.852C7.549 14.753 7.5 14.635 7.5 14.5Z";
const GLYPH_U_E8FB: &str = "M0 7.5C0 7.365 0.049 7.247 0.148 7.148C0.247 7.049 0.365 7 0.5 7C0.635 7 0.753 7.049 0.852 7.148L5.5 11.789L15.148 2.148C15.247 2.049 15.365 2 15.5 2C15.635 2 15.753 2.049 15.852 2.148C15.951 2.247 16 2.365 16 2.5C16 2.635 15.951 2.753 15.852 2.852L5.852 12.852C5.753 12.951 5.635 13 5.5 13C5.365 13 5.247 12.951 5.148 12.852L0.148 7.852C0.049 7.753 0 7.635 0 7.5Z";
const GLYPH_U_E8C9: &str = "M5 2.938C5 2.531 5.081 2.15 5.242 1.793C5.404 1.436 5.621 1.125 5.895 0.859C6.168 0.594 6.487 0.384 6.852 0.23C7.216 0.077 7.599 0 8 0C8.401 0 8.784 0.077 9.148 0.23C9.513 0.384 9.832 0.594 10.105 0.859C10.379 1.125 10.596 1.436 10.758 1.793C10.919 2.15 11 2.531 11 2.938C11 3.505 10.966 4.068 10.898 4.625C10.831 5.182 10.737 5.737 10.617 6.289C10.497 6.857 10.372 7.427 10.242 8C10.112 8.573 9.956 9.135 9.773 9.688C9.706 9.885 9.621 10.062 9.52 10.219C9.418 10.375 9.281 10.516 9.109 10.641C8.786 10.88 8.417 11 8 11C7.594 11 7.224 10.88 6.891 10.641C6.719 10.521 6.582 10.382 6.48 10.223C6.379 10.064 6.294 9.885 6.227 9.688C6.044 9.135 5.887 8.573 5.754 8C5.621 7.427 5.495 6.854 5.375 6.281C5.26 5.729 5.169 5.176 5.102 4.621C5.034 4.066 5 3.505 5 2.938ZM10 2.961C10 2.69 9.945 2.436 9.836 2.199C9.727 1.962 9.581 1.755 9.398 1.578C9.216 1.401 9.004 1.26 8.762 1.156C8.52 1.052 8.266 1 8 1C7.734 1 7.48 1.052 7.238 1.156C6.996 1.26 6.784 1.401 6.602 1.578C6.419 1.755 6.273 1.962 6.164 2.199C6.055 2.436 6 2.69 6 2.961C6 3.424 6.026 3.887 6.078 4.348C6.13 4.809 6.199 5.266 6.285 5.719C6.371 6.172 6.469 6.624 6.578 7.074C6.688 7.525 6.799 7.974 6.914 8.422C6.956 8.589 6.997 8.754 7.039 8.918C7.081 9.082 7.13 9.245 7.188 9.406C7.255 9.589 7.357 9.733 7.492 9.84C7.628 9.947 7.797 10 8 10C8.198 10 8.366 9.947 8.504 9.84C8.642 9.733 8.747 9.589 8.82 9.406C8.878 9.266 8.923 9.12 8.957 8.969C8.991 8.818 9.029 8.669 9.07 8.523C9.19 8.07 9.306 7.615 9.418 7.156C9.53 6.698 9.629 6.236 9.715 5.77C9.801 5.303 9.87 4.836 9.922 4.367C9.974 3.898 10 3.43 10 2.961ZM6 13.961C6 13.69 6.055 13.436 6.164 13.199C6.273 12.962 6.419 12.755 6.602 12.578C6.784 12.401 6.996 12.26 7.238 12.156C7.48 12.052 7.734 12 8 12C8.271 12 8.529 12.053 8.773 12.16C9.018 12.267 9.23 12.41 9.41 12.59C9.59 12.77 9.733 12.982 9.84 13.227C9.947 13.471 10 13.729 10 14C10 14.276 9.947 14.535 9.84 14.777C9.733 15.02 9.59 15.23 9.41 15.41C9.23 15.59 9.018 15.733 8.773 15.84C8.529 15.947 8.271 16 8 16C7.719 16 7.456 15.947 7.211 15.84C6.966 15.733 6.754 15.587 6.574 15.402C6.395 15.217 6.254 15.001 6.152 14.754C6.051 14.507 6 14.242 6 13.961ZM9 14C9 13.865 8.974 13.736 8.922 13.613C8.87 13.491 8.798 13.384 8.707 13.293C8.616 13.202 8.509 13.13 8.387 13.078C8.264 13.026 8.135 13 8 13C7.859 13 7.729 13.026 7.609 13.078C7.49 13.13 7.384 13.202 7.293 13.293C7.202 13.384 7.13 13.49 7.078 13.609C7.026 13.729 7 13.859 7 14C7 14.141 7.026 14.272 7.078 14.395C7.13 14.517 7.201 14.622 7.289 14.711C7.378 14.799 7.483 14.87 7.605 14.922C7.728 14.974 7.859 15 8 15C8.141 15 8.271 14.974 8.391 14.922C8.51 14.87 8.616 14.798 8.707 14.707C8.798 14.616 8.87 14.51 8.922 14.391C8.974 14.271 9 14.141 9 14Z";
const GLYPH_U_EDD9: &str = "M1 4Q1 3.633 1.172 3.311Q1.344 2.988 1.645 2.781L5.43 0.18Q5.562 0.09 5.699 0.045Q5.836 0 6 0Q6.203 0 6.387 0.078Q6.57 0.156 6.705 0.291Q6.84 0.426 6.92 0.605Q7 0.785 7 0.992L7 7.008Q7 7.215 6.92 7.395Q6.84 7.574 6.705 7.709Q6.57 7.844 6.387 7.922Q6.203 8 6 8Q5.691 8 5.43 7.82L1.645 5.219Q1.344 5.012 1.172 4.689Q1 4.367 1 4Z";
const GLYPH_U_EDDA: &str = "M1 7.008L1 0.992Q1 0.785 1.08 0.605Q1.16 0.426 1.295 0.291Q1.43 0.156 1.611 0.078Q1.793 0 2 0Q2.309 0 2.57 0.18L6.355 2.781Q6.66 2.992 6.83 3.312Q7 3.633 7 4Q7 4.367 6.83 4.688Q6.66 5.008 6.355 5.219L2.57 7.82Q2.309 8 2 8Q1.793 8 1.611 7.922Q1.43 7.844 1.295 7.709Q1.16 7.574 1.08 7.395Q1 7.215 1 7.008Z";

impl SegoeGlyph {
    /// All registered `SegoeIcons.ttf` glyph variants.
    pub const ALL: [Self; GLYPH_COUNT] = [
        Self::PopupIndicator,
        Self::ChevronUp,
        Self::ChevronDown,
        Self::Delete,
        Self::StatusCircle,
        Self::StatusWarning,
        Self::StatusError,
        Self::StatusSuccess,
        Self::StatusInfo,
        Self::CheckMark,
        Self::Hyphen,
        Self::Search,
        Self::RevealPassword,
        Self::ChevronRight,
        Self::ChevronRightMed,
        Self::Add,
        Self::ChromeClose,
        Self::RadioBullet,
        Self::BadgeAttention,
        Self::BadgeAccept,
        Self::BadgeImportant,
        Self::CaretLeftSolid8,
        Self::CaretRightSolid8,
    ];

    /// Unicode PUA codepoint in `SegoeIcons.ttf`.
    pub const fn codepoint(self) -> char {
        match self {
            Self::PopupIndicator => '\u{EC8F}',
            Self::ChevronUp => '\u{E70E}',
            Self::ChevronDown => '\u{E70D}',
            Self::Delete => '\u{E894}',
            Self::StatusCircle => '\u{F136}',
            Self::StatusWarning => '\u{F13C}',
            Self::StatusError => '\u{F13D}',
            Self::StatusSuccess => '\u{F13E}',
            Self::StatusInfo => '\u{F13F}',
            Self::CheckMark => '\u{E73E}',
            Self::Hyphen => '\u{E738}',
            Self::Search => '\u{E721}',
            Self::RevealPassword => '\u{F78D}',
            Self::ChevronRight => '\u{E76C}',
            Self::ChevronRightMed => '\u{E974}',
            Self::Add => '\u{E710}',
            Self::ChromeClose => '\u{E711}',
            Self::RadioBullet => '\u{E915}',
            Self::BadgeAttention => '\u{EA38}',
            Self::BadgeAccept => '\u{E8FB}',
            Self::BadgeImportant => '\u{E8C9}',
            Self::CaretLeftSolid8 => '\u{EDD9}',
            Self::CaretRightSolid8 => '\u{EDDA}',
        }
    }

    /// Native em-box size in DIPs (`8.0` for `8px`-native carets, `12.0` for `12px`-native glyphs,
    /// `16.0` for `16px`-native glyphs).
    pub const fn em_box(self) -> f32 {
        match self {
            Self::CaretLeftSolid8 | Self::CaretRightSolid8 => 8.0,
            Self::PopupIndicator
            | Self::Delete
            | Self::CheckMark
            | Self::Hyphen
            | Self::RevealPassword
            | Self::ChevronRightMed
            | Self::Add
            | Self::ChromeClose
            | Self::RadioBullet => 12.0,
            Self::ChevronUp
            | Self::ChevronDown
            | Self::StatusCircle
            | Self::StatusWarning
            | Self::StatusError
            | Self::StatusSuccess
            | Self::StatusInfo
            | Self::Search
            | Self::ChevronRight
            | Self::BadgeAttention
            | Self::BadgeAccept
            | Self::BadgeImportant => 16.0,
        }
    }

    /// Raw SVG path string in `0..em_box()` coordinates.
    pub const fn svg_path_data(self) -> &'static str {
        match self {
            Self::PopupIndicator => GLYPH_U_EC8F,
            Self::ChevronUp => GLYPH_U_E70E,
            Self::ChevronDown => GLYPH_U_E70D,
            Self::Delete => GLYPH_U_E894,
            Self::StatusCircle => GLYPH_U_F136,
            Self::StatusWarning => GLYPH_U_F13C,
            Self::StatusError => GLYPH_U_F13D,
            Self::StatusSuccess => GLYPH_U_F13E,
            Self::StatusInfo => GLYPH_U_F13F,
            Self::CheckMark => GLYPH_U_E73E,
            Self::Hyphen => GLYPH_U_E738,
            Self::Search => GLYPH_U_E721,
            Self::RevealPassword => GLYPH_U_F78D,
            Self::ChevronRight => GLYPH_U_E76C,
            Self::ChevronRightMed => GLYPH_U_E974,
            Self::Add => GLYPH_U_E710,
            Self::ChromeClose => GLYPH_U_E711,
            Self::RadioBullet => GLYPH_U_E915,
            Self::BadgeAttention => GLYPH_U_EA38,
            Self::BadgeAccept => GLYPH_U_E8FB,
            Self::BadgeImportant => GLYPH_U_E8C9,
            Self::CaretLeftSolid8 => GLYPH_U_EDD9,
            Self::CaretRightSolid8 => GLYPH_U_EDDA,
        }
    }

    /// Returns the lazily parsed, process-wide cached Direct2D [`Path`] for this glyph.
    pub fn path(self) -> &'static Path {
        static CACHE: [OnceLock<Path>; GLYPH_COUNT] = [const { OnceLock::new() }; GLYPH_COUNT];
        CACHE[self as usize].get_or_init(|| svg_path(self.svg_path_data()))
    }
}

/// Paints a cached [`SegoeGlyph`] scaled cleanly from its native [`SegoeGlyph::em_box`] to
/// `size × size` DIPs in `ink`.
pub fn paint_segoe_glyph(glyph: SegoeGlyph, size: f32, ink: Hsla) -> Painter {
    let scale = size / glyph.em_box();
    let p = if (scale - 1.0).abs() > 1e-4 {
        Painter::new().scale(scale, scale)
    } else {
        Painter::new()
    };
    p.fill_color(ink).fill_path(glyph.path(), FillRule::NonZero)
}

// ── Symmetric `16×16` Rotating Chevron ───────────────────────────────────────

/// Symmetric centered `16×16` chevron matching WinUI 3's `10.67×6.00dip` visual mass and
/// `4/3` DIP (`1.333dip`) rounded stroke around the exact geometric center `(8.0, 8.0)`.
///
/// Symmetry (`±dx = 3.5 × 4/3`, `±dy = 1.75 × 4/3`) guarantees zero center drift or wobble
/// during `0° ↔ 180°` rotation, and its maximum vertex radius plus half-stroke (`5.88dip`)
/// stays comfortably inside the `8.0dip` half-box at every angle with zero clipping.
pub const ANIMATED_CHEVRON_BOX_SIZE: f32 = 16.0;
pub const ANIMATED_CHEVRON_SCALE: f32 = 4.0 / 3.0;
pub const ANIMATED_CHEVRON_CENTER: f32 = ANIMATED_CHEVRON_BOX_SIZE * 0.5;
pub const ANIMATED_CHEVRON_STROKE_WIDTH: f32 = 4.0 / 3.0;
pub const ANIMATED_CHEVRON_HALF_WIDTH: f32 = 3.5 * ANIMATED_CHEVRON_SCALE;
pub const ANIMATED_CHEVRON_HALF_HEIGHT: f32 = 1.75 * ANIMATED_CHEVRON_SCALE;
pub const ANIMATED_CHEVRON_X: [f32; 3] = [
    ANIMATED_CHEVRON_CENTER - ANIMATED_CHEVRON_HALF_WIDTH,
    ANIMATED_CHEVRON_CENTER,
    ANIMATED_CHEVRON_CENTER + ANIMATED_CHEVRON_HALF_WIDTH,
];
pub const ANIMATED_CHEVRON_DY: [f32; 3] = [
    -ANIMATED_CHEVRON_HALF_HEIGHT,
    ANIMATED_CHEVRON_HALF_HEIGHT,
    -ANIMATED_CHEVRON_HALF_HEIGHT,
];

/// Paints the symmetric `16×16` chevron rotated clockwise around `(8.0, 8.0)` by `angle_rad`
/// radians (`0.0` = collapsed pointing down `v`, `std::f32::consts::PI` = expanded pointing
/// up `^`). Direct2D transforms the vector polyline directly for crisp antialiasing at every
/// intermediate angle with zero raster blur or center wobble.
pub fn paint_animated_chevron_up_down(ink: Hsla, angle_rad: f32) -> Painter {
    Painter::new()
        .translate(px(ANIMATED_CHEVRON_CENTER), px(ANIMATED_CHEVRON_CENTER))
        .rotate(angle_rad)
        .stroke_color(ink)
        .line_width(px(ANIMATED_CHEVRON_STROKE_WIDTH))
        .line_cap(LineCap::Round)
        .line_join(LineJoin::Round)
        .begin_path()
        .move_to(px(-ANIMATED_CHEVRON_HALF_WIDTH), px(ANIMATED_CHEVRON_DY[0]))
        .line_to(px(0.0), px(ANIMATED_CHEVRON_DY[1]))
        .line_to(px(ANIMATED_CHEVRON_HALF_WIDTH), px(ANIMATED_CHEVRON_DY[2]))
        .stroke()
}

/// GPU-driven `16×16` canvas hosting the symmetric chevron rotating smoothly `0° ↔ 180°`
/// (`chevron_angle: 0.0 ↔ std::f32::consts::PI` radians) around its exact center `(8.0, 8.0)`.
pub fn animated_chevron_up_down(
    chevron_angle: AnimatedValue,
    color: AdaptiveColor,
) -> impl IntoElement {
    canvas(move || {
        let ink = resolve_color(color);
        Painter::new()
            .translate(px(ANIMATED_CHEVRON_CENTER), px(ANIMATED_CHEVRON_CENTER))
            .rotate(&chevron_angle)
            .stroke_color(ink)
            .line_width(px(ANIMATED_CHEVRON_STROKE_WIDTH))
            .line_cap(LineCap::Round)
            .line_join(LineJoin::Round)
            .begin_path()
            .move_to(px(-ANIMATED_CHEVRON_HALF_WIDTH), px(ANIMATED_CHEVRON_DY[0]))
            .line_to(px(0.0), px(ANIMATED_CHEVRON_DY[1]))
            .line_to(px(ANIMATED_CHEVRON_HALF_WIDTH), px(ANIMATED_CHEVRON_DY[2]))
            .stroke()
    })
    .w(px(ANIMATED_CHEVRON_BOX_SIZE))
    .h(px(ANIMATED_CHEVRON_BOX_SIZE))
    .pointer_events(PointerEvents::None)
}

// ── Small `12×12` Animated Chevron Down (`DropDownButton` & `SplitButton`) ───

/// Exact WinUI 3 `AnimatedChevronDownSmallVisualSource` (`AnimatedChevronDownSmallVisualSource.cpp:150-162`)
/// geometry in a `12×12` DIP box: `8.10×4.60px` rounded-cap chevron polyline with `1.0px` stroke
/// (`2 * 3.55 + 1.0 = 8.10px` wide, `2 * 1.80 + 1.0 = 4.60px` tall).
pub const CHEVRON_DOWN_SMALL_BOX_SIZE: f32 = 12.0;
pub const CHEVRON_DOWN_SMALL_CENTER: f32 = CHEVRON_DOWN_SMALL_BOX_SIZE * 0.5;
pub const CHEVRON_DOWN_SMALL_STROKE_WIDTH: f32 = 1.0;
pub const CHEVRON_DOWN_SMALL_HALF_WIDTH: f32 = 3.55;
pub const CHEVRON_DOWN_SMALL_HALF_HEIGHT: f32 = 1.80;

/// Paints the WinUI 3 `12×12` small downward chevron (`AnimatedChevronDownSmallVisualSource.cpp:150-162`:
/// `8.10×4.60px` ink, `1.0px` rounded-cap stroke) translated vertically by `translate_y` DIPs
/// (for `DropDownButton` & `SplitButton` press/rebound animation).
pub fn paint_chevron_down_small(ink: Hsla, translate_y: f32) -> Painter {
    Painter::new()
        .translate(
            px(CHEVRON_DOWN_SMALL_CENTER),
            px(CHEVRON_DOWN_SMALL_CENTER + translate_y),
        )
        .stroke_color(ink)
        .line_width(px(CHEVRON_DOWN_SMALL_STROKE_WIDTH))
        .line_cap(LineCap::Round)
        .line_join(LineJoin::Round)
        .begin_path()
        .move_to(
            px(-CHEVRON_DOWN_SMALL_HALF_WIDTH),
            px(-CHEVRON_DOWN_SMALL_HALF_HEIGHT),
        )
        .line_to(px(0.0), px(CHEVRON_DOWN_SMALL_HALF_HEIGHT))
        .line_to(
            px(CHEVRON_DOWN_SMALL_HALF_WIDTH),
            px(-CHEVRON_DOWN_SMALL_HALF_HEIGHT),
        )
        .stroke()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_segoe_glyph_paths_parse_cleanly() {
        use nsh_core::canvas::{PathOp, parse_svg_path};

        assert_eq!(SegoeGlyph::ALL.len(), GLYPH_COUNT);
        for glyph in SegoeGlyph::ALL {
            assert!(!glyph.svg_path_data().is_empty());
            let em = glyph.em_box();
            assert!(em > 0.0);

            let ops = parse_svg_path(glyph.svg_path_data());
            assert!(
                ops.len() >= 4,
                "{glyph:?} must parse into non-trivial path ops"
            );

            let (mut min_x, mut min_y) = (f32::INFINITY, f32::INFINITY);
            let (mut max_x, mut max_y) = (f32::NEG_INFINITY, f32::NEG_INFINITY);
            let mut visit = |x: f32, y: f32| {
                min_x = min_x.min(x);
                min_y = min_y.min(y);
                max_x = max_x.max(x);
                max_y = max_y.max(y);
            };
            let mut has_close = false;
            for op in &ops {
                match *op {
                    PathOp::MoveTo(x, y) | PathOp::LineTo(x, y) => {
                        visit(x.get(|_| 0.0), y.get(|_| 0.0));
                    }
                    PathOp::QuadTo([cx, cy, x, y]) => {
                        visit(cx.get(|_| 0.0), cy.get(|_| 0.0));
                        visit(x.get(|_| 0.0), y.get(|_| 0.0));
                    }
                    PathOp::CubicTo([c1x, c1y, c2x, c2y, x, y]) => {
                        visit(c1x.get(|_| 0.0), c1y.get(|_| 0.0));
                        visit(c2x.get(|_| 0.0), c2y.get(|_| 0.0));
                        visit(x.get(|_| 0.0), y.get(|_| 0.0));
                    }
                    PathOp::Close => has_close = true,
                    _ => {}
                }
            }
            assert!(
                has_close,
                "{glyph:?} must contain at least one closed contour"
            );
            assert!(
                min_x >= -0.05 && min_y >= -0.05 && max_x <= em + 0.05 && max_y <= em + 0.05,
                "{glyph:?} bounds ({min_x}, {min_y})..=({max_x}, {max_y}) exceed 0..={em}"
            );
            assert!(
                (max_x - min_x) > 0.5 && (max_y - min_y) > 0.5,
                "{glyph:?} must have non-empty bounding geometry, got {}x{}",
                max_x - min_x,
                max_y - min_y
            );

            let _ = glyph.path();
            let _ = paint_segoe_glyph(glyph, em, Hsla::default());
        }
    }

    #[test]
    fn segoe_glyph_codepoints_match_winui3() {
        assert_eq!(SegoeGlyph::PopupIndicator.codepoint(), '\u{EC8F}');
        assert_eq!(SegoeGlyph::ChevronUp.codepoint(), '\u{E70E}');
        assert_eq!(SegoeGlyph::ChevronDown.codepoint(), '\u{E70D}');
        assert_eq!(SegoeGlyph::Delete.codepoint(), '\u{E894}');
        assert_eq!(SegoeGlyph::StatusCircle.codepoint(), '\u{F136}');
        assert_eq!(SegoeGlyph::StatusWarning.codepoint(), '\u{F13C}');
        assert_eq!(SegoeGlyph::StatusError.codepoint(), '\u{F13D}');
        assert_eq!(SegoeGlyph::StatusSuccess.codepoint(), '\u{F13E}');
        assert_eq!(SegoeGlyph::StatusInfo.codepoint(), '\u{F13F}');
        assert_eq!(SegoeGlyph::CheckMark.codepoint(), '\u{E73E}');
        assert_eq!(SegoeGlyph::Hyphen.codepoint(), '\u{E738}');
        assert_eq!(SegoeGlyph::Search.codepoint(), '\u{E721}');
        assert_eq!(SegoeGlyph::RevealPassword.codepoint(), '\u{F78D}');
        assert_eq!(SegoeGlyph::ChevronRight.codepoint(), '\u{E76C}');
        assert_eq!(SegoeGlyph::ChevronRightMed.codepoint(), '\u{E974}');
        assert_eq!(SegoeGlyph::Add.codepoint(), '\u{E710}');
        assert_eq!(SegoeGlyph::ChromeClose.codepoint(), '\u{E711}');
        assert_eq!(SegoeGlyph::RadioBullet.codepoint(), '\u{E915}');
        assert_eq!(SegoeGlyph::BadgeAttention.codepoint(), '\u{EA38}');
        assert_eq!(SegoeGlyph::BadgeAccept.codepoint(), '\u{E8FB}');
        assert_eq!(SegoeGlyph::BadgeImportant.codepoint(), '\u{E8C9}');
        assert_eq!(SegoeGlyph::RadioBullet.em_box(), 12.0);
        assert_eq!(SegoeGlyph::BadgeAttention.em_box(), 16.0);
        assert_eq!(SegoeGlyph::BadgeAccept.em_box(), 16.0);
        assert_eq!(SegoeGlyph::BadgeImportant.em_box(), 16.0);
        assert_eq!(SegoeGlyph::CaretLeftSolid8.codepoint(), '\u{EDD9}');
        assert_eq!(SegoeGlyph::CaretRightSolid8.codepoint(), '\u{EDDA}');
        assert_eq!(SegoeGlyph::CaretLeftSolid8.em_box(), 8.0);
        assert_eq!(SegoeGlyph::CaretRightSolid8.em_box(), 8.0);
    }

    #[test]
    fn chevron_down_small_geometry_matches_winui3_visual_source() {
        let ink_w = CHEVRON_DOWN_SMALL_HALF_WIDTH * 2.0 + CHEVRON_DOWN_SMALL_STROKE_WIDTH;
        let ink_h = CHEVRON_DOWN_SMALL_HALF_HEIGHT * 2.0 + CHEVRON_DOWN_SMALL_STROKE_WIDTH;
        assert!((ink_w - 8.10).abs() < 1e-4);
        assert!((ink_h - 4.60).abs() < 1e-4);
        assert_eq!(CHEVRON_DOWN_SMALL_BOX_SIZE, 12.0);
        assert_eq!(CHEVRON_DOWN_SMALL_STROKE_WIDTH, 1.0);

        // Full press/rebound TranslateY excursion (-0.75..=+1.875px) stays strictly inside 12×12.
        let half_ink_h = CHEVRON_DOWN_SMALL_HALF_HEIGHT + CHEVRON_DOWN_SMALL_STROKE_WIDTH * 0.5;
        assert!(CHEVRON_DOWN_SMALL_CENTER - 0.75 - half_ink_h > 0.0);
        assert!(CHEVRON_DOWN_SMALL_CENTER + 1.875 + half_ink_h < CHEVRON_DOWN_SMALL_BOX_SIZE);

        let _ = paint_chevron_down_small(Hsla::default(), 0.0);
        let _ = paint_chevron_down_small(Hsla::default(), 1.875);
        let _ = paint_chevron_down_small(Hsla::default(), -0.75);
    }

    #[test]
    fn animated_chevron_geometry_is_symmetric_and_rotation_safe() {
        let w = (ANIMATED_CHEVRON_X[2] - ANIMATED_CHEVRON_X[0]) + ANIMATED_CHEVRON_STROKE_WIDTH;
        let h = (ANIMATED_CHEVRON_DY[1] - ANIMATED_CHEVRON_DY[0]) + ANIMATED_CHEVRON_STROKE_WIDTH;
        assert!((w - 10.67).abs() < 0.02);
        assert!((h - 6.00).abs() < 1e-4);

        // Exact symmetry around `(8.0, 8.0)` guarantees zero center drift when rotating 0° <-> 180°.
        assert_eq!(ANIMATED_CHEVRON_X[1], ANIMATED_CHEVRON_CENTER);
        assert!(
            ((ANIMATED_CHEVRON_X[0] + ANIMATED_CHEVRON_X[2]) * 0.5 - ANIMATED_CHEVRON_CENTER).abs()
                < 1e-6
        );
        assert_eq!(ANIMATED_CHEVRON_DY[0], ANIMATED_CHEVRON_DY[2]);
        assert_eq!(ANIMATED_CHEVRON_DY[0], -ANIMATED_CHEVRON_DY[1]);
        const { assert!(ANIMATED_CHEVRON_DY[1] > 0.0) };

        // Swept radius including round caps stays strictly inside the `16×16` box at every angle.
        let max_radius = ANIMATED_CHEVRON_HALF_WIDTH.hypot(ANIMATED_CHEVRON_HALF_HEIGHT)
            + ANIMATED_CHEVRON_STROKE_WIDTH * 0.5;
        assert!(max_radius < ANIMATED_CHEVRON_CENTER);

        let _ = paint_animated_chevron_up_down(Hsla::default(), 0.0);
        let _ = paint_animated_chevron_up_down(Hsla::default(), std::f32::consts::FRAC_PI_2);
        let _ = paint_animated_chevron_up_down(Hsla::default(), std::f32::consts::PI);
    }
}
