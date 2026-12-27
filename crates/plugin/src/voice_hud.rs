//! Who's speaking in the Convoy's multiplayer (owner 2026-12-21: "um íconezinho de quando a pessoa estiver falando"):
//! a card at the screen's left, a microphone and a name for each player speaking now, the player themself first
//! ("Você", in the MaxDevMod red), the others in green with how far they are. The app says who
//! (`HostBlock::talkers`); the card fades in and out, and hides under the game's menus like the other balloons. The
//! balloon over each player's head comes with their character (`docs/multiplayer/ESTUDO.md`).
//!
//! What the multiplayer tells (looking, found, no one found, gone) goes on a card of its own, bigger, at the middle of
//! the screen's top (owner 2026-12-24: "um HUDzinho lá no topo da tela"; found in green).

use std::ffi::c_void;
use std::sync::Mutex;
use std::time::Instant;

use windows::Win32::Foundation::{COLORREF, SIZE};
use windows::Win32::Graphics::Direct3D11::{
    D3D11_TEXTURE2D_DESC, ID3D11Device, ID3D11ShaderResourceView, ID3D11Texture2D,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT;
use windows::Win32::Graphics::Dxgi::IDXGISwapChain;
use windows::Win32::Graphics::Gdi::{
    ANTIALIASED_QUALITY, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CLIP_DEFAULT_PRECIS, CreateCompatibleDC,
    CreateDIBSection, CreateFontW, CreateSolidBrush, DEFAULT_CHARSET, DIB_RGB_COLORS, DeleteDC, DeleteObject, Ellipse,
    FW_BOLD, FW_NORMAL, FW_SEMIBOLD, GdiFlush, GetStockObject, GetTextExtentPoint32W, HFONT, HGDIOBJ, NULL_PEN,
    OUT_DEFAULT_PRECIS, RoundRect, SelectObject, SetBkMode, SetTextColor, TRANSPARENT, TextOutW,
};
use windows::core::{Interface, w};

use crate::handset::{Quad, view_format};
use crate::log;
use westplay_shared::Notice;

/// The most rows the card shows (the rest: "+N").
const MOST_ROWS: usize = 5;
/// Fading in and out (seconds), in this many steps (each a texture of its own while it fades).
const FADE_SECS: f32 = 0.18;
const FADE_STEPS: f32 = 6.0;

/// One row: a name, whether it's the player themself, how far (metres, for the others); or what the multiplayer tells of
/// `name` (owner 2026-12-23: a sign on the screen that it connected).
#[derive(Clone, Debug, PartialEq, Eq)]
struct Row {
    name: String,
    me: bool,
    metres: u32,
    notice: Option<Notice>,
}

impl Row {
    /// What's written small after the name.
    fn after(&self) -> Option<String> {
        match self.notice {
            Some(Notice::Searching) => None,
            Some(Notice::Connected) => Some(self.name.clone()),
            Some(Notice::Left) => Some("saiu".into()),
            Some(Notice::NotFound) => Some("Launcher › Multijogador › Procurar de novo".into()),
            None => (!self.me).then(|| format!("{} m", self.metres)),
        }
    }

    /// What's written big.
    fn says(&self) -> &str {
        match self.notice {
            Some(Notice::Searching) => "Procurando jogadores…",
            Some(Notice::Connected) => "Jogador encontrado",
            Some(Notice::NotFound) => "Não foi possível encontrar nenhum jogador",
            Some(Notice::Left) | None => &self.name,
        }
    }

    /// The dot's colour and its icon: a microphone for who speaks; a magnifier, a tick or a cross.
    fn sign(&self) -> (u32, &'static str) {
        match self.notice {
            Some(Notice::Searching) => (GREY, "\u{E721}"),
            Some(Notice::Connected) => (OTHER, "\u{E73E}"),
            Some(Notice::Left | Notice::NotFound) => (GREY, "\u{E711}"),
            None => (if self.me { ME } else { OTHER }, "\u{E720}"),
        }
    }
}

/// What the card shows: its rows and how many more are speaking.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Card {
    rows: Vec<Row>,
    more: usize,
}

/// Who's speaking, as the app last said: the card's rows (none while no one is).
fn card_of(talkers: &westplay_shared::Talkers) -> Card {
    let mut rows = Vec::new();
    if talkers.me_talking != 0 {
        rows.push(Row { name: "Você".into(), me: true, metres: 0, notice: None });
    }
    let speaking: Vec<_> = talkers.heard().iter().filter(|t| t.talking != 0).collect();
    for talker in &speaking {
        if rows.len() < MOST_ROWS {
            let metres = talker.metres.max(0.0).round() as u32;
            rows.push(Row { name: talker.name(), me: false, metres, notice: None });
        }
    }
    let shown_others = rows.iter().filter(|r| !r.me).count();
    Card { rows, more: speaking.len() - shown_others }
}

/// What the multiplayer tells now, as a card of one row.
fn notice_of(talkers: &westplay_shared::Talkers) -> Card {
    let row = talkers.notice().map(|(kind, name)| Row { name, me: false, metres: 0, notice: Some(kind) });
    Card { rows: row.into_iter().collect(), more: 0 }
}

struct Show {
    /// The last card shown (kept while it fades out), and how far in it is (0..1).
    last: Card,
    alpha: f32,
    tick: Option<Instant>,
}

impl Show {
    const NONE: Show = Show { last: Card { rows: Vec::new(), more: 0 }, alpha: 0.0, tick: None };

    /// The card to draw now, and how far in it is, `card` being what's to be shown.
    fn step(&mut self, card: Card) -> (Card, f32) {
        let now = Instant::now();
        let dt = self.tick.map_or(0.0, |t| now.duration_since(t).as_secs_f32().min(0.1));
        self.tick = Some(now);
        let step = dt / FADE_SECS;
        let on = !card.rows.is_empty();
        if on && (self.alpha <= 0.0 || self.last.rows.first().map(|r| r.notice) != Some(card.rows[0].notice)) {
            log!("voice card: shown ({} speaking, notice {:?})", card.rows.len() + card.more, card.rows[0].notice);
        }
        self.alpha = if on { (self.alpha + step).min(1.0) } else { (self.alpha - step).max(0.0) };
        if on {
            self.last = card;
        } else if self.alpha <= 0.0 {
            self.last = Card::default();
        }
        (self.last.clone(), self.alpha)
    }
}

/// The two cards: who's speaking, and what the multiplayer tells.
static STATE: Mutex<[Show; 2]> = Mutex::new([Show::NONE, Show::NONE]);

const BG: u32 = 0x1C1714;
const RIM: u32 = 0x3A3430;
const ME: u32 = 0x2019D7;
const OTHER: u32 = 0x5FB82E;
const FOUND: u32 = 0x7DDB55;
const GREY: u32 = 0x6B635C;
const TEXT: u32 = 0xFFFFFF;
const MUTED: u32 = 0xBAB4AE;

#[derive(Clone, Debug, PartialEq, Eq)]
struct PaintKey {
    card: Card,
    height_px: u32,
    /// The fade's step (`FADE_STEPS` is full).
    step: u8,
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

/// The card's pixels (premultiplied BGRA): drawn twice as big, then each 2×2 averaged (smooth edges).
fn paint(key: &PaintKey) -> Option<(u32, u32, Vec<u8>)> {
    if key.card.rows.is_empty() {
        return None;
    }
    // The multiplayer's own card is bigger.
    let bigger = if key.card.rows[0].notice.is_some() { 1.35 } else { 1.0 };
    let em = ((key.height_px as f32) * 0.0135).clamp(10.0, 22.0) * 2.0 * bigger;
    let pad = (em * 0.55).round() as i32;
    let row_h = (em * 1.75).round() as i32;
    let dot = (em * 1.35).round() as i32;
    let gap = (em * 0.5).round() as i32;
    let rim = 3i32;
    let more = (key.card.more > 0).then(|| format!("+{} falando", key.card.more));
    // SAFETY: GDI objects made, drawn into a DIB of our own, flushed, copied out and let go here.
    unsafe {
        let dc = CreateCompatibleDC(None);
        if dc.is_invalid() {
            return None;
        }
        let font = |size: f32, weight: i32, face: windows::core::PCWSTR| -> HFONT {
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
                face,
            )
        };
        let name_font = font(em * 0.95, FW_BOLD.0 as i32, w!("Segoe UI"));
        let small = font(em * 0.72, FW_SEMIBOLD.0 as i32, w!("Segoe UI"));
        let icon = font(em * 0.8, FW_NORMAL.0 as i32, w!("Segoe MDL2 Assets"));
        let measure = |f: HFONT, text: &[u16]| {
            SelectObject(dc, HGDIOBJ(f.0));
            let mut size = SIZE::default();
            let _ = GetTextExtentPoint32W(dc, text, &mut size);
            (size.cx, size.cy)
        };
        let lines: Vec<(Vec<u16>, Option<Vec<u16>>)> = key
            .card
            .rows
            .iter()
            .map(|r| (wide(r.says()), r.after().map(|after| wide(&after))))
            .collect();
        let mut text_w = 0;
        for (name, far) in &lines {
            let mut w = measure(name_font, name).0;
            if let Some(far) = far {
                w += gap / 2 + measure(small, far).0;
            }
            text_w = text_w.max(w);
        }
        let more_w = more.as_ref().map(|m| wide(m));
        if let Some(m) = &more_w {
            text_w = text_w.max(measure(small, m).0);
        }
        let rows = lines.len() as i32;
        let more_h = if more.is_some() { (em * 1.1).round() as i32 } else { 0 };
        let width = pad + dot + gap + text_w + pad;
        let height = pad + rows * row_h + more_h + pad - (row_h - dot) / 2;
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
        let fill = |color: u32, shape: &dyn Fn()| {
            let brush = CreateSolidBrush(COLORREF(color));
            let before = SelectObject(dc, HGDIOBJ(brush.0));
            shape();
            SelectObject(dc, before);
            let _ = DeleteObject(HGDIOBJ(brush.0));
        };
        let radius = (em * 0.9).round() as i32;
        fill(RIM, &|| {
            let _ = RoundRect(dc, 0, 0, width + 1, height + 1, radius, radius);
        });
        fill(BG, &|| {
            let _ = RoundRect(dc, rim, rim, width - rim + 1, height - rim + 1, radius - rim, radius - rim);
        });
        SetBkMode(dc, TRANSPARENT);
        for (i, ((name, far), row)) in lines.iter().zip(&key.card.rows).enumerate() {
            let top = pad + i as i32 * row_h;
            let (dx, dy) = (pad, top);
            let (colour, sign) = row.sign();
            let mic = wide(sign);
            let (mic_w, mic_h) = measure(icon, &mic);
            fill(colour, &|| {
                let _ = Ellipse(dc, dx, dy, dx + dot + 1, dy + dot + 1);
            });
            SelectObject(dc, HGDIOBJ(icon.0));
            SetTextColor(dc, COLORREF(TEXT));
            let _ = TextOutW(dc, dx + (dot - mic_w) / 2, dy + (dot - mic_h) / 2, &mic);
            let (nw, nh) = measure(name_font, name);
            let tx = pad + dot + gap;
            SelectObject(dc, HGDIOBJ(name_font.0));
            SetTextColor(dc, COLORREF(if row.notice == Some(Notice::Connected) { FOUND } else { TEXT }));
            let _ = TextOutW(dc, tx, top + (dot - nh) / 2, name);
            if let Some(far) = far {
                let (_, fh) = measure(small, far);
                SelectObject(dc, HGDIOBJ(small.0));
                SetTextColor(dc, COLORREF(MUTED));
                let _ = TextOutW(dc, tx + nw + gap / 2, top + (dot - fh) / 2 + (nh - fh) / 4, far);
            }
        }
        if let Some(m) = &more_w {
            SelectObject(dc, HGDIOBJ(small.0));
            SetTextColor(dc, COLORREF(MUTED));
            let _ = TextOutW(dc, pad + dot + gap, pad + rows * row_h - (row_h - dot) / 2, m);
        }
        let _ = GdiFlush();
        let raw = std::slice::from_raw_parts(bits as *const u8, (width * height * 4) as usize).to_vec();
        SelectObject(dc, old_pen);
        SelectObject(dc, old_bitmap);
        let _ = DeleteObject(HGDIOBJ(bitmap.0));
        for f in [name_font, small, icon] {
            let _ = DeleteObject(HGDIOBJ(f.0));
        }
        let _ = DeleteDC(dc);
        let fade = f32::from(key.step) / FADE_STEPS;
        Some(downsample(&raw, width as usize, height as usize, 0.94 * fade))
    }
}

/// Half the size, each 2×2 averaged, as premultiplied BGRA: what GDI drew (on black) opaque, `alpha` over all.
pub(crate) fn downsample(raw: &[u8], width: usize, height: usize, alpha: f32) -> (u32, u32, Vec<u8>) {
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

struct Cached {
    key: PaintKey,
    format: DXGI_FORMAT,
    size: (u32, u32),
    view: ID3D11ShaderResourceView,
}

struct Renderer {
    device: ID3D11Device,
    quad: Quad,
    /// Each card's picture.
    cached: [Option<Cached>; 2],
}

// SAFETY: used only on the game's render thread (`Present`), behind the mutex.
unsafe impl Send for Renderer {}

static DRAWING: Mutex<Option<Result<Renderer, ()>>> = Mutex::new(None);

/// Draws the cards, fading, on each presented frame, while someone speaks in the Convoy or the multiplayer tells something
/// (the app says so only with the multiplayer on).
///
/// # Safety
/// `swapchain` is the game's live swap chain, on the render thread inside `Present`.
pub unsafe fn on_present(swapchain: *mut c_void) {
    let talkers = crate::bridge::get().and_then(|bridge| bridge.host.talkers.read()).unwrap_or_default();
    let cards = {
        let mut state = STATE.lock().unwrap_or_else(|e| e.into_inner());
        [state[0].step(card_of(&talkers)), state[1].step(notice_of(&talkers))]
    };
    if cards.iter().all(|(card, alpha)| card.rows.is_empty() || *alpha <= 0.0) || crate::telemetry::paused() {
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
                    .map(|quad| Renderer { device: device.clone(), quad, cached: [None, None] })
                    .map_err(|e| log!("voice card: couldn't make its quad: {e}")),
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
        for (which, (card, alpha)) in cards.into_iter().enumerate() {
            if card.rows.is_empty() || alpha <= 0.0 {
                continue;
            }
            let step = (alpha * FADE_STEPS).ceil().clamp(1.0, FADE_STEPS) as u8;
            let key = PaintKey { card, height_px: desc.Height, step };
            let cached = &mut renderer.cached[which];
            if cached.as_ref().is_none_or(|c| c.key != key || c.format != format) {
                let Some((w, h, pixels)) = paint(&key) else { continue };
                match crate::hints::upload(&device, w, h, &pixels, format) {
                    Ok(view) => *cached = Some(Cached { key, format, size: (w, h), view }),
                    Err(e) => {
                        log!("voice card: texture upload failed: {e}");
                        continue;
                    }
                }
            }
            let Some(tex) = cached else { continue };
            let (bw, bh) = (tex.size.0 as f32, tex.size.1 as f32);
            // Who speaks: at the left, a third of the way down, clear of the game's own HUD (the route advisor, the
            // mirrors). What the multiplayer tells: the top's middle, between the mirrors.
            let (left, top) = if which == 0 { (sw * 0.015, sh * 0.30) } else { ((sw - bw) / 2.0, sh * 0.045) };
            let rect =
                [left / sw * 2.0 - 1.0, 1.0 - top / sh * 2.0, (left + bw) / sw * 2.0 - 1.0, 1.0 - (top + bh) / sh * 2.0];
            if let Err(e) = renderer.quad.draw(&renderer.device, &context, swapchain, &tex.view, rect) {
                log!("voice card: draw failed: {e}");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use westplay_shared::{Talker, Talkers};

    fn talkers(me: bool, others: &[(&str, bool, f32)]) -> Talkers {
        let mut t = Talkers { me_talking: u32::from(me), ..Default::default() };
        for (i, (name, talking, metres)) in others.iter().enumerate() {
            t.talkers[i] = Talker::new(name, *talking, *metres);
            t.count += 1;
        }
        t
    }

    #[test]
    fn the_card_lists_the_player_first_then_whoever_speaks() {
        assert_eq!(card_of(&talkers(false, &[("Ana", false, 4.0)])), Card::default(), "no one speaking: no card");
        let card = card_of(&talkers(true, &[("Ana", false, 4.0), ("Bia", true, 12.4)]));
        assert_eq!(card.rows.len(), 2);
        assert!(card.rows[0].me && card.rows[0].name == "Você");
        assert_eq!((card.rows[1].name.as_str(), card.rows[1].metres), ("Bia", 12));
        assert_eq!(card.more, 0);
        let many: Vec<(&str, bool, f32)> = ["A", "B", "C", "D", "E", "F", "G"].iter().map(|n| (*n, true, 3.0)).collect();
        let card = card_of(&talkers(true, &many));
        assert_eq!(card.rows.len(), MOST_ROWS);
        assert_eq!(card.more, 7 - (MOST_ROWS - 1));
    }

    #[test]
    fn what_the_multiplayer_tells_has_a_card_of_its_own() {
        let mut told = talkers(false, &[("Ana", true, 4.0)]);
        told.set_notice(Notice::Connected, "Bia");
        let card = card_of(&told);
        assert_eq!(card.rows.iter().map(|r| r.says()).collect::<Vec<_>>(), ["Ana"]);
        let notice = notice_of(&told);
        assert_eq!((notice.rows[0].says(), notice.rows[0].after().as_deref()), ("Jogador encontrado", Some("Bia")));
        assert_eq!(notice_of(&talkers(true, &[])), Card::default());
        assert_eq!(card.more, 0);
        assert_eq!(told.heard().len(), 1, "the notice is not someone heard");
        let mut full = talkers(false, &[("X", false, 1.0); westplay_shared::MOST_TALKERS]);
        full.set_notice(Notice::Left, "Bia");
        assert_eq!(full.notice(), None, "no slot to spare");
        // To see it: MAXDEV_CARTAO=<file> writes the pixels (premultiplied BGRA) after the width and height.
        if let Ok(path) = std::env::var("MAXDEV_CARTAO") {
            for (kind, name) in [(Notice::Searching, ""), (Notice::Connected, "Amigo"), (Notice::Left, "Amigo"), (Notice::NotFound, "")] {
                let mut told = Talkers::default();
                told.set_notice(kind, name);
                let (w, h, pixels) = paint(&PaintKey { card: notice_of(&told), height_px: 1440, step: 6 }).unwrap();
                let bytes = [&w.to_le_bytes()[..], &h.to_le_bytes()[..], &pixels].concat();
                std::fs::write(format!("{path}{}", kind as i32), bytes).unwrap();
            }
        }
    }

    #[test]
    fn a_name_too_long_is_cut_whole_and_read_back() {
        let long = "ÁÁÁÁÁÁÁÁÁÁÁÁÁÁÁÁÁÁÁÁÁÁÁÁ";
        let talker = Talker::new(long, true, 1.0);
        let back = talker.name();
        assert!(long.starts_with(&back) && back.len() <= 32 && !back.is_empty());
    }

    #[test]
    fn the_card_paints_and_fades() {
        let card = card_of(&talkers(true, &[("Motorista", true, 8.0)]));
        let full = PaintKey { card, height_px: 1080, step: 6 };
        let (w, h, pixels) = paint(&full).expect("it paints");
        assert!(w > 60 && h > 30 && pixels.len() == (w * h * 4) as usize);
        assert!(pixels.chunks_exact(4).map(|p| p[3]).max().unwrap() > 230);
        let (_, _, faint) = paint(&PaintKey { step: 1, ..full }).unwrap();
        assert!(faint.chunks_exact(4).map(|p| p[3]).max().unwrap() < 60);
        assert!(paint(&PaintKey { card: Card::default(), height_px: 1080, step: 6 }).is_none());
    }
}
