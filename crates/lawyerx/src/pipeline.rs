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

/// The default naming pattern; gives the same names as before patterns existed.
pub const DEFAULT_PATTERN: &str = "LawyerX %y-%mo-%d %h.%mi.%s";

/// Expands a ShareX-style file name pattern and adds the extension:
/// `%y` year, `%yy` two-digit year, `%mo` month, `%d` day, `%h` hour, `%mi` minute,
/// `%s` second, `%ms` millisecond, `%pn` process name, `%t` window title, `%rn` four random
/// digits, `%%` a percent sign. Characters Windows does not allow in names are replaced, and
/// the name is kept to 120 characters.
pub fn name_from_pattern(pattern: &str, now: chrono::DateTime<chrono::Local>, app: &str, title: &str, ext: &str) -> String {
    let pattern = if pattern.trim().is_empty() { DEFAULT_PATTERN } else { pattern };
    let process = app.rsplit(['\\', '/']).next().unwrap_or(app);
    let process = process.strip_suffix(".exe").or_else(|| process.strip_suffix(".EXE")).unwrap_or(process);
    let random = (now.timestamp_subsec_nanos() ^ std::process::id().wrapping_mul(2_654_435_761)) % 10_000;
    // Longest tokens first, so %ms is not read as %m + s, nor %yy as %y + y.
    let tokens: [(&str, String); 12] = [
        ("%%", "%".into()),
        ("%yy", now.format("%y").to_string()),
        ("%ms", format!("{:03}", now.timestamp_subsec_millis())),
        ("%mo", now.format("%m").to_string()),
        ("%mi", now.format("%M").to_string()),
        ("%pn", process.to_string()),
        ("%rn", format!("{random:04}")),
        ("%y", now.format("%Y").to_string()),
        ("%d", now.format("%d").to_string()),
        ("%h", now.format("%H").to_string()),
        ("%s", now.format("%S").to_string()),
        ("%t", title.to_string()),
    ];
    let mut out = String::new();
    let mut rest = pattern;
    'outer: while !rest.is_empty() {
        for (tok, val) in &tokens {
            if let Some(after) = rest.strip_prefix(tok) {
                out.push_str(val);
                rest = after;
                continue 'outer;
            }
        }
        let c = rest.chars().next().unwrap();
        out.push(c);
        rest = &rest[c.len_utf8()..];
    }
    let mut name: String = out.chars().map(|c| if c.is_control() || r#"<>:"/\|?*"#.contains(c) { '_' } else { c }).collect();
    name = name.trim().trim_end_matches('.').to_string();
    if name.chars().count() > 120 {
        name = name.chars().take(120).collect::<String>().trim_end().to_string();
    }
    if name.is_empty() {
        name = "LawyerX".into();
    }
    // Names Windows reserves for devices (CON, NUL, COM1...) would write nowhere.
    let stem = name.split('.').next().unwrap_or(&name).trim().to_ascii_uppercase();
    let reserved = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL") || ((stem.starts_with("COM") || stem.starts_with("LPT")) && stem.len() == 4 && stem.as_bytes()[3].is_ascii_digit());
    if reserved {
        name.insert(0, '_');
    }
    format!("{name}.{ext}")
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
    fn patterns_expand_like_sharex() {
        use chrono::TimeZone;
        let t = chrono::Local.with_ymd_and_hms(2026, 12, 3, 9, 5, 7).unwrap();
        assert_eq!(name_from_pattern(DEFAULT_PATTERN, t, "", "", "png"), file_name(t), "the default keeps the old names");
        assert_eq!(name_from_pattern("%y-%mo-%d_%h-%mi-%s", t, "", "", "jpg"), "2026-12-03_09-05-07.jpg");
        assert_eq!(name_from_pattern("%yy%mo%d %pn", t, r"C:\Apps\Code.exe", "", "png"), "261203 Code.png");
        assert_eq!(name_from_pattern("%t", t, "", "a/b: c?", "png"), "a_b_ c_.png", "unsafe characters are replaced");
        assert_eq!(name_from_pattern("100%% %ms", t, "", "", "png"), "100% 000.png");
        assert_eq!(name_from_pattern("   ", t, "", "", "png"), file_name(t));
        assert_eq!(name_from_pattern("%t", t, "", "", "png"), "LawyerX.png", "never an empty name");
        assert_eq!(name_from_pattern("%t", t, "", "nul", "png"), "_nul.png", "device names are avoided");
        assert_eq!(name_from_pattern("COM3", t, "", "", "png"), "_COM3.png");
        assert_eq!(name_from_pattern("CONTRACT", t, "", "", "png"), "CONTRACT.png");
        let long = name_from_pattern(&"x".repeat(300), t, "", "", "png");
        assert_eq!(long.len(), 124);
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
