//! The screen at the shop's till, turned to who buys (`character::room`; owner 2026-12-30): each thing as the clerk passes
//! it, with its price, then the total waiting to be paid. Painted here only when what it shows changes, drawn with what's
//! in the hands (`held_draw`), just before the model of the monitor.

use std::ffi::c_void;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{COLORREF, RECT, SIZE};
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Gdi::*;
use windows::core::w;

type V3 = [f32; 3];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Stage {
    Free,
    Passing,
    Waiting,
    Paid,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Shown {
    pub stage: Stage,
    /// What's been passed and what it comes to, the last one last.
    pub lines: Vec<(String, u32)>,
    pub total: u32,
    pub sign: &'static str,
    pub language: &'static str,
}

/// This frame's: the room's place in the world and what's on the screen.
/// The hotel room's computer this frame: where the hotel is in the world (`character::hotel`); and whether it's being used.
static COMPUTER: Mutex<Option<(Instant, [f64; 3], [f64; 7])>> = Mutex::new(None);
static USING: AtomicBool = AtomicBool::new(false);
/// How the game's lens has the height (its projection's, `f32` bits), as last drawn.
static LENS: AtomicU32 = AtomicU32::new(0);

pub(crate) fn set_computer(hotel: Option<([f64; 3], [f64; 7])>) {
    *COMPUTER.lock().unwrap_or_else(|e| e.into_inner()) = hotel.map(|(hotel, screen)| (Instant::now(), hotel, screen));
}

pub(crate) fn computer() -> Option<([f64; 3], [f64; 7])> {
    COMPUTER
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .filter(|(when, ..)| when.elapsed() < FRESH)
        .map(|(_, hotel, screen)| (hotel, screen))
}

/// The mouse and the keys are the computer's.
pub(crate) fn set_using(using: bool) {
    USING.store(using, Ordering::Release);
}

pub(crate) fn using() -> bool {
    USING.load(Ordering::Acquire)
}

pub(crate) fn lens(up: f32) {
    LENS.store(up.abs().to_bits(), Ordering::Relaxed);
}

/// How far from a screen half `high` the eyes see it as large as the picture, a little round it.
pub(crate) fn before(high: f64) -> f64 {
    let up = f64::from(f32::from_bits(LENS.load(Ordering::Relaxed)));
    let up = if (0.5..6.0).contains(&up) { up } else { 2.0 };
    (high * up / 0.9).clamp(0.26, 0.85)
}

static PANEL: Mutex<Option<(Instant, [f64; 3], Shown)>> = Mutex::new(None);
const FRESH: Duration = Duration::from_millis(400);

pub(crate) fn set(shown: Option<([f64; 3], Shown)>) {
    *PANEL.lock().unwrap_or_else(|e| e.into_inner()) = shown.map(|(room, shown)| (Instant::now(), room, shown));
}

pub(crate) fn now() -> Option<([f64; 3], Shown)> {
    let panel = PANEL.lock().unwrap_or_else(|e| e.into_inner());
    panel.as_ref().filter(|(when, ..)| when.elapsed() < FRESH).map(|(_, room, shown)| (*room, shown.clone()))
}

/// Where the room is in the world, while its screen is shown.
pub(crate) fn room() -> Option<[f64; 3]> {
    let panel = PANEL.lock().unwrap_or_else(|e| e.into_inner());
    let shop = panel.as_ref().filter(|(when, ..)| when.elapsed() < FRESH).map(|(_, room, _)| *room);
    drop(panel);
    shop.or_else(|| computer().map(|(room, _)| room))
}

pub(crate) fn is_on() -> bool {
    room().is_some()
}

/// Where a screen's middle is from the room's, a little before the glass, and its ways: to the right of who reads it, up, to
/// them.
pub(crate) fn placed([x, y, z, faces, back, ..]: [f64; 7]) -> ([f64; 3], [V3; 3]) {
    let (sin, cos) = faces.to_radians().sin_cos();
    let (up, out) = back.to_radians().sin_cos();
    let to = [out * sin, up, out * cos];
    let right = [cos, 0.0, -sin];
    let above = [to[1] * right[2] - to[2] * right[1], to[2] * right[0] - to[0] * right[2], to[0] * right[1] - to[1] * right[0]];
    let at = [x, y, z];
    (std::array::from_fn(|i| at[i] + to[i] * 0.004), [right, above, to].map(|v| v.map(|c| c as f32)))
}

const WIDE: i32 = 768;
const HIGH: i32 = 488;
const LINES: usize = 5;

const fn rgb(r: u32, g: u32, b: u32) -> u32 {
    r | g << 8 | b << 16
}
const PAPER: u32 = rgb(246, 246, 242);
const INK: u32 = rgb(28, 33, 38);
const PALE: u32 = rgb(120, 128, 134);
const BAR: u32 = rgb(24, 38, 52);
const WHITE: u32 = rgb(255, 255, 255);
const NEWEST: u32 = rgb(255, 232, 160);
const TO_PAY: u32 = rgb(196, 92, 16);
const DONE: u32 = rgb(24, 122, 66);

/// Its picture (blue, green, red, whole), [`WIDE`] by [`HIGH`].
fn paint(shown: &Shown) -> Option<Vec<u8>> {
    // SAFETY: plain GDI on a memory device context of this function's own; every object made is let go, the picture's bytes
    // read (as many as it was made with) before it goes.
    unsafe {
        let dc = CreateCompatibleDC(None);
        if dc.is_invalid() {
            return None;
        }
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: WIDE,
                biHeight: -HIGH,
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
        let old = SelectObject(dc, HGDIOBJ(bitmap.0));
        let old_font = GetCurrentObject(dc, OBJ_FONT);
        SetBkMode(dc, TRANSPARENT);
        let fill = |top: i32, bottom: i32, colour: u32| {
            let brush = CreateSolidBrush(COLORREF(colour));
            FillRect(dc, &RECT { left: 0, top, right: WIDE, bottom }, brush);
            let _ = DeleteObject(HGDIOBJ(brush.0));
        };
        // `side`: from the left (-1), in the middle (0), up to the right (1) of `x`; `y` the middle of the line.
        let write = |text: &str, (x, y, side): (i32, i32, i32), size: i32, weight: FONT_WEIGHT, colour: u32| {
            let font = CreateFontW(
                -size,
                0,
                0,
                0,
                weight.0 as i32,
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
            SelectObject(dc, HGDIOBJ(font.0));
            let text: Vec<u16> = text.encode_utf16().collect();
            let mut long = SIZE::default();
            let _ = GetTextExtentPoint32W(dc, &text, &mut long);
            SetTextColor(dc, COLORREF(colour));
            let _ = TextOutW(dc, x - long.cx * (side + 1) / 2, y - long.cy / 2, &text);
            SelectObject(dc, old_font);
            let _ = DeleteObject(HGDIOBJ(font.0));
        };
        let words: [&str; 6] = match shown.language {
            "pt" => ["CONVENIÊNCIA", "CAIXA LIVRE", "Bem-vindo!", "Passando os produtos...", "AGUARDANDO PAGAMENTO", "PAGO"],
            "es" => ["TIENDA", "CAJA LIBRE", "¡Bienvenido!", "Pasando los productos...", "ESPERANDO EL PAGO", "PAGADO"],
            _ => ["CONVENIENCE STORE", "TILL OPEN", "Welcome!", "Scanning...", "WAITING FOR PAYMENT", "PAID"],
        };
        let thanks = match shown.language {
            "pt" => "Obrigada, boa viagem!",
            "es" => "¡Gracias, buen viaje!",
            _ => "Thank you, safe trip!",
        };
        let money = |n: u32| format!("{} {n}", shown.sign);
        fill(0, HIGH, PAPER);
        fill(0, 60, BAR);
        write(words[0], (28, 30, -1), 28, FW_BOLD, WHITE);
        match shown.stage {
            Stage::Free => {
                write(words[1], (WIDE / 2, 230, 0), 76, FW_BOLD, DONE);
                write(words[2], (WIDE / 2, 320, 0), 40, FW_NORMAL, PALE);
            }
            Stage::Paid => {
                fill(60, HIGH, DONE);
                write(words[5], (WIDE / 2, 180, 0), 96, FW_BOLD, WHITE);
                write(&money(shown.total), (WIDE / 2, 290, 0), 64, FW_SEMIBOLD, WHITE);
                write(thanks, (WIDE / 2, 390, 0), 38, FW_NORMAL, WHITE);
            }
            Stage::Passing | Stage::Waiting => {
                let from = shown.lines.len().saturating_sub(LINES);
                for (row, (name, price)) in shown.lines[from..].iter().enumerate() {
                    let top = 68 + row as i32 * 54;
                    let newest = shown.stage == Stage::Passing && from + row + 1 == shown.lines.len();
                    if newest {
                        fill(top, top + 54, NEWEST);
                    }
                    let weight = if newest { FW_BOLD } else { FW_NORMAL };
                    write(name, (28, top + 27, -1), 36, weight, INK);
                    write(&money(*price), (WIDE - 28, top + 27, 1), 36, weight, INK);
                }
                let waits = shown.stage == Stage::Waiting;
                fill(346, HIGH, if waits { TO_PAY } else { BAR });
                write("TOTAL", (28, 392, -1), 46, FW_SEMIBOLD, WHITE);
                write(&money(shown.total), (WIDE - 28, 392, 1), 80, FW_BOLD, WHITE);
                write(words[if waits { 4 } else { 3 }], (28, 458, -1), 32, if waits { FW_BOLD } else { FW_NORMAL }, WHITE);
            }
        }
        let _ = GdiFlush();
        let mut picture = std::slice::from_raw_parts(bits as *const u8, (WIDE * HIGH * 4) as usize).to_vec();
        picture.iter_mut().skip(3).step_by(4).for_each(|alpha| *alpha = 255);
        SelectObject(dc, old);
        let _ = DeleteObject(HGDIOBJ(bitmap.0));
        let _ = DeleteDC(dc);
        Some(picture)
    }
}

/// The picture and each half of the one before it, to be read from afar.
fn levels(picture: Vec<u8>) -> Vec<(usize, Vec<u8>)> {
    let (mut wide, mut high) = (WIDE as usize, HIGH as usize);
    let mut all = vec![(wide, picture)];
    while wide > 1 || high > 1 {
        let (w, h) = ((wide / 2).max(1), (high / 2).max(1));
        let from = &all[all.len() - 1].1;
        let mut half = Vec::with_capacity(w * h * 4);
        for y in 0..h {
            for x in 0..w {
                for c in 0..4 {
                    let at = |dx: usize, dy: usize| {
                        u32::from(from[((y * 2 + dy).min(high - 1) * wide + (x * 2 + dx).min(wide - 1)) * 4 + c])
                    };
                    half.push(((at(0, 0) + at(1, 0) + at(0, 1) + at(1, 1) + 2) / 4) as u8);
                }
            }
        }
        all.push((w, half));
        (wide, high) = (w, h);
    }
    all
}

/// Its picture as the device draws it.
pub(crate) fn upload(device: &ID3D11Device, shown: &Shown) -> Result<ID3D11ShaderResourceView, String> {
    let levels = levels(paint(shown).ok_or("the till's screen not painted")?);
    let first: Vec<_> = levels
        .iter()
        .map(|(wide, bytes)| D3D11_SUBRESOURCE_DATA { pSysMem: bytes.as_ptr().cast(), SysMemPitch: *wide as u32 * 4, SysMemSlicePitch: 0 })
        .collect();
    let desc = D3D11_TEXTURE2D_DESC {
        Width: WIDE as u32,
        Height: HIGH as u32,
        MipLevels: first.len() as u32,
        ArraySize: 1,
        Format: DXGI_FORMAT_B8G8R8A8_UNORM_SRGB,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Usage: D3D11_USAGE_IMMUTABLE,
        BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
        ..Default::default()
    };
    let (mut texture, mut view) = (None, None);
    // SAFETY: a live device; one block of bytes for each level, as long as its row says (`levels`), alive over the call.
    unsafe {
        device.CreateTexture2D(&desc, Some(first.as_ptr()), Some(&mut texture)).map_err(|e| e.to_string())?;
        device.CreateShaderResourceView(&texture.ok_or("nothing made")?, None, Some(&mut view)).map_err(|e| e.to_string())?;
    }
    view.ok_or_else(|| "nothing made".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(stage: Stage) -> Shown {
        let lines = [("2x ÁGUA", 8), ("1x CERVEJA GARRAFA", 11), ("1x CAFÉ", 5), ("3x SALGADINHO", 21), ("1x MAÇÃ", 3), ("1x CIGARRO", 14)];
        Shown { stage, lines: lines.map(|(name, price)| (name.to_owned(), price)).to_vec(), total: 62, sign: "€", language: "pt" }
    }

    #[test]
    fn it_faces_who_buys_the_right_way_round() {
        let (at, [right, up, to]) = placed(westplay_shared::shop_room::MONITOR);
        let dot = |a: V3, b: V3| (0..3).map(|i| a[i] * b[i]).sum::<f32>();
        assert!(dot(right, up).abs() < 1e-5 && dot(up, to).abs() < 1e-5 && dot(right, to).abs() < 1e-5);
        assert!(up[1] > 0.9);
        // Who stands at the till is before it, looking at -x with their right at -z.
        let stands = westplay_shared::shop_room::TILL.0;
        let from = [stands[0] - at[0], 1.6 - at[1], stands[1] - at[2]].map(|v| v as f32);
        assert!(dot(from, to) > 0.3 && right[2] < 0.0);
    }

    #[test]
    fn the_computer_is_read_from_its_chair() {
        let (at, [right, up, to]) = placed(westplay_shared::hotel_room::COMPUTER_SCREEN);
        assert!(at[0] < 5.2955 && to[0] < -0.99 && up[1] > 0.99 && right[2] > 0.99);
        assert!((0.26..=0.85).contains(&before(0.16)));
    }

    /// `TILL_BMP=<folder>`: each of its pictures, to look at.
    #[test]
    fn each_stage_is_painted_and_gets_smaller_to_one_dot() {
        for stage in [Stage::Free, Stage::Passing, Stage::Waiting, Stage::Paid] {
            let picture = paint(&shown(stage)).expect("painted");
            if let Ok(folder) = std::env::var("TILL_BMP") {
                let mut file = format!("P6 {WIDE} {HIGH} 255\n").into_bytes();
                file.extend(picture.chunks(4).flat_map(|p| [p[2], p[1], p[0]]));
                std::fs::write(std::path::Path::new(&folder).join(format!("{stage:?}.ppm")), file).unwrap();
            }
            assert!(picture.chunks(4).any(|p| p != &picture[..4]));
            let all = levels(picture);
            assert_eq!((all.len(), all.last().map(|(wide, bytes)| (*wide, bytes.len()))), (10, Some((1, 4))));
        }
    }
}
