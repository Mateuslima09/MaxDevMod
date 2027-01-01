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

/// The Modo Personagem's key opening the wheel of gestures on foot, if the player chose none: G.
pub const CHARACTER_GESTURE_KEY: u32 = 0x47;

/// Packs the Modo Personagem's walk key (bits 0..8), camera-switch key (bits 8..16) and gestures' key (16..24) into `HostBlock::character_key`
/// without changing the shared-memory layout.
pub fn pack_character_keys(walk_key: u32, camera_key: u32, gesture_key: u32) -> u32 {
    (walk_key & 0xff) | ((camera_key & 0xff) << 8) | ((gesture_key & 0xff) << 16)
}

/// Extracts the walk key (F8 by default) from `HostBlock::character_key`.
pub fn character_walk_key(packed: u32) -> u32 {
    packed & 0xff
}

/// Extracts the on-foot camera-switch key (V by default) from `HostBlock::character_key`.
pub fn character_camera_key(packed: u32) -> u32 {
    (packed >> 8) & 0xff
}

/// Extracts the key of the wheel of gestures (G by default) from `HostBlock::character_key`.
pub fn character_gesture_key(packed: u32) -> u32 {
    (packed >> 16) & 0xff
}

/// The people the player can walk as: WestPlay's own (owner 2026-11-05: "the game's old ones can go"), each by the
/// mover walking as them (`westplay_setup::own_character::PEOPLE`: the tattooed man, `wt_`, the woman, `wm_`, and the cowboy, `wc_`), in the
/// order the companion shows their pictures, the first the default. In WestPlay's mod only when their files are on
/// the PC: without them, [`CHARACTER_GAME_PERSON`] walks instead.
pub const CHARACTER_PEOPLE: [&str; 8] = ["wt_walk", "wm_walk", "wc_walk", "wh_walk", "wg_walk", "wo_walk", "wx_walk", "wb_walk"];
pub const CHARACTER_PERSON: usize = 0;
/// Each one's files: their prefix, and their folder in `model/westplay`.
pub const CHARACTER_FOLDERS: [(&str, &str); 8] = [
    ("wt", "tatuado"),
    ("wm", "woman"),
    ("wc", "cowboy"),
    ("wh", "chapeu"),
    ("wg", "gordinho"),
    ("wo", "obra"),
    ("wx", "maxdevmod"),
    ("wb", "base"),
];
/// A person of the game's own (the man `m_vanilla_ice_01`, in ETS2 and ATS), walking when the chosen one's files
/// aren't on the PC.
pub const CHARACTER_GAME_PERSON: &str = "m_walk_06";

/// The person in [`CHARACTER_PEOPLE`] with pieces to choose (owner 2026-12-25, the Launcher's "Personalizar").
pub const CHARACTER_DRESSED: usize = 7;

/// What that person wears. The model has every piece; which ones show is a variant of it ([`Outfit::variant`]) and their
/// colours a look ([`Outfit::look`]), each named after this (`tools/personagem/base/16_aparencias.js` writes them).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Outfit {
    /// 0 bald, 1 cropped, 2 hair, 3 hat, 4 straw hat, 5 trucker cap, 6 cap, 7 wide felt hat (these over cropped hair).
    pub head: u8,
    /// 0 none, 1 stubble, 2 short, 3 full, 4 goatee, 5 moustache.
    pub beard: u8,
    /// 0 none, 1 sports, 2 metal, 3 square.
    pub glasses: u8,
    /// 0 none, 1 long sleeves, 2 the football one, 3 the flowered one, 4 the hoodie, 5 it with the hood up (over no hat).
    /// The hoodie shows no chain and is never over bare legs: that keeps the variants in 16 bits.
    pub shirt: u8,
    /// 0 none, 1 the old one, 2 steel. Not with long sleeves: they go over the wrist.
    pub watch: u8,
    /// 0 none, 1 trousers, 2 shorts.
    pub trousers: u8,
    /// 0 none, 1 trainers, 2 boots, 3 slides.
    pub shoes: u8,
    /// 0 none, 1 thick, 2 thin with a cross.
    pub chain: u8,
    /// 0-2 the tones, 3-5 the same ones tattooed.
    pub skin: u8,
    /// The long-sleeved shirt's, or the hoodie's.
    pub shirt_color: u8,
    /// The trousers' and the shorts'.
    pub trousers_color: u8,
    /// Any hat's or cap's.
    pub hat_color: u8,
    /// The trainers', the boots' or the slides'.
    pub shoes_color: u8,
    /// The sports glasses'.
    pub glasses_color: u8,
    /// The hair's and the beard's: brown, black, blond, ginger, grey.
    pub hair_color: u8,
}

impl Outfit {
    /// How many of each there are, in the order they're packed: head (with the hat's colour), beard, glasses (with the sports ones'
    /// colour), shirt (with its colour or the watch), legs (with their colour), feet (with their colour), chain, skin, the hair's colour. [`person_word`] has room for 28 bits.
    const COUNTS: [u32; 9] = [18, 6, 10, 22, 11, 9, 3, 6, 5];

    /// The hoodie, its hood down or up.
    const fn hooded(self) -> bool {
        self.shirt >= 4
    }

    /// In 28 bits, never 0 (none chosen: the model's own look). Each colour goes with the piece that has it.
    pub fn pack(self) -> u32 {
        // 0-2 no hat, 3-17 each hat in each colour.
        let head = match self.head {
            0..=2 => self.head,
            hat => hat.min(7) * 3 - 6 + self.hat_color.min(2),
        };
        // 0 none, 1-7 the sports ones in each colour, 8 metal, 9 square.
        let glasses = match self.glasses {
            0 => 0,
            1 => 1 + self.glasses_color.min(6),
            other => 6 + other.min(3),
        };
        // 0-2 no shirt, with each watch; 3-7 long sleeves, which have none, in each colour; 8-10 and 11-13 the others; 14-17
        // the hoodie in each colour, 18-21 with its hood up.
        let shirt = match self.shirt {
            0 => self.watch.min(2),
            1 => 3 + self.shirt_color.min(4),
            4 => 14 + self.shirt_color.min(3),
            5.. => 18 + self.shirt_color.min(3),
            short => 2 + short.min(3) * 3 + self.watch.min(2),
        };
        // 0 none, 1-3 trousers, 4-10 shorts.
        let legs = match self.trousers {
            0 => 0,
            1 => 1 + self.trousers_color.min(2),
            _ => 4 + self.trousers_color.min(6),
        };
        // 0 none, 1-3 trainers, 4-5 boots, 6-8 slides.
        let feet = match self.shoes {
            0 => 0,
            1 => 1 + self.shoes_color.min(2),
            2 => 4 + self.shoes_color.min(1),
            _ => 6 + self.shoes_color.min(2),
        };
        let digits = [head, self.beard, glasses, shirt, legs, feet, self.chain, self.skin, self.hair_color];
        let digits = digits.into_iter().zip(Self::COUNTS);
        1 + digits.rev().fold(0, |all, (digit, count)| all * count + u32::from(digit).min(count - 1))
    }

    /// From `packed` (another player's too): `None` if none was chosen, or not one there is.
    pub fn unpack(packed: u32) -> Option<Self> {
        let mut rest = packed.checked_sub(1)?;
        let mut digits = [0u8; 9];
        for (digit, count) in digits.iter_mut().zip(Self::COUNTS) {
            *digit = (rest % count) as u8;
            rest /= count;
        }
        let [head, beard, glasses, shirt, legs, feet, chain, skin, hair_color] = digits;
        let (head, hat_color) = match head {
            0..=2 => (head, 0),
            hat => (hat / 3 + 2, hat % 3),
        };
        let (glasses, glasses_color) = match glasses {
            0 => (0, 0),
            1..=7 => (1, glasses - 1),
            other => (other - 6, 0),
        };
        let (shirt, watch, shirt_color) = match shirt {
            0..=2 => (0, shirt, 0),
            3..=7 => (1, 0, shirt - 3),
            14..=17 => (4, 0, shirt - 14),
            18.. => (5, 0, shirt - 18),
            short => (2 + (short - 8) / 3, (short - 8) % 3, 0),
        };
        let (trousers, trousers_color) = match legs {
            0 => (0, 0),
            1..=3 => (1, legs - 1),
            shorts => (2, shorts - 4),
        };
        let (shoes, shoes_color) = match feet {
            0 => (0, 0),
            1..=3 => (1, feet - 1),
            4 | 5 => (2, feet - 4),
            slides => (3, slides - 6),
        };
        (rest == 0).then_some(Self {
            head,
            beard,
            glasses,
            shirt,
            watch,
            trousers,
            shoes,
            chain,
            skin,
            shirt_color,
            trousers_color,
            hat_color,
            shoes_color,
            glasses_color,
            hair_color,
        })
    }

    /// The model's variant showing its pieces, as the game names one (a [`token`]); the `headless` models have none of the
    /// head's.
    pub fn variant(self, headless: bool) -> u64 {
        // Long sleeves have no watch: 0-2 without a shirt, 3 them, 4-6 and 7-9 the short-sleeved ones, 10 and 11 the hoodie.
        let shirt = match self.shirt {
            0 => self.watch,
            1 => 3,
            4 => 10,
            5.. => 11,
            short => short * 3 - 2 + self.watch,
        };
        // Boots aren't worn over bare legs: the game's models count their variants in 16 bits, and this keeps them there.
        // The hoodie is worn with trousers or shorts and hides the chain, and its hood up goes over no hat, for the same reason.
        let trousers = if self.hooded() { self.trousers.max(1) } else { self.trousers };
        let shoes = if trousers == 0 && self.shoes == 2 { 0 } else { self.shoes };
        let chain = if self.hooded() { 0 } else { self.chain };
        let head = if self.shirt >= 5 && self.head > 2 { 1 } else { self.head };
        let digits = [head, self.beard, self.glasses, shirt, trousers, shoes, chain];
        named('p', &digits[if headless { 3 } else { 0 }..])
    }

    /// The model's look with its colours; the `headless` models have no hair, so one colour of it.
    pub fn look(self, headless: bool) -> u64 {
        let hair = if headless { 0 } else { self.hair_color };
        // One mix isn't in the models, which keeps their looks in 16 bits too: with it the hat has its first colour.
        let hat = if (hair, self.glasses_color, self.hat_color) == (4, 6, 2) { 0 } else { self.hat_color };
        named('c', &[self.skin, self.shirt_color, self.trousers_color, hat, self.shoes_color, self.glasses_color, hair])
    }
}

/// Who walks (`person`: under 14, or with [`crate::AVATAR_FINDS_GROUND`]) and what they wear ([`Outfit::pack`], or 0) in one word:
/// the outfit from bit 8 on, its next three bits in bits 4 to 6, and its last one said by the person's own: only the one with
/// pieces wears anything, [`CHARACTER_DRESSED`] or, counted from 1, the next, which are then 7 more than they are.
pub const fn person_word(person: u32, outfit: u32) -> u32 {
    let person = person & 0x8f;
    let last = if outfit >> 27 & 1 == 1 && person & 0xf >= FIRST_DRESSED { 7 } else { 0 };
    (person + last) | (outfit >> 24 & 7) << 4 | outfit << 8
}
const FIRST_DRESSED: u32 = CHARACTER_DRESSED as u32;

/// The outfit in a [`person_word`].
pub const fn outfit_in(word: u32) -> u32 {
    let last = if word & 0xf >= FIRST_DRESSED + 7 { 1 } else { 0 };
    word >> 8 | (word >> 4 & 7) << 24 | last << 27
}

/// The person in a [`person_word`], as given.
pub const fn person_in(word: u32) -> u32 {
    if word & 0xf >= FIRST_DRESSED + 7 { (word & 0x8f) - 7 } else { word & 0x8f }
}

/// A letter and a digit for each place (after 9, a letter).
fn named(first: char, digits: &[u8]) -> u64 {
    token(&std::iter::once(first).chain(digits.iter().map(|&d| char::from_digit(u32::from(d.min(35)), 36).unwrap_or('0'))).collect::<String>())
}

/// A name as the game packs one of up to 12 characters (digits, small letters and `_`; anything else counts as an end).
pub fn token(name: &str) -> u64 {
    name.bytes().rev().fold(0u64, |all, c| {
        let digit = match c {
            b'0'..=b'9' => c - b'0' + 1,
            b'a'..=b'z' => c - b'a' + 11,
            b'_' => 37,
            _ => 0,
        };
        all.wrapping_mul(38).wrapping_add(u64::from(digit))
    })
}

#[cfg(test)]
mod outfit_tests {
    use super::*;

    #[test]
    fn an_outfit_comes_back_from_its_bits() {
        let all: u32 = Outfit::COUNTS.iter().product();
        assert!(all < 1 << 28, "it goes in 28 bits");
        // A step with no common factor: every digit takes all its values.
        for packed in (1..=all).step_by(65_537).chain([all]) {
            let outfit = Outfit::unpack(packed).unwrap();
            assert_eq!(outfit.pack(), packed, "{outfit:?}");
            assert!(outfit.shirt != 1 || outfit.watch == 0, "{outfit:?}");
            assert!(outfit.shirt < 4 || outfit.watch == 0, "{outfit:?}");
            for person in [7, 8, 7 | crate::AVATAR_FINDS_GROUND] {
                let word = person_word(person, packed);
                assert_eq!((person_in(word), outfit_in(word)), (person, packed));
            }
        }
        // The others wear nothing of theirs.
        for person in (0..=8).chain((0..8).map(|p| p | crate::AVATAR_FINDS_GROUND)) {
            assert_eq!((person_in(person_word(person, 0)), outfit_in(person_word(person, 0))), (person, 0));
        }
        assert_eq!(Outfit::unpack(0), None);
        assert_eq!(Outfit::unpack(all + 1), None);
    }

    #[test]
    fn each_outfit_names_its_pieces_and_its_colours() {
        // Every mix of pieces, whatever its colours: as many as the models have (but for "default"), under 16 bits.
        let mut mixes = Vec::new();
        for at in 0..8 * 6 * 4 * 6 * 3 * 3 * 4 * 3 {
            let mut rest = at;
            let mut next = |count: u32| {
                let digit = (rest % count) as u8;
                rest /= count;
                digit
            };
            let (head, beard, glasses, shirt) = (next(8), next(6), next(4), next(6));
            let (watch, trousers, shoes, chain) = (next(3), next(3), next(4), next(3));
            let watch = if matches!(shirt, 1 | 4 | 5) { 0 } else { watch };
            mixes.push(Outfit { head, beard, glasses, shirt, watch, trousers, shoes, chain, ..Default::default() });
        }
        let names = |headless| mixes.iter().map(|o| o.variant(headless)).collect::<std::collections::HashSet<_>>().len();
        assert_eq!((names(false), names(true)), (65_472, 346));
        // And every mix of colours.
        let mut looks = std::collections::HashSet::new();
        for at in 0..6 * 5 * 7 * 3 * 3 * 7 * 5 {
            let digit = |per: u32, count: u32| (at / per % count) as u8;
            let colours = Outfit {
                skin: digit(1, 6),
                shirt_color: digit(6, 5),
                trousers_color: digit(30, 7),
                hat_color: digit(210, 3),
                shoes_color: digit(630, 3),
                glasses_color: digit(1890, 7),
                hair_color: digit(13_230, 5),
                ..Default::default()
            };
            looks.insert(colours.look(false));
        }
        assert_eq!(looks.len(), 65_520);
        let worn = Outfit {
            head: 5,
            beard: 1,
            glasses: 2,
            shirt: 2,
            watch: 2,
            trousers: 2,
            shoes: 3,
            chain: 1,
            trousers_color: 6,
            ..Default::default()
        };
        assert_eq!(worn.variant(false), token("p5126231"));
        assert_eq!(worn.variant(true), token("p6231"));
        assert_eq!(worn.look(false), token("c0060000"));
        let hooded = Outfit { head: 4, shirt: 5, trousers: 0, watch: 0, shirt_color: 3, hair_color: 2, ..worn };
        assert_eq!((hooded.variant(false), hooded.variant(true)), (token("p112b130"), token("pb130")));
        assert_eq!((hooded.look(false), hooded.look(true)), (token("c0360002"), token("c0360000")));
        assert_eq!(Outfit::unpack(worn.pack()), Some(worn));
        // A colour of a piece that isn't worn isn't kept: the same person, the same number.
        assert_eq!(Outfit { shirt_color: 4, glasses_color: 3, ..worn }.pack(), worn.pack());
    }

    #[test]
    fn a_name_is_packed_as_the_game_does() {
        // As in the converted model ("default", its only look).
        assert_eq!(token("default"), 0x15_73c3_e700);
    }
}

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
    /// Hides the driver's needs' rings, or shows them again (owner 2026-12-28).
    Needs = 8,
    /// Marks the convenience store where the player stands (owner 2026-12-29: "I see the door: Alt+E there and the shop
    /// is there"); the plugin's own (`character/shop.rs`).
    Shop = 9,
    /// Has what's in the backpack's four quick places, with no need to open it (owner 2026-12-29).
    Quick1 = 10,
    Quick2 = 11,
    Quick3 = 12,
    Quick4 = 13,
    /// Marks the fuel pump by the player (owner 2026-12-30); the plugin's own (`character/pump_marks.rs`).
    Pump = 14,
    /// Marks the hotel where the player stands (owner 2026-12-31: "Alt H, Hotel"); the plugin's own (`character/hotel.rs`).
    Hotel = 15,
}

impl Keybind {
    pub const QUICK: [Keybind; 4] = [Keybind::Quick1, Keybind::Quick2, Keybind::Quick3, Keybind::Quick4];

    /// Which of the backpack's quick places it's for. The key held for these is Shift, not the interaction key.
    pub fn quick(self) -> Option<usize> {
        Self::QUICK.iter().position(|q| *q == self)
    }

    pub const ALL: [Keybind; KEYBIND_COUNT] = [
        Keybind::VolumeUp,
        Keybind::VolumeDown,
        Keybind::PlayPause,
        Keybind::Phone,
        Keybind::Character,
        Keybind::Hints,
        Keybind::RoughRoad,
        Keybind::Backpack,
        Keybind::Needs,
        Keybind::Shop,
        Keybind::Quick1,
        Keybind::Quick2,
        Keybind::Quick3,
        Keybind::Quick4,
        Keybind::Pump,
        Keybind::Hotel,
    ];
}

pub const KEYBIND_COUNT: usize = 16;

/// A keybind as the bridge carries it: its key's virtual-key code, and whether it's pressed while holding the
/// interaction key (using the screen; Shift for [`Keybind::QUICK`]) rather than alone.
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
