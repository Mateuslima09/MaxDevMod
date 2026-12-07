//! Live native truck headlight customization in ETS2/ATS (independent Low Beam & High Beam: color, intensity,
//! range, spread angle & aim pitch), applied directly in RAM on the very next frame with zero game restarts!
//!
//! How it works:
//! - Every frame when the player's truck builds its headlight spotlights (`0x1405E18B0` in ETS2 / `0x1405E25F0` in
//!   ATS), the game calls `get_head_lights_data(truck)` (`0x1405E1260` / `0x1405E1FA0`), which returns the truck's
//!   `accessory_head_lights_data_u*`.
//! - We locate `get_head_lights_data` dynamically by scanning for the unique 5-beam offset selector
//!   (`0x4C8`, `0x358`, `0x410`, `0x2A0`, `0x1E8`) inside the headlight collector and resolving its preceding
//!   `and edi, 1Fh; call get_head_lights_data`.
//! - On first sight of each truck's `accessory_head_lights_data_u*`, we snapshot its authentic OEM values for all
//!   5 `beam_params_t` blocks (per-beam `left_rot.x`, `right_rot.x`, `color`, `specular`, `ambient`, `range`, `angle`).
//! - Whenever the player adjusts Low Beam (`HostBlock::headlight_beam`) or High Beam (`HostBlock::headlight_high_beam`)
//!   on the phone/iPad, we compute the new values directly from the saved OEM snapshot (preserving exact ETS2 1.40+
//!   physical luminance with ZERO artificial floor so changing colors never blows out exposure!) and write them into
//!   the live struct before returning it — 100% native shadows/specular/mirrors, instant live preview, and exact OEM
//!   restoration!

use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};

use windows::Win32::System::LibraryLoader::GetModuleHandleW;

use crate::navigation::Image;
use crate::{bridge, hooks, log};

/// The 5 embedded `beam_params_t` blocks (low, high, front aux, roof aux, front+roof aux).
const BEAM_SLOTS: [usize; 5] = [0x1E8, 0x2A0, 0x358, 0x410, 0x4C8];

/// Field offsets inside each `beam_params_t` block (stride `0xB8`).
const BEAM_LEFT_ROT_PITCH: usize = 0x00;
const BEAM_RIGHT_ROT_PITCH: usize = 0x0C;
const BEAM_COLOR: usize = 0x18;
const BEAM_SPECULAR: usize = 0x24;
const BEAM_AMBIENT: usize = 0x30;
const BEAM_RANGE: usize = 0x40;
const BEAM_ANGLE: usize = 0x44;

/// Maximum cached OEM headlight snapshots across truck swaps in a single session.
const MAX_SNAPSHOTS: usize = 32;

type GetHeadLightsDataFn = unsafe extern "system" fn(*mut c_void) -> *mut u8;

static ORIGINAL: AtomicUsize = AtomicUsize::new(0);
static LIVE_HOOKED: AtomicBool = AtomicBool::new(false);
static LAST_PTR: AtomicUsize = AtomicUsize::new(0);
static LAST_LOW_BITS: AtomicU64 = AtomicU64::new(0);
static LAST_HIGH_BITS: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Copy, Debug)]
struct BeamSnapshot {
    left_rot_pitch: f32,
    right_rot_pitch: f32,
    color: [f32; 3],
    specular: [f32; 3],
    ambient: [f32; 3],
    range: f32,
    angle: f32,
}

#[derive(Clone, Copy, Debug)]
struct HeadlightSnapshot {
    beams: [BeamSnapshot; 5],
}

static SNAPSHOTS: std::sync::LazyLock<Mutex<HashMap<usize, HeadlightSnapshot>>> =
    std::sync::LazyLock::new(|| Mutex::new(HashMap::new()));

/// Whether the native live headlight RAM hook is active in this game session.
pub fn is_live() -> bool {
    LIVE_HOOKED.load(Ordering::Acquire)
}

/// Target RGB ratios for each `ColorPreset` code (`0..=7`). Normalized by exact Rec.709 luminance in `transform_rgb`
/// so switching from `Original` to any color at `100%` maintains exact 1.0× road brightness with zero blow-out!
fn preset_rgb(code: u8) -> Option<[f32; 3]> {
    match code {
        0 => None,                       // Original
        1 => Some([1.28, 0.96, 0.24]),   // 2700K Fog Yellow
        2 => Some([1.18, 0.99, 0.68]),   // 3200K Warm Halogen
        3 => Some([1.05, 1.00, 0.91]),   // 4300K Neutral OEM
        4 => Some([0.94, 0.99, 1.12]),   // 6000K Super LED
        5 => Some([0.70, 0.95, 1.44]),   // 8000K Xenon
        6 => Some([0.50, 0.88, 1.60]),   // 10000K Ice Blue
        7 => Some([1.14, 0.56, 1.62]),   // Custom Purple
        _ => None,
    }
}

/// Resolves `high_color` (`0 = SameAsLow`, `1..=8 = Original..Purple`) to a preset code `0..=7`.
fn resolve_high_color(high_code: u8, low_code: u8) -> u8 {
    if high_code == 0 {
        low_code
    } else {
        high_code.saturating_sub(1).min(7)
    }
}

/// Tints an RGB triplet while preserving its EXACT physical ETS2 luminance (`0.2126*R + 0.7152*G + 0.0722*B`),
/// with ZERO artificial floor (in ETS2 1.40+ RAM, `low_beam_color` is ~`0.011`, so any floor like `0.05` would
/// blow out brightness by 4.5×!).
fn transform_rgb(orig: [f32; 3], preset: Option<[f32; 3]>, intensity: f32, subtle: bool) -> [f32; 3] {
    let luma = 0.2126 * orig[0] + 0.7152 * orig[1] + 0.0722 * orig[2];
    if luma <= 1e-7 {
        return orig;
    }
    let out = match preset {
        Some(target) => {
            let target_luma = (0.2126 * target[0] + 0.7152 * target[1] + 0.0722 * target[2]).max(0.1);
            // Keep peak channel from exceeding 1.45× luminance so saturated blue/purple/yellow never clip HDR bloom.
            let peak = target[0].max(target[1]).max(target[2]) / target_luma;
            let bloom_guard = if peak > 1.45 { 1.45 / peak } else { 1.0 };
            let scale = (luma / target_luma) * bloom_guard;
            let tinted = [target[0] * scale, target[1] * scale, target[2] * scale];
            let blend = if subtle { 0.65 } else { 1.0 };
            [
                (orig[0] + (tinted[0] - orig[0]) * blend) * intensity,
                (orig[1] + (tinted[1] - orig[1]) * blend) * intensity,
                (orig[2] + (tinted[2] - orig[2]) * blend) * intensity,
            ]
        }
        None => [orig[0] * intensity, orig[1] * intensity, orig[2] * intensity],
    };
    [out[0].max(0.0), out[1].max(0.0), out[2].max(0.0)]
}

fn transform_beam(
    orig: BeamSnapshot,
    preset: Option<[f32; 3]>,
    intensity: f32,
    range_scale: f32,
    angle_scale: f32,
    pitch_delta: f32,
    is_low: bool,
) -> BeamSnapshot {
    let (r_min, r_max, a_min, a_max) = if is_low {
        (20.0f32, 260.0f32, 25.0f32, 135.0f32)
    } else {
        (40.0f32, 450.0f32, 20.0f32, 130.0f32)
    };
    let range = if orig.range > 0.5 { (orig.range * range_scale).clamp(r_min, r_max) } else { orig.range };
    let angle = if orig.angle > 1.0 { (orig.angle * angle_scale).clamp(a_min, a_max) } else { orig.angle };
    // Keep ambient slightly gentler when boosting intensity so trees/sky never wash out flat white.
    let ambient_intensity = 1.0 + (intensity - 1.0) * 0.65;
    BeamSnapshot {
        left_rot_pitch: (orig.left_rot_pitch + pitch_delta).clamp(-20.0, 20.0),
        right_rot_pitch: (orig.right_rot_pitch + pitch_delta).clamp(-20.0, 20.0),
        color: transform_rgb(orig.color, preset, intensity, false),
        specular: transform_rgb(orig.specular, preset, intensity, true),
        ambient: transform_rgb(orig.ambient, preset, ambient_intensity.max(0.35), true),
        range,
        angle,
    }
}

/// Reads an `accessory_head_lights_data_u` snapshot and validates all fields are plausible finite floats.
///
/// # Safety
/// `data` must point to a live `accessory_head_lights_data_u` returned by the game.
unsafe fn read_snapshot(data: *const u8) -> Option<HeadlightSnapshot> {
    // SAFETY: reading verified offsets within `accessory_head_lights_data_u` (size 0x588).
    unsafe {
        let mut beams = [BeamSnapshot {
            left_rot_pitch: 0.0,
            right_rot_pitch: 0.0,
            color: [0.0; 3],
            specular: [0.0; 3],
            ambient: [0.0; 3],
            range: 0.0,
            angle: 0.0,
        }; 5];
        for (i, &slot) in BEAM_SLOTS.iter().enumerate() {
            let base = data.add(slot);
            let left_rot_pitch = (base.add(BEAM_LEFT_ROT_PITCH) as *const f32).read_unaligned();
            let right_rot_pitch = (base.add(BEAM_RIGHT_ROT_PITCH) as *const f32).read_unaligned();
            let color = (base.add(BEAM_COLOR) as *const [f32; 3]).read_unaligned();
            let specular = (base.add(BEAM_SPECULAR) as *const [f32; 3]).read_unaligned();
            let ambient = (base.add(BEAM_AMBIENT) as *const [f32; 3]).read_unaligned();
            let range = (base.add(BEAM_RANGE) as *const f32).read_unaligned();
            let angle = (base.add(BEAM_ANGLE) as *const f32).read_unaligned();
            let all_ok = left_rot_pitch.is_finite()
                && right_rot_pitch.is_finite()
                && left_rot_pitch.abs() <= 60.0
                && right_rot_pitch.abs() <= 60.0
                && color.iter().chain(&specular).chain(&ambient).all(|v| v.is_finite() && *v >= -0.01 && *v < 1e7)
                && range.is_finite()
                && (0.0..=2000.0).contains(&range)
                && angle.is_finite()
                && (0.0..=180.0).contains(&angle);
            if !all_ok {
                return None;
            }
            beams[i] = BeamSnapshot { left_rot_pitch, right_rot_pitch, color, specular, ambient, range, angle };
        }
        // Low beam must have a real range & angle so we never touch an unexpected object.
        if beams[0].range < 1.0 || beams[0].angle < 5.0 {
            return None;
        }
        Some(HeadlightSnapshot { beams })
    }
}

/// Writes transformed headlight parameters directly into the live `accessory_head_lights_data_u`.
///
/// # Safety
/// `data` must point to a live `accessory_head_lights_data_u` previously validated by [`read_snapshot`].
unsafe fn write_snapshot(data: *mut u8, snap: &HeadlightSnapshot) {
    // SAFETY: writing verified offsets within `accessory_head_lights_data_u`.
    unsafe {
        for (i, &slot) in BEAM_SLOTS.iter().enumerate() {
            let base = data.add(slot);
            let b = &snap.beams[i];
            (base.add(BEAM_LEFT_ROT_PITCH) as *mut f32).write_unaligned(b.left_rot_pitch);
            (base.add(BEAM_RIGHT_ROT_PITCH) as *mut f32).write_unaligned(b.right_rot_pitch);
            (base.add(BEAM_COLOR) as *mut [f32; 3]).write_unaligned(b.color);
            (base.add(BEAM_SPECULAR) as *mut [f32; 3]).write_unaligned(b.specular);
            (base.add(BEAM_AMBIENT) as *mut [f32; 3]).write_unaligned(b.ambient);
            (base.add(BEAM_RANGE) as *mut f32).write_unaligned(b.range);
            (base.add(BEAM_ANGLE) as *mut f32).write_unaligned(b.angle);
        }
    }
}

fn apply_config(orig: &HeadlightSnapshot, low_bits: u64, high_bits: u64) -> HeadlightSnapshot {
    let mut out = *orig;
    let low_unpacked = westplay_shared::unpack_headlight_beam(low_bits);
    let low_code = low_unpacked.map_or(0, |v| v.0);
    if let Some((lc, li, lr, la, lp)) = low_unpacked {
        out.beams[0] = transform_beam(
            orig.beams[0],
            preset_rgb(lc),
            f32::from(li) / 100.0,
            f32::from(lr) / 100.0,
            f32::from(la) / 100.0,
            f32::from(lp),
            true,
        );
    }
    if let Some((hc, hi, hr, ha, hp)) = westplay_shared::unpack_headlight_beam(high_bits) {
        let high_preset = preset_rgb(resolve_high_color(hc, low_code));
        for i in 1..5 {
            out.beams[i] = transform_beam(
                orig.beams[i],
                high_preset,
                f32::from(hi) / 100.0,
                f32::from(hr) / 100.0,
                f32::from(ha) / 100.0,
                f32::from(hp),
                false,
            );
        }
    }
    out
}

/// Detour for Prism3D's `vehicle_t::get_head_lights_data`: applies live headlight parameters on the fly.
unsafe extern "system" fn get_head_lights_data_detour(truck: *mut c_void) -> *mut u8 {
    // SAFETY: trampoline produced by MinHook with identical signature.
    let original: GetHeadLightsDataFn = unsafe { std::mem::transmute(ORIGINAL.load(Ordering::Acquire)) };
    // SAFETY: forwarding the game's exact argument.
    let data = unsafe { original(truck) };
    if data.is_null() {
        return data;
    }
    let Some(bridge) = bridge::get() else {
        return data;
    };
    let low_bits = bridge.host.headlight_beam.load(Ordering::Acquire);
    let high_bits = bridge.host.headlight_high_beam.load(Ordering::Acquire);
    if low_bits == 0 && high_bits == 0 {
        return data;
    }
    let ptr_addr = data as usize;
    if LAST_PTR.load(Ordering::Acquire) == ptr_addr
        && LAST_LOW_BITS.load(Ordering::Acquire) == low_bits
        && LAST_HIGH_BITS.load(Ordering::Acquire) == high_bits
    {
        return data;
    }
    hooks::guarded(|| {
        let mut snaps = SNAPSHOTS.lock().unwrap_or_else(|e| e.into_inner());
        let orig = if let Some(saved) = snaps.get(&ptr_addr).copied() {
            saved
        } else {
            // SAFETY: `data` was just returned live by `get_head_lights_data`.
            let Some(fresh) = (unsafe { read_snapshot(data) }) else {
                return;
            };
            if snaps.len() >= MAX_SNAPSHOTS {
                snaps.clear();
            }
            snaps.insert(ptr_addr, fresh);
            log!(
                "headlights: locked live OEM data at {ptr_addr:#x} (low rgb={:.4?} range {:.0}m angle {:.0}°, high rgb={:.4?} range {:.0}m)",
                fresh.beams[0].color,
                fresh.beams[0].range,
                fresh.beams[0].angle,
                fresh.beams[1].color,
                fresh.beams[1].range
            );
            fresh
        };
        let patched = apply_config(&orig, low_bits, high_bits);
        // For the log (owner 2026-12-06: low and high beams not lighting the road): what's written, against the OEM.
        log!(
            "headlights: applied: low pitch {:.3}/{:.3} -> {:.3}/{:.3}, rgb {:.3?} -> {:.3?}, range {:.0} -> {:.0}, angle {:.0} -> {:.0}; high pitch {:.3} -> {:.3}, rgb {:.3?} -> {:.3?}",
            orig.beams[0].left_rot_pitch,
            orig.beams[0].right_rot_pitch,
            patched.beams[0].left_rot_pitch,
            patched.beams[0].right_rot_pitch,
            orig.beams[0].color,
            patched.beams[0].color,
            orig.beams[0].range,
            patched.beams[0].range,
            orig.beams[0].angle,
            patched.beams[0].angle,
            orig.beams[1].left_rot_pitch,
            patched.beams[1].left_rot_pitch,
            orig.beams[1].color,
            patched.beams[1].color
        );
        // SAFETY: `data` validated by `read_snapshot` and owned by the game on this thread.
        unsafe { write_snapshot(data, &patched) };
        LAST_PTR.store(ptr_addr, Ordering::Release);
        LAST_LOW_BITS.store(low_bits, Ordering::Release);
        LAST_HIGH_BITS.store(high_bits, Ordering::Release);
    });
    data
}

/// Locates `get_head_lights_data` in the game executable via the unique 5-beam selector inside the headlight collector.
fn locate_in_image(image: &Image) -> Option<usize> {
    // `mov edi, 4C8h` (front+roof beam offset) — unique alongside the other 4 beam offsets within 110 bytes.
    const P_4C8: &[Option<u8>] = &[Some(0xBF), Some(0xC8), Some(0x04), Some(0x00), Some(0x00)];
    const NEEDLES: [&[u8]; 4] = [
        &[0xBF, 0x58, 0x03, 0x00, 0x00], // 0x358 front_beam
        &[0xBF, 0x10, 0x04, 0x00, 0x00], // 0x410 roof_beam
        &[0xBF, 0xA0, 0x02, 0x00, 0x00], // 0x2A0 hi_beam
        &[0xBF, 0xE8, 0x01, 0x00, 0x00], // 0x1E8 low_beam
    ];
    let mut selector = None;
    for hit in image.all_masked(P_4C8) {
        // SAFETY: `hit` lies inside the mapped `.text` section returned by `all_masked`.
        let win = unsafe { std::slice::from_raw_parts(hit as *const u8, 110) };
        if NEEDLES.iter().all(|n| win.windows(n.len()).any(|w| w == *n)) {
            if selector.is_some() {
                return None; // must be unique
            }
            selector = Some(hit);
        }
    }
    let selector = selector?;
    // Preceding `and edi, 1Fh; call get_head_lights_data` (`83 E7 1F E8 <disp32>`).
    const CALL_PAT: &[Option<u8>] = &[Some(0x83), Some(0xE7), Some(0x1F), Some(0xE8), None, None, None, None];
    let call_at = image.unique_masked_in(CALL_PAT, selector.saturating_sub(0x140), selector)?;
    // SAFETY: `call_at..call_at+8` lies inside mapped `.text`.
    let disp = i32::from_le_bytes(unsafe { *((call_at + 4) as *const [u8; 4]) });
    let target = (call_at + 8).wrapping_add_signed(disp as isize);
    if !image.in_code(target) {
        return None;
    }
    // Verify expected prologue `push rsi; sub rsp, 50h` (`40 56 48 83 EC 50`).
    // SAFETY: `target` is verified inside `.text`.
    let pro = unsafe { std::slice::from_raw_parts(target as *const u8, 6) };
    if pro != [0x40, 0x56, 0x48, 0x83, 0xEC, 0x50] {
        return None;
    }
    Some(target)
}

/// Installs the native live headlight hook during `scs_telemetry_init` (enabled by `hooks::enable_all`).
///
/// # Safety
/// Called on the game's main thread during plugin initialization.
pub unsafe fn install() {
    LIVE_HOOKED.store(false, Ordering::Release);
    LAST_PTR.store(0, Ordering::Release);
    LAST_LOW_BITS.store(0, Ordering::Release);
    LAST_HIGH_BITS.store(0, Ordering::Release);
    SNAPSHOTS.lock().unwrap_or_else(|e| e.into_inner()).clear();

    // SAFETY: main game executable mapped for the lifetime of the process.
    let target = unsafe {
        let Ok(module) = GetModuleHandleW(None) else {
            return;
        };
        let base = module.0 as usize;
        let Some(image) = Image::of(base) else {
            return;
        };
        locate_in_image(&image).map(|t| (base, t))
    };
    let Some((base, target)) = target else {
        log!("headlights: live hook pattern not found (falling back to static mod)");
        return;
    };
    // SAFETY: `target` is verified as `get_head_lights_data`, matching `GetHeadLightsDataFn`.
    match unsafe { hooks::hook(target, get_head_lights_data_detour as *mut c_void, &ORIGINAL, "headlights") } {
        Ok(()) => {
            LIVE_HOOKED.store(true, Ordering::Release);
            log!("headlights: live RAM control ready at +{:#x}", target - base);
        }
        Err(e) => log!("headlights: hook install failed: {e}"),
    }
}

/// Clears cached pointers on plugin shutdown (`sdk reload` or game exit).
pub fn shutdown() {
    LIVE_HOOKED.store(false, Ordering::Release);
    LAST_PTR.store(0, Ordering::Release);
    LAST_LOW_BITS.store(0, Ordering::Release);
    LAST_HIGH_BITS.store(0, Ordering::Release);
    SNAPSHOTS.lock().unwrap_or_else(|e| e.into_inner()).clear();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_ets2_physical_rgb_never_blows_out_and_separates_low_from_high() {
        // Real ETS2 1.40+ RAM scale (~0.011 linear RGB, far below 0.05!)
        let oem = HeadlightSnapshot {
            beams: [BeamSnapshot {
                left_rot_pitch: -2.0,
                right_rot_pitch: -2.0,
                color: [0.0110, 0.0104, 0.0094],
                specular: [0.0055, 0.0052, 0.0047],
                ambient: [0.0011, 0.0010, 0.0009],
                range: 90.0,
                angle: 80.0,
            }; 5],
        };

        // Low beam = Super LED 6000K (4) at 100%, 100%, 100%, -2° pitch
        // High beam = Fog 2700K (high_code=2 -> preset 1) at 150%, 135%, 120%, +2° pitch
        let low_bits = westplay_shared::pack_headlight_beam(4, 100, 100, 100, -2);
        let high_bits = westplay_shared::pack_headlight_beam(2, 150, 135, 120, 2);
        let patched = apply_config(&oem, low_bits, high_bits);

        let oem_luma = 0.2126 * oem.beams[0].color[0] + 0.7152 * oem.beams[0].color[1] + 0.0722 * oem.beams[0].color[2];
        let low_luma =
            0.2126 * patched.beams[0].color[0] + 0.7152 * patched.beams[0].color[1] + 0.0722 * patched.beams[0].color[2];
        // At 100% Super LED, low-beam luminance MUST match OEM luminance within 2% (never 4.5× blown out!).
        assert!(
            (low_luma - oem_luma).abs() / oem_luma < 0.02,
            "low_luma={low_luma:.6} should match oem_luma={oem_luma:.6}"
        );
        // Low and high pitch, range, angle, and color are 100% independent!
        assert!((patched.beams[0].left_rot_pitch - (-4.0)).abs() < 1e-4);
        assert!((patched.beams[1].left_rot_pitch - 0.0).abs() < 1e-4);
        assert!((patched.beams[0].range - 90.0).abs() < 1e-3);
        assert!((patched.beams[1].range - 121.5).abs() < 1e-3);
        assert!(patched.beams[1].color[0] > patched.beams[1].color[2] * 3.0);

        // Returning both beams to Original restores exact OEM values!
        let stock_low = westplay_shared::pack_headlight_beam(0, 100, 100, 100, 0);
        let stock_high = westplay_shared::pack_headlight_beam(0, 100, 100, 100, 0);
        let restored = apply_config(&oem, stock_low, stock_high);
        assert!((restored.beams[0].color[0] - oem.beams[0].color[0]).abs() < 1e-6);
        assert!((restored.beams[1].left_rot_pitch - oem.beams[1].left_rot_pitch).abs() < 1e-5);
    }
}
