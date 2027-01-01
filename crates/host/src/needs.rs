//! The driver's hunger, thirst and sleep (owner 2026-12-28): how full each is, going down with the game's time, and
//! what fills them (the shop's food and drink from the backpack, sleeping on the truck's bed or at the game's own
//! rest). Kept in `needs.json` in the app's folder. How fast, what counts and how it looks are the player's settings
//! ([`NeedsSettings`], the phone's Vida do Motorista); off until they choose a level.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use westplay_shared::needs::{BATHROOM, CALM, CRITICAL, HUNGER, NEEDS, NeedsLook, NeedsNow, SLEEP, THIRST};

use crate::settings::{HintsPlace, lenient};

pub const LEVEL_OFF: u8 = 0;
/// Everything out in a few minutes of the real clock, to see it work.
pub const LEVEL_TEST: u8 = 4;
pub const LEVEL_CUSTOM: u8 = 5;
/// Personalizado's hours of the game from full to empty.
const HOURS: std::ops::RangeInclusive<u8> = 2..=48;
/// The test level's real seconds from full to empty.
const TEST_SECS: [f32; NEEDS] = [300.0, 240.0, 180.0, 200.0, 220.0];
/// Sleep goes this much faster at night, as the game's clock has it.
const NIGHT: f32 = 1.3;
/// The game's time jumping at least this much (minutes) is a rest slept there; past the most, another profile's clock.
const RESTED_LEAST: u32 = 120;
const RESTED_MOST: u32 = 24 * 60;
/// What a sleep costs of the others.
const SLEPT_HUNGER: f32 = 8.0;
const SLEPT_THIRST: f32 = 12.0;
const SLEPT_BATHROOM: f32 = 15.0;
const SLEPT_CALM: f32 = 60.0;
/// What a shower does for the calm.
const WASHED_CALM: f32 = 45.0;
/// Driving, from this fast (m/s): what stresses. Bursting or dead tired, it goes this much faster.
const DRIVING: f32 = 2.0;
const WORSE: f32 = 1.6;
/// The game's minutes from stressed out to calm: stopped or on foot, and sat on the beach chair.
const CALMS: f32 = 6.0 * 60.0;
const CALMS_SITTING: f32 = 100.0;
/// What a fine costs of the calm; and a knock: by the truck's wear it did (a hundredth: 4), within these.
const FINED: f32 = 12.0;
const KNOCK: f32 = 400.0;
const KNOCK_LEAST: f32 = 0.002;
const KNOCK_MOST: f32 = 25.0;
/// Drunk (percent): what each beer does, the real seconds from the most to sober, and what a shower takes off.
const BEERS: [(&str, f32); 2] = [("cervejaLata", 20.0), ("cervejaGarrafa", 25.0)];
const SOBERS_SECS: f32 = 600.0;
const WASHED_DRUNK: f32 = 25.0;
const SAVE_EVERY: Duration = Duration::from_secs(30);
/// Said again to the pages this often (one just opened hears it).
const SAY_EVERY: Duration = Duration::from_secs(5);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct NeedsHours {
    #[serde(deserialize_with = "lenient")]
    pub hunger: u8,
    #[serde(deserialize_with = "lenient")]
    pub thirst: u8,
    #[serde(deserialize_with = "lenient")]
    pub sleep: u8,
    #[serde(deserialize_with = "lenient")]
    pub bathroom: u8,
    /// Of driving, from calm to stressed out.
    #[serde(deserialize_with = "lenient")]
    pub stress: u8,
}

impl Default for NeedsHours {
    fn default() -> Self {
        Self { hunger: 12, thirst: 8, sleep: 16, bathroom: 9, stress: 10 }
    }
}

/// The player's choices for all of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct NeedsSettings {
    /// 0 off, 1 light, 2 realistic, 3 hard, 4 test, 5 the player's own hours (`custom`).
    #[serde(deserialize_with = "lenient")]
    pub level: u8,
    pub custom: NeedsHours,
    pub food: bool,
    pub sleep: bool,
    pub bathroom: bool,
    pub stress: bool,
    /// Falling asleep at the wheel.
    pub nods: bool,
    /// The view shaking when stressed out ([`NeedsNow::shakes`]), and what the others do ([`NeedsNow::weak`]).
    pub shakes: bool,
    pub weak: bool,
    /// Too much beer bends the view, whatever the level.
    pub drunk: bool,
    /// The fuel stations' convenience store, whatever the level.
    pub shop: bool,
    /// Found by itself; if not, only where the player marked it.
    pub shop_found: bool,
    /// The pump likewise.
    pub pump_found: bool,
    /// Fuel price per litre/gallon in cents (0 = use the game's own station price; default 620 = R$ 6.20 real-world diesel).
    pub fuel_price_cents: u16,
    /// Refuelling flow speed in 0.1 L/s steps (5..=200 => 0.5..=20.0 L/s; 255 = full game speed; default 20 = 2.0 L/s).
    pub fuel_speed: u8,
    pub shown: bool,
    pub coloured: bool,
    pub only_low: bool,
    pub place: HintsPlace,
    pub offset_x: i8,
    pub offset_y: i8,
    pub size_pct: u8,
    pub opacity_pct: u8,
}

impl Default for NeedsSettings {
    fn default() -> Self {
        Self {
            level: LEVEL_OFF,
            custom: NeedsHours::default(),
            food: true,
            sleep: true,
            bathroom: true,
            stress: true,
            nods: true,
            shakes: true,
            weak: true,
            drunk: true,
            shop: true,
            shop_found: false,
            pump_found: false,
            fuel_price_cents: 620,
            fuel_speed: 20,
            shown: true,
            coloured: true,
            only_low: false,
            // Over the brakes' HUD, which stands in the corner.
            place: HintsPlace::BottomLeft,
            offset_x: 0,
            offset_y: -14,
            size_pct: 100,
            opacity_pct: 90,
        }
    }
}

impl NeedsSettings {
    pub fn sanitized(self) -> Self {
        let hours = |h: u8| h.clamp(*HOURS.start(), *HOURS.end());
        Self {
            level: self.level.min(LEVEL_CUSTOM),
            custom: NeedsHours {
                hunger: hours(self.custom.hunger),
                thirst: hours(self.custom.thirst),
                sleep: hours(self.custom.sleep),
                bathroom: hours(self.custom.bathroom),
                stress: hours(self.custom.stress),
            },
            offset_x: self.offset_x.clamp(-50, 50),
            offset_y: self.offset_y.clamp(-50, 50),
            size_pct: self.size_pct.clamp(50, 200),
            opacity_pct: self.opacity_pct.clamp(20, 100),
            fuel_price_cents: self.fuel_price_cents.min(2500),
            fuel_speed: if self.fuel_speed == 255 { 255 } else { self.fuel_speed.clamp(5, 200) },
            ..self
        }
    }

    /// With what the phone's page changed (`{"sizePct":120}`); `None` if it doesn't fit.
    pub fn patched(self, patch: &serde_json::Value) -> Option<Self> {
        let mut all = serde_json::to_value(self).ok()?;
        let fields = all.as_object_mut()?;
        for (name, value) in patch.as_object()? {
            fields.contains_key(name).then(|| fields.insert(name.clone(), value.clone()))?;
        }
        serde_json::from_value::<Self>(all).ok().map(Self::sanitized)
    }

    fn hours(&self) -> [f32; NEEDS] {
        match self.level {
            1 => [24.0, 16.0, 28.0, 14.0, 20.0],
            3 => [7.0, 5.0, 11.0, 6.0, 6.0],
            LEVEL_CUSTOM => {
                let h = self.custom;
                [h.hunger, h.thirst, h.sleep, h.bathroom, h.stress].map(f32::from)
            }
            _ => [12.0, 8.0, 16.0, 9.0, 10.0],
        }
    }

    fn counted(&self) -> [bool; NEEDS] {
        [self.food, self.food, self.sleep, self.bathroom, self.stress]
    }

    pub fn look(&self) -> NeedsLook {
        let (across, down) = self.place.sides();
        NeedsLook {
            shown: self.shown,
            only_low: self.only_low,
            across,
            down,
            offset_x: self.offset_x,
            offset_y: self.offset_y,
            size: self.size_pct,
            opacity: self.opacity_pct,
            shop: self.shop,
            shop_auto: self.shop_found,
            pump_auto: self.pump_found,
            coloured: self.coloured,
            fuel_price_cents: self.fuel_price_cents,
            fuel_speed: self.fuel_speed,
        }
    }
}

/// What each of the shop's things does: hunger, thirst, sleep, bladder, calm.
fn effect(item: &str) -> Option<[f32; NEEDS]> {
    Some(match item {
        "cafe" => [0.0, 5.0, 12.0, -10.0, 0.0],
        "agua" => [0.0, 45.0, 0.0, -14.0, 0.0],
        "refrigerante" => [3.0, 25.0, 3.0, -10.0, 2.0],
        "suco" => [5.0, 30.0, 0.0, -10.0, 2.0],
        "energetico" => [0.0, 15.0, 22.0, -10.0, -4.0],
        "cervejaLata" => [2.0, 18.0, -4.0, -16.0, 14.0],
        "cervejaGarrafa" => [2.0, 20.0, -5.0, -18.0, 16.0],
        "coxinha" => [25.0, -3.0, 0.0, 0.0, 3.0],
        "paoDeQueijo" => [15.0, -2.0, 0.0, 0.0, 2.0],
        "sanduiche" => [40.0, 0.0, 0.0, 0.0, 3.0],
        "batata" => [18.0, -8.0, 0.0, 0.0, 2.0],
        "chocolate" => [14.0, -3.0, 4.0, 0.0, 12.0],
        "cigarro" => [0.0, -3.0, 0.0, 0.0, 35.0],
        _ => return None,
    })
}

/// The truck and the driver as the levels go by them.
#[derive(Clone, Copy, Debug, Default)]
pub struct Moment {
    /// The game's clock (minutes).
    pub game_time: u32,
    pub paused: bool,
    /// m/s.
    pub speed: f32,
    /// On the beach chair.
    pub sitting: bool,
    /// The truck's, all its parts together (0..1 each).
    pub wear: f32,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Saved {
    /// As many as there were when it was written.
    levels: Vec<f32>,
}

pub struct Needs {
    levels: [f32; NEEDS],
    /// Percent; not kept for the next time.
    drunk: f32,
    path: PathBuf,
    /// The game's clock (minutes) and ours when last counted.
    game_time: Option<u32>,
    wear: Option<f32>,
    /// For the plugin: things had ([`westplay_shared::HostBlock::needs_had`]).
    had: u32,
    last: Option<Instant>,
    saved: (Instant, [u8; NEEDS]),
    said: Option<(Instant, String)>,
}

impl Needs {
    pub fn open(folder: &Path) -> Self {
        let path = folder.join("needs.json");
        let levels = std::fs::read(&path)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Saved>(&bytes).ok())
            .map_or([100.0; NEEDS], |s| {
                std::array::from_fn(|i| s.levels.get(i).filter(|v| v.is_finite()).map_or(100.0, |v| v.clamp(0.0, 100.0)))
            });
        Self { levels, drunk: 0.0, path, game_time: None, wear: None, had: 0, last: None, saved: (Instant::now(), levels.map(shown)), said: None }
    }

    /// Each goes down by the time gone since the last one.
    pub fn tick(&mut self, now: Instant, at: Moment, settings: &NeedsSettings) {
        let Moment { game_time, paused, .. } = at;
        let real = self.last.replace(now).map_or(0.0, |last| now.duration_since(last).as_secs_f32().min(2.0));
        let before = self.game_time.replace(game_time);
        let knocked = self.wear.replace(at.wear).map_or(0.0, |was| at.wear - was);
        if !paused {
            self.drunk = (self.drunk - 100.0 * real / SOBERS_SECS).max(0.0);
        }
        if settings.level == LEVEL_OFF {
            return;
        }
        if knocked >= KNOCK_LEAST && settings.stress {
            self.upset((knocked * KNOCK).min(KNOCK_MOST));
        }
        let counted = settings.counted();
        let down = |levels: &mut [f32; NEEDS], by: [f32; NEEDS]| {
            for i in 0..NEEDS {
                if counted[i] {
                    levels[i] = (levels[i] - by[i]).clamp(0.0, 100.0);
                }
            }
        };
        let gone = before.and_then(|before| game_time.checked_sub(before)).unwrap_or(0);
        if (RESTED_LEAST..=RESTED_MOST).contains(&gone) {
            self.slept();
        } else if settings.level == LEVEL_TEST {
            if !paused {
                down(&mut self.levels, TEST_SECS.map(|secs| 100.0 * real / secs));
            }
        } else if gone < RESTED_LEAST {
            let mut by = settings.hours().map(|hours| 100.0 * gone as f32 / (hours * 60.0));
            if !(6..22).contains(&(game_time / 60 % 24)) {
                by[SLEEP] *= NIGHT;
            }
            let bad = |need: usize| counted[need] && self.levels[need] <= f32::from(CRITICAL);
            if at.speed.abs() < DRIVING {
                by[CALM] = -100.0 * gone as f32 / if at.sitting { CALMS_SITTING } else { CALMS };
            } else if bad(BATHROOM) || bad(SLEEP) {
                by[CALM] *= WORSE;
            }
            down(&mut self.levels, by);
        }
    }

    /// The calm down by `much`: a knock, a fine.
    fn upset(&mut self, much: f32) {
        self.levels[CALM] = (self.levels[CALM] - much).max(0.0);
    }

    pub fn fined(&mut self, settings: &NeedsSettings) {
        if settings.level != LEVEL_OFF && settings.stress {
            self.upset(FINED);
        }
    }

    /// Peed, percent of a full bladder.
    pub fn relieved(&mut self, much: u32) {
        self.levels[BATHROOM] = (self.levels[BATHROOM] + much.min(100) as f32).min(100.0);
    }

    /// The shop's bathroom used: the bladder empty, calmer.
    pub fn washed(&mut self) {
        self.levels[BATHROOM] = 100.0;
        self.levels[CALM] = (self.levels[CALM] + WASHED_CALM).min(100.0);
        self.drunk = (self.drunk - WASHED_DRUNK).max(0.0);
        self.save();
    }

    /// For the plugin: what was had last, and a count.
    pub fn had_word(&self) -> u32 {
        self.had
    }

    /// Something eaten, drunk or smoked; whether it's anything known.
    pub fn had(&mut self, item: &str) -> bool {
        let Some(effect) = effect(item) else { return false };
        for (level, by) in self.levels.iter_mut().zip(effect) {
            *level = (*level + by).clamp(0.0, 100.0);
        }
        if let Some((_, much)) = BEERS.iter().find(|(beer, _)| *beer == item) {
            self.drunk = (self.drunk + much).min(100.0);
        }
        self.had = (self.had >> 8).wrapping_add(1) << 8 | westplay_shared::needs::had_word(item);
        self.save();
        true
    }

    /// A whole sleep: rested, a little hungrier and thirstier.
    pub fn slept(&mut self) {
        self.levels[SLEEP] = 100.0;
        self.drunk = 0.0;
        self.levels[HUNGER] = (self.levels[HUNGER] - SLEPT_HUNGER).max(0.0);
        self.levels[THIRST] = (self.levels[THIRST] - SLEPT_THIRST).max(0.0);
        self.levels[BATHROOM] = (self.levels[BATHROOM] - SLEPT_BATHROOM).max(0.0);
        self.levels[CALM] = (self.levels[CALM] + SLEPT_CALM).min(100.0);
        self.save();
    }

    pub fn fill(&mut self) {
        self.levels = [100.0; NEEDS];
        self.save();
    }

    /// For the plugin: 0 with it all off and nobody drunk.
    pub fn word(&self, settings: &NeedsSettings) -> u64 {
        let drunk = if settings.drunk { shown(self.drunk) } else { 0 };
        if settings.level == LEVEL_OFF {
            let only = NeedsNow { levels: [None; NEEDS], nods: false, shakes: false, weak: false, drunk };
            return if drunk == 0 { 0 } else { only.pack() };
        }
        let counted = settings.counted();
        let levels = std::array::from_fn(|i| counted[i].then(|| shown(self.levels[i])));
        NeedsNow { levels, nods: settings.nods, shakes: settings.shakes, weak: settings.weak, drunk }.pack()
    }

    /// For the pages, when it changed or now and then: the levels, the key that hides the rings and those that mark the
    /// store, the pump and the hotel (and how long the room there is theirs, `None` with it turned off), and the backpack's quick places' (each with the one held for it, if any).
    pub fn message(&mut self, now: Instant, [(key, interaction_key), (shop_key, shop_held), (pump_key, pump_held), (hotel_key, hotel_held)]: [(u32, Option<u32>); 4], quick: [(u32, Option<u32>); 4], hotel_left: Option<u32>) -> Option<String> {
        let [hunger, thirst, sleep, bathroom, calm] = self.levels.map(shown);
        let message = serde_json::json!({
            "type": "needs", "hunger": hunger, "thirst": thirst, "sleep": sleep,
            "bathroom": bathroom, "calm": calm, "key": key, "interactionKey": interaction_key,
            "shopKey": shop_key, "shopInteractionKey": shop_held,
            "pumpKey": pump_key, "pumpInteractionKey": pump_held,
            "hotelKey": hotel_key, "hotelInteractionKey": hotel_held, "hotelLeft": hotel_left,
            "quickKeys": quick,
        })
        .to_string();
        if self.said.as_ref().is_some_and(|(at, was)| *was == message && now.duration_since(*at) < SAY_EVERY) {
            return None;
        }
        self.said = Some((now, message.clone()));
        Some(message)
    }

    /// Kept on the disk now and then, when it moved.
    pub fn keep(&mut self, now: Instant) {
        if now.saturating_duration_since(self.saved.0) >= SAVE_EVERY && self.saved.1 != self.levels.map(shown) {
            self.save();
        }
    }

    fn save(&mut self) {
        self.saved = (Instant::now(), self.levels.map(shown));
        let Ok(bytes) = serde_json::to_vec(&Saved { levels: self.levels.to_vec() }) else { return };
        let partial = self.path.with_extension("json.partial");
        if let Err(e) = std::fs::write(&partial, bytes).and_then(|()| std::fs::rename(&partial, &self.path)) {
            crate::log!("[needs] not saved: {e}");
        }
    }
}

/// As the player sees it: 0 only when it's all out.
fn shown(level: f32) -> u8 {
    level.ceil().clamp(0.0, 100.0) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Folder(PathBuf);

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn needs() -> (Folder, Needs) {
        static COUNT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let n = COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("maxdev-needs-{}-{n}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let needs = Needs::open(&dir);
        (Folder(dir), needs)
    }

    fn at(level: u8) -> NeedsSettings {
        NeedsSettings { level, ..Default::default() }
    }

    fn when(game_time: u32) -> Moment {
        Moment { game_time, speed: 20.0, ..Default::default() }
    }

    #[test]
    fn each_is_out_after_the_levels_hours_of_the_game() {
        let (_dir, mut needs) = needs();
        let start = Instant::now();
        let noon = 10 * 60;
        for minute in 0..=6 * 60 {
            needs.tick(start, when(noon + minute), &at(2));
        }
        // Six hours of twelve, of eight, of sixteen, of nine and of ten.
        assert_eq!(needs.levels.map(|v| v.round()), [50.0, 25.0, 63.0, 33.0, 40.0]);
        for minute in 0..=20 * 60 {
            needs.tick(start, when(noon + 360 + minute), &at(2));
        }
        assert_eq!(needs.levels, [0.0; NEEDS]);
    }

    #[test]
    fn off_or_not_counted_nothing_goes_down() {
        let (_dir, mut needs) = needs();
        let now = Instant::now();
        needs.tick(now, when(600), &at(0));
        needs.tick(now, Moment { wear: 0.3, ..when(660) }, &at(0));
        needs.fined(&at(0));
        assert_eq!(needs.levels, [100.0; NEEDS]);
        assert_eq!(needs.word(&at(0)), 0);
        let no_food = NeedsSettings { food: false, stress: false, ..at(2) };
        needs.tick(now, Moment { wear: 0.6, ..when(720) }, &no_food);
        needs.fined(&no_food);
        assert_eq!((needs.levels[HUNGER], needs.levels[THIRST], needs.levels[CALM]), (100.0, 100.0, 100.0));
        assert!(needs.levels[SLEEP] < 100.0);
        assert_eq!(NeedsNow::unpack(needs.word(&no_food)).unwrap().levels[..2], [None, None]);
    }

    #[test]
    fn the_test_level_goes_by_the_real_clock_and_not_while_paused() {
        let (_dir, mut needs) = needs();
        let start = Instant::now();
        for second in 0..=90 {
            let moment = Moment { paused: second > 45, ..when(600) };
            needs.tick(start + Duration::from_secs(second), moment, &at(LEVEL_TEST));
        }
        assert_eq!(needs.levels[SLEEP].round(), 75.0);
    }

    #[test]
    fn the_games_rest_and_the_bed_fill_the_sleep_and_a_clock_gone_back_does_nothing() {
        let (_dir, mut needs) = needs();
        let now = Instant::now();
        needs.levels = [50.0, 50.0, 3.0, 50.0, 10.0];
        needs.tick(now, when(6000), &at(2));
        needs.tick(now, when(100), &at(2));
        assert_eq!(needs.levels, [50.0, 50.0, 3.0, 50.0, 10.0]);
        needs.tick(now, when(100 + 9 * 60), &at(2));
        assert_eq!(needs.levels, [42.0, 38.0, 100.0, 35.0, 70.0]);
    }

    #[test]
    fn fines_and_knocks_stress_and_stopping_calms_the_chair_most() {
        let (_dir, mut needs) = needs();
        let now = Instant::now();
        needs.levels = [80.0; NEEDS];
        needs.tick(now, when(600), &at(2));
        needs.fined(&at(2));
        assert_eq!(needs.levels[CALM], 68.0);
        // A knock of three hundredths; then the truck repaired; then a wreck.
        needs.tick(now, Moment { wear: 0.03, ..when(600) }, &at(2));
        assert_eq!(needs.levels[CALM].round(), 56.0);
        needs.tick(now, when(600), &at(2));
        needs.tick(now, Moment { wear: 2.0, ..when(600) }, &at(2));
        assert_eq!(needs.levels[CALM].round(), 31.0);
        let still = Moment { wear: 2.0, speed: 0.0, ..when(610) };
        needs.tick(now, still, &at(2));
        let stopped = needs.levels[CALM];
        needs.tick(now, Moment { game_time: 620, sitting: true, ..still }, &at(2));
        assert!(stopped > 31.0 && needs.levels[CALM] - stopped > 2.0 * (stopped - 31.0));
    }

    #[test]
    fn food_drink_and_smoke_do_their_part_and_it_is_all_kept() {
        let (dir, mut needs) = needs();
        needs.levels = [10.0; NEEDS];
        assert!(needs.had("sanduiche") && needs.had("agua") && needs.had("energetico"));
        assert_eq!(needs.levels, [50.0, 70.0, 32.0, 0.0, 9.0]);
        assert_eq!(needs.had_word(), 3 << 8 | westplay_shared::needs::had_word("energetico"));
        // The cigarette calms more than the chocolate.
        needs.had("chocolate");
        let chocolate = needs.levels[CALM] - 9.0;
        needs.had("cigarro");
        assert!(needs.levels[CALM] - 9.0 - chocolate > 2.0 * chocolate);
        assert_eq!(needs.had_word(), 5 << 8 | westplay_shared::needs::had_word("cigarro"));
        // Everything it knows the plugin is told of, by name.
        assert!(westplay_shared::needs::HAD_ITEMS.iter().all(|item| effect(item).is_some()));
        needs.relieved(40);
        assert_eq!(needs.levels[BATHROOM], 40.0);
        let calm = needs.levels[CALM];
        needs.washed();
        assert_eq!((needs.levels[BATHROOM], needs.levels[CALM]), (100.0, (calm + WASHED_CALM).min(100.0)));
        assert!(!needs.had("cnh"));
        needs.save();
        assert_eq!(Needs::open(&dir.0).levels, needs.levels);
        // One kept before there were five.
        std::fs::write(dir.0.join("needs.json"), r#"{"levels":[50.0,70.0,32.0]}"#).unwrap();
        assert_eq!(Needs::open(&dir.0).levels, [50.0, 70.0, 32.0, 100.0, 100.0]);
    }

    #[test]
    fn beers_get_the_driver_drunk_till_time_or_a_sleep_sobers_them() {
        let (_dir, mut needs) = needs();
        let drunk = |needs: &Needs, set: &NeedsSettings| NeedsNow::unpack(needs.word(set)).map_or(0, |n| n.drunk);
        needs.had("refrigerante");
        assert_eq!(drunk(&needs, &at(0)), 0);
        for _ in 0..3 {
            assert!(needs.had("cervejaLata") && needs.had("cervejaGarrafa"));
        }
        assert_eq!((drunk(&needs, &at(0)), drunk(&needs, &at(2))), (100, 100));
        assert_eq!(needs.word(&NeedsSettings { drunk: false, ..at(0) }), 0);
        let start = Instant::now();
        for second in 0..=300 {
            needs.tick(start + Duration::from_secs(second), when(600), &at(0));
        }
        // (Half, a rounding up at most.)
        assert!((50..=51).contains(&drunk(&needs, &at(0))));
        needs.slept();
        assert_eq!(drunk(&needs, &at(0)), 0);
    }

    #[test]
    fn the_phones_changes_are_taken_and_kept_within_bounds() {
        let set = at(2).patched(&serde_json::json!({ "sizePct": 250, "place": "topRight", "custom": { "hunger": 1, "thirst": 9, "sleep": 20 } })).unwrap();
        assert_eq!((set.size_pct, set.place, set.custom.hunger, set.level), (200, HintsPlace::TopRight, 2, 2));
        assert_eq!((set.look().across, set.look().down), (1, -1));
        assert_eq!(set.patched(&serde_json::json!({ "nope": 1 })), None);
        assert_eq!(set.patched(&serde_json::json!({ "shown": "x" })), None);
    }
}
