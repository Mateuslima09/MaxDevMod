//! The pump's own sound, unbroken while the player fills the tank (owner 2026-12-26: "the refuelling's sound is
//! broken"): the fuel is let in slower than the game does by holding its key and letting it go by turns
//! (`character::refuel`'s `Flow`), and the game starts and stops its sound at each turn. So the game's own is kept
//! silent while the player pumps, and another of the same sound (the game's sound engine, FMOD Studio, makes it from the
//! same event) goes on from the first turn to the last, at the same place and as loud.
//!
//! Only two of the engine's functions are hooked, the first time the player fills by hand: a sound's start, to know the
//! pump's, and its volume, for the game's to stay silent. Nothing is done to any other sound.

use std::cell::Cell;
use std::ffi::c_void;
use std::sync::Mutex;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use windows::Win32::Foundation::HMODULE;
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows::core::{PCSTR, w};

use crate::log;

type Start = unsafe extern "system" fn(usize) -> i32;
type SetVolume = unsafe extern "system" fn(usize, f32) -> i32;

/// `event:/gas_station/gas_station` (`sound/world/gas_station.bank.guids`): 3ba26ffe-54e4-4ff8-9fb1-a5bc50dee46d.
const PUMP: [u8; 16] =
    [0xfe, 0x6f, 0xa2, 0x3b, 0xe4, 0x54, 0xf8, 0x4f, 0x9f, 0xb1, 0xa5, 0xbc, 0x50, 0xde, 0xe4, 0x6d];
/// Its position, velocity and the two ways it's turned (`FMOD_3D_ATTRIBUTES`).
type Place = [f32; 12];
/// `FMOD_STUDIO_PARAMETER_DESCRIPTION`, with room to spare; its id is after its name's address.
type Described = [u64; 16];

/// The engine's functions called here (its C ones).
struct Engine {
    description: unsafe extern "system" fn(usize, *mut usize) -> i32,
    id: unsafe extern "system" fn(usize, *mut [u8; 16]) -> i32,
    create: unsafe extern "system" fn(usize, *mut usize) -> i32,
    parameters: unsafe extern "system" fn(usize, *mut i32) -> i32,
    parameter: unsafe extern "system" fn(usize, i32, *mut Described) -> i32,
    value: unsafe extern "system" fn(usize, u64, *mut f32, *mut f32) -> i32,
    set_value: unsafe extern "system" fn(usize, u64, f32, i32) -> i32,
    place: unsafe extern "system" fn(usize, *mut Place) -> i32,
    set_place: unsafe extern "system" fn(usize, *const Place) -> i32,
    volume: unsafe extern "system" fn(usize, *mut f32, *mut f32) -> i32,
    stop: unsafe extern "system" fn(usize, i32) -> i32,
    release: unsafe extern "system" fn(usize) -> i32,
}

static ENGINE: OnceLock<Option<Engine>> = OnceLock::new();
static START: AtomicUsize = AtomicUsize::new(0);
static SET_VOLUME: AtomicUsize = AtomicUsize::new(0);
/// Whether the player is pumping now.
static WANTED: AtomicBool = AtomicBool::new(false);

/// The game's own sounds silenced (the last few: each turn may be a new one), with the volume the game last gave them;
/// and the plugin's.
struct Sounds {
    game: Vec<(usize, f32)>,
    ours: usize,
}
static SOUNDS: Mutex<Sounds> = Mutex::new(Sounds { game: Vec::new(), ours: 0 });
const KEPT: usize = 8;

thread_local! {
    /// The plugin's own calls to the engine land in its hooks too: let through.
    static OWN: Cell<bool> = const { Cell::new(false) };
}

fn sounds() -> std::sync::MutexGuard<'static, Sounds> {
    SOUNDS.lock().unwrap_or_else(|e| e.into_inner())
}

/// `f`, its calls to the engine the plugin's own; a panic in it goes no further.
fn own(f: impl FnOnce()) {
    if OWN.replace(true) {
        return;
    }
    crate::hooks::contained("the pump's sound", (), f);
    OWN.set(false);
}

/// # Safety
/// `module` is FMOD Studio's (2.x, as the game's), loaded for good.
unsafe fn find(module: HMODULE) -> Option<Engine> {
    // SAFETY: a name with its end; the module's (the caller's contract).
    let at = |name: &str| unsafe { GetProcAddress(module, PCSTR(name.as_ptr())) };
    macro_rules! function {
        ($name:expr) => {
            // SAFETY: the engine's function of that name, of that signature (its C header, fmod_studio.h).
            unsafe { std::mem::transmute::<unsafe extern "system" fn() -> isize, _>(at(concat!($name, "\0"))?) }
        };
    }
    let engine = Engine {
        description: function!("FMOD_Studio_EventInstance_GetDescription"),
        id: function!("FMOD_Studio_EventDescription_GetID"),
        create: function!("FMOD_Studio_EventDescription_CreateInstance"),
        parameters: function!("FMOD_Studio_EventDescription_GetParameterDescriptionCount"),
        parameter: function!("FMOD_Studio_EventDescription_GetParameterDescriptionByIndex"),
        value: function!("FMOD_Studio_EventInstance_GetParameterByID"),
        set_value: function!("FMOD_Studio_EventInstance_SetParameterByID"),
        place: function!("FMOD_Studio_EventInstance_Get3DAttributes"),
        set_place: function!("FMOD_Studio_EventInstance_Set3DAttributes"),
        volume: function!("FMOD_Studio_EventInstance_GetVolume"),
        stop: function!("FMOD_Studio_EventInstance_Stop"),
        release: function!("FMOD_Studio_EventInstance_Release"),
    };
    // What the game itself calls (its C++ ones: the sound first, then as in C).
    let start = at("?start@EventInstance@Studio@FMOD@@QEAA?AW4FMOD_RESULT@@XZ\0")? as usize;
    let volume = at("?setVolume@EventInstance@Studio@FMOD@@QEAA?AW4FMOD_RESULT@@M@Z\0")? as usize;
    // SAFETY: those functions' starts, detours of their signatures, both ready to run.
    let hooked = unsafe {
        crate::hooks::hook_now(volume, volume_detour as *mut c_void, &SET_VOLUME, "a sound's volume")
            .and_then(|()| crate::hooks::hook_now(start, start_detour as *mut c_void, &START, "a sound's start"))
    };
    if let Err(e) = hooked {
        log!("pump sound: as the game's ({e})");
        return None;
    }
    Some(engine)
}

fn engine() -> Option<&'static Engine> {
    ENGINE
        .get_or_init(|| {
            // SAFETY: the game's sound engine, loaded as long as it runs.
            let found = unsafe { GetModuleHandleW(w!("fmodstudio.dll")).ok().and_then(|module| find(module)) };
            log!("pump sound: the sound engine {}", if found.is_some() { "found" } else { "not found" });
            found
        })
        .as_ref()
}

/// Each frame: whether the player is pumping. The sound goes on while so, and ends, as the game's does, once not.
pub fn pumping(on: bool) {
    let was = WANTED.swap(on, Ordering::AcqRel);
    if !on && !was {
        return;
    }
    let Some(engine) = engine() else { return };
    own(|| {
        let mut sounds = sounds();
        if !on {
            let ours = std::mem::take(&mut sounds.ours);
            if ours != 0 {
                // SAFETY: the plugin's own sound; one the engine let go of is only an error to it.
                unsafe {
                    (engine.stop)(ours, 0);
                    (engine.release)(ours);
                }
            }
            return;
        }
        if let (Some(&(game, _)), true) = (sounds.game.last(), sounds.ours != 0) {
            // SAFETY: as above, for both sounds.
            unsafe { follow(engine, game, sounds.ours) };
        }
    });
}

/// `ours` where the game's is, and heard as it is (from the cab, from outside: its parameters).
///
/// # Safety
/// Sounds the engine gave (gone since: an error to it, nothing done).
unsafe fn follow(engine: &Engine, game: usize, ours: usize) {
    // SAFETY: the caller's contract; what's written lies here.
    unsafe {
        let mut place = Place::default();
        if (engine.place)(game, &mut place) != 0 {
            return;
        }
        (engine.set_place)(ours, &place);
        let (mut description, mut count) = (0, 0);
        if (engine.description)(game, &mut description) != 0 || (engine.parameters)(description, &mut count) != 0 {
            return;
        }
        for i in 0..count.min(8) {
            let (mut described, mut value) = (Described::default(), 0.0);
            if (engine.parameter)(description, i, &mut described) == 0
                && (engine.value)(game, described[1], &mut value, std::ptr::null_mut()) == 0
            {
                (engine.set_value)(ours, described[1], value, 0);
            }
        }
    }
}

unsafe extern "system" fn start_detour(sound: usize) -> i32 {
    // SAFETY: the engine's own function (`hook_now` stored it before the hook was on), called as the game did.
    let start = unsafe { std::mem::transmute::<usize, Start>(START.load(Ordering::Acquire)) };
    if !OWN.get() {
        own(|| {
            // SAFETY: the sound the game starts now.
            unsafe { starting(sound, start) }
        });
    }
    // SAFETY: as above.
    unsafe { start(sound) }
}

/// The game about to start `sound`: the pump's, silent while the player pumps, the plugin's started for it.
///
/// # Safety
/// `sound` as the game has it, `start` the engine's own.
unsafe fn starting(sound: usize, start: Start) {
    let mut sounds = sounds();
    let known = sounds.game.iter().position(|(game, _)| *game == sound);
    let wanted = WANTED.load(Ordering::Acquire);
    if !wanted && known.is_none() {
        return;
    }
    let Some(Some(engine)) = ENGINE.get() else { return };
    // SAFETY: the engine's functions, on the game's live sound and what they gave.
    unsafe {
        let set_volume = std::mem::transmute::<usize, SetVolume>(SET_VOLUME.load(Ordering::Acquire));
        if !wanted {
            // The game's again (filling from the cab), as loud as it had it.
            if let Some(i) = known {
                let (_, volume) = sounds.game.remove(i);
                set_volume(sound, volume);
            }
            return;
        }
        let (mut description, mut id) = (0, [0u8; 16]);
        if (engine.description)(sound, &mut description) != 0
            || (engine.id)(description, &mut id) != 0
            || id != PUMP
        {
            return;
        }
        let volume = match known {
            Some(i) => sounds.game.remove(i).1,
            None => {
                let mut volume = 1.0;
                (engine.volume)(sound, &mut volume, std::ptr::null_mut());
                volume
            }
        };
        if sounds.ours == 0 {
            let mut ours = 0;
            if (engine.create)(description, &mut ours) != 0 || ours == 0 {
                return;
            }
            follow(engine, sound, ours);
            set_volume(ours, volume);
            if start(ours) != 0 {
                (engine.release)(ours);
                return;
            }
            sounds.ours = ours;
            log!("pump sound: going on by itself");
        }
        if sounds.game.len() >= KEPT {
            sounds.game.remove(0);
        }
        sounds.game.push((sound, volume));
        set_volume(sound, 0.0);
    }
}

unsafe extern "system" fn volume_detour(sound: usize, volume: f32) -> i32 {
    // SAFETY: the engine's own function (`hook_now` stored it before the hook was on).
    let set_volume = unsafe { std::mem::transmute::<usize, SetVolume>(SET_VOLUME.load(Ordering::Acquire)) };
    let (mut volume, mut ours) = (volume, 0);
    if !OWN.get() {
        own(|| {
            let mut sounds = sounds();
            let plugins = sounds.ours;
            if let Some(kept) = sounds.game.iter_mut().find(|(game, _)| *game == sound) {
                (kept.1, ours) = (volume, plugins);
                volume = 0.0;
                if ours != 0 {
                    // SAFETY: the plugin's own sound.
                    unsafe { set_volume(ours, kept.1) };
                }
            }
        });
    }
    // SAFETY: as the game called it.
    unsafe { set_volume(sound, volume) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::CString;
    use windows::Win32::System::LibraryLoader::{LOAD_WITH_ALTERED_SEARCH_PATH, LoadLibraryExA};

    /// With the game's own engine and sound: `WESTPLAY_FMOD` its `bin/win_x64`, `WESTPLAY_BANKS` a folder with its
    /// `m_master.bank` and `gas.bank` (sound/master/master.bank, sound/world/gas_station.bank). Silent.
    #[test]
    #[ignore]
    fn the_games_turns_are_silent_and_the_sound_goes_on() {
        let (bin, banks) = (std::env::var("WESTPLAY_FMOD").unwrap(), std::env::var("WESTPLAY_BANKS").unwrap());
        // SAFETY: the engine used as its header says, on this thread.
        unsafe {
            let load = |name: &str| {
                let path = CString::new(format!("{bin}\\{name}")).unwrap();
                LoadLibraryExA(PCSTR(path.as_ptr().cast()), None, LOAD_WITH_ALTERED_SEARCH_PATH).unwrap()
            };
            load("fmod.dll");
            let studio = load("fmodstudio.dll");
            macro_rules! f {
                ($name:expr, $($t:ty),*) => {
                    std::mem::transmute::<_, unsafe extern "system" fn($($t),*) -> i32>(
                        GetProcAddress(studio, PCSTR(concat!($name, "\0").as_ptr())).unwrap(),
                    )
                };
            }
            let mut system = 0usize;
            let made = (0x20200..0x20320).any(|v| f!("FMOD_Studio_System_Create", *mut usize, u32)(&mut system, v) == 0);
            assert!(made);
            // (No sound device: FMOD_OUTPUTTYPE_NOSOUND on the core system.)
            let mut core = 0usize;
            f!("FMOD_Studio_System_GetCoreSystem", usize, *mut usize)(system, &mut core);
            let fmod = GetModuleHandleW(w!("fmod.dll")).unwrap();
            let output = GetProcAddress(fmod, PCSTR(c"FMOD_System_SetOutput".as_ptr().cast())).unwrap();
            let output: unsafe extern "system" fn(usize, i32) -> i32 = std::mem::transmute(output);
            assert_eq!(output(core, 2), 0);
            assert_eq!(f!("FMOD_Studio_System_Initialize", usize, i32, u32, u32, usize)(system, 64, 0, 0, 0), 0);
            for bank in ["m_master.bank", "gas.bank"] {
                let (path, mut out) = (CString::new(format!("{banks}\\{bank}")).unwrap(), 0usize);
                let load = f!("FMOD_Studio_System_LoadBankFile", usize, *const i8, u32, *mut usize);
                assert_eq!(load(system, path.as_ptr().cast(), 0, &mut out), 0);
            }
            let mut event = 0usize;
            let by_id = f!("FMOD_Studio_System_GetEventByID", usize, *const [u8; 16], *mut usize);
            assert_eq!(by_id(system, &PUMP, &mut event), 0);
            let update = f!("FMOD_Studio_System_Update", usize);
            let state = |sound: usize| {
                let mut state = -1;
                f!("FMOD_Studio_EventInstance_GetPlaybackState", usize, *mut i32)(sound, &mut state);
                state
            };
            // The functions as the game calls them.
            let start = f!("?start@EventInstance@Studio@FMOD@@QEAA?AW4FMOD_RESULT@@XZ", usize);
            let set_volume = f!("?setVolume@EventInstance@Studio@FMOD@@QEAA?AW4FMOD_RESULT@@M@Z", usize, f32);
            pumping(true);
            let engine = engine().expect("found and hooked");
            let volume = |sound: usize| {
                let mut volume = -1.0;
                (engine.volume)(sound, &mut volume, std::ptr::null_mut());
                volume
            };
            let run = |steps: u32| {
                for _ in 0..steps {
                    update(system);
                    if WANTED.load(Ordering::Acquire) {
                        pumping(true);
                    }
                    std::thread::sleep(std::time::Duration::from_millis(16));
                }
            };
            let (mut ours, mut place) = (0, Place::default());
            (place[0], place[8], place[10]) = (7.0, 1.0, 1.0);
            let mut game = 0;
            for turn in 0..6 {
                // The same sound again, or a new one.
                if turn % 2 == 0 {
                    assert_eq!((engine.create)(event, &mut game), 0);
                    set_volume(game, 0.6);
                }
                assert_eq!(start(game), 0);
                (engine.set_place)(game, &place);
                set_volume(game, 0.5);
                run(20);
                assert_eq!(volume(game), 0.0, "turn {turn}");
                let now = sounds().ours;
                assert!(now != 0 && (ours == 0 || now == ours), "one sound all along");
                ours = now;
                assert_eq!(volume(ours), 0.5);
                let mut at = Place::default();
                (engine.place)(ours, &mut at);
                assert_eq!(at, place);
                (engine.stop)(game, 0);
                run(20);
                assert_eq!(state(ours), 0, "still playing between the turns");
            }
            pumping(false);
            run(60);
            assert!(state(ours) != 0, "over");
            // From the cab, the game's own is heard again.
            assert_eq!(start(game), 0);
            assert_eq!(volume(game), 0.5);
            assert_eq!(sounds().ours, 0);
        }
    }
}
