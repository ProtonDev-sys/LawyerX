use lx_core::Rect;

/// One display, in physical pixels of the virtual desktop.
#[derive(Clone, Debug, PartialEq)]
pub struct MonitorInfo {
    /// Stable OS name of the output, e.g. `\\.\DISPLAY1`.
    pub id: String,
    pub rect: Rect,
    /// UI scale: 1.0 at 96 dpi, 1.25 at 120 dpi, and so on.
    pub scale: f32,
    pub primary: bool,
    /// True when the display is currently in an HDR colour space.
    pub hdr: bool,
    pub refresh_hz: f32,
}

/// A top-level window, as needed for snapping and for labelling captures.
#[derive(Clone, Debug, PartialEq)]
pub struct WindowInfo {
    pub id: u64,
    /// Visible frame bounds (without the invisible resize border), physical pixels.
    pub rect: Rect,
    pub title: String,
    /// Executable name without path, e.g. `chrome.exe`.
    pub app: String,
    pub pid: u32,
}
