//! Control semantics independent of hit testing and native providers.
//!
//! Build a [Hierarchy] from one frame's nodes. Children can refer to a parent
//! published later in the frame. Containers need neither an input target nor
//! a stop in keyboard navigation.

/// Structural roles. Only Group is a plain, non-selecting container.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Container {
    Group,
    /// A group of related choices, such as radio buttons.
    Selection,
    List,
    Tab,
    Tree,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    Container(Container),
    Button,
    DisabledButton,
    Expander(bool),
    Combo(bool),
    Link,
    Label,
    ListItem(bool),
    TabItem(bool),
    TreeItem(bool),
    Progress(i32, i32, i32),
    Indeterminate,
    ToggleButton(bool),
    Menu,
    Choice(bool),
    Toggle(bool),
    Mixed,
    Slider(i32, i32, i32),
    Edit(i32, i32, String),
    Search(String),
    Text(String),
}

impl Kind {
    pub fn selected(&self) -> Option<bool> {
        match *self {
            Self::ListItem(v) | Self::TabItem(v) | Self::TreeItem(v) | Self::Choice(v) => Some(v),
            _ => None,
        }
    }

    pub fn owns_selection(&self) -> bool {
        matches!(
            self,
            Self::Combo(_)
                | Self::Container(
                    Container::Selection | Container::Tab | Container::List | Container::Tree
                )
        )
    }

    // Runtime identities survive state changes, but never pass a queued
    // operation to an unrelated role that reused a key.
    pub(crate) fn same_role(&self, other: &Self) -> bool {
        use Kind::*;
        match (self, other) {
            (Container(a), Container(b)) => a == b,
            (Mixed | Toggle(_), Mixed | Toggle(_))
            | (Indeterminate | Progress(..), Indeterminate | Progress(..))
            | (Button | DisabledButton, Button | DisabledButton) => true,
            _ => std::mem::discriminant(self) == std::mem::discriminant(other),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Request {
    Activate,
    Focus,
    Scroll,
    Set(i32),
    Text(String),
    /// Select in the given revision of the committed UTF-8 text only.
    TextSelection(std::ops::Range<usize>, String),
    /// Reveal the range without changing focus, selection or IME composition.
    TextScroll(std::ops::Range<usize>, bool, String),
}

#[derive(Default)]
struct Children {
    first: Option<usize>,
    last: Option<usize>,
}

#[derive(Default)]
struct Links {
    parent: Option<usize>,
    previous: Option<usize>,
    next: Option<usize>,
    children: Children,
    owner: Option<usize>,
    manages_selection: bool,
    selected: Option<bool>,
    order: usize,
}

/// Indexed fragment relationships for a single accessible frame. All indices
/// refer to the supplied node order. Siblings follow first appearance, even
/// when a group is appended after its children.
#[derive(Default)]
pub struct Hierarchy {
    roots: Children,
    links: Vec<Links>,
    // Parents precede children here. Useful for a bottom-up bounds pass.
    order: Vec<usize>,
    // Sparse selection index, ordered by container and reading order.
    // A provider query need only walk the selected members of its own group.
    selected: std::collections::BTreeSet<(usize, usize)>,
}

impl Hierarchy {
    /// Each input is (parent index, role). Missing parents become root children.
    /// A malformed cycle is cut into a finite chain, without recursion.
    pub fn from_nodes<'a>(nodes: impl IntoIterator<Item = (Option<usize>, &'a Kind)>) -> Self {
        let mut links: Vec<_> = nodes
            .into_iter()
            .map(|(parent, kind)| Links {
                parent,
                manages_selection: kind.owns_selection(),
                selected: kind.selected(),
                ..Default::default()
            })
            .collect();
        let count = links.len();
        let mut roots = Children::default();
        let mut order = Vec::with_capacity(count);
        let mut selected = std::collections::BTreeSet::new();
        let mut path = Vec::new();
        let mut visited = vec![false; count];
        for start in 0..count {
            if visited[start] {
                continue;
            }
            let mut at = Some(start);
            while let Some(i) = at.filter(|&i| i < count && !visited[i]) {
                visited[i] = true;
                path.push(i);
                at = links[i].parent;
            }
            // A visited node with no assigned links may be on this path.
            // The node at the end cannot be its own ancestor.
            if at.is_some_and(|i| i >= count || path.contains(&i)) {
                at = None;
            }
            while let Some(i) = path.pop() {
                let owner = at.and_then(|p| {
                    if links[p].manages_selection {
                        Some(p)
                    } else {
                        links[p].owner
                    }
                });
                let siblings = match at {
                    Some(p) => &mut links[p].children,
                    None => &mut roots,
                };
                siblings.first.get_or_insert(i);
                let previous = siblings.last.replace(i);
                if let Some(p) = previous {
                    links[p].next = Some(i);
                }
                links[i].previous = previous;
                links[i].parent = at;
                links[i].owner = owner;
                links[i].order = order.len();
                if let Some(group) = owner
                    && links[i].selected == Some(true)
                {
                    selected.insert((group, order.len()));
                }
                order.push(i);
                at = Some(i);
            }
        }
        Self {
            roots,
            links,
            order,
            selected,
        }
    }

    pub fn parent(&self, i: usize) -> Option<usize> {
        self.links.get(i)?.parent
    }

    fn children(&self, parent: Option<usize>) -> Option<&Children> {
        Some(match parent {
            Some(i) => &self.links.get(i)?.children,
            None => &self.roots,
        })
    }

    /// Pass None to query the window's direct children.
    pub fn first_child(&self, parent: Option<usize>) -> Option<usize> {
        self.children(parent)?.first
    }
    pub fn last_child(&self, parent: Option<usize>) -> Option<usize> {
        self.children(parent)?.last
    }
    pub fn next_sibling(&self, i: usize) -> Option<usize> {
        self.links.get(i)?.next
    }
    pub fn previous_sibling(&self, i: usize) -> Option<usize> {
        self.links.get(i)?.previous
    }
    pub fn selection_container(&self, i: usize) -> Option<usize> {
        let link = self.links.get(i)?;
        link.selected?;
        link.owner
    }
    /// Selected descendants, excluding the members of nested selection groups.
    pub fn selection(&self, owner: usize) -> impl DoubleEndedIterator<Item = usize> + '_ {
        self.selected
            .range((owner, 0)..=(owner, usize::MAX))
            .map(|&(_, order)| self.order[order])
    }

    /// An existing hierarchy can be reused if order, roles and parents match.
    pub(crate) fn update_selection(&mut self, index: usize, selected: Option<bool>) {
        let link = &mut self.links[index];
        if link.selected != selected
            && let Some(group) = link.owner
        {
            let member = (group, link.order);
            if selected == Some(true) {
                self.selected.insert(member);
            } else {
                self.selected.remove(&member);
            }
        }
        link.selected = selected;
    }

    pub(crate) fn parent_first(&self) -> &[usize] {
        &self.order
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn late_containers_keep_reading_order_and_own_only_their_selection() {
        let mut tree = Hierarchy::from_nodes([
            (Some(3), &Kind::TreeItem(true)),
            (None, &Kind::Button),
            (Some(0), &Kind::TreeItem(false)),
            (Some(4), &Kind::Container(Container::Group)),
            (None, &Kind::Container(Container::Tree)),
            (Some(0), &Kind::Container(Container::Tab)),
            (Some(5), &Kind::TabItem(true)),
        ]);
        assert_eq!(tree.first_child(None), Some(4));
        assert_eq!(tree.last_child(None), Some(1));
        assert_eq!(tree.next_sibling(4), Some(1));
        assert_eq!(tree.previous_sibling(1), Some(4));
        assert_eq!(tree.selection_container(2), Some(4));
        assert_eq!(tree.selection_container(5), None);
        assert_eq!(tree.selection(4).collect::<Vec<_>>(), [0]);
        assert_eq!(tree.selection(5).collect::<Vec<_>>(), [6]);
        tree.update_selection(2, Some(true));
        assert_eq!(tree.selection(4).collect::<Vec<_>>(), [0, 2]);
        tree.update_selection(0, Some(false));
        assert_eq!(tree.selection(4).collect::<Vec<_>>(), [2]);
        assert_eq!(tree.selection(5).collect::<Vec<_>>(), [6]);
    }
    #[test]
    fn broken_links_do_not_leave_an_unreachable_cycle() {
        let tree = Hierarchy::from_nodes(
            [Some(2), Some(0), Some(1), Some(3), Some(90)].map(|p| (p, &Kind::Label)),
        );
        assert_eq!(tree.parent_first(), [1, 2, 0, 3, 4]);
        assert_eq!(tree.parent(1), None);
        assert_eq!(tree.parent(3), None);
        assert_eq!(tree.parent(4), None);
        assert_eq!(tree.first_child(Some(90)), None);
    }
}
