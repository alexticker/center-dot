//! Native windows with the Fluent palette and tooltip painter.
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
