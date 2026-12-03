//! Popup menus drawn the way ShareX's dark toolstrip renderer draws them: a flat panel in
//! the theme background with a 1 px border, 16 px icons in a left column, hover rows with
//! a lighter fill and a border, check marks on a tinted square, submenu arrows, and
//! two-tone separators.

use crate::icons;
use crate::theme::{self, Palette};
use egui::{pos2, vec2, Align2, Color32, CornerRadius, Id, Order, Pos2, Rect, Sense, Stroke, StrokeKind};

/// What a clickable menu item asks for. The caller decides what the number means.
pub type Action = u32;

#[derive(Clone, Debug)]
pub enum Entry {
    Item { icon: Option<&'static str>, label: String, shortcut: String, checked: Option<bool>, enabled: bool, action: Action },
    Sub { icon: Option<&'static str>, label: String, entries: Vec<Entry> },
    Sep,
}

impl Entry {
    pub fn item(icon: &'static str, label: impl Into<String>, action: Action) -> Self {
        Entry::Item { icon: Some(icon), label: label.into(), shortcut: String::new(), checked: None, enabled: true, action }
    }

    pub fn plain(label: impl Into<String>, action: Action) -> Self {
        Entry::Item { icon: None, label: label.into(), shortcut: String::new(), checked: None, enabled: true, action }
    }

    pub fn check(label: impl Into<String>, on: bool, action: Action) -> Self {
        Entry::Item { icon: None, label: label.into(), shortcut: String::new(), checked: Some(on), enabled: true, action }
    }

    pub fn sub(icon: &'static str, label: impl Into<String>, entries: Vec<Entry>) -> Self {
        Entry::Sub { icon: Some(icon), label: label.into(), entries }
    }

    pub fn shortcut(mut self, keys: impl Into<String>) -> Self {
        if let Entry::Item { shortcut, .. } = &mut self {
            *shortcut = keys.into();
        }
        self
    }

    pub fn enabled(mut self, on: bool) -> Self {
        if let Entry::Item { enabled, .. } = &mut self {
            *enabled = on;
        }
        self
    }
}

const ROW_H: f32 = 24.0;
const SEP_H: f32 = 7.0;
const ICON_COL: f32 = 28.0;
const PAD_X: f32 = 3.0;

/// An open popup menu: where it is and which submenus are expanded.
#[derive(Clone, Debug)]
pub struct Popup {
    pub anchor: Pos2,
    pub entries: Vec<Entry>,
    /// Index path of the submenu chain currently open.
    open_path: Vec<usize>,
    pub id: Id,
}

impl Popup {
    pub fn new(id: Id, anchor: Pos2, entries: Vec<Entry>) -> Self {
        Self { anchor, entries, open_path: Vec::new(), id }
    }
}

pub enum Outcome {
    /// Still open.
    Open,
    /// An item was chosen; the popup should close.
    Chose(Action),
    /// Clicked elsewhere or pressed Escape.
    Dismissed,
}

fn panel_width(painter: &egui::Painter, entries: &[Entry]) -> f32 {
    let font = theme::ui(13.0);
    let mut w: f32 = 140.0;
    for e in entries {
        let (label, extra) = match e {
            Entry::Item { label, shortcut, .. } => (label.as_str(), if shortcut.is_empty() { 0.0 } else { painter.layout_no_wrap(shortcut.clone(), font.clone(), Color32::WHITE).size().x + 28.0 }),
            Entry::Sub { label, .. } => (label.as_str(), 18.0),
            Entry::Sep => continue,
        };
        w = w.max(ICON_COL + 8.0 + painter.layout_no_wrap(label.to_string(), font.clone(), Color32::WHITE).size().x + extra + 24.0);
    }
    w
}

fn panel_height(entries: &[Entry]) -> f32 {
    entries.iter().map(|e| if matches!(e, Entry::Sep) { SEP_H } else { ROW_H }).sum::<f32>() + 2.0 * PAD_X
}

/// Draws one menu panel at `origin` (top-left), recursing into the open submenu.
/// Returns the chosen action, if any, and whether the pointer is over any panel.
fn panel(ctx: &egui::Context, p: &Palette, id: Id, origin: Pos2, entries: &[Entry], depth: usize, path: &mut Vec<usize>) -> (Option<Action>, bool) {
    let screen = ctx.content_rect();
    let painter_probe = ctx.layer_painter(egui::LayerId::new(Order::Foreground, id.with(depth)));
    let w = panel_width(&painter_probe, entries);
    let h = panel_height(entries);
    // Keep the panel on screen: flip left or move up when it would overflow.
    let mut o = origin;
    if o.x + w > screen.max.x {
        o.x = (screen.max.x - w).max(screen.min.x);
    }
    if o.y + h > screen.max.y {
        o.y = (screen.max.y - h).max(screen.min.y);
    }
    let rect = Rect::from_min_size(o, vec2(w, h));
    let mut chosen = None;
    let mut over = false;
    let mut child: Option<(usize, Pos2)> = None;
    egui::Area::new(id.with(("menu", depth))).order(Order::Foreground).fixed_pos(o).constrain(false).fade_in(false).interactable(true).show(ctx, |ui| {
        let painter = &ui.painter().clone();
        painter.rect_filled(rect.expand(1.0), CornerRadius::ZERO, Color32::from_black_alpha(60));
        painter.rect_filled(rect, CornerRadius::ZERO, p.bg0);
        painter.rect_stroke(rect, CornerRadius::ZERO, Stroke::new(1.0, p.line_strong), StrokeKind::Inside);
        let bg = ui.allocate_rect(rect, Sense::click());
        over |= bg.hovered();
        let mut y = rect.min.y + PAD_X;
        for (i, e) in entries.iter().enumerate() {
            match e {
                Entry::Sep => {
                    let sy = (y + SEP_H / 2.0).round();
                    painter.hline((rect.min.x + ICON_COL + 4.0)..=(rect.max.x - 4.0), sy, Stroke::new(1.0, p.line));
                    painter.hline((rect.min.x + ICON_COL + 4.0)..=(rect.max.x - 4.0), sy + 1.0, Stroke::new(1.0, if p.dark { Color32::from_rgb(44, 44, 44) } else { Color32::from_rgb(253, 253, 253) }));
                    y += SEP_H;
                }
                Entry::Item { icon, label, shortcut, checked, enabled, action } => {
                    let row = Rect::from_min_size(pos2(rect.min.x + 2.0, y), vec2(w - 4.0, ROW_H));
                    let r = ui.interact(row, id.with(("item", depth, i)), Sense::click());
                    if r.hovered() {
                        if *enabled {
                            painter.rect_filled(row, CornerRadius::ZERO, p.bg2);
                            painter.rect_stroke(row, CornerRadius::ZERO, Stroke::new(1.0, p.line_strong), StrokeKind::Inside);
                        }
                        path.truncate(depth);
                    }
                    let ink = if *enabled { p.text } else { p.faint };
                    let icon_rect = Rect::from_min_size(row.min, vec2(ICON_COL - 4.0, ROW_H));
                    if let Some(true) = checked {
                        let sq = Rect::from_center_size(icon_rect.center(), vec2(18.0, 18.0));
                        painter.rect_filled(sq, CornerRadius::ZERO, if p.dark { Color32::from_rgb(51, 51, 51) } else { Color32::from_rgb(225, 233, 244) });
                        painter.rect_stroke(sq, CornerRadius::ZERO, Stroke::new(1.0, p.line_strong), StrokeKind::Inside);
                    }
                    match (icon, checked) {
                        (Some(name), _) => icons::paint(painter, name, icon_rect, 16.0, !*enabled),
                        (None, Some(true)) => {
                            icons::paint(painter, "check", icon_rect, 16.0, false);
                        }
                        _ => {}
                    }
                    painter.text(pos2(row.min.x + ICON_COL + 4.0, row.center().y), Align2::LEFT_CENTER, label, theme::ui(13.0), ink);
                    if !shortcut.is_empty() {
                        painter.text(pos2(row.max.x - 10.0, row.center().y), Align2::RIGHT_CENTER, shortcut, theme::ui(13.0), p.dim);
                    }
                    if r.clicked() && *enabled {
                        chosen = Some(*action);
                    }
                    y += ROW_H;
                }
                Entry::Sub { icon, label, entries: _ } => {
                    let row = Rect::from_min_size(pos2(rect.min.x + 2.0, y), vec2(w - 4.0, ROW_H));
                    let r = ui.interact(row, id.with(("sub", depth, i)), Sense::click());
                    let open = path.get(depth) == Some(&i);
                    if r.hovered() || r.clicked() {
                        path.truncate(depth);
                        path.push(i);
                    }
                    if open || r.hovered() {
                        painter.rect_filled(row, CornerRadius::ZERO, p.bg2);
                        painter.rect_stroke(row, CornerRadius::ZERO, Stroke::new(1.0, p.line_strong), StrokeKind::Inside);
                    }
                    if let Some(name) = icon {
                        icons::paint(painter, name, Rect::from_min_size(row.min, vec2(ICON_COL - 4.0, ROW_H)), 16.0, false);
                    }
                    painter.text(pos2(row.min.x + ICON_COL + 4.0, row.center().y), Align2::LEFT_CENTER, label, theme::ui(13.0), p.text);
                    // A small solid triangle, as WinForms draws submenu arrows.
                    let c = pos2(row.max.x - 10.0, row.center().y);
                    painter.add(egui::Shape::convex_polygon(vec![c + vec2(-2.5, -4.0), c + vec2(2.0, 0.0), c + vec2(-2.5, 4.0)], p.text, Stroke::NONE));
                    if path.get(depth) == Some(&i) {
                        child = Some((i, pos2(rect.max.x - 2.0, y - PAD_X)));
                    }
                    y += ROW_H;
                }
            }
        }
    });
    if let Some((i, at)) = child {
        if let Entry::Sub { entries: sub, .. } = &entries[i] {
            let (c, o2) = panel(ctx, p, id.with(("child", i)), at, sub, depth + 1, path);
            chosen = chosen.or(c);
            over |= o2;
        }
    }
    (chosen, over)
}

/// Shows an open popup. Call every frame while it is open.
pub fn show(ctx: &egui::Context, popup: &mut Popup, dark: bool) -> Outcome {
    let p = Palette::of(dark);
    let (chosen, over) = panel(ctx, &p, popup.id, popup.anchor, &popup.entries, 0, &mut popup.open_path);
    if let Some(a) = chosen {
        return Outcome::Chose(a);
    }
    let (escape, clicked_elsewhere) = ctx.input(|i| (i.key_pressed(egui::Key::Escape), (i.pointer.any_pressed()) && !over));
    if escape || clicked_elsewhere {
        return Outcome::Dismissed;
    }
    Outcome::Open
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heights_account_for_separators() {
        let entries = vec![Entry::plain("a", 1), Entry::Sep, Entry::plain("b", 2)];
        assert_eq!(panel_height(&entries), ROW_H * 2.0 + SEP_H + 2.0 * PAD_X);
    }
}
