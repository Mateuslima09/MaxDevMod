//! Shared-memory [`Bridge`] layout (`WPB7` v74) and Windows file-mapping lifecycle ([`BridgeMapping`]).

use std::sync::atomic::{AtomicI32, AtomicU32, AtomicU64, Ordering};

use windows::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE};
use windows::Win32::System::Memory::{
    CreateFileMappingW, FILE_MAP_ALL_ACCESS, MEMORY_MAPPED_VIEW_ADDRESS, MapViewOfFile, PAGE_READWRITE, UnmapViewOfFile,
};
use windows::core::HSTRING;

use crate::cab_speakers::SpeakerDots;
use crate::economy::{BankBlock, FleetBlock, FuelBill, JobMarketBlock, MoneyEvents, RouteBlock};
use crate::input::{KEYBIND_COUNT, Keybind, PointerBlock, TypingBlock};
use crate::seqlock::{Plain, SeqLock};
use crate::telemetry::{JobInfo, Nearby, Telemetry, TruckInfo};

/// The bridge's name: its version in it, so an app and a plugin of different versions never share one (a
/// bridge is laid out as whichever opened it first; one of another version, still held by a game or an app,
/// would keep its layout until both are gone). [`BridgeMapping::matches`] still guards it.
pub fn bridge_name() -> String {
    format!("Local\\MaxDevMod.Bridge.v{BRIDGE_VERSION}")
}
pub const BRIDGE_MAGIC: u32 = u32::from_le_bytes(*b"WPB7");
pub const BRIDGE_VERSION: u32 = 89;

#[repr(C)]
pub struct Bridge {
    pub magic: AtomicU32,
    pub version: AtomicU32,
    pub plugin: PluginBlock,
    pub host: HostBlock,
    pub route: RouteBlock,
    pub typing: TypingBlock,
    pub job_market: JobMarketBlock,
    pub bank: BankBlock,
    pub fleet: FleetBlock,
}

/// Written by the game plugin.
#[repr(C)]
pub struct PluginBlock {
    pub pid: AtomicU32,
    /// Incremented on every presented game frame.
    pub heartbeat: AtomicU64,
    /// LUID of the GPU the game renders on; the app must create its frame texture on the same adapter.
    pub adapter_luid_low: AtomicU32,
    pub adapter_luid_high: AtomicI32,
    /// Layout of the most recently drawn WestPlay screen: its index in [`crate::screen_layouts`] plus one, or 0
    /// when none has been drawn yet.
    pub screen_layout: AtomicU32,
    /// Game frame (`heartbeat` value) in which a WestPlay screen was last drawn.
    pub screen_frame: AtomicU64,
    /// Game frame in which the cab's mark ([`crate::CAB_MARK_WIDTH`]) was last drawn: the camera in the cab then.
    pub cab_frame: AtomicU64,
    /// Whether the truck the player is in is one WestPlay shows in, as the plugin last saw ([`crate::TRUCK_SUPPORTED`],
    /// [`crate::TRUCK_UNSUPPORTED`]; 0: not known yet, since the truck changed).
    pub truck_supported: AtomicU32,
    pub telemetry: SeqLock<Telemetry>,
    /// The truck the player is driving (empty strings when there is none).
    pub truck: SeqLock<TruckInfo>,
    /// The player's job (`active` false when there is none).
    pub job: SeqLock<JobInfo>,
    /// Mouse input for the WestPlay screen while the player holds the interaction key.
    pub pointer: PointerBlock,
    /// Under TruckersMP: the players around the player, from TruckersMP's SDK (the plugin's `truckersmp`).
    pub nearby: SeqLock<Nearby>,
    /// Each [`Keybind`]'s presses so far (first 6): kept at fixed size 6 so existing shared-memory offsets never shift.
    pub keybind_presses: [AtomicU32; 6],
    /// The money the game moved as the player played (the SDK's gameplay events), for the phone's Nupay.
    pub money: SeqLock<MoneyEvents>,
    /// The mouse's speed while walking (Modo Personagem), in percent, as the player set it in the game (`-` and
    /// `=` while walking): the app takes it into its settings (and sets it back to 0). 0: nothing new.
    pub character_sensitivity: AtomicU32,
    /// 1 while the player is on foot (Modo Personagem: walking, getting out, climbing in), 0 in the cab: the truck's
    /// music then comes muffled, the camera outside the cab, whether or not its cab was seen drawn first (owner
    /// 2026-11-06: on foot, skipping a song, it came clear; the app had started with the player already out).
    pub on_foot: AtomicU32,
    /// The paper the player asked for at the clerk by the trailer ([`crate::NOTE_PICKUP`], [`crate::NOTE_DELIVERY`]; 0: none):
    /// the app shows it to sign ([`crate::PHONE_PAPER`]) until the plugin takes it back.
    pub note_wanted: AtomicU32,
    /// The fuel the player filled by hand, to pay at the pump's attendant ([`FuelBill`]; its `id` 0: none asked):
    /// the app shows it on the phone's Nupay to pay ([`crate::PHONE_PAPER`]) until the plugin takes it back.
    pub fuel_bill: SeqLock<FuelBill>,
    /// The fuel filled by hand and still owed to the pump's attendant (its `id` 0: nothing owed), as soon as it's
    /// owed: the app tells it on the phone (owner 2026-11-20: "there's no message saying you have to pay").
    pub fuel_owed: SeqLock<FuelBill>,
    /// Presses of `Keybind::RoughRoad` (appended at end to preserve shared-memory layout compatibility).
    pub rough_road_presses: AtomicU32,
    /// Live 3D dirt status (Phase 4): bits 0..8 truck pct (0..100), bits 8..16 trailer pct (0..100),
    /// bit 16 = at gas station (stopped), bit 17 = washing in progress.
    pub dirt_state: AtomicU32,
    /// Live truck cab window opening published by the plugin (`cab_windows.rs`):
    /// packed by [`crate::pack_windows_open`] (left & right window `0.0..=1.0`, `bit 31 = 1` when valid).
    pub windows_open: AtomicU32,
    /// Live truck gearbox & H-shifter state published by the plugin (`telemetry.rs`):
    /// packed by [`crate::pack_gearbox_state`] (shifter type, forward/reverse gear counts, range/caixa,
    /// splitter reduzida/normal, H-shifter slot, RPM limit).
    pub gearbox_state: AtomicU32,
    /// The phone's Câmera app (owner 2026-12-06): the photos taken in the game's view, [`crate::photo_state`]
    /// (a count of them above the low byte, the last one's outcome in it: [`crate::PHOTO_SAVED`]…).
    pub photo_state: AtomicU32,
    /// Presses of `Keybind::Backpack` (owner 2026-12-08).
    pub backpack_presses: AtomicU32,
    /// The player's speakers as placed in the cab (owner 2026-12-10), while the app's `speaker_dots` session is on:
    /// [`SpeakerDots`], the app's session, one more `seq` each change, `done` once the player has finished.
    pub speaker_edit: SeqLock<SpeakerDots>,
    /// Where the eyes are from the driver's seat (`f32` bits, metres, cab space; 0 at the wheel): another seat sat on
    /// (`character::seats`), for the cab's sound to be heard from there and the speakers' dots seen from there
    /// (owner 2026-12-11: "if I change seats they go along, it makes no sense, they have to stay put").
    pub seat_offset: [AtomicU32; 3],
    /// On foot, where the player looks (`f32` bits: the world heading in radians, the truck's way: 0 north, to the
    /// left as it grows), for the cab's music to come from the truck's side as the camera turns (owner 2026-12-11:
    /// "when I get out of the truck the sound doesn't follow the side the music comes from relative to the
    /// camera"). Only read with `on_foot` 1.
    pub look_heading: AtomicU32,
    /// The player on foot as the others in the Convoy's multiplayer see them (owner 2026-12-21): [`Walker`].
    pub walker: SeqLock<Walker>,
    /// Presses of `Keybind::Shop` (the plugin's own: none counted).
    pub shop_presses: AtomicU32,
    /// Those of `Keybind::Pump` (none counted either).
    pub pump_presses: AtomicU32,
    pub quick_presses: [AtomicU32; 4],
    /// Presses of `Keybind::Needs`, and sleeps slept on the truck's bed (owner 2026-12-28).
    pub needs_presses: AtomicU32,
    pub slept: AtomicU32,
    /// How much the driver has peed (percent of a full bladder, counted on and on).
    pub relieved: AtomicU32,
    /// What's been taken off the shop's shelves, how many of each ([`crate::needs::HAD_ITEMS`]' order), to pay at its
    /// counter with [`crate::NOTE_SHOP`] (none: the shop as a page); and showers had in its bathroom (counted on and on).
    pub shop_basket: [AtomicU32; crate::needs::HAD_ITEMS.len()],
    /// How many of each this shop still has, one more than that (0: not said).
    pub shop_stock: [AtomicU32; crate::needs::HAD_ITEMS.len()],
    pub washed: AtomicU32,
    /// Those of `Keybind::Hotel` (none counted either); and the game's minute the player's room at the hotel is theirs till
    /// (0: none).
    pub hotel_presses: AtomicU32,
    pub hotel_until: AtomicU32,
    /// 1 while the player is in their hotel room, whose computer shows the cab's screen (owner 2026-12-31), 0 elsewhere; and
    /// their ears from the middle of its monitor (`f32` bits: metres to its right, up, before it; the way they face, turns to
    /// the left of facing it).
    pub computer: AtomicU32,
    pub computer_ears: [AtomicU32; 4],
    /// The store and the hotel the player marked, the nearest, for the others of the multiplayer: [`Marked`].
    pub marked: SeqLock<Marked>,
}

/// Stores (0) and hotels (1) marked, on the ground (world, metres): the player's ([`PluginBlock::marked`]) or the others'
/// of the multiplayer ([`HostBlock::friends_marked`]), `count` of each.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Marked {
    count: [u32; Self::KINDS],
    places: [[[f64; 3]; Self::MOST]; Self::KINDS],
}

impl Marked {
    pub const KINDS: usize = 2;
    const MOST: usize = 4;

    pub fn of(&self, kind: usize) -> &[[f64; 3]] {
        &self.places[kind][..(self.count[kind] as usize).min(Self::MOST)]
    }

    /// One more of a kind (none past the most there's room for).
    pub fn put(&mut self, kind: usize, place: [f64; 3]) {
        let at = self.count[kind] as usize;
        if at < Self::MOST {
            self.places[kind][at] = place;
            self.count[kind] += 1;
        }
    }

    /// This one alone of a kind, or none.
    pub fn only(&mut self, kind: usize, place: Option<[f64; 3]>) {
        (self.count[kind], self.places[kind]) = (0, Default::default());
        if let Some(place) = place {
            self.put(kind, place);
        }
    }
}

// SAFETY: integers and floats in a `#[repr(C)]` struct (`Plain`'s contract).
unsafe impl Plain for Marked {}

/// The player on foot (the plugin's, [`PluginBlock::walker`]): `on_foot` 1 while walking, the feet's world place
/// (metres), the body's heading (radians, the game's way: 0 north, to the left as it grows) and the person chosen
/// (`CHARACTER_PEOPLE`'s place).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Walker {
    pub on_foot: u32,
    pub person: u32,
    pub feet: [f64; 3],
    pub yaw: f32,
    /// The wheel's gesture they're at ([`doing_word`]; 0 none, as an older plugin leaves it).
    pub doing: u32,
    pub held: Held,
}

/// What a player on foot has in their hands, for the others to see (owner 2026-12-27): the phone, the crank of the
/// trailer's legs, the pump's nozzle with its hose.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Held {
    pub flags: u32,
    /// How far the crank is turned since it was taken (turns).
    pub turned: f32,
    /// The pump's place on the ground, and the way out of it to the truck (a heading, radians).
    pub pump: [f64; 3],
    pub out: f32,
    /// From the pump: a place on the truck's side, and the nozzle in the tank, with the way it points.
    pub side: [f32; 3],
    pub at: [f32; 3],
    pub yaw: f32,
    /// How high the ground is from the pump to the truck, every 10 cm (centimetres).
    pub rise: [i8; 32],
}

impl Held {
    pub const NOZZLE: u32 = 1;
    pub const IN_TANK: u32 = 2;
    pub const PUMPING: u32 = 4;
    pub const CRANK_UP: u32 = 8;
    pub const PHONE: u32 = 16;
    /// From this bit, what's eaten or drunk (owner 2026-12-29): its place in `needs::HAD_ITEMS`, from 1.
    const MEAL: u32 = 8;
    const BYTES: usize = 96;

    /// With what's eaten or drunk in the hand.
    pub fn with_meal(mut self, item: Option<usize>) -> Self {
        self.flags = self.flags & !(15 << Self::MEAL) | item.map_or(0, |item| (item as u32 + 1 & 15) << Self::MEAL);
        self
    }

    /// What's eaten or drunk.
    pub fn meal(&self) -> Option<usize> {
        ((self.flags >> Self::MEAL & 15) as usize).checked_sub(1).filter(|&item| item < crate::needs::HAD_ITEMS.len())
    }

    /// As it goes between players: nothing for empty hands.
    pub fn bytes(&self) -> Vec<u8> {
        if *self == Self::default() {
            return Vec::new();
        }
        let mut out = Vec::with_capacity(Self::BYTES);
        out.extend_from_slice(&self.flags.to_le_bytes());
        out.extend_from_slice(&self.turned.to_le_bytes());
        self.pump.iter().for_each(|v| out.extend_from_slice(&v.to_le_bytes()));
        let small = [self.out].into_iter().chain(self.side).chain(self.at).chain([self.yaw]);
        small.for_each(|v| out.extend_from_slice(&v.to_le_bytes()));
        out.extend(self.rise.map(|v| v as u8));
        out
    }

    /// From another player's: none if it isn't whole, or makes no sense.
    pub fn read(bytes: &[u8]) -> Option<Self> {
        let bytes = bytes.get(..Self::BYTES)?;
        let f = |at: usize| f32::from_le_bytes(bytes[at..at + 4].try_into().unwrap_or_default());
        let d = |at: usize| f64::from_le_bytes(bytes[at..at + 8].try_into().unwrap_or_default());
        let held = Self {
            flags: u32::from_le_bytes(bytes[..4].try_into().ok()?),
            turned: f(4),
            pump: [d(8), d(16), d(24)],
            out: f(32),
            side: [f(36), f(40), f(44)],
            at: [f(48), f(52), f(56)],
            yaw: f(60),
            rise: std::array::from_fn(|i| bytes[64 + i] as i8),
        };
        let near = held.side.iter().chain(&held.at).all(|v| v.abs() < 30.0);
        let turns = [held.out, held.yaw, held.turned].iter().all(|v| v.abs() < 1000.0);
        (near && turns && held.pump.iter().all(|v| v.is_finite())).then_some(held)
    }
}

/// A gesture (0 to 12) as [`Walker::doing`] says it, in the byte the players send. The ninth, sitting, has a bit of its own: a version
/// before it finds no gesture there (its people stand), not another one;
/// so with peeing, smoking, eating and drinking (9 to 12).
pub const fn doing_word(gesture: Option<usize>) -> u32 {
    match gesture {
        Some(8) => 16,
        Some(9) => 1,
        Some(which @ 10..=12) => which as u32 - 8,
        Some(which) => 8 | which as u32 & 7,
        None => 0,
    }
}

/// The same with what's had sitting on the beach chair (gestures 10 to 12), in the bits left beside sitting's own: a
/// version before it sees them only sit.
pub const fn seated_word(with: Option<usize>) -> u32 {
    match with {
        Some(what @ 10..=12) => what as u32 - 9,
        _ => 0,
    }
}

/// What's had sitting ([`seated_word`]), as a gesture.
pub const fn seated_in(word: u32) -> Option<usize> {
    if word & 16 != 0 && matches!(word & 15, 1..=3) { Some((word & 15) as usize + 9) } else { None }
}

/// With a [`doing_word`]: crouched (Ctrl held). A version before it reads no gesture in it alone: its people stand.
pub const DOING_CROUCHED: u32 = 32;

/// The same way: in the air after a jump, and at the crank of the trailer's legs ([`Held::turned`]).
pub const DOING_JUMPING: u32 = 64;
pub const DOING_CRANKING: u32 = 128;

/// The gesture in a [`doing_word`].
pub const fn gesture_in(word: u32) -> Option<usize> {
    match word {
        _ if word & 16 != 0 => Some(8),
        _ if word & 8 != 0 => Some((word & 7) as usize),
        _ if word & 7 == 1 => Some(9),
        _ if matches!(word & 7, 2..=4) => Some((word & 7) as usize + 8),
        _ => None,
    }
}

// SAFETY: integers and floats in a `#[repr(C)]` struct (`Plain`'s contract).
unsafe impl Plain for Walker {}

impl PluginBlock {
    pub fn keybind_press_slot(&self, keybind: Keybind) -> &AtomicU32 {
        match keybind {
            Keybind::RoughRoad => &self.rough_road_presses,
            Keybind::Backpack => &self.backpack_presses,
            Keybind::Needs => &self.needs_presses,
            Keybind::Shop => &self.shop_presses,
            Keybind::Pump => &self.pump_presses,
            Keybind::Hotel => &self.hotel_presses,
            Keybind::Quick1 | Keybind::Quick2 | Keybind::Quick3 | Keybind::Quick4 => {
                &self.quick_presses[keybind.quick().unwrap_or(0)]
            }
            other => &self.keybind_presses[other as usize],
        }
    }
}

/// Written by the app.
#[repr(C)]
pub struct HostBlock {
    pub pid: AtomicU32,
    /// Incremented regularly while the app runs.
    pub heartbeat: AtomicU64,
    /// Generation of the shared frame texture ([`crate::frame_texture_name`]); 0 when there is none.
    pub frame_generation: AtomicU32,
    pub frame_width: AtomicU32,
    pub frame_height: AtomicU32,
    /// Incremented after each frame written to the shared texture.
    pub frame_seq: AtomicU64,
    /// 1 while WestPlay should cover the truck's screen; 0 shows the game's original screen.
    pub screen_enabled: AtomicU32,
    /// The key the player holds to use the screen (a Windows virtual-key code, from the app's settings);
    /// 0 until the app has set it, meaning [`crate::DEFAULT_INTERACTION_KEY`].
    pub interaction_key: AtomicU32,
    /// 1: the interaction key is pressed once to use the screen and again to stop (toggled), not held.
    pub interaction_toggle: AtomicU32,
    /// Each [`Keybind`]'s key ([`crate::keybind_value`], first 6): kept at fixed size 6 so existing offsets never shift.
    pub keybinds: [AtomicU32; 6],
    /// The phone's shared frame ([`crate::phone_texture_name`]), as `frame_generation` and `frame_seq` the screen's.
    pub phone_generation: AtomicU32,
    pub phone_seq: AtomicU64,
    /// 1 while the phone is out: the plugin draws it over the game. [`crate::PHONE_PEEKS`] while it's put away with a
    /// notification on it: only its top is drawn, at the bottom of the screen, and it takes no mouse or keys.
    pub phone_shown: AtomicU32,
    /// The truck's commands held from the phone now ([`crate::TRUCK_COMMANDS`], bit by bit): the plugin's input device
    /// gives each to the game as held.
    pub truck_commands: AtomicU64,
    /// 1 while the Modo Personagem is on (the app's settings): F8 walks with the truck stopped. Off by default.
    pub character_enabled: AtomicU32,
    /// The mouse's speed while walking, in percent ([`crate::CHARACTER_SENSITIVITY`]); 0 until the app has set it.
    pub character_sensitivity: AtomicU32,
    /// The Modo Personagem's keys packed via [`crate::pack_character_keys`]: bits 0..8 = walk key (0 -> F8),
    /// bits 8..16 = on-foot camera switch key (0 -> V), bits 16..24 = the wheel of gestures' (0 -> G).
    pub character_key: AtomicU32,
    /// The person walking: one more than its place in [`crate::CHARACTER_PEOPLE`]; 0 until the app has set it.
    pub character_person: AtomicU32,
    /// The key hints bar over the game (what can be done now: get out, back in, the phone, the screen): 2 hidden
    /// in the app's settings, else shown (0 until the app has set it).
    pub character_hints: AtomicU32,
    /// The key showing and hiding the key hints bar in the game (a Windows virtual-key code); 0: none.
    pub character_hints_key: AtomicU32,
    /// The paper the player collected, signed ([`crate::NOTE_PICKUP`], [`crate::NOTE_DELIVERY`]) or put down ([`crate::NOTE_LEFT`]):
    /// the plugin takes it (and sets it back to 0).
    pub note_done: AtomicU32,
    /// The cargo's papers and coupling by hand (owner 2026-11-11): 1 on, 2 off (the phone's Settings); 0 until the
    /// app has said, taken as off.
    pub freight_papers: AtomicU32,
    /// Refuelling by hand at the truck's tank (owner 2026-11-11): 1 on, 2 off (the phone's Settings); 0 until the
    /// app has said, taken as off.
    pub manual_refuel: AtomicU32,
    /// Whether the truck stands at a fuel pump (the game's green icon), by the played map's pumps
    /// (`westplay_host::pumps`): 0 the pumps aren't known (a map built before they were kept), 1 at one, 2 at none.
    pub at_pump: AtomicU32,
    /// The fuel bill paid on the phone (its [`FuelBill::id`]), or put down unpaid (with [`crate::FUEL_NOT_PAID`]): the
    /// plugin takes it (and sets it back to 0).
    pub fuel_paid: AtomicU32,
    /// Paying the fuel filled by hand at the pump's attendant (owner 2026-11-13: its own switch): 1 on, 2 off (the
    /// app's settings); 0 until the app has said, taken as on.
    pub pay_attendant: AtomicU32,
    /// Where the reversing camera shows the game's rear-view mirrors on the screen frame (plugin/src/mirror.rs): left,
    /// top, width and height in the frame's pixels, the page see-through there; a width of 0 while it doesn't.
    pub mirror_rect: [AtomicU32; 4],
    /// Live screen sharpness tier (`SCREEN_RES_*`): applied immediately in D3D11 on the next frame (0: game default).
    pub screen_resolution: AtomicU32,
    /// Split-screen mode (0: off, 1: left, 2: right): when non-zero, the game draws its own map alongside WestPlay.
    pub screen_split: AtomicU32,
    /// 1 while MaxDevMod is handed to the truck (the page hidden, the game's own screen and map showing): the
    /// high-resolution screen (plugin/src/hires.rs) stands aside then, as its picture has no game's map under it
    /// (owner 2026-11-20: hidden, the screen went black where the map should be). 0 shown, or not said yet.
    pub screen_handed_over: AtomicU32,
    /// Which of the game's virtual mirrors show on the screen (`VIRTUAL_MIRRORS_*`, the phone's Settings, owner
    /// 2026-11-18); 0 until the app has said, taken as the right one only. The reversing camera is made from the
    /// driver's side one whatever is chosen (plugin/src/hide_virtual.rs).
    pub virtual_mirrors: AtomicU32,
    /// 1: keep the in-cabin screen powered on even when the truck's electrics/engine are off; 0: turn off with electrics.
    pub keep_screen_on: AtomicU32,
    /// The player's own phone as a steering wheel (owner 2026-11-19, remote.rs's wheel page): 1 while a wheel page
    /// is connected and talking; the plugin gives the game the values below only then (the player's keyboard and
    /// wheel work as ever otherwise). The app sets it back to 0 when the phone closes or goes quiet.
    pub wheel_active: AtomicU32,
    /// The phone wheel's steering, an `f32`'s bits ([`f32::to_bits`]): -1 full left to 1 full right.
    pub wheel_steering: AtomicU32,
    /// The phone wheel's throttle and brake pedals, `f32` bits each: 0 up to 1 all the way down.
    pub wheel_throttle: AtomicU32,
    pub wheel_brake: AtomicU32,
    /// Incremented on every value the phone wheel sent: the plugin lets go of the wheel if it stops changing (the
    /// app gone without saying so).
    pub wheel_seq: AtomicU64,
    /// The reversing camera moved by the player on its screen (owner 2026-11-20: "can I adjust it myself?"): a count
    /// of the presses (above the low byte) and the last one ([`crate::CAMERA_NUDGE_BACK`]…); the plugin keeps each truck's
    /// and trailer's own.
    pub camera_nudge: AtomicU32,
    /// MaxDevMod's own floating screen in the cab (owner 2026-11-20: "a screen of our own, in any truck, no accessory"):
    /// a count of the presses (above the low byte) and the last one ([`crate::FLOAT_TOGGLE`]…). The plugin keeps whether
    /// it's on and each truck's place (crates/plugin float_screen.rs).
    pub float_screen: AtomicU32,
    /// Brake fade (owner 2026-11-21, host brake_fade.rs): how much of the player's brake is left, an `f32`'s bits,
    /// 0.15..1; 0 (never set) or 1, all of it. The plugin takes the rest away (plugin/src/commands.rs).
    pub brake_strength: AtomicU32,
    /// The truck's and the trailer's disc temperatures (°C, `f32` bits; the trailer's NaN without one), for the
    /// brakes' HUD and sounds.
    pub brake_temp_truck: AtomicU32,
    pub brake_temp_trailer: AtomicU32,
    /// The brake fade's sounds (owner 2026-11-21): bit 16 set once the app said; bits 0-7 the squeal's volume and
    /// bits 8-15 the warning's, 0 (off) to 100; bit 17 set while braking grinds (host brake_fade.rs `grinds`: the
    /// hottest disc, later with a cooler one beside it).
    pub brake_sound: AtomicU32,
    /// The brakes' HUD (owner 2026-11-21, plugin/src/brake_hud.rs): bit 8 set once the app said; bit 0 shown,
    /// bits 1-2 its corner ([`crate::BRAKE_HUD_BOTTOM_LEFT`]…), bits 3-4 its size (0 small, 1 medium, 2 large),
    /// bit 5 shown while walking in Modo Personagem (0 hides it on foot), bit 6 the brake smoke, bits 9-10 the fade's
    /// level, bits 11..32 its fine place, size and transparency ([`crate::pack_brake_hud_layout`]; 0, as it was).
    pub brake_hud: AtomicU32,
    /// The brake left from which the dashboard's warning sounds, as the player chose its temperature on the phone
    /// (owner 2026-11-21: "an option for when the alarm comes"): an `f32`'s bits; 0, not said
    /// ([`crate::BRAKE_ALARM_STRENGTH`]).
    pub brake_alarm: AtomicU32,
    /// Keybind for `Keybind::RoughRoad` (appended at end to preserve shared-memory layout compatibility).
    pub rough_road_key: AtomicU32,
    /// Active width and height of the in-game handheld shared texture (iPhone or vertical iPad).
    pub phone_width: AtomicU32,
    pub phone_height: AtomicU32,
    /// Live 3D dirt config: bits 0..2 intensity (0=off,1=light,2=realistic,3=intense,4=test), bit 3 = simulate
    /// station wash (1=yes, 0=wash anywhere), bit 4 = at a map wash site, bits 8..16 road wetness pct (0..100),
    /// bit 16 = configured, bit 17 = raining now (the sky's, not just a wet road), bit 18 = the dirt's pieces shown,
    /// bit 19 = at a company of the played map (its scale isn't the PRF's weigh station; `westplay_host::pumps`).
    pub dirt_config: AtomicU32,
    /// Incremented by the host whenever the player taps Wash on the phone.
    pub dirt_wash_seq: AtomicU32,
    /// Live native truck LOW-beam headlight configuration (applied immediately in RAM every frame without restarting):
    /// bit 63 = configured, bits 0..4 = low color (0..=7), bits 8..16 = intensity %,
    /// bits 16..24 = range %, bits 24..32 = spread angle %, bits 32..40 = pitch offset + 16 (degrees).
    pub headlight_beam: AtomicU64,
    /// Live native truck HIGH-beam (+ aux) headlight configuration, completely independent from low beam:
    /// bit 63 = configured, bits 0..4 = high color (0=SameAsLow, 1..=8=Original..Purple),
    /// bits 8..16 = intensity %, bits 16..24 = range %, bits 24..32 = spread angle %, bits 32..40 = pitch offset + 16 (degrees).
    pub headlight_high_beam: AtomicU64,
    /// Live exterior bodywork water-droplets config (`pack_rain_drops_config`):
    /// bit 31 = configured, bits 0..3 = intensity (0=Off, 1=Light, 2=Realistic, 3=Heavy),
    /// bit 4 = test/simulate rain on bodywork, bits 8..16 = live in-game rain intensity % (0..=100).
    pub rain_drops_config: AtomicU32,
    /// Live gearbox HUD config (`pack_gear_hud`, plugin/src/gear_hud.rs):
    /// bit 63 = configured, bit 0 = shown, bits 1..3 = corner, bits 3..5 = size preset,
    /// bit 5 = show on foot, bit 6 = show RPM bar, bits 8..16 = offset_x (-50..=50 + 64),
    /// bits 16..24 = offset_y (-50..=50 + 64), bits 24..32 = scale_pct (60..=180),
    /// bits 32..40 = opacity_pct (35..=100).
    pub gear_hud: AtomicU64,
    /// Manual trailer coupling on foot (dedicated switch independent of `freight_papers`):
    /// 1 = on (blocks cab coupling key/button and requires coupling/uncoupling on foot),
    /// 2 = off (vanilla cab coupling), 0 = unset (falls back to `freight_papers` for older hosts).
    pub manual_coupling: AtomicU32,
    /// Each [`Keybind`]'s controller button besides its key (owner 2026-12-01: the wheel's, an Xbox or PlayStation
    /// controller's), in [`Keybind::ALL`]'s order: [`crate::pad::PadButton::value`] (0: none) and, in
    /// `pad_devices`, [`crate::pad::PadButton::device`]. Pressed alone, never with the interaction key.
    pub pad_buttons: [AtomicU32; KEYBIND_COUNT],
    pub pad_devices: [AtomicU32; KEYBIND_COUNT],
    /// The phone's Câmera app aiming (owner 2026-12-06): 1 while the phone is put away for the player to frame the
    /// game's view with the mouse and click to take it; 0 otherwise.
    pub photo_mode: AtomicU32,
    /// The probes' and diagnostics' switches (owner 2026-12-09, the Launcher's admin screen): [`crate::probes`]'s
    /// bits, the general one [`crate::probes::ALL_ON`]. 0 (the default): every probe off.
    pub probes: AtomicU32,
    /// How fast the dirt builds in each situation (owner 2026-12-09): [`crate::dirt_rates::pack`]'s two words, the
    /// steps in force (the preset's, or Personalizado's).
    pub dirt_rates: [AtomicU32; 2],
    /// How long the ground stays muddy after the rain stops (game minutes): [`crate::dirt_rates::pack_mud_after`].
    pub dirt_mud_after: AtomicU32,
    /// Keybind for `Keybind::Backpack` (owner 2026-12-08).
    pub backpack_key: AtomicU32,
    /// Per-item visibility bitmask for the bottom key-hints HUD bar (owner 2026-12-08):
    /// bit 31 = configured, bit 0 = GetOut, bit 1 = Screen, bit 2 = Phone, bit 3 = Character, bit 4 = Backpack,
    /// bit 5 = HideBar, bit 6 = Camera; bits 8 to 17: the icon's place and size ([`crate::hints_look`]).
    pub hints_mask: AtomicU32,
    /// Weigh-station / Police inspection system (owner 2026-12-08): 1 = on, 2 = off, 0 = default on.
    pub police_inspection: AtomicU32,
    /// Monotonic counter incremented when the player requests a manual police inspection test from the phone.
    pub police_trigger: AtomicU32,
    /// Changing seats in the cab and getting in by the passenger's door (owner 2026-12-10): [`crate::CabSeats::pack`];
    /// 0 until the app has said (the defaults then).
    pub cab_seats: AtomicU32,
    /// Placing the truck's speakers in the cab itself (owner 2026-12-10: "coloured dots I put where I want"):
    /// [`SpeakerDots`], its `session` 0 while not placing, a new number each time it starts, with the speakers then.
    pub speaker_dots: SeqLock<SpeakerDots>,
    /// The Central de rastreamento's block (owner 2026-12-11, ui/src/handset/central): 1 while the phone's central has
    /// the truck blocked (the plugin cuts the engine: crates/plugin/src/central.rs), 0 free.
    pub central_block: AtomicU32,
    /// Where the cab's camera sits on the driver's seat, the passenger's and the bed (owner 2026-12-12, the phone's
    /// Personagem app): [`crate::SeatNudge::pack`] each, 0 until said (none).
    pub seat_nudges: [AtomicU32; 3],
    /// Who's speaking in the Convoy's multiplayer (owner 2026-12-21), for the plugin's voice card: [`Talkers`].
    pub talkers: SeqLock<Talkers>,
    /// The other players on foot near the player, for the plugin to put their people in the game: [`Avatars`].
    pub avatars: SeqLock<Avatars>,
    /// The driver's needs (owner 2026-12-28): how the rings look ([`crate::needs::NeedsLook`]), how full each is
    /// ([`crate::needs::NeedsNow`], 0 while it's all off), and the key that hides them.
    pub needs_look: AtomicU64,
    pub needs_now: AtomicU64,
    pub needs_key: AtomicU32,
    /// The key that marks the convenience store.
    pub shop_key: AtomicU32,
    /// The key that marks the pump.
    pub pump_key: AtomicU32,
    /// The key that marks the hotel.
    pub hotel_key: AtomicU32,
    /// Those of the backpack's quick places.
    pub quick_keys: [AtomicU32; 4],
    /// What was bought on the shop's page, how many of each, set before [`Self::note_done`].
    pub shop_bought: [AtomicU32; crate::needs::HAD_ITEMS.len()],
    /// How much more the backpack takes (grams), one more than that (0: not said).
    pub bag_room: AtomicU32,
    /// Things had from the backpack: what the last was (`needs::had_word`) and, above it, a count of them.
    pub needs_had: AtomicU32,
    /// The stores and hotels the others of the multiplayer marked, near the player: [`Marked`].
    pub friends_marked: SeqLock<Marked>,
}

/// Another player on foot (the app's, [`HostBlock::avatars`]): who (a number of their own, the same while they
/// stay), their feet's world place, their body's heading and their person, as their own plugin said
/// ([`Walker`]).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Avatar {
    pub id: u64,
    pub feet: [f64; 3],
    pub yaw: f32,
    pub person: u32,
    /// Their name for over their head (UTF-8, cut to fit, zeros after; none: the names turned off).
    pub name: [u8; 32],
    /// Speaking now (1).
    pub talking: u32,
    /// The gesture they're at ([`Walker::doing`]), and what they hold.
    pub doing: u32,
    pub held: Held,
}

impl Avatar {
    pub fn name(&self) -> String {
        read_name(&self.name)
    }
}

/// A name as the bridge carries it: cut to whole characters that fit, zeros after.
pub fn name_bytes(name: &str) -> [u8; 32] {
    let mut bytes = [0u8; 32];
    let mut end = name.len().min(bytes.len());
    while !name.is_char_boundary(end) {
        end -= 1;
    }
    bytes[..end].copy_from_slice(&name.as_bytes()[..end]);
    bytes
}

fn read_name(bytes: &[u8; 32]) -> String {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..end]).into_owned()
}

/// In [`Avatar::person`]: the test's fake player, who knows no ground of its own (it walks a level circle): the plugin
/// puts its feet on the game's. A real player's feet are where their own game has them.
pub const AVATAR_FINDS_GROUND: u32 = 0x80;

/// The other players on foot, the nearest first, `count` of `list`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Avatars {
    pub count: u32,
    pub spare: u32,
    pub list: [Avatar; MOST_TALKERS],
}

impl Avatars {
    pub fn all(&self) -> &[Avatar] {
        &self.list[..(self.count as usize).min(MOST_TALKERS)]
    }
}

// SAFETY: integers and floats in `#[repr(C)]` structs (`Plain`'s contract).
unsafe impl Plain for Avatars {}

/// The most players the multiplayer can hear and show, the nearest: the player chooses up to it (5, 10, 15 or 20,
/// owner 2026-12-21; 10 at first).
pub const MOST_TALKERS: usize = 20;

/// A player heard in the Convoy's multiplayer: their name (UTF-8, cut to fit, zeros after), whether they're
/// speaking now (1) and how far they are (metres).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Talker {
    pub name: [u8; 32],
    pub talking: u32,
    pub metres: f32,
}

impl Talker {
    pub fn new(name: &str, talking: bool, metres: f32) -> Self {
        Self { name: name_bytes(name), talking: u32::from(talking), metres }
    }

    pub fn name(&self) -> String {
        read_name(&self.name)
    }
}

/// Who's speaking (the app's, [`HostBlock::talkers`]): the player themself (`me_talking` 1) and the nearest
/// players heard, `count` of `talkers`, nearest first.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Talkers {
    pub me_talking: u32,
    pub count: u32,
    pub talkers: [Talker; MOST_TALKERS],
}

impl Talkers {
    /// The players heard, as many as there are.
    pub fn heard(&self) -> &[Talker] {
        &self.talkers[..(self.count as usize).min(MOST_TALKERS)]
    }

    /// Says `kind` of `name` on the voice card, in the last slot, which `heard` doesn't reach: the bridge's layout
    /// stays, and an older plugin just doesn't show it. Not with every slot taken.
    pub fn set_notice(&mut self, kind: Notice, name: &str) {
        if (self.count as usize) < MOST_TALKERS {
            self.talkers[MOST_TALKERS - 1] = Talker::new(name, false, -(kind as i32 as f32));
        }
    }

    pub fn notice(&self) -> Option<(Notice, String)> {
        let slot = self.talkers.last().filter(|_| (self.count as usize) < MOST_TALKERS)?;
        let kind = [Notice::Searching, Notice::Connected, Notice::Left, Notice::NotFound]
            .into_iter()
            .find(|kind| slot.metres == -(*kind as i32 as f32))?;
        Some((kind, slot.name()))
    }
}

/// What the multiplayer tells the player on the voice card ([`Talkers::set_notice`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Notice {
    /// Looking for the others.
    Searching = 1,
    /// Someone linked with the player.
    Connected = 2,
    /// Their link gone.
    Left = 3,
    /// No one found in the time a search is shown (it goes on, unseen).
    NotFound = 4,
}

// SAFETY: integers, floats and bytes in `#[repr(C)]` structs: any mix of two values' bytes is a value (`Plain`'s
// contract); a mixed one is thrown away by the lock anyway.
unsafe impl Plain for Talkers {}

impl HostBlock {
    pub fn keybind_slot(&self, keybind: Keybind) -> &AtomicU32 {
        match keybind {
            Keybind::RoughRoad => &self.rough_road_key,
            Keybind::Backpack => &self.backpack_key,
            Keybind::Needs => &self.needs_key,
            Keybind::Shop => &self.shop_key,
            Keybind::Pump => &self.pump_key,
            Keybind::Hotel => &self.hotel_key,
            Keybind::Quick1 | Keybind::Quick2 | Keybind::Quick3 | Keybind::Quick4 => {
                &self.quick_keys[keybind.quick().unwrap_or(0)]
            }
            other => &self.keybinds[other as usize],
        }
    }
}

/// A mapping of the [`Bridge`] shared memory. Whichever process maps it first creates it (zeroed).
pub struct BridgeMapping {
    handle: HANDLE,
    view: MEMORY_MAPPED_VIEW_ADDRESS,
}

// SAFETY: the mapping's handle and view may be used from any thread; what's in it is shared through atomics
// and `SeqLock`s.
unsafe impl Send for BridgeMapping {}
// SAFETY: as for `Send`: the bridge's fields are atomics and `SeqLock`s, made to be shared.
unsafe impl Sync for BridgeMapping {}

impl BridgeMapping {
    pub fn open() -> windows::core::Result<Self> {
        let size = size_of::<Bridge>();
        // SAFETY: the mapping is the bridge's size, so the view holds one `Bridge`, zeroed when new (a valid
        // `Bridge`: atomics and plain data); it's closed if it can't be viewed.
        unsafe {
            let handle = CreateFileMappingW(
                INVALID_HANDLE_VALUE,
                None,
                PAGE_READWRITE,
                0,
                size as u32,
                &HSTRING::from(bridge_name()),
            )?;
            let view = MapViewOfFile(handle, FILE_MAP_ALL_ACCESS, 0, 0, size);
            if view.Value.is_null() {
                let error = windows::core::Error::from_thread();
                let _ = CloseHandle(handle);
                return Err(error);
            }
            let mapping = Self { handle, view };
            let bridge = mapping.bridge();
            if bridge.magic.load(Ordering::Acquire) != BRIDGE_MAGIC {
                bridge.version.store(BRIDGE_VERSION, Ordering::Relaxed);
                bridge.magic.store(BRIDGE_MAGIC, Ordering::Release);
            }
            Ok(mapping)
        }
    }

    pub fn bridge(&self) -> &Bridge {
        // SAFETY: the view holds a `Bridge` (see `open`), mapped as long as `self`, which the borrow can't
        // outlive; it's shared only through atomics and `SeqLock`s.
        unsafe { &*(self.view.Value as *const Bridge) }
    }

    /// Whether the bridge is laid out as this build's ([`BRIDGE_VERSION`]): whichever side opened it first set
    /// its own version, and a plugin and an app of different versions read each other's blocks at the wrong
    /// places (a dev plugin with an older app took the driving keys for typing). Neither uses one that
    /// doesn't match.
    pub fn matches(&self) -> bool {
        self.bridge().version.load(Ordering::Acquire) == BRIDGE_VERSION
    }
}

impl Drop for BridgeMapping {
    fn drop(&mut self) {
        // SAFETY: the view and the handle are this mapping's own, unmapped and closed once, as it goes.
        unsafe {
            let _ = UnmapViewOfFile(self.view);
            let _ = CloseHandle(self.handle);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bridges_name_carries_its_version() {
        assert_eq!(bridge_name(), format!("Local\\MaxDevMod.Bridge.v{}", BRIDGE_VERSION));
    }

    #[test]
    fn two_mappings_share_memory() {
        let a = BridgeMapping::open().unwrap();
        let b = BridgeMapping::open().unwrap();
        a.bridge().host.frame_seq.store(42, Ordering::Release);
        assert_eq!(b.bridge().host.frame_seq.load(Ordering::Acquire), 42);
        assert_eq!(b.bridge().magic.load(Ordering::Acquire), BRIDGE_MAGIC);
    }
}
