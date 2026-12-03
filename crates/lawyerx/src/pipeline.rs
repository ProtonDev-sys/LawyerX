//! What happens to a capture after the pixels exist.
//!
//! Ordering is deliberate. The clipboard gets the image synchronously, because that is
//! what the user is waiting for. Everything slower (PNG encoding, the disk write) runs
//! on a worker thread and reports back through the event loop.

use crate::app::UserEvent;
use lx_core::{encode, Bitmap, Rect};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;
use winit::event_loop::EventLoopProxy;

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

/// Encodes and writes the capture on a worker thread. The encoded PNG is also handed
/// to the clipboard so a later paste of the "PNG" format costs nothing.
pub fn save_async(bitmap: Arc<Bitmap>, dir: PathBuf, clipboard_generation: Option<u64>, proxy: EventLoopProxy<UserEvent>) {
    std::thread::Builder::new()
        .name("lx-save".into())
        .spawn(move || {
            let t = Instant::now();
            let result = (|| -> Result<PathBuf, String> {
                let png = Arc::new(encode::png_bytes(&bitmap, encode::PngEffort::Fast).map_err(|e| e.to_string())?);
                if let Some(generation) = clipboard_generation {
                    lx_platform::os::clipboard::provide_png(generation, png.clone());
                }
                let month = chrono::Local::now().format("%Y-%m").to_string();
                let dir = dir.join(month);
                std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
                let path = unique_path(&dir, &file_name(chrono::Local::now()));
                std::fs::write(&path, png.as_slice()).map_err(|e| format!("{}: {e}", path.display()))?;
                Ok(path)
            })();
            let ms = t.elapsed().as_secs_f64() * 1000.0;
            let _ = proxy.send_event(match result {
                Ok(path) => UserEvent::Saved { path, ms },
                Err(error) => UserEvent::SaveFailed(error),
            });
        })
        .ok();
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
