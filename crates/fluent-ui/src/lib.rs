pub mod accessibility;
pub mod core;
mod damage;
pub mod reactive;

pub use core::{Key, NodeId};

pub mod draw;
mod foundation;
mod platform;
pub use foundation::{layout, motion, theme, tokens};

pub fn rgb(c: u32) -> windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F {
    crate::theme::rgba((c >> 16) as u8, (c >> 8) as u8, c as u8, 1.)
}

pub mod primitives;
pub use platform::{dialog, ime, uia};
