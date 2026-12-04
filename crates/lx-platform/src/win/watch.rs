//! ShareX's watch folders (WatchFolder.cs): a thread per folder waits on the system's change
//! notifications (ReadDirectoryChangesW, as FileSystemWatcher does) and reports each created
//! file once it has stopped growing and is no longer locked.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::core::HSTRING;
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, ReadDirectoryChangesW, FILE_ACTION_ADDED, FILE_ACTION_RENAMED_NEW_NAME, FILE_FLAG_BACKUP_SEMANTICS, FILE_LIST_DIRECTORY, FILE_NOTIFY_CHANGE_FILE_NAME, FILE_NOTIFY_INFORMATION, FILE_SHARE_DELETE, FILE_SHARE_READ,
    FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows::Win32::System::IO::CancelIoEx;

/// A running watch. Dropping it stops the thread.
pub struct Watch {
    handle: isize,
    stop: Arc<AtomicBool>,
    join: Option<std::thread::JoinHandle<()>>,
}

/// ShareX's FileSystemWatcher Filter: `*` and `?`, whole name, any case; empty takes all.
pub fn filter_matches(filter: &str, name: &str) -> bool {
    let f = filter.trim();
    if f.is_empty() || f == "*" || f == "*.*" {
        return true;
    }
    fn at(p: &[char], t: &[char]) -> bool {
        match p.split_first() {
            None => t.is_empty(),
            Some(('*', rest)) => (0..=t.len()).any(|i| at(rest, &t[i..])),
            Some(('?', rest)) => !t.is_empty() && at(rest, &t[1..]),
            Some((c, rest)) => t.first().is_some_and(|x| x == c) && at(rest, &t[1..]),
        }
    }
    let p: Vec<char> = f.to_lowercase().chars().collect();
    let t: Vec<char> = name.to_lowercase().chars().collect();
    at(&p, &t)
}

/// FileHelpers.IsFileLocked: it cannot be opened for exclusive reading.
fn locked(path: &Path) -> bool {
    use std::os::windows::fs::OpenOptionsExt;
    std::fs::OpenOptions::new().read(true).share_mode(0).open(path).is_err()
}

/// WatchFolder.fileWatcher_Created: after a second, the file must be unlocked with the same
/// non-zero size four times in a row (checked every 250 ms, for up to 5 seconds).
fn settled(path: &Path, stop: &AtomicBool) -> bool {
    std::thread::sleep(Duration::from_millis(1000));
    let until = Instant::now() + Duration::from_millis(5000);
    let (mut ok, mut previous) = (0, -1i64);
    while Instant::now() < until && !stop.load(Ordering::Relaxed) {
        if !locked(path) {
            let size = std::fs::metadata(path).map(|m| m.len() as i64).unwrap_or(-1);
            if size > 0 && size == previous {
                ok += 1;
                if ok >= 4 {
                    return true;
                }
            }
            previous = size;
        } else {
            previous = -1;
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    // ShareX reports the file when the wait times out too.
    !stop.load(Ordering::Relaxed) && path.is_file()
}

impl Watch {
    /// Watches `folder`; `found` gets each new file's path, from a thread.
    pub fn start(folder: &Path, filter: String, subfolders: bool, found: impl Fn(PathBuf) + Send + Sync + 'static) -> Option<Self> {
        // SAFETY: a directory handle opened for change notifications, closed by the thread.
        let h = unsafe {
            CreateFileW(&HSTRING::from(folder.as_os_str()), FILE_LIST_DIRECTORY.0, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE, None, OPEN_EXISTING, FILE_FLAG_BACKUP_SEMANTICS, None).ok()?
        };
        let stop = Arc::new(AtomicBool::new(false));
        let stop2 = stop.clone();
        let root = folder.to_path_buf();
        let raw = h.0 as isize;
        let found = Arc::new(found);
        let join = std::thread::Builder::new()
            .name("lx-watch-folder".into())
            .spawn(move || {
                let h = HANDLE(raw as *mut _);
                let mut buf = vec![0u32; 16 * 1024];
                let mut recent: Vec<(PathBuf, Instant)> = Vec::new();
                while !stop2.load(Ordering::Relaxed) {
                    let mut got = 0u32;
                    // SAFETY: a synchronous read into our buffer; CancelIoEx from Drop ends it.
                    let ok = unsafe { ReadDirectoryChangesW(h, buf.as_mut_ptr() as *mut _, (buf.len() * 4) as u32, subfolders, FILE_NOTIFY_CHANGE_FILE_NAME, Some(&mut got), None, None) };
                    if ok.is_err() || stop2.load(Ordering::Relaxed) {
                        break;
                    }
                    if got == 0 {
                        continue;
                    }
                    let mut off = 0usize;
                    loop {
                        // SAFETY: the records the system wrote, walked by their own offsets.
                        let info = unsafe { &*((buf.as_ptr() as *const u8).add(off) as *const FILE_NOTIFY_INFORMATION) };
                        let len = info.FileNameLength as usize / 2;
                        let name = unsafe { std::slice::from_raw_parts(info.FileName.as_ptr(), len) };
                        let rel = String::from_utf16_lossy(name);
                        if info.Action == FILE_ACTION_ADDED || info.Action == FILE_ACTION_RENAMED_NEW_NAME {
                            let path = root.join(&rel);
                            let file_name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                            // WatchFolderDuplicateEventTimer: the same path within a second is one event.
                            recent.retain(|(_, t)| t.elapsed() < Duration::from_secs(1));
                            if filter_matches(&filter, &file_name) && !recent.iter().any(|(p, _)| *p == path) {
                                recent.push((path.clone(), Instant::now()));
                                let (found, stop3) = (found.clone(), stop2.clone());
                                let _ = std::thread::Builder::new().name("lx-watch-settle".into()).spawn(move || {
                                    if settled(&path, &stop3) {
                                        found(path);
                                    }
                                });
                            }
                        }
                        if info.NextEntryOffset == 0 {
                            break;
                        }
                        off += info.NextEntryOffset as usize;
                    }
                }
                // SAFETY: the handle this thread owns.
                unsafe {
                    let _ = CloseHandle(h);
                }
            })
            .ok()?;
        Some(Self { handle: raw, stop, join: Some(join) })
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        // SAFETY: cancels the thread's pending read on its handle, which it then closes.
        unsafe {
            let _ = CancelIoEx(HANDLE(self.handle as *mut _), None);
        }
        if let Some(j) = self.join.take() {
            let _ = j.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_as_filesystemwatcher() {
        assert!(filter_matches("", "a.png"));
        assert!(filter_matches("*.png", "Shot.PNG"));
        assert!(!filter_matches("*.png", "shot.jpg"));
        assert!(filter_matches("shot?.png", "shot1.png"));
    }

    #[test]
    fn a_new_file_is_reported_once_it_settles() {
        let dir = std::env::temp_dir().join(format!("lx-watch-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        let tx = std::sync::Mutex::new(tx);
        let w = Watch::start(&dir, "*.png".into(), false, move |p| {
            let _ = tx.lock().unwrap().send(p);
        })
        .expect("watch");
        std::thread::sleep(Duration::from_millis(100));
        std::fs::write(dir.join("skip.txt"), b"no").unwrap();
        std::fs::write(dir.join("new.png"), b"a picture").unwrap();
        let got = rx.recv_timeout(Duration::from_secs(10)).expect("reported");
        assert_eq!(got.file_name().unwrap(), "new.png");
        drop(w);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
