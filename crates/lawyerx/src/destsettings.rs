//! ShareX's DestinationSettingsWindow (ShareX.UploadersLib/Presentation/DestinationSettings): the
//! settings of ShareX's built-in upload services, in four categories, with the navigation and
//! search of the other settings windows. LawyerX cannot upload to any of them yet, so each page
//! shows its title and a greyed Settings card. Spec section 2.

use crate::settings::Settings;
use crate::settingsui::{NavItem, SettingsUi};
use crate::sx::Sx;

pub const SIZE: (f32, f32) = (1100.0, 760.0);
pub const MIN: (f32, f32) = (880.0, 620.0);

/// DSVM:41-75: (category id, title, icon, pages as (id, title)).
pub const CATEGORIES: [(&str, &str, &str, &[(&str, &str)]); 4] = [
    ("image-uploaders", "Image uploaders", "image", &[("imgur", "Imgur"), ("imageshack", "ImageShack"), ("flickr", "Flickr"), ("photobucket", "Photobucket"), ("chevereto", "Chevereto"), ("vgyme", "vgy.me")]),
    ("text-uploaders", "Text uploaders", "file-text", &[("pastebin", "Pastebin"), ("paste-ee", "Paste.ee"), ("gist", "GitHub Gist"), ("upaste", "uPaste"), ("hastebin", "Hastebin"), ("one-time-secret", "OneTimeSecret"), ("pastie", "Pastie"), ("privatebin", "PrivateBin")]),
    (
        "file-uploaders",
        "File uploaders",
        "file-upload",
        &[
            ("ftp", "FTP / FTPS / SFTP"),
            ("dropbox", "Dropbox"),
            ("onedrive", "OneDrive"),
            ("google-drive", "Google Drive"),
            ("puush", "puush"),
            ("box", "Box"),
            ("mega", "MEGA"),
            ("amazon-s3", "Amazon S3"),
            ("google-cloud-storage", "Google Cloud Storage"),
            ("azure-storage", "Azure Storage"),
            ("backblaze-b2", "Backblaze B2"),
            ("owncloud", "ownCloud / Nextcloud"),
            ("immich", "Immich"),
            ("mediafire", "MediaFire"),
            ("pushbullet", "Pushbullet"),
            ("sendspace", "SendSpace"),
            ("hostr", "Hostr"),
            ("lambda", "Lambda"),
            ("img-fish", "img.fish"),
            ("lobfile", "LobFile"),
            ("pomf", "Pomf"),
            ("seafile", "Seafile"),
            ("sul", "s-ul"),
            ("streamable", "Streamable"),
            ("plik", "Plik"),
            ("youtube", "YouTube"),
            ("shared-folder", "Shared folder"),
            ("email", "Email"),
        ],
    ),
    ("url-shorteners", "URL shorteners", "short-link", &[("bitly", "bit.ly"), ("yourls", "YOURLS"), ("polr", "Polr"), ("firebase", "Firebase Dynamic Links"), ("kutt", "Kutt"), ("zero-width", "Zero Width Shortener")]),
];

pub struct DestSettingsWin {
    ui: SettingsUi,
    pub close: bool,
}

impl Default for DestSettingsWin {
    fn default() -> Self {
        // The first page of the first category is selected (DSVM:107).
        Self { ui: SettingsUi::new("imgur"), close: false }
    }
}

pub fn nav() -> Vec<NavItem> {
    CATEGORIES.iter().map(|(id, title, icon, pages)| NavItem::new(id, *title, icon).with(pages.iter().map(|(pid, pt)| NavItem::new(pid, *pt, "")).collect())).collect()
}

/// Every page.
#[cfg(test)]
pub fn page_count() -> usize {
    CATEGORIES.iter().map(|c| c.3.len()).sum()
}

impl DestSettingsWin {
    pub fn show(&mut self, ui: &mut egui::Ui, _s: &mut Settings, dark: bool) {
        let sx = Sx::of(dark);
        // A category selects its first page (DSVM:84-87).
        if let Some((_, _, _, pages)) = CATEGORIES.iter().find(|c| c.0 == self.ui.selected) {
            self.ui.selected = pages[0].0;
        }
        self.ui.show(ui, &sx, &nav(), |_, p| {
            p.card_enabled(false, "Settings", |p| {
                p.hint("Not in LawyerX yet: LawyerX uploads through custom uploaders for now.");
            });
        });
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) && !ui.ctx().text_edit_focused() {
            self.close = true;
        }
    }

    #[cfg(test)]
    pub fn select(&mut self, page: &'static str) {
        self.ui.selected = page;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sharex_service_page_is_listed() {
        assert_eq!(page_count(), 6 + 8 + 28 + 6);
        let n = nav();
        assert_eq!(n.len(), 4);
        assert!(n.iter().all(|c| !c.children.is_empty()));
    }
}
