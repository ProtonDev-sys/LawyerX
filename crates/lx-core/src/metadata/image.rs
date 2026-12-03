//! ImageMetadataReader: JPEG, PNG, GIF, BMP and ICO (TIFF and WebP are delegated).

use std::collections::BTreeMap;
use std::path::Path;

use super::util::{
    ascii, be16, be32, decode_text, fixed, latin1, le16, le32, round_trip, utf8_lossy, Collector,
    DateTime, Src,
};
use super::{riff, tiff, xmp, Format};

const MAXIMUM_METADATA_CHUNK_SIZE: usize = 32 * 1024 * 1024;

pub(crate) fn read(path: &Path, format: Format, metadata: &mut Collector) -> Result<(), String> {
    match format {
        Format::Jpeg => read_jpeg(path, metadata),
        Format::Png => read_png(path, metadata),
        Format::Gif => read_gif(path, metadata),
        Format::Bmp => read_bmp(path, metadata),
        Format::Tiff => tiff::read_file(path, metadata),
        Format::WebP => riff::read_webp(path, metadata),
        Format::Icon => read_icon(path, metadata),
        _ => Ok(()),
    }
}

/// ImageMetadataReader.TryReadJpegMarker (shared with the stripper).
pub(crate) fn read_jpeg_marker(stream: &mut Src) -> Result<Option<u8>, String> {
    loop {
        match stream.read_byte()? {
            None => return Ok(None),
            Some(0xFF) => break,
            Some(_) => {}
        }
    }
    loop {
        match stream.read_byte()? {
            None => return Ok(None),
            Some(0xFF) => {}
            Some(0) => return Ok(None),
            Some(marker) => return Ok(Some(marker)),
        }
    }
}

fn read_jpeg(path: &Path, metadata: &mut Collector) -> Result<(), String> {
    let mut stream = Src::open(path)?;
    if stream.read_byte()? != Some(0xFF) || stream.read_byte()? != Some(0xD8) {
        return Ok(());
    }

    let mut icc_chunks: BTreeMap<u8, Vec<u8>> = BTreeMap::new();
    let mut icc_chunk_count = 0u8;
    let mut length_bytes = [0u8; 2];
    while let Some(marker) = read_jpeg_marker(&mut stream)? {
        if marker == 0xD9 || marker == 0xDA {
            break;
        }
        if marker == 0x01 || (0xD0..=0xD7).contains(&marker) {
            continue;
        }
        if !stream.try_read_exact(&mut length_bytes)? {
            break;
        }
        let length = u16::from_be_bytes(length_bytes) as i64 - 2;
        if length < 0 || length as usize > MAXIMUM_METADATA_CHUNK_SIZE || length > stream.len() as i64 - stream.pos() as i64 {
            break;
        }
        let span = stream.read_vec(length as usize)?;

        if is_start_of_frame(marker) && span.len() >= 6 {
            metadata.add("JPEG", "Encoding Process", jpeg_encoding(marker));
            metadata.add("JPEG", "Bits Per Sample", span[0].to_string());
            metadata.add_size("JPEG", be16(&span, 3) as i64, be16(&span, 1) as i64);
            metadata.add("JPEG", "Color Components", span[5].to_string());
        } else if marker == 0xE0 && span.starts_with(b"JFIF\0") && span.len() >= 14 {
            metadata.add("JFIF", "JFIF Version", format!("{}.{:02}", span[5], span[6]));
            metadata.add(
                "JFIF",
                "Resolution Unit",
                match span[7] {
                    1 => "inches",
                    2 => "centimeters",
                    _ => "none",
                },
            );
            metadata.add("JFIF", "X Resolution", be16(&span, 8).to_string());
            metadata.add("JFIF", "Y Resolution", be16(&span, 10).to_string());
            metadata.add("JFIF", "Thumbnail Size", format!("{} x {}", span[12], span[13]));
        } else if marker == 0xE1 && span.starts_with(b"Exif\0\0") {
            tiff::read(&span[6..], metadata, "EXIF");
        } else if marker == 0xE1 && span.starts_with(b"http://ns.adobe.com/xap/1.0/\0") {
            xmp::read(&span[29..], metadata);
        } else if marker == 0xE2 && span.starts_with(b"ICC_PROFILE\0") && span.len() >= 14 {
            let sequence = span[12];
            icc_chunk_count = icc_chunk_count.max(span[13]);
            if sequence > 0 {
                icc_chunks.entry(sequence).or_insert_with(|| span[14..].to_vec());
            }
        } else if marker == 0xED && span.starts_with(b"Photoshop 3.0\0") {
            read_photoshop_resources(&span[14..], metadata);
        } else if marker == 0xEE && span.starts_with(b"Adobe") && span.len() >= 12 {
            metadata.add("Adobe", "DCT Encode Version", be16(&span, 5).to_string());
            metadata.add(
                "Adobe",
                "Color Transform",
                match span[11] {
                    0 => "Unknown (RGB or CMYK)".to_string(),
                    1 => "YCbCr".to_string(),
                    2 => "YCCK".to_string(),
                    other => other.to_string(),
                },
            );
        } else if marker == 0xFE {
            metadata.add("JPEG", "Comment", decode_text(&span));
        }
    }

    if icc_chunk_count > 0 && icc_chunks.len() == icc_chunk_count as usize {
        let profile: Vec<u8> = icc_chunks.into_values().flatten().collect();
        tiff::read_icc(&profile, metadata);
    }
    Ok(())
}

fn read_png(path: &Path, metadata: &mut Collector) -> Result<(), String> {
    let mut stream = Src::open(path)?;
    stream.set_pos(8);
    let mut header = [0u8; 8];
    while stream.pos() + 12 <= stream.len() {
        if !stream.try_read_exact(&mut header)? {
            break;
        }
        let chunk_length = be32(&header, 0) as u64;
        let chunk_type = ascii(&header[4..]);
        if chunk_length > i32::MAX as u64 || chunk_length as i64 > stream.len() as i64 - stream.pos() as i64 - 4 {
            break;
        }
        let should_read = chunk_length as usize <= MAXIMUM_METADATA_CHUNK_SIZE
            && matches!(
                chunk_type.as_str(),
                "IHDR" | "pHYs" | "gAMA" | "sRGB" | "cHRM" | "cICP" | "mDCV" | "cLLI" | "tIME" | "tEXt" | "zTXt"
                    | "iTXt" | "eXIf" | "iCCP" | "acTL"
            );
        let data = if should_read {
            stream.read_vec(chunk_length as usize)?
        } else {
            stream.skip(chunk_length);
            Vec::new()
        };
        stream.skip(4); // CRC

        let span = &data[..];
        match chunk_type.as_str() {
            "IHDR" if span.len() == 13 => {
                metadata.add_size("PNG", be32(span, 0) as i32 as i64, be32(span, 4) as i32 as i64);
                metadata.add("PNG", "Bit Depth", span[8].to_string());
                metadata.add("PNG", "Color Type", png_color_type(span[9]));
                metadata.add("PNG", "Interlace", if span[12] == 1 { "Adam7" } else { "None" });
            }
            "pHYs" if span.len() == 9 => {
                let x = be32(span, 0);
                let y = be32(span, 4);
                metadata.add("PNG", "Pixels Per Unit X", x.to_string());
                metadata.add("PNG", "Pixels Per Unit Y", y.to_string());
                metadata.add("PNG", "Pixel Units", if span[8] == 1 { "meters" } else { "unknown" });
                if span[8] == 1 {
                    metadata.add(
                        "PNG",
                        "Resolution",
                        format!(
                            "{} x {} DPI",
                            fixed(x as f64 * 0.0254, 1, 0, 2),
                            fixed(y as f64 * 0.0254, 1, 0, 2)
                        ),
                    );
                }
            }
            "gAMA" if span.len() == 4 => {
                metadata.add("PNG", "Gamma", round_trip(be32(span, 0) as f64 / 100000.0));
            }
            "sRGB" if span.len() == 1 => {
                metadata.add("PNG", "Rendering Intent", rendering_intent(span[0]));
            }
            "cHRM" if span.len() == 32 => {
                metadata.add("PNG", "White Point", png_point(span));
                metadata.add("PNG", "Red Primary", png_point(&span[8..]));
                metadata.add("PNG", "Green Primary", png_point(&span[16..]));
                metadata.add("PNG", "Blue Primary", png_point(&span[24..]));
            }
            "cICP" if span.len() == 4 => {
                metadata.add("PNG", "Color Primaries", span[0].to_string());
                metadata.add("PNG", "Transfer Characteristics", span[1].to_string());
                metadata.add("PNG", "Matrix Coefficients", span[2].to_string());
                metadata.add("PNG", "Video Full Range Flag", span[3].to_string());
            }
            "tIME" if span.len() == 7 => {
                let date = DateTime::utc(
                    be16(span, 0) as i64,
                    span[2] as i64,
                    span[3] as i64,
                    span[4] as i64,
                    span[5] as i64,
                    span[6] as i64,
                );
                metadata.add_date("PNG", "Modification Time", date);
            }
            "tEXt" => read_png_text(span, metadata, false),
            "zTXt" => read_png_text(span, metadata, true),
            "iTXt" => read_png_international_text(span, metadata),
            "eXIf" => tiff::read(&data, metadata, "EXIF"),
            "iCCP" => read_png_icc(span, metadata),
            "acTL" if span.len() == 8 => {
                metadata.add("PNG", "Animation Frames", be32(span, 0).to_string());
                let plays = be32(span, 4);
                metadata.add("PNG", "Animation Plays", if plays == 0 { "Infinite".to_string() } else { plays.to_string() });
            }
            _ => {}
        }

        if chunk_type == "IEND" {
            break;
        }
    }
    Ok(())
}

fn read_gif(path: &Path, metadata: &mut Collector) -> Result<(), String> {
    let mut stream = Src::open(path)?;
    let mut header = [0u8; 13];
    if !stream.try_read_exact(&mut header)? {
        return Ok(());
    }
    metadata.add("GIF", "Version", ascii(&header[3..6]));
    metadata.add_size("GIF", le16(&header, 6) as i64, le16(&header, 8) as i64);
    metadata.add("GIF", "Color Resolution", (((header[10] >> 4) & 7) + 1).to_string());
    metadata.add("GIF", "Background Color Index", header[11].to_string());

    if header[10] & 0x80 != 0 {
        let table_size = 3u64 << ((header[10] & 7) + 1);
        stream.skip(table_size);
        metadata.add("GIF", "Global Color Table", format!("{} colors", table_size / 3));
    }

    let mut frame_count = 0;
    let mut duration_seconds = 0f64;
    let mut descriptor = [0u8; 9];
    while stream.pos() < stream.len() {
        let introducer = stream.read_byte()?;
        match introducer {
            None | Some(0x3B) => break,
            Some(0x2C) => {
                if !stream.try_read_exact(&mut descriptor)? {
                    break;
                }
                frame_count += 1;
                if descriptor[8] & 0x80 != 0 {
                    stream.skip(3u64 << ((descriptor[8] & 7) + 1));
                }
                if stream.read_byte()?.is_none() {
                    break;
                }
                skip_gif_sub_blocks(&mut stream)?;
            }
            Some(0x21) => {
                let label = stream.read_byte()?;
                if label == Some(0xF9) {
                    let size = stream.read_byte()?.map(|v| v as usize).unwrap_or(0);
                    let block = if size > 0 { stream.read_vec(size)? } else { Vec::new() };
                    stream.read_byte()?;
                    if block.len() >= 3 {
                        duration_seconds += le16(&block, 1) as f64 / 100.0;
                    }
                } else if label == Some(0xFF) {
                    let size = stream.read_byte()?.map(|v| v as usize).unwrap_or(0);
                    let application = if size > 0 { stream.read_vec(size)? } else { Vec::new() };
                    let content = read_gif_sub_blocks(&mut stream)?;
                    let identifier = ascii(&application);
                    if identifier.starts_with("NETSCAPE2.0") && content.len() >= 3 && content[0] == 1 {
                        let loops = le16(&content, 1);
                        metadata.add(
                            "GIF",
                            "Animation Loop Count",
                            if loops == 0 { "Infinite".to_string() } else { loops.to_string() },
                        );
                    } else if identifier.starts_with("XMP DataXMP") {
                        xmp::read(&content, metadata);
                    } else {
                        metadata.add("GIF", "Application Extension", identifier);
                    }
                } else if label == Some(0xFE) {
                    let comment = read_gif_sub_blocks(&mut stream)?;
                    metadata.add("GIF", "Comment", decode_text(&comment));
                } else {
                    skip_gif_sub_blocks(&mut stream)?;
                }
            }
            Some(_) => break,
        }
    }

    metadata.add("GIF", "Frame Count", frame_count.to_string());
    if duration_seconds > 0.0 {
        metadata.add_duration("GIF", "Duration", duration_seconds);
    }
    Ok(())
}

fn read_bmp(path: &Path, metadata: &mut Collector) -> Result<(), String> {
    let mut stream = Src::open(path)?;
    let mut header = [0u8; 54];
    if !stream.try_read_exact(&mut header)? {
        return Ok(());
    }
    let dib_size = le32(&header, 14);
    metadata.add(
        "BMP",
        "DIB Header",
        match dib_size {
            12 => "BITMAPCOREHEADER".to_string(),
            40 => "BITMAPINFOHEADER".to_string(),
            108 => "BITMAPV4HEADER".to_string(),
            124 => "BITMAPV5HEADER".to_string(),
            _ => format!("{dib_size} bytes"),
        },
    );
    if dib_size >= 40 {
        let width = le32(&header, 18) as i32;
        let height = checked_abs(le32(&header, 22) as i32)?;
        metadata.add_size("BMP", width as i64, height as i64);
        metadata.add("BMP", "Bits Per Pixel", le16(&header, 28).to_string());
        metadata.add("BMP", "Compression", bmp_compression(le32(&header, 30)));
        metadata.add("BMP", "Image Data Offset", le32(&header, 10).to_string());
    }
    Ok(())
}

/// `Math.Abs(int)`, which throws for int.MinValue.
pub(crate) fn checked_abs(value: i32) -> Result<i32, String> {
    value.checked_abs().ok_or_else(|| "Negating the minimum value of a twos complement number is invalid.".to_string())
}

fn read_icon(path: &Path, metadata: &mut Collector) -> Result<(), String> {
    let mut stream = Src::open(path)?;
    let mut header = [0u8; 6];
    if !stream.try_read_exact(&mut header)? {
        return Ok(());
    }
    let kind = le16(&header, 2);
    let count = le16(&header, 4);
    metadata.add("ICO", "Resource Type", if kind == 2 { "Cursor" } else { "Icon" });
    metadata.add("ICO", "Image Count", count.to_string());
    let count = count.min(256);
    let mut entry = [0u8; 16];
    for index in 0..count {
        if !stream.try_read_exact(&mut entry)? {
            break;
        }
        let width = if entry[0] == 0 { 256 } else { entry[0] as i32 };
        let height = if entry[1] == 0 { 256 } else { entry[1] as i32 };
        let value = format!(
            "{width} x {height}, {} colors, {} bpp, {} bytes",
            entry[2],
            le16(&entry, 6),
            le32(&entry, 8)
        );
        metadata.add("ICO", &format!("Image {}", index + 1), value);
    }
    Ok(())
}

fn read_png_text(data: &[u8], metadata: &mut Collector, compressed: bool) {
    let Some(separator) = data.iter().position(|&b| b == 0) else { return };
    if separator == 0 {
        return;
    }
    let keyword = latin1(&data[..separator]);
    let value = &data[separator + 1..];
    if compressed {
        if value.len() < 2 || value[0] != 0 {
            return;
        }
        let Some(decompressed) = try_decompress(&value[1..]) else { return };
        add_text_metadata(&keyword, decode_text(&decompressed), metadata);
    } else {
        add_text_metadata(&keyword, decode_text(value), metadata);
    }
}

fn read_png_international_text(data: &[u8], metadata: &mut Collector) {
    let Some(keyword_end) = data.iter().position(|&b| b == 0) else { return };
    if keyword_end == 0 || keyword_end + 5 > data.len() {
        return;
    }
    let keyword = latin1(&data[..keyword_end]);
    let mut position = keyword_end + 1;
    let compressed = data[position] == 1;
    position += 1;
    if data[position] != 0 {
        return;
    }
    position += 1;
    let Some(language_end) = data[position..].iter().position(|&b| b == 0) else { return };
    let language = ascii(&data[position..position + language_end]);
    position += language_end + 1;
    let Some(translated_end) = data[position..].iter().position(|&b| b == 0) else { return };
    position += translated_end + 1;
    let raw = &data[position..];
    let value = if compressed {
        match try_decompress(raw) {
            Some(decompressed) => utf8_lossy(&decompressed),
            None => return,
        }
    } else {
        utf8_lossy(raw)
    };
    let tag = if language.trim().is_empty() { keyword } else { format!("{keyword} ({language})") };
    add_text_metadata(&tag, value, metadata);
}

fn add_text_metadata(keyword: &str, value: String, metadata: &mut Collector) {
    if keyword.eq_ignore_ascii_case("XML:com.adobe.xmp") {
        xmp::read(value.as_bytes(), metadata);
    } else {
        metadata.add("PNG Text", keyword, value);
    }
}

fn read_png_icc(data: &[u8], metadata: &mut Collector) {
    let Some(separator) = data.iter().position(|&b| b == 0) else { return };
    if separator == 0 || separator + 2 > data.len() || data[separator + 1] != 0 {
        return;
    }
    metadata.add("ICC Profile", "Profile Name", latin1(&data[..separator]));
    if let Some(profile) = try_decompress(&data[separator + 2..]) {
        tiff::read_icc(&profile, metadata);
    }
}

fn read_photoshop_resources(data: &[u8], metadata: &mut Collector) {
    let mut position = 0usize;
    while position + 12 <= data.len() && &data[position..position + 4] == b"8BIM" {
        let id = be16(data, position + 4);
        let name_length = data[position + 6] as usize;
        let mut name_field_length = 1 + name_length;
        if name_field_length & 1 != 0 {
            name_field_length += 1;
        }
        let size_position = position + 6 + name_field_length;
        if size_position + 4 > data.len() {
            break;
        }
        let size = be32(data, size_position) as u64;
        let value_position = size_position + 4;
        if size > i32::MAX as u64 || value_position as u64 + size > data.len() as u64 {
            break;
        }
        let value = &data[value_position..value_position + size as usize];
        if id == 0x0404 {
            read_iptc(value, metadata);
        } else if id == 0x0424 {
            xmp::read(value, metadata);
        }
        position = value_position + size as usize + (size as usize & 1);
    }
}

fn read_iptc(data: &[u8], metadata: &mut Collector) {
    let mut position = 0usize;
    while position + 5 <= data.len() {
        if data[position] != 0x1C {
            position += 1;
            continue;
        }
        let record = data[position + 1];
        let dataset = data[position + 2];
        let length = be16(data, position + 3) as usize;
        position += 5;
        if position + length > data.len() {
            break;
        }
        if record == 2 {
            if let Some(name) = iptc_name(dataset) {
                metadata.add("IPTC", name, decode_text(&data[position..position + length]));
            }
        }
        position += length;
    }
}

fn iptc_name(dataset: u8) -> Option<&'static str> {
    Some(match dataset {
        5 => "Object Name",
        7 => "Edit Status",
        10 => "Urgency",
        15 => "Category",
        20 => "Supplemental Category",
        25 => "Keywords",
        40 => "Special Instructions",
        55 => "Date Created",
        60 => "Time Created",
        65 => "Originating Program",
        70 => "Program Version",
        80 => "By-line",
        85 => "By-line Title",
        90 => "City",
        92 => "Sub-location",
        95 => "Province/State",
        100 => "Country Code",
        101 => "Country",
        103 => "Original Transmission Reference",
        105 => "Headline",
        110 => "Credit",
        115 => "Source",
        116 => "Copyright Notice",
        118 => "Contact",
        120 => "Caption/Abstract",
        122 => "Writer/Editor",
        _ => return None,
    })
}

/// ImageMetadataReader.TryDecompress (zlib, at most 32 MiB).
fn try_decompress(compressed: &[u8]) -> Option<Vec<u8>> {
    miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(compressed, MAXIMUM_METADATA_CHUNK_SIZE).ok()
}

fn read_gif_sub_blocks(stream: &mut Src) -> Result<Vec<u8>, String> {
    let mut result = Vec::new();
    loop {
        let size = match stream.read_byte()? {
            None | Some(0) => break,
            Some(size) => size as usize,
        };
        if result.len() + size > MAXIMUM_METADATA_CHUNK_SIZE {
            stream.skip(size as u64);
            skip_gif_sub_blocks(stream)?;
            break;
        }
        let buffer = stream.read_vec(size)?;
        result.extend_from_slice(&buffer);
    }
    Ok(result)
}

fn skip_gif_sub_blocks(stream: &mut Src) -> Result<(), String> {
    loop {
        match stream.read_byte()? {
            None | Some(0) => return Ok(()),
            Some(size) => stream.skip(size as u64),
        }
    }
}

fn is_start_of_frame(marker: u8) -> bool {
    matches!(marker, 0xC0 | 0xC1 | 0xC2 | 0xC3 | 0xC5 | 0xC6 | 0xC7 | 0xC9 | 0xCA | 0xCB | 0xCD | 0xCE | 0xCF)
}

fn jpeg_encoding(marker: u8) -> String {
    match marker {
        0xC0 => "Baseline DCT, Huffman coding".into(),
        0xC1 => "Extended sequential DCT, Huffman coding".into(),
        0xC2 => "Progressive DCT, Huffman coding".into(),
        0xC3 => "Lossless, Huffman coding".into(),
        0xC5 => "Differential sequential DCT, Huffman coding".into(),
        0xC6 => "Differential progressive DCT, Huffman coding".into(),
        0xC7 => "Differential lossless, Huffman coding".into(),
        0xC9 => "Extended sequential DCT, arithmetic coding".into(),
        0xCA => "Progressive DCT, arithmetic coding".into(),
        0xCB => "Lossless, arithmetic coding".into(),
        _ => format!("SOF marker 0x{marker:02X}"),
    }
}

fn png_color_type(value: u8) -> String {
    match value {
        0 => "Grayscale".into(),
        2 => "Truecolor".into(),
        3 => "Indexed color".into(),
        4 => "Grayscale with alpha".into(),
        6 => "Truecolor with alpha".into(),
        _ => format!("Unknown ({value})"),
    }
}

fn rendering_intent(value: u8) -> String {
    match value {
        0 => "Perceptual".into(),
        1 => "Relative colorimetric".into(),
        2 => "Saturation".into(),
        3 => "Absolute colorimetric".into(),
        _ => value.to_string(),
    }
}

fn bmp_compression(value: u32) -> String {
    match value {
        0 => "Uncompressed".into(),
        1 => "RLE 8-bit".into(),
        2 => "RLE 4-bit".into(),
        3 => "Bit fields".into(),
        4 => "JPEG".into(),
        5 => "PNG".into(),
        6 => "Alpha bit fields".into(),
        _ => format!("Unknown ({value})"),
    }
}

fn png_point(data: &[u8]) -> String {
    format!(
        "{}, {}",
        fixed(be32(data, 0) as f64 / 100000.0, 1, 0, 5),
        fixed(be32(data, 4) as f64 / 100000.0, 1, 0, 5)
    )
}

