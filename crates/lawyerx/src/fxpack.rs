//! ShareX's Package image effect window (ShareX.ImageEffectsLib/Presentation/
//! ImageEffectPackagerWindow.axaml.cs): the assets folder and the package file, overwrite,
//! and Create package (an `.sxie` zip of the preset and its images). Spec §7.

use crate::fxui::{self, CONTROL_H, PANEL_PAD};
use crate::fxwin::{FxDialog, FxRequest};
use crate::sx::Sx;
use egui::{pos2, vec2, Id, Key, Rect, Ui};
use std::path::{Path, PathBuf};

/// 680 wide, the height of its contents (SizeToContent).
pub const SIZE: (f32, f32) = (680.0, 16.0 + PANEL_PAD * 2.0 + 20.0 + 10.0 + CONTROL_H + 10.0 + CONTROL_H + 10.0 + 30.0 + 12.0 + 17.0 + 12.0 + CONTROL_H + 16.0);

pub struct Packager {
    json: String,
    effects_folder: PathBuf,
    pub assets: String,
    pub file: String,
    overwrite: bool,
    pub status: String,
    pub requests: Vec<FxRequest>,
}

impl Packager {
    /// The defaults: `<effects folder>\<name>` and `<effects folder>\<name>.sxie`.
    pub fn new(json: String, name: &str, effects_folder: PathBuf) -> Self {
        let assets = effects_folder.join(name).to_string_lossy().into_owned();
        let file = effects_folder.join(format!("{name}.sxie")).to_string_lossy().into_owned();
        Packager { json, effects_folder, assets, file, overwrite: false, status: String::new(), requests: Vec::new() }
    }

    /// The suggested file name for the save dialog.
    pub fn file_name(&self) -> String {
        Path::new(&self.file).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
    }

    /// OnPackageClick.
    fn create(&mut self) {
        let assets = self.assets.trim().to_string();
        let output = self.file.trim().to_string();
        let folder = self.effects_folder.to_string_lossy().trim_end_matches('\\').to_string();
        if !assets.is_empty() && !assets.to_lowercase().starts_with(&format!("{}\\", folder.to_lowercase())) {
            self.status = "The assets folder must be inside the ShareX image effects folder.".into();
            return;
        }
        if output.is_empty() {
            self.status = "Choose a package file path.".into();
            return;
        }
        if Path::new(&output).exists() && !self.overwrite {
            self.status = "A package already exists at this path. Enable overwrite to replace it.".into();
            return;
        }
        let assets_path = (!assets.is_empty()).then(|| PathBuf::from(&assets));
        match lx_core::effects::package::package(Path::new(&output), &self.json, assets_path.as_deref()) {
            Ok(p) => {
                if p.exists() {
                    self.requests.push(FxRequest::ShowFile(p));
                    self.status = "Package created successfully.".into();
                }
            }
            Err(e) => self.status = e.to_string(),
        }
    }

    pub fn show(&mut self, ui: &mut Ui, dark: bool) {
        let sx = Sx::of(dark);
        let full = ui.max_rect();
        let p = ui.painter().clone();
        p.rect_filled(full, 0.0, sx.bg_main);
        let c = full.shrink(16.0);
        let panel_h = PANEL_PAD * 2.0 + 20.0 + 10.0 + CONTROL_H + 10.0 + CONTROL_H + 10.0 + 30.0;
        let panel = Rect::from_min_size(c.min, vec2(c.width(), panel_h));
        fxui::panel(&p, panel, &sx);
        let inner = panel.shrink(PANEL_PAD);
        let mut y = inner.min.y;
        fxui::heading(&p, inner.min.x, y + 10.0, "Package preset", &sx);
        y += 20.0 + 10.0;
        let browse_w = fxui::button_w(&p, None, "Browse...");
        for (k, label) in ["Assets folder", "Package file"].iter().enumerate() {
            fxui::row_label(&p, inner.min.x, y + CONTROL_H / 2.0, label, &sx);
            let tr = Rect::from_min_max(pos2(inner.min.x + 110.0 + 8.0, y), pos2(inner.max.x - browse_w - 8.0, y + CONTROL_H));
            let value = if k == 0 { &mut self.assets } else { &mut self.file };
            fxui::text_box(ui, &sx, tr, Id::NULL.with(("fx-pack-text", k)), value, "", true);
            let br = Rect::from_min_size(pos2(inner.max.x - browse_w, y), vec2(browse_w, CONTROL_H));
            if fxui::button(ui, &sx, br, Id::NULL.with(("fx-pack-browse", k)), None, "Browse...", true).clicked() {
                self.requests.push(if k == 0 { FxRequest::PickAssetsFolder } else { FxRequest::PickPackageFile });
            }
            y += CONTROL_H + 10.0;
        }
        p.text(pos2(inner.min.x, y + 15.0), egui::Align2::LEFT_CENTER, "Overwrite an existing package", fxui::font(), sx.text);
        fxui::toggle(ui, &sx, Rect::from_min_size(pos2(inner.max.x - 40.0, y), vec2(40.0, 30.0)), Id::NULL.with("fx-pack-overwrite"), &mut self.overwrite);
        // The status text (wrapped, in the error colour).
        let status_y = panel.max.y + 12.0;
        if !self.status.is_empty() {
            let g = p.layout(self.status.clone(), fxui::font(), sx.error, c.width());
            p.galley(pos2(c.min.x, status_y), g, sx.error);
        }
        let by = c.max.y - CONTROL_H;
        let ow = fxui::button_w(&p, None, "Open effects folder");
        if fxui::button(ui, &sx, Rect::from_min_size(pos2(c.min.x, by), vec2(ow, CONTROL_H)), Id::NULL.with("fx-pack-open"), None, "Open effects folder", true).clicked() {
            self.requests.push(FxRequest::OpenFolder(self.effects_folder.clone()));
        }
        let cw = fxui::button_w(&p, None, "Close");
        let close_r = Rect::from_min_size(pos2(c.max.x - cw, by), vec2(cw, CONTROL_H));
        let pw = fxui::button_w(&p, None, "Create package");
        let create_r = Rect::from_min_size(pos2(close_r.min.x - 8.0 - pw, by), vec2(pw, CONTROL_H));
        if fxui::button(ui, &sx, create_r, Id::NULL.with("fx-pack-create"), None, "Create package", true).clicked() {
            self.create();
        }
        let esc = ui.input(|i| i.key_pressed(Key::Escape));
        if fxui::button(ui, &sx, close_r, Id::NULL.with("fx-pack-close"), None, "Close", true).clicked() || esc {
            self.requests.push(FxRequest::Close(FxDialog::Packager));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checks_before_packaging() {
        let dir = std::env::temp_dir().join(format!("lx-fx-pack-{}", std::process::id()));
        let fx = dir.join("ImageEffects");
        std::fs::create_dir_all(fx.join("Neon")).unwrap();
        std::fs::write(fx.join("Neon").join("glow.png"), [137, 80, 78, 71]).unwrap();
        let mut p = Packager::new("{\"Name\":\"Neon\",\"Effects\":[]}".into(), "Neon", fx.clone());
        p.assets = dir.join("elsewhere").to_string_lossy().into_owned();
        p.create();
        assert_eq!(p.status, "The assets folder must be inside the ShareX image effects folder.");
        p.assets = fx.join("Neon").to_string_lossy().into_owned();
        p.file = String::new();
        p.create();
        assert_eq!(p.status, "Choose a package file path.");
        p.file = fx.join("Neon.sxie").to_string_lossy().into_owned();
        p.create();
        assert_eq!(p.status, "Package created successfully.");
        p.create();
        assert_eq!(p.status, "A package already exists at this path. Enable overwrite to replace it.");
        // Extracting puts the images back under the effects folder and returns the config.
        let out = dir.join("extract");
        let json = lx_core::effects::package::extract(&fx.join("Neon.sxie"), &out).unwrap();
        assert_eq!(json.as_deref(), Some("{\"Name\":\"Neon\",\"Effects\":[]}"));
        assert!(out.join("Neon").join("glow.png").is_file());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
