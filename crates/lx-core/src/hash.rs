//! File hashes for the Hash checker (ShareX.HelpersLib/Cryptographic/HashChecker.cs): the
//! algorithms ShareX offers, the read loop with progress and stop, and how two hashes compare.
//! CRC-32 is computed here; MD5 and the SHA family come from the platform (lx-platform's
//! `hash::digest`), which hands back the same `Digest` trait.

use std::io::Read;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// ShareX's HashCheckerAlgorithm, in its order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HashKind {
    Crc32,
    Md5,
    Sha1,
    Sha256,
    Sha384,
    Sha512,
}

impl HashKind {
    pub const ALL: [HashKind; 6] = [HashKind::Crc32, HashKind::Md5, HashKind::Sha1, HashKind::Sha256, HashKind::Sha384, HashKind::Sha512];

    /// The name ShareX's combo box shows (HashCheckerViewModel.Algorithms).
    pub fn name(self) -> &'static str {
        match self {
            HashKind::Crc32 => "CRC-32",
            HashKind::Md5 => "MD5",
            HashKind::Sha1 => "SHA-1",
            HashKind::Sha256 => "SHA-256",
            HashKind::Sha384 => "SHA-384",
            HashKind::Sha512 => "SHA-512",
        }
    }

    /// Length of the hash in bytes.
    pub fn bytes(self) -> usize {
        match self {
            HashKind::Crc32 => 4,
            HashKind::Md5 => 16,
            HashKind::Sha1 => 20,
            HashKind::Sha256 => 32,
            HashKind::Sha384 => 48,
            HashKind::Sha512 => 64,
        }
    }
}

/// A running hash.
pub trait Digest: Send {
    fn update(&mut self, data: &[u8]);
    fn finish(self: Box<Self>) -> Vec<u8>;
}

/// ShareX's Crc32: polynomial 0xEDB88320, seed and final xor 0xFFFFFFFF, written big-endian
/// (Crc32.cs HashFinal), which is the usual CRC-32.
#[derive(Default)]
pub struct Crc32(crc32fast::Hasher);

impl Digest for Crc32 {
    fn update(&mut self, data: &[u8]) {
        self.0.update(data);
    }
    fn finish(self: Box<Self>) -> Vec<u8> {
        self.0.finalize().to_be_bytes().to_vec()
    }
}

/// Upper-case hex, as the window shows hashes (HashCheckerViewModel: ToUpperInvariant).
pub fn hex_upper(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02X}")).collect()
}

/// What hashing a file came to.
#[derive(Debug, PartialEq)]
pub enum HashOutcome {
    Done(String),
    Stopped,
}

/// Reads `reader` (of `len` bytes) to the end into `digest`. `progress` gets the percentage
/// at most every 200 ms and 100 at the end (HashChecker.HashCheckThread); a set `stop` ends it.
pub fn hash_reader(mut reader: impl Read, len: u64, mut digest: Box<dyn Digest>, stop: &AtomicBool, mut progress: impl FnMut(f64)) -> std::io::Result<HashOutcome> {
    let mut buf = vec![0u8; 1 << 20];
    let mut total: u64 = 0;
    let mut last = Instant::now();
    loop {
        if stop.load(Ordering::Relaxed) {
            progress(0.0);
            return Ok(HashOutcome::Stopped);
        }
        let n = match reader.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        };
        digest.update(&buf[..n]);
        total += n as u64;
        if last.elapsed() > Duration::from_millis(200) && len > 0 {
            progress(total as f64 / len as f64 * 100.0);
            last = Instant::now();
        }
    }
    progress(100.0);
    Ok(HashOutcome::Done(hex_upper(&digest.finish())))
}

/// HashCheckerViewModel.HashesMatch: both given, and equal ignoring case once the target is
/// trimmed. `None` when there is nothing to compare yet.
pub fn compare(result: &str, target: &str) -> Option<bool> {
    if result.trim().is_empty() || target.trim().is_empty() {
        return None;
    }
    Some(result.eq_ignore_ascii_case(target.trim()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crc32_reads_like_sharex() {
        let stop = AtomicBool::new(false);
        let mut seen = Vec::new();
        let out = hash_reader(&b"123456789"[..], 9, Box::new(Crc32::default()), &stop, |p| seen.push(p)).unwrap();
        assert_eq!(out, HashOutcome::Done("CBF43926".into()));
        assert_eq!(seen.last(), Some(&100.0));
    }

    #[test]
    fn a_set_stop_ends_it() {
        let stop = AtomicBool::new(true);
        let out = hash_reader(&b"abc"[..], 3, Box::new(Crc32::default()), &stop, |_| {}).unwrap();
        assert_eq!(out, HashOutcome::Stopped);
    }

    #[test]
    fn comparing_ignores_case_and_the_targets_spaces() {
        assert_eq!(compare("ABCD", " abcd \n"), Some(true));
        assert_eq!(compare("ABCD", "abce"), Some(false));
        assert_eq!(compare("", "abcd"), None);
        assert_eq!(compare("ABCD", "   "), None);
        // The result is not trimmed (ShareX trims only the target).
        assert_eq!(compare(" ABCD", "abcd"), Some(false));
    }

    #[test]
    fn names_and_lengths() {
        assert_eq!(HashKind::ALL.map(HashKind::name), ["CRC-32", "MD5", "SHA-1", "SHA-256", "SHA-384", "SHA-512"]);
        assert_eq!(HashKind::Sha512.bytes(), 64);
        assert_eq!(hex_upper(&[0x0a, 0xff]), "0AFF");
    }
}
