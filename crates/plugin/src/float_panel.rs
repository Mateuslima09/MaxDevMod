//! The floating screen put against the cab's panel, as the PX radio is (owner 2026-12-22: "the radio stays locked in
//! its place when I look aside or change seats; I want that for the screen").
//!
//! Screen and radio are placed by the same cab; what slides is what stands in the air: the game takes the driver's
//! head some 11 cm forward looking aside, and what's nearer than the panel moves over it (parallax). So the screen is
//! taken along the look till it touches what the game drew behind it (`cab_depth`), its size by as much: from the eyes
//! nothing changes, and it no longer slides. What's asked for is measured over some frames, a point at a time.

use crate::cab_depth::Reader;
use crate::dirt_render::M4;
use crate::log;

type V3 = [f32; 3];

/// The points looked at, across and up the screen's frame.
const ACROSS: usize = 3;
const POINTS: usize = ACROSS * 3;
/// Nearer than this part of the way to the screen: the hands, never the panel.
const IN_FRONT: f32 = 0.35;
/// This many points about as far (within `ALIKE`) are a surface: the truck's own tablet before the dashboard, not a
/// stalk or the steering wheel's rim. (Owner's pictures 2026-12-22: the screen stood half as far again as the tablet.)
const SURFACE: usize = 3;
const ALIKE: f32 = 1.15;
/// Left between the screen and the panel (metres).
const GAP: f32 = 0.012;
/// The head moved this far while measuring (metres): begun again, this many times at most.
const HEAD_MOVED: f32 = 0.02;
const AGAIN: u32 = 8;
/// Given up after this many frames (the cab's depth never there).
const FRAMES: u32 = 600;

/// What came of it.
#[derive(Debug, PartialEq)]
pub enum Done {
    /// To be this many times as far from these eyes (the cab's space), and as big.
    Scaled(f32, V3),
    /// Nothing of the cab behind it (the road through the glass), or no depth to read.
    Nothing,
}

pub struct Snap {
    /// Whose, for the log.
    name: &'static str,
    reader: Reader<(usize, f32)>,
    asked: bool,
    eye: Option<V3>,
    /// How many times as far as the screen the cab is at each point: measured or not, and seen or not.
    found: [Option<Option<f32>>; POINTS],
    frames: u32,
    again: u32,
}

impl Snap {
    pub const fn new(name: &'static str) -> Self {
        Self {
            name,
            reader: Reader { texel: None, asked: None },
            asked: false,
            eye: None,
            found: [None; POINTS],
            frames: 0,
            again: 0,
        }
    }

    pub fn ask(&mut self) {
        self.begin();
        (self.asked, self.frames, self.again) = (true, 0, 0);
    }

    pub fn drop_it(&mut self) {
        self.asked = false;
        self.begin();
    }

    fn begin(&mut self) {
        self.reader.forget();
        self.eye = None;
        self.found = [None; POINTS];
    }

    /// A frame on: `place` the screen seen from the camera, `frame` its left, bottom, right and top, `eye` the
    /// camera in the cab's space.
    ///
    /// # Safety
    /// On the game's render thread.
    pub unsafe fn step(&mut self, picture: [f32; 2], projection: &M4, place: &M4, frame: [f32; 4], eye: V3) -> Option<Done> {
        if !self.asked {
            return None;
        }
        self.frames += 1;
        if self.frames > FRAMES {
            log!("{}: the cab's depth never came (points read: {})", self.name, self.found.iter().flatten().count());
            self.drop_it();
            return Some(Done::Nothing);
        }
        let from = *self.eye.get_or_insert(eye);
        if (0..3).map(|i| (eye[i] - from[i]).powi(2)).sum::<f32>().sqrt() > HEAD_MOVED {
            self.again += 1;
            if self.again > AGAIN {
                self.drop_it();
                return Some(Done::Nothing);
            }
            self.begin();
            return None;
        }
        // The next point in the picture; those out of it can't be told.
        let next = loop {
            let Some(i) = self.found.iter().position(Option::is_none) else {
                let factor = factor_of(&self.found, -place[2][3]);
                log!("{}: the cab behind its points, in times its {:.2} m: {:.2?}", self.name, -place[2][3], self.found.map(Option::flatten));
                self.drop_it();
                return Some(factor.map_or(Done::Nothing, |factor| Done::Scaled(factor, from)));
            };
            match seen_at(projection, place, frame, i) {
                Some((ndc, away)) => break (i, ndc, away),
                None => self.found[i] = Some(None),
            }
        };
        let (i, ndc, away) = next;
        let pixel = [(ndc[0] * 0.5 + 0.5) * picture[0], (0.5 - ndc[1] * 0.5) * picture[1]];
        // SAFETY: on the game's render thread (the caller's contract).
        if let Some((there, (i, away))) = unsafe { self.reader.step(pixel, picture, projection, (i, away)) } {
            self.found[i] = Some(there.map(|there| there / away));
        }
        None
    }
}

/// Where point `i` of the frame is in the picture (-1 to 1), and how far ahead; `None`: out of it.
fn seen_at(projection: &M4, place: &M4, [left, bottom, right, top]: [f32; 4], i: usize) -> Option<([f32; 2], f32)> {
    let part = |n: usize| 0.04 + 0.92 * n as f32 / 2.0;
    let (x, y) = (left + (right - left) * part(i % ACROSS), bottom + (top - bottom) * part(i / ACROSS));
    let v: V3 = std::array::from_fn(|r| place[r][0] * x + place[r][1] * y + place[r][3]);
    let away = -v[2];
    if away < 0.05 {
        return None;
    }
    let ndc = [0, 1].map(|r| (projection[r][0] * v[0] + projection[r][1] * v[1] + projection[r][2] * v[2]) / away);
    ndc.iter().all(|n| n.abs() < 0.99).then_some((ndc, away))
}

/// How many times as far the screen goes, from what was found at its points: onto the nearest surface among them; with
/// too few points for one, onto the middle one.
fn factor_of(found: &[Option<Option<f32>>; POINTS], away: f32) -> Option<f32> {
    let mut there: Vec<f32> = found.iter().flatten().flatten().copied().filter(|k| *k > IN_FRONT).collect();
    there.sort_by(f32::total_cmp);
    let surface = there.windows(SURFACE).find(|w| w[SURFACE - 1] <= w[0] * ALIKE).map(|w| w[0]);
    let first = surface.or_else(|| there.get(there.len() / 2).copied())?;
    Some(first - GAP / away.max(0.1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_goes_to_the_first_of_the_panel_it_touches() {
        let mut found = [Some(Some(1.5)); POINTS];
        found[1] = Some(Some(1.35));
        assert!((factor_of(&found, 1.2).unwrap() - 1.34).abs() < 1e-4);
        // One point alone, much nearer: something thin, left out.
        found[1] = Some(Some(0.8));
        assert!((factor_of(&found, 1.2).unwrap() - 1.49).abs() < 1e-4);
        // The rim over two of its points, a hand, and the glass above: only the panel counts.
        let of = |points: &[f32]| {
            let mut all = [Some(None); POINTS];
            points.iter().enumerate().for_each(|(i, k)| all[i] = Some(Some(*k)));
            factor_of(&all, 1.2)
        };
        assert!((of(&[1.4, 1.42, 0.5, 0.52, 0.2, 0.9, 1.41]).unwrap() - 1.39).abs() < 1e-4);
        // The owner's picture: the truck's tablet nearer than the dashboard's top, both behind it.
        assert!((of(&[0.65, 0.66, 0.67, 1.2, 1.21, 1.22]).unwrap() - 0.64).abs() < 1e-4);
        // Only a corner of the panel.
        assert!((of(&[1.1]).unwrap() - 1.09).abs() < 1e-4);
        assert_eq!(factor_of(&[Some(None); POINTS], 1.0), None);
    }

    #[test]
    fn its_points_are_where_it_is_seen() {
        let lens: M4 = [[0.9, 0.0, 0.0, 0.0], [0.0, 1.7, 0.0, 0.0], [0.0, 0.0, 0.0066, 0.1], [0.0, 0.0, -1.0, 0.0]];
        let mut place = [[0.0; 4]; 4];
        (0..4).for_each(|i| place[i][i] = 1.0);
        place[2][3] = -1.0;
        let frame = [-0.16, -0.11, 0.16, 0.095];
        let (ndc, away) = seen_at(&lens, &place, frame, 4).unwrap();
        assert!(ndc[0].abs() < 1e-5 && (away - 1.0).abs() < 1e-6);
        assert!(seen_at(&lens, &place, frame, 0).unwrap().0[0] < -0.1);
        // Beside the picture, or behind the camera: not told.
        place[0][3] = 3.0;
        assert_eq!(seen_at(&lens, &place, frame, 4), None);
        (place[0][3], place[2][3]) = (0.0, 1.0);
        assert_eq!(seen_at(&lens, &place, frame, 4), None);
    }
}
