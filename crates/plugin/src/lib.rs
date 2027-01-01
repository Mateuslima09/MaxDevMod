//! WestPlay SCS SDK plugin (`westplay.dll`).
//!
//! Loaded by ETS2/ATS from `bin/win_x64/plugins`. The game calls `scs_telemetry_init` /
//! `scs_telemetry_shutdown` on its main thread, possibly several times per process (`sdk reload`). Under
//! TruckersMP its client loads it too, as one of its own plugins (`truckersmp_init`: `truckersmp`).

mod air_hose;
mod air_hose_place;
mod cab_mouse;
mod radio_px;
mod bank;
mod brake_hud;
mod drunk;
mod brake_smoke;
mod gear_hud;
mod needs;
mod gesture_wheel;
mod bridge;
mod cab_depth;
mod depth_probe;
mod cab_hands;
mod cab_light;
mod cab_windows;
mod central;
mod camera;
mod character;
mod commands;
mod core;
mod d3d;
mod dirt;
mod dirt_cost;
mod dirt_probe;
mod dirt_render;
mod dirt_tex;
mod dirt_trace;
mod tire_tracks;
mod hose_draw;
mod held_draw;
mod pump_eye;
mod pump_sound;
mod pump_hose;
mod fade;
mod fleet;
mod photo_camera;
mod float_panel;
mod float_screen;
mod frame;
mod fuel_bubble;
mod seat_bubble;
mod voice_hud;
mod name_tags;
mod fuel_meter;
mod game;
mod game_menu;
mod handset;
mod headlights;
mod hints;
mod hires;
mod hooks;
mod hud;
mod input;
mod interaction;
mod job_market;
mod job_transition;
mod keybinds;
mod key_choice;
mod keyboard;
mod life;
mod log;
mod menu_probe;
mod mapa_vivo_sonda;
mod mapa_vivo_dump;
mod hide_virtual;
mod mirror;
mod mirror_camera_probe;
mod mirror_memory_scan;
mod mirror_probe;
mod mirror_stack;
mod probes;
mod query_probe;
mod rear_camera;
mod virtual_toggle;
mod mod_mount;
mod money;
mod navigation;
mod rain;
mod ray;
mod reversing;
mod screens;
mod shaders;
mod speaker_card;
mod speaker_place;
mod scs;
mod telemetry;
mod till_screen;
mod truckersmp;
mod typing;
mod flashlight_mode;
mod wash_mode;

use std::ffi::{CStr, CString};

use scs::{SCS_LOG_TYPE_MESSAGE, SCS_RESULT_OK, SCS_RESULT_UNSUPPORTED, TelemetryInitParamsV100};

/// Entry point called by the game when it activates the telemetry API. A panic on the way leaves the game as
/// it was (no hooks) and declines.
///
/// # Safety
/// Called by the game with a valid `params` pointer for the negotiated `version`, on its main thread.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn scs_telemetry_init(version: u32, params: *const TelemetryInitParamsV100) -> i32 {
    // SAFETY: as the game calls this (the contract above), so `init` is called.
    let result = hooks::contained("scs_telemetry_init", None, || Some(unsafe { init(version, params) }));
    result.unwrap_or_else(|| {
        // SAFETY: on the game's main thread, no detour running: the hooks were made here, and never switched
        // on if `init` didn't get that far.
        unsafe { hooks::remove_all() };
        SCS_RESULT_UNSUPPORTED
    })
}

/// # Safety
/// As [`scs_telemetry_init`].
unsafe fn init(version: u32, params: *const TelemetryInitParamsV100) -> i32 {
    // SAFETY: the game passes `params` for the negotiated `version` (checked first), on its main thread, its
    // strings and log callback alive through the call (the SDK's contract); the plugin's own setup (its hooks,
    // the camera's search) is meant for exactly this moment.
    unsafe {
        if version != scs::SCS_TELEMETRY_VERSION_1_01 && version != scs::SCS_TELEMETRY_VERSION_1_00 {
            return SCS_RESULT_UNSUPPORTED;
        }
        let Some(params) = params.as_ref() else {
            return SCS_RESULT_UNSUPPORTED;
        };

        log::init();
        shaders::warm_up();
        dirt_tex::warm_up();
        maybe_launch_app();
        let game_name = cstr(params.common.game_name);
        let game_id = cstr(params.common.game_id);
        let game_version = params.common.game_version;
        log::set_game(&game_id);
        log!(
            "westplay {} loaded: {game_name} ({game_id}), telemetry game version {}.{}, api {}.{}",
            env!("CARGO_PKG_VERSION"),
            scs::major_version(game_version),
            scs::minor_version(game_version),
            scs::major_version(version),
            scs::minor_version(version),
        );

        telemetry::register(params);
        camera::locate();
        headlights::install();
        cab_windows::install();
        // WestPlay's screen mod, before the game mounts the profile's mods.
        mod_mount::mount(&game_id);

        // Screen interaction is optional: without it the screens still work, they just can't be used.
        if let Err(e) = input::install() {
            log!("input hook install failed: {e}");
        }
        if let Err(e) = keyboard::install() {
            log!("keyboard hook install failed: {e}");
        }
        let status = match d3d::install().and_then(|()| hooks::enable_all()) {
            Ok(()) => {
                log!("hooks enabled");
                "hooks installed".to_string()
            }
            Err(e) => {
                log!("hook install failed: {e}");
                format!("hook install failed: {e}")
            }
        };

        if let Some(game_log) = params.common.log
            && let Ok(message) = CString::new(format!("[westplay] {status}; log: {}", log::log_dir().display()))
        {
            game_log(SCS_LOG_TYPE_MESSAGE, message.as_ptr());
        }

        SCS_RESULT_OK
    }
}

/// Entry point called by the game when it activates the input API: the truck's commands from the phone
/// (`commands`). Declines on a panic.
///
/// # Safety
/// Called by the game with a valid `params` pointer for the negotiated `version`, on its main thread.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn scs_input_init(version: u32, params: *const commands::InputInitParamsV100) -> i32 {
    // SAFETY: as the game calls this (the contract above).
    hooks::contained("scs_input_init", SCS_RESULT_UNSUPPORTED, || unsafe { commands::init(version, params) })
}

/// Called by the game when it deactivates the input API: nothing to let go (the device is the game's to drop).
#[unsafe(no_mangle)]
pub extern "system" fn scs_input_shutdown() {}

/// Called by the game when it deactivates the telemetry API (also on `sdk unload`).
///
/// # Safety
/// Called by the game on its main thread, after a successful `scs_telemetry_init`.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn scs_telemetry_shutdown() {
    // SAFETY: as the game calls this (the contract above), so `shutdown` is called.
    hooks::contained("scs_telemetry_shutdown", (), || unsafe { shutdown() });
}

/// # Safety
/// As [`scs_telemetry_shutdown`].
unsafe fn shutdown() {
    crate::character::shutdown();
    crate::keybinds::shutdown();
    // SAFETY: on the game's main thread, after a successful init; a detour still running on the render
    // thread is given time to return below, before the plugin can be unloaded.
    unsafe {
        hooks::remove_all();
        d3d::on_unload();
    }
    log!("hooks removed");
    // Rays being tested didn't close the game: their guard says so (ray.rs).
    crate::ray::shutdown();
    crate::headlights::shutdown();
    crate::cab_windows::shutdown();
    if let Some(bridge) = bridge::get() {
        // Tell the app the game is gone.
        bridge.plugin.pid.store(0, std::sync::atomic::Ordering::Release);
        bridge.plugin.screen_frame.store(0, std::sync::atomic::Ordering::Release);
        bridge.plugin.cab_frame.store(0, std::sync::atomic::Ordering::Release);
        bridge.plugin.computer.store(0, std::sync::atomic::Ordering::Release);
        bridge.plugin.on_foot.store(0, std::sync::atomic::Ordering::Release);
        bridge.plugin.truck_supported.store(0, std::sync::atomic::Ordering::Release);
        bridge.plugin.screen_layout.store(0, std::sync::atomic::Ordering::Release);
        bridge.plugin.pointer.active.store(0, std::sync::atomic::Ordering::Release);
    }
    // Give any render-thread call that is still inside a detour time to return before the DLL can be unloaded.
    std::thread::sleep(std::time::Duration::from_millis(100));
    // The log's thread runs the plugin's code: stopped before the plugin can be unloaded.
    log::shutdown();
    log!("shutdown");
}

/// If the player enabled "Launch with the game" in MaxDevMod (`Documents\WestPlay\auto_launch.txt`), starts
/// `westplay.exe --from-game` in the background when it is not already running. Never blocks `scs_telemetry_init`.
fn maybe_launch_app() {
    use std::sync::atomic::{AtomicBool, Ordering};
    static ATTEMPTED: AtomicBool = AtomicBool::new(false);
    if ATTEMPTED.swap(true, Ordering::AcqRel) {
        return;
    }
    let _ = std::thread::Builder::new().name("westplay-autolaunch".into()).spawn(|| {
        use windows::Win32::Foundation::CloseHandle;
        use windows::Win32::System::Threading::{OpenMutexW, SYNCHRONIZATION_SYNCHRONIZE};

        // Already running: `Local\WestPlay.Instance` is held by `westplay.exe` for its lifetime.
        // SAFETY: static wide string; if the mutex exists, we immediately close our handle and skip launching.
        if let Ok(handle) = unsafe {
            OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, windows::core::w!(r"Local\MaxDevMod.Instance"))
        } {
            unsafe {
                let _ = CloseHandle(handle);
            }
            return;
        }
        let marker = log::westplay_dir().join("auto_launch.txt");
        let Ok(raw) = std::fs::read_to_string(&marker) else {
            return;
        };
        let exe = std::path::PathBuf::from(raw.trim());
        if exe.as_os_str().is_empty() || !exe.is_file() {
            return;
        }
        match std::process::Command::new(&exe).arg("--from-game").spawn() {
            Ok(_) => log!("auto-launch: started MaxDevMod ({})", exe.display()),
            Err(e) => log!("auto-launch: failed to start {}: {e}", exe.display()),
        }
    });
}

/// A C string's text (empty for none).
///
/// # Safety
/// `ptr` is null or a nul-terminated string alive through the call.
unsafe fn cstr(ptr: *const std::ffi::c_char) -> String {
    if ptr.is_null() {
        return String::new();
    }
    // SAFETY: a nul-terminated string, alive through the call (the caller's contract).
    unsafe { CStr::from_ptr(ptr) }.to_string_lossy().into_owned()
}
