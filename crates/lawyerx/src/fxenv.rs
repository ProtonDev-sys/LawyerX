//! What ShareX's image effects need from the system, for `lx_core::effects`: fonts by family
//! (the file Windows matches), image files and folders behind ShareX's path safety checks
//! (ImageEffectPathHelpers.cs), and the name parser for text (`%width`, `%height`, dates).

use lx_core::effects::Env;
use lx_core::Bitmap;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

type FontKey = (String, bool, bool);
type FontFile = Option<(Arc<Vec<u8>>, u32)>;

#[derive(Default)]
pub struct HostEnv {
    fonts: Mutex<HashMap<FontKey, FontFile>>,
}

/// The one host the effects share (fonts are read once).
pub fn env() -> Arc<HostEnv> {
    static E: OnceLock<Arc<HostEnv>> = OnceLock::new();
    E.get_or_init(|| Arc::new(HostEnv::default())).clone()
}

/// ShareX's image effects folder (AppPaths.ImageEffectsFolder): `<home>/ImageEffects`.
pub fn effects_folder() -> PathBuf {
    crate::settings::home().join("ImageEffects")
}

/// A UNC or device path (`\\server\share`, `\\?\`, `//x`).
fn remote_or_device(p: &str) -> bool {
    let p = p.trim();
    p.is_empty() || p.starts_with(r"\\") || p.starts_with("//")
}

/// A folder on the way (or the file itself) is a symbolic link or junction.
fn has_reparse_point(p: &Path, folder: bool) -> bool {
    let mut at = if folder { Some(p) } else { p.parent() };
    while let Some(d) = at {
        if std::fs::symlink_metadata(d).is_ok_and(|m| m.file_type().is_symlink()) {
            return true;
        }
        at = d.parent();
    }
    !folder && std::fs::symlink_metadata(p).is_ok_and(|m| m.file_type().is_symlink())
}

/// ImageEffectPathHelpers.TryGetSafeLocalPath: environment variables expanded, `file://`
/// URIs made local, UNC and device paths refused, relative paths from the program's folder,
/// and no symbolic links or junctions on the way.
pub fn safe_path(path: &str, folder: bool) -> Option<PathBuf> {
    if path.trim().is_empty() {
        return None;
    }
    let mut p = expand_vars(path.trim());
    if let Some(rest) = p.strip_prefix("file:///") {
        p = rest.replace('/', "\\");
    } else if p.contains("://") {
        // Other URIs (file://server/..., http://...) are not local files.
        return None;
    }
    if remote_or_device(&p) {
        return None;
    }
    let mut pb = PathBuf::from(&p);
    if !pb.is_absolute() {
        let base = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf)).unwrap_or_default();
        pb = base.join(pb);
    }
    let full = std::path::absolute(&pb).ok()?;
    if remote_or_device(&full.to_string_lossy()) || has_reparse_point(&full, folder) {
        return None;
    }
    Some(full)
}

/// `%VAR%` environment variables.
fn expand_vars(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(a) = rest.find('%') {
        out.push_str(&rest[..a]);
        let after = &rest[a + 1..];
        match after.find('%') {
            Some(b) => {
                let name = &after[..b];
                match std::env::var(name) {
                    Ok(v) if !name.is_empty() => out.push_str(&v),
                    _ => {
                        out.push('%');
                        out.push_str(name);
                        out.push('%');
                    }
                }
                rest = &after[b + 1..];
            }
            None => {
                out.push_str(&rest[a..]);
                rest = "";
            }
        }
    }
    out.push_str(rest);
    out
}

/// ImageEffectPathHelpers.IsPathInFolder.
pub fn is_in_folder(path: &str, folder: &Path) -> bool {
    let (Some(p), Some(f)) = (safe_path(path, false), safe_path(&folder.to_string_lossy(), true)) else { return false };
    let (p, f) = (p.to_string_lossy().trim_end_matches('\\').to_lowercase(), f.to_string_lossy().trim_end_matches('\\').to_lowercase());
    p == f || p.starts_with(&format!("{f}\\"))
}

impl Env for HostEnv {
    fn font(&self, family: &str, bold: bool, italic: bool) -> Option<(Arc<Vec<u8>>, u32)> {
        let key = (family.to_lowercase(), bold, italic);
        if let Some(v) = self.fonts.lock().ok()?.get(&key) {
            return v.clone();
        }
        let found = lx_platform::os::fonts::font_file(family, bold, italic).map(|(d, i)| (Arc::new(d), i));
        if let Ok(mut m) = self.fonts.lock() {
            m.insert(key, found.clone());
        }
        found
    }

    fn load_image(&self, path: &str) -> Option<Bitmap> {
        let p = safe_path(path, false)?;
        if !p.is_file() {
            return None;
        }
        lx_platform::os::image::load(&p).ok()
    }

    fn image_files(&self, folder: &str) -> Vec<String> {
        let Some(dir) = safe_path(folder, true).filter(|d| d.is_dir()) else { return Vec::new() };
        let Ok(rd) = std::fs::read_dir(&dir) else { return Vec::new() };
        let mut out: Vec<String> = rd
            .filter_map(Result::ok)
            .map(|e| e.path())
            .filter(|p| p.is_file() && p.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("png") || e.eq_ignore_ascii_case("jpg")))
            .map(|p| p.to_string_lossy().into_owned())
            .collect();
        out.sort();
        out
    }

    fn expand_text(&self, text: &str, width: u32, height: u32) -> String {
        let t = text.replace("%width", &width.to_string()).replace("%height", &height.to_string());
        crate::pipeline::expand_pattern(&t, chrono::Local::now(), "", "")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unsafe_paths_are_refused() {
        assert!(safe_path(r"\\server\share\a.png", false).is_none());
        assert!(safe_path(r"\\?\C:\a.png", false).is_none());
        assert!(safe_path("https://example.com/a.png", false).is_none());
        assert!(safe_path("file://server/a.png", false).is_none());
        assert_eq!(safe_path("file:///C:/x/a.png", false).unwrap(), PathBuf::from(r"C:\x\a.png"));
        assert!(safe_path("", false).is_none());
        let f = Path::new(r"C:\fx");
        assert!(is_in_folder(r"C:\fx\set\a.png", f));
        assert!(is_in_folder(r"C:\FX\a.png", f));
        assert!(!is_in_folder(r"C:\fxother\a.png", f));
        assert!(!is_in_folder(r"C:\fx\..\a.png", f));
    }

    #[test]
    fn fonts_come_from_windows() {
        let e = HostEnv::default();
        let Some((data, _)) = e.font("Arial", false, false) else { return };
        assert!(data.len() > 10_000);
        assert!(e.font("Arial", true, false).is_some());
        // A collection face (Cambria Math lives in cambria.ttc) is found by its index.
        if let Some((d, i)) = e.font("Cambria Math", false, false) {
            assert!(&d[..4] == b"ttcf" && i < 4, "face {i}");
        }
    }
}
