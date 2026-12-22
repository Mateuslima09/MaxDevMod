//! Weigh-station & Police Officer (Guardinha PRF) inspection system (owner 2026-12-08):
//! - When enabled (`HostBlock::police_inspection`, on by default), stopping on a weigh station icon
//!   (or triggering a manual test from the phone) locks the truck and spawns a highway patrol officer
//!   in front/beside the cab.
//! - The player must step out on foot (`F8`), walk up to the officer and press `E` to present CNH,
//!   CRV (vehicle registration), and Nota Fiscal (DANFE) plus pass the weigh check.
//! - While active / impounded (e.g. missing CNH or CRV), getting back into the truck is blocked and
//!   the cab entry prompt is hidden until the officer releases the truck.

use std::ffi::CStr;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::{Duration, Instant};

use westplay_shared::{NOTE_INSPECTION, NOTE_LEFT};
use windows::Win32::UI::Input::KeyboardAndMouse::VIRTUAL_KEY;

use super::freight::apart;
use super::{Placement, State, heading_of, in_truck, notice, person, really_down, turn_toward};
use crate::log;
use crate::telemetry::Truck;

const STANDING: f32 = 0.6;
const OFFICER_REACH: f64 = 2.8;
const OFFICER_WALK_SPEED: f64 = 1.25;
const OFFICER_LEAVES_FOR: Duration = Duration::from_secs(6);
/// Once released, the truck isn't stopped again until it has gone this far (metres) from where it was released: with
/// a time instead (75 s), staying on the weigh station's icon called the officer again (owner 2026-12-20).
const RELEASED_UNTIL_AWAY: f64 = 40.0;
const NOTICE_EVERY: Duration = Duration::from_secs(6);
const SCAN_EVERY_FRAMES: u32 = 20;

/// Words of the game's weigh-station prompt (its languages). Only words that say weighing: "fiscal", "inspec" and
/// "peso" alone also came in other notices (the MaxDevMod's own nota fiscal, owner's review 2026-12-09).
const WEIGH_WORDS: [&str; 10] = ["weigh", "balan", "pesag", "pesar", "scale", "wieg", "waage", "pesaj", "bascul", "báscul"];
/// Texts that are never the game's weigh prompt: refuelling, sleeping, the papers, and the PRF's own notices.
const NOT_WEIGH: [&str; 10] =
    ["fuel", "abastec", "sleep", "dorm", "nota fiscal", "invoice", "prf", "polic", "officer", "oficial"];
/// A company's prompts (the job's delivery or pickup, its parking): never the road's weigh station, even with a scale
/// there (owner 2026-12-20: "only at the weigh icon, not near a company, where I deliver or where I pick up").
const AT_COMPANY: [&str; 7] = ["@@job_", "@@cargo_", "@@trailer_", "deliver", "entreg", "pickup", "carregar"];
/// `HostBlock::dirt_config`'s bit for the truck at a company of the played map.
const AT_COMPANY_BIT: u32 = 1 << 19;
/// The game's own weigh-station prompt, as its text comes before it's translated.
const WEIGH_TOKEN: &str = "@@stop_to_weigh@@";

static IMPOUNDED: AtomicBool = AtomicBool::new(false);
static BLOCK_ACTIVATE: AtomicBool = AtomicBool::new(false);
/// The phone's test counter as last seen; `u32::MAX` before the first look, so a count the engine kept from an
/// earlier game (the test used, then the game reopened) doesn't call the officer at once (review 2026-12-09).
static LAST_TRIGGER_SEEN: AtomicU32 = AtomicU32::new(u32::MAX);

pub(super) struct Officer {
    person: person::Person,
    at: [f64; 3],
    yaw: f32,
    grounded: bool,
    leaving: Option<Instant>,
}

pub(super) struct Inspection {
    active: bool,
    paper_open: bool,
    officer: Option<Officer>,
    last_cleared_pos: Option<[f64; 3]>,
    last_notice_at: Option<Instant>,
    scan_tick: u32,
    e_was_down: bool,
    /// The last frame's time, for the officer's steps (the same pace at any frame rate).
    last_frame: Option<Instant>,
}

impl Default for Inspection {
    fn default() -> Self {
        Self {
            active: false,
            paper_open: false,
            officer: None,
            last_cleared_pos: None,
            last_notice_at: None,
            scan_tick: 0,
            e_was_down: false,
            last_frame: None,
        }
    }
}

/// Whether the truck is currently impounded/held by the police officer (blocks entering the cab).
pub(super) fn is_impounded() -> bool {
    IMPOUNDED.load(Ordering::Acquire)
}

/// Whether the inspection system is currently intercepting keys (e.g. Enter on the weigh icon).
pub(super) fn takes(key: u32) -> bool {
    BLOCK_ACTIVATE.load(Ordering::Acquire) && (key == 0x0d || key == 0x45)
}

pub(super) fn takes_scancode(scancode: u32) -> bool {
    BLOCK_ACTIVATE.load(Ordering::Acquire) && (scancode == 0x1c || scancode == 0x12)
}

fn enabled() -> bool {
    let Some(bridge) = crate::bridge::get() else {
        return true;
    };
    bridge.host.police_inspection.load(Ordering::Acquire) != 2
}

/// The text without the game's markup (`<color …>`, `<font … xscale=0.60 …>`): its words only. The font's `xscale`
/// read as "scale", and the job's delivery prompt called the officer (owner 2026-12-20, the log: "@@job_delivery@@
/// … <font face=… xscale=0.60 …>").
fn words_of(text: &str) -> String {
    let mut words = String::with_capacity(text.len());
    let mut in_tag = false;
    for c in text.chars() {
        match c {
            '<' => in_tag = true,
            '>' => {
                in_tag = false;
                words.push(' ');
            }
            _ if !in_tag => words.extend(c.to_lowercase()),
            _ => {}
        }
    }
    words
}

/// Whether the game's notices now (`texts`) have its weigh-station prompt, and none of a company's (a company's own
/// scale, where the job's cargo is picked up or delivered, isn't the road's weigh station). Said in the log when so.
fn weigh_station_among<'a>(texts: impl Iterator<Item = &'a str> + Clone) -> bool {
    if texts.clone().any(|t| AT_COMPANY.iter().any(|w| words_of(t).contains(w))) {
        return false;
    }
    let found = texts.into_iter().find(|t| says_weigh_station(t));
    if let Some(text) = found {
        log!("inspection: the game's weigh prompt: {text:?}");
    }
    found.is_some()
}

fn says_weigh_station(text: &str) -> bool {
    let lower = words_of(text);
    if AT_COMPANY.iter().any(|w| lower.contains(w)) {
        return false;
    }
    if text.to_lowercase().contains(WEIGH_TOKEN) {
        return true;
    }
    if NOT_WEIGH.iter().any(|w| lower.contains(w)) {
        return false;
    }
    let has_word = WEIGH_WORDS.iter().any(|w| lower.contains(w));
    // The game's prompt names a key (its `@@` mark, or Enter).
    let is_prompt = lower.contains("@@") || lower.contains("enter");
    has_word && is_prompt
}

fn show_notice(state: &mut State, msg: &CStr, alert: bool) {
    let icon = if alert { notice::ALERT } else { notice::ANNOUNCEMENT };
    if let Some(notices) = state
        .game
        .as_ref()
        .and_then(|g| g.as_ref())
        .and_then(|g| g.notices.as_ref())
    {
        // SAFETY: called on the game's main thread from `character::frame`.
        unsafe { notices.show(msg, icon) };
    }
}

pub(super) fn show_impound_blocked_notice(state: &mut State) {
    let msg = match notice::language() {
        "pt" => c"Caminhão retido pela polícia! Tire sua CNH / CRV no app CNH Digital e fale com o policial.",
        "es" => c"¡Camión retenido por la policía! Regulariza tu licencia en la app CNH Digital y habla con el oficial.",
        _ => c"Truck impounded by police! Get your CNH / CRV in the CNH Digital app and talk to the officer.",
    };
    show_notice(state, msg, true);
}

fn officer_spot(truck: &Truck) -> [f64; 3] {
    let side = if truck.head[0] > 0.0 { 1.0 } else { -1.0 };
    // Clear open spot ~4.4m ahead of the cab and ~2.6m out to the driver's side.
    in_truck(truck, [f64::from(truck.head[0]) + side * 2.6, 0.0, f64::from(truck.head[2]) - 4.4])
}

/// Returns `(world_pos, detail_text, in_range, distance_m)` for the 3D speech bubble above the officer.
pub(super) fn bubble_target(
    inspection: Option<&Inspection>,
    player: [f64; 3],
) -> Option<([f64; 3], String, bool, f32)> {
    let insp = inspection?;
    if !insp.active || insp.paper_open {
        return None;
    }
    let officer = insp.officer.as_ref().filter(|o| o.leaving.is_none())?;
    let dist = apart(player, officer.at);
    if dist > 40.0 {
        return None;
    }
    let in_range = dist <= OFFICER_REACH;
    let label = match notice::language() {
        "pt" => {
            if in_range {
                "Policial PRF — [E] Apresentar documentos"
            } else {
                "Policial PRF — Fiscalização"
            }
        }
        "es" => {
            if in_range {
                "Oficial — [E] Mostrar documentos"
            } else {
                "Oficial — Control vial"
            }
        }
        _ => {
            if in_range {
                "Police Officer — [E] Show documents"
            } else {
                "Police Officer — Inspection"
            }
        }
    };
    Some((officer.at, label.to_owned(), in_range, dist as f32))
}

/// Shuts down any active inspection and despawns the officer cleanly.
pub(super) fn shutdown(state: &mut State) {
    IMPOUNDED.store(false, Ordering::Release);
    BLOCK_ACTIVATE.store(false, Ordering::Release);
    crate::commands::hold(crate::commands::ENGINE_OFF, false);
    if let Some(bridge) = crate::bridge::get()
        && bridge.plugin.note_wanted.load(Ordering::Acquire) == NOTE_INSPECTION
    {
        bridge.plugin.note_wanted.store(0, Ordering::Release);
    }
    let people = state
        .game
        .as_ref()
        .and_then(|g| g.as_ref())
        .and_then(|g| g.people.as_ref());
    let Some(insp) = state.inspection.as_mut() else {
        return;
    };
    if let (Some(officer), Some(people)) = (insp.officer.take(), people) {
        // SAFETY: called on the game's main thread.
        unsafe { person::hide_other(people, officer.person) };
    }
    insp.active = false;
    insp.paper_open = false;
}

/// Runs once per frame at the end of `character::frame` on the game's main thread.
pub(super) unsafe fn frame(state: &mut State) {
    if !enabled() {
        if state.inspection.as_ref().is_some_and(|i| i.active) {
            shutdown(state);
        }
        return;
    }

    let bridge = crate::bridge::get();
    let truck = crate::telemetry::truck();
    let paused = crate::telemetry::paused();
    let on_foot = state.walking.as_ref().and_then(|w| {
        // SAFETY: walking camera is held while walking.
        unsafe { super::read::<Placement>(w.camera as usize + super::PLACEMENT) }.map(|p| p.world())
    });

    if state.inspection.is_none() {
        state.inspection = Some(Inspection::default());
    }
    let manual_trigger = bridge.is_some_and(|b| {
        let cur = b.host.police_trigger.load(Ordering::Acquire);
        let prev = LAST_TRIGGER_SEEN.swap(cur, Ordering::AcqRel);
        prev != u32::MAX && cur != prev
    });

    // 1. Check whether we should start a new weigh-station inspection.
    let should_start = {
        let insp = state.inspection.as_mut().unwrap();
        if insp.active {
            false
        } else if manual_trigger {
            true
        } else if !paused && truck.speed.abs() < STANDING {
            // Released here: not again until the truck has left (then the next weigh station counts).
            if insp.last_cleared_pos.is_some_and(|pos| apart(truck.position, pos) >= RELEASED_UNTIL_AWAY) {
                insp.last_cleared_pos = None;
            }
            // At a company of the map (the Launcher's, `HostBlock::dirt_config` bit 19): its scale isn't the road's
            // weigh station (owner 2026-12-20).
            let at_company = bridge.is_some_and(|b| b.host.dirt_config.load(Ordering::Acquire) & AT_COMPANY_BIT != 0);
            if insp.last_cleared_pos.is_some() || at_company {
                false
            } else {
                insp.scan_tick = insp.scan_tick.wrapping_add(1);
                if insp.scan_tick.is_multiple_of(SCAN_EVERY_FRAMES) {
                    state
                        .game
                        .as_ref()
                        .and_then(|g| g.as_ref())
                        .and_then(|g| g.notices.as_ref())
                        .map(|n| unsafe { n.texts() })
                        .is_some_and(|texts| weigh_station_among(texts.iter().map(String::as_str)))
                } else {
                    false
                }
            }
        } else {
            false
        }
    };

    if should_start {
        log!("inspection: weigh-station police inspection started!");
        let at = officer_spot(&truck);
        let at = [at[0], truck.position[1], at[2]];
        let yaw = heading_of(truck.position[0] - at[0], truck.position[2] - at[2]);
        let names = ["wp_clk2_idle", "wp_clk1_idle", "work_idle", "m_idle01"];
        let people = state
            .game
            .as_ref()
            .and_then(|g| g.as_ref())
            .and_then(|g| g.people.as_ref());
        let spawned = people.and_then(|people| {
            // SAFETY: on the game's main thread.
            unsafe { person::show_other(people, &Placement::at(at, yaw / std::f32::consts::TAU), &names) }.ok()
        });
        let insp = state.inspection.as_mut().unwrap();
        if let (Some(old), Some(people)) = (insp.officer.take(), people) {
            unsafe { person::hide_other(people, old.person) };
        }
        insp.active = true;
        insp.paper_open = false;
        insp.last_notice_at = Some(Instant::now());
        if let Some(p) = spawned {
            insp.officer = Some(Officer { person: p, at, yaw, grounded: false, leaving: None });
        }
        IMPOUNDED.store(true, Ordering::Release);
        BLOCK_ACTIVATE.store(true, Ordering::Release);
        crate::commands::hold(crate::commands::ENGINE_OFF, true);
        let msg = match notice::language() {
            "pt" => c"Fiscalização da Balança (PRF)! Desça do caminhão (F8) e apresente seus documentos ao policial.",
            "es" => c"¡Control en báscula! Baja del camión (F8) y presenta tus documentos al oficial.",
            _ => c"Weigh Station Inspection! Step out of the truck (F8) and present your documents to the officer.",
        };
        show_notice(state, msg, true);
    }

    let _people = state
        .game
        .as_ref()
        .and_then(|g| g.as_ref())
        .and_then(|g| g.people.as_ref());
    let Some(insp) = state.inspection.as_mut() else {
        return;
    };
    // The real time since the last frame (at most 0.05 s, as after a hitch or a pause).
    let now = Instant::now();
    let dt = insp.last_frame.replace(now).map_or(1.0 / 60.0, |t| now.duration_since(t).as_secs_f32()).min(0.05);

    // If the officer is walking away after releasing the truck, step him forward until he disappears.
    if let (Some(officer), Some(people)) = (insp.officer.as_mut(), _people)
        && let Some(since) = officer.leaving
    {
        let step = OFFICER_WALK_SPEED * f64::from(dt);
        officer.at[0] -= f64::from(officer.yaw.sin()) * step;
        officer.at[2] -= f64::from(officer.yaw.cos()) * step;
        let placement = Placement::at(officer.at, officer.yaw / std::f32::consts::TAU);
        // SAFETY: on the game's main thread.
        unsafe { person::place_other(people, &mut officer.person, &placement, dt) };
        if since.elapsed() >= OFFICER_LEAVES_FOR {
            if let Some(gone) = insp.officer.take() {
                // SAFETY: on the game's main thread.
                unsafe { person::hide_other(people, gone.person) };
            }
            log!("inspection: officer finished walking away and despawned");
        }
    }

    if !insp.active {
        IMPOUNDED.store(false, Ordering::Release);
        BLOCK_ACTIVATE.store(false, Ordering::Release);
        crate::commands::hold(crate::commands::ENGINE_OFF, false);
        return;
    }

    IMPOUNDED.store(true, Ordering::Release);
    BLOCK_ACTIVATE.store(on_foot.is_none(), Ordering::Release);
    crate::commands::hold(crate::commands::ENGINE_OFF, on_foot.is_none());

    // 2. While still inside the cab, remind player to step out & keep truck locked.
    if on_foot.is_none() && !paused {
        if insp.last_notice_at.is_none_or(|t| t.elapsed() >= NOTICE_EVERY) {
            insp.last_notice_at = Some(Instant::now());
            let msg = match notice::language() {
                "pt" => c"Caminhão bloqueado na balança! Desça do caminhão (F8) e fale com o policial.",
                "es" => c"¡Camión bloqueado en la báscula! Baja del camión (F8) y habla con el oficial.",
                _ => c"Truck held at weigh station! Step out (F8) and talk to the officer.",
            };
            show_notice(state, msg, true);
            return;
        }
    }

    // 3. Keep officer positioned on ground & turning smoothly toward the player.
    let people = state
        .game
        .as_ref()
        .and_then(|g| g.as_ref())
        .and_then(|g| g.people.as_ref());
    let Some(insp) = state.inspection.as_mut() else {
        return;
    };
    if let (Some(officer), Some(people)) = (insp.officer.as_mut(), people)
        && officer.leaving.is_none()
    {
        if let Some(player) = on_foot {
            if !officer.grounded && apart(player, officer.at) < 8.0 {
                officer.at[1] = player[1] - super::EYE_HEIGHT;
                officer.grounded = true;
            }
            let target_yaw = heading_of(player[0] - officer.at[0], player[2] - officer.at[2]);
            officer.yaw = turn_toward(officer.yaw, target_yaw, dt);
        }
        let placement = Placement::at(officer.at, officer.yaw / std::f32::consts::TAU);
        // SAFETY: on the game's main thread.
        unsafe { person::place_other(people, &mut officer.person, &placement, dt) };
    }

    // 4. Handle inspection overlay completion (`note_done`).
    if insp.paper_open
        && let Some(bridge) = bridge
    {
        let done = bridge.host.note_done.swap(0, Ordering::AcqRel);
        if done != 0 || on_foot.is_none() {
            insp.paper_open = false;
            bridge.plugin.note_wanted.store(0, Ordering::Release);
            super::HELD_STILL.store(false, Ordering::Release);
            if done == NOTE_INSPECTION && done != NOTE_LEFT {
                // Released (either clean pass or fined & released): swap officer to walking animation and walk away!
                log!("inspection: truck released — officer walks away!");
                insp.active = false;
                insp.last_cleared_pos = Some(truck.position);
                IMPOUNDED.store(false, Ordering::Release);
                BLOCK_ACTIVATE.store(false, Ordering::Release);
                crate::commands::hold(crate::commands::ENGINE_OFF, false);
                if let (Some(officer), Some(people)) = (insp.officer.as_mut(), people) {
                    // Turn away from the truck and walk off smoothly.
                    let away_yaw = heading_of(officer.at[0] - truck.position[0], officer.at[2] - truck.position[2]);
                    officer.yaw = away_yaw;
                    let placement = Placement::at(officer.at, away_yaw / std::f32::consts::TAU);
                    let walk_names = ["wp_clk2_walk", "wp_clk1_walk", "n_ca_man_wlk"];
                    if let Ok(walker) = unsafe { person::show_other(people, &placement, &walk_names) } {
                        let standing = std::mem::replace(&mut officer.person, walker);
                        unsafe {
                            person::hide_other(people, standing);
                            person::place_other(people, &mut officer.person, &placement, 0.0);
                        }
                        officer.leaving = Some(Instant::now());
                    } else if let Some(gone) = insp.officer.take() {
                        unsafe { person::hide_other(people, gone.person) };
                    }
                }
                let msg = match notice::language() {
                    "pt" => c"Fiscalização concluída! Caminhão liberado — boa viagem, motorista!",
                    "es" => c"¡Inspección completada! Camión liberado — ¡buen viaje!",
                    _ => c"Inspection complete! Truck released — safe travels!",
                };
                show_notice(state, msg, false);
                return;
            } else {
                // Closed while impounded (missing CNH or CRV): keep officer waiting & truck impounded.
                log!("inspection: truck remains impounded — driver went to regularize documents");
                show_impound_blocked_notice(state);
            }
        }
        return;
    }

    // 5. On foot near the officer: press E to open the PRF Inspection UI (`NOTE_INSPECTION`).
    if let (Some(player), Some(officer), Some(bridge)) = (on_foot, insp.officer.as_ref(), bridge) {
        let near = apart(player, officer.at) <= OFFICER_REACH;
        let e_down = really_down(VIRTUAL_KEY(b'E' as u16));
        let e_pressed = e_down && !insp.e_was_down;
        insp.e_was_down = e_down;
        if near && e_pressed && !paused && !crate::input::interaction_active() {
            bridge.host.note_done.store(0, Ordering::Release);
            bridge.plugin.note_wanted.store(NOTE_INSPECTION, Ordering::Release);
            insp.paper_open = true;
            super::HELD_STILL.store(true, Ordering::Release);
            log!("inspection: player opened PRF document check with officer");
        }
    } else {
        insp.e_was_down = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_games_weigh_prompt_calls_the_police() {
        assert!(says_weigh_station("Press @@enter@@ to weigh your truck"));
        assert!(says_weigh_station("Pressione Enter para pesar o caminhão"));
        assert!(says_weigh_station("Balança: pressione @@activate@@"));
        // Not the papers, nor fuel, nor the PRF's own notices, nor a word with no key to press.
        assert!(!says_weigh_station("Nota fiscal pronta: pressione Enter para assinar"));
        assert!(!says_weigh_station("Pressione Enter para abastecer"));
        assert!(!says_weigh_station("Caminhão bloqueado na balança! Desça do caminhão (F8) e fale com o policial."));
        assert!(!says_weigh_station("Peso da carga: 24 t"));
        assert!(!says_weigh_station("Inspeção concluída, pressione Enter"));
        // The game's own token, as its text comes untranslated.
        assert!(says_weigh_station(
            "@@stop_to_weigh@@ <color value=@@clr_sel@@>Enter<color value=@@clr_txt@@> @@or@@ <color value=@@clr_sel@@>@@joy@@ 2"
        ));
    }

    #[test]
    fn a_companys_prompt_never_calls_the_police() {
        // The job's delivery prompt as the game had it (owner 2026-12-20): its font's "xscale" isn't a scale.
        let delivery = "@@job_delivery@@ <color value=@@clr_sel@@>Enter<color value=@@clr_txt@@> @@or@@ \
            <color value=@@clr_sel@@>@@joy@@ 2 <color value=@@clr_white@@><font face=/font/glyphs_shared.font \
            xscale=0.60 yscale=0.60>\u{e800}</font></color><color value=@@clr_txt@@>";
        assert!(!says_weigh_station(delivery));
        assert!(!weigh_station_among([delivery, "/material/ui/hud/announcement_notification_generic.mat"].into_iter()));
        // A scale at a company, its prompt with the job's: not the road's weigh station.
        assert!(!weigh_station_among(["@@stop_to_weigh@@ Enter", "@@job_pickup@@ Enter"].into_iter()));
        assert!(!says_weigh_station("Pressione Enter para pesar a carga a entregar"));
        // On the road, alone: it is.
        assert!(weigh_station_among(["@@stop_to_weigh@@ Enter", "/material/ui/hud/x.mat"].into_iter()));
    }
}
