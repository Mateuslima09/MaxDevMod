//! The game's menus in a Convoy (owner 2026-12-21: "quando eu abrir um menu, independente do menu do jogo, o plugin
//! tem que ficar oculto"). Alone the game pauses in its menus and the SDK says so (`telemetry::paused`); in a Convoy
//! it doesn't, so MaxDevMod's HUD and phone stayed over them. What does show it (the "Menu do jogo" probe,
//! 2026-12-21): with a full-screen menu open (Esc, the map) the game stops drawing the world, from about 5,200 draws
//! a frame to about 900. So in a Convoy, fewer than [`OPEN_BELOW`] of the game's draws for [`FRAMES_TO_OPEN`] frames
//! in a row is a menu open, and MaxDevMod acts as when the game is paused (`telemetry::paused`) until the world is
//! drawn again.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use crate::log;

/// A frame with fewer of the game's draws than this has no world in it.
const OPEN_BELOW: u32 = 1_500;
/// Frames in a row that make a menu open, and closed again (a short dip, as a loading hiccup, isn't a menu).
const FRAMES_TO_OPEN: u32 = 10;
const FRAMES_TO_CLOSE: u32 = 3;

/// The game's draws since the last present (not MaxDevMod's own).
static DRAWS: AtomicU32 = AtomicU32::new(0);
/// Frames in a row that went the other way from the state now.
static RUN: AtomicU32 = AtomicU32::new(0);
static OPEN: AtomicBool = AtomicBool::new(false);

/// A game draw of `count` indices or vertices (from the draw hooks).
#[inline]
pub fn on_draw(count: u32) {
    DRAWS.fetch_add(1, Ordering::Relaxed);
    crate::menu_probe::on_draw(count);
}

/// At each present: the frame's draws counted, the state kept.
pub fn on_present() {
    let draws = DRAWS.swap(0, Ordering::Relaxed);
    let open = OPEN.load(Ordering::Relaxed);
    let multiplayer = crate::telemetry::truck().multiplayer;
    let looks_open = multiplayer && !crate::telemetry::sdk_paused() && draws < OPEN_BELOW;
    if looks_open == open {
        RUN.store(0, Ordering::Relaxed);
        return;
    }
    let run = RUN.fetch_add(1, Ordering::Relaxed) + 1;
    if run >= if open { FRAMES_TO_CLOSE } else { FRAMES_TO_OPEN } {
        RUN.store(0, Ordering::Relaxed);
        OPEN.store(looks_open, Ordering::Relaxed);
        if looks_open {
            log!("game menu open in the Convoy ({draws} draws a frame): MaxDevMod hidden as when paused");
        } else {
            log!("game menu closed in the Convoy ({draws} draws a frame)");
        }
    }
}

/// Whether one of the game's menus is open in a Convoy now.
pub fn open() -> bool {
    OPEN.load(Ordering::Relaxed)
}
