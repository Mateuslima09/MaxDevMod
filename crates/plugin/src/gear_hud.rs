//! Live Gearbox HUD (Câmbio) drawn directly in D3D11 over the game, matching `brake_hud.rs`.
//!
//! Displays:
//! - Current gear (`N`, `R`, `R1`..`R4`, `1`..`18`) in large smooth SDF vector digits + split tag (`1L`..`8H`, `C1`/`C2`)
//! - Current gearbox Range (**CAIXA**: `CX 1 BAIXA`, `CX 2 ALTA`, `CRAWLER`, or `DIRETA`)
//! - Current Splitter state (**SPLIT**: `L REDUZIDA` vs `H NORMAL`, or `SIMPLES`)
//! - Optional live RPM shift bar + shifter mode badge (`H-SHIFT`, `SEQ`, `AUTO`, `ARC`)
//!
//! Painted on the CPU only when the displayed values or size change, and drawn via [`HudQuad`].
//! Fully configurable live from the phone's `Câmbio` app (`HostBlock::gear_hud`): on/off, corner,
//! fine X/Y screen offset, size preset + fine scale %, opacity %, RPM bar toggle, and on-foot visibility.

use std::ffi::c_void;
use std::sync::Mutex;
use std::sync::atomic::Ordering;
use std::time::Instant;

use westplay_shared::{GearboxSnapshot, ShifterKind, unpack_gear_hud};
use windows::Win32::Graphics::Direct3D11::{
    D3D11_TEXTURE2D_DESC, ID3D11Device, ID3D11ShaderResourceView, ID3D11Texture2D,
};
use windows::Win32::Graphics::Dxgi::IDXGISwapChain;
use windows::core::Interface;

use crate::hud::HudQuad;
use crate::{bridge, log};

/// Base HUD height as fraction of screen height by size preset (`small`, `medium`, `large`).
const HEIGHTS: [f32; 3] = [0.082, 0.110, 0.142];
const ASPECT_WITH_RPM: f32 = 2.35;
const ASPECT_COMPACT: f32 = 2.52;
const MARGIN: f32 = 0.025;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Shown {
    gear: i32,
    gb: GearboxSnapshot,
    rpm_step: u8, // 0..=40 quantized RPM ratio so bar updates smoothly without per-frame repaint spam
    show_rpm: bool,
    width: u32,
    height: u32,
}

struct Drawing {
    device: ID3D11Device,
    quad: HudQuad,
    painted: Option<(Shown, ID3D11ShaderResourceView)>,
}

// SAFETY: accessed only on the game's D3D11 render thread under `DRAWING` mutex.
unsafe impl Send for Drawing {}

static DRAWING: Mutex<Option<Drawing>> = Mutex::new(None);
static STARTED: Mutex<Option<Instant>> = Mutex::new(None);

/// Compact 5×7 bitmap font (high 5 bits per row) for crisp labels and badges.
fn glyph(ch: char) -> [u8; 7] {
    match ch {
        '0' => [0x70, 0x88, 0x98, 0xa8, 0xc8, 0x88, 0x70],
        '1' => [0x20, 0x60, 0x20, 0x20, 0x20, 0x20, 0x70],
        '2' => [0x70, 0x88, 0x08, 0x10, 0x20, 0x40, 0xf8],
        '3' => [0xf8, 0x10, 0x20, 0x10, 0x08, 0x88, 0x70],
        '4' => [0x10, 0x30, 0x50, 0x90, 0xf8, 0x10, 0x10],
        '5' => [0xf8, 0x80, 0xf0, 0x08, 0x08, 0x88, 0x70],
        '6' => [0x30, 0x40, 0x80, 0xf0, 0x88, 0x88, 0x70],
        '7' => [0xf8, 0x08, 0x10, 0x20, 0x40, 0x40, 0x40],
        '8' => [0x70, 0x88, 0x88, 0x70, 0x88, 0x88, 0x70],
        '9' => [0x70, 0x88, 0x88, 0x78, 0x08, 0x10, 0x60],
        'A' => [0x70, 0x88, 0x88, 0xf8, 0x88, 0x88, 0x88],
        'B' => [0xf0, 0x88, 0x88, 0xf0, 0x88, 0x88, 0xf0],
        'C' => [0x70, 0x88, 0x80, 0x80, 0x80, 0x88, 0x70],
        'D' => [0xe0, 0x90, 0x88, 0x88, 0x88, 0x90, 0xe0],
        'E' => [0xf8, 0x80, 0x80, 0xf0, 0x80, 0x80, 0xf8],
        'F' => [0xf8, 0x80, 0x80, 0xf0, 0x80, 0x80, 0x80],
        'G' => [0x70, 0x88, 0x80, 0x98, 0x88, 0x88, 0x70],
        'H' => [0x88, 0x88, 0x88, 0xf8, 0x88, 0x88, 0x88],
        'I' => [0x70, 0x20, 0x20, 0x20, 0x20, 0x20, 0x70],
        'L' => [0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0xf8],
        'M' => [0x88, 0xd8, 0xa8, 0xa8, 0x88, 0x88, 0x88],
        'N' => [0x88, 0xc8, 0xa8, 0x98, 0x88, 0x88, 0x88],
        'O' => [0x70, 0x88, 0x88, 0x88, 0x88, 0x88, 0x70],
        'P' => [0xf0, 0x88, 0x88, 0xf0, 0x80, 0x80, 0x80],
        'Q' => [0x70, 0x88, 0x88, 0x88, 0xa8, 0x90, 0x68],
        'R' => [0xf0, 0x88, 0x88, 0xf0, 0xa0, 0x90, 0x88],
        'S' => [0x78, 0x80, 0x80, 0x70, 0x08, 0x08, 0xf0],
        'T' => [0xf8, 0x20, 0x20, 0x20, 0x20, 0x20, 0x20],
        'U' => [0x88, 0x88, 0x88, 0x88, 0x88, 0x88, 0x70],
        'V' => [0x88, 0x88, 0x88, 0x88, 0x88, 0x50, 0x20],
        'W' => [0x88, 0x88, 0x88, 0xa8, 0xa8, 0xd8, 0x88],
        'X' => [0x88, 0x88, 0x50, 0x20, 0x50, 0x88, 0x88],
        'Z' => [0xf8, 0x08, 0x10, 0x20, 0x40, 0x80, 0xf8],
        '-' => [0x00, 0x00, 0x00, 0xf8, 0x00, 0x00, 0x00],
        '/' => [0x08, 0x08, 0x10, 0x20, 0x40, 0x80, 0x80],
        _ => [0; 7],
    }
}

/// Premultiplied BGRA pixel buffer (`width` × `height`).
struct Canvas {
    width: u32,
    height: u32,
    pixels: Vec<u8>,
}

impl Canvas {
    fn new(width: u32, height: u32) -> Self {
        Self { width, height, pixels: vec![0; (width * height * 4) as usize] }
    }

    fn blend(&mut self, x: i32, y: i32, rgb: [u8; 3], alpha: f32) {
        if x < 0 || y < 0 || x >= self.width as i32 || y >= self.height as i32 || alpha <= 0.0 {
            return;
        }
        let i = ((y as u32 * self.width + x as u32) * 4) as usize;
        let a = alpha.min(1.0);
        let p = &mut self.pixels[i..i + 4];
        for (k, c) in [rgb[2], rgb[1], rgb[0]].into_iter().enumerate() {
            p[k] = (f32::from(c) * a + f32::from(p[k]) * (1.0 - a)).round() as u8;
        }
        p[3] = (255.0 * a + f32::from(p[3]) * (1.0 - a)).round() as u8;
    }

    fn fill(&mut self, rgb: [u8; 3], alpha: f32, bounds: [f32; 4], distance: impl Fn(f32, f32) -> f32) {
        let [x0, y0, x1, y1] = bounds;
        for y in (y0.floor() as i32 - 1)..=(y1.ceil() as i32 + 1) {
            for x in (x0.floor() as i32 - 1)..=(x1.ceil() as i32 + 1) {
                let d = distance(x as f32 + 0.5, y as f32 + 0.5);
                let coverage = (0.5 - d).clamp(0.0, 1.0);
                self.blend(x, y, rgb, alpha * coverage);
            }
        }
    }

    /// Draws antialiased crisp text centered horizontally on `cx`, top at `top`.
    fn text_center(&mut self, text: &str, cx: f32, top: f32, scale: f32, rgb: [u8; 3], alpha: f32) {
        let count = text.chars().count() as f32;
        if count <= 0.0 {
            return;
        }
        let left = cx - (count * 6.0 - 1.0) * scale / 2.0;
        self.text_left(text, left, top, scale, rgb, alpha);
    }

    /// Draws antialiased crisp text starting at `left`, top at `top`.
    fn text_left(&mut self, text: &str, left: f32, top: f32, scale: f32, rgb: [u8; 3], alpha: f32) {
        for (n, ch) in text.chars().enumerate() {
            let rows = glyph(ch);
            for (row, bits) in rows.iter().enumerate() {
                for col in 0..5 {
                    if bits & (0x80 >> col) != 0 {
                        let x = left + (n as f32 * 6.0 + col as f32) * scale;
                        let y = top + row as f32 * scale;
                        self.fill(rgb, alpha, [x, y, x + scale, y + scale], |px, py| {
                            let dx = (px - (x + scale / 2.0)).abs() - scale / 2.0;
                            let dy = (py - (y + scale / 2.0)).abs() - scale / 2.0;
                            dx.max(dy)
                        });
                    }
                }
            }
        }
    }

    /// Draws a smooth rounded capsule stroke from `a` to `b` with half-thickness `r` (for crisp big gear numerals).
    fn capsule(&mut self, a: [f32; 2], b: [f32; 2], r: f32, rgb: [u8; 3], alpha: f32) {
        let x0 = a[0].min(b[0]) - r - 1.0;
        let y0 = a[1].min(b[1]) - r - 1.0;
        let x1 = a[0].max(b[0]) + r + 1.0;
        let y1 = a[1].max(b[1]) + r + 1.0;
        self.fill(rgb, alpha, [x0, y0, x1, y1], |px, py| seg_dist([px, py], a, b) - r);
    }

    /// Draws a large smooth automotive vector glyph (`0..=9`, `N`, `R`, `C`) inside box `[x, y, w, h]`.
    fn big_char(&mut self, ch: char, x: f32, y: f32, w: f32, h: f32, stroke: f32, rgb: [u8; 3]) {
        let p = |ux: f32, uy: f32| [x + ux * w, y + uy * h];
        let segs: &[([f32; 2], [f32; 2])] = match ch {
            '0' => &[
                ([0.15, 0.08], [0.85, 0.08]),
                ([0.85, 0.08], [0.85, 0.92]),
                ([0.85, 0.92], [0.15, 0.92]),
                ([0.15, 0.92], [0.15, 0.08]),
            ],
            '1' => &[([0.28, 0.22], [0.58, 0.08]), ([0.58, 0.08], [0.58, 0.92]), ([0.26, 0.92], [0.86, 0.92])],
            '2' => &[
                ([0.15, 0.08], [0.85, 0.08]),
                ([0.85, 0.08], [0.85, 0.48]),
                ([0.85, 0.48], [0.15, 0.48]),
                ([0.15, 0.48], [0.15, 0.92]),
                ([0.15, 0.92], [0.85, 0.92]),
            ],
            '3' => &[
                ([0.15, 0.08], [0.85, 0.08]),
                ([0.85, 0.08], [0.85, 0.92]),
                ([0.22, 0.50], [0.85, 0.50]),
                ([0.15, 0.92], [0.85, 0.92]),
            ],
            '4' => &[
                ([0.15, 0.08], [0.15, 0.52]),
                ([0.15, 0.52], [0.85, 0.52]),
                ([0.82, 0.08], [0.82, 0.92]),
            ],
            '5' => &[
                ([0.85, 0.08], [0.15, 0.08]),
                ([0.15, 0.08], [0.15, 0.48]),
                ([0.15, 0.48], [0.85, 0.48]),
                ([0.85, 0.48], [0.85, 0.92]),
                ([0.85, 0.92], [0.15, 0.92]),
            ],
            '6' => &[
                ([0.85, 0.08], [0.15, 0.08]),
                ([0.15, 0.08], [0.15, 0.92]),
                ([0.15, 0.92], [0.85, 0.92]),
                ([0.85, 0.92], [0.85, 0.50]),
                ([0.85, 0.50], [0.15, 0.50]),
            ],
            '7' => &[([0.15, 0.08], [0.85, 0.08]), ([0.85, 0.08], [0.46, 0.92])],
            '8' => &[
                ([0.15, 0.08], [0.85, 0.08]),
                ([0.85, 0.08], [0.85, 0.92]),
                ([0.85, 0.92], [0.15, 0.92]),
                ([0.15, 0.92], [0.15, 0.08]),
                ([0.15, 0.50], [0.85, 0.50]),
            ],
            '9' => &[
                ([0.85, 0.50], [0.15, 0.50]),
                ([0.15, 0.50], [0.15, 0.08]),
                ([0.15, 0.08], [0.85, 0.08]),
                ([0.85, 0.08], [0.85, 0.92]),
                ([0.85, 0.92], [0.18, 0.92]),
            ],
            'N' => &[([0.14, 0.92], [0.14, 0.08]), ([0.14, 0.08], [0.86, 0.92]), ([0.86, 0.92], [0.86, 0.08])],
            'R' => &[
                ([0.15, 0.92], [0.15, 0.08]),
                ([0.15, 0.08], [0.78, 0.08]),
                ([0.78, 0.08], [0.85, 0.28]),
                ([0.85, 0.28], [0.78, 0.50]),
                ([0.78, 0.50], [0.15, 0.50]),
                ([0.48, 0.50], [0.86, 0.92]),
            ],
            'C' => &[
                ([0.85, 0.14], [0.22, 0.08]),
                ([0.22, 0.08], [0.14, 0.26]),
                ([0.14, 0.26], [0.14, 0.74]),
                ([0.14, 0.74], [0.22, 0.92]),
                ([0.22, 0.92], [0.85, 0.86]),
            ],
            _ => &[],
        };
        for &(a, b) in segs {
            self.capsule(p(a[0], a[1]), p(b[0], b[1]), stroke, rgb, 1.0);
        }
    }

    fn big_text_center(&mut self, text: &str, cx: f32, top: f32, char_w: f32, char_h: f32, stroke: f32, rgb: [u8; 3]) {
        let chars: Vec<char> = text.chars().collect();
        if chars.is_empty() {
            return;
        }
        let gap = char_w * 0.24;
        let total_w = chars.len() as f32 * char_w + (chars.len().saturating_sub(1)) as f32 * gap;
        let mut x = cx - total_w * 0.5;
        for ch in chars {
            self.big_char(ch, x, top, char_w, char_h, stroke, rgb);
            x += char_w + gap;
        }
    }
}

fn seg_dist(p: [f32; 2], a: [f32; 2], b: [f32; 2]) -> f32 {
    let pax = p[0] - a[0];
    let pay = p[1] - a[1];
    let bax = b[0] - a[0];
    let bay = b[1] - a[1];
    let len2 = (bax * bax + bay * bay).max(1e-6);
    let h = ((pax * bax + pay * bay) / len2).clamp(0.0, 1.0);
    (pax - bax * h).hypot(pay - bay * h)
}

fn round_rect(px: f32, py: f32, [x0, y0, x1, y1]: [f32; 4], r: f32) -> f32 {
    let (cx, cy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
    let (hx, hy) = ((x1 - x0) / 2.0 - r, (y1 - y0) / 2.0 - r);
    let (qx, qy) = ((px - cx).abs() - hx, (py - cy).abs() - hy);
    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r
}

/// Primary big gear label (`N`, `R`, `R1`..`R4`, `1`..`18`).
pub fn main_gear_label(gear: i32, reverse_gears: u8) -> String {
    if gear == 0 {
        String::from("N")
    } else if gear < 0 {
        if reverse_gears <= 1 {
            String::from("R")
        } else {
            format!("R{}", -gear)
        }
    } else {
        format!("{gear}")
    }
}

/// Authentic truck split/crawler notation shown right below the big gear number (`1L`, `4H`, `C1`, `NEUTRO`, `RE`, `6M`).
pub fn sub_gear_label(gear: i32, gb: GearboxSnapshot) -> String {
    if gear == 0 {
        return String::from("NEUTRO");
    }
    if gear < 0 {
        let r = (-gear) as u8;
        if gb.reverse_gears >= 2 {
            let suffix = if gb.split_high { 'H' } else { 'L' };
            return format!("R{}{}", (r + 1) / 2, suffix);
        }
        return String::from("RE");
    }
    let g = gear as u8;
    match gb.forward_gears {
        14 => {
            if g <= 2 {
                format!("C{g}")
            } else {
                let adj = g - 2;
                let base = (adj + 1) / 2;
                let suf = if adj % 2 == 1 { 'L' } else { 'H' };
                format!("{base}{suf}")
            }
        }
        18 => {
            if g <= 2 {
                if g == 1 { String::from("CL") } else { String::from("CH") }
            } else {
                let adj = g - 2;
                let base = (adj + 1) / 2;
                let suf = if adj % 2 == 1 { 'L' } else { 'H' };
                format!("{base}{suf}")
            }
        }
        13 => {
            if g == 1 {
                String::from("LOW")
            } else if g <= 5 {
                format!("{}M", g - 1)
            } else {
                let adj = g - 6;
                let base = 5 + adj / 2;
                let suf = if adj % 2 == 0 { 'L' } else { 'H' };
                format!("{base}{suf}")
            }
        }
        12 | 16 => {
            let base = (g + 1) / 2;
            let suf = if g % 2 == 1 { 'L' } else { 'H' };
            format!("{base}{suf}")
        }
        _ if gb.has_split => {
            let base = (g + 1) / 2;
            let suf = if gb.split_high { 'H' } else { 'L' };
            format!("{base}{suf}")
        }
        _ => format!("{}M", gb.forward_gears.max(g)),
    }
}

fn shifter_badge(shifter: ShifterKind) -> &'static str {
    match shifter {
        ShifterKind::HShifter => "H-SHIFT",
        ShifterKind::Sequential => "SEQ",
        ShifterKind::Automatic => "AUTO",
        ShifterKind::Arcade => "SIMP",
    }
}

/// Paints the full Gear HUD into an antialiased premultiplied BGRA [`Canvas`].
fn paint(shown: Shown) -> Canvas {
    let (w, h) = (shown.width as f32, shown.height as f32);
    let mut canvas = Canvas::new(shown.width, shown.height);
    let rpm_frac = f32::from(shown.rpm_step) / 40.0;
    let redline = rpm_frac >= 0.88;

    // 1) Frosted dark glass card + subtle outer rim (red-tinted near redline).
    let rad = (h * 0.16).max(6.0);
    canvas.fill([0x10, 0x11, 0x15], 0.80, [0.0, 0.0, w, h], |x, y| {
        round_rect(x, y, [0.5, 0.5, w - 0.5, h - 0.5], rad)
    });
    let rim_col = if redline { [0xff, 0x45, 0x3a] } else { [0xff, 0xff, 0xff] };
    let rim_alpha = if redline { 0.45 } else { 0.13 };
    canvas.fill(rim_col, rim_alpha, [0.0, 0.0, w, h], |x, y| {
        let d = round_rect(x, y, [1.0, 1.0, w - 1.0, h - 1.0], (rad - 0.5).max(3.0));
        d.abs() - 0.7
    });

    // Layout regions: top content area + optional RPM strip along bottom.
    let pad = (h * 0.085).max(4.0);
    let rpm_h = if shown.show_rpm { h * 0.19 } else { 0.0 };
    let body_top = pad;
    let body_bot = h - pad - rpm_h;
    let body_h = (body_bot - body_top).max(16.0);

    // 2) Left Gear Tile.
    let tile_x0 = pad;
    let tile_w = (w * 0.34).max(body_h * 0.88);
    let tile_x1 = tile_x0 + tile_w;
    let tile_rad = (body_h * 0.18).max(4.0);
    canvas.fill([0x1c, 0x1e, 0x24], 0.92, [tile_x0, body_top, tile_x1, body_bot], |x, y| {
        round_rect(x, y, [tile_x0, body_top, tile_x1, body_bot], tile_rad)
    });

    let gear_col = if shown.gear == 0 {
        [0xff, 0xd6, 0x0a] // amber Neutral
    } else if shown.gear < 0 {
        [0xff, 0x45, 0x3a] // red Reverse
    } else if redline {
        [0xff, 0x45, 0x3a] // shift redline
    } else if rpm_frac >= 0.76 {
        [0xff, 0x9f, 0x0a] // high-RPM shift warning
    } else {
        [0xff, 0xff, 0xff] // crisp white Drive
    };
    canvas.fill(gear_col, 0.28, [tile_x0, body_top, tile_x1, body_bot], |x, y| {
        let d = round_rect(x, y, [tile_x0 + 0.5, body_top + 0.5, tile_x1 - 0.5, body_bot - 0.5], tile_rad);
        d.abs() - 0.65
    });

    let gear_str = main_gear_label(shown.gear, shown.gb.reverse_gears);
    let digits = gear_str.chars().count();
    let digit_h = body_h * 0.52;
    let digit_w = if digits >= 2 { (tile_w * 0.34).min(digit_h * 0.64) } else { (tile_w * 0.44).min(digit_h * 0.68) };
    let stroke = (digit_h * 0.115).max(1.4);
    let tile_cx = (tile_x0 + tile_x1) * 0.5;
    canvas.big_text_center(&gear_str, tile_cx, body_top + body_h * 0.11, digit_w, digit_h, stroke, gear_col);

    // Split sub-tag underneath the big numeral (`6H`, `3L`, `C1`, `NEUTRO`, `RE`).
    let sub = sub_gear_label(shown.gear, shown.gb);
    let sub_scale = (body_h / 46.0).max(1.0);
    let sub_col = if shown.gear == 0 {
        [0xff, 0xd6, 0x0a]
    } else if shown.gear < 0 {
        [0xff, 0x69, 0x61]
    } else if shown.gb.crawler {
        [0xff, 0x9f, 0x0a]
    } else {
        [0x8e, 0xc5, 0xff]
    };
    canvas.text_center(&sub, tile_cx, body_bot - sub_scale * 8.6, sub_scale, sub_col, 0.95);

    // 3) Right Panel: Two clear status pills (Row 1 = CAIXA, Row 2 = REDUZIDA / NORMAL).
    let right_x0 = tile_x1 + pad * 0.9;
    let right_x1 = w - pad;
    let right_w = (right_x1 - right_x0).max(32.0);
    let row_gap = (body_h * 0.10).max(3.0);
    let row_h = (body_h - row_gap) * 0.5;
    let pill_rad = (row_h * 0.28).max(3.0);

    // Row 1: CAIXA (Range: BAIXA / ALTA / CRAWLER / DIRETA / RE).
    let (caixa_text, caixa_col, caixa_arrow_up) = if shown.gb.crawler {
        ("CRAWLER", [0xff, 0x9f, 0x0a], None)
    } else if shown.gb.has_range {
        if shown.gb.range_high {
            ("CX 2 ALTA", [0x2e, 0xcc, 0x71], Some(true))
        } else {
            ("CX 1 BAIXA", [0x3a, 0x8d, 0xff], Some(false))
        }
    } else if shown.gear < 0 {
        ("RE", [0xff, 0x45, 0x3a], None)
    } else {
        ("DIRETA", [0x8e, 0x8e, 0x93], None)
    };

    // Row 2: SPLIT (Reduzida vs Normal).
    let (split_text, split_col, split_high) = if shown.gb.has_split {
        if shown.gb.split_high {
            ("H NORMAL", [0x30, 0xd1, 0x58], Some(true))
        } else {
            ("L REDUZIDA", [0xff, 0x9f, 0x0a], Some(false))
        }
    } else {
        ("SIMPLES", [0x8e, 0x8e, 0x93], None)
    };

    let rows = [
        (body_top, "CAIXA", caixa_text, caixa_col, caixa_arrow_up),
        (body_top + row_h + row_gap, "SPLIT", split_text, split_col, split_high),
    ];

    let lbl_scale = (row_h / 24.0).max(1.0);
    let pill_scale = (row_h / 19.5).max(1.0);

    for (ry0, caption, val_text, accent, dir_up) in rows {
        let ry1 = ry0 + row_h;
        // Subtle tinted pill background + colored border.
        canvas.fill(accent, 0.16, [right_x0, ry0, right_x1, ry1], |x, y| {
            round_rect(x, y, [right_x0, ry0, right_x1, ry1], pill_rad)
        });
        canvas.fill(accent, 0.52, [right_x0, ry0, right_x1, ry1], |x, y| {
            let d = round_rect(x, y, [right_x0 + 0.5, ry0 + 0.5, right_x1 - 0.5, ry1 - 0.5], pill_rad);
            d.abs() - 0.65
        });

        // Glowing indicator dot / arrow on the left of each pill.
        let dot_cx = right_x0 + row_h * 0.42;
        let dot_cy = (ry0 + ry1) * 0.5;
        let dot_r = (row_h * 0.18).max(2.2);
        match dir_up {
            Some(true) => {
                // Up chevron (Caixa Alta / Normal)
                let s = dot_r * 1.1;
                let st = (dot_r * 0.48).max(1.0);
                canvas.capsule([dot_cx - s, dot_cy + s * 0.45], [dot_cx, dot_cy - s * 0.55], st, accent, 1.0);
                canvas.capsule([dot_cx, dot_cy - s * 0.55], [dot_cx + s, dot_cy + s * 0.45], st, accent, 1.0);
            }
            Some(false) => {
                // Down chevron (Caixa Baixa / Reduzida)
                let s = dot_r * 1.1;
                let st = (dot_r * 0.48).max(1.0);
                canvas.capsule([dot_cx - s, dot_cy - s * 0.45], [dot_cx, dot_cy + s * 0.55], st, accent, 1.0);
                canvas.capsule([dot_cx, dot_cy + s * 0.55], [dot_cx + s, dot_cy - s * 0.45], st, accent, 1.0);
            }
            None => {
                canvas.fill(accent, 1.0, [dot_cx - dot_r, dot_cy - dot_r, dot_cx + dot_r, dot_cy + dot_r], |x, y| {
                    (x - dot_cx).hypot(y - dot_cy) - dot_r
                });
            }
        }

        // Caption ("CAIXA" / "SPLIT") and value ("CX 2 ALTA" / "L REDUZIDA").
        let text_x = right_x0 + row_h * 0.78;
        let cap_w = (caption.chars().count() as f32 * 6.0) * lbl_scale;
        let avail_w = (right_x1 - text_x - pad * 0.4).max(12.0);
        // If wide enough, render caption left-aligned on top and value bold centered/left below — or single line if tiny.
        if row_h >= 24.0 && avail_w >= cap_w {
            let cap_y = ry0 + row_h * 0.14;
            let val_y = ry0 + row_h * 0.48;
            let val_s = (pill_scale * 0.86)
                .min(avail_w / ((val_text.chars().count() as f32 * 6.0).max(1.0)))
                .max(1.0);
            canvas.text_left(caption, text_x, cap_y, (lbl_scale * 0.72).max(1.0), [0xae, 0xb4, 0xbe], 0.90);
            canvas.text_left(val_text, text_x, val_y, val_s, [0xff, 0xff, 0xff], 1.0);
        } else {
            let val_s = pill_scale
                .min(avail_w / ((val_text.chars().count() as f32 * 6.0).max(1.0)))
                .max(1.0);
            let val_y = dot_cy - val_s * 3.5;
            canvas.text_left(val_text, text_x, val_y, val_s, [0xff, 0xff, 0xff], 1.0);
        }
    }

    // 4) Optional Bottom RPM Bar + Shifter Mode Badge (`H-SHIFT` / `SEQ` / `AUTO`).
    if shown.show_rpm {
        let strip_top = body_bot + pad * 0.55;
        let strip_bot = h - pad * 0.75;
        let strip_cy = (strip_top + strip_bot) * 0.5;
        let mode_str = shifter_badge(shown.gb.shifter);
        let mode_scale = (h / 74.0).max(1.0);
        let mode_w = (mode_str.chars().count() as f32 * 6.0) * mode_scale;
        let bar_x0 = pad;
        let bar_x1 = (w - pad - mode_w - pad * 0.7).max(bar_x0 + 20.0);
        let bar_h = ((strip_bot - strip_top) * 0.52).max(3.5);
        let bar_y0 = strip_cy - bar_h * 0.5;
        let bar_y1 = strip_cy + bar_h * 0.5;
        let bar_r = bar_h * 0.5;

        // Track background.
        canvas.fill([0x28, 0x2b, 0x33], 0.95, [bar_x0, bar_y0, bar_x1, bar_y1], |x, y| {
            round_rect(x, y, [bar_x0, bar_y0, bar_x1, bar_y1], bar_r)
        });

        // Filled RPM bar: green eco -> amber shift -> red redline.
        let fill_w = (bar_x1 - bar_x0) * rpm_frac.clamp(0.0, 1.0);
        if fill_w >= 1.5 {
            let fx1 = bar_x0 + fill_w;
            let bar_col = if rpm_frac >= 0.85 {
                [0xff, 0x3b, 0x30]
            } else if rpm_frac >= 0.66 {
                [0xff, 0xb8, 0x00]
            } else {
                [0x30, 0xd1, 0x58]
            };
            canvas.fill(bar_col, 1.0, [bar_x0, bar_y0, fx1, bar_y1], |x, y| {
                round_rect(x, y, [bar_x0, bar_y0, fx1, bar_y1], bar_r.min(fill_w * 0.5))
            });
        }

        // Mode badge on the right of the RPM bar.
        let mode_x = bar_x1 + pad * 0.65;
        canvas.text_left(mode_str, mode_x, strip_cy - mode_scale * 3.5, mode_scale, [0x9e, 0xa5, 0xb0], 0.90);
    }

    let _ = right_w;
    canvas
}

/// Computes clip-space quad `[left, top, right, bottom]` for the chosen corner, fine `%` offsets, and pixel size,
/// clamping cleanly inside screen bounds so the HUD can never be pushed off-screen.
fn place(screen_w: f32, screen_h: f32, corner: u8, offset_x: i8, offset_y: i8, (w, h): (f32, f32)) -> [f32; 4] {
    let margin = screen_h * MARGIN;
    let base_left = if corner & 1 == 0 { margin } else { screen_w - margin - w };
    let base_top = if corner & 2 == 0 { screen_h - margin - h } else { margin };
    let dx = (f32::from(offset_x) / 100.0) * screen_w;
    let dy = (f32::from(offset_y) / 100.0) * screen_h;
    let pad = 6.0;
    let max_left = (screen_w - w - pad).max(pad);
    let max_top = (screen_h - h - pad).max(pad);
    let left = (base_left + dx).clamp(pad, max_left);
    let top = (base_top + dy).clamp(pad, max_top);
    let x = |px: f32| px / screen_w * 2.0 - 1.0;
    let y = |py: f32| 1.0 - py / screen_h * 2.0;
    [x(left), y(top), x(left + w), y(top + h)]
}

/// Draws the Gear HUD over the frame during `Present` when enabled and driving.
///
/// # Safety
/// `swapchain` is the game's live swap chain, on its render thread, in `Present`.
pub unsafe fn on_present(swapchain: *mut c_void) {
    let Some(bridge) = bridge::get().filter(|_| bridge::host_alive()) else { return };
    let Some(cfg) = unpack_gear_hud(bridge.host.gear_hud.load(Ordering::Acquire)) else {
        *STARTED.lock().unwrap_or_else(|e| e.into_inner()) = None;
        return;
    };
    let Some(t) = bridge.plugin.telemetry.read() else { return };
    let driving = !t.paused && t.electric_enabled;
    let on_foot_ok = cfg.on_foot || !crate::character::walking();
    if !cfg.enabled || !driving || !on_foot_ok {
        *STARTED.lock().unwrap_or_else(|e| e.into_inner()) = None;
        return;
    }

    let gb = crate::telemetry::gearbox_snapshot();
    let rpm_limit = f32::from(gb.rpm_limit_100.max(18)) * 100.0;
    let rpm_frac = (t.engine_rpm / rpm_limit).clamp(0.0, 1.0);
    let rpm_step = (rpm_frac * 40.0).round().clamp(0.0, 40.0) as u8;

    // SAFETY: live swapchain on the game's render thread inside Present.
    unsafe {
        let Some(swapchain) = IDXGISwapChain::from_raw_borrowed(&swapchain) else { return };
        let Ok(device) = swapchain.GetDevice::<ID3D11Device>() else { return };
        let Ok(back) = swapchain.GetBuffer::<ID3D11Texture2D>(0) else { return };
        let mut desc = D3D11_TEXTURE2D_DESC::default();
        back.GetDesc(&mut desc);
        let (screen_w, screen_h) = (desc.Width as f32, desc.Height as f32);
        if screen_w < 64.0 || screen_h < 64.0 {
            return;
        }
        let base_h = HEIGHTS[usize::from(cfg.size.min(2))];
        let scale = f32::from(cfg.scale_pct) / 100.0;
        let height = (screen_h * (base_h * scale).clamp(0.045, 0.28)).round().max(32.0);
        let aspect = if cfg.show_rpm { ASPECT_WITH_RPM } else { ASPECT_COMPACT };
        let width = (height * aspect).round().max(72.0);

        let shown = Shown {
            gear: t.displayed_gear,
            gb,
            rpm_step,
            show_rpm: cfg.show_rpm,
            width: width as u32,
            height: height as u32,
        };

        let mut drawing = DRAWING.lock().unwrap_or_else(|e| e.into_inner());
        if drawing.as_ref().is_some_and(|d| d.device != device) {
            *drawing = None;
        }
        if drawing.is_none() {
            match HudQuad::new(&device) {
                Ok(quad) => *drawing = Some(Drawing { device: device.clone(), quad, painted: None }),
                Err(e) => {
                    log!("gear hud: can't be drawn: {e}");
                    return;
                }
            }
        }
        let Some(made) = drawing.as_mut() else { return };
        if made.painted.as_ref().is_none_or(|(was, _)| *was != shown) {
            let canvas = paint(shown);
            let format = crate::handset::view_format(desc.Format);
            match crate::hints::upload(&made.device, canvas.width, canvas.height, &canvas.pixels, format) {
                Ok(view) => made.painted = Some((shown, view)),
                Err(e) => {
                    log!("gear hud: not painted: {e}");
                    return;
                }
            }
        }
        let Some((_, view)) = made.painted.as_ref() else { return };
        let started = *STARTED.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(Instant::now);
        let since = started.elapsed().as_secs_f32();
        let mut opacity = (since / 0.2).min(1.0) * (f32::from(cfg.opacity_pct) / 100.0);
        if rpm_frac >= 0.92 && t.displayed_gear > 0 {
            opacity *= 0.80 + 0.20 * (since * 4.5 * std::f32::consts::TAU).cos().abs();
        }
        let rect = place(screen_w, screen_h, cfg.corner, cfg.offset_x, cfg.offset_y, (width, height));
        let Ok(context) = made.device.GetImmediateContext() else { return };
        if let Err(e) = made.quad.draw(&made.device, &context, swapchain, view, rect, opacity, None) {
            log!("gear hud: not drawn: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_gears_and_split_notation_across_transmissions() {
        let g12 = GearboxSnapshot {
            shifter: ShifterKind::HShifter,
            forward_gears: 12,
            reverse_gears: 2,
            has_range: true,
            range_high: true,
            has_split: true,
            split_high: false,
            crawler: false,
            slot: 3,
            rpm_limit_100: 25,
        };
        assert_eq!(main_gear_label(0, 2), "N");
        assert_eq!(main_gear_label(-1, 2), "R1");
        assert_eq!(main_gear_label(-1, 1), "R");
        assert_eq!(main_gear_label(11, 2), "11");
        assert_eq!(sub_gear_label(0, g12), "NEUTRO");
        assert_eq!(sub_gear_label(1, g12), "1L");
        assert_eq!(sub_gear_label(2, g12), "1H");
        assert_eq!(sub_gear_label(12, g12), "6H");

        let g14 = GearboxSnapshot { forward_gears: 14, crawler: true, ..g12 };
        assert_eq!(sub_gear_label(1, g14), "C1");
        assert_eq!(sub_gear_label(2, g14), "C2");
        assert_eq!(sub_gear_label(3, GearboxSnapshot { crawler: false, ..g14 }), "1L");
        assert_eq!(sub_gear_label(14, GearboxSnapshot { crawler: false, ..g14 }), "6H");
    }

    #[test]
    fn paints_rounded_glass_gear_tile_and_pills() {
        let gb = GearboxSnapshot {
            shifter: ShifterKind::HShifter,
            forward_gears: 12,
            reverse_gears: 2,
            has_range: true,
            range_high: true,
            has_split: true,
            split_high: false,
            crawler: false,
            slot: 4,
            rpm_limit_100: 25,
        };
        let canvas = paint(Shown { gear: 9, gb, rpm_step: 26, show_rpm: true, width: 280, height: 120 });
        assert_eq!(canvas.pixels.len(), 280 * 120 * 4);
        // Rounded corner transparent, interior glass opaque.
        assert_eq!(canvas.pixels[3], 0);
        let mid = ((60 * 280 + 140) * 4 + 3) as usize;
        assert!(canvas.pixels[mid] > 160);
    }

    #[test]
    fn place_respects_corners_offsets_and_clamps_inside_screen() {
        let [l0, t0, r0, b0] = place(1920.0, 1080.0, 1, 0, 0, (280.0, 120.0));
        assert!(l0 > 0.5 && b0 < -0.7 && r0 > l0 && t0 > b0);
        // Extreme negative/positive offset stays cleanly inside clip space (-1..1).
        let [l1, t1, r1, b1] = place(1920.0, 1080.0, 0, -50, 50, (280.0, 120.0));
        assert!(l1 >= -1.0 && r1 <= 1.0 && b1 >= -1.0 && t1 <= 1.0);
    }
}
