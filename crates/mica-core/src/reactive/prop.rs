//! Values and signal reads share one property protocol. Only live values
//! allocate a subscription. A compound property owns its branch caches for
//! exactly one mount, even when the surrounding component stays alive.

use super::{Memo, Runtime, Scope, Signal};
use crate::Key;
use std::{borrow::Cow, rc::Rc};
use windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F as Color;

type Read<T> = Box<dyn FnMut() -> T>;

trait Expression<T> {
    fn read(&mut self) -> T;
    fn mount(self: Box<Self>, runtime: &Runtime) -> Read<T>;
}

impl<T, F: FnMut() -> T + 'static> Expression<T> for F {
    fn read(&mut self) -> T {
        self()
    }
    fn mount(self: Box<Self>, _: &Runtime) -> Read<T> {
        self
    }
}

struct Map<T, F>(Box<dyn Expression<T>>, F);

impl<T: 'static, U, F: FnMut(T) -> U + 'static> Expression<U> for Map<T, F> {
    fn read(&mut self) -> U {
        (self.1)(self.0.read())
    }
    fn mount(self: Box<Self>, runtime: &Runtime) -> Read<U> {
        let Self(source, mut map) = *self;
        let mut read = source.mount(runtime);
        Box::new(move || map(read()))
    }
}

struct Pair<T, U>(Box<dyn Expression<T>>, Box<dyn Expression<U>>);

impl<T: Clone + PartialEq + 'static, U: Clone + PartialEq + 'static> Expression<(T, U)>
    for Pair<T, U>
{
    fn read(&mut self) -> (T, U) {
        (self.0.read(), self.1.read())
    }
    fn mount(self: Box<Self>, runtime: &Runtime) -> Read<(T, U)> {
        let Self(a, b) = *self;
        let owner = runtime.scope();
        let a = owner.memo(a.mount(runtime));
        let b = owner.memo(b.mount(runtime));
        Box::new(move || {
            // Keep the memo jobs alive until the binding itself is replaced.
            let _owner = &owner;
            (a.get(), b.get())
        })
    }
}

enum Source<T> {
    Value(T),
    Read(Box<dyn Expression<T>>),
}

/// A declaration consumed by a single component. Reads should be pure, as
/// measurement may query the declaration before a subscription is mounted.
pub struct Prop<T> {
    key: Option<Key>,
    source: Source<T>,
}

impl<T: 'static> Prop<T> {
    pub fn value(value: T) -> Self {
        Self {
            key: None,
            source: Source::Value(value),
        }
    }
    pub fn derive(read: impl FnMut() -> T + 'static) -> Self {
        Self {
            key: None,
            source: Source::Read(Box::new(read)),
        }
    }
    pub fn key(&self) -> Option<Key> {
        self.key
    }
    pub fn keyed(mut self, key: impl Into<Key>) -> Self {
        self.key = Some(key.into());
        self
    }
    /// Extract the fast path without running an expression.
    pub fn into_static(self) -> Result<T, Self> {
        match self.source {
            Source::Value(value) => Ok(value),
            Source::Read(_) => Err(self),
        }
    }
    /// Evaluate immediately in the current tracking context.
    pub fn get(&mut self) -> T
    where
        T: Clone,
    {
        match &mut self.source {
            Source::Value(value) => value.clone(),
            Source::Read(expression) => expression.read(),
        }
    }
    /// Turn this declaration into a read callback for a binding or memo.
    pub fn mount(self, scope: &Scope) -> impl FnMut() -> T + 'static
    where
        T: Clone,
    {
        match self.source {
            Source::Value(value) => Box::new(move || value.clone()) as Read<T>,
            Source::Read(expression) => expression.mount(scope.runtime()),
        }
    }
    pub fn map<U: 'static>(self, mut f: impl FnMut(T) -> U + 'static) -> Prop<U> {
        Prop {
            key: self.key,
            source: match self.source {
                Source::Value(value) => Source::Value(f(value)),
                Source::Read(expr) => Source::Read(Box::new(Map(expr, f))),
            },
        }
    }
    /// Combine properties into one snapshot. The first explicit key identifies
    /// the leaf. Each live branch tracks and refreshes its own dependencies.
    pub fn zip<U: Clone + PartialEq + 'static>(self, other: Prop<U>) -> Prop<(T, U)>
    where
        T: Clone + PartialEq,
    {
        let key = self.key.or(other.key);
        let source = match (self.source, other.source) {
            (Source::Value(a), Source::Value(b)) => Source::Value((a, b)),
            (Source::Read(a), Source::Value(b)) => {
                Source::Read(Box::new(Map(a, move |a| (a, b.clone()))))
            }
            (Source::Value(a), Source::Read(b)) => {
                Source::Read(Box::new(Map(b, move |b| (a.clone(), b))))
            }
            (Source::Read(a), Source::Read(b)) => Source::Read(Box::new(Pair(a, b))),
        };
        Prop { key, source }
    }
}

/// Give a live property a stable identity among its siblings.
pub fn bind<T: 'static>(key: impl Into<Key>, read: impl FnMut() -> T + 'static) -> Prop<T> {
    Prop::derive(read).keyed(key)
}

/// Accepted by property setters. Pass a literal, signal, memo, closure or
/// a precomposed [Prop]. Use [Prop::value] for arbitrary application data.
pub trait IntoProp<T> {
    fn into_prop(self) -> Prop<T>;
}

impl<T: 'static, U: Into<T> + 'static> IntoProp<T> for Prop<U> {
    fn into_prop(self) -> Prop<T> {
        self.map(Into::into)
    }
}

impl<T: 'static, U: Into<T> + 'static, F: FnMut() -> U + 'static> IntoProp<T> for F {
    fn into_prop(mut self) -> Prop<T> {
        Prop::derive(move || self().into())
    }
}

macro_rules! reactive {
    ($source:ident) => {
        impl<T: 'static, U: Clone + Into<T> + 'static> IntoProp<T> for $source<U> {
            fn into_prop(self) -> Prop<T> {
                Prop::derive(move || self.get().into())
            }
        }
        impl<T: 'static, U: Clone + Into<T> + 'static> IntoProp<T> for &$source<U> {
            fn into_prop(self) -> Prop<T> {
                self.clone().into_prop()
            }
        }
    };
}
reactive!(Signal);
reactive!(Memo);

macro_rules! literals {
    ($($src:ty => $dst:ty),* $(,)?) => {$(
        impl IntoProp<$dst> for $src {
            fn into_prop(self) -> Prop<$dst> {
                Prop::value(self.into())
            }
        }
    )*}
}
literals! {
    Color => Color, bool => bool, bool => Option<bool>, Option<bool> => Option<bool>,
    i32 => i32, f32 => f32, usize => usize, u8 => u8,
    &str => Rc<str>, String => Rc<str>, Rc<str> => Rc<str>, Cow<'_,str> => Rc<str>,
}
impl IntoProp<Rc<str>> for &String {
    fn into_prop(self) -> Prop<Rc<str>> {
        self.as_str().into_prop()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[test]
    fn branch_dependencies_follow_the_latest_read_and_retire_with_the_binding() {
        let rt = Runtime::new();
        let owner = rt.scope();
        let enabled = rt.signal(true);
        let local = rt.signal(20);
        let backup = rt.signal(25);
        let suffix = rt.signal("px");
        let delivered = Rc::new(RefCell::new(Vec::new()));
        let token = Rc::new(());
        let weak = Rc::downgrade(&token);
        let width = bind("width", {
            let (enabled, local, backup) = (enabled.clone(), local.clone(), backup.clone());
            move || {
                let _owned = &token;
                if enabled.get() {
                    local.get()
                } else {
                    backup.get()
                }
            }
        });
        let units: Prop<Rc<str>> = (&suffix).into_prop();
        let text = width.zip(units).map(|(n, u)| format!("{n} {u}"));
        assert_eq!(text.key(), Some("width".into()));
        let binding = owner.bind(text.mount(&owner), {
            let delivered = delivered.clone();
            move |value| delivered.borrow_mut().push(value)
        });
        rt.batch(|| {
            local.set(12);
            suffix.set("pt");
        });
        enabled.set(false);
        local.set(999);
        assert!(local.source.observers.borrow().is_empty());
        assert_eq!(*delivered.borrow(), ["20 px", "12 pt", "25 pt"]);
        binding.dispose();
        assert!(weak.upgrade().is_none());
        assert!(backup.source.observers.borrow().is_empty());
        assert!(suffix.source.observers.borrow().is_empty());
    }

    #[test]
    fn literals_fold_without_jobs_and_memos_filter_unchanged_derived_results() {
        let fixed = Prop::value(10).zip(Prop::value(3)).map(|(a, b)| a * b);
        assert_eq!(fixed.into_static().ok(), Some(30));
        let rt = Runtime::new();
        let owner = rt.scope();
        let source = rt.signal(0);
        let positive = owner.memo({
            let source = source.clone();
            move || source.get() > 0
        });
        let field: Prop<Option<bool>> = (&positive).into_prop();
        let field = Prop::value("checked").zip(field);
        let delivered = Rc::new(RefCell::new(Vec::new()));
        owner.bind(field.mount(&owner), {
            let delivered = delivered.clone();
            move |pair| delivered.borrow_mut().push(pair)
        });
        source.set(1);
        source.set(2);
        assert_eq!(
            *delivered.borrow(),
            [("checked", Some(false)), ("checked", Some(true))]
        );
    }
}
