//! The pump's own sound, unbroken while the player fills the tank (owner 2026-12-26: "the refuelling's sound is
//! broken"): the fuel is let in slower than the game does by holding its key and letting it go by turns
//! (`character::refuel`'s `Flow`), and the game starts and stops its sound at each turn. So the game's own is kept
//! silent while the player pumps, and another of the same sound (the game's sound engine, FMOD Studio, makes it from the
//! same event) goes on from the first turn to the last, at the same place and as loud.
//!
//! Works with both vanilla ETS2/ATS (`3ba26ffe-54e4-4ff8-9fb1-a5bc50dee46d`) and sound mods such as
//! Sound Fixes Pack that replace `gas_station.bank` with a different FMOD event GUID: besides matching
//! the vanilla GUID and FMOD event path, we correlate `EventInstance::start` / `stop` with the pump
//! trigger edges (`gate(true)` / `gate(false)`) to automatically learn any mod's pump event GUID.

use std::cell::Cell;
use std::ffi::c_void;
use std::sync::Mutex;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::HMODULE;
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows::core::{PCSTR, w};

use crate::log;

type Start = unsafe extern "system" fn(usize) -> i32;
type Stop = unsafe extern "system" fn(usize, i32) -> i32;
type SetVolume = unsafe extern "system" fn(usize, f32) -> i32;

/// `event:/gas_station/gas_station` (`sound/world/gas_station.bank.guids`): 3ba26ffe-54e4-4ff8-9fb1-a5bc50dee46d.
const PUMP: [u8; 16] =
    [0xfe, 0x6f, 0xa2, 0x3b, 0xe4, 0x54, 0xf8, 0x4f, 0x9f, 0xb1, 0xa5, 0xbc, 0x50, 0xde, 0xe4, 0x6d];
/// Its position, velocity and the two ways it's turned (`FMOD_3D_ATTRIBUTES`).
type Place = [f32; 12];
/// `FMOD_STUDIO_PARAMETER_DESCRIPTION`, with room to spare; its id is after its name's address.
type Described = [u64; 16];
/// FMOD_STUDIO_PLAYBACK_STOPPED.
const PLAYBACK_STOPPED: i32 = 2;
/// Correlation window between `station::hold(true/false)` edges and FMOD `start`/`stop` calls.
const CORRELATE_WINDOW: Duration = Duration::from_millis(350);

/// The engine's functions called here (its C ones).
struct Engine {
    description: unsafe extern "system" fn(usize, *mut usize) -> i32,
    id: unsafe extern "system" fn(usize, *mut [u8; 16]) -> i32,
    path: Option<unsafe extern "system" fn(usize, *mut u8, i32, *mut i32) -> i32>,
    create: unsafe extern "system" fn(usize, *mut usize) -> i32,
    parameters: unsafe extern "system" fn(usize, *mut i32) -> i32,
    parameter: unsafe extern "system" fn(usize, i32, *mut Described) -> i32,
    value: unsafe extern "system" fn(usize, u64, *mut f32, *mut f32) -> i32,
    set_value: unsafe extern "system" fn(usize, u64, f32, i32) -> i32,
    place: unsafe extern "system" fn(usize, *mut Place) -> i32,
    set_place: unsafe extern "system" fn(usize, *const Place) -> i32,
    volume: unsafe extern "system" fn(usize, *mut f32, *mut f32) -> i32,
    playback_state: Option<unsafe extern "system" fn(usize, *mut i32) -> i32>,
    stop: unsafe extern "system" fn(usize, i32) -> i32,
    release: unsafe extern "system" fn(usize) -> i32,
}

static ENGINE: OnceLock<Option<Engine>> = OnceLock::new();
static START: AtomicUsize = AtomicUsize::new(0);
static STOP: AtomicUsize = AtomicUsize::new(0);
static SET_VOLUME: AtomicUsize = AtomicUsize::new(0);
/// Whether the player is pumping now.
static WANTED: AtomicBool = AtomicBool::new(false);

/// Candidate event instance started right after `station::hold(true)` while pumping (for mod GUID learning).
#[derive(Clone, Copy)]
struct Candidate {
    sound: usize,
    id: [u8; 16],
    volume: f32,
}

/// The game's own sounds silenced (the last few: each turn may be a new one), with the volume the game last gave them;
/// the plugin's own continuous instance; and dynamic mod-GUID correlation state.
struct Sounds {
    game: Vec<(usize, f32)>,
    ours: usize,
    learned_guid: Option<[u8; 16]>,
    candidates: Vec<Candidate>,
    logged_candidates: Vec<[u8; 16]>,
    last_hold_on: Option<Instant>,
    last_hold_off: Option<Instant>,
}

static SOUNDS: Mutex<Sounds> = Mutex::new(Sounds {
    game: Vec::new(),
    ours: 0,
    learned_guid: None,
    candidates: Vec::new(),
    logged_candidates: Vec::new(),
    last_hold_on: None,
    last_hold_off: None,
});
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

/// Formats an FMOD 16-byte GUID into canonical `{xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx}` string for logs.
fn format_guid(id: &[u8; 16]) -> String {
    let d1 = u32::from_le_bytes([id[0], id[1], id[2], id[3]]);
    let d2 = u16::from_le_bytes([id[4], id[5]]);
    let d3 = u16::from_le_bytes([id[6], id[7]]);
    format!(
        "{d1:08x}-{d2:04x}-{d3:04x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        id[8], id[9], id[10], id[11], id[12], id[13], id[14], id[15]
    )
}

/// Whether an FMOD event path string refers to a gas-station refuelling pump sound.
fn path_is_pump(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    lower.contains("gas_station") || lower.contains("refuel") || lower.contains("fuel_station") || lower.contains("fuel_pump")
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
    let path = at("FMOD_Studio_EventDescription_GetPath\0").map(|f| {
        // SAFETY: FMOD Studio C header signature.
        unsafe { std::mem::transmute::<unsafe extern "system" fn() -> isize, _>(f) }
    });
    let playback_state = at("FMOD_Studio_EventInstance_GetPlaybackState\0").map(|f| {
        // SAFETY: FMOD Studio C header signature.
        unsafe { std::mem::transmute::<unsafe extern "system" fn() -> isize, _>(f) }
    });
    let engine = Engine {
        description: function!("FMOD_Studio_EventInstance_GetDescription"),
        id: function!("FMOD_Studio_EventDescription_GetID"),
        path,
        create: function!("FMOD_Studio_EventDescription_CreateInstance"),
        parameters: function!("FMOD_Studio_EventDescription_GetParameterDescriptionCount"),
        parameter: function!("FMOD_Studio_EventDescription_GetParameterDescriptionByIndex"),
        value: function!("FMOD_Studio_EventInstance_GetParameterByID"),
        set_value: function!("FMOD_Studio_EventInstance_SetParameterByID"),
        place: function!("FMOD_Studio_EventInstance_Get3DAttributes"),
        set_place: function!("FMOD_Studio_EventInstance_Set3DAttributes"),
        volume: function!("FMOD_Studio_EventInstance_GetVolume"),
        playback_state,
        stop: function!("FMOD_Studio_EventInstance_Stop"),
        release: function!("FMOD_Studio_EventInstance_Release"),
    };
    // What the game itself calls (its C++ ones: the sound first, then as in C).
    let start = at("?start@EventInstance@Studio@FMOD@@QEAA?AW4FMOD_RESULT@@XZ\0")? as usize;
    let volume = at("?setVolume@EventInstance@Studio@FMOD@@QEAA?AW4FMOD_RESULT@@M@Z\0")? as usize;
    let stop = at("?stop@EventInstance@Studio@FMOD@@QEAA?AW4FMOD_RESULT@@W4FMOD_STUDIO_STOP_MODE@@@Z\0").map(|f| f as usize);
    // SAFETY: those functions' starts, detours of their signatures, all ready to run.
    let hooked = unsafe {
        crate::hooks::hook_now(volume, volume_detour as *mut c_void, &SET_VOLUME, "a sound's volume")
            .and_then(|()| crate::hooks::hook_now(start, start_detour as *mut c_void, &START, "a sound's start"))
    };
    if let Err(e) = hooked {
        log!("pump sound: as the game's ({e})");
        return None;
    }
    if let Some(stop_addr) = stop {
        // Best-effort hook for mod-GUID correlation; if unavailable, vanilla + path matching still work.
        // SAFETY: exact C++ method signature for `FMOD::Studio::EventInstance::stop`.
        let _ = unsafe { crate::hooks::hook_now(stop_addr, stop_detour as *mut c_void, &STOP, "a sound's stop") };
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

/// Ensures the FMOD hooks are installed ahead of the first pump squeeze (called when the nozzle enters the tank).
pub fn prepare() {
    let _ = engine();
}

/// Called by `character::station` whenever the underlying game pump hold flag transitions `true <-> false`.
pub fn gate(held: bool) {
    let now = Instant::now();
    let mut sounds = sounds();
    if held {
        sounds.last_hold_on = Some(now);
    } else {
        sounds.last_hold_off = Some(now);
    }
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
            sounds.candidates.clear();
            let ours = std::mem::take(&mut sounds.ours);
            if ours != 0 {
                // SAFETY: the plugin's own sound; one the engine let go of is only an error to it.
                unsafe {
                    (engine.stop)(ours, 0);
                    (engine.release)(ours);
                }
            }
            // Restore volumes on any game instances we muted while pumping.
            let set_volume_addr = SET_VOLUME.load(Ordering::Acquire);
            if set_volume_addr != 0 {
                // SAFETY: stored trampoline from `hook_now`.
                let set_volume = unsafe { std::mem::transmute::<usize, SetVolume>(set_volume_addr) };
                for (game, vol) in sounds.game.drain(..) {
                    // SAFETY: best-effort restore; invalid handles are ignored by FMOD.
                    unsafe {
                        set_volume(game, vol);
                    }
                }
            }
            return;
        }
        if let (Some(&(game, _)), true) = (sounds.game.last(), sounds.ours != 0) {
            // SAFETY: as above, for both sounds.
            unsafe { follow(engine, game, sounds.ours) };
        }
        // If a sound mod uses a finite-length clip that finished while the user is still holding the trigger, restart it.
        if sounds.ours != 0
            && let Some(get_state) = engine.playback_state
        {
            let mut state = -1i32;
            // SAFETY: `sounds.ours` is our own live FMOD EventInstance.
            if unsafe { get_state(sounds.ours, &mut state) } == 0 && state == PLAYBACK_STOPPED {
                let start_addr = START.load(Ordering::Acquire);
                if start_addr != 0 {
                    // SAFETY: stored trampoline from `hook_now`.
                    let start = unsafe { std::mem::transmute::<usize, Start>(start_addr) };
                    unsafe {
                        start(sounds.ours);
                    }
                }
            }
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

/// Checks whether `description` matches the pump event by vanilla GUID, learned mod GUID, or FMOD path.
///
/// # Safety
/// `description` is a live `FMOD_STUDIO_EVENTDESCRIPTION*`.
unsafe fn matches_pump_event(engine: &Engine, description: usize, id: &[u8; 16], learned: Option<[u8; 16]>) -> bool {
    if *id == PUMP || learned.is_some_and(|g| g == *id) {
        return true;
    }
    if let Some(get_path) = engine.path {
        let mut buf = [0u8; 256];
        let mut retrieved = 0i32;
        // SAFETY: stack buffer of 256 bytes, valid FMOD EventDescription.
        if unsafe { get_path(description, buf.as_mut_ptr(), buf.len() as i32, &mut retrieved) } == 0
            && retrieved > 1
        {
            let len = (retrieved as usize - 1).min(buf.len());
            if let Ok(path) = std::str::from_utf8(&buf[..len])
                && path_is_pump(path)
            {
                return true;
            }
        }
    }
    false
}

/// Spawns and starts `sounds.ours` cloned from `sound`'s description if not already running.
///
/// # Safety
/// `sound` and `description` are live FMOD handles; `start` and `set_volume` are valid trampolines.
unsafe fn ensure_ours_playing(
    engine: &Engine,
    sounds: &mut Sounds,
    sound: usize,
    description: usize,
    volume: f32,
    start: Start,
    set_volume: SetVolume,
) {
    if sounds.ours != 0 {
        return;
    }
    // SAFETY: caller's contract.
    unsafe {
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
        if (engine.description)(sound, &mut description) != 0 || (engine.id)(description, &mut id) != 0 {
            return;
        }
        let matched = matches_pump_event(engine, description, &id, sounds.learned_guid);
        if !matched {
            // Dynamic learning for sound mods (e.g. Sound Fixes Pack) whose gas_station GUID differs from vanilla:
            // record any event started right after `station::hold(true)` so `stop_detour` can confirm it.
            if sounds.learned_guid.is_none()
                && sounds.last_hold_on.is_some_and(|t| t.elapsed() <= CORRELATE_WINDOW)
            {
                let mut vol = 1.0;
                (engine.volume)(sound, &mut vol, std::ptr::null_mut());
                if let Some(existing) = sounds.candidates.iter_mut().find(|c| c.sound == sound) {
                    existing.id = id;
                    existing.volume = vol;
                } else {
                    if sounds.candidates.len() >= KEPT {
                        sounds.candidates.remove(0);
                    }
                    sounds.candidates.push(Candidate { sound, id, volume: vol });
                }
                if sounds.logged_candidates.len() < KEPT && !sounds.logged_candidates.contains(&id) {
                    sounds.logged_candidates.push(id);
                    log!("pump sound: candidate event {} started after trigger", format_guid(&id));
                }
            }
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
        ensure_ours_playing(engine, &mut sounds, sound, description, volume, start, set_volume);
        if sounds.game.len() >= KEPT {
            sounds.game.remove(0);
        }
        sounds.game.push((sound, volume));
        set_volume(sound, 0.0);
    }
}

unsafe extern "system" fn stop_detour(sound: usize, mode: i32) -> i32 {
    // SAFETY: stored trampoline from `hook_now`.
    let stop = unsafe { std::mem::transmute::<usize, Stop>(STOP.load(Ordering::Acquire)) };
    if !OWN.get() && WANTED.load(Ordering::Acquire) {
        own(|| {
            // SAFETY: the sound the game is stopping now.
            unsafe { stopping(sound) }
        });
    }
    // SAFETY: as the game called it.
    unsafe { stop(sound, mode) }
}

/// If a candidate event that started right after `station::hold(true)` is now stopped right after
/// `station::hold(false)` while the player is still actively pumping, lock its GUID as the mod's pump
/// event and immediately launch our continuous clone so the audio never cuts out.
///
/// # Safety
/// `sound` is a live FMOD EventInstance being stopped by the game.
unsafe fn stopping(sound: usize) {
    let Some(Some(engine)) = ENGINE.get() else { return };
    let mut sounds = sounds();
    if sounds.learned_guid.is_some() {
        return;
    }
    if !sounds.last_hold_off.is_some_and(|t| t.elapsed() <= CORRELATE_WINDOW) {
        return;
    }
    let Some(idx) = sounds.candidates.iter().position(|c| c.sound == sound) else {
        return;
    };
    let cand = sounds.candidates.remove(idx);
    sounds.learned_guid = Some(cand.id);
    log!(
        "pump sound: learned mod event GUID {} (correlated with pump trigger)",
        format_guid(&cand.id)
    );
    // Start our continuous clone immediately so there is no audio gap on this first pause turn.
    let start_addr = START.load(Ordering::Acquire);
    let set_volume_addr = SET_VOLUME.load(Ordering::Acquire);
    if start_addr == 0 || set_volume_addr == 0 {
        return;
    }
    // SAFETY: valid trampolines and live `sound` before the game's `stop` runs.
    unsafe {
        let mut description = 0usize;
        if (engine.description)(sound, &mut description) != 0 || description == 0 {
            return;
        }
        let start = std::mem::transmute::<usize, Start>(start_addr);
        let set_volume = std::mem::transmute::<usize, SetVolume>(set_volume_addr);
        let mut vol = cand.volume;
        (engine.volume)(sound, &mut vol, std::ptr::null_mut());
        if vol <= 0.01 {
            vol = cand.volume.max(0.5);
        }
        ensure_ours_playing(engine, &mut sounds, sound, description, vol, start, set_volume);
        if sounds.game.len() >= KEPT {
            sounds.game.remove(0);
        }
        sounds.game.push((sound, vol));
        set_volume(sound, 0.0);
    }
}

unsafe extern "system" fn volume_detour(sound: usize, volume: f32) -> i32 {
    // SAFETY: the engine's own function (`hook_now` stored it before the hook was on).
    let set_volume = unsafe { std::mem::transmute::<usize, SetVolume>(SET_VOLUME.load(Ordering::Acquire)) };
    let (mut volume, mut ours) = (volume, 0);
    if !OWN.get() && WANTED.load(Ordering::Acquire) {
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

    #[test]
    fn formats_vanilla_pump_guid_and_matches_pump_paths() {
        assert_eq!(format_guid(&PUMP), "3ba26ffe-54e4-4ff8-9fb1-a5bc50dee46d");
        assert!(path_is_pump("event:/gas_station/gas_station"));
        assert!(path_is_pump("event:/world/Gas_Station_Loop"));
        assert!(path_is_pump("event:/sfx/refuel_nozzle"));
        assert!(!path_is_pump("event:/truck/engine"));
        assert!(!path_is_pump("event:/ui/click"));
    }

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
