//! The image editor's File menu (New..., Open, New from screenshot, Save as...) and its
//! Image effects menu's Resize image, Resize canvas, Crop image and Auto crop image
//! (MainViewModel and EditorCore's ResizeImage, ResizeCanvas, Crop and AutoCrop), with the
//! small dialogs they open.

use super::*;
use crate::vtkit as k;

/// One of the small dialogs.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum EditDialog {
    /// NewImageDialog: 800 x 600, transparent or a colour.
    New { w: f64, h: f64, transparent: bool, color: String },
    /// Width and height, keeping the shape when asked.
    Resize { w: f64, h: f64, keep: bool },
    /// Space added on each side (negative cuts), in the canvas fill colour.
    Canvas { top: f64, right: f64, bottom: f64, left: f64 },
    Crop { x: f64, y: f64, w: f64, h: f64 },
}

/// FindContentBounds: the box of pixels that differ from `bg` by more than `tolerance` on
/// any channel; None when none do.
pub(crate) fn content_bounds(b: &Bitmap, bg: [u8; 4], tolerance: u8) -> Option<Rect> {
    let (w, h) = (b.width() as i32, b.height() as i32);
    let (mut x0, mut y0, mut x1, mut y1) = (w, h, -1, -1);
    let px = b.bgra();
    for y in 0..h {
        for x in 0..w {
            let i = ((y * w + x) * 4) as usize;
            if (0..4).any(|c| px[i + c].abs_diff(bg[c]) > tolerance) {
                x0 = x0.min(x);
                y0 = y0.min(y);
                x1 = x1.max(x);
                y1 = y1.max(y);
            }
        }
    }
    (x1 >= 0).then(|| Rect::new(x0, y0, x1 - x0 + 1, y1 - y0 + 1))
}

fn parse_colour(s: &str) -> Option<[u8; 4]> {
    let h = s.trim().trim_start_matches('#');
    let v = u32::from_str_radix(h, 16).ok()?;
    match h.len() {
        6 => Some([(v >> 16) as u8, (v >> 8) as u8, v as u8, 255]),
        8 => Some([(v >> 16) as u8, (v >> 8) as u8, v as u8, (v >> 24) as u8]),
        _ => None,
    }
}

impl Editor {
    /// LoadImage: a fresh start on `bitmap` (no annotations, no undo), as Open and New do.
    pub fn load_image(&mut self, mut bitmap: Bitmap, source: String) {
        bitmap.premultiply();
        self.commit_text();
        self.doc = Document::new(bitmap.width(), bitmap.height());
        self.base = Arc::new(bitmap);
        self.before_transform.clear();
        self.after_transform.clear();
        self.source = source;
        self.insert_pending = None;
        self.edit_dialog = None;
        self.reset_view();
        self.mark_saved();
    }

    /// Open: the host's file, or why it could not be read.
    pub fn opened(&mut self, result: Result<Bitmap, String>, path: &std::path::Path) {
        match result {
            Ok(b) => {
                self.load_image(b, path.display().to_string());
                self.notify(format!("Image opened.\n{}", path.display()), "image-editor.image");
            }
            Err(e) => self.image_load_failed(&e),
        }
    }

    /// New from screenshot: the capture replaces the image.
    pub fn screenshot_taken(&mut self, b: Bitmap) {
        self.load_image(b, String::new());
    }

    fn new_image(&mut self, w: u32, h: u32, colour: [u8; 4]) {
        // RGBA in, BGRA (straight; `load_image` premultiplies) out.
        self.load_image(Bitmap::filled(w, h, [colour[2], colour[1], colour[0], colour[3]]), String::new());
        self.notify(format!("New image created.\nSize: {w}x{h}"), "file-add");
    }

    /// ResizeImage: the image scaled, the annotations' points with it. One undo step.
    fn resize_image(&mut self, w: u32, h: u32) {
        let (ow, oh) = (self.base.width(), self.base.height());
        if w == 0 || h == 0 || (w, h) == (ow, oh) {
            return;
        }
        self.commit_text();
        let bitmap = lx_core::effects::geom::resize_to((*self.base).clone(), w as i32, h as i32);
        let (sx, sy) = (w as f32 / ow as f32, h as f32 / oh as f32);
        let scale = |p: Pt| Pt::new(p.x * sx, p.y * sy);
        let mut doc = Document::new(w, h);
        doc.copy_pictures_from(&self.doc);
        for item in self.doc.items() {
            let mut shape = item.shape.clone();
            shape.map_points(scale);
            doc.add(shape, Style { sample: item.style.sample.map(scale), ..item.style });
        }
        let old_doc = std::mem::replace(&mut self.doc, doc);
        let old_base = std::mem::replace(&mut self.base, Arc::new(bitmap));
        self.before_transform.push((old_base, old_doc));
        self.after_transform.clear();
        self.reset_view();
        self.notify("Image resized.", "image-effect.resize");
    }

    /// ResizeCanvas: space added (or cut) on each side in the canvas fill colour.
    fn resize_canvas(&mut self, top: i32, right: i32, bottom: i32, left: i32) {
        let (w, h) = (self.base.width() as i32, self.base.height() as i32);
        let frame = Rect::new(-left, -top, w + left + right, h + top + bottom);
        if frame.w < 1 || frame.h < 1 || (top, right, bottom, left) == (0, 0, 0, 0) {
            return;
        }
        self.commit_text();
        self.set_canvas(frame, self.styles.canvas_fill, Rect::new(0, 0, w, h));
        self.reset_view();
        self.notify("Canvas resized.", "image-effect.resize-canvas");
    }

    /// Crop: the image is cut to `r` (kept on the image); annotations move with it.
    fn crop_image(&mut self, r: Rect) {
        let Some(r) = r.intersect(&self.base.bounds()).filter(|r| r.w > 0 && r.h > 0) else { return };
        self.commit_text();
        self.set_canvas(r, self.styles.canvas_fill, r);
        self.reset_view();
        self.notify(format!("Image cropped.\nSize: {}x{}", r.w, r.h), "image-editor.crop");
    }

    /// AutoCrop(10): to what differs from the top-left pixel; a plain image becomes 1 x 1.
    pub(crate) fn auto_crop(&mut self) {
        let bg = self.base.pixel(0, 0);
        let r = content_bounds(&self.base, bg, 10).unwrap_or(Rect::new(0, 0, 1, 1));
        if r == self.base.bounds() {
            return;
        }
        self.commit_text();
        self.set_canvas(r, self.styles.canvas_fill, r);
        self.reset_view();
        self.notify("Image auto-cropped.", "image-editor.crop");
    }

    pub(crate) fn open_dialog(&mut self, d: EditDialog) {
        self.commit_text();
        self.edit_dialog = Some(d);
    }

    /// The open dialog over the editor: its fields, OK and Cancel.
    pub(super) fn edit_dialog_ui(&mut self, ui: &mut egui::Ui, full: ERect) {
        let Some(mut d) = self.edit_dialog.take() else { return };
        let sx = crate::sx::Sx::of(self.dark);
        let (title, rows): (&str, usize) = match &d {
            EditDialog::New { .. } => ("New image", 4),
            EditDialog::Resize { .. } => ("Resize image", 3),
            EditDialog::Canvas { .. } => ("Resize canvas", 4),
            EditDialog::Crop { .. } => ("Crop image", 4),
        };
        let (iw, ih) = (self.base.width() as f64, self.base.height() as f64);
        let mut ok = false;
        let mut cancel = false;
        egui::Area::new(ui.scope_id().with("edit-dialog")).order(egui::Order::Foreground).fixed_pos(full.min).fade_in(false).constrain(false).show(ui.ctx(), |ui| {
            let p = ui.painter().clone();
            let _ = ui.interact(full, ui.scope_id().with("scrim"), Sense::click_and_drag());
            p.rect_filled(full, 0.0, Color32::from_black_alpha(0x80));
            let (w, header) = (360.0, 48.0);
            let body = 20.0 + rows as f32 * 50.0 + 12.0 + 32.0 + 20.0;
            let panel = ERect::from_center_size(full.center(), vec2(w, header + body));
            p.rect_filled(panel, CornerRadius::same(4), sx.bg_panel);
            let _ = ui.interact(panel, ui.scope_id().with("panel"), Sense::click());
            let head = ERect::from_min_size(panel.min, vec2(w, header));
            p.rect_filled(head, CornerRadius { nw: 4, ne: 4, sw: 0, se: 0 }, sx.bg_toolbar);
            p.line_segment([head.left_bottom(), head.right_bottom()], Stroke::new(1.0, sx.border));
            p.text(pos2(head.min.x + 14.0, head.center().y), Align2::LEFT_CENTER, title, theme::ui(15.0), sx.text);
            let x = panel.min.x + 20.0;
            let mut y = head.max.y + 20.0;
            let label_w = 140.0;
            let mut row = |ui: &mut egui::Ui, label: &str, v: &mut f64, min: f64, max: f64, id: &'static str| -> bool {
                p.text(pos2(x, y + 20.0), Align2::LEFT_CENTER, label, theme::ui(13.0), sx.text);
                let r = ERect::from_min_size(pos2(x + label_w, y), vec2(w - 40.0 - label_w, 40.0));
                let changed = k::number(ui, &sx, r, id, v, min, max, 1.0, true);
                y += 50.0;
                changed
            };
            match &mut d {
                EditDialog::New { w: nw, h: nh, transparent, color } => {
                    row(ui, "Width:", nw, 1.0, 30000.0, "new-w");
                    row(ui, "Height:", nh, 1.0, 30000.0, "new-h");
                    let r = ERect::from_min_size(pos2(x, y), vec2(w - 40.0, 40.0));
                    k::check(ui, &sx, r, "new-transparent", "Transparent background", transparent, true, theme::ui(13.0));
                    y += 50.0;
                    p.text(pos2(x, y + 20.0), Align2::LEFT_CENTER, "Background color:", theme::ui(13.0), sx.text);
                    let r = ERect::from_min_size(pos2(x + label_w, y), vec2(w - 40.0 - label_w, 40.0));
                    k::text_box(ui, &sx, r, "new-color", color, "#FFFFFF", !*transparent, false);
                    y += 50.0;
                }
                EditDialog::Resize { w: rw, h: rh, keep } => {
                    let (bw, bh) = (*rw, *rh);
                    if row(ui, "Width:", rw, 1.0, 30000.0, "resize-w") && *keep {
                        *rh = (*rw * ih / iw).round().max(1.0);
                    }
                    if row(ui, "Height:", rh, 1.0, 30000.0, "resize-h") && *keep && *rh != bh {
                        *rw = (*rh * iw / ih).round().max(1.0);
                    }
                    let _ = bw;
                    let r = ERect::from_min_size(pos2(x, y), vec2(w - 40.0, 40.0));
                    if k::check(ui, &sx, r, "resize-keep", "Maintain aspect ratio", keep, true, theme::ui(13.0)) && *keep {
                        *rh = (*rw * ih / iw).round().max(1.0);
                    }
                    y += 50.0;
                }
                EditDialog::Canvas { top, right, bottom, left } => {
                    row(ui, "Top:", top, -30000.0, 30000.0, "canvas-t");
                    row(ui, "Right:", right, -30000.0, 30000.0, "canvas-r");
                    row(ui, "Bottom:", bottom, -30000.0, 30000.0, "canvas-b");
                    row(ui, "Left:", left, -30000.0, 30000.0, "canvas-l");
                }
                EditDialog::Crop { x: cx, y: cy, w: cw, h: ch } => {
                    row(ui, "X:", cx, 0.0, iw - 1.0, "crop-x");
                    row(ui, "Y:", cy, 0.0, ih - 1.0, "crop-y");
                    row(ui, "Width:", cw, 1.0, iw, "crop-w");
                    row(ui, "Height:", ch, 1.0, ih, "crop-h");
                }
            }
            let bw = 84.0;
            let cancel_r = ERect::from_min_size(pos2(panel.max.x - 20.0 - bw, y + 12.0), vec2(bw, 32.0));
            let ok_r = ERect::from_min_size(pos2(cancel_r.min.x - 8.0 - bw, y + 12.0), vec2(bw, 32.0));
            ok |= k::button(ui, &sx, ok_r, "edit-ok", None, "OK", true, None).clicked();
            cancel |= k::button(ui, &sx, cancel_r, "edit-cancel", None, "Cancel", true, None).clicked();
            p.rect_stroke(panel, CornerRadius::same(4), Stroke::new(1.0, sx.border), StrokeKind::Inside);
        });
        if ui.input(|i| i.key_pressed(Key::Escape)) {
            cancel = true;
            self.chrome.esc_used = true;
        }
        if ui.input(|i| i.key_pressed(Key::Enter)) && !ui.ctx().text_edit_focused() {
            ok = true;
            self.swallow_enter = true;
        }
        if cancel {
            return;
        }
        if !ok {
            self.edit_dialog = Some(d);
            return;
        }
        self.run_dialog(d);
    }

    /// What OK does with a dialog's values.
    pub(crate) fn run_dialog(&mut self, d: EditDialog) {
        let n = |v: f64| v.round() as i32;
        match d {
            EditDialog::New { w, h, transparent, color } => {
                let c = if transparent { [0, 0, 0, 0] } else { parse_colour(&color).unwrap_or([255, 255, 255, 255]) };
                self.new_image(n(w).max(1) as u32, n(h).max(1) as u32, c);
            }
            EditDialog::Resize { w, h, .. } => self.resize_image(n(w).max(1) as u32, n(h).max(1) as u32),
            EditDialog::Canvas { top, right, bottom, left } => self.resize_canvas(n(top), n(right), n(bottom), n(left)),
            EditDialog::Crop { x, y, w, h } => self.crop_image(Rect::new(n(x), n(y), n(w), n(h))),
        }
    }

    /// The dialogs' starting values (the image's own size).
    pub(crate) fn dialog_for(&self, which: u8) -> EditDialog {
        let (w, h) = (self.base.width() as f64, self.base.height() as f64);
        match which {
            0 => EditDialog::New { w: 800.0, h: 600.0, transparent: true, color: "#FFFFFF".into() },
            1 => EditDialog::Resize { w, h, keep: true },
            2 => EditDialog::Canvas { top: 0.0, right: 0.0, bottom: 0.0, left: 0.0 },
            _ => EditDialog::Crop { x: 0.0, y: 0.0, w, h },
        }
    }
}
