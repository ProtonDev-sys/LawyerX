//! ShareX's Borderless window (ShareX.Tools/Tools/BorderlessWindow/BorderlessWindowWindow.axaml): a
//! window chosen from the list or by its title loses its border and fills its monitor; toggling
//! again restores it. The options live in ToolsSettings.BorderlessWindowSettings. Spec:
//! docs/port/utility-tools-spec.md section 8.

use crate::commands::Dialog;
use crate::mainwin::Request;
use crate::settings::Settings;
use crate::sx::Sx;
use crate::tasksettings::TaskDoc;
use crate::tools::{Out, Tool};
use crate::toolui::{self as tu, BoxOpts, CONTROL_H};
use egui::{pos2, vec2, Align2, Color32, Id, Rect, Ui};

const KEY: &str = "ToolsSettings.BorderlessWindowSettings";
const ERROR: Color32 = Color32::from_rgb(0xEF, 0x44, 0x44);
const ROW: f32 = 32.0;

/// BorderlessWindowSettings, with ShareX's defaults.
#[derive(Clone, Debug, PartialEq)]
pub struct Opts {
    pub remember_title: bool,
    pub title: String,
    pub auto_close: bool,
    pub exclude_taskbar: bool,
}

pub fn options(doc: &TaskDoc) -> Opts {
    let k = |x: &str| format!("{KEY}.{x}");
    Opts {
        remember_title: doc.get(&k("RememberWindowTitle")).and_then(|v| v.as_bool()).unwrap_or(true),
        title: doc.get(&k("WindowTitle")).and_then(|v| v.as_str()).unwrap_or("").to_string(),
        auto_close: doc.bool(&k("AutoCloseWindow")),
        exclude_taskbar: doc.bool(&k("ExcludeTaskbarArea")),
    }
}

fn store(doc: &mut TaskDoc, o: &Opts) {
    let k = |x: &str| format!("{KEY}.{x}");
    doc.set(&k("RememberWindowTitle"), o.remember_title);
    doc.set(&k("WindowTitle"), o.title.as_str());
    doc.set(&k("AutoCloseWindow"), o.auto_close);
    doc.set(&k("ExcludeTaskbarArea"), o.exclude_taskbar);
}

/// The height of the window for its content (SizeToContent="Height"); an error line adds its
/// height and 8.
pub fn height(error_h: f32) -> f32 {
    let p1 = tu::PANEL_PAD + tu::HEADING_H + 10.0 + CONTROL_H + 10.0 + 44.0 + if error_h > 0.0 { 8.0 + error_h } else { 0.0 } + tu::PANEL_PAD;
    let p2 = tu::PANEL_PAD + tu::HEADING_H + 3.0 * (10.0 + ROW) + tu::PANEL_PAD;
    16.0 + p1 + 12.0 + p2 + 12.0 + CONTROL_H + 16.0
}

#[derive(Default)]
pub struct BorderlessWin {
    opts: Option<Opts>,
    /// The title being typed (the window keeps the remembered one, if any).
    title: String,
    error: String,
    list: crate::inspectwin::WindowList,
    own: isize,
    /// The height last asked for.
    fitted: f32,
}

impl BorderlessWin {
    /// This window's own handle, left out of the list.
    pub fn set_own(&mut self, own: isize) {
        self.own = own;
    }

    pub fn show(&mut self, ui: &mut Ui, s: &mut Settings, dark: bool, out: &mut Out) {
        let sx = Sx::of(dark);
        if self.opts.is_none() {
            let o = options(s.task_doc());
            self.title = if o.remember_title { o.title.clone() } else { String::new() };
            self.opts = Some(o);
        }
        let id = Id::NULL.with("borderless-window");
        let full = ui.max_rect();
        let p = ui.painter().clone();
        p.rect_filled(full, 0.0, sx.bg_main);
        let (x0, x1) = (full.min.x + 16.0, full.max.x - 16.0);
        let err = (!self.error.trim().is_empty()).then(|| p.layout(self.error.clone(), tu::font(), ERROR, x1 - x0 - 26.0 - 110.0));
        let err_h = err.as_ref().map_or(0.0, |g| g.size().y);
        let want = height(err_h);
        if (want - self.fitted).abs() > 0.5 {
            if self.fitted > 0.0 {
                out.fit(Tool::BorderlessWindow, want);
            }
            self.fitted = want;
        }

        // Window: the list, the title, the error.
        let p1h = tu::PANEL_PAD + tu::HEADING_H + 10.0 + CONTROL_H + 10.0 + 44.0 + if err_h > 0.0 { 8.0 + err_h } else { 0.0 } + tu::PANEL_PAD;
        let p1 = Rect::from_min_size(pos2(x0, full.min.y + 16.0), vec2(x1 - x0, p1h));
        tu::panel(&p, p1, &sx);
        let (ix0, ix1) = (p1.min.x + tu::PANEL_PAD, p1.max.x - tu::PANEL_PAD);
        let mut y = p1.min.y + tu::PANEL_PAD;
        tu::heading(&p, ix0, y + tu::HEADING_H / 2.0, "Window", &sx);
        y += tu::HEADING_H + 10.0;
        tu::row_label(&p, ix0, y + CONTROL_H / 2.0, "Window list", &sx);
        let combo = Rect::from_min_max(pos2(ix0 + 110.0, y), pos2(ix1, y + CONTROL_H));
        y += CONTROL_H + 10.0;
        tu::row_label(&p, ix0, y + 22.0, "Window title", &sx);
        let tb = Rect::from_min_max(pos2(ix0 + 110.0, y), pos2(ix1, y + 44.0));
        if tu::text_box(ui, &sx, tb, id.with("title"), &mut self.title, BoxOpts { hint: "Enter a window title manually", ..Default::default() }).changed() {
            self.error.clear();
        }
        y += 44.0;
        if let Some(g) = err {
            p.galley(pos2(ix0 + 110.0, y + 8.0), g, ERROR);
        }

        // Options.
        let p2 = Rect::from_min_size(pos2(x0, p1.max.y + 12.0), vec2(x1 - x0, tu::PANEL_PAD + tu::HEADING_H + 3.0 * (10.0 + ROW) + tu::PANEL_PAD));
        tu::panel(&p, p2, &sx);
        let (ix0, ix1) = (p2.min.x + tu::PANEL_PAD, p2.max.x - tu::PANEL_PAD);
        let mut y = p2.min.y + tu::PANEL_PAD;
        tu::heading(&p, ix0, y + tu::HEADING_H / 2.0, "Options", &sx);
        y += tu::HEADING_H + 10.0;
        let o = self.opts.get_or_insert_with(|| options(&TaskDoc::default()));
        let mut changed = false;
        for (i, (text, v)) in [("Remember window title", &mut o.remember_title), ("Close after toggling", &mut o.auto_close), ("Keep taskbar visible", &mut o.exclude_taskbar)].into_iter().enumerate() {
            let row = Rect::from_min_max(pos2(ix0, y), pos2(ix1, y + ROW));
            ui.painter().text(pos2(row.min.x, row.center().y), Align2::LEFT_CENTER, text, tu::font(), sx.text_secondary);
            changed |= tu::toggle(ui, &sx, row, id.with(("opt", i)), v, true).clicked();
            y += ROW + 10.0;
        }
        if changed {
            store(s.task_mut(), o);
            out.push(Request::SaveSettings);
        }

        // The hint and Toggle borderless.
        let by = p2.max.y + 12.0;
        let bw = tu::button_w(&p, Some("resize"), "Toggle borderless");
        let b = Rect::from_min_size(pos2(x1 - bw, by), vec2(bw, CONTROL_H));
        p.text(pos2(x0, b.center().y), Align2::LEFT_CENTER, crate::mainwin::truncate(&p, "Toggle again to restore the original border and window size.", tu::font(), b.min.x - 12.0 - x0), tu::font(), sx.text_secondary);
        if tu::button(ui, &sx, b, id.with("toggle"), Some("resize"), "Toggle borderless", !self.title.trim().is_empty()).clicked() {
            self.toggle(s, out);
        }

        // The list last, so its drop-down is above the rest.
        if let Some(h) = self.list.show(ui, &sx, combo, id.with("windows"), 16.0, self.own) {
            let _ = h;
            if let Some(l) = self.list.chosen() {
                self.title = l.title.clone();
                self.error.clear();
            }
        }
    }

    /// BorderlessWindowViewModel.Toggle.
    fn toggle(&mut self, s: &mut Settings, out: &mut Out) {
        let title = self.title.trim().to_string();
        if title.is_empty() {
            return;
        }
        let Some(o) = self.opts.as_mut() else { return };
        let h = lx_platform::os::inspect::search_window(&title);
        if h == 0 {
            self.error = "Unable to find a window with the specified title.".into();
            return;
        }
        lx_platform::os::inspect::toggle_borderless(h, o.exclude_taskbar);
        o.title = if o.remember_title { title } else { String::new() };
        store(s.task_mut(), o);
        out.push(Request::SaveSettings);
        self.error.clear();
        if o.auto_close {
            out.push(Request::CloseDialog(Dialog::Utility(Tool::BorderlessWindow)));
        }
    }
}

#[cfg(test)]
impl BorderlessWin {
    pub fn sample(title: &str, error: &str) -> Self {
        Self { opts: Some(Opts { remember_title: true, title: title.into(), auto_close: false, exclude_taskbar: true }), title: title.into(), error: error.into(), own: 1, ..Default::default() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn options_round_trip() {
        let mut doc = TaskDoc::default();
        assert_eq!(options(&doc), Opts { remember_title: true, title: String::new(), auto_close: false, exclude_taskbar: false });
        let o = Opts { remember_title: false, title: "Game".into(), auto_close: true, exclude_taskbar: true };
        store(&mut doc, &o);
        assert_eq!(options(&doc), o);
        assert_eq!(height(0.0), 418.0);
    }
}
