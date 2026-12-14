//! Data exchanged between the UI thread and COM providers.
use super::{Container, Kind, Request};
use crate::accessibility::Hierarchy;
use std::collections::{HashMap, VecDeque};
use windows::Win32::{
    Graphics::Direct2D::Common::D2D_RECT_F,
    UI::Accessibility::{
        ExpandCollapseState, ExpandCollapseState_Collapsed, ExpandCollapseState_Expanded,
        ExpandCollapseState_LeafNode,
    },
};

#[derive(Clone, Copy, PartialEq)]
pub(super) struct Frame {
    pub scale: f32,
    pub client: [f64; 4],
    pub active: bool,
}
impl Default for Frame {
    fn default() -> Self {
        Self {
            scale: 1.,
            client: [0., 0., f64::MAX, f64::MAX],
            active: true,
        }
    }
}
impl Frame {
    fn bounds(self, r: D2D_RECT_F) -> [f64; 4] {
        let [x, y, w, h] = self.client;
        let (l, t) = (r.left.max(0.) as f64, r.top.max(0.) as f64);
        let (right, bottom) = ((r.right as f64).min(w), (r.bottom as f64).min(h));
        if l >= right || t >= bottom {
            [0.; 4]
        } else {
            [x + l, y + t, right - l, bottom - t]
        }
    }
    pub fn prepare(self, n: &mut Node) {
        n.focus &= self.active;
        n.scale = self.scale;
        let r = &mut n.rect;
        r.left *= self.scale;
        r.top *= self.scale;
        r.right *= self.scale;
        r.bottom *= self.scale;
    }
}

/// One accessible element in the frame. A removed and later reintroduced
/// key gets a new runtime ID, even when the input slot is recycled.
#[derive(Clone)]
pub struct Node {
    pub(super) key: String,
    pub(super) name: String,
    pub(super) help: String,
    pub(super) kind: Kind,
    pub(super) rect: D2D_RECT_F,
    pub(super) focus: bool,
    pub(super) focusable: bool,
    pub(super) id: i32,
    pub(super) parent: Option<usize>,
    // A tree row exposes both its own selection action and the separate
    // disclosure action of its arrow. The latter keeps its original ID.
    pub(super) arrow: Option<(i32, bool)>,
    target: Option<usize>,
    identity: Option<u64>,
    pub(crate) editor: Option<std::sync::Arc<crate::text::Editor>>,
    pub(crate) collection: Option<(usize, u64)>,
    pub(crate) item: Option<usize>,
    pub(super) screen: [f64; 4],
    pub(super) scale: f32,
}
impl Node {
    pub fn editor_policy(&self) -> Option<crate::text::edit::Policy> {
        self.editor.as_ref().map(|e| e.policy)
    }
    /// Ordered UTF-8 byte range and its active endpoint.
    pub fn text_selection(&self) -> Option<(std::ops::Range<usize>, usize)> {
        self.editor.as_ref().map(|e| (e.selection.clone(), e.caret))
    }
    pub fn automation_id(&self) -> &str {
        &self.key
    }
    pub fn bounds(&self) -> D2D_RECT_F {
        self.rect
    }
    pub fn parent_index(&self) -> Option<usize> {
        self.parent
    }
    pub fn name(&self) -> &str {
        &self.name
    }
    pub fn kind(&self) -> &Kind {
        &self.kind
    }
    pub fn focused(&self) -> bool {
        self.focus
    }
    pub(super) fn expansion_state(&self) -> Option<ExpandCollapseState> {
        let open = match self.kind {
            Kind::Combo(open) | Kind::Expander(open) => open,
            Kind::TreeItem(_) => match self.arrow {
                Some((_, open)) => open,
                None => return Some(ExpandCollapseState_LeafNode),
            },
            _ => return None,
        };
        Some(if open {
            ExpandCollapseState_Expanded
        } else {
            ExpandCollapseState_Collapsed
        })
    }
    pub(crate) fn with_help(mut self, help: &str) -> Self {
        self.help = help.to_owned();
        self
    }
    pub(crate) fn with_focusable(mut self, focusable: bool) -> Self {
        self.focusable = focusable && !self.structural();
        self.focus &= self.focusable;
        self
    }
    /// A parent is a frame index, including a container appended later.
    pub fn with_parent(mut self, parent: usize) -> Self {
        self.parent = Some(parent);
        self
    }
    /// Override the default 1:1 mapping to the input hit list.
    pub fn with_target(mut self, index: usize) -> Self {
        self.target = Some(index);
        self
    }
    /// Distinguish successive instances with the same public AutomationId.
    /// Supply a stable token for the lifetime of this control, not a frame number.
    pub fn with_identity(mut self, id: u64) -> Self {
        self.identity = Some(id);
        self
    }
    /// A semantic container has no input target. Its bounds include the
    /// bounds of its descendants. An empty rect lets the children size it.
    pub fn container(
        key: String,
        name: impl Into<String>,
        role: Container,
        rect: D2D_RECT_F,
        clip_top: f32,
    ) -> Self {
        Self::new(key, name, Kind::Container(role), rect, clip_top, false)
    }
    pub fn new(
        key: String,
        name: impl Into<String>,
        kind: Kind,
        mut rect: D2D_RECT_F,
        clip_top: f32,
        focus: bool,
    ) -> Self {
        rect.top = rect.top.max(clip_top);
        let focusable = !matches!(kind, Kind::Container(_));
        Self {
            key,
            name: name.into(),
            help: String::new(),
            kind,
            rect,
            focus: focus && focusable,
            focusable,
            id: 0,
            parent: None,
            arrow: None,
            target: None,
            identity: None,
            editor: None,
            collection: None,
            item: None,
            screen: [0.; 4],
            scale: 1.,
        }
    }
    pub(super) fn structural(&self) -> bool {
        matches!(self.kind, Kind::Container(_))
    }
    pub(super) fn same_properties(&self, other: &Self) -> bool {
        self.name == other.name
            && self.help == other.help
            && self.kind == other.kind
            && self.focusable == other.focusable
            && self.focus == other.focus
            && self.arrow == other.arrow
            && self.collection == other.collection
            && self.screen == other.screen
            && self.editor_policy() == other.editor_policy()
            && self.text_selection() == other.text_selection()
    }
    fn instance(&self) -> (&str, Option<u64>) {
        (&self.key, self.identity)
    }

    pub(crate) fn accepts(&self, req: &Request) -> bool {
        if self.structural() || (!self.focusable && *req != Request::Scroll) {
            return false;
        }
        match req {
            Request::Set(v) => {
                matches!(self.kind, Kind::Slider(lo,hi,_)|Kind::Edit(lo,hi,_) if (lo..=hi).contains(v))
            }
            Request::Text(value) => self.accepts_text(value),
            Request::TextSelection(selection, original)
            | Request::TextScroll(selection, _, original) => {
                self.editor.is_some()
                    && self.text() == Some(original)
                    && original.get(selection.clone()).is_some()
            }
            Request::Focus | Request::Activate => !matches!(self.kind, Kind::DisabledButton),
            Request::Scroll => true,
        }
    }
    pub(super) fn text(&self) -> Option<&str> {
        if let Kind::Search(s) | Kind::Text(s) = &self.kind {
            Some(s)
        } else {
            None
        }
    }
    pub(super) fn accepts_text(&self, s: &str) -> bool {
        let Some(_) = self.text() else {
            return false;
        };
        self.editor.as_ref().map_or_else(
            || {
                crate::text::edit::Policy {
                    limit: if matches!(self.kind, Kind::Search(_)) {
                        crate::text::search::LIMIT
                    } else {
                        crate::text::edit::LIMIT
                    },
                    multiline: false,
                    read_only: false,
                }
                .accepts(s)
            },
            |e| e.policy.accepts(s),
        )
    }
}

pub(super) struct Invocation {
    pub(super) target: usize,
    pub(super) identity: Option<u64>,
    pub(super) key: String,
    pub(super) request: Request,
}
#[derive(Default)]
pub(super) struct Snapshot {
    pub(super) nodes: Vec<Node>,
    pub(super) hierarchy: Hierarchy,
    by_id: HashMap<i32, usize>,
    reusable: bool,
    bounds: Vec<D2D_RECT_F>,
    last_id: i32,
    pub(super) dead: bool,
    pub(super) previous: Option<Vec<Node>>,
    pub(super) patches: HashMap<usize, Node>,
    pub(super) frame: Frame,
    pub(super) pending: VecDeque<(i32, Request, Option<bool>)>,
    pub(super) realizations: VecDeque<(i32, usize, u64)>,
}
impl Snapshot {
    /// Apply changed leaves without walking siblings, copying the old tree
    /// or regenerating the hierarchy. Geometry changes may affect ancestors.
    pub(super) fn patch(
        &mut self,
        frame: Frame,
        total: usize,
        mut updates: Vec<(usize, Node)>,
    ) -> Option<bool> {
        if self.frame != frame || self.nodes.len() != total || self.dead {
            return None;
        }
        for (i, n) in &mut updates {
            let old = self.nodes.get(*i)?;
            frame.prepare(n);
            if (!self.reusable && n.identity.is_none())
                || n.instance() != old.instance()
                || n.parent != old.parent
                || !n.kind.same_role(&old.kind)
                || n.rect != old.rect
                || n.structural()
                || matches!(n.kind, Kind::Expander(_) | Kind::TreeItem(_))
                || old.item != n.item
            {
                return None;
            }
            n.id = old.id;
            n.screen = old.screen;
        }
        let pending = self.previous.is_some() || !self.patches.is_empty();
        for (i, n) in updates {
            self.hierarchy.update_selection(i, n.kind.selected());
            let old = std::mem::replace(&mut self.nodes[i], n);
            if self.previous.is_none() && !old.same_properties(&self.nodes[i]) {
                self.patches.entry(i).or_insert(old);
            }
        }
        Some(!pending && !self.patches.is_empty())
    }
    pub(super) fn realization(&self, id: i32, index: usize, revision: u64) -> Option<u64> {
        let node = &self.nodes[self.index(id)?];
        let (len, current) = node.collection?;
        (current == revision && index < len).then_some(node.identity?)
    }
    pub(super) fn index(&self, id: i32) -> Option<usize> {
        if self.dead {
            None
        } else {
            self.by_id.get(&id).copied()
        }
    }
    /// Actual controls win over enclosing groups, even if containers were
    /// appended after painting the controls. Within a layer prefer the last hit.
    pub(super) fn at_point(&self, x: f64, y: f64) -> Option<i32> {
        let content = self.nodes.iter().rev().filter(|n| !n.structural());
        let groups = self
            .hierarchy
            .parent_first()
            .iter()
            .rev()
            .map(|&i| &self.nodes[i])
            .filter(|n| n.structural());
        content
            .chain(groups)
            .find(|n| {
                let r = n.rect;
                x >= r.left as f64
                    && x < (r.right as f64)
                    && y >= r.top as f64
                    && y < (r.bottom as f64)
            })
            .map(|n| n.id)
    }
    /// Resolve at delivery time. A provider may have queued a request before
    /// a repaint removed the control, moved it or changed its valid range.
    pub(super) fn take(&mut self) -> Option<Invocation> {
        let (id, req, expand) = self.pending.pop_front()?;
        let index = self.index(id)?;
        let node = &self.nodes[index];
        if !node.accepts(&req) {
            return None;
        }
        if let Some(want) = expand
            && !matches!(node.kind,Kind::Expander(open)|Kind::Combo(open) if open!=want)
        {
            return None;
        }
        Some(Invocation {
            target: node.target.unwrap_or(index),
            identity: node.identity,
            key: node.key.clone(),
            request: req,
        })
    }

    /// Keep the first previous frame until the posted event is dispatched.
    /// Intermediate updates are coalesced and must not post another event.
    pub(super) fn publish(&mut self, mut next: Vec<Node>) -> bool {
        let same_shape = next.len() == self.nodes.len()
            && next.iter().zip(&self.nodes).all(|(new, old)| {
                new.instance() == old.instance()
                    && new.parent == old.parent
                    && new.kind.same_role(&old.kind)
            });
        if same_shape && self.reusable {
            for (index, (new, old)) in next.iter_mut().zip(&self.nodes).enumerate() {
                new.id = old.id;
                new.arrow = None;
                self.hierarchy.update_selection(index, new.kind.selected());
            }
        } else {
            self.reindex(&mut next, same_shape);
        }
        resolve_tree(&mut next, &self.hierarchy, &mut self.bounds);
        for n in &mut next {
            n.screen = self.frame.bounds(n.rect);
        }
        let changed = next.len() != self.nodes.len()
            || next
                .iter()
                .zip(&self.nodes)
                .any(|(a, b)| a.id != b.id || a.parent != b.parent || !a.same_properties(b));
        let mut old = std::mem::replace(&mut self.nodes, next);
        if !self.patches.is_empty() {
            for (i, original) in self.patches.drain() {
                old[i] = original;
            }
            self.previous = Some(old);
            return false;
        }
        if changed && self.previous.is_none() {
            self.previous = Some(old);
            true
        } else {
            false
        }
    }

    fn reindex(&mut self, next: &mut [Node], same_shape: bool) {
        let mut existing = HashMap::with_capacity(self.nodes.len());
        for n in &self.nodes {
            // Never revive an ambiguous provider when an application reused
            // the same identity for more than one control.
            existing
                .entry(n.instance())
                .and_modify(|v| *v = None)
                .or_insert(Some((n, std::cell::Cell::new(0usize))));
        }
        // Only opt into positional reuse after observing the same unique
        // sequence twice. Duplicate AutomationIds without identity tokens
        // must never gain stable runtime IDs.
        self.reusable = same_shape && existing.len() == self.nodes.len();
        // The key has to be unique on both sides. A pending request for
        // one button cannot be assigned to the first of two replacements.
        for n in next.iter() {
            if let Some(Some((_, count))) = existing.get(&n.instance()) {
                count.set(count.get() + 1);
            }
        }
        self.by_id.clear();
        for (i, n) in next.iter_mut().enumerate() {
            let prior = existing.remove(&(n.key.as_str(), n.identity)).flatten();
            n.id = match prior {
                Some((old, count)) if count.get() == 1 && old.kind.same_role(&n.kind) => old.id,
                _ => {
                    self.last_id += 1;
                    self.last_id
                }
            };
            n.arrow = None;
            self.by_id.insert(n.id, i);
        }
        self.hierarchy = Hierarchy::from_nodes(next.iter().map(|n| (n.parent, &n.kind)));
    }
}

// Bounds propagate through ordinary nodes (such as a parent tree row)
// without expanding the row's own hit area.
fn resolve_tree(nodes: &mut [Node], hierarchy: &Hierarchy, bounds: &mut Vec<D2D_RECT_F>) {
    if !nodes.iter().any(|n| n.parent.is_some()) {
        return;
    }
    bounds.clear();
    bounds.extend(nodes.iter().map(|n| n.rect));
    for &i in hierarchy.parent_first().iter().rev() {
        let r = bounds[i];
        nodes[i].parent = hierarchy.parent(i);
        if let Some(p) = nodes[i].parent
            && matches!(nodes[p].kind, Kind::TreeItem(_))
            && let Kind::Expander(open) = nodes[i].kind
        {
            nodes[p].arrow = Some((nodes[i].id, open));
        }
        if nodes[i].structural() {
            nodes[i].rect = r;
        }
        if let Some(p) = nodes[i].parent
            && r.left < r.right
            && r.top < r.bottom
        {
            let parent = &mut bounds[p];
            if parent.left >= parent.right || parent.top >= parent.bottom {
                *parent = r;
            } else {
                parent.left = parent.left.min(r.left);
                parent.top = parent.top.min(r.top);
                parent.right = parent.right.max(r.right);
                parent.bottom = parent.bottom.max(r.bottom);
            }
        }
    }
}
