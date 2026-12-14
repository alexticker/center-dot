//! Fluent defaults for the native and offscreen hosts.
pub mod window {
    pub use mica_core::window::{Application, Context, Event, HintPainter, ToolTip};
    pub fn run<T: Application>(app: T) -> windows_core::Result<()> {
        run_many([app])
    }
    pub fn run_many<T: Application>(apps: impl IntoIterator<Item = T>) -> windows_core::Result<()> {
        mica_core::window::run_with(
            apps,
            mica_core::window::Appearance {
                palette: crate::theme::current_palette,
                hint: Some(crate::tooltip::painter),
            },
        )
    }
}

/// Headless applications use the same Fluent resources as the native host.
pub mod testing {
    pub use mica_core::testing::{SemanticChanges, Snapshot};
    pub struct Fluent;
    impl mica_core::testing::TestTheme for Fluent {
        fn palette() -> crate::theme::ThemePalette {
            crate::theme::standard(false, crate::rgb(0x005fb8))
        }
    }
    pub type TestApp<A, M = (), P = ()> = mica_core::testing::TestHost<A, M, P, Fluent>;
}
