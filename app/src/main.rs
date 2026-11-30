//! WestPlay app: the companion window (Tauri) plus the in-cabin UI host on its own thread.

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

mod customize;
mod diagnostics;
mod maps;
mod people;
mod setup;
mod update;

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use setup::SetupStore;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, RunEvent, State, WebviewWindow};
use westplay_host::maps::SetUpGame;
use westplay_host::settings::{Settings, SettingsFile, SharedSettings};
use westplay_host::{
    AccountAction, AccountRequests, BrowserGone, Config, Content, OpenRequest, SCREEN_HEIGHT, SCREEN_WIDTH, Status,
};

struct Host {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

/// Requests from the companion window to open or close WestPlay on the truck's screen (the cabin page owns
/// that state, which it also changes itself: its sidebar's truck button, its WestPlay button, the interaction
/// key and W; the host reports it back in its status).
struct WestplayOpen(Arc<OpenRequest>);

/// The companion's sign-ins and sign-outs (YouTube, Spotify, Apple Music), for the host.
struct Accounts(Arc<AccountRequests>);

/// The player's settings: kept on disk, applied live by the host thread, changed from the companion window.
struct SettingsStore {
    file: SettingsFile,
    shared: Arc<SharedSettings>,
}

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

#[tauri::command]
fn set_westplay_open(open: bool, request: State<WestplayOpen>) {
    request.0.request(open);
}

/// Opens Google's sign-in for YouTube in a window on the desktop (the status then says when it's done).
#[tauri::command]
fn youtube_sign_in(accounts: State<Accounts>) {
    accounts.0.youtube.request(AccountAction::SignIn);
}

/// Signs YouTube out.
#[tauri::command]
fn youtube_sign_out(accounts: State<Accounts>) {
    accounts.0.youtube.request(AccountAction::SignOut);
}

/// Runs YouTube (hidden), so the status says whether it's signed in.
#[tauri::command]
fn youtube_check(accounts: State<Accounts>) {
    accounts.0.youtube.request(AccountAction::Check);
}

/// Opens Spotify's sign-in in a window on the desktop (the status then says when it's done).
#[tauri::command]
fn spotify_sign_in(accounts: State<Accounts>) {
    accounts.0.spotify.request(AccountAction::SignIn);
}

/// Signs Spotify out.
#[tauri::command]
fn spotify_sign_out(accounts: State<Accounts>) {
    accounts.0.spotify.request(AccountAction::SignOut);
}

/// Runs Spotify's web player (hidden), so the status says whether it's signed in.
#[tauri::command]
fn spotify_check(accounts: State<Accounts>) {
    accounts.0.spotify.request(AccountAction::Check);
}

/// Opens TikTok's sign-in (the phone's TikTok app) in a window on the desktop (the status then says when it's done).
#[tauri::command]
fn tiktok_sign_in(accounts: State<Accounts>) {
    accounts.0.tiktok.request(AccountAction::SignIn);
}

/// Signs TikTok out.
#[tauri::command]
fn tiktok_sign_out(accounts: State<Accounts>) {
    accounts.0.tiktok.request(AccountAction::SignOut);
}

/// Runs TikTok (hidden), so the status says whether it's signed in.
#[tauri::command]
fn tiktok_check(accounts: State<Accounts>) {
    accounts.0.tiktok.request(AccountAction::Check);
}

/// Opens Apple's sign-in for Apple Music in a window on the desktop (the status then says when it's done).
#[tauri::command]
fn apple_music_sign_in(accounts: State<Accounts>) {
    accounts.0.apple_music.request(AccountAction::SignIn);
}

/// Signs Apple Music out.
#[tauri::command]
fn apple_music_sign_out(accounts: State<Accounts>) {
    accounts.0.apple_music.request(AccountAction::SignOut);
}

/// Runs Apple Music's web player (hidden), so the status says whether it's signed in.
#[tauri::command]
fn apple_music_check(accounts: State<Accounts>) {
    accounts.0.apple_music.request(AccountAction::Check);
}

/// The project's official GitHub repository page ("Meu Git").
const SUPPORT_PAGE: &str = "https://github.com/Mateuslima09/ETS-ATS-CarPlay";

/// Opens the support page (Support me) in the player's browser. The address is fixed here, so the companion
/// can't open any other.
#[tauri::command]
fn open_support_page() {
    westplay_host::browser::open(SUPPORT_PAGE);
}

/// Where this run's `app.log` is (the About page): Documents\WestPlay\logs, or WestPlay's own data folder where
/// Documents refused it; `None` if it couldn't be made.
#[tauri::command]
fn app_log_place() -> Option<String> {
    westplay_host::log::place().map(|path| path.display().to_string())
}

/// Generates a full diagnostic support report (.txt) with automated checks and log excerpts,
/// saves it in Documents\WestPlay\logs, and opens Explorer selecting the file.
#[tauri::command]
fn generate_diagnostic_report(live_summary: String) -> Result<diagnostics::DiagnosticReportResult, String> {
    diagnostics::generate(&live_summary)
}

/// A keyboard key's name for the player's keyboard, by its virtual-key code (the keybinds' labels); `None`
/// for a mouse button or a key without one.
#[tauri::command]
fn key_name(key: u32) -> Option<String> {
    westplay_host::settings::KeyCode::name(key)
}

#[tauri::command]
fn get_settings(store: State<SettingsStore>) -> Settings {
    store.shared.get()
}

/// Saves new settings and applies them. Values are corrected on the way in (see `westplay_host::settings`);
/// the settings as saved are returned and announced to every window (`settings-changed`).
#[tauri::command]
fn update_settings(settings: Settings, store: State<SettingsStore>, app: AppHandle) -> Result<Settings, String> {
    store.file.save(&settings).map_err(|e| format!("Couldn't save the settings: {e}"))?;
    store.shared.set(settings.clone());
    westplay_setup::game_mod::set_split(settings.screen.split);
    westplay_setup::game_mod::set_resolution(settings.screen.resolution);
    westplay_setup::low_suspension::set_level(settings.suspension_low_front.level());
    westplay_setup::low_suspension::set_damping(settings.suspension_damping.level());
    westplay_setup::headlights::set_config(settings.headlights.beam);
    sync_auto_launch(settings.launch_with_game);
    if settings.character.enabled {
        developer_mode();
    }
    let _ = app.emit("settings-changed", &settings);
    Ok(settings)
}

/// Syncs `Documents\WestPlay\auto_launch.txt` with the player's `launch_with_game` setting so `westplay.dll` knows
/// whether to launch `westplay.exe` automatically when ETS2 or ATS starts.
fn sync_auto_launch(enabled: bool) {
    let Some(docs) = westplay_setup::places::documents() else {
        return;
    };
    let dir = docs.join("WestPlay");
    let marker = dir.join("auto_launch.txt");
    if enabled {
        if let Ok(exe) = std::env::current_exe() {
            let _ = std::fs::create_dir_all(&dir);
            if let Err(e) = std::fs::write(&marker, exe.to_string_lossy().as_bytes()) {
                westplay_host::log!("auto-launch: failed to write {}: {e}", marker.display());
            }
        }
    } else if let Err(e) = std::fs::remove_file(&marker)
        && e.kind() != std::io::ErrorKind::NotFound
    {
        westplay_host::log!("auto-launch: failed to remove {}: {e}", marker.display());
    }
}

/// The game's developer mode on (the Modo Personagem's camera needs it), the games closed: logged when set.
fn developer_mode() {
    for file in westplay_setup::developer::turn_on() {
        westplay_host::log!("character: g_developer set on in {}", file.display());
    }
}

/// How often the Modo Personagem's settings are looked at: a change the player made in the game (its mouse speed,
/// `-` and `=` while walking) kept, and the game's developer mode set once the game is closed.
const CHARACTER_EVERY: Duration = Duration::from_secs(2);

/// Watches the game process when `launch_with_game` is enabled: once ETS2 or ATS has been seen running
/// (or this instance was started by the game via `--from-game`), closing the game cleanly exits MaxDevMod too.
fn watch_game_exit(shared: Arc<SharedSettings>, from_game: bool, app: AppHandle) {
    let _ = std::thread::Builder::new()
        .name("westplay-game-exit".into())
        .spawn(move || {
            let mut saw_game = from_game;
            let mut gone_streak = 0u32;
            loop {
                std::thread::sleep(Duration::from_secs(2));
                if !shared.get().launch_with_game {
                    gone_streak = 0;
                    continue;
                }
                if westplay_setup::game::running() {
                    saw_game = true;
                    gone_streak = 0;
                } else if saw_game {
                    gone_streak += 1;
                    // Confirm for ~4 s so a brief transition doesn't exit prematurely.
                    if gone_streak >= 2 {
                        westplay_host::log!("auto-launch: game closed with launch_with_game enabled; exiting MaxDevMod");
                        app.exit(0);
                        break;
                    }
                }
            }
        });
}

/// Keeps what the host changed in the settings (the mouse speed set in the game) in the settings file, telling
/// the windows; and, with the Modo Personagem on, the game's developer mode on whenever the games are closed.
fn keep_character_settings(file: SettingsFile, shared: Arc<SharedSettings>, app: AppHandle) {
    std::thread::spawn(move || {
        let mut saved = shared.get();
        let mut seen = shared.generation();
        let mut looked = 0u32;
        loop {
            std::thread::sleep(CHARACTER_EVERY);
            if shared.generation() != seen {
                seen = shared.generation();
                let now = shared.get();
                if now != saved {
                    if file.save(&now).is_ok() {
                        let _ = app.emit("settings-changed", &now);
                    }
                    saved = now;
                }
            }
            looked = looked.wrapping_add(1);
            if looked % 5 == 0 && saved.character.enabled {
                developer_mode();
            }
        }
    });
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
    let open_request = Arc::new(OpenRequest::default());
    let accounts = Arc::new(AccountRequests::default());
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(update::Updates::default())
        .manage(StartedFromGame(from_game))
        .manage(WestplayOpen(open_request.clone()))
        .manage(Accounts(accounts.clone()))
        .register_asynchronous_uri_scheme_protocol(maps::SCHEME, maps::serve)
        .register_asynchronous_uri_scheme_protocol(maps::CUSTOMIZE_SCHEME, maps::serve_customize)
        .invoke_handler(tauri::generate_handler![
            companion_ready,
            set_westplay_open,
            youtube_sign_in,
            youtube_sign_out,
            youtube_check,
            spotify_sign_in,
            spotify_sign_out,
            spotify_check,
            apple_music_sign_in,
            apple_music_sign_out,
            apple_music_check,
            tiktok_sign_in,
            tiktok_sign_out,
            tiktok_check,
            open_support_page,
            app_log_place,
            generate_diagnostic_report,
            customize::customize_list,
            customize::add_wallpapers,
            customize::add_icon_set,
            customize::remove_wallpaper,
            customize::remove_icon_set,
            update::update_offer,
            update::look_for_update,
            update::install_update,
            get_settings,
            update_settings,
            key_name,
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
            let config_dir = app.path().app_config_dir()?;
            let file = SettingsFile::in_dir(&config_dir);
            let loaded = file.load();
            // The split screen and resolution tier WestPlay's mod is made with (from the next look at it).
            westplay_setup::game_mod::set_split(loaded.screen.split);
            westplay_setup::game_mod::set_resolution(loaded.screen.resolution);
            westplay_setup::low_suspension::set_level(loaded.suspension_low_front.level());
            westplay_setup::low_suspension::set_damping(loaded.suspension_damping.level());
            westplay_setup::headlights::set_config(loaded.headlights.beam);
            sync_auto_launch(loaded.launch_with_game);
            let shared = Arc::new(SharedSettings::new(loaded));
            // The packed people where the mod is made from, before it's made (a fresh PC: none there yet).
            let people = people::install();
            if people > 0 {
                westplay_host::log!("character: {people} packed files of the people put in place");
            }
            let setup = SetupStore::load(&config_dir, app.handle());
            setup::watch_installed_mods(&setup);
            setup::follow_the_game_played(&setup);
            let customize = customize::Customize {
                dir: app.path().app_local_data_dir()?.join(westplay_host::customize::FOLDER),
                changed: Arc::default(),
            };
            let host = start_host(
                app.handle(),
                open_request.clone(),
                accounts.clone(),
                shared.clone(),
                setup.game(),
                Looks { config_dir: config_dir.clone(), customize_changed: customize.changed.clone() },
            )?;
            app.manage(customize);
            keep_character_settings(SettingsFile::in_dir(&config_dir), shared.clone(), app.handle().clone());
            watch_game_exit(shared.clone(), from_game, app.handle().clone());
            app.manage(SettingsStore { file, shared });
            app.manage(setup);
            app.manage(std::sync::Mutex::new(host));
            update::watch(app.handle());
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("failed to build the WestPlay app");

    app.run(|app, event| {
        if let RunEvent::Exit = event {
            stop_host(app);
        }
    });
}

/// Stops the host, so its WebView2 shuts down cleanly with the app (it quitting, or an update's installer
/// about to replace it). Once: a stopped host has nothing left to stop.
fn stop_host(app: &AppHandle) {
    if let Some(host) = app.try_state::<std::sync::Mutex<Host>>() {
        let mut host = host.lock().unwrap_or_else(|e| e.into_inner());
        host.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = host.thread.take() {
            let _ = thread.join();
        }
    }
}

/// What the host needs for the screen's look: where the settings are kept (the cab changes its wallpaper
/// itself), and the count of changes to the player's wallpapers and icon sets.
struct Looks {
    config_dir: PathBuf,
    customize_changed: Arc<std::sync::atomic::AtomicU64>,
}

/// How a run of the host ended.
enum Ended {
    Stopped,
    BrowserGone,
    /// To draw the cab on another GPU (westplay_host::graphics).
    GpuChanged,
    Failed(String),
}

/// The host is started again after its browser fails at most this often within the window, after a pause.
const MAX_RESTARTS: usize = 5;
const RESTART_WINDOW: Duration = Duration::from_secs(60);
const RESTART_DELAY: Duration = Duration::from_secs(1);
/// How long WebView2's browsers are waited for to go before the host starts on another GPU.
const BROWSERS_GOING: Duration = Duration::from_secs(10);

fn start_host(
    app: &AppHandle,
    open_request: Arc<OpenRequest>,
    accounts: Arc<AccountRequests>,
    settings: Arc<SharedSettings>,
    game: Arc<SetUpGame>,
    looks: Looks,
) -> Result<Host, Box<dyn std::error::Error>> {
    let content = cabin_content(app);
    let data_dir = app.path().app_local_data_dir()?;
    let stop = Arc::new(AtomicBool::new(false));

    let events = app.clone();
    let thread_stop = stop.clone();
    // The host runs on a thread of its own, started again (on a new thread) if WebView2's browser process
    // exits under it (westplay_host::BrowserGone): the cabin page comes back rather than staying blank. Not
    // endlessly: a browser failing again and again is reported instead.
    let thread = std::thread::Builder::new().name("westplay-host-supervisor".into()).spawn(move || {
        let mut restarts: Vec<Instant> = Vec::new();
        loop {
            let (content, data_dir) = (content.clone(), data_dir.clone());
            let (open_request, settings, stop) = (open_request.clone(), settings.clone(), thread_stop.clone());
            let (accounts, game) = (accounts.clone(), game.clone());
            let status_events = events.clone();
            let (settings_events, settings_dir) = (events.clone(), looks.config_dir.clone());
            let customize_changed = looks.customize_changed.clone();
            let run = std::thread::Builder::new().name("westplay-host".into()).spawn(move || {
                let config = Config {
                    width: SCREEN_WIDTH,
                    height: SCREEN_HEIGHT,
                    content,
                    data_dir,
                    open_request,
                    accounts,
                    settings,
                    game,
                    on_status: Box::new(move |status| {
                        let _ = status_events.emit("host-status", status);
                    }),
                    // The cab's own Settings changed one (its wallpaper): kept, and the companion told.
                    on_settings: Box::new(move |settings| {
                        westplay_setup::game_mod::set_resolution(settings.screen.resolution);
                        westplay_setup::low_suspension::set_level(settings.suspension_low_front.level());
                        westplay_setup::low_suspension::set_damping(settings.suspension_damping.level());
                        westplay_setup::headlights::set_config(settings.headlights.beam);
                        if let Err(error) = SettingsFile::in_dir(&settings_dir).save(settings) {
                            westplay_host::log!("[settings] couldn't save the cab's change: {error}");
                        }
                        let _ = settings_events.emit("settings-changed", settings);
                    }),
                    customize_changed,
                };
                match westplay_host::run(config, stop) {
                    Ok(()) => Ended::Stopped,
                    Err(e) if e.is::<BrowserGone>() => Ended::BrowserGone,
                    Err(e) if e.is::<westplay_host::graphics::GpuChanged>() => Ended::GpuChanged,
                    Err(e) => Ended::Failed(e.to_string()),
                }
            });
            let ended = match run.map(|thread| thread.join()) {
                Ok(Ok(ended)) => ended,
                Ok(Err(_)) => Ended::Failed("it crashed".into()),
                Err(e) => Ended::Failed(e.to_string()),
            };
            let error = match ended {
                Ended::Stopped => return,
                Ended::BrowserGone | Ended::GpuChanged if thread_stop.load(Ordering::Relaxed) => return,
                // Started again on the other GPU once the browsers have gone (one still running would refuse
                // the new arguments). Not counted as a failure.
                Ended::GpuChanged => {
                    westplay_host::wait_for_browsers(BROWSERS_GOING);
                    continue;
                }
                Ended::BrowserGone => {
                    let now = Instant::now();
                    restarts.retain(|&at| now.duration_since(at) < RESTART_WINDOW);
                    restarts.push(now);
                    if restarts.len() <= MAX_RESTARTS {
                        std::thread::sleep(RESTART_DELAY);
                        continue;
                    }
                    BrowserGone.to_string()
                }
                Ended::Failed(error) => error,
            };
            let status = Status { error: Some(format!("WestPlay engine stopped: {error}")), ..Default::default() };
            let _ = events.emit("host-status", &status);
            return;
        }
    })?;
    Ok(Host { stop, thread: Some(thread) })
}

/// The cabin page: from the Vite dev server while developing, from the bundled UI otherwise.
fn cabin_content(app: &AppHandle) -> Content {
    if cfg!(debug_assertions)
        && let Some(dev_url) = &app.config().build.dev_url
    {
        return Content::Url(format!("{}cabin.html", dev_url.as_str()));
    }
    let bundled =
        app.path().resource_dir().map(|dir| dir.join("ui")).ok().filter(|dir| dir.join("cabin.html").exists());
    // Unbundled release builds (`cargo build --release`) use the UI build next to the sources.
    let root = bundled.unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../ui/dist"));
    Content::Folder { root, page: "cabin.html".into() }
}
