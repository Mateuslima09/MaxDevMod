//! Smoking and peeing (owner 2026-12-28: "the character smoking, with the smoke", "peeing until it's empty, strong at first
//! and weaker as the ring empties, then the drops", "on the roadside too"): what's seen beside the body's animation
//! (`animation::Gesture`): the cigarette in the hand, its smoke and the smoke breathed out; the stream, its last drops
//! and the wet ground. Nothing of the body is ever shown: the hands are in front (`fumar/fuma_todos.py`). The player's own
//! and the other players' (`remote`) alike, drawn by `hose_draw`.

use super::animation::{Gesture, Gesturing, Smoked};
use super::body_sounds::Sound;
use super::smoke_table::{SMOKERS, Smoker};
use crate::hose_draw::Thing;

type V3 = [f32; 3];

/// A cigarette's length and thickness; what's held of it is this far from the end in the mouth.
const LONG: f32 = 0.084;
const HALF: f32 = 0.0039;
const HELD: f32 = 0.025;
const FILTER: f32 = 0.025;
/// Smoked down to this.
const SHORT: f32 = 0.045;
const PAPER: V3 = [0.93, 0.92, 0.88];
const CORK: V3 = [0.74, 0.46, 0.2];
const SMOKE: V3 = [0.82, 0.83, 0.86];
const URINE: V3 = [0.88, 0.8, 0.42];
const WET: V3 = [0.03, 0.03, 0.03];

/// Frames into each breath: drawn in, and blown out from and to.
const DRAWN: f32 = 97.0;
const BLOWN: [f32; 2] = [150.0, 172.0];
/// What a full bladder takes (seconds), about; how much is left when only drops come, and how long they do.
const EMPTIES: f32 = 14.0;
const DROPS_BELOW: f32 = 0.05;
const DRIPS: f32 = 2.2;
const G: f32 = 9.81;
const PUFFS: usize = 90;

#[derive(Clone, Copy, Debug)]
struct Puff {
    at: V3,
    speed: V3,
    age: f32,
    lasts: f32,
    from: f32,
    to: f32,
    solid: f32,
}

#[derive(Clone, Copy, Debug)]
struct Drop {
    at: V3,
    speed: V3,
}

/// One person's, a frame after another. Places are from `origin`, the feet where it began.
#[derive(Default)]
pub(super) struct Habits {
    origin: Option<[f64; 3]>,
    puffs: Vec<Puff>,
    drops: Vec<Drop>,
    /// The wet ground: where, how wide, how long since.
    wet: Option<(V3, f32, f32)>,
    /// The bladder (0 to 1) as it empties, and how long it's been only dripping; how much has gone, for the app.
    left: Option<f32>,
    dripping: f32,
    pub gone: f32,
    /// The cigarette let fall: its place and speed.
    fallen: Option<(V3, V3, f32)>,
    /// The cigarette as it was in the hand last (its place, its way out), and how far into the breath.
    held: Option<(V3, V3, Option<f32>)>,
    next_puff: f32,
    next_drop: f32,
    time: f32,
    seed: u32,
    /// Heard this frame, and the stream's loop (how loud).
    pub heard: Vec<Sound>,
    pub stream: f32,
}

fn smoker(name: &str) -> &'static Smoker {
    SMOKERS.iter().find(|s| name.starts_with(s.prefix)).unwrap_or(&SMOKERS[0])
}

fn metres(v: [i16; 3]) -> V3 {
    v.map(|v| f32::from(v) / 1000.0)
}

/// The cigarette in the hand, `frame` frames into smoking (from the arm being raised): its place, and its way out.
fn in_hand(who: &Smoker, frame: f32) -> (V3, V3) {
    let raise = Gesture::raise(Gesture::SMOKING) as f32;
    let frame = if frame < raise { frame } else { raise + (frame - raise).rem_euclid(Gesture::BREATH) };
    let (i, part) = ((frame / 2.0) as usize, (frame / 2.0).fract());
    let last = who.cigarette.len() - 1;
    let (a, b) = (who.cigarette[i.min(last)], who.cigarette[(i + 1).min(last)]);
    let between = |k: usize| (f32::from(a[k]) + (f32::from(b[k]) - f32::from(a[k])) * part) / 1000.0;
    ([between(0), between(1), between(2)], [between(3), between(4), between(5)])
}

/// The cigarette in the hand walking (`fumar/fuma_andando.py`): six numbers a row, the mouth and then each frame of the arm
/// raised, a breath of it, setting off and stopping. By the people's first letters.
const WALKED: [(&str, &[u8]); 8] = [
    ("wh", include_bytes!("stroll_smoke/wh.bin")),
    ("wc", include_bytes!("stroll_smoke/wc.bin")),
    ("wg", include_bytes!("stroll_smoke/wg.bin")),
    ("wx", include_bytes!("stroll_smoke/wx.bin")),
    ("wo", include_bytes!("stroll_smoke/wo.bin")),
    ("wt", include_bytes!("stroll_smoke/wt.bin")),
    ("wm", include_bytes!("stroll_smoke/wm.bin")),
    ("wb", include_bytes!("stroll_smoke/wb.bin")),
];
/// The same sitting on the beach chair (`sentado/fuma_come_sentado.py`): the mouth, then raised and a breath of it.
const SEATED: [(&str, &[u8]); 8] = [
    ("wh", include_bytes!("stroll_smoke/wh_seat.bin")),
    ("wc", include_bytes!("stroll_smoke/wc_seat.bin")),
    ("wg", include_bytes!("stroll_smoke/wg_seat.bin")),
    ("wx", include_bytes!("stroll_smoke/wx_seat.bin")),
    ("wo", include_bytes!("stroll_smoke/wo_seat.bin")),
    ("wt", include_bytes!("stroll_smoke/wt_seat.bin")),
    ("wm", include_bytes!("stroll_smoke/wm_seat.bin")),
    ("wb", include_bytes!("stroll_smoke/wb_seat.bin")),
];
#[cfg(test)]
const ROWS: usize = 1 + 272 + 192 + 440 + 74 * 36;

type Places = [(&'static str, &'static [u8]); 8];

fn row_of(all: &Places, who: &Smoker, row: usize) -> [f32; 6] {
    let table = all.iter().find(|(prefix, _)| *prefix == who.prefix).map_or(all[0].1, |(_, table)| table);
    let row = row.min(table.len() / 12 - 1) * 12;
    std::array::from_fn(|k| f32::from(i16::from_le_bytes([table[row + 2 * k], table[row + 2 * k + 1]])) / 1000.0)
}

fn mouth_of(all: &Places, who: &Smoker) -> V3 {
    let row = row_of(all, who, 0);
    [row[0], row[1], row[2]]
}

/// Walking or sitting: the cigarette's place and its way out.
fn in_hand_at(all: &Places, who: &Smoker, row: f32) -> (V3, V3) {
    let row = row.max(1.0);
    let (a, b) = (row_of(all, who, row as usize), row_of(all, who, row as usize + 1));
    let [x, y, z, i, j, k] = std::array::from_fn(|n| a[n] + (b[n] - a[n]) * row.fract());
    ([x, y, z], [i, j, k])
}

/// How strongly it comes with this much left: strong at first, weaker and weaker.
fn strength(left: f32) -> f32 {
    if left < DROPS_BELOW { 0.0 } else { 0.22 + 0.78 * left.clamp(0.0, 1.0).powf(0.7) }
}

/// Along the stream, `t` seconds from the body at `speed`.
fn along(from: V3, speed: V3, t: f32) -> V3 {
    [from[0] + speed[0] * t, from[1] + speed[1] * t - 0.5 * G * t * t, from[2] + speed[2] * t]
}

impl Habits {
    fn chance(&mut self) -> f32 {
        self.seed = self.seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.seed >> 8) as f32 / (1u32 << 24) as f32
    }

    /// Whether it's all gone from sight.
    pub(super) fn idle(&self) -> bool {
        self.puffs.is_empty() && self.drops.is_empty() && self.wet.is_none() && self.fallen.is_none() && self.held.is_none()
    }

    /// The bladder's empty and the last drops have fallen: the arms down.
    pub(super) fn relieved(&self) -> bool {
        self.dripping >= DRIPS
    }

    /// A frame on: `gesture` as they're at it, `smoked` if smoking on the move (`name` the person), feet at `feet`, facing `yaw`, `full` how full the
    /// bladder was as it began (0 to 1). What's to be drawn, from the place given with it.
    pub(super) fn frame(
        &mut self,
        gesture: Option<Gesture>,
        smoked: Option<Smoked>,
        name: &str,
        (feet, yaw): ([f64; 3], f32),
        full: f32,
        dt: f32,
    ) -> Vec<([f64; 3], Thing)> {
        self.heard.clear();
        self.stream = 0.0;
        self.gone = 0.0;
        let seated = gesture.is_some_and(|g| g.which == Gesture::SITTING);
        let gesture = gesture.map(Gesture::in_hand).filter(|g| matches!(g.which, Gesture::PEEING | Gesture::SMOKING));
        let smoked = smoked.filter(|s| s.which == Gesture::SMOKING);
        if gesture.is_none() && smoked.is_none() && self.idle() {
            self.origin = None;
            return Vec::new();
        }
        let origin = *self.origin.get_or_insert(feet);
        let dt = dt.clamp(0.0, 0.1);
        self.time += dt;
        let base: V3 = [0, 1, 2].map(|i| (feet[i] - origin[i]) as f32);
        let place = |v: V3| -> V3 {
            let way = super::way_of(yaw, v);
            [0, 1, 2].map(|i| base[i] + way[i])
        };
        let who = smoker(name);
        let doing = |g: Option<Gesture>, which: usize| match g {
            Some(Gesture { which: at, now: Gesturing::Doing { at: seconds } }) if at == which => Some(seconds * 30.0),
            _ => None,
        };
        let mut out = Vec::new();
        let raise = Gesture::raise(Gesture::SMOKING) as f32;
        let still = doing(gesture, Gesture::SMOKING).map(|frame| {
            let burnt = (frame - raise) / (Gesture::lasts(Gesture::SMOKING) * 30.0 - raise);
            let breath = (frame > raise).then(|| (frame - raise).rem_euclid(Gesture::BREATH));
            let (hand, mouth) = if seated {
                let row = if frame < raise { frame } else { raise + (frame - raise).rem_euclid(Gesture::BREATH) };
                (in_hand_at(&SEATED, who, 1.0 + row), mouth_of(&SEATED, who))
            } else {
                (in_hand(who, frame), metres(who.mouth))
            };
            (hand, breath, burnt.clamp(0.0, 1.0), mouth)
        });
        let now = still.or_else(|| {
            smoked.map(|s| (in_hand_at(&WALKED, who, s.row), s.breath, s.burnt, mouth_of(&WALKED, who)))
        });
        self.smoke(now, &place, yaw, dt, &mut out);
        self.pee(who, doing(gesture, Gesture::PEEING), &place, yaw, full, dt, base[1], &mut out);
        self.drift(dt);
        out.extend(self.seen());
        out.into_iter().map(|thing| (origin, thing)).collect()
    }

    /// The smoke `dt` later: slowed by the air, rising, wider and thinner.
    fn drift(&mut self, dt: f32) {
        self.puffs.retain_mut(|p| {
            p.age += dt;
            let slower = (-1.6 * dt).exp();
            for i in 0..3 {
                p.at[i] += p.speed[i] * dt;
            }
            p.speed = [p.speed[0] * slower + 0.03 * dt, 0.16 + (p.speed[1] - 0.16) * slower, p.speed[2] * slower];
            p.age < p.lasts
        });
    }

    fn seen(&self) -> impl Iterator<Item = Thing> + '_ {
        self.puffs.iter().map(|p| {
            let part = p.age / p.lasts;
            let half = p.from + (p.to - p.from) * part.sqrt();
            Thing::Puff { at: p.at, half, colour: SMOKE, solid: p.solid * (p.age / 0.12).min(1.0) * (1.0 - part).powf(1.4) }
        })
    }

    /// `now`: the cigarette's place and way out, how far into the breath, how much is burnt, and the mouth.
    #[allow(clippy::type_complexity)]
    fn smoke(&mut self, now: Option<((V3, V3), Option<f32>, f32, V3)>, place: &impl Fn(V3) -> V3, yaw: f32, dt: f32, out: &mut Vec<Thing>) {
        let was = self.held.take();
        if let Some(((hand, way), breath, burnt, mouth)) = now {
            self.held = Some((hand, way, breath));
            let (at, way) = (place(hand), super::way_of(yaw, way));
            let to = |far: f32| -> V3 { [0, 1, 2].map(|i| at[i] + way[i] * far) };
            let end = LONG + (SHORT - LONG) * burnt - HELD;
            let draws = breath.is_some_and(|breath| (DRAWN..DRAWN + 30.0).contains(&breath));
            rolled(out, to(-HELD), to(end), way, draws);
            let passed = |mark: f32| {
                let before = was.and_then(|(.., breath)| breath).unwrap_or(-1.0);
                breath.is_some_and(|breath| (mark..mark + 25.0).contains(&breath) && !(mark..mark + 25.0).contains(&before))
            };
            if was.is_none() {
                self.heard.push(Sound::Lighter);
            }
            if passed(DRAWN) {
                self.heard.push(Sound::Inhale);
            }
            if passed(BLOWN[0]) {
                self.heard.push(Sound::Exhale);
            }
            self.next_puff -= dt;
            if self.next_puff <= 0.0 && self.puffs.len() < PUFFS {
                let blows = breath.is_some_and(|breath| (BLOWN[0]..BLOWN[1]).contains(&breath));
                if blows {
                    let (a, b, c) = (self.chance() - 0.5, self.chance() - 0.5, self.chance());
                    let speed = super::way_of(yaw, [a * 0.22, -0.05 + b * 0.2, -(0.75 + 0.45 * c)]);
                    let at = place(mouth);
                    self.puffs.push(Puff { at, speed, age: 0.0, lasts: 2.0 + c, from: 0.012, to: 0.2, solid: 0.2 });
                    self.next_puff = 0.035;
                } else {
                    let (a, b) = (self.chance() - 0.5, self.chance() - 0.5);
                    let speed = [a * 0.05, 0.2, b * 0.05];
                    self.puffs.push(Puff { at: to(end), speed, age: 0.0, lasts: 1.9, from: 0.004, to: 0.045, solid: 0.17 });
                    self.next_puff = 0.09;
                }
            }
            self.fallen = None;
        } else if let Some((hand, way, _)) = was {
            // Let fall from the hand.
            self.fallen = Some((place(hand), super::way_of(yaw, [way[0] * 0.5, 0.3, -0.7]), 0.0));
        }
        if let Some((at, speed, age)) = self.fallen.as_mut() {
            let ground = place([0.0; 3])[1] + HALF;
            *age += dt;
            if at[1] > ground {
                speed[1] -= G * dt;
                for i in 0..3 {
                    at[i] += speed[i] * dt;
                }
                at[1] = at[1].max(ground);
            }
            let (turn, up) = (*age * 9.0, at[1] > ground);
            let way = if up { [turn.cos(), turn.sin() * 0.7, 0.3] } else { [0.8, 0.0, 0.6] };
            rolled(out, *at, [0, 1, 2].map(|i| at[i] + way[i] * SHORT), way, false);
            if *age > 6.0 {
                self.fallen = None;
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn pee(&mut self, who: &Smoker, now: Option<f32>, place: &impl Fn(V3) -> V3, yaw: f32, full: f32, dt: f32, ground: f32, out: &mut Vec<Thing>) {
        let raise = Gesture::raise(Gesture::PEEING) as f32;
        let from = place(metres(who.stream));
        match now {
            None => (self.left, self.dripping) = (None, 0.0),
            Some(frame) => {
                if self.left.is_none() {
                    self.left = Some(full.clamp(0.0, 1.0));
                    self.heard.push(Sound::Zip);
                }
                let left = self.left.unwrap_or(0.0);
                if frame > raise + 14.0 {
                    let strong = strength(left);
                    let speed = |s: f32| super::way_of(yaw, [0.0, 0.25 + 0.55 * s, -(0.35 + 1.75 * s)]);
                    if strong > 0.0 {
                        // It wavers a little, and starts up over a moment.
                        let starts = ((frame - raise - 14.0) / 12.0).clamp(0.15, 1.0);
                        let s = strong * starts * (1.0 + 0.05 * (self.time * 7.3).sin() + 0.03 * (self.time * 17.0).sin());
                        self.pour(from, speed(s), s, ground, dt, out);
                        self.stream = 0.25 + 0.75 * s.min(1.0);
                        self.gone = (left - (left - dt / EMPTIES * (0.45 + 0.85 * strong)).max(0.0)).max(0.0);
                    } else {
                        // Down to the drops, fewer and fewer.
                        self.gone = left.min(dt * DROPS_BELOW / DRIPS * 1.2);
                        self.dripping += dt;
                        self.next_drop -= dt;
                        if self.next_drop <= 0.0 && self.dripping < DRIPS * 0.85 {
                            let c = self.chance();
                            self.drops.push(Drop { at: from, speed: speed(0.05 + 0.12 * c * (1.0 - self.dripping / DRIPS)) });
                            self.next_drop = 0.09 + 0.3 * self.dripping / DRIPS;
                        }
                    }
                    self.left = Some(left - self.gone);
                }
            }
        }
        let mut landed = 0;
        self.drops.retain_mut(|d| {
            d.speed[1] -= G * dt;
            for i in 0..3 {
                d.at[i] += d.speed[i] * dt;
            }
            let falls = d.at[1] > ground;
            landed += u32::from(!falls && d.speed[1] < -2.5);
            falls
        });
        if landed > 0 && self.stream == 0.0 {
            self.heard.push(Sound::Drop);
        }
        out.extend(self.drops.iter().map(|d| Thing::Puff { at: d.at, half: 0.0055, colour: URINE, solid: 0.9 }));
        if let Some((at, half, age)) = self.wet.as_mut() {
            *age += dt;
            let solid = 0.5 * (1.0 - (*age - 14.0).max(0.0) / 8.0);
            if solid > 0.0 {
                out.push(Thing::Flat { at: *at, half: *half, colour: WET, solid });
            } else {
                self.wet = None;
            }
        }
    }

    /// The stream itself, to the ground, its splash and the wet it leaves.
    fn pour(&mut self, from: V3, speed: V3, strong: f32, ground: f32, dt: f32, out: &mut Vec<Thing>) {
        let falls = (speed[1] + (speed[1] * speed[1] + 2.0 * G * (from[1] - ground).max(0.05)).sqrt()) / G;
        const PIECES: usize = 14;
        let wide = 0.0016 + 0.0022 * strong;
        for i in 0..PIECES {
            let [a, b] = [i, i + 1].map(|k| along(from, speed, falls * k as f32 / PIECES as f32));
            // Breaking up toward the ground.
            let part = i as f32 / PIECES as f32;
            let broken = part > 0.6 && ((self.time * 31.0 + i as f32 * 2.7).sin() < -0.55 + (0.6 - strong).max(0.0));
            if !broken {
                out.push(Thing::Rod { from: a, to: b, half: wide * (1.0 + 0.35 * part), colour: URINE, solid: 0.75 });
            }
        }
        let lands = along(from, speed, falls);
        for _ in 0..usize::from(self.chance() < dt * 60.0 * strong) * 2 {
            let (a, b, c) = (self.chance() - 0.5, self.chance() - 0.5, self.chance());
            let hop = Drop { at: [lands[0], ground + 0.01, lands[2]], speed: [a * 0.9, 0.35 + 0.8 * c, b * 0.9] };
            self.drops.push(hop);
        }
        match self.wet.as_mut() {
            Some((at, half, age)) if (at[0] - lands[0]).hypot(at[2] - lands[2]) < 0.8 => {
                for i in [0, 2] {
                    at[i] += (lands[i] - at[i]) * (dt * 0.6).min(1.0);
                }
                *half = (*half + dt * 0.035 * strong).min(0.34);
                *age = 0.0;
            }
            _ => self.wet = Some(([lands[0], ground + 0.006, lands[2]], 0.05, 0.0)),
        }
    }
}

/// A cigarette smoked at the wheel (owner 2026-12-28: "smoke inside the cab too"): its smoke rising beside the driver and
/// blown out before their eyes; places from the eyes (`cab_hands`, which has the hand and the cigarette).
#[derive(Default)]
pub(super) struct InTheCab {
    at: Option<f32>,
    own: Habits,
}

impl InTheCab {
    const MOUTH: V3 = [0.0, -0.13, -0.16];

    pub(super) fn light(&mut self) {
        self.at = Some(0.0);
        self.own.heard.push(Sound::Lighter);
    }

    pub(super) fn put_out(&mut self) {
        *self = Self::default();
    }

    /// A frame on: what's to be drawn, and heard. `tip` is the cigarette's lit end; none: it's out.
    pub(super) fn frame(&mut self, tip: Option<V3>, dt: f32) -> (Vec<crate::cab_hands::Smoke>, Vec<Sound>) {
        let mut heard = std::mem::take(&mut self.own.heard);
        let dt = dt.clamp(0.0, 0.1);
        if tip.is_none() {
            self.at = None;
        }
        if let (Some(at), Some(tip)) = (self.at, tip) {
            let next = at + dt;
            let breath = |t: f32| (t * 30.0).rem_euclid(Gesture::BREATH);
            let passed = |mark: f32| breath(at) < mark && breath(next) >= mark;
            if passed(DRAWN) {
                heard.push(Sound::Inhale);
            }
            if passed(BLOWN[0]) {
                heard.push(Sound::Exhale);
            }
            self.own.next_puff -= dt;
            if self.own.next_puff <= 0.0 && self.own.puffs.len() < PUFFS {
                let [a, b, c] = [(); 3].map(|()| self.own.chance());
                let blows = (BLOWN[0]..BLOWN[1]).contains(&breath(next));
                let (puff, wait) = if blows {
                    let speed = [(a - 0.5) * 0.3, -0.02 + (b - 0.5) * 0.2, -(0.7 + 0.4 * c)];
                    (Puff { at: Self::MOUTH, speed, age: 0.0, lasts: 2.6 + c, from: 0.02, to: 0.24, solid: 0.13 }, 0.04)
                } else {
                    let speed = [(a - 0.5) * 0.05, 0.17, (b - 0.5) * 0.05];
                    (Puff { at: tip, speed, age: 0.0, lasts: 2.2, from: 0.004, to: 0.05, solid: 0.14 }, 0.09)
                };
                self.own.puffs.push(puff);
                self.own.next_puff = wait;
            }
            self.at = (next < Gesture::BREATH * 4.0 / 30.0).then_some(next);
        }
        self.own.drift(dt);
        let seen = self.own.seen().filter_map(|thing| match thing {
            Thing::Puff { at, half, solid, .. } => Some((at, half, solid)),
            _ => None,
        });
        (seen.collect(), heard)
    }
}

/// A cigarette from its filter's end to its lit one, which glows as it's drawn on.
fn rolled(out: &mut Vec<Thing>, from: V3, to: V3, way: V3, draws: bool) {
    let filter: V3 = [0, 1, 2].map(|i| from[i] + way[i] * FILTER);
    let ash: V3 = [0, 1, 2].map(|i| to[i] - way[i] * 0.004);
    let glow = if draws { [1.0, 0.42, 0.08] } else { [0.62, 0.2, 0.09] };
    out.push(Thing::Rod { from, to: filter, half: HALF, colour: CORK, solid: 1.0 });
    out.push(Thing::Rod { from: filter, to: ash, half: HALF, colour: PAPER, solid: 1.0 });
    out.push(Thing::Rod { from: ash, to, half: HALF * 0.92, colour: glow, solid: 1.0 });
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    fn at(which: usize, seconds: f32) -> Option<Gesture> {
        Some(Gesture { which, now: Gesturing::Doing { at: seconds } })
    }

    #[test]
    fn it_pees_until_empty_strong_first_then_the_drops() {
        for full in [1.0, 0.4, 0.02] {
            let mut own = Habits::default();
            let (mut gone, mut loud, mut frames, mut dropped) = (0.0, Vec::new(), 0, false);
            while !own.relieved() {
                let things = own.frame(at(Gesture::PEEING, frames as f32 * DT), None, "wb_walk", ([100.0, 5.0, -40.0], 0.7), full, DT);
                assert!(things.len() < 300);
                gone += own.gone;
                loud.push(own.stream);
                dropped |= own.heard.contains(&Sound::Drop);
                frames += 1;
                assert!(frames < 60 * 30, "never ends");
            }
            assert!((gone - full).abs() < 0.03, "{full}: {gone}");
            assert!(dropped, "{full}: no drops");
            let most = loud.iter().fold(0.0f32, |a, b| a.max(*b));
            if full == 1.0 {
                let seconds = frames as f32 * DT;
                assert!((10.0..24.0).contains(&seconds), "{seconds}");
                let late = loud[loud.len() - 60 * 4];
                assert!(most > 0.9 && late < most * 0.8 && late > 0.0, "{most} {late}");
            } else if full < DROPS_BELOW {
                assert_eq!(most, 0.0, "only drops");
            }
        }
    }

    #[test]
    fn the_smoke_is_drawn_in_blown_out_and_goes_away() {
        let mut own = Habits::default();
        let (mut heard, mut most) = (Vec::new(), 0);
        let long = (Gesture::lasts(Gesture::SMOKING) / DT) as usize;
        for i in 0..long {
            let things = own.frame(at(Gesture::SMOKING, i as f32 * DT), None, "wt_walk", ([0.0; 3], 0.0), 0.0, DT);
            most = most.max(things.len());
            heard.extend(own.heard.iter().copied());
        }
        let times = |which| heard.iter().filter(|s| **s == which).count();
        assert_eq!((times(Sound::Lighter), times(Sound::Inhale), times(Sound::Exhale)), (1, 4, 4));
        assert!((20..=PUFFS + 6).contains(&most), "{most}");
        for _ in 0..60 * 10 {
            own.frame(None, None, "wt_walk", ([0.0; 3], 0.0), 0.0, DT);
        }
        assert!(own.idle());
    }

    /// Pictures of them, to look at (`HABITS_BMP=<folder>`): smoking and peeing from the side, and at the wheel.
    #[test]
    #[ignore]
    fn pictures() {
        const W: u32 = 640;
        const H: u32 = 480;
        let Ok(folder) = std::env::var("HABITS_BMP") else { return };
        let save = |name: &str, seen: Vec<[u8; 4]>| {
            let bytes: Vec<u8> = seen.iter().flat_map(|p| [p[0], p[1], p[2]]).collect();
            let mut file = format!("P6 {W} {H} 255\n").into_bytes();
            file.extend(bytes);
            std::fs::write(std::path::Path::new(&folder).join(name), file).unwrap();
        };
        let side = std::f32::consts::FRAC_PI_2;
        let run = |which: usize, until: f32, full: f32| {
            let mut own = Habits::default();
            let mut things = Vec::new();
            for i in 0..(until / DT) as usize {
                things = own.frame(at(which, i as f32 * DT), None, "wb_walk", ([0.0; 3], 0.0), full, DT);
            }
            things
        };
        // Facing -z, seen from their right.
        for (name, seconds) in [("draw.ppm", 4.9), ("blow.ppm", 7.0)] {
            save(name, crate::hose_draw::tests::pictured_things::<W, H>(&run(Gesture::SMOKING, seconds, 0.0), [1.1, 1.5, -0.45], side));
        }
        for (name, seconds) in [("strong.ppm", 4.0), ("weak.ppm", 13.0), ("drops.ppm", 17.6)] {
            save(name, crate::hose_draw::tests::pictured_things::<W, H>(&run(Gesture::PEEING, seconds, 1.0), [1.6, 0.6, -0.6], side));
        }
    }

    /// Smoked walking, stopping and going on: one cigarette all along, always in the hand, at the mouth as it's drawn in.
    #[test]
    fn it_is_smoked_on_the_move() {
        use super::super::animation::{Go, Strolled, Strolls};
        let go = Go { walk: 0.4950, run: 0.4125 };
        for (prefix, table) in WALKED {
            assert_eq!(table.len(), ROWS * 12, "{prefix}");
            let who = smoker(prefix);
            let mouth: V3 = std::array::from_fn(|i| row_of(&WALKED, who, 0)[i]);
            let cycle = if matches!(prefix, "wm" | "wo") { 29.0 / 30.0 } else { 31.0 / 30.0 };
            for stops in 0..40 {
                let mut own = Habits::default();
                let (mut walks, mut stood) = (Some(Strolled::raising(Gesture::SMOKING, 0.2, cycle)), None::<Gesture>);
                let (mut heard, mut last, mut nearest, mut seconds) = (Vec::new(), None::<V3>, 9.0f32, 0.0f32);
                while seconds < 60.0 {
                    seconds += DT;
                    let moving = stops == 0 || (seconds * 10.0) as usize % (stops * 2 + 20) < stops + 20;
                    match (walks, stood) {
                        (Some(now), _) => match now.after(DT, moving, false, go) {
                            Strolls::On(next) => walks = Some(next),
                            Strolls::Held => (walks, stood) = (None, Some(now.stood())),
                            _ => break,
                        },
                        (_, Some(now)) => {
                            let Gesturing::Doing { at } = now.now else { break };
                            let (point, when) = Strolled::sets_off(now.which, at);
                            if moving && at >= when - 1e-3 {
                                (walks, stood) = (Some(Strolled::setting(now.which, point, at, cycle)), None);
                            } else {
                                stood = now.after(DT, false, true);
                            }
                        }
                        _ => break,
                    }
                    let smoked = walks.and_then(|walks| walks.smoked());
                    own.frame(stood, smoked, prefix, ([0.0; 3], 0.0), 0.0, DT);
                    heard.extend(own.heard.iter().copied());
                    let Some((hand, way, _)) = own.held else { last = None; continue };
                    if let Some(last) = last {
                        let step = (0..3).map(|i| (hand[i] - last[i]).powi(2)).sum::<f32>().sqrt();
                        assert!(step < 0.08, "{prefix} {stops} at {seconds}: {step} m in a frame, {walks:?} {stood:?}");
                    }
                    last = Some(hand);
                    let far = (0..3).map(|i| (hand[i] - way[i] * HELD - mouth[i]).powi(2)).sum::<f32>().sqrt();
                    nearest = nearest.min(far);
                }
                let times = |which| heard.iter().filter(|s| **s == which).count();
                assert_eq!(times(Sound::Lighter), 1, "{prefix} {stops}");
                assert!((20.0..45.0).contains(&seconds), "{prefix} {stops}: {seconds}");
                assert!((3..=5).contains(&times(Sound::Inhale)), "{prefix} {stops}: {} breaths", times(Sound::Inhale));
                assert!(nearest < 0.05, "{prefix} {stops}: {nearest} m from the mouth");
            }
        }
    }

    #[test]
    fn one_lit_at_the_wheel_ends_too() {
        let mut cab = InTheCab::default();
        cab.light();
        let mut heard = Vec::new();
        for _ in 0..60 * 40 {
            heard.extend(cab.frame(Some([0.2, -0.2, -0.5]), DT).1);
        }
        assert_eq!(heard.iter().filter(|s| **s == Sound::Exhale).count(), 4);
        assert_eq!(heard[0], Sound::Lighter);
        assert!(cab.at.is_none() && cab.frame(None, DT).0.is_empty());
        // Put out before its time, its smoke drifts away.
        let tip = Some([0.2, -0.2, -0.5]);
        cab.light();
        assert!((0..60).map(|_| cab.frame(tip, DT).0.len()).last() > Some(3));
        assert!(!cab.frame(None, DT).0.is_empty() && cab.at.is_none());
    }

    #[test]
    fn the_cigarette_reaches_the_mouth_of_each_of_them() {
        let raise = Gesture::raise(Gesture::SMOKING) as f32;
        for who in &SMOKERS {
            let (hand, way) = in_hand(who, raise + 110.0);
            let mouth = metres(who.mouth);
            let far = (0..3).map(|i| (hand[i] - way[i] * HELD - mouth[i]).powi(2)).sum::<f32>().sqrt();
            // (The mouth is as the smoke's blown out, the head further back than as it's drawn in.)
            assert!(far < 0.045, "{}: {far}", who.prefix);
            assert!((way.iter().map(|v| v * v).sum::<f32>() - 1.0).abs() < 0.01);
            // The stream leaves in front of them, at the height of the hips.
            assert!(who.stream[2] < -80 && (700..1_050).contains(&who.stream[1]), "{}: {:?}", who.prefix, who.stream);
        }
    }
}
