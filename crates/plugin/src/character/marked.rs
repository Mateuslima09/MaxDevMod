//! The stores and hotels marked, for the others of the multiplayer to see too, and theirs (owner 2026-12-31): the player's
//! nearest told to the app (`PluginBlock::marked`), the friends' read from it (`HostBlock::friends_marked`).

use std::sync::Mutex;

use westplay_shared::Marked;

use super::freight::apart;

pub(super) const SHOPS: usize = 0;
pub(super) const HOTELS: usize = 1;
/// The others are told of one this near the player.
const TOLD: f64 = 400.0;

static MINE: Mutex<Option<Marked>> = Mutex::new(None);

/// The player's own of a kind, by them at `here`: the nearest told, if it's near.
pub(super) fn tell(kind: usize, places: &[[f64; 3]], here: [f64; 3]) {
    let near = places.iter().copied().filter(|p| apart(*p, here) < TOLD);
    let near = near.min_by(|a, b| apart(*a, here).total_cmp(&apart(*b, here)));
    let mut mine = MINE.lock().unwrap_or_else(|e| e.into_inner());
    let mut now = mine.unwrap_or_default();
    now.only(kind, near);
    if *mine != Some(now)
        && let Some(bridge) = crate::bridge::get()
    {
        bridge.plugin.marked.write(&now);
        *mine = Some(now);
    }
}

/// The friends' of a kind.
pub(super) fn friends(kind: usize) -> Vec<[f64; 3]> {
    let theirs = crate::bridge::get().filter(|_| crate::bridge::host_alive()).and_then(|bridge| bridge.host.friends_marked.read());
    theirs.map_or_else(Vec::new, |theirs| theirs.of(kind).to_vec())
}
