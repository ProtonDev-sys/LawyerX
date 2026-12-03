//! ShareX's FileExistWindow (ShareX/Presentation/FileExist) and TaskHelpers.HandleExistsFile:
//! what happens when a file about to be written already exists. Spec section 12.

use crate::sx::Sx;
use crate::theme;
use crate::uploadui::{self, HEADER_H};
use egui::{pos2, vec2, Align2, Id, Rect};
use std::path::{Path, PathBuf};

pub const WIDTH: f32 = 580.0;
const ACTION_H: f32 = 52.0;

/// Client height: the header, 14, the path card (33), the name label and box (17 + 4 + 32), four
/// 52 tall buttons, 8 between rows, 18.
pub fn height() -> f32 {
    HEADER_H + 14.0 + 33.0 + 8.0 + 53.0 + 4.0 * (8.0 + ACTION_H) + 18.0
}

/// FileHelpers.GetUniqueFilePath: `name (2).ext`, `name (3).ext`, ..., continuing a ` (n)` the
/// name already has.
pub fn unique_file_path(path: &Path) -> PathBuf {
    if !path.exists() {
        return path.to_path_buf();
    }
    let dir = path.parent().map(Path::to_path_buf).unwrap_or_default();
    let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let ext = path.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
    let (base, mut n) = match stem.strip_suffix(')').and_then(|s| s.rsplit_once(" (")) {
        Some((b, num)) if !b.is_empty() && !num.is_empty() && num.chars().all(|c| c.is_ascii_digit()) => (b.to_string(), num.parse::<u64>().unwrap_or(1)),
        _ => (stem.clone(), 1),
    };
    loop {
        n += 1;
        let candidate = dir.join(format!("{base} ({n}){ext}"));
        if !candidate.exists() {
            return candidate;
        }
    }
}

/// TaskHelpers.HandleExistsFile: the path to write, or `None` to not write. `action` is the
/// task's ImageSettings.FileExistAction.
pub fn handle_exists(path: PathBuf, action: &str) -> Option<PathBuf> {
    if !path.exists() {
        return Some(path);
    }
    match action {
        "Overwrite" => Some(path),
        "UniqueName" => Some(unique_file_path(&path)),
        "Cancel" => None,
        _ => match crate::prompt::ask(crate::prompt::Ask::FileExist(path.clone())) {
            Some(crate::prompt::Answer::Path(p)) => p,
            // No window to ask in: never replace a file unasked.
            _ => Some(unique_file_path(&path)),
        },
    }
}

pub struct FileExistWin {
    pub path: PathBuf,
    original: String,
    unique: PathBuf,
    new_name: String,
    first: bool,
}

impl FileExistWin {
    pub fn new(path: PathBuf) -> Self {
        let original = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        let unique = unique_file_path(&path);
        Self { path, new_name: original.clone(), original, unique, first: true }
    }

    fn ext(&self) -> String {
        self.path.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default()
    }

    /// FE.cs:82-86: the new name with the original extension, or nothing.
    pub fn new_file_name(&self) -> String {
        if self.new_name.is_empty() { String::new() } else { format!("{}{}", self.new_name, self.ext()) }
    }

    /// FE.cs:96-97.
    pub fn new_name_allowed(&self) -> bool {
        !self.new_name.is_empty() && !self.new_name.eq_ignore_ascii_case(&self.original)
    }

    fn with_new_name(&self) -> Option<PathBuf> {
        let n = self.new_file_name();
        (!n.is_empty()).then(|| self.path.parent().map(|d| d.join(&n)).unwrap_or_else(|| PathBuf::from(&n)))
    }

    /// Enter (FE.cs:132-150): the new name if it differs, else the file as it is.
    pub fn enter(&self) -> Option<Option<PathBuf>> {
        if self.new_name.is_empty() {
            return None;
        }
        if self.new_name.eq_ignore_ascii_case(&self.original) { Some(Some(self.path.clone())) } else { self.with_new_name().map(Some) }
    }

    /// Draws the window; returns the answer: where to write, or `None` to cancel.
    pub fn show(&mut self, ui: &mut egui::Ui, sx: &Sx) -> Option<Option<PathBuf>> {
        let full = ui.max_rect();
        let p = ui.painter().clone();
        p.rect_filled(full, 0.0, sx.bg_main);
        uploadui::header(&p, sx, full, "warning", "A file with this name already exists", Some("Choose a new file name or select how ShareX should continue."));
        let x0 = full.min.x + 18.0;
        let w = full.width() - 36.0;
        let mut y = full.min.y + HEADER_H + 14.0;
        // The path.
        let card = Rect::from_min_size(pos2(x0, y), vec2(w, 33.0));
        uploadui::card(&p, sx, card, 6);
        crate::icons::modern(&p, "file", Rect::from_min_size(pos2(card.min.x + 10.0, card.center().y - 8.0), vec2(16.0, 16.0)), 16.0, sx.accent_icon);
        let full_path = self.path.to_string_lossy().into_owned();
        let tx = card.min.x + 10.0 + 16.0 + 8.0;
        let shown = crate::mainwin::truncate(&p, &full_path, theme::mono(13.0), card.max.x - 10.0 - tx);
        p.text(pos2(tx, card.center().y), Align2::LEFT_CENTER, shown, theme::mono(13.0), sx.text_secondary);
        ui.interact(card, Id::NULL.with("fe-path"), egui::Sense::hover()).on_hover_text(&full_path);
        y = card.max.y + 8.0;
        // The new name.
        p.text(pos2(x0, y), Align2::LEFT_TOP, "New file name", theme::semibold(13.0), sx.text_secondary);
        y += 17.0 + 4.0;
        let id = Id::NULL.with("fe-name");
        uploadui::line_box(ui, sx, Rect::from_min_size(pos2(x0, y), vec2(w, 32.0)), id, &mut self.new_name, "", (8.0, 5.0), theme::ui(13.0), true);
        if std::mem::take(&mut self.first) {
            ui.memory_mut(|m| m.request_focus(id));
            let mut state = egui::text_edit::TextEditState::load(ui.ctx(), id).unwrap_or_default();
            let n = self.new_name.chars().count();
            state.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(n))));
            state.store(ui.ctx(), id);
        }
        y += 32.0 + 8.0;
        let unique_name = self.unique.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let file_name = self.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let new_file = self.new_file_name();
        let actions: [(&str, &str, Option<&str>, bool, bool); 4] = [
            ("edit", "Use new name", Some(new_file.as_str()), true, self.new_name_allowed()),
            ("file", "Overwrite", Some(file_name.as_str()), true, true),
            ("duplicate", "Use unique name", Some(unique_name.as_str()), true, true),
            ("close", "Cancel", None, false, true),
        ];
        let mut clicked = None;
        for (i, (icon, title, file, accent, enabled)) in actions.iter().enumerate() {
            let r = Rect::from_min_size(pos2(x0, y), vec2(w, ACTION_H));
            if action_button(ui, sx, r, Id::NULL.with(("fe-act", i)), icon, *accent, title, *file, *enabled).clicked() {
                clicked = Some(i);
            }
            y += ACTION_H + 8.0;
        }
        let (esc, enter) = uploadui::keys(ui);
        match clicked {
            Some(0) => return self.with_new_name().map(Some),
            Some(1) => return Some(Some(self.path.clone())),
            Some(2) => return Some(Some(self.unique.clone())),
            Some(_) => return Some(None),
            None => {}
        }
        if esc {
            return Some(None);
        }
        if enter {
            return self.enter();
        }
        None
    }
}

/// An `action-button`: 52 tall, padding 11,6; the icon (17), 10 apart from a title (SemiBold) over
/// the file it means (12, secondary, trimmed, with its full path as tooltip).
#[allow(clippy::too_many_arguments)]
fn action_button(ui: &mut egui::Ui, sx: &Sx, r: Rect, id: Id, icon: &str, accent: bool, title: &str, file: Option<&str>, enabled: bool) -> egui::Response {
    let resp = uploadui::button(ui, sx, r, id, "", None, 0.0, false, enabled);
    let p = ui.painter();
    let ink = uploadui::faded(sx.text, enabled);
    let icon_c = uploadui::faded(if accent { sx.accent_icon } else { sx.text }, enabled);
    crate::icons::modern(p, icon, Rect::from_min_size(pos2(r.min.x + 11.0, r.center().y - 8.5), vec2(17.0, 17.0)), 17.0, icon_c);
    let x = r.min.x + 11.0 + 17.0 + 10.0;
    match file {
        Some(f) => {
            p.text(pos2(x, r.center().y - 1.0), Align2::LEFT_BOTTOM, title, theme::semibold(13.0), ink);
            let f = crate::mainwin::truncate(p, f, theme::ui(12.0), r.max.x - 11.0 - x);
            p.text(pos2(x, r.center().y + 1.0), Align2::LEFT_TOP, f, theme::ui(12.0), uploadui::faded(sx.text_secondary, enabled));
        }
        None => {
            p.text(pos2(x, r.center().y), Align2::LEFT_CENTER, title, theme::semibold(13.0), ink);
        }
    }
    resp
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("lx-fileexist-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn unique_names_count_on_as_sharex_does() {
        let dir = temp("unique");
        let a = dir.join("shot.png");
        assert_eq!(unique_file_path(&a), a, "free: as it is");
        std::fs::write(&a, b"x").unwrap();
        assert_eq!(unique_file_path(&a), dir.join("shot (2).png"));
        let b = dir.join("shot (7).png");
        std::fs::write(&b, b"x").unwrap();
        assert_eq!(unique_file_path(&b), dir.join("shot (8).png"), "an existing (n) continues");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_task_setting_decides_without_asking() {
        let dir = temp("action");
        let a = dir.join("a.txt");
        std::fs::write(&a, b"x").unwrap();
        assert_eq!(handle_exists(a.clone(), "Overwrite"), Some(a.clone()));
        assert_eq!(handle_exists(a.clone(), "UniqueName"), Some(dir.join("a (2).txt")));
        assert_eq!(handle_exists(a.clone(), "Cancel"), None);
        assert_eq!(handle_exists(dir.join("free.txt"), "Cancel"), Some(dir.join("free.txt")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_window_offers_a_new_name_unless_it_is_the_same() {
        let mut w = FileExistWin::new(PathBuf::from(r"C:\shots\Code_01.png"));
        assert!(!w.new_name_allowed(), "the same name");
        assert_eq!(w.enter(), Some(Some(PathBuf::from(r"C:\shots\Code_01.png"))), "Enter with the same name overwrites");
        w.new_name = "CODE_01".into();
        assert!(!w.new_name_allowed(), "compared without case");
        w.new_name = "Build".into();
        assert_eq!(w.new_file_name(), "Build.png");
        assert_eq!(w.enter(), Some(Some(PathBuf::from(r"C:\shots\Build.png"))));
        w.new_name.clear();
        assert_eq!(w.enter(), None);
    }
}
