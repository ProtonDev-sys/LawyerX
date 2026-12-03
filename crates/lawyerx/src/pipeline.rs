//! What happens to a capture after the pixels exist.
//!
//! The capture type and file naming. The slow work that follows a capture (encoding,
//! saving, indexing, uploading) lives in `services`.

use lx_core::{Bitmap, Rect};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// A finished capture and what is known about where it came from.
#[derive(Clone, Debug)]
pub struct Capture {
    pub bitmap: Arc<Bitmap>,
    /// Source rectangle on the virtual desktop.
    pub rect: Rect,
    /// Application and window title that were in front when capture started.
    pub app: String,
    pub title: String,
}

/// `LawyerX 2026-12-03 14.22.05.png`, sorted naturally by time in any file manager.
pub fn file_name(now: chrono::DateTime<chrono::Local>) -> String {
    format!("LawyerX {}.png", now.format("%Y-%m-%d %H.%M.%S"))
}

/// Picks a path in `dir` that does not exist yet (two captures in one second get " (2)").
pub fn unique_path(dir: &Path, name: &str) -> PathBuf {
    let first = dir.join(name);
    if !first.exists() {
        return first;
    }
    let (stem, ext) = name.rsplit_once('.').unwrap_or((name, "png"));
    (2..).map(|n| dir.join(format!("{stem} ({n}).{ext}"))).find(|p| !p.exists()).unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn file_names_sort_by_time() {
        let a = file_name(chrono::Local.with_ymd_and_hms(2026, 12, 3, 9, 5, 7).unwrap());
        let b = file_name(chrono::Local.with_ymd_and_hms(2026, 12, 3, 14, 22, 5).unwrap());
        assert_eq!(a, "LawyerX 2026-12-03 09.05.07.png");
        assert!(a < b);
    }

    #[test]
    fn unique_path_avoids_collisions() {
        let dir = std::env::temp_dir().join(format!("lx-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p1 = unique_path(&dir, "a.png");
        std::fs::write(&p1, b"x").unwrap();
        let p2 = unique_path(&dir, "a.png");
        assert_eq!(p2.file_name().unwrap(), "a (2).png");
        std::fs::write(&p2, b"x").unwrap();
        assert_eq!(unique_path(&dir, "a.png").file_name().unwrap(), "a (3).png");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
