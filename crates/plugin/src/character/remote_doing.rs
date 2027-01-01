//! What another player does beside walking, crouching and the wheel's gestures (`remote`; owner 2026-12-27: the jump, the
//! phone, the trailer's crank, the pump's nozzle and its hose "don't show in the multiplayer"): the player's own body's
//! animations (`person::place`), told by their own plugin (`westplay_shared::Held`, `Walker::doing`).

use westplay_shared::Held;

use super::animation::{Crank, END_MARGIN, Once, Phone, Putting, Taking, to_phase};
use super::person::{self, Person, STEP};
use super::{Placement, refuel};
use crate::log;

/// The most of its own frames one waiting is sent on by in a frame of the game; and how near it has to be to begin.
const SENT_ON: f32 = 120.0 * STEP;
const READY: f32 = 8.0 * STEP;

/// Some of a player's people (one for each animation), made when first needed, and the one drawn.
#[derive(Default)]
pub(super) struct Cast {
    /// None: not made yet; empty: the person has none.
    people: Option<Vec<Person>>,
    drawn: Option<usize>,
}

impl Cast {
    pub(super) fn drawn(&mut self) -> Option<&mut Person> {
        self.people.as_mut()?.get_mut(self.drawn?)
    }

    pub(super) fn is_drawn(&self) -> bool {
        self.drawn.is_some()
    }

    /// Whether the one of `role` is still drawn over the one after it.
    fn still_drawn(&mut self, game: &person::Game, role: usize) -> bool {
        self.people.as_mut().and_then(|people| people.get_mut(role)).is_some_and(|one| person::still_drawn(game, one))
    }

    /// Made, all or none of them.
    ///
    /// # Safety
    /// On the game's main thread, `game` as `locate` found it.
    unsafe fn made(&mut self, game: &person::Game, at: &Placement, prefix: &str, animations: &[&str], outfit: u32) -> bool {
        let people = self.people.get_or_insert_with(|| {
            let mut made = Vec::new();
            for animation in animations {
                // SAFETY: the caller's contract.
                match unsafe { person::show_remote(game, at, &[&format!("{prefix}_{animation}")], outfit) } {
                    Ok(one) => made.push(one),
                    Err(why) => {
                        log!("multiplayer: a player without {prefix}_{animation}: {why}");
                        for one in made.drain(..) {
                            // SAFETY: as above, just made.
                            unsafe { person::hide_remote(game, one) };
                        }
                        break;
                    }
                }
            }
            made
        });
        people.len() == animations.len()
    }

    /// How long until the one of `role` is at `to`, its animation `length` long (seconds).
    fn left(&self, role: usize, to: f32, length: f32) -> f32 {
        let one = self.people.as_ref().and_then(|people| people.get(role));
        one.map_or(f32::MAX, |one| person::ahead(person::clock_of(one), to, length))
    }

    /// All put at `at`: the one playing where it is now, the others sent toward where they would begin.
    ///
    /// # Safety
    /// On the game's main thread, as `made` made them.
    unsafe fn put(&mut self, game: &person::Game, at: &Placement, lengths: &[f32], plays: Option<(usize, f32)>, waits: &[f32]) {
        let last = std::mem::replace(&mut self.drawn, plays.map(|(role, _)| role));
        for role in 0..lengths.len() {
            let kept = last == Some(role) || self.still_drawn(game, role);
            let by = match plays {
                Some((playing, to)) if playing == role => self.left(role, to, lengths[role]),
                // The one drawn last frame, or still over the next, is left as it was.
                _ if kept => 0.0,
                _ => self.left(role, waits[role], lengths[role]).min(SENT_ON),
            };
            if let Some(one) = self.people.as_mut().and_then(|people| people.get_mut(role)) {
                // SAFETY: the caller's contract.
                unsafe { person::place_remote(game, one, at, by) };
            }
        }
    }

    /// # Safety
    /// On the game's main thread, as `made` made them, drawn no more.
    pub(super) unsafe fn let_go(&mut self, game: &person::Game) {
        self.drawn = None;
        for one in self.people.take().into_iter().flatten() {
            // SAFETY: the caller's contract.
            unsafe { person::hide_remote(game, one) };
        }
    }
}

/// What a player is and how they stand and walk this frame.
#[derive(Clone, Copy)]
pub(super) struct Now<'a> {
    pub(super) at: &'a Placement,
    pub(super) name: &'static str,
    pub(super) outfit: u32,
    pub(super) moving: bool,
    /// Standing's clock (seconds), and walking's cycle (a fraction).
    pub(super) stands: f32,
    pub(super) phase: f32,
    /// Walking's pace against its own.
    pub(super) pace: f32,
    pub(super) dt: f32,
}

/// What one ends in: standing from its first frame, or walking at a point of its cycle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum After {
    Standing,
    Walking(f32),
}

// ---- The jump ----

/// The physics' jump (`JUMP_SPEED`, the game's gravity), worked out here: told ten times a second, it would be cut short.
#[derive(Default)]
pub(super) struct Jump {
    pub(super) cast: Cast,
    /// Seconds since it began, and the ground's height there.
    now: Option<(f32, f64)>,
    said: bool,
}

/// How high over the ground, `t` seconds into it (none: down again).
fn jump_height(t: f32) -> Option<f64> {
    let t = f64::from(t);
    let high = f64::from(super::JUMP_SPEED) * t - 9.81 / 2.0 * t * t;
    (high >= 0.0).then_some(high)
}

/// The jump's animation `t` seconds into it: until its end, or walking on once landed.
fn jump_clock(once: Once, t: f32, moving: bool) -> Option<f32> {
    let at = once.from + t;
    (at < once.length - END_MARGIN && !(moving && at > once.cut_after)).then_some(at)
}

impl Jump {
    /// Where their feet are up or down, `y` told: the ground they left while told in the air, the jump over it.
    pub(super) fn height(&mut self, said: bool, y: f64, dt: f32) -> f64 {
        let begins = said && !std::mem::replace(&mut self.said, said);
        self.now = match self.now {
            _ if begins => Some((0.0, y)),
            Some((t, ground)) => Some((t + dt, ground)).filter(|(t, _)| said || *t < 1.5),
            None => None,
        };
        match self.now {
            Some((t, ground)) => match jump_height(t) {
                Some(high) => ground + high,
                None if said => ground,
                None => y,
            },
            None => y,
        }
    }

    /// # Safety
    /// On the game's main thread.
    pub(super) unsafe fn frame(&mut self, game: &person::Game, now: Now) {
        let own = person::profile(now.name).and_then(|own| Some((own.prefix, own.jumprun?)));
        let Some((prefix, once)) = own else { return };
        if self.now.is_none() && self.cast.people.is_none() {
            return;
        }
        // SAFETY: the caller's contract.
        unsafe {
            if self.cast.made(game, now.at, prefix, &["jumprun"], now.outfit) {
                let plays = self.now.and_then(|(t, _)| jump_clock(once, t, now.moving)).map(|at| (0, at));
                self.cast.put(game, now.at, &[once.length], plays, &[once.from]);
            }
        }
    }
}

// ---- The phone ----

#[derive(Clone, Copy, Debug, PartialEq)]
enum Phoning {
    Taking(Taking),
    Texting { at: f32 },
    Strolling { clock: f32 },
    Putting(Putting),
}

const PHONES: [&str; 6] = ["take", "raise", "text", "txwalk", "putin", "putout"];

/// The timings of a person's phone.
#[derive(Clone, Copy)]
struct Phones {
    phone: Phone,
    idle: f32,
    cycle: f32,
    side_by_side: f32,
}

impl Phoning {
    fn plays(&self) -> (usize, f32) {
        match self {
            Self::Taking(now) if !now.has_it() => (0, now.take_clock()),
            Self::Taking(now) => (1, now.raise_clock()),
            Self::Texting { at } => (2, *at),
            Self::Strolling { clock } => (3, *clock),
            Self::Putting(now) if !now.pocketed() => (4, now.in_clock()),
            Self::Putting(now) => (5, now.out_clock()),
        }
    }
}

impl Phones {
    fn lengths(&self) -> [f32; 6] {
        [
            Taking::TAKE_LENGTH,
            Taking::RAISE_LENGTH,
            self.phone.length,
            Putting::STROLL,
            Putting::IN_LENGTH,
            Putting::OUT_LENGTH,
        ]
    }

    /// Taken out from standing (its clock) or walking (its cycle's fraction).
    fn taking(&self, moving: bool, stands: f32, phase: f32) -> Taking {
        if moving { Taking::walking(phase, self.cycle) } else { Taking::standing(stands, self.idle) }
    }

    /// Put away from where it is, typing or walking with it.
    fn putting(&self, now: Phoning) -> Option<Putting> {
        match now {
            Phoning::Texting { at } => Some(Putting::standing(at)),
            Phoning::Strolling { clock } => Some(Putting::strolling(clock)),
            _ => None,
        }
    }

    /// `now` `dt` seconds later, with the phone out as `said`; `ready` whether putting it away can begin.
    fn after(&self, now: Phoning, said: bool, moving: bool, dt: f32, pace: f32, ready: bool) -> Result<Phoning, After> {
        let Phone { back, end, .. } = self.phone;
        let strolling = Phoning::Strolling { clock: self.side_by_side / 3.0 * Putting::STROLL };
        Ok(match now {
            Phoning::Taking(now) if !said => Phoning::Putting(now.turned(self.cycle)),
            Phoning::Taking(mut now) => {
                now.at += dt;
                if now.walking != moving {
                    now.change(moving, self.side_by_side, self.cycle);
                }
                match (now.at >= Taking::PIECE, moving) {
                    (false, _) => Phoning::Taking(now),
                    (true, true) => Phoning::Strolling { clock: now.stroll_clock(self.cycle).rem_euclid(Putting::STROLL) },
                    (true, false) => Phoning::Texting { at: back },
                }
            }
            Phoning::Texting { .. } if said && moving => strolling,
            Phoning::Strolling { .. } if said && !moving => Phoning::Texting { at: back },
            Phoning::Texting { .. } | Phoning::Strolling { .. } if !said && ready => {
                let mut put = self.putting(now).ok_or(After::Standing)?;
                if put.walking && !moving {
                    return Err(After::Standing);
                }
                if moving && !put.walking {
                    put.set_off(self.side_by_side, self.cycle);
                }
                Phoning::Putting(put)
            }
            Phoning::Texting { at } => Phoning::Texting { at: if at + dt >= end { at + dt - end + back } else { at + dt } },
            Phoning::Strolling { clock } => Phoning::Strolling { clock: (clock + dt * pace).rem_euclid(Putting::STROLL) },
            Phoning::Putting(now) if said => Phoning::Taking(now.turned(self.cycle)),
            Phoning::Putting(now) if now.walking && !moving => return Err(After::Standing),
            Phoning::Putting(mut now) => {
                now.at += dt;
                if moving && !now.walking {
                    now.set_off(self.side_by_side, self.cycle);
                }
                if now.at >= Putting::PIECE {
                    return Err(if now.walking { After::Walking(now.phase(self.cycle)) } else { After::Standing });
                }
                Phoning::Putting(now)
            }
        })
    }

    /// Where each of its people waits (seconds).
    fn waits(&self, now: Option<Phoning>, taking: Taking) -> [f32; 6] {
        let (take, raise) = match now {
            Some(Phoning::Taking(now)) => now.waits(),
            _ => taking.waits(),
        };
        let stroll = match now {
            Some(Phoning::Taking(now)) => now.stroll_clock(self.cycle).rem_euclid(Putting::STROLL),
            _ => self.side_by_side / 3.0 * Putting::STROLL,
        };
        let put = match now {
            Some(Phoning::Putting(now)) => now,
            Some(now) => self.putting(now).unwrap_or(Putting::standing(self.phone.back)),
            None => Putting::standing(self.phone.back),
        };
        let (into, out) = put.waits();
        [take, raise, self.phone.back, stroll, into, out]
    }
}

#[derive(Default)]
pub(super) struct PhoneInHand {
    pub(super) cast: Cast,
    now: Option<Phoning>,
}

impl PhoneInHand {
    /// A frame on; `free`: nothing over it (the jump, the knee, the crank). What it ended in, if it did.
    ///
    /// # Safety
    /// On the game's main thread.
    pub(super) unsafe fn frame(&mut self, game: &person::Game, said: bool, free: bool, now: Now) -> Option<After> {
        if !said && self.cast.people.is_none() {
            return None;
        }
        let own = person::profile(now.name)?;
        let phones = Phones {
            phone: own.phone?,
            idle: own.settle?.idle,
            cycle: own.walk.cycle,
            side_by_side: own.go.map_or(0.5, |go| go.walk),
        };
        if !own.puts_away {
            return None;
        }
        // SAFETY: the caller's contract.
        if !unsafe { self.cast.made(game, now.at, own.prefix, &PHONES, now.outfit) } {
            return None;
        }
        let lengths = phones.lengths();
        let taking = phones.taking(now.moving, now.stands, now.phase);
        let mut ended = None;
        self.now = match self.now {
            _ if !free => None,
            None => (said && self.cast.left(0, taking.take_clock(), lengths[0]) <= READY).then_some(Phoning::Taking(taking)),
            Some(at) => {
                let begins = phones.putting(at).map(|put| put.in_clock());
                let ready = begins.is_none_or(|to| self.cast.left(4, to, lengths[4]) <= READY);
                match phones.after(at, said, now.moving, now.dt, now.pace, ready) {
                    Ok(next) => Some(next),
                    Err(after) => {
                        ended = Some(after);
                        None
                    }
                }
            }
        };
        let waits = phones.waits(self.now, taking);
        // SAFETY: the caller's contract, made above.
        unsafe { self.cast.put(game, now.at, &lengths, self.now.map(|now| now.plays()), &waits) };
        ended
    }
}

// ---- The trailer's crank ----

const CRANKS: [&str; 3] = ["crank", "crup", "crdown"];
const CRANK_LENGTHS: [f32; 3] = [Crank::LENGTH, Crank::TURN, Crank::TURN];
/// How fast their turns follow the ones told (a share of what's left, per second).
const TURNS_EASE: f32 = 8.0;

/// `now` `dt` seconds later, the crank turned so far as `said` (none: let go), its way `up` or down; `ready` whether it
/// can be let go of.
fn crank_after(now: Crank, said: Option<f32>, up: bool, dt: f32, ready: bool) -> Option<Crank> {
    let next = match now {
        Crank::Taking { piece, at } => Crank::Taking { piece, at: at + dt },
        Crank::Letting { piece, at } => Crank::Letting { piece, at: at + dt },
        Crank::Turning { turned } => match said {
            Some(to) => Crank::Turning { turned: turned + (to - turned).max(0.0) * (dt * TURNS_EASE).min(1.0) },
            None => {
                let leaves = Crank::leaves(turned);
                if leaves - turned < 2e-3 && ready {
                    return Some(Crank::letting(leaves, up));
                }
                Crank::Turning { turned: (turned + Crank::LEAVES_AT * dt).min(leaves) }
            }
        },
    };
    match next {
        Crank::Taking { .. } if next.done() => Some(Crank::Turning { turned: 0.0 }),
        Crank::Letting { .. } if next.done() => None,
        next => Some(next),
    }
}

#[derive(Default)]
pub(super) struct AtTheCrank {
    pub(super) cast: Cast,
    now: Option<Crank>,
    up: bool,
}

impl AtTheCrank {
    /// A frame on, as [`PhoneInHand::frame`].
    ///
    /// # Safety
    /// On the game's main thread.
    pub(super) unsafe fn frame(&mut self, game: &person::Game, said: Option<(bool, f32)>, now: Now) -> Option<After> {
        if said.is_none() && self.cast.people.is_none() {
            return None;
        }
        let own = person::profile(now.name).filter(|own| own.cranks)?;
        let idle = own.settle?.idle;
        // SAFETY: the caller's contract.
        if !unsafe { self.cast.made(game, now.at, own.prefix, &CRANKS, now.outfit) } {
            return None;
        }
        let was = self.now;
        let taking = Crank::taking(now.stands, idle);
        self.now = match was {
            _ if now.moving => None,
            None => said.filter(|_| self.cast.left(0, taking.clock(), Crank::LENGTH) <= READY).map(|(up, _)| {
                self.up = up;
                taking
            }),
            Some(at) => {
                let lets = match at {
                    Crank::Turning { turned } => Crank::letting(Crank::leaves(turned), self.up).clock(),
                    _ => 0.0,
                };
                crank_after(at, said.map(|(_, turned)| turned), self.up, now.dt, self.cast.left(0, lets, Crank::LENGTH) <= READY)
            }
        };
        let plays = self.now.map(|at| match at {
            Crank::Turning { .. } => (if self.up { 1 } else { 2 }, at.clock()),
            _ => (0, at.clock()),
        });
        let reach = match self.now {
            Some(Crank::Turning { turned }) => {
                let from = if said.is_some() { 0.0 } else { Crank::leaves(turned) };
                Crank::letting(from, self.up).clock() - 2.0 * STEP
            }
            _ => Crank::waits(now.stands, idle),
        };
        // SAFETY: the caller's contract, made above.
        unsafe { self.cast.put(game, now.at, &CRANK_LENGTHS, plays, &[reach, 0.0, 0.0]) };
        (was.is_some() && self.now.is_none() && !now.moving).then_some(After::Standing)
    }
}

// ---- The pump's nozzle and hose ----

#[derive(Default)]
pub(super) struct Carrying {
    pub(super) cast: Cast,
    /// Frames its people have been there: drawn from the third on, as the player's own.
    frames: u8,
    nozzle: Option<Person>,
    hose: Option<crate::pump_hose::Hose>,
}

/// What the picture of a player's hose needs, from what their plugin told.
fn hose_now(held: &Held) -> Option<refuel::HoseNow> {
    let off = |by: [f32; 3]| [0, 1, 2].map(|i| held.pump[i] + f64::from(by[i]));
    (held.flags & Held::NOZZLE != 0).then(|| refuel::HoseNow {
        pump: held.pump,
        out: held.out,
        truck_side: off(held.side),
        rise: std::sync::Arc::new(held.rise.iter().map(|cm| f32::from(*cm) / 100.0).collect()),
        inserted: (held.flags & Held::IN_TANK != 0).then(|| (off(held.at), held.yaw)),
        pumping: held.flags & Held::PUMPING != 0,
    })
}

/// What the player's own plugin tells the others of their hose.
pub(super) fn told(now: &refuel::HoseNow) -> Held {
    let off = |at: [f64; 3]| [0, 1, 2].map(|i| (at[i] - now.pump[i]) as f32);
    let rise = |i: usize| now.rise.get(i).or(now.rise.last()).copied().unwrap_or(0.0);
    let (at, yaw) = now.inserted.map_or(([0.0; 3], 0.0), |(at, yaw)| (off(at), yaw));
    Held {
        flags: Held::NOZZLE
            | if now.inserted.is_some() { Held::IN_TANK } else { 0 }
            | if now.pumping { Held::PUMPING } else { 0 },
        pump: now.pump,
        out: now.out,
        side: off(now.truck_side),
        at,
        yaw,
        rise: std::array::from_fn(|i| (rise(i) * 100.0).round().clamp(-127.0, 127.0) as i8),
        ..Held::default()
    }
}

impl Carrying {
    /// A frame on: the nozzle in their hand, or on its own; their hose, to be drawn. `free`: nothing over it.
    ///
    /// # Safety
    /// On the game's main thread, `slot` theirs.
    pub(super) unsafe fn frame(
        &mut self,
        game: &person::Game,
        slot: usize,
        held: &Held,
        free: bool,
        (feet, yaw): ([f64; 3], f32),
        now: Now,
    ) -> Option<crate::hose_draw::Shape> {
        let Some(hose) = hose_now(held) else {
            // SAFETY: the caller's contract.
            unsafe { self.let_go(game, slot) };
            return None;
        };
        let own = person::profile(now.name);
        let cycle = person::gaits(now.name).0.cycle;
        // SAFETY: the caller's contract.
        unsafe {
            if let Some(own) = own
                && self.cast.made(game, now.at, own.prefix, &["fuel", "nzwalk"], now.outfit)
            {
                self.frames = self.frames.saturating_add(1);
                let people = self.cast.people.as_mut().into_iter().flatten();
                for (role, one) in people.enumerate() {
                    let by = if role == 1 { to_phase(person::clock_of(one), cycle, now.phase) } else { 0.0 };
                    person::place_remote(game, one, now.at, by);
                }
                self.cast.drawn = (free && self.frames > 2).then_some(usize::from(now.moving));
            }
        }
        let end = self.cast.drawn.map(|role| match role {
            1 => super::hose_end::walking(now.phase),
            _ => super::hose_end::STANDING,
        });
        let in_model = own.is_some_and(|own| own.prefix == "wb");
        let (joint, out, loose) = super::nozzle_place(&hose, feet, yaw, end, in_model);
        let at = loose.map(|(at, turned)| Placement::at(at, turned / std::f32::consts::TAU));
        // SAFETY: the caller's contract.
        unsafe { person::nozzle_at(game, slot, &mut self.nozzle, at.as_ref()) };
        let rope = self.hose.get_or_insert_with(Default::default);
        Some(super::hose_shape(rope, &hose, feet, joint, out, ([0.0; 3], 0.0, 0.0), now.dt))
    }

    /// # Safety
    /// On the game's main thread, its people drawn no more.
    pub(super) unsafe fn let_go(&mut self, game: &person::Game, slot: usize) {
        self.hose = None;
        self.frames = 0;
        // SAFETY: the caller's contract.
        unsafe {
            person::nozzle_at(game, slot, &mut self.nozzle, None);
            // Not in the frame it was still drawn: `remote` says who's drawn after this.
            // Nor while one is still drawn over the next.
            let drawn = self.cast.drawn.take().is_some();
            if !drawn && !(0..2).any(|role| self.cast.still_drawn(game, role)) {
                self.cast.let_go(game);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;
    const NAMES: [&str; 8] = ["wh_walk", "wc_walk", "wg_walk", "wx_walk", "wo_walk", "wt_walk", "wm_walk", "wb_walk"];

    #[test]
    fn a_jump_goes_up_and_comes_down_on_the_same_ground() {
        let mut jump = Jump::default();
        assert_eq!(jump.height(false, 5.0, DT), 5.0);
        // Told in the air for 0.6 s, the told height wandering.
        let heights: Vec<f64> = (0..60).map(|i| jump.height(i < 36, 5.0 + f64::from(i % 7) * 0.05, DT)).collect();
        let top = heights[..36].iter().copied().fold(0.0, f64::max);
        assert!((5.44..5.48).contains(&top), "{top}");
        assert!(heights[..36].iter().all(|h| *h >= 5.0));
        // Told once, played once.
        assert!(heights[..36].windows(2).filter(|p| p[0] == 5.0 && p[1] > 5.0).count() <= 1);
        for name in NAMES {
            let once = person::profile(name).unwrap().jumprun.unwrap();
            assert!(jump_clock(once, 0.3, true).is_some() && jump_clock(once, 0.8, true).is_none(), "{name}");
            assert!(jump_clock(once, 1.2, false).is_none(), "{name}");
        }
    }

    #[test]
    fn the_phone_is_taken_typed_in_walked_with_and_put_away() {
        for name in NAMES {
            let own = person::profile(name).unwrap();
            assert!(own.puts_away, "{name}");
            let phones = Phones {
                phone: own.phone.unwrap(),
                idle: own.settle.unwrap().idle,
                cycle: own.walk.cycle,
                side_by_side: own.go.unwrap().walk,
            };
            let lengths = phones.lengths();
            let mut now = Ok(Phoning::Taking(phones.taking(false, 1.0, 0.0)));
            let mut roles = Vec::new();
            for frame in 0..900 {
                let Ok(at) = now else { break };
                let (role, clock) = at.plays();
                assert!((-0.2..=lengths[role] + 0.01).contains(&clock), "{name}: {role} at {clock}");
                if roles.last() != Some(&role) {
                    roles.push(role);
                }
                for (role, to) in phones.waits(Some(at), phones.taking(false, 0.0, 0.0)).into_iter().enumerate() {
                    assert!((-0.3..=lengths[role]).contains(&to), "{name}: {role} waits at {to}");
                }
                now = phones.after(at, frame < 600, (240..420).contains(&frame), DT, 1.0, true);
            }
            assert_eq!(roles, [0, 1, 2, 3, 2, 4, 5], "{name}");
            assert_eq!(now, Err(After::Standing), "{name}");
            // Put away walking: walking on.
            let mut now = Ok(Phoning::Strolling { clock: 1.0 });
            for _ in 0..90 {
                now = now.and_then(|at| phones.after(at, false, true, DT, 1.0, true));
            }
            assert!(matches!(now, Err(After::Walking(_))), "{name}: {now:?}");
        }
    }

    #[test]
    fn the_crank_is_taken_turned_and_let_go() {
        for up in [true, false] {
            let mut now = Some(Crank::taking(0.7, 5.0));
            let (mut turned, mut order) = (0.0f32, Vec::new());
            for frame in 0..900 {
                // Two turns a second, told ten times a second, for six seconds; then let go.
                let told = (frame / 6) as f32 * 0.1 * 0.5;
                now = now.and_then(|at| crank_after(at, (frame < 360).then_some(told), up, DT, true));
                let step = match now {
                    Some(Crank::Taking { .. }) => 0,
                    Some(Crank::Turning { turned: to }) => {
                        assert!(to >= turned && to - turned < 0.12, "{turned} -> {to}");
                        turned = to;
                        1
                    }
                    Some(Crank::Letting { .. }) => 2,
                    None => 3,
                };
                if order.last() != Some(&step) {
                    order.push(step);
                }
            }
            assert_eq!(order, [0, 1, 2, 3]);
            assert!(turned > 2.7, "{turned}");
        }
    }

    #[test]
    fn a_hose_is_told_whole() {
        let now = refuel::HoseNow {
            pump: [12_345.5, 7.25, -98_765.125],
            out: 1.25,
            truck_side: [12_347.5, 7.25, -98_765.0],
            rise: std::sync::Arc::new(vec![0.15, 0.15, 0.08, 0.0]),
            inserted: Some(([12_347.0, 8.0, -98_764.5], 0.5)),
            pumping: true,
        };
        let held = told(&now);
        let read = hose_now(&Held::read(&held.bytes()).unwrap()).unwrap();
        let near = |a: [f64; 3], b: [f64; 3]| (0..3).all(|i| (a[i] - b[i]).abs() < 1e-4);
        assert!(near(read.pump, now.pump) && near(read.truck_side, now.truck_side) && read.out == now.out);
        assert!(near(read.inserted.unwrap().0, now.inserted.unwrap().0) && read.pumping);
        assert!((read.rise[2] - 0.08).abs() < 1e-6 && read.rise[20] == 0.0);
        assert!(hose_now(&Held::default()).is_none());
    }
}
