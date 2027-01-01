//! No rain in the shop's room (`character::room`, far under the ground, where the game goes on raining: owner 2026-12-30,
//! "it's raining inside the shop"). The game has its own word for it, a "no precipitation area" (tunnels): asked every
//! frame whether the camera is in one, it quiets the rain. Hooked, it's told so in the room; and the drops, drawn all the
//! same, are left out there as the game leaves them out with none to draw. The weather itself is never touched.
//!
//! Both are found by their code's shape (once in ETS2 1.61); not found, it rains as before. Not under TruckersMP.

use std::ffi::c_void;
use std::sync::Once;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use windows::Win32::System::LibraryLoader::GetModuleHandleW;

use crate::log;
use crate::navigation::Image;
use crate::ray::{pattern, under_truckersmp};

/// `bool dry(world, place)`: goes through the map's areas (`+0x6B0`), true in one without rain.
const DRY: &str = "48 89 5C 24 08 48 89 6C 24 10 48 89 74 24 18 57 48 83 EC 20 48 8D B9 ?? ?? ?? ?? 48 8B EA 48 8B 1F 48 3B FB \
                   74 25 66 66 0F 1F 84 00 00 00 00 00 48 8D 73 10 48 8B CD 48 8B D6 E8 ?? ?? ?? ?? 84 C0 75 1F 48 8B 1B 48 3B \
                   FB 75 E5 32 C0 48 8B 5C 24 30 48 8B 6C 24 38 48 8B 74 24 40 48 83 C4 20 5F C3 48 85 F6 74 E4 0F B6 46 02 24 \
                   01 EB DE";
/// `void draw(rain, scene, bool, bool)`: returns at once with no drops (`cmp dword ptr [rcx+60h], 0`).
const DRAW: &str = "40 55 57 41 56 48 8D AC 24 80 F7 FF FF 48 81 EC 80 09 00 00 83 79 60 00 4C 8B F2 48 8B F9 0F 84 ?? ?? ?? ?? \
                    0F 10 42 24 4C 89 BC 24 B8 09 00 00 45 33 FF";

static INDOORS: AtomicBool = AtomicBool::new(false);
static DRY_ORIGINAL: AtomicUsize = AtomicUsize::new(0);
static DRAW_ORIGINAL: AtomicUsize = AtomicUsize::new(0);

type Dry = unsafe extern "system" fn(*mut c_void, *mut c_void) -> u8;
type Draw = unsafe extern "system" fn(*mut c_void, *mut c_void, u8, u8);

unsafe extern "system" fn dry_detour(world: *mut c_void, place: *mut c_void) -> u8 {
    if INDOORS.load(Ordering::Acquire) {
        return 1;
    }
    // SAFETY: the trampoline of the function hooked, stored before the hook was on; the game's own arguments.
    unsafe { std::mem::transmute::<usize, Dry>(DRY_ORIGINAL.load(Ordering::Acquire))(world, place) }
}

unsafe extern "system" fn draw_detour(rain: *mut c_void, scene: *mut c_void, a: u8, b: u8) {
    if INDOORS.load(Ordering::Acquire) {
        return;
    }
    // SAFETY: as above.
    unsafe { std::mem::transmute::<usize, Draw>(DRAW_ORIGINAL.load(Ordering::Acquire))(rain, scene, a, b) }
}

/// The player is in the room, or not. The functions are looked for the first time in.
pub(crate) fn indoors(indoors: bool) {
    static FOUND: Once = Once::new();
    if indoors {
        FOUND.call_once(find);
    }
    INDOORS.store(indoors, Ordering::Release);
}

/// Whether the player is currently inside an underground room (hotel or convenience store).
pub(crate) fn is_indoors() -> bool {
    INDOORS.load(Ordering::Acquire)
}

fn find() {
    if under_truckersmp() {
        return;
    }
    // SAFETY: no name: the game's own executable, mapped for the process's life.
    let image = unsafe { GetModuleHandleW(None).ok().and_then(|base| Image::of(base.0 as usize)) };
    let Some(image) = image else { return };
    let both: [(&str, &str, *mut c_void, &AtomicUsize); 2] = [
        ("rain's dry places", DRY, dry_detour as *mut c_void, &DRY_ORIGINAL),
        ("rain's drops", DRAW, draw_detour as *mut c_void, &DRAW_ORIGINAL),
    ];
    for (name, shape, detour, original) in both {
        let Some(at) = image.unique_masked(&pattern(shape)) else {
            log!("rain: not found: the {name} (it rains in the shop too)");
            continue;
        };
        // SAFETY: the start of the one function of that shape, and a detour of its signature calling on through `original`.
        if let Err(e) = unsafe { crate::hooks::hook_now(at, detour, original, name) } {
            log!("rain: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shapes_are_whole() {
        assert_eq!((pattern(DRY).len(), pattern(DRY).iter().filter(|b| b.is_none()).count()), (0x6F, 8));
        assert_eq!((pattern(DRAW).len(), pattern(DRAW).iter().filter(|b| b.is_none()).count()), (0x33, 4));
    }

    /// The game installed on this PC, read as a file: each shape once in it (`-- --ignored the_game_has`).
    #[test]
    #[ignore]
    fn the_game_has_each_shape_once() {
        let game = std::fs::read(r"C:\Program Files (x86)\Steam\steamapps\common\Euro Truck Simulator 2\bin\win_x64\eurotrucks2.exe").unwrap();
        for shape in [DRY, DRAW] {
            let shape = pattern(shape);
            let fits = |w: &[u8]| w.iter().zip(&shape).all(|(b, p)| p.is_none_or(|p| *b == p));
            assert_eq!(game.windows(shape.len()).filter(|w| fits(w)).count(), 1);
        }
    }
}
