//! Operating-system services for LawyerX.
//!
//! Each OS gets one module exposing the same function names. The app calls
//! `lx_platform::os::...` and never names an OS itself. Only the Windows module is
//! implemented and verified today; see docs/platforms.md for the state of the others.

pub mod types;
pub use types::{MonitorInfo, WindowInfo};

#[cfg(windows)]
pub mod win;
#[cfg(windows)]
pub use win as os;
