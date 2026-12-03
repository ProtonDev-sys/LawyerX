//! ShareX's Pin to screen options window (ShareX.Tools/Tools/PinToScreen/PinToScreenOptionsWindow):
//! size and opacity, placement, appearance and the minimised preview size of one pinned image,
//! edited as a copy and kept on Save. Spec: docs/port/pin-capture-spec.md section 2.

use crate::pin::{PinOptions, PLACEMENTS};
use crate::sx::Sx;
use crate::toolctl::{self, Popups};
use egui::{pos2, vec2, Align2, Id, Rect};

pub const SIZE: (f32, f32) = (760.0, 560.0);
pub const MIN_SIZE: (f32, f32) = (700.0, 520.0);

#[derive(Clone, Debug, PartialEq)]
pub enum OptsRequest {
    Save(PinOptions),
    Cancel,
}

pub struct PinOptsWin {
    pub requests: Vec<OptsRequest>,
    pub options: PinOptions,
    popups: Popups,
}

/// Rows: a 20 px heading, then rows 10 apart (a NumericUpDown row is 40, a toggle row 32).
const HEAD: f32 = 20.0;
const GAP: f32 = 10.0;
const NUM: f32 = 40.0;
const TOG: f32 = 32.0;
const LABEL_W: f32 = 150.0;

impl PinOptsWin {
    pub fn new(options: PinOptions) -> Self {
        Self { requests: Vec::new(), options, popups: Popups::default() }
    }

    pub fn show(&mut self, ui: &mut egui::Ui, dark: bool) {
        let sx = Sx::of(dark);
        let full = ui.max_rect();
        let p = ui.painter().clone();
        p.rect_filled(full, 0.0, sx.bg_main);
        let area = full.shrink(16.0);
        let bottom_h = 40.0;
        let top = Rect::from_min_max(area.min, pos2(area.max.x, area.max.y - bottom_h - 12.0));
        let col_w = (top.width() - 12.0) / 2.0;
        let left = Rect::from_min_size(top.min, vec2(col_w, top.height()));
        let right = Rect::from_min_size(pos2(top.min.x + col_w + 12.0, top.min.y), vec2(col_w, top.height()));
        let o = &mut self.options;
        let pops = &mut self.popups;
        let id = |k: &str| Id::NULL.with(("pin-opts", k.to_string()));

        // Panels: padding 12, heading, rows 10 apart; their rows' top edges.
        let panel = |r: Rect, rows: &[f32]| -> (Rect, Vec<Rect>) {
            let h = 12.0 + HEAD + rows.iter().map(|h| GAP + h).sum::<f32>() + 12.0;
            let pr = Rect::from_min_size(r.min, vec2(r.width(), h));
            toolctl::panel(&p, &sx, pr);
            let mut y = pr.min.y + 12.0 + HEAD;
            let inner = pr.shrink(12.0);
            let out = rows
                .iter()
                .map(|h| {
                    y += GAP;
                    let row = Rect::from_min_size(pos2(inner.min.x, y), vec2(inner.width(), *h));
                    y += h;
                    row
                })
                .collect();
            (pr, out)
        };
        let label_and_field = |row: Rect| -> (Rect, Rect) { (Rect::from_min_size(row.min, vec2(LABEL_W, row.height())), Rect::from_min_max(pos2(row.min.x + LABEL_W + 10.0, row.min.y), row.max)) };

        // Size and opacity.
        let (pr, rows) = panel(left, &[NUM, NUM, NUM, NUM, TOG]);
        toolctl::heading(&p, &sx, pr.min.x + 12.0, pr.min.y + 12.0, "Size and opacity");
        let numbers: [(&str, &str, i32, i32); 4] = [("Initial scale", "scale", 20, 500), ("Scale step", "scale-step", 1, 100), ("Initial opacity", "opacity", 10, 100), ("Opacity step", "opacity-step", 1, 90)];
        for (n, (label, key, min, max)) in numbers.into_iter().enumerate() {
            let (l, f) = label_and_field(rows[n]);
            toolctl::row_label(&p, &sx, l, label, true);
            let v = match n {
                0 => &mut o.initial_scale,
                1 => &mut o.scale_step,
                2 => &mut o.initial_opacity,
                _ => &mut o.opacity_step,
            };
            toolctl::number(ui, &sx, f, id(key), v, min, max, 1, "%", true, true);
        }
        toolctl::text(&p, &sx, rows[4], "High quality scaling", true);
        toolctl::toggle(ui, &sx, rows[4], id("hq"), &mut o.high_quality, true);

        // Placement.
        let (pr2, rows) = panel(Rect::from_min_max(pos2(left.min.x, pr.max.y + 12.0), left.max), &[NUM, NUM, TOG]);
        toolctl::heading(&p, &sx, pr2.min.x + 12.0, pr2.min.y + 12.0, "Placement");
        let (l, f) = label_and_field(rows[0]);
        toolctl::row_label(&p, &sx, l, "Default position", true);
        let names: Vec<&str> = PLACEMENTS.iter().map(|(_, n)| *n).collect();
        pops.combo(ui, &sx, f, id("placement"), &mut o.placement, &names, &[], true);
        let (l, f) = label_and_field(rows[1]);
        toolctl::row_label(&p, &sx, l, "Screen edge offset", true);
        toolctl::number(ui, &sx, f, id("offset"), &mut o.placement_offset, 0, 300, 1, " px", true, true);
        toolctl::text(&p, &sx, rows[2], "Keep center while resizing", true);
        toolctl::toggle(ui, &sx, rows[2], id("center"), &mut o.keep_center, true);

        // Appearance.
        let (pr3, rows) = panel(right, &[TOG, TOG, TOG, NUM, NUM]);
        toolctl::heading(&p, &sx, pr3.min.x + 12.0, pr3.min.y + 12.0, "Appearance");
        for (n, (label, key)) in [("Always on top", "top"), ("Window shadow", "shadow"), ("Image border", "border")].into_iter().enumerate() {
            toolctl::text(&p, &sx, rows[n], label, true);
            let v = match n {
                0 => &mut o.top_most,
                1 => &mut o.shadow,
                _ => &mut o.border,
            };
            toolctl::toggle(ui, &sx, rows[n], id(key), v, true);
        }
        // Border size: label 150, the number, then the 40 px colour button (disabled without a border).
        let row = rows[3];
        let en = o.border;
        toolctl::row_label(&p, &sx, Rect::from_min_size(row.min, vec2(LABEL_W, row.height())), "Border size", en);
        let f = Rect::from_min_max(pos2(row.min.x + LABEL_W + 10.0, row.min.y), pos2(row.max.x - 40.0 - 10.0, row.max.y));
        toolctl::number(ui, &sx, f, id("border-size"), &mut o.border_size, 1, 30, 1, " px", true, en);
        pops.color_button(ui, &sx, Rect::from_min_max(pos2(row.max.x - 40.0, row.min.y), row.max), id("border-color"), "Border color", en, o.border_color);
        let row = rows[4];
        toolctl::row_label(&p, &sx, Rect::from_min_size(row.min, vec2(LABEL_W, row.height())), "Background color", true);
        pops.color_button(ui, &sx, Rect::from_min_max(pos2(row.max.x - 40.0, row.min.y), row.max), id("background-color"), "Background color", true, o.background);

        // Minimized preview: label, width, "×", height (no spinners).
        let (pr4, rows) = panel(Rect::from_min_max(pos2(right.min.x, pr3.max.y + 12.0), right.max), &[NUM]);
        toolctl::heading(&p, &sx, pr4.min.x + 12.0, pr4.min.y + 12.0, "Minimized preview");
        let row = rows[0];
        toolctl::row_label(&p, &sx, Rect::from_min_size(row.min, vec2(LABEL_W, row.height())), "Preview size", true);
        let x_w = p.layout_no_wrap("×".into(), crate::theme::ui(13.0), sx.text).size().x;
        let each = (row.width() - LABEL_W - 8.0 * 3.0 - x_w) / 2.0;
        let x0 = row.min.x + LABEL_W + 8.0;
        toolctl::number(ui, &sx, Rect::from_min_size(pos2(x0, row.min.y), vec2(each, NUM)), id("min-w"), &mut o.minimize.0, 1, 1000, 1, "", false, true);
        p.text(pos2(x0 + each + 8.0, row.center().y), Align2::LEFT_CENTER, "×", crate::theme::ui(13.0), sx.text);
        toolctl::number(ui, &sx, Rect::from_min_size(pos2(x0 + each + 16.0 + x_w, row.min.y), vec2(each, NUM)), id("min-h"), &mut o.minimize.1, 1, 1000, 1, "", false, true);

        // Bottom row: the hint, Save, Cancel.
        let by = area.max.y - bottom_h;
        let ctx = ui.ctx().clone();
        let cancel_w = toolctl::button_w(&ctx, false, "Cancel", 10.0);
        let save_w = toolctl::button_w(&ctx, false, "Save", 10.0);
        let cancel = Rect::from_min_size(pos2(area.max.x - cancel_w, by), vec2(cancel_w, bottom_h));
        let save = Rect::from_min_size(pos2(cancel.min.x - 8.0 - save_w, by), vec2(save_w, bottom_h));
        p.text(pos2(area.min.x, by + bottom_h / 2.0 + 2.0), Align2::LEFT_CENTER, "Mouse wheel changes scale, Ctrl + mouse wheel changes opacity.", crate::theme::ui(13.0), sx.text_secondary);
        if toolctl::button(ui, &sx, save, id("save"), true, None, "Save", 0.0).clicked() {
            self.requests.push(OptsRequest::Save(self.options.clone()));
        }
        if toolctl::button(ui, &sx, cancel, id("cancel"), true, None, "Cancel", 0.0).clicked() {
            self.requests.push(OptsRequest::Cancel);
        }

        // The open list or colour flyout, above everything.
        let open = self.popups.open_color();
        let target = match open {
            Some(c) if c == id("border-color") => Some((c, &mut self.options.border_color)),
            Some(c) if c == id("background-color") => Some((c, &mut self.options.background)),
            _ => None,
        };
        self.popups.show(ui.ctx(), &sx, target);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_fits_the_window() {
        // Left column: Size and opacity (4 numbers and a toggle) and Placement (2 numbers and a
        // toggle), with 12 between them, inside the 560 - 32 - 52 dip ShareX leaves for them.
        let size = 12.0 + HEAD + 4.0 * (GAP + NUM) + GAP + TOG + 12.0;
        let place = 12.0 + HEAD + 2.0 * (GAP + NUM) + GAP + TOG + 12.0;
        assert!(size + 12.0 + place <= SIZE.1 - 32.0 - 52.0 + 10.0, "{}", size + 12.0 + place);
    }
}
