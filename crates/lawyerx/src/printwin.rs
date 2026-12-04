//! ShareX's PrintWindow (ShareX.HelpersLib/Presentation/Print): "Print options" with the margin,
//! auto rotate / scale / enlarge / centre, Preview..., Print and Cancel; and its preview window
//! (PrintPreviewWindow.cs). The page is laid out as PrintHelper.RenderImagePage does.
//! Spec: docs/port/common-dialogs-spec.md section 7.

use crate::appsettings::AppDoc;
use crate::dlgui::{self, Style};
use crate::editor::Gpu;
use crate::sx::{self, Sx};
use crate::theme;
use egui::{pos2, vec2, Align2, Color32, CornerRadius, Id, Key, Rect, Sense, Stroke, StrokeKind, TextureId};
use lx_core::Bitmap;
use std::sync::Arc;

/// ShareX's PrintSettings (PrintSettings.cs), kept in the application settings.
#[derive(Clone, Debug, PartialEq)]
pub struct PrintSettings {
    pub margin: i64,
    pub auto_rotate: bool,
    pub auto_scale: bool,
    pub allow_enlarge: bool,
    pub center: bool,
    pub show_dialog: bool,
    pub printer: String,
}

impl PrintSettings {
    pub fn of(d: &AppDoc) -> Self {
        let k = |x: &str| format!("PrintSettings.{x}");
        Self {
            margin: d.get(&k("Margin")).and_then(|v| v.as_i64()).unwrap_or(5).clamp(0, 1000),
            auto_rotate: d.bool(&k("AutoRotateImage")),
            auto_scale: d.bool(&k("AutoScaleImage")),
            allow_enlarge: d.bool(&k("AllowEnlargeImage")),
            center: d.bool(&k("CenterImage")),
            show_dialog: d.bool(&k("ShowPrintDialog")),
            printer: d.str(&k("DefaultPrinterOverride")).to_string(),
        }
    }

    /// The fields this window changes, to write back.
    pub fn fields(&self) -> [(&'static str, serde_json::Value); 5] {
        [
            ("PrintSettings.Margin", self.margin.into()),
            ("PrintSettings.AutoRotateImage", self.auto_rotate.into()),
            ("PrintSettings.AutoScaleImage", self.auto_scale.into()),
            ("PrintSettings.AllowEnlargeImage", self.allow_enlarge.into()),
            ("PrintSettings.CenterImage", self.center.into()),
        ]
    }
}

/// (x, y, w, h) in hundredths of an inch.
pub type Area = (f32, f32, f32, f32);

/// Where the image goes on a page of `page` hundredths of an inch (PH.cs:117-160): the area
/// inside the margin (`None` if nothing is left), whether the image is turned a quarter, and its
/// rectangle (x, y, w, h) in the same units (one image pixel is a hundredth of an inch).
pub fn layout(image: (u32, u32), page: (u32, u32), s: &PrintSettings) -> Option<(Area, bool, Area)> {
    let m = s.margin as f32;
    let area = (m, m, page.0 as f32 - 2.0 * m, page.1 as f32 - 2.0 * m);
    if area.2 <= 0.0 || area.3 <= 0.0 {
        return None;
    }
    let (iw, ih) = (image.0 as f32, image.1 as f32);
    let turn = s.auto_rotate && ((area.2 > area.3 && iw < ih) || (area.2 < area.3 && iw > ih));
    let (iw, ih) = if turn { (ih, iw) } else { (iw, ih) };
    if !s.auto_scale {
        return Some((area, turn, (area.0, area.1, iw, ih)));
    }
    let mut k = (area.2 / iw).min(area.3 / ih);
    if !s.allow_enlarge {
        k = k.min(1.0);
    }
    let (w, h) = (iw * k, ih * k);
    let (mut x, mut y) = (area.0, area.1);
    if s.center {
        x += (area.2 - w) / 2.0;
        y += (area.3 - h) / 2.0;
    }
    Some((area, turn, (x, y, w, h)))
}

/// The page as ShareX renders it (PH.cs:117-160): white, three pixels per hundredth of an inch
/// (300 dpi), the image clipped to the margin.
pub fn render_page(image: &Bitmap, page: (u32, u32), s: &PrintSettings) -> Bitmap {
    let (pw, ph) = (page.0.max(1) * 3, page.1.max(1) * 3);
    let mut out = Bitmap::filled(pw, ph, [255, 255, 255, 255]);
    let Some((area, turn, (x, y, w, h))) = layout((image.width(), image.height()), page, s) else { return out };
    let turned;
    let src = if turn {
        // RotateFlipInPlace(1): a quarter turn clockwise.
        turned = image.rotate_cw();
        &turned
    } else {
        image
    };
    let (sw, sh) = (src.width() as f32, src.height() as f32);
    // Destination pixels inside both the image and the margin.
    let x0 = (x.max(area.0) * 3.0).floor().max(0.0) as u32;
    let y0 = (y.max(area.1) * 3.0).floor().max(0.0) as u32;
    let x1 = (((x + w).min(area.0 + area.2)) * 3.0).ceil().min(pw as f32) as u32;
    let y1 = (((y + h).min(area.1 + area.3)) * 3.0).ceil().min(ph as f32) as u32;
    if x1 <= x0 || y1 <= y0 || w <= 0.0 || h <= 0.0 {
        return out;
    }
    let (kx, ky) = (sw / (w * 3.0), sh / (h * 3.0));
    let stride = out.stride();
    let data = out.bgra_mut();
    for py in y0..y1 {
        let sy = (((py as f32 + 0.5) - y * 3.0) * ky - 0.5).clamp(0.0, sh - 1.0);
        let (yl, fy) = (sy.floor() as u32, sy.fract());
        let yh = (yl + 1).min(src.height() - 1);
        for px in x0..x1 {
            let sx = (((px as f32 + 0.5) - x * 3.0) * kx - 0.5).clamp(0.0, sw - 1.0);
            let (xl, fx) = (sx.floor() as u32, sx.fract());
            let xh = (xl + 1).min(src.width() - 1);
            let (a, b, c, d) = (src.pixel(xl, yl), src.pixel(xh, yl), src.pixel(xl, yh), src.pixel(xh, yh));
            let i = py as usize * stride + px as usize * 4;
            // Premultiplied, so see-through pixels add no colour at the edges.
            let lerp = |ch: usize, pre: bool| {
                let v = |p: [u8; 4]| if pre { p[ch] as f32 * p[3] as f32 / 255.0 } else { p[ch] as f32 };
                let top = v(a) + (v(b) - v(a)) * fx;
                let bottom = v(c) + (v(d) - v(c)) * fx;
                top + (bottom - top) * fy
            };
            let alpha = lerp(3, false) / 255.0;
            for ch in 0..3 {
                data[i + ch] = (lerp(ch, true) + 255.0 * (1.0 - alpha)).round().clamp(0.0, 255.0) as u8;
            }
            data[i + 3] = 255;
        }
    }
    out
}

#[derive(Clone, Debug, PartialEq)]
pub enum PrintOut {
    /// The options changed (ShareX changes its settings object directly).
    Settings(PrintSettings),
    Preview,
    Print,
}

pub struct PrintWin {
    pub image: Arc<Bitmap>,
    pub s: PrintSettings,
    /// Opened from the settings ("Image print settings..."): only Preview works.
    pub preview_only: bool,
    margin_text: String,
    pub closed: bool,
    pub out: Vec<PrintOut>,
}

/// The window's height: header 64, 14, the options panel, 12, buttons 36, 18.
pub const HEIGHT: f32 = 64.0 + 14.0 + PANEL_H + 12.0 + 36.0 + 18.0;
const PANEL_H: f32 = 1.0 + 12.0 + 34.0 + 3.0 + 4.0 * (6.0 + 34.0) + 12.0 + 1.0;
pub const WIDTH: f32 = 470.0;

impl PrintWin {
    pub fn new(image: Arc<Bitmap>, s: PrintSettings, preview_only: bool) -> Self {
        Self { image, margin_text: s.margin.to_string(), s, preview_only, closed: false, out: Vec::new() }
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, dark: bool) {
        let sx = Sx::of(dark);
        let full = ui.max_rect();
        let p = ui.painter().clone();
        p.rect_filled(full, 0.0, sx.bg_main);
        let ctx = ui.ctx().clone();
        let band = dlgui::header(ui, &sx, full, "printer", "Print options", "Configure image placement and scaling.", 1.0);
        let panel = Rect::from_min_size(pos2(full.min.x + 18.0, band.max.y + 14.0), vec2(full.width() - 36.0, PANEL_H));
        p.rect_filled(panel, CornerRadius::same(6), sx.bg_panel);
        p.rect_stroke(panel, CornerRadius::same(6), Stroke::new(1.0, sx.border), StrokeKind::Inside);
        let x = panel.min.x + 15.0;
        let mut y = panel.min.y + 13.0;
        let font = theme::ui(sx::FONT);
        let before = self.s.clone();

        // Margin: [number] px.
        p.text(pos2(x, y + 17.0), Align2::LEFT_CENTER, "Margin:", font.clone(), sx.text);
        let nx = x + dlgui::text_w(&ctx, "Margin:", &font) + 8.0;
        let num = Rect::from_min_size(pos2(nx, y), vec2(130.0, 34.0));
        if let Some(v) = number(ui, &sx, num, Id::NULL.with("pw-margin"), &mut self.margin_text, 0, 1000) {
            self.s.margin = v;
        }
        p.text(pos2(num.max.x + 8.0, y + 17.0), Align2::LEFT_CENTER, "px", font.clone(), sx.text_secondary);
        y += 34.0 + 3.0;
        let w = panel.max.x - 15.0 - x;
        for (label, indent, on, enabled) in [("Auto rotate image", 0.0, 0, true), ("Auto scale image", 0.0, 1, true), ("Allow image to enlarge", 24.0, 2, self.s.auto_scale), ("Center image position", 24.0, 3, self.s.auto_scale)] {
            y += 6.0;
            let v = match on {
                0 => &mut self.s.auto_rotate,
                1 => &mut self.s.auto_scale,
                2 => &mut self.s.allow_enlarge,
                _ => &mut self.s.center,
            };
            dlgui::check_box(ui, &sx, pos2(x + indent, y + 17.0), w - indent, label, v, enabled);
            y += 34.0;
        }
        if self.s != before {
            self.out.push(PrintOut::Settings(self.s.clone()));
        }

        // Preview... | Print(...) Cancel (compact: 36 high, at least 92 wide, padding 14,5).
        let by = panel.max.y + 12.0;
        let bw = |l: &str| dlgui::button_w(&ctx, l, 14.0, 92.0);
        let preview = Rect::from_min_size(pos2(full.min.x + 18.0, by), vec2(bw("Preview..."), 36.0));
        let print_label = if self.s.show_dialog { "Print..." } else { "Print" };
        let cancel = Rect::from_min_size(pos2(full.max.x - 18.0 - bw("Cancel"), by), vec2(bw("Cancel"), 36.0));
        let print = Rect::from_min_size(pos2(cancel.min.x - 7.0 - bw(print_label), by), vec2(bw(print_label), 36.0));
        if dlgui::button(ui, &sx, preview, Id::NULL.with("pw-preview"), "Preview...", Style::Normal, true).clicked() {
            self.out.push(PrintOut::Preview);
        }
        let can_print = !self.preview_only;
        let enter = ui.input(|i| i.key_pressed(Key::Enter)) && !ctx.text_edit_focused();
        if dlgui::button(ui, &sx, print, Id::NULL.with("pw-print"), print_label, Style::Primary, can_print).clicked() || (enter && can_print) {
            self.out.push(PrintOut::Print);
            self.closed = true;
        }
        if dlgui::button(ui, &sx, cancel, Id::NULL.with("pw-cancel"), "Cancel", Style::Normal, true).clicked() || ui.input(|i| i.key_pressed(Key::Escape)) {
            self.closed = true;
        }
    }
}

/// A NumericUpDown (34 high here): the value centred, and up / down on the right. Returns a
/// new value when it changed.
fn number(ui: &mut egui::Ui, sx: &Sx, r: Rect, id: Id, text: &mut String, min: i64, max: i64) -> Option<i64> {
    let focused = ui.memory(|m| m.focused()) == Some(id);
    let p = ui.painter().clone();
    p.rect_filled(r, CornerRadius::same(4), sx.control);
    p.rect_stroke(r, CornerRadius::same(4), Stroke::new(1.0, if focused { sx.accent_border } else { sx.border }), StrokeKind::Inside);
    let spin = 26.0;
    let field = Rect::from_min_max(r.min, pos2(r.max.x - spin, r.max.y));
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(field));
    let changed = egui::TextEdit::singleline(text)
        .id(id)
        .font(theme::ui(sx::FONT))
        .text_color(sx.text)
        .frame(egui::Frame::NONE.inner_margin(egui::Margin::symmetric(8, 0)))
        .align(Align2::CENTER_CENTER)
        .desired_width(field.width())
        .min_size(field.size())
        .show(&mut child)
        .response
        .changed();
    let current = text.trim().parse::<i64>().ok();
    let mut out = None;
    if changed {
        out = current.map(|v| v.clamp(min, max));
    }
    let up = Rect::from_min_max(pos2(r.max.x - spin, r.min.y + 1.0), pos2(r.max.x - 1.0, r.center().y));
    let down = Rect::from_min_max(pos2(r.max.x - spin, r.center().y), pos2(r.max.x - 1.0, r.max.y - 1.0));
    for (rect, step, icon) in [(up, 1, "chevron-up"), (down, -1, "chevron-down")] {
        let resp = ui.interact(rect, id.with(icon), Sense::click());
        if resp.hovered() {
            p.rect_filled(rect, CornerRadius::same(3), sx.control_hover);
        }
        crate::icons::modern(&p, icon, Rect::from_center_size(rect.center(), vec2(12.0, 12.0)), 12.0, sx.text);
        if resp.clicked() {
            let v = (current.unwrap_or(min) + step).clamp(min, max);
            *text = v.to_string();
            out = Some(v);
        }
    }
    // Leaving the box shows the value it holds.
    if !focused && current.map(|v| v.clamp(min, max)) != current {
        *text = current.map(|v| v.clamp(min, max)).unwrap_or(min).to_string();
    }
    out
}

/// ShareX's print preview (PrintPreviewWindow.cs): ← page →, Print and Close in a row, then the
/// page on dim grey.
pub struct PrintPreview {
    pub image: Arc<Bitmap>,
    pub s: PrintSettings,
    pub page_size: (u32, u32),
    page: usize,
    tex: Option<(TextureId, (u32, u32))>,
    pub closed: bool,
    pub print: bool,
}

pub const PREVIEW_SIZE: (f32, f32) = (850.0, 900.0);
pub const PREVIEW_MIN: (f32, f32) = (400.0, 300.0);

impl PrintPreview {
    pub fn new(image: Arc<Bitmap>, s: PrintSettings, page_size: (u32, u32)) -> Self {
        Self { image, s, page_size, page: 0, tex: None, closed: false, print: false }
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, gpu: &mut Gpu, dark: bool) {
        let sx = Sx::of(dark);
        let full = ui.max_rect();
        let p = ui.painter().clone();
        p.rect_filled(full, 0.0, sx.bg_main);
        let ctx = ui.ctx().clone();
        if self.tex.is_none() {
            // An image is one page (PH.cs:62-64).
            let page = render_page(&self.image, self.page_size, &self.s);
            // Shown smaller than printed: a quarter of the 300 dpi page is plenty for the window.
            let shown = page.thumbnail(page.width() / 2, page.height() / 2);
            self.tex = gpu.upload(&shown, false).map(|t| (t, (shown.width(), shown.height())));
        }
        let mut x = full.min.x + 8.0;
        let y = full.min.y + 8.0;
        let btn = |ui: &mut egui::Ui, x: &mut f32, label: &str, enabled: bool| -> bool {
            let w = dlgui::button_w(&ctx, label, 10.0, 0.0);
            let r = Rect::from_min_size(pos2(*x, y), vec2(w, 40.0));
            *x = r.max.x + 8.0;
            dlgui::button(ui, &sx, r, Id::NULL.with(("pp", label)), label, Style::Normal, enabled).clicked()
        };
        let _ = btn(ui, &mut x, "←", self.page > 0);
        let n = (self.page + 1).to_string();
        let nw = dlgui::text_w(&ctx, &n, &theme::ui(sx::FONT));
        p.text(pos2(x, y + 20.0), Align2::LEFT_CENTER, &n, theme::ui(sx::FONT), sx.text);
        x += nw + 8.0;
        let _ = btn(ui, &mut x, "→", false);
        if btn(ui, &mut x, "Print", true) {
            self.print = true;
        }
        if btn(ui, &mut x, "Close", true) || ui.input(|i| i.key_pressed(Key::Escape)) {
            self.closed = true;
        }
        let area = Rect::from_min_max(pos2(full.min.x, y + 40.0 + 8.0), full.max);
        p.rect_filled(area, 0.0, Color32::from_rgb(0x69, 0x69, 0x69));
        if let Some((t, (w, h))) = self.tex {
            let inner = area.shrink(12.0);
            let k = (inner.width() / w as f32).min(inner.height() / h as f32);
            p.image(t, Rect::from_center_size(inner.center(), vec2(w as f32 * k, h as f32 * k)), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s() -> PrintSettings {
        PrintSettings { margin: 5, auto_rotate: true, auto_scale: true, allow_enlarge: false, center: false, show_dialog: true, printer: String::new() }
    }

    #[test]
    fn layout_follows_print_helper() {
        // A landscape screenshot on a portrait page turns, and shrinks to the margin.
        let (area, turn, r) = layout((1920, 1080), (850, 1100), &s()).unwrap();
        assert_eq!(area, (5.0, 5.0, 840.0, 1090.0));
        assert!(turn);
        let k: f32 = (840.0f32 / 1080.0).min(1090.0 / 1920.0);
        assert!((r.2 - 1080.0 * k).abs() < 0.01 && (r.3 - 1920.0 * k).abs() < 0.01 && r.0 == 5.0 && r.1 == 5.0);
        // A small image is not enlarged, unless allowed; centring moves it.
        let (_, _, r) = layout((100, 50), (850, 1100), &PrintSettings { auto_rotate: false, center: true, ..s() }).unwrap();
        assert_eq!(r, (375.0, 525.0, 100.0, 50.0));
        let (_, _, r) = layout((100, 50), (850, 1100), &PrintSettings { auto_rotate: false, allow_enlarge: true, ..s() }).unwrap();
        assert!((r.2 - 840.0).abs() < 0.01 && (r.3 - 420.0).abs() < 0.01, "{r:?}");
        // Without scaling, one image pixel per hundredth of an inch at the margin.
        let (_, _, r) = layout((3000, 10), (850, 1100), &PrintSettings { auto_scale: false, auto_rotate: false, ..s() }).unwrap();
        assert_eq!(r, (5.0, 5.0, 3000.0, 10.0));
        assert!(layout((10, 10), (8, 8), &s()).is_none(), "a margin that leaves nothing");
    }

    #[test]
    fn the_page_is_white_with_the_image_inside_the_margin() {
        let img = Bitmap::filled(4, 2, [0, 0, 255, 255]);
        let page = render_page(&img, (20, 10), &PrintSettings { margin: 2, auto_rotate: false, allow_enlarge: true, ..s() });
        assert_eq!((page.width(), page.height()), (60, 30));
        assert_eq!(page.pixel(1, 1), [255, 255, 255, 255], "the margin is white");
        // 4 x 2 scaled by min(16/4, 6/2) = 3 to 12 x 6 at (2, 2): pixels 6..42 across, 6..24 down.
        assert_eq!(page.pixel(10, 10), [0, 0, 255, 255]);
        assert_eq!(page.pixel(41, 23), [0, 0, 255, 255]);
        assert_eq!(page.pixel(43, 10), [255, 255, 255, 255]);
        // Not scaled: clipped to the margin.
        let page = render_page(&Bitmap::filled(100, 100, [0, 0, 0, 255]), (20, 10), &PrintSettings { margin: 2, auto_scale: false, auto_rotate: false, ..s() });
        assert_eq!(page.pixel(5, 5), [255, 255, 255, 255]);
        assert_eq!(page.pixel(6, 6), [0, 0, 0, 255]);
        assert_eq!(page.pixel(54, 24), [255, 255, 255, 255]);
    }

    #[test]
    fn options_change_the_settings() {
        let ctx = egui::Context::default();
        let mut w = PrintWin::new(Arc::new(Bitmap::new(2, 2)), s(), true);
        let screen = Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(WIDTH, HEIGHT)));
        dlgui::frame(&ctx, egui::RawInput { screen_rect: screen, ..Default::default() }, |ui| w.ui(ui, true));
        // "Auto scale image" is the second check box.
        let at = pos2(18.0 + 15.0 + 10.0, 64.0 + 14.0 + 13.0 + 37.0 + 6.0 + 34.0 + 6.0 + 17.0);
        for ev in [vec![egui::Event::PointerMoved(at)], vec![egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: true, modifiers: Default::default() }], vec![egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: false, modifiers: Default::default() }]] {
            dlgui::frame(&ctx, egui::RawInput { screen_rect: screen, events: ev, ..Default::default() }, |ui| w.ui(ui, true));
        }
        assert!(!w.s.auto_scale);
        assert_eq!(w.out.last(), Some(&PrintOut::Settings(PrintSettings { auto_scale: false, ..s() })));
        // Preview only: Enter does not print.
        let enter = egui::Event::Key { key: Key::Enter, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() };
        dlgui::frame(&ctx, egui::RawInput { screen_rect: screen, events: vec![enter], ..Default::default() }, |ui| w.ui(ui, true));
        assert!(!w.closed);
    }
}
