//! What each convenience store still has (owner 2026-12-30: "the stock runs out, and I wait for it to be filled again; at
//! another store it's a new one"): how many are left at each of its places ([`SPOTS`]), kept by where its door is, full
//! again some hours of the game's after the first was bought.

use std::path::PathBuf;

use westplay_shared::needs::HAD_ITEMS;
use westplay_shared::shop_room::{FULL, REFILLS, SPOTS};

use super::freight::apart;
use crate::log;

/// A door this near a kept one is that store's (marked again, or found a little beside).
const SAME: f64 = 12.0;
/// No more stores kept than this, the oldest left out.
const MOST: usize = 200;

pub(super) type Left = [u32; SPOTS.len()];

pub(super) fn full() -> Left {
    std::array::from_fn(|i| FULL[SPOTS[i].item])
}

/// How many of each thing in all.
pub(super) fn by_item(left: &Left) -> [u32; HAD_ITEMS.len()] {
    std::array::from_fn(|item| SPOTS.iter().zip(left).filter(|(spot, _)| spot.item == item).map(|(_, count)| count).sum())
}

#[derive(Clone, Debug, PartialEq)]
struct Kept {
    door: [f64; 3],
    /// The game's minute the first was bought.
    since: u32,
    left: Left,
}

fn read(text: &str) -> Vec<Kept> {
    let store = |line: &str| {
        let mut words = line.split_whitespace();
        let mut place = || words.next()?.parse::<f64>().ok().filter(|n| n.is_finite());
        let door = [place()?, place()?, place()?];
        let since = words.next()?.parse().ok()?;
        let left: Vec<u32> = words.map(|word| word.parse().ok()).collect::<Option<_>>()?;
        let full = full();
        let left: Left = left.try_into().ok()?;
        Some(Kept { door, since, left: std::array::from_fn(|i| left[i].min(full[i])) })
    };
    text.lines().filter_map(store).collect()
}

fn written(stores: &[Kept]) -> String {
    let line = |Kept { door: [x, y, z], since, left }: &Kept| {
        let left = left.map(|count| count.to_string()).join(" ");
        format!("{x:.2} {y:.2} {z:.2} {since} {left}\n")
    };
    stores.iter().map(line).collect()
}

/// Whether one opened at `since` is full again; the game's clock gone back (another profile's) too.
fn filled(since: u32, now: u32) -> bool {
    now < since || now - since >= REFILLS
}

fn file() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("WestPlay").join("estoques.txt"))
}

fn load() -> Vec<Kept> {
    read(&file().and_then(|file| std::fs::read_to_string(file).ok()).unwrap_or_default())
}

/// The game's clock, minutes.
pub(super) fn now() -> u32 {
    crate::bridge::get().and_then(|bridge| bridge.plugin.telemetry.read()).map_or(0, |telemetry| telemetry.game_time)
}

/// What the store at `door` has now, and the minute it was first bought from, if it isn't full.
pub(super) fn of(door: [f64; 3]) -> (Left, Option<u32>) {
    let now = now();
    match load().into_iter().find(|kept| apart(kept.door, door) < SAME && !filled(kept.since, now)) {
        Some(kept) => (kept.left, Some(kept.since)),
        None => (full(), None),
    }
}

/// Kept after a sale.
pub(super) fn keep(door: [f64; 3], left: Left, since: Option<u32>) {
    let (Some(file), now) = (file(), now()) else { return };
    let mut stores = load();
    stores.retain(|kept| apart(kept.door, door) >= SAME && !filled(kept.since, now));
    stores.push(Kept { door, since: since.unwrap_or(now), left });
    let from = stores.len().saturating_sub(MOST);
    let new = file.with_extension("novo");
    if let Err(e) = std::fs::write(&new, written(&stores[from..])).and_then(|()| std::fs::rename(&new, &file)) {
        log!("shop: its stock not kept: {e}");
    }
}

/// `bought` of each thing taken from what's `left`, its places one after another.
pub(super) fn less(left: &mut Left, bought: &[u32; HAD_ITEMS.len()]) {
    let mut bought = *bought;
    for (spot, count) in SPOTS.iter().zip(left) {
        let out = bought[spot.item].min(*count);
        *count -= out;
        bought[spot.item] -= out;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_store_is_kept_as_it_was_left() {
        let mut left = full();
        let mut bought = [0; HAD_ITEMS.len()];
        (bought[1], bought[7]) = (14, 2);
        let before = by_item(&left);
        less(&mut left, &bought);
        let after = by_item(&left);
        assert!((0..before.len()).all(|i| after[i] == before[i] - bought[i]));
        // The first of its places is empty before the next is taken from.
        assert_eq!(left[SPOTS.iter().position(|s| s.item == 1).unwrap()], 0);
        let stores = vec![Kept { door: [1.25, -3.0, 8000.5], since: 77, left }];
        assert_eq!(read(&written(&stores)), stores);
        assert!(read("1 2 3 4 5\nnothing\n").is_empty());
    }

    #[test]
    fn it_is_full_again_after_its_time() {
        assert!(!filled(100, 100) && !filled(100, 99 + REFILLS));
        assert!(filled(100, 100 + REFILLS) && filled(100, 20));
    }
}
