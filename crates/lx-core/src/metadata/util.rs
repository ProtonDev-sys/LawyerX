//! Helpers shared by the metadata readers: the .NET-compatible text formatting that
//! ShareX's output depends on (custom numeric formats, round-trip doubles, DateTime and
//! TimeSpan formats, `N0`), the text decoders, the value collector and a small buffered
//! file reader with FileStream semantics.

use std::collections::HashSet;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;

use super::MetaValue;

/// `EndOfStreamException` text thrown by `Stream.ReadExactly`.
pub(crate) const EOF_READ_EXACT: &str = "Unable to read beyond the end of the stream.";
/// Message of a parameterless `EndOfStreamException`.
pub(crate) const EOF_PLAIN: &str = "Attempted to read past the end of the stream.";

// ---------------------------------------------------------------------------------------
// Collector (MetadataCollector)
// ---------------------------------------------------------------------------------------

pub(crate) struct Collector {
    items: Vec<MetaValue>,
    keys: HashSet<(String, String, String)>,
    /// An exception the C# code would have let escape (it fails the whole read).
    pub(crate) fail: Option<String>,
}

impl Collector {
    const MAXIMUM_ENTRIES: usize = 2048;

    pub(crate) fn new() -> Self {
        Collector { items: Vec::new(), keys: HashSet::new(), fail: None }
    }

    pub(crate) fn into_items(self) -> Vec<MetaValue> {
        self.items
    }

    pub(crate) fn add(&mut self, group: &str, tag: &str, value: impl AsRef<str>) {
        if self.items.len() >= Self::MAXIMUM_ENTRIES {
            return;
        }
        let text = sanitize(value.as_ref());
        if text.is_empty() {
            return;
        }
        let key = (group.to_string(), tag.to_string(), text);
        if self.keys.insert(key.clone()) {
            self.items.push(MetaValue { group: key.0, tag: key.1, value: key.2 });
        }
    }

    /// `Add(group, tag, cond ? value : null)`.
    pub(crate) fn add_opt(&mut self, group: &str, tag: &str, value: Option<String>) {
        if let Some(value) = value {
            self.add(group, tag, value);
        }
    }

    pub(crate) fn add_size(&mut self, group: &str, width: i64, height: i64) {
        if width > 0 && height > 0 {
            self.add(group, "Image Width", format!("{width} px"));
            self.add(group, "Image Height", format!("{height} px"));
            self.add(group, "Image Size", format!("{width} x {height}"));
        }
    }

    /// `Add(group, tag, FormatDuration(seconds))`; an overflowing TimeSpan fails the read.
    pub(crate) fn add_duration(&mut self, group: &str, tag: &str, seconds: f64) {
        match format_duration(seconds) {
            Ok(text) => self.add(group, tag, text),
            Err(error) => {
                if self.fail.is_none() {
                    self.fail = Some(error);
                }
            }
        }
    }

    pub(crate) fn add_date(&mut self, group: &str, tag: &str, date: Option<DateTime>) {
        if let Some(date) = date {
            self.add(group, tag, date.format());
        }
    }
}

/// MetadataCollector.Sanitize: control and white-space runs become one space, at most 4096
/// UTF-16 units are kept, and the result is trimmed.
fn sanitize(value: &str) -> String {
    let mut out = String::with_capacity(value.len().min(4096));
    let mut units = 0usize;
    let mut previous_whitespace = false;
    for character in value.chars() {
        if character.is_whitespace() || character.is_control() {
            if !previous_whitespace {
                out.push(' ');
                units += 1;
                previous_whitespace = true;
            }
        } else {
            let width = character.len_utf16();
            if units + width > 4096 {
                // .NET keeps a lone high surrogate here; Rust strings cannot hold one.
                break;
            }
            out.push(character);
            units += width;
            previous_whitespace = false;
        }
        if units == 4096 {
            break;
        }
    }
    out.trim().to_string()
}

// ---------------------------------------------------------------------------------------
// Number formatting (InvariantCulture)
// ---------------------------------------------------------------------------------------

/// Digits of |value| at 15 significant digits (what .NET custom formats start from),
/// without trailing zeros, and the scale (value = 0.d1d2... x 10^scale).
fn digits15(value: f64) -> (Vec<u8>, i32) {
    if value == 0.0 {
        return (Vec::new(), 0);
    }
    let text = format!("{:.14e}", value.abs());
    split_exp(&text)
}

/// Shortest round-trip digits of |value| and the scale.
fn digits_shortest(value: f64) -> (Vec<u8>, i32) {
    if value == 0.0 {
        return (Vec::new(), 0);
    }
    let text = format!("{:e}", value.abs());
    split_exp(&text)
}

fn split_exp(text: &str) -> (Vec<u8>, i32) {
    let (mantissa, exponent) = text.split_once('e').unwrap_or((text, "0"));
    let exponent: i32 = exponent.parse().unwrap_or(0);
    let mut digits: Vec<u8> = mantissa.bytes().filter(u8::is_ascii_digit).map(|b| b - b'0').collect();
    while digits.last() == Some(&0) {
        digits.pop();
    }
    while digits.first() == Some(&0) {
        digits.remove(0);
    }
    (digits, exponent + 1)
}

/// .NET custom numeric format such as `0.##`, `0.0#`, `00.###` or `0`: `int_min` zeros
/// before the point, `frac_min` zeros and `frac_max - frac_min` hashes after it. Rounds
/// half away from zero on the 15-digit decimal, as .NET does.
pub(crate) fn fixed(value: f64, int_min: usize, frac_min: usize, frac_max: usize) -> String {
    if value.is_nan() {
        return "NaN".into();
    }
    if value.is_infinite() {
        return if value > 0.0 { "Infinity".into() } else { "-Infinity".into() };
    }
    // .NET keeps the sign of a negative double that rounds to zero (and of -0.0): "-0".
    let negative = value.is_sign_negative();
    let (digits, scale) = round_digits(value, frac_max);
    let mut out = String::new();
    if negative {
        out.push('-');
    }
    let mut integer = String::new();
    for index in 0..scale.max(0) as usize {
        integer.push((b'0' + digits.get(index).copied().unwrap_or(0)) as char);
    }
    while integer.len() < int_min {
        integer.insert(0, '0');
    }
    out.push_str(&integer);
    let mut fraction = String::new();
    for k in 0..frac_max as i32 {
        let index = scale + k;
        let digit = if index >= 0 { digits.get(index as usize).copied().unwrap_or(0) } else { 0 };
        fraction.push((b'0' + digit) as char);
    }
    while fraction.len() > frac_min && fraction.ends_with('0') {
        fraction.pop();
    }
    if !fraction.is_empty() {
        out.push('.');
        out.push_str(&fraction);
    }
    out
}

/// Number.RoundNumber at `decimals` places (empty digits mean zero).
fn round_digits(value: f64, decimals: usize) -> (Vec<u8>, i32) {
    let (mut digits, mut scale) = digits15(value);
    let position = scale + decimals as i32;
    if position < 0 {
        digits.clear();
    } else {
        let position = position as usize;
        if position < digits.len() {
            let up = digits[position] >= 5;
            digits.truncate(position);
            if up {
                let mut index = position;
                while index > 0 && digits[index - 1] == 9 {
                    index -= 1;
                }
                digits.truncate(index);
                if index > 0 {
                    digits[index - 1] += 1;
                } else {
                    scale += 1;
                    digits = vec![1];
                }
            }
        }
        while digits.last() == Some(&0) {
            digits.pop();
        }
    }
    if digits.is_empty() {
        scale = 0;
    }
    (digits, scale)
}

/// `0.###`-style shorthand.
pub(crate) fn fmt3(value: f64) -> String {
    fixed(value, 1, 0, 3)
}

/// `{value:+0.###;-0.###;0}`.
pub(crate) fn signed3(value: f64) -> String {
    if value.is_nan() {
        return "NaN".into();
    }
    if value.is_infinite() {
        return if value > 0.0 { "+Infinity".into() } else { "-Infinity".into() };
    }
    let (digits, _) = round_digits(value, 3);
    if digits.is_empty() {
        return "0".into();
    }
    let magnitude = fixed(value.abs(), 1, 0, 3);
    if value > 0.0 { format!("+{magnitude}") } else { format!("-{magnitude}") }
}

/// `double.ToString(InvariantCulture)`: shortest round-trip, scientific below 1E-04 and from 1E+17.
pub(crate) fn round_trip(value: f64) -> String {
    if value.is_nan() {
        return "NaN".into();
    }
    if value.is_infinite() {
        return if value > 0.0 { "Infinity".into() } else { "-Infinity".into() };
    }
    if value == 0.0 {
        return if value.is_sign_negative() { "-0".into() } else { "0".into() };
    }
    let (digits, scale) = digits_shortest(value);
    let count = digits.len() as i32;
    let mut out = String::new();
    if value < 0.0 {
        out.push('-');
    }
    let digit = |index: i32| -> char {
        (b'0' + if index >= 0 { digits.get(index as usize).copied().unwrap_or(0) } else { 0 }) as char
    };
    if scale > count.max(17) || scale < -3 {
        out.push(digit(0));
        if count > 1 {
            out.push('.');
            for index in 1..count {
                out.push(digit(index));
            }
        }
        let exponent = scale - 1;
        out.push('E');
        out.push(if exponent < 0 { '-' } else { '+' });
        out.push_str(&format!("{:02}", exponent.abs()));
    } else if scale <= 0 {
        out.push_str("0.");
        for _ in 0..-scale {
            out.push('0');
        }
        for index in 0..count {
            out.push(digit(index));
        }
    } else {
        for index in 0..scale {
            out.push(digit(index));
        }
        if count > scale {
            out.push('.');
            for index in scale..count {
                out.push(digit(index));
            }
        }
    }
    out
}

/// `{value:N0}` for integers.
pub(crate) fn n0(value: i128) -> String {
    let digits = value.unsigned_abs().to_string();
    let mut out = String::new();
    for (index, character) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            out.push(',');
        }
        out.push(character);
    }
    if value < 0 { format!("-{out}") } else { out }
}

/// `Math.Round(double)` (banker's rounding).
pub(crate) fn round_even(value: f64) -> f64 {
    value.round_ties_even()
}

/// `(int)double` on .NET 9+ (saturating, NaN becomes 0).
pub(crate) fn to_int(value: f64) -> i32 {
    value as i32
}

// ---------------------------------------------------------------------------------------
// Date and time
// ---------------------------------------------------------------------------------------

pub(crate) const TICKS_PER_SECOND: i64 = 10_000_000;
const TICKS_PER_DAY: i64 = 864_000_000_000;
const UNIX_EPOCH_TICKS: i64 = 621_355_968_000_000_000;
const MAX_TICKS: i64 = 3_155_378_975_999_999_999;

#[derive(Clone, Copy, Debug)]
pub(crate) enum DateKind {
    Utc,
    /// Local time at the given UTC offset in seconds.
    Local(i32),
}

/// A .NET DateTime: ticks since 0001-01-01 plus its kind.
#[derive(Clone, Copy, Debug)]
pub(crate) struct DateTime {
    pub(crate) ticks: i64,
    pub(crate) kind: DateKind,
}

impl DateTime {
    /// `new DateTime(y, M, d, h, m, s, DateTimeKind.Utc)`; None where .NET throws.
    pub(crate) fn utc(year: i64, month: i64, day: i64, hour: i64, minute: i64, second: i64) -> Option<DateTime> {
        if !(1..=9999).contains(&year) || !(1..=12).contains(&month) {
            return None;
        }
        if day < 1 || day > days_in_month(year, month) {
            return None;
        }
        if !(0..24).contains(&hour) || !(0..60).contains(&minute) || !(0..60).contains(&second) {
            return None;
        }
        let days = days_from_civil(year, month, day) + UNIX_EPOCH_TICKS / TICKS_PER_DAY;
        let ticks = days * TICKS_PER_DAY + (hour * 3600 + minute * 60 + second) * TICKS_PER_SECOND;
        Some(DateTime { ticks, kind: DateKind::Utc })
    }

    /// `epoch.AddTicks(delta)`; None when out of range.
    pub(crate) fn add_ticks(self, delta: i64) -> Option<DateTime> {
        let ticks = self.ticks.checked_add(delta)?;
        if !(0..=MAX_TICKS).contains(&ticks) {
            return None;
        }
        Some(DateTime { ticks, kind: self.kind })
    }

    /// Local time of a file timestamp (Unix seconds and nanoseconds).
    pub(crate) fn local_from_unix(seconds: i64, nanos: u32, offset: i32) -> Option<DateTime> {
        let ticks = (seconds + offset as i64)
            .checked_mul(TICKS_PER_SECOND)?
            .checked_add(UNIX_EPOCH_TICKS + nanos as i64 / 100)?;
        if !(0..=MAX_TICKS).contains(&ticks) {
            return None;
        }
        Some(DateTime { ticks, kind: DateKind::Local(offset) })
    }

    /// `ToString("yyyy-MM-dd HH:mm:ss.fff K", InvariantCulture)`.
    pub(crate) fn format(&self) -> String {
        let days = self.ticks.div_euclid(TICKS_PER_DAY);
        let rest = self.ticks.rem_euclid(TICKS_PER_DAY);
        let (year, month, day) = civil_from_days(days - UNIX_EPOCH_TICKS / TICKS_PER_DAY);
        let seconds = rest / TICKS_PER_SECOND;
        let millis = (rest % TICKS_PER_SECOND) / 10_000;
        let suffix = match self.kind {
            DateKind::Utc => "Z".to_string(),
            DateKind::Local(offset) => {
                let sign = if offset < 0 { '-' } else { '+' };
                let minutes = offset.unsigned_abs() / 60;
                format!("{sign}{:02}:{:02}", minutes / 60, minutes % 60)
            }
        };
        format!(
            "{year:04}-{month:02}-{day:02} {:02}:{:02}:{:02}.{millis:03} {suffix}",
            seconds / 3600,
            (seconds / 60) % 60,
            seconds % 60
        )
    }
}

fn is_leap(year: i64) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

fn days_in_month(year: i64, month: i64) -> i64 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        _ if is_leap(year) => 29,
        _ => 28,
    }
}

/// Days since 1970-01-01 (proleptic Gregorian).
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + if month <= 2 { 1 } else { 0 };
    (year, month, day)
}

/// `TimeSpan.FromSeconds(seconds).ToString(seconds >= 3600 ? @"h\:mm\:ss\.fff" : @"m\:ss\.fff")`.
pub(crate) fn format_duration(seconds: f64) -> Result<String, String> {
    if seconds.is_nan() {
        return Err("TimeSpan does not accept floating point Not-a-Number values.".into());
    }
    let ticks = seconds * TICKS_PER_SECOND as f64;
    const LIMIT: f64 = 9_223_372_036_854_775_808.0;
    if ticks > LIMIT || ticks < -LIMIT {
        return Err("TimeSpan overflowed because the duration is too long.".into());
    }
    let ticks = if ticks == LIMIT { i64::MAX } else { ticks as i64 };
    let magnitude = ticks.unsigned_abs();
    let fraction = (magnitude % TICKS_PER_SECOND as u64) / 10_000;
    let total_seconds = magnitude / TICKS_PER_SECOND as u64;
    let secs = total_seconds % 60;
    let minutes = (total_seconds / 60) % 60;
    let hours = (total_seconds / 3600) % 24;
    Ok(if seconds >= 3600.0 {
        format!("{hours}:{minutes:02}:{secs:02}.{fraction:03}")
    } else {
        format!("{minutes}:{secs:02}.{fraction:03}")
    })
}

// ---------------------------------------------------------------------------------------
// Text decoders
// ---------------------------------------------------------------------------------------

/// `Encoding.ASCII.GetString`: bytes above 0x7F become '?'.
pub(crate) fn ascii(bytes: &[u8]) -> String {
    bytes.iter().map(|&b| if b < 0x80 { b as char } else { '?' }).collect()
}

/// `Encoding.Latin1.GetString`.
pub(crate) fn latin1(bytes: &[u8]) -> String {
    bytes.iter().map(|&b| b as char).collect()
}

/// Strict UTF-8, falling back to Latin-1 when the bytes are not valid UTF-8.
pub(crate) fn utf8_or_latin1(bytes: &[u8]) -> String {
    match std::str::from_utf8(bytes) {
        Ok(text) => text.to_string(),
        Err(_) => latin1(bytes),
    }
}

/// `Encoding.UTF8.GetString` (invalid sequences become U+FFFD).
pub(crate) fn utf8_lossy(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// `Encoding.Unicode.GetString` (UTF-16 LE).
pub(crate) fn utf16le(bytes: &[u8]) -> String {
    utf16(bytes, u16::from_le_bytes)
}

/// `Encoding.BigEndianUnicode.GetString`.
pub(crate) fn utf16be(bytes: &[u8]) -> String {
    utf16(bytes, u16::from_be_bytes)
}

fn utf16(bytes: &[u8], read: fn([u8; 2]) -> u16) -> String {
    let units: Vec<u16> = bytes.chunks_exact(2).map(|pair| read([pair[0], pair[1]])).collect();
    let mut text = String::from_utf16_lossy(&units);
    if bytes.len() % 2 == 1 {
        text.push('\u{FFFD}');
    }
    text
}

/// `span.TrimEnd((byte)0)`.
pub(crate) fn trim_zero_bytes(bytes: &[u8]) -> &[u8] {
    let mut end = bytes.len();
    while end > 0 && bytes[end - 1] == 0 {
        end -= 1;
    }
    &bytes[..end]
}

/// `string.TrimEnd(chars)`.
pub(crate) fn trim_end_chars(text: &str, chars: &[char]) -> String {
    text.trim_end_matches(|c| chars.contains(&c)).to_string()
}

/// The image readers' DecodeText: trailing NULs trimmed, strict UTF-8 or Latin-1.
pub(crate) fn decode_text(bytes: &[u8]) -> String {
    utf8_or_latin1(trim_zero_bytes(bytes))
}

/// `Convert.ToHexString`.
pub(crate) fn hex_upper(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02X}")).collect()
}

/// `new Guid(bytes).ToString()`.
pub(crate) fn guid_string(bytes: &[u8]) -> String {
    format!(
        "{:08x}-{:04x}-{:04x}-{}-{}",
        le32(bytes, 0),
        le16(bytes, 4),
        le16(bytes, 6),
        bytes[8..10].iter().map(|b| format!("{b:02x}")).collect::<String>(),
        bytes[10..16].iter().map(|b| format!("{b:02x}")).collect::<String>()
    )
}

// ---------------------------------------------------------------------------------------
// Binary primitives (callers check bounds, as BinaryPrimitives would throw)
// ---------------------------------------------------------------------------------------

pub(crate) fn be16(d: &[u8], o: usize) -> u16 {
    u16::from_be_bytes([d[o], d[o + 1]])
}
pub(crate) fn be32(d: &[u8], o: usize) -> u32 {
    u32::from_be_bytes([d[o], d[o + 1], d[o + 2], d[o + 3]])
}
pub(crate) fn be64(d: &[u8], o: usize) -> u64 {
    u64::from_be_bytes(d[o..o + 8].try_into().unwrap())
}
pub(crate) fn le16(d: &[u8], o: usize) -> u16 {
    u16::from_le_bytes([d[o], d[o + 1]])
}
pub(crate) fn le32(d: &[u8], o: usize) -> u32 {
    u32::from_le_bytes([d[o], d[o + 1], d[o + 2], d[o + 3]])
}
pub(crate) fn le64(d: &[u8], o: usize) -> u64 {
    u64::from_le_bytes(d[o..o + 8].try_into().unwrap())
}

// ---------------------------------------------------------------------------------------
// File access
// ---------------------------------------------------------------------------------------

pub(crate) fn io_err(error: std::io::Error) -> String {
    error.to_string()
}

/// `Path.GetExtension` of the file name: from the last '.', or empty when the name ends
/// with '.' or has none (".gitignore" is all extension).
pub(crate) fn extension(path: &Path) -> String {
    let name = file_name(path);
    match name.rfind('.') {
        Some(index) if index + 1 < name.len() => name[index..].to_string(),
        _ => String::new(),
    }
}

pub(crate) fn file_name(path: &Path) -> String {
    path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default()
}

/// A buffered file with FileStream-like semantics: the position may pass the end, reads
/// past the end return nothing, and `read_exact` fails at the end.
pub(crate) struct Src {
    file: File,
    len: u64,
    pos: u64,
    buf: Vec<u8>,
    start: u64,
}

impl Src {
    const BUFFER: usize = 64 * 1024;

    pub(crate) fn open(path: &Path) -> Result<Src, String> {
        Self::wrap(File::open(path).map_err(io_err)?)
    }

    pub(crate) fn open_rw(path: &Path) -> Result<Src, String> {
        Self::wrap(File::options().read(true).write(true).open(path).map_err(io_err)?)
    }

    fn wrap(file: File) -> Result<Src, String> {
        let len = file.metadata().map_err(io_err)?.len();
        Ok(Src { file, len, pos: 0, buf: Vec::new(), start: 0 })
    }

    pub(crate) fn len(&self) -> u64 {
        self.len
    }

    pub(crate) fn pos(&self) -> u64 {
        self.pos
    }

    pub(crate) fn set_pos(&mut self, pos: u64) {
        self.pos = pos;
    }

    pub(crate) fn skip(&mut self, count: u64) {
        self.pos = self.pos.saturating_add(count);
    }

    fn fill(&mut self) -> Result<(), String> {
        self.buf.clear();
        self.start = self.pos;
        if self.pos >= self.len {
            return Ok(());
        }
        self.file.seek(SeekFrom::Start(self.pos)).map_err(io_err)?;
        self.buf.resize(Self::BUFFER, 0);
        let mut filled = 0;
        while filled < self.buf.len() {
            let read = self.file.read(&mut self.buf[filled..]).map_err(io_err)?;
            if read == 0 {
                break;
            }
            filled += read;
        }
        self.buf.truncate(filled);
        Ok(())
    }

    fn buffered(&self) -> Option<&[u8]> {
        if self.pos >= self.start && self.pos < self.start + self.buf.len() as u64 {
            Some(&self.buf[(self.pos - self.start) as usize..])
        } else {
            None
        }
    }

    /// `ReadByte`: None at the end.
    pub(crate) fn read_byte(&mut self) -> Result<Option<u8>, String> {
        if self.buffered().is_none() {
            self.fill()?;
        }
        match self.buffered() {
            Some(rest) => {
                let value = rest[0];
                self.pos += 1;
                Ok(Some(value))
            }
            None => Ok(None),
        }
    }

    /// `Read`: as many bytes as are available, up to `out.len()`.
    pub(crate) fn read(&mut self, out: &mut [u8]) -> Result<usize, String> {
        let mut done = 0;
        while done < out.len() {
            if self.buffered().is_none() {
                self.fill()?;
            }
            let Some(rest) = self.buffered() else { break };
            let count = rest.len().min(out.len() - done);
            out[done..done + count].copy_from_slice(&rest[..count]);
            done += count;
            self.pos += count as u64;
        }
        Ok(done)
    }

    /// `ReadExactly`.
    pub(crate) fn read_exact(&mut self, out: &mut [u8]) -> Result<(), String> {
        if self.read(out)? == out.len() { Ok(()) } else { Err(EOF_READ_EXACT.into()) }
    }

    /// The readers' `TryReadExactly`.
    pub(crate) fn try_read_exact(&mut self, out: &mut [u8]) -> Result<bool, String> {
        Ok(self.read(out)? == out.len())
    }

    pub(crate) fn read_vec(&mut self, count: usize) -> Result<Vec<u8>, String> {
        let mut data = vec![0u8; count];
        self.read_exact(&mut data)?;
        Ok(data)
    }

    pub(crate) fn write_at(&mut self, pos: u64, data: &[u8]) -> Result<(), String> {
        self.buf.clear();
        self.file.seek(SeekFrom::Start(pos)).map_err(io_err)?;
        self.file.write_all(data).map_err(io_err)?;
        self.pos = pos + data.len() as u64;
        self.len = self.len.max(self.pos);
        Ok(())
    }

    /// `WriteZeros` at `pos`.
    pub(crate) fn write_zeros(&mut self, pos: u64, count: u64) -> Result<(), String> {
        self.buf.clear();
        self.file.seek(SeekFrom::Start(pos)).map_err(io_err)?;
        let zeros = vec![0u8; Self::BUFFER];
        let mut left = count;
        while left > 0 {
            let chunk = left.min(zeros.len() as u64) as usize;
            self.file.write_all(&zeros[..chunk]).map_err(io_err)?;
            left -= chunk as u64;
        }
        self.pos = pos + count;
        self.len = self.len.max(self.pos);
        Ok(())
    }

    /// `Flush(true)`.
    pub(crate) fn sync(&mut self) -> Result<(), String> {
        self.file.flush().map_err(io_err)?;
        self.file.sync_all().map_err(io_err)
    }
}
