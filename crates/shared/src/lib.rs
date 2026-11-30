//! Bridge between the game plugin (`westplay.dll`, inside ETS2/ATS) and the WestPlay app.
//!
//! - **Frames** travel through a shared D3D11 texture created by the app and opened by the plugin by
//!   name ([`frame_texture_name`]). Its keyed mutex is used as a plain lock (both sides use
//!   [`FRAME_KEY`]): the app overwrites it with every new frame, the plugin copies it whenever
//!   `frame_seq` changed. Each side holds it only for one copy and acquires with a zero timeout, so
//!   neither the game nor the app ever waits; on contention the frame is simply picked up next time.
//! - **Everything else** lives in one shared-memory block, [`Bridge`], mapped by both processes. All
//!   fields are atomics or plain data guarded by a [`SeqLock`], so either side may start first.

pub mod cityhash;
pub mod navigator;

use std::cell::UnsafeCell;
use std::sync::LazyLock;
use std::sync::atomic::{AtomicI32, AtomicU32, AtomicU64, Ordering, fence};

use windows::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE};
use windows::Win32::System::Memory::{
    CreateFileMappingW, FILE_MAP_ALL_ACCESS, MEMORY_MAPPED_VIEW_ADDRESS, MapViewOfFile, PAGE_READWRITE, UnmapViewOfFile,
};
use windows::core::HSTRING;

/// The bridge's name: its version in it, so an app and a plugin of different versions never share one (a
/// bridge is laid out as whichever opened it first; one of another version, still held by a game or an app,
/// would keep its layout until both are gone). [`BridgeMapping::matches`] still guards it.
pub fn bridge_name() -> String {
    format!("Local\\WestPlay.Bridge.v{BRIDGE_VERSION}")
}
pub const BRIDGE_MAGIC: u32 = u32::from_le_bytes(*b"WPB7");
pub const BRIDGE_VERSION: u32 = 60;

/// Live D3D11 screen sharpness tier in `HostBlock::screen_resolution`: applied immediately by the plugin on the next
/// frame without restarting the game.
pub const SCREEN_RES_GAME_DEFAULT: u32 = 0;
pub const SCREEN_RES_STANDARD: u32 = 1;
pub const SCREEN_RES_HIGH: u32 = 2;
pub const SCREEN_RES_ULTRA: u32 = 3;

/// Size of the app's frames, and the base size of the screen textures in the mod (`westplay_setup::game_mod`
/// builds them from these).
pub const SCREEN_WIDTH: u32 = 1280;
pub const SCREEN_HEIGHT: u32 = 720;

/// One kind of in-cabin screen: the GPS UI scripts the mod patches for it (none for WestPlay's tablet, whose
/// model shows the texture itself). See `screen_layouts.txt`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScreenLayout {
    /// Stable identifier the UI picks its screen profile by, e.g. `scania-2025`.
    pub id: &'static str,
    /// The game's scripts, e.g. `ui/dashboard/scania_2025_gps.sii`: usually one, or the same screen's in
    /// km/h and in mph (the Iveco S-Way's), sharing the layout's texture.
    pub gps_scripts: &'static [&'static str],
}

impl ScreenLayout {
    /// Height of the screen texture of the layout at `index`: `SCREEN_HEIGHT` plus the index, so each
    /// layout's texture can be recognised by its size. The extra rows repeat the frame's bottom row.
    pub fn texture_height(index: usize) -> u32 {
        SCREEN_HEIGHT + index as u32
    }
}

/// `screen_layouts.txt` as WestPlay was built with it: WestPlay's mod keeps a copy, and is made again once it differs
/// (a script added to a layout: the Renault E-Tech T's to the T 2024's, owner 2026-11-02).
pub const SCREEN_LAYOUTS_TEXT: &str = include_str!("../screen_layouts.txt");

/// All screen layouts, in `screen_layouts.txt` order (the order defines the texture sizes).
pub fn screen_layouts() -> &'static [ScreenLayout] {
    static LAYOUTS: LazyLock<Vec<ScreenLayout>> = LazyLock::new(|| parse_screen_layouts(SCREEN_LAYOUTS_TEXT));
    &LAYOUTS
}

/// The height WestPlay's page is laid out at on the layout at `index` (in [`screen_layouts`]), its width
/// [`SCREEN_WIDTH`]: the frame's own, but where the game shows the frame in another shape. The stock screen
/// (`generic`, WestPlay's only in the Scania S and R's 7" display) shows it on a display of 1.615:1 (its model's
/// screen piece: PLAN.md section C), stretching 16:9 to that: laid out at 1280 x 793, of that shape, and
/// squeezed into the frame by the app, the page shows as laid out (owner 2026-10-21). WestPlay's tablet, an iPad
/// Air 5 (owner 2026-10-27), shows the frame's 720 rows whole on its glass, 23.16 x 16.25 cm (1.425:1, its
/// model's: crates/setup tablet.rs): laid out at 1280 x 898. Oyuncuyusbis' coaches' displays, each the shape of its model's screen (its corners,
/// 2026-10-24): the Travego 16 SHD's 16.2 x 9.6 cm (1.691:1, both its bands), the Setra S 531 DT's 15.2 x 9.0 cm
/// (1.682:1), the MAN Lion's Coach's 15.3 x 9.3 cm (1.646:1); the Setra S 516 HD's tablet's, its own screen's no
/// more, 20.1 x 12.2 cm (1.648:1, 2026-10-26). ATS's trucks' own screens, by their scripts' screen areas until
/// measured in the cab: the Cascadias' and the Western Star 57X's 1440 x 540 (2.667:1, laid out 1280 x 480), the
/// Volvo VNL 2018's and VNR Electric's 800 x 480 (1.667:1), the Western Star 5700XE's 512 x 300 (1.707:1); the
/// Kenworth T680 2022's and the Volvo VNL 2025's are 16:9. ATS's Ford cars' (the Bronco's, the F-150's), 1280 x 800
/// shown whole (1.6:1).
pub fn page_height(index: usize) -> u32 {
    match screen_layouts().get(index).map(|layout| layout.id) {
        Some("scania-7") => 793,
        Some("generic") => 800,
        Some("tablet") => 898,
        Some("travego-16" | "travego-16-23") => 757,
        Some("setra-516") => 777,
        Some("setra-531") => 761,
        Some("man-lions-coach") => 778,
        Some("freightliner-cascadia" | "westernstar-57x" | "man-tgx-2020") => 480,
        Some("volvo-vnl-2018") => 768,
        Some("westernstar-5700xe") => 750,
        Some("ford-cars") => 800,
        _ => SCREEN_HEIGHT,
    }
}

/// The game's own folder in WestPlay's in Documents (`Documents\WestPlay`), by its SDK id: the mod built from it, its
/// tablet's and its mod screens' files (owner 2026-11-02: WestPlay in ETS2 too). ATS's (`ats`) are in WestPlay's folder
/// itself, where they were before ETS2 had them: `None`; ETS2's (`eut2`) in `ets2`.
pub fn westplay_game_folder(game_id: &str) -> Option<&'static str> {
    (game_id == "eut2").then_some("ets2")
}

/// Whether `id` is a slot for a mod vehicle's own screen found by setup (`screen_layouts.txt`'s `mod-1`...): which
/// mod's is in it is setup's choice, the mod's shape in [`MOD_SCREENS_FILE`].
pub fn is_mod_slot(id: &str) -> bool {
    id.strip_prefix("mod-").is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

/// The file in WestPlay's own folder, beside `westplay.scs`, of the mod screens' slots in use and the height the page
/// is laid out at in each (its width [`SCREEN_WIDTH`], the screen's shape): `mod-3 793`, a slot a line. Written by
/// setup with the mod, read by the app as the screen changes.
pub const MOD_SCREENS_FILE: &str = "mod_screens.txt";

/// The page's height in mod screen slot `id`, by [`MOD_SCREENS_FILE`]'s `text` (`None`: not in it, or not a height
/// a page is laid out at).
pub fn mod_page_height(text: &str, id: &str) -> Option<u32> {
    text.lines().find_map(|line| {
        let (slot, height) = line.trim().split_once(' ')?;
        let height: u32 = height.trim().parse().ok()?;
        (slot == id && (MOD_PAGE_HEIGHTS.0..=MOD_PAGE_HEIGHTS.1).contains(&height)).then_some(height)
    })
}

/// The heights a mod screen's page may be laid out at: from a wide screen's (8:3, as the Cascadia's) to a square's.
pub const MOD_PAGE_HEIGHTS: (u32, u32) = (480, 1280);

/// WestPlay's tablet's layout: a dashboard toy any truck can have (WestPlay shows on it in every truck), its
/// model showing the layout's texture itself.
pub const TABLET: &str = "tablet";

/// The tablet's layout's index in [`screen_layouts`] (layouts are added after it: not the last).
pub fn tablet_layout() -> usize {
    screen_layouts().iter().position(|layout| layout.id == TABLET).expect("screen_layouts.txt has the tablet")
}

/// The file in WestPlay's own folder, beside `westplay.scs`, of the vehicles WestPlay's tablet shows nothing in (owner
/// 2026-10-26: the tablet a hookup any vehicle's dashboard set takes, so blank where it mustn't show): their ids'
/// hashes ([`cityhash::city_hash64`]), each in hex on a line of its own. Written by setup with the mod, read by the
/// plugin as the truck changes.
pub const TABLET_APART_FILE: &str = "tablet_apart.txt";

/// The vehicle `id` (the SDK's, with or without `vehicle.`) among `marks`: its id's hash is, or one of its parts'
/// (each between dots).
pub fn vehicle_marked(id: &str, marks: &[u64]) -> bool {
    let id = id.strip_prefix("vehicle.").unwrap_or(id);
    std::iter::once(id).chain(id.split('.')).any(|part| marks.contains(&cityhash::city_hash64(part.as_bytes())))
}

/// [`TABLET_APART_FILE`]'s text for `marks`.
pub fn write_marks(marks: &[u64]) -> String {
    marks
        .iter()
        .map(|mark| {
            format!(
                "{mark:016x}
"
            )
        })
        .collect()
}

/// The marks in [`TABLET_APART_FILE`]'s `text`; a line that isn't one is passed over.
pub fn read_marks(text: &str) -> Vec<u64> {
    text.lines().filter_map(|line| u64::from_str_radix(line.trim(), 16).ok()).collect()
}

/// Index (in [`screen_layouts`]) of the layout whose screen texture has this size.
pub fn screen_layout_for_texture(width: u32, height: u32) -> Option<usize> {
    let index = height.checked_sub(SCREEN_HEIGHT)? as usize;
    (width == SCREEN_WIDTH && index < screen_layouts().len()).then_some(index)
}

/// The cab's mark: a fully transparent texture the mod adds to the dashboard scripts of every truck the tablet goes
/// in. The game draws a dashboard's script every frame the camera is in the cab, wherever the player looks, and
/// never from outside, as it draws the GPS screens' (whose WestPlay screen tells the camera in the cab): the tablet
/// is drawn with the cab's models, left out as the player looks away from it (owner 2026-10-25: the music muffled
/// as the head turned in the interior). Its size, no screen layout's texture's.
pub const CAB_MARK_WIDTH: u32 = SCREEN_WIDTH;
pub const CAB_MARK_HEIGHT: u32 = 1;

/// [`PluginBlock::truck_supported`]: a screen of WestPlay's drawn in the player's truck.
pub const TRUCK_SUPPORTED: u32 = 1;
/// [`PluginBlock::truck_supported`]: the truck's screen isn't WestPlay's (one other trucks share, WestPlay's only in
/// some), or its cab is drawn with the electrics on and no screen of WestPlay's layouts at all (a mod truck's own).
pub const TRUCK_UNSUPPORTED: u32 = 2;

/// The trucks WestPlay shows in on a layout that trucks it doesn't support share (SDK model ids, without the
/// `vehicle.` prefix). The stock GPS screen (`generic`, `ui/gps.sii`), which most trucks' interiors name, isn't one:
/// WestPlay's in every truck that has it (owner 2026-11-02: "every truck with a screen"), on the 7" Scania's part of it
/// until each truck's display is measured (the cab's Adjust Screen fits it meanwhile). The other layouts are their own
/// trucks' scripts.
const SHARED_LAYOUT_TRUCKS: &[(&str, &[&str])] = &[
    // The game's toy GPS (Cabin Accessories), WestPlay's on Oyuncuyusbis' Setra S 516 HD/2 and Shop Pisc Volvo FH23.
    ("setra-516", &["setra516hd", "pisc.fh23"]),
];

/// The trucks WestPlay shows in on the layout `id`, if it's one other trucks share ([`SHARED_LAYOUT_TRUCKS`]); none
/// otherwise (a layout of its own trucks' scripts).
pub fn layout_trucks(id: &str) -> &'static [&'static str] {
    SHARED_LAYOUT_TRUCKS.iter().find(|(layout, _)| *layout == id).map_or(&[], |(_, trucks)| *trucks)
}

/// Whether WestPlay shows on the layout at `index` (in [`screen_layouts`]) in the truck `truck_id` (the SDK's
/// id, with or without its `vehicle.` prefix): every other truck keeps the game's own screen.
pub fn screen_supported(index: usize, truck_id: &str) -> bool {
    let Some(layout) = screen_layouts().get(index) else { return false };
    let model = truck_id.strip_prefix("vehicle.").unwrap_or(truck_id);
    SHARED_LAYOUT_TRUCKS.iter().find(|(id, _)| *id == layout.id).is_none_or(|(_, trucks)| trucks.contains(&model))
}

fn parse_screen_layouts(text: &'static str) -> Vec<ScreenLayout> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(|line| {
            let mut fields = line.split_whitespace();
            let id = fields.next().unwrap_or_default();
            let gps_scripts: Vec<&'static str> = fields.collect();
            // Only the tablet and the mod screens' slots are drawn by no script of their own: any other line without
            // one is a mistake.
            assert!(
                !gps_scripts.is_empty() || id == TABLET || is_mod_slot(id),
                "screen_layouts.txt: expected `id gps-script...`, got {line:?}"
            );
            // Read once, for the program's life.
            ScreenLayout { id, gps_scripts: Box::leak(gps_scripts.into_boxed_slice()) }
        })
        .collect()
}

/// Keyed-mutex key of the shared frame texture (the same for both sides: the mutex is a plain lock).
pub const FRAME_KEY: u64 = 0;

/// Name of the shared frame texture. The generation changes whenever the app recreates the texture.
pub fn frame_texture_name(generation: u32) -> String {
    format!("Local\\WestPlay.Frame.v8.{generation}")
}

/// The phone in the game (owner 2026-11-01: "a phone that shows up in the game at a key"): its page's size, the
/// size of its own shared frame, which the plugin draws over the game's picture while it's out.
pub const PHONE_WIDTH: u32 = 340;
pub const PHONE_HEIGHT: u32 = 720;

/// Vertical iPad (portrait iPadOS) mode for the in-game handheld overlay (owner 2026-11-24).
pub const IPAD_WIDTH: u32 = 560;
pub const IPAD_HEIGHT: u32 = 760;

/// Active dimensions of the in-game handheld overlay (iPhone or vertical iPad), falling back to iPhone when unset.
pub fn phone_size(host: &HostBlock) -> (u32, u32) {
    let w = host.phone_width.load(Ordering::Acquire);
    let h = host.phone_height.load(Ordering::Acquire);
    if (w, h) == (IPAD_WIDTH, IPAD_HEIGHT) {
        (IPAD_WIDTH, IPAD_HEIGHT)
    } else {
        (PHONE_WIDTH, PHONE_HEIGHT)
    }
}

/// `HostBlock::phone_shown` while the phone is put away but its top shows for a notification (owner 2026-11-11:
/// as GTA RP's phones). A plugin from before it draws the phone whole meanwhile.
pub const PHONE_PEEKS: u32 = 2;

/// `HostBlock::phone_shown` while the phone's frame holds a paper to sign instead of the phone (owner 2026-11-11:
/// the cargo's nota fiscal): drawn large in the middle of the screen, and it has the mouse without the screen's key
/// being held.
pub const PHONE_PAPER: u32 = 3;

/// The cargo's papers (`PluginBlock::note_wanted`, `HostBlock::note_done`): the nota fiscal signed and collected
/// before the trailer is coupled (or the cargo loaded), and the recipient's signature before it's delivered.
pub const NOTE_PICKUP: u32 = 1;
pub const NOTE_DELIVERY: u32 = 2;
/// Not papers: the coupling's steps done by hand (owner 2026-11-19: "a drawing of the fifth wheel, the mouse on its
/// lock: pull it to uncouple, push it to couple; and the trailer's legs, cranked down and up as in real life").
/// Shown as the papers are, and answered as one: the same kind done, [`NOTE_LEFT`] put down.
pub const NOTE_LOCK_PULL: u32 = 3;
pub const NOTE_LOCK_PUSH: u32 = 4;
pub const NOTE_LEGS_UP: u32 = 5;
pub const NOTE_LEGS_DOWN: u32 = 6;
/// `HostBlock::note_done`: the paper was put down without being collected.
pub const NOTE_LEFT: u32 = 0xff;

/// Name of the phone's shared frame texture ([`PHONE_WIDTH`] x [`PHONE_HEIGHT`]), as [`frame_texture_name`].
pub fn phone_texture_name(generation: u32) -> String {
    format!("Local\\WestPlay.Phone.v1.{generation}")
}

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
    /// Layout of the most recently drawn WestPlay screen: its index in [`screen_layouts`] plus one, or 0
    /// when none has been drawn yet.
    pub screen_layout: AtomicU32,
    /// Game frame (`heartbeat` value) in which a WestPlay screen was last drawn.
    pub screen_frame: AtomicU64,
    /// Game frame in which the cab's mark ([`CAB_MARK_WIDTH`]) was last drawn: the camera in the cab then.
    pub cab_frame: AtomicU64,
    /// Whether the truck the player is in is one WestPlay shows in, as the plugin last saw ([`TRUCK_SUPPORTED`],
    /// [`TRUCK_UNSUPPORTED`]; 0: not known yet, since the truck changed).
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
    /// The paper the player asked for at the clerk by the trailer ([`NOTE_PICKUP`], [`NOTE_DELIVERY`]; 0: none):
    /// the app shows it to sign ([`PHONE_PAPER`]) until the plugin takes it back.
    pub note_wanted: AtomicU32,
    /// The fuel the player filled by hand, to pay at the pump's attendant ([`FuelBill`]; its `id` 0: none asked):
    /// the app shows it on the phone's Nupay to pay ([`PHONE_PAPER`]) until the plugin takes it back.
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
    /// packed by [`pack_windows_open`] (left & right window `0.0..=1.0`, `bit 31 = 1` when valid).
    pub windows_open: AtomicU32,
    /// Live truck gearbox & H-shifter state published by the plugin (`telemetry.rs`):
    /// packed by [`pack_gearbox_state`] (shifter type, forward/reverse gear counts, range/caixa,
    /// splitter reduzida/normal, H-shifter slot, RPM limit).
    pub gearbox_state: AtomicU32,
}

/// Shifter type reported by SCS SDK `"controls"` -> `"shifter.type"`.
#[repr(u8)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ShifterKind {
    #[default]
    Arcade = 0,
    Automatic = 1,
    Sequential = 2,
    HShifter = 3,
}

impl ShifterKind {
    pub fn from_u8(v: u8) -> Self {
        match v & 3 {
            1 => Self::Automatic,
            2 => Self::Sequential,
            3 => Self::HShifter,
            _ => Self::Arcade,
        }
    }
}

/// Live gearbox & range/splitter snapshot unpacked from [`PluginBlock::gearbox_state`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GearboxSnapshot {
    pub shifter: ShifterKind,
    /// Total forward gears on this transmission (e.g. 6, 12, 14, 16, 18).
    pub forward_gears: u8,
    /// Total reverse gears on this transmission (e.g. 1, 2, 4).
    pub reverse_gears: u8,
    /// True when the transmission / H-shifter has a Range (Caixa Baixa / Caixa Alta) split.
    pub has_range: bool,
    /// True = Caixa Alta (2ª caixa), False = Caixa Baixa (1ª caixa).
    pub range_high: bool,
    /// True when the transmission / H-shifter has a Splitter (Reduzida / Normal).
    pub has_split: bool,
    /// True = Normal (Alta / H), False = Reduzida (Baixa / L).
    pub split_high: bool,
    /// True when currently in crawler gear (C1/C2 on 14/18-speed boxes).
    pub crawler: bool,
    /// Active H-shifter gate slot (`0` = neutral, `1..=15`).
    pub slot: u8,
    /// Engine RPM limit in hundreds (e.g. `25` = 2500 RPM).
    pub rpm_limit_100: u8,
}

/// Bit-packs [`GearboxSnapshot`] into [`PluginBlock::gearbox_state`] (`bit 31 = 1` when valid).
pub fn pack_gearbox_state(g: GearboxSnapshot) -> u32 {
    (1u32 << 31)
        | u32::from((g.shifter as u8) & 0x3)
        | (u32::from(g.forward_gears.min(31)) << 2)
        | (u32::from(g.reverse_gears.min(7)) << 7)
        | (u32::from(g.has_range) << 10)
        | (u32::from(g.range_high) << 11)
        | (u32::from(g.has_split) << 12)
        | (u32::from(g.split_high) << 13)
        | (u32::from(g.crawler) << 14)
        | (u32::from(g.slot.min(15)) << 15)
        | (u32::from(g.rpm_limit_100.min(63)) << 19)
}

/// Unpacks [`PluginBlock::gearbox_state`] if published (`bit 31 == 1`).
pub fn unpack_gearbox_state(bits: u32) -> Option<GearboxSnapshot> {
    if (bits & (1u32 << 31)) == 0 {
        return None;
    }
    Some(GearboxSnapshot {
        shifter: ShifterKind::from_u8((bits & 0x3) as u8),
        forward_gears: ((bits >> 2) & 0x1F) as u8,
        reverse_gears: ((bits >> 7) & 0x7) as u8,
        has_range: (bits & (1 << 10)) != 0,
        range_high: (bits & (1 << 11)) != 0,
        has_split: (bits & (1 << 12)) != 0,
        split_high: (bits & (1 << 13)) != 0,
        crawler: (bits & (1 << 14)) != 0,
        slot: ((bits >> 15) & 0xF) as u8,
        rpm_limit_100: ((bits >> 19) & 0x3F) as u8,
    })
}

/// Bit-packs live truck left & right window opening (`0.0` = closed .. `1.0` = fully open) for [`PluginBlock::windows_open`].
pub fn pack_windows_open(left: f32, right: f32) -> u32 {
    let l = (left.clamp(0.0, 1.0) * 1000.0).round() as u32;
    let r = (right.clamp(0.0, 1.0) * 1000.0).round() as u32;
    (1u32 << 31) | ((r & 0x3FF) << 16) | (l & 0x3FF)
}

/// Unpacks [`PluginBlock::windows_open`] into `(left, right)` in `0.0..=1.0` if published (`bit 31 == 1`).
pub fn unpack_windows_open(bits: u32) -> Option<(f32, f32)> {
    if (bits & (1u32 << 31)) == 0 {
        return None;
    }
    let l = ((bits & 0x3FF).min(1000) as f32) / 1000.0;
    let r = (((bits >> 16) & 0x3FF).min(1000) as f32) / 1000.0;
    Some((l, r))
}

impl PluginBlock {
    pub fn keybind_press_slot(&self, keybind: Keybind) -> &AtomicU32 {
        match keybind {
            Keybind::RoughRoad => &self.rough_road_presses,
            other => &self.keybind_presses[other as usize],
        }
    }
}

/// The fuel filled by hand at a pump, as its meter said it (owner 2026-11-12: "pay at the attendant, on the phone"):
/// a number of its own (the host answers it, [`HostBlock::fuel_paid`]), how much (litres, or gallons), the price for
/// one and the total, in the money the game's pump showed (its sign: `R$`, `$`, `€`).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FuelBill {
    pub id: u32,
    /// 1: the amount is gallons (the American game), 0: litres.
    pub gallons: u32,
    pub amount: f32,
    pub price: f32,
    pub total: f32,
    pub sign: FixedStr<8>,
}

/// [`HostBlock::fuel_paid`]: the bill put down on the phone without paying (its id with this bit).
pub const FUEL_NOT_PAID: u32 = 0x8000_0000;

/// How many of the latest money events the bridge keeps: more than a player makes between two looks of the app.
pub const MONEY_EVENTS: usize = 16;

/// The money the game moved (the SDK's gameplay events): how many so far, and the latest of them, the `n`th at
/// `events[n % MONEY_EVENTS]`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MoneyEvents {
    pub count: u64,
    pub events: [MoneyEvent; MONEY_EVENTS],
}

/// One sum of money the game moved: what for ([`MoneyKind`]), how much (dollars, an expense negative), about what
/// (the cargo, the offence, where to), and when in the game (minutes, as `Telemetry::game_time`).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MoneyEvent {
    pub kind: u32,
    pub game_time: u32,
    pub amount: i64,
    pub detail: FixedStr<64>,
}

/// What a [`MoneyEvent`] was (its `kind`), as the SDK's gameplay event ids.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum MoneyKind {
    /// `job.delivered`: the job's revenue.
    Delivered = 1,
    /// `job.cancelled`: its penalty.
    Cancelled = 2,
    /// `player.fined`.
    Fined = 3,
    /// `player.tollgate.paid`.
    Toll = 4,
    /// `player.use.ferry`.
    Ferry = 5,
    /// `player.use.train`.
    Train = 6,
}

impl MoneyKind {
    pub const ALL: [MoneyKind; 6] =
        [Self::Delivered, Self::Cancelled, Self::Fined, Self::Toll, Self::Ferry, Self::Train];

    pub fn from_code(code: u32) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| *kind as u32 == code)
    }

    /// Its name for the pages (`delivered`…).
    pub fn name(self) -> &'static str {
        match self {
            Self::Delivered => "delivered",
            Self::Cancelled => "cancelled",
            Self::Fined => "fined",
            Self::Toll => "toll",
            Self::Ferry => "ferry",
            Self::Train => "train",
        }
    }
}

/// The most of TruckersMP's players around the player the bridge carries (its streaming range holds far fewer).
pub const NEARBY_MAX: usize = 128;

/// A TruckersMP player around the player, as TruckersMP's SDK gives them: their number on the server (the
/// same as its map feed's `PlayerId`), where their vehicle is (world x and z, metres) and its heading (the
/// game's, in turns, 0..1).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct NearbyPlayer {
    pub id: i32,
    pub heading: f32,
    pub x: f64,
    pub z: f64,
}

/// The players around the player under TruckersMP, written each few frames by the plugin: the game server's
/// id (TruckersMP's; 0: not connected), the player's own number on it (`-1`: not known), and the first
/// `count` of `players`. `frame` is the game frame it was written in (the plugin's heartbeat): one standing
/// still is from a game gone, or not under TruckersMP.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Nearby {
    pub frame: u64,
    pub server: u64,
    pub local: i32,
    pub count: u32,
    pub players: [NearbyPlayer; NEARBY_MAX],
}

impl Default for Nearby {
    fn default() -> Self {
        Self { frame: 0, server: 0, local: -1, count: 0, players: [NearbyPlayer::default(); NEARBY_MAX] }
    }
}

impl Nearby {
    /// The players it holds.
    pub fn players(&self) -> &[NearbyPlayer] {
        &self.players[..(self.count as usize).min(NEARBY_MAX)]
    }
}

/// Single-producer, single-consumer queue of `N` key codes in shared memory (`N` a power of two, so the
/// counters wrap cleanly). When full, new keys are dropped.
#[repr(C)]
pub struct KeyQueue<const N: usize = 16> {
    head: AtomicU32,
    tail: AtomicU32,
    keys: [AtomicU32; N],
}

impl<const N: usize> KeyQueue<N> {
    const LEN: u32 = {
        assert!(N.is_power_of_two() && N <= 1 << 16);
        N as u32
    };

    /// Must only be called from one writer at a time. Returns false if the queue was full.
    pub fn push(&self, key: u32) -> bool {
        let tail = self.tail.load(Ordering::Relaxed);
        if tail.wrapping_sub(self.head.load(Ordering::Acquire)) >= Self::LEN {
            return false;
        }
        self.keys[(tail % Self::LEN) as usize].store(key, Ordering::Relaxed);
        self.tail.store(tail.wrapping_add(1), Ordering::Release);
        true
    }

    /// Must only be called from one reader at a time.
    pub fn pop(&self) -> Option<u32> {
        let head = self.head.load(Ordering::Relaxed);
        if head == self.tail.load(Ordering::Acquire) {
            return None;
        }
        let key = self.keys[(head % Self::LEN) as usize].load(Ordering::Relaxed);
        self.head.store(head.wrapping_add(1), Ordering::Release);
        Some(key)
    }
}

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

/// Written by the app.
#[repr(C)]
pub struct HostBlock {
    pub pid: AtomicU32,
    /// Incremented regularly while the app runs.
    pub heartbeat: AtomicU64,
    /// Generation of the shared frame texture ([`frame_texture_name`]); 0 when there is none.
    pub frame_generation: AtomicU32,
    pub frame_width: AtomicU32,
    pub frame_height: AtomicU32,
    /// Incremented after each frame written to the shared texture.
    pub frame_seq: AtomicU64,
    /// 1 while WestPlay should cover the truck's screen; 0 shows the game's original screen.
    pub screen_enabled: AtomicU32,
    /// The key the player holds to use the screen (a Windows virtual-key code, from the app's settings);
    /// 0 until the app has set it, meaning [`DEFAULT_INTERACTION_KEY`].
    pub interaction_key: AtomicU32,
    /// 1: the interaction key is pressed once to use the screen and again to stop (toggled), not held.
    pub interaction_toggle: AtomicU32,
    /// Each [`Keybind`]'s key ([`keybind_value`], first 6): kept at fixed size 6 so existing offsets never shift.
    pub keybinds: [AtomicU32; 6],
    /// The phone's shared frame ([`phone_texture_name`]), as `frame_generation` and `frame_seq` the screen's.
    pub phone_generation: AtomicU32,
    pub phone_seq: AtomicU64,
    /// 1 while the phone is out: the plugin draws it over the game. [`PHONE_PEEKS`] while it's put away with a
    /// notification on it: only its top is drawn, at the bottom of the screen, and it takes no mouse or keys.
    pub phone_shown: AtomicU32,
    /// The truck's commands held from the phone now ([`TRUCK_COMMANDS`], bit by bit): the plugin's input device
    /// gives each to the game as held.
    pub truck_commands: AtomicU64,
    /// 1 while the Modo Personagem is on (the app's settings): F8 walks with the truck stopped. Off by default.
    pub character_enabled: AtomicU32,
    /// The mouse's speed while walking, in percent ([`CHARACTER_SENSITIVITY`]); 0 until the app has set it.
    pub character_sensitivity: AtomicU32,
    /// The key getting out of the truck and back in (a Windows virtual-key code); 0 until the app has set it
    /// (F8 then).
    pub character_key: AtomicU32,
    /// The person walking: one more than its place in [`CHARACTER_PEOPLE`]; 0 until the app has set it.
    pub character_person: AtomicU32,
    /// The key hints bar over the game (what can be done now: get out, back in, the phone, the screen): 2 hidden
    /// in the app's settings, else shown (0 until the app has set it).
    pub character_hints: AtomicU32,
    /// The key showing and hiding the key hints bar in the game (a Windows virtual-key code); 0: none.
    pub character_hints_key: AtomicU32,
    /// The paper the player collected, signed ([`NOTE_PICKUP`], [`NOTE_DELIVERY`]) or put down ([`NOTE_LEFT`]):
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
    /// The fuel bill paid on the phone (its [`FuelBill::id`]), or put down unpaid (with [`FUEL_NOT_PAID`]): the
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
    /// of the presses (above the low byte) and the last one ([`CAMERA_NUDGE_BACK`]…); the plugin keeps each truck's
    /// and trailer's own.
    pub camera_nudge: AtomicU32,
    /// MaxDevMod's own floating screen in the cab (owner 2026-11-20: "a screen of our own, in any truck, no accessory"):
    /// a count of the presses (above the low byte) and the last one ([`FLOAT_TOGGLE`]…). The plugin keeps whether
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
    /// bits 1-2 its corner ([`BRAKE_HUD_BOTTOM_LEFT`]…), bits 3-4 its size (0 small, 1 medium, 2 large),
    /// bit 5 shown while walking in Modo Personagem (0 hides it on foot).
    pub brake_hud: AtomicU32,
    /// The brake left from which the dashboard's warning sounds, as the player chose its temperature on the phone
    /// (owner 2026-11-21: "an option for when the alarm comes"): an `f32`'s bits; 0, not said
    /// ([`BRAKE_ALARM_STRENGTH`]).
    pub brake_alarm: AtomicU32,
    /// Keybind for `Keybind::RoughRoad` (appended at end to preserve shared-memory layout compatibility).
    pub rough_road_key: AtomicU32,
    /// Active width and height of the in-game handheld shared texture (iPhone or vertical iPad).
    pub phone_width: AtomicU32,
    pub phone_height: AtomicU32,
    /// Live 3D dirt config: bits 0..2 intensity (0=off,1=light,2=realistic,3=intense), bit 2 = simulate
    /// station wash (1=yes, 0=wash anywhere), bits 8..16 rain pct (0..100), bit 16 = configured.
    pub dirt_config: AtomicU32,
    /// Incremented by the host whenever the player taps Wash on the phone.
    pub dirt_wash_seq: AtomicU32,
    /// Live native truck LOW-beam headlight configuration (applied immediately in RAM every frame without restarting):
    /// bit 63 = configured, bits 0..4 = low color (0..=7), bits 8..16 = intensity %,
    /// bits 16..24 = range %, bits 24..32 = spread angle %, bits 32..40 = pitch offset + 16 (degrees).
    pub headlight_beam: AtomicU64,
    /// Live native truck HIGH-beam (+ aux) headlight configuration, completely independent from low beam:
    /// bit 63 = configured, bits 0..4 = high color (0=SameAsLow, 1..=8=Original..Purple),
    /// bits 8..16 = intensity %, bits 16..24 = range %, bits 24..32 = spread angle %,
    /// bits 32..40 = pitch offset + 16 (degrees).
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
}

/// Unpacked live Gear HUD configuration from [`HostBlock::gear_hud`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GearHudConfig {
    pub enabled: bool,
    pub corner: u8,
    pub size: u8,
    pub on_foot: bool,
    pub show_rpm: bool,
    pub offset_x: i8,
    pub offset_y: i8,
    pub scale_pct: u8,
    pub opacity_pct: u8,
}

/// Bit-packs [`GearHudConfig`] into [`HostBlock::gear_hud`].
pub fn pack_gear_hud(c: GearHudConfig) -> u64 {
    let ox = (c.offset_x.clamp(-50, 50) as i16 + 64) as u64;
    let oy = (c.offset_y.clamp(-50, 50) as i16 + 64) as u64;
    let sc = u64::from(c.scale_pct.clamp(60, 180));
    let op = u64::from(c.opacity_pct.clamp(35, 100));
    (1u64 << 63)
        | u64::from(c.enabled)
        | (u64::from(c.corner & 3) << 1)
        | (u64::from(c.size.min(2)) << 3)
        | (u64::from(c.on_foot) << 5)
        | (u64::from(c.show_rpm) << 6)
        | ((ox & 0xFF) << 8)
        | ((oy & 0xFF) << 16)
        | ((sc & 0xFF) << 24)
        | ((op & 0xFF) << 32)
}

/// Unpacks [`HostBlock::gear_hud`] if configured (`bit 63 == 1`).
pub fn unpack_gear_hud(bits: u64) -> Option<GearHudConfig> {
    if (bits & (1u64 << 63)) == 0 {
        return None;
    }
    let ox = (((bits >> 8) & 0xFF) as i16 - 64).clamp(-50, 50) as i8;
    let oy = (((bits >> 16) & 0xFF) as i16 - 64).clamp(-50, 50) as i8;
    let sc = (((bits >> 24) & 0xFF) as u8).clamp(60, 180);
    let op = (((bits >> 32) & 0xFF) as u8).clamp(35, 100);
    Some(GearHudConfig {
        enabled: (bits & 1) != 0,
        corner: ((bits >> 1) & 3) as u8,
        size: (((bits >> 3) & 3) as u8).min(2),
        on_foot: (bits & (1 << 5)) != 0,
        show_rpm: (bits & (1 << 6)) != 0,
        offset_x: ox,
        offset_y: oy,
        scale_pct: sc,
        opacity_pct: op,
    })
}

/// Bit-packs live bodywork rain-droplet settings for [`HostBlock::rain_drops_config`].
pub fn pack_rain_drops_config(intensity: u8, test_mode: bool, active_rain_pct: u8) -> u32 {
    (1u32 << 31)
        | u32::from(intensity.min(3))
        | (u32::from(test_mode) << 4)
        | (u32::from(active_rain_pct.min(100)) << 8)
}

/// Unpacks [`HostBlock::rain_drops_config`] into `(intensity 0..=3, test_mode, active_rain_pct 0..=100)`.
pub fn unpack_rain_drops_config(bits: u32) -> Option<(u8, bool, u8)> {
    if (bits & (1u32 << 31)) == 0 {
        return None;
    }
    let intensity = ((bits & 0x7) as u8).min(3);
    let test_mode = (bits & (1 << 4)) != 0;
    let rain_pct = (((bits >> 8) & 0xFF) as u8).min(100);
    Some((intensity, test_mode, rain_pct))
}

/// Bit-packs live single-beam headlight parameters for [`HostBlock::headlight_beam`] / [`HostBlock::headlight_high_beam`].
pub fn pack_headlight_beam(color: u8, intensity: u16, range: u16, angle: u16, pitch: i8) -> u64 {
    let c = u64::from(color.min(8));
    let i = u64::from(intensity.clamp(40, 220));
    let r = u64::from(range.clamp(60, 220));
    let a = u64::from(angle.clamp(70, 140));
    let p = u64::from((pitch.clamp(-3, 3) + 16) as u8);
    (1u64 << 63) | c | (i << 8) | (r << 16) | (a << 24) | (p << 32)
}

/// Unpacks [`HostBlock::headlight_beam`] or [`HostBlock::headlight_high_beam`] if configured (`bit 63 == 1`).
pub fn unpack_headlight_beam(bits: u64) -> Option<(u8, u16, u16, u16, i8)> {
    if (bits & (1u64 << 63)) == 0 {
        return None;
    }
    let color = (bits & 0xF) as u8;
    let intensity = (((bits >> 8) & 0xFF) as u16).clamp(40, 220);
    let range = (((bits >> 16) & 0xFF) as u16).clamp(60, 220);
    let angle = (((bits >> 24) & 0xFF) as u16).clamp(70, 140);
    let pitch = (((bits >> 32) & 0xFF) as i16 - 16).clamp(-3, 3) as i8;
    Some((color.min(8), intensity, range, angle, pitch))
}

impl HostBlock {
    pub fn keybind_slot(&self, keybind: Keybind) -> &AtomicU32 {
        match keybind {
            Keybind::RoughRoad => &self.rough_road_key,
            other => &self.keybinds[other as usize],
        }
    }
}

/// Brake fade: the brake left from which it counts as gone (owner 2026-11-21: "under 380 °C there was almost no
/// brake already, and no sound": the weakened brake never heats the discs to the least, 400 °C, so the alarm
/// waited for nothing). About 0.38 is 360 °C on the realistic level, the brake almost gone (owner: "the Toyota
/// warning right at the end, around 360 °C"): the dashboard's warning and the phone's "no brakes" from here.
pub const BRAKE_ALARM_STRENGTH: f32 = 0.38;
/// The grinding braking from about 320 °C (0.6), as the discs go from orange to red (owner 2026-11-21).
pub const BRAKE_SQUEAL_STRENGTH: f32 = 0.6;
/// The phone's first word, "overheating", a little before (about 280 °C).
pub const BRAKE_HOT_STRENGTH: f32 = 0.85;

/// The brakes' HUD's corners (`HostBlock::brake_hud` bits 1-2).
pub const BRAKE_HUD_BOTTOM_LEFT: u32 = 0;
pub const BRAKE_HUD_BOTTOM_RIGHT: u32 = 1;
pub const BRAKE_HUD_TOP_LEFT: u32 = 2;
pub const BRAKE_HUD_TOP_RIGHT: u32 = 3;

/// [`HostBlock::float_screen`]'s presses: on or off, moved (in the truck's axes: forward, back, up, down, left,
/// right), turned (yaw left or right, tilted up or down, rolled left or right), or as it was.
pub const FLOAT_TOGGLE: u32 = 1;
pub const FLOAT_FORWARD: u32 = 2;
pub const FLOAT_BACK: u32 = 3;
pub const FLOAT_UP: u32 = 4;
pub const FLOAT_DOWN: u32 = 5;
pub const FLOAT_LEFT: u32 = 6;
pub const FLOAT_RIGHT: u32 = 7;
pub const FLOAT_TURN_LEFT: u32 = 8;
pub const FLOAT_TURN_RIGHT: u32 = 9;
pub const FLOAT_TILT_UP: u32 = 10;
pub const FLOAT_TILT_DOWN: u32 = 11;
pub const FLOAT_ROLL_LEFT: u32 = 12;
pub const FLOAT_ROLL_RIGHT: u32 = 13;
pub const FLOAT_RESET: u32 = 14;
/// Its size (owner 2026-11-20: made smaller by pushing it forward, it stood behind the dashboard and slid as the head
/// moved): bigger or smaller, 5% a press.
pub const FLOAT_BIGGER: u32 = 15;
pub const FLOAT_SMALLER: u32 = 16;

/// [`HostBlock::camera_nudge`]'s presses: the camera further back, forward, up, down, or as it was.
pub const CAMERA_NUDGE_BACK: u32 = 1;
pub const CAMERA_NUDGE_FORWARD: u32 = 2;
pub const CAMERA_NUDGE_UP: u32 = 3;
pub const CAMERA_NUDGE_DOWN: u32 = 4;
pub const CAMERA_NUDGE_RESET: u32 = 5;
/// Turned (owner 2026-11-20): looking up or down, to the left or right, and seeing wider or narrower.
pub const CAMERA_NUDGE_TILT_UP: u32 = 6;
pub const CAMERA_NUDGE_TILT_DOWN: u32 = 7;
pub const CAMERA_NUDGE_TURN_LEFT: u32 = 8;
pub const CAMERA_NUDGE_TURN_RIGHT: u32 = 9;
pub const CAMERA_NUDGE_WIDER: u32 = 10;
pub const CAMERA_NUDGE_NARROWER: u32 = 11;
/// Sideways shift (left/right), lateral tilt (roll), and fast 50 cm distance steps for long trailers (owner 2026-11-24).
pub const CAMERA_NUDGE_LEFT: u32 = 12;
pub const CAMERA_NUDGE_RIGHT: u32 = 13;
pub const CAMERA_NUDGE_ROLL_LEFT: u32 = 14;
pub const CAMERA_NUDGE_ROLL_RIGHT: u32 = 15;
pub const CAMERA_NUDGE_BACK_FAR: u32 = 16;
pub const CAMERA_NUDGE_FORWARD_FAR: u32 = 17;

/// The virtual mirrors shown (`HostBlock::virtual_mirrors`): none, the right one only, the left one only, both.
pub const VIRTUAL_MIRRORS_NONE: u32 = 1;
pub const VIRTUAL_MIRRORS_RIGHT: u32 = 2;
pub const VIRTUAL_MIRRORS_LEFT: u32 = 3;
pub const VIRTUAL_MIRRORS_BOTH: u32 = 4;

/// The Modo Personagem's mouse speeds while walking, in percent: the least, the most, and where it starts.
pub const CHARACTER_SENSITIVITY: (u32, u32, u32) = (10, 200, 50);

/// The Modo Personagem's key getting out and back in, if the player chose none: F8.
pub const CHARACTER_KEY: u32 = 0x77;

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
    ];
}

pub const KEYBIND_COUNT: usize = 7;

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

/// A change to the game's GPS route the app asks for (Maps' search: go, add a stop, end the route): the app
/// writes the request, the plugin the answer. The game's own route: its waypoints, on its map, planned by
/// its GPS, changed there as any other.
#[repr(C)]
pub struct RouteBlock {
    /// What to do (a [`RouteAction`] code) and at which map node (its uid, as in the map's files), both
    /// written before `request` changes.
    pub action: AtomicU32,
    pub node: AtomicU64,
    /// Incremented by the app for each new request.
    pub request: AtomicU32,
    /// The plugin: the `request` it last answered, and how (a [`RouteAnswer`] code), `answer` written first.
    pub answered: AtomicU32,
    pub answer: AtomicI32,
    /// [`RouteAction::Follow`]'s waypoints (map node uids), in route order: the first `via_count`, written
    /// before `request` changes.
    pub vias: [AtomicU64; MAX_VIAS],
    pub via_count: AtomicU32,
}

/// The most waypoints a [`RouteAction::Follow`] holds a route with: the game takes ten, the destination one of
/// them.
pub const MAX_VIAS: usize = 9;

/// What the app asks of the game's route.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum RouteAction {
    /// A waypoint at the node, before a job's destination.
    AddStop = 1,
    /// The route to the node alone (as the game's map with a single waypoint); not while on a job, whose
    /// destination the game keeps.
    Go = 2,
    /// No more waypoints: to a job's destination still, or no route at all.
    End = 3,
    /// The route to the node through the waypoints `vias` (in order), as WestPlay planned it: the route the
    /// player picked, held by them. Not while on a job.
    Follow = 4,
}

impl RouteAction {
    pub fn from_code(code: u32) -> Option<Self> {
        [Self::AddStop, Self::Go, Self::End, Self::Follow].into_iter().find(|action| *action as u32 == code)
    }
}

/// How the plugin answered a route request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum RouteAnswer {
    Done = 1,
    /// Already one of the route's waypoints.
    AlreadyThere = 2,
    /// On a job, whose destination the game keeps: only stops can be added.
    OnJob = -5,
    /// The route has as many waypoints as the game allows.
    Full = -3,
    /// The game has no node with that uid.
    NoSuchNode = -2,
    /// The game's code isn't the version WestPlay knows: nothing was done.
    Unsupported = -1,
    /// The game's route wasn't as expected, or the request made no sense: nothing was done.
    Unexpected = -4,
}

impl RouteAnswer {
    pub fn from_code(code: i32) -> Option<Self> {
        [Self::Done, Self::AlreadyThere, Self::OnJob, Self::Full, Self::NoSuchNode, Self::Unsupported, Self::Unexpected]
            .into_iter()
            .find(|answer| *answer as i32 == code)
    }
}

/// Live in-memory job market file written atomically by the plugin inside `Documents\WestPlay\` when the phone
/// app refreshes the job board.
pub const JOB_MARKET_FILE: &str = "job_market.json";

/// Phone Job Market (Bolsa de Fretes) RPC block: the host asks the plugin to snapshot live Freight / Cargo / Quick
/// offers or accept a chosen offer on the game's main thread without opening the game menu or restarting.
#[repr(C)]
pub struct JobMarketBlock {
    /// Action requested by the host ([`JobMarketAction`]).
    pub action: AtomicU32,
    /// Market tab for `Accept` ([`JobMarketMode`]).
    pub mode: AtomicU32,
    /// Live `company_u*` pointer from the latest snapshot (re-validated against live `economy_u->companies`).
    pub company_ptr: AtomicU64,
    /// Live `job_offer_data_u*` / `cargo_offer_data_u*` pointer from the latest snapshot (re-validated before call).
    pub offer_ptr: AtomicU64,
    /// Incremented by the host (Release) after setting the fields above.
    pub request: AtomicU32,
    /// Set to `request` by the plugin (Release) after writing `answer` (and `snapshot_seq` on Refresh).
    pub answered: AtomicU32,
    /// Result code ([`JobMarketAnswer`]).
    pub answer: AtomicI32,
    /// Incremented whenever the plugin writes a fresh [`JOB_MARKET_FILE`].
    pub snapshot_seq: AtomicU32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum JobMarketAction {
    /// Read live offers from `economy_u->companies` and write [`JOB_MARKET_FILE`].
    Refresh = 1,
    /// Accept `(company_ptr, offer_ptr)` in `mode` directly via the game's native take-job function.
    Accept = 2,
    /// Cancel the player's currently active job via the game's native `cancel_player_job` function.
    Cancel = 3,
}

impl JobMarketAction {
    pub fn from_code(code: u32) -> Option<Self> {
        [Self::Refresh, Self::Accept, Self::Cancel].into_iter().find(|a| *a as u32 == code)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum JobMarketMode {
    /// Freight Market (frete normal com caminhão próprio e carreta da empresa).
    Freight = 0,
    /// Cargo Market (mercado de cargas com carreta própria acoplada).
    Cargo = 1,
    /// Quick Job (trabalho rápido com caminhão da empresa).
    Quick = 2,
}

impl JobMarketMode {
    pub fn from_code(code: u32) -> Option<Self> {
        [Self::Freight, Self::Cargo, Self::Quick].into_iter().find(|m| *m as u32 == code)
    }

    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "freight" => Some(Self::Freight),
            "cargo" => Some(Self::Cargo),
            "quick" => Some(Self::Quick),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Freight => "freight",
            Self::Cargo => "cargo",
            Self::Quick => "quick",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum JobMarketAnswer {
    Ok = 1,
    Unsupported = -1,
    Multiplayer = -2,
    OnJob = -3,
    NoTruck = -4,
    NoTrailer = -5,
    OfferExpired = -6,
    NotReady = -7,
    Failed = -8,
}

impl JobMarketAnswer {
    pub fn from_code(code: i32) -> Option<Self> {
        [
            Self::Ok,
            Self::Unsupported,
            Self::Multiplayer,
            Self::OnJob,
            Self::NoTruck,
            Self::NoTrailer,
            Self::OfferExpired,
            Self::NotReady,
            Self::Failed,
        ]
        .into_iter()
        .find(|a| *a as i32 == code)
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::Unsupported => "unsupported",
            Self::Multiplayer => "multiplayer",
            Self::OnJob => "onJob",
            Self::NoTruck => "noTruck",
            Self::NoTrailer => "noTrailer",
            Self::OfferExpired => "offerExpired",
            Self::NotReady => "notReady",
            Self::Failed => "failed",
        }
    }
}

/// Maximum number of active bank loans mirrored live from `bank_u->loans`.
pub const LIVE_LOANS_MAX: usize = 16;
/// Maximum number of bank loan offers mirrored live from `bank_data_u->loan_offers`.
pub const LIVE_OFFERS_MAX: usize = 16;

/// One active in-game bank loan read live from `bank_loan_u`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LiveLoan {
    /// Remaining principal owed (`bank_loan_u::amount`).
    pub amount: i64,
    /// Initial loan amount (`bank_loan_u::original_amount`).
    pub original_amount: i64,
    /// Exact daily installment (principal + interest) computed with ETS2/ATS's native formula.
    pub daily_payment: i64,
    /// Daily principal reduction (`ceil(original_amount / days_total)`).
    pub daily_principal: i64,
    /// Game time (minutes) when the loan was taken (`bank_loan_u::time_stamp`).
    pub time_stamp: u32,
    /// Duration in weeks (`bank_loan_u::duration`, e.g. 5 = 35 days, 10 = 70 days).
    pub duration_weeks: u32,
    /// Annual interest rate (e.g. `0.12` = 12%).
    pub interest_rate: f32,
    /// Total daily installments (`duration_weeks * 7`).
    pub days_total: u32,
    /// Daily installments already paid.
    pub days_paid: u32,
    /// Daily installments still remaining.
    pub days_remaining: u32,
    /// 1 if the player currently has enough funds to pay off this loan (`money_account >= amount + min_after_repay`).
    pub can_repay: u32,
    pub _pad: u32,
}

/// One in-game bank loan offer read live from `bank_data_u->loan_offers`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LiveLoanOffer {
    pub amount: i64,
    pub daily_payment: i64,
    pub total_repayment: i64,
    pub index: u32,
    /// Duration in weeks (`bank_loan_data_u::duration`; days = `duration_weeks * 7`).
    pub duration_weeks: u32,
    pub interest_rate: f32,
    /// 1 if the player can take this loan right now (`app_enabled` and fits in `available_credit`).
    pub can_take: u32,
}

/// Live snapshot of the game's `bank_u` & `bank_data_u`, updated continuously by the plugin in memory.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LiveBank {
    /// 1 when populated from a live running game's `economy_u->bank`.
    pub valid: u32,
    /// 1 when the in-game bank is unlocked (`bank_u::app_enabled != 0`).
    pub app_enabled: u32,
    pub game_time: u32,
    pub payment_timer: u32,
    /// Exact live in-game account balance (`bank_u::money_account`).
    pub balance: i64,
    /// Total maximum credit line (`bank_u::loan_limit`).
    pub loan_limit: i64,
    /// Remaining credit available to borrow right now.
    pub available_credit: i64,
    /// Minimum balance the game requires to remain after repaying a loan (`bank_data_u::min_after_loan_repay`).
    pub min_after_repay: i32,
    pub loans_count: u32,
    pub offers_count: u32,
    pub _pad: u32,
    pub loans: [LiveLoan; LIVE_LOANS_MAX],
    pub offers: [LiveLoanOffer; LIVE_OFFERS_MAX],
}

impl Default for LiveBank {
    fn default() -> Self {
        Self {
            valid: 0,
            app_enabled: 0,
            game_time: 0,
            payment_timer: 0,
            balance: 0,
            loan_limit: 0,
            available_credit: 0,
            min_after_repay: 0,
            loans_count: 0,
            offers_count: 0,
            _pad: 0,
            loans: [LiveLoan::default(); LIVE_LOANS_MAX],
            offers: [LiveLoanOffer::default(); LIVE_OFFERS_MAX],
        }
    }
}

/// Phone Nupay live Bank RPC & telemetry block: keeps balance, active loans, and game loan offers synced
/// directly from memory and lets the player take or repay loans immediately without restarting the game.
#[repr(C)]
pub struct BankBlock {
    pub live: SeqLock<LiveBank>,
    /// Incremented whenever `live` changes so the host can detect updates cheaply.
    pub live_seq: AtomicU32,
    /// Requested RPC action ([`BankAction`]).
    pub action: AtomicU32,
    /// Offer index for `TakeLoan` or active loan index for `RepayLoan`.
    pub index: AtomicU32,
    pub request: AtomicU32,
    pub answered: AtomicU32,
    pub answer: AtomicI32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum BankAction {
    Refresh = 1,
    TakeLoan = 2,
    RepayLoan = 3,
}

impl BankAction {
    pub fn from_code(code: u32) -> Option<Self> {
        [Self::Refresh, Self::TakeLoan, Self::RepayLoan].into_iter().find(|a| *a as u32 == code)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum BankAnswer {
    Ok = 1,
    Unsupported = -1,
    Multiplayer = -2,
    Locked = -3,
    LimitExceeded = -4,
    InsufficientFunds = -5,
    InvalidIndex = -6,
    NotReady = -7,
    Failed = -8,
}

impl BankAnswer {
    pub fn from_code(code: i32) -> Option<Self> {
        [
            Self::Ok,
            Self::Unsupported,
            Self::Multiplayer,
            Self::Locked,
            Self::LimitExceeded,
            Self::InsufficientFunds,
            Self::InvalidIndex,
            Self::NotReady,
            Self::Failed,
        ]
        .into_iter()
        .find(|a| *a as i32 == code)
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::Unsupported => "unsupported",
            Self::Multiplayer => "multiplayer",
            Self::Locked => "locked",
            Self::LimitExceeded => "limitExceeded",
            Self::InsufficientFunds => "insufficientFunds",
            Self::InvalidIndex => "invalidIndex",
            Self::NotReady => "notReady",
            Self::Failed => "failed",
        }
    }
}

/// Live in-memory fleet/garage snapshot file written atomically by the plugin inside `Documents\WestPlay\`.
pub const FLEET_FILE: &str = "fleet.json";

/// Phone "Minha Empresa / Garagem" RPC block: browse owned trucks, trailers, and garages, switch trucks,
/// attach/store owned trailers, and upgrade garage capacity live in memory without restarting the game.
#[repr(C)]
pub struct FleetBlock {
    pub action: AtomicU32,
    /// Live `vehicle_u*` / `trailer_u*` / `garage_u*` pointer from the latest snapshot (re-validated before call).
    pub target_ptr: AtomicU64,
    pub request: AtomicU32,
    pub answered: AtomicU32,
    pub answer: AtomicI32,
    pub snapshot_seq: AtomicU32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum FleetAction {
    Refresh = 1,
    DriveTruck = 2,
    UseTrailer = 3,
    StoreTrailer = 4,
    UpgradeGarage = 5,
}

impl FleetAction {
    pub fn from_code(code: u32) -> Option<Self> {
        [Self::Refresh, Self::DriveTruck, Self::UseTrailer, Self::StoreTrailer, Self::UpgradeGarage]
            .into_iter()
            .find(|a| *a as u32 == code)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum FleetAnswer {
    Ok = 1,
    Unsupported = -1,
    Multiplayer = -2,
    OnJob = -3,
    AlreadyActive = -4,
    InsufficientFunds = -5,
    AlreadyMax = -6,
    NotFound = -7,
    NotReady = -8,
    Failed = -9,
}

impl FleetAnswer {
    pub fn from_code(code: i32) -> Option<Self> {
        [
            Self::Ok,
            Self::Unsupported,
            Self::Multiplayer,
            Self::OnJob,
            Self::AlreadyActive,
            Self::InsufficientFunds,
            Self::AlreadyMax,
            Self::NotFound,
            Self::NotReady,
            Self::Failed,
        ]
        .into_iter()
        .find(|a| *a as i32 == code)
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::Unsupported => "unsupported",
            Self::Multiplayer => "multiplayer",
            Self::OnJob => "onJob",
            Self::AlreadyActive => "alreadyActive",
            Self::InsufficientFunds => "insufficientFunds",
            Self::AlreadyMax => "alreadyMax",
            Self::NotFound => "notFound",
            Self::NotReady => "notReady",
            Self::Failed => "failed",
        }
    }
}

/// Left Alt (`VK_LMENU`): the interaction key until the app says otherwise. The game binds no Alt by default.
pub const DEFAULT_INTERACTION_KEY: u32 = 0xa4;

/// Snapshot of the game state the UI needs. Plain data, published once per game frame.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
pub struct Telemetry {
    /// World position (metres) and orientation (heading/pitch/roll in turns, 0..1).
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub heading: f32,
    pub pitch: f32,
    pub roll: f32,
    /// Metres per second; negative when reversing.
    pub speed: f32,
    pub engine_rpm: f32,
    pub gear: i32,
    pub displayed_gear: i32,
    pub cruise_control_speed: f32,
    /// Litres.
    pub fuel: f32,
    /// Kilometres.
    pub fuel_range: f32,
    /// Navigation: metres and seconds to the route target, speed limit in m/s (0 = none).
    pub navigation_distance: f32,
    pub navigation_time: f32,
    pub navigation_speed_limit: f32,
    /// Minutes since the start of the game world (day 0, 00:00).
    pub game_time: u32,
    /// Time/distance scale of the current area (see the SDK readme).
    pub local_scale: f32,
    /// 0..1, follows the dashboard backlight setting.
    pub dashboard_backlight: f32,
    pub electric_enabled: bool,
    pub engine_enabled: bool,
    pub parking_brake: bool,
    pub low_beam: bool,
    pub high_beam: bool,
    pub left_blinker: bool,
    pub right_blinker: bool,
    pub paused: bool,
    /// The driver's head in the cab, in the game's cab space (metres: x right, y up, z back; the interior
    /// model's own space): where it is by default plus where the player moved it, and which way it faces
    /// (turns, as `heading` and `pitch` above: heading to the left, pitch up).
    pub head_x: f32,
    pub head_y: f32,
    pub head_z: f32,
    pub head_heading: f32,
    pub head_pitch: f32,
    /// Where the game's camera is in the world (metres, as `x`, `y`, `z`), when the plugin knows (it reads
    /// it from the game: plugin/src/camera.rs).
    pub camera_known: bool,
    pub camera_x: f32,
    pub camera_y: f32,
    pub camera_z: f32,
    /// Where the cab turns in the truck (metres, the truck's own space from `x`/`y`/`z`: x right, y up, z
    /// back): the cab's space starts there (the SDK's `cabin.position`), so the head in the truck is this plus
    /// `head_*`.
    pub cabin_x: f32,
    pub cabin_y: f32,
    pub cabin_z: f32,
    /// The steering as the truck has it (-1 to 1, counterclockwise: left positive): the game turns the camera
    /// with it (its "steering-follow camera rotation").
    pub steering: f32,
    /// In a Convoy session, the session's time less the player's own (`game_time`), in-game minutes (the
    /// SDK's `multiplayer.time.offset`; 0 out of one): the cab's clock shows `game_time` plus this. A job's
    /// times are the player's own.
    pub multiplayer_time_offset: i32,
    /// The reversing camera's: how far the steered wheels are turned (radians, left positive: the mean of the
    /// SDK's `truck.wheel.steering` over the wheels the truck's configuration says steer), and the truck as
    /// its configuration lays it out (metres, its own space: z back): the steered axle, the axle it turns about
    /// (the middle of the others), its fifth wheel (`hook.position`), its rear end (behind its last axle) and
    /// its half width (at its widest wheels). All 0 until the configuration is known.
    pub wheel_steering: f32,
    pub front_axle_z: f32,
    pub rear_axle_z: f32,
    pub hook_z: f32,
    pub rear_z: f32,
    pub half_width: f32,
    /// The first trailer, while it's coupled (the SDK's `trailer.0.*`): where it is (world, as `x`, `y`, `z`)
    /// and how it's turned (turns), and its configuration as the truck's (its own space: the kingpin, the axle
    /// it turns about, its rear end, its half width).
    pub trailer_connected: bool,
    pub trailer_x: f64,
    pub trailer_y: f64,
    pub trailer_z: f64,
    pub trailer_heading: f32,
    pub trailer_hook_z: f32,
    pub trailer_axle_z: f32,
    pub trailer_rear_z: f32,
    pub trailer_half_width: f32,
    /// The parking sensors through the game's own physics (plugin/src/ray.rs): each rear sensor's nearest thing
    /// (metres, in the page's sensors' order: left corner, left middle, right middle, right corner; -1: nothing in
    /// its range, or not known), and how the rays are (`rays`: 0 not yet, 1 working, 2 off after the game closed
    /// while they were tested, 3 not available here: not found, or under TruckersMP).
    pub ray_sensors: [f32; 4],
    pub rays: u8,
    /// Whether the game drew its rear-view mirrors lately (plugin/src/mirror.rs): the reversing camera then shows
    /// their picture (the screen frame left see-through where the page asks, `HostBlock::mirror_rect`).
    pub mirror: bool,
    /// The suspension, for the phone's Suspensão app (owner 2026-11-18): how far the springs are pressed in (metres,
    /// the SDK's `wheel.suspension.deflection`, the mean of each group's wheels): the truck's front axle, its rear
    /// axles, the first trailer's; -1 not known.
    pub suspension: [f32; 3],
    /// How hard the truck brakes (0..1, the SDK's `truck.effective.brake`): the automatic suspension raises it a little
    /// under long braking (owner 2026-11-19: "braking long, lowered, it touches the ground").
    pub brake: f32,
    /// Brake fade (owner 2026-11-21): the brakes temperature, degrees C, as the game has it (the SDK `truck.brake.temperature`,
    /// one value for the whole truck).
    pub brake_temperature: f32,
    /// The brake pedal as the player gives it, before the game (`truck.input.brake`, 0..1); `brake` is after it.
    pub input_brake: f32,
    /// Whether the plugin's reversing camera has settled on the mirror and can be shown (plugin/src/rear_camera.rs
    /// `ready`): the page covers the screen going into reverse until then.
    pub camera_ready: bool,
    /// The truck's wear (0..1, the SDK's `truck.wear.*`), for the phone's notifications (owner 2026-11-20): its
    /// engine, transmission, cab, chassis and wheels, in that order.
    pub wear: [f32; 5],
    /// The truck's own low-fuel warning (the SDK's `truck.fuel.warning`), for the phone's notifications.
    pub fuel_warning: bool,
    /// Game minutes until the driver must rest (the SDK's `rest.stop`), while `rest_known` (the game said it).
    pub rest_stop: i32,
    pub rest_known: bool,
    /// The reversing camera as the player moved it for this truck or trailer (metres: further back, higher).
    pub camera_back: f32,
    pub camera_up: f32,
    /// And turned (degrees: looking further up, to the right, and how much wider it sees).
    pub camera_tilt: f32,
    pub camera_turn: f32,
    pub camera_wide: f32,
    /// The floating screen (crates/plugin float_screen.rs): switched on by the player, drawn lately (the camera in
    /// the cab, the cab found), and its move from where it goes by itself in this truck (metres: right, up, forward;
    /// degrees: turned right, tilted up, rolled right).
    pub float_on: bool,
    pub float_seen: bool,
    pub float_pose: [f32; 6],
    /// Reversing camera lateral shift (metres, right positive) and lateral tilt / roll (degrees, right positive).
    pub camera_side: f32,
    pub camera_roll: f32,
    /// Additional live light states for the Faróis (Headlights) app (`truck.light.*` SDK channels).
    pub parking_lights: bool,
    pub beacon_lights: bool,
    pub hazard_lights: bool,
    /// Front & roof auxiliary lights (`0` = off, `1` = dimmed, `2` = full).
    pub aux_front_lights: u8,
    pub aux_roof_lights: u8,
}

/// Identity of the current truck, from the SDK's "truck" configuration.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
pub struct TruckInfo {
    /// Brand for configuration purposes, e.g. `daf` (C-identifier characters).
    pub brand_id: FixedStr<32>,
    /// Brand for display, localized by the game, e.g. `DAF`.
    pub brand: FixedStr<64>,
    /// Truck model id, e.g. `vehicle.daf.2021` (C-identifier characters and dots).
    pub id: FixedStr<64>,
    /// Model name for display, localized by the game, e.g. `XG+`.
    pub name: FixedStr<64>,
    /// Where the driver's head is by default (the SDK's `head.position`, cab space, metres): the interior
    /// model's origin, which the speakers of a truck's parts are placed from (the host's speakers.rs).
    #[cfg_attr(feature = "serde", serde(skip))]
    pub head: [f32; 3],
    /// Its licence plate as the game shows it (`license.plate`), to find it among the save's vehicles.
    #[cfg_attr(feature = "serde", serde(skip))]
    pub plate: FixedStr<32>,
    /// The plate's country (`license.plate.country.id`, e.g. `italy`).
    #[cfg_attr(feature = "serde", serde(skip))]
    pub plate_country: FixedStr<32>,
}

/// The player's current job, from the SDK's "job" configuration. Names come localized by the game.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
pub struct JobInfo {
    /// There is a job (the game sends no attributes when there isn't).
    pub active: bool,
    /// The cargo is on: on the way to the destination (otherwise to the source, to pick it up).
    pub cargo_loaded: bool,
    /// A special transport (no companies, only cities).
    pub special: bool,
    /// The cargo, for display, e.g. "Tomatoes".
    pub cargo: FixedStr<64>,
    /// kg.
    pub cargo_mass: f32,
    pub source_city: FixedStr<64>,
    pub source_company: FixedStr<64>,
    pub destination_city: FixedStr<64>,
    pub destination_company: FixedStr<64>,
    /// When the delivery window ends: minutes since day 0, 00:00 (as the telemetry's game time).
    pub delivery_time: u32,
    /// The job's planned distance, simulated km.
    pub planned_distance_km: u32,
    /// The expected income, without penalties, in the game's currency.
    pub income: u64,
}

/// A UTF-8 string stored inline in shared memory: NUL-padded, truncated at a character boundary.
#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct FixedStr<const N: usize>([u8; N]);

impl<const N: usize> FixedStr<N> {
    pub fn new(value: &str) -> Self {
        let mut end = value.len().min(N);
        while !value.is_char_boundary(end) {
            end -= 1;
        }
        let mut bytes = [0u8; N];
        bytes[..end].copy_from_slice(&value.as_bytes()[..end]);
        Self(bytes)
    }

    pub fn as_str(&self) -> &str {
        let len = self.0.iter().position(|&b| b == 0).unwrap_or(N);
        // Bytes always come from a &str cut at a character boundary, but shared memory is written by
        // another process; fall back to the longest valid prefix rather than trusting it.
        match std::str::from_utf8(&self.0[..len]) {
            Ok(text) => text,
            Err(error) => std::str::from_utf8(&self.0[..error.valid_up_to()]).unwrap_or_default(),
        }
    }
}

impl<const N: usize> Default for FixedStr<N> {
    fn default() -> Self {
        Self([0; N])
    }
}

impl<const N: usize> std::fmt::Debug for FixedStr<N> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Debug::fmt(self.as_str(), f)
    }
}

#[cfg(feature = "serde")]
impl<const N: usize> serde::Serialize for FixedStr<N> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

/// Single-writer sequence lock for plain data shared across processes. The writer's process may die in the
/// middle of a write (the game crashing), leaving the sequence odd: readers then give up rather than wait
/// for ever ([`SeqLock::read`]), and the next writer starts from an even sequence again.
#[repr(C)]
pub struct SeqLock<T: Plain> {
    sequence: AtomicU32,
    value: UnsafeCell<T>,
}

/// Plain data a [`SeqLock`] may hold: a read that overlapped a write (thrown away after) still makes a valid
/// value, each of its bytes taken whole from one of two valid values. Integers, floats, `bool`s (a byte each)
/// and byte strings, in `#[repr(C)]` structs, qualify; enums, references and pointers don't.
///
/// # Safety
/// Any mix of the bytes of two valid values, byte by byte, must be a valid value.
pub unsafe trait Plain: Copy {}

// SAFETY: integers, floats and `bool`s only (see `Plain`).
unsafe impl Plain for Telemetry {}
// SAFETY: byte strings only (see `Plain`).
unsafe impl Plain for TruckInfo {}
// SAFETY: byte strings, integers, floats and `bool`s only (see `Plain`).
unsafe impl Plain for JobInfo {}
// SAFETY: plain numbers and bytes, any bits a value.
unsafe impl Plain for FuelBill {}
// SAFETY: integers and floats only (see `Plain`); a count read torn is bounded by `Nearby::players`.
unsafe impl Plain for Nearby {}
// SAFETY: integers and byte strings only (see `Plain`); a count read torn only says which events are new.
unsafe impl Plain for MoneyEvents {}
// SAFETY: plain integers and floats only (see `Plain`); counts are bounded by `LIVE_LOANS_MAX` / `LIVE_OFFERS_MAX`.
unsafe impl Plain for LiveBank {}

// SAFETY: the value is only ever written by one writer at a time (`write`'s contract) and read whole, a
// read that overlapped a write being thrown away (`read`).
unsafe impl<T: Plain> Sync for SeqLock<T> {}

/// How many times [`SeqLock::read`] tries before deciding a write will never finish.
pub const SEQLOCK_READ_TRIES: u32 = 100_000;

impl<T: Plain> SeqLock<T> {
    /// Must only be called from one writer at a time.
    pub fn write(&self, value: &T) {
        // Even, whatever a writer that died mid-write left (odd), so odd means "being written" again.
        let sequence = self.sequence.load(Ordering::Relaxed) & !1;
        self.sequence.store(sequence.wrapping_add(1), Ordering::Relaxed);
        fence(Ordering::Release);
        // SAFETY: the cell is ours to write: one writer at a time, readers only copying it out.
        unsafe { std::ptr::write_volatile(self.value.get(), *value) };
        fence(Ordering::Release);
        self.sequence.store(sequence.wrapping_add(2), Ordering::Release);
    }

    /// A consistent snapshot, retrying while a write is in progress; `None` if one never finishes (its
    /// writer died in the middle of it), after [`SEQLOCK_READ_TRIES`] tries (a write takes well under a
    /// microsecond).
    pub fn read(&self) -> Option<T> {
        for _ in 0..SEQLOCK_READ_TRIES {
            let before = self.sequence.load(Ordering::Acquire);
            if before % 2 == 1 {
                std::hint::spin_loop();
                continue;
            }
            // SAFETY: a copy of plain data (`Plain`): valid even if a write overlapped it, and then thrown away.
            let value = unsafe { std::ptr::read_volatile(self.value.get()) };
            fence(Ordering::Acquire);
            if self.sequence.load(Ordering::Relaxed) == before {
                return Some(value);
            }
        }
        None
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
    #[test]
    fn marks_a_vehicle_by_its_ids_hash_or_a_parts() {
        let marks =
            read_marks(&write_marks(&[cityhash::city_hash64(b"truckx"), cityhash::city_hash64(b"brand.model")]));
        assert_eq!(marks.len(), 2);
        assert!(super::vehicle_marked("vehicle.truckx", &marks) && super::vehicle_marked("mod.truckx", &marks));
        assert!(super::vehicle_marked("brand.model", &marks) && !super::vehicle_marked("brand.other", &marks));
        assert!(
            read_marks(
                "not one

"
            )
            .is_empty()
        );
    }

    #[test]
    fn the_bridges_name_carries_its_version() {
        assert_eq!(super::bridge_name(), format!("Local\\WestPlay.Bridge.v{}", super::BRIDGE_VERSION));
    }

    use super::*;

    #[test]
    fn the_7_inch_screens_page_takes_its_displays_shape() {
        let index = |id: &str| screen_layouts().iter().position(|layout| layout.id == id).unwrap();
        // 1280 x 793: 1.614, the 7" Scania display's 1.615; generic covers the full canvas at 1280 x 800.
        assert_eq!(page_height(index("scania-7")), 793);
        assert_eq!(page_height(index("generic")), 800);
        // The coaches' displays, each its shape.
        for (layout, height) in [
            ("travego-16", 757),
            ("travego-16-23", 757),
            ("setra-516", 777),
            ("setra-531", 761),
            ("man-lions-coach", 778),
            // ATS's own screens.
            ("freightliner-cascadia", 480),
            ("westernstar-57x", 480),
            ("volvo-vnl-2018", 768),
            ("westernstar-5700xe", 750),
            ("kenworth-t680-2022", SCREEN_HEIGHT),
            ("ford-cars", 800),
            ("man-tgx-2020", 480),
        ] {
            assert_eq!(page_height(index(layout)), height, "{layout}");
        }
        assert_eq!(page_height(index("daf-2021")), SCREEN_HEIGHT);
        assert_eq!(page_height(screen_layouts().len()), SCREEN_HEIGHT);
    }

    #[test]
    fn a_keybind_carries_its_key_and_whether_its_with_the_interaction_key() {
        assert_eq!(keybind_of(keybind_value(0x31, true)), Some((0x31, true)));
        assert_eq!(keybind_of(keybind_value(0x05, false)), Some((0x05, false)));
        // Nothing set yet: none.
        assert_eq!(keybind_of(0), None);
    }

    // SAFETY: integers only (see `Plain`).
    unsafe impl Plain for [u64; 8] {}
    // SAFETY: an integer (see `Plain`).
    unsafe impl Plain for u32 {}

    #[test]
    fn seqlock_round_trip() {
        let lock = SeqLock { sequence: AtomicU32::new(0), value: UnsafeCell::new(Telemetry::default()) };
        let value = Telemetry { speed: 22.5, game_time: 600, electric_enabled: true, ..Default::default() };
        lock.write(&value);
        assert_eq!(lock.read(), Some(value));
    }

    #[test]
    fn readers_never_see_a_write_half_done() {
        // A value whose halves always match when written whole.
        let lock = std::sync::Arc::new(SeqLock { sequence: AtomicU32::new(0), value: UnsafeCell::new([0u64; 8]) });
        let writer = {
            let lock = lock.clone();
            std::thread::spawn(move || {
                for i in 1..=200_000u64 {
                    lock.write(&[i; 8]);
                }
            })
        };
        let mut read = 0;
        while !writer.is_finished() {
            if let Some(value) = lock.read() {
                assert!(value.iter().all(|&part| part == value[0]), "torn: {value:?}");
                read += 1;
            }
        }
        writer.join().unwrap();
        assert!(read > 0);
        assert_eq!(lock.read(), Some([200_000; 8]));
    }

    #[test]
    fn a_writer_dying_mid_write_neither_hangs_readers_nor_breaks_the_next_writer() {
        let lock = SeqLock { sequence: AtomicU32::new(0), value: UnsafeCell::new(7u32) };
        lock.write(&1);
        // The game crashed between the two sequence stores: odd, and never finished.
        lock.sequence.fetch_add(1, Ordering::Relaxed);
        let started = std::time::Instant::now();
        assert_eq!(lock.read(), None);
        assert!(started.elapsed() < std::time::Duration::from_secs(1));
        // The next session writes: readers get its value, and stay right for the writes after.
        lock.write(&2);
        assert_eq!(lock.read(), Some(2));
        lock.write(&3);
        assert_eq!(lock.read(), Some(3));
        assert_eq!(lock.sequence.load(Ordering::Relaxed) % 2, 0);
    }

    #[test]
    fn fixed_str_round_trip() {
        let text = FixedStr::<16>::new("XG+");
        assert_eq!(text.as_str(), "XG+");
        assert_eq!(FixedStr::<16>::default().as_str(), "");
    }

    #[test]
    fn fixed_str_truncates_at_char_boundary() {
        // "ö" is two bytes; a 4-byte buffer cannot hold "Kröl" (5 bytes) and must not split the "ö".
        assert_eq!(FixedStr::<4>::new("Kröl").as_str(), "Krö");
        assert_eq!(FixedStr::<3>::new("Kröl").as_str(), "Kr");
    }

    #[test]
    fn fixed_str_tolerates_invalid_bytes() {
        let mut bytes = [0u8; 8];
        bytes[..4].copy_from_slice(&[b'D', b'A', 0xC3, b'F']);
        assert_eq!(FixedStr::<8>(bytes).as_str(), "DA");
    }

    #[test]
    fn truck_info_through_seqlock() {
        let lock = SeqLock { sequence: AtomicU32::new(0), value: UnsafeCell::new(TruckInfo::default()) };
        let truck = TruckInfo {
            brand_id: FixedStr::new("daf"),
            brand: FixedStr::new("DAF"),
            id: FixedStr::new("vehicle.daf.2021"),
            name: FixedStr::new("XG+"),
            head: [-0.722, 1.696, 0.686],
            plate: FixedStr::new("CA 324KD"),
            plate_country: FixedStr::new("italy"),
        };
        lock.write(&truck);
        assert_eq!(lock.read(), Some(truck));
    }

    #[test]
    fn screen_layouts_are_well_formed() {
        let layouts = screen_layouts();
        assert_eq!(layouts[0].id, "generic", "the generic layout must keep the exact frame size");
        for (index, layout) in layouts.iter().enumerate() {
            assert!(layout.gps_scripts.iter().all(|script| script.ends_with(".sii")), "{layout:?}");
            assert!(layouts[..index].iter().all(|other| other.id != layout.id), "duplicate id {}", layout.id);
        }
    }

    #[test]
    fn screen_layouts_are_recognised_by_texture_size() {
        for index in 0..screen_layouts().len() {
            assert_eq!(screen_layout_for_texture(SCREEN_WIDTH, ScreenLayout::texture_height(index)), Some(index));
        }
        let past_last = ScreenLayout::texture_height(screen_layouts().len());
        assert_eq!(screen_layout_for_texture(SCREEN_WIDTH, past_last), None);
        assert_eq!(screen_layout_for_texture(SCREEN_WIDTH, SCREEN_HEIGHT - 1), None);
        assert_eq!(screen_layout_for_texture(SCREEN_WIDTH + 1, SCREEN_HEIGHT), None);
    }

    #[test]
    fn mod_screens_have_slots_their_heights_told_by_setups_file() {
        let slots: Vec<&str> = screen_layouts().iter().map(|layout| layout.id).filter(|id| is_mod_slot(id)).collect();
        assert_eq!(slots.len(), 48);
        assert!(screen_layouts().iter().filter(|layout| is_mod_slot(layout.id)).all(|l| l.gps_scripts.is_empty()));
        assert!(!is_mod_slot("mod-") && !is_mod_slot("mod-x") && !is_mod_slot("generic"));
        let file = "mod-1 793\nmod-2 2000\nmod-12 480\n";
        assert_eq!(mod_page_height(file, "mod-1"), Some(793));
        // Not a height a page is laid out at.
        assert_eq!(mod_page_height(file, "mod-2"), None);
        assert_eq!(mod_page_height(file, "mod-12"), Some(480));
        assert_eq!(mod_page_height(file, "mod-3"), None);
    }

    #[test]
    fn the_stock_screen_is_westplays_in_every_truck_that_has_it() {
        let layout = |id: &str| screen_layouts().iter().position(|layout| layout.id == id).unwrap();
        let generic = layout("generic");
        for truck in [
            "vehicle.scania.s_2016",
            "scania.r_2016",
            "vehicle.volvo.fh16",
            "vehicle.mercedes.actros2014",
            "vehicle.volvo.fh16_2012",
            "vehicle.kenworth.w900",
        ] {
            assert!(screen_supported(generic, truck), "{truck}");
        }
        // A truck's own layout is its own.
        assert!(screen_supported(layout("daf-2021"), "vehicle.daf.2021"));
        assert!(screen_supported(layout("iveco-sway"), "vehicle.iveco.sway"));
        assert!(!screen_supported(screen_layouts().len(), "vehicle.scania.s_2016"));
    }

    #[test]
    fn the_tablet_is_westplays_in_every_truck() {
        let tablet = tablet_layout();
        // Where it was first put (its texture 1280 x 727, the size the plugin knows it by); layouts added since
        // come after it, so it and those before it keep their textures' sizes.
        assert_eq!(tablet, 7);
        assert_eq!(screen_layouts()[tablet].id, TABLET);
        assert!(screen_layouts()[tablet].gps_scripts.is_empty());
        for truck in ["vehicle.mercedes.actros2014", "vehicle.volvo.fh16_2012", "scania.s_2016", "vehicle.daf.2021"] {
            assert!(screen_supported(tablet, truck), "{truck}");
        }
        // Laid out in its glass's shape (the iPad's).
        assert_eq!(page_height(tablet), 898);
    }

    #[test]
    fn the_games_toy_gps_is_westplays_only_on_the_setra_516s_tablet() {
        let setra = screen_layouts().iter().position(|layout| layout.id == "setra-516").unwrap();
        assert_eq!(screen_layouts()[setra].gps_scripts, ["ui/dashboard/gps.dlc_toys.sii"]);
        assert!(screen_supported(setra, "vehicle.setra516hd"));
        // Any other truck with the toy GPS keeps the game's own.
        for truck in ["vehicle.daf.2021", "vehicle.scania.s_2016", "vehicle.setradt531"] {
            assert!(!screen_supported(setra, truck), "{truck}");
        }
        assert_eq!(layout_trucks("setra-516"), ["setra516hd"]);
        assert!(layout_trucks("daf-2021").is_empty());
        // Laid out at the tablet's 1.648:1.
        assert_eq!(page_height(setra), 777);
    }

    #[test]
    fn key_queue_keeps_order_and_drops_when_full() {
        // SAFETY: a key queue is atomics only: all zeros is a valid, empty queue.
        let queue: KeyQueue = unsafe { std::mem::zeroed() };
        assert_eq!(queue.pop(), None);
        for key in 0..16 {
            assert!(queue.push(key));
        }
        assert!(!queue.push(99), "full");
        assert_eq!(queue.pop(), Some(0));
        assert!(queue.push(100));
        let rest: Vec<u32> = std::iter::from_fn(|| queue.pop()).collect();
        assert_eq!(rest.first(), Some(&1));
        assert_eq!(rest.last(), Some(&100));
        assert_eq!(rest.len(), 16);
        // A longer one holds as many.
        // SAFETY: a key queue is atomics only: all zeros is a valid, empty queue.
        let typed: KeyQueue<64> = unsafe { std::mem::zeroed() };
        assert_eq!((0..100).filter(|&key| typed.push(key)).count(), 64);
    }

    #[test]
    fn key_queue_survives_counter_wraparound() {
        // SAFETY: a key queue is atomics only: all zeros is a valid, empty queue.
        let queue: KeyQueue = unsafe { std::mem::zeroed() };
        queue.head.store(u32::MAX - 1, Ordering::Relaxed);
        queue.tail.store(u32::MAX - 1, Ordering::Relaxed);
        for key in 1..=4 {
            assert!(queue.push(key));
        }
        assert_eq!(std::iter::from_fn(|| queue.pop()).collect::<Vec<_>>(), [1, 2, 3, 4]);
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
