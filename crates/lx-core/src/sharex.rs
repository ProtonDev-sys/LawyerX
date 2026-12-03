//! Reading a ShareX installation's history (its SQLite `History.db`), read-only, so it can
//! be imported into LawyerX's. The screenshots themselves stay where ShareX saved them.

use crate::history::{MediaKind, NewEntry};
use std::path::Path;

/// One ShareX history item, as LawyerX will list it.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub entry: NewEntry,
    pub url: Option<String>,
}

/// Milliseconds since 1970 for an ISO 8601 time with an offset, as ShareX writes them
/// ("2025-03-04T21:07:13.1234567+01:00"). Also accepts a space for the T, "Z", a
/// "+0100" offset and no fraction; with no offset at all the time is taken as UTC.
pub fn parse_iso_ms(s: &str) -> Option<i64> {
    let s = s.trim();
    let num = |a: usize, b: usize| s.get(a..b)?.parse::<i64>().ok();
    let (y, mo, d, h, mi, sec) = (num(0, 4)?, num(5, 7)?, num(8, 10)?, num(11, 13)?, num(14, 16)?, num(17, 19)?);
    if s.as_bytes().get(4) != Some(&b'-') || !matches!(s.as_bytes().get(10), Some(b'T' | b't' | b' ')) {
        return None;
    }
    let mut rest = &s[19..];
    let mut ms = 0i64;
    if let Some(frac) = rest.strip_prefix('.') {
        let digits: String = frac.chars().take_while(|c| c.is_ascii_digit()).collect();
        ms = format!("{:0<3}", &digits[..digits.len().min(3)]).parse().ok()?;
        rest = &frac[digits.len()..];
    }
    let offset_min = match rest.chars().next() {
        None | Some('Z') | Some('z') => 0,
        Some(sign @ ('+' | '-')) => {
            let oh: i64 = rest.get(1..3)?.parse().ok()?;
            // "+01:00" or "+0100".
            let om: i64 = if rest.as_bytes().get(3) == Some(&b':') { rest.get(4..6)?.parse().ok()? } else { rest.get(3..5)?.parse().ok()? };
            (oh * 60 + om) * if sign == '-' { -1 } else { 1 }
        }
        _ => return None,
    };
    if !(1..=12).contains(&mo) || !(1..=31).contains(&d) || h > 23 || mi > 59 || sec > 60 {
        return None;
    }
    // Days from 1970-01-01 to the date (proleptic Gregorian; Howard Hinnant's method).
    let (yy, mm) = if mo <= 2 { (y - 1, mo + 9) } else { (y, mo - 3) };
    let era = yy.div_euclid(400);
    let yoe = yy - era * 400;
    let doy = (153 * mm + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    Some(((days * 86_400 + h * 3600 + mi * 60 + sec) - offset_min * 60) * 1000 + ms)
}

fn kind_for(path: &str) -> MediaKind {
    let lower = path.to_ascii_lowercase();
    if lower.ends_with(".gif") {
        MediaKind::Gif
    } else if [".mp4", ".webm", ".mkv", ".avi", ".mov"].iter().any(|e| lower.ends_with(e)) {
        MediaKind::Video
    } else {
        MediaKind::Image
    }
}

/// Every item of a ShareX history database that points at a file, oldest first, and how
/// many such items were skipped because their date could not be read. Opened read-only,
/// so ShareX can keep running. Files are not touched (no size is read): a history can
/// point at tens of thousands of files, some on drives that are gone.
pub fn read_history(db: &Path) -> Result<(Vec<Item>, usize), String> {
    let conn = rusqlite::Connection::open_with_flags(db, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX).map_err(|e| format!("{}: {e}", db.display()))?;
    let _ = conn.busy_timeout(std::time::Duration::from_secs(5));
    let mut st = conn.prepare("SELECT FilePath, DateTime, URL, ShortenedURL, Tags FROM History ORDER BY Id").map_err(|e| format!("not a ShareX history: {e}"))?;
    let rows = st
        .query_map([], |r| Ok((r.get::<_, Option<String>>(0)?, r.get::<_, Option<String>>(1)?, r.get::<_, Option<String>>(2)?, r.get::<_, Option<String>>(3)?, r.get::<_, Option<String>>(4)?)))
        .map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    let mut skipped = 0;
    for row in rows {
        let Ok((path, when, url, short, tags)) = row else { continue };
        let Some(path) = path.filter(|p| !p.trim().is_empty()) else { continue };
        let Some(created_ms) = when.as_deref().and_then(parse_iso_ms) else {
            skipped += 1;
            continue;
        };
        let tags: serde_json::Value = tags.as_deref().and_then(|t| serde_json::from_str(t).ok()).unwrap_or_default();
        let tag = |k: &str| tags.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
        // ShareX's process names have no extension; LawyerX's have ".exe".
        let app = match tag("ProcessName") {
            p if p.is_empty() || p.to_ascii_lowercase().ends_with(".exe") => p,
            p => format!("{p}.exe"),
        };
        let url = short.filter(|u| !u.is_empty()).or(url).filter(|u| !u.is_empty());
        out.push(Item { entry: NewEntry { created_ms, kind: kind_for(&path), path: Some(path), width: 0, height: 0, bytes: 0, app, title: tag("WindowTitle") }, url });
    }
    Ok((out, skipped))
}

/// How many items a ShareX history holds (quick: no rows are read).
pub fn count_history(db: &Path) -> Option<usize> {
    let conn = rusqlite::Connection::open_with_flags(db, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX).ok()?;
    conn.query_row("SELECT COUNT(*) FROM History WHERE FilePath IS NOT NULL AND FilePath <> ''", [], |r| r.get::<_, i64>(0)).ok().map(|n| n as usize)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn iso_times_with_offsets() {
        assert_eq!(parse_iso_ms("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(parse_iso_ms("1970-01-01T01:00:00.5+01:00"), Some(500));
        assert_eq!(parse_iso_ms("2025-03-04T21:07:13.1234567+01:00"), Some(1_741_118_833_123));
        assert_eq!(parse_iso_ms("2000-02-29T12:00:00-05:30"), Some(951_845_400_000));
        assert_eq!(parse_iso_ms("2025-03-04 21:07:13+0100"), Some(1_741_118_833_000));
        assert_eq!(parse_iso_ms("not a date"), None);
        assert_eq!(parse_iso_ms("2025-13-01T00:00:00Z"), None);
    }

    #[test]
    fn reads_a_sharex_shaped_history() {
        let dir = std::env::temp_dir().join(format!("lx-sharex-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let db = dir.join("History.db");
        let _ = std::fs::remove_file(&db);
        {
            let c = rusqlite::Connection::open(&db).unwrap();
            c.execute_batch(
                "CREATE TABLE History (Id INTEGER PRIMARY KEY AUTOINCREMENT, FileName TEXT, FilePath TEXT, DateTime TEXT, Type TEXT, Host TEXT, URL TEXT, ThumbnailURL TEXT, DeletionURL TEXT, ShortenedURL TEXT, Tags TEXT);
                 INSERT INTO History (FileName, FilePath, DateTime, Type, URL, Tags) VALUES ('a.png', 'C:\\shots\\a.png', '2025-03-04T21:07:13.1234567+01:00', 'Image', 'https://i.example/a.png', '{\"ProcessName\":\"chrome\",\"WindowTitle\":\"Docs\"}');
                 INSERT INTO History (FileName, FilePath, DateTime, Type) VALUES ('b.gif', 'C:\\shots\\b.gif', '2025-03-05T08:00:00+00:00', 'Image');
                 INSERT INTO History (FileName, FilePath, DateTime, Type, URL) VALUES ('', '', '2025-03-05T09:00:00+00:00', 'URL', 'https://only.a/link');",
            )
            .unwrap();
        }
        let (items, skipped) = read_history(&db).unwrap();
        assert_eq!(skipped, 0);
        assert_eq!(items.len(), 2, "the URL-only item has no file to list");
        assert_eq!(items[0].entry.app, "chrome.exe");
        assert_eq!(items[0].entry.title, "Docs");
        assert_eq!(items[0].url.as_deref(), Some("https://i.example/a.png"));
        assert_eq!(items[0].entry.created_ms, 1_741_118_833_123);
        assert_eq!(items[1].entry.kind, MediaKind::Gif);
        assert_eq!(count_history(&db), Some(2));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
