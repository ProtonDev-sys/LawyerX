//! Application settings > Theme > Spacing (ApplicationThemeOptions' SidebarSpacing,
//! MenuSpacing, ToolMenuSpacing, SettingsSpacing and CompactMode; ThemeManager.ApplySpacing):
//! each area's sizes sit between ShareX's compact size (CompactMode.axaml, 0%) and its default
//! size (100%), or past it up to 200%.

use std::sync::atomic::{AtomicU32, Ordering};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Area {
    Sidebar = 0,
    Menus = 1,
    ToolMenus = 2,
    SettingsWindows = 3,
}

pub const AREAS: [(Area, &str, &str); 4] = [
    (Area::Sidebar, "Sidebar:", "ThemeOptions.SidebarSpacing"),
    (Area::Menus, "Menus:", "ThemeOptions.MenuSpacing"),
    (Area::ToolMenus, "Tool menus:", "ThemeOptions.ToolMenuSpacing"),
    (Area::SettingsWindows, "Settings windows:", "ThemeOptions.SettingsSpacing"),
];

pub const COMPACT: i64 = 0;
pub const DEFAULT: i64 = 100;
pub const MAXIMUM: i64 = 200;

// 1.0 as f32 bits.
static AMOUNT: [AtomicU32; 4] = [AtomicU32::new(0x3F80_0000), AtomicU32::new(0x3F80_0000), AtomicU32::new(0x3F80_0000), AtomicU32::new(0x3F80_0000)];

fn amount(a: Area) -> f32 {
    f32::from_bits(AMOUNT[a as usize].load(Ordering::Relaxed))
}

/// GetSpacing: the area's own value, or CompactMode's preset.
pub fn get(app: &crate::appsettings::AppDoc, a: Area) -> i64 {
    let path = AREAS[a as usize].2;
    app.get(path).and_then(serde_json::Value::as_i64).map(|v| v.clamp(COMPACT, MAXIMUM)).unwrap_or(if app.bool("ThemeOptions.CompactMode") { COMPACT } else { DEFAULT })
}

/// SetSpacing's snapping: steps of 5 between 0 and 200.
pub fn snap(v: f64) -> i64 {
    (((v / 5.0).round() * 5.0) as i64).clamp(COMPACT, MAXIMUM)
}

/// FormatSpacing.
pub fn text(v: i64) -> String {
    match v {
        COMPACT => "Compact".into(),
        DEFAULT => "Default".into(),
        n => format!("{n}%"),
    }
}

/// Takes the settings' spacing; true if anything changed.
pub fn apply(app: &crate::appsettings::AppDoc) -> bool {
    let mut changed = false;
    for (a, ..) in AREAS {
        let v = (get(app, a) as f32 / DEFAULT as f32).to_bits();
        changed |= AMOUNT[a as usize].swap(v, Ordering::Relaxed) != v;
    }
    changed
}

/// A size in whole pixels between the compact and the default one.
pub fn px(a: Area, compact: f32, default: f32) -> f32 {
    (compact + (default - compact) * amount(a)).max(0.0).round()
}

/// A text or icon size, in half-pixel steps.
pub fn text_px(a: Area, compact: f32, default: f32) -> f32 {
    ((compact + (default - compact) * amount(a)).max(0.0) * 2.0).round() / 2.0
}

/// The settings windows' width: it only shrinks (950 at default, 840 compact).
pub fn settings_window_w(default: f32) -> f32 {
    let t = amount(Area::SettingsWindows).min(1.0);
    (840.0 + (default - 840.0) * t).round()
}

#[cfg(test)]
pub fn set_for_test(a: Area, percent: i64) {
    AMOUNT[a as usize].store((percent as f32 / 100.0).to_bits(), Ordering::Relaxed);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_move_between_compact_and_default() {
        set_for_test(Area::ToolMenus, 50);
        assert_eq!(px(Area::ToolMenus, 26.0, 34.0), 30.0);
        assert_eq!(text_px(Area::ToolMenus, 14.0, 16.0), 15.0);
        set_for_test(Area::ToolMenus, 200);
        assert_eq!(px(Area::ToolMenus, 26.0, 34.0), 42.0);
        set_for_test(Area::ToolMenus, 100);
        assert_eq!(px(Area::ToolMenus, 26.0, 34.0), 34.0);
    }

    #[test]
    fn values_snap_and_read_as_sharex_shows_them() {
        assert_eq!(snap(42.0), 40.0 as i64);
        assert_eq!(snap(-3.0), 0);
        assert_eq!(snap(260.0), 200);
        assert_eq!(text(0), "Compact");
        assert_eq!(text(100), "Default");
        assert_eq!(text(135), "135%");
    }
}
