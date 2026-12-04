//! Controls bound to a field of a settings document (ShareX's TaskSettings or
//! ApplicationConfig), shared by the Task settings and Application settings windows. A field
//! LawyerX does not act on yet is shown in place, greyed out.

use crate::settingsui::PageUi;
use serde_json::Value;

/// A settings document a window edits.
pub(crate) trait SettingsDoc {
    fn value(&self, path: &str) -> Option<&Value>;
    fn put(&mut self, path: &str, v: Value);
    /// LawyerX acts on this field (else it is shown greyed out).
    fn honoured(path: &str) -> bool;
}

impl SettingsDoc for crate::tasksettings::TaskDoc {
    fn value(&self, path: &str) -> Option<&Value> {
        self.get(path)
    }
    fn put(&mut self, path: &str, v: Value) {
        self.set(path, v)
    }
    fn honoured(path: &str) -> bool {
        crate::tasksettings::honoured(path)
    }
}

impl SettingsDoc for crate::appsettings::AppDoc {
    fn value(&self, path: &str) -> Option<&Value> {
        self.get(path)
    }
    fn put(&mut self, path: &str, v: Value) {
        self.set(path, v)
    }
    fn honoured(path: &str) -> bool {
        crate::appsettings::honoured(path)
    }
}

/// The document a page edits, and whether it is a hotkey's.
pub(crate) struct Ctx<'a, D: SettingsDoc> {
    pub doc: &'a mut D,
    /// A hotkey's settings (override cards shown); false for the defaults and app settings.
    pub row: bool,
    /// The label column of rows on this card (ShareX varies it per card in Application settings).
    pub label_w: f32,
    /// Every field the page read (tests check they are ShareX's).
    #[cfg(test)]
    pub seen: Vec<String>,
}

pub(crate) const NOT_YET: &str = "Not in LawyerX yet";

impl<'a, D: SettingsDoc> Ctx<'a, D> {
    pub fn new(doc: &'a mut D, row: bool) -> Self {
        Self { doc, row, label_w: crate::settingsui::density::ROW_LABEL_W, #[cfg(test)] seen: Vec::new() }
    }

    /// The "Override ..." card at the top of a hotkey's page; for the defaults, nothing.
    /// Returns whether the page's cards are live.
    pub fn override_card(&mut self, p: &mut PageUi, flag: &str, text: &str) -> bool {
        self.saw(flag);
        if !self.row {
            return true;
        }
        let mut own = !self.doc.value(flag).and_then(Value::as_bool).unwrap_or(true);
        if p.override_card(&mut own, text) {
            self.doc.put(flag, Value::from(!own));
        }
        own
    }

    #[cfg(test)]
    fn saw(&mut self, path: &str) {
        self.seen.push(path.to_string());
    }

    #[cfg(not(test))]
    fn saw(&mut self, _: &str) {}

    /// Whether a section is the page's own (always, for the defaults).
    pub fn own(&self, flag: &str) -> bool {
        !self.row || !self.doc.value(flag).and_then(Value::as_bool).unwrap_or(true)
    }

    pub fn b(&self, path: &str) -> bool {
        self.doc.value(path).and_then(Value::as_bool).unwrap_or(false)
    }

    /// A check box bound to `path`; greyed out when LawyerX does not act on it.
    pub fn check(&mut self, p: &mut PageUi, label: &str, path: &str) {
        self.saw(path);
        let mut v = self.doc.value(path).and_then(Value::as_bool).unwrap_or(false);
        if D::honoured(path) {
            if p.check(label, &mut v) {
                self.doc.put(path, Value::from(v));
            }
        } else {
            p.check_soon(label, v);
        }
    }

    /// A colour setting: a labelled colour button that asks the window for the colour picker.
    /// The field holds a .NET colour ("A, R, G, B", or a name such as "Transparent").
    pub fn color(&mut self, p: &mut PageUi, label: &str, path: &str) {
        self.saw(path);
        let text = self.doc.value(path).and_then(Value::as_str).unwrap_or("").to_string();
        // The image editor keeps "#AARRGGBB"; the rest .NET colours.
        let [a, r, g, b] = if path.ends_with("ColorHex") {
            let h = text.trim().trim_start_matches('#');
            match (u32::from_str_radix(h, 16), h.len()) {
                (Ok(v), 8) => [(v >> 24) as u8, (v >> 16) as u8, (v >> 8) as u8, v as u8],
                (Ok(v), 6) => [255, (v >> 16) as u8, (v >> 8) as u8, v as u8],
                _ => [0, 0, 0, 0],
            }
        } else {
            lx_core::mousehl::parse_color(&text).unwrap_or([0, 0, 0, 0])
        };
        let live = D::honoured(path);
        let w = self.label_w;
        let clicked = p.row_w(label, w, if live { None } else { Some(NOT_YET) }, |p| {
            if live {
                p.color_button([r, g, b, a])
            } else {
                p.enabled(false, |p| {
                    p.color_button([r, g, b, a]);
                });
                false
            }
        });
        if clicked == Some(true) {
            p.pick = Some((path.to_string(), [r, g, b, a]));
        }
    }

    /// A check box whose value is the inverse of a field (the Task page's "Override ...").
    pub fn check_inv(&mut self, p: &mut PageUi, label: &str, path: &str, live: bool) {
        self.saw(path);
        let mut v = !self.doc.value(path).and_then(Value::as_bool).unwrap_or(true);
        if live {
            if p.check(label, &mut v) {
                self.doc.put(path, Value::from(!v));
            }
        } else {
            p.check_soon(label, v);
        }
    }

    /// A number in a row.
    #[allow(clippy::too_many_arguments)]
    pub fn number(&mut self, p: &mut PageUi, label: &str, path: &str, min: f64, max: f64, step: f64, decimals: usize, tip: Option<&str>) {
        self.saw(path);
        let live = D::honoured(path);
        let mut v = self.doc.value(path).and_then(Value::as_f64).unwrap_or(0.0);
        let tip = if live { tip } else { Some(tip.unwrap_or(NOT_YET)) };
        let mut changed = false;
        p.enabled(live, |p| {
            p.row_w(label, self.label_w, tip, |p| changed = p.number(&mut v, min, max, step, decimals));
        });
        if changed {
            if decimals == 0 {
                self.doc.put(path, Value::from(v.round() as i64));
            } else {
                self.doc.put(path, Value::from(v));
            }
        }
    }

    /// A drop-down of an enum: (stored name, shown text).
    pub fn combo(&mut self, p: &mut PageUi, label: &str, path: &str, options: &[(&str, &str)], tip: Option<&str>) {
        self.saw(path);
        let live = D::honoured(path);
        let cur = self.doc.value(path).and_then(Value::as_str).unwrap_or("").to_string();
        let mut i = options.iter().position(|(v, _)| *v == cur).unwrap_or(usize::MAX);
        let texts: Vec<&str> = options.iter().map(|(_, t)| *t).collect();
        let avail = vec![true; texts.len()];
        let tip = if live { tip } else { Some(tip.unwrap_or(NOT_YET)) };
        let mut changed = false;
        p.enabled(live, |p| {
            p.row_w(label, self.label_w, tip, |p| changed = p.combo(path, &mut i, &texts, &avail));
        });
        if changed {
            if let Some((v, _)) = options.get(i) {
                self.doc.put(path, Value::from(*v));
            }
        }
    }

    /// A drop-down whose choices LawyerX can only partly act on (`available`).
    pub fn combo_some(&mut self, p: &mut PageUi, label: &str, path: &str, options: &[(&str, &str)], available: &[bool]) {
        self.saw(path);
        let cur = self.doc.value(path).and_then(Value::as_str).unwrap_or("").to_string();
        let mut i = options.iter().position(|(v, _)| *v == cur).unwrap_or(usize::MAX);
        let texts: Vec<&str> = options.iter().map(|(_, t)| *t).collect();
        let mut changed = false;
        p.row_w(label, self.label_w, None, |p| changed = p.combo(path, &mut i, &texts, available));
        if changed {
            if let Some((v, _)) = options.get(i) {
                self.doc.put(path, Value::from(*v));
            }
        }
    }

    /// A text box in a row (or on its own when `label` is empty).
    pub fn text(&mut self, p: &mut PageUi, label: &str, path: &str) {
        self.saw(path);
        let live = D::honoured(path);
        let mut v = self.doc.value(path).and_then(Value::as_str).unwrap_or("").to_string();
        let mut changed = false;
        p.enabled(live, |p| {
            if label.is_empty() {
                changed = p.text(&mut v);
            } else {
                p.row_w(label, self.label_w, if live { None } else { Some(NOT_YET) }, |p| changed = p.text(&mut v));
            }
        });
        if changed {
            self.doc.put(path, Value::from(v));
        }
    }

    /// A list of strings shown as "a, b, c" in a text box (Advanced page lists).
    pub fn list_text(&mut self, p: &mut PageUi, label: &str, path: &str) {
        self.saw(path);
        let live = D::honoured(path);
        let mut v = self.doc.value(path).and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(", ")).unwrap_or_default();
        let mut changed = false;
        p.enabled(live, |p| {
            p.row_w(label, self.label_w, if live { None } else { Some(NOT_YET) }, |p| changed = p.text(&mut v));
        });
        if changed {
            let items: Vec<Value> = v.split(',').map(str::trim).filter(|x| !x.is_empty()).map(|x| Value::String(x.to_string())).collect();
            self.doc.put(path, Value::Array(items));
        }
    }
}

