use super::Element;
use crate::IntoElement;
use std::{collections::HashMap, hash::Hash, rc::Rc};

/// One lazy, single-use piece of borrowed content. An unused slot does not
/// declare children, mount subscriptions or contribute semantics.
pub struct Slot<'a, A, P = ()>(Box<dyn FnOnce() -> Element<'a, A, P> + 'a>);
impl<'a, A: 'a, P: 'a> Slot<'a, A, P> {
    pub fn new(content: impl FnOnce() -> Element<'a, A, P> + 'a) -> Self {
        Self(Box::new(content))
    }
    pub fn content(child: impl IntoElement<'a, A, P> + 'a) -> Self {
        Self::new(move || child.into_element())
    }
}
impl<'a, A, P> IntoElement<'a, A, P> for Slot<'a, A, P> {
    fn into_element(self) -> Element<'a, A, P> {
        (self.0)()
    }
}

/// Name insertion points with an enum, so a misspelled slot is a compile-time
/// error. Each override can be consumed at most once.
pub struct Slots<'a, K, A, P = ()>(HashMap<K, Slot<'a, A, P>>);
impl<K, A, P> Default for Slots<'_, K, A, P> {
    fn default() -> Self {
        Self(HashMap::new())
    }
}
impl<'a, K: Eq + Hash, A: 'a, P: 'a> Slots<'a, K, A, P> {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn with(mut self, name: K, build: impl FnOnce() -> Element<'a, A, P> + 'a) -> Self {
        self.0.insert(name, Slot::new(build));
        self
    }
    pub fn take(&mut self, name: K) -> Option<Element<'a, A, P>> {
        self.0.remove(&name).map(IntoElement::into_element)
    }
    pub fn resolve(
        &mut self,
        name: K,
        fallback: impl FnOnce() -> Element<'a, A, P>,
    ) -> Element<'a, A, P> {
        self.take(name).unwrap_or_else(fallback)
    }
}

type Factory<'a, T, A, P> = dyn for<'b> Fn(&'b T) -> Element<'b, A, P> + 'a;
/// Reusable template for model data. A realization can borrow its item, so
/// building a row never requires a clone of the entire application model.
pub struct Template<'a, T, A, P = ()>(Rc<Factory<'a, T, A, P>>);
impl<T, A, P> Clone for Template<'_, T, A, P> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}
impl<'a, T, A, P> Template<'a, T, A, P> {
    pub fn new(build: impl for<'b> Fn(&'b T) -> Element<'b, A, P> + 'a) -> Self {
        Self(Rc::new(build))
    }
    pub fn render<'b>(&self, item: &'b T) -> Element<'b, A, P> {
        (self.0)(item)
    }
}
