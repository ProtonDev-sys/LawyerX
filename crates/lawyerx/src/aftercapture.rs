//! ShareX's After capture window (ShareX/Presentation/AfterCapture/AfterCaptureWindow):
//! shown for a capture when its task has "Show After capture window". Pick what goes on the
//! clipboard (a goal), see the steps it needs, add extras, choose the upload destination,
//! name the file, then Continue, Copy image or Cancel. Spec: docs/port/capture-windows-spec.md
//! section 3.

use crate::sx::Sx;
use crate::tasksettings::{AFTER_CAPTURE, AFTER_CAPTURE_DONE, AFTER_CAPTURE_INFO, AFTER_UPLOAD, AFTER_UPLOAD_INFO};
use crate::theme;
use egui::{pos2, vec2, Align2, Color32, CornerRadius, Key, Rect as ERect, Sense, Stroke, StrokeKind, TextureId};

/// AfterCaptureGoal (the names are ShareX's).
#[allow(clippy::enum_variant_names)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Goal {
    CopyImage,
    CopyFile,
    CopyFilePath,
    CopyFolderPath,
    CopyUrl,
}

impl Goal {
    const ALL: [Goal; 5] = [Goal::CopyImage, Goal::CopyFile, Goal::CopyFilePath, Goal::CopyFolderPath, Goal::CopyUrl];

    fn label(self) -> (&'static str, &'static str) {
        match self {
            Goal::CopyImage => ("Copy image", "Puts the picture on the clipboard."),
            Goal::CopyFile => ("Copy file", "Puts the saved file on the clipboard."),
            Goal::CopyFilePath => ("Copy file path", "Copies the path of the saved file."),
            Goal::CopyFolderPath => ("Copy folder path", "Copies the folder of the saved file."),
            Goal::CopyUrl => ("Copy URL", "Uploads it, then copies the link."),
        }
    }

    fn file_goal(self) -> bool {
        matches!(self, Goal::CopyFile | Goal::CopyFilePath | Goal::CopyFolderPath)
    }
}

/// AFG:62-81: which goals show.
pub fn available(image: bool, can_upload: bool) -> Vec<Goal> {
    Goal::ALL.into_iter().filter(|g| match g {
        Goal::CopyImage => image,
        Goal::CopyUrl => can_upload,
        _ => true,
    }).collect()
}

/// AFG:84-97: the first match on the saved after capture tasks.
pub fn initial(flags: &[String], goals: &[Goal]) -> Option<Goal> {
    let has = |f: &str| flags.iter().any(|x| x == f);
    let g = if has("UploadImageToHost") {
        Goal::CopyUrl
    } else if has("CopyFileToClipboard") {
        Goal::CopyFile
    } else if has("CopyFilePathToClipboard") {
        Goal::CopyFilePath
    } else if has("CopyFolderPathToClipboard") {
        Goal::CopyFolderPath
    } else if has("CopyImageToClipboard") {
        Goal::CopyImage
    } else {
        return None;
    };
    goals.contains(&g).then_some(g)
}

/// AFG:103-133: the steps a goal needs.
pub fn required(goal: Option<Goal>, recording: bool) -> Vec<&'static str> {
    let mut out = Vec::new();
    let Some(g) = goal else { return out };
    if g.file_goal() && !recording {
        out.push("SaveImageToFile");
    }
    match g {
        Goal::CopyImage => out.push("CopyImageToClipboard"),
        Goal::CopyFile => out.push("CopyFileToClipboard"),
        Goal::CopyFilePath => out.push("CopyFilePathToClipboard"),
        Goal::CopyFolderPath => out.push("CopyFolderPathToClipboard"),
        Goal::CopyUrl => out.extend(["UploadImageToHost", "CopyURLToClipboard"]),
    }
    out
}

const GOAL_TASKS: [&str; 5] = ["CopyImageToClipboard", "CopyFileToClipboard", "CopyFilePathToClipboard", "CopyFolderPathToClipboard", "UploadImageToHost"];

/// AFW.cs:169-184: the extras, in enum order.
pub fn extras() -> Vec<&'static str> {
    AFTER_CAPTURE.iter().copied().filter(|f| !matches!(*f, "ShowQuickTaskMenu" | "ShowAfterCaptureWindow") && !GOAL_TASKS.contains(f)).collect()
}

/// AFG:136-157: whether an extra is offered for the goal.
pub fn offered(extra: &str, goal: Option<Goal>, recording: bool) -> bool {
    let file_goal = goal.is_some_and(|g| g.file_goal());
    match extra {
        "BeautifyImage" | "AddImageEffects" | "AnnotateImage" | "OpenInPhotoEditor" | "PinToScreen" | "SendImageToPrinter" | "SaveImageToFileWithDialog" | "SaveThumbnailImageToFile" => !recording,
        "SaveImageToFile" => !recording && !file_goal,
        "ShowBeforeUploadWindow" => goal == Some(Goal::CopyUrl),
        "DeleteFile" => !file_goal,
        _ => true,
    }
}

/// AFG:160-187: the after capture and after upload tasks to run.
pub fn resolve(goal: Option<Goal>, recording: bool, checked: &[&str], upload_checked: &[&str], copy_url_saved: bool) -> (Vec<String>, Vec<String>) {
    let req = required(goal, recording);
    let mut capture: Vec<String> = AFTER_CAPTURE
        .iter()
        .filter(|f| req.contains(f) || (checked.contains(f) && offered(f, goal, recording) && extras().contains(f)))
        .map(|f| f.to_string())
        .collect();
    capture.dedup();
    let copy_url = req.contains(&"CopyURLToClipboard") || copy_url_saved;
    let upload: Vec<String> = AFTER_UPLOAD
        .iter()
        .filter(|f| (**f == "CopyURLToClipboard" && copy_url) || (goal == Some(Goal::CopyUrl) && upload_checked.contains(f)))
        .map(|f| f.to_string())
        .collect();
    (capture, upload)
}

fn label_of(flag: &str) -> &'static str {
    AFTER_CAPTURE_INFO.iter().chain(AFTER_UPLOAD_INFO.iter()).find(|i| i.0 == flag).map(|i| i.1).unwrap_or("")
}

#[derive(Clone, Debug, PartialEq)]
pub enum AfterResult {
    /// Continue: these tasks, this destination (for Copy URL) and file name.
    Continue { capture: Vec<String>, upload: Vec<String>, destination: Option<String>, name: String },
    /// Copy image only.
    CopyImage,
    Cancel,
}

pub struct AfterWin {
    pub result: Option<AfterResult>,
    goals: Vec<Goal>,
    goal: Option<Goal>,
    recording: bool,
    checked: Vec<&'static str>,
    upload_checked: Vec<&'static str>,
    copy_url_saved: bool,
    destinations: Vec<String>,
    destination: Option<usize>,
    pub name: String,
    focus_name: bool,
    /// The preview's size in pixels and its texture (made on the first frame).
    pub size: (u32, u32),
    pub tex: Option<TextureId>,
    pub bitmap: Option<std::sync::Arc<lx_core::Bitmap>>,
    /// The preview was clicked: show the image in the image viewer (ACW.cs:296-301).
    pub show_image: bool,
}

impl AfterWin {
    /// `flags`/`upload_flags`: the task's saved jobs; `destinations`: configured uploaders.
    pub fn new(bitmap: Option<std::sync::Arc<lx_core::Bitmap>>, recording: bool, flags: Vec<String>, upload_flags: Vec<String>, destinations: Vec<String>, current: Option<&str>, name: String) -> Self {
        let goals = available(bitmap.is_some(), !destinations.is_empty());
        let goal = initial(&flags, &goals);
        let checked = extras().into_iter().filter(|e| flags.iter().any(|f| f == e)).collect();
        let upload_checked = AFTER_UPLOAD.iter().copied().filter(|f| *f != "CopyURLToClipboard" && upload_flags.iter().any(|x| x == f)).collect();
        // The current uploader, else the first one (Copy URL never goes nowhere).
        let destination = current.and_then(|c| destinations.iter().position(|d| d == c)).or((!destinations.is_empty()).then_some(0));
        let size = bitmap.as_ref().map(|b| (b.width(), b.height())).unwrap_or((0, 0));
        Self { result: None, goals, goal, recording, checked, upload_checked, copy_url_saved: upload_flags.iter().any(|f| f == "CopyURLToClipboard"), destinations, destination, name, focus_name: true, size, tex: None, bitmap, show_image: false }
    }

    fn finish(&mut self) {
        let (capture, upload) = resolve(self.goal, self.recording, &self.checked, &self.upload_checked, self.copy_url_saved);
        let destination = (self.goal == Some(Goal::CopyUrl)).then(|| self.destination.and_then(|i| self.destinations.get(i).cloned())).flatten();
        self.result = Some(AfterResult::Continue { capture, upload, destination, name: self.name.trim().to_string() });
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, dark: bool) {
        let sx = Sx::of(dark);
        let full = ui.max_rect();
        let p = ui.painter().clone();
        p.rect_filled(full, 0.0, sx.bg_main);
        // Header.
        let header = ERect::from_min_size(full.min, vec2(full.width(), 12.0 + 40.0 + 12.0));
        p.rect_filled(header, 0.0, sx.bg_toolbar);
        let badge = ERect::from_min_size(pos2(header.min.x + 18.0, header.min.y + 12.0), vec2(40.0, 40.0));
        p.rect_filled(badge, CornerRadius::same(6), sx.bg_panel);
        crate::icons::modern(&p, "image", badge, 20.0, sx.accent_icon);
        p.text(pos2(badge.max.x + 10.0, badge.center().y - 10.0), Align2::LEFT_CENTER, "After capture", theme::semibold(19.0), sx.accent_text);
        p.text(pos2(badge.max.x + 10.0, badge.center().y + 12.0), Align2::LEFT_CENTER, "Review the captured content and choose what happens next.", theme::semibold(13.0), sx.text_secondary);

        let body = ERect::from_min_max(pos2(full.min.x + 18.0, header.max.y + 14.0), full.max - vec2(18.0, 18.0));
        let left = ERect::from_min_size(body.min, vec2(390.0, body.height()));
        let right = ERect::from_min_max(pos2(left.max.x + 14.0, body.min.y), body.max);
        let buttons_h = 40.0;
        let name_h = 20.0 + 4.0 + 32.0;
        let card = ERect::from_min_max(left.min, pos2(left.max.x, left.max.y - buttons_h - 10.0 - name_h - 10.0));
        p.rect_filled(card, CornerRadius::same(6), sx.bg_panel);
        p.rect_stroke(card, CornerRadius::same(6), Stroke::new(1.0, sx.border), StrokeKind::Inside);
        let mut c = ui.new_child(egui::UiBuilder::new().max_rect(card.shrink(4.0)));
        c.set_clip_rect(card.shrink(1.0));
        egui::ScrollArea::vertical().id_salt("ac-left").auto_shrink([false, false]).show(&mut c, |ui| {
            let w = ui.available_width() - 16.0;
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.add_space(8.0);
                ui.vertical(|ui| {
                    ui.set_width(w);
                    ui.spacing_mut().item_spacing.y = 2.0;
                    let title = |ui: &mut egui::Ui, t: &str| {
                        ui.label(egui::RichText::new(t).font(theme::semibold(13.0)).color(sx.accent_text));
                    };
                    let caption = |ui: &mut egui::Ui, t: &str| {
                        ui.add(egui::Label::new(egui::RichText::new(t).font(theme::ui(13.0)).color(sx.text_secondary)).wrap());
                    };
                    title(ui, "What do you want on the clipboard?");
                    caption(ui, "Required steps follow from your goal. Add any extras you want.");
                    ui.add_space(10.0);
                    // Goals.
                    for g in self.goals.clone() {
                        let (label, desc) = g.label();
                        let (r, resp) = ui.allocate_exact_size(vec2(w, 44.0), Sense::click());
                        let on = self.goal == Some(g);
                        let dot = pos2(r.min.x + 7.0 + 10.0, r.min.y + 13.0);
                        if on {
                            ui.painter().circle_filled(dot, 10.0, sx.accent);
                            ui.painter().circle_filled(dot, 4.0, sx.on_accent);
                        } else {
                            ui.painter().circle_stroke(dot, 9.5, Stroke::new(1.0, if resp.hovered() { sx.accent_border } else { sx.text_secondary }));
                        }
                        ui.painter().text(pos2(dot.x + 18.0, r.min.y + 13.0), Align2::LEFT_CENTER, label, theme::semibold(13.0), sx.text);
                        ui.painter().text(pos2(dot.x + 18.0, r.min.y + 31.0), Align2::LEFT_CENTER, desc, theme::ui(13.0), sx.text_secondary);
                        if resp.clicked() {
                            self.goal = Some(g);
                        }
                    }
                    let req = required(self.goal, self.recording);
                    if !req.is_empty() {
                        ui.add_space(10.0);
                        title(ui, "Required for this goal");
                        for f in &req {
                            let mut on = true;
                            crate::settingsui::check_box_response(ui, &sx, label_of(f), &mut on, false);
                        }
                    }
                    if self.goal == Some(Goal::CopyUrl) {
                        ui.add_space(10.0);
                        title(ui, "Destinations");
                        ui.add_space(2.0);
                        let shown = self.destination.and_then(|i| self.destinations.get(i)).map(|d| format!("Custom [{d}]")).unwrap_or_default();
                        egui::ComboBox::from_id_salt("ac-dest").width(w).selected_text(shown).show_ui(ui, |ui| {
                            for (i, d) in self.destinations.iter().enumerate() {
                                ui.selectable_value(&mut self.destination, Some(i), format!("Custom [{d}]"));
                            }
                        });
                    }
                    ui.add_space(10.0);
                    title(ui, "Also");
                    for e in extras() {
                        if !offered(e, self.goal, self.recording) {
                            continue;
                        }
                        let live = AFTER_CAPTURE_DONE.contains(&e);
                        let mut on = self.checked.contains(&e) && live;
                        let resp = crate::settingsui::check_box_response(ui, &sx, label_of(e), &mut on, live);
                        if !live {
                            resp.on_hover_text("Not in LawyerX yet");
                        } else if resp.clicked() {
                            if on {
                                self.checked.push(e);
                            } else {
                                self.checked.retain(|x| *x != e);
                            }
                        }
                    }
                    if self.goal == Some(Goal::CopyUrl) {
                        ui.add_space(10.0);
                        title(ui, "After upload");
                        for f in AFTER_UPLOAD.iter().copied().filter(|f| *f != "CopyURLToClipboard") {
                            let live = crate::tasksettings::AFTER_UPLOAD_DONE.contains(&f);
                            let mut on = self.upload_checked.contains(&f) && live;
                            let resp = crate::settingsui::check_box_response(ui, &sx, label_of(f), &mut on, live);
                            if !live {
                                resp.on_hover_text("Not in LawyerX yet");
                            } else if resp.clicked() {
                                if on {
                                    self.upload_checked.push(f);
                                } else {
                                    self.upload_checked.retain(|x| *x != f);
                                }
                            }
                        }
                    }
                    ui.add_space(8.0);
                });
            });
        });

        // File name.
        let ny = card.max.y + 10.0;
        p.text(pos2(left.min.x, ny + 10.0), Align2::LEFT_CENTER, "File name", theme::semibold(13.0), sx.text);
        let nr = ERect::from_min_size(pos2(left.min.x, ny + 24.0), vec2(left.width(), 32.0));
        let mut nc = ui.new_child(egui::UiBuilder::new().max_rect(nr));
        let resp = crate::settingsui::text_box_response(&mut nc, &sx, &mut self.name, nr.width(), true);
        if std::mem::take(&mut self.focus_name) {
            resp.request_focus();
            if let Some(mut st) = egui::TextEdit::load_state(ui.ctx(), resp.id) {
                st.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(self.name.chars().count()))));
                st.store(ui.ctx(), resp.id);
            }
        }
        // Buttons: Copy image, then Continue and Cancel on the right.
        let by = left.max.y - buttons_h;
        let copy = ERect::from_min_size(pos2(left.min.x, by + 4.0), vec2(32.0, 32.0));
        let copy_ok = self.bitmap.is_some();
        let cr = ui.interact(copy, ui.scope_id().with("ac-copy"), if copy_ok { Sense::click() } else { Sense::hover() });
        let a = if copy_ok { 1.0 } else { 0.35 };
        p.rect_filled(copy, CornerRadius::same(4), (if copy_ok && cr.hovered() { sx.control_hover } else { sx.control }).gamma_multiply(a));
        p.rect_stroke(copy, CornerRadius::same(4), Stroke::new(1.0, sx.control_border), StrokeKind::Inside);
        crate::icons::modern(&p, "copy", copy, 15.0, sx.text.gamma_multiply(a));
        if cr.on_hover_text("Copy image").clicked() {
            self.result = Some(AfterResult::CopyImage);
        }
        let cancel = ERect::from_min_size(pos2(left.max.x - 96.0, by), vec2(96.0, 40.0));
        let cont = ERect::from_min_size(pos2(cancel.min.x - 7.0 - 96.0, by), vec2(96.0, 40.0));
        let kr = ui.interact(cont, ui.scope_id().with("ac-continue"), Sense::click());
        p.rect_filled(cont, CornerRadius::same(4), if kr.hovered() { sx.accent_end } else { sx.accent });
        p.rect_stroke(cont, CornerRadius::same(4), Stroke::new(1.0, sx.accent_border), StrokeKind::Inside);
        p.text(cont.center(), Align2::CENTER_CENTER, "Continue", theme::semibold(13.0), sx.on_accent);
        let xr = ui.interact(cancel, ui.scope_id().with("ac-cancel"), Sense::click());
        p.rect_filled(cancel, CornerRadius::same(4), if xr.hovered() { sx.control_hover } else { sx.control });
        p.rect_stroke(cancel, CornerRadius::same(4), Stroke::new(1.0, sx.control_border), StrokeKind::Inside);
        p.text(cancel.center(), Align2::CENTER_CENTER, "Cancel", theme::semibold(13.0), sx.text);
        // Keys belong to an open dropdown first.
        let popup = ui.ctx().any_popup_open();
        let (enter, escape) = ui.input(|i| (i.key_pressed(Key::Enter) && !popup, i.key_pressed(Key::Escape) && !popup));
        if kr.clicked() || (enter && self.result.is_none()) {
            self.finish();
        }
        if xr.clicked() || escape {
            self.result = Some(AfterResult::Cancel);
        }

        // Preview (checkered card, image fitted with a 10 margin, size badge).
        p.rect_filled(right, CornerRadius::same(6), sx.bg_panel);
        crate::editor::checkerboard_rect(&p.with_clip_rect(right.shrink(1.0)), right.shrink(1.0), sx.dark);
        p.rect_stroke(right, CornerRadius::same(6), Stroke::new(1.0, sx.border), StrokeKind::Inside);
        let pr = ui.interact(right, ui.scope_id().with("ac-preview"), Sense::click());
        if pr.clicked() && self.bitmap.is_some() {
            self.show_image = true;
        }
        if pr.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        match self.tex {
            Some(t) if self.size.0 > 0 => {
                let area = right.shrink(10.0);
                let (w, h) = (self.size.0 as f32, self.size.1 as f32);
                let k = (area.width() / w).min(area.height() / h);
                p.image(t, ERect::from_center_size(area.center(), vec2(w * k, h * k)), ERect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                let text = format!("{} × {}", self.size.0, self.size.1);
                let g = p.layout_no_wrap(text, theme::ui(12.0), Color32::WHITE);
                let b = ERect::from_min_size(pos2(right.max.x - 8.0 - g.size().x - 14.0, right.max.y - 8.0 - g.size().y - 6.0), g.size() + vec2(14.0, 6.0));
                p.rect_filled(b, CornerRadius::same(4), Color32::from_rgba_unmultiplied(0x20, 0x20, 0x20, 0xCC));
                p.galley(b.min + vec2(7.0, 3.0), g, Color32::WHITE);
            }
            _ => {
                crate::icons::modern(&p, "file-video", ERect::from_center_size(right.center() - vec2(0.0, 18.0), vec2(48.0, 48.0)), 48.0, sx.text.gamma_multiply(0.45));
                let text = if self.recording { format!("{}.mp4", self.name) } else { "No image preview available".to_string() };
                p.text(right.center() + vec2(0.0, 24.0), Align2::CENTER_TOP, text, theme::ui(13.0), sx.text_secondary);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn goals_steps_and_extras_as_sharex() {
        let goals = available(true, true);
        assert_eq!(goals.len(), 5);
        assert_eq!(available(false, false), vec![Goal::CopyFile, Goal::CopyFilePath, Goal::CopyFolderPath]);
        assert_eq!(initial(&s(&["CopyImageToClipboard", "SaveImageToFile"]), &goals), Some(Goal::CopyImage));
        assert_eq!(initial(&s(&["UploadImageToHost"]), &available(true, false)), None);
        assert_eq!(required(Some(Goal::CopyFile), false), vec!["SaveImageToFile", "CopyFileToClipboard"]);
        assert_eq!(required(Some(Goal::CopyUrl), false), vec!["UploadImageToHost", "CopyURLToClipboard"]);
        assert!(!extras().contains(&"CopyImageToClipboard") && extras().contains(&"PinToScreen"));
        assert!(!offered("SaveImageToFile", Some(Goal::CopyFile), false));
        assert!(!offered("PinToScreen", Some(Goal::CopyImage), true));
        // Hidden but checked extras are dropped; required steps are added.
        let (cap, up) = resolve(Some(Goal::CopyFile), false, &["DeleteFile", "PinToScreen"], &[], true);
        assert_eq!(cap, s(&["PinToScreen", "SaveImageToFile", "CopyFileToClipboard"]));
        assert_eq!(up, s(&["CopyURLToClipboard"]));
    }
}
