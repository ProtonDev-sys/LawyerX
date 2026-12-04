//! The image work behind ShareX's image tools (ShareX.Tools: Image combiner, splitter,
//! resizer, converter, thumbnailer, watermark, Icon converter, Image comparer). Spec:
//! docs/port/image-tools-spec.md. Everything here is pure: bitmaps in, bitmaps or bytes out.

pub mod compare;
pub mod convert;
pub mod draw;
pub mod ico;
pub mod layout;
pub mod watermark;

pub use draw::{draw_image, Sampling};

use std::path::{Path, PathBuf};

/// C#'s `Math.Round` (half to even) for sizes ShareX computes in doubles.
pub fn round_even(v: f64) -> i64 {
    v.round_ties_even() as i64
}

/// A size scaled so its long side is at most `max` (ShareX's GetPreviewSize, `IRS:135-146`).
pub fn fit_long_side(w: u32, h: u32, max: u32) -> (u32, u32) {
    let long = w.max(h);
    if long <= max {
        return (w, h);
    }
    let s = max as f64 / long as f64;
    ((round_even(w as f64 * s).max(1)) as u32, (round_even(h as f64 * s).max(1)) as u32)
}

/// Where a tool writes one output (spec 0.4): `Path.Combine(folder, template with $filename
/// replaced)`, then `Path.ChangeExtension(.., ext)`.
pub fn output_path(folder: &Path, template: &str, source: &Path, ext: &str) -> PathBuf {
    let name = source.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let joined = folder.join(template.replace("$filename", &name));
    change_extension(&joined, ext)
}

/// .NET's `Path.ChangeExtension`: replaces everything from the last dot of the file name (or
/// appends one) with `.ext`.
pub fn change_extension(path: &Path, ext: &str) -> PathBuf {
    let s = path.to_string_lossy();
    let name_start = s.rfind(['\\', '/']).map(|i| i + 1).unwrap_or(0);
    let base = match s[name_start..].rfind('.') {
        Some(dot) => &s[..name_start + dot],
        None => &s[..],
    };
    PathBuf::from(format!("{base}.{ext}"))
}

/// Writes a file, creating its folder first (`FileHelpers.CreateDirectoryFromFilePath`).
pub fn write_file(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(path, bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn output_names_follow_dotnet_path_rules() {
        let dir = Path::new(r"C:\out");
        assert_eq!(output_path(dir, "$filename_resized", Path::new(r"D:\a\cat.jpg"), "png"), PathBuf::from(r"C:\out\cat_resized.png"));
        // ChangeExtension runs after the template: a dot in the name cuts the result.
        assert_eq!(output_path(dir, "$filename", Path::new(r"D:\a\v1.2.png"), "jpg"), PathBuf::from(r"C:\out\v1.jpg"));
        assert_eq!(output_path(dir, "$filename_x", Path::new(r"D:\a\v1.2.png"), "jpg"), PathBuf::from(r"C:\out\v1.jpg"));
        // Folders in the template are kept.
        assert_eq!(output_path(dir, r"small\$filename", Path::new("b.bmp"), "png"), PathBuf::from(r"C:\out\small\b.png"));
        assert_eq!(change_extension(Path::new(r"C:\x.y\name"), "gif"), PathBuf::from(r"C:\x.y\name.gif"));
    }

    #[test]
    fn previews_keep_the_long_side_under_the_limit() {
        assert_eq!(fit_long_side(1920, 1080, 1600), (1600, 900));
        assert_eq!(fit_long_side(800, 600, 1600), (800, 600));
        assert_eq!(fit_long_side(10000, 3, 1600), (1600, 1));
        // 1601 x 1 scales by 0.99938: 0.99938 rounds to 1 (never 0).
        assert_eq!(fit_long_side(3, 4000, 1600), (1, 1600));
        assert_eq!(round_even(2.5), 2);
        assert_eq!(round_even(3.5), 4);
    }
}
