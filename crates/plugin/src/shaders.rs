//! The plugin's compiled shaders, kept between games (owner 2026-12-01: the game hitched a moment after the mods
//! notice's OK and again on Drive, entering the cab).
//!
//! Each of the plugin's drawings (the screen, the phone, the HUDs, the dirt, the brake smoke, the mirrors…) builds
//! its shaders from HLSL with `D3DCompile` the first time it draws, on the game's own render thread: a compile takes
//! tens to hundreds of milliseconds, and a frame waits for it. Now a shader compiled once is kept, as bytecode, in
//! `Documents\WestPlay\shaders` (named by a hash of its source, entry point and target, so a changed shader is a
//! new file), and read back into memory by a thread of its own as soon as the plugin loads: by the time a drawing
//! asks for it, it is handed over from memory, with no compile and no disk on the game's thread. Only a shader
//! that has never been compiled on this PC (the first game, or one changed in an update) is compiled where asked.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};

use windows::Win32::Graphics::Direct3D::Fxc::D3DCreateBlob;
use windows::Win32::Graphics::Direct3D::ID3DBlob;
use windows::core::PCSTR;

use crate::log;

type Kept = HashMap<u64, Arc<Vec<u8>>>;

fn kept() -> &'static Mutex<Kept> {
    static KEPT: OnceLock<Mutex<Kept>> = OnceLock::new();
    KEPT.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Whether the thread reading the folder at load is done (until then, a shader not in memory may still be on its
/// way: it is read from its file here instead of compiled).
static WARM: OnceLock<()> = OnceLock::new();

fn folder() -> PathBuf {
    log::documents_dir().join("WestPlay").join("shaders")
}

fn file_of(key: u64) -> PathBuf {
    folder().join(format!("{key:016x}.cso"))
}

/// Reads every kept shader into memory, on a thread of its own (called once, as the plugin loads).
pub fn warm_up() {
    let _ = std::thread::Builder::new().name("westplay-shaders".into()).spawn(|| {
        let mut read = 0usize;
        if let Ok(entries) = std::fs::read_dir(folder()) {
            for entry in entries.flatten() {
                let path = entry.path();
                let Some(key) = path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .filter(|_| path.extension().is_some_and(|e| e == "cso"))
                    .and_then(|s| u64::from_str_radix(s, 16).ok())
                else {
                    continue;
                };
                if let Ok(bytes) = std::fs::read(&path)
                    && !bytes.is_empty()
                {
                    kept().lock().unwrap_or_else(|e| e.into_inner()).entry(key).or_insert_with(|| Arc::new(bytes));
                    read += 1;
                }
            }
        }
        let _ = WARM.set(());
        log!("shaders: {read} kept shaders read ahead of the game's frames");
    });
}

/// FNV-1a over the shader's source, entry point and target.
fn key(source: &[u8], entry: PCSTR, target: PCSTR) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut add = |bytes: &[u8]| {
        for &b in bytes {
            hash ^= u64::from(b);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
        hash ^= 0xff;
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    };
    add(source);
    // SAFETY: entry points and targets are static, NUL-terminated C strings.
    unsafe {
        add(entry.as_bytes());
        add(target.as_bytes());
    }
    hash
}

fn blob_from(bytes: &[u8]) -> Option<ID3DBlob> {
    // SAFETY: a new blob of the size asked, filled from a slice of the same size.
    unsafe {
        let blob = D3DCreateBlob(bytes.len()).ok()?;
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), blob.GetBufferPointer().cast::<u8>(), bytes.len());
        Some(blob)
    }
}

/// The shader compiled before, if it was: from memory, or (while the folder is still being read) from its file.
pub fn cached(source: &[u8], entry: PCSTR, target: PCSTR) -> Option<ID3DBlob> {
    let key = key(source, entry, target);
    let found = kept().lock().unwrap_or_else(|e| e.into_inner()).get(&key).cloned();
    if let Some(bytes) = found {
        return blob_from(&bytes);
    }
    if WARM.get().is_none()
        && let Ok(bytes) = std::fs::read(file_of(key))
        && !bytes.is_empty()
    {
        let blob = blob_from(&bytes);
        kept().lock().unwrap_or_else(|e| e.into_inner()).insert(key, Arc::new(bytes));
        return blob;
    }
    None
}

/// Keeps a shader just compiled: in memory now, and in its file (written on another thread) for the next game.
pub fn keep(source: &[u8], entry: PCSTR, target: PCSTR, blob: &ID3DBlob) {
    let key = key(source, entry, target);
    // SAFETY: the blob's buffer is its own, alive and of its size while the blob is.
    let bytes =
        unsafe { std::slice::from_raw_parts(blob.GetBufferPointer().cast::<u8>(), blob.GetBufferSize()) }.to_vec();
    let bytes = Arc::new(bytes);
    kept().lock().unwrap_or_else(|e| e.into_inner()).insert(key, bytes.clone());
    let _ = std::thread::Builder::new().name("westplay-shader-keep".into()).spawn(move || {
        let _ = std::fs::create_dir_all(folder());
        let path = file_of(key);
        let temp = path.with_extension("tmp");
        if std::fs::write(&temp, bytes.as_slice()).is_ok() {
            let _ = std::fs::rename(&temp, &path);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::core::s;

    #[test]
    fn a_shader_is_named_by_its_source_entry_and_target() {
        let a = key(b"float4 PS() : SV_Target { return 1; }", s!("PS"), s!("ps_5_0"));
        assert_eq!(a, key(b"float4 PS() : SV_Target { return 1; }", s!("PS"), s!("ps_5_0")));
        assert_ne!(a, key(b"float4 PS() : SV_Target { return 0; }", s!("PS"), s!("ps_5_0")));
        assert_ne!(a, key(b"float4 PS() : SV_Target { return 1; }", s!("PS"), s!("ps_4_0")));
        // Entry and target don't run into each other.
        assert_ne!(key(b"x", s!("ab"), s!("c")), key(b"x", s!("a"), s!("bc")));
    }
}
