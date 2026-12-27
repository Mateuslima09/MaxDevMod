//! The radio's display: drawn here whenever what it says changes, as the ink's cover (0 to 255), its letters a 5x7
//! dot matrix and its numbers seven segments, as a real one's.

use super::state::{MODES, Radio};

pub const WIDTH: usize = 512;
pub const HEIGHT: usize = 182;

/// What it says.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Said {
    pub radio: Radio,
    /// A knob just turned: its name and number in the frequency's place.
    pub knob: Option<(&'static str, u8)>,
    /// The meter's bars, of [`BARS`].
    pub bars: u8,
    pub sending: bool,
}

pub const BARS: u8 = 11;

struct Ink(Vec<f32>);

impl Ink {
    /// A box with its edges smoothed; `lean` moves each row right as it goes up.
    fn block(&mut self, x: f32, y: f32, w: f32, h: f32) {
        for py in (y.floor().max(0.0) as usize)..((y + h).ceil() as usize).min(HEIGHT) {
            for px in (x.floor().max(0.0) as usize)..((x + w).ceil() as usize).min(WIDTH) {
                let cover = |from: f32, long: f32, at: usize| {
                    ((from + long).min(at as f32 + 1.0) - from.max(at as f32)).clamp(0.0, 1.0)
                };
                let ink = &mut self.0[py * WIDTH + px];
                *ink = (*ink + cover(x, w, px) * cover(y, h, py)).min(1.0);
            }
        }
    }

    /// A segment: a line with its ends pointed, `thick` across.
    fn segment(&mut self, a: [f32; 2], b: [f32; 2], thick: f32) {
        let half = thick / 2.0;
        let (x0, x1) = (a[0].min(b[0]) - thick, a[0].max(b[0]) + thick);
        let (y0, y1) = (a[1].min(b[1]) - thick, a[1].max(b[1]) + thick);
        let long = (b[0] - a[0]).hypot(b[1] - a[1]);
        let along = [(b[0] - a[0]) / long, (b[1] - a[1]) / long];
        for py in (y0.max(0.0) as usize)..(y1.max(0.0) as usize + 1).min(HEIGHT) {
            for px in (x0.max(0.0) as usize)..(x1.max(0.0) as usize + 1).min(WIDTH) {
                let p = [px as f32 + 0.5 - a[0], py as f32 + 0.5 - a[1]];
                let u = p[0] * along[0] + p[1] * along[1];
                let v = (p[1] * along[0] - p[0] * along[1]).abs();
                let end = u.min(long - u);
                let inside = (half - v).min((end + half - v) * 0.707);
                let ink = &mut self.0[py * WIDTH + px];
                *ink = ink.max((inside + 0.5).clamp(0.0, 1.0));
            }
        }
    }

    /// One seven-segment digit, `h` high from its top-left corner; its width is told.
    fn digit(&mut self, n: u8, x: f32, y: f32, h: f32) -> f32 {
        // a (top), b, c (right), d (bottom), e, f (left), g (middle).
        const LIT: [u8; 10] = [0x3f, 0x06, 0x5b, 0x4f, 0x66, 0x6d, 0x7d, 0x07, 0x7f, 0x6f];
        let (w, thick) = (h * 0.52, h * 0.135);
        let half = thick / 2.0;
        let gap = thick * 0.62;
        // Leaning a little, as they do.
        let at = |px: f32, py: f32| [x + px + (h - py) * 0.09, y + py];
        let (l, r, t, m, b) = (half, w - half, half, h / 2.0, h - half);
        let lines = [
            (at(l + gap, t), at(r - gap, t)),
            (at(r, t + gap), at(r, m - gap)),
            (at(r, m + gap), at(r, b - gap)),
            (at(l + gap, b), at(r - gap, b)),
            (at(l, m + gap), at(l, b - gap)),
            (at(l, t + gap), at(l, m - gap)),
            (at(l + gap, m), at(r - gap, m)),
        ];
        for (i, (from, to)) in lines.into_iter().enumerate() {
            if LIT[usize::from(n % 10)] & (1 << i) != 0 {
                self.segment(from, to, thick);
            }
        }
        w
    }

    fn text(&mut self, said: &str, x: f32, y: f32, dot: f32) {
        let mut x = x;
        for letter in said.chars() {
            for (column, bits) in glyph(letter).into_iter().enumerate() {
                for row in (0..7).filter(|row| bits & (1 << row) != 0) {
                    self.block(x + column as f32 * dot, y + row as f32 * dot, dot, dot);
                }
            }
            x += dot * 6.0;
        }
    }
}

/// The classic 5x7 letters: a column each, its top dot the lowest bit.
fn glyph(letter: char) -> [u8; 5] {
    match letter {
        '0' => [0x3e, 0x51, 0x49, 0x45, 0x3e],
        '1' => [0x00, 0x42, 0x7f, 0x40, 0x00],
        '2' => [0x42, 0x61, 0x51, 0x49, 0x46],
        '3' => [0x21, 0x41, 0x45, 0x4b, 0x31],
        '4' => [0x18, 0x14, 0x12, 0x7f, 0x10],
        '5' => [0x27, 0x45, 0x45, 0x45, 0x39],
        '6' => [0x3c, 0x4a, 0x49, 0x49, 0x30],
        '7' => [0x01, 0x71, 0x09, 0x05, 0x03],
        '8' => [0x36, 0x49, 0x49, 0x49, 0x36],
        '9' => [0x06, 0x49, 0x49, 0x29, 0x1e],
        'A' => [0x7e, 0x11, 0x11, 0x11, 0x7e],
        'B' => [0x7f, 0x49, 0x49, 0x49, 0x36],
        'C' => [0x3e, 0x41, 0x41, 0x41, 0x22],
        'D' => [0x7f, 0x41, 0x41, 0x22, 0x1c],
        'E' => [0x7f, 0x49, 0x49, 0x49, 0x41],
        'F' => [0x7f, 0x09, 0x09, 0x09, 0x01],
        'H' => [0x7f, 0x08, 0x08, 0x08, 0x7f],
        'I' => [0x00, 0x41, 0x7f, 0x41, 0x00],
        'L' => [0x7f, 0x40, 0x40, 0x40, 0x40],
        'M' => [0x7f, 0x02, 0x0c, 0x02, 0x7f],
        'N' => [0x7f, 0x04, 0x08, 0x10, 0x7f],
        'O' => [0x3e, 0x41, 0x41, 0x41, 0x3e],
        'P' => [0x7f, 0x09, 0x09, 0x09, 0x06],
        'Q' => [0x3e, 0x41, 0x51, 0x21, 0x5e],
        'R' => [0x7f, 0x09, 0x19, 0x29, 0x46],
        'S' => [0x46, 0x49, 0x49, 0x49, 0x31],
        'T' => [0x01, 0x01, 0x7f, 0x01, 0x01],
        'U' => [0x3f, 0x40, 0x40, 0x40, 0x3f],
        'V' => [0x1f, 0x20, 0x40, 0x20, 0x1f],
        'X' => [0x63, 0x14, 0x08, 0x14, 0x63],
        'z' => [0x44, 0x64, 0x54, 0x4c, 0x44],
        '/' => [0x20, 0x10, 0x08, 0x04, 0x02],
        '-' => [0x08, 0x08, 0x08, 0x08, 0x08],
        _ => [0; 5],
    }
}

/// The display's picture and its smaller copies (mipmaps), the biggest first: (width, height, cover).
pub fn draw(said: &Said) -> Vec<(usize, usize, Vec<u8>)> {
    let mut ink = Ink(vec![0.0; WIDTH * HEIGHT]);
    let r = &said.radio;
    ink.text("CANAL", 24.0, 20.0, 2.4);
    ink.text(MODES[usize::from(r.mode) % 4], 142.0, 20.0, 2.4);
    if r.beep > 0 {
        ink.text(&format!("BIP {}", r.beep), 226.0, 20.0, 2.4);
    } else {
        ink.text("BIP -", 226.0, 20.0, 2.4);
    }
    if let Some((name, n)) = said.knob {
        ink.text(name, 26.0, 60.0, 5.0);
        ink.digit(n / 10, 140.0, 56.0, 42.0);
        ink.digit(n % 10, 172.0, 56.0, 42.0);
    } else {
        let khz = r.khz();
        let mut x = 24.0;
        for (i, power) in [10_000, 1_000, 100, 10, 1].into_iter().enumerate() {
            if i == 2 {
                ink.block(x - 2.0, 92.0, 6.0, 6.0);
                x += 10.0;
            }
            x += ink.digit((khz / power % 10) as u8, x, 56.0, 42.0) + 11.0;
        }
        ink.text("MHz", 262.0, 81.0, 2.4);
    }
    for (i, n) in [r.channel / 10, r.channel % 10].into_iter().enumerate() {
        ink.digit(n, 352.0 + i as f32 * 66.0, 22.0, 90.0);
    }
    for i in 0..said.bars.min(BARS) {
        let h = 12.0 + f32::from(i) * 2.5;
        ink.block(24.0 + f32::from(i) * 22.0, 160.0 - h, 14.0, h);
    }
    ink.text("S/RF", 274.0, 143.0, 2.4);
    if r.scan {
        ink.text("VARRE", 350.0, 143.0, 2.4);
    } else if r.mute {
        ink.text("MUDO", 356.0, 143.0, 2.4);
    }
    if said.sending {
        // Lit the other way round: a block with the letters let through.
        let mut letters = Ink(vec![0.0; WIDTH * HEIGHT]);
        letters.text("TX", 452.0, 141.0, 2.8);
        ink.block(445.0, 135.0, 45.0, 32.0);
        for (ink, letter) in ink.0.iter_mut().zip(&letters.0) {
            *ink = (*ink - letter).max(0.0);
        }
    }
    let mut now = (WIDTH, HEIGHT, ink.0);
    let mut out = Vec::new();
    loop {
        out.push((now.0, now.1, now.2.iter().map(|v| (v * 255.0) as u8).collect()));
        if now.0 == 1 && now.1 == 1 {
            return out;
        }
        let (w, h) = ((now.0 / 2).max(1), (now.1 / 2).max(1));
        let at = |x: usize, y: usize| now.2[y.min(now.1 - 1) * now.0 + x.min(now.0 - 1)];
        let small = (0..w * h)
            .map(|i| {
                let (x, y) = (i % w * 2, i / w * 2);
                (at(x, y) + at(x + 1, y) + at(x, y + 1) + at(x + 1, y + 1)) / 4.0
            })
            .collect();
        now = (w, h, small);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_says_the_channel_and_changes_with_it() {
        let mut said = Said { radio: Radio::default(), knob: None, bars: 3, sending: false };
        let nineteen = draw(&said);
        assert_eq!((nineteen[0].0, nineteen[0].1), (WIDTH, HEIGHT));
        assert_eq!(nineteen.last().map(|m| (m.0, m.1)), Some((1, 1)));
        said.radio.channel = 18;
        assert_ne!(draw(&said)[0].2, nineteen[0].2);
    }

    #[test]
    fn every_letter_it_uses_is_drawn() {
        let all = MODES.concat() + "CANALBIP0123456789MHzS/RFVARREMUDOTXVOLSQL-";
        assert!(all.chars().all(|c| glyph(c) != [0; 5]), "one is missing");
    }
}
