use std::io::Write;
use std::path::{Path, PathBuf};

fn main() {
    pack_people();
}

/// The Modo Personagem's people (models, animations, materials), packed into the app so a fresh PC has them on the
/// first start (owner 2026-11-07: "format the PC, run the program, and it's all there"). Read at build time from
/// `WESTPLAY_PERSONAGEM`, or else the folder the app reads them from (`%LOCALAPPDATA%\WestPlay\personagem`). They're
/// never in the repository (their animations are Mixamo's: `docs/personagem/PERSONAGEM_PROPRIO.md`), only in the
/// owner's private builds. None there: an empty pack, and the app works without people, as before.
///
/// The pack: `WPP2`, then each file as its path's length (u16), its path (`/`-separated, UTF-8), its length (u32), its
/// length deflated (u32) and its bytes deflated, all little-endian (`src/people.rs` reads it). Deflated, and its mark
/// worked out here (`PEOPLE_MARK`): the 480 MB as they were made the app that big, and reading them all at each start
/// kept them in memory (owner 2026-12-24).
fn pack_people() {
    println!("cargo:rerun-if-env-changed=WESTPLAY_PERSONAGEM");
    let source = std::env::var_os("WESTPLAY_PERSONAGEM").map(PathBuf::from).or_else(|| {
        std::env::var_os("LOCALAPPDATA").map(|dir| PathBuf::from(dir).join("WestPlay").join("personagem"))
    });
    let mut files = Vec::new();
    if let Some(source) = source.as_deref().filter(|dir| dir.is_dir()) {
        println!("cargo:rerun-if-changed={}", source.display());
        gather(source, source, &mut files);
    }
    files.sort();
    let mut pack = b"WPP2".to_vec();
    for ((path, bytes), packed) in files.iter().zip(deflated(&files)) {
        pack.extend_from_slice(&u16::try_from(path.len()).expect("a short path").to_le_bytes());
        pack.extend_from_slice(path.as_bytes());
        pack.extend_from_slice(&u32::try_from(bytes.len()).expect("a file under 4 GB").to_le_bytes());
        pack.extend_from_slice(&u32::try_from(packed.len()).expect("a file under 4 GB").to_le_bytes());
        pack.extend_from_slice(&packed);
    }
    // What tells one pack from another (FNV-1a, with its size).
    let hash = pack
        .iter()
        .fold(0xcbf2_9ce4_8422_2325_u64, |hash, &byte| (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3));
    println!("cargo:rustc-env=PEOPLE_MARK={hash:016x}-{}", pack.len());
    if files.is_empty() {
        println!("cargo:warning=no Modo Personagem people packed (none in {source:?})");
    }
    let out = PathBuf::from(std::env::var_os("OUT_DIR").expect("OUT_DIR")).join("people.pack");
    std::fs::write(out, pack).expect("writing the people's pack");
}

/// Each of `files` deflated, in their order, on half the PC's cores.
fn deflated(files: &[(String, Vec<u8>)]) -> Vec<Vec<u8>> {
    let next = std::sync::atomic::AtomicUsize::new(0);
    let done = std::sync::Mutex::new(vec![Vec::new(); files.len()]);
    let threads = std::thread::available_parallelism().map_or(1, |n| (n.get() / 2).max(1));
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                while let Some((at, (_, bytes))) =
                    Some(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)).and_then(|at| Some((at, files.get(at)?)))
                {
                    let mut encoder = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::default());
                    encoder.write_all(bytes).expect("deflating to memory");
                    let packed = encoder.finish().expect("deflating to memory");
                    done.lock().expect("no thread panicked")[at] = packed;
                }
            });
        }
    });
    done.into_inner().expect("no thread panicked")
}

/// Every file under `at`, by its path from `root`.
fn gather(root: &Path, at: &Path, out: &mut Vec<(String, Vec<u8>)>) {
    for entry in std::fs::read_dir(at).expect("reading the people's folder").flatten() {
        let path = entry.path();
        if path.is_dir() {
            gather(root, &path, out);
        } else {
            let name = path.strip_prefix(root).expect("under the root").to_string_lossy().replace('\\', "/");
            out.push((name, std::fs::read(&path).expect("reading a person's file")));
        }
    }
}
