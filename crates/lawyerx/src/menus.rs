//! Popup menus drawn as ShareX 22.5 draws its compact menus (ControlStyles.axaml): a panel in
//! the menu background with a 1 px border and 6 px corners, padded 6,2; 28 px items padded
//! 7,2 with a rounded hover fill; 16 px icons in the accent colour; a tick and bold text for
//! checked toggles; chevrons for submenus; 1 px separators.

use crate::icons;
use crate::sx::{self, Sx};
use crate::theme;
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

    pub fn enabled(mut self, on: bool) -> Self {
        if let Entry::Item { enabled, .. } = &mut self {
            *enabled = on;
        }
        self
    }
}

fn row_h() -> f32 {
    sx::menu_item_h()
}
/// A 1 px separator with 2 px above and below (ShareX.Density.Menu.SeparatorMargin).
const SEP_H: f32 = 5.0;
const CHECK_COL: f32 = 20.0;
const ICON_COL: f32 = 24.0;
/// The panel's vertical padding (ShareX.Density.Menu.Padding: 2 in both sizes).
const PAD_X: f32 = 2.0;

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

fn has_toggles(entries: &[Entry]) -> bool {
    entries.iter().any(|e| matches!(e, Entry::Item { checked: Some(_), .. }))
}

fn panel_width(painter: &egui::Painter, entries: &[Entry]) -> f32 {
    let font = theme::ui(sx::FONT);
    let bold = theme::semibold(sx::FONT);
    let lead = sx::menu_item_pad_x() + if has_toggles(entries) { CHECK_COL } else { 0.0 } + ICON_COL;
    let mut w: f32 = 160.0;
    for e in entries {
        let (label, extra) = match e {
            Entry::Item { label, shortcut, .. } => (label.as_str(), if shortcut.is_empty() { 0.0 } else { painter.layout_no_wrap(shortcut.clone(), font.clone(), Color32::WHITE).size().x + 28.0 }),
            Entry::Sub { label, .. } => (label.as_str(), 22.0),
            Entry::Sep => continue,
        };
        // Checked items are bold: measure that, so nothing moves when one is ticked.
        let text = painter.layout_no_wrap(label.to_string(), bold.clone(), Color32::WHITE).size().x;
        w = w.max(lead + text + extra + sx::menu_item_pad_x() + 2.0 * sx::menu_pad().0 + 8.0);
    }
    w
}

fn panel_height(entries: &[Entry]) -> f32 {
    entries.iter().map(|e| if matches!(e, Entry::Sep) { SEP_H } else { row_h() }).sum::<f32>() + 2.0 * PAD_X + 2.0
}

/// The size of a menu panel for these entries, for a window that holds just the menu.
pub fn panel_size(ctx: &egui::Context, entries: &[Entry]) -> egui::Vec2 {
    let probe = ctx.layer_painter(egui::LayerId::new(Order::Foreground, Id::NULL.with("menu-size-probe")));
    vec2(panel_width(&probe, entries).ceil(), panel_height(entries).ceil())
}

/// An icon by name: ShareX 22.5's Modern icon in the accent colour where the pack has one,
/// else the classic icon.
fn menu_icon(painter: &egui::Painter, name: &'static str, rect: Rect, sx: &Sx, enabled: bool) {
    let colour = if enabled { sx.accent_icon } else { sx.accent_icon.gamma_multiply(0.4) };
    if !icons::modern_try(painter, name, rect, 16.0, colour) {
        icons::paint(painter, name, rect, 16.0, !enabled);
    }
}

/// Draws one menu panel at `origin` (top-left), recursing into the open submenu.
/// Returns the chosen action, if any, and whether the pointer is over any panel.
fn panel(ctx: &egui::Context, sx: &Sx, id: Id, origin: Pos2, entries: &[Entry], depth: usize, path: &mut Vec<usize>) -> (Option<Action>, bool) {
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
    let toggles = has_toggles(entries);
    let mut chosen = None;
    let mut over = false;
    let mut child: Option<(usize, Pos2)> = None;
    egui::Area::new(id.with(("menu", depth))).order(Order::Foreground).fixed_pos(o).constrain(false).fade_in(false).interactable(true).show(ctx, |ui| {
        let painter = &ui.painter().clone();
        // A soft shadow, then the panel.
        painter.rect_filled(rect.translate(vec2(0.0, 2.0)).expand(2.0), CornerRadius::same(8), Color32::from_black_alpha(if sx.dark { 70 } else { 30 }));
        painter.rect_filled(rect, CornerRadius::same(6), sx.bg_menu);
        painter.rect_stroke(rect, CornerRadius::same(6), Stroke::new(1.0, sx.border), StrokeKind::Inside);
        let bg = ui.allocate_rect(rect, Sense::click());
        over |= bg.hovered();
        let (x0, x1) = (rect.min.x + sx::menu_pad().0, rect.max.x - sx::menu_pad().0);
        let mut y = rect.min.y + 1.0 + PAD_X;
        for (i, e) in entries.iter().enumerate() {
            let row = Rect::from_min_max(pos2(x0, y), pos2(x1, y + row_h()));
            let lead = row.min.x + sx::menu_item_pad_x();
            let icon_rect = Rect::from_min_size(pos2(lead + if toggles { CHECK_COL } else { 0.0 }, row.min.y), vec2(ICON_COL - 6.0, row_h()));
            let text_x = icon_rect.min.x + ICON_COL;
            match e {
                Entry::Sep => {
                    painter.hline(x0..=x1, (y + SEP_H / 2.0).floor() + 0.5, Stroke::new(1.0, sx.separator));
                    y += SEP_H;
                }
                Entry::Item { icon, label, shortcut, checked, enabled, action } => {
                    let r = ui.interact(row, id.with(("item", depth, i)), Sense::click());
                    if r.hovered() {
                        if *enabled {
                            painter.rect_filled(row, CornerRadius::same(4), sx.control_hover);
                        }
                        path.truncate(depth);
                    }
                    let ink = if *enabled { sx.text } else { sx.text.gamma_multiply(0.45) };
                    if let Some(true) = checked {
                        icons::modern(painter, "check", Rect::from_min_size(pos2(lead, row.min.y), vec2(CHECK_COL - 4.0, row_h())), 14.0, if *enabled { sx.accent_icon } else { ink });
                    }
                    if let Some(name) = icon {
                        menu_icon(painter, name, icon_rect, sx, *enabled);
                    }
                    let font = if *checked == Some(true) { theme::semibold(sx::FONT) } else { theme::ui(sx::FONT) };
                    painter.text(pos2(text_x, row.center().y), Align2::LEFT_CENTER, label, font, ink);
                    if !shortcut.is_empty() {
                        painter.text(pos2(row.max.x - 10.0, row.center().y), Align2::RIGHT_CENTER, shortcut, theme::ui(sx::FONT), sx.text.gamma_multiply(0.7));
                    }
                    if r.clicked() && *enabled {
                        chosen = Some(*action);
                    }
                    y += row_h();
                }
                Entry::Sub { icon, label, entries: _ } => {
                    let r = ui.interact(row, id.with(("sub", depth, i)), Sense::click());
                    let open = path.get(depth) == Some(&i);
                    if r.hovered() || r.clicked() {
                        path.truncate(depth);
                        path.push(i);
                    }
                    if open || r.hovered() {
                        painter.rect_filled(row, CornerRadius::same(4), sx.control_hover);
                    }
                    if let Some(name) = icon {
                        menu_icon(painter, name, icon_rect, sx, true);
                    }
                    painter.text(pos2(text_x, row.center().y), Align2::LEFT_CENTER, label, theme::ui(sx::FONT), sx.text);
                    icons::modern(painter, "chevron-right", Rect::from_min_size(pos2(row.max.x - 22.0, row.min.y), vec2(16.0, row_h())), 12.0, sx.text.gamma_multiply(0.8));
                    if path.get(depth) == Some(&i) {
                        child = Some((i, pos2(rect.max.x - 2.0, y - PAD_X - 1.0)));
                    }
                    y += row_h();
                }
            }
        }
    });
    if let Some((i, at)) = child {
        if let Entry::Sub { entries: sub, .. } = &entries[i] {
            let (c, o2) = panel(ctx, sx, id.with(("child", i)), at, sub, depth + 1, path);
            chosen = chosen.or(c);
            over |= o2;
        }
    }
    (chosen, over)
}

/// Shows an open popup. Call every frame while it is open.
pub fn show(ctx: &egui::Context, popup: &mut Popup, dark: bool) -> Outcome {
    let sx = Sx::of(dark);
    let (chosen, over) = panel(ctx, &sx, popup.id, popup.anchor, &popup.entries, 0, &mut popup.open_path);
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
        assert_eq!(panel_height(&entries), row_h() * 2.0 + SEP_H + 2.0 * PAD_X + 2.0);
    }
}
