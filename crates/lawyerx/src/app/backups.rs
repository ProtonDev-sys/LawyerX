//! Application settings > Settings > Export and import, as ApplicationSettingsViewModel's
//! ExportAsync, ImportAsync and ResetAsync: the file work runs on the store thread, and the
//! status line above the page says how it went.

use super::*;

/// Where a ShareX backup's files are put for the ShareX import to read.
fn sharex_scratch() -> std::path::PathBuf {
    std::env::temp_dir().join(format!("LawyerX-backup-import-{}", std::process::id()))
}

impl App {
    fn backup_status(&mut self, text: String, busy: bool) {
        self.dialogs.appwin.ui.status = Some((text, busy));
        self.dialogs.appwin.backup.busy = busy;
        self.redraw_dialogs();
    }

    /// OnExportClick: where to save it, then the backup.
    pub(super) fn export_backup(&mut self, settings: bool, history: bool) {
        let name = crate::backup::suggested_name();
        let filters = [("LawyerX backup (*.sxb)", "*.sxb"), ("All files (*.*)", "*.*")];
        let Some(path) = wins::save_file(self.owner_hwnd(), "Export LawyerX backup", &name, None, &filters, 0, "sxb") else { return };
        // SettingManager.SaveAllSettings first, so the backup has what is on screen.
        self.settings.sync_counter();
        if let Err(e) = self.settings.save() {
            log::error!("could not save settings: {e}");
        }
        let settings = if settings {
            match serde_json::to_vec_pretty(&self.settings) {
                Ok(v) => Some(v),
                Err(e) => {
                    self.backup_status(e.to_string(), false);
                    return;
                }
            }
        } else {
            None
        };
        self.backup_status("Exporting backup...".into(), true);
        self.service(Job::Backup { path, settings, history });
    }

    /// OnImportClick: which backup, then the import.
    pub(super) fn import_backup(&mut self) {
        let Some(path) = wins::pick_file(self.owner_hwnd(), "Import LawyerX backup", "LawyerX backup (*.sxb)", "*.sxb") else { return };
        if !path.is_file() {
            return;
        }
        self.backup_status("Importing backup...".into(), true);
        self.service(Job::Restore { path, scratch: sharex_scratch() });
    }

    /// ResetAsync's question.
    pub(super) fn ask_reset_settings(&mut self) {
        let ask = crate::boxes::Ask::Message { text: "Would you like to reset LawyerX settings?".into(), caption: "LawyerX - Confirmation".into(), buttons: crate::msgbox::Buttons::YesNo, icon: crate::msgbox::Icon::Warning };
        self.boxes.ask(ask, crate::boxes::Then::ResetSettings);
    }

    /// SettingManager.ResetSettings: the application, uploader and hotkey settings go back to
    /// their defaults (the history stays).
    pub(super) fn reset_settings(&mut self) {
        self.settings = crate::settings::Settings::default();
        self.settings_replaced();
        self.backup_status("Settings reset.".into(), false);
    }

    pub(super) fn backed_up(&mut self, path: std::path::PathBuf, error: Option<String>) {
        let text = match error {
            None => format!("Backup exported to {}", path.display()),
            Some(e) => {
                log::error!("backup export failed: {e}");
                // SettingManager_ExportBackupError, shown as ShareX does.
                self.boxes.ask(crate::boxes::Ask::message(format!("Error while exporting backup:\n{e}"), "LawyerX - Error", crate::msgbox::Icon::Error), crate::boxes::Then::Nothing);
                "Backup export failed.".into()
            }
        };
        self.backup_status(text, false);
    }

    pub(super) fn restored(&mut self, path: std::path::PathBuf, result: Result<crate::backup::Contents, String>) {
        let c = match result {
            Ok(c) => c,
            Err(e) => {
                log::error!("backup import failed: {e}");
                self.boxes.ask(crate::boxes::Ask::message(format!("Error while importing backup:\n{e}"), "LawyerX - Error", crate::msgbox::Icon::Error), crate::boxes::Then::Nothing);
                self.backup_status("Backup import failed.".into(), false);
                return;
            }
        };
        if let Some(text) = &c.settings {
            match crate::settings::Settings::parse(text) {
                Ok(s) => self.settings = s,
                Err(e) => {
                    self.boxes.ask(crate::boxes::Ask::message(format!("Error while importing backup:\n{e}"), "LawyerX - Error", crate::msgbox::Icon::Error), crate::boxes::Then::Nothing);
                    self.backup_status("Backup import failed.".into(), false);
                    return;
                }
            }
        } else if let Some(dir) = &c.sharex {
            // A ShareX backup: everything it has that LawyerX can use (its history was listed
            // by the store thread already).
            let mut found = crate::sharex::load(dir);
            found.hotkeys.iter_mut().for_each(|h| h.selected = h.usable());
            found.settings.iter_mut().for_each(|x| x.selected = true);
            found.uploaders.iter_mut().for_each(|x| x.selected = true);
            crate::sharex::apply(&found, &mut self.settings);
            let _ = std::fs::remove_dir_all(dir);
        }
        if c.settings.is_some() || c.sharex.is_some() {
            self.settings_replaced();
        }
        self.backup_status(format!("Backup imported from {}", path.display()), false);
    }

    /// After the settings were replaced as a whole (import, reset): everything that follows
    /// them is set up again.
    fn settings_replaced(&mut self) {
        self.settings.load_counter();
        self.forget_rows();
        self.close_row_task_settings();
        self.settings_changed();
        self.register_hotkeys();
        self.apply_theme(None);
        self.sync_icon_pack();
        if let Some(h) = &self.mouse_hl {
            h.update(self.mouse_hl_options());
        }
    }
}
