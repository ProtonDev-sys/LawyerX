//! Records one keyboard shortcut for the hotkey settings.
//!
//! A window only sees a key press that no program has claimed: once any program (ShareX,
//! LawyerX itself) has registered Win+Shift+D as a hotkey, Windows hands that press to
//! the program and the settings window never sees it. So while a shortcut is being
//! recorded, a low-level keyboard hook reads every key first, including Win, and keeps
//! them from reaching anything else. The hook exists only between `start` and `stop`.

use std::sync::Mutex;
use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
use windows::Win32::UI::WindowsAndMessaging::{CallNextHookEx, SetWindowsHookExW, UnhookWindowsHookEx, HC_ACTION, HHOOK, KBDLLHOOKSTRUCT, WH_KEYBOARD_LL, WM_KEYDOWN, WM_SYSKEYDOWN};

/// Modifier keys held down.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Mods {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    pub win: bool,
}

impl Mods {
    pub fn any(&self) -> bool {
        self.ctrl || self.shift || self.alt || self.win
    }
}

struct State {
    hook: isize,
    /// Left and right Ctrl, Shift, Alt, Win.
    held: [bool; 8],
    /// Keys whose key-down was seen (Print Screen sends only a key-up).
    down: [bool; 256],
    result: Option<(u32, Mods)>,
    wake: Box<dyn Fn() + Send>,
}

impl State {
    fn mods(&self) -> Mods {
        let h = &self.held;
        Mods { ctrl: h[0] || h[1], shift: h[2] || h[3], alt: h[4] || h[5], win: h[6] || h[7] }
    }
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

/// Index into `State::held` for a modifier's virtual-key code.
fn modifier_slot(vk: u32) -> Option<usize> {
    Some(match vk {
        0xA2 => 0, // left Ctrl
        0xA3 => 1,
        0xA0 => 2, // left Shift
        0xA1 => 3,
        0xA4 => 4, // left Alt
        0xA5 => 5,
        0x5B => 6, // left Win
        0x5C => 7,
        _ => return None,
    })
}

unsafe extern "system" fn hook_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        let k = &*(lparam.0 as *const KBDLLHOOKSTRUCT);
        let down = matches!(wparam.0 as u32, WM_KEYDOWN | WM_SYSKEYDOWN);
        let vk = k.vkCode;
        let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(s) = guard.as_mut() {
            if let Some(i) = modifier_slot(vk) {
                s.held[i] = down;
                (s.wake)();
                // A modifier's release is let through: if its press reached Windows
                // before recording began, Windows must see it let go.
                if !down {
                    drop(guard);
                    return CallNextHookEx(None, code, wparam, lparam);
                }
            } else if s.result.is_none() && vk < 256 {
                let slot = vk as usize;
                if down {
                    s.down[slot] = true;
                    s.result = Some((vk, s.mods()));
                    (s.wake)();
                } else if vk == 0x2C && !s.down[slot] {
                    // Print Screen sends only a key-up. Any other key-up without its key-down
                    // is the end of a press that began before recording (the Enter or Space
                    // that started it), so it is let through, not recorded.
                    s.result = Some((vk, s.mods()));
                    (s.wake)();
                }
            }
            // A key-up whose key-down Windows saw must reach Windows, or it stays down.
            if !down && vk < 256 && !s.down[vk as usize] && vk != 0x2C {
                drop(guard);
                return CallNextHookEx(None, code, wparam, lparam);
            }
            // Everything else is kept from other programs while recording.
            return LRESULT(1);
        }
    }
    CallNextHookEx(None, code, wparam, lparam)
}

/// Starts recording. `wake` is called (on this thread) whenever something changed, so the
/// caller can wake its event loop. Call from a thread that pumps messages.
pub fn start(wake: impl Fn() + Send + 'static) -> bool {
    stop();
    let held = [0xA2, 0xA3, 0xA0, 0xA1, 0xA4, 0xA5, 0x5B, 0x5C].map(|vk| unsafe { GetAsyncKeyState(vk) } as u16 & 0x8000 != 0);
    let hook = match unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook_proc), None, 0) } {
        Ok(h) => h,
        Err(e) => {
            log::warn!("hotkey recording: keyboard hook unavailable ({e})");
            return false;
        }
    };
    *STATE.lock().unwrap_or_else(|e| e.into_inner()) = Some(State { hook: hook.0 as isize, held, down: [false; 256], result: None, wake: Box::new(wake) });
    true
}

/// Stops recording and removes the hook.
pub fn stop() {
    let state = STATE.lock().unwrap_or_else(|e| e.into_inner()).take();
    if let Some(s) = state {
        unsafe {
            let _ = UnhookWindowsHookEx(HHOOK(s.hook as *mut _));
        }
    }
}

pub fn active() -> bool {
    STATE.lock().unwrap_or_else(|e| e.into_inner()).is_some()
}

/// The modifiers held right now (for showing "Ctrl + Shift + ..." while recording).
pub fn held() -> Mods {
    STATE.lock().unwrap_or_else(|e| e.into_inner()).as_ref().map(|s| s.mods()).unwrap_or_default()
}

/// The key pressed (virtual-key code) and the modifiers held with it, once. Recording
/// continues until `stop`: a refused key can simply be followed by another.
pub fn take() -> Option<(u32, Mods)> {
    STATE.lock().unwrap_or_else(|e| e.into_inner()).as_mut().and_then(|s| s.result.take())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modifier_slots_cover_both_sides() {
        let mut s = State { hook: 0, held: [false; 8], down: [false; 256], result: None, wake: Box::new(|| {}) };
        for vk in [0xA2, 0xA0, 0xA4, 0x5C] {
            s.held[modifier_slot(vk).unwrap()] = true;
        }
        assert_eq!(s.mods(), Mods { ctrl: true, shift: true, alt: true, win: true });
        assert_eq!(modifier_slot(0x44), None);
    }
}
