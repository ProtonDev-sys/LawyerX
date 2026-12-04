//! `.sxie` image effect packages (ImageEffectPackager, spec §1.4): a zip holding `Config.json`
//! (the preset) and the preset's image assets. A small zip reader and writer (stored and
//! deflate entries) on miniz_oxide.

use std::io::Write;
use std::path::{Component, Path, PathBuf};

pub const CONFIG_FILE: &str = "Config.json";
/// ZipManager.Extract's limit for a package's uncompressed size.
pub const MAX_UNCOMPRESSED: u64 = 100_000_000;
/// FileHelpers.ImageFileExtensions.
pub const IMAGE_EXTENSIONS: [&str; 7] = ["jpg", "jpeg", "png", "gif", "bmp", "ico", "webp"];

pub fn is_image_file(name: &str) -> bool {
    Path::new(name).extension().and_then(|e| e.to_str()).is_some_and(|e| IMAGE_EXTENSIONS.iter().any(|x| x.eq_ignore_ascii_case(e)))
}

pub struct Entry {
    pub name: String,
    pub data: Vec<u8>,
}

fn crc(data: &[u8]) -> u32 {
    let mut h = crc32fast::Hasher::new();
    h.update(data);
    h.finalize()
}

/// The time as MS-DOS date and time (local time is not known here; UTC).
fn dos_now() -> (u16, u16) {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) as i64;
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    // Civil date from days since 1970-01-01 (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    let date = (((y - 1980).clamp(0, 127) as u16) << 9) | ((m as u16) << 5) | d as u16;
    let time = (((rem / 3600) as u16) << 11) | ((((rem % 3600) / 60) as u16) << 5) | ((rem % 60) / 2) as u16;
    (time, date)
}

/// A zip of `entries`, each deflated (stored when deflate does not help).
pub fn write_zip(entries: &[Entry]) -> Vec<u8> {
    let (time, date) = dos_now();
    let mut out = Vec::new();
    let mut central = Vec::new();
    for e in entries {
        let packed = miniz_oxide::deflate::compress_to_vec(&e.data, 6);
        let (method, body): (u16, &[u8]) = if packed.len() < e.data.len() { (8, &packed) } else { (0, &e.data) };
        let name = e.name.replace('\\', "/");
        let offset = out.len() as u32;
        let c = crc(&e.data);
        let header = |sig: u32, central: bool| {
            let mut h = Vec::new();
            h.extend_from_slice(&sig.to_le_bytes());
            if central {
                h.extend_from_slice(&20u16.to_le_bytes()); // version made by
            }
            h.extend_from_slice(&20u16.to_le_bytes()); // version needed
            h.extend_from_slice(&0x0800u16.to_le_bytes()); // UTF-8 names
            h.extend_from_slice(&method.to_le_bytes());
            h.extend_from_slice(&time.to_le_bytes());
            h.extend_from_slice(&date.to_le_bytes());
            h.extend_from_slice(&c.to_le_bytes());
            h.extend_from_slice(&(body.len() as u32).to_le_bytes());
            h.extend_from_slice(&(e.data.len() as u32).to_le_bytes());
            h.extend_from_slice(&(name.len() as u16).to_le_bytes());
            h.extend_from_slice(&0u16.to_le_bytes()); // extra
            if central {
                h.extend_from_slice(&0u16.to_le_bytes()); // comment
                h.extend_from_slice(&0u16.to_le_bytes()); // disk
                h.extend_from_slice(&0u16.to_le_bytes()); // internal attributes
                h.extend_from_slice(&0u32.to_le_bytes()); // external attributes
                h.extend_from_slice(&offset.to_le_bytes());
            }
            h.extend_from_slice(name.as_bytes());
            h
        };
        out.extend_from_slice(&header(0x0403_4b50, false));
        out.extend_from_slice(body);
        central.extend_from_slice(&header(0x0201_4b50, true));
    }
    let cd_offset = out.len() as u32;
    out.extend_from_slice(&central);
    out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    out.extend_from_slice(&[0, 0, 0, 0]);
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&(central.len() as u32).to_le_bytes());
    out.extend_from_slice(&cd_offset.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out
}

fn u16_at(b: &[u8], i: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(i..i + 2)?.try_into().ok()?))
}

fn u32_at(b: &[u8], i: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(i..i + 4)?.try_into().ok()?))
}

/// One entry of a zip's central directory.
struct Central {
    name: String,
    crc: u32,
    method: u16,
    packed: u64,
    size: u64,
    offset: u64,
}

fn central_directory(zip: &[u8]) -> Result<Vec<Central>, String> {
    let bad = || "Not a valid package (zip) file.".to_string();
    let min = zip.len().saturating_sub(22 + 65_535);
    let eocd = (min..=zip.len().saturating_sub(22)).rev().find(|&i| u32_at(zip, i) == Some(0x0605_4b50)).ok_or_else(bad)?;
    let count = u16_at(zip, eocd + 10).ok_or_else(bad)? as usize;
    let mut at = u32_at(zip, eocd + 16).ok_or_else(bad)? as usize;
    let mut out = Vec::with_capacity(count);
    for _ in 0..count {
        if u32_at(zip, at) != Some(0x0201_4b50) {
            return Err(bad());
        }
        let flags = u16_at(zip, at + 8).ok_or_else(bad)?;
        let method = u16_at(zip, at + 10).ok_or_else(bad)?;
        let crc = u32_at(zip, at + 16).ok_or_else(bad)?;
        let packed = u32_at(zip, at + 20).ok_or_else(bad)? as u64;
        let size = u32_at(zip, at + 24).ok_or_else(bad)? as u64;
        let nlen = u16_at(zip, at + 28).ok_or_else(bad)? as usize;
        let xlen = u16_at(zip, at + 30).ok_or_else(bad)? as usize;
        let clen = u16_at(zip, at + 32).ok_or_else(bad)? as usize;
        let offset = u32_at(zip, at + 42).ok_or_else(bad)? as u64;
        let raw = zip.get(at + 46..at + 46 + nlen).ok_or_else(bad)?;
        let name = if flags & 0x0800 != 0 { String::from_utf8_lossy(raw).into_owned() } else { raw.iter().map(|&c| c as char).collect() };
        out.push(Central { name, crc, method, packed, size, offset });
        at += 46 + nlen + xlen + clen;
    }
    Ok(out)
}

fn entry_data(zip: &[u8], c: &Central) -> Result<Vec<u8>, String> {
    let bad = || format!("Could not read {} from the package.", c.name);
    let at = c.offset as usize;
    if u32_at(zip, at) != Some(0x0403_4b50) {
        return Err(bad());
    }
    let nlen = u16_at(zip, at + 26).ok_or_else(bad)? as usize;
    let xlen = u16_at(zip, at + 28).ok_or_else(bad)? as usize;
    let start = at + 30 + nlen + xlen;
    let body = zip.get(start..start + c.packed as usize).ok_or_else(bad)?;
    let data = match c.method {
        0 => body.to_vec(),
        8 => miniz_oxide::inflate::decompress_to_vec_with_limit(body, c.size as usize).map_err(|_| bad())?,
        _ => return Err(format!("{} uses a compression method LawyerX cannot read.", c.name)),
    };
    if crc(&data) != c.crc {
        return Err(bad());
    }
    Ok(data)
}

/// Every file in a zip (directories skipped).
pub fn read_zip(zip: &[u8]) -> Result<Vec<Entry>, String> {
    central_directory(zip)?.iter().filter(|c| !c.name.ends_with('/')).map(|c| Ok(Entry { name: c.name.clone(), data: entry_data(zip, c)? })).collect()
}

/// ImageEffectPackager.Package: Config.json and the assets folder's images (recursively,
/// named from the assets folder's parent). Returns the package path.
pub fn package(output: &Path, config_json: &str, assets: Option<&Path>) -> std::io::Result<PathBuf> {
    let mut entries = vec![Entry { name: CONFIG_FILE.into(), data: config_json.as_bytes().to_vec() }];
    if let Some(dir) = assets.filter(|d| d.is_dir()) {
        let parent = dir.parent().unwrap_or(dir);
        let mut stack = vec![dir.to_path_buf()];
        let mut files = Vec::new();
        while let Some(d) = stack.pop() {
            let mut list: Vec<_> = std::fs::read_dir(&d)?.filter_map(Result::ok).map(|e| e.path()).collect();
            list.sort();
            for p in list {
                if p.is_dir() {
                    stack.push(p);
                } else if is_image_file(&p.to_string_lossy()) {
                    files.push(p);
                }
            }
        }
        for p in files {
            let rel = p.strip_prefix(parent).unwrap_or(&p);
            let name = rel.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect::<Vec<_>>().join("/");
            entries.push(Entry { name, data: std::fs::read(&p)? });
        }
    }
    if let Some(d) = output.parent() {
        std::fs::create_dir_all(d)?;
    }
    let mut f = std::fs::File::create(output)?;
    f.write_all(&write_zip(&entries))?;
    Ok(output.to_path_buf())
}

/// Where an entry lands under `dest`, or None when its name would leave it (ZipManager's
/// checks: rooted names and `..` escapes are skipped).
pub fn safe_target(dest: &Path, name: &str) -> Option<PathBuf> {
    let rel = Path::new(name);
    if rel.has_root() || name.starts_with(['/', '\\']) || name.chars().nth(1) == Some(':') {
        return None;
    }
    let mut out = PathBuf::new();
    for c in Path::new(&name.replace('/', std::path::MAIN_SEPARATOR_STR)).components() {
        match c {
            Component::Normal(p) => out.push(p),
            Component::CurDir => {}
            Component::ParentDir => {
                if !out.pop() {
                    return None;
                }
            }
            _ => return None,
        }
    }
    (!out.as_os_str().is_empty()).then(|| dest.join(out))
}

/// ImageEffectPackager.ExtractPackage: the image entries go under `dest` (overwriting), and
/// the root Config.json comes back as text.
pub fn extract(package: &Path, dest: &Path) -> Result<Option<String>, String> {
    let zip = std::fs::read(package).map_err(|e| e.to_string())?;
    let dir = central_directory(&zip)?;
    let total: u64 = dir.iter().map(|c| c.size).sum();
    if total > MAX_UNCOMPRESSED {
        return Err(format!("Archive is too large.\n\nUncompressed size: {total} bytes\nMaximum allowed size: {MAX_UNCOMPRESSED} bytes"));
    }
    let mut config = None;
    for c in &dir {
        let file_name = c.name.rsplit('/').next().unwrap_or(&c.name);
        if is_image_file(file_name) {
            if let Some(target) = safe_target(dest, &c.name) {
                let data = entry_data(&zip, c)?;
                if let Some(d) = target.parent() {
                    std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
                }
                std::fs::write(&target, data).map_err(|e| e.to_string())?;
            }
        } else if config.is_none() && c.name.eq_ignore_ascii_case(CONFIG_FILE) {
            let data = entry_data(&zip, c)?;
            config = Some(String::from_utf8_lossy(&data).trim_start_matches('\u{feff}').to_string());
        }
    }
    Ok(config)
}
