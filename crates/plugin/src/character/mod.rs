//! Modo Personagem, test build (path 1 in docs/personagem/INVESTIGACAO.md): walking about on foot with the game's
//! own walking camera (`walking_camera`, the one its truck-configuration scenes use), on a key, single player only.
//!
//! F8, with the truck stopped on its parking brake: camera 0 (the game's `debug_camera`, `g_developer`) is put on
//! screen first if it isn't (its key, 0, given to the game's window as the player's presses are); then the plugin
//! makes a walking camera as the configuration scene does (the game's factory, then its start,
//! given the road's physics world instead of the scene's, which makes its capsule body there), standing outside
//! the driver's door, and switches the game's input to it (the camera's own "activate"). Then, each frame, it
//! steps the walking camera (its own update: its body on the ground) and puts camera 0 where it is, so the game
//! draws the world from there. Camera 0 keeps the mouse (the view turns with it); the walking camera is turned
//! where camera 0 looks before each step, so walking goes where the player looks. The walking keys (W, A, S, D,
//! Shift, Space, Ctrl) are kept from the game meanwhile (`keyboard`, `input`), so the truck neither steers,
//! speeds up nor brakes with them, and are given to the walking camera's own controls instead (each control's
//! state: 2 while its key is down). The camera keys (1 to 9, 0) are kept from the game too: another camera would
//! end walking. F8 again by the driver's door (or held two seconds anywhere, or the truck
//! moving) gives the input back as it was, lets the walking camera go and goes back to the cab (the camera 1 key). The mouse turns the view slower than the game's
//! while walking (`input` scales it: the app's setting, 50% at first; `-` and `=` while walking take it down and
//! up, kept by the app). Only with the Modo Personagem on in the app (its Personagem page; off by default).
//!
//! Every piece is found by the shape of the game's code, as `navigation` does: the configuration scene's call
//! sequence (factory, start, smart-pointer assignment), the game creating its road physics world (the system's
//! and the world's offsets in its core object), and the core object's global. The cameras are told by their
//! class names (each object's `get_class`, the game's own class descriptors). Anything not found, not as
//! described, or under TruckersMP, and nothing is done; the log says why. Worked out on ETS2 1.61.1.9; the same
//! shapes are in ATS 1.62.
//!
//! Placements (`core_camera` + 0x40) are the game's: local x, y, z (floats) in a 512 m sector, the sector's x
//! and z (two i16), then a rotation quaternion (w, x, y, z).

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, Ordering};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, MAPVK_VK_TO_VSC, MAPVK_VSC_TO_VK, MapVirtualKeyW, VIRTUAL_KEY, VK_CONTROL, VK_F8, VK_LCONTROL,
    VK_LSHIFT, VK_OEM_MINUS, VK_OEM_PLUS, VK_RCONTROL, VK_RSHIFT, VK_SHIFT, VK_SPACE,
};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_KEYDOWN, WM_KEYUP};

use westplay_shared::{CHARACTER_PEOPLE, CHARACTER_SENSITIVITY};

use crate::log;
use crate::navigation::Image;

mod closing;
pub(crate) mod animation;
pub(crate) mod behavior;
pub(crate) mod climb;
pub(crate) mod driver;
pub(crate) mod freight;
mod inspection;
mod cranks;
mod cranks_table;
mod legs;
mod meter;
mod notice;
pub(crate) mod person;
mod probe;
mod remote;
mod remote_doing;
mod seat_probe;
mod hose_end;
pub(crate) mod refuel;
pub(crate) mod seats;
mod hotel;
mod marked;
mod indoors;
mod room;
mod shop_stock;
mod shop;
mod pump_marks;
mod station;
pub(crate) mod body_sounds;
mod habits;
mod meals;
mod smoke_table;
pub(crate) mod steps;

pub(crate) use refuel::at_wash_notice;
pub(crate) use steps::{BrakeSound, air_hose_click, air_hose_loop, brake as brake_sound, brake_loop, flashlight_click, radio_beep, radio_click, radio_static, wash_loop};

mod memory;
pub(crate) mod prompts;

use memory::*;
use prompts::publish_hints;

const CONTROL_KEYS: [(u16, u32); 7] = [
    (b'W' as u16, 0x11),
    (b'S' as u16, 0x1f),
    (b'A' as u16, 0x1e),
    (b'D' as u16, 0x20),
    (VK_LSHIFT.0, 0x2a),
    (VK_SPACE.0, 0x39),
    (VK_LCONTROL.0, 0x1d),
];

/// Where a person's eyes are over the ground, and how far out of the cab the door's outside is.
const EYE_HEIGHT: f64 = 1.8;
const DOOR_OUT: f32 = 1.0;
/// How far ahead of the driver's head the door's step is (metres; owner 2026-11-05: 0.3 behind it, the climb
/// started "too far back", behind the door).
const DOOR_AHEAD: f32 = 0.25;
/// How near the driver's door (along the ground, metres) F8 gets the player back in the cab; and how long F8 held
/// gets them back from anywhere.
const DOOR_REACH: f64 = 1.5;
const HOLD_TO_LEAVE: std::time::Duration = std::time::Duration::from_secs(2);
/// The truck counts as stopped under this speed (m/s), and walking ends past this one.
const STOPPED: f32 = 0.2;
const MOVING: f32 = 1.0;


struct Walking {
    /// Measurements for the walk's timing, in the log only (`meter`: TRANSICOES.md 7.7, test B).
    meter: meter::Meter,
    /// The walking camera (held as a smart pointer of the game's: one reference).
    camera: *mut u8,
    /// Camera 0, put where the walking camera is.
    debug: *mut u8,
    input: Input,
    last: Instant,
    /// Frames in a row camera 0 wasn't the one drawn.
    away: u32,
    /// The capsule's body and its physics system, if it was put on the no-vehicle layer; and the second shape
    /// bumping into the truck.
    body: Option<(*mut u8, *mut u8)>,
    bump: Option<*mut u8>,
    /// The third shape, bumping into the traffic (`TRAFFIC_LAYER`).
    traffic: Option<*mut u8>,
    /// The fourth, bumping into the truck's cab (`CAB_LAYER`): the bonnet of a truck with one.
    cab: Option<*mut u8>,
    /// The game's person on the player's feet (third person), and whether the camera is behind them.
    person: Option<person::Body>,
    third_person: bool,
    /// How far out the third-person camera is, of the way to where it would be (0..1): in at once where a thing is
    /// in the way, back out slowly (`CAMERA_BACK`).
    camera_reach: f64,
    /// The third-person camera's distance now (metres), easing to the one chosen with the mouse wheel
    /// (`ZOOM_CHOSEN_MM`); 0 until the first frame behind.
    zoom: f64,
    /// Climbing in from behind the person: the camera reached their eyes, the body to be hidden.
    hide_body: bool,
    /// Where the body faces (radians, as the walking camera keeps its heading), and where the player was last
    /// frame (to turn the body where they walk).
    body_yaw: f32,
    /// How fast the body is turning (radians a second) and how far it leans into the turn (radians, left positive):
    /// it eases into a turn and out of it, as a person does, not at one speed from start to end (owner 2026-12-06:
    /// "too robotic"; `docs/personagem/TRANSICOES.md` §8).
    turn_rate: f32,
    lean: f32,
    last_at: Option<[f64; 3]>,
    /// Where the player looks: heading (radians, 0..2π, as `yaw_of` reads one) and pitch (radians, up positive).
    look_yaw: f32,
    look_pitch: f32,
    /// The steps' clock in first person, where no animation is drawn (seconds of the one that would be: `Gait`),
    /// and the animation the last frame's steps were looked for in and how far it had played (`person::Body::steps`);
    /// and whether their speed is kept to a person's (the capsule's velocity virtuals as known).
    step_clock: f32,
    last_steps: Option<(u8, f32)>,
    /// Walking (not standing) as the person is shown, and how long the player has gone otherwise (seconds).
    moving: bool,
    flip_for: f32,
    /// Whether this walk was begun with the move keys (then letting them all go stops it at once).
    by_keys: bool,
    /// How much longer running is kept after Shift is let go on the move (seconds: `RUN_HOLD`).
    run_hold: f32,
    /// The capsule's limit now, easing to the pace's (m/s: `PACE_EASE`).
    pace_limit: f32,
    /// Whether it's growing with the first step from standing (`person::Go`).
    setting_off: bool,
    /// Whether the player was running the last frame they went on (`ran`: kept stopping).
    ran: bool,
    /// Space pressed, the jump waiting for its animation's take-off (`person::Body::taking_off`).
    jump_pending: bool,
    /// When the physics' jump left the ground (for the log), and how far down the eyes are crouching (metres).
    left_at: Option<Instant>,
    crouch_depth: f32,
    /// Where the body was put, while it isn't under the player's own place (at the trailer's crank, at the tank, sitting):
    /// for the others in the multiplayer.
    apart: Option<[f64; 3]>,
    /// Crouched, for the others in the multiplayer (`DOING_CROUCHED`).
    crouches: bool,
    /// Crouching in first person, how far the body is moved back and to its left (metres): the crouched head goes
    /// ahead of the feet (and walking crouched, to the right), so the body goes the other way, the head under the
    /// eyes (owner 2026-11-06: walking crouched, the camera was inside the body, the arm across it).
    crouch_shift: [f32; 2],
    /// The steps of the animation walking (and whether running) last frame, and how much the eyes bob now (0..1):
    /// `bob`.
    last_gait: Option<(person::Gait, bool)>,
    bob: f32,
    /// At the trailer's crank.
    at_crank: AtCrank,
    at_tank: AtTank,
    paces: bool,
    /// The jump (the game has none, `INVESTIGACAO.md` §7.5): frames in a row the capsule hasn't moved up or down
    /// (on the ground), whether it's in the air after a jump, and whether the jump key was down last frame.
    grounded: u32,
    airborne: bool,
    /// How long the person has been carried off faster than anyone walks (seconds: run over, `RUN_OVER`), and
    /// whether this walk began after one (it lands by the truck at once, no getting out).
    pushed_for: f32,
    skip_descend: bool,
    /// In the air, whether it has been seen coming down yet: at the top of the jump the capsule is still for a
    /// frame or two, which isn't landing (owner's log 2026-11-06: "landed" 0.32 s after leaving, the top, and the
    /// animation sent to its feet down while still up: "all wrong").
    falling: bool,
    /// In a jump, the walking camera's height as it left the ground: the third-person camera stays there while in the
    /// air, so the person is seen going up (owner's video, 2026-11-06: the camera went up with her, so on screen she
    /// didn't; her legs drawn up in the air looked like a crouch on the ground, then the landing's, "two animations").
    jump_ground: Option<f64>,
    jump_was_down: bool,
    /// Climbing back into the cab (first person, the camera only), after the walk key at the door.
    climb: Option<climb::Climb>,
    /// Getting out of the cab (first person, the camera only), before walking: `climb::Climb::out`.
    descend: Option<climb::Climb>,
    /// The flashlight in the player's hand, while it's on.
    flashlight: Option<person::Person>,
    /// The pump's nozzle on its own (`refuel`): in the tank, or by a person who isn't shown holding it; and its hose.
    nozzle: Option<person::Person>,
    /// The beach chair they sit on (the wheel's ninth gesture), and where the body sits on it: it stays there, whatever the view does.
    chair: Option<person::Person>,
    seat: Option<Placement>,
    /// The convenience store they're in, going into or coming out of (`room`).
    room: Option<room::Room>,
    /// In the hotel (`hotel`), if they are.
    stay: Option<hotel::Stay>,
    hose: Option<crate::pump_hose::Hose>,
    nozzle_shake: f32,
    /// Saved camera mode (third person or not) when entering 1st-person WAP pressure-wash mode (`wash_mode`).
    wash_was_third: Option<bool>,
    /// Saved camera mode when equipping the 3D tactical flashlight (`flashlight_mode`); cleared if the player manually toggles `V`.
    flashlight_was_third: Option<bool>,
    /// In first person when a gesture was asked for: shown in third, back in first once it's over. And when it was asked
    /// for, and which walking keys were down then.
    gesture_from_first: bool,
    /// Smoking and peeing, as they're seen (`habits`), and how much of the bladder has gone since the app was told.
    habits: habits::Habits,
    relieved: f32,
    /// What's in the hand eating or drinking (`meals`), and which it is (`needs::HAD_ITEMS`).
    meal: meals::Meal,
    eats: Option<usize>,
    /// A cigarette, or something to eat or drink, taken from the backpack, not yet begun: its gesture, and which it is.
    taken: Option<(Instant, usize, Option<usize>)>,
    gesture_asked: Option<Instant>,
    gesture_keys: u32,
    /// Walked on by the plugin as the arms were on their way (`GESTURE_CARRIES`).
    gesture_carried: bool,
}

// SAFETY: game objects, used only on its main thread.
unsafe impl Send for Walking {}

struct State {
    game: Option<Option<Game>>,
    walking: Option<Walking>,
    /// F8 pressed with another camera on screen: the game's camera 0 key was given it, this many frames ago;
    /// walking starts once camera 0 is drawn.
    switching: Option<u32>,
    /// A camera key given to the game, to be let go of at the next frame.
    release: Option<CameraKey>,
    /// Since when F8 is held, while walking.
    held_since: Option<Instant>,
    /// The cargo's papers and coupling by hand (`freight`), once the game has run a frame with them on.
    freight: Option<freight::Freight>,
    /// Refuelling by hand (`refuel`), once the game has run a frame with it on.
    refuel: Option<refuel::Refuel>,
    /// Weigh-station / Police Officer (Guardinha PRF) inspection system.
    inspection: Option<inspection::Inspection>,
    /// The fuel station's convenience store (`shop`), once the truck has stood at a pump.
    shop: Option<shop::Shop>,
    /// The hotel the player marked, by them.
    hotel: Option<hotel::Hotel>,
    /// Post-climb head-movement & shudder animation running in Camera 1 (after the cab interior has loaded).
    cab_settle: Option<climb::CabSettle>,
    /// Back in the cab: its camera's key pressed, watched till that camera is drawn (`CabReturn`).
    cab_return: Option<CabReturn>,
}

// SAFETY: game objects (the clerk's / officer's person), used only on its main thread.
unsafe impl Send for freight::Freight {}
unsafe impl Send for inspection::Inspection {}

/// Latest world position `[x, y, z]` of the walking character while Modo Personagem is active (`None` in cab).
static PLAYER_WORLD_POS: Mutex<Option<[f64; 3]>> = Mutex::new(None);
/// Whether the 3rd-person character body mesh is currently visible on screen (`false` in cab or 1st person / WAP mode).
static PLAYER_BODY_VISIBLE: AtomicBool = AtomicBool::new(false);

/// Returns the walking character's world position while on foot, or `None` when in the cab.
pub fn world_position() -> Option<[f64; 3]> {
    *PLAYER_WORLD_POS.lock().unwrap_or_else(|e| e.into_inner())
}

/// True ONLY when the 3rd-person character body is actually rendered on screen (never in 1st person / WAP mode).
pub fn body_visible() -> bool {
    PLAYER_BODY_VISIBLE.load(Ordering::Acquire)
}

static STATE: Mutex<State> = Mutex::new(State {
    game: None,
    walking: None,
    switching: None,
    release: None,
    held_since: None,
    freight: None,
    refuel: None,
    inspection: None,
    shop: None,
    hotel: None,
    cab_settle: None,
    cab_return: None,
});
/// On foot, held where they stand (signing the cargo's papers, coupling the trailer): the walking keys as let go.
static HELD_STILL: AtomicBool = AtomicBool::new(false);
/// On foot, down on a knee whatever the crouch key (coupling the trailer at the fifth wheel).
static KNEELING: AtomicBool = AtomicBool::new(false);
/// On foot, working with the hands at something low in front (coupling and uncoupling the trailer by hand): the
/// person's own `work` animation, where they have one (`person::Body`), else the crouch.
static WORKING: AtomicBool = AtomicBool::new(false);
/// On foot, the trailer's legs to crank (`freight`), up or down, and how far (turns, an `f32`'s bits)…
static CRANKING: AtomicBool = AtomicBool::new(false);
static CRANK_UP: AtomicBool = AtomicBool::new(false);
static CRANK_TURNED: AtomicU32 = AtomicU32::new(0);
/// …and of the person (`person::place`): whether they have the animation, are at it, and have the crank in their hands.
static CRANKS: AtomicBool = AtomicBool::new(false);
static CRANK_BUSY: AtomicBool = AtomicBool::new(false);
static CRANK_HELD: AtomicBool = AtomicBool::new(false);

/// The wheel's gestures (`gesture_wheel`): the one asked for (-1 none) and whether the one going on is to end; and of the
/// person (`person::place`), whether they have them and are at one.
static GESTURE_ASKED: AtomicI32 = AtomicI32::new(-1);
static GESTURE_STOP: AtomicBool = AtomicBool::new(false);
/// Sitting still on the beach chair, and what's to be had there (`Gesturing::With`; -1 nothing).
static SEATED: AtomicBool = AtomicBool::new(false);
static SEAT_ASKED: AtomicI32 = AtomicI32::new(-1);
static GESTURES: AtomicBool = AtomicBool::new(false);
static GESTURE_BUSY: AtomicBool = AtomicBool::new(false);
/// Walking with one (`animation::Strolled`): the player's walking, or a walking key's down; and of the person, whether they
/// can, whether they are, whether the step goes on by itself, and whether the one they stand at can be walked with.
static GESTURE_GO: AtomicBool = AtomicBool::new(false);
static GESTURE_STROLLER: AtomicBool = AtomicBool::new(false);
static GESTURE_STROLLS: AtomicBool = AtomicBool::new(false);
static GESTURE_CARRIES: AtomicBool = AtomicBool::new(false);
static GESTURE_WALKS: AtomicBool = AtomicBool::new(false);
/// The wheel's key unless the player chose another (`gesture_key`), held (the game's garage manager, kept from it on foot with any person: owner 2026-12-24).
const GESTURE_KEY: (u16, u32) = (b'G' as u16, 0x22);
/// A gesture asked for and not begun by then (falling, something else going on): forgotten.
const GESTURE_WITHIN: std::time::Duration = std::time::Duration::from_secs(4);

/// Where the body stands at the trailer's crank for its hands to be on it (`freight`, each frame), and whether the
/// player is walked there first (the crank taken once they're there).
#[derive(Clone, Copy, Debug)]
struct CrankSpot {
    /// The world's x and z of the feet, and how high the grip's shaft is there; the heading (radians).
    feet: [f64; 2],
    shaft: f64,
    yaw: f32,
}
static CRANK_SPOT: Mutex<Option<CrankSpot>> = Mutex::new(None);
static WALK_TO_CRANK: AtomicBool = AtomicBool::new(false);
/// Walked there this slowly at most (m/s), near enough at this (metres), given up after this long, or this long hardly
/// moving (something in the way: the body goes the rest as it reaches for the crank, seconds).
const TO_CRANK_SPEED: f64 = 1.1;
const TO_CRANK_NEAR: f64 = 0.06;
const TO_CRANK_FOR: f32 = 4.0;
const TO_CRANK_STUCK: f32 = 0.35;
/// The body stands off the player's own place by at most this (metres), and up or down by this, for the crank; in and
/// out of it over this long (seconds).
const CRANK_OFF: f64 = 1.6;
const CRANK_OFF_UP: f64 = 0.06;
const CRANK_INTO: f32 = 0.7;

/// Where the player stands with the nozzle in the tank (`refuel`, each frame; none out of it): the world's x and z of the
/// feet, and the heading (radians). They walk there, and the body goes the last of it.
#[derive(Clone, Copy, Debug)]
struct TankStand {
    feet: [f64; 2],
    yaw: f32,
}
static TANK_STAND: Mutex<Option<TankStand>> = Mutex::new(None);
const TO_TANK_FOR: f32 = 2.5;
const TANK_INTO: f32 = 0.4;

/// The player at the tank: how long they've been walked to it, hardly moving, how far it was; whether they're there; how
/// far the body is into its place (0 to 1), and that place.
#[derive(Default)]
struct AtTank {
    walked: f32,
    stuck: f32,
    left: f64,
    there: bool,
    into: f32,
    stand: Option<TankStand>,
}

impl AtTank {
    /// The frame's: into the place once there, out of it after.
    fn step(&mut self, dt: f32) {
        let now = *TANK_STAND.lock().unwrap_or_else(|e| e.into_inner());
        if now.is_none() {
            (self.walked, self.stuck, self.there) = (0.0, 0.0, false);
        }
        let step = dt / TANK_INTO;
        self.into = if now.is_some() && self.there { (self.into + step).min(1.0) } else { (self.into - step).max(0.0) };
        if now.is_some() {
            self.stand = now;
        } else if self.into <= 0.0 {
            self.stand = None;
        }
    }

    /// The velocity that takes the player at `at` there (x and z), none once they are.
    fn walk(&mut self, at: [f64; 3], dt: f32) -> Option<[f32; 2]> {
        let stand = self.stand.filter(|_| !self.there)?;
        let (dx, dz) = (stand.feet[0] - at[0], stand.feet[1] - at[2]);
        let left = dx.hypot(dz);
        let slow = self.walked > 0.3 && self.left - left < 0.15 * f64::from(dt);
        self.stuck = if slow { self.stuck + dt } else { 0.0 };
        self.walked += dt;
        self.left = left;
        self.there = left <= TO_CRANK_NEAR || self.walked >= TO_TANK_FOR || self.stuck >= TO_CRANK_STUCK;
        if self.there {
            log!("character: at the tank, {left:.2} m from its place after {:.1} s", self.walked);
            return Some([0.0; 2]);
        }
        let speed = (left * 4.0).clamp(0.35, TO_CRANK_SPEED);
        Some([(dx / left * speed) as f32, (dz / left * speed) as f32])
    }

    /// How far `at` goes toward the place now (x and z).
    fn off(&self, at: [f64; 3]) -> [f64; 2] {
        let Some(stand) = self.stand else { return [0.0; 2] };
        let (dx, dz) = (stand.feet[0] - at[0], stand.feet[1] - at[2]);
        if dx.hypot(dz) > 2.5 {
            return [0.0; 2];
        }
        let into = f64::from(self.into * self.into * (3.0 - 2.0 * self.into));
        [dx * into, dz * into]
    }

    /// The body at `feet`, brought to it.
    fn body(&self, feet: Placement) -> Placement {
        let [x, y, z] = feet.world();
        let [dx, dz] = self.off([x, y, z]);
        Placement { rotation: feet.rotation, ..Placement::at([x + dx, y, z + dz], 0.0) }
    }

    /// The first-person eyes: over that body, as far ahead of it as they always are.
    fn eyes(&self, eyes: Placement) -> Placement {
        let Some(stand) = self.stand.filter(|_| self.into > 0.0) else { return eyes };
        let ahead = ahead_of(stand.yaw, FIRST_PERSON_BACK);
        let [x, y, z] = eyes.world();
        let [dx, dz] = self.off([x - ahead[0], y, z - ahead[1]]);
        Placement { rotation: eyes.rotation, ..Placement::at([x + dx, y, z + dz], 0.0) }
    }
}

/// The player at the trailer's crank: how long they've been walked to it, and hardly moving, how far it was, and how far
/// the body is into its place there (0 to 1), and that place.
#[derive(Default)]
struct AtCrank {
    walked: f32,
    stuck: f32,
    left: f64,
    into: f32,
    spot: Option<CrankSpot>,
    /// In first person, how far the view is brought to the crank (0 to 1): free to look about a little after.
    looked: f32,
}

/// In first person at the crank (owner 2026-12-24: "the camera stays to one side, the animation goes crooked"): the eyes
/// this far ahead of the feet, going along with the person's leaning by this much (their neck goes from 0.10 m behind the
/// feet to 0.31 m ahead of them in a turn, the farthest `CRANK_LEAN_AT` of a turn on), and this much lower.
const CRANK_EYES: f64 = 0.27;
const CRANK_EYES_LEAN: f64 = 0.11;
const CRANK_LEAN_AT: f64 = 0.8;
const CRANK_EYES_DOWN: f64 = 0.10;
/// Looking down at the hands (radians), brought to it in about this long (seconds), then this far to either side.
const CRANK_LOOK_DOWN: f32 = 0.95;
const CRANK_LOOK_INTO: f32 = 0.6;
const CRANK_LOOK_SIDE: f32 = 0.9;

/// Whether the walking keys are as let go: held still, or the hands still at the crank.
fn held_still() -> bool {
    HELD_STILL.load(Ordering::Acquire) || CRANK_BUSY.load(Ordering::Acquire) || gesturing()
}

/// Whether a gesture holds the player still: at one standing, or one about to begin (not one to be raised walking).
fn gesturing() -> bool {
    GESTURE_BUSY.load(Ordering::Acquire)
        || GESTURE_ASKED.load(Ordering::Acquire) >= 0 && !(asked_walking() && GESTURE_GO.load(Ordering::Acquire))
}

/// Whether the one asked for can be raised walking.
fn asked_walking() -> bool {
    usize::try_from(GESTURE_ASKED.load(Ordering::Acquire)).is_ok_and(animation::Strolled::can)
        && GESTURE_STROLLER.load(Ordering::Acquire)
}

/// Whether one is going on or about to, standing or walking.
fn at_gesture() -> bool {
    gesturing() || GESTURE_ASKED.load(Ordering::Acquire) >= 0 || GESTURE_STROLLS.load(Ordering::Acquire)
}

/// Whether the player only walks, the run key held or not: with a gesture, or about to raise one.
fn only_walks() -> bool {
    GESTURE_STROLLS.load(Ordering::Acquire) || asked_walking()
}
static WAS_DOWN: AtomicBool = AtomicBool::new(false);
static WAS_SLOWER: AtomicBool = AtomicBool::new(false);
static WAS_FASTER: AtomicBool = AtomicBool::new(false);
static WAS_VIEW: AtomicBool = AtomicBool::new(false);
static WAS_HINTS: AtomicBool = AtomicBool::new(false);
/// Whether the game was paused (its menu open) at the last frame: the phone is put away as it opens.
static WAS_PAUSED: AtomicBool = AtomicBool::new(false);
static WAS_FLASHLIGHT: AtomicBool = AtomicBool::new(false);
static WAS_WASH: AtomicBool = AtomicBool::new(false);
/// The key changing first and third person while walking (the plan's V; the game's diff lock, kept from it while
/// walking), as a virtual key and a scan code.
const VIEW_KEY: (u16, u32) = (b'V' as u16, 0x2f);
/// The key equipping / stowing the 1st-person WAP pressure washer on foot (L; truck lights, kept from the game while
/// walking at a wash site or holding the washer).
const WASH_KEY: (u16, u32) = (b'L' as u16, 0x26);
/// Run over: carried faster than this (m/s; running is 2.6) for this long (seconds), on the ground.
const CARRIED_OVER: f64 = 5.0;
const CARRIED_FOR: f32 = 0.2;
/// Or carried faster than this (m/s) with no movement key held, for this long (seconds): a slow car pushing.
const DRIFTED_OVER: f64 = 1.5;
const DRIFTED_FOR: f32 = 0.5;
/// The person run over, waiting for the screen to be black to be put back by the truck.
static RUN_OVER: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The third-person camera kept out of things (owner 2026-11-19: "when the camera comes near a thing, zoom in on the
/// person"): a ray through the game's physics from the chest (`pivot`) to where the camera would be (`full`), and the
/// camera that far along it, less `CAMERA_GAP`, at least `CAMERA_NEAREST` from the chest. In at once (never a frame
/// inside a thing), back out at `CAMERA_BACK`; starting near the chest, so getting out beside a thing it's never in
/// it. No rays (none in this game, or off after a close): out as before, at that pace.
fn pulled_in(walking: &mut Walking, pivot: [f64; 3], full: [f64; 3], dt: f32) -> [f64; 3] {
    let d = [full[0] - pivot[0], full[1] - pivot[1], full[2] - pivot[2]];
    let length = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
    if length < 0.1 {
        return full;
    }
    crate::ray::camera_ask(pivot, full);
    let nearest = (CAMERA_NEAREST / length).min(1.0);
    let allowed = match crate::ray::camera_answer() {
        Some(Some(hit)) => ((f64::from(hit) - CAMERA_GAP) / length).clamp(nearest, 1.0),
        _ => 1.0,
    };
    let reach = walking.camera_reach.max(nearest);
    walking.camera_reach = if allowed < reach { allowed } else { (reach + CAMERA_BACK * f64::from(dt) / length).min(allowed) };
    let r = walking.camera_reach;
    [pivot[0] + d[0] * r, pivot[1] + d[1] * r, pivot[2] + d[2] * r]
}

/// How far before a thing the camera stays (metres), how near the chest it may come, and how fast it goes back out
/// (metres a second).
const CAMERA_GAP: f64 = 0.3;
const CAMERA_NEAREST: f64 = 0.6;
const CAMERA_BACK: f64 = 3.0;

/// F on foot: the 3D tactical LED flashlight on or off (kept from the game while walking; completely separate from L WAP).
const FLASHLIGHT_KEY: (u16, u32) = (b'F' as u16, 0x21);
/// Whether the D3D11 tactical LED flashlight is enabled on foot (`F` key + HUD hint bar).
const FLASHLIGHT_ON: bool = true;
/// The flashlight's mover (WestPlay's mod: `westplay_setup::flashlight::MOVER`), and where it's held from the
/// eyes (metres: to the right, down, forward). Even the game's own `mover.light_flare` showed no flare in the hand
/// (owner's test, 2026-11-05): the people's spawning (`person::show_thing`) seems not to make a model's hookups.
const FLASHLIGHT: &str = "mover.wp_torch";
const FLASHLIGHT_HELD: [f64; 3] = [0.22, -0.35, 0.15];
/// Whether the player walks now (any thread: the keyboard hooks ask).
static WALKING: AtomicBool = AtomicBool::new(false);
/// The mouse's speed while walking (percent of the game's): the app's setting (the companion's Personagem page);
/// `-` and `=` while walking take it down and up, sent to the app to keep. Set here (0: none) until the app's
/// is the same.
static SENSITIVITY_HERE: AtomicU32 = AtomicU32::new(0);
const SENSITIVITY_STEP: u32 = 10;
/// Frames to wait for camera 0 after giving the game its key.
const SWITCH_FRAMES: u32 = 90;

/// The key of one of the game's controls, once its controls changed since `seen` ([`freight::changed_key`]).
pub fn changed_game_key(control: &str, seen: &mut Option<(std::path::PathBuf, std::time::SystemTime)>) -> Option<Option<u32>> {
    freight::changed_key(control, seen)
}

/// A key of the game's camera controls (`cam1` on 1 and `camdbg` on 0, or where the player's controls.sii has them:
/// `camera_key`), as a virtual key and a scan code (0x80 for an extended key): given to the game's window as the player's key presses are, so it changes cameras itself.
#[derive(Clone, Copy)]
struct CameraKey(u16, u32);
const CAMERA_0: CameraKey = CameraKey(b'0' as u16, 0x0b);
const CAMERA_1: CameraKey = CameraKey(b'1' as u16, 0x02);

/// How long a press lasts: a slow PC's frames too (30 fps, and the cab's loading holding some up) see it down.
const PRESS_FOR: Duration = Duration::from_millis(250);

/// The keys the player has the cab's camera and camera 0 on (owner 2026-12-29: "it should read which key is chosen, not
/// only press 1"), as last read: the virtual key, and the scan code from bit 16; 0, not read yet.
static CAMERAS_ON: [AtomicU32; 2] = [const { AtomicU32::new(0) }; 2];
static CAMERAS_SEEN: Mutex<Option<(std::path::PathBuf, std::time::SystemTime)>> = Mutex::new(None);

fn cab_camera() -> CameraKey {
    camera_key(0)
}

fn camera_0() -> CameraKey {
    camera_key(1)
}

/// The key of the cab's camera (0) or of camera 0 (1), the controls' file read again if it changed.
fn camera_key(which: usize) -> CameraKey {
    let usual = [CAMERA_1, CAMERA_0];
    let mut seen = CAMERAS_SEEN.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(keys) = freight::changed_cameras(&mut seen) {
        for (i, key) in keys.into_iter().enumerate() {
            let CameraKey(vk, scancode) = key.map_or(usual[i], |key| CameraKey(key.vk as u16, key.scancode));
            CAMERAS_ON[i].store(u32::from(vk) | scancode << 16, Ordering::Release);
            if key.is_none() || vk != usual[i].0 {
                let name = ["the cab's camera", "camera 0"][i];
                let key_name = crate::hints::key_name(u32::from(vk));
                log!("character: {name} is on {}", if key.is_some() { key_name } else { format!("no key of its own: {key_name} pressed") });
            }
        }
    }
    match CAMERAS_ON[which].load(Ordering::Acquire) {
        0 => usual[which],
        on => CameraKey(on as u16, on >> 16),
    }
}

/// Whether one of those is on this key (virtual), or on this scan code.
fn is_camera_key(key: u32) -> bool {
    CAMERAS_ON.iter().any(|on| on.load(Ordering::Acquire) & 0xffff == key) && key != 0
}

fn is_camera_scancode(scancode: u32) -> bool {
    CAMERAS_ON.iter().any(|on| on.load(Ordering::Acquire) >> 16 == scancode) && scancode != 0
}

impl CameraKey {
    fn send(self, down: bool) {
        // Down for the game's own polls of the keyboard too, a moment (released by itself): a message alone isn't a press.
        if down {
            crate::input::hold_key(u32::from(self.0), self.1, PRESS_FOR);
        }
        let Some(window) = crate::d3d::game_window() else {
            log!("character: the game's window isn't known yet: press {} yourself", crate::hints::key_name(u32::from(self.0)));
            return;
        };
        let (message, flags) = if down { (WM_KEYDOWN, 1) } else { (WM_KEYUP, 1 | 0xc000_0000) };
        let extended = isize::from(self.1 & 0x80 != 0);
        let lparam = flags | ((self.1 & 0x7f) as isize) << 16 | extended << 24;
        // SAFETY: a key message posted to the game's own window, as Windows posts the player's.
        let _ = unsafe { PostMessageW(Some(window), message, WPARAM(usize::from(self.0)), LPARAM(lparam)) };
    }
}

fn sensitivity() -> u32 {
    let (least, most, default) = CHARACTER_SENSITIVITY;
    let app = crate::bridge::get().map_or(0, |b| b.host.character_sensitivity.load(Ordering::Acquire));
    let here = SENSITIVITY_HERE.load(Ordering::Acquire);
    if here != 0 && here == app {
        SENSITIVITY_HERE.store(0, Ordering::Release);
    }
    match (here, app) {
        (0, 0) => default,
        (0, app) => app.clamp(least, most),
        (here, _) => here,
    }
}

/// `-` or `=` while walking: the mouse slower or faster, sent to the app to keep.
fn change_sensitivity(faster: bool) {
    let (least, most, _) = CHARACTER_SENSITIVITY;
    let now = sensitivity();
    let next = if faster { now + SENSITIVITY_STEP } else { now.saturating_sub(SENSITIVITY_STEP) }.clamp(least, most);
    SENSITIVITY_HERE.store(next, Ordering::Release);
    if let Some(bridge) = crate::bridge::get() {
        bridge.plugin.character_sensitivity.store(next, Ordering::Release);
    }
    log!("character: mouse at {next}% while walking");
}

/// The key getting out of the truck and back in, as the app's Controls page has it (F8 if none).
fn walk_key() -> VIRTUAL_KEY {
    let chosen = crate::bridge::get()
        .map_or(0, |b| westplay_shared::character_walk_key(b.host.character_key.load(Ordering::Acquire)));
    if (1..=0xfe).contains(&chosen) { VIRTUAL_KEY(chosen as u16) } else { VK_F8 }
}

/// The key switching 1st and 3rd person camera on foot, as the app's Controls page has it (V if none).
fn view_key() -> VIRTUAL_KEY {
    let chosen = crate::bridge::get()
        .map_or(0, |b| westplay_shared::character_camera_key(b.host.character_key.load(Ordering::Acquire)));
    if (1..=0xfe).contains(&chosen) {
        VIRTUAL_KEY(chosen as u16)
    } else {
        VIRTUAL_KEY(virtual_key(VIEW_KEY))
    }
}

/// The key opening the wheel of gestures, as the Launcher's Controles page has it (G if none).
fn gesture_key() -> VIRTUAL_KEY {
    let chosen = crate::bridge::get()
        .map_or(0, |b| westplay_shared::character_gesture_key(b.host.character_key.load(Ordering::Acquire)));
    if (1..=0xfe).contains(&chosen) && chosen != westplay_shared::CHARACTER_GESTURE_KEY {
        VIRTUAL_KEY(chosen as u16)
    } else {
        VIRTUAL_KEY(virtual_key(GESTURE_KEY))
    }
}

/// Whether `scancode` is the wheel's chosen key's.
fn is_gesture_scancode(scancode: u32) -> bool {
    // SAFETY: a plain query, no pointers.
    scancode != 0 && unsafe { MapVirtualKeyW(u32::from(gesture_key().0), MAPVK_VK_TO_VSC) } == scancode
}

/// Scan code for [`view_key`], for DirectInput keyboard blocking while walking.
fn view_scancode() -> u32 {
    let vk = u32::from(view_key().0);
    // SAFETY: a plain query, no pointers.
    let sc = unsafe { MapVirtualKeyW(vk, MAPVK_VK_TO_VSC) };
    if sc != 0 { sc } else { VIEW_KEY.1 }
}

/// Who walks, as the app's Personagem page has it: a place in `westplay_shared::CHARACTER_PEOPLE`.
fn chosen_person() -> usize {
    let chosen = crate::bridge::get().map_or(0, |b| b.host.character_person.load(Ordering::Acquire));
    westplay_shared::person_in(chosen).checked_sub(1).map_or(westplay_shared::CHARACTER_PERSON, |place| place as usize)
}

/// What they wear (`westplay_shared::Outfit`, packed), if they're the one with pieces to choose; else 0.
fn chosen_outfit() -> u32 {
    if chosen_person() != westplay_shared::CHARACTER_DRESSED {
        return 0;
    }
    crate::bridge::get().map_or(0, |b| westplay_shared::outfit_in(b.host.character_person.load(Ordering::Acquire)))
}

/// The key that marks the convenience store pressed (`keybinds`).
pub fn mark_shop() {
    shop::mark();
}

/// The key that marks the hotel pressed (`keybinds`).
pub fn mark_hotel() {
    hotel::mark();
}

/// The key that marks the pump pressed (`keybinds`).
pub fn mark_pump() {
    pump_marks::mark();
}

impl Walking {
    /// In a room of the plugin's own (the store's, the hotel's), the game's body still at its door.
    fn indoors(&self) -> bool {
        self.room.is_some() || self.stay.is_some()
    }
}

/// Whether the Modo Personagem is on (the app running, and its setting on).
fn enabled() -> bool {
    crate::bridge::host_alive()
        && crate::bridge::get().is_some_and(|b| b.host.character_enabled.load(Ordering::Acquire) == 1)
}

/// Whether the game is kept from `key` (a virtual key; the generic Shift and Ctrl stand for both sides): the
/// walking keys, while walking.
pub fn takes(key: u32) -> bool {
    // The cargo's papers' keys, in the cab too (`freight`), the police inspection's, and the seat key looking at a
    // seat (`seats`).
    if freight::takes(key) || refuel::takes(key) || inspection::takes(key) || seats::takes(key) {
        return true;
    }
    if !WALKING.load(Ordering::Acquire) {
        return false;
    }
    // Each side too: the game's window messages and polls come as the left key (`keybinds::sided`), and the
    // player's controls shift gears with them (gearup on the left Shift, geardown on the left Ctrl: owner
    // 2026-11-04, "it's changing the truck's gear").
    let generic =
        [VK_SHIFT, VK_LSHIFT, VK_RSHIFT, VK_CONTROL, VK_LCONTROL, VK_RCONTROL].iter().any(|k| u32::from(k.0) == key);
    let wash_active = crate::wash_mode::is_active() || crate::dirt::can_use_wap();
    generic
        || CAMERA_KEYS.contains(&key)
        || is_camera_key(key)
        || (wash_active && u32::from(virtual_key(WASH_KEY)) == key)
        || u32::from(view_key().0) == key
        || (FLASHLIGHT_ON && u32::from(virtual_key(FLASHLIGHT_KEY)) == key)
        || u32::from(virtual_key(GESTURE_KEY)) == key
        || (GESTURES.load(Ordering::Acquire) && u32::from(gesture_key().0) == key)
        || (key == 0x1b && crate::gesture_wheel::takes_escape())
        || CONTROL_KEYS.iter().any(|&control| u32::from(virtual_key(control)) == key)
}

/// The game's camera keys (`cam1`..`cam8`, `camcycle`, `camdbg`: 1 to 9 and 0), kept from it while walking: another
/// camera would end walking (owner 2026-11-04: "it went back to the truck"). As virtual keys and scan codes.
const CAMERA_KEYS: std::ops::RangeInclusive<u32> = 0x30..=0x39;
const CAMERA_SCANCODES: std::ops::RangeInclusive<u32> = 0x02..=0x0b;

/// A walking key's virtual key on the player's keyboard layout: the game binds keys by where they are (W, A, S, D
/// are Z, Q, S, D on an AZERTY keyboard), so it's asked from the key's scan code.
fn virtual_key((vk, scancode): (u16, u32)) -> u16 {
    // SAFETY: a plain query, no pointers.
    match unsafe { MapVirtualKeyW(scancode, MAPVK_VSC_TO_VK) } {
        0 => vk,
        mapped => mapped as u16,
    }
}

/// The same for DirectInput's keyboard (a scan code).
pub fn takes_scancode(scancode: u32) -> bool {
    let wash_active = crate::wash_mode::is_active() || crate::dirt::can_use_wap();
    freight::takes_scancode(scancode)
        || refuel::takes_scancode(scancode)
        || inspection::takes_scancode(scancode)
        || seats::takes_scancode(scancode)
        || WALKING.load(Ordering::Acquire)
            && (CAMERA_SCANCODES.contains(&scancode)
                || is_camera_scancode(scancode)
                || (wash_active && scancode == WASH_KEY.1)
                || scancode == view_scancode()
                || (FLASHLIGHT_ON && scancode == FLASHLIGHT_KEY.1)
                || scancode == GESTURE_KEY.1
                || (GESTURES.load(Ordering::Acquire) && is_gesture_scancode(scancode))
                || (scancode == 0x01 && crate::gesture_wheel::takes_escape())
                || CONTROL_KEYS.iter().any(|&(_, code)| code == scancode)
                || RIGHT_MODIFIERS.contains(&scancode))
}

/// DirectInput's right Shift and right Ctrl: kept from the game while walking too, as their left ones are.
const RIGHT_MODIFIERS: [u32; 2] = [0x36, 0x9d];

/// Whether `vk` is physically down right now (bypasses the plugin's own keyboard hook).
pub(crate) fn really_down_vk(vk: u16) -> bool {
    really_down(VIRTUAL_KEY(vk))
}

/// Whether `key` is down, as it really is (the keyboard hooks leave the plugin's own calls alone).
fn really_down(key: VIRTUAL_KEY) -> bool {
    let mut down = false;
    crate::hooks::guarded(|| down = crate::input::key_down(u32::from(key.0)));
    down
}

/// Once a frame, at its end, on the game's main thread: the keys, and the walking camera's step.
pub fn on_frame_end() {
    person::on_frame();
    let shown = crate::d3d::game_has_keys();
    let f8_down = really_down(walk_key()) && shown;
    let pressed = crate::input::newly_down(&WAS_DOWN, f8_down);
    let slower = crate::input::newly_down(&WAS_SLOWER, really_down(VK_OEM_MINUS)) && shown;
    let faster = crate::input::newly_down(&WAS_FASTER, really_down(VK_OEM_PLUS)) && shown;
    let view_pressed = crate::input::newly_down(&WAS_VIEW, really_down(view_key())) && shown && !hotel::held_at_chair();
    let flashlight_pressed =
        crate::input::newly_down(&WAS_FLASHLIGHT, really_down(VIRTUAL_KEY(virtual_key(FLASHLIGHT_KEY))))
            && shown
            && FLASHLIGHT_ON;
    let wash_pressed =
        crate::input::newly_down(&WAS_WASH, really_down(VIRTUAL_KEY(virtual_key(WASH_KEY)))) && shown;
    let hints_key = crate::bridge::get().map_or(0, |b| b.host.character_hints_key.load(Ordering::Acquire));
    let hints_down = hints_key != 0 && really_down(VIRTUAL_KEY(hints_key as u16)) && shown;
    if crate::input::newly_down(&WAS_HINTS, hints_down) {
        crate::hints::toggle();
    }
    // The game's menu (Esc) or pause: the phone put away as it opens (owner 2026-11-07: it stayed over the menu,
    // stuck there). Once, as it opens: the phone taken out again over the menu stays.
    let paused = crate::telemetry::paused();
    if paused && !WAS_PAUSED.swap(true, Ordering::AcqRel) {
        crate::bridge::put_phone_away("the game's menu");
    } else if !paused {
        WAS_PAUSED.store(false, Ordering::Release);
    }
    let mut state = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let state = &mut *state;
    // The cargo's papers and coupling by hand: in the cab and on foot.
    // SAFETY: on the game's main thread, at the end of a frame.
    unsafe { freight::frame(state) };
    // Refuelling by hand: the pump's key in the cab, the tank on foot.
    // SAFETY: on the game's main thread, at the end of a frame.
    unsafe { refuel::frame(state) };
    // The game's pump held for it, by its own word (not the key, which could open the rest).
    // SAFETY: on the game's main thread, at the end of a frame.
    unsafe { station::frame(state.game.as_ref().and_then(|game| game.as_ref())) };
    // Weigh-station / Police Officer (Guardinha PRF) inspection system.
    // SAFETY: on the game's main thread, at the end of a frame.
    unsafe { inspection::frame(state) };
    // The fuel station's convenience store.
    // SAFETY: on the game's main thread, at the end of a frame.
    unsafe { shop::frame(state) };
    // The hotel.
    // SAFETY: on the game's main thread, at the end of a frame.
    unsafe { hotel::frame(state) };
    // The other players on foot in the Convoy's multiplayer, as the game's own people.
    // SAFETY: on the game's main thread, at the end of a frame.
    unsafe { remote::frame(state) };
    // SAFETY: on the game's main thread, at the end of a frame.
    unsafe { seat_probe_frame(state, paused) };
    // Changing seats in the cab (the cab camera's place, the seat looked at, its key and balloon).
    seats::frame(state, shown, paused);
    // What's had at the wheel, in the driver's hand. (Here, not with the gestures: those are only gone through on foot,
    // and the hand was never seen; owner 2026-12-29.)
    if state.walking.is_none() {
        cab_hands(crate::needs::just_had());
    }
    publish_hints(state);
    if let Some(bridge) = crate::bridge::get() {
        // Where the player looks, for the cab's music to come from the truck's side (`PluginBlock::look_heading`).
        if let Some(walking) = &state.walking {
            bridge.plugin.look_heading.store(walking.look_yaw.to_bits(), Ordering::Release);
        }
        bridge.plugin.on_foot.store(u32::from(state.walking.is_some()), Ordering::Release);
        // Where the player's feet are, for the others in the Convoy's multiplayer (`PluginBlock::walker`).
        let eyes = *PLAYER_WORLD_POS.lock().unwrap_or_else(|e| e.into_inner());
        // (Inside a store or a hotel, no one: the others saw them standing still at its door, owner 2026-12-31.)
        let walker = match (&state.walking, eyes) {
            (Some(walking), Some([x, y, z])) if !walking.indoors() => {
                let person = chosen_person();
                // The walking camera's height over the feet, as their own body is put (`on_feet`): with the person's
                // own eye height, lower, the others saw them 16 to 24 cm over the ground (owner 2026-12-27).
                let physics = state.game.as_ref().and_then(|g| g.as_ref()).and_then(|g| g.physics.as_ref());
                // SAFETY: on the game's main thread, at the end of a frame, the camera `start` made.
                let under = unsafe { feet_under(walking, physics) };
                let crank = walking.person.as_ref().and_then(person::cranking);
                let mut held = refuel::hose(state.refuel.as_ref()).map(|now| remote_doing::told(&now)).unwrap_or_default();
                held.turned = crank.unwrap_or(0.0);
                if crank.is_some() && CRANK_UP.load(Ordering::Acquire) {
                    held.flags |= westplay_shared::Held::CRANK_UP;
                }
                if crate::bridge::phone_out() {
                    held.flags |= westplay_shared::Held::PHONE;
                }
                let doing = walking.person.as_ref().and_then(person::gesture_of);
                let seated = walking.person.as_ref().and_then(person::seated_with);
                let eats = matches!(seated.or(doing), Some(animation::Gesture::EATING | animation::Gesture::DRINKING));
                let held = held.with_meal(walking.eats.filter(|_| eats));
                let also = |on: bool, bit: u32| if on { bit } else { 0 };
                westplay_shared::Walker {
                    on_foot: 1,
                    person: westplay_shared::person_word(person as u32, chosen_outfit()),
                    feet: walking.apart.unwrap_or([x, y - under, z]),
                    yaw: walking.body_yaw,
                    doing: westplay_shared::doing_word(doing)
                        | westplay_shared::seated_word(seated)
                        | also(walking.crouches, westplay_shared::DOING_CROUCHED)
                        | also(walking.airborne, westplay_shared::DOING_JUMPING)
                        | also(crank.is_some(), westplay_shared::DOING_CRANKING),
                    held,
                }
            }
            _ => westplay_shared::Walker::default(),
        };
        if bridge.plugin.walker.read() != Some(walker) {
            bridge.plugin.walker.write(&walker);
        }
    }
    if state.walking.is_none() {
        *PLAYER_WORLD_POS.lock().unwrap_or_else(|e| e.into_inner()) = None;
        PLAYER_BODY_VISIBLE.store(false, Ordering::Release);
        crate::fuel_bubble::set(None);
    }
    if let Some(key) = state.release.take() {
        key.send(false);
    }
    if state.walking.is_some() || state.switching.is_some() {
        state.cab_return = None;
    }
    if let Some(back) = state.cab_return.as_mut() {
        let drawn = crate::camera::position().map(|p| p.map(f64::from));
        // The game reads no key in its menu, nor with another window in front.
        match back.step(drawn, shown && !paused, Instant::now()) {
            Back::Waiting => {}
            Back::Press => {
                log!("character: still outside the cab: its camera's key again (press {})", back.presses);
                let key = cab_camera();
                key.send(true);
                state.release = Some(key);
            }
            Back::Over => state.cab_return = None,
        }
    }
    // Camera 0 kept on the seat while it's still the one drawn, the screen dark; parked outside once it isn't.
    if let Some(back) = state.cab_return.as_mut() {
        // SAFETY: on the game's main thread, at the end of a frame.
        let there = matches!(state.game.as_ref(), Some(Some(game)) if unsafe { back.put(game) });
        if !there {
            state.cab_return = None;
        } else if shown && !paused && back.dark(Instant::now()) {
            crate::fade::stay_dark();
        }
    }
    // (The head's settling is the cab's own camera's: once it's drawn.)
    if state.cab_settle.is_some() && !state.cab_return.as_ref().is_some_and(CabReturn::waiting) {
        if paused || state.walking.is_some() || CAB_SETTLE_CANCEL.swap(false, Ordering::AcqRel) {
            if let Some(settle) = state.cab_settle.take()
                && !settle.door_shut_played()
            {
                steps::door(steps::Door::Shut, 0.0);
            }
            CAB_LOOK_DX.store(0, Ordering::Release);
            CAB_LOOK_DY.store(0, Ordering::Release);
        } else if let Some(settle) = state.cab_settle.as_mut() {
            let (delta, shut) = settle.tick();
            if shut {
                steps::door(steps::Door::Shut, 0.0);
            }
            match delta {
                Some((dx, dy)) => {
                    if dx != 0 {
                        CAB_LOOK_DX.fetch_add(dx, Ordering::AcqRel);
                    }
                    if dy != 0 {
                        CAB_LOOK_DY.fetch_add(dy, Ordering::AcqRel);
                    }
                }
                None => state.cab_settle = None,
            }
        }
    }
    if let Some(walking) = state.walking.as_mut()
        && walking.climb.is_some()
    {
        // Climbing in: the walk key again sits down at once; the truck moving ends it there too.
        let done = if pressed {
            Some("the walk key while climbing in")
        } else if crate::telemetry::truck().speed.abs() > MOVING {
            Some("the truck moved")
        } else if crate::telemetry::paused() {
            None
        } else {
            // SAFETY: on the game's main thread, with camera 0 `start` found.
            let frame = unsafe { climb_frame(walking, false) };
            // The camera in the person's eyes: the body hidden now (`climb::Climb::from_behind`).
            if std::mem::take(&mut walking.hide_body)
                && let Some(Some(game)) = state.game.as_ref()
            {
                // SAFETY: on the game's main thread, `walking` as `start` made it.
                unsafe { set_third_person(game, walking, false, false) };
            }
            match frame {
                Ok(true) => Some("climbed in"),
                Ok(false) => None,
                Err(why) => Some(why),
            }
        };
        if let Some(why) = done {
            // Sat on the seat of the door come in by (`seats`: the cab's camera there from its first frame).
            let by = state.walking.as_ref().and_then(|w| w.climb.as_ref()).map_or(climb::Door::Driver, |c| c.door);
            seats::sit(by);
            stop(state, why, true);
            if why == "climbed in" {
                // Play the head-movement & door-shut shudder in Camera 1 once the full interior & dashboard load!
                CAB_SETTLE_CANCEL.store(false, Ordering::Release);
                CAB_LOOK_DX.store(0, Ordering::Release);
                CAB_LOOK_DY.store(0, Ordering::Release);
                state.cab_settle = Some(climb::CabSettle::new(&crate::telemetry::truck(), by));
            } else {
                steps::door(steps::Door::Shut, 0.0);
            }
        }
        return;
    }
    if let Some(walking) = state.walking.as_mut()
        && walking.descend.is_some()
    {
        // Getting out: the walk key again lands at once on the ground (not back in: it was the getting out).
        if crate::telemetry::paused() && !pressed {
            return;
        }
        // SAFETY: on the game's main thread, with camera 0 `start` found.
        let done = pressed || walking.skip_descend || !matches!(unsafe { climb_frame(walking, true) }, Ok(false));
        if done {
            // Walking on from where the way ended, looking as it did.
            if let Some((_, yaw, pitch)) = walking.descend.take().and_then(|out| out.end()) {
                walking.look_yaw = yaw;
                walking.look_pitch = pitch;
            }
            walking.last = Instant::now();
            log!("character: got out");
            // On the ground, the door shut behind them, a moment after (turning to it).
            steps::door(steps::Door::Shut, DOOR_SHUT_AFTER);
            // On the ground: the body under the eyes (first person, headless), as the walk begins.
            if let Some(Some(game)) = state.game.as_ref() {
                // In the view last chosen with V (owner 2026-11-06: "it remembers": got out in first person, changed
                // to third, back in; the next time out, third once on the ground). The way out is always first person.
                let third = THIRD_PERSON_LAST.load(Ordering::Relaxed);
                // SAFETY: on the game's main thread, with the walking camera `start` made.
                unsafe { set_third_person(game, walking, third, true) };
                // In third person, the person with their back to the door (looking out, as the way out ended) and
                // the camera beside them, along the truck toward its front: behind them it was in the truck's side,
                // the door filling the view (owner 2026-11-06, two pictures: "the truck shows, not the person").
                if third {
                    let turn = f64::from(crate::telemetry::truck().heading) * std::f64::consts::TAU;
                    walking.body_yaw = walking.look_yaw;
                    walking.look_yaw = heading_of(-turn.sin(), -turn.cos());
                    walking.look_pitch = START_PITCH;
                }
            }
        }
        return;
    }
    // Run over: once the screen is black, the walk begun again by the truck's door, on the ground at once.
    if RUN_OVER.load(Ordering::Acquire) && (crate::fade::covered() || state.walking.is_none()) {
        RUN_OVER.store(false, Ordering::Release);
        if state.walking.is_some() {
            stop(state, "run over", false);
            match try_start(state) {
                Ok(()) => {
                    if let Some(walking) = state.walking.as_mut() {
                        walking.skip_descend = true;
                    }
                }
                Err(why) => log!("character: not put back by the truck: {why}"),
            }
        }
        return;
    }
    if state.walking.is_some() {
        if slower || faster {
            change_sensitivity(faster);
        }
        // Back in the cab by the driver's door (F8 there), as one would climb in; F8 held a while gets back from
        // anywhere (lost, or stuck somewhere).
        let truck = crate::telemetry::truck();
        let far = state.walking.as_ref().and_then(|walking| from_door(walking, &truck)).filter(|&d| d > DOOR_REACH);
        // (Held from a press while walking: not the one that started walking.)
        if pressed {
            state.held_since = Some(Instant::now());
        }
        if !f8_down {
            state.held_since = None;
        } else if state.held_since.is_some_and(|since| since.elapsed() >= HOLD_TO_LEAVE) {
            state.held_since = None;
            if inspection::is_impounded() {
                inspection::show_impound_blocked_notice(state);
            } else {
                stop(state, "F8 held", true);
                return;
            }
        }
        // 3D Tactical LED Flashlight toggle (`F` key while on foot; separate from `L` WAP pressure washer).
        if let (Some(Some(game)), Some(walking)) = (&state.game, &mut state.walking) {
            let can_flashlight = walking.climb.is_none()
                && walking.descend.is_none()
                && !refuel::hands_full()
                && !crate::wash_mode::is_active();
            if crate::flashlight_mode::is_active() {
                if flashlight_pressed || !can_flashlight {
                    crate::flashlight_mode::set_active(false);
                    if let Some(was_third) = walking.flashlight_was_third.take() {
                        // SAFETY: on the game's main thread, with the walking camera `start` made and holds.
                        unsafe { set_third_person(game, walking, was_third, true) };
                    }
                }
            } else if can_flashlight && flashlight_pressed {
                walking.flashlight_was_third = Some(walking.third_person);
                // Lock to 1st-person with headless body hidden while holding the 3D tactical flashlight (same as WAP).
                // SAFETY: on the game's main thread, with the walking camera `start` made and holds.
                unsafe { set_third_person(game, walking, false, false) };
                crate::flashlight_mode::set_active(true);
            }
        }
        if view_pressed
            && let (Some(Some(game)), Some(walking)) = (&state.game, &mut state.walking)
            && walking.wash_was_third.is_none()
            && walking.flashlight_was_third.is_none()
            && !crate::flashlight_mode::is_active()
        {
            let third = !walking.third_person;
            THIRD_PERSON_LAST.store(third, Ordering::Relaxed);
            // SAFETY: on the game's main thread, with the walking camera `start` made and holds.
            unsafe { set_third_person(game, walking, third, true) };
        }
        // Dressed otherwise in the Launcher: the person made again as they are, once nothing else holds them.
        if let (Some(Some(game)), Some(walking)) = (&state.game, &mut state.walking)
            && walking.person.is_some()
            && walking.climb.is_none()
            && !refuel::hands_full()
            && !walking.airborne
            && !at_gesture()
            && !CRANK_BUSY.load(Ordering::Acquire)
            && chosen_outfit() != 0
            && chosen_outfit() != person::worn()
        {
            let facing = walking.body_yaw;
            // SAFETY: on the game's main thread, with the walking camera `start` made and holds.
            unsafe { set_third_person(game, walking, walking.third_person, true) };
            walking.body_yaw = facing;
        }
        // SAFETY: on the game's main thread, at the end of a frame.
        unsafe { gesture_frame(state, shown && !paused, view_pressed) };
        // 1st-person WAP pressure-washer mode toggle (`L` key or phone Wash button while on foot at a wash site).
        let want_wash_enter = crate::wash_mode::take_enter_request();
        if let (Some(Some(game)), Some(walking)) = (&state.game, &mut state.walking) {
            let can_wap = crate::dirt::can_use_wap()
                && !walking.indoors()
                && walking.climb.is_none()
                && walking.descend.is_none()
                && !refuel::hands_full();
            if crate::wash_mode::is_active() {
                if wash_pressed || !can_wap {
                    crate::wash_mode::set_active(false);
                    if let Some(was_third) = walking.wash_was_third.take() {
                        // SAFETY: on the game's main thread, with the walking camera `start` made and holds.
                        unsafe { set_third_person(game, walking, was_third, true) };
                    }
                }
            } else if can_wap && (wash_pressed || want_wash_enter) {
                let saved_third = if crate::flashlight_mode::is_active() {
                    crate::flashlight_mode::set_active(false);
                    walking.flashlight_was_third.take().unwrap_or(walking.third_person)
                } else {
                    walking.third_person
                };
                walking.wash_was_third = Some(saved_third);
                // Force 1st-person view with headless body hidden so the 3D WAP lance aligns cleanly!
                // SAFETY: on the game's main thread, with the walking camera `start` made and holds.
                unsafe { set_third_person(game, walking, false, false) };
                crate::wash_mode::set_active(true);
            }
        }
        let can_tool_input = shown && !paused && !crate::input::interaction_active() && state.walking.is_some();
        crate::wash_mode::update_input(can_tool_input);
        let (fl_first_person, fl_speed) = state.walking.as_ref().map_or((true, 0.0), |w| {
            let spd = if w.moving {
                if really_down(VIRTUAL_KEY(virtual_key(CONTROL_KEYS[RUN]))) { RUN_SPEED } else { WALK_SPEED }
            } else {
                0.0
            };
            (!w.third_person, spd)
        });
        crate::flashlight_mode::update_input(can_tool_input, fl_first_person, fl_speed);
        // From the shop's room one goes out by its door (or by holding the key: above).
        let pressed = pressed && state.walking.as_ref().is_none_or(|walking| !walking.indoors());
        if pressed && inspection::is_impounded() {
            log!("character: truck impounded by police — blocking cab entry");
            inspection::show_impound_blocked_notice(state);
        } else if pressed && let Some(far) = far {
            log!("character: {far:.1} m from the driver's door: walk up to it to get in (or hold F8)");
            tell(state, notice::Why::FarFromDoor);
        } else if pressed {
            // SAFETY: on the game's main thread, with the objects `start` made.
            if !unsafe { begin_climb(state, &truck) } {
                stop(state, "F8 at the door", true);
            }
        } else if crate::telemetry::truck().speed.abs() > MOVING {
            stop(state, "the truck moved", true);
        } else if !crate::telemetry::paused() {
            // SAFETY: on the game's main thread, with the objects `start` made and checked.
            if let Err(why) = unsafe { step(state) } {
                stop(state, why, false);
            }
        }
    } else if let Some(frames) = state.switching {
        // Waiting for camera 0 (F8 again gives up); not while the virtual mirrors are turned off (that wait is short,
        // and F8 pressed again as it seemed nothing happened gave it up: owner 2026-11-14, pressed three or four times).
        if pressed && WAITING_MIRRORS.load(Ordering::Relaxed) {
            log!("character: F8 again while the virtual mirrors are turned off: still walking once they are");
        } else if pressed {
            state.switching = None;
            log!("character: not walking: F8 again");
        } else if frames >= 2 {
            let wait_mirrors = WAITING_MIRRORS.load(Ordering::Relaxed) && frames < MIRRORS_FRAMES;
            match try_start_with_mirrors(state, wait_mirrors) {
                Ok(()) => {
                    state.switching = None;
                    WAITING_MIRRORS.store(false, Ordering::Relaxed);
                }
                // The mirrors off (or timed out), camera 0 next, its wait afresh.
                Err(NOT_ON_SCREEN) if WAITING_MIRRORS.swap(false, Ordering::Relaxed) => {
                    let key = camera_0();
                    key.send(true);
                    state.release = Some(key);
                    state.switching = Some(0);
                }
                Err(NOT_ON_SCREEN) if frames < SWITCH_FRAMES => state.switching = Some(frames + 1),
                Err(MIRRORS_ON) if frames < MIRRORS_FRAMES => state.switching = Some(frames + 1),
                Err(why) => {
                    state.switching = None;
                    WAITING_MIRRORS.store(false, Ordering::Relaxed);
                    not_walking(state, why);
                }
            }
        } else {
            state.switching = Some(frames + 1);
        }
    } else if pressed {
        match try_start(state) {
            Ok(()) => {}
            // Camera 0 first, as the player would press it.
            Err(NOT_ON_SCREEN) => {
                let key = camera_0();
                key.send(true);
                state.release = Some(key);
                state.switching = Some(0);
            }
            Err(MIRRORS_ON) => {
                log!("character: walking once the virtual mirrors are off");
                crate::virtual_toggle::turn_off_first();
                WAITING_MIRRORS.store(true, Ordering::Relaxed);
                state.switching = Some(0);
            }
            Err(why) => not_walking(state, why),
        }
    }
}

/// The game's language, two letters (its `config.cfg`): the notices' and the key hints'.
pub fn language() -> &'static str {
    notice::language()
}


/// When the plugin is unloaded (on the game's main thread): walking stops.
pub fn shutdown() {
    let mut state = STATE.lock().unwrap_or_else(|e| e.into_inner());
    freight::shutdown(&mut state);
    refuel::shutdown(&mut state);
    inspection::shutdown(&mut state);
    shop::shutdown(&mut state);
    hotel::shutdown(&mut state);
    remote::shutdown(&mut state);
    if state.walking.is_some() {
        stop(&mut state, "the plugin is unloaded", false);
    }
}

/// When the core object is about to end (`closing`, on the game's main thread: the game closing, or left for its menu):
/// walking stops as at the plugin's unloading, while what the camera holds is still there. Not with another object ending than the core walked
/// with, or its world gone already: what the camera is in would be gone.
fn game_closing(core: usize) {
    let there = {
        let state = STATE.lock().unwrap_or_else(|e| e.into_inner());
        let Some(Some(game)) = state.game.as_ref() else { return };
        // SAFETY: the game's globals, read guarded.
        unsafe {
            read::<usize>(game.core) == Some(core) && read::<usize>(core + game.world).is_some_and(|world| world != 0)
        }
    };
    if there {
        shutdown();
    } else {
        log!("character: the world is gone already: nothing let go");
    }
}

/// Why walking didn't start when only camera 0 is missing on screen (F8 then gives the game its key).
const NOT_ON_SCREEN: &str = "camera 0 isn't on screen";

/// Why walking didn't start, where a notice tells the player (`notice_for`).
const APP_CLOSED: &str = "the WestPlay app isn't open (the Modo Personagem needs it)";
const TRUCKERSMP: &str = "TruckersMP: the test is single player only";
const MULTIPLAYER: &str = "a multiplayer session (convoy): the test is single player only";
const NOT_STOPPED: &str = "the truck must be stopped";
const NO_PARKING_BRAKE: &str = "the truck must be on its parking brake";
/// Why walking waits: the game's virtual mirrors being turned off first (owner 2026-11-14: getting out as they were
/// being turned off, one stayed on, shown in the walking mode as the game's test picture; walking, the game takes no
/// keys, F2 included). Tried again each frame, a while at most.
const MIRRORS_ON: &str = "the game's virtual mirrors are being turned off first";
/// Maximum frames (~1.8 s at 60 FPS) to wait for F2 to turn off virtual mirrors before proceeding to step out anyway
/// so the player is NEVER trapped inside the truck!
const MIRRORS_FRAMES: u32 = 110;
/// Whether walking is waiting for the virtual mirrors to be off.
static WAITING_MIRRORS: AtomicBool = AtomicBool::new(false);

/// The notice for why walking didn't start, if the player is to be told (the mode off says nothing: the key
/// may be the player's for something else).
fn notice_for(why: &str) -> Option<notice::Why> {
    match why {
        APP_CLOSED => Some(notice::Why::AppClosed),
        TRUCKERSMP | MULTIPLAYER => Some(notice::Why::Multiplayer),
        NOT_STOPPED => Some(notice::Why::Moving),
        NO_PARKING_BRAKE => Some(notice::Why::ParkingBrake),
        _ => None,
    }
}

/// Why walking didn't start: in the log, and in the game's corner where the player is to be told.
fn not_walking(state: &State, why: &str) {
    log!("character: not walking: {why}");
    if let Some(notice) = notice_for(why) {
        tell(state, notice);
    }
}

/// Tells the player `why` in the game's corner (the game's notices found), and in the log.
fn tell(state: &State, why: notice::Why) {
    let language = notice::language();
    if let Some(Some(game)) = &state.game
        && let Some(notices) = game.notices.as_ref()
    {
        log!("character: notice {why:?} ({language})");
        // SAFETY: on the game's main thread, at the end of a frame (`on_frame_end`).
        unsafe { notices.show(why.text(language), why.icon()) };
    }
}

fn try_start(state: &mut State) -> Result<(), &'static str> {
    try_start_with_mirrors(state, true)
}

fn try_start_with_mirrors(state: &mut State, wait_mirrors: bool) -> Result<(), &'static str> {
    // The game's code first (on the game's main thread, the end of a frame): its notices tell why not.
    // SAFETY: the code is the game's, read as it lies.
    state.game.get_or_insert_with(|| unsafe { locate() });
    if !crate::bridge::host_alive() {
        return Err(APP_CLOSED);
    }
    if !enabled() {
        return Err("the Modo Personagem is off (the app's Personagem page)");
    }
    if crate::truckersmp::loaded() || under_truckersmp() {
        return Err(TRUCKERSMP);
    }
    // Convoy (SCS's own multiplayer) is allowed (owner 2026-12-20): only TruckersMP stays refused, above.
    let truck = crate::telemetry::truck();
    if crate::telemetry::paused() {
        return Err("the game is paused");
    }
    if truck.speed.abs() > STOPPED || !truck.parking_brake {
        // What the SDK says, to tell which (owner 2026-11-04: in ATS, F8 did nothing).
        log!(
            "character: the truck at {:.2} m/s, parking brake {}",
            truck.speed,
            if truck.parking_brake { "on" } else { "off" }
        );
        return Err(if truck.speed.abs() > STOPPED { NOT_STOPPED } else { NO_PARKING_BRAKE });
    }
    if wait_mirrors && crate::virtual_toggle::mirrors_on() {
        return Err(MIRRORS_ON);
    }
    let Some(Some(game)) = state.game.as_ref() else { return Err("the game's code isn't the version WestPlay knows") };
    // SAFETY: as above: on the game's main thread, with what `locate` found.
    let walking = unsafe { start(game, &truck) }?;
    state.walking = Some(walking);
    closing::watch(game);
    // Out of the cab: its camera back at the driver's head, for when it's drawn again.
    seats::left_cab();
    WALKING.store(true, Ordering::Release);
    log!("character: mouse at {}% while walking (- and = change it)", sensitivity());
    Ok(())
}

/// Outside the driver's door, at a person's eye height over the truck's ground (world metres): the head's side of
/// the cab (left in most trucks, right in right-hand-drive ones), a little ahead of the head (where the step is).
/// The passenger's is across the cab from the driver's (`which`).
fn door_of(truck: &crate::telemetry::Truck, which: climb::Door) -> [f64; 3] {
    let [hx, _, hz] = which.head(truck);
    let side = which.side(truck);
    in_truck(truck, [hx + side * f64::from(DOOR_OUT), EYE_HEIGHT, hz - f64::from(DOOR_AHEAD)])
}

/// The doors the player can get in by: the driver's, and the passenger's unless the app's seats say not.
fn doors() -> &'static [climb::Door] {
    if seats::passenger_door() { &[climb::Door::Driver, climb::Door::Passenger] } else { &[climb::Door::Driver] }
}

/// The cab's camera asked for with one press of its key, as the player sat down: now and then the game missed it (the
/// press lasts a moment, and the cab's loading can take a frame longer than that) and drew camera 0 where it was
/// parked, outside the truck, till the player pressed 1 (owner 2026-12-26). So the drawn camera is watched, and the key
/// pressed again only while it's that one. On a slower PC the cab came after two seconds and five presses, all of it
/// seen from outside (a friend's log, 2026-12-28): till then camera 0 stays on the seat (`put`), and is parked outside
/// only once the cab's own is drawn.
struct CabReturn {
    /// Camera 0, and the door come in by.
    camera: usize,
    door: climb::Door,
    /// Where camera 0 was last put: drawn from there, it's still the one drawn.
    at: [f64; 3],
    since: Instant,
    /// Frames in a row another camera was drawn.
    others: u32,
    /// The last press, and since when the parked camera hasn't been the drawn one.
    pressed: Instant,
    away: Option<Instant>,
    presses: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Back {
    Waiting,
    Press,
    Over,
}

/// Between presses (each held `PRESS_FOR`: let go well before the next), and at most this many.
const PRESS_AGAIN: Duration = Duration::from_millis(600);
const PRESSES: u32 = 20;
/// Another camera drawn this many frames in a row: the cab's (camera 0 can go).
const OTHERS: u32 = 3;
/// How near camera 0's place the drawn one is, to be it (metres; a far world's places are 1.6 cm apart), and how far
/// behind the seat's eyes and over them it's kept, so the cab's own isn't taken for it.
const SAME_PLACE: f64 = 0.04;
const KEPT_BACK: f64 = 0.12;
const KEPT_UP: f64 = 0.05;
/// The longest the screen is dark for it; then the seat is seen, still waiting.
const DARK_FOR: Duration = Duration::from_secs(6);
/// Drawn from elsewhere this long: back in the cab (or in a view the player chose).
const BACK_AFTER: Duration = Duration::from_secs(2);

impl CabReturn {
    fn new(camera: usize, door: climb::Door, at: [f64; 3], now: Instant) -> Self {
        Self { camera, door, at, since: now, others: 0, pressed: now, away: None, presses: 1 }
    }

    /// Whether camera 0 is still the one drawn.
    fn waiting(&self) -> bool {
        self.others < OTHERS
    }

    fn dark(&self, now: Instant) -> bool {
        self.waiting() && now.duration_since(self.since) < DARK_FOR
    }

    /// Puts camera 0 where it should be now: on the seat while it's drawn, parked once it isn't. False if it's gone
    /// (another world: left alone).
    ///
    /// # Safety
    /// On the game's main thread.
    unsafe fn put(&mut self, game: &Game) -> bool {
        // SAFETY: camera 0 asked from the game's own manager again, read guarded before it's written, as `step` writes it.
        unsafe {
            let camera = read::<usize>(game.core).filter(|&c| c != 0).and_then(|core| debug_camera(&game.image, core).ok());
            if camera != Some(self.camera) {
                return false;
            }
            let Some(was) = read::<Placement>(self.camera + PLACEMENT) else { return false };
            let truck = crate::telemetry::truck();
            self.at = if self.waiting() { kept_camera(&truck, self.door) } else { parked_camera(&truck) };
            let placement = Placement { rotation: was.rotation, ..Placement::at(self.at, 0.0) };
            ((self.camera + PLACEMENT) as *mut Placement).write_unaligned(placement);
        }
        true
    }

    /// A frame: where the drawn camera is, and whether the game takes keys now.
    fn step(&mut self, drawn: Option<[f64; 3]>, takes_keys: bool, now: Instant) -> Back {
        let Some(drawn) = drawn else { return Back::Over };
        if !takes_keys {
            // Counted anew once it does.
            self.pressed = now;
            self.away = None;
            return Back::Waiting;
        }
        if (0..3).any(|i| (drawn[i] - self.at[i]).abs() > SAME_PLACE) {
            self.others += 1;
            if self.others == OTHERS && self.presses > 1 {
                let ms = now.duration_since(self.since).as_millis();
                log!("character: the cab's camera drawn after {ms} ms and {} presses", self.presses);
            }
            let since = *self.away.get_or_insert(now);
            return if now.duration_since(since) > BACK_AFTER { Back::Over } else { Back::Waiting };
        }
        self.away = None;
        self.others = 0;
        if now.duration_since(self.pressed) < PRESS_AGAIN {
            return Back::Waiting;
        }
        if self.presses >= PRESSES {
            // Watched on, for the player's own press.
            return Back::Waiting;
        }
        self.presses += 1;
        self.pressed = now;
        Back::Press
    }
}

/// Where camera 0 waits for the cab's own: at the eyes of the seat come to by `door`, a little behind and over them.
fn kept_camera(truck: &crate::telemetry::Truck, door: climb::Door) -> [f64; 3] {
    let [x, y, z] = door.head(truck);
    in_truck(truck, [x, y + KEPT_UP, z + KEPT_BACK])
}

/// Where camera 0 is left once back in the cab: out of the driver's side, `PARKED_OUT` from the head, at a
/// person's eye height (world metres), so it can't be taken for the cab's camera (`stop`).
fn parked_camera(truck: &crate::telemetry::Truck) -> [f64; 3] {
    let [hx, _, hz] = truck.head;
    let side = if hx > 0.0 { 1.0 } else { -1.0 };
    in_truck(truck, [f64::from(hx) + side * PARKED_OUT, EYE_HEIGHT, f64::from(hz)])
}
const PARKED_OUT: f64 = 3.0;

/// A place in the truck's own space (metres: x to its right, y up, z backwards) in the world.
fn in_truck(truck: &crate::telemetry::Truck, [lx, ly, lz]: [f64; 3]) -> [f64; 3] {
    let turn = f64::from(truck.heading) * std::f64::consts::TAU;
    let [x, y, z] = truck.position;
    [x + lx * turn.cos() + lz * turn.sin(), y + ly, z - lx * turn.sin() + lz * turn.cos()]
}

/// How far the player stands from the nearest door they can get in by, along the ground (metres), if the walking
/// camera is readable.
fn from_door(walking: &Walking, truck: &crate::telemetry::Truck) -> Option<f64> {
    nearest_door(walking, truck).map(|(_, far)| far)
}

/// The nearest door the player can get in by ([`doors`]), and how far it is along the ground (metres).
fn nearest_door(walking: &Walking, truck: &crate::telemetry::Truck) -> Option<(climb::Door, f64)> {
    // SAFETY: the walking camera is held (one reference); read guarded.
    let at = unsafe { read::<Placement>(walking.camera as usize + PLACEMENT) }?.world();
    doors()
        .iter()
        .map(|&which| {
            let door = door_of(truck, which);
            (which, (at[0] - door[0]).hypot(at[2] - door[2]))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
}

/// The seat's probe (test build, `seat_probe`): made once the camera manager is there (tried every 5 s), then a
/// sample now and then, in the cab only (not walking; paused too: the game's F4 adjuster may pause it).
static SEAT_PROBE: Mutex<(Option<seat_probe::SeatProbe>, Option<Instant>)> = Mutex::new((None, None));
/// Whether [`SEAT_PROBE`] may hold something (its switch was on).
static SEAT_PROBE_MADE: AtomicBool = AtomicBool::new(false);

/// # Safety
/// On the game's main thread.
unsafe fn seat_probe_frame(state: &mut State, _paused: bool) {
    // Behind its switch (the Launcher's admin screen, off by default): off, nothing is read, and what it held goes.
    if !crate::probes::on(crate::probes::Probe::Seat) {
        if SEAT_PROBE_MADE.swap(false, Ordering::Relaxed) {
            *SEAT_PROBE.lock().unwrap_or_else(|e| e.into_inner()) = (None, None);
        }
        return;
    }
    if state.walking.is_some() {
        return;
    }
    SEAT_PROBE_MADE.store(true, Ordering::Relaxed);
    let mut probe = SEAT_PROBE.lock().unwrap_or_else(|e| e.into_inner());
    if probe.0.is_none() {
        if probe.1.is_some_and(|at| at.elapsed().as_secs() < 5) {
            return;
        }
        probe.1 = Some(Instant::now());
        // SAFETY: on the game's main thread; `locate` only reads the game's code.
        let Some(game) = state.game.get_or_insert_with(|| unsafe { locate() }).as_ref() else { return };
        // SAFETY: reads guarded.
        let Some(core) = (unsafe { read::<usize>(game.core) }).filter(|&c| c != 0) else { return };
        // SAFETY: `core` is the game's core object.
        match unsafe { seat_probe::SeatProbe::new(&game.image, core) } {
            Ok(made) => probe.0 = Some(made),
            Err(why) => log!("seat probe: not yet: {why}"),
        }
        return;
    }
    let head = crate::telemetry::truck().head;
    let default = crate::telemetry::head_default();
    let offset = std::array::from_fn(|i| head[i] - default[i]);
    if let Some(made) = probe.0.as_mut() {
        made.frame(offset);
    }
}

/// Makes the walking camera at the driver's door and gives it the input.
///
/// # Safety
/// On the game's main thread, with `game` as `locate` found it.
unsafe fn start(game: &Game, truck: &crate::telemetry::Truck) -> Result<Walking, &'static str> {
    // SAFETY: each address is read guarded (`read`); the game's functions are called as its own code calls
    // them (the configuration scene's sequence), on its main thread.
    unsafe {
        let core = read::<usize>(game.core).filter(|&c| c != 0).ok_or("no core object")?;
        let debug = debug_camera(&game.image, core)?;
        // Camera 0 must be the one on screen: it's what the game draws from.
        let drawn = crate::camera::position().ok_or("the drawn camera isn't known")?;
        let at = read::<Placement>(debug + PLACEMENT).ok_or("camera 0 unreadable")?.world();
        let off = (0..3).map(|i| (at[i] - f64::from(drawn[i])).abs()).fold(0.0, f64::max);
        if off > 1.0 {
            return Err(NOT_ON_SCREEN);
        }
        let world = read::<usize>(core + game.world).filter(|&w| w != 0).ok_or("no road physics world")?;

        let mode = read::<u32>(game.allocator_mode).ok_or("the factory's mode unreadable")?;
        if mode == 4 {
            return Err("the factory's mode is 4 (the scene gives up there too)");
        }
        let allocator = read::<usize>(game.allocator_table + mode as usize * 8)
            .filter(|&a| a != 0)
            .ok_or("no allocator for the factory")?;
        let camera = (game.factory)(allocator as *mut u8);
        if camera.is_null() {
            return Err("the game's factory made no walking camera");
        }
        if class_name(&game.image, camera as usize).as_deref() != Some("walking_camera") {
            // Not what the scene gets: left alone (a leak, no worse).
            return Err("the factory's object isn't a walking_camera");
        }
        let vtable = read::<usize>(camera as usize).ok_or("no vtable")?;
        let activate = read::<usize>(vtable + ACTIVATE_SLOT * 8).ok_or("no activate")?;
        let input = input_of(&game.image, activate).ok_or("the walking camera's activate isn't as known")?;
        let saved = Input {
            context_was: read::<u64>(input.0 + input.1).ok_or("input unreadable")?,
            flag_was: read::<u8>(input.0 + input.2).ok_or("input unreadable")?,
            input: input.0,
            context: input.1,
            flag: input.2,
            apply: input.3,
        };

        // Held as the scene's smart pointer holds it, through the game's own assignment.
        let mut held: *mut u8 = std::ptr::null_mut();
        (game.assign)(&mut held, camera);
        (camera.add(WALKING_MODE) as *mut u32).write(0);

        // Out by the door of the seat sat on (`seats`: the passenger's by theirs, the bed by the driver's), from it.
        let (out_by, out_from) = seats::way_out(truck);
        let door = door_of(truck, out_by);
        let placement = Placement::at(door, truck.heading);
        log!("character: walking camera {camera:p} at {door:.2?} (head {:?}), world {world:#x}", truck.head);
        (game.start)(camera, &placement, world as *mut u8);
        log!("character: started");
        std::mem::transmute::<usize, Activate>(activate)(camera);
        let body = match game.physics.as_ref() {
            Some(physics) => match no_vehicle_layer(physics, camera) {
                Ok(body) => {
                    // Thinner, so it passes where a person would (before the bumping shape, made as it is).
                    if let Err(why) = thin_capsule(physics, camera, body.0, body.1) {
                        log!("character: the capsule as the game's (not thinner): {why}");
                    }
                    Some(body)
                }
                Err(why) => {
                    log!("character: the capsule stays on the game's layer (it can damage the truck): {why}");
                    None
                }
            },
            None => {
                log!("character: the capsule stays on the game's layer (it can damage the truck): not found");
                None
            }
        };
        // The look starts where camera 0 looks (its angles: heading, pitch), the pitch a little down.
        let angles = read::<[f32; 2]>(debug + CAMERA_ANGLES).unwrap_or_default();
        let pitch = (angles[1] + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
        let look = (angles[0].rem_euclid(std::f32::consts::TAU), pitch.clamp(-PITCH_DOWN, PITCH_UP).min(START_PITCH));
        LOOK_DX.store(0, Ordering::Release);
        LOOK_DY.store(0, Ordering::Release);
        let mut walking = Walking {
            camera: held,
            debug: debug as *mut u8,
            input: saved,
            last: Instant::now(),
            away: 0,
            body,
            bump: None,
            traffic: None,
            cab: None,
            person: None,
            third_person: false,
            hide_body: false,
            body_yaw: 0.0,
            turn_rate: 0.0,
            lean: 0.0,
            last_at: None,
            look_yaw: look.0,
            look_pitch: look.1,
            step_clock: 0.0,
            last_steps: None,
            moving: false,
            flip_for: 0.0,
            by_keys: false,
            run_hold: 0.0,
            pace_limit: WALK_SPEED,
            setting_off: false,
            ran: false,
            jump_pending: false,
            left_at: None,
            crouch_depth: 0.0,
            apart: None,
            crouches: false,
            crouch_shift: [0.0; 2],
            last_gait: None,
            bob: 0.0,
            at_crank: AtCrank::default(),
            at_tank: AtTank::default(),
            paces: paces(&game.image, held),
            grounded: 0,
            airborne: false,
            falling: false,
            jump_ground: None,
            jump_was_down: true,
            meter: meter::Meter::default(),
            climb: None,
            descend: Some(climb::Climb::out(truck, out_by, out_from)),
            flashlight: None,
            nozzle: None,
            chair: None,
            room: None,
            stay: None,
            seat: None,
            hose: None,
            nozzle_shake: 0.0,
            wash_was_third: None,
            flashlight_was_third: None,
            gesture_from_first: false,
            habits: habits::Habits::default(),
            relieved: 0.0,
            meal: meals::Meal::default(),
            eats: None,
            taken: None,
            gesture_asked: None,
            gesture_keys: 0,
            gesture_carried: false,
            camera_reach: 0.0,
            zoom: 0.0,
            pushed_for: 0.0,
            skip_descend: false,
        };
        // Bumping into the truck without damaging it, from the start (owner 2026-11-04: on when getting out, off
        // when getting back in, where `stop` lets the shape go).
        if let Some(physics) = game.physics.as_ref()
            && let Err(why) = bump_on(physics, &mut walking)
        {
            log!("character: walking through the truck (no damage): {why}");
        }
        // First person at first, as the driver gets out with their own eyes (owner 2026-11-05, after testing his
        // own character: "it doesn't make sense to get out in third person"); V changes, the key bar says so.
        set_third_person(game, &mut walking, false, false);
        // No phone getting out: the person has no animation holding it there.
        crate::bridge::put_phone_away("getting out of the truck");
        // The driver's door opens as they get up off the seat (`steps::door`).
        steps::door(steps::Door::Open, 0.0);
        log!("character: walking (F8 again to stop, V first/third person)");
        Ok(walking)
    }
}

/// Puts the walking camera's capsule on the layer that meets no vehicle (so it never damages one); its body and
/// physics system.
///
/// # Safety
/// On the game's main thread, `camera` a walking camera its start made, `physics` as `locate` found it.
unsafe fn no_vehicle_layer(physics: &Physics, camera: *mut u8) -> Result<(*mut u8, *mut u8), &'static str> {
    // SAFETY: reads guarded; the game's own set_layer, called as its start calls it.
    unsafe {
        let body = read::<usize>(camera as usize + physics.body).filter(|&b| b != 0).ok_or("no capsule body")?;
        let world = read::<usize>(camera as usize + physics.world).filter(|&w| w != 0).ok_or("no capsule world")?;
        let system = read::<usize>(world + physics.system).filter(|&s| s != 0).ok_or("no physics system")?;
        let field = read::<u32>(body + physics.layer_field).ok_or("the body's layer unreadable")?;
        if (field >> 6) & 0x3f != 0x12 {
            return Err("the capsule isn't on layer 18 (not as known)");
        }
        (physics.set_layer)(body as *mut u8, BODY_LAYER);
        log!("character: the capsule on layer {BODY_LAYER} (no vehicle: no damage)");
        Ok((body as *mut u8, system as *mut u8))
    }
}

/// The capsule's radius walking (metres; the game's is 0.6, 1.2 m wide: owner 2026-11-19, "he catches on a lot,
/// between the truck and a thing he gets stuck; make the cylinder thinner"): about a person's shoulders.
const THIN_RADIUS: f32 = 0.3;

/// The game's capsule swapped for a thinner one (`THIN_RADIUS`), as tall: its straight part longer by what the
/// radius loses at each end, so the feet and the head stay where they were (`feet_under` reads the same 1.05 m
/// from the middle to the bottom). The physics is PhysX's under the game's shapes: the sizes the shape keeps are
/// a copy, so a new shape is made (the game's own `create_shape`, in the same body, as `bump_on` makes its own),
/// the game's let go (as the camera's destructor does), and the new one put where the camera keeps its shape, for
/// the destructor to let go later.
///
/// # Safety
/// On the game's main thread, `camera` a walking camera its start made, `body`/`system` as `no_vehicle_layer`
/// returned them.
unsafe fn thin_capsule(physics: &Physics, camera: *mut u8, body: *mut u8, system: *mut u8) -> Result<(), &'static str> {
    // SAFETY: reads guarded; the game's own functions, called as its start and the camera's destructor call them.
    unsafe {
        let slot = camera.add(physics.shape).cast::<usize>();
        let old = slot.read_unaligned();
        if old == 0 {
            return Err("no capsule shape");
        }
        let straight = read::<f32>(old + 0x1c).ok_or("capsule unreadable")?;
        let radius = read::<f32>(old + 0x18).ok_or("capsule unreadable")?;
        if !(0.05..3.0).contains(&straight) || !(0.05..3.0).contains(&radius) {
            return Err("the capsule's size isn't as known");
        }
        if radius <= THIN_RADIUS {
            return Ok(());
        }
        let new_straight = straight + 2.0 * (radius - THIN_RADIUS);
        let kind = read::<i32>(system as usize + physics.kind).filter(|k| (0..8).contains(k)).ok_or("no kind")?;
        let margin = read::<f32>(physics.margins + kind as usize * 4).ok_or("no margin")?;
        let turn = f32::from_bits(SHAPE_TURN);
        let local = Placement { rotation: [turn, turn, 0.0, 0.0], ..Placement::default() };
        let thin = (physics.create_shape)(system, body, new_straight, THIN_RADIUS, margin, &local);
        if thin.is_null() {
            return Err("the game made no shape");
        }
        let shape_vtable = read::<usize>(thin as usize).ok_or("no shape vtable")?;
        let set: SetShapeLayer = std::mem::transmute(
            read::<usize>(shape_vtable + physics.shape_layer_slot).ok_or("no shape layer setter")?,
        );
        set(thin, BODY_LAYER);
        let system_vtable = read::<usize>(system as usize).ok_or("no system vtable")?;
        let destroy: DestroyShape = std::mem::transmute(
            read::<usize>(system_vtable + physics.destroy_shape_slot).ok_or("no shape destroyer")?,
        );
        destroy(system, old as *mut u8);
        slot.write_unaligned(thin as usize);
        log!(
            "character: the capsule thinner: radius {radius:.2} -> {THIN_RADIUS:.2} m, straight part {straight:.2} -> {new_straight:.2} m"
        );
        Ok(())
    }
}

/// A second shape, like the capsule's, in its body, on the layer that bumps into the truck without damaging it
/// (kept until walking ends, then let go as the game lets go of the capsule's own: `stop`).
///
/// # Safety
/// On the game's main thread, `walking` as `start` made it.
unsafe fn bump_on(physics: &Physics, walking: &mut Walking) -> Result<(), &'static str> {
    let Some((body, system)) = walking.body else { return Err("the capsule isn't on WestPlay's layer") };
    // SAFETY: reads guarded; the game's own functions, called as its start calls them (the shape made as the
    // capsule's is, in the same body); the layer field written as the game's attach writes it.
    unsafe {
        let shape = match walking.bump {
            Some(shape) => shape,
            None => {
                let capsule = read::<usize>(walking.camera as usize + physics.shape)
                    .filter(|&s| s != 0)
                    .ok_or("no capsule shape")?;
                let a = read::<f32>(capsule + 0x1c).ok_or("capsule unreadable")?;
                let b = read::<f32>(capsule + 0x18).ok_or("capsule unreadable")?;
                if !(0.05..3.0).contains(&a) || !(0.05..3.0).contains(&b) {
                    return Err("the capsule's size isn't as known");
                }
                let kind =
                    read::<i32>(system as usize + physics.kind).filter(|k| (0..8).contains(k)).ok_or("no kind")?;
                let margin = read::<f32>(physics.margins + kind as usize * 4).ok_or("no margin")?;
                let turn = f32::from_bits(SHAPE_TURN);
                let local = Placement { rotation: [turn, turn, 0.0, 0.0], ..Placement::default() };
                let shape = (physics.create_shape)(system, body, a, b, margin, &local);
                if shape.is_null() {
                    return Err("the game made no shape");
                }
                // And the one bumping into the traffic, as it.
                let traffic = (physics.create_shape)(system, body, a, b, margin, &local);
                if !traffic.is_null() {
                    walking.traffic = Some(traffic);
                }
                // And the one bumping into the cab, as it.
                let cab = (physics.create_shape)(system, body, a, b, margin, &local);
                if !cab.is_null() {
                    walking.cab = Some(cab);
                }
                shape
            }
        };
        walking.bump = Some(shape);
        let vtable = read::<usize>(shape as usize).ok_or("no shape vtable")?;
        let set: SetShapeLayer =
            std::mem::transmute(read::<usize>(vtable + physics.shape_layer_slot).ok_or("no shape layer setter")?);
        set(shape, BUMP_LAYER);
        if let Some(traffic) = walking.traffic
            && let Some(vtable) = read::<usize>(traffic as usize)
            && let Some(setter) = read::<usize>(vtable + physics.shape_layer_slot)
        {
            std::mem::transmute::<usize, SetShapeLayer>(setter)(traffic, TRAFFIC_LAYER);
            log!("character: bumping into the traffic (a shape on layer {TRAFFIC_LAYER})");
        }
        if let Some(cab) = walking.cab
            && let Some(vtable) = read::<usize>(cab as usize)
            && let Some(setter) = read::<usize>(vtable + physics.shape_layer_slot)
        {
            std::mem::transmute::<usize, SetShapeLayer>(setter)(cab, CAB_LAYER);
            log!("character: bumping into the cab (a shape on layer {CAB_LAYER})");
        }
        let field = body.add(physics.layer_field).cast::<u32>();
        field.write_unaligned((field.read_unaligned() & !0xfc0) | MIXED_LAYERS << 6);
        log!("character: bumping on (a shape on layer {BUMP_LAYER}: hits the truck, no damage)");
        Ok(())
    }
}

/// A frame of walking: the walking camera's own update, then camera 0 put where it is.
///
/// # Safety
/// On the game's main thread, `state.walking` as `start` made it.
unsafe fn step(state: &mut State) -> Result<(), &'static str> {
    let Some(walking) = state.walking.as_mut() else { return Ok(()) };
    // SAFETY: the walking camera is held (one reference) and its vtable is the game's; camera 0 is the game's
    // own, read guarded before it's written.
    unsafe {
        let now = Instant::now();
        let dt = now.duration_since(walking.last).as_secs_f32().clamp(0.0, 0.1);
        walking.last = now;
        let vtable = read::<usize>(walking.camera as usize).ok_or("the walking camera is gone")?;
        let update: Update = std::mem::transmute(read::<usize>(vtable + UPDATE_SLOT * 8).ok_or("no update")?);
        let before = read::<Placement>(walking.debug as usize + PLACEMENT).ok_or("camera 0 is gone")?;
        // The look: the mouse is the plugin's while walking (`input` gives it here, none to the game), so the
        // view's turn and the third-person camera's place are worked out together, in the same frame (owner
        // 2026-11-05: turning the camera "shook": camera 0 turned by the mouse after the plugin had placed it).
        let rate = LOOK_RATE * sensitivity() as f32 / 100.0;
        let (dx, dy) = (LOOK_DX.swap(0, Ordering::AcqRel), LOOK_DY.swap(0, Ordering::AcqRel));
        // The wheel of gestures open: the mouse is its own, the view still.
        let (dx, dy) = if crate::gesture_wheel::mouse(dx, dy) { (0, 0) } else { (dx, dy) };
        walking.look_yaw = (walking.look_yaw - dx as f32 * rate).rem_euclid(std::f32::consts::TAU);
        walking.look_pitch = (walking.look_pitch - dy as f32 * rate).clamp(-PITCH_DOWN, PITCH_UP);
        let look = look_rotation(walking.look_yaw, walking.look_pitch);
        // The walking camera turned that way, so its steps go where the player looks.
        (walking.camera.add(YAW) as *mut f32).write_unaligned(walking.look_yaw);
        // Its controls from the walking keys (kept from the game, which leaves them up).
        for (i, &key) in CONTROL_KEYS.iter().enumerate() {
            let Some(control) = read::<usize>(walking.camera as usize + CONTROLS + i * 0x10).filter(|&c| c != 0) else {
                continue;
            };
            if read::<u32>(control + CONTROL_STATE).is_some() {
                // Held still (signing, coupling: `freight`): every walking key as let go.
                let held = !walking.indoors() && !held_still() && really_down(VIRTUAL_KEY(virtual_key(key)));
                let value = if held { DOWN } else { 0 };
                ((control + CONTROL_STATE) as *mut u32).write(value);
            }
        }
        update(walking.camera, dt);
        // At a person's pace (the walking camera's are 4 m/s, 8 running: the walking person's feet would slide).
        let running = !only_walks() && !refuel::hands_full() && !room::basket_in_hand() && !crate::needs::cannot_run() && really_down(VIRTUAL_KEY(virtual_key(CONTROL_KEYS[RUN])));
        if only_walks() {
            walking.run_hold = 0.0;
        }
        // No running with the phone out (no animation for it): it's put away as the person sets off running.
        if running && walking.moving && walking.paces {
            crate::bridge::put_phone_away("running");
        }
        // Crouching (Ctrl) is the plugin's: the walking camera's own crouch did nothing (owner 2026-11-05, "the
        // crouch doesn't work"): the eyes down (`crouch_depth`), slower, the person's crouch if it has one.
        let crouch_held =
            !at_gesture() && really_down(VIRTUAL_KEY(virtual_key(CONTROL_KEYS[CROUCH_CONTROL])))
                || KNEELING.load(Ordering::Acquire);
        walking.crouches = crouch_held && !walking.airborne;
        // As far down as the person's head goes: on the knee, or walking crouched (higher), a part of their eyes'
        // height (measured in Blender on the woman's: 1.42 m standing, 0.71 on the knee, 1.11 walking crouched).
        let name = CHARACTER_PEOPLE.get(chosen_person()).copied().unwrap_or_default();
        let (eyes, low) = (person::eye_height(name) as f32, person::crouched_eyes(name));
        let walks_crouched = walking.person.as_ref().is_some_and(person::Body::walks_crouched);
        let target = match (crouch_held, walks_crouched) {
            (false, _) => 0.0,
            (true, false) => eyes * low.knee_drop,
            (true, true) => eyes * low.walk_drop,
        };
        let step = CROUCH_EASE * dt;
        walking.crouch_depth += (target - walking.crouch_depth).clamp(-step, step);
        let shift = match (crouch_held, walks_crouched) {
            // Running, the body leans: its head ahead of the feet as well (owner 2026-11-06: running, "inside the body").
            (false, _) if running && walking.moving => [eyes * RUN_HEAD_AHEAD, 0.0],
            (false, _) => [0.0, 0.0],
            (true, false) => [eyes * low.knee_ahead, 0.0],
            (true, true) => [eyes * low.walk_ahead, eyes * low.walk_right],
        };
        for (now, to) in walking.crouch_shift.iter_mut().zip(shift) {
            *now += (to - *now).clamp(-CROUCH_SHIFT_EASE * dt, CROUCH_SHIFT_EASE * dt);
        }
        if walking.paces
            && let Some((body, _)) = walking.body
        {
            let most = if crouch_held {
                CROUCH_SPEED
            } else if running || walking.run_hold > 0.0 {
                RUN_SPEED
            } else {
                // A person's own pace if it has one (padrão v1.1: the body at its feet's pace, no sliding).
                person::walk_speed(name).unwrap_or(WALK_SPEED)
            };
            // On the move, from one pace to the other as the animation does (`person::Shift`), not at once; setting off,
            // with the first step, for a person who has one (`person::Go`).
            let sets_off = !crouch_held && walking.person.as_ref().is_some_and(person::Body::sets_off);
            let key = !held_still()
                && (0..4).any(|i| really_down(VIRTUAL_KEY(virtual_key(CONTROL_KEYS[i]))));
            let still = velocity_of(body).is_none_or(|v| v[0].hypot(v[2]) < 0.05);
            if !walking.moving && (!sets_off || !key && still) {
                walking.pace_limit = if sets_off { most * if running { RUN_OFF_AT } else { WALK_OFF_AT } } else { most };
                walking.setting_off = sets_off;
            } else {
                walking.pace_limit = toward_pace(walking.pace_limit, most, walking.setting_off, dt);
                walking.setting_off &= walking.pace_limit < most;
            }
            limit_speed(body, walking.pace_limit);
            // To the tank by themselves, the nozzle in the hand (`refuel`).
            walking.at_tank.step(dt);
            let to_tank = read::<Placement>(walking.camera as usize + PLACEMENT)
                .and_then(|at| walking.at_tank.walk(at.world(), dt));
            if let Some([x, z]) = to_tank
                && let Some(mut velocity) = velocity_of(body)
            {
                (velocity[0], velocity[2]) = (x, z);
                set_velocity(body, &velocity);
                walking.by_keys = false;
            }
            // To the trailer's crank by themselves (`freight`): straight there, at an easy walk.
            let spot = if WALK_TO_CRANK.load(Ordering::Acquire) { *CRANK_SPOT.lock().unwrap() } else { None };
            if let Some(spot) = spot
                && let Some(at) = read::<Placement>(walking.camera as usize + PLACEMENT).map(|at| at.world())
                && let Some(mut velocity) = velocity_of(body)
            {
                let (dx, dz) = (spot.feet[0] - at[0], spot.feet[1] - at[2]);
                let left = dx.hypot(dz);
                let to = &mut walking.at_crank;
                let slow = to.walked > 0.3 && to.left - left < 0.15 * f64::from(dt);
                to.stuck = if slow { to.stuck + dt } else { 0.0 };
                to.walked += dt;
                to.left = left;
                let there = left <= TO_CRANK_NEAR || to.walked >= TO_CRANK_FOR || to.stuck >= TO_CRANK_STUCK;
                let speed = if there { 0.0 } else { (left * 4.0).clamp(0.35, TO_CRANK_SPEED) };
                let along = if left > 1e-6 { speed / left } else { 0.0 };
                (velocity[0], velocity[2]) = ((dx * along) as f32, (dz * along) as f32);
                set_velocity(body, &velocity);
                walking.by_keys = false;
                if there {
                    log!("character: at the crank, {left:.2} m from its place after {:.1} s", to.walked);
                    WALK_TO_CRANK.store(false, Ordering::Release);
                }
            } else {
                (walking.at_crank.walked, walking.at_crank.stuck) = (0.0, 0.0);
                // The arms on their way with the key let go: the step goes on under them, the way the body faces.
                let carries = GESTURE_CARRIES.load(Ordering::Acquire) && !key && walking.third_person;
                if carries && let Some(mut velocity) = velocity_of(body) {
                    let speed = walking.pace_limit;
                    (velocity[0], velocity[2]) = (-walking.body_yaw.sin() * speed, -walking.body_yaw.cos() * speed);
                    // (In the shop's room the body stays at its door.)
                    if !walking.indoors() {
                        set_velocity(body, &velocity);
                    }
                    walking.by_keys = false;
                } else if std::mem::take(&mut walking.gesture_carried) && !key {
                    walking.by_keys = true;
                }
                walking.gesture_carried |= carries;
            }
        }
        // The walking animation played faster running, its steps keeping up with the ground (the game has no
        // running person: `INVESTIGACAO.md` §7.2); with the walking camera's own pace, as it always was. A person
        // with a running animation of its own (WestPlay's) runs with that one, as it is.
        let own_run = match walking.person.as_ref() {
            Some(body) => body.runs(),
            None => person::gaits(CHARACTER_PEOPLE.get(chosen_person()).copied().unwrap_or_default()).1.is_some(),
        };
        let pace = if running && walking.paces && !own_run { RUN_SPEED / WALK_SPEED } else { 1.0 };
        let jump_down = !at_gesture() && !walking.indoors() && really_down(VIRTUAL_KEY(virtual_key(CONTROL_KEYS[JUMP])));
        if walking.paces
            && let Some((body, _)) = walking.body
            && let Some(mut velocity) = velocity_of(body)
        {
            walking.grounded = if velocity[1].abs() < STILL_UP_DOWN { walking.grounded + 1 } else { 0 };
            if walking.airborne && velocity[1] < -COMING_DOWN {
                walking.falling = true;
            }
            // Why Space didn't jump, in the log (owner 2026-11-05: "running, Space does nothing").
            // On the ground: still a few frames, or on the move not rising or falling fast (running, the capsule goes
            // up and down over the ground: 0.2 to 1.8 m/s, owner's log 2026-11-05, and Space never jumped).
            let on_ground = !walking.airborne
                && !walking.jump_pending
                && (walking.grounded >= GROUNDED_FRAMES || walking.moving && velocity[1].abs() < MOVING_UP_DOWN);
            if jump_down && !walking.jump_was_down && !on_ground {
                log!(
                    "character: no jump: not on the ground yet ({} of {GROUNDED_FRAMES} frames still, up/down {:.2} m/s, \
                     running {running}, in the air {})",
                    walking.grounded,
                    velocity[1],
                    walking.airborne
                );
            }
            let own_jump = walking.person.as_ref().is_some_and(|shown| shown.jumps(walking.moving));
            // Standing still, WestPlay's own people don't jump (`Body::stays_down`: the standard, owner 2026-11-06).
            let stays_down = walking.person.as_ref().is_some_and(|shown| shown.stays_down(walking.moving));
            if jump_down && !walking.jump_was_down && on_ground && stays_down {
                log!("character: no jump standing still (only on the move)");
            }
            if jump_down && !walking.jump_was_down && on_ground && !stays_down {
                log!("character: jump{}", if own_jump { " (its animation first)" } else { "" });
                // Its animation, if the person has one (the woman): the physics' jump as its feet leave the ground
                // (at once on the move, after the crouch standing).
                if own_jump && let Some(shown) = walking.person.as_mut() {
                    shown.jump(walking.moving);
                }
                walking.jump_pending = true;
            }
            // Off the ground: as its jump's animation comes to it, or at once without one (the man, no body).
            let leaves = walking.jump_pending
                && walking.person.as_ref().is_none_or(|shown| !shown.jump_playing() || shown.taking_off());
            if leaves {
                velocity[1] = JUMP_SPEED;
                set_velocity(body, &velocity);
                walking.grounded = 0;
                walking.airborne = true;
                walking.falling = false;
                walking.jump_pending = false;
                walking.left_at = Some(Instant::now());
                walking.meter.jumped();
            } else if walking.airborne
                && ((walking.falling && walking.grounded >= 2)
                    || walking.left_at.is_none_or(|left| left.elapsed().as_secs_f32() > LONGEST_IN_AIR))
            {
                // Landed: a step's sound (and how long it was in the air, for the log: its animation's is ~0.6 s).
                walking.airborne = false;
                if let Some(left) = walking.left_at.take() {
                    log!("character: landed after {:.2} s in the air", left.elapsed().as_secs_f32());
                }
                steps::play(running);
            }
        }
        // Space seen at all, for the log (with Shift held, running, it didn't jump: owner 2026-11-05).
        if jump_down && !walking.jump_was_down {
            log!("character: Space (running {running}, walking {}, paces {})", walking.moving, walking.paces);
        }
        walking.jump_was_down = jump_down;
        let mut placement = read::<Placement>(walking.camera as usize + PLACEMENT).ok_or("no placement")?;
        // In a jump, how high the walking camera (where the body is put from) goes, for the log (`meter`).
        let up = walking.body.filter(|_| walking.paces).and_then(|(body, _)| velocity_of(body)).map(|v| v[1]);
        walking.meter.height(dt, placement.world()[1], up);
        // Where it is, turned where the player looks.
        placement.rotation = look;
        // Camera 0 still drawn? (What was put there last frame, moved by at most its own step.)
        if let Some(drawn) = crate::camera::position() {
            let at = before.world();
            let off = (0..3).map(|i| (at[i] - f64::from(drawn[i])).abs()).fold(0.0, f64::max);
            walking.away = if off > 5.0 { walking.away + 1 } else { 0 };
            if walking.away > 30 {
                return Err("camera 0 isn't on screen any more");
            }
        }
        // In third person, camera 0 behind the player's head and the game's person on their feet.
        let under = feet_under(walking, state.game.as_ref().and_then(|g| g.as_ref()).and_then(|g| g.physics.as_ref()));
        // For the others in the multiplayer: in the shop's room, the player's at its door.
        *PLAYER_WORLD_POS.lock().unwrap_or_else(|e| e.into_inner()) = Some(placement.world());
        // In that room, moved by the plugin (`room`), and shown there.
        if walking.indoors() {
            let keys = if held_still() {
                0
            } else {
                (0..4).fold(0u8, |keys, i| keys | u8::from(really_down(VIRTUAL_KEY(virtual_key(CONTROL_KEYS[i])))) << i)
            };
            let carries = GESTURE_CARRIES.load(Ordering::Acquire) && walking.third_person;
            let way = indoors::way(keys, walking.look_yaw).or_else(|| carries.then(|| ahead_of(walking.body_yaw, 1.0)));
            let speed = match (walking.paces, running) {
                (true, _) => walking.pace_limit + GAME_ADDS,
                (false, true) => RUN_SPEED,
                (false, false) => WALK_SPEED,
            };
            let feet = if let Some(room) = walking.room.as_mut() {
                room.walk(way, walking.look_yaw, speed, dt);
                room.there().then(|| room.feet())
            } else if let Some(stay) = walking.stay.as_mut() {
                stay.walk(way, walking.look_yaw, speed, dt);
                stay.there().then(|| stay.feet())
            } else {
                None
            };
            if let Some([x, y, z]) = feet {
                placement = Placement { rotation: look, ..Placement::at([x, y + under, z], 0.0) };
            }
        }
        // In first person, the eyes moving with the steps (`bob`: owner 2026-11-05, "movement walking, more real").
        // In a jump, the third-person camera at the height it left from (`jump_ground`), lower if the player falls
        // lower (off a step); back with them as they land.
        let [ex, ey, ez] = placement.world();
        PLAYER_BODY_VISIBLE.store(walking.third_person && !walking.hide_body, Ordering::Release);
        let camera_y = if walking.airborne {
            ey.min(*walking.jump_ground.get_or_insert(ey))
        } else {
            walking.jump_ground = None;
            ey
        };
        // At the person's own eye height (the walking camera's eyes are `under` over the feet).
        let first_person_eyes = {
            let eyes = person::eye_height(CHARACTER_PEOPLE.get(chosen_person()).copied().unwrap_or_default());
            let down = under - eyes + f64::from(walking.crouch_depth);
            Placement { rotation: placement.rotation, ..Placement::at([ex, ey - down, ez], 0.0) }
        };
        // The wheel's turns since last frame: in third person they bring the camera nearer or farther; in first
        // person they're dropped (none saved up for the next V).
        let wheel = ZOOM_WHEEL.swap(0, Ordering::AcqRel);
        let sat = f64::from(walking.person.as_ref().and_then(person::Body::sat).unwrap_or(0.0));
        let drawn_from = if walking.third_person {
            if wheel != 0 {
                let chosen = zoomed(zoom_chosen(), wheel);
                ZOOM_CHOSEN_MM.store((chosen * 1000.0).round() as u32, Ordering::Relaxed);
            }
            let chosen = zoom_chosen();
            walking.zoom = if walking.zoom == 0.0 { chosen } else { eased(walking.zoom, chosen, dt) };
            let held = Placement { rotation: placement.rotation, ..Placement::at([ex, camera_y, ez], 0.0) };
            let behind = behind(&held, under, walking.zoom);
            let pivot = [ex, camera_y - under + PIVOT_OVER_FEET, ez];
            let [x, y, z] = match walking.room.as_mut().filter(|room| room.there()) {
                Some(room) => room.camera(pivot, behind.world(), dt),
                None => match walking.stay.as_mut().filter(|stay| stay.there()) {
                    Some(stay) => stay.camera(pivot, behind.world(), dt),
                    None => pulled_in(walking, pivot, behind.world(), dt),
                },
            };
            Placement {
                rotation: behind.rotation,
                ..Placement::at([x, y - f64::from(walking.crouch_depth) * 0.5 - sat * SITTING_LOWER, z], 0.0)
            }
        } else {
            if walking.camera_reach != 0.0 {
                walking.camera_reach = 0.0;
                crate::ray::camera_stop();
            }
            let eyes = bob(walking, &first_person_eyes, dt);
            let turned = f64::from(f32::from_bits(CRANK_TURNED.load(Ordering::Acquire)));
            let eyes =
                crank_eyes(&walking.at_crank, &eyes, if CRANK_UP.load(Ordering::Acquire) { turned } else { -turned });
            let eyes = walking.at_tank.eyes(eyes);
            match walking.seat {
                Some(seat) => {
                    let name = CHARACTER_PEOPLE.get(chosen_person()).copied().unwrap_or_default();
                    seated_eyes(&eyes, (&seat, walking.body_yaw), name, walking.look_yaw, sat)
                }
                None => eyes,
            }
        };
        let (mut cam_yaw, mut cam_pitch) = (walking.look_yaw, walking.look_pitch);
        let mut drawn_from = drawn_from;
        if !walking.third_person
            && let Some(eyes) = walking.stay.as_ref().and_then(hotel::Stay::lying_eyes)
        {
            drawn_from = Placement { rotation: look_rotation(cam_yaw, cam_pitch), ..Placement::at(eyes, 0.0) };
        }
        if let Some((at, yaw, pitch)) = walking.stay.as_ref().and_then(|stay| stay.at_screen(drawn_from.world(), cam_yaw, cam_pitch)) {
            (cam_yaw, cam_pitch) = (yaw, pitch);
            drawn_from = Placement { rotation: look_rotation(yaw, pitch), ..Placement::at(at, 0.0) };
        }
        (walking.debug.add(PLACEMENT) as *mut Placement).write_unaligned(drawn_from);
        // And camera 0's own angles (it works its turn out of them each frame: heading, then pitch, both
        // radians 0..2π), so it keeps the plugin's.
        (walking.debug.add(CAMERA_ANGLES) as *mut [f32; 2])
            .write_unaligned([cam_yaw, cam_pitch.rem_euclid(std::f32::consts::TAU)]);
        crate::name_tags::camera_on_foot(drawn_from.world(), cam_yaw, cam_pitch);
        // Update floating 3D speech bubble above the police officer (PRF), fuel attendant, or freight clerk.
        let in_room = walking.indoors();
        let lang = notice::language();
        let by_room = walking.room.as_ref().and_then(|room| {
            let near = room.near()?;
            Some((room.words(&near, lang), near.world, near.reach, near.far))
        });
        let by_stay = || {
            let stay = walking.stay.as_ref()?;
            let near = stay.near()?;
            Some((stay.words(&near, lang), near.world, near.reach, near.far))
        };
        if let Some(((kind, detail_text), world, in_range, distance_m)) = by_room.or_else(by_stay) {
            crate::fuel_bubble::set(Some(crate::fuel_bubble::BubbleState {
                kind,
                world,
                cam_pos: drawn_from.world(),
                cam_yaw: walking.look_yaw,
                cam_pitch: walking.look_pitch,
                detail_text,
                language: lang.to_owned(),
                in_range,
                distance_m,
            }));
        } else if in_room {
            crate::fuel_bubble::set(None);
        } else if let Some((world, detail_text, in_range, distance_m)) =
            inspection::bubble_target(state.inspection.as_ref(), placement.world())
        {
            let lang = notice::language();
            crate::fuel_bubble::set(Some(crate::fuel_bubble::BubbleState {
                kind: crate::fuel_bubble::BubbleKind::PoliceInspection,
                world,
                cam_pos: drawn_from.world(),
                cam_yaw: walking.look_yaw,
                cam_pitch: walking.look_pitch,
                detail_text,
                language: lang.to_owned(),
                in_range,
                distance_m,
            }));
        } else if let Some((world, total, gallons, in_range, distance_m)) =
            refuel::bubble_target(state.refuel.as_ref(), placement.world())
        {
            let lang = notice::language();
            let sign = crate::fuel_meter::money_sign(lang, gallons);
            let num = format!("{total:.2}");
            let num = if matches!(lang, "pt" | "es") { num.replace('.', ",") } else { num };
            crate::fuel_bubble::set(Some(crate::fuel_bubble::BubbleState {
                kind: crate::fuel_bubble::BubbleKind::FuelPayment,
                world,
                cam_pos: drawn_from.world(),
                cam_yaw: walking.look_yaw,
                cam_pitch: walking.look_pitch,
                detail_text: format!("{sign} {num}"),
                language: lang.to_owned(),
                in_range,
                distance_m,
            }));
        } else {
            let pump = refuel::pump_bubble(state.refuel.as_ref(), placement.world());
            let freight = freight::bubble_target(state.freight.as_ref(), placement.world());
            let shop = shop::bubble(state.shop.as_ref(), placement.world());
            let hotel = hotel::bubble(state.hotel.as_ref(), placement.world());
            if let Some((world, back, in_range, distance_m)) = pump.filter(|p| p.2) {
                let detail_text = match lang {
                    "pt" => "Mangueira",
                    "es" => "Manguera",
                    _ => "Hose",
                };
                crate::fuel_bubble::set(Some(crate::fuel_bubble::BubbleState {
                    kind: if back { crate::fuel_bubble::BubbleKind::PumpPut } else { crate::fuel_bubble::BubbleKind::PumpTake },
                    world,
                    cam_pos: drawn_from.world(),
                    cam_yaw: walking.look_yaw,
                    cam_pitch: walking.look_pitch,
                    detail_text: detail_text.to_owned(),
                    language: lang.to_owned(),
                    in_range,
                    distance_m,
                }));
            } else if let Some((world, is_delivery, cargo_label, in_range, distance_m)) =
                freight.filter(|_| pump.is_none())
            {
                let fallback = match (is_delivery, lang) {
                    (false, "pt") => "Retirar nota fiscal",
                    (false, "es") => "Recoger factura",
                    (false, _) => "Collect papers",
                    (true, "pt") => "Entregar nota fiscal",
                    (true, "es") => "Entregar factura",
                    (true, _) => "Hand in papers",
                };
                let detail_text = if cargo_label.is_empty() { fallback.to_owned() } else { cargo_label };
                crate::fuel_bubble::set(Some(crate::fuel_bubble::BubbleState {
                    kind: if is_delivery {
                        crate::fuel_bubble::BubbleKind::FreightDelivery
                    } else {
                        crate::fuel_bubble::BubbleKind::FreightPickup
                    },
                    world,
                    cam_pos: drawn_from.world(),
                    cam_yaw: walking.look_yaw,
                    cam_pitch: walking.look_pitch,
                    detail_text,
                    language: lang.to_owned(),
                    in_range,
                    distance_m,
                }));
            } else {
                // Show shop and hotel balloons together so marking both nearby never hides the hotel's.
                let mut bubbles = Vec::new();
                if let Some((world, in_range, distance_m)) = shop {
                    let detail_text = match lang {
                        "pt" => "Entrar na loja",
                        "es" => "Entrar en la tienda",
                        _ => "Enter the shop",
                    };
                    bubbles.push(crate::fuel_bubble::BubbleState {
                        kind: crate::fuel_bubble::BubbleKind::Shop,
                        world,
                        cam_pos: drawn_from.world(),
                        cam_yaw: walking.look_yaw,
                        cam_pitch: walking.look_pitch,
                        detail_text: detail_text.to_owned(),
                        language: lang.to_owned(),
                        in_range,
                        distance_m,
                    });
                }
                if let Some((world, in_range, distance_m)) = hotel {
                    let detail_text = match lang {
                        "pt" => "Entrar no hotel",
                        "es" => "Entrar en el hotel",
                        _ => "Enter the hotel",
                    };
                    bubbles.push(crate::fuel_bubble::BubbleState {
                        kind: crate::fuel_bubble::BubbleKind::Hotel,
                        world,
                        cam_pos: drawn_from.world(),
                        cam_yaw: walking.look_yaw,
                        cam_pitch: walking.look_pitch,
                        detail_text: detail_text.to_owned(),
                        language: lang.to_owned(),
                        in_range,
                        distance_m,
                    });
                }
                if let Some((world, back, in_range, distance_m)) = pump
                    && bubbles.iter().all(|b| distance_m < b.distance_m)
                {
                    let detail_text = match lang {
                        "pt" => "Mangueira",
                        "es" => "Manguera",
                        _ => "Hose",
                    };
                    bubbles.push(crate::fuel_bubble::BubbleState {
                        kind: if back { crate::fuel_bubble::BubbleKind::PumpPut } else { crate::fuel_bubble::BubbleKind::PumpTake },
                        world,
                        cam_pos: drawn_from.world(),
                        cam_yaw: walking.look_yaw,
                        cam_pitch: walking.look_pitch,
                        detail_text: detail_text.to_owned(),
                        language: lang.to_owned(),
                        in_range,
                        distance_m,
                    });
                }
                crate::fuel_bubble::set_many(bubbles);
            }
        }
        // Where the player went this frame (along the ground): the body turns that way, walks, and steps.
        let at = placement.world();
        let went = walking.last_at.map_or((0.0, 0.0), |before| (at[0] - before[0], at[2] - before[2]));
        walking.last_at = Some(at);
        let moved = went.0.hypot(went.1);
        let went_on = dt > 0.0 && moved / f64::from(dt) > TURNS_ABOVE;
        // Walking or standing, once it's been so a moment (`MOVING_AFTER`, `STILL_AFTER`): frame by frame it
        // flicked between them as the speed crossed `TURNS_ABOVE` stopping (and on frames the physics didn't
        // step), the person shown switching each time (owner 2026-11-05: "he blinks when I stop").
        // The move keys let go (WASD), stopping is at once (padrão v1.1, owner 2026-12-11: "I let go of the key and
        // the animation goes on"): the capsule stops in a frame (`TRANSICOES.md` §7.8), so the way into standing
        // starts with it. Only when the walk was begun with the keys (a pad or wheel walks with none down).
        let keys_now =
            (0..4).fold(0u8, |keys, i| keys | u8::from(really_down(VIRTUAL_KEY(virtual_key(CONTROL_KEYS[i])))) << i);
        if keys_now != 0 {
            walking.by_keys = true;
        }
        if walking.moving && keys_now == 0 && walking.by_keys {
            walking.moving = false;
            walking.flip_for = 0.0;
        } else if !walking.moving && keys_now == 0 && walking.by_keys {
            walking.flip_for = 0.0;
        } else if went_on == walking.moving {
            walking.flip_for = 0.0;
        } else {
            walking.flip_for += dt;
            if walking.flip_for >= if went_on { MOVING_AFTER } else { STILL_AFTER } {
                walking.moving = went_on;
                walking.by_keys = keys_now != 0;
                walking.flip_for = 0.0;
            }
        }
        let moving = walking.moving;
        // The capsule's speed frame by frame as a move key goes down or up, for the log (`meter`).
        let keys =
            (0..4).fold(0u8, |keys, i| keys | u8::from(really_down(VIRTUAL_KEY(virtual_key(CONTROL_KEYS[i])))) << i);
        let physics = walking
            .body
            .filter(|_| walking.paces)
            .and_then(|(body, _)| velocity_of(body))
            .map(|velocity| velocity[0].hypot(velocity[2]));
        walking.meter.motion(keys, dt, if dt > 0.0 { (moved / f64::from(dt)) as f32 } else { 0.0 }, physics, moving);
        // Run over (owner 2026-11-19: "in front of a car, it carries me along till I'm out of its way"): carried
        // faster than anyone runs, on the ground, a moment; the screen fades and the person is put back by the
        // truck (`RUN_OVER`, done where the walk can be begun again).
        // Also a slow car (owner 2026-11-19: "it goes on carrying me"): moving with no movement key held.
        let speed = if dt > 0.0 { moved / f64::from(dt) } else { 0.0 };
        let fast = speed > CARRIED_OVER;
        let led = walking.stay.as_ref().is_some_and(|stay| stay.at_chair() || stay.lying());
        let drifting = keys == 0 && speed > DRIFTED_OVER && !walking.gesture_carried && !led;
        let carried = (fast || drifting) && !walking.airborne;
        walking.pushed_for = if carried { walking.pushed_for + dt } else { (walking.pushed_for - dt).max(0.0) };
        let long = if fast { CARRIED_FOR } else { DRIFTED_FOR };
        if walking.pushed_for >= long && !RUN_OVER.swap(true, Ordering::AcqRel) {
            log!("character: run over (carried at {:.1} m/s): back by the truck", moved / f64::from(dt));
            crate::fade::start();
        }
        // Stopping (gone no more, not yet standing), the last gait: Shift let go with the walk key, running went
        // to walking for that moment before standing, two switches (the owner's test, 2026-11-05).
        // Shift let go a moment before the walk key (both let go together, as one stops running), running is kept
        // for `RUN_HOLD`: the stop is from the run, not a flash of walking first (owner 2026-12-11, the log:
        // running, walking 0.15 s, settling). Walking on, it's walking after it.
        walking.run_hold = if running { RUN_HOLD } else { (walking.run_hold - dt).max(0.0) };
        let running = running || (walking.run_hold > 0.0 && walking.moving);
        if went_on && walking.moving {
            walking.ran = running;
        }
        let running = if went_on && walking.moving { running } else { walking.ran };
        if went_on {
            // The body turns only as the player walks (owner 2026-11-05: "the camera turns 360° around the
            // character without moving it; I move it only with WASD"): toward where it went.
            (walking.body_yaw, walking.turn_rate) =
                ease_turn(walking.body_yaw, walking.turn_rate, heading_of(went.0, went.1), running, dt);
        } else {
            walking.turn_rate *= (-TURN_EASE * dt).exp();
            // At the trailer's crank: along its side, the way nearer to how they stood (the crank turns alongside it).
            let trailer = crate::telemetry::trailer();
            if CRANK_BUSY.load(Ordering::Acquire) && trailer.placed {
                use std::f32::consts::{FRAC_PI_2, PI, TAU};
                let along = trailer.heading * TAU;
                let off = (along - walking.body_yaw + PI).rem_euclid(TAU) - PI;
                let to = match walking.at_crank.spot {
                    Some(spot) => spot.yaw,
                    None if off.abs() <= FRAC_PI_2 => along,
                    None => along + PI,
                };
                walking.body_yaw = turn_toward(walking.body_yaw, to, CRANK_TURN * dt);
            } else if let Some(stand) = walking.at_tank.stand.filter(|_| walking.at_tank.there) {
                walking.body_yaw = turn_toward(walking.body_yaw, stand.yaw, 2.0 * CRANK_TURN * dt);
            } else if let Some(yaw) = walking.stay.as_ref().and_then(hotel::Stay::faces) {
                walking.body_yaw = turn_toward(walking.body_yaw, yaw, 2.0 * CRANK_TURN * dt);
            }
        }
        // Into the turn, leaning (its top toward the inside), more running; as much as the body turns.
        let (per_rate, most) = if running { RUN_LEAN } else { WALK_LEAN };
        let lean_to = if went_on && walking.third_person { (walking.turn_rate * per_rate).clamp(-most, most) } else { 0.0 };
        walking.lean += (lean_to - walking.lean) * (1.0 - (-LEAN_EASE * dt).exp());
        // A step's sound as a foot of the animation drawn comes down (owner 2026-11-05: "the sound isn't in step
        // with the feet"); in first person, of the one that would be, its clock going only while moving, the first
        // step soon after setting off.
        let steps = match walking.person.as_ref().and_then(|body| body.steps(running)) {
            Some(steps) => steps,
            None => {
                let name = CHARACTER_PEOPLE.get(chosen_person()).copied().unwrap_or_default();
                let (walk, run) = person::gaits(name);
                let (which, gait) = match (running, run) {
                    (true, Some(run)) => (3, run),
                    _ => (2, walk),
                };
                if moving {
                    walking.step_clock += dt * pace;
                } else {
                    walking.step_clock = gait.steps[0] - FIRST_STEP_AFTER;
                }
                (which, walking.step_clock, gait)
            }
        };
        let (which, clock, gait) = steps;
        if moving
            && !walking.airborne
            && walking.last_steps.is_some_and(|(was, before)| was == which && gait.stepped(before, clock))
        {
            steps::play(running);
        }
        walking.last_steps = Some((which, clock));
        walking.last_gait = Some((gait, running));
        // In first person the headless body turns with the view and stands a little behind the eyes, so looking
        // down shows the chest, the arms and the legs, not the inside of the neck.
        let feet = if walking.third_person {
            walking.at_crank.looked = 0.0;
            let feet = on_feet(&placement, walking.body_yaw, under);
            leaning(to_crank(&mut walking.at_crank, feet, walking.body_yaw, dt), walking.lean)
        } else {
            let busy = CRANK_BUSY.load(Ordering::Acquire);
            let at_it = walking.at_crank.spot.filter(|_| busy || WALK_TO_CRANK.load(Ordering::Acquire));
            if let Some(spot) = at_it {
                look_at_crank(&mut walking.at_crank.looked, &mut walking.look_yaw, &mut walking.look_pitch, spot.yaw, dt);
            } else {
                walking.at_crank.looked = 0.0;
            }
            // At the crank the body stands along the trailer (turned above), not as the view goes; back to it after.
            if at_it.is_none() && walking.at_crank.into > 0.0 {
                walking.body_yaw = turn_toward(walking.body_yaw, walking.look_yaw, 2.0 * CRANK_TURN * dt);
            } else if let Some(stand) = walking.at_tank.stand {
                let to = if walking.at_tank.there { stand.yaw } else { walking.look_yaw };
                walking.body_yaw = turn_toward(walking.body_yaw, to, 2.0 * CRANK_TURN * dt);
            } else if walking.seat.is_none() && (at_it.is_none() || !busy) {
                walking.body_yaw = walking.look_yaw;
            }
            let [ahead, right] = walking.crouch_shift.map(f64::from);
            let back = ahead_of(walking.look_yaw, -FIRST_PERSON_BACK - ahead);
            // A heading of θ looks along (-sin θ, -cos θ); its right is (cos θ, -sin θ).
            let turn = f64::from(walking.look_yaw);
            let left = [-turn.cos() * right, turn.sin() * right];
            let [x, y, z] = placement.world();
            let feet =
                on_feet(&Placement::at([x + back[0] + left[0], y, z + back[1] + left[1]], 0.0), walking.body_yaw, under);
            to_crank(&mut walking.at_crank, feet, walking.body_yaw, dt)
        };
        let feet = walking.at_tank.body(feet);
        // Sitting, the body stays where it sat down, the chair under it.
        let sits = walking.person.as_ref().and_then(person::Body::sat).is_some();
        if !sits {
            walking.seat = None;
        }
        let feet = if sits {
            *walking.seat.get_or_insert(Placement::at(feet.world(), walking.body_yaw / std::f32::consts::TAU))
        } else {
            feet
        };
        let lying = walking.stay.as_ref().and_then(hotel::Stay::lying_body);
        let feet = lying.unwrap_or(feet);
        let is_apart = sits || lying.is_some() || walking.at_crank.into > 0.0 || walking.at_tank.into > 0.0;
        walking.apart = is_apart.then(|| feet.world());
        if let (Some(Some(game)), Some(shown)) = (&state.game, walking.person.as_mut())
            && let Some(people) = game.people.as_ref()
        {
            // What placing the people costs, for the log (`meter`).
            let started = std::time::Instant::now();
            person::place(
                people,
                shown,
                &feet,
                dt * pace,
                moving && lying.is_none(),
                running && lying.is_none(),
                walking.airborne && lying.is_none(),
                crouch_held && lying.is_none(),
                crate::bridge::phone_out(),
            );
            walking.meter.placed(started.elapsed(), shown.people());
        }
        if let (Some(Some(game)), Some(flashlight)) = (&state.game, walking.flashlight.as_mut())
            && let Some(people) = game.people.as_ref()
        {
            person::place_thing(people, flashlight, &in_hand(&placement, walking.look_yaw, walking.look_pitch));
        }
        if let Some(people) = state.game.as_ref().and_then(Option::as_ref).and_then(|game| game.people.as_ref()) {
            let name = CHARACTER_PEOPLE.get(chosen_person()).copied().unwrap_or_default();
            // (At the hotel's desk the chair is the room's own.)
            let own = walking.seat.filter(|_| !walking.stay.as_ref().is_some_and(hotel::Stay::at_chair));
            let at = own.map(|seat| chair_under(&seat, walking.body_yaw, name));
            person::chair_at(people, person::OWN_CHAIR, &mut walking.chair, at.as_ref());
        }
        habits_frame(walking, &feet, dt);
        let people = state.game.as_ref().and_then(Option::as_ref).and_then(|game| game.people.as_ref());
        room::carry(walking, people, feet.world());
        nozzle_frame(
            state.game.as_ref().and_then(Option::as_ref),
            walking,
            refuel::hose(state.refuel.as_ref()),
            &feet,
            (&drawn_from, cam_yaw, cam_pitch),
            dt,
        );
    }
    Ok(())
}

/// The pump's nozzle and hose this frame (`refuel::hose`, owner 2026-12-26): in the tank where the player aimed, in the
/// hand of a person shown holding it, or, for one who can't be, at their side; the hose from the pump to it, lying and
/// stretching as they go (`pump_hose`), given to be drawn (`hose_draw`) with the camera it's seen by.
///
/// # Safety
/// On the game's main thread, `walking` as `start` made it, `feet` where the person was put this frame.
unsafe fn nozzle_frame(
    game: Option<&Game>,
    walking: &mut Walking,
    hose: Option<refuel::HoseNow>,
    feet: &Placement,
    (camera, yaw, pitch): (&Placement, f32, f32),
    dt: f32,
) {
    let people = game.and_then(|game| game.people.as_ref());
    let Some(now) = hose else {
        if let (Some(people), Some(nozzle)) = (people, walking.nozzle.take()) {
            // SAFETY: on the game's main thread, as `show_thing` made it.
            unsafe { person::hide_thing(people, nozzle) };
        }
        if walking.hose.take().is_some() {
            crate::hose_draw::set(None);
        }
        return;
    };
    let stands = feet.world();
    let held = walking.person.as_ref().and_then(person::Body::nozzle_end);
    let in_model = walking.person.as_ref().is_some_and(person::Body::has_nozzle);
    let (joint, out, loose) = nozzle_place(&now, stands, walking.body_yaw, held, in_model);
    // The nozzle on its own, where it isn't in the hand of the person shown.
    if let Some(people) = people {
        // SAFETY: on the game's main thread, with what `person::locate` found.
        unsafe {
            match (loose, walking.nozzle.as_mut()) {
                (Some((mut at, turned)), shown) => {
                    if now.pumping {
                        walking.nozzle_shake += dt;
                        at[1] += f64::from((walking.nozzle_shake * 90.0).sin()) * 0.0008;
                    }
                    let at = Placement::at(at, turned / std::f32::consts::TAU);
                    match shown {
                        Some(nozzle) => person::place_thing(people, nozzle, &at),
                        None => match person::show_thing(people, &at, NOZZLE) {
                            Ok(nozzle) => walking.nozzle = Some(nozzle),
                            Err(why) if !NOZZLE_MISSING.swap(true, Ordering::Relaxed) => {
                                log!("character: no nozzle ({NOZZLE}, WestPlay's mod): {why}");
                            }
                            Err(_) => {}
                        },
                    }
                }
                (None, Some(_)) => {
                    if let Some(nozzle) = walking.nozzle.take() {
                        person::hide_thing(people, nozzle);
                    }
                }
                (None, None) => {}
            }
        }
    }
    let hose = walking.hose.get_or_insert_with(Default::default);
    let shape = hose_shape(hose, &now, stands, joint, out, (camera.world(), yaw, pitch), dt);
    crate::hose_draw::set(Some(shape));
}

/// A way in the space of something turned by `heading` (right, up, back), in the world; and a place, of something at `at`.
fn way_of(heading: f32, [x, y, z]: [f32; 3]) -> [f32; 3] {
    let (s, c) = heading.sin_cos();
    [x * c + z * s, y, z * c - x * s]
}
fn place_of(at: [f64; 3], heading: f32, local: [f32; 3]) -> [f64; 3] {
    let way = way_of(heading, local);
    [0, 1, 2].map(|i| at[i] + f64::from(way[i]))
}

/// Where the nozzle is with someone standing at `stands`, their body facing `yaw` (the player, or another: `remote`): in
/// their hand (`held`: the hose's end there, `Body::nozzle_end`; `in_model`, as a part of them), in the tank, or beside them.
/// The hose's end, the way it leaves, and where the nozzle on its own goes.
fn nozzle_place(
    now: &refuel::HoseNow,
    stands: [f64; 3],
    yaw: f32,
    held: Option<[f32; 6]>,
    in_model: bool,
) -> ([f64; 3], [f32; 3], Option<([f64; 3], f32)>) {
    match (now.inserted, held) {
        // In the tank too, the hand holds it.
        (_, Some([x, y, z, dx, dy, dz])) => {
            let joint = place_of(stands, yaw, [x, y, z]);
            // In the hand of one whose model has none (owner 2026-12-27): turned as the hand is, its joint there.
            let loose = (!in_model).then(|| {
                let turned = yaw + dx.atan2(dz);
                (place_of(joint, turned, NOZZLE_JOINT.map(|v| -v)), turned)
            });
            (joint, way_of(yaw, [dx, dy, dz]), loose)
        }
        (inserted, None) => {
            // `mover.wp_nozzle`'s origin sits 5 cm behind its spout tip (`[0, -0.012, -0.050]`), so shift back to align the tip with `at`.
            let (at, turned) = inserted
                .map(|(tip, turned)| (place_of(tip, turned, [0.0, 0.012, 0.050]), turned))
                .unwrap_or_else(|| (place_of(stands, yaw, NOZZLE_BESIDE), yaw));
            (place_of(at, turned, NOZZLE_JOINT), way_of(turned, NOZZLE_JOINT_OUT), Some((at, turned)))
        }
    }
}

/// The hose a frame on, from the pump to `joint`, someone at `stands`: as it's drawn.
fn hose_shape(
    hose: &mut crate::pump_hose::Hose,
    now: &refuel::HoseNow,
    stands: [f64; 3],
    joint: [f64; 3],
    out: [f32; 3],
    (cam, yaw, pitch): ([f64; 3], f32, f32),
    dt: f32,
) -> crate::hose_draw::Shape {
    // The hose, in metres from the pump's foot; the ground sloping from there to the player's feet.
    let near = |at: [f64; 3]| [0, 1, 2].map(|i| (at[i] - now.pump[i]) as f32);
    let [px, py, pz] = near(stands);
    let flat = px * px + pz * pz;
    let [ox, _, oz] = way_of(now.out, [0.0, 0.0, -1.0]);
    // Over it, the island and its step down to the road, as seen (`pump_eye::rise`, from the pump to the truck).
    let rise = &now.rise;
    let step_at = |x: f32, z: f32| {
        let along = ((x * ox + z * oz) / crate::pump_eye::RISE_STEP).max(0.0);
        let of = |i: usize| rise.get(i).or(rise.last()).copied().unwrap_or(0.0);
        let i = along as usize;
        of(i) + (of(i + 1) - of(i)) * along.fract()
    };
    let py = py - step_at(px, pz);
    let ground = |x: f32, z: f32| {
        step_at(x, z) + if flat < 0.04 { py } else { py * ((x * px + z * pz) / flat).clamp(0.0, 1.0) }
    };
    let pump = crate::pump_hose::End { at: [0.0, PUMP_HOSE_HIGH, 0.0], out: [ox * 0.94, -0.34, oz * 0.94] };
    let nozzle = crate::pump_hose::End { at: near(joint), out };
    // Out of the truck, while the player is on the pump's side of it.
    let ([wx, _, wz], away) = (near(now.truck_side), [-ox, -oz]);
    let wall = ((px - wx) * away[0] + (pz - wz) * away[1] > 0.0).then_some(([wx, wz], away));
    let round = crate::pump_hose::Round { ground: &ground, person: Some([px, pz]), wall };
    hose.step(dt, pump, nozzle, &round);
    let points = hose.points().to_vec();
    let over = points.iter().map(|p| (p[1] - ground(p[0], p[2])).max(0.0)).collect();
    crate::hose_draw::Shape { origin: now.pump, points, over, cam, yaw, pitch }
}

/// The pump's nozzle on its own: its mover (its origin near the spout's end, the spout ahead and down:
/// `westplay_setup::nozzle`), where the hose joins it and which way it leaves, and where it goes beside a person who
/// isn't shown holding it (right, up, back; metres).
const NOZZLE: &str = "mover.wp_nozzle";
const NOZZLE_JOINT: [f32; 3] = [0.0, -0.1183, 0.4179];
const NOZZLE_JOINT_OUT: [f32; 3] = [0.0, -0.5694, 0.8221];
const NOZZLE_BESIDE: [f32; 3] = [0.24, 1.12, -0.5];
/// Said once in the log.
static NOZZLE_MISSING: AtomicBool = AtomicBool::new(false);
/// How high the hose comes out of the pump (metres).
const PUMP_HOSE_HIGH: f32 = 1.0;

/// A person's pace on foot, walking and running (m/s). The game has no running person (`INVESTIGACAO.md` §7.2):
/// running is the walking animation played `RUN_SPEED / WALK_SPEED` times as fast, at a brisk pace rather than a
/// sprint (owner 2026-11-05: at 3.6 m/s with the animation as it was, the feet slid: "the walk sped up"); WestPlay's
/// own person has a running one, so running is a bit faster since (3.2, was 2.6: owner 2026-11-05, "too held back
/// running"). The steps are heard where the animation's feet come down (`person::Gait`).
const WALK_SPEED: f32 = 1.6;
const RUN_SPEED: f32 = 3.2;
/// In first person, how soon after setting off the first step is heard (seconds).
const FIRST_STEP_AFTER: f32 = 0.15;
/// The view last chosen with V on foot (third person or first), for the next time out of the truck; starts in
/// third person on the first step-out (while the game runs).
static THIRD_PERSON_LAST: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);
/// Out on the ground, how long before the door is heard shut behind (seconds).
const DOOR_SHUT_AFTER: f32 = 0.35;
/// The run control's place among the walking camera's (`CONTROL_KEYS`).
const RUN: usize = 4;
/// How fast the body's pace changes between walking and running (m/s a second): over the 0.43 s of `person::Shift`.
const PACE_EASE: f32 = 5.2;
/// Setting off with a step of its own (`person::Go`, 0.43 s; the cadence from a half walking, a third running): the part
/// of the limit it begins at (the game adds ~0.55 m/s to it), and how much of it is gained a second.
/// From the key, not from the person seen moving: held at 0.2 m/s till then, it slid with its feet together for as long
/// as it took to pass `TURNS_ABOVE` by chance (owner 2026-12-22); so it also begins above that by itself.
const WALK_OFF_AT: f32 = 0.36;
const RUN_OFF_AT: f32 = 0.24;
const SET_OFF_RATE: f32 = 1.83;
/// The crouch control's place (`CONTROL_KEYS`: left Ctrl); how fast the eyes go down and up (metres a second; how far:
/// `person::CrouchedEyes`).
const CROUCH_CONTROL: usize = 6;
/// Walking crouched, the speed (`CROUCH_SPEED`): the "Crouched Walking"'s feet
/// go at 1.24 m/s, and the body goes about 0.57 m/s faster than the limit set (owner's measurements, 2026-11-06:
/// 1.6 set, 2.15 gone; 3.2, 3.78), so 0.7 (it was 0.9, the crouch's pose sliding along).
const CROUCH_EASE: f32 = 1.2;
/// How fast the body moves as the head goes ahead of the feet crouching (metres a second: the knee's 0.67 s down).
/// Running, measured the same way: the head 0.15 m ahead of the woman's feet (eyes 1.56), 0.18 of the tattooed
/// man's and 0.2 of the cowboy's (1.64).
const RUN_HEAD_AHEAD: f32 = 0.115;
const CROUCH_SHIFT_EASE: f32 = 0.8;
const CROUCH_SPEED: f32 = 0.7;
/// On the move, how fast the capsule may go up or down and still jump (m/s).
const MOVING_UP_DOWN: f32 = 2.0;
/// The jump's: Space. The jump starts at this speed up (m/s: about 0.45 m high under the game's gravity), only
/// after the capsule has stayed this many frames without going up or down faster than `STILL_UP_DOWN` (m/s).
const JUMP: usize = 5;
const JUMP_SPEED: f32 = 3.0;
const GROUNDED_FRAMES: u32 = 3;
/// In the air, how fast down the capsule goes before it counts as coming down (m/s), and the longest it is taken
/// to be in the air at all (seconds: off a ledge it may be longer, but never stuck "in the air").
const COMING_DOWN: f32 = 0.5;
const LONGEST_IN_AIR: f32 = 3.0;
const STILL_UP_DOWN: f32 = 0.15;
/// The capsule body's virtuals reading and setting its velocity (x, y, z m/s): the walking camera's own update
/// reads it and sets it back with its speed kept (`call [rax+138h]`, `call [rax+240h]`).
const GET_VELOCITY: usize = 0x138;
const SET_VELOCITY: usize = 0x240;

type GetVelocity = unsafe extern "system" fn(*mut u8, *mut [f32; 4]) -> *mut [f32; 4];
type SetVelocity = unsafe extern "system" fn(*mut u8, *const [f32; 4]);

/// Whether the walking camera's update uses the capsule's velocity as known (both virtuals called in it).
fn paces(image: &Image, camera: *mut u8) -> bool {
    // SAFETY: the camera's vtable read guarded; its update within the game's image.
    let update = unsafe { read::<usize>(camera as usize).and_then(|vt| read::<usize>(vt + UPDATE_SLOT * 8)) };
    let Some(code) = update.and_then(|u| image.code_at(u, 0x300)) else { return false };
    // `call [rax+slot]`: FF 90 and the slot (four bytes).
    let calls = |slot: usize| {
        let b = (slot as u32).to_le_bytes();
        code.windows(6).any(|w| w == [0xff, 0x90, b[0], b[1], b[2], b[3]])
    };
    let known = calls(GET_VELOCITY) && calls(SET_VELOCITY);
    if !known {
        log!("character: the capsule's velocity isn't as known: walking at the walking camera's own pace");
    }
    known
}

/// What the game's physics adds to the limit it's given (m/s, `TRANSICOES.md` §7.8): where the plugin moves the player
/// itself (`room`) it adds as much, or the body goes slower than its feet (owner 2026-12-29: "it looks like it's sliding").
const GAME_ADDS: f32 = 0.55;

/// The capsule's limit a frame on, toward `most` (m/s): with the first step setting off, else as the pace changes.
fn toward_pace(limit: f32, most: f32, setting_off: bool, dt: f32) -> f32 {
    let up = if setting_off { (most * SET_OFF_RATE).min(PACE_EASE * 1.1) } else { PACE_EASE };
    limit + (most - limit).clamp(-PACE_EASE * dt, up * dt)
}

/// The capsule's velocity along the ground kept under `most` (m/s); its fall left as it is.
///
/// # Safety
/// On the game's main thread, `body` the walking camera's capsule (its virtuals checked by `paces`).
unsafe fn limit_speed(body: *mut u8, most: f32) {
    // SAFETY: as `velocity_of` and `set_velocity` (the caller's contract).
    unsafe {
        let Some(mut velocity) = velocity_of(body) else { return };
        let along = velocity[0].hypot(velocity[2]);
        if along > most && along.is_finite() {
            let keep = most / along;
            velocity[0] *= keep;
            velocity[2] *= keep;
            set_velocity(body, &velocity);
        }
    }
}

/// The capsule's velocity (x, y, z m/s; the fourth unused).
///
/// # Safety
/// On the game's main thread, `body` the walking camera's capsule (its virtuals checked by `paces`).
unsafe fn velocity_of(body: *mut u8) -> Option<[f32; 4]> {
    // SAFETY: the body's own virtual (the game's), called as the walking camera's update calls it.
    unsafe {
        let get = read::<usize>(read::<usize>(body as usize)? + GET_VELOCITY)?;
        let mut velocity = [0.0f32; 4];
        std::mem::transmute::<usize, GetVelocity>(get)(body, &mut velocity);
        velocity.iter().all(|v| v.is_finite()).then_some(velocity)
    }
}

/// The capsule's velocity set (x, y, z m/s).
///
/// # Safety
/// As `velocity_of`.
unsafe fn set_velocity(body: *mut u8, velocity: &[f32; 4]) {
    // SAFETY: the body's own virtual (the game's), called as the walking camera's update calls it.
    unsafe {
        let Some(set) = read::<usize>(body as usize).and_then(|vt| read::<usize>(vt + SET_VELOCITY)) else { return };
        std::mem::transmute::<usize, SetVelocity>(set)(body, velocity);
    }
}

/// How far under the player's eyes their feet are (metres), if the walking camera's own sizes can't be read.
/// What it is (both games, the walking camera's start and its "put the camera on the body", `0x16cc000` /
/// `0x16cce70` in ETS2 1.61, `0x16fd4f0` / `0x16fe3e0` in ATS 1.62): the eyes are `EYES_OVER_BODY` + the
/// camera's `+0x660` − its crouch (`+0x664`, 0..1) over the capsule's middle, and the capsule's bottom is its
/// radius (the shape's `+0x18`, 0.6) and half its straight part (`+0x1c`, 0.9 long) under it — 1.8 m standing.
/// Owner 2026-11-05: at 1.7 m the person "floated"; at 2.25 (both sizes whole) it was sunk to the knees.
const FEET_UNDER_EYES: f64 = 1.8;
const EYES_OVER_BODY: f64 = 0.75;
const EYES_EXTRA: usize = 0x660;
const CROUCH: usize = 0x664;
const SHAPE_SIZES: usize = 0x18;
/// The third-person camera turns about the chest (`PIVOT_OVER_FEET` over the feet), `BEHIND` it and `LIFT` over
/// it: at about head height, the whole body in the picture with some ground (owner 2026-11-05: 3 m was "too
/// close to the back", 4.5 m over the eyes "too high", 3.8 m aimed at the eyes cut the feet off; tuned with the
/// feet 1.7 m under the eyes and the chest 0.45 m under them).
const PIVOT_OVER_FEET: f64 = 1.25;

/// How far under the walking camera (the eyes) the capsule's bottom is now (metres): crouching lowers the eyes, not
/// the body.
///
/// # Safety
/// `walking.camera` a walking camera its start made; `physics` as `locate` found it.
unsafe fn feet_under(walking: &Walking, physics: Option<&Physics>) -> f64 {
    let camera = walking.camera as usize;
    // SAFETY: reads guarded, within the walking camera and its capsule shape.
    let measured = unsafe {
        (|| {
            let extra = read::<f32>(camera + EYES_EXTRA).filter(|e| e.is_finite() && e.abs() < 1.0)?;
            let crouch = read::<f32>(camera + CROUCH).filter(|c| c.is_finite() && c.abs() <= 1.0)?;
            let shape = read::<usize>(camera + physics?.shape).filter(|&s| s != 0)?;
            let [a, b] = read::<[f32; 2]>(shape + SHAPE_SIZES)?;
            let size = |s: f32| (s.is_finite() && (0.05..2.0).contains(&s)).then_some(f64::from(s));
            Some(EYES_OVER_BODY + f64::from(extra) - f64::from(crouch.abs()) + size(a)? + size(b)? / 2.0)
        })()
    };
    measured.filter(|u| (0.5..3.5).contains(u)).unwrap_or(FEET_UNDER_EYES)
}
const BEHIND: f64 = 4.8;
const LIFT: f64 = 0.5;

/// The mouse wheel's zoom in third person (owner 2026-12-09, `docs/personagem/ZOOM.md`, option A): the camera's
/// distance behind the chest, from `ZOOM_NEAREST` to `ZOOM_FARTHEST` metres (`BEHIND` at first), each notch of the
/// wheel (120 counts) `ZOOM_STEP` of it nearer (forward) or farther (back), eased to it over about 0.15 s
/// (`ZOOM_EASE`, the time constant). Near, the camera goes up to `ZOOM_SHOULDER` higher, over the shoulder, so the
/// head doesn't hide everything. The camera kept out of things (`pulled_in`) still has the last word: the distance
/// chosen is the most. Nearest 2.3 m, the person from the chest up (owner 2026-12-09: at 1.5 m only the face filled
/// the picture, "deixar o zoom mais ou menos dos peitos dele"), and only a little higher there, at chest height.
const ZOOM_NEAREST: f64 = 2.3;
const ZOOM_FARTHEST: f64 = 8.0;
const ZOOM_STEP: f64 = 0.88;
const ZOOM_EASE: f64 = 0.05;
const ZOOM_SHOULDER: f64 = 0.1;
const WHEEL_NOTCH: f64 = 120.0;
/// The least the camera behind is over the feet (metres).
const OVER_FEET_LEAST: f64 = 0.3;
/// The wheel's turns while walking, kept from the game (counts), until the next frame.
static ZOOM_WHEEL: AtomicI32 = AtomicI32::new(0);
/// The distance chosen (millimetres), kept while the game's open, as the third person is (`THIRD_PERSON_LAST`).
static ZOOM_CHOSEN_MM: AtomicU32 = AtomicU32::new((BEHIND * 1000.0) as u32);

/// The mouse wheel turned (counts: 120 a notch, forward positive) while the mouse is the plugin's.
pub fn wheel(counts: i32) {
    ZOOM_WHEEL.fetch_add(counts, Ordering::AcqRel);
}

/// The distance chosen with the wheel (metres).
fn zoom_chosen() -> f64 {
    (f64::from(ZOOM_CHOSEN_MM.load(Ordering::Relaxed)) / 1000.0).clamp(ZOOM_NEAREST, ZOOM_FARTHEST)
}

/// The distance `from` after the wheel turned `counts` (forward nearer), within the limits.
fn zoomed(from: f64, counts: i32) -> f64 {
    (from * ZOOM_STEP.powf(f64::from(counts) / WHEEL_NOTCH)).clamp(ZOOM_NEAREST, ZOOM_FARTHEST)
}

/// `now` eased toward `to` over `dt` seconds.
fn eased(now: f64, to: f64, dt: f32) -> f64 {
    now + (to - now) * (1.0 - (-f64::from(dt.max(0.0)) / ZOOM_EASE).exp())
}

/// How far over the chest the camera is at `distance` behind it: `LIFT`, and up to `ZOOM_SHOULDER` more near.
fn lift_at(distance: f64) -> f64 {
    LIFT + ZOOM_SHOULDER * ((BEHIND - distance) / (BEHIND - ZOOM_NEAREST)).clamp(0.0, 1.0)
}

/// The look's speed (radians per mouse count, at 100% sensitivity), how far it pitches down and up (radians: up
/// less, the camera behind would go under the ground), and the pitch it starts at (a little down).
const LOOK_RATE: f32 = 0.004;
const PITCH_DOWN: f32 = 1.2;
const PITCH_UP: f32 = 0.3;
const START_PITCH: f32 = -0.17;

/// The mouse's movement while walking, kept from the game (counts, x and y), until the next frame's look.
static LOOK_DX: AtomicI32 = AtomicI32::new(0);
static LOOK_DY: AtomicI32 = AtomicI32::new(0);
/// Synthetic mouse deltas injected into Camera 1 right after climbing in (`CabSettle`: head glance + door shudder).
static CAB_LOOK_DX: AtomicI32 = AtomicI32::new(0);
static CAB_LOOK_DY: AtomicI32 = AtomicI32::new(0);
static CAB_SETTLE_CANCEL: AtomicBool = AtomicBool::new(false);

/// Takes any pending Camera 1 head-settle mouse deltas `(dx, dy)` for DirectInput injection (`input.rs`).
pub fn take_cab_look() -> (i32, i32) {
    (CAB_LOOK_DX.swap(0, Ordering::AcqRel), CAB_LOOK_DY.swap(0, Ordering::AcqRel))
}

/// Cancels the Camera 1 settle head animation immediately if the player moves the mouse intentionally.
pub fn cancel_cab_settle() {
    CAB_SETTLE_CANCEL.store(true, Ordering::Release);
    CAB_LOOK_DX.store(0, Ordering::Release);
    CAB_LOOK_DY.store(0, Ordering::Release);
}

/// Where a camera keeps its angles: heading and pitch (radians, 0..2π), then roll (`core_camera` + 0x10, read
/// in the game: camera 0's heading there matched its rotation's).
const CAMERA_ANGLES: usize = 0x10;

/// Whether the player is out of the cab on foot, from the moment the walk key is pressed (getting out included).
pub fn walking() -> bool {
    WALKING.load(Ordering::Acquire)
}

/// Whether the mouse is the plugin's now (while walking): `input` gives its movement here, none to the game.
pub fn takes_mouse() -> bool {
    // Not with the game paused (its menu, its map: they move its own pointer; owner 2026-11-05: "the mouse
    // doesn't answer in the menu any more").
    WALKING.load(Ordering::Acquire) && !crate::telemetry::paused()
}

/// The mouse moved (counts, on `axis`: 0 x, 1 y) while it's the plugin's.
pub fn look(axis: usize, counts: i32) {
    let total = if axis == 0 { &LOOK_DX } else { &LOOK_DY };
    total.fetch_add(counts, Ordering::AcqRel);
}

/// A view turned by `yaw` about the vertical, then pitched by `pitch` about its side (radians), as the game's
/// cameras make their rotation (w, x, y, z).
fn look_rotation(yaw: f32, pitch: f32) -> [f32; 4] {
    let (t, p) = (yaw / 2.0, pitch / 2.0);
    [t.cos() * p.cos(), t.cos() * p.sin(), t.sin() * p.cos(), -t.sin() * p.sin()]
}
/// The body turns toward where the player walks above this speed (m/s), at this speed (radians a second).
const TURNS_ABOVE: f64 = 0.3;
/// How long the player has to have gone (or stood) before the person shown walks (or stands), seconds. Standing
/// after 0.05 s (3 frames at 60), not the 0.15 it was: the capsule stops in one frame, and for 0.15 s the walk went
/// on stepping with the body still; walking, its speed never fell to nothing (owner's measurements, 2026-11-06:
/// `docs/personagem/TRANSICOES.md` 7.8). If the person blinks stopping again, this is the number to put back.
const MOVING_AFTER: f32 = 0.08;
/// After Shift is let go on the move, how long the person still shows running (seconds): one lets go of Shift and
/// the walk key nearly together to stop; longer, walking on shows the run's legs at the walk's pace.
/// (0.1 for a day, 2026-12-22: letting go of both, a change of pace began and was cut by the stop.)
const RUN_HOLD: f32 = 0.2;
const STILL_AFTER: f32 = 0.05;
/// Turning, the body eases toward where the player goes: its speed of turning is how far it has left to turn times
/// `TURN_GAIN` (a second), at most `TURN_MOST` walking or running (radians a second), reached over a moment
/// (`TURN_EASE`, a second): about as quick as the 10 rad/s it was, eased only at its start and end. Slower (9/s, at
/// most 7.5) the body lagged where the player went and walked sideways for a moment: "muito escorregadia" (owner's
/// video, 2026-12-06).
const TURN_GAIN: f32 = 16.0;
const TURN_MOST: (f32, f32) = (12.0, 11.0);
const TURN_EASE: f32 = 30.0;
/// Leaning into a turn (radians of lean for each radian a second of turning, and at most): a little walking, more
/// running; in and out over a moment (`LEAN_EASE`).
const WALK_LEAN: (f32, f32) = (0.008, 0.03);
const RUN_LEAN: (f32, f32) = (0.022, 0.1);
const LEAN_EASE: f32 = 8.0;

/// The body at `yaw` turned toward `to`, turning at `rate` (radians a second) this frame of `dt` seconds: eased
/// into the turn and out of it ([`TURN_GAIN`], [`TURN_MOST`], [`TURN_EASE`]), never past `to`. The new heading and
/// rate.
fn ease_turn(yaw: f32, rate: f32, to: f32, running: bool, dt: f32) -> (f32, f32) {
    use std::f32::consts::{PI, TAU};
    let off = (to - yaw + PI).rem_euclid(TAU) - PI;
    let most = if running { TURN_MOST.1 } else { TURN_MOST.0 };
    let wanted = (off * TURN_GAIN).clamp(-most, most);
    let rate = rate + (wanted - rate) * (1.0 - (-TURN_EASE * dt).exp());
    let step = rate * dt;
    // Never past where it goes (nor turning away from it).
    let step = if off >= 0.0 { step.clamp(0.0, off) } else { step.clamp(off, 0.0) };
    ((yaw + step).rem_euclid(TAU), rate)
}

/// `feet` leaning `lean` radians about where it faces (its top to the left, positive): a heading of θ is the turn
/// (cos θ/2, 0, sin θ/2, 0), its forward -z; the lean a turn about that z, after it.
fn leaning(mut feet: Placement, lean: f32) -> Placement {
    if lean.abs() < 1e-4 {
        return feet;
    }
    let [w, _, y, _] = feet.rotation;
    let (c, s) = ((lean / 2.0).cos(), (lean / 2.0).sin());
    feet.rotation = [w * c, y * s, y * c, w * s];
    feet
}

/// The game's person on the player's feet (`under` the eyes), facing `yaw` (radians, as `yaw_of` reads a
/// heading): `eyes` is where the walking camera is.
fn on_feet(eyes: &Placement, yaw: f32, under: f64) -> Placement {
    let [x, y, z] = eyes.world();
    Placement::at([x, y - under, z], yaw / std::f32::consts::TAU)
}

/// In first person, how far behind the eyes the headless body stands (metres along the view): the camera just in
/// front of where the neck was, the chest, the arms and the legs below it.
const FIRST_PERSON_BACK: f64 = 0.12;
/// The eyes' bob with the steps (metres): up and down twice a cycle, lowest as a foot comes down, and side to side
/// once (over the foot down); walking and running. It comes in and goes out over a moment (`BOB_EASE`, a second).
const BOB_WALK: (f64, f64) = (0.018, 0.012);
const BOB_RUN: (f64, f64) = (0.03, 0.016);
const BOB_EASE: f32 = 8.0;

/// `dist` metres ahead along the ground of a heading `yaw` (x, z: a heading of θ looks along (-sin θ, -cos θ)).
fn ahead_of(yaw: f32, dist: f64) -> [f64; 2] {
    let yaw = f64::from(yaw);
    [-yaw.sin() * dist, -yaw.cos() * dist]
}

/// How much lower the third-person camera is with the player sitting (metres).
const SITTING_LOWER: f64 = 0.3;

/// A cigarette's lighter and breaths are soft (owner 2026-12-29: too loud); the rest as loud as `other`.
fn how_loud(sound: body_sounds::Sound, other: f32) -> f32 {
    use body_sounds::Sound::{Exhale, Inhale, Lighter};
    if matches!(sound, Lighter | Inhale | Exhale) { 0.28 } else { other }
}

/// The player's own smoking and peeing (`habits`) a frame on: seen, heard, and the app told how much of the bladder has gone.
fn habits_frame(walking: &mut Walking, feet: &Placement, dt: f32) {
    /// With the need not counted, this much to pee.
    const FULL: f32 = 0.6;
    let gesture = walking.person.as_ref().and_then(person::Body::gesture);
    let smoked = walking.person.as_ref().and_then(person::smoked);
    let name = CHARACTER_PEOPLE.get(chosen_person()).copied().unwrap_or_default();
    let full = crate::needs::bladder().map_or(FULL, |full| f32::from(full) / 100.0);
    let loud = walking.habits.stream;
    let things = walking.habits.frame(gesture, smoked, name, (feet.world(), walking.body_yaw), full, dt);
    crate::hose_draw::set_things(0, things);
    let held = walking.meal.frame(gesture, smoked, walking.eats, name, (feet.world(), walking.body_yaw));
    crate::held_draw::set(0, held.into_iter().collect());
    for &sound in &walking.meal.heard {
        steps::body(sound, 0.45);
    }
    for &sound in &walking.habits.heard {
        steps::body(sound, how_loud(sound, 0.8));
    }
    if walking.habits.stream > 0.0 || loud > 0.0 {
        steps::body_loop(body_sounds::Sound::Stream, walking.habits.stream);
    }
    walking.relieved += walking.habits.gone * 100.0;
    let whole = walking.relieved.floor();
    if whole >= 1.0
        && let Some(bridge) = crate::bridge::get()
    {
        walking.relieved -= whole;
        bridge.plugin.relieved.fetch_add(whole as u32, Ordering::AcqRel);
    }
    if walking.habits.relieved() {
        GESTURE_STOP.store(true, Ordering::Release);
    }
}

/// What was had at the wheel (`just_had` now) seen in the driver's hand, a frame on: the hand (`cab_hands`), the cigarette's
/// smoke (`habits::InTheCab`) and what's heard.
fn cab_hands(just_had: Option<u32>) {
    use crate::cab_hands::{self, Driver, Heard};
    static CAB: Mutex<Option<(habits::InTheCab, Instant)>> = Mutex::new(None);
    let mut cab = CAB.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(word) = just_had {
        cab_hands::take(word);
        cab.get_or_insert_with(|| (habits::InTheCab::default(), Instant::now()));
    }
    let Some((smoke, last)) = cab.as_mut().filter(|_| !crate::telemetry::paused()) else { return };
    let dt = last.elapsed().as_secs_f32();
    *last = Instant::now();
    // Away from it for long (on foot, a menu): it's over.
    if dt > 3.0 && just_had.is_none() {
        cab_hands::drop_all();
        smoke.put_out();
    }
    let prefix = CHARACTER_PEOPLE.get(chosen_person()).and_then(|name| name.as_bytes().first_chunk()).copied().unwrap_or(*b"wt");
    let outfit = westplay_shared::Outfit::unpack(chosen_outfit()).unwrap_or_default();
    let who = match chosen_outfit() {
        0 => Driver { prefix, skin: 0, sleeve: if prefix == *b"wh" { cab_hands::JACKET } else { 0 }, colour: 0 },
        _ => Driver {
            prefix,
            skin: outfit.skin,
            sleeve: match outfit.shirt {
                1 => 1,
                4 | 5 => 2,
                _ => 0,
            },
            colour: outfit.shirt_color,
        },
    };
    let phone = crate::bridge::get().is_some_and(|b| b.host.phone_shown.load(Ordering::Acquire) != 0);
    let (lit, sounds) = cab_hands::frame(who, phone && crate::bridge::host_alive(), dt);
    if lit.is_some_and(|lit| lit.now) {
        smoke.light();
    }
    for sound in sounds {
        let sound = match sound {
            Heard::Open => body_sounds::Sound::CanOpen,
            Heard::Sip => body_sounds::Sound::Sip,
            Heard::Crunch => body_sounds::Sound::Crunch,
            Heard::Bite => body_sounds::Sound::Bite,
            Heard::Chew => body_sounds::Sound::Chew,
        };
        steps::body(sound, 0.7);
    }
    let (puffs, heard) = smoke.frame(lit.map(|lit| lit.tip), dt);
    for sound in heard {
        steps::body(sound, how_loud(sound, 0.7));
    }
    let over = puffs.is_empty() && cab_hands::empty();
    cab_hands::smoke(puffs);
    if over {
        *cab = None;
    }
}

/// No more of it: got in the cab, or no longer on foot.
fn no_habits() {
    crate::hose_draw::set_things(0, Vec::new());
    crate::held_draw::set(0, Vec::new());
    steps::body_loop(body_sounds::Sound::Stream, 0.0);
}

/// Where the beach chair stands under the person walking as `walking`, their feet at `feet`, facing `yaw`.
fn chair_under(feet: &Placement, yaw: f32, walking: &str) -> Placement {
    let [right, back] = person::chair(walking).stands;
    let [x, y, z] = feet.world();
    let (s, c) = yaw.sin_cos();
    let (dx, dz) = (right * c + back * s, back * c - right * s);
    Placement::at([x + f64::from(dx), y, z + f64::from(dz)], yaw / std::f32::consts::TAU)
}

/// The first-person eyes, `sat` of the way down onto the chair (the body's feet and heading `seat`): over that body, not
/// where the view's turning would take them.
fn seated_eyes(eyes: &Placement, (seat, yaw): (&Placement, f32), walking: &str, look: f32, sat: f64) -> Placement {
    let chair = person::chair(walking);
    let [x, y, z] = seat.world();
    let (behind, ahead) = (ahead_of(yaw, -f64::from(chair.back)), ahead_of(look, FIRST_PERSON_BACK));
    let to = [
        x + behind[0] + ahead[0],
        y + person::eye_height(walking) - f64::from(chair.drop),
        z + behind[1] + ahead[1],
    ];
    let from = eyes.world();
    let at = [0, 1, 2].map(|i| from[i] + (to[i] - from[i]) * sat);
    Placement { rotation: eyes.rotation, ..Placement::at(at, 0.0) }
}

/// The first-person eyes at `eyes`, bobbing with the steps of the animation that walks (`Walking::last_gait`,
/// `last_steps`), as much as the player is walking (eased in and out).
fn bob(walking: &mut Walking, eyes: &Placement, dt: f32) -> Placement {
    let target = if walking.moving && !walking.airborne { 1.0 } else { 0.0 };
    walking.bob += (target - walking.bob) * (1.0 - (-BOB_EASE * dt).exp());
    let (Some((gait, running)), Some((_, clock))) = (walking.last_gait, walking.last_steps) else { return *eyes };
    if walking.bob < 1e-3 {
        return *eyes;
    }
    let (up, side) = if running { BOB_RUN } else { BOB_WALK };
    let tau = std::f64::consts::TAU;
    let (t, cycle) = (f64::from(clock - gait.steps[0]), f64::from(gait.cycle));
    let weight = f64::from(walking.bob);
    let dy = -up * (tau * t / (cycle / 2.0)).cos() * weight;
    let dx = side * (tau * t / cycle).sin() * weight;
    let yaw = f64::from(walking.look_yaw);
    let [x, y, z] = eyes.world();
    Placement { rotation: eyes.rotation, ..Placement::at([x + dx * yaw.cos(), y + dy, z - dx * yaw.sin()], 0.0) }
}

/// The heading (radians, 0..2π) of a step along the ground: a heading of θ looks along (-sin θ, -cos θ).
fn heading_of(dx: f64, dz: f64) -> f32 {
    ((-dx).atan2(-dz) as f32).rem_euclid(std::f32::consts::TAU)
}

/// The wheel of gestures and its key (`gesture_wheel`): the one picked asked of the person, one going on ended by a tap of
/// the key, a walking key or another gesture; seen in third person, the player's view back in first after it.
///
/// # Safety
/// On the game's main thread, at the end of a frame.
unsafe fn gesture_frame(state: &mut State, shown: bool, view_pressed: bool) {
    use crate::gesture_wheel::Choice;
    let (Some(Some(game)), Some(walking)) = (&state.game, &mut state.walking) else {
        crate::gesture_wheel::frame(false, false, true);
        GESTURE_ASKED.store(-1, Ordering::Release);
        return;
    };
    let typing = crate::typing::typing();
    // At the hotel's computer sitting and getting up are the room's (`hotel`).
    let at_chair = walking.stay.as_ref().is_some_and(hotel::Stay::at_chair);
    let can = shown
        && !typing
        && GESTURES.load(Ordering::Acquire)
        && walking.climb.is_none()
        && walking.descend.is_none()
        && !refuel::hands_full()
        && !crate::wash_mode::is_active()
        && !crate::flashlight_mode::is_active()
        && !HELD_STILL.load(Ordering::Acquire)
        && !CRANK_BUSY.load(Ordering::Acquire);
    let down = really_down(gesture_key());
    let cancel = really_down(windows::Win32::UI::Input::KeyboardAndMouse::VK_ESCAPE);
    let busy = GESTURE_BUSY.load(Ordering::Acquire) || GESTURE_STROLLS.load(Ordering::Acquire);
    let which = match crate::gesture_wheel::frame(down, can, cancel) {
        Some(Choice::Tap(_)) if busy => {
            GESTURE_STOP.store(true, Ordering::Release);
            None
        }
        Some(Choice::Do(which) | Choice::Tap(Some(which))) => Some(which),
        _ => None,
    };
    // A cigarette from the backpack, or something eaten or drunk.
    // Had with the hands taken or at a gesture, it waits a little for them.
    if let Some(word) = crate::needs::just_had() {
        let item = (word as usize >> 4 & 0xF).checked_sub(1);
        let gesture = match word & 0xF {
            westplay_shared::needs::HAD_SMOKE => Some(animation::Gesture::SMOKING),
            _ => item.and_then(meals::gesture_for),
        };
        walking.taken = gesture.map(|gesture| (Instant::now(), gesture, item));
    }
    if walking.taken.is_some_and(|(when, ..)| when.elapsed() > Duration::from_secs(8)) {
        walking.taken = None;
    }
    // Sitting on the beach chair, it's had there (owner 2026-12-31).
    if can
        && which.is_none()
        && SEATED.load(Ordering::Acquire)
        && !GESTURE_STOP.load(Ordering::Acquire)
        && let Some((_, gesture, item)) = walking.taken.take()
    {
        log!("character: the gesture {gesture} asked for, sitting");
        walking.eats = item;
        SEAT_ASKED.store(gesture as i32, Ordering::Release);
    }
    let which = which.or_else(|| {
        let (_, gesture, item) = walking.taken.take_if(|_| can && !busy)?;
        walking.eats = item;
        Some(gesture)
    });
    let keys = (0..CONTROL_KEYS.len())
        .filter(|&i| really_down(VIRTUAL_KEY(virtual_key(CONTROL_KEYS[i]))))
        .fold(0u32, |all, i| all | 1 << i);
    let steps = keys & 0b1111;
    GESTURE_GO.store(shown && !typing && (steps != 0 || walking.moving), Ordering::Release);
    // The walking keys go on with one that can be walked with; the others end it, the run key only on the move.
    let strolls = GESTURE_STROLLS.load(Ordering::Acquire);
    let with_it = strolls || asked_walking() || GESTURE_WALKS.load(Ordering::Acquire);
    let run = 1 << RUN;
    let ends = !(if with_it { 0b1111 } else { 0 } | if strolls { 0 } else { run });
    if let Some(which) = which {
        log!("character: the gesture {which} asked for{}", if walking.third_person { "" } else { ", in first person" });
        crate::bridge::put_phone_away("a gesture");
        if !walking.third_person {
            walking.gesture_from_first = true;
            // SAFETY: on the game's main thread, with the walking camera `start` made and holds.
            unsafe { set_third_person(game, walking, true, true) };
        }
        GESTURE_STOP.store(false, Ordering::Release);
        GESTURE_ASKED.store(which as i32, Ordering::Release);
        walking.gesture_asked = Some(Instant::now());
    } else if keys & !walking.gesture_keys & ends != 0 && shown && !typing && !at_chair {
        // Another key pressed, or a walking one at a gesture only for standing: the arms down first.
        GESTURE_ASKED.store(-1, Ordering::Release);
        if busy {
            GESTURE_STOP.store(true, Ordering::Release);
        }
    }
    walking.gesture_keys = keys;
    if walking.gesture_asked.is_some_and(|at| at.elapsed() > GESTURE_WITHIN) {
        GESTURE_ASKED.store(-1, Ordering::Release);
    }
    if at_chair {
        walking.gesture_asked = None;
    } else if !at_gesture() {
        walking.gesture_asked = None;
        GESTURE_STOP.store(false, Ordering::Release);
        SEAT_ASKED.store(-1, Ordering::Release);
        if view_pressed || !walking.third_person {
            walking.gesture_from_first = false;
        }
        if std::mem::take(&mut walking.gesture_from_first) {
            // SAFETY: as above.
            unsafe { set_third_person(game, walking, false, true) };
        }
    } else if view_pressed {
        // The player's own choice of view stays.
        walking.gesture_from_first = false;
    }
}

/// The body at `feet`, its hands brought to the trailer's crank as it takes it, and back to the player's own place after.
fn to_crank(at: &mut AtCrank, feet: Placement, yaw: f32, dt: f32) -> Placement {
    let busy = CRANK_BUSY.load(Ordering::Acquire);
    if let Some(spot) = *CRANK_SPOT.lock().unwrap() {
        at.spot = Some(spot);
    }
    let step = dt / CRANK_INTO;
    at.into = if busy && at.spot.is_some() { (at.into + step).min(1.0) } else { (at.into - step).max(0.0) };
    let Some(spot) = at.spot else { return feet };
    if at.into <= 0.0 {
        if !busy && !WALK_TO_CRANK.load(Ordering::Acquire) {
            at.spot = None;
        }
        return feet;
    }
    let [x, y, z] = feet.world();
    let (dx, dz) = (spot.feet[0] - x, spot.feet[1] - z);
    if dx.hypot(dz) > CRANK_OFF {
        return feet;
    }
    let into = f64::from(at.into * at.into * (3.0 - 2.0 * at.into));
    let up = (spot.shaft - y - cranks::HEIGHT).clamp(-CRANK_OFF_UP, CRANK_OFF_UP);
    Placement::at([x + dx * into, y + up * into, z + dz * into], yaw / std::f32::consts::TAU)
}

/// The first-person view brought to the crank and down to the hands, then free to look about it (`nozzle_frame`'s way).
fn look_at_crank(looked: &mut f32, yaw: &mut f32, pitch: &mut f32, to: f32, dt: f32) {
    use std::f32::consts::{PI, TAU};
    let off = (*yaw - to + PI).rem_euclid(TAU) - PI;
    if *looked < 1.0 {
        *looked = (*looked + dt / CRANK_LOOK_INTO).min(1.0);
        let part = if *looked >= 1.0 { 1.0 } else { 1.0 - (-dt * 9.0).exp() };
        *yaw = (to + off * (1.0 - part)).rem_euclid(TAU);
        *pitch += (-CRANK_LOOK_DOWN - *pitch) * part;
    } else {
        *yaw = (to + off.clamp(-CRANK_LOOK_SIDE, CRANK_LOOK_SIDE)).rem_euclid(TAU);
    }
}

/// The first-person eyes at the crank, the person `turned` this far (turns, less than 0 the other way): over the body's
/// own place there, ahead of its neck as it leans. `eyes` away from it.
fn crank_eyes(at: &AtCrank, eyes: &Placement, turned: f64) -> Placement {
    let Some(spot) = at.spot.filter(|_| at.into > 0.0) else { return *eyes };
    let [x, y, z] = eyes.world();
    if (spot.feet[0] - x).hypot(spot.feet[1] - z) > CRANK_OFF {
        return *eyes;
    }
    let into = f64::from(at.into * at.into * (3.0 - 2.0 * at.into));
    let lean = ((turned - CRANK_LEAN_AT) * std::f64::consts::TAU).cos();
    let ahead = ahead_of(spot.yaw, CRANK_EYES + CRANK_EYES_LEAN * lean);
    let to = [spot.feet[0] + ahead[0], spot.feet[1] + ahead[1]];
    Placement {
        rotation: eyes.rotation,
        ..Placement::at([x + (to[0] - x) * into, y - CRANK_EYES_DOWN * into, z + (to[1] - z) * into], 0.0)
    }
}

/// How fast the body turns to stand along the trailer at its crank (radians a second).
const CRANK_TURN: f32 = 2.2;

/// `from` turned toward `to` by at most `step` (radians), the short way round.
fn turn_toward(from: f32, to: f32, step: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    let off = (to - from + PI).rem_euclid(TAU) - PI;
    (from + off.clamp(-step, step)).rem_euclid(TAU)
}

/// Camera 0 `distance` behind the player's chest, looking where they look (the mouse turns it about them).
fn behind(eyes: &Placement, under: f64, distance: f64) -> Placement {
    // Where the rotation (w, x, y, z) looks: the camera's -z turned by it.
    let [w, x, y, z] = eyes.rotation.map(f64::from);
    let forward = [-2.0 * (x * z + w * y), 2.0 * (w * x - y * z), -(1.0 - 2.0 * (x * x + y * y))];
    let [ex, ey, ez] = eyes.world();
    let pivot = ey - under + PIVOT_OVER_FEET;
    // Looking up from far (the wheel's farthest), the camera would go under the ground: never under the feet and
    // `OVER_FEET_LEAST` (it rises, still looking the same way).
    let lowest = ey - under + OVER_FEET_LEAST;
    let y = (pivot + lift_at(distance) - distance * forward[1]).max(lowest);
    let at = [ex - distance * forward[0], y, ez - distance * forward[2]];
    Placement { rotation: eyes.rotation, ..Placement::at(at, 0.0) }
}

/// L on foot: the flashlight on (the game's light on WestPlay's mover, in the hand) or off.
///
/// # Safety
/// On the game's main thread, `walking` as `start` made it.
unsafe fn switch_flashlight(game: &Game, walking: &mut Walking) {
    let Some(people) = game.people.as_ref() else {
        log!("character: no flashlight (the game's people code wasn't found)");
        return;
    };
    // SAFETY: on the game's main thread, with what `person::locate` found; the camera read guarded.
    unsafe {
        if let Some(flashlight) = walking.flashlight.take() {
            person::hide_thing(people, flashlight);
            log!("character: flashlight off");
            return;
        }
        let Some(eyes) = read::<Placement>(walking.camera as usize + PLACEMENT) else { return };
        match person::show_thing(people, &in_hand(&eyes, walking.look_yaw, walking.look_pitch), FLASHLIGHT) {
            Ok(flashlight) => {
                walking.flashlight = Some(flashlight);
                log!("character: flashlight on");
            }
            Err(why) => log!("character: no flashlight ({FLASHLIGHT}, WestPlay's mod): {why}"),
        }
    }
}

/// The flashlight in the right hand, under the eyes, pointed where the player looks (`yaw`, `pitch`).
fn in_hand(eyes: &Placement, yaw: f32, pitch: f32) -> Placement {
    let [x, y, z] = eyes.world();
    let (turn, [right, down, forward]) = (f64::from(yaw), FLASHLIGHT_HELD);
    // A heading of θ looks along (-sin θ, -cos θ); its right is (cos θ, -sin θ).
    let (ahead, side) = ([-turn.sin(), -turn.cos()], [turn.cos(), -turn.sin()]);
    let at = [x + side[0] * right + ahead[0] * forward, y + down, z + side[1] * right + ahead[1] * forward];
    Placement { rotation: look_rotation(yaw, pitch), ..Placement::at(at, 0.0) }
}

/// V while walking: third person (the person on the player's feet, the camera behind) or first (the same person
/// without the head, the camera where it was: owner 2026-11-05, "see the arms, the legs, not a floating camera").
/// With `body` false, no body either way (getting out, climbing in: the camera goes its own way).
///
/// # Safety
/// On the game's main thread, `walking` as `start` made it.
unsafe fn set_third_person(game: &Game, walking: &mut Walking, third: bool, body: bool) {
    walking.third_person = third;
    let Some(people) = game.people.as_ref() else {
        log!("character: third person {third}, no body (the game's people code wasn't found)");
        return;
    };
    // SAFETY: on the game's main thread, with what `person::locate` found; the cameras read guarded.
    unsafe {
        if let Some(shown) = walking.person.take() {
            person::hide(people, shown);
        }
        if body {
            let Some(mut eyes) = read::<Placement>(walking.camera as usize + PLACEMENT) else { return };
            if let Some(view) = read::<Placement>(walking.debug as usize + PLACEMENT) {
                eyes.rotation = view.rotation;
            }
            // Facing where the player looks at first; after, where they walk (in first person, where they look).
            walking.body_yaw = yaw_of(eyes.rotation);
            walking.last_at = None;
            let under = feet_under(walking, game.physics.as_ref());
            let spawn_at = walking
                .stay
                .as_ref()
                .and_then(hotel::Stay::lying_body)
                .unwrap_or_else(|| on_feet(&eyes, walking.body_yaw, under));
            match person::show(people, &spawn_at, chosen_person(), chosen_outfit(), !third) {
                Ok(mut shown) => {
                    let (owner, model, instance) = shown.parts(people);
                    log!(
                        "character: the person: owner {owner:#x}, model {model:#x} ({}), instance {instance:#x}",
                        class_name(&game.image, model).unwrap_or_else(|| "?".into())
                    );
                    log!("character: feet {under:.2} m under the eyes");
                    walking.person = Some(shown);
                }
                Err(why) => log!("character: no body: {why}"),
            }
        }
    }
    log!("character: {} person", if third { "third" } else { "first" });
}

/// The walk key at the driver's door: first person (no body), and the camera climbing in from where it is
/// (false if camera 0 can't be read: straight into the cab, as before).
///
/// # Safety
/// On the game's main thread, `state.walking` as `start` made it.
unsafe fn begin_climb(state: &mut State, truck: &crate::telemetry::Truck) -> bool {
    let (Some(Some(game)), Some(walking)) = (&state.game, &mut state.walking) else { return false };
    // By the nearest door (the passenger's lands on the passenger's seat: owner 2026-12-10).
    let by = nearest_door(walking, truck).map_or(climb::Door::Driver, |(door, _)| door);
    // SAFETY: as the caller says; camera 0 read guarded.
    unsafe {
        let Some(from) = read::<Placement>(walking.debug as usize + PLACEMENT) else { return false };
        // In third person, the camera into the person's eyes first, the body hidden only there (owner 2026-11-14:
        // "first the camera comes close to him, then he disappears"); else as before.
        let eyes = walking.third_person.then(|| read::<Placement>(walking.camera as usize + PLACEMENT)).flatten();
        if eyes.is_none() {
            set_third_person(game, walking, false, false);
        }
        if walking.flashlight.is_some() {
            switch_flashlight(game, walking);
        }
        if let (Some(people), Some(nozzle)) = (game.people.as_ref(), walking.nozzle.take()) {
            person::hide_thing(people, nozzle);
        }
        if let Some(people) = game.people.as_ref() {
            person::chair_at(people, person::OWN_CHAIR, &mut walking.chair, None);
        }
        walking.seat = None;
        walking.hose = None;
        crate::hose_draw::set(None);
        no_habits();
        walking.wash_was_third = None;
        walking.flashlight_was_third = None;
        crate::wash_mode::set_active(false);
        crate::flashlight_mode::set_active(false);
        crate::fuel_bubble::set(None);
        walking.climb = Some(match eyes {
            Some(eyes) => {
                climb::Climb::from_behind(from.world(), eyes.world(), walking.look_yaw, walking.look_pitch, truck, by)
            }
            None => climb::Climb::new(from.world(), walking.look_yaw, walking.look_pitch, truck, by),
        });
        crate::bridge::put_phone_away("climbing into the truck");
    }
    walking.last = Instant::now();
    log!("character: climbing in (first person, by the {by:?} door)");
    true
}

/// A frame of the climb in (or, `out`, of getting out): camera 0 where it has got to; true once at its end.
///
/// # Safety
/// On the game's main thread, `walking` as `start` made it.
unsafe fn climb_frame(walking: &mut Walking, out: bool) -> Result<bool, &'static str> {
    let now = Instant::now();
    let dt = now.duration_since(walking.last).as_secs_f32().clamp(0.0, 0.1);
    walking.last = now;
    // The mouse's moves while climbing are dropped (the look is the climb's).
    LOOK_DX.store(0, Ordering::Release);
    LOOK_DY.store(0, Ordering::Release);
    let way = if out { walking.descend.as_mut() } else { walking.climb.as_mut() };
    let Some(climb) = way else { return Ok(true) };
    let (view, landed) = climb.go(dt);
    if landed {
        steps::play(false);
    }
    // Climbing in, at the door on the ground: it opens (the way's second place, `climb::path`).
    if !out && climb.passed(climb.door_key(), dt) {
        steps::door(steps::Door::Open, 0.0);
    }
    // Right before reaching the seat, start a quick dark blink so Camera 1 loads the full dashboard behind it.
    if !out && climb.blink_now(dt) {
        crate::fade::blink();
    }
    // From behind the person, the camera now in their eyes: the body goes (`climbing`'s caller hides it).
    if !out && climb.reached_eyes(dt) {
        walking.hide_body = true;
    }
    let Some((at, yaw, pitch)) = view else { return Ok(true) };
    // SAFETY: camera 0 is the game's own, read guarded before it's written, as `step` writes it.
    unsafe {
        read::<Placement>(walking.debug as usize + PLACEMENT).ok_or("camera 0 is gone")?;
        let placement = Placement { rotation: look_rotation(yaw, pitch), ..Placement::at(at, 0.0) };
        (walking.debug.add(PLACEMENT) as *mut Placement).write_unaligned(placement);
        (walking.debug.add(CAMERA_ANGLES) as *mut [f32; 2])
            .write_unaligned([yaw, pitch.rem_euclid(std::f32::consts::TAU)]);
    }
    Ok(false)
}

/// Gives the input back as it was and lets the walking camera go; back to the cab (the game's camera 1 key)
/// if `to_cab`.
fn stop(state: &mut State, why: &str, to_cab: bool) {
    crate::wash_mode::set_active(false);
    crate::flashlight_mode::set_active(false);
    crate::fuel_bubble::set(None);
    let Some(walking) = state.walking.take() else { return };
    WALKING.store(false, Ordering::Release);
    // The press that got back in isn't held into the next walk (it ended that one at once: owner 2026-11-04, F8
    // "had to be pressed twice").
    state.held_since = None;
    let Some(Some(game)) = state.game.as_ref() else { return };
    // SAFETY: on the game's main thread; the input fields are the ones the camera's activate wrote, put back
    // as they were (and applied as it applies them); the camera released through the game's assignment.
    unsafe {
        let i = &walking.input;
        (i.input as *mut u8).add(i.context).cast::<u64>().write_unaligned(i.context_was);
        let flag = (i.input as *mut u8).add(i.flag);
        if flag.read() != i.flag_was {
            flag.write(i.flag_was);
            (i.apply)(i.input as *mut u8);
        }
        if let (Some(shown), Some(people)) = (walking.person, game.people.as_ref()) {
            person::hide(people, shown);
        }
        if let (Some(flashlight), Some(people)) = (walking.flashlight, game.people.as_ref()) {
            person::hide_thing(people, flashlight);
        }
        if let (Some(nozzle), Some(people)) = (walking.nozzle, game.people.as_ref()) {
            person::hide_thing(people, nozzle);
        }
        if let Some(people) = game.people.as_ref() {
            let mut chair = walking.chair;
            person::chair_at(people, person::OWN_CHAIR, &mut chair, None);
            if let Some(mut room) = walking.room {
                room.show(people, false);
            }
            if let Some(mut stay) = walking.stay {
                stay.show(people, false);
            }
        }
        room::ended();
        hotel::ended();
        crate::hose_draw::set(None);
        no_habits();
        // No more rays for the camera.
        crate::ray::camera_stop();
        // The bumping shape let go as the camera's destructor lets go of the capsule's own, before the body goes.
        if let (Some((_, system)), Some(physics)) = (walking.body, game.physics.as_ref())
            && let Some(vtable) = read::<usize>(system as usize)
            && let Some(destroy) = read::<usize>(vtable + physics.destroy_shape_slot)
        {
            for shape in [walking.bump, walking.traffic, walking.cab].into_iter().flatten() {
                std::mem::transmute::<usize, DestroyShape>(destroy)(system, shape);
            }
        }
        let mut held = walking.camera;
        (game.assign)(&mut held, std::ptr::null_mut());
        // Camera 0 parked outside the cab, off the driver's head: climbing in left it there, where the cab's
        // camera is, and the next getting out took it for on screen (it is "on screen" only within a metre of the
        // drawn camera), walked with it and the cab's camera stayed drawn (owner 2026-11-05: "sometimes he gets
        // out but the camera stays in the cab"). Now that one presses its key first, as it should.
        // (Parked by `CabReturn` once the cab's own camera is drawn: on the seat till then.)
        if to_cab && read::<Placement>(walking.debug as usize + PLACEMENT).is_some() {
            let truck = crate::telemetry::truck();
            let door = walking.climb.as_ref().map_or(climb::Door::Driver, |c| c.door);
            let at = kept_camera(&truck, door);
            let yaw = (truck.heading * std::f32::consts::TAU).rem_euclid(std::f32::consts::TAU);
            let placement = Placement { rotation: look_rotation(yaw, 0.0), ..Placement::at(at, 0.0) };
            (walking.debug.add(PLACEMENT) as *mut Placement).write_unaligned(placement);
            (walking.debug.add(CAMERA_ANGLES) as *mut [f32; 2]).write_unaligned([yaw, 0.0]);
            state.cab_return = Some(CabReturn::new(walking.debug as usize, door, at, Instant::now()));
        }
    }
    if to_cab {
        let key = cab_camera();
        key.send(true);
        state.release = Some(key);
    }
    log!("character: stopped walking ({why})");
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn in_first_person_the_view_and_the_eyes_come_to_the_crank_and_back() {
        let (mut looked, mut yaw, mut pitch) = (0.0, 0.2f32, 0.3f32);
        for _ in 0..60 {
            look_at_crank(&mut looked, &mut yaw, &mut pitch, 3.0, 1.0 / 60.0);
        }
        assert!((yaw - 3.0).abs() < 1e-3 && (pitch + CRANK_LOOK_DOWN).abs() < 1e-3, "{yaw} {pitch}");
        // Then a glance, not past the side.
        (yaw, pitch) = (3.5, -0.4);
        look_at_crank(&mut looked, &mut yaw, &mut pitch, 3.0, 1.0 / 60.0);
        assert!((yaw - 3.5).abs() < 1e-4 && pitch == -0.4);
        yaw = 5.0;
        look_at_crank(&mut looked, &mut yaw, &mut pitch, 3.0, 1.0 / 60.0);
        assert!((yaw - 3.0 - CRANK_LOOK_SIDE).abs() < 1e-3);

        let eyes = Placement::at([10.0, 1.6, 20.0], 0.0);
        let spot = CrankSpot { feet: [10.3, 20.4], shaft: 1.02, yaw: 1.0 };
        let mut at = AtCrank { spot: Some(spot), ..AtCrank::default() };
        assert_eq!(crank_eyes(&at, &eyes, 0.0).world(), eyes.world());
        at.into = 1.0;
        for k in 0..20 {
            let turned = f64::from(k) / 20.0;
            let [x, y, z] = crank_eyes(&at, &eyes, turned).world();
            // The way the body looks: always ahead of the neck (`girar_manivela.py`, measured), never far from it.
            let (ahead, neck) = (
                -(x - 10.3) * 1f64.sin() - (z - 20.4) * 1f64.cos(),
                0.103 + 0.206 * ((turned - 0.8) * std::f64::consts::TAU).cos(),
            );
            assert!((0.05..0.30).contains(&(ahead - neck)), "{turned}: {ahead} {neck}");
            assert!((y - 1.5).abs() < 1e-3);
        }
    }

    #[test]
    fn the_cabs_key_is_pressed_again_only_while_the_parked_camera_is_drawn() {
        let (parked, cab) = ([-235_601.0, 11.0, -50_968.0], [-235_598.0, 12.0, -50_968.0]);
        let start = Instant::now();
        // Frames of 20 ms: what's drawn and whether the game takes keys, at each; the presses and when it was over.
        let run = |at: &dyn Fn(u64, usize) -> ([f64; 3], bool)| {
            let mut back = CabReturn::new(0, climb::Door::Driver, parked, start);
            let mut presses = Vec::new();
            for ms in (0..20_000).step_by(20) {
                let (drawn, takes) = at(ms, presses.len());
                match back.step(Some(drawn), takes, start + Duration::from_millis(ms)) {
                    Back::Waiting => {}
                    Back::Press => presses.push(ms),
                    Back::Over => return (presses, ms),
                }
            }
            panic!("never over");
        };
        // The first press taken: none again.
        assert!(run(&|_, _| (cab, true)).0.is_empty());
        // Missed (the climb's last place still drawn a moment): once more, and it's back.
        let (presses, over) = run(&|ms, n| (if ms < 100 || n > 0 { cab } else { parked }, true));
        assert_eq!(presses, [600]);
        assert!(over < 3_000);
        // In the menu, or another window in front: not till back in the game.
        let (presses, _) = run(&|ms, n| (if n > 0 { cab } else { parked }, ms >= 5_000));
        assert!(presses.len() == 1 && presses[0] >= 5_400, "{presses:?}");
        // A friend's PC: the cab two seconds in; one frame of another place isn't it.
        let (presses, over) = run(&|ms, _| (if ms == 1_000 || ms > 2_080 { cab } else { parked }, true));
        assert!(presses.len() == 3 && over > 4_000, "{presses:?} {over}");
        // Never taken: not pressed for ever, and still watched for the player's own press.
        let (presses, over) = run(&|ms, _| (if ms < 17_000 { parked } else { cab }, true));
        assert!(presses.len() == PRESSES as usize - 1 && over > 19_000, "{} {over}", presses.len());
        // Dark, on the seat, only while camera 0 is the one drawn.
        let mut back = CabReturn::new(0, climb::Door::Driver, parked, start);
        assert!(back.dark(start) && !back.dark(start + DARK_FOR));
        for _ in 0..OTHERS {
            assert!(back.waiting());
            back.step(Some(cab), true, start);
        }
        assert!(!back.waiting() && !back.dark(start));
    }

    /// The tests turning walking on, one at a time (they share it).
    static WALKING_TESTS: Mutex<()> = Mutex::new(());

    #[test]
    fn setting_off_is_seen_as_moving_from_its_first_frame_and_soon_at_its_pace() {
        // Whatever the game adds to the limit, even nothing.
        for (most, at) in [(0.8, WALK_OFF_AT), (0.95, WALK_OFF_AT), (WALK_SPEED, WALK_OFF_AT), (RUN_SPEED, RUN_OFF_AT)] {
            for fps in [30.0, 60.0, 144.0] {
                let mut limit = most * at;
                let mut seconds = 0.0;
                while limit < most {
                    limit = toward_pace(limit, most, true, 1.0 / fps);
                    seconds += 1.0 / fps;
                    // Over the walk's threshold in under a tenth of a second.
                    assert!(seconds < 0.1 || f64::from(limit) > TURNS_ABOVE, "{most} at {fps}: {limit}");
                    assert!(seconds < 0.5, "{most} at {fps}");
                }
            }
        }
        assert!(f64::from(0.95 * WALK_OFF_AT) > TURNS_ABOVE);
    }

    #[test]
    fn a_placement_is_a_sector_and_a_place_in_it() {
        // Camera 0 as the game kept it (ETS2 1.61, 2026-11-04).
        let p = Placement { local: [-171.205, 49.924, 185.7], sector: [-225, 327], rotation: [1.0, 0.0, 0.0, 0.0] };
        let w = p.world();
        assert!((w[0] + 115371.205).abs() < 0.01 && (w[2] - 167609.7).abs() < 0.01);
        let back = Placement::at(w, 0.0);
        assert_eq!(back.sector, [-225, 327]);
        assert!((back.local[0] - p.local[0]).abs() < 0.01);
    }

    #[test]
    fn a_heading_turns_about_the_vertical() {
        // A quarter turn: (cos 45°, 0, sin 45°, 0).
        let r = Placement::at([0.0; 3], 0.25).rotation;
        assert!((r[0] - r[2]).abs() < 1e-6 && r[1] == 0.0 && r[3] == 0.0);
    }

    #[test]
    fn the_door_is_on_the_drivers_side() {
        let truck = |head_x: f32, heading: f32| crate::telemetry::Truck {
            position: [100.0, 10.0, 200.0],
            heading,
            speed: 0.0,
            pitch: 0.0,
            roll: 0.0,
            parking_brake: true,
            multiplayer: false,
            head: [head_x, 2.5, -1.8],
        };
        // Facing north (-z): left-hand drive, the door to the west; right-hand drive, to the east.
        let left = door_of(&truck(-0.6, 0.0), climb::Door::Driver);
        assert!((left[0] - 98.4).abs() < 1e-6 && (left[2] - 197.95).abs() < 1e-6 && (left[1] - 11.8).abs() < 1e-6);
        assert!((door_of(&truck(0.6, 0.0), climb::Door::Driver)[0] - 101.6).abs() < 1e-6);
        // Turned a quarter (facing west): the left-hand door to the south.
        let turned = door_of(&truck(-0.6, 0.25), climb::Door::Driver);
        assert!((turned[2] - 201.6).abs() < 1e-6 && (turned[0] - 97.95).abs() < 1e-6);
    }

    #[test]
    fn the_heading_is_read_back_from_a_rotation() {
        // The walking camera as the game turned it: heading 4.694 rad, rotation (0.701, 0, -0.713, 0).
        assert!((yaw_of([0.701, 0.0, -0.713, 0.0]) - 4.694).abs() < 0.01);
        // Any heading made into a rotation reads back.
        for turns in [0.1f32, 0.3, 0.6, 0.9] {
            let r = Placement::at([0.0; 3], turns).rotation;
            assert!((yaw_of(r) - turns * std::f32::consts::TAU).abs() < 1e-4);
        }
        // Looking down too (a turn about the vertical, then about the side): still the same heading.
        let (t, p) = (1.0f32 / 2.0, -0.4f32 / 2.0);
        let r = [t.cos() * p.cos(), t.cos() * p.sin(), t.sin() * p.cos(), -t.sin() * p.sin()];
        assert!((yaw_of(r) - 1.0).abs() < 1e-4);
    }

    #[test]
    fn patterns_read_as_written() {
        assert_eq!(pattern("48 ?? C3"), vec![Some(0x48), None, Some(0xc3)]);
        assert!(fits(&[0x48, 0x11, 0xc3], &pattern("48 ?? C3")));
        assert_eq!(pattern(START_SITE).len(), 42);
        assert_eq!(pattern(FACTORY_SITE).len(), 43);
        assert_eq!(pattern(WORLD_SITE).len(), 51);
        assert_eq!(pattern(ACTIVATE).len(), 51);
        // The offsets `physics_of` reads are inside them.
        assert_eq!(pattern(LAYER_SITE).len(), 17);
        assert_eq!(pattern(SHAPE_SITE).len(), 35);
        assert_eq!(pattern(SYSTEM_SITE).len(), 14);
        assert_eq!(pattern(MARGIN_SITE).len(), 11);
        assert_eq!(pattern(SET_LAYER).len(), 25);
        assert_eq!(pattern(SET_SHAPE_LAYER).len(), 14);
        assert_eq!(pattern(RELEASE_SITE).len(), 43);
    }

    #[test]
    fn shift_and_ctrl_are_kept_from_the_game_on_either_side_while_walking() {
        let _one = WALKING_TESTS.lock();
        WALKING.store(true, Ordering::Release);
        let keys = [VK_SHIFT, VK_LSHIFT, VK_RSHIFT, VK_CONTROL, VK_LCONTROL, VK_RCONTROL];
        let taken = keys.iter().all(|k| takes(u32::from(k.0)));
        let scancodes = [0x2a, 0x36, 0x1d, 0x9d].iter().all(|&code| takes_scancode(code));
        WALKING.store(false, Ordering::Release);
        assert!(taken && scancodes);
        assert!(!takes(u32::from(VK_LSHIFT.0)) && !takes_scancode(0x2a));
    }

    /// Back in the cab, camera 0 is left where getting out again can't take it for the cab's camera: more than the
    /// metre `start` allows (on its largest axis) from the driver's head, whichever way the truck faces.
    #[test]
    fn ahead_is_where_a_heading_looks() {
        let [x, z] = ahead_of(0.0, 1.0);
        assert!(x.abs() < 1e-9 && (z + 1.0).abs() < 1e-9);
        let [x, z] = ahead_of(std::f32::consts::FRAC_PI_2, 2.0);
        assert!((x + 2.0).abs() < 1e-6 && z.abs() < 1e-6);
        // The headless body behind the eyes: opposite the view.
        let (back, turned) =
            (ahead_of(1.0, -FIRST_PERSON_BACK), ahead_of(1.0 + std::f32::consts::PI, FIRST_PERSON_BACK));
        assert!((back[0] - turned[0]).abs() < 1e-6 && (back[1] - turned[1]).abs() < 1e-6);
    }

    #[test]
    fn camera_0_is_parked_off_the_drivers_head() {
        for side in [-0.6f32, 0.6] {
            for turn in 0..16 {
                let truck = crate::telemetry::Truck {
                    position: [100.0, 10.0, 200.0],
                    heading: turn as f32 / 16.0,
                    speed: 0.0,
                    pitch: 0.0,
                    roll: 0.0,
                    parking_brake: true,
                    multiplayer: false,
                    head: [side, 2.3, -1.7],
                };
                let head = in_truck(&truck, truck.head.map(f64::from));
                let parked = parked_camera(&truck);
                let off = (0..3).map(|i| (parked[i] - head[i]).abs()).fold(0.0, f64::max);
                assert!(off > 1.5, "{off} at heading {turn}/16, side {side}");
                // Till the cab's own camera is drawn: on the seat, told from it.
                let kept = kept_camera(&truck, climb::Door::Driver);
                let off = (0..3).map(|i| (kept[i] - head[i]).abs()).fold(0.0, f64::max);
                assert!(off > SAME_PLACE && off < 0.2, "{off} at heading {turn}/16, side {side}");
            }
        }
    }

    #[test]
    fn the_wheel_brings_the_camera_nearer_and_farther_within_limits() {
        // A notch forward: 12 % nearer; back: farther; never past the limits.
        assert!((zoomed(BEHIND, 120) - BEHIND * ZOOM_STEP).abs() < 1e-9);
        assert!(zoomed(BEHIND, -120) > BEHIND);
        assert_eq!(zoomed(BEHIND, 120 * 40), ZOOM_NEAREST);
        assert_eq!(zoomed(BEHIND, -120 * 40), ZOOM_FARTHEST);
        // A fine wheel (a few counts at a time) adds up as one notch.
        let fine = (0..12).fold(BEHIND, |d, _| zoomed(d, 10));
        assert!((fine - zoomed(BEHIND, 120)).abs() < 1e-9);
        // Eased: most of the way in 0.15 s, never past it, nothing with no time.
        let mut d = BEHIND;
        for _ in 0..9 {
            d = eased(d, 2.0, 1.0 / 60.0);
        }
        assert!(d > 2.0 && d < 2.2, "{d}");
        assert_eq!(eased(3.0, 2.0, 0.0), 3.0);
        // Near, over the shoulder; at the usual distance and farther, as before.
        assert!(lift_at(ZOOM_NEAREST) > lift_at(BEHIND));
        assert_eq!(lift_at(BEHIND), LIFT);
        assert_eq!(lift_at(ZOOM_FARTHEST), LIFT);
        // The camera at the distance chosen.
        let eyes = Placement::at([100.0, 10.0, 200.0], 0.0);
        assert!((behind(&eyes, FEET_UNDER_EYES, 2.0).world()[2] - 202.0).abs() < 1e-3);
    }

    #[test]
    fn the_third_person_camera_is_behind_and_over_the_eyes() {
        // Looking north (-z, no turn): the camera south of the eyes (+z), over them, looking the same way.
        let eyes = Placement::at([100.0, 10.0, 200.0], 0.0);
        let cam = behind(&eyes, FEET_UNDER_EYES, BEHIND).world();
        let pivot = 10.0 - FEET_UNDER_EYES + PIVOT_OVER_FEET;
        assert!((cam[2] - (200.0 + BEHIND)).abs() < 1e-3 && (cam[1] - (pivot + LIFT)).abs() < 1e-3);
        assert!((cam[0] - 100.0).abs() < 1e-3 && behind(&eyes, FEET_UNDER_EYES, BEHIND).rotation == eyes.rotation);
        // A quarter turn (looking west, -x, as the walking camera's heading reads it): the camera to the east.
        let turned = Placement::at([100.0, 10.0, 200.0], 0.25);
        assert!((yaw_of(turned.rotation) - std::f32::consts::FRAC_PI_2).abs() < 1e-4);
        assert!((behind(&turned, FEET_UNDER_EYES, BEHIND).world()[0] - (100.0 + BEHIND)).abs() < 1e-3);
        // The person on the feet, turned the same way.
        let feet = on_feet(&turned, yaw_of(turned.rotation), FEET_UNDER_EYES);
        assert!((feet.world()[1] - (10.0 - FEET_UNDER_EYES)).abs() < 1e-3);
        assert!((yaw_of(feet.rotation) - yaw_of(turned.rotation)).abs() < 1e-4);
    }

    #[test]
    fn the_body_turns_where_the_player_walks_the_short_way() {
        use std::f32::consts::{FRAC_PI_2, PI};
        // Walking north (-z) is heading 0; west (-x) a quarter turn; south half a turn.
        assert!(heading_of(0.0, -1.0).abs() < 1e-5);
        assert!((heading_of(-1.0, 0.0) - FRAC_PI_2).abs() < 1e-5);
        assert!((heading_of(0.0, 1.0) - PI).abs() < 1e-5);
        // From 350° to 10°: through 0°, not back round.
        let (from, to) = (350f32.to_radians(), 10f32.to_radians());
        let turned = turn_toward(from, to, 5f32.to_radians());
        assert!((turned - 355f32.to_radians()).abs() < 1e-4);
        assert!((turn_toward(from, to, 1.0) - to).abs() < 1e-4);
    }

    #[test]
    fn the_body_eases_into_a_turn_and_out_of_it_never_past_it() {
        let dt = 1.0 / 60.0;
        let (mut yaw, mut rate, mut frames, mut fastest) = (0.0f32, 0.0f32, 0, 0.0f32);
        let mut rates = Vec::new();
        // Almost half a turn walking: it starts slowly, is turned within about half a second, never overshoots.
        let to = 170f32.to_radians();
        while (yaw - to).abs() > 1e-3 && frames < 120 {
            (yaw, rate) = ease_turn(yaw, rate, to, false, dt);
            assert!(yaw <= to + 1e-4);
            fastest = fastest.max(rate);
            rates.push(rate);
            frames += 1;
        }
        assert!(frames < 30, "{frames} frames");
        assert!(rates[0] < 0.5 * TURN_MOST.0, "eased in: {}", rates[0]);
        assert!(fastest <= TURN_MOST.0 + 1e-3);
        assert!(*rates.last().unwrap() < fastest, "eased out");
        // Leaning: none straight on; into the turn, a few degrees at most.
        let feet = Placement::at([0.0, 0.0, 0.0], 0.1);
        assert_eq!(leaning(feet, 0.0).rotation, feet.rotation);
        let leaned = leaning(feet, RUN_LEAN.1).rotation;
        let norm: f32 = leaned.iter().map(|v| v * v).sum();
        assert!((norm - 1.0).abs() < 1e-5);
        assert!((yaw_of(leaned) - 0.1 * std::f32::consts::TAU).abs() < 1e-3, "the heading kept");
    }

    #[test]
    fn the_look_is_made_as_the_games_cameras_make_theirs() {
        // A heading and a pitch read back as made (`yaw_of`, and the pitch from where the view looks).
        for (yaw, pitch) in [(0.0f32, 0.0f32), (1.0, -0.3), (4.0, 0.3), (6.0, -1.1)] {
            let r = look_rotation(yaw, pitch);
            assert!((yaw_of(r) - yaw).abs() < 1e-4);
            let [w, x, y, z] = r;
            assert!(((2.0 * (w * x - y * z)).asin() - pitch).abs() < 1e-4);
        }
        // Looking up, the camera behind goes lower than the eyes, but not under the feet.
        let eyes = Placement { rotation: look_rotation(0.0, PITCH_UP), ..Placement::at([0.0, 10.0, 0.0], 0.0) };
        let cam = behind(&eyes, FEET_UNDER_EYES, BEHIND).world();
        assert!(cam[1] < 10.0 && cam[1] > 10.0 - FEET_UNDER_EYES);
        // Nor from the wheel's farthest.
        let far = behind(&eyes, FEET_UNDER_EYES, ZOOM_FARTHEST).world();
        assert!(far[1] >= 10.0 - FEET_UNDER_EYES + OVER_FEET_LEAST - 1e-9, "{}", far[1]);
    }

    #[test]
    fn v_is_kept_from_the_game_while_walking() {
        let _one = WALKING_TESTS.lock();
        WALKING.store(true, Ordering::Release);
        // V, or the key chosen in the Launcher when it's open on this PC (its bridge is read here too).
        let chosen = u32::from(view_key().0);
        let (key, code) = (takes(chosen), takes_scancode(view_scancode()));
        WALKING.store(false, Ordering::Release);
        assert!(key && code && !takes(chosen), "key {chosen:#x}: {key} {code}");
    }

    #[test]
    fn g_never_opens_the_garage_while_walking() {
        let _one = WALKING_TESTS.lock();
        let g = u32::from(virtual_key(GESTURE_KEY));
        WALKING.store(true, Ordering::Release);
        let (key, code) = (takes(g), takes_scancode(GESTURE_KEY.1));
        WALKING.store(false, Ordering::Release);
        assert!(key && code && !takes(g) && !takes_scancode(GESTURE_KEY.1), "{key} {code}");
    }

    #[test]
    fn the_capsules_layers_are_the_right_ones() {
        // The road world's collision table (ETS2 1.61, read in the game): who each layer meets.
        let meets = |row: u32, layer: u32| row >> layer & 1 == 1;
        let (row_9, row_3) =
            (0b1111_1111_1000_0111_1111_1010_0000_0110u32, 0b0000_0000_0001_0000_0000_0001_0100_0000u32);
        // Layer 9: the ground and fixed world (1, 2), no vehicle (4 traffic, 6/7 the truck, 8 the trailer).
        assert!(meets(row_9, 1) && meets(row_9, 2));
        assert!([4, 6, 7, 8].iter().all(|&v| !meets(row_9, v)));
        // Layer 3: the truck's chassis and the trailer, nothing else of the world.
        assert!(meets(row_3, 6) && meets(row_3, 8) && !meets(row_3, 1));
        assert_eq!((BODY_LAYER, BUMP_LAYER), (9, 3));
        // Layer 16: only the truck (6, 7) and 9; the truck's listener skips it for damage (`test esi, 0x10008`).
        let row_16 = (1u32 << 6) | (1 << 7) | (1 << 9);
        assert!(meets(row_16, 7) && !meets(row_16, 8) && !meets(row_16, 4) && !meets(row_16, 1));
        assert_eq!(0x10008u32 >> CAB_LAYER & 1, 1, "no damage from it");
    }
}
