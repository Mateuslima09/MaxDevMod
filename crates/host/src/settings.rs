//! WestPlay's settings: one store the app keeps on disk, read and changed by the companion window (and, later,
//! the in-cabin Settings app), applied live by the host.
//!
//! Saved as JSON with a version number (`settings.json` in the app's config folder). Loading is forgiving, so
//! the app always starts: unknown fields are ignored, a missing or invalid value takes its default, and an
//! unreadable file is set aside as `settings.json.bad`. Files from older versions are migrated in [`migrate`].

use std::io;
use std::path::{Path, PathBuf};
use std::sync::RwLock;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer, Serialize};
use westplay_shared::dirt_rates;
use westplay_shared::pad::PadButton;
use westplay_shared::{
    CHARACTER_CAMERA_KEY, CHARACTER_GESTURE_KEY, CHARACTER_KEY, CHARACTER_PEOPLE, CHARACTER_PERSON, CHARACTER_SENSITIVITY, KEYBIND_COUNT,
    Keybind, keybind_value,
};

/// Version of the settings file format. Bump it, and teach [`migrate`] the step, when a setting's meaning
/// or shape changes (adding a setting needs neither: it takes its default).
pub const SETTINGS_VERSION: u32 = 2;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    #[serde(deserialize_with = "lenient")]
    pub interaction: InteractionSettings,
    #[serde(deserialize_with = "lenient")]
    pub keybinds: Keybinds,
    #[serde(deserialize_with = "lenient")]
    pub screen: ScreenSettings,
    #[serde(deserialize_with = "lenient")]
    pub look: LookSettings,
    #[serde(deserialize_with = "lenient")]
    pub graphics: GraphicsSettings,
    #[serde(deserialize_with = "lenient")]
    pub sound: SoundSettings,
    /// The player's own speakers in each truck's cab, placed in the Launcher or in the cab itself (owner 2026-12-10,
    /// `cab_layout`); a truck not in it plays from its own.
    #[serde(deserialize_with = "lenient")]
    pub cab_speakers: crate::cab_layout::CabSpeakers,
    #[serde(deserialize_with = "lenient")]
    pub character: CharacterSettings,
    /// Which of the game's virtual mirrors show (the phone's Settings, owner 2026-11-18).
    #[serde(deserialize_with = "lenient")]
    pub virtual_mirrors: VirtualMirrors,
    /// The virtual mirrors on all the time in the cab (the reversing camera's option, owner 2026-12-19): off at first,
    /// as they cost frames on all the time (drawn, hidden or not); off, they're on only while reversing.
    #[serde(deserialize_with = "lenient")]
    pub virtual_mirrors_always: bool,
    /// Whether the game sets the suspension back by itself (the phone's Suspensão app, owner 2026-11-18): on, as
    /// the game has it, until the player turns it off. Kept in the games' own options with them closed.
    #[serde(deserialize_with = "lenient")]
    pub suspension_auto_reset: Shown,
    /// How low the front may go (the Suspensão app, owner 2026-11-18): the game's own, lower, the lowest
    /// (`westplay_setup::low_suspension`).
    #[serde(deserialize_with = "lenient")]
    pub suspension_low_front: LowFront,
    /// How firm the dampers are (the Suspensão app, owner 2026-11-18): `westplay_setup::low_suspension::Damping`.
    #[serde(deserialize_with = "lenient")]
    pub suspension_damping: Damping,
    /// How big the mouse's dot is on the truck's screen and the phone (owner 2026-11-19).
    #[serde(deserialize_with = "lenient")]
    pub cursor_size: CursorSize,
    /// The suspension by itself (the Suspensão app, owner 2026-11-19): lowered on the motorway, normal in town
    /// (`auto_suspension`). Off at first.
    #[serde(deserialize_with = "lenient")]
    pub suspension_auto: bool,
    /// Which items appear in the bottom key-hints HUD bar (owner 2026-12-08). All on by default.
    #[serde(deserialize_with = "lenient")]
    pub hints_items: HintsItems,
    /// Seconds of rough road before automatic suspension raises (1..=5, 0 = default 3 s; owner 2026-11-22).
    #[serde(deserialize_with = "lenient")]
    pub suspension_auto_delay: u8,
    /// Seconds of smooth road before automatic suspension lowers back down (3..=15, 0 = default 7 s; owner 2026-11-22).
    #[serde(deserialize_with = "lenient")]
    pub suspension_auto_return: u8,
    /// Hard-braking raise delay (`15` = 15 ms, `30` = 30 ms, `1..=5` = 1..5 s, `0` = default 2 s; owner 2026-11-23).
    #[serde(deserialize_with = "lenient")]
    pub suspension_auto_brake: u8,
    /// Brake fade (owner 2026-11-21, brake_fade.rs): the brakes heat up and, overheated, lose force. On at first.
    #[serde(deserialize_with = "lenient")]
    pub brake_fade: Shown,
    /// How soon it comes on: `light`, `realistic` or `hard`.
    #[serde(deserialize_with = "lenient")]
    pub brake_fade_level: crate::brake_fade::Level,
    /// The brake fade's sounds' volumes, 0 (off) to 100: the iron grinding with the brake gone, the dashboard's
    /// warning (owner 2026-11-21: "an option to turn it off, or louder").
    #[serde(deserialize_with = "lenient")]
    pub brake_squeal_volume: Volume70,
    #[serde(deserialize_with = "lenient")]
    pub brake_warning_volume: Volume70,
    /// The brakes' HUD (plugin brake_hud.rs): shown, its corner, its size, and whether to show it on foot in Modo
    /// Personagem (owner 2026-11-21; off at first so the screen stays clean while walking).
    #[serde(deserialize_with = "lenient")]
    pub brake_hud: Shown,
    #[serde(deserialize_with = "lenient")]
    pub brake_hud_corner: BrakeHudCorner,
    #[serde(deserialize_with = "lenient")]
    pub brake_hud_size: BrakeHudSize,
    #[serde(deserialize_with = "lenient")]
    pub brake_hud_on_foot: bool,
    /// The brakes' HUD's fine place, size and transparency (owner 2026-12-02: "move it to the side, up").
    #[serde(deserialize_with = "lenient")]
    pub brake_hud_layout: BrakeHudLayout,
    /// 3D smoke rising from overheated brake hubs (owner 2026-11-23; separate truck and trailer wheels). On at first.
    #[serde(deserialize_with = "lenient")]
    pub brake_smoke: Shown,
    /// The PRF's check at the weigh stations (owner 2026-12-10: on and off on the phone and in the Launcher, the same
    /// switch). On at first; the plugin reads it as `HostBlock::police_inspection`.
    #[serde(deserialize_with = "lenient")]
    pub police_inspection: Shown,
    /// At what temperature the dashboard's warning and the phone's "no brakes" come (°C on the realistic level; the
    /// light and hard ones move it with the fade); 0, the usual 360.
    #[serde(deserialize_with = "lenient")]
    pub brake_alarm_c: u16,
    /// Where media audio plays (`cabin` = truck cab speakers + muffled outside/on foot; `device` = directly on the
    /// phone/iPad in clean stereo even in Modo Personagem).
    #[serde(deserialize_with = "lenient")]
    pub audio_output: AudioOutput,
    /// Whether the game plugin (`westplay.dll`) automatically starts MaxDevMod in the background when ETS2 or ATS
    /// launches. Synced to `Documents\WestPlay\auto_launch.txt` so the plugin can read the executable path directly.
    #[serde(deserialize_with = "lenient")]
    pub launch_with_game: bool,
    /// Headlights app settings: auto twilight/rain headlights, highway DRL, and native beam customization
    /// (`westplay_farois.scs`: color, intensity, range, spread angle, aim pitch).
    #[serde(deserialize_with = "lenient")]
    pub headlights: HeadlightSettings,
    /// 3D per-piece truck & trailer dirt intensity (`0` = Off by default on fresh install, `1` = Light,
    /// `2` = Realistic, `3` = Intense, `4` = Test). Persisted so players who opt in keep their choice.
    #[serde(deserialize_with = "lenient")]
    pub dirt_intensity: u8,
    /// Personalizado's pace per situation and minutes of mud after the rain (owner 2026-12-09), kept while a preset is
    /// chosen; in force when `dirt_intensity` is `westplay_shared::dirt_rates::LEVEL_CUSTOM` (5).
    #[serde(deserialize_with = "lenient")]
    pub dirt_custom: DirtCustom,
    /// Whether WAP washing requires stopping at a gas station / garage / workshop (`true` by default).
    #[serde(deserialize_with = "lenient")]
    pub dirt_simulate_station: Shown,
    /// Exterior bodywork water-droplets intensity (`0` = Off by default on fresh install, `1` = Light,
    /// `2` = Realistic, `3` = Heavy). Independent from dirt and persisted across sessions.
    #[serde(deserialize_with = "lenient")]
    pub rain_drops_intensity: u8,
    /// How long the bodywork drops take to dry after the rain, parked, from soaked, in seconds (owner 2026-12-10: "uma
    /// opção de quanto tempo as gotas secam depois da chuva"); on the road the wind dries them in a third of it. 0, the
    /// usual 45 s; the rest within `westplay_shared::RAIN_DROPS_DRY_MIN_S..=RAIN_DROPS_DRY_MAX_S`. The phone's Sujeira
    /// and the Launcher's Controles change the same setting.
    #[serde(deserialize_with = "lenient")]
    pub rain_drops_dry_s: u16,
    /// Live gearbox HUD (Câmbio) settings: shown, corner, fine X/Y position, size preset + fine scale %,
    /// opacity %, RPM bar toggle, and on-foot visibility.
    #[serde(deserialize_with = "lenient")]
    pub gear_hud: GearHudSettings,
    /// The driver's hunger, thirst and sleep (owner 2026-12-28, the phone's Vida do Motorista). Off at first.
    #[serde(deserialize_with = "lenient")]
    pub needs: crate::needs::NeedsSettings,
    /// The plugin's probes and diagnostics switched on (owner 2026-12-09, the Launcher's admin screen only):
    /// `westplay_shared::probes`'s bits. 0 by default: none runs in the player's game.
    #[serde(deserialize_with = "lenient")]
    pub probes: u32,
    /// Talking in the Convoy's multiplayer (owner 2026-12-21: the Launcher's Multijogador).
    #[serde(deserialize_with = "lenient")]
    pub voice: VoiceSettings,
    /// The Convoy's multiplayer itself (owner 2026-12-21: the Launcher's Multijogador screen).
    #[serde(deserialize_with = "lenient")]
    pub multiplayer: MultiplayerSettings,
}

/// The Convoy's multiplayer (`docs/multiplayer/ESTUDO.md`): off by default (owner 2026-12-20: "uma opçãozinha que a
/// gente ativa"); how loud the others' voices play (percent of the usual, 25 to 200); whether the card of who's
/// speaking shows in the game.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct MultiplayerSettings {
    #[serde(deserialize_with = "lenient")]
    pub enabled: bool,
    #[serde(deserialize_with = "lenient")]
    pub voice_volume: u16,
    #[serde(deserialize_with = "lenient")]
    pub voice_card: bool,
    /// The players' names over their heads (owner 2026-12-21: "a opção de ligar e desligar o nome também").
    #[serde(deserialize_with = "lenient")]
    pub name_tags: bool,
    /// The private room's code (owner 2026-12-21: "criar a sala... o amigo envia o código"); empty: the automatic
    /// way, everyone in the same Convoy session.
    #[serde(deserialize_with = "lenient")]
    pub room: String,
    /// The room's password, if it has one.
    #[serde(deserialize_with = "lenient")]
    pub room_password: String,
    /// How many players are heard and shown, the nearest: 5, 10, 15 or 20 (owner 2026-12-21, beta).
    #[serde(deserialize_with = "lenient")]
    pub nearest: u16,
}

impl Default for MultiplayerSettings {
    fn default() -> Self {
        Self { enabled: false, voice_volume: 100, voice_card: true, name_tags: true, room: String::new(), room_password: String::new(), nearest: 10 }
    }
}

impl MultiplayerSettings {
    /// The voices' volume, within what's offered.
    pub fn volume(&self) -> u16 {
        self.voice_volume.clamp(25, 200)
    }

    /// How many players, one of those offered (else 10).
    pub fn players(&self) -> usize {
        if [5, 10, 15, 20].contains(&self.nearest) { usize::from(self.nearest) } else { 10 }
    }

    /// The private room, if in one: its code (letters and digits only, in capitals) and password.
    pub fn private_room(&self) -> Option<crate::mp::PrivateRoom> {
        let code: String =
            self.room.chars().filter(char::is_ascii_alphanumeric).map(|c| c.to_ascii_uppercase()).collect();
        (!code.is_empty()).then(|| crate::mp::PrivateRoom { code, password: self.room_password.trim().to_owned() })
    }

    /// Four letters that are the same for two players in the same room with the same password, for the support's
    /// report: the code itself never goes in it. Empty with no room.
    pub fn room_mark(&self) -> String {
        self.private_room().map_or_else(String::new, |room| {
            let hash = blake3::hash(format!("maxdevmod-marca\n{}\n{}", room.code, room.password).as_bytes());
            hash.to_hex()[..4].to_uppercase()
        })
    }
}

/// How the microphone opens in the Convoy's multiplayer: by itself when the player speaks (the default), or, with
/// `push_to_talk`, only while `key` is held (owner 2026-12-21: "configurasse um botão lá no launch").
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct VoiceSettings {
    #[serde(deserialize_with = "lenient")]
    pub push_to_talk: bool,
    #[serde(deserialize_with = "lenient")]
    pub key: KeyCode,
    /// A wheel's or controller's button for it too (`null`: none; always written, so the Launcher can set it).
    #[serde(deserialize_with = "pad_binding")]
    pub pad: Option<PadBinding>,
}

impl Default for VoiceSettings {
    /// Caps Lock: free in the game's default controls, near the left hand, and the key many games talk on.
    fn default() -> Self {
        Self { push_to_talk: false, key: KeyCode(0x14), pad: None }
    }
}

/// The dirt's pace per situation, as Personalizado keeps it (`westplay_shared::dirt_rates`: 0 the Realistic pace, every
/// 5 steps twice or half as fast), and how many game minutes the ground stays muddy after the rain stops.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct DirtCustom {
    #[serde(deserialize_with = "lenient")]
    pub asphalt_dry: i8,
    #[serde(deserialize_with = "lenient")]
    pub asphalt_wet: i8,
    #[serde(deserialize_with = "lenient")]
    pub earth_dry: i8,
    #[serde(deserialize_with = "lenient")]
    pub earth_wet: i8,
    #[serde(deserialize_with = "lenient")]
    pub mud: i8,
    #[serde(deserialize_with = "lenient")]
    pub rain_rinse: i8,
    #[serde(deserialize_with = "lenient")]
    pub wash: i8,
    #[serde(deserialize_with = "lenient")]
    pub drying: i8,
    #[serde(deserialize_with = "lenient")]
    pub mud_after_min: u16,
}

impl Default for DirtCustom {
    /// The Realistic preset's.
    fn default() -> Self {
        let (steps, minutes) = dirt_rates::preset(dirt_rates::LEVEL_REALISTIC).unwrap_or(([0; dirt_rates::SITUATIONS], 90));
        Self::from_steps(steps, minutes)
    }
}

impl DirtCustom {
    pub fn steps(&self) -> [i8; dirt_rates::SITUATIONS] {
        [
            self.asphalt_dry,
            self.asphalt_wet,
            self.earth_dry,
            self.earth_wet,
            self.mud,
            self.rain_rinse,
            self.wash,
            self.drying,
        ]
        .map(|s| s.clamp(dirt_rates::STEP_MIN, dirt_rates::STEP_MAX))
    }

    pub fn from_steps(steps: [i8; dirt_rates::SITUATIONS], mud_after_min: u16) -> Self {
        let s = steps.map(|s| s.clamp(dirt_rates::STEP_MIN, dirt_rates::STEP_MAX));
        Self {
            asphalt_dry: s[0],
            asphalt_wet: s[1],
            earth_dry: s[2],
            earth_wet: s[3],
            mud: s[4],
            rain_rinse: s[5],
            wash: s[6],
            drying: s[7],
            mud_after_min: mud_after_min.min(dirt_rates::MUD_AFTER_MAX_MIN),
        }
    }

    /// Held to what the sliders take.
    pub fn sanitized(self) -> Self {
        Self::from_steps(self.steps(), self.mud_after_min)
    }
}

/// The dirt's pace and minutes of mud after the rain in force at `level`: the preset's, Personalizado's (`custom`),
/// or Realistic's when off (nothing builds then anyway).
pub fn dirt_in_force(level: u8, custom: &DirtCustom) -> ([i8; dirt_rates::SITUATIONS], u16) {
    match dirt_rates::preset(level) {
        Some(preset) => preset,
        None if level == dirt_rates::LEVEL_CUSTOM => (custom.steps(), custom.mud_after_min),
        None => DirtCustom::default().pair(),
    }
}

impl DirtCustom {
    fn pair(self) -> ([i8; dirt_rates::SITUATIONS], u16) {
        (self.steps(), self.mud_after_min)
    }
}

/// The brakes' HUD's nudge from its corner (% of the screen; + right and down), its size (% of the chosen one) and
/// its opacity (%), as `westplay_shared::BrakeHudLayout` takes them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct BrakeHudLayout {
    #[serde(deserialize_with = "lenient")]
    pub offset_x: i8,
    #[serde(deserialize_with = "lenient")]
    pub offset_y: i8,
    #[serde(deserialize_with = "lenient")]
    pub scale_pct: u8,
    #[serde(deserialize_with = "lenient")]
    pub opacity_pct: u8,
}

impl Default for BrakeHudLayout {
    fn default() -> Self {
        Self { offset_x: 0, offset_y: 0, scale_pct: 100, opacity_pct: 100 }
    }
}

impl BrakeHudLayout {
    /// Held to what the HUD can take (offsets even, as the bridge carries them).
    pub fn sanitized(self) -> Self {
        let even = |v: i8| ((f32::from(v.clamp(-50, 50)) / 2.0).round() * 2.0) as i8;
        let fives = |v: u8, lo: u8, hi: u8| ((f32::from(v.clamp(lo, hi)) / 5.0).round() * 5.0) as u8;
        Self {
            offset_x: even(self.offset_x),
            offset_y: even(self.offset_y),
            scale_pct: fives(self.scale_pct, 60, 175),
            opacity_pct: fives(self.opacity_pct, 35, 100),
        }
    }

    /// `HostBlock::brake_hud`'s bits 11..32.
    pub fn pack(self) -> u32 {
        let s = self.sanitized();
        westplay_shared::pack_brake_hud_layout(westplay_shared::BrakeHudLayout {
            offset_x: s.offset_x,
            offset_y: s.offset_y,
            scale_pct: s.scale_pct,
            opacity_pct: s.opacity_pct,
        })
    }
}

/// Saved settings for the in-game Gearbox HUD (`plugin/src/gear_hud.rs`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct GearHudSettings {
    #[serde(deserialize_with = "lenient")]
    pub enabled: bool,
    #[serde(deserialize_with = "lenient")]
    pub corner: BrakeHudCorner,
    #[serde(deserialize_with = "lenient")]
    pub size: BrakeHudSize,
    #[serde(deserialize_with = "lenient")]
    pub on_foot: bool,
    #[serde(deserialize_with = "lenient")]
    pub show_rpm: bool,
    #[serde(deserialize_with = "lenient")]
    pub offset_x: i8,
    #[serde(deserialize_with = "lenient")]
    pub offset_y: i8,
    #[serde(deserialize_with = "lenient")]
    pub scale_pct: u8,
    #[serde(deserialize_with = "lenient")]
    pub opacity_pct: u8,
    #[serde(deserialize_with = "lenient")]
    pub g29_rpm_leds: bool,
}

impl Default for GearHudSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            corner: BrakeHudCorner::BottomRight,
            size: BrakeHudSize::Medium,
            on_foot: false,
            show_rpm: true,
            offset_x: 0,
            offset_y: 0,
            scale_pct: 100,
            opacity_pct: 88,
            g29_rpm_leds: false,
        }
    }
}

impl GearHudSettings {
    pub fn sanitized(self) -> Self {
        Self {
            offset_x: self.offset_x.clamp(-50, 50),
            offset_y: self.offset_y.clamp(-50, 50),
            scale_pct: self.scale_pct.clamp(60, 180),
            opacity_pct: self.opacity_pct.clamp(35, 100),
            ..self
        }
    }

    pub fn pack(self) -> u64 {
        let s = self.sanitized();
        westplay_shared::pack_gear_hud(westplay_shared::GearHudConfig {
            enabled: s.enabled,
            corner: s.corner as u8,
            size: s.size as u8,
            on_foot: s.on_foot,
            show_rpm: s.show_rpm,
            offset_x: s.offset_x,
            offset_y: s.offset_y,
            scale_pct: s.scale_pct,
            opacity_pct: s.opacity_pct,
        })
    }
}

/// Daytime Running Light / Highway Headlight automation mode.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DrlMode {
    #[default]
    Off,
    Parking,
    LowBeam,
}

/// Saved settings for the Faróis (Headlights) app.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct HeadlightSettings {
    /// Automatically turns on Low Beam at dusk/night or in rain and turns off in clear daylight.
    #[serde(deserialize_with = "lenient")]
    pub auto_lights: bool,
    /// Daytime / highway running light mode (`off` | `parking` | `lowBeam`).
    #[serde(deserialize_with = "lenient")]
    pub drl: DrlMode,
    /// Native SCS headlight beam customization (`westplay_farois.scs`).
    #[serde(deserialize_with = "lenient")]
    pub beam: westplay_setup::headlights::Config,
}

/// Where YouTube / music audio is routed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AudioOutput {
    /// Through the truck's 3D cab speakers (muffled when outside the cab / on foot).
    #[default]
    Cabin,
    /// Directly on the handheld phone/iPad (clear stereo even on foot in Modo Personagem).
    Device,
}

impl AudioOutput {
    pub fn from_word(word: &str) -> Option<Self> {
        match word {
            "cabin" => Some(Self::Cabin),
            "device" => Some(Self::Device),
            _ => None,
        }
    }
}

/// Rough-road activation delay in seconds (1..=5, default 3 when unset/0).
pub fn suspension_auto_delay(settings: &Settings) -> u8 {
    match settings.suspension_auto_delay {
        0 => 3,
        secs => secs.clamp(1, 5),
    }
}

/// Smooth-road return delay in seconds (3..=15, default 7 when unset/0).
pub fn suspension_auto_return(settings: &Settings) -> u8 {
    match settings.suspension_auto_return {
        0 => 7,
        secs => secs.clamp(3, 15),
    }
}

/// Hard-braking raise delay setting (`15` = 15 ms, `30` = 30 ms, `1..=5` = 1..5 s, `0` = default 2 s).
pub fn suspension_auto_brake(settings: &Settings) -> u8 {
    match settings.suspension_auto_brake {
        0 => 2,
        15 => 15,
        30 => 30,
        secs => secs.clamp(1, 5),
    }
}

/// Hard-braking raise delay as a `Duration` (`15` -> 15 ms, `30` -> 30 ms, `1..=5` -> 1..5 s).
pub fn suspension_auto_brake_duration(settings: &Settings) -> Duration {
    match suspension_auto_brake(settings) {
        15 => Duration::from_millis(15),
        30 => Duration::from_millis(30),
        secs => Duration::from_secs(u64::from(secs)),
    }
}

/// The brake alarm's temperature on the realistic level (`Settings::brake_alarm_c`, 0 the usual).
pub fn brake_alarm_c(settings: &Settings) -> u16 {
    match settings.brake_alarm_c {
        0 => 360,
        c => c.clamp(260, 395),
    }
}

/// A volume, 0..100, 70 at first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "u8", into = "u8")]
pub struct Volume70(pub u8);

impl Default for Volume70 {
    fn default() -> Self {
        Self(70)
    }
}

impl From<u8> for Volume70 {
    fn from(value: u8) -> Self {
        Self(value.min(100))
    }
}

impl From<Volume70> for u8 {
    fn from(value: Volume70) -> Self {
        value.0
    }
}

/// Where the brakes' HUD sits (`westplay_shared::BRAKE_HUD_*`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum BrakeHudCorner {
    #[default]
    BottomLeft,
    BottomRight,
    TopLeft,
    TopRight,
}

/// How big the brakes' HUD is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum BrakeHudSize {
    #[default]
    Small,
    Medium,
    Large,
}

/// How big the mouse's dot is (`Settings::cursor_size`), times the one drawn at first.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CursorSize {
    Small,
    #[default]
    Normal,
    Large,
    Larger,
}

impl CursorSize {
    pub fn factor(self) -> f32 {
        match self {
            Self::Small => 0.7,
            Self::Normal => 1.0,
            Self::Large => 1.35,
            Self::Larger => 1.7,
        }
    }

    pub fn from_word(word: &str) -> Option<Self> {
        match word {
            "small" => Some(Self::Small),
            "normal" => Some(Self::Normal),
            "large" => Some(Self::Large),
            "larger" => Some(Self::Larger),
            _ => None,
        }
    }
}

/// How firm the dampers are (`Settings::suspension_damping`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Damping {
    Soft,
    #[default]
    Normal,
    Firm,
    Firmest,
}

impl Damping {
    pub fn level(self) -> westplay_setup::low_suspension::Damping {
        match self {
            Self::Soft => westplay_setup::low_suspension::Damping::Soft,
            Self::Normal => westplay_setup::low_suspension::Damping::Normal,
            Self::Firm => westplay_setup::low_suspension::Damping::Firm,
            Self::Firmest => westplay_setup::low_suspension::Damping::Firmest,
        }
    }

    /// From a page's word for it.
    pub fn from_word(word: &str) -> Option<Self> {
        match word {
            "soft" => Some(Self::Soft),
            "normal" => Some(Self::Normal),
            "firm" => Some(Self::Firm),
            "firmest" => Some(Self::Firmest),
            _ => None,
        }
    }
}

/// How low the front may go (`Settings::suspension_low_front`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LowFront {
    #[default]
    Normal,
    Low,
    Lowest,
}

impl LowFront {
    pub fn level(self) -> westplay_setup::low_suspension::Level {
        match self {
            Self::Normal => westplay_setup::low_suspension::Level::Normal,
            Self::Low => westplay_setup::low_suspension::Level::Low,
            Self::Lowest => westplay_setup::low_suspension::Level::Lowest,
        }
    }

    /// From a page's word for it.
    pub fn from_word(word: &str) -> Option<Self> {
        match word {
            "normal" => Some(Self::Normal),
            "low" => Some(Self::Low),
            "lowest" => Some(Self::Lowest),
            _ => None,
        }
    }
}

/// Which of the game's virtual mirrors show on the screen (owner 2026-11-18: "some like to simulate and don't want
/// the virtual mirrors; let them choose both, the right one only, the left one only, or none"). The right one only
/// at first: the driver sits on the left and sees the left glass mirror, the right one is the one wanted virtual.
/// The reversing camera is made from the left one, hidden or not.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum VirtualMirrors {
    None,
    #[default]
    Right,
    Left,
    Both,
}

impl VirtualMirrors {
    /// Its value on the bridge (`HostBlock::virtual_mirrors`).
    pub fn bridge_value(self) -> u32 {
        match self {
            Self::None => westplay_shared::VIRTUAL_MIRRORS_NONE,
            Self::Right => westplay_shared::VIRTUAL_MIRRORS_RIGHT,
            Self::Left => westplay_shared::VIRTUAL_MIRRORS_LEFT,
            Self::Both => westplay_shared::VIRTUAL_MIRRORS_BOTH,
        }
    }

    /// From a page's word for it (`none`, `right`, `left`, `both`).
    pub fn from_word(word: &str) -> Option<Self> {
        match word {
            "none" => Some(Self::None),
            "right" => Some(Self::Right),
            "left" => Some(Self::Left),
            "both" => Some(Self::Both),
            _ => None,
        }
    }
}

/// The Modo Personagem (the companion's Personagem page): walking about on foot by the truck (F8 with it stopped),
/// on by default (owner 2026-11-07: a fresh install "all ready, just get in the game and play"); the mouse's speed
/// while walking, in percent of the game's; the key getting out and back in; and who walks.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CharacterSettings {
    #[serde(deserialize_with = "lenient")]
    pub enabled: bool,
    #[serde(deserialize_with = "lenient")]
    pub sensitivity: CharacterSensitivity,
    #[serde(deserialize_with = "lenient")]
    pub key: CharacterKey,
    /// The key switching 1st and 3rd person camera while walking (owner 2026-12-19): V by default.
    #[serde(deserialize_with = "lenient")]
    pub camera_key: CharacterCameraKey,
    /// The key opening the wheel of gestures while walking (owner 2026-12-24): G by default.
    #[serde(deserialize_with = "lenient")]
    pub gesture_key: CharacterGestureKey,
    #[serde(deserialize_with = "lenient")]
    pub person: CharacterPerson,
    /// What the person with pieces to choose wears.
    #[serde(deserialize_with = "lenient")]
    pub outfit: CharacterOutfit,
    /// The key hints bar over the game (shown at first), and the key showing and hiding it there (none at first).
    #[serde(deserialize_with = "lenient")]
    pub hints: Shown,
    #[serde(deserialize_with = "lenient")]
    pub hints_key: HintsKey,
    /// The cargo's papers, coupling by hand, refuelling by hand, and paying that fuel at the pump's attendant:
    /// each on at first (owner 2026-11-13: "a switch for each, in the app and on the phone", the in-game phone's
    /// Settings the same ones).
    #[serde(deserialize_with = "lenient")]
    pub papers: Shown,
    #[serde(deserialize_with = "lenient")]
    pub coupling: Shown,
    #[serde(deserialize_with = "lenient")]
    pub refuel: Shown,
    #[serde(deserialize_with = "lenient")]
    pub pay_attendant: Shown,
    /// Changing seats in the cab (owner 2026-12-10): the driver's, the passenger's and the bed, by looking at one
    /// and pressing the key; the balloon saying so over the seat looked at; the bed among them (and how far
    /// behind the driver it is); getting in by the passenger's door too. All on at first, the key E.
    #[serde(deserialize_with = "lenient")]
    pub seats: Shown,
    #[serde(deserialize_with = "lenient")]
    pub seat_bubble: Shown,
    #[serde(deserialize_with = "lenient")]
    pub seat_key: SeatKey,
    #[serde(deserialize_with = "lenient")]
    pub bed: Shown,
    /// How far behind the driver's head the eyes go on the bed (`bedBack`: `bedDistance` before, whose 100 at first
    /// was at the cab's back wall, is left behind).
    #[serde(deserialize_with = "lenient")]
    pub bed_back: BedDistance,
    #[serde(deserialize_with = "lenient")]
    pub passenger_door: Shown,
    /// Staying on any seat with the truck moving (driving from the passenger's seat or the bed); off at first.
    #[serde(deserialize_with = "lenient")]
    pub seats_while_moving: bool,
}

impl CharacterSettings {
    /// The seats' choices as the bridge carries them ([`westplay_shared::CabSeats`]).
    pub fn cab_seats(&self) -> westplay_shared::CabSeats {
        westplay_shared::CabSeats {
            enabled: self.seats.0,
            bubble: self.seat_bubble.0,
            bed: self.bed.0,
            passenger_door: self.passenger_door.0,
            while_moving: self.seats_while_moving,
            key: self.seat_key.get(),
            bed_distance: self.bed_back.get(),
        }
    }
}

/// The key changing seats in the cab: a Windows virtual-key code (1 to 254), E if none or another.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "f64", into = "u32")]
pub struct SeatKey(u32);

impl SeatKey {
    pub fn new(code: f64) -> Self {
        if code.is_finite() && (1.0..=254.0).contains(&code) { Self(code as u32) } else { Self::default() }
    }

    pub fn get(self) -> u32 {
        self.0
    }
}

impl Default for SeatKey {
    fn default() -> Self {
        Self(westplay_shared::SEAT_KEY)
    }
}

impl From<f64> for SeatKey {
    fn from(value: f64) -> Self {
        Self::new(value)
    }
}

impl From<SeatKey> for u32 {
    fn from(key: SeatKey) -> Self {
        key.0
    }
}

/// How far behind the driver's head the bed is (centimetres), within what the bridge takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "f64", into = "u32")]
pub struct BedDistance(u32);

impl BedDistance {
    pub fn new(cm: f64) -> Self {
        if cm.is_finite() {
            let (least, most) = (f64::from(westplay_shared::BED_DISTANCE_LEAST), f64::from(westplay_shared::BED_DISTANCE_MOST));
            Self(cm.clamp(least, most).round() as u32)
        } else {
            Self::default()
        }
    }

    pub fn get(self) -> u32 {
        self.0
    }
}

impl Default for BedDistance {
    fn default() -> Self {
        Self(westplay_shared::BED_DISTANCE)
    }
}

impl From<f64> for BedDistance {
    fn from(value: f64) -> Self {
        Self::new(value)
    }
}

impl From<BedDistance> for u32 {
    fn from(cm: BedDistance) -> Self {
        cm.0
    }
}

impl Default for CharacterSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            sensitivity: CharacterSensitivity::default(),
            key: CharacterKey::default(),
            camera_key: CharacterCameraKey::default(),
            gesture_key: CharacterGestureKey::default(),
            person: CharacterPerson::default(),
            outfit: CharacterOutfit::default(),
            hints: Shown::default(),
            hints_key: HintsKey::default(),
            papers: Shown::default(),
            coupling: Shown::default(),
            refuel: Shown::default(),
            pay_attendant: Shown::default(),
            seats: Shown::default(),
            seat_bubble: Shown::default(),
            seat_key: SeatKey::default(),
            bed: Shown::default(),
            bed_back: BedDistance::default(),
            passenger_door: Shown::default(),
            seats_while_moving: false,
        }
    }
}

/// Something shown unless the player hid it: shown by default.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "bool", into = "bool")]
pub struct Shown(pub bool);

impl Default for Shown {
    fn default() -> Self {
        Self(true)
    }
}

impl From<bool> for Shown {
    fn from(value: bool) -> Self {
        Self(value)
    }
}

impl From<Shown> for bool {
    fn from(shown: Shown) -> Self {
        shown.0
    }
}

/// The key showing and hiding the key hints bar: a Windows virtual-key code (1 to 254), or 0 for none.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "f64", into = "u32")]
pub struct HintsKey(u32);

impl HintsKey {
    pub fn new(code: f64) -> Self {
        if code.is_finite() && (1.0..=254.0).contains(&code) { Self(code as u32) } else { Self(0) }
    }

    pub fn get(self) -> u32 {
        self.0
    }
}

impl From<f64> for HintsKey {
    fn from(value: f64) -> Self {
        Self::new(value)
    }
}

impl From<HintsKey> for u32 {
    fn from(key: HintsKey) -> Self {
        key.0
    }
}

/// The key getting out of the truck and back in: a Windows virtual-key code (1 to 254), F8 if none or another.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(from = "f64", into = "u32")]
pub struct CharacterKey(u32);

impl CharacterKey {
    pub fn new(code: f64) -> Self {
        if code.is_finite() && (1.0..=254.0).contains(&code) { Self(code as u32) } else { Self::default() }
    }

    pub fn get(self) -> u32 {
        self.0
    }
}

impl From<f64> for CharacterKey {
    fn from(value: f64) -> Self {
        Self::new(value)
    }
}

impl From<CharacterKey> for u32 {
    fn from(key: CharacterKey) -> Self {
        key.0
    }
}

impl Default for CharacterKey {
    fn default() -> Self {
        Self(CHARACTER_KEY)
    }
}

/// The key switching 1st and 3rd person camera on foot: a Windows virtual-key code (1 to 254), V if none or another.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "f64", into = "u32")]
pub struct CharacterCameraKey(u32);

impl CharacterCameraKey {
    pub fn new(code: f64) -> Self {
        if code.is_finite() && (1.0..=254.0).contains(&code) { Self(code as u32) } else { Self::default() }
    }

    pub fn get(self) -> u32 {
        self.0
    }
}

impl From<f64> for CharacterCameraKey {
    fn from(value: f64) -> Self {
        Self::new(value)
    }
}

impl From<CharacterCameraKey> for u32 {
    fn from(key: CharacterCameraKey) -> Self {
        key.0
    }
}

impl Default for CharacterCameraKey {
    fn default() -> Self {
        Self(CHARACTER_CAMERA_KEY)
    }
}

/// The key opening the wheel of gestures on foot: a Windows virtual-key code (1 to 254), G if none or another.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "f64", into = "u32")]
pub struct CharacterGestureKey(u32);

impl CharacterGestureKey {
    pub fn new(code: f64) -> Self {
        if code.is_finite() && (1.0..=254.0).contains(&code) { Self(code as u32) } else { Self::default() }
    }

    pub fn get(self) -> u32 {
        self.0
    }
}

impl From<f64> for CharacterGestureKey {
    fn from(value: f64) -> Self {
        Self::new(value)
    }
}

impl From<CharacterGestureKey> for u32 {
    fn from(key: CharacterGestureKey) -> Self {
        key.0
    }
}

impl Default for CharacterGestureKey {
    fn default() -> Self {
        Self(CHARACTER_GESTURE_KEY)
    }
}

/// Who walks: a place in the bridge's [`CHARACTER_PEOPLE`] (the default one if none or out of it).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(from = "f64", into = "u32")]
pub struct CharacterPerson(u32);

/// People in [`CHARACTER_PEOPLE`] not to be chosen for now (owner 2026-11-19: "turn the stout man off for now, his
/// animation isn't good; we'll polish him later"): his files stay in the mod, the default walks in his place.
pub const PEOPLE_OFF: &[usize] = &[4];

impl CharacterPerson {
    pub fn new(place: f64) -> Self {
        if place.is_finite()
            && place >= 0.0
            && (place as usize) < CHARACTER_PEOPLE.len()
            && !PEOPLE_OFF.contains(&(place as usize))
        {
            Self(place as u32)
        } else {
            Self::default()
        }
    }

    pub fn get(self) -> u32 {
        self.0
    }
}

impl From<f64> for CharacterPerson {
    fn from(value: f64) -> Self {
        Self::new(value)
    }
}

impl From<CharacterPerson> for u32 {
    fn from(person: CharacterPerson) -> Self {
        person.0
    }
}

impl Default for CharacterPerson {
    fn default() -> Self {
        Self(CHARACTER_PERSON as u32)
    }
}

/// What the person with pieces to choose wears (owner 2026-12-25: hair, hat, beard, glasses, clothes, each on its own;
/// 2026-12-26: caps, shirts, shorts, chains and colours): the hair is kept under a hat, and comes back without it; the
/// watch under the shirt's long sleeve likewise.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct CharacterOutfit {
    /// 0 bald, 1 cropped, 2 hair.
    pub hair: u8,
    /// 0 none, 1 hat, 2 straw hat, 3 trucker cap, 4 cap, 5 wide-brimmed felt hat.
    pub hat: u8,
    /// `westplay_shared::Outfit::beard`.
    pub beard: u8,
    #[serde(deserialize_with = "piece")]
    pub glasses: u8,
    #[serde(deserialize_with = "piece")]
    pub shirt: u8,
    #[serde(deserialize_with = "piece")]
    pub trousers: u8,
    /// 0 none, 1 trainers, 2 brown boots, 3 caramel boots, 4 slides.
    #[serde(deserialize_with = "piece")]
    pub shoes: u8,
    #[serde(deserialize_with = "piece")]
    pub watch: u8,
    pub chain: u8,
    pub skin: u8,
    pub shirt_color: u8,
    pub trousers_color: u8,
    pub hat_color: u8,
    /// The sports glasses'.
    pub glasses_color: u8,
    pub slides_color: u8,
    pub trainers_color: u8,
    /// 0 none, 1 the road ones.
    pub tattoo: u8,
    pub hoodie_color: u8,
    /// The hair's and the beard's.
    pub hair_color: u8,
}

/// A piece's number; as settings from before there was more than one of it have it, on (the first) or off.
fn piece<'de, D: serde::Deserializer<'de>>(from: D) -> Result<u8, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Piece {
        On(bool),
        Which(u8),
    }
    Ok(match Piece::deserialize(from)? {
        Piece::On(on) => u8::from(on),
        Piece::Which(which) => which,
    })
}

impl CharacterOutfit {
    /// As it's seen: the hat instead of the hair, no watch under the long sleeve (a piece there isn't: the first one).
    pub fn worn(self) -> westplay_shared::Outfit {
        let within = |piece: u8, count: u8| if piece < count { piece } else { 0 };
        let shirt = within(self.shirt, 6);
        // The hoodie isn't worn over bare legs, and hides the chain (`westplay_shared::Outfit::shirt`).
        let hoodie = shirt >= 4;
        let trousers = if hoodie { within(self.trousers, 3).max(1) } else { within(self.trousers, 3) };
        let (shoes, shoes_color) = match within(self.shoes, 5) {
            3 => (2, 1),
            4 => (3, within(self.slides_color, 3)),
            1 => (1, within(self.trainers_color, 3)),
            other => (other, 0),
        };
        westplay_shared::Outfit {
            head: match if shirt == 5 { 0 } else { within(self.hat, 6) } {
                0 => within(self.hair, 3),
                hat => 2 + hat,
            },
            beard: within(self.beard, 6),
            glasses: within(self.glasses, 4),
            shirt,
            watch: if shirt == 1 || hoodie { 0 } else { within(self.watch, 3) },
            trousers,
            shoes,
            chain: if hoodie { 0 } else { within(self.chain, 3) },
            skin: within(self.skin, 3) + 3 * within(self.tattoo, 2),
            shirt_color: if hoodie { within(self.hoodie_color, 4) } else { within(self.shirt_color, 5) },
            // Trousers come in 3 colours, shorts in 7.
            trousers_color: within(self.trousers_color, if trousers == 2 { 7 } else { 3 }),
            hat_color: within(self.hat_color, 3),
            shoes_color,
            glasses_color: within(self.glasses_color, 7),
            hair_color: within(self.hair_color, 5),
        }
    }
}

impl Default for CharacterOutfit {
    fn default() -> Self {
        Self {
            hair: 2,
            hat: 0,
            beard: 1,
            glasses: 1,
            shirt: 1,
            trousers: 1,
            shoes: 1,
            watch: 0,
            chain: 0,
            skin: 0,
            shirt_color: 0,
            trousers_color: 0,
            hat_color: 0,
            glasses_color: 0,
            slides_color: 0,
            trainers_color: 0,
            tattoo: 0,
            hoodie_color: 0,
            hair_color: 0,
        }
    }
}

/// The mouse's speed while walking, in percent: always within the bridge's [`CHARACTER_SENSITIVITY`] (corrected
/// on the way in).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(from = "f64", into = "u32")]
pub struct CharacterSensitivity(u32);

impl CharacterSensitivity {
    pub fn new(percent: f64) -> Self {
        let (least, most, _) = CHARACTER_SENSITIVITY;
        if percent.is_finite() { Self((percent.round() as u32).clamp(least, most)) } else { Self::default() }
    }

    pub fn get(self) -> u32 {
        self.0
    }
}

impl From<f64> for CharacterSensitivity {
    fn from(value: f64) -> Self {
        Self::new(value)
    }
}

impl From<CharacterSensitivity> for u32 {
    fn from(sensitivity: CharacterSensitivity) -> Self {
        sensitivity.0
    }
}

impl Default for CharacterSensitivity {
    fn default() -> Self {
        Self(CHARACTER_SENSITIVITY.2)
    }
}

/// The sound the players play: its tone (the cab's Settings › Equalizer), the same in every truck. As iOS's
/// AirPods have it (owner 2026-10-22): Recommended, the speakers as tuned, or Custom, the player's own curve
/// (kept while Recommended plays).
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SoundSettings {
    /// The player's own curve.
    #[serde(deserialize_with = "lenient")]
    pub equalizer: crate::speakers::Equalizer,
    /// Custom chosen: the curve plays (otherwise flat).
    #[serde(deserialize_with = "lenient")]
    pub custom: bool,
}

impl SoundSettings {
    /// The tone the players play: the curve if Custom is chosen, flat if Recommended.
    pub fn playing(&self) -> crate::speakers::Equalizer {
        if self.custom { self.equalizer.clamped() } else { crate::speakers::Equalizer::default() }
    }
}

/// Which GPU the cab is drawn on (the companion's Truck Screen): one the player chose, by its id
/// (`graphics::Adapter::id`), or (`None`) the one WestPlay picks. A chosen GPU that's gone (an external one
/// unplugged) leaves WestPlay picking.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct GraphicsSettings {
    #[serde(deserialize_with = "lenient")]
    pub gpu: Option<String>,
}

/// How the screen looks: its wallpaper (chosen in the cab's Settings or the companion's Customize) and its
/// icons (the companion's Customize).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LookSettings {
    /// A wallpaper's id: one of WestPlay's (`plain`) or the player's (`custom:…`, `customize`). None:
    /// the cabin page's own default.
    #[serde(deserialize_with = "lenient")]
    pub wallpaper: Option<String>,
    /// One of the player's icon sets, by name. None: WestPlay's own icons.
    #[serde(deserialize_with = "lenient")]
    pub icon_set: Option<String>,
    /// Light or dark icons, or (`auto`) as the screen is.
    #[serde(deserialize_with = "lenient")]
    pub icon_style: IconStyle,
    /// The opening the truck's screen plays as it powers on: the one chosen in the MaxDevMod Launcher (owner
    /// 2026-12-01: change it there and it changes on the truck's screen too).
    #[serde(deserialize_with = "lenient")]
    pub intro: Intro,
}

/// The MaxDevMod Launcher's openings (its Configurações), named as the Launcher names them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Intro {
    #[default]
    Ignicao,
    Caminhao,
    Velocimetro,
    Nenhuma,
}

/// Which of an icon's looks the screen shows: as the screen is (light or dark), or always one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum IconStyle {
    #[default]
    Auto,
    Light,
    Dark,
}

/// Using the truck screen: hold the interaction key (or press it, toggled), and the mouse moves a cursor on
/// the screen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct InteractionSettings {
    #[serde(deserialize_with = "lenient")]
    pub key: KeyCode,
    #[serde(deserialize_with = "lenient")]
    pub mode: InteractionMode,
    #[serde(deserialize_with = "lenient")]
    pub sensitivity: Sensitivity,
}

/// How the interaction key is used: held while using the screen, or pressed once to start and again to stop
/// (owner 2026-10-21: a player's suggestion, a switch in the companion).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum InteractionMode {
    #[default]
    Hold,
    Toggle,
}

/// A key of the keyboard or a button of the mouse, as Windows numbers it (its virtual-key code: 0x05 the
/// mouse's back button, 0x31 the 1 key, 0xA4 Left Alt). Every keybind is any of them (owner 2026-10-21); the
/// first versions offered four, by name, which still read.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(into = "u32")]
pub struct KeyCode(u32);

impl KeyCode {
    /// Left Alt: free in the game's default controls and comfortable to hold while driving. (Not Right Alt:
    /// on many layouts, Turkish among them, it is AltGr, which also sends a Ctrl press, a gearbox key for
    /// many players.)
    pub const LEFT_ALT: Self = Self(0xa4);

    /// A virtual-key code, if it's one (1 to 254).
    pub fn new(code: u32) -> Option<Self> {
        (1..=0xfe).contains(&code).then_some(Self(code))
    }

    /// The Windows virtual-key code the plugin checks.
    pub fn virtual_key(self) -> u32 {
        self.0
    }

    /// A keyboard key's name as Windows gives it for the player's keyboard ("Right Ctrl", "Num 4", "Q"):
    /// the companion's keybinds. `None` for a mouse button, or a key Windows has no name for.
    pub fn name(code: u32) -> Option<String> {
        use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyNameTextW, MAPVK_VK_TO_VSC_EX, MapVirtualKeyW};
        // SAFETY: plain queries; the buffer is a local the call writes within its length.
        unsafe {
            // The scan code, 0xE0xx for an extended key (right Ctrl and Alt, the arrows, Insert...).
            let scancode = MapVirtualKeyW(code, MAPVK_VK_TO_VSC_EX);
            if scancode == 0 {
                return None;
            }
            let extended = i32::from(scancode & 0xff00 == 0xe000);
            let lparam = ((scancode & 0xff) as i32) << 16 | extended << 24;
            let mut name = [0u16; 64];
            let length = usize::try_from(GetKeyNameTextW(lparam, &mut name)).ok().filter(|&n| n > 0)?;
            Some(String::from_utf16_lossy(&name[..length]))
        }
    }

    /// The four keys the first versions offered, by the names they saved.
    fn named(name: &str) -> Option<Self> {
        Some(Self(match name {
            "leftAlt" => 0xa4,
            "rightCtrl" => 0xa3,
            "mouseBack" => 0x05,
            "mouseForward" => 0x06,
            _ => return None,
        }))
    }
}

impl Default for KeyCode {
    fn default() -> Self {
        Self::LEFT_ALT
    }
}

impl From<KeyCode> for u32 {
    fn from(key: KeyCode) -> Self {
        key.0
    }
}

impl<'de> Deserialize<'de> for KeyCode {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = serde_json::Value::deserialize(deserializer)?;
        let key = match &value {
            serde_json::Value::Number(code) => code.as_u64().and_then(|code| Self::new(u32::try_from(code).ok()?)),
            serde_json::Value::String(name) => Self::named(name),
            _ => None,
        };
        key.ok_or_else(|| serde::de::Error::custom(format!("not a key: {value}")))
    }
}

/// The keys for what WestPlay does from the game (owner 2026-10-21: every keybind customizable in the
/// companion): the playing app's volume up and down a step, and play or pause it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Keybinds {
    pub volume_up: Binding,
    pub volume_down: Binding,
    pub play_pause: Binding,
    /// Takes the phone out in the game, or puts it away (owner 2026-11-01).
    pub phone: Binding,
    /// Takes the phone out on its Personagem app (owner 2026-11-07).
    pub character: Binding,
    /// Hides the key hints bar over the game, or shows it again (owner 2026-11-07).
    pub hints: Binding,
    /// Emergency rough-road suspension trigger (owner 2026-11-22).
    pub rough_road: Binding,
    /// Opens or closes the driver's backpack (and cabin glovebox inside the truck; owner 2026-12-08).
    pub backpack: Binding,
    /// Hides the driver's needs' rings, or shows them again (owner 2026-12-28).
    pub needs: Binding,
    /// Marks the convenience store where the player stands (owner 2026-12-29).
    pub shop: Binding,
    /// Marks the fuel pump by the player (owner 2026-12-30).
    pub pump: Binding,
    /// Marks the hotel where the player stands (owner 2026-12-31).
    pub hotel: Binding,
    /// The backpack's quick places (owner 2026-12-29).
    pub quick1: Binding,
    pub quick2: Binding,
    pub quick3: Binding,
    pub quick4: Binding,
}

impl<'de> Deserialize<'de> for Keybinds {
    /// Each binding read on its own, one that doesn't fit falling back to its own default (as `lenient`, but
    /// a binding has no default of its own: each keybind's is another key).
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let file = serde_json::Value::deserialize(deserializer)?;
        let defaults = Self::default();
        let binding = |name: &str, default: Binding| {
            file.get(name).and_then(|value| Binding::deserialize(value).ok()).unwrap_or(default)
        };
        let mut read = Self {
            volume_up: binding("volumeUp", defaults.volume_up),
            volume_down: binding("volumeDown", defaults.volume_down),
            play_pause: binding("playPause", defaults.play_pause),
            phone: binding("phone", defaults.phone),
            character: binding("character", defaults.character),
            hints: binding("hints", defaults.hints),
            rough_road: binding("roughRoad", defaults.rough_road),
            backpack: binding("backpack", defaults.backpack),
            needs: binding("needs", defaults.needs),
            shop: binding("shop", defaults.shop),
            pump: binding("pump", defaults.pump),
            hotel: binding("hotel", defaults.hotel),
            quick1: binding("quick1", defaults.quick1),
            quick2: binding("quick2", defaults.quick2),
            quick3: binding("quick3", defaults.quick3),
            quick4: binding("quick4", defaults.quick4),
        };
        // The first ones they had (the number pad's 1 to 4), never changed by the player: as they are now.
        let quick = [&mut read.quick1, &mut read.quick2, &mut read.quick3, &mut read.quick4];
        let first = |(i, one): (usize, &&mut Binding)| {
            one.key.0 == 0x61 + i as u32 && !one.with_interaction_key && one.pad.is_none()
        };
        if quick.iter().enumerate().all(first) {
            quick.into_iter().for_each(|one| one.key.0 += 1);
        }
        Ok(read)
    }
}

impl Default for Keybinds {
    /// The interaction key with 1, 2 and 3 (as promised to the players who asked: Alt+1, Alt+2, Alt+3), in a
    /// row as on a stereo (owner 2026-10-21): volume down, play/pause between, volume up; the phone next, with 4;
    /// then the phone's Personagem with 5, the key hints bar with 6 (owner 2026-11-07), emergency rough-road
    /// suspension with 7 (owner 2026-11-22), and the backpack on I alone (owner 2026-12-08).
    fn default() -> Self {
        let with_key = |code| Binding { key: KeyCode(code), with_interaction_key: true, pad: None };
        let alone = |code| Binding { key: KeyCode(code), with_interaction_key: false, pad: None };
        Self {
            volume_down: with_key(0x31),
            play_pause: with_key(0x32),
            volume_up: with_key(0x33),
            phone: with_key(0x34),
            character: with_key(0x35),
            hints: with_key(0x36),
            rough_road: with_key(0x37),
            backpack: Binding { key: KeyCode(0x49), with_interaction_key: false, pad: None },
            needs: with_key(0x38),
            shop: with_key(0x45),
            // B, for "bomba".
            pump: with_key(0x42),
            hotel: with_key(0x48),
            // The number pad's 2 to 5, alone (owner 2026-12-29: Ctrl crouches on foot, Shift changes gear; 2026-12-30:
            // its 1 has another use).
            quick1: alone(0x62),
            quick2: alone(0x63),
            quick3: alone(0x64),
            quick4: alone(0x65),
        }
    }
}

impl Keybinds {
    /// The key that marks the store, the pump or the hotel as the phone chose it: a letter, with the interaction key. Not one
    /// another keybind has that way.
    pub fn with_letter(mut self, marks: Keybind, key: u32) -> Option<Self> {
        let free = |keybind: Keybind| keybind == marks || keybind.quick().is_some() || self.bridge_values()[keybind as usize] != keybind_value(key, true);
        let letter = (0x41..=0x5a).contains(&key) && key != 0x57 && Keybind::ALL.into_iter().all(free);
        let binding = match marks {
            Keybind::Shop => &mut self.shop,
            Keybind::Pump => &mut self.pump,
            Keybind::Hotel => &mut self.hotel,
            _ => return None,
        };
        (binding.key, binding.with_interaction_key) = (KeyCode(key), true);
        letter.then_some(self)
    }

    /// Each keybind as the bridge carries it ([`westplay_shared::keybind_value`]), in [`Keybind::ALL`]'s order.
    pub fn bridge_values(&self) -> [u32; KEYBIND_COUNT] {
        Keybind::ALL.map(|keybind| {
            let binding = match keybind {
                Keybind::VolumeUp => self.volume_up,
                Keybind::VolumeDown => self.volume_down,
                Keybind::PlayPause => self.play_pause,
                Keybind::Phone => self.phone,
                Keybind::Character => self.character,
                Keybind::Hints => self.hints,
                Keybind::RoughRoad => self.rough_road,
                Keybind::Backpack => self.backpack,
                Keybind::Needs => self.needs,
                Keybind::Shop => self.shop,
                Keybind::Pump => self.pump,
                Keybind::Hotel => self.hotel,
                Keybind::Quick1 => self.quick1,
                Keybind::Quick2 => self.quick2,
                Keybind::Quick3 => self.quick3,
                Keybind::Quick4 => self.quick4,
            };
            keybind_value(binding.key.virtual_key(), binding.with_interaction_key)
        })
    }

    /// Each keybind's controller button as the bridge carries it (`HostBlock::pad_buttons` and `pad_devices`;
    /// `(0, 0)`: none), in [`Keybind::ALL`]'s order.
    pub fn bridge_pads(&self) -> [(u32, u32); KEYBIND_COUNT] {
        Keybind::ALL.map(|keybind| {
            let binding = match keybind {
                Keybind::VolumeUp => self.volume_up,
                Keybind::VolumeDown => self.volume_down,
                Keybind::PlayPause => self.play_pause,
                Keybind::Phone => self.phone,
                Keybind::Character => self.character,
                Keybind::Hints => self.hints,
                Keybind::RoughRoad => self.rough_road,
                Keybind::Backpack => self.backpack,
                Keybind::Needs => self.needs,
                Keybind::Shop => self.shop,
                Keybind::Pump => self.pump,
                Keybind::Hotel => self.hotel,
                Keybind::Quick1 => self.quick1,
                Keybind::Quick2 => self.quick2,
                Keybind::Quick3 => self.quick3,
                Keybind::Quick4 => self.quick4,
            };
            binding.pad.and_then(PadBinding::button).map_or((0, 0), |button| (button.value(), button.device()))
        })
    }
}

/// Which individual shortcut pills appear in the bottom key-hints HUD bar (owner 2026-12-08).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct HintsItems {
    #[serde(deserialize_with = "lenient")]
    pub get_out: Shown,
    #[serde(deserialize_with = "lenient")]
    pub screen: Shown,
    #[serde(deserialize_with = "lenient")]
    pub phone: Shown,
    #[serde(deserialize_with = "lenient")]
    pub character: Shown,
    #[serde(deserialize_with = "lenient")]
    pub backpack: Shown,
    #[serde(deserialize_with = "lenient")]
    pub hide_bar: Shown,
    #[serde(deserialize_with = "lenient")]
    pub camera: Shown,
    /// Where on the screen the icon stands, and how big: a percentage, 0 as at first (owner 2026-12-22).
    #[serde(deserialize_with = "lenient")]
    pub place: HintsPlace,
    #[serde(deserialize_with = "lenient")]
    pub size: u16,
}

/// Where on the screen the keys' icon stands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum HintsPlace {
    TopLeft,
    Top,
    TopRight,
    Left,
    Right,
    BottomLeft,
    /// As the first time (`westplay_shared::hints_look`).
    #[default]
    Bottom,
    BottomRight,
}

impl HintsPlace {
    /// Across and down: -1 at the left edge or the top, 0 in the middle, 1 at the other.
    pub fn sides(self) -> (i8, i8) {
        use HintsPlace::*;
        match self {
            TopLeft => (-1, -1),
            Top => (0, -1),
            TopRight => (1, -1),
            Left => (-1, 0),
            Right => (1, 0),
            BottomLeft => (-1, 1),
            Bottom => (0, 1),
            BottomRight => (1, 1),
        }
    }
}

impl HintsItems {
    fn look(&self) -> westplay_shared::hints_look::HintsLook {
        let (across, down) = self.place.sides();
        let size = if self.size == 0 { 100 } else { u32::from(self.size) };
        westplay_shared::hints_look::HintsLook { across, down, size }
    }

    /// Packs the 7 HUD item switches and the icon's look into `HostBlock::hints_mask` (bit 31 = configured).
    pub fn mask(&self) -> u32 {
        (1u32 << 31)
            | u32::from(self.get_out.0)
            | (u32::from(self.screen.0) << 1)
            | (u32::from(self.phone.0) << 2)
            | (u32::from(self.character.0) << 3)
            | (u32::from(self.backpack.0) << 4)
            | (u32::from(self.hide_bar.0) << 5)
            | (u32::from(self.camera.0) << 6)
            | self.look().pack()
    }
}

/// A key for one of WestPlay's actions, pressed alone or while holding the interaction key (while using the
/// screen, toggled).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Binding {
    pub key: KeyCode,
    pub with_interaction_key: bool,
    /// A controller's button for it too (owner 2026-12-01: the wheel's, an Xbox or PlayStation controller's),
    /// pressed alone; `None`: none. One that isn't a button is dropped on the way in.
    #[serde(default, deserialize_with = "pad_binding", skip_serializing_if = "Option::is_none")]
    pub pad: Option<PadBinding>,
}

/// A controller's button as the settings keep it: [`PadButton::value`] and [`PadButton::device`], numbers the
/// Launcher's capture gives.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PadBinding {
    pub button: u32,
    pub device: u32,
}

impl PadBinding {
    pub fn of(button: PadButton) -> Self {
        Self { button: button.value(), device: button.device() }
    }

    pub fn button(self) -> Option<PadButton> {
        PadButton::of(self.button, self.device)
    }
}

/// A binding's controller button: `None` for anything that isn't one (never the binding's whole fall back).
fn pad_binding<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<PadBinding>, D::Error> {
    let value = serde_json::Value::deserialize(deserializer)?;
    Ok(PadBinding::deserialize(value).ok().filter(|pad| pad.button().is_some()))
}

/// How WestPlay sits on the truck's screen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ScreenSettings {
    #[serde(deserialize_with = "lenient")]
    pub truck_strip: TruckStrip,
    /// The split screen (the companion's Truck Screen): the game's map squeezed into one half of its GPS screens,
    /// from the game's next start (WestPlay's mod is made again for it), or off, the game's own.
    #[serde(deserialize_with = "lenient")]
    pub split: westplay_setup::game_mod::Split,
    /// Render resolution tier (`gps_drawable_size`) for in-cabin GPS screens in `westplay.scs`.
    #[serde(deserialize_with = "lenient")]
    pub resolution: westplay_setup::game_mod::ScreenResolution,
    /// Keep the in-cabin screen powered on even when the truck's electrics/engine are off.
    #[serde(deserialize_with = "lenient")]
    pub keep_screen_on: bool,
}

/// The truck's own strip beside WestPlay (the Scania Smart Dash's, the DAF's status bar): kept where the
/// truck has one, or WestPlay takes the whole screen. The cabin page applies it (`oemMode` there), and its
/// Settings can change it (Appearance › Vehicle Bar), as the companion's Controls can.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TruckStrip {
    #[default]
    Auto,
    Off,
}

/// How fast the cursor moves: a multiplier on its whole speed curve. Always within [`Self::MIN`] and
/// [`Self::MAX`]: values from a file or the companion window are corrected on the way in.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(from = "f32", into = "f32")]
pub struct Sensitivity(f32);

impl Sensitivity {
    pub const MIN: f32 = 0.5;
    pub const MAX: f32 = 3.0;

    /// Out-of-range values are clamped; anything that isn't a number is the default.
    pub fn new(value: f32) -> Self {
        if value.is_finite() { Self(value.clamp(Self::MIN, Self::MAX)) } else { Self::default() }
    }

    pub fn get(self) -> f32 {
        self.0
    }
}

impl From<f32> for Sensitivity {
    fn from(value: f32) -> Self {
        Self::new(value)
    }
}

impl From<Sensitivity> for f32 {
    fn from(sensitivity: Sensitivity) -> Self {
        sensitivity.0
    }
}

impl Default for Sensitivity {
    fn default() -> Self {
        Self(1.0)
    }
}

/// Deserializes a field, falling back to its default when the stored value doesn't fit (a typo, or a value
/// a newer version of WestPlay wrote), instead of failing the whole file.
pub(crate) fn lenient<'de, D: Deserializer<'de>, T: DeserializeOwned + Default>(deserializer: D) -> Result<T, D::Error> {
    let value = serde_json::Value::deserialize(deserializer)?;
    Ok(T::deserialize(value).unwrap_or_default())
}

/// The file's content: the version, then the settings.
#[derive(Serialize)]
struct FileContent<'a> {
    version: u32,
    #[serde(flatten)]
    settings: &'a Settings,
}

/// Brings settings written by an older version up to [`SETTINGS_VERSION`].
fn migrate(mut file: serde_json::Value, version: u32) -> serde_json::Value {
    // 2: the interaction key a virtual-key code (any key), not one of four names.
    if version < 2
        && let Some(key) = file.pointer_mut("/interaction/key")
        && let Some(named) = key.as_str().and_then(KeyCode::named)
    {
        *key = serde_json::Value::from(named.virtual_key());
    }
    file
}

/// Reads settings from the JSON of a settings file.
pub fn parse(json: &str) -> Result<Settings, serde_json::Error> {
    let file: serde_json::Value = serde_json::from_str(json)?;
    let version = file.get("version").and_then(serde_json::Value::as_u64).unwrap_or(0) as u32;
    serde_json::from_value(migrate(file, version))
}

pub fn to_json(settings: &Settings) -> String {
    let content = FileContent { version: SETTINGS_VERSION, settings };
    serde_json::to_string_pretty(&content).expect("settings always serialize")
}

/// The settings file on disk.
pub struct SettingsFile {
    path: PathBuf,
}

impl SettingsFile {
    pub fn in_dir(dir: &Path) -> Self {
        Self { path: dir.join("settings.json") }
    }

    /// The saved settings, or the defaults when there are none. A file that can't be read is set aside.
    pub fn load(&self) -> Settings {
        let json = match std::fs::read_to_string(&self.path) {
            Ok(json) => json,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Settings::first(),
            Err(e) => {
                log!("cannot read {}: {e}", self.path.display());
                return Settings::default();
            }
        };
        parse(&json).unwrap_or_else(|e| {
            let aside = self.path.with_extension("json.bad");
            log!("{} is not valid ({e}); moved to {}", self.path.display(), aside.display());
            let _ = std::fs::rename(&self.path, aside);
            Settings::default()
        })
    }

    /// Writes the settings; a crash midway leaves the previous file intact.
    pub fn save(&self, settings: &Settings) -> io::Result<()> {
        if let Some(dir) = self.path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let partial = self.path.with_extension("json.partial");
        std::fs::write(&partial, to_json(settings))?;
        std::fs::rename(partial, &self.path)
    }
}

impl Settings {
    /// Someone new's: as the defaults, but the brakes' and the gearbox's HUDs off till they turn them on (owner 2026-12-29).
    /// Not in the defaults, which are also what a file from before those options is read with: whoever has them keeps them.
    fn first() -> Self {
        let mut first = Self::default();
        first.brake_hud = Shown(false);
        first.gear_hud.enabled = false;
        first
    }
}

#[cfg(test)]
#[test]
fn someone_new_has_neither_hud_and_nobody_loses_theirs() {
    let dir = std::env::temp_dir().join(format!("maxdevmod-first-{}", std::process::id()));
    let file = SettingsFile::in_dir(&dir);
    let first = file.load();
    assert!(!first.brake_hud.0 && !first.gear_hud.enabled);
    // Saved for anything else, they stay off.
    file.save(&first).unwrap();
    assert_eq!(file.load(), first);
    // A file which doesn't say: as it always was.
    let old = parse("{}").unwrap();
    assert!(old.brake_hud.0 && old.gear_hud.enabled);
    std::fs::remove_dir_all(dir).unwrap();
}

/// The current settings, shared between the app (which changes them) and the host thread (which applies
/// them). The generation tells the host something changed.
#[derive(Default)]
pub struct SharedSettings {
    current: RwLock<Settings>,
    generation: AtomicU64,
}

impl SharedSettings {
    pub fn new(settings: Settings) -> Self {
        Self { current: RwLock::new(settings), generation: AtomicU64::new(1) }
    }

    pub fn get(&self) -> Settings {
        self.current.read().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub fn set(&self, settings: Settings) {
        *self.current.write().unwrap_or_else(|e| e.into_inner()) = settings;
        self.generation.fetch_add(1, Ordering::AcqRel);
    }

    /// Changes whenever the settings do.
    pub fn generation(&self) -> u64 {
        self.generation.load(Ordering::Acquire)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_modo_personagem_is_on_at_first_and_its_mouse_kept_in_range() {
        let settings = parse(r#"{"version": 2}"#).unwrap();
        assert!(settings.character.enabled);
        let off = parse(r#"{"version": 2, "character": {"enabled": false}}"#).unwrap();
        assert!(!off.character.enabled);
        assert_eq!(settings.character.sensitivity.get(), 50);
        assert_eq!((settings.character.key.get(), settings.character.person.get()), (0x77, 0));
        let chosen = parse(r#"{"version": 2, "character": {"key": 117, "person": 1}}"#).unwrap();
        assert_eq!((chosen.character.key.get(), chosen.character.person.get()), (117, 1));
        let wrong = parse(r#"{"version": 2, "character": {"key": 999, "person": 99}}"#).unwrap();
        assert_eq!((wrong.character.key.get(), wrong.character.person.get()), (0x77, 0));
        let set = parse(r#"{"version": 2, "character": {"enabled": true, "sensitivity": 999}}"#).unwrap();
        assert!(set.character.enabled);
        assert_eq!(set.character.sensitivity.get(), 200);
        assert_eq!(
            parse(r#"{"version": 2, "character": {"sensitivity": "x"}}"#).unwrap().character.sensitivity.get(),
            50
        );
        let back = parse(&to_json(&set)).unwrap();
        assert_eq!(back.character, set.character);
    }

    #[test]
    fn keys_have_windows_names_and_mouse_buttons_none() {
        // The names are the keyboard layout's, so only that there's one.
        assert!(KeyCode::name(0x31).is_some_and(|name| !name.is_empty()));
        assert!(KeyCode::name(0xa3).is_some());
        assert_eq!(KeyCode::name(0x05), None);
    }

    #[test]
    fn round_trips_through_the_file_format() {
        let settings = Settings {
            interaction: InteractionSettings {
                key: KeyCode::new(0x05).unwrap(),
                mode: InteractionMode::Toggle,
                sensitivity: Sensitivity::new(1.6),
            },
            keybinds: Keybinds {
                volume_up: Binding { key: KeyCode::new(0x6b).unwrap(), with_interaction_key: false, pad: None },
                ..Keybinds::default()
            },
            screen: ScreenSettings { truck_strip: TruckStrip::Off, ..Default::default() },
            look: LookSettings {
                wallpaper: Some("custom:Dusk".into()),
                icon_set: Some("Retro".into()),
                icon_style: IconStyle::Dark,
                intro: Intro::Caminhao,
            },
            graphics: GraphicsSettings { gpu: Some("10de:2702:00000000:161".into()) },
            sound: SoundSettings {
                equalizer: crate::speakers::Equalizer { bass: -3, mid: 1, treble: 2 },
                custom: true,
            },
            character: CharacterSettings {
                enabled: true,
                sensitivity: CharacterSensitivity::new(70.0),
                key: CharacterKey::new(0x75 as f64),
                camera_key: CharacterCameraKey::new(0x43 as f64),
                gesture_key: CharacterGestureKey::new(0x48 as f64),
                person: CharacterPerson::new(9.0),
                outfit: CharacterOutfit { hat: 4, beard: 5, shirt: 3, watch: 2, hat_color: 1, ..Default::default() },
                hints: Shown(false),
                hints_key: HintsKey::new(0x79 as f64),
                papers: Shown(false),
                coupling: Shown(false),
                refuel: Shown(true),
                pay_attendant: Shown(false),
                seats: Shown(true),
                seat_bubble: Shown(false),
                seat_key: SeatKey::new(0x47 as f64),
                bed: Shown(false),
                bed_back: BedDistance::new(80.0),
                passenger_door: Shown(true),
                seats_while_moving: true,
            },
            ..Settings::default()
        };
        let json = to_json(&settings);
        assert!(json.contains("\"version\": 2"), "{json}");
        assert!(json.contains("\"key\": 5"), "{json}");
        assert!(json.contains("\"mode\": \"toggle\""), "{json}");
        assert!(json.contains("\"truckStrip\": \"off\""), "{json}");
        assert!(json.contains("\"coupling\": false"), "{json}");
        assert!(json.contains("\"payAttendant\": false"), "{json}");
        assert_eq!(parse(&json).unwrap(), settings);
    }

    #[test]
    fn missing_settings_take_their_defaults() {
        assert_eq!(parse(r#"{"version": 1}"#).unwrap(), Settings::default());
        // The key hints bar: shown, with no key, unless chosen.
        assert_eq!(Settings::default().character.hints, Shown(true));
        assert_eq!(Settings::default().character.hints_key.get(), 0);
        assert_eq!(HintsKey::new(300.0).get(), 0);
        let partial = parse(r#"{"version": 1, "interaction": {"sensitivity": 2.0}}"#).unwrap();
        assert_eq!(partial.interaction.key, KeyCode::LEFT_ALT);
        assert_eq!(partial.interaction.mode, InteractionMode::Hold);
        assert_eq!(partial.interaction.sensitivity.get(), 2.0);
        // From before the keybinds: the interaction key with 1 (down), 2 (play/pause) and 3 (up).
        assert_eq!(partial.keybinds, Keybinds::default());
        let with_key = |code| Binding { key: KeyCode::new(code).unwrap(), with_interaction_key: true, pad: None };
        assert_eq!(
            [partial.keybinds.volume_down, partial.keybinds.play_pause, partial.keybinds.volume_up],
            [with_key(0x31), with_key(0x32), with_key(0x33)]
        );
        // Files from before the truck strip was a setting keep it on Auto.
        assert_eq!(partial.screen.truck_strip, TruckStrip::Auto);
        // And from before the GPU was: WestPlay picks it.
        assert_eq!(partial.graphics.gpu, None);
    }

    #[test]
    fn a_bad_value_falls_back_to_its_default_without_losing_the_others() {
        let settings = parse(r#"{"version": 1, "interaction": {"key": "capsLock", "sensitivity": 2.0}}"#).unwrap();
        assert_eq!(settings.interaction.key, KeyCode::LEFT_ALT);
        assert_eq!(settings.interaction.sensitivity.get(), 2.0);
        let settings = parse(r#"{"interaction": {"key": "rightCtrl", "sensitivity": "fast"}}"#).unwrap();
        assert_eq!(settings.interaction.key.virtual_key(), 0xa3);
        assert_eq!(settings.interaction.sensitivity, Sensitivity::default());
        let settings = parse(r#"{"screen": {"truckStrip": "sideways"}, "interaction": {"key": "rightCtrl"}}"#).unwrap();
        assert_eq!(settings.screen.truck_strip, TruckStrip::Auto);
        assert_eq!(settings.interaction.key.virtual_key(), 0xa3);
        // A key no keyboard has, and a binding missing its key: their defaults.
        let settings =
            parse(r#"{"version": 2, "interaction": {"key": 999}, "keybinds": {"volumeUp": {"key": 300}}}"#).unwrap();
        assert_eq!(settings.interaction.key, KeyCode::LEFT_ALT);
        assert_eq!(settings.keybinds.volume_up, Keybinds::default().volume_up);
        // Each broken binding its own default, never another keybind's key.
        let settings = parse(
            r#"{"version": 2, "keybinds": {"volumeDown": {"key": 300}, "playPause": "f9", "volumeUp": {"key": 107, "withInteractionKey": false}}}"#,
        )
        .unwrap();
        let defaults = Keybinds::default();
        assert_eq!(settings.keybinds.volume_down, defaults.volume_down);
        assert_eq!(settings.keybinds.play_pause, defaults.play_pause);
        assert_eq!(
            settings.keybinds.volume_up,
            Binding { key: KeyCode::new(107).unwrap(), with_interaction_key: false, pad: None }
        );
        // Not an object at all: every default.
        assert_eq!(parse(r#"{"version": 2, "keybinds": 4}"#).unwrap().keybinds, defaults);
    }

    #[test]
    fn the_quick_places_first_keys_move_on_and_a_chosen_one_stays() {
        let keys = |first: u32| {
            let alone = |key: u32| serde_json::json!({ "key": key, "withInteractionKey": false });
            let file = serde_json::json!({ "quick1": alone(first), "quick2": alone(0x62), "quick3": alone(0x63), "quick4": alone(0x64) });
            let read: Keybinds = serde_json::from_value(file).unwrap();
            [read.quick1, read.quick2, read.quick3, read.quick4].map(|one| one.key.0)
        };
        assert_eq!(keys(0x61), [0x62, 0x63, 0x64, 0x65]);
        assert_eq!(keys(0x70), [0x70, 0x62, 0x63, 0x64]);
        let now = serde_json::to_value(Keybinds::default()).unwrap();
        assert_eq!(serde_json::from_value::<Keybinds>(now).unwrap(), Keybinds::default());
    }

    #[test]
    fn a_keybinds_controller_button_is_kept_and_a_broken_one_dropped() {
        let settings = parse(
            r#"{"version": 2, "keybinds": {"phone": {"key": 117, "withInteractionKey": false, "pad": {"button": 16777220, "device": 3105162349}}, "hints": {"key": 54, "withInteractionKey": true, "pad": {"button": 99}}}}"#,
        )
        .unwrap();
        assert_eq!(
            settings.keybinds.phone.pad.and_then(PadBinding::button),
            Some(PadButton::Button { device: 3_105_162_349, index: 4 })
        );
        assert_eq!(settings.keybinds.phone.key.virtual_key(), 117);
        // Not a button: no button, the key kept.
        assert_eq!(settings.keybinds.hints.pad, None);
        assert_eq!(settings.keybinds.hints.key.virtual_key(), 54);
        let pads = settings.keybinds.bridge_pads();
        assert_eq!(pads[Keybind::Phone as usize], (16_777_220, 3_105_162_349));
        assert_eq!(pads[Keybind::Hints as usize], (0, 0));
        let back: Settings = serde_json::from_str(&serde_json::to_string(&settings).unwrap()).unwrap();
        assert_eq!(back.keybinds, settings.keybinds);
    }

    #[test]
    fn the_first_versions_keys_by_name_become_their_codes() {
        for (name, code) in [("leftAlt", 0xa4), ("rightCtrl", 0xa3), ("mouseBack", 0x05), ("mouseForward", 0x06)] {
            let json = format!(r#"{{"version": 1, "interaction": {{"key": "{name}"}}}}"#);
            assert_eq!(parse(&json).unwrap().interaction.key.virtual_key(), code, "{name}");
        }
        // Any key now, by its code.
        let settings = parse(r#"{"version": 2, "interaction": {"key": 192, "mode": "toggle"}}"#).unwrap();
        assert_eq!(settings.interaction.key.virtual_key(), 192);
        assert_eq!(settings.interaction.mode, InteractionMode::Toggle);
    }

    #[test]
    fn sensitivity_stays_in_range() {
        assert_eq!(Sensitivity::new(10.0).get(), Sensitivity::MAX);
        assert_eq!(Sensitivity::new(0.0).get(), Sensitivity::MIN);
        assert_eq!(Sensitivity::new(f32::NAN), Sensitivity::default());
        let stored = parse(r#"{"interaction": {"sensitivity": 99}}"#).unwrap();
        assert_eq!(stored.interaction.sensitivity.get(), Sensitivity::MAX);
    }

    #[test]
    fn unknown_fields_are_ignored() {
        assert_eq!(parse(r#"{"version": 9, "futureThing": [1, 2]}"#).unwrap(), Settings::default());
    }

    #[test]
    fn an_unreadable_file_is_set_aside() {
        let dir = std::env::temp_dir().join(format!("westplay-settings-test-{}", std::process::id()));
        let file = SettingsFile::in_dir(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("settings.json"), "{ not json").unwrap();
        assert_eq!(file.load(), Settings::default());
        assert!(dir.join("settings.json.bad").exists());

        let settings = Settings {
            interaction: InteractionSettings {
                key: KeyCode::new(0xa3).unwrap(),
                sensitivity: Sensitivity::new(2.0),
                ..InteractionSettings::default()
            },
            ..Settings::default()
        };
        file.save(&settings).unwrap();
        assert_eq!(file.load(), settings);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn shared_settings_count_changes() {
        let shared = SharedSettings::new(Settings::default());
        let before = shared.generation();
        let mut changed = Settings::default();
        changed.interaction.key = KeyCode::new(0x06).unwrap();
        shared.set(changed.clone());
        assert_ne!(shared.generation(), before);
        assert_eq!(shared.get(), changed);
    }

    #[test]
    fn the_dirt_in_force_is_the_presets_or_personalizados() {
        let custom = DirtCustom::from_steps([1, 2, 3, 4, 5, 6, 7, 8], 30);
        assert_eq!(dirt_in_force(dirt_rates::LEVEL_CUSTOM, &custom), ([1, 2, 3, 4, 5, 6, 7, 8], 30));
        assert_eq!(dirt_in_force(dirt_rates::LEVEL_LIGHT, &custom), dirt_rates::preset(dirt_rates::LEVEL_LIGHT).unwrap());
        assert_eq!(dirt_in_force(dirt_rates::LEVEL_OFF, &custom).1, 90);
        // Out of range from the file: held to the sliders' ends; a value that isn't a number: the default.
        let read: Settings = serde_json::from_str(
            r#"{"dirtIntensity": 5, "dirtCustom": {"asphaltDry": 120, "mud": -128, "wash": "fast", "mudAfterMin": 9999}}"#,
        )
        .unwrap();
        let steps = read.dirt_custom.sanitized();
        assert_eq!((steps.asphalt_dry, steps.mud, steps.wash, steps.mud_after_min), (18, -10, 0, 600));
        // Older files have none: Realistic's.
        let old: Settings = serde_json::from_str(r#"{"dirtIntensity": 2}"#).unwrap();
        assert_eq!(old.dirt_custom, DirtCustom::default());
    }
}

#[cfg(test)]
mod people_off_tests {
    use super::*;

    #[test]
    fn the_stout_man_is_off_for_now() {
        assert_eq!(CharacterPerson::new(3.0).get(), 3);
        assert_eq!(CharacterPerson::new(4.0), CharacterPerson::default());
        assert_eq!(CursorSize::from_word("larger").map(CursorSize::factor), Some(1.7));
    }

    #[test]
    fn an_outfit_saved_as_on_and_off_still_reads() {
        let old = r#"{"hair":1,"hat":2,"beard":3,"glasses":false,"shirt":true,"trousers":true,"shoes":false,"watch":true}"#;
        let outfit: CharacterOutfit = serde_json::from_str(old).unwrap();
        let expected = CharacterOutfit { hair: 1, hat: 2, beard: 3, glasses: 0, shoes: 0, watch: 1, ..Default::default() };
        assert_eq!(outfit, expected);
        // Under the long sleeve the watch isn't seen, and the hat takes the hair's place.
        assert_eq!((outfit.worn().watch, outfit.worn().head), (0, 4));
        let caramel = CharacterOutfit { shoes: 3, shirt: 9, watch: 2, ..Default::default() }.worn();
        assert_eq!((caramel.shoes, caramel.shoes_color, caramel.shirt, caramel.watch), (2, 1, 0, 2));
        // The hood up takes the hat's place; the hoodie hides the watch and the chain, and goes with trousers.
        let hooded = CharacterOutfit { shirt: 5, hat: 2, hair: 1, trousers: 0, chain: 1, watch: 1, hoodie_color: 3, ..Default::default() };
        let hooded = hooded.worn();
        assert_eq!((hooded.head, hooded.trousers, hooded.chain, hooded.watch, hooded.shirt_color), (1, 1, 0, 0, 3));
    }
}
