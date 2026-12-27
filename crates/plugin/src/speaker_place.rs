//! Placing the truck's speakers in the cab itself (owner 2026-12-10: "I look inside the cab and put the dots where I
//! want the sound to come from: I add a dot and put it there with the mouse, a click or a drag; green the mids,
//! blue the bass, red the tweeters"). The app starts it (the cab's Settings › Sound: the bridge's
//! `HostBlock::speaker_dots`, a session with the speakers there are); here they're drawn over the cab as coloured
//! dots where they are, from the driver's eyes, and the player moves them by looking:
//!
//! - `1`, `2`, `3`: a new bass, mid or tweeter, held where the player looks, [`NEW_AT`] away;
//! - the left button: takes the dot looked at, and puts down the one held;
//! - the wheel: the one held nearer or further, or the one looked at louder or quieter;
//! - the right button: the dot looked at plays the next kind (bass, mids, highs);
//! - `Delete` (or `Backspace`): takes the one looked at (or held) away;
//! - `Enter`: done (the app keeps them and ends the session);
//! - `Tab`: picks the dots one after another, ringed, for those the look can't reach (owner 2026-12-11: "the bass
//!   ones I couldn't take, the camera doesn't get to them"; the game's cab camera stops short of the roof);
//! - the arrows (up, down, left, right) and `Page Up`/`Page Down` (ahead, back): push the one held or picked.
//!
//! A dot taken keeps where it was against the look (it isn't pulled to the screen's middle), and a dot is "looked
//! at" well around the look ([`AIM_WIDE`]), so one past where the camera turns can still be taken.
//!
//! What it changes goes back to the app at once (`PluginBlock::speaker_edit`), which plays the cab's music from them
//! as they are. The look is the game's own (its mouse view): only those keys, the buttons and the wheel are kept from
//! the game while placing, and only in the cab's camera (on foot, outside, in the game's menu or using the screen
//! with the interaction key, placing waits).
//!
//! The dots are where the app's cab space has them (the SDK's head space: x right, y up, z back, from where the cab
//! turns), seen from the head (the SDK's `truck.head.offset` place and turn) with the game's field of view, as the
//! seats' balloon is (owner 2026-12-10 there: the game's `uset g_fov`). The cab's own sway is left out (a few cm).

use std::ffi::c_void;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, Ordering};
use std::time::{Duration, Instant};

use westplay_shared::{KIND_BASS, KIND_MID, KIND_TWEETER, MOST_LEVEL, MOST_SPEAKERS, SpeakerDot, SpeakerDots};
use windows::Win32::Graphics::Direct3D11::{
    D3D11_TEXTURE2D_DESC, ID3D11Device, ID3D11ShaderResourceView, ID3D11Texture2D,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT;
use windows::Win32::Graphics::Dxgi::IDXGISwapChain;
use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
use windows::core::Interface;

use crate::handset::{Quad, view_format};
use crate::log;
use crate::speaker_card::{Bit, Card, Font, MUTED, SILVER_TEXT, TEXT};

/// A new dot's distance from the eyes, and the nearest and furthest a held one goes (metres).
pub const NEW_AT: f64 = 0.6;
const NEAREST: f64 = 0.2;
const FURTHEST: f64 = 3.0;
/// A wheel's notch (DirectInput's), and how much one moves a held dot (a factor) or a level (dB).
const NOTCH: i32 = 120;
const NOTCH_DISTANCE: f64 = 1.08;
const NOTCH_LEVEL: f32 = 1.0;
/// A dot's size in the cab (its radius, metres), and within what angle of the look it's the one looked at (radians,
/// the least: further away it's still this much).
const DOT_RADIUS: f64 = 0.035;
const AIM_LEAST: f64 = 0.06;
/// The nearest dot within this of the look (radians, about 17°) is the one looked at, if none is within its size.
const AIM_WIDE: f64 = 0.30;
/// A dot picked with `Tab` stays picked until the look turns this far from where it was then (radians).
const PICK_LOOK: f64 = 0.6;
/// How fast the arrows push a dot (metres a second).
const PUSH_SPEED: f64 = 0.35;
/// The app's told the dots this often at most while one is dragged (each other change at once).
const SAY_EVERY: Duration = Duration::from_millis(40);

/// The keys while placing (virtual-key codes) and, read through DirectInput, their scan codes.
const KEY_BASS: [u32; 2] = [0x31, 0x61];
const KEY_MID: [u32; 2] = [0x32, 0x62];
const KEY_TWEETER: [u32; 2] = [0x33, 0x63];
const KEY_DELETE: [u32; 2] = [0x2e, 0x08];
const KEY_DONE: [u32; 1] = [0x0d];
const KEY_PICK: [u32; 1] = [0x09];
/// Pushing: up, down, left, right, ahead (`Page Up`), back (`Page Down`).
const KEY_PUSH: [u32; 6] = [0x26, 0x28, 0x25, 0x27, 0x21, 0x22];
const PUSH_WAY: [[f64; 3]; 6] =
    [[0.0, 1.0, 0.0], [0.0, -1.0, 0.0], [-1.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, -1.0], [0.0, 0.0, 1.0]];
const SCANCODES: [u32; 17] =
    [0x02, 0x03, 0x04, 0x4f, 0x50, 0x51, 0xd3, 0x0e, 0x1c, 0x9c, 0x0f, 0xc8, 0xd0, 0xcb, 0xcd, 0xc9, 0xd1];

/// What the player did this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Input {
    /// A new dot of this kind.
    add: Option<u32>,
    /// The left button pressed, the right button pressed, `Delete`, `Enter`.
    take: bool,
    next_kind: bool,
    delete: bool,
    done: bool,
    /// `Tab`: the next dot picked.
    pick: bool,
    /// Where the arrows push the dot held or picked this frame (metres, cab space).
    push: [f64; 3],
    /// The wheel turned (DirectInput's units: [`NOTCH`] a notch; up, further and louder).
    wheel: i32,
}

#[derive(Debug, Default)]
struct Place {
    /// The app's session placed in (0: none).
    session: u32,
    seq: u32,
    dots: Vec<SpeakerDot>,
    /// The dot held, and how far from the eyes.
    held: Option<(usize, f64)>,
    /// Where the held dot is against the look (its heading and pitch less the look's, radians).
    held_off: (f64, f64),
    aimed: Option<usize>,
    /// The dot picked with `Tab`, and the look then.
    picked: Option<(usize, [f64; 3])>,
    done: bool,
    /// Changed since the app was last told, and when it was.
    unsaid: bool,
    said: Option<Instant>,
    /// How many dots the app was last told of: a dot added or taken away is told at once, only a held dot's moves
    /// wait for [`SAY_EVERY`].
    said_count: usize,
    /// The keys and buttons down last frame (each one's bit).
    keys: u32,
    buttons: u32,
    shown: bool,
    last_frame: Option<Instant>,
}

static PLACE: Mutex<Option<Place>> = Mutex::new(None);
/// While placing shows (the cab's camera, nothing else in the way): the keys, buttons and wheel are kept from the
/// game.
static ACTIVE: AtomicBool = AtomicBool::new(false);
/// The mouse's buttons as the game's DirectInput reads say (bit 0 left, bit 1 right) and its wheel since taken.
static BUTTONS: AtomicU32 = AtomicU32::new(0);
static WHEEL: AtomicI32 = AtomicI32::new(0);

/// Whether the game is kept from `key` (a virtual key) now.
pub fn takes(key: u32) -> bool {
    ACTIVE.load(Ordering::Acquire)
        && (KEY_BASS.contains(&key)
            || KEY_MID.contains(&key)
            || KEY_TWEETER.contains(&key)
            || KEY_DELETE.contains(&key)
            || KEY_DONE.contains(&key)
            || KEY_PICK.contains(&key)
            || KEY_PUSH.contains(&key))
}

/// Whether the game is kept from a key it reads through DirectInput (its scan code) now.
pub fn takes_scancode(scancode: u32) -> bool {
    ACTIVE.load(Ordering::Acquire) && SCANCODES.contains(&scancode)
}

/// Whether the mouse's buttons (left and right) and wheel are placing's now (`input` keeps them from the game).
pub fn takes_mouse() -> bool {
    ACTIVE.load(Ordering::Acquire)
}

/// A mouse button (0 left, 1 right) down or up, as the game's read says.
pub fn button(index: usize, down: bool) {
    if index < 2 {
        if down {
            BUTTONS.fetch_or(1 << index, Ordering::AcqRel);
        } else {
            BUTTONS.fetch_and(!(1 << index), Ordering::AcqRel);
        }
    }
}

/// The wheel turned (DirectInput's units, a notch [`NOTCH`]).
pub fn wheel(delta: i32) {
    WHEEL.fetch_add(delta, Ordering::AcqRel);
}

/// Whether `key` is down, as it really is (not as the game is told while placing keeps it).
///
/// Our `GetAsyncKeyState` hook gives the real state to calls from inside `guarded`. `on_present` already runs inside
/// it (`Present`'s hook), where a second `guarded` is skipped as re-entrant: so the query is made straight away
/// there, and wrapped only when called from outside. (Wrapped always, it never ran in the game: owner 2026-12-11,
/// "I pressed 1, 2 and 3 and it didn't put any".)
fn really_down(key: u32) -> bool {
    // SAFETY: a plain query, no pointers.
    let query = || unsafe { GetAsyncKeyState(key as i32) } as u16 & 0x8000 != 0;
    let mut down = None;
    crate::hooks::guarded(|| down = Some(query()));
    down.unwrap_or_else(query)
}

/// Where a look goes (a unit vector, cab space), from its heading and pitch (turns: heading to the left, pitch up,
/// 0 straight ahead, along -z).
fn look_dir(heading: f32, pitch: f32) -> [f64; 3] {
    let (h, p) = (f64::from(heading) * std::f64::consts::TAU, f64::from(pitch) * std::f64::consts::TAU);
    [-h.sin() * p.cos(), p.sin(), -h.cos() * p.cos()]
}

/// A direction's heading and pitch (radians; [`look_dir`]'s, so heading to the left, pitch up).
fn angles_of(dir: [f64; 3]) -> (f64, f64) {
    let len = length(dir).max(1e-9);
    ((-dir[0]).atan2(-dir[2]), (dir[1] / len).clamp(-1.0, 1.0).asin())
}

/// A direction from its heading and pitch (radians).
fn dir_of(heading: f64, pitch: f64) -> [f64; 3] {
    let p = pitch.clamp(-1.55, 1.55);
    [-heading.sin() * p.cos(), p.sin(), -heading.cos() * p.cos()]
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot3(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn length(a: [f64; 3]) -> f64 {
    dot3(a, a).sqrt()
}

fn at_of(dot: &SpeakerDot) -> [f64; 3] {
    dot.at.map(f64::from)
}

/// The dot looked at from `eye` along `dir`: the nearest the look within its size (or [`AIM_LEAST`]).
fn aimed(dots: &[SpeakerDot], eye: [f64; 3], dir: [f64; 3]) -> Option<usize> {
    dots.iter()
        .enumerate()
        .filter_map(|(i, dot)| {
            let to = sub(at_of(dot), eye);
            let far = length(to);
            if far < 1e-6 {
                return Some((i, 0.0));
            }
            let angle = (dot3(to, dir) / far).clamp(-1.0, 1.0).acos();
            let size = (DOT_RADIUS * 1.6 / far).atan().max(AIM_LEAST);
            // Within its size it's as good as on it; further, the nearest within the wide cone.
            (angle <= AIM_WIDE.max(size)).then_some((i, (angle - size).max(0.0)))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(i, _)| i)
}

fn next_kind(kind: u32) -> u32 {
    match kind {
        KIND_BASS => KIND_MID,
        KIND_MID => KIND_TWEETER,
        _ => KIND_BASS,
    }
}

impl Place {
    fn new(dots: &SpeakerDots) -> Self {
        let list = dots.list().iter().copied().filter(SpeakerDot::is_sound).collect();
        // Said back once at once: the app knows the plugin has them.
        Self { session: dots.session, dots: list, unsaid: true, ..Default::default() }
    }

    /// What the player did this frame, from `eye` looking along `dir` (cab space).
    fn step(&mut self, input: Input, eye: [f64; 3], dir: [f64; 3]) {
        let (look_h, look_p) = angles_of(dir);
        // Where the held dot goes: its place against the look, `far` from the eyes.
        let place = |far: f64, off: (f64, f64)| {
            let d = dir_of(look_h + off.0, look_p + off.1);
            [eye[0] + d[0] * far, eye[1] + d[1] * far, eye[2] + d[2] * far].map(|v| v as f32)
        };
        // Taking a dot where it is: how far, and where against the look.
        let hold_at = |at: [f64; 3]| {
            let to = sub(at, eye);
            let (h, p) = angles_of(to);
            let mut dh = h - look_h;
            if dh > std::f64::consts::PI {
                dh -= std::f64::consts::TAU;
            } else if dh < -std::f64::consts::PI {
                dh += std::f64::consts::TAU;
            }
            (length(to).clamp(NEAREST, FURTHEST), (dh, p - look_p))
        };
        if let Some(kind) = input.add
            && self.dots.len() < MOST_SPEAKERS
        {
            self.dots.push(SpeakerDot { at: place(NEW_AT, (0.0, 0.0)), level: 0.0, kind });
            self.held = Some((self.dots.len() - 1, NEW_AT));
            self.held_off = (0.0, 0.0);
            self.picked = None;
            self.unsaid = true;
        }
        // Picked with `Tab`: the next one (after the last, none); dropped when the look turns well away.
        if input.pick && self.held.is_none() {
            let next = match self.picked.map(|(i, _)| i).or(self.aimed) {
                Some(i) if self.picked.is_some() => (i + 1 < self.dots.len()).then_some(i + 1),
                Some(i) => Some((i + 1) % self.dots.len().max(1)),
                None => (!self.dots.is_empty()).then_some(0),
            };
            self.picked = next.filter(|&i| i < self.dots.len()).map(|i| (i, dir));
        }
        if let Some((_, then)) = self.picked
            && dot3(then, dir).clamp(-1.0, 1.0).acos() > PICK_LOOK
        {
            self.picked = None;
        }
        if self.held.is_none() {
            self.aimed = self.picked.map(|(i, _)| i).or_else(|| aimed(&self.dots, eye, dir));
        }
        if input.take {
            match (self.held, self.aimed) {
                (Some(_), _) => self.held = None,
                (None, Some(i)) => {
                    let (far, off) = hold_at(at_of(&self.dots[i]));
                    self.held = Some((i, far));
                    self.held_off = off;
                }
                _ => {}
            }
            self.unsaid = true;
        }
        let pushed = input.push != [0.0; 3];
        if pushed
            && self.held.is_none()
            && let Some(i) = self.aimed
        {
            let at = at_of(&self.dots[i]);
            self.dots[i].at = [0, 1, 2].map(|k| (at[k] + input.push[k]).clamp(-9.0, 9.0) as f32);
            self.unsaid = true;
        }
        let notches = input.wheel as f64 / f64::from(NOTCH);
        if let Some((i, far)) = self.held.as_mut() {
            if pushed {
                let at = at_of(&self.dots[*i]);
                let (f, off) = hold_at([0, 1, 2].map(|k| at[k] + input.push[k]));
                (*far, self.held_off) = (f, off);
            }
            if input.wheel != 0 {
                *far = (*far * NOTCH_DISTANCE.powf(notches)).clamp(NEAREST, FURTHEST);
            }
            let at = place(*far, self.held_off);
            if self.dots[*i].at != at {
                self.dots[*i].at = at;
                self.unsaid = true;
            }
        } else if input.wheel != 0
            && let Some(i) = self.aimed
        {
            let level = &mut self.dots[i].level;
            *level = (*level + NOTCH_LEVEL * notches.round() as f32).clamp(-MOST_LEVEL, MOST_LEVEL);
            self.unsaid = true;
        }
        if input.next_kind
            && self.held.is_none()
            && let Some(i) = self.aimed
        {
            self.dots[i].kind = next_kind(self.dots[i].kind);
            self.unsaid = true;
        }
        if input.delete {
            let gone = self.held.map(|(i, _)| i).or(self.aimed);
            if let Some(i) = gone {
                self.dots.remove(i);
                self.held = None;
                self.aimed = None;
                self.picked = None;
                self.unsaid = true;
            }
        }
        if input.done {
            self.held = None;
            self.picked = None;
            self.done = true;
            self.unsaid = true;
        }
    }

    /// The dots for the app, if it's time to tell it: something changed and (a dot being dragged) not too soon.
    fn to_say(&mut self, now: Instant) -> Option<SpeakerDots> {
        let soon = self.held.is_some()
            && self.dots.len() == self.said_count
            && self.said.is_some_and(|at| now.saturating_duration_since(at) < SAY_EVERY);
        if !self.unsaid || (soon && !self.done) {
            return None;
        }
        self.unsaid = false;
        self.said = Some(now);
        self.said_count = self.dots.len();
        self.seq = self.seq.wrapping_add(1).max(1);
        let mut dots =
            SpeakerDots { session: self.session, seq: self.seq, done: u32::from(self.done), ..Default::default() };
        dots.set_list(&self.dots);
        Some(dots)
    }
}

/// Whether the cab's camera is drawn now (the dashboard's mark or the screen this frame or the last two), not on
/// foot.
fn in_cab(bridge: &westplay_shared::Bridge) -> bool {
    let plugin = &bridge.plugin;
    let frame = plugin.heartbeat.load(Ordering::Acquire);
    let drawn = plugin.screen_frame.load(Ordering::Acquire).max(plugin.cab_frame.load(Ordering::Acquire));
    drawn > 0 && frame.saturating_sub(drawn) <= 2 && !crate::character::walking()
}

/// Each frame, on the render thread: the app's session taken, the player's keys and mouse, the app told, the dots
/// drawn.
///
/// # Safety
/// `swapchain` is the game's live swap chain, on the render thread inside `Present`.
pub unsafe fn on_present(swapchain: *mut c_void) {
    let Some(bridge) = crate::bridge::get().filter(|_| crate::bridge::host_alive()) else {
        ACTIVE.store(false, Ordering::Release);
        return;
    };
    let wanted = bridge.host.speaker_dots.read().unwrap_or_default();
    let mut guard = PLACE.lock().unwrap_or_else(|e| e.into_inner());
    if wanted.session == 0 {
        if guard.take().is_some() {
            log!("speakers: placing ended");
        }
        ACTIVE.store(false, Ordering::Release);
        return;
    }
    if guard.as_ref().is_none_or(|p| p.session != wanted.session) {
        log!("speakers: placing in the cab ({} speakers)", wanted.list().len());
        *guard = Some(Place::new(&wanted));
    }
    let Some(place) = guard.as_mut() else { return };
    let shown = !place.done
        && in_cab(bridge)
        && !crate::telemetry::paused()
        && !crate::input::interaction_active()
        && !crate::bridge::phone_out();
    if shown != place.shown {
        place.shown = shown;
        log!("speakers: the dots {}", if shown { "shown" } else { "hidden (not in the cab's camera)" });
    }
    ACTIVE.store(shown, Ordering::Release);

    // The keys and buttons pressed since last frame (each one's bit), only while shown.
    let keys = [&KEY_BASS[..], &KEY_MID, &KEY_TWEETER, &KEY_DELETE, &KEY_DONE, &KEY_PICK]
        .iter()
        .enumerate()
        .fold(0u32, |bits, (i, list)| bits | (u32::from(shown && list.iter().any(|&k| really_down(k))) << i));
    // Not shown, the hooks don't say the buttons: they start up again when it shows.
    let buttons = if shown {
        BUTTONS.load(Ordering::Acquire)
    } else {
        BUTTONS.store(0, Ordering::Release);
        0
    };
    let wheel_turned = WHEEL.swap(0, Ordering::AcqRel);
    // The arrows push while held down: as far as this frame's time (a long frame no more than a twentieth).
    let now = Instant::now();
    let frame_time = place.last_frame.map_or(0.0, |t| now.saturating_duration_since(t).as_secs_f64().min(0.05));
    place.last_frame = Some(now);
    let mut push = [0.0f64; 3];
    if shown {
        for (key, way) in KEY_PUSH.iter().zip(PUSH_WAY) {
            if really_down(*key) {
                (0..3).for_each(|k| push[k] += way[k] * PUSH_SPEED * frame_time);
            }
        }
    }
    let pressed = keys & !place.keys;
    let clicked = buttons & !place.buttons;
    (place.keys, place.buttons) = (keys, buttons);

    let truck = crate::telemetry::truck();
    let (cabin, _, _) = crate::telemetry::cabin_suspension();
    // The eyes where they are: the driver's head, moved to the seat sat on (another seat, the dots stay where they
    // are in the cab: owner 2026-12-11).
    let seat = bridge.plugin.seat_offset.each_ref().map(|v| f64::from(f32::from_bits(v.load(Ordering::Acquire))));
    let eye = [0, 1, 2].map(|i| f64::from(truck.head[i] - cabin[i]) + if seat[i].is_finite() { seat[i] } else { 0.0 });
    let (heading, pitch) = crate::telemetry::head_look();
    let dir = look_dir(heading, pitch);
    if shown {
        let add = [KIND_BASS, KIND_MID, KIND_TWEETER].into_iter().enumerate().find(|(i, _)| pressed & (1 << i) != 0);
        let input = Input {
            add: add.map(|(_, kind)| kind),
            take: clicked & 1 != 0,
            next_kind: clicked & 2 != 0,
            delete: pressed & (1 << 3) != 0,
            done: pressed & (1 << 4) != 0,
            pick: pressed & (1 << 5) != 0,
            push,
            wheel: wheel_turned,
        };
        place.step(input, eye, dir);
    }
    if let Some(dots) = place.to_say(Instant::now()) {
        bridge.plugin.speaker_edit.write(&dots);
        if dots.done != 0 {
            log!("speakers: placing done ({} speakers)", dots.count);
        }
    }
    if !shown {
        return;
    }
    let view = View { eye, dir };
    let dots = place.dots.clone();
    let (held, aimed) = (place.held.map(|(i, _)| i), place.aimed);
    drop(guard);
    // SAFETY: the caller's contract, passed on.
    unsafe { draw(swapchain, &view, &dots, held, aimed) };
}

/// Where the eyes are and look (cab space).
struct View {
    eye: [f64; 3],
    dir: [f64; 3],
}

// ---- Drawing ----

/// The game's vertical field of view (degrees) in its options (`uset g_fov "72"`), if there and sensible.
fn fov_of(config: &str) -> Option<f64> {
    config.lines().find_map(|line| {
        let mut words = line.split_whitespace();
        (words.next() == Some("uset") && words.next() == Some("g_fov"))
            .then(|| words.next()?.trim_matches('"').parse::<f64>().ok())
            .flatten()
            .filter(|v| (25.0..=120.0).contains(v))
    })
}

/// The cab camera's vertical field of view (radians), the game's (read again every few seconds), else 72°.
fn fov_y() -> f64 {
    if let Some(drawn) = crate::float_screen::cab_fov_y() {
        return drawn;
    }
    static READ: Mutex<Option<(Instant, f64)>> = Mutex::new(None);
    let mut read = READ.lock().unwrap_or_else(|e| e.into_inner());
    let now = Instant::now();
    match *read {
        Some((when, fov)) if now.saturating_duration_since(when) < Duration::from_secs(5) => fov,
        _ => {
            let fov = crate::log::game_documents()
                .and_then(|dir| std::fs::read_to_string(dir.join("config.cfg")).ok())
                .and_then(|config| fov_of(&config))
                .unwrap_or(72.0)
                .to_radians();
            *read = Some((now, fov));
            fov
        }
    }
}

/// Where a point `at` from the eyes looking along `dir` is on the screen (pixels), and how far ahead (metres), if in
/// front of the eyes.
fn project(at: [f64; 3], dir: [f64; 3], width: f32, height: f32, fov_y: f64) -> Option<(f32, f32, f64)> {
    let right = {
        let r = [-dir[2], 0.0, dir[0]];
        let len = (r[0] * r[0] + r[2] * r[2]).sqrt();
        if len < 1e-6 {
            return None;
        }
        [r[0] / len, 0.0, r[2] / len]
    };
    let up = [
        right[1] * dir[2] - right[2] * dir[1],
        right[2] * dir[0] - right[0] * dir[2],
        right[0] * dir[1] - right[1] * dir[0],
    ];
    let (z, x, y) = (dot3(at, dir), dot3(at, right), dot3(at, up));
    if z < 0.08 {
        return None;
    }
    let tan_y = (fov_y / 2.0).tan();
    let tan_x = tan_y * f64::from(width / height.max(1.0));
    let (nx, ny) = ((x / (z * tan_x)) as f32, (y / (z * tan_y)) as f32);
    Some(((nx * 0.5 + 0.5) * width, (0.5 - ny * 0.5) * height, z))
}

/// Each kind's colour (0xRRGGBB): blue the bass, green the mids, red the highs.
fn colour(kind: u32) -> u32 {
    match kind {
        KIND_BASS => 0x3b82f6,
        KIND_MID => 0x22c55e,
        _ => 0xef4444,
    }
}

/// A dot's sprite (premultiplied BGRA, `SPRITE` square): the colour, a white rim, and (looked at or held) a white
/// ring around it.
const SPRITE: u32 = 96;
fn paint_dot(rgb: u32, ring: bool) -> Vec<u8> {
    let size = SPRITE as f32;
    let c = size / 2.0;
    let (r, g, b) = (((rgb >> 16) & 0xff) as f32, ((rgb >> 8) & 0xff) as f32, (rgb & 0xff) as f32);
    let disc = size * 0.30;
    let rim = size * 0.04;
    let (ring_in, ring_out) = (size * 0.40, size * 0.47);
    let mut out = vec![0u8; (SPRITE * SPRITE * 4) as usize];
    for y in 0..SPRITE {
        for x in 0..SPRITE {
            let d = (x as f32 + 0.5 - c).hypot(y as f32 + 0.5 - c);
            let cover =
                |inner: f32, outer: f32| ((d - inner + 0.5).clamp(0.0, 1.0)) * ((outer - d + 0.5).clamp(0.0, 1.0));
            // The disc (its colour, nearly opaque), its white rim, the ring.
            let fill = (disc - d + 0.5).clamp(0.0, 1.0);
            let white = cover(disc - rim, disc).max(if ring { cover(ring_in, ring_out) } else { 0.0 });
            let a_fill = fill * 0.92;
            let a = white + a_fill * (1.0 - white);
            let px = &mut out[((y * SPRITE + x) * 4) as usize..][..4];
            let mix = |col: f32| (255.0 * white + col * a_fill * (1.0 - white)).round().clamp(0.0, 255.0) as u8;
            px[0] = mix(b);
            px[1] = mix(g);
            px[2] = mix(r);
            px[3] = (a * 255.0).round().clamp(0.0, 255.0) as u8;
        }
    }
    out
}

/// The words, in the game's language (Portuguese, Spanish, else English).
struct Words {
    title: &'static str,
    /// The help's rows (owner 2026-12-11: "make this menu nicer, more elegant and functional").
    add: &'static str,
    moving: &'static str,
    adjust: &'static str,
    kinds: [&'static str; 3],
    sides: [&'static str; 3],
    born: &'static str,
    click: &'static str,
    take_drop: &'static str,
    choose: &'static str,
    arrows: &'static str,
    ahead_back: &'static str,
    wheel: &'static str,
    wheel_does: &'static str,
    right: &'static str,
    right_does: &'static str,
    delete: &'static str,
    deletes: &'static str,
    finish: &'static str,
    take: &'static str,
    drop: &'static str,
    distance: &'static str,
    /// Under the look's mark when no dot is looked at.
    here: &'static str,
    choose_one: &'static str,
}

fn words(language: &str) -> Words {
    match language {
        "pt" => Words {
            title: "ALTO-FALANTES DA CABINE",
            add: "PÔR",
            moving: "MEXER",
            adjust: "AJUSTAR",
            kinds: ["Grave", "Médio", "Agudo"],
            sides: ["Os dois lados", "Lado esquerdo", "Lado direito"],
            born: "nasce onde você olha",
            click: "Clique",
            take_drop: "Pegar / soltar",
            choose: "Escolher",
            arrows: "Mover",
            ahead_back: "Frente / trás",
            wheel: "Roda",
            wheel_does: "Distância ou volume",
            right: "Btn dir.",
            right_does: "Trocar tipo",
            delete: "Del",
            deletes: "Apagar",
            finish: "Concluir",
            take: "Pegar",
            drop: "Soltar",
            distance: "Distância",
            here: "Pôr uma caixa aqui",
            choose_one: "Escolher uma",
        },
        "es" => Words {
            title: "ALTAVOCES DE LA CABINA",
            add: "PONER",
            moving: "MOVER",
            adjust: "AJUSTAR",
            kinds: ["Graves", "Medios", "Agudos"],
            sides: ["Ambos lados", "Lado izquierdo", "Lado derecho"],
            born: "aparece donde miras",
            click: "Clic",
            take_drop: "Coger / soltar",
            choose: "Elegir",
            arrows: "Mover",
            ahead_back: "Delante / atrás",
            wheel: "Rueda",
            wheel_does: "Distancia o volumen",
            right: "Btn der.",
            right_does: "Cambiar tipo",
            delete: "Supr",
            deletes: "Borrar",
            finish: "Terminar",
            take: "Coger",
            drop: "Soltar",
            distance: "Distancia",
            here: "Poner un altavoz aquí",
            choose_one: "Elegir uno",
        },
        _ => Words {
            title: "CAB SPEAKERS",
            add: "ADD",
            moving: "MOVE",
            adjust: "ADJUST",
            kinds: ["Bass", "Mids", "Tweeter"],
            sides: ["Both sides", "Left side", "Right side"],
            born: "appears where you look",
            click: "Click",
            take_drop: "Pick up / drop",
            choose: "Choose",
            arrows: "Move",
            ahead_back: "Ahead / back",
            wheel: "Wheel",
            wheel_does: "Distance or volume",
            right: "Right btn",
            right_does: "Change kind",
            delete: "Del",
            deletes: "Remove",
            finish: "Done",
            take: "Pick up",
            drop: "Drop",
            distance: "Distance",
            here: "Put a speaker here",
            choose_one: "Choose one",
        },
    }
}

fn kind_index(kind: u32) -> usize {
    match kind {
        KIND_BASS => 0,
        KIND_MID => 1,
        _ => 2,
    }
}

/// A key and what it does, spaced as the help's rows have them.
fn key_does(row: &mut Vec<Bit>, key: &str, does: &str) {
    row.extend([Bit::Key(key.into(), false), Bit::Gap(0.4), Bit::Text(does.into(), TEXT, Font::Body), Bit::Gap(1.2)]);
}

/// The help at the top: the title with how many of each kind there are, then the keys, a row each for putting,
/// moving and adjusting, `Enter` in red at the end.
fn help_card(dots: &[SpeakerDot], language: &str) -> Card {
    let w = words(language);
    let mut title = vec![Bit::Text(w.title.into(), SILVER_TEXT, Font::Title), Bit::Gap(2.0), Bit::Fill];
    for kind in [KIND_BASS, KIND_MID, KIND_TWEETER] {
        let count = dots.iter().filter(|d| d.kind == kind).count();
        title.extend([
            Bit::Dot(colour(kind)),
            Bit::Gap(0.3),
            Bit::Text(count.to_string(), TEXT, Font::Bold),
            Bit::Gap(0.9),
        ]);
    }
    title.push(Bit::Text(format!("{}/{MOST_SPEAKERS}", dots.len()), MUTED, Font::Bold));
    let mut add = vec![Bit::Section(w.add.into())];
    for (i, kind) in [KIND_BASS, KIND_MID, KIND_TWEETER].into_iter().enumerate() {
        add.extend([
            Bit::Key((i + 1).to_string(), false),
            Bit::Gap(0.45),
            Bit::Dot(colour(kind)),
            Bit::Gap(0.3),
            Bit::Text(w.kinds[i].into(), TEXT, Font::Body),
            Bit::Gap(1.2),
        ]);
    }
    add.push(Bit::Text(w.born.into(), MUTED, Font::Body));
    let mut moving = vec![Bit::Section(w.moving.into())];
    key_does(&mut moving, w.click, w.take_drop);
    key_does(&mut moving, "Tab", w.choose);
    key_does(&mut moving, "↑ ↓ ← →", w.arrows);
    key_does(&mut moving, "PgUp  PgDn", w.ahead_back);
    let mut adjust = vec![Bit::Section(w.adjust.into())];
    key_does(&mut adjust, w.wheel, w.wheel_does);
    key_does(&mut adjust, w.right, w.right_does);
    key_does(&mut adjust, w.delete, w.deletes);
    adjust.extend([
        Bit::Fill,
        Bit::Key("Enter".into(), true),
        Bit::Gap(0.4),
        Bit::Text(w.finish.into(), TEXT, Font::Bold),
    ]);
    Card { rows: vec![title, add, moving, adjust], titled: true }
}

/// What's under the dot looked at or held (its kind, its side as the app plays it, its level or distance, the
/// click's use), or under the look's mark with none.
fn label_card(dot: Option<&SpeakerDot>, held: Option<f64>, language: &str) -> Card {
    let w = words(language);
    let mut row = Vec::new();
    match dot {
        Some(dot) => {
            let kind = kind_index(dot.kind);
            let side = match dot.kind {
                KIND_BASS => 0,
                _ if dot.at[0] < -0.15 => 1,
                _ if dot.at[0] > 0.15 => 2,
                _ => 0,
            };
            row.extend([
                Bit::Dot(colour(dot.kind)),
                Bit::Gap(0.4),
                Bit::Text(w.kinds[kind].into(), colour(dot.kind), Font::Bold),
                Bit::Gap(0.7),
            ]);
            match held {
                Some(far) => {
                    row.extend([Bit::Text(format!("{:.0} cm", far * 100.0), MUTED, Font::Body), Bit::Gap(1.3)]);
                    key_does(&mut row, w.click, w.drop);
                    key_does(&mut row, w.wheel, w.distance);
                }
                None => {
                    row.extend([
                        Bit::Text(format!("{} · {:+.0} dB", w.sides[side], dot.level), MUTED, Font::Body),
                        Bit::Gap(1.3),
                    ]);
                    key_does(&mut row, w.click, w.take);
                }
            }
        }
        None => {
            row.extend([Bit::Key("1".into(), false), Bit::Gap(0.2), Bit::Key("2".into(), false), Bit::Gap(0.2)]);
            key_does(&mut row, "3", w.here);
            key_does(&mut row, "Tab", w.choose_one);
        }
    }
    // The last gap off: the card ends at its text.
    if matches!(row.last(), Some(Bit::Gap(_))) {
        row.pop();
    }
    Card { rows: vec![row], titled: false }
}

struct Texture {
    size: (u32, u32),
    view: ID3D11ShaderResourceView,
}

struct Renderer {
    device: ID3D11Device,
    quad: Quad,
    format: DXGI_FORMAT,
    /// Each kind's sprite, plain and ringed, and the look's mark; the help panel (its words and height); the label (its text).
    dots: Vec<Texture>,
    help: Option<((String, u32), Texture)>,
    label: Option<((String, u32), Texture)>,
}

// SAFETY: used only on the game's render thread (`Present`), behind the mutex.
unsafe impl Send for Renderer {}

static DRAWING: Mutex<Option<Result<Renderer, ()>>> = Mutex::new(None);

/// # Safety
/// `swapchain` is the game's live swap chain, on the render thread inside `Present`.
unsafe fn draw(swapchain: *mut c_void, view: &View, dots: &[SpeakerDot], held: Option<usize>, aimed: Option<usize>) {
    // SAFETY: the live swap chain on the game's render thread (the caller's contract).
    unsafe {
        let Some(swapchain) = IDXGISwapChain::from_raw_borrowed(&swapchain) else { return };
        let Ok(device) = swapchain.GetDevice::<ID3D11Device>() else { return };
        let Ok(back) = swapchain.GetBuffer::<ID3D11Texture2D>(0) else { return };
        let mut desc = D3D11_TEXTURE2D_DESC::default();
        back.GetDesc(&mut desc);
        drop(back);
        let format = view_format(desc.Format);
        let mut guard = DRAWING.lock().unwrap_or_else(|e| e.into_inner());
        if matches!(&*guard, Some(Ok(r)) if r.device != device || r.format != format) {
            *guard = None;
        }
        if guard.is_none() {
            let made =
                Quad::new(&device).map_err(|e| log!("speakers: couldn't make the dots' quad: {e}")).and_then(|quad| {
                    let mut sprites = Vec::new();
                    for kind in [KIND_BASS, KIND_MID, KIND_TWEETER] {
                        for ring in [false, true] {
                            let pixels = paint_dot(colour(kind), ring);
                            let view = crate::hints::upload(&device, SPRITE, SPRITE, &pixels, format)
                                .map_err(|e| log!("speakers: dot texture failed: {e}"))?;
                            sprites.push(Texture { size: (SPRITE, SPRITE), view });
                        }
                    }
                    // The last: a small white one, the look's mark.
                    let pixels = paint_dot(0xffffff, false);
                    let view = crate::hints::upload(&device, SPRITE, SPRITE, &pixels, format)
                        .map_err(|e| log!("speakers: dot texture failed: {e}"))?;
                    sprites.push(Texture { size: (SPRITE, SPRITE), view });
                    Ok(Renderer { device: device.clone(), quad, format, dots: sprites, help: None, label: None })
                });
            *guard = Some(made);
        }
        let Some(Ok(r)) = guard.as_mut() else { return };
        let (sw, sh) = (desc.Width as f32, desc.Height as f32);
        let ndc = |l: f32, t: f32, w: f32, h: f32| {
            [l / sw * 2.0 - 1.0, 1.0 - t / sh * 2.0, (l + w) / sw * 2.0 - 1.0, 1.0 - (t + h) / sh * 2.0]
        };
        let Ok(context) = device.GetImmediateContext() else { return };
        let fov = fov_y();
        let language = crate::character::language();
        let pixel_per_metre = |z: f64| sh as f64 / (2.0 * z * (fov / 2.0).tan());

        // The dots, furthest first, so nearer ones cover them.
        let mut order: Vec<(usize, f32, f32, f64)> = dots
            .iter()
            .enumerate()
            .filter_map(|(i, d)| project(sub(at_of(d), view.eye), view.dir, sw, sh, fov).map(|(x, y, z)| (i, x, y, z)))
            .collect();
        order.sort_by(|a, b| b.3.total_cmp(&a.3));
        for &(i, x, y, z) in &order {
            let kind = match dots[i].kind {
                KIND_BASS => 0,
                KIND_MID => 1,
                _ => 2,
            };
            let ring = Some(i) == held || Some(i) == aimed;
            let sprite = &r.dots[kind * 2 + usize::from(ring)];
            // The sprite's disc is 0.6 of it: its size in the cab, at least big enough to see.
            let size = ((DOT_RADIUS * 2.0 / 0.6 * pixel_per_metre(z)) as f32).clamp(sh * 0.022, sh * 0.16);
            let _ = r.quad.draw(
                &r.device,
                &context,
                swapchain,
                &sprite.view,
                ndc(x - size / 2.0, y - size / 2.0, size, size),
            );
        }

        // A small ring in the middle: where the look is.
        let mark = sh * 0.018;
        let _ = r.quad.draw(
            &r.device,
            &context,
            swapchain,
            &r.dots[6].view,
            ndc(sw / 2.0 - mark / 2.0, sh / 2.0 - mark / 2.0, mark, mark),
        );

        // What the dot looked at or held is, under it.
        // (Picked with `Tab` out of sight, it's said under the look's mark.)
        let shown = held
            .or(aimed)
            .filter(|&i| i < dots.len())
            .map(|i| order.iter().find(|o| o.0 == i).map_or((i, sw / 2.0, sh / 2.0), |o| (i, o.1, o.2)));
        let card = match shown {
            Some((i, _, _)) => {
                label_card(Some(&dots[i]), held.map(|_| length(sub(at_of(&dots[i]), view.eye))), language)
            }
            None => label_card(None, None, language),
        };
        let (x, y) = shown.map_or((sw / 2.0, sh / 2.0), |(_, x, y)| (x, y));
        let key = (format!("{:?}", card.rows), desc.Height);
        if r.label.as_ref().is_none_or(|(k, _)| *k != key) {
            let em = (sh * 0.0155) as i32;
            r.label = crate::speaker_card::paint(&card, em.max(11)).and_then(|(w, h, px)| {
                crate::hints::upload(&device, w, h, &px, format).ok().map(|view| (key, Texture { size: (w, h), view }))
            });
        }
        if let Some((_, tex)) = &r.label {
            let (w, h) = (tex.size.0 as f32, tex.size.1 as f32);
            let left = (x - w / 2.0).clamp(4.0, (sw - w - 4.0).max(4.0));
            let top = (y + sh * 0.05).clamp(4.0, (sh - h - 4.0).max(4.0));
            let _ = r.quad.draw(&r.device, &context, swapchain, &tex.view, ndc(left, top, w, h));
        }

        // The help, at the top.
        let card = help_card(dots, language);
        let key = (format!("{:?}", card.rows), desc.Height);
        if r.help.as_ref().is_none_or(|(k, _)| *k != key) {
            let em = (sh * 0.0145) as i32;
            r.help = crate::speaker_card::paint(&card, em.max(11)).and_then(|(pw, ph, px)| {
                crate::hints::upload(&device, pw, ph, &px, format)
                    .ok()
                    .map(|view| (key, Texture { size: (pw, ph), view }))
            });
        }
        if let Some((_, tex)) = &r.help {
            let (pw, ph) = (tex.size.0 as f32, tex.size.1 as f32);
            let _ = r.quad.draw(&r.device, &context, swapchain, &tex.view, ndc((sw - pw) / 2.0, sh * 0.03, pw, ph));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AHEAD: [f64; 3] = [0.0, 0.0, -1.0];

    fn place(dots: &[SpeakerDot]) -> Place {
        let mut said = SpeakerDots { session: 5, ..Default::default() };
        said.set_list(dots);
        Place::new(&said)
    }

    fn dot(kind: u32, at: [f32; 3]) -> SpeakerDot {
        SpeakerDot { at, level: 0.0, kind }
    }

    #[test]
    fn a_new_dot_is_held_where_the_player_looks_and_put_down_with_a_click() {
        let mut p = place(&[]);
        let eye = [-0.6, 1.4, 0.4];
        p.step(Input { add: Some(KIND_TWEETER), ..Default::default() }, eye, AHEAD);
        assert_eq!(p.dots.len(), 1);
        assert_eq!(p.held, Some((0, NEW_AT)));
        let at = p.dots[0].at;
        assert!((f64::from(at[2]) - (0.4 - NEW_AT)).abs() < 1e-5 && (f64::from(at[0]) + 0.6).abs() < 1e-5);
        // Looking left, it follows.
        let left = look_dir(0.25, 0.0);
        p.step(Input::default(), eye, left);
        assert!(f64::from(p.dots[0].at[0]) < -0.6 - NEW_AT + 0.01);
        // The wheel up: further away.
        p.step(Input { wheel: NOTCH * 2, ..Default::default() }, eye, left);
        assert!(p.held.unwrap().1 > NEW_AT);
        // A click: down where it is.
        p.step(Input { take: true, ..Default::default() }, eye, left);
        assert_eq!(p.held, None);
        let put = p.dots[0].at;
        p.step(Input::default(), eye, AHEAD);
        assert_eq!(p.dots[0].at, put, "put down, it stays");
    }

    #[test]
    fn the_dot_looked_at_is_taken_turned_into_another_kind_louder_or_away() {
        let eye = [0.0, 1.0, 0.0];
        let mut p = place(&[dot(KIND_MID, [0.0, 1.0, -1.0]), dot(KIND_BASS, [1.0, 1.0, -1.0])]);
        p.step(Input::default(), eye, AHEAD);
        assert_eq!(p.aimed, Some(0));
        p.step(Input { next_kind: true, ..Default::default() }, eye, AHEAD);
        assert_eq!(p.dots[0].kind, KIND_TWEETER);
        p.step(Input { wheel: NOTCH * 3, ..Default::default() }, eye, AHEAD);
        assert_eq!(p.dots[0].level, 3.0);
        p.step(Input { wheel: -NOTCH * 40, ..Default::default() }, eye, AHEAD);
        assert_eq!(p.dots[0].level, -MOST_LEVEL);
        // Taken at its distance.
        p.step(Input { take: true, ..Default::default() }, eye, AHEAD);
        assert!((p.held.unwrap().1 - 1.0).abs() < 1e-6);
        // Away.
        p.step(Input { delete: true, ..Default::default() }, eye, AHEAD);
        assert_eq!(p.dots.len(), 1);
        assert_eq!(p.dots[0].kind, KIND_BASS);
        assert_eq!(p.held, None);
        // Nothing looked at: nothing happens.
        p.step(Input { delete: true, next_kind: true, ..Default::default() }, eye, look_dir(0.5, 0.0));
        assert_eq!(p.dots.len(), 1);
    }

    #[test]
    fn a_dot_the_look_cant_reach_is_picked_with_tab_taken_where_it_is_and_pushed() {
        let eye = [0.0, 1.0, 0.0];
        // Two bass dots high in the roof, well above any look: none looked at.
        let mut p = place(&[dot(KIND_BASS, [0.0, 2.2, -0.3]), dot(KIND_BASS, [0.6, 2.2, 0.3])]);
        p.step(Input::default(), eye, AHEAD);
        assert_eq!(p.aimed, None);
        // Tab: the first, then the second, then none.
        p.step(Input { pick: true, ..Default::default() }, eye, AHEAD);
        assert_eq!(p.aimed, Some(0));
        p.step(Input { pick: true, ..Default::default() }, eye, AHEAD);
        assert_eq!(p.aimed, Some(1));
        p.step(Input { pick: true, ..Default::default() }, eye, AHEAD);
        assert_eq!(p.aimed, None);
        p.step(Input { pick: true, ..Default::default() }, eye, AHEAD);
        assert_eq!(p.aimed, Some(0));
        // Taken, it stays where it was (not pulled to the look) and moves with the look.
        p.step(Input { take: true, ..Default::default() }, eye, AHEAD);
        assert!(p.held.is_some());
        assert!((p.dots[0].at[1] - 2.2).abs() < 1e-4 && (p.dots[0].at[2] + 0.3).abs() < 1e-4);
        p.step(Input::default(), eye, look_dir(0.0, -0.05));
        assert!(p.dots[0].at[1] < 2.2, "looking down, it comes down");
        // The arrows push it: up.
        let before = p.dots[0].at[1];
        p.step(Input { push: [0.0, 0.1, 0.0], ..Default::default() }, eye, look_dir(0.0, -0.05));
        assert!((p.dots[0].at[1] - (before + 0.1)).abs() < 1e-3);
        p.step(Input { take: true, ..Default::default() }, eye, look_dir(0.0, -0.05));
        // Not held, the one looked at near is pushed too; a dot within the wide cone is looked at.
        let mut q = place(&[dot(KIND_MID, [0.0, 1.2, -1.0])]);
        q.step(Input::default(), eye, AHEAD);
        assert_eq!(q.aimed, Some(0), "about 11° off the look still counts");
        q.step(Input { push: [-0.05, 0.0, 0.0], ..Default::default() }, eye, AHEAD);
        assert!((q.dots[0].at[0] + 0.05).abs() < 1e-5);
    }

    #[test]
    fn no_more_than_a_cab_takes() {
        let mut p = place(&[dot(KIND_MID, [0.0, 1.0, -1.0]); MOST_SPEAKERS]);
        p.step(Input { add: Some(KIND_BASS), ..Default::default() }, [0.0; 3], AHEAD);
        assert_eq!(p.dots.len(), MOST_SPEAKERS);
        assert_eq!(p.held, None);
    }

    #[test]
    fn the_app_is_told_each_change_a_dragged_dot_not_every_frame_and_done() {
        let t = Instant::now();
        let mut p = place(&[dot(KIND_MID, [0.0, 1.0, -1.0])]);
        let first = p.to_say(t).expect("told once at the start");
        assert_eq!((first.session, first.seq, first.count, first.done), (5, 1, 1, 0));
        assert!(p.to_say(t).is_none(), "nothing new");
        p.step(Input { add: Some(KIND_BASS), ..Default::default() }, [0.0, 1.0, 0.0], AHEAD);
        assert_eq!(p.to_say(t + Duration::from_millis(1)).unwrap().count, 2);
        p.step(Input::default(), [0.0, 1.1, 0.0], AHEAD);
        assert!(p.to_say(t + Duration::from_millis(5)).is_none(), "dragging: not so soon");
        assert!(p.to_say(t + SAY_EVERY * 2).is_some());
        p.step(Input { done: true, ..Default::default() }, [0.0, 1.1, 0.0], AHEAD);
        let last = p.to_say(t + SAY_EVERY * 2).unwrap();
        assert_eq!(last.done, 1);
    }

    #[test]
    fn a_point_ahead_is_the_screens_middle() {
        let (x, y, z) = project([0.0, 0.0, -2.0], AHEAD, 1920.0, 1080.0, 1.2).unwrap();
        assert!((x - 960.0).abs() < 0.5 && (y - 540.0).abs() < 0.5 && (z - 2.0).abs() < 1e-9);
        let (x, y, _) = project([0.3, 0.2, -2.0], AHEAD, 1920.0, 1080.0, 1.2).unwrap();
        assert!(x > 960.0 && y < 540.0);
        assert!(project([0.0, 0.0, 2.0], AHEAD, 1920.0, 1080.0, 1.2).is_none());
        assert_eq!(fov_of("uset g_fov \"65\"\r\n"), Some(65.0));
        assert_eq!(fov_of("uset g_fov 1000"), None);
    }

    #[test]
    fn the_sprites_are_premultiplied_round_and_coloured() {
        let px = paint_dot(colour(KIND_BASS), true);
        assert_eq!(px.len(), (SPRITE * SPRITE * 4) as usize);
        assert!(px.chunks_exact(4).all(|p| p[0] <= p[3] && p[1] <= p[3] && p[2] <= p[3]));
        assert_eq!(px[3], 0, "the corner is clear");
        let middle = &px[((SPRITE / 2 * SPRITE + SPRITE / 2) * 4) as usize..][..4];
        assert!(middle[0] > middle[2], "blue: more blue than red");
    }

    #[test]
    fn the_cards_say_the_kind_the_side_the_level_and_count_each_kind() {
        let texts = |card: &Card| -> Vec<String> {
            card.rows
                .iter()
                .flatten()
                .filter_map(|b| match b {
                    Bit::Text(t, _, _) | Bit::Key(t, _) => Some(t.clone()),
                    _ => None,
                })
                .collect()
        };
        let card = label_card(Some(&dot(KIND_MID, [-1.0, 1.0, 0.0])), None, "pt");
        assert_eq!(texts(&card), ["Médio", "Lado esquerdo · +0 dB", "Clique", "Pegar"]);
        let bass = SpeakerDot { level: -3.0, ..dot(KIND_BASS, [1.0, 1.0, 0.0]) };
        assert_eq!(texts(&label_card(Some(&bass), None, "pt"))[1], "Os dois lados · -3 dB");
        let held = label_card(Some(&dot(KIND_TWEETER, [1.0, 1.0, 0.0])), Some(0.8), "en");
        assert_eq!(texts(&held), ["Tweeter", "80 cm", "Click", "Drop", "Wheel", "Distance"]);
        assert!(texts(&label_card(None, None, "pt")).contains(&"Pôr uma caixa aqui".to_owned()));
        // The help counts each kind and ends with Enter in red.
        let dots = [dot(KIND_BASS, [0.0; 3]), dot(KIND_MID, [0.0; 3]), dot(KIND_MID, [0.0; 3])];
        let help = help_card(&dots, "pt");
        assert_eq!(help.rows.len(), 4);
        assert!(texts(&help).starts_with(&[
            "ALTO-FALANTES DA CABINE".to_owned(),
            "1".into(),
            "2".into(),
            "0".into(),
            "3/16".into()
        ]));
        assert!(help.rows[3].contains(&Bit::Key("Enter".into(), true)));
    }
}
