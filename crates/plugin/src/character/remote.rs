//! The other players on foot in the Convoy's multiplayer (owner 2026-12-21: "aparecer o personagem da outra
//! pessoa"), as the game's own people, the way the clerk by the trailer is (`freight`). The app says where each
//! one's feet are and which way they face (`HostBlock::avatars`, from their own plugin's `PluginBlock::walker`, ten
//! times a second). Each gets a person of the game's (the one they chose, else the game's man) in a slot of its own
//! (`person::show_remote`), moved smoothly toward where they were last said to be and facing the way they go. Each
//! has two of the game's people, walking and standing (as the player's own body: `<prefix>_walk` and
//! `<prefix>_idle`, else the game's man and his standing ones), both kept in place; the one drawn is the walking
//! one while they move (its steps at their pace), the standing one, breathing, once they stop (owner 2026-12-21:
//! it froze mid-step). Gone from the list, or the game no longer in a Convoy: let go.

use std::collections::{HashMap, HashSet};
use std::f32::consts::TAU;
use std::sync::Mutex;
use std::time::Instant;

use westplay_shared::{AVATAR_FINDS_GROUND, Avatar, CHARACTER_GAME_PERSON, CHARACTER_PEOPLE, CHARACTER_PERSON};

use super::{Placement, State, heading_of, person, turn_toward};
use crate::log;

/// How fast a person catches up with where they were last said to be (a share of the way, per second): the places
/// come ten times a second, and this smooths the steps between them.
const CATCH_UP: f64 = 8.0;
/// Farther than this from where they were said to be (metres), they're put there at once.
const JUMP_PAST: f64 = 15.0;
/// Moving faster than this (m/s), they start walking; slower than this, they stop (apart, so they don't flicker
/// between the two).
const WALKS_FROM: f64 = 0.45;
const STANDS_BELOW: f64 = 0.25;
/// The walking animation's own pace (m/s, the game's people's: a step each 0.75 m): faster, it plays faster.
const WALK_PACE: f64 = 1.6;
/// How fast their speed follows their steps (per second), and how fast they turn (radians a second).
const SPEED_EASE: f64 = 6.0;
const TURN: f32 = 6.0;

/// Another player's person in the game: walking and, if the game has one, standing.
struct Remote {
    walker: person::Person,
    stander: Option<person::Person>,
    walking: bool,
    slot: usize,
    at: [f64; 3],
    yaw: f32,
    speed: f64,
    /// The ground last found under the test's fake player.
    ground: Option<f64>,
    /// Their eyes over their feet (metres).
    eyes: f64,
    /// Who they were made as, and wearing what (`Avatar::person`).
    person: u32,
}

impl Remote {
    /// The one to draw now.
    fn shown(&mut self) -> &mut person::Person {
        match (&mut self.stander, self.walking) {
            (Some(stander), false) => stander,
            _ => &mut self.walker,
        }
    }

    /// Both let go.
    ///
    /// # Safety
    /// On the game's main thread, both as `show_remote` made them.
    unsafe fn let_go(self, people: &person::Game) {
        person::draw_remote(people, self.slot, None);
        // SAFETY: the caller's contract.
        unsafe {
            person::hide_remote(people, self.walker);
            if let Some(stander) = self.stander {
                person::hide_remote(people, stander);
            }
        }
    }
}

#[derive(Default)]
struct Remotes {
    by_id: HashMap<u64, Remote>,
    /// Players the game made no person for (not tried again while they stay).
    refused: HashSet<u64>,
    tick: Option<Instant>,
}

// SAFETY: game objects (the people), used only on its main thread.
unsafe impl Send for Remotes {}

static REMOTES: Mutex<Option<Remotes>> = Mutex::new(None);

/// Once a frame, at its end: the other players' people put where they are, made or let go as they come and go.
///
/// # Safety
/// On the game's main thread, at the end of a frame.
pub(super) unsafe fn frame(state: &mut State) {
    let wanted: Vec<Avatar> = crate::bridge::get()
        .and_then(|bridge| bridge.host.avatars.read())
        .map(|avatars| avatars.all().to_vec())
        .unwrap_or_default();
    let mut guard = REMOTES.lock().unwrap_or_else(|e| e.into_inner());
    if wanted.is_empty() && guard.as_ref().is_none_or(|r| r.by_id.is_empty()) {
        if let Some(remotes) = guard.as_mut() {
            remotes.tick = None;
            remotes.refused.clear();
        }
        return;
    }
    // SAFETY: the code is the game's, read as it lies.
    state.game.get_or_insert_with(|| unsafe { super::locate() });
    let Some(people) = state.game.as_ref().and_then(|game| game.as_ref()).and_then(|game| game.people.as_ref())
    else {
        return;
    };
    let remotes = guard.get_or_insert_with(Remotes::default);
    let now = Instant::now();
    let dt = remotes.tick.map_or(0.0, |t| now.duration_since(t).as_secs_f64().min(0.1));
    remotes.tick = Some(now);
    // Gone from the list, or someone else now (dressed otherwise): let go, and made again below.
    let gone: Vec<u64> = remotes
        .by_id
        .iter()
        .filter(|(id, remote)| !wanted.iter().any(|a| a.id == **id && a.person == remote.person))
        .map(|(id, _)| *id)
        .collect();
    for id in gone {
        if let Some(remote) = remotes.by_id.remove(&id) {
            // SAFETY: on the game's main thread, both as `show_remote` made them.
            unsafe { remote.let_go(people) };
            log!("multiplayer: a player's person let go");
        }
    }
    let mut tags = Vec::new();
    remotes.refused.retain(|id| wanted.iter().any(|a| a.id == *id));
    for avatar in &wanted {
        let mut target = avatar.feet;
        // The test's fake player walks a level circle: its feet put on the game's ground, once found.
        if avatar.person & AVATAR_FINDS_GROUND != 0
            && let Some(remote) = remotes.by_id.get_mut(&avatar.id)
        {
            crate::ray::ground_ask(remote.at);
            if let Some(height) = crate::ray::ground_answer() {
                if remote.ground.is_none() {
                    log!("multiplayer: the test player on the ground ({:+.2} m)", height - target[1]);
                }
                remote.ground = Some(height);
            }
            target[1] = remote.ground.unwrap_or(target[1]);
        }
        if let Some(remote) = remotes.by_id.get_mut(&avatar.id) {
            let before = remote.at;
            remote.at = if apart(before, target) > JUMP_PAST {
                target
            } else {
                let share = (dt * CATCH_UP).min(1.0);
                [0, 1, 2].map(|i| before[i] + (target[i] - before[i]) * share)
            };
            let (dx, dz) = (remote.at[0] - before[0], remote.at[2] - before[2]);
            let step = if dt > 0.0 { (dx * dx + dz * dz).sqrt() / dt } else { 0.0 };
            remote.speed += (step - remote.speed) * (dt * SPEED_EASE).min(1.0);
            remote.walking = if remote.walking { remote.speed > STANDS_BELOW } else { remote.speed > WALKS_FROM };
            // Facing the way they go while walking; standing, the way their own body faces.
            let to = if remote.walking && (dx != 0.0 || dz != 0.0) { heading_of(dx, dz) } else { avatar.yaw };
            remote.yaw = turn_toward(remote.yaw, to, TURN * dt as f32);
            let placement = Placement::at(remote.at, remote.yaw / TAU);
            // The steps at their pace walking; standing, its own time.
            let pace = (remote.speed / WALK_PACE).clamp(0.6, 2.2) as f32;
            let walk_seconds = if remote.walking { dt as f32 * pace } else { 0.0 };
            // SAFETY: on the game's main thread, both as `show_remote` made them.
            unsafe {
                person::place_remote(people, &mut remote.walker, &placement, walk_seconds);
                if let Some(stander) = remote.stander.as_mut() {
                    person::place_remote(people, stander, &placement, dt as f32);
                }
            }
            tags.push(crate::name_tags::Tag {
                eyes: [remote.at[0], remote.at[1] + remote.eyes, remote.at[2]],
                name: avatar.name(),
                talking: avatar.talking != 0,
            });
            let slot = remote.slot;
            person::draw_remote(people, slot, Some(remote.shown()));
        } else if !remotes.refused.contains(&avatar.id) {
            let used: Vec<usize> = remotes.by_id.values().map(|r| r.slot).collect();
            let Some(slot) = (0..person::REMOTE_SLOTS).find(|s| !used.contains(s)) else { continue };
            let chosen =
                CHARACTER_PEOPLE.get((westplay_shared::person_in(avatar.person) & !AVATAR_FINDS_GROUND) as usize).copied().unwrap_or(CHARACTER_PEOPLE[CHARACTER_PERSON]);
            let outfit = westplay_shared::outfit_in(avatar.person);
            let placement = Placement::at(target, avatar.yaw / TAU);
            // SAFETY: on the game's main thread, `people` as `locate` found it.
            match unsafe { person::show_remote(people, &placement, &[chosen, CHARACTER_GAME_PERSON], outfit) } {
                Ok(walker) => {
                    let standing = person::standing_of(chosen);
                    let names: Vec<&str> = standing.iter().map(String::as_str).collect();
                    // SAFETY: as above.
                    let stander = unsafe { person::show_remote(people, &placement, &names, outfit) }.ok();
                    log!(
                        "multiplayer: a player's person shown ({chosen}, {}, slot {slot}) at {:?}",
                        if stander.is_some() { "standing too" } else { "no standing one: walking only" },
                        target.map(|v| (v * 10.0).round() / 10.0)
                    );
                    let mut remote =
                        Remote { walker, stander, walking: false, slot, at: target, yaw: avatar.yaw, speed: 0.0, ground: None, eyes: person::eye_height(chosen), person: avatar.person };
                    person::draw_remote(people, slot, Some(remote.shown()));
                    remotes.by_id.insert(avatar.id, remote);
                }
                Err(why) => {
                    log!("multiplayer: no person for a player: {why}");
                    remotes.refused.insert(avatar.id);
                }
            }
        }
    }
    crate::name_tags::set(tags);
}

/// When the plugin is unloaded: every other player's person let go.
pub(super) fn shutdown(state: &mut State) {
    let mut guard = REMOTES.lock().unwrap_or_else(|e| e.into_inner());
    let Some(remotes) = guard.take() else { return };
    let Some(people) = state.game.as_ref().and_then(|game| game.as_ref()).and_then(|game| game.people.as_ref())
    else {
        return;
    };
    for remote in remotes.by_id.into_values() {
        // SAFETY: on the game's main thread (the plugin unloading), both as `show_remote` made them.
        unsafe { remote.let_go(people) };
    }
}

/// How far apart two places are (metres).
fn apart(a: [f64; 3], b: [f64; 3]) -> f64 {
    let (dx, dy, dz) = (a[0] - b[0], a[1] - b[1], a[2] - b[2]);
    (dx * dx + dy * dy + dz * dz).sqrt()
}
