//! Photos of the player's own truck and trailers for the phone's garage app ("Minha Empresa").
//!
//! The game has no picture of a mod's truck or trailer (the Brazilian mods ship none), so the plugin takes its own:
//! when the truck (or a trailer) is seen from outside, whole on screen and big enough, by day, for about a second,
//! the part of the frame it fills is copied (`Present`, after the dirt: the photo shows it as it looks) and saved
//! by its plate in `Documents\MaxDevMod\fotos\` (a BMP, [`westplay_shared::fleet_photo_file`]). The host hands the
//! file to the phone with the fleet. A photo is taken again after [`RETAKE_AFTER`], so it follows the paint and the
//! dirt. The copy is read back frames later, without waiting on the GPU.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime};

use windows::Win32::Graphics::Direct3D11::{
    D3D11_BOX, D3D11_CPU_ACCESS_READ, D3D11_MAP_FLAG_DO_NOT_WAIT, D3D11_MAP_READ, D3D11_MAPPED_SUBRESOURCE,
    D3D11_TEXTURE2D_DESC, D3D11_USAGE_STAGING, ID3D11Device, ID3D11DeviceContext, ID3D11Texture2D,
};
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_FORMAT, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_FORMAT_B8G8R8A8_UNORM_SRGB, DXGI_FORMAT_B8G8R8X8_UNORM,
    DXGI_FORMAT_R8G8B8A8_UNORM, DXGI_FORMAT_R8G8B8A8_UNORM_SRGB, DXGI_FORMAT_R10G10B10A2_UNORM, DXGI_SAMPLE_DESC,
};
use windows::Win32::Graphics::Dxgi::IDXGISwapChain;

use crate::dirt_render::{M4, MAX_UNITS};
use crate::log;

/// Frames in a row the vehicle has to be well in view before it's taken (no photo of a camera swinging past).
const STEADY_FRAMES: u32 = 45;
/// A photo is taken again after this (the truck repainted, dirtied, washed).
const RETAKE_AFTER: Duration = Duration::from_secs(20 * 60);
/// At least this long between two photos.
const BETWEEN: Duration = Duration::from_secs(3);
/// The widest a photo is kept (the phone's card is ~400 px wide).
const MOST_WIDTH: u32 = 640;
/// Frames the copy may take to come back before it's given up.
const READ_WITHIN: u32 = 90;
/// How much of the screen the vehicle must fill (its box's height or width, `0..=1`).
const MIN_HEIGHT: f32 = 0.26;
const MIN_WIDTH: f32 = 0.38;
/// How close to the screen's edges its box may come (`0..=1`).
const EDGE: f32 = 0.02;
/// Room around the vehicle in the photo (a share of its box).
const MARGIN: f32 = 0.06;

/// Where on the screen a vehicle's box is (`[left, top, right, bottom]`, `0..=1`, top down), when all of it is in
/// front of the camera. `mv` takes its own space to the camera's, `proj` the camera's to the clip's (column vectors).
pub fn screen_rect(mv: &M4, proj: &M4, min: [f32; 3], max: [f32; 3]) -> Option<[f32; 4]> {
    let apply = |m: &M4, v: [f32; 4]| -> [f32; 4] { std::array::from_fn(|r| (0..4).map(|c| m[r][c] * v[c]).sum()) };
    let mut rect = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
    for i in 0..8 {
        let corner = [
            if i & 1 == 0 { min[0] } else { max[0] },
            if i & 2 == 0 { min[1] } else { max[1] },
            if i & 4 == 0 { min[2] } else { max[2] },
            1.0,
        ];
        let clip = apply(proj, apply(mv, corner));
        if clip[3] <= 0.3 {
            return None;
        }
        let (u, v) = (clip[0] / clip[3] * 0.5 + 0.5, 0.5 - clip[1] / clip[3] * 0.5);
        rect = [rect[0].min(u), rect[1].min(v), rect[2].max(u), rect[3].max(v)];
    }
    Some(rect)
}

/// Whether a vehicle at `rect` makes a photo: whole on screen and big enough.
pub fn well_in_view(rect: [f32; 4]) -> bool {
    let [l, t, r, b] = rect;
    l >= EDGE && t >= EDGE && r <= 1.0 - EDGE && b <= 1.0 - EDGE && (b - t >= MIN_HEIGHT || r - l >= MIN_WIDTH)
}

/// The truck's photo's file name, set when the game says which truck it is ([`set_truck`]).
static TRUCK_FILE: Mutex<Option<String>> = Mutex::new(None);

/// The truck the player drives now, by its plate (the SDK's `license.plate`).
pub fn set_truck(country: &str, plate: &str) {
    *TRUCK_FILE.lock().unwrap_or_else(|e| e.into_inner()) = westplay_shared::fleet_photo_file(country, plate);
}

/// Each unit's photo's file name: the truck's, then each coupled trailer's (by its dirt key, `country:plate`).
fn unit_files() -> [Option<String>; MAX_UNITS] {
    let mut out: [Option<String>; MAX_UNITS] = Default::default();
    out[0] = TRUCK_FILE.lock().unwrap_or_else(|e| e.into_inner()).clone();
    for (slot, file) in out.iter_mut().enumerate().skip(1) {
        let key = crate::dirt::trailer_key_of(slot - 1);
        if let Some((country, plate)) = key.split_once(':') {
            *file = westplay_shared::fleet_photo_file(country, plate);
        }
    }
    out
}

fn folder() -> PathBuf {
    crate::log::westplay_dir().join(westplay_shared::FLEET_PHOTOS_FOLDER)
}

/// Whether `file` wants a (new) photo: none yet, or an old one.
fn wants(file: &str, taken: &HashMap<String, Instant>) -> bool {
    if taken.get(file).is_some_and(|at| at.elapsed() < RETAKE_AFTER) {
        return false;
    }
    let modified = std::fs::metadata(folder().join(file)).and_then(|m| m.modified()).ok();
    modified.is_none_or(|at| SystemTime::now().duration_since(at).unwrap_or_default() >= RETAKE_AFTER)
}

struct Pending {
    staging: ID3D11Texture2D,
    width: u32,
    height: u32,
    format: DXGI_FORMAT,
    file: String,
    frames: u32,
}

#[derive(Default)]
struct State {
    steady: [u32; MAX_UNITS],
    pending: Option<Pending>,
    last: Option<Instant>,
    taken: HashMap<String, Instant>,
}

// SAFETY: the D3D objects are only touched on the game's render thread (inside `Present`); the lock just keeps them.
unsafe impl Send for State {}

static STATE: Mutex<Option<State>> = Mutex::new(None);

/// Each frame, in `Present` after the dirt: `rects` is where each unit is on screen when it's seen from outside and
/// a photo may be taken this frame (`None`: not in view, or not now: night, the cab, the washer in hand).
///
/// # Safety
/// The game's render thread, inside `Present`, with its live swapchain.
pub unsafe fn on_present(swapchain: &IDXGISwapChain, rects: &[Option<[f32; 4]>; MAX_UNITS]) {
    let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let state = guard.get_or_insert_with(State::default);
    // SAFETY: as this function's.
    unsafe {
        let Ok(device) = swapchain.GetDevice::<ID3D11Device>() else { return };
        let Ok(context) = device.GetImmediateContext() else { return };
        if let Some(pending) = state.pending.as_mut() {
            pending.frames += 1;
            if let Some(pixels) = read_back(&context, pending) {
                let (w, h, file) = (pending.width, pending.height, pending.file.clone());
                state.pending = None;
                std::thread::spawn(move || save(&file, w, h, &pixels));
            } else if pending.frames > READ_WITHIN {
                log!("fleet photo: {} not read back, given up", pending.file);
                state.pending = None;
            }
            return;
        }
        let files = unit_files();
        let mut chosen = None;
        for (idx, rect) in rects.iter().enumerate() {
            match (rect, &files[idx]) {
                (Some(rect), Some(file)) if well_in_view(*rect) => {
                    state.steady[idx] = state.steady[idx].saturating_add(1);
                    if chosen.is_none() && state.steady[idx] >= STEADY_FRAMES && wants(file, &state.taken) {
                        chosen = Some((*rect, file.clone()));
                    }
                }
                _ => state.steady[idx] = 0,
            }
        }
        let Some((rect, file)) = chosen else { return };
        if state.last.is_some_and(|at| at.elapsed() < BETWEEN) {
            return;
        }
        state.last = Some(Instant::now());
        state.taken.insert(file.clone(), Instant::now());
        state.pending = copy(&device, &context, swapchain, rect, file);
    }
}

/// Copies `rect` (plus a margin) of the frame to a texture the CPU can read.
///
/// # Safety
/// As [`on_present`].
unsafe fn copy(
    device: &ID3D11Device,
    context: &ID3D11DeviceContext,
    swapchain: &IDXGISwapChain,
    rect: [f32; 4],
    file: String,
) -> Option<Pending> {
    // SAFETY: as this function's.
    unsafe {
        let backbuffer = swapchain.GetBuffer::<ID3D11Texture2D>(0).ok()?;
        let mut desc = D3D11_TEXTURE2D_DESC::default();
        backbuffer.GetDesc(&mut desc);
        if desc.SampleDesc.Count != 1 || bytes_per_pixel(desc.Format).is_none() {
            log!("fleet photo: frame format {} not taken", desc.Format.0);
            return None;
        }
        let [l, t, r, b] = rect;
        let (mx, my) = ((r - l) * MARGIN, (b - t) * MARGIN);
        let px = |u: f32, size: u32| ((u.clamp(0.0, 1.0) * size as f32).round() as u32).min(size);
        let (left, top) = (px(l - mx, desc.Width), px(t - my, desc.Height));
        let (right, bottom) = (px(r + mx, desc.Width), px(b + my, desc.Height));
        if right <= left + 16 || bottom <= top + 16 {
            return None;
        }
        let (width, height) = (right - left, bottom - top);
        let staging_desc = D3D11_TEXTURE2D_DESC {
            Width: width,
            Height: height,
            MipLevels: 1,
            ArraySize: 1,
            Format: desc.Format,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Usage: D3D11_USAGE_STAGING,
            BindFlags: 0,
            CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
            MiscFlags: 0,
        };
        let mut staging = None;
        device.CreateTexture2D(&staging_desc, None, Some(&mut staging)).ok()?;
        let staging = staging?;
        let region = D3D11_BOX { left, top, front: 0, right, bottom, back: 1 };
        context.CopySubresourceRegion(&staging, 0, 0, 0, 0, &backbuffer, 0, Some(&region));
        Some(Pending { staging, width, height, format: desc.Format, file, frames: 0 })
    }
}

fn bytes_per_pixel(format: DXGI_FORMAT) -> Option<usize> {
    [
        DXGI_FORMAT_R8G8B8A8_UNORM,
        DXGI_FORMAT_R8G8B8A8_UNORM_SRGB,
        DXGI_FORMAT_B8G8R8A8_UNORM,
        DXGI_FORMAT_B8G8R8A8_UNORM_SRGB,
        DXGI_FORMAT_B8G8R8X8_UNORM,
        DXGI_FORMAT_R10G10B10A2_UNORM,
    ]
    .contains(&format)
    .then_some(4)
}

/// The copy's pixels as RGB, once the GPU has it there (`None`: not yet).
///
/// # Safety
/// As [`on_present`].
unsafe fn read_back(context: &ID3D11DeviceContext, pending: &Pending) -> Option<Vec<u8>> {
    // SAFETY: as this function's; the mapped rows are read within `RowPitch` and the texture's height.
    unsafe {
        let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
        context
            .Map(&pending.staging, 0, D3D11_MAP_READ, D3D11_MAP_FLAG_DO_NOT_WAIT.0 as u32, Some(&mut mapped))
            .ok()?;
        let (w, h) = (pending.width as usize, pending.height as usize);
        let mut rgb = Vec::with_capacity(w * h * 3);
        for y in 0..h {
            let row = std::slice::from_raw_parts((mapped.pData as *const u8).add(y * mapped.RowPitch as usize), w * 4);
            for px in row.chunks_exact(4) {
                rgb.extend_from_slice(&to_rgb(pending.format, [px[0], px[1], px[2], px[3]]));
            }
        }
        context.Unmap(&pending.staging, 0);
        Some(rgb)
    }
}

fn to_rgb(format: DXGI_FORMAT, px: [u8; 4]) -> [u8; 3] {
    if format == DXGI_FORMAT_R10G10B10A2_UNORM {
        let v = u32::from_le_bytes(px);
        let c = |shift: u32| (((v >> shift) & 0x3FF) >> 2) as u8;
        return [c(0), c(10), c(20)];
    }
    if [DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_FORMAT_B8G8R8A8_UNORM_SRGB, DXGI_FORMAT_B8G8R8X8_UNORM].contains(&format) {
        return [px[2], px[1], px[0]];
    }
    [px[0], px[1], px[2]]
}

/// Shrinks `rgb` (`w`×`h`) to at most [`MOST_WIDTH`] wide, each new pixel the average of those it covers.
pub fn shrink(rgb: &[u8], w: u32, h: u32) -> (Vec<u8>, u32, u32) {
    if w <= MOST_WIDTH {
        return (rgb.to_vec(), w, h);
    }
    let (nw, nh) = (MOST_WIDTH, ((h as u64 * u64::from(MOST_WIDTH)) / u64::from(w)).max(1) as u32);
    let mut out = Vec::with_capacity((nw * nh * 3) as usize);
    for ny in 0..nh {
        let (y0, y1) = (ny * h / nh, ((ny + 1) * h / nh).max(ny * h / nh + 1));
        for nx in 0..nw {
            let (x0, x1) = (nx * w / nw, ((nx + 1) * w / nw).max(nx * w / nw + 1));
            let mut sum = [0u32; 3];
            for y in y0..y1 {
                for x in x0..x1 {
                    let i = ((y * w + x) * 3) as usize;
                    for c in 0..3 {
                        sum[c] += u32::from(rgb[i + c]);
                    }
                }
            }
            let n = (y1 - y0) * (x1 - x0);
            out.extend(sum.map(|s| (s / n) as u8));
        }
    }
    (out, nw, nh)
}

/// A 24-bit BMP of `rgb` (`w`×`h`, top row first).
pub fn bmp(rgb: &[u8], w: u32, h: u32) -> Vec<u8> {
    let row = (w * 3).div_ceil(4) * 4;
    let size = 54 + row * h;
    let mut out = Vec::with_capacity(size as usize);
    out.extend_from_slice(b"BM");
    for v in [size, 0, 54, 40] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out.extend_from_slice(&(w as i32).to_le_bytes());
    out.extend_from_slice(&(h as i32).to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&24u16.to_le_bytes());
    for v in [0u32, row * h, 2835, 2835, 0, 0] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    for y in (0..h).rev() {
        let start = out.len();
        for x in 0..w {
            let i = ((y * w + x) * 3) as usize;
            out.extend_from_slice(&[rgb[i + 2], rgb[i + 1], rgb[i]]);
        }
        out.resize(start + row as usize, 0);
    }
    out
}

fn save(file: &str, w: u32, h: u32, rgb: &[u8]) {
    let (rgb, w, h) = shrink(rgb, w, h);
    let dir = folder();
    let _ = std::fs::create_dir_all(&dir);
    let part = dir.join(format!("{file}.part"));
    let done = std::fs::write(&part, bmp(&rgb, w, h)).and_then(|()| std::fs::rename(&part, dir.join(file)));
    match done {
        Ok(()) => log!("fleet photo: {file} saved ({w}x{h})"),
        Err(e) => log!("fleet photo: {file} not saved: {e}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_box_ahead_of_the_camera_lands_where_it_is_seen() {
        // Camera space = the box's (identity), a plain perspective looking down -z.
        let mv: M4 = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, -8.0], [0.0, 0.0, 0.0, 1.0]];
        let proj: M4 = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 0.0, 0.1], [0.0, 0.0, -1.0, 0.0]];
        let rect = screen_rect(&mv, &proj, [-1.3, -2.0, -3.0], [1.3, 2.0, 3.0]).expect("in front");
        assert!(rect[0] > 0.0 && rect[2] < 1.0 && rect[0] < 0.5 && rect[2] > 0.5, "{rect:?}");
        assert!(well_in_view(rect), "a truck 8 m away fills the frame: {rect:?}");
        // Behind the camera: no rect.
        let behind: M4 = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 12.0], [0.0, 0.0, 0.0, 1.0]];
        assert!(screen_rect(&behind, &proj, [-1.3, -2.0, -3.0], [1.3, 2.0, 3.0]).is_none());
        // Far away it's too small, cut by an edge it isn't whole.
        assert!(!well_in_view([0.45, 0.45, 0.55, 0.55]));
        assert!(!well_in_view([-0.1, 0.2, 0.6, 0.8]));
    }

    #[test]
    fn the_photo_is_shrunk_and_written_as_a_bmp() {
        let (w, h) = (1280u32, 10u32);
        let rgb: Vec<u8> = (0..w * h).flat_map(|i| [(i % 256) as u8, 7, 200]).collect();
        let (small, nw, nh) = shrink(&rgb, w, h);
        assert_eq!((nw, nh), (640, 5));
        assert_eq!(small.len(), (nw * nh * 3) as usize);
        assert_eq!(small[1], 7);
        let file = bmp(&small, nw, nh);
        assert_eq!(&file[..2], b"BM");
        assert_eq!(file.len(), 54 + (640 * 3) * 5);
        // Bottom-up, blue first.
        assert_eq!(file[54], 200);
    }
}
