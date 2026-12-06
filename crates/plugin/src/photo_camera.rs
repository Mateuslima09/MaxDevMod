//! The phone's Câmera app (owner 2026-12-06: "a camera app on the phone itself, and a gallery"): while the host
//! says it's aiming (`HostBlock::photo_mode`, the phone put away), the player frames the game's view with the mouse
//! and clicks (left button) to take it; the right button (or the game's menu) goes back without one.
//!
//! The frame is copied in `Present` before MaxDevMod draws its own things over it (the phone, the hints bar, the
//! HUDs: `d3d::on_present` calls [`on_present`] right after the dirt), read back frames later without waiting on
//! the GPU, and written as a BMP in `Documents\MaxDevMod\fotos\galeria\` ([`westplay_shared::GALLERY_FOLDER`]).
//! The host makes it a JPG named by the time it was taken and shows it on the phone (`PluginBlock::photo_state`).

use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::{Duration, Instant};

use windows::Win32::Graphics::Direct3D11::{
    D3D11_CPU_ACCESS_READ, D3D11_MAP_FLAG_DO_NOT_WAIT, D3D11_MAP_READ, D3D11_MAPPED_SUBRESOURCE,
    D3D11_TEXTURE2D_DESC, D3D11_USAGE_STAGING, ID3D11Device, ID3D11DeviceContext, ID3D11Texture2D,
};
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_FORMAT, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_FORMAT_B8G8R8A8_UNORM_SRGB, DXGI_FORMAT_B8G8R8X8_UNORM,
    DXGI_FORMAT_R8G8B8A8_UNORM, DXGI_FORMAT_R8G8B8A8_UNORM_SRGB, DXGI_FORMAT_R10G10B10A2_UNORM, DXGI_SAMPLE_DESC,
};
use windows::Win32::Graphics::Dxgi::IDXGISwapChain;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON, VK_RBUTTON};

use crate::{bridge, log};

/// The widest a photo is kept (a 4K frame is shrunk to this).
const MOST_WIDTH: u32 = 1920;
/// Frames the copy may take to come back before it's given up.
const READ_WITHIN: u32 = 90;
/// Clicks this soon after aiming starts aren't a photo (the click on the phone's own button, still held).
const SETTLE: Duration = Duration::from_millis(350);

fn folder() -> PathBuf {
    crate::log::westplay_dir().join(westplay_shared::FLEET_PHOTOS_FOLDER).join(westplay_shared::GALLERY_FOLDER)
}

/// Tells the host the last photo's outcome ([`westplay_shared::PHOTO_SAVED`]…).
fn tell(outcome: u32) {
    if let Some(bridge) = bridge::get() {
        let state = &bridge.plugin.photo_state;
        let _ = state.try_update(Ordering::AcqRel, Ordering::Acquire, |was| {
            Some(westplay_shared::photo_state(was, outcome))
        });
    }
}

/// Whether the host has the phone's Câmera aiming now.
pub fn aiming() -> bool {
    bridge::host_alive() && bridge::get().is_some_and(|b| b.host.photo_mode.load(Ordering::Acquire) == 1)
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
    pending: Option<Pending>,
    /// Since when it's been aiming (`None`: not aiming).
    since: Option<Instant>,
    /// Whether the outcome of this aiming was told (a photo taken, or back without one).
    told: bool,
}

// SAFETY: the D3D objects are only touched on the game's render thread (inside `Present`); the lock just keeps them.
unsafe impl Send for State {}

static STATE: Mutex<Option<State>> = Mutex::new(None);
static WAS_LEFT: AtomicBool = AtomicBool::new(false);
static WAS_RIGHT: AtomicBool = AtomicBool::new(false);
static SHOTS: AtomicU32 = AtomicU32::new(0);

/// Whether a mouse button is down. Asked straight (not through `hooks::guarded`, which runs nothing when already
/// inside WestPlay's code, as `Present` is: the clicks were never seen, owner 2026-12-06); from inside WestPlay the
/// keyboard hook gives the real state.
fn down(key: u16) -> bool {
    // SAFETY: a plain query, no pointers.
    (unsafe { GetAsyncKeyState(i32::from(key)) } as u16) & 0x8000 != 0
}

/// Each frame, in `Present` right after the dirt (before MaxDevMod's own drawings).
///
/// # Safety
/// The game's render thread, inside `Present`, with its live swapchain.
pub unsafe fn on_present(swapchain: &IDXGISwapChain) {
    let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let state = guard.get_or_insert_with(State::default);
    // SAFETY: as this function's.
    unsafe {
        if let Some(pending) = state.pending.as_mut() {
            let Ok(device) = swapchain.GetDevice::<ID3D11Device>() else { return };
            let Ok(context) = device.GetImmediateContext() else { return };
            pending.frames += 1;
            if let Some(pixels) = read_back(&context, pending) {
                let (w, h, file) = (pending.width, pending.height, pending.file.clone());
                state.pending = None;
                std::thread::spawn(move || save(&file, w, h, &pixels));
            } else if pending.frames > READ_WITHIN {
                log!("photo camera: {} not read back, given up", pending.file);
                state.pending = None;
                tell(westplay_shared::PHOTO_FAILED);
            }
            return;
        }
    }
    let left = crate::input::newly_down(&WAS_LEFT, down(VK_LBUTTON.0));
    let right = crate::input::newly_down(&WAS_RIGHT, down(VK_RBUTTON.0));
    if !aiming() {
        state.since = None;
        state.told = false;
        return;
    }
    let since = *state.since.get_or_insert_with(Instant::now);
    if state.told || since.elapsed() < SETTLE {
        return;
    }
    if right || crate::telemetry::paused() {
        state.told = true;
        tell(westplay_shared::PHOTO_CANCELLED);
        return;
    }
    if !left {
        return;
    }
    state.told = true;
    let file = format!("novo-{}.bmp", SHOTS.fetch_add(1, Ordering::Relaxed));
    // SAFETY: as this function's.
    state.pending = unsafe { copy(swapchain, file) };
    if state.pending.is_none() {
        tell(westplay_shared::PHOTO_FAILED);
    }
}

/// Copies the whole frame to a texture the CPU can read.
///
/// # Safety
/// As [`on_present`].
unsafe fn copy(swapchain: &IDXGISwapChain, file: String) -> Option<Pending> {
    // SAFETY: as this function's.
    unsafe {
        let device = swapchain.GetDevice::<ID3D11Device>().ok()?;
        let context = device.GetImmediateContext().ok()?;
        let backbuffer = swapchain.GetBuffer::<ID3D11Texture2D>(0).ok()?;
        let mut desc = D3D11_TEXTURE2D_DESC::default();
        backbuffer.GetDesc(&mut desc);
        if desc.SampleDesc.Count != 1 || bytes_per_pixel(desc.Format).is_none() {
            log!("photo camera: frame format {} not taken", desc.Format.0);
            return None;
        }
        let staging_desc = D3D11_TEXTURE2D_DESC {
            Width: desc.Width,
            Height: desc.Height,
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
        context.CopyResource(&staging, &backbuffer);
        Some(Pending { staging, width: desc.Width, height: desc.Height, format: desc.Format, file, frames: 0 })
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

/// Writes the photo where the host takes it from (it makes it a JPG with the time it was taken), then says it's
/// there.
fn save(file: &str, w: u32, h: u32, rgb: &[u8]) {
    let (rgb, w, h) = shrink(rgb, w, h);
    let dir = folder();
    let _ = std::fs::create_dir_all(&dir);
    let part = dir.join(format!("{file}.part"));
    let done = std::fs::write(&part, bmp(&rgb, w, h)).and_then(|()| std::fs::rename(&part, dir.join(file)));
    match done {
        Ok(()) => {
            log!("photo camera: {file} saved ({w}x{h})");
            tell(westplay_shared::PHOTO_SAVED);
        }
        Err(e) => {
            log!("photo camera: {file} not saved: {e}");
            tell(westplay_shared::PHOTO_FAILED);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_photo_is_shrunk_and_written_as_a_bmp() {
        let (w, h) = (3840u32, 10u32);
        let rgb: Vec<u8> = (0..w * h).flat_map(|i| [(i % 256) as u8, 7, 200]).collect();
        let (small, nw, nh) = shrink(&rgb, w, h);
        assert_eq!((nw, nh), (1920, 5));
        assert_eq!(small.len(), (nw * nh * 3) as usize);
        assert_eq!(small[1], 7);
        let file = bmp(&small, nw, nh);
        assert_eq!(&file[..2], b"BM");
        assert_eq!(file.len(), 54 + (1920 * 3) * 5);
        // Bottom-up, blue first.
        assert_eq!(file[54], 200);
    }
}
