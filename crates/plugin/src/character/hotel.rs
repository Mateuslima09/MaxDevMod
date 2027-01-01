//! The hotel, behind its switch still ([`Probe::Hotel`], off by default; owner 2026-12-31: "you rent the night at the desk,
//! go down the corridor, open your room's door, and there's a bed, a desk, a bathroom"). On foot at a hotel's door the
//! player marks it (`Keybind::Hotel`, Alt+H), as they do the convenience store; E there darkens the screen and puts them in
//! a hotel of the mod's own (`westplay_shared::hotel_room`), as `room` does the store: under the ground, the game's own body
//! of the player still at the door. The night is paid on the phone's page (`NOTE_HOTEL`), in the game's money.
//!
//! [`Probe::Hotel`]: crate::probes::Probe::Hotel

use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use westplay_shared::NOTE_HOTEL;
use westplay_shared::hotel_room::{
    BATH, BED, CHAIR, CLERK, COMPUTER, COMPUTER_SCREEN, DESK, ENTRY, HALF, HIGH, HINGE, LEAF, LOBBY_VIEW, MOVERS, NIGHT, OPENED, OPENS, OTHERS, ROOM, ROOM_DOOR, SHUT, STAYS,
    THINGS, TV, TV_SCREEN, WAY_OUT, WINDOW_VIEW,
};
use westplay_shared::shop_room::{STATIONS, station};
use windows::Win32::UI::Input::KeyboardAndMouse::VIRTUAL_KEY;

use super::body_sounds::Sound;
use super::freight::apart as far_apart;
use super::indoors::{Eye, Plan, Thing, apart, inside};
use super::shop::{TOILET_KEY, mark_key, read_places, tell, write_places};
use super::shop_stock::now;
use super::{PLACEMENT, Placement, State, Walking, notice, person, really_down, steps};
use crate::fuel_bubble::BubbleKind;
use crate::hints::Action;
use crate::log;

/// So far under the door (metres): below the map, the store's room, and the sun-shadow cascades of traffic above.
const UNDER: f64 = 400.0;
/// How near a wall or a thing the player comes (metres): the bathroom's doorway is a narrow one.
const BODY: f64 = 0.2;
const REACH: f64 = 0.95;
const NAMED: f64 = 2.6;
const HEARD: f64 = 4.5;
/// How high over its foot a balloon is drawn (`fuel_bubble`'s own).
const BALLOON: f64 = 2.08;
const LOADS: Duration = Duration::from_millis(4000);
const LONGEST: Duration = Duration::from_secs(2);
const SHOWER: Duration = Duration::from_secs(7);
const TOILET: Duration = Duration::from_secs(5);
const FLUSHES: Duration = Duration::from_millis(1_400);
const SLEEPS: Duration = Duration::from_secs(9);
/// The receptionist says something else after this long.
const SAYS: Duration = Duration::from_secs(9);
/// The door goes from shut to open in this long (seconds).
const SWINGS_FOR: f32 = 0.7;
const DAY: f32 = 0.6;
/// The eyes come to the computer's screen, and go back, in this long (seconds); past one's head, so far aside (metres).
const LEANS_FOR: f32 = 0.7;
const PASSES: f64 = 0.45;
/// The way round the chair goes along this (`z`), at this pace (m/s); sat down, or up, by then whatever the animation does.
const ROUND_CHAIR: f64 = -5.62;
const CHAIR_PACE: f64 = 1.2;
const SITS_BY: Duration = Duration::from_secs(6);
/// The heading at the desk: along `x`.
const AT_DESK: f32 = 1.5 * std::f32::consts::PI;
/// Lying on the bed watching the TV: centered on the right-side white pillow (`z = -3.00`, completely clear of the
/// green decorative center cushion at `z = -3.50`), hips at `x = 2.04` so head rests on the pillow (`x ≈ 1.53`) and
/// boots stay completely on top of the mattress (`x ≤ 3.01`), facing `+x` toward the TV.
const BED_BODY: [f64; 3] = [2.04, 0.585, -3.00];
/// Fallback body placement if `<prefix>_lie` animation is unavailable.
const BED_FEET_FALLBACK: [f64; 3] = [2.85, 0.66, -3.00];
const BED_EYES: [f64; 3] = [1.56, 1.09, -3.00];
const BED_PITCH_FALLBACK: f32 = 85.0f32.to_radians();
const BED_LOOK_PITCH: f32 = 0.08;

/// The player is held at the computer or its chair.
static AT_CHAIR: AtomicBool = AtomicBool::new(false);

/// Its keys are the computer's then (a V typed there isn't the camera's).
pub(super) fn held_at_chair() -> bool {
    AT_CHAIR.load(Ordering::Acquire)
}

/// E goes in within this of the marked place, its balloon seen from this far; a place marked this near another moves it, and
/// one this near a rented one is the same hotel (metres).
const DOORSTEP: f64 = 3.0;
const SEEN: f64 = 80.0;
const MARKED: f64 = 60.0;
const SAME: f64 = 12.0;
const USE_KEY: (u16, u32) = (b'E' as u16, 0x12);

static MARK: AtomicBool = AtomicBool::new(false);

/// The key that marks was pressed.
pub(super) fn mark() {
    MARK.store(true, Ordering::Release);
}

/// The hotels the player marked, the rooms rented (the hotel's door, the game's minute it's theirs till), and when the app
/// was last told.
struct Kept {
    places: Vec<[f64; 3]>,
    rented: Vec<([f64; 3], u32)>,
    told: Option<Instant>,
}

static KEPT: Mutex<Option<Kept>> = Mutex::new(None);

fn file(name: &str) -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("WestPlay").join(name))
}

fn text(name: &str) -> String {
    file(name).and_then(|file| std::fs::read_to_string(file).ok()).unwrap_or_default()
}

fn save(name: &str, text: String) {
    let Some(file) = file(name) else { return };
    let new = file.with_extension("novo");
    if let Err(e) = std::fs::write(&new, text).and_then(|()| std::fs::rename(&new, &file)) {
        log!("hotel: {name} not kept: {e}");
    }
}

fn with<R>(doing: impl FnOnce(&mut Kept) -> R) -> R {
    let mut kept = KEPT.lock().unwrap_or_else(|e| e.into_inner());
    doing(kept.get_or_insert_with(|| Kept { places: read_places(&text("hoteis.txt")), rented: read_rented(&text("diarias.txt")), told: None }))
}

fn read_rented(text: &str) -> Vec<([f64; 3], u32)> {
    let one = |line: &str| {
        let until = line.split_whitespace().nth(3)?.parse().ok()?;
        Some((*read_places(line).first()?, until))
    };
    text.lines().filter_map(one).collect()
}

fn write_rented(rented: &[([f64; 3], u32)]) -> String {
    rented.iter().map(|([x, y, z], until)| format!("{x:.2} {y:.2} {z:.2} {until}\n")).collect()
}

/// How long (the game's minutes) a room rented till `until` is theirs still; none with the clock gone back (another
/// profile's).
fn left(until: u32, now: u32) -> Option<u32> {
    until.checked_sub(now).filter(|left| (1..=STAYS).contains(left))
}

/// How long the room at `door` is the player's still.
fn rented(door: [f64; 3]) -> Option<u32> {
    let now = now();
    with(|kept| kept.rented.iter().filter(|(at, _)| far_apart(*at, door) < SAME).filter_map(|(_, until)| left(*until, now)).max())
}

fn rent(door: [f64; 3]) {
    let now = now();
    with(|kept| {
        kept.rented.retain(|(at, until)| far_apart(*at, door) >= SAME && left(*until, now).is_some());
        kept.rented.push((door, now + STAYS));
        kept.told = None;
        save("diarias.txt", write_rented(&kept.rented));
    });
    log!("hotel: a night rented, till the game's minute {}", now + STAYS);
}

/// Tells the app till when the last room rented is theirs.
fn say_until(bridge: &westplay_shared::Bridge) {
    with(|kept| {
        if kept.told.is_some_and(|told| told.elapsed() < Duration::from_secs(2)) {
            return;
        }
        let now = now();
        let until = kept.rented.iter().filter(|(_, until)| left(*until, now).is_some()).map(|(_, until)| *until).max();
        bridge.plugin.hotel_until.store(until.unwrap_or(0), Ordering::Release);
        kept.told = Some(Instant::now());
    });
}

fn nearest(places: &[[f64; 3]], from: [f64; 3], within: f64) -> Option<[f64; 3]> {
    let near = places.iter().copied().filter(|p| far_apart(*p, from) < within);
    near.min_by(|a, b| far_apart(*a, from).total_cmp(&far_apart(*b, from)))
}

/// Marked at `feet`: put there (moving the one near), or, standing at it, taken away. Whether there's one there now.
fn toggle_at(places: &mut Vec<[f64; 3]>, feet: [f64; 3]) -> bool {
    let on_it = nearest(places, feet, DOORSTEP).is_some();
    places.retain(|p| far_apart(*p, feet) >= if on_it { DOORSTEP } else { MARKED });
    if !on_it {
        places.push(feet);
    }
    !on_it
}

/// The marked hotel by the player.
pub(super) struct Hotel {
    place: [f64; 3],
    /// Its page to pay on the screen.
    open: bool,
    offered: bool,
    was_use: AtomicBool,
    was_toilet: AtomicBool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Going {
    In(Instant),
    There,
    /// In the bathroom: a shower, or only the toilet.
    Bath(Instant, bool),
    Sleep(Instant),
    /// Lying on the bed without sleeping (watching the TV / resting).
    Bed,
    /// Walking to the computer's chair, sitting down on it, at the computer, getting up, and stepping away from the chair.
    ToChair,
    Sitting(Instant),
    Computer,
    Rising(Instant),
    FromChair,
    Out(Instant),
}

/// What E does where the player is.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Spot {
    Out,
    Desk,
    Door,
    /// One of [`OTHERS`].
    Other(usize),
    Bed,
    Bath,
    Computer,
    Tv,
}

pub(super) struct Near {
    spot: Spot,
    pub world: [f64; 3],
    pub reach: bool,
    pub far: f32,
}

/// The player in the hotel.
pub(super) struct Stay {
    /// The middle of its floor in the world, and the door they came in by.
    origin: [f64; 3],
    place: [f64; 3],
    at: [f64; 2],
    look: f32,
    came: f32,
    going: Going,
    parts: [Option<person::Person>; MOVERS.len()],
    /// What's seen from the reception and from the room's window, two halves each; and which they are now.
    views: [Option<person::Person>; 4],
    seen_now: Option<bool>,
    clerk: Option<person::Person>,
    no_clerk: bool,
    clock: f32,
    says: (&'static str, Instant),
    /// The room's door: whether it's to be open, and how far it is (0 to 1).
    opens: bool,
    opened: f32,
    /// How long the room is theirs still, as last looked up.
    left: Option<u32>,
    looked: Instant,
    eye: Eye,
    seen: bool,
    flushed: bool,
    /// How far the eyes have come to the computer's screen (0 to 1).
    leans: f32,
    /// What's left of the way to or from the chair, its next corner last; and where their feet are sitting on it.
    path: Vec<[f64; 2]>,
    sits: [f64; 2],
    /// Whether the room's computer/TV is powered on (turned off when sleeping; back on when using computer or TV).
    pc_on: bool,
    /// Whether the room's screen and sound are transferred from the computer to the wall TV.
    tv_on: bool,
}

fn said(hello: bool, language: &str) -> &'static str {
    let lines: [&'static str; 3] = match (hello, language) {
        (true, "pt") => ["Boa noite! Tem quarto livre.", "Olá! Bem-vindo ao hotel.", "Oi! Veio descansar?"],
        (false, "pt") => ["Seu quarto é o 101, no corredor.", "Bom descanso!", "O banho é quentinho!"],
        (true, "es") => ["¡Buenas noches! Hay habitación.", "¡Hola! Bienvenido al hotel.", "¿Viene a descansar?"],
        (false, "es") => ["Su habitación es la 101, al fondo.", "¡Que descanse!", "¡La ducha está calentita!"],
        (true, _) => ["Good evening! We have a room.", "Hello! Welcome to the hotel.", "Here to rest?"],
        (false, _) => ["Your room is 101, down the corridor.", "Sleep well!", "The shower is nice and hot!"],
    };
    let chance = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.subsec_micros());
    lines[chance as usize / 7 % lines.len()]
}

/// What's in the way, the room's door as it is.
fn things(open: bool) -> [Thing; THINGS.len() + 1] {
    std::array::from_fn(|i| THINGS.get(i).copied().unwrap_or(if open { OPENED } else { SHUT }))
}

fn plan(things: &[Thing]) -> Plan<'_> {
    Plan { half: HALF, high: HIGH, body: BODY, things }
}

/// Which part of it `at` is in: the reception, the corridor, the room, its bathroom.
fn part(at: [f64; 2]) -> u8 {
    match at {
        [_, z] if z > 1.5 => 0,
        [x, _] if x < 0.875 => 1,
        [x, z] if x < 3.05 && z < -5.2 => 3,
        _ => 2,
    }
}

/// Everything E does something at: where one stands for it, its balloon, the part it's done from, from how far it's named.
fn spots() -> impl Iterator<Item = (Spot, [f64; 2], [f64; 3], u8, f64)> {
    let [corridor, room] = ROOM_DOOR.0;
    [
        (Spot::Out, WAY_OUT.0, WAY_OUT.1, 0, NAMED),
        (Spot::Desk, DESK.0, DESK.1, 0, HEARD),
        (Spot::Door, corridor, ROOM_DOOR.1, 1, NAMED),
        (Spot::Door, room, ROOM_DOOR.1, 2, 0.0),
        (Spot::Bed, BED.0, BED.1, 2, NAMED),
        (Spot::Bath, BATH.0, BATH.1, 3, NAMED),
        (Spot::Computer, COMPUTER.0, COMPUTER.1, 2, NAMED),
        (Spot::Tv, TV.0, TV.1, 2, NAMED),
    ]
    .into_iter()
    .chain(OTHERS.into_iter().enumerate().map(|(i, (_, stands, shown))| (Spot::Other(i), stands, shown, 1, 0.0)))
}

/// What E does at `at`, looking `yaw`: the nearest of what's in reach, what's looked at before what's behind.
fn within(at: [f64; 2], yaw: f32) -> Option<(Spot, [f64; 3], f64)> {
    let (sin, cos) = f64::from(yaw).sin_cos();
    spots()
        .filter_map(|(spot, stands, thing, from, _)| {
            let far = apart(at, stands);
            let to = [thing[0] - at[0], thing[2] - at[1]];
            let facing = (-sin * to[0] - cos * to[1]) / to[0].hypot(to[1]).max(0.01);
            (part(at) == from && far < REACH && facing > 0.1).then_some((spot, thing, far, far + 1.2 * (1.0 - facing)))
        })
        .min_by(|a, b| a.3.total_cmp(&b.3))
        .map(|(spot, thing, far, _)| (spot, thing, far))
}

/// So many of the game's minutes, as they're said.
fn long(minutes: u32) -> String {
    if minutes >= 60 { format!("{} h", minutes / 60) } else { format!("{minutes} min") }
}

impl Stay {
    /// Coming in by a door the player stands at (`feet`), looking `yaw`: the screen darkens.
    fn enter(feet: [f64; 3], yaw: f32, place: [f64; 3]) -> Self {
        crate::fade::start();
        log!("hotel: going in at {feet:.1?}");
        let left = rented(place);
        Self {
            origin: [feet[0] - ENTRY[0], feet[1] - UNDER, feet[2] - ENTRY[1]],
            place,
            at: ENTRY,
            look: 0.0,
            came: yaw,
            going: Going::In(Instant::now()),
            parts: [const { None }; MOVERS.len()],
            views: [const { None }; 4],
            seen_now: None,
            clerk: None,
            no_clerk: false,
            clock: 0.0,
            says: (said(left.is_none(), notice::language()), Instant::now()),
            opens: false,
            opened: 0.0,
            left,
            looked: Instant::now(),
            eye: Eye::new(),
            seen: false,
            flushed: false,
            leans: 0.0,
            path: Vec::new(),
            sits: CHAIR,
            pc_on: true,
            tv_on: false,
        }
    }

    /// The player shown in it (not still at the door, the screen darkening).
    pub(super) fn there(&self) -> bool {
        !matches!(self.going, Going::In(_))
    }

    /// To the computer (owner 2026-12-31: "he sits on the chair and then uses the computer"): walking round to its chair and
    /// sitting as on the beach chair, which stands `stands` (right, back) from the feet; one who can't sit, at it at once.
    fn go_to_computer(&mut self, stands: Option<[f32; 2]>) {
        super::HELD_STILL.store(true, Ordering::Release);
        AT_CHAIR.store(true, Ordering::Release);
        crate::bridge::put_phone_away("at the hotel's computer");
        self.path.clear();
        let Some([right, back]) = stands.map(|stands| stands.map(f64::from)) else {
            self.use_computer();
            return;
        };
        self.sits = [CHAIR[0] + back, CHAIR[1] - right];
        self.path = vec![self.sits, [self.sits[0], ROUND_CHAIR]];
        if self.at[1] < ROUND_CHAIR {
            self.path.push([self.at[0], ROUND_CHAIR]);
        }
        self.going = Going::ToChair;
    }

    fn use_computer(&mut self) {
        self.going = Going::Computer;
        crate::till_screen::set_using(true);
        log!("hotel: at the computer");
    }

    /// E again: up from the chair, wherever they'd got to.
    fn leave_computer(&mut self) {
        match self.going {
            Going::ToChair => {
                self.path = vec![COMPUTER.0, [self.at[0], ROUND_CHAIR]];
                self.going = Going::FromChair;
            }
            Going::Sitting(_) | Going::Computer => {
                crate::till_screen::set_using(false);
                super::GESTURE_ASKED.store(-1, Ordering::Release);
                super::GESTURE_STOP.store(true, Ordering::Release);
                self.going = Going::Rising(Instant::now());
                log!("hotel: left the computer");
            }
            _ => {}
        }
    }

    /// Between walking to the chair and having stepped away from it.
    pub(super) fn at_chair(&self) -> bool {
        matches!(self.going, Going::ToChair | Going::Sitting(_) | Going::Computer | Going::Rising(_) | Going::FromChair)
    }

    /// Lying on the bed (awake, watching TV).
    pub(super) fn lying(&self) -> bool {
        self.going == Going::Bed
    }

    /// The reclined body's placement on the mattress while lying on the bed.
    pub(super) fn lying_body(&self) -> Option<Placement> {
        (self.going == Going::Bed).then(|| {
            if super::person::has_lying() {
                Placement::at(self.world(BED_BODY), AT_DESK)
            } else {
                Placement {
                    rotation: super::look_rotation(AT_DESK, BED_PITCH_FALLBACK),
                    ..Placement::at(self.world(BED_FEET_FALLBACK), 0.0)
                }
            }
        })
    }

    /// First-person camera eye position on the pillows while lying on the bed.
    pub(super) fn lying_eyes(&self) -> Option<[f64; 3]> {
        (self.going == Going::Bed).then(|| self.world(BED_EYES))
    }

    fn lie_down(&mut self) {
        self.going = Going::Bed;
        super::HELD_STILL.store(true, Ordering::Release);
        super::person::set_lying(true);
        log!("hotel: lying on the bed (anim={})", super::person::has_lying());
    }

    fn get_up(&mut self) {
        if self.going == Going::Bed {
            self.going = Going::There;
            super::HELD_STILL.store(false, Ordering::Release);
            super::person::set_lying(false);
            log!("hotel: got up from the bed");
        }
    }

    /// The heading the body turns to by the chair, there.
    pub(super) fn faces(&self) -> Option<f32> {
        matches!(self.going, Going::Sitting(_) | Going::Computer | Going::Rising(_)).then_some(AT_DESK)
    }

    /// The chair's part of a frame, the body turned to `yaw`: sat down once it faces the desk, up again, and away.
    fn chair_frame(&mut self, yaw: f32) {
        use std::f32::consts::{PI, TAU};
        match self.going {
            Going::ToChair if self.path.is_empty() => self.going = Going::Sitting(Instant::now()),
            Going::Sitting(since) => {
                let asked = super::GESTURE_ASKED.load(Ordering::Acquire) >= 0 || super::GESTURE_BUSY.load(Ordering::Acquire);
                let off = (AT_DESK - yaw + PI).rem_euclid(TAU) - PI;
                if !asked && off.abs() < 0.03 {
                    super::GESTURE_STOP.store(false, Ordering::Release);
                    super::GESTURE_ASKED.store(super::animation::Gesture::SITTING as i32, Ordering::Release);
                }
                if super::SEATED.load(Ordering::Acquire) || since.elapsed() > SITS_BY {
                    self.use_computer();
                }
            }
            Going::Rising(since) => {
                let up = !super::GESTURE_BUSY.load(Ordering::Acquire) && self.leans <= 0.0;
                if up || since.elapsed() > SITS_BY {
                    super::GESTURE_STOP.store(false, Ordering::Release);
                    // (One who never went to the chair is by it already.)
                    let there = apart(self.at, self.sits) < 0.05;
                    self.path = if there { vec![COMPUTER.0, [self.sits[0], ROUND_CHAIR]] } else { Vec::new() };
                    self.going = Going::FromChair;
                }
            }
            Going::FromChair if self.path.is_empty() => {
                self.going = Going::There;
                AT_CHAIR.store(false, Ordering::Release);
                super::HELD_STILL.store(false, Ordering::Release);
            }
            _ => {}
        }
    }

    /// The camera on its way to the computer's screen, or before it: from where it would be (`at`, looking `yaw` and `pitch`).
    pub(super) fn at_screen(&self, at: [f64; 3], yaw: f32, pitch: f32) -> Option<([f64; 3], f32, f32)> {
        use std::f32::consts::{FRAC_PI_2, PI, TAU};
        if self.leans <= 0.0 {
            return None;
        }
        let share = self.leans * self.leans * (3.0 - 2.0 * self.leans);
        let [x, y, z, .., high] = COMPUTER_SCREEN;
        let eyes = self.world([x - crate::till_screen::before(high), y, z]);
        let mut now = super::indoors::along(at, eyes, f64::from(share));
        now[2] += PASSES * (std::f64::consts::PI * f64::from(share)).sin();
        // It faces `-x`: looked at along `x`.
        let turn = (-FRAC_PI_2 - yaw + PI).rem_euclid(TAU) - PI;
        Some((now, (yaw + turn * share).rem_euclid(TAU), pitch * (1.0 - share)))
    }

    /// For the app: whether they're in the room with the computer/TV, and their ears from whichever screen is active.
    fn tell_computer(&self, bridge: &westplay_shared::Bridge) {
        let sleeping = matches!(self.going, Going::Sleep(_));
        let here = self.there() && part(self.at) >= 2 && self.pc_on && !sleeping;
        let on_tv = self.tv_on && !self.at_chair();
        let screen = if on_tv { TV_SCREEN } else { COMPUTER_SCREEN };
        crate::till_screen::set_computer(here.then_some((self.origin, screen)));
        let [x, y, z, ..] = screen;
        let share = if on_tv { 0.0 } else { f64::from(self.leans) };
        let (ear_x, ear_y, ear_z) = if self.going == Going::Bed {
            (BED_EYES[0], BED_EYES[1], BED_EYES[2])
        } else {
            (self.at[0], 1.65, self.at[1])
        };
        let ears = [ear_z - z, (ear_y - y) * (1.0 - share), (x - ear_x) * (1.0 - share) + 0.45 * share];
        let faces = (self.look / std::f32::consts::TAU + 0.25) * (1.0 - share as f32);
        let faces = (faces + 0.5).rem_euclid(1.0) - 0.5;
        let mut told = [ears[0] * (1.0 - share), ears[1], ears[2]];
        if on_tv {
            // Keep full 3D direction from the TV while bringing far room distances in so the TV stays loud across the bedroom.
            let far = (told[0] * told[0] + told[1] * told[1] + told[2] * told[2]).sqrt();
            if far > 0.35 {
                let kept = 0.35 + (far - 0.35) * 0.22;
                let scale = kept / far;
                told = told.map(|v| v * scale);
            }
        }
        let told = told.map(|v| v as f32);
        for (slot, value) in bridge.plugin.computer_ears.iter().zip([told[0], told[1], told[2], faces]) {
            slot.store(value.to_bits(), Ordering::Relaxed);
        }
        // `2` signals the host that the player is currently sleeping in the hotel so active media pauses immediately.
        bridge.plugin.computer.store(if sleeping { 2 } else { u32::from(here) }, Ordering::Release);
    }

    fn leave(&mut self) {
        if self.going == Going::There {
            crate::fade::start();
            self.going = Going::Out(Instant::now());
        }
    }

    /// The door is out of the way.
    fn is_open(&self) -> bool {
        self.opened > 0.5
    }

    /// E at the room's door: opened with its key (from inside always), or shut, unless they're in it.
    fn turn_door(&mut self) {
        let mine = self.left.is_some() || part(self.at) != 1;
        if self.opens {
            if !inside(self.at, SHUT.0, BODY) {
                self.opens = false;
                steps::body(Sound::Door, 0.6);
            }
        } else if mine {
            self.opens = true;
            steps::body(Sound::Door, 0.6);
        } else {
            steps::body(Sound::Locked, 0.6);
        }
    }

    pub(super) fn walk(&mut self, way: Option<[f64; 2]>, look: f32, speed: f32, dt: f32) {
        self.look = look;
        self.clock += dt;
        let leans = if self.going == Going::Computer { 1.0 } else { 0.0 };
        self.leans += (leans - self.leans).clamp(-dt / LEANS_FOR, dt / LEANS_FOR);
        let was = self.is_open();
        let to = if self.opens { 1.0 } else { 0.0 };
        self.opened += (to - self.opened).clamp(-dt / SWINGS_FOR, dt / SWINGS_FOR);
        if self.is_open() != was {
            self.out_of_the_leaf();
        }
        if matches!(self.going, Going::ToChair | Going::FromChair)
            && let Some(&to) = self.path.last()
        {
            let (far, step) = (apart(self.at, to), CHAIR_PACE * f64::from(dt));
            if far <= step {
                self.at = to;
                self.path.pop();
            } else {
                self.at = std::array::from_fn(|i| self.at[i] + (to[i] - self.at[i]) / far * step);
            }
        }
        if self.going == Going::There
            && let Some(way) = way
        {
            self.at = plan(&things(self.is_open())).through(self.at, way.map(|w| w * f64::from(speed * dt)));
        }
    }

    /// The leaf came where they stand: beside it.
    fn out_of_the_leaf(&mut self) {
        let (leaf, ..) = if self.is_open() { OPENED } else { SHUT };
        if inside(self.at, leaf, BODY) {
            if self.is_open() {
                self.at[1] = leaf[1] - BODY - 0.001;
            } else {
                self.at[0] = if part(self.at) == 1 { leaf[0] - BODY - 0.001 } else { leaf[2] + BODY + 0.001 };
            }
        }
    }

    fn world(&self, own: [f64; 3]) -> [f64; 3] {
        std::array::from_fn(|i| self.origin[i] + own[i])
    }

    pub(super) fn feet(&self) -> [f64; 3] {
        if self.going == Going::Bed {
            self.world([2.15, 0.55, -3.00])
        } else {
            self.world([self.at[0], 0.0, self.at[1]])
        }
    }

    pub(super) fn camera(&mut self, chest: [f64; 3], to: [f64; 3], dt: f32) -> [f64; 3] {
        let own = |p: [f64; 3]| -> [f64; 3] { std::array::from_fn(|i| p[i] - self.origin[i]) };
        let (chest, to) = (own(chest), own(to));
        let things = things(self.is_open());
        let at = self.eye.behind(&plan(&things), self.look, chest, to, dt);
        self.world(at)
    }

    /// What's by the player: what E does there, or what's named from farther.
    pub(super) fn near(&self) -> Option<Near> {
        if self.going != Going::There {
            return None;
        }
        let balloon = |[x, y, z]: [f64; 3]| self.world([x, y + 0.25 - BALLOON, z]);
        if let Some((spot, thing, far)) = within(self.at, self.look) {
            return Some(Near { spot, world: balloon(thing), reach: true, far: far as f32 });
        }
        spots()
            .map(|(spot, stands, shown, from, named)| (spot, shown, apart(self.at, stands), from, named))
            .filter(|(_, _, far, from, named)| far < named && part(self.at) == *from)
            .min_by(|a, b| a.2.total_cmp(&b.2))
            .map(|(spot, shown, far, ..)| Near { spot, world: balloon(shown), reach: false, far: far as f32 })
    }

    /// The balloon of what's `near`: its kind and its words (a door's: its number, then a line).
    pub(super) fn words(&self, near: &Near, language: &str) -> (BubbleKind, String) {
        let say = |[pt, es, en]: [&str; 3]| match language { "pt" => pt, "es" => es, _ => en }.to_owned();
        match near.spot {
            Spot::Out => (BubbleKind::ShopDoor, String::new()),
            Spot::Desk if self.left.is_none() && near.reach => {
                let sign = if crate::log::game_is_ats() { "$" } else { "€" };
                (BubbleKind::HotelDesk, format!("{} · {sign} {NIGHT}", say(["1 diária", "1 noche", "1 night"])))
            }
            Spot::Desk => (BubbleKind::HotelClerk, self.says.0.to_owned()),
            Spot::Door if self.opens => (BubbleKind::HotelShut, format!("{ROOM}\n{}", say(["Seu quarto", "Su habitación", "Your room"]))),
            Spot::Door => match self.left {
                Some(left) => {
                    let line = say(["Seu por mais", "Suya por", "Yours for"]);
                    (BubbleKind::HotelOpen, format!("{ROOM}\n{line} {}", long(left)))
                }
                None if part(self.at) != 1 => {
                    (BubbleKind::HotelOpen, format!("{ROOM}\n{}", say(["A diária acabou", "La noche terminó", "Your stay is over"])))
                }
                None => (BubbleKind::HotelLocked, format!("{ROOM}\n{}", say(["Alugue na recepção", "Alquile en recepción", "Rent it at the desk"]))),
            },
            Spot::Other(i) => (BubbleKind::HotelLocked, format!("{}\n{}", OTHERS[i].0, say(["Ocupado", "Ocupada", "Taken"]))),
            Spot::Bed => (BubbleKind::HotelBed, say(["Descansar até recuperar o sono", "Descansar hasta recuperar el sueño", "Rest till you're not sleepy"])),
            Spot::Bath => (BubbleKind::ShopBath, String::new()),
            Spot::Computer if !self.pc_on => (BubbleKind::HotelComputer, say(["Ligar o computador", "Encender el ordenador", "Turn on the computer"])),
            Spot::Computer => (BubbleKind::HotelComputer, say(["A mesma tela do caminhão", "La misma pantalla del camión", "The same screen as the truck's"])),
            Spot::Tv if self.pc_on && self.tv_on => (BubbleKind::HotelTvOn, say(["Voltar imagem e som pro computador", "Volver imagen y sonido al ordenador", "Return picture and sound to computer"])),
            Spot::Tv => (BubbleKind::HotelTv, say(["Espelhar tela e som do computador", "Duplicar pantalla y sonido del ordenador", "Mirror computer screen and sound"])),
        }
    }

    /// Its models kept there, every frame (the game draws none it hasn't updated), or let go. Whether its walls are as asked.
    ///
    /// # Safety
    /// On the game's main thread.
    pub(super) unsafe fn show(&mut self, people: &person::Game, shown: bool) -> bool {
        let at = Placement::at(self.origin, 0.0);
        let leaf = Placement::at(self.world([HINGE[0], 0.0, HINGE[1]]), -self.swung() / 360.0);
        let mut walls = true;
        for (i, part) in self.parts.iter_mut().enumerate() {
            let at = if i == LEAF { &leaf } else { &at };
            // SAFETY: this function's contract; the part as this made it.
            let done = unsafe { person::hotel_at(people, i, part, shown.then_some(at)) };
            walls &= done || i > 0;
        }
        let day = crate::bridge::get().is_none_or(|bridge| crate::brake_smoke::daylight_now(bridge) >= DAY);
        let same = self.seen_now.replace(day).is_none_or(|was| was == day);
        let lobby = Placement::at(self.world(LOBBY_VIEW), 0.0);
        let window = Placement::at(self.world(WINDOW_VIEW), 0.5);
        let first = station(self.place);
        for (i, part) in self.views.iter_mut().enumerate() {
            // (The room's window looks onto another place than the reception's.)
            let which = (first + i / 2) % STATIONS * 4 + if day { 0 } else { 2 } + i % 2;
            let at = if i < 2 { &lobby } else { &window };
            // SAFETY: as above; let go before it's another.
            unsafe {
                if !same {
                    person::outside_at(people, i, which, part, None);
                }
                person::outside_at(people, i, which, part, shown.then_some(at));
            }
        }
        let dt = std::mem::take(&mut self.clock).min(0.1);
        // Looking along `z`, to who comes in.
        let at = Placement::at(self.world([CLERK[0], 0.0, CLERK[1]]), 0.5);
        // SAFETY: as above, the clerk as this made them.
        unsafe {
            match &mut self.clerk {
                Some(clerk) if shown => person::place_clerk(people, clerk, &at, dt),
                None if shown && walls && !self.no_clerk => match person::show_clerk(people, &at, &["wm_idle", "wp_clk1_idle", "work_idle"]) {
                    Ok(clerk) => self.clerk = Some(clerk),
                    Err(why) => {
                        log!("hotel: no receptionist: {why}");
                        self.no_clerk = true;
                    }
                },
                _ => {}
            }
            if !shown && let Some(clerk) = self.clerk.take() {
                person::hide_clerk(people, clerk);
            }
        }
        walls
    }

    /// How far the leaf has turned (degrees): slower as it begins and as it ends.
    fn swung(&self) -> f32 {
        OPENS * self.opened * self.opened * (3.0 - 2.0 * self.opened)
    }

    fn all_read(&mut self, people: &person::Game) -> bool {
        self.parts.iter_mut().chain(&mut self.views).flatten().all(|part| person::ready(people, part))
    }
}

/// Once a frame while the player's in it: what's behind the black screen changed. Whether it couldn't be made.
///
/// # Safety
/// On the game's main thread, `walking` as `start` made it.
unsafe fn staying(walking: &mut Walking, people: Option<&person::Game>) -> bool {
    let Some(stay) = walking.stay.as_mut() else { return false };
    crate::held_draw::set_indoors(true);
    crate::rain::indoors(true);
    let due = |since: Instant| crate::fade::covered() || since.elapsed() > LONGEST;
    // SAFETY: this function's contract.
    let made = people.is_some_and(|people| unsafe { stay.show(people, true) });
    let read = made && people.is_some_and(|people| stay.all_read(people));
    if read && !std::mem::replace(&mut stay.seen, true) {
        log!("hotel: its models read");
    }
    if stay.looked.elapsed() > Duration::from_secs(1) {
        (stay.left, stay.looked) = (rented(stay.place), Instant::now());
    }
    if let Some(bridge) = crate::bridge::get() {
        stay.tell_computer(bridge);
    }
    let language = notice::language();
    match stay.going {
        Going::In(since) if due(since) => {
            if made && !read && since.elapsed() < LOADS {
                crate::fade::stay_dark();
                return false;
            }
            if !made {
                if let Some(people) = people {
                    // SAFETY: as above.
                    unsafe { stay.show(people, false) };
                }
                walking.stay = None;
                ended();
                log!("hotel: not made (the mod's files older, or the game doesn't take them)");
                return true;
            }
            stay.going = Going::There;
            stay.says.1 = Instant::now();
            log!("hotel: in, its floor at {:.1?}, its models {}", stay.origin, if read { "read" } else { "not read yet" });
            super::room::turned(walking, 0.0);
        }
        Going::Bath(since, shower) if due(since) => {
            let whole = if shower { SHOWER } else { TOILET };
            if since.elapsed() < whole {
                crate::fade::stay_dark();
                crate::fade::say(Some(match (language, shower) {
                    ("pt", true) => "Tomando banho...",
                    ("es", true) => "Duchándose...",
                    (_, true) => "Taking a shower...",
                    ("pt", false) => "Usando o banheiro...",
                    ("es", false) => "Usando el baño...",
                    (_, false) => "Using the toilet...",
                }));
                if shower {
                    let left = (whole - since.elapsed()).as_secs_f32();
                    steps::body_loop(Sound::Shower, (left / 0.8).min(1.0) * 0.8);
                } else if since.elapsed() >= FLUSHES && !std::mem::replace(&mut stay.flushed, true) {
                    steps::body(Sound::Flush, 0.8);
                }
                return false;
            }
            crate::fade::say(None);
            steps::body_loop(Sound::Shower, 0.0);
            stay.going = Going::There;
            if let Some(bridge) = crate::bridge::get() {
                if shower {
                    bridge.plugin.washed.fetch_add(1, Ordering::AcqRel);
                } else {
                    bridge.plugin.relieved.fetch_add(100, Ordering::AcqRel);
                }
            }
            log!("hotel: {}", if shower { "washed" } else { "used the toilet" });
            super::room::turned(walking, std::f32::consts::PI);
        }
        Going::Sleep(since) if due(since) => {
            if since.elapsed() < SLEEPS {
                crate::fade::stay_dark();
                crate::fade::say(Some(match language {
                    "pt" => "Dormindo...",
                    "es" => "Durmiendo...",
                    _ => "Sleeping...",
                }));
                return false;
            }
            crate::fade::say(None);
            stay.going = Going::There;
            if let Some(bridge) = crate::bridge::get() {
                bridge.plugin.slept.fetch_add(1, Ordering::AcqRel);
            }
            crate::bank::request_time_advance(crate::bank::SLEEP_ADVANCE_MINUTES);
            log!("hotel: slept (+{} min)", crate::bank::SLEEP_ADVANCE_MINUTES);
            super::room::turned(walking, std::f32::consts::PI);
        }
        Going::Out(since) if due(since) => {
            let back = stay.came + std::f32::consts::PI;
            if let Some(people) = people {
                // SAFETY: as above.
                unsafe { stay.show(people, false) };
            }
            walking.stay = None;
            ended();
            log!("hotel: out");
            super::room::turned(walking, back);
        }
        _ => {
            if stay.says.1.elapsed() > SAYS {
                stay.says = (said(stay.left.is_none(), language), Instant::now());
            }
        }
    }
    false
}

/// Gone from it, or with the walking: nothing of it goes on.
pub(super) fn ended() {
    crate::held_draw::set_indoors(false);
    crate::rain::indoors(false);
    crate::fade::say(None);
    steps::body_loop(Sound::Shower, 0.0);
    crate::till_screen::set_computer(None);
    crate::till_screen::set_using(false);
    if AT_CHAIR.swap(false, Ordering::AcqRel) {
        super::HELD_STILL.store(false, Ordering::Release);
    }
    super::HELD_STILL.store(false, Ordering::Release);
    super::person::set_lying(false);
    if let Some(bridge) = crate::bridge::get() {
        bridge.plugin.computer.store(0, Ordering::Release);
    }
}

/// The page put away, if it's on the screen.
pub(super) fn shutdown(state: &mut State) {
    if state.hotel.take().is_some_and(|hotel| hotel.open) {
        close();
    }
}

fn close() {
    if let Some(bridge) = crate::bridge::get() {
        let _ = bridge.plugin.note_wanted.compare_exchange(NOTE_HOTEL, 0, Ordering::AcqRel, Ordering::Acquire);
    }
    super::HELD_STILL.store(false, Ordering::Release);
}

/// What E does by the hotel or in it, for the key hints bar.
pub(super) fn offer(state: &State) -> Option<Action> {
    let hotel = state.hotel.as_ref().filter(|hotel| !hotel.open)?;
    let Some(stay) = state.walking.as_ref().and_then(|walking| walking.stay.as_ref()) else {
        return hotel.offered.then_some(Action::EnterHotel);
    };
    if stay.going == Going::Computer {
        return Some(Action::LeaveComputer);
    }
    if stay.going == Going::Bed {
        return Some(Action::LeaveBed);
    }
    match stay.near().filter(|near| near.reach)?.spot {
        Spot::Out => Some(Action::LeaveHotel),
        Spot::Desk => stay.left.is_none().then_some(Action::RentRoom),
        Spot::Door if stay.opens => Some(Action::ShutDoor),
        Spot::Door => (stay.left.is_some() || part(stay.at) != 1).then_some(Action::OpenDoor),
        Spot::Other(_) => None,
        Spot::Bed => Some(Action::SleepAtHotel),
        Spot::Bath => Some(Action::UseBathroom),
        Spot::Computer => Some(Action::UseComputer),
        Spot::Tv => Some(if stay.pc_on && stay.tv_on { Action::LeaveTv } else { Action::UseTv }),
    }
}

/// Its balloon at the door: its place, E in reach, how far.
pub(super) fn bubble(hotel: Option<&Hotel>, player: [f64; 3]) -> Option<([f64; 3], bool, f32)> {
    let hotel = hotel.filter(|hotel| !hotel.open)?;
    let far = far_apart(player, hotel.place);
    (far < SEEN && !super::refuel::hands_full()).then_some((hotel.place, hotel.offered, far as f32))
}

/// Once a frame, at its end, after `shop`'s.
///
/// # Safety
/// On the game's main thread, at the end of a frame.
pub(super) unsafe fn frame(state: &mut State) {
    let mark = MARK.swap(false, Ordering::AcqRel);
    let Some(bridge) = crate::bridge::get() else { return };
    let on = super::enabled() && !crate::truckersmp::loaded() && crate::probes::on(crate::probes::Probe::Hotel);
    let staying_in = state.walking.as_ref().is_some_and(|walking| walking.stay.is_some());
    if !on && !staying_in {
        shutdown(state);
        super::marked::tell(super::marked::HOTELS, &[], [0.0; 3]);
        return;
    }
    say_until(bridge);
    let on_foot = state.walking.as_ref().filter(|walking| walking.climb.is_none() && walking.descend.is_none());
    // SAFETY: the walking camera is held (one reference); read guarded.
    let player = on_foot.and_then(|walking| unsafe { super::read::<Placement>(walking.camera as usize + PLACEMENT) });
    let player = player.map(|placement| placement.world());

    let here = player.unwrap_or_else(|| crate::telemetry::truck().position);
    with(|kept| super::marked::tell(super::marked::HOTELS, &kept.places, here));

    // Its page on the screen: until the app says the night's paid, or it was left.
    if let Some(hotel) = state.hotel.as_mut()
        && hotel.open
    {
        let done = bridge.host.note_done.swap(0, Ordering::AcqRel);
        let taken = bridge.plugin.note_wanted.load(Ordering::Acquire) != NOTE_HOTEL;
        if done != 0 || taken || player.is_none() || !crate::bridge::host_alive() {
            hotel.open = false;
            close();
            if done == NOTE_HOTEL {
                rent(hotel.place);
            }
            log!("hotel: left the desk{}", if done == NOTE_HOTEL { ", the night paid" } else { "" });
        }
        let people = state.game.as_ref().and_then(Option::as_ref).and_then(|game| game.people.as_ref());
        if let (Some(people), Some(stay)) = (people, state.walking.as_mut().and_then(|walking| walking.stay.as_mut())) {
            if done == NOTE_HOTEL {
                stay.left = rented(stay.place);
                stay.says = (said(false, notice::language()), Instant::now());
            }
            // SAFETY: on the game's main thread (this function's contract).
            unsafe { stay.show(people, true) };
        }
        return;
    }
    if crate::telemetry::paused() {
        return;
    }

    let use_down = crate::d3d::game_has_keys() && really_down(VIRTUAL_KEY(super::virtual_key(USE_KEY)));
    let toilet_down = crate::d3d::game_has_keys() && really_down(VIRTUAL_KEY(super::virtual_key(TOILET_KEY)));
    // (At the computer the mouse is its own, and E its way out, unless it's a letter typed there.)
    let at_computer = crate::till_screen::using();
    let keys = if at_computer { !crate::typing::typing() } else { !crate::input::interaction_active() };
    let (pressed, toilet) = state.hotel.as_ref().map_or((false, false), |hotel| {
        (crate::input::newly_down(&hotel.was_use, use_down) && keys, crate::input::newly_down(&hotel.was_toilet, toilet_down) && keys)
    });
    let free = bridge.plugin.note_wanted.load(Ordering::Acquire) == 0 && !crate::bridge::paper_out();

    if staying_in {
        let people = state.game.as_ref().and_then(Option::as_ref).and_then(|game| game.people.as_ref());
        let Some(walking) = state.walking.as_mut() else { return };
        // SAFETY: this function's contract.
        let failed = unsafe { staying(walking, people) };
        let yaw = walking.body_yaw;
        let mut to_chair = false;
        let mut to_bed = false;
        if let Some(stay) = walking.stay.as_mut() {
            if stay.at_chair() {
                if pressed || !on || (at_computer && !crate::bridge::host_alive()) {
                    stay.leave_computer();
                }
                stay.chair_frame(yaw);
            } else if stay.lying() {
                if pressed || toilet || !on {
                    stay.get_up();
                }
            } else if !on {
                stay.leave();
            } else if let Some(near) = stay.near().filter(|near| near.reach)
                && (pressed || toilet)
                && free
                && !super::at_gesture()
            {
                match near.spot {
                    Spot::Bath => {
                        crate::fade::start();
                        stay.flushed = false;
                        stay.going = Going::Bath(Instant::now(), pressed);
                    }
                    Spot::Bed if toilet => {
                        stay.lie_down();
                        to_bed = true;
                    }
                    _ if !pressed => {}
                    Spot::Out => stay.leave(),
                    Spot::Door => stay.turn_door(),
                    Spot::Other(_) => steps::body(Sound::Locked, 0.6),
                    Spot::Bed => {
                        stay.pc_on = false;
                        stay.tv_on = false;
                        crate::fade::start();
                        steps::body(Sound::Yawn, 0.8);
                        stay.going = Going::Sleep(Instant::now());
                    }
                    Spot::Desk if stay.left.is_none() => {
                        if let Some(hotel) = state.hotel.as_mut() {
                            bridge.host.note_done.store(0, Ordering::Release);
                            bridge.plugin.note_wanted.store(NOTE_HOTEL, Ordering::Release);
                            super::HELD_STILL.store(true, Ordering::Release);
                            hotel.open = true;
                            log!("hotel: at the desk");
                        }
                    }
                    Spot::Desk => {}
                    Spot::Computer => {
                        stay.pc_on = true;
                        to_chair = super::GESTURES.load(Ordering::Acquire);
                        let who = super::CHARACTER_PEOPLE.get(super::chosen_person()).copied().unwrap_or_default();
                        stay.go_to_computer(to_chair.then(|| super::person::chair(who).stands));
                    }
                    Spot::Tv => {
                        if !stay.pc_on {
                            stay.pc_on = true;
                            stay.tv_on = true;
                        } else {
                            stay.tv_on = !stay.tv_on;
                        }
                        steps::radio_click(0.6);
                        log!("hotel: screen {}", if stay.tv_on { "on the TV" } else { "back on the computer" });
                    }
                }
            }
        }
        // Seen sitting down; back in their own eyes after it.
        if to_chair && !walking.third_person
            && let Some(Some(game)) = &state.game
        {
            walking.gesture_from_first = true;
            // SAFETY: on the game's main thread, with the walking camera held (this function's contract).
            unsafe { super::set_third_person(game, walking, true, true) };
        }
        if to_bed {
            walking.look_yaw = AT_DESK;
            walking.look_pitch = BED_LOOK_PITCH;
        }
        if failed {
            let words = match notice::language() {
                "pt" => "Hotel indisponível: feche e abra o jogo pelo Launcher",
                "es" => "Hotel no disponible: cierre y abra el juego desde el Launcher",
                _ => "Hotel unavailable: close the game and open it from the Launcher",
            };
            // SAFETY: as above.
            unsafe { tell(state, words) };
        }
        return;
    }

    let busy = super::freight::offer(state).is_some()
        || super::refuel::offer(state).is_some()
        || super::refuel::hands_full()
        || super::refuel::in_mode(state)
        || super::shop::offer(state).is_some()
        || state.walking.as_ref().is_some_and(|walking| walking.room.is_some());
    let Some(player) = player else {
        shutdown(state);
        return;
    };
    if mark && !busy {
        let feet = [player[0], player[1] - super::EYE_HEIGHT, player[2]];
        let there = with(|kept| {
            let there = toggle_at(&mut kept.places, feet);
            save("hoteis.txt", write_places(&kept.places));
            log!("hotel: {} here by the player, {} in all", if there { "marked" } else { "unmarked" }, kept.places.len());
            there
        });
        shutdown(state);
        let words = match (notice::language(), there) {
            ("pt", true) => "Hotel marcado aqui: aperte E para entrar",
            ("pt", false) => "Marca do hotel apagada",
            ("es", true) => "Hotel marcado aquí: pulsa E para entrar",
            ("es", false) => "Marca del hotel borrada",
            (_, true) => "Hotel marked here: press E to enter",
            (_, false) => "Hotel mark removed",
        };
        // SAFETY: on the game's main thread (this function's contract).
        unsafe { tell(state, words) };
    }
    // (The player's, or a friend's, of the multiplayer.)
    let place = with(|kept| nearest(&kept.places, player, SEEN))
        .or_else(|| nearest(&super::marked::friends(super::marked::HOTELS), player, SEEN));
    if place != state.hotel.as_ref().map(|hotel| hotel.place) {
        shutdown(state);
        state.hotel = place.map(|place| Hotel {
            place,
            open: false,
            offered: false,
            was_use: AtomicBool::new(true),
            was_toilet: AtomicBool::new(true),
        });
    }
    let Some(hotel) = state.hotel.as_mut() else { return };
    hotel.offered = !busy && free && far_apart(player, hotel.place) < DOORSTEP;
    if hotel.offered
        && pressed
        && let Some(walking) = state.walking.as_mut()
        && !super::at_gesture()
        && !walking.airborne
        && !super::RUN_OVER.load(Ordering::Acquire)
    {
        let feet = [player[0], player[1] - super::EYE_HEIGHT, player[2]];
        walking.stay = Some(Stay::enter(feet, walking.look_yaw, hotel.place));
        hotel.offered = false;
    }
}

/// How to mark one, for the hints bar: the key, with the hotel on.
pub(super) fn may_mark(state: &State) -> bool {
    crate::probes::on(crate::probes::Probe::Hotel)
        && !crate::truckersmp::loaded()
        && mark_key(westplay_shared::Keybind::Hotel).is_some()
        && state.hotel.is_none()
        && state.walking.as_ref().is_some_and(|walking| !walking.indoors())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn looking(at: [f64; 2], to: [f64; 3]) -> f32 {
        (at[0] - to[0]).atan2(at[1] - to[2]) as f32
    }

    fn reached(open: bool) -> std::collections::HashSet<(i32, i32)> {
        let (things, step) = (things(open), 0.05);
        let plan = plan(&things);
        let cell = |at: [f64; 2]| ((at[0] / step).round() as i32, (at[1] / step).round() as i32);
        let mut seen = std::collections::HashSet::from([cell(ENTRY)]);
        let mut next = vec![cell(ENTRY)];
        while let Some((x, z)) = next.pop() {
            for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let to = (x + dx, z + dz);
                if plan.free([f64::from(to.0) * step, f64::from(to.1) * step]) && seen.insert(to) {
                    next.push(to);
                }
            }
        }
        seen
    }

    #[test]
    fn everything_is_reached_and_the_room_only_by_its_door() {
        let (open, shut) = (reached(true), reached(false));
        for (spot, stands, shown, from, _) in spots() {
            let cell = ((stands[0] / 0.05).round() as i32, (stands[1] / 0.05).round() as i32);
            let near = |seen: &std::collections::HashSet<(i32, i32)>| (-1..=1).any(|dx| (-1..=1).any(|dz| seen.contains(&(cell.0 + dx, cell.1 + dz))));
            assert!(near(&open), "{spot:?} at {stands:?} not reached");
            assert_eq!(near(&shut), from < 2, "{spot:?} at {stands:?}, the door shut");
            assert_eq!(within(stands, looking(stands, shown)).map(|(spot, ..)| spot), Some(spot), "at {stands:?}");
        }
        assert!(within(ENTRY, 0.0).is_none());
    }

    #[test]
    fn walking_at_a_doorway_a_little_off_goes_through() {
        let mut stay = Stay::enter([0.0; 3], 0.0, [1.0e7, 0.0, 1.0e7]);
        (stay.going, stay.opens, stay.opened) = (Going::There, true, 1.0);
        for z in [-1.78, -1.45, -1.12] {
            stay.at = [0.1, z];
            for _ in 0..90 {
                stay.walk(Some([1.0, 0.0]), 0.0, 1.5, 1.0 / 60.0);
            }
            assert!(stay.at[0] > 1.6, "from {z}: {:?}", stay.at);
        }
        for x in [1.7, 1.9, 2.0] {
            stay.at = [x, -4.95];
            for _ in 0..90 {
                stay.walk(Some([0.0, -1.0]), 0.0, 1.5, 1.0 / 60.0);
            }
            assert!(stay.at[1] < -5.8, "from {x}: {:?}", stay.at);
        }
    }

    #[test]
    fn the_door_needs_the_key_and_never_shuts_on_who_stands_in_it() {
        let mut stay = Stay::enter([0.0; 3], 0.0, [1.0e7, 0.0, 1.0e7]);
        (stay.going, stay.at) = (Going::There, ROOM_DOOR.0[0]);
        stay.turn_door();
        assert!(!stay.opens);
        stay.left = Some(60);
        stay.turn_door();
        assert!(stay.opens);
        (0..60).for_each(|_| stay.walk(None, 0.0, 0.0, 1.0 / 60.0));
        assert!(stay.is_open());
        stay.at = [0.9, -1.45];
        stay.turn_door();
        assert!(stay.opens);
        // From inside it opens with the night over; and whoever is where the leaf goes is put beside it.
        (stay.left, stay.opens, stay.opened, stay.at) = (None, false, 0.0, [1.7, -1.15]);
        stay.turn_door();
        (0..60).for_each(|_| stay.walk(None, 0.0, 0.0, 1.0 / 60.0));
        assert!(stay.is_open() && plan(&things(true)).free(stay.at), "{:?}", stay.at);
    }

    #[test]
    fn the_camera_stays_out_of_the_walls() {
        let mut stay = Stay::enter([0.0; 3], 0.0, [1.0e7, 0.0, 1.0e7]);
        for open in [false, true] {
            (stay.opens, stay.opened) = (open, f32::from(u8::from(open)));
            let things = things(open);
            for (_, stands, ..) in spots() {
                let mut near = 0;
                for k in 0..720 {
                    stay.look = (f64::from(k) * std::f64::consts::TAU / 360.0) as f32;
                    let (sin, cos) = f64::from(stay.look).sin_cos();
                    let chest = stay.world([stands[0], 1.25, stands[1]]);
                    let at = stay.camera(chest, [chest[0] + sin * 4.0, chest[1] + 1.1, chest[2] + cos * 4.0], 1.0 / 60.0);
                    let own: [f64; 3] = std::array::from_fn(|i| at[i] - stay.origin[i]);
                    assert!(own[0].abs() < HALF[0] && own[2].abs() < HALF[1] && own[1] < HIGH, "{own:?}");
                    let hit = things.iter().find(|(t, low, high)| own[1] > *low && own[1] < *high && inside([own[0], own[2]], *t, 0.0));
                    assert!(hit.is_none(), "{own:?} in {hit:?}, from {stands:?}");
                    if k > 180 {
                        near = if (own[0] - stands[0]).hypot(own[2] - stands[1]) > 0.25 { 0 } else { near + 1 };
                        assert!(near < 25, "in the head at {stands:?}, turned {}", stay.look);
                    }
                }
            }
        }
    }

    #[test]
    fn the_eyes_come_to_the_computer_and_back() {
        let mut stay = Stay::enter([0.0; 3], 0.0, [1.0e7, 0.0, 1.0e7]);
        (stay.going, stay.at) = (Going::There, COMPUTER.0);
        let from = stay.world([1.5, 1.9, -5.0]);
        assert!(stay.at_screen(from, 1.0, 0.2).is_none());
        stay.going = Going::Computer;
        (0..60).for_each(|_| stay.walk(None, 1.0, 0.0, 1.0 / 60.0));
        let (at, yaw, pitch) = stay.at_screen(from, 1.0, 0.2).unwrap();
        let own: [f64; 3] = std::array::from_fn(|i| at[i] - stay.origin[i]);
        // Before its glass, looking along `x`, nothing between.
        assert!((4.4..5.1).contains(&own[0]) && (own[1] - 1.06).abs() < 1e-6 && (own[2] + 6.2).abs() < 1e-6, "{own:?}");
        assert!((-yaw.sin() - 1.0).abs() < 1e-5 && pitch.abs() < 1e-6);
        assert!(!THINGS.iter().any(|(t, low, high)| own[1] > *low && own[1] < *high && inside([own[0], own[2]], *t, 0.0)));
        stay.going = Going::There;
        (0..60).for_each(|_| stay.walk(None, 1.0, 0.0, 1.0 / 60.0));
        assert!(stay.at_screen(from, 1.0, 0.2).is_none());
    }

    #[test]
    fn the_way_to_the_chair_goes_round_it_and_back() {
        let chair = *THINGS.iter().find(|(t, ..)| inside(CHAIR, *t, 0.0)).unwrap();
        for from in [COMPUTER.0, [3.8, -5.3], [4.1, -5.7]] {
            let mut stay = Stay::enter([0.0; 3], 0.0, [1.0e7, 0.0, 1.0e7]);
            (stay.going, stay.at) = (Going::There, from);
            stay.go_to_computer(Some([0.0063, 0.1004]));
            assert!(stay.at_chair() && !crate::till_screen::using());
            for _ in 0..240 {
                stay.walk(None, 0.0, 1.5, 1.0 / 60.0);
                assert!(!inside(stay.at, chair.0, 0.0) || stay.at[0] > CHAIR[0], "through the chair at {:?}", stay.at);
            }
            assert!(stay.path.is_empty() && stay.at == [CHAIR[0] + f64::from(0.1004f32), CHAIR[1] - f64::from(0.0063f32)]);
            stay.chair_frame(AT_DESK);
            assert!(matches!(stay.going, Going::Sitting(_)) && stay.faces() == Some(AT_DESK));
            stay.leave_computer();
            stay.chair_frame(AT_DESK);
            (0..240).for_each(|_| stay.walk(None, 0.0, 1.5, 1.0 / 60.0));
            stay.chair_frame(AT_DESK);
            assert!(stay.going == Going::There && stay.at == COMPUTER.0);
        }
    }

    #[test]
    fn a_night_lasts_a_day_of_the_games() {
        let rented = [([1.5, -2.0, 3.0], 5_000)];
        assert_eq!(read_rented(&write_rented(&rented)), rented);
        assert_eq!(read_rented("1 2 3\nx\n"), []);
        assert_eq!(left(5_000, 5_000 - STAYS), Some(STAYS));
        assert_eq!((left(5_000, 5_000), left(5_000, 100)), (None, None));
        assert_eq!((long(1_440), long(59)), ("24 h".to_owned(), "59 min".to_owned()));
    }

    #[test]
    fn marked_moved_and_taken_away() {
        let mut places = Vec::new();
        assert!(toggle_at(&mut places, [10.0, 5.0, 20.0]));
        assert!(toggle_at(&mut places, [40.0, 5.0, 20.0]));
        assert_eq!(places, [[40.0, 5.0, 20.0]]);
        assert!(!toggle_at(&mut places, [41.0, 5.0, 21.0]));
        assert!(places.is_empty());
    }
}
