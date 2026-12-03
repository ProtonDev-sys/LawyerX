//! Background services: everything slow that follows a capture.
//!
//! Two worker threads keep the UI thread free:
//!
//! * `lx-store` owns the history database and does file work: encode, save, thumbnail,
//!   search. It handles jobs strictly in order, so a capture is saved before anything
//!   later can refer to it.
//! * `lx-ocr` reads text out of captures. OCR takes a few hundred milliseconds, so it
//!   has its own queue and never delays a save or a search.
//!
//! Nothing here uses the network. The database and the text index stay on this machine.

use crate::app::UserEvent;
use crate::pipeline::{self, Capture};
use lx_core::history::{Entry, History, MediaKind, NewEntry, Query};
use lx_core::upload::{self, Destination};
use lx_core::{encode, Bitmap};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Sender};
use std::sync::Arc;
use std::time::Instant;
use winit::event_loop::EventLoopProxy;

pub enum Job {
    /// Record a new capture: optionally save it, add it to history, index its text.
    Add { seq: u64, capture: Capture, save_dir: Option<PathBuf>, clipboard_generation: Option<u64>, remember: bool, index_text: bool, upload: Option<Destination> },
    SetUrl { id: i64, url: String },
    /// Record a finished screen recording (already on disk).
    /// A file that already exists (a recording, or an image chosen with Upload file): kept in
    /// history and, if asked, uploaded as its own bytes.
    AddFile { seq: u64, path: PathBuf, kind: MediaKind, width: u32, height: u32, bytes: u64, thumb: Arc<Bitmap>, app: String, title: String, remember: bool, upload: Option<Destination> },
    Search { query: Query, serial: u64 },
    Thumbnail { id: i64 },
    /// Load the full image of a history entry (to edit or copy it).
    Load { id: i64, purpose: LoadPurpose },
    Delete { id: i64 },
    Clear,
    SetText { id: i64, text: String },
    /// Read the text of an image for a window (`tag` says which one asked).
    Recognize { tag: u64, bitmap: Arc<Bitmap> },
}

enum OcrJob {
    Index(i64, Arc<Bitmap>),
    Read(u64, Arc<Bitmap>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoadPurpose {
    Edit,
    Copy,
    Pin,
}

#[derive(Debug)]
pub enum Reply {
    Added { seq: u64, id: Option<i64>, path: Option<PathBuf>, error: Option<String>, ms: f64 },
    Results { serial: u64, entries: Vec<Entry>, total: u64 },
    Thumbnail { id: i64, bitmap: Option<Bitmap> },
    Loaded { purpose: LoadPurpose, capture: Option<Capture>, error: Option<String> },
    /// The index changed (text recognised, entry deleted); open views should refresh.
    Changed,
    Recognized { tag: u64, result: Result<lx_core::ocr::OcrResult, String> },
    /// An upload finished: the link, or a message safe to show.
    Uploaded { seq: u64, destination: String, result: Result<String, String> },
}

#[derive(Clone)]
pub struct Services {
    tx: Sender<Job>,
}

fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

/// Thumbnails are stored at twice the largest size they are shown, for sharp
/// rendering on high-density displays.
const THUMB_W: u32 = 520;
const THUMB_H: u32 = 360;

impl Services {
    pub fn start(home: &Path, proxy: EventLoopProxy<UserEvent>) -> Self {
        let (tx, rx) = channel::<Job>();
        let (ocr_tx, ocr_rx) = channel::<OcrJob>();
        let db_path = home.join("history.db");
        let _ = std::fs::create_dir_all(home);

        let store_tx = tx.clone();
        let ocr_proxy = proxy.clone();
        std::thread::Builder::new()
            .name("lx-ocr".into())
            .spawn(move || {
                for job in ocr_rx {
                    let t = Instant::now();
                    match job {
                        OcrJob::Index(id, bitmap) => match lx_platform::os::ocr::recognize(&bitmap, None) {
                            Ok(result) => {
                                let text = result.text();
                                log::info!("indexed text of capture {id}: {} characters in {:.0} ms", text.len(), t.elapsed().as_secs_f64() * 1000.0);
                                if !text.is_empty() {
                                    let _ = store_tx.send(Job::SetText { id, text });
                                }
                            }
                            Err(e) => log::warn!("text recognition failed for capture {id}: {e}"),
                        },
                        OcrJob::Read(tag, bitmap) => {
                            let result = lx_platform::os::ocr::recognize(&bitmap, None).map_err(|e| e.to_string());
                            log::info!("read text for a window in {:.0} ms", t.elapsed().as_secs_f64() * 1000.0);
                            let _ = ocr_proxy.send_event(UserEvent::Service(Reply::Recognized { tag, result }));
                        }
                    }
                }
            })
            .ok();

        let upload_tx = tx.clone();
        std::thread::Builder::new()
            .name("lx-store".into())
            .spawn(move || {
                let history = match History::open(&db_path) {
                    Ok(h) => Some(h),
                    Err(e) => {
                        // History is a convenience; capture must keep working without it.
                        log::error!("history database unavailable ({e}); captures will still be copied and saved");
                        None
                    }
                };
                let reply = |r: Reply| {
                    let _ = proxy.send_event(UserEvent::Service(r));
                };
                for job in rx {
                    match job {
                        Job::Add { seq, capture, save_dir, clipboard_generation, remember, index_text, upload } => {
                            let t = Instant::now();
                            let mut path = None;
                            let mut error = None;
                            let mut bytes = 0u64;
                            // Encode once; the file, the clipboard and the upload share the bytes.
                            let png = if save_dir.is_some() || upload.is_some() { encode::png_bytes(&capture.bitmap, encode::PngEffort::Fast).ok().map(Arc::new) } else { None };
                            if let (Some(dir), Some(png)) = (save_dir, png.as_ref()) {
                                match save(png, &dir, clipboard_generation) {
                                    Ok((p, n)) => {
                                        path = Some(p);
                                        bytes = n;
                                    }
                                    Err(e) => error = Some(e),
                                }
                            }
                            let mut id = None;
                            if let (true, Some(h)) = (remember, history.as_ref()) {
                                let entry = NewEntry {
                                    created_ms: now_ms(),
                                    kind: MediaKind::Image,
                                    path: path.as_ref().map(|p| p.to_string_lossy().into_owned()),
                                    width: capture.bitmap.width(),
                                    height: capture.bitmap.height(),
                                    bytes,
                                    app: capture.app.clone(),
                                    title: capture.title.clone(),
                                };
                                match h.insert(&entry) {
                                    Ok(new_id) => {
                                        id = Some(new_id);
                                        let thumb = capture.bitmap.thumbnail(THUMB_W, THUMB_H);
                                        if let Ok(png) = encode::png_bytes(&thumb, encode::PngEffort::Fast) {
                                            let _ = h.set_thumbnail(new_id, &png);
                                        }
                                        if index_text {
                                            let _ = ocr_tx.send(OcrJob::Index(new_id, capture.bitmap.clone()));
                                        }
                                    }
                                    Err(e) => log::error!("could not add capture to history: {e}"),
                                }
                            }
                            if let (Some(dest), Some(png)) = (upload, png) {
                                let name = path.as_ref().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| pipeline::file_name(chrono::Local::now()));
                                spawn_upload(seq, dest, name, png, "image/png", id, upload_tx.clone(), proxy.clone());
                            }
                            reply(Reply::Added { seq, id, path, error, ms: t.elapsed().as_secs_f64() * 1000.0 });
                            if id.is_some() {
                                reply(Reply::Changed);
                            }
                        }
                        Job::Recognize { tag, bitmap } => {
                            let _ = ocr_tx.send(OcrJob::Read(tag, bitmap));
                        }
                        Job::AddFile { seq, path, kind, width, height, bytes, thumb, app, title, remember, upload } => {
                            let mut id = None;
                            if let (true, Some(h)) = (remember, history.as_ref()) {
                                let entry = NewEntry { created_ms: now_ms(), kind, path: Some(path.to_string_lossy().into_owned()), width, height, bytes, app, title };
                                if let Ok(new_id) = h.insert(&entry) {
                                    id = Some(new_id);
                                    if let Ok(png) = encode::png_bytes(&thumb.thumbnail(THUMB_W, THUMB_H), encode::PngEffort::Fast) {
                                        let _ = h.set_thumbnail(new_id, &png);
                                    }
                                }
                            }
                            if let Some(dest) = upload {
                                match std::fs::read(&path) {
                                    Ok(data) => {
                                        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                                        spawn_upload(seq, dest, name, Arc::new(data), mime_for(&path), id, upload_tx.clone(), proxy.clone());
                                    }
                                    Err(e) => reply(Reply::Uploaded { seq, destination: dest.name.clone(), result: Err(format!("could not read the file: {e}")) }),
                                }
                            }
                            if id.is_some() {
                                reply(Reply::Changed);
                            }
                        }
                        Job::SetUrl { id, url } => {
                            if let Some(h) = history.as_ref() {
                                let _ = h.set_url(id, Some(&url));
                            }
                            reply(Reply::Changed);
                        }
                        Job::SetText { id, text } => {
                            if let Some(h) = history.as_ref() {
                                if h.set_text(id, &text).is_ok() {
                                    reply(Reply::Changed);
                                }
                            }
                        }
                        Job::Search { query, serial } => {
                            let (entries, total) = match history.as_ref() {
                                Some(h) => (h.search(&query).unwrap_or_default(), h.count(&query).unwrap_or(0)),
                                None => (Vec::new(), 0),
                            };
                            reply(Reply::Results { serial, entries, total });
                        }
                        Job::Thumbnail { id } => {
                            let bitmap = history.as_ref().and_then(|h| h.thumbnail(id).ok().flatten()).and_then(|png| encode::decode_png(&png).ok());
                            reply(Reply::Thumbnail { id, bitmap });
                        }
                        Job::Load { id, purpose } => {
                            let entry = history.as_ref().and_then(|h| h.get(id).ok().flatten());
                            let result = match entry {
                                None => Err("That capture is no longer in history".to_string()),
                                Some(e) => match &e.path {
                                    None => Err("This capture was not saved to a file".to_string()),
                                    Some(p) => std::fs::read(p)
                                        .map_err(|_| "The file has been moved or deleted".to_string())
                                        .and_then(|bytes| encode::decode_png(&bytes))
                                        .map(|bitmap| Capture { rect: lx_core::Rect::new(0, 0, bitmap.width() as i32, bitmap.height() as i32), bitmap: Arc::new(bitmap), app: e.app.clone(), title: e.title.clone() }),
                                },
                            };
                            match result {
                                Ok(capture) => reply(Reply::Loaded { purpose, capture: Some(capture), error: None }),
                                Err(error) => reply(Reply::Loaded { purpose, capture: None, error: Some(error) }),
                            }
                        }
                        Job::Delete { id } => {
                            if let Some(h) = history.as_ref() {
                                let _ = h.delete(id);
                            }
                            reply(Reply::Changed);
                        }
                        Job::Clear => {
                            if let Some(h) = history.as_ref() {
                                // Removes the records, not the image files.
                                if let Ok(removed) = h.prune(0) {
                                    log::info!("history cleared: {} entries removed", removed.len());
                                }
                            }
                            reply(Reply::Changed);
                        }
                    }
                }
            })
            .ok();
        Self { tx }
    }

    pub fn send(&self, job: Job) {
        let _ = self.tx.send(job);
    }
}

/// Writes an encoded capture. Returns the path and the file size.
fn save(png: &Arc<Vec<u8>>, dir: &Path, clipboard_generation: Option<u64>) -> Result<(PathBuf, u64), String> {
    if let Some(generation) = clipboard_generation {
        // A paste of the "PNG" clipboard format now costs nothing.
        lx_platform::os::clipboard::provide_png(generation, png.clone());
    }
    let now = chrono::Local::now();
    let dir = dir.join(now.format("%Y-%m").to_string());
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let path = pipeline::unique_path(&dir, &pipeline::file_name(now));
    std::fs::write(&path, png.as_slice()).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok((path, png.len() as u64))
}

/// The MIME type to upload a file as, from its extension.
pub fn mime_for(path: &std::path::Path) -> &'static str {
    match path.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).as_deref() {
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("gif") => "image/gif",
        Some("webp") => "image/webp",
        Some("bmp") => "image/bmp",
        Some("tif" | "tiff") => "image/tiff",
        Some("mp4") => "video/mp4",
        Some("webm") => "video/webm",
        _ => "application/octet-stream",
    }
}

/// Uploads on its own thread: a slow server must not hold up saving or searching.
fn spawn_upload(seq: u64, dest: Destination, name: String, png: Arc<Vec<u8>>, mime: &'static str, history_id: Option<i64>, store: Sender<Job>, proxy: EventLoopProxy<UserEvent>) {
    let _ = std::thread::Builder::new().name("lx-upload".into()).spawn(move || {
        let t = Instant::now();
        let file = upload::File { name: &name, mime, bytes: &png };
        let result = match upload::upload(&dest, &file, std::time::Duration::from_secs(60)) {
            Ok(done) => {
                log::info!("uploaded to {} in {:.0} ms", dest.name, t.elapsed().as_secs_f64() * 1000.0);
                if let Some(id) = history_id {
                    let _ = store.send(Job::SetUrl { id, url: done.url.clone() });
                }
                Ok(done.url)
            }
            Err(e) => {
                // `Display` of the error never includes the response body or credentials.
                log::warn!("upload to {} failed: {e}", dest.name);
                Err(e.to_string())
            }
        };
        let _ = proxy.send_event(UserEvent::Service(Reply::Uploaded { seq, destination: dest.name.clone(), result }));
    });
}