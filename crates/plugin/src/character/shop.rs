//! The convenience store of a fuel station (owner 2026-12-28): once the truck has stood at a pump, the building near it
//! is looked for with rays through the game's physics (a wide wall, from the ground to over the pumps); a balloon at it,
//! and E there (or anywhere along that wall) opens the shop on the phone's page (`NOTE_SHOP`, as the papers are). None found: the balloon is by the
//! truck, so there's a shop at every station, and it's looked for again from where the player walks. A coach or a lorry at
//! the pumps is lower than a building and hides it: the rays over them say where one is, and a low wall no longer than
//! they are is none. The player may mark it instead (owner 2026-12-29: "I see the door, it's easier"): Alt+E where they
//! stand puts it there for good, on any ground, kept in `WestPlay\\conveniencias.txt`; there again takes it away. A marked
//! one goes before what's found, and the phone can leave only those. What's bought is paid by the app through `bank` (`BankAction::Pay`).

use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use windows::Win32::UI::Input::KeyboardAndMouse::VIRTUAL_KEY;

use westplay_shared::NOTE_SHOP;

use super::freight::apart;
use super::room::{self, Room, Spot};
use super::shop_stock;
use super::{PLACEMENT, Placement, State, notice, really_down};
use crate::hints::Action;
use crate::log;
use crate::telemetry::Truck;

/// The rays go out all round, this many, this far (metres), at these heights over the ground: over the pumps, and under
/// a parked trailer's floor (a building's wall is met by both, at about the same distance).
const DIRECTIONS: usize = 144;
const FAR: f64 = 60.0;
const HIGH: f64 = 2.5;
const LOW: f64 = 0.7;
/// Over any coach or lorry (4 m), under a pump's roof (5 m).
const OVER: f64 = 4.2;
const RAYS: usize = DIRECTIONS * 3;
const UPRIGHT: f64 = 0.6;
/// The rays under one over the vehicles stop this much sooner (metres) at something in front of the wall; less is a slope.
const IN_FRONT: f64 = 2.5;
/// A low wall longer than any coach (15 m).
const LONG: f64 = 15.5;
/// None found, it's looked for again this far from where it was last, so many times.
const AGAIN: f64 = 8.0;
const TIMES: u32 = 12;
/// So many a frame.
const AT_ONCE: usize = 48;
/// The rays may go only once the game has taken the plugin's others well (`ray`'s guard: after an update that's some
/// seconds on foot; owner 2026-12-29: given up before that, the shop was by the truck). Not one answered after this long
/// on foot: by the truck meanwhile, and still asked for.
const MEANWHILE: Duration = Duration::from_secs(45);
/// No whole answer this long after the first: no building.
const WAIT: Duration = Duration::from_secs(8);
/// A wall: this wide, this flat, no nearer than this, its points no farther apart than this (metres).
const WIDE: std::ops::RangeInclusive<f64> = 5.0..=45.0;
const FLAT: f64 = 0.3;
const NEAREST: f64 = 5.0;
/// (A pump in front hides the wall's foot for several metres.)
const GAP: f64 = 9.0;
/// The balloon stands this far out of the wall.
const OUT: f64 = 0.5;

/// Another pump this near the first is the same station; the truck or the player this far from it, it's left.
const SAME_STATION: f64 = 60.0;
const LEFT: f64 = 250.0;
/// E opens the shop within this of its balloon, seen from this far.
const REACH: f64 = 3.0;
const SEEN: f64 = 80.0;
/// The notice that there's a shop, this long after getting out.
const SAY_AFTER: Duration = Duration::from_secs(3);
const USE_KEY: (u16, u32) = (b'E' as u16, 0x12);
/// Only the toilet, at the bathroom's door (E there is a shower: owner 2026-12-30).
pub(super) const TOILET_KEY: (u16, u32) = (b'Q' as u16, 0x10);
/// A marked store is there within this of it, nothing else looked for; one marked this near another moves it.
const MARKED: f64 = 100.0;

/// The key that marks was pressed.
static MARK: AtomicBool = AtomicBool::new(false);

pub(super) fn mark() {
    MARK.store(true, Ordering::Release);
}

/// The stores the player marked (on the ground), and the pump they were last told how to at.
struct Marks {
    places: Vec<[f64; 3]>,
    told: Option<[f64; 3]>,
}

static MARKS: Mutex<Option<Marks>> = Mutex::new(None);

fn file() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("WestPlay").join("conveniencias.txt"))
}

pub(super) fn read_places(text: &str) -> Vec<[f64; 3]> {
    let place = |line: &str| {
        let mut numbers = line.split_whitespace().map(|n| n.parse::<f64>().ok().filter(|n| n.is_finite()));
        Some([numbers.next()??, numbers.next()??, numbers.next()??])
    };
    text.lines().filter_map(place).collect()
}

pub(super) fn write_places(places: &[[f64; 3]]) -> String {
    places.iter().map(|[x, y, z]| format!("{x:.2} {y:.2} {z:.2}\n")).collect()
}

fn nearest(places: &[[f64; 3]], from: [f64; 3]) -> Option<[f64; 3]> {
    places.iter().copied().filter(|p| apart(*p, from) < MARKED).min_by(|a, b| apart(*a, from).total_cmp(&apart(*b, from)))
}

/// Marked at `feet`: put there (moving the one near), or, standing at it, taken away. Whether there's one there now.
fn toggle_at(places: &mut Vec<[f64; 3]>, feet: [f64; 3]) -> bool {
    let on_it = nearest(places, feet).is_some_and(|p| apart(p, feet) < REACH);
    places.retain(|p| apart(*p, feet) >= MARKED);
    if !on_it {
        places.push(feet);
    }
    !on_it
}

impl Marks {
    fn load() -> Self {
        let text = file().and_then(|file| std::fs::read_to_string(file).ok()).unwrap_or_default();
        Self { places: read_places(&text), told: None }
    }

    fn save(&self) {
        let Some(file) = file() else { return };
        let new = file.with_extension("novo");
        let kept = std::fs::write(&new, write_places(&self.places)).and_then(|()| std::fs::rename(&new, &file));
        if let Err(e) = kept {
            log!("shop: the marked ones not kept: {e}");
        }
    }
}

/// The key that marks (the shop's or the pump's), as the player reads it.
pub(super) fn mark_key(keybind: westplay_shared::Keybind) -> Option<String> {
    let host = &crate::bridge::get()?.host;
    let (key, held) = westplay_shared::keybind_of(host.keybind_slot(keybind).load(Ordering::Acquire))?;
    let key = crate::hints::key_name(key);
    Some(if held { format!("{} + {key}", crate::hints::key_name(host.interaction_key.load(Ordering::Acquire))) } else { key })
}

/// # Safety
/// On the game's main thread.
pub(super) unsafe fn tell(state: &State, words: &str) {
    let Ok(words) = std::ffi::CString::new(words) else { return };
    let game = state.game.as_ref().and_then(|game| game.as_ref());
    if let Some(notices) = game.and_then(|game| game.notices.as_ref()) {
        // SAFETY: this function's contract.
        unsafe { notices.show(&words, notice::ANNOUNCEMENT) };
    }
}

pub(super) struct Shop {
    /// Where the truck stood at the pump.
    station: [f64; 3],
    /// Where the rays go out from (its ground), and how many times they have.
    eye: Option<[f64; 3]>,
    times: u32,
    /// The rays' answers so far, and since when they've been asked.
    hits: Vec<Option<f32>>,
    asked: bool,
    since: Instant,
    /// Where its balloon is, on the ground; the wall it's at, from end to end; and whether that's the rays' last word.
    door: Option<[f64; 3]>,
    front: Option<[[f64; 2]; 2]>,
    looked: bool,
    /// The ground there taken from the player's own feet.
    grounded: bool,
    open: bool,
    offered: bool,
    was_use: AtomicBool,
    was_toilet: AtomicBool,
    out_since: Option<Instant>,
    said: bool,
    /// Where the player marked it.
    marked: bool,
}

impl Shop {
    fn at(station: [f64; 3]) -> Self {
        Self {
            station,
            eye: None,
            times: 1,
            hits: Vec::new(),
            asked: false,
            since: Instant::now(),
            door: None,
            front: None,
            looked: false,
            grounded: false,
            open: false,
            offered: false,
            was_use: AtomicBool::new(true),
            was_toilet: AtomicBool::new(true),
            out_since: None,
            said: false,
            marked: false,
        }
    }

    fn marked(place: [f64; 3]) -> Self {
        Self { door: Some(place), looked: true, grounded: true, marked: true, ..Self::at(place) }
    }
}

fn direction(k: usize) -> [f64; 2] {
    let (s, c) = (k as f64 / DIRECTIONS as f64 * std::f64::consts::TAU).sin_cos();
    [s, c]
}

/// Every ray (from, to), the high ones first.
fn rays(station: [f64; 3], ground: f64) -> Vec<([f64; 3], [f64; 3])> {
    let [x, _, z] = station;
    let all = |high: f64| {
        (0..DIRECTIONS).map(move |k| {
            let [dx, dz] = direction(k);
            ([x, ground + high, z], [x + dx * FAR, ground + high, z + dz * FAR])
        })
    };
    all(HIGH).chain(all(LOW)).chain(all(OVER)).collect()
}

/// The nearest building's wall among the rays' answers, its two ends from where they were cast: one taller than any
/// vehicle, or with none of those, any.
fn wall(hits: &[Option<f32>]) -> Option<[[f64; 2]; 2]> {
    let long = |&[a, b]: &[[f64; 2]; 2]| (a[0] - b[0]).hypot(a[1] - b[1]) >= LONG;
    wall_of(hits, true).or_else(|| wall_of(hits, false).filter(long))
}

fn wall_of(hits: &[Option<f32>], tall: bool) -> Option<[[f64; 2]; 2]> {
    let (high, low) = (hits.get(..DIRECTIONS)?, hits.get(DIRECTIONS..DIRECTIONS * 2)?);
    let over = hits.get(DIRECTIONS * 2..RAYS);
    let point = |k: usize| -> Option<[f64; 2]> {
        let k = k % DIRECTIONS;
        let [dx, dz] = direction(k);
        if tall {
            // Met over the vehicles, and the wall's going down from there: or something in front of it, hiding that.
            let far = f64::from(over?[k]?);
            let down = |met: Option<f32>| {
                met.is_some_and(|met| (far - f64::from(met)).abs() <= UPRIGHT || f64::from(met) < far - IN_FRONT)
            };
            return (far >= NEAREST && down(high[k]) && down(low[k])).then_some([dx * far, dz * far]);
        }
        let (far, under) = (f64::from(high[k]?), f64::from(low[k]?));
        (far >= NEAREST && (far - under).abs() <= UPRIGHT).then_some([dx * far, dz * far])
    };
    let apart = |a: [f64; 2], b: [f64; 2]| (a[0] - b[0]).hypot(a[1] - b[1]);
    let mut best: Option<([[f64; 2]; 2], f64)> = None;
    for first in 0..DIRECTIONS {
        let Some(from) = point(first) else { continue };
        let mut line = vec![from];
        for k in first + 1..first + DIRECTIONS / 2 {
            // A door or a post in front breaks no wall, a wide opening does.
            let Some(next) = point(k) else { continue };
            let wide = apart(from, next);
            let off = |p: &[f64; 2]| {
                let (ax, az) = (next[0] - from[0], next[1] - from[1]);
                ((p[0] - from[0]) * az - (p[1] - from[1]) * ax).abs() / wide.max(0.01)
            };
            let last = *line.last().unwrap_or(&from);
            if apart(last, next) > GAP {
                // Beyond the wall already, or something off to its side: only the wall's own points count.
                continue;
            }
            if line.iter().all(|p| off(p) <= FLAT) {
                line.push(next);
            }
        }
        let to = *line.last().unwrap_or(&from);
        let wide = apart(from, to);
        if line.len() < 4 || !WIDE.contains(&wide) {
            continue;
        }
        let middle = middle([from, to]);
        let far = middle[0].hypot(middle[1]);
        // The nearest; of one wall's parts, the widest.
        let cost = far - wide * 0.5;
        if best.is_none_or(|(_, before)| cost < before) {
            best = Some(([from, to], cost));
        }
    }
    best.map(|(ends, _)| ends)
}

fn middle([a, b]: [[f64; 2]; 2]) -> [f64; 2] {
    [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0]
}

/// How far `player` is from the wall between `a` and `b`, along the ground.
fn from_front(player: [f64; 3], [a, b]: [[f64; 2]; 2]) -> f64 {
    let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
    let along = ((player[0] - a[0]) * dx + (player[2] - a[1]) * dz) / (dx * dx + dz * dz).max(1e-6);
    let t = along.clamp(0.0, 1.0);
    (player[0] - a[0] - dx * t).hypot(player[2] - a[1] - dz * t)
}

/// The balloon's place at the wall, a little out of it to the pumps.
fn door_at(station: [f64; 3], ground: f64, [x, z]: [f64; 2]) -> [f64; 3] {
    let far = x.hypot(z).max(0.01);
    let share = (far - OUT) / far;
    [station[0] + x * share, ground, station[2] + z * share]
}

/// With no building: ahead of the truck, to the driver's side.
fn by_truck(truck: &Truck) -> [f64; 3] {
    let side = if truck.head[0] > 0.0 { 1.0 } else { -1.0 };
    let [x, _, z] =
        super::freight::from_vehicle(truck.position, truck.heading, [side * 3.5, f64::from(truck.head[2]) - 7.0]);
    [x, super::freight::truck_ground(truck), z]
}

/// What E does by the shop, for the key hints bar.
pub(super) fn offer(state: &State) -> Option<Action> {
    // (The card machine or the shelves' page up: E is the page's.)
    if state.shop.as_ref().is_some_and(|shop| shop.open) {
        return None;
    }
    if let Some(room) = state.walking.as_ref().and_then(|walking| walking.room.as_ref()) {
        return room.near().filter(|near| near.reach).map(|near| match near.spot {
            Spot::Take(_) => Action::TakeProduct,
            Spot::Till if room.has_any() => Action::PayShop,
            Spot::Till => Action::BuyAtShop,
            Spot::Bath => Action::UseBathroom,
            Spot::Door => Action::LeaveShop,
        });
    }
    state.shop.as_ref().filter(|shop| shop.offered).map(|_| Action::EnterShop)
}

/// The balloon: its place, E in reach, how far.
pub(super) fn bubble(shop: Option<&Shop>, player: [f64; 3]) -> Option<([f64; 3], bool, f32)> {
    let shop = shop.filter(|shop| !shop.open)?;
    let door = shop.door?;
    let far = apart(player, door);
    (far < SEEN && !super::refuel::hands_full()).then_some((door, shop.offered, far as f32))
}

/// The shop put away, if it's on the screen.
pub(super) fn shutdown(state: &mut State) {
    if let Some(shop) = state.shop.take()
        && shop.open
    {
        close();
    }
}

fn close() {
    if let Some(bridge) = crate::bridge::get() {
        let _ = bridge.plugin.note_wanted.compare_exchange(NOTE_SHOP, 0, Ordering::AcqRel, Ordering::Acquire);
    }
    super::HELD_STILL.store(false, Ordering::Release);
}

/// The shop on the phone's page.
fn open(shop: &mut Shop, bridge: &westplay_shared::Bridge) {
    if let Some(door) = shop.door {
        room::tell_stock(&shop_stock::of(door).0);
    }
    bridge.host.note_done.store(0, Ordering::Release);
    bridge.plugin.note_wanted.store(NOTE_SHOP, Ordering::Release);
    super::HELD_STILL.store(true, Ordering::Release);
    shop.open = true;
    shop.offered = false;
    log!("shop: entered");
}

/// The frame of the shop's room (`room`), if the player's in one: E at its counter and at its door. Whether they are.
///
/// # Safety
/// As [`frame`].
unsafe fn in_room(state: &mut State, bridge: &westplay_shared::Bridge) -> bool {
    let Some(walking) = state.walking.as_mut().filter(|walking| walking.room.is_some()) else { return false };
    let people = state.game.as_ref().and_then(Option::as_ref).and_then(|game| game.people.as_ref());
    // SAFETY: this function's contract.
    let came = unsafe { room::frame(walking, people) };
    let free = bridge.plugin.note_wanted.load(Ordering::Acquire) == 0 && !crate::bridge::paper_out();
    let Some(shop) = state.shop.as_mut() else {
        // Its shop gone (marked otherwise, turned off): out.
        if let Some(room) = walking.room.as_mut() {
            room.leave();
        }
        return true;
    };
    shop.offered = false;
    let use_down = crate::d3d::game_has_keys() && really_down(VIRTUAL_KEY(super::virtual_key(USE_KEY)));
    let pressed = crate::input::newly_down(&shop.was_use, use_down) && !crate::input::interaction_active();
    let toilet_down = crate::d3d::game_has_keys() && really_down(VIRTUAL_KEY(super::virtual_key(TOILET_KEY)));
    let toilet = crate::input::newly_down(&shop.was_toilet, toilet_down) && !crate::input::interaction_active();
    if came == room::Came::NoRoom {
        open(shop, bridge);
        return true;
    }
    let Some(room) = walking.room.as_mut() else { return true };
    if !crate::probes::on(crate::probes::Probe::ShopRoom) {
        room.leave();
    } else if let Some(near) = room.near().filter(|near| near.reach)
        && (pressed || toilet)
        && free
        && !super::at_gesture()
    {
        match near.spot {
            Spot::Bath => room.bathroom(pressed),
            _ if !pressed => {}
            Spot::Take(item) => room.take(item),
            // (What's taken is passed over the scanner first; then E again pays, with the card machine.)
            Spot::Till if !room.waiting() && room.scan() => {}
            Spot::Till => open(shop, bridge),
            Spot::Door => room.ask_to_leave(),
        }
    }
    true
}

/// Once a frame, at its end, after `refuel`'s and `inspection`'s.
///
/// # Safety
/// On the game's main thread, at the end of a frame.
pub(super) unsafe fn frame(state: &mut State) {
    let mark = MARK.swap(false, Ordering::AcqRel);
    if !super::enabled() || crate::truckersmp::loaded() || !crate::needs::shops() {
        shutdown(state);
        super::marked::tell(super::marked::SHOPS, &[], [0.0; 3]);
        // (In its room meanwhile: out of it.)
        if let Some(bridge) = crate::bridge::get() {
            // SAFETY: on the game's main thread (this function's contract).
            unsafe { in_room(state, bridge) };
        }
        return;
    }
    let Some(bridge) = crate::bridge::get() else { return };
    let truck = crate::telemetry::truck();
    let busy = super::freight::offer(state).is_some()
        || super::refuel::offer(state).is_some()
        || super::refuel::hands_full()
        || super::refuel::in_mode(state);
    let on_foot = state.walking.as_ref().filter(|walking| walking.climb.is_none() && walking.descend.is_none());
    // SAFETY: the walking camera is held (one reference); read guarded.
    let player = on_foot.and_then(|walking| unsafe { super::read::<Placement>(walking.camera as usize + PLACEMENT) });
    let player = player.map(|placement| placement.world());

    // On the screen: until the app says it was left.
    if let Some(shop) = state.shop.as_mut()
        && shop.open
    {
        let done = bridge.host.note_done.swap(0, Ordering::AcqRel);
        let taken = bridge.plugin.note_wanted.load(Ordering::Acquire) != NOTE_SHOP;
        if done != 0 || taken || player.is_none() || !crate::bridge::host_alive() {
            shop.open = false;
            close();
            // Bought on its page, off its shelves: what was taken in its room is less already.
            let in_hand = state.walking.as_ref().and_then(|w| w.room.as_ref()).is_some_and(Room::has_any);
            if done == NOTE_SHOP
                && !in_hand
                && let Some(door) = shop.door
            {
                let bought = bridge.host.shop_bought.each_ref().map(|count| count.load(Ordering::Acquire));
                let (mut left, since) = shop_stock::of(door);
                shop_stock::less(&mut left, &bought);
                shop_stock::keep(door, left, since);
            }
            log!("shop: left{}", if done == NOTE_SHOP { ", all paid" } else { "" });
        }
        // The room behind the page kept as it is.
        if let Some(walking) = state.walking.as_mut()
            && let Some(room) = walking.room.as_mut()
        {
            if done == NOTE_SHOP {
                room.paid();
            }
            // (Closed without paying: the till goes on waiting.)
            let people = state.game.as_ref().and_then(Option::as_ref).and_then(|game| game.people.as_ref());
            if let Some(people) = people.filter(|_| room.there()) {
                // SAFETY: on the game's main thread (this function's contract).
                unsafe { room.show(people, true) };
            }
        }
        return;
    }
    if crate::telemetry::paused() {
        return;
    }
    // SAFETY: on the game's main thread (this function's contract).
    if unsafe { in_room(state, bridge) } {
        return;
    }
    // (In the hotel: nothing of the station's.)
    if state.walking.as_ref().is_some_and(|walking| walking.stay.is_some()) {
        if let Some(shop) = state.shop.as_mut() {
            shop.offered = false;
        }
        return;
    }

    let told = bridge.host.at_pump.load(Ordering::Acquire) == 1;
    let at_pump = truck.speed.abs() < 0.5 && (told || super::refuel::at_a_pump());
    let here = player.unwrap_or(truck.position);
    let mut marks = MARKS.lock().unwrap_or_else(|e| e.into_inner());
    let marks = marks.get_or_insert_with(Marks::load);
    // (By a pump or the papers E is theirs.)
    if mark
        && !busy
        && let Some(player) = player
    {
        let there = toggle_at(&mut marks.places, [player[0], player[1] - super::EYE_HEIGHT, player[2]]);
        marks.save();
        shutdown(state);
        log!("shop: {} here by the player, {} in all", if there { "marked" } else { "unmarked" }, marks.places.len());
        let words = match (notice::language(), there) {
            ("pt", true) => "Conveni\u{ea}ncia marcada aqui: aperte E para entrar",
            ("pt", false) => "Marca da conveni\u{ea}ncia apagada",
            ("es", true) => "Tienda marcada aqu\u{ed}: pulsa E para entrar",
            ("es", false) => "Marca de la tienda borrada",
            (_, true) => "Shop marked here: press E to enter",
            (_, false) => "Shop mark removed",
        };
        // SAFETY: on the game's main thread (this function's contract).
        unsafe { tell(state, words) };
    }
    super::marked::tell(super::marked::SHOPS, &marks.places, here);
    // (Or a friend's, of the multiplayer.)
    let marked = nearest(&marks.places, here).or_else(|| nearest(&super::marked::friends(super::marked::SHOPS), here));
    let auto = crate::needs::shops_found();
    if let Some(place) = marked {
        if !state.shop.as_ref().is_some_and(|shop| shop.marked && shop.station == place) {
            shutdown(state);
            state.shop = Some(Shop { said: mark, ..Shop::marked(place) });
        }
    } else if state.shop.as_ref().is_some_and(|shop| shop.marked || !auto) {
        shutdown(state);
    }
    // Only marked ones, and none here yet: how to, once on foot at a pump.
    if at_pump && marked.is_none() && !auto && player.is_some() && !busy && !marks.told.is_some_and(|p| apart(p, truck.position) < SAME_STATION) {
        marks.told = Some(truck.position);
        if let Some(key) = mark_key(westplay_shared::Keybind::Shop) {
            let words = match notice::language() {
                "pt" => format!("V\u{e1} at\u{e9} a porta da conveni\u{ea}ncia e aperte {key} para marcar"),
                "es" => format!("Ve a la puerta de la tienda y pulsa {key} para marcarla"),
                _ => format!("Go to the shop's door and press {key} to mark it"),
            };
            // SAFETY: as above.
            unsafe { tell(state, &words) };
        }
    }
    let known = state.shop.as_ref().is_some_and(|shop| apart(shop.station, truck.position) < SAME_STATION);
    if at_pump && !known && marked.is_none() && auto {
        shutdown(state);
        state.shop = Some(Shop::at(truck.position));
        // An answer to another place's rays isn't this one's.
        crate::ray::shop_answer();
    }
    let Some(shop) = state.shop.as_mut() else { return };
    if apart(shop.station, player.unwrap_or(truck.position)) > LEFT {
        state.shop = None;
        return;
    }

    // None found from there: again from where the player has walked to, past what hid it.
    if shop.looked
        && shop.front.is_none()
        && shop.times < TIMES
        && let (Some(player), Some(eye)) = (player, shop.eye)
        && apart(player, eye) > AGAIN
        && apart(player, shop.station) < SAME_STATION
    {
        shop.eye = Some([player[0], player[1] - super::EYE_HEIGHT, player[2]]);
        shop.times += 1;
        shop.hits.clear();
        (shop.looked, shop.asked) = (false, false);
    }
    if !shop.looked {
        let ground = || shop.station[1] - truck.position[1] + super::freight::truck_ground(&truck);
        let eye = *shop.eye.get_or_insert_with(|| [shop.station[0], ground(), shop.station[2]]);
        if shop.asked
            && let Some(answer) = crate::ray::shop_answer()
        {
            if shop.hits.is_empty() {
                shop.since = Instant::now();
            }
            shop.hits.extend(answer);
            shop.asked = false;
        }
        let whole = shop.hits.len() >= RAYS;
        if whole || (!shop.hits.is_empty() && shop.since.elapsed() > WAIT) {
            let met = shop.hits.iter().flatten().count();
            let over = shop.hits.iter().skip(DIRECTIONS * 2).flatten().count();
            let door = match wall(&shop.hits) {
                Some(ends) => {
                    let (middle, wide) = (middle(ends), (ends[0][0] - ends[1][0]).hypot(ends[0][1] - ends[1][1]));
                    let higher = if wall_of(&shop.hits, true).is_some() { "over" } else { "not over" };
                    log!(
                        "shop: a building {:.1} m away, its wall {wide:.1} m wide, {higher} {OVER} m high (look {}, {met} rays met something, {over} over the vehicles)",
                        middle[0].hypot(middle[1]),
                        shop.times
                    );
                    shop.front = Some(ends.map(|[x, z]| [eye[0] + x, eye[2] + z]));
                    Some(door_at(eye, eye[1], middle))
                }
                None => {
                    log!("shop: no building found (look {}, {} answers, {met} met something, {over} over the vehicles)", shop.times, shop.hits.len());
                    shop.door.is_none().then(|| by_truck(&truck))
                }
            };
            shop.looked = true;
            if door.is_some() {
                (shop.door, shop.grounded) = (door, false);
            }
        } else if !shop.asked {
            let all = rays(eye, eye[1]);
            let from = shop.hits.len();
            crate::ray::shop_ask(&all[from..(from + AT_ONCE).min(all.len())]);
            shop.asked = true;
        } else if shop.door.is_none() && shop.hits.is_empty() && shop.out_since.is_some_and(|out| out.elapsed() > MEANWHILE) {
            log!("shop: no ray answered yet: by the truck meanwhile");
            shop.door = Some(by_truck(&truck));
        }
    }

    // On foot: E by its balloon.
    shop.offered = false;
    if player.is_none() {
        shop.out_since = None;
    } else {
        shop.out_since.get_or_insert_with(Instant::now);
    }
    let use_down = crate::d3d::game_has_keys() && really_down(VIRTUAL_KEY(super::virtual_key(USE_KEY)));
    let pressed = crate::input::newly_down(&shop.was_use, use_down);
    let (Some(player), Some(door)) = (player, shop.door.as_mut()) else { return };
    let far = apart(player, *door);
    if !shop.grounded && far < 8.0 {
        door[1] = player[1] - super::EYE_HEIGHT;
        shop.grounded = true;
    }
    let out_since = *shop.out_since.get_or_insert_with(Instant::now);
    let say = !shop.said && out_since.elapsed() > SAY_AFTER && !busy && far < SEEN;
    shop.said |= say;
    let free = bridge.plugin.note_wanted.load(Ordering::Acquire) == 0 && !crate::bridge::paper_out();
    let near = shop.front.map_or(far, |front| from_front(player, front).min(far));
    shop.offered = near < REACH && !busy && free;
    if shop.offered && pressed && !crate::input::interaction_active() {
        // Walked into, with its test on (`room`); not in the middle of a gesture or a jump.
        let walked_into = crate::probes::on(crate::probes::Probe::ShopRoom);
        match state.walking.as_mut().filter(|_| walked_into) {
            Some(walking) if !super::at_gesture() && !walking.airborne && !super::RUN_OVER.load(Ordering::Acquire) => {
                let feet = [player[0], player[1] - super::EYE_HEIGHT, player[2]];
                walking.room = Some(Room::enter(feet, walking.look_yaw, *door));
                shop.offered = false;
            }
            Some(_) => {}
            None => open(shop, bridge),
        }
    }
    if say {
        let words = match notice::language() {
            "pt" => "Tem conveni\u{ea}ncia aqui: siga o bal\u{e3}ozinho e aperte E",
            "es" => "Hay una tienda aqu\u{ed}: sigue el globo y pulsa E",
            _ => "There's a shop here: follow the balloon and press E",
        };
        // SAFETY: on the game's main thread (this function's contract).
        unsafe { tell(state, words) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The rays' answers among upright boxes (their corners x0, z0, x1, z1; from and to which height).
    fn among(boxes: &[([f64; 4], f64, f64)]) -> Vec<Option<f32>> {
        let cast = |high: f64, k: usize| {
            let [dx, dz] = direction(k);
            let met = boxes.iter().filter(|b| (b.1..=b.2).contains(&high)).filter_map(|([x0, z0, x1, z1], ..)| {
                let span = |d: f64, a: f64, b: f64| {
                    if d.abs() < 1e-9 {
                        return if a <= 0.0 && 0.0 <= b { (f64::MIN, f64::MAX) } else { (f64::MAX, f64::MIN) };
                    }
                    ((a / d).min(b / d), (a / d).max(b / d))
                };
                let ((a, b), (c, d)) = (span(dx, *x0, *x1), span(dz, *z0, *z1));
                let (near, far) = (a.max(c), b.min(d));
                (near <= far && near > 0.0 && near < FAR).then_some(near as f32)
            });
            met.min_by(f32::total_cmp)
        };
        [HIGH, LOW, OVER].into_iter().flat_map(|high| (0..DIRECTIONS).map(move |k| (high, k))).map(|(h, k)| cast(h, k)).collect()
    }

    const PUMP: ([f64; 4], f64, f64) = ([3.0, -0.4, 3.6, 0.4], 0.0, 2.1);
    const COLUMN: ([f64; 4], f64, f64) = ([6.0, -4.0, 6.5, -3.5], 0.0, 5.0);
    const STORE: ([f64; 4], f64, f64) = ([20.0, -7.0, 28.0, 7.0], 0.0, 4.6);

    fn wall(hits: &[Option<f32>]) -> Option<([f64; 2], f64)> {
        super::wall(hits).map(|[a, b]| (middle([a, b]), (a[0] - b[0]).hypot(a[1] - b[1])))
    }

    /// The owner's station (2026-12-29): a coach at the next pump, nearer than the store.
    #[test]
    fn a_coach_at_the_pumps_is_not_the_shop() {
        let coach = ([5.5, -9.0, 8.0, 3.0], 0.0, 3.7);
        let (middle, wide) = wall(&among(&[PUMP, coach, ([14.0, -16.0, 30.0, 16.0], 0.0, 4.6)])).expect("a wall");
        assert!((middle[0] - 14.0).abs() < 0.5 && wide > 5.0, "{middle:?} {wide}");
        // All of the store hidden behind it: seen over it.
        let coach = ([5.5, -6.0, 8.0, 6.3], 0.0, 3.7);
        let (middle, _) = wall(&among(&[PUMP, coach, ([20.0, -7.0, 30.0, 7.0], 0.0, 4.6)])).expect("a wall");
        assert!((middle[0] - 20.0).abs() < 0.5, "{middle:?}");
        // And with a store no higher than the coach, or none, the coach isn't one; a long low store is.
        assert_eq!(wall(&among(&[PUMP, coach, ([20.0, -7.0, 30.0, 7.0], 0.0, 3.2)])), None);
        assert_eq!(wall(&among(&[PUMP, coach])), None);
        assert!(wall(&among(&[PUMP, ([20.0, -10.0, 28.0, 10.0], 0.0, 3.2)])).is_some());
    }

    #[test]
    fn marked_moved_and_taken_away() {
        let mut places = Vec::new();
        assert!(toggle_at(&mut places, [10.0, 5.0, 20.0]));
        assert!(toggle_at(&mut places, [900.0, 5.0, 20.0]));
        // Another door of the same station: moved there, the other station's left alone.
        assert!(toggle_at(&mut places, [40.0, 5.0, 20.0]));
        assert_eq!(places, [[900.0, 5.0, 20.0], [40.0, 5.0, 20.0]]);
        assert_eq!(nearest(&places, [60.0, 5.0, 20.0]), Some([40.0, 5.0, 20.0]));
        assert_eq!(nearest(&places, [400.0, 5.0, 20.0]), None);
        // Kept, whatever else is in the file.
        assert_eq!(read_places(&write_places(&places)), places);
        assert_eq!(read_places("x\n1 2\n1 2 NaN\n-1.5 2 3\n"), [[-1.5, 2.0, 3.0]]);
        // Pressed at it again: gone.
        assert!(!toggle_at(&mut places, [41.0, 5.0, 21.0]));
        assert_eq!(places, [[900.0, 5.0, 20.0]]);
    }

    #[test]
    fn the_whole_front_is_the_door() {
        let front = [[100.0, 50.0], [100.0, 70.0]];
        assert!((from_front([98.0, 1.7, 52.0], front) - 2.0).abs() < 1e-9);
        assert!((from_front([97.0, 1.7, 74.0], front) - 5.0).abs() < 1e-9);
    }

    #[test]
    fn the_building_past_the_pumps_is_found() {
        let (middle, wide) = wall(&among(&[PUMP, COLUMN, STORE])).expect("a wall");
        assert!((middle[0] - 20.0).abs() < 0.5 && middle[1].abs() < 3.0, "{middle:?}");
        assert!(wide > 9.0, "{wide}");
        let door = door_at([100.0, 5.0, 200.0], 4.0, middle);
        assert!((door[0] - 119.5).abs() < 0.6 && door[1] == 4.0);
    }

    #[test]
    fn found_whatever_way_it_lies() {
        for at in [[-30.0, -12.0, -22.0, 9.0], [-8.0, 14.0, 9.0, 24.0], [-10.0, -45.0, 12.0, -35.0]] {
            let (middle, _) = wall(&among(&[PUMP, (at, 0.0, 4.5)])).expect("a wall");
            let on_edge = middle[0] >= at[0] - 0.5 && middle[0] <= at[2] + 0.5 && middle[1] >= at[1] - 0.5 && middle[1] <= at[3] + 0.5;
            assert!(on_edge, "{at:?} {middle:?}");
        }
    }

    #[test]
    fn pumps_posts_trailers_and_low_walls_are_no_building() {
        // A parked trailer: nothing under its floor. A fence: nothing over it.
        let trailer = ([10.0, -7.0, 12.5, 7.0], 1.1, 4.0);
        let fence = ([-15.0, -20.0, -14.8, 20.0], 0.0, 1.8);
        assert_eq!(wall(&among(&[PUMP, COLUMN, trailer, fence])), None);
        assert_eq!(wall(&[]), None);
        assert_eq!(wall(&vec![None; RAYS]), None);
    }

    #[test]
    fn a_hillside_is_no_building() {
        // Rising ground: the high ray goes farther than the low one.
        let mut hits = vec![Some(24.0f32); DIRECTIONS];
        hits.extend(vec![Some(20.0f32); DIRECTIONS]);
        assert_eq!(wall(&hits), None);
        hits.extend(vec![Some(26.0f32); DIRECTIONS]);
        assert_eq!(wall(&hits), None);
    }

    #[test]
    fn every_ray_is_asked_once_level_and_as_far() {
        let all = rays([10.0, 3.0, 20.0], 2.0);
        assert_eq!(all.len(), RAYS);
        assert!(all[..DIRECTIONS].iter().all(|(a, b)| a[1] == 4.5 && b[1] == 4.5));
        assert!(all.iter().all(|(a, b)| ((a[0] - b[0]).hypot(a[2] - b[2]) - FAR).abs() < 1e-6));
    }
}
