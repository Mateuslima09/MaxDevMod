//! Live truck cab window position reader (`0.0` = closed .. `1.0` = fully open, left & right windows)
//! for realistic open-window exterior acoustics in Modo Personagem & exterior cameras.
//!
//! How it works:
//! - Every frame while driving or walking in Modo Personagem, Prism3D calls `game_actor::update_cab_animations(actor, dt)`
//!   (`0x1405E2600` in ETS2 / `0x1405E3340` in ATS), which feeds the actor's live `left_window` (`+0x45C`) and
//!   `right_window` (`+0x444`) floats into interior animation channels `0x2F` and `0x30`.
//! - We locate the function and both field offsets dynamically from the unique channel-update sequence
//!   (`movss xmm2, [rdi + off_left]; mov edx, 2Fh; mov rcx, [rdi + 20h]; call ...; movss xmm2, [rdi + off_right]; mov edx, 30h`)
//!   so no hardcoded RVA or struct offset is required across game updates.
//! - On each frame, the detour calls the original function, reads `(left, right)` from `actor`, and publishes them
//!   atomically to [`westplay_shared::PluginBlock::windows_open`].

use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};

use windows::Win32::System::LibraryLoader::GetModuleHandleW;

use crate::navigation::Image;
use crate::{bridge, hooks, log};

type UpdateCabAnimsFn = unsafe extern "system" fn(*mut c_void, f32);

static ORIGINAL: AtomicUsize = AtomicUsize::new(0);
static LIVE_HOOKED: AtomicBool = AtomicBool::new(false);
static OFF_LEFT: AtomicUsize = AtomicUsize::new(0);
static OFF_RIGHT: AtomicUsize = AtomicUsize::new(0);
static LAST_PACKED: AtomicU32 = AtomicU32::new(0);
static LAST_LOGGED_BUCKET: AtomicU32 = AtomicU32::new(u32::MAX);

/// Detour for `game_actor::update_cab_animations(actor, dt)`: reads live left/right window openness every frame.
unsafe extern "system" fn update_cab_anims_detour(actor: *mut c_void, dt: f32) {
    // SAFETY: trampoline produced by MinHook with identical signature.
    let orig: UpdateCabAnimsFn = unsafe { std::mem::transmute(ORIGINAL.load(Ordering::Acquire)) };
    // SAFETY: forwarding the game's own arguments verbatim.
    unsafe { orig(actor, dt) };

    if actor.is_null() {
        return;
    }
    let off_l = OFF_LEFT.load(Ordering::Acquire);
    let off_r = OFF_RIGHT.load(Ordering::Acquire);
    if off_l == 0 || off_r == 0 {
        return;
    }

    let _ = std::panic::catch_unwind(|| {
        // SAFETY: `actor` is the live `game_actor` passed by the game; `off_l`/`off_r` were extracted from the
        // game's own `movss xmm2, [rdi + disp32]` instructions inside this exact function.
        let (left, right) = unsafe {
            let base = actor as *const u8;
            let l = (base.add(off_l) as *const f32).read_unaligned();
            let r = (base.add(off_r) as *const f32).read_unaligned();
            (l, r)
        };
        if !left.is_finite()
            || !right.is_finite()
            || !(-0.05..=1.05).contains(&left)
            || !(-0.05..=1.05).contains(&right)
        {
            return;
        }
        let packed = westplay_shared::pack_windows_open(left, right);
        if packed != LAST_PACKED.swap(packed, Ordering::AcqRel) {
            if let Some(b) = bridge::get() {
                b.plugin.windows_open.store(packed, Ordering::Release);
            }
            let bucket =
                ((left.clamp(0.0, 1.0) * 4.0).round() as u32) << 8 | ((right.clamp(0.0, 1.0) * 4.0).round() as u32);
            if bucket != LAST_LOGGED_BUCKET.swap(bucket, Ordering::AcqRel) {
                log!(
                    "cab_windows: left={:.0}% right={:.0}%",
                    left.clamp(0.0, 1.0) * 100.0,
                    right.clamp(0.0, 1.0) * 100.0
                );
            }
        }
    });
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Located {
    fn_addr: usize,
    off_left: usize,
    off_right: usize,
}

/// Scans a mapped `.text` slice for `game_actor::update_cab_animations` and its `left_window` / `right_window` offsets.
fn scan_bytes(base_va: usize, text: &[u8]) -> Option<Located> {
    // Unique signature inside `game_actor::update_cab_animations`:
    //   movss xmm2, [rdi + off_left]   ; f3 0f 10 97 <u32>
    //   mov edx, 2Fh                   ; ba 2f 00 00 00
    //   mov rcx, [rdi + 20h]           ; 48 8b 4f 20
    //   call set_channel               ; e8 <i32>
    //   movss xmm2, [rdi + off_right]  ; f3 0f 10 97 <u32>
    //   mov edx, 30h                   ; ba 30 00 00 00
    const ANCHOR: &[u8] = &[0xBA, 0x2F, 0x00, 0x00, 0x00, 0x48, 0x8B, 0x4F, 0x20, 0xE8];
    const PROLOGUE: &[u8] = &[0x48, 0x8B, 0xC4, 0x48, 0x89, 0x58, 0x18];

    let mut found = None;
    let mut pos = 0usize;
    while pos + ANCHOR.len() + 18 <= text.len() {
        let Some(rel) = text[pos..].windows(ANCHOR.len()).position(|w| w == ANCHOR) else {
            break;
        };
        let hit = pos + rel;
        pos = hit + 1;
        if hit < 8 || hit + 27 > text.len() {
            continue;
        }
        // Check preceding `f3 0f 10 97 <off_left>` and following `f3 0f 10 97 <off_right> ba 30 00 00 00`.
        if &text[hit - 8..hit - 4] != &[0xF3, 0x0F, 0x10, 0x97] {
            continue;
        }
        let after = hit + 14; // right after `e8 <i32>`
        if &text[after..after + 4] != &[0xF3, 0x0F, 0x10, 0x97] {
            continue;
        }
        if &text[after + 8..after + 13] != &[0xBA, 0x30, 0x00, 0x00, 0x00] {
            continue;
        }
        let off_left = u32::from_le_bytes(text[hit - 4..hit].try_into().ok()?) as usize;
        let off_right = u32::from_le_bytes(text[after + 4..after + 8].try_into().ok()?) as usize;
        if !(0x100..=0x2000).contains(&off_left) || !(0x100..=0x2000).contains(&off_right) || off_left == off_right {
            continue;
        }
        // Walk backward up to 0x2000 bytes to find the function prologue preceded by `cc cc` alignment padding.
        let search_start = hit.saturating_sub(0x2000);
        let mut fn_off = None;
        for i in (search_start..hit.saturating_sub(PROLOGUE.len())).rev() {
            if &text[i..i + PROLOGUE.len()] == PROLOGUE && i >= 2 && text[i - 1] == 0xCC && text[i - 2] == 0xCC {
                fn_off = Some(i);
                break;
            }
        }
        let Some(fn_off) = fn_off else {
            continue;
        };
        if found.is_some() {
            return None; // must be unique
        }
        found = Some(Located { fn_addr: base_va + fn_off, off_left, off_right });
    }
    found
}

fn locate_in_image(image: &Image) -> Option<Located> {
    const ANCHOR: &[Option<u8>] = &[
        Some(0xBA),
        Some(0x2F),
        Some(0x00),
        Some(0x00),
        Some(0x00),
        Some(0x48),
        Some(0x8B),
        Some(0x4F),
        Some(0x20),
        Some(0xE8),
    ];
    let mut found = None;
    for hit in image.all_masked(ANCHOR) {
        let start = hit.saturating_sub(0x2000);
        if !image.in_code(start) || !image.in_code(hit + 27) {
            continue;
        }
        // SAFETY: `start..hit+27` lies inside the mapped `.text` section of the live game executable.
        let win = unsafe { std::slice::from_raw_parts(start as *const u8, (hit + 27) - start) };
        if let Some(loc) = scan_bytes(start, win) {
            if found.is_some() {
                return None; // must be unique
            }
            found = Some(loc);
        }
    }
    found
}

/// Installs the live cab window hook during `scs_telemetry_init` (enabled by `hooks::enable_all`).
///
/// # Safety
/// Called on the game's main thread during plugin initialization.
pub unsafe fn install() {
    LIVE_HOOKED.store(false, Ordering::Release);
    LAST_PACKED.store(0, Ordering::Release);
    LAST_LOGGED_BUCKET.store(u32::MAX, Ordering::Release);
    OFF_LEFT.store(0, Ordering::Release);
    OFF_RIGHT.store(0, Ordering::Release);

    // SAFETY: main game executable mapped for the lifetime of the process.
    let located = unsafe {
        let Ok(module) = GetModuleHandleW(None) else {
            return;
        };
        let base = module.0 as usize;
        let Some(image) = Image::of(base) else {
            return;
        };
        locate_in_image(&image).map(|loc| (base, loc))
    };

    let Some((base, loc)) = located else {
        log!("cab_windows: update_cab_animations not found in this game build (window acoustics disabled)");
        return;
    };

    OFF_LEFT.store(loc.off_left, Ordering::Release);
    OFF_RIGHT.store(loc.off_right, Ordering::Release);

    // SAFETY: verified function prologue inside `.text` matching `(actor: *mut c_void, dt: f32)`.
    match unsafe { hooks::hook(loc.fn_addr, update_cab_anims_detour as *mut c_void, &ORIGINAL, "cab_windows") } {
        Ok(()) => {
            LIVE_HOOKED.store(true, Ordering::Release);
            log!(
                "cab_windows: live window hook ready at +{:#x} (left=+{:#x}, right=+{:#x})",
                loc.fn_addr.saturating_sub(base),
                loc.off_left,
                loc.off_right
            );
        }
        Err(e) => {
            log!("cab_windows: hook failed: {e}");
        }
    }
}

pub fn shutdown() {
    LIVE_HOOKED.store(false, Ordering::Release);
    LAST_PACKED.store(0, Ordering::Release);
    if let Some(b) = bridge::get() {
        b.plugin.windows_open.store(0, Ordering::Release);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scans_ets2_and_ats_window_update_sequence() {
        let mut buf = vec![0x90u8; 0x200];
        // Padding + prologue at offset 0x20
        buf[0x1E] = 0xCC;
        buf[0x1F] = 0xCC;
        buf[0x20..0x27].copy_from_slice(&[0x48, 0x8B, 0xC4, 0x48, 0x89, 0x58, 0x18]);
        // Window channel updates at offset 0x100
        let seq: &[u8] = &[
            0xF3, 0x0F, 0x10, 0x97, 0x5C, 0x04, 0x00, 0x00, // movss xmm2, [rdi+0x45c]
            0xBA, 0x2F, 0x00, 0x00, 0x00, // mov edx, 2Fh
            0x48, 0x8B, 0x4F, 0x20, // mov rcx, [rdi+20h]
            0xE8, 0x0F, 0x1F, 0xF6, 0xFF, // call set_channel
            0xF3, 0x0F, 0x10, 0x97, 0x44, 0x04, 0x00, 0x00, // movss xmm2, [rdi+0x444]
            0xBA, 0x30, 0x00, 0x00, 0x00, // mov edx, 30h
            0x48, 0x8B, 0x4F, 0x20, // mov rcx, [rdi+20h]
        ];
        buf[0x100..0x100 + seq.len()].copy_from_slice(seq);

        let loc = scan_bytes(0x14000_0000, &buf).expect("should locate window updater");
        assert_eq!(loc.fn_addr, 0x14000_0020);
        assert_eq!(loc.off_left, 0x45C);
        assert_eq!(loc.off_right, 0x444);

        let packed = westplay_shared::pack_windows_open(0.65, 0.20);
        let (l, r) = westplay_shared::unpack_windows_open(packed).expect("valid");
        assert!((l - 0.65).abs() < 0.002);
        assert!((r - 0.20).abs() < 0.002);
    }
}
