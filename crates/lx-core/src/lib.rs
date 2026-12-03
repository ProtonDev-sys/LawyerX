//! LawyerX core. Nothing in this crate touches an operating-system API, so all of it
//! is unit-testable on any platform.

pub mod annotate;
pub mod bitmap;
pub mod encode;
pub mod geom;
pub mod gifenc;
pub mod history;
pub mod ocr;
pub mod redact;
pub mod upload;

pub use bitmap::Bitmap;
pub use geom::{Point, Rect};
