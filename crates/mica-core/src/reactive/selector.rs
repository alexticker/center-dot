use super::{Runtime, Scope, Signal, Source};
use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    hash::Hash,
    rc::Rc,
};

type Entries<K> = Rc<RefCell<HashMap<K, Rc<Source>>>>;

fn read<K: Clone + Eq + Hash + 'static>(runtime: &Runtime, entries: &Entries<K>, key: K) {
    if !runtime.tracking() {
        return;
    }
    let weak = Rc::downgrade(entries);
    let mut entries = entries.borrow_mut();
    let source = entries.entry(key.clone()).or_insert_with(|| {
        let source = Source::default();
        let _ = source.unobserved.set(Box::new(move || {
            if let Some(entries) = weak.upgrade() {
                entries.borrow_mut().remove(&key);
            }
        }));
        Rc::new(source)
    });
    runtime.track(source);
}

fn changed<K: Eq + Hash>(rt: &Runtime, entries: &Entries<K>, key: &K) {
    if let Some(src) = entries.borrow().get(key) {
        src.version.set(src.version.get().wrapping_add(1));
        rt.notify(src);
    }
}

/// A selection shared by mounted rows. Only keys whose membership changes
/// notify subscribers. Create one selector for the whole collection.
#[derive(Clone)]
pub struct Selector<K> {
    signal: Signal<K>,
    entries: Entries<K>,
}

impl<K: Clone + Eq + Hash + 'static> Selector<K> {
    pub fn is(&self, key: K) -> bool {
        let selected = *self.signal.value.borrow().as_ref() == key;
        read(&self.signal.runtime, &self.entries, key);
        selected
    }
    pub fn subscribed_keys(&self) -> usize {
        self.entries.borrow().len()
    }
}

/// Keyed membership of a multi-selection.
#[derive(Clone)]
pub struct SetSelector<K> {
    signal: Signal<HashSet<K>>,
    entries: Entries<K>,
}

impl<K: Clone + Eq + Hash + 'static> SetSelector<K> {
    pub fn contains(&self, key: K) -> bool {
        let selected = self.signal.value.borrow().contains(&key);
        read(&self.signal.runtime, &self.entries, key);
        selected
    }
}

impl Scope {
    pub fn selector<K: Clone + Eq + Hash + 'static>(&self, signal: Signal<K>) -> Selector<K> {
        let entries = self.select(&signal, |old, new, dirty| {
            if old != new {
                dirty(old);
                dirty(new);
            }
        });
        Selector { signal, entries }
    }

    pub fn set_selector<K: Clone + Eq + Hash + 'static>(
        &self,
        signal: Signal<HashSet<K>>,
    ) -> SetSelector<K> {
        let entries = self.select(&signal, |old, new, dirty| {
            old.symmetric_difference(new).for_each(dirty);
        });
        SetSelector { signal, entries }
    }

    fn select<T: 'static, K: Eq + Hash + 'static>(
        &self,
        signal: &Signal<T>,
        diff: impl Fn(&T, &T, &mut dyn FnMut(&K)) + 'static,
    ) -> Entries<K> {
        assert!(
            Rc::ptr_eq(&signal.runtime.0, &self.runtime.0),
            "selector from a different runtime"
        );
        let source = signal.clone();
        let entries = Entries::default();
        let targets = entries.clone();
        let mut previous = source.value.borrow().clone();
        // This job forwards invalidations only. Subscribers supply the damage.
        self.start(
            super::Output::Selector,
            Box::new(move || {
                source.runtime.track(&source.source);
                let now = source.value.borrow().clone();
                if !Rc::ptr_eq(&previous, &now) {
                    diff(&previous, &now, &mut |key| {
                        changed(&source.runtime, &targets, key)
                    });
                    previous = now;
                }
                false
            }),
        );
        entries
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    #[test]
    fn pulling_a_memo_in_a_batch_refreshes_only_changed_members_without_running_effects() {
        let rt = Runtime::new();
        let scope = rt.scope();
        let current = rt.signal(1);
        let selected = scope.selector(current.clone());
        let runs = Rc::new(Cell::new(0));
        let fixed = scope.memo({
            let selected = selected.clone();
            let runs = runs.clone();
            move || {
                runs.set(runs.get() + 1);
                selected.is(3)
            }
        });
        let first = scope.memo(move || selected.is(1));
        let derived = scope.memo(move || !first.get());
        let log = Rc::new(RefCell::new(vec![]));
        scope.effect({
            let log = log.clone();
            let derived = derived.clone();
            move || log.borrow_mut().push(derived.get())
        });
        rt.batch(|| {
            current.set(2);
            assert!(derived.get());
            assert!(!fixed.peek());
            assert_eq!(runs.get(), 1);
            assert_eq!(&*log.borrow(), &[false]);
        });
        assert_eq!(&*log.borrow(), &[false, true]);
    }

    #[test]
    fn nested_batch_peek_observes_set_additions_and_removals_before_effect_delivery() {
        let rt = Runtime::new();
        let scope = rt.scope();
        let current = rt.signal(HashSet::from([1, 2]));
        let selected = scope.set_selector(current.clone());
        let pair = scope.memo(move || (selected.contains(1), selected.contains(3)));
        rt.batch(|| {
            current.set(HashSet::from([2, 3]));
            assert_eq!(pair.peek(), (false, true));
            rt.batch(|| {
                current.update(|set| {
                    set.insert(1);
                });
                assert_eq!(pair.get(), (true, true));
            });
            current.set(HashSet::new());
        });
        assert_eq!(pair.get(), (false, false));
    }

    #[test]
    fn only_changed_keys_run_and_disposed_rows_leave_no_entries() {
        let rt = Runtime::new();
        let owner = rt.scope();
        let signal = rt.signal(0);
        let selected = owner.selector(signal.clone());
        let reads = Rc::new(Cell::new(0));
        let rows = rt.scope();
        for i in 0..1000 {
            let (s, r) = (selected.clone(), reads.clone());
            rows.bind(
                move || {
                    r.set(r.get() + 1);
                    s.is(i)
                },
                |_| {},
            );
        }
        assert_eq!(selected.subscribed_keys(), 1000);
        for k in [3, 7] {
            reads.set(0);
            rt.batch(|| {
                signal.set(8);
                signal.set(k);
            });
            signal.set(k);
            assert_eq!(reads.get(), 2);
        }
        rows.dispose();
        assert_eq!(selected.subscribed_keys(), 0);
        assert!(selected.is(7));
        assert_eq!(selected.subscribed_keys(), 0);
    }

    #[test]
    fn multiple_selection_tracks_symmetric_difference_and_reads_are_coherent() {
        let rt = Runtime::new();
        let owner = rt.scope();
        let selection = rt.signal(HashSet::from([1, 2]));
        let s = owner.set_selector(selection.clone());
        let log = Rc::new(RefCell::new(Vec::new()));
        for i in 1..=3 {
            let (s, log) = (s.clone(), log.clone());
            owner.effect(move || {
                s.contains(i);
                log.borrow_mut().push(i);
            });
        }
        log.borrow_mut().clear();
        selection.set(HashSet::from([2, 3]));
        log.borrow_mut().sort();
        assert_eq!(*log.borrow(), [1, 3]);
        let input = rt.signal(0);
        let is = owner.selector(input.clone());
        let value = input.clone();
        owner.effect(move || assert_eq!(is.is(1), value.get() == 1));
        input.set(1);
        input.set(2);
    }
}
