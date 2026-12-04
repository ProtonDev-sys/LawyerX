//! ShareX's ImageViewerWindow (ShareX.HelpersLib/Presentation/ImageViewer): one image over
//! the whole active screen on the checkerboard, shrunk to fit (never enlarged), its place,
//! name and size in a pill at the top, and arrows to step through the other images of its
//! folder or list. Ctrl+wheel zooms at the pointer, the middle button resets, the wheel and
//! the arrow keys step, and a click, Escape, Enter or Space close it (as does leaving it).
//! Spec: docs/port/common-dialogs-spec.md section 5.

use crate::dlgui;
use crate::editor::Gpu;
use crate::sx::{self, Sx};
use crate::theme;
use egui::{pos2, vec2, CornerRadius, Id, Key, Pos2, Rect, Sense, Stroke, StrokeKind, TextureId};
use lx_core::Bitmap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// IVW.cs:47-49.
const MIN_ZOOM: f32 = 0.1;
const MAX_ZOOM: f32 = 10.0;
const ZOOM_FACTOR: f32 = 1.2;

/// FileHelpers.ImageFileExtensions (FileHelpers.cs:42).
pub const IMAGE_EXTS: [&str; 7] = ["jpg", "jpeg", "png", "gif", "bmp", "ico", "webp"];

pub fn is_image_file(p: &Path) -> bool {
    p.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).is_some_and(|e| IMAGE_EXTS.contains(&e.as_str()))
}

/// The image files of a folder, in name order (Directory.GetFiles on NTFS, which compares
/// names upper-cased).
pub fn image_files_in(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir)
        .map(|rd| rd.filter_map(|e| e.ok()).filter(|e| e.file_type().is_ok_and(|t| !t.is_dir())).map(|e| e.path()).filter(|p| is_image_file(p)).collect())
        .unwrap_or_default();
    v.sort_by_key(|p| p.file_name().map(|n| n.to_string_lossy().to_uppercase()).unwrap_or_default());
    v
}

/// The zoom (ShareX's MatrixTransform: scale `k` about the image's top-left, then moved by `t`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Zoom {
    pub k: f32,
    pub t: egui::Vec2,
}

impl Default for Zoom {
    fn default() -> Self {
        Self { k: 1.0, t: egui::Vec2::ZERO }
    }
}

impl Zoom {
    /// IVW.cs:119-138: `notches` of the wheel at `local`, a point in the image's own
    /// (untransformed) layout, which stays under the pointer.
    pub fn at(self, local: egui::Vec2, notches: f32) -> Zoom {
        let k = (self.k * ZOOM_FACTOR.powf(notches)).clamp(MIN_ZOOM, MAX_ZOOM);
        Zoom { k, t: self.t + local * (self.k - k) }
    }

    /// Where the image's layout rectangle is drawn.
    pub fn apply(self, layout: Rect) -> Rect {
        Rect::from_min_size(layout.min + self.t, layout.size() * self.k)
    }
}

/// The image's layout: centred, shrunk to fit and never enlarged (Stretch="Uniform"
/// StretchDirection="DownOnly"). Sizes in points; `px` is the image's pixel size shown one
/// image pixel per screen pixel.
pub fn fit(area: Rect, px: (u32, u32), ppp: f32) -> Rect {
    let size = vec2(px.0 as f32, px.1 as f32) / ppp;
    let k = (area.width() / size.x).min(area.height() / size.y).min(1.0);
    Rect::from_center_size(area.center(), size * k)
}

enum Shown {
    /// Images from files: the list and which one.
    Files(Vec<PathBuf>, usize),
    /// An image handed over in memory, with the name to show.
    Memory(Option<String>),
}

pub struct ImageViewer {
    shown: Shown,
    image: Option<Arc<Bitmap>>,
    tex: Option<TextureId>,
    /// The texture is out of date.
    dirty: bool,
    pub zoom: Zoom,
    /// ShareX's SupportWrap (off): the arrows stop at the ends.
    pub wrap: bool,
    pub closed: bool,
}

impl ImageViewer {
    fn empty(shown: Shown) -> Self {
        Self { shown, image: None, tex: None, dirty: true, zoom: Zoom::default(), wrap: false, closed: false }
    }

    /// IVVM.cs:84-107: the file, with the other images of its folder to step through.
    pub fn file(path: &Path) -> Option<Self> {
        if !path.is_file() || !is_image_file(path) {
            return None;
        }
        let mut files = path.parent().map(image_files_in).unwrap_or_default();
        let at = files.iter().position(|p| p.as_os_str().to_string_lossy().eq_ignore_ascii_case(&path.as_os_str().to_string_lossy()));
        let at = match at {
            Some(i) => i,
            None => {
                files = vec![path.to_path_buf()];
                0
            }
        };
        let mut v = Self::empty(Shown::Files(files, at));
        v.load().then_some(v)
    }

    /// IVVM.cs:109-141: a list (missing and non-image files left out), starting at `selected`.
    pub fn files(list: &[PathBuf], selected: usize) -> Option<Self> {
        let mut files = Vec::new();
        let mut at = None;
        for (i, p) in list.iter().enumerate() {
            if !p.is_file() || !is_image_file(p) {
                continue;
            }
            if i == selected {
                at = Some(files.len());
            }
            files.push(p.clone());
        }
        if files.is_empty() {
            return None;
        }
        let at = at.unwrap_or(selected.min(files.len() - 1));
        let mut v = Self::empty(Shown::Files(files, at));
        v.load().then_some(v)
    }

    /// IVVM.cs:143-166: an image in memory.
    pub fn bitmap(image: Arc<Bitmap>, name: Option<String>) -> Option<Self> {
        if image.width() == 0 || image.height() == 0 {
            return None;
        }
        let mut v = Self::empty(Shown::Memory(name));
        v.image = Some(image);
        Some(v)
    }

    fn load(&mut self) -> bool {
        let Shown::Files(files, at) = &self.shown else { return self.image.is_some() };
        match crate::services::load_file(&files[*at]) {
            Ok(b) => {
                self.image = Some(Arc::new(b));
                self.dirty = true;
                // A different image starts unzoomed (IVW.cs:62-63).
                self.zoom = Zoom::default();
                true
            }
            Err(e) => {
                log::warn!("Failed to load image '{}': {e}", files[*at].display());
                false
            }
        }
    }

    fn count(&self) -> usize {
        match &self.shown {
            Shown::Files(f, _) => f.len(),
            Shown::Memory(_) => 0,
        }
    }

    pub fn index(&self) -> usize {
        match &self.shown {
            Shown::Files(_, i) => *i,
            Shown::Memory(_) => 0,
        }
    }

    pub fn can_left(&self) -> bool {
        self.count() > 1 && (self.wrap || self.index() > 0)
    }

    pub fn can_right(&self) -> bool {
        self.count() > 1 && (self.wrap || self.index() + 1 < self.count())
    }

    /// IVVM.cs:168-190.
    pub fn navigate(&mut self, offset: i32) {
        let n = self.count();
        if n < 2 {
            return;
        }
        let i = self.index() as i32 + offset;
        let next = if self.wrap { i.rem_euclid(n as i32) } else { i.clamp(0, n as i32 - 1) } as usize;
        if next != self.index() {
            if let Shown::Files(_, at) = &mut self.shown {
                *at = next;
            }
            self.load();
        }
    }

    /// IVVM.cs:233-255: "2 / 14  |  name.png  |  1920 × 1080".
    pub fn status(&self) -> String {
        let mut parts = Vec::new();
        if self.count() > 1 {
            parts.push(format!("{} / {}", self.index() + 1, self.count()));
        }
        let name = match &self.shown {
            Shown::Files(f, i) => f[*i].file_name().map(|n| n.to_string_lossy().into_owned()),
            Shown::Memory(n) => n.clone().filter(|n| !n.trim().is_empty()),
        };
        if let Some(name) = name {
            parts.push(if name.chars().count() > 128 { format!("{}...", name.chars().take(125).collect::<String>()) } else { name });
        }
        if let Some(b) = &self.image {
            parts.push(format!("{} × {}", b.width(), b.height()));
        }
        parts.join("  |  ")
    }

    /// Leaving the window closes it (IVW.cs:190-196).
    pub fn focus_lost(&mut self) {
        if self.image.is_some() {
            self.closed = true;
        }
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, gpu: &mut Gpu, dark: bool) {
        let sx = Sx::of(dark);
        let full = ui.max_rect();
        let p = ui.painter().clone();
        p.rect_filled(full, 0.0, sx.bg_main);
        dlgui::checker(&p, full, &sx, 15.0);
        if self.dirty {
            if let Some(t) = self.tex.take() {
                gpu.free(t);
            }
            self.tex = self.image.as_ref().and_then(|b| gpu.upload(b, false));
            self.dirty = false;
        }
        let ppp = ui.ctx().pixels_per_point();
        let layout = self.image.as_ref().map(|b| fit(full, (b.width(), b.height()), ppp));

        // The image area takes clicks; the arrows, added after it, win over it.
        let area = ui.interact(full, Id::NULL.with("iv-area"), Sense::click());
        if let (Some(tex), Some(layout)) = (self.tex, layout) {
            let shown = self.zoom.apply(layout);
            p.with_clip_rect(full).image(tex, shown, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), egui::Color32::WHITE);
        }

        // The pill (tool-panel, padding 10,7, 16 from the top).
        if self.image.is_some() {
            let font = theme::ui(sx::FONT);
            let g = p.layout_no_wrap(self.status(), font, sx.text);
            let pill = Rect::from_min_size(pos2(full.center().x - (g.size().x + 22.0) / 2.0, full.min.y + 16.0), g.size() + vec2(22.0, 16.0));
            p.rect_filled(pill, CornerRadius::same(4), sx.bg_panel);
            p.rect_stroke(pill, CornerRadius::same(4), Stroke::new(1.0, sx.border), StrokeKind::Inside);
            p.galley(pill.min + vec2(11.0, 8.0), g, sx.text);
        }

        // The arrows: 72 x 96, 20 from the sides, 38 px chevrons.
        let mut step = 0;
        if self.can_left() {
            let r = Rect::from_min_size(pos2(full.min.x + 20.0, full.center().y - 48.0), vec2(72.0, 96.0));
            if dlgui::icon_button(ui, &sx, r, Id::NULL.with("iv-left"), "chevron-left", 38.0, true, None).clicked() {
                step = -1;
            }
        }
        if self.can_right() {
            let r = Rect::from_min_size(pos2(full.max.x - 20.0 - 72.0, full.center().y - 48.0), vec2(72.0, 96.0));
            if dlgui::icon_button(ui, &sx, r, Id::NULL.with("iv-right"), "chevron-right", 38.0, true, None).clicked() {
                step = 1;
            }
        }

        // IVW.cs:100-117: left or right button closes, middle resets the zoom.
        if area.clicked() || area.secondary_clicked() {
            self.closed = true;
        }
        if area.middle_clicked() {
            self.zoom = Zoom::default();
        }

        // The wheel: with Ctrl it zooms at the pointer, without it steps.
        let (wheel, ctrl, pointer, keys) = ui.input(|i| {
            let mut notches = 0.0;
            let mut ctrl = i.modifiers.ctrl;
            for e in &i.events {
                if let egui::Event::MouseWheel { unit, delta, modifiers, .. } = e {
                    ctrl |= modifiers.ctrl;
                    notches += match unit {
                        egui::MouseWheelUnit::Line => delta.y,
                        egui::MouseWheelUnit::Point => delta.y / 50.0,
                        egui::MouseWheelUnit::Page => delta.y * 3.0,
                    };
                }
            }
            let keys = [Key::ArrowLeft, Key::ArrowRight, Key::Escape, Key::Enter, Key::Space].map(|k| i.key_pressed(k));
            (notches, ctrl, i.pointer.hover_pos(), keys)
        });
        if wheel != 0.0 && area.hovered() {
            if ctrl {
                if let (Some(layout), Some(at)) = (layout, pointer) {
                    self.zoom = self.zoom.at(local_of(self.zoom, layout, at), wheel);
                }
            } else if wheel > 0.0 && self.can_left() {
                step = -1;
            } else if wheel < 0.0 && self.can_right() {
                step = 1;
            }
        }
        let [left, right, esc, enter, space] = keys;
        if left {
            step = -1;
        }
        if right {
            step = 1;
        }
        if esc || enter || space {
            self.closed = true;
        }
        if step != 0 {
            self.navigate(step);
        }
    }
}

/// A screen point in the image's own layout coordinates (before the zoom).
fn local_of(z: Zoom, layout: Rect, at: Pos2) -> egui::Vec2 {
    (at - layout.min - z.t) / z.k
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(names: &[&str]) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("lx-viewer-{}-{}", std::process::id(), names.len()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let png = lx_core::encode::png_bytes(&Bitmap::new(4, 3), lx_core::encode::PngEffort::Fast).unwrap();
        for n in names {
            std::fs::write(dir.join(n), if n.ends_with(".png") { png.clone() } else { b"x".to_vec() }).unwrap();
        }
        dir
    }

    #[test]
    fn a_file_brings_its_folder() {
        let dir = folder(&["b.png", "A.png", "notes.txt", "c.png"]);
        let v = ImageViewer::file(&dir.join("b.png")).unwrap();
        assert_eq!(v.index(), 1, "name order, any case: A, b, c");
        assert_eq!(v.status(), "2 / 3  |  b.png  |  4 × 3");
        assert!(v.can_left() && v.can_right());
        assert!(ImageViewer::file(&dir.join("notes.txt")).is_none());
        assert!(ImageViewer::file(&dir.join("missing.png")).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn stepping_stops_at_the_ends() {
        let dir = folder(&["1.png", "2.png", "3.png", "4.png", "5.png"]);
        let list: Vec<PathBuf> = ["1.png", "x.png", "3.png", "5.png"].iter().map(|n| dir.join(n)).collect();
        // x.png is left out; the selected 3.png is then the second.
        let mut v = ImageViewer::files(&list, 2).unwrap();
        assert_eq!(v.index(), 1);
        v.navigate(5);
        assert_eq!(v.index(), 2);
        assert!(!v.can_right());
        v.navigate(-9);
        assert_eq!((v.index(), v.can_left()), (0, false));
        v.wrap = true;
        v.navigate(-1);
        assert_eq!(v.index(), 2);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn memory_images_and_their_name() {
        let v = ImageViewer::bitmap(Arc::new(Bitmap::new(1920, 1080)), Some("QR code".into())).unwrap();
        assert_eq!(v.status(), "QR code  |  1920 × 1080");
        assert!(!v.can_left() && !v.can_right());
        assert!(ImageViewer::bitmap(Arc::new(Bitmap::new(0, 0)), None).is_none());
        let long = "x".repeat(200);
        let v = ImageViewer::bitmap(Arc::new(Bitmap::new(2, 2)), Some(long)).unwrap();
        assert!(v.status().starts_with(&format!("{}...  |", "x".repeat(125))));
    }

    #[test]
    fn zoom_keeps_the_point_under_the_pointer() {
        let layout = Rect::from_min_size(pos2(100.0, 50.0), vec2(400.0, 300.0));
        let at = pos2(180.0, 120.0);
        let z = Zoom::default();
        let z2 = z.at(local_of(z, layout, at), 2.0);
        assert!((z2.k - 1.44).abs() < 1e-5);
        let local = local_of(z, layout, at);
        let shown = z2.apply(layout);
        let back = shown.min + local * z2.k;
        assert!((back - at).length() < 1e-3, "{back:?}");
        assert_eq!(Zoom::default().at(egui::Vec2::ZERO, -50.0).k, MIN_ZOOM);
        assert_eq!(Zoom::default().at(egui::Vec2::ZERO, 50.0).k, MAX_ZOOM);
    }

    #[test]
    fn fit_only_shrinks() {
        let area = Rect::from_min_size(pos2(0.0, 0.0), vec2(1000.0, 500.0));
        assert_eq!(fit(area, (200, 100), 1.0), Rect::from_center_size(pos2(500.0, 250.0), vec2(200.0, 100.0)));
        assert_eq!(fit(area, (4000, 1000), 1.0).size(), vec2(1000.0, 250.0));
        // One image pixel per screen pixel at 150 %.
        assert_eq!(fit(area, (300, 150), 1.5).size(), vec2(200.0, 100.0));
    }
}
