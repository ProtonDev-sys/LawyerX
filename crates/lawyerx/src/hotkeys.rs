//! Hotkey text: written as `ctrl+shift+alt+super+KeyD` (the order and names the
//! global-hotkey crate reads), made from a recorded key, read from ShareX's settings,
//! and checked for keys that would get in the way of typing.

/// Hotkey text as ShareX shows it (HotkeyInfo.ToString): "Ctrl + Shift + Alt + Win + Print
/// Screen", "None" when there is none.
pub fn display(text: &str) -> String {
    if text.trim().is_empty() {
        return "None".into();
    }
    let parts: Vec<&str> = text.split('+').map(str::trim).filter(|p| !p.is_empty()).collect();
    let has = |m: &[&str]| parts.iter().any(|p| m.iter().any(|x| p.eq_ignore_ascii_case(x)));
    let mut out = String::new();
    for (names, shown) in [(&["ctrl", "control"][..], "Ctrl"), (&["shift"][..], "Shift"), (&["alt"][..], "Alt"), (&["super", "win", "meta"][..], "Win")] {
        if has(names) {
            out.push_str(shown);
            out.push_str(" + ");
        }
    }
    let modifiers = ["ctrl", "control", "shift", "alt", "super", "win", "meta"];
    let Some(key) = parts.iter().find(|p| !modifiers.iter().any(|m| p.eq_ignore_ascii_case(m))) else {
        out.push_str("...");
        return out;
    };
    let key = if let Some(l) = key.strip_prefix("Key") {
        l.to_string()
    } else if let Some(d) = key.strip_prefix("Digit") {
        d.to_string()
    } else if let Some(n) = key.strip_prefix("Numpad").filter(|n| n.chars().all(|c| c.is_ascii_digit()) && !n.is_empty()) {
        format!("Numpad {n}")
    } else {
        match *key {
            "Enter" => "Enter".into(),
            "Backspace" => "Backspace".into(),
            "CapsLock" => "Caps lock".into(),
            "PageDown" => "Page down".into(),
            "ScrollLock" => "Scroll lock".into(),
            k => {
                // ShareX spaces out the key's name at capitals ("PrintScreen" -> "Print Screen").
                let k = k.strip_prefix("Arrow").unwrap_or(k);
                let mut s = String::new();
                for (i, c) in k.chars().enumerate() {
                    if i > 0 && c.is_ascii_uppercase() {
                        s.push(' ');
                    }
                    s.push(c);
                }
                s
            }
        }
    };
    out.push_str(&key);
    out
}

/// The key's name in hotkey text, for a Windows virtual-key code.
pub fn vk_name(vk: u32) -> Option<String> {
    Some(match vk {
        0x41..=0x5A => format!("Key{}", vk as u8 as char),
        0x30..=0x39 => format!("Digit{}", vk - 0x30),
        0x60..=0x69 => format!("Numpad{}", vk - 0x60),
        0x70..=0x87 => format!("F{}", vk - 0x6F),
        _ => match vk {
            0x2C => "PrintScreen",
            0x20 => "Space",
            0x0D => "Enter",
            0x09 => "Tab",
            0x08 => "Backspace",
            0x1B => "Escape",
            0x2D => "Insert",
            0x2E => "Delete",
            0x24 => "Home",
            0x23 => "End",
            0x21 => "PageUp",
            0x22 => "PageDown",
            0x25 => "ArrowLeft",
            0x26 => "ArrowUp",
            0x27 => "ArrowRight",
            0x28 => "ArrowDown",
            0x13 => "Pause",
            0x91 => "ScrollLock",
            0x6A => "NumpadMultiply",
            0x6B => "NumpadAdd",
            0x6D => "NumpadSubtract",
            0x6E => "NumpadDecimal",
            0x6F => "NumpadDivide",
            0xBA => "Semicolon",
            0xBB => "Equal",
            0xBC => "Comma",
            0xBD => "Minus",
            0xBE => "Period",
            0xBF => "Slash",
            0xC0 => "Backquote",
            0xDB => "BracketLeft",
            0xDC => "Backslash",
            0xDD => "BracketRight",
            0xDE => "Quote",
            0xAD => "AudioVolumeMute",
            0xAE => "AudioVolumeDown",
            0xAF => "AudioVolumeUp",
            0xB0 => "MediaTrackNext",
            0xB1 => "MediaTrackPrevious",
            0xB2 => "MediaStop",
            0xB3 => "MediaPlayPause",
            _ => return None,
        }
        .to_string(),
    })
}

/// Hotkey text for a key and the modifiers held with it.
pub fn combo(vk: u32, ctrl: bool, shift: bool, alt: bool, win: bool) -> Option<String> {
    let mut parts: Vec<String> = Vec::new();
    for (on, name) in [(ctrl, "ctrl"), (shift, "shift"), (alt, "alt"), (win, "super")] {
        if on {
            parts.push(name.into());
        }
    }
    parts.push(vk_name(vk)?);
    Some(parts.join("+"))
}

/// Why a hotkey would get in the way, if it would: a key that types, edits or moves the
/// cursor, pressed with no modifier or with Shift only (Shift+D types "D"). Function keys,
/// Print Screen, Pause, Scroll Lock and media keys are fine on their own.
pub fn blocks_typing(text: &str) -> Option<String> {
    let parts: Vec<&str> = text.split('+').map(str::trim).filter(|p| !p.is_empty()).collect();
    let (key, mods) = parts.split_last()?;
    let strong = mods.iter().any(|m| matches!(m.to_ascii_lowercase().as_str(), "ctrl" | "control" | "alt" | "option" | "super" | "win" | "cmd" | "command" | "meta"));
    if strong {
        return None;
    }
    let function_key = key.strip_prefix('F').is_some_and(|n| n.parse::<u32>().is_ok());
    if function_key || matches!(*key, "PrintScreen" | "Pause" | "ScrollLock") || key.starts_with("Audio") || key.starts_with("Media") {
        return None;
    }
    let shown = crate::widgets::pretty_keys(text).join(" + ");
    Some(format!("{shown} on its own would stop that key working while you type. Hold Ctrl, Alt or Win with it."))
}

/// A Windows Forms key name, as ShareX writes them ("D", "D1", "PrintScreen", "Oemplus"),
/// as a virtual-key code (Forms key values are virtual-key codes).
fn forms_vk(name: &str) -> Option<u32> {
    let n = name.trim();
    if n.len() == 1 {
        let c = n.chars().next()?.to_ascii_uppercase();
        if c.is_ascii_uppercase() {
            return Some(c as u32);
        }
    }
    let digit = |s: &str| s.parse::<u32>().ok();
    if let Some(d) = n.strip_prefix('D').and_then(digit).filter(|d| *d <= 9) {
        return Some(0x30 + d);
    }
    if let Some(f) = n.strip_prefix('F').and_then(digit).filter(|f| (1..=24).contains(f)) {
        return Some(0x6F + f);
    }
    if let Some(d) = n.strip_prefix("NumPad").and_then(digit).filter(|d| *d <= 9) {
        return Some(0x60 + d);
    }
    Some(match n.to_ascii_lowercase().as_str() {
        "printscreen" | "snapshot" => 0x2C,
        "space" => 0x20,
        "return" | "enter" => 0x0D,
        "tab" => 0x09,
        "back" => 0x08,
        "escape" => 0x1B,
        "insert" => 0x2D,
        "delete" => 0x2E,
        "home" => 0x24,
        "end" => 0x23,
        "pageup" | "prior" => 0x21,
        "pagedown" | "next" => 0x22,
        "left" => 0x25,
        "up" => 0x26,
        "right" => 0x27,
        "down" => 0x28,
        "pause" => 0x13,
        "scroll" => 0x91,
        "multiply" => 0x6A,
        "add" => 0x6B,
        "subtract" => 0x6D,
        "decimal" => 0x6E,
        "divide" => 0x6F,
        "oemsemicolon" | "oem1" => 0xBA,
        "oemplus" => 0xBB,
        "oemcomma" => 0xBC,
        "oemminus" => 0xBD,
        "oemperiod" => 0xBE,
        "oemquestion" | "oem2" => 0xBF,
        "oemtilde" | "oem3" => 0xC0,
        "oemopenbrackets" | "oem4" => 0xDB,
        "oempipe" | "oem5" | "oembackslash" => 0xDC,
        "oemclosebrackets" | "oem6" => 0xDD,
        "oemquotes" | "oem7" => 0xDE,
        "volumemute" => 0xAD,
        "volumedown" => 0xAE,
        "volumeup" => 0xAF,
        "medianexttrack" => 0xB0,
        "mediaprevioustrack" => 0xB1,
        "mediastop" => 0xB2,
        "mediaplaypause" => 0xB3,
        _ => return None,
    })
}

/// A ShareX hotkey ("D, Shift" with its separate Win flag) as hotkey text. `None` for
/// "None", an empty hotkey or a key LawyerX cannot register.
pub fn from_sharex(hotkey: &str, win: bool) -> Option<String> {
    let (mut ctrl, mut shift, mut alt) = (false, false, false);
    let mut vk = None;
    for part in hotkey.split(',').map(str::trim).filter(|p| !p.is_empty()) {
        match part.to_ascii_lowercase().as_str() {
            "shift" => shift = true,
            "control" | "ctrl" => ctrl = true,
            "alt" => alt = true,
            "none" => {}
            _ => vk = Some(forms_vk(part)?),
        }
    }
    combo(vk?, ctrl, shift, alt, win)
}

/// Shortcuts to try, in order, when looking for one no program has taken: the preferred
/// keys with the usual modifier pairs first, then every letter.
pub fn candidates(preferred: &[&str]) -> Vec<String> {
    let mods = ["ctrl+shift", "ctrl+alt", "alt+shift", "shift+super", "alt+super", "ctrl+shift+alt"];
    let mut keys: Vec<String> = preferred.iter().map(|k| k.to_string()).collect();
    keys.extend((b'A'..=b'Z').map(|c| format!("Key{}", c as char)).filter(|k| !preferred.contains(&k.as_str())));
    let mut out = Vec::new();
    for k in &keys {
        for m in mods {
            out.push(format!("{m}+{k}"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_read_as_sharex_shows_them() {
        assert_eq!(display("ctrl+PrintScreen"), "Ctrl + Print Screen");
        assert_eq!(display("shift+super+KeyD"), "Shift + Win + D");
        assert_eq!(display("alt+shift+Space"), "Shift + Alt + Space");
        assert_eq!(display("ctrl+Digit1"), "Ctrl + 1");
        assert_eq!(display("ctrl+Numpad7"), "Ctrl + Numpad 7");
        assert_eq!(display("ctrl+ArrowUp"), "Ctrl + Up");
        assert_eq!(display(""), "None");
    }
    use global_hotkey::hotkey::HotKey;
    use std::str::FromStr;

    #[test]
    fn every_key_name_is_one_the_hotkey_crate_reads() {
        for vk in 0..256u32 {
            if let Some(name) = vk_name(vk) {
                for text in [name.clone(), format!("ctrl+shift+alt+super+{name}")] {
                    assert!(HotKey::from_str(&text).is_ok(), "{text}");
                }
            }
        }
        assert_eq!(combo(0x44, false, true, false, true).as_deref(), Some("shift+super+KeyD"));
        assert_eq!(combo(0x2C, true, false, false, false).as_deref(), Some("ctrl+PrintScreen"));
    }

    #[test]
    fn typing_keys_need_a_real_modifier() {
        assert!(blocks_typing("KeyD").is_some());
        assert!(blocks_typing("shift+KeyD").is_some(), "Shift+D types D");
        assert!(blocks_typing("Space").is_some());
        assert!(blocks_typing("ctrl+shift+KeyD").is_none());
        assert!(blocks_typing("shift+super+KeyD").is_none());
        assert!(blocks_typing("PrintScreen").is_none());
        assert!(blocks_typing("shift+PrintScreen").is_none());
        assert!(blocks_typing("F9").is_none());
        assert!(blocks_typing("MediaPlayPause").is_none());
    }

    #[test]
    fn sharex_hotkeys_are_read() {
        // As in a real HotkeysConfig.json.
        assert_eq!(from_sharex("D, Shift", true).as_deref(), Some("shift+super+KeyD"));
        assert_eq!(from_sharex("PrintScreen", false).as_deref(), Some("PrintScreen"));
        assert_eq!(from_sharex("PrintScreen, Alt", false).as_deref(), Some("alt+PrintScreen"));
        assert_eq!(from_sharex("PrintScreen, Shift, Control", false).as_deref(), Some("ctrl+shift+PrintScreen"));
        assert_eq!(from_sharex("D1, Control", false).as_deref(), Some("ctrl+Digit1"));
        assert_eq!(from_sharex("Oemplus, Control, Alt", false).as_deref(), Some("ctrl+alt+Equal"));
        assert_eq!(from_sharex("None", false), None);
        assert_eq!(from_sharex("", true), None);
        assert_eq!(from_sharex("Crsel, Control", false), None);
        for t in [from_sharex("D, Shift", true), from_sharex("NumPad5, Alt", false), from_sharex("F13", false)].into_iter().flatten() {
            assert!(HotKey::from_str(&t).is_ok(), "{t}");
        }
    }

    #[test]
    fn candidates_start_with_the_preferred_keys_and_all_parse() {
        let c = candidates(&["KeyD", "Digit4"]);
        assert_eq!(c[0], "ctrl+shift+KeyD");
        assert!(c.iter().position(|x| x == "ctrl+shift+Digit4").unwrap() < c.iter().position(|x| x == "ctrl+shift+KeyA").unwrap());
        assert!(c.iter().all(|t| HotKey::from_str(t).is_ok() && blocks_typing(t).is_none()));
    }
}
