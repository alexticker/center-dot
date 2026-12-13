//! Windows integration shared by the optional host and custom message loops.
pub(crate) mod backdrop;
pub(crate) mod clipboard;
pub(crate) mod color_dialog;
pub mod dialog;
pub mod ime;
mod pointer;
pub(crate) use pointer::NativeCapture;
pub mod popup;
pub mod uia;
pub(crate) mod wake;
pub mod window;

#[cfg(test)]
mod tests;
