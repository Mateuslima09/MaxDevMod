//! The game's menus in a Convoy (owner 2026-12-21: "quando eu abrir um menu, independente do menu do jogo, o plugin
//! tem que ficar oculto"). Alone the game pauses in its menus and the SDK says so (`telemetry::paused`); in a Convoy
//! it doesn't, so MaxDevMod's HUD and phone stayed over them. What does show it (the "Menu do jogo" probe,
//! 2026-12-21): with a full-screen menu open (Esc, the map) the game stops drawing the world, from about 5,200 draws
//! a frame to about 900. So in a Convoy, fewer than [`OPEN_BELOW`] of the game's draws for [`FRAMES_TO_OPEN`] frames
//! in a row is a menu open, and MaxDevMod acts as when the game is paused (`telemetry::paused`) until the world is
//! drawn again.
//!
//! Few draws alone aren't a menu (owner 2026-12-23, "the character's frozen getting out"): out of the cab, somewhere
//! empty, the world itself is 780 to 1,400 draws, and MaxDevMod held the person still as if in a menu. So the world
//! must be gone too: its own pass (three targets or more and a depth, as `scene_capture` knows it) with fewer than
//! [`WORLD_BELOW`] draws.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use crate::log;

/// A frame with fewer of the game's draws than this has no world in it.
const OPEN_BELOW: u32 = 1_500;
/// Fewer draws than this in the world's own pass is no world.
const WORLD_BELOW: u32 = 30;
/// Frames in a row that make a menu open, and closed again (a short dip, as a loading hiccup, isn't a menu).
const FRAMES_TO_OPEN: u32 = 10;
const FRAMES_TO_CLOSE: u32 = 3;

/// The game's draws since the last present (not MaxDevMod's own).
static DRAWS: AtomicU32 = AtomicU32::new(0);
/// The same in the last whole frame.
static LAST_DRAWS: AtomicU32 = AtomicU32::new(0);
/// The draws in the world's pass since the last present, whether that pass is bound now, and whether the world was
/// ever seen by it (else it tells nothing, and no menu is taken as open).
static WORLD: AtomicU32 = AtomicU32::new(0);
static LAST_WORLD: AtomicU32 = AtomicU32::new(0);
static IN_WORLD: AtomicBool = AtomicBool::new(false);
static WORLD_SEEN: AtomicBool = AtomicBool::new(false);
/// Frames in a row that went the other way from the state now.
static RUN: AtomicU32 = AtomicU32::new(0);
static OPEN: AtomicBool = AtomicBool::new(false);

/// A game draw of `count` indices or vertices (from the draw hooks).
#[inline]
pub fn on_draw(count: u32) {
    DRAWS.fetch_add(1, Ordering::Relaxed);
    if IN_WORLD.load(Ordering::Relaxed) {
        WORLD.fetch_add(1, Ordering::Relaxed);
    }
    crate::menu_probe::on_draw(count);
}

/// The game's targets changed: `count` of them, with a depth or not.
#[inline]
pub fn on_targets(count: u32, depth: bool) {
    IN_WORLD.store(count >= 3 && depth, Ordering::Relaxed);
}

/// Whether a frame of `draws`, `world` of them the world's, looks like a full-screen menu's.
fn no_world(draws: u32, world: u32) -> bool {
    draws < OPEN_BELOW && world < WORLD_BELOW
}

/// At each present: the frame's draws counted, the state kept.
pub fn on_present() {
    let draws = DRAWS.swap(0, Ordering::Relaxed);
    LAST_DRAWS.store(draws, Ordering::Relaxed);
    let world = WORLD.swap(0, Ordering::Relaxed);
    LAST_WORLD.store(world, Ordering::Relaxed);
    if world >= WORLD_BELOW {
        WORLD_SEEN.store(true, Ordering::Relaxed);
    }
    let open = OPEN.load(Ordering::Relaxed);
    let multiplayer = crate::telemetry::truck().multiplayer;
    let looks_open = multiplayer
        && !crate::telemetry::sdk_paused()
        && WORLD_SEEN.load(Ordering::Relaxed)
        && no_world(draws, world);
    if looks_open == open {
        RUN.store(0, Ordering::Relaxed);
        return;
    }
    let run = RUN.fetch_add(1, Ordering::Relaxed) + 1;
    if run >= if open { FRAMES_TO_CLOSE } else { FRAMES_TO_OPEN } {
        RUN.store(0, Ordering::Relaxed);
        OPEN.store(looks_open, Ordering::Relaxed);
        if looks_open {
            log!("game menu open in the Convoy ({draws} draws a frame, {world} of the world): MaxDevMod hidden as when paused");
        } else {
            log!("game menu closed in the Convoy ({draws} draws a frame, {world} of the world)");
        }
    }
}

/// How much the game drew in the last frame.
pub fn draws() -> u32 {
    LAST_DRAWS.load(Ordering::Relaxed)
}

/// How much of it was the world.
pub fn world_draws() -> u32 {
    LAST_WORLD.load(Ordering::Relaxed)
}

/// Whether one of the game's menus is open in a Convoy now.
pub fn open() -> bool {
    OPEN.load(Ordering::Relaxed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_place_is_not_a_menu() {
        // The owner's getting out, 2026-12-23: 780 to 1,400 draws, the world among them.
        for draws in [780, 897, 1_027, 1_357] {
            assert!(!no_world(draws, 200));
        }
        // The map and Esc, the same day.
        assert!(no_world(427, 0) && no_world(594, 0));
        assert!(!no_world(2_868, 1_500));
    }
}
