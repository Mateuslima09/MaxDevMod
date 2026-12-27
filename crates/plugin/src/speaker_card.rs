//! The cards placing the cab's speakers shows (owner 2026-12-11 of the first one, a wall of plain text: "make this
//! menu nicer, prettier, elegant and functional"): in the MaxDevMod look of the key bar at the screen's bottom
//! (`hud`): dark smoked glass, a red accent, keys in their own keycaps, each kind's coloured dot.
//!
//! A card is rows of [`Bit`]s, laid out left to right ([`Bit::Fill`] pushes the rest of its row to the right edge,
//! a [`Bit::Section`] is as wide as the widest section of the card, so the rows' keys line up), painted with GDI's
//! text on the `hud`'s glass. Pixels are premultiplied BGRA, for `hints::upload`.

use std::ffi::c_void;

use windows::Win32::Foundation::{COLORREF, SIZE};
use windows::Win32::Graphics::Gdi::{
    ANTIALIASED_QUALITY, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CLIP_DEFAULT_PRECIS, CreateCompatibleDC,
    CreateDIBSection, CreateFontW, DEFAULT_CHARSET, DIB_RGB_COLORS, DeleteDC, DeleteObject, FW_BOLD, FW_SEMIBOLD,
    GdiFlush, GetTextExtentPoint32W, HFONT, HGDIOBJ, OUT_DEFAULT_PRECIS, SelectObject, SetBkMode, SetTextColor,
    TRANSPARENT, TextOutW,
};
use windows::core::w;

use crate::hud::{GRAPHITE, OBSIDIAN, RED, SILVER, blend_over, compose_key_capsule, composite_text, sd_round_rect};

/// The text's weights and sizes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Font {
    /// The card's title: small, bold, silver.
    Title,
    /// What a key does.
    Body,
    /// A kind's name, a number.
    Bold,
    /// A row's section, a note.
    Small,
}

/// A piece of a row.
#[derive(Clone, Debug, PartialEq)]
pub enum Bit {
    Text(String, u32, Font),
    /// A key in its keycap (`true`: the red one, the key that finishes).
    Key(String, bool),
    /// A kind's dot (0xRRGGBB).
    Dot(u32),
    /// Space, in the text's height.
    Gap(f32),
    /// The rest of the row to the card's right edge.
    Fill,
    /// A row's section name, as wide as the card's widest.
    Section(String),
}

/// A card: its rows, the first a title row (a red mark before it, a line under it) if `titled`.
pub struct Card {
    pub rows: Vec<Vec<Bit>>,
    pub titled: bool,
}

pub const MUTED: u32 = 0x9aa2ad;
pub const TEXT: u32 = 0xf2f3f5;
pub const SILVER_TEXT: u32 = 0xc3cad2;

/// A key's width (pixels) for its text's: at least a square-ish cap.
fn key_width(text_w: i32, key_h: i32, em: f32) -> i32 {
    (text_w + (em * 0.9) as i32).max((key_h as f32 * 1.15) as i32)
}

/// Each bit's width in a row (pixels), from the texts' (`measure`), the section's width and the key's height.
fn widths(row: &[Bit], measure: &dyn Fn(&str, Font) -> i32, section_w: i32, key_h: i32, em: f32) -> Vec<i32> {
    row.iter()
        .map(|bit| match bit {
            Bit::Text(t, _, f) => measure(t, *f),
            Bit::Key(t, _) => key_width(measure(t, Font::Bold), key_h, em),
            Bit::Dot(_) => (em * 0.72) as i32,
            Bit::Gap(g) => (em * g) as i32,
            Bit::Fill => 0,
            Bit::Section(_) => section_w,
        })
        .collect()
}

/// Paints `card`, `em` its text's height (pixels): its size and pixels (premultiplied BGRA).
pub fn paint(card: &Card, em: i32) -> Option<(u32, u32, Vec<u8>)> {
    let emf = em.max(10) as f32;
    let pad_x = (emf * 1.05) as i32;
    let pad_y = (emf * 0.8) as i32;
    let row_gap = (emf * 0.42) as i32;
    let key_h = (emf * 1.5) as i32;
    let title_h = (emf * 1.2) as i32;
    let rule_gap = (emf * 0.7) as i32;
    // SAFETY: GDI objects made, drawn into a DIB of our own, flushed, copied out and let go here, on this thread.
    unsafe {
        let dc = CreateCompatibleDC(None);
        if dc.is_invalid() {
            return None;
        }
        let font = |size: f32, bold: bool| -> HFONT {
            let weight = if bold { FW_BOLD.0 } else { FW_SEMIBOLD.0 } as i32;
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
        let fonts = [font(emf * 0.78, true), font(emf, false), font(emf, true), font(emf * 0.72, true)];
        let font_of = |f: Font| match f {
            Font::Title => fonts[0],
            Font::Body => fonts[1],
            Font::Bold => fonts[2],
            Font::Small => fonts[3],
        };
        let size_of = |text: &str, f: Font| -> (i32, i32) {
            SelectObject(dc, HGDIOBJ(font_of(f).0));
            let wide: Vec<u16> = text.encode_utf16().collect();
            let mut size = SIZE::default();
            let _ = GetTextExtentPoint32W(dc, &wide, &mut size);
            (size.cx, size.cy)
        };
        let measure = |text: &str, f: Font| size_of(text, f).0;
        let section_w = card
            .rows
            .iter()
            .flatten()
            .filter_map(|b| if let Bit::Section(s) = b { Some(measure(s, Font::Small)) } else { None })
            .max()
            .map_or(0, |w| w + (emf * 0.9) as i32);

        // The title row starts after the red mark: its room counted in its width.
        let mark_room = (emf * 0.62) as i32;
        let all: Vec<Vec<i32>> = card
            .rows
            .iter()
            .enumerate()
            .map(|(i, r)| {
                let mut ws = widths(r, &measure, section_w, key_h, emf);
                if card.titled && i == 0 {
                    ws.insert(0, mark_room);
                }
                ws
            })
            .collect();
        let inner_w = all.iter().map(|w| w.iter().sum::<i32>()).max().unwrap_or(0);
        let width = inner_w + pad_x * 2;
        let heights: Vec<i32> =
            (0..card.rows.len()).map(|i| if card.titled && i == 0 { title_h } else { key_h }).collect();
        let rule = card.titled && card.rows.len() > 1;
        let height = pad_y * 2
            + heights.iter().sum::<i32>()
            + row_gap * (card.rows.len() as i32 - 1).max(0)
            + if rule { rule_gap } else { 0 };
        if width <= 0 || height <= 0 || width > 8192 || height > 4096 {
            for f in &fonts {
                let _ = DeleteObject(HGDIOBJ(f.0));
            }
            let _ = DeleteDC(dc);
            return None;
        }

        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of_header(),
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
            for f in &fonts {
                let _ = DeleteObject(HGDIOBJ(f.0));
            }
            let _ = DeleteDC(dc);
            return None;
        };
        let old = SelectObject(dc, HGDIOBJ(bitmap.0));
        SetBkMode(dc, TRANSPARENT);

        // Where each bit is, the texts drawn (white on black: the glass goes under them after).
        enum Shape {
            Key([f32; 4], bool),
            Dot(f32, f32, f32, u32),
            Mark([f32; 4]),
        }
        let mut shapes = Vec::new();
        let mut top = pad_y;
        let mut rule_y = None;
        for (i, (row, ws)) in card.rows.iter().zip(&all).enumerate() {
            let h = heights[i];
            let row_w: i32 = ws.iter().sum();
            let fill = inner_w - row_w;
            let mut x = pad_x;
            if card.titled && i == 0 {
                // The red mark before the title.
                let mh = emf * 0.9;
                let my = top as f32 + (h as f32 - mh) / 2.0;
                shapes.push(Shape::Mark([x as f32, my, x as f32 + emf * 0.22, my + mh]));
            }
            let ws = if card.titled && i == 0 {
                x += ws[0];
                &ws[1..]
            } else {
                &ws[..]
            };
            for (bit, &bw) in row.iter().zip(ws) {
                let text_at = |x: i32, text: &str, f: Font, colour: u32| {
                    let (_, th) = size_of(text, f);
                    SelectObject(dc, HGDIOBJ(font_of(f).0));
                    SetTextColor(dc, colorref(colour));
                    let wide: Vec<u16> = text.encode_utf16().collect();
                    let _ = TextOutW(dc, x, top + (h - th) / 2, &wide);
                };
                match bit {
                    Bit::Text(t, colour, f) => text_at(x, t, *f, *colour),
                    Bit::Section(t) => text_at(x, t, Font::Small, 0x6d7581),
                    Bit::Key(t, red) => {
                        let rect = [x as f32, top as f32 + 1.0, (x + bw) as f32, (top + h) as f32 - 1.0];
                        shapes.push(Shape::Key(rect, *red));
                        let tw = measure(t, Font::Bold);
                        text_at(x + (bw - tw) / 2, t, Font::Bold, 0xffffff);
                    }
                    Bit::Dot(rgb) => {
                        shapes.push(Shape::Dot(x as f32 + bw as f32 / 2.0, (top + h / 2) as f32, emf * 0.3, *rgb))
                    }
                    Bit::Gap(_) => {}
                    Bit::Fill => x += fill,
                }
                x += bw;
            }
            top += h + row_gap;
            if card.titled && i == 0 && rule {
                rule_y = Some(top - row_gap + rule_gap / 2 + row_gap / 2);
                top += rule_gap;
            }
        }
        let _ = GdiFlush();
        let text = std::slice::from_raw_parts(bits as *const u8, (width * height * 4) as usize).to_vec();
        SelectObject(dc, old);
        let _ = DeleteObject(HGDIOBJ(bitmap.0));
        for f in &fonts {
            let _ = DeleteObject(HGDIOBJ(f.0));
        }
        let _ = DeleteDC(dc);

        let (w, h) = (width as u32, height as u32);
        let mut pixels = vec![0u8; (w * h * 4) as usize];
        glass(&mut pixels, w, h, emf * 0.85);
        if let Some(y) = rule_y {
            for x in pad_x..width - pad_x {
                let t = (x - pad_x) as f32 / inner_w.max(1) as f32;
                // Red at the left, fading to silver: the card's accent.
                let red = (1.0 - t * 2.5).clamp(0.0, 1.0);
                let rgb = [0, 1, 2].map(|i| SILVER[i] + (RED[i] - SILVER[i]) * red);
                blend_over(&mut pixels[((y as u32 * w + x as u32) * 4) as usize..][..4], rgb, 0.22 + 0.5 * red);
            }
        }
        for shape in &shapes {
            match *shape {
                Shape::Key(rect, red) => {
                    compose_key_capsule(&mut pixels, w, h, rect, (rect[3] - rect[1]) * 0.3);
                    if red {
                        rim(&mut pixels, w, h, rect, (rect[3] - rect[1]) * 0.3, RED, 0.95);
                    }
                }
                Shape::Dot(cx, cy, r, rgb) => dot(&mut pixels, w, h, cx, cy, r, rgb),
                Shape::Mark(rect) => fill(&mut pixels, w, h, rect, (rect[2] - rect[0]) / 2.0, RED, 1.0),
            }
        }
        composite_text(&mut pixels, &text, w, h);
        Some((w, h, pixels))
    }
}

fn size_of_header() -> u32 {
    std::mem::size_of::<BITMAPINFOHEADER>() as u32
}

fn colorref(rgb: u32) -> COLORREF {
    COLORREF(((rgb & 0xff) << 16) | (rgb & 0xff00) | ((rgb >> 16) & 0xff))
}

fn channels(rgb: u32) -> [f32; 3] {
    [((rgb >> 16) & 0xff) as f32, ((rgb >> 8) & 0xff) as f32, (rgb & 0xff) as f32]
}

/// The card's body: smoked glass, graphite to obsidian, a silver rim brighter on top, a red glow along the top.
pub(crate) fn glass(pixels: &mut [u8], w: u32, h: u32, radius: f32) {
    let rect = [0.5, 0.5, w as f32 - 0.5, h as f32 - 0.5];
    for y in 0..h {
        let py = y as f32 + 0.5;
        let v = py / h as f32;
        for x in 0..w {
            let px = x as f32 + 0.5;
            let d = sd_round_rect(px, py, rect, radius);
            let out = &mut pixels[((y * w + x) * 4) as usize..][..4];
            let cover = (0.5 - d).clamp(0.0, 1.0);
            if cover > 0.0 {
                let mix = (1.0 - v).powf(1.4);
                let rgb = [0, 1, 2].map(|i| OBSIDIAN[i] + (GRAPHITE[i] - OBSIDIAN[i]) * mix);
                blend_over(out, rgb, 0.9 * cover);
                // A soft red light along the top edge.
                let top = (1.0 - py / (radius * 1.6)).clamp(0.0, 1.0);
                if top > 0.0 {
                    let middle = 1.0 - ((px / w as f32) - 0.5).abs() * 2.0;
                    blend_over(out, RED, top * top * 0.16 * middle.max(0.0) * cover);
                }
            }
            let border = (1.0 - (d + 0.6).abs()).clamp(0.0, 1.0);
            if border > 0.0 {
                blend_over(out, SILVER, border * (0.42 - 0.22 * v));
            }
        }
    }
}

/// A rounded rectangle filled with `rgb`.
pub(crate) fn fill(pixels: &mut [u8], w: u32, h: u32, rect: [f32; 4], radius: f32, rgb: [f32; 3], alpha: f32) {
    each_near(w, h, rect, |x, y| {
        let d = sd_round_rect(x as f32 + 0.5, y as f32 + 0.5, rect, radius);
        let cover = (0.5 - d).clamp(0.0, 1.0);
        if cover > 0.0 {
            blend_over(&mut pixels[((y * w + x) * 4) as usize..][..4], rgb, alpha * cover);
        }
    });
}

/// A rounded rectangle's rim in `rgb`.
pub(crate) fn rim(pixels: &mut [u8], w: u32, h: u32, rect: [f32; 4], radius: f32, rgb: [f32; 3], alpha: f32) {
    each_near(w, h, rect, |x, y| {
        let d = sd_round_rect(x as f32 + 0.5, y as f32 + 0.5, rect, radius);
        let border = (1.1 - (d + 0.55).abs()).clamp(0.0, 1.0);
        if border > 0.0 {
            blend_over(&mut pixels[((y * w + x) * 4) as usize..][..4], rgb, alpha * border);
        }
    });
}

/// A kind's dot: its colour, a thin white rim.
fn dot(pixels: &mut [u8], w: u32, h: u32, cx: f32, cy: f32, r: f32, rgb: u32) {
    let rect = [cx - r - 2.0, cy - r - 2.0, cx + r + 2.0, cy + r + 2.0];
    let colour = channels(rgb);
    each_near(w, h, rect, |x, y| {
        let d = (x as f32 + 0.5 - cx).hypot(y as f32 + 0.5 - cy) - r;
        let out = &mut pixels[((y * w + x) * 4) as usize..][..4];
        let cover = (0.5 - d).clamp(0.0, 1.0);
        if cover > 0.0 {
            blend_over(out, colour, cover);
        }
        let border = (1.0 - (d + 0.6).abs()).clamp(0.0, 1.0);
        if border > 0.0 {
            blend_over(out, [255.0; 3], border * 0.85);
        }
    });
}

fn each_near(w: u32, h: u32, rect: [f32; 4], mut f: impl FnMut(u32, u32)) {
    let (x0, y0) = ((rect[0].floor() as i32 - 2).max(0) as u32, (rect[1].floor() as i32 - 2).max(0) as u32);
    let (x1, y1) =
        ((rect[2].ceil() as i32 + 2).clamp(0, w as i32) as u32, (rect[3].ceil() as i32 + 2).clamp(0, h as i32) as u32);
    for y in y0..y1 {
        for x in x0..x1 {
            f(x, y);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fill_pushes_the_rest_right_and_sections_line_up() {
        let measure = |t: &str, _: Font| t.chars().count() as i32 * 10;
        let row = [
            Bit::Section("ADD".into()),
            Bit::Key("1".into(), false),
            Bit::Fill,
            Bit::Text("ok".into(), TEXT, Font::Body),
        ];
        let ws = widths(&row, &measure, 60, 24, 16.0);
        assert_eq!(ws[0], 60, "as wide as the card's widest section");
        assert_eq!(ws[1], key_width(10, 24, 16.0));
        assert_eq!((ws[2], ws[3]), (0, 20));
        assert!(key_width(10, 24, 16.0) >= 27, "a one-letter key is a cap, not a sliver");
        assert_eq!(colorref(0x112233), COLORREF(0x332211));
    }

    #[test]
    fn a_card_paints_premultiplied_with_clear_corners() {
        let card = Card {
            rows: vec![
                vec![
                    Bit::Text("SPEAKERS".into(), SILVER_TEXT, Font::Title),
                    Bit::Fill,
                    Bit::Dot(0x3b82f6),
                    Bit::Text("2".into(), TEXT, Font::Bold),
                ],
                vec![
                    Bit::Section("ADD".into()),
                    Bit::Key("1".into(), false),
                    Bit::Dot(0x22c55e),
                    Bit::Text("Mids".into(), TEXT, Font::Body),
                ],
                vec![Bit::Fill, Bit::Key("Enter".into(), true), Bit::Text("Done".into(), TEXT, Font::Body)],
            ],
            titled: true,
        };
        let (w, h, px) = paint(&card, 16).expect("painted");
        assert_eq!(px.len(), (w * h * 4) as usize);
        assert!(w > 100 && h > 60);
        assert!(px.chunks_exact(4).all(|p| p[0] <= p[3] && p[1] <= p[3] && p[2] <= p[3]));
        assert!(px[3] < 40, "the corner is (nearly) clear");
        let middle = &px[(((h / 2) * w + w / 2) * 4) as usize..][..4];
        assert!(middle[3] > 200, "the body is solid enough to read on");
    }
}
