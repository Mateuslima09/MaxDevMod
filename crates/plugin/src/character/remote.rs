//! The other players on foot in the Convoy's multiplayer (owner 2026-12-21: "aparecer o personagem da outra
//! pessoa"), as the game's own people, the way the clerk by the trailer is (`freight`). The app says where each
//! one's feet are and which way they face (`HostBlock::avatars`, from their own plugin's `PluginBlock::walker`, ten
//! times a second). Each gets a person of the game's (the one they chose, else the game's man) in a slot of its own
//! (`person::show_remote`), moved smoothly toward where they were last said to be and facing the way they go. Each
//! has two of the game's people, walking and standing (as the player's own body: `<prefix>_walk` and
//! `<prefix>_idle`, else the game's man and his standing ones), both kept in place; the one drawn is the walking
//! one while they move (its steps at their pace), the standing one, breathing, once they stop (owner 2026-12-21:
//! it froze mid-step), and the running one (`<prefix>_run`) while they run (owner 2026-12-27: "he sort of walks fast, he
//! doesn't run"). Gone from the list, or the game no longer in a Convoy: let go.

use std::collections::{HashMap, HashSet};
use std::f32::consts::TAU;
use std::sync::Mutex;
use std::time::Instant;

use westplay_shared::{AVATAR_FINDS_GROUND, Avatar, CHARACTER_GAME_PERSON, CHARACTER_PEOPLE, CHARACTER_PERSON};

use super::animation::{Crouch, CrouchWalk, Gesture, Gesturing, Go, Strolled, Strolling, Strolls};
use super::remote_doing::{After, AtTheCrank, Carrying, Jump, Now, PhoneInHand};
use super::{Placement, State, heading_of, person, turn_toward};
use crate::log;

/// How fast a person catches up with where they were last said to be (a share of the way, per second): the places
/// come ten times a second, and this smooths the steps between them.
const CATCH_UP: f64 = 8.0;
/// Farther than this from where they were said to be (metres), they're put there at once.
const JUMP_PAST: f64 = 15.0;
/// Moving faster than this (m/s), they start walking; slower than this, they stop (apart, so they don't flicker
/// between the two).
const WALKS_FROM: f64 = 0.45;
const STANDS_BELOW: f64 = 0.25;
/// The walking animation's own pace (m/s, the game's people's: a step each 0.75 m): faster, it plays faster.
const WALK_PACE: f64 = 1.6;
/// Faster than this (m/s) they run, slower than this they walk again: walking goes at most at ~2.2, running at ~3.8.
const RUNS_FROM: f64 = 2.9;
const WALKS_BELOW: f64 = 2.45;
/// The running animation's own pace (m/s).
const RUN_PACE: f64 = 3.78;

/// Whether they run, going at `speed` (m/s), `ran` whether they did the frame before.
fn runs(speed: f64, ran: bool) -> bool {
    speed > if ran { WALKS_BELOW } else { RUNS_FROM }
}

/// How fast their speed follows their steps (per second), and how fast they turn (radians a second).
const SPEED_EASE: f64 = 6.0;
const TURN: f32 = 6.0;

/// Another player's gesture of the wheel (owner 2026-12-27: "the G animations don't show for the other players"),
/// stood still or walked with.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Acting {
    Still(Gesture),
    Walking(Strolled),
}

/// The people a gesture is played with: back to standing (`_gesture1`), the gesture (`_gesture2`), raised and lowered
/// walking (`_gwalk1`) and walked with (`_gwalk2`).
const ACTS: [&str; 4] = ["gesture1", "gesture2", "gwalk1", "gwalk2"];
const ACT_LENGTHS: [f32; 4] = [Gesture::WAYS_LENGTH, Gesture::MOVES_LENGTH, Strolled::TIES_LENGTH, Strolled::WITH_LENGTH];
const WAYS: usize = 0;
const MOVES: usize = 1;
const TIES: usize = 2;
const WITH: usize = 3;
/// The most of its own frames one waiting is sent on by in a frame of the game.
const SENT_ON: f32 = 120.0 * person::STEP;

impl Acting {
    /// Which of its people plays it, and where in its animation (seconds).
    fn plays(&self) -> (usize, f32) {
        match self {
            Self::Still(now) => (if now.in_ways() { WAYS } else { MOVES }, now.clock()),
            Self::Walking(now) => (if matches!(now.now, Strolling::With { .. }) { WITH } else { TIES }, now.clock()),
        }
    }

    fn which(&self) -> usize {
        match self {
            Self::Still(now) => now.which,
            Self::Walking(now) => now.which,
        }
    }

    /// Where each of its people waits for what may come next (seconds).
    fn waits(&self) -> [f32; 4] {
        let which = self.which();
        let walked = if Strolled::can(which) { which } else { 0 };
        let leaves = match self {
            Self::Still(now) => match now.now {
                Gesturing::Doing { at } => now.leaves(at).0,
                _ => 0,
            },
            Self::Walking(_) => 0,
        };
        let moves = match self {
            Self::Still(now) => now.with().map_or(Gesture::starts(which), Gesture::without_starts),
            Self::Walking(now) => now.stood().clock(),
        };
        [Gesture::goes(which, leaves) - person::STEP, moves, Strolled::ties(walked, true), Strolled::starts(walked)]
    }

    /// The gesture `which` begun: from standing, or walking at `phase` of its cycle (`cycle` seconds).
    fn begun(which: usize, walking: bool, phase: f32, cycle: f32) -> Option<Self> {
        match walking {
            true if Strolled::can(which) => Some(Self::Walking(Strolled::raising(which, phase, cycle))),
            true => None,
            false => Some(Self::Still(Gesture { which, now: Gesturing::Doing { at: 0.0 } })),
        }
    }

    /// `seconds` later: `said` the gesture their own plugin says, `walking` whether they walk (at `phase` of the
    /// cycle), `ready` the way back in its place. None: over.
    fn after(self, seconds: f32, said: Option<usize>, walking: bool, phase: f32, gait: (f32, Go), ready: bool) -> Option<Self> {
        let which = self.which();
        let on = said == Some(which);
        match self {
            Self::Still(now) if !walking => now.after(seconds, !on, ready).map(Self::Still),
            // Off with it as it is, or without.
            Self::Still(now) => (on && Strolled::can(which)).then(|| Self::Walking(Strolled::onto(now, phase, gait.0))),
            Self::Walking(now) if walking => match now.after(seconds, true, !on, gait.1) {
                Strolls::On(next) => Some(Self::Walking(next)),
                _ => None,
            },
            Self::Walking(now) => on.then(|| Self::Still(now.stood())),
        }
    }
}

/// What they'd begin to have, sitting: `with` as their plugin says, unless it's the one `had` already.
fn to_have(now: Gesture, with: Option<usize>, had: Option<usize>) -> Option<usize> {
    with.filter(|_| now.which == Gesture::SITTING && now.rests() && had != with)
}

/// Another player crouched (owner 2026-12-27: "make the crouch show in the multiplayer"), as the player's own body does it
/// (`person::place`): down on the knee and up again, from it into walking crouched, walking so, and into the knee.
/// Seconds into each animation.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Low {
    Knee { at: f32 },
    Starting { at: f32 },
    Walking { clock: f32 },
    Settling { piece: usize, at: f32 },
}

/// The people it's played with, in `Low`'s order.
const LOWS: [&str; 4] = ["crouch", "cstart", "cwalk", "csettle"];
/// Walking crouched's own pace (m/s).
const LOW_PACE: f64 = 1.25;

/// The timings of a person's crouch, and whether they go into it walking without the knee first (`Shift::ways`).
#[derive(Clone, Copy, Debug)]
struct Lows {
    crouch: Crouch,
    walk: CrouchWalk,
    straight: bool,
}

impl Lows {
    fn lengths(&self) -> [f32; 4] {
        [self.crouch.length, self.walk.start, self.walk.cycle, self.walk.settle.length()]
    }

    /// `now` `seconds` later: `said` whether they're crouched, `moving` whether they move, at `phase` of walking's cycle,
    /// `pace` their steps' against walking crouched's own. None: standing, or walking as usual.
    fn after(&self, now: Option<Low>, said: bool, moving: bool, phase: f32, seconds: f32, pace: f32) -> Option<Low> {
        let Crouch { length, bottom, up } = self.crouch;
        let cycle = self.walk.cycle;
        let settle = self.walk.settle;
        match now {
            None if !said => None,
            None if moving && self.straight => Some(Low::Walking { clock: phase.rem_euclid(1.0) * cycle }),
            None => Some(Low::Knee { at: 0.0 }),
            Some(Low::Knee { at }) if said && moving && at >= bottom && at <= bottom + 1e-3 => Some(Low::Starting { at: 0.0 }),
            Some(Low::Knee { at }) => {
                // Turned round where it is: up is down backwards.
                let turned = if said { at > bottom + 1e-3 } else { at < bottom };
                let at = if turned { length - at } else { at } + seconds;
                let at = if said { at.min(bottom) } else { at };
                (at < up).then_some(Low::Knee { at })
            }
            // Up on the move at once; stopped, from the knee.
            Some(_) if !said => (!moving).then_some(Low::Knee { at: bottom }),
            Some(Low::Starting { at }) if at + seconds >= self.walk.start => {
                Some(Low::Walking { clock: (self.walk.start + 1.0 / 30.0).rem_euclid(cycle) })
            }
            Some(Low::Starting { at }) => Some(Low::Starting { at: at + seconds }),
            Some(Low::Walking { clock }) if moving => {
                Some(Low::Walking { clock: (clock + seconds * pace).rem_euclid(cycle) })
            }
            Some(Low::Walking { clock }) => {
                let piece = settle.nearest(clock, cycle);
                Some(Low::Settling { piece, at: settle.start(piece) })
            }
            Some(Low::Settling { piece, .. }) if moving => {
                Some(Low::Walking { clock: piece as f32 / settle.per_gait as f32 * cycle })
            }
            Some(Low::Settling { piece, at }) if at + seconds >= settle.start(piece) + settle.piece => {
                Some(Low::Knee { at: bottom })
            }
            Some(Low::Settling { piece, at }) => Some(Low::Settling { piece, at: at + seconds }),
        }
    }

    /// Where each of its people waits for what may come next (seconds).
    fn waits(&self, now: Option<Low>) -> [f32; 4] {
        let settle = self.walk.settle;
        let piece = match now {
            Some(Low::Walking { clock }) => settle.nearest(clock, self.walk.cycle),
            _ => 0,
        };
        let knee = if now.is_some() { self.crouch.bottom } else { 0.0 };
        [knee, 0.0, self.walk.start + 1.0 / 30.0, settle.start(piece)]
    }
}

impl Low {
    fn plays(&self) -> (usize, f32) {
        match *self {
            Self::Knee { at } => (0, at),
            Self::Starting { at } => (1, at),
            Self::Walking { clock } => (2, clock),
            Self::Settling { at, .. } => (3, at),
        }
    }
}

/// The people for their crouch, made at the first one, and where it is.
#[derive(Default)]
struct Crouching {
    people: Option<Vec<person::Person>>,
    now: Option<Low>,
    drawn: Option<usize>,
    /// How far down their head is (metres), for their name.
    down: f32,
}

/// The people for their gestures, made at the first one, and the gesture going on.
#[derive(Default)]
struct Acts {
    /// None: not made yet; empty: the person has none.
    people: Option<Vec<person::Person>>,
    now: Option<Acting>,
    /// Over by itself while still said: not begun again until something else is.
    over: Option<usize>,
    /// What they've begun to have sitting, while it's still said.
    had: Option<usize>,
    /// The one drawn last frame: left where it is this one.
    drawn: Option<usize>,
}

/// Another player's person in the game: walking and, if the game has one, standing.
struct Remote {
    walker: person::Person,
    stander: Option<person::Person>,
    runner: Option<person::Person>,
    acts: Acts,
    low: Crouching,
    jump: Jump,
    crank: AtTheCrank,
    phone: PhoneInHand,
    carry: Carrying,
    /// The beach chair, while they sit on it.
    chair: Option<person::Person>,
    /// Their smoking and peeing (`habits`).
    habits: super::habits::Habits,
    /// What they eat or drink (`meals`).
    meal: super::meals::Meal,
    /// The mover's name of their walking person.
    name: &'static str,
    walking: bool,
    running: bool,
    slot: usize,
    at: [f64; 3],
    yaw: f32,
    speed: f64,
    /// The ground last found under the test's fake player.
    ground: Option<f64>,
    /// Their eyes over their feet (metres).
    eyes: f64,
    /// Who they were made as, and wearing what (`Avatar::person`).
    person: u32,
}

impl Remote {
    /// The one to draw now.
    fn shown(&mut self) -> &mut person::Person {
        for cast in [&mut self.jump.cast, &mut self.crank.cast, &mut self.phone.cast] {
            if let Some(one) = cast.drawn() {
                return one;
            }
        }
        if let (Some(role), Some(people)) = (self.acts.drawn, self.acts.people.as_mut())
            && let Some(acting) = people.get_mut(role)
        {
            return acting;
        }
        if let (Some(role), Some(people)) = (self.low.drawn, self.low.people.as_mut())
            && let Some(low) = people.get_mut(role)
        {
            return low;
        }
        if let Some(one) = self.carry.cast.drawn() {
            return one;
        }
        match (&mut self.stander, &mut self.runner) {
            (Some(stander), _) if !self.walking => stander,
            (_, Some(runner)) if self.walking && self.running => runner,
            _ => &mut self.walker,
        }
    }

    /// Walking and running a frame on (`dt` seconds) at `placement`: the one they do at their pace, the other kept on the
    /// same foot, ready.
    ///
    /// # Safety
    /// On the game's main thread, both as `show_remote` made them.
    unsafe fn step(&mut self, game: &person::Game, placement: &Placement, dt: f32) {
        self.running = self.walking && self.runner.is_some() && runs(self.speed, self.running);
        let (walk, run) = person::gaits(self.name);
        let phase = person::run_phase(self.name);
        let clocks = (person::clock_of(&self.walker), self.runner.as_ref().map(person::clock_of));
        let (walk_by, run_by) = match (self.walking, clocks.1, run) {
            (false, ..) => (0.0, 0.0),
            (true, Some(clock), Some(run)) if self.running => {
                let by = dt * (self.speed / RUN_PACE).clamp(0.7, 1.4) as f32;
                (person::to_phase(clocks.0, walk.cycle, (clock + by) / run.cycle - phase), by)
            }
            (true, clock, run) => {
                let by = dt * (self.speed / WALK_PACE).clamp(0.6, 2.2) as f32;
                let with = clock.zip(run).map_or(0.0, |(clock, run)| {
                    person::to_phase(clock, run.cycle, (clocks.0 + by) / walk.cycle + phase)
                });
                (by, with)
            }
        };
        // SAFETY: the caller's contract.
        unsafe {
            person::place_remote(game, &mut self.walker, placement, walk_by);
            if let Some(runner) = self.runner.as_mut() {
                person::place_remote(game, runner, placement, run_by);
            }
        }
    }

    /// Their crouch a frame on (`dt` seconds), `said` by their own plugin; what plays it put at `placement`.
    ///
    /// # Safety
    /// On the game's main thread, both as `show_remote` made them.
    unsafe fn crouch(&mut self, game: &person::Game, placement: &Placement, said: bool, dt: f32) {
        let last = self.low.drawn.take();
        let own = person::profile(self.name);
        let low = person::crouched_eyes(self.name);
        let part = match self.low.now {
            Some(Low::Knee { .. } | Low::Settling { .. }) if said => low.knee_drop,
            Some(Low::Starting { .. } | Low::Walking { .. }) if said => low.walk_drop,
            _ => 0.0,
        };
        self.low.down += (part * self.eyes as f32 - self.low.down) * (dt * 6.0).min(1.0);
        if !said && self.low.now.is_none() && self.low.people.is_none() {
            return;
        }
        let Some((prefix, lows)) = own.and_then(|own| {
            let straight = own.shift.is_some_and(|shift| shift.ways == 4);
            Some((own.prefix, Lows { crouch: own.crouch?, walk: own.crouch_walk?, straight }))
        }) else {
            return;
        };
        if self.low.people.is_none() {
            let mut made = Vec::new();
            for animation in LOWS {
                // SAFETY: the caller's contract.
                match unsafe { person::show_remote(game, placement, &[&format!("{prefix}_{animation}")], self.outfit()) } {
                    Ok(one) => made.push(one),
                    Err(why) => {
                        log!("multiplayer: no crouch for a player ({prefix}_{animation}): {why}");
                        for one in made.drain(..) {
                            // SAFETY: as above, just made.
                            unsafe { person::hide_remote(game, one) };
                        }
                        break;
                    }
                }
            }
            self.low.people = Some(made);
        }
        let Some(people) = self.low.people.as_mut().filter(|people| people.len() == LOWS.len()) else { return };
        let phase = person::clock_of(&self.walker) / person::gaits(self.name).0.cycle;
        let pace = (self.speed / LOW_PACE).clamp(0.6, 1.6) as f32;
        self.low.now = lows.after(self.low.now, said, self.walking, phase, dt, pace);
        let (lengths, waits) = (lows.lengths(), lows.waits(self.low.now));
        let plays = self.low.now.map(|now| now.plays());
        self.low.drawn = plays.map(|(role, _)| role);
        for (role, one) in people.iter_mut().enumerate() {
            let kept = last == Some(role) || person::still_drawn(game, one);
            let left = |to: f32| person::ahead(person::clock_of(one), to, lengths[role]);
            let by = match plays {
                Some((played, to)) if played == role => left(to),
                // The one drawn last frame, or still over the next, is left as it was.
                _ if kept => 0.0,
                _ => left(waits[role]).min(SENT_ON),
            };
            // SAFETY: the caller's contract.
            unsafe { person::place_remote(game, one, placement, by) };
        }
    }

    /// The jump, the crank, the phone and the nozzle a frame on, as their own plugin says; their hose, to be drawn.
    ///
    /// # Safety
    /// On the game's main thread, all as `show_remote` made them.
    unsafe fn hands(&mut self, game: &person::Game, at: &Placement, avatar: &Avatar, dt: f32, pace: f32) -> Option<crate::hose_draw::Shape> {
        let told = |bit: u32| avatar.held.flags & bit != 0;
        let cycle = person::gaits(self.name).0.cycle;
        let now = Now {
            at,
            name: self.name,
            outfit: self.outfit(),
            moving: self.walking,
            stands: self.stander.as_ref().map_or(0.0, person::clock_of),
            phase: person::clock_of(&self.walker) / cycle,
            pace,
            dt,
        };
        let cranks = avatar.doing & westplay_shared::DOING_CRANKING != 0;
        let turned = cranks.then_some((told(westplay_shared::Held::CRANK_UP), avatar.held.turned));
        // SAFETY: the caller's contract.
        unsafe {
            self.jump.frame(game, now);
            let busy = self.jump.cast.is_drawn() || self.low.now.is_some() || self.acts.now.is_some();
            let crank = self.crank.frame(game, turned.filter(|_| !busy), now);
            let busy = busy || self.crank.cast.is_drawn();
            let phone = self.phone.frame(game, told(westplay_shared::Held::PHONE), !busy, now);
            // Standing goes on from its first frame, walking from the same foot.
            match crank.or(phone) {
                Some(After::Standing) => {
                    let idle = person::profile(self.name).and_then(|own| own.settle).map(|settle| settle.idle);
                    if let (Some(stander), Some(idle)) = (self.stander.as_mut(), idle) {
                        let by = person::ahead(person::clock_of(stander), 0.0, idle);
                        person::place_remote(game, stander, at, by);
                    }
                }
                Some(After::Walking(phase)) => {
                    let by = super::animation::to_phase(person::clock_of(&self.walker), cycle, phase);
                    person::place_remote(game, &mut self.walker, at, by);
                }
                None => {}
            }
            let free = !busy && !self.phone.cast.is_drawn();
            self.carry.frame(game, self.slot, &avatar.held, free, (self.at, self.yaw), now)
        }
    }

    /// How far down they are on the beach chair, if they sit.
    fn sat(&self) -> Option<f32> {
        match self.acts.now {
            Some(Acting::Still(now)) => now.sat(),
            _ => None,
        }
    }

    /// Their gesture, `said` by their own plugin, a frame on; what plays it put at `placement`.
    ///
    /// # Safety
    /// On the game's main thread, both as `show_remote` made them.
    unsafe fn act(&mut self, game: &person::Game, placement: &Placement, doing: u32, dt: f32, pace: f32) {
        let (said, with) = (westplay_shared::gesture_in(doing), westplay_shared::seated_in(doing));
        if self.acts.had != with {
            self.acts.had = None;
        }
        let last = self.acts.drawn.take();
        if self.acts.over != said {
            self.acts.over = None;
        }
        let said = said.filter(|&which| self.acts.over != Some(which));
        if said.is_none() && self.acts.now.is_none() {
            // (The last one still over the next: along with them.)
            for one in self.acts.people.iter_mut().flatten() {
                if person::still_drawn(game, one) {
                    // SAFETY: the caller's contract.
                    unsafe { person::place_remote(game, one, placement, 0.0) };
                }
            }
            return;
        }
        let Some((prefix, cycle, go)) = person::gestures_of(self.name) else { return };
        if self.acts.people.is_none() {
            let mut made = Vec::new();
            for animation in ACTS {
                // SAFETY: the caller's contract.
                match unsafe { person::show_remote(game, placement, &[&format!("{prefix}_{animation}")], self.outfit()) } {
                    Ok(one) => made.push(one),
                    Err(why) => {
                        log!("multiplayer: no gestures for a player ({prefix}_{animation}): {why}");
                        for one in made.drain(..) {
                            // SAFETY: as above, just made.
                            unsafe { person::hide_remote(game, one) };
                        }
                        break;
                    }
                }
            }
            self.acts.people = Some(made);
        }
        let Some(people) = self.acts.people.as_mut().filter(|people| people.len() == ACTS.len()) else { return };
        let left = |people: &[person::Person], role: usize, to: f32| {
            person::ahead(person::clock_of(&people[role]), to, ACT_LENGTHS[role])
        };
        let phase = person::clock_of(&self.walker) / cycle;
        let seconds = if self.walking { dt * pace } else { dt };
        let mut waits = [None; 4];
        self.acts.now = match self.acts.now {
            None => said.and_then(|which| Acting::begun(which, self.walking, phase, cycle)).filter(|next| {
                let (role, to) = next.plays();
                // Its animation sent to where it begins first, unseen.
                let (at, near) = match role {
                    TIES => (Strolled::ties(next.which(), false), 300.0 * person::STEP),
                    _ => (to, 2.0 * person::STEP),
                };
                let ready = left(people, role, to) <= near;
                if !ready {
                    waits[role] = Some(at);
                }
                ready
            }),
            // Something to have sitting, its animation in its place.
            Some(Acting::Still(now))
                if to_have(now, with, self.acts.had).is_some_and(|what| {
                    !self.walking && last != Some(WAYS) && left(people, WAYS, Gesture::with_starts(what)) <= 2.0 * person::STEP
                }) =>
            {
                self.acts.had = with;
                with.map(|what| Acting::Still(Gesture { now: Gesturing::With { what, at: 0.0 }, ..now }))
            }
            Some(now) => {
                let had = if let Acting::Still(now) = now { now.with() } else { None };
                let ready = match had {
                    Some(what) => left(people, MOVES, Gesture::without_starts(what)) <= 4.0 * person::STEP,
                    None => left(people, WAYS, now.waits()[WAYS] + person::STEP) <= 4.0 * person::STEP,
                };
                // Lowered as they lower it; sitting on, or up.
                let on = said.filter(|_| had.is_none() || with == had);
                let next = now.after(seconds, on, self.walking, phase, (cycle, go), ready);
                if next.is_none() {
                    self.acts.over = said;
                }
                next
            }
        };
        let mut by = [0.0; 4];
        if let Some(now) = self.acts.now {
            waits = now.waits().map(Some);
            if let Acting::Still(now) = now
                && let Some(what) = to_have(now, with, self.acts.had)
            {
                waits[WAYS] = Some(Gesture::with_starts(what));
            }
            let (role, to) = now.plays();
            waits[role] = None;
            by[role] = left(people, role, to);
            self.acts.drawn = Some(role);
        }
        for role in 0..ACTS.len() {
            if let Some(to) = waits[role].filter(|_| last != Some(role) && !person::still_drawn(game, &mut people[role])) {
                by[role] = left(people, role, to).min(SENT_ON);
            }
            // SAFETY: the caller's contract.
            unsafe { person::place_remote(game, &mut people[role], placement, by[role]) };
        }
    }

    fn outfit(&self) -> u32 {
        westplay_shared::outfit_in(self.person)
    }

    /// All let go.
    ///
    /// # Safety
    /// On the game's main thread, both as `show_remote` made them.
    unsafe fn let_go(mut self, people: &person::Game) {
        person::draw_remote(people, self.slot, None);
        // SAFETY: the caller's contract.
        unsafe {
            person::chair_at(people, self.slot, &mut self.chair, None);
            for cast in [&mut self.jump.cast, &mut self.crank.cast, &mut self.phone.cast, &mut self.carry.cast] {
                cast.let_go(people);
            }
            self.carry.let_go(people, self.slot);
            person::hide_remote(people, self.walker);
            if let Some(runner) = self.runner {
                person::hide_remote(people, runner);
            }
            if let Some(stander) = self.stander {
                person::hide_remote(people, stander);
            }
            for one in self.acts.people.into_iter().chain(self.low.people).flatten() {
                person::hide_remote(people, one);
            }
        }
    }
}

#[derive(Default)]
struct Remotes {
    by_id: HashMap<u64, Remote>,
    /// Players the game made no person for (not tried again while they stay).
    refused: HashSet<u64>,
    tick: Option<Instant>,
}

// SAFETY: game objects (the people), used only on its main thread.
unsafe impl Send for Remotes {}

static REMOTES: Mutex<Option<Remotes>> = Mutex::new(None);

/// Once a frame, at its end: the other players' people put where they are, made or let go as they come and go.
///
/// # Safety
/// On the game's main thread, at the end of a frame.
pub(super) unsafe fn frame(state: &mut State) {
    let wanted: Vec<Avatar> = crate::bridge::get()
        .and_then(|bridge| bridge.host.avatars.read())
        .map(|avatars| avatars.all().to_vec())
        .unwrap_or_default();
    let mut guard = REMOTES.lock().unwrap_or_else(|e| e.into_inner());
    if wanted.is_empty() && guard.as_ref().is_none_or(|r| r.by_id.is_empty()) {
        if let Some(remotes) = guard.as_mut() {
            remotes.tick = None;
            remotes.refused.clear();
        }
        return;
    }
    // SAFETY: the code is the game's, read as it lies.
    state.game.get_or_insert_with(|| unsafe { super::locate() });
    let Some(people) = state.game.as_ref().and_then(|game| game.as_ref()).and_then(|game| game.people.as_ref())
    else {
        return;
    };
    let remotes = guard.get_or_insert_with(Remotes::default);
    let now = Instant::now();
    let dt = remotes.tick.map_or(0.0, |t| now.duration_since(t).as_secs_f64().min(0.1));
    remotes.tick = Some(now);
    // Gone from the list, or someone else now (dressed otherwise): let go, and made again below.
    let gone: Vec<u64> = remotes
        .by_id
        .iter()
        .filter(|(id, remote)| !wanted.iter().any(|a| a.id == **id && a.person == remote.person))
        .map(|(id, _)| *id)
        .collect();
    for id in gone {
        if let Some(remote) = remotes.by_id.remove(&id) {
            // SAFETY: on the game's main thread, both as `show_remote` made them.
            unsafe { remote.let_go(people) };
            log!("multiplayer: a player's person let go");
        }
    }
    let mut tags = Vec::new();
    let mut hoses = Vec::new();
    let mut things = Vec::new();
    let mut held = Vec::new();
    remotes.refused.retain(|id| wanted.iter().any(|a| a.id == *id));
    for avatar in &wanted {
        let mut target = avatar.feet;
        // The test's fake player walks a level circle: its feet put on the game's ground, once found.
        if avatar.person & AVATAR_FINDS_GROUND != 0
            && let Some(remote) = remotes.by_id.get_mut(&avatar.id)
        {
            crate::ray::ground_ask(remote.at);
            if let Some(height) = crate::ray::ground_answer() {
                if remote.ground.is_none() {
                    log!("multiplayer: the test player on the ground ({:+.2} m)", height - target[1]);
                }
                remote.ground = Some(height);
            }
            target[1] = remote.ground.unwrap_or(target[1]);
        }
        if let Some(remote) = remotes.by_id.get_mut(&avatar.id) {
            let before = remote.at;
            remote.at = if apart(before, target) > JUMP_PAST {
                target
            } else {
                let share = (dt * CATCH_UP).min(1.0);
                [0, 1, 2].map(|i| before[i] + (target[i] - before[i]) * share)
            };
            let jumps = avatar.doing & westplay_shared::DOING_JUMPING != 0;
            remote.at[1] = remote.jump.height(jumps, remote.at[1], dt as f32);
            let (dx, dz) = (remote.at[0] - before[0], remote.at[2] - before[2]);
            let step = if dt > 0.0 { (dx * dx + dz * dz).sqrt() / dt } else { 0.0 };
            remote.speed += (step - remote.speed) * (dt * SPEED_EASE).min(1.0);
            remote.walking = if remote.walking { remote.speed > STANDS_BELOW } else { remote.speed > WALKS_FROM };
            // Facing the way they go while walking; standing, the way their own body faces.
            let to = if remote.walking && (dx != 0.0 || dz != 0.0) { heading_of(dx, dz) } else { avatar.yaw };
            remote.yaw = turn_toward(remote.yaw, to, TURN * dt as f32);
            let placement = Placement::at(remote.at, remote.yaw / TAU);
            // The steps at their pace walking; standing, its own time.
            let pace = (remote.speed / WALK_PACE).clamp(0.6, 2.2) as f32;
            // SAFETY: on the game's main thread, both as `show_remote` made them.
            unsafe {
                remote.step(people, &placement, dt as f32);
                if let Some(stander) = remote.stander.as_mut() {
                    person::place_remote(people, stander, &placement, dt as f32);
                }
                remote.act(people, &placement, avatar.doing, dt as f32, pace);
                remote.crouch(people, &placement, avatar.doing & westplay_shared::DOING_CROUCHED != 0, dt as f32);
                hoses.extend(remote.hands(people, &placement, avatar, dt as f32, pace));
                let at = remote.sat().map(|_| super::chair_under(&placement, remote.yaw, remote.name));
                person::chair_at(people, remote.slot, &mut remote.chair, at.as_ref());
            }
            let gesture = match remote.acts.now {
                Some(Acting::Still(now)) => Some(now),
                _ => None,
            };
            let smoked = match remote.acts.now {
                Some(Acting::Walking(now)) => now.smoked(),
                _ => None,
            };
            things.extend(remote.habits.frame(gesture, smoked, remote.name, (remote.at, remote.yaw), 0.9, dt as f32));
            held.extend(remote.meal.frame(gesture, smoked, avatar.held.meal(), remote.name, (remote.at, remote.yaw)));
            // Their name over their head, sitting or crouched too.
            let lower = f64::from(remote.sat().unwrap_or(0.0) * person::chair(remote.name).drop + remote.low.down);
            tags.push(crate::name_tags::Tag {
                eyes: [remote.at[0], remote.at[1] + remote.eyes - lower, remote.at[2]],
                name: avatar.name(),
                talking: avatar.talking != 0,
            });
            let slot = remote.slot;
            person::draw_remote(people, slot, Some(remote.shown()));
        } else if !remotes.refused.contains(&avatar.id) {
            let used: Vec<usize> = remotes.by_id.values().map(|r| r.slot).collect();
            let Some(slot) = (0..person::REMOTE_SLOTS).find(|s| !used.contains(s)) else { continue };
            let chosen =
                CHARACTER_PEOPLE.get((westplay_shared::person_in(avatar.person) & !AVATAR_FINDS_GROUND) as usize).copied().unwrap_or(CHARACTER_PEOPLE[CHARACTER_PERSON]);
            let outfit = westplay_shared::outfit_in(avatar.person);
            let placement = Placement::at(target, avatar.yaw / TAU);
            // SAFETY: on the game's main thread, `people` as `locate` found it.
            match unsafe { person::show_remote(people, &placement, &[chosen, CHARACTER_GAME_PERSON], outfit) } {
                Ok(walker) => {
                    let standing = person::standing_of(chosen);
                    let names: Vec<&str> = standing.iter().map(String::as_str).collect();
                    // SAFETY: as above.
                    let stander = unsafe { person::show_remote(people, &placement, &names, outfit) }.ok();
                    // Running, WestPlay's own people alone: the game has none.
                    let runner = person::gaits(chosen).1.and(chosen.strip_suffix("_walk")).and_then(|prefix| {
                        // SAFETY: as above.
                        unsafe { person::show_remote(people, &placement, &[&format!("{prefix}_run")], outfit) }.ok()
                    });
                    log!(
                        "multiplayer: a player's person shown ({chosen}, {}, {}, slot {slot}) at {:?}",
                        if stander.is_some() { "standing too" } else { "no standing one: walking only" },
                        if runner.is_some() { "running too" } else { "no running one" },
                        target.map(|v| (v * 10.0).round() / 10.0)
                    );
                    let mut remote =
                        Remote { walker, stander, runner, acts: Acts::default(), low: Crouching::default(), jump: Jump::default(), crank: AtTheCrank::default(), phone: PhoneInHand::default(), carry: Carrying::default(), chair: None, habits: Default::default(), meal: Default::default(), name: chosen, walking: false, running: false, slot, at: target, yaw: avatar.yaw, speed: 0.0, ground: None, eyes: person::eye_height(chosen), person: avatar.person };
                    person::draw_remote(people, slot, Some(remote.shown()));
                    remotes.by_id.insert(avatar.id, remote);
                }
                Err(why) => {
                    log!("multiplayer: no person for a player: {why}");
                    remotes.refused.insert(avatar.id);
                }
            }
        }
    }
    crate::name_tags::set(tags);
    // On foot alone: in the cab the picture's depth has no cab in it, and they would be drawn over the dashboard.
    if state.walking.is_none() {
        hoses.clear();
        things.clear();
        held.clear();
    }
    crate::hose_draw::set_things(1, things);
    crate::held_draw::set(1, held);
    crate::hose_draw::set_others(hoses);
}

/// When the plugin is unloaded: every other player's person let go.
pub(super) fn shutdown(state: &mut State) {
    let mut guard = REMOTES.lock().unwrap_or_else(|e| e.into_inner());
    let Some(remotes) = guard.take() else { return };
    let Some(people) = state.game.as_ref().and_then(|game| game.as_ref()).and_then(|game| game.people.as_ref())
    else {
        return;
    };
    for remote in remotes.by_id.into_values() {
        // SAFETY: on the game's main thread (the plugin unloading), both as `show_remote` made them.
        unsafe { remote.let_go(people) };
    }
}

/// How far apart two places are (metres).
fn apart(a: [f64; 3], b: [f64; 3]) -> f64 {
    let (dx, dy, dz) = (a[0] - b[0], a[1] - b[1], a[2] - b[2]);
    (dx * dx + dy * dy + dz * dz).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    /// A gesture seen from beginning to end, as `(role, clock)` each frame: `said` and `walking` by the frame.
    fn seen(said: impl Fn(usize) -> Option<usize>, walking: impl Fn(usize) -> bool, frames: usize) -> Vec<Option<(usize, f32)>> {
        let (_, cycle, go) = person::gestures_of("wb_walk").unwrap();
        let mut now: Option<Acting> = None;
        (0..frames)
            .map(|frame| {
                let phase = frame as f32 * DT / cycle;
                now = match now {
                    None => said(frame).and_then(|which| Acting::begun(which, walking(frame), phase, cycle)),
                    Some(acting) => acting.after(DT, said(frame), walking(frame), phase, (cycle, go), true),
                };
                now.map(|acting| acting.plays())
            })
            .collect()
    }

    #[test]
    fn a_friends_gesture_is_raised_kept_and_lowered() {
        // Hands on the head, kept, for three seconds.
        let frames = seen(|f| (f < 180).then_some(6), |_| false, 400);
        assert_eq!(frames[0].map(|f| f.0), Some(MOVES));
        assert_eq!(frames[170].map(|f| f.0), Some(MOVES));
        assert_eq!(frames[190].map(|f| f.0), Some(WAYS), "on its way down");
        assert_eq!(frames[399], None, "standing again");
        // Each one goes forward by the frame's time, no jumps.
        for pair in frames.windows(2) {
            if let [Some((a, from)), Some((b, to))] = pair && a == b {
                assert!((0.0..=DT + 1e-3).contains(&(to - from)), "{from} -> {to}");
            }
        }
    }

    #[test]
    fn a_friend_sits_down_and_gets_up() {
        let (_, cycle, go) = person::gestures_of("wt_walk").unwrap();
        let sitting = Gesture::SITTING;
        let mut now = Acting::begun(sitting, false, 0.0, cycle);
        let mut sat = Vec::new();
        for frame in 0..400 {
            sat.push(now.and_then(|now| if let Acting::Still(now) = now { now.sat() } else { None }));
            now = now.and_then(|acting| acting.after(DT, (frame < 240).then_some(sitting), false, 0.0, (cycle, go), true));
        }
        assert_eq!((sat[0], sat[200], sat[399]), (Some(0.0), Some(1.0), None));
        assert!(sat[260].is_some_and(|down| down > 0.0), "still getting up");
        // Walking off, no chair goes along.
        assert_eq!(Acting::begun(sitting, true, 0.0, cycle), None);
        let up = Acting::begun(sitting, false, 0.0, cycle).unwrap();
        assert_eq!(up.after(DT, Some(sitting), true, 0.0, (cycle, go), true), None);
    }

    #[test]
    fn a_friend_crouches_walks_so_and_gets_up() {
        for name in ["wh_walk", "wc_walk", "wg_walk", "wx_walk", "wo_walk", "wt_walk", "wm_walk", "wb_walk"] {
            let own = person::profile(name).unwrap();
            for straight in [false, true] {
                let lows = Lows { crouch: own.crouch.unwrap(), walk: own.crouch_walk.unwrap(), straight };
                // On the knee for 2 s, walking for 2, still again for 2, and up.
                let (mut now, mut roles) = (None, Vec::new());
                for frame in 0..480 {
                    let moving = (120..240).contains(&frame);
                    now = lows.after(now, frame < 360, moving, 0.0, DT, 1.0);
                    let role = now.map(|low: Low| low.plays());
                    if let Some((role, clock)) = role {
                        assert!((0.0..=lows.lengths()[role] + 1e-3).contains(&clock), "{name}: {role} at {clock}");
                    }
                    if roles.last() != Some(&role.map(|r| r.0)) {
                        roles.push(role.map(|r| r.0));
                    }
                }
                assert_eq!(roles, [Some(0), Some(1), Some(2), Some(3), Some(0), None], "{name}");
                assert_eq!(lows.after(Some(Low::Walking { clock: 0.3 }), false, true, 0.0, DT, 1.0), None, "up on the move");
                // Pressed on the move: down on the knee first, or straight into it.
                let pressed = lows.after(None, true, true, 0.5, DT, 1.0).unwrap().plays().0;
                assert_eq!(pressed, if straight { 2 } else { 0 });
                // Let go halfway down: up from the same pose, soon standing.
                let up = lows.after(Some(Low::Knee { at: 0.2 }), false, false, 0.0, 0.0, 1.0);
                assert_eq!(up, Some(Low::Knee { at: lows.crouch.length - 0.2 }));
            }
        }
    }

    #[test]
    fn a_friend_runs_at_running_pace_and_walks_at_walking() {
        // The capsule's paces, measured: walking 2.15 m/s at the most, running 3.78.
        assert!(!runs(2.15, false) && !runs(2.15, true));
        assert!(runs(3.78, false) && runs(3.78, true));
        // Between the two they stay as they were: no flicker.
        assert!(runs(2.7, true) && !runs(2.7, false));
        for name in ["wh_walk", "wc_walk", "wg_walk", "wx_walk", "wo_walk", "wt_walk", "wm_walk", "wb_walk"] {
            assert!(person::gaits(name).1.is_some(), "{name} runs");
        }
    }

    #[test]
    fn a_friend_walks_with_it_and_stops_with_it() {
        let frames = seen(|_| Some(6), |f| f < 200, 300);
        assert_eq!(frames[1].map(|f| f.0), Some(TIES), "raised walking");
        assert_eq!(frames[150].map(|f| f.0), Some(WITH));
        assert_eq!(frames[250].map(|f| f.0), Some(MOVES), "stopped, still at it");
        // The wall is not walked with, and every place is within its animation.
        assert_eq!(seen(|_| Some(7), |_| true, 10), vec![None; 10]);
        for which in 0..Gesture::ALL {
            for (role, clock) in seen(|f| (f < 150).then_some(which), |f| (50..100).contains(&f), 260).into_iter().flatten() {
                assert!((-0.2..ACT_LENGTHS[role]).contains(&clock), "{which}: {role} {clock}");
            }
        }
    }
}
