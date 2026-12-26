//! Official Microsoft WinUI 3 `TreeView` & `TreeViewItem` (`TreeView_themeresources.xaml`,
//! `TreeView.xaml`, `TreeViewItem.xaml`):
//! - Single selection ([`tree_view`]) and multi-selection ([`tree_view_multi`]).
//! - `32px` outer row height (`TreeViewItemMinHeight = 28px` backplate + `(4, 2, 4, 2)`
//!   `TreeViewItemPresenterMargin`), `4px` `ControlCornerRadius`, and `16px` left indent per
//!   nesting depth (`TreeViewItemIndent = 16`).
//! - Branch chevron (`40×24` column — `14px` horizontal padding around a `12×12` box per
//!   `TreeViewItem.xaml:141-143`, `8px` [`SegoeGlyph::ChevronRightMed`] per `TreeView.idl:205`)
//!   rotating smoothly `0°` (collapsed) `↔` `90°` (expanded) over `167ms` (`FAST_OUT_SLOW_IN`,
//!   `0ms` under `reduce_motion()`); leaf nodes reserve an equal `40px` column so labels align
//!   at exact `40px` from the row backplate left edge.
//! - Smooth `167ms` (`FAST_OUT_SLOW_IN`, `0ms` under `reduce_motion()`) subtree expand/collapse
//!   GPU opacity + slide-Y + clipped height reveal with cancelled close tasks on rapid re-toggle
//!   and clean post-collapse unmounting (preserving keyboard focus rescue when collapsing a branch
//!   containing the focused descendant).
//! - Exact WinUI 3 `TreeViewItem` fill states: resting transparent -> `SubtleFillColorSecondary`
//!   hover -> `SubtleFillColorTertiary` press; selected rows use `SubtleFillColorSecondary` at
//!   rest (`SubtleFillColorTertiary` hover / `SubtleFillColorSecondary` press); disabled rows
//!   use `SubtleFillColorDisabled` + `TextFillColorDisabled`.
//! - Single-mode selected row shows a `3×16px` `AccentFillColorDefault` (`TextFillColorDisabled`
//!   when disabled) left `SelectionIndicator` pill (`83ms` linear opacity + `167ms`
//!   `CURVE_CHEVRON_FLIP` `scale_y` entrance, `0.625` press squish, honoring `reduce_motion()`).
//! - Multi-mode renders a WinUI 3 inline `20×20px` check box (`3px` radius, `16px`
//!   [`SegoeGlyph::CheckMark`], `AccentFillColorDefault` checked / `ControlAltFillColorSecondary`
//!   (hover `Tertiary` / press `Quarternary` / disabled `Disabled`) + `1px`
//!   `ControlStrongStrokeColorDefault` unchecked).
//! - Full keyboard navigation (`Up`/`Down`/`Home`/`End` across visible flattened rows, `Right`
//!   expands collapsed branch or moves to first enabled child, `Left` collapses expanded branch
//!   or moves to parent, `Enter`/`Space` selects or toggles), single-Tab-stop roving focus,
//!   [`focus_ring`], and UIA `Tree` / `TreeItem` roles with `accessibility_level`, `expanded`
//!   state, and `"expand"` / `"collapse"` accessibility actions.

use crate::{
    icons::{IconSource, paint_icon},
    primitives::{
        segoe_glyphs::{SegoeGlyph, paint_segoe_glyph},
        surface::focus_ring,
    },
    tokens::{
        CHECKBOX_SIZE, CONTROL_CORNER_RADIUS, CURVE_CHEVRON_FLIP, CURVE_LINEAR, DURATION_FAST_MS,
        DURATION_FASTER_MS, FAST_OUT_SLOW_IN, FluentColors, LINE_HEIGHT_BODY, NAV_INDICATOR_HEIGHT,
        NAV_INDICATOR_RADIUS, NAV_INDICATOR_WIDTH, SPACE_S, STROKE_THIN, TYPE_BODY, bezier_easing,
    },
};
use nsh_core::{
    AccessibilityActionDef, AccessibilityRole, AccessibilityState, Checked, LayoutCurve,
    LayoutTransition, MouseEvent, PressEvent, TransformKind,
    animation::Easing,
    element::{AdaptiveColor, FontWeight, Painter, canvas, color as resolve_color, spawn},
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
/// Base horizontal padding inside the backplate pill (`0px` left so the `40px` chevron column
/// aligns text at exact `40px` from the backplate left edge per `TreeViewItem.xaml:141-143`).
const TREE_ITEM_PAD_LEFT: f32 = 0.0;
const TREE_ITEM_PAD_RIGHT: f32 = 8.0;
const TREE_ITEM_PAD_Y: f32 = 2.0;
/// Branch expand/collapse chevron `40×24` column (`ExpandCollapseChevron Padding="14,0"` around
/// `12×12` `CollapsedGlyph` -> `40px` width, `24px` height fitting inside the `28px` backplate)
/// and `8px` glyph (`TreeView.idl:205` `GlyphSize = 8.0`).
const TREE_CHEVRON_BOX_SIZE: f32 = 40.0;
const TREE_CHEVRON_BOX_HEIGHT: f32 = 24.0;
const TREE_CHEVRON_GLYPH_SIZE: f32 = 8.0;
/// Gap between the `40px` chevron column and label content (`0px`; trailing `14px` chevron padding
/// provides the exact WinUI 3 separation).
const TREE_CHEVRON_LABEL_GAP: f32 = 0.0;
const TREE_CHEVRON_COLLAPSED_DEG: f32 = 0.0;
const TREE_CHEVRON_EXPANDED_DEG: f32 = 90.0;
/// Smooth subtree expand/collapse animation (`167ms` `FAST_OUT_SLOW_IN` opacity + slide-Y +
/// clipped height reveal, `0ms` under `reduce_motion()`).
const TREE_SUBTREE_ANIM_DURATION_MS: f32 = DURATION_FAST_MS;
const TREE_SUBTREE_SLIDE_Y: f32 = 8.0;
const TREE_SUBTREE_ANIM_EASE: Easing = bezier_easing(FAST_OUT_SLOW_IN);
const TREE_SUBTREE_LAYOUT_CURVE: LayoutCurve = LayoutCurve::Bezier([
    FAST_OUT_SLOW_IN.0,
    FAST_OUT_SLOW_IN.1,
    FAST_OUT_SLOW_IN.2,
    FAST_OUT_SLOW_IN.3,
]);
/// Optional leading `16px` icon and `8px` icon-to-label spacing.
const TREE_ICON_SIZE: f32 = 16.0;
const TREE_CONTENT_GAP: f32 = SPACE_S;
/// Inline multi-selection `20×20` check box geometry (`3px` corner radius, `16px` check glyph).
const TREE_CHECKBOX_RADIUS: f32 = 3.0;
const TREE_CHECK_GLYPH_SIZE: f32 = 16.0;
/// Single-selection `3×16` accent indicator pill geometry & press squish ratio.
const TREE_INDICATOR_RADIUS: f32 = NAV_INDICATOR_RADIUS;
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
    sibling_index: usize,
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
        sibling_index: usize,
        out: &mut Vec<FlatTreeNode<T>>,
    ) -> usize {
        let idx = out.len();
        out.push(FlatTreeNode {
            id: node.id,
            label: node.label,
            icon: node.icon,
            depth,
            parent,
            sibling_index,
            children: Vec::new(),
            initially_expanded: node.initially_expanded && !node.children.is_empty(),
            disabled: node.disabled,
        });
        let mut child_indices = Vec::with_capacity(node.children.len());
        for (sib_idx, child) in node.children.into_iter().enumerate() {
            let child_idx = visit(child, depth + 1, Some(idx), sib_idx, out);
            child_indices.push(child_idx);
        }
        out[idx].children = child_indices;
        idx
    }

    let mut out = Vec::new();
    let mut roots = Vec::with_capacity(nodes.len());
    for (sib_idx, root) in nodes.into_iter().enumerate() {
        roots.push(visit(root, 0, None, sib_idx, &mut out));
    }
    (out, roots)
}

/// Returns `true` when `candidate` is a strict descendant of `ancestor` in `flat`.
fn is_descendant_of<T: Clone + PartialEq + 'static>(
    flat: &[FlatTreeNode<T>],
    candidate: usize,
    ancestor: usize,
) -> bool {
    let mut parent = flat.get(candidate).and_then(|n| n.parent);
    while let Some(p) = parent {
        if p == ancestor {
            return true;
        }
        parent = flat[p].parent;
    }
    false
}

/// Returns `true` when every ancestor of `idx` is currently expanded (`O(depth)`, zero alloc).
fn is_node_visible_with<T: Clone + PartialEq + 'static>(
    flat: &[FlatTreeNode<T>],
    idx: usize,
    is_expanded: &impl Fn(usize) -> bool,
) -> bool {
    let Some(node) = flat.get(idx) else {
        return false;
    };
    let mut parent = node.parent;
    while let Some(p) = parent {
        if !is_expanded(p) {
            return false;
        }
        parent = flat[p].parent;
    }
    true
}

/// Returns `idx` when visible, or its highest collapsed ancestor (which is visible).
fn nearest_visible_ancestor<T: Clone + PartialEq + 'static>(
    flat: &[FlatTreeNode<T>],
    idx: usize,
    is_expanded: &impl Fn(usize) -> bool,
) -> Option<usize> {
    if idx >= flat.len() {
        return None;
    }
    let mut highest_collapsed = None;
    let mut parent = flat[idx].parent;
    while let Some(anc) = parent {
        if !is_expanded(anc) {
            highest_collapsed = Some(anc);
        }
        parent = flat[anc].parent;
    }
    Some(highest_collapsed.unwrap_or(idx))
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

/// Resolves WinUI 3 `TreeView` `Right` key behavior without allocating:
/// - Collapsed enabled branch -> expand it.
/// - Expanded enabled branch -> move focus to its first enabled child.
/// - Leaf or disabled node -> no-op.
fn resolve_right_key_with<T: Clone + PartialEq + 'static>(
    flat: &[FlatTreeNode<T>],
    current: usize,
    is_expanded: &impl Fn(usize) -> bool,
) -> Option<TreeRightAction> {
    let node = flat.get(current)?;
    if node.disabled || !node.is_branch() {
        return None;
    }
    if !is_expanded(current) {
        return Some(TreeRightAction::Expand(current));
    }
    node.children
        .iter()
        .copied()
        .find(|&c| !flat[c].disabled)
        .map(TreeRightAction::Focus)
}

/// Resolves WinUI 3 `TreeView` `Left` key behavior without allocating:
/// - Expanded enabled branch -> collapse it.
/// - Collapsed enabled branch or leaf -> move focus to nearest enabled ancestor.
fn resolve_left_key_with<T: Clone + PartialEq + 'static>(
    flat: &[FlatTreeNode<T>],
    current: usize,
    is_expanded: &impl Fn(usize) -> bool,
) -> Option<TreeLeftAction> {
    let node = flat.get(current)?;
    if node.disabled {
        return None;
    }
    if node.is_branch() && is_expanded(current) {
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

fn first_visible_enabled_in_subtree<T: Clone + PartialEq + 'static>(
    flat: &[FlatTreeNode<T>],
    idx: usize,
    is_expanded: &impl Fn(usize) -> bool,
) -> Option<usize> {
    let node = &flat[idx];
    if !node.disabled {
        return Some(idx);
    }
    if node.is_branch() && is_expanded(idx) {
        for &child in &node.children {
            if let Some(found) = first_visible_enabled_in_subtree(flat, child, is_expanded) {
                return Some(found);
            }
        }
    }
    None
}

fn first_visible_enabled_with<T: Clone + PartialEq + 'static>(
    flat: &[FlatTreeNode<T>],
    roots: &[usize],
    is_expanded: &impl Fn(usize) -> bool,
) -> Option<usize> {
    for &root in roots {
        if let Some(found) = first_visible_enabled_in_subtree(flat, root, is_expanded) {
            return Some(found);
        }
    }
    None
}

fn last_visible_enabled_in_subtree<T: Clone + PartialEq + 'static>(
    flat: &[FlatTreeNode<T>],
    idx: usize,
    is_expanded: &impl Fn(usize) -> bool,
) -> Option<usize> {
    let node = &flat[idx];
    if node.is_branch() && is_expanded(idx) {
        for &child in node.children.iter().rev() {
            if let Some(found) = last_visible_enabled_in_subtree(flat, child, is_expanded) {
                return Some(found);
            }
        }
    }
    (!node.disabled).then_some(idx)
}

fn last_visible_enabled_with<T: Clone + PartialEq + 'static>(
    flat: &[FlatTreeNode<T>],
    roots: &[usize],
    is_expanded: &impl Fn(usize) -> bool,
) -> Option<usize> {
    for &root in roots.iter().rev() {
        if let Some(found) = last_visible_enabled_in_subtree(flat, root, is_expanded) {
            return Some(found);
        }
    }
    None
}

fn next_visible_node<T: Clone + PartialEq + 'static>(
    flat: &[FlatTreeNode<T>],
    roots: &[usize],
    cur: usize,
    is_expanded: &impl Fn(usize) -> bool,
) -> Option<usize> {
    let node = flat.get(cur)?;
    if node.is_branch() && is_expanded(cur) {
        return node.children.first().copied();
    }
    let mut cursor = cur;
    loop {
        let n = &flat[cursor];
        let siblings = match n.parent {
            Some(p) => &flat[p].children,
            None => roots,
        };
        if let Some(&next_sib) = siblings.get(n.sibling_index + 1) {
            return Some(next_sib);
        }
        cursor = n.parent?;
    }
}

fn prev_visible_node<T: Clone + PartialEq + 'static>(
    flat: &[FlatTreeNode<T>],
    roots: &[usize],
    cur: usize,
    is_expanded: &impl Fn(usize) -> bool,
) -> Option<usize> {
    let node = flat.get(cur)?;
    if node.sibling_index > 0 {
        let siblings = match node.parent {
            Some(p) => &flat[p].children,
            None => roots,
        };
        let mut prev = siblings[node.sibling_index - 1];
        while flat[prev].is_branch() && is_expanded(prev) {
            if let Some(&last_child) = flat[prev].children.last() {
                prev = last_child;
            } else {
                break;
            }
        }
        return Some(prev);
    }
    node.parent
}

fn prev_visible_enabled_with<T: Clone + PartialEq + 'static>(
    flat: &[FlatTreeNode<T>],
    roots: &[usize],
    current: usize,
    is_expanded: &impl Fn(usize) -> bool,
) -> Option<usize> {
    let anchor = nearest_visible_ancestor(flat, current, is_expanded)?;
    if anchor != current && !flat[anchor].disabled {
        return Some(anchor);
    }
    let mut cursor = anchor;
    while let Some(prev) = prev_visible_node(flat, roots, cursor, is_expanded) {
        if !flat[prev].disabled {
            return Some(prev);
        }
        cursor = prev;
    }
    first_visible_enabled_with(flat, roots, is_expanded)
}

fn next_visible_enabled_with<T: Clone + PartialEq + 'static>(
    flat: &[FlatTreeNode<T>],
    roots: &[usize],
    current: usize,
    is_expanded: &impl Fn(usize) -> bool,
) -> Option<usize> {
    let anchor = nearest_visible_ancestor(flat, current, is_expanded)?;
    if anchor != current && !flat[anchor].disabled {
        return Some(anchor);
    }
    let mut cursor = anchor;
    while let Some(next) = next_visible_node(flat, roots, cursor, is_expanded) {
        if !flat[next].disabled {
            return Some(next);
        }
        cursor = next;
    }
    last_visible_enabled_with(flat, roots, is_expanded)
}

fn find_first_visible_selected_in_subtree<T: Clone + PartialEq + 'static>(
    flat: &[FlatTreeNode<T>],
    idx: usize,
    is_expanded: &impl Fn(usize) -> bool,
    is_selected: &dyn Fn(&T) -> bool,
) -> Option<usize> {
    let node = &flat[idx];
    if !node.disabled && is_selected(&node.id) {
        return Some(idx);
    }
    if node.is_branch() && is_expanded(idx) {
        for &child in &node.children {
            if let Some(found) =
                find_first_visible_selected_in_subtree(flat, child, is_expanded, is_selected)
            {
                return Some(found);
            }
        }
    }
    None
}

fn find_first_visible_selected_with<T: Clone + PartialEq + 'static>(
    flat: &[FlatTreeNode<T>],
    roots: &[usize],
    is_expanded: &impl Fn(usize) -> bool,
    is_selected: &dyn Fn(&T) -> bool,
) -> Option<usize> {
    for &root in roots {
        if let Some(found) =
            find_first_visible_selected_in_subtree(flat, root, is_expanded, is_selected)
        {
            return Some(found);
        }
    }
    None
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TreeSelectionMode {
    Single,
    Multi,
}

/// Resolves the single roving Tab-stop node among currently visible enabled rows in `O(depth)`
/// when focused (and zero heap allocations in all cases).
fn resolve_roving_stop_with<T: Clone + PartialEq + 'static>(
    flat: &[FlatTreeNode<T>],
    roots: &[usize],
    mode: TreeSelectionMode,
    focused: Option<usize>,
    last_focused: Option<usize>,
    is_expanded: &impl Fn(usize) -> bool,
    is_selected: &dyn Fn(&T) -> bool,
) -> Option<usize> {
    let is_valid = |idx: usize| {
        flat.get(idx).is_some_and(|n| !n.disabled) && is_node_visible_with(flat, idx, is_expanded)
    };
    if let Some(i) = focused
        && is_valid(i)
    {
        return Some(i);
    }
    match mode {
        TreeSelectionMode::Single => {
            if let Some(sel) =
                find_first_visible_selected_with(flat, roots, is_expanded, is_selected)
            {
                return Some(sel);
            }
            if let Some(last) = last_focused
                && is_valid(last)
            {
                return Some(last);
            }
        }
        TreeSelectionMode::Multi => {
            if let Some(last) = last_focused
                && is_valid(last)
            {
                return Some(last);
            }
            if let Some(sel) =
                find_first_visible_selected_with(flat, roots, is_expanded, is_selected)
            {
                return Some(sel);
            }
        }
    }
    first_visible_enabled_with(flat, roots, is_expanded)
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
    checked: Memo<bool>,
    hovered: Signal<bool>,
    pressed: Signal<bool>,
    disabled: bool,
) -> impl IntoElement {
    let (x1, y1, x2, y2) = FAST_OUT_SLOW_IN;

    let check_glyph = canvas(move || {
        if !checked.get() {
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
        .border(move || px(if checked.get() { 0.0 } else { STROKE_THIN }))
        .border_color(move || {
            if checked.get() {
                AdaptiveColor::TRANSPARENT
            } else if disabled || pressed.get() {
                FluentColors::control_strong_stroke_disabled()
            } else {
                FluentColors::control_strong_stroke_default()
            }
        })
        .bg(move || {
            if checked.get() {
                if disabled {
                    FluentColors::accent_disabled()
                } else if pressed.get() {
                    FluentColors::accent_tertiary()
                } else if hovered.get() {
                    FluentColors::accent_secondary()
                } else {
                    FluentColors::accent_default()
                }
            } else if disabled {
                FluentColors::control_alt_disabled()
            } else if pressed.get() {
                FluentColors::control_alt_quarternary()
            } else if hovered.get() {
                FluentColors::control_alt_tertiary()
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
    is_selected: Memo<bool>,
    pressed: Signal<bool>,
    disabled: bool,
) -> impl IntoElement {
    let initial_selected = is_selected.get_untracked();
    let ind_opacity = animated_value(if initial_selected { 1.0_f32 } else { 0.0_f32 });
    let ind_scale_y = animated_value(if initial_selected { 1.0_f32 } else { 0.0_f32 });
    let last_state = stored((initial_selected, false));

    effect(move || {
        let sel = is_selected.get();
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
                let _ =
                    ind_scale_y.timing(0.0, DURATION_FASTER_MS, bezier_easing(CURVE_CHEVRON_FLIP));
            }
        } else if sel && is_pressed != prev_pressed {
            let _ = ind_scale_y.timing(
                target_scale_y,
                DURATION_FAST_MS,
                bezier_easing(FAST_OUT_SLOW_IN),
            );
        }
    });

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
                        FluentColors::text_disabled()
                    } else {
                        FluentColors::accent_default()
                    }
                })
                .bind_opacity(&ind_opacity)
                .bind_transform(TransformKind::ScaleY, &ind_scale_y),
        )
}

/// Branch `40×24` expand/collapse chevron button (`8px` glyph) with smooth `0° ↔ 90°` `167ms`
/// `FAST_OUT_SLOW_IN` rotation (`0ms` under `reduce_motion()`).
fn branch_chevron_button(
    expanded: Signal<bool>,
    disabled: bool,
    row_pressed: Signal<bool>,
    chevron_hovered: Signal<bool>,
    on_toggle: impl Fn() + 'static,
) -> impl IntoElement {
    let initial_deg = if expanded.get_untracked() {
        TREE_CHEVRON_EXPANDED_DEG
    } else {
        TREE_CHEVRON_COLLAPSED_DEG
    };
    let chevron_deg = animated_value(initial_deg);
    let last_expanded = stored(expanded.get_untracked());
    let chevron_pressed = signal(false);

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
        } else if row_pressed.get() || chevron_pressed.get() {
            FluentColors::text_secondary()
        } else {
            FluentColors::text_primary()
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
        .h(px(TREE_CHEVRON_BOX_HEIGHT))
        .flex_shrink(0.0)
        .rounded(px(CONTROL_CORNER_RADIUS))
        .items_center()
        .justify_center()
        .focusable(false)
        .accessibility_elements_hidden(true)
        .on_mouse_enter(move |_: &MouseEvent| {
            if !disabled {
                chevron_hovered.set(true);
            }
        })
        .on_mouse_leave(move |_: &MouseEvent| {
            chevron_hovered.set(false);
            chevron_pressed.set(false);
        })
        .on_press_down(move |_: &PressEvent| {
            if !disabled {
                chevron_pressed.set(true);
            }
        })
        .on_press_up(move |_: &PressEvent| chevron_pressed.set(false))
        .on_press(move |_: &PressEvent| {
            if !disabled {
                on_toggle();
            }
        })
        .child(rotating_glyph)
}

/// Shared reactive state passed through recursive subtree rendering.
struct TreeContext<T: Clone + PartialEq + 'static> {
    flat: Rc<Vec<FlatTreeNode<T>>>,
    roots: Rc<Vec<usize>>,
    expanded_flags: Rc<Vec<Option<Signal<bool>>>>,
    item_refs: Vec<ElementRef>,
    focused_node: Signal<Option<usize>>,
    last_focused_node: Signal<Option<usize>>,
    tab_stop_node: Memo<Option<usize>>,
    is_selected_fn: Rc<dyn Fn(&T) -> bool>,
    on_activate: Rc<dyn Fn(T)>,
    mode: TreeSelectionMode,
}

impl<T: Clone + PartialEq + 'static> TreeContext<T> {
    #[inline]
    fn is_expanded_untracked(&self, idx: usize) -> bool {
        self.expanded_flags
            .get(idx)
            .copied()
            .flatten()
            .is_some_and(|sig| sig.get_untracked())
    }

    fn focus_node(&self, idx: usize) {
        self.focused_node.set(Some(idx));
        self.last_focused_node.set(Some(idx));
        if let Some(item_ref) = self.item_refs.get(idx) {
            item_ref.focus();
        }
    }

    /// Updates a branch's expanded state; if collapsing would unmount the currently focused
    /// descendant, rescues keyboard focus onto the collapsed branch first.
    fn set_branch_expanded(&self, idx: usize, next: bool) {
        let Some(node) = self.flat.get(idx) else {
            return;
        };
        if node.disabled {
            return;
        }
        let Some(expanded_sig) = self.expanded_flags[idx] else {
            return;
        };
        if expanded_sig.get_untracked() == next {
            return;
        }
        if !next
            && let Some(focused) = self.focused_node.get_untracked()
            && is_descendant_of(&self.flat, focused, idx)
        {
            self.focus_node(idx);
        }
        expanded_sig.set(next);
    }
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

    // Per-row memo: evaluates selection once per row and deduplicates unchanged `bool` results
    // so unaffected rows skip bg/indicator/checkbox/a11y updates on selection changes.
    let is_selected = {
        let flat = Rc::clone(&ctx.flat);
        let sel_fn = Rc::clone(&ctx.is_selected_fn);
        computed(move || sel_fn(&flat[idx].id))
    };

    let focused_node = ctx.focused_node;
    let last_focused_node = ctx.last_focused_node;
    let tab_stop_node = ctx.tab_stop_node;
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
            if disabled {
                return FluentColors::subtle_disabled();
            }
            let selected = is_selected.get();
            if selected {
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
            backplate = backplate.child(selection_indicator_pill(is_selected, pressed, disabled));
        }
        TreeSelectionMode::Multi => {
            backplate = backplate.child(view().ml(px(SPACE_S)).mr(px(4.0)).flex_shrink(0.0).child(
                multi_check_indicator(is_selected, hovered, pressed, disabled),
            ));
        }
    }

    if let Some(exp_sig) = expanded_sig {
        let ctx_toggle = Rc::clone(&ctx);
        backplate = backplate.child(branch_chevron_button(
            exp_sig,
            disabled,
            pressed,
            chevron_hovered,
            move || ctx_toggle.set_branch_expanded(idx, !exp_sig.get_untracked()),
        ));
    } else {
        // Reserve the exact `40px` chevron column width so leaf labels align cleanly with siblings.
        backplate = backplate.child(
            view()
                .w(px(TREE_CHEVRON_BOX_SIZE))
                .h(px(TREE_CHEVRON_BOX_HEIGHT))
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
            .flex_1()
            .min_w(px(0.0))
            .truncate()
            .text_size(px(TYPE_BODY))
            .line_height(px(LINE_HEIGHT_BODY))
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

    let ctx_press = Rc::clone(&ctx);
    let mut row = view()
        .element_ref(&item_ref)
        .w_full()
        .min_h(px(TREE_ITEM_HEIGHT))
        .px(px(TREE_ITEM_BACKPLATE_MARGIN_X))
        .py(px(TREE_ITEM_BACKPLATE_MARGIN_Y))
        .flex_col()
        .rounded(px(CONTROL_CORNER_RADIUS))
        .disabled(disabled)
        .role(AccessibilityRole::TreeItem)
        .accessibility_level((depth + 1) as u32)
        .label(a11y_label)
        .accessibility_state(move || {
            let selected = is_selected.get();
            AccessibilityState {
                disabled,
                selected,
                expanded: expanded_sig.map(|sig| sig.get()),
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
        .on_press(move |e: &PressEvent| {
            if e.clicks > 0 && chevron_hovered.get_untracked() {
                return;
            }
            if !disabled {
                ctx_press.focus_node(idx);
                (ctx_press.on_activate)(ctx_press.flat[idx].id.clone());
            }
        })
        .child(backplate);

    row = if disabled {
        row.focusable(false)
    } else {
        row.focusable(move || tab_stop_node.get() == Some(idx))
    };

    if is_branch && !disabled {
        let ctx_a11y = Rc::clone(&ctx);
        let action = |name: &str| AccessibilityActionDef {
            name: name.into(),
            label: None,
        };
        row = row
            .accessibility_actions(vec![action("expand"), action("collapse")])
            .on_accessibility_action(move |name: &str| match name {
                "expand" => ctx_a11y.set_branch_expanded(idx, true),
                "collapse" => ctx_a11y.set_branch_expanded(idx, false),
                _ => {}
            });
    }

    let Some(exp_sig) = expanded_sig else {
        return row.into_element();
    };

    // Smooth GPU-only opacity + slide-Y + clipped height reveal (`167ms` `FAST_OUT_SLOW_IN`,
    // `0ms` under `reduce_motion()`), unmounting children cleanly after collapse fade-out and
    // cancelling pending close tasks on rapid re-toggle or ancestor teardown.
    let initial_expanded = exp_sig.get_untracked();
    let last_expanded = stored(initial_expanded);
    let subtree_mounted = signal(initial_expanded);
    let subtree_opacity = animated_value(if initial_expanded { 1.0_f32 } else { 0.0_f32 });
    let subtree_translate_y = animated_value(0.0_f32);
    let clip_ref = element_ref();
    let generation = stored(0_u64);
    let close_task: Stored<Option<Spawned<()>>> = stored(None);

    let cancel_close_task = move || {
        if let Some(task) = close_task.try_with(Option::take).flatten() {
            task.cancel();
        }
    };

    cleanup(move || {
        cancel_close_task();
        subtree_opacity.stop();
        subtree_translate_y.stop();
    });

    effect(move || {
        let next = exp_sig.get();
        if next == last_expanded.get() {
            return;
        }
        last_expanded.replace(next);
        cancel_close_task();
        let cur_gen = generation.get().wrapping_add(1);
        generation.replace(cur_gen);

        if reduce_motion() {
            subtree_opacity.stop();
            subtree_translate_y.stop();
            subtree_opacity.set(if next { 1.0 } else { 0.0 });
            subtree_translate_y.set(0.0);
            subtree_mounted.set(next);
            return;
        }

        if next {
            let already_mounted = subtree_mounted.get_untracked();
            clip_ref.animate_layout(LayoutTransition::new(
                TREE_SUBTREE_LAYOUT_CURVE,
                TREE_SUBTREE_ANIM_DURATION_MS,
            ));
            subtree_opacity.stop();
            subtree_translate_y.stop();
            if !already_mounted {
                subtree_opacity.set(0.0);
                subtree_translate_y.set(-TREE_SUBTREE_SLIDE_Y);
            }
            let _ =
                subtree_opacity.timing(1.0, TREE_SUBTREE_ANIM_DURATION_MS, TREE_SUBTREE_ANIM_EASE);
            let _ = subtree_translate_y.timing(
                0.0,
                TREE_SUBTREE_ANIM_DURATION_MS,
                TREE_SUBTREE_ANIM_EASE,
            );
            subtree_mounted.set(true);
        } else {
            if !subtree_mounted.get_untracked() {
                subtree_opacity.stop();
                subtree_translate_y.stop();
                subtree_opacity.set(0.0);
                subtree_translate_y.set(0.0);
                return;
            }
            clip_ref.animate_layout(LayoutTransition::new(
                TREE_SUBTREE_LAYOUT_CURVE,
                TREE_SUBTREE_ANIM_DURATION_MS,
            ));
            subtree_opacity.stop();
            subtree_translate_y.stop();
            let fade_end =
                subtree_opacity.timing(0.0, TREE_SUBTREE_ANIM_DURATION_MS, TREE_SUBTREE_ANIM_EASE);
            let _ = subtree_translate_y.timing(
                -TREE_SUBTREE_SLIDE_Y,
                TREE_SUBTREE_ANIM_DURATION_MS,
                TREE_SUBTREE_ANIM_EASE,
            );
            let task = spawn(async move {
                let _ = fade_end.await;
                if generation.try_with(|cur| *cur) == Some(cur_gen) {
                    subtree_mounted.try_set(false);
                }
            });
            close_task.replace(Some(task));
        }
    });

    let ctx_children = Rc::clone(&ctx);
    let children_slot = view()
        .element_ref(&clip_ref)
        .w_full()
        .flex_col()
        .overflow_hidden()
        .accessibility_elements_hidden(move || !exp_sig.get())
        .style_with(move |s| {
            if exp_sig.get() {
                s
            } else {
                s.h(px(0.0)).pointer_events(PointerEvents::None)
            }
        })
        .child(when(
            move || subtree_mounted.get(),
            move || {
                let mut col = view()
                    .w_full()
                    .flex_col()
                    .flex_shrink(0.0)
                    .bind_opacity(&subtree_opacity)
                    .bind_translate_y(&subtree_translate_y);
                for &child_idx in &ctx_children.flat[idx].children {
                    col = col.child(render_subtree(Rc::clone(&ctx_children), child_idx));
                }
                col
            },
        ));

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
    let expanded_flags: Vec<Option<Signal<bool>>> = flat
        .iter()
        .map(|n| n.is_branch().then(|| signal(n.initially_expanded)))
        .collect();
    let item_refs: Vec<ElementRef> = (0..flat.len()).map(|_| element_ref()).collect();
    let focused_node: Signal<Option<usize>> = signal(None);
    let last_focused_node: Signal<Option<usize>> = signal(None);

    let flat_rc = Rc::new(flat);
    let roots_rc = Rc::new(roots);
    let expanded_rc = Rc::new(expanded_flags);

    let tab_stop_node = {
        let flat = Rc::clone(&flat_rc);
        let roots = Rc::clone(&roots_rc);
        let expanded = Rc::clone(&expanded_rc);
        let is_selected_fn = Rc::clone(&is_selected_fn);
        computed(move || {
            let is_exp = |idx: usize| expanded[idx].is_some_and(|s| s.get());
            resolve_roving_stop_with(
                &flat,
                &roots,
                mode,
                focused_node.get(),
                last_focused_node.get(),
                &is_exp,
                &*is_selected_fn,
            )
        })
    };

    let ctx = Rc::new(TreeContext {
        flat: flat_rc,
        roots: roots_rc,
        expanded_flags: expanded_rc,
        item_refs,
        focused_node,
        last_focused_node,
        tab_stop_node,
        is_selected_fn,
        on_activate,
        mode,
    });

    // Register keyboard navigation bindings once when focus enters the tree and clean them up
    // when focus leaves (avoiding teardown/re-registration on every row-to-row arrow press):
    // - Up / Down / Home / End: move across visible flattened enabled rows in `O(depth)`.
    // - Right: expand collapsed branch, or move to first enabled child if expanded.
    // - Left: collapse expanded branch, or move to nearest enabled ancestor.
    // - Enter / Space: select (Single) or toggle (Multi) the focused row.
    let has_focus = computed(move || focused_node.get().is_some());
    {
        let ctx_keys = Rc::clone(&ctx);
        effect(move || {
            if !has_focus.get() {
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

            {
                let ctx = Rc::clone(&ctx_keys);
                on_key_with("up", nav_opts, move |_| {
                    if let Some(cur) = ctx.focused_node.get_untracked() {
                        let is_exp = |idx: usize| ctx.is_expanded_untracked(idx);
                        if let Some(prev) =
                            prev_visible_enabled_with(&ctx.flat, &ctx.roots, cur, &is_exp)
                        {
                            ctx.focus_node(prev);
                        }
                    }
                });
            }
            {
                let ctx = Rc::clone(&ctx_keys);
                on_key_with("down", nav_opts, move |_| {
                    if let Some(cur) = ctx.focused_node.get_untracked() {
                        let is_exp = |idx: usize| ctx.is_expanded_untracked(idx);
                        if let Some(next) =
                            next_visible_enabled_with(&ctx.flat, &ctx.roots, cur, &is_exp)
                        {
                            ctx.focus_node(next);
                        }
                    }
                });
            }
            {
                let ctx = Rc::clone(&ctx_keys);
                on_key_with("home", single_opts, move |_| {
                    let is_exp = |idx: usize| ctx.is_expanded_untracked(idx);
                    if let Some(first) = first_visible_enabled_with(&ctx.flat, &ctx.roots, &is_exp)
                    {
                        ctx.focus_node(first);
                    }
                });
            }
            {
                let ctx = Rc::clone(&ctx_keys);
                on_key_with("end", single_opts, move |_| {
                    let is_exp = |idx: usize| ctx.is_expanded_untracked(idx);
                    if let Some(last) = last_visible_enabled_with(&ctx.flat, &ctx.roots, &is_exp) {
                        ctx.focus_node(last);
                    }
                });
            }
            {
                let ctx = Rc::clone(&ctx_keys);
                on_key_with("right", single_opts, move |_| {
                    if let Some(cur) = ctx.focused_node.get_untracked() {
                        let is_exp = |idx: usize| ctx.is_expanded_untracked(idx);
                        match resolve_right_key_with(&ctx.flat, cur, &is_exp) {
                            Some(TreeRightAction::Expand(idx)) => {
                                ctx.set_branch_expanded(idx, true)
                            }
                            Some(TreeRightAction::Focus(child)) => ctx.focus_node(child),
                            None => {}
                        }
                    }
                });
            }
            {
                let ctx = Rc::clone(&ctx_keys);
                on_key_with("left", single_opts, move |_| {
                    if let Some(cur) = ctx.focused_node.get_untracked() {
                        let is_exp = |idx: usize| ctx.is_expanded_untracked(idx);
                        match resolve_left_key_with(&ctx.flat, cur, &is_exp) {
                            Some(TreeLeftAction::Collapse(idx)) => {
                                ctx.set_branch_expanded(idx, false);
                            }
                            Some(TreeLeftAction::Focus(parent)) => ctx.focus_node(parent),
                            None => {}
                        }
                    }
                });
            }
            for key in ["enter", "space"] {
                let ctx = Rc::clone(&ctx_keys);
                on_key_with(key, single_opts, move |_| {
                    if let Some(cur) = ctx.focused_node.get_untracked()
                        && let Some(node) = ctx.flat.get(cur)
                        && !node.disabled
                    {
                        (ctx.on_activate)(node.id.clone());
                    }
                });
            }
        });
    }

    let mut tree = view().w_full().flex_col().role(AccessibilityRole::Tree);
    for &root_idx in ctx.roots.iter() {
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

    #[test]
    fn tree_geometry_and_indentation_match_winui3_spec() {
        assert_eq!(TREE_ITEM_HEIGHT, 32.0);
        assert_eq!(TREE_ITEM_BACKPLATE_MARGIN_X, 4.0);
        assert_eq!(TREE_ITEM_BACKPLATE_MARGIN_Y, 2.0);
        assert_eq!(TREE_ITEM_BACKPLATE_MIN_HEIGHT, 28.0);
        assert_eq!(TREE_ITEM_INDENT, 16.0);
        assert_eq!(TREE_ITEM_PAD_LEFT, 0.0);
        assert_eq!(TREE_CHEVRON_BOX_SIZE, 40.0);
        assert_eq!(TREE_CHEVRON_BOX_HEIGHT, 24.0);
        assert_eq!(TREE_CHEVRON_GLYPH_SIZE, 8.0);
        assert_eq!(TREE_CHEVRON_LABEL_GAP, 0.0);
        assert_eq!(
            TREE_ITEM_PAD_LEFT + TREE_CHEVRON_BOX_SIZE + TREE_CHEVRON_LABEL_GAP,
            40.0
        );
        const {
            assert!(
                TREE_CHEVRON_BOX_HEIGHT + 2.0 * TREE_ITEM_PAD_Y <= TREE_ITEM_BACKPLATE_MIN_HEIGHT
            );
        }
        assert_eq!(TREE_CHEVRON_COLLAPSED_DEG, 0.0);
        assert_eq!(TREE_CHEVRON_EXPANDED_DEG, 90.0);
        assert_eq!(TREE_SUBTREE_ANIM_DURATION_MS, 167.0);
        assert_eq!(TREE_SUBTREE_SLIDE_Y, 8.0);
        assert_eq!(
            TREE_SUBTREE_LAYOUT_CURVE,
            LayoutCurve::Bezier([0.0, 0.0, 0.0, 1.0])
        );
        assert_eq!(TREE_ICON_SIZE, 16.0);
        assert_eq!(TREE_CONTENT_GAP, 8.0);
        assert_eq!(CHECKBOX_SIZE, 20.0);
        assert_eq!(LINE_HEIGHT_BODY, 20.0);
        assert_eq!(NAV_INDICATOR_WIDTH, 3.0);
        assert_eq!(NAV_INDICATOR_HEIGHT, 16.0);
        assert_eq!(TREE_INDICATOR_RADIUS, 2.0);
        assert_eq!(TREE_INDICATOR_PRESS_SCALE_Y, 0.625);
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
        assert_eq!(flat[0].sibling_index, 0);
        assert_eq!(flat[0].children, vec![1, 3]);
        assert!(flat[0].initially_expanded);

        assert_eq!(flat[1].id, "crates");
        assert_eq!(flat[1].depth, 1);
        assert_eq!(flat[1].parent, Some(0));
        assert_eq!(flat[1].sibling_index, 0);
        assert_eq!(flat[1].children, vec![2]);
        assert!(!flat[1].initially_expanded);

        assert_eq!(flat[2].id, "fluent-ui");
        assert_eq!(flat[2].depth, 2);
        assert_eq!(flat[2].parent, Some(1));
        assert_eq!(flat[2].sibling_index, 0);
        assert!(!flat[2].is_branch());
        assert_eq!(flat[3].sibling_index, 1);
        assert_eq!(flat[4].sibling_index, 1);

        assert!(is_descendant_of(&flat, 1, 0));
        assert!(is_descendant_of(&flat, 2, 0));
        assert!(is_descendant_of(&flat, 2, 1));
        assert!(!is_descendant_of(&flat, 0, 0));
        assert!(!is_descendant_of(&flat, 4, 0));

        let mut expanded: Vec<bool> = flat.iter().map(|n| n.initially_expanded).collect();
        // Initially: workspace (0) expanded -> crates (1) & cargo (3) visible; crates & docs collapsed.
        let vis = visible_node_indices(&flat, &roots, &expanded);
        assert_eq!(vis, vec![0, 1, 3, 4]);
        for idx in 0..flat.len() {
            assert_eq!(
                is_node_visible_with(&flat, idx, &|i| expanded[i]),
                vis.contains(&idx)
            );
        }

        // Expanding `crates` (1) reveals `fluent-ui` (2).
        expanded[1] = true;
        let vis = visible_node_indices(&flat, &roots, &expanded);
        assert_eq!(vis, vec![0, 1, 2, 3, 4]);
        for idx in 0..flat.len() {
            assert_eq!(
                is_node_visible_with(&flat, idx, &|i| expanded[i]),
                vis.contains(&idx)
            );
        }

        // Collapsing `workspace` (0) hides both `crates` and its expanded descendant `fluent-ui`.
        expanded[0] = false;
        let vis = visible_node_indices(&flat, &roots, &expanded);
        assert_eq!(vis, vec![0, 4]);
        assert!(!is_node_visible_with(&flat, 2, &|i| expanded[i]));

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
            resolve_right_key_with(&flat, 1, &|i| expanded[i]),
            Some(TreeRightAction::Expand(1))
        );
        expanded[1] = true;
        // Right on expanded branch `crates` (1) -> Focus first child `fluent-ui` (2).
        assert_eq!(
            resolve_right_key_with(&flat, 1, &|i| expanded[i]),
            Some(TreeRightAction::Focus(2))
        );
        // Right on leaf `fluent-ui` (2) -> None.
        assert_eq!(resolve_right_key_with(&flat, 2, &|i| expanded[i]), None);

        // Left on leaf `fluent-ui` (2) -> Focus parent `crates` (1).
        assert_eq!(
            resolve_left_key_with(&flat, 2, &|i| expanded[i]),
            Some(TreeLeftAction::Focus(1))
        );
        // Left on expanded branch `crates` (1) -> Collapse(1).
        assert_eq!(
            resolve_left_key_with(&flat, 1, &|i| expanded[i]),
            Some(TreeLeftAction::Collapse(1))
        );
        expanded[1] = false;
        // Left on collapsed branch `crates` (1) -> Focus parent `workspace` (0).
        assert_eq!(
            resolve_left_key_with(&flat, 1, &|i| expanded[i]),
            Some(TreeLeftAction::Focus(0))
        );

        let is_exp = |i: usize| expanded[i];
        let vis = visible_node_indices(&flat, &roots, &expanded);
        assert_eq!(vis, vec![0, 1, 3, 4]);
        assert_eq!(
            next_visible_enabled_with(&flat, &roots, 1, &is_exp),
            Some(3)
        );
        assert_eq!(
            next_visible_enabled_with(&flat, &roots, 3, &is_exp),
            Some(4)
        );
        assert_eq!(
            next_visible_enabled_with(&flat, &roots, 4, &is_exp),
            Some(4)
        );
        assert_eq!(
            prev_visible_enabled_with(&flat, &roots, 4, &is_exp),
            Some(3)
        );
        assert_eq!(
            prev_visible_enabled_with(&flat, &roots, 3, &is_exp),
            Some(1)
        );
        assert_eq!(
            prev_visible_enabled_with(&flat, &roots, 0, &is_exp),
            Some(0)
        );
        assert_eq!(first_visible_enabled_with(&flat, &roots, &is_exp), Some(0));
        assert_eq!(last_visible_enabled_with(&flat, &roots, &is_exp), Some(4));

        // Single mode prefers visible selected over last_focused.
        assert_eq!(
            resolve_roving_stop_with(
                &flat,
                &roots,
                TreeSelectionMode::Single,
                None,
                Some(1),
                &is_exp,
                &|id| *id == "cargo",
            ),
            Some(3)
        );
        // Multi mode prefers visible last_focused over selected.
        assert_eq!(
            resolve_roving_stop_with(
                &flat,
                &roots,
                TreeSelectionMode::Multi,
                None,
                Some(1),
                &is_exp,
                &|id| *id == "cargo",
            ),
            Some(1)
        );
        // Hidden selected node (`fluent-ui` under collapsed `crates`) falls back to last_focused.
        assert_eq!(
            resolve_roving_stop_with(
                &flat,
                &roots,
                TreeSelectionMode::Single,
                None,
                Some(1),
                &is_exp,
                &|id| *id == "fluent-ui",
            ),
            Some(1)
        );
    }

    #[test]
    fn tree_disabled_skipping_and_hidden_ancestor_recovery() {
        let nodes = vec![
            TreeNode::leaf("disabled-root", "Disabled Root").with_disabled(true),
            TreeNode::branch(
                "parent",
                "Parent",
                vec![
                    TreeNode::leaf("disabled-child", "Disabled Child").with_disabled(true),
                    TreeNode::branch(
                        "disabled-mid",
                        "Disabled Branch",
                        vec![TreeNode::leaf("grandchild", "Grandchild")],
                    )
                    .with_expanded(true)
                    .with_disabled(true),
                    TreeNode::leaf("enabled-child", "Enabled Child"),
                ],
            )
            .with_expanded(true),
            TreeNode::leaf("disabled-tail", "Disabled Tail").with_disabled(true),
        ];
        let (flat, roots) = flatten_tree(nodes);
        // Indices: 0=disabled-root, 1=parent, 2=disabled-child, 3=disabled-mid,
        //          4=grandchild, 5=enabled-child, 6=disabled-tail.
        let mut expanded: Vec<bool> = flat.iter().map(|n| n.initially_expanded).collect();

        assert_eq!(
            first_visible_enabled_with(&flat, &roots, &|i| expanded[i]),
            Some(1)
        );
        assert_eq!(
            last_visible_enabled_with(&flat, &roots, &|i| expanded[i]),
            Some(5)
        );
        // Down from `parent` (1) skips `disabled-child` (2) and `disabled-mid` (3) -> `grandchild` (4).
        assert_eq!(
            next_visible_enabled_with(&flat, &roots, 1, &|i| expanded[i]),
            Some(4)
        );
        // Up from `grandchild` (4) skips `disabled-mid` (3) and `disabled-child` (2) -> `parent` (1).
        assert_eq!(
            prev_visible_enabled_with(&flat, &roots, 4, &|i| expanded[i]),
            Some(1)
        );
        // Right on expanded `parent` (1) skips `disabled-child` (2) & `disabled-mid` (3) -> `enabled-child` (5).
        assert_eq!(
            resolve_right_key_with(&flat, 1, &|i| expanded[i]),
            Some(TreeRightAction::Focus(5))
        );
        // Left on `grandchild` (4) skips disabled parent `disabled-mid` (3) -> `parent` (1).
        assert_eq!(
            resolve_left_key_with(&flat, 4, &|i| expanded[i]),
            Some(TreeLeftAction::Focus(1))
        );
        // Right/Left on disabled node are no-ops.
        assert_eq!(resolve_right_key_with(&flat, 3, &|i| expanded[i]), None);
        assert_eq!(resolve_left_key_with(&flat, 3, &|i| expanded[i]), None);

        // Collapsing `parent` (1) while cursor was on `grandchild` (4) recovers cleanly to `parent` (1).
        expanded[1] = false;
        assert_eq!(
            prev_visible_enabled_with(&flat, &roots, 4, &|i| expanded[i]),
            Some(1)
        );
        assert_eq!(
            next_visible_enabled_with(&flat, &roots, 4, &|i| expanded[i]),
            Some(1)
        );
    }

    #[test]
    fn tree_empty_and_all_disabled_safety() {
        let (empty_flat, empty_roots) = flatten_tree(Vec::<TreeNode<&'static str>>::new());
        assert!(empty_flat.is_empty());
        assert!(empty_roots.is_empty());
        assert_eq!(
            first_visible_enabled_with(&empty_flat, &empty_roots, &|_| false),
            None
        );
        assert_eq!(
            last_visible_enabled_with(&empty_flat, &empty_roots, &|_| false),
            None
        );
        assert_eq!(
            next_visible_enabled_with(&empty_flat, &empty_roots, 0, &|_| false),
            None
        );
        assert_eq!(
            prev_visible_enabled_with(&empty_flat, &empty_roots, 0, &|_| false),
            None
        );
        assert_eq!(resolve_right_key_with(&empty_flat, 0, &|_| false), None);
        assert_eq!(resolve_left_key_with(&empty_flat, 0, &|_| false), None);
        assert_eq!(
            resolve_roving_stop_with(
                &empty_flat,
                &empty_roots,
                TreeSelectionMode::Single,
                Some(0),
                Some(0),
                &|_| false,
                &|_| true,
            ),
            None
        );
        assert!(!is_descendant_of(&empty_flat, 0, 0));

        let (dis_flat, dis_roots) = flatten_tree(vec![
            TreeNode::branch("a", "A", vec![TreeNode::leaf("b", "B").with_disabled(true)])
                .with_expanded(true)
                .with_disabled(true),
        ]);
        let exp = [true, false];
        assert_eq!(
            first_visible_enabled_with(&dis_flat, &dis_roots, &|i| exp[i]),
            None
        );
        assert_eq!(
            last_visible_enabled_with(&dis_flat, &dis_roots, &|i| exp[i]),
            None
        );
        assert_eq!(
            resolve_roving_stop_with(
                &dis_flat,
                &dis_roots,
                TreeSelectionMode::Multi,
                Some(0),
                Some(1),
                &|i| exp[i],
                &|_| true,
            ),
            None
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
