//! The game being closed with the player on foot (owner 2026-12-27: 39 crashes on closing since 12-19).
//!
//! The walking camera holds the game's walking controls (`camwalk_*`, at its `CONTROLS`). The scene that makes one lets
//! it go before the game ends; ours was held until the plugin is unloaded, which comes later than the game deleting its
//! controls: "Attempt to delete input object to which external reference exists", and the game stopped there, on its
//! own `RaiseException`. So walking stops as the core object (which holds the world walked in) begins to end, on closing
//! the game or leaving to its menu, with the world and the controls still there.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use super::memory::{Game, fits, pattern, read};
use crate::{hooks, log};

/// Where a core's vtable has its ending (each kind of core its own, all with `ENDING` inside).
const END_SLOT: usize = 1;
/// How far into a kind's ending its call of `ENDING` is looked for (at most 0xb2 in, in 1.62.4.2).
const WITHIN: usize = 0x120;
/// What every kind's ending calls, from its first byte: the frame's pushes; `mov rdi, rcx; mov rcx, [rcx+..]; test rcx,
/// rcx; je ..; mov rax, [rcx]; mov edx, 1; call [rax]; xor r15d, r15d; mov rcx, rdi; mov [rdi+..], r15; call ..;
/// mov rcx, [..]; test rcx, rcx; je ..; call ..`.
const ENDING: &str = "48 89 5C 24 08 48 89 6C 24 10 48 89 74 24 18 57 41 56 41 57 48 83 EC 20 48 8B F9 \
                      48 8B 89 ?? ?? ?? ?? 48 85 C9 74 0A 48 8B 01 BA 01 00 00 00 FF 10 45 33 FF 48 8B CF \
                      4C 89 BF ?? ?? ?? ?? E8 ?? ?? ?? ?? 48 8B 0D ?? ?? ?? ?? 48 85 C9 74 05 E8";

static ORIGINAL: AtomicUsize = AtomicUsize::new(0);
static TRIED: AtomicBool = AtomicBool::new(false);

/// Where the calls (`E8`) in `code`, itself at `at`, go.
fn calls(code: &[u8], at: usize) -> impl Iterator<Item = usize> + '_ {
    code.windows(5).enumerate().filter(|(_, b)| b[0] == 0xe8).map(move |(i, b)| {
        (at + i + 5).wrapping_add_signed(i32::from_le_bytes([b[1], b[2], b[3], b[4]]) as isize)
    })
}

/// Watches for the core walked in ending, once a process: from the first walk on (nothing is hooked without one).
pub(super) fn watch(game: &Game) {
    if TRIED.swap(true, Ordering::AcqRel) {
        return;
    }
    // SAFETY: the game's core object and its vtable, read guarded.
    let end = unsafe {
        read::<usize>(game.core)
            .filter(|&core| core != 0)
            .and_then(|core| read::<usize>(core))
            .and_then(|vtable| read::<usize>(vtable + END_SLOT * 8))
    };
    let wanted = pattern(ENDING);
    let known = end.filter(|&end| game.image.in_code(end)).filter(|&end| {
        game.image.code_at(end, WITHIN).is_some_and(|code| {
            calls(code, end).any(|to| {
                game.image.in_code(to) && game.image.code_at(to, wanted.len()).is_some_and(|b| fits(b, &wanted))
            })
        })
    });
    let Some(end) = known else {
        log!("character: the game's closing not found (closing it on foot may end in the game's error)");
        return;
    };
    // SAFETY: the start of the game's function, known by what it calls; the detour keeps its arguments and goes on to it.
    if let Err(why) = unsafe { hooks::hook_now(end, detour as *mut std::ffi::c_void, &ORIGINAL, "the game's closing") } {
        log!("character: the game's closing not watched: {why}");
    }
}

/// Calls `closing`, then goes on to the game's function by a jump, not a call: the plugin may be unloaded inside it, and
/// nothing may return here after that.
#[unsafe(naked)]
unsafe extern "system" fn detour() {
    std::arch::naked_asm!(
        "push rcx",
        "push rdx",
        "sub rsp, 40",
        "call {closing}",
        "add rsp, 40",
        "pop rdx",
        "pop rcx",
        "jmp qword ptr [rip + {original}]",
        closing = sym closing,
        original = sym ORIGINAL,
    )
}

/// On the game's main thread, `core` whole: before anything of it is let go.
extern "system" fn closing(core: usize) {
    hooks::guarded(|| {
        log!("character: the game is leaving the world");
        super::game_closing(core);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_call_is_followed() {
        assert_eq!(calls(&[0x90, 0xe8, 0x10, 0, 0, 0, 0xc3], 0x1000).collect::<Vec<_>>(), vec![0x1016]);
        assert_eq!(calls(&[0xe8, 0xfb, 0xff, 0xff, 0xff], 0x1000).collect::<Vec<_>>(), vec![0x1000], "backwards");
    }

    /// The game's own executable on this PC, where it is installed: what the endings call, found once, and five kinds of
    /// core calling it near the start of theirs.
    #[test]
    #[ignore]
    fn found_in_the_installed_game() {
        let path = r"C:\Program Files (x86)\Steam\steamapps\common\Euro Truck Simulator 2\bin\win_x64\eurotrucks2.exe";
        let exe = std::fs::read(path).unwrap();
        let wanted = pattern(ENDING);
        let at: Vec<usize> =
            (0..exe.len() - wanted.len()).filter(|&i| exe[i] == 0x48 && fits(&exe[i..], &wanted)).collect();
        assert_eq!(at.len(), 1, "{at:x?}");
        // Offsets in one section: a call's distance is the same in the file.
        assert_eq!(calls(&exe[..at[0] + 0x1000000], 0).filter(|&to| to == at[0]).count(), 5);
    }

    static SEEN: AtomicUsize = AtomicUsize::new(0);
    static NEXT: AtomicUsize = AtomicUsize::new(0);

    extern "system" fn the_games(core: usize) -> usize {
        NEXT.store(core, Ordering::Release);
        core + 1
    }

    /// The detour's own shape: the argument kept for the game's function, and its answer given back.
    #[test]
    fn the_detour_goes_on_to_the_games_function() {
        ORIGINAL.store(the_games as *const () as usize, Ordering::Release);
        // SAFETY: the detour takes the game's one argument and jumps to `the_games`, of this same signature.
        let call: extern "system" fn(usize) -> usize = unsafe { std::mem::transmute(detour as *const ()) };
        SEEN.store(call(0x1234), Ordering::Release);
        assert_eq!((NEXT.load(Ordering::Acquire), SEEN.load(Ordering::Acquire)), (0x1234, 0x1235));
    }
}
