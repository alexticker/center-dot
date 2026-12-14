//! Incremental leaf protocol. A bound leaf has one semantic target. A change
//! to its data only needs to reproject that target when the layout is stable.
//! The same protocol is available to component libraries and custom controls.
//!
//! A read-only meter can publish its value without a pointer target. Its
//! visual is the fraction computed during projection, reused on repaint.
//!
//! ```
//! use mica_core::{
//!     Element, Surface, draw::fill_rect, element::Rect, layout::{Constraints, Size},
//!     reactive::Signal, rendering::{Interaction, Retained}, uia::Kind,
//! };
//!
//! #[derive(Clone, PartialEq)]
//! struct Meter(u8);
//!
//! impl Retained for Meter {
//!     type Visual = f32;
//!     fn measure(&self, _: Constraints) -> Size { Size::new(120., 8.) }
//!     fn same_layout(&self, _: &Self, _: Constraints) -> bool { true }
//!     fn describe(&self) -> (String, Kind) {
//!         ("Download".into(), Kind::Progress(0, 100, self.0.into()))
//!     }
//!     fn project(&self, _: &mut dyn Interaction) -> f32 {
//!         self.0 as f32 / 100.
//!     }
//!     fn paint(&self, fraction: &f32, surface: Surface<'_>, mut area: Rect) {
//!         area.right = area.left + (area.right - area.left) * *fraction;
//!         fill_rect(surface.rt, area, surface.pal.accent);
//!     }
//! }
//!
//! fn download(progress: Signal<u8>) -> Element<'static, u8> {
//!     Element::bound("download", 1, move || Meter(progress.get().min(100)))
//! }
//! ```
pub mod damage;
mod projection;
pub(crate) mod scene;
#[cfg(test)]
pub(crate) mod tests;

use crate::{
    Surface,
    accessibility::Kind,
    element::Rect,
    input::Drag,
    input::{ButtonState, SliderState, ToggleState},
    layout::{Constraints, Size},
};
pub(crate) use projection::project;

/// State computed for the current input target. Each method samples the
/// existing node's animation tracks, without registering additional targets.
pub trait Interaction {
    fn button(&self) -> ButtonState;
    fn toggle(&mut self, checked: bool) -> ToggleState;
    fn slider(&mut self, value: i32, range: (i32, i32)) -> SliderState;
}

/// Data for [Element::retained](crate::Element::retained) or a reactive
/// [Element::bound](crate::Element::bound) declaration. Equality should
/// include every property affecting layout, interaction, description or paint.
/// The concrete type and key together identify a leaf across full frames.
///
/// A visual is owned by the mounted row. It can be painted more than once
/// when a neighboring update overlaps the row. Keep painting free of side
/// effects and avoid storing resources tied to a particular render target.
pub trait Retained: Clone + PartialEq + 'static {
    type Visual: 'static;

    /// Smallest slot in which the control can be presented. Below this size
    /// it has no visual, input target or automation node. This is independent
    /// of scrolling, which can clip an otherwise valid control.
    const MIN_SIZE: Size = Size {
        width: 0.,
        height: 0.,
    };

    /// Preferred size in DIPs. The engine enforces the constraints.
    fn measure(&self, limits: Constraints) -> Size;

    /// Return true only when this change cannot affect measurement at
    /// these constraints. Otherwise the engine checks the new size.
    fn same_layout(&self, _previous: &Self, _limits: Constraints) -> bool {
        false
    }

    /// A read-only semantic node by default. Return a drag mode for an
    /// interactive target. Changing this mode does not replace the node.
    fn interaction(&self) -> Option<Drag> {
        None
    }

    /// Queried lazily when a description is needed by accessibility or inspection.
    fn describe(&self) -> (String, Kind);

    /// Sample interaction state once per projection, including offscreen rows.
    fn project(&self, state: &mut dyn Interaction) -> Self::Visual;

    fn paint(&self, visual: &Self::Visual, surface: Surface<'_>, area: Rect);
}
