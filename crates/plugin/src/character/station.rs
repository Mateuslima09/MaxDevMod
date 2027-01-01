//! The game's pump, told to fill directly (owner 2026-12-26, a picture: filling by hand opened the game's rest window
//! over the screen). The game's `activate` control does whatever the truck stands on offers, one thing at a time; at a
//! station with a place to rest at the pump, it may be the rest. So that control isn't given to fill: the pump's own
//! word for "held this frame", which the game itself writes when `activate` is held at a pump, is written instead,
//! and only while the pump is the one offered (the game's own word for it). Then nothing else can answer.
//!
//! In the game (1.62.4.2, read from its code): the game's object (`Game::core`'s) has the session, it has the player,
//! and that has the pump: whether it's on (the truck at one, a price given), whether it's held (read and put back each
//! frame by its update: `gas_station_hud`, `+0x9cddc0`), the price, and the money so far. In a version whose code isn't
//! this, `activate` as before.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

use super::memory::{pattern, read, rel};
use crate::log;
use crate::navigation::Image;

/// "Is there fuel to charge": the offered thing's kind refuelling (0x18), then the pump's money (+0x34) by its price
/// (+0x2c), the pump reached from the game's object.
const CHARGE_SITE: &str = "83 79 14 18 75 ?? 80 b9 ?? ?? ?? ?? 00 75 ?? 48 8b 05 ?? ?? ?? ?? 0f 57 c0 48 8b 88 \
    ?? ?? ?? ?? 48 8b 41 ?? 48 8b 88 ?? ?? ?? ?? f3 0f 10 49 34 f3 0f 5e 49 2c";
/// The game writing the pump's "held" (+0x29) as its key is held.
const HELD_SITE: &str = "48 8b 48 ?? 48 8b 81 ?? ?? ?? ?? 88 58 29";
const ON: usize = 0x28;
const HELD: usize = 0x29;

/// The way to the pump: the game's object's global, and the offsets from each to the next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Way {
    core: usize,
    session: usize,
    player: usize,
    pump: usize,
}

static WAY: OnceLock<Option<Way>> = OnceLock::new();
/// Whether the pump is to be held now, and whether `activate` is held for it (a version not known).
static WANTED: AtomicBool = AtomicBool::new(false);
static BY_KEY: AtomicBool = AtomicBool::new(false);
static WAS_ON: AtomicBool = AtomicBool::new(true);

fn locate(image: &Image, core: usize) -> Option<Way> {
    let charge = image.unique_masked(&pattern(CHARGE_SITE))?;
    let held = image.unique_masked(&pattern(HELD_SITE))?;
    let u32_at = |at: usize| image.code_at(at, 4).map(|b| u32::from_le_bytes(b.try_into().unwrap()) as usize);
    let byte = |at: usize| image.code_at(at, 1).map(|b| usize::from(b[0]));
    let way = Way { core, session: u32_at(charge + 28)?, player: byte(charge + 35)?, pump: u32_at(charge + 39)? };
    // The two places agree, and the object is the one the plugin knows.
    (rel(image, charge + 18) == Some(core) && byte(held + 3)? == way.player && u32_at(held + 7)? == way.pump)
        .then_some(way)
}

/// The pump, if it's there and on.
///
/// # Safety
/// On the game's main thread; every read guarded.
unsafe fn offered(way: &Way) -> Option<usize> {
    // SAFETY: guarded reads.
    unsafe {
        let step = |at: usize| read::<usize>(at).filter(|&p| p > 0x10000);
        let core = step(way.core)?;
        let session = step(core + way.session)?;
        let player = step(session + way.player)?;
        let pump = step(player + way.pump)?;
        (read::<u8>(pump + ON)? == 1 && read::<u8>(pump + HELD)? <= 1).then_some(pump)
    }
}

/// Holds the pump, or lets it go: from the next `frame` on.
pub(super) fn hold(held: bool) {
    if WANTED.swap(held, Ordering::AcqRel) != held {
        crate::pump_sound::gate(held);
    }
}

/// Each frame, at its end, after `refuel`'s: the pump held for the game's next one.
///
/// # Safety
/// On the game's main thread.
pub(super) unsafe fn frame(game: Option<&super::Game>) {
    let wanted = WANTED.load(Ordering::Acquire);
    let way = if wanted { game.map(|game| WAY.get_or_init(|| {
        let way = locate(&game.image, game.core);
        log!("refuel: the game's pump {}", if way.is_some() { "found" } else { "not found: by its activate key" });
        way
    })) } else { None };
    // A version not known: the key, as before.
    let by_key = wanted && !matches!(way, Some(Some(_)));
    if BY_KEY.swap(by_key, Ordering::AcqRel) != by_key {
        crate::commands::hold(crate::commands::ACTIVATE, by_key);
    }
    let Some(Some(way)) = way else { return };
    // SAFETY: on the game's main thread, between its frames; the pump's own byte, of a pump just read.
    unsafe {
        let pump = offered(way);
        if WAS_ON.swap(pump.is_some(), Ordering::AcqRel) != pump.is_some() {
            log!("refuel: the game {} the pump here", if pump.is_some() { "offers" } else { "doesn't offer" });
        }
        if let Some(pump) = pump {
            ((pump + HELD) as *mut u8).write(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The way found in the game's own program (`WESTPLAY_EXE`), mapped but not run.
    #[test]
    #[ignore]
    fn the_pump_is_found_in_the_games_program() {
        use windows::Win32::System::LibraryLoader::{LOAD_LIBRARY_AS_IMAGE_RESOURCE, LoadLibraryExW};
        let path = windows::core::HSTRING::from(std::env::var("WESTPLAY_EXE").unwrap());
        // SAFETY: mapped as an image, nothing in it run; kept to the test's end.
        let image = unsafe {
            let module = LoadLibraryExW(&path, None, LOAD_LIBRARY_AS_IMAGE_RESOURCE).unwrap();
            Image::of(module.0 as usize & !3).unwrap()
        };
        let charge = image.unique_masked(&pattern(CHARGE_SITE)).unwrap();
        let core = rel(&image, charge + 18).unwrap();
        let way = locate(&image, core).unwrap();
        assert_eq!((way.session, way.player, way.pump), (0x31b0, 0x30, 0xb0));
        assert_eq!(locate(&image, core + 8), None);
    }

    #[test]
    fn the_pump_is_reached_only_while_the_game_offers_it() {
        let mut pump = vec![0u8; 0x40];
        let mut player = vec![0usize; 8];
        let mut session = vec![0usize; 8];
        let mut core = vec![0usize; 8];
        player[3] = pump.as_mut_ptr() as usize;
        session[2] = player.as_ptr() as usize;
        core[5] = session.as_ptr() as usize;
        let global = core.as_ptr() as usize;
        let way = Way { core: &raw const global as usize, session: 40, player: 16, pump: 24 };
        // SAFETY: guarded reads of this test's own memory.
        unsafe {
            // The rest offered, not the pump: left alone.
            assert_eq!(offered(&way), None);
            pump.as_mut_ptr().add(ON).write_volatile(1);
            assert_eq!(offered(&way), Some(pump.as_ptr() as usize));
            // Nobody playing (the menu): nothing followed.
            session.as_mut_ptr().add(2).write_volatile(0);
            assert_eq!(offered(&way), None);
        }
    }
}
