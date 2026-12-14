//! Window-local element identity and lifetime. Commands are data carried by
//! elements, never handles. No OS objects or rendering resources live here.
use std::{
    any::{Any, TypeId},
    collections::HashMap,
    sync::atomic::{AtomicU64, Ordering},
};

/// A lifetime-checked handle. Never persist it in a config or use it as a list key.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct NodeId {
    slot: u32,
    generation: u32,
}
impl NodeId {
    pub(crate) fn slot(self) -> usize {
        self.slot as usize
    }
    pub fn bits(self) -> u64 {
        (u64::from(self.generation) << 32) | u64::from(self.slot)
    }
}

/// Application-supplied identity within a parent. Use a persistent item ID
/// instead of a row index for a collection which can be reordered.
/// Named controls, keyed regions and mounted components share one namespace.
/// Reusing an explicit key twice under the same parent in one pass panics.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Key(pub &'static str, pub u64);
impl From<&'static str> for Key {
    fn from(name: &'static str) -> Self {
        Self(name, 0)
    }
}

/// Static target identity must be available even without UI Automation.
/// Exclude mutable values (e.g. a slider's range) and lazy descriptions.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum InputRole {
    Passive,
    Button,
    Toggle,
    Slider,
    Plane,
    Trigger,
    Editor,
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Identity<A> {
    // Implicit targets match by parent, interaction role, command and
    // occurrence. Retained targets supply their own concrete type instead.
    Control(A, InputRole),
    // Repeated semantic containers supplied by the controls themselves.
    Group(Key),
    // A bound leaf already has a keyed parent. Unbound leaves also match
    // the command so reordering sibling buttons preserves the pressed node.
    Leaf(TypeId),
    Static(A, TypeId),
    Binding(A, TypeId),
    Property(Key, TypeId),
    Named(Key),
    Region(Key),
    // A change of state type replaces the entire mounted subtree.
    Component(Key, TypeId),
}

impl<A> Identity<A> {
    fn explicit_key(&self) -> Option<Key> {
        match self {
            Self::Named(key)
            | Self::Region(key)
            | Self::Component(key, _)
            | Self::Property(key, _) => Some(*key),
            Self::Control(..)
            | Self::Group(_)
            | Self::Leaf(_)
            | Self::Static(..)
            | Self::Binding(..) => None,
        }
    }
}

// Links are private to one reconciliation. No previous slot can be recycled
// until finish, so a link only needs the slot, not another generation.
// Generation allocation stops before u32::MAX slots can be created.
const END: u32 = u32::MAX;

struct Entry<A> {
    id: NodeId,
    identity: Identity<A>,
    parent: Option<NodeId>,
    used: bool,
    // The unclaimed implicit children of this node, and its sibling link.
    first_child: u32,
    next: u32,
    state: Option<Box<dyn Any>>,
}

/// A dense arena retained between frames. Only the order of visible nodes
/// and their frame-local geometry need rebuilding. Retire children first.
pub struct Tree<A> {
    slots: Vec<Option<Entry<A>>>,
    free: Vec<u32>,
    order: Vec<NodeId>,
    previous: Vec<NodeId>,
    keyed: HashMap<(Option<NodeId>, Key), NodeId>,
    // Layout and projection walk implicit groups independently, in the
    // same sibling order. Looking ahead must not consume an input node.
    group_cursor: HashMap<(Option<NodeId>, Key), u32>,
    first_root: u32,
}
impl<A> Default for Tree<A> {
    fn default() -> Self {
        Self {
            slots: vec![],
            free: vec![],
            order: vec![],
            previous: vec![],
            keyed: HashMap::new(),
            first_root: END,
            group_cursor: HashMap::new(),
        }
    }
}
impl<A> Drop for Tree<A> {
    fn drop(&mut self) {
        // Slot reuse can put a descendant before its parent in arena order.
        // Retire missing subtrees first, then unmount the live projection.
        self.finish();
        for id in self.order.drain(..).rev() {
            self.slots[id.slot as usize] = None;
        }
    }
}
impl<A> Tree<A> {
    fn entry(&self, id: NodeId) -> Option<&Entry<A>> {
        self.slots
            .get(id.slot as usize)?
            .as_ref()
            .filter(|entry| entry.id == id)
    }
    pub fn contains(&self, id: NodeId) -> bool {
        self.entry(id).is_some()
    }
    pub fn parent(&self, id: NodeId) -> Option<NodeId> {
        self.entry(id)?.parent
    }
    /// Preorder of the current projection. Passive nodes do not consume focus stops.
    pub fn nodes(&self) -> &[NodeId] {
        &self.order
    }
    fn first_child(&mut self, parent: Option<NodeId>) -> &mut u32 {
        match parent {
            None => &mut self.first_root,
            Some(parent) => &mut self.entry_mut(parent).expect("live parent").first_child,
        }
    }
    pub(crate) fn begin(&mut self) {
        self.finish();
        std::mem::swap(&mut self.order, &mut self.previous);
        for i in (0..self.previous.len()).rev() {
            let id = self.previous[i];
            let entry = self.slots[id.slot()].as_mut().unwrap();
            entry.used = false;
            if entry.identity.explicit_key().is_none() {
                let parent = entry.parent;
                let next = std::mem::replace(self.first_child(parent), id.slot);
                self.slots[id.slot()].as_mut().unwrap().next = next;
            }
        }
    }
    pub fn finish(&mut self) {
        self.first_root = END;
        self.group_cursor.clear();
        for id in self.previous.drain(..).rev() {
            let slot = &mut self.slots[id.slot as usize];
            if let Some(entry) = slot.as_mut() {
                if entry.used {
                    // Remaining children may have been retired and their
                    // slots may belong to another parent on the next pass.
                    entry.first_child = END;
                    continue;
                }
                // Changing roles under the same key may already have mounted
                // a replacement. Only remove the retiring node's mapping.
                if let Some(key) = entry.identity.explicit_key()
                    && self.keyed.get(&(entry.parent, key)) == Some(&id)
                {
                    self.keyed.remove(&(entry.parent, key));
                }
                *slot = None;
                self.free.push(id.slot);
            }
        }
    }
    fn entry_mut(&mut self, id: NodeId) -> Option<&mut Entry<A>> {
        self.slots
            .get_mut(id.slot as usize)?
            .as_mut()
            .filter(|entry| entry.id == id)
    }
    pub fn state<T: 'static>(&self, id: NodeId) -> Option<&T> {
        self.entry(id)?.state.as_ref()?.downcast_ref()
    }
    pub fn state_mut<T: 'static>(&mut self, id: NodeId) -> Option<&mut T> {
        self.entry_mut(id)?.state.as_mut()?.downcast_mut()
    }
    pub(crate) fn take_state<T: 'static>(&mut self, id: NodeId) -> Option<Box<T>> {
        self.entry_mut(id)?.state.take()?.downcast().ok()
    }
    pub(crate) fn put_state<T: 'static>(&mut self, id: NodeId, value: Box<T>) {
        if let Some(entry) = self.entry_mut(id) {
            entry.state = Some(value);
        }
    }
}
impl<A: Copy + PartialEq> Tree<A> {
    /// Look up a previous mount for layout without claiming it or changing
    /// traversal order. Only projection commits the final set of children.
    pub(crate) fn previous_child(
        &mut self,
        parent: Option<NodeId>,
        identity: Identity<A>,
    ) -> Option<NodeId> {
        if let Identity::Group(key) = identity {
            let first = *self.first_child(parent);
            let next = self.group_cursor.entry((parent, key)).or_insert(first);
            while *next != END {
                let entry = self.slots[*next as usize].as_ref().unwrap();
                *next = entry.next;
                if !entry.used && entry.identity == identity {
                    return Some(entry.id);
                }
            }
            return None;
        }
        let id = *self.keyed.get(&(parent, identity.explicit_key()?))?;
        let entry = self.entry(id)?;
        (!entry.used && entry.identity == identity).then_some(id)
    }
    // A needs only PartialEq. Stable order always takes the head, even when
    // keyed ancestors moved. A reorder scans just this parent's remaining
    // implicit siblings and consumes the first match, preserving occurrences.
    fn claim_sibling(&mut self, parent: Option<NodeId>, identity: Identity<A>) -> Option<NodeId> {
        let mut current = *self.first_child(parent);
        let mut previous = END;
        while current != END {
            let entry = self.slots[current as usize].as_ref().unwrap();
            if entry.identity == identity {
                let (id, next) = (entry.id, entry.next);
                if previous == END {
                    *self.first_child(parent) = next;
                } else {
                    self.slots[previous as usize].as_mut().unwrap().next = next;
                }
                return Some(id);
            }
            previous = current;
            current = entry.next;
        }
        None
    }

    pub(crate) fn visit(&mut self, parent: Option<NodeId>, identity: Identity<A>) -> NodeId {
        let key = identity.explicit_key();
        let found = match key {
            Some(key) => self.keyed.get(&(parent, key)).copied().filter(|id| {
                let entry = self.slots[id.slot as usize].as_ref().unwrap();
                assert!(
                    !entry.used,
                    "duplicate explicit key {key:?} under parent {parent:?}"
                );
                entry.identity == identity
            }),
            None => self.claim_sibling(parent, identity),
        };
        let id = if let Some(id) = found {
            self.slots[id.slot as usize].as_mut().unwrap().used = true;
            id
        } else {
            // Allocate generations across windows so accidentally mixing their
            // handles cannot identify a different element.
            // Check before narrowing so an exhausted generation never wraps to a live ID.
            static NEXT: AtomicU64 = AtomicU64::new(1);
            let generation = u32::try_from(NEXT.fetch_add(1, Ordering::Relaxed))
                .expect("element identities exhausted");
            let slot = self.free.pop().unwrap_or_else(|| {
                self.slots.push(None);
                (self.slots.len() - 1) as u32
            });
            let id = NodeId { slot, generation };
            self.slots[slot as usize] = Some(Entry {
                id,
                identity,
                parent,
                used: true,
                first_child: END,
                next: END,
                state: None,
            });
            if let Some(key) = key {
                self.keyed.insert((parent, key), id);
            }
            id
        };
        self.order.push(id);
        id
    }
}

#[cfg(test)]
mod tests;
