//! The player's keybinds (the app's settings, through the bridge): volume up, volume down, play/pause.
//!
//! Each press of a bound key, in the game with the app running (in any truck), is counted for the app, which acts on
//! it. A binding with the interaction key counts only while the player uses the screen (the key held, or
//! toggled on); one without it counts whenever, but not while the player types into WestPlay. While its
//! binding counts, a bound key is kept from the game (the `keyboard` module asks [`taken`]), so the game
//! never acts on it too. A mouse button bound is left to the game: it reads the mouse through DirectInput,
//! and leaves its side buttons unbound.
//!
//! Each keybind may have a controller's button too (owner 2026-12-01: the wheel's, an Xbox or PlayStation
//! controller's; `westplay_shared::pad`), pressed alone: read by a poller of the plugin's own, started once a button
//! is bound, and kept from the game as a bound key is (the `input` module's DirectInput and XInput hooks ask
//! [`joy_taken`] and [`xinput_taken`]). Keys and buttons count only with the game's window in front
//! ([`crate::d3d::game_has_keys`]).

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

use westplay_shared::pad::{PadButton, PadState, Pads};

use westplay_shared::{KEYBIND_COUNT, Keybind, keybind_of};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, VIRTUAL_KEY, VK_CONTROL, VK_LCONTROL, VK_LMENU, VK_LSHIFT, VK_MENU, VK_RCONTROL, VK_RMENU,
    VK_RSHIFT, VK_SHIFT, VK_XBUTTON2,
};

use crate::{bridge, input, log, typing};

/// Whether each binding's key was down at the last frame.
static WAS_DOWN: [AtomicBool; KEYBIND_COUNT] = [const { AtomicBool::new(false) }; KEYBIND_COUNT];
/// Whether each binding's controller button was down at the last frame.
static PAD_WAS_DOWN: [AtomicBool; KEYBIND_COUNT] = [const { AtomicBool::new(false) }; KEYBIND_COUNT];
/// The controllers' poller, started with the first button bound.
static PADS: OnceLock<Pads> = OnceLock::new();

/// Once a frame: counts each new press of a bound key whose binding counts, for the app.
pub fn on_frame() {
    let Some(bridge) = bridge::get() else { return };
    let in_game = crate::d3d::game_has_keys();
    for keybind in Keybind::ALL {
        let i = keybind as usize;
        let Some((key, with_interaction_key)) = keybind_of(bridge.host.keybind_slot(keybind).load(Ordering::Acquire))
        else {
            WAS_DOWN[i].store(false, Ordering::Release);
            continue;
        };
        let down = input::key_down(key);
        // First: every frame's key state is kept, whether the press counts or not.
        if input::newly_down(&WAS_DOWN[i], down) && in_game && key_counts(keybind, with_interaction_key) {
            press(bridge, keybind, "key");
        }
    }
    let state = pad_state(bridge);
    for keybind in Keybind::ALL {
        let down = state.as_ref().zip(pad_button(bridge, keybind)).is_some_and(|(state, button)| button.down_in(state));
        if input::newly_down(&PAD_WAS_DOWN[keybind as usize], down) && in_game && counts(false) {
            press(bridge, keybind, "controller button");
        }
    }
}

/// The game unloads the plugin: the controllers' poller stops (it calls the XInput hook's trampoline).
pub fn shutdown() {
    if let Some(pads) = PADS.get() {
        pads.stop();
    }
}

/// A keybind pressed: counted for the app, or the key hints bar's, the plugin's own, hidden or shown here.
fn press(bridge: &westplay_shared::Bridge, keybind: Keybind, by: &str) {
    if keybind == Keybind::Hints {
        crate::hints::toggle();
        return;
    }
    if keybind == Keybind::Shop {
        crate::character::mark_shop();
        return;
    }
    if keybind == Keybind::Hotel {
        crate::character::mark_hotel();
        return;
    }
    if keybind == Keybind::Pump {
        crate::character::mark_pump();
        return;
    }
    bridge.plugin.keybind_press_slot(keybind).fetch_add(1, Ordering::AcqRel);
    log!("keybind {keybind:?} pressed ({by})");
}

/// A keybind's controller button, if it has one.
fn pad_button(bridge: &westplay_shared::Bridge, keybind: Keybind) -> Option<PadButton> {
    let i = keybind as usize;
    PadButton::of(
        bridge.host.pad_buttons[i].load(Ordering::Acquire),
        bridge.host.pad_devices[i].load(Ordering::Acquire),
    )
}

/// The controllers as last read, once a keybind has a button (the poller started then, and left running).
fn pad_state(bridge: &westplay_shared::Bridge) -> Option<PadState> {
    if PADS.get().is_none() {
        if !Keybind::ALL.into_iter().any(|keybind| pad_button(bridge, keybind).is_some()) {
            return None;
        }
        log!("keybinds: a controller's button bound, reading the controllers");
    }
    Some(PADS.get_or_init(|| Pads::start(input::xinput_unhooked())).state())
}

/// The controller buttons bound now whose binding counts (with the game's window in front): the game is kept from
/// them.
fn taken_buttons() -> Vec<PadButton> {
    let Some(bridge) = bridge::get() else { return Vec::new() };
    if !crate::d3d::game_has_keys() || !counts(false) {
        return Vec::new();
    }
    Keybind::ALL.into_iter().filter_map(|keybind| pad_button(bridge, keybind)).collect()
}

/// The buttons (bit by button, `DIJOYSTATE2`'s 128) and hat directions (bit by direction, per hat) of the
/// DirectInput controller `device` that are the mod's now ([`westplay_shared::pad::device_of_product`]): `None` if
/// none.
pub fn joy_taken(device: u32) -> Option<([u64; 2], [u8; 4])> {
    let mut buttons = [0u64; 2];
    let mut hats = [0u8; 4];
    for button in taken_buttons() {
        match button {
            PadButton::Button { device: on, index } if on == device => {
                buttons[usize::from(index) / 64] |= 1 << (index % 64);
            }
            PadButton::Hat { device: on, hat, direction } if on == device => hats[usize::from(hat)] |= direction,
            _ => {}
        }
    }
    (buttons != [0, 0] || hats != [0; 4]).then_some((buttons, hats))
}

/// The XInput buttons (bits of `wButtons`, then 16 and 17 the triggers) that are the mod's now.
pub fn xinput_taken() -> u32 {
    taken_buttons()
        .into_iter()
        .filter_map(|button| match button {
            PadButton::XInput { index } => Some(1 << index),
            _ => None,
        })
        .fold(0, |mask, bit| mask | bit)
}

/// Whether a binding counts now: with the app running, in any truck (owner 2026-11-02: the phone and the music
/// work in a truck WestPlay's screen isn't in), and either the interaction key used (one with it: the screen or the
/// phone in use, or with neither to use, the key down, as the phone is taken out: toggling is off then) or the
/// player not typing into WestPlay (one without it).
fn counts(with_interaction_key: bool) -> bool {
    if !bridge::host_alive() {
        return false;
    }
    if !with_interaction_key {
        !typing::typing()
    } else if bridge::usable() {
        input::interaction_active()
    } else {
        !crate::telemetry::paused() && input::interaction_key_down()
    }
}

/// Whether `keybind`'s key counts now: [`counts`], but the backpack's quick places' are with Shift held, if with any,
/// and the game's in its menus (it answers there with 1 to 4), and the speakers' while they're placed.
fn key_counts(keybind: Keybind, with_held: bool) -> bool {
    if keybind.quick().is_none() {
        return counts(with_held);
    }
    counts(false)
        && !crate::telemetry::paused()
        && !crate::speaker_place::takes(0x31)
        && (!with_held
            || !input::interaction_key_down()
                && (input::key_down(vk(VK_LSHIFT)) || input::key_down(vk(VK_RSHIFT))))
}

/// Whether the game is kept from `key` (a virtual-key code; the generic Shift, Ctrl and Alt stand for both
/// sides) now: a keyboard key bound whose binding counts.
pub fn taken(key: u32) -> bool {
    let Some(bridge) = bridge::get() else { return false };
    let sides = sides(key);
    Keybind::ALL.into_iter().any(|kb| {
        keybind_of(bridge.host.keybind_slot(kb).load(Ordering::Acquire))
            .is_some_and(|(bound, held)| !is_mouse_button(bound) && sides.contains(&bound) && key_counts(kb, held))
    })
}

/// The keys `key` stands for: both sides for the generic Shift, Ctrl and Alt, else itself.
fn sides(key: u32) -> [u32; 2] {
    match key {
        k if k == vk(VK_SHIFT) => [vk(VK_LSHIFT), vk(VK_RSHIFT)],
        k if k == vk(VK_CONTROL) => [vk(VK_LCONTROL), vk(VK_RCONTROL)],
        k if k == vk(VK_MENU) => [vk(VK_LMENU), vk(VK_RMENU)],
        k => [k, k],
    }
}

/// The side of a key message's Shift, Ctrl or Alt (its `wParam` is the generic one), from its `lParam`:
/// right Ctrl and Alt are extended keys, right Shift has its own scan code. The number pad's keys with Num Lock off
/// (Windows sends them as Home, the arrows, End...; not extended, as the arrows' own keys are) as the number pad's
/// (owner 2026-12-06: a keybind on the number pad wasn't taken). Any other key as it is.
pub fn sided(key: u32, lparam: isize) -> u32 {
    let extended = (lparam >> 24) & 1 != 0;
    let scancode = (lparam >> 16) & 0xff;
    match key {
        k if k == vk(VK_SHIFT) => vk(if scancode == 0x36 { VK_RSHIFT } else { VK_LSHIFT }),
        k if k == vk(VK_CONTROL) => vk(if extended { VK_RCONTROL } else { VK_LCONTROL }),
        k if k == vk(VK_MENU) => vk(if extended { VK_RMENU } else { VK_LMENU }),
        k if !extended => numpad_of(k).unwrap_or(k),
        k => k,
    }
}

/// The number pad's key (`VK_NUMPAD0` to 9, its decimal point) a key is with Num Lock off, if it's one of those.
pub fn numpad_of(key: u32) -> Option<u32> {
    Some(match key {
        0x2d => 0x60, // Insert: 0
        0x23 => 0x61, // End: 1
        0x28 => 0x62, // Down: 2
        0x22 => 0x63, // Page Down: 3
        0x25 => 0x64, // Left: 4
        0x0c => 0x65, // Clear: 5
        0x27 => 0x66, // Right: 6
        0x24 => 0x67, // Home: 7
        0x26 => 0x68, // Up: 8
        0x21 => 0x69, // Page Up: 9
        0x2e => 0x6e, // Delete: the decimal point
        _ => return None,
    })
}

/// Whether the number pad's key `key` is one (with Num Lock on or off).
pub fn is_numpad(key: u32) -> bool {
    (0x60..=0x69).contains(&key) || key == 0x6e
}

fn vk(key: VIRTUAL_KEY) -> u32 {
    u32::from(key.0)
}

/// Mouse buttons' virtual-key codes: left, right, (cancel,) middle, back, forward.
fn is_mouse_button(key: u32) -> bool {
    (1..=vk(VK_XBUTTON2)).contains(&key) && key != 3
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_messages_shift_ctrl_and_alt_get_their_side() {
        // Right Alt (AltGr) and right Ctrl are extended keys.
        assert_eq!(sided(0x12, 1 << 24 | 0x38 << 16), 0xa5);
        assert_eq!(sided(0x12, 0x38 << 16), 0xa4);
        assert_eq!(sided(0x11, 1 << 24 | 0x1d << 16), 0xa3);
        assert_eq!(sided(0x10, 0x36 << 16), 0xa1);
        assert_eq!(sided(0x10, 0x2a << 16), 0xa0);
        // Any other key as it is.
        assert_eq!(sided(0x31, 0x02 << 16), 0x31);
        // The number pad with Num Lock off (not extended) is the number pad's; the arrows' own keys (extended) aren't.
        assert_eq!(sided(0x23, 0x4f << 16), 0x61);
        assert_eq!(sided(0x26, 0x48 << 16), 0x68);
        assert_eq!(sided(0x26, 1 << 24 | 0x48 << 16), 0x26);
        assert_eq!(sided(0x2e, 0x53 << 16), 0x6e);
    }

    #[test]
    fn the_generic_modifiers_stand_for_both_sides() {
        assert_eq!(sides(0x11), [0xa2, 0xa3]);
        assert_eq!(sides(0x31), [0x31, 0x31]);
    }

    #[test]
    fn tells_mouse_buttons_from_keys() {
        assert!(is_mouse_button(0x05) && is_mouse_button(0x06) && is_mouse_button(0x04));
        assert!(!is_mouse_button(0x03) && !is_mouse_button(0x31) && !is_mouse_button(0xa4));
    }
}
