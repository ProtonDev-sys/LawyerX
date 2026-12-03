//! ShareX's DestinationSettingsWindow (ShareX.UploadersLib/Presentation/DestinationSettings): the
//! navigation of ShareX's four destination categories with search, and each category's pages.
//! LawyerX uploads through custom uploaders only (ShareX's built-in services are not part of it),
//! so each category has one page: the custom uploader that kind of upload goes to, chosen from
//! the uploaders that can take it, and the way to Custom uploader settings. Spec section 2.

use crate::customuploaders::{self, Type};
use crate::settings::Settings;
use crate::settingsui::{NavItem, SettingsUi};
use crate::sx::Sx;

pub const SIZE: (f32, f32) = (1100.0, 760.0);
pub const MIN: (f32, f32) = (880.0, 620.0);

/// (category id, title, icon, its page id, the uploads it is for).
type Category = (&'static str, &'static str, &'static str, &'static str, Type);

/// DSVM:41-75's categories, each with LawyerX's one destination.
pub const CATEGORIES: [Category; 4] = [
    ("image-uploaders", "Image uploaders", "image", "custom-image", Type::Image),
    ("text-uploaders", "Text uploaders", "file-text", "custom-text", Type::Text),
    ("file-uploaders", "File uploaders", "file-upload", "custom-file", Type::File),
    ("url-shorteners", "URL shorteners", "short-link", "custom-shortener", Type::Shortener),
];

pub struct DestSettingsWin {
    ui: SettingsUi,
    pub close: bool,
    /// "Custom uploader settings..." was clicked.
    pub open_custom: bool,
}

impl Default for DestSettingsWin {
    fn default() -> Self {
        // The first page of the first category is selected (DSVM:107).
        Self { ui: SettingsUi::new(CATEGORIES[0].3), close: false, open_custom: false }
    }
}

pub fn nav() -> Vec<NavItem> {
    CATEGORIES.iter().map(|(id, title, icon, page, _)| NavItem::new(id, *title, icon).with(vec![NavItem::new(page, "Custom uploader", "")])).collect()
}

/// The uploaders a kind of upload can go to: those marked for it, else all of them (an uploader
/// imported without types still works).
pub fn candidates(s: &Settings, t: Type) -> Vec<usize> {
    let marked: Vec<usize> = (0..s.destinations.len()).filter(|&i| customuploaders::has_type(&s.destinations[i], t)).collect();
    if marked.is_empty() { (0..s.destinations.len()).collect() } else { marked }
}

impl DestSettingsWin {
    /// Returns true when a choice changed (the settings are to be saved).
    pub fn show(&mut self, ui: &mut egui::Ui, s: &mut Settings, dark: bool) -> bool {
        let sx = Sx::of(dark);
        // A category selects its first page (DSVM:84-87).
        if let Some(c) = CATEGORIES.iter().find(|c| c.0 == self.ui.selected) {
            self.ui.selected = c.3;
        }
        let mut changed = false;
        let mut open = false;
        let had_popup = self.ui.popup_open();
        self.ui.show(ui, &sx, &nav(), |id, p| {
            let Some(&(_, _, _, _, t)) = CATEGORIES.iter().find(|c| c.3 == id) else { return };
            p.card("Settings", |p| {
                let mut list = candidates(s, t);
                // The uploader these uploads go to now is always listed (it may be the image
                // uploader they fall back to).
                if let Some(cur) = customuploaders::selected_name(s, t).and_then(|n| s.destinations.iter().position(|d| d.name == n)) {
                    if !list.contains(&cur) {
                        list.insert(0, cur);
                    }
                }
                if list.is_empty() {
                    p.hint("There are no custom uploaders yet. Add one in Custom uploader settings, or import a ShareX .sxcu file there.");
                } else {
                    let names: Vec<String> = list.iter().map(|&i| customuploaders::title_of(&s.destinations[i])).collect();
                    let opts: Vec<&str> = names.iter().map(String::as_str).collect();
                    let mut sel = customuploaders::selected_name(s, t).and_then(|n| list.iter().position(|&i| s.destinations[i].name == n)).unwrap_or(usize::MAX);
                    let label = format!("{}:", t.label());
                    if p.row(&label, None, |p| p.combo(("dest-custom", id), &mut sel, &opts, &[])).unwrap_or(false) {
                        let name = s.destinations[list[sel]].name.clone();
                        customuploaders::set_selected(s, t, Some(name));
                        changed = true;
                    }
                }
                if p.button("Custom uploader settings...") {
                    open = true;
                }
            });
        });
        if open {
            self.open_custom = true;
        }
        if !had_popup && ui.input(|i| i.key_pressed(egui::Key::Escape)) && !ui.ctx().text_edit_focused() {
            self.close = true;
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lx_core::upload::Destination;

    #[test]
    fn each_category_has_the_custom_uploader_page() {
        let n = nav();
        assert_eq!(n.iter().map(|c| c.title.as_str()).collect::<Vec<_>>(), ["Image uploaders", "Text uploaders", "File uploaders", "URL shorteners"]);
        assert!(n.iter().all(|c| c.children.len() == 1));
    }

    #[test]
    fn candidates_are_the_uploaders_marked_for_the_kind() {
        let mut s = Settings::default();
        let d = |n: &str, t: &[&str]| Destination { name: n.into(), destination_types: t.iter().map(|x| x.to_string()).collect(), ..Default::default() };
        s.destinations = vec![d("A", &["ImageUploader"]), d("B", &["TextUploader", "FileUploader"])];
        assert_eq!(candidates(&s, Type::Image), vec![0]);
        assert_eq!(candidates(&s, Type::File), vec![1]);
        assert_eq!(candidates(&s, Type::Shortener), vec![0, 1], "none marked: all of them");
        assert!(candidates(&Settings::default(), Type::Image).is_empty());
    }
}
