//! Core of ImageDesk: everything the window and the command line share.

pub mod batch;
pub mod document;
pub mod export;
pub mod formats;
pub mod load;
pub mod orientation;
#[cfg(windows)]
pub mod register;
pub mod resize;
mod svg_export;
mod trace;

pub const APP_NAME: &str = "ImageDesk";
