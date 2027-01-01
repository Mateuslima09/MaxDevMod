//! The wheel of gestures (owner 2026-12-24: "the small one at the side is better, it doesn't cover the person"): on foot,
//! G held opens it beside the person, the mouse moved toward a gesture picks it, G let go does it; the middle, or Esc,
//! cancels; a quick tap of G does the last one again. The view stays still while it's open (`character::look`'s mouse
//! comes here). The gestures themselves: `character::animation::Gesture`.

use std::ffi::c_void;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{COLORREF, SIZE};
use windows::Win32::Graphics::Direct3D11::{
    D3D11_TEXTURE2D_DESC, ID3D11Device, ID3D11ShaderResourceView, ID3D11Texture2D,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT;
use windows::Win32::Graphics::Dxgi::IDXGISwapChain;
use windows::Win32::Graphics::Gdi::{
    ANTIALIASED_QUALITY, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CLIP_DEFAULT_PRECIS, CreateCompatibleDC,
    CreateDIBSection, CreateFontW, DEFAULT_CHARSET, DIB_RGB_COLORS, DeleteDC, DeleteObject, FW_BOLD, FW_SEMIBOLD,
    GdiFlush, GetTextExtentPoint32W, HGDIOBJ, OUT_DEFAULT_PRECIS, SelectObject, SetBkMode, SetTextColor, TRANSPARENT,
    TextOutW,
};
use windows::core::{Interface, w};

use crate::handset::{Quad, view_format};
use crate::log;

/// How many gestures there are, clockwise from the top, in the animations' own order (`gestos.py`).
pub(crate) const GESTURES: usize = 10;
const PT: [&str; GESTURES] =
    ["Acenar", "Joinha", "Vem cá", "Bater palma", "Continência", "Rendido", "Mãos na cabeça", "Encostar", "Sentar", "Mijar"];
const ES: [&str; GESTURES] =
    ["Saludar", "Pulgar arriba", "Ven aquí", "Aplaudir", "Saludo militar", "Rendirse", "Manos en la cabeza", "Apoyarse", "Sentarse", "Orinar"];
const EN: [&str; GESTURES] =
    ["Wave", "Thumbs up", "Come here", "Clap", "Salute", "Hands up", "Hands on head", "Lean", "Sit", "Pee"];

/// How far the mouse goes at the most, and to leave the middle (its counts, `HELD` a part of them).
const FAR: f32 = 176.0;
const MIDDLE: f32 = 52.0;
const PER_COUNT: f32 = 0.7;
/// G let go sooner than this, the mouse not out of the middle: a tap, the last gesture again.
const TAP: Duration = Duration::from_millis(220);

#[derive(Clone, Copy, Debug, Default)]
struct Wheel {
    since: Option<Instant>,
    at: [f32; 2],
    /// Cancelled (Esc, or not to be had any more) with G still held: nothing until it's let go.
    off: bool,
    last: Option<usize>,
}

/// What letting G go asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Choice {
    Do(usize),
    /// A tap with no gesture done yet, or one going on (the caller ends it).
    Tap(Option<usize>),
}

impl Wheel {
    const NEW: Self = Self { since: None, at: [0.0; 2], off: false, last: None };

    fn picked(&self) -> Option<usize> {
        let [x, y] = self.at;
        if x.hypot(y) < MIDDLE {
            return None;
        }
        let step = std::f32::consts::TAU / GESTURES as f32;
        Some((x.atan2(-y) / step).round().rem_euclid(GESTURES as f32) as usize % GESTURES)
    }

    fn move_by(&mut self, dx: i32, dy: i32) {
        let to = [self.at[0] + dx as f32 * PER_COUNT, self.at[1] + dy as f32 * PER_COUNT];
        let far = to[0].hypot(to[1]);
        let k = if far > FAR { FAR / far } else { 1.0 };
        self.at = to.map(|v| v * k);
    }

    /// The frame's step: G `down`, the wheel to be had (`can`), Esc or the like (`cancel`).
    fn step(&mut self, down: bool, can: bool, cancel: bool, now: Instant) -> Option<Choice> {
        if !down {
            self.off = false;
            let since = self.since.take()?;
            if !can || cancel {
                return None;
            }
            let choice = match self.picked() {
                Some(which) => Some(Choice::Do(which)),
                None if now.duration_since(since) < TAP => Some(Choice::Tap(self.last)),
                None => None,
            };
            if let Some(Choice::Do(which)) = choice {
                self.last = Some(which);
            }
            return choice;
        }
        if !can || cancel {
            self.off = true;
            self.since = None;
        } else if self.since.is_none() && !self.off {
            self.since = Some(now);
            self.at = [0.0; 2];
        }
        None
    }
}

static WHEEL: Mutex<Wheel> = Mutex::new(Wheel::NEW);

fn wheel() -> std::sync::MutexGuard<'static, Wheel> {
    WHEEL.lock().unwrap_or_else(|e| e.into_inner())
}

/// Once a frame (`character::on_frame_end`): what G let go asks for, if it does.
pub(crate) fn frame(down: bool, can: bool, cancel: bool) -> Option<Choice> {
    wheel().step(down, can, cancel, Instant::now())
}

/// The mouse's movement, the wheel's while it's open (whether it is).
pub(crate) fn mouse(dx: i32, dy: i32) -> bool {
    let mut wheel = wheel();
    if wheel.since.is_none() {
        return false;
    }
    wheel.move_by(dx, dy);
    true
}

/// Whether Esc is the wheel's: open, or just cancelled with G still held (the game's menu isn't opened by it).
pub(crate) fn takes_escape() -> bool {
    let wheel = wheel();
    wheel.since.is_some() || wheel.off
}

/// The gesture the mouse is on, the wheel open (its animation is made ready).
pub(crate) fn aimed() -> Option<usize> {
    let wheel = wheel();
    wheel.since.and_then(|_| wheel.picked())
}

fn names() -> &'static [&'static str; GESTURES] {
    match crate::character::language() {
        "pt" => &PT,
        "es" => &ES,
        _ => &EN,
    }
}

/// How each gesture's little person stands: each arm's upper and lower angles (0 down, 90 out to its side, 180 up; the
/// left of the picture, then the right), and the right hand (0 none, 1 open, 2 the thumb up).
const POSES: [([f32; 2], [f32; 2], u8); GESTURES] = [
    ([8.0, 4.0], [112.0, 180.0], 1),
    ([8.0, 4.0], [42.0, 124.0], 2),
    ([8.0, 4.0], [62.0, 150.0], 1),
    ([14.0, -112.0], [14.0, -112.0], 0),
    ([8.0, 4.0], [102.0, -118.0], 0),
    ([140.0, 176.0], [140.0, 176.0], 0),
    ([118.0, -128.0], [118.0, -128.0], 0),
    ([24.0, -100.0], [24.0, -84.0], 0),
    // Drawn from the side, on the chair (`seated`).
    ([0.0; 2], [0.0; 2], SEATED),
    // From the side, the stream in front (`relieved`).
    ([0.0; 2], [0.0; 2], RELIEVED),
];

type Point = [f32; 2];

/// The one sitting, not standing (in place of its hand).
const SEATED: u8 = 3;
const RELIEVED: u8 = 4;

/// How far `p` is outside of the little person peeing, seen from the side: the body, and the arm with the stream's drops.
fn relieved(p: Point) -> (f32, f32) {
    let line = |a: Point, b: Point, half: f32| from_line(p, a, b) - half;
    let head = (p[0] + 9.0).hypot(p[1] + 23.0) - 9.0;
    let body = head.min(line([-11.0, -5.0], [-9.0, 14.0], 7.0)).min(line([-9.0, 14.0], [-10.0, 37.0], 5.0)).min(line([-10.0, 38.0], [-3.0, 38.0], 2.4));
    let arm = line([-11.0, -5.0], [-8.0, 8.0], 2.8).min(line([-8.0, 8.0], [2.0, 12.0], 2.6));
    let drops = [[8.0, 12.0], [14.0, 16.0], [18.5, 23.0], [21.0, 31.0], [22.5, 39.0]];
    (body, drops.iter().fold(arm, |least, d| least.min((p[0] - d[0]).hypot(p[1] - d[1]) - 2.3)))
}

/// How far `p` is outside of the little person sitting on the chair, seen from the side: the body, and the chair with the arm.
fn seated(p: Point) -> (f32, f32) {
    let line = |a: Point, b: Point, half: f32| from_line(p, a, b) - half;
    let head = (p[0] + 7.0).hypot(p[1] + 24.0) - 9.0;
    let legs = line([-8.0, 15.0], [13.0, 13.0], 5.0).min(line([13.0, 13.0], [16.0, 33.0], 4.0)).min(line([16.0, 35.0], [23.0, 35.0], 2.5));
    let body = head.min(line([-7.0, -6.0], [-9.0, 13.0], 7.0)).min(legs);
    let chair = line([-24.0, -4.0], [-16.0, 24.0], 1.8)
        .min(line([-16.0, 24.0], [8.0, 23.0], 1.8))
        .min(line([-14.0, 24.0], [-22.0, 38.0], 1.6))
        .min(line([2.0, 24.0], [6.0, 38.0], 1.6));
    let arm = line([-6.0, -4.0], [-3.0, 7.0], 2.8).min(line([-3.0, 7.0], [9.0, 6.0], 2.6));
    (body, chair.min(arm))
}

/// How far `p` is from the line from `a` to `b`.
fn from_line(p: Point, a: Point, b: Point) -> f32 {
    let (ab, ap) = ([b[0] - a[0], b[1] - a[1]], [p[0] - a[0], p[1] - a[1]]);
    let t = ((ap[0] * ab[0] + ap[1] * ab[1]) / (ab[0] * ab[0] + ab[1] * ab[1]).max(1e-6)).clamp(0.0, 1.0);
    (ap[0] - ab[0] * t).hypot(ap[1] - ab[1] * t)
}

/// How far `p` (in the little person's own units) is outside of it: its body and head, and its arms.
fn person(p: Point, (left, right, hand): ([f32; 2], [f32; 2], u8)) -> (f32, f32) {
    if hand == SEATED {
        return seated(p);
    }
    if hand == RELIEVED {
        return relieved(p);
    }
    // A torso narrower at the waist, and the head.
    let waist = ((p[1] - 1.0) / 36.0).clamp(0.0, 1.0);
    let half = 13.0 - 3.5 * waist;
    let (dx, dy) = (p[0].abs() - half, (p[1] - 18.0).abs() - 17.0);
    let torso = dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - 2.5;
    let body = torso.min(p[0].hypot(p[1] + 17.0) - 10.0);
    let mut arms = f32::MAX;
    for (side, arm, hand) in [(-1.0, left, 0), (1.0, right, hand)] {
        let go = |from: Point, angle: f32, far: f32| {
            let angle = angle.to_radians();
            [from[0] + side * angle.sin() * far, from[1] + angle.cos() * far]
        };
        let shoulder = [side * 13.0, 2.0];
        let elbow = go(shoulder, arm[0], 20.0);
        let wrist = go(elbow, arm[1], 19.0);
        arms = arms.min(from_line(p, shoulder, elbow) - 3.6).min(from_line(p, elbow, wrist) - 3.1);
        match hand {
            1 => {
                for turn in [-24.0, 0.0, 24.0] {
                    arms = arms.min(from_line(p, wrist, go(wrist, arm[1] + turn, 8.0)) - 1.4);
                }
            }
            2 => {
                arms = arms
                    .min((p[0] - wrist[0]).hypot(p[1] - wrist[1]) - 4.0)
                    .min(from_line(p, wrist, [wrist[0], wrist[1] - 10.0]) - 2.1);
            }
            _ => {}
        }
    }
    (body, arms)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct PaintKey {
    picked: Option<usize>,
    size: u32,
    names: *const &'static str,
}

// SAFETY: `names` only tells one static list from another, never read through.
unsafe impl Send for PaintKey {}

const RED: [f32; 3] = [215.0, 25.0, 32.0];
const DARK: [f32; 3] = [37.0, 40.0, 44.0];
const BLACK: [f32; 3] = [16.0, 16.0, 16.0];
const WHITE: [f32; 3] = [255.0, 255.0, 255.0];
const SILVER: [f32; 3] = [174.0, 180.0, 186.0];

/// The wheel's pixels (premultiplied BGRA), `size` to a side.
fn paint(size: u32, picked: Option<usize>, names: &[&str; GESTURES]) -> Vec<u8> {
    let n = size as usize;
    // The drawing's own units: 200 from the middle to the edge.
    let unit = 400.0 / size as f32;
    let covers = |outside: f32| (0.5 - outside / unit).clamp(0.0, 1.0);
    let step = std::f32::consts::TAU / GESTURES as f32;
    let mut out = vec![0u8; n * n * 4];
    for y in 0..n {
        for x in 0..n {
            let p = [(x as f32 + 0.5) * unit - 200.0, (y as f32 + 0.5) * unit - 200.0];
            let far = p[0].hypot(p[1]);
            if far > 197.0 {
                continue;
            }
            let (mut colour, mut alpha) = (BLACK, 0.0);
            let mut over = |to: [f32; 3], a: f32| {
                let all = a + alpha * (1.0 - a);
                if all > 0.0 {
                    for (c, t) in colour.iter_mut().zip(to) {
                        *c = (t * a + *c * alpha * (1.0 - a)) / all;
                    }
                }
                alpha = all;
            };
            if far < 76.0 {
                over(BLACK, 0.92 * covers(far - 74.0));
            } else {
                let turn = p[0].atan2(-p[1]).rem_euclid(std::f32::consts::TAU);
                let slot = (turn / step).round() as usize % GESTURES;
                let off = (turn - slot as f32 * step + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU)
                    - std::f32::consts::PI;
                // The slice, a gap to the next one on each side.
                let side = (step / 2.0 - off.abs()) * far - 2.0;
                let slice = covers((80.0 - far).max(far - 194.0).max(-side));
                let on = picked == Some(slot);
                over(if on { RED } else { DARK }, slice * if on { 0.97 } else { 0.86 });
                let middle = slot as f32 * step;
                let own = [(p[0] - 136.0 * middle.sin()) / 0.82, (p[1] + 136.0 * middle.cos() + 6.0) / 0.82];
                let (body, arms) = person(own, POSES[slot]);
                let cover = |outside: f32| covers(outside * 0.82) * slice;
                over(WHITE, cover(body));
                // The arms over the body, a thin line of the slice's colour around them.
                if body < 2.0 {
                    over(if on { RED } else { DARK }, cover(arms - 1.8));
                }
                over(WHITE, cover(arms));
            }
            let at = (y * n + x) * 4;
            for (k, c) in [colour[2], colour[1], colour[0]].into_iter().enumerate() {
                out[at + k] = (c * alpha).round().clamp(0.0, 255.0) as u8;
            }
            out[at + 3] = (alpha * 255.0).round() as u8;
        }
    }
    let (big, small) = match (picked, crate::character::language()) {
        (Some(which), "pt") => (names[which], "solte para fazer"),
        (Some(which), "es") => (names[which], "suelta para hacerlo"),
        (Some(which), _) => (names[which], "let go to do it"),
        (None, "pt" | "es") => ("Cancelar", if crate::character::language() == "pt" { "solte aqui" } else { "suelta aquí" }),
        (None, _) => ("Cancel", "let go here"),
    };
    // The middle's words, as big as they fit in it.
    write(&mut out, n, big, 21.0 / unit, 134.0 / unit, n as f32 / 2.0 - 5.0 / unit, FW_BOLD.0, WHITE);
    write(&mut out, n, small, 14.0 / unit, 120.0 / unit, n as f32 / 2.0 + 18.0 / unit, FW_SEMIBOLD.0, SILVER);
    out
}

/// `text` across the middle of the picture, at `y`, `em` high (less, not to be wider than `most`).
#[allow(clippy::too_many_arguments)]
fn write(out: &mut [u8], n: usize, text: &str, em: f32, most: f32, y: f32, weight: u32, colour: [f32; 3]) {
    let text: Vec<u16> = text.encode_utf16().collect();
    // SAFETY: GDI objects made, drawn into a DIB of our own, flushed, read and let go here.
    unsafe {
        let dc = CreateCompatibleDC(None);
        if dc.is_invalid() {
            return;
        }
        let font = |em: f32| {
            CreateFontW(
                -(em.round() as i32), 0, 0, 0, weight as i32, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS,
                CLIP_DEFAULT_PRECIS, ANTIALIASED_QUALITY, 0, w!("Segoe UI"),
            )
        };
        let mut made = font(em);
        let before = SelectObject(dc, HGDIOBJ(made.0));
        let mut size = SIZE::default();
        let _ = GetTextExtentPoint32W(dc, &text, &mut size);
        if size.cx as f32 > most {
            let smaller = font(em * most / size.cx as f32);
            SelectObject(dc, HGDIOBJ(smaller.0));
            let _ = DeleteObject(HGDIOBJ(made.0));
            made = smaller;
            let _ = GetTextExtentPoint32W(dc, &text, &mut size);
        }
        let (tw, th) = (size.cx.max(1), size.cy.max(1));
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: tw,
                biHeight: -th,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits: *mut c_void = std::ptr::null_mut();
        if let Ok(bitmap) = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0) {
            let old = SelectObject(dc, HGDIOBJ(bitmap.0));
            SetBkMode(dc, TRANSPARENT);
            SetTextColor(dc, COLORREF(0xFF_FFFF));
            let _ = TextOutW(dc, 0, 0, &text);
            let _ = GdiFlush();
            let raw = std::slice::from_raw_parts(bits as *const u8, (tw * th * 4) as usize);
            let (left, top) = ((n as i32 - tw) / 2, y.round() as i32 - th / 2);
            for ty in 0..th {
                for tx in 0..tw {
                    let (x, y) = (left + tx, top + ty);
                    if x < 0 || y < 0 || x >= n as i32 || y >= n as i32 {
                        continue;
                    }
                    // White on black: how much of the pixel the letter covers.
                    let a = f32::from(raw[((ty * tw + tx) * 4 + 1) as usize]) / 255.0;
                    let px = &mut out[(y as usize * n + x as usize) * 4..][..4];
                    for (k, to) in [colour[2], colour[1], colour[0], 255.0].into_iter().enumerate() {
                        px[k] = (to * a + f32::from(px[k]) * (1.0 - a)).round() as u8;
                    }
                }
            }
            SelectObject(dc, old);
            let _ = DeleteObject(HGDIOBJ(bitmap.0));
        }
        SelectObject(dc, before);
        let _ = DeleteObject(HGDIOBJ(made.0));
        let _ = DeleteDC(dc);
    }
}

struct Renderer {
    device: ID3D11Device,
    quad: Quad,
    cached: Option<(PaintKey, DXGI_FORMAT, ID3D11ShaderResourceView)>,
}

// SAFETY: used only on the game's render thread (`Present`), behind the mutex.
unsafe impl Send for Renderer {}

static DRAWING: Mutex<Option<Result<Renderer, ()>>> = Mutex::new(None);

/// Draws the wheel, while it's open, on each presented frame.
///
/// # Safety
/// `swapchain` is the game's live swap chain, on the render thread inside `Present`.
pub unsafe fn on_present(swapchain: *mut c_void) {
    let picked = {
        let wheel = wheel();
        if wheel.since.is_none() {
            return;
        }
        wheel.picked()
    };
    if crate::telemetry::paused() {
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
                    .map_err(|e| log!("gestures' wheel: couldn't make its quad: {e}")),
            );
        }
        let Some(Ok(renderer)) = guard.as_mut() else { return };
        let Ok(back) = swapchain.GetBuffer::<ID3D11Texture2D>(0) else { return };
        let mut desc = D3D11_TEXTURE2D_DESC::default();
        back.GetDesc(&mut desc);
        drop(back);
        let (sw, sh) = (desc.Width as f32, desc.Height as f32);
        let format = view_format(desc.Format);
        let Ok(context) = device.GetImmediateContext() else { return };
        let names = names();
        let key = PaintKey { picked, size: ((sh * 0.36) as u32).clamp(220, 760), names: names.as_ptr() };
        if renderer.cached.as_ref().is_none_or(|(was, as_, _)| *was != key || *as_ != format) {
            match crate::hints::upload(&device, key.size, key.size, &paint(key.size, picked, names), format) {
                Ok(view) => renderer.cached = Some((key, format, view)),
                Err(e) => {
                    log!("gestures' wheel: texture upload failed: {e}");
                    return;
                }
            }
        }
        let Some((_, _, view)) = &renderer.cached else { return };
        // Beside the person, at their right.
        let size = key.size as f32;
        let (left, top) = ((sw * 0.70 - size / 2.0).round(), ((sh - size) / 2.0).round());
        let rect = [
            left / sw * 2.0 - 1.0,
            1.0 - top / sh * 2.0,
            (left + size) / sw * 2.0 - 1.0,
            1.0 - (top + size) / sh * 2.0,
        ];
        if let Err(e) = renderer.quad.draw(&renderer.device, &context, swapchain, view, rect) {
            log!("gestures' wheel: draw failed: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mouse_picks_a_gesture_and_the_middle_cancels() {
        let now = Instant::now();
        let late = now + Duration::from_secs(1);
        let mut wheel = Wheel::NEW;
        for (way, which) in [((0, -200), 0), ((200, -200), 1), ((200, -40), 2), ((20, 200), 5), ((-200, 60), 7), ((-200, -20), 8), ((-200, -200), 9)] {
            assert_eq!(wheel.step(true, true, false, now), None);
            wheel.move_by(way.0, way.1);
            assert_eq!(wheel.picked(), Some(which), "{way:?}");
            assert_eq!(wheel.step(false, true, false, late), Some(Choice::Do(which)));
        }
        // The middle: nothing after a while, the last one again with a tap.
        wheel.step(true, true, false, now);
        assert_eq!(wheel.step(false, true, false, late), None);
        wheel.step(true, true, false, now);
        wheel.move_by(20, 10);
        assert_eq!(wheel.step(false, true, false, now + Duration::from_millis(100)), Some(Choice::Tap(Some(9))));
        // Far out one way, back the other: straight to that side.
        wheel.step(true, true, false, now);
        wheel.move_by(5000, 0);
        wheel.move_by(-600, -40);
        assert_eq!(wheel.picked(), Some(8));
        // Cancelled, G still held: nothing until it's let go and held again.
        assert_eq!(wheel.step(true, true, true, now), None);
        assert_eq!(wheel.step(true, true, false, now), None);
        assert!(wheel.since.is_none());
        assert_eq!(wheel.step(false, true, false, late), None);
        wheel.step(true, true, false, now);
        assert!(wheel.since.is_some());
    }

    #[test]
    fn the_wheel_paints() {
        for picked in [None, Some(0), Some(6), Some(8)] {
            let size = 389;
            let pixels = paint(size, picked, &PT);
            assert_eq!(pixels.len(), (size * size * 4) as usize);
            assert!(pixels.chunks_exact(4).all(|p| p[..3].iter().all(|c| *c <= p[3].saturating_add(1))), "premultiplied");
            assert_eq!(pixels[3], 0, "the corner clear");
            // To see it: MAXDEV_RODA=<file> writes the pixels after the width and height.
            if let Ok(path) = std::env::var("MAXDEV_RODA") {
                let bytes = [&size.to_le_bytes()[..], &size.to_le_bytes()[..], &pixels].concat();
                std::fs::write(format!("{path}{}", picked.map_or(GESTURES, |p| p)), bytes).unwrap();
            }
        }
    }
}
