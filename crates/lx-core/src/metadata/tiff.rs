//! TiffMetadataReader (TIFF files and EXIF blocks) and IccMetadataReader.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use super::util::{
    ascii, be16, be32, decode_text, fixed, fmt3, latin1, n0, round_even, signed3, to_int, trim_end_chars, utf16be,
    utf16le, Collector, DateTime,
};
use super::xmp;

const MAXIMUM_TIFF_READ_SIZE: u64 = 256 * 1024 * 1024;

/// TiffMetadataReader.ReadFile.
pub(crate) fn read_file(path: &Path, metadata: &mut Collector) -> Result<(), String> {
    let length = std::fs::metadata(path).map_err(super::util::io_err)?.len();
    if length > MAXIMUM_TIFF_READ_SIZE {
        metadata.add("TIFF", "Metadata Notice", "The TIFF is too large for the built-in metadata reader.");
        return Ok(());
    }
    let data = std::fs::read(path).map_err(super::util::io_err)?;
    read(&data, metadata, "TIFF");
    Ok(())
}

/// TiffMetadataReader.Read.
pub(crate) fn read(data: &[u8], metadata: &mut Collector, root_group: &str) {
    if data.len() < 8 {
        return;
    }
    let little_endian = match &data[..2] {
        b"II" => true,
        b"MM" => false,
        _ => return,
    };
    let mut parser = TiffParser { data, little_endian, visited: HashSet::new(), gps: HashMap::new() };
    parser.read(metadata, root_group);
}

#[derive(Clone)]
enum Raw {
    Bytes(Vec<u8>),
    Text(String),
    Unsigned(Vec<u64>),
    Signed(Vec<i64>),
    Real(Vec<f64>),
}

impl Raw {
    fn numbers(&self) -> Option<Vec<f64>> {
        match self {
            Raw::Real(values) => Some(values.clone()),
            Raw::Unsigned(values) => Some(values.iter().map(|&v| v as f64).collect()),
            Raw::Signed(values) => Some(values.iter().map(|&v| v as f64).collect()),
            _ => None,
        }
    }
}

struct TiffParser<'a> {
    data: &'a [u8],
    little_endian: bool,
    visited: HashSet<u32>,
    gps: HashMap<u16, Raw>,
}

impl TiffParser<'_> {
    fn read(&mut self, metadata: &mut Collector, root_group: &str) {
        if self.u16(2) != 42 {
            return;
        }
        let first = self.u32(4);
        metadata.add(
            root_group,
            "Byte Order",
            if self.little_endian { "Little-endian (Intel)" } else { "Big-endian (Motorola)" },
        );
        let next = self.read_ifd(first, root_group, 0, metadata);
        if next > 0 {
            self.read_ifd(next, "Thumbnail", 0, metadata);
        }
        self.add_gps_position(metadata);
    }

    fn read_ifd(&mut self, offset: u32, group: &str, depth: i32, metadata: &mut Collector) -> u32 {
        if depth > 8 || offset as i64 > self.data.len() as i64 - 2 || !self.visited.insert(offset) {
            return 0;
        }
        let mut position = offset as usize;
        let count = self.u16(position).min(4096) as usize;
        position += 2;
        if position + count * 12 > self.data.len() {
            return 0;
        }

        let mut children: Vec<(String, u32)> = Vec::new();
        for _ in 0..count {
            let entry = position;
            position += 12;
            let tag = self.u16(entry);
            let kind = self.u16(entry + 2);
            let value_count = self.u32(entry + 4);
            let Some(raw) = self.read_value(entry, kind, value_count) else { continue };

            if tag == 0x8769 {
                if let Some(child) = offset_of(&raw) {
                    children.push(("EXIF".into(), child));
                    continue;
                }
            }
            if tag == 0x8825 {
                if let Some(child) = offset_of(&raw) {
                    children.push(("GPS".into(), child));
                    continue;
                }
            }
            if tag == 0xA005 {
                if let Some(child) = offset_of(&raw) {
                    children.push(("Interoperability".into(), child));
                    continue;
                }
            }
            if tag == 0x014A {
                if let Raw::Unsigned(values) = &raw {
                    let mut child = 1;
                    for &value in values.iter().take(16) {
                        if value <= u32::MAX as u64 {
                            children.push((format!("SubIFD {child}"), value as u32));
                            child += 1;
                        }
                    }
                    continue;
                }
            }

            if group == "GPS" {
                self.gps.insert(tag, raw.clone());
            }

            if tag == 0x02BC {
                if let Raw::Bytes(bytes) = &raw {
                    xmp::read(bytes, metadata);
                    continue;
                }
            }
            if tag == 0x8773 {
                if let Raw::Bytes(bytes) = &raw {
                    read_icc(bytes, metadata);
                    continue;
                }
            }

            let Some(name) = tag_name(group, tag) else { continue };
            if let Some(value) = format_value(group, tag, &raw) {
                metadata.add(group, name, value);
            }
        }

        for (child_group, child_offset) in children {
            self.read_ifd(child_offset, &child_group, depth + 1, metadata);
        }

        let next = offset as usize + 2 + count * 12;
        if next as i64 <= self.data.len() as i64 - 4 { self.u32(next) } else { 0 }
    }

    fn read_value(&self, entry: usize, kind: u16, count: u32) -> Option<Raw> {
        let size: u64 = match kind {
            1 | 2 | 6 | 7 => 1,
            3 | 8 => 2,
            4 | 9 | 11 | 13 => 4,
            5 | 10 | 12 => 8,
            _ => 0,
        };
        if size == 0 || count == 0 || count > 1_000_000 {
            return None;
        }
        let byte_count = size * count as u64;
        if byte_count > 32 * 1024 * 1024 {
            return None;
        }
        let value_offset = if byte_count <= 4 { entry as u64 + 8 } else { self.u32(entry + 8) as u64 };
        if value_offset + byte_count > self.data.len() as u64 {
            return None;
        }
        let o = value_offset as usize;
        let n = count as usize;
        let bytes = &self.data[o..o + byte_count as usize];
        Some(match kind {
            1 | 6 | 7 => Raw::Bytes(bytes.to_vec()),
            2 => Raw::Text(decode_text(bytes)),
            3 | 13 => Raw::Unsigned((0..n).map(|i| self.u16(o + i * 2) as u64).collect()),
            4 => Raw::Unsigned((0..n).map(|i| self.u32(o + i * 4) as u64).collect()),
            5 => Raw::Real(
                (0..n)
                    .map(|i| {
                        let numerator = self.u32(o + i * 8);
                        let denominator = self.u32(o + i * 8 + 4);
                        if denominator == 0 { f64::NAN } else { numerator as f64 / denominator as f64 }
                    })
                    .collect(),
            ),
            8 => Raw::Signed((0..n).map(|i| self.u16(o + i * 2) as i16 as i64).collect()),
            9 => Raw::Signed((0..n).map(|i| self.u32(o + i * 4) as i32 as i64).collect()),
            10 => Raw::Real(
                (0..n)
                    .map(|i| {
                        let numerator = self.u32(o + i * 8) as i32;
                        let denominator = self.u32(o + i * 8 + 4) as i32;
                        if denominator == 0 { f64::NAN } else { numerator as f64 / denominator as f64 }
                    })
                    .collect(),
            ),
            11 => Raw::Real((0..n).map(|i| f32::from_bits(self.u32(o + i * 4)) as f64).collect()),
            12 => Raw::Real(
                (0..n)
                    .map(|i| {
                        let high = self.u32(o + i * 8) as u64;
                        let low = self.u32(o + i * 8 + 4) as u64;
                        f64::from_bits(if self.little_endian { (low << 32) | high } else { (high << 32) | low })
                    })
                    .collect(),
            ),
            _ => return None,
        })
    }

    fn add_gps_position(&self, metadata: &mut Collector) {
        let Some(latitude_ref) = gps_string(&self.gps, 0x0001) else { return };
        let Some(latitude) = gps_numbers(&self.gps, 0x0002) else { return };
        if latitude.len() < 3 {
            return;
        }
        let Some(longitude_ref) = gps_string(&self.gps, 0x0003) else { return };
        let Some(longitude) = gps_numbers(&self.gps, 0x0004) else { return };
        if longitude.len() < 3 {
            return;
        }
        let mut latitude_value = latitude[0] + latitude[1] / 60.0 + latitude[2] / 3600.0;
        let mut longitude_value = longitude[0] + longitude[1] / 60.0 + longitude[2] / 3600.0;
        if latitude_ref.eq_ignore_ascii_case("S") {
            latitude_value = -latitude_value;
        }
        if longitude_ref.eq_ignore_ascii_case("W") {
            longitude_value = -longitude_value;
        }
        let lat = fixed(latitude_value, 1, 0, 6);
        let lon = fixed(longitude_value, 1, 0, 6);
        metadata.add("GPS", "GPS Position", format!("{lat}, {lon}"));
        metadata.add(
            "GPS",
            "Map",
            format!("https://www.openstreetmap.org/?mlat={lat}&mlon={lon}#map=16/{lat}/{lon}"),
        );
    }

    fn u16(&self, offset: usize) -> u16 {
        let bytes = [self.data[offset], self.data[offset + 1]];
        if self.little_endian { u16::from_le_bytes(bytes) } else { u16::from_be_bytes(bytes) }
    }

    fn u32(&self, offset: usize) -> u32 {
        let bytes = [self.data[offset], self.data[offset + 1], self.data[offset + 2], self.data[offset + 3]];
        if self.little_endian { u32::from_le_bytes(bytes) } else { u32::from_be_bytes(bytes) }
    }
}

fn offset_of(raw: &Raw) -> Option<u32> {
    match raw {
        Raw::Unsigned(values) if !values.is_empty() && values[0] <= u32::MAX as u64 => Some(values[0] as u32),
        _ => None,
    }
}

fn gps_string(values: &HashMap<u16, Raw>, tag: u16) -> Option<String> {
    let text = match values.get(&tag)? {
        Raw::Text(text) => text.clone(),
        Raw::Bytes(bytes) => decode_text(bytes),
        _ => String::new(),
    };
    if text.is_empty() { None } else { Some(text) }
}

fn gps_numbers(values: &HashMap<u16, Raw>, tag: u16) -> Option<Vec<f64>> {
    let numbers = values.get(&tag)?.numbers().unwrap_or_default();
    if numbers.is_empty() { None } else { Some(numbers) }
}

fn format_value(group: &str, tag: u16, raw: &Raw) -> Option<String> {
    let bytes = match raw {
        Raw::Text(text) => return Some(text.clone()),
        Raw::Bytes(bytes) => Some(bytes),
        _ => None,
    };
    if let Some(bytes) = bytes {
        return Some(if (0x9C9B..=0x9C9F).contains(&tag) {
            trim_end_chars(&utf16le(bytes), &['\0'])
        } else if tag == 0x9286 {
            decode_user_comment(bytes)
        } else if tag == 0x927C {
            format!("{} bytes", n0(bytes.len() as i128))
        } else if tag == 0x9000 || tag == 0xA000 {
            decode_version(bytes)
        } else if tag == 0x9101 || tag == 0xA300 || tag == 0xA301 {
            bytes.iter().map(u8::to_string).collect::<Vec<_>>().join(" ")
        } else if bytes.len() <= 16 {
            super::util::hex_upper(bytes)
        } else {
            format!("{} bytes", n0(bytes.len() as i128))
        });
    }

    let numbers = raw.numbers()?;
    if numbers.is_empty() {
        return None;
    }
    let first = numbers[0];

    if group == "GPS" {
        return Some(match tag {
            0x0002 | 0x0004 => format_degrees(&numbers),
            0x0006 => format!("{} m", fmt3(first)),
            0x0007 => format_gps_time(&numbers),
            0x000D => format!("{} km/h", fmt3(first)),
            0x000F | 0x0011 | 0x0018 => format!("{}°", fmt3(first)),
            _ => format_numbers(&numbers),
        });
    }

    let whole = || fixed(first, 1, 0, 0);
    Some(match tag {
        0x0103 => compression(to_int(first)),
        0x0106 => photometric(to_int(first)),
        0x0112 => orientation(to_int(first)),
        0x011A | 0x011B => fmt3(first),
        0x0128 => match first {
            1.0 => "None".into(),
            2.0 => "inches".into(),
            3.0 => "centimeters".into(),
            _ => whole(),
        },
        0x829A => format_exposure(first),
        0x829D => format!("f/{}", fixed(first, 1, 1, 2)),
        0x8822 => exposure_program(to_int(first)),
        0x8827 | 0x8833 => format_numbers(&numbers),
        0x9201 => format!("{} EV", fmt3(first)),
        0x9202 | 0x9205 => format!("f/{}", fixed(2f64.powf(first / 2.0), 1, 1, 2)),
        0x9204 => format!("{} EV", signed3(first)),
        0x9206 => format!("{} m", fmt3(first)),
        0x9207 => metering_mode(to_int(first)),
        0x9208 => light_source(to_int(first)),
        0x9209 => flash(to_int(first)),
        0x920A => format!("{} mm", fmt3(first)),
        0xA001 => match first {
            1.0 => "sRGB".into(),
            2.0 => "Adobe RGB".into(),
            65535.0 => "Uncalibrated".into(),
            _ => whole(),
        },
        0xA402 => match first {
            0.0 => "Auto".into(),
            1.0 => "Manual".into(),
            2.0 => "Auto bracket".into(),
            _ => whole(),
        },
        0xA403 => match first {
            0.0 => "Auto".into(),
            1.0 => "Manual".into(),
            _ => whole(),
        },
        0xA405 => format!("{} mm", whole()),
        0xA406 => match first {
            0.0 => "Standard".into(),
            1.0 => "Landscape".into(),
            2.0 => "Portrait".into(),
            3.0 => "Night".into(),
            _ => whole(),
        },
        0xA432 if numbers.len() >= 4 => format!(
            "{}-{} mm f/{}-{}",
            fmt3(numbers[0]),
            fmt3(numbers[1]),
            fixed(numbers[2], 1, 1, 2),
            fixed(numbers[3], 1, 1, 2)
        ),
        _ => format_numbers(&numbers),
    })
}

fn format_numbers(values: &[f64]) -> String {
    values
        .iter()
        .map(|&x| if x.is_nan() { "undefined".to_string() } else { fixed(x, 1, 0, 5) })
        .collect::<Vec<_>>()
        .join(", ")
}

fn format_degrees(values: &[f64]) -> String {
    if values.len() >= 3 {
        format!("{}° {}' {}\"", fixed(values[0], 1, 0, 0), fixed(values[1], 1, 0, 0), fmt3(values[2]))
    } else {
        format_numbers(values)
    }
}

fn format_gps_time(values: &[f64]) -> String {
    if values.len() >= 3 {
        format!("{}:{}:{} UTC", fixed(values[0], 2, 0, 0), fixed(values[1], 2, 0, 0), fixed(values[2], 2, 0, 3))
    } else {
        format_numbers(values)
    }
}

fn format_exposure(value: f64) -> String {
    if value > 0.0 && value < 1.0 {
        format!("1/{} s", fixed(round_even(1.0 / value), 1, 0, 0))
    } else {
        format!("{} s", fmt3(value))
    }
}

fn decode_version(bytes: &[u8]) -> String {
    let value = trim_end_chars(&ascii(bytes), &['\0']);
    let chars: Vec<char> = value.chars().collect();
    if chars.len() == 4 { format!("{}.{}", chars[0], chars[1..].iter().collect::<String>()) } else { value }
}

fn decode_user_comment(bytes: &[u8]) -> String {
    if bytes.len() <= 8 {
        return decode_text(bytes);
    }
    let encoding = trim_end_chars(&ascii(&bytes[..8]), &['\0', ' ']);
    let value = &bytes[8..];
    match encoding.as_str() {
        "UNICODE" => trim_end_chars(&utf16be(value), &['\0']),
        "ASCII" => decode_text(value),
        _ => decode_text(bytes),
    }
}

fn tag_name(group: &str, tag: u16) -> Option<&'static str> {
    if group == "GPS" {
        return Some(match tag {
            0x0000 => "GPS Version",
            0x0001 => "Latitude Reference",
            0x0002 => "Latitude",
            0x0003 => "Longitude Reference",
            0x0004 => "Longitude",
            0x0005 => "Altitude Reference",
            0x0006 => "Altitude",
            0x0007 => "Time Stamp",
            0x0008 => "Satellites",
            0x0009 => "Status",
            0x000A => "Measure Mode",
            0x000B => "DOP",
            0x000C => "Speed Reference",
            0x000D => "Speed",
            0x000E => "Track Reference",
            0x000F => "Track",
            0x0010 => "Image Direction Reference",
            0x0011 => "Image Direction",
            0x0012 => "Map Datum",
            0x001B => "Processing Method",
            0x001D => "Date Stamp",
            0x001F => "Horizontal Positioning Error",
            _ => return None,
        });
    }
    Some(match tag {
        0x00FE => "Subfile Type",
        0x0100 => "Image Width",
        0x0101 => "Image Height",
        0x0102 => "Bits Per Sample",
        0x0103 => "Compression",
        0x0106 => "Photometric Interpretation",
        0x010E => "Image Description",
        0x010F => "Make",
        0x0110 => "Camera Model Name",
        0x0112 => "Orientation",
        0x0115 => "Samples Per Pixel",
        0x0116 => "Rows Per Strip",
        0x011A => "X Resolution",
        0x011B => "Y Resolution",
        0x011C => "Planar Configuration",
        0x0128 => "Resolution Unit",
        0x0131 => "Software",
        0x0132 => "Modify Date",
        0x013B => "Artist",
        0x013C => "Host Computer",
        0x0201 => "Thumbnail Offset",
        0x0202 => "Thumbnail Length",
        0x8298 => "Copyright",
        0x829A => "Exposure Time",
        0x829D => "F Number",
        0x8822 => "Exposure Program",
        0x8827 => "ISO",
        0x8830 => "Sensitivity Type",
        0x8832 => "Recommended Exposure Index",
        0x8833 => "ISO Speed",
        0x9000 => "EXIF Version",
        0x9003 => "Date/Time Original",
        0x9004 => "Create Date",
        0x9010 => "Offset Time",
        0x9011 => "Offset Time Original",
        0x9012 => "Offset Time Digitized",
        0x9101 => "Components Configuration",
        0x9201 => "Shutter Speed",
        0x9202 => "Aperture",
        0x9204 => "Exposure Compensation",
        0x9205 => "Max Aperture Value",
        0x9206 => "Subject Distance",
        0x9207 => "Metering Mode",
        0x9208 => "Light Source",
        0x9209 => "Flash",
        0x920A => "Focal Length",
        0x927C => "Maker Note",
        0x9286 => "User Comment",
        0x9290 => "Sub Sec Time",
        0x9291 => "Sub Sec Time Original",
        0x9292 => "Sub Sec Time Digitized",
        0x9C9B => "XP Title",
        0x9C9C => "XP Comment",
        0x9C9D => "XP Author",
        0x9C9E => "XP Keywords",
        0x9C9F => "XP Subject",
        0xA000 => "Flashpix Version",
        0xA001 => "Color Space",
        0xA002 => "EXIF Image Width",
        0xA003 => "EXIF Image Height",
        0xA20E => "Focal Plane X Resolution",
        0xA20F => "Focal Plane Y Resolution",
        0xA210 => "Focal Plane Resolution Unit",
        0xA217 => "Sensing Method",
        0xA300 => "File Source",
        0xA301 => "Scene Type",
        0xA401 => "Custom Rendered",
        0xA402 => "Exposure Mode",
        0xA403 => "White Balance",
        0xA404 => "Digital Zoom Ratio",
        0xA405 => "Focal Length In 35mm Format",
        0xA406 => "Scene Capture Type",
        0xA407 => "Gain Control",
        0xA408 => "Contrast",
        0xA409 => "Saturation",
        0xA40A => "Sharpness",
        0xA40C => "Subject Distance Range",
        0xA420 => "Image Unique ID",
        0xA430 => "Camera Owner Name",
        0xA431 => "Body Serial Number",
        0xA432 => "Lens Specification",
        0xA433 => "Lens Make",
        0xA434 => "Lens Model",
        0xA435 => "Lens Serial Number",
        _ => return None,
    })
}

fn compression(value: i32) -> String {
    match value {
        1 => "Uncompressed".into(),
        2 => "CCITT 1D".into(),
        3 => "Group 3 Fax".into(),
        4 => "Group 4 Fax".into(),
        5 => "LZW".into(),
        6 => "Old JPEG".into(),
        7 => "JPEG".into(),
        8 => "Deflate".into(),
        32773 => "PackBits".into(),
        34712 => "JPEG 2000".into(),
        _ => format!("Unknown ({value})"),
    }
}

fn photometric(value: i32) -> String {
    match value {
        0 => "WhiteIsZero".into(),
        1 => "BlackIsZero".into(),
        2 => "RGB".into(),
        3 => "Palette".into(),
        4 => "Transparency mask".into(),
        5 => "CMYK".into(),
        6 => "YCbCr".into(),
        8 => "CIELab".into(),
        _ => format!("Unknown ({value})"),
    }
}

fn orientation(value: i32) -> String {
    match value {
        1 => "Horizontal (normal)".into(),
        2 => "Mirror horizontal".into(),
        3 => "Rotate 180".into(),
        4 => "Mirror vertical".into(),
        5 => "Mirror horizontal and rotate 270 CW".into(),
        6 => "Rotate 90 CW".into(),
        7 => "Mirror horizontal and rotate 90 CW".into(),
        8 => "Rotate 270 CW".into(),
        _ => format!("Unknown ({value})"),
    }
}

fn exposure_program(value: i32) -> String {
    match value {
        0 => "Not defined".into(),
        1 => "Manual".into(),
        2 => "Program AE".into(),
        3 => "Aperture-priority AE".into(),
        4 => "Shutter-priority AE".into(),
        5 => "Creative".into(),
        6 => "Action".into(),
        7 => "Portrait".into(),
        8 => "Landscape".into(),
        _ => value.to_string(),
    }
}

fn metering_mode(value: i32) -> String {
    match value {
        0 => "Unknown".into(),
        1 => "Average".into(),
        2 => "Center-weighted average".into(),
        3 => "Spot".into(),
        4 => "Multi-spot".into(),
        5 => "Multi-segment".into(),
        6 => "Partial".into(),
        255 => "Other".into(),
        _ => value.to_string(),
    }
}

fn light_source(value: i32) -> String {
    match value {
        0 => "Unknown".into(),
        1 => "Daylight".into(),
        2 => "Fluorescent".into(),
        3 => "Tungsten".into(),
        4 => "Flash".into(),
        9 => "Fine weather".into(),
        10 => "Cloudy".into(),
        11 => "Shade".into(),
        12 => "Daylight fluorescent".into(),
        13 => "Day white fluorescent".into(),
        14 => "Cool white fluorescent".into(),
        15 => "White fluorescent".into(),
        17 => "Standard light A".into(),
        18 => "Standard light B".into(),
        19 => "Standard light C".into(),
        20 => "D55".into(),
        21 => "D65".into(),
        22 => "D75".into(),
        23 => "D50".into(),
        24 => "ISO studio tungsten".into(),
        255 => "Other".into(),
        _ => value.to_string(),
    }
}

fn flash(value: i32) -> String {
    let fired = if value & 1 != 0 { "Fired" } else { "Did not fire" };
    let returned = match (value >> 1) & 3 {
        2 => ", return not detected",
        3 => ", return detected",
        _ => "",
    };
    format!("{fired}{returned}")
}

// ---------------------------------------------------------------------------------------
// ICC profiles
// ---------------------------------------------------------------------------------------

/// IccMetadataReader.Read.
pub(crate) fn read_icc(profile: &[u8], metadata: &mut Collector) {
    if profile.len() < 128 {
        return;
    }
    let d = profile;
    const GROUP: &str = "ICC Profile";
    metadata.add(GROUP, "Profile Size", format!("{} bytes", n0(be32(d, 0) as i128)));
    metadata.add(GROUP, "CMM Type", four_cc(&d[4..8]));
    metadata.add(GROUP, "Profile Version", format!("{}.{}.{}", d[8] >> 4, d[8] & 15, d[9] >> 4));
    metadata.add(GROUP, "Profile Class", profile_class(&four_cc(&d[12..16])));
    metadata.add(GROUP, "Color Space", four_cc(&d[16..20]));
    metadata.add(GROUP, "Connection Space", four_cc(&d[20..24]));
    let date = DateTime::utc(
        be16(d, 24) as i64,
        be16(d, 26) as i64,
        be16(d, 28) as i64,
        be16(d, 30) as i64,
        be16(d, 32) as i64,
        be16(d, 34) as i64,
    );
    metadata.add_date(GROUP, "Profile Date/Time", date);
    metadata.add(GROUP, "Primary Platform", four_cc(&d[40..44]));
    metadata.add(GROUP, "Device Manufacturer", four_cc(&d[48..52]));
    metadata.add(GROUP, "Device Model", four_cc(&d[52..56]));
    metadata.add(GROUP, "Rendering Intent", rendering_intent(be32(d, 64)));
    metadata.add(GROUP, "Profile Creator", four_cc(&d[80..84]));

    if profile.len() < 132 {
        return;
    }
    let count = be32(d, 128).min(1024) as usize;
    for index in 0..count {
        let position = 132 + index * 12;
        if position + 12 > d.len() {
            break;
        }
        let signature = four_cc(&d[position..position + 4]);
        let offset = be32(d, position + 4) as u64;
        let size = be32(d, position + 8) as u64;
        if size > i32::MAX as u64 || offset + size > d.len() as u64 || size < 8 {
            continue;
        }
        let tag = &d[offset as usize..(offset + size) as usize];
        if let Some(value) = icc_text(tag) {
            let name = match signature.as_str() {
                "desc" => "Profile Description".to_string(),
                "cprt" => "Copyright".to_string(),
                "dmnd" => "Device Manufacturer Description".to_string(),
                "dmdd" => "Device Model Description".to_string(),
                "vued" => "Viewing Conditions Description".to_string(),
                _ => signature.clone(),
            };
            metadata.add(GROUP, &name, value);
        }
    }
}

fn icc_text(tag: &[u8]) -> Option<String> {
    let kind = four_cc(&tag[..4]);
    if kind == "desc" && tag.len() >= 12 {
        let length = be32(tag, 8) as i64;
        if length > 0 && length <= tag.len() as i64 - 12 {
            return Some(trim_end_chars(&latin1(&tag[12..12 + length as usize]), &['\0']));
        }
    }
    if kind == "text" && tag.len() > 8 {
        return Some(trim_end_chars(&ascii(&tag[8..]), &['\0']));
    }
    if kind == "mluc" && tag.len() >= 28 {
        let count = be32(tag, 8);
        if count == 0 {
            return None;
        }
        let length = be32(tag, 20) as u64;
        let offset = be32(tag, 24) as u64;
        if length <= i32::MAX as u64 && offset + length <= tag.len() as u64 {
            return Some(utf16be(&tag[offset as usize..(offset + length) as usize]));
        }
    }
    None
}

fn four_cc(value: &[u8]) -> String {
    trim_end_chars(&ascii(value), &['\0', ' '])
}

fn profile_class(value: &str) -> String {
    match value {
        "scnr" => "Input device",
        "mntr" => "Display device",
        "prtr" => "Output device",
        "link" => "Device link",
        "spac" => "Color space conversion",
        "abst" => "Abstract",
        "nmcl" => "Named color",
        _ => value,
    }
    .to_string()
}

fn rendering_intent(value: u32) -> String {
    match value {
        0 => "Perceptual".into(),
        1 => "Media-relative colorimetric".into(),
        2 => "Saturation".into(),
        3 => "ICC-absolute colorimetric".into(),
        _ => value.to_string(),
    }
}
