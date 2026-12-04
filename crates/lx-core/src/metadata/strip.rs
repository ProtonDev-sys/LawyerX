//! MetadataStripper: JPEG/PNG/GIF are rewritten through a temporary file; WebP, AVI,
//! ISO base media, Matroska and ASF metadata is overwritten in place (same file length).

use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};

use super::asf;
use super::image::read_jpeg_marker;
use super::iso::read_box_header;
use super::matroska::{find_segment, read_element_header, StreamElement};
use super::util::{ascii, be32, extension, file_name, io_err, le32, le64, Src, EOF_PLAIN};
use super::{detect, Format};

pub(crate) fn is_iso_video_path(path: &Path) -> bool {
    matches!(extension(path).to_lowercase().as_str(), ".mp4" | ".m4v" | ".mov" | ".3gp" | ".3g2" | ".mqv")
}

pub(crate) fn strip(path: &Path) -> Result<(), String> {
    match detect(path)? {
        Format::Jpeg => rewrite(path, rewrite_jpeg),
        Format::Png => rewrite(path, rewrite_png),
        Format::Gif => rewrite(path, rewrite_gif),
        Format::WebP => strip_webp(path),
        Format::Avi => strip_avi(path),
        Format::IsoBaseMedia if is_iso_video_path(path) => strip_iso_base_media(path),
        Format::Matroska => strip_matroska(path),
        Format::Asf => strip_asf(path),
        _ => Err(format!("Metadata stripping is not supported for {} files.", extension(path))),
    }
}

type Output = BufWriter<File>;

fn write(output: &mut Output, data: &[u8]) -> Result<(), String> {
    output.write_all(data).map_err(io_err)
}

/// CopyBytes: fails when the input ends early.
fn copy_bytes(input: &mut Src, output: &mut Output, count: u64) -> Result<(), String> {
    let mut buffer = vec![0u8; 64 * 1024];
    let mut left = count;
    while left > 0 {
        let request = left.min(buffer.len() as u64) as usize;
        let read = input.read(&mut buffer[..request])?;
        if read == 0 {
            return Err(EOF_PLAIN.into());
        }
        write(output, &buffer[..read])?;
        left -= read as u64;
    }
    Ok(())
}

fn copy_rest(input: &mut Src, output: &mut Output) -> Result<(), String> {
    let mut buffer = vec![0u8; 64 * 1024];
    loop {
        let read = input.read(&mut buffer)?;
        if read == 0 {
            return Ok(());
        }
        write(output, &buffer[..read])?;
    }
}

fn read_byte_or_eof(input: &mut Src) -> Result<u8, String> {
    input.read_byte()?.ok_or_else(|| EOF_PLAIN.to_string())
}

fn rewrite_jpeg(input: &mut Src, output: &mut Output) -> Result<bool, String> {
    if input.read_byte()? != Some(0xFF) || input.read_byte()? != Some(0xD8) {
        return Err("Invalid JPEG header.".into());
    }
    write(output, &[0xFF, 0xD8])?;
    let mut changed = false;
    let mut length_bytes = [0u8; 2];
    while let Some(marker) = read_jpeg_marker(input)? {
        if marker == 0xD9 {
            write(output, &[0xFF, marker])?;
            return Ok(changed);
        }
        if marker == 0x01 || (0xD0..=0xD7).contains(&marker) {
            write(output, &[0xFF, marker])?;
            continue;
        }
        input.read_exact(&mut length_bytes)?;
        let length = u16::from_be_bytes(length_bytes) as i64 - 2;
        if length < 0 || length > input.len() as i64 - input.pos() as i64 {
            return Err("Invalid JPEG segment length.".into());
        }
        if matches!(marker, 0xE1 | 0xED | 0xFE) {
            input.skip(length as u64);
            changed = true;
        } else {
            write(output, &[0xFF, marker])?;
            write(output, &length_bytes)?;
            copy_bytes(input, output, length as u64)?;
        }
        if marker == 0xDA {
            copy_rest(input, output)?;
            return Ok(changed);
        }
    }
    Err("JPEG end marker was not found.".into())
}

fn rewrite_png(input: &mut Src, output: &mut Output) -> Result<bool, String> {
    let mut signature = [0u8; 8];
    input.read_exact(&mut signature)?;
    if signature != [0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A] {
        return Err("Invalid PNG header.".into());
    }
    write(output, &signature)?;
    let mut changed = false;
    let mut header = [0u8; 8];
    while input.pos() + 12 <= input.len() {
        input.read_exact(&mut header)?;
        let size = be32(&header, 0) as u64;
        if size as i64 > input.len() as i64 - input.pos() as i64 - 4 {
            return Err("Invalid PNG chunk length.".into());
        }
        let kind = ascii(&header[4..]);
        if matches!(kind.as_str(), "eXIf" | "tEXt" | "zTXt" | "iTXt" | "tIME") {
            input.skip(size + 4);
            changed = true;
        } else {
            write(output, &header)?;
            copy_bytes(input, output, size + 4)?;
        }
        if kind == "IEND" {
            return Ok(changed);
        }
    }
    Err("PNG end chunk was not found.".into())
}

fn rewrite_gif(input: &mut Src, output: &mut Output) -> Result<bool, String> {
    let mut header = [0u8; 13];
    input.read_exact(&mut header)?;
    if &header[..6] != b"GIF87a" && &header[..6] != b"GIF89a" {
        return Err("Invalid GIF header.".into());
    }
    write(output, &header)?;
    if header[10] & 0x80 != 0 {
        copy_bytes(input, output, 3u64 << ((header[10] & 7) + 1))?;
    }
    let mut changed = false;
    let mut descriptor = [0u8; 9];
    while input.pos() < input.len() {
        let Some(introducer) = input.read_byte()? else { break };
        match introducer {
            0x3B => {
                write(output, &[introducer])?;
                return Ok(changed);
            }
            0x2C => {
                write(output, &[introducer])?;
                input.read_exact(&mut descriptor)?;
                write(output, &descriptor)?;
                if descriptor[8] & 0x80 != 0 {
                    copy_bytes(input, output, 3u64 << ((descriptor[8] & 7) + 1))?;
                }
                let minimum_code_size = read_byte_or_eof(input)?;
                write(output, &[minimum_code_size])?;
                copy_gif_sub_blocks(input, output)?;
            }
            0x21 => {
                let label = read_byte_or_eof(input)?;
                if label == 0xFE || label == 0x01 {
                    let first_block_size = read_byte_or_eof(input)?;
                    input.skip(first_block_size as u64);
                    skip_gif_sub_blocks(input)?;
                    changed = true;
                } else if label == 0xFF {
                    let size = read_byte_or_eof(input)?;
                    let identifier = input.read_vec(size as usize)?;
                    if ascii(&identifier).starts_with("XMP DataXMP") {
                        skip_gif_sub_blocks(input)?;
                        changed = true;
                    } else {
                        write(output, &[0x21, label, size])?;
                        write(output, &identifier)?;
                        copy_gif_sub_blocks(input, output)?;
                    }
                } else {
                    write(output, &[0x21, label])?;
                    let first_block_size = read_byte_or_eof(input)?;
                    write(output, &[first_block_size])?;
                    copy_bytes(input, output, first_block_size as u64)?;
                    copy_gif_sub_blocks(input, output)?;
                }
            }
            _ => return Err("Invalid GIF block.".into()),
        }
    }
    Err("GIF trailer was not found.".into())
}

fn skip_gif_sub_blocks(input: &mut Src) -> Result<(), String> {
    loop {
        let size = read_byte_or_eof(input)?;
        if size == 0 {
            return Ok(());
        }
        input.skip(size as u64);
    }
}

fn copy_gif_sub_blocks(input: &mut Src, output: &mut Output) -> Result<(), String> {
    loop {
        let size = read_byte_or_eof(input)?;
        write(output, &[size])?;
        if size == 0 {
            return Ok(());
        }
        copy_bytes(input, output, size as u64)?;
    }
}

/// OverwriteRiffChunkAsJunk.
fn overwrite_riff_chunk_as_junk(stream: &mut Src, offset: u64, total_size: u64) -> Result<(), String> {
    stream.write_at(offset, b"JUNK")?;
    stream.write_zeros(offset + 8, total_size - 8)
}

fn strip_webp(path: &Path) -> Result<(), String> {
    let mut stream = Src::open_rw(path)?;
    let mut riff = [0u8; 12];
    stream.read_exact(&mut riff)?;
    let mut ranges: Vec<(u64, u64)> = Vec::new();
    let mut feature_flags_offset: Option<u64> = None;
    let mut position = 12u64;
    let mut header = [0u8; 8];
    while position + 8 <= stream.len() {
        stream.set_pos(position);
        stream.read_exact(&mut header)?;
        let kind = ascii(&header[..4]);
        let size = le32(&header, 4) as u64;
        let end = position + 8 + size + (size & 1);
        if end > stream.len() {
            return Err("Invalid WebP chunk length.".into());
        }
        if kind == "EXIF" || kind == "XMP " {
            ranges.push((position, 8 + size + (size & 1)));
        } else if kind == "VP8X" && size >= 1 {
            feature_flags_offset = Some(position + 8);
        }
        position = end;
    }
    for &(offset, total_size) in &ranges {
        overwrite_riff_chunk_as_junk(&mut stream, offset, total_size)?;
    }
    if let Some(offset) = feature_flags_offset {
        if !ranges.is_empty() {
            stream.set_pos(offset);
            let flags = stream.read_byte()?.map(|v| v as i32).unwrap_or(-1);
            stream.write_at(offset, &[(flags & !0x0C) as u8])?;
        }
    }
    stream.sync()
}

fn strip_avi(path: &Path) -> Result<(), String> {
    let mut stream = Src::open_rw(path)?;
    let mut ranges = Vec::new();
    let end = stream.len();
    collect_avi_info_ranges(&mut stream, 12, end, &mut ranges)?;
    for (offset, total_size) in ranges {
        overwrite_riff_chunk_as_junk(&mut stream, offset, total_size)?;
    }
    stream.sync()
}

fn collect_avi_info_ranges(stream: &mut Src, start: u64, end: u64, ranges: &mut Vec<(u64, u64)>) -> Result<(), String> {
    let mut position = start;
    let mut header = [0u8; 8];
    let mut list_type = [0u8; 4];
    while position + 8 <= end {
        stream.set_pos(position);
        stream.read_exact(&mut header)?;
        let kind = ascii(&header[..4]);
        let size = le32(&header, 4) as u64;
        let chunk_end = position + 8 + size;
        let next = chunk_end + (size & 1);
        if chunk_end > end {
            return Err("Invalid AVI chunk length.".into());
        }
        if kind == "LIST" && size >= 4 {
            stream.read_exact(&mut list_type)?;
            if &list_type == b"INFO" {
                ranges.push((position, 8 + size + (size & 1)));
            } else if &list_type == b"hdrl" || &list_type == b"odml" {
                collect_avi_info_ranges(stream, position + 12, chunk_end, ranges)?;
            }
        }
        position = next;
    }
    Ok(())
}

struct IsoRange {
    offset: u64,
    payload_offset: u64,
    end: u64,
}

fn strip_iso_base_media(path: &Path) -> Result<(), String> {
    let mut stream = Src::open_rw(path)?;
    let mut ranges = Vec::new();
    let mut position = 0u64;
    let length = stream.len();
    while position + 8 <= length {
        let Some(item) = read_box_header(&mut stream, position, length)? else { break };
        if item.kind == "moov" {
            collect_iso_metadata_ranges(&mut stream, item.payload_offset(), item.end(), "moov", &mut ranges)?;
        }
        position = item.end();
    }
    for range in ranges {
        stream.write_at(range.offset + 4, b"free")?;
        stream.write_zeros(range.payload_offset, range.end - range.payload_offset)?;
    }
    stream.sync()
}

fn collect_iso_metadata_ranges(
    stream: &mut Src,
    start: u64,
    end: u64,
    parent_type: &str,
    ranges: &mut Vec<IsoRange>,
) -> Result<(), String> {
    let mut position = start;
    while position + 8 <= end {
        let Some(item) = read_box_header(stream, position, end)? else { break };
        if item.kind == "udta" || (item.kind == "meta" && matches!(parent_type, "moov" | "trak")) {
            ranges.push(IsoRange { offset: item.offset, payload_offset: item.payload_offset(), end: item.end() });
        } else if item.kind == "moov" || item.kind == "trak" {
            collect_iso_metadata_ranges(stream, item.payload_offset(), item.end(), &item.kind, ranges)?;
        }
        position = item.end();
    }
    Ok(())
}

fn strip_matroska(path: &Path) -> Result<(), String> {
    let mut stream = Src::open_rw(path)?;
    let length = stream.len();
    let Some(ebml) = read_element_header(&mut stream, length)? else { return Ok(()) };
    let Some(segment) = find_segment(&mut stream, &ebml)? else { return Ok(()) };

    let segment_end = if segment.unknown_size { length } else { segment.end() };
    let mut ranges: Vec<StreamElement> = Vec::new();
    let mut position = segment.payload_offset;
    while position < segment_end {
        stream.set_pos(position);
        let Some(element) = read_element_header(&mut stream, segment_end)? else { break };
        if element.id == 0x1254_C367 {
            ranges.push(element);
        } else if !element.unknown_size && element.id == 0x1549_A966 {
            collect_matroska_leaf_ranges(
                &mut stream,
                &element,
                &[0x7BA9, 0x4461, 0x4D80, 0x5741, 0x7384, 0x3C_83AB, 0x3E_83BB],
                &mut ranges,
            )?;
        } else if !element.unknown_size && element.id == 0x1654_AE6B {
            collect_matroska_track_names(&mut stream, &element, &mut ranges)?;
        }
        if element.unknown_size {
            break;
        }
        position = element.end();
    }
    for range in &ranges {
        overwrite_as_ebml_void(&mut stream, range)?;
    }
    stream.sync()
}

fn collect_matroska_leaf_ranges(
    stream: &mut Src,
    parent: &StreamElement,
    target_ids: &[u64],
    ranges: &mut Vec<StreamElement>,
) -> Result<(), String> {
    let mut position = parent.payload_offset;
    while position < parent.end() {
        stream.set_pos(position);
        let Some(child) = read_element_header(stream, parent.end())? else { break };
        if target_ids.contains(&child.id) {
            ranges.push(child);
        }
        if child.unknown_size {
            break;
        }
        position = child.end();
    }
    Ok(())
}

fn collect_matroska_track_names(
    stream: &mut Src,
    tracks: &StreamElement,
    ranges: &mut Vec<StreamElement>,
) -> Result<(), String> {
    let mut position = tracks.payload_offset;
    while position < tracks.end() {
        stream.set_pos(position);
        let Some(track) = read_element_header(stream, tracks.end())? else { break };
        if track.id == 0xAE && !track.unknown_size {
            collect_matroska_leaf_ranges(stream, &track, &[0x536E], ranges)?;
        }
        if track.unknown_size {
            break;
        }
        position = track.end();
    }
    Ok(())
}

/// OverwriteAsEbmlVoid: the element becomes an EBML Void of the same total size.
fn overwrite_as_ebml_void(stream: &mut Src, element: &StreamElement) -> Result<(), String> {
    let total_size = element.total_size() as i64;
    let mut size_width = 1u32;
    let payload_size;
    loop {
        let candidate = total_size - 1 - size_width as i64;
        let maximum: u64 = if size_width == 8 { (1u64 << 56) - 2 } else { (1u64 << (size_width * 7)) - 2 };
        if candidate >= 0 && candidate as u64 <= maximum {
            payload_size = candidate as u64;
            break;
        }
        size_width += 1;
        if size_width > 8 {
            return Err("Matroska element is too large to replace with Void.".into());
        }
    }
    let mut header = [0u8; 9];
    header[0] = 0xEC;
    let mut encoded = payload_size | (1u64 << (size_width * 7));
    for index in (1..=size_width as usize).rev() {
        header[index] = encoded as u8;
        encoded >>= 8;
    }
    stream.write_at(element.offset, &header[..size_width as usize + 1])?;
    let after_header = element.offset + size_width as u64 + 1;
    stream.write_zeros(after_header, payload_size)
}

fn strip_asf(path: &Path) -> Result<(), String> {
    let mut stream = Src::open_rw(path)?;
    let mut header = [0u8; 30];
    stream.read_exact(&mut header)?;
    if header[..16] != asf::HEADER_OBJECT {
        return Ok(());
    }
    let header_end = le64(&header, 16).min(stream.len());
    let count = le32(&header, 24);
    let mut ranges: Vec<(u64, u64)> = Vec::new();
    let mut position = 30u64;
    let mut object_header = [0u8; 24];
    let mut index = 0u32;
    while index < count && position + 24 <= header_end {
        stream.set_pos(position);
        stream.read_exact(&mut object_header)?;
        let id = &object_header[..16];
        let size = le64(&object_header, 16);
        if size < 24 || size > i64::MAX as u64 || position as u128 + size as u128 > header_end as u128 {
            break;
        }
        if id == asf::CONTENT_DESCRIPTION_OBJECT || id == asf::EXTENDED_CONTENT_DESCRIPTION_OBJECT {
            ranges.push((position, size));
        } else if id == asf::HEADER_EXTENSION_OBJECT {
            collect_asf_extension_metadata(&mut stream, position + 24, size as i64 - 24, &mut ranges)?;
        }
        position += size;
        index += 1;
    }
    for (offset, size) in ranges {
        stream.write_at(offset, &asf::PADDING_OBJECT)?;
        stream.write_zeros(offset + 24, size - 24)?;
    }
    stream.sync()
}

fn collect_asf_extension_metadata(
    stream: &mut Src,
    offset: u64,
    payload_size: i64,
    ranges: &mut Vec<(u64, u64)>,
) -> Result<(), String> {
    if payload_size < 22 {
        return Ok(());
    }
    stream.set_pos(offset + 18);
    let mut size_bytes = [0u8; 4];
    stream.read_exact(&mut size_bytes)?;
    let extension_size = u32::from_le_bytes(size_bytes) as u64;
    let mut position = offset + 22;
    let end = (position + extension_size).min(offset + payload_size as u64);
    let mut header = [0u8; 24];
    while position + 24 <= end {
        stream.set_pos(position);
        stream.read_exact(&mut header)?;
        let id = &header[..16];
        let size = le64(&header, 16);
        if size < 24 || size > i64::MAX as u64 || position as u128 + size as u128 > end as u128 {
            break;
        }
        if id == asf::METADATA_OBJECT || id == asf::METADATA_LIBRARY_OBJECT {
            ranges.push((position, size));
        }
        position += size;
    }
    Ok(())
}

// ---------------------------------------------------------------------------------------
// Temp-file rewrite (MetadataStripper.Rewrite)
// ---------------------------------------------------------------------------------------

fn temporary_path(path: &Path) -> Result<PathBuf, String> {
    let directory = path.parent().ok_or_else(|| "The file has no parent directory.".to_string())?;
    Ok(directory.join(format!(".{}.{}.tmp", file_name(path), new_guid_n())))
}

/// 32 lowercase hex digits, like `Guid.NewGuid().ToString("N")`.
fn new_guid_n() -> String {
    use std::collections::hash_map::RandomState;
    use std::hash::{BuildHasher, Hasher};
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let mut out = String::new();
    for _ in 0..2 {
        let mut hasher = RandomState::new().build_hasher();
        hasher.write_u64(COUNTER.fetch_add(1, Ordering::Relaxed));
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        hasher.write_u128(nanos);
        hasher.write_u32(std::process::id());
        out.push_str(&format!("{:016x}", hasher.finish()));
    }
    out
}

fn rewrite(path: &Path, transform: fn(&mut Src, &mut Output) -> Result<bool, String>) -> Result<(), String> {
    let temporary = temporary_path(path)?;
    let original = std::fs::metadata(path).map_err(io_err)?;
    let mut copying = false;
    let result = rewrite_inner(path, &temporary, &original, transform, &mut copying);
    // Once a copy over the original has started, the stripped file may be the only whole
    // copy left, so it stays (ShareX deletes it here).
    if result.is_err() && temporary.exists() && !copying {
        let _ = std::fs::remove_file(&temporary);
    }
    result
}

fn rewrite_inner(
    path: &Path,
    temporary: &Path,
    original: &std::fs::Metadata,
    transform: fn(&mut Src, &mut Output) -> Result<bool, String>,
    copying: &mut bool,
) -> Result<(), String> {
    let changed = {
        let mut input = Src::open(path)?;
        let mut options = File::options();
        options.write(true).create_new(true);
        #[cfg(windows)]
        {
            use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
            // Carry the original's attributes (hidden, system, ...) except read-only, which
            // is restored after the replace.
            // FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_SYSTEM | FILE_ATTRIBUTE_ARCHIVE.
            const CARRIED_ATTRIBUTES: u32 = 0x2 | 0x4 | 0x20;
            options.attributes(original.file_attributes() & CARRIED_ATTRIBUTES);
        }
        let file = options.open(temporary).map_err(io_err)?;
        let mut output = BufWriter::with_capacity(64 * 1024, file);
        let changed = transform(&mut input, &mut output)?;
        let file = output.into_inner().map_err(|error| error.error().to_string())?;
        file.sync_all().map_err(io_err)?;
        changed
    };
    if !changed {
        std::fs::remove_file(temporary).map_err(io_err)?;
        return Ok(());
    }
    if std::fs::rename(temporary, path).is_err() {
        *copying = true;
        std::fs::copy(temporary, path).map_err(|e| format!("{} (the stripped file is kept at {})", io_err(e), temporary.display()))?;
        std::fs::remove_file(temporary).map_err(io_err)?;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::FileTimesExt;
        if let Ok(created) = original.created() {
            let file = File::options().write(true).open(path).map_err(io_err)?;
            file.set_times(std::fs::FileTimes::new().set_created(created)).map_err(io_err)?;
        }
    }
    std::fs::set_permissions(path, original.permissions()).map_err(io_err)?;
    Ok(())
}

