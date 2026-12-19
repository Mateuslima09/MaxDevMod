//! Input, pointer, typing, keybind, character defaults, and semantic truck-command contracts shared across processes.

use std::sync::atomic::{AtomicI32, AtomicU32};

use crate::seqlock::KeyQueue;

/// Mouse input taken away from the game while the player holds the interaction key (written by the plugin).
#[repr(C)]
pub struct PointerBlock {
    /// 1 while the interaction key is held: the game sees no mouse or keyboard input, WestPlay gets the mouse.
    pub active: AtomicU32,
    /// Movement (DirectInput counts, x right, y down) and wheel since the app last took them: the plugin
    /// adds, the app swaps them with 0.
    pub dx: AtomicI32,
    pub dy: AtomicI32,
    pub wheel: AtomicI32,
    /// Held mouse buttons: bit 0 left, bit 1 right, bit 2 middle.
    pub buttons: AtomicU32,
}

impl PointerBlock {
    pub const LEFT: u32 = 1;
    pub const RIGHT: u32 = 2;
    pub const MIDDLE: u32 = 4;
}

/// The Modo Personagem's mouse speeds while walking, in percent: the least, the most, and where it starts.
pub const CHARACTER_SENSITIVITY: (u32, u32, u32) = (10, 200, 50);

/// The Modo Personagem's key getting out and back in, if the player chose none: F8.
pub const CHARACTER_KEY: u32 = 0x77;

/// The Modo Personagem's key switching 1st and 3rd person camera on foot, if the player chose none: V.
pub const CHARACTER_CAMERA_KEY: u32 = 0x56;

/// Packs the Modo Personagem's walk key (bits 0..8) and camera-switch key (bits 8..16) into `HostBlock::character_key`
/// without changing the shared-memory layout.
pub fn pack_character_keys(walk_key: u32, camera_key: u32) -> u32 {
    (walk_key & 0xff) | ((camera_key & 0xff) << 8)
}

/// Extracts the walk key (F8 by default) from `HostBlock::character_key`.
pub fn character_walk_key(packed: u32) -> u32 {
    packed & 0xff
}

/// Extracts the on-foot camera-switch key (V by default) from `HostBlock::character_key`.
pub fn character_camera_key(packed: u32) -> u32 {
    (packed >> 8) & 0xff
}

/// The people the player can walk as: WestPlay's own (owner 2026-11-05: "the game's old ones can go"), each by the
/// mover walking as them (`westplay_setup::own_character::PEOPLE`: the tattooed man, `wt_`, the woman, `wm_`, and the cowboy, `wc_`), in the
/// order the companion shows their pictures, the first the default. In WestPlay's mod only when their files are on
/// the PC: without them, [`CHARACTER_GAME_PERSON`] walks instead.
pub const CHARACTER_PEOPLE: [&str; 7] = ["wt_walk", "wm_walk", "wc_walk", "wh_walk", "wg_walk", "wo_walk", "wx_walk"];
pub const CHARACTER_PERSON: usize = 0;
/// A person of the game's own (the man `m_vanilla_ice_01`, in ETS2 and ATS), walking when the chosen one's files
/// aren't on the PC.
pub const CHARACTER_GAME_PERSON: &str = "m_walk_06";

/// The truck's commands the phone gives (owner 2026-11-02: "open the window, lower the truck, the suspension"):
/// the game's own controls ("mixes") by name, which its semantical inputs drive with no binding (SDK
/// `SCS_INPUT_DEVICE_TYPE_semantical`; `semantical.<name>` in each mix of a profile's `controls.sii`). Their order
/// is their bit in `HostBlock::truck_commands`.
pub const TRUCK_COMMANDS: &[&str] = &[
    "lwinopen",
    "lwinclose",
    "rwinopen",
    "rwinclose",
    "frontsuspup",
    "frontsuspdwn",
    "rearsuspup",
    "rearsuspdwn",
    "suspreset",
    "liftaxle",
    "beacon",
    "flasher4way",
    "horn",
    "airhorn",
    "cabinlight",
    "parkingbrake",
    "wipers",
    "attach",
    // The Services app's: the game's services window (F7: towing, the nearest service), and parking itself.
    "services",
    "quickpark",
    // The ignition (owner 2026-11-11): the key's first turn (the electrics on), the start (held, as the key is),
    // and off.
    "ignitionon",
    "ignitionstrt",
    "ignitionoff",
    // The trailer's suspension (owner 2026-11-18: the phone's Suspensão app), up and down.
    "trlrsuspup",
    "trlrsuspdwn",
    // The phone wheel's gear buttons (owner 2026-11-19: "engatar a marcha para frente e para trás"): drive, reverse
    // and neutral, as the game's own automatic box's controls.
    "geardrive",
    "gearreverse",
    "gear0",
    // The phone wheel's other buttons (owner 2026-11-20): the blinkers, the headlights (the game's switch, round its
    // positions) and high beams, the camera put back where it belongs, and the camera following the steering.
    "lblinker",
    "rblinker",
    "light",
    "hblight",
    "camreset",
    "looksteer",
    // Cycles the truck's built-in dashboard GPS map zoom (owner 2026-11-22: zoom button on Dashboard GameMapHole).
    "dashmapzoom",
    // Headlights app direct controls: direct light switch positions, high-beam flash (lighthorn), and F4 lights panel.
    "lightoff",
    "lightpark",
    "lighton",
    "lighthorn",
    "adj_lights",
];

const _: () = assert!(TRUCK_COMMANDS.len() <= 64);

/// A truck command's bit in `HostBlock::truck_commands`, by its name (`None`: none of [`TRUCK_COMMANDS`]).
pub fn truck_command_bit(name: &str) -> Option<u64> {
    TRUCK_COMMANDS.iter().position(|command| *command == name).map(|index| 1 << index)
}

/// What WestPlay does from the game by a key of the player's choosing (the app's settings).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum Keybind {
    VolumeUp = 0,
    VolumeDown = 1,
    PlayPause = 2,
    /// Takes the phone out, or puts it away.
    Phone = 3,
    /// Takes the phone out on its Personagem app, to choose who walks without leaving the game (owner 2026-11-07).
    Character = 4,
    /// Hides the key hints bar over the game, or shows it again (the plugin's own: owner 2026-11-07, "the key
    /// that hides the bar, on the bar").
    Hints = 5,
    /// Emergency rough-road suspension trigger: immediately lifts into rough-road mode and automatically lowers back
    /// once smooth pavement is detected (owner 2026-11-22).
    RoughRoad = 6,
    /// Opens or closes the driver's backpack (and cabin glovebox while inside the truck; owner 2026-12-08).
    Backpack = 7,
}

impl Keybind {
    pub const ALL: [Keybind; KEYBIND_COUNT] = [
        Keybind::VolumeUp,
        Keybind::VolumeDown,
        Keybind::PlayPause,
        Keybind::Phone,
        Keybind::Character,
        Keybind::Hints,
        Keybind::RoughRoad,
        Keybind::Backpack,
    ];
}

pub const KEYBIND_COUNT: usize = 8;

/// A keybind as the bridge carries it: its key's virtual-key code, and whether it's pressed while holding the
/// interaction key (using the screen) rather than alone.
pub fn keybind_value(key: u32, with_interaction_key: bool) -> u32 {
    (key & 0xffff) | (u32::from(with_interaction_key) << 16)
}

/// A keybind's key and whether it's with the interaction key, from [`keybind_value`] (`None`: none set).
pub fn keybind_of(value: u32) -> Option<(u32, bool)> {
    let key = value & 0xffff;
    (key != 0).then_some((key, value & (1 << 16) != 0))
}

/// Typing on the player's own keyboard into the WestPlay text field selected: the app says which selection
/// (the page's), the plugin whether it types into it and what was typed. It types while the truck stands
/// still, from a selection made then; once the truck moves the keys are the game's again until the player
/// selects a field anew (W, the throttle, must never type a "w" at a red light).
#[repr(C)]
pub struct TypingBlock {
    /// The app: the field selection, a number that changes with every selection (0: no field selected).
    pub selection: AtomicU32,
    /// The plugin: a [`TypingState`] code.
    pub state: AtomicU32,
    /// The plugin: what was typed, oldest first: characters (Unicode scalar values) and [`TypedKey`] codes.
    pub keys: KeyQueue<64>,
}

/// Whether the player's keyboard types into the selected field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum TypingState {
    /// No field selected: the keys are the game's.
    Off = 0,
    /// The keys type into the field (none reach the game but the few that stay its own: F-keys, Print
    /// Screen, Windows).
    Typing = 1,
    /// A field is selected but the keys are the game's: the truck moved, or it was selected while moving.
    Paused = 2,
}

impl TypingState {
    pub fn from_code(code: u32) -> Self {
        match code {
            1 => Self::Typing,
            2 => Self::Paused,
            _ => Self::Off,
        }
    }
}

/// Keys typed that aren't characters, as queued (above any Unicode scalar value).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum TypedKey {
    Backspace = 0x8000_0001,
    /// Ctrl+Backspace: the word before.
    WordBackspace = 0x8000_0002,
    Enter = 0x8000_0003,
    Escape = 0x8000_0004,
    /// Ctrl+V: the app pastes what the PC's clipboard holds.
    Paste = 0x8000_0005,
}

impl TypedKey {
    pub fn from_code(code: u32) -> Option<Self> {
        [Self::Backspace, Self::WordBackspace, Self::Enter, Self::Escape, Self::Paste]
            .into_iter()
            .find(|key| *key as u32 == code)
    }
}

/// Left Alt (`VK_LMENU`): the interaction key until the app says otherwise. The game binds no Alt by default.
pub const DEFAULT_INTERACTION_KEY: u32 = 0xa4;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_keybind_carries_its_key_and_whether_its_with_the_interaction_key() {
        assert_eq!(keybind_of(keybind_value(0x31, true)), Some((0x31, true)));
        assert_eq!(keybind_of(keybind_value(0x05, false)), Some((0x05, false)));
        // Nothing set yet: none.
        assert_eq!(keybind_of(0), None);
    }
}
