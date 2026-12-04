//! Windows' time zones (TimeZoneInfo.GetSystemTimeZones), for Task settings > Upload > Time
//! zone: their names, and what the time is in one now.

use windows::Win32::Foundation::{FILETIME, SYSTEMTIME};
use windows::Win32::System::Registry::HKEY_LOCAL_MACHINE;
use windows::Win32::System::Time::{EnumDynamicTimeZoneInformation, FileTimeToSystemTime, SystemTimeToFileTime, SystemTimeToTzSpecificLocalTimeEx, DYNAMIC_TIME_ZONE_INFORMATION};

#[derive(Clone, Debug, PartialEq)]
pub struct Zone {
    /// The key Windows knows it by ("W. Europe Standard Time"), TimeZoneInfo.Id.
    pub id: String,
    /// "(UTC+01:00) Amsterdam, Berlin, ...".
    pub display: String,
    pub standard: String,
    pub daylight: String,
    /// Minutes east of UTC without daylight saving (BaseUtcOffset).
    pub base_offset: i32,
}

fn zones_raw() -> Vec<DYNAMIC_TIME_ZONE_INFORMATION> {
    let mut out = Vec::new();
    for i in 0.. {
        let mut z = DYNAMIC_TIME_ZONE_INFORMATION::default();
        if unsafe { EnumDynamicTimeZoneInformation(i, &mut z) } != 0 {
            break;
        }
        out.push(z);
    }
    out
}

fn text(w: &[u16]) -> String {
    let n = w.iter().position(|c| *c == 0).unwrap_or(w.len());
    String::from_utf16_lossy(&w[..n])
}

/// Every time zone, in Windows' order.
pub fn zones() -> Vec<Zone> {
    zones_raw()
        .into_iter()
        .map(|z| {
            let id = text(&z.TimeZoneKeyName);
            let display = super::display::reg_string(HKEY_LOCAL_MACHINE, &format!(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Time Zones\{id}"), "Display").unwrap_or_else(|| id.clone());
            Zone { display, standard: text(&z.StandardName), daylight: text(&z.DaylightName), base_offset: -z.Bias, id }
        })
        .collect()
}

/// Minutes east of UTC in that zone right now (daylight saving included).
pub fn offset_now(id: &str) -> Option<i32> {
    let z = zones_raw().into_iter().find(|z| text(&z.TimeZoneKeyName).eq_ignore_ascii_case(id))?;
    unsafe {
        // Now as a FILETIME (100 ns since 1601), then the zone's local time, and the difference.
        let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok()?.as_secs();
        let ticks = (secs + 11_644_473_600) * 10_000_000;
        let ft = FILETIME { dwLowDateTime: ticks as u32, dwHighDateTime: (ticks >> 32) as u32 };
        let mut utc = SYSTEMTIME::default();
        FileTimeToSystemTime(&ft, &mut utc).ok()?;
        let mut local = SYSTEMTIME::default();
        SystemTimeToTzSpecificLocalTimeEx(Some(&z), &utc, &mut local).ok()?;
        let mut lf = FILETIME::default();
        SystemTimeToFileTime(&local, &mut lf).ok()?;
        let l = (lf.dwHighDateTime as u64) << 32 | lf.dwLowDateTime as u64;
        let utc_ticks = (ft.dwHighDateTime as u64) << 32 | ft.dwLowDateTime as u64;
        Some(((l as i64 - utc_ticks as i64) / 600_000_000) as i32)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn windows_lists_utc_with_no_offset() {
        let z = super::zones();
        assert!(z.len() > 50);
        let utc = z.iter().find(|z| z.id == "UTC").expect("UTC is listed");
        assert_eq!(utc.base_offset, 0);
        assert_eq!(super::offset_now("UTC"), Some(0));
        assert!(super::offset_now("Nope").is_none());
    }
}
