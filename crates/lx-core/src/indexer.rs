//! ShareX's directory indexer (ShareX.Tools/Tools/DirectoryIndexer): a folder tree written as
//! HTML, text, XML or JSON, byte for byte as ShareX writes it (CRLF line ends, its CSS, its
//! size strings and footers). Spec: docs/port/utility-tools-spec.md section 2.

use std::path::{Path, PathBuf};

/// IndexerOutput.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Output {
    Txt,
    Html,
    Xml,
    Json,
}

impl Output {
    /// The name ShareX's settings JSON uses.
    pub fn key(self) -> &'static str {
        match self {
            Output::Txt => "Txt",
            Output::Html => "Html",
            Output::Xml => "Xml",
            Output::Json => "Json",
        }
    }

    pub fn from_key(k: &str) -> Output {
        match k {
            "Txt" => Output::Txt,
            "Xml" => Output::Xml,
            "Json" => Output::Json,
            _ => Output::Html,
        }
    }

    /// The file extension of the output.
    pub fn ext(self) -> &'static str {
        match self {
            Output::Txt => "txt",
            Output::Html => "html",
            Output::Xml => "xml",
            Output::Json => "json",
        }
    }
}

/// IndexerSettings, with ShareX's defaults.
#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub output: Output,
    pub skip_hidden_folders: bool,
    pub skip_hidden_files: bool,
    pub skip_files: bool,
    /// 0 is unlimited.
    pub max_depth: u32,
    pub show_size: bool,
    pub add_footer: bool,
    pub indentation: String,
    pub empty_line_after_folders: bool,
    pub use_custom_css: bool,
    pub display_path: bool,
    pub display_path_limited: bool,
    pub custom_css_path: String,
    pub use_attribute: bool,
    pub parseable_json: bool,
    /// Application settings > Use binary units (KiB, MiB).
    pub binary_units: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            output: Output::Html,
            skip_hidden_folders: true,
            skip_hidden_files: true,
            skip_files: false,
            max_depth: 0,
            show_size: true,
            add_footer: true,
            indentation: "|___".into(),
            empty_line_after_folders: false,
            use_custom_css: false,
            display_path: false,
            display_path_limited: false,
            custom_css_path: String::new(),
            use_attribute: true,
            parseable_json: true,
            binary_units: false,
        }
    }
}

/// A file in the index.
#[derive(Clone, Debug, PartialEq)]
pub struct FileEntry {
    pub name: String,
    pub len: u64,
}

/// FolderInfo: a folder with its files and folders, sorted, and its totals.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Folder {
    pub path: String,
    pub files: Vec<FileEntry>,
    pub folders: Vec<Folder>,
    pub size: u64,
    pub total_files: usize,
    pub total_folders: usize,
}

/// How names are ordered: .NET's String.CompareTo is the current culture's order, which the
/// platform supplies (`Order`); without it, an approximation (case only breaks ties, lower case
/// first).
pub type Order = fn(&str, &str) -> std::cmp::Ordering;

pub fn name_order(a: &str, b: &str) -> std::cmp::Ordering {
    a.to_lowercase().cmp(&b.to_lowercase()).then_with(|| b.cmp(a))
}

impl Folder {
    pub fn new(path: impl Into<String>) -> Self {
        Self { path: path.into(), ..Default::default() }
    }

    /// Path.GetFileName of the folder path.
    pub fn name(&self) -> &str {
        let p = self.path.as_str();
        match p.rfind(['\\', '/', ':']) {
            Some(i) => &p[i + 1..],
            None => p,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.total_files == 0 && self.total_folders == 0
    }

    /// FolderInfo.Update: totals, and the sub folders sorted by name.
    pub fn update(&mut self) {
        self.update_with(name_order);
    }

    pub fn update_with(&mut self, order: Order) {
        for f in &mut self.folders {
            f.update_with(order);
        }
        self.folders.sort_by(|a, b| order(a.name(), b.name()));
        self.size = self.folders.iter().map(|f| f.size).sum::<u64>() + self.files.iter().map(|f| f.len).sum::<u64>();
        self.total_files = self.files.len() + self.folders.iter().map(|f| f.total_files).sum::<usize>();
        self.total_folders = self.folders.len() + self.folders.iter().map(|f| f.total_folders).sum::<usize>();
    }
}

#[cfg(windows)]
fn hidden(m: &std::fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    m.file_attributes() & 0x2 != 0
}

#[cfg(not(windows))]
fn hidden(_: &std::fs::Metadata) -> bool {
    false
}

/// Indexer.GetFolderInfo: reads the folder tree (an unreadable folder is listed empty).
pub fn scan(path: &str, s: &Settings, level: u32) -> Folder {
    scan_with(path, s, level, name_order)
}

/// Junctions and folder links are followed, as .NET's EnumerateDirectories does; a loop of them
/// stops at this depth.
const MAX_LEVEL: u32 = 256;

pub fn scan_with(path: &str, s: &Settings, level: u32, order: Order) -> Folder {
    let mut folder = Folder::new(path);
    if (s.max_depth != 0 && level >= s.max_depth) || level >= MAX_LEVEL {
        return folder;
    }
    let Ok(read) = std::fs::read_dir(path) else { return folder };
    let mut files = Vec::new();
    for e in read.flatten() {
        let full: PathBuf = e.path();
        // A link's own attributes say whether it is hidden; its target says whether it is a folder.
        let Ok(own) = e.metadata() else { continue };
        let is_dir = if e.file_type().is_ok_and(|t| t.is_symlink()) { std::fs::metadata(&full).is_ok_and(|m| m.is_dir()) } else { own.is_dir() };
        if is_dir {
            if s.skip_hidden_folders && hidden(&own) {
                continue;
            }
            folder.folders.push(scan_with(&full.to_string_lossy(), s, level + 1, order));
        } else if !s.skip_files {
            if s.skip_hidden_files && hidden(&own) {
                continue;
            }
            let len = if own.file_type().is_symlink() { std::fs::metadata(&full).map(|m| m.len()).unwrap_or(0) } else { own.len() };
            files.push(FileEntry { name: e.file_name().to_string_lossy().into_owned(), len });
        }
    }
    files.sort_by(|a, b| order(&a.name, &b.name));
    folder.files = files;
    folder
}

/// .NET's custom "0.00" format of a double: the value to 15 significant digits, then rounded
/// half away from zero to `decimals` places.
pub fn dotnet_fixed(v: f64, decimals: usize) -> String {
    let neg = v < 0.0;
    let e = format!("{:.14e}", v.abs());
    let (mant, exp) = e.split_once('e').unwrap_or((&e, "0"));
    let exp: i32 = exp.parse().unwrap_or(0);
    let digits: Vec<u8> = mant.bytes().filter(u8::is_ascii_digit).map(|b| b - b'0').collect();
    // digits[0] is at 10^exp; keep those down to 10^-decimals and round on the next one.
    let keep = (exp + 1 + decimals as i32).max(0) as usize;
    let mut kept: Vec<u8> = (0..keep).map(|i| digits.get(i).copied().unwrap_or(0)).collect();
    if digits.get(keep).is_some_and(|&d| d >= 5) {
        let mut i = kept.len();
        loop {
            if i == 0 {
                kept.insert(0, 1);
                break;
            }
            i -= 1;
            if kept[i] == 9 {
                kept[i] = 0;
            } else {
                kept[i] += 1;
                break;
            }
        }
    }
    let width = decimals + 1;
    while kept.len() < width {
        kept.insert(0, 0);
    }
    let int_len = kept.len() - decimals;
    let int: String = kept[..int_len].iter().map(|d| (b'0' + d) as char).collect();
    let frac: String = kept[int_len..].iter().map(|d| (b'0' + d) as char).collect();
    let body = if decimals == 0 { int } else { format!("{int}.{frac}") };
    if neg && kept.iter().any(|&d| d != 0) { format!("-{body}") } else { body }
}

/// NumberExtensions.ToSizeString: "512 B", "1.50 KB", "2.00 MiB".
pub fn size_string(size: u64, binary: bool) -> String {
    let base: f64 = if binary { 1024.0 } else { 1000.0 };
    if (size as f64) < base {
        return format!("{size} B");
    }
    const DEC: [&str; 7] = ["B", "KB", "MB", "GB", "TB", "PB", "EB"];
    const BIN: [&str; 7] = ["B", "KiB", "MiB", "GiB", "TiB", "PiB", "EiB"];
    let place = ((size as f64).ln() / base.ln()).floor().clamp(0.0, 6.0) as i32;
    let num = size as f64 / base.powi(place);
    format!("{} {}", dotnet_fixed(num, 2), if binary { BIN[place as usize] } else { DEC[place as usize] })
}

/// "{0:n0}": thousands separated.
fn thousands(n: usize) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// URLHelpers.HtmlEncode: HttpUtility.HtmlEncode, then every UTF-16 unit above 127 as "&#n;".
pub fn html_encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 8);
    for c in text.chars() {
        match c {
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '&' => out.push_str("&amp;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            // HttpUtility writes a character beyond the BMP as one reference to its code point.
            c if (c as u32) > 127 => out.push_str(&format!("&#{};", c as u32)),
            c => out.push(c),
        }
    }
    out
}

/// What the footers say: who made the index and when (UTC).
pub struct Footer {
    pub product: String,
    pub when: String,
}

/// ShareX's default CSS for the HTML index (IndexerDefault.css).
pub const DEFAULT_CSS: &str = include_str!("indexer_default.css");

/// Indexer.Index: the index of the folder at `path` as text in the chosen output.
pub fn index(path: &str, s: &Settings, footer: &Footer) -> String {
    index_with(path, s, footer, name_order)
}

/// File.ReadAllText: a byte order mark dropped, anything that is not UTF-8 read leniently.
fn read_text(path: &str) -> Option<String> {
    let b = std::fs::read(path).ok()?;
    let b = b.strip_prefix(&[0xEF, 0xBB, 0xBF][..]).unwrap_or(&b);
    Some(String::from_utf8_lossy(b).into_owned())
}

pub fn index_with(path: &str, s: &Settings, footer: &Footer, order: Order) -> String {
    match s.output {
        Output::Html => {
            let full = std::path::absolute(path).map(|p| p.to_string_lossy().into_owned()).unwrap_or_else(|_| path.to_string());
            // A drive's root keeps its backslash ("C:" alone is the drive's current folder).
            let trimmed = full.trim_end_matches('\\');
            let full = if trimmed.ends_with(':') { format!("{trimmed}\\") } else { trimmed.to_string() };
            let mut root = scan_with(&full, s, 0, order);
            root.update_with(order);
            let css = if s.use_custom_css && !s.custom_css_path.is_empty() { read_text(&s.custom_css_path) } else { None };
            html(&root, s, footer, css.as_deref().unwrap_or(DEFAULT_CSS))
        }
        out => {
            let mut root = scan_with(path, s, 0, order);
            root.update_with(order);
            match out {
                Output::Txt => text(&root, s, footer),
                Output::Xml => xml(&root, s),
                _ => json(&root, s),
            }
        }
    }
}

const NL: &str = "\r\n";

fn line(sb: &mut String, s: &str) {
    sb.push_str(s);
    sb.push_str(NL);
}

/// IndexerText.
pub fn text(root: &Folder, s: &Settings, footer: &Footer) -> String {
    fn folder(sb: &mut String, d: &Folder, level: usize, s: &Settings) {
        let mut row = format!("{}{}", s.indentation.repeat(level), d.name());
        if s.show_size && d.size > 0 {
            row += &format!(" [{}]", size_string(d.size, s.binary_units));
        }
        line(sb, &row);
        for sub in &d.folders {
            if s.empty_line_after_folders {
                sb.push_str(NL);
            }
            folder(sb, sub, level + 1, s);
        }
        if !d.files.is_empty() {
            if s.empty_line_after_folders {
                sb.push_str(NL);
            }
            for f in &d.files {
                let mut row = s.indentation.repeat(level + 1) + &f.name;
                if s.show_size {
                    row += &format!(" [{}]", size_string(f.len, s.binary_units));
                }
                line(sb, &row);
            }
        }
    }
    let mut content = String::new();
    folder(&mut content, root, 0, s);
    let mut out = String::new();
    line(&mut out, content.trim());
    if s.add_footer {
        let f = format!("Generated by {} Directory Indexer on {}.", footer.product, footer.when);
        line(&mut out, &"_".repeat(f.encode_utf16().count()));
        line(&mut out, &f);
    }
    out.trim().to_string()
}

/// IndexerHtml.
pub fn html(root: &Folder, s: &Settings, footer: &Footer, css: &str) -> String {
    let pre_trim = root.path.rfind('\\').map(|i| i + 1).unwrap_or(0);
    fn folder(sb: &mut String, d: &Folder, level: usize, s: &Settings, pre_trim: usize) {
        let mut info = String::new();
        if !d.is_empty() {
            if s.show_size {
                info += &(size_string(d.size, s.binary_units) + " ");
            }
            info.push('(');
            if d.total_files > 0 {
                info += &format!("{} {}", thousands(d.total_files), if d.total_files == 1 { "file" } else { "files" });
            }
            if d.total_folders > 0 {
                if d.total_files > 0 {
                    info += ", ";
                }
                info += &format!("{} {}", thousands(d.total_folders), if d.total_folders == 1 { "folder" } else { "folders" });
            }
            info.push(')');
            info = format!(" <span class=\"FolderInfo\">{}</span>", html_encode(&info));
        }
        let title = if s.display_path {
            if s.display_path_limited {
                d.path.get(pre_trim..).unwrap_or(&d.path).to_string()
            } else {
                d.path.clone()
            }
        } else {
            d.name().to_string()
        };
        let h = (level + 1).clamp(1, 6);
        line(sb, &format!("<h{h}>{}{info}</h{h}>", html_encode(&title)));
        line(sb, &format!("<div class=\"{}\">", if level > 0 { "FolderBorder" } else { "MainFolderBorder" }));
        if !d.files.is_empty() {
            line(sb, "<ul>");
            for f in &d.files {
                let mut row = format!("<li>{}", html_encode(&f.name));
                if s.show_size {
                    row += &format!(" <span class=\"FileSize\">{}</span>", html_encode(&size_string(f.len, s.binary_units)));
                }
                row += "</li>";
                line(sb, &row);
            }
            line(sb, "</ul>");
        }
        for sub in &d.folders {
            folder(sb, sub, level + 1, s, pre_trim);
        }
        line(sb, "</div>");
    }
    let mut out = String::new();
    line(&mut out, "<!DOCTYPE html>");
    line(&mut out, "<html>");
    line(&mut out, "<head>");
    line(&mut out, "<meta charset=\"UTF-8\">");
    line(&mut out, "<meta http-equiv=\"X-UA-Compatible\" content=\"IE=edge\">");
    line(&mut out, &format!("<title>{}</title>", html_encode(&format!("Index for {}", root.name()))));
    line(&mut out, &format!("<style type=\"text/css\">\r\n{css}\r\n</style>"));
    line(&mut out, "</head>");
    line(&mut out, "<body>");
    let mut content = String::new();
    folder(&mut content, root, 0, s, pre_trim);
    line(&mut out, content.trim());
    if s.add_footer {
        line(&mut out, &format!("<div>Generated by {} Directory Indexer on {}</div>", html_encode(&footer.product), footer.when));
    }
    line(&mut out, "</body>");
    line(&mut out, "</html>");
    out.trim().to_string()
}

fn xml_attr(v: &str) -> String {
    v.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\r', "&#xD;").replace('\n', "&#xA;").replace('\t', "&#x9;")
}

fn xml_text(v: &str) -> String {
    v.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// IndexerXml: XmlWriter with Indent (two spaces, CRLF), UTF-8 declaration.
pub fn xml(root: &Folder, s: &Settings) -> String {
    struct W {
        out: String,
        depth: usize,
    }
    impl W {
        fn pad(&mut self) {
            self.out.push_str(NL);
            self.out.push_str(&"  ".repeat(self.depth));
        }
    }
    // An element: its attributes, then (name, children writer) or text, or nothing.
    fn element(w: &mut W, name: &str, attrs: &[(&str, String)], body: impl FnOnce(&mut W) -> bool) {
        w.pad();
        w.out.push('<');
        w.out.push_str(name);
        for (k, v) in attrs {
            w.out.push_str(&format!(" {k}=\"{}\"", xml_attr(v)));
        }
        let at = w.out.len();
        w.out.push('>');
        w.depth += 1;
        let wrote = body(w);
        w.depth -= 1;
        if wrote {
            w.pad();
            w.out.push_str(&format!("</{name}>"));
        } else {
            w.out.truncate(at);
            w.out.push_str(" />");
        }
    }
    fn leaf(w: &mut W, name: &str, text: &str) {
        w.pad();
        w.out.push_str(&format!("<{name}>{}</{name}>", xml_text(text)));
    }
    fn file(w: &mut W, f: &FileEntry, s: &Settings) {
        let size = s.show_size.then(|| size_string(f.len, s.binary_units));
        let mut attrs = Vec::new();
        if s.use_attribute {
            attrs.push(("Name", f.name.clone()));
            if let Some(z) = &size {
                attrs.push(("Size", z.clone()));
            }
        }
        element(w, "File", &attrs, |w| {
            if s.use_attribute {
                return false;
            }
            leaf(w, "Name", &f.name);
            if let Some(z) = &size {
                leaf(w, "Size", z);
            }
            true
        });
    }
    fn folder(w: &mut W, d: &Folder, s: &Settings) {
        let size = (s.show_size && !d.is_empty()).then(|| size_string(d.size, s.binary_units));
        let mut attrs = Vec::new();
        if s.use_attribute {
            attrs.push(("Name", d.name().to_string()));
            if let Some(z) = &size {
                attrs.push(("Size", z.clone()));
            }
        }
        element(w, "Folder", &attrs, |w| {
            let mut wrote = false;
            if !s.use_attribute {
                leaf(w, "Name", d.name());
                if let Some(z) = &size {
                    leaf(w, "Size", z);
                }
                wrote = true;
            }
            if !d.files.is_empty() {
                element(w, "Files", &[], |w| {
                    for f in &d.files {
                        file(w, f, s);
                    }
                    true
                });
                wrote = true;
            }
            if !d.folders.is_empty() {
                element(w, "Folders", &[], |w| {
                    for sub in &d.folders {
                        folder(w, sub, s);
                    }
                    true
                });
                wrote = true;
            }
            wrote
        });
    }
    let mut w = W { out: "<?xml version=\"1.0\" encoding=\"utf-8\"?>".into(), depth: 0 };
    folder(&mut w, root, s);
    w.out
}

/// A JSON string as Json.NET writes it (default escaping).
fn json_str(v: &str) -> String {
    let mut out = String::from("\"");
    for c in v.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            c if (c as u32) < 0x20 || c == '\u{85}' || c == '\u{2028}' || c == '\u{2029}' => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// IndexerJson: Json.NET, Formatting.Indented (two spaces, CRLF).
pub fn json(root: &Folder, s: &Settings) -> String {
    enum V {
        Str(String),
        Obj(Vec<(String, V)>),
        Arr(Vec<V>),
    }
    fn write(v: &V, depth: usize, out: &mut String) {
        let pad = |d: usize| format!("{NL}{}", "  ".repeat(d));
        match v {
            V::Str(s) => out.push_str(&json_str(s)),
            V::Obj(props) => {
                out.push('{');
                for (i, (k, v)) in props.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    out.push_str(&pad(depth + 1));
                    out.push_str(&json_str(k));
                    out.push_str(": ");
                    write(v, depth + 1, out);
                }
                if !props.is_empty() {
                    out.push_str(&pad(depth));
                }
                out.push('}');
            }
            V::Arr(items) => {
                out.push('[');
                for (i, v) in items.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    out.push_str(&pad(depth + 1));
                    write(v, depth + 1, out);
                }
                if !items.is_empty() {
                    out.push_str(&pad(depth));
                }
                out.push(']');
            }
        }
    }
    fn props(d: &Folder, s: &Settings) -> Vec<(String, V)> {
        if !s.parseable_json {
            let mut items: Vec<V> = d.folders.iter().map(|f| V::Obj(props(f, s))).collect();
            items.extend(d.files.iter().map(|f| V::Str(f.name.clone())));
            return vec![(d.name().to_string(), V::Arr(items))];
        }
        let mut p = vec![("Name".to_string(), V::Str(d.name().to_string()))];
        if s.show_size {
            p.push(("Size".into(), V::Str(size_string(d.size, s.binary_units))));
        }
        if !d.folders.is_empty() {
            p.push(("Folders".into(), V::Arr(d.folders.iter().map(|f| V::Obj(props(f, s))).collect())));
        }
        if !d.files.is_empty() {
            let files = d
                .files
                .iter()
                .map(|f| {
                    let mut o = vec![("Name".to_string(), V::Str(f.name.clone()))];
                    if s.show_size {
                        o.push(("Size".into(), V::Str(size_string(f.len, s.binary_units))));
                    }
                    V::Obj(o)
                })
                .collect();
            p.push(("Files".into(), V::Arr(files)));
        }
        p
    }
    let mut out = String::new();
    write(&V::Obj(props(root, s)), 0, &mut out);
    out
}

/// "Index for <folder>": the name ShareX offers when saving.
pub fn suggested_name(folder: &str) -> String {
    let trimmed = folder.trim_end_matches(['\\', '/']);
    let name = Path::new(trimmed).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    format!("Index for {name}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree() -> Folder {
        let mut root = Folder::new(r"C:\Data\Root");
        root.files = vec![FileEntry { name: "a.txt".into(), len: 1500 }, FileEntry { name: "B.txt".into(), len: 10 }];
        let mut sub = Folder::new(r"C:\Data\Root\Sub & Co");
        sub.files = vec![FileEntry { name: "é.png".into(), len: 2_000_000 }];
        root.folders = vec![sub, Folder::new(r"C:\Data\Root\Empty")];
        root.update();
        root
    }

    fn footer() -> Footer {
        Footer { product: "LawyerX".into(), when: "2026-12-03 at 10:00:00 UTC".into() }
    }

    #[test]
    fn numbers_round_like_dotnet() {
        assert_eq!(dotnet_fixed(1.005, 2), "1.01");
        assert_eq!(dotnet_fixed(1.125, 2), "1.13");
        assert_eq!(dotnet_fixed(2.625, 2), "2.63");
        assert_eq!(dotnet_fixed(9.995, 2), "10.00");
        assert_eq!(dotnet_fixed(0.5, 0), "1");
        assert_eq!(dotnet_fixed(999.999, 2), "1000.00");
        assert_eq!(dotnet_fixed(1.5, 2), "1.50");
        assert_eq!(size_string(1005, false), "1.01 KB");
        assert_eq!(html_encode("\u{1F600}.png"), "&#128512;.png");
    }

    #[test]
    fn sizes_read_like_sharex() {
        assert_eq!(size_string(999, false), "999 B");
        assert_eq!(size_string(1500, false), "1.50 KB");
        assert_eq!(size_string(1024, true), "1.00 KiB");
        assert_eq!(size_string(2_000_000, false), "2.00 MB");
        assert_eq!(thousands(1234567), "1,234,567");
    }

    #[test]
    fn totals_and_order() {
        let t = tree();
        assert_eq!((t.size, t.total_files, t.total_folders), (2_001_510, 3, 2));
        assert_eq!(t.folders.iter().map(Folder::name).collect::<Vec<_>>(), ["Empty", "Sub & Co"]);
        let mut names = vec!["b", "A", "a", "B"];
        names.sort_by(|a, b| name_order(a, b));
        assert_eq!(names, ["a", "A", "b", "B"]);
    }

    #[test]
    fn text_index() {
        let out = text(&tree(), &Settings::default(), &footer());
        let lines: Vec<&str> = out.split("\r\n").collect();
        assert_eq!(&lines[..5], ["Root [2.00 MB]", "|___Empty", "|___Sub & Co [2.00 MB]", "|___|___é.png [2.00 MB]", "|___a.txt [1.50 KB]"]);
        assert_eq!(lines[6], "_".repeat(lines[7].len()));
        assert_eq!(lines[7], "Generated by LawyerX Directory Indexer on 2026-12-03 at 10:00:00 UTC.");
    }

    #[test]
    fn html_index() {
        let s = Settings { show_size: true, ..Default::default() };
        let out = html(&tree(), &s, &footer(), "body {}");
        assert!(out.starts_with("<!DOCTYPE html>\r\n<html>\r\n<head>\r\n<meta charset=\"UTF-8\">"));
        assert!(out.contains("<title>Index for Root</title>"));
        assert!(out.contains("<h1>Root <span class=\"FolderInfo\">2.00 MB (3 files, 2 folders)</span></h1>\r\n<div class=\"MainFolderBorder\">\r\n<ul>\r\n<li>a.txt <span class=\"FileSize\">1.50 KB</span></li>"));
        assert!(out.contains("<h2>Sub &amp; Co <span class=\"FolderInfo\">2.00 MB (1 file)</span></h2>"));
        assert!(out.contains("<li>&#233;.png"));
        assert!(out.contains("<h2>Empty</h2>\r\n<div class=\"FolderBorder\">\r\n</div>"));
        assert!(out.ends_with("<div>Generated by LawyerX Directory Indexer on 2026-12-03 at 10:00:00 UTC</div>\r\n</body>\r\n</html>"));
        let limited = html(&tree(), &Settings { display_path: true, display_path_limited: true, ..Default::default() }, &footer(), "");
        assert!(limited.contains("<h2>Root\\Sub &amp; Co"));
    }

    #[test]
    fn xml_index() {
        let out = xml(&tree(), &Settings::default());
        let want = "<?xml version=\"1.0\" encoding=\"utf-8\"?>\r\n<Folder Name=\"Root\" Size=\"2.00 MB\">\r\n  <Files>\r\n    <File Name=\"a.txt\" Size=\"1.50 KB\" />\r\n    <File Name=\"B.txt\" Size=\"10 B\" />\r\n  </Files>\r\n  <Folders>\r\n    <Folder Name=\"Empty\" />\r\n    <Folder Name=\"Sub &amp; Co\" Size=\"2.00 MB\">\r\n      <Files>\r\n        <File Name=\"é.png\" Size=\"2.00 MB\" />\r\n      </Files>\r\n    </Folder>\r\n  </Folders>\r\n</Folder>";
        assert_eq!(out, want);
        let el = xml(&tree(), &Settings { use_attribute: false, show_size: false, ..Default::default() });
        assert!(el.contains("<Folder>\r\n  <Name>Root</Name>\r\n  <Files>\r\n    <File>\r\n      <Name>a.txt</Name>\r\n    </File>"));
    }

    #[test]
    fn json_index() {
        let s = Settings { show_size: false, ..Default::default() };
        let out = json(&tree(), &s);
        assert!(out.starts_with("{\r\n  \"Name\": \"Root\",\r\n  \"Folders\": [\r\n    {\r\n      \"Name\": \"Empty\"\r\n    },"));
        assert!(out.ends_with("  \"Files\": [\r\n    {\r\n      \"Name\": \"a.txt\"\r\n    },\r\n    {\r\n      \"Name\": \"B.txt\"\r\n    }\r\n  ]\r\n}"));
        let simple = json(&tree(), &Settings { parseable_json: false, ..Default::default() });
        assert_eq!(simple, "{\r\n  \"Root\": [\r\n    {\r\n      \"Empty\": []\r\n    },\r\n    {\r\n      \"Sub & Co\": [\r\n        \"é.png\"\r\n      ]\r\n    },\r\n    \"a.txt\",\r\n    \"B.txt\"\r\n  ]\r\n}");
    }

    #[test]
    fn scans_a_real_folder() {
        let dir = std::env::temp_dir().join(format!("lx-index-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("inner")).unwrap();
        std::fs::write(dir.join("one.txt"), b"12345").unwrap();
        std::fs::write(dir.join("inner").join("two.txt"), b"12").unwrap();
        let mut f = scan(&dir.to_string_lossy(), &Settings::default(), 0);
        f.update();
        assert_eq!((f.size, f.total_files, f.total_folders), (7, 2, 1));
        let shallow = scan(&dir.to_string_lossy(), &Settings { max_depth: 1, ..Default::default() }, 0);
        assert!(shallow.folders[0].files.is_empty(), "depth 1 lists the folder but not inside it");
        let only = scan(&dir.to_string_lossy(), &Settings { skip_files: true, ..Default::default() }, 0);
        assert!(only.files.is_empty());
        assert_eq!(suggested_name(&format!("{}\\", dir.display())), format!("Index for {}", dir.file_name().unwrap().to_string_lossy()));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
