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

/// A sub folder from ShareX's sub folder pattern ("%y-%mo", "%y\%mo"): each part expanded as
/// a name is. `None` for an empty pattern (no sub folder).
pub fn folder_from_pattern(pattern: &str, now: chrono::DateTime<chrono::Local>, app: &str, title: &str) -> Option<std::path::PathBuf> {
    let parts: Vec<String> = pattern
        .split(['\\', '/'])
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .map(|p| expand_pattern(p, now, app, title))
        .filter(|p| !p.is_empty())
        .collect();
    (!parts.is_empty()).then(|| parts.iter().collect())
}

/// Expands a ShareX-style file name pattern and adds the extension:
/// `%y` year, `%yy` two-digit year, `%mo` month, `%d` day, `%h` hour, `%mi` minute,
/// `%s` second, `%ms` millisecond, `%pn` process name, `%t` window title, `%unix` seconds
/// since 1970, `%guid` a random GUID, `%%` a percent sign; and, as in ShareX, random
/// characters with an optional count: `%ra{10}` ten letters and digits, `%rx{8}` hex
/// digits, `%rn{6}` digits (`%rn` alone gives four). Characters Windows does not allow in
/// names are replaced, and the name is kept to 120 characters.
pub fn name_from_pattern(pattern: &str, now: chrono::DateTime<chrono::Local>, app: &str, title: &str, ext: &str) -> String {
    let pattern = if pattern.trim().is_empty() { DEFAULT_PATTERN } else { pattern };
    let mut name = expand_pattern(pattern, now, app, title);
    if name.is_empty() {
        name = "LawyerX".into();
    }
    finish_name(name, ext)
}

/// A pattern's tokens filled in and the characters Windows does not allow in names replaced;
/// empty when it expands to nothing.
fn expand_pattern(pattern: &str, now: chrono::DateTime<chrono::Local>, app: &str, title: &str) -> String {
    let process = app.rsplit(['\\', '/']).next().unwrap_or(app);
    let process = process.strip_suffix(".exe").or_else(|| process.strip_suffix(".EXE")).unwrap_or(process);
    let random = (now.timestamp_subsec_nanos() ^ std::process::id().wrapping_mul(2_654_435_761)) % 10_000;
    // Random characters for %ra, %rx, %rn{n} and %guid (xorshift; names, not secrets).
    let mut seed = (now.timestamp_nanos_opt().unwrap_or(0) as u64) ^ ((std::process::id() as u64) << 32) ^ 0x9E37_79B9_7F4A_7C15;
    let mut next = move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    let mut random_chars = |set: &[u8], n: usize| -> String { (0..n).map(|_| set[(next() % set.len() as u64) as usize] as char).collect() };
    const ALNUM: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";
    const HEX: &[u8] = b"0123456789abcdef";
    const DIGITS: &[u8] = b"0123456789";
    // ShareX's random tokens with a count in braces first: %ra{10}.
    let mut expanded = String::new();
    let mut rest = pattern;
    while let Some(i) = rest.find('%') {
        expanded.push_str(&rest[..i]);
        let tail = &rest[i..];
        let random_token = [("%ra", ALNUM), ("%rx", HEX), ("%rn", DIGITS)].into_iter().find(|(t, _)| tail.starts_with(t));
        let counted = random_token.and_then(|(t, set)| {
            let after = &tail[t.len()..];
            let close = after.strip_prefix('{')?.find('}')?;
            let n: usize = after[1..1 + close].trim().parse().ok()?;
            Some((set, n.min(64), t.len() + close + 2))
        });
        match (random_token, counted) {
            (_, Some((set, n, used))) => {
                expanded.push_str(&random_chars(set, n));
                rest = &tail[used..];
            }
            (Some(("%ra", set)), None) | (Some(("%rx", set)), None) => {
                expanded.push_str(&random_chars(set, 1));
                rest = &tail[3..];
            }
            _ if tail.starts_with("%guid") => {
                let h = random_chars(HEX, 32);
                expanded.push_str(&format!("{}-{}-{}-{}-{}", &h[..8], &h[8..12], &h[12..16], &h[16..20], &h[20..]));
                rest = &tail[5..];
            }
            _ if tail.starts_with("%unix") => {
                expanded.push_str(&now.timestamp().to_string());
                rest = &tail[5..];
            }
            _ if tail.starts_with("%%") => {
                expanded.push_str("%%");
                rest = &tail[2..];
            }
            _ => {
                expanded.push('%');
                rest = &tail[1..];
            }
        }
    }
    expanded.push_str(rest);
    let pattern = expanded.as_str();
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
    name
}

/// A file name from an expanded name: device names Windows reserves get a "_", then the
/// extension.
fn finish_name(mut name: String, ext: &str) -> String {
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

    #[test]
    fn sub_folders_follow_sharex_patterns() {
        let t = chrono::Local.with_ymd_and_hms(2026, 12, 3, 14, 2, 11).unwrap();
        assert_eq!(folder_from_pattern("%y-%mo", t, "", ""), Some(std::path::PathBuf::from("2026-12")));
        assert_eq!(folder_from_pattern("%y\\%mo", t, "", ""), Some(std::path::PathBuf::from("2026").join("12")));
        assert_eq!(folder_from_pattern("  ", t, "", ""), None);
        // A part that expands to nothing is left out, not named "LawyerX".
        assert_eq!(folder_from_pattern("%pn", t, "", ""), None);
        assert_eq!(folder_from_pattern("%pn\\%y", t, "", ""), Some(std::path::PathBuf::from("2026")));
    }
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
        // ShareX's random tokens, with and without a count.
        let ra = name_from_pattern("%ra{10}", t, "", "", "png");
        assert!(ra.len() == 14 && ra[..10].chars().all(|c| c.is_ascii_alphanumeric()), "{ra}");
        let rx = name_from_pattern("x%rx{8}y", t, "", "", "png");
        assert!(rx.starts_with('x') && rx[1..9].chars().all(|c| c.is_ascii_hexdigit()) && &rx[9..] == "y.png", "{rx}");
        assert_eq!(name_from_pattern("%rn{6}", t, "", "", "png").len(), 10);
        assert_eq!(name_from_pattern("%rn", t, "", "", "png").len(), 8, "%rn alone stays four digits");
        assert_eq!(name_from_pattern("%unix", t, "", "", "png"), format!("{}.png", t.timestamp()));
        assert_eq!(name_from_pattern("%guid", t, "", "", "png").len(), 36 + 4);
        assert_eq!(name_from_pattern("50%% %ra{x}", t, "", "", "png").len(), "50% ".len() + 1 + "{x}".len() + 4, "a bad count leaves one random character and the text");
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
