//! The balloon over the seat looked at in the cab (owner 2026-12-10: "a little balloon over the seat: press E to go
//! to the passenger's seat"), `character::seats`'s: the key in a key cap and where it goes, over the seat as the
//! cab's camera sees it, fading in and out. In the MaxDevMod style of the other balloons (`fuel_bubble`): dark glass,
//! a coloured rim, a tail down to the seat.

use std::ffi::c_void;
use std::sync::Mutex;
use std::time::Instant;

use windows::Win32::Foundation::{COLORREF, POINT, SIZE};
use windows::Win32::Graphics::Direct3D11::{
    D3D11_TEXTURE2D_DESC, ID3D11Device, ID3D11ShaderResourceView, ID3D11Texture2D,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT;
use windows::Win32::Graphics::Dxgi::IDXGISwapChain;
use windows::Win32::Graphics::Gdi::{
    ANTIALIASED_QUALITY, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CLIP_DEFAULT_PRECIS, CreateCompatibleDC,
    CreateDIBSection, CreateFontW, CreateSolidBrush, DEFAULT_CHARSET, DIB_RGB_COLORS, DeleteDC, DeleteObject, FW_BOLD,
    FW_SEMIBOLD, GdiFlush, GetStockObject, GetTextExtentPoint32W, HFONT, HGDIOBJ, NULL_PEN, OUT_DEFAULT_PRECIS,
    Polygon, RoundRect, SelectObject, SetBkMode, SetTextColor, TRANSPARENT, TextOutW,
};
use windows::core::{Interface, w};

use crate::character::seats::Seat;
use crate::handset::{Quad, view_format};
use crate::log;

/// How far over the point looked at (a seat's backrest, the bed's top) the balloon's tail points (metres).
pub const OVER_SEAT: f64 = 0.03;
/// The cab camera's vertical field of view (degrees): the game's own (`uset g_fov` in its `config.cfg`, read again
/// now and then: it's changed in the game's options), else this; and within these.
const FOV_Y_DEFAULT: f64 = 72.0;
const FOV_Y_LEAST: f64 = 25.0;
const FOV_Y_MOST: f64 = 120.0;
const FOV_READ_AGAIN: std::time::Duration = std::time::Duration::from_secs(5);
/// Fading in and out (seconds), in this many steps (each a texture of its own while it fades).
const FADE_SECS: f32 = 0.16;
const FADE_STEPS: f32 = 6.0;

/// What the balloon shows and where (`seats` sets it each frame).
#[derive(Clone, Debug, PartialEq)]
pub struct Shown {
    pub seat: Seat,
    /// Lying on the bed: to sleep there, not to change seats (owner 2026-12-28).
    pub sleep: bool,
    /// The balloon's point from the eyes, and where they look (the truck's space, metres; a unit vector).
    pub at: [f64; 3],
    pub dir: [f64; 3],
    /// The key's name, and the game's language (two letters).
    pub key: String,
    pub language: String,
}

struct Show {
    /// The last balloon shown (kept while it fades out), and how far in it is (0..1).
    last: Option<Shown>,
    on: bool,
    alpha: f32,
    tick: Option<Instant>,
}

static STATE: Mutex<Show> = Mutex::new(Show { last: None, on: false, alpha: 0.0, tick: None });

/// The balloon to show now (none: it fades out).
pub fn set(next: Option<Shown>) {
    let mut state = STATE.lock().unwrap_or_else(|e| e.into_inner());
    state.on = next.is_some();
    if next.is_some() {
        state.last = next;
    }
}

/// Where it goes, in the game's language: (the line over, the place).
fn words(seat: Seat, sleep: bool, language: &str) -> (&'static str, &'static str) {
    if sleep {
        return match language {
            "pt" => ("Deitar e", "dormir"),
            "es" => ("Acostarse y", "dormir"),
            _ => ("Lie down and", "sleep"),
        };
    }
    match (language, seat) {
        ("pt", Seat::Driver) => ("Ir para o", "banco do motorista"),
        ("pt", Seat::Passenger) => ("Ir para o", "banco do passageiro"),
        ("pt", Seat::Bed) => ("Ir para a", "cama"),
        ("es", Seat::Driver) => ("Ir al", "asiento del conductor"),
        ("es", Seat::Passenger) => ("Ir al", "asiento del acompañante"),
        ("es", Seat::Bed) => ("Ir a la", "cama"),
        (_, Seat::Driver) => ("Move to the", "driver's seat"),
        (_, Seat::Passenger) => ("Move to the", "passenger seat"),
        (_, Seat::Bed) => ("Move to the", "bed"),
    }
}

const BG: u32 = 0x221A14;
const RIM: u32 = 0xF8BD38;
const CAP: u32 = 0xF5F5F5;
const CAP_TEXT: u32 = 0x101010;
const TEXT: u32 = 0xFFFFFF;
const MUTED: u32 = 0xC8D0D8;

#[derive(Clone, Debug, PartialEq, Eq)]
struct PaintKey {
    seat: Seat,
    sleep: bool,
    key: String,
    language: String,
    height_px: u32,
    /// The fade's step (`FADE_STEPS` is full).
    step: u8,
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

/// The balloon's pixels (premultiplied BGRA): drawn twice as big, then each 2×2 averaged (smooth edges).
fn paint(key: &PaintKey) -> Option<(u32, u32, Vec<u8>)> {
    let em = ((key.height_px as f32) * 0.0145).clamp(11.0, 24.0) * 2.0;
    let pad = (em * 0.7).round() as i32;
    let gap = (em * 0.55).round() as i32;
    let tail = (em * 0.7).round() as i32;
    let rim = 4i32;
    let (over, place) = words(key.seat, key.sleep, &key.language);
    // SAFETY: GDI objects made, drawn into a DIB of our own, flushed, copied out and let go here.
    unsafe {
        let dc = CreateCompatibleDC(None);
        if dc.is_invalid() {
            return None;
        }
        let font = |size: f32, weight: i32| -> HFONT {
            CreateFontW(
                -(size.round() as i32),
                0,
                0,
                0,
                weight,
                0,
                0,
                0,
                DEFAULT_CHARSET,
                OUT_DEFAULT_PRECIS,
                CLIP_DEFAULT_PRECIS,
                ANTIALIASED_QUALITY,
                0,
                w!("Segoe UI"),
            )
        };
        let small = font(em * 0.72, FW_SEMIBOLD.0 as i32);
        let big = font(em * 1.05, FW_BOLD.0 as i32);
        let cap_font = font(em * 1.0, FW_BOLD.0 as i32);
        let measure = |f: HFONT, text: &[u16]| {
            SelectObject(dc, HGDIOBJ(f.0));
            let mut size = SIZE::default();
            let _ = GetTextExtentPoint32W(dc, text, &mut size);
            (size.cx, size.cy)
        };
        let (over_w, place_w, key_w) = (wide(over), wide(place), wide(&key.key));
        let (ow, oh) = measure(small, &over_w);
        let (pw, ph) = measure(big, &place_w);
        let (kw, kh) = measure(cap_font, &key_w);
        let cap_h = (kh as f32 * 1.35).round() as i32;
        let cap_w = (kw + (em * 0.7).round() as i32).max(cap_h);
        let text_w = ow.max(pw);
        let text_h = oh + ph;
        let body_h = text_h.max(cap_h) + pad * 2;
        let width = pad + cap_w + gap + text_w + pad;
        let height = body_h + tail;
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits: *mut c_void = std::ptr::null_mut();
        let Ok(bitmap) = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0) else {
            let _ = DeleteDC(dc);
            return None;
        };
        let old_bitmap = SelectObject(dc, HGDIOBJ(bitmap.0));
        let old_pen = SelectObject(dc, GetStockObject(NULL_PEN));
        std::ptr::write_bytes(bits as *mut u8, 0, (width * height * 4) as usize);
        let round = |l: i32, t: i32, r: i32, b: i32, radius: i32, color: u32| {
            let brush = CreateSolidBrush(COLORREF(color));
            let before = SelectObject(dc, HGDIOBJ(brush.0));
            let _ = RoundRect(dc, l, t, r + 1, b + 1, radius, radius);
            SelectObject(dc, before);
            let _ = DeleteObject(HGDIOBJ(brush.0));
        };
        let poly = |points: &[POINT], color: u32| {
            let brush = CreateSolidBrush(COLORREF(color));
            let before = SelectObject(dc, HGDIOBJ(brush.0));
            let _ = Polygon(dc, points);
            SelectObject(dc, before);
            let _ = DeleteObject(HGDIOBJ(brush.0));
        };
        let radius = (em * 1.2).round() as i32;
        round(0, 0, width, body_h, radius, RIM);
        round(rim, rim, width - rim, body_h - rim, radius - rim, BG);
        let (cx, half) = (width / 2, (tail as f32 * 0.8).round() as i32);
        poly(
            &[
                POINT { x: cx - half, y: body_h - rim },
                POINT { x: cx + half, y: body_h - rim },
                POINT { x: cx, y: height },
            ],
            RIM,
        );
        poly(
            &[
                POINT { x: cx - half + rim, y: body_h - rim - 1 },
                POINT { x: cx + half - rim, y: body_h - rim - 1 },
                POINT { x: cx, y: height - rim * 2 },
            ],
            BG,
        );
        // The key cap, then the words.
        let (cap_x, cap_y) = (pad, (body_h - cap_h) / 2);
        round(cap_x, cap_y, cap_x + cap_w, cap_y + cap_h, (em * 0.5).round() as i32, CAP);
        SetBkMode(dc, TRANSPARENT);
        SelectObject(dc, HGDIOBJ(cap_font.0));
        SetTextColor(dc, COLORREF(CAP_TEXT));
        let _ = TextOutW(dc, cap_x + (cap_w - kw) / 2, cap_y + (cap_h - kh) / 2, &key_w);
        let (tx, ty) = (pad + cap_w + gap, (body_h - text_h) / 2);
        SelectObject(dc, HGDIOBJ(small.0));
        SetTextColor(dc, COLORREF(MUTED));
        let _ = TextOutW(dc, tx, ty, &over_w);
        SelectObject(dc, HGDIOBJ(big.0));
        SetTextColor(dc, COLORREF(TEXT));
        let _ = TextOutW(dc, tx, ty + oh, &place_w);
        let _ = GdiFlush();
        let raw = std::slice::from_raw_parts(bits as *const u8, (width * height * 4) as usize).to_vec();
        SelectObject(dc, old_pen);
        SelectObject(dc, old_bitmap);
        let _ = DeleteObject(HGDIOBJ(bitmap.0));
        for f in [small, big, cap_font] {
            let _ = DeleteObject(HGDIOBJ(f.0));
        }
        let _ = DeleteDC(dc);
        let fade = f32::from(key.step) / FADE_STEPS;
        Some(downsample(&raw, width as usize, height as usize, 0.94 * fade))
    }
}

/// Half the size, each 2×2 averaged, as premultiplied BGRA: what GDI drew (on black) opaque, `alpha` over all.
fn downsample(raw: &[u8], width: usize, height: usize, alpha: f32) -> (u32, u32, Vec<u8>) {
    let (w, h) = (width / 2, height / 2);
    let mut out = vec![0u8; w * h * 4];
    for y in 0..h {
        for x in 0..w {
            let mut sum = [0f32; 4];
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                let p = &raw[((y * 2 + dy) * width + x * 2 + dx) * 4..][..4];
                if p[0] != 0 || p[1] != 0 || p[2] != 0 {
                    for c in 0..3 {
                        sum[c] += f32::from(p[c]);
                    }
                    sum[3] += 255.0;
                }
            }
            let px = &mut out[(y * w + x) * 4..][..4];
            for c in 0..4 {
                px[c] = (sum[c] / 4.0 * alpha).round().clamp(0.0, 255.0) as u8;
            }
        }
    }
    (w as u32, h as u32, out)
}

/// The game's vertical field of view (degrees) in its options (`uset g_fov "72"`), if there and sensible.
fn fov_of(config: &str) -> Option<f64> {
    config.lines().find_map(|line| {
        let mut words = line.split_whitespace();
        (words.next() == Some("uset") && words.next() == Some("g_fov"))
            .then(|| words.next()?.trim_matches('"').parse::<f64>().ok())
            .flatten()
            .filter(|v| (FOV_Y_LEAST..=FOV_Y_MOST).contains(v))
    })
}

/// The cab camera's vertical field of view (radians), the game's (read again every few seconds).
pub(crate) fn fov_y() -> f64 {
    if let Some(drawn) = crate::float_screen::cab_fov_y() {
        return drawn;
    }
    static READ: std::sync::Mutex<Option<(std::time::Instant, f64)>> = std::sync::Mutex::new(None);
    let mut read = READ.lock().unwrap_or_else(|e| e.into_inner());
    let now = std::time::Instant::now();
    match *read {
        Some((when, fov)) if now.saturating_duration_since(when) < FOV_READ_AGAIN => fov,
        _ => {
            let fov = crate::log::game_documents()
                .and_then(|dir| std::fs::read_to_string(dir.join("config.cfg")).ok())
                .and_then(|config| fov_of(&config))
                .unwrap_or(FOV_Y_DEFAULT)
                .to_radians();
            *read = Some((now, fov));
            fov
        }
    }
}

/// Where the balloon's point is on the screen (pixels), if in front of the eyes.
fn project(at: [f64; 3], dir: [f64; 3], width: f32, height: f32) -> Option<(f32, f32)> {
    project_with(at, dir, width, height, fov_y())
}

pub(crate) fn project_with(at: [f64; 3], dir: [f64; 3], width: f32, height: f32, fov_y: f64) -> Option<(f32, f32)> {
    let right = {
        let r = [-dir[2], 0.0, dir[0]];
        let len = (r[0] * r[0] + r[2] * r[2]).sqrt();
        if len < 1e-6 {
            return None;
        }
        [r[0] / len, 0.0, r[2] / len]
    };
    let up = [
        right[1] * dir[2] - right[2] * dir[1],
        right[2] * dir[0] - right[0] * dir[2],
        right[0] * dir[1] - right[1] * dir[0],
    ];
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let (z, x, y) = (dot(at, dir), dot(at, right), dot(at, up));
    if z < 0.15 {
        return None;
    }
    let tan_y = (fov_y / 2.0).tan();
    let tan_x = tan_y * f64::from(width / height.max(1.0));
    let (nx, ny) = ((x / (z * tan_x)) as f32, (y / (z * tan_y)) as f32);
    Some(((nx * 0.5 + 0.5) * width, (0.5 - ny * 0.5) * height))
}

struct Cached {
    key: PaintKey,
    format: DXGI_FORMAT,
    size: (u32, u32),
    view: ID3D11ShaderResourceView,
}

struct Renderer {
    device: ID3D11Device,
    quad: Quad,
    cached: Option<Cached>,
}

// SAFETY: used only on the game's render thread (`Present`), behind the mutex.
unsafe impl Send for Renderer {}

static DRAWING: Mutex<Option<Result<Renderer, ()>>> = Mutex::new(None);
static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();

/// Draws the balloon, fading, on each presented frame.
///
/// # Safety
/// `swapchain` is the game's live swap chain, on the render thread inside `Present`.
pub unsafe fn on_present(swapchain: *mut c_void) {
    let (shown, alpha) = {
        let mut state = STATE.lock().unwrap_or_else(|e| e.into_inner());
        let now = Instant::now();
        let dt = state.tick.map_or(0.0, |t| now.duration_since(t).as_secs_f32().min(0.1));
        state.tick = Some(now);
        let step = dt / FADE_SECS;
        state.alpha = if state.on { (state.alpha + step).min(1.0) } else { (state.alpha - step).max(0.0) };
        if state.alpha <= 0.0 {
            state.last = None;
        }
        (state.last.clone(), state.alpha)
    };
    let Some(shown) = shown else { return };
    if crate::telemetry::paused() || crate::bridge::phone_out() {
        return;
    }
    // SAFETY: the live swap chain on the game's render thread (the caller's contract).
    unsafe {
        let Some(swapchain) = IDXGISwapChain::from_raw_borrowed(&swapchain) else { return };
        let Ok(device) = swapchain.GetDevice::<ID3D11Device>() else { return };
        let mut guard = DRAWING.lock().unwrap_or_else(|e| e.into_inner());
        if matches!(&*guard, Some(Ok(r)) if r.device != device) {
            *guard = None;
        }
        if guard.is_none() {
            *guard = Some(
                Quad::new(&device)
                    .map(|quad| Renderer { device: device.clone(), quad, cached: None })
                    .map_err(|e| log!("seat balloon: couldn't make its quad: {e}")),
            );
        }
        let Some(Ok(renderer)) = guard.as_mut() else { return };
        let Ok(back) = swapchain.GetBuffer::<ID3D11Texture2D>(0) else { return };
        let mut desc = D3D11_TEXTURE2D_DESC::default();
        back.GetDesc(&mut desc);
        drop(back);
        let (sw, sh) = (desc.Width as f32, desc.Height as f32);
        let format = view_format(desc.Format);
        let Some((sx, sy)) = project(shown.at, shown.dir, sw, sh) else { return };
        let key = PaintKey {
            seat: shown.seat,
            sleep: shown.sleep,
            key: shown.key,
            language: shown.language,
            height_px: desc.Height,
            step: (alpha * FADE_STEPS).ceil().clamp(1.0, FADE_STEPS) as u8,
        };
        if renderer.cached.as_ref().is_none_or(|c| c.key != key || c.format != format) {
            let Some((w, h, pixels)) = paint(&key) else { return };
            match crate::hints::upload(&device, w, h, &pixels, format) {
                Ok(view) => renderer.cached = Some(Cached { key, format, size: (w, h), view }),
                Err(e) => {
                    log!("seat balloon: texture upload failed: {e}");
                    return;
                }
            }
        }
        let Some(tex) = &renderer.cached else { return };
        let t = START.get_or_init(Instant::now).elapsed().as_secs_f32();
        let bob = (t * 3.2).sin() * sh * 0.004;
        let (bw, bh) = (tex.size.0 as f32, tex.size.1 as f32);
        // Its tail's tip on the point, kept on the screen.
        let left = (sx - bw / 2.0).clamp(sw * 0.02, (sw - bw - sw * 0.02).max(sw * 0.02));
        let top = (sy - bh + bob).clamp(sh * 0.04, (sh - bh - sh * 0.08).max(sh * 0.04));
        let rect =
            [left / sw * 2.0 - 1.0, 1.0 - top / sh * 2.0, (left + bw) / sw * 2.0 - 1.0, 1.0 - (top + bh) / sh * 2.0];
        let Ok(context) = device.GetImmediateContext() else { return };
        if let Err(e) = renderer.quad.draw(&renderer.device, &context, swapchain, &tex.view, rect) {
            log!("seat balloon: draw failed: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_point_looked_at_is_the_screens_middle_and_one_to_the_right_is_right_of_it() {
        let ahead = [0.0, 0.0, -1.0];
        let (x, y) = project_with([0.0, 0.0, -2.0], ahead, 1920.0, 1080.0, 1.2).unwrap();
        assert!((x - 960.0).abs() < 0.5 && (y - 540.0).abs() < 0.5);
        let (x, y) = project_with([0.3, 0.2, -2.0], ahead, 1920.0, 1080.0, 1.2).unwrap();
        assert!(x > 960.0 && y < 540.0);
        // Behind the eyes: not drawn.
        assert!(project_with([0.0, 0.0, 2.0], ahead, 1920.0, 1080.0, 1.2).is_none());
        // Looking right (+x), a point there is in the middle.
        let (x, _) = project_with([2.0, 0.0, 0.0], [1.0, 0.0, 0.0], 1920.0, 1080.0, 1.2).unwrap();
        assert!((x - 960.0).abs() < 0.5);
    }

    #[test]
    fn the_field_of_view_is_the_games_and_a_wider_one_draws_nearer_the_middle() {
        assert_eq!(fov_of("uset g_lang \"pt_br\"\r\nuset g_fov \"65\"\r\n"), Some(65.0));
        assert_eq!(fov_of("uset g_fov 80\n"), Some(80.0));
        assert_eq!(fov_of("uset g_fov \"1000\"\n"), None);
        assert_eq!(fov_of("uset g_fps 1"), None);
        let ahead = [0.0, 0.0, -1.0];
        let (_, narrow) = project_with([0.0, 0.3, -1.0], ahead, 1920.0, 1080.0, 50f64.to_radians()).unwrap();
        let (_, wide) = project_with([0.0, 0.3, -1.0], ahead, 1920.0, 1080.0, 72f64.to_radians()).unwrap();
        assert!(narrow < wide && wide < 540.0);
    }

    #[test]
    fn the_balloon_paints_in_each_language_and_fades() {
        for (seat, language) in [(Seat::Passenger, "pt"), (Seat::Bed, "es"), (Seat::Driver, "en")] {
            let full = PaintKey { seat, sleep: seat == Seat::Bed, key: "E".into(), language: language.into(), height_px: 1080, step: 6 };
            let (w, h, pixels) = paint(&full).expect("it paints");
            assert!(w > 80 && h > 30 && pixels.len() == (w * h * 4) as usize);
            let most = pixels.chunks_exact(4).map(|p| p[3]).max().unwrap();
            assert!(most > 230);
            let (_, _, faint) = paint(&PaintKey { step: 1, ..full }).unwrap();
            assert!(faint.chunks_exact(4).map(|p| p[3]).max().unwrap() < 60);
        }
    }

    #[test]
    fn downsampling_averages_and_premultiplies() {
        // A 2×2 of one white pixel and three black: a quarter covered.
        let mut raw = vec![0u8; 16];
        raw[..4].copy_from_slice(&[255, 255, 255, 0]);
        let (w, h, out) = downsample(&raw, 2, 2, 1.0);
        assert_eq!((w, h), (1, 1));
        assert_eq!(out, vec![64, 64, 64, 64]);
    }
}
