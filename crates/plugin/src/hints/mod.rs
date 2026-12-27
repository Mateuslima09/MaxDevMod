//! The keys over the game (owner 2026-12-22): a small icon at the edge of the screen the player chose, with the key
//! that opens the list of every key and what it does; what can be done right here (coupling, refuelling, the seat
//! looked at) shows by itself beside it. Painted by `hud`.
//!
//! Hidden in the app's settings; the list is opened and closed by the player's key (`toggle`), and closes by itself.

pub mod types;

pub use types::{Action, Hint};

use std::ffi::c_void;
use std::sync::Mutex;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use windows::Win32::Graphics::Direct3D::D3D_SRV_DIMENSION_TEXTURE2D;
use windows::Win32::Graphics::Direct3D11::{
    D3D11_BIND_SHADER_RESOURCE, D3D11_SHADER_RESOURCE_VIEW_DESC, D3D11_SHADER_RESOURCE_VIEW_DESC_0,
    D3D11_SUBRESOURCE_DATA, D3D11_TEX2D_SRV, D3D11_TEXTURE2D_DESC, D3D11_USAGE_DEFAULT, ID3D11Device,
    ID3D11ShaderResourceView, ID3D11Texture2D,
};
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT, DXGI_FORMAT_B8G8R8A8_TYPELESS, DXGI_SAMPLE_DESC};
use windows::Win32::Graphics::Dxgi::IDXGISwapChain;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyNameTextW, MAPVK_VK_TO_VSC, MapVirtualKeyW};
use windows::core::Interface;

use westplay_shared::hints_look::HintsLook;

use crate::handset::view_format;
use crate::hud::{Animator, HudQuad};
use crate::{bridge, log};

/// What the keys do now.
static HINTS: Mutex<Vec<Hint>> = Mutex::new(Vec::new());
/// Since when the list is open.
static OPEN: Mutex<Option<Instant>> = Mutex::new(None);
/// How long it stays open by itself.
const OPEN_FOR: Duration = Duration::from_secs(8);

/// Updates what the HUD shows now (called from the game thread once per frame).
pub fn set(hints: Vec<Hint>) {
    let mut now = HINTS.lock().unwrap_or_else(|e| e.into_inner());
    if *now != hints {
        *now = hints;
    }
}

/// Opens the list of keys, or closes it.
pub fn toggle() {
    let now = Instant::now();
    let mut open = OPEN.lock().unwrap_or_else(|e| e.into_inner());
    *open = if is_open(*open, now) { None } else { Some(now) };
    log!("hints: list {}", if open.is_some() { "open" } else { "closed" });
}

fn is_open(since: Option<Instant>, now: Instant) -> bool {
    since.is_some_and(|since| now.saturating_duration_since(since) < OPEN_FOR)
}

/// What's in the icon and what's in the list beside it.
fn split(hints: Vec<Hint>, open: bool) -> (Vec<Hint>, Vec<Hint>) {
    let (tile, mut list): (Vec<_>, Vec<_>) = hints.into_iter().partition(|h| h.action == Action::HideBar);
    if !open {
        list.retain(|h| h.action.of_the_moment());
    }
    (tile, list)
}

/// A key's name as the keyboard has it ("F8", "Alt", "4"), the mouse's side buttons by number.
pub fn key_name(vk: u32) -> String {
    match vk {
        0x01 => return "LMB".into(),
        0x04 => return "Mouse 3".into(),
        0x05 => return "Mouse 4".into(),
        0x06 => return "Mouse 5".into(),
        0x10 | 0xa0 | 0xa1 => return "Shift".into(),
        0x11 | 0xa2 | 0xa3 => return "Ctrl".into(),
        0x12 | 0xa4 => return "Alt".into(),
        0xa5 => return "Alt Gr".into(),
        0x5b | 0x5c => return "Win".into(),
        0x5d => return "Menu".into(),
        _ => {}
    }
    // SAFETY: plain Win32 queries with a stack-allocated buffer of exact length.
    let name = unsafe {
        let scancode = MapVirtualKeyW(vk, MAPVK_VK_TO_VSC);
        let extended = matches!(vk, 0x21..=0x28 | 0x2d | 0x2e | 0x6f | 0x90);
        let lparam = (scancode << 16 | u32::from(extended) << 24) as i32;
        let mut buffer = [0u16; 32];
        let n = GetKeyNameTextW(lparam, &mut buffer);
        String::from_utf16_lossy(&buffer[..n.max(0) as usize])
    };
    if name.is_empty() { format!("0x{vk:02X}") } else { name }
}

/// Cached GPU texture of what it was painted for.
struct Painted {
    shows: Vec<Hint>,
    open: bool,
    scale: u32,
    for_screen: (u32, u32),
    format: DXGI_FORMAT,
    size: (u32, u32),
    capsules_uv: Vec<[f32; 4]>,
    view: ID3D11ShaderResourceView,
}

/// The icon, or the list: each comes and goes by itself.
struct Piece {
    painted: Option<Painted>,
    animator: Animator,
}

struct Bar {
    device: ID3D11Device,
    quad: HudQuad,
    tile: Piece,
    list: Piece,
}

// SAFETY: accessed exclusively on the game's D3D11 render thread inside `Present`.
unsafe impl Send for Bar {}

static BAR_DRAWING: Mutex<Option<Result<Bar, ()>>> = Mutex::new(None);

/// Whether the HUD wants to be visible right now.
fn seen() -> bool {
    let Some(bridge) = bridge::get() else { return false };
    bridge::host_alive()
        && bridge.host.character_hints.load(Ordering::Acquire) != 2
        && !crate::telemetry::paused()
}

/// At each of the game's `Present` calls: updates transitions and draws the HUD when visible or fading out.
///
/// # Safety
/// `swapchain` is the game's live DXGI swap chain on its render thread.
pub unsafe fn on_present(swapchain: *mut c_void) {
    let open = is_open(*OPEN.lock().unwrap_or_else(|e| e.into_inner()), Instant::now());
    let hints = if seen() { HINTS.lock().unwrap_or_else(|e| e.into_inner()).clone() } else { Vec::new() };
    let (tile, list) = split(hints, open);
    let nothing = tile.is_empty() && list.is_empty();

    // SAFETY: `swapchain` is the game's live swap chain on its render thread (caller's contract).
    unsafe {
        let Some(swapchain) = IDXGISwapChain::from_raw_borrowed(&swapchain) else { return };
        let mut bar = BAR_DRAWING.lock().unwrap_or_else(|e| e.into_inner());
        if nothing && !matches!(&*bar, Some(Ok(b)) if b.tile.painted.is_some() || b.list.painted.is_some()) {
            return;
        }
        let Ok(device) = swapchain.GetDevice::<ID3D11Device>() else { return };
        if matches!(&*bar, Some(Ok(made)) if made.device != device) {
            *bar = None;
        }
        if bar.is_none() {
            let piece = || Piece { painted: None, animator: Animator::new() };
            *bar = Some(
                HudQuad::new(&device)
                    .map(|quad| Bar { device: device.clone(), quad, tile: piece(), list: piece() })
                    .map_err(|e| log!("hints: can't be drawn: {e}")),
            );
        }
        let Some(Ok(made)) = bar.as_mut() else { return };
        if let Err(e) = made.draw(swapchain, tile, list, open) {
            log!("hints: not drawn: {e}");
            *bar = Some(Err(()));
        }
    }
}

impl Bar {
    /// # Safety
    /// `swapchain` belongs to `self.device` on the game's render thread.
    unsafe fn draw(
        &mut self,
        swapchain: &IDXGISwapChain,
        tile: Vec<Hint>,
        list: Vec<Hint>,
        open: bool,
    ) -> windows::core::Result<()> {
        // SAFETY: live device and backbuffer on the render thread.
        unsafe {
            let back: ID3D11Texture2D = swapchain.GetBuffer(0)?;
            let mut desc = D3D11_TEXTURE2D_DESC::default();
            back.GetDesc(&mut desc);
            drop(back);
            let mask = bridge::get().map_or(0, |b| b.host.hints_mask.load(Ordering::Acquire));
            let look = HintsLook::unpack(mask);
            // Beside the phone while it's out; the list beside the icon, or over or under it in the middle.
            let phone = if look.across > 0 { crate::handset::taken_at_the_right() } else { 0.0 };
            let (w, h) = self.tile.draw(&self.device, &self.quad, swapchain, &desc, tile, false, look, (phone, 0.0))?;
            let taken = if look.across == 0 { (0.0, h) } else { (phone + w, 0.0) };
            self.list.draw(&self.device, &self.quad, swapchain, &desc, list, open, look, taken)?;
        }
        Ok(())
    }
}

impl Piece {
    /// Draws `shows` (nothing: on its way out, what it last showed), past the `taken` pixels at its edge; how many it takes
    /// itself, across and down.
    ///
    /// # Safety
    /// The game's live device and swap chain, on its render thread.
    #[allow(clippy::too_many_arguments)]
    unsafe fn draw(
        &mut self,
        device: &ID3D11Device,
        quad: &HudQuad,
        swapchain: &IDXGISwapChain,
        back: &D3D11_TEXTURE2D_DESC,
        shows: Vec<Hint>,
        open: bool,
        look: HintsLook,
        taken: (f32, f32),
    ) -> windows::core::Result<(f32, f32)> {
        let (width, height, format) = (back.Width, back.Height, view_format(back.Format));
        let wanted = !shows.is_empty();
        let fresh = matches!(&self.painted, Some(p) if p.shows == shows && p.open == open && p.scale == look.size
            && p.for_screen == (width, height) && p.format == format);
        if wanted && !fresh {
            let painted = if shows[0].action == Action::HideBar {
                crate::hud::paint_tile(&shows[0], height, look.size)
            } else {
                crate::hud::paint_list(&shows, open, height, look.size, crate::character::language())
            };
            let Some(hud) = painted else { return Ok((0.0, 0.0)) };
            // SAFETY: the game's live device (the caller's contract).
            let view = unsafe { upload(device, hud.width, hud.height, &hud.pixels, format) }?;
            self.painted = Some(Painted {
                shows,
                open,
                scale: look.size,
                for_screen: (width, height),
                format,
                size: (hud.width, hud.height),
                capsules_uv: hud.capsules_uv,
                view,
            });
        }
        let Some(painted) = &self.painted else { return Ok((0.0, 0.0)) };
        let Some((opacity, slide, pulse)) = self.animator.step(wanted, &painted.shows, Instant::now()) else {
            self.painted = None;
            return Ok((0.0, 0.0));
        };
        let size = (painted.size.0 as f32, painted.size.1 as f32);
        let rect = crate::hud::place_on(width as f32, height as f32, size, look, taken, slide);
        let active = pulse.and_then(|(i, strength)| painted.capsules_uv.get(i).map(|uv| (*uv, strength)));
        // SAFETY: the game's live device and swap chain (the caller's contract).
        unsafe {
            let context = device.GetImmediateContext()?;
            quad.draw(device, &context, swapchain, &painted.view, rect, opacity, active)?;
        }
        let gap = height as f32 * 0.008;
        Ok((size.0 + gap, size.1 + gap))
    }
}

/// Painted pixels (BGRA, premultiplied) as a texture's view on `device`, read as `format` (used by the HUD and
/// the pump's meter in `fuel_meter`).
///
/// # Safety
/// The game's live device, on its render thread.
pub(crate) unsafe fn upload(
    device: &ID3D11Device,
    w: u32,
    h: u32,
    pixels: &[u8],
    format: DXGI_FORMAT,
) -> windows::core::Result<ID3D11ShaderResourceView> {
    // SAFETY: the game's live device; `pixels` holds `w * h * 4` bytes.
    unsafe {
        let mut texture = None;
        device.CreateTexture2D(
            &D3D11_TEXTURE2D_DESC {
                Width: w,
                Height: h,
                MipLevels: 1,
                ArraySize: 1,
                Format: DXGI_FORMAT_B8G8R8A8_TYPELESS,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                Usage: D3D11_USAGE_DEFAULT,
                BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
                ..Default::default()
            },
            Some(&D3D11_SUBRESOURCE_DATA { pSysMem: pixels.as_ptr().cast(), SysMemPitch: w * 4, SysMemSlicePitch: 0 }),
            Some(&mut texture),
        )?;
        let texture = texture.ok_or_else(windows::core::Error::empty)?;
        let mut view = None;
        device.CreateShaderResourceView(
            &texture,
            Some(&D3D11_SHADER_RESOURCE_VIEW_DESC {
                Format: format,
                ViewDimension: D3D_SRV_DIMENSION_TEXTURE2D,
                Anonymous: D3D11_SHADER_RESOURCE_VIEW_DESC_0 {
                    Texture2D: D3D11_TEX2D_SRV { MostDetailedMip: 0, MipLevels: 1 },
                },
            }),
            Some(&mut view),
        )?;
        view.ok_or_else(windows::core::Error::empty)
    }
}

/// Pixels painted by GDI given an `opacity` (GDI leaves none), premultiplied, their corners rounded by `radius`
/// (shared with `fuel_meter`).
pub(crate) fn rounded(pixels: &mut [u8], width: u32, height: u32, radius: f32, opacity: u32) {
    for (i, pixel) in pixels.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let (x, y) = ((i as u32 % width) as f32 + 0.5, (i as u32 / width) as f32 + 0.5);
        let cx = if x < radius {
            radius
        } else if x > width as f32 - radius {
            width as f32 - radius
        } else {
            x
        };
        let cy = if y < radius {
            radius
        } else if y > height as f32 - radius {
            height as f32 - radius
        } else {
            y
        };
        let outside = ((x - cx).hypot(y - cy) - radius + 0.5).clamp(0.0, 1.0);
        let alpha = (opacity as f32 * (1.0 - outside)).round() as u32;
        for c in &mut pixel[..3] {
            *c = (u32::from(*c) * alpha / 255) as u8;
        }
        pixel[3] = alpha as u8;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_moment_shows_until_the_list_is_open() {
        let all = vec![
            Hint::single("F8".into(), 0x77, Action::GetOut),
            Hint::single("E".into(), 0x45, Action::Couple),
            Hint::combo("Alt + 6".into(), 0xa4, 0x36, Action::HideBar),
        ];
        let (tile, list) = split(all.clone(), false);
        assert_eq!((tile.len(), list.len()), (1, 1));
        assert_eq!(list[0].action, Action::Couple);
        let (tile, list) = split(all, true);
        assert_eq!((tile.len(), list.len()), (1, 2));
    }

    #[test]
    fn the_list_closes_by_itself() {
        let t0 = Instant::now();
        assert!(!is_open(None, t0));
        assert!(is_open(Some(t0), t0 + Duration::from_secs(7)));
        assert!(!is_open(Some(t0), t0 + Duration::from_secs(9)));
    }

    #[test]
    fn it_stands_where_the_player_put_it_the_list_beside_it() {
        let place = |look, size, taken| crate::hud::place_on(1920.0, 1080.0, size, look, taken, 0.0);
        let [left, top, right, bottom] = place(HintsLook::default(), (60.0, 70.0), (0.0, 0.0));
        assert!((left + right).abs() < 0.01 && bottom > -1.0 && top < -0.8, "at the bottom, in the middle");
        for across in -1..=1 {
            for down in -1..=1 {
                let look = HintsLook { across, down, size: 100 };
                let icon = place(look, (60.0, 70.0), (0.0, 0.0));
                let taken = if across == 0 { (0.0, 79.0) } else { (69.0, 0.0) };
                let list = place(look, (300.0, 400.0), taken);
                assert!(icon.iter().chain(&list).all(|v| v.abs() < 1.0), "on the screen: {look:?}");
                if (across, down) != (0, 0) {
                    let apart = list[0] > icon[2] || list[2] < icon[0] || list[1] < icon[3] || list[3] > icon[1];
                    assert!(apart, "the list doesn't cover the icon: {look:?}");
                }
            }
        }
    }

    #[test]
    fn keys_are_named_as_the_keyboard_has_them() {
        assert_eq!(key_name(0x77), "F8");
        assert_eq!(key_name(0xa4), "Alt");
        assert_eq!(key_name(0x05), "Mouse 4");
        assert_eq!(Action::GetOut.words("pt"), "Sair do caminhão");
        assert_eq!(Action::Phone.words("xx"), "Phone");
    }
}
