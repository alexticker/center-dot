//! Headless applications use the same Fluent resources as the native host.
pub use mica_core::testing::{SemanticChanges, Snapshot};

pub struct Fluent;

impl mica_core::testing::TestTheme for Fluent {
    fn palette() -> crate::theme::ThemePalette {
        crate::theme::standard(false, crate::rgb(0x005fb8))
    }
}

pub type TestApp<A, M = (), P = ()> = mica_core::testing::TestHost<A, M, P, Fluent>;
