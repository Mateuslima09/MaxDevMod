//! The cab's ceiling light (owner 2026-12-06: "a light on the truck's roof, inside the cab; only in the inside camera,
//! off with the outside camera or out of the truck; its size and place adjusted as the floating screen's").
//!
//! A lamp in the truck's space, by default over the cab's middle a little above the driver's head; the player moves
//! it, makes it reach farther or less, brighter or dimmer, and picks its colour, from the phone's Faróis app
//! (`HostBlock::float_screen`'s presses [`westplay_shared::CAB_LIGHT_TOGGLE`]…), kept for each truck in
//! `Documents\MaxDevMod\<game>\luz-cabine.txt` with whether it's on (on or off for every truck).
//!
//! It's drawn as the flashlight's light (`flashlight_mode`: the game's depth and G-buffer read back, a light added over
//! the finished picture), from the place of the cab found by the floating screen (`float_screen::cab_this_frame`: the
//! interior's modelview, its origin at the head's default place). No cab found (the outside camera, on foot, a menu):
//! no light. Lit only what's within its reach of the eye, so the road seen through the windscreen isn't.

use std::collections::BTreeMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use crate::{bridge, log};

/// The player's settings for a truck: its move (metres: right, up, forward), its reach and brightness (percent more
/// or less) and its colour (an index of [`COLOURS`]).
pub type Settings = [f32; 6];

/// Where it goes by itself from the head's default place (metres, the truck's space: x right, y up, z back): above the
/// head, and across in the cab's middle (x 0).
const ABOVE_HEAD: f32 = 0.45;
const BEHIND_HEAD: f32 = 0.05;
/// One press: this far (metres), this much (percent); and the most either way.
const MOVE_STEP: f32 = 0.05;
const MOVE_MOST: f32 = 1.5;
const PERCENT_STEP: f32 = 10.0;
const PERCENT_LEAST: f32 = -80.0;
const PERCENT_MOST: f32 = 200.0;
/// How far it reaches by itself (metres, from the lamp), and how bright.
const REACH: f32 = 2.6;
const POWER: f32 = 1.0;
/// Its colours (linear): warm white, white, amber, red, blue.
pub const COLOURS: [[f32; 3]; 5] =
    [[1.0, 0.86, 0.68], [0.94, 0.97, 1.0], [1.0, 0.66, 0.30], [1.0, 0.16, 0.10], [0.35, 0.55, 1.0]];

static ON: AtomicBool = AtomicBool::new(false);
/// The settings in use now (f32 bits), for the drawing.
static NOW: [AtomicU32; 6] = [const { AtomicU32::new(0) }; 6];

/// Whether the player switched it on.
pub fn is_on() -> bool {
    ON.load(Ordering::Relaxed)
}

#[derive(Default)]
struct Kept {
    /// The host's count of presses last seen (`None`: none yet, the ones before the plugin came not taken).
    seen: Option<u32>,
    loaded: bool,
    by_truck: BTreeMap<String, Settings>,
}

static KEPT: Mutex<Kept> = Mutex::new(Kept { seen: None, loaded: false, by_truck: BTreeMap::new() });

fn kept_file() -> std::path::PathBuf {
    crate::log::game_dir().join("luz-cabine.txt")
}

/// `ligada 0|1`, then one line per truck: `key right up forward reach brightness colour`.
fn read_kept(text: &str) -> (bool, BTreeMap<String, Settings>) {
    let mut on = false;
    let mut by_truck = BTreeMap::new();
    for line in text.lines() {
        let line = line.trim();
        if let Some(value) = line.strip_prefix("ligada ") {
            on = value.trim() == "1";
            continue;
        }
        let mut words: Vec<&str> = line.split(' ').collect();
        let mut numbers = Vec::new();
        while numbers.len() < 6 && words.len() > 1 {
            let Some(number) = words.last().and_then(|w| w.parse::<f32>().ok()).filter(|n| n.is_finite()) else {
                break;
            };
            numbers.insert(0, number);
            words.pop();
        }
        let key = words.join(" ");
        if numbers.len() == 6 && !key.is_empty() {
            by_truck.insert(key, std::array::from_fn(|i| numbers[i]));
        }
    }
    (on, by_truck)
}

fn write_kept(on: bool, by_truck: &BTreeMap<String, Settings>) -> String {
    let mut text = format!("ligada {}\n", u8::from(on));
    for (key, s) in by_truck {
        text.push_str(&format!("{key} {} {} {} {} {} {}\n", s[0], s[1], s[2], s[3], s[4], s[5]));
    }
    text
}

/// A press on the Faróis app: the settings after it (`None`: not one of the light's moves).
fn changed(now: Settings, press: u32) -> Option<Settings> {
    use westplay_shared::{
        CAB_LIGHT_BACK, CAB_LIGHT_BIGGER, CAB_LIGHT_BRIGHTER, CAB_LIGHT_COLOUR, CAB_LIGHT_DIMMER, CAB_LIGHT_DOWN,
        CAB_LIGHT_FORWARD, CAB_LIGHT_LEFT, CAB_LIGHT_RESET, CAB_LIGHT_RIGHT, CAB_LIGHT_SMALLER, CAB_LIGHT_UP,
    };
    let metres = |v: f32| (v.clamp(-MOVE_MOST, MOVE_MOST) * 1000.0).round() / 1000.0;
    let percent = |v: f32| v.clamp(PERCENT_LEAST, PERCENT_MOST).round();
    let mut s = now;
    match press {
        CAB_LIGHT_RIGHT => s[0] = metres(s[0] + MOVE_STEP),
        CAB_LIGHT_LEFT => s[0] = metres(s[0] - MOVE_STEP),
        CAB_LIGHT_UP => s[1] = metres(s[1] + MOVE_STEP),
        CAB_LIGHT_DOWN => s[1] = metres(s[1] - MOVE_STEP),
        CAB_LIGHT_FORWARD => s[2] = metres(s[2] + MOVE_STEP),
        CAB_LIGHT_BACK => s[2] = metres(s[2] - MOVE_STEP),
        CAB_LIGHT_BIGGER => s[3] = percent(s[3] + PERCENT_STEP),
        CAB_LIGHT_SMALLER => s[3] = percent(s[3] - PERCENT_STEP),
        CAB_LIGHT_BRIGHTER => s[4] = percent(s[4] + PERCENT_STEP),
        CAB_LIGHT_DIMMER => s[4] = percent(s[4] - PERCENT_STEP),
        CAB_LIGHT_COLOUR => s[5] = ((s[5].max(0.0) as usize + 1) % COLOURS.len()) as f32,
        CAB_LIGHT_RESET => s = [0.0; 6],
        _ => return None,
    }
    Some(s)
}

/// Once a frame, as the telemetry's published: the Faróis app's presses taken, and whether it's on and its settings
/// for this truck (for the app's page).
pub fn published() -> (bool, Settings) {
    let Some(bridge) = bridge::get() else { return (false, [0.0; 6]) };
    let truck = bridge.plugin.truck.read().unwrap_or_default();
    let key = format!("truck:{}", truck.id.as_str());
    let pressed = bridge.host.float_screen.load(Ordering::Acquire);
    let mut kept = KEPT.lock().unwrap_or_else(|e| e.into_inner());
    if !kept.loaded {
        kept.loaded = true;
        if let Ok(text) = std::fs::read_to_string(kept_file()) {
            let (on, by_truck) = read_kept(&text);
            ON.store(on, Ordering::Relaxed);
            kept.by_truck = by_truck;
            log!("luz da cabine: {} ({} trucks kept)", if on { "on" } else { "off" }, kept.by_truck.len());
        }
    }
    let mut settings = kept.by_truck.get(&key).copied().unwrap_or([0.0; 6]);
    if let Some(seen) = kept.seen.replace(pressed)
        && seen != pressed
        && pressed != 0
    {
        let press = pressed & 0xff;
        let mut taken = true;
        if press == westplay_shared::CAB_LIGHT_TOGGLE {
            let on = !ON.load(Ordering::Relaxed);
            ON.store(on, Ordering::Relaxed);
            log!("luz da cabine: switched {}", if on { "on" } else { "off" });
        } else if let Some(s) = changed(settings, press) {
            settings = s;
            if s == [0.0; 6] {
                kept.by_truck.remove(&key);
            } else {
                kept.by_truck.insert(key.clone(), s);
            }
            log!("luz da cabine: for {key}: {s:?} (right, up, forward, reach %, brightness %, colour)");
        } else {
            // The floating screen's press: not the light's.
            taken = false;
        }
        if taken && let Err(e) = std::fs::write(kept_file(), write_kept(ON.load(Ordering::Relaxed), &kept.by_truck)) {
            log!("luz da cabine: not kept ({e})");
        }
    }
    for (slot, value) in NOW.iter().zip(settings) {
        slot.store(value.to_bits(), Ordering::Relaxed);
    }
    (ON.load(Ordering::Relaxed), settings)
}

/// The lamp as the light pass draws it: its place seen from the camera (metres, the game's view space), how far it
/// reaches, how bright, and its colour.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lamp {
    pub at: [f32; 3],
    pub reach: f32,
    pub power: f32,
    pub tint: [f32; 3],
}

/// The lamp's place in the cab interior's space (the truck's axes, its origin at the head's default place).
fn in_interior(head: [f32; 3], s: Settings) -> [f32; 3] {
    // Across: the cab's middle (the truck's x 0) is `-head.x` from the head.
    [-head[0] + s[0], ABOVE_HEAD + s[1], BEHIND_HEAD - s[2]]
}

fn lamp_from(modelview: &[[f32; 4]; 4], head: [f32; 3], s: Settings) -> Lamp {
    let p = in_interior(head, s);
    let at = std::array::from_fn(|r| modelview[r][0] * p[0] + modelview[r][1] * p[1] + modelview[r][2] * p[2] + modelview[r][3]);
    let colour = COLOURS[(s[5].max(0.0) as usize).min(COLOURS.len() - 1)];
    Lamp {
        at,
        reach: REACH * (1.0 + s[3] / 100.0).max(0.1),
        power: POWER * (1.0 + s[4] / 100.0).max(0.05),
        tint: colour,
    }
}

/// This frame's lamp, and the projection the cab was drawn with: `None` while off, paused, or with no cab seen from
/// the camera (the outside camera, on foot).
pub fn this_frame() -> Option<(Lamp, [[f32; 4]; 4])> {
    if !is_on() || crate::telemetry::paused() || crate::character::walking() {
        return None;
    }
    let (modelview, projection) = crate::float_screen::cab_this_frame()?;
    let settings: Settings = NOW.each_ref().map(|slot| f32::from_bits(slot.load(Ordering::Relaxed)));
    Some((lamp_from(&modelview, crate::telemetry::head_default(), settings), projection))
}

#[cfg(test)]
mod tests {
    use super::*;
    use westplay_shared::{CAB_LIGHT_BIGGER, CAB_LIGHT_COLOUR, CAB_LIGHT_FORWARD, CAB_LIGHT_RESET, CAB_LIGHT_TOGGLE};

    #[test]
    fn presses_move_it_and_the_screens_are_left() {
        assert_eq!(changed([0.0; 6], CAB_LIGHT_FORWARD).unwrap()[2], MOVE_STEP);
        assert_eq!(changed([0.0; 6], CAB_LIGHT_BIGGER).unwrap()[3], PERCENT_STEP);
        assert_eq!(changed([0.3; 6], CAB_LIGHT_RESET).unwrap(), [0.0; 6]);
        assert_eq!(changed([0.0; 6], CAB_LIGHT_TOGGLE), None);
        assert_eq!(changed([0.0; 6], westplay_shared::FLOAT_FORWARD), None);
        let mut s = [0.0; 6];
        for _ in 0..COLOURS.len() {
            s = changed(s, CAB_LIGHT_COLOUR).unwrap();
        }
        assert_eq!(s[5], 0.0, "the colours go round");
    }

    #[test]
    fn kept_settings_read_back() {
        let mut by_truck = BTreeMap::new();
        by_truck.insert("truck:vehicle.scania t".to_string(), [0.05, -0.1, 0.2, 30.0, -20.0, 2.0]);
        let (on, read) = read_kept(&write_kept(true, &by_truck));
        assert!(on);
        assert_eq!(read, by_truck);
    }

    #[test]
    fn the_lamp_is_over_the_cabs_middle_above_the_head() {
        // The camera at the head looking ahead (identity modelview); the head 0.5 m left of the cab's middle.
        let identity = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]];
        let lamp = lamp_from(&identity, [-0.5, 2.2, -1.0], [0.0; 6]);
        assert_eq!(lamp.at, [0.5, ABOVE_HEAD, BEHIND_HEAD]);
        assert_eq!(lamp.reach, REACH);
        // Moved forward 10 cm: farther ahead of the camera (its -z).
        let moved = lamp_from(&identity, [-0.5, 2.2, -1.0], [0.0, 0.0, 0.1, 0.0, 0.0, 0.0]);
        assert!(moved.at[2] < lamp.at[2]);
    }
}
