//! ShareX's URLUploadWindow (ShareX/Presentation/URLUpload): the Shorten URL layout
//! (crate::shortenurl) with its own heading, and the download it starts
//! (UploadManager.DownloadAndUploadFile, WorkerTask.CreateDownloadTask / DownloadFromURL): the
//! file is saved in the screenshots folder, then uploaded. Spec section 6.

use std::path::{Path, PathBuf};

pub fn window(initial: Option<String>) -> crate::shortenurl::UrlWin {
    crate::shortenurl::UrlWin::new(crate::shortenurl::Kind::Upload, initial)
}

/// The file name a download gets: the server's (Content-Disposition), else the URL's last path
/// segment without query or fragment, URL-decoded; with characters Windows does not allow in
/// file names removed. `None` when there is none (ShareX then does nothing).
pub fn file_name(url: &str, server: Option<&str>) -> Option<String> {
    let from_url = || {
        let decoded = url_decode(url);
        let mut name = decoded.rsplit('/').next().unwrap_or("").to_string();
        if let Some(i) = name.find('?') {
            name.truncate(i);
        }
        if let Some(i) = name.find('#') {
            name.truncate(i);
        }
        name
    };
    let name = server.map(str::to_string).filter(|s| !sanitize(s).is_empty()).unwrap_or_else(from_url);
    Some(sanitize(&name)).filter(|n| !n.is_empty())
}

/// FileHelpers.SanitizeFileName: Path.GetInvalidFileNameChars removed, trimmed.
pub fn sanitize(name: &str) -> String {
    name.trim().chars().filter(|c| !matches!(c, '"' | '<' | '>' | '|' | ':' | '*' | '?' | '\\' | '/') && (*c as u32) >= 32).collect()
}

/// `%xx` and `+` decoded (URLHelpers.URLDecode).
fn url_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'%' if i + 2 < b.len() => match (hex(b[i + 1]), hex(b[i + 2])) {
                (Some(h), Some(l)) => {
                    out.push(h * 16 + l);
                    i += 3;
                    continue;
                }
                _ => out.push(b'%'),
            },
            b'+' => out.push(b' '),
            c => out.push(c),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex(c: u8) -> Option<u8> {
    (c as char).to_digit(16).map(|v| v as u8)
}

/// On a worker thread: downloads `url` into `dir`, asking when the file exists
/// (TaskHelpers.HandleExistsFile with the task's FileExistAction). The saved file, or why not.
pub fn download_to(url: &str, dir: &Path, file_exist_action: &str) -> Result<Option<PathBuf>, String> {
    let got = lx_core::upload::download(url, std::time::Duration::from_secs(120), 2 * 1024 * 1024 * 1024).map_err(|e| format!("Download failed: {e}"))?;
    let Some(name) = file_name(&got.url, got.file_name.as_deref()).or_else(|| file_name(url, None)) else {
        return Ok(None);
    };
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let Some(path) = crate::fileexist::handle_exists(dir.join(name), file_exist_action) else { return Ok(None) };
    std::fs::write(&path, &got.bytes).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(Some(path))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_come_from_the_server_or_the_url() {
        assert_eq!(file_name("https://x.org/a/b%20c.png?size=2#top", None).as_deref(), Some("b c.png"));
        assert_eq!(file_name("https://x.org/a/b.png", Some("report:1.pdf")).as_deref(), Some("report1.pdf"));
        assert_eq!(file_name("https://x.org/", None), None, "nothing to name the file: ShareX does nothing");
    }

    #[test]
    fn a_local_server_file_is_saved_in_the_folder() {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = std::thread::spawn(move || {
            let (mut s, _) = listener.accept().unwrap();
            let mut buf = [0u8; 2048];
            let _ = s.read(&mut buf);
            let head = "HTTP/1.1 200 OK|Content-Type: image/png|Content-Length: 4|Connection: close||";
            s.write_all(head.replace('|', "\r\n").as_bytes()).unwrap();
            s.write_all(b"\x89PNG").unwrap();
        });
        let dir = std::env::temp_dir().join(format!("lx-urlupload-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = download_to(&format!("http://127.0.0.1:{port}/img/shot.png"), &dir, "UniqueName").unwrap().unwrap();
        server.join().unwrap();
        assert_eq!(path, dir.join("shot.png"));
        assert_eq!(std::fs::read(&path).unwrap(), b"\x89PNG");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
