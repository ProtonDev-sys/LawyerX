//! ShareX's effect options panel (ImageEffectOptionsPanel.axaml.cs) and gradient editor
//! (GradientOptionsPanel.axaml.cs): one row per property (a 140 px label with the property's
//! description as tooltip, then an editor chosen by the property's type). Spec §5.

use crate::fxui::{self, Picker, CONTROL_H};
use crate::menus::{self, Entry as MenuEntry, Popup};
use crate::sx::Sx;
use egui::{pos2, vec2, Align2, CornerRadius, Id, Rect, Sense, Stroke, StrokeKind, Ui};
use lx_core::effects::model::{EnumDef, Ty, GRADIENT_MODE};
use lx_core::effects::{Color, Effect, Font, Val};

const LABEL_W: f32 = 140.0;
const GAP: f32 = 10.0;
const ROW_MIN: f32 = 36.0;
const SPACING: f32 = 8.0;

/// What a colour picker edits.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Target {
    Field(usize),
    Stop(usize, usize),
}

/// The open gradient flyout (a property's gradient, edited in place).
struct GradientFlyout {
    field: usize,
    anchor: egui::Pos2,
    /// The flyout's own direction list.
    combo: Option<Popup>,
}

#[derive(Default)]
pub struct OptionsPanel {
    /// An open drop-down: the list and the property it sets.
    combo: Option<(Popup, usize)>,
    picker: Option<(Picker, Target)>,
    gradient: Option<GradientFlyout>,
    /// The validation text under the rows (a conversion's error message).
    pub validation: String,
    /// Text being typed into string-converted properties (fonts), by property.
    texts: Vec<Option<String>>,
    /// Which effect the panel shows; a different one resets the panel.
    shown: Option<usize>,
}

/// The labels of an enum type's values, in order.
fn labels(def: &EnumDef) -> Vec<&'static str> {
    def.items.iter().map(|i| i.1).collect()
}

impl OptionsPanel {
    /// Closes every popup (another effect was selected).
    pub fn reset(&mut self) {
        *self = OptionsPanel::default();
    }

    #[cfg(test)]
    pub fn open_gradient_for_test(&mut self, field: usize, anchor: egui::Pos2) {
        self.gradient = Some(GradientFlyout { field, anchor, combo: None });
    }

    /// Popups are open (the window's keys wait).
    pub fn busy(&self) -> bool {
        self.combo.is_some() || self.picker.is_some() || self.gradient.is_some()
    }

    /// The panel's contents inside `r` (the tool-panel's inner area). Returns true when the
    /// effect changed.
    pub fn show(&mut self, ui: &mut Ui, sx: &Sx, r: Rect, effect: Option<(usize, &mut Effect)>, dark: bool) -> bool {
        let p = ui.painter().clone();
        let Some((index, effect)) = effect else {
            self.reset();
            fxui::heading(&p, r.min.x, r.min.y + 10.0, "Effect options", sx);
            p.text(pos2(r.min.x, r.min.y + 20.0 + 10.0 + 4.0 + 18.0), Align2::LEFT_CENTER, "Select an effect to edit its options.", fxui::font(), sx.text);
            return false;
        };
        if self.shown != Some(index) {
            self.reset();
            self.shown = Some(index);
        }
        let name = effect.kind.map(|k| k.label()).unwrap_or("Unknown effect");
        fxui::heading(&p, r.min.x, r.min.y + 10.0, &format!("{name} options"), sx);
        let fields = effect.fields();
        if self.texts.len() != fields.len() {
            self.texts = vec![None; fields.len()];
        }
        // The validation text sits at the bottom, wrapped.
        let vgal = (!self.validation.is_empty()).then(|| p.layout(self.validation.clone(), fxui::font(), sx.error, r.width()));
        let vh = vgal.as_ref().map(|g| g.size().y + 10.0).unwrap_or(0.0);
        let body = Rect::from_min_max(pos2(r.min.x, r.min.y + 20.0 + 10.0), pos2(r.max.x, r.max.y - vh));
        if let Some(g) = vgal {
            p.galley(pos2(r.min.x, r.max.y - g.size().y), g, sx.error);
        }
        let mut changed = false;
        if fields.is_empty() {
            p.text(pos2(body.min.x, body.min.y + 4.0 + 18.0), Align2::LEFT_CENTER, "This effect has no configurable properties.", fxui::font(), sx.text);
        } else {
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(body).id_salt(("fx-opts", index)));
            child.set_clip_rect(body.intersect(ui.clip_rect()));
            egui::ScrollArea::vertical().id_salt(("fx-opts-scroll", index)).auto_shrink([false, false]).show(&mut child, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.add_space(4.0);
                let w = ui.available_width() - 12.0;
                for (i, f) in fields.iter().enumerate() {
                    let label = f.label();
                    let lg = ui.painter().layout(label.clone(), fxui::font(), sx.text, LABEL_W);
                    let eh = self.editor_height(ui, f.ty, w - LABEL_W - GAP);
                    let h = lg.size().y.max(eh).max(ROW_MIN);
                    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::hover());
                    let row = Rect::from_min_size(row.min, vec2(w, h));
                    let lr = Rect::from_min_size(pos2(row.min.x, row.center().y - lg.size().y / 2.0), lg.size());
                    ui.painter().galley(lr.min, lg, sx.text);
                    if !f.tip.is_empty() {
                        ui.interact(lr, Id::NULL.with(("fx-tip", index, i)), Sense::hover()).on_hover_text(f.tip);
                    }
                    let er = Rect::from_min_max(pos2(row.min.x + LABEL_W + GAP, row.min.y), row.max);
                    if self.editor(ui, sx, er, index, i, effect) {
                        changed = true;
                    }
                    ui.add_space(SPACING);
                }
            });
        }
        changed |= self.popups(ui, sx, effect, dark);
        changed
    }

    fn editor_height(&self, ui: &Ui, ty: Ty, w: f32) -> f32 {
        match ty {
            Ty::Bool => ROW_MIN,
            Ty::Margins => 17.0 + 3.0 + CONTROL_H,
            Ty::Flags(def) => {
                // A wrap panel of check boxes.
                let mut x = 0.0;
                let mut lines = 1.0;
                for (_, label, v) in def.items.iter().filter(|i| i.2 != 0 && i.2.is_power_of_two()) {
                    let _ = v;
                    let bw = 28.0 + fxui::text_w(ui.painter(), label, fxui::font()) + 12.0;
                    if x > 0.0 && x + bw > w {
                        lines += 1.0;
                        x = 0.0;
                    }
                    x += bw;
                }
                lines * 32.0
            }
            _ => CONTROL_H,
        }
    }

    /// One property's editor; true when it set the property.
    fn editor(&mut self, ui: &mut Ui, sx: &Sx, r: Rect, index: usize, i: usize, e: &mut Effect) -> bool {
        let f = e.fields()[i];
        let id = Id::NULL.with(("fx-field", index, i));
        let mid = |h: f32| Rect::from_min_size(pos2(r.min.x, r.center().y - h / 2.0), vec2(r.width(), h));
        let set = |e: &mut Effect, v: Val, me: &mut Self| {
            e.set_at(i, v);
            me.validation.clear();
            true
        };
        match (f.ty, e.vals[i].clone()) {
            (Ty::Bool, Val::Bool(mut b)) => {
                if fxui::toggle(ui, sx, mid(36.0), id, &mut b) {
                    return set(e, Val::Bool(b), self);
                }
            }
            (Ty::Flags(def), Val::Enum(v)) => {
                let mut x = r.min.x;
                let mut y = r.min.y;
                let mut out = None;
                for (_, label, bit) in def.items.iter().filter(|it| it.2 != 0 && it.2.is_power_of_two()) {
                    let bw = 28.0 + fxui::text_w(ui.painter(), label, fxui::font()) + 12.0;
                    if x > r.min.x && x + bw > r.max.x {
                        x = r.min.x;
                        y += 32.0;
                    }
                    let mut on = v & bit != 0;
                    if fxui::check(ui, sx, Rect::from_min_size(pos2(x, y), vec2(bw - 12.0, 32.0)), id.with(bit), &mut on, label, false) {
                        out = Some(if on { v | bit } else { v & !bit });
                    }
                    x += bw;
                }
                if let Some(n) = out {
                    return set(e, Val::Enum(n), self);
                }
            }
            (Ty::Enum(def), Val::Enum(v)) => {
                let resp = fxui::combo(ui, sx, mid(CONTROL_H), id, def.label_of(v), true);
                if resp.clicked() {
                    let entries = def.items.iter().enumerate().map(|(k, it)| MenuEntry::Item { icon: None, label: it.1.to_string(), shortcut: String::new(), checked: Some(it.2 == v), enabled: true, action: k as u32 }).collect();
                    self.combo = Some((Popup::new(id.with("popup"), resp.rect.left_bottom(), entries), i));
                }
            }
            (ty, Val::Num(mut n)) if ty.is_number() => {
                let (step, dec) = if ty.is_floating() { (0.1, 3) } else { (1.0, 0) };
                if fxui::number(ui, sx, mid(CONTROL_H), id, &mut n, -1_000_000.0, 1_000_000.0, step, dec, true) {
                    return set(e, Val::Num(n), self);
                }
            }
            (Ty::Color, Val::Color(c)) => {
                let resp = fxui::color_button(ui, sx, mid(CONTROL_H), id, &c);
                if resp.clicked() {
                    self.picker = Some((Picker::new(id.with("picker"), resp.rect.left_bottom() + vec2(0.0, 4.0), &c), Target::Field(i)));
                }
            }
            (Ty::Point | Ty::Size, Val::Pair(mut a, mut b)) => {
                let (la, lb) = if matches!(f.ty, Ty::Point) { ("X", "Y") } else { ("W", "H") };
                let cell = mid(CONTROL_H);
                let p = ui.painter().clone();
                let wa = fxui::text_w(&p, la, fxui::font());
                let wb = fxui::text_w(&p, lb, fxui::font());
                let input_w = ((cell.width() - wa - wb - 3.0 * 6.0) / 2.0).max(30.0);
                let x0 = cell.min.x;
                p.text(pos2(x0, cell.center().y), Align2::LEFT_CENTER, la, fxui::font(), sx.text);
                let ra = Rect::from_min_size(pos2(x0 + wa + 6.0, cell.min.y), vec2(input_w, CONTROL_H));
                p.text(pos2(ra.max.x + 6.0, cell.center().y), Align2::LEFT_CENTER, lb, fxui::font(), sx.text);
                let rb = Rect::from_min_size(pos2(ra.max.x + 6.0 + wb + 6.0, cell.min.y), vec2(input_w, CONTROL_H));
                let (mut fa, mut fb) = (a as f64, b as f64);
                let ca = fxui::number(ui, sx, ra, id.with("a"), &mut fa, -1_000_000.0, 1_000_000.0, 1.0, 0, false);
                let cb = fxui::number(ui, sx, rb, id.with("b"), &mut fb, -1_000_000.0, 1_000_000.0, 1.0, 0, false);
                if ca || cb {
                    a = fa as i32;
                    b = fb as i32;
                    return set(e, Val::Pair(a, b), self);
                }
            }
            (Ty::Margins, Val::Margins(mut m)) => {
                let cw = (r.width() - 3.0 * 6.0) / 4.0;
                let mut any = false;
                for (k, l) in ["L", "T", "R", "B"].iter().enumerate() {
                    let x = r.min.x + k as f32 * (cw + 6.0);
                    ui.painter().text(pos2(x + cw / 2.0, r.min.y + 8.5), Align2::CENTER_CENTER, *l, fxui::font(), sx.text);
                    let mut v = m[k] as f64;
                    if fxui::number(ui, sx, Rect::from_min_size(pos2(x, r.min.y + 20.0), vec2(cw, CONTROL_H)), id.with(k), &mut v, -1_000_000.0, 1_000_000.0, 1.0, 0, false) {
                        m[k] = v as i32;
                        any = true;
                    }
                }
                if any {
                    return set(e, Val::Margins(m), self);
                }
            }
            (Ty::Gradient, Val::Gradient(_)) => {
                let cell = mid(CONTROL_H);
                let bw = fxui::button_w(ui.painter(), None, "Edit gradient...");
                let br = Rect::from_min_size(cell.min, vec2(bw, CONTROL_H));
                if fxui::button(ui, sx, br, id, None, "Edit gradient...", true).clicked() {
                    self.gradient = Some(GradientFlyout { field: i, anchor: br.left_bottom() + vec2(0.0, 4.0), combo: None });
                }
            }
            (Ty::Font, Val::Font(font)) => {
                let mut text = self.texts[i].clone().unwrap_or_else(|| font.text());
                let resp = fxui::text_box(ui, sx, mid(CONTROL_H), id, &mut text, "", true);
                if resp.changed() {
                    self.texts[i] = Some(text.clone());
                    match Font::parse(&text) {
                        Some(f) => return set(e, Val::Font(f), self),
                        None => self.validation = "Input string was not in a correct format.".into(),
                    }
                }
                if !resp.has_focus() {
                    self.texts[i] = None;
                }
            }
            (Ty::Text, Val::Text(mut t)) => {
                if fxui::text_box(ui, sx, mid(CONTROL_H), id, &mut t, "", true).changed() {
                    return set(e, Val::Text(t), self);
                }
            }
            _ => {}
        }
        false
    }

    /// The drop-down list, colour picker and gradient flyout, over everything.
    fn popups(&mut self, ui: &mut Ui, sx: &Sx, e: &mut Effect, dark: bool) -> bool {
        let ctx = ui.ctx().clone();
        let mut changed = false;
        if let Some((popup, i)) = &mut self.combo {
            match menus::show(&ctx, popup, dark) {
                menus::Outcome::Chose(k) => {
                    if let Ty::Enum(def) = e.fields()[*i].ty {
                        if let Some(it) = def.items.get(k as usize) {
                            e.set_at(*i, Val::Enum(it.2));
                            changed = true;
                        }
                    }
                    self.combo = None;
                }
                menus::Outcome::Dismissed => self.combo = None,
                menus::Outcome::Open => {}
            }
        }
        // The gradient flyout stays open (and drawn) under its stops' colour picker.
        let picker_open = self.picker.is_some();
        if self.gradient.is_some() {
            changed |= self.gradient_flyout(&ctx, sx, e, dark, picker_open);
        }
        if let Some((picker, target)) = &mut self.picker {
            let (moved, open) = fxui::show_picker(&ctx, sx, picker);
            if moved {
                let c = picker.color();
                match *target {
                    Target::Field(i) => e.set_at(i, Val::Color(c)),
                    Target::Stop(i, s) => {
                        if let Val::Gradient(g) = &mut e.vals[i] {
                            if let Some(stop) = g.stops.get_mut(s) {
                                stop.0 = c;
                            }
                        }
                    }
                }
                changed = true;
            }
            if !open {
                self.picker = None;
            }
        }
        changed
    }

    /// GradientOptionsPanel: direction, "Add stop", and a row per stop (colour, location %,
    /// Remove). Stops are sorted when it closes.
    fn gradient_flyout(&mut self, ctx: &egui::Context, sx: &Sx, e: &mut Effect, dark: bool, keep_open: bool) -> bool {
        let Some(fly) = self.gradient.as_mut() else { return false };
        let i = fly.field;
        let Val::Gradient(g) = &mut e.vals[i] else {
            self.gradient = None;
            return false;
        };
        let mut changed = false;
        let mut inside = false;
        let mut open_picker: Option<(Picker, Target)> = None;
        let id = Id::NULL.with(("fx-gradient", i));
        let rows = g.stops.len();
        let list_h = (rows as f32 * (CONTROL_H + 8.0) - if rows > 0 { 8.0 } else { 0.0 }).min(300.0);
        let w = 380.0;
        let h = 12.0 + CONTROL_H + 10.0 + CONTROL_H + 10.0 + list_h + 12.0;
        egui::Area::new(id).order(egui::Order::Foreground).fixed_pos(fly.anchor).fade_in(false).constrain(true).show(ctx, |ui| {
            let (r, _) = ui.allocate_exact_size(vec2(w, h), Sense::click());
            inside = ui.rect_contains_pointer(r);
            let p = ui.painter().clone();
            p.rect_filled(r, CornerRadius::same(5), sx.bg_menu);
            p.rect_stroke(r, CornerRadius::same(5), Stroke::new(1.0, sx.border), StrokeKind::Inside);
            let inner = r.shrink(12.0);
            let mut y = inner.min.y;
            p.text(pos2(inner.min.x, y + CONTROL_H / 2.0), Align2::LEFT_CENTER, "Direction", fxui::font(), sx.text_secondary);
            let shown = GRADIENT_MODE.label_of(g.mode);
            let cw = fxui::text_w(&p, "Backward diagonal", fxui::font()) + 44.0;
            let cr = Rect::from_min_size(pos2(inner.max.x - cw, y), vec2(cw, CONTROL_H));
            if fxui::combo(ui, sx, cr, id.with("dir"), shown, true).clicked() {
                let entries = labels(&GRADIENT_MODE).iter().enumerate().map(|(k, l)| MenuEntry::Item { icon: None, label: l.to_string(), shortcut: String::new(), checked: Some(k as u32 == g.mode), enabled: true, action: k as u32 }).collect();
                fly.combo = Some(Popup::new(id.with("dir-popup"), cr.left_bottom(), entries));
            }
            y += CONTROL_H + 10.0;
            p.text(pos2(inner.min.x, y + CONTROL_H / 2.0), Align2::LEFT_CENTER, "Color stops", fxui::font(), sx.text_secondary);
            let aw = fxui::button_w(&p, None, "Add stop");
            if fxui::button(ui, sx, Rect::from_min_size(pos2(inner.max.x - aw, y), vec2(aw, CONTROL_H)), id.with("add"), None, "Add stop", true).clicked() {
                let at = if g.stops.is_empty() { 0.0 } else { (g.stops.iter().map(|s| s.1).fold(f32::MIN, f32::max) + 10.0).min(100.0) };
                g.stops.push((Color::named("White"), at));
                changed = true;
            }
            y += CONTROL_H + 10.0;
            let list = Rect::from_min_size(pos2(inner.min.x, y), vec2(inner.width(), list_h));
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(list).id_salt(id.with("list")));
            child.set_clip_rect(list);
            let mut remove = None;
            // Rows in location order (RebuildStops sorts them for display).
            let mut order: Vec<usize> = (0..g.stops.len()).collect();
            order.sort_by(|a, b| g.stops[*a].1.total_cmp(&g.stops[*b].1));
            egui::ScrollArea::vertical().id_salt(id.with("scroll")).auto_shrink([false, false]).show(&mut child, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                for (n, &s) in order.iter().enumerate() {
                    let (row, _) = ui.allocate_exact_size(vec2(list.width() - 4.0, CONTROL_H), Sense::hover());
                    let sid = id.with(("stop", s));
                    let br = Rect::from_min_size(row.min, vec2(42.0, CONTROL_H));
                    let resp = ui.interact(br, sid.with("color"), Sense::click());
                    let bp = ui.painter();
                    bp.rect_filled(br, CornerRadius::same(4), if resp.hovered() { sx.control_hover } else { sx.control });
                    bp.rect_stroke(br, CornerRadius::same(4), Stroke::new(1.0, sx.control_border), StrokeKind::Inside);
                    let sw = Rect::from_center_size(br.center(), vec2(28.0, 28.0));
                    fxui::checker(bp, sw, sx);
                    bp.rect_filled(sw, CornerRadius::same(3), fxui::color32(&g.stops[s].0));
                    if resp.clicked() {
                        open_picker = Some((Picker::new(sid.with("picker"), br.left_bottom() + vec2(0.0, 4.0), &g.stops[s].0), Target::Stop(i, s)));
                    }
                    let rw = fxui::button_w(ui.painter(), None, "Remove");
                    let nr = Rect::from_min_max(pos2(br.max.x + 8.0, row.min.y), pos2(row.max.x - rw - 8.0, row.max.y));
                    let mut loc = g.stops[s].1 as f64;
                    if fxui::number(ui, sx, nr, sid.with("loc"), &mut loc, 0.0, 100.0, 1.0, 0, true) {
                        g.stops[s].1 = loc.clamp(0.0, 100.0) as f32;
                        changed = true;
                    }
                    ui.painter().text(pos2(nr.min.x + 8.0 + fxui::text_w(ui.painter(), &fxui::number_text(loc, 0), fxui::font()) + 1.0, nr.center().y), Align2::LEFT_CENTER, "%", fxui::font(), sx.text);
                    if fxui::button(ui, sx, Rect::from_min_size(pos2(row.max.x - rw, row.min.y), vec2(rw, CONTROL_H)), sid.with("remove"), None, "Remove", true).clicked() {
                        remove = Some(s);
                    }
                    if n + 1 < order.len() {
                        ui.add_space(8.0);
                    }
                }
            });
            if let Some(s) = remove {
                g.stops.remove(s);
                changed = true;
            }
        });
        if let Some(popup) = fly.combo.as_mut() {
            match menus::show(ctx, popup, dark) {
                menus::Outcome::Chose(k) => {
                    g.mode = k;
                    changed = true;
                    fly.combo = None;
                }
                menus::Outcome::Dismissed => fly.combo = None,
                menus::Outcome::Open => {}
            }
            return changed;
        }
        if open_picker.is_some() && !keep_open {
            self.picker = open_picker;
            return changed;
        }
        let close = !keep_open && ctx.input(|inp| inp.key_pressed(egui::Key::Escape) || (inp.pointer.any_pressed() && !inside));
        if close {
            // flyout.Closed: gradient.Sort().
            if let Val::Gradient(g) = &mut e.vals[i] {
                g.sort();
            }
            self.gradient = None;
        }
        changed
    }
}
