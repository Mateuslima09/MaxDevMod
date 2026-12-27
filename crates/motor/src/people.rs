//! The Modo Personagem's people packed into the app (`build.rs`), put in the folder they're read from
//! (`westplay_setup::own_character::dir`) when they aren't there: on a fresh PC the first start has them all, before
//! WestPlay's mod is made (owner 2026-11-07: "format the PC, run the program, and it's all ready").
//!
//! Only files missing, or not the size packed, are written: a person re-exported on this PC since (the same size is
//! taken as the same file) stays as it is, and a file the owner added that the pack doesn't have is left alone. The
//! first start of an app with another pack puts all of its files there, the same size or not: an animation remade with
//! as many frames has the size of the one before (the tattooed man's crouch, 2026-12-22).
//!
//! The files are deflated in the pack, each unpacked only to be written or compared, one at a time: the app never has
//! the 480 MB of them in memory (owner 2026-12-24, "using so much memory").

use std::io::Read;
use std::path::Path;

/// The pack (`build.rs`): empty of files in a build without the people. A `static`: as a `const`
/// the compiler copied it at each use, up to 24 GB of memory (2026-12-24).
static PACK: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/people.pack"));

/// Puts the packed people's files that are missing in their folder; how many were written.
pub fn install() -> usize {
    let Some(dir) = westplay_setup::own_character::dir() else { return 0 };
    // The pack put there last, beside the folder (not in it: the folder goes whole into the mod).
    let (mark, pack) = (dir.with_extension("pacote"), env!("PEOPLE_MARK"));
    let new_pack = std::fs::read_to_string(&mark).ok().as_deref() != Some(pack);
    let (mut written, mut failed) = (0, false);
    for file in files(PACK) {
        let to = dir.join(file.path);
        let same_size = std::fs::metadata(&to).is_ok_and(|m| m.len() == u64::from(file.size));
        if same_size && !new_pack {
            continue;
        }
        let Some(bytes) = file.unpacked() else {
            failed = true;
            westplay_host::log!("character: {} doesn't unpack", file.path);
            continue;
        };
        if same_size && std::fs::read(&to).is_ok_and(|there| there == bytes) {
            continue;
        }
        match write(&to, &bytes) {
            Ok(()) => written += 1,
            Err(e) => {
                failed = true;
                westplay_host::log!("character: couldn't write {}: {e}", to.display());
            }
        }
    }
    if new_pack && !failed && !files(PACK).is_empty() {
        let _ = std::fs::write(&mark, pack);
    }
    written
}

/// A file of the pack: its path (`/`-separated, relative), its size, and its bytes deflated.
#[derive(Debug, PartialEq)]
struct Packed<'a> {
    path: &'a str,
    size: u32,
    bytes: &'a [u8],
}

impl Packed<'_> {
    /// Its bytes, or `None` if they aren't the size it says.
    fn unpacked(&self) -> Option<Vec<u8>> {
        let mut out = Vec::with_capacity(self.size as usize);
        flate2::read::DeflateDecoder::new(self.bytes).take(u64::from(self.size) + 1).read_to_end(&mut out).ok()?;
        (out.len() == self.size as usize).then_some(out)
    }
}

/// Writes `bytes` beside `to` first, then moves them over it: never half a file there.
fn write(to: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(parent) = to.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let partial = to.with_extension("partial");
    std::fs::write(&partial, bytes)?;
    std::fs::rename(&partial, to)
}

/// The pack's files: none if it isn't one.
fn files(pack: &[u8]) -> Vec<Packed<'_>> {
    let mut out = Vec::new();
    let Some(mut rest) = pack.strip_prefix(b"WPP2") else { return out };
    while !rest.is_empty() {
        let Some((path, after)) = take(rest, 2) else { break };
        let Some((path, after)) = take(after, u16::from_le_bytes([path[0], path[1]]) as usize) else { break };
        let Ok(path) = std::str::from_utf8(path) else { break };
        let Some((size, after)) = take(after, 4) else { break };
        let size = u32::from_le_bytes([size[0], size[1], size[2], size[3]]);
        let Some((len, after)) = take(after, 4) else { break };
        let Some((bytes, after)) = take(after, u32::from_le_bytes([len[0], len[1], len[2], len[3]]) as usize) else {
            break;
        };
        // Never a path leaving the folder.
        if !path.split('/').any(|part| part.is_empty() || part == "." || part == "..") && !path.contains(':') {
            out.push(Packed { path, size, bytes });
        }
        rest = after;
    }
    out
}

/// `n` bytes off the front of `bytes`, and the rest.
fn take(bytes: &[u8], n: usize) -> Option<(&[u8], &[u8])> {
    (bytes.len() >= n).then(|| bytes.split_at(n))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The app's own pack: every file unpacks to what `WESTPLAY_PERSONAGEM` (or the folder) had as it was built.
    #[test]
    fn every_file_packed_unpacks() {
        for file in files(PACK) {
            assert!(file.unpacked().is_some(), "{}", file.path);
        }
        assert!(env!("PEOPLE_MARK").ends_with(&format!("-{}", PACK.len())));
    }

    #[test]
    fn reads_the_packs_files_and_never_a_path_out_of_the_folder() {
        use std::io::Write;
        let deflate = |bytes: &[u8]| {
            let mut encoder = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::default());
            encoder.write_all(bytes).unwrap();
            encoder.finish().unwrap()
        };
        let mut pack = b"WPP2".to_vec();
        for (path, bytes) in [("model/a.pmd", &b"abc"[..]), ("../x", b"no"), ("automat/b.mat", b"")] {
            pack.extend_from_slice(&(path.len() as u16).to_le_bytes());
            pack.extend_from_slice(path.as_bytes());
            pack.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
            let packed = deflate(bytes);
            pack.extend_from_slice(&(packed.len() as u32).to_le_bytes());
            pack.extend_from_slice(&packed);
        }
        let read: Vec<_> = files(&pack).iter().map(|file| (file.path, file.unpacked().unwrap())).collect();
        assert_eq!(read, vec![("model/a.pmd", b"abc".to_vec()), ("automat/b.mat", Vec::new())]);
        assert!(Packed { path: "a", size: 4, bytes: &deflate(b"abc") }.unpacked().is_none());
        assert!(files(b"WPP2").is_empty() && files(b"WPPKold").is_empty());
        assert!(files(b"").is_empty());
        // Cut short: what came whole before it.
        let whole = 4 + 2 + "model/a.pmd".len() + 8 + deflate(b"abc").len();
        assert_eq!(files(&pack[..whole + 5]).len(), 1);
    }
}
