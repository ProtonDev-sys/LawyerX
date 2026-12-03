//! AsfMetadataReader: ASF / WMV / WMA.

use std::path::Path;

use super::image::checked_abs;
use super::util::{
    ascii, fmt3, guid_string, le16, le32, le64, n0, trim_end_chars, utf16le, Collector, DateTime, Src,
};
use super::ASF_HEADER_GUID;

/// GUIDs in their on-disk (`Guid.ToByteArray`) byte order.
const fn guid(a: u32, b: u16, c: u16, d: [u8; 8]) -> [u8; 16] {
    let a = a.to_le_bytes();
    let b = b.to_le_bytes();
    let c = c.to_le_bytes();
    [a[0], a[1], a[2], a[3], b[0], b[1], c[0], c[1], d[0], d[1], d[2], d[3], d[4], d[5], d[6], d[7]]
}

pub(crate) const HEADER_OBJECT: [u8; 16] = ASF_HEADER_GUID;
const FILE_PROPERTIES_OBJECT: [u8; 16] =
    guid(0x8CABDCA1, 0xA947, 0x11CF, [0x8E, 0xE4, 0x00, 0xC0, 0x0C, 0x20, 0x53, 0x65]);
const STREAM_PROPERTIES_OBJECT: [u8; 16] =
    guid(0xB7DC0791, 0xA9B7, 0x11CF, [0x8E, 0xE6, 0x00, 0xC0, 0x0C, 0x20, 0x53, 0x65]);
pub(crate) const CONTENT_DESCRIPTION_OBJECT: [u8; 16] =
    guid(0x75B22633, 0x668E, 0x11CF, [0xA6, 0xD9, 0x00, 0xAA, 0x00, 0x62, 0xCE, 0x6C]);
pub(crate) const EXTENDED_CONTENT_DESCRIPTION_OBJECT: [u8; 16] =
    guid(0xD2D0A440, 0xE307, 0x11D2, [0x97, 0xF0, 0x00, 0xA0, 0xC9, 0x5E, 0xA8, 0x50]);
pub(crate) const HEADER_EXTENSION_OBJECT: [u8; 16] =
    guid(0x5FBF03B5, 0xA92E, 0x11CF, [0x8E, 0xE3, 0x00, 0xC0, 0x0C, 0x20, 0x53, 0x65]);
pub(crate) const PADDING_OBJECT: [u8; 16] =
    guid(0x1806D474, 0xCADF, 0x4509, [0xA4, 0xBA, 0x9A, 0xAB, 0xCB, 0x96, 0xAA, 0xE8]);
pub(crate) const METADATA_OBJECT: [u8; 16] =
    guid(0xC5F8CBEA, 0x5BAF, 0x4877, [0x84, 0x67, 0xAA, 0x8C, 0x44, 0xFA, 0x4C, 0xCA]);
pub(crate) const METADATA_LIBRARY_OBJECT: [u8; 16] =
    guid(0x44231C94, 0x9498, 0x49D1, [0xA1, 0x41, 0x1D, 0x13, 0x4E, 0x45, 0x70, 0x54]);
const AUDIO_MEDIA: [u8; 16] = guid(0xF8699E40, 0x5B4D, 0x11CF, [0xA8, 0xFD, 0x00, 0x80, 0x5F, 0x5C, 0x44, 0x2B]);
const VIDEO_MEDIA: [u8; 16] = guid(0xBC19EFC0, 0x5B4D, 0x11CF, [0xA8, 0xFD, 0x00, 0x80, 0x5F, 0x5C, 0x44, 0x2B]);

const MAXIMUM_OBJECT_READ_SIZE: u64 = 64 * 1024 * 1024;

pub(crate) fn read(path: &Path, metadata: &mut Collector) -> Result<(), String> {
    let mut stream = Src::open(path)?;
    let mut header = [0u8; 30];
    if !stream.try_read_exact(&mut header)? || header[..16] != HEADER_OBJECT {
        return Ok(());
    }
    let header_size = le64(&header, 16);
    let object_count = le32(&header, 24);
    metadata.add("ASF", "Header Size", format!("{} bytes", n0(header_size as i128)));
    metadata.add("ASF", "Header Object Count", object_count.to_string());
    let header_end = header_size.min(i64::MAX as u64).min(stream.len());
    let mut track_index = 0;
    let mut object_header = [0u8; 24];

    let mut index = 0u32;
    while index < object_count && stream.pos() + 24 <= header_end {
        let offset = stream.pos();
        stream.read_exact(&mut object_header)?;
        let id: [u8; 16] = object_header[..16].try_into().unwrap();
        let size = le64(&object_header, 16);
        if size < 24 || size > i64::MAX as u64 || offset as u128 + size as u128 > header_end as u128 {
            break;
        }
        let payload_size = (size - 24).min(MAXIMUM_OBJECT_READ_SIZE) as usize;
        let data = if payload_size > 0 { stream.read_vec(payload_size)? } else { Vec::new() };

        if id == FILE_PROPERTIES_OBJECT {
            read_file_properties(&data, metadata);
        } else if id == STREAM_PROPERTIES_OBJECT {
            track_index += 1;
            read_stream_properties(&data, metadata, track_index)?;
        } else if id == CONTENT_DESCRIPTION_OBJECT {
            read_content_description(&data, metadata);
        } else if id == EXTENDED_CONTENT_DESCRIPTION_OBJECT {
            read_extended_content_description(&data, metadata);
        } else if id == HEADER_EXTENSION_OBJECT {
            read_header_extension(&data, metadata);
        }

        stream.set_pos(offset + size);
        index += 1;
    }
    Ok(())
}

fn read_file_properties(data: &[u8], metadata: &mut Collector) {
    if data.len() < 80 {
        return;
    }
    let file_size = le64(data, 16);
    let creation_file_time = le64(data, 24);
    let packet_count = le64(data, 32);
    let play_duration = le64(data, 40);
    let preroll = le64(data, 56);
    metadata.add("ASF", "Declared File Size", format!("{} bytes", n0(file_size as i128)));
    metadata.add("ASF", "Data Packet Count", packet_count.to_string());
    if creation_file_time > 0 && creation_file_time <= i64::MAX as u64 {
        // DateTime.FromFileTimeUtc: ticks since 1601-01-01.
        let epoch = DateTime::utc(1601, 1, 1, 0, 0, 0);
        let date = epoch.and_then(|epoch| epoch.add_ticks(creation_file_time as i64));
        metadata.add_date("ASF", "Creation Time", date);
    }
    let duration_seconds = play_duration as f64 / 10_000_000.0 - preroll as f64 / 1000.0;
    if duration_seconds > 0.0 {
        metadata.add_duration("ASF", "Duration", duration_seconds);
    }
    metadata.add("ASF", "Preroll", format!("{preroll} ms"));
    let flags = le32(data, 64);
    metadata.add("ASF", "Broadcast", if flags & 1 != 0 { "Yes" } else { "No" });
    metadata.add("ASF", "Seekable", if flags & 2 != 0 { "Yes" } else { "No" });
    metadata.add("ASF", "Minimum Packet Size", le32(data, 68).to_string());
    metadata.add("ASF", "Maximum Packet Size", le32(data, 72).to_string());
    metadata.add("ASF", "Maximum Bitrate", format!("{} kbps", fmt3(le32(data, 76) as f64 / 1000.0)));
}

fn read_stream_properties(data: &[u8], metadata: &mut Collector, index: i32) -> Result<(), String> {
    if data.len() < 54 {
        return Ok(());
    }
    let kind = &data[..16];
    let (group, stream_type) = if kind == VIDEO_MEDIA {
        (format!("Video Track {index}"), "Video".to_string())
    } else if kind == AUDIO_MEDIA {
        (format!("Audio Track {index}"), "Audio".to_string())
    } else {
        (format!("Track {index}"), guid_string(kind))
    };
    let group = group.as_str();
    metadata.add(group, "Stream Type", stream_type);
    let type_data_length = le32(data, 40) as u64;
    let flags = le16(data, 48);
    metadata.add(group, "Stream Number", (flags & 0x7F).to_string());
    metadata.add(group, "Encrypted", if flags & 0x8000 != 0 { "Yes" } else { "No" });
    if type_data_length > (data.len() - 54) as u64 {
        return Ok(());
    }
    let format = &data[54..54 + type_data_length as usize];
    if kind == AUDIO_MEDIA && format.len() >= 16 {
        metadata.add(group, "Codec", audio_codec(le16(format, 0)));
        metadata.add(group, "Channels", le16(format, 2).to_string());
        metadata.add(group, "Sample Rate", format!("{} Hz", le32(format, 4)));
        metadata.add(group, "Average Bitrate", format!("{} kbps", fmt3(le32(format, 8) as f64 * 8.0 / 1000.0)));
        metadata.add(group, "Bits Per Sample", le16(format, 14).to_string());
    } else if kind == VIDEO_MEDIA && format.len() >= 51 {
        let width = le32(format, 0) as i32;
        let height = checked_abs(le32(format, 4) as i32)?;
        metadata.add_size(group, width as i64, height as i64);
        metadata.add(group, "Bits Per Pixel", le16(format, 25).to_string());
        metadata.add(group, "Codec", trim_end_chars(&ascii(&format[27..31]), &['\0', ' ']));
    }
    Ok(())
}

fn read_content_description(data: &[u8], metadata: &mut Collector) {
    if data.len() < 10 {
        return;
    }
    const NAMES: [&str; 5] = ["Title", "Author", "Copyright", "Description", "Rating"];
    let mut position = 10usize;
    for (index, name) in NAMES.iter().enumerate() {
        let length = le16(data, index * 2) as usize;
        if position + length > data.len() {
            break;
        }
        metadata.add("ASF Metadata", name, read_unicode(&data[position..position + length]));
        position += length;
    }
}

fn read_extended_content_description(data: &[u8], metadata: &mut Collector) {
    if data.len() < 2 {
        return;
    }
    let count = le16(data, 0).min(4096) as usize;
    let mut position = 2usize;
    let mut index = 0;
    while index < count && position + 2 <= data.len() {
        let name_length = le16(data, position) as usize;
        position += 2;
        if position + name_length + 4 > data.len() {
            break;
        }
        let name = read_unicode(&data[position..position + name_length]);
        position += name_length;
        let kind = le16(data, position);
        let value_length = le16(data, position + 2) as usize;
        position += 4;
        if position + value_length > data.len() {
            break;
        }
        let value = &data[position..position + value_length];
        let text = match kind {
            0 => read_unicode(value),
            1 => format!("{} bytes", n0(value.len() as i128)),
            2 if value.len() >= 4 => (if le32(value, 0) != 0 { "Yes" } else { "No" }).to_string(),
            3 if value.len() >= 4 => le32(value, 0).to_string(),
            4 if value.len() >= 8 => le64(value, 0).to_string(),
            5 if value.len() >= 2 => le16(value, 0).to_string(),
            6 if value.len() >= 16 => guid_string(&value[..16]),
            _ => format!("{} bytes", n0(value.len() as i128)),
        };
        metadata.add("ASF Metadata", &name, text);
        position += value_length;
        index += 1;
    }
}

fn read_header_extension(data: &[u8], metadata: &mut Collector) {
    if data.len() < 22 {
        return;
    }
    let extension_size = le32(data, 18) as usize;
    if extension_size > data.len() - 22 {
        return;
    }
    let mut position = 22usize;
    let end = position + extension_size;
    while position + 24 <= end {
        let id = &data[position..position + 16];
        let size = le64(data, position + 16);
        if size < 24 || size > i32::MAX as u64 || position as u64 + size > end as u64 {
            break;
        }
        let payload_length = size as usize - 24;
        if id == METADATA_OBJECT || id == METADATA_LIBRARY_OBJECT {
            let name = if id == METADATA_OBJECT { "Metadata Object" } else { "Metadata Library Object" };
            metadata.add("ASF Metadata", name, format!("{} bytes", n0(payload_length as i128)));
        }
        position += size as usize;
    }
}

fn read_unicode(value: &[u8]) -> String {
    trim_end_chars(&utf16le(value), &['\0'])
}

fn audio_codec(value: u16) -> String {
    match value {
        1 => "PCM".into(),
        2 => "Microsoft ADPCM".into(),
        3 => "IEEE float".into(),
        0x50 => "MPEG".into(),
        0x55 => "MP3".into(),
        0x00FF => "AAC".into(),
        0x0161 => "Windows Media Audio".into(),
        0x0162 => "Windows Media Audio Professional".into(),
        0x0163 => "Windows Media Audio Lossless".into(),
        0x2000 => "AC-3".into(),
        _ => format!("0x{value:04X}"),
    }
}
