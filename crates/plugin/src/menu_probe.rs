//! Probe "Menu do jogo (Convoy)" (owner 2026-12-21: in a Convoy the game's own menus don't pause it, so the plugin's
//! HUD and phone stay over them; "quando eu abrir um menu, independente do menu do jogo, o plugin tem que ficar
//! oculto"). The SDK tells nothing then (its pause comes only on leaving the session), so this logs, as they
//! change, what Windows shows of the mouse: whether the cursor is shown and which, whether it's held in the window,
//! whether it sits at the window's middle (the game putting it back each frame, for looking around), and how the
//! game takes the mouse's raw input. Whichever follows the menus becomes the plugin's "menu open".

use windows::Win32::Foundation::{POINT, RECT};
use windows::Win32::Graphics::Gdi::ClientToScreen;
use windows::Win32::UI::Input::{GetRegisteredRawInputDevices, RAWINPUTDEVICE};
use windows::Win32::UI::WindowsAndMessaging::{
    CURSOR_SHOWING, CURSORINFO, GetClientRect, GetClipCursor, GetCursorInfo, GetSystemMetrics, SM_CXSCREEN,
    SM_CYSCREEN,
};

use crate::log;
use std::sync::Mutex;

/// What was last logged.
static LAST: Mutex<Option<Seen>> = Mutex::new(None);

#[derive(Clone, PartialEq, Eq, Debug)]
struct Seen {
    shown: bool,
    cursor: usize,
    clip: &'static str,
    middle: bool,
    raw_mouse: Option<u32>,
    paused: bool,
}

/// Each frame, with the probe on: a line when anything changed.
pub fn on_frame() {
    if !crate::probes::on(crate::probes::Probe::GameMenu) {
        return;
    }
    count_frame();
    let Some(mut seen) = look() else { return };
    // Where the mouse is held flips with every move of the camera: not logged (it showed nothing of the menus).
    seen.middle = false;
    let Ok(mut last) = LAST.lock() else { return };
    if last.as_ref() != Some(&seen) {
        log!(
            "game menu probe: cursor {} ({:#x}), mouse {}, raw mouse {}, sdk {}",
            if seen.shown { "shown" } else { "hidden" },
            seen.cursor,
            seen.clip,
            seen.raw_mouse.map_or_else(|| "not taken".to_owned(), |flags| format!("taken (flags {flags:#x})")),
            if seen.paused { "paused" } else { "running" },
        );
        *last = Some(seen);
    }
}

fn look() -> Option<Seen> {
    let window = crate::d3d::game_window()?;
    let mut info = CURSORINFO { cbSize: size_of::<CURSORINFO>() as u32, ..Default::default() };
    // SAFETY: a struct of ours with its size set.
    unsafe { GetCursorInfo(&mut info) }.ok()?;
    let mut client = RECT::default();
    // SAFETY: the game's window; a rect of ours.
    unsafe { GetClientRect(window, &mut client) }.ok()?;
    let mut corner = POINT { x: client.left, y: client.top };
    let mut far = POINT { x: client.right, y: client.bottom };
    // SAFETY: the game's window; points of ours.
    let _ = unsafe { ClientToScreen(window, &mut corner) };
    // SAFETY: as above.
    let _ = unsafe { ClientToScreen(window, &mut far) };
    let mut clip = RECT::default();
    // SAFETY: a rect of ours.
    unsafe { GetClipCursor(&mut clip) }.ok()?;
    // SAFETY: plain queries.
    let (screen_w, screen_h) = unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) };
    let clip = if clip.left <= 0 && clip.top <= 0 && clip.right >= screen_w && clip.bottom >= screen_h {
        "free"
    } else if clip.right - clip.left <= 2 && clip.bottom - clip.top <= 2 {
        "held at a point"
    } else if (clip.left - corner.x).abs() <= 2 && (clip.right - far.x).abs() <= 2 {
        "held in the window"
    } else {
        "held elsewhere"
    };
    let (mid_x, mid_y) = ((corner.x + far.x) / 2, (corner.y + far.y) / 2);
    let middle = (info.ptScreenPos.x - mid_x).abs() <= 2 && (info.ptScreenPos.y - mid_y).abs() <= 2;
    let mut devices = [RAWINPUTDEVICE::default(); 16];
    let mut count = devices.len() as u32;
    // SAFETY: a buffer of ours, its length given.
    let got = unsafe {
        GetRegisteredRawInputDevices(Some(devices.as_mut_ptr()), &mut count, size_of::<RAWINPUTDEVICE>() as u32)
    };
    let raw_mouse = (got != u32::MAX)
        .then(|| devices[..(got as usize).min(16)].iter().find(|d| d.usUsagePage == 1 && d.usUsage == 2).map(|d| d.dwFlags.0))
        .flatten();
    Some(Seen {
        shown: info.flags.0 & CURSOR_SHOWING.0 != 0,
        cursor: info.hCursor.0 as usize,
        clip,
        middle,
        raw_mouse,
        paused: crate::telemetry::paused(),
    })
}

/// The game's draws since the last count (not MaxDevMod's own), and how many of them were one quad (6 indices or
/// vertices: what menus, buttons and text are made of).
static DRAWS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
static QUADS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
/// Frames counted since the last line, and the keys down at the last frame (to log presses).
static FRAMES: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
static KEYS_DOWN: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// A game draw of `count` indices or vertices (from the draw hooks), with the probe on.
#[inline]
pub fn on_draw(count: u32) {
    if !crate::probes::on(crate::probes::Probe::GameMenu) {
        return;
    }
    DRAWS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    if count == 6 {
        QUADS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }
}

/// The keys logged when pressed, as markers for the menus: Esc, F1 to F12, M, Tab.
const MARKERS: [(u16, &str); 15] = [
    (0x1B, "Esc"),
    (0x70, "F1"),
    (0x71, "F2"),
    (0x72, "F3"),
    (0x73, "F4"),
    (0x74, "F5"),
    (0x75, "F6"),
    (0x76, "F7"),
    (0x77, "F8"),
    (0x78, "F9"),
    (0x79, "F10"),
    (0x7A, "F11"),
    (0x7B, "F12"),
    (0x4D, "M"),
    (0x09, "Tab"),
];

/// Each frame, with the probe on: the marker keys' presses, and every half second the draws a frame.
fn count_frame() {
    use std::sync::atomic::Ordering::Relaxed;
    let mut down = 0u32;
    for (bit, (key, _)) in MARKERS.iter().enumerate() {
        // SAFETY: a plain query of the keyboard.
        let state = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(i32::from(*key)) };
        if state as u16 & 0x8000 != 0 {
            down |= 1 << bit;
        }
    }
    let before = KEYS_DOWN.swap(down, Relaxed);
    for (bit, (_, name)) in MARKERS.iter().enumerate() {
        if down & !before & (1 << bit) != 0 {
            log!("game menu probe: key {name} pressed");
        }
    }
    let frames = FRAMES.fetch_add(1, Relaxed) + 1;
    if frames >= 30 {
        FRAMES.store(0, Relaxed);
        let (draws, quads) = (DRAWS.swap(0, Relaxed), QUADS.swap(0, Relaxed));
        log!("game menu probe: {} draws a frame, {} of them quads, {} of the world's in the last",
            draws / frames,
            quads / frames,
            crate::game_menu::world_draws()
        );
    }
}
