//! The pumps the player marked (owner 2026-12-30: "it sometimes gets it wrong; let me say which one it is"): on foot by
//! the pump, looking at it, a key puts the mark a little ahead of them, kept for the next time. One by the truck is the
//! pump, whatever's seen or guessed (`refuel`).

use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use super::freight::{apart, hook_back, in_vehicle};
use super::shop::{read_places, write_places};
use crate::log;
use crate::telemetry::Truck;

/// Marked again this near it, it's taken away; this near another, it's that one moved (the next lane's is farther).
const ON_IT: f64 = 1.3;
const MOVES: f64 = 4.0;
/// How far ahead of the player it's put.
const AHEAD: f64 = 0.5;
/// By the truck: from its side, out to this; and past its front or its tanks' end, no more than this.
const OUT: std::ops::RangeInclusive<f64> = 1.3..=8.0;
const PAST: f64 = 4.0;

static MARK: AtomicBool = AtomicBool::new(false);

struct Marks {
    places: Vec<[f64; 3]>,
    /// Where the truck stood when they were last told how to.
    told: Option<[f64; 3]>,
}

static MARKS: Mutex<Option<Marks>> = Mutex::new(None);

fn with<R>(doing: impl FnOnce(&mut Marks) -> R) -> R {
    let mut marks = MARKS.lock().unwrap_or_else(|e| e.into_inner());
    doing(marks.get_or_insert_with(|| {
        let text = file().and_then(|file| std::fs::read_to_string(file).ok()).unwrap_or_default();
        Marks { places: read_places(&text), told: None }
    }))
}

fn file() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("WestPlay").join("bombas.txt"))
}

/// The key that marks was pressed.
pub(super) fn mark() {
    MARK.store(true, Ordering::Release);
}

pub(super) fn pressed() -> bool {
    MARK.swap(false, Ordering::AcqRel)
}

/// Where it goes: ahead of the player's `feet`, along their look.
pub(super) fn ahead(feet: [f64; 3], look: Option<[f64; 3]>) -> [f64; 3] {
    let Some([x, _, z]) = look.filter(|[x, _, z]| x.hypot(*z) > 0.1) else { return feet };
    let far = x.hypot(z);
    [feet[0] + x / far * AHEAD, feet[1], feet[2] + z / far * AHEAD]
}

/// How far off the truck's side a place is, the most fitting the least; none if it's not by it.
fn off_truck(truck: &Truck, place: [f64; 3]) -> Option<f64> {
    let [side, back] = in_vehicle(truck.position, truck.heading, place);
    let (from, to) = (f64::from(truck.head[2]), hook_back(truck));
    let past = (from - back).max(back - to).max(0.0);
    (OUT.contains(&side.abs()) && past <= PAST).then_some(side.abs() + past)
}

pub(super) fn by_truck(truck: &Truck, place: [f64; 3]) -> bool {
    off_truck(truck, place).is_some()
}

fn nearest(places: &[[f64; 3]], truck: &Truck) -> Option<[f64; 3]> {
    let by = places.iter().filter_map(|place| off_truck(truck, *place).map(|off| (*place, off)));
    by.min_by(|a, b| a.1.total_cmp(&b.1)).map(|(place, _)| place)
}

/// The marked pump the truck stands at.
pub(super) fn near(truck: &Truck) -> Option<[f64; 3]> {
    with(|marks| nearest(&marks.places, truck))
}

fn toggle_at(places: &mut Vec<[f64; 3]>, at: [f64; 3]) -> bool {
    let on_it = places.iter().any(|p| apart(*p, at) < ON_IT);
    places.retain(|p| apart(*p, at) >= if on_it { ON_IT } else { MOVES });
    if !on_it {
        places.push(at);
    }
    !on_it
}

/// Marked there, or the mark there taken away. Whether there's one now.
pub(super) fn toggle(at: [f64; 3]) -> bool {
    with(|marks| {
        let there = toggle_at(&mut marks.places, at);
        log!("refuel: a pump {} by the player, {} in all", if there { "marked" } else { "unmarked" }, marks.places.len());
        if let Some(file) = file() {
            let new = file.with_extension("novo");
            if let Err(e) = std::fs::write(&new, write_places(&marks.places)).and_then(|()| std::fs::rename(&new, &file)) {
                log!("refuel: the marked pumps not kept: {e}");
            }
        }
        there
    })
}

/// Whether they're to be told how to, once at each stop.
pub(super) fn to_tell(truck: &Truck) -> bool {
    with(|marks| {
        let told = marks.told.is_some_and(|at| apart(at, truck.position) < 5.0);
        marks.told = Some(truck.position);
        !told
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pump_is_marked_moved_and_taken_away() {
        let mut places = vec![[100.0, 5.0, 100.0]];
        assert!(toggle_at(&mut places, [107.0, 5.0, 100.0]), "the next lane's own");
        assert_eq!(places.len(), 2);
        assert!(toggle_at(&mut places, [102.5, 5.0, 100.0]), "the first one moved");
        assert_eq!(places, [[107.0, 5.0, 100.0], [102.5, 5.0, 100.0]]);
        assert!(!toggle_at(&mut places, [107.5, 5.0, 100.5]), "on it");
        assert_eq!(places, [[102.5, 5.0, 100.0]]);
    }

    #[test]
    fn the_mark_goes_ahead_of_the_player() {
        assert_eq!(ahead([1.0, 2.0, 3.0], None), [1.0, 2.0, 3.0]);
        let at = ahead([1.0, 2.0, 3.0], Some([0.0, -0.9, -0.4]));
        assert!((at[2] - (3.0 - AHEAD)).abs() < 1e-9 && at[0] == 1.0 && at[1] == 2.0);
        assert_eq!(ahead([1.0, 2.0, 3.0], Some([0.0, -1.0, 0.0])), [1.0, 2.0, 3.0], "straight down");
    }
}
