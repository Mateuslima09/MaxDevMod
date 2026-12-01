//! O motor do MaxDevMod: tudo o que faz a tela do caminhão funcionar, sem janela própria. Ele desenha a cabine e o
//! celular (`westplay_host`, numa linha separada, religado se o navegador cair), guarda e aplica as configurações,
//! instala no jogo (`setup`), serve os mapas (`maps`), põe as pessoas do Modo Personagem no lugar (`people`), cuida
//! dos papéis de parede (`customize`) e gera o relatório de diagnóstico (`diagnostics`).
//!
//! Veio de dentro do app antigo (`app/src/main.rs`) sem mudar o que faz (docs/launcher/MIGRACAO.md, Etapa 2): o app e
//! o MaxDevMod Launcher usam esta mesma peça. Quem usa diz onde ficam as coisas ([`Lugares`]) e chama [`iniciar`]
//! dentro do `setup` do Tauri; os comandos daqui entram no `generate_handler!` dele.

pub mod comandos;
pub mod customize;
pub mod diagnostics;
pub mod maps;
pub mod people;
pub mod setup;

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use setup::SetupStore;
use tauri::{AppHandle, Emitter, Manager};
use westplay_host::maps::SetUpGame;
use westplay_host::settings::{Settings, SettingsFile, SharedSettings};
use westplay_host::{
    AccountRequests, BrowserGone, Config, Content, OpenRequest, SCREEN_HEIGHT, SCREEN_WIDTH, Status,
};

/// Onde o motor guarda e acha as coisas. O app antigo passa as pastas do Tauri dele (`app.westplay`); o Launcher, as
/// mesmas pastas escritas por extenso (o identificador dele é outro), para os dois usarem os mesmos dados.
#[derive(Clone, Debug)]
pub struct Lugares {
    /// Configurações (`settings.json`, `setup.json`): `%APPDATA%\app.westplay`.
    pub config: PathBuf,
    /// Dados (mapas, contas, carteira, papéis de parede): `%LOCALAPPDATA%\app.westplay`.
    pub dados: PathBuf,
    /// O plugin a instalar no jogo (`westplay.dll`), se esta instalação tem um.
    pub plugin: Option<PathBuf>,
    /// A pasta com as páginas da cabine (`cabin.html`), se houver uma pronta.
    pub ui: Option<PathBuf>,
    /// A pasta do programa instalado (com o `uninstall.exe`), se houver.
    pub programa: Option<PathBuf>,
}

static LUGARES: OnceLock<Lugares> = OnceLock::new();

/// Os lugares dados a [`iniciar`]. Antes disso, nenhum código do motor roda.
pub fn lugares() -> &'static Lugares {
    LUGARES.get().expect("o motor usa os lugares só depois de iniciado")
}

/// O que fazer quando o jogo fecha com "Abrir junto com o jogo" ligado: o app antigo sai; o Launcher só sai se a
/// janela dele estiver escondida.
pub type AoFecharOJogo = Box<dyn Fn(&AppHandle) + Send + 'static>;

/// Liga o motor: lê as configurações, põe as pessoas no lugar, segue o jogo, começa a desenhar a cabine e guarda
/// no Tauri o que os comandos usam. Chamado uma vez (no `setup` ou depois, pelo botão "Ligar agora" do Launcher), por
/// quem já tem a trava de uma cópia só (`westplay_host::Instance`) e já iniciou o log.
pub fn iniciar(
    app: &AppHandle,
    lugares: Lugares,
    from_game: bool,
    ao_fechar_o_jogo: AoFecharOJogo,
) -> Result<(), Box<dyn std::error::Error>> {
    let lugares = LUGARES.get_or_init(|| lugares);
    let open_request = Arc::new(OpenRequest::default());
    let accounts = Arc::new(AccountRequests::default());
    app.manage(WestplayOpen(open_request.clone()));
    app.manage(Accounts(accounts.clone()));
    let config_dir = lugares.config.clone();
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
    let setup = SetupStore::load(&config_dir);
    setup::watch_installed_mods(&setup);
    setup::follow_the_game_played(&setup);
    let customize =
        customize::Customize { dir: lugares.dados.join(westplay_host::customize::FOLDER), changed: Arc::default() };
    let host = start_host(
        app,
        open_request,
        accounts,
        shared.clone(),
        setup.game(),
        Looks { config_dir: config_dir.clone(), customize_changed: customize.changed.clone() },
    )?;
    app.manage(customize);
    keep_character_settings(SettingsFile::in_dir(&config_dir), shared.clone(), app.clone());
    watch_game_exit(shared.clone(), from_game, app.clone(), ao_fechar_o_jogo);
    app.manage(SettingsStore { file, shared });
    app.manage(setup);
    app.manage(std::sync::Mutex::new(host));
    Ok(())
}

/// Se o motor está ligado neste programa (ele pode não estar: outra cópia do MaxDevMod já tinha a trava).
pub fn ligado(app: &AppHandle) -> bool {
    app.try_state::<SettingsStore>().is_some()
}

pub struct Host {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

/// Requests from the companion window to open or close WestPlay on the truck's screen (the cabin page owns
/// that state, which it also changes itself: its sidebar's truck button, its WestPlay button, the interaction
/// key and W; the host reports it back in its status).
pub struct WestplayOpen(pub Arc<OpenRequest>);

/// The companion's sign-ins and sign-outs (YouTube, Spotify, Apple Music), for the host.
pub struct Accounts(pub Arc<AccountRequests>);

/// The player's settings: kept on disk, applied live by the host thread, changed from the companion window.
pub struct SettingsStore {
    pub file: SettingsFile,
    pub shared: Arc<SharedSettings>,
}


/// Guarda as configurações, aplica na hora (motor, mod do jogo, suspensão, faróis, abrir com o jogo, modo
/// desenvolvedor) e avisa todas as janelas (`settings-changed`), como `update_settings`.
pub fn aplicar(settings: Settings, store: &SettingsStore, app: &AppHandle) -> Result<Settings, String> {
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
pub fn sync_auto_launch(enabled: bool) {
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
fn watch_game_exit(shared: Arc<SharedSettings>, from_game: bool, app: AppHandle, ao_fechar_o_jogo: AoFecharOJogo) {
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
                        // The maps are built only with the game closed: a map to build now (a new Mapa Vivo, a
                        // map mod changed) is built first, for 15 minutes at most. The game opened again meanwhile
                        // stays with it.
                        let closed_at = std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .map_or(0, |d| d.as_secs());
                        let waited = std::time::Instant::now();
                        let mut told = false;
                        let mut back = false;
                        while !westplay_host::maps::settled_since(closed_at) && waited.elapsed() < Duration::from_secs(15 * 60) {
                            if westplay_setup::game::running() {
                                back = true;
                                break;
                            }
                            if !told {
                                westplay_host::log!("auto-launch: game closed; waiting for the maps before exiting");
                                told = true;
                            }
                            std::thread::sleep(Duration::from_secs(2));
                        }
                        if back {
                            westplay_host::log!("auto-launch: the game opened again; staying");
                            gone_streak = 0;
                            continue;
                        }
                        westplay_host::log!("auto-launch: game closed with launch_with_game enabled");
                        ao_fechar_o_jogo(&app);
                        saw_game = false;
                        gone_streak = 0;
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
            if looked.is_multiple_of(5) && saved.character.enabled {
                developer_mode();
            }
        }
    });
}


/// Stops the host, so its WebView2 shuts down cleanly with the app (it quitting, or an update's installer
/// about to replace it). Once: a stopped host has nothing left to stop.
pub fn stop_host(app: &AppHandle) {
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
    let data_dir = lugares().dados.clone();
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
            let status = Status { error: Some(format!("O motor do MaxDevMod parou: {error}")), ..Default::default() };
            let _ = events.emit("host-status", &status);
            return;
        }
    })?;
    Ok(Host { stop, thread: Some(thread) })
}

/// The cabin page: from the Vite dev server while developing, from the bundled UI otherwise.
fn cabin_content(app: &AppHandle) -> Content {
    let _ = app;
    if cfg!(debug_assertions)
        && let Some(dev_url) = &app.config().build.dev_url
        && app.config().identifier == "app.westplay"
    {
        return Content::Url(format!("{}cabin.html", dev_url.as_str()));
    }
    let bundled = lugares().ui.clone().filter(|dir| dir.join("cabin.html").exists());
    // Unbundled release builds (`cargo build --release`) use the UI build next to the sources.
    let root = bundled.unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../ui/dist"));
    Content::Folder { root, page: "cabin.html".into() }
}
