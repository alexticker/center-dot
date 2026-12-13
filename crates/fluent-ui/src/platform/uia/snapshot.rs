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
}
impl Node {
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
    }
    fn instance(&self) -> (&str, Option<u64>) {
        (&self.key, self.identity)
    }

    pub(super) fn accepts(&self, req: &Request) -> bool {
        if self.structural() || (!self.focusable && *req != Request::Scroll) {
            return false;
        }
        match req {
            Request::Set(v) => {
                matches!(self.kind, Kind::Slider(lo,hi,_)|Kind::Edit(lo,hi,_) if (lo..=hi).contains(v))
            }
            Request::Text(_) => matches!(self.kind, Kind::Search(_)),
            Request::Focus | Request::Activate => !matches!(self.kind, Kind::DisabledButton),
            Request::Scroll => true,
        }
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
    pub(super) pending: VecDeque<(i32, Request, Option<bool>)>,
}
impl Snapshot {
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
        let changed = next.len() != self.nodes.len()
            || next
                .iter()
                .zip(&self.nodes)
                .any(|(a, b)| a.id != b.id || a.parent != b.parent || !a.same_properties(b));
        let old = std::mem::replace(&mut self.nodes, next);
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
