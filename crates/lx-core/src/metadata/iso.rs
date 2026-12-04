//! IsoBaseMediaMetadataReader: MP4, MOV, 3GP, HEIF, AVIF.

use std::path::Path;

use super::util::{
    be16, be32, be64, fmt3, latin1, n0, round_even, round_trip, trim_end_chars, trim_zero_bytes, utf16be,
    utf8_or_latin1, Collector, DateTime, Src, TICKS_PER_SECOND,
};

const MAXIMUM_BOX_READ_SIZE: u64 = 128 * 1024 * 1024;

pub(crate) struct FileBox {
    pub(crate) kind: String,
    pub(crate) offset: u64,
    pub(crate) size: u64,
    pub(crate) header_size: u64,
}

impl FileBox {
    pub(crate) fn payload_offset(&self) -> u64 {
        self.offset + self.header_size
    }
    pub(crate) fn payload_size(&self) -> u64 {
        self.size - self.header_size
    }
    pub(crate) fn end(&self) -> u64 {
        self.offset + self.size
    }
}

/// TryReadBoxHeader (the stripper's TryReadIsoBox is identical).
pub(crate) fn read_box_header(stream: &mut Src, offset: u64, parent_end: u64) -> Result<Option<FileBox>, String> {
    stream.set_pos(offset);
    let mut header = [0u8; 16];
    if stream.read(&mut header[..8])? != 8 {
        return Ok(None);
    }
    let size32 = be32(&header, 0);
    let kind = four_cc(&header[4..8]);
    let mut header_size = 8u64;
    let mut size = size32 as i128;
    if size32 == 1 {
        if stream.read(&mut header[8..16])? != 8 {
            return Ok(None);
        }
        let extended = be64(&header, 8);
        if extended > i64::MAX as u64 {
            return Ok(None);
        }
        size = extended as i128;
        header_size = 16;
    } else if size32 == 0 {
        size = parent_end as i128 - offset as i128;
    }
    if size < header_size as i128 || offset as i128 + size > parent_end as i128 {
        return Ok(None);
    }
    Ok(Some(FileBox { kind, offset, size: size as u64, header_size }))
}

pub(crate) fn read(path: &Path, metadata: &mut Collector) -> Result<(), String> {
    let mut stream = Src::open(path)?;
    let mut track_number = 0;
    let mut position = 0u64;
    let length = stream.len();
    while position + 8 <= length {
        let Some(file_box) = read_box_header(&mut stream, position, length)? else { break };
        let payload_size = file_box.payload_size();
        if payload_size <= MAXIMUM_BOX_READ_SIZE && matches!(file_box.kind.as_str(), "ftyp" | "moov" | "meta") {
            stream.set_pos(file_box.payload_offset());
            let payload = stream.read_vec(payload_size as usize)?;
            match file_box.kind.as_str() {
                "ftyp" => read_file_type(&payload, metadata),
                "moov" => read_movie(&payload, metadata, &mut track_number),
                _ => read_top_level_meta(&payload, metadata),
            }
        }
        position = file_box.end();
    }
    Ok(())
}

fn read_file_type(data: &[u8], metadata: &mut Collector) {
    if data.len() < 8 {
        return;
    }
    metadata.add("ISO Base Media", "Major Brand", four_cc(data));
    metadata.add("ISO Base Media", "Minor Version", be32(data, 4).to_string());
    let mut brands: Vec<String> = Vec::new();
    let mut position = 8;
    while position + 4 <= data.len() {
        let brand = four_cc(&data[position..]);
        if !brand.trim().is_empty() && !brands.contains(&brand) {
            brands.push(brand);
        }
        position += 4;
    }
    metadata.add("ISO Base Media", "Compatible Brands", brands.join(", "));
}

fn read_movie(data: &[u8], metadata: &mut Collector, track_number: &mut i32) {
    for item in get_boxes(data) {
        let payload = item.payload(data);
        match item.kind.as_str() {
            "mvhd" => read_movie_header(payload, metadata),
            "trak" => {
                *track_number += 1;
                read_track(payload, metadata, *track_number);
            }
            "udta" => read_user_data(payload, metadata, "QuickTime Metadata"),
            "meta" => read_meta(payload, metadata),
            _ => {}
        }
    }
}

fn read_movie_header(data: &[u8], metadata: &mut Collector) {
    if data.len() < 24 {
        return;
    }
    let version1 = data[0] == 1;
    let modification_offset = if version1 { 12 } else { 8 };
    let timescale_offset = if version1 { 20 } else { 12 };
    let duration_offset = if version1 { 24 } else { 16 };
    if data.len() < duration_offset + if version1 { 8 } else { 4 } {
        return;
    }
    let read = |offset: usize| if version1 { be64(data, offset) } else { be32(data, offset) as u64 };
    let creation = read(4);
    let modification = read(modification_offset);
    let timescale = be32(data, timescale_offset);
    let duration = read(duration_offset);
    add_quicktime_date(metadata, "Movie", "Creation Time", creation);
    add_quicktime_date(metadata, "Movie", "Modification Time", modification);
    metadata.add("Movie", "Time Scale", timescale.to_string());
    if timescale > 0 && duration != u64::MAX {
        metadata.add_duration("Movie", "Duration", duration as f64 / timescale as f64);
    }
    let rate_offset = if version1 { 32 } else { 20 };
    let volume_offset = rate_offset + 4;
    if data.len() >= volume_offset + 2 {
        metadata.add("Movie", "Preferred Rate", round_trip(fixed16_16(data, rate_offset)));
        metadata.add("Movie", "Preferred Volume", round_trip(be16(data, volume_offset) as i16 as f64 / 256.0));
    }
}

fn read_track(data: &[u8], metadata: &mut Collector, track_number: i32) {
    let group = format!("Track {track_number}");
    let mut media: Option<MemoryBox> = None;
    for item in get_boxes(data) {
        match item.kind.as_str() {
            "tkhd" => read_track_header(item.payload(data), metadata, &group),
            "mdia" => media = Some(item),
            "udta" => read_user_data(item.payload(data), metadata, &group),
            _ => {}
        }
    }
    if let Some(media) = media {
        read_media(media.payload(data), metadata, &group);
    }
}

fn read_track_header(data: &[u8], metadata: &mut Collector, group: &str) {
    if data.len() < 84 {
        return;
    }
    let version1 = data[0] == 1;
    let track_id_offset = if version1 { 20 } else { 12 };
    let duration_offset = if version1 { 28 } else { 20 };
    let matrix_offset = if version1 { 52 } else { 40 };
    let width_offset = if version1 { 88 } else { 76 };
    if data.len() < width_offset + 8 {
        return;
    }
    metadata.add(group, "Track ID", be32(data, track_id_offset).to_string());
    let duration = if version1 { be64(data, duration_offset) } else { be32(data, duration_offset) as u64 };
    if duration != 0 && duration != u64::MAX {
        metadata.add(group, "Duration Units", duration.to_string());
    }
    let width = round_even(fixed16_16(data, width_offset)) as i32;
    let height = round_even(fixed16_16(data, width_offset + 4)) as i32;
    if width > 0 && height > 0 {
        metadata.add_size(group, width as i64, height as i64);
    }
    if data.len() >= matrix_offset + 20 {
        let a = fixed16_16(data, matrix_offset);
        let b = fixed16_16(data, matrix_offset + 4);
        let rotation = if (b - 1.0).abs() < 0.01 && a.abs() < 0.01 {
            90
        } else if (a + 1.0).abs() < 0.01 && b.abs() < 0.01 {
            180
        } else if (b + 1.0).abs() < 0.01 && a.abs() < 0.01 {
            270
        } else {
            0
        };
        if rotation != 0 {
            metadata.add(group, "Rotation", format!("{rotation}°"));
        }
    }
}

fn read_media(data: &[u8], metadata: &mut Collector, group: &str) {
    let mut handler_type = String::new();
    for item in get_boxes(data) {
        let payload = item.payload(data);
        match item.kind.as_str() {
            "mdhd" => read_media_header(payload, metadata, group),
            "hdlr" => handler_type = read_handler(payload, metadata, group),
            "minf" => read_media_information(payload, metadata, group, &handler_type),
            _ => {}
        }
    }
}

fn read_media_header(data: &[u8], metadata: &mut Collector, group: &str) {
    if data.len() < 24 {
        return;
    }
    let version1 = data[0] == 1;
    let timescale_offset = if version1 { 20 } else { 12 };
    let duration_offset = if version1 { 24 } else { 16 };
    let language_offset = if version1 { 32 } else { 20 };
    if data.len() < language_offset + 2 {
        return;
    }
    let timescale = be32(data, timescale_offset);
    let duration = if version1 { be64(data, duration_offset) } else { be32(data, duration_offset) as u64 };
    metadata.add(group, "Media Time Scale", timescale.to_string());
    if timescale > 0 && duration != u64::MAX {
        metadata.add_duration(group, "Media Duration", duration as f64 / timescale as f64);
    }
    let language = be16(data, language_offset);
    if language != 0 && language != 0x7FFF {
        let code: String = [(language >> 10) & 31, (language >> 5) & 31, language & 31]
            .iter()
            .map(|&v| char::from_u32(v as u32 + 0x60).unwrap_or('?'))
            .collect();
        metadata.add(group, "Language", code);
    }
}

fn read_handler(data: &[u8], metadata: &mut Collector, group: &str) -> String {
    if data.len() < 12 {
        return String::new();
    }
    let kind = four_cc(&data[8..]);
    let name = match kind.as_str() {
        "vide" => "Video".to_string(),
        "soun" => "Audio".to_string(),
        "text" | "sbtl" | "subt" => "Subtitle".to_string(),
        "meta" => "Metadata".to_string(),
        "hint" => "Hint".to_string(),
        other => other.to_string(),
    };
    metadata.add(group, "Handler Type", name);
    if data.len() > 24 {
        let mut handler_name = trim_zero_bytes(&data[24..]);
        if !handler_name.is_empty() {
            if handler_name[0] as usize == handler_name.len() - 1 {
                handler_name = &handler_name[1..];
            }
            metadata.add(group, "Handler Name", utf8_or_latin1(handler_name));
        }
    }
    kind
}

fn read_media_information(data: &[u8], metadata: &mut Collector, group: &str, handler_type: &str) {
    for item in get_boxes(data) {
        if item.kind != "stbl" {
            continue;
        }
        let sample_table = item.payload(data);
        for child in get_boxes(sample_table) {
            if child.kind == "stsd" {
                read_sample_descriptions(child.payload(sample_table), metadata, group, handler_type);
            }
        }
    }
}

fn read_sample_descriptions(data: &[u8], metadata: &mut Collector, group: &str, handler_type: &str) {
    if data.len() < 8 {
        return;
    }
    let count = be32(data, 4).min(64) as usize;
    let mut position = 8usize;
    let mut index = 0;
    while index < count && position + 8 <= data.len() {
        let size = be32(data, position) as usize;
        if size < 8 || position + size > data.len() {
            break;
        }
        let entry = &data[position..position + size];
        let codec = four_cc(&entry[4..]);
        let tag = if index == 0 { "Codec".to_string() } else { format!("Codec {}", index + 1) };
        metadata.add(group, &tag, codec_name(&codec));
        if handler_type == "vide" && entry.len() >= 36 {
            metadata.add_size(group, be16(entry, 32) as i64, be16(entry, 34) as i64);
            if entry.len() >= 84 {
                metadata.add(group, "Bit Depth", be16(entry, 82).to_string());
            }
        } else if handler_type == "soun" && entry.len() >= 36 {
            metadata.add(group, "Channels", be16(entry, 24).to_string());
            metadata.add(group, "Bits Per Sample", be16(entry, 26).to_string());
            metadata.add(group, "Sample Rate", format!("{} Hz", fmt3(fixed16_16(entry, 32))));
        }
        position += size;
        index += 1;
    }
}

fn read_user_data(data: &[u8], metadata: &mut Collector, group: &str) {
    for item in get_boxes(data) {
        let mut payload = item.payload(data);
        if item.kind == "meta" {
            read_meta(payload, metadata);
            continue;
        }
        let Some(name) = metadata_name(&item.kind) else { continue };
        if payload.is_empty() {
            continue;
        }
        if payload.len() >= 4 {
            let length = be16(payload, 0) as usize;
            if length > 0 && length <= payload.len() - 4 {
                payload = &payload[4..4 + length];
            }
        }
        metadata.add(group, name, utf8_or_latin1(trim_zero_bytes(payload)));
    }
}

fn read_meta(data: &[u8], metadata: &mut Collector) {
    if data.len() < 4 {
        return;
    }
    let children = &data[4..];
    let mut keys: Vec<String> = Vec::new();
    let mut item_list: Option<MemoryBox> = None;
    for item in get_boxes(children) {
        if item.kind == "keys" {
            keys = read_metadata_keys(item.payload(children));
        } else if item.kind == "ilst" {
            item_list = Some(item);
        }
    }
    if let Some(ilst) = item_list {
        read_item_list(ilst.payload(children), &keys, metadata);
    }
}

fn read_metadata_keys(data: &[u8]) -> Vec<String> {
    let mut keys = Vec::new();
    if data.len() < 8 {
        return keys;
    }
    let count = be32(data, 4).min(4096) as usize;
    let mut position = 8usize;
    let mut index = 0;
    while index < count && position + 8 <= data.len() {
        let size = be32(data, position) as usize;
        if size < 8 || position + size > data.len() {
            break;
        }
        keys.push(utf8_or_latin1(&data[position + 8..position + size]));
        position += size;
        index += 1;
    }
    keys
}

fn read_item_list(data: &[u8], keys: &[String], metadata: &mut Collector) {
    for item in get_boxes(data) {
        let name = if item.type_code > 0 && item.type_code as usize <= keys.len() {
            keys[item.type_code as usize - 1].clone()
        } else {
            metadata_name(&item.kind).map(str::to_string).unwrap_or_else(|| item.kind.clone())
        };
        let item_data = item.payload(data);
        if item.kind == "----" {
            let mut custom_name = String::new();
            for child in get_boxes(item_data) {
                let payload = child.payload(item_data);
                if child.kind == "name" && payload.len() > 4 {
                    custom_name = utf8_or_latin1(&payload[4..]);
                } else if child.kind == "data" {
                    let label = if custom_name.is_empty() { name.clone() } else { custom_name.clone() };
                    add_item_data(&label, payload, metadata);
                }
            }
        } else {
            for child in get_boxes(item_data) {
                if child.kind == "data" {
                    add_item_data(&name, child.payload(item_data), metadata);
                }
            }
        }
    }
}

fn add_item_data(name: &str, data: &[u8], metadata: &mut Collector) {
    if data.len() < 8 {
        return;
    }
    let kind = be32(data, 0) & 0x00FF_FFFF;
    let value = &data[8..];
    let text = match kind {
        1 => utf8_or_latin1(value),
        2 => utf16be(value),
        13 => format!("JPEG image ({} bytes)", n0(value.len() as i128)),
        14 => format!("PNG image ({} bytes)", n0(value.len() as i128)),
        21 => read_signed(value).to_string(),
        22 => read_unsigned(value).to_string(),
        _ if is_mostly_text(value) => utf8_or_latin1(trim_zero_bytes(value)),
        _ => format!("{} bytes", n0(value.len() as i128)),
    };
    metadata.add("Metadata", name, text);
}

fn read_top_level_meta(data: &[u8], metadata: &mut Collector) {
    read_meta(data, metadata);
    find_image_spatial_extents(data, metadata, 0);
}

fn find_image_spatial_extents(data: &[u8], metadata: &mut Collector, depth: i32) {
    if depth > 8 {
        return;
    }
    for item in get_boxes(data) {
        let payload = item.payload(data);
        if item.kind == "ispe" && payload.len() >= 12 {
            metadata.add_size("Image Properties", be32(payload, 4) as i32 as i64, be32(payload, 8) as i32 as i64);
        } else if matches!(item.kind.as_str(), "iprp" | "ipco" | "iref" | "iinf" | "dinf") {
            find_image_spatial_extents(payload, metadata, depth + 1);
        }
    }
}

struct MemoryBox {
    offset: usize,
    size: usize,
    header_size: usize,
    type_code: u32,
    kind: String,
}

impl MemoryBox {
    fn payload<'a>(&self, data: &'a [u8]) -> &'a [u8] {
        &data[self.offset + self.header_size..self.offset + self.size]
    }
}

fn get_boxes(data: &[u8]) -> Vec<MemoryBox> {
    let mut boxes = Vec::new();
    let mut position = 0usize;
    while position + 8 <= data.len() && boxes.len() < 100_000 {
        let size32 = be32(data, position);
        let type_code = be32(data, position + 4);
        let mut header_size = 8usize;
        let mut size = size32 as u64;
        if size32 == 1 {
            if position + 16 > data.len() {
                break;
            }
            let extended = be64(data, position + 8);
            if extended > i32::MAX as u64 {
                break;
            }
            size = extended;
            header_size = 16;
        } else if size32 == 0 {
            size = (data.len() - position) as u64;
        }
        if size < header_size as u64 || position as u64 + size > data.len() as u64 {
            break;
        }
        boxes.push(MemoryBox {
            offset: position,
            size: size as usize,
            header_size,
            type_code,
            kind: four_cc(&data[position + 4..position + 8]),
        });
        position += size as usize;
    }
    boxes
}

fn add_quicktime_date(metadata: &mut Collector, group: &str, name: &str, seconds: u64) {
    if seconds == 0 || seconds > 10_000_000_000 {
        return;
    }
    let epoch = DateTime::utc(1904, 1, 1, 0, 0, 0);
    let date = epoch.and_then(|epoch| epoch.add_ticks(seconds as i64 * TICKS_PER_SECOND));
    metadata.add_date(group, name, date);
}

fn metadata_name(kind: &str) -> Option<&'static str> {
    Some(match kind {
        "\u{A9}nam" => "Title",
        "\u{A9}ART" => "Artist",
        "\u{A9}alb" => "Album",
        "\u{A9}day" => "Date",
        "\u{A9}too" => "Encoder",
        "\u{A9}cmt" => "Comment",
        "\u{A9}gen" => "Genre",
        "\u{A9}wrt" => "Composer",
        "\u{A9}cpy" => "Copyright",
        "\u{A9}grp" => "Grouping",
        "aART" => "Album Artist",
        "desc" => "Description",
        "ldes" => "Long Description",
        "\u{A9}xyz" => "Location",
        "keyw" => "Keywords",
        "purd" => "Purchase Date",
        "tvsh" => "TV Show",
        "tven" => "TV Episode ID",
        "tvnn" => "TV Network",
        "catg" => "Category",
        "purl" => "Podcast URL",
        "egid" => "Episode Global ID",
        "covr" => "Cover Art",
        "trkn" => "Track Number",
        "disk" => "Disc Number",
        "tmpo" => "Tempo",
        _ => return None,
    })
}

fn codec_name(codec: &str) -> String {
    match codec {
        "avc1" | "avc3" => format!("H.264 / AVC ({codec})"),
        "hvc1" | "hev1" => format!("H.265 / HEVC ({codec})"),
        "av01" => "AV1".into(),
        "vp09" => "VP9".into(),
        "mp4v" => "MPEG-4 Visual".into(),
        "jpeg" => "Motion JPEG".into(),
        "ap4h" => "Apple ProRes 4444".into(),
        "apch" => "Apple ProRes 422 HQ".into(),
        "apcn" => "Apple ProRes 422".into(),
        "apcs" => "Apple ProRes 422 LT".into(),
        "apco" => "Apple ProRes 422 Proxy".into(),
        "mp4a" => "MPEG-4 Audio / AAC".into(),
        "ac-3" => "Dolby Digital (AC-3)".into(),
        "ec-3" => "Dolby Digital Plus (E-AC-3)".into(),
        "alac" => "Apple Lossless".into(),
        "Opus" => "Opus".into(),
        "flac" => "FLAC".into(),
        other => other.into(),
    }
}

fn fixed16_16(data: &[u8], offset: usize) -> f64 {
    be32(data, offset) as i32 as f64 / 65536.0
}

fn read_signed(data: &[u8]) -> i64 {
    match data.len() {
        1 => data[0] as i8 as i64,
        2 => be16(data, 0) as i16 as i64,
        4 => be32(data, 0) as i32 as i64,
        n if n >= 8 => be64(data, 0) as i64,
        _ => 0,
    }
}

fn read_unsigned(data: &[u8]) -> u64 {
    match data.len() {
        1 => data[0] as u64,
        2 => be16(data, 0) as u64,
        4 => be32(data, 0) as u64,
        n if n >= 8 => be64(data, 0),
        _ => 0,
    }
}

fn is_mostly_text(data: &[u8]) -> bool {
    if data.is_empty() {
        return false;
    }
    let text_bytes = data.iter().filter(|&&b| (0x20..0x7F).contains(&b) || b >= 0xC2).count();
    text_bytes >= data.len() * 3 / 4
}

/// IsoBaseMediaMetadataReader.FourCc (Latin-1, trailing NULs and spaces trimmed).
pub(crate) fn four_cc(value: &[u8]) -> String {
    trim_end_chars(&latin1(&value[..4]), &['\0', ' '])
}
