//! Logical groups have an identity but no pointer target or tab stop.
use super::{Identity, Key, NodeId, Rect, WindowRuntime};
use crate::{
    WidgetContext,
    uia::{self, Container, Node},
};
use windows::Win32::Foundation::HWND;

pub(super) struct Region {
    id: NodeId,
    parent: Option<usize>,
    role: Container,
    name: String,
    key: Key,
    collection: Option<(usize, u64)>,
}
impl<A: Copy + PartialEq, P: Copy + PartialEq> WindowRuntime<A, P> {
    /// Declare an on-demand item source in the current list group. Change
    /// the revision when an index begins to refer to a different record.
    pub fn virtual_collection(&mut self, count: usize, revision: u64) {
        if self.accessible
            && let Some(i) = self.region
        {
            self.regions[i].collection = Some((count, revision));
        }
    }
    pub fn virtual_row(&mut self, index: usize, first: usize) {
        if self.accessible
            && let Some(t) = self.targets.get_mut(first)
        {
            t.item = Some(index);
        }
    }
    pub fn take_realization(&self, h: HWND) -> Option<(Key, usize)> {
        let (identity, index) = uia::take_realization(h)?;
        self.regions
            .iter()
            .find(|g| g.id.bits() == identity)
            .map(|g| (g.key, index))
    }
    pub fn attach_editor(&mut self, editor: impl FnOnce() -> crate::text::Editor) {
        let target = match self.frame.patch_target {
            Some(index) => self.targets.get_mut(index),
            None => self.targets.last_mut(),
        };
        if let Some(t) = target {
            // Pointer selection also works in read-only fields and when no
            // automation client is connected. Keep the snapshot lazy.
            t.text_input = true;
            if self.accessible {
                t.editor = Some(std::sync::Arc::new(editor()));
            }
        }
    }
    pub fn begin_region(&mut self, key: Key, name: &str, role: Container) {
        let id = self.tree.visit(self.parent, Identity::Group(key));
        self.parent = Some(id);
        let parent = self.region.replace(self.regions.len());
        self.regions.push(Region {
            id,
            parent,
            role,
            key,
            collection: None,
            name: if self.accessible {
                name.to_owned()
            } else {
                String::new()
            },
        });
    }
    pub fn end_region(&mut self) {
        let region = &self.regions[self.region.expect("no open semantic region")];
        self.parent = self.tree.parent(region.id);
        self.region = region.parent;
    }
    pub fn group<R>(
        &mut self,
        key: impl Into<Key>,
        name: &str,
        role: Container,
        body: impl FnOnce(&mut Self) -> R,
    ) -> R {
        self.begin_region(key.into(), name, role);
        let result = body(self);
        self.end_region();
        result
    }
    pub fn publish(
        &self,
        hwnd: HWND,
        dpi: u32,
        key: impl Fn(A) -> String,
        fixed: impl Fn(A) -> bool,
    ) {
        self.publish_with_help(hwnd, dpi, key, fixed, |_| None);
    }
    pub fn publish_with_help<'a>(
        &self,
        hwnd: HWND,
        dpi: u32,
        key: impl Fn(A) -> String,
        fixed: impl Fn(A) -> bool,
        help: impl Fn(A) -> Option<&'a str>,
    ) {
        if self.accessible {
            if let Some(changed) = self.changed_targets() {
                let updates = changed
                    .iter()
                    .map(|&i| (i, self.semantic_target(i, &key, &fixed, &help)))
                    .collect();
                if uia::patch(hwnd, dpi, self.targets.len() + self.regions.len(), updates) {
                    return;
                }
            }
            uia::publish(hwnd, dpi, || self.semantic_nodes(key, fixed, help));
        }
    }
    fn automation_id(&self, index: usize, legacy: impl Fn(A) -> String) -> String {
        let target = &self.targets[index];
        match target.key {
            Some(Key(name, n)) => format!("{name}/{n}"),
            None => legacy(target.control.hit.action),
        }
    }
    /// Both native hosts resolve requests against the latest projection.
    pub fn take_request(
        &mut self,
        hwnd: HWND,
        key: impl Fn(A) -> String,
    ) -> Option<(super::Hit<A>, uia::Request)> {
        self.resolve_request(hwnd, key, false)
    }
    /// For hosts that also move keyboard focus on an accessible invocation.
    pub fn take_focusing_request(
        &mut self,
        hwnd: HWND,
        key: impl Fn(A) -> String,
    ) -> Option<(super::Hit<A>, uia::Request)> {
        self.resolve_request(hwnd, key, true)
    }
    fn resolve_request(
        &mut self,
        hwnd: HWND,
        key: impl Fn(A) -> String,
        focus: bool,
    ) -> Option<(super::Hit<A>, uia::Request)> {
        let (index, request) = self.checked_request(hwnd, key)?;
        self.apply_request(index, request, focus)
    }

    /// Check identity before finishing composition on the previous editor.
    pub(crate) fn checked_request(
        &self,
        hwnd: HWND,
        key: impl Fn(A) -> String,
    ) -> Option<(usize, uia::Request)> {
        let (index, requested, request) = uia::take_checked(hwnd, |index, identity| {
            self.node_at(index)
                .is_some_and(|id| Some(id.bits()) == identity)
        })?;
        if self.automation_id(index, key) != requested {
            return None;
        }
        let t = self.targets.get(index)?;
        if !self.admits_request(t.control, &request)
            || (request == uia::Request::Focus && t.passive)
        {
            return None;
        }
        Some((index, request))
    }
    fn admits_request(&self, c: super::Control<A>, request: &uia::Request) -> bool {
        // A control-owned layer can be collapsed by activating its trigger.
        self.layers.admits(c.layer)
            || (*request == uia::Request::Activate && self.active_trigger() == Some(c.id))
    }
    pub fn apply_request(
        &mut self,
        index: usize,
        request: uia::Request,
        focus: bool,
    ) -> Option<(super::Hit<A>, uia::Request)> {
        let c = self.targets.get(index)?.control;
        // The editor might have changed since COM resolved the request.
        // The offscreen host comes through this same final check.
        if matches!(
            request,
            uia::Request::Text(_) | uia::Request::TextSelection(..) | uia::Request::TextScroll(..)
        ) && (!self.accessible
            || !self
                .semantic_target(index, &|_| String::new(), &|_| false, &|_| None)
                .accepts(&request))
        {
            return None;
        }
        let request = if let uia::Request::TextScroll(range, top, text) = request {
            use crate::text::edit::HitTest;
            let g = &self.targets[index].editor.as_ref()?.geometry;
            let runs = g.bounds(&text, range);
            let delta = if top {
                runs.first()?.top - g.clip.top
            } else {
                runs.last()?.bottom - g.clip.bottom
            };
            self.scroll_editor(index, delta);
            uia::Request::Scroll
        } else {
            request
        };
        if self.layers.admits(c.layer) {
            if (request == uia::Request::Focus || (focus && request != uia::Request::Scroll))
                && !self.focus_node(c.id)
            {
                return None;
            }
        } else if !self.admits_request(c, &request) {
            return None;
        }
        self.activation =
            (request == uia::Request::Activate).then_some(super::Activation::Node(c.id));
        Some((c.hit, request))
    }
    pub(crate) fn semantic_target<'a>(
        &self,
        i: usize,
        key: &impl Fn(A) -> String,
        fixed: &impl Fn(A) -> bool,
        help: &impl Fn(A) -> Option<&'a str>,
    ) -> Node {
        let focused = self.focused_node();
        let base = self.targets.len();
        let t = &self.targets[i];
        let c = t.control;
        let a = c.hit.action;
        let (name, kind) = t
            .description
            .as_ref()
            .expect("begin with accessibility enabled");
        let clip = if fixed(a) || c.layer.is_some() || c.viewport.clip.is_some() {
            f32::NEG_INFINITY
        } else {
            self.clip_top
        };
        let mut node = Node::new(
            self.automation_id(i, key),
            name.clone(),
            kind.clone(),
            c.viewport.intersect(c.hit.area),
            clip,
            focused == Some(c.id),
        )
        .with_target(i)
        .with_identity(c.id.bits())
        .with_focusable(
            !t.passive && (self.layers.admits(c.layer) || self.active_trigger() == Some(c.id)),
        )
        .with_help(help(a).unwrap_or_default());
        node.editor.clone_from(&t.editor);
        node.item = t.item;
        if let Some(index) = t.semantic_parent.or_else(|| t.group.map(|i| base + i)) {
            node = node.with_parent(index);
        }
        node
    }
    pub fn semantic_nodes<'a>(
        &self,
        key: impl Fn(A) -> String,
        fixed: impl Fn(A) -> bool,
        help: impl Fn(A) -> Option<&'a str>,
    ) -> Vec<Node> {
        let base = self.targets.len();
        let mut nodes = Vec::with_capacity(base + self.regions.len());
        nodes.extend((0..base).map(|i| self.semantic_target(i, &key, &fixed, &help)));
        for g in &self.regions {
            let mut node = Node::container(
                format!("{}/{}", g.key.0, g.key.1),
                g.name.clone(),
                g.role,
                Rect::default(),
                0.,
            )
            .with_identity(g.id.bits());
            node.collection = g.collection;
            if let Some(index) = g.parent {
                node = node.with_parent(base + index);
            }
            nodes.push(node);
        }
        nodes
    }
}
impl<A: Copy + PartialEq, P: Copy + PartialEq> WidgetContext<'_, A, P> {
    /// A named logical group, independent of the visual layout.
    pub fn group_scope<R>(
        &mut self,
        key: impl Into<Key>,
        name: &str,
        role: Container,
        body: impl FnOnce(&mut Self) -> R,
    ) -> R {
        self.input.begin_region(key.into(), name, role);
        let result = body(self);
        self.input.end_region();
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        layers::Policy,
        uia::{Kind, Request},
    };

    #[test]
    fn modal_requests_cannot_invoke_even_the_dialog_opener() {
        let mut input = WindowRuntime::<u8>::default();
        input.begin_pass(true);
        input.register(Rect::default(), 1, || ("Open".into(), Kind::Button));
        let owner = input.node_at(0).unwrap();
        input.open_layer(owner, Policy::DIALOG);
        input.layer(owner, |input| {
            input.register(Rect::default(), 1, || ("Save".into(), Kind::Button));
        });
        input.end_pass();
        for req in [
            Request::Activate,
            Request::Focus,
            Request::Scroll,
            Request::Text("value".into()),
            Request::Set(1),
        ] {
            assert!(input.apply_request(0, req, false).is_none());
        }
        assert!(input.apply_request(1, Request::Activate, true).is_some());
        assert_eq!(input.focused_node(), input.node_at(1));
        assert_eq!(input.targets_for(1), input.node_at(1));
    }

    #[test]
    fn automation_distinguishes_focus_scroll_and_invocation_with_shared_actions() {
        let mut input = WindowRuntime::<u8>::default();
        input.begin_pass(true);
        input.group("files", "Files", Container::List, |input| {
            for name in ["First", "Second"] {
                input.register_keyed(name, Rect::default(), 1, || (name.into(), Kind::Button));
            }
        });
        input.passive(Rect::default(), 2, || ("Status".into(), Kind::Label));
        input.end_pass();
        let first = input.node_at(0);
        let second = input.node_at(1);
        input.apply_request(0, Request::Focus, false).unwrap();
        assert_eq!(input.focused_node(), first);
        assert!(input.apply_request(2, Request::Focus, true).is_none());
        let (hit, _) = input.apply_request(2, Request::Scroll, true).unwrap();
        assert_eq!(hit.action, 2);
        assert_eq!(input.focused_node(), first);

        // An invocation without focus still addresses the requested instance.
        input.apply_request(1, Request::Activate, false).unwrap();
        assert_eq!(input.targets_for(1), second);
        assert_eq!(input.focused_node(), first);
        assert_eq!(input.targets_for(1), first);
        input.apply_request(1, Request::Activate, true).unwrap();
        let nodes = input.semantic_nodes(|a| a.to_string(), |_| false, |_| None);
        let focused: Vec<_> = nodes
            .iter()
            .filter(|n| n.focused())
            .map(Node::name)
            .collect();
        assert_eq!(focused, ["Second"]);
    }
}
