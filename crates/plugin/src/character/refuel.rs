//! Refuelling by hand (owner 2026-11-11): at a pump, the game's own "press Enter to refuel" no longer fills the tank
//! from the cab. The player gets out, walks to the truck's tank and holds Enter (or E): the tank fills while it's
//! held, as much as they want, until they let go or it's full (owner 2026-11-20: "not press and it fills up; hold
//! Enter, put in what you want").
//!
//! What it stands on, all of it the game's own: the SDK's telemetry (the fuel in the tank, the tank's size), the
//! player's `activate` key kept from the game (as `freight` keeps it), and the game's `activate` given through the
//! plugin's input device (`commands`), which is what fills the tank.
//!
//! Without a key pressed (owner 2026-11-11: "the game says turn the engine off to refuel as I get to the icon"):
//! what the game says in its corner is read (`notice::Notices::texts`), and its word of fuel there, with the truck
//! standing, is the pump's green icon: the tank's side offers E. It only offers (the player's own key isn't kept
//! from the game on that word alone: a low-fuel warning says fuel too); the tank filling confirms the pump. What
//! the game said is put in the log, to tell its words in every language.
//!
//! Where the pumps are, the app says (`HostBlock::at_pump`: the played map's pumps, each where the game shows its
//! green icon and fills the tank). At one, the player's `activate` key is kept from the game from the first press,
//! and the tank's side offers E. Where the app doesn't know a pump (a map built before pumps were kept, a pump
//! the map doesn't have), it's known by what the game does there: the player presses `activate` in the cab and the
//! fuel rises; from that moment the key is kept from the game (a fraction of a litre went in). Away from a pump
//! `activate` is never given to the game (it sleeps, it takes jobs).

use std::ffi::CString;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::{Duration, Instant};

use windows::Win32::UI::Input::KeyboardAndMouse::{MAPVK_VK_TO_VSC, MapVirtualKeyW, VIRTUAL_KEY};

use super::freight::{apart, in_vehicle};
use super::{Placement, State, notice, really_down};
use crate::hints::Action;
use crate::log;
use crate::telemetry::Truck;

/// The fuel rising between two frames (litres): more than the channel's noise, less than a tank changed whole (a
/// game loaded, another truck).
const RISE: std::ops::Range<f32> = 0.005..40.0;
/// The truck standing (m/s).
const STANDING: f32 = 0.5;
/// How far the truck may move from where the pump filled it before the pump is forgotten (metres).
const PUMP_LEFT: f64 = 5.0;
/// The tank taken as full (of its size).
const FULL: f32 = 0.985;
/// The player's `activate` key counts as theirs for this long after it's let go (the fuel's channel lags a frame).
const KEY_LATELY: Duration = Duration::from_millis(400);
/// Filling: given up if no fuel came in this long; done once none has come for this long.
const NO_FUEL_AFTER: Duration = Duration::from_millis(3000);
const DONE_AFTER: Duration = Duration::from_millis(1200);
/// Slower than the game fills (owner 2026-12-26: "make the filling slower"; the game has no setting for it): this part
/// of its own pace, and no more nor less than this (litres a second). A real lorry pump gives about 2.
const PACE_OF_GAMES: f32 = 0.35;
const PACE: std::ops::RangeInclusive<f32> = 0.8..=3.0;

/// The fuel let in at that pace, the game's key held and let go by turns: the litres owed by the clock against those gone
/// in, the game's own pace measured while the key's held.
#[derive(Clone, Copy, Default)]
struct Flow {
    owed: f32,
    gone_in: f32,
    held_for: f32,
    resting: bool,
    /// As the panel says it: going up evenly.
    shown: f32,
}

impl Flow {
    fn pace(&self) -> f32 {
        if self.held_for < 0.25 {
            return *PACE.end();
        }
        (self.gone_in / self.held_for * PACE_OF_GAMES).clamp(*PACE.start(), *PACE.end())
    }

    /// `dt` seconds on, `risen` litres gone in: whether the key is held now (using default game-relative pace).
    #[cfg(test)]
    fn step(&mut self, dt: f32, risen: f32) -> bool {
        self.step_at(dt, risen, Some(self.pace()))
    }

    /// `dt` seconds on, `risen` litres gone in at a target `pace` (`None` = unthrottled full game speed).
    fn step_at(&mut self, dt: f32, risen: f32, target: Option<f32>) -> bool {
        self.gone_in += risen.max(0.0);
        let Some(pace) = target else {
            self.resting = false;
            return true;
        };
        if self.gone_in <= 0.0 {
            return true;
        }
        if !self.resting {
            self.held_for += dt;
        }
        let pace = pace.clamp(0.5, 20.0);
        self.owed += pace * dt;
        // Turns of half a second or so, not frame by frame.
        let ahead = self.gone_in - self.owed;
        if self.held_for >= 0.25 {
            self.resting = if self.resting { ahead > -0.2 * pace } else { ahead > 0.2 * pace };
        }
        !self.resting
    }

    /// What the panel says, of `really` litres gone in (default pace, for tests).
    #[cfg(test)]
    fn show(&mut self, dt: f32, really: f32, pumping: bool) -> f32 {
        self.show_at(dt, really, pumping, Some(self.pace()))
    }

    /// What the panel says, of `really` litres gone in at `target` L/s (`None` = instant / full game speed).
    fn show_at(&mut self, dt: f32, really: f32, pumping: bool, target: Option<f32>) -> f32 {
        let Some(pace) = target else {
            self.shown = really;
            return self.shown;
        };
        let most = pace.clamp(0.5, 20.0) * if pumping { 1.05 } else { 6.0 };
        self.shown = really.min(self.shown + most * dt);
        self.shown
    }
}
/// The same notice again no sooner than this.
const NOTICE_AGAIN: Duration = Duration::from_millis(2500);
/// Beside the tank, in the truck's own space (metres): how far out to either side, and from how far behind the
/// driver's head; it ends where the fifth wheel's place begins (`freight::by_fifth_wheel`: owner 2026-11-11, "not
/// where the tank is", the two apart so neither is taken for the other).
const TANK_OUT: std::ops::RangeInclusive<f64> = 0.8..=2.1;
/// (From a metre ahead of the driver's eyes: owner 2026-11-11, standing by the cab's step at the pump, E wasn't
/// offered; some trucks have the tank under the door.)
const TANK_FROM_HEAD: f64 = -1.0;
/// The game's notices are read this often (frames), and not for this long after one of the pump's own (they say
/// fuel too).
const NOTICES_EVERY: u32 = 20;
const OWN_NOTICE_FOR: Duration = Duration::from_secs(8);
/// The game's notices put in the log, at most (each once).
const NOTICES_LOGGED: usize = 80;
/// Fuel, as the game's notices say it at a pump, in its languages (lower case, a part of the word).
/// (Not "fuel" alone: the game's low-fuel warning isn't a pump.)
const FUEL_WORDS: [&str; 13] = [
    "abastec",
    "refuel",
    "repost",
    "tanken",
    "betank",
    "carburant",
    "plein",
    "riforn",
    "tankow",
    "zatank",
    "заправ",
    "yakıt",
    "natank",
];

/// Whether a notice of the game's says fuel (`FUEL_WORDS`).
fn says_fuel(text: &str) -> bool {
    let text = text.to_lowercase();
    // The game's notices come as its own keys (owner's log 2026-11-11: "@@trailer_decoupling@@", "@@attach_load@@"),
    // English whatever the language: one of fuel, or of a gas station, that isn't the low-fuel warning; or a
    // notice's picture of one.
    let key = text.contains("@@") || text.starts_with("/material/");
    // (Its pump's panel keys the fuel's price and amount, no "fuel" in it: `@@diesel_price@@`, `@@litres@@`, owner's
    // log 2026-11-15; it stayed on the screen.)
    let priced = text.contains("_price@@") || text.contains("@@litres@@") || text.contains("@@gallons@@");
    let keyed = key
        && (text.contains("fuel") || text.contains("gas_st") || text.contains("gasst") || priced)
        && !text.contains("low");
    keyed || FUEL_WORDS.iter().any(|word| text.contains(word))
}

/// The game's panel at a pump ("press and hold Enter to fill the tank", its price, litres and total): one of its
/// notices, its keys, saying fuel, long; not its "tank full" nor "stop the engine" (those still hold).
pub(super) fn pump_panel(text: &str) -> bool {
    // Its own keys, whatever else it says (owner 2026-11-20: "the notice up there to press Enter still shows").
    let keyed = text.contains("@@refuel_hold@@") || text.contains("@@gas_station_hint@@");
    text.contains("@@")
        && (keyed || (says_fuel(text) && (text.len() > 60 || text.contains(">Enter<"))))
        && !text.contains("tank_full")
        && !text.contains("stop_engine")
}

/// What the pump's panel says instead, filling by hand (its Enter fills no more).
fn panel_words(language: &str) -> &'static str {
    match language {
        "pt" => "Abasteça a pé: desça e pegue a mangueira na bomba",
        "es" => "Reposta a pie: baja y toma la manguera del surtidor",
        _ => "Refuel on foot: get out and take the hose from the pump",
    }
}

/// The key that toggles refuelling mode / interacts on foot: E (as `freight`'s).
const USE_KEY: (u16, u32) = (b'E' as u16, 0x12);
const LITRES_A_GALLON: f32 = 3.785_41;
/// The meter's last reading stays this long after filling.
const METER_AFTER: Duration = Duration::from_secs(6);

/// A notice of the pump's.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Say {
    /// The `activate` key in the cab, at the pump.
    GetOut,
    /// By the tank at a pump without the hose: it's taken at the pump.
    TakeTheHose,
    /// Filled, the hose still in the hand: back to the pump with it, then the attendant comes.
    PutItBack,
    /// The hose in the hand: to the tank with it.
    ToTheTank,
    /// The crosshair on: aim, and the right button.
    AimIt,
    /// Too far from the pump: the hose gone back to it.
    TooFar,
    /// Entered refuelling mode: hold Enter to pump, press E to exit.
    EnteredMode,
    /// E by the tank, the engine running.
    EngineOff,
    /// Enter in refuelling mode, and no fuel came.
    NoFuel,
    /// E by the tank, the tank already full.
    AlreadyFull,
    /// Stopped by the player: how much went in (litres).
    Filled(f32),
    /// The tank full: how much went in (litres).
    Full(f32),
    /// The fuel filled is owed: to the attendant (the total, the pump's money).
    PayAttendant(f32),
    /// Back in the cab, the fuel still owed.
    StillOwed(f32),
    /// The bill paid (the pump's money).
    Paid(f32),
    /// The truck gone from the pump, the bill unpaid.
    LeftUnpaid,
}

impl Say {
    fn icon(self) -> i32 {
        match self {
            Say::EnteredMode | Say::Filled(_) | Say::Full(_) | Say::Paid(_) | Say::TakeTheHose | Say::PutItBack | Say::ToTheTank | Say::AimIt => {
                notice::ANNOUNCEMENT
            }
            _ => notice::ALERT,
        }
    }

    /// In the game's language (two letters), English if not one of these; the fuel in gallons in the American
    /// game.
    fn text(self, language: &str, gallons: bool) -> CString {
        let amount = |litres: f32| {
            let (amount, unit) = match (gallons, language) {
                (true, "pt") => (litres / LITRES_A_GALLON, "gal\u{f5}es"),
                (true, "es") => (litres / LITRES_A_GALLON, "galones"),
                (true, _) => (litres / LITRES_A_GALLON, "gallons"),
                (false, "pt" | "es") => (litres, "litros"),
                (false, _) => (litres, "litres"),
            };
            format!("{} {unit}", amount.round().max(0.0) as u32)
        };
        let money = |total: f32| {
            let sign = crate::fuel_meter::money_sign(language, gallons);
            let number = format!("{total:.2}");
            let number = if matches!(language, "pt" | "es") { number.replace('.', ",") } else { number };
            format!("{sign} {number}")
        };
        let text = match (language, self) {
            ("pt", Say::PayAttendant(total)) => {
                format!("Pague {} ao frentista: ele está na frente do caminhão, aperte E perto dele", money(total))
            }
            ("es", Say::PayAttendant(total)) => {
                format!("Paga {} al empleado: está delante del camión, pulsa E junto a él", money(total))
            }
            (_, Say::PayAttendant(total)) => {
                format!("Pay {} to the attendant: they're in front of the truck, press E by them", money(total))
            }
            ("pt", Say::StillOwed(total)) => format!("Você ainda não pagou o frentista: {}", money(total)),
            ("es", Say::StillOwed(total)) => format!("Aún no pagaste al empleado: {}", money(total)),
            (_, Say::StillOwed(total)) => format!("You haven't paid the attendant yet: {}", money(total)),
            ("pt", Say::TakeTheHose) => "Pegue a mangueira na bomba: aperte Enter perto dela".to_owned(),
            ("es", Say::TakeTheHose) => "Toma la manguera del surtidor: pulsa Enter junto a él".to_owned(),
            (_, Say::TakeTheHose) => "Take the hose from the pump: press Enter by it".to_owned(),
            ("pt", Say::PutItBack) => "Devolva a mangueira: aperte Enter perto da bomba".to_owned(),
            ("es", Say::PutItBack) => "Devuelve la manguera: pulsa Enter junto al surtidor".to_owned(),
            (_, Say::PutItBack) => "Put the hose back: press Enter by the pump".to_owned(),
            ("pt", Say::ToTheTank) => "Leve a mangueira até o tanque e aperte E para mirar".to_owned(),
            ("es", Say::ToTheTank) => "Lleva la manguera al depósito y pulsa E para apuntar".to_owned(),
            (_, Say::ToTheTank) => "Take the hose to the tank and press E to aim".to_owned(),
            ("pt", Say::AimIt) => "Mire no tanque e clique com o botão direito para encaixar o bico".to_owned(),
            ("es", Say::AimIt) => "Apunta al depósito y haz clic derecho para meter la boquilla".to_owned(),
            (_, Say::AimIt) => "Aim at the tank and right-click to put the nozzle in".to_owned(),
            ("pt", Say::TooFar) => "A mangueira não chega até aí: voltou para a bomba".to_owned(),
            ("es", Say::TooFar) => "La manguera no llega hasta ahí: volvió al surtidor".to_owned(),
            (_, Say::TooFar) => "The hose doesn't reach that far: it's back at the pump".to_owned(),
            ("pt", Say::EnteredMode) => {
                "Bico encaixado: segure o botão esquerdo do mouse para abastecer · aperte E para tirar".to_owned()
            }
            ("es", Say::EnteredMode) => {
                "Boquilla puesta: mantén el botón izquierdo del ratón para repostar · pulsa E para sacarla".to_owned()
            }
            (_, Say::EnteredMode) => "Nozzle in: hold the left mouse button to pump · press E to take it out".to_owned(),
            ("pt", Say::Paid(total)) => format!("Pago: {}", money(total)),
            ("es", Say::Paid(total)) => format!("Pagado: {}", money(total)),
            (_, Say::Paid(total)) => format!("Paid: {}", money(total)),
            ("pt", Say::LeftUnpaid) => "Você saiu sem pagar o abastecimento!".to_owned(),
            ("es", Say::LeftUnpaid) => "¡Te fuiste sin pagar el combustible!".to_owned(),
            (_, Say::LeftUnpaid) => "You left without paying for the fuel!".to_owned(),
            ("pt", Say::GetOut) => "Desça do caminhão e pegue a mangueira na bomba".to_owned(),
            ("pt", Say::EngineOff) => "Desligue o motor para abastecer".to_owned(),
            ("es", Say::EngineOff) => "Apaga el motor para repostar".to_owned(),
            (_, Say::EngineOff) => "Turn the engine off to refuel".to_owned(),
            ("pt", Say::AlreadyFull) => "O tanque já está cheio".to_owned(),
            ("es", Say::AlreadyFull) => "El depósito ya está lleno".to_owned(),
            (_, Say::AlreadyFull) => "The tank is already full".to_owned(),
            ("pt", Say::NoFuel) => "A bomba n\u{e3}o abasteceu: ande um pouco com o caminh\u{e3}o e pare de novo nela".to_owned(),
            ("pt", Say::Filled(litres)) => format!("Abastecido: {}", amount(litres)),
            ("pt", Say::Full(litres)) => format!("Tanque cheio: {}", amount(litres)),
            ("es", Say::GetOut) => "Baja del camión y toma la manguera del surtidor".to_owned(),
            ("es", Say::NoFuel) => {
                "El surtidor no repost\u{f3}: para el cami\u{f3}n en el lugar de repostar".to_owned()
            }
            ("es", Say::Filled(litres)) => format!("Repostado: {}", amount(litres)),
            ("es", Say::Full(litres)) => format!("Dep\u{f3}sito lleno: {}", amount(litres)),
            (_, Say::GetOut) => "Get out and take the hose from the pump".to_owned(),
            (_, Say::NoFuel) => "The pump gave no fuel: move the truck a little and stop by it again".to_owned(),
            (_, Say::Filled(litres)) => format!("Refuelled: {}", amount(litres)),
            (_, Say::Full(litres)) => format!("Tank full: {}", amount(litres)),
        };
        CString::new(text).unwrap_or_default()
    }
}

/// Whether a rise of the fuel between two frames is a pump's (`RISE`).
fn pumped(before: f32, now: f32) -> bool {
    before > 0.0 && RISE.contains(&(now - before))
}

/// Whether the tank is full (its size unknown: never, the pump says when).
fn full(fuel: f32, capacity: f32) -> bool {
    capacity > 0.0 && fuel >= capacity * FULL
}

/// Whether the player (a place in the world) stands beside the truck's tank: either side, behind the cab's doors.
fn by_tank(player: [f64; 3], truck: &Truck) -> bool {
    let [x, z] = in_vehicle(truck.position, truck.heading, player);
    let from = f64::from(truck.head[2]) + TANK_FROM_HEAD;
    let to = super::freight::hook_back(truck) - super::freight::BEFORE_HOOK;
    TANK_OUT.contains(&x.abs()) && z >= from && z < to
}

/// An active 2-stage refuelling session (entered with E, pumped by holding Enter, exited with E).
struct RefuelSession {
    /// The fuel as the player entered refuelling mode (litres).
    start_fuel: f32,
    /// Whether Enter is currently held and pumping fuel.
    pumping: bool,
    /// Whether any fuel actually entered the tank during this session.
    ever_rose: bool,
    /// When the current continuous pump hold began (for `NO_FUEL_AFTER` and rate limiting).
    pump_started: Option<Instant>,
    /// How the fuel's let in, and when the panel was last told.
    flow: Flow,
    shown_at: Instant,
    /// Whether `ACTIVATE` is currently being held to the game for rate-limited pulsing.
    activate_sent: bool,
    /// Accumulated time spent actively demanding fuel (`activate_sent`) without fuel rising.
    no_rise_for: Duration,
    /// Timestamp of the previous frame while pumping (for `no_rise_for`).
    last_tick: Instant,
    /// When fuel last rose during the current pump hold (for `DONE_AFTER`).
    pump_rose: Option<Instant>,
    /// Tank reached full during this session (stays calmly in mode until player presses E).
    full_reached: bool,
    /// Brief initial `ACTIVATE` pulse on entering refuelling mode to read this station's live
    /// fuel price before the player holds Enter.
    price_probe_until: Option<Instant>,
}

pub(super) struct Refuel {
    /// The player's `activate` keys (virtual keys).
    keys: Vec<u32>,
    /// Where the truck stood as the game's pump filled it.
    pump: Option<[f64; 3]>,
    last_fuel: f32,
    /// When the player's `activate` key was last down.
    key_down: Option<Instant>,
    session: Option<RefuelSession>,
    /// What E does now, on foot (the key hints bar's), and Enter by the pump.
    offer: Option<Action>,
    offer_pump: Option<Action>,
    /// Where the pump is, since when it's been looked for, and whether its hose can be taken now.
    spot: Option<Spot>,
    looking: Option<Instant>,
    /// The rays' pump, till one is seen; since when the player's been by it with none seen; the one seen last look.
    guess: Option<Spot>,
    /// Whether the rays did meet something there.
    guess_met: bool,
    by_guess: Option<Instant>,
    seen_once: Option<[f64; 2]>,
    pump_offered: bool,
    /// The hose, taken.
    carry: Option<Carry>,
    was_right: AtomicBool,
    was_use: AtomicBool,
    was_activate: AtomicBool,
    said: Option<(Say, Instant)>,
    /// The game's notices: frames since they were last read, whether one said fuel then, and those already in
    /// the log.
    notices_in: u32,
    game_says_fuel: bool,
    game_says_wash: bool,
    /// Latched truck position when a gas-station / garage / workshop notice was seen (stays active across the yard up to 25 m).
    wash_site_pos: Option<[f64; 3]>,
    logged: Vec<String>,
    /// Whether the player stood by the tank last frame (for the log).
    was_by_tank: bool,
    /// Whether the pump's panel was reworded yet (for the log).
    panel_reworded: bool,
    /// The meter's last reading after filling, held until then (`fuel_meter`).
    meter_until: Option<(Instant, f32)>,
    /// The fuel filled, still to pay at the pump's attendant (owner 2026-11-12: "go to the attendant and pay, on
    /// the phone").
    bill: Option<Bill>,
    /// Filled with the hose not back at the pump yet (litres): billed once it is (owner 2026-12-26: "the attendant
    /// already came and the balloon to give it back was gone"), and when to say to take it back.
    unbilled: f32,
    say_back_at: Option<Instant>,
    /// The last bill's number.
    bills: u32,
    /// The attendant walking away once paid (owner 2026-11-12: "they just vanish; a little walk away"): where,
    /// which way, since when.
    leaving: Option<(super::person::Person, [f64; 3], f32, Instant, Instant)>,
    /// When to say the bill is to pay at the attendant: a moment after the filling ends, the game's own "tank
    /// full" said first (owner 2026-11-12: the notice to pay wasn't seen).
    say_pay_at: Option<Instant>,
    /// Whether the player was on foot last frame (back in the cab with the fuel owed: said so).
    was_on_foot: bool,
}

/// The fuel filled by hand, to pay: how much (litres), the pump's price for one of the game's unit and the total
/// (in the money its panel showed), where the truck stood, and the attendant who takes it.
struct Bill {
    id: u32,
    litres: f32,
    price: f32,
    total: f32,
    truck_at: [f64; 3],
    attendant: Option<super::person::Person>,
    attendant_at: [f64; 3],
    attendant_yaw: f32,
    /// Shown on the phone to pay now (`PluginBlock::fuel_bill`).
    asked: bool,
    last: Instant,
}

/// E pays within this of the attendant (metres along the ground; they stand in front of the truck, as the cargo's
/// clerk does: `freight::FRONT_AHEAD`). With no attendant (the game's people not found), E pays within this of where
/// the truck filled.
const PAY_WITHIN: f64 = 1.9;
const PAY_WITHOUT_ATTENDANT: f64 = 8.0;
/// The truck this far from where it filled, the bill unpaid: left without paying (metres).
const BILL_LEFT: f64 = 25.0;
/// The least filled that's a bill (litres).
const BILL_LEAST: f32 = 0.5;
/// The notice to pay, this long after the filling ends.
const SAY_PAY_AFTER: Duration = Duration::from_millis(3500);
/// And again this often while it's owed, the player not by the attendant.
const SAY_PAY_AGAIN: Duration = Duration::from_secs(30);
/// The pump's attendant: one of the game's workers in WestPlay's mod (`westplay_setup::clerk`, its service man
/// first), else the game's own worker or man standing.
const ATTENDANT: [&str; 3] = ["wp_clk3_idle", "work_idle", "m_idle01"];
/// And walking away (the clerk's walk, or the game's man's).
const ATTENDANT_WALKS: [&str; 2] = ["wp_clk3_walk", "n_ca_man_wlk"];

/// The bill as the phone shows it (`PluginBlock::fuel_bill`), or none.
fn ask_bill(bill: Option<&Bill>, gallons: bool) {
    let Some(bridge) = crate::bridge::get() else { return };
    let shown = bill.map_or_else(westplay_shared::FuelBill::default, |bill| westplay_shared::FuelBill {
        id: bill.id,
        gallons: u32::from(gallons),
        amount: if gallons { bill.litres / LITRES_A_GALLON } else { bill.litres },
        price: bill.price,
        total: bill.total,
        sign: westplay_shared::FixedStr::new(crate::fuel_meter::money_sign(notice::language(), gallons)),
    });
    bridge.plugin.fuel_bill.write(&shown);
}

/// What's owed now, for the app (`PluginBlock::fuel_owed`): written only when it changes.
fn owe(bill: Option<&Bill>, gallons: bool) {
    let Some(bridge) = crate::bridge::get() else { return };
    let owed = bill.map_or_else(westplay_shared::FuelBill::default, |bill| westplay_shared::FuelBill {
        id: bill.id,
        gallons: u32::from(gallons),
        amount: if gallons { bill.litres / LITRES_A_GALLON } else { bill.litres },
        price: bill.price,
        total: bill.total,
        sign: westplay_shared::FixedStr::new(crate::fuel_meter::money_sign(notice::language(), gallons)),
    });
    if bridge.plugin.fuel_owed.read() != Some(owed) {
        bridge.plugin.fuel_owed.write(&owed);
    }
}

/// The bill let go (paid, left unpaid, or the plugin done with it): the attendant gone, the phone told.
fn close_bill(state: &mut State) {
    // One walking away, gone too, when the plugin's done with the pump (not once paid: it's just begun).
    close_bill_only(state);
}

/// [`close_bill`], and the attendant walking away gone too (the plugin done with the pump).
fn let_go(state: &mut State) {
    close_bill_only(state);
    if let Some((walker, ..)) = state.refuel.as_mut().and_then(|refuel| refuel.leaving.take())
        && let Some(Some(game)) = &state.game
        && let Some(people) = game.people.as_ref()
    {
        // SAFETY: on the game's main thread, the walker as `show_other` made them.
        unsafe { super::person::hide_other(people, walker) };
    }
}

fn close_bill_only(state: &mut State) {
    crate::fuel_bubble::set(None);
    let Some(bill) = state.refuel.as_mut().and_then(|refuel| refuel.bill.take()) else { return };
    owe(None, false);
    if bill.asked {
        ask_bill(None, false);
    }
    if let Some(attendant) = bill.attendant
        && let Some(Some(game)) = &state.game
        && let Some(people) = game.people.as_ref()
    {
        // SAFETY: on the game's main thread, the attendant as `show_other` made them.
        unsafe { super::person::hide_other(people, attendant) };
    }
}

/// The player's `activate` keys kept from the game now (0: none), and E while on foot (read by the keyboard hooks,
/// any thread).
static KEPT: [AtomicU32; 2] = [AtomicU32::new(0), AtomicU32::new(0)];
static USE_KEPT: AtomicBool = AtomicBool::new(false);

fn keep(keys: &[u32], kept: bool) {
    for (i, slot) in KEPT.iter().enumerate() {
        slot.store(if kept { keys.get(i).copied().unwrap_or(0) } else { 0 }, Ordering::Release);
    }
}

/// Whether the game is kept from `key` (a virtual key) by the pump.
pub(super) fn takes(key: u32) -> bool {
    key != 0
        && (KEPT.iter().any(|kept| kept.load(Ordering::Acquire) == key)
            || (USE_KEPT.load(Ordering::Acquire) && key == u32::from(super::virtual_key(USE_KEY))))
}

/// The same for DirectInput's keyboard (a scan code).
pub(super) fn takes_scancode(scancode: u32) -> bool {
    if scancode == 0 {
        return false;
    }
    (USE_KEPT.load(Ordering::Acquire) && scancode == USE_KEY.1)
        || KEPT.iter().any(|kept| {
            let key = kept.load(Ordering::Acquire);
            // SAFETY: a plain query, no pointers.
            key != 0 && unsafe { MapVirtualKeyW(key, MAPVK_VK_TO_VSC) } == scancode
        })
}

/// Whether the tank can be filled where the truck stands, as the last frame saw: on a pump's green icon (the
/// app's word, or the game's own pump having filled it at the player's key), the tank not full.
static CAN_FILL: AtomicBool = AtomicBool::new(false);
static AT_WASH_NOTICE: AtomicBool = AtomicBool::new(false);

/// Whether the game's own on-screen notices confirm the truck is standing at a fuel pump, garage, or workshop
/// (works on encrypted mod maps where `places.json`/`pumps.json` cannot be exported).
pub fn at_wash_notice() -> bool {
    AT_WASH_NOTICE.load(Ordering::Acquire)
}

fn says_garage_or_service(text: &str) -> bool {
    let lower = text.to_lowercase();
    [
        "garage",
        "garagem",
        "oficina",
        "service",
        "repair",
        "repar",
        "manuten",
        "taller",
        "werkstatt",
        "warsztat",
        "servis",
        "serwis",
        "/material/ui/hud/service",
        "/material/ui/hud/garage",
    ]
    .iter()
    .any(|w| lower.contains(w))
}

/// Whether E at `player`'s place fills the tank now: beside it, at a pump. Only there; anywhere else that place
/// is the trailer's (`freight` couples and uncouples there).
pub(super) fn fills(player: [f64; 3], truck: &Truck) -> bool {
    CAN_FILL.load(Ordering::Acquire) && by_tank(player, truck)
}

/// Whether the truck stands at a pump, as far as is known (`shop`).
pub(super) fn at_a_pump() -> bool {
    CAN_FILL.load(Ordering::Acquire)
}

/// Whether the player has the pump's hose (in the hand or in the tank), whether in the hand, and whether they may take
/// it soon (on foot at a pump: the person holding it made ready, `person`).
static HANDS_FULL: AtomicBool = AtomicBool::new(false);
static IN_HAND: AtomicBool = AtomicBool::new(false);
static HOSE_SOON: AtomicBool = AtomicBool::new(false);

pub(super) fn hands_full() -> bool {
    HANDS_FULL.load(Ordering::Acquire)
}
pub(super) fn in_hand() -> bool {
    IN_HAND.load(Ordering::Acquire)
}
pub(super) fn hose_soon() -> bool {
    HOSE_SOON.load(Ordering::Acquire)
}

fn say_hands(refuel: Option<&Refuel>, soon: bool) {
    let carry = refuel.and_then(|refuel| refuel.carry.as_ref());
    HANDS_FULL.store(carry.is_some(), Ordering::Release);
    // In the tank as well: the hand stays on it (owner 2026-12-26).
    IN_HAND.store(carry.is_some(), Ordering::Release);
    let stand = carry.and_then(|carry| carry.inserted).map(|(at, yaw)| stand_for(at, yaw));
    *super::TANK_STAND.lock().unwrap_or_else(|e| e.into_inner()) = stand;
    HOSE_SOON.store(carry.is_some() || soon, Ordering::Release);
}

/// The actual spout tip in the space of the person holding it standing (right, up, back), measured directly from
/// `wb_nozzle.pmg` skinned with `fuel.pma` frame 0 (`[+0.2243, 0.9563, -0.5566]`).
const HELD_TIP: [f64; 3] = [0.224, 0.956, -0.557];

/// Where the person stands for the spout in their hand to be at `at`, facing `yaw`.
fn stand_for(at: [f64; 3], yaw: f32) -> super::TankStand {
    let (s, c) = f64::from(yaw).sin_cos();
    let [right, _, back] = HELD_TIP;
    super::TankStand { feet: [at[0] - right * c - back * s, at[2] - back * c + right * s], yaw }
}

/// Where the pump is (owner 2026-12-26: "not exactly the right place of the pump, but that way"), found by rays out from
/// the truck's sides: its face, on the ground, and the way from it to the truck.
struct Spot {
    truck: [f64; 3],
    at: [f64; 3],
    out: f32,
    /// A place on the truck's side that faces it.
    side: [f64; 3],
    /// How high the ground is from it to the truck, every `pump_eye::RISE_STEP` (none seen: level).
    rise: std::sync::Arc<Vec<f32>>,
    /// Seen in the picture, not only guessed.
    seen: bool,
    /// The player's own mark (`pump_marks`).
    mark: Option<[f64; 3]>,
}

/// The place of a pump whose island ends `out` to the truck's `side`, `back` behind the truck's place.
fn spot_at(truck: &Truck, side: f64, out: f64, back: f64) -> Spot {
    let place = |x: f64| super::freight::from_vehicle(truck.position, truck.heading, [side * x, back]);
    let ([x, _, z], [tx, _, tz]) = (place(out + PUMP_INSIDE), place(0.0));
    let at = [x, super::freight::truck_ground(truck), z];
    Spot {
        truck: truck.position,
        at,
        out: super::heading_of(tx - x, tz - z),
        side: place(TRUCK_SIDE),
        rise: Default::default(),
        seen: false,
        mark: None,
    }
}

/// The pump where the player marked it.
fn marked_spot(truck: &Truck, mark: [f64; 3]) -> Spot {
    let [side, back] = in_vehicle(truck.position, truck.heading, mark);
    Spot { seen: true, mark: Some(mark), ..spot_at(truck, side.signum(), side.abs() - PUMP_INSIDE, back) }
}

/// The key that marks the pump, and how to, where it's only taken from the marks.
///
/// # Safety
/// On the game's main thread.
unsafe fn marks(state: &State, player: Option<[f64; 3]>, truck: &Truck) {
    let pressed = super::pump_marks::pressed();
    let busy = state.refuel.as_ref().is_some_and(|refuel| refuel.carry.is_some() || refuel.session.is_some());
    let Some(player) = player.filter(|_| !busy) else { return };
    let at_pump = at_a_pump();
    let words = if pressed {
        let feet = [player[0], player[1] - super::EYE_HEIGHT, player[2]];
        let at = super::pump_marks::ahead(feet, crate::name_tags::looking().map(|(_, look)| look));
        let by_truck = super::pump_marks::by_truck(truck, at);
        let there = (at_pump && by_truck).then(|| super::pump_marks::toggle(at));
        match (notice::language(), at_pump, there) {
            ("pt", false, _) => "Pare o caminh\u{e3}o na bomba antes de marcar",
            ("es", false, _) => "Para el cami\u{f3}n en el surtidor antes de marcarlo",
            (_, false, _) => "Stop the truck at the pump before marking it",
            ("pt", _, None) => "Marque uma bomba ao lado do caminh\u{e3}o",
            ("es", _, None) => "Marca un surtidor junto al cami\u{f3}n",
            (_, _, None) => "Mark a pump beside the truck",
            ("pt", _, Some(true)) => "Bomba marcada aqui: aperte Enter para pegar a mangueira",
            ("es", _, Some(true)) => "Surtidor marcado aqu\u{ed}: pulsa Enter para tomar la manguera",
            (_, _, Some(true)) => "Pump marked here: press Enter to take the hose",
            ("pt", _, Some(false)) => "Marca da bomba apagada",
            ("es", _, Some(false)) => "Marca del surtidor borrada",
            (_, _, Some(false)) => "Pump mark removed",
        }
        .to_owned()
    } else if at_pump
        && !crate::needs::pumps_found()
        && super::pump_marks::near(truck).is_none()
        && let Some(key) = super::shop::mark_key(westplay_shared::Keybind::Pump)
        && super::pump_marks::to_tell(truck)
    {
        match notice::language() {
            "pt" => format!("V\u{e1} at\u{e9} a bomba, olhe para ela e aperte {key} para marcar"),
            "es" => format!("Ve al surtidor, m\u{ed}ralo y pulsa {key} para marcarlo"),
            _ => format!("Go to the pump, look at it and press {key} to mark it"),
        }
    } else {
        return;
    };
    // SAFETY: this function's contract.
    unsafe { super::shop::tell(state, &words) };
}

/// The game's wall round a pump is its island's edge, all along (the owner's photos, 2026-12-26: the hose came out at
/// the edge, by a low box): the pump stands this far in from it. And the truck's side, with its wheels.
const PUMP_INSIDE: f64 = 0.45;
const TRUCK_SIDE: f64 = 1.28;
/// The pump the player's at, among those seen (`pump_eye`, in the truck's space): the nearest one; once one is known,
/// another only when the player has plainly gone over to it, so it and its balloon keep still.
fn seen_pump(found: &[[f32; 2]], player: [f64; 2], known: Option<[f64; 2]>) -> Option<[f64; 2]> {
    let far = |p: [f64; 2]| (p[0] - player[0]).hypot(p[1] - player[1]);
    let nearest = found.iter().map(|p| p.map(f64::from)).min_by(|a, b| far(*a).total_cmp(&far(*b)))?;
    let better = match known {
        Some(known) => {
            let apart = (nearest[0] - known[0]).hypot(nearest[1] - known[1]);
            apart > 1.2 && far(nearest) < 3.0 && far(nearest) < far(known) - 0.8
        }
        None => far(nearest) < SEEN_WITHIN,
    };
    better.then_some(nearest)
}
/// A pump seen this near the player is taken for the one; none seen for this long beside the one guessed, that one.
const SEEN_WITHIN: f64 = 9.0;
const GUESS_AFTER: Duration = Duration::from_secs(4);
/// (the rays having met something there: the pump may be out of sight, behind the truck)
const MET_AFTER: Duration = Duration::from_secs(2);
/// Seen this near where the rays met something, it's that, island or not.
const NEAR_THE_RAYS: f64 = 1.2;

/// The rays: from this far out from the truck's middle, this far, this high over the ground, so many along each side.
const PUMP_FROM: f64 = 1.7;
const PUMP_TO: f64 = 6.5;
/// (low, and over the low things by a pump)
const PUMP_HIGH: [f64; 2] = [1.0, 1.75];
const PUMP_ALONG: usize = 7;
/// None met: the pump taken to be this far out, by the driver.
const PUMP_GUESS: f64 = 3.2;
/// No answer from the rays after this long: the guess.
const PUMP_WAIT: Duration = Duration::from_secs(2);

/// Each ray's side of the truck and how far behind its place it goes.
fn pump_lanes(truck: &Truck) -> Vec<[f64; 2]> {
    let from = f64::from(truck.head[2]) + TANK_FROM_HEAD;
    let to = super::freight::hook_back(truck) + 0.5;
    let lane = |k: usize| from + (to - from) * k as f64 / (PUMP_ALONG - 1) as f64;
    // The driver's side first.
    let driver = if truck.head[0] > 0.0 { 1.0 } else { -1.0 };
    [driver, -driver].into_iter().flat_map(|side| (0..PUMP_ALONG).map(move |k| [side, lane(k)])).collect()
}

fn pump_rays(truck: &Truck) -> Vec<([f64; 3], [f64; 3])> {
    let ground = super::freight::truck_ground(truck);
    let at = |high: f64, side: f64, out: f64, back: f64| {
        let [x, _, z] = super::freight::from_vehicle(truck.position, truck.heading, [side * out, back]);
        [x, ground + high, z]
    };
    let lanes = pump_lanes(truck);
    let rays = |high: f64| {
        let ray = move |&[side, back]: &[f64; 2]| (at(high, side, PUMP_FROM, back), at(high, side, PUMP_TO, back));
        lanes.iter().map(ray).collect::<Vec<_>>()
    };
    PUMP_HIGH.into_iter().flat_map(rays).collect()
}

/// The pump from the rays' answer: the nearest thing met, a tall one if there's any, its middle; none, the guess.
fn pump_spot(truck: &Truck, hits: &[Option<f32>]) -> (Spot, bool) {
    let lanes = pump_lanes(truck);
    let middle = |hits: &[Option<f32>]| {
        let met = lanes.iter().zip(hits);
        let met: Vec<_> = met.filter_map(|(l, d)| d.filter(|d| *d > 0.1).map(|d| (*l, f64::from(d)))).collect();
        let nearest = met.iter().copied().min_by(|a, b| a.1.total_cmp(&b.1))?;
        // As near as it, on its side: one long thing, or several in a row.
        let row: Vec<_> = met.into_iter().filter(|(l, d)| l[0] == nearest.0[0] && d - nearest.1 < 0.3).collect();
        Some(row[row.len() / 2])
    };
    let (low, tall) = hits.split_at(lanes.len().min(hits.len()));
    let met = middle(tall).or_else(|| middle(low));
    let ([side, back], out) = match met {
        Some((lane, d)) => (lane, PUMP_FROM + d),
        None => ([lanes[0][0], f64::from(truck.head[2]) + 1.0], PUMP_GUESS - PUMP_INSIDE),
    };
    (spot_at(truck, side, out, back), met.is_some())
}

/// The hose taken from the pump: whether the crosshair is on, where it points on the tank, and the nozzle in it there.
#[derive(Default)]
struct Carry {
    aiming: bool,
    aimed: Option<([f64; 3], f32)>,
    inserted: Option<([f64; 3], f32)>,
    /// Fuel going in now.
    pumping: bool,
}

/// Enter takes the hose within this of the pump (metres along the ground), its balloon seen from this far.
const TAKE_WITHIN: f64 = 2.5;
const BALLOON_WITHIN: f64 = 20.0;
/// The hose lets the player go no farther than this from the pump: past it, it's back there.
const HOSE_REACH: f64 = 10.2;
/// The tank's side, out from the truck's middle, how high over the ground it can be filled, and the arm's reach (metres).
const TANK_FACE: f64 = 1.18;
const TANK_HIGH: std::ops::RangeInclusive<f64> = 0.35..=1.45;
const ARM: f64 = 1.75;
/// The spout's tip inside the tank filler opening, out from the truck's middle (`4 cm` inside `TANK_FACE`, fallback
/// when the live crosshair depth sample isn't available).
const TANK_IN: f64 = 1.14;
/// Inward clamp for depth-sampled tank caps (metres from truck centerline): lets the spout tip reach right into
/// top-deck caps (~0.80..1.05 m on European trucks) while keeping the character's feet (`in_side + 0.557 m >= 1.34 m`)
/// safely clear of the truck side (`TRUCK_SIDE = 1.28 m`) so the body never clips into the tank.
const TANK_CAP_MIN_IN: f64 = 0.78;
const TANK_CAP_MAX_OUT: f64 = 1.30;

/// Where the player's look (from `eye`, along `look`) meets the tank: prefers the exact 3D depth-buffer point under
/// the crosshair (`pump_eye::aim_hit`) so the nozzle lands right on the aimed tank cap (including top-deck caps),
/// falling back to the tank-side plane if depth is unavailable.
fn aimed_at(player: [f64; 3], (eye, look): ([f64; 3], [f64; 3]), truck: &Truck) -> Option<([f64; 3], f32)> {
    aimed_at_with_hit(player, (eye, look), truck, crate::pump_eye::aim_hit())
}

fn aimed_at_with_hit(
    player: [f64; 3],
    (eye, look): ([f64; 3], [f64; 3]),
    truck: &Truck,
    depth_hit: Option<[f64; 3]>,
) -> Option<([f64; 3], f32)> {
    let [player_side, player_back] = in_vehicle(truck.position, truck.heading, player);
    let side = player_side.signum();
    let ground = super::freight::truck_ground(truck);
    let from = f64::from(truck.head[2]) + TANK_FROM_HEAD;
    let to = super::freight::hook_back(truck) - super::freight::BEFORE_HOOK;

    if let Some(hit) = depth_hit {
        let [hit_side, hit_back] = in_vehicle(truck.position, truck.heading, hit);
        let hit_high = hit[1] - ground;
        let hit_out = hit_side * side;
        let on_tank = (0.50..=1.35).contains(&hit_out)
            && (from..to).contains(&hit_back)
            && (0.35..=1.55).contains(&hit_high)
            && (player_side - hit_side).hypot(hit_back - player_back) <= ARM;
        if on_tank {
            let clamped_out = hit_out.clamp(TANK_CAP_MIN_IN, TANK_CAP_MAX_OUT);
            let [wx, _, wz] = super::freight::from_vehicle(truck.position, truck.heading, [side * clamped_out, hit_back]);
            return Some(([wx, ground + hit_high.clamp(0.55, 1.35), wz], toward_truck(side, truck)));
        }
    }

    let [x, z] = in_vehicle(truck.position, truck.heading, eye);
    let [dx, dz] = in_vehicle([0.0; 3], truck.heading, look);
    if dx * side > -0.05 {
        return None;
    }
    let far = (side * TANK_FACE - x) / dx;
    let (back, high) = (z + dz * far, eye[1] + look[1] * far);
    let on_it = far > 0.0
        && (from..to).contains(&back)
        && TANK_HIGH.contains(&(high - ground))
        && (player_side.abs() - TANK_FACE).hypot(back - player_back) <= ARM;
    on_it.then(|| {
        // Fallback when depth hit is unavailable: side plane along the tank.
        let [wx, _, wz] = super::freight::from_vehicle(truck.position, truck.heading, [side * TANK_IN, back]);
        ([wx, ground + HELD_TIP[1], wz], toward_truck(side, truck))
    })
}

/// Square into the truck from its `side`.
fn toward_truck(side: f64, truck: &Truck) -> f32 {
    let turn = f64::from(truck.heading) * std::f64::consts::TAU;
    super::heading_of(-turn.cos() * side, turn.sin() * side)
}

/// The hose for this frame's picture (`super::nozzle_frame`): the pump's place on the ground, the way out of it, and the
/// nozzle in the tank (its place, the way it points) if it is.
pub(super) struct HoseNow {
    pub(super) pump: [f64; 3],
    pub(super) out: f32,
    pub(super) truck_side: [f64; 3],
    pub(super) rise: std::sync::Arc<Vec<f32>>,
    pub(super) inserted: Option<([f64; 3], f32)>,
    pub(super) pumping: bool,
}

pub(super) fn hose(refuel: Option<&Refuel>) -> Option<HoseNow> {
    let refuel = refuel?;
    let (carry, spot) = (refuel.carry.as_ref()?, refuel.spot.as_ref()?);
    Some(HoseNow { pump: spot.at, out: spot.out, truck_side: spot.side, rise: spot.rise.clone(), inserted: carry.inserted, pumping: carry.pumping })
}

/// The balloon over the pump: its place, whether the hose goes back (else it's taken), Enter in reach, how far.
pub(super) fn pump_bubble(refuel: Option<&Refuel>, player: [f64; 3]) -> Option<([f64; 3], bool, bool, f32)> {
    let refuel = refuel?;
    let spot = refuel.spot.as_ref().filter(|_| refuel.session.is_none())?;
    let far = apart(player, spot.at);
    let near = far < TAKE_WITHIN;
    match &refuel.carry {
        // (Filled, it's looked for: seen from farther.)
        Some(_) => (near || (refuel.unbilled > 0.0 && far < BALLOON_WITHIN)).then_some((spot.at, true, near, far as f32)),
        None => (refuel.pump_offered && far < BALLOON_WITHIN).then_some((spot.at, false, near, far as f32)),
    }
}

/// What Enter does by the pump, for the key hints bar; and whether the crosshair is on the tank.
pub(super) fn offer_at_pump(state: &State) -> Option<Action> {
    state.refuel.as_ref().and_then(|refuel| refuel.offer_pump)
}
pub(super) fn aim_is_on_tank(state: &State) -> bool {
    let carry = state.refuel.as_ref().and_then(|refuel| refuel.carry.as_ref());
    carry.is_some_and(|carry| carry.aiming && carry.aimed.is_some())
}

/// What E does now on foot, for the key hints bar.
pub(super) fn offer(state: &State) -> Option<Action> {
    state.refuel.as_ref().and_then(|refuel| refuel.offer)
}

/// Whether the player is currently inside 2-stage Refuelling Mode (nozzle in tank, holding Enter pumps, E exits).
pub(super) fn in_mode(state: &State) -> bool {
    state.refuel.as_ref().is_some_and(|refuel| refuel.session.is_some())
}

/// Primary virtual key for `activate` (defaults to Enter `0x0D`) for the HUD key hints bar.
pub(super) fn activate_vk(state: &State) -> u32 {
    state
        .refuel
        .as_ref()
        .and_then(|refuel| refuel.keys.first().copied())
        .filter(|&k| k != 0)
        .unwrap_or(0x0D)
}

/// Floating payment speech bubble target above the attendant, when a fuel bill is pending payment on foot:
/// `(attendant_world_pos, total_amount, gallons, in_range, distance_m)`.
pub(super) fn bubble_target(refuel: Option<&Refuel>, player_pos: [f64; 3]) -> Option<([f64; 3], f32, bool, bool, f32)> {
    let refuel = refuel?;
    // (With the hose in the hand the pump's own balloon is the one: it goes back first.)
    if refuel.session.is_some() || refuel.carry.is_some() {
        return None;
    }
    let bill = refuel.bill.as_ref()?;
    if bill.asked {
        return None;
    }
    let gallons = crate::log::game_dir().to_string_lossy().contains("American");
    let anchor = if bill.attendant.is_some() { bill.attendant_at } else { bill.truck_at };
    let dist = apart(player_pos, anchor);
    let within = if bill.attendant.is_some() { PAY_WITHIN } else { PAY_WITHOUT_ATTENDANT };
    Some((bill.attendant_at, bill.total, gallons, dist < within, dist as f32))
}

/// What to bill now of what was filled: all of it, once the hose isn't in the hand.
fn to_bill(unbilled: &mut f32, in_hand: bool) -> Option<f32> {
    (!in_hand && *unbilled > 0.0).then(|| std::mem::take(unbilled))
}

fn on() -> bool {
    super::enabled()
        && crate::bridge::get().is_some_and(|bridge| bridge.host.manual_refuel.load(Ordering::Acquire) == 1)
        && !crate::truckersmp::loaded()
}

/// Lets everything of the pump go: the keys back to the game, the game's `activate` let go.
fn rest(state: &mut State) {
    keep(&[], false);
    USE_KEPT.store(false, Ordering::Release);
    CAN_FILL.store(false, Ordering::Release);
    notice::hide_pump_panel(false);
    super::station::hold(false);
    crate::pump_sound::pumping(false);
    crate::hose_draw::aim(crate::hose_draw::Aim::Off);
    crate::fuel_meter::set(None);
    crate::fuel_bubble::set(None);
    if let Some(refuel) = state.refuel.as_mut() {
        if refuel.session.take().is_some() {
            super::HELD_STILL.store(false, Ordering::Release);
        }
        refuel.offer = None;
        refuel.offer_pump = None;
        // The hose stays in the hand through the game's menu; out of the tank.
        if let Some(carry) = refuel.carry.as_mut() {
            *carry = Carry::default();
        }
    }
    say_hands(state.refuel.as_ref(), false);
}

/// When the plugin is unloaded.
pub(super) fn shutdown(state: &mut State) {
    let_go(state);
    if let Some(refuel) = state.refuel.as_mut() {
        refuel.carry = None;
    }
    crate::hose_draw::set(None);
    rest(state);
}

/// Once a frame, at its end, after `freight`'s: the pump known by what the game does, the `activate` key kept from
/// it there, and the tank filled on foot.
///
/// # Safety
/// On the game's main thread, at the end of a frame.
pub(super) unsafe fn frame(state: &mut State) {
    if !on() {
        if state.refuel.is_some() {
            shutdown(state);
            state.refuel = None;
        }
        return;
    }
    let truck = crate::telemetry::truck();
    let fuel = crate::telemetry::fuel();
    if crate::telemetry::paused() {
        // The game's menu: nothing kept from it, the pump let go.
        rest(state);
        if let Some(refuel) = state.refuel.as_mut() {
            refuel.last_fuel = fuel;
        }
        return;
    }
    // The cargo's papers come first by the truck (the fifth wheel is beside the tank).
    let freights = super::freight::offer(state).is_some();
    // (Nor in the convenience store: `room`.)
    let on_foot = state
        .walking
        .as_ref()
        .filter(|walking| walking.climb.is_none() && walking.descend.is_none() && !walking.indoors());
    // SAFETY: the walking camera is held (one reference); read guarded.
    let player =
        on_foot.and_then(|walking| unsafe { super::read::<Placement>(walking.camera as usize + super::PLACEMENT) });
    let player = player.map(|placement| placement.world());
    // SAFETY: on the game's main thread (this function's contract).
    unsafe { marks(state, player, &truck) };

    let refuel = state.refuel.get_or_insert_with(|| Refuel {
        keys: super::freight::Keys::read().activate,
        pump: None,
        last_fuel: fuel,
        key_down: None,
        session: None,
        offer: None,
        offer_pump: None,
        spot: None,
        looking: None,
        guess: None,
        guess_met: false,
        by_guess: None,
        seen_once: None,
        pump_offered: false,
        carry: None,
        was_right: AtomicBool::new(false),
        was_use: AtomicBool::new(false),
        was_activate: AtomicBool::new(false),
        said: None,
        notices_in: 0,
        game_says_fuel: false,
        game_says_wash: false,
        wash_site_pos: None,
        logged: Vec::new(),
        was_by_tank: false,
        panel_reworded: false,
        meter_until: None,
        bill: None,
        unbilled: 0.0,
        say_back_at: None,
        bills: 0,
        leaving: None,
        say_pay_at: None,
        was_on_foot: false,
    });
    // The game's panel at a pump kept from the screen while filling by hand is on (owner 2026-11-12: "the
    // refuelling message is still there"): not where the plugin's device isn't, the game's Enter then the only way.
    notice::hide_pump_panel(crate::commands::registered());
    let capacity = crate::telemetry::fuel_capacity();
    let rising = pumped(refuel.last_fuel, fuel);
    let risen = if rising { fuel - refuel.last_fuel } else { 0.0 };
    refuel.last_fuel = fuel;
    let is_full = full(fuel, capacity);
    let standing = truck.speed.abs() < STANDING;
    let shown = crate::d3d::game_has_keys();
    let activate_down = shown && refuel.keys.iter().any(|&key| really_down(VIRTUAL_KEY(key as u16)));
    let pump_down = shown && really_down(VIRTUAL_KEY(0x01));
    if activate_down {
        refuel.key_down = Some(Instant::now());
    }
    let activate_pressed = crate::input::newly_down(&refuel.was_activate, activate_down);
    let use_down = shown && really_down(VIRTUAL_KEY(super::virtual_key(USE_KEY)));
    let use_pressed = crate::input::newly_down(&refuel.was_use, use_down) && on_foot.is_some();
    let right_down = shown && really_down(VIRTUAL_KEY(0x02));
    let right_pressed = crate::input::newly_down(&refuel.was_right, right_down) && on_foot.is_some();
    let mut to_say = None;

    // The pump: known once the player's own key fills the tank in the cab; forgotten as the truck leaves it.
    if refuel.pump.is_some_and(|pump| apart(pump, truck.position) > PUMP_LEFT) {
        log!("refuel: the pump left behind");
        refuel.pump = None;
        notice::clear_fresh_pump_price();
    }
    let by_key = refuel.key_down.is_some_and(|at| at.elapsed() < KEY_LATELY);
    if refuel.pump.is_none() && refuel.session.is_none() && rising && by_key && standing {
        log!("refuel: a pump here (the game filled the tank at the player's key)");
        refuel.pump = Some(truck.position);
        to_say = Some(Say::GetOut);
    }
    // The app's word: the truck on a pump's green icon (1), on none (2), or the map's pumps not known (0).
    let told = crate::bridge::get().map_or(0, |bridge| bridge.host.at_pump.load(Ordering::Acquire));
    // The game's own word, where the app has none: what it says in its corner, the truck standing (not while the
    // pump's own notices are up).
    refuel.notices_in += 1;
    // (Heard even where the app says no pump: the game's own word is the surer one, owner 2026-11-11.)
    if !standing {
        refuel.game_says_fuel = false;
        refuel.game_says_wash = false;
    } else if refuel.notices_in >= NOTICES_EVERY {
        refuel.notices_in = 0;
        // SAFETY: the code is the game's, read as it lies.
        state.game.get_or_insert_with(|| unsafe { super::locate() });
        let notices = state.game.as_ref().and_then(|game| game.as_ref()).and_then(|game| game.notices.as_ref());
        // SAFETY: on the game's main thread (`frame`'s contract).
        let texts = notices.map(|notices| unsafe { notices.texts() }).unwrap_or_default();
        let own_up = refuel.said.is_some_and(|(_, at)| at.elapsed() < OWN_NOTICE_FOR) || refuel.session.is_some();
        for text in &texts {
            if refuel.logged.len() < NOTICES_LOGGED && !refuel.logged.contains(text) {
                log!("refuel: the game says {text:?}{}", if says_fuel(text) { " (fuel)" } else { "" });
                refuel.logged.push(text.clone());
            }
        }
        // (While the pump's own notices are up, as it was: they'd be heard as the game's.)
        let says = if own_up { refuel.game_says_fuel } else { texts.iter().any(|text| says_fuel(text)) };
        if says != refuel.game_says_fuel {
            log!("refuel: the game {} of fuel here", if says { "speaks" } else { "no longer speaks" });
            refuel.game_says_fuel = says;
        }
        let says_ws = texts.iter().any(|text| says_garage_or_service(text));
        if says_ws != refuel.game_says_wash {
            log!("refuel: the game {} of garage/service here", if says_ws { "speaks" } else { "no longer speaks" });
            refuel.game_says_wash = says_ws;
        }
    }
    // The game's big panel at the pump ("press and hold Enter"), its words the plugin's while filling by hand is
    // on and not in refuelling mode (owner 2026-11-11: "can that one go too?"); each frame, the game writing it again.
    if standing && refuel.session.is_none() {
        // SAFETY: the code is the game's, read as it lies.
        state.game.get_or_insert_with(|| unsafe { super::locate() });
        if let Some(notices) = state.game.as_ref().and_then(|game| game.as_ref()).and_then(|game| game.notices.as_ref())
        {
            // SAFETY: on the game's main thread (`frame`'s contract).
            let reworded = unsafe { notices.reword(pump_panel, panel_words(notice::language())) };
            if reworded > 0 && !refuel.panel_reworded {
                log!("refuel: the pump's panel reworded ({reworded})");
                refuel.panel_reworded = true;
            }
        }
    }
    // Only on the pump's green icon (owner 2026-11-11): where the app knows the map's pumps, at one of them; where
    // it doesn't, where the game's own pump filled the tank at the player's key. Not without the plugin's device:
    // the player's key is then the only way to fill it.
    // The game having filled it here is the surest word of all, whatever the app says.
    let at_pump = crate::commands::registered() && ((told == 1 && standing) || refuel.pump.is_some());
    let blocked = at_pump && !is_full;
    // Offered at the tank at a pump, or where the game speaks of fuel (its key not kept from it on that alone).
    // (Full too: offered all the same, E then says so; owner 2026-11-11, the option missing at a pump with the
    // tank full looked broken.)
    if refuel.wash_site_pos.is_some_and(|p| apart(p, truck.position) > 25.0) {
        refuel.wash_site_pos = None;
    }
    if standing && (at_pump || refuel.game_says_fuel || refuel.game_says_wash) {
        refuel.wash_site_pos = Some(truck.position);
    }
    let offered = crate::commands::registered() && standing && (at_pump || refuel.game_says_fuel);
    CAN_FILL.store(offered, Ordering::Release);
    AT_WASH_NOTICE.store(
        standing && (at_pump || refuel.game_says_fuel || refuel.game_says_wash || refuel.wash_site_pos.is_some()),
        Ordering::Release,
    );
    let hose_here = offered || refuel.carry.is_some();
    keep(&refuel.keys.clone(), blocked || refuel.session.is_some() || (on_foot.is_some() && hose_here));
    USE_KEPT.store(on_foot.is_some(), Ordering::Release);
    if activate_pressed && blocked && refuel.session.is_none() && on_foot.is_none() && to_say.is_none() {
        to_say = Some(Say::GetOut);
    }

    // 2-stage Refuelling Mode on foot beside the tank:
    //   1. The hose taken at the pump (Enter), E by the tank for the crosshair, the right button puts the nozzle in.
    //   2. The left button held pumps; let go, it pauses.
    //   3. E takes the nozzle out (the attendant's bill comes), Enter at the pump puts the hose back.
    refuel.offer = None;
    let at_tank = !freights && standing && player.is_some_and(|player| by_tank(player, &truck));
    // Coming by the tank or leaving it, at a pump: in the log, with the fuel (to tell why E is offered or not).
    let by_it = player.is_some_and(|player| by_tank(player, &truck));
    // Come by the tank at a pump without the hose, the tank not full: where it's taken.
    if by_it && !refuel.was_by_tank && offered && refuel.spot.is_some() && !is_full && refuel.carry.is_none() && !freights {
        to_say = Some(Say::TakeTheHose);
    }
    // The pump's place, looked for once the truck stands at it.
    if refuel.spot.as_ref().is_some_and(|spot| apart(spot.truck, truck.position) > 1.0) {
        refuel.spot = None;
        refuel.looking = None;
        refuel.guess = None;
        refuel.by_guess = None;
        refuel.seen_once = None;
        if refuel.carry.take().is_some() {
            log!("refuel: the truck moved, the hose let go");
        }
    }
    // The player's own mark first; and nothing looked for where only marks count.
    let mark = if offered { super::pump_marks::near(&truck) } else { None };
    let looks = mark.is_none() && crate::needs::pumps_found();
    if offered && refuel.carry.is_none() {
        let now = refuel.spot.as_ref().map(|spot| spot.mark);
        if let Some(place) = mark {
            if now != Some(Some(place)) {
                refuel.spot = Some(marked_spot(&truck, place));
            }
        } else if now.is_some_and(|was| was.is_some() || !looks) {
            (refuel.spot, refuel.looking, refuel.guess) = (None, None, None);
            (refuel.by_guess, refuel.seen_once) = (None, None);
        }
    }
    if offered && looks && refuel.spot.is_none() && refuel.guess.is_none() {
        let since = *refuel.looking.get_or_insert_with(|| {
            // An answer to another place's rays isn't this one's.
            crate::ray::pump_answer();
            Instant::now()
        });
        let hits = crate::ray::pump_answer().or_else(|| (since.elapsed() > PUMP_WAIT).then(Vec::new));
        match hits {
            Some(hits) => {
                let (spot, met) = pump_spot(&truck, &hits);
                let [side, back] = in_vehicle(truck.position, truck.heading, spot.at);
                log!(
                    "refuel: the pump {} {side:.2} m to the side, {back:.2} m back (rays: {hits:.1?})",
                    if met { "met" } else { "not met by the rays, taken to be" }
                );
                refuel.guess = Some(spot);
                refuel.guess_met = met;
            }
            None => crate::ray::pump_ask(&pump_rays(&truck)),
        }
    }
    // Where it really is, seen in the picture: kept once known, not moving as the player looks about.
    if offered
        && refuel.carry.is_none()
        && (looks || refuel.spot.as_ref().is_some_and(|spot| spot.rise.is_empty()))
        && let Some(player) = player
    {
        crate::pump_eye::look(crate::pump_eye::Area {
            truck: truck.position,
            heading: truck.heading,
            ground: super::freight::truck_ground(&truck),
        });
        let stands = in_vehicle(truck.position, truck.heading, player);
        if let Some(cloud) = crate::pump_eye::take() {
            let near = stands.map(|v| v as f32);
            // Marked: only the ground from it to the truck, for the hose to lie on.
            if let Some(spot) = refuel.spot.as_mut().filter(|spot| spot.mark.is_some()) {
                let at = in_vehicle(truck.position, truck.heading, spot.at).map(|v| v as f32);
                spot.rise = std::sync::Arc::new(crate::pump_eye::rise(&cloud, at, near));
            }
            let found = crate::pump_eye::pumps(&cloud, near);
            let known = refuel
                .spot
                .as_ref()
                .filter(|spot| spot.seen)
                .map(|spot| in_vehicle(truck.position, truck.heading, spot.at));
            let rays = refuel.guess.as_ref().filter(|_| refuel.guess_met);
            let rays = rays.map(|guess| in_vehicle(truck.position, truck.heading, guess.at));
            // Only what stands on an island, or where the rays met something too: not a lorry or a car beside.
            let found: Vec<_> = found
                .into_iter()
                .filter(|at| {
                    crate::pump_eye::on_island(&cloud, *at, near)
                        || rays.is_some_and(|r| (r[0] - f64::from(at[0])).hypot(r[1] - f64::from(at[1])) < NEAR_THE_RAYS)
                })
                .collect();
            let now = seen_pump(&found, stands, known).filter(|_| looks);
            // Two looks running that agree.
            let sure = now.zip(refuel.seen_once).filter(|(a, b)| (a[0] - b[0]).hypot(a[1] - b[1]) < 0.35);
            refuel.seen_once = now;
            if let Some((at, _)) = sure {
                let mut spot = spot_at(&truck, at[0].signum(), at[0].abs() - PUMP_INSIDE, at[1]);
                spot.seen = true;
                spot.rise = std::sync::Arc::new(crate::pump_eye::rise(&cloud, at.map(|v| v as f32), near));
                log!(
                    "refuel: the pump seen {:.2} m to the side, {:.2} m back, of {found:.1?}; the ground from it {:.2?}",
                    at[0],
                    at[1],
                    spot.rise.iter().step_by(3).collect::<Vec<_>>()
                );
                refuel.spot = Some(spot);
            }
        }
        // None seen for a while: the one the rays met; or, with none met either, the one guessed once the player waits by
        // it, so the tank can be filled all the same.
        let by = looks && refuel.guess.as_ref().is_some_and(|guess| refuel.guess_met || apart(player, guess.at) < TAKE_WITHIN);
        if refuel.spot.is_some() || !by {
            refuel.by_guess = None;
        } else if refuel.by_guess.get_or_insert_with(Instant::now).elapsed()
            > if refuel.guess_met { MET_AFTER } else { GUESS_AFTER }
        {
            log!("refuel: no pump seen, the one guessed taken");
            refuel.spot = refuel.guess.take();
        }
    }
    // The hose: Enter by the pump takes it, and puts it back.
    refuel.pump_offered = offered && on_foot.is_some() && refuel.spot.is_some();
    refuel.offer_pump = None;
    let from_pump = refuel.spot.as_ref().zip(player).map(|(spot, player)| apart(player, spot.at));
    if on_foot.is_none() {
        if refuel.carry.take().is_some() {
            log!("refuel: in the cab, the hose let go");
        }
    } else if refuel.session.is_none()
        && let Some(far) = from_pump
    {
        let enter = activate_pressed && !crate::typing::typing();
        if refuel.carry.is_some() && far > HOSE_REACH {
            refuel.carry = None;
            to_say = Some(Say::TooFar);
        } else if far < TAKE_WITHIN && (refuel.carry.is_some() || refuel.pump_offered) {
            let has_it = refuel.carry.is_some();
            refuel.offer_pump = Some(if has_it { Action::PutHose } else { Action::TakeHose });
            if enter && has_it {
                refuel.carry = None;
                super::steps::door(super::steps::Door::Shut, 0.0);
                log!("refuel: the hose put back");
            } else if enter && is_full {
                to_say = Some(Say::AlreadyFull);
            } else if enter {
                refuel.carry = Some(Carry::default());
                super::steps::door(super::steps::Door::Open, 0.0);
                let at = refuel.spot.as_ref().map(|spot| in_vehicle(truck.position, truck.heading, spot.at));
                log!("refuel: the hose taken, {far:.2} m from the pump, the pump at {at:.2?} of the truck");
                to_say = Some(Say::ToTheTank);
            }
        }
    }
    if by_it != refuel.was_by_tank && (offered || at_pump || refuel.game_says_fuel) {
        log!(
            "refuel: by the tank {by_it} (offered {offered}, papers first {freights}, full {is_full}: {fuel:.1} of {capacity:.0} l, engine {})",
            crate::telemetry::engine_on()
        );
    }
    refuel.was_by_tank = by_it;
    // E at a pump, on foot, not by the tank: where they stood (the truck's own space), to set the place by.
    if use_pressed
        && offered
        && !at_tank
        && refuel.session.is_none()
        && let Some(player) = player
    {
        let [side, back] = in_vehicle(truck.position, truck.heading, player);
        log!(
            "refuel: E at a pump, not by the tank: {side:.2} m to the side, {:.2} m behind the driver's eyes (papers first: {freights})",
            back - f64::from(truck.head[2])
        );
    }
    let mut exit_mode = false;
    let mut filled_now = None;
    if refuel.session.is_some() {
        refuel.offer = Some(Action::StopRefuel);
        if use_pressed || on_foot.is_none() {
            exit_mode = true;
        }
    } else if at_tank && offered && refuel.carry.is_none() {
        if use_pressed {
            to_say = Some(if is_full { Say::AlreadyFull } else { Say::TakeTheHose });
        }
    } else if at_tank
        && let Some(carry) = refuel.carry.as_mut()
        && let Some(player) = player
    {
        // With the hose by the tank: E for the crosshair, the right button puts the nozzle in where it points.
        refuel.offer = (!carry.aiming).then_some(Action::AimNozzle);
        if use_pressed {
            carry.aiming = !carry.aiming;
            if carry.aiming {
                to_say = Some(Say::AimIt);
            }
        }
        carry.aimed = crate::name_tags::looking()
            .filter(|_| carry.aiming)
            .and_then(|looking| aimed_at(player, looking, &truck));
        if right_pressed && let Some(there) = carry.aimed {
            if is_full {
                to_say = Some(Say::AlreadyFull);
            } else if crate::telemetry::engine_on() {
                // The game fills only a truck switched off, and says so itself; here too.
                to_say = Some(Say::EngineOff);
            } else {
                let needs_probe = crate::needs::fuel_price().is_none() && !notice::pump_price_fresh();
                let price_probe_until = needs_probe.then(|| Instant::now() + Duration::from_millis(280));
                if needs_probe {
                    super::station::hold(true);
                }
                refuel.session = Some(RefuelSession {
                    start_fuel: fuel,
                    pumping: false,
                    ever_rose: false,
                    pump_started: None,
                    flow: Flow::default(),
                    shown_at: Instant::now(),
                    activate_sent: false,
                    no_rise_for: Duration::ZERO,
                    last_tick: Instant::now(),
                    pump_rose: None,
                    full_reached: false,
                    price_probe_until,
                });
                super::HELD_STILL.store(true, Ordering::Release);
                // Install FMOD pump-sound hooks before the player squeezes the trigger.
                crate::pump_sound::prepare();
                // Nozzle inserted into the tank.
                super::steps::door(super::steps::Door::Shut, 0.0);
                log!("refuel: entered refuelling mode at {fuel:.1} l of {capacity:.0} (price_probe={needs_probe})");
                let [side, back] = in_vehicle(truck.position, truck.heading, there.0);
                log!(
                    "refuel: the nozzle in at {side:.2} m to the side, {back:.2} m back, {:.2} m high",
                    there.0[1] - super::freight::truck_ground(&truck)
                );
                *carry = Carry { inserted: Some(there), ..Carry::default() };
                to_say = Some(Say::EnteredMode);
            }
        }
    } else if let Some(carry) = refuel.carry.as_mut() {
        (carry.aiming, carry.aimed) = (false, None);
    }
    // Active Refuelling Mode: keep player standing by the tank; hold Enter to pump, release Enter to pause.
    if !exit_mode
        && let Some(session) = refuel.session.as_mut()
    {
        super::HELD_STILL.store(true, Ordering::Release);
        // Complete the initial live-price probe as soon as Prism3D reports the station's price
        // (typically 1-2 frames) or after the short timeout, then zero the session counter.
        if let Some(until) = session.price_probe_until {
            if notice::pump_price_fresh() || Instant::now() >= until || pump_down {
                session.price_probe_until = None;
                if !pump_down {
                    super::station::hold(false);
                    session.start_fuel = fuel;
                }
                log!(
                    "refuel: price probe finished (fresh={}, price={:?})",
                    notice::pump_price_fresh(),
                    notice::pump_price()
                );
            }
        }
        if is_full && !session.full_reached {
            session.full_reached = true;
            if session.pumping {
                session.pumping = false;
                session.pump_started = None;
                session.pump_rose = None;
                session.activate_sent = false;
                session.no_rise_for = Duration::ZERO;
                super::station::hold(false);
                super::steps::door(super::steps::Door::Shut, 0.0);
            }
            let litres = (fuel - session.start_fuel).max(0.0);
            if session.ever_rose {
                to_say = Some(Say::Full(litres));
            }
        }
        if !session.full_reached && session.price_probe_until.is_none() {
            let wants_pump = pump_down && on_foot.is_some();
            if wants_pump && !session.pumping {
                // Player squeezed Left Mouse Button: hold ACTIVATE continuously for smooth linear refuelling audio.
                let now = Instant::now();
                session.pumping = true;
                session.pump_started = Some(now);
                session.flow = Flow { shown: session.flow.shown, ..Flow::default() };
                session.pump_rose = None;
                session.no_rise_for = Duration::ZERO;
                session.last_tick = now;
                session.activate_sent = true;
                super::station::hold(true);
            } else if !wants_pump && session.pumping {
                // Player released Left Mouse Button: pause pumping, stay smoothly in Refuelling Mode!
                session.pumping = false;
                session.pump_started = None;
                session.pump_rose = None;
                session.activate_sent = false;
                session.no_rise_for = Duration::ZERO;
                super::station::hold(false);
            }
            if session.pumping {
                let now = Instant::now();
                let dt = now.saturating_duration_since(session.last_tick).min(Duration::from_millis(100));
                session.last_tick = now;
                let holds = session.flow.step_at(dt.as_secs_f32(), risen, crate::needs::fuel_speed());
                if holds != session.activate_sent {
                    session.activate_sent = holds;
                    super::station::hold(holds);
                }
                if rising {
                    session.ever_rose = true;
                    session.pump_rose = Some(now);
                    session.no_rise_for = Duration::ZERO;
                    // Confirmed pump: lock in pump location.
                    if refuel.pump.is_none() {
                        log!("refuel: a pump here (it filled the tank)");
                        refuel.pump = Some(truck.position);
                    }
                } else if session.activate_sent {
                    session.no_rise_for += dt;
                }
                match session.pump_rose {
                    None if session.no_rise_for >= NO_FUEL_AFTER => {
                        session.pumping = false;
                        session.pump_started = None;
                        session.activate_sent = false;
                        session.no_rise_for = Duration::ZERO;
                        super::station::hold(false);
                        to_say = Some(Say::NoFuel);
                    }
                    // (Let in by turns, the game may take a moment to start again: longer, the tank not full.)
                    Some(_) if session.no_rise_for >= if is_full { DONE_AFTER } else { NO_FUEL_AFTER } => {
                        session.pumping = false;
                        session.pump_started = None;
                        session.pump_rose = None;
                        session.activate_sent = false;
                        session.no_rise_for = Duration::ZERO;
                        session.full_reached = true;
                        super::station::hold(false);
                        super::steps::door(super::steps::Door::Shut, 0.0);
                        let litres = (fuel - session.start_fuel).max(0.0);
                        to_say = Some(if is_full { Say::Full(litres) } else { Say::Filled(litres) });
                    }
                    _ => {}
                }
            }
        }
    }
    if exit_mode
        && let Some(session) = refuel.session.take()
    {
        super::station::hold(false);
        super::HELD_STILL.store(false, Ordering::Release);
        // Out of the tank, back in the hand.
        if let Some(carry) = refuel.carry.as_mut() {
            *carry = Carry::default();
        }
        super::steps::door(super::steps::Door::Shut, 0.0);
        let litres = (fuel - session.start_fuel).max(0.0);
        log!(
            "refuel: exited refuelling mode, filled {litres:.1} l (ever_rose: {}, full: {is_full})",
            session.ever_rose
        );
        if session.ever_rose && litres > 0.0 {
            refuel.meter_until = Some((Instant::now() + METER_AFTER, litres));
            filled_now = Some(litres);
            to_say = Some(if is_full || session.full_reached { Say::Full(litres) } else { Say::Filled(litres) });
        }
    }

    let pumping = refuel.session.as_ref().is_some_and(|session| session.pumping);
    // The pump heard all along, though the game's key is let go by turns.
    crate::pump_sound::pumping(pumping);
    if let Some(carry) = refuel.carry.as_mut() {
        carry.pumping = pumping;
    }
    crate::hose_draw::aim(match refuel.carry.as_ref().filter(|carry| carry.aiming) {
        Some(Carry { aimed: Some(_), .. }) => crate::hose_draw::Aim::OnTank,
        Some(_) => crate::hose_draw::Aim::Away,
        None => crate::hose_draw::Aim::Off,
    });
    say_hands(Some(refuel), refuel.pump_offered);

    let gallons = crate::log::game_dir().to_string_lossy().contains("American");
    let unit = |litres: f32| if gallons { litres / LITRES_A_GALLON } else { litres };

    // The bill (owner 2026-11-12: "not charged at once: go to the attendant and pay, on the phone"): the fuel filled
    // is owed, an attendant stands by the truck, E by them shows it on the phone's Nupay to pay. The game took the
    // money as it filled; this is WestPlay's own way of paying it (Nupay's history, the meter, the notices).
    let pay_attendant =
        crate::bridge::get().is_none_or(|bridge| bridge.host.pay_attendant.load(Ordering::Acquire) != 2);
    if let Some(filled) = filled_now
        && pay_attendant
    {
        refuel.unbilled += filled;
        refuel.say_back_at = Some(Instant::now() + SAY_PAY_AFTER);
    }
    // Only once the hose is back at the pump (put back, or let go: too far, the truck moved, in the cab).
    let filled = to_bill(&mut refuel.unbilled, refuel.carry.is_some());
    if refuel.unbilled <= 0.0 {
        refuel.say_back_at = None;
    } else if refuel.session.is_none() && refuel.say_back_at.is_some_and(|at| Instant::now() >= at) && to_say.is_none() {
        to_say = Some(Say::PutItBack);
        refuel.say_back_at = Some(Instant::now() + SAY_PAY_AGAIN);
    }
    if let Some(filled) = filled
        && filled >= BILL_LEAST
        && let Some(price) = crate::needs::fuel_price().or_else(notice::pump_price)
    {
        refuel.bills += 1;
        let id = refuel.bills;
        let (litres, attendant) = match refuel.bill.take() {
            // Filled again before paying: one bill, the attendant who's there.
            Some(open) => (open.litres + filled, Some((open.attendant, open.attendant_at, open.attendant_yaw))),
            None => (filled, None),
        };
        let total = unit(litres) * price;
        // Where they stand: out from where the player filled, a little ahead along the truck, facing them.
        let physics = state.game.as_ref().and_then(|game| game.as_ref()).and_then(|game| game.physics.as_ref());
        let stands = on_foot.zip(player).map(|(walking, eyes)| {
            // SAFETY: the walking camera is held; `physics` as `locate` found it.
            (eyes, eyes[1] - unsafe { super::feet_under(walking, physics) })
        });
        // (Already in the cab: on the pump's side all the same.)
        let stands = stands
            .or_else(|| refuel.spot.as_ref().map(|spot| (spot.at, f64::from(super::freight::truck_ground(&truck)))));
        let spot = stands.map(|(eyes, ground)| {
            // In front of the truck, on the pump's side (the player's), as the cargo's clerk stands (owner
            // 2026-11-12: by the tank, E was the tank's and the clerk's both; "in front of the truck it's safer").
            let [side, _] = in_vehicle(truck.position, truck.heading, eyes);
            let head_z = f64::from(truck.head[2]);
            let spot = [side.signum() * super::freight::FRONT_SIDE, head_z - super::freight::FRONT_AHEAD];
            let [x, _, z] = super::freight::from_vehicle(truck.position, truck.heading, spot);
            let at = [x, ground, z];
            (at, super::heading_of(eyes[0] - at[0], eyes[2] - at[2]))
        });
        let (attendant, attendant_at, attendant_yaw) = match (attendant, spot) {
            (Some(kept), _) => kept,
            (None, Some((at, yaw))) => {
                let people = state.game.as_ref().and_then(|game| game.as_ref()).and_then(|game| game.people.as_ref());
                // SAFETY: on the game's main thread, `people` as `locate` found it.
                let shown = people.map(|people| unsafe {
                    super::person::show_other(people, &Placement::at(at, yaw / std::f32::consts::TAU), &ATTENDANT)
                });
                match shown {
                    Some(Ok(person)) => (Some(person), at, yaw),
                    other => {
                        log!(
                            "refuel: no attendant ({}): E pays by the pump",
                            other.and_then(Result::err).unwrap_or("no people")
                        );
                        (None, at, yaw)
                    }
                }
            }
            (None, None) => (None, truck.position, 0.0),
        };
        log!("refuel: the bill {id}: {litres:.1} l at {price:.2}, {total:.2} to pay");
        refuel.bill = Some(Bill {
            id,
            litres,
            price,
            total,
            truck_at: truck.position,
            attendant,
            attendant_at,
            attendant_yaw,
            asked: false,
            last: Instant::now(),
        });
        refuel.say_pay_at = Some(Instant::now() + SAY_PAY_AFTER);
    }
    if refuel.say_pay_at.is_some_and(|at| Instant::now() >= at) {
        refuel.say_pay_at = None;
        if let Some(bill) = refuel.bill.as_ref().filter(|bill| !bill.asked) {
            if to_say.is_none() && refuel.session.is_none() {
                to_say = Some(Say::PayAttendant(bill.total));
            }
            // Said again while it's owed (owner 2026-11-20: "a notice to pay").
            refuel.say_pay_at = Some(Instant::now() + SAY_PAY_AGAIN);
        }
    }
    // Back in the cab with it owed: said so (once each time).
    let on_foot_now = on_foot.is_some();
    if refuel.was_on_foot && !on_foot_now && to_say.is_none()
        && let Some(bill) = refuel.bill.as_ref()
    {
        to_say = Some(Say::StillOwed(bill.total));
    }
    refuel.was_on_foot = on_foot_now;
    // What's owed, for the app (the phone's notification).
    owe(refuel.bill.as_ref(), gallons);
    // The phone's answer: paid, or put down unpaid.
    let answer = crate::bridge::get().map_or(0, |bridge| bridge.host.fuel_paid.swap(0, Ordering::AcqRel));
    let mut paid = None;
    if let Some(bill) = refuel.bill.as_mut()
        && answer != 0
    {
        if answer == bill.id {
            paid = Some(bill.total);
        } else if answer == bill.id | westplay_shared::FUEL_NOT_PAID {
            bill.asked = false;
            ask_bill(None, gallons);
            log!("refuel: the bill put down unpaid");
        }
    }
    // Left the pump without paying: the truck gone from where it filled.
    let left = refuel.bill.as_ref().is_some_and(|bill| apart(bill.truck_at, truck.position) > BILL_LEFT);
    // Paying: by the attendant, on foot, not in refuelling mode.
    if let Some(bill) = refuel.bill.as_mut()
        && paid.is_none()
        && !left
        && refuel.session.is_none()
    {
        if bill.asked && on_foot.is_none() {
            // Back in the cab with the phone showing it: put away, still owed.
            bill.asked = false;
            ask_bill(None, gallons);
        }
        let near = player.is_some_and(|player| {
            let within = if bill.attendant.is_some() { PAY_WITHIN } else { PAY_WITHOUT_ATTENDANT };
            let from = if bill.attendant.is_some() { bill.attendant_at } else { bill.truck_at };
            apart(player, from) < within
        });
        if near && !bill.asked && !at_tank && refuel.carry.is_none() {
            refuel.offer = Some(Action::PayFuel);
            if use_pressed {
                bill.asked = true;
                ask_bill(Some(bill), gallons);
                log!("refuel: the bill {} shown on the phone to pay", bill.id);
            }
        }
        // The attendant standing, turned to the player.
        let dt = bill.last.elapsed().as_secs_f32().min(0.1);
        bill.last = Instant::now();
        if let Some(attendant) = bill.attendant.as_mut()
            && let Some(Some(game)) = &state.game
            && let Some(people) = game.people.as_ref()
        {
            if let Some(player) = player {
                let to = super::heading_of(player[0] - bill.attendant_at[0], player[2] - bill.attendant_at[2]);
                bill.attendant_yaw = super::turn_toward(bill.attendant_yaw, to, 3.0 * dt);
            }
            let placement = Placement::at(bill.attendant_at, bill.attendant_yaw / std::f32::consts::TAU);
            // SAFETY: on the game's main thread, the attendant as `show_other` made them.
            unsafe { super::person::place_other(people, attendant, &placement, dt) };
        }
    }
    if let Some(total) = paid {
        log!("refuel: the bill paid ({total:.2})");
        to_say = Some(Say::Paid(total));
    } else if left {
        log!("refuel: left the pump without paying");
        to_say = Some(Say::LeftUnpaid);
    }
    // Paid: the attendant walks off, ahead and outwards from the truck, along the way it came in by.
    if paid.is_some()
        && let Some(refuel) = state.refuel.as_mut()
        && let Some(bill) = refuel.bill.as_mut()
        && let Some(standing) = bill.attendant.take()
        && let Some(Some(game)) = &state.game
        && let Some(people) = game.people.as_ref()
    {
        let [side, _] = in_vehicle(truck.position, truck.heading, bill.attendant_at);
        let off_to = super::freight::from_vehicle(bill.attendant_at, truck.heading, [side.signum() * 5.0, -10.0]);
        let yaw = super::heading_of(off_to[0] - bill.attendant_at[0], off_to[2] - bill.attendant_at[2]);
        let placement = Placement::at(bill.attendant_at, yaw / std::f32::consts::TAU);
        // SAFETY: on the game's main thread, `people` as `locate` found it; the standing one as `show_other` made.
        unsafe {
            match super::person::show_other(people, &placement, &ATTENDANT_WALKS) {
                Ok(walker) => {
                    super::person::hide_other(people, standing);
                    if let Some((before, ..)) = refuel.leaving.take() {
                        super::person::hide_other(people, before);
                    }
                    refuel.leaving = Some((walker, bill.attendant_at, yaw, Instant::now(), Instant::now()));
                    log!("refuel: the attendant walks away");
                }
                Err(_) => super::person::hide_other(people, standing),
            }
        }
    }
    if paid.is_some() || left {
        close_bill(state);
    }
    // The attendant walking off, then gone.
    if let Some(refuel) = state.refuel.as_mut()
        && let Some((walker, at, yaw, since, last)) = refuel.leaving.as_mut()
        && let Some(Some(game)) = &state.game
        && let Some(people) = game.people.as_ref()
    {
        let dt = last.elapsed().as_secs_f32().min(0.1);
        *last = Instant::now();
        let ahead = super::ahead_of(*yaw, super::freight::CLERK_PACE * f64::from(dt));
        *at = [at[0] + ahead[0], at[1], at[2] + ahead[1]];
        let placement = Placement::at(*at, *yaw / std::f32::consts::TAU);
        // SAFETY: on the game's main thread, the walker as `show_other` made them.
        unsafe { super::person::place_other(people, walker, &placement, dt) };
        if since.elapsed() >= super::freight::CLERK_LEAVES_FOR
            && let Some((walker, ..)) = refuel.leaving.take()
        {
            // SAFETY: as above.
            unsafe { super::person::hide_other(people, walker) };
        }
    }
    let Some(refuel) = state.refuel.as_mut() else { return };

    // The pump's meter (owner 2026-11-12: "the litres and the price, going up as it fills"): while in refuelling
    // mode (ready / pumping / full), a moment after, and while a bill is owed to the attendant.
    let tank_fill = if capacity > 0.0 { (fuel / capacity).clamp(0.0, 1.0) } else { -1.0 };
    let reading = match (&mut refuel.session, refuel.meter_until, &refuel.bill) {
        (Some(session), _, _) => {
            let mode = if session.full_reached || is_full {
                crate::fuel_meter::MeterMode::Full
            } else if session.pumping {
                crate::fuel_meter::MeterMode::Pumping
            } else {
                crate::fuel_meter::MeterMode::Ready
            };
            let dt = session.shown_at.elapsed().as_secs_f32().min(0.1);
            session.shown_at = Instant::now();
            Some((session.flow.show_at(dt, (fuel - session.start_fuel).max(0.0), session.pumping, crate::needs::fuel_speed()), mode))
        }
        (None, _, Some(bill)) => Some((bill.litres, crate::fuel_meter::MeterMode::Owed)),
        (None, Some((until, litres)), None) if Instant::now() < until => {
            Some((litres, crate::fuel_meter::MeterMode::Done))
        }
        _ => None,
    };
    crate::fuel_meter::set(reading.map(|(litres, mode)| crate::fuel_meter::Reading {
        amount: unit(litres),
        price: refuel.bill.as_ref().map(|bill| bill.price).or_else(|| crate::needs::fuel_price().or_else(notice::pump_price)),
        gallons,
        tank_fill,
        mode,
    }));
    // Told in the game's corner (its notices found), and in the log; the same again only after a while.
    let Some(what) = to_say else { return };
    let again = |(said, at): (Say, Instant)| {
        std::mem::discriminant(&said) == std::mem::discriminant(&what) && at.elapsed() < NOTICE_AGAIN
    };
    if refuel.said.is_some_and(again) {
        return;
    }
    refuel.said = Some((what, Instant::now()));
    log!("refuel: notice {what:?}");
    // SAFETY: the code is the game's, read as it lies.
    state.game.get_or_insert_with(|| unsafe { super::locate() });
    if let Some(Some(game)) = &state.game
        && let Some(notices) = game.notices.as_ref()
    {
        let gallons = crate::log::game_dir().to_string_lossy().contains("American");
        // SAFETY: on the game's main thread, at the end of a frame (`frame`'s contract).
        unsafe { notices.show(&what.text(notice::language(), gallons), what.icon()) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn truck() -> Truck {
        Truck {
            position: [100.0, 0.0, 200.0],
            heading: 0.0,
            speed: 0.0,
            pitch: 0.0,
            roll: 0.0,
            parking_brake: true,
            multiplayer: false,
            head: [-0.7, 1.5, -1.0],
        }
    }

    /// A pump's rise is a little each frame: not the channel's noise, not a tank changed whole.
    /// The game letting `game` litres a second in while its key's held, `late` seconds after it's pressed.
    fn filled(game: f32, late: f32) -> (f32, u32, f32) {
        let (mut flow, mut held, mut since, mut litres, mut turns, mut most) = (Flow::default(), false, 0.0, 0.0, 0, 0.0f32);
        let dt = 1.0 / 60.0;
        for _ in 0..60 * 30 {
            since += dt;
            let risen = if held && since > late { game * dt } else { 0.0 };
            litres += risen;
            let now = flow.step(dt, risen);
            if now != held {
                (held, since) = (now, 0.0);
                turns += 1;
            }
            let was = flow.shown;
            let shown = flow.show(dt, litres, true);
            assert!(shown >= was && shown <= litres + 1e-3);
            most = most.max(litres - shown);
        }
        (litres / 30.0, turns, most)
    }

    #[test]
    fn the_fuel_goes_in_slower_than_the_game_lets_it() {
        for (game, late) in [(4.0, 0.0), (8.0, 0.0), (8.0, 0.2), (25.0, 0.1), (60.0, 0.1)] {
            let (pace, turns, behind) = filled(game, late);
            assert!((0.7..=3.6).contains(&pace), "{game} l/s: {pace} l/s");
            assert!(pace < game * 0.5, "{game} l/s: {pace} l/s");
            assert!(turns < 30 * 5, "{game} l/s: {turns} turns");
            assert!(behind < 16.0, "{game} l/s: {behind} l behind");
        }
    }

    #[test]
    fn a_pump_fills_a_little_each_frame() {
        assert!(pumped(100.0, 100.5));
        assert!(!pumped(100.0, 100.001), "noise");
        assert!(!pumped(100.0, 99.9), "burning");
        assert!(!pumped(100.0, 600.0), "another truck, a game loaded");
        assert!(!pumped(0.0, 300.0), "no truck before");
    }

    /// The look on the tank's side from beside it: the place there, square into the truck; off it, none.
    #[test]
    fn the_crosshair_finds_the_tanks_side() {
        for heading in [0.0f32, 0.3] {
            let truck = Truck { heading, ..truck() };
            let ground = super::super::freight::truck_ground(&truck);
            for side in [-1.0f64, 1.0] {
                let world = |x: f64, y: f64, z: f64| {
                    let [wx, _, wz] = super::super::freight::from_vehicle(truck.position, heading, [side * x, z]);
                    [wx, ground + y, wz]
                };
                let eye = world(1.9, 1.7, 0.6);
                let look = |to: [f64; 3]| {
                    let d: [f64; 3] = std::array::from_fn(|i| to[i] - eye[i]);
                    let long = d.iter().map(|v| v * v).sum::<f64>().sqrt();
                    d.map(|v| v / long)
                };
                let want = world(TANK_IN, HELD_TIP[1], 0.8);
                let (at, yaw) = aimed_at(eye, (eye, look(world(TANK_FACE, 0.8, 0.8))), &truck).expect("on the tank");
                // The person stands beside it, the spout in their hand there.
                let stand = stand_for(at, yaw);
                let [x, _] = in_vehicle(truck.position, heading, [stand.feet[0], 0.0, stand.feet[1]]);
                assert!((x * side - TANK_IN + HELD_TIP[2]).abs() < 1e-6, "beside the truck: {x}");
                assert!((0..3).all(|i| (at[i] - want[i]).abs() < 1e-6), "{at:?} {want:?}");
                let into = [-f64::from(yaw).sin(), -f64::from(yaw).cos()];
                let middle = world(0.0, 0.8, 0.8);
                assert!(into[0] * (middle[0] - at[0]) + into[1] * (middle[2] - at[2]) > TANK_IN - 0.01, "into the truck");
                assert!(aimed_at(eye, (eye, look(world(TANK_FACE, 2.6, 0.8))), &truck).is_none(), "over it");
                assert!(aimed_at(eye, (eye, look(world(4.0, 0.8, 0.8))), &truck).is_none(), "away from the truck");
                assert!(aimed_at(eye, (eye, look(world(TANK_FACE, 0.8, 2.9))), &truck).is_none(), "out of reach");
            }
        }
    }

    #[test]
    fn the_crosshair_depth_hit_lands_on_top_deck_cap_safely() {
        let truck = Truck { heading: 0.25, ..truck() };
        let ground = super::super::freight::truck_ground(&truck);
        for side in [-1.0f64, 1.0] {
            let world = |x: f64, y: f64, z: f64| {
                let [wx, _, wz] = super::super::freight::from_vehicle(truck.position, truck.heading, [side * x, z]);
                [wx, ground + y, wz]
            };
            let eye = world(1.8, 1.7, 0.6);
            let cap = world(0.90, 1.04, 0.72);
            let d: [f64; 3] = std::array::from_fn(|i| cap[i] - eye[i]);
            let len = d.iter().map(|v| v * v).sum::<f64>().sqrt();
            let dir = d.map(|v| v / len);
            let (at, yaw) = aimed_at_with_hit(eye, (eye, dir), &truck, Some(cap)).expect("hits top-deck cap");
            assert!((0..3).all(|i| (at[i] - cap[i]).abs() < 1e-6), "nozzle lands on exact cap: {at:?} vs {cap:?}");
            // Even for a deep cap (0.60 m from center), feet stay outside TRUCK_SIDE (1.28 m).
            let deep_cap = world(0.60, 1.04, 0.72);
            let (clamped, yaw2) = aimed_at_with_hit(eye, (eye, dir), &truck, Some(deep_cap)).expect("hits deep cap");
            let stand = stand_for(clamped, yaw2);
            let [feet_x, _] = in_vehicle(truck.position, truck.heading, [stand.feet[0], 0.0, stand.feet[1]]);
            assert!(feet_x * side >= TRUCK_SIDE + 0.05, "feet clear of truck: {feet_x}");
            let _ = yaw;
        }
    }

    /// The nearest thing met is the pump, facing the truck; nothing met, by the driver.
    #[test]
    fn the_attendant_comes_once_the_hose_is_back() {
        let mut unbilled = 0.0;
        assert_eq!(to_bill(&mut unbilled, false), None);
        // Filled twice with the hose in the hand: nothing yet; back at the pump, one bill of both.
        unbilled += 9.0;
        assert_eq!(to_bill(&mut unbilled, true), None);
        unbilled += 4.0;
        assert_eq!(to_bill(&mut unbilled, true), None);
        assert_eq!(to_bill(&mut unbilled, false), Some(13.0));
        assert_eq!(to_bill(&mut unbilled, false), None);
    }

    #[test]
    fn the_pump_is_the_nearest_thing_beside_the_truck() {
        let truck = truck();
        assert_eq!(pump_rays(&truck).len(), PUMP_ALONG * 4);
        let mut hits = vec![None; PUMP_ALONG * 4];
        hits[2] = Some(3.0);
        hits[PUMP_ALONG + 3] = Some(0.9);
        let (spot, met) = pump_spot(&truck, &hits);
        assert!(met && (spot.at[0] - (100.0 + PUMP_FROM + 0.9 + PUMP_INSIDE)).abs() < 1e-6, "{:?}", spot.at);
        assert!(f64::from(spot.out).sin() > 0.99, "its face to the truck, the world's -x");
        // Something tall is it, though a low box is nearer; a long wall, its middle.
        hits[PUMP_ALONG * 2 + 4] = Some(2.0);
        let (spot, _) = pump_spot(&truck, &hits);
        assert!((spot.at[0] - (100.0 - PUMP_FROM - 2.0 - PUMP_INSIDE)).abs() < 1e-6, "{:?}", spot.at);
        let mut wall = vec![None; PUMP_ALONG * 4];
        wall[..PUMP_ALONG].fill(Some(1.4));
        let (spot, _) = pump_spot(&truck, &wall);
        assert!((spot.at[2] - 200.0 - pump_lanes(&truck)[PUMP_ALONG / 2][1]).abs() < 1e-6, "{:?}", spot.at);
        // Close by, where the player looks.
        // Seen: the nearest; kept as the player looks about, another only once they're over by it.
        let two = [[-3.4, 1.0], [-3.4, -5.0]];
        assert_eq!(seen_pump(&two, [-2.2, 0.0], None).map(|p| p[1].round()), Some(1.0));
        assert_eq!(seen_pump(&two, [-2.2, -1.0], Some([-3.4, 1.1])), None);
        assert_eq!(seen_pump(&two, [-2.2, -4.5], Some([-3.4, 1.1])).map(|p| p[1].round()), Some(-5.0));
        assert_eq!(seen_pump(&[[-3.4, 1.0]], [-2.2, 15.0], None), None, "too far away");
        let (spot, met) = pump_spot(&truck, &[]);
        assert!(!met && (spot.at[0] - (100.0 - PUMP_GUESS)).abs() < 1e-6, "the driver's side");
    }

    #[test]
    fn the_tank_is_full_near_its_size() {
        assert!(full(595.0, 600.0));
        assert!(!full(500.0, 600.0));
        assert!(!full(500.0, 0.0), "its size unknown: the pump says when");
    }

    /// Beside the tank: either side of the truck, behind the cab's doors; not in front, not far, not under it.
    #[test]
    fn the_tank_is_beside_the_truck_behind_the_cab() {
        let truck = truck();
        // Heading 0: the truck's right is the world's +x, its back the world's +z.
        let at = |x: f64, z: f64| [100.0 + x, 0.0, 200.0 + z];
        assert!(by_tank(at(-1.8, 1.0), &truck), "the driver's side");
        assert!(by_tank(at(1.8, 1.0), &truck), "the other side");
        // Not by the fifth wheel: that's coupling's.
        let hook = super::super::freight::hook_back(&truck);
        assert!(!by_tank(at(-1.6, hook), &truck), "by the fifth wheel");
        assert!(!super::super::freight::by_fifth_wheel(at(-1.8, 1.0), &truck), "the tank isn't the fifth wheel's");
        assert!(by_tank(at(1.6, -1.5), &truck), "by the cab's step, under the door");
        assert!(!by_tank(at(-1.8, -3.0), &truck), "in front of the cab");
        assert!(!by_tank(at(-6.0, 1.0), &truck), "far to the side");
        assert!(!by_tank(at(-2.6, 1.0), &truck), "a step away from it");
        assert!(!by_tank(at(0.0, 1.0), &truck), "under the truck");
        assert!(!by_tank(at(-1.8, 9.0), &truck), "behind the truck");
        assert!(!by_tank(at(-1.8, -3.0), &truck), "in front of the cab, again");
    }

    /// The game's own words at a pump, in its languages; not its other notices.
    #[test]
    fn hears_the_game_speak_of_fuel() {
        assert!(says_fuel("Desligue o motor para abastecer"));
        assert!(says_fuel("Pressione Enter para abastecer"));
        assert!(says_fuel("Turn off the engine to refuel"));
        assert!(says_fuel("Motor ausschalten, um zu tanken"));
        assert!(!says_fuel("Pare o veículo!"));
        assert!(!says_fuel("Low fuel"));
        assert!(says_fuel("@@fuel_engine_off@@"));
        assert!(says_fuel("/material/ui/hud/fuel.mat"));
        assert!(!says_fuel("@@low_fuel@@"));
        assert!(!says_fuel("@@trailer_decoupling@@"));
        assert!(!says_fuel("Carreta engatada"));
    }

    /// The pump's panel, not the game's other words of fuel.
    #[test]
    fn knows_the_pumps_panel() {
        assert!(pump_panel(
            "@@refuel_hold@@ <color value=@@clr_sel@@>Enter<color value=@@clr_txt@@><br>@@fuel_price@@ 6,42"
        ));
        // As the game made it (owner's log 2026-11-12, ETS2 1.61, Portuguese).
        assert!(pump_panel(
            "<color value=@@clr_sel@@>@@eurosp@@@@europ@@47@@ds@@6@@unit_mega@@ @@euros@@<br offset=10><color \
             value=@@clr_txt@@>@@gas_station_hint@@ <color value=@@clr_sel@@><color value=@@clr_sel@@>Enter<color \
             value=@@clr_txt@@><br offset=10><color value=@@clr_txt@@>@@diesel_price@@: \
             @@eurosp@@@@europ@@5@@ds@@46@@euros@@<br>@@litres@@: 0.00<br><color value=@@clr_sel@@>@@total_price@@: \
             @@eurosp@@@@europ@@0@@euros@@"
        ));
        assert!(!pump_panel("@@tank_full@@"));
        assert!(!pump_panel(
            "@@stop_engine@@ <color value=@@clr_sel@@><color value=@@clr_sel@@>E<color value=@@clr_txt@@>"
        ));
        assert!(!pump_panel("Abastecendo: aperte E para parar"));
        // Short, by its own keys (owner 2026-11-20: still shown).
        assert!(pump_panel("@@refuel_hold@@ <color value=@@clr_sel@@>Enter<color value=@@clr_txt@@>"));
        assert!(pump_panel("@@gas_station_hint@@ <color value=@@clr_sel@@>Enter"));
        assert!(!pump_panel("@@sleep_hint@@ <color value=@@clr_sel@@>Enter<color value=@@clr_txt@@>"));
        assert!(!pump_panel("@@attach_load@@ <color value=@@clr_sel@@>T<color value=@@clr_txt@@>"));
    }

    #[test]
    fn every_notice_has_its_words() {
        for say in [
            Say::GetOut,
            Say::EngineOff,
            Say::NoFuel,
            Say::AlreadyFull,
            Say::TakeTheHose,
            Say::PutItBack,
            Say::ToTheTank,
            Say::AimIt,
            Say::TooFar,
            Say::EnteredMode,
            Say::Filled(10.0),
            Say::Full(10.0),
            Say::PayAttendant(130.0),
            Say::StillOwed(130.0),
            Say::Paid(477.2),
            Say::LeftUnpaid,
        ] {
            for language in ["pt", "es", "en", "ja"] {
                assert!(!say.text(language, false).is_empty());
            }
        }
        assert_eq!(Say::Full(249.6).text("pt", false).to_str(), Ok("Tanque cheio: 250 litros"));
        assert_eq!(Say::Filled(378.541).text("en", true).to_str(), Ok("Refuelled: 100 gallons"));
    }
}

#[cfg(test)]
mod pump_panel_tests {
    use super::*;

    #[test]
    fn the_pumps_priced_panel_is_known() {
        // The game's words on 2026-11-15, the engine off at the pump.
        let panel = "<color value=@@clr_txt@@>@@diesel_price@@: @@eurosp@@@@europ@@6@@ds@@42@@euros@@<br>@@litres@@: 0.00<br><color value=@@clr_sel@@>@@total_price@@: @@eurosp@@@@europ@@0@@euros@@<br offset=10><color value=@@clr_sel@@>Saldo da conta: @@eurosp@@@@europ@@46@@ds@@3@@unit_mega@@ @@euros@@<br offset=10><color value=@@clr_txt@@>@@refuel_hold@@";
        assert!(pump_panel(panel));
        let full = "<color value=@@clr_txt@@>@@diesel_price@@: @@eurosp@@@@europ@@6@@ds@@42@@euros@@<br>@@litres@@: 20.34<br>@@tank_full@@";
        assert!(!pump_panel(full));
    }
}
