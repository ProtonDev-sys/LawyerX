//! Notification sounds (Helpers.PlaySoundSync / PlaySoundAsync): a WAV kept in the program,
//! or a sound file the user chose. Neither waits for the sound to end.

use windows::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_FILENAME, SND_MEMORY, SND_NODEFAULT};

/// A WAV from the program's own data (it lives as long as the program).
pub fn play_wav(wav: &'static [u8]) {
    unsafe {
        let _ = PlaySoundW(windows::core::PCWSTR(wav.as_ptr() as *const u16), None, SND_MEMORY | SND_ASYNC | SND_NODEFAULT);
    }
}

/// A sound file; nothing (not the system's default sound) when it cannot be played.
pub fn play_file(path: &std::path::Path) {
    let wide = super::wide(&path.to_string_lossy());
    unsafe {
        let _ = PlaySoundW(windows::core::PCWSTR(wide.as_ptr()), None, SND_FILENAME | SND_ASYNC | SND_NODEFAULT);
    }
}
