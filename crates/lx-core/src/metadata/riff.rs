//! RiffMetadataReader: WebP and AVI.

use std::path::Path;

use super::image::checked_abs;
use super::util::{ascii, decode_text, fmt3, le16, le32, Collector, Src};
use super::{tiff, xmp};

const MAXIMUM_CHUNK_READ_SIZE: u64 = 32 * 1024 * 1024;

/// RiffMetadataReader.FourCc (ASCII, not trimmed).
fn four_cc(data: &[u8]) -> String {
    ascii(&data[..4])
}

fn u24le(data: &[u8], offset: usize) -> i64 {
    data[offset] as i64 | (data[offset + 1] as i64) << 8 | (data[offset + 2] as i64) << 16
}

pub(crate) fn read_webp(path: &Path, metadata: &mut Collector) -> Result<(), String> {
    let mut stream = Src::open(path)?;
    stream.set_pos(12);
    let mut frame_count = 0;
    let mut header = [0u8; 8];
    while stream.pos() + 8 <= stream.len() {
        stream.read_exact(&mut header)?;
        let kind = four_cc(&header);
        let size = le32(&header, 4) as u64;
        let next = stream.pos() + size + (size & 1);
        if next > stream.len() {
            break;
        }
        let data = if size <= MAXIMUM_CHUNK_READ_SIZE && size > 0 { stream.read_vec(size as usize)? } else { Vec::new() };
        let span = &data[..];
        match kind.as_str() {
            "VP8X" if span.len() >= 10 => {
                metadata.add_size("WebP", 1 + u24le(span, 4), 1 + u24le(span, 7));
                let mut features = Vec::new();
                if span[0] & 0x20 != 0 {
                    features.push("ICC profile");
                }
                if span[0] & 0x10 != 0 {
                    features.push("Alpha");
                }
                if span[0] & 0x08 != 0 {
                    features.push("EXIF");
                }
                if span[0] & 0x04 != 0 {
                    features.push("XMP");
                }
                if span[0] & 0x02 != 0 {
                    features.push("Animation");
                }
                metadata.add("WebP", "Features", features.join(", "));
            }
            "VP8 " if span.len() >= 10 && span[3..6] == [0x9D, 0x01, 0x2A] => {
                metadata.add_size("WebP", (le16(span, 6) & 0x3FFF) as i64, (le16(span, 8) & 0x3FFF) as i64);
                metadata.add("WebP", "Compression", "Lossy VP8");
            }
            "VP8L" if span.len() >= 5 && span[0] == 0x2F => {
                let width = 1 + span[1] as i64 + (((span[2] & 0x3F) as i64) << 8);
                let height =
                    1 + ((span[2] as i64 >> 6) | ((span[3] as i64) << 2) | (((span[4] & 0x0F) as i64) << 10));
                metadata.add_size("WebP", width, height);
                metadata.add("WebP", "Compression", "Lossless VP8L");
            }
            "ANIM" if span.len() >= 6 => {
                let loops = le16(span, 4);
                metadata.add(
                    "WebP",
                    "Animation Loop Count",
                    if loops == 0 { "Infinite".to_string() } else { loops.to_string() },
                );
            }
            "ANMF" => frame_count += 1,
            "EXIF" => {
                let exif = if span.starts_with(b"Exif\0\0") { &span[6..] } else { span };
                tiff::read(exif, metadata, "EXIF");
            }
            "XMP " => xmp::read(span, metadata),
            "ICCP" => tiff::read_icc(span, metadata),
            _ => {}
        }
        stream.set_pos(next);
    }
    if frame_count > 0 {
        metadata.add("WebP", "Animation Frames", frame_count.to_string());
    }
    Ok(())
}

struct StreamContext {
    index: i32,
    kind: String,
    group: String,
}

pub(crate) fn read_avi(path: &Path, metadata: &mut Collector) -> Result<(), String> {
    let mut stream = Src::open(path)?;
    let mut stream_index = 0;
    let end = stream.len();
    read_avi_chunks(&mut stream, 12, end, metadata, &mut stream_index, None)
}

fn read_avi_chunks(
    stream: &mut Src,
    start: u64,
    end: u64,
    metadata: &mut Collector,
    stream_index: &mut i32,
    mut context: Option<&mut StreamContext>,
) -> Result<(), String> {
    stream.set_pos(start);
    let mut header = [0u8; 8];
    let mut list_type = [0u8; 4];
    while stream.pos() + 8 <= end {
        stream.read_exact(&mut header)?;
        let kind = four_cc(&header);
        let size = le32(&header, 4) as u64;
        let content_start = stream.pos();
        let chunk_end = content_start + size;
        let next = chunk_end + (size & 1);
        if chunk_end > end || chunk_end > stream.len() {
            break;
        }

        if kind == "LIST" && size >= 4 {
            stream.read_exact(&mut list_type)?;
            match four_cc(&list_type).as_str() {
                "strl" => {
                    *stream_index += 1;
                    let mut child = StreamContext {
                        index: *stream_index,
                        kind: String::new(),
                        group: format!("Track {}", *stream_index),
                    };
                    read_avi_chunks(stream, content_start + 4, chunk_end, metadata, stream_index, Some(&mut child))?;
                }
                "INFO" => read_avi_info(stream, content_start + 4, chunk_end, metadata)?,
                "hdrl" | "odml" => {
                    read_avi_chunks(stream, content_start + 4, chunk_end, metadata, stream_index, context.as_deref_mut())?
                }
                _ => {}
            }
        } else if size <= MAXIMUM_CHUNK_READ_SIZE {
            let data = if size > 0 { stream.read_vec(size as usize)? } else { Vec::new() };
            if kind == "avih" {
                read_avi_header(&data, metadata);
            } else if kind == "strh" {
                if let Some(context) = context.as_deref_mut() {
                    read_avi_stream_header(&data, context, metadata);
                }
            } else if kind == "strf" {
                if let Some(context) = context.as_deref_mut() {
                    read_avi_stream_format(&data, context, metadata)?;
                }
            }
        }
        stream.set_pos(next);
    }
    Ok(())
}

fn read_avi_header(data: &[u8], metadata: &mut Collector) {
    if data.len() < 40 {
        return;
    }
    let microseconds_per_frame = le32(data, 0);
    let max_bytes_per_second = le32(data, 4);
    let total_frames = le32(data, 16);
    metadata.add_opt(
        "AVI",
        "Frame Rate",
        (microseconds_per_frame > 0).then(|| format!("{} fps", fmt3(1_000_000.0 / microseconds_per_frame as f64))),
    );
    metadata.add("AVI", "Frame Count", total_frames.to_string());
    if microseconds_per_frame > 0 {
        // uint * uint wraps in C# (unchecked) before the division.
        let product = total_frames.wrapping_mul(microseconds_per_frame);
        metadata.add_duration("AVI", "Duration", product as f64 / 1_000_000.0);
    }
    metadata.add_opt(
        "AVI",
        "Maximum Data Rate",
        (max_bytes_per_second > 0).then(|| format!("{} Mbps", fmt3(max_bytes_per_second as f64 * 8.0 / 1_000_000.0))),
    );
    metadata.add("AVI", "Stream Count", le32(data, 24).to_string());
    metadata.add_size("AVI", le32(data, 32) as i32 as i64, le32(data, 36) as i32 as i64);
}

fn read_avi_stream_header(data: &[u8], context: &mut StreamContext, metadata: &mut Collector) {
    if data.len() < 48 {
        return;
    }
    context.kind = four_cc(data);
    context.group = match context.kind.as_str() {
        "vids" => format!("Video Track {}", context.index),
        "auds" => format!("Audio Track {}", context.index),
        "txts" => format!("Text Track {}", context.index),
        _ => format!("Track {}", context.index),
    };
    let group = context.group.clone();
    let stream_type = match context.kind.as_str() {
        "vids" => "Video".to_string(),
        "auds" => "Audio".to_string(),
        "txts" => "Text".to_string(),
        other => other.to_string(),
    };
    metadata.add(&group, "Stream Type", stream_type);
    metadata.add(&group, "Codec", four_cc(&data[4..8]));
    let scale = le32(data, 20);
    let rate = le32(data, 24);
    let length = le32(data, 32);
    if scale > 0 && rate > 0 {
        let name = if context.kind == "vids" { "Frame Rate" } else { "Rate" };
        metadata.add(&group, name, fmt3(rate as f64 / scale as f64));
        metadata.add_duration(&group, "Duration", length as f64 * scale as f64 / rate as f64);
    }
    metadata.add(&group, "Length", length.to_string());
    let sample_size = le32(data, 44);
    if sample_size > 0 {
        metadata.add(&group, "Sample Size", format!("{sample_size} bytes"));
    }
}

fn read_avi_stream_format(data: &[u8], context: &StreamContext, metadata: &mut Collector) -> Result<(), String> {
    let group = context.group.as_str();
    if context.kind == "vids" && data.len() >= 20 {
        let height = checked_abs(le32(data, 8) as i32)?;
        metadata.add_size(group, le32(data, 4) as i32 as i64, height as i64);
        metadata.add(group, "Bits Per Pixel", le16(data, 14).to_string());
        metadata.add(group, "Compression", four_cc(&data[16..20]));
    } else if context.kind == "auds" && data.len() >= 16 {
        metadata.add(group, "Audio Format", wave_format(le16(data, 0)));
        metadata.add(group, "Channels", le16(data, 2).to_string());
        metadata.add(group, "Sample Rate", format!("{} Hz", le32(data, 4)));
        metadata.add(group, "Average Bitrate", format!("{} kbps", fmt3(le32(data, 8) as f64 * 8.0 / 1000.0)));
        metadata.add(group, "Bits Per Sample", le16(data, 14).to_string());
    }
    Ok(())
}

fn read_avi_info(stream: &mut Src, start: u64, end: u64, metadata: &mut Collector) -> Result<(), String> {
    stream.set_pos(start);
    let mut header = [0u8; 8];
    while stream.pos() + 8 <= end {
        stream.read_exact(&mut header)?;
        let kind = four_cc(&header);
        let size = le32(&header, 4) as u64;
        let next = stream.pos() + size + (size & 1);
        if next > end {
            break;
        }
        if size <= 1024 * 1024 {
            let value = stream.read_vec(size as usize)?;
            let name = match kind.as_str() {
                "INAM" => "Title",
                "IART" => "Artist",
                "ICMT" => "Comment",
                "ICOP" => "Copyright",
                "ICRD" => "Creation Date",
                "ISFT" => "Software",
                "IGNR" => "Genre",
                "IKEY" => "Keywords",
                "ISBJ" => "Subject",
                "ISRC" => "Source",
                "ITCH" => "Technician",
                "IDIT" => "Date/Time Original",
                other => other,
            }
            .to_string();
            metadata.add("AVI Info", &name, decode_text(&value));
        }
        stream.set_pos(next);
    }
    Ok(())
}

fn wave_format(value: u16) -> String {
    match value {
        1 => "PCM".into(),
        2 => "Microsoft ADPCM".into(),
        3 => "IEEE float".into(),
        6 => "A-law".into(),
        7 => "mu-law".into(),
        0x50 => "MPEG".into(),
        0x55 => "MP3".into(),
        0x00FF => "AAC".into(),
        0x0161 => "Windows Media Audio".into(),
        0x2000 => "AC-3".into(),
        _ => format!("0x{value:04X}"),
    }
}
