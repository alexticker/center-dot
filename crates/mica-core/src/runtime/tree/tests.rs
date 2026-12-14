use super::{Identity::*, InputRole, Key, Tree};
use std::{any::TypeId, cell::Cell};

#[test]
fn recycling_rejects_stale_and_foreign_handles() {
    let mut tree = Tree::<u8>::default();
    let a = tree.visit(None, Control(1, InputRole::Button));
    tree.begin();
    tree.finish();
    let b = tree.visit(None, Control(1, InputRole::Button));
    assert_eq!(a.slot, b.slot);
    assert!(!tree.contains(a));
    assert!(tree.contains(b));
    let mut other = Tree::<u8>::default();
    assert!(!tree.contains(other.visit(None, Control(1, InputRole::Button))));
}

#[test]
fn stale_and_foreign_handles_cannot_steal_or_replace_mounted_state() {
    let mut tree = Tree::<u8>::default();
    let mount = Component(Key("editor", 0), TypeId::of::<u32>());
    let old = tree.visit(None, mount);
    tree.begin();
    tree.finish();
    let live = tree.visit(None, mount);
    let foreign = Tree::<u8>::default().visit(None, mount);
    for invalid in [old, foreign] {
        assert_eq!(live.slot, invalid.slot);
        tree.put_state(live, Box::new(42u32));
        assert!(tree.take_state::<u32>(invalid).is_none());
        tree.put_state(invalid, Box::new(99u32));
        assert_eq!(tree.take_state::<u32>(live).as_deref(), Some(&42));
    }
}

#[test]
fn repeated_siblings_are_consumed_in_order_across_insertions_and_moves() {
    let mut tree = Tree::<u8>::default();
    let group = Group(Key("list", 0));
    let button = Control(3, InputRole::Button);
    let label = Control(3, InputRole::Passive);
    let [a, b, g, c, h] = [button, button, group, label, group].map(|i| tree.visit(None, i));
    tree.begin();
    tree.visit(None, Named(Key("list", 0)));
    // The old absolute position now points to b, but a is the first occurrence.
    assert_eq!(tree.visit(None, button), a);
    assert_eq!(tree.visit(None, label), c);
    assert_eq!(tree.visit(None, group), g);
    assert_eq!(tree.visit(None, group), h);
    assert_eq!(tree.visit(None, button), b);
    let extra = tree.visit(None, button);
    assert_ne!(extra, b);
    tree.finish();
    assert!(tree.contains(extra));
}

#[test]
fn explicit_names_are_unique_across_all_roles_within_one_parent() {
    let key = Key("row", 3);
    let roles = [
        Named(key),
        Region(key),
        Component(key, TypeId::of::<u8>()),
        Component(key, TypeId::of::<u16>()),
    ];
    for first in roles {
        for second in roles {
            let duplicate = std::panic::catch_unwind(|| {
                let mut tree = Tree::<u8>::default();
                tree.visit(None, first);
                tree.visit(None, second);
            });
            let message = duplicate.unwrap_err().downcast::<String>().unwrap();
            assert!(message.contains("duplicate explicit key") && message.contains("row"));
        }
    }
}

#[test]
fn changing_a_keyed_role_retires_the_old_state_only() {
    let mut tree = Tree::<u8>::default();
    let key = Key("view", 0);
    let old = tree.visit(None, Component(key, TypeId::of::<u32>()));
    tree.put_state(old, Box::new(17u32));
    tree.begin();
    let replacement = tree.visit(None, Region(key));
    tree.finish();
    assert_ne!(replacement, old);
    assert!(!tree.contains(old));
    assert!(tree.take_state::<u32>(replacement).is_none());
    tree.begin();
    assert_eq!(tree.visit(None, Region(key)), replacement);
    tree.finish();
    tree.begin();
    tree.finish();
    assert!(!tree.contains(replacement));
    assert_ne!(tree.visit(None, Region(key)), replacement);
}

#[test]
fn reversing_keyed_rows_keeps_children_local_and_reuses_state() {
    #[derive(Clone, Copy)]
    struct Action<'a>(u64, &'a Cell<usize>);
    impl PartialEq for Action<'_> {
        fn eq(&self, other: &Self) -> bool {
            self.1.set(self.1.get() + 1);
            self.0 == other.0
        }
    }

    let comparisons = Cell::new(0);
    let mut tree = Tree::default();
    let mut rows = Vec::new();
    for i in 0..512 {
        let parent = tree.visit(None, Component(Key("row", i), TypeId::of::<u64>()));
        let label = tree.visit(Some(parent), Named(Key("name", 0)));
        let child = tree.visit(
            Some(parent),
            Control(Action(i, &comparisons), InputRole::Button),
        );
        tree.put_state(parent, Box::new(i));
        rows.push((i, parent, label, child));
    }
    tree.begin();
    for (i, parent, label, child) in rows.into_iter().rev() {
        assert_eq!(
            tree.visit(None, Component(Key("row", i), TypeId::of::<u64>())),
            parent
        );
        assert_eq!(tree.visit(Some(parent), Named(Key("name", 0))), label);
        assert_eq!(
            tree.visit(
                Some(parent),
                Control(Action(i, &comparisons), InputRole::Button)
            ),
            child
        );
        assert_eq!(*tree.take_state::<u64>(parent).unwrap(), i);
    }
    tree.finish();
    assert_eq!(comparisons.get(), 512);
}

#[test]
fn an_empty_parent_does_not_claim_a_recycled_sibling_from_another_chain() {
    let mut tree = Tree::<u8>::default();
    let row = |n| Region(Key("row", n));
    let item = Control(1, InputRole::Button);
    let a = tree.visit(None, row(0));
    let retired = tree.visit(Some(a), item);
    let b = tree.visit(None, row(1));
    tree.begin();
    assert_eq!(tree.visit(None, row(0)), a);
    assert_eq!(tree.visit(None, row(1)), b);
    // A host may start a new pass without finishing the last one explicitly.
    tree.begin();
    assert_eq!(tree.visit(None, row(1)), b);
    let under_b = tree.visit(Some(b), item);
    assert_eq!(retired.slot, under_b.slot);
    assert_ne!(retired, under_b);
    assert_eq!(tree.visit(None, row(0)), a);
    let under_a = tree.visit(Some(a), item);
    assert_ne!(under_a, under_b);
    tree.finish();
    tree.begin();
    for (i, (parent, child)) in [(a, under_a), (b, under_b)].into_iter().enumerate() {
        assert_eq!(tree.visit(None, row(i as u64)), parent);
        assert_eq!(tree.visit(Some(parent), item), child);
        assert_eq!(tree.parent(child), Some(parent));
    }
    tree.finish();
}
