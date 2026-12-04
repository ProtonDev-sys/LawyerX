//! ShareX's Image combiner (ShareX.Tools/Tools/ImageCombiner): a list of images, the layout
//! (orientation, alignment, spacing, wrap, auto fill) kept in the task settings at
//! `ToolsSettings.ImageCombinerOptions`, a live preview, and "Combine images", which sends the
//! result to the after-capture tasks. Spec: docs/port/image-tools-spec.md section 1.

use crate::editor::Gpu;
use crate::settings::Settings;
use crate::sx::Sx;
use crate::toolwin::{self as tw, ImageList, Pick, ToolRequest, Worker, CONTROL_H, HEADING_H};
use egui::{pos2, vec2, Rect, TextureId};
use lx_core::imagetools::layout::{self, Align};
use lx_core::Bitmap;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

const PATH: &str = "ToolsSettings.ImageCombinerOptions";
/// The preview texture's long side at most (it is shown fitted in the panel).
const PREVIEW_MAX: u32 = 2048;

/// ImageCombinerOptions (`ICO:28-35`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Options {
    pub horizontal: bool,
    pub align: Align,
    pub space: i64,
    pub wrap_after: i64,
    pub auto_fill: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self { horizontal: false, align: Align::LeftOrTop, space: 0, wrap_after: 0, auto_fill: true }
    }
}

impl Options {
    /// From the task settings JSON (enums as names, or as numbers).
    pub fn from_json(v: Option<&Value>) -> Self {
        let d = Self::default();
        let Some(v) = v else { return d };
        let name_or = |k: &str, names: &[&str]| -> Option<usize> {
            match v.get(k)? {
                Value::String(s) => names.iter().position(|n| n.eq_ignore_ascii_case(s)),
                Value::Number(n) => n.as_u64().map(|n| n as usize).filter(|n| *n < names.len()),
                _ => None,
            }
        };
        Self {
            horizontal: name_or("Orientation", &["Horizontal", "Vertical"]).map(|i| i == 0).unwrap_or(d.horizontal),
            align: name_or("Alignment", &["LeftOrTop", "Center", "RightOrBottom"]).map(|i| [Align::LeftOrTop, Align::Center, Align::RightOrBottom][i]).unwrap_or(d.align),
            space: v.get("Space").and_then(Value::as_i64).unwrap_or(d.space),
            wrap_after: v.get("WrapAfter").and_then(Value::as_i64).unwrap_or(d.wrap_after),
            auto_fill: v.get("AutoFillBackground").and_then(Value::as_bool).unwrap_or(d.auto_fill),
        }
    }

    pub fn to_json(self) -> Value {
        json!({
            "Orientation": if self.horizontal { "Horizontal" } else { "Vertical" },
            "Alignment": match self.align { Align::LeftOrTop => "LeftOrTop", Align::Center => "Center", Align::RightOrBottom => "RightOrBottom" },
            "Space": self.space,
            "WrapAfter": self.wrap_after,
            "AutoFillBackground": self.auto_fill,
        })
    }
}

/// Decoded images by path and file time, shared with the workers so options can change
/// without rereading. A file saved again is read again; failures are not kept.
type Cache = Arc<Mutex<HashMap<PathBuf, (Option<std::time::SystemTime>, Arc<Bitmap>)>>>;

fn load_all(cache: &Cache, files: &[PathBuf]) -> Vec<Arc<Bitmap>> {
    files
        .iter()
        .filter_map(|f| {
            let time = std::fs::metadata(f).and_then(|m| m.modified()).ok();
            let hit = cache.lock().ok().and_then(|c| c.get(f).filter(|(t, _)| *t == time).map(|(_, b)| b.clone()));
            if hit.is_some() {
                return hit;
            }
            let b = Arc::new(tw::load(f)?);
            if let Ok(mut c) = cache.lock() {
                c.insert(f.clone(), (time, b.clone()));
            }
            Some(b)
        })
        .collect()
}

/// Forgets images no longer listed.
fn prune(cache: &Cache, files: &[PathBuf]) {
    if let Ok(mut c) = cache.lock() {
        c.retain(|k, _| files.contains(k));
    }
}

/// CombineImages over files (`SIO:1885-1918`): files that fail to load are skipped.
pub fn combine_files(cache: &Cache, files: &[PathBuf], o: Options) -> Option<Bitmap> {
    let images = load_all(cache, files);
    layout::combine(&images, o.horizontal, o.align, o.space.max(0) as u32, o.wrap_after.max(0) as u32, o.auto_fill)
}

#[derive(Default)]
pub struct CombinerWin {
    pub list: ImageList,
    pub options: Option<Options>,
    cache: Cache,
    preview: Option<(TextureId, (u32, u32))>,
    preview_job: Worker<Option<Bitmap>>,
    combine_job: Worker<Option<Bitmap>>,
    /// The preview needs remaking.
    dirty: bool,
    requests: Vec<ToolRequest>,
}

impl CombinerWin {
    pub fn picked(&mut self, paths: Vec<PathBuf>) {
        if self.list.add(paths) > 0 || !self.list.items.is_empty() {
            self.dirty = true;
        }
    }

    /// `CanCombine` (`ICVM:110`).
    pub fn can_combine(&self) -> bool {
        self.list.items.len() > 1 && !self.combine_job.busy()
    }

    fn set_options(&mut self, o: Options, s: &mut Settings) {
        if self.options != Some(o) {
            self.options = Some(o);
            s.task_mut().set(PATH, o.to_json());
            self.requests.push(ToolRequest::SaveSettings);
            self.dirty = true;
        }
    }

    pub fn show(&mut self, ui: &mut egui::Ui, gpu: &mut Gpu, s: &mut Settings, dark: bool) -> Vec<ToolRequest> {
        let sx = Sx::of(dark);
        let o = *self.options.get_or_insert_with(|| Options::from_json(s.task_doc().get(PATH)));
        let full = ui.max_rect();
        ui.painter().rect_filled(full, 0.0, sx.bg_main);
        let dropped = tw::dropped(ui);
        if !dropped.is_empty() {
            self.picked(dropped);
        }
        if let Some(b) = self.combine_job.take().flatten() {
            self.requests.push(ToolRequest::RunImageTask(Arc::new(b)));
        }
        // A preview that could not be made keeps the last one (`ICVM:284`).
        if let Some(b) = self.preview_job.take().flatten() {
            tw::replace_texture(gpu, &mut self.preview, Some(&b));
        }
        let inner = full.shrink(16.0);
        let body = Rect::from_min_max(inner.min, pos2(inner.max.x, inner.max.y - CONTROL_H - 12.0));

        // The list (`IC.axaml:22-85`).
        let left = Rect::from_min_size(body.min, vec2(440.0, body.height()));
        tw::panel(ui.painter(), left, &sx);
        let li = left.shrink(12.0);
        let mut x = li.min.x;
        let mut tool = |ui: &mut egui::Ui, icon: &str, text: &str, enabled: bool| {
            let w = tw::button_w(ui, Some(icon), text);
            let clicked = tw::button(ui, &sx, Rect::from_min_size(pos2(x, li.min.y), vec2(w, CONTROL_H)), ui.scope_id().with(("ic", icon)), Some(icon), text, enabled).clicked();
            x += w + 8.0;
            clicked
        };
        let add = tool(ui, "plus", "Add...", true);
        let remove = tool(ui, "trash", "", self.list.can_remove());
        let sel = self.list.selected_item();
        let up = tool(ui, "arrow-up", "", sel.is_some_and(|i| i > 0));
        let down = tool(ui, "arrow-down", "", sel.is_some_and(|i| i + 1 < self.list.items.len()));
        ui.painter().text(pos2(li.max.x, li.min.y + CONTROL_H / 2.0), egui::Align2::RIGHT_CENTER, tw::count_text(self.list.items.len()), tw::font(false), sx.text_secondary);
        let lb = Rect::from_min_max(pos2(li.min.x, li.min.y + CONTROL_H + 10.0), li.max);
        self.list.show(ui, &sx, lb, ui.scope_id().with("ic-list"), false);
        if self.list.items.is_empty() {
            tw::hint(ui.painter(), lb, "drag-drop-upload", 42.0, &[("Drop images here or use the Add button", tw::font(false), sx.text_secondary)], 8.0, &sx);
        }
        if add {
            self.requests.push(ToolRequest::Pick { slot: 0, pick: Pick::Images { title: "Add images", many: true } });
        }
        if remove {
            self.list.remove_selected();
            self.dirty = true;
        }
        if (up && self.list.move_selected(-1)) || (down && self.list.move_selected(1)) {
            self.dirty = true;
        }

        // Layout (`IC.axaml:88-128`).
        let right = Rect::from_min_max(pos2(left.max.x + 12.0, body.min.y), body.max);
        let lay_h = 1.0 + 16.0 + HEADING_H + 10.0 + 32.0 + 10.0 + CONTROL_H + 10.0 + CONTROL_H + 16.0 + 1.0;
        let lay = Rect::from_min_size(right.min, vec2(right.width(), lay_h));
        tw::panel(ui.painter(), lay, &sx);
        let c = lay.shrink(17.0);
        tw::heading(ui.painter(), Rect::from_min_size(c.min, vec2(c.width(), HEADING_H)), "Layout", &sx);
        let mut n = o;
        let mut y = c.min.y + HEADING_H + 10.0;
        tw::label(ui.painter(), Rect::from_min_size(pos2(c.min.x, y), vec2(120.0, 32.0)), "Orientation", &sx, false);
        let mut rx = c.min.x + 130.0;
        for (horizontal, text) in [(true, "Horizontal"), (false, "Vertical")] {
            let (clicked, w) = tw::radio(ui, &sx, pos2(rx, y + 16.0), ui.scope_id().with(("orient", horizontal)), text, n.horizontal == horizontal, tw::font(false), true);
            if clicked {
                n.horizontal = horizontal;
            }
            rx += w + 16.0;
        }
        y += 32.0 + 10.0;
        // Columns 120,*,120,* with 10 between.
        let star = (c.width() - 120.0 * 2.0 - 30.0) / 2.0;
        let cols = [c.min.x, c.min.x + 130.0, c.min.x + 130.0 + star + 10.0, c.min.x + 260.0 + star + 10.0];
        tw::label(ui.painter(), Rect::from_min_size(pos2(cols[0], y), vec2(120.0, CONTROL_H)), "Alignment", &sx, false);
        let aligns: [&str; 3] = if n.horizontal { ["Top", "Center", "Bottom"] } else { ["Left", "Center", "Right"] };
        let current = [Align::LeftOrTop, Align::Center, Align::RightOrBottom].iter().position(|a| *a == n.align).unwrap_or(0);
        if let Some(i) = tw::combo(ui, &sx, Rect::from_min_size(pos2(cols[1], y), vec2(star, CONTROL_H)), ui.scope_id().with("align"), current, &aligns, &[], true) {
            n.align = [Align::LeftOrTop, Align::Center, Align::RightOrBottom][i];
        }
        tw::label(ui.painter(), Rect::from_min_size(pos2(cols[2], y), vec2(120.0, CONTROL_H)), "Spacing", &sx, false);
        tw::number(ui, &sx, Rect::from_min_size(pos2(cols[3], y), vec2(star, CONTROL_H)), ui.scope_id().with("space"), &mut n.space, 0, 1000, true);
        y += CONTROL_H + 10.0;
        tw::label(ui.painter(), Rect::from_min_size(pos2(cols[0], y), vec2(120.0, CONTROL_H)), "Wrap after", &sx, false);
        tw::number(ui, &sx, Rect::from_min_size(pos2(cols[1], y), vec2(star, CONTROL_H)), ui.scope_id().with("wrap"), &mut n.wrap_after, 0, 1000, true);
        tw::check(ui, &sx, pos2(cols[2], y + CONTROL_H / 2.0), ui.scope_id().with("autofill"), "Auto fill background", &mut n.auto_fill, false, true);
        self.set_options(n, s);

        // Preview (`IC.axaml:130-148`): Stretch=Uniform, so it is enlarged too.
        let pv = Rect::from_min_max(pos2(right.min.x, lay.max.y + 12.0), right.max);
        tw::panel(ui.painter(), pv, &sx);
        let pa = pv.shrink(17.0);
        match self.preview.filter(|_| self.list.items.len() > 1) {
            Some((tex, size)) => {
                let r = tw::image_bounds(pa, size, false);
                ui.painter().with_clip_rect(pv.shrink(1.0)).image(tex, r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), egui::Color32::WHITE);
            }
            None => tw::hint(ui.painter(), pa, "images", 46.0, &[("Add at least two images to preview", tw::font(false), sx.text_secondary)], 8.0, &sx),
        }

        // Combine images (`IC.axaml:152-161`).
        let bw = tw::button_w(ui, Some("combine"), "Combine images");
        let br = Rect::from_min_size(pos2(inner.max.x - bw, inner.max.y - CONTROL_H), vec2(bw, CONTROL_H));
        if tw::button(ui, &sx, br, ui.scope_id().with("combine"), Some("combine"), "Combine images", self.can_combine()).clicked() {
            let (cache, files, o) = (self.cache.clone(), self.list.items.clone(), n);
            self.combine_job.start(ui.ctx(), std::time::Duration::ZERO, move || combine_files(&cache, &files, o));
        }

        // RefreshPreviewAsync (`ICVM:270-298`): straight away, newest wins.
        if std::mem::take(&mut self.dirty) {
            if self.list.items.len() < 2 {
                self.preview_job.cancel();
                tw::replace_texture(gpu, &mut self.preview, None);
            } else {
                prune(&self.cache, &self.list.items);
                let (cache, files) = (self.cache.clone(), self.list.items.clone());
                self.preview_job.start(ui.ctx(), std::time::Duration::ZERO, move || {
                    let b = combine_files(&cache, &files, n)?;
                    let (w, h) = lx_core::imagetools::fit_long_side(b.width(), b.height(), PREVIEW_MAX);
                    Some(if (w, h) == (b.width(), b.height()) { b } else { lx_core::imagetools::draw::scaled(&b, w, h, lx_core::imagetools::Sampling::Mitchell) })
                });
            }
        }
        std::mem::take(&mut self.requests)
    }

    #[cfg(test)]
    pub fn wait_preview(&mut self, gpu: &mut Gpu) -> bool {
        let t = std::time::Instant::now();
        while t.elapsed() < std::time::Duration::from_secs(10) {
            if let Some(b) = self.preview_job.take() {
                tw::replace_texture(gpu, &mut self.preview, b.as_ref());
                return b.is_some();
            }
            if !self.preview_job.busy() {
                return false;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn options_read_and_write_sharex_json() {
        let d = Options::from_json(None);
        assert_eq!(d, Options::default());
        assert!(!d.horizontal && d.auto_fill);
        let v = json!({"Orientation": "Horizontal", "Alignment": "Center", "Space": 5, "WrapAfter": 3, "AutoFillBackground": false});
        let o = Options::from_json(Some(&v));
        assert_eq!(o, Options { horizontal: true, align: Align::Center, space: 5, wrap_after: 3, auto_fill: false });
        assert_eq!(o.to_json(), v);
        // Numbers too (enum values).
        let o = Options::from_json(Some(&json!({"Orientation": 0, "Alignment": 2})));
        assert!(o.horizontal);
        assert_eq!(o.align, Align::RightOrBottom);
    }

    #[test]
    fn combining_files_skips_unreadable_ones() {
        let dir = std::env::temp_dir().join(format!("lawyerx-test-combine-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let a = dir.join("a.png");
        let b = dir.join("b.png");
        std::fs::write(&a, lx_core::encode::png_bytes(&Bitmap::filled(4, 2, [1, 1, 1, 255]), lx_core::encode::PngEffort::Fast).unwrap()).unwrap();
        std::fs::write(&b, lx_core::encode::png_bytes(&Bitmap::filled(2, 3, [2, 2, 2, 255]), lx_core::encode::PngEffort::Fast).unwrap()).unwrap();
        let bad = dir.join("bad.png");
        std::fs::write(&bad, b"not an image").unwrap();
        let cache = Cache::default();
        let out = combine_files(&cache, &[a.clone(), bad.clone(), b.clone()], Options::default()).unwrap();
        assert_eq!((out.width(), out.height()), (4, 5));
        assert!(combine_files(&cache, &[a.clone(), bad], Options::default()).is_none(), "one readable image is not enough");
        let mut w = CombinerWin::default();
        w.picked(vec![a, dir.join("missing.png"), b]);
        assert_eq!(w.list.items.len(), 2);
        assert!(w.can_combine());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
