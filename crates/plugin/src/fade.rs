//! The screen faded to black and back, over the whole game (owner 2026-11-19: run over by a car on foot, "a blink on
//! the screen, a loading, and the person back beside the truck"): [`start`] it, the moment it's all black
//! ([`covered`]) is when what's behind it changes, then it clears. Drawn last on each presented frame with the HUD's
//! own quad (`hud::HudQuad`), a black texture over the whole back buffer.

use std::ffi::c_void;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use windows::Win32::Graphics::Direct3D11::{D3D11_TEXTURE2D_DESC, ID3D11Device, ID3D11ShaderResourceView, ID3D11Texture2D};
use windows::Win32::Graphics::Dxgi::IDXGISwapChain;
use windows::core::Interface;

use windows::Win32::Foundation::{COLORREF, RECT};
use windows::Win32::Graphics::Gdi::{
    ANTIALIASED_QUALITY, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CLIP_DEFAULT_PRECIS, CreateCompatibleDC, CreateDIBSection,
    CreateFontW, DEFAULT_CHARSET, DIB_RGB_COLORS, DT_CENTER, DT_SINGLELINE, DT_VCENTER, DeleteDC, DeleteObject, DrawTextW,
    FW_SEMIBOLD, GdiFlush, HGDIOBJ, OUT_DEFAULT_PRECIS, SelectObject, SetBkMode, SetTextColor, TRANSPARENT,
};
use windows::core::w;

use crate::hud::HudQuad;
use crate::log;

/// Darkening, black, clearing (seconds from the start): long blackout (run over) and quick blink (entering cab).
const DARK_IN: Duration = Duration::from_millis(250);
const BLACK_FOR: Duration = Duration::from_millis(550);
const CLEAR_IN: Duration = Duration::from_millis(400);

const BLINK_IN: Duration = Duration::from_millis(140);
const BLINK_BLACK: Duration = Duration::from_millis(90);
const BLINK_OUT: Duration = Duration::from_millis(220);

#[derive(Clone, Copy)]
struct Profile {
    dark_in: Duration,
    black_for: Duration,
    clear_in: Duration,
}

const BLACKOUT: Profile = Profile { dark_in: DARK_IN, black_for: BLACK_FOR, clear_in: CLEAR_IN };
const BLINK: Profile = Profile { dark_in: BLINK_IN, black_for: BLINK_BLACK, clear_in: BLINK_OUT };

static STARTED: Mutex<Option<(Instant, Profile)>> = Mutex::new(None);

/// Starts a full blackout fade (none while one runs).
pub fn start() {
    let mut started = STARTED.lock().unwrap_or_else(|e| e.into_inner());
    if started.is_none() {
        *started = Some((Instant::now(), BLACKOUT));
    }
}

/// Starts a brief dark eye-blink across a camera transition (none while another fade runs).
pub fn blink() {
    let mut started = STARTED.lock().unwrap_or_else(|e| e.into_inner());
    if started.is_none() {
        *started = Some((Instant::now(), BLINK));
    }
}

/// Called each frame while the screen has to stay black (the cab still loading): the blink that runs, or one begun now,
/// doesn't clear till it's no longer called.
pub fn stay_dark() {
    let mut started = STARTED.lock().unwrap_or_else(|e| e.into_inner());
    *started = Some(kept_dark(*started, Instant::now()));
}

fn kept_dark(started: Option<(Instant, Profile)>, now: Instant) -> (Instant, Profile) {
    match started {
        None => (now, BLINK),
        Some((at, profile)) => (at.max(now.checked_sub(profile.dark_in).unwrap_or(at)), profile),
    }
}

/// How dark at `since` the start (0 clear, 1 black); `None` once done.
fn darkness(since: Duration, profile: Profile) -> Option<f32> {
    let black_at = profile.dark_in;
    let clear_at = profile.dark_in + profile.black_for;
    let done_at = clear_at + profile.clear_in;
    if since < black_at {
        Some(since.as_secs_f32() / profile.dark_in.as_secs_f32())
    } else if since < clear_at {
        Some(1.0)
    } else if since < done_at {
        Some(1.0 - (since - clear_at).as_secs_f32() / profile.clear_in.as_secs_f32())
    } else {
        None
    }
}

/// Words over the black, while it lasts ("Taking a shower..."), as a loading's; `None`: none.
pub fn say(words: Option<&'static str>) {
    *SAID.lock().unwrap_or_else(|e| e.into_inner()) = words;
}

static SAID: Mutex<Option<&'static str>> = Mutex::new(None);

/// The words' picture, its size (pixels).
const WORDS: (i32, i32) = (1024, 128);

/// `text` in white on black, in the middle of [`WORDS`] (blue, green, red, alpha).
fn painted(text: &str) -> Option<Vec<u8>> {
    let (width, height) = WORDS;
    // SAFETY: GDI objects made, drawn into a DIB of its own, copied out and let go here.
    unsafe {
        let dc = CreateCompatibleDC(None);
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
        let font = CreateFontW(
            -64,
            0,
            0,
            0,
            FW_SEMIBOLD.0 as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            ANTIALIASED_QUALITY,
            0,
            w!("Segoe UI"),
        );
        let (old_bitmap, old_font) = (SelectObject(dc, HGDIOBJ(bitmap.0)), SelectObject(dc, HGDIOBJ(font.0)));
        SetBkMode(dc, TRANSPARENT);
        SetTextColor(dc, COLORREF(0x00ff_ffff));
        let mut words: Vec<u16> = text.encode_utf16().collect();
        let mut all = RECT { left: 0, top: 0, right: width, bottom: height };
        DrawTextW(dc, &mut words, &mut all, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
        let _ = GdiFlush();
        let mut pixels = std::slice::from_raw_parts(bits as *const u8, (width * height * 4) as usize).to_vec();
        pixels.chunks_exact_mut(4).for_each(|p| p[3] = 255);
        SelectObject(dc, old_font);
        SelectObject(dc, old_bitmap);
        let _ = DeleteObject(HGDIOBJ(font.0));
        let _ = DeleteObject(HGDIOBJ(bitmap.0));
        let _ = DeleteDC(dc);
        Some(pixels)
    }
}

/// Whether the screen is all black now (what's behind may change unseen).
pub fn covered() -> bool {
    STARTED
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .is_some_and(|(at, profile)| darkness(at.elapsed(), profile).is_some_and(|d| d >= 1.0))
}

struct Drawing {
    device: ID3D11Device,
    quad: HudQuad,
    black: ID3D11ShaderResourceView,
    /// The last words said, painted.
    words: Option<(&'static str, ID3D11ShaderResourceView)>,
}

// SAFETY: used only on the game's render thread, through the mutex.
unsafe impl Send for Drawing {}

static DRAWING: Mutex<Option<Drawing>> = Mutex::new(None);

/// Draws the fade over the frame, if one runs.
///
/// # Safety
/// `swapchain` is the game's live swap chain, on its render thread, in `Present`.
pub unsafe fn on_present(swapchain: *mut c_void) {
    let opacity = {
        let mut started = STARTED.lock().unwrap_or_else(|e| e.into_inner());
        let Some((at, profile)) = *started else { return };
        match darkness(at.elapsed(), profile) {
            Some(d) => d,
            None => {
                *started = None;
                return;
            }
        }
    };
    // SAFETY: the caller's contract: the live swap chain on the render thread.
    unsafe {
        let Some(swapchain) = IDXGISwapChain::from_raw_borrowed(&swapchain) else { return };
        let Ok(device) = swapchain.GetDevice::<ID3D11Device>() else { return };
        let mut drawing = DRAWING.lock().unwrap_or_else(|e| e.into_inner());
        if drawing.as_ref().is_some_and(|d| d.device != device) {
            *drawing = None;
        }
        if drawing.is_none() {
            let Ok(back) = swapchain.GetBuffer::<ID3D11Texture2D>(0) else { return };
            let mut desc = D3D11_TEXTURE2D_DESC::default();
            back.GetDesc(&mut desc);
            let format = crate::handset::view_format(desc.Format);
            let made = HudQuad::new(&device).and_then(|quad| {
                let black = crate::hints::upload(&device, 1, 1, &[0, 0, 0, 255], format)?;
                Ok(Drawing { device: device.clone(), quad, black, words: None })
            });
            match made {
                Ok(made) => *drawing = Some(made),
                Err(e) => {
                    log!("fade: can't be drawn: {e}");
                    return;
                }
            }
        }
        let Some(made) = drawing.as_mut() else { return };
        let Ok(context) = made.device.GetImmediateContext() else { return };
        // The whole back buffer (the quad's corners in clip space, top left first).
        if let Err(e) = made.quad.draw(&made.device, &context, swapchain, &made.black, [-1.0, 1.0, 1.0, -1.0], opacity, None) {
            log!("fade: not drawn: {e}");
        }
        let said = *SAID.lock().unwrap_or_else(|e| e.into_inner());
        let Some(said) = said.filter(|_| opacity >= 1.0) else { return };
        let Ok(back) = swapchain.GetBuffer::<ID3D11Texture2D>(0) else { return };
        let mut desc = D3D11_TEXTURE2D_DESC::default();
        back.GetDesc(&mut desc);
        if made.words.as_ref().is_none_or(|(words, _)| *words != said) {
            let format = crate::handset::view_format(desc.Format);
            made.words = painted(said)
                .and_then(|pixels| crate::hints::upload(&device, WORDS.0 as u32, WORDS.1 as u32, &pixels, format).ok())
                .map(|view| (said, view));
        }
        if let Some((_, words)) = &made.words {
            // A twelfth of the screen's height, in the middle.
            let high = 1.0 / 12.0;
            let wide = high * WORDS.0 as f32 / WORDS.1 as f32 * desc.Height as f32 / desc.Width.max(1) as f32;
            let _ = made.quad.draw(&made.device, &context, swapchain, words, [-wide, high, wide, -high], 1.0, None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_are_painted_in_the_middle() {
        let pixels = painted("Tomando banho...").unwrap();
        let lit = |x: i32| (0..WORDS.1).any(|y| pixels[((y * WORDS.0 + x) * 4) as usize] > 128);
        let (first, last) = ((0..WORDS.0).find(|&x| lit(x)).unwrap(), (0..WORDS.0).rfind(|&x| lit(x)).unwrap());
        assert!(first > 100 && (first + last - WORDS.0).abs() < 20, "{first} {last}");
    }

    #[test]
    fn darkens_holds_black_and_clears() {
        assert_eq!(darkness(Duration::ZERO, BLACKOUT), Some(0.0));
        assert_eq!(darkness(DARK_IN, BLACKOUT), Some(1.0));
        assert_eq!(darkness(DARK_IN + BLACK_FOR / 2, BLACKOUT), Some(1.0));
        assert!(darkness(DARK_IN + BLACK_FOR + CLEAR_IN / 2, BLACKOUT).is_some_and(|d| (d - 0.5).abs() < 0.01));
        assert_eq!(darkness(DARK_IN + BLACK_FOR + CLEAR_IN, BLACKOUT), None);
        assert_eq!(darkness(BLINK_IN, BLINK), Some(1.0));
        assert_eq!(darkness(BLINK_IN + BLINK_BLACK + BLINK_OUT, BLINK), None);
    }

    #[test]
    fn stays_black_while_asked_and_clears_after() {
        let start = Instant::now();
        let mut fade = None;
        for ms in (0..3_000).step_by(33) {
            let now = start + Duration::from_millis(ms);
            fade = Some(kept_dark(fade, now));
            let (at, profile) = fade.unwrap();
            assert!(ms < 140 || darkness(now - at, profile) == Some(1.0), "{ms}");
        }
        let (at, profile) = fade.unwrap();
        assert_eq!(darkness(start + Duration::from_millis(3_500) - at, profile), None);
    }
}
