//! The cargo's papers and coupling by hand (owner 2026-11-11): on a job with the player's own truck, a clerk stands
//! by the trailer, and the player gets out, walks up to them and signs the cargo's nota fiscal (the app shows it:
//! `westplay_shared::PHONE_PAPER`) before the trailer can be coupled (or, with the player's own trailer, the cargo
//! loaded); at the other end, the recipient signs before the cargo can be delivered. The trailer itself is coupled
//! on foot, at the truck's fifth wheel.
//!
//! What it stands on, all of it the game's own, none of it new in its code: the SDK's telemetry (the job, the
//! trailer's place, whether it's coupled, the route left), the keys the plugin keeps from the game (the player's
//! `attach` and `activate` keys, read from their `controls.sii`: the game's own "press T to couple" then does
//! nothing, and a notice says why), the game's `attach` given through the plugin's input device (`commands`), its
//! notices (`notice`) and its people (`person`). The game's own advice to press the key can't be taken away.
//!
//! Only on a job with the player's own truck: one that starts with a loaded trailer already coupled (a quick job)
//! has no papers. What's been signed is kept by the job (`Papers`, a small file), so a game loaded mid-job doesn't
//! ask again.

use std::ffi::CStr;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{LazyLock, RwLock};
use std::time::{Duration, Instant, SystemTime};

use westplay_shared::{
    JobInfo, NOTE_DELIVERY, NOTE_LEFT, NOTE_LEGS_DOWN, NOTE_LEGS_UP, NOTE_LOCK_PULL, NOTE_LOCK_PUSH, NOTE_PICKUP, NOTE_TURNED,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    MAPVK_VK_TO_VSC, MAPVK_VSC_TO_VK, MapVirtualKeyW, VIRTUAL_KEY, VK_CONTROL, VK_LCONTROL, VK_LMENU, VK_LSHIFT,
    VK_MENU, VK_RCONTROL, VK_RMENU, VK_RSHIFT, VK_SHIFT,
};

use super::{Placement, State, heading_of, notice, person, really_down, turn_toward};
use crate::hints::Action;
use crate::log;
use crate::telemetry::{Trailer, Truck};

/// How long a job is watched before it's said whose it is (frames): the trailer's coupling comes a moment after
/// the job does.
const JUDGED_AFTER: u32 = 150;
/// The end of the route: the shipper's or the recipient's yard (metres left on the game's GPS, more than none).
const NEAR: f32 = 300.0;
/// The truck standing (m/s).
const STANDING: f32 = 0.5;
/// How far the truck sees the clerk by a trailer still to couple (metres).
const CLERK_SEEN: f64 = 150.0;
/// How far the truck goes from where the game loaded it for the player to be told the nota fiscal stayed (metres).
const LEFT_AFTER: f64 = 40.0;
/// How near the player stands to the clerk to sign, and to the fifth wheel to couple (metres along the ground).
const CLERK_REACH: f64 = 2.6;
/// Beside the fifth wheel, where the trailer is coupled and uncoupled by hand (owner 2026-11-11, with pictures:
/// "only by the axle, where it couples, between the truck's wheels; not where the tank is"): either side of the
/// truck, from its side out to an arm's reach (a truck is 1.25 m to its side), from this far in front of the fifth
/// wheel to this far behind it. The tank is in front of it (`refuel`, up to `BEFORE_HOOK`): the two never meet.
/// (Where the truck's fifth wheel isn't told, it's this far behind the driver's head.)
pub(super) const SIDE_OUT: std::ops::RangeInclusive<f64> = 0.8..=2.1;
pub(super) const BEFORE_HOOK: f64 = 0.6;
const PAST_HOOK: f64 = 1.0;
pub(super) const HOOK_FROM_HEAD: f64 = 4.3;

/// How far behind the driver's head the truck's fifth wheel is (metres, in the truck's own space).
pub(super) fn hook_back(truck: &Truck) -> f64 {
    crate::telemetry::truck_hook().map_or(f64::from(truck.head[2]) + HOOK_FROM_HEAD, |hook| f64::from(hook[2]))
}

/// Whether the player (a place in the world) stands beside the truck's fifth wheel, either side.
pub(super) fn by_fifth_wheel(player: [f64; 3], truck: &Truck) -> bool {
    let hook = hook_back(truck);
    let [side, back] = in_vehicle(truck.position, truck.heading, player);
    SIDE_OUT.contains(&side.abs()) && (hook - BEFORE_HOOK..=hook + PAST_HOOK).contains(&back)
}
/// How far the trailer's pin may be from the fifth wheel for the game to couple them (metres).
const COUPLING_REACH: f64 = 1.3;
/// Whether a notice of the game's says it can load the trailer where it stands, with its key (its words as its keys:
/// `@@…load…@@` and Enter); not its advice to couple, to uncouple, nor its "go and load" at the job's start.
fn load_prompt(text: &str) -> bool {
    let lower = text.to_lowercase();
    lower.contains("@@")
        && lower.contains("enter")
        && lower.contains("load")
        && !["unload", "attach_load", "waiting", "job_offer"].iter().any(|not| lower.contains(not))
}

/// Whether a notice of the game's says it can unload the trailer where it stands, with its key: `@@…unload…@@` and
/// Enter; not its advice to uncouple (`@@unload_load@@`, T) nor its "unload at the marked place".
fn unload_prompt(text: &str) -> bool {
    let lower = text.to_lowercase();
    lower.contains("@@")
        && lower.contains("enter")
        && lower.contains("unload")
        && !["unload_load", "cargo_unloading"].iter().any(|not| lower.contains(not))
}

/// Whether a notice of the game's is its dynamic loading or unloading going on (the game's 1.57: "Progresso do
/// carregamento: 41 %, to skip it press Enter", already in the player's language, owner's log 2026-12-25): a
/// percentage in its own font, then the key's line. Not a tank being filled.
fn cargo_progress(text: &str) -> bool {
    let lower = text.to_lowercase();
    lower.contains("%</font>")
        && lower.contains("<br offset=")
        && !["fuel", "abastec", "combust", "repost"].iter().any(|not| lower.contains(not))
}

/// The advice to unload the player's own trailer, in the game's language (two letters): the signature unloads it.
fn unload_cargo_words(language: &str) -> &'static CStr {
    match language {
        "pt" => c"Entregue a nota fiscal ao conferente: a carga é descarregada em seguida",
        "es" => c"Entrega la factura al encargado: la carga se descarga enseguida",
        _ => c"Hand the papers to the clerk: the cargo is unloaded right after",
    }
}

/// How long the game's activate is held to load the trailer once the papers are collected.
const LOAD_HELD: Duration = Duration::from_millis(400);
/// After coupling or uncoupling by hand, how long E at the fifth wheel does nothing.
const AFTER_BY_HAND: Duration = Duration::from_secs(4);
/// After coupling a trailer, how long to wait for the game's GPS to recalculate the route to the delivery (it points
/// to the uncoupled trailer a few metres away for a frame right after coupling).
const ROUTE_SETTLE: Duration = Duration::from_secs(1);
/// How far over the truck's own point the ground is (metres, as bits), learnt (`frame`): none, as the owner's log
/// measured it (2026-11-11: the player's ground and the truck's point both 91.01). A clerk put there from the cab
/// sank where the yard rose by the trailer, and floated with 0.7 m added: the ground right by them is the player's,
/// as they come up to the clerk.
static TRUCK_GROUND: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
/// How near the player comes to the clerk for the ground under their feet to be the clerk's (metres), and how far
/// they go for it to be measured again as they come back.
/// From this near, then each time they've come closer by a part (`GROUND_CLOSER`): from afar a little off,
/// right by them exact, never followed step by step (owner 2026-11-11: "you have to come very close for the feet
/// to be fixed: make it farther").
const GROUND_NEAR: f64 = 15.0;
const GROUND_CLOSER: f64 = 0.6;
const GROUND_AGAIN: f64 = 25.0;

/// The ground under the truck, as learnt.
pub(super) fn truck_ground(truck: &Truck) -> f64 {
    truck.position[1] + f64::from_bits(TRUCK_GROUND.load(Ordering::Acquire))
}

/// The advice to load the player's own trailer, in the game's language (two letters): the papers load it.
fn load_words(language: &str) -> &'static CStr {
    match language {
        "pt" => c"Colete a nota fiscal com o conferente: a carga \u{e9} carregada em seguida",
        "es" => c"Recoge la factura con el encargado: la carga se carga enseguida",
        _ => c"Collect the papers from the clerk: the cargo is loaded right after",
    }
}

/// The advice to uncouple at a delivery, in the game's language (two letters).
fn unload_words(language: &str) -> &'static CStr {
    match language {
        "pt" => c"Desengate a carreta a pé, na quinta roda: tecla E",
        "es" => c"Desengancha el remolque a pie, en la quinta rueda: tecla E",
        _ => c"Uncouple the trailer on foot, at the fifth wheel: key E",
    }
}

/// The advice to couple, in the game's language (two letters).
fn attach_words(language: &str) -> &'static CStr {
    match language {
        "pt" => c"Engate a carreta a pé, na quinta roda: tecla E",
        "es" => c"Engancha el remolque a pie, en la quinta rueda: tecla E",
        _ => c"Couple the trailer on foot, at the fifth wheel: key E",
    }
}
/// How far the trailer's pin may be from the fifth wheel for coupling to be offered at all (metres): a trailer
/// backed up to it, a bit off ("not aligned" then), but not one left at a company far away (owner 2026-11-11).
const TRAILER_NEAR: f64 = 8.0;
/// Coupling by hand: how long the player is down at the fifth wheel before the trailer is coupled, how long the
/// game's `attach` is held, and how long after it's seen whether it took.
/// (As long as the person's `work` takes to get up from its work: frame 80, `person::WORK_UP`.)
const COUPLING_TIME: Duration = Duration::from_millis(2640);
/// How long a step by hand waits in the app (the lock, the legs) before the person gets up, nothing done.
const LEVER_FOR: Duration = Duration::from_secs(90);
/// The trailer's legs (owner 2026-11-19: "cranked down and up as in real life"): reached at its side, this far
/// behind its pin (metres, along it) and out from its side as the fifth wheel is (`SIDE_OUT`).
const LEGS_BEHIND_PIN: std::ops::RangeInclusive<f64> = 1.2..=5.0;
const ATTACH_HELD: Duration = Duration::from_millis(350);
const COUPLED_WITHIN: Duration = Duration::from_millis(1800);
/// Uncoupling takes the game longer to tell (owner's log 2026-11-11: still coupled 4 s after, uncoupled by 5).
const UNCOUPLED_WITHIN: Duration = Duration::from_secs(9);
/// The clerk going away: at a walk (m/s), for this long.
pub(super) const CLERK_PACE: f64 = 1.4;
pub(super) const CLERK_LEAVES_FOR: Duration = Duration::from_secs(9);
/// The same notice again no sooner than this.
const NOTICE_AGAIN: Duration = Duration::from_millis(2500);
/// The key that signs and couples, on foot: E (the game's engine key, kept from it while walking).
const USE_KEY: (u16, u32) = (b'E' as u16, 0x12);

/// What a job's papers are at: whose job it is (`applies`: the player's own truck), and what's been signed. By the
/// job (`key`), kept in a file.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Papers {
    key: String,
    /// Frames the job has been seen, until it's judged.
    seen: u32,
    judged: bool,
    applies: bool,
    /// The nota fiscal collected (or the trailer coupled and loaded without it: nothing more to ask).
    picked: bool,
    /// The recipient's signature collected.
    signed: bool,
    /// The game loads the trailer by itself, little by little (`cargo_progress`), the nota fiscal not collected yet:
    /// it's still asked for once loaded (owner 2026-12-25). Not kept in the file: a game loaded again doesn't ask.
    dynamic: bool,
}

/// What the game says now.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Facts {
    /// The job (`Papers::key`), `None` without one.
    job: Option<String>,
    cargo_loaded: bool,
    connected: bool,
    /// At the end of the route (`NEAR`): the shipper's or the recipient's yard.
    at_end: bool,
}

/// The paper the player needs now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Need {
    None,
    /// The nota fiscal, before the trailer is coupled.
    Pickup,
    /// The nota fiscal, before the player's own trailer is loaded.
    Load,
    /// The nota fiscal, the trailer already loaded by the game itself (`Papers::dynamic`): before leaving.
    Loaded,
    /// The recipient's signature, before the cargo is delivered.
    Delivery,
}

/// The game's workers the clerk may be: the mod's movers of them (`westplay_setup::clerk::CLERKS`), the worker in
/// a vest, the security guard, the service man.
const CLERKS: [&str; 3] = ["wp_clk1", "wp_clk2", "wp_clk3"];

/// The clerk of a job (`key`), the same each time; at its delivery, another.
fn clerk_of(key: &str, delivery: bool) -> &'static str {
    let hash = key.bytes().fold(2_166_136_261_u32, |hash, byte| (hash ^ u32::from(byte)).wrapping_mul(16_777_619));
    CLERKS[(hash as usize + usize::from(delivery)) % CLERKS.len()]
}

/// A job by what the SDK says of it: the same job is the same key in a game loaded again.
fn job_key(job: &JobInfo) -> String {
    format!(
        "{}|{}|{}|{}|{}|{}",
        job.cargo.as_str(),
        job.source_company.as_str(),
        job.source_city.as_str(),
        job.destination_company.as_str(),
        job.destination_city.as_str(),
        job.delivery_time
    )
}

impl Papers {
    /// Takes what the game says now; whether anything to keep changed.
    fn update(&mut self, facts: &Facts) -> bool {
        let before = self.clone();
        match &facts.job {
            None => *self = Self::default(),
            Some(key) => {
                if *key != self.key {
                    *self = Self { key: key.clone(), ..Self::default() };
                }
                self.seen = self.seen.saturating_add(1);
                if !self.judged && self.seen >= JUDGED_AFTER {
                    self.judged = true;
                    // A loaded trailer already coupled as the job starts: a quick job, the company's truck.
                    self.applies = !(facts.connected && facts.cargo_loaded);
                    (self.picked, self.signed) = (!self.applies, !self.applies);
                }
                // Coupled and loaded all the same (another device's key): nothing more to ask of the pick-up.
                if self.judged && !self.picked && !self.dynamic && facts.connected && facts.cargo_loaded {
                    self.picked = true;
                }
            }
        }
        (&before.key, before.judged, before.applies, before.picked, before.signed)
            != (&self.key, self.judged, self.applies, self.picked, self.signed)
    }

    fn need(&self, facts: &Facts) -> Need {
        if !self.judged || !self.applies || facts.job.is_none() {
            Need::None
        } else if !self.picked {
            match (facts.connected, facts.cargo_loaded) {
                (true, true) => Need::Loaded,
                (true, false) => Need::Load,
                (false, _) => Need::Pickup,
            }
        } else if !self.signed && facts.connected && facts.cargo_loaded {
            Need::Delivery
        } else {
            Need::None
        }
    }

    /// As the file keeps it: the job, then what's known of it.
    fn to_text(&self) -> String {
        format!("{}\n{} {} {}\n", self.key, u8::from(self.applies), u8::from(self.picked), u8::from(self.signed))
    }

    /// From the file: a job already judged.
    fn from_text(text: &str) -> Option<Self> {
        let mut lines = text.lines();
        let key = lines.next().filter(|key| !key.is_empty())?.to_owned();
        let mut flags = lines.next()?.split_whitespace().map(|flag| flag == "1");
        let (applies, picked, signed) = (flags.next()?, flags.next()?, flags.next()?);
        Some(Self { key, seen: JUDGED_AFTER, judged: true, applies, picked, signed, dynamic: false })
    }
}

/// A place in a vehicle's own space (metres: x to its right, z backwards) in the world, along the ground.
pub(super) fn from_vehicle(position: [f64; 3], heading: f32, [lx, lz]: [f64; 2]) -> [f64; 3] {
    let turn = f64::from(heading) * std::f64::consts::TAU;
    let [x, y, z] = position;
    [x + lx * turn.cos() + lz * turn.sin(), y, z - lx * turn.sin() + lz * turn.cos()]
}

/// A place in the world in a vehicle's own space (x to its right, z backwards).
pub(super) fn in_vehicle(position: [f64; 3], heading: f32, world: [f64; 3]) -> [f64; 2] {
    let turn = f64::from(heading) * std::f64::consts::TAU;
    let (dx, dz) = (world[0] - position[0], world[2] - position[2]);
    [dx * turn.cos() - dz * turn.sin(), dx * turn.sin() + dz * turn.cos()]
}

pub(super) fn apart(a: [f64; 3], b: [f64; 3]) -> f64 {
    (a[0] - b[0]).hypot(a[2] - b[2])
}

/// The clerk in front of the truck (owner 2026-11-12, with pictures: beside the trailer they stood in a wall, in a
/// narrow way between a building and a tanker; "in front of the truck there's almost never anything"): this far
/// ahead of the driver's head (metres; past a cab-over's bumper, ~1.5 m ahead of it, and a bonneted truck's,
/// ~2.5 m), this far to the driver's side of its middle; the next spots farther out.
pub(super) const FRONT_AHEAD: f64 = 3.8;
pub(super) const FRONT_SIDE: f64 = 1.0;
/// The truck is at its trailer (coupled, or backed up to it) with its fifth wheel this near the trailer's pin.
const AT_TRAILER: f64 = 8.0;

/// Where the clerk stands, and where they walk off to once done.
struct Spot {
    at: [f64; 3],
    off_to: [f64; 3],
}

/// Where the clerk stands. Beside the trailer the game's own things (a wall, a building, other trailers) were in
/// the way, and the plugin can't see them: the game's physics ray, the one way to, closed the game twice
/// (`docs/personagem/TESTES.md` §9, removed by the owner 2026-11-05). So where they almost never are: the open way
/// the truck came in by. With the truck at the trailer (coupled or backed up to it), in front of the truck on the
/// driver's side; with the trailer standing alone, in front of its nose, out to the side of where the truck backs
/// in. Never in the truck nor on the player: then the other side, then farther out. Done, they walk off ahead and
/// outwards, along that open way.
fn clerk_spot(trailer: &Trailer, truck: &Truck, player: Option<[f64; 3]>) -> Spot {
    let pin = trailer.hook.map_or(0.0, |hook| f64::from(hook[2]));
    let fifth_wheel = from_vehicle(truck.position, truck.heading, [0.0, hook_back(truck)]);
    let at_trailer = trailer.connected
        || apart(fifth_wheel, from_vehicle(trailer.position, trailer.heading, [0.0, pin])) < AT_TRAILER;
    let [head_x, _, head_z] = truck.head.map(f64::from);
    let driver = if head_x > 0.0 { 1.0 } else { -1.0 };
    // In the vehicle's own space (x to its right, z backwards): the spots, nearest first.
    let (position, heading, spots) = if at_trailer {
        let ahead = head_z - FRONT_AHEAD;
        let spots = [
            [driver * FRONT_SIDE, ahead],
            [-driver * FRONT_SIDE, ahead],
            [driver * 2.6, ahead - 1.5],
            [-driver * 2.6, ahead - 1.5],
        ];
        (truck.position, truck.heading, spots)
    } else {
        let spots = [
            [driver * 3.0, pin - 4.0],
            [-driver * 3.0, pin - 4.0],
            [driver * 3.0, pin - 6.5],
            [-driver * 3.0, pin - 6.5],
        ];
        (trailer.position, trailer.heading, spots)
    };
    let free = |at: [f64; 3]| {
        let [x, z] = in_vehicle(truck.position, truck.heading, at);
        let in_truck = x.abs() < 2.4 && (head_z - 3.0..10.0).contains(&z);
        !in_truck && player.is_none_or(|player| apart(player, at) > 1.2)
    };
    let spot = spots.into_iter().find(|&spot| free(from_vehicle(position, heading, spot))).unwrap_or(spots[0]);
    let at = from_vehicle(position, heading, spot);
    let side = if spot[0] < 0.0 { -1.0 } else { 1.0 };
    Spot { at, off_to: from_vehicle(at, heading, [side * 5.0, -10.0]) }
}

/// A keyboard key bound in `controls.sii`, as both a Windows virtual key and a DirectInput scan code
/// (extended keys carry the `0x80` bit, e.g. `0x9c` for numpad Enter, `0xd2` for Insert).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct KeySpec {
    pub(super) vk: u32,
    pub(super) scancode: u32,
}

/// A joystick/wheel/gamepad device entry parsed from `device joy[2-6] \`...\`` in `controls.sii`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct JoyDeviceTarget {
    guid_instance: Option<String>,
    guid_product: Option<String>,
    xinput_index: Option<u32>,
}

/// Buttons and POV directions bound on one joystick slot (`joy` = 0 .. `joy6` = 5).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct JoyBind {
    slot: u8,
    /// Bit `b` set for DirectInput button index `b` (`0..64`, corresponding to `b1..b64` in `controls.sii`).
    buttons_lo: u64,
    /// Bit `b - 64` set for DirectInput button index `b` (`64..128`, corresponding to `b65..b128`).
    buttons_hi: u64,
    /// Per-POV (`pov1`..`pov4`) 4-bit direction mask: bit 0 = Up, 1 = Right, 2 = Down, 3 = Left.
    povs: [u8; 4],
}

impl JoyBind {
    fn is_empty(&self) -> bool {
        self.buttons_lo == 0 && self.buttons_hi == 0 && self.povs.iter().all(|&p| p == 0)
    }
}

/// The keys and buttons of the player's that the game couples (`attach`) and confirms (`activate`) with: from
/// their profile's `controls.sii` (the one last played), T and Enter if it can't be read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Keys {
    attach: Vec<KeySpec>,
    attach_mouse: u8,
    attach_joy: Vec<JoyBind>,
    joy_devices: [JoyDeviceTarget; 6],
    activate_specs: Vec<KeySpec>,
    pub(super) activate: Vec<u32>,
}

/// Parses `device joy \`...\`` through `device joy6 \`...\`` in `controls.sii`.
fn parse_joy_devices(controls: &str) -> [JoyDeviceTarget; 6] {
    let mut out: [JoyDeviceTarget; 6] = Default::default();
    let names = ["joy", "joy2", "joy3", "joy4", "joy5", "joy6"];
    for (slot, name) in names.iter().enumerate() {
        let prefix = format!("device {name} `");
        let Some(body) = controls
            .lines()
            .find_map(|line| line.split_once(prefix.as_str()).map(|(_, rest)| rest))
            .and_then(|rest| rest.split('`').next())
        else {
            continue;
        };
        let body = body.trim();
        if body.is_empty() {
            continue;
        }
        if let Some(rest) = body.strip_prefix("di8.") {
            let trimmed = rest.trim_matches('\'');
            let mut parts = trimmed.split('|');
            if let Some(inst) = parts.next() {
                let norm = inst.trim().trim_matches(|c| c == '{' || c == '}').to_ascii_lowercase();
                if !norm.is_empty() {
                    out[slot].guid_instance = Some(norm);
                }
            }
            if let Some(prod) = parts.next() {
                let norm = prod.trim().trim_matches(|c| c == '{' || c == '}').to_ascii_lowercase();
                if !norm.is_empty() {
                    out[slot].guid_product = Some(norm);
                }
            }
        } else if let Some(rest) = body.strip_prefix("xinput.xinput_gamepad_") {
            if let Ok(n) = rest.trim().parse::<u32>()
                && (1..=4).contains(&n)
            {
                out[slot].xinput_index = Some(n - 1);
            }
        }
    }
    out
}

/// Extracts the expression inside `mix <name> \`...\`` from `controls.sii`.
fn mix_expr<'a>(controls: &'a str, name: &str) -> Option<&'a str> {
    let start = format!("mix {name} `");
    controls
        .lines()
        .find_map(|line| line.split_once(start.as_str()).map(|(_, rest)| rest))
        .and_then(|rest| rest.split('`').next())
}

/// The keyboard keys of a control (`mix <name> \`keyboard.t?0 | joy.b1?0\``) in a `controls.sii`.
fn key_specs_of(mix: &str) -> Vec<KeySpec> {
    let mut keys: Vec<KeySpec> = mix
        .split("keyboard.")
        .skip(1)
        .filter_map(|rest| {
            let key: String = rest.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
            key_spec_of(&key)
        })
        .collect();
    let mut unique = Vec::with_capacity(keys.len());
    for spec in keys.drain(..) {
        if !unique.contains(&spec) {
            unique.push(spec);
        }
    }
    unique
}

/// Mouse buttons (`mouse.button_left`, `mouse.button_right`, `mouse.button_middle`, `mouse.button_4..8`) as a bitmask.
fn mouse_mask_of(mix: &str) -> u8 {
    let mut mask = 0u8;
    for rest in mix.split("mouse.").skip(1) {
        let tok: String = rest.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
        let bit = match tok.as_str() {
            "button_left" | "left" => Some(0u8),
            "button_right" | "right" => Some(1),
            "button_middle" | "middle" => Some(2),
            "button_4" | "button4" => Some(3),
            "button_5" | "button5" => Some(4),
            "button_6" | "button6" => Some(5),
            "button_7" | "button7" => Some(6),
            "button_8" | "button8" => Some(7),
            _ => None,
        };
        if let Some(b) = bit {
            mask |= 1u8 << b;
        }
    }
    mask
}

/// Joystick/wheel/gamepad buttons (`joy.b25`, `joy2.b1`, `long_press(joy.pov1_left?0)`, etc.) in a `mix` expression.
fn joy_binds_of(mix: &str) -> Vec<JoyBind> {
    let mut slots: [JoyBind; 6] = std::array::from_fn(|i| JoyBind { slot: i as u8, ..Default::default() });
    let bytes = mix.as_bytes();
    let mut i = 0usize;
    while i + 4 < bytes.len() {
        let prev_ok = i == 0 || !(bytes[i - 1].is_ascii_alphanumeric() || bytes[i - 1] == b'_');
        if prev_ok && bytes[i..].starts_with(b"joy") {
            let (slot, after_dot) = if bytes.get(i + 3) == Some(&b'.') {
                (Some(0usize), i + 4)
            } else if let Some(&d) = bytes.get(i + 3)
                && (b'2'..=b'6').contains(&d)
                && bytes.get(i + 4) == Some(&b'.')
            {
                (Some((d - b'1') as usize), i + 5)
            } else {
                (None, i + 1)
            };
            if let Some(slot) = slot {
                let tail = &mix[after_dot..];
                let tok: &str = tail
                    .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                    .next()
                    .unwrap_or_default();
                if let Some(num) = tok.strip_prefix('b')
                    && let Ok(n) = num.parse::<u32>()
                    && (1..=128).contains(&n)
                {
                    let idx = n - 1;
                    if idx < 64 {
                        slots[slot].buttons_lo |= 1u64 << idx;
                    } else {
                        slots[slot].buttons_hi |= 1u64 << (idx - 64);
                    }
                } else if let Some(rest) = tok.strip_prefix("pov")
                    && let Some((p_str, dir_str)) = rest.split_once('_')
                    && let Ok(p) = p_str.parse::<usize>()
                    && (1..=4).contains(&p)
                {
                    let dir_bit = match dir_str {
                        "up" => Some(1u8 << 0),
                        "right" => Some(1u8 << 1),
                        "down" => Some(1u8 << 2),
                        "left" => Some(1u8 << 3),
                        _ => None,
                    };
                    if let Some(bit) = dir_bit {
                        slots[slot].povs[p - 1] |= bit;
                    }
                }
                i = after_dot + tok.len();
                continue;
            }
        }
        i += 1;
    }
    slots.into_iter().filter(|b| !b.is_empty()).collect()
}

#[cfg(test)]
fn keys_of(controls: &str, name: &str) -> Vec<u32> {
    mix_expr(controls, name).map(|m| key_specs_of(m).into_iter().map(|k| k.vk).collect()).unwrap_or_default()
}

/// Resolves a layout-dependent punctuation key's virtual key from its DirectInput scan code, falling back to `us_vk`.
fn layout_vk(scancode: u32, us_vk: u32) -> u32 {
    // SAFETY: a plain query, no pointers.
    match unsafe { MapVirtualKeyW(scancode & 0x7f, MAPVK_VSC_TO_VK) } {
        0 => us_vk,
        vk => vk,
    }
}

/// A key as ETS2/ATS names it in `controls.sii`, as `(Windows virtual key, DirectInput scan code)`.
fn key_spec_of(name: &str) -> Option<KeySpec> {
    // (The game writes the row of numbers as `key1`.)
    let name = name.strip_prefix("key").filter(|digit| digit.len() == 1).unwrap_or(name);
    let (vk, sc) = match name {
        // Letters (US QWERTY DIK scan codes; VK is ASCII uppercase).
        "a" => (u32::from(b'A'), 0x1e),
        "b" => (u32::from(b'B'), 0x30),
        "c" => (u32::from(b'C'), 0x2e),
        "d" => (u32::from(b'D'), 0x20),
        "e" => (u32::from(b'E'), 0x12),
        "f" => (u32::from(b'F'), 0x21),
        "g" => (u32::from(b'G'), 0x22),
        "h" => (u32::from(b'H'), 0x23),
        "i" => (u32::from(b'I'), 0x17),
        "j" => (u32::from(b'J'), 0x24),
        "k" => (u32::from(b'K'), 0x25),
        "l" => (u32::from(b'L'), 0x26),
        "m" => (u32::from(b'M'), 0x32),
        "n" => (u32::from(b'N'), 0x31),
        "o" => (u32::from(b'O'), 0x18),
        "p" => (u32::from(b'P'), 0x19),
        "q" => (u32::from(b'Q'), 0x10),
        "r" => (u32::from(b'R'), 0x13),
        "s" => (u32::from(b'S'), 0x1f),
        "t" => (u32::from(b'T'), 0x14),
        "u" => (u32::from(b'U'), 0x16),
        "v" => (u32::from(b'V'), 0x2f),
        "w" => (u32::from(b'W'), 0x11),
        "x" => (u32::from(b'X'), 0x2d),
        "y" => (u32::from(b'Y'), 0x15),
        "z" => (u32::from(b'Z'), 0x2c),
        // Top-row digits
        "1" => (u32::from(b'1'), 0x02),
        "2" => (u32::from(b'2'), 0x03),
        "3" => (u32::from(b'3'), 0x04),
        "4" => (u32::from(b'4'), 0x05),
        "5" => (u32::from(b'5'), 0x06),
        "6" => (u32::from(b'6'), 0x07),
        "7" => (u32::from(b'7'), 0x08),
        "8" => (u32::from(b'8'), 0x09),
        "9" => (u32::from(b'9'), 0x0a),
        "0" => (u32::from(b'0'), 0x0b),
        // Main control / whitespace
        "enter" | "return" => (0x0d, 0x1c),
        "space" => (0x20, 0x39),
        "tab" => (0x09, 0x0f),
        "back" | "backspace" => (0x08, 0x0e),
        "esc" | "escape" => (0x1b, 0x01),
        "capslock" | "caps" => (0x14, 0x3a),
        // Modifiers
        "lshift" => (0xa0, 0x2a),
        "rshift" => (0xa1, 0x36),
        "lctrl" => (0xa2, 0x1d),
        "rctrl" => (0xa3, 0x9d),
        "lalt" => (0xa4, 0x38),
        "ralt" => (0xa5, 0xb8),
        // Navigation & arrows (extended DIK scan codes carry 0x80)
        "ins" | "insert" => (0x2d, 0xd2),
        "del" | "delete" => (0x2e, 0xd3),
        "home" => (0x24, 0xc7),
        "end" => (0x23, 0xcf),
        "pgup" | "prior" => (0x21, 0xc9),
        "pgdn" | "pgdown" | "next" => (0x22, 0xd1),
        "uarrow" | "up" => (0x26, 0xc8),
        "darrow" | "down" => (0x28, 0xd0),
        "larrow" | "left" => (0x25, 0xcb),
        "rarrow" | "right" => (0x27, 0xcd),
        // Numpad
        "num0" => (0x60, 0x52),
        "num1" => (0x61, 0x4f),
        "num2" => (0x62, 0x50),
        "num3" => (0x63, 0x51),
        "num4" => (0x64, 0x4b),
        "num5" => (0x65, 0x4c),
        "num6" => (0x66, 0x4d),
        "num7" => (0x67, 0x47),
        "num8" => (0x68, 0x48),
        "num9" => (0x69, 0x49),
        "numenter" => (0x0d, 0x9c),
        "numplus" => (0x6b, 0x4e),
        "numminus" => (0x6d, 0x4a),
        "nummultiply" => (0x6a, 0x37),
        "numdivide" => (0x6f, 0xb5),
        "numperiod" | "numdel" | "numdecimal" => (0x6e, 0x53),
        "numlock" => (0x90, 0xc5),
        // Punctuation (resolve layout VK from scan code for ABNT2 / non-US keyboards)
        "minus" => (layout_vk(0x0c, 0xbd), 0x0c),
        "equals" => (layout_vk(0x0d, 0xbb), 0x0d),
        "lbracket" => (layout_vk(0x1a, 0xdb), 0x1a),
        "rbracket" => (layout_vk(0x1b, 0xdd), 0x1b),
        "semicolon" => (layout_vk(0x27, 0xba), 0x27),
        "apostrophe" => (layout_vk(0x28, 0xde), 0x28),
        "grave" => (layout_vk(0x29, 0xc0), 0x29),
        "backslash" => (layout_vk(0x2b, 0xdc), 0x2b),
        "comma" => (layout_vk(0x33, 0xbc), 0x33),
        "period" => (layout_vk(0x34, 0xbe), 0x34),
        "slash" => (layout_vk(0x35, 0xbf), 0x35),
        "scrolllock" => (0x91, 0x46),
        "pause" => (0x13, 0xc5),
        "printscreen" | "sysrq" => (0x2c, 0xb7),
        // Function keys F1..F24
        "f1" => (0x70, 0x3b),
        "f2" => (0x71, 0x3c),
        "f3" => (0x72, 0x3d),
        "f4" => (0x73, 0x3e),
        "f5" => (0x74, 0x3f),
        "f6" => (0x75, 0x40),
        "f7" => (0x76, 0x41),
        "f8" => (0x77, 0x42),
        "f9" => (0x78, 0x43),
        "f10" => (0x79, 0x44),
        "f11" => (0x7a, 0x57),
        "f12" => (0x7b, 0x58),
        _ if name.starts_with('f') => {
            let number: u32 = name[1..].parse().ok().filter(|n| (13..=24).contains(n))?;
            (0x70 + number - 1, 0)
        }
        _ => return None,
    };
    Some(KeySpec { vk, scancode: sc })
}

/// Locates the most recently modified `controls.sii` across `profiles` and `steam_profiles`.
fn latest_controls_file() -> Option<(PathBuf, SystemTime)> {
    crate::log::game_documents().and_then(|documents| {
        ["profiles", "steam_profiles"]
            .iter()
            .filter_map(|folder| std::fs::read_dir(documents.join(folder)).ok())
            .flatten()
            .filter_map(|profile| {
                let file = profile.ok()?.path().join("controls.sii");
                Some((file.clone(), std::fs::metadata(&file).ok()?.modified().ok()?))
            })
            .max_by_key(|(_, modified)| *modified)
    })
}

/// The key (or the mouse's middle and side buttons) a control of the game's is on, once its file changed since `seen`.
pub(super) fn changed_key(control: &str, seen: &mut Option<(PathBuf, SystemTime)>) -> Option<Option<u32>> {
    let latest = latest_controls_file();
    if latest == *seen {
        return None;
    }
    let key = latest.as_ref().and_then(|(file, _)| std::fs::read_to_string(file).ok()).and_then(|text| key_in(&text, control));
    *seen = latest;
    Some(key)
}

/// The keyboard's keys the cab's camera (`cam1`) and camera 0 (`camdbg`) are on, once the controls' file changed since
/// `seen`; none for one on no key.
pub(super) fn changed_cameras(seen: &mut Option<(PathBuf, SystemTime)>) -> Option<[Option<KeySpec>; 2]> {
    let latest = latest_controls_file();
    if latest == *seen {
        return None;
    }
    let text = latest.as_ref().and_then(|(file, _)| std::fs::read_to_string(file).ok()).unwrap_or_default();
    *seen = latest;
    Some(["cam1", "camdbg"].map(|control| plain_key(&text, control)))
}

/// The first key a control is on by itself: not one it's on with Shift, Ctrl or Alt held (`modifier(shift_only, …)`).
fn plain_key(controls: &str, control: &str) -> Option<KeySpec> {
    let mix = mix_expr(controls, control)?;
    let mut from = 0;
    while let Some(at) = mix[from..].find("keyboard.").map(|at| from + at) {
        let key = key_specs_of(&mix[at..]).into_iter().next();
        let with = mix[from..at].rfind("modifier(").is_some_and(|m| !mix[from + m..at].contains("no_modifier"));
        if !with && key.is_some_and(|key| key.scancode != 0) {
            return key;
        }
        from = at + "keyboard.".len();
    }
    None
}

#[cfg(test)]
#[test]
fn the_cabs_cameras_key_is_the_players_own() {
    let on = |mix: &str| plain_key(&format!(" config_lines[223]: \"mix cam1 `{mix}`\"\n"), "cam1").map(|key| (key.vk, key.scancode));
    assert_eq!(on("keyboard.key1?0 || long_press(joy.pov1_up?0) | semantical.cam1?0"), Some((0x31, 0x02)));
    assert_eq!(on("modifier(no_modifier, keyboard.key1?0) | semantical.cam1?0"), Some((0x31, 0x02)));
    assert_eq!(on("keyboard.f7?0 | semantical.cam1?0"), Some((0x76, 0x41)));
    assert_eq!(on("modifier(shift_only, keyboard.key1?0) | keyboard.num7?0"), Some((0x67, 0x47)));
    assert_eq!(on("joy.b3?0 | semantical.cam1?0"), None);
}

fn key_in(controls: &str, control: &str) -> Option<u32> {
    let mix = mix_expr(controls, control)?;
    let mouse = mouse_mask_of(mix);
    key_specs_of(mix)
        .first()
        .map(|key| key.vk)
        .or_else(|| [(2, 0x04), (3, 0x05), (4, 0x06)].into_iter().find(|(bit, _)| mouse & 1 << bit != 0).map(|(_, vk)| vk))
}

#[cfg(test)]
#[test]
fn the_games_talk_key_is_found() {
    let file = |mix: &str| format!(" config_lines[513]: \"mix mpptt `{mix}`\"\n");
    assert_eq!(key_in(&file("keyboard.x?0 | semantical.mpptt?0"), "mpptt"), Some(0x58));
    assert_eq!(key_in(&file("mouse.button_4?0 | semantical.mpptt?0"), "mpptt"), Some(0x05));
    assert_eq!(key_in(&file("semantical.mpptt?0"), "mpptt"), None);
}

impl Keys {
    fn from_controls(controls: Option<&str>) -> Self {
        let joy_devices = controls.map(parse_joy_devices).unwrap_or_default();
        let default_attach = KeySpec { vk: u32::from(b'T'), scancode: 0x14 };
        let default_activate = KeySpec { vk: 0x0d, scancode: 0x1c };

        let (attach, attach_mouse, attach_joy) = match controls.and_then(|c| mix_expr(c, "attach")) {
            Some(mix) => {
                let keys = key_specs_of(mix);
                let mouse = mouse_mask_of(mix);
                let joy = joy_binds_of(mix);
                if keys.is_empty() && mouse == 0 && joy.is_empty() {
                    (vec![default_attach], 0, Vec::new())
                } else {
                    (keys, mouse, joy)
                }
            }
            None => (vec![default_attach], 0, Vec::new()),
        };
        let activate_specs = match controls.and_then(|c| mix_expr(c, "activate")) {
            Some(mix) => {
                let keys = key_specs_of(mix);
                if keys.is_empty() { vec![default_activate] } else { keys }
            }
            None => vec![default_activate],
        };
        let activate = activate_specs.iter().map(|k| k.vk).collect();
        Self { attach, attach_mouse, attach_joy, joy_devices, activate_specs, activate }
    }

    pub(super) fn read() -> Self {
        Self::read_with_meta().0
    }

    fn read_with_meta() -> (Self, Option<(PathBuf, SystemTime)>) {
        let meta = latest_controls_file();
        let text = meta.as_ref().and_then(|(file, _)| std::fs::read_to_string(file).ok());
        let keys = Self::from_controls(text.as_deref());
        log!(
            "freight: the player's keys: attach {:x?} (mouse {:#x}, joy {:?}), activate {:x?}",
            keys.attach.iter().map(|k| k.vk).collect::<Vec<_>>(),
            keys.attach_mouse,
            keys.attach_joy
                .iter()
                .map(|j| format!("joy{}(lo={:#x},hi={:#x},pov={:?})", j.slot + 1, j.buttons_lo, j.buttons_hi, j.povs))
                .collect::<Vec<_>>(),
            keys.activate
        );
        (keys, meta)
    }
}

/// The keys kept from the game now (read by the keyboard hooks, any thread): up to four each of the player's
/// `attach` (`0..4`) and `activate` (`4..8`) keys (0: none), plus E while on foot.
static KEPT_VK: [AtomicU32; 8] = [const { AtomicU32::new(0) }; 8];
static KEPT_SC: [AtomicU32; 8] = [const { AtomicU32::new(0) }; 8];
static USE_KEPT: AtomicBool = AtomicBool::new(false);
/// True whenever cab `attach` is currently blocked (manual coupling ON or pickup/delivery papers pending).
static ATTACH_BLOCKED: AtomicBool = AtomicBool::new(false);
/// Bitmask of mouse buttons (0..8) currently blocked for `attach`.
static ATTACH_MOUSE_MASK: AtomicU32 = AtomicU32::new(0);
/// Fast atomic guards for DirectInput joystick and XInput gamepad `attach` blocking.
static ATTACH_JOY_BLOCKED: AtomicBool = AtomicBool::new(false);
static ATTACH_XINPUT_BLOCKED: AtomicBool = AtomicBool::new(false);
/// Set by `input.rs` / `commands.rs` while any blocked joy/xinput/mouse/phone `attach` input is held or pulsed.
static EXT_ATTACH_DOWN: AtomicBool = AtomicBool::new(false);
static EXT_ATTACH_PULSE: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Default, PartialEq, Eq)]
struct BlockedJoyState {
    targets: [JoyDeviceTarget; 6],
    binds: Vec<JoyBind>,
}

static BLOCKED_JOY: LazyLock<RwLock<BlockedJoyState>> = LazyLock::new(|| RwLock::new(BlockedJoyState::default()));

fn keep_specs(slots: std::ops::Range<usize>, keys: &[KeySpec], kept: bool) {
    for (i, slot) in slots.enumerate() {
        let (vk, sc) = if kept { keys.get(i).map_or((0, 0), |k| (k.vk, k.scancode)) } else { (0, 0) };
        KEPT_VK[slot].store(vk, Ordering::Release);
        KEPT_SC[slot].store(sc, Ordering::Release);
    }
}

fn keep_attach(keys: &Keys, kept: bool) {
    keep_specs(0..4, &keys.attach, kept);
    ATTACH_BLOCKED.store(kept, Ordering::Release);
    ATTACH_MOUSE_MASK.store(if kept { u32::from(keys.attach_mouse) } else { 0 }, Ordering::Release);
    let has_joy = kept && !keys.attach_joy.is_empty();
    let has_xinput = has_joy
        && keys.attach_joy.iter().any(|b| keys.joy_devices.get(b.slot as usize).and_then(|d| d.xinput_index).is_some());
    if has_joy {
        let needs_update = {
            let guard = BLOCKED_JOY.read().unwrap_or_else(|e| e.into_inner());
            guard.binds != keys.attach_joy || guard.targets != keys.joy_devices
        };
        if needs_update {
            let mut guard = BLOCKED_JOY.write().unwrap_or_else(|e| e.into_inner());
            guard.targets = keys.joy_devices.clone();
            guard.binds = keys.attach_joy.clone();
        }
    }
    ATTACH_JOY_BLOCKED.store(has_joy, Ordering::Release);
    ATTACH_XINPUT_BLOCKED.store(has_xinput, Ordering::Release);
}

fn keep_none() {
    keep_specs(0..8, &[], false);
    USE_KEPT.store(false, Ordering::Release);
    ATTACH_BLOCKED.store(false, Ordering::Release);
    ATTACH_MOUSE_MASK.store(0, Ordering::Release);
    ATTACH_JOY_BLOCKED.store(false, Ordering::Release);
    ATTACH_XINPUT_BLOCKED.store(false, Ordering::Release);
    EXT_ATTACH_DOWN.store(false, Ordering::Release);
    EXT_ATTACH_PULSE.store(false, Ordering::Release);
}

/// Whether `attach` is currently blocked from inside the cab (used by `commands.rs` for the phone's attach button).
pub(crate) fn blocks_attach() -> bool {
    ATTACH_BLOCKED.load(Ordering::Acquire)
}

/// Whether DirectInput mouse button `button_idx` (`0..8`) is blocked as an `attach` binding.
pub(crate) fn takes_mouse_button(button_idx: usize) -> bool {
    button_idx < 8 && (ATTACH_MOUSE_MASK.load(Ordering::Acquire) & (1u32 << button_idx)) != 0
}

/// Called by `input.rs` or `commands.rs` while a blocked non-keyboard `attach` input (wheel, gamepad, mouse, phone)
/// is held down, so `freight::frame` triggers the "Desça do caminhão..." notice on press.
pub(crate) fn note_blocked_attach_held() {
    EXT_ATTACH_DOWN.store(true, Ordering::Release);
}

/// Called by `input.rs` on a buffered press event (`GetDeviceData`) of a blocked non-keyboard `attach` input.
pub(crate) fn note_blocked_attach_pulse() {
    EXT_ATTACH_PULSE.store(true, Ordering::Release);
}

/// Returns the blocked DirectInput button bitmasks `[buttons_0..64, buttons_64..128]` and POV masks `[pov1..pov4]`
/// for a DirectInput joystick/wheel identified by its lowercase instance & product GUIDs.
pub(crate) fn joy_attach_block_for(instance_guid: &str, product_guid: &str) -> Option<([u64; 2], [u8; 4])> {
    if !ATTACH_JOY_BLOCKED.load(Ordering::Acquire) {
        return None;
    }
    let guard = BLOCKED_JOY.read().unwrap_or_else(|e| e.into_inner());
    let mut buttons = [0u64; 2];
    let mut povs = [0u8; 4];
    for bind in &guard.binds {
        let target = &guard.targets[bind.slot as usize];
        // Skip slots explicitly assigned to XInput (not DirectInput).
        if target.xinput_index.is_some() {
            continue;
        }
        let matches = match (&target.guid_instance, &target.guid_product) {
            (Some(inst), _) if inst.eq_ignore_ascii_case(instance_guid) => true,
            (_, Some(prod)) if prod.eq_ignore_ascii_case(product_guid) => true,
            (None, None) => true,
            _ => false,
        };
        if matches {
            buttons[0] |= bind.buttons_lo;
            buttons[1] |= bind.buttons_hi;
            for (dst, &src) in povs.iter_mut().zip(&bind.povs) {
                *dst |= src;
            }
        }
    }
    if buttons == [0, 0] && povs == [0; 4] { None } else { Some((buttons, povs)) }
}

/// Returns the `XINPUT_GAMEPAD_*` button bitmask to suppress for XInput controller `user_index` (`0..4`).
pub(crate) fn xinput_attach_block_for(user_index: u32) -> u16 {
    if !ATTACH_XINPUT_BLOCKED.load(Ordering::Acquire) {
        return 0;
    }
    let guard = BLOCKED_JOY.read().unwrap_or_else(|e| e.into_inner());
    let mut mask = 0u16;
    for bind in &guard.binds {
        let target = &guard.targets[bind.slot as usize];
        if target.xinput_index != Some(user_index) {
            continue;
        }
        // ETS2 XInput mapping: pov1 = D-pad, b1..b10 = A, B, X, Y, LB, RB, Back, Start, LS, RS.
        let p = bind.povs[0];
        if p & (1 << 0) != 0 { mask |= 0x0001; } // DPAD_UP
        if p & (1 << 2) != 0 { mask |= 0x0002; } // DPAD_DOWN
        if p & (1 << 3) != 0 { mask |= 0x0004; } // DPAD_LEFT
        if p & (1 << 1) != 0 { mask |= 0x0008; } // DPAD_RIGHT
        const XINPUT_BTNS: [(u32, u16); 10] = [
            (0, 0x1000), // b1 = A
            (1, 0x2000), // b2 = B
            (2, 0x4000), // b3 = X
            (3, 0x8000), // b4 = Y
            (4, 0x0100), // b5 = LEFT_SHOULDER
            (5, 0x0200), // b6 = RIGHT_SHOULDER
            (6, 0x0020), // b7 = BACK
            (7, 0x0010), // b8 = START
            (8, 0x0040), // b9 = LEFT_THUMB
            (9, 0x0080), // b10 = RIGHT_THUMB
        ];
        for (bit_idx, xmask) in XINPUT_BTNS {
            if bind.buttons_lo & (1u64 << bit_idx) != 0 {
                mask |= xmask;
            }
        }
    }
    mask
}

/// Whether `kept` matches `query` (including generic Shift/Ctrl/Alt matching either left or right side).
fn vk_matches(kept: u32, query: u32) -> bool {
    if kept == 0 {
        return false;
    }
    if kept == query {
        return true;
    }
    match query {
        q if q == u32::from(VK_SHIFT.0) => kept == u32::from(VK_LSHIFT.0) || kept == u32::from(VK_RSHIFT.0),
        q if q == u32::from(VK_CONTROL.0) => kept == u32::from(VK_LCONTROL.0) || kept == u32::from(VK_RCONTROL.0),
        q if q == u32::from(VK_MENU.0) => kept == u32::from(VK_LMENU.0) || kept == u32::from(VK_RMENU.0),
        _ => false,
    }
}

/// Whether the game is kept from `key` (a virtual key) by manual coupling or the cargo's papers.
pub(super) fn takes(key: u32) -> bool {
    key != 0
        && (KEPT_VK.iter().any(|kept| vk_matches(kept.load(Ordering::Acquire), key))
            || (USE_KEPT.load(Ordering::Acquire) && key == u32::from(super::virtual_key(USE_KEY))))
}

/// The same for DirectInput's keyboard (a scan code, with `0x80` bit for extended keys).
pub(super) fn takes_scancode(scancode: u32) -> bool {
    if scancode == 0 {
        return false;
    }
    if USE_KEPT.load(Ordering::Acquire) && scancode == USE_KEY.1 {
        return true;
    }
    for i in 0..KEPT_VK.len() {
        let sc = KEPT_SC[i].load(Ordering::Acquire);
        if sc != 0 && sc == scancode {
            return true;
        }
        let vk = KEPT_VK[i].load(Ordering::Acquire);
        if vk != 0 && sc == 0 {
            // SAFETY: a plain query, no pointers.
            if unsafe { MapVirtualKeyW(vk, MAPVK_VK_TO_VSC) } == scancode {
                return true;
            }
        }
    }
    false
}

/// Asks the app to show a step by hand (`NOTE_LOCK_PULL`…), its answer not yet given.
fn minigame(bridge: &westplay_shared::Bridge, kind: u32) {
    bridge.host.note_done.store(0, Ordering::Release);
    bridge.plugin.note_wanted.store(kind, Ordering::Release);
}

/// A notice of the papers', in the player's own words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Say {
    /// The attach key in the cab, the nota fiscal not collected.
    NoteToCouple,
    /// The attach key in the cab: coupling is on foot.
    CoupleOnFoot,
    NoteToLoad,
    SignatureToDeliver,
    NoteCollected,
    DeliverySigned,
    /// At the fifth wheel, the trailer's pin not over it.
    NotAligned,
    Coupled,
    /// The attach key in the cab, a trailer coupled: uncoupling is on foot.
    UncoupleOnFoot,
    Uncoupled,
    /// The papers collected, the player's own trailer not where the game loads it: it's loaded there by itself.
    LoadAtPlace,
    /// The coupling's steps by hand (owner 2026-11-19): the legs before the lock, the lock before the legs, and done.
    LowerLegsFirst,
    LockedRaiseLegs,
    LockFirst,
    LegsDown,
    LegsUp,
    /// The game loaded the trailer by itself: the nota fiscal still to collect, then collected, or left behind.
    LoadedTakeNote,
    NoteInHand,
    LeftWithoutNote,
}

impl Say {
    fn icon(self) -> i32 {
        match self {
            Say::NoteCollected
            | Say::DeliverySigned
            | Say::Coupled
            | Say::Uncoupled
            | Say::LockedRaiseLegs
            | Say::LegsDown
            | Say::LegsUp
            | Say::LoadedTakeNote
            | Say::NoteInHand => notice::ANNOUNCEMENT,
            _ => notice::ALERT,
        }
    }

    /// In the game's language (two letters), English if not one of these.
    fn text(self, language: &str) -> &'static CStr {
        let words: [&CStr; 19] = match language {
            "pt" => [
                c"Colete a nota fiscal com o conferente para engatar a carreta",
                c"Des\xc3\xa7a do caminh\xc3\xa3o e engate a carreta na quinta roda",
                c"Colete a nota fiscal com o conferente para carregar",
                c"Pegue a assinatura do destinat\xc3\xa1rio para entregar a carga",
                c"Nota fiscal coletada: engate liberado",
                c"Canhoto assinado: entrega liberada",
                c"Encoste a quinta roda sob o pino da carreta para engatar",
                c"Carreta engatada",
                c"Des\xc3\xa7a do caminh\xc3\xa3o e desengate a carreta pela lateral",
                c"Carreta desengatada",
                c"Estacione a carreta na \xc3\xa1rea de carregamento: ela \xc3\xa9 carregada sozinha",
                c"Abaixe os p\xc3\xa9s da carreta antes de desengatar (manivela ao lado dela)",
                c"Quinta roda travada: agora suba os p\xc3\xa9s da carreta",
                c"Encaixe a carreta e trave a quinta roda antes de subir os p\xc3\xa9s",
                c"P\xc3\xa9s da carreta abaixados",
                c"P\xc3\xa9s da carreta levantados",
                c"Carga carregada: pegue a nota fiscal com o conferente antes de sair",
                c"Nota fiscal coletada: boa viagem",
                c"Voc\xc3\xaa saiu sem a nota fiscal: volte ao conferente para peg\xc3\xa1-la",
            ],
            "es" => [
                c"Recoge la factura con el encargado para enganchar el remolque",
                c"Baja del cami\xc3\xb3n y engancha el remolque en la quinta rueda",
                c"Recoge la factura con el encargado para cargar",
                c"Consigue la firma del destinatario para entregar la carga",
                c"Factura recogida: enganche permitido",
                c"Albar\xc3\xa1n firmado: entrega permitida",
                c"Coloca la quinta rueda bajo el perno del remolque para enganchar",
                c"Remolque enganchado",
                c"Baja del cami\xc3\xb3n y desengancha el remolque por el lateral",
                c"Remolque desenganchado",
                c"Aparca el remolque en la zona de carga: se carga solo",
                c"Baja las patas del remolque antes de desenganchar",
                c"Quinta rueda bloqueada: ahora sube las patas del remolque",
                c"Engancha y bloquea la quinta rueda antes de subir las patas",
                c"Patas del remolque bajadas",
                c"Patas del remolque subidas",
                c"Carga lista: recoge la factura con el encargado antes de salir",
                c"Factura recogida: buen viaje",
                c"Has salido sin la factura: vuelve con el encargado para recogerla",
            ],
            _ => [
                c"Collect the cargo's papers from the clerk to couple the trailer",
                c"Get out and couple the trailer at the fifth wheel",
                c"Collect the cargo's papers from the clerk to load",
                c"Get the recipient's signature to deliver the cargo",
                c"Papers collected: you may couple the trailer",
                c"Delivery signed: you may deliver",
                c"Back the fifth wheel under the trailer's pin to couple",
                c"Trailer coupled",
                c"Get out and uncouple the trailer at the truck's side",
                c"Trailer uncoupled",
                c"Park the trailer in the loading area: it's loaded by itself",
                c"Lower the trailer's legs before uncoupling (the crank at its side)",
                c"Fifth wheel locked: now raise the trailer's legs",
                c"Back under and lock the fifth wheel before raising the legs",
                c"Trailer legs lowered",
                c"Trailer legs raised",
                c"Cargo loaded: collect the papers from the clerk before leaving",
                c"Papers collected: have a good trip",
                c"You left without the papers: go back to the clerk to collect them",
            ],
        };
        words[self as usize]
    }
}

/// The clerk by the trailer: standing where they wait, or walking away.
struct Clerk {
    person: person::Person,
    at: [f64; 3],
    yaw: f32,
    /// Where they walk off to once done (`clerk_spot`).
    off_to: [f64; 3],
    /// Since when they walk away (their person the walking one then).
    leaving: Option<Instant>,
    /// How far the player was as the clerk was last put on their ground (metres; none: infinite).
    grounded_at: f64,
}

/// The trailer's crank as it's turned (owner 2026-12-24: "2, 3 turns of mine for a whole one of the character's arm; if I
/// turn too fast and the character does too, it looks odd"): after the app's, at a person's pace, once the hands are on
/// it. The person's arms (`super::CRANK_TURNED`) and the trailer's legs both go by it.
struct Cranking {
    /// How far the app's crank is (0 to 1), and when it got to the end.
    asked: f32,
    finished: Option<Instant>,
    /// Turns of the person's so far, and how fast (a second).
    turned: f32,
    speed: f32,
    began: Instant,
    /// The trailer's own crank, the hands on it (`cranks`); none: one of an unknown trailer, turned in the air. The
    /// turns there are then (the crank's) and how fast; how far it's unfolded (0 to 1); whether the player still walks to it.
    own: Option<super::cranks::Turning>,
    turns: f32,
    pace: f32,
    ready: f32,
    coming: bool,
    /// The game's own legs, moved with it (a test: `legs`).
    legs: Option<super::legs::Legs>,
}

/// The person's turns for the whole way (a whole number: let go where the crank was taken), and the most a second.
const PERSON_TURNS: f32 = 3.0;
const PERSON_PACE: f32 = 0.5;
/// The hands not at the crank by then (someone in the way of the animation): it turns anyway.
const HANDS_WITHIN: Duration = Duration::from_secs(4);
/// The app's crank at its end: the person's there by then, or it's taken as done.
const CATCHES_UP: Duration = Duration::from_secs(20);
/// The player not walked to the crank by then (the walking not the plugin's to move): it's taken from where they are.
const WALKS_WITHIN: Duration = Duration::from_secs(6);
/// The trailer's own crank turned in about this long (seconds), at a pace within these (turns a second); unfolded, as
/// the hands come to it, in this long.
const OWN_FOR: f32 = 9.0;
const OWN_PACE: (f32, f32) = (0.5, 0.9);
const UNFOLDS: f32 = 0.8;

impl Cranking {
    fn new(legs: Option<super::legs::Legs>, own: Option<super::cranks::Turning>) -> Self {
        let turns = own.map_or(PERSON_TURNS, |own| own.turns());
        let pace = if own.is_some() { (turns / OWN_FOR).clamp(OWN_PACE.0, OWN_PACE.1) } else { PERSON_PACE };
        let (ready, coming) = if own.is_some() { (0.0, true) } else { (1.0, false) };
        Self {
            asked: 0.0,
            finished: None,
            turned: 0.0,
            speed: 0.0,
            began: Instant::now(),
            own,
            turns,
            pace,
            ready,
            coming,
            legs,
        }
    }

    /// The person's own turns, and the legs' place, now.
    fn person(&self) -> f32 {
        self.own.map_or(self.turned, |own| own.person(self.turned))
    }

    fn place(&self, up: bool) -> f32 {
        match self.own {
            Some(own) => own.place(self.ready * self.ready * (3.0 - 2.0 * self.ready), self.turned),
            None => super::legs::place_at(up, self.turned / self.turns),
        }
    }

    /// This frame's `dt` seconds of it: eased in and out, never past the app's crank nor back.
    fn go_on(&mut self, dt: f32, hands_on: bool) {
        if !hands_on || self.ready < 1.0 || dt <= 0.0 {
            return;
        }
        let left = (self.asked * self.turns - self.turned).max(0.0);
        let wanted = (left * 4.0).min(self.pace);
        self.speed += (wanted - self.speed) * (1.0 - (-8.0 * dt).exp());
        self.turned += (self.speed * dt).min(left);
        if self.finished.is_some() && self.turns - self.turned < 0.01 {
            self.turned = self.turns;
        }
    }

    fn done(&self) -> bool {
        self.finished.is_some_and(|at| self.turned >= self.turns || at.elapsed() >= CATCHES_UP)
    }
}

/// The crank let go: the person's hands off it, the legs on to their end (`done`) or back.
fn leave_crank(cranking: &mut Option<Cranking>, image: Option<&crate::navigation::Image>, done: bool) {
    super::CRANKING.store(false, Ordering::Release);
    super::WALK_TO_CRANK.store(false, Ordering::Release);
    *super::CRANK_SPOT.lock().unwrap() = None;
    if let Some(legs) = cranking.take().and_then(|cranking| cranking.legs)
        && let Some(image) = image
    {
        // SAFETY: on the game's main thread (`frame`'s contract).
        unsafe { legs.let_go(image, done) };
    }
}

/// Where the body stands at the trailer's own crank, in the world.
fn crank_spot(own: &super::cranks::Turning, turned: f32, trailer: &crate::telemetry::Trailer) -> super::CrankSpot {
    let stand = own.stand(turned);
    let turn = f64::from(trailer.heading) * std::f64::consts::TAU;
    let [x, y, z] = trailer.position;
    super::CrankSpot {
        // As `in_vehicle`, the other way.
        feet: [
            x + stand.right * turn.cos() + stand.back * turn.sin(),
            z - stand.right * turn.sin() + stand.back * turn.cos(),
        ],
        shaft: y + super::cranks::HEIGHT + stand.over,
        yaw: (turn as f32 + if stand.faces_back { std::f32::consts::PI } else { 0.0 }).rem_euclid(std::f32::consts::TAU),
    }
}

/// Coupling by hand, as far as it's got.
enum Coupling {
    /// A step by hand in the app since (the lock pulled or pushed, the legs cranked: its `NOTE_…` kind), answered
    /// done or put down.
    Minigame(u32, Instant),
    /// Down at the fifth wheel since.
    Kneeling(Instant),
    /// The game's `attach` held since.
    Attaching(Instant),
    /// Let go since: whether it took is seen after a moment.
    Waiting(Instant),
}

pub(super) struct Freight {
    /// Frames since the game's notices were last looked through, and whether its advice to couple was reworded
    /// yet (for the log).
    notices_in: u32,
    reworded: bool,
    papers: Papers,
    keys: Keys,
    /// Last seen `(path, modified)` of `controls.sii`, to hot-reload rebinds after pausing or every 5s.
    controls_meta: Option<(PathBuf, SystemTime)>,
    controls_checked: Instant,
    was_paused: bool,
    clerk: Option<Clerk>,
    /// No clerk can be shown in this game (its people not found): the papers are waived, said once.
    no_clerk: bool,
    /// The job whose trailer was seen coupled once its nota fiscal was collected: the clerk, who waited to see it
    /// coupled, doesn't come back to it.
    coupled: String,
    /// The paper the app is showing (`PluginBlock::note_wanted`).
    paper: Option<u32>,
    coupling: Option<Coupling>,
    cranking: Option<Cranking>,
    /// The trailer's legs up (owner 2026-11-19: lowered before uncoupling, raised after locking the fifth wheel to
    /// couple): up while the game has it coupled, down once it doesn't, as cranked in between; and the trailer's
    /// coupling as last seen.
    legs_up: bool,
    was_connected: Option<bool>,
    /// The fifth wheel's lock pushed home under the trailer's pin, the game not told yet: it couples as the legs are
    /// raised (owner 2026-11-19: "only then does the trailer couple, by itself").
    locked: bool,
    /// Whether the trailer was coupled as that began: it's being uncoupled.
    uncoupling: bool,
    /// The route's last distance not 0 (metres).
    last_route: f32,
    /// When the trailer last became coupled (`ROUTE_SETTLE`).
    coupled_at: Option<Instant>,
    /// When coupling or uncoupling by hand was last done (`AFTER_BY_HAND`).
    done_by_hand: Option<Instant>,
    /// Since when the game's activate is held to load the trailer, the papers collected.
    loading: Option<Instant>,
    /// The papers collected, the trailer still to load (`load_prompt`), and whether the game said it could last
    /// time its notices were read.
    load_armed: bool,
    load_prompted: bool,
    /// The game said it's the unloading place (`Facts::at_end`), the delivery signed with the cargo still on, and
    /// whether the game said it could unload there last time its notices were read.
    at_unload: bool,
    unload_armed: bool,
    unload_prompted: bool,
    /// The game's dynamic loading as last seen going on (its last notice may stay a moment once it's loaded: not
    /// an unloading), where the truck stood as it was loaded without the nota fiscal, and whether the player was told
    /// they left without it.
    loading_shown: bool,
    loaded_at: Option<[f64; 3]>,
    left_said: bool,
    /// Which of the game's workers the clerk is (`CLERKS`).
    clerk_name: Option<&'static str>,
    /// Current paper need for the active clerk (`Pickup` / `Load` / `Delivery` / `None`).
    need_now: Need,
    /// Short cargo name for the floating speech bubble above the clerk.
    cargo_label: String,
    /// What E does now, on foot (the key hints bar's).
    offer: Option<Action>,
    was_use: AtomicBool,
    was_attach: AtomicBool,
    was_ext_attach: AtomicBool,
    was_activate: AtomicBool,
    said: Option<(Say, Instant)>,
    last: Instant,
}

impl Freight {
    fn new() -> Self {
        let papers = std::fs::read_to_string(papers_file()).ok().and_then(|text| Papers::from_text(&text));
        let (keys, controls_meta) = Keys::read_with_meta();
        Self {
            notices_in: 0,
            reworded: false,
            papers: papers.unwrap_or_default(),
            keys,
            controls_meta,
            controls_checked: Instant::now(),
            was_paused: false,
            clerk: None,
            no_clerk: false,
            coupled: String::new(),
            paper: None,
            coupling: None,
            cranking: None,
            legs_up: false,
            was_connected: None,
            locked: false,
            uncoupling: false,
            last_route: f32::MAX,
            coupled_at: None,
            done_by_hand: None,
            loading: None,
            load_armed: false,
            load_prompted: false,
            at_unload: false,
            unload_armed: false,
            unload_prompted: false,
            loading_shown: false,
            loaded_at: None,
            left_said: false,
            clerk_name: None,
            need_now: Need::None,
            cargo_label: String::new(),
            offer: None,
            was_use: AtomicBool::new(false),
            was_attach: AtomicBool::new(false),
            was_ext_attach: AtomicBool::new(false),
            was_activate: AtomicBool::new(false),
            said: None,
            last: Instant::now(),
        }
    }

    /// Re-reads `controls.sii` when the player returns from the pause menu (e.g. after rebinding keys/buttons)
    /// or every 5 seconds if the file's modification timestamp changed.
    fn refresh_controls_if_changed(&mut self, force_check: bool) {
        if !force_check && self.controls_checked.elapsed() < Duration::from_secs(5) {
            return;
        }
        self.controls_checked = Instant::now();
        let latest = latest_controls_file();
        if latest != self.controls_meta {
            let (keys, meta) = Keys::read_with_meta();
            self.keys = keys;
            self.controls_meta = meta;
        }
    }
}

/// Where a game's papers are kept (Documents\WestPlay, by the game).
fn papers_file() -> std::path::PathBuf {
    let game = crate::log::game_dir().file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
    crate::log::westplay_dir().join(format!("freight-{game}.txt"))
}

/// What E does now on foot, for the key hints bar.
pub(super) fn offer(state: &State) -> Option<Action> {
    state.freight.as_ref().and_then(|freight| freight.offer)
}

/// Active Nota Fiscal clerk bubble info `(world_ground_pos, is_delivery, cargo_label, in_range, distance_m)`
/// when a clerk is standing and waiting for the player to sign the pickup/load or delivery papers.
pub(super) fn bubble_target(freight: Option<&Freight>, player: [f64; 3]) -> Option<([f64; 3], bool, String, bool, f32)> {
    let freight = freight?;
    if freight.paper.is_some() || freight.coupling.is_some() || freight.need_now == Need::None {
        return None;
    }
    let clerk = freight.clerk.as_ref().filter(|c| c.leaving.is_none())?;
    let dist = apart(player, clerk.at) as f32;
    let is_delivery = freight.need_now == Need::Delivery;
    Some((clerk.at, is_delivery, freight.cargo_label.clone(), f64::from(dist) < CLERK_REACH, dist))
}

fn papers_on() -> bool {
    super::enabled()
        && crate::bridge::get().is_some_and(|bridge| bridge.host.freight_papers.load(Ordering::Acquire) == 1)
        && !crate::truckersmp::loaded()
}

fn coupling_on() -> bool {
    super::enabled()
        && crate::bridge::get().is_some_and(|bridge| match bridge.host.manual_coupling.load(Ordering::Acquire) {
            1 => true,
            2 => false,
            // Older host that didn't populate `manual_coupling`: follow `freight_papers`.
            _ => bridge.host.freight_papers.load(Ordering::Acquire) == 1,
        })
        && !crate::truckersmp::loaded()
}

/// Tells the player in the game's corner (its notices found), and in the log; the same again only after a while.
fn say(state: &mut State, what: Say) {
    let Some(freight) = state.freight.as_mut() else { return };
    if freight.said.is_some_and(|(said, at)| said == what && at.elapsed() < NOTICE_AGAIN) {
        return;
    }
    freight.said = Some((what, Instant::now()));
    log!("freight: notice {what:?}");
    // The game's code found first (its notices among it), on the game's main thread at the end of a frame.
    // SAFETY: the code is the game's, read as it lies.
    state.game.get_or_insert_with(|| unsafe { super::locate() });
    if let Some(Some(game)) = &state.game
        && let Some(notices) = game.notices.as_ref()
    {
        // SAFETY: on the game's main thread, at the end of a frame (`frame`'s contract).
        unsafe { notices.show(what.text(notice::language()), what.icon()) };
    }
}

/// Lets everything of the papers go: the keys back to the game, the clerk gone, no paper asked.
fn rest(state: &mut State) {
    keep_none();
    super::HELD_STILL.store(false, Ordering::Release);
    super::KNEELING.store(false, Ordering::Release);
    super::WORKING.store(false, Ordering::Release);
    crate::commands::hold(crate::commands::ATTACH, false);
    if let Some(bridge) = crate::bridge::get() {
        bridge.plugin.note_wanted.store(0, Ordering::Release);
    }
    super::CRANKING.store(false, Ordering::Release);
    let Some(freight) = state.freight.as_mut() else { return };
    leave_crank(&mut freight.cranking, state.game.as_ref().and_then(Option::as_ref).map(|game| &game.image), false);
    (freight.paper, freight.coupling, freight.offer, freight.need_now) = (None, None, None, Need::None);
    if freight.loading.take().is_some() {
        crate::commands::hold(crate::commands::ACTIVATE, false);
        crate::commands::hold(crate::commands::ENGINE_OFF, false);
    }
    if let Some(clerk) = freight.clerk.take()
        && let Some(Some(game)) = &state.game
        && let Some(people) = game.people.as_ref()
    {
        // SAFETY: on the game's main thread, the clerk as `show_other` made them.
        unsafe { person::hide_other(people, clerk.person) };
    }
}

/// When the plugin is unloaded, or walking's objects go: the clerk with them.
pub(super) fn shutdown(state: &mut State) {
    rest(state);
}

/// Once a frame, at its end: the job's papers, the clerk, the keys kept from the game, and what E does on foot.
///
/// # Safety
/// On the game's main thread, at the end of a frame.
pub(super) unsafe fn frame(state: &mut State) {
    let want_papers = papers_on();
    let want_coupling = coupling_on();
    if !want_papers && !want_coupling {
        notice::set_attach_words(None, None, None, None);
        if state.freight.is_some() {
            rest(state);
        }
        return;
    }
    // The game's advices from the cab, said otherwise as the game makes them (`notice::set_attach_words`): from the
    // first frame, the game's notices hooked (`super::locate`) and the words given, menu or not (owner 2026-11-12:
    // a game loaded at the unloading place showed its own words, made before they were given).
    let language = notice::language();
    notice::set_attach_words(
        want_coupling.then(|| attach_words(language)),
        want_coupling.then(|| unload_words(language)),
        want_papers.then(|| load_words(language)),
        want_papers.then(|| unload_cargo_words(language)),
    );
    // SAFETY: the code is the game's, read as it lies.
    state.game.get_or_insert_with(|| unsafe { super::locate() });
    let truck = crate::telemetry::truck();
    if crate::telemetry::paused() {
        // The game's menu: nothing kept from it, the paper put down.
        if let Some(freight) = state.freight.as_mut() {
            freight.was_paused = true;
            if freight.paper.is_some() || freight.coupling.is_some() {
                rest(state);
            }
        }
        keep_none();
        return;
    }
    let freight = state.freight.get_or_insert_with(Freight::new);
    let resumed = std::mem::replace(&mut freight.was_paused, false);
    freight.refresh_controls_if_changed(resumed);
    let dt = freight.last.elapsed().as_secs_f32().clamp(0.0, 0.1);
    freight.last = Instant::now();
    let trailer = crate::telemetry::trailer();
    let job = crate::telemetry::job();
    let navigation = crate::telemetry::navigation_distance();
    // After coupling a trailer, the game's GPS still points to the trailer (a few metres away) for a frame before
    // recalculating the route to the delivery (owner 2026-11-21: re-coupling on the road spawned the delivery clerk
    // for one frame, who then walked away in front of the truck). Wait for the route to settle, and never store an
    // uncoupled distance in `last_route`.
    if !trailer.connected {
        freight.coupled_at = None;
    } else if freight.was_connected == Some(false) && freight.coupled_at.is_none() {
        freight.coupled_at = Some(Instant::now());
    }
    let just_coupled = freight.coupled_at.is_some_and(|at| at.elapsed() < ROUTE_SETTLE);
    let cargo_loaded = job.as_ref().is_some_and(|job| job.cargo_loaded);
    // The route's last distance not 0 (0: on its end, or no route at all; `Facts::at_end`).
    if navigation > 0.0 && trailer.connected && !just_coupled {
        freight.last_route = navigation;
    }
    let facts = Facts {
        job: job.as_ref().map(job_key),
        cargo_loaded,
        connected: trailer.connected,
        // (Its distance 0 too, as it was last near: parked on the spot the route ends at; owner's log 2026-11-11,
        // the clerk at the delivery walked away and came back as it went to 0 and back.)
        // Before loading, 0 is the shipper's yard: a job taken there with the player's own trailer has no route
        // yet (owner 2026-11-12: "the clerk doesn't show and Enter loads").
        at_end: job.is_some()
            && !(cargo_loaded && (!trailer.connected || just_coupled))
            && (if navigation > 0.0 {
                navigation
            } else if !cargo_loaded {
                0.0
            } else {
                freight.last_route
            }) < NEAR
            // Or the game said it's the unloading place (its own words: `frame`'s notices), whatever the route says
            // (owner 2026-11-12: unloading with the player's trailer, 3 km left on the route, no clerk).
            || freight.at_unload
            // Or it's loading the trailer right here by itself.
            || (freight.papers.dynamic && !cargo_loaded),
    };
    let standing = truck.speed.abs() < STANDING;
    if freight.papers.update(&facts) {
        let papers = freight.papers.clone();
        log!(
            "freight: the job's papers: {} (own truck: {}, picked up: {}, signed: {})",
            if papers.key.is_empty() { "no job" } else { "a job" },
            papers.applies,
            papers.picked,
            papers.signed
        );
        // A game loaded mid-job finds them (a few bytes, as they change).
        if papers.judged || papers.key.is_empty() {
            let _ = std::fs::write(papers_file(), papers.to_text());
        }
    }
    let mut need = if want_papers { freight.papers.need(&facts) } else { Need::None };
    // Loaded by the game itself, the nota fiscal not collected: the clerk waits where it was loaded. Nothing keeps the
    // player from leaving, told once; at the other end the recipient signs all the same.
    let mut loaded_say = None;
    if need == Need::Loaded {
        let from = *freight.loaded_at.get_or_insert_with(|| {
            log!("freight: loaded by the game itself, the nota fiscal still to collect");
            loaded_say = Some(Say::LoadedTakeNote);
            truck.position
        });
        let away = apart(truck.position, from);
        if away > CLERK_SEEN && facts.at_end {
            log!("freight: at the delivery without the nota fiscal: no longer asked");
            freight.papers.picked = true;
            need = freight.papers.need(&facts);
        } else if away > LEFT_AFTER && !freight.left_said {
            freight.left_said = true;
            loaded_say = Some(Say::LeftWithoutNote);
        }
    } else {
        (freight.loaded_at, freight.left_said) = (None, false);
    }
    // Where the player is: on foot, their eyes; else the truck.
    // (Nor in the convenience store: `room`.)
    let on_foot = state
        .walking
        .as_ref()
        .filter(|walking| walking.climb.is_none() && walking.descend.is_none() && !walking.indoors());
    // SAFETY: the walking camera is held (one reference); read guarded.
    let player =
        on_foot.and_then(|walking| unsafe { super::read::<Placement>(walking.camera as usize + super::PLACEMENT) });
    let player = player.map(|placement| placement.world());
    // The ground where the player stands, on foot (their eyes less how far under them their feet are): the clerk
    // stands on it (owner 2026-11-11: "the feet inside the ground", at the trailer's own height, which isn't its
    // wheels' ground on every trailer).
    let physics = state.game.as_ref().and_then(|game| game.as_ref()).and_then(|game| game.physics.as_ref());
    // SAFETY: the walking camera is held (one reference); `physics` as `locate` found it.
    let ground = on_foot.zip(player).map(|(walking, eyes)| eyes[1] - unsafe { super::feet_under(walking, physics) });
    // How far over the truck's own point the ground is, learnt as the player stands by it (for a clerk put there
    // from the cab: owner 2026-11-11, "in the ground to the waist" at the truck's point).
    if let (Some(ground), Some(player)) = (ground, player)
        && truck.speed.abs() < STANDING
        && apart(player, truck.position) < 12.0
    {
        let over = ground - truck.position[1];
        if (-0.5..2.0).contains(&over) {
            TRUCK_GROUND.store(over.to_bits(), Ordering::Release);
        }
    }
    // The game's own advice to couple from the cab ("press T"), reworded where it stands in its list: the words
    // given through the mod aren't taken (owner 2026-11-11, "the T still shows").
    freight.notices_in += 1;
    if freight.notices_in >= 10 {
        freight.notices_in = 0;
        // SAFETY: the code is the game's, read as it lies.
        state.game.get_or_insert_with(|| unsafe { super::locate() });
        if let Some(notices) = state.game.as_ref().and_then(|game| game.as_ref()).and_then(|game| game.notices.as_ref())
        {
            if want_coupling {
                // SAFETY: on the game's main thread (`frame`'s contract).
                let reworded = unsafe {
                    notices.reword(
                        |text| text.starts_with("@@attach_load@@"),
                        attach_words(notice::language()).to_str().unwrap_or_default(),
                    )
                };
                if reworded > 0 && !freight.reworded {
                    log!("freight: the game's advice to couple with T reworded ({reworded})");
                    freight.reworded = true;
                }
            }
            // The papers collected, the trailer not loaded where it stood: loaded as soon as the game says it can
            // load it there (the trailer in its loading place: owner 2026-11-12, "once I collect the papers").
            // SAFETY: on the game's main thread (`frame`'s contract).
            let texts = if want_papers && facts.job.is_some() { unsafe { notices.texts() } } else { Vec::new() };
            // Loading or unloading by itself, little by little (the game's 1.57).
            let progress = texts.iter().any(|text| cargo_progress(text));
            if progress && facts.connected && !facts.cargo_loaded && standing {
                freight.loading_shown = true;
                if freight.papers.judged && freight.papers.applies && !freight.papers.picked && !freight.papers.dynamic {
                    freight.papers.dynamic = true;
                    log!("freight: the game loads the trailer by itself: the nota fiscal asked for all the same");
                }
            } else if !progress {
                freight.loading_shown = false;
            } else if facts.cargo_loaded && !freight.loading_shown && !freight.at_unload && standing {
                log!("freight: the game unloads the trailer by itself: the recipient comes to sign");
                freight.at_unload = true;
            }
            // The unloading place, as the game says it: there the recipient signs, then it unloads by itself.
            let ours_unload = unload_cargo_words(notice::language()).to_str().unwrap_or_default();
            let unload_here = texts.iter().find(|text| unload_prompt(text) || text.trim_end() == ours_unload);
            if facts.cargo_loaded
                && !freight.at_unload
                && let Some(text) = unload_here.or_else(|| texts.iter().find(|text| text.contains("@@cargo_unloading")))
            {
                log!("freight: the game says it's the unloading place ({text:?})");
                freight.at_unload = true;
            }
            if freight.unload_armed {
                if let Some(text) = unload_here
                    && !freight.unload_prompted
                    && freight.loading.is_none()
                    && crate::commands::registered()
                {
                    crate::commands::hold(crate::commands::ACTIVATE, true);
                    freight.loading = Some(Instant::now());
                    log!("freight: the game can unload the trailer here ({text:?}): unloading");
                }
            }
            freight.unload_prompted = unload_here.is_some();
            if freight.load_armed {
                // (Its own words, or ours given it as it's made: \`notice::set_attach_words\`.)
                let ours = load_words(notice::language()).to_str().unwrap_or_default();
                let prompt = texts.iter().find(|text| load_prompt(text) || text.trim_end() == ours);
                if let Some(text) = prompt
                    && !freight.load_prompted
                    && freight.loading.is_none()
                    && crate::commands::registered()
                {
                    crate::commands::hold(crate::commands::ACTIVATE, true);
                    freight.loading = Some(Instant::now());
                    log!("freight: the game can load the trailer here ({text:?}): loading");
                }
                freight.load_prompted = prompt.is_some();
            }
        }
    }
    if facts.cargo_loaded || !facts.connected || facts.job.is_none() {
        freight.load_armed = false;
    }
    if !facts.cargo_loaded || facts.job.is_none() {
        (freight.at_unload, freight.unload_armed) = (false, false);
    }

    // The clerk: by the trailer while a paper is needed there (at the end of a route, once the truck stands; they
    // stay as it's moved about the yard), and, the nota fiscal collected, until the trailer is coupled.
    let papers = &freight.papers;
    if papers.judged && papers.applies && papers.picked && trailer.connected && freight.coupled != papers.key {
        freight.coupled = papers.key.clone();
    }
    let waits_to_see_it_coupled = papers.judged
        && papers.applies
        && papers.picked
        && !papers.signed
        && !trailer.connected
        && freight.coupled != papers.key;
    let stands = freight.clerk.as_ref().is_some_and(|clerk| clerk.leaving.is_none());
    let wanted = want_papers
        && trailer.placed
        && match need {
            Need::None => waits_to_see_it_coupled && apart(truck.position, trailer.position) < CLERK_SEEN,
            Need::Pickup => apart(truck.position, trailer.position) < CLERK_SEEN,
            Need::Load | Need::Delivery => facts.at_end && (standing || stands),
            Need::Loaded => {
                freight.loaded_at.is_some_and(|from| apart(truck.position, from) < CLERK_SEEN) && (standing || stands)
            }
        };
    // Only once the player is out of the truck (owner 2026-11-11: "show them only when I get out"): the ground
    // under their feet known then, the clerk not put on a guess of it seen from the cab; staying after, the player
    // back in or not.
    if wanted
        && ground.is_some()
        && !freight.no_clerk
        && freight.clerk.as_ref().is_none_or(|clerk| clerk.leaving.is_some())
    {
        // SAFETY: the code is the game's, read as it lies.
        state.game.get_or_insert_with(|| unsafe { super::locate() });
        let people = state.game.as_ref().and_then(|game| game.as_ref()).and_then(|game| game.people.as_ref());
        let Spot { at, off_to } = clerk_spot(&trailer, &truck, player);
        // On the ground: the player's, on foot near; else the truck's (its own point is on its wheels' ground).
        let at = [at[0], ground.unwrap_or_else(|| truck_ground(&truck)), at[2]];
        log!(
            "freight: the clerk's spot {:?} from the truck, {:?} from the trailer",
            in_vehicle(truck.position, truck.heading, at).map(|v| (v * 10.0).round() / 10.0),
            in_vehicle(trailer.position, trailer.heading, at).map(|v| (v * 10.0).round() / 10.0)
        );
        let yaw = heading_of(truck.position[0] - at[0], truck.position[2] - at[2]);
        // One of the game's own workers (owner 2026-11-11: "not my person: the game's workers"), the same for a
        // job, another at its delivery; the game's worker group or its man standing where the mod's aren't.
        let clerk = clerk_of(&freight.papers.key, need == Need::Delivery);
        let names = [format!("{clerk}_idle"), "work_idle".to_owned(), "m_idle01".to_owned()];
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        freight.clerk_name = Some(clerk);
        // One clerk at a time: the one walking away goes at once.
        if let (Some(leaving), Some(people)) = (freight.clerk.take(), people) {
            // SAFETY: on the game's main thread, the clerk as `show_other` made them.
            unsafe { person::hide_other(people, leaving.person) };
        }
        // SAFETY: on the game's main thread, `people` as `locate` found it.
        let shown = people.map(|people| unsafe {
            person::show_other(people, &Placement::at(at, yaw / std::f32::consts::TAU), &names)
        });
        match shown {
            Some(Ok(person)) => {
                log!("freight: the clerk stands by the trailer");
                let grounded_at = player.filter(|_| ground.is_some()).map_or(f64::INFINITY, |p| apart(p, at));
                freight.clerk = Some(Clerk { person, at, yaw, off_to, leaving: None, grounded_at });
            }
            other => {
                log!(
                    "freight: no clerk ({}): the papers are waived",
                    other.and_then(Result::err).unwrap_or("no people")
                );
                freight.no_clerk = true;
            }
        }
    }
    // No clerk to sign with: nothing asked of the player (coupling by hand still is).
    if freight.no_clerk && need != Need::None {
        match need {
            Need::Pickup | Need::Load | Need::Loaded => freight.papers.picked = true,
            _ => freight.papers.signed = true,
        }
        need = Need::None;
    }
    freight.need_now = need;
    freight.cargo_label = job
        .as_ref()
        .map(|j| j.cargo.as_str().trim().to_owned())
        .filter(|s| !s.is_empty())
        .map(|s| {
            let mut out: String = s.chars().take(24).collect();
            if s.chars().count() > 24 {
                out.push('…');
            }
            out
        })
        .unwrap_or_default();
    // Standing, turning to the player as they come; no longer needed, walking away, then gone.
    let mut gone = false;
    if let Some(clerk) = freight.clerk.as_mut()
        && let Some(people) = state.game.as_ref().and_then(|game| game.as_ref()).and_then(|game| game.people.as_ref())
    {
        if clerk.leaving.is_none() && !wanted {
            let walker = format!("{}_walk", freight.clerk_name.unwrap_or(CLERKS[0]));
            // Off along the open way they stood by, ahead and outwards (`clerk_spot`).
            let to = clerk.off_to;
            clerk.yaw = heading_of(to[0] - clerk.at[0], to[2] - clerk.at[2]);
            let placement = Placement::at(clerk.at, clerk.yaw / std::f32::consts::TAU);
            // SAFETY: on the game's main thread, `people` as `locate` found it.
            match unsafe { person::show_other(people, &placement, &[walker.as_str(), "n_ca_man_wlk"]) } {
                Ok(walker) => {
                    let standing = std::mem::replace(&mut clerk.person, walker);
                    // SAFETY: the standing one as `show_other` made them; the walker is the one drawn from here.
                    unsafe {
                        person::hide_other(people, standing);
                        person::place_other(people, &mut clerk.person, &placement, 0.0);
                    }
                    clerk.leaving = Some(Instant::now());
                    log!("freight: the clerk walks away");
                }
                Err(_) => gone = true,
            }
        } else if let Some(since) = clerk.leaving {
            let ahead = super::ahead_of(clerk.yaw, CLERK_PACE * f64::from(dt));
            clerk.at = [clerk.at[0] + ahead[0], clerk.at[1], clerk.at[2] + ahead[1]];
            let placement = Placement::at(clerk.at, clerk.yaw / std::f32::consts::TAU);
            // SAFETY: on the game's main thread, the clerk as `show_other` made them.
            unsafe { person::place_other(people, &mut clerk.person, &placement, dt) };
            gone = since.elapsed() >= CLERK_LEAVES_FOR;
        } else {
            // On the player's ground, once, as they come near on foot (the yard's flat: theirs is the clerk's). Not
            // followed after: the eyes go up and down with the steps, and so did the clerk ("shaking": owner
            // 2026-11-11).
            // (Right by them: owner 2026-11-11, measured 30 m off, on other ground, they floated or sank.)
            if player.is_none_or(|player| apart(player, clerk.at) > GROUND_AGAIN) {
                clerk.grounded_at = f64::INFINITY;
            }
            if let (Some(ground), Some(player)) = (ground, player)
                && let away = apart(player, clerk.at)
                && away < GROUND_NEAR
                && away < clerk.grounded_at * GROUND_CLOSER
            {
                if (ground - clerk.at[1]).abs() > 0.03 {
                    log!(
                        "freight: the clerk put on the player's ground {away:.1} m away ({ground:.2}; was {:.2}, the truck's point {:.2}, the trailer's {:.2})",
                        clerk.at[1],
                        truck.position[1],
                        trailer.position[1]
                    );
                    clerk.at[1] = ground;
                }
                clerk.grounded_at = away;
            }
            if let Some(player) = player.filter(|&player| apart(player, clerk.at) < 8.0) {
                let to = heading_of(player[0] - clerk.at[0], player[2] - clerk.at[2]);
                clerk.yaw = turn_toward(clerk.yaw, to, 3.0 * dt);
            }
            let placement = Placement::at(clerk.at, clerk.yaw / std::f32::consts::TAU);
            // SAFETY: on the game's main thread, the clerk as `show_other` made them.
            unsafe { person::place_other(people, &mut clerk.person, &placement, dt) };
        }
    }
    if gone
        && let Some(clerk) = freight.clerk.take()
        && let Some(people) = state.game.as_ref().and_then(|game| game.as_ref()).and_then(|game| game.people.as_ref())
    {
        // SAFETY: on the game's main thread, the clerk as `show_other` made them.
        unsafe { person::hide_other(people, clerk.person) };
    }

    // The keys kept from the game: manual coupling blocks `attach` from the cab (keyboard, wheel/gamepad, mouse,
    // and phone commands), loading and delivering wait for their paper at the end of the route; E is the plugin's on foot.
    // (Not while the game loads by itself: its Enter then only skips the wait, the paper comes all the same.)
    let blocks_activate = want_papers
        && matches!(need, Need::Load | Need::Delivery)
        && facts.at_end
        && !(need == Need::Load && freight.papers.dynamic);
    // (Only while the game takes the plugin's own `attach`: without its device, the key stays the player's.)
    let by_hand = want_coupling && crate::commands::registered();
    let blocks_attach = by_hand
        || (want_papers && (need == Need::Pickup || (need == Need::Delivery && facts.at_end && trailer.connected)));
    keep_attach(&freight.keys, blocks_attach);
    keep_specs(4..8, &freight.keys.activate_specs, blocks_activate);
    USE_KEPT.store(on_foot.is_some(), Ordering::Release);
    let shown = crate::d3d::game_has_keys();
    let down_specs = |keys: &[KeySpec]| shown && keys.iter().any(|k| really_down(VIRTUAL_KEY(k.vk as u16)));
    let kb_attach = crate::input::newly_down(&freight.was_attach, down_specs(&freight.keys.attach));
    let ext_down = shown && EXT_ATTACH_DOWN.swap(false, Ordering::AcqRel);
    let ext_edge = crate::input::newly_down(&freight.was_ext_attach, ext_down);
    let ext_pulse = EXT_ATTACH_PULSE.swap(false, Ordering::AcqRel) && shown;
    let attach_pressed = kb_attach || ext_edge || ext_pulse;
    let activate_pressed = crate::input::newly_down(&freight.was_activate, down_specs(&freight.keys.activate_specs));
    let use_down = shown && really_down(VIRTUAL_KEY(super::virtual_key(USE_KEY)));
    let use_pressed = crate::input::newly_down(&freight.was_use, use_down) && on_foot.is_some();
    let mut to_say = loaded_say;
    if attach_pressed && blocks_attach && freight.coupling.is_none() {
        to_say = Some(if trailer.connected {
            if !by_hand && need == Need::Delivery && facts.at_end {
                Say::SignatureToDeliver
            } else {
                Say::UncoupleOnFoot
            }
        } else if need == Need::Pickup {
            Say::NoteToCouple
        } else {
            Say::CoupleOnFoot
        });
    }
    if activate_pressed && blocks_activate {
        to_say = Some(if need == Need::Load { Say::NoteToLoad } else { Say::SignatureToDeliver });
    }

    // The paper the app shows: collected (or put down) as it says.
    let bridge = crate::bridge::get();
    if let (Some(kind), Some(bridge)) = (freight.paper, bridge) {
        let done = bridge.host.note_done.swap(0, Ordering::AcqRel);
        if done != 0 || on_foot.is_none() {
            freight.paper = None;
            bridge.plugin.note_wanted.store(0, Ordering::Release);
            super::HELD_STILL.store(false, Ordering::Release);
            if done == kind && done != NOTE_LEFT {
                if kind == NOTE_PICKUP {
                    freight.papers.picked = true;
                    let by_itself = freight.papers.dynamic;
                    to_say = Some(if by_itself { Say::NoteInHand } else { Say::NoteCollected });
                    // The player's own trailer, coupled, not loaded: loaded at once, as the game's Enter would
                    // (owner 2026-11-12: "I sign, collect, and it's loaded right after").
                    // (Loading by itself already: its Enter would skip it.)
                    if facts.connected && !facts.cargo_loaded && !by_itself && crate::commands::registered() {
                        // The engine off first: the game loads only with it off (owner 2026-11-12: the trailer on
                        // its green place, the engine running, nothing loaded); its "load" comes then (`load_prompt`).
                        if crate::telemetry::engine_on() {
                            crate::commands::hold(crate::commands::ENGINE_OFF, true);
                            log!("freight: the engine switched off to load");
                        }
                        crate::commands::hold(crate::commands::ACTIVATE, true);
                        freight.loading = Some(Instant::now());
                        freight.load_armed = true;
                        log!("freight: the papers collected: the trailer loaded (the game's activate given)");
                    }
                } else {
                    freight.papers.signed = true;
                    to_say = Some(Say::DeliverySigned);
                    // Unloaded once the game says it can unload there (the player's own trailer: the game's Enter;
                    // a trailer of the company's is delivered as it's uncoupled): now if it says so already.
                    if facts.connected && facts.cargo_loaded {
                        freight.unload_armed = true;
                        // The engine off, as for loading: the game unloads only with it off (its "unload" then).
                        if crate::telemetry::engine_on() && crate::commands::registered() && freight.loading.is_none() {
                            crate::commands::hold(crate::commands::ENGINE_OFF, true);
                            freight.loading = Some(Instant::now());
                            log!("freight: the engine switched off to unload");
                        }
                        if freight.unload_prompted && crate::commands::registered() {
                            crate::commands::hold(crate::commands::ACTIVATE, true);
                            freight.loading = Some(Instant::now());
                            log!("freight: the delivery signed: the trailer unloaded (the game's activate given)");
                        }
                    }
                }
                let _ = std::fs::write(papers_file(), freight.papers.to_text());
            }
        }
    }

    // On foot: E by the clerk signs, E at the fifth wheel couples.
    let hook = crate::telemetry::truck_hook().map(|hook| {
        let [x, y, z] = from_vehicle(truck.position, truck.heading, [f64::from(hook[0]), f64::from(hook[2])]);
        [x, y + f64::from(hook[1]), z]
    });
    let pin = trailer
        .hook
        .filter(|_| trailer.placed)
        .map(|pin| from_vehicle(trailer.position, trailer.heading, [f64::from(pin[0]), f64::from(pin[2])]));
    if freight.was_connected != Some(trailer.connected) {
        freight.was_connected = Some(trailer.connected);
        freight.legs_up = trailer.connected;
        freight.locked = false;
    }
    if freight.locked && truck.speed.abs() >= STANDING {
        freight.locked = false;
        log!("freight: the truck moved off: the fifth wheel's lock opened again");
    }
    // The steps by hand need the app to show them; without it, coupling and uncoupling as before.
    let image = state.game.as_ref().and_then(Option::as_ref).map(|game| &game.image);
    let by_steps = bridge.filter(|_| crate::bridge::host_alive());
    // At the trailer's side, by its legs.
    let by_legs = |player: [f64; 3]| {
        trailer.placed
            && trailer.hook.is_some_and(|pin| {
                let [side, back] = in_vehicle(trailer.position, trailer.heading, player);
                SIDE_OUT.contains(&side.abs()) && LEGS_BEHIND_PIN.contains(&(back - f64::from(pin[2])))
            })
    };
    freight.offer = None;
    if let Some(player) = player.filter(|_| freight.paper.is_none() && freight.coupling.is_none()) {
        let by_clerk = need != Need::None
            && freight
                .clerk
                .as_ref()
                .is_some_and(|clerk| clerk.leaving.is_none() && apart(player, clerk.at) < CLERK_REACH);
        // At the truck's side, from behind the cab to the fifth wheel: coupled or uncoupled there. At a pump the
        // same place fills the tank (`refuel`), which comes first while it can.
        let by_hook = by_hand && by_fifth_wheel(player, &truck) && !super::refuel::fills(player, &truck);
        if by_hook && use_pressed {
            // Where they stood, to tell the place's size from the owner's tests (the truck's own space, metres).
            let [side, back] = in_vehicle(truck.position, truck.heading, player);
            log!("freight: E at {side:.2} m to the side, {:.2} m from the fifth wheel", back - hook_back(&truck));
        }
        if by_clerk {
            freight.offer = Some(Action::SignNote);
            if use_pressed && let Some(bridge) = bridge {
                let kind = if need == Need::Delivery { NOTE_DELIVERY } else { NOTE_PICKUP };
                bridge.host.note_done.store(0, Ordering::Release);
                bridge.plugin.note_wanted.store(kind, Ordering::Release);
                freight.paper = Some(kind);
                super::HELD_STILL.store(true, Ordering::Release);
                log!("freight: the paper asked of the clerk ({kind})");
            }
        } else if by_hook && freight.done_by_hand.is_some_and(|at| at.elapsed() < AFTER_BY_HAND) {
            // Just coupled or uncoupled by hand: E there does nothing a while (owner 2026-11-11: uncoupled, then a
            // second E as the game finished it coupled the trailer again, "the animation twice").
            if use_pressed {
                log!("freight: E at the fifth wheel just after coupling or uncoupling: nothing done");
            }
        } else if by_hook {
            // Coupling only offered with a trailer there to couple (its pin near the fifth wheel).
            let near = match (hook, pin) {
                (Some(hook), Some(pin)) => apart(hook, pin) < TRAILER_NEAR,
                (None, Some(_)) => apart(truck.position, trailer.position) < 20.0,
                _ => false,
            };
            freight.offer = if trailer.connected {
                Some(Action::Uncouple)
            } else if near {
                Some(Action::Couple)
            } else {
                None
            };
            if use_pressed && trailer.connected && need == Need::Delivery && facts.at_end {
                // At a delivery, the recipient signs first: uncoupled, the game delivers (owner 2026-11-11: "it
                // delivers without my handing in the papers").
                to_say = Some(Say::SignatureToDeliver);
            } else if use_pressed && trailer.connected && by_steps.is_some() && freight.legs_up {
                // The legs down first (owner 2026-11-19), at the trailer's side.
                to_say = Some(Say::LowerLegsFirst);
            } else if use_pressed && trailer.connected {
                // The lock pulled in the app first, if it's there to show it.
                if let Some(bridge) = by_steps {
                    minigame(bridge, NOTE_LOCK_PULL);
                    freight.coupling = Some(Coupling::Minigame(NOTE_LOCK_PULL, Instant::now()));
                } else {
                    freight.coupling = Some(Coupling::Kneeling(Instant::now()));
                }
                freight.uncoupling = true;
                super::HELD_STILL.store(true, Ordering::Release);
                super::KNEELING.store(true, Ordering::Release);
                super::WORKING.store(true, Ordering::Release);
                log!("freight: uncoupling by hand");
            } else if use_pressed && near {
                let aligned = match (hook, pin) {
                    (Some(hook), Some(pin)) => apart(hook, pin) < COUPLING_REACH,
                    // Where either is isn't known: the game says whether it couples.
                    _ => true,
                };
                if need == Need::Pickup {
                    to_say = Some(Say::NoteToCouple);
                } else if !aligned {
                    to_say = Some(Say::NotAligned);
                } else if freight.locked {
                    to_say = Some(Say::LockedRaiseLegs);
                } else if let Some(bridge) = by_steps {
                    minigame(bridge, NOTE_LOCK_PUSH);
                    freight.coupling = Some(Coupling::Minigame(NOTE_LOCK_PUSH, Instant::now()));
                    freight.uncoupling = false;
                    super::HELD_STILL.store(true, Ordering::Release);
                    super::KNEELING.store(true, Ordering::Release);
                    super::WORKING.store(true, Ordering::Release);
                    log!("freight: coupling by hand: the fifth wheel's lock shown to push");
                } else {
                    freight.coupling = Some(Coupling::Kneeling(Instant::now()));
                    freight.uncoupling = false;
                    super::HELD_STILL.store(true, Ordering::Release);
                    super::KNEELING.store(true, Ordering::Release);
                    super::WORKING.store(true, Ordering::Release);
                    log!("freight: coupling by hand");
                }
            }
        } else if by_hand
            && let Some(bridge) = by_steps.filter(|_| by_legs(player))
        {
            // The trailer's legs, cranked: down or up while coupled; up once the lock is pushed (it couples then).
            let raise = if trailer.connected { !freight.legs_up } else { freight.locked };
            freight.offer = if raise { Some(Action::RaiseLegs) } else if trailer.connected { Some(Action::LowerLegs) } else { None };
            if use_pressed && !trailer.connected && !freight.locked {
                to_say = Some(Say::LockFirst);
            } else if use_pressed {
                let kind = if raise { NOTE_LEGS_UP } else { NOTE_LEGS_DOWN };
                minigame(bridge, kind);
                freight.coupling = Some(Coupling::Minigame(kind, Instant::now()));
                freight.uncoupling = false;
                // Standing at the crank, no kneeling (owner 2026-11-19: "crouching makes no sense there; maybe a
                // turning animation one day"; 2026-12-24: that animation, `person::Crank`).
                // SAFETY: on the game's main thread, at the end of a frame (`frame`'s contract).
                let legs = image.and_then(|image| unsafe { super::legs::Legs::begin(image, raise) });
                // The trailer's own crank, the player on its side and the body shown (in first person its arms, owner
                // 2026-12-24): walked to it, then taken.
                let seen = super::CRANKS.load(Ordering::Acquire);
                let on_right = in_vehicle(trailer.position, trailer.heading, player)[0] > 0.0;
                let own = (legs.as_ref().and_then(|legs| legs.crank).filter(|_| seen))
                    .and_then(|crank| super::cranks::Turning::new(crank, raise, on_right));
                *super::CRANK_SPOT.lock().unwrap() = own.map(|own| crank_spot(&own, 0.0, &trailer));
                freight.cranking = Some(Cranking::new(legs, own));
                super::CRANK_UP.store(own.map_or(raise, |own| own.over_the_top()), Ordering::Release);
                super::CRANK_TURNED.store(0, Ordering::Release);
                super::WALK_TO_CRANK.store(own.is_some(), Ordering::Release);
                super::CRANKING.store(own.is_none(), Ordering::Release);
                super::HELD_STILL.store(true, Ordering::Release);
                log!("freight: the trailer's legs to crank {}", if raise { "up" } else { "down" });
            }
        }
    }
    // Loading after the papers: the game's activate let go again a moment after.
    if freight.loading.is_some_and(|at| at.elapsed() >= LOAD_HELD) {
        crate::commands::hold(crate::commands::ACTIVATE, false);
        crate::commands::hold(crate::commands::ENGINE_OFF, false);
        freight.loading = None;
        log!("freight: loading asked of the game (the cargo loaded: {})", facts.cargo_loaded);
        // Not there yet: where to take it (the loading armed: `load_prompt`). The engine still stopping: the game
        // says it can load as it stops.
        if freight.load_armed && !facts.cargo_loaded && to_say.is_none() && !crate::telemetry::engine_on() {
            to_say = Some(Say::LoadAtPlace);
        }
    }
    // Coupling by hand: down at the fifth wheel, the game's own `attach`, then whether it took.
    match freight.coupling {
        // A step by hand answered in the app: the lock pulled (uncoupled now), pushed (locked: the legs next), the
        // legs cranked (raised after the lock: coupled now); put down (or too long), up and nothing done.
        Some(Coupling::Minigame(kind, since)) if on_foot.is_some() => {
            let mut done = bridge.map_or(0, |bridge| bridge.host.note_done.swap(0, Ordering::AcqRel));
            // The crank: as far as the app's is, the person after it; done once both are.
            if let Some(cranking) = freight.cranking.as_mut() {
                if (NOTE_TURNED..=NOTE_TURNED + 1000).contains(&done) {
                    cranking.asked = (done - NOTE_TURNED) as f32 / 1000.0;
                    done = 0;
                } else if done == kind {
                    cranking.asked = 1.0;
                    cranking.finished.get_or_insert_with(Instant::now);
                    done = 0;
                    if let Some(bridge) = bridge {
                        bridge.plugin.note_wanted.store(0, Ordering::Release);
                    }
                }
                if cranking.coming
                    && (!super::WALK_TO_CRANK.load(Ordering::Acquire) || cranking.began.elapsed() >= WALKS_WITHIN)
                {
                    super::WALK_TO_CRANK.store(false, Ordering::Release);
                    cranking.coming = false;
                    cranking.began = Instant::now();
                    super::CRANKING.store(true, Ordering::Release);
                }
                let late = !cranking.coming && cranking.began.elapsed() >= HANDS_WITHIN;
                if !cranking.coming && (late || super::CRANK_BUSY.load(Ordering::Acquire)) {
                    cranking.ready = (cranking.ready + dt / UNFOLDS).min(1.0);
                }
                let hands_on = !super::CRANKS.load(Ordering::Acquire)
                    || super::CRANK_HELD.load(Ordering::Acquire)
                    || late;
                cranking.go_on(dt, hands_on);
                super::CRANK_TURNED.store(cranking.person().to_bits(), Ordering::Release);
                if let Some(own) = cranking.own.filter(|_| trailer.placed) {
                    *super::CRANK_SPOT.lock().unwrap() = Some(crank_spot(&own, cranking.turned, &trailer));
                }
                let place = cranking.place(kind == NOTE_LEGS_UP);
                if let (Some(legs), Some(image)) = (cranking.legs.as_mut(), image)
                    // SAFETY: on the game's main thread, at the end of a frame (`frame`'s contract).
                    && !unsafe { legs.turn(image, place) }
                {
                    cranking.legs = None;
                }
                if cranking.done() {
                    done = kind;
                }
            }
            let given_up = done == NOTE_LEFT || since.elapsed() >= LEVER_FOR || !crate::bridge::host_alive();
            if (done == kind || given_up)
                && let Some(bridge) = bridge
            {
                bridge.plugin.note_wanted.store(0, Ordering::Release);
            }
            if done == kind || given_up {
                leave_crank(&mut freight.cranking, image, done == kind);
            }
            let up = || {
                super::HELD_STILL.store(false, Ordering::Release);
                super::KNEELING.store(false, Ordering::Release);
                super::WORKING.store(false, Ordering::Release);
            };
            let attach = |freight: &mut Freight, uncoupling: bool| {
                super::WORKING.store(false, Ordering::Release);
                crate::commands::hold(crate::commands::ATTACH, true);
                super::steps::door(super::steps::Door::Shut, 0.0);
                freight.uncoupling = uncoupling;
                freight.coupling = Some(Coupling::Attaching(Instant::now()));
            };
            if done == kind {
                match kind {
                    NOTE_LOCK_PULL => {
                        attach(freight, true);
                        log!("freight: the fifth wheel's lock pulled: uncoupling");
                    }
                    NOTE_LOCK_PUSH => {
                        up();
                        freight.locked = true;
                        freight.coupling = None;
                        super::steps::door(super::steps::Door::Shut, 0.0);
                        to_say = Some(Say::LockedRaiseLegs);
                        log!("freight: the fifth wheel's lock pushed: the legs to raise next");
                    }
                    NOTE_LEGS_UP if !trailer.connected && freight.locked => {
                        freight.locked = false;
                        freight.legs_up = true;
                        attach(freight, false);
                        log!("freight: the legs raised: coupling");
                    }
                    _ => {
                        up();
                        freight.legs_up = kind == NOTE_LEGS_UP;
                        freight.coupling = None;
                        to_say = Some(if freight.legs_up { Say::LegsUp } else { Say::LegsDown });
                        log!("freight: the trailer's legs {}", if freight.legs_up { "up" } else { "down" });
                    }
                }
            } else if given_up {
                up();
                freight.coupling = None;
                log!("freight: the step by hand ({kind}) put down: nothing done");
            }
        }
        Some(Coupling::Kneeling(since)) if since.elapsed() >= COUPLING_TIME => {
            // Getting up from the work as the trailer is coupled (the person's `work` plays on to its end).
            super::WORKING.store(false, Ordering::Release);
            crate::commands::hold(crate::commands::ATTACH, true);
            // The lock's clunk (the door's sound: the plugin has no other).
            super::steps::door(super::steps::Door::Shut, 0.0);
            freight.coupling = Some(Coupling::Attaching(Instant::now()));
        }
        Some(Coupling::Attaching(since)) if since.elapsed() >= ATTACH_HELD => {
            crate::commands::hold(crate::commands::ATTACH, false);
            super::HELD_STILL.store(false, Ordering::Release);
            super::KNEELING.store(false, Ordering::Release);
            super::WORKING.store(false, Ordering::Release);
            freight.coupling = Some(Coupling::Waiting(Instant::now()));
        }
        // (Uncoupling is done once the trailer is no longer coupled; coupling, once it is.)
        Some(Coupling::Waiting(since))
            if trailer.connected != freight.uncoupling
                || since.elapsed() >= if freight.uncoupling { UNCOUPLED_WITHIN } else { COUPLED_WITHIN } =>
        {
            freight.coupling = None;
            freight.done_by_hand = Some(Instant::now());
            log!("freight: by hand (uncoupling: {}): the trailer coupled: {}", freight.uncoupling, trailer.connected);
            to_say = match (freight.uncoupling, trailer.connected) {
                (false, true) => Some(Say::Coupled),
                (false, false) => Some(Say::NotAligned),
                (true, false) => Some(Say::Uncoupled),
                // Still coupled: the game says why itself (the truck moving, the trailer's legs).
                (true, true) => None,
            };
        }
        Some(_) if on_foot.is_none() => {
            if let Some(bridge) = bridge
                && (NOTE_LOCK_PULL..=NOTE_LEGS_DOWN).contains(&bridge.plugin.note_wanted.load(Ordering::Acquire))
            {
                bridge.plugin.note_wanted.store(0, Ordering::Release);
            }
            crate::commands::hold(crate::commands::ATTACH, false);
            super::HELD_STILL.store(false, Ordering::Release);
            super::KNEELING.store(false, Ordering::Release);
            super::WORKING.store(false, Ordering::Release);
            leave_crank(&mut freight.cranking, image, false);
            freight.coupling = None;
        }
        _ => {}
    }
    if let Some(what) = to_say {
        say(state, what);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The person's crank after the app's: never fast, never back, there a while after it.
    #[test]
    fn the_person_cranks_at_their_own_pace() {
        let mut cranking = Cranking::new(None, None);
        cranking.asked = 1.0;
        cranking.go_on(1.0 / 60.0, false);
        assert_eq!(cranking.turned, 0.0, "the hands not there yet");
        cranking.finished = Some(Instant::now());
        let (mut frames, mut last) = (0, 0.0);
        while !cranking.done() {
            cranking.go_on(1.0 / 60.0, true);
            assert!(cranking.turned >= last && (cranking.turned - last) * 60.0 <= PERSON_PACE + 0.61, "{last}");
            (last, frames) = (cranking.turned, frames + 1);
            assert!(frames < 60 * 12);
        }
        assert!(frames as f32 / 60.0 >= PERSON_TURNS / PERSON_PACE, "{frames}");
        // The app's crank stopped halfway: so does theirs, near it.
        let mut half = Cranking::new(None, None);
        half.asked = 0.5;
        for _ in 0..600 {
            half.go_on(1.0 / 60.0, true);
        }
        assert!((half.turned - 1.5).abs() < 0.02 && !half.done());
    }

    fn facts(job: bool, cargo_loaded: bool, connected: bool) -> Facts {
        Facts { job: job.then(|| "a job".to_owned()), cargo_loaded, connected, at_end: false }
    }

    fn judged(papers: &mut Papers, facts: &Facts) {
        for _ in 0..JUDGED_AFTER {
            papers.update(facts);
        }
    }

    /// A trailer to fetch with the player's own truck: the nota fiscal before it's coupled, the recipient's
    /// signature before it's delivered, each once.
    #[test]
    fn a_job_with_the_players_truck_needs_its_papers() {
        let mut papers = Papers::default();
        let waiting = facts(true, true, false);
        papers.update(&waiting);
        assert_eq!(papers.need(&waiting), Need::None, "not before the job is judged");
        judged(&mut papers, &waiting);
        assert_eq!(papers.need(&waiting), Need::Pickup);
        papers.picked = true;
        assert_eq!(papers.need(&waiting), Need::None, "collected: the trailer may be coupled");
        let hauling = facts(true, true, true);
        papers.update(&hauling);
        assert_eq!(papers.need(&hauling), Need::Delivery);
        papers.signed = true;
        assert_eq!(papers.need(&hauling), Need::None);
        // Delivered: the next job starts anew.
        papers.update(&facts(false, false, false));
        assert_eq!(papers, Papers::default());
    }

    /// A quick job (the company's truck, its loaded trailer coupled as it starts) has no papers.
    #[test]
    fn a_quick_job_has_no_papers() {
        let mut papers = Papers::default();
        let quick = facts(true, true, true);
        judged(&mut papers, &quick);
        assert!(!papers.applies);
        assert_eq!(papers.need(&quick), Need::None);
    }

    /// The player's own trailer, coupled and empty: the nota fiscal before it's loaded.
    #[test]
    fn the_players_own_trailer_needs_the_note_to_load() {
        let mut papers = Papers::default();
        let empty = facts(true, false, true);
        judged(&mut papers, &empty);
        assert_eq!(papers.need(&empty), Need::Load);
        // Loaded all the same: nothing more to ask of the pick-up; the delivery still is signed for.
        let loaded = facts(true, true, true);
        papers.update(&loaded);
        assert_eq!(papers.need(&loaded), Need::Delivery);
    }

    /// Loaded by the game itself, little by little: the nota fiscal is still asked for once loaded, then the
    /// recipient's signature (owner 2026-12-25).
    #[test]
    fn loaded_by_the_game_itself_the_note_is_still_asked() {
        let mut papers = Papers::default();
        let empty = facts(true, false, true);
        judged(&mut papers, &empty);
        papers.dynamic = true;
        let loaded = facts(true, true, true);
        papers.update(&loaded);
        assert_eq!(papers.need(&loaded), Need::Loaded);
        papers.picked = true;
        assert_eq!(papers.need(&loaded), Need::Delivery);
        papers.update(&facts(false, false, false));
        assert!(!papers.dynamic, "the next job starts anew");
    }

    #[test]
    fn hears_the_game_load_by_itself() {
        let says = |what: &str| {
            format!(
                "{what}:<br><color value=FF03B0FA><font face=/font/normal.font>41 %</font><color value=FFECECEC><br \
                 offset=10>Para pular, pressione:<br><color value=FF03B0FA>Enter<color value=FFECECEC>"
            )
        };
        assert!(cargo_progress(&says("Progresso do carregamento")));
        assert!(cargo_progress(&says("Loading progress")));
        assert!(!cargo_progress(&says("Progresso do abastecimento")));
        assert!(!cargo_progress("@@cargo_load@@ <color value=@@clr_sel@@>Enter<color value=@@clr_txt@@>"));
        assert!(!load_prompt(&says("Loading progress")), "its Enter skips the wait, it doesn't load");
    }

    #[test]
    fn the_papers_are_kept_by_the_job() {
        let mut papers = Papers::default();
        let waiting = facts(true, true, false);
        judged(&mut papers, &waiting);
        papers.picked = true;
        let kept = Papers::from_text(&papers.to_text()).unwrap();
        assert_eq!(
            (kept.key.as_str(), kept.judged, kept.applies, kept.picked, kept.signed),
            ("a job", true, true, true, false)
        );
        // The same job in a game loaded again: not asked again; another job: anew.
        let mut again = kept.clone();
        assert!(!again.update(&waiting));
        assert_eq!(again.need(&waiting), Need::None);
        let other = Facts { job: Some("another".into()), ..waiting };
        again.update(&other);
        assert!(!again.judged);
        assert_eq!(Papers::from_text(""), None);
    }

    #[test]
    fn reads_the_players_keys_from_their_controls() {
        let controls = "config_lines[351]: \"mix attach `keyboard.t?0 || long_press(joy.pov1_left?0) | semantical.attach?0`\"\n\
                        config_lines[344]: \"mix activate `keyboard.enter?0 | joy.b1?0 | semantical.activate?0`\"\n\
                        config_lines[9]: \"mix other `keyboard.f7?0 | keyboard.lshift?0 | keyboard.num0?0 | keyboard.numenter?0`\"";
        assert_eq!(keys_of(controls, "attach"), [u32::from(b'T')]);
        assert_eq!(keys_of(controls, "activate"), [0x0d]);
        assert_eq!(keys_of(controls, "other"), [0x76, 0xa0, 0x60, 0x0d]);
        assert_eq!(keys_of(controls, "missing"), Vec::<u32>::new());
    }

    #[test]
    fn parses_wheel_gamepad_and_mouse_attach_bindings() {
        // Real Logitech G29 DirectInput profile binding `keyboard.t` + `joy.b25`
        let wheel_controls = r#"
config_lines[2]: "device joy `di8.'{A4BB4870-EBF8-11F1-8001-444553540000}|{C24F046D-0000-0000-0000-504944564944}'`"
config_lines[351]: "mix attach `keyboard.t?0 | joy.b25?0 | mouse.button_4?0 | semantical.attach?0`"
"#;
        let keys = Keys::from_controls(Some(wheel_controls));
        assert_eq!(keys.attach, vec![KeySpec { vk: u32::from(b'T'), scancode: 0x14 }]);
        assert_eq!(keys.attach_mouse, 1 << 3);
        assert_eq!(keys.attach_joy.len(), 1);
        assert_eq!(keys.attach_joy[0].slot, 0);
        assert_eq!(keys.attach_joy[0].buttons_lo, 1u64 << 24); // b25 -> 0-based index 24
        assert_eq!(
            keys.joy_devices[0].guid_instance.as_deref(),
            Some("a4bb4870-ebf8-11f1-8001-444553540000")
        );
        assert_eq!(
            keys.joy_devices[0].guid_product.as_deref(),
            Some("c24f046d-0000-0000-0000-504944564944")
        );

        // Verify DirectInput lookup matches by GUID and blocks button 24 (`joy.b25`)
        keep_attach(&keys, true);
        let blocked = joy_attach_block_for(
            "a4bb4870-ebf8-11f1-8001-444553540000",
            "c24f046d-0000-0000-0000-504944564944",
        );
        assert_eq!(blocked, Some(([1u64 << 24, 0], [0; 4])));
        assert!(takes_mouse_button(3));
        assert!(!takes_mouse_button(0));
        assert!(blocks_attach());
        keep_none();
        assert!(!blocks_attach());
        assert_eq!(
            joy_attach_block_for(
                "a4bb4870-ebf8-11f1-8001-444553540000",
                "c24f046d-0000-0000-0000-504944564944",
            ),
            None
        );

        // Real XInput gamepad profile binding `long_press(joy.pov1_left?0)`
        let pad_controls = r#"
config_lines[2]: "device joy `xinput.xinput_gamepad_1`"
config_lines[351]: "mix attach `keyboard.numenter?0 || long_press(joy.pov1_left?0) | semantical.attach?0`"
"#;
        let pad_keys = Keys::from_controls(Some(pad_controls));
        assert_eq!(pad_keys.attach, vec![KeySpec { vk: 0x0d, scancode: 0x9c }]);
        assert_eq!(pad_keys.joy_devices[0].xinput_index, Some(0));
        keep_attach(&pad_keys, true);
        assert!(takes_scancode(0x9c));
        assert_eq!(xinput_attach_block_for(0), 0x0004); // XINPUT_GAMEPAD_DPAD_LEFT
        assert_eq!(xinput_attach_block_for(1), 0);
        keep_none();
    }

    fn truck_at(position: [f64; 3], heading: f32) -> Truck {
        Truck {
            position,
            heading,
            speed: 0.0,
            pitch: 0.0,
            roll: 0.0,
            parking_brake: true,
            multiplayer: false,
            head: [-0.7, 1.5, -1.0],
        }
    }

    /// A trailer standing alone: the clerk in front of its nose, out to the driver's side of where the truck backs
    /// in; with the truck parked there, the other side; never on the player.
    #[test]
    fn by_a_lone_trailer_the_clerk_stands_before_its_nose() {
        let trailer =
            Trailer { connected: false, placed: true, position: [100.0, 0.0, 200.0], heading: 0.0, pitch: 0.0, roll: 0.0, hook: None };
        let far = truck_at([300.0, 0.0, 300.0], 0.0);
        let spot = clerk_spot(&trailer, &far, None);
        assert_eq!(in_vehicle(trailer.position, 0.0, spot.at).map(|v| v.round()), [-3.0, -4.0]);
        // Off ahead and outwards.
        let off = in_vehicle(trailer.position, 0.0, spot.off_to);
        assert!(off[0] < -3.0 && off[1] < -4.0);
        // The truck standing right on that spot (not at the trailer): the other side.
        let there = truck_at([97.0, 0.0, 188.0], 0.0);
        let spot = clerk_spot(&trailer, &there, None);
        assert!(in_vehicle(trailer.position, 0.0, spot.at)[0] > 0.0);
        // Nor on the player.
        let spot = clerk_spot(&trailer, &far, Some([97.0, 0.0, 196.0]));
        assert!(apart(spot.at, [97.0, 0.0, 196.0]) > 1.2);
    }

    /// The truck at its trailer (backed up to it, or coupled): the clerk in front of the truck, on the driver's
    /// side, clear of it (owner 2026-11-12: beside the trailer, a wall); on the player, the other side.
    #[test]
    fn with_the_truck_at_the_trailer_the_clerk_stands_in_front_of_it() {
        let trailer =
            Trailer { connected: false, placed: true, position: [100.0, 0.0, 200.0], heading: 0.25, pitch: 0.0, roll: 0.0, hook: None };
        // Turned a quarter, its fifth wheel under the pin: the truck ahead of the trailer.
        let truck =
            truck_at(from_vehicle([100.0, 0.0, 200.0], 0.25, [0.0, -hook_back(&truck_at([0.0; 3], 0.0))]), 0.25);
        let spot = clerk_spot(&trailer, &truck, None);
        let [x, z] = in_vehicle(truck.position, truck.heading, spot.at);
        assert!((x - -FRONT_SIDE).abs() < 0.01, "the driver's side: {x}");
        assert!((z - (f64::from(truck.head[2]) - FRONT_AHEAD)).abs() < 0.01, "ahead of the head: {z}");
        assert!(apart(spot.at, truck.position) > 3.0);
        let off = in_vehicle(truck.position, truck.heading, spot.off_to);
        assert!(off[0] < x && off[1] < z, "off ahead and outwards: {off:?}");
        // Coupled, however far the SDK's points: the same.
        let coupled = Trailer { connected: true, position: [0.0; 3], ..trailer };
        assert!(apart(clerk_spot(&coupled, &truck, None).at, spot.at) < 0.01);
        // The player on that spot: the other side.
        let other = clerk_spot(&trailer, &truck, Some(spot.at));
        assert!(in_vehicle(truck.position, truck.heading, other.at)[0] > 0.0);
    }

    /// The trailer is coupled as the person gets up from the work, not before nor long after.
    #[test]
    fn couples_as_the_person_gets_up() {
        assert!((COUPLING_TIME.as_secs_f32() - person::WORK_UP).abs() < 0.05);
    }

    /// Beside the fifth wheel only, either side, by the truck: not by the tank in front of it, not far out.
    #[test]
    fn the_trailer_is_coupled_by_the_fifth_wheel_only() {
        let truck = truck_at([100.0, 0.0, 200.0], 0.0);
        let hook = hook_back(&truck);
        // Heading 0: the truck's right is the world's +x, its back the world's +z.
        let at = |x: f64, back: f64| [100.0 + x, 0.0, 200.0 + back];
        assert!(by_fifth_wheel(at(-1.6, hook), &truck), "the driver's side");
        assert!(by_fifth_wheel(at(1.6, hook + 0.5), &truck), "the other side, by the axle behind");
        assert!(!by_fifth_wheel(at(-1.6, hook - 1.5), &truck), "by the tank");
        assert!(!by_fifth_wheel(at(-3.0, hook), &truck), "a step out");
        assert!(!by_fifth_wheel(at(0.0, hook), &truck), "under the truck");
        assert!(!by_fifth_wheel(at(-1.6, hook + 3.0), &truck), "by the trailer's legs");
    }

    /// The same worker for a job each time; another at its delivery; the mod's names.
    #[test]
    fn a_job_has_its_clerk() {
        assert_eq!(clerk_of("a job", false), clerk_of("a job", false));
        assert_ne!(clerk_of("a job", false), clerk_of("a job", true));
        assert_eq!(CLERKS.to_vec(), westplay_setup_clerks());
    }

    #[test]
    fn hears_the_game_say_it_can_unload_here() {
        assert!(unload_prompt("@@job_unload@@ <color value=@@clr_sel@@>Enter<color value=@@clr_txt@@>"));
        assert!(!unload_prompt("@@unload_load@@ <color value=@@clr_sel@@>T<color value=@@clr_txt@@>"));
        assert!(!unload_prompt("@@cargo_unloading1@@<br><color value=@@clr_txt@@>@@cargo_unloading2@@"));
        assert!(!unload_prompt("@@job_load@@ <color value=@@clr_sel@@>Enter<color value=@@clr_txt@@>"));
    }

    #[test]
    fn hears_the_game_say_it_can_load_here() {
        assert!(load_prompt("@@cargo_load@@ <color value=@@clr_sel@@>Enter<color value=@@clr_txt@@>"));
        assert!(!load_prompt("@@cargo_load_waiting1@@<br><color value=@@clr_txt@@>@@cargo_load_waiting2@@"));
        assert!(!load_prompt("@@attach_load@@ <color value=@@clr_sel@@>T<color value=@@clr_txt@@>"));
        assert!(!load_prompt("@@unload_load@@ <color value=@@clr_sel@@>Enter<color value=@@clr_txt@@>"));
        assert!(!load_prompt("@@job_offer@@ <color value=@@clr_sel@@>Enter<color value=@@clr_txt@@>"));
    }

    fn westplay_setup_clerks() -> Vec<&'static str> {
        // As `westplay_setup::clerk::CLERKS` names them (the plugin doesn't link the setup crate).
        vec!["wp_clk1", "wp_clk2", "wp_clk3"]
    }

    #[test]
    fn a_place_in_a_vehicle_comes_back_the_same() {
        let (position, heading) = ([10.0, 0.0, -20.0], 0.3);
        let world = from_vehicle(position, heading, [2.0, 5.0]);
        let [x, z] = in_vehicle(position, heading, world);
        assert!((x - 2.0).abs() < 1e-9 && (z - 5.0).abs() < 1e-9);
    }

    #[test]
    fn every_notice_has_its_words() {
        for say in
            [Say::NoteToCouple, Say::Coupled, Say::NotAligned, Say::DeliverySigned, Say::UncoupleOnFoot, Say::Uncoupled]
        {
            for language in ["pt", "es", "en", "ja"] {
                assert!(!say.text(language).is_empty());
            }
        }
        assert_eq!(Say::LeftWithoutNote.text("en"), c"You left without the papers: go back to the clerk to collect them");
        assert_eq!(Say::Coupled.text("pt"), c"Carreta engatada");
        assert_eq!(Say::Uncoupled.text("pt"), c"Carreta desengatada");
    }
}
