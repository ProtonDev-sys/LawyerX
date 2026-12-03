//! Synthetic files for every supported format, asserting the exact rows ShareX's code
//! produces for them, plus strip round trips.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use super::util::{self, DateTime};
use super::*;

// ---------------------------------------------------------------------------------------
// Harness
// ---------------------------------------------------------------------------------------

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> TempDir {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let nanos = std::time::SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "lx-metadata-{tag}-{}-{nanos}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        TempDir(dir)
    }

    fn file(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let path = self.0.join(name);
        std::fs::write(&path, bytes).unwrap();
        path
    }

    fn entries(&self) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(&self.0)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

type Row<'a> = (&'a str, &'a str, &'a str);

fn is_local_stamp(value: &str, suffix: &str) -> bool {
    let bytes = value.as_bytes();
    value.len() == 23 + 1 + suffix.len()
        && value.ends_with(suffix)
        && bytes[4] == b'-'
        && bytes[7] == b'-'
        && bytes[10] == b' '
        && bytes[13] == b':'
        && bytes[16] == b':'
        && bytes[19] == b'.'
        && bytes[23] == b' '
        && value[..4].bytes().all(|b| b.is_ascii_digit())
}

/// Asserts the File rows, the shape of the File System rows, and then `expected` exactly.
fn check(path: &Path, file_type: &str, mime: &str, expected: &[Row]) -> Vec<MetaValue> {
    let values = read(path).unwrap();
    let length = std::fs::metadata(path).unwrap().len();
    let ext = util::extension(path);
    let head: Vec<(String, String, String)> = vec![
        ("File".into(), "File Name".into(), util::file_name(path)),
        ("File".into(), "File Size".into(), format_file_size(length)),
        ("File".into(), "File Type".into(), file_type.into()),
        ("File".into(), "File Type Extension".into(), ext.trim_start_matches('.').to_uppercase()),
        ("File".into(), "MIME Type".into(), mime.into()),
    ];
    let actual: Vec<(String, String, String)> =
        values.iter().map(|v| (v.group.clone(), v.tag.clone(), v.value.clone())).collect();
    assert_eq!(&actual[..5], &head[..]);
    assert_eq!((actual[5].0.as_str(), actual[5].1.as_str()), ("File System", "Created"));
    assert_eq!((actual[6].0.as_str(), actual[6].1.as_str()), ("File System", "Modified"));
    assert!(is_local_stamp(&actual[5].2, "+00:00"), "{}", actual[5].2);
    assert!(is_local_stamp(&actual[6].2, "+00:00"), "{}", actual[6].2);
    let rest: Vec<(&str, &str, &str)> =
        actual[7..].iter().map(|(g, t, v)| (g.as_str(), t.as_str(), v.as_str())).collect();
    assert_eq!(rest, expected.to_vec());
    values
}

fn without<'a>(rows: &[Row<'a>], groups: &[&str]) -> Vec<Row<'a>> {
    rows.iter().copied().filter(|row| !groups.contains(&row.0)).collect()
}

// ---------------------------------------------------------------------------------------
// Builders
// ---------------------------------------------------------------------------------------

struct Tiff {
    le: bool,
    buf: Vec<u8>,
}

impl Tiff {
    fn new(le: bool) -> Tiff {
        let mut buf = if le { b"II\x2A\x00".to_vec() } else { b"MM\x00\x2A".to_vec() };
        buf.extend([0; 4]);
        Tiff { le, buf }
    }
    fn u16(&self, v: u16) -> Vec<u8> {
        if self.le { v.to_le_bytes().to_vec() } else { v.to_be_bytes().to_vec() }
    }
    fn u32(&self, v: u32) -> Vec<u8> {
        if self.le { v.to_le_bytes().to_vec() } else { v.to_be_bytes().to_vec() }
    }
    fn rational(&self, numerator: u32, denominator: u32) -> Vec<u8> {
        [self.u32(numerator), self.u32(denominator)].concat()
    }
    fn rationals(&self, values: &[(u32, u32)]) -> Vec<u8> {
        values.iter().flat_map(|&(n, d)| self.rational(n, d)).collect()
    }
    /// Appends an IFD; returns its offset.
    fn ifd(&mut self, entries: &[(u16, u16, u32, Vec<u8>)]) -> u32 {
        let offset = self.buf.len() as u32;
        let data_start = offset + 2 + 12 * entries.len() as u32 + 4;
        let mut table = self.u16(entries.len() as u16);
        let mut data = Vec::new();
        for (tag, kind, count, value) in entries {
            table.extend(self.u16(*tag));
            table.extend(self.u16(*kind));
            table.extend(self.u32(*count));
            if value.len() <= 4 {
                let mut inline = value.clone();
                inline.resize(4, 0);
                table.extend(inline);
            } else {
                table.extend(self.u32(data_start + data.len() as u32));
                data.extend(value);
                if data.len() % 2 == 1 {
                    data.push(0);
                }
            }
        }
        table.extend([0; 4]);
        self.buf.extend(table);
        self.buf.extend(data);
        offset
    }
    fn finish(mut self, first: u32) -> Vec<u8> {
        let first = self.u32(first);
        self.buf[4..8].copy_from_slice(&first);
        self.buf
    }
}

fn segment(marker: u8, payload: &[u8]) -> Vec<u8> {
    let mut out = vec![0xFF, marker];
    out.extend(((payload.len() + 2) as u16).to_be_bytes());
    out.extend(payload);
    out
}

fn png_chunk(kind: &[u8; 4], data: &[u8]) -> Vec<u8> {
    let mut out = (data.len() as u32).to_be_bytes().to_vec();
    out.extend(kind);
    out.extend(data);
    let crc = crc32fast::hash(&[&kind[..], data].concat());
    out.extend(crc.to_be_bytes());
    out
}

fn iso_box(kind: &[u8], payload: &[u8]) -> Vec<u8> {
    let mut out = ((payload.len() + 8) as u32).to_be_bytes().to_vec();
    out.extend(kind);
    out.extend(payload);
    out
}

fn ebml(id: &[u8], payload: &[u8]) -> Vec<u8> {
    let mut out = id.to_vec();
    if payload.len() < 127 {
        out.push(0x80 | payload.len() as u8);
    } else {
        out.push(0x01);
        out.extend(&(payload.len() as u64).to_be_bytes()[1..]);
    }
    out.extend(payload);
    out
}

fn riff_chunk(kind: &[u8], data: &[u8]) -> Vec<u8> {
    let mut out = kind.to_vec();
    out.extend((data.len() as u32).to_le_bytes());
    out.extend(data);
    if data.len() % 2 == 1 {
        out.push(0);
    }
    out
}

fn riff_list(kind: &[u8], children: &[u8]) -> Vec<u8> {
    riff_chunk(b"LIST", &[kind, children].concat())
}

fn utf16(text: &str) -> Vec<u8> {
    text.encode_utf16().flat_map(u16::to_le_bytes).collect()
}

const XMP_PACKET: &str = concat!(
    r#"<?xpacket begin="" id="W5M0MpCehiHzreSzNTczkc9d"?>"#,
    r#"<x:xmpmeta xmlns:x="adobe:ns:meta/" x:xmptk="Test"><rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">"#,
    r#"<rdf:Description rdf:about="" xmlns:xmp="http://ns.adobe.com/xap/1.0/" xmlns:dc="http://purl.org/dc/elements/1.1/" xmp:CreatorTool="Tool 1">"#,
    r#"<dc:title><rdf:Alt><rdf:li xml:lang="x-default">My title</rdf:li></rdf:Alt></dc:title><xmp:Rating>5</xmp:Rating>"#,
    r#"</rdf:Description></rdf:RDF></x:xmpmeta><?xpacket end="w"?>"#
);

/// The XMP rows for XMP_PACKET: attributes first (xml:lang becomes "lang"), then leaf
/// elements; rdf:li is structural so the Alt title value is never listed.
const XMP_ROWS: [Row; 4] = [
    ("XMP", "xmptk", "Test"),
    ("XMP", "XMP CreatorTool", "Tool 1"),
    ("XMP", "lang", "x-default"),
    ("XMP", "XMP Rating", "5"),
];

// ---------------------------------------------------------------------------------------
// Formatting helpers
// ---------------------------------------------------------------------------------------

#[test]
fn metadata_dotnet_number_formats() {
    assert_eq!(util::fixed(0.125, 1, 0, 2), "0.13");
    assert_eq!(util::fixed(1.005, 1, 0, 2), "1.01");
    assert_eq!(util::fixed(2.5, 1, 0, 0), "3");
    assert_eq!(util::fixed(0.006, 1, 0, 2), "0.01");
    assert_eq!(util::fixed(0.0004, 1, 0, 2), "0");
    assert_eq!(util::fixed(-0.0004, 1, 0, 2), "-0");
    assert_eq!(util::fixed(-0.0, 1, 1, 2), "-0.0");
    assert_eq!(util::signed3(-0.0004), "0");
    assert_eq!(util::signed3(-0.4), "-0.4");
    assert_eq!(util::fixed(-1.25, 1, 0, 1), "-1.3");
    assert_eq!(util::fixed(2.0, 1, 1, 2), "2.0");
    assert_eq!(util::fixed(2.8, 1, 1, 2), "2.8");
    assert_eq!(util::fixed(5.0, 2, 0, 3), "05");
    assert_eq!(util::fixed(99.9996, 1, 0, 3), "100");
    assert_eq!(util::fixed(f64::NAN, 1, 0, 3), "NaN");
    assert_eq!(util::signed3(0.0), "0");
    assert_eq!(util::signed3(0.0001), "0");
    assert_eq!(util::signed3(1.0 / 3.0), "+0.333");
    assert_eq!(util::signed3(-1.0 / 3.0), "-0.333");
    assert_eq!(util::round_trip(0.45455), "0.45455");
    assert_eq!(util::round_trip(1.0), "1");
    assert_eq!(util::round_trip(-60.0), "-60");
    assert_eq!(util::round_trip(0.0001), "0.0001");
    assert_eq!(util::round_trip(0.00001), "1E-05");
    assert_eq!(util::round_trip(1e14), "100000000000000");
    assert_eq!(util::round_trip(1e16), "10000000000000000");
    assert_eq!(util::round_trip(1e17), "1E+17");
    assert_eq!(util::round_trip(1.2345678901234567e16), "12345678901234568");
    assert_eq!(util::round_trip(0.000012345), "1.2345E-05");
    assert_eq!(util::round_trip(1.5e300), "1.5E+300");
    assert_eq!(util::n0(0), "0");
    assert_eq!(util::n0(999), "999");
    assert_eq!(util::n0(1_234_567), "1,234,567");
    assert_eq!(format_file_size(1023), "1023 B");
    assert_eq!(format_file_size(1536), "1.5 KiB (1,536 bytes)");
    assert_eq!(format_file_size(5 * 1024 * 1024 + 1), "5 MiB (5,242,881 bytes)");
}

#[test]
fn metadata_dotnet_time_formats() {
    assert_eq!(util::format_duration(61.5).unwrap(), "1:01.500");
    assert_eq!(util::format_duration(0.0015).unwrap(), "0:00.001");
    assert_eq!(util::format_duration(0.0009999).unwrap(), "0:00.000");
    assert_eq!(util::format_duration(3600.0).unwrap(), "1:00:00.000");
    // TimeSpan's "h" is the hours component, so a day wraps around.
    assert_eq!(util::format_duration(90_000.0).unwrap(), "1:00:00.000");
    assert!(util::format_duration(1e300).is_err());
    let leap = DateTime::utc(2024, 2, 29, 13, 5, 9).unwrap();
    assert_eq!(leap.format(), "2024-02-29 13:05:09.000 Z");
    assert!(DateTime::utc(2023, 2, 29, 0, 0, 0).is_none());
    assert!(DateTime::utc(2024, 1, 1, 0, 0, 60).is_none());
    let matroska_epoch = DateTime::utc(2001, 1, 1, 0, 0, 0).unwrap();
    assert_eq!(matroska_epoch.add_ticks(-15).unwrap().format(), "2000-12-31 23:59:59.999 Z");
    let local = DateTime::local_from_unix(1_704_067_200, 123_456_789, 3600).unwrap();
    assert_eq!(local.format(), "2024-01-01 01:00:00.123 +01:00");
    let west = DateTime::local_from_unix(1_704_067_200, 0, -(5 * 3600 + 30 * 60)).unwrap();
    assert_eq!(west.format(), "2023-12-31 18:30:00.000 -05:30");
}

#[test]
fn metadata_text_helpers() {
    assert_eq!(util::extension(Path::new("a/.gitignore")), ".gitignore");
    assert_eq!(util::extension(Path::new("file.")), "");
    assert_eq!(util::extension(Path::new("clip.MOV")), ".MOV");
    assert_eq!(util::ascii(&[b'a', 0xC3]), "a?");
    assert_eq!(util::decode_text(&[0xE9, 0]), "\u{E9}");
    assert_eq!(util::decode_text("é\0\0".as_bytes()), "é");
    assert_eq!(
        util::guid_string(&asf::PADDING_OBJECT),
        "1806d474-cadf-4509-a4ba-9aabcb96aae8"
    );
    let mut collector = util::Collector::new();
    collector.add("G", "T", "  a\t\r\n b\u{0}c  ");
    collector.add("G", "T", "a b c");
    collector.add("G", "T", " \t ");
    let items = collector.into_items();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].value, "a b c");

    // Deeply nested XMP is dropped instead of overflowing the stack.
    let deep = format!("{}x{}", "<a>".repeat(5000), "</a>".repeat(5000));
    let mut collector = util::Collector::new();
    xmp::read(deep.as_bytes(), &mut collector);
    assert!(collector.into_items().is_empty());
    let mut collector = util::Collector::new();
    xmp::read(b"<a><b>ok</b><c/></a>", &mut collector);
    let items = collector.into_items();
    assert_eq!((items[0].tag.as_str(), items[0].value.as_str()), ("b", "ok"));
    let mut collector = util::Collector::new();
    xmp::read(b"<a><b>broken</a>", &mut collector);
    assert!(collector.into_items().is_empty());
}

#[test]
fn metadata_local_offset_is_applied() {
    let dir = TempDir::new("offset");
    let path = dir.file("plain.txt", b"hello");
    let values = read_with_local_offset(&path, &|_| 2 * 3600).unwrap();
    assert!(is_local_stamp(&values[5].value, "+02:00"));
    assert!(is_local_stamp(&values[6].value, "+02:00"));
    assert_eq!(values.len(), 7);
    assert_eq!(values[2].value, "Unknown");
    assert_eq!(values[3].value, "TXT");
    assert_eq!(values[4].value, "application/octet-stream");
    assert!(read(&dir.0.join("missing.jpg")).unwrap_err().contains("could not be found"));
}

// ---------------------------------------------------------------------------------------
// JPEG
// ---------------------------------------------------------------------------------------

fn jpeg_exif() -> Vec<u8> {
    let mut tiff = Tiff::new(true);
    let exposure = tiff.rational(1, 250);
    let f_number = tiff.rational(28, 10);
    let bias = [tiff.u32((-1i32) as u32), tiff.u32(3)].concat();
    let exif_ifd = tiff.ifd(&[
        (0x829A, 5, 1, exposure),
        (0x829D, 5, 1, f_number),
        (0x9000, 7, 4, b"0232".to_vec()),
        (0x9204, 10, 1, bias),
    ]);
    let orientation = tiff.u16(6);
    let resolution = tiff.rational(72, 1);
    let pointer = tiff.u32(exif_ifd);
    let ifd0 = tiff.ifd(&[
        (0x010F, 2, 6, b"Canon\0".to_vec()),
        (0x0112, 3, 1, orientation),
        (0x011A, 5, 1, resolution),
        (0x8769, 4, 1, pointer),
    ]);
    [b"Exif\0\0".to_vec(), tiff.finish(ifd0)].concat()
}

struct JpegParts {
    app0: Vec<u8>,
    app1_exif: Vec<u8>,
    app1_xmp: Vec<u8>,
    comment: Vec<u8>,
    sof: Vec<u8>,
    scan: Vec<u8>,
}

fn jpeg_parts() -> JpegParts {
    JpegParts {
        app0: segment(0xE0, b"JFIF\0\x01\x02\x01\x00\x48\x00\x48\x00\x00"),
        app1_exif: segment(0xE1, &jpeg_exif()),
        app1_xmp: segment(0xE1, &[b"http://ns.adobe.com/xap/1.0/\0".as_slice(), XMP_PACKET.as_bytes()].concat()),
        comment: segment(0xFE, b"Hello  world\0"),
        sof: segment(0xC0, &[8, 0, 16, 0, 32, 3, 1, 0x22, 0, 2, 0x11, 1, 3, 0x11, 1]),
        scan: [segment(0xDA, &[3, 1, 0, 2, 0x11, 3, 0x11, 0, 0x3F, 0]), vec![0xAB, 0xCD, 0xFF, 0x00, 0x12, 0xFF, 0xD9]]
            .concat(),
    }
}

const JPEG_ROWS: [Row; 23] = [
    ("JFIF", "JFIF Version", "1.02"),
    ("JFIF", "Resolution Unit", "inches"),
    ("JFIF", "X Resolution", "72"),
    ("JFIF", "Y Resolution", "72"),
    ("JFIF", "Thumbnail Size", "0 x 0"),
    ("EXIF", "Byte Order", "Little-endian (Intel)"),
    ("EXIF", "Make", "Canon"),
    ("EXIF", "Orientation", "Rotate 90 CW"),
    ("EXIF", "X Resolution", "72"),
    ("EXIF", "Exposure Time", "1/250 s"),
    ("EXIF", "F Number", "f/2.8"),
    ("EXIF", "EXIF Version", "0.232"),
    ("EXIF", "Exposure Compensation", "-0.333 EV"),
    XMP_ROWS[0],
    XMP_ROWS[1],
    XMP_ROWS[2],
    XMP_ROWS[3],
    ("JPEG", "Comment", "Hello world"),
    ("JPEG", "Encoding Process", "Baseline DCT, Huffman coding"),
    ("JPEG", "Bits Per Sample", "8"),
    ("JPEG", "Image Width", "32 px"),
    ("JPEG", "Image Height", "16 px"),
    ("JPEG", "Image Size", "32 x 16"),
];

#[test]
fn metadata_jpeg_read_and_strip() {
    let dir = TempDir::new("jpeg");
    let p = jpeg_parts();
    let bytes =
        [vec![0xFF, 0xD8], p.app0.clone(), p.app1_exif, p.app1_xmp, p.comment, p.sof.clone(), p.scan.clone()].concat();
    let path = dir.file("photo.jpg", &bytes);
    let mut expected = JPEG_ROWS.to_vec();
    expected.push(("JPEG", "Color Components", "3"));
    check(&path, "JPEG", "image/jpeg", &expected);
    assert!(can_strip(&path));
    let created = std::fs::metadata(&path).unwrap().created().ok();
    std::thread::sleep(std::time::Duration::from_millis(20));

    strip(&path).unwrap();
    let stripped = std::fs::read(&path).unwrap();
    assert_eq!(stripped, [vec![0xFF, 0xD8], p.app0, p.sof, p.scan].concat());
    #[cfg(windows)]
    assert_eq!(std::fs::metadata(&path).unwrap().created().ok(), created, "creation time is restored");
    let _ = created;
    let kept = without(&expected, &["EXIF", "XMP"]);
    let kept: Vec<Row> = kept.into_iter().filter(|row| row.1 != "Comment").collect();
    check(&path, "JPEG", "image/jpeg", &kept);
    assert_eq!(dir.entries(), vec!["photo.jpg".to_string()]);
}

#[test]
fn metadata_jpeg_strip_without_metadata_is_a_no_op() {
    let dir = TempDir::new("jpeg-noop");
    let p = jpeg_parts();
    let bytes = [vec![0xFF, 0xD8], p.app0, p.sof, p.scan].concat();
    let path = dir.file("clean.jpeg", &bytes);
    strip(&path).unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), bytes);
    assert_eq!(dir.entries(), vec!["clean.jpeg".to_string()]);
}

#[test]
fn metadata_jpeg_strip_rejects_a_truncated_file() {
    let dir = TempDir::new("jpeg-bad");
    let p = jpeg_parts();
    let bytes = [vec![0xFF, 0xD8], p.app0, p.comment].concat();
    let path = dir.file("cut.jpg", &bytes);
    assert_eq!(strip(&path).unwrap_err(), "JPEG end marker was not found.");
    assert_eq!(std::fs::read(&path).unwrap(), bytes);
    assert_eq!(dir.entries(), vec!["cut.jpg".to_string()]);
}

// ---------------------------------------------------------------------------------------
// PNG
// ---------------------------------------------------------------------------------------

#[test]
fn metadata_png_read_and_strip() {
    let dir = TempDir::new("png");
    let ihdr = png_chunk(b"IHDR", &[0, 0, 0, 2, 0, 0, 0, 1, 8, 6, 0, 0, 0]);
    let phys = png_chunk(b"pHYs", &[0, 0, 0x0B, 0x13, 0, 0, 0x0B, 0x13, 1]);
    let gama = png_chunk(b"gAMA", &45455u32.to_be_bytes());
    let text = png_chunk(b"tEXt", b"Title\0Hello");
    let compressed = miniz_oxide::deflate::compress_to_vec_zlib(b"Compressed text", 6);
    let ztxt = png_chunk(b"zTXt", &[b"Comment\0\0".as_slice(), &compressed].concat());
    let itxt = png_chunk(b"iTXt", &[b"Author\0\0\0en\0Auteur\0".as_slice(), "Ünïcode".as_bytes()].concat());
    let time = png_chunk(b"tIME", &[0x07, 0xE8, 1, 2, 3, 4, 5]);
    let raw = [0u8, 255, 0, 0, 255, 0, 0, 255, 255];
    let idat = png_chunk(b"IDAT", &miniz_oxide::deflate::compress_to_vec_zlib(&raw, 6));
    let iend = png_chunk(b"IEND", &[]);
    let signature = vec![0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A];
    let bytes = [
        signature.clone(),
        ihdr.clone(),
        phys.clone(),
        gama.clone(),
        text,
        ztxt,
        itxt,
        time,
        idat.clone(),
        iend.clone(),
    ]
    .concat();
    let path = dir.file("image.png", &bytes);
    let expected: Vec<Row> = vec![
        ("PNG", "Image Width", "2 px"),
        ("PNG", "Image Height", "1 px"),
        ("PNG", "Image Size", "2 x 1"),
        ("PNG", "Bit Depth", "8"),
        ("PNG", "Color Type", "Truecolor with alpha"),
        ("PNG", "Interlace", "None"),
        ("PNG", "Pixels Per Unit X", "2835"),
        ("PNG", "Pixels Per Unit Y", "2835"),
        ("PNG", "Pixel Units", "meters"),
        ("PNG", "Resolution", "72.01 x 72.01 DPI"),
        ("PNG", "Gamma", "0.45455"),
        ("PNG Text", "Title", "Hello"),
        ("PNG Text", "Comment", "Compressed text"),
        ("PNG Text", "Author (en)", "Ünïcode"),
        ("PNG", "Modification Time", "2024-01-02 03:04:05.000 Z"),
    ];
    check(&path, "PNG", "image/png", &expected);

    strip(&path).unwrap();
    let stripped = std::fs::read(&path).unwrap();
    assert_eq!(stripped, [signature, ihdr, phys, gama, idat, iend].concat());
    // Every remaining chunk has a valid CRC and the image still decodes.
    let mut position = 8;
    let mut kinds = Vec::new();
    while position < stripped.len() {
        let length = u32::from_be_bytes(stripped[position..position + 4].try_into().unwrap()) as usize;
        let body = &stripped[position + 4..position + 8 + length];
        let crc = u32::from_be_bytes(stripped[position + 8 + length..position + 12 + length].try_into().unwrap());
        assert_eq!(crc32fast::hash(body), crc);
        kinds.push(String::from_utf8_lossy(&body[..4]).into_owned());
        position += 12 + length;
    }
    assert_eq!(kinds, ["IHDR", "pHYs", "gAMA", "IDAT", "IEND"]);
    let decoder = png::Decoder::new(std::io::Cursor::new(stripped));
    let mut reader = decoder.read_info().unwrap();
    let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
    reader.next_frame(&mut pixels).unwrap();
    assert_eq!(&pixels[..8], &raw[1..]);
    check(&path, "PNG", "image/png", &expected[..11]);
}

// ---------------------------------------------------------------------------------------
// GIF, BMP, ICO
// ---------------------------------------------------------------------------------------

#[test]
fn metadata_gif_read_and_strip() {
    let dir = TempDir::new("gif");
    let head = [b"GIF89a".as_slice(), &[1, 0, 1, 0, 0x80, 0, 0], &[0, 0, 0, 255, 255, 255]].concat();
    let netscape = [&[0x21, 0xFF, 0x0B][..], b"NETSCAPE2.0", &[3, 1, 0, 0, 0]].concat();
    let control = vec![0x21, 0xF9, 4, 0, 10, 0, 0, 0];
    let comment = [&[0x21, 0xFE, 5][..], b"Hello", &[0]].concat();
    let image = vec![0x2C, 0, 0, 0, 0, 1, 0, 1, 0, 0, 2, 2, 0x4C, 0x01, 0, 0x3B];
    let bytes = [head.clone(), netscape.clone(), control.clone(), comment, image.clone()].concat();
    let path = dir.file("anim.gif", &bytes);
    let expected: Vec<Row> = vec![
        ("GIF", "Version", "89a"),
        ("GIF", "Image Width", "1 px"),
        ("GIF", "Image Height", "1 px"),
        ("GIF", "Image Size", "1 x 1"),
        ("GIF", "Color Resolution", "1"),
        ("GIF", "Background Color Index", "0"),
        ("GIF", "Global Color Table", "2 colors"),
        ("GIF", "Animation Loop Count", "Infinite"),
        ("GIF", "Comment", "Hello"),
        ("GIF", "Frame Count", "1"),
        ("GIF", "Duration", "0:00.100"),
    ];
    check(&path, "GIF", "image/gif", &expected);
    strip(&path).unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), [head, netscape, control, image].concat());
    let kept: Vec<Row> = expected.into_iter().filter(|row| row.1 != "Comment").collect();
    check(&path, "GIF", "image/gif", &kept);
}

#[test]
fn metadata_bmp_and_ico() {
    let dir = TempDir::new("bmp");
    let mut bmp = vec![0u8; 54];
    bmp[..2].copy_from_slice(b"BM");
    bmp[2..6].copy_from_slice(&62u32.to_le_bytes());
    bmp[10..14].copy_from_slice(&54u32.to_le_bytes());
    bmp[14..18].copy_from_slice(&40u32.to_le_bytes());
    bmp[18..22].copy_from_slice(&2i32.to_le_bytes());
    bmp[22..26].copy_from_slice(&(-1i32).to_le_bytes());
    bmp[26..28].copy_from_slice(&1u16.to_le_bytes());
    bmp[28..30].copy_from_slice(&24u16.to_le_bytes());
    bmp.extend([0; 8]);
    let path = dir.file("pixel.bmp", &bmp);
    check(
        &path,
        "BMP",
        "image/bmp",
        &[
            ("BMP", "DIB Header", "BITMAPINFOHEADER"),
            ("BMP", "Image Width", "2 px"),
            ("BMP", "Image Height", "1 px"),
            ("BMP", "Image Size", "2 x 1"),
            ("BMP", "Bits Per Pixel", "24"),
            ("BMP", "Compression", "Uncompressed"),
            ("BMP", "Image Data Offset", "54"),
        ],
    );
    assert!(!can_strip(&path));
    assert_eq!(strip(&path).unwrap_err(), "Metadata stripping is not supported for .bmp files.");

    let mut ico = vec![0, 0, 1, 0, 1, 0, 16, 16, 0, 0, 1, 0, 32, 0];
    ico.extend(1128u32.to_le_bytes());
    ico.extend(22u32.to_le_bytes());
    let path = dir.file("app.ico", &ico);
    check(
        &path,
        "Windows icon",
        "image/x-icon",
        &[
            ("ICO", "Resource Type", "Icon"),
            ("ICO", "Image Count", "1"),
            ("ICO", "Image 1", "16 x 16, 0 colors, 32 bpp, 1128 bytes"),
        ],
    );

    let wav = [b"RIFF".as_slice(), &4u32.to_le_bytes(), b"WAVE"].concat();
    let path = dir.file("sound.wav", &wav);
    check(&path, "Unknown", "application/octet-stream", &[]);
    assert!(!can_strip(&path));
}

// ---------------------------------------------------------------------------------------
// TIFF
// ---------------------------------------------------------------------------------------

#[test]
fn metadata_tiff_with_gps() {
    let dir = TempDir::new("tiff");
    let mut tiff = Tiff::new(false);
    let latitude = tiff.rationals(&[(51, 1), (30, 1), (0, 1)]);
    let longitude = tiff.rationals(&[(0, 1), (7, 1), (30, 1)]);
    let gps = tiff.ifd(&[
        (0x0000, 1, 4, vec![2, 3, 0, 0]),
        (0x0001, 2, 2, b"N\0".to_vec()),
        (0x0002, 5, 3, latitude),
        (0x0003, 2, 2, b"W\0".to_vec()),
        (0x0004, 5, 3, longitude),
    ]);
    let width = tiff.u16(4);
    let height = tiff.u32(3);
    let pointer = tiff.u32(gps);
    let ifd0 = tiff.ifd(&[
        (0x0100, 3, 1, width),
        (0x0101, 4, 1, height),
        (0x0131, 2, 5, b"Test\0".to_vec()),
        (0x8825, 4, 1, pointer),
    ]);
    let path = dir.file("scan.tif", &tiff.finish(ifd0));
    check(
        &path,
        "TIFF",
        "image/tiff",
        &[
            ("TIFF", "Byte Order", "Big-endian (Motorola)"),
            ("TIFF", "Image Width", "4"),
            ("TIFF", "Image Height", "3"),
            ("TIFF", "Software", "Test"),
            ("GPS", "GPS Version", "02030000"),
            ("GPS", "Latitude Reference", "N"),
            ("GPS", "Latitude", "51° 30' 0\""),
            ("GPS", "Longitude Reference", "W"),
            ("GPS", "Longitude", "0° 7' 30\""),
            ("GPS", "GPS Position", "51.5, -0.125"),
            ("GPS", "Map", "https://www.openstreetmap.org/?mlat=51.5&mlon=-0.125#map=16/51.5/-0.125"),
        ],
    );
    assert!(!can_strip(&path));
}

// ---------------------------------------------------------------------------------------
// ISO base media
// ---------------------------------------------------------------------------------------

fn mp4_bytes() -> (Vec<u8>, usize) {
    let ftyp = iso_box(b"ftyp", &[b"isom".as_slice(), &512u32.to_be_bytes(), b"isomiso2avc1mp41"].concat());
    let seconds_2024: u32 = (2_082_844_800u64 + 1_704_067_200) as u32;
    let mut mvhd = vec![0u8; 100];
    mvhd[4..8].copy_from_slice(&seconds_2024.to_be_bytes());
    mvhd[8..12].copy_from_slice(&seconds_2024.to_be_bytes());
    mvhd[12..16].copy_from_slice(&1000u32.to_be_bytes());
    mvhd[16..20].copy_from_slice(&61_500u32.to_be_bytes());
    mvhd[20..24].copy_from_slice(&0x0001_0000u32.to_be_bytes());
    mvhd[24..26].copy_from_slice(&0x0100u16.to_be_bytes());
    let mut tkhd = vec![0u8; 84];
    tkhd[12..16].copy_from_slice(&1u32.to_be_bytes());
    tkhd[20..24].copy_from_slice(&61_500u32.to_be_bytes());
    tkhd[40..44].copy_from_slice(&0x0001_0000u32.to_be_bytes());
    tkhd[56..60].copy_from_slice(&0x0001_0000u32.to_be_bytes());
    tkhd[76..80].copy_from_slice(&(1920u32 << 16).to_be_bytes());
    tkhd[80..84].copy_from_slice(&(1080u32 << 16).to_be_bytes());
    let mut mdhd = vec![0u8; 24];
    mdhd[12..16].copy_from_slice(&90_000u32.to_be_bytes());
    mdhd[16..20].copy_from_slice(&5_535_000u32.to_be_bytes());
    mdhd[20..22].copy_from_slice(&0x55C4u16.to_be_bytes());
    let hdlr = [&[0u8; 8][..], b"vide", &[0; 12], b"VideoHandler\0"].concat();
    let mut entry = vec![0u8; 86];
    entry[..4].copy_from_slice(&86u32.to_be_bytes());
    entry[4..8].copy_from_slice(b"avc1");
    entry[32..34].copy_from_slice(&1920u16.to_be_bytes());
    entry[34..36].copy_from_slice(&1080u16.to_be_bytes());
    entry[82..84].copy_from_slice(&24u16.to_be_bytes());
    let stsd = iso_box(b"stsd", &[&[0u8, 0, 0, 0, 0, 0, 0, 1][..], &entry].concat());
    let minf = iso_box(b"minf", &iso_box(b"stbl", &stsd));
    let mdia = iso_box(b"mdia", &[iso_box(b"mdhd", &mdhd), iso_box(b"hdlr", &hdlr), minf].concat());
    let trak = iso_box(b"trak", &[iso_box(b"tkhd", &tkhd), mdia].concat());
    let title = iso_box(b"\xA9nam", &[&[0u8, 7, 0x55, 0xC4][..], b"My Clip"].concat());
    let data = iso_box(b"data", &[&[0u8, 0, 0, 1, 0, 0, 0, 0][..], b"Artist Name"].concat());
    let ilst = iso_box(b"ilst", &iso_box(b"\xA9ART", &data));
    let meta = iso_box(b"meta", &[&[0u8; 4][..], &iso_box(b"hdlr", &[0u8; 25]), &ilst].concat());
    let udta = iso_box(b"udta", &[title, meta].concat());
    let moov_payload = [iso_box(b"mvhd", &mvhd), trak].concat();
    let udta_offset = ftyp.len() + 8 + moov_payload.len();
    let moov = iso_box(b"moov", &[moov_payload, udta].concat());
    let mdat = iso_box(b"mdat", &[1, 2, 3, 4]);
    ([ftyp, moov, mdat].concat(), udta_offset)
}

const MP4_ROWS: [Row; 23] = [
    ("ISO Base Media", "Major Brand", "isom"),
    ("ISO Base Media", "Minor Version", "512"),
    ("ISO Base Media", "Compatible Brands", "isom, iso2, avc1, mp41"),
    ("Movie", "Creation Time", "2024-01-01 00:00:00.000 Z"),
    ("Movie", "Modification Time", "2024-01-01 00:00:00.000 Z"),
    ("Movie", "Time Scale", "1000"),
    ("Movie", "Duration", "1:01.500"),
    ("Movie", "Preferred Rate", "1"),
    ("Movie", "Preferred Volume", "1"),
    ("Track 1", "Track ID", "1"),
    ("Track 1", "Duration Units", "61500"),
    ("Track 1", "Image Width", "1920 px"),
    ("Track 1", "Image Height", "1080 px"),
    ("Track 1", "Image Size", "1920 x 1080"),
    ("Track 1", "Media Time Scale", "90000"),
    ("Track 1", "Media Duration", "1:01.500"),
    ("Track 1", "Language", "und"),
    ("Track 1", "Handler Type", "Video"),
    ("Track 1", "Handler Name", "VideoHandler"),
    ("Track 1", "Codec", "H.264 / AVC (avc1)"),
    ("Track 1", "Bit Depth", "24"),
    ("QuickTime Metadata", "Title", "My Clip"),
    ("Metadata", "Artist", "Artist Name"),
];

#[test]
fn metadata_mp4_read_and_strip() {
    let dir = TempDir::new("mp4");
    let (bytes, udta_offset) = mp4_bytes();
    let path = dir.file("clip.mp4", &bytes);
    let expected: Vec<Row> = MP4_ROWS.to_vec();
    check(&path, "ISO Base Media", "video/mp4", &expected);
    assert!(can_strip(&path));

    strip(&path).unwrap();
    let stripped = std::fs::read(&path).unwrap();
    assert_eq!(stripped.len(), bytes.len());
    assert_eq!(&stripped[udta_offset + 4..udta_offset + 8], b"free");
    assert!(stripped[udta_offset + 8..bytes.len() - 12].iter().all(|&b| b == 0));
    assert_eq!(&stripped[..udta_offset + 4], &bytes[..udta_offset + 4]);
    assert_eq!(&stripped[bytes.len() - 12..], &bytes[bytes.len() - 12..]);
    check(&path, "ISO Base Media", "video/mp4", &without(&expected, &["QuickTime Metadata", "Metadata"]));

    // HEIF is read but not stripped (not a video extension).
    let heic = dir.file("photo.heic", &bytes);
    assert!(!can_strip(&heic));
    assert_eq!(strip(&heic).unwrap_err(), "Metadata stripping is not supported for .heic files.");
}

// ---------------------------------------------------------------------------------------
// Matroska
// ---------------------------------------------------------------------------------------

#[test]
fn metadata_matroska_read_and_strip() {
    let dir = TempDir::new("mkv");
    let header = ebml(
        &[0x1A, 0x45, 0xDF, 0xA3],
        &[
            ebml(&[0x42, 0x86], &[1]),
            ebml(&[0x42, 0xF7], &[1]),
            ebml(&[0x42, 0xF2], &[4]),
            ebml(&[0x42, 0xF3], &[8]),
            ebml(&[0x42, 0x82], b"webm"),
            ebml(&[0x42, 0x87], &[4]),
            ebml(&[0x42, 0x85], &[2]),
        ]
        .concat(),
    );
    let info = ebml(
        &[0x15, 0x49, 0xA9, 0x66],
        &[
            ebml(&[0x2A, 0xD7, 0xB1], &[0x0F, 0x42, 0x40]),
            ebml(&[0x44, 0x89], &61_500f32.to_be_bytes()),
            ebml(&[0x44, 0x61], &86_400_000_000_000i64.to_be_bytes()),
            ebml(&[0x7B, 0xA9], b"My Video"),
            ebml(&[0x4D, 0x80], b"libebml"),
            ebml(&[0x57, 0x41], b"lx test"),
        ]
        .concat(),
    );
    let video = ebml(&[0xE0], &[ebml(&[0xB0], &[0x07, 0x80]), ebml(&[0xBA], &[0x04, 0x38])].concat());
    let tracks = ebml(
        &[0x16, 0x54, 0xAE, 0x6B],
        &ebml(
            &[0xAE],
            &[
                ebml(&[0xD7], &[1]),
                ebml(&[0x73, 0xC5], &[1]),
                ebml(&[0x83], &[1]),
                ebml(&[0x86], b"V_VP9"),
                ebml(&[0x53, 0x6E], b"Main"),
                video,
            ]
            .concat(),
        ),
    );
    let tags = ebml(
        &[0x12, 0x54, 0xC3, 0x67],
        &ebml(&[0x73, 0x73], &ebml(&[0x67, 0xC8], &[ebml(&[0x45, 0xA3], b"ARTIST"), ebml(&[0x44, 0x87], b"Someone")].concat())),
    );
    let cluster = ebml(&[0x1F, 0x43, 0xB6, 0x75], &[0xE7, 0x81, 0x00]);
    let segment = ebml(&[0x18, 0x53, 0x80, 0x67], &[info, tracks, tags, cluster].concat());
    let bytes = [header, segment].concat();
    let path = dir.file("movie.webm", &bytes);
    let expected: Vec<Row> = vec![
        ("EBML", "EBML Read Version", "1"),
        ("EBML", "Maximum ID Length", "4"),
        ("EBML", "Maximum Size Length", "8"),
        ("EBML", "Document Type", "webm"),
        ("EBML", "Document Type Version", "4"),
        ("EBML", "Document Type Read Version", "2"),
        ("Matroska Info", "Timestamp Scale", "1,000,000 ns"),
        ("Matroska Info", "Date UTC", "2001-01-02 00:00:00.000 Z"),
        ("Matroska Info", "Title", "My Video"),
        ("Matroska Info", "Muxing Application", "libebml"),
        ("Matroska Info", "Writing Application", "lx test"),
        ("Matroska Info", "Duration", "1:01.500"),
        ("Track 1", "Track Number", "1"),
        ("Track 1", "Track UID", "1"),
        ("Track 1", "Track Type", "Video"),
        ("Track 1", "Codec ID", "V_VP9"),
        ("Track 1", "Name", "Main"),
        ("Track 1", "Image Width", "1920 px"),
        ("Track 1", "Image Height", "1080 px"),
        ("Track 1", "Image Size", "1920 x 1080"),
        ("Matroska Tags", "ARTIST", "Someone"),
    ];
    check(&path, "Matroska / WebM", "video/x-matroska", &expected);
    assert!(can_strip(&path));

    strip(&path).unwrap();
    assert_eq!(std::fs::read(&path).unwrap().len(), bytes.len());
    let removed = ["Date UTC", "Title", "Muxing Application", "Writing Application", "Name", "ARTIST"];
    let kept: Vec<Row> = expected.into_iter().filter(|row| !removed.contains(&row.1)).collect();
    check(&path, "Matroska / WebM", "video/x-matroska", &kept);
}

// ---------------------------------------------------------------------------------------
// AVI and WebP
// ---------------------------------------------------------------------------------------

#[test]
fn metadata_avi_read_and_strip() {
    let dir = TempDir::new("avi");
    let mut avih = vec![0u8; 56];
    avih[0..4].copy_from_slice(&40_000u32.to_le_bytes());
    avih[4..8].copy_from_slice(&1_000_000u32.to_le_bytes());
    avih[16..20].copy_from_slice(&250u32.to_le_bytes());
    avih[24..28].copy_from_slice(&1u32.to_le_bytes());
    avih[32..36].copy_from_slice(&320u32.to_le_bytes());
    avih[36..40].copy_from_slice(&240u32.to_le_bytes());
    let mut strh = vec![0u8; 56];
    strh[0..4].copy_from_slice(b"vids");
    strh[4..8].copy_from_slice(b"MJPG");
    strh[20..24].copy_from_slice(&1u32.to_le_bytes());
    strh[24..28].copy_from_slice(&25u32.to_le_bytes());
    strh[32..36].copy_from_slice(&250u32.to_le_bytes());
    let mut strf = vec![0u8; 40];
    strf[0..4].copy_from_slice(&40u32.to_le_bytes());
    strf[4..8].copy_from_slice(&320i32.to_le_bytes());
    strf[8..12].copy_from_slice(&240i32.to_le_bytes());
    strf[12..14].copy_from_slice(&1u16.to_le_bytes());
    strf[14..16].copy_from_slice(&24u16.to_le_bytes());
    strf[16..20].copy_from_slice(b"MJPG");
    let strl = riff_list(b"strl", &[riff_chunk(b"strh", &strh), riff_chunk(b"strf", &strf)].concat());
    let hdrl = riff_list(b"hdrl", &[riff_chunk(b"avih", &avih), strl].concat());
    let info = riff_list(b"INFO", &[riff_chunk(b"INAM", b"My Movie\0"), riff_chunk(b"ISFT", b"Lavf\0")].concat());
    let movi = riff_list(b"movi", &riff_chunk(b"00dc", &[1, 2, 3, 4]));
    let body = [b"AVI ".to_vec(), hdrl.clone(), info.clone(), movi.clone()].concat();
    let bytes = riff_chunk(b"RIFF", &body);
    let path = dir.file("video.avi", &bytes);
    let expected: Vec<Row> = vec![
        ("AVI", "Frame Rate", "25 fps"),
        ("AVI", "Frame Count", "250"),
        ("AVI", "Duration", "0:10.000"),
        ("AVI", "Maximum Data Rate", "8 Mbps"),
        ("AVI", "Stream Count", "1"),
        ("AVI", "Image Width", "320 px"),
        ("AVI", "Image Height", "240 px"),
        ("AVI", "Image Size", "320 x 240"),
        ("Video Track 1", "Stream Type", "Video"),
        ("Video Track 1", "Codec", "MJPG"),
        ("Video Track 1", "Frame Rate", "25"),
        ("Video Track 1", "Duration", "0:10.000"),
        ("Video Track 1", "Length", "250"),
        ("Video Track 1", "Image Width", "320 px"),
        ("Video Track 1", "Image Height", "240 px"),
        ("Video Track 1", "Image Size", "320 x 240"),
        ("Video Track 1", "Bits Per Pixel", "24"),
        ("Video Track 1", "Compression", "MJPG"),
        ("AVI Info", "Title", "My Movie"),
        ("AVI Info", "Software", "Lavf"),
    ];
    check(&path, "AVI", "video/x-msvideo", &expected);
    assert!(can_strip(&path));

    strip(&path).unwrap();
    let stripped = std::fs::read(&path).unwrap();
    assert_eq!(stripped.len(), bytes.len());
    let info_offset = 12 + hdrl.len();
    assert_eq!(&stripped[info_offset..info_offset + 4], b"JUNK");
    assert_eq!(&stripped[info_offset + 4..info_offset + 8], &info[4..8]);
    assert!(stripped[info_offset + 8..info_offset + info.len()].iter().all(|&b| b == 0));
    check(&path, "AVI", "video/x-msvideo", &without(&expected, &["AVI Info"]));
}

#[test]
fn metadata_webp_read_and_strip() {
    let dir = TempDir::new("webp");
    let vp8x = riff_chunk(b"VP8X", &[0x0C, 0, 0, 0, 1, 0, 0, 0, 0, 0]);
    let vp8l = riff_chunk(b"VP8L", &[0x2F, 0x01, 0x00, 0x00, 0x00]);
    let mut tiff = Tiff::new(true);
    let ifd0 = tiff.ifd(&[(0x010F, 2, 5, b"Test\0".to_vec())]);
    let exif = riff_chunk(b"EXIF", &[b"Exif\0\0".to_vec(), tiff.finish(ifd0)].concat());
    let xml = r#"<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"><rdf:Description xmlns:dc="http://purl.org/dc/elements/1.1/" dc:format="image/webp"/></rdf:RDF></x:xmpmeta>"#;
    let xmp_chunk = riff_chunk(b"XMP ", xml.as_bytes());
    let body = [b"WEBP".to_vec(), vp8x, vp8l.clone(), exif, xmp_chunk].concat();
    let bytes = riff_chunk(b"RIFF", &body);
    let path = dir.file("image.webp", &bytes);
    let expected: Vec<Row> = vec![
        ("WebP", "Image Width", "2 px"),
        ("WebP", "Image Height", "1 px"),
        ("WebP", "Image Size", "2 x 1"),
        ("WebP", "Features", "EXIF, XMP"),
        ("WebP", "Compression", "Lossless VP8L"),
        ("EXIF", "Byte Order", "Little-endian (Intel)"),
        ("EXIF", "Make", "Test"),
        ("XMP", "Dublin Core format", "image/webp"),
    ];
    check(&path, "WebP", "image/webp", &expected);

    strip(&path).unwrap();
    let stripped = std::fs::read(&path).unwrap();
    assert_eq!(stripped.len(), bytes.len());
    assert_eq!(stripped[20], 0, "EXIF and XMP feature flags are cleared");
    check(
        &path,
        "WebP",
        "image/webp",
        &[
            ("WebP", "Image Width", "2 px"),
            ("WebP", "Image Height", "1 px"),
            ("WebP", "Image Size", "2 x 1"),
            ("WebP", "Compression", "Lossless VP8L"),
        ],
    );
}

// ---------------------------------------------------------------------------------------
// ASF
// ---------------------------------------------------------------------------------------

fn asf_object(id: &[u8; 16], payload: &[u8]) -> Vec<u8> {
    [id.as_slice(), &((payload.len() + 24) as u64).to_le_bytes(), payload].concat()
}

#[test]
fn metadata_asf_read_and_strip() {
    let dir = TempDir::new("asf");
    const FILE_PROPERTIES: [u8; 16] = [
        0xA1, 0xDC, 0xAB, 0x8C, 0x47, 0xA9, 0xCF, 0x11, 0x8E, 0xE4, 0x00, 0xC0, 0x0C, 0x20, 0x53, 0x65,
    ];
    const STREAM_PROPERTIES: [u8; 16] = [
        0x91, 0x07, 0xDC, 0xB7, 0xB7, 0xA9, 0xCF, 0x11, 0x8E, 0xE6, 0x00, 0xC0, 0x0C, 0x20, 0x53, 0x65,
    ];
    const AUDIO_MEDIA: [u8; 16] = [
        0x40, 0x9E, 0x69, 0xF8, 0x4D, 0x5B, 0xCF, 0x11, 0xA8, 0xFD, 0x00, 0x80, 0x5F, 0x5C, 0x44, 0x2B,
    ];
    let trailing = vec![0x36u8; 50];

    let mut properties = vec![0u8; 80];
    let file_time: u64 = (1_704_067_200 + 11_644_473_600) * 10_000_000;
    properties[24..32].copy_from_slice(&file_time.to_le_bytes());
    properties[32..40].copy_from_slice(&5u64.to_le_bytes());
    properties[40..48].copy_from_slice(&130_000_000u64.to_le_bytes());
    properties[56..64].copy_from_slice(&3000u64.to_le_bytes());
    properties[64..68].copy_from_slice(&2u32.to_le_bytes());
    properties[68..72].copy_from_slice(&3200u32.to_le_bytes());
    properties[72..76].copy_from_slice(&3200u32.to_le_bytes());
    properties[76..80].copy_from_slice(&128_000u32.to_le_bytes());

    let mut stream = AUDIO_MEDIA.to_vec();
    stream.extend([0u8; 16 + 8]);
    stream.extend(18u32.to_le_bytes());
    stream.extend(0u32.to_le_bytes());
    stream.extend(1u16.to_le_bytes());
    stream.extend([0u8; 4]);
    stream.extend(0x0161u16.to_le_bytes());
    stream.extend(2u16.to_le_bytes());
    stream.extend(44_100u32.to_le_bytes());
    stream.extend(16_000u32.to_le_bytes());
    stream.extend(4u16.to_le_bytes());
    stream.extend(16u16.to_le_bytes());
    stream.extend(0u16.to_le_bytes());

    let title = utf16("Song\0");
    let author = utf16("Me\0");
    let mut content = Vec::new();
    for length in [title.len(), author.len(), 0, 0, 0] {
        content.extend((length as u16).to_le_bytes());
    }
    content.extend(&title);
    content.extend(&author);

    let name = utf16("WM/Year\0");
    let value = utf16("2024\0");
    let mut extended = 1u16.to_le_bytes().to_vec();
    extended.extend((name.len() as u16).to_le_bytes());
    extended.extend(&name);
    extended.extend(0u16.to_le_bytes());
    extended.extend((value.len() as u16).to_le_bytes());
    extended.extend(&value);

    let objects = [
        asf_object(&FILE_PROPERTIES, &properties),
        asf_object(&STREAM_PROPERTIES, &stream),
        asf_object(&asf::CONTENT_DESCRIPTION_OBJECT, &content),
        asf_object(&asf::EXTENDED_CONTENT_DESCRIPTION_OBJECT, &extended),
    ];
    let header_size = 30 + objects.iter().map(Vec::len).sum::<usize>();
    let total = header_size + trailing.len();
    let mut objects = objects;
    objects[0][24 + 16..24 + 24].copy_from_slice(&(total as u64).to_le_bytes());
    let mut bytes = ASF_HEADER_GUID.to_vec();
    bytes.extend((header_size as u64).to_le_bytes());
    bytes.extend(4u32.to_le_bytes());
    bytes.extend([1, 2]);
    for object in &objects {
        bytes.extend(object);
    }
    bytes.extend(&trailing);
    let path = dir.file("song.wma", &bytes);

    let header_text = format!("{} bytes", util::n0(header_size as i128));
    let total_text = format!("{} bytes", util::n0(total as i128));
    let expected: Vec<Row> = vec![
        ("ASF", "Header Size", &header_text),
        ("ASF", "Header Object Count", "4"),
        ("ASF", "Declared File Size", &total_text),
        ("ASF", "Data Packet Count", "5"),
        ("ASF", "Creation Time", "2024-01-01 00:00:00.000 Z"),
        ("ASF", "Duration", "0:10.000"),
        ("ASF", "Preroll", "3000 ms"),
        ("ASF", "Broadcast", "No"),
        ("ASF", "Seekable", "Yes"),
        ("ASF", "Minimum Packet Size", "3200"),
        ("ASF", "Maximum Packet Size", "3200"),
        ("ASF", "Maximum Bitrate", "128 kbps"),
        ("Audio Track 1", "Stream Type", "Audio"),
        ("Audio Track 1", "Stream Number", "1"),
        ("Audio Track 1", "Encrypted", "No"),
        ("Audio Track 1", "Codec", "Windows Media Audio"),
        ("Audio Track 1", "Channels", "2"),
        ("Audio Track 1", "Sample Rate", "44100 Hz"),
        ("Audio Track 1", "Average Bitrate", "128 kbps"),
        ("Audio Track 1", "Bits Per Sample", "16"),
        ("ASF Metadata", "Title", "Song"),
        ("ASF Metadata", "Author", "Me"),
        ("ASF Metadata", "WM/Year", "2024"),
    ];
    check(&path, "ASF / Windows Media", "video/x-ms-asf", &expected);
    assert!(can_strip(&path));

    strip(&path).unwrap();
    let stripped = std::fs::read(&path).unwrap();
    assert_eq!(stripped.len(), bytes.len());
    let content_offset = 30 + objects[0].len() + objects[1].len();
    assert_eq!(&stripped[content_offset..content_offset + 16], &asf::PADDING_OBJECT);
    check(&path, "ASF / Windows Media", "video/x-ms-asf", &without(&expected, &["ASF Metadata"]));
}
