//! Windows controls for Rust with Direct2D, DirectWrite and native UI Automation.
//!
//! Implement [window::Application] and return the window's [Element] tree from
//! [window::Application::view]. Panels measure children in DIPs. The runtime
//! handles drawing, focus, hit testing and accessibility. Application state
//! changes in [window::Application::event].
//!
//! ```no_run
//! use fluent_ui::{
//!     Element, ViewContext, layout::Track,
//!     window::{self, Application, Context, Event},
//! };
//!
//! #[derive(Clone, Copy, Debug, PartialEq)]
//! enum Action { Add }
//!
//! #[derive(Default)]
//! struct Counter(u32);
//!
//! impl Application for Counter {
//!     type Action = Action;
//!     type Page = ();
//!     const TITLE: &'static str = "Counter";
//!
//!     fn view(&mut self, env: ViewContext<Action>) -> Element<'_, Action> {
//!         let count = Element::label(format!("Clicks {}", self.0), 20., env.pal.text_primary);
//!         let add = Element::button("Add one", Action::Add, true);
//!         Element::column(12., [
//!             (Track::content(), count),
//!             (Track::content(), add),
//!         ]).inset([24.; 4])
//!     }
//!
//!     fn event(&mut self, _: &mut Context<Self>, event: Event<Action>) -> bool {
//!         if let Event::Activate(Action::Add) = event {
//!             self.0 = self.0.saturating_add(1);
//!             return true;
//!         }
//!         false
//!     }
//! }
//!
//! fn main() {
//!     window::run(Counter::default()).expect("Window creation failed");
//! }
//! ```
//!
//! Use [Element::key] for siblings that can move. [Element::observe] binds
//! a subtree to a value in a fixed slot. [Element::bound] mounts a
//! [rendering::View] once per key. If changing content should move siblings,
//! place a model-owned [rendering::Scene] in [Element::scene].
//! [testing::TestApp] exercises these bindings and their input behavior
//! without a window. See [window::run_many] for multiple top-level windows.
pub mod accessibility;
mod controls;
pub mod core;
mod damage;
mod diagnostics;
pub use diagnostics::FrameStats;
pub mod element;
pub use element::{Element, ViewContext};
pub mod draw;
pub mod fluent;
mod foundation;
pub mod input;
pub mod layers;
mod platform;
pub mod primitives;
pub mod reactive;
pub mod rendering;
pub mod style;
pub mod testing;
mod ui;

pub use core::{Key, NodeId};
pub use element::Frame;
pub use foundation::{layout, motion, theme, tokens};
pub use input::{Hit, Input, Pointer, WindowRuntime};
pub use platform::{dialog, ime, popup, uia, window};
pub(crate) use ui::Ui;
pub use ui::{Surface, rgb};

pub use controls::collections::ListItem;
pub use controls::color::picker;
pub use controls::commands::CommandItem;
pub use controls::feedback::tooltip;
pub use controls::navigation::{Icon, NavItem, PageLayout, ScrollBar};
pub use controls::repeater::ItemsRepeater;
pub use controls::settings::{DETAIL, ROW, SettingsCard, SettingsGroup, ToggleCard};
pub use controls::suggest::{AutoSuggestBox, SuggestionKey, SuggestionStatus};
pub use controls::teaching::TeachingTip;
pub use controls::{ButtonContent, ShortcutButtons, ToggleLabels};
pub use controls::{
    collections, color, commands, feedback, navigation, number, search, settings, text,
};

// Keep existing clients building while new code imports by component family.
#[doc(hidden)]
pub mod extras {
    pub use crate::collections::{GridViewport, ListViewport, TreeItem};
    pub use crate::feedback::{Badge, InfoBar, Progress, Severity};
    pub use crate::navigation::Tab;
}
