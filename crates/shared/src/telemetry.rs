//! Telemetry snapshots, vehicle/job descriptors, TruckersMP nearby players, and packed HUD/vehicle configs.

use crate::seqlock::{FixedStr, Plain};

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

/// Live gearbox & range/splitter snapshot unpacked from [`crate::PluginBlock::gearbox_state`].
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

/// Bit-packs [`GearboxSnapshot`] into [`crate::PluginBlock::gearbox_state`] (`bit 31 = 1` when valid).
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

/// Unpacks [`crate::PluginBlock::gearbox_state`] if published (`bit 31 == 1`).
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

/// Bit-packs live truck left & right window opening (`0.0` = closed .. `1.0` = fully open) for [`crate::PluginBlock::windows_open`].
pub fn pack_windows_open(left: f32, right: f32) -> u32 {
    let l = (left.clamp(0.0, 1.0) * 1000.0).round() as u32;
    let r = (right.clamp(0.0, 1.0) * 1000.0).round() as u32;
    (1u32 << 31) | ((r & 0x3FF) << 16) | (l & 0x3FF)
}

/// Unpacks [`crate::PluginBlock::windows_open`] into `(left, right)` in `0.0..=1.0` if published (`bit 31 == 1`).
pub fn unpack_windows_open(bits: u32) -> Option<(f32, f32)> {
    if (bits & (1u32 << 31)) == 0 {
        return None;
    }
    let l = ((bits & 0x3FF).min(1000) as f32) / 1000.0;
    let r = (((bits >> 16) & 0x3FF).min(1000) as f32) / 1000.0;
    Some((l, r))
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

/// Unpacked live Gear HUD configuration from [`crate::HostBlock::gear_hud`].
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

/// Bit-packs [`GearHudConfig`] into [`crate::HostBlock::gear_hud`].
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

/// Unpacks [`crate::HostBlock::gear_hud`] if configured (`bit 63 == 1`).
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

/// The seconds the bodywork drops take to dry after the rain, parked, from soaked, when the player hasn't chosen
/// (owner 2026-12-10: "quanto tempo as gotas secam depois da chuva"); on the road the wind dries them three times faster.
pub const RAIN_DROPS_DRY_DEFAULT_S: u16 = 45;
/// The longest drying time a player can choose (20 minutes).
pub const RAIN_DROPS_DRY_MAX_S: u16 = 1200;
/// The shortest (a quick shower's).
pub const RAIN_DROPS_DRY_MIN_S: u16 = 5;

/// The drying time the drops get for `chosen` seconds: 0 is the default ([`RAIN_DROPS_DRY_DEFAULT_S`]), the rest
/// within [`RAIN_DROPS_DRY_MIN_S`]..=[`RAIN_DROPS_DRY_MAX_S`].
pub fn rain_drops_dry_s(chosen: u16) -> u16 {
    if chosen == 0 { RAIN_DROPS_DRY_DEFAULT_S } else { chosen.clamp(RAIN_DROPS_DRY_MIN_S, RAIN_DROPS_DRY_MAX_S) }
}

/// The bodywork rain-droplet settings as [`crate::HostBlock::rain_drops_config`] carries them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RainDropsConfig {
    /// `0` off, `1` light, `2` realistic, `3` heavy.
    pub intensity: u8,
    /// The phone's "Simular chuva (teste)".
    pub test_mode: bool,
    /// How hard it rains in the game now, `0..=100`.
    pub active_rain_pct: u8,
    /// Seconds the drops take to dry after the rain, parked, from soaked ([`rain_drops_dry_s`]).
    pub dry_s: u16,
}

/// Bit-packs live bodywork rain-droplet settings for [`crate::HostBlock::rain_drops_config`]: bits 0..3 intensity,
/// bit 4 test mode, bits 8..16 rain %, bits 16..27 drying seconds (0 from an older engine: the default), bit 31 set.
pub fn pack_rain_drops_config(intensity: u8, test_mode: bool, active_rain_pct: u8, dry_s: u16) -> u32 {
    (1u32 << 31)
        | u32::from(intensity.min(3))
        | (u32::from(test_mode) << 4)
        | (u32::from(active_rain_pct.min(100)) << 8)
        | (u32::from(rain_drops_dry_s(dry_s)) << 16)
}

/// Unpacks [`crate::HostBlock::rain_drops_config`] ([`pack_rain_drops_config`]).
pub fn unpack_rain_drops_config(bits: u32) -> Option<RainDropsConfig> {
    if (bits & (1u32 << 31)) == 0 {
        return None;
    }
    Some(RainDropsConfig {
        intensity: ((bits & 0x7) as u8).min(3),
        test_mode: (bits & (1 << 4)) != 0,
        active_rain_pct: (((bits >> 8) & 0xFF) as u8).min(100),
        dry_s: rain_drops_dry_s(((bits >> 16) & 0x7FF) as u16),
    })
}

/// Bit-packs live single-beam headlight parameters for [`crate::HostBlock::headlight_beam`] / [`crate::HostBlock::headlight_high_beam`].
pub fn pack_headlight_beam(color: u8, intensity: u16, range: u16, angle: u16, pitch: i8) -> u64 {
    let c = u64::from(color.min(8));
    let i = u64::from(intensity.clamp(40, 220));
    let r = u64::from(range.clamp(60, 220));
    let a = u64::from(angle.clamp(70, 140));
    let p = u64::from((pitch.clamp(-3, 3) + 16) as u8);
    (1u64 << 63) | c | (i << 8) | (r << 16) | (a << 24) | (p << 32)
}

/// Unpacks [`crate::HostBlock::headlight_beam`] or [`crate::HostBlock::headlight_high_beam`] if configured (`bit 63 == 1`).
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

/// The brakes' HUD's fine layout (owner 2026-12-02: "edit the HUD more: position, size, transparency, move it to the
/// side, up"), packed in [`crate::HostBlock::brake_hud`]'s free bits 11..32 so the bridge's shape stays as it is:
/// bits 11..17 the X nudge and 17..23 the Y nudge (6-bit signed, steps of 2 % of the screen, ±50 %; + is right and
/// down), bits 23..28 the size (5-bit signed, steps of 5 % from 100 %, 60..175 %), bits 28..32 the transparency
/// (steps of 5 % below 100 % opacity, down to 35 %). All 0 is the HUD as it always was, so an older app's word
/// still draws it right.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BrakeHudLayout {
    /// % of the screen's width from its corner, -50..=50 (even).
    pub offset_x: i8,
    /// % of the screen's height from its corner, -50..=50 (even; + is down).
    pub offset_y: i8,
    /// % of the chosen size, 60..=175.
    pub scale_pct: u8,
    /// % opacity, 35..=100.
    pub opacity_pct: u8,
}

impl Default for BrakeHudLayout {
    fn default() -> Self {
        Self { offset_x: 0, offset_y: 0, scale_pct: 100, opacity_pct: 100 }
    }
}

/// [`BrakeHudLayout`] as [`crate::HostBlock::brake_hud`]'s bits 11..32 (to OR with the rest).
pub fn pack_brake_hud_layout(l: BrakeHudLayout) -> u32 {
    let signed = |v: i32, bits: u32| (v as u32) & ((1 << bits) - 1);
    let ox = (f32::from(l.offset_x.clamp(-50, 50)) / 2.0).round() as i32;
    let oy = (f32::from(l.offset_y.clamp(-50, 50)) / 2.0).round() as i32;
    let sc = ((f32::from(l.scale_pct.clamp(60, 175)) - 100.0) / 5.0).round() as i32;
    let op = ((100.0 - f32::from(l.opacity_pct.clamp(35, 100))) / 5.0).round() as u32;
    signed(ox, 6) << 11 | signed(oy, 6) << 17 | signed(sc, 5) << 23 | (op & 0xF) << 28
}

/// [`crate::HostBlock::brake_hud`]'s bits 11..32 as a [`BrakeHudLayout`].
pub fn unpack_brake_hud_layout(flags: u32) -> BrakeHudLayout {
    let signed = |v: u32, bits: u32| ((v << (32 - bits)) as i32) >> (32 - bits);
    let ox = signed((flags >> 11) & 0x3F, 6);
    let oy = signed((flags >> 17) & 0x3F, 6);
    let sc = signed((flags >> 23) & 0x1F, 5);
    let op = (flags >> 28) & 0xF;
    BrakeHudLayout {
        offset_x: (ox * 2).clamp(-50, 50) as i8,
        offset_y: (oy * 2).clamp(-50, 50) as i8,
        scale_pct: (100 + sc * 5).clamp(60, 175) as u8,
        opacity_pct: (100 - op as i32 * 5).clamp(35, 100) as u8,
    }
}

/// [`crate::HostBlock::float_screen`]'s presses: on or off, moved (in the truck's axes: forward, back, up, down, left,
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
/// Put against the cab's panel, and kept there as it's moved (owner 2026-12-22: "locked in its place as the radio").
pub const FLOAT_PANEL: u32 = 17;

/// The cab's ceiling light (crates/plugin cab_light.rs), through the same [`crate::HostBlock::float_screen`] presses
/// (owner 2026-12-06: "a light on the cab's roof, only in the inside camera, its place and size adjusted as the
/// screen's"): on or off, moved (in the truck's axes), how far it reaches, how bright, its colour (the next one), or
/// as it was.
pub const CAB_LIGHT_TOGGLE: u32 = 32;
pub const CAB_LIGHT_FORWARD: u32 = 33;
pub const CAB_LIGHT_BACK: u32 = 34;
pub const CAB_LIGHT_UP: u32 = 35;
pub const CAB_LIGHT_DOWN: u32 = 36;
pub const CAB_LIGHT_LEFT: u32 = 37;
pub const CAB_LIGHT_RIGHT: u32 = 38;
pub const CAB_LIGHT_BIGGER: u32 = 39;
pub const CAB_LIGHT_SMALLER: u32 = 40;
pub const CAB_LIGHT_BRIGHTER: u32 = 41;
pub const CAB_LIGHT_DIMMER: u32 = 42;
pub const CAB_LIGHT_COLOUR: u32 = 43;
pub const CAB_LIGHT_RESET: u32 = 44;

/// [`crate::HostBlock::camera_nudge`]'s presses: the camera further back, forward, up, down, or as it was.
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
/// The parking sensors moved by the player (owner 2026-12-06: on some trailers they always saw something), 5 cm a
/// press: further back or forward, higher or lower, to the left or right, or where they go by themselves.
pub const SENSOR_NUDGE_BACK: u32 = 18;
pub const SENSOR_NUDGE_FORWARD: u32 = 19;
pub const SENSOR_NUDGE_UP: u32 = 20;
pub const SENSOR_NUDGE_DOWN: u32 = 21;
pub const SENSOR_NUDGE_LEFT: u32 = 22;
pub const SENSOR_NUDGE_RIGHT: u32 = 23;
pub const SENSOR_NUDGE_RESET: u32 = 24;

/// The virtual mirrors shown (`HostBlock::virtual_mirrors`): none, the right one only, the left one only, both.
pub const VIRTUAL_MIRRORS_NONE: u32 = 1;
pub const VIRTUAL_MIRRORS_RIGHT: u32 = 2;
pub const VIRTUAL_MIRRORS_LEFT: u32 = 3;
pub const VIRTUAL_MIRRORS_BOTH: u32 = 4;
/// Added to the choice (`HostBlock::virtual_mirrors`, the bridge left as it is): the virtual mirrors on all the time in
/// the cab, the one chosen shown (owner 2026-12-19: the camera's option, off by default, as they cost frames: drawn,
/// hidden or not); without it they're on only while reversing, for the reversing camera.
pub const VIRTUAL_MIRRORS_ALWAYS: u32 = 0x100;

/// The choice in `HostBlock::virtual_mirrors` (`VIRTUAL_MIRRORS_NONE`…), [`VIRTUAL_MIRRORS_ALWAYS`] left out.
pub fn virtual_mirrors_choice(value: u32) -> u32 {
    value & 0xff
}

/// Whether `HostBlock::virtual_mirrors` asks for the virtual mirrors on all the time in the cab.
pub fn virtual_mirrors_always(value: u32) -> bool {
    value & VIRTUAL_MIRRORS_ALWAYS != 0
}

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
    /// The cab's ceiling light: switched on, and for this truck its move from where it goes by itself (metres: right,
    /// up, forward), how far it reaches and how bright (percent more or less), and its colour (0 warm white, 1 white,
    /// 2 amber, 3 red, 4 blue).
    pub cab_light_on: bool,
    pub cab_light: [f32; 6],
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
    /// How many units are coupled behind the truck (the SDK's `trailer.0` to `trailer.3`): 1 a trailer of its own, 2
    /// a bitrem, 3 a rodotrem (its dolly counts); 0 none. From 2 on the reversing screen shows the camera over the
    /// cab looking back along them, without guide lines nor sensors (owner 2026-12-06).
    pub trailer_units: u8,
    /// The parking sensors as the player moved them for this truck or trailer (metres: further back, higher, to the
    /// right; `SENSOR_NUDGE_*`).
    pub sensor_back: f32,
    pub sensor_up: f32,
    pub sensor_side: f32,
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

// SAFETY: integers, floats and `bool`s only (see `Plain`).
unsafe impl Plain for Telemetry {}
// SAFETY: byte strings only (see `Plain`).
unsafe impl Plain for TruckInfo {}
// SAFETY: byte strings, integers, floats and `bool`s only (see `Plain`).
unsafe impl Plain for JobInfo {}
// SAFETY: integers and floats only (see `Plain`); a count read torn is bounded by `Nearby::players`.
unsafe impl Plain for Nearby {}

#[cfg(test)]
mod brake_hud_layout_tests {
    use super::*;

    #[test]
    fn nothing_said_is_the_hud_as_it_was() {
        assert_eq!(unpack_brake_hud_layout(0), BrakeHudLayout::default());
        assert_eq!(unpack_brake_hud_layout(0x100 | 0x7FF), BrakeHudLayout::default());
        assert_eq!(pack_brake_hud_layout(BrakeHudLayout::default()), 0);
    }

    #[test]
    fn it_comes_back_as_it_went_and_leaves_the_low_bits_alone() {
        for layout in [
            BrakeHudLayout { offset_x: -50, offset_y: 50, scale_pct: 60, opacity_pct: 35 },
            BrakeHudLayout { offset_x: 50, offset_y: -50, scale_pct: 175, opacity_pct: 100 },
            BrakeHudLayout { offset_x: 14, offset_y: -6, scale_pct: 125, opacity_pct: 70 },
        ] {
            let bits = pack_brake_hud_layout(layout);
            assert_eq!(bits & 0x7FF, 0);
            assert_eq!(unpack_brake_hud_layout(bits | 0x7FF), layout);
        }
        // Out of range is held to it.
        let wild = BrakeHudLayout { offset_x: 120, offset_y: -120, scale_pct: 255, opacity_pct: 0 };
        let back = unpack_brake_hud_layout(pack_brake_hud_layout(wild));
        assert_eq!(back, BrakeHudLayout { offset_x: 50, offset_y: -50, scale_pct: 175, opacity_pct: 35 });
    }
}

#[cfg(test)]
mod rain_drops_tests {
    use super::*;

    #[test]
    fn the_drying_time_goes_along_and_an_older_engine_gets_the_default() {
        let c = unpack_rain_drops_config(pack_rain_drops_config(2, true, 80, 300)).unwrap();
        assert_eq!(c, RainDropsConfig { intensity: 2, test_mode: true, active_rain_pct: 80, dry_s: 300 });
        // An engine from before the option packs no seconds: the old 45.
        let old = (1u32 << 31) | 2 | (80 << 8);
        assert_eq!(unpack_rain_drops_config(old).unwrap().dry_s, RAIN_DROPS_DRY_DEFAULT_S);
        assert_eq!(
            unpack_rain_drops_config(pack_rain_drops_config(1, false, 0, 9999)).unwrap().dry_s,
            RAIN_DROPS_DRY_MAX_S
        );
        assert_eq!(unpack_rain_drops_config(0), None);
    }
}
