//! Official Microsoft WinUI 3 `TreeView` & `TreeViewItem` (`TreeView_themeresources.xaml`,
//! `TreeView.xaml`, `TreeViewItem.xaml`):
//! - Single selection ([`tree_view`]) and multi-selection ([`tree_view_multi`]).
//! - `32px` outer row height (`TreeViewItemMinHeight = 28px` backplate + `(4, 2, 4, 2)`
//!   `TreeViewItemPresenterMargin`), `4px` `ControlCornerRadius`, and `16px` left indent per
//!   nesting depth (`TreeViewItemIndent = 16`).
//! - Branch chevron (`24×24` hit target, `12px` [`SegoeGlyph::ChevronRightMed`]) rotating
//!   smoothly `0°` (collapsed) `↔` `90°` (expanded) over `167ms` (`FAST_OUT_SLOW_IN`, `0ms`
//!   under `reduce_motion()`); leaf nodes reserve an equal `24px` indent so labels align cleanly.
//! - Exact WinUI 3 `TreeViewItem` fill states: resting transparent -> `SubtleFillColorSecondary`
//!   hover -> `SubtleFillColorTertiary` press; selected rows use `SubtleFillColorSecondary` at
//!   rest (`SubtleFillColorTertiary` hover / `SubtleFillColorSecondary` press); disabled rows
//!   use `SubtleFillColorDisabled` + `TextFillColorDisabled`.
//! - Single-mode selected row shows a `3×16px` `AccentFillColorDefault` left `SelectionIndicator`
//!   pill (`83ms` linear opacity + `167ms` `CURVE_CHEVRON_FLIP` `scale_y` entrance, `0.625` press
//!   squish, honoring `reduce_motion()`).
//! - Multi-mode renders a WinUI 3 inline `20×20px` check box (`3px` radius, `16px`
//!   [`SegoeGlyph::CheckMark`], `AccentFillColorDefault` checked / `ControlAltFillColorSecondary`
//!   + `1px` `ControlStrongStrokeColorDefault` unchecked).
//! - Full keyboard navigation (`Up`/`Down`/`Home`/`End` across visible flattened rows, `Right`
//!   expands collapsed branch or moves to first enabled child, `Left` collapses expanded branch
//!   or moves to parent, `Enter`/`Space` selects or toggles), single-Tab-stop roving focus,
//!   [`focus_ring`], and UIA `Tree` / `TreeItem` roles with `accessibility_level` and `expanded`.

use crate::{
    icons::{IconSource, paint_icon},
    primitives::{
        segoe_glyphs::{SegoeGlyph, paint_segoe_glyph},
        surface::focus_ring,
    },
    tokens::{
        CHECKBOX_SIZE, CONTROL_CORNER_RADIUS, CURVE_CHEVRON_FLIP, CURVE_LINEAR, DURATION_FAST_MS,
        DURATION_FASTER_MS, FAST_OUT_SLOW_IN, FluentColors, NAV_INDICATOR_HEIGHT,
        NAV_INDICATOR_WIDTH, SPACE_S, STROKE_THIN, TYPE_BODY, bezier_easing,
    },
};
use nsh_core::{
    AccessibilityRole, AccessibilityState, Checked, MouseEvent, PressEvent, TransformKind,
    element::{AdaptiveColor, FontWeight, Painter, canvas, color as resolve_color},
    geometry::px,
    keymap::When,
    prelude::*,
};
use std::rc::Rc;

/// Official WinUI 3 `TreeViewItem` outer slot height (`28px` backplate + `2px` top + `2px` bottom).
const TREE_ITEM_HEIGHT: f32 = 32.0;
/// Official `TreeViewItemPresenterMargin` (`4,2`).
const TREE_ITEM_BACKPLATE_MARGIN_X: f32 = 4.0;
const TREE_ITEM_BACKPLATE_MARGIN_Y: f32 = 2.0;
/// Official `TreeViewItemMinHeight` (`28px`).
const TREE_ITEM_BACKPLATE_MIN_HEIGHT: f32 = TREE_ITEM_HEIGHT - 2.0 * TREE_ITEM_BACKPLATE_MARGIN_Y;
/// Official `TreeViewItemIndent` (`16px` per depth level).
const TREE_ITEM_INDENT: f32 = 16.0;
/// Base horizontal padding inside the backplate pill.
const TREE_ITEM_PAD_LEFT: f32 = 4.0;
const TREE_ITEM_PAD_RIGHT: f32 = 8.0;
const TREE_ITEM_PAD_Y: f32 = 2.0;
/// Branch expand/collapse chevron `24×24` hit target and `12px` glyph.
const TREE_CHEVRON_BOX_SIZE: f32 = 24.0;
const TREE_CHEVRON_GLYPH_SIZE: f32 = 12.0;
/// Additional margin between the chevron box and label content (~12–14px total visual gap).
const TREE_CHEVRON_LABEL_GAP: f32 = 6.0;
const TREE_CHEVRON_COLLAPSED_DEG: f32 = 0.0;
const TREE_CHEVRON_EXPANDED_DEG: f32 = 90.0;
/// Optional leading `16px` icon and `8px` icon-to-label spacing.
const TREE_ICON_SIZE: f32 = 16.0;
const TREE_CONTENT_GAP: f32 = SPACE_S;
/// Inline multi-selection `20×20` check box geometry (`3px` corner radius, `16px` check glyph).
const TREE_CHECKBOX_RADIUS: f32 = 3.0;
const TREE_CHECK_GLYPH_SIZE: f32 = 16.0;
/// Single-selection `3×16` accent indicator pill geometry & press squish ratio.
const TREE_INDICATOR_RADIUS: f32 = 1.5;
const TREE_INDICATOR_PRESS_SCALE_Y: f32 = 0.625;

/// Hierarchical node specification for [`tree_view`] and [`tree_view_multi`].
#[derive(Clone, Debug)]
pub struct TreeNode<T: Clone + PartialEq + 'static> {
    pub id: T,
    pub label: SharedString,
    pub icon: Option<IconSource>,
    pub children: Vec<TreeNode<T>>,
    pub initially_expanded: bool,
    pub disabled: bool,
}

impl<T: Clone + PartialEq + 'static> TreeNode<T> {
    /// Creates an enabled leaf node with no children or icon.
    pub fn leaf(id: T, label: impl Into<SharedString>) -> Self {
        Self {
            id,
            label: label.into(),
            icon: None,
            children: Vec::new(),
            initially_expanded: false,
            disabled: false,
        }
    }

    /// Creates an enabled branch node with the given child nodes (collapsed by default).
    pub fn branch(id: T, label: impl Into<SharedString>, children: Vec<TreeNode<T>>) -> Self {
        Self {
            id,
            label: label.into(),
            icon: None,
            children,
            initially_expanded: false,
            disabled: false,
        }
    }

    /// Attaches a leading `16px` [`IconSource`] to this node.
    pub fn with_icon(mut self, icon: impl Into<IconSource>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// Controls whether this branch starts expanded on initial render.
    pub fn with_expanded(mut self, expanded: bool) -> Self {
        self.initially_expanded = expanded;
        self
    }

    /// Marks this node as disabled (non-interactive and muted foreground).
    pub fn with_disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Returns `true` when this node has one or more child nodes.
    #[inline]
    pub fn is_branch(&self) -> bool {
        !self.children.is_empty()
    }
}

/// Pre-order flattened metadata for one node in a tree, linking parent/children by dense index.
#[derive(Clone, Debug)]
struct FlatTreeNode<T: Clone + PartialEq + 'static> {
    id: T,
    label: SharedString,
    icon: Option<IconSource>,
    depth: usize,
    parent: Option<usize>,
    children: Vec<usize>,
    initially_expanded: bool,
    disabled: bool,
}

impl<T: Clone + PartialEq + 'static> FlatTreeNode<T> {
    #[inline]
    fn is_branch(&self) -> bool {
        !self.children.is_empty()
    }
}

/// Computes the left indentation in DIPs for a node at nesting `depth` (`depth * 16px`).
#[inline]
fn indent_px(depth: usize) -> f32 {
    (depth as f32) * TREE_ITEM_INDENT
}

/// Flattens a forest of [`TreeNode`]s in pre-order DFS, returning `(flat_nodes, root_indices)`.
fn flatten_tree<T: Clone + PartialEq + 'static>(
    nodes: Vec<TreeNode<T>>,
) -> (Vec<FlatTreeNode<T>>, Vec<usize>) {
    fn visit<T: Clone + PartialEq + 'static>(
        node: TreeNode<T>,
        depth: usize,
        parent: Option<usize>,
        out: &mut Vec<FlatTreeNode<T>>,
    ) -> usize {
        let idx = out.len();
        out.push(FlatTreeNode {
            id: node.id,
            label: node.label,
            icon: node.icon,
            depth,
            parent,
            children: Vec::new(),
            initially_expanded: node.initially_expanded && !node.children.is_empty(),
            disabled: node.disabled,
        });
        let mut child_indices = Vec::with_capacity(node.children.len());
        for child in node.children {
            let child_idx = visit(child, depth + 1, Some(idx), out);
            child_indices.push(child_idx);
        }
        out[idx].children = child_indices;
        idx
    }

    let mut out = Vec::new();
    let mut roots = Vec::with_capacity(nodes.len());
    for root in nodes {
        roots.push(visit(root, 0, None, &mut out));
    }
    (out, roots)
}

/// Collects the currently visible node indices in visual top-to-bottom order given each node's
/// expanded state.
fn visible_node_indices<T: Clone + PartialEq + 'static>(
    flat: &[FlatTreeNode<T>],
    roots: &[usize],
    expanded: &[bool],
) -> Vec<usize> {
    fn walk<T: Clone + PartialEq + 'static>(
        flat: &[FlatTreeNode<T>],
        idx: usize,
        expanded: &[bool],
        vis: &mut Vec<usize>,
    ) {
        vis.push(idx);
        if expanded.get(idx).copied().unwrap_or(false) {
            for &child in &flat[idx].children {
                walk(flat, child, expanded, vis);
            }
        }
    }

    let mut vis = Vec::with_capacity(flat.len());
    for &root in roots {
        walk(flat, root, expanded, &mut vis);
    }
    vis
}

/// Action resolved for the `Right` arrow key on a focused tree row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TreeRightAction {
    Expand(usize),
    Focus(usize),
}

/// Action resolved for the `Left` arrow key on a focused tree row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TreeLeftAction {
    Collapse(usize),
    Focus(usize),
}

/// Resolves WinUI 3 `TreeView` `Right` key behavior:
/// - Collapsed branch -> expand it.
/// - Expanded branch -> move focus to its first enabled child.
/// - Leaf -> no-op.
fn resolve_right_key<T: Clone + PartialEq + 'static>(
    flat: &[FlatTreeNode<T>],
    expanded: &[bool],
    current: usize,
) -> Option<TreeRightAction> {
    let node = flat.get(current)?;
    if !node.is_branch() {
        return None;
    }
    if !expanded.get(current).copied().unwrap_or(false) {
        return Some(TreeRightAction::Expand(current));
    }
    node.children
        .iter()
        .copied()
        .find(|&c| !flat[c].disabled)
        .map(TreeRightAction::Focus)
}

/// Resolves WinUI 3 `TreeView` `Left` key behavior:
/// - Expanded branch -> collapse it.
/// - Collapsed branch or leaf -> move focus to nearest enabled ancestor.
fn resolve_left_key<T: Clone + PartialEq + 'static>(
    flat: &[FlatTreeNode<T>],
    expanded: &[bool],
    current: usize,
) -> Option<TreeLeftAction> {
    let node = flat.get(current)?;
    if node.is_branch() && expanded.get(current).copied().unwrap_or(false) {
        return Some(TreeLeftAction::Collapse(current));
    }
    let mut parent = node.parent;
    while let Some(p) = parent {
        if !flat[p].disabled {
            return Some(TreeLeftAction::Focus(p));
        }
        parent = flat[p].parent;
    }
    None
}

fn first_visible_enabled<T: Clone + PartialEq + 'static>(
    flat: &[FlatTreeNode<T>],
    visible: &[usize],
) -> Option<usize> {
    visible.iter().copied().find(|&idx| !flat[idx].disabled)
}

fn last_visible_enabled<T: Clone + PartialEq + 'static>(
    flat: &[FlatTreeNode<T>],
    visible: &[usize],
) -> Option<usize> {
    visible.iter().copied().rfind(|&idx| !flat[idx].disabled)
}

fn prev_visible_enabled<T: Clone + PartialEq + 'static>(
    flat: &[FlatTreeNode<T>],
    visible: &[usize],
    current: usize,
) -> Option<usize> {
    let pos = visible.iter().position(|&idx| idx == current)?;
    if pos > 0
        && let Some(&prev) = visible[..pos].iter().rfind(|&&idx| !flat[idx].disabled)
    {
        return Some(prev);
    }
    first_visible_enabled(flat, visible)
}

fn next_visible_enabled<T: Clone + PartialEq + 'static>(
    flat: &[FlatTreeNode<T>],
    visible: &[usize],
    current: usize,
) -> Option<usize> {
    let pos = visible.iter().position(|&idx| idx == current)?;
    if pos + 1 < visible.len()
        && let Some(&next) = visible[pos + 1..].iter().find(|&&idx| !flat[idx].disabled)
    {
        return Some(next);
    }
    last_visible_enabled(flat, visible)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TreeSelectionMode {
    Single,
    Multi,
}

/// Resolves the single roving Tab-stop node among currently visible enabled rows.
fn roving_stop_node<T: Clone + PartialEq + 'static>(
    flat: &[FlatTreeNode<T>],
    visible: &[usize],
    mode: TreeSelectionMode,
    focused: Option<usize>,
    selected: Option<usize>,
    last_focused: Option<usize>,
) -> Option<usize> {
    let is_valid = |idx: usize| visible.contains(&idx) && !flat[idx].disabled;
    if let Some(i) = focused
        && is_valid(i)
    {
        return Some(i);
    }
    let candidates = match mode {
        TreeSelectionMode::Single => [selected, last_focused],
        TreeSelectionMode::Multi => [last_focused, selected],
    };
    for cand in candidates.into_iter().flatten() {
        if is_valid(cand) {
            return Some(cand);
        }
    }
    first_visible_enabled(flat, visible)
}

/// Renders a `16px` leading [`IconSource`] matching `TreeViewItem` foreground states.
fn leading_icon(source: IconSource, disabled: bool, pressed: Signal<bool>) -> impl IntoElement {
    let width = source.width_for_size(TREE_ICON_SIZE);
    let painter = canvas(move || {
        let ink = resolve_color(if disabled {
            FluentColors::text_disabled()
        } else if pressed.get() {
            FluentColors::text_secondary()
        } else {
            FluentColors::text_primary()
        });
        paint_icon(source, TREE_ICON_SIZE, ink)
    })
    .w(px(width))
    .h(px(TREE_ICON_SIZE))
    .pointer_events(PointerEvents::None);

    view()
        .w(px(width))
        .h(px(TREE_ICON_SIZE))
        .flex_shrink(0.0)
        .items_center()
        .justify_center()
        .child(painter)
}

/// Official WinUI 3 `TreeViewItem` inline `20×20` multi-selection check box (`3px` radius,
/// `16px` [`SegoeGlyph::CheckMark`], matching `ListViewItem` multi-select styling).
fn multi_check_indicator(
    checked: Rc<dyn Fn() -> bool>,
    hovered: Signal<bool>,
    pressed: Signal<bool>,
    disabled: bool,
) -> impl IntoElement {
    let (x1, y1, x2, y2) = FAST_OUT_SLOW_IN;
    let checked_bg = Rc::clone(&checked);
    let checked_border_w = Rc::clone(&checked);
    let checked_border_c = Rc::clone(&checked);
    let checked_glyph = Rc::clone(&checked);

    let check_glyph = canvas(move || {
        if !checked_glyph() {
            return Painter::new();
        }
        let ink = resolve_color(if disabled {
            FluentColors::text_on_accent_disabled()
        } else if pressed.get() {
            FluentColors::text_on_accent_secondary()
        } else {
            FluentColors::text_on_accent_primary()
        });
        paint_segoe_glyph(SegoeGlyph::CheckMark, TREE_CHECK_GLYPH_SIZE, ink)
    })
    .size(px(TREE_CHECK_GLYPH_SIZE))
    .pointer_events(PointerEvents::None);

    view()
        .size(px(CHECKBOX_SIZE))
        .flex_shrink(0.0)
        .rounded(px(TREE_CHECKBOX_RADIUS))
        .items_center()
        .justify_center()
        .border(move || px(if checked_border_w() { 0.0 } else { STROKE_THIN }))
        .border_color(move || {
            if checked_border_c() {
                AdaptiveColor::TRANSPARENT
            } else if disabled {
                FluentColors::control_strong_stroke_disabled()
            } else {
                FluentColors::control_strong_stroke_default()
            }
        })
        .bg(move || {
            if checked_bg() {
                if disabled {
                    FluentColors::accent_disabled()
                } else if pressed.get() {
                    FluentColors::accent_tertiary()
                } else if hovered.get() {
                    FluentColors::accent_secondary()
                } else {
                    FluentColors::accent_default()
                }
            } else {
                FluentColors::control_alt_secondary()
            }
        })
        .transition_colors()
        .duration(move || {
            if reduce_motion() {
                0.0
            } else {
                DURATION_FASTER_MS
            }
        })
        .ease_bezier(x1, y1, x2, y2)
        .pointer_events(PointerEvents::None)
        .child(check_glyph)
}

/// Official WinUI 3 `TreeViewItem` single-selection `3×16` rounded left accent `SelectionIndicator`
/// pill (`83ms` linear opacity + `167ms` `CURVE_CHEVRON_FLIP` `scale_y` entrance, `0.625` press
/// squish, honoring `reduce_motion()`).
fn selection_indicator_pill(
    is_selected: Rc<dyn Fn() -> bool>,
    pressed: Signal<bool>,
    disabled: bool,
) -> impl IntoElement {
    let initial_selected = untracked(|| is_selected());
    let ind_opacity = animated_value(if initial_selected { 1.0_f32 } else { 0.0_f32 });
    let ind_scale_y = animated_value(if initial_selected { 1.0_f32 } else { 0.0_f32 });
    let last_state = stored((initial_selected, false));

    {
        let selected_vis = Rc::clone(&is_selected);
        effect(move || {
            let sel = selected_vis();
            let is_pressed = !disabled && pressed.get();
            let (prev_sel, prev_pressed) = last_state.get();
            if sel == prev_sel && is_pressed == prev_pressed {
                return;
            }
            last_state.replace((sel, is_pressed));

            let target_opacity = if sel { 1.0_f32 } else { 0.0_f32 };
            let target_scale_y = if !sel {
                0.0_f32
            } else if is_pressed {
                TREE_INDICATOR_PRESS_SCALE_Y
            } else {
                1.0_f32
            };

            if reduce_motion() {
                ind_opacity.set(target_opacity);
                ind_scale_y.set(target_scale_y);
                return;
            }

            if sel != prev_sel {
                let _ = ind_opacity.timing(
                    target_opacity,
                    DURATION_FASTER_MS,
                    bezier_easing(CURVE_LINEAR),
                );
                if sel {
                    ind_scale_y.set(0.0);
                    let _ = ind_scale_y.timing(
                        target_scale_y,
                        DURATION_FAST_MS,
                        bezier_easing(CURVE_CHEVRON_FLIP),
                    );
                } else {
                    let _ = ind_scale_y.timing(
                        0.0,
                        DURATION_FASTER_MS,
                        bezier_easing(CURVE_CHEVRON_FLIP),
                    );
                }
            } else if sel && is_pressed != prev_pressed {
                let _ = ind_scale_y.timing(
                    target_scale_y,
                    DURATION_FAST_MS,
                    bezier_easing(FAST_OUT_SLOW_IN),
                );
            }
        });
    }

    view()
        .absolute()
        .left(px(0.0))
        .top(px(0.0))
        .bottom(px(0.0))
        .justify_center()
        .pointer_events(PointerEvents::None)
        .child(
            view()
                .w(px(NAV_INDICATOR_WIDTH))
                .h(px(NAV_INDICATOR_HEIGHT))
                .rounded(px(TREE_INDICATOR_RADIUS))
                .origin_center()
                .bg(move || {
                    if disabled {
                        FluentColors::accent_disabled()
                    } else {
                        FluentColors::accent_default()
                    }
                })
                .bind_opacity(&ind_opacity)
                .bind_transform(TransformKind::ScaleY, &ind_scale_y),
        )
}

/// Branch `24×24` expand/collapse chevron button with smooth `0° ↔ 90°` `167ms` `FAST_OUT_SLOW_IN`
/// rotation (`0ms` under `reduce_motion()`).
fn branch_chevron_button(
    expanded: Signal<bool>,
    disabled: bool,
    row_pressed: Signal<bool>,
    chevron_hovered: Signal<bool>,
) -> impl IntoElement {
    let initial_deg = if expanded.get_untracked() {
        TREE_CHEVRON_EXPANDED_DEG
    } else {
        TREE_CHEVRON_COLLAPSED_DEG
    };
    let chevron_deg = animated_value(initial_deg);
    let last_expanded = stored(expanded.get_untracked());

    effect(move || {
        let is_exp = expanded.get();
        if is_exp == last_expanded.get() {
            return;
        }
        last_expanded.replace(is_exp);
        let target = if is_exp {
            TREE_CHEVRON_EXPANDED_DEG
        } else {
            TREE_CHEVRON_COLLAPSED_DEG
        };
        if reduce_motion() {
            chevron_deg.set(target);
        } else {
            let _ = chevron_deg.timing(target, DURATION_FAST_MS, bezier_easing(FAST_OUT_SLOW_IN));
        }
    });

    let glyph = canvas(move || {
        let ink = resolve_color(if disabled {
            FluentColors::text_disabled()
        } else if row_pressed.get() {
            FluentColors::text_tertiary()
        } else {
            FluentColors::text_secondary()
        });
        paint_segoe_glyph(SegoeGlyph::ChevronRightMed, TREE_CHEVRON_GLYPH_SIZE, ink)
    })
    .size(px(TREE_CHEVRON_GLYPH_SIZE))
    .pointer_events(PointerEvents::None);

    let rotating_glyph = view()
        .size(px(TREE_CHEVRON_GLYPH_SIZE))
        .items_center()
        .justify_center()
        .origin_center()
        .pointer_events(PointerEvents::None)
        .bind_transform(TransformKind::Rotate, &chevron_deg)
        .child(glyph);

    view()
        .w(px(TREE_CHEVRON_BOX_SIZE))
        .h(px(TREE_CHEVRON_BOX_SIZE))
        .flex_shrink(0.0)
        .rounded(px(CONTROL_CORNER_RADIUS))
        .items_center()
        .justify_center()
        .focusable(false)
        .on_mouse_enter(move |_: &MouseEvent| {
            if !disabled {
                chevron_hovered.set(true);
            }
        })
        .on_mouse_leave(move |_: &MouseEvent| chevron_hovered.set(false))
        .on_press(move |_: &PressEvent| {
            if !disabled {
                expanded.set(!expanded.get_untracked());
            }
        })
        .child(rotating_glyph)
}

/// Shared reactive state passed through recursive subtree rendering.
struct TreeContext<T: Clone + PartialEq + 'static> {
    flat: Rc<Vec<FlatTreeNode<T>>>,
    expanded_flags: Rc<Vec<Signal<bool>>>,
    item_refs: Rc<Vec<ElementRef>>,
    focused_node: Signal<Option<usize>>,
    last_focused_node: Signal<Option<usize>>,
    tab_stop_node: Memo<Option<usize>>,
    is_selected_fn: Rc<dyn Fn(&T) -> bool>,
    on_activate: Rc<dyn Fn(T)>,
    mode: TreeSelectionMode,
}

fn render_subtree<T: Clone + PartialEq + 'static>(
    ctx: Rc<TreeContext<T>>,
    idx: usize,
) -> AnyElement {
    let (x1, y1, x2, y2) = FAST_OUT_SLOW_IN;
    let node = &ctx.flat[idx];
    let disabled = node.disabled;
    let is_branch = node.is_branch();
    let depth = node.depth;
    let indent = indent_px(depth);
    let label = node.label.clone();
    let icon_src = node.icon;
    let item_ref = ctx.item_refs[idx];
    let expanded_sig = ctx.expanded_flags[idx];
    let mode = ctx.mode;

    let hovered = signal(false);
    let pressed = signal(false);
    let chevron_hovered = signal(false);

    let val_for_sel = node.id.clone();
    let sel_fn = Rc::clone(&ctx.is_selected_fn);
    let is_selected: Rc<dyn Fn() -> bool> = Rc::new(move || sel_fn(&val_for_sel));

    let val_for_press = node.id.clone();
    let activate_press = Rc::clone(&ctx.on_activate);
    let focused_node = ctx.focused_node;
    let last_focused_node = ctx.last_focused_node;
    let tab_stop_node = ctx.tab_stop_node;

    let sel_bg = Rc::clone(&is_selected);
    let sel_a11y = Rc::clone(&is_selected);
    let a11y_label = label.clone();

    let mut backplate = view()
        .relative()
        .w_full()
        .flex_1()
        .min_h(px(TREE_ITEM_BACKPLATE_MIN_HEIGHT))
        .pl(px(TREE_ITEM_PAD_LEFT + indent))
        .pr(px(TREE_ITEM_PAD_RIGHT))
        .py(px(TREE_ITEM_PAD_Y))
        .rounded(px(CONTROL_CORNER_RADIUS))
        .flex_row()
        .items_center()
        .bg(move || {
            let selected = sel_bg();
            if disabled {
                FluentColors::subtle_disabled()
            } else if selected {
                if pressed.get() {
                    FluentColors::subtle_secondary()
                } else if hovered.get() {
                    FluentColors::subtle_tertiary()
                } else {
                    FluentColors::subtle_secondary()
                }
            } else if pressed.get() {
                FluentColors::subtle_tertiary()
            } else if hovered.get() {
                FluentColors::subtle_secondary()
            } else {
                FluentColors::subtle_transparent()
            }
        })
        .transition_colors()
        .duration(move || {
            if reduce_motion() {
                0.0
            } else {
                DURATION_FASTER_MS
            }
        })
        .ease_bezier(x1, y1, x2, y2);

    match mode {
        TreeSelectionMode::Single => {
            backplate = backplate.child(selection_indicator_pill(
                Rc::clone(&is_selected),
                pressed,
                disabled,
            ));
        }
        TreeSelectionMode::Multi => {
            backplate = backplate.child(view().ml(px(SPACE_S)).mr(px(4.0)).flex_shrink(0.0).child(
                multi_check_indicator(Rc::clone(&is_selected), hovered, pressed, disabled),
            ));
        }
    }

    if is_branch {
        backplate = backplate.child(branch_chevron_button(
            expanded_sig,
            disabled,
            pressed,
            chevron_hovered,
        ));
    } else {
        // Reserve the exact `24px` chevron column width so leaf labels align cleanly with siblings.
        backplate = backplate.child(
            view()
                .w(px(TREE_CHEVRON_BOX_SIZE))
                .h(px(TREE_CHEVRON_BOX_SIZE))
                .flex_shrink(0.0)
                .pointer_events(PointerEvents::None),
        );
    }

    let mut content_row = view()
        .flex_1()
        .min_w(px(0.0))
        .ml(px(TREE_CHEVRON_LABEL_GAP))
        .flex_row()
        .items_center()
        .gap(px(TREE_CONTENT_GAP))
        .pointer_events(PointerEvents::None);

    if let Some(src) = icon_src {
        content_row = content_row.child(leading_icon(src, disabled, pressed));
    }

    content_row = content_row.child(
        text(label)
            .text_size(px(TYPE_BODY))
            .font_weight(FontWeight::NORMAL)
            .text_color(move || {
                if disabled {
                    FluentColors::text_disabled()
                } else if pressed.get() {
                    FluentColors::text_secondary()
                } else {
                    FluentColors::text_primary()
                }
            }),
    );

    backplate = backplate.child(content_row);

    let row = view()
        .element_ref(&item_ref)
        .w_full()
        .min_h(px(TREE_ITEM_HEIGHT))
        .px(px(TREE_ITEM_BACKPLATE_MARGIN_X))
        .py(px(TREE_ITEM_BACKPLATE_MARGIN_Y))
        .flex_col()
        .rounded(px(CONTROL_CORNER_RADIUS))
        .focusable(move || !disabled && tab_stop_node.get() == Some(idx))
        .disabled(disabled)
        .role(AccessibilityRole::TreeItem)
        .accessibility_level((depth + 1) as u32)
        .label(a11y_label)
        .accessibility_state(move || {
            let selected = sel_a11y();
            AccessibilityState {
                disabled,
                selected,
                expanded: is_branch.then(|| expanded_sig.get()),
                checked: (mode == TreeSelectionMode::Multi).then_some(if selected {
                    Checked::True
                } else {
                    Checked::False
                }),
                ..Default::default()
            }
        })
        .focus_visible(focus_ring)
        .on_mouse_enter(move |_: &MouseEvent| {
            if !disabled {
                hovered.set(true);
            }
        })
        .on_mouse_leave(move |_: &MouseEvent| {
            hovered.set(false);
            pressed.set(false);
            chevron_hovered.set(false);
        })
        .on_press_down(move |_: &PressEvent| {
            if !disabled && !chevron_hovered.get_untracked() {
                pressed.set(true);
            }
        })
        .on_press_up(move |_: &PressEvent| pressed.set(false))
        .on_focus(move || {
            focused_node.set(Some(idx));
            last_focused_node.set(Some(idx));
        })
        .on_blur(move || {
            if focused_node.get_untracked() == Some(idx) {
                focused_node.set(None);
            }
        })
        .on_press(move || {
            if chevron_hovered.get_untracked() {
                return;
            }
            if !disabled {
                focused_node.set(Some(idx));
                last_focused_node.set(Some(idx));
                item_ref.focus();
                activate_press(val_for_press.clone());
            }
        })
        .child(backplate);

    if !is_branch {
        return row.into_element();
    }

    let children_indices = node.children.clone();
    let ctx_children = Rc::clone(&ctx);
    let children_slot = when(
        move || expanded_sig.get(),
        move || {
            let mut col = view().w_full().flex_col();
            for &child_idx in &children_indices {
                col = col.child(render_subtree(Rc::clone(&ctx_children), child_idx));
            }
            col
        },
    );

    view()
        .w_full()
        .flex_col()
        .child(row)
        .child(children_slot)
        .into_element()
}

fn tree_view_inner<T: Clone + PartialEq + 'static>(
    nodes: Vec<TreeNode<T>>,
    mode: TreeSelectionMode,
    is_selected_fn: Rc<dyn Fn(&T) -> bool>,
    on_activate: Rc<dyn Fn(T)>,
) -> impl IntoElement {
    let (flat, roots) = flatten_tree(nodes);
    let expanded_flags: Vec<Signal<bool>> =
        flat.iter().map(|n| signal(n.initially_expanded)).collect();
    let item_refs: Vec<ElementRef> = (0..flat.len()).map(|_| element_ref()).collect();
    let focused_node: Signal<Option<usize>> = signal(None);
    let last_focused_node: Signal<Option<usize>> = signal(None);

    let flat_rc = Rc::new(flat);
    let roots_rc = Rc::new(roots);
    let expanded_rc = Rc::new(expanded_flags);
    let refs_rc = Rc::new(item_refs);

    let tab_stop_node = {
        let flat = Rc::clone(&flat_rc);
        let roots = Rc::clone(&roots_rc);
        let expanded = Rc::clone(&expanded_rc);
        let is_selected_fn = Rc::clone(&is_selected_fn);
        computed(move || {
            let snap: Vec<bool> = expanded.iter().map(|s| s.get()).collect();
            let visible = visible_node_indices(&flat, &roots, &snap);
            let selected_idx = visible
                .iter()
                .copied()
                .find(|&idx| !flat[idx].disabled && is_selected_fn(&flat[idx].id));
            roving_stop_node(
                &flat,
                &visible,
                mode,
                focused_node.get(),
                selected_idx,
                last_focused_node.get(),
            )
        })
    };

    // Keyboard navigation while any tree item holds focus:
    // - Up / Down / Home / End: move across visible flattened enabled rows.
    // - Right: expand collapsed branch, or move to first enabled child if expanded.
    // - Left: collapse expanded branch, or move to nearest enabled ancestor.
    // - Enter / Space: select (Single) or toggle (Multi) the focused row.
    {
        let flat = Rc::clone(&flat_rc);
        let roots = Rc::clone(&roots_rc);
        let expanded = Rc::clone(&expanded_rc);
        let refs = Rc::clone(&refs_rc);
        let on_activate = Rc::clone(&on_activate);
        effect(move || {
            if focused_node.get().is_none() {
                return;
            }
            let nav_opts = KeyOptions {
                when: When::Always,
                repeat: true,
                for_focus: true,
                ..Default::default()
            };
            let single_opts = KeyOptions {
                when: When::Always,
                repeat: false,
                for_focus: true,
                ..Default::default()
            };

            let focus_idx: Rc<dyn Fn(usize)> = {
                let refs = Rc::clone(&refs);
                Rc::new(move |next: usize| {
                    focused_node.set(Some(next));
                    last_focused_node.set(Some(next));
                    refs[next].focus();
                })
            };

            {
                let flat = Rc::clone(&flat);
                let roots = Rc::clone(&roots);
                let expanded = Rc::clone(&expanded);
                let focus_idx = Rc::clone(&focus_idx);
                on_key_with("up", nav_opts, move |_| {
                    if let Some(cur) = focused_node.get_untracked() {
                        let snap: Vec<bool> = expanded.iter().map(|s| s.get_untracked()).collect();
                        let visible = visible_node_indices(&flat, &roots, &snap);
                        if let Some(prev) = prev_visible_enabled(&flat, &visible, cur) {
                            focus_idx(prev);
                        }
                    }
                });
            }
            {
                let flat = Rc::clone(&flat);
                let roots = Rc::clone(&roots);
                let expanded = Rc::clone(&expanded);
                let focus_idx = Rc::clone(&focus_idx);
                on_key_with("down", nav_opts, move |_| {
                    if let Some(cur) = focused_node.get_untracked() {
                        let snap: Vec<bool> = expanded.iter().map(|s| s.get_untracked()).collect();
                        let visible = visible_node_indices(&flat, &roots, &snap);
                        if let Some(next) = next_visible_enabled(&flat, &visible, cur) {
                            focus_idx(next);
                        }
                    }
                });
            }
            {
                let flat = Rc::clone(&flat);
                let roots = Rc::clone(&roots);
                let expanded = Rc::clone(&expanded);
                let focus_idx = Rc::clone(&focus_idx);
                on_key_with("home", single_opts, move |_| {
                    let snap: Vec<bool> = expanded.iter().map(|s| s.get_untracked()).collect();
                    let visible = visible_node_indices(&flat, &roots, &snap);
                    if let Some(first) = first_visible_enabled(&flat, &visible) {
                        focus_idx(first);
                    }
                });
            }
            {
                let flat = Rc::clone(&flat);
                let roots = Rc::clone(&roots);
                let expanded = Rc::clone(&expanded);
                let focus_idx = Rc::clone(&focus_idx);
                on_key_with("end", single_opts, move |_| {
                    let snap: Vec<bool> = expanded.iter().map(|s| s.get_untracked()).collect();
                    let visible = visible_node_indices(&flat, &roots, &snap);
                    if let Some(last) = last_visible_enabled(&flat, &visible) {
                        focus_idx(last);
                    }
                });
            }
            {
                let flat = Rc::clone(&flat);
                let expanded = Rc::clone(&expanded);
                let focus_idx = Rc::clone(&focus_idx);
                on_key_with("right", single_opts, move |_| {
                    if let Some(cur) = focused_node.get_untracked() {
                        let snap: Vec<bool> = expanded.iter().map(|s| s.get_untracked()).collect();
                        match resolve_right_key(&flat, &snap, cur) {
                            Some(TreeRightAction::Expand(idx)) => expanded[idx].set(true),
                            Some(TreeRightAction::Focus(child)) => focus_idx(child),
                            None => {}
                        }
                    }
                });
            }
            {
                let flat = Rc::clone(&flat);
                let expanded = Rc::clone(&expanded);
                let focus_idx = Rc::clone(&focus_idx);
                on_key_with("left", single_opts, move |_| {
                    if let Some(cur) = focused_node.get_untracked() {
                        let snap: Vec<bool> = expanded.iter().map(|s| s.get_untracked()).collect();
                        match resolve_left_key(&flat, &snap, cur) {
                            Some(TreeLeftAction::Collapse(idx)) => expanded[idx].set(false),
                            Some(TreeLeftAction::Focus(parent)) => focus_idx(parent),
                            None => {}
                        }
                    }
                });
            }
            for key in ["enter", "space"] {
                let flat = Rc::clone(&flat);
                let activate = Rc::clone(&on_activate);
                on_key_with(key, single_opts, move |_| {
                    if let Some(cur) = focused_node.get_untracked()
                        && let Some(node) = flat.get(cur)
                        && !node.disabled
                    {
                        activate(node.id.clone());
                    }
                });
            }
        });
    }

    let ctx = Rc::new(TreeContext {
        flat: flat_rc,
        expanded_flags: expanded_rc,
        item_refs: refs_rc,
        focused_node,
        last_focused_node,
        tab_stop_node,
        is_selected_fn,
        on_activate,
        mode,
    });

    let mut tree = view().w_full().flex_col().role(AccessibilityRole::Tree);
    for &root_idx in roots_rc.iter() {
        tree = tree.child(render_subtree(Rc::clone(&ctx), root_idx));
    }
    tree
}

/// Official WinUI 3 single-selection `TreeView` with `32px` rows, `16px` depth indentation,
/// smooth `0° ↔ 90°` rotating `ChevronRightMed` disclosure buttons, `3×16px` left accent
/// `SelectionIndicator`, and full keyboard navigation.
pub fn tree_view<T: Clone + PartialEq + 'static>(
    nodes: Vec<TreeNode<T>>,
    selected: impl Fn() -> Option<T> + 'static,
    on_select: impl Fn(T) + 'static,
) -> impl IntoElement {
    let selected_fn: Rc<dyn Fn() -> Option<T>> = Rc::new(selected);
    let is_selected: Rc<dyn Fn(&T) -> bool> =
        Rc::new(move |id: &T| selected_fn().as_ref() == Some(id));
    let on_activate: Rc<dyn Fn(T)> = Rc::new(on_select);
    tree_view_inner(nodes, TreeSelectionMode::Single, is_selected, on_activate)
}

/// Official WinUI 3 multi-selection `TreeView` with inline `20×20px` check boxes, `16px` depth
/// indentation, smooth `0° ↔ 90°` rotating disclosure chevrons, and full keyboard navigation.
pub fn tree_view_multi<T: Clone + PartialEq + 'static>(
    nodes: Vec<TreeNode<T>>,
    is_selected: impl Fn(&T) -> bool + 'static,
    on_toggle: impl Fn(T, bool) + 'static,
) -> impl IntoElement {
    let is_selected_fn: Rc<dyn Fn(&T) -> bool> = Rc::new(is_selected);
    let is_selected_for_toggle = Rc::clone(&is_selected_fn);
    let on_toggle_fn: Rc<dyn Fn(T, bool)> = Rc::new(on_toggle);
    let on_activate: Rc<dyn Fn(T)> = Rc::new(move |id: T| {
        let next = !untracked(|| is_selected_for_toggle(&id));
        on_toggle_fn(id, next);
    });
    tree_view_inner(nodes, TreeSelectionMode::Multi, is_selected_fn, on_activate)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_tree() -> Vec<TreeNode<&'static str>> {
        vec![
            TreeNode::branch(
                "workspace",
                "工作区",
                vec![
                    TreeNode::branch(
                        "crates",
                        "crates",
                        vec![TreeNode::leaf("fluent-ui", "fluent-ui")],
                    ),
                    TreeNode::leaf("cargo", "Cargo.toml"),
                ],
            )
            .with_expanded(true),
            TreeNode::branch(
                "docs",
                "文档",
                vec![
                    TreeNode::leaf("design", "DESIGN.md"),
                    TreeNode::leaf("readme", "README.md"),
                ],
            ),
        ]
    }

    #[test]
    fn tree_geometry_and_indentation_match_winui3_spec() {
        assert_eq!(TREE_ITEM_HEIGHT, 32.0);
        assert_eq!(TREE_ITEM_BACKPLATE_MARGIN_X, 4.0);
        assert_eq!(TREE_ITEM_BACKPLATE_MARGIN_Y, 2.0);
        assert_eq!(TREE_ITEM_BACKPLATE_MIN_HEIGHT, 28.0);
        assert_eq!(TREE_ITEM_INDENT, 16.0);
        assert_eq!(TREE_CHEVRON_BOX_SIZE, 24.0);
        assert_eq!(TREE_CHEVRON_GLYPH_SIZE, 12.0);
        assert_eq!(TREE_CHEVRON_LABEL_GAP, 6.0);
        assert_eq!(TREE_CHEVRON_COLLAPSED_DEG, 0.0);
        assert_eq!(TREE_CHEVRON_EXPANDED_DEG, 90.0);
        assert_eq!(TREE_ICON_SIZE, 16.0);
        assert_eq!(TREE_CONTENT_GAP, 8.0);
        assert_eq!(CHECKBOX_SIZE, 20.0);
        assert_eq!(NAV_INDICATOR_WIDTH, 3.0);
        assert_eq!(NAV_INDICATOR_HEIGHT, 16.0);
        assert_eq!(SegoeGlyph::ChevronRightMed.codepoint(), '\u{E974}');
        assert_eq!(SegoeGlyph::CheckMark.codepoint(), '\u{E73E}');

        assert_eq!(indent_px(0), 0.0);
        assert_eq!(indent_px(1), 16.0);
        assert_eq!(indent_px(2), 32.0);
        assert_eq!(indent_px(3), 48.0);
    }

    #[test]
    fn tree_flattening_and_visibility_respect_expand_collapse_state() {
        let (flat, roots) = flatten_tree(sample_tree());
        assert_eq!(roots, vec![0, 4]);
        assert_eq!(flat.len(), 7);
        assert_eq!(flat[0].id, "workspace");
        assert_eq!(flat[0].depth, 0);
        assert_eq!(flat[0].parent, None);
        assert_eq!(flat[0].children, vec![1, 3]);
        assert!(flat[0].initially_expanded);

        assert_eq!(flat[1].id, "crates");
        assert_eq!(flat[1].depth, 1);
        assert_eq!(flat[1].parent, Some(0));
        assert_eq!(flat[1].children, vec![2]);
        assert!(!flat[1].initially_expanded);

        assert_eq!(flat[2].id, "fluent-ui");
        assert_eq!(flat[2].depth, 2);
        assert_eq!(flat[2].parent, Some(1));
        assert!(!flat[2].is_branch());

        let mut expanded: Vec<bool> = flat.iter().map(|n| n.initially_expanded).collect();
        // Initially: workspace (0) expanded -> crates (1) & cargo (3) visible; crates & docs collapsed.
        let vis = visible_node_indices(&flat, &roots, &expanded);
        assert_eq!(vis, vec![0, 1, 3, 4]);

        // Expanding `crates` (1) reveals `fluent-ui` (2).
        expanded[1] = true;
        assert_eq!(
            visible_node_indices(&flat, &roots, &expanded),
            vec![0, 1, 2, 3, 4]
        );

        // Collapsing `workspace` (0) hides both `crates` and its expanded descendant `fluent-ui`.
        expanded[0] = false;
        assert_eq!(visible_node_indices(&flat, &roots, &expanded), vec![0, 4]);

        // Expanding `docs` (4) reveals `design` (5) and `readme` (6).
        expanded[4] = true;
        assert_eq!(
            visible_node_indices(&flat, &roots, &expanded),
            vec![0, 4, 5, 6]
        );
    }

    #[test]
    fn tree_keyboard_left_right_and_roving_navigation() {
        let (flat, roots) = flatten_tree(sample_tree());
        let mut expanded: Vec<bool> = flat.iter().map(|n| n.initially_expanded).collect();

        // Right on collapsed branch `crates` (1) -> Expand(1).
        assert_eq!(
            resolve_right_key(&flat, &expanded, 1),
            Some(TreeRightAction::Expand(1))
        );
        expanded[1] = true;
        // Right on expanded branch `crates` (1) -> Focus first child `fluent-ui` (2).
        assert_eq!(
            resolve_right_key(&flat, &expanded, 1),
            Some(TreeRightAction::Focus(2))
        );
        // Right on leaf `fluent-ui` (2) -> None.
        assert_eq!(resolve_right_key(&flat, &expanded, 2), None);

        // Left on leaf `fluent-ui` (2) -> Focus parent `crates` (1).
        assert_eq!(
            resolve_left_key(&flat, &expanded, 2),
            Some(TreeLeftAction::Focus(1))
        );
        // Left on expanded branch `crates` (1) -> Collapse(1).
        assert_eq!(
            resolve_left_key(&flat, &expanded, 1),
            Some(TreeLeftAction::Collapse(1))
        );
        expanded[1] = false;
        // Left on collapsed branch `crates` (1) -> Focus parent `workspace` (0).
        assert_eq!(
            resolve_left_key(&flat, &expanded, 1),
            Some(TreeLeftAction::Focus(0))
        );

        let vis = visible_node_indices(&flat, &roots, &expanded);
        assert_eq!(vis, vec![0, 1, 3, 4]);
        assert_eq!(next_visible_enabled(&flat, &vis, 1), Some(3));
        assert_eq!(prev_visible_enabled(&flat, &vis, 3), Some(1));
        assert_eq!(first_visible_enabled(&flat, &vis), Some(0));
        assert_eq!(last_visible_enabled(&flat, &vis), Some(4));
        assert_eq!(
            roving_stop_node(
                &flat,
                &vis,
                TreeSelectionMode::Single,
                None,
                Some(3),
                Some(1)
            ),
            Some(3)
        );
        // Hidden selected node falls back to last focused visible node.
        assert_eq!(
            roving_stop_node(
                &flat,
                &vis,
                TreeSelectionMode::Single,
                None,
                Some(2),
                Some(1)
            ),
            Some(1)
        );
    }

    #[test]
    fn tree_node_builders_configure_fields_cleanly() {
        let icon = IconSource::path("M0 0h10v10H0z");
        let leaf = TreeNode::leaf(1, "Item")
            .with_icon(icon)
            .with_disabled(true);
        assert_eq!(leaf.id, 1);
        assert_eq!(leaf.label.as_ref(), "Item");
        assert_eq!(leaf.icon, Some(icon));
        assert!(leaf.disabled);
        assert!(!leaf.is_branch());

        let branch = TreeNode::branch(2, "Folder", vec![leaf]).with_expanded(true);
        assert!(branch.is_branch());
        assert!(branch.initially_expanded);
        assert_eq!(branch.children.len(), 1);
    }
}
