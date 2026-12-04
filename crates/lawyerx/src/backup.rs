//! Application settings > Settings > Export and import (SettingManager.Export / Import): an
//! `.sxb` backup is a zip of the settings and the history. LawyerX's holds its own
//! `settings.json` and `history.db`; a ShareX backup (ApplicationConfig.json,
//! HotkeysConfig.json, UploadersConfig.json, History.db) can be imported too, through the
//! Import from ShareX mapping.

use lx_core::effects::package::{read_zip, write_zip, Entry};
use std::path::{Path, PathBuf};

pub const SETTINGS: &str = "settings.json";
pub const HISTORY: &str = "history.db";
/// ZipManager.Extract's limit in SettingManager.Import.
pub const MAX_UNCOMPRESSED: u64 = 1_000_000_000;
/// The files of a ShareX backup that LawyerX reads.
const SHAREX_FILES: [&str; 4] = ["ApplicationConfig.json", "HotkeysConfig.json", "UploadersConfig.json", "History.db"];

/// ApplicationSettingsWindow.OnExportClick's suggested name:
/// `LawyerX-{version}-{machine name}-backup.sxb`.
pub fn suggested_name() -> String {
    let machine = std::env::var("COMPUTERNAME").or_else(|_| std::env::var("HOSTNAME")).unwrap_or_default().to_lowercase();
    let machine: String = machine.chars().filter(|c| !matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') && !c.is_control()).collect();
    format!("LawyerX-{}-{machine}-backup.sxb", env!("CARGO_PKG_VERSION"))
}

/// Writes the backup (through a temporary file, so a failed export leaves no half file).
pub fn write(path: &Path, settings: Option<Vec<u8>>, history: Option<Vec<u8>>) -> std::io::Result<()> {
    let mut entries = Vec::new();
    if let Some(data) = settings {
        entries.push(Entry { name: SETTINGS.into(), data });
    }
    if let Some(data) = history {
        entries.push(Entry { name: HISTORY.into(), data });
    }
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d)?;
    }
    let tmp = path.with_extension("sxb.tmp");
    std::fs::write(&tmp, write_zip(&entries))?;
    std::fs::rename(&tmp, path).inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })
}

/// What a backup holds.
#[derive(Debug, Default)]
pub struct Contents {
    /// LawyerX's settings.json.
    pub settings: Option<String>,
    /// LawyerX's history database.
    pub history: Option<Vec<u8>>,
    /// A ShareX backup: its files, written out to this folder.
    pub sharex: Option<PathBuf>,
}

/// Reads a backup. ShareX's files are written to `scratch` (emptied first) so the ShareX
/// import can read them as a ShareX folder.
pub fn read(path: &Path, scratch: &Path) -> Result<Contents, String> {
    let zip = std::fs::read(path).map_err(|e| e.to_string())?;
    let entries = read_zip(&zip)?;
    let total: u64 = entries.iter().map(|e| e.data.len() as u64).sum();
    if total > MAX_UNCOMPRESSED {
        return Err(format!("Archive is too large.\n\nUncompressed size: {total} bytes\nMaximum allowed size: {MAX_UNCOMPRESSED} bytes"));
    }
    let mut out = Contents::default();
    let mut sharex = Vec::new();
    for e in entries {
        // Only root entries count (ShareX extracts to its personal folder by name).
        if e.name.contains('/') {
            continue;
        }
        if e.name.eq_ignore_ascii_case(SETTINGS) {
            out.settings = Some(String::from_utf8_lossy(&e.data).trim_start_matches('\u{feff}').to_string());
        } else if e.name == HISTORY {
            out.history = Some(e.data);
        } else if let Some(name) = SHAREX_FILES.iter().find(|n| n.eq_ignore_ascii_case(&e.name)) {
            sharex.push((*name, e.data));
        }
    }
    if out.settings.is_none() && !sharex.is_empty() {
        let _ = std::fs::remove_dir_all(scratch);
        std::fs::create_dir_all(scratch).map_err(|e| e.to_string())?;
        for (name, data) in sharex {
            std::fs::write(scratch.join(name), data).map_err(|e| e.to_string())?;
        }
        out.sharex = Some(scratch.to_path_buf());
    }
    if out.settings.is_none() && out.history.is_none() && out.sharex.is_none() {
        return Err("This file holds no LawyerX or ShareX settings.".into());
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("lx-backup-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn a_backup_reads_back_what_was_written() {
        let d = temp("round");
        let path = d.join("b.sxb");
        write(&path, Some(b"{\"a\":1}".to_vec()), Some(vec![1, 2, 3])).unwrap();
        let c = read(&path, &d.join("scratch")).unwrap();
        assert_eq!(c.settings.as_deref(), Some("{\"a\":1}"));
        assert_eq!(c.history, Some(vec![1, 2, 3]));
        assert!(c.sharex.is_none());
        write(&path, None, Some(vec![9])).unwrap();
        let c = read(&path, &d.join("scratch")).unwrap();
        assert!(c.settings.is_none());
        assert_eq!(c.history, Some(vec![9]));
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn a_sharex_backup_is_written_out_as_a_sharex_folder() {
        let d = temp("sharex");
        let path = d.join("ShareX-backup.sxb");
        let zip = write_zip(&[
            Entry { name: "ApplicationConfig.json".into(), data: b"{}".to_vec() },
            Entry { name: "HotkeysConfig.json".into(), data: b"{\"Hotkeys\":[]}".to_vec() },
            Entry { name: "History.db".into(), data: vec![0; 4] },
            Entry { name: "../evil.json".into(), data: vec![1] },
            Entry { name: "Other.txt".into(), data: vec![1] },
        ]);
        std::fs::write(&path, zip).unwrap();
        let c = read(&path, &d.join("scratch")).unwrap();
        let dir = c.sharex.unwrap();
        assert!(dir.join("ApplicationConfig.json").exists() && dir.join("HotkeysConfig.json").exists() && dir.join("History.db").exists());
        assert!(!d.join("evil.json").exists() && !dir.join("Other.txt").exists());
        assert!(c.history.is_none(), "ShareX's History.db is not LawyerX's database");
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn a_file_without_settings_is_refused() {
        let d = temp("empty");
        let path = d.join("x.sxb");
        std::fs::write(&path, write_zip(&[Entry { name: "a.txt".into(), data: vec![1] }])).unwrap();
        assert!(read(&path, &d.join("s")).is_err());
        std::fs::write(&path, b"not a zip").unwrap();
        assert!(read(&path, &d.join("s")).is_err());
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn the_suggested_name_is_shaped_like_sharexs() {
        let n = suggested_name();
        assert!(n.starts_with("LawyerX-") && n.ends_with("-backup.sxb"), "{n}");
    }
}
