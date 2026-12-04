//! ShareX's Image history window (ShareX.HistoryLib/Views/ImageHistoryWindow.axaml): the History
//! toolbar without Advanced, a grid of thumbnail cards shown in batches, marquee selection, its
//! own keys and its own settings. Spec: docs/port/small-windows-spec.md section 2.
//!
//! Thumbnails come from the history database (made once per capture), so scrolling back does not
//! decode files again as ShareX does; textures of cards far out of view are still released.

use super::*;
use std::collections::{HashMap, HashSet};

/// ShareX's FileHelpers video extensions.
pub(super) const VIDEO_EXTS: [&str; 20] = ["mp4", "webm", "mkv", "avi", "vob", "ogv", "ogg", "mov", "qt", "wmv", "m4p", "m4v", "mpg", "mp2", "mpeg", "mpe", "mpv", "m2v", "flv", "f4v"];

pub(super) const HEADERS: [&str; 3] = ["None", "Top", "Bottom"];

pub(super) struct Thumb {
    tex: Option<TextureId>,
    size: (f32, f32),
    loading: bool,
}

/// What the Image history window keeps besides the shared History state.
#[derive(Default)]
pub(super) struct ImgState {
    pub(super) tw: f32,
    pub(super) th: f32,
    /// Index into HEADERS.
    pub(super) header: usize,
    /// Cards per batch; 0 = all at once.
    pub(super) batch: usize,
    pub(super) auto_load: bool,
    pub(super) filter_missing: bool,
    pub(super) image_only: bool,
    thumbs: HashMap<i64, Thumb>,
    pub(super) pending: Vec<(i64, Option<lx_core::Bitmap>)>,
    /// Cards loaded so far (the batches).
    pub(super) shown: usize,
    cols: usize,
    /// The search and toggles of the last filter run: a change starts over from the top.
    last: Option<(String, bool)>,
    /// Rebuild every card on the next frame (settings changed).
    pub(super) reset: bool,
    to_top: bool,
    scroll_to: Option<usize>,
    offset: f32,
    /// The card the arrow keys last moved to.
    focus: Option<usize>,
    /// A left press on a card: card, where, plain (no Ctrl or Shift), moved past 5 px.
    press: Option<(usize, Pos2, bool, bool)>,
    /// A marquee: start and current point in content coordinates, shown (moved past 5 px).
    marquee: Option<(Pos2, Pos2, bool)>,
    pub(super) focus_search: bool,
}

impl ImgState {
    fn first_batch(&self, len: usize) -> usize {
        if self.batch == 0 {
            len
        } else {
            self.batch.min(len)
        }
    }
}

/// "250, 150" or {"Width": 250, "Height": 150}.
pub(super) fn parse_size(v: Option<&serde_json::Value>) -> Option<(f32, f32)> {
    let v = v?;
    if let Some(s) = v.as_str() {
        let mut it = s.split(',').map(|x| x.trim().parse::<f32>());
        return match (it.next(), it.next()) {
            (Some(Ok(w)), Some(Ok(h))) => Some((w, h)),
            _ => None,
        };
    }
    Some((v.get("Width")?.as_f64()? as f32, v.get("Height")?.as_f64()? as f32))
}

pub(super) fn restore(w: &mut HistoryWin, s: &crate::settings::Settings) {
    let d = s.app_doc();
    let (tw, th) = parse_size(d.get("ImageHistorySettings.ThumbnailSize")).filter(|(a, b)| *a > 0.0 && *b > 0.0).unwrap_or((250.0, 150.0));
    w.img.tw = tw.clamp(32.0, 800.0);
    w.img.th = th.clamp(32.0, 800.0);
    w.img.header = match d.str("ImageHistorySettings.ThumbnailHeaderPosition") {
        "None" => 0,
        "Top" => 1,
        _ => 2,
    };
    w.img.batch = d.num("ImageHistorySettings.MaxItemCount").max(0.0) as usize;
    w.img.auto_load = d.bool("ImageHistorySettings.AutoLoadMoreItems");
    w.img.filter_missing = d.bool("ImageHistorySettings.FilterMissingFiles");
    w.img.image_only = d.bool("ImageHistorySettings.ImageOnly");
    w.favorites = d.bool("ImageHistorySettings.Favorites");
    if d.bool("ImageHistorySettings.RememberSearchText") {
        w.search = d.str("ImageHistorySettings.SearchText").to_string();
    }
    w.img.focus_search = true;
}

/// IHW.cs:271-367: path set, favorites AND search, image/video only, file present, pattern.
fn refilter(w: &mut HistoryWin) {
    let text = w.search.trim().to_string();
    let toggles = format!("{text}\u{1}{}\u{1}{}", w.img.image_only, w.img.filter_missing);
    let key = (toggles.clone(), w.favorites, w.all.len());
    if w.filter_key.as_ref() == Some(&key) && !w.img.reset {
        return;
    }
    let changed = w.img.reset || w.img.last.as_ref() != Some(&(toggles.clone(), w.favorites));
    w.img.reset = false;
    w.img.last = Some((toggles, w.favorites));
    w.filter_key = Some(key);
    let (favorites, image_only, missing) = (w.favorites, w.img.image_only, w.img.filter_missing);
    w.filtered = w
        .all
        .iter()
        .enumerate()
        .filter(|(_, e)| {
            let Some(path) = e.path.as_deref().filter(|p| !p.trim().is_empty()) else { return false };
            if favorites && !is_favorite(e) {
                return false;
            }
            if image_only && !has_ext(path, &IMAGE_EXTS) && !has_ext(path, &VIDEO_EXTS) {
                return false;
            }
            if missing && !std::path::Path::new(path).is_file() {
                return false;
            }
            if !text.is_empty() {
                let name_hit = wildcard(&text, &file_name(e));
                let tag_hit = [e.app.as_str(), e.title.as_str(), e.text.as_str()].iter().any(|t| !t.is_empty() && wildcard(&text, t)) || tag_values(e).any(|t| wildcard(&text, t));
                if !name_hit && !tag_hit {
                    return false;
                }
            }
            true
        })
        .map(|(i, _)| i)
        .collect();
    let len = w.filtered.len();
    if changed {
        // A new filter: back to the top, nothing selected, the first batch.
        w.selected.clear();
        w.anchor = None;
        w.img.focus = None;
        w.img.shown = w.img.first_batch(len);
        w.img.to_top = true;
        w.img.press = None;
        w.img.marquee = None;
    } else {
        // The history changed underneath: keep what is still there.
        let ids: HashSet<i64> = w.filtered.iter().map(|&i| w.all[i].id).collect();
        w.selected.retain(|id| ids.contains(id));
        w.img.shown = w.img.shown.max(w.img.first_batch(len)).min(len);
        if w.anchor.is_some_and(|a| a >= w.img.shown) {
            w.anchor = None;
        }
        if w.img.focus.is_some_and(|a| a >= w.img.shown) {
            w.img.focus = None;
        }
    }
}

pub(super) fn show(w: &mut HistoryWin, ui: &mut egui::Ui, gpu: &mut crate::editor::Gpu, s: &mut crate::settings::Settings, sx: &Sx, dark: bool) {
    // Thumbnails that arrived, kept only for cards that still want them.
    for (id, bitmap) in std::mem::take(&mut w.img.pending) {
        if let Some(t) = w.img.thumbs.get_mut(&id) {
            if let Some(old) = t.tex.take() {
                gpu.free(old);
            }
            t.size = bitmap.as_ref().map(|b| (b.width() as f32, b.height() as f32)).unwrap_or((0.0, 0.0));
            t.tex = bitmap.as_ref().and_then(|b| gpu.upload(b, false));
            t.loading = false;
        }
    }
    refilter(w);
    let full = ui.max_rect();
    ui.painter().rect_filled(full, 0.0, sx.bg_main);
    let bar = ERect::from_min_size(pos2(full.min.x + 10.0, full.min.y), vec2(full.width() - 20.0, 56.0));
    w.toolbar(ui, bar, s, sx);
    let area = ERect::from_min_max(pos2(full.min.x + 6.0, bar.max.y + 6.0), full.max - vec2(6.0, 6.0));
    grid(w, ui, gpu, area, sx);
    keys(w, ui);
    w.menus(ui, s, dark);
    w.modal(ui, full, s, sx);
}

struct Geo {
    cols: usize,
    slot_w: f32,
    card: egui::Vec2,
    row_h: f32,
}

fn geometry(w: &HistoryWin, width: f32) -> Geo {
    let slot_w = (w.img.tw + 18.0).max(50.0);
    let cols = ((width / slot_w).floor() as usize).max(1);
    let header_h = if w.img.header == 0 { 0.0 } else { 17.0 + 3.0 };
    // Border 1 and padding 4 on each side.
    let card = vec2(slot_w - 8.0, w.img.th + header_h + 10.0);
    Geo { cols, slot_w, card, row_h: card.y + 8.0 }
}

fn grid(w: &mut HistoryWin, ui: &mut egui::Ui, gpu: &mut crate::editor::Gpu, area: ERect, sx: &Sx) {
    let p = ui.painter().clone();
    if !w.loaded || w.filtered.is_empty() {
        let any = w.all.iter().any(|e| e.path.as_deref().is_some_and(|p| !p.trim().is_empty()));
        let (icon, text) = if !w.loaded { ("loading", "Loading...") } else if !any { ("images", "No image history items") } else { ("images", "No items match the current filter") };
        crate::icons::modern(&p, icon, ERect::from_center_size(area.center() - vec2(0.0, 18.0), vec2(44.0, 44.0)), 44.0, if !w.loaded { sx.accent_icon } else { sx.text_secondary });
        p.text(area.center() + vec2(0.0, 22.0), Align2::CENTER_CENTER, text, theme::ui(13.0), sx.text_secondary);
        release(w, gpu, &HashSet::new());
        return;
    }
    // The scroll bar takes its room on the right.
    let g = geometry(w, area.width() - 12.0);
    w.img.cols = g.cols;
    let shown = w.img.shown.min(w.filtered.len());
    let rows = shown.div_ceil(g.cols);
    let mut sa = egui::ScrollArea::vertical().id_salt("ih-grid").auto_shrink([false, false]).scroll_source(egui::scroll_area::ScrollSource { drag: egui::scroll_area::DragScroll::Never, ..egui::scroll_area::ScrollSource::ALL });
    if w.img.to_top {
        w.img.to_top = false;
        w.img.offset = 0.0;
        sa = sa.vertical_scroll_offset(0.0);
    } else if let Some(k) = w.img.scroll_to.take() {
        let top = (k / g.cols) as f32 * g.row_h;
        if top < w.img.offset {
            sa = sa.vertical_scroll_offset(top);
        } else if top + g.row_h > w.img.offset + area.height() {
            sa = sa.vertical_scroll_offset(top + g.row_h - area.height());
        }
    }
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(area));
    child.set_clip_rect(area);
    child.spacing_mut().item_spacing = vec2(0.0, 0.0);
    let mut cards: Vec<(usize, ERect)> = Vec::new();
    let mut want: Vec<i64> = Vec::new();
    let mut right: Option<(usize, Pos2)> = None;
    let header = w.img.header;
    let out = sa.show_rows(&mut child, g.row_h, rows, |ui, range| {
        for row in range {
            let (rr, _) = ui.allocate_exact_size(vec2(ui.available_width(), g.row_h), Sense::hover());
            for c in 0..g.cols {
                let idx = row * g.cols + c;
                if idx >= shown {
                    break;
                }
                let e = &w.all[w.filtered[idx]];
                let card = ERect::from_min_size(pos2(rr.min.x + c as f32 * g.slot_w + 4.0, rr.min.y + 4.0), g.card);
                cards.push((idx, card));
                let resp = ui.interact(card, ui.scope_id().with(("ih-card", e.id)), Sense::click());
                if resp.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if resp.secondary_clicked() {
                    right = Some((idx, resp.interact_pointer_pos().unwrap_or(card.center())));
                }
                let hot = w.selected.contains(&e.id) || resp.hovered();
                let painter = ui.painter();
                painter.rect_filled(card, CornerRadius::same(6), if hot { sx.control_hover } else { sx.control });
                painter.rect_stroke(card, CornerRadius::same(6), Stroke::new(1.0, if hot { sx.accent_border } else { sx.border }), StrokeKind::Inside);
                let content = card.shrink(5.0);
                let tw = content.width();
                let (head, tbox) = match header {
                    0 => (None, content),
                    1 => (Some(ERect::from_min_size(content.min, vec2(tw, 17.0))), ERect::from_min_size(content.min + vec2(0.0, 20.0), vec2(tw, w.img.th))),
                    _ => (Some(ERect::from_min_size(content.min + vec2(0.0, w.img.th + 3.0), vec2(tw, 17.0))), ERect::from_min_size(content.min, vec2(tw, w.img.th))),
                };
                if let Some(h) = head {
                    let shown_name = crate::mainwin::truncate(painter, &file_name(e), theme::ui(13.0), tw);
                    painter.text(h.center(), Align2::CENTER_CENTER, shown_name, theme::ui(13.0), sx.text);
                }
                painter.rect_filled(tbox, CornerRadius::same(4), sx.bg_panel);
                let video = e.path.as_deref().is_some_and(|p| has_ext(p, &VIDEO_EXTS));
                match w.img.thumbs.get(&e.id) {
                    Some(Thumb { tex: Some(t), size, .. }) if size.0 > 0.0 && size.1 > 0.0 => {
                        // Uniform, never past the capture's own size.
                        let cap = if e.width > 0 { (e.width as f32 / size.0).max(1.0) } else { 1.0 };
                        let k = (tbox.width() / size.0).min(tbox.height() / size.1).min(cap);
                        let img = ERect::from_center_size(tbox.center(), vec2(size.0 * k, size.1 * k));
                        painter.with_clip_rect(tbox.intersect(ui.clip_rect())).image(*t, img, ERect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                        if video {
                            painter.circle_filled(tbox.center(), 25.0, Color32::from_rgba_unmultiplied(0x18, 0x18, 0x18, 0xB8));
                            crate::icons::modern(painter, "play", ERect::from_center_size(tbox.center(), vec2(18.0, 18.0)), 18.0, Color32::from_rgb(0xA9, 0xA9, 0xA9));
                        }
                    }
                    other => {
                        let loading = other.is_none_or(|t| t.loading);
                        if other.is_none() {
                            want.push(e.id);
                        }
                        let cy = tbox.center().y - if loading { 12.0 } else { 0.0 };
                        crate::icons::modern(painter, if video { "file-video" } else { "image" }, ERect::from_center_size(pos2(tbox.center().x, cy), vec2(30.0, 30.0)), 30.0, sx.text_secondary);
                        if loading {
                            painter.text(pos2(tbox.center().x, cy + 15.0 + 6.0), Align2::CENTER_TOP, "Loading...", theme::ui(13.0), sx.text_secondary);
                        }
                    }
                }
                if is_favorite(e) {
                    crate::icons::modern(painter, "star", ERect::from_min_size(pos2(card.max.x - 6.0 - 16.0, card.min.y + 6.0), vec2(16.0, 16.0)), 16.0, sx.accent_icon);
                }
            }
        }
    });
    w.img.offset = out.state.clamped_offset().y;
    let view = out.inner_rect;
    let origin_y = view.min.y - w.img.offset;

    // Thumbnails: ask for the cards on screen, release those well out of view.
    let margin = (view.height() / g.row_h).ceil() as usize + 1;
    let keep: HashSet<i64> = match (cards.first(), cards.last()) {
        (Some(a), Some(b)) => {
            let first = (a.0 / g.cols).saturating_sub(margin) * g.cols;
            let last = ((b.0 / g.cols + margin + 1) * g.cols).min(shown);
            (first..last).map(|i| w.all[w.filtered[i]].id).collect()
        }
        _ => HashSet::new(),
    };
    release(w, gpu, &keep);
    for id in want {
        w.img.thumbs.insert(id, Thumb { tex: None, size: (0.0, 0.0), loading: true });
        w.requests.push(HistRequest::Thumbnail(id));
    }

    // The next batch, near the end or while the cards do not fill the view.
    let content_h = rows as f32 * g.row_h;
    if w.img.auto_load && w.img.batch > 0 && shown < w.filtered.len() && w.img.offset + view.height() >= content_h - (120f32).max(w.img.th) {
        w.img.shown = (shown + w.img.batch).min(w.filtered.len());
        ui.ctx().request_repaint();
    }

    pointer(w, ui, area, &cards, &g, origin_y, view.min.x, shown);
    if let Some((i, at)) = right {
        let id = w.all[w.filtered[i]].id;
        if !w.selected.contains(&id) {
            w.selected.clear();
            w.selected.insert(id);
            w.anchor = Some(i);
        }
        w.open_menu(ui, at);
    }
    // The marquee outline, clipped to the list.
    if let Some((a, b, true)) = w.img.marquee {
        let r = ERect::from_two_pos(pos2(a.x, a.y + origin_y), pos2(b.x, b.y + origin_y));
        p.with_clip_rect(area).rect_stroke(r, 0.0, Stroke::new(1.0, sx.accent_border), StrokeKind::Inside);
    }
}

/// Frees the thumbnails of cards not in `keep`.
fn release(w: &mut HistoryWin, gpu: &mut crate::editor::Gpu, keep: &HashSet<i64>) {
    w.img.thumbs.retain(|id, t| {
        if keep.contains(id) {
            return true;
        }
        if let Some(tex) = t.tex.take() {
            gpu.free(tex);
        }
        false
    });
}

/// IHW.cs:457-585: press selects, a plain click opens on release, a drag on empty space draws a
/// marquee.
#[allow(clippy::too_many_arguments)]
fn pointer(w: &mut HistoryWin, ui: &egui::Ui, area: ERect, cards: &[(usize, ERect)], g: &Geo, origin_y: f32, left: f32, shown: usize) {
    let (pos, pressed, released, mods) = ui.input(|i| (i.pointer.latest_pos(), i.pointer.primary_pressed(), i.pointer.primary_released(), i.modifiers));
    let free = w.modal.is_none() && w.menu.is_none() && w.cols_menu.is_none();
    let here = pos.filter(|p| area.contains(*p) && ui.ctx().layer_id_at(*p) == Some(ui.layer_id()));
    let hit = here.and_then(|p| cards.iter().find(|(_, r)| r.contains(p)).map(|c| c.0));
    if pressed && free {
        if let Some(at) = here {
            match hit {
                Some(i) => {
                    let id = w.all[w.filtered[i]].id;
                    if mods.shift && w.anchor.is_some() {
                        let a = w.anchor.unwrap_or(i);
                        w.selected = (a.min(i)..=a.max(i)).map(|k| w.all[w.filtered[k]].id).collect();
                    } else if mods.command {
                        if !w.selected.remove(&id) {
                            w.selected.insert(id);
                        }
                        w.anchor = Some(i);
                    } else {
                        w.selected.clear();
                        w.selected.insert(id);
                        w.anchor = Some(i);
                    }
                    w.img.focus = Some(i);
                    w.img.press = Some((i, at, !mods.shift && !mods.command, false));
                }
                // Not on the scroll bar at the right.
                None if !mods.any() && shown > 0 && at.x < area.max.x - 12.0 => {
                    let c = pos2(at.x, at.y - origin_y);
                    w.img.marquee = Some((c, c, false));
                }
                None => {}
            }
        }
    }
    if let Some(p) = pos {
        if let Some(press) = w.img.press.as_mut() {
            if p.distance(press.1) > 5.0 {
                press.3 = true;
            }
        }
        if let Some(m) = w.img.marquee.as_mut() {
            m.1 = pos2(p.x, p.y - origin_y);
            if m.0.distance(m.1) > 5.0 {
                m.2 = true;
            }
        }
    }
    if released {
        if let Some((i, _, plain, moved)) = w.img.press.take() {
            if plain && !moved && hit == Some(i) && free {
                w.open_image();
            }
        }
        if let Some((a, b, true)) = w.img.marquee.take() {
            let r = ERect::from_two_pos(a, b);
            let mut first = None;
            w.selected.clear();
            for k in 0..shown {
                let cr = ERect::from_min_size(pos2(left + (k % g.cols) as f32 * g.slot_w + 4.0, (k / g.cols) as f32 * g.row_h + 4.0), g.card);
                if cr.intersects(r) {
                    w.selected.insert(w.all[w.filtered[k]].id);
                    first.get_or_insert(k);
                }
            }
            w.anchor = first;
            w.img.focus = first;
        }
    }
    if w.img.marquee.is_some() {
        ui.ctx().request_repaint();
    }
}

/// IHW.cs:1104-1153.
fn keys(w: &mut HistoryWin, ui: &mut egui::Ui) {
    if w.modal.is_some() || w.menu.is_some() || w.cols_menu.is_some() {
        return;
    }
    let typing = ui.ctx().text_edit_focused();
    let k = |key: Key| ui.input(|i| i.key_pressed(key));
    let (ctrl, shift, alt) = ui.input(|i| (i.modifiers.command, i.modifiers.shift, i.modifiers.alt));
    if k(Key::Escape) {
        w.requests.push(HistRequest::Close);
        return;
    }
    if k(Key::F5) {
        w.reload();
    }
    let shown = w.img.shown.min(w.filtered.len());
    let cols = w.img.cols.max(1);
    // Moves (the search box keeps Left, Right, Home and End for its caret).
    let first = w.filtered[..shown].iter().position(|&i| w.selected.contains(&w.all[i].id));
    let from = w.img.focus.filter(|&f| f < shown && w.selected.contains(&w.all[w.filtered[f]].id)).or(first).unwrap_or(0);
    let target = if shown == 0 {
        None
    } else if k(Key::ArrowUp) {
        Some(from.saturating_sub(cols))
    } else if k(Key::ArrowDown) {
        Some((from + cols).min(shown - 1))
    } else if typing {
        None
    } else if k(Key::ArrowLeft) {
        Some(from.saturating_sub(1))
    } else if k(Key::ArrowRight) {
        Some((from + 1).min(shown - 1))
    } else if k(Key::Home) {
        Some(0)
    } else if k(Key::End) {
        Some(shown - 1)
    } else {
        None
    };
    if let Some(t) = target {
        if shift && w.anchor.is_some() {
            let a = w.anchor.unwrap_or(t);
            w.selected = (a.min(t)..=a.max(t)).map(|k| w.all[w.filtered[k]].id).collect();
        } else {
            w.selected.clear();
            w.selected.insert(w.all[w.filtered[t]].id);
            w.anchor = Some(t);
        }
        w.img.focus = Some(t);
        w.img.scroll_to = Some(t);
    }
    if typing {
        return;
    }
    if ctrl && k(Key::A) {
        w.selected = w.filtered[..shown].iter().map(|&i| w.all[i].id).collect();
    }
    let Some(first) = w.first_selected().cloned() else { return };
    let ks = super::Keys::read(ui);
    // Looked at only when a key needs it.
    let path = || first.path.clone().filter(|p| std::path::Path::new(p).is_file());
    let image = || path().is_some_and(|p| has_ext(&p, &IMAGE_EXTS));
    if ks.enter {
        if ctrl {
            if let Some(p) = path() {
                w.requests.push(HistRequest::OpenPath(p));
            }
        } else if shift {
            if let Some(p) = path() {
                w.requests.push(HistRequest::Reveal(p));
            }
        } else {
            w.open_image();
        }
    }
    // Only when a key needs the selection (it can be every item).
    let wanted = ks.copy_url || ks.copy_paths || ks.copy_file || ks.delete || ks.delete_files;
    let sel: Vec<Entry> = if wanted { w.selected_entries().into_iter().cloned().collect() } else { Vec::new() };
    // There is no Ctrl+Shift+C here.
    if ks.copy_url {
        let v: Vec<String> = sel.iter().filter_map(|e| e.url.clone()).filter(|u| !u.trim().is_empty()).collect();
        if !v.is_empty() {
            w.requests.push(HistRequest::CopyText(v.join("\r\n")));
        }
    } else if ks.copy_file {
        let v: Vec<String> = sel.iter().filter_map(|e| e.path.clone()).filter(|p| std::path::Path::new(p).is_file()).collect();
        if !v.is_empty() {
            w.requests.push(HistRequest::CopyFiles(v));
        }
    } else if ks.copy_image && alt && image() {
        w.requests.push(HistRequest::CopyImage(first.id));
    }
    if ks.delete || ks.delete_files {
        let ids: Vec<i64> = sel.iter().map(|e| e.id).collect();
        let has_file = sel.iter().any(|e| e.path.as_deref().is_some_and(|p| std::path::Path::new(p).is_file()));
        if ks.delete || has_file {
            w.modal = Some(Modal::Prompt { kind: if ks.delete_files { PromptKind::DeleteFiles } else { PromptKind::Delete }, ids, text: String::new(), focus: false });
        }
    }
    if ctrl && ks.u {
        if let Some(p) = path() {
            w.requests.push(HistRequest::Upload(p));
        }
    }
    if ctrl && ks.e && image() {
        w.requests.push(HistRequest::Edit(first.id));
    }
    if ctrl && ks.p && image() {
        w.requests.push(HistRequest::Pin(first.id));
    }
}

/// A Fluent ToggleSwitch with its text on the right.
pub(super) fn toggle(ui: &mut egui::Ui, sx: &Sx, text: &str, value: &mut bool) {
    let tw = ui.painter().layout_no_wrap(text.to_string(), theme::ui(13.0), Color32::WHITE).size().x;
    let (r, resp) = ui.allocate_exact_size(vec2(40.0 + 10.0 + tw, 24.0), Sense::click());
    if resp.clicked() {
        *value = !*value;
    }
    let p = ui.painter();
    let track = ERect::from_min_size(pos2(r.min.x, r.center().y - 10.0), vec2(40.0, 20.0));
    let hover = resp.hovered();
    if *value {
        p.rect_filled(track, CornerRadius::same(10), if hover { sx.accent_end } else { sx.accent });
        p.circle_filled(pos2(track.max.x - 10.0, track.center().y), if hover { 7.0 } else { 6.0 }, sx.on_accent);
    } else {
        p.rect_filled(track, CornerRadius::same(10), if hover { sx.control_hover } else { sx.control });
        p.rect_stroke(track, CornerRadius::same(10), Stroke::new(1.0, sx.text_secondary), StrokeKind::Inside);
        p.circle_filled(pos2(track.min.x + 10.0, track.center().y), if hover { 6.0 } else { 5.0 }, sx.text_secondary);
    }
    p.text(pos2(track.max.x + 10.0, r.center().y), Align2::LEFT_CENTER, text, theme::ui(13.0), sx.text);
}

impl HistoryWin {
    /// The Image history window (ShareX's ImageHistoryWindow).
    pub fn new_images() -> Self {
        let mut w = Self::new();
        w.images = true;
        w
    }

    #[cfg(test)]
    pub fn open_settings(&mut self, s: &crate::settings::Settings) {
        self.modal = Some(Modal::ImageSettings(self.image_settings(s)));
    }

    pub fn set_thumbnail(&mut self, id: i64, bitmap: Option<lx_core::Bitmap>) {
        self.img.pending.push((id, bitmap));
    }

    /// IHW.cs:958-980: an image, text or video file opens; anything else asks first.
    pub(super) fn open_image(&mut self) {
        let Some(e) = self.first_selected() else { return };
        let Some(path) = e.path.clone().filter(|p| std::path::Path::new(p).is_file()) else { return };
        if has_ext(&path, &IMAGE_EXTS) {
            self.show_selected_image();
        } else if has_ext(&path, &TEXT_EXTS) || has_ext(&path, &VIDEO_EXTS) {
            self.requests.push(HistRequest::OpenPath(path));
        } else {
            self.modal = Some(Modal::Prompt { kind: PromptKind::OpenFile, ids: vec![e.id], text: path, focus: false });
        }
    }

    /// Done in the settings dialog (IHW.cs:755-775).
    pub(super) fn apply_image_settings(&mut self, v: &ImageSettings, s: &mut crate::settings::Settings) {
        let d = s.app_mut();
        d.set("ImageHistorySettings.ThumbnailSize", format!("{}, {}", v.tw.round() as i64, v.th.round() as i64));
        d.set("ImageHistorySettings.ThumbnailHeaderPosition", HEADERS[v.header.min(2)]);
        d.set("ImageHistorySettings.MaxItemCount", v.batch.round() as i64);
        d.set("ImageHistorySettings.AutoLoadMoreItems", v.auto_load);
        d.set("ImageHistorySettings.FilterMissingFiles", v.filter_missing);
        d.set("ImageHistorySettings.ImageOnly", v.image_only);
        d.set("ImageHistorySettings.RememberSearchText", v.remember_search);
        d.set("ImageHistorySettings.RememberWindowState", v.remember_window);
        d.set("ImageHistorySettings.SearchText", if v.remember_search { self.search.clone() } else { String::new() });
        self.img.tw = (v.tw as f32).clamp(32.0, 800.0);
        self.img.th = (v.th as f32).clamp(32.0, 800.0);
        self.img.header = v.header.min(2);
        self.img.batch = v.batch.max(0.0) as usize;
        self.img.auto_load = v.auto_load;
        self.img.filter_missing = v.filter_missing;
        self.img.image_only = v.image_only;
        self.img.reset = true;
        self.requests.push(HistRequest::SaveSettings);
    }

    pub(super) fn image_settings(&self, s: &crate::settings::Settings) -> ImageSettings {
        let d = s.app_doc();
        ImageSettings {
            tw: self.img.tw as f64,
            th: self.img.th as f64,
            header: self.img.header,
            batch: self.img.batch as f64,
            auto_load: self.img.auto_load,
            filter_missing: self.img.filter_missing,
            image_only: self.img.image_only,
            remember_search: d.bool("ImageHistorySettings.RememberSearchText"),
            remember_window: d.bool("ImageHistorySettings.RememberWindowState"),
        }
    }
}

/// The Image history settings dialog's values while it is open.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct ImageSettings {
    pub(super) tw: f64,
    pub(super) th: f64,
    pub(super) header: usize,
    pub(super) batch: f64,
    pub(super) auto_load: bool,
    pub(super) filter_missing: bool,
    pub(super) image_only: bool,
    pub(super) remember_search: bool,
    pub(super) remember_window: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: i64, path: Option<&str>, tags: &[&str]) -> Entry {
        Entry { id, created_ms: 0, kind: MediaKind::Image, path: path.map(String::from), width: 0, height: 0, bytes: 0, app: String::new(), title: String::new(), text: String::new(), url: None, tags: tags.iter().map(|t| t.to_string()).collect(), pinned: false }
    }

    #[test]
    fn sizes_parse_both_forms() {
        assert_eq!(parse_size(Some(&serde_json::json!("250, 150"))), Some((250.0, 150.0)));
        assert_eq!(parse_size(Some(&serde_json::json!({"Width": 300, "Height": 200}))), Some((300.0, 200.0)));
        assert_eq!(parse_size(Some(&serde_json::json!("x"))), None);
    }

    #[test]
    fn filter_keeps_files_and_combines_favorites_with_search() {
        let mut w = HistoryWin::new_images();
        w.img.image_only = true;
        w.img.batch = 2;
        w.set_items(vec![entry(1, Some("C:/a/cat.png"), &["Favorite"]), entry(2, None, &[]), entry(3, Some("C:/a/dog.png"), &[]), entry(4, Some("C:/a/notes.txt"), &[]), entry(5, Some("C:/a/clip.mp4"), &["Favorite"])]);
        refilter(&mut w);
        let ids = |w: &HistoryWin| w.filtered.iter().map(|&i| w.all[i].id).collect::<Vec<_>>();
        assert_eq!(ids(&w), vec![1, 3, 5]);
        assert_eq!(w.img.shown, 2);
        w.favorites = true;
        w.search = "cat".into();
        refilter(&mut w);
        assert_eq!(ids(&w), vec![1]);
        assert!(w.selected.is_empty());
    }
}
