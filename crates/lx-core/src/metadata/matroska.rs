//! MatroskaMetadataReader: Matroska and WebM (EBML).

use std::path::Path;

use super::util::{fmt3, hex_upper, latin1, n0, trim_end_chars, Collector, DateTime, Src};

const MAXIMUM_ELEMENT_READ_SIZE: u64 = 128 * 1024 * 1024;
pub(crate) const SEGMENT_ID: u64 = 0x1853_8067;

#[derive(Clone, Copy, Default)]
pub(crate) struct StreamElement {
    pub(crate) id: u64,
    pub(crate) offset: u64,
    pub(crate) payload_offset: u64,
    pub(crate) size: u64,
    pub(crate) unknown_size: bool,
}

impl StreamElement {
    pub(crate) fn end(&self) -> u64 {
        self.payload_offset + self.size
    }
    pub(crate) fn total_size(&self) -> u64 {
        self.end() - self.offset
    }
}

fn vint_width(first: u8) -> usize {
    first.leading_zeros() as usize + 1
}

/// TryReadVInt (stream): (value, unknown).
fn read_vint(stream: &mut Src, keep_marker: bool) -> Result<Option<(u64, bool)>, String> {
    let first = match stream.read_byte()? {
        None | Some(0) => return Ok(None),
        Some(first) => first,
    };
    let width = vint_width(first);
    if width > if keep_marker { 4 } else { 8 } {
        return Ok(None);
    }
    let mask = (0xFFu32 >> width) as u8;
    let mut value = if keep_marker { first as u64 } else { (first & mask) as u64 };
    let mut all_ones = !keep_marker && (first & mask) == mask;
    for _ in 1..width {
        let Some(next) = stream.read_byte()? else { return Ok(None) };
        value = (value << 8) | next as u64;
        all_ones &= next == 0xFF;
    }
    Ok(Some((value, all_ones)))
}

/// TryReadElementHeader at the stream's position.
pub(crate) fn read_element_header(stream: &mut Src, parent_end: u64) -> Result<Option<StreamElement>, String> {
    let offset = stream.pos();
    let Some((id, _)) = read_vint(stream, true)? else { return Ok(None) };
    let Some((size, unknown)) = read_vint(stream, false)? else { return Ok(None) };
    let payload_offset = stream.pos();
    if !unknown && (size > i64::MAX as u64 || payload_offset as u128 + size as u128 > parent_end as u128) {
        return Ok(None);
    }
    Ok(Some(StreamElement { id, offset, payload_offset, size: if unknown { 0 } else { size }, unknown_size: unknown }))
}

fn read_element(stream: &mut Src, element: &StreamElement) -> Result<Vec<u8>, String> {
    stream.set_pos(element.payload_offset);
    stream.read_vec(element.size as usize)
}

/// Finds the Segment after the EBML header (shared with the stripper).
pub(crate) fn find_segment(stream: &mut Src, ebml: &StreamElement) -> Result<Option<StreamElement>, String> {
    let mut position = ebml.end();
    let length = stream.len();
    while position < length {
        stream.set_pos(position);
        let Some(candidate) = read_element_header(stream, length)? else { return Ok(None) };
        if candidate.id == SEGMENT_ID {
            return Ok(Some(candidate));
        }
        if candidate.unknown_size {
            return Ok(None);
        }
        position = candidate.end();
    }
    Ok(None)
}

pub(crate) fn read(path: &Path, metadata: &mut Collector) -> Result<(), String> {
    let mut stream = Src::open(path)?;
    let length = stream.len();
    let Some(ebml) = read_element_header(&mut stream, length)? else { return Ok(()) };
    if ebml.id != 0x1A45_DFA3 {
        return Ok(());
    }
    if ebml.size <= MAXIMUM_ELEMENT_READ_SIZE {
        let header = read_element(&mut stream, &ebml)?;
        read_ebml_header(&header, metadata);
    }

    let Some(segment) = find_segment(&mut stream, &ebml)? else { return Ok(()) };
    let segment_end = if segment.unknown_size { length } else { segment.end() };
    stream.set_pos(segment.payload_offset);
    while stream.pos() < segment_end {
        let start = stream.pos();
        let Some(element) = read_element_header(&mut stream, segment_end)? else { break };
        if !element.unknown_size
            && element.size <= MAXIMUM_ELEMENT_READ_SIZE
            && matches!(element.id, 0x1549_A966 | 0x1654_AE6B | 0x1254_C367)
        {
            let data = read_element(&mut stream, &element)?;
            match element.id {
                0x1549_A966 => read_info(&data, metadata),
                0x1654_AE6B => read_tracks(&data, metadata),
                _ => read_tags(&data, metadata),
            }
        }
        if element.unknown_size {
            break;
        }
        stream.set_pos(element.end());
        if stream.pos() <= start {
            break;
        }
    }
    Ok(())
}

fn read_ebml_header(data: &[u8], metadata: &mut Collector) {
    for element in get_elements(data) {
        let value = element.payload(data);
        match element.id {
            0x4282 => metadata.add("EBML", "Document Type", read_string(value)),
            0x4287 => metadata.add("EBML", "Document Type Version", read_unsigned(value).to_string()),
            0x4285 => metadata.add("EBML", "Document Type Read Version", read_unsigned(value).to_string()),
            0x42F7 => metadata.add("EBML", "EBML Read Version", read_unsigned(value).to_string()),
            0x42F2 => metadata.add("EBML", "Maximum ID Length", read_unsigned(value).to_string()),
            0x42F3 => metadata.add("EBML", "Maximum Size Length", read_unsigned(value).to_string()),
            _ => {}
        }
    }
}

fn read_info(data: &[u8], metadata: &mut Collector) {
    const GROUP: &str = "Matroska Info";
    let mut timestamp_scale: u64 = 1_000_000;
    let mut duration: Option<f64> = None;
    for element in get_elements(data) {
        let value = element.payload(data);
        match element.id {
            0x2A_D7B1 => {
                timestamp_scale = read_unsigned(value);
                metadata.add(GROUP, "Timestamp Scale", format!("{} ns", n0(timestamp_scale as i128)));
            }
            0x4489 => duration = Some(read_float(value)),
            0x4461 => {
                if value.len() == 8 {
                    let epoch = DateTime::utc(2001, 1, 1, 0, 0, 0);
                    let date = epoch.and_then(|epoch| epoch.add_ticks(read_signed(value) / 100));
                    metadata.add_date(GROUP, "Date UTC", date);
                }
            }
            0x7BA9 => metadata.add(GROUP, "Title", read_string(value)),
            0x4D80 => metadata.add(GROUP, "Muxing Application", read_string(value)),
            0x5741 => metadata.add(GROUP, "Writing Application", read_string(value)),
            0x7384 => metadata.add(GROUP, "Segment Filename", read_string(value)),
            0x73A4 => metadata.add(GROUP, "Segment UID", hex_upper(value)),
            _ => {}
        }
    }
    if let Some(duration) = duration {
        if duration > 0.0 {
            metadata.add_duration(GROUP, "Duration", duration * timestamp_scale as f64 / 1_000_000_000.0);
        }
    }
}

fn read_tracks(data: &[u8], metadata: &mut Collector) {
    let mut index = 0;
    for element in get_elements(data).into_iter().filter(|element| element.id == 0xAE) {
        index += 1;
        read_track(element.payload(data), metadata, index);
    }
}

fn milliseconds(value: &[u8]) -> String {
    format!("{} ms", fmt3(read_unsigned(value) as f64 / 1_000_000.0))
}

fn yes_no(value: &[u8]) -> &'static str {
    if read_unsigned(value) != 0 { "Yes" } else { "No" }
}

fn read_track(data: &[u8], metadata: &mut Collector, index: i32) {
    let group = format!("Track {index}");
    let group = group.as_str();
    let mut video: Option<&[u8]> = None;
    let mut audio: Option<&[u8]> = None;
    for element in get_elements(data) {
        let value = element.payload(data);
        match element.id {
            0xD7 => metadata.add(group, "Track Number", read_unsigned(value).to_string()),
            0x73C5 => metadata.add(group, "Track UID", read_unsigned(value).to_string()),
            0x83 => metadata.add(group, "Track Type", track_type(read_unsigned(value))),
            0xB9 => metadata.add(group, "Enabled", yes_no(value)),
            0x88 => metadata.add(group, "Default", yes_no(value)),
            0x55AA => metadata.add(group, "Forced", yes_no(value)),
            0x9C => metadata.add(group, "Lacing", yes_no(value)),
            0x23_E383 => metadata.add(group, "Default Frame Duration", milliseconds(value)),
            0x536E => metadata.add(group, "Name", read_string(value)),
            0x22_B59C => metadata.add(group, "Language", read_string(value)),
            0x22_B59D => metadata.add(group, "Language (BCP 47)", read_string(value)),
            0x86 => metadata.add(group, "Codec ID", read_string(value)),
            0x25_8688 => metadata.add(group, "Codec Name", read_string(value)),
            0x56AA => metadata.add(group, "Codec Delay", milliseconds(value)),
            0x56BB => metadata.add(group, "Seek Pre-roll", milliseconds(value)),
            0xE0 => video = Some(value),
            0xE1 => audio = Some(value),
            _ => {}
        }
    }
    if let Some(video) = video {
        read_video_track(video, metadata, group);
    }
    if let Some(audio) = audio {
        read_audio_track(audio, metadata, group);
    }
}

fn read_video_track(data: &[u8], metadata: &mut Collector, group: &str) {
    let mut width = 0i64;
    let mut height = 0i64;
    for element in get_elements(data) {
        let value = element.payload(data);
        match element.id {
            0xB0 => width = read_unsigned(value).min(i32::MAX as u64) as i64,
            0xBA => height = read_unsigned(value).min(i32::MAX as u64) as i64,
            0x54B0 => metadata.add(group, "Display Width", read_unsigned(value).to_string()),
            0x54BA => metadata.add(group, "Display Height", read_unsigned(value).to_string()),
            0x9A => metadata.add(
                group,
                "Interlaced",
                match read_unsigned(value) {
                    1 => "Yes",
                    2 => "No",
                    _ => "Unknown",
                },
            ),
            0x53B8 => metadata.add(group, "Stereo Mode", read_unsigned(value).to_string()),
            0x53C0 => metadata.add(group, "Alpha Mode", read_unsigned(value).to_string()),
            _ => {}
        }
    }
    metadata.add_size(group, width, height);
}

fn read_audio_track(data: &[u8], metadata: &mut Collector, group: &str) {
    for element in get_elements(data) {
        let value = element.payload(data);
        match element.id {
            0xB5 => metadata.add(group, "Sampling Frequency", format!("{} Hz", fmt3(read_float(value)))),
            0x78B5 => metadata.add(group, "Output Sampling Frequency", format!("{} Hz", fmt3(read_float(value)))),
            0x9F => metadata.add(group, "Channels", read_unsigned(value).to_string()),
            0x6264 => metadata.add(group, "Bit Depth", read_unsigned(value).to_string()),
            _ => {}
        }
    }
}

fn read_tags(data: &[u8], metadata: &mut Collector) {
    let mut tag_index = 0;
    for tag in get_elements(data).into_iter().filter(|element| element.id == 0x7373) {
        let tag_data = tag.payload(data);
        for child in get_elements(tag_data).into_iter().filter(|element| element.id == 0x67C8) {
            tag_index += 1;
            read_simple_tag(child.payload(tag_data), metadata, &format!("Tag {tag_index}"));
        }
    }
}

fn read_simple_tag(data: &[u8], metadata: &mut Collector, fallback_name: &str) {
    let mut name = fallback_name.to_string();
    let mut value: Option<String> = None;
    let mut nested: Vec<&[u8]> = Vec::new();
    for element in get_elements(data) {
        let payload = element.payload(data);
        match element.id {
            0x45A3 => name = read_string(payload),
            0x4487 => value = Some(read_string(payload)),
            0x4485 => value = Some(format!("{} bytes", n0(payload.len() as i128))),
            0x67C8 => nested.push(payload),
            _ => {}
        }
    }
    if let Some(value) = value {
        metadata.add("Matroska Tags", &name, value);
    }
    for child in nested {
        read_simple_tag(child, metadata, &name);
    }
}

struct MemoryElement {
    id: u64,
    payload_offset: usize,
    size: usize,
    unknown_size: bool,
}

impl MemoryElement {
    fn payload<'a>(&self, data: &'a [u8]) -> &'a [u8] {
        &data[self.payload_offset..self.payload_offset + self.size]
    }
}

fn get_elements(data: &[u8]) -> Vec<MemoryElement> {
    let mut elements = Vec::new();
    let mut position = 0usize;
    while position < data.len() && elements.len() < 100_000 {
        let Some(element) = read_memory_element(data, position) else { break };
        let unknown = element.unknown_size;
        position = element.payload_offset + element.size;
        elements.push(element);
        if unknown {
            break;
        }
    }
    elements
}

fn read_memory_vint(data: &[u8], position: &mut usize, keep_marker: bool) -> Option<(u64, bool)> {
    if *position >= data.len() || data[*position] == 0 {
        return None;
    }
    let first = data[*position];
    *position += 1;
    let width = vint_width(first);
    if width > if keep_marker { 4 } else { 8 } || *position + width - 1 > data.len() {
        return None;
    }
    let mask = (0xFFu32 >> width) as u8;
    let mut value = if keep_marker { first as u64 } else { (first & mask) as u64 };
    let mut all_ones = !keep_marker && (first & mask) == mask;
    for _ in 1..width {
        let next = data[*position];
        *position += 1;
        value = (value << 8) | next as u64;
        all_ones &= next == 0xFF;
    }
    Some((value, all_ones))
}

fn read_memory_element(data: &[u8], offset: usize) -> Option<MemoryElement> {
    let mut position = offset;
    let (id, _) = read_memory_vint(data, &mut position, true)?;
    let (mut size, unknown) = read_memory_vint(data, &mut position, false)?;
    if unknown || size > i32::MAX as u64 || position as u64 + size > data.len() as u64 {
        if !unknown {
            return None;
        }
        size = (data.len() - position) as u64;
    }
    Some(MemoryElement { id, payload_offset: position, size: size as usize, unknown_size: unknown })
}

fn read_unsigned(value: &[u8]) -> u64 {
    value[..value.len().min(8)].iter().fold(0u64, |result, &item| (result << 8) | item as u64)
}

fn read_signed(value: &[u8]) -> i64 {
    if value.is_empty() || value.len() > 8 {
        return 0;
    }
    let mut unsigned = read_unsigned(value);
    let bits = value.len() * 8;
    if value[0] & 0x80 != 0 && bits < 64 {
        unsigned |= u64::MAX << bits;
    }
    unsigned as i64
}

fn read_float(value: &[u8]) -> f64 {
    match value.len() {
        4 => f32::from_bits(u32::from_be_bytes(value.try_into().unwrap())) as f64,
        8 => f64::from_bits(u64::from_be_bytes(value.try_into().unwrap())),
        _ => 0.0,
    }
}

fn read_string(value: &[u8]) -> String {
    let text = match std::str::from_utf8(value) {
        Ok(text) => text.to_string(),
        Err(_) => latin1(value),
    };
    trim_end_chars(&text, &['\0'])
}

fn track_type(value: u64) -> String {
    match value {
        1 => "Video".into(),
        2 => "Audio".into(),
        3 => "Complex".into(),
        0x10 => "Logo".into(),
        0x11 => "Subtitle".into(),
        0x12 => "Buttons".into(),
        0x20 => "Control".into(),
        0x21 => "Metadata".into(),
        _ => value.to_string(),
    }
}
