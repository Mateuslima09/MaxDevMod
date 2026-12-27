//! The PX radio in the cab (owner 2026-12-22): MAXDEV MOD's own, put anywhere with the phone's Rádio PX app or the
//! mouse. Its display, buttons and knobs work (channel, mode, volume, squelch, twelve roger beeps, brightness, mute,
//! scan); a key held brings the microphone to the mouth, its coiled cord swinging, and let go sends the beep. The
//! voice over it goes between the players in the app (`host::mp`), told by `westplay_shared::radio::link`.
//!
//! - [`state`]: what's set, the file it's kept in, the app's presses; the sounds are `westplay_shared::radio`'s.
//! - [`cord`]: the cord's physics; [`lcd`]: the display's picture; [`model`], [`draw`]: how it's drawn.

mod cord;
mod arrive;
mod draw;
mod echo;
mod lcd;
mod math;
mod model;
mod state;

use std::ffi::c_void;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, Ordering};
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

use windows::Win32::Graphics::Direct3D11::ID3D11Device;
use windows::Win32::Graphics::Dxgi::IDXGISwapChain;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, MAPVK_VK_TO_VSC_EX, MapVirtualKeyW};
use windows::core::Interface;

use westplay_shared::radio::beeps;
use westplay_shared::radio::link::{Link, Radio};

pub use beeps::{BEEPS, made as beep_samples, static_noise};

use cord::{Cord, End};
use math::*;
use model::MODEL;
use state::{Control, Kept};

use crate::dirt_render::invert_m4;
use crate::log;

/// Switched on (never in TruckersMP).
static ON: AtomicBool = AtomicBool::new(false);
/// In sight from the cab, taking its keys; the mouse on its buttons; its place not to be moved; shown in the hints.
static HERE: AtomicBool = AtomicBool::new(false);
static USING: AtomicBool = AtomicBool::new(false);
static LOCKED: AtomicBool = AtomicBool::new(false);
static HUD: AtomicBool = AtomicBool::new(true);
/// The microphone comes with the game's own talk key: the game gets it too.
static GAME_RADIO: AtomicBool = AtomicBool::new(false);
/// Held this long before the microphone comes with it: an "x" typed in the game's chat is quicker.
const GAME_HOLD: Duration = Duration::from_millis(200);
/// How often the game's controls are looked at for that key.
const GAME_KEY_EVERY: Duration = Duration::from_secs(5);
/// The mouse let go where it's dragged this much (pixels at 1080 lines) isn't a drag yet.
const DRAG_FROM: f32 = 6.0;
/// How much the wheel brings the picture nearer, a notch, and the most.
const ZOOM_STEP: f32 = 1.2;
const ZOOM_MOST: f32 = 4.0;
static KEY_TALK: AtomicU32 = AtomicU32::new(0x2D);
static KEY_USE: AtomicU32 = AtomicU32::new(0x24);
/// The mouse since the last frame, while it's the radio's (`input`).
static MOUSE_X: AtomicI32 = AtomicI32::new(0);
static MOUSE_Y: AtomicI32 = AtomicI32::new(0);
static WHEEL: AtomicI32 = AtomicI32::new(0);
static BUTTONS: AtomicU32 = AtomicU32::new(0);

/// A wheel's notch (DirectInput's).
const NOTCH: i32 = 120;
/// The microphone's way to the mouth, and a scan's step.
const TO_MOUTH: f32 = 0.38;
const SCAN_STEP: Duration = Duration::from_millis(280);
/// Out of sight this long (a frame without the cab found) before the mouse is given back.
const LOST: Duration = Duration::from_millis(400);

pub fn is_on() -> bool {
    ON.load(Ordering::Relaxed)
}

/// The keys for the hints: to talk, to use the buttons, whether they're being used, and whether it can be moved.
pub fn hints() -> Option<(u32, u32, bool, bool)> {
    (HERE.load(Ordering::Relaxed) && HUD.load(Ordering::Relaxed)).then(|| {
        (
            KEY_TALK.load(Ordering::Relaxed),
            KEY_USE.load(Ordering::Relaxed),
            USING.load(Ordering::Relaxed),
            !LOCKED.load(Ordering::Relaxed),
        )
    })
}

/// Whether the game is kept from `key` (a virtual key) now: the radio's own.
pub fn takes(key: u32) -> bool {
    HERE.load(Ordering::Relaxed) && key > 6 && is_own(key)
}

fn is_own(key: u32) -> bool {
    if key == KEY_TALK.load(Ordering::Relaxed) {
        return !GAME_RADIO.load(Ordering::Relaxed);
    }
    key == KEY_USE.load(Ordering::Relaxed)
}

/// The same for a key the game reads through DirectInput (its scan code).
pub fn takes_scancode(scancode: u32) -> bool {
    HERE.load(Ordering::Relaxed)
        && [&KEY_TALK, &KEY_USE].iter().any(|key| {
            let key = key.load(Ordering::Relaxed);
            key > 6 && is_own(key) && scancode_of(key) == scancode
        })
}

/// DirectInput's code of a key: the scan code, its high bit set on the extended ones.
fn scancode_of(key: u32) -> u32 {
    // SAFETY: a plain query.
    let code = unsafe { MapVirtualKeyW(key, MAPVK_VK_TO_VSC_EX) };
    let extended = code & 0xff00 != 0 || (0x21..=0x28).contains(&key) || matches!(key, 0x2D | 0x2E);
    (code & 0x7f) | if extended { 0x80 } else { 0 }
}

pub fn takes_mouse() -> bool {
    USING.load(Ordering::Acquire)
}

pub fn mouse_moved(dx: i32, dy: i32) {
    MOUSE_X.fetch_add(dx, Ordering::Relaxed);
    MOUSE_Y.fetch_add(dy, Ordering::Relaxed);
}

pub fn button(index: usize, down: bool) {
    if down {
        BUTTONS.fetch_or(1 << index, Ordering::AcqRel);
    } else {
        BUTTONS.fetch_and(!(1 << index), Ordering::AcqRel);
    }
}

pub fn wheel(by: i32) {
    WHEEL.fetch_add(by, Ordering::Relaxed);
}

struct Live {
    kept: Kept,
    truck: String,
    loaded: bool,
    /// The app's last press done, and when its file was last looked at.
    seen: u64,
    polled: Option<Instant>,
    /// What the file says now; when a change of the settings is to be written.
    written: String,
    write_at: Option<Instant>,
    /// The key being chosen in the app, and since when (the press that asked is let go first).
    listening: u8,
    listen_from: Instant,
    choice: crate::key_choice::Choice,
    /// The players' voices the app has played so far, and when the last came.
    voices: u32,
    voice_at: Option<Instant>,
    last: Instant,
    cab_seen: Option<Instant>,
    /// The microphone's way to the mouth (0 at rest); talking; sending (the beep too, until then).
    mouth: f32,
    talking: bool,
    /// Since when the talk key is held.
    held_since: Option<Instant>,
    /// The game's controls as last read, and when.
    controls: Option<(PathBuf, std::time::SystemTime)>,
    controls_at: Option<Instant>,
    sending_until: Option<Instant>,
    was_use: bool,
    was_buttons: u32,
    wheel_left: i32,
    cursor: [f32; 2],
    /// The picture magnified while its buttons are used: how much now, how much asked (kept for the next time), and
    /// the point of the game's picture it's about (-1..1).
    zoom: f32,
    zoom_want: f32,
    focus: [f32; 2],
    /// Dragged with the left button: from where it was pressed (none: pressed on a button), and once it's a drag.
    pressed_at: Option<[f32; 2]>,
    dragging: bool,
    /// What the cab has under the mouse: the eyes and the way to it go with each reading.
    under: crate::cab_depth::Reader<(V3, V3)>,
    /// Waiting for the cab to be drawn, and where that's read.
    arrive: arrive::Arrive,
    interior: crate::cab_depth::Reader<()>,
    panel: Option<V3>,
    /// How far in each control is pressed (0..1), and each knob's angle (radians).
    pressed: [f32; 11],
    knobs: [f32; 3],
    /// The channel's knob goes round and round: how many steps so far.
    channel_turns: f32,
    said_knob: Option<(&'static str, u8, Instant)>,
    scan_at: Instant,
    meter: (u8, Instant, u32),
    hiss: f32,
    cord: Cord,
    /// The truck's speed and heading last frame, and its push on the cord, smoothed.
    speed: f32,
    heading: f32,
    push: V3,
    drawing: Option<Result<draw::Drawing, Instant>>,
}

static LIVE: LazyLock<Mutex<Live>> = LazyLock::new(|| {
    let now = Instant::now();
    Mutex::new(Live {
        kept: Kept::default(),
        truck: String::new(),
        loaded: false,
        seen: 0,
        polled: None,
        written: String::new(),
        write_at: None,
        listening: 0,
        listen_from: now,
        choice: Default::default(),
        voices: 0,
        voice_at: None,
        last: now,
        cab_seen: None,
        mouth: 0.0,
        talking: false,
        held_since: None,
        controls: None,
        controls_at: None,
        sending_until: None,
        was_use: true,
        was_buttons: 0,
        wheel_left: 0,
        cursor: [0.0; 2],
        zoom: 1.0,
        zoom_want: 1.0,
        focus: [0.0; 2],
        pressed_at: None,
        dragging: false,
        under: crate::cab_depth::Reader { texel: None, asked: None },
        arrive: arrive::Arrive::new(),
        interior: crate::cab_depth::Reader { texel: None, asked: None },
        panel: None,
        pressed: [0.0; 11],
        knobs: [0.0; 3],
        channel_turns: 0.0,
        said_knob: None,
        scan_at: now,
        meter: (1, now, 0x1234_5677),
        hiss: 0.0,
        cord: Cord::default(),
        speed: 0.0,
        heading: 0.0,
        push: [0.0; 3],
        drawing: None,
    })
});

fn kept_file() -> PathBuf {
    log::game_dir().join("radio-px.txt")
}

fn app_file() -> PathBuf {
    log::game_dir().join("radio-px-app.txt")
}

fn key_down(key: u32) -> bool {
    // SAFETY: a plain query.
    key != 0 && unsafe { GetAsyncKeyState(key as i32) as u16 & 0x8000 != 0 }
}

/// The radio's space (its front's middle, facing +z) in the cab's.
fn radio_place(p: state::Pose) -> M4 {
    placed([p[0], p[1], p[2]], p[3].to_radians(), -p[4].to_radians(), -p[5].to_radians(), p[6] / 100.0)
}

/// The microphone at rest, in the radio's space: on top, or hung on its right or left.
fn rest_place(rest: u8) -> M4 {
    let quarter = std::f32::consts::FRAC_PI_2;
    match rest {
        1 => placed([0.1085, 0.004, -0.045], quarter, 0.0, 0.0, 1.0),
        2 => placed([-0.1085, 0.004, -0.045], -quarter, 0.0, 0.0, 1.0),
        _ => MODEL.on_top,
    }
}

/// The microphone at the mouth, from the eyes.
fn mouth_place(size: f32) -> M4 {
    placed([0.05, -0.105, -0.26], -0.12, -0.45, 0.10, size)
}

/// Where the microphone is, `way` of the way from its rest to the mouth.
fn mic_place(rest: &M4, mouth: &M4, way: f32) -> M4 {
    let t = way * way * (3.0 - 2.0 * way);
    let mut at = between(rest, mouth, t);
    at[1][3] += (t * std::f32::consts::PI).sin() * 0.035;
    at
}

/// The cord's ends: the plug on the radio's front, and the microphone's foot.
fn cord_ends(radio: &M4, mic: &M4) -> (End, End) {
    (
        End { at: point(radio, [-0.0725, -0.0135, 0.026]), out: direction(radio, [0.0, 0.0, 1.0]) },
        End { at: point(mic, [0.0, -0.0495, 0.0]), out: direction(mic, [0.0, -1.0, 0.0]) },
    )
}

/// With the microphone lying on top, the cord goes round the radio's left side, clear of the display.
fn over_edge(radio: &M4, rest: u8, mouth: f32) -> Option<V3> {
    (rest == 0 && mouth < 0.02).then(|| point(radio, [-0.104, 0.040, -0.040]))
}

/// Every part's place in the cab: the keys as far in as they're pressed, the knobs turned.
fn parts(radio: &M4, mic: &M4, pressed: &[f32; 11], knobs: &[f32; 3], hover: Option<Control>, talk: f32) -> Vec<(M4, bool, bool)> {
    MODEL
        .parts
        .iter()
        .map(|part| {
            let name = part.name.as_str();
            if name == "mic" || name == "ptt" {
                let push = if name == "ptt" { [-0.0016 * talk, 0.0, 0.0] } else { [0.0; 3] };
                return (times(mic, &moved(push)), false, false);
            }
            let Some(index) = state::CONTROLS.iter().position(|c| c.1 == name) else { return (*radio, false, false) };
            let control = state::CONTROLS[index].0;
            let turn = match control {
                Control::Channel => spun(part.middle, knobs[0]),
                Control::Volume => spun(part.middle, knobs[1]),
                Control::Squelch => spun(part.middle, knobs[2]),
                _ => moved([0.0, 0.0, -0.0016 * pressed[index]]),
            };
            (times(radio, &turn), hover == Some(control), !control.is_knob())
        })
        .collect()
}

/// Where a point of the cab is in the picture (-1..1 each way), if it's in front of the eyes.
fn seen_at(projection: &M4, modelview: &M4, p: V3) -> Option<[f32; 2]> {
    let v = point(modelview, p);
    let c = [0, 1, 3].map(|r| dot([projection[r][0], projection[r][1], projection[r][2]], v) + projection[r][3]);
    (c[2] > 0.05).then(|| [c[0] / c[2], c[1] / c[2]])
}

/// The point of the picture a magnified one is about: no further than keeps its edges outside.
fn about(focus: [f32; 2], zoom: f32) -> [f32; 2] {
    focus.map(|f| f.clamp(1.0 / zoom - 1.0, 1.0 - 1.0 / zoom))
}

/// The lens magnified `zoom` times about `at`.
fn magnified(projection: &M4, zoom: f32, at: [f32; 2]) -> M4 {
    let mut p = *projection;
    for r in 0..2 {
        for k in 0..4 {
            p[r][k] = zoom * (projection[r][k] - at[r] * projection[3][k]);
        }
    }
    p
}

/// A pixel of the magnified picture in the game's own: times the first, plus the next two.
fn own_pixel(size: [f32; 2], zoom: f32, at: [f32; 2]) -> [f32; 3] {
    let z = 1.0 / zoom;
    [z, size[0] * 0.5 * (1.0 + at[0] - z), size[1] * 0.5 * (1.0 - at[1] - z)]
}

/// Where the radio goes on what the mouse points at (`panel`): its foot there, its front just out of it.
fn put_on(panel: V3, radio: &M4, eye: V3) -> V3 {
    let size = len(axis(radio, 0));
    add(add(panel, scale(direction(radio, [0.0, 1.0, 0.0]), 0.040 * size)), scale(unit(sub(eye, panel)), 0.012))
}

/// What the mouse points at on the radio's front: its ray from the eyes met with the front, the knobs' own faces
/// (they stand out) first.
fn under_cursor(cursor: [f32; 2], size: [f32; 2], projection: &M4, from_view: &M4, inverse: &M4) -> Option<Control> {
    let ndc = [cursor[0] / size[0] * 2.0 - 1.0, 1.0 - cursor[1] / size[1] * 2.0];
    let ray = [(ndc[0] + projection[0][2]) / projection[0][0], (ndc[1] + projection[1][2]) / projection[1][1], -1.0];
    let eye = point(inverse, point(from_view, [0.0; 3]));
    let far = point(inverse, point(from_view, ray));
    let way = sub(far, eye);
    [(0.018, true), (0.009, false)].into_iter().find_map(|(front, knobs)| {
        let t = (front - eye[2]) / way[2];
        if !(t > 0.0) || eye[2] < front {
            return None;
        }
        let at = add(eye, scale(way, t));
        state::control_at([at[0] * 100.0, at[1] * 100.0], knobs)
    })
}

impl Live {
    /// The files: the settings read once, the app's presses taken, what changed written.
    fn poll(&mut self, now: Instant) {
        if self.polled.is_some_and(|at| now.saturating_duration_since(at) < Duration::from_millis(120)) {
            return;
        }
        self.polled = Some(now);
        if !self.loaded {
            self.loaded = true;
            self.kept = std::fs::read_to_string(kept_file()).map(|t| Kept::read(&t)).unwrap_or_default();
            // What was pressed before the game started isn't done again.
            self.seen = std::fs::read_to_string(app_file()).map(|t| state::new_presses(&t, 0).1).unwrap_or(0);
            log!("radio px: {} ({} trucks kept)", if self.kept.on { "on" } else { "off" }, self.kept.by_truck.len());
        }
        let truck = crate::bridge::get().and_then(|b| b.plugin.truck.read()).map(|t| t.id.as_str().to_string()).unwrap_or_default();
        if !truck.is_empty() && truck != self.truck {
            // Another truck it was never placed in: off, as the floating screen (its place differs in each).
            if !self.truck.is_empty() && !self.kept.by_truck.contains_key(&truck) && self.kept.on {
                self.kept.on = false;
                log!("radio px: switched off (another truck: {truck})");
            }
            self.truck = truck;
        }
        if let Ok(text) = std::fs::read_to_string(app_file()) {
            let (presses, seen) = state::new_presses(&text, self.seen);
            self.seen = seen;
            for (action, value) in presses {
                let asked = state::apply(&mut self.kept, &self.truck, &action, value);
                if asked.hear {
                    self.beep(1.0);
                }
                if let Some(which) = asked.listen {
                    self.listening = which;
                    self.listen_from = now + Duration::from_millis(350);
                    self.choice = crate::key_choice::Choice::asked(key_down);
                }
                if action == "radio_jogo" {
                    echo::cancel();
                }
                if action == "volume" || action == "squelch" {
                    self.say_knob(if action == "volume" { Control::Volume } else { Control::Squelch }, now);
                }
            }
        }
        if self.kept.on
            && self.kept.game_radio
            && self.controls_at.is_none_or(|at| now.saturating_duration_since(at) > GAME_KEY_EVERY)
        {
            self.controls_at = Some(now);
            if let Some(key) = crate::character::changed_game_key("mpptt", &mut self.controls) {
                self.kept.key_game = key.unwrap_or(0) as i32;
                log!("radio px: the game's talk key: {key:#x?}");
            }
        }
        // Written once it has stayed the same a moment (a knob being turned, the radio being dragged).
        let text = self.kept.write(&self.truck, self.listening);
        if text == self.written {
            self.write_at = None;
        } else if now >= *self.write_at.get_or_insert(now + self.keep_after()) {
            let temp = kept_file().with_extension("tmp");
            if let Err(e) = std::fs::write(&temp, &text).and_then(|()| std::fs::rename(&temp, kept_file())) {
                log!("radio px: not kept, tried again later: {e}");
                self.write_at = Some(now + Duration::from_secs(3));
            } else {
                self.written = text;
                self.write_at = None;
            }
        }
        ON.store(self.kept.on && !crate::truckersmp::loaded(), Ordering::Relaxed);
        LOCKED.store(self.kept.locked, Ordering::Relaxed);
        HUD.store(self.kept.hud, Ordering::Relaxed);
        GAME_RADIO.store(self.kept.game_radio, Ordering::Relaxed);
        KEY_TALK.store(self.kept.talk_key(), Ordering::Relaxed);
        KEY_USE.store(self.kept.key_use as u32, Ordering::Relaxed);
    }

    /// How long a change waits to be written: longer while it goes on changing.
    fn keep_after(&self) -> Duration {
        Duration::from_millis(if self.kept.radio.scan { 2_000 } else if takes_mouse() { 500 } else { 200 })
    }

    /// The key being chosen in the app: the first one pressed.
    fn listen(&mut self, now: Instant) {
        if self.listening == 0 || now < self.listen_from || !crate::d3d::game_has_keys() {
            return;
        }
        if key_down(0x1B) || now > self.listen_from + Duration::from_secs(12) {
            self.listening = 0;
            return;
        }
        // Not the mouse's left and right buttons: they press the app's own.
        let Some(key) = self.choice.pressed(0x03, key_down) else {
            return;
        };
        let (own, other) = if self.listening == 1 {
            (&mut self.kept.key_talk, &mut self.kept.key_use)
        } else {
            (&mut self.kept.key_use, &mut self.kept.key_talk)
        };
        // The other's key: they change places, never the same for both.
        if *other == key as i32 {
            *other = *own;
        }
        *own = key as i32;
        self.listening = 0;
        self.was_use = true;
        crate::character::radio_click(0.4);
        log!("radio px: key chosen: {key:#x}");
    }

    /// The radio told to the app, and whether a player's voice is being heard on it.
    fn tell_app(&mut self, now: Instant) {
        let Some(link) = Link::get() else { return };
        let on = is_on() && crate::float_screen::powered() && !crate::character::walking();
        let radio = self.kept.radio;
        link.tell(Radio {
            on,
            talking: on && self.talking && !self.kept.game_radio,
            game: on && self.talking && self.kept.game_radio,
            channel: radio.channel,
            mode: radio.mode,
            beep: radio.beep,
            volume: if radio.mute { 0 } else { radio.volume },
            hiss: radio.hiss,
        });
        let voices = link.heard();
        if voices != self.voices {
            self.voices = voices;
            self.voice_at = Some(now);
        }
    }

    fn voice_heard(&self, now: Instant) -> bool {
        self.voice_at.is_some_and(|at| now.saturating_duration_since(at) < Duration::from_millis(300))
    }

    fn beep(&self, least: f32) -> f32 {
        let Some(index) = usize::from(self.kept.radio.beep).checked_sub(1) else { return 0.0 };
        let loud = (f32::from(self.kept.radio.volume) / 10.0).max(least * 0.4);
        if loud > 0.0 {
            crate::character::radio_beep(index, loud);
        }
        beeps::lasts(index)
    }

    fn say_knob(&mut self, control: Control, now: Instant) {
        self.said_knob = match control {
            Control::Volume => Some(("VOL", self.kept.radio.volume, now)),
            Control::Squelch => Some(("SQL", self.kept.radio.squelch, now)),
            _ => self.said_knob,
        };
    }

    fn turn(&mut self, control: Control, by: i32, now: Instant) {
        self.kept.radio.turn(control, by);
        if control == Control::Channel {
            self.channel_turns += by as f32;
        }
        self.say_knob(control, now);
        crate::character::radio_click(0.16);
    }

    /// The radio dragged with the left button: onto whatever the cab has under the mouse, so it stands on the panel
    /// instead of floating before it (floating, it seems to move as the game leans the driver's head: owner
    /// 2026-12-22). Over the glass it moves as with the right button. Returns whether it's being dragged.
    fn drag_onto(&mut self, dt: f32, size: [f32; 2], held: bool, across: V3, view: (&M4, &M4)) -> bool {
        let (modelview, from_view) = view;
        let Some(from) = self.pressed_at.filter(|_| held) else {
            self.pressed_at = None;
            self.dragging = false;
            self.panel = None;
            self.under.forget();
            return false;
        };
        let far = (self.cursor[0] - from[0]).hypot(self.cursor[1] - from[1]);
        self.dragging |= far > DRAG_FROM * size[1] / 1080.0;
        if !self.dragging || self.kept.locked {
            return true;
        }
        let mut p = self.kept.pose(&self.truck);
        let now = [p[0], p[1], p[2]];
        let to = match self.panel {
            Some(panel) => lerp(now, put_on(panel, &radio_place(p), axis(from_view, 3)), (dt * 18.0).min(1.0)),
            None if across == [0.0; 3] => return true,
            None => point(from_view, add(point(modelview, now), across)),
        };
        p[..3].copy_from_slice(&to);
        self.kept.by_truck.insert(self.truck.clone(), state::kept_within(p));
        true
    }

    /// The mouse on the radio: its buttons pressed, its knobs turned; the radio dragged onto the panel with the left
    /// button beside them, or freely with the right one; the wheel elsewhere brings the picture nearer.
    fn use_mouse(&mut self, now: Instant, dt: f32, size: [f32; 2], hover: Option<Control>, moved_by: [f32; 2], view: (&M4, &M4, &M4)) {
        let (projection, modelview, from_view) = view;
        let buttons = BUTTONS.load(Ordering::Acquire);
        let clicked = buttons & 1 != 0 && self.was_buttons & 1 == 0;
        self.was_buttons = buttons;
        self.wheel_left += WHEEL.swap(0, Ordering::Relaxed);
        let notches = self.wheel_left / NOTCH;
        self.wheel_left -= notches * NOTCH;
        let mut p = self.kept.pose(&self.truck);
        let seen = point(modelview, [p[0], p[1], p[2]]);
        let away = (-seen[2]).max(0.15);
        let across = [
            moved_by[0] * 2.0 / size[0] / projection[0][0] * away,
            -moved_by[1] * 2.0 / size[1] / projection[1][1] * away,
            0.0,
        ];
        if clicked && hover.is_none() {
            self.pressed_at = Some(self.cursor);
        }
        if self.drag_onto(dt, size, buttons & 3 == 1, across, (modelview, from_view)) {
            return;
        }
        if buttons & 2 != 0 {
            if self.kept.locked {
                return;
            }
            // The wheel: along the look, nearer and further.
            let nearer = scale(unit(seen), notches as f32 * 0.015);
            let to = point(from_view, add(add(seen, across), nearer));
            if across != [0.0; 3] || notches != 0 {
                p[..3].copy_from_slice(&to);
                self.kept.by_truck.insert(self.truck.clone(), state::kept_within(p));
            }
            return;
        }
        let powered = crate::float_screen::powered();
        let turns = hover.filter(|c| c.is_knob() || matches!(c, Control::Up | Control::Down));
        if notches != 0 && turns.is_none() {
            self.zoom_want = (self.zoom_want * ZOOM_STEP.powi(notches)).clamp(1.0, ZOOM_MOST);
        }
        let Some(control) = hover else { return };
        if notches != 0 && powered {
            self.turn_or_step(control, notches, now);
        }
        if clicked {
            crate::character::radio_click(0.30);
            if let Some(index) = state::CONTROLS.iter().position(|c| c.0 == control) {
                self.pressed[index] = 1.6;
            }
            if !powered {
                return;
            }
            if control.is_knob() {
                self.turn(control, 1, now);
            } else {
                self.kept.radio.press(control);
                if control == Control::Beep {
                    self.beep(0.0);
                }
            }
        }
    }

    fn turn_or_step(&mut self, control: Control, by: i32, now: Instant) {
        match control {
            Control::Up | Control::Down => self.turn(Control::Channel, by, now),
            _ if control.is_knob() => self.turn(control, by, now),
            _ => {}
        }
    }

    /// The truck's push on what hangs in the cab (m/s², the cab's axes), smoothed.
    fn push_of(&mut self, dt: f32) -> V3 {
        let truck = crate::telemetry::truck();
        let mut turned = truck.heading - self.heading;
        turned -= turned.round();
        let ahead = (truck.speed - self.speed) / dt;
        let left = turned * std::f32::consts::TAU * truck.speed / dt;
        (self.speed, self.heading) = (truck.speed, truck.heading);
        // Pushed the other way: back as it speeds up, right as it turns left.
        let now = [left.clamp(-7.0, 7.0), 0.0, ahead.clamp(-7.0, 7.0)];
        self.push = lerp(self.push, now, (dt * 6.0).min(1.0));
        self.push
    }

    fn quiet(&mut self) {
        echo::cancel();
        HERE.store(false, Ordering::Relaxed);
        self.talking = false;
        self.sending_until = None;
        self.leave_mouse();
        self.set_hiss(0.0);
    }

    fn leave_mouse(&mut self) {
        USING.store(false, Ordering::Release);
        BUTTONS.store(0, Ordering::Release);
        self.was_buttons = 0;
        self.pressed_at = None;
        self.dragging = false;
        self.panel = None;
        self.under.forget();
    }

    /// The picture brought nearer while the radio's buttons are used, and back after: about the radio, still while
    /// it's dragged. What was under the mouse stays under it.
    fn step_zoom(&mut self, dt: f32, size: [f32; 2], radio: Option<[f32; 2]>) {
        let was = (self.zoom, about(self.focus, self.zoom));
        let want = if takes_mouse() && radio.is_some() { self.zoom_want } else { 1.0 };
        self.zoom += (want - self.zoom) * (dt * 10.0).min(1.0);
        if (self.zoom - want).abs() < 0.002 {
            self.zoom = want;
        }
        if let Some(radio) = radio.filter(|_| BUTTONS.load(Ordering::Acquire) & 3 == 0 || !takes_mouse()) {
            let way = if was.0 <= 1.001 { 1.0 } else { (dt * 8.0).min(1.0) };
            for k in 0..2 {
                self.focus[k] += (radio[k] - self.focus[k]) * way;
            }
        }
        let at = about(self.focus, self.zoom);
        for (k, up) in [(0, 1.0), (1, -1.0)] {
            let own = (self.cursor[k] / size[k] * 2.0 - 1.0) * up / was.0 + was.1[k];
            self.cursor[k] = (((own - at[k]) * self.zoom * up) * 0.5 + 0.5) * size[k];
        }
    }

    fn set_hiss(&mut self, loud: f32) {
        if (loud - self.hiss).abs() > 0.001 {
            self.hiss = loud;
            crate::character::radio_static(loud);
        }
    }
}

/// Once a frame, over the game's picture, after the floating screen.
///
/// # Safety
/// On the game's render thread, with its live swap chain.
pub unsafe fn on_present(swapchain: *mut c_void) {
    let mut live = LIVE.lock().unwrap_or_else(|e| e.into_inner());
    let live = &mut *live;
    let now = Instant::now();
    let dt = now.saturating_duration_since(live.last).as_secs_f32().clamp(0.0005, 0.1);
    live.last = now;
    live.poll(now);
    live.tell_app(now);
    live.listen(now);
    let away = crate::telemetry::paused() || crate::character::walking();
    let cab = if away || !is_on() { None } else { crate::float_screen::cab_this_frame() };
    if crate::telemetry::paused() {
        live.arrive.again();
        live.interior.forget();
    }
    let Some((modelview, projection)) = cab else {
        if away || !is_on() || live.cab_seen.is_none_or(|at| now.saturating_duration_since(at) > LOST) {
            live.quiet();
        }
        return;
    };
    live.cab_seen = Some(now);
    let Some(from_view) = invert_m4(&modelview) else { return };
    // SAFETY: the game's live swap chain (the caller's contract).
    let Some(swapchain) = (unsafe { IDXGISwapChain::from_raw_borrowed(&swapchain) }) else { return };
    // SAFETY: as above.
    let Ok(desc) = (unsafe { swapchain.GetDesc() }) else { return };
    let size = [desc.BufferDesc.Width.max(1) as f32, desc.BufferDesc.Height.max(1) as f32];

    if live.arrive.waiting() {
        let pixel = live.arrive.look(size);
        // SAFETY: on the game's render thread (the caller's contract).
        let answer = unsafe { live.interior.step(pixel, size, &projection, ()) };
        let Some(waited) = live.arrive.frame(now, crate::game_menu::draws(), answer.map(|(away, ())| away.is_some()))
        else {
            return;
        };
        log!("radio px: shown {} ms after the cab's place", waited.as_millis());
    }
    HERE.store(true, Ordering::Relaxed);

    let keys = live.listening == 0
        && crate::d3d::game_has_keys()
        && !crate::typing::typing()
        && !crate::input::interaction_active();
    let powered = crate::float_screen::powered();
    let mut radio = radio_place(live.kept.pose(&live.truck));
    let Some(mut inverse) = invert_m4(&radio) else { return };

    // The mouse on its buttons, switched by its key.
    let use_now = keys && live.kept.key_use as u32 != live.kept.talk_key() && key_down(live.kept.key_use as u32);
    if use_now && !live.was_use {
        if takes_mouse() {
            live.leave_mouse();
        } else {
            // It starts on the radio's front, if that's in sight.
            let ndc = seen_at(&projection, &modelview, axis(&radio, 3)).unwrap_or_default();
            live.zoom = 1.0;
            live.cursor = [
                (ndc[0].clamp(-0.95, 0.95) * 0.5 + 0.5) * size[0],
                (0.5 - ndc[1].clamp(-0.95, 0.95) * 0.5) * size[1],
            ];
            (MOUSE_X.store(0, Ordering::Relaxed), MOUSE_Y.store(0, Ordering::Relaxed));
            WHEEL.store(0, Ordering::Relaxed);
            USING.store(true, Ordering::Release);
        }
    }
    live.was_use = use_now;
    // The phone opened, something typed, another window: the mouse is theirs.
    if takes_mouse() && !keys {
        live.leave_mouse();
    }
    live.step_zoom(dt, size, seen_at(&projection, &modelview, axis(&radio, 3)));
    let about = about(live.focus, live.zoom);
    let own = own_pixel(size, live.zoom, about);
    let lens = projection;
    let projection = magnified(&lens, live.zoom, about);
    let mut hover = None;
    if takes_mouse() {
        let speed = size[1] / 1080.0;
        let by = [MOUSE_X.swap(0, Ordering::Relaxed) as f32 * speed, MOUSE_Y.swap(0, Ordering::Relaxed) as f32 * speed];
        for k in 0..2 {
            live.cursor[k] = (live.cursor[k] + by[k]).clamp(0.0, size[k] - 1.0);
        }
        hover = under_cursor(live.cursor, size, &projection, &from_view, &inverse);
        if live.dragging {
            let ndc = [live.cursor[0] / size[0] * 2.0 - 1.0, 1.0 - live.cursor[1] / size[1] * 2.0];
            let ray = [(ndc[0] + projection[0][2]) / projection[0][0], (ndc[1] + projection[1][2]) / projection[1][1], -1.0];
            let eye = axis(&from_view, 3);
            let way = sub(point(&from_view, ray), eye);
            let pixel = [live.cursor[0] * own[0] + own[1], live.cursor[1] * own[0] + own[2]];
            // SAFETY: on the game's render thread (the caller's contract).
            if let Some((away, (eye, way))) = unsafe { live.under.step(pixel, size, &lens, (eye, way)) } {
                live.panel = away.map(|away| add(eye, scale(way, away)));
            }
        }
        live.use_mouse(now, dt, size, hover, by, (&projection, &modelview, &from_view));
        radio = radio_place(live.kept.pose(&live.truck));
        if let Some(moved) = invert_m4(&radio) {
            inverse = moved;
        }
    }

    // The microphone: to the mouth while the key's held, back once let go, the beep sent.
    let game = live.kept.game_radio;
    let held = keys && key_down(live.kept.talk_key());
    live.held_since = if held { live.held_since.or(Some(now)) } else { None };
    let talk = live.held_since.is_some_and(|since| !game || now.saturating_duration_since(since) >= GAME_HOLD);
    if talk != live.talking {
        live.talking = talk;
        crate::character::radio_click(if talk { 0.45 } else { 0.35 });
        if talk {
            live.sending_until = None;
            live.kept.radio.scan = false;
            if powered && !game {
                echo::start();
            }
        } else if !game && echo::release(
            live.kept.radio.beep,
            live.kept.radio.mode,
            if live.kept.radio.mute { 0 } else { live.kept.radio.volume },
            live.kept.radio.hiss,
        ) {
            // The test: the beep comes back with the voice.
        } else if powered && (game || !live.voice_heard(now)) {
            live.sending_until = Some(now + Duration::from_secs_f32(live.beep(0.0)));
        }
    }
    // Someone else speaking on the channel: the press waits for them (the app's `mp::Air`), nothing lit.
    let sending = powered && (game || !live.voice_heard(now)) && (live.talking || live.sending_until.is_some_and(|until| now < until));
    let way = dt / TO_MOUTH;
    live.mouth = (live.mouth + if live.talking { way } else { -way }).clamp(0.0, 1.0);
    if live.kept.radio.scan && powered && now.saturating_duration_since(live.scan_at) > SCAN_STEP {
        live.scan_at = now;
        live.kept.radio.step_channel(1);
        live.channel_turns += 1.0;
    }
    let heard = echo::heard_now() || live.voice_heard(now);
    let hiss = powered && live.kept.radio.hissing() && !sending && !heard;
    let loud = f32::from(live.kept.radio.volume) / 10.0 * (1.0 - f32::from(live.kept.radio.squelch) * 0.22)
        * westplay_shared::radio::voice::hiss_amount(live.kept.radio.hiss);
    live.set_hiss(if hiss { loud * 0.30 } else { 0.0 });

    // What moves on it.
    for pressed in &mut live.pressed {
        *pressed = (*pressed - dt * 9.0).max(0.0);
    }
    let sweep = |n: u8| (f32::from(n) / 10.0 - 0.5) * 270f32.to_radians();
    let want = [live.channel_turns * 0.42, sweep(live.kept.radio.volume), sweep(live.kept.radio.squelch)];
    for (angle, want) in live.knobs.iter_mut().zip(want) {
        *angle += (want - *angle) * (dt * 18.0).min(1.0);
    }
    let scale_now = len(axis(&radio, 0));
    let rest = times(&radio, &rest_place(live.kept.rest));
    let mic = mic_place(&rest, &times(&from_view, &mouth_place(scale_now)), live.mouth);
    let (plug, foot) = cord_ends(&radio, &mic);
    let push = live.push_of(dt);
    live.cord.over = over_edge(&radio, live.kept.rest, live.mouth);
    live.cord.step(dt, plug, foot, push, &radio, &inverse, scale_now);

    // Out of the picture altogether: nothing to draw.
    let cab_to_clip = times(&projection, &modelview);
    if !takes_mouse() && !in_sight(&cab_to_clip, &radio, &mic, &live.cord) {
        return;
    }
    // The meter: the sent power, or the band's noise wandering.
    if now >= live.meter.1 {
        let mut seed = live.meter.2;
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        let bars = if sending || heard { lcd::BARS - (seed % 2) as u8 } else { (live.meter.0 + (seed % 3) as u8).clamp(2, 4) - 1 };
        live.meter = (bars, now + Duration::from_millis(if sending || heard { 90 } else { 260 }), seed);
    }
    live.said_knob = live.said_knob.filter(|k| now.saturating_duration_since(k.2) < Duration::from_millis(1500));
    let said = lcd::Said {
        radio: live.kept.radio,
        knob: live.said_knob.map(|k| (k.0, k.1)),
        bars: if powered { live.meter.0 } else { 0 },
        sending,
    };
    let mut cord = Vec::with_capacity(16_000);
    live.cord.draw(scale_now, &mut cord);
    let day = crate::bridge::get().map_or(1.0, |b| (crate::brake_smoke::daylight_now(b) - 0.2) / 0.8);
    let pressed = live.pressed.map(|p| p.min(1.0));
    let scene = draw::Scene {
        cab_to_clip,
        eye: axis(&from_view, 3),
        day,
        lamp: if crate::cab_light::is_on() { 0.35 } else { 0.0 },
        bright: if powered { [0.0, 0.18, 0.40, 0.70, 1.0][usize::from(live.kept.radio.bright.min(4))] } else { 0.0 },
        sending,
        parts: parts(&radio, &mic, &pressed, &live.knobs, hover, if live.talking { 1.0 } else { 0.0 }),
        mic: (axis(&mic, 3), if live.kept.rest == 0 { 1.0 - live.mouth } else { 0.0 }),
        cord,
        cursor: takes_mouse().then_some(live.cursor),
        zoom: own,
    };
    // SAFETY: the game's live swap chain and device, on its render thread (the caller's contract).
    unsafe {
        let Ok(device) = swapchain.GetDevice::<ID3D11Device>() else { return };
        let stale = match &live.drawing {
            Some(Ok(made)) => made.device != device,
            Some(Err(failed)) => now.saturating_duration_since(*failed) > Duration::from_secs(10),
            None => true,
        };
        if stale {
            live.drawing = Some(draw::Drawing::new(&device).map_err(|e| {
                log!("radio px: can't be drawn: {e}");
                now
            }));
        }
        if let Some(Ok(drawing)) = &mut live.drawing
            && let Err(e) = drawing.draw(swapchain, &scene, &said, &projection)
        {
            log!("radio px: not drawn: {e}");
            live.drawing = Some(Err(now));
        }
    }
}

/// Whether any of it can be in the picture: the radio's corners, the microphone, the cord.
fn in_sight(cab_to_clip: &M4, radio: &M4, mic: &M4, cord: &Cord) -> bool {
    let corners = (0..8).map(|i| {
        let side = |bit: usize, a: f32, b: f32| if i >> bit & 1 == 0 { a } else { b };
        point(radio, [side(0, -0.1, 0.1), side(1, -0.04, 0.09), side(2, -0.18, 0.04)])
    });
    // Outside the same edge, every one of them: not seen.
    let mut out = [true; 5];
    for p in corners.chain([axis(mic, 3)]).chain(cord.points().iter().copied()) {
        let c: [f32; 4] = std::array::from_fn(|r| (0..3).map(|k| cab_to_clip[r][k] * p[k]).sum::<f32>() + cab_to_clip[r][3]);
        let w = c[3] * 1.1;
        for (out, beyond) in out.iter_mut().zip([c[0] < -w, c[0] > w, c[1] < -w, c[1] > w, c[3] < 0.02]) {
            *out &= beyond;
        }
    }
    !out.iter().any(|out| *out)
}

/// A whole scene for the drawing's test: the radio at `radio` seen from the origin, the microphone `held` of the way.
#[cfg(test)]
fn test_scene(radio: &M4, projection: &M4, day: f32, held: f32) -> (draw::Scene, lcd::Said) {
    let mic = mic_place(&times(radio, &rest_place(0)), &mouth_place(1.0), held);
    let (plug, foot) = cord_ends(radio, &mic);
    let mut cord = Cord::default();
    cord.over = over_edge(radio, 0, held);
    let inverse = invert_m4(radio).unwrap();
    for _ in 0..200 {
        cord.step(1.0 / 60.0, plug, foot, [0.0; 3], radio, &inverse, 1.0);
    }
    assert!(in_sight(projection, radio, &mic, &cord));
    let mut drawn = Vec::new();
    cord.draw(1.0, &mut drawn);
    let kept = Kept::default();
    let scene = draw::Scene {
        cab_to_clip: *projection,
        eye: [0.0; 3],
        day,
        lamp: 0.0,
        bright: 0.7,
        sending: held > 0.5,
        parts: parts(radio, &mic, &[0.0; 11], &[0.4, 0.5, -0.4], Some(Control::Bright), held),
        mic: (axis(&mic, 3), 1.0 - held),
        cord: drawn,
        cursor: Some([900.0, 420.0]),
        zoom: [1.0, 0.0, 0.0],
    };
    let said = lcd::Said { radio: kept.radio, knob: None, bars: if held > 0.5 { 11 } else { 3 }, sending: held > 0.5 };
    (scene, said)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each control's middle, seen on the screen, is found back under the mouse there.
    #[test]
    fn the_mouse_finds_the_button_it_is_over() {
        let projection: M4 = [[0.943, 0.0, 0.0, 0.0], [0.0, 1.676, 0.0, 0.0], [0.0, 0.0, 0.0066, 0.1], [0.0, 0.0, -1.0, 0.0]];
        let modelview = placed([0.02, -0.03, 0.01], 0.3, -0.2, 0.05, 1.0);
        let from_view = invert_m4(&modelview).unwrap();
        let radio = radio_place(state::POSE);
        let inverse = invert_m4(&radio).unwrap();
        let clip = times(&projection, &modelview);
        for (control, _, middle, _) in state::CONTROLS {
            let front = if control.is_knob() { 0.018 } else { 0.009 };
            let p = point(&radio, [middle[0] / 100.0, middle[1] / 100.0, front]);
            let c: [f32; 4] = std::array::from_fn(|r| (0..3).map(|k| clip[r][k] * p[k]).sum::<f32>() + clip[r][3]);
            let at = [(c[0] / c[3] * 0.5 + 0.5) * 1920.0, (0.5 - c[1] / c[3] * 0.5) * 1080.0];
            assert_eq!(under_cursor(at, [1920.0, 1080.0], &projection, &from_view, &inverse), Some(control));
        }
    }

    /// Magnified, the lens, the buttons under the mouse and the game's own pixels still agree.
    #[test]
    fn magnified_everything_stays_in_its_place() {
        let lens: M4 = [[0.943, 0.0, 0.0, 0.0], [0.0, 1.676, 0.0, 0.0], [0.0, 0.0, 0.0066, 0.1], [0.0, 0.0, -1.0, 0.0]];
        let modelview = placed([0.02, -0.03, 0.01], 0.3, -0.2, 0.05, 1.0);
        let from_view = invert_m4(&modelview).unwrap();
        let radio = radio_place(state::POSE);
        let size = [1920.0, 1080.0];
        let focus = seen_at(&lens, &modelview, axis(&radio, 3)).unwrap();
        let at = about(focus, 3.0);
        let near = magnified(&lens, 3.0, at);
        let own = own_pixel(size, 3.0, at);
        let pixel = |n: [f32; 2]| [(n[0] * 0.5 + 0.5) * size[0], (0.5 - n[1] * 0.5) * size[1]];
        for (control, _, middle, _) in state::CONTROLS {
            let front = if control.is_knob() { 0.018 } else { 0.009 };
            let p = point(&radio, [middle[0] / 100.0, middle[1] / 100.0, front]);
            let seen = pixel(seen_at(&near, &modelview, p).unwrap());
            let plain = pixel(seen_at(&lens, &modelview, p).unwrap());
            assert!((seen[0] * own[0] + own[1] - plain[0]).abs() < 0.1 && (seen[1] * own[0] + own[2] - plain[1]).abs() < 0.1);
            assert_eq!(under_cursor(seen, size, &near, &from_view, &invert_m4(&radio).unwrap()), Some(control));
        }
        // The edges stay outside the picture.
        assert_eq!(about([5.0, -5.0], 2.0), [0.5, -0.5]);
        assert_eq!(own_pixel(size, 1.0, about(focus, 1.0)), [1.0, 0.0, 0.0]);
    }

    #[test]
    fn put_on_the_panel_it_stands_there() {
        let radio = radio_place([0.0, 0.0, -1.0, 0.0, 0.0, 0.0, 100.0]);
        let to = put_on([0.2, -0.5, -0.8], &radio, [0.0; 3]);
        assert!((to[1] - -0.455).abs() < 0.01 && len(sub(to, [0.2, -0.5, -0.8])) < 0.06, "{to:?}");
    }

    #[test]
    fn the_default_place_faces_the_driver() {
        let radio = radio_place(state::POSE);
        let to_eyes = unit(scale(axis(&radio, 3), -1.0));
        assert!(dot(direction(&radio, [0.0, 0.0, 1.0]), to_eyes) > 0.8);
    }

    #[test]
    fn insert_and_home_are_the_games_own_codes() {
        assert_eq!((scancode_of(0x2D), scancode_of(0x24)), (0xD2, 0xC7));
        assert_eq!(scancode_of(0x56), 0x2F);
    }
}
