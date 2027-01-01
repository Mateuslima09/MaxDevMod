//! Changing seats in the cab (owner 2026-12-10): "three seats in the truck, the driver's, the passenger's and the
//! bed; I look at the passenger's seat and a balloon says press E to go there, and I go; only in the cab's camera,
//! hidden in another camera or outside". And getting in by the passenger's door lands on the passenger's seat
//! (`climb::Door::Passenger`), getting out from it by its door.
//!
//! The game's cab camera (camera 1) always sits at the driver's head: where it is comes from the truck (the
//! head's place, the seat's adjustment, the head's own moves), made again by the camera's update every frame. So
//! the plugin moves it after that update: a hook on the cab camera's update (its vtable's [`UPDATE_SLOT`], the one
//! the walking camera is stepped by), told by its class name in the game's camera manager, adds where the seat is
//! from the driver's head (in the world's axes, the truck turned as it is) to its placement, before the frame is
//! drawn from it. The game draws the cab's inside from wherever its cab camera is, so the passenger's seat and the
//! bed show the dashboard, the wheel and the cab as they are. The look stays the player's (the mouse, as ever).
//!
//! Proved each frame, not assumed: the drawn camera ([`crate::camera::position`]) has to be where the seat is. If
//! it stays at the driver's head while the seat is elsewhere, the hook isn't where the game makes the camera's
//! place: changing seats is turned off (the log says why), back on the driver's seat. If the camera's update keeps
//! what was added the frame before (a camera moving from its last place, not made again), only the difference is
//! added (`shift`). Nothing under TruckersMP, nothing in multiplayer, nothing without the app (its setting).
//!
//! The seat looked at: the driver's head's look (the SDK's `truck.head.offset` turn), from the seat sat on, toward
//! each of the others (a point on its backrest, or on the bed): the nearest within the seat's size as seen from
//! here. Its balloon (`seat_bubble`) and the key (E at first) show only with the cab's camera drawn, the truck
//! stopped, nothing else on (the phone, the screen's mouse, walking). The key is kept from the game while it shows
//! (E starts the engine otherwise), and till it's let go. The truck moving off a seat that isn't the driver's goes
//! back to the driver's at once (a glide, as every change).

use std::ffi::c_void;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use westplay_shared::{CabSeats, SeatNudge};
use windows::Win32::UI::Input::KeyboardAndMouse::{MAPVK_VK_TO_VSC, MapVirtualKeyW, VIRTUAL_KEY, VK_RETURN};

use super::climb::Door;
use super::memory::{Game, PLACEMENT, Placement, UPDATE_SLOT, cameras, read, under_truckersmp};
use super::{MOVING, STOPPED, State};
use crate::log;
use crate::telemetry::Truck;

/// The cab's places to sit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Seat {
    Driver,
    Passenger,
    Bed,
}

impl Seat {
    const ALL: [Seat; 3] = [Seat::Driver, Seat::Passenger, Seat::Bed];
}

/// The passenger's seat is across the cab from the driver's, only if the driver's head is this far to a side
/// (metres; a cab with its seat in the middle has none).
const LEAST_SIDE: f64 = 0.2;
/// Eyes sitting on the bed's edge, under the seated driver's (metres).
const BED_LOWER: f64 = 0.12;
/// What's looked at: a seat's backrest, under the head sitting there (metres), where its balloon points too.
const SEAT_AIM_DOWN: f64 = 0.35;
/// The bed's top, across the cab behind the seats: under the seated driver's eyes, this far behind them, and out
/// past each seat's head this much (or this far each side, a cab with its seat in the
/// middle) (metres). Its every point is looked at, so its end by the passenger's seat is, turned round as far as
/// the cab's camera goes.
const BED_TOP_DOWN: f64 = 0.6;
const BED_TOP_BACK: f64 = 0.8;
const BED_PAST_SEAT: f64 = 0.45;
const BED_HALF_MIDDLE: f64 = 0.9;
/// Points along the bed looked for the one nearest the look.
const BED_POINTS: u32 = 12;
/// How big each looks (its radius, metres), as an angle within these (radians).
const AIM_RADIUS: f64 = 0.4;
const AIM_LEAST: f64 = 0.12;
const AIM_MOST: f64 = 0.38;
/// Kept looked at a little past where it was first (radians): the balloon doesn't flicker on the edge.
const AIM_KEEP: f64 = 0.07;
/// A change of seats: its time, from this, longer for a longer way (seconds, and seconds a metre), within these.
const GLIDE_BASE: f64 = 0.45;
const GLIDE_PER_METRE: f64 = 0.4;
const GLIDE_LEAST: f64 = 0.6;
const GLIDE_MOST: f64 = 1.3;
/// The way between two places dips this much under the lower of them and goes this much back (metres): over the
/// engine's hump and behind the gear lever, as one moves across a cab, not through the dashboard.
const GLIDE_DIP: f64 = 0.06;
const GLIDE_BACK: f64 = 0.18;
/// The drawn camera is the cab's at the seat within this (metres); at the driver's head while the seat is this
/// far, the move didn't take; this many frames of that in a row and it's given up.
const AT_SEAT: f64 = 0.6;
const MOVED: f64 = 0.7;
const MISSES: u32 = 45;
/// The hook's update: a camera's place within this of the driver's head (metres) is the game's own, just made.
const OWN_PLACE: f64 = 1.0;
/// Looking for the cab's camera: again after this, at most this many times.
const RETRY: Duration = Duration::from_secs(5);
const TRIES: u32 = 6;

/// The cab's places in the truck's own space (metres: x to its right, y up, z backwards), from the driver's head
/// as the truck has it by default: none where the cab has no such place (or the app's setting says not).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Layout {
    pub(crate) driver: [f64; 3],
    pub(crate) passenger: Option<[f64; 3]>,
    pub(crate) bed: Option<[f64; 3]>,
    /// The bed's top, end to end across the cab.
    pub(crate) bed_top: Option<([f64; 3], [f64; 3])>,
    /// Each seat's camera moved from its place (the phone's Personagem app, owner 2026-12-12), driver's, passenger's,
    /// bed (metres, the truck's space).
    pub(crate) nudge: [[f64; 3]; 3],
}

/// The places for the driver's default head `head`, the bed `bed_cm` behind it (none: no bed).
pub(crate) fn layout(head: [f32; 3], bed_cm: Option<u32>) -> Layout {
    let [x, y, z] = head.map(f64::from);
    Layout {
        driver: [x, y, z],
        passenger: (x.abs() >= LEAST_SIDE).then_some([-x, y, z]),
        bed: bed_cm.map(|cm| [0.0, y - BED_LOWER, z + f64::from(cm) / 100.0]),
        bed_top: bed_cm.map(|_| {
            let half = if x.abs() >= LEAST_SIDE { x.abs() + BED_PAST_SEAT } else { BED_HALF_MIDDLE };
            let (y, z) = (y - BED_TOP_DOWN, z + BED_TOP_BACK);
            ([-half, y, z], [half, y, z])
        }),
        nudge: [[0.0; 3]; 3],
    }
}

/// The places with each seat's camera moved as the phone says (none until it has).
fn nudged(lay: Layout) -> Layout {
    let host = crate::bridge::host_alive().then(crate::bridge::get).flatten();
    let Some(b) = host else { return lay };
    let nudge = std::array::from_fn(|i| SeatNudge::unpack(b.host.seat_nudges[i].load(Ordering::Acquire)).metres());
    Layout { nudge, ..lay }
}

impl Layout {
    /// Where the eyes are sitting there.
    pub(crate) fn place(&self, seat: Seat) -> Option<[f64; 3]> {
        let (at, i) = match seat {
            Seat::Driver => (Some(self.driver), 0),
            Seat::Passenger => (self.passenger, 1),
            Seat::Bed => (self.bed, 2),
        };
        at.map(|at| add(at, self.nudge[i]))
    }

    /// The driver's seat's place, moved as the phone says.
    fn driver_seat(&self) -> [f64; 3] {
        add(self.driver, self.nudge[0])
    }

    /// What's looked at to go there, end to end (a seat: one point, its backrest; the bed: its top, across).
    pub(crate) fn aim(&self, seat: Seat) -> Option<([f64; 3], [f64; 3])> {
        match seat {
            Seat::Bed => self.bed_top,
            _ => self.place(seat).map(|[x, y, z]| ([x, y - SEAT_AIM_DOWN, z], [x, y - SEAT_AIM_DOWN, z])),
        }
    }
}

/// Where a look goes (truck's space, a unit vector), from its heading and pitch (turns: heading to the left, pitch
/// up, 0 straight ahead, along -z).
pub(crate) fn look_dir(heading: f32, pitch: f32) -> [f64; 3] {
    let (h, p) = (f64::from(heading) * std::f64::consts::TAU, f64::from(pitch) * std::f64::consts::TAU);
    [-h.sin() * p.cos(), p.sin(), -h.cos() * p.cos()]
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn add(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn length(a: [f64; 3]) -> f64 {
    (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt()
}

/// The seat looked at from `eye` along `dir` (the truck's space), not the one sat on (`current`): the one nearest
/// the look within its size; `kept` (the one looked at last frame) a little more. With the point of it looked at
/// (where its balloon points).
pub(crate) fn looked_at(
    layout: &Layout,
    eye: [f64; 3],
    dir: [f64; 3],
    current: Seat,
    kept: Option<Seat>,
) -> Option<(Seat, [f64; 3])> {
    let mut best: Option<(Seat, [f64; 3], f64)> = None;
    for seat in Seat::ALL {
        if seat == current {
            continue;
        }
        let Some((from, to)) = layout.aim(seat) else { continue };
        let points = if from == to { 0 } else { BED_POINTS };
        for k in 0..=points {
            let t = if points == 0 { 0.0 } else { f64::from(k) / f64::from(points) };
            let aim: [f64; 3] = std::array::from_fn(|i| from[i] + (to[i] - from[i]) * t);
            let towards = sub(aim, eye);
            let far = length(towards);
            if far < 0.2 {
                continue;
            }
            let cos = (towards[0] * dir[0] + towards[1] * dir[1] + towards[2] * dir[2]) / far / length(dir).max(1e-9);
            let angle = cos.clamp(-1.0, 1.0).acos();
            let keep = if kept == Some(seat) { AIM_KEEP } else { 0.0 };
            let limit = AIM_RADIUS.atan2(far).clamp(AIM_LEAST, AIM_MOST) + keep;
            if angle <= limit && best.is_none_or(|(_, _, a)| angle < a) {
                best = Some((seat, aim, angle));
            }
        }
    }
    best.map(|(seat, aim, _)| (seat, aim))
}

/// A change of seats under way: from, through and to (the truck's space), its time and how long it takes.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Glide {
    from: [f64; 3],
    via: [f64; 3],
    to: [f64; 3],
    time: f64,
    secs: f64,
}

impl Glide {
    pub(crate) fn new(from: [f64; 3], to: [f64; 3]) -> Self {
        let via = [(from[0] + to[0]) / 2.0, from[1].min(to[1]) - GLIDE_DIP, (from[2] + to[2]) / 2.0 + GLIDE_BACK];
        let secs = (GLIDE_BASE + GLIDE_PER_METRE * length(sub(to, from))).clamp(GLIDE_LEAST, GLIDE_MOST);
        Glide { from, via, to, time: 0.0, secs }
    }

    /// Goes on `dt` seconds: where the eyes are, and whether it's there.
    pub(crate) fn go(&mut self, dt: f64) -> ([f64; 3], bool) {
        self.time = (self.time + dt).min(self.secs);
        let u = self.time / self.secs;
        // Eased in and out (a person gets up and sits down), along a curve through `via`.
        let s = u * u * u * (u * (u * 6.0 - 15.0) + 10.0);
        let at = std::array::from_fn(|i| {
            (1.0 - s) * (1.0 - s) * self.from[i] + 2.0 * (1.0 - s) * s * self.via[i] + s * s * self.to[i]
        });
        (at, self.time >= self.secs)
    }
}

/// A place in the truck's own space turned as the truck is (heading, then pitch, then roll, as the SDK's own
/// placements are), in the world's axes (no move: add the truck's position for a place).
pub(crate) fn turned(truck: &Truck, [x, y, z]: [f64; 3]) -> [f64; 3] {
    let tau = std::f64::consts::TAU;
    let (sr, cr) = (f64::from(truck.roll) * tau).sin_cos();
    let (sp, cp) = (f64::from(truck.pitch) * tau).sin_cos();
    let (sh, ch) = (f64::from(truck.heading) * tau).sin_cos();
    // Roll about z, pitch about x, heading about y.
    let (x, y) = (x * cr - y * sr, x * sr + y * cr);
    let (y, z) = (y * cp - z * sp, y * sp + z * cp);
    [x * ch + z * sh, y, -x * sh + z * ch]
}

/// A place in the truck's own space in the world.
fn world_of(truck: &Truck, local: [f64; 3]) -> [f64; 3] {
    add(truck.position, turned(truck, local))
}

// ---- The hook on the cab camera's update ----

/// The cab cameras' vtables (their objects are told by them, made again or not; 0: none), and the update's
/// original (one for all of them).
static VTABLES: [AtomicUsize; CABS] = [const { AtomicUsize::new(0) }; CABS];
/// The most cab cameras hooked: ETS2 1.62 has two `vehicle_interior_camera` (the cab's and the leaning out one).
const CABS: usize = 4;
static ORIGINAL: AtomicUsize = AtomicUsize::new(0);
/// What's added to its place now (world metres, `f32` bits): set at each frame's end, read by the update.
static DELTA: [AtomicU32; 3] = [AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0)];
/// Where the driver's head was at the last frame's end (world metres), when, and how fast it went (metres a
/// second): the update, later in the next frame, takes it on by that (driving from another seat, the truck goes on
/// up to a metre a frame meanwhile).
static HEAD: Mutex<Option<HeadAt>> = Mutex::new(None);
/// What the update last added, camera by camera (its pointer; 0: a free slot).
static ADDED: Mutex<[(usize, [f32; 3]); CABS]> = Mutex::new([(0, [0.0; 3]); CABS]);

#[derive(Clone, Copy, Debug)]
struct HeadAt {
    at: [f64; 3],
    when: Instant,
    velocity: [f64; 3],
}

impl HeadAt {
    /// Where it is now, taken on from where it was (at most a tenth of a second on: a frame or two).
    fn now(&self, now: Instant) -> [f64; 3] {
        let secs = now.saturating_duration_since(self.when).as_secs_f64().min(0.1);
        std::array::from_fn(|i| self.at[i] + self.velocity[i] * secs)
    }
}
/// The tremble last put in each camera (`needs::tremble`): its pointer, the place as it was left, how much of it was that.
static TREMBLED: Mutex<[(usize, [f32; 3], [f32; 3]); CABS]> = Mutex::new([(0, [0.0; 3], [0.0; 3]); CABS]);
/// Updates it moved, for the log.
static MOVES: AtomicU32 = AtomicU32::new(0);

type Update = unsafe extern "system" fn(*mut u8, f32) -> usize;

/// The cab camera's update, then its place moved to the seat (`shift`).
unsafe extern "system" fn update_detour(camera: *mut u8, secs: f32) -> usize {
    // SAFETY: the original, as `install` stored it before the hook went on, with the game's own arguments.
    let result = unsafe { std::mem::transmute::<usize, Update>(ORIGINAL.load(Ordering::Acquire))(camera, secs) };
    // SAFETY: `camera` is the object the game updated (its own pointer), read guarded.
    crate::hooks::guarded(|| unsafe {
        still(camera);
        shift(camera);
        tremble(camera);
    });
    result
}

/// Whether `camera` is one of the cab's.
///
/// # Safety
/// `camera` is an object of the game's (any).
unsafe fn is_cab(camera: *mut u8) -> bool {
    // SAFETY: read guarded.
    let vtable = unsafe { read::<usize>(camera as usize) }.unwrap_or(0);
    vtable != 0 && VTABLES.iter().any(|v| v.load(Ordering::Acquire) == vtable)
}

/// Takes last time's tremble out of the camera's place, if the game went on from the very place it was left at.
///
/// # Safety
/// As [`shift`]'s.
unsafe fn still(camera: *mut u8) {
    let mut slots = TREMBLED.lock().unwrap_or_else(|e| e.into_inner());
    let Some(slot) = slots.iter_mut().find(|s| s.0 == camera as usize) else { return };
    let (_, left, by) = std::mem::replace(slot, (0, [0.0; 3], [0.0; 3]));
    // SAFETY: a cab camera's own placement (it has a slot), read guarded and written back as `shift` does.
    unsafe {
        let Some(mut placement) = read::<Placement>(camera as usize + PLACEMENT).filter(|_| is_cab(camera)) else { return };
        if placement.local == left {
            placement.local = std::array::from_fn(|i| left[i] - by[i]);
            (camera.add(PLACEMENT) as *mut Placement).write_unaligned(placement);
        }
    }
}

/// The driver stressed out: the cab's camera off its place by a few millimetres, for this frame alone.
///
/// # Safety
/// As [`shift`]'s.
unsafe fn tremble(camera: *mut u8) {
    let by = crate::needs::tremble();
    // SAFETY: as in `shift`: a cab camera's own placement, read guarded, written on the game's thread in its update.
    unsafe {
        if by == [0.0; 3] || !is_cab(camera) {
            return;
        }
        let mut slots = TREMBLED.lock().unwrap_or_else(|e| e.into_inner());
        let Some(slot) = slots.iter_mut().find(|s| s.0 == 0) else { return };
        let Some(mut placement) = read::<Placement>(camera as usize + PLACEMENT) else { return };
        for (local, by) in placement.local.iter_mut().zip(by) {
            *local += by;
        }
        *slot = (camera as usize, placement.local, by);
        (camera.add(PLACEMENT) as *mut Placement).write_unaligned(placement);
    }
}

/// Adds the seat's offset to the cab camera's place just made: to its own place (the game made it from the
/// truck), or only what changed since last frame's if it kept that (a camera moving on from its last place).
///
/// # Safety
/// `camera` is an object of the game's (any; only the cab camera's class is moved).
unsafe fn shift(camera: *mut u8) {
    // SAFETY: reads guarded.
    let Some(vtable) = (unsafe { read::<usize>(camera as usize) }) else { return };
    if vtable == 0 || !VTABLES.iter().any(|v| v.load(Ordering::Acquire) == vtable) {
        return;
    }
    let Some(head) = *HEAD.lock().unwrap_or_else(|e| e.into_inner()) else { return };
    let delta = DELTA.each_ref().map(|d| f32::from_bits(d.load(Ordering::Acquire)));
    let mut slots = ADDED.lock().unwrap_or_else(|e| e.into_inner());
    let slot = slot_of(&mut slots, camera as usize);
    let added = &mut slot.1;
    if delta == [0.0; 3] && *added == [0.0; 3] {
        return;
    }
    // SAFETY: the camera's placement, read guarded.
    let Some(mut placement) = (unsafe { read::<Placement>(camera as usize + PLACEMENT) }) else { return };
    let head = head.now(Instant::now());
    let at = placement.world();
    let own = length(sub(at, head));
    let kept = length(sub(at, add(head, added.map(f64::from))));
    let more = if own <= kept && own < OWN_PLACE {
        delta
    } else if kept < OWN_PLACE {
        std::array::from_fn(|i| delta[i] - added[i])
    } else {
        // Neither (another camera's place in it, or the truck moved far in a frame): left as the game made it.
        return;
    };
    for (local, more) in placement.local.iter_mut().zip(more) {
        *local += more;
    }
    // SAFETY: the cab camera's own placement, just read where it is, written back moved (the game's main thread,
    // inside the camera's own update).
    unsafe { (camera.add(PLACEMENT) as *mut Placement).write_unaligned(placement) };
    *added = delta;
    MOVES.fetch_add(1, Ordering::Relaxed);
}

/// `camera`'s slot in `slots`: its own, a free one, or else the first (taken over, as if new).
fn slot_of(slots: &mut [(usize, [f32; 3]); CABS], camera: usize) -> &mut (usize, [f32; 3]) {
    let at = slots.iter().position(|s| s.0 == camera).or_else(|| slots.iter().position(|s| s.0 == 0)).unwrap_or(0);
    let slot = &mut slots[at];
    if slot.0 != camera {
        *slot = (camera, [0.0; 3]);
    }
    slot
}

/// The cab cameras among the game's (pointer, class name): the `interior_camera`s, or else every one whose name
/// has "interior" in it (`vehicle_interior_camera` in ETS2 1.62, twice).
fn cab_cameras(list: &[(usize, String)]) -> Vec<usize> {
    let exact: Vec<usize> = list.iter().filter(|(_, n)| n == "interior_camera").map(|&(c, _)| c).collect();
    if !exact.is_empty() {
        return exact;
    }
    list.iter().filter(|(_, n)| n.contains("interior")).map(|&(c, _)| c).collect()
}

/// Finds the cab cameras in the camera manager and hooks their update (one for all of them).
///
/// # Safety
/// On the game's main thread, `game` as `locate` found it.
unsafe fn install(game: &Game) -> Result<(), String> {
    // SAFETY: reads guarded; the update hooked as the game calls it (this, seconds), its original called first.
    unsafe {
        let core = read::<usize>(game.core).filter(|&c| c != 0).ok_or("no core object")?;
        let list = cameras(&game.image, core)?;
        let names: Vec<&str> = list.iter().map(|(_, name)| name.as_str()).collect();
        log!("seats: the game's cameras: {names:?}");
        let cabs = cab_cameras(&list);
        if cabs.is_empty() {
            return Err("no cab camera among them".into());
        }
        let mut vtables: Vec<usize> = Vec::new();
        let mut update = None;
        for &camera in &cabs {
            let vtable = read::<usize>(camera).filter(|&v| game.image.in_constants(v)).ok_or("no vtable")?;
            let its = read::<usize>(vtable + UPDATE_SLOT * 8).filter(|&f| game.image.in_code(f)).ok_or("no update")?;
            if update.is_some_and(|u| u != its) {
                return Err(format!("the {} cab cameras update apart", cabs.len()));
            }
            update = Some(its);
            if !vtables.contains(&vtable) {
                vtables.push(vtable);
            }
        }
        let update = update.ok_or("no update")?;
        for (slot, &vtable) in VTABLES.iter().zip(vtables.iter().take(CABS)) {
            slot.store(vtable, Ordering::Release);
        }
        crate::hooks::hook_now(update, update_detour as *mut c_void, &ORIGINAL, "the cab camera's update")?;
        log!(
            "seats: {} cab camera(s) {cabs:#x?} ({}), {} vtable(s), the update hooked",
            cabs.len(),
            super::memory::class_name(&game.image, cabs[0]).unwrap_or_default(),
            vtables.len()
        );
        Ok(())
    }
}

// ---- The seats, frame by frame ----

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Hook {
    NotYet { tries: u32 },
    On,
    Off,
}

struct Seats {
    /// The seat sat on (or being gone to).
    seat: Seat,
    glide: Option<Glide>,
    /// Where the eyes are now, from the driver's default head (the truck's space).
    offset: [f64; 3],
    hook: Hook,
    next_try: Option<Instant>,
    /// The seat looked at (its balloon, the key), and frames in a row the camera didn't go where it should.
    looked: Option<Seat>,
    misses: u32,
    /// The key pressed for a change: kept from the game till let go.
    swallow: bool,
    /// The same for the key that sleeps on the bed.
    swallow_sleep: bool,
    last: Option<Instant>,
    /// The moves the hook made, last logged; whether the drawn camera not known was logged.
    logged_moves: u32,
    logged_unknown: bool,
}

static SEATS: Mutex<Seats> = Mutex::new(Seats {
    seat: Seat::Driver,
    glide: None,
    offset: [0.0; 3],
    hook: Hook::NotYet { tries: 0 },
    next_try: None,
    looked: None,
    misses: 0,
    swallow: false,
    swallow_sleep: false,
    last: None,
    logged_moves: 0,
    logged_unknown: false,
});

/// The key kept from the game now (a virtual key, and its scan code; 0: none).
static TAKING: AtomicU32 = AtomicU32::new(0);
static TAKING_SCANCODE: AtomicU32 = AtomicU32::new(0);
static WAS_DOWN: AtomicBool = AtomicBool::new(false);
/// Enter, that sleeps on the bed (owner 2026-12-28; not the seat key: a seat may be looked at from there): kept from
/// the game while it would, or held after.
static TAKING_ENTER: AtomicBool = AtomicBool::new(false);
static ENTER_WAS_DOWN: AtomicBool = AtomicBool::new(false);
const ENTER: u32 = VK_RETURN.0 as u32;
const ENTER_SCANCODE: u32 = 0x1c;

/// The app's choices (the defaults until it says; off without it).
fn config() -> Option<CabSeats> {
    crate::bridge::host_alive()
        .then(crate::bridge::get)
        .flatten()
        .map(|b| CabSeats::unpack(b.host.cab_seats.load(Ordering::Acquire)))
}

fn lock() -> std::sync::MutexGuard<'static, Seats> {
    SEATS.lock().unwrap_or_else(|e| e.into_inner())
}

/// Whether the player is currently sitting on the passenger seat, on the bed, or gliding between cab seats.
static OTHER_SEAT: AtomicBool = AtomicBool::new(false);
/// Current cab-space offset from the driver's default head when sitting on another seat/bed (f32 bits).
static SEAT_OFFSET: [AtomicU32; 3] = [const { AtomicU32::new(0) }; 3];

pub fn on_other_seat() -> bool {
    OTHER_SEAT.load(Ordering::Relaxed)
}

pub fn offset() -> [f32; 3] {
    SEAT_OFFSET.each_ref().map(|s| f32::from_bits(s.load(Ordering::Relaxed)))
}

/// Whether getting in by the passenger's door is on (the app's setting, the seats on, the cab camera not given up).
pub(super) fn passenger_door() -> bool {
    config().is_some_and(|c| c.enabled && c.passenger_door) && lock().hook != Hook::Off
}

/// Sat down having come in by `door` (`character`'s climb in): the cab camera there from its first frame.
pub(super) fn sit(door: Door) {
    let mut s = lock();
    let lay = nudged(layout(crate::telemetry::head_default(), None));
    let seat = match door {
        Door::Passenger if s.hook != Hook::Off && lay.passenger.is_some() => Seat::Passenger,
        _ => Seat::Driver,
    };
    s.seat = seat;
    s.glide = None;
    s.looked = None;
    s.misses = 0;
    s.offset = lay.place(seat).map_or([0.0; 3], |at| sub(at, lay.driver));
    let truck = crate::telemetry::truck();
    publish(&s, &truck);
    log!("seats: sat on the {seat:?} seat");
}

/// The way out of the cab (`character::start`): by the door of the seat sat on (the bed by the driver's), and from
/// where the eyes are when that isn't the door's seat (world metres).
pub(super) fn way_out(truck: &Truck) -> (Door, Option<[f64; 3]>) {
    let s = lock();
    let lay = layout(crate::telemetry::head_default(), None);
    let door = if s.seat == Seat::Passenger { Door::Passenger } else { Door::Driver };
    let from = (s.seat == Seat::Bed || s.glide.is_some()).then(|| world_of(truck, add(lay.driver, s.offset)));
    (door, from)
}

/// Out of the cab (walking): the cab camera back at the driver's head, for when it's drawn again.
pub(super) fn left_cab() {
    let mut s = lock();
    s.seat = Seat::Driver;
    s.glide = None;
    s.looked = None;
    s.offset = [0.0; 3];
    s.misses = 0;
    publish(&s, &crate::telemetry::truck());
    set_taking(0);
}

/// Whether the game is kept from `key` (a virtual key): the seat key, while a seat is looked at or it's held after.
pub fn takes(key: u32) -> bool {
    let taking = TAKING.load(Ordering::Acquire);
    (taking != 0 && taking == key) || (key == ENTER && TAKING_ENTER.load(Ordering::Acquire))
}

/// The same for DirectInput's keyboard (a scan code).
pub fn takes_scancode(scancode: u32) -> bool {
    let taking = TAKING_SCANCODE.load(Ordering::Acquire);
    (taking != 0 && taking == scancode) || (scancode == ENTER_SCANCODE && TAKING_ENTER.load(Ordering::Acquire))
}

fn set_taking(key: u32) {
    // SAFETY: a plain query, no pointers.
    let scancode = if key == 0 { 0 } else { unsafe { MapVirtualKeyW(key, MAPVK_VK_TO_VSC) } };
    TAKING.store(key, Ordering::Release);
    TAKING_SCANCODE.store(scancode, Ordering::Release);
}

/// The key hint for the bar at the screen's bottom (`prompts`): the seat key, looking at a seat with its balloon
/// hidden in the app.
pub(super) fn hint() -> Option<u32> {
    let cfg = config()?;
    (!cfg.bubble && lock().looked.is_some()).then_some(cfg.key)
}

/// What the hook adds and where the head is, for the next updates.
fn publish(s: &Seats, truck: &Truck) {
    OTHER_SEAT.store(s.hook == Hook::On && (s.seat != Seat::Driver || s.glide.is_some()), Ordering::Relaxed);
    let cab_off = if s.hook == Hook::On { s.offset } else { [0.0; 3] };
    for (slot, value) in SEAT_OFFSET.iter().zip(cab_off) {
        slot.store((value as f32).to_bits(), Ordering::Relaxed);
    }
    let delta = if s.hook == Hook::On { turned(truck, s.offset) } else { [0.0; 3] };
    for (slot, value) in DELTA.iter().zip(delta) {
        slot.store((value as f32).to_bits(), Ordering::Release);
    }
    // The seat sat on, for the cab's sound and the speakers' dots (`PluginBlock::seat_offset`).
    if let Some(bridge) = crate::bridge::get() {
        let offset = if s.hook == Hook::On { s.offset } else { [0.0; 3] };
        for (slot, value) in bridge.plugin.seat_offset.iter().zip(offset) {
            slot.store((value as f32).to_bits(), Ordering::Release);
        }
    }
    let at = world_of(truck, truck.head.map(f64::from));
    let when = Instant::now();
    let mut head = HEAD.lock().unwrap_or_else(|e| e.into_inner());
    let velocity = head
        .map(|last| (last, when.saturating_duration_since(last.when).as_secs_f64()))
        .filter(|&(_, secs)| (0.004..0.5).contains(&secs))
        .map_or([0.0; 3], |(last, secs)| std::array::from_fn(|i| (at[i] - last.at[i]) / secs));
    // Not a jump (a new truck, a teleport) taken for speed.
    let velocity = if length(velocity) < 60.0 { velocity } else { [0.0; 3] };
    *head = Some(HeadAt { at, when, velocity });
}

/// Once a frame, at its end, on the game's main thread (`character::on_frame_end`): the cab camera's hook, the
/// change under way, the seat looked at and its key, the balloon.
pub(super) fn frame(state: &mut State, shown: bool, paused: bool) {
    let truck = crate::telemetry::truck();
    let cfg = config();
    // Convoy allowed (owner 2026-12-20); TruckersMP still refused.
    let blocked = crate::truckersmp::loaded() || under_truckersmp();
    let on = cfg.is_some_and(|c| c.enabled) && !blocked;
    let cfg = cfg.unwrap_or_default();
    let out_of_cab = state.walking.is_some() || state.switching.is_some();
    let now = Instant::now();
    let mut s = lock();
    let dt = s.last.map_or(0.0, |last| now.duration_since(last).as_secs_f64().min(0.1));
    s.last = Some(now);
    let lay = nudged(layout(crate::telemetry::head_default(), cfg.bed.then_some(cfg.bed_distance)));

    // Off (the app's setting, TruckersMP, multiplayer): back on the driver's seat at once.
    if !on {
        if s.seat != Seat::Driver || s.glide.is_some() || s.offset != [0.0; 3] {
            log!("seats: back on the driver's seat (changing seats is off)");
            s.seat = Seat::Driver;
            s.glide = None;
            s.offset = [0.0; 3];
        }
        s.looked = None;
        publish(&s, &truck);
        drop(s);
        crate::seat_bubble::set(None);
        set_taking(0);
        TAKING_ENTER.store(false, Ordering::Release);
        crate::needs::wake();
        return;
    }

    let drawn = crate::camera::position().map(|p| p.map(f64::from));
    if drawn.is_none() && !s.logged_unknown {
        s.logged_unknown = true;
        log!("seats: the drawn camera isn't known (camera.rs): the cab's camera can't be told, no changing seats");
    }
    let head = world_of(&truck, truck.head.map(f64::from));
    // Moving, the drawn camera and the SDK's truck can be a frame apart: a little more room for that.
    let room = AT_SEAT + f64::from(truck.speed.abs()) * 0.04;
    let at_head = drawn.is_some_and(|d| length(sub(d, head)) < room);

    // The cab camera's hook, looked for with the cab's camera drawn (it's there then).
    if let Hook::NotYet { tries } = s.hook
        && !out_of_cab
        && !paused
        && at_head
        && s.next_try.is_none_or(|next| now >= next)
    {
        // SAFETY: on the game's main thread, at the end of a frame: the game's code read as it lies.
        state.game.get_or_insert_with(|| unsafe { super::locate() });
        let found = match state.game.as_ref() {
            // SAFETY: as above, with what `locate` found.
            Some(Some(game)) => unsafe { install(game) },
            _ => Err("the game's code isn't the version MaxDevMod knows".into()),
        };
        s.hook = match found {
            Ok(()) => Hook::On,
            Err(why) if tries + 1 >= TRIES => {
                log!("seats: changing seats off, the cab camera not found: {why}");
                Hook::Off
            }
            Err(why) => {
                log!("seats: the cab camera not found yet ({why}), again in {}s", RETRY.as_secs());
                Hook::NotYet { tries: tries + 1 }
            }
        };
        s.next_try = Some(now + RETRY);
    }

    // A seat gone from the choices (the bed turned off), or the truck moving off the driver's: back there.
    let lost = lay.place(s.seat).is_none();
    // (Moving is fine where the app says so: driving from any seat.)
    let moving = truck.speed.abs() > MOVING && !cfg.while_moving;
    if s.seat != Seat::Driver && (lost || moving) && s.hook == Hook::On && !out_of_cab {
        let from = add(lay.driver, s.offset);
        s.glide = Some(Glide::new(from, lay.driver_seat()));
        s.seat = Seat::Driver;
        log!("seats: back to the driver's seat ({})", if moving { "the truck moved" } else { "that seat is off" });
    }

    // Asleep on the bed: up again as the eyes open; off it before that, awake at once.
    let asleep = crate::needs::asleep();
    if asleep && s.seat != Seat::Bed {
        crate::needs::wake();
    } else if s.seat == Seat::Bed && s.glide.is_none() && crate::needs::getting_up() {
        s.glide = Some(Glide::new(add(lay.driver, s.offset), lay.driver_seat()));
        s.seat = Seat::Driver;
        log!("seats: slept, up and back to the driver's seat");
    }

    // The change under way.
    if !paused && let Some(mut glide) = s.glide {
        let (at, done) = glide.go(dt);
        s.offset = sub(at, lay.driver);
        s.glide = (!done).then_some(glide);
        if done {
            log!("seats: on the {:?} seat", s.seat);
        }
    } else if s.glide.is_none() {
        s.offset = lay.place(s.seat).map_or([0.0; 3], |at| sub(at, lay.driver));
    }
    if s.hook != Hook::On {
        s.offset = [0.0; 3];
        s.seat = Seat::Driver;
        s.glide = None;
    }
    publish(&s, &truck);

    // Proved: away from the driver's seat, the drawn camera there. At the driver's head instead, it didn't move.
    let expected = add(head, turned(&truck, s.offset));
    let at_seat = drawn.is_some_and(|d| length(sub(d, expected)) < room);
    let away = length(s.offset) > MOVED;
    // Told only nearly stopped (moving, the room above could take the seat for the head).
    let still = truck.speed.abs() <= MOVING;
    if s.hook == Hook::On && !out_of_cab && !paused && away && still {
        if drawn.is_some_and(|d| length(sub(d, head)) < AT_SEAT) {
            s.misses += 1;
            if s.misses >= MISSES {
                log!(
                    "seats: changing seats off: the cab camera stayed at the driver's head ({} moves made)",
                    MOVES.load(Ordering::Relaxed)
                );
                s.hook = Hook::Off;
                s.seat = Seat::Driver;
                s.glide = None;
                s.offset = [0.0; 3];
                publish(&s, &truck);
            }
        } else if at_seat {
            s.misses = 0;
        }
    }
    let moves = MOVES.load(Ordering::Relaxed);
    if moves > 0 && s.logged_moves == 0 {
        log!("seats: the cab camera moved to the seat (the hook works)");
        s.logged_moves = moves;
    }

    // The seat looked at, its balloon and its key: the cab's camera drawn where the seat is, the truck stopped,
    // nothing else taking the keys or the mouse.
    let in_cab = !out_of_cab && if s.offset == [0.0; 3] { at_head } else { at_seat };
    let can = s.hook == Hook::On
        && in_cab
        && s.glide.is_none()
        && shown
        && !paused
        && (cfg.while_moving || truck.speed.abs() <= STOPPED)
        && state.cab_settle.is_none()
        && !crate::bridge::phone_out()
        && !crate::bridge::paper_out()
        && !crate::input::interaction_active()
        && !asleep;
    let eye = add(add(lay.driver, s.offset), sub(truck.head.map(f64::from), lay.driver));
    let (heading, pitch) = crate::telemetry::head_look();
    let dir = look_dir(heading, pitch);
    // The other players' names seen from the cab.
    if in_cab && let Some(at) = drawn {
        crate::name_tags::camera(at, turned(&truck, dir), crate::seat_bubble::fov_y());
    }
    let looked = if can { looked_at(&lay, eye, dir, s.seat, s.looked) } else { None };
    s.looked = looked.map(|(seat, _)| seat);
    let key = cfg.key;
    let down = shown && super::really_down(VIRTUAL_KEY(key as u16));
    let pressed = crate::input::newly_down(&WAS_DOWN, down);
    if pressed && let Some(to) = s.looked {
        let from = add(lay.driver, s.offset);
        if let Some(place) = lay.place(to) {
            s.glide = Some(Glide::new(from, place));
            log!("seats: to the {to:?} seat (from the {:?} one)", s.seat);
            s.seat = to;
            s.swallow = true;
            s.looked = None;
        }
    }
    if !down {
        s.swallow = false;
    }
    // Sleeping, lying on the bed with the truck stopped.
    let can_sleep = can
        && s.seat == Seat::Bed
        && s.glide.is_none()
        && truck.speed.abs() <= STOPPED
        && crate::needs::sleepy_enough();
    let enter = shown && super::really_down(VK_RETURN);
    if crate::input::newly_down(&ENTER_WAS_DOWN, enter) && can_sleep {
        log!("seats: sleeping on the bed");
        crate::needs::sleep();
        s.swallow_sleep = true;
    }
    if !enter {
        s.swallow_sleep = false;
    }
    TAKING_ENTER.store(can_sleep || asleep || s.swallow_sleep, Ordering::Release);
    set_taking(if s.looked.is_some() || s.swallow { key } else { 0 });

    let bubble = looked.filter(|_| cfg.bubble && s.looked.is_some()).map(|(seat, aim)| crate::seat_bubble::Shown {
        seat,
        sleep: false,
        at: sub(add(aim, [0.0, crate::seat_bubble::OVER_SEAT, 0.0]), eye),
        dir,
        key: crate::hints::key_name(key),
        language: super::language().to_owned(),
    });
    // The bed's own, always in the middle of the look.
    let bubble = bubble.or_else(|| {
        (can_sleep && !s.swallow_sleep).then(|| crate::seat_bubble::Shown {
            seat: Seat::Bed,
            sleep: true,
            at: dir,
            dir,
            key: "Enter".to_owned(),
            language: super::language().to_owned(),
        })
    });
    drop(s);
    crate::seat_bubble::set(bubble);
}

#[cfg(test)]
mod tests {
    #[test]
    fn finds_both_cab_cameras_of_ets2_1_62() {
        let list: Vec<(usize, String)> = [
            "debug_camera",
            "vehicle_behind_rotation_camera",
            "vehicle_interior_camera",
            "vehicle_bumper_camera",
            "vehicle_interior_camera",
            "vehicle_cabin_camera",
        ]
        .iter()
        .enumerate()
        .map(|(i, n)| (0x100 + i, n.to_string()))
        .collect();
        assert_eq!(super::cab_cameras(&list), vec![0x102, 0x104]);
        let older = vec![(1, "interior_camera".to_string()), (2, "vehicle_interior_camera".to_string())];
        assert_eq!(super::cab_cameras(&older), vec![1]);
        assert!(super::cab_cameras(&[(1, "debug_camera".to_string())]).is_empty());
    }

    #[test]
    fn each_cab_camera_keeps_what_was_added_to_it() {
        let mut slots = [(0, [0.0; 3]); super::CABS];
        super::slot_of(&mut slots, 7).1 = [1.0, 0.0, 0.0];
        assert_eq!(super::slot_of(&mut slots, 9).1, [0.0; 3]);
        assert_eq!(super::slot_of(&mut slots, 7).1, [1.0, 0.0, 0.0]);
    }

    use super::*;

    fn truck(heading: f32) -> Truck {
        Truck {
            position: [100.0, 10.0, 200.0],
            heading,
            speed: 0.0,
            pitch: 0.0,
            roll: 0.0,
            parking_brake: true,
            multiplayer: false,
            head: [-0.6, 2.5, -1.8],
        }
    }

    #[test]
    fn the_passengers_seat_is_across_the_cab_and_the_bed_behind_in_the_middle() {
        let lay = layout([-0.6, 2.5, -1.8], Some(100));
        assert!(length(sub(lay.passenger.unwrap(), [0.6, 2.5, -1.8])) < 1e-6);
        let bed = lay.bed.unwrap();
        assert!(length(sub(bed, [0.0, 2.38, -0.8])) < 1e-6, "{bed:?}");
        // No bed chosen, and a cab with its seat in the middle: neither.
        let middle = layout([0.05, 2.5, -1.8], None);
        assert_eq!((middle.passenger, middle.bed), (None, None));
    }

    #[test]
    fn the_bed_is_found_turned_round_to_the_passengers_side_not_only_straight_behind() {
        // A left-hand drive cab: the driver's head on the left, the bed across the back.
        let lay = layout([-0.55, 2.5, -1.8], Some(100));
        let eye = lay.driver;
        // Looking over the right shoulder (a third of a turn) and down, at the bed's end behind the passenger.
        let dir = look_dir(-0.34, -0.06);
        let (seat, at) = looked_at(&lay, eye, dir, Seat::Driver, None).expect("the bed");
        assert_eq!(seat, Seat::Bed);
        assert!(at[0] > 0.3, "{at:?}");
        // The balloon points at the bed's top, under the eyes.
        assert!((at[1] - (2.5 - BED_TOP_DOWN)).abs() < 1e-9);
    }

    #[test]
    fn a_seats_balloon_points_at_its_backrest_not_over_the_head() {
        let lay = layout([-0.6, 2.5, -1.8], None);
        let (aim, _) = lay.aim(Seat::Passenger).unwrap();
        assert!((aim[1] - (2.5 - SEAT_AIM_DOWN)).abs() < 1e-9);
    }

    #[test]
    fn a_look_goes_ahead_left_up_and_back_as_the_sdk_turns_it() {
        let near = |a: [f64; 3], b: [f64; 3]| length(sub(a, b)) < 1e-9;
        assert!(near(look_dir(0.0, 0.0), [0.0, 0.0, -1.0]));
        assert!(near(look_dir(0.25, 0.0), [-1.0, 0.0, 0.0]));
        assert!(near(look_dir(-0.25, 0.0), [1.0, 0.0, 0.0]));
        assert!(near(look_dir(0.5, 0.0), [0.0, 0.0, 1.0]));
        assert!(near(look_dir(0.0, 0.25), [0.0, 1.0, 0.0]));
    }

    #[test]
    fn looking_at_the_passengers_seat_picks_it_and_only_it() {
        let lay = layout([-0.6, 2.5, -1.8], Some(100));
        let eye = lay.driver;
        // Straight at its backrest, from the driver's seat.
        let aim = lay.aim(Seat::Passenger).unwrap().0;
        let to = sub(aim, eye);
        let dir = to.map(|v| v / length(to));
        let seat = |l: Option<(Seat, [f64; 3])>| l.map(|(s, _)| s);
        assert_eq!(looked_at(&lay, eye, dir, Seat::Driver, None), Some((Seat::Passenger, aim)));
        // Ahead, at the road: none. At the bed behind: the bed.
        assert_eq!(looked_at(&lay, eye, look_dir(0.0, 0.0), Seat::Driver, None), None);
        let (left, right) = lay.aim(Seat::Bed).unwrap();
        let middle: [f64; 3] = std::array::from_fn(|i| (left[i] + right[i]) / 2.0);
        let to_bed = sub(middle, eye);
        assert_eq!(seat(looked_at(&lay, eye, to_bed.map(|v| v / length(to_bed)), Seat::Driver, None)), Some(Seat::Bed));
        // From the passenger's seat, looking at it does nothing (sat there); the driver's is looked at.
        let back = sub(lay.aim(Seat::Driver).unwrap().0, aim);
        let pass = [0.6, 2.5, -1.8];
        let looked = looked_at(&lay, pass, back.map(|v| v / length(back)), Seat::Passenger, None);
        assert_eq!(seat(looked), Some(Seat::Driver));
        assert_eq!(looked_at(&lay, pass, look_dir(0.0, -0.05), Seat::Passenger, None), None);
    }

    #[test]
    fn the_seat_looked_at_is_kept_a_little_past_where_it_was_found() {
        let lay = layout([-0.6, 2.5, -1.8], None);
        let eye = lay.driver;
        let aim = lay.aim(Seat::Passenger).unwrap().0;
        let far = length(sub(aim, eye));
        let limit = AIM_RADIUS.atan2(far).clamp(AIM_LEAST, AIM_MOST);
        // Turned a little past the limit, about the vertical.
        let base = sub(aim, eye);
        let turn = limit + AIM_KEEP / 2.0;
        let (s, c) = turn.sin_cos();
        let dir = [base[0] * c + base[2] * s, base[1], -base[0] * s + base[2] * c];
        let dir = dir.map(|v| v / length(dir));
        assert_eq!(looked_at(&lay, eye, dir, Seat::Driver, None), None);
        let kept = looked_at(&lay, eye, dir, Seat::Driver, Some(Seat::Passenger));
        assert_eq!(kept.map(|(s, _)| s), Some(Seat::Passenger));
    }

    #[test]
    fn a_change_glides_from_seat_to_seat_low_and_behind_the_dashboard_and_ends_there() {
        let lay = layout([-0.6, 2.5, -1.8], Some(100));
        let (from, to) = (lay.driver, lay.passenger.unwrap());
        let mut glide = Glide::new(from, to);
        assert!((0.6..=1.3).contains(&glide.secs));
        let (first, done) = glide.go(0.0);
        assert!(!done && length(sub(first, from)) < 1e-9);
        let (mut lowest, mut back, mut steps) = (f64::MAX, f64::MIN, 0);
        let mut last = first;
        loop {
            let (at, done) = glide.go(1.0 / 60.0);
            // Never a jump: at most a few centimetres a frame.
            assert!(length(sub(at, last)) < 0.06, "{at:?} {last:?}");
            lowest = lowest.min(at[1]);
            back = back.max(at[2]);
            last = at;
            steps += 1;
            if done {
                break;
            }
        }
        assert!(length(sub(last, to)) < 1e-9 && steps < 90);
        assert!(lowest < from[1] && back > from[2]);
    }

    #[test]
    fn a_place_in_the_truck_turns_with_it() {
        let near = |a: [f64; 3], b: [f64; 3]| length(sub(a, b)) < 1e-9;
        // Facing north: as it is. A quarter turn left (heading 0.25): its right (+x) is the world's -z.
        assert!(near(turned(&truck(0.0), [1.0, 2.0, 3.0]), [1.0, 2.0, 3.0]));
        assert!(near(turned(&truck(0.25), [1.0, 0.0, 0.0]), [0.0, 0.0, -1.0]));
        // As `character::in_truck` has it, without pitch and roll.
        let t = truck(0.13);
        let a = super::super::in_truck(&t, [0.4, 1.0, -2.0]);
        assert!(near(world_of(&t, [0.4, 1.0, -2.0]), a));
        // Nose up (pitch +): a place ahead (-z) goes up.
        let up = Truck { pitch: 0.05, ..truck(0.0) };
        assert!(turned(&up, [0.0, 0.0, -2.0])[1] > 0.5);
    }
}
