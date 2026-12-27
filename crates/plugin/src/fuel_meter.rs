//! The pump's meter over the game while the tank is filled on foot (owner 2026-11-12: "a little panel like the ones at
//! the pump, the litres going in and the price, going up as it fills"): the game's own panel at the pump is kept
//! from the screen then (`character::refuel`), so this one says what it said, in WestPlay's look.
//!
//! The game thread says what's there (`set`, from `refuel`): the fuel gone in and the pump's price, read from the
//! game's own panel as it makes it (`character::notice`); the render thread paints it (GDI) when it changes and draws
//! it at the screen's top right, as the key hints bar is drawn (`hints`).

use std::ffi::c_void;
use std::sync::Mutex;

use windows::Win32::Foundation::{COLORREF, SIZE};
use windows::Win32::Graphics::Direct3D11::{
    D3D11_TEXTURE2D_DESC, ID3D11Device, ID3D11ShaderResourceView, ID3D11Texture2D,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT;
use windows::Win32::Graphics::Dxgi::IDXGISwapChain;
use windows::Win32::Graphics::Gdi::{
    ANTIALIASED_QUALITY, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CLIP_DEFAULT_PRECIS, CreateCompatibleDC,
    CreateDIBSection, CreateFontW, DEFAULT_CHARSET, DIB_RGB_COLORS, DeleteDC, DeleteObject, GdiFlush,
    GetTextExtentPoint32W, HGDIOBJ, OUT_DEFAULT_PRECIS, SelectObject, SetBkMode, SetTextColor, TRANSPARENT, TextOutW,
};
use windows::core::{Interface, w};

use crate::handset::{Quad, view_format};
use crate::log;

/// Visual operating state of the fuel pump meter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MeterMode {
    /// Player is in Refueling Mode with nozzle inserted, ready to pump (Enter not held).
    Ready,
    /// Player is actively holding Enter and pumping fuel into the tank.
    Pumping,
    /// Tank reached full while still inside Refueling Mode.
    Full,
    /// Finished filling (held briefly when no attendant bill is pending).
    Done,
    /// Finished filling, amount still owed to the attendant.
    Owed,
}

/// What the meter shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reading {
    /// The fuel gone in, in the game's unit (litres, or gallons in the American game).
    pub amount: f32,
    /// The pump's price for one of that unit, as the game's panel said it (`None`: not heard).
    pub price: Option<f32>,
    pub gallons: bool,
    /// Current tank fill ratio `0.0..=1.0` (`< 0.0` if capacity unknown).
    pub tank_fill: f32,
    /// Operating state driving the header band colour, badge text, and control hint footer.
    pub mode: MeterMode,
}

/// What's there now (rounded as it's shown: a change to it is a new picture), and a count of its changes.
static NOW: Mutex<(u64, Option<Reading>)> = Mutex::new((0, None));

/// What the meter shows now (`None`: nothing), the game thread.
pub fn set(reading: Option<Reading>) {
    // Rounded as shown, so a picture isn't painted again each frame for what looks the same.
    // (Done/Owed/Full, to the hundredth: as the phone's bill says it.)
    let reading = reading.map(|r| {
        let steps = match r.mode {
            MeterMode::Pumping => 10.0,
            _ => 100.0,
        };
        let fill = if r.tank_fill < 0.0 {
            -1.0
        } else {
            (r.tank_fill.clamp(0.0, 1.0) * 200.0).round() / 200.0
        };
        Reading { amount: (r.amount * steps).round() / steps, tank_fill: fill, ..r }
    });
    let mut now = NOW.lock().unwrap_or_else(|e| e.into_inner());
    if now.1 != reading {
        now.0 += 1;
        now.1 = reading;
    }
}

/// Its look, as a real pump's head (owner 2026-12-26: "a more realistic and beautiful panel"): a painted metal casing
/// with its brand and a status lamp, a black glass front with backlit liquid-crystal windows (the unlit segments faint,
/// the lit ones throwing a little shadow on the back), the fuel's plate, the tank as a row of lamps, and the keys.
const LETTERS_OF_SCREEN: f32 = 0.0142;
const TOP_GAP_OF_SCREEN: f32 = 0.10;
/// (At the left: the phone comes out at the right, owner 2026-11-12, "it's over the phone".)
const LEFT_GAP_OF_SCREEN: f32 = 0.018;
/// Its colours (red, green, blue).
type Rgb = [f32; 3];
const fn rgb(hex: u32) -> Rgb {
    [(hex >> 16 & 255) as f32 / 255.0, (hex >> 8 & 255) as f32 / 255.0, (hex & 255) as f32 / 255.0]
}
const CASE_TOP: Rgb = rgb(0x4a4f57);
const CASE_LOW: Rgb = rgb(0x23262b);
const ACCENT: Rgb = rgb(0xf4a51c);
const GLASS_TOP: Rgb = rgb(0x17191d);
const GLASS_LOW: Rgb = rgb(0x08090b);
const LCD_LIGHT: Rgb = rgb(0xd3e2c6);
const LCD_EDGE: Rgb = rgb(0x9fb598);
const INK: Rgb = rgb(0x11170f);
const PRINT: Rgb = rgb(0xe9ecef);
const DIM: Rgb = rgb(0xa9b0b8);
const PLATE: Rgb = rgb(0xffc62b);
const WHITE: Rgb = [1.0; 3];
const BLACK: Rgb = [0.0; 3];

/// The money's sign: dollars in the American game, reais in Portuguese (the owner's game shows R$), else euros.
pub fn money_sign(language: &str, gallons: bool) -> &'static str {
    match (gallons, language) {
        (true, _) => "$",
        (false, "pt") => "R$",
        _ => "€",
    }
}

/// One of the pump's windows: its label, the unit beside the digits, the digits' cells (whole, decimals), their
/// value (`None`: not known, dashes), and how tall its digits are (of the letters).
struct Window {
    label: String,
    unit: String,
    cells: (usize, usize),
    value: Option<f32>,
    tall: f32,
}

/// The status lamp's colour.
fn lamp(mode: MeterMode) -> Rgb {
    match mode {
        MeterMode::Ready => rgb(0xffb52e),
        MeterMode::Pumping | MeterMode::Full => rgb(0x3ee06a),
        MeterMode::Done => rgb(0x9aa3ad),
        MeterMode::Owed => rgb(0xff5a3c),
    }
}

/// The keys and what they do now.
fn keys(mode: MeterMode, language: &str) -> &'static [(&'static str, &'static str)] {
    match (mode, language) {
        (MeterMode::Ready | MeterMode::Pumping, "pt") => &[("CLIQUE", "Abastecer"), ("E", "Tirar o bico")],
        (MeterMode::Ready | MeterMode::Pumping, "es") => &[("CLIC", "Repostar"), ("E", "Sacar la boquilla")],
        (MeterMode::Ready | MeterMode::Pumping, _) => &[("CLICK", "Refuel"), ("E", "Take it out")],
        (MeterMode::Full, "pt") => &[("E", "Tirar o bico")],
        (MeterMode::Full, "es") => &[("E", "Sacar la boquilla")],
        (MeterMode::Full, _) => &[("E", "Take it out")],
        (MeterMode::Owed, "pt") => &[("E", "Pagar ao frentista")],
        (MeterMode::Owed, "es") => &[("E", "Pagar al empleado")],
        (MeterMode::Owed, _) => &[("E", "Pay the attendant")],
        (MeterMode::Done, _) => &[],
    }
}

fn tank_label(language: &str) -> &'static str {
    match language {
        "pt" => "TANQUE",
        "es" => "DEPÓSITO",
        _ => "TANK",
    }
}

/// The pump's face: its band's words (the fuel; whether still filling) and its windows.
fn face(reading: &Reading, language: &str) -> (String, String, Vec<Window>) {
    let fuel = match language {
        "es" => "DIÉSEL",
        _ => "DIESEL",
    };
    let state = match (language, reading.mode) {
        ("pt", MeterMode::Ready) => "PRONTO",
        ("pt", MeterMode::Pumping) => "ABASTECENDO",
        ("pt", MeterMode::Full) => "TANQUE CHEIO",
        ("pt", MeterMode::Done) => "FIM",
        ("pt", MeterMode::Owed) => "A PAGAR",
        ("es", MeterMode::Ready) => "LISTO",
        ("es", MeterMode::Pumping) => "REPOSTANDO",
        ("es", MeterMode::Full) => "LLENO",
        ("es", MeterMode::Done) => "FIN",
        ("es", MeterMode::Owed) => "A PAGAR",
        (_, MeterMode::Ready) => "READY",
        (_, MeterMode::Pumping) => "FUELLING",
        (_, MeterMode::Full) => "TANK FULL",
        (_, MeterMode::Done) => "DONE",
        (_, MeterMode::Owed) => "TO PAY",
    };
    let (total, amount, price) = match (language, reading.gallons) {
        ("pt", false) => ("TOTAL A PAGAR", "LITROS", "PREÇO / LITRO"),
        ("pt", true) => ("TOTAL A PAGAR", "GALÕES", "PREÇO / GALÃO"),
        ("es", false) => ("TOTAL A PAGAR", "LITROS", "PRECIO / LITRO"),
        ("es", true) => ("TOTAL A PAGAR", "GALONES", "PRECIO / GALÓN"),
        (_, false) => ("TOTAL SALE", "LITRES", "PRICE / LITRE"),
        (_, true) => ("TOTAL SALE", "GALLONS", "PRICE / GALLON"),
    };
    let sign = money_sign(language, reading.gallons).to_owned();
    let unit = if reading.gallons { "gal" } else { "L" };
    let windows = vec![
        Window {
            label: total.into(),
            unit: sign.clone(),
            cells: (5, 2),
            value: reading.price.map(|p| reading.amount * p),
            tall: 2.6,
        },
        Window { label: amount.into(), unit: unit.into(), cells: (5, 2), value: Some(reading.amount), tall: 2.6 },
        Window { label: price.into(), unit: sign, cells: (2, 2), value: reading.price, tall: 1.75 },
    ];
    (fuel.into(), state.into(), windows)
}

/// What each of a window's cells shows: a digit, a dash (not known), or nothing lit; and whether a decimal point
/// follows it.
fn cells_of(value: Option<f32>, (whole, decimals): (usize, usize)) -> Vec<(Option<char>, bool)> {
    let count = whole + decimals;
    let digits: Vec<char> = match value {
        Some(value) => {
            let scaled = (f64::from(value.max(0.0)) * 10f64.powi(decimals as i32)).round() as u64;
            let limit = 10u64.pow(count as u32) - 1;
            format!("{:0width$}", scaled.min(limit), width = decimals + 1).chars().collect()
        }
        None => vec!['-'; count],
    };
    let first = count.saturating_sub(digits.len());
    (0..count).map(|i| (i.checked_sub(first).map(|j| digits[j]), decimals > 0 && i + 1 == whole)).collect()
}

/// The seven segments lit for a character (a top, b top right, c bottom right, d bottom, e bottom left, f top
/// left, g middle).
fn segments(c: char) -> [bool; 7] {
    let lit = match c {
        '0' => "abcdef",
        '1' => "bc",
        '2' => "abdeg",
        '3' => "abcdg",
        '4' => "bcfg",
        '5' => "acdfg",
        '6' => "acdefg",
        '7' => "abc",
        '8' => "abcdefg",
        '9' => "abcdfg",
        '-' => "g",
        _ => "",
    };
    std::array::from_fn(|i| lit.contains((b'a' + i as u8) as char))
}

/// The seven segments of a digit `w` x `h` at (`x`, `y`), `t` thick, as six-cornered shapes, a little slanted as a
/// pump's digits are.
fn segment_shapes(x: f32, y: f32, w: f32, h: f32, t: f32) -> [[(f32, f32); 6]; 7] {
    let gap = t * 0.18;
    let half = t / 2.0;
    let slant = w * 0.12;
    // Slanted: a point's x moved right the higher it is.
    let at = |px: f32, py: f32| (px + slant * (1.0 - (py - y) / h), py);
    let across = |y0: f32| {
        let (x0, x1) = (x + half + gap, x + w - half - gap);
        [
            at(x0, y0),
            at(x0 + half, y0 - half),
            at(x1 - half, y0 - half),
            at(x1, y0),
            at(x1 - half, y0 + half),
            at(x0 + half, y0 + half),
        ]
    };
    let down = |x0: f32, y0: f32, y1: f32| {
        let (y0, y1) = (y0 + gap, y1 - gap);
        [
            at(x0, y0),
            at(x0 + half, y0 + half),
            at(x0 + half, y1 - half),
            at(x0, y1),
            at(x0 - half, y1 - half),
            at(x0 - half, y0 + half),
        ]
    };
    let (top, middle, bottom) = (y + half, y + h / 2.0, y + h - half);
    let (left, right) = (x + half, x + w - half);
    [
        across(top),
        down(right, top, middle),
        down(right, middle, bottom),
        across(bottom),
        down(left, middle, bottom),
        down(left, top, middle),
        across(middle),
    ]
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

/// A picture being painted: colour and how much is there (premultiplied), row by row.
#[derive(Clone)]
struct Canvas {
    w: usize,
    h: usize,
    px: Vec<[f32; 4]>,
}

/// A box: left, top, width, height.
type Box4 = [f32; 4];

impl Canvas {
    fn new(w: usize, h: usize) -> Self {
        Self { w, h, px: vec![[0.0; 4]; w * h] }
    }

    fn put(&mut self, x: usize, y: usize, colour: Rgb, much: f32) {
        let p = &mut self.px[y * self.w + x];
        for i in 0..3 {
            p[i] = p[i] * (1.0 - much) + colour[i] * much;
        }
        p[3] = p[3] * (1.0 - much) + much;
    }

    /// A box with round corners, its edge `soft` pixels wide, each point's colour and strength by where it is in the
    /// box (0 to 1 across and down).
    fn round(&mut self, [x, y, w, h]: Box4, r: f32, soft: f32, paint: impl Fn(f32, f32) -> (Rgb, f32)) {
        let r = r.min(w / 2.0).min(h / 2.0);
        let out = soft.ceil();
        let span = |from: f32, long: f32, most: usize| {
            ((from - out).floor().max(0.0) as usize)..((from + long + out).ceil().max(0.0) as usize).min(most)
        };
        for py in span(y, h, self.h) {
            for px in span(x, w, self.w) {
                let (cx, cy) = (px as f32 + 0.5 - x, py as f32 + 0.5 - y);
                let (dx, dy) = ((cx - w / 2.0).abs() - (w / 2.0 - r), (cy - h / 2.0).abs() - (h / 2.0 - r));
                let far = dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - r;
                let in_it = (0.5 - far / soft).clamp(0.0, 1.0);
                if in_it > 0.0 {
                    let in_it = if soft > 1.5 { in_it * in_it * (3.0 - 2.0 * in_it) } else { in_it };
                    let (colour, much) = paint((cx / w).clamp(0.0, 1.0), (cy / h).clamp(0.0, 1.0));
                    self.put(px, py, colour, in_it * much);
                }
            }
        }
    }

    fn flat(&mut self, at: Box4, r: f32, colour: Rgb, much: f32) {
        self.round(at, r, 1.0, |_, _| (colour, much));
    }

    /// A straight-sided shape, its edges smoothed.
    fn shape(&mut self, corners: &[(f32, f32)], colour: Rgb, much: f32) {
        const FINE: usize = 4;
        let of = |f: fn(f32, f32) -> f32, first: f32, by: fn(&(f32, f32)) -> f32| corners.iter().map(by).fold(first, f);
        let (left, right) = (of(f32::min, f32::MAX, |c| c.0), of(f32::max, 0.0, |c| c.0));
        let (top, bottom) = (of(f32::min, f32::MAX, |c| c.1), of(f32::max, 0.0, |c| c.1));
        for py in top.max(0.0) as usize..(bottom.ceil() as usize).min(self.h) {
            for px in left.max(0.0) as usize..(right.ceil() as usize).min(self.w) {
                let mut met = 0;
                for s in 0..FINE * FINE {
                    let x = px as f32 + ((s % FINE) as f32 + 0.5) / FINE as f32;
                    let y = py as f32 + ((s / FINE) as f32 + 0.5) / FINE as f32;
                    let mut inside = false;
                    let mut last = corners[corners.len() - 1];
                    for &c in corners {
                        if (c.1 > y) != (last.1 > y) && x < (last.0 - c.0) * (y - c.1) / (last.1 - c.1) + c.0 {
                            inside = !inside;
                        }
                        last = c;
                    }
                    met += usize::from(inside);
                }
                if met > 0 {
                    self.put(px, py, colour, much * met as f32 / (FINE * FINE) as f32);
                }
            }
        }
    }

    /// Words, their left edge at `x` and their middle at `y`.
    fn words(&mut self, words: &Words, x: f32, y: f32, colour: Rgb, much: f32) {
        let (left, top) = (x.round() as i32, (y - words.h as f32 / 2.0).round() as i32);
        for j in 0..words.h {
            for i in 0..words.w {
                let (px, py) = (left + i as i32, top + j as i32);
                let there = words.there[j * words.w + i];
                if there > 0 && px >= 0 && py >= 0 && (px as usize) < self.w && (py as usize) < self.h {
                    self.put(px as usize, py as usize, colour, much * f32::from(there) / 255.0);
                }
            }
        }
    }
}

fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

/// Words written by the system's own hand: how much of each point they cover.
struct Words {
    w: usize,
    h: usize,
    there: Vec<u8>,
}

fn write(text: &str, size: f32, weight: i32) -> Words {
    let nothing = Words { w: 0, h: 0, there: Vec::new() };
    let text = wide(text);
    // SAFETY: GDI on objects made and let go of here; the bitmap's bits read while it's alive, after a flush.
    unsafe {
        let dc = CreateCompatibleDC(None);
        if dc.is_invalid() {
            return nothing;
        }
        // (The road signs' and machines' lettering; the system's own where it isn't there.)
        let font = CreateFontW(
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
            w!("Bahnschrift"),
        );
        let font_before = SelectObject(dc, HGDIOBJ(font.0));
        let mut long = SIZE::default();
        let _ = GetTextExtentPoint32W(dc, &text, &mut long);
        let (w, h) = (long.cx.max(1) + 2, long.cy.max(1));
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits: *mut c_void = std::ptr::null_mut();
        let made = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0);
        let words = match made {
            Ok(bitmap) => {
                let before = SelectObject(dc, HGDIOBJ(bitmap.0));
                SetBkMode(dc, TRANSPARENT);
                SetTextColor(dc, COLORREF(0xff_ffff));
                let _ = TextOutW(dc, 0, 0, &text);
                let _ = GdiFlush();
                let there = std::slice::from_raw_parts(bits as *const u8, (w * h * 4) as usize)
                    .chunks_exact(4)
                    .map(|p| p[1])
                    .collect();
                SelectObject(dc, before);
                let _ = DeleteObject(HGDIOBJ(bitmap.0));
                Words { w: w as usize, h: h as usize, there }
            }
            Err(_) => nothing,
        };
        SelectObject(dc, font_before);
        let _ = DeleteObject(HGDIOBJ(font.0));
        let _ = DeleteDC(dc);
        words
    }
}

const BOLD: i32 = 700;
const HALF_BOLD: i32 = 600;

/// The panel's size and where its parts are, in letters.
const WIDE: f32 = 21.6;
const HIGH: f32 = 27.2;
const EDGE: f32 = 0.8;
const CASE: Box4 = [EDGE, EDGE * 0.6, 20.0, 25.2];
const GLASS: Box4 = [EDGE + 0.8, 4.1, 18.4, 15.3];
const LCDS: [Box4; 3] = [
    [EDGE + 1.4, 5.65, 17.2, 3.55],
    [EDGE + 1.4, 10.6, 17.2, 3.55],
    [EDGE + 10.2, 15.55, 8.4, 2.95],
];
const TANK_ROW: f32 = 20.35;
const LAMPS: Box4 = [EDGE + 0.9, 21.05, 18.2, 0.95];
const LAMP_COUNT: usize = 26;
const KEYS_ROW: f32 = 23.95;

/// All that doesn't change as the fuel goes in.
fn body(reading: &Reading, em: f32, language: &str) -> Canvas {
    let u = |b: Box4| b.map(|v| v * em);
    let mut c = Canvas::new((WIDE * em).ceil() as usize, (HIGH * em).ceil() as usize);
    let (fuel, state, windows) = face(reading, language);
    // The casing: its shadow, the metal, a lit upper edge, and a fine grain.
    let case = u(CASE);
    let [x, y, w, h] = case;
    c.round([x, y + em * 0.45, w, h], em * 1.2, em * 1.1, |_, _| (BLACK, 0.55));
    c.flat([x, y, w, h], em * 1.0, rgb(0x0d0f11), 1.0);
    let line = (em * 0.09).max(1.0);
    c.round([x + line, y + line, w - 2.0 * line, h - 2.0 * line], em * 0.93, 1.0, |_, v| {
        (mix(rgb(0x9aa2ac), rgb(0x34383e), (v * 3.0).min(1.0)), 1.0)
    });
    c.round([x + 2.0 * line, y + 2.0 * line, w - 4.0 * line, h - 4.0 * line], em * 0.86, 1.0, |a, v| {
        let row = (v * h) as u32;
        let grain = ((row.wrapping_mul(2_654_435_761) >> 24) as f32 / 255.0 - 0.5) * 0.012;
        let sheen = (1.0 - ((a - 0.28) * 2.6).abs()).max(0.0) * 0.05;
        (mix(CASE_TOP, CASE_LOW, v.powf(0.8)).map(|k| k + grain + sheen), 1.0)
    });
    // The brand, and how it stands, with its lamp.
    let head = y + em * 1.52;
    let brand = write("MAX DEV", em * 1.5, BOLD);
    c.words(&brand, x + em * 1.05, head + line, BLACK, 0.6);
    c.words(&brand, x + em * 1.05, head, WHITE, 1.0);
    let state = write(&state, em * 0.82, HALF_BOLD);
    let pill_w = state.w as f32 + em * 2.3;
    let pill = [x + w - em * 0.9 - pill_w, head - em * 0.75, pill_w, em * 1.5];
    c.flat(pill, em, rgb(0x0b0d0f), 0.85);
    c.flat([pill[0] + line, pill[1] + line, pill[2] - 2.0 * line, pill[3] - 2.0 * line], em, rgb(0x1b1e22), 1.0);
    let light = lamp(reading.mode);
    let (lx, r) = (pill[0] + em * 0.95, em * 0.29);
    c.round([lx - r * 2.4, head - r * 2.4, r * 4.8, r * 4.8], r * 2.4, r * 3.2, |_, _| (light, 0.5));
    c.round([lx - r, head - r, 2.0 * r, 2.0 * r], r, 1.0, |_, v| (mix(mix(light, WHITE, 0.55), light, v), 1.0));
    c.words(&state, pill[0] + em * 1.65, head, PRINT, 1.0);
    // A stripe under it.
    c.round([x + 2.0 * line, y + em * 2.95, w - 4.0 * line, em * 0.22], 0.0, 1.0, |a, _| {
        (mix(ACCENT, rgb(0xd97f0c), a), 1.0)
    });
    // The glass, let into the casing.
    let glass = u(GLASS);
    let [gx, gy, gw, gh] = glass;
    c.round([gx - line, gy - line, gw + 2.0 * line, gh + 2.5 * line], em * 0.6, 1.0, |_, v| {
        (mix(BLACK, rgb(0x7b838d), v * v), 1.0)
    });
    c.round(glass, em * 0.52, 1.0, |_, v| (mix(GLASS_TOP, GLASS_LOW, v), 1.0));
    for (window, at) in windows.iter().zip(LCDS) {
        let [lx, ly, lw, lh] = u(at);
        let label = write(&window.label, em * 0.84, HALF_BOLD);
        c.words(&label, lx + em * 0.1, ly - em * 0.62, PRINT, 0.92);
        // The window: let in, lit from behind, darker to its edges, the digits' unlit segments.
        c.round([lx - line, ly - line, lw + 2.0 * line, lh + 2.0 * line], em * 0.32, 1.0, |_, v| {
            (mix(BLACK, rgb(0x4d545c), v), 1.0)
        });
        c.round([lx, ly, lw, lh], em * 0.25, 1.0, |a, v| {
            let (p, q) = ((a - 0.5) * 2.0, (v - 0.55) * 2.0);
            (mix(LCD_LIGHT, LCD_EDGE, (p.powi(4) * 0.8 + q * q * 0.6).min(1.0)), 1.0)
        });
        c.round([lx, ly, lw, em * 0.5], em * 0.25, 1.0, |_, v| (BLACK, 0.34 * (1.0 - v).powi(2)));
        let unit = write(&window.unit, em * window.tall * 0.52, BOLD);
        c.words(&unit, lx + em * 0.45, ly + lh - em * 0.42 - unit.h as f32 * 0.4, INK, 0.88);
        digits(&mut c, window, [lx, ly, lw, lh], em, false);
    }
    // The fuel's plate, beside the price.
    let [px, py, pw, ph] = u([LCDS[1][0], LCDS[2][1], 8.2, LCDS[2][3]]);
    c.flat([px, py + em * 0.12, pw, ph], em * 0.35, BLACK, 0.7);
    c.round([px, py, pw, ph], em * 0.35, 1.0, |_, v| (mix(mix(PLATE, WHITE, 0.25), rgb(0xf0a811), v), 1.0));
    c.flat([px + em * 0.2, py + em * 0.2, pw - em * 0.4, ph - em * 0.4], em * 0.22, rgb(0x1a1400), 1.0);
    c.round([px + em * 0.3, py + em * 0.3, pw - em * 0.6, ph - em * 0.6], em * 0.15, 1.0, |_, v| {
        (mix(mix(PLATE, WHITE, 0.18), rgb(0xf3ae17), v), 1.0)
    });
    // (A drop, and the name.)
    let (dx, dy, dr) = (px + em * 1.5, py + ph * 0.58, em * 0.56);
    c.flat([dx - dr, dy - dr, 2.0 * dr, 2.0 * dr], dr, rgb(0x1a1400), 1.0);
    c.shape(&[(dx, dy - dr * 2.25), (dx + dr * 0.9, dy - dr * 0.42), (dx - dr * 0.9, dy - dr * 0.42)], rgb(0x1a1400), 1.0);
    let name = write(&fuel, em * 1.42, BOLD);
    let room = pw - em * 2.6;
    c.words(&name, px + em * 2.35 + (room - name.w as f32).max(0.0) / 2.0, py + ph / 2.0, rgb(0x1a1400), 1.0);
    // Light on the glass, slanting across.
    let sheen = [(gx + gw * 0.52, gy), (gx + gw * 0.74, gy), (gx + gw * 0.40, gy + gh), (gx + gw * 0.18, gy + gh)];
    c.shape(&sheen, WHITE, 0.035);
    // The keys.
    let row = KEYS_ROW * em;
    let shown: Vec<(Words, Words)> = keys(reading.mode, language)
        .iter()
        .map(|(key, does)| (write(key, em * 0.78, BOLD), write(does, em * 0.88, HALF_BOLD)))
        .collect();
    let cap = |key: &Words| (key.w as f32 + em * 0.9).max(em * 1.55);
    let long: f32 = shown.iter().map(|(key, does)| cap(key) + em * 0.45 + does.w as f32).sum::<f32>()
        + em * 1.3 * shown.len().saturating_sub(1) as f32;
    let mut at = x + (w - long) / 2.0;
    for (key, does) in &shown {
        let (kw, kh) = (cap(key), em * 1.45);
        c.flat([at, row - kh / 2.0 + em * 0.14, kw, kh], em * 0.3, BLACK, 0.7);
        c.round([at, row - kh / 2.0, kw, kh], em * 0.3, 1.0, |_, v| (mix(rgb(0xfafbfc), rgb(0xc3c9d0), v), 1.0));
        c.words(key, at + (kw - key.w as f32) / 2.0 + 1.0, row, rgb(0x15181b), 1.0);
        c.words(does, at + kw + em * 0.45, row, PRINT, 1.0);
        at += kw + em * 1.75 + does.w as f32;
    }
    // Its four screws.
    for (sx, sy) in [(0.62, 3.75), (19.38, 3.75), (0.62, 24.5), (19.38, 24.5)] {
        let (sx, sy, r) = (x + sx * em, sy * em, em * 0.24);
        c.flat([sx - r * 1.15, sy - r * 1.1, 2.3 * r, 2.4 * r], r * 1.2, BLACK, 0.6);
        c.round([sx - r, sy - r, 2.0 * r, 2.0 * r], r, 1.0, |_, v| (mix(rgb(0xb9c0c8), rgb(0x5a6068), v), 1.0));
        c.shape(
            &[(sx - r * 0.7, sy + r * 0.3), (sx - r * 0.5, sy + r * 0.6), (sx + r * 0.7, sy - r * 0.3), (sx + r * 0.5, sy - r * 0.6)],
            rgb(0x202428),
            0.9,
        );
    }
    c
}

/// A window's digits, to its right edge: the lit segments with their shadow, or every segment faint (`lit` false).
fn digits(c: &mut Canvas, window: &Window, [lx, ly, lw, lh]: Box4, em: f32, lit: bool) {
    let tall = em * window.tall;
    let (dw, t, apart, point) = (tall * 0.54, tall * 0.128, tall * 0.2, tall * 0.16);
    let count = window.cells.0 + window.cells.1;
    let first = lx + lw - em * 0.55 - (count as f32 * dw + (count - 1) as f32 * apart + point);
    let top = ly + (lh - tall) / 2.0;
    let shade = em * 0.1;
    for (i, (shown, dot)) in cells_of(window.value, window.cells).into_iter().enumerate() {
        let x = first + i as f32 * (dw + apart) + if i >= window.cells.0 { point } else { 0.0 };
        let on = segments(if lit { shown.unwrap_or(' ') } else { '8' });
        let r = t * 0.56;
        let (px, py) = (x + dw + (apart + point) / 2.0 - r * 0.4, top + tall - r);
        let point = [(px - r, py - r), (px + r, py - r), (px + r, py + r), (px - r, py + r)];
        let mut all: Vec<Vec<(f32, f32)>> = segment_shapes(x, top, dw, tall, t)
            .iter()
            .zip(on)
            .filter(|(_, on)| *on)
            .map(|(corners, _)| corners.to_vec())
            .collect();
        if dot {
            all.push(point.to_vec());
        }
        if !lit {
            all.iter().for_each(|corners| c.shape(corners, INK, 0.055));
            continue;
        }
        for corners in &all {
            let under: Vec<_> = corners.iter().map(|p| (p.0 + shade, p.1 + shade * 1.3)).collect();
            c.shape(&under, INK, 0.16);
        }
        all.iter().for_each(|corners| c.shape(corners, INK, 0.95));
    }
}

/// The part that stays the same, kept: for how it stands, the language, the unit and the letters' size.
type Kept = ((MeterMode, String, bool, i32), Canvas);
static BODY: Mutex<Option<Kept>> = Mutex::new(None);

/// The pump's face painted: width, height and pixels (BGRA, premultiplied, top row first), `letters` the labels'
/// height.
fn paint(reading: &Reading, letters: i32, language: &str) -> Option<(u32, u32, Vec<u8>)> {
    let em = letters as f32;
    let key = (reading.mode, language.to_owned(), reading.gallons, letters);
    let mut c = {
        let mut kept = BODY.lock().unwrap_or_else(|e| e.into_inner());
        if kept.as_ref().is_none_or(|(of, _)| *of != key) {
            *kept = Some((key, body(reading, em, language)));
        }
        kept.as_ref()?.1.clone()
    };
    let (_, _, windows) = face(reading, language);
    for (window, at) in windows.iter().zip(LCDS) {
        digits(&mut c, window, at.map(|v| v * em), em, true);
    }
    // The tank: a row of lamps.
    if reading.tank_fill >= 0.0 {
        let fill = reading.tank_fill.clamp(0.0, 1.0);
        let row = TANK_ROW * em;
        let name = write(tank_label(language), em * 0.8, HALF_BOLD);
        c.words(&name, LAMPS[0] * em, row, DIM, 1.0);
        let much = write(&format!("{}%", (fill * 100.0).round() as i32), em * 0.95, BOLD);
        c.words(&much, (LAMPS[0] + LAMPS[2]) * em - much.w as f32, row, WHITE, 1.0);
        let [x, y, w, h] = LAMPS.map(|v| v * em);
        c.flat([x, y, w, h], em * 0.3, rgb(0x0a0b0d), 1.0);
        let gap = em * 0.14;
        let each = (w - gap * (LAMP_COUNT as f32 + 1.0)) / LAMP_COUNT as f32;
        for i in 0..LAMP_COUNT {
            let along = i as f32 / (LAMP_COUNT - 1) as f32;
            let light = if along < 0.16 {
                rgb(0xff4b34)
            } else if along < 0.36 {
                rgb(0xffb224)
            } else {
                rgb(0x35d765)
            };
            let on = (fill * LAMP_COUNT as f32 - i as f32).clamp(if i == 0 { 0.4 } else { 0.0 }, 1.0);
            let colour = mix(rgb(0x23272b), light, on);
            c.round([x + gap + i as f32 * (each + gap), y + gap, each, h - 2.0 * gap], em * 0.1, 1.0, |_, v| {
                (mix(mix(colour, WHITE, 0.3 * on), colour, (v * 1.8).min(1.0)), 1.0)
            });
        }
    }
    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    let pixels = c.px.iter().flat_map(|p| [byte(p[2]), byte(p[1]), byte(p[0]), byte(p[3])]).collect();
    Some((c.w as u32, c.h as u32, pixels))
}

/// The picture drawn, for a change count and a screen height.
struct Painted {
    for_reading: u64,
    for_height: u32,
    format: DXGI_FORMAT,
    size: (u32, u32),
    view: ID3D11ShaderResourceView,
}

struct Meter {
    device: ID3D11Device,
    quad: Quad,
    painted: Option<Painted>,
}

// SAFETY: used only on the game's render thread (Present), the lock only keeping it there.
unsafe impl Send for Meter {}

static DRAWING: Mutex<Option<Result<Meter, ()>>> = Mutex::new(None);

/// Where the meter goes on a `width` x `height` screen (clip space: left, top, right, bottom): at the top right.
fn place_on(width: f32, height: f32, (w, h): (u32, u32)) -> [f32; 4] {
    let left = (height * LEFT_GAP_OF_SCREEN).round();
    let right = left + w as f32;
    let top = (height * TOP_GAP_OF_SCREEN).round();
    let bottom = top + h as f32;
    [left / width * 2.0 - 1.0, 1.0 - top / height * 2.0, right / width * 2.0 - 1.0, 1.0 - bottom / height * 2.0]
}

/// At each of the game's presents: the meter over its picture, while there's a reading.
///
/// # Safety
/// The game's live swap chain, in its `Present`, on its render thread.
pub unsafe fn on_present(swapchain: *mut c_void) {
    // Not over the phone, nor a paper or bill on the screen in its frame.
    if crate::telemetry::paused()
        || !crate::bridge::host_alive()
        || crate::bridge::phone_out()
        || crate::bridge::paper_out()
    {
        return;
    }
    let (version, reading) = {
        let now = NOW.lock().unwrap_or_else(|e| e.into_inner());
        let Some(reading) = now.1 else { return };
        (now.0, reading)
    };
    // SAFETY: the game's live swap chain, on its render thread (the caller's contract).
    unsafe {
        let Some(swapchain) = IDXGISwapChain::from_raw_borrowed(&swapchain) else { return };
        let Ok(device) = swapchain.GetDevice::<ID3D11Device>() else { return };
        let mut meter = DRAWING.lock().unwrap_or_else(|e| e.into_inner());
        if matches!(&*meter, Some(Ok(made)) if made.device != device) {
            *meter = None;
        }
        if meter.is_none() {
            *meter = Some(
                Quad::new(&device)
                    .map(|quad| Meter { device: device.clone(), quad, painted: None })
                    .map_err(|e| log!("fuel meter: can't be drawn: {e}")),
            );
        }
        let Some(Ok(made)) = meter.as_mut() else { return };
        if let Err(e) = made.draw(swapchain, version, &reading) {
            log!("fuel meter: not drawn: {e}");
            *meter = Some(Err(()));
        }
    }
}

impl Meter {
    /// # Safety
    /// As [`on_present`]: the game's swap chain, of this drawing's device.
    unsafe fn draw(
        &mut self,
        swapchain: &IDXGISwapChain,
        version: u64,
        reading: &Reading,
    ) -> windows::core::Result<()> {
        // SAFETY: the game's live device and back buffer, on its render thread.
        unsafe {
            let back: ID3D11Texture2D = swapchain.GetBuffer(0)?;
            let mut desc = D3D11_TEXTURE2D_DESC::default();
            back.GetDesc(&mut desc);
            drop(back);
            let format = view_format(desc.Format);
            let (width, height) = (desc.Width, desc.Height);
            let fresh = matches!(&self.painted, Some(p) if p.for_reading == version && p.for_height == height && p.format == format);
            if !fresh {
                let letters = ((height as f32 * LETTERS_OF_SCREEN).round() as i32).clamp(10, 48);
                let language = crate::character::language();
                let Some((w, h, pixels)) = paint(reading, letters, language) else { return Ok(()) };
                let view = crate::hints::upload(&self.device, w, h, &pixels, format)?;
                self.painted = Some(Painted { for_reading: version, for_height: height, format, size: (w, h), view });
            }
            let Some(painted) = &self.painted else { return Ok(()) };
            let rect = place_on(width as f32, height as f32, painted.size);
            let context = self.device.GetImmediateContext()?;
            self.quad.draw(&self.device, &context, swapchain, &painted.view, rect)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pump_shows_total_amount_and_price() {
        let reading = Reading {
            amount: 120.0,
            price: Some(5.46),
            gallons: false,
            tank_fill: 0.65,
            mode: MeterMode::Pumping,
        };
        let (fuel, state, windows) = face(&reading, "pt");
        assert_eq!((fuel.as_str(), state.as_str()), ("DIESEL", "ABASTECENDO"));
        assert_eq!(windows[0].label, "TOTAL A PAGAR");
        assert!((windows[0].value.unwrap() - 655.2).abs() < 0.01);
        assert_eq!(windows[1].unit, "L");
        assert_eq!(windows[2].unit, "R$");
        let unknown = Reading { price: None, ..reading };
        assert_eq!(face(&unknown, "pt").2[0].value, None);
        let ready = Reading { mode: MeterMode::Ready, ..reading };
        assert_eq!(face(&ready, "pt").1.as_str(), "PRONTO");
    }

    #[test]
    fn the_digits_fill_their_cells_from_the_right() {
        let shown: String = cells_of(Some(87.4), (5, 2))
            .iter()
            .map(|(c, point)| format!("{}{}", c.unwrap_or(' '), if *point { "," } else { "" }))
            .collect();
        assert_eq!(shown, "   87,40");
        let shown: String = cells_of(Some(0.0), (2, 2)).iter().map(|(c, _)| c.unwrap_or(' ')).collect();
        assert_eq!(shown, " 000");
        assert!(cells_of(None, (2, 2)).iter().all(|(c, _)| *c == Some('-')));
        assert_eq!(segments('8'), [true; 7]);
        assert_eq!(segments('1'), [false, true, true, false, false, false, false]);
    }

    /// A look at the meter (`WESTPLAY_METER` a .bmp file to write).
    #[test]
    #[ignore]
    fn write_a_meter() {
        let reading = Reading {
            amount: 87.4,
            price: Some(5.46),
            gallons: false,
            tank_fill: 0.72,
            mode: MeterMode::Pumping,
        };
        let (w, h, pixels) = paint(&reading, std::env::var("WESTPLAY_METER_EM").map_or(15, |v| v.parse().unwrap()), "pt").unwrap();
        let mut out = Vec::new();
        let size = 54 + pixels.len() as u32;
        out.extend(b"BM");
        for v in [size, 0, 54, 40, w, (-(h as i32)) as u32] {
            out.extend(v.to_le_bytes());
        }
        out.extend(1u16.to_le_bytes());
        out.extend(32u16.to_le_bytes());
        for v in [0u32, pixels.len() as u32, 2835, 2835, 0, 0] {
            out.extend(v.to_le_bytes());
        }
        out.extend(&pixels);
        std::fs::write(std::env::var("WESTPLAY_METER").unwrap(), out).unwrap();
    }

    #[test]
    fn the_meter_is_painted_and_placed_top_right() {
        let reading = Reading {
            amount: 12.3,
            price: Some(5.46),
            gallons: false,
            tank_fill: 0.45,
            mode: MeterMode::Ready,
        };
        let (w, h, pixels) = paint(&reading, 18, "pt").unwrap();
        assert_eq!(pixels.len(), (w * h * 4) as usize);
        assert!(w > 18 * 5 && h > 18 * 5);
        let [left, top, right, bottom] = place_on(1920.0, 1080.0, (w, h));
        assert!(left < -0.9 && right < 0.0 && top < 1.0 && bottom < top);
    }
}
