//! LawyerX design system: colour, type and icon tokens, and the egui style built from them.
//!
//! The identity is graphite surfaces with one accent: legal-pad yellow. The accent is
//! reserved for the thing the user is acting on (the selection, the primary action, the
//! focus ring). Everything else is neutral, so the screenshot is always the loudest thing
//! on screen. See docs/design-system.md.

use egui::epaint::text::{Blob, VariationCoords};
use egui::{Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Stroke};
use lucide_icons::Icon;
use std::sync::Arc;

#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub dark: bool,
    /// Window background.
    pub bg0: Color32,
    /// Panels and cards.
    pub bg1: Color32,
    /// Hovered / raised controls.
    pub bg2: Color32,
    /// Pressed / selected controls.
    pub bg3: Color32,
    pub line: Color32,
    pub line_strong: Color32,
    pub text: Color32,
    pub dim: Color32,
    pub faint: Color32,
    /// Accent as a fill.
    pub accent: Color32,
    /// Text and icons drawn on an accent fill.
    pub on_accent: Color32,
    /// Accent as text or a thin line on the window background (darker in light mode
    /// so it keeps contrast).
    pub accent_ink: Color32,
    pub danger: Color32,
}

/// Accent for the few things that must stand out (a selected tile, keyboard focus, a
/// primary button). ShareX's own link blue.
pub const ACCENT: Color32 = Color32::from_rgb(0x09, 0xAA, 0xFF);

impl Palette {
    /// ShareX "Dark" theme (its default), colour for colour.
    pub const fn dark() -> Self {
        Self {
            dark: true,
            // Background, DarkBackground, LightBackground and MenuCheckBackground.
            bg0: Color32::from_rgb(39, 39, 39),
            bg1: Color32::from_rgb(34, 34, 34),
            bg2: Color32::from_rgb(46, 46, 46),
            bg3: Color32::from_rgb(56, 56, 56),
            // SeparatorDark and MenuBorder.
            line: Color32::from_rgb(31, 31, 31),
            line_strong: Color32::from_rgb(63, 63, 63),
            text: Color32::from_rgb(231, 233, 234),
            dim: Color32::from_rgb(170, 172, 174),
            faint: Color32::from_rgb(120, 122, 124),
            accent: ACCENT,
            on_accent: Color32::from_rgb(255, 255, 255),
            // ShareX's link colour.
            accent_ink: Color32::from_rgb(166, 212, 255),
            danger: Color32::from_rgb(232, 72, 72),
        }
    }

    /// ShareX "Light" theme.
    pub const fn light() -> Self {
        Self {
            dark: false,
            bg0: Color32::from_rgb(242, 242, 242),
            bg1: Color32::from_rgb(235, 235, 235),
            bg2: Color32::from_rgb(247, 247, 247),
            bg3: Color32::from_rgb(225, 233, 244),
            line: Color32::from_rgb(201, 201, 201),
            line_strong: Color32::from_rgb(96, 143, 226),
            text: Color32::from_rgb(69, 69, 69),
            dim: Color32::from_rgb(105, 105, 105),
            faint: Color32::from_rgb(150, 150, 150),
            accent: Color32::from_rgb(0x2E, 0x7D, 0xD6),
            on_accent: Color32::from_rgb(255, 255, 255),
            accent_ink: Color32::from_rgb(0x1F, 0x5F, 0xB0),
            danger: Color32::from_rgb(200, 40, 40),
        }
    }

    pub const fn of(dark: bool) -> Self {
        if dark {
            Self::dark()
        } else {
            Self::light()
        }
    }
}
/// Spacing follows a 4-point grid.
pub const S2: f32 = 8.0;
pub const RADIUS: u8 = 3;
pub const RADIUS_LG: u8 = 5;

pub const FAMILY_SEMIBOLD: &str = "lx-semibold";
pub const FAMILY_INFO: &str = "lx-info";

/// Verdana, for region-capture measurements (as ShareX).
pub fn info(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(FAMILY_INFO.into()))
}

pub fn ui(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

pub fn semibold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(FAMILY_SEMIBOLD.into()))
}

pub fn mono(size: f32) -> FontId {
    FontId::new(size, FontFamily::Monospace)
}

/// The glyph for a Lucide icon. Icons are a font, so they inherit text colour and
/// size and stay crisp at every scale factor.
pub fn icon(i: Icon) -> String {
    char::from(i).to_string()
}

/// Font files, shared between every window.
///
/// Files are memory-mapped, not read: the OS pages in only the glyph data that is
/// actually used, and every window shares the same mapping. That matters for the
/// fallback fonts, which cover emoji and CJK and are tens of megabytes on disk.
#[derive(Clone)]
pub struct Fonts {
    ui: Option<(Blob, bool)>,
    semibold: Option<Blob>,
    mono: Option<Blob>,
    /// Fonts consulted, in order, for characters the interface font lacks. Window
    /// titles and recognised text can contain any script.
    fallbacks: Vec<Blob>,
    /// ShareX draws region-capture measurements in Verdana.
    verdana: Option<Blob>,
}

fn map(path: &str) -> Option<Blob> {
    let file = std::fs::File::open(path).ok()?;
    // Safety: system font files are not modified while mapped; a truncated mapping
    // would at worst produce garbled glyphs, as with any corrupt font.
    let mmap = unsafe { memmap2::Mmap::map(&file).ok()? };
    Some(Arc::new(mmap))
}

fn first(paths: &[&str]) -> Option<(Blob, usize)> {
    paths.iter().enumerate().find_map(|(i, p)| map(p).map(|b| (b, i)))
}

impl Fonts {
    /// Loads the operating system's own interface fonts, so LawyerX reads as native on
    /// each platform and ships no font files. Falls back to egui's built-in fonts.
    pub fn load() -> Self {
        #[cfg(windows)]
        {
            let root = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
            let f = |n: &str| format!("{root}\\Fonts\\{n}");
            // Classic Segoe UI, as ShareX uses; Segoe UI Variable only if it is missing.
            let ui = first(&[&f("segoeui.ttf"), &f("SegUIVar.ttf")]);
            let variable = matches!(ui, Some((_, 1)));
            let semibold = if variable { None } else { map(&f("seguisb.ttf")) };
            let verdana = map(&f("verdana.ttf"));
            let mono = first(&[&f("CascadiaMono.ttf"), &f("consola.ttf")]).map(|x| x.0);
            let fallbacks = ["seguisym.ttf", "seguiemj.ttf", "msyh.ttc", "YuGothM.ttc", "malgun.ttf", "Nirmala.ttc"].iter().filter_map(|n| map(&f(n))).collect();
            Self { ui: ui.map(|(b, _)| (b, variable)), semibold, mono, fallbacks, verdana }
        }
        #[cfg(target_os = "macos")]
        {
            let ui = first(&["/System/Library/Fonts/SFNS.ttf", "/System/Library/Fonts/Helvetica.ttc"]);
            let variable = matches!(ui, Some((_, 0)));
            let mono = first(&["/System/Library/Fonts/SFNSMono.ttf", "/System/Library/Fonts/Menlo.ttc"]).map(|x| x.0);
            let fallbacks = ["/System/Library/Fonts/Apple Symbols.ttf", "/System/Library/Fonts/PingFang.ttc"].iter().filter_map(|n| map(n)).collect();
            Self { ui: ui.map(|(b, _)| (b, variable)), semibold: None, mono, fallbacks, verdana: None }
        }
        #[cfg(all(unix, not(target_os = "macos")))]
        {
            let ui = first(&[
                "/usr/share/fonts/truetype/inter/Inter-Regular.ttf",
                "/usr/share/fonts/cantarell/Cantarell-VF.otf",
                "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
                "/usr/share/fonts/TTF/DejaVuSans.ttf",
            ]);
            let mono = first(&["/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf", "/usr/share/fonts/TTF/DejaVuSansMono.ttf"]).map(|x| x.0);
            let fallbacks = ["/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc", "/usr/share/fonts/truetype/noto/NotoColorEmoji.ttf"].iter().filter_map(|n| map(n)).collect();
            Self { ui: ui.map(|(b, _)| (b, false)), semibold: None, mono, fallbacks, verdana: None }
        }
    }

    fn definitions(&self) -> FontDefinitions {
        let mut defs = FontDefinitions::default();
        let weight = |w: f32| VariationCoords::new([(b"wght", w)]);
        let mut prop: Vec<String> = Vec::new();
        let mut semi: Vec<String> = Vec::new();
        let mut monos: Vec<String> = Vec::new();

        if let Some((blob, variable)) = &self.ui {
            let mut regular = FontData::from_blob(blob.clone(), 0);
            if *variable {
                regular.tweak.coords = weight(400.0);
            }
            defs.font_data.insert("lx-ui".into(), Arc::new(regular));
            prop.push("lx-ui".into());
            if *variable {
                let mut sb = FontData::from_blob(blob.clone(), 0);
                sb.tweak.coords = weight(600.0);
                defs.font_data.insert("lx-ui-semibold".into(), Arc::new(sb));
                semi.push("lx-ui-semibold".into());
            }
        }
        if let Some(blob) = &self.semibold {
            defs.font_data.insert("lx-ui-semibold".into(), Arc::new(FontData::from_blob(blob.clone(), 0)));
            semi.push("lx-ui-semibold".into());
        }
        if let Some(blob) = &self.mono {
            defs.font_data.insert("lx-mono".into(), Arc::new(FontData::from_blob(blob.clone(), 0)));
            monos.push("lx-mono".into());
        }
        let mut icons = FontData::from_static(lucide_icons::LUCIDE_FONT_BYTES);
        // Lucide glyphs sit slightly high against text; nudge them onto the baseline.
        icons.tweak.y_offset_factor = 0.08;
        defs.font_data.insert("lx-icons".into(), Arc::new(icons));

        let mut extra: Vec<String> = Vec::new();
        for (n, blob) in self.fallbacks.iter().enumerate() {
            let name = format!("lx-fallback-{n}");
            defs.font_data.insert(name.clone(), Arc::new(FontData::from_blob(blob.clone(), 0)));
            extra.push(name);
        }

        // Our fonts, then icons, then the system fallbacks, then egui's built-ins.
        let builtin = |family: &FontFamily| defs.families.get(family).cloned().unwrap_or_default();
        let prop_builtin = builtin(&FontFamily::Proportional);
        let mono_builtin = builtin(&FontFamily::Monospace);
        if semi.is_empty() {
            semi = prop.clone();
        }
        let chain = |mut own: Vec<String>, rest: &[String]| {
            own.push("lx-icons".into());
            own.extend(extra.iter().cloned());
            own.extend(rest.iter().cloned());
            own
        };
        defs.families.insert(FontFamily::Proportional, chain(prop, &prop_builtin));
        defs.families.insert(FontFamily::Name(FAMILY_SEMIBOLD.into()), chain(semi, &prop_builtin));
        defs.families.insert(FontFamily::Monospace, chain(monos, &mono_builtin));
        let mut info = Vec::new();
        if let Some(blob) = &self.verdana {
            defs.font_data.insert("lx-verdana".into(), Arc::new(FontData::from_blob(blob.clone(), 0)));
            info.push("lx-verdana".to_string());
        }
        let fallback_ui = defs.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
        info.extend(fallback_ui);
        defs.families.insert(FontFamily::Name(FAMILY_INFO.into()), info);
        defs
    }
}
/// Applies fonts and the LawyerX style to an egui context.
pub fn install(ctx: &egui::Context, fonts: &Fonts, dark: bool) {
    ctx.set_fonts(fonts.definitions());
    apply_style(ctx, dark);
}

pub fn apply_style(ctx: &egui::Context, dark: bool) {
    let p = Palette::of(dark);
    ctx.set_theme(if dark { egui::Theme::Dark } else { egui::Theme::Light });
    ctx.all_styles_mut(|style| {
        use egui::TextStyle;
        style.text_styles = [
            (TextStyle::Small, ui(11.5)),
            (TextStyle::Body, ui(13.0)),
            (TextStyle::Button, ui(13.0)),
            (TextStyle::Heading, semibold(18.0)),
            (TextStyle::Monospace, mono(12.0)),
        ]
        .into();
        style.spacing.item_spacing = egui::vec2(S2, S2);
        style.spacing.button_padding = egui::vec2(10.0, 5.0);
        style.spacing.interact_size = egui::vec2(28.0, 28.0);
        style.spacing.window_margin = egui::Margin::same(12);
        style.spacing.menu_margin = egui::Margin::same(6);
        style.spacing.scroll.bar_width = 8.0;
        style.spacing.scroll.floating = true;
        style.interaction.selectable_labels = false;
        style.animation_time = 0.08;

        let v = &mut style.visuals;
        v.dark_mode = p.dark;
        v.override_text_color = None;
        v.panel_fill = p.bg0;
        v.window_fill = p.bg1;
        v.extreme_bg_color = if p.dark { Color32::from_rgb(0x0A, 0x0B, 0x0C) } else { Color32::WHITE };
        v.faint_bg_color = p.bg1;
        v.window_stroke = Stroke::new(1.0, p.line);
        v.window_corner_radius = CornerRadius::same(RADIUS_LG);
        v.menu_corner_radius = CornerRadius::same(RADIUS_LG);
        v.selection.bg_fill = p.accent.gamma_multiply(if p.dark { 0.35 } else { 0.55 });
        v.selection.stroke = Stroke::new(1.0, p.accent_ink);
        v.hyperlink_color = p.accent_ink;
        v.warn_fg_color = p.accent_ink;
        v.error_fg_color = p.danger;
        v.popup_shadow = egui::Shadow { offset: [0, 6], blur: 18, spread: 0, color: Color32::from_black_alpha(if p.dark { 110 } else { 40 }) };
        v.window_shadow = v.popup_shadow;

        let r = CornerRadius::same(RADIUS);
        let w = &mut v.widgets;
        w.noninteractive.bg_fill = p.bg1;
        w.noninteractive.weak_bg_fill = p.bg1;
        w.noninteractive.bg_stroke = Stroke::new(1.0, p.line);
        w.noninteractive.fg_stroke = Stroke::new(1.0, p.text);
        w.noninteractive.corner_radius = r;

        w.inactive.bg_fill = p.bg2;
        w.inactive.weak_bg_fill = p.bg2;
        // ShareX's controls have a visible 1 px border.
        w.inactive.bg_stroke = Stroke::new(1.0, p.line_strong);
        w.inactive.fg_stroke = Stroke::new(1.0, p.text);
        w.inactive.corner_radius = r;
        w.inactive.expansion = 0.0;

        w.hovered.bg_fill = p.bg3;
        w.hovered.weak_bg_fill = p.bg3;
        w.hovered.bg_stroke = Stroke::new(1.0, if p.dark { Color32::from_rgb(96, 98, 100) } else { p.line_strong });
        w.hovered.fg_stroke = Stroke::new(1.0, p.text);
        w.hovered.corner_radius = r;
        w.hovered.expansion = 0.0;

        w.active.bg_fill = p.bg3;
        w.active.weak_bg_fill = p.bg3;
        w.active.bg_stroke = Stroke::new(1.0, p.line_strong);
        w.active.fg_stroke = Stroke::new(1.0, p.text);
        w.active.corner_radius = r;
        w.active.expansion = 0.0;

        w.open.bg_fill = p.bg3;
        w.open.weak_bg_fill = p.bg3;
        w.open.bg_stroke = Stroke::new(1.0, p.line_strong);
        w.open.fg_stroke = Stroke::new(1.0, p.text);
        w.open.corner_radius = r;
    });
}
