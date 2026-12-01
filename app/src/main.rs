//! WestPlay app: the companion window (Tauri) around the MaxDevMod motor (`maxdev_motor`: the in-cabin UI host on
//! its own thread, settings, setup, maps). The motor moved to `crates/motor` (docs/launcher/MIGRACAO.md, Etapa 2),
//! so the MaxDevMod Launcher runs the very same code; this app keeps only its window, its tray icon and its updater.

// No console window in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

// Release builds must never ship with Tauri's `dev` cfg (which tries to load http://localhost:5173 instead of
// the embedded `ui/dist`). Always build release binaries through the Tauri CLI (`--no-bundle` or `build:release`).
#[cfg(all(not(debug_assertions), dev))]
compile_error!(
    "westplay-app release build cannot use Tauri dev mode (localhost:5173). \
     Use `npx @tauri-apps/cli build --no-bundle --config app/tauri.release.conf.json` \
     or `npm run build:release`."
);

mod update;

use std::path::PathBuf;
use std::time::Duration;

use maxdev_motor::{Lugares, comandos, customize, maps, setup};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, RunEvent, State, WebviewWindow};
use westplay_setup::plugin;

/// The companion window starts hidden and shows once its page has drawn its first screen
/// (`companion_ready`), so it never shows blank while the page loads; after this long it shows anyway.
const SHOW_ANYWAY: Duration = Duration::from_secs(8);

/// Whether this run was auto-started by the game plugin (`--from-game`), so the companion window opens minimized in
/// the taskbar instead of stealing focus from ETS2/ATS.
struct StartedFromGame(bool);

/// Brings the main companion window to the front (unminimizing and showing it if hidden in the tray).
fn show_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

/// Installs the Windows system tray icon ("MaxDevMod") with left-click to open and right-click Abrir/Sair menu.
fn install_tray(app: &tauri::App) {
    let Ok(open_item) = MenuItem::with_id(app, "open", "Abrir MaxDevMod", true, None::<&str>) else {
        return;
    };
    let Ok(quit_item) = MenuItem::with_id(app, "quit", "Sair", true, None::<&str>) else {
        return;
    };
    let Ok(menu) = Menu::with_items(app, &[&open_item, &quit_item]) else {
        return;
    };
    let mut builder = TrayIconBuilder::with_id("maxdevmod-tray")
        .tooltip("MaxDevMod")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "open" => show_main_window(app),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main_window(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon().cloned() {
        builder = builder.icon(icon);
    }
    if let Err(e) = builder.build(app) {
        westplay_host::log!("tray: failed to create system tray icon: {e}");
    }
}

/// The companion's page has drawn its first screen: the window shows (unless auto-started from the game, in which
/// case it stays quietly in the Windows system tray without stealing focus from ETS2/ATS).
#[tauri::command]
fn companion_ready(window: WebviewWindow, from_game: State<StartedFromGame>) {
    if !from_game.0 && !window.is_visible().unwrap_or(false) {
        westplay_host::startup::mark("app: window shown");
        let _ = window.show();
        let _ = window.set_focus();
    }
}

/// WestPlay's plugin: shipped beside the app (its resources, or the app's own folder in an unbundled release
/// build). While developing, the motor takes the release build of it itself.
fn plugin_file(app: &tauri::App) -> Option<PathBuf> {
    let resources = app.path().resource_dir().ok().map(|dir| dir.join(plugin::FILE_NAME));
    let beside = std::env::current_exe().ok().and_then(|exe| Some(exe.parent()?.join(plugin::FILE_NAME)));
    resources.into_iter().chain(beside).find(|path| path.is_file())
}

/// Where the motor keeps and finds things: this app's own Tauri folders, as before the motor moved out.
fn places(app: &tauri::App) -> Result<Lugares, tauri::Error> {
    Ok(Lugares {
        config: app.path().app_config_dir()?,
        dados: app.path().app_local_data_dir()?,
        plugin: plugin_file(app),
        ui: app.path().resource_dir().ok().map(|dir| dir.join("ui")),
        programa: std::env::current_exe().ok().and_then(|exe| Some(exe.parent()?.to_path_buf())),
    })
}

fn main() {
    // Started as administrator only to copy the plugin into the game (setup asked for it): that, and done.
    let args: Vec<String> = std::env::args().collect();
    if let Some(code) = westplay_setup::plugin::run_as_administrator_copy(&args) {
        std::process::exit(code);
    }
    let from_game = args.iter().any(|a| a == "--from-game");
    // One WestPlay at a time: a second only says so (held until the app ends). Before the log starts: a second
    // making the log anew would empty the running one's.
    let Some(_instance) = westplay_host::Instance::claim() else {
        if !from_game {
            westplay_host::tell_already_running();
        }
        return;
    };
    westplay_host::log::init();
    westplay_host::startup::mark("app: started");
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(update::Updates::default())
        .manage(StartedFromGame(from_game))
        .register_asynchronous_uri_scheme_protocol(maps::SCHEME, maps::serve)
        .register_asynchronous_uri_scheme_protocol(maps::CUSTOMIZE_SCHEME, maps::serve_customize)
        .invoke_handler(tauri::generate_handler![
            companion_ready,
            comandos::set_westplay_open,
            comandos::youtube_sign_in,
            comandos::youtube_sign_out,
            comandos::youtube_check,
            comandos::spotify_sign_in,
            comandos::spotify_sign_out,
            comandos::spotify_check,
            comandos::apple_music_sign_in,
            comandos::apple_music_sign_out,
            comandos::apple_music_check,
            comandos::tiktok_sign_in,
            comandos::tiktok_sign_out,
            comandos::tiktok_check,
            comandos::open_support_page,
            comandos::app_log_place,
            comandos::generate_diagnostic_report,
            customize::customize_list,
            customize::add_wallpapers,
            customize::add_icon_set,
            customize::remove_wallpaper,
            customize::remove_icon_set,
            update::update_offer,
            update::look_for_update,
            update::install_update,
            comandos::get_settings,
            comandos::update_settings,
            comandos::key_name,
            setup::setup_state,
            setup::game_running,
            setup::prepare_maps_again,
            setup::choose_game_folder,
            setup::check_game,
            setup::install_into_game,
            setup::finish_setup,
            setup::uninstall_from_game,
            setup::remove_data,
            setup::leave_pc
        ])
        .setup(move |app| {
            westplay_host::startup::mark("app: window set up");
            install_tray(app);
            // A page that never says it's ready (it failed to load) still shows, rather than nothing at all
            // (except when auto-started from the game, where it stays in the system tray).
            if !from_game
                && let Some(window) = app.get_webview_window("main")
            {
                std::thread::spawn(move || {
                    std::thread::sleep(SHOW_ANYWAY);
                    if !window.is_visible().unwrap_or(true) {
                        westplay_host::startup::mark("app: window shown without its page ready");
                        let _ = window.show();
                    }
                });
            }
            // The game closed with "launch with the game" on: this app goes too, as it always did.
            maxdev_motor::iniciar(app.handle(), places(app)?, from_game, Box::new(|app| {
                westplay_host::log!("auto-launch: exiting MaxDevMod");
                app.exit(0);
            }))?;
            update::watch(app.handle());
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("failed to build the WestPlay app");

    app.run(|app, event| {
        if let RunEvent::Exit = event {
            maxdev_motor::stop_host(app);
        }
    });
}
