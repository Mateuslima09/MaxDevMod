//! The radio waits for the cab (owner 2026-12-22: back from the game's menu "the radio shows before the whole cab"): the
//! game says where the cab is before it has drawn all of it. After a menu it's shown once the interior is really in the
//! picture (its depth, at a few places) and the frame's draws no longer grow.

use std::time::{Duration, Instant};

/// Where the interior is looked for (parts of the picture): the lower half, the dashboard and the seats.
const PLACES: [[f32; 2]; 5] = [[0.5, 0.85], [0.2, 0.8], [0.8, 0.8], [0.35, 0.95], [0.65, 0.95]];
/// Times it must be seen there.
const SEEN: u32 = 3;
/// Frames in a row without more draws than before (a twentieth more is still the same: the traffic).
const STILL: u32 = 12;
/// Shown anyway after this long (a view with no interior in those places, no depth to read).
const AT_MOST: Duration = Duration::from_secs(3);

pub struct Arrive {
    /// Since when the cab's place is known, while waiting.
    since: Option<Instant>,
    waiting: bool,
    seen: u32,
    still: u32,
    most: u32,
    turn: usize,
}

impl Arrive {
    pub fn new() -> Self {
        Self { since: None, waiting: true, seen: 0, still: 0, most: 0, turn: 0 }
    }

    /// In a menu (or loading): waited for anew.
    pub fn again(&mut self) {
        *self = Self::new();
    }

    pub fn waiting(&self) -> bool {
        self.waiting
    }

    /// Where to look now, in a picture of `size`.
    pub fn look(&mut self, size: [f32; 2]) -> [f32; 2] {
        self.turn = (self.turn + 1) % PLACES.len();
        [PLACES[self.turn][0] * size[0], PLACES[self.turn][1] * size[1]]
    }

    /// A frame with the cab's place known: `draws` the game's in it, `interior` an answer that came (whether it was
    /// there). How long it took, once it's in.
    pub fn frame(&mut self, now: Instant, draws: u32, interior: Option<bool>) -> Option<Duration> {
        let waited = now.saturating_duration_since(*self.since.get_or_insert(now));
        self.seen += u32::from(interior == Some(true));
        if draws > self.most + self.most / 20 {
            self.most = draws;
            self.still = 0;
        } else {
            self.still += 1;
        }
        if self.seen >= SEEN && self.still >= STILL || waited >= AT_MOST {
            self.waiting = false;
            return Some(waited);
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_waits_for_the_whole_cab_and_never_for_good() {
        let start = Instant::now();
        let at = |frame: u32| start + Duration::from_millis(u64::from(frame) * 16);
        let mut cab = Arrive::new();
        // Its place known, nothing drawn there yet.
        assert!((0..40).all(|f| cab.frame(at(f), 5_000, Some(false)).is_none()));
        // Coming in piece by piece.
        assert!((40..60).all(|f| cab.frame(at(f), 5_000 + (f - 39) * 400, Some(true)).is_none()));
        // All there.
        let shown = (60..100).find(|f| cab.frame(at(*f), 13_050, Some(true)).is_some()).unwrap();
        assert!(shown < 75 && !cab.waiting());
        // The next menu: again; with no depth to read, shown all the same.
        cab.again();
        assert!(cab.waiting());
        let shown = (0..400).find(|f| cab.frame(at(*f), 5_000, None).is_some()).unwrap();
        assert!(at(shown) - start >= AT_MOST);
    }
}
