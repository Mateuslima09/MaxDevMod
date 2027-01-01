//! The convenience store walked into, behind its switch still ([`Probe::ShopRoom`], off by default; owner 2026-12-29).
//!
//! E at the shop's door darkens the screen; with it black the room (`westplay_shared::shop_room`) is made far under the
//! door, and the player and the camera are shown in it. The body the game's physics moves stays at the door, still: in the
//! room the plugin moves the player itself, kept out of the walls and of what stands there. E at a shelf or a fridge takes
//! one of what's there (`basket`), gone from its shelf (`shop_stock`) and no more than the backpack takes; E at the clerk has
//! them passed over the scanner one by one, the till's screen showing each (`till_screen`), and E again pays on the phone's
//! page, with the card machine; at the bathroom's door E is a shower and Q the toilet, the screen black for its time; E at
//! the way out goes back (asked twice with anything not paid), the same way, what wasn't paid left there, and
//! the room is let go. What's taken is in a basket in the hand ([`carry`]), until it's paid or left; through the windows a
//! station's yard is seen, by day or by night. Walking ended for any other reason (the truck moving, F8 held), it goes with it (`stop`).
//!
//! [`Probe::ShopRoom`]: crate::probes::Probe::ShopRoom

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use westplay_shared::needs::HAD_ITEMS;
use westplay_shared::shop_room::{
    BASKET_DEEP, BATH, BEEPS_AT, CLERK, CLIP, DOOR, EMPTIED, ENTRY, FULL, GRAMS, GRIPS, HALF, HIGH, LEAD, LETS_GO, MOST_OF_ONE, MOVERS,
    ON_COUNTER, PASS, PASSED, PRICES, REFILLS, SPOTS, TERMINAL, THINGS, TILL, scanning, station,
};

use super::body_sounds::Sound;
use super::indoors::{Eye, Plan, Thing, along, apart};
use super::shop_stock::{self, Left};
use super::{Placement, Walking, notice, person, steps};
use crate::fuel_bubble::BubbleKind;
use crate::log;
use crate::till_screen::{self, Stage};

/// So far under the door (metres): below the map and the sun-shadow cascades of traffic above.
const UNDER: f64 = 320.0;
/// How near a wall or a thing the player comes (metres).
const BODY: f64 = 0.3;
/// The room is waited for, dark, for this long at most once the screen is black (its models read from the disk).
const LOADS: Duration = Duration::from_millis(4000);
/// E does something within this of where one stands for it; the clerk is heard, and the doors named, from farther.
const REACH: f64 = 0.95;
const HEARD: f64 = 4.5;
const NAMED: f64 = 2.6;
/// The screen not black after this long (paused meanwhile): done all the same.
const LONGEST: Duration = Duration::from_secs(2);
/// A shower, and the toilet, the screen black.
const SHOWER: Duration = Duration::from_secs(7);
const TOILET: Duration = Duration::from_secs(5);
/// How far into it the toilet's flushed: heard to its end as the screen clears.
const FLUSHES: Duration = Duration::from_millis(1_400);
/// Asked whether to go without paying: E again within this goes, but not at once (the same press).
const ASKED: Duration = Duration::from_secs(8);
const ASKED_LEAST: Duration = Duration::from_millis(400);
/// Walking off for this long while the till waits to be paid (seconds): everything back in the basket.
const WALKS_OFF: f32 = 0.5;
/// The till's screen says it's paid for this long.
const PAID_SHOWN: Duration = Duration::from_secs(6);
/// At the till the camera is this near, from the chest: to the right, back, up.
const TILL_CAMERA: [f64; 3] = [0.42, 1.4, 0.42];
/// The clerk says something else after this long.
const SAYS: Duration = Duration::from_secs(9);
/// How high over its foot a balloon is drawn (`fuel_bubble`'s own).
const BALLOON: f64 = 2.08;

/// The daylight (`daylight_now`) from which it's day outside.
const DAY: f32 = 0.6;

/// In the room: the hand that carries the basket is made ready; and the basket carried.
static BASKET_SOON: AtomicBool = AtomicBool::new(false);
static BASKET_IN_HAND: AtomicBool = AtomicBool::new(false);
pub(super) fn basket_soon() -> bool {
    BASKET_SOON.load(Ordering::Acquire)
}
pub(super) fn basket_in_hand() -> bool {
    BASKET_IN_HAND.load(Ordering::Acquire)
}
fn say_basket(soon: bool, in_hand: bool) {
    BASKET_SOON.store(soon, Ordering::Release);
    BASKET_IN_HAND.store(in_hand, Ordering::Release);
    crate::held_draw::set_indoors(soon);
    crate::rain::indoors(soon);
}
/// The basket's handle from where the nozzle's hose would leave it in that hand (the nozzle's own space), and how the basket
/// is turned in it, clear of the leg; and where it stands on the floor with the hand busy (right, up, back).
const HANDLE: [f32; 3] = [0.0, 0.066, -0.150];
const TURNED: f32 = 0.3;
const BASKET_BESIDE: [f32; 3] = [0.42, BASKET_DEEP, -0.12];
/// Where the things stand in it (right, back), and how many are shown.
const IN_BASKET: [[f32; 2]; 6] = [[0.027, -0.105], [0.123, -0.095], [0.029, 0.0], [0.125, 0.012], [0.025, 0.105], [0.121, 0.108]];

/// The basket put down before the first is passed (seconds); one passed in this long at most, all of them in about `ALL`;
/// then the total, to be paid.
const SETS_DOWN: f32 = 1.2;
const EACH: std::ops::RangeInclusive<f32> = 2.0..=PASS;
const ALL: f32 = 20.0;
const TOTALS: f32 = 0.9;
/// No more passes than this: more of the same thing go together.
const PASSES: u32 = 10;
/// Of what's passed the last are seen on the counter: where (along it, across it).
const ON_IT: [[f64; 2]; 6] = [[0.0, 0.0], [-0.12, 0.02], [0.03, -0.14], [-0.1, -0.15], [0.02, -0.28], [-0.11, -0.3]];

/// The clerk passing what was taken: each of [`HAD_ITEMS`] and how many, how long since it began (seconds).
struct Scan {
    passes: Vec<(usize, u32)>,
    clock: f32,
}

impl Scan {
    fn of(basket: &[u32; HAD_ITEMS.len()]) -> Self {
        let together = basket.iter().sum::<u32>().div_ceil(PASSES).max(1);
        let passes = basket.iter().enumerate().flat_map(|(item, &count)| {
            (0..count.div_ceil(together)).map(move |k| (item, together.min(count - k * together)))
        });
        Self { passes: passes.collect(), clock: 0.0 }
    }

    fn each(&self) -> f32 {
        (ALL / self.passes.len().max(1) as f32).clamp(*EACH.start(), *EACH.end())
    }

    /// How many are passed, and how far the next is (its whole part, its fraction).
    fn turn(&self) -> f32 {
        ((self.clock - SETS_DOWN) / self.each()).clamp(0.0, self.passes.len() as f32)
    }

    /// How many the scanner has read.
    fn read(&self) -> usize {
        ((self.turn() + 1.0 - BEEPS_AT).floor() as usize).min(self.passes.len())
    }

    /// When the last one is put down.
    fn done_at(&self) -> f32 {
        SETS_DOWN + self.each() * self.passes.len() as f32
    }

    /// All passed: waiting to be paid.
    fn over(&self) -> bool {
        self.clock > self.done_at() + TOTALS
    }

    /// How far in her animation ([`CLIP`]) the clerk is; none: standing.
    fn moves(&self) -> Option<f32> {
        let (before, after) = (self.clock - (SETS_DOWN - LEAD), self.clock - self.done_at());
        if before < 0.0 || after >= LEAD {
            None
        } else if before < LEAD {
            Some(before)
        } else if after >= 0.0 {
            Some(LEAD + PASS + after)
        } else {
            Some(LEAD + PASS * self.turn().fract())
        }
    }

    fn total(&self) -> u32 {
        self.passes[..self.read()].iter().map(|&(item, count)| PRICES[item] * count).sum()
    }
}

/// What's left at one of the shelves' places: as many models as it takes to change with none missing meanwhile.
#[derive(Default)]
struct Pile {
    counts: [u32; 2],
    some: [Option<person::Person>; 2],
    now: usize,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Going {
    In(Instant),
    There,
    /// In the bathroom: a shower, or only the toilet (flushed or not yet).
    Bath(Instant, bool),
    /// At the till, what's taken being passed and paid.
    Till,
    Out(Instant),
}

pub(super) struct Room {
    /// The middle of its floor in the world.
    origin: [f64; 3],
    /// Where the player is in it (`x`, `z`), where they look, and where they looked coming in.
    at: [f64; 2],
    look: f32,
    came: f32,
    going: Going,
    parts: [Option<person::Person>; MOVERS.len()],
    /// What's seen through its windows, two halves: its station's, and which of them they are now.
    outside: [Option<person::Person>; 2],
    station: usize,
    yard: Option<usize>,
    carried: Option<person::Person>,
    piles: [Pile; SPOTS.len()],
    /// The things on their own: in the basket, on the counter, in the clerk's hand.
    loose: [(usize, Option<person::Person>); person::LOOSE],
    /// Whether the toilet's been flushed, this time in the bathroom.
    flushed: bool,
    /// Its models read by the game.
    seen: bool,
    clerk: Option<person::Person>,
    /// The clerk passing things, how long their animation has played, and whether the game has it.
    scanner: Option<person::Person>,
    played: f32,
    no_scanner: bool,
    /// None of the clerk's names is in the game.
    no_clerk: bool,
    /// How long since the clerk was last moved (seconds).
    clock: f32,
    says: (&'static str, Instant),
    /// How many of each of [`HAD_ITEMS`] the player has in hand, and from which places they were taken.
    basket: [u32; HAD_ITEMS.len()],
    taken: Left,
    /// The shop's door, what it had when come into, and the minute it was first bought from.
    door: [f64; 3],
    left: Left,
    since: Option<u32>,
    scan: Option<Scan>,
    /// How near the till the camera is (0 to 1), and how long the player has been walking off from it.
    close: f32,
    eye: Eye,
    walks_off: f32,
    /// Asked whether to go without paying; when and how much was last paid.
    leaving: Option<Instant>,
    paid: Option<(Instant, u32)>,
}

/// What E does where the player is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Spot {
    /// Something taken from one of [`SPOTS`].
    Take(usize),
    Till,
    Bath,
    Door,
}

/// What's by the player: its balloon's foot in the world, in reach, how far.
#[derive(Clone, Copy, Debug)]
pub(super) struct Near {
    pub spot: Spot,
    pub world: [f64; 3],
    pub reach: bool,
    pub far: f32,
}

/// What stands in it, as `indoors` has it.
const IN_THE_WAY: [Thing; THINGS.len()] = {
    let mut things = [([0.0; 4], 0.0, 0.0); THINGS.len()];
    let mut i = 0;
    while i < THINGS.len() {
        things[i] = (THINGS[i].0, 0.0, THINGS[i].1);
        i += 1;
    }
    things
};
const PLAN: Plan = Plan { half: HALF, high: HIGH, body: BODY, things: &IN_THE_WAY };

/// What E does at `at`, looking `yaw`: the nearest of what's in reach, what's looked at before what's behind.
fn within(at: [f64; 2], yaw: f32) -> Option<(Spot, [f64; 3], f64)> {
    let (sin, cos) = f64::from(yaw).sin_cos();
    let taken = SPOTS.iter().enumerate().map(|(i, spot)| (Spot::Take(i), spot.stands, spot.balloon));
    let others = [(Spot::Till, TILL), (Spot::Bath, BATH), (Spot::Door, DOOR)].map(|(spot, (stands, shown))| (spot, stands, shown));
    taken
        .chain(others)
        .filter_map(|(spot, stands, thing)| {
            let far = apart(at, stands);
            let to = [thing[0] - at[0], thing[2] - at[1]];
            let facing = (-sin * to[0] - cos * to[1]) / to[0].hypot(to[1]).max(0.01);
            (far < REACH && facing > 0.1).then_some((spot, thing, far, far + 1.2 * (1.0 - facing)))
        })
        .min_by(|a, b| a.3.total_cmp(&b.3))
        .map(|(spot, thing, far, _)| (spot, thing, far))
}

/// Each of [`HAD_ITEMS`] as its balloon names it.
fn named(item: usize, language: &str) -> &'static str {
    let [pt, es, en] = [
        ["CAFÉ", "CAFÉ", "COFFEE"],
        ["ÁGUA", "AGUA", "WATER"],
        ["REFRIGERANTE", "REFRESCO", "SODA"],
        ["SUCO", "ZUMO", "JUICE"],
        ["ENERGÉTICO", "ENERGÉTICA", "ENERGY DRINK"],
        ["COXINHA", "COXINHA", "CHICKEN SNACK"],
        ["PÃO DE QUEIJO", "PAN DE QUESO", "CHEESE BREAD"],
        ["SANDUÍCHE", "SÁNDWICH", "SANDWICH"],
        ["BATATA", "PATATAS", "CRISPS"],
        ["CHOCOLATE", "CHOCOLATE", "CHOCOLATE"],
        ["CIGARRO", "CIGARRILLOS", "CIGARETTES"],
        ["CERVEJA LATA", "CERVEZA LATA", "BEER CAN"],
        ["CERVEJA GARRAFA", "CERVEZA BOTELLA", "BEER BOTTLE"],
    ][item];
    match language {
        "pt" => pt,
        "es" => es,
        _ => en,
    }
}

#[derive(Clone, Copy)]
enum Says {
    Hello,
    Chat,
    Thanks,
}

/// Something the clerk says, one of a few by chance.
fn said(what: Says, language: &str) -> &'static str {
    let lines: [&'static str; 4] = match (what, language) {
        (Says::Hello, "pt") => ["Olá, tudo bem?", "Opa! Seja bem-vindo!", "Bom te ver por aqui!", "Oi! Fica à vontade."],
        (Says::Chat, "pt") => ["O café acabou de sair!", "A coxinha está quentinha.", "Vai pegar muita estrada hoje?", "O banheiro é ali no fundo."],
        (Says::Thanks, "pt") => ["Obrigada, boa viagem!", "Volte sempre!", "Vai com Deus!", "Dirija com cuidado!"],
        (Says::Hello, "es") => ["¡Hola! ¿Qué tal?", "¡Bienvenido!", "¡Qué gusto verte!", "Hola, estás en tu casa."],
        (Says::Chat, "es") => ["¡El café está recién hecho!", "Todo está calentito.", "¿Mucha ruta hoy?", "El baño está al fondo."],
        (Says::Thanks, "es") => ["¡Gracias, buen viaje!", "¡Vuelve pronto!", "¡Cuídate!", "¡Conduce con cuidado!"],
        (Says::Hello, _) => ["Hi, how are you?", "Welcome!", "Good to see you!", "Hey! Have a look around."],
        (Says::Chat, _) => ["The coffee is fresh!", "The snacks are still hot.", "A long way to go today?", "The bathroom is at the back."],
        (Says::Thanks, _) => ["Thanks, safe travels!", "See you soon!", "Take care!", "Drive safely!"],
    };
    let chance = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.subsec_micros());
    lines[chance as usize / 7 % lines.len()]
}

impl Room {
    /// Coming in by a door the player stands at (`feet`), looking `yaw`: the screen darkens.
    pub(super) fn enter(feet: [f64; 3], yaw: f32, door: [f64; 3]) -> Self {
        crate::fade::start();
        log!("shop room: going in at {feet:.1?}");
        let (left, since) = shop_stock::of(door);
        let origin = [feet[0] - ENTRY[0], feet[1] - UNDER, feet[2] - ENTRY[1]];
        Self {
            origin,
            at: ENTRY,
            look: 0.0,
            came: yaw,
            going: Going::In(Instant::now()),
            parts: [const { None }; MOVERS.len()],
            outside: [const { None }; 2],
            station: station(door),
            yard: None,
            carried: None,
            piles: std::array::from_fn(|_| Pile::default()),
            loose: [const { (0, None) }; person::LOOSE],
            flushed: false,
            seen: false,
            clerk: None,
            scanner: None,
            played: 0.0,
            no_scanner: false,
            no_clerk: false,
            clock: 0.0,
            says: (said(Says::Hello, notice::language()), Instant::now()),
            basket: [0; HAD_ITEMS.len()],
            taken: [0; SPOTS.len()],
            door,
            left,
            since,
            scan: None,
            close: 0.0,
            eye: Eye::new(),
            walks_off: 0.0,
            leaving: None,
            paid: None,
        }
    }

    /// The player shown in it (not still at the door, the screen darkening).
    pub(super) fn there(&self) -> bool {
        !matches!(self.going, Going::In(_))
    }

    /// E at the way out: with anything not paid in hand it's asked first, and E again goes without it.
    pub(super) fn ask_to_leave(&mut self) {
        match self.leaving {
            None if self.has_any() => self.leaving = Some(Instant::now()),
            Some(asked) if asked.elapsed() < ASKED_LEAST => {}
            _ => self.leave(),
        }
    }

    pub(super) fn leave(&mut self) {
        if self.going == Going::There {
            crate::fade::start();
            self.going = Going::Out(Instant::now());
        }
    }

    /// Into the bathroom, the screen black: a shower, or only the toilet.
    pub(super) fn bathroom(&mut self, shower: bool) {
        if self.going == Going::There {
            crate::fade::start();
            self.flushed = false;
            self.going = Going::Bath(Instant::now(), shower);
        }
    }

    /// How many are left at one of its places.
    fn still(&self, spot: usize) -> u32 {
        self.left[spot].saturating_sub(self.taken[spot])
    }

    /// Whether one more of `item` goes in the backpack, with what's in hand; `None`: nobody said how much it takes.
    fn fits(&self, item: usize) -> bool {
        let room = crate::bridge::get().and_then(|bridge| bridge.host.bag_room.load(Ordering::Acquire).checked_sub(1));
        room.is_none_or(|room| heavy(&self.basket) + GRAMS[item] <= room)
    }

    /// One more in hand of what's at `spot`, if there's any and it can be carried.
    pub(super) fn take(&mut self, spot: usize) {
        let item = SPOTS[spot].item;
        if self.going == Going::There && self.still(spot) > 0 && self.basket[item] < MOST_OF_ONE && self.fits(item) {
            self.basket[item] += 1;
            self.taken[spot] += 1;
            steps::body(Sound::Take, 0.6);
            self.tell_basket();
        }
    }

    pub(super) fn has_any(&self) -> bool {
        self.basket.iter().any(|&count| count > 0)
    }

    /// The basket put on the counter, the clerk passing what's in it; whether there's anything to pass.
    pub(super) fn scan(&mut self) -> bool {
        if self.scan.is_none() && self.going == Going::There && self.has_any() {
            self.scan = Some(Scan::of(&self.basket));
            self.going = Going::Till;
        }
        self.scan.is_some()
    }

    pub(super) fn scanning(&self) -> bool {
        self.scan.is_some()
    }

    /// Everything passed, the till waiting to be paid.
    pub(super) fn waiting(&self) -> bool {
        self.scan.as_ref().is_some_and(Scan::over)
    }

    /// Paid: it's in the backpack now, and no more on the shelves. (Nothing in hand: bought on the page, told by it.)
    pub(super) fn paid(&mut self) {
        if self.has_any() {
            self.paid = Some((Instant::now(), total(&self.basket)));
            self.left = std::array::from_fn(|i| self.still(i));
            shop_stock::keep(self.door, self.left, self.since);
        }
        (self.left, self.since) = shop_stock::of(self.door);
        self.basket = [0; HAD_ITEMS.len()];
        self.taken = [0; SPOTS.len()];
        self.not_paid();
        self.tell_basket();
        self.says = (said(Says::Thanks, notice::language()), Instant::now());
    }

    /// Not paid: all of it back in the basket, in hand.
    pub(super) fn not_paid(&mut self) {
        self.scan = None;
        self.walks_off = 0.0;
        if self.going == Going::Till {
            self.going = Going::There;
        }
    }

    fn tell_basket(&self) {
        let Some(bridge) = crate::bridge::get() else { return };
        for (slot, &count) in bridge.plugin.shop_basket.iter().zip(&self.basket) {
            slot.store(count, Ordering::Release);
        }
    }

    pub(super) fn walk(&mut self, way: Option<[f64; 2]>, look: f32, speed: f32, dt: f32) {
        self.look = look;
        self.clock += dt;
        let near = if self.going == Going::Till { 1.0 } else { 0.0 };
        self.close += (near - self.close) * (1.0 - (-4.0 * dt).exp());
        self.walks_off = if way.is_some() && self.waiting() { self.walks_off + dt } else { 0.0 };
        if self.walks_off > WALKS_OFF {
            self.not_paid();
        }
        if self.going == Going::There
            && let Some(way) = way
        {
            self.at = PLAN.stepped(self.at, way.map(|w| w * f64::from(speed * dt)));
        }
    }

    fn world(&self, own: [f64; 3]) -> [f64; 3] {
        std::array::from_fn(|i| self.origin[i] + own[i])
    }

    /// Where the player's feet are, in the world.
    pub(super) fn feet(&self) -> [f64; 3] {
        self.world([self.at[0], 0.0, self.at[1]])
    }

    /// The third-person camera, from the player's chest to where it would be outside, kept in the room; over the shoulder at
    /// the till.
    pub(super) fn camera(&mut self, chest: [f64; 3], to: [f64; 3], dt: f32) -> [f64; 3] {
        let own = |p: [f64; 3]| -> [f64; 3] { std::array::from_fn(|i| p[i] - self.origin[i]) };
        let (chest, to) = (own(chest), own(to));
        let (sin, cos) = f64::from(self.look).sin_cos();
        let walks = self.eye.behind(&PLAN, self.look, chest, to, dt);
        let [right, back, up] = TILL_CAMERA;
        let near = [chest[0] + cos * right + sin * back, chest[1] + up, chest[2] - sin * right + cos * back];
        let till = along(chest, near, PLAN.clear(chest, near));
        let close = f64::from(self.close * self.close * (3.0 - 2.0 * self.close));
        self.world(along(walks, till, close))
    }

    /// What's by the player: what E does there, or the clerk, or a door, from farther.
    pub(super) fn near(&self) -> Option<Near> {
        let balloon = |[x, y, z]: [f64; 3]| self.world([x, y + 0.25 - BALLOON, z]);
        if self.going == Going::Till {
            // (Nothing to do till it's all passed.)
            return self.waiting().then(|| Near { spot: Spot::Till, world: balloon(TERMINAL), reach: true, far: 1.0 });
        }
        if self.going != Going::There {
            return None;
        }
        if let Some((spot, thing, far)) = within(self.at, self.look) {
            return Some(Near { spot, world: balloon(thing), reach: true, far: far as f32 });
        }
        [(Spot::Till, TILL, HEARD), (Spot::Bath, BATH, NAMED), (Spot::Door, DOOR, NAMED)]
            .into_iter()
            .map(|(spot, (stands, shown), from)| (spot, shown, apart(self.at, stands), from))
            .filter(|(.., far, from)| far < from)
            .min_by(|a, b| a.2.total_cmp(&b.2))
            .map(|(spot, shown, far, _)| Near { spot, world: balloon(shown), reach: false, far: far as f32 })
    }

    /// The balloon of what's `near`: its kind and its words (a shelf's: the name, a line, the price).
    pub(super) fn words(&self, near: &Near, language: &str) -> (BubbleKind, String) {
        let sign = money();
        match near.spot {
            Spot::Take(spot) => {
                let item = SPOTS[spot].item;
                if let Some(why) = self.why_not(spot, language) {
                    return (BubbleKind::ShopEmpty, format!("{}\n{why}", named(item, language)));
                }
                let held = match (self.basket[item], language) {
                    (0, _) => String::new(),
                    (count, "pt") => format!(" · {count} na cesta"),
                    (count, "es") => format!(" · {count} en la cesta"),
                    (count, _) => format!(" · {count} in basket"),
                };
                (BubbleKind::ShopShelf, format!("{}\n{sign} {}{held}", named(item, language), PRICES[item]))
            }
            Spot::Till if near.reach && self.has_any() => {
                (BubbleKind::ShopPay, format!("Total: {sign} {}", total(&self.basket)))
            }
            Spot::Till => (BubbleKind::ShopClerk, self.says.0.to_owned()),
            Spot::Bath => (BubbleKind::ShopBath, String::new()),
            Spot::Door if self.leaving.is_some() => {
                let words = match language {
                    "pt" => "Você não levará os produtos",
                    "es" => "No te llevarás los productos",
                    _ => "You won't take the products",
                };
                (BubbleKind::ShopLeave, words.to_owned())
            }
            Spot::Door => (BubbleKind::ShopDoor, String::new()),
        }
    }

    /// Why nothing can be taken at `spot`, if so.
    fn why_not(&self, spot: usize, language: &str) -> Option<String> {
        let item = SPOTS[spot].item;
        if self.still(spot) == 0 && self.taken[spot] == 0 {
            let more = self.since.map_or(REFILLS, |since| (since + REFILLS).saturating_sub(shop_stock::now())).div_ceil(60).max(1);
            return Some(match language {
                "pt" => format!("Acabou · repõe em {more} h"),
                "es" => format!("Agotado · llega en {more} h"),
                _ => format!("Sold out · back in {more} h"),
            });
        }
        let words = if self.still(spot) == 0 {
            ["Você pegou todos", "Los tienes todos", "You have them all"]
        } else if self.basket[item] >= MOST_OF_ONE {
            ["Máximo de 10 por compra", "Máximo 10 por compra", "10 at most"]
        } else if !self.fits(item) {
            ["Mochila cheia", "Mochila llena", "Backpack full"]
        } else {
            return None;
        };
        let [pt, es, en] = words;
        Some(match language { "pt" => pt, "es" => es, _ => en }.to_owned())
    }

    /// What's left on the shelves, each place's; the one shown kept until the next is read by the game.
    ///
    /// # Safety
    /// On the game's main thread.
    unsafe fn show_piles(&mut self, people: &person::Game, shown: bool) {
        for (i, spot) in SPOTS.iter().enumerate() {
            let want = if shown { self.still(i).min(FULL[spot.item]) } else { 0 };
            let foot = self.world(spot.run);
            let at = Placement::at(foot, (spot.faces / 360.0) as f32);
            let pile = &mut self.piles[i];
            let put = |pile: &mut Pile, which: usize, count: u32| {
                // SAFETY: this function's contract; each as this made it, let go before it's another.
                unsafe {
                    if pile.counts[which] != count {
                        person::goods_at(people, i * 2 + which, (spot.item, 0), &mut pile.some[which], None);
                        pile.counts[which] = count;
                    }
                    person::goods_at(people, i * 2 + which, (spot.item, count), &mut pile.some[which], (count > 0).then_some(&at))
                }
            };
            let (now, other) = (pile.now, 1 - pile.now);
            if pile.counts[now] == want {
                put(pile, now, want);
                put(pile, other, 0);
                continue;
            }
            let made = put(pile, other, want);
            if want == 0 || !made || pile.some[other].as_mut().is_some_and(|next| person::ready(people, next)) {
                put(pile, now, 0);
                pile.now = other;
            } else {
                let count = pile.counts[now];
                put(pile, now, count);
            }
        }
    }

    /// The things on their own this frame (what each is, where, which way it's turned), and no others.
    ///
    /// # Safety
    /// On the game's main thread.
    unsafe fn show_loose(&mut self, people: &person::Game, things: &[Option<(usize, [f64; 3], f32)>]) {
        for (i, (item, one)) in self.loose.iter_mut().enumerate() {
            let slot = person::PILES + i;
            // SAFETY: this function's contract; each as this made it, let go before it's another.
            unsafe {
                match things.get(i).copied().flatten() {
                    Some((now, at, yaw)) => {
                        if now != *item {
                            person::goods_at(people, slot, (*item, 0), one, None);
                            *item = now;
                        }
                        person::goods_at(people, slot, (now, 0), one, Some(&Placement::at(at, yaw / std::f32::consts::TAU)));
                    }
                    None => {
                        person::goods_at(people, slot, (*item, 0), one, None);
                    }
                }
            }
        }
    }

    /// What's passed so far on the counter (after the basket's own places), and what's in the clerk's hand (last).
    fn on_counter(&self) -> Vec<Option<(usize, [f64; 3], f32)>> {
        let mut things = vec![None; person::LOOSE];
        let Some(scan) = &self.scan else { return things };
        let turn = scan.turn();
        let (passed, share) = (turn as usize, turn.fract());
        let hand = |share: f32| {
            // (Their right is `z` here, looking along `x`.)
            let [right, up, ahead] = scanning(share).map(f64::from);
            [CLERK[0] + ahead, up, CLERK[1] + right]
        };
        let place = |k: usize| {
            let [along, across] = ON_IT[k % ON_IT.len()];
            [PASSED[0] + across, ON_COUNTER, PASSED[1] + along]
        };
        for k in passed.saturating_sub(ON_IT.len())..passed {
            things[IN_BASKET.len() + k % ON_IT.len()] = Some((scan.passes[k].0, self.world(place(k)), 0.4 * k as f32 + 1.4));
        }
        if let Some(&(item, _)) = scan.passes.get(passed).filter(|_| share > GRIPS) {
            let own = if share < LETS_GO {
                hand(share)
            } else {
                // Let go of: slid to its place.
                let (from, to, s) = (hand(LETS_GO), place(passed), f64::from((share - LETS_GO) / (1.0 - LETS_GO)));
                std::array::from_fn(|i| from[i] + (to[i] - from[i]) * s)
            };
            things[person::LOOSE - 1] = Some((item, self.world(own), 0.4 * passed as f32 + 1.4));
        }
        things
    }

    /// Its models made and kept there, every frame (the game draws none it hasn't updated: owner 2026-12-29, the room made
    /// once wasn't seen), or let go; the clerk behind the counter too. Whether its walls are as asked.
    ///
    /// # Safety
    /// On the game's main thread.
    pub(super) unsafe fn show(&mut self, people: &person::Game, shown: bool) -> bool {
        let at = Placement::at(self.origin, 0.0);
        let mut walls = true;
        for (i, part) in self.parts.iter_mut().enumerate() {
            // SAFETY: this function's contract; the part as this made it.
            let done = unsafe { person::room_at(people, i, part, shown.then_some(&at)) };
            walls &= done || i > 0;
        }
        let day = crate::bridge::get().is_none_or(|bridge| crate::brake_smoke::daylight_now(bridge) >= DAY);
        let yard = self.station * 4 + if day { 0 } else { 2 };
        let same = self.yard.replace(yard).is_none_or(|was| was == yard);
        for (i, part) in self.outside.iter_mut().enumerate() {
            // SAFETY: as above; let go before it's another.
            unsafe {
                if !same {
                    person::outside_at(people, i, yard + i, part, None);
                }
                person::outside_at(people, i, yard + i, part, shown.then_some(&at));
            }
        }
        // SAFETY: as above.
        unsafe {
            self.show_piles(people, shown);
            if !shown {
                person::basket_at(people, &mut self.carried, None);
                self.show_loose(people, &[]);
            }
        }
        let dt = std::mem::take(&mut self.clock).min(0.1);
        let mut passing = None;
        if let Some(scan) = &mut self.scan {
            let read = scan.read();
            scan.clock += dt;
            if scan.read() > read {
                steps::body(Sound::Beep, 0.5);
            }
            passing = scan.moves();
        }
        self.show_screen(shown);
        // Looking along `x`, to who pays.
        let at = Placement::at(self.world([CLERK[0], 0.0, CLERK[1]]), -0.25);
        // SAFETY: as above, the clerk as this made them.
        unsafe {
            match &mut self.clerk {
                Some(clerk) if shown => {
                    person::place_clerk(people, clerk, &at, dt);
                }
                None if shown && walls && !self.no_clerk => match person::show_clerk(people, &at, &["wm_idle", "wp_clk1_idle", "work_idle"]) {
                    Ok(clerk) => self.clerk = Some(clerk),
                    Err(why) => {
                        log!("shop room: no clerk: {why}");
                        self.no_clerk = true;
                    }
                },
                _ => {}
            }
            // (Made with the room, not drawn: read by the time it's wanted. Forward only, round and round it.)
            match &mut self.scanner {
                Some(scanner) if shown => {
                    let to = passing.unwrap_or(0.0);
                    person::place_scanner(people, scanner, &at, (to - self.played).rem_euclid(CLIP), passing.is_some());
                    self.played = to;
                }
                None if shown && self.clerk.is_some() && !self.no_scanner => match person::make_scanner(people, &at) {
                    Ok(scanner) => self.scanner = Some(scanner),
                    Err(why) => {
                        log!("shop room: the clerk doesn't pass things: {why}");
                        self.no_scanner = true;
                    }
                },
                _ => {}
            }
            if !shown {
                if let Some(clerk) = self.clerk.take() {
                    person::hide_clerk(people, clerk);
                }
                if let Some(scanner) = self.scanner.take() {
                    person::hide_scanner(people, scanner);
                }
            }
        }
        walls
    }

    /// The till's screen: what's been passed, the total, whether it waits to be paid.
    fn show_screen(&self, shown: bool) {
        if !shown {
            till_screen::set(None);
            return;
        }
        let language = notice::language();
        let lines = |passes: &[(usize, u32)]| passes.iter().map(|&(item, count)| (format!("{count}x {}", named(item, language)), PRICES[item] * count)).collect();
        let (stage, lines, total) = match (&self.scan, self.paid) {
            (Some(scan), _) => (if scan.over() { Stage::Waiting } else { Stage::Passing }, lines(&scan.passes[..scan.read()]), scan.total()),
            (None, Some((when, total))) if when.elapsed() < PAID_SHOWN => (Stage::Paid, Vec::new(), total),
            _ => (Stage::Free, Vec::new(), 0),
        };
        till_screen::set(Some((self.origin, till_screen::Shown { stage, lines, total, sign: money(), language })));
    }

    /// Whether the game has all its models read, to be drawn.
    fn seen(&mut self, people: &person::Game) -> bool {
        let piles = self.piles.iter_mut().flat_map(|pile| &mut pile.some);
        self.parts.iter_mut().chain(&mut self.outside).chain(piles).flatten().all(|part| person::ready(people, part))
    }
}

/// The game's own money's sign: what's paid is in it.
fn money() -> &'static str {
    if crate::log::game_is_ats() { "$" } else { "€" }
}

fn total(basket: &[u32; HAD_ITEMS.len()]) -> u32 {
    basket.iter().zip(PRICES).map(|(count, price)| count * price).sum()
}

/// What so many of each weigh (grams).
fn heavy(basket: &[u32; HAD_ITEMS.len()]) -> u32 {
    basket.iter().zip(GRAMS).map(|(count, grams)| count * grams).sum()
}

/// What each of the shop's things has left, for its page.
pub(super) fn tell_stock(left: &Left) {
    let Some(bridge) = crate::bridge::get() else { return };
    for (slot, count) in bridge.plugin.shop_stock.iter().zip(shop_stock::by_item(left)) {
        slot.store(count + 1, Ordering::Release);
    }
}

/// What's shown in the basket: one of each first, then the more there are of them.
fn in_basket(basket: &[u32; HAD_ITEMS.len()]) -> Vec<usize> {
    (0..MOST_OF_ONE).flat_map(|n| (0..basket.len()).filter(move |&item| basket[item] > n)).take(IN_BASKET.len()).collect()
}

/// What's shown in each place of a basket that had `had`, `left` of it still there: each where it was, none moved up.
fn still_in(had: &[u32; HAD_ITEMS.len()], left: &[u32; HAD_ITEMS.len()]) -> Vec<Option<usize>> {
    let mut before = [0; HAD_ITEMS.len()];
    let shown = in_basket(had).into_iter().map(|item| {
        before[item] += 1;
        (before[item] <= left[item]).then_some(item)
    });
    shown.collect()
}

/// The basket this frame, once the player is where they are: in the hand of a person shown carrying it, or on the floor by
/// them with that hand busy; and what's in it, standing on its floor.
///
/// # Safety
/// On the game's main thread, `walking` as `start` made it, `feet` where the person was put this frame.
pub(super) unsafe fn carry(walking: &mut Walking, people: Option<&person::Game>, feet: [f64; 3]) {
    let hand = walking.person.as_ref().and_then(person::Body::basket_end);
    let yaw = walking.body_yaw;
    let (Some(room), Some(people)) = (walking.room.as_mut(), people) else { return };
    if !room.there() || !room.has_any() {
        // SAFETY: this function's contract.
        unsafe {
            person::basket_at(people, &mut room.carried, None);
            room.show_loose(people, &[]);
        }
        return;
    }
    let mut inside = room.basket;
    let (at, turned) = match (&room.scan, hand) {
        (Some(scan), _) => {
            for &(item, count) in &scan.passes[..((scan.turn() + 1.0 - GRIPS) as usize).min(scan.passes.len())] {
                inside[item] = inside[item].saturating_sub(count);
            }
            (room.world([EMPTIED[0], ON_COUNTER + f64::from(BASKET_DEEP), EMPTIED[1]]), 0.0)
        }
        (None, Some([x, y, z, dx, _, dz])) => {
            let hand = yaw + dx.atan2(dz);
            (super::place_of(super::place_of(feet, yaw, [x, y, z]), hand, HANDLE), hand + TURNED)
        }
        (None, None) => (super::place_of(feet, yaw, BASKET_BESIDE), yaw + TURNED),
    };
    let mut things = room.on_counter();
    for (slot, (item, [right, back])) in things.iter_mut().zip(still_in(&room.basket, &inside).into_iter().zip(IN_BASKET)) {
        *slot = item.map(|item| (item, super::place_of(at, turned, [right, 0.012 - BASKET_DEEP, back]), turned + 0.5 * item as f32));
    }
    // SAFETY: as above.
    unsafe {
        person::basket_at(people, &mut room.carried, Some(&Placement::at(at, turned / std::f32::consts::TAU)));
        room.show_loose(people, &things);
    }
}

/// What came of a frame with the room.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Came {
    Nothing,
    /// The room couldn't be made: the shop as before.
    NoRoom,
}

/// Once a frame while there's a room: what's behind the black screen changed.
///
/// # Safety
/// On the game's main thread, `walking` as `start` made it.
pub(super) unsafe fn frame(walking: &mut Walking, people: Option<&person::Game>) -> Came {
    let Some(room) = walking.room.as_mut() else { return Came::Nothing };
    say_basket(true, room.there() && room.has_any() && !room.scanning());
    let due = |since: Instant| crate::fade::covered() || since.elapsed() > LONGEST;
    // (From the first dark frame on: read by the time it's looked at.)
    // SAFETY: this function's contract.
    let made = people.is_some_and(|people| unsafe { room.show(people, true) });
    let seen = made && people.is_some_and(|people| room.seen(people));
    if seen && !std::mem::replace(&mut room.seen, true) {
        log!("shop room: its models read");
    }
    if room.leaving.is_some_and(|asked| asked.elapsed() > ASKED) || !room.near().is_some_and(|near| near.reach && near.spot == Spot::Door) {
        room.leaving = None;
    }
    match room.going {
        Going::In(since) if due(since) => {
            if made && !seen && since.elapsed() < LOADS {
                crate::fade::stay_dark();
                return Came::Nothing;
            }
            if !made {
                if let Some(people) = people {
                    // SAFETY: as above.
                    unsafe { room.show(people, false) };
                }
                walking.room = None;
                say_basket(false, false);
                log!("shop room: not made (the mod's files older, or the game doesn't take them)");
                return Came::NoRoom;
            }
            room.going = Going::There;
            room.says.1 = Instant::now();
            room.tell_basket();
            log!("shop room: in, its floor at {:.1?}, its models {}", room.origin, if seen { "read" } else { "not read yet" });
            turned(walking, 0.0);
        }
        Going::Bath(since, shower) if due(since) => {
            let long = if shower { SHOWER } else { TOILET };
            if since.elapsed() < long {
                crate::fade::stay_dark();
                crate::fade::say(Some(match (notice::language(), shower) {
                    ("pt", true) => "Tomando banho...",
                    ("es", true) => "Duchándose...",
                    (_, true) => "Taking a shower...",
                    ("pt", false) => "Usando o banheiro...",
                    ("es", false) => "Usando el baño...",
                    (_, false) => "Using the toilet...",
                }));
                if shower {
                    let left = (long - since.elapsed()).as_secs_f32();
                    steps::body_loop(Sound::Shower, (left / 0.8).min(1.0) * 0.8);
                } else if since.elapsed() >= FLUSHES && !std::mem::replace(&mut room.flushed, true) {
                    // (No water running meanwhile: owner 2026-12-30, "I'm not having a shower".)
                    steps::body(Sound::Flush, 0.8);
                }
                return Came::Nothing;
            }
            crate::fade::say(None);
            steps::body_loop(Sound::Shower, 0.0);
            room.going = Going::There;
            if let Some(bridge) = crate::bridge::get() {
                if shower {
                    bridge.plugin.washed.fetch_add(1, Ordering::AcqRel);
                } else {
                    // (Percent: all of it.)
                    bridge.plugin.relieved.fetch_add(100, Ordering::AcqRel);
                }
            }
            log!("shop room: {}", if shower { "washed" } else { "used the toilet" });
            // Out of the bathroom, its door behind.
            turned(walking, std::f32::consts::PI);
        }
        Going::Till => {
            if room.scan.is_none() {
                room.not_paid();
            }
        }
        Going::Out(since) if due(since) => {
            let back = room.came + std::f32::consts::PI;
            if let Some(people) = people {
                // SAFETY: as above.
                unsafe { room.show(people, false) };
            }
            // (What wasn't paid is back on its shelf: the stock is kept only when something's sold.)
            room.basket = [0; HAD_ITEMS.len()];
            room.tell_basket();
            walking.room = None;
            say_basket(false, false);
            log!("shop room: out");
            turned(walking, back);
        }
        _ => {
            if room.says.1.elapsed() > SAYS {
                room.says = (said(Says::Chat, notice::language()), Instant::now());
            }
        }
    }
    Came::Nothing
}

/// The room gone with the walking: nothing of it goes on.
pub(super) fn ended() {
    say_basket(false, false);
    till_screen::set(None);
    crate::fade::say(None);
    steps::body_loop(Sound::Shower, 0.0);
    steps::body_loop(Sound::Stream, 0.0);
    if let Some(bridge) = crate::bridge::get() {
        bridge.plugin.shop_basket.iter().for_each(|slot| slot.store(0, Ordering::Release));
    }
}

/// The player put somewhere else at once, facing `yaw`: nothing carried over from where they were.
pub(super) fn turned(walking: &mut Walking, yaw: f32) {
    let yaw = yaw.rem_euclid(std::f32::consts::TAU);
    (walking.look_yaw, walking.look_pitch, walking.body_yaw) = (yaw, 0.0, yaw);
    (walking.turn_rate, walking.lean, walking.pushed_for, walking.camera_reach) = (0.0, 0.0, 0.0, 0.0);
    (walking.moving, walking.last_at, walking.last_steps) = (false, None, None);
    crate::ray::camera_stop();
}

#[cfg(test)]
mod tests {
    use super::super::indoors::{inside, way};
    use super::*;

    const UNDER_LAMPS: f64 = 2.5;

    fn free(at: [f64; 2]) -> bool {
        PLAN.free(at)
    }
    fn stepped(at: [f64; 2], by: [f64; 2]) -> [f64; 2] {
        PLAN.stepped(at, by)
    }
    fn clear(from: [f64; 3], to: [f64; 3]) -> f64 {
        PLAN.clear(from, to)
    }

    /// Looking from `at` to `to`.
    fn looking(at: [f64; 2], to: [f64; 3]) -> f32 {
        (at[0] - to[0]).atan2(at[1] - to[2]) as f32
    }

    #[test]
    fn one_walks_everywhere_there_is_something_and_into_nothing() {
        let stands: Vec<[f64; 2]> =
            SPOTS.iter().map(|spot| spot.stands).chain([ENTRY, DOOR.0, BATH.0, TILL.0]).collect();
        // Every one of them reached from the door, a tenth of a metre at a time.
        let cell = |at: [f64; 2]| ((at[0] * 10.0).round() as i32, (at[1] * 10.0).round() as i32);
        let mut seen = std::collections::HashSet::from([cell(ENTRY)]);
        let mut next = vec![cell(ENTRY)];
        while let Some((x, z)) = next.pop() {
            for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let to = (x + dx, z + dz);
                if free([f64::from(to.0) / 10.0, f64::from(to.1) / 10.0]) && seen.insert(to) {
                    next.push(to);
                }
            }
        }
        for at in stands {
            assert!(free(at), "{at:?}");
            let (x, z) = cell(at);
            assert!((-1..=1).any(|dx| (-1..=1).any(|dz| seen.contains(&(x + dx, z + dz)))), "{at:?} not reached");
        }
        // Every way from the door, long enough to cross the room: never out of it nor in a thing.
        for k in 0..64 {
            let (sin, cos) = (f64::from(k) * 0.1).sin_cos();
            let mut now = ENTRY;
            for _ in 0..800 {
                now = stepped(now, [cos * 0.05, sin * 0.05]);
                assert!(free(now), "{now:?}");
            }
        }
    }

    #[test]
    fn each_thing_is_taken_where_one_stands_looking_at_it() {
        for (i, spot) in SPOTS.iter().enumerate() {
            let got = within(spot.stands, looking(spot.stands, spot.balloon)).map(|(spot, ..)| spot);
            assert_eq!(got, Some(Spot::Take(i)), "{} at {:?}", HAD_ITEMS[spot.item], spot.stands);
        }
        for (spot, (stands, shown)) in [(Spot::Till, TILL), (Spot::Bath, BATH), (Spot::Door, DOOR)] {
            assert_eq!(within(stands, looking(stands, shown)).map(|(spot, ..)| spot), Some(spot));
        }
        // Just come in: nothing yet.
        assert_eq!(within(ENTRY, 0.0), None);
    }

    #[test]
    fn the_basket_shows_one_of_each_before_more_of_the_same() {
        let mut basket = [0; HAD_ITEMS.len()];
        assert!(in_basket(&basket).is_empty());
        (basket[1], basket[8]) = (MOST_OF_ONE.min(3), 1);
        assert_eq!(in_basket(&basket)[..3], [1, 8, 1]);
        basket = [MOST_OF_ONE; HAD_ITEMS.len()];
        assert_eq!(in_basket(&basket), [0, 1, 2, 3, 4, 5]);
    }

    #[test]
    fn what_stays_in_the_basket_stays_where_it_was() {
        let (mut had, mut left) = ([0; HAD_ITEMS.len()], [0; HAD_ITEMS.len()]);
        (had[1], had[3], had[4]) = (2, 1, 1);
        assert_eq!(still_in(&had, &had), [Some(1), Some(3), Some(4), Some(1)]);
        (left[3], left[4]) = (1, 1);
        assert_eq!(still_in(&had, &left), [None, Some(3), Some(4), None]);
    }

    #[test]
    fn each_thing_is_passed_and_read_once_and_not_for_long() {
        for counts in [[0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0], [1, 2, 0, 3, 0, 0, 1, 0, 0, 0, 0, 2, 0], [10; HAD_ITEMS.len()]] {
            let mut scan = Scan::of(&counts);
            let mut passed = [0; HAD_ITEMS.len()];
            scan.passes.iter().for_each(|&(item, count)| passed[item] += count);
            assert_eq!(passed, counts);
            let (mut beeps, mut read, mut was) = (0, 0, None::<f32>);
            while !scan.over() {
                scan.clock += 1.0 / 60.0;
                assert!(scan.read() == read || scan.read() == read + 1);
                beeps += scan.read() - read;
                read = scan.read();
                // Her animation goes on from where it was, but for the start of the next pass.
                let moves = scan.moves();
                if let (Some(a), Some(b)) = (was, moves) {
                    assert!((b > a && b - a < 0.06) || (b < LEAD + 0.06 && a > LEAD + PASS - 0.06), "{a} to {b}");
                }
                assert!(moves.is_none_or(|at| (0.0..CLIP).contains(&at)));
                was = moves;
            }
            assert_eq!(was, None);
            assert_eq!(beeps, scan.passes.len());
            assert_eq!(scan.total(), counts.iter().zip(PRICES).map(|(count, price)| count * price).sum::<u32>());
            assert!(scan.clock < 30.0, "{}", scan.clock);
        }
    }

    #[test]
    fn a_shelf_runs_out_and_what_is_not_paid_goes_back() {
        let mut room = Room::enter([0.0; 3], 0.0, [1.0e7, 0.0, 1.0e7]);
        room.going = Going::There;
        let hot = SPOTS.iter().position(|spot| spot.item == 7).unwrap();
        for _ in 0..20 {
            room.take(hot);
        }
        assert_eq!((room.basket[7], room.still(hot)), (FULL[7], 0));
        assert_eq!(room.why_not(hot, "pt").as_deref(), Some("Você pegou todos"));
        assert!(room.scan() && room.scanning());
        room.not_paid();
        assert!(!room.scanning() && room.going == Going::There && room.has_any());
        // Going without paying is asked first.
        room.ask_to_leave();
        assert!(room.leaving.is_some() && room.going == Going::There);
        room.ask_to_leave();
        assert_eq!(room.going, Going::There);
        (room.left[hot], room.taken, room.since) = (0, [0; SPOTS.len()], None);
        assert_eq!(room.why_not(hot, "pt").as_deref(), Some("Acabou · repõe em 6 h"));
    }

    #[test]
    fn the_keys_go_where_one_looks() {
        let near = |a: Option<[f64; 2]>, b: [f64; 2]| a.is_some_and(|a| (a[0] - b[0]).hypot(a[1] - b[1]) < 1e-6);
        assert_eq!(way(0, 1.0), None);
        assert_eq!(way(0b0011, 1.0), None);
        assert!(near(way(0b0001, 0.0), [0.0, -1.0]) && near(way(0b1000, 0.0), [1.0, 0.0]) && near(way(0b0100, 0.0), [-1.0, 0.0]));
        let quarter = std::f32::consts::FRAC_PI_2;
        assert!(way(0b0001, quarter).is_some_and(|w| (w[0] + 1.0).abs() < 1e-6 && w[1].abs() < 1e-6));
    }

    /// Wherever one stands and turns: in the room, out of things, never in the player's own head, and never thrown about.
    #[test]
    fn the_camera_goes_round_the_player_smoothly() {
        const DT: f32 = 1.0 / 60.0;
        let mut room = Room::enter([0.0; 3], 0.0, [1.0e7, 0.0, 1.0e7]);
        for stands in SPOTS.iter().map(|spot| spot.stands).chain([ENTRY, DOOR.0, BATH.0, [-5.6, 2.6], [5.0, -3.9]]) {
            if !free(stands) {
                continue;
            }
            for down in [-0.3, 0.17, 0.9] {
                let (mut was, mut near): (Option<[f64; 3]>, u32) = (None, 0);
                for k in 0..720 {
                    room.look = (f64::from(k) * std::f64::consts::TAU / 360.0) as f32;
                    let (sin, cos) = f64::from(room.look).sin_cos();
                    let (level, up) = (4.8 * f64::cos(down), 4.8 * f64::sin(down));
                    let chest = room.world([stands[0], 1.25, stands[1]]);
                    let to = [chest[0] + sin * level, (chest[1] + 0.5 + up).max(room.origin[1] + 0.3), chest[2] + cos * level];
                    let at = room.camera(chest, to, DT);
                    let own: [f64; 3] = std::array::from_fn(|i| at[i] - room.origin[i]);
                    assert!(own[0].abs() < HALF[0] && own[2].abs() < HALF[1] && own[1] <= UNDER_LAMPS, "{own:?}");
                    assert!(!THINGS.iter().any(|(t, high)| own[1] < *high && inside([own[0], own[2]], *t, 0.0)), "{own:?}");
                    // (Half a turn for it to settle.)
                    if k > 180 {
                        let off = (own[0] - stands[0]).hypot(own[2] - stands[1]);
                        // (Over the head, going from one shoulder to the other in a corner: only for a moment.)
                        near = if off > 0.3 { 0 } else { near + 1 };
                        assert!(near < 12, "{off} at {stands:?}, turned {}", room.look);
                        let step = was.map_or(0.0, |was| (0..3).map(|i| (at[i] - was[i]).powi(2)).sum::<f64>().sqrt());
                        assert!(step < 0.6, "{step} at {stands:?}, turned {}", room.look);
                    }
                    was = Some(at);
                }
            }
        }
    }

    #[test]
    fn the_camera_stays_in_the_room() {
        for stands in [ENTRY, TILL.0, BATH.0, [2.5, 0.0]] {
            for k in 0..64 {
                let (sin, cos) = (f64::from(k) * 0.1).sin_cos();
                let from = [stands[0], 1.25, stands[1]];
                let to = [from[0] + sin * 4.8, 2.4, from[2] + cos * 4.8];
                let share = clear(from, to);
                let at: [f64; 3] = std::array::from_fn(|i| from[i] + (to[i] - from[i]) * share);
                assert!(at[0].abs() < HALF[0] && at[2].abs() < HALF[1] && at[1] < HIGH, "{at:?}");
                assert!(!THINGS.iter().any(|(t, high)| at[1] < *high && inside([at[0], at[2]], *t, 0.0)), "{at:?}");
            }
        }
    }
}
