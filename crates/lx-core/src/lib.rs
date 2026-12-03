//! LawyerX core. Nothing in this crate touches an operating-system API, so all of it
//! is unit-testable on any platform.

pub mod bitmap;
pub mod encode;
pub mod geom;

pub use bitmap::Bitmap;
pub use geom::{Point, Rect};
