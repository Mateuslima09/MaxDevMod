//! Eating and drinking on foot (owner 2026-12-29: "eating and drinking water outside the cab", "in the multiplayer too"): what's
//! held in the hand beside the body's animation (`animation::Gesture::EATING`, `DRINKING`; `comer/come_bebe.py`), bitten
//! as it goes, and what's heard. The player's own and the other players' (`remote`) alike, drawn by `held_draw`.

use super::animation::{Gesture, Gesturing, Smoked};
use super::body_sounds::Sound;
use crate::held_draw::Item;
use westplay_shared::needs::{HAD_DRINK, HAD_ITEMS, had_word};

type V3 = [f32; 3];

/// Where it is in the hand: 12 bytes a row, its middle in the person's space (millimetres), then the ways up it and to
/// its side (127ths). Raised and a round of it standing, then walking: raised, two cycles of three, setting off and
/// stopping, lowered. By the people's first letters: eating, drinking.
macro_rules! hands {
    ($($prefix:literal),*) => {
        [$(($prefix, [include_bytes!(concat!("hand_items/", $prefix, "_eat.bin")), include_bytes!(concat!("hand_items/", $prefix, "_drink.bin"))])),*]
    };
}
const HANDS: [(&str, [&[u8; ROWS * 12]; 2]); 8] = hands!["wx", "wb", "wh", "wc", "wg", "wo", "wt", "wm"];
/// The same sitting on the beach chair (owner 2026-12-31; `sentado/fuma_come_sentado.py`): raised and a round of it.
macro_rules! seated {
    ($($prefix:literal),*) => {
        [$(($prefix, [include_bytes!(concat!("hand_items/", $prefix, "_seat_eat.bin")), include_bytes!(concat!("hand_items/", $prefix, "_seat_drink.bin"))])),*]
    };
}
const SEATED: [(&str, [&[u8; STANDING * 12]; 2]); 8] = seated!["wx", "wb", "wh", "wc", "wg", "wo", "wt", "wm"];
const STANDING: usize = 215;
const ROWS: usize = STANDING + 272 + 192 + 3104 + 256;

/// Frames into it: each bite and each sip.
const BITES: [f32; 4] = [92.0, 131.0, 272.0, 311.0];
const SIPS: [f32; 2] = [100.0, 280.0];
/// Its last mouthful: nothing's left of what's bitten.
const EATEN: f32 = 335.0;
/// Seen from this far into the arm being raised (frames), and until as far from its end lowered.
const TAKEN: f32 = 5.0;

/// One person's.
#[derive(Default)]
pub(super) struct Meal {
    /// How far into it (frames after it was raised).
    at: Option<f32>,
    pub heard: Vec<Sound>,
}

/// The gesture for what was had; none for what isn't eaten or drunk.
pub(super) fn gesture_for(item: usize) -> Option<usize> {
    match had_word(HAD_ITEMS.get(item)?) & 0xF {
        HAD_DRINK => Some(Gesture::DRINKING),
        westplay_shared::needs::HAD_FOOD => Some(Gesture::EATING),
        _ => None,
    }
}

fn row(name: &str, drinks: bool, seated: bool, row: f32) -> (V3, V3, V3) {
    let whose = HANDS.iter().position(|(prefix, _)| name.starts_with(prefix)).unwrap_or(0);
    let table: &[u8] = if seated { SEATED[whose].1[usize::from(drinks)] } else { HANDS[whose].1[usize::from(drinks)] };
    let rows = table.len() / 12;
    let row = row.clamp(0.0, (rows - 1) as f32);
    let read = |row: usize| -> [f32; 9] {
        let b = &table[row.min(rows - 1) * 12..][..12];
        std::array::from_fn(|i| match i {
            0..3 => f32::from(i16::from_le_bytes([b[i * 2], b[i * 2 + 1]])) / 1000.0,
            _ => f32::from(b[i + 3] as i8) / 127.0,
        })
    };
    let (a, b) = (read(row as usize), read(row as usize + 1));
    let v: [f32; 9] = std::array::from_fn(|i| a[i] + (b[i] - a[i]) * row.fract());
    ([v[0], v[1], v[2]], [v[3], v[4], v[5]], [v[6], v[7], v[8]])
}

impl Meal {
    /// A frame on, `gesture` stood still or `smoked` walked with, `item` of [`HAD_ITEMS`] in the hand (none known: a
    /// coffee, or a coxinha), the person `name` with their feet at `feet`, facing `yaw`: what's to be drawn.
    pub(super) fn frame(&mut self, gesture: Option<Gesture>, smoked: Option<Smoked>, item: Option<usize>, name: &str, (feet, yaw): ([f64; 3], f32)) -> Option<Item> {
        self.heard.clear();
        let ours = |which: usize| matches!(which, Gesture::EATING | Gesture::DRINKING);
        let seated = gesture.is_some_and(|g| g.which == Gesture::SITTING);
        let (gesture, smoked) = (gesture.map(Gesture::in_hand).filter(|g| ours(g.which)), smoked.filter(|s| ours(s.which)));
        let Some(which) = gesture.map(|g| g.which).or(smoked.map(|s| s.which)) else {
            self.at = None;
            return None;
        };
        let raise = Gesture::raise(which) as f32;
        let was = self.at;
        // Its row, how far into it (none: as it was), and whether it's in the hand yet, or still.
        let (at_row, now, seen) = match (gesture.map(|g| g.now), smoked) {
            (Some(Gesturing::Coming { .. }), _) => {
                self.at = None;
                return None;
            }
            (Some(Gesturing::Doing { at }), _) => {
                let frame = at * 30.0;
                let after = frame - raise;
                let row = if after < 0.0 { frame } else { raise + after.rem_euclid(Gesture::BREATH) };
                (row, (after >= 0.0).then_some(after), frame >= TAKEN)
            }
            (Some(Gesturing::Going { at, .. }), _) => {
                let left = (raise * (1.0 - at * 30.0 / LOWERED)).max(0.0);
                (left, None, left >= TAKEN)
            }
            (None, Some(walks)) => {
                // Which round of it: the breath says where in it.
                let now = walks.breath.map(|breath| {
                    let all = walks.burnt * (Gesture::lasts(which) * 30.0 - raise);
                    ((all - breath) / Gesture::BREATH).round().clamp(0.0, 1.0) * Gesture::BREATH + breath
                });
                let from = walks.row - 1.0;
                // (Each way up or down: 4 frames of walking before it, 6 after.)
                let seen = match from - (ROWS - STANDING - 256) as f32 {
                    _ if walks.breath.is_some() => true,
                    down if down >= 0.0 => down.rem_euclid(32.0) <= 26.0 - TAKEN,
                    _ => from.rem_euclid(34.0) >= 4.0 + TAKEN,
                };
                (STANDING as f32 + from, now, seen)
            }
            _ => return None,
        };
        let at = now.unwrap_or(0.0).max(was.unwrap_or(0.0));
        self.at = Some(at);
        let drinks = which == Gesture::DRINKING;
        let item = item.filter(|&item| gesture_for(item) == Some(which)).unwrap_or(if drinks { 0 } else { 5 });
        let name_of = HAD_ITEMS[item];
        if was.is_none() && matches!(name_of, "refrigerante" | "energetico" | "cervejaLata" | "cervejaGarrafa") {
            self.heard.push(Sound::CanOpen);
        }
        let before = was.unwrap_or(0.0);
        let passed = |mark: f32| before < mark && at >= mark;
        if drinks {
            self.heard.extend(SIPS.iter().filter(|&&sip| passed(sip)).map(|_| Sound::Sip));
        } else {
            for bite in BITES {
                if passed(bite) {
                    self.heard.push(if name_of == "batata" { Sound::Crunch } else { Sound::Bite });
                }
                if passed(bite + 14.0) {
                    self.heard.push(Sound::Chew);
                }
            }
        }
        let bites = if drinks { 0 } else { BITES.iter().filter(|&&bite| at >= bite).count() };
        let (place, up, side) = row(name, drinks, seated, at_row);
        let way = |v: V3| super::way_of(yaw, v);
        // (Turned round: its label, to its other side, faces away from them.)
        let side = side.map(|v| -v);
        seen.then(|| Item { item, feet, at: way(place), up: way(up), side: way(side), bites, eaten: !drinks && at >= EATEN })
    }
}

/// Frames it's lowered in, stood still.
const LOWERED: f32 = 26.0;

#[cfg(test)]
mod tests {
    use super::super::animation::{Go, Strolled, Strolls};
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    #[test]
    fn everything_eaten_or_drunk_has_its_gesture() {
        for (i, name) in HAD_ITEMS.iter().enumerate() {
            let gesture = gesture_for(i);
            assert_eq!(gesture.is_none(), *name == "cigarro", "{name}");
            assert_eq!(westplay_shared::Held::default().with_meal(Some(i)).meal(), Some(i));
        }
        assert_eq!((HAD_ITEMS[0], HAD_ITEMS[5]), ("cafe", "coxinha"));
        assert_eq!(gesture_for(99), None);
    }

    /// Its top comes to the lips, and only then; the way up it stays up.
    #[test]
    fn it_reaches_the_mouth_of_each_of_them() {
        for (prefix, _) in HANDS {
            let who = super::super::smoke_table::SMOKERS.iter().find(|s| s.prefix == prefix).unwrap();
            for (drinks, frame) in [(false, 92.0), (true, 112.0)] {
                let far = |frame: f32| {
                    let (at, up, side) = row(prefix, drinks, false, 34.0 + frame);
                    assert!(up[1] > 0.6 && (0..3).map(|i| up[i] * side[i]).sum::<f32>().abs() < 0.03, "{prefix} {drinks}: {up:?} {side:?}");
                    let top = crate::held_draw::TO_MOUTH[usize::from(drinks)];
                    (0..3).map(|i| (at[i] + up[i] * top - f32::from(who.mouth[i]) / 1000.0).powi(2)).sum::<f32>().sqrt()
                };
                assert!(far(frame) < 0.07 && far(30.0) > 0.2, "{prefix} {drinks}: {} {}", far(frame), far(30.0));
            }
        }
    }

    /// Sitting: in the hand all along, up to the mouth and away from it, each bite and sip heard once, over by itself.
    #[test]
    fn it_is_had_sitting() {
        for (prefix, _) in SEATED {
            for (which, item) in [(Gesture::EATING, 5), (Gesture::DRINKING, 2)] {
                let mut own = Meal::default();
                let mut now = Gesture { which: Gesture::SITTING, now: Gesturing::With { what: which, at: 0.0 } };
                let (mut heard, mut last, mut low, mut high) = (Vec::new(), None::<V3>, f32::MAX, 0.0f32);
                while !now.rests() {
                    now = now.after(DT, false, true).unwrap();
                    let seen = own.frame(Some(now), None, Some(item), prefix, ([0.0; 3], 0.0));
                    heard.extend(own.heard.iter().copied());
                    let Some(seen) = seen else { last = None; continue };
                    (low, high) = (low.min(seen.at[1]), high.max(seen.at[1]));
                    if let Some(last) = last {
                        let step = (0..3).map(|i| (seen.at[i] - last[i]).powi(2)).sum::<f32>().sqrt();
                        assert!(step < 0.08, "{prefix} {which}: {step} m in a frame, {now:?}");
                    }
                    last = Some(seen.at);
                }
                assert!((0.45..0.85).contains(&low) && (0.9..1.35).contains(&high), "{prefix} {which}: {low} to {high}");
                assert_eq!(heard.len(), if which == Gesture::EATING { 8 } else { 3 }, "{prefix}: {heard:?}");
                assert!(own.frame(Some(now), None, Some(item), prefix, ([0.0; 3], 0.0)).is_none(), "nothing in it after");
            }
        }
    }

    /// Stood still, walking, stopping and going on: in the hand all along, each bite and sip heard once, over by itself.
    #[test]
    fn it_is_had_on_the_move() {
        let go = Go { walk: 0.4950, run: 0.4125 };
        for (prefix, _) in HANDS {
            let cycle = if matches!(prefix, "wm" | "wo") { 29.0 / 30.0 } else { 31.0 / 30.0 };
            for (which, item) in [(Gesture::EATING, 5), (Gesture::DRINKING, 2)] {
                for stops in 0..30 {
                    let mut own = Meal::default();
                    let (mut walks, mut stood) = match stops {
                        0..15 => (Some(Strolled::raising(which, 0.2, cycle)), None),
                        _ => (None, Some(Gesture { which, now: Gesturing::Doing { at: 0.0 } })),
                    };
                    let (mut heard, mut last, mut seconds, mut highest) = (Vec::new(), None::<V3>, 0.0f32, 0.0f32);
                    while seconds < 40.0 {
                        seconds += DT;
                        let moving = stops == 0 || (stops != 15) && (seconds * 10.0) as usize % (stops * 2 + 20) < stops + 20;
                        match (walks, stood) {
                            (Some(now), _) => match now.after(DT, moving, false, go) {
                                Strolls::On(next) => walks = Some(next),
                                Strolls::Held => (walks, stood) = (None, Some(now.stood())),
                                _ => break,
                            },
                            (_, Some(now)) => {
                                let sets = match now.now {
                                    Gesturing::Doing { at } => Some((Strolled::sets_off(which, at), at)),
                                    _ => None,
                                };
                                match sets {
                                    Some(((point, when), at)) if moving && at >= when - 1e-3 => {
                                        (walks, stood) = (Some(Strolled::setting(which, point, at, cycle)), None);
                                    }
                                    _ => match now.after(DT, false, true) {
                                        Some(next) => stood = Some(next),
                                        None => break,
                                    },
                                }
                            }
                            _ => break,
                        }
                        let seen = own.frame(stood, walks.and_then(|walks| walks.smoked()), Some(item), prefix, ([0.0; 3], 0.0));
                        heard.extend(own.heard.iter().copied());
                        let Some(seen) = seen else { last = None; continue };
                        highest = highest.max(seen.at[1]);
                        if let Some(last) = last {
                            let step = (0..3).map(|i| (seen.at[i] - last[i]).powi(2)).sum::<f32>().sqrt();
                            assert!(step < 0.08, "{prefix} {which} {stops} at {seconds}: {step} m in a frame, {walks:?} {stood:?}");
                        }
                        last = Some(seen.at);
                    }
                    let times = |which| heard.iter().filter(|s| **s == which).count();
                    let said = format!("{prefix} {which} {stops}: {seconds} s, {heard:?}");
                    assert!((10.0..30.0).contains(&seconds), "{said}");
                    assert!(highest > 1.3, "{said}: up to {highest}");
                    if which == Gesture::EATING {
                        assert_eq!((times(Sound::Bite), times(Sound::Chew)), (4, 4), "{said}");
                    } else {
                        assert_eq!((times(Sound::CanOpen), times(Sound::Sip)), (1, 2), "{said}");
                    }
                }
            }
        }
    }
}
