//! WestPlay host: renders the in-cabin UI in an offscreen WebView2 and feeds it to the game plugin.
//!
//! [`run`] owns one STA thread: it pumps window messages for WebView2, keeps the capture pipeline on the
//! game's GPU, forwards telemetry from the bridge to the page, and beats the host heartbeat.

#[macro_use]
pub mod log;
mod alerts;
mod apple_music;
pub mod browser;
mod camera;
mod capture;
mod cargo_icons;
mod cursor;
pub mod customize;
pub mod fitted;
mod fleet;
mod g29_leds;
mod gallery;
mod game_settings;
mod gpu;
pub mod graphics;
mod handover;
mod job_market;
pub mod kept_page;
mod lyrics;
pub mod maps;
mod performance;
mod planner;
mod play_log;
mod player;
mod pointer;
mod priority;
mod process;
mod protocol;
mod radio_px;
mod services;
mod system;
mod pumps;
mod remote;
pub mod route;
mod route_change;
pub mod settings;
mod signin;
pub mod speakers;
mod spotify;
pub mod startup;
mod tiktok;
mod truck_commands;
mod auto_lights;
mod auto_suspension;
mod brake_fade;
mod clock;
mod convoy;
mod mic;
mod mp;
mod mp_marks;
mod mp_notice;
mod voice;
mod web_find;
pub mod cab_layout;
mod cab_placing;
mod typing;
mod wallet;
mod needs;
mod weather;
mod webview;
mod wheel;
mod youtube;
mod youtube_music;

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::time::{Duration, Instant};

use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_MOUSE_EVENT_KIND_LEAVE, COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS_NONE,
};
use westplay_shared::{BridgeMapping, JobInfo, Keybind, Telemetry, TruckInfo};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};

use capture::{Capture, Published};
use gpu::SharedFrame;
pub use mp::{room_elsewhere, room_status, search_again};
pub use process::{BrowserGone, Instance, tell_already_running};
pub(crate) use process::pump_messages;
#[cfg(test)]
use process::GAME_TIMEOUT;
use process::{
    Liveness, NEARBY_POST_EVERY, TRUCKERSMP_CHECK_EVERY, TRUCKERSMP_MODULES, game_adapter, has_module, is_elevated,
    is_running, is_shown, same_luid, still_shown,
};
use protocol::*;
use services::*;
use player::{PartSpeakers, PlayerWatch};
use pointer::Pointer;
use route::{RouteUpdate, RouteWatch};
use settings::SharedSettings;
use weather::WeatherWatch;
use webview::{OffscreenWebView, Stage};

pub use webview::{Error, wait_for_browsers};
/// Size the cabin page is rendered at: the size of the frames the plugin copies into the screen textures.
pub use westplay_shared::{SCREEN_HEIGHT, SCREEN_WIDTH};

/// How often the page is sent the game's telemetry (ms): 20 times a second, and in reverse as often as the
/// screen shows frames (30: capture.rs MAX_FPS), for the reversing camera to follow the truck smoothly.
const TELEMETRY_MS: u64 = 50;
/// How long after its page is told a paper is shown (the page draws it first: no phone seen before it).
const PAPER_REVEAL: Duration = Duration::from_millis(150);

/// The phone's page made visible, the game not told yet: until its picture as it is now has gone out. Told at once, the
/// game drew the last one it had, the phone's home (owner 2026-12-30: the phone flashed up before the card machine).
#[derive(Clone, Copy)]
struct Unveiling {
    since: Instant,
    /// The page's pictures gone out before (`capture::phone_pages`).
    pages: u64,
}

impl Unveiling {
    /// The least it takes (the page's first picture may be on its way from before), and the most.
    const LEAST: Duration = Duration::from_millis(60);
    const MOST: Duration = Duration::from_millis(500);

    fn begin() -> Self {
        Self { since: Instant::now(), pages: capture::phone_pages() }
    }

    fn done(self, now: Instant, pages: u64) -> bool {
        let passed = now.saturating_duration_since(self.since);
        passed >= Self::MOST || passed >= Self::LEAST && pages != self.pages
    }
}
const TELEMETRY_REVERSING_MS: u64 = 33;

/// Built-in page used when no UI URL is given: shows that frames and telemetry arrive.
pub const TEST_PAGE: &str = include_str!("test_page.html");

#[derive(Clone)]
pub enum Content {
    Url(String),
    Html(String),
    /// A built UI folder, served at `https://westplay.cabin/` through a WebView2 virtual host.
    Folder {
        root: PathBuf,
        page: String,
    },
}

/// Host health, reported about once per second.
#[derive(Clone, Debug, Default, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub webview_version: String,
    /// The GPU frames are handed to the game on (the game's, once it runs).
    pub adapter: Option<String>,
    /// The GPU the cab is drawn on, and the game's (`None` until the game runs).
    pub cab_adapter: Option<String>,
    pub game_adapter: Option<String>,
    /// The PC's GPUs, for the player to choose the cab's (the high-performance ones first).
    pub adapters: Vec<graphics::Adapter>,
    pub frames_per_second: u64,
    pub dropped_total: u64,
    /// The phone page's address, with its key, and it as a QR code (an SVG image), for the companion to show
    /// (remote.rs); `None` when it isn't served.
    pub phone_url: Option<String>,
    pub phone_qr: Option<String>,
    /// The phone in the game's page on the player's phone, as `phone_url` and `phone_qr` the panel's.
    pub handset_url: Option<String>,
    pub handset_qr: Option<String>,
    /// The wheel page (the player's phone as a steering wheel, wheel.rs), over HTTPS, as `phone_url` and `phone_qr`.
    pub wheel_url: Option<String>,
    pub wheel_qr: Option<String>,
    /// The game WestPlay works with (`westplay_setup::game::current`: the one played, switched to as it starts),
    /// the one `game_connected` says of.
    pub game: westplay_setup::game::Kind,
    pub game_connected: bool,
    pub screen_drawing: bool,
    /// Whether the truck the player is in is one WestPlay shows in, as the plugin last saw (`None`: not known yet,
    /// or no game).
    pub truck_supported: Option<bool>,
    /// Whether the game runs as administrator: WestPlay can't read its route, guidance or weather then
    /// ([`is_elevated`]), and the player is told to start it normally.
    pub game_elevated: bool,
    /// Whether WestPlay is open on the truck's screen (otherwise the truck's original screen shows, with
    /// WestPlay's button to come back), as the cabin page last said; `None` until it has.
    pub westplay_open: Option<bool>,
    /// Whether YouTube is signed in, as its page last said (`None`: not known, YouTube not run yet), and
    /// whether Google's sign-in window is open. Nothing else of the account.
    pub youtube_signed_in: Option<bool>,
    pub youtube_signing_in: bool,
    /// The same of Spotify: signed in or not (`None`: not known, Spotify not run yet), its sign-in window open.
    pub spotify_signed_in: Option<bool>,
    pub spotify_signing_in: bool,
    /// The same of Apple Music: signed in or not (`None`: not known, Apple Music not run yet), Apple's sign-in
    /// window open.
    pub apple_music_signed_in: Option<bool>,
    pub apple_music_signing_in: bool,
    /// The same of TikTok (the phone's): signed in or not (`None`: not known, TikTok not run yet), its sign-in
    /// window open.
    pub tiktok_signed_in: Option<bool>,
    pub tiktok_signing_in: bool,
    /// The map of the profile played: ready, being built, waiting for the game to close...
    pub map: maps::MapStatus,
    /// The map the cab shows: its folder in WestPlay's maps, and when it was built (the companion's
    /// onboarding shows it too).
    pub map_folder: Option<String>,
    pub map_built: Option<u64>,
    /// Every profile's map: ready, being built, to build, failed...
    pub profile_maps: Vec<maps::ProfileMap>,
    /// The truck played's speakers, its own and the player's, for the Launcher's "Som da cabine" (`None`: no truck).
    pub cab: Option<cab_layout::CabStatus>,
    pub error: Option<String>,
}

/// The companion window's requests to sign YouTube, Spotify or Apple Music in or out (or to know whether it
/// is), from any thread, for the host to carry out as the cab's apps would.
#[derive(Debug, Default)]
pub struct AccountRequests {
    pub youtube: AccountRequest,
    pub spotify: AccountRequest,
    pub apple_music: AccountRequest,
    pub tiktok: AccountRequest,
}

/// One service's request, the latest not carried out yet.
#[derive(Debug, Default)]
pub struct AccountRequest(AtomicU8);

/// What the companion asks of a service's sign-in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccountAction {
    SignIn,
    SignOut,
    /// Run it (hidden), so whether it's signed in is known (the onboarding's sign-in steps, shown).
    Check,
}

impl AccountRequest {
    const NONE: u8 = 0;
    const SIGN_IN: u8 = 1;
    const SIGN_OUT: u8 = 2;
    const CHECK: u8 = 3;

    /// Asks for it (replacing a request not carried out yet).
    pub fn request(&self, action: AccountAction) {
        let value = match action {
            AccountAction::SignIn => Self::SIGN_IN,
            AccountAction::SignOut => Self::SIGN_OUT,
            AccountAction::Check => Self::CHECK,
        };
        self.0.store(value, Ordering::Release);
    }

    /// The latest request not carried out yet, if any.
    pub fn take(&self) -> Option<AccountAction> {
        match self.0.swap(Self::NONE, Ordering::AcqRel) {
            Self::SIGN_IN => Some(AccountAction::SignIn),
            Self::SIGN_OUT => Some(AccountAction::SignOut),
            Self::CHECK => Some(AccountAction::Check),
            _ => None,
        }
    }
}

/// A request to open or close WestPlay on the truck's screen (the companion window's switch), from any
/// thread, for the host to pass on to the cabin page, which owns that state (its sidebar's truck button and
/// its WestPlay button change it too).
#[derive(Debug, Default)]
pub struct OpenRequest(AtomicU8);

impl OpenRequest {
    const NONE: u8 = 0;
    const CLOSE: u8 = 1;
    const OPEN: u8 = 2;

    /// Asks for WestPlay to be opened or closed (replacing a request not passed on yet).
    pub fn request(&self, open: bool) {
        self.0.store(if open { Self::OPEN } else { Self::CLOSE }, Ordering::Release);
    }

    /// The latest request not passed on yet, if any.
    pub fn take(&self) -> Option<bool> {
        match self.0.swap(Self::NONE, Ordering::AcqRel) {
            Self::OPEN => Some(true),
            Self::CLOSE => Some(false),
            _ => None,
        }
    }
}

pub struct Config {
    pub width: u32,
    pub height: u32,
    pub content: Content,
    /// WebView2 user data (cache, cookies) lives here.
    pub data_dir: PathBuf,
    /// Requests to open or close WestPlay on the truck's screen, from any thread.
    pub open_request: Arc<OpenRequest>,
    /// Signing YouTube or Spotify in or out (or finding out whether it is), from the companion window.
    pub accounts: Arc<AccountRequests>,
    /// Called on the host thread about once per second, and right after WestPlay opens or closes.
    pub on_status: Box<dyn FnMut(&Status) + Send>,
    /// The player's settings; changes are applied as they happen.
    pub settings: Arc<SharedSettings>,
    /// Called when the cabin page changes a setting itself (its Settings' wallpaper), after it's applied: to
    /// keep it and tell the companion.
    pub on_settings: Box<dyn FnMut(&settings::Settings) + Send>,
    /// Bumped whenever the player's wallpapers or icon sets change (`customize`): the page is told again.
    pub customize_changed: Arc<std::sync::atomic::AtomicU64>,
    /// The game WestPlay is set up in (the companion's setup sets it): its map is built for the cab.
    pub game: Arc<maps::SetUpGame>,
}

/// The PRF's check at the weigh stations on or off, kept with the player's settings (the Launcher sees it too).
fn set_police_inspection(config: &mut Config, on: bool) {
    let mut settings = config.settings.get();
    if settings.police_inspection.0 != on {
        settings.police_inspection = settings::Shown(on);
        config.settings.set(settings.clone());
        (config.on_settings)(&settings);
    }
}

/// Runs until `stop` is set. Blocks the calling thread, which becomes the WebView2 UI thread.
pub fn run(mut config: Config, stop: Arc<AtomicBool>) -> Result<(), Error> {
    startup::mark("host: started");
    // SAFETY: COM on this thread, once, before anything on it uses COM (WebView2 needs a single-threaded
    // apartment).
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()? };
    let bridge = Arc::new(BridgeMapping::open()?);
    let host = &bridge.bridge().host;
    host.pid.store(std::process::id(), Ordering::Release);
    startup::mark("host: game bridge open");

    let stage = Stage::new(config.width, config.height)?;
    // The GPU the cab is drawn on (graphics.rs): the player's choice, the game's if it's running, or Windows'
    // high-performance one. Every WebView of this run draws on it.
    let mut adapters = graphics::adapters();
    let mut chosen_gpu = config.settings.get().graphics.gpu;
    let cab_gpu = graphics::choose(chosen_gpu.as_deref(), game_adapter(&bridge), None, &adapters);
    webview::draw_on(cab_gpu.map(graphics::browser_argument));
    if let Some(luid) = cab_gpu {
        log!("the cab is drawn on {}", graphics::name_of(luid, &adapters).unwrap_or_default());
    }
    let webview = OffscreenWebView::new(&stage, config.width, config.height, &config.data_dir.join("webview2"))?;
    stage.add(&webview, true)?;
    kept_page::recover(&webview, &config.data_dir);
    let mut page_kept: Option<Instant> = None;
    startup::mark("host: cabin browser (WebView2) ready");
    match &config.content {
        Content::Url(url) => webview.navigate(url)?,
        Content::Html(html) => webview.navigate_to_string(html)?,
        Content::Folder { root, page } => {
            webview.map_folder("westplay.cabin", root)?;
            webview.navigate(&format!("https://westplay.cabin/{page}"))?;
        }
    }
    startup::mark("host: cabin page requested");
    // What WestPlay costs while the game runs, in the log each minute (performance.rs).
    let mut meter = performance::Meter::new(match &config.content {
        Content::Url(url) => performance::host_of(url).unwrap_or_default(),
        Content::Html(_) => String::new(),
        Content::Folder { .. } => "westplay.cabin".to_string(),
    });
    // The player's maps, built from their game (maps.rs), for the cab's Maps app.
    let maps_dir = config.data_dir.join("maps");
    let _ = std::fs::create_dir_all(&maps_dir);
    webview.map_folder_to_any_page("westplay.maps", &maps_dir)?;
    // The player's own wallpapers and icon sets (customize.rs), listed off this thread: deciding whether an
    // image is dark or light decodes it, which mustn't hold the screen up.
    let customize_dir = config.data_dir.join(customize::FOLDER);
    let _ = std::fs::create_dir_all(&customize_dir);
    webview.map_folder_to_any_page("westplay.customize", &customize_dir)?;
    // The photos of the player's truck and trailers (gallery.rs), for the garage app.
    if let Some(photos) = fleet::photos_folder() {
        let _ = std::fs::create_dir_all(&photos);
        webview.map_folder_to_any_page(fleet::PHOTOS_HOST, &photos)?;
    }
    let (customize_list, customize_listed) = std::sync::mpsc::channel::<String>();
    let mut customize_posted: Option<u64> = None;
    let mut customize_message: Option<String> = None;
    let map_watch = maps::MapWatch::start(maps_dir.clone(), config.game.clone());
    // The player's phone as a second screen (remote.rs): told what the cab is, and its playback controls taken.
    let ui_root = match &config.content {
        Content::Folder { root, .. } => Some(root.clone()),
        _ => None,
    };
    let remote = std::rc::Rc::new(remote::Remote::start(ui_root.clone(), maps_dir.clone(), &config.data_dir, bridge.clone()));
    // The phone in the game (owner 2026-11-01), out at its keybind: its own page beside the cab's, on the cab's
    // browser, told what the cab is as the player's phones are, and captured into a frame of its own the plugin
    // draws over the game. Hidden (drawing nothing) while it's put away.
    let handset = match ui_root.as_deref().map(|root| open_handset(&webview, &stage, root, &maps_dir)) {
        Some(Ok(handset)) => Some(std::rc::Rc::new(handset)),
        Some(Err(e)) => {
            log!("[handset] couldn't open: {e}");
            None
        }
        None => None,
    };
    // The phone's picture: its page, and TikTok's under it where its TikTok app cuts it open (tiktok.rs).
    let phone_layers = handset.as_deref().and_then(|handset| {
        let layers = stage.layers(westplay_shared::PHONE_WIDTH, westplay_shared::PHONE_HEIGHT).ok()?;
        layers.add(handset, true).ok()?;
        Some(layers)
    });
    let mut phone_dims = (westplay_shared::PHONE_WIDTH, westplay_shared::PHONE_HEIGHT);
    host.phone_width.store(phone_dims.0, Ordering::Release);
    host.phone_height.store(phone_dims.1, Ordering::Release);
    let mut handset_shown = false;
    let mut handset_backpack = false;
    let mut last_on_foot = false;
    // The phone's Câmera aiming (gallery.rs; the plugin's photo_camera.rs): the phone put away for the player to
    // frame the game's view, since when; the plugin's photos' state as last seen; the photos made JPGs off this
    // thread, told to the phone as they're ready.
    let mut photo_aiming: Option<Instant> = None;
    let mut photo_seen = bridge.bridge().plugin.photo_state.load(Ordering::Acquire);
    let (photo_developed, photo_ready) = std::sync::mpsc::channel::<String>();
    host.photo_mode.store(0, Ordering::Release);
    // The phone's top showing for a notification while it's put away (owner 2026-11-11: as GTA RP's phones),
    // until then.
    let mut handset_peek: Option<Instant> = None;
    // TikTok in the phone, while its app (or the companion's Accounts) uses it, and what it last said.
    let mut tiktok: Option<tiktok::TikTok> = None;
    let mut tiktok_state: Option<tiktok::State> = None;
    let (mut tiktok_window_open, mut tiktok_confirming) = (false, false);
    // Whether the phone's own page was last told the mouse left it (it's over TikTok).
    let mut handset_left = false;
    // Whether TikTok's page has the keyboard, as the plugin was last told.
    let mut tiktok_typing = false;
    // Whether the in-game phone/iPad's own page (TextField) currently holds the physical keyboard selection.
    let mut handset_typing = false;
    // Whether the cab page was last told YouTube is active on the phone (`youtubeHandset`, for ignition independence).
    let mut youtube_on_handset_told: Option<bool> = None;
    // The cargo's paper the player asked for at the clerk (the plugin's `note_wanted`), shown in the phone's frame
    // to sign until it's collected or put down.
    let mut handset_paper: Option<u32> = None;
    // When a paper asked for with the phone away is shown (`PAPER_REVEAL` after the page was told).
    let mut paper_reveal: Option<Instant> = None;
    let mut paper_unveiling: Option<Unveiling> = None;
    let mut backpack_unveiling: Option<Unveiling> = None;
    // Same brief reveal delay for the standalone Backpack overlay so the phone home screen never flashes for a frame.
    let mut backpack_reveal: Option<Instant> = None;
    // The fuel filled by hand, to pay at the pump's attendant (the plugin's `fuel_bill`), shown on the phone's
    // Nupay until it's paid or put down.
    let mut handset_bill: Option<westplay_shared::FuelBill> = None;
    // The truck's commands the phones hold, for the plugin's input device.
    let mut truck_commands = truck_commands::TruckCommands::default();
    let mut auto_suspension = auto_suspension::AutoSuspension::default();
    let mut auto_lights = auto_lights::AutoLights::default();
    // Brake fade (brake_fade.rs): only modelled and logged for now (docs/fadiga-freio/PLANO.md, phase B).
    let mut brake_fade = brake_fade::BrakeFade::default();
    let mut brake_fade_logged: Option<Instant> = None;
    // How far the phone was told of the brake fading: 0 not, 1 weak, 2 gone.
    let mut brake_told = 0u8;
    let mut brakes_posted: Option<Instant> = None;
    let mut last_weather: Option<weather::Weather> = None;
    let initial_settings = config.settings.get();
    let mut dirt_intensity: u32 = u32::from(initial_settings.dirt_intensity.min(westplay_shared::dirt_rates::LEVEL_CUSTOM));
    let mut dirt_simulate_station: bool = initial_settings.dirt_simulate_station.0;
    // "Ver peças" on the phone: checking only, so not saved; off at every start.
    let mut dirt_show_pieces = false;
    let mut rain_drops_intensity: u32 = u32::from(initial_settings.rain_drops_intensity.min(3));
    let mut rain_drops_test: bool = false;
    let mut last_dirt_packed: u32 = u32::MAX;
    let mut last_gearbox_raw: u32 = 0;
    let mut last_rpm_limit: f32 = 2500.0;
    let mut g29_leds = g29_leds::G29Leds::new();
    // The driver's hunger, thirst and sleep (needs.rs), and the sleeps on the bed the plugin has counted.
    let mut needs = needs::Needs::open(&config.data_dir);
    let mut slept_seen = bridge.bridge().plugin.slept.load(Ordering::Acquire);
    let mut hotel_sleeping = bridge.bridge().plugin.computer.load(Ordering::Acquire) == 2;
    let mut relieved_seen = bridge.bridge().plugin.relieved.load(Ordering::Acquire);
    let mut washed_seen = bridge.bridge().plugin.washed.load(Ordering::Acquire);
    bridge.bridge().host.gear_hud.store(initial_settings.gear_hud.pack(), Ordering::Release);
    // The player's account, for the phone's Nupay (wallet.rs).
    let mut wallet_game = westplay_setup::game::current();
    let mut wallet = wallet::Wallet::open(&config.data_dir, wallet_game.sdk_id());
    {
        let remote = remote.clone();
        let handset = handset.clone();
        webview.set_mirror(move |json| {
            remote.broadcast(json);
            if let Some(handset) = &handset
                && remote::Remote::mirrored(json)
            {
                let _ = handset.post_json(json);
            }
        });
    }
    let mut map_shown: (Option<String>, Option<u64>) = (None, None);
    let mut map_pumps: Option<Vec<[f32; 2]>> = None;
    let mut map_wash_sites: Vec<[f32; 2]> = Vec::new();
    // The map's companies: at one, its scale isn't the PRF's weigh station (`HostBlock::dirt_config` bit 19).
    let mut map_companies: Vec<[f32; 2]> = Vec::new();
    let mut status = Status {
        webview_version: webview.version.clone(),
        cab_adapter: cab_gpu.and_then(|luid| graphics::name_of(luid, &adapters)),
        adapters: adapters.clone(),
        phone_url: remote.url.clone(),
        phone_qr: remote.qr.clone(),
        handset_url: remote.handset_url.clone(),
        handset_qr: remote.handset_qr.clone(),
        wheel_url: remote.wheel_url.clone(),
        wheel_qr: remote.wheel_qr.clone(),
        ..Default::default()
    };

    let mut pipeline: Option<Pipeline> = None;
    let mut generation_counter = 0u32;
    let mut last_check = Instant::now() - Duration::from_secs(10);
    let mut last_stats = Instant::now();
    let mut last_telemetry_post = Instant::now();
    // TruckersMP's players around the player (the plugin's, from TruckersMP's SDK), as last sent: the game
    // frame they're from, and when that was last sent.
    let mut nearby_sent: Option<u64> = None;
    let mut last_nearby_post = Instant::now();
    // Who is in the Convoy session, from the game's log (first step of the multiplayer: only its probe uses it).
    let mut convoy = convoy::Follower::ets2();
    // The multiplayer's network (its thread idles until the probe and a session want it).
    let net = mp::Net::start(true);
    // The multiplayer switched on in the Launcher's Multijogador screen (read each loop with the settings).
    let mut multiplayer_on;
    let mut multiplayer_was = false;
    // The private room chosen there, the session as last read, and when the network was last told what's wanted.
    let mut multiplayer_room: Option<mp::PrivateRoom>;
    let mut session = convoy::Roster::default();
    // The Convoy's clock as the game last told it (in-game minutes), and when.
    let mut convoy_clock: Option<(i64, Instant)> = None;
    let mut notices = mp_notice::Notices::default();
    let mut asked_again = mp::AGAIN.load(Ordering::Relaxed);
    let mut notice = None;
    let mut last_wanted = Instant::now();
    let mut last_telemetry: Option<Telemetry> = None;
    let mut computer_told = false;
    let mut last_truck: Option<TruckInfo> = None;
    let mut last_job: Option<JobInfo> = None;
    let mut last_layout: Option<u32> = None;
    // The game's menu gone while it's still paused (`camera::MenuGone`), and as last told to the page.
    let mut menu = camera::MenuGone::default();
    let mut menu_gone = false;
    // Whether the camera was outside the cab, as last said in the log.
    let mut was_outside = false;
    // The players' tone (the cab's Settings › Equalizer), passed on with the cab ([`settings::SoundSettings`]).
    let mut equalizer = config.settings.get().sound.playing();
    // Where media audio plays (`Cabin` = truck speakers + muffled outside, `Device` = phone/iPad clean stereo).
    let mut audio_output = config.settings.get().audio_output;
    // The music's spectrum wanted by the cab (its Equalizer open): asked of the players with the cab.
    let mut spectrum = false;
    // The page's height (`westplay_shared::page_height`): the frame's until a screen asks for another.
    let mut page_height = config.height;
    let mut pointer = Pointer::new(config.width, config.height);
    // The screen's cursor, drawn into the frames the game takes (cursor.rs), and whether the page was last told the
    // host draws it (`None`: not told since it loaded).
    let mut cursor = cursor::Cursor::new(Instant::now());
    let mut cursor_told: Option<bool> = None;
    // The phone in the game's, as the screen's.
    let mut handset_pointer = Pointer::new(westplay_shared::PHONE_WIDTH, westplay_shared::PHONE_HEIGHT);
    let mut handset_cursor = cursor::Cursor::new(Instant::now());
    // What the player's latest save says (their garages, a map WestPlay doesn't allow), kept to send again
    // when the page reloads.
    let player_watch = PlayerWatch::start();
    // The speakers of the parts of the truck the player is in, for the trucks whose speakers come with them.
    let mut part_speakers: Option<PartSpeakers> = None;
    // The player's own speakers for the truck played (`cab_layout`), as the sound plays them: worked out again when
    // the settings or the truck change (the settings' generation, the truck's id).
    let mut placed_speakers: Option<(u64, String, Option<Vec<speakers::Speaker>>)> = None;
    // Placing the speakers in the cab itself (`cab_placing`), the page's ask to start or stop it, the last session,
    // and when the Launcher was last told the cab's speakers (`Status::cab`).
    let mut placing: Option<cab_placing::Placing> = None;
    let mut placing_wanted: Option<bool> = None;
    let mut placing_session = 0u32;
    let mut cab_told = Instant::now() - Duration::from_secs(10);
    let mut player_messages: Vec<String> = Vec::new();
    // The game's GPS route, and the truck's progress along it, kept to send again when the page reloads.
    let route_watch = RouteWatch::start(bridge.clone(), map_watch.played.clone());
    // The host's number for the route shown (`route::RouteUpdate::Route`).
    let mut route_number: Option<u32> = None;
    let (mut route_message, mut route_paths_message, mut route_next_message): (
        Option<String>,
        Option<String>,
        Option<String>,
    ) = (None, None, None);
    // The game's weather, kept to send again when the page reloads.
    let weather_watch = WeatherWatch::start(bridge.clone());
    let mut weather_message: Option<String> = None;
    // Whether the game's window shows (as last told the page; sent again to a reloaded page).
    let mut game_shown = true;
    let mut game_hidden_since = None;
    // Whether the game runs (its process, the plugin's pid), as last told the page. As it closes (or crashes)
    // the web players close with it, so none plays on, unseen, with the game gone (2026-10-21).
    let mut game_running = false;
    // Whether the game runs as administrator (`is_elevated`), looked at once for each game (its pid).
    let (mut elevated_pid, mut game_elevated) = (0, false);
    // Whether the game runs under TruckersMP (its client's module loaded in it), as last told the page, and
    // when that was last looked for (every few seconds while the game runs and it isn't found).
    let mut truckersmp = false;
    let mut truckersmp_checked = Instant::now() - TRUCKERSMP_CHECK_EVERY;
    // The page's changes to the game's route, waiting for the plugin's answer.
    let mut route_changes = route_change::RouteChanges::default();
    // Live in-memory Job Market (Bolsa de Fretes), Nupay Bank, and Minha Empresa (Fleet) RPCs to the plugin.
    let mut job_market = job_market::JobMarket::default();
    let mut bank_rpc = wallet::BankRpc::default();
    let mut fleet = fleet::Fleet::default();
    let cargo_icons = cargo_icons::CargoIcons::start();
    // WestPlay's own routes to a place, planned for the page before Go (planner.rs), and the one picked
    // being handed to the game's GPS (handover.rs).
    let mut planner = planner::Planner::start();
    let mut following: Option<Following> = None;
    // The game's route as its map nodes (0 for points inside junctions), for the hand-over.
    let mut route_uids: Option<Vec<u64>> = None;
    // The game's waypoints with the route, the ones WestPlay put in to hold a route it handed over (kept once
    // it follows: they stay in the game's route), and the player's stops among them as last told to the page.
    let mut route_waypoints: Vec<u64> = Vec::new();
    let mut held_vias: Vec<u64> = Vec::new();
    let mut route_stops_message: Option<String> = None;
    // Whether the player's keyboard types into the page's field, as last told to the page.
    let mut typing_state: Option<westplay_shared::TypingState> = None;
    // YouTube's player, while the page uses it, and how it last played (sent again when the page reloads).
    let mut youtube: Option<youtube::YouTube> = None;
    // Whether the game's camera is outside the cab (YouTube's sound muffled then), and the player's camera
    // settings in the game (it turns with the steering).
    let mut camera = camera::Camera::default();
    let mut game_settings = game_settings::GameSettings::new();
    let mut youtube_message: Option<String> = None;
    // Whether YouTube's page is signed in (and the picture for it), as last told: sent again to a reloaded
    // page. Only in memory, never kept.
    let mut youtube_account_message: Option<String> = None;
    // Whether YouTube's video was playing at its last report: a video that stops to buffer is logged.
    let mut youtube_was_playing = false;
    // The picture not over YouTube's page last logged, and its video: logged as it changes, not every report.
    let mut youtube_picture: Option<(Option<String>, String)> = None;
    // Each player's playing, for the log (play_log.rs).
    let mut youtube_log = play_log::PlayLog::new("youtube");
    // A video loading too long: the log says why, as the page reads it.
    let mut youtube_stuck = play_log::Stuck::default();
    let mut spotify_log = play_log::PlayLog::new("spotify");
    let mut apple_music_log = play_log::PlayLog::new("apple music");
    let mut youtube_music_log = play_log::PlayLog::new("youtube music");
    // Spotify's web player, while the page uses it, and what it last said (sent again when the page reloads):
    // signed in or not, and what plays.
    let mut spotify: Option<spotify::Spotify> = None;
    let mut spotify_state: Option<spotify::State> = None;
    let mut spotify_signing_in = false;
    // Each service's sign-in confirming after its window closed signed in (youtube.rs, spotify.rs).
    let (mut youtube_window_open, mut youtube_confirming) = (false, false);
    let mut spotify_confirming = false;
    let mut spotify_playback: Option<String> = None;
    // Apple Music's web player, the same way.
    let mut apple_music: Option<apple_music::AppleMusic> = None;
    let mut apple_music_state: Option<apple_music::State> = None;
    let (mut apple_music_window_open, mut apple_music_confirming) = (false, false);
    let mut apple_music_playback: Option<String> = None;
    // YouTube Music's web player, the same way (on the cabin page's profile, sharing YouTube's sign-in).
    let mut youtube_music: Option<youtube_music::YouTubeMusic> = None;
    let mut suspension_option = SuspensionOption::default();
    let mut youtube_music_state: Option<youtube_music::State> = None;
    let (mut youtube_music_window_open, mut youtube_music_confirming) = (false, false);
    let mut youtube_music_playback: Option<String> = None;
    // The settings generation last applied (`None`: apply them once at startup).
    let mut applied_settings = None;
    // Each keybind's presses the page was told of (`PluginBlock::keybind_press_slot`).
    let mut keybind_presses =
        Keybind::ALL.map(|keybind| bridge.bridge().plugin.keybind_press_slot(keybind).load(Ordering::Acquire));
    let mut last_frames = 0;
    // The startup stages still to log (`startup`), checked every turn until all are reached. The game's
    // screen frame counter as found: a session before this one may have left it counting.
    let mut startup_pending = true;
    let screen_frame_before = bridge.bridge().plugin.screen_frame.load(Ordering::Relaxed);

    let mut browser_gone = false;
    let mut gpu_changed = false;
    let mut game_liveness = Liveness::default();
    // WestPlay's screen out of view (`camera::Unseen`), and as last told to the page.
    let mut unseen = camera::Unseen::default();
    let mut unseen_told: Option<bool> = None;
    // The phone's notifications of the game and MaxDevMod (alerts.rs): what's watched for them, and the groups
    // turned off in its Settings.
    let mut alert_watch = alerts::Watch::default();
    let mut alert_filter = alerts::Filter::default();
    let mut alert_owed = alerts::Owed::default();
    // A notification for the phone (TikTok's, the game's): on its page and the player's phones, the phone's top
    // showing for it while it's put away (not over a paper or a bill in its frame).
    macro_rules! notify_phone {
        ($message:expr) => {{
            let message: &str = $message;
            remote.broadcast(message);
            if let Some(handset) = &handset {
                let _ = handset.post_json(message);
                if !handset_shown && handset_paper.is_none() && handset_bill.is_none() {
                    if handset_peek.is_none() {
                        let _ = handset.show(true);
                        host.phone_shown.store(westplay_shared::PHONE_PEEKS, Ordering::Release);
                    }
                    handset_peek = Some(Instant::now() + PEEK_FOR);
                }
            }
        }};
    }
    while !stop.load(Ordering::Relaxed) {
        pump_messages();
        host.heartbeat.fetch_add(1, Ordering::Release);
        // Set for this turn when the game has just closed: every web player closes, as its WebView failing
        // closes it (below), the page told so.
        let mut players_closing = false;
        // WestPlay's screen out of view (the camera outside the cab, the game's menu): nothing sent to the game,
        // the page told to hold its map and animations still (`camera::Unseen`). The newest frame waits in the
        // capture's mailbox, sent as the screen is drawn again.
        let out_of_view = {
            let plugin = &bridge.bridge().plugin;
            let cab = camera::drawn_frame(
                plugin.screen_frame.load(Ordering::Relaxed),
                plugin.cab_frame.load(Ordering::Relaxed),
            );
            let drawn = camera::drawn(cab, plugin.heartbeat.load(Ordering::Relaxed));
            // (Or in the hotel room, whose computer shows it.)
            let drawn = drawn || plugin.computer.load(Ordering::Acquire) == 1;
            unseen.update(status.game_connected, drawn, Instant::now())
        };
        if unseen_told != Some(out_of_view) && webview.post_json(&screen_seen_message(!out_of_view)).is_ok() {
            if unseen_told.is_some() {
                log!("screen: {}", if out_of_view { "out of view, held" } else { "in view" });
            }
            unseen_told = Some(out_of_view);
        }
        // A captured frame that came before its turn goes out now that it's due.
        // The cursor drawn over it where the mouse is now, the page squeezed into the frame as it's laid out.
        if let Some(pipeline) = pipeline.as_ref() {
            if !out_of_view {
                let squeeze = config.height as f32 / page_height.max(1) as f32;
                pipeline.capture.flush(cursor.look(Instant::now()), squeeze);
            }
            // The phone in the hand is seen wherever the cab's screen is (on foot too: owner 2026-11-06, out of
            // the truck its cursor didn't show with Alt, the phone's frames held with the cab's screen).
            if let Some(phone) = &pipeline.phone
                && (handset_shown || handset_peek.is_some() || handset_paper.is_some() || handset_bill.is_some())
            {
                phone.flush(handset_cursor.look(Instant::now()), 1.0);
            }
        }
        // The page told whether the host draws the cursor (it draws its own where the host can't).
        let drawn = pipeline.as_ref().is_some_and(|pipeline| pipeline.capture.draws_cursor());
        if cursor_told != Some(drawn) {
            cursor_told = Some(drawn);
            let _ = webview.post_json(&cursor_message(drawn));
        }
        // The page's process failed (a crash, or hung): load it again, and it gets the current state again
        // as it announces itself. The browser's: this WebView is gone, so start over (`BrowserGone`).
        match webview.take_failure() {
            Some(webview::Failure::Page) => {
                startup::mark("host: the cabin page's process failed; reloading it");
                if let Err(e) = webview.reload() {
                    status.error = Some(format!("the cabin page couldn't be reloaded: {e}"));
                    (config.on_status)(&status);
                }
            }
            Some(webview::Failure::Browser) => {
                browser_gone = true;
                break;
            }
            None => {}
        }
        if startup_pending {
            startup_pending = log_startup(&bridge, pipeline.as_ref(), screen_frame_before);
        }

        // WestPlay's frames go to the truck's screen while the host runs (the page, open or closed, is
        // what shows there).
        host.screen_enabled.store(1, Ordering::Release);
        if let Some(open) = config.open_request.take() {
            let _ = webview.post_json(&westplay_message(open));
        }
        // The companion's YouTube, Spotify and Apple Music sign-ins or sign-outs, as the cab's would be (or only
        // running it, to know whether it's signed in).
        if let Some(action) = config.accounts.youtube.take()
            && let Some(player) = start_youtube(&mut youtube, &stage, &config)
        {
            match action {
                AccountAction::SignIn => drop(player.command(&youtube::Command::SignIn)),
                AccountAction::SignOut => {
                    let _ = player.command(&youtube::Command::SignOut);
                    // YouTube Music shares the sign-in: its page again, signed out.
                    if let Some(music) = &youtube_music {
                        let _ = music.reload();
                    }
                }
                AccountAction::Check => {}
            }
        }
        if let Some(action) = config.accounts.spotify.take()
            && let Some(player) = start_spotify(&mut spotify, &stage, &config)
        {
            let _ = player.command(&match action {
                AccountAction::SignIn => spotify::Command::SignIn,
                AccountAction::SignOut => spotify::Command::SignOut,
                AccountAction::Check => spotify::Command::Start,
            });
        }
        if let Some(action) = config.accounts.apple_music.take()
            && let Some(player) = start_apple_music(&mut apple_music, &stage, &config)
        {
            let _ = player.command(&match action {
                AccountAction::SignIn => apple_music::Command::SignIn,
                AccountAction::SignOut => apple_music::Command::SignOut,
                AccountAction::Check => apple_music::Command::Start,
            });
        }
        if let Some(action) = config.accounts.tiktok.take()
            && let Some(app) = start_tiktok(&mut tiktok, &stage, phone_layers.as_ref(), &config)
        {
            let _ = app.command(&match action {
                AccountAction::SignIn => tiktok::Command::SignIn,
                AccountAction::SignOut => tiktok::Command::SignOut,
                AccountAction::Check => tiktok::Command::Start,
            });
        }
        // The cargo's paper asked for at the clerk (the plugin's), or taken back (collected, put down, the player
        // gone): in the phone's frame, large in the middle of the screen, with the mouse; then the phone as it was.
        let paper = Some(bridge.bridge().plugin.note_wanted.load(Ordering::Acquire)).filter(|&kind| kind != 0);
        if paper != handset_paper
            && let Some(handset) = &handset
        {
            handset_paper = paper;
            handset_peek = None;
            let _ = handset.post_json(&paper_message(paper, shop_basket(bridge.bridge()), shop_stock(bridge.bridge())));
            // A paper coming with the phone away: shown a moment later, once the page has drawn it (owner
            // 2026-11-19: the phone flashed up for an instant before the trailer's legs). Going: at once.
            if paper.is_some() && !handset_shown {
                paper_reveal = Some(Instant::now() + PAPER_REVEAL);
                host.phone_shown.store(0, Ordering::Release);
            } else {
                paper_reveal = None;
                paper_unveiling = None;
                let _ = handset.show(paper.is_some() || handset_shown);
                let shown = if paper.is_some() { westplay_shared::PHONE_PAPER } else { u32::from(handset_shown) };
                host.phone_shown.store(shown, Ordering::Release);
            }
            if let Some(app) = &tiktok {
                let _ = app.out(handset_shown && paper.is_none());
            }
            log!("[handset] {}", if paper.is_some() { "a paper to sign" } else { "the paper put away" });
        }
        if let (Some(at), Some(handset)) = (paper_reveal, &handset)
            && Instant::now() >= at
        {
            paper_reveal = None;
            if handset_paper.is_some() || handset_bill.is_some() {
                let _ = handset.show(true);
                paper_unveiling = Some(Unveiling::begin());
            }
        }
        if paper_unveiling.is_some_and(|unveiling| unveiling.done(Instant::now(), capture::phone_pages())) {
            paper_unveiling = None;
            if handset_paper.is_some() || handset_bill.is_some() {
                host.phone_shown.store(westplay_shared::PHONE_PAPER, Ordering::Release);
            }
        }
        if let (Some(at), Some(handset)) = (backpack_reveal, &handset)
            && Instant::now() >= at
        {
            backpack_reveal = None;
            if handset_backpack && handset_shown {
                let _ = handset.show(true);
                backpack_unveiling = Some(Unveiling::begin());
            }
        }
        if backpack_unveiling.is_some_and(|unveiling| unveiling.done(Instant::now(), capture::phone_pages())) {
            backpack_unveiling = None;
            if handset_backpack && handset_shown {
                let shown = if last_on_foot {
                    westplay_shared::PHONE_BACKPACK_RIGHT
                } else {
                    westplay_shared::PHONE_PAPER
                };
                host.phone_shown.store(shown, Ordering::Release);
            }
        }
        // The fuel's bill asked for at the pump's attendant (the plugin's), or taken back: the phone shows it as the
        // paper is (large, with the mouse), on the MaxDevMod Pay machine; delayed by `PAPER_REVEAL` when the phone
        // was away so the phone home screen never flashes for a frame before the card machine renders.
        let bill = bridge.bridge().plugin.fuel_bill.read().filter(|bill| bill.id != 0);
        if bill != handset_bill
            && let Some(handset) = &handset
        {
            handset_bill = bill;
            handset_peek = None;
            let _ = handset.post_json(&bill_message(bill.as_ref()));
            let large = bill.is_some() || handset_paper.is_some();
            if bill.is_some() && !handset_shown && handset_paper.is_none() {
                paper_reveal = Some(Instant::now() + PAPER_REVEAL);
                host.phone_shown.store(0, Ordering::Release);
            } else {
                paper_reveal = None;
                paper_unveiling = None;
                let _ = handset.show(large || handset_shown);
                let shown = if large { westplay_shared::PHONE_PAPER } else { u32::from(handset_shown) };
                host.phone_shown.store(shown, Ordering::Release);
            }
            if let Some(app) = &tiktok {
                let _ = app.out(handset_shown && !large);
            }
            log!("[handset] {}", if bill.is_some() { "the fuel's bill to pay" } else { "the fuel's bill put away" });
        }
        // The phone's Câmera: the plugin took the photo (or the player went back, or the game's menu opened), or
        // the phone came out by its key meanwhile, or nothing came for long (the game gone): the phone back out.
        let photo_state = bridge.bridge().plugin.photo_state.load(Ordering::Acquire);
        let photo_told = photo_state != photo_seen;
        photo_seen = photo_state;
        if let Some(since) = photo_aiming
            && (photo_told || handset_shown || since.elapsed() >= Duration::from_secs(300))
        {
            photo_aiming = None;
            host.photo_mode.store(0, Ordering::Release);
            let outcome = if photo_told { photo_state & 0xFF } else { westplay_shared::PHOTO_CANCELLED };
            if let Some(handset) = &handset {
                if !handset_shown {
                    handset_shown = true;
                    handset_peek = None;
                    let _ = handset.show(true);
                    host.phone_shown.store(1, Ordering::Release);
                    if let Some(app) = &tiktok {
                        let _ = app.out(true);
                    }
                }
                if outcome == westplay_shared::PHOTO_SAVED {
                    let _ = handset.post_json(r#"{"type":"photoTaken","outcome":"developing"}"#);
                    let developed = photo_developed.clone();
                    std::thread::spawn(move || {
                        let name = gallery::develop();
                        let mut message: serde_json::Value = serde_json::from_str(&gallery::list_message())
                            .unwrap_or_else(|_| serde_json::json!({ "type": "gallery" }));
                        message["taken"] = serde_json::json!(name.map(|n| format!("galeria/{n}")));
                        let _ = developed.send(message.to_string());
                    });
                } else {
                    let said = if outcome == westplay_shared::PHOTO_FAILED { "failed" } else { "cancelled" };
                    let _ = handset.post_json(&serde_json::json!({ "type": "photoTaken", "outcome": said }).to_string());
                }
            }
            log!("[camera] aiming over ({outcome})");
        }
        while let Ok(message) = photo_ready.try_recv() {
            if let Some(handset) = &handset {
                let _ = handset.post_json(&message);
            }
        }
        // A notification's time on a phone put away is up: away again.
        if handset_peek.is_some_and(|until| Instant::now() >= until) {
            handset_peek = None;
            if !handset_shown && handset_paper.is_none() && handset_bill.is_none() {
                if let Some(handset) = &handset {
                    let _ = handset.show(false);
                }
                host.phone_shown.store(0, Ordering::Release);
            }
        }

        // Checked often so the game is picked up right away when it starts or switches GPU.
        if last_check.elapsed() >= Duration::from_millis(200) {
            last_check = Instant::now();
            // The game's window showing or not (minimised, on another desktop): the page pauses its music
            // meanwhile. Without a game, nothing is away.
            let shown = still_shown(
                is_shown(bridge.bridge().plugin.pid.load(Ordering::Relaxed)),
                &mut game_hidden_since,
                Instant::now(),
            );
            if shown != game_shown {
                game_shown = shown;
                let _ = webview.post_json(&game_shown_message(shown));
            }
            let running = is_running(bridge.bridge().plugin.pid.load(Ordering::Relaxed));
            if running != game_running {
                game_running = running;
                alert_watch.reset();
                if !running {
                    players_closing = true;
                    log!("the game closed: its web players are closed");
                }
                let _ = webview.post_json(&game_message(running));
            }
            let pid = bridge.bridge().plugin.pid.load(Ordering::Relaxed);
            if pid != elevated_pid {
                elevated_pid = pid;
                game_elevated = is_elevated(pid);
                if game_elevated {
                    log!("the game runs as administrator: WestPlay can't read its route, guidance or weather");
                }
            }
            let under_truckersmp = if !running {
                false
            } else if truckersmp || truckersmp_checked.elapsed() < TRUCKERSMP_CHECK_EVERY {
                truckersmp
            } else {
                truckersmp_checked = Instant::now();
                has_module(pid, TRUCKERSMP_MODULES)
            };
            if under_truckersmp != truckersmp {
                truckersmp = under_truckersmp;
                log!("TruckersMP: {}", if truckersmp { "the game runs under it" } else { "not running" });
                let _ = webview.post_json(&truckersmp_message(truckersmp));
            }
            let wanted = game_adapter(&bridge);
            status.game_adapter = wanted.and_then(|luid| graphics::name_of(luid, &adapters));
            // The cab on another GPU than it's drawn on (the game's, or the player's choice): WebView2 is
            // started again on it.
            let cab_wanted = graphics::choose(chosen_gpu.as_deref(), wanted, cab_gpu, &adapters);
            if let (Some(now), Some(next)) = (cab_gpu, cab_wanted)
                && !graphics::same(now, next)
            {
                let name = graphics::name_of(next, &adapters).unwrap_or_default();
                log!("the cab moves to {name}");
                gpu_changed = true;
                break;
            }
            let needs_rebuild = match &pipeline {
                None => true,
                Some(p) => p.capture.broken() || wanted.is_some_and(|luid| !same_luid(luid, p.gpu.luid)),
            };
            if needs_rebuild {
                host.frame_generation.store(0, Ordering::Release);
                host.phone_generation.store(0, Ordering::Release);
                pipeline = None;
                generation_counter = generation_counter.wrapping_add(1);
                let generation = ((std::process::id() & 0x00ff_ffff) << 8) | (generation_counter & 0xff);
                match build_pipeline(&config, &stage, phone_layers.as_ref(), phone_dims, &bridge, wanted, generation) {
                    Ok(built) => {
                        startup::mark(if wanted.is_some() {
                            "host: capturing for the game's GPU"
                        } else {
                            "host: capturing (game not seen yet)"
                        });
                        host.frame_width.store(config.width, Ordering::Relaxed);
                        host.frame_height.store(config.height, Ordering::Relaxed);
                        host.frame_generation.store(generation, Ordering::Release);
                        if built.phone.is_some() {
                            host.phone_generation.store(generation, Ordering::Release);
                        }
                        status.adapter = Some(built.gpu.adapter_name.clone());
                        status.error = None;
                        pipeline = Some(built);
                    }
                    Err(e) => status.error = Some(format!("capture pipeline failed: {e}")),
                }
            }
            if last_stats.elapsed() >= Duration::from_secs(1) {
                last_stats = Instant::now();
                let plugin = &bridge.bridge().plugin;
                let frames = pipeline.as_ref().map_or(0, |p| p.capture.frames.load(Ordering::Relaxed));
                // WestPlay's screen drawn, or the cab's mark in a tablet truck (the tablet itself isn't said there,
                // as it's drawn from outside the cab too): as the camera tells the cab drawn.
                let screen_frame = camera::drawn_frame(
                    plugin.screen_frame.load(Ordering::Relaxed),
                    plugin.cab_frame.load(Ordering::Relaxed),
                );
                let screen_age = plugin.heartbeat.load(Ordering::Relaxed).saturating_sub(screen_frame);
                status.frames_per_second = frames.saturating_sub(last_frames);
                status.dropped_total = pipeline.as_ref().map_or(0, |p| p.capture.dropped.load(Ordering::Relaxed));
                // A game that crashed leaves its pid and counters behind, frozen: alive is its heartbeat
                // moving.
                let alive = game_liveness.update(plugin.heartbeat.load(Ordering::Relaxed), Instant::now());
                status.game_connected = plugin.pid.load(Ordering::Relaxed) != 0 && alive && bridge.matches();
                status.game = westplay_setup::game::current();
                // A plugin of another version (the game still running from before an update): not used.
                if !bridge.matches() && plugin.pid.load(Ordering::Relaxed) != 0 {
                    status.error = Some("the game's WestPlay plugin is another version: restart the game".into());
                }
                status.screen_drawing = status.game_connected && screen_frame != 0 && screen_age < 120;
                status.truck_supported = match plugin.truck_supported.load(Ordering::Relaxed) {
                    _ if !status.game_connected => None,
                    westplay_shared::TRUCK_SUPPORTED => Some(true),
                    westplay_shared::TRUCK_UNSUPPORTED => Some(false),
                    _ => None,
                };
                status.game_elevated = status.game_connected && game_elevated;
                let mut profiles = vec![(performance::Profile::Cab, webview.environment())];
                if let Some(spotify) = &spotify {
                    profiles.push((performance::Profile::Spotify, spotify.view().environment()));
                }
                if let Some(apple_music) = &apple_music {
                    profiles.push((performance::Profile::AppleMusic, apple_music.view().environment()));
                }
                let sample = status.game_connected.then(|| performance::Sample {
                    game_frames: plugin.heartbeat.load(Ordering::Relaxed),
                    in_view: status.screen_drawing,
                    sent: frames,
                    captured: pipeline.as_ref().map_or(0, |p| p.capture.arrived.load(Ordering::Relaxed)),
                    waited: status.dropped_total,
                });
                meter.second(Instant::now(), sample, &webview, &profiles);
                if page_kept.is_none_or(|at| at.elapsed() >= Duration::from_secs(30)) {
                    page_kept = Some(Instant::now());
                    kept_page::keep(&webview, &config.data_dir);
                }
                (config.on_status)(&status);
                last_frames = frames;
            }
        }

        let customize_version = config.customize_changed.load(Ordering::Acquire);
        if customize_posted != Some(customize_version) {
            customize_posted = Some(customize_version);
            let (dir, list) = (customize_dir.clone(), customize_list.clone());
            std::thread::spawn(move || {
                let _ = list.send(customize_list_message(&customize::list(&dir)));
            });
        }
        while let Ok(message) = customize_listed.try_recv() {
            let _ = webview.post_json(&message);
            customize_message = Some(message);
        }

        if applied_settings != Some(config.settings.generation()) {
            applied_settings = Some(config.settings.generation());
            // The player may have chosen another GPU: the list again too (an external GPU plugged in).
            let graphics = config.settings.get().graphics;
            if graphics.gpu != chosen_gpu {
                chosen_gpu = graphics.gpu;
                adapters = graphics::adapters();
                status.adapters = adapters.clone();
            }
            let interaction = config.settings.get().interaction;
            pointer.set_sensitivity(interaction.sensitivity.get());
            // Slower in the phone (owner 2026-11-02: "too sensitive"): it's smaller on the screen than the cab's page.
            let phone_scale = if phone_dims.0 > westplay_shared::PHONE_WIDTH {
                HANDSET_SENSITIVITY * 1.35
            } else {
                HANDSET_SENSITIVITY
            };
            let bp_scale = if handset_backpack { 0.68 } else { 1.0 };
            handset_pointer.set_sensitivity(interaction.sensitivity.get() * phone_scale * bp_scale);
            host.interaction_key.store(interaction.key.virtual_key(), Ordering::Release);
            let toggle = interaction.mode == settings::InteractionMode::Toggle;
            host.interaction_toggle.store(u32::from(toggle), Ordering::Release);
            for (keybind, value) in Keybind::ALL.into_iter().zip(config.settings.get().keybinds.bridge_values()) {
                host.keybind_slot(keybind).store(value, Ordering::Release);
            }
            for (i, (button, device)) in config.settings.get().keybinds.bridge_pads().into_iter().enumerate() {
                host.pad_devices[i].store(device, Ordering::Release);
                host.pad_buttons[i].store(button, Ordering::Release);
            }
            let character = config.settings.get().character;
            host.character_sensitivity.store(character.sensitivity.get(), Ordering::Release);
            host.character_enabled.store(u32::from(character.enabled), Ordering::Release);
            host.character_key.store(
                westplay_shared::pack_character_keys(
                    character.key.get(),
                    character.camera_key.get(),
                    character.gesture_key.get(),
                ),
                Ordering::Release,
            );
            host.character_person
                .store(westplay_shared::person_word(character.person.get() + 1, character.outfit.worn().pack()), Ordering::Release);
            host.character_hints.store(if character.hints.0 { 1 } else { 2 }, Ordering::Release);
            host.character_hints_key.store(character.hints_key.get(), Ordering::Release);
            let switch = |on: settings::Shown| if on.0 { 1 } else { 2 };
            host.freight_papers.store(switch(character.papers), Ordering::Release);
            host.manual_coupling.store(switch(character.coupling), Ordering::Release);
            host.manual_refuel.store(switch(character.refuel), Ordering::Release);
            host.pay_attendant.store(switch(character.pay_attendant), Ordering::Release);
            host.cab_seats.store(character.cab_seats().pack(), Ordering::Release);
            let mirrors = config.settings.get();
            let always = if mirrors.virtual_mirrors_always { westplay_shared::VIRTUAL_MIRRORS_ALWAYS } else { 0 };
            host.virtual_mirrors.store(mirrors.virtual_mirrors.bridge_value() | always, Ordering::Release);
            cursor::set_size(config.settings.get().cursor_size.factor());
            let screen = config.settings.get().screen;
            let res_code = match screen.resolution {
                westplay_setup::game_mod::ScreenResolution::GameDefault => westplay_shared::SCREEN_RES_GAME_DEFAULT,
                westplay_setup::game_mod::ScreenResolution::Standard => westplay_shared::SCREEN_RES_STANDARD,
                westplay_setup::game_mod::ScreenResolution::High => westplay_shared::SCREEN_RES_HIGH,
                westplay_setup::game_mod::ScreenResolution::Ultra => westplay_shared::SCREEN_RES_ULTRA,
            };
            host.screen_resolution.store(res_code, Ordering::Release);
            let split_code = match screen.split {
                westplay_setup::game_mod::Split::Off => 0,
                westplay_setup::game_mod::Split::MapLeft => 1,
                westplay_setup::game_mod::Split::MapRight => 2,
            };
            host.screen_split.store(split_code, Ordering::Release);
            // Never on (owner 2026-11-18: with it, the music played on with the ignition cut, and the screen didn't
            // power up again; the game draws no screen without the electrics anyway). The setting is left, unused.
            host.keep_screen_on.store(0, Ordering::Release);
            let latest = config.settings.get();
            audio_output = latest.audio_output;
            let _ = webview.post_json(&settings_message(&latest));
        }
        // The mouse in the phone while it's out (its own pointer and cursor, at its size), else in the cab's screen.
        if let Some(handset) = handset.as_deref().filter(|_| handset_shown || handset_paper.is_some() || handset_bill.is_some()) {
            // Over TikTok (under the phone's page, where its app cuts it open), the mouse is TikTok's page's; the
            // phone's own page is told it left.
            let mouse = handset_pointer.update_with(&bridge.bridge().plugin.pointer, |kind, keys, data, point| {
                if tiktok.as_ref().is_some_and(|app| app.mouse(kind, keys, data, point)) {
                    if !handset_left {
                        handset_left = true;
                        let none = COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS_NONE;
                        let _ = handset.send_mouse(COREWEBVIEW2_MOUSE_EVENT_KIND_LEAVE, none, 0, point);
                    }
                } else {
                    handset_left = false;
                    let _ = handset.send_mouse(kind, keys, data, point);
                }
            });
            handset_cursor.follow(mouse, Instant::now());
        } else {
            let mouse = pointer.update(&bridge.bridge().plugin.pointer, &webview);
            cursor.follow(mouse, Instant::now());
        }
        // The mouse's speed while walking, as the player set it in the game (`-`, `=`): into the settings (the app
        // keeps them).
        let walked = bridge.bridge().plugin.character_sensitivity.swap(0, Ordering::AcqRel);
        if walked != 0 {
            let mut changed = config.settings.get();
            changed.character.sensitivity = settings::CharacterSensitivity::new(f64::from(walked));
            config.settings.set(changed);
        }
        // The truck's commands the phones hold, as the plugin gives them to the game.
        // And the suspension by itself, if the player turned it on (auto_suspension.rs).
        let susp_settings = config.settings.get();
        let now = Instant::now();
        let auto_held = auto_suspension.tick_with_damping(
            susp_settings.suspension_auto,
            susp_settings.suspension_damping,
            Duration::from_secs(u64::from(settings::suspension_auto_delay(&susp_settings))),
            Duration::from_secs(u64::from(settings::suspension_auto_return(&susp_settings))),
            settings::suspension_auto_brake_duration(&susp_settings),
            last_telemetry.as_ref(),
            now,
        );
        let lights_held = auto_lights.tick(
            susp_settings.headlights.auto_lights,
            susp_settings.headlights.drl,
            last_telemetry.as_ref(),
            last_weather.as_ref(),
            now,
        );
        host.truck_commands.store(truck_commands.held(now) | auto_held | lights_held, Ordering::Release);
        // Brake fade: the discs' temperatures and the brake left, logged every 2 s while the truck moves.
        {
            let job = bridge.bridge().plugin.job.read().filter(|job| job.active && job.cargo_loaded);
            let cargo = job.map_or(0.0, |job| job.cargo_mass);
            let fade_settings = config.settings.get();
            let level = fade_settings.brake_fade_level;
            let fade = brake_fade.tick(level, last_telemetry.as_ref(), cargo, last_weather.as_ref(), Instant::now());
            let strength = if fade_settings.brake_fade.0 { fade.strength } else { 1.0 };
            host.brake_strength.store(strength.to_bits(), Ordering::Release);
            host.brake_temp_truck.store(fade.truck.to_bits(), Ordering::Release);
            host.brake_temp_trailer.store(fade.trailer.unwrap_or(f32::NAN).to_bits(), Ordering::Release);
            host.brake_sound.store(
                0x1_0000
                    | u32::from(brake_fade::grinds(&fade, level) && fade_settings.brake_fade.0) << 17
                    | u32::from(fade_settings.brake_squeal_volume.0)
                    | u32::from(fade_settings.brake_warning_volume.0) << 8,
                Ordering::Release,
            );
            // The alarm's brake left, from its temperature (on the realistic level, the same point of the fade on all).
            let alarm = brake_fade::strength_at(f32::from(settings::brake_alarm_c(&fade_settings)), brake_fade::Level::Realistic);
            host.brake_alarm.store(alarm.to_bits(), Ordering::Release);
            let corner = fade_settings.brake_hud_corner as u32;
            let size = fade_settings.brake_hud_size as u32;
            let level_bits = match level {
                brake_fade::Level::Realistic => 0u32,
                brake_fade::Level::Light => 1,
                brake_fade::Level::Hard => 2,
            };
            host.brake_hud.store(
                0x100
                    | u32::from(fade_settings.brake_hud.0 && fade_settings.brake_fade.0)
                    | corner << 1
                    | size << 3
                    | u32::from(fade_settings.brake_hud_on_foot) << 5
                    | u32::from(fade_settings.brake_smoke.0 && fade_settings.brake_fade.0) << 6
                    | level_bits << 9
                    | fade_settings.brake_hud_layout.pack(),
                Ordering::Release,
            );
            // The probes' switches (the Launcher's admin screen): off unless set there.
            host.probes.store(fade_settings.probes & westplay_shared::probes::KNOWN, Ordering::Release);
            // How the multiplayer's microphone opens (the Launcher's Controles).
            net.talk(
                fade_settings.voice.push_to_talk,
                fade_settings.voice.key.virtual_key(),
                fade_settings.voice.pad.and_then(settings::PadBinding::button),
            );
            net.voice(
                fade_settings.multiplayer.volume(),
                fade_settings.multiplayer.voice_card,
                fade_settings.multiplayer.name_tags,
            );
            net.nearest(fade_settings.multiplayer.players());
            multiplayer_on = fade_settings.multiplayer.enabled;
            multiplayer_room = fade_settings.multiplayer.private_room();
            host.hints_mask.store(fade_settings.hints_items.mask(), Ordering::Release);
            // The phone told once as the brake weakens and once as it's gone (owner 2026-11-21), again only once
            // it has all come back.
            if strength >= 0.999 {
                brake_told = 0;
            } else if strength <= westplay_shared::BRAKE_HOT_STRENGTH && brake_told < 1
                || strength <= alarm && brake_told < 2
            {
                let gone = strength <= alarm;
                brake_told = if gone { 2 } else { 1 };
                let alert = alerts::Alert::new(alerts::Group::Brake, "truck", if gone { "brakeGone" } else { "brakeHot" });
                let allowed = alert_filter.allows(&alert);
                log!("[brake fade] the phone told: {} ({})", alert.kind, if allowed { "sent" } else { "its group is off" });
                if allowed {
                    notify_phone!(&alert.message());
                }
            }
            // The phone's Freios app: the discs live, once a second.
            if brakes_posted.is_none_or(|at| at.elapsed() >= Duration::from_secs(1)) {
                brakes_posted = Some(Instant::now());
                let message = serde_json::json!({
                    "type": "brakes",
                    "truck": fade.truck.round(),
                    "trailer": fade.trailer.map(f32::round),
                    "strength": (strength * 100.0).round(),
                });
                let _ = webview.post_json(&message.to_string());
            }
            let moving = last_telemetry.as_ref().is_some_and(|t| t.speed.abs() > 0.5 || t.brake > 0.01);
            if moving && brake_fade_logged.is_none_or(|at| at.elapsed() >= Duration::from_secs(2)) {
                brake_fade_logged = Some(Instant::now());
                log!(
                    "[brake fade] model: truck {:.0} C, trailer {}, strength {:.2}, game {:.0} C",
                    fade.truck,
                    fade.trailer.map_or("-".to_owned(), |t| format!("{t:.0} C")),
                    fade.strength,
                    last_telemetry.as_ref().map_or(0.0, |t| t.brake_temperature)
                );
            }
        }
        // The game played changed (`westplay_setup::game::current`): its own account.
        if westplay_setup::game::current() != wallet_game {
            wallet_game = westplay_setup::game::current();
            wallet = wallet::Wallet::open(&config.data_dir, wallet_game.sdk_id());
            let _ = webview.post_json(&wallet.message());
        }
        // The money the game moved, as it did.
        if let Some(money) = bridge.bridge().plugin.money.read()
            && wallet.take(&money)
        {
            let _ = webview.post_json(&wallet.message());
        }
        // Live in-memory Bank mirror (exact balance, active loans, game loan offers): keeps Nupay synced 1:1.
        if status.game_connected {
            if wallet.poll_live_bank(&bridge.bridge().bank) {
                let _ = webview.post_json(&wallet.message());
            }
        } else if wallet.on_game_stopped() {
            let _ = webview.post_json(&wallet.message());
        }
        // The fuel filled by hand owed to the pump's attendant: told on the phone as it's owed.
        if let Some(owed) = bridge.bridge().plugin.fuel_owed.read()
            && let Some(alert) = alert_owed.check(&owed)
            && alert_filter.allows(&alert)
        {
            notify_phone!(&alert.message());
        }
        // Money in and out as notifications on the phone (a job paid, a fine, a toll, fuel, a repair at the save).
        let fresh = wallet.take_fresh();
        for _ in fresh.iter().filter(|entry| entry.kind == "fined") {
            needs.fined(&config.settings.get().needs);
        }
        if !fresh.is_empty() {
            for alert in alerts::from_entries(&fresh, wallet.currency()) {
                if alert_filter.allows(&alert) {
                    notify_phone!(&alert.message());
                }
            }
        }
        // The player's keybinds pressed in the game: the page acts on each.
        for keybind in Keybind::ALL {
            let presses = bridge.bridge().plugin.keybind_press_slot(keybind).load(Ordering::Acquire);
            let new = presses.wrapping_sub(keybind_presses[keybind as usize]);
            keybind_presses[keybind as usize] = presses;
            // More at once than a player presses in a moment: another plugin's count (the game restarted).
            if new > MOST_KEYBIND_PRESSES {
                continue;
            }
            for _ in 0..new {
                match (keybind, keybind_message(keybind)) {
                    // The backpack's are its own page's; not while a paper is in its frame.
                    (keybind, Some(message)) if keybind.quick().is_some() => {
                        if let Some(handset) = &handset
                            && handset_paper.is_none()
                            && handset_bill.is_none()
                        {
                            let _ = handset.post_json(&message);
                        }
                    }
                    (_, Some(message)) => {
                        let _ = webview.post_json(&message);
                    }
                    // The phone's is the host's own: out, or put away.
                    // (Not while a paper to sign is in its frame.)
                    (Keybind::Phone | Keybind::Character | Keybind::Backpack, None) if handset_paper.is_some() || handset_bill.is_some() => {}
                    (Keybind::Phone, None) => {
                        if let Some(handset) = &handset {
                            // Its key while only its top shows (a notification): out, whole.
                            if handset_backpack {
                                handset_backpack = false;
                                let _ = handset.post_json(r#"{"type":"backpackOverlay","open":false}"#);
                                handset_shown = true;
                            } else {
                                handset_shown = !handset_shown;
                            }
                            handset_peek = None;
                            let _ = handset.show(handset_shown);
                            host.phone_shown.store(u32::from(handset_shown), Ordering::Release);
                            if let Some(app) = &tiktok {
                                let _ = app.out(handset_shown);
                            }
                            if let Some(player) = &youtube {
                                let _ = player.set_phone_state(
                                    &stage,
                                    phone_layers.as_ref(),
                                    phone_dims,
                                    handset_shown && !handset_backpack,
                                );
                            }
                            log!("[handset] {}", if handset_shown { "out" } else { "put away" });
                        }
                    }
                    // The phone out on its Personagem app (owner 2026-11-07: "WestPlay in front, to change the
                    // person, without leaving the game"). The phone's own key puts it away.
                    (Keybind::Character, None) => {
                        if let Some(handset) = &handset {
                            if handset_backpack {
                                handset_backpack = false;
                                let _ = handset.post_json(r#"{"type":"backpackOverlay","open":false}"#);
                            }
                            if !handset_shown {
                                handset_shown = true;
                                handset_peek = None;
                                let _ = handset.show(true);
                                host.phone_shown.store(1, Ordering::Release);
                                if let Some(app) = &tiktok {
                                    let _ = app.out(true);
                                }
                            }
                            let _ = handset.post_json(r#"{"type":"openApp","app":"character"}"#);
                            log!("[handset] out on Personagem");
                        }
                    }
                    // Opens or closes the standalone Backpack / Glovebox HUD overlay (NO phone frame; owner 2026-12-08).
                    (Keybind::Backpack, None) => {
                        if let Some(handset) = &handset {
                            if handset_shown && handset_backpack {
                                handset_shown = false;
                                handset_backpack = false;
                                backpack_reveal = None;
                                let _ = handset.post_json(r#"{"type":"backpackOverlay","open":false}"#);
                                let _ = handset.show(false);
                                host.phone_shown.store(0, Ordering::Release);
                                if let Some(app) = &tiktok {
                                    let _ = app.out(false);
                                }
                                let interaction = config.settings.get().interaction;
                                let phone_scale = if phone_dims.0 > westplay_shared::PHONE_WIDTH {
                                    HANDSET_SENSITIVITY * 1.35
                                } else {
                                    HANDSET_SENSITIVITY
                                };
                                handset_pointer.set_sensitivity(interaction.sensitivity.get() * phone_scale);
                                log!("[handset] Mochila overlay closed");
                            } else {
                                let was_away = !handset_shown;
                                handset_shown = true;
                                handset_backpack = true;
                                handset_peek = None;
                                let _ = handset.post_json(
                                    &serde_json::json!({ "type": "onFoot", "on": last_on_foot }).to_string(),
                                );
                                let _ = handset.post_json(r#"{"type":"backpackOverlay","open":true}"#);
                                if let Some(app) = &tiktok {
                                    let _ = app.out(false);
                                }
                                let interaction = config.settings.get().interaction;
                                let phone_scale = if phone_dims.0 > westplay_shared::PHONE_WIDTH {
                                    HANDSET_SENSITIVITY * 1.35
                                } else {
                                    HANDSET_SENSITIVITY
                                };
                                handset_pointer.set_sensitivity(interaction.sensitivity.get() * phone_scale * 0.68);
                                if was_away {
                                    // Delay reveal by PAPER_REVEAL so the phone home screen never flashes for a frame.
                                    backpack_reveal = Some(Instant::now() + PAPER_REVEAL);
                                } else {
                                    backpack_reveal = None;
                                    let _ = handset.show(true);
                                    let shown = if last_on_foot {
                                        westplay_shared::PHONE_BACKPACK_RIGHT
                                    } else {
                                        westplay_shared::PHONE_PAPER
                                    };
                                    host.phone_shown.store(shown, Ordering::Release);
                                }
                                log!("[handset] Mochila overlay open (on_foot={last_on_foot})");
                            }
                        }
                    }
                    // Emergency rough-road suspension trigger (owner 2026-11-22): lifts into rough-road mode and
                    // automatically lowers back down once on smooth pavement for the configured return delay.
                    (Keybind::RoughRoad, None) => {
                        auto_suspension.force_rough_road(last_telemetry.as_ref(), Instant::now());
                    }
                    // The driver's needs' rings, hidden or shown again.
                    (Keybind::Needs, None) => {
                        let mut settings = config.settings.get();
                        settings.needs.shown = !settings.needs.shown;
                        config.settings.set(settings.clone());
                        (config.on_settings)(&settings);
                        log!("[needs] rings {}", if settings.needs.shown { "shown" } else { "hidden" });
                    }
                    // The key hints bar's: the plugin's own (it hides the bar itself).
                    _ => {}
                }
            }
        }

        while let Ok(update) = route_watch.updates.try_recv() {
            // The ways through a route's junctions come later: only for the route still shown.
            if let RouteUpdate::Paths { id, .. } = &update
                && route_number != Some(*id)
            {
                continue;
            }
            let message = route_message_for(&update);
            match update {
                RouteUpdate::Next(_) => route_next_message = Some(message.clone()),
                RouteUpdate::Paths { .. } => route_paths_message = Some(message.clone()),
                RouteUpdate::Route { id, nodes, waypoints } => {
                    route_number = Some(id);
                    route_uids = Some(nodes.iter().map(|node| node.uid).collect());
                    route_waypoints = waypoints;
                    (route_message, route_paths_message, route_next_message) = (Some(message.clone()), None, None);
                }
                RouteUpdate::None => {
                    route_number = None;
                    route_uids = None;
                    route_waypoints.clear();
                    (route_message, route_paths_message, route_next_message) = (Some(message.clone()), None, None);
                }
            }
            let _ = webview.post_json(&message);
            // The player's stops along it, after the route itself (the page finds them in it).
            if route_message.as_deref() == Some(message.as_str()) {
                let hidden = following.as_ref().map(|follow| follow.handover.handed()).unwrap_or_default();
                let stops = stops_message(
                    route_number,
                    route_uids.as_deref(),
                    &route_waypoints,
                    &[hidden, &held_vias].concat(),
                );
                let _ = webview.post_json(&stops);
                route_stops_message = Some(stops);
            }
        }

        while let Ok(weather) = weather_watch.updates.try_recv() {
            last_weather = weather;
            let message = weather_message_for(weather);
            let _ = webview.post_json(&message);
            weather_message = Some(message);
        }

        while let Ok(update) = map_watch.updates.try_recv() {
            if map_shown != (update.folder.clone(), update.built) {
                map_shown = (update.folder.clone(), update.built);
                let _ = webview.post_json(&maps::map_message(map_shown.0.as_deref(), map_shown.1));
                (status.map_folder, status.map_built) = map_shown.clone();
                // The map's fuel pumps, for refuelling by hand (pumps.rs), plus garages & workshops for WAP washing.
                map_pumps = map_shown.0.as_deref().and_then(|folder| pumps::load(&maps_dir, folder));
                map_wash_sites = map_shown
                    .0
                    .as_deref()
                    .map(|folder| pumps::load_wash_sites(&maps_dir, folder))
                    .unwrap_or_default();
                map_companies = map_shown
                    .0
                    .as_deref()
                    .map(|folder| pumps::load_companies(&maps_dir, folder))
                    .unwrap_or_default();
                log!(
                    "[pumps] {} of the map shown ({} wash sites: fuel/garage/service; {} companies)",
                    map_pumps.as_ref().map_or("none known".to_owned(), |p| p.len().to_string()),
                    map_wash_sites.len(),
                    map_companies.len()
                );
                (config.on_status)(&status);
            }
            if status.map != update.status || status.profile_maps != update.profiles {
                status.map = update.status;
                status.profile_maps = update.profiles;
                (config.on_status)(&status);
            }
        }

        while let Ok(player) = player_watch.updates.try_recv() {
            player_messages = player_messages_for(&player);
            let mut wallet_changed = false;
            if let Some(money) = player.money
                && wallet.saved(money)
            {
                wallet_changed = true;
            }
            if wallet.update_save_loans(player.loans.clone(), player.save_path.clone()) {
                wallet_changed = true;
            }
            if wallet_changed {
                let _ = webview.post_json(&wallet.message());
            }
            for message in &player_messages {
                let _ = webview.post_json(message);
            }
        }
        while let Ok(found) = player_watch.speakers.try_recv() {
            part_speakers = Some(found);
        }

        // What the phone in the game's page asks of the host alone (never a player's own phone's to ask): TikTok
        // under it, and a notification still on it.
        let (handset_own, handset_rest) = handset_messages(handset.as_deref());
        for message in handset_own {
            match serde_json::from_str::<HandsetMessage>(&message) {
                Ok(HandsetMessage::Tiktok { command }) => {
                    let idle = matches!(command, tiktok::Command::Hide | tiktok::Command::Notifications { .. });
                    if tiktok.is_none() && idle {
                        // Nothing to hide: TikTok isn't running (the phone says it again when it is).
                    } else if let Some(app) = start_tiktok(&mut tiktok, &stage, phone_layers.as_ref(), &config) {
                        app.set_bounds(phone_dims.0, phone_dims.1);
                        let _ = app.command(&command);
                        let _ = app.out(handset_shown);
                    }
                }
                Ok(HandsetMessage::Typing { selection }) => {
                    handset_typing = selection != 0;
                    bridge.bridge().typing.selection.store(selection, Ordering::Release);
                }
                Ok(HandsetMessage::HandsetYoutube { command }) => {
                    if command == youtube::Command::Close {
                        if let Some(closing) = youtube.take() {
                            closing.close(&stage, phone_layers.as_ref());
                        }
                        youtube_message = None;
                        let _ = webview.post_json(&youtube::state_message(None));
                    } else if youtube.is_none() && matches!(command, youtube::Command::Hide) {
                        // Nothing to hide yet.
                    } else if let Some(player) = start_youtube(&mut youtube, &stage, &config) {
                        match &command {
                            youtube::Command::Show { x, y, width, height, crop } => {
                                if let Err(e) = player.phone_show(
                                    &stage,
                                    phone_layers.as_ref(),
                                    phone_dims,
                                    handset_shown && !handset_backpack,
                                    *x,
                                    *y,
                                    *width,
                                    *height,
                                    *crop,
                                ) {
                                    log!("[youtube] phone_show failed: {e}");
                                } else {
                                    log!("[youtube] shown on handset ({width}x{height} at {x},{y})");
                                }
                            }
                            youtube::Command::Hide => {
                                let _ = player.phone_hide(&stage, phone_layers.as_ref());
                            }
                            _ => {
                                let _ = player.command(&command);
                                if command == youtube::Command::SignOut
                                    && let Some(music) = &youtube_music
                                {
                                    let _ = music.reload();
                                }
                            }
                        }
                    }
                }
                // The notifications' groups turned off in the phone's Settings, and one of each to try them.
                Ok(HandsetMessage::Alerts { off }) => alert_filter.set_off(&off),
                Ok(HandsetMessage::TestAlerts) => {
                    for alert in alerts::samples(wallet.currency()) {
                        if alert_filter.allows(&alert) {
                            notify_phone!(&alert.message());
                        }
                    }
                }
                Ok(HandsetMessage::PhoneBanner { showing }) => {
                    if handset_peek.is_some() {
                        let left = if showing { PEEK_FOR } else { PEEK_AFTER };
                        handset_peek = Some(Instant::now() + left);
                    }
                }
                // The paper collected, signed, or put down: the plugin takes it from there.
                Ok(HandsetMessage::BackpackRoom { grams }) => host.bag_room.store(grams.saturating_add(1), Ordering::Release),
                Ok(HandsetMessage::PaperDone { collected, bought }) => {
                    if let Some(kind) = handset_paper {
                        for (slot, item) in host.shop_bought.iter().zip(westplay_shared::needs::HAD_ITEMS) {
                            slot.store(bought.get(item).copied().unwrap_or(0), Ordering::Release);
                        }
                        let done = if collected { kind } else { westplay_shared::NOTE_LEFT };
                        host.note_done.store(done, Ordering::Release);
                    }
                }
                // The trailer's crank, as it turns: never over an answer the plugin hasn't taken yet.
                Ok(HandsetMessage::CrankTurned { share }) => {
                    let legs = matches!(handset_paper, Some(westplay_shared::NOTE_LEGS_UP | westplay_shared::NOTE_LEGS_DOWN));
                    let now = host.note_done.load(Ordering::Acquire);
                    if legs && (now == 0 || now >= westplay_shared::NOTE_TURNED) {
                        let turned = (share.clamp(0.0, 1.0) * 1000.0) as u32;
                        host.note_done.store(westplay_shared::NOTE_TURNED + turned, Ordering::Release);
                    }
                }
                // The fuel's bill paid on Nupay (in the game's money: the wallet's entry), or put down unpaid.
                Ok(HandsetMessage::FuelPaid { id, amount, detail }) => {
                    if handset_bill.is_some_and(|bill| bill.id == id) {
                        wallet.paid("fuel", amount, &detail);
                        let _ = webview.post_json(&wallet.message());
                        host.fuel_paid.store(id, Ordering::Release);
                        // Paid, the phone put away (owner 2026-11-12: "when I pay, the phone stays open"), even
                        // one taken out by its key before: it goes as the plugin takes the bill back.
                        handset_shown = false;
                        log!("[handset] the fuel's bill paid ({amount})");
                    }
                }
                // The shop's basket: only with the shop on the screen; the plugin takes the money, and answers.
                Ok(HandsetMessage::ShopPay { id, amount, detail }) => {
                    if matches!(handset_paper, Some(westplay_shared::NOTE_SHOP | westplay_shared::NOTE_HOTEL))
                        && (1..=westplay_shared::PAY_MOST).contains(&amount)
                    {
                        let detail = detail.chars().take(120).collect();
                        let block = &bridge.bridge().bank;
                        if let Some(overtaken) = bank_rpc.ask_pay(block, id, amount, detail, Instant::now()) {
                            let _ = webview.post_json(&overtaken);
                        }
                    }
                }
                Ok(HandsetMessage::FuelPutDown { id }) => {
                    if handset_bill.is_some_and(|bill| bill.id == id) {
                        host.fuel_paid.store(id | westplay_shared::FUEL_NOT_PAID, Ordering::Release);
                    }
                }
                // The phone's page loaded (anew): the paper again, and TikTok's account.
                // The phone's Câmera: put away for the player to aim (the plugin takes the click).
                Ok(HandsetMessage::PhotoAim) => {
                    if let Some(handset) = &handset
                        && handset_paper.is_none()
                        && handset_bill.is_none()
                    {
                        handset_shown = false;
                        handset_peek = None;
                        let _ = handset.show(false);
                        host.phone_shown.store(0, Ordering::Release);
                        if let Some(app) = &tiktok {
                            let _ = app.out(false);
                        }
                        host.photo_mode.store(1, Ordering::Release);
                        photo_aiming = Some(Instant::now());
                        log!("[camera] aiming");
                    }
                }
                // The phone's Fotos: its photos and the game's screenshots, one deleted, one given to a vehicle.
                Ok(HandsetMessage::GalleryList) => {
                    if let Some(handset) = &handset {
                        let _ = handset.post_json(&gallery::list_message());
                    }
                }
                Ok(HandsetMessage::GalleryDelete { id }) => {
                    let deleted = gallery::delete(&id);
                    log!("[gallery] {id} {}", if deleted { "deleted" } else { "not deleted" });
                    if let Some(handset) = &handset {
                        let _ = handset.post_json(&gallery::list_message());
                    }
                }
                Ok(HandsetMessage::GalleryUse { id, country, plate }) => {
                    let answer = match gallery::use_for_vehicle(&id, &country, &plate) {
                        Ok(()) => "ok",
                        Err(e) => {
                            log!("[gallery] {id} not given to {plate}: {e}");
                            "failed"
                        }
                    };
                    if let Some(handset) = &handset {
                        let message = serde_json::json!({ "type": "galleryUsed", "plate": plate, "answer": answer });
                        let _ = handset.post_json(&message.to_string());
                    }
                }
                Ok(HandsetMessage::GalleryForget { country, plate }) => {
                    gallery::forget_vehicle(&country, &plate);
                    if let Some(handset) = &handset {
                        let message = serde_json::json!({ "type": "galleryUsed", "plate": plate, "answer": "ok" });
                        let _ = handset.post_json(&message.to_string());
                    }
                }
                // As its key pressed, the next time round.
                Ok(HandsetMessage::OpenBackpack) => {
                    if !handset_backpack {
                        let told = &mut keybind_presses[Keybind::Backpack as usize];
                        *told = told.wrapping_sub(1);
                    }
                }
                Ok(HandsetMessage::CloseBackpack) => {
                    if handset_backpack {
                        handset_backpack = false;
                        handset_shown = false;
                        backpack_reveal = None;
                        if let Some(handset) = &handset {
                            let _ = handset.show(false);
                        }
                        host.phone_shown.store(0, Ordering::Release);
                        log!("[handset] Mochila overlay closed by button");
                    }
                }
                Ok(HandsetMessage::PoliceInspection { on }) => {
                    set_police_inspection(&mut config, on);
                    log!("[handset] Fiscalização na balança: {}", if on { "ON" } else { "OFF" });
                }
                Ok(HandsetMessage::CentralBlock { on }) => {
                    if host.central_block.swap(u32::from(on), Ordering::AcqRel) != u32::from(on) {
                        log!("[handset] Central de rastreamento: {}", if on { "BLOQUEIO" } else { "desbloqueado" });
                    }
                }
                Ok(HandsetMessage::SeatNudge { seat, side, up, forward }) => {
                    if let Some(slot) = host.seat_nudges.get(usize::from(seat)) {
                        let bits = westplay_shared::SeatNudge { side, up, forward }.pack();
                        if slot.swap(bits, Ordering::AcqRel) != bits {
                            log!("[handset] câmera do assento {seat}: lado {side} cm, altura {up} cm, frente {forward} cm");
                        }
                    }
                }
                Ok(HandsetMessage::PoliceTrigger) => {
                    set_police_inspection(&mut config, true);
                    host.police_trigger.fetch_add(1, Ordering::AcqRel);
                    log!("[handset] Fiscalização na balança acionada manualmente");
                }
                Ok(HandsetMessage::Ready) => {
                    if let (Some(handset), Some(_)) = (&handset, handset_paper) {
                        let _ = handset.post_json(&paper_message(handset_paper, shop_basket(bridge.bridge()), shop_stock(bridge.bridge())));
                    }
                    if let (Some(handset), Some(_)) = (&handset, handset_bill) {
                        let _ = handset.post_json(&bill_message(handset_bill.as_ref()));
                    }
                    if let (Some(handset), Some(app)) = (&handset, &tiktok) {
                        let signing_in = tiktok_window_open || tiktok_confirming;
                        let message = tiktok::state_message(tiktok_state.as_ref(), signing_in, app.live());
                        let _ = handset.post_json(&message);
                    }
                }
                Err(_) => {}
            }
        }
        // The suspension's auto reset and profile spring stiffness in the games' options as the player chose (with
        // them closed), and whether auto reset is there yet, told to the pages (`{"type":"suspensionOption","applied":…}`).
        let current_settings = config.settings.get();
        // The PRF's check, as saved (the phone's CNH app and the Launcher's Controles change the same setting).
        host.police_inspection.store(if current_settings.police_inspection.0 { 1 } else { 2 }, Ordering::Release);
        if let Some(applied) =
            suspension_option.check(current_settings.suspension_auto_reset.0, current_settings.suspension_damping.level())
        {
            let message = serde_json::json!({ "type": "suspensionOption", "applied": applied }).to_string();
            let _ = webview.post_json(&message);
            if let Some(handset) = handset.as_deref() {
                let _ = handset.post_json(&message);
            }
            remote.broadcast(&message);
        }
        if wallet.try_apply_pending_loan() {
            let message = wallet.message();
            let _ = webview.post_json(&message);
            if let Some(handset) = handset.as_deref() {
                let _ = handset.post_json(&message);
            }
            remote.broadcast(&message);
        }
        for message in webview.take_page_messages().into_iter().chain(remote.take()).chain(handset_rest) {
            // Adjust Screen's: passed on, the cab's page and the phones each taking what's theirs.
            if remote::Remote::relayed(&message) {
                let _ = webview.post_json(&message);
                continue;
            }
            match parse_page_message(&message) {
                // The page announces itself when it (re)loads; it missed everything sent before, so send the
                // current state again (some of it is otherwise only sent when it changes).
                Some(PageMessage::Ready) => {
                    for slot in &host.mirror_rect {
                        slot.store(0, Ordering::Release);
                    }
                    // The suspension option told the page again.
                    suspension_option = SuspensionOption::default();
                    // No camera on a page loaded anew: the videos' pictures no longer put away for it.
                    if let Some(player) = &youtube {
                        let _ = player.set_cab_covered(&stage, phone_layers.as_ref(), false);
                    }
                    if let Some(music) = &youtube_music {
                        let _ = music.cover(false);
                    }
                    // A page loaded anew asks again if it wants it.
                    spectrum = false;
                    cursor_told = None;
                    startup::mark("page: running (its scripts loaded)");
                    last_telemetry = None;
                    last_truck = None;
                    last_job = None;
                    last_layout = None;
                    typing_state = None;
                    last_gearbox_raw = 0;
                    let route = route_message
                        .iter()
                        .chain(&route_stops_message)
                        .chain(&route_paths_message)
                        .chain(&route_next_message);
                    let _ = webview.post_json(&game_shown_message(game_shown));
                    let _ = webview.post_json(&game_message(game_running));
                    let _ = webview.post_json(&truckersmp_message(truckersmp));
                    let _ = webview.post_json(&maps::map_message(map_shown.0.as_deref(), map_shown.1));
                    if spotify.is_some() {
                        let _ = webview.post_json(&spotify::state_message(spotify_state.as_ref(), spotify_signing_in));
                        if let Some(playback) = &spotify_playback {
                            let _ = webview.post_json(playback);
                        }
                    }
                    if apple_music.is_some() {
                        let signing_in = apple_music_window_open || apple_music_confirming;
                        let message = apple_music::state_message(apple_music_state.as_ref(), signing_in);
                        let _ = webview.post_json(&message);
                        if let Some(playback) = &apple_music_playback {
                            let _ = webview.post_json(playback);
                        }
                    }
                    if youtube_music.is_some() {
                        let signing_in = youtube_music_window_open || youtube_music_confirming;
                        let message = youtube_music::state_message(youtube_music_state.as_ref(), signing_in);
                        let _ = webview.post_json(&message);
                        if let Some(playback) = &youtube_music_playback {
                            let _ = webview.post_json(playback);
                        }
                    }
                    let _ = webview.post_json(&settings_message(&config.settings.get()));
                    if let Some(message) = &customize_message {
                        let _ = webview.post_json(message);
                    }
                    let youtube = youtube_message.iter().chain(&youtube_account_message);
                    let all = player_messages.iter().chain(route).chain(&weather_message).chain(youtube);
                    for message in all {
                        let _ = webview.post_json(message);
                    }
                    // The account, as it is now.
                    let _ = webview.post_json(&wallet.message());
                }
                Some(PageMessage::WalletClear) => {
                    wallet.clear_history();
                    log!("wallet: its history cleared (Nupay)");
                    let _ = webview.post_json(&wallet.message());
                }
                Some(PageMessage::WalletLoan { amount, days, rate }) => {
                    wallet.queue_loan(amount, days, rate);
                    let applied = wallet.try_apply_pending_loan();
                    log!("wallet: loan requested ({amount}, {days}d, rate {rate}; applied now: {applied})");
                    let message = wallet.message();
                    let _ = webview.post_json(&message);
                    if let Some(handset) = handset.as_deref() {
                        let _ = handset.post_json(&message);
                    }
                    remote.broadcast(&message);
                }
                Some(PageMessage::WalletLoanCancel) => {
                    wallet.cancel_pending_loan();
                    let message = wallet.message();
                    let _ = webview.post_json(&message);
                    if let Some(handset) = handset.as_deref() {
                        let _ = handset.post_json(&message);
                    }
                    remote.broadcast(&message);
                }
                Some(PageMessage::BankRefresh { id }) => {
                    if let Some(overtaken) = bank_rpc.ask_refresh(&bridge.bridge().bank, id, Instant::now()) {
                        let _ = webview.post_json(&overtaken);
                    }
                }
                Some(PageMessage::BankTakeLoan { id, offer_index }) => {
                    let (amount, detail) = wallet
                        .offer_summary(offer_index as usize)
                        .map(|(a, d, r)| (a, format!("{d}d · {}%", (r * 100.0).round() as i32)))
                        .unwrap_or((0, String::new()));
                    if let Some(overtaken) = bank_rpc.ask_take_loan(
                        &bridge.bridge().bank,
                        id,
                        offer_index,
                        amount,
                        detail,
                        Instant::now(),
                    ) {
                        let _ = webview.post_json(&overtaken);
                    }
                }
                Some(PageMessage::BankRepayLoan { id, loan_index }) => {
                    let (amount, detail) = wallet
                        .loan_summary(loan_index as usize)
                        .map(|(rem, orig)| (rem, format!("Original: {orig}")))
                        .unwrap_or((0, String::new()));
                    if let Some(overtaken) = bank_rpc.ask_repay_loan(
                        &bridge.bridge().bank,
                        id,
                        loan_index,
                        amount,
                        detail,
                        Instant::now(),
                    ) {
                        let _ = webview.post_json(&overtaken);
                    }
                }
                Some(PageMessage::Westplay { open }) => {
                    bridge.bridge().host.screen_handed_over.store(u32::from(!open), Ordering::Release);
                    if status.westplay_open != Some(open) {
                        status.westplay_open = Some(open);
                        (config.on_status)(&status);
                    }
                }
                Some(PageMessage::Startup { stage }) => startup::mark(&format!("page: {stage}")),
                Some(PageMessage::TruckStrip { strip }) => {
                    let mut settings = config.settings.get();
                    if settings.screen.truck_strip != strip {
                        settings.screen.truck_strip = strip;
                        config.settings.set(settings.clone());
                        (config.on_settings)(&settings);
                    }
                }
                Some(PageMessage::ScreenResolution { resolution }) => {
                    let mut settings = config.settings.get();
                    if settings.screen.resolution != resolution {
                        settings.screen.resolution = resolution;
                        config.settings.set(settings.clone());
                        (config.on_settings)(&settings);
                        log!("[screen] live resolution changed from cabin: {resolution:?}");
                    }
                }
                Some(PageMessage::KeepScreenOn { on }) => {
                    let mut settings = config.settings.get();
                    if settings.screen.keep_screen_on != on {
                        settings.screen.keep_screen_on = on;
                        config.settings.set(settings.clone());
                        (config.on_settings)(&settings);
                        log!("[screen] keep screen on with truck off: {}", if on { "on" } else { "off" });
                    }
                }
                Some(PageMessage::Dirt {
                    intensity,
                    simulate_station,
                    wash,
                    rain_intensity,
                    rain_test,
                    rain_dry_s,
                    show_pieces,
                    custom,
                }) => {
                    if let Some(show) = show_pieces {
                        dirt_show_pieces = show;
                    }
                    let mut settings = config.settings.get();
                    let mut changed = false;
                    if let Some(level) = intensity {
                        dirt_intensity = level.min(u32::from(westplay_shared::dirt_rates::LEVEL_CUSTOM));
                        if settings.dirt_intensity != dirt_intensity as u8 {
                            settings.dirt_intensity = dirt_intensity as u8;
                            changed = true;
                        }
                    }
                    if let Some(custom) = custom.map(settings::DirtCustom::sanitized)
                        && settings.dirt_custom != custom
                    {
                        settings.dirt_custom = custom;
                        changed = true;
                        log!("dirt: Personalizado {:?}, mud {} game min after the rain", custom.steps(), custom.mud_after_min);
                    }
                    if let Some(sim) = simulate_station {
                        dirt_simulate_station = sim;
                        if settings.dirt_simulate_station.0 != sim {
                            settings.dirt_simulate_station = settings::Shown(sim);
                            changed = true;
                        }
                    }
                    if let Some(rlevel) = rain_intensity {
                        rain_drops_intensity = rlevel.min(3);
                        if rain_drops_intensity == 0 {
                            rain_drops_test = false;
                        }
                        if settings.rain_drops_intensity != rain_drops_intensity as u8 {
                            settings.rain_drops_intensity = rain_drops_intensity as u8;
                            changed = true;
                        }
                    }
                    if let Some(secs) = rain_dry_s {
                        // 0 the usual; the rest kept as the plugin will use it.
                        let secs = if secs == 0 { 0 } else { westplay_shared::rain_drops_dry_s(secs) };
                        if settings.rain_drops_dry_s != secs {
                            settings.rain_drops_dry_s = secs;
                            changed = true;
                            log!("dirt: the drops dry in {} s after the rain", westplay_shared::rain_drops_dry_s(secs));
                        }
                    }
                    if let Some(rtest) = rain_test {
                        rain_drops_test = rtest;
                        if rtest && rain_drops_intensity == 0 {
                            rain_drops_intensity = 2;
                            settings.rain_drops_intensity = 2;
                            changed = true;
                        }
                    }
                    if changed {
                        config.settings.set(settings.clone());
                        (config.on_settings)(&settings);
                    }
                    let rain_pct =
                        last_weather.as_ref().and_then(|w| w.wetness).map_or(0, u32::from).min(100);
                    let active_rain_pct: u8 = last_weather.as_ref().map_or(0, |w| {
                        let wet = w.wetness.unwrap_or(0).min(100);
                        if w.now == weather::Sky::Rain { wet.max(65) } else { wet }
                    });
                    let at_wash_site = last_telemetry.as_ref().is_some_and(|t| {
                        pumps::told(map_pumps.as_deref(), [t.x, t.z]) == 1
                            || pumps::at_wash_site(&map_wash_sites, [t.x, t.z])
                    });
                    let at_company =
                        last_telemetry.as_ref().is_some_and(|t| pumps::near_company(&map_companies, [t.x, t.z]));
                    let cfg = (dirt_intensity & 0x7)
                        | (u32::from(dirt_simulate_station) << 3)
                | (u32::from(dirt_show_pieces) << 18)
                        | (u32::from(at_company) << 19)
                        | (u32::from(at_wash_site) << 4)
                        | ((rain_pct & 0xFF) << 8)
                        | (u32::from(last_weather.as_ref().is_some_and(|w| w.now == weather::Sky::Rain)) << 17)
                        | (1 << 16);
                    bridge.bridge().host.dirt_config.store(cfg, Ordering::Release);
                    bridge.bridge().host.rain_drops_config.store(
                        westplay_shared::pack_rain_drops_config(
                            rain_drops_intensity as u8,
                            rain_drops_test,
                            active_rain_pct,
                            settings.rain_drops_dry_s,
                        ),
                        Ordering::Release,
                    );
                    if wash == Some(true) {
                        bridge.bridge().host.dirt_wash_seq.fetch_add(1, Ordering::AcqRel);
                    }
                    last_dirt_packed = u32::MAX;
                }
                // The Modo Personagem's switches, from a phone (the game's, or the player's own): the app's settings,
                // the companion's Personagem page the same (owner 2026-11-13).
                Some(
                    message @ (PageMessage::FreightPapers { .. }
                    | PageMessage::ManualCoupling { .. }
                    | PageMessage::ManualRefuel { .. }
                    | PageMessage::PayAttendant { .. }),
                ) => {
                    let mut settings = config.settings.get();
                    let (slot, on, what) = match message {
                        PageMessage::FreightPapers { on } => (&mut settings.character.papers, on, "papers"),
                        PageMessage::ManualCoupling { on } => (&mut settings.character.coupling, on, "coupling"),
                        PageMessage::ManualRefuel { on } => (&mut settings.character.refuel, on, "refuel"),
                        PageMessage::PayAttendant { on } => (&mut settings.character.pay_attendant, on, "pay"),
                        _ => unreachable!(),
                    };
                    if slot.0 != on {
                        *slot = settings::Shown(on);
                        config.settings.set(settings.clone());
                        (config.on_settings)(&settings);
                        log!("[handset] the Modo Personagem's {what}: {}", if on { "on" } else { "off" });
                    }
                }
                // The suspension set back by the game or not, from the Suspensão app: in the games' options at once if
                // they're closed, else once they are (`suspension_option`).
                Some(PageMessage::SuspensionAutoReset { on }) => {
                    let mut settings = config.settings.get();
                    if settings.suspension_auto_reset.0 != on {
                        settings.suspension_auto_reset = settings::Shown(on);
                        config.settings.set(settings.clone());
                        (config.on_settings)(&settings);
                        log!("[handset] the suspension set back by the game: {}", if on { "on" } else { "off" });
                    }
                    suspension_option.checked = None;
                }
                // How low the front may go, from the Suspensão app: the archive made again for the next start.
                Some(PageMessage::SuspensionLowFront { which }) => {
                    let mut settings = config.settings.get();
                    if let Some(which) = settings::LowFront::from_word(&which)
                        && settings.suspension_low_front != which
                    {
                        settings.suspension_low_front = which;
                        config.settings.set(settings.clone());
                        (config.on_settings)(&settings);
                        log!("[handset] the front's lowest: {which:?}");
                    }
                }
                // How firm the dampers & springs are, from the Suspensão app: the archive made again and profiles synced.
                Some(PageMessage::SuspensionDamping { which }) => {
                    let mut settings = config.settings.get();
                    if let Some(which) = settings::Damping::from_word(&which)
                        && settings.suspension_damping != which
                    {
                        settings.suspension_damping = which;
                        config.settings.set(settings.clone());
                        (config.on_settings)(&settings);
                        log!("[handset] the dampers: {which:?}");
                    }
                    suspension_option.checked = None;
                }
                // The suspension by itself, from the Suspensão app (owner 2026-11-19).
                Some(PageMessage::SuspensionAuto { on }) => {
                    let mut settings = config.settings.get();
                    if settings.suspension_auto != on {
                        settings.suspension_auto = on;
                        config.settings.set(settings.clone());
                        (config.on_settings)(&settings);
                        log!("[handset] the suspension by itself: {}", if on { "on" } else { "off" });
                    }
                }
                // Rough-road activation delay (1..=5 s), from the Suspensão app (owner 2026-11-22).
                Some(PageMessage::SuspensionAutoDelay { secs }) => {
                    let secs = secs.clamp(1, 5);
                    let mut settings = config.settings.get();
                    if settings::suspension_auto_delay(&settings) != secs {
                        settings.suspension_auto_delay = secs;
                        config.settings.set(settings.clone());
                        (config.on_settings)(&settings);
                        log!("[handset] the suspension rough-road delay: {secs} s");
                    }
                }
                // Smooth-road return delay (3..=15 s), from the Suspensão app (owner 2026-11-22).
                Some(PageMessage::SuspensionAutoReturn { secs }) => {
                    let secs = secs.clamp(3, 15);
                    let mut settings = config.settings.get();
                    if settings::suspension_auto_return(&settings) != secs {
                        settings.suspension_auto_return = secs;
                        config.settings.set(settings.clone());
                        (config.on_settings)(&settings);
                        log!("[handset] the suspension smooth-road return delay: {secs} s");
                    }
                }
                // Hard-braking raise delay (15 ms, 30 ms, or 1..=5 s), from the Suspensão app (owner 2026-11-23).
                Some(PageMessage::SuspensionAutoBrake { secs }) => {
                    let val = match secs {
                        15 => 15,
                        30 => 30,
                        s => s.clamp(1, 5),
                    };
                    let mut settings = config.settings.get();
                    if settings::suspension_auto_brake(&settings) != val {
                        settings.suspension_auto_brake = val;
                        config.settings.set(settings.clone());
                        (config.on_settings)(&settings);
                        let unit = if val == 15 || val == 30 { "ms" } else { "s" };
                        log!("[handset] the suspension braking raise delay: {val} {unit}");
                    }
                }
                // Brake fade, on or off and how soon (owner 2026-11-21).
                Some(PageMessage::BrakeFade { on }) => {
                    let mut settings = config.settings.get();
                    if settings.brake_fade.0 != on {
                        settings.brake_fade = settings::Shown(on);
                        config.settings.set(settings.clone());
                        (config.on_settings)(&settings);
                        log!("[handset] brake fade: {}", if on { "on" } else { "off" });
                    }
                }
                Some(PageMessage::BrakeFadeLevel { which }) => {
                    let level = match which.as_str() {
                        "light" => Some(brake_fade::Level::Light),
                        "realistic" => Some(brake_fade::Level::Realistic),
                        "hard" => Some(brake_fade::Level::Hard),
                        _ => None,
                    };
                    let mut settings = config.settings.get();
                    if let Some(level) = level.filter(|&level| level != settings.brake_fade_level) {
                        settings.brake_fade_level = level;
                        config.settings.set(settings.clone());
                        (config.on_settings)(&settings);
                        log!("[handset] brake fade: {level:?}");
                    }
                }
                // The brake fade's sounds and HUD (owner 2026-11-21).
                Some(
                    message @ (PageMessage::BrakeSqueal { .. }
                    | PageMessage::BrakeWarning { .. }
                    | PageMessage::BrakeHud { .. }
                    | PageMessage::BrakeHudCorner { .. }
                    | PageMessage::BrakeHudSize { .. }
                    | PageMessage::BrakeHudOnFoot { .. }
                    | PageMessage::BrakeHudLayout { .. }
                    | PageMessage::BrakeSmoke { .. }
                    | PageMessage::BrakeAlarm { .. }),
                ) => {
                    let mut settings = config.settings.get();
                    let volume = |v: f64| settings::Volume70(v.clamp(0.0, 100.0).round() as u8);
                    match &message {
                        PageMessage::BrakeSqueal { volume: v } => settings.brake_squeal_volume = volume(*v),
                        PageMessage::BrakeWarning { volume: v } => settings.brake_warning_volume = volume(*v),
                        PageMessage::BrakeHud { on } => settings.brake_hud = settings::Shown(*on),
                        PageMessage::BrakeHudOnFoot { on } => settings.brake_hud_on_foot = *on,
                        PageMessage::BrakeHudLayout { offset_x, offset_y, scale_pct, opacity_pct } => {
                            let layout = &mut settings.brake_hud_layout;
                            if let Some(v) = offset_x {
                                layout.offset_x = *v;
                            }
                            if let Some(v) = offset_y {
                                layout.offset_y = *v;
                            }
                            if let Some(v) = scale_pct {
                                layout.scale_pct = *v;
                            }
                            if let Some(v) = opacity_pct {
                                layout.opacity_pct = *v;
                            }
                            *layout = layout.sanitized();
                        }
                        PageMessage::BrakeSmoke { on } => settings.brake_smoke = settings::Shown(*on),
                        PageMessage::BrakeHudCorner { which } => {
                            if let Ok(corner) = serde_json::from_value(serde_json::Value::String(which.clone())) {
                                settings.brake_hud_corner = corner;
                            }
                        }
                        PageMessage::BrakeHudSize { which } => {
                            if let Ok(size) = serde_json::from_value(serde_json::Value::String(which.clone())) {
                                settings.brake_hud_size = size;
                            }
                        }
                        PageMessage::BrakeAlarm { celsius } => {
                            settings.brake_alarm_c = celsius.clamp(260.0, 395.0).round() as u16;
                        }
                        _ => {}
                    }
                    if settings != config.settings.get() {
                        config.settings.set(settings.clone());
                        (config.on_settings)(&settings);
                        log!("[handset] brakes: {message:?}");
                    }
                }
                // How big the mouse's dot is, from a phone's Settings (owner 2026-11-19).
                Some(PageMessage::CursorSize { which }) => {
                    let mut settings = config.settings.get();
                    if let Some(which) = settings::CursorSize::from_word(&which)
                        && settings.cursor_size != which
                    {
                        settings.cursor_size = which;
                        config.settings.set(settings.clone());
                        (config.on_settings)(&settings);
                        log!("[handset] the cursor's size: {which:?}");
                    }
                }
                // Where media audio plays: truck cab speakers (`cabin`) or phone/iPad (`device`).
                Some(PageMessage::AudioOutput { which }) => {
                    let mut settings = config.settings.get();
                    if let Some(which) = settings::AudioOutput::from_word(&which)
                        && settings.audio_output != which
                    {
                        settings.audio_output = which;
                        audio_output = which;
                        config.settings.set(settings.clone());
                        (config.on_settings)(&settings);
                        log!("[handset] audio output: {which:?}");
                    }
                }
                // Which virtual mirrors show, from a phone's Settings (owner 2026-11-18).
                Some(PageMessage::VirtualMirrors { which }) => {
                    let mut settings = config.settings.get();
                    if let Some(which) = settings::VirtualMirrors::from_word(&which)
                        && settings.virtual_mirrors != which
                    {
                        settings.virtual_mirrors = which;
                        config.settings.set(settings.clone());
                        (config.on_settings)(&settings);
                        log!("[handset] the virtual mirrors shown: {which:?}");
                    }
                }
                // The virtual mirrors on all the time, or only while reversing (the reversing camera's option).
                Some(PageMessage::VirtualMirrorsAlways { on }) => {
                    let mut settings = config.settings.get();
                    if settings.virtual_mirrors_always != on {
                        settings.virtual_mirrors_always = on;
                        config.settings.set(settings.clone());
                        (config.on_settings)(&settings);
                        log!("[handset] the virtual mirrors on {}", if on { "all the time" } else { "only reversing" });
                    }
                }
                Some(PageMessage::CharacterPerson { person }) => {
                    let mut settings = config.settings.get();
                    let person = settings::CharacterPerson::new(person);
                    if settings.character.person != person {
                        settings.character.person = person;
                        config.settings.set(settings.clone());
                        (config.on_settings)(&settings);
                        log!("[handset] the person who walks chosen in the phone: {}", person.get());
                    }
                }
                Some(PageMessage::PlaceSpeakers { on }) => placing_wanted = Some(on),
                Some(PageMessage::Spectrum { on }) => spectrum = on,
                Some(PageMessage::CameraNudge { action }) => {
                    let press = match action.as_str() {
                        "back" => westplay_shared::CAMERA_NUDGE_BACK,
                        "forward" => westplay_shared::CAMERA_NUDGE_FORWARD,
                        "up" => westplay_shared::CAMERA_NUDGE_UP,
                        "down" => westplay_shared::CAMERA_NUDGE_DOWN,
                        "reset" => westplay_shared::CAMERA_NUDGE_RESET,
                        "tiltUp" => westplay_shared::CAMERA_NUDGE_TILT_UP,
                        "tiltDown" => westplay_shared::CAMERA_NUDGE_TILT_DOWN,
                        "turnLeft" => westplay_shared::CAMERA_NUDGE_TURN_LEFT,
                        "turnRight" => westplay_shared::CAMERA_NUDGE_TURN_RIGHT,
                        "wider" => westplay_shared::CAMERA_NUDGE_WIDER,
                        "narrower" => westplay_shared::CAMERA_NUDGE_NARROWER,
                        "left" => westplay_shared::CAMERA_NUDGE_LEFT,
                        "right" => westplay_shared::CAMERA_NUDGE_RIGHT,
                        "rollLeft" => westplay_shared::CAMERA_NUDGE_ROLL_LEFT,
                        "rollRight" => westplay_shared::CAMERA_NUDGE_ROLL_RIGHT,
                        "backFar" => westplay_shared::CAMERA_NUDGE_BACK_FAR,
                        "forwardFar" => westplay_shared::CAMERA_NUDGE_FORWARD_FAR,
                        "sensorBack" => westplay_shared::SENSOR_NUDGE_BACK,
                        "sensorForward" => westplay_shared::SENSOR_NUDGE_FORWARD,
                        "sensorUp" => westplay_shared::SENSOR_NUDGE_UP,
                        "sensorDown" => westplay_shared::SENSOR_NUDGE_DOWN,
                        "sensorLeft" => westplay_shared::SENSOR_NUDGE_LEFT,
                        "sensorRight" => westplay_shared::SENSOR_NUDGE_RIGHT,
                        "sensorReset" => westplay_shared::SENSOR_NUDGE_RESET,
                        _ => 0,
                    };
                    if press != 0 {
                        // A new count each press (the plugin takes each once), the press in the low byte.
                        let count = (host.camera_nudge.load(Ordering::Acquire) >> 8).wrapping_add(1) & 0x00ff_ffff;
                        host.camera_nudge.store((count.max(1) << 8) | press, Ordering::Release);
                    }
                }
                Some(PageMessage::FloatScreen { action }) => {
                    let press = match action.as_str() {
                        "toggle" => westplay_shared::FLOAT_TOGGLE,
                        "forward" => westplay_shared::FLOAT_FORWARD,
                        "back" => westplay_shared::FLOAT_BACK,
                        "up" => westplay_shared::FLOAT_UP,
                        "down" => westplay_shared::FLOAT_DOWN,
                        "left" => westplay_shared::FLOAT_LEFT,
                        "right" => westplay_shared::FLOAT_RIGHT,
                        "turnLeft" => westplay_shared::FLOAT_TURN_LEFT,
                        "turnRight" => westplay_shared::FLOAT_TURN_RIGHT,
                        "tiltUp" => westplay_shared::FLOAT_TILT_UP,
                        "tiltDown" => westplay_shared::FLOAT_TILT_DOWN,
                        "rollLeft" => westplay_shared::FLOAT_ROLL_LEFT,
                        "rollRight" => westplay_shared::FLOAT_ROLL_RIGHT,
                        "reset" => westplay_shared::FLOAT_RESET,
                        "bigger" => westplay_shared::FLOAT_BIGGER,
                        "smaller" => westplay_shared::FLOAT_SMALLER,
                        "panel" => westplay_shared::FLOAT_PANEL,
                        // The cab's ceiling light, through the same presses (the Faróis app).
                        "lightToggle" => westplay_shared::CAB_LIGHT_TOGGLE,
                        "lightForward" => westplay_shared::CAB_LIGHT_FORWARD,
                        "lightBack" => westplay_shared::CAB_LIGHT_BACK,
                        "lightUp" => westplay_shared::CAB_LIGHT_UP,
                        "lightDown" => westplay_shared::CAB_LIGHT_DOWN,
                        "lightLeft" => westplay_shared::CAB_LIGHT_LEFT,
                        "lightRight" => westplay_shared::CAB_LIGHT_RIGHT,
                        "lightBigger" => westplay_shared::CAB_LIGHT_BIGGER,
                        "lightSmaller" => westplay_shared::CAB_LIGHT_SMALLER,
                        "lightBrighter" => westplay_shared::CAB_LIGHT_BRIGHTER,
                        "lightDimmer" => westplay_shared::CAB_LIGHT_DIMMER,
                        "lightColour" => westplay_shared::CAB_LIGHT_COLOUR,
                        "lightReset" => westplay_shared::CAB_LIGHT_RESET,
                        _ => 0,
                    };
                    if press != 0 {
                        // A new count each press (the plugin takes each once), the press in the low byte.
                        let count = (host.float_screen.load(Ordering::Acquire) >> 8).wrapping_add(1) & 0x00ff_ffff;
                        host.float_screen.store((count.max(1) << 8) | press, Ordering::Release);
                    }
                }
                Some(PageMessage::RadioPx { action, value }) => {
                    if let Some(said) = radio_px::press(&action, value) {
                        let _ = webview.post_json(&said);
                    }
                }
                Some(PageMessage::AirHose { action, value }) => {
                    apply_air_hose_action(&action, value);
                }
                Some(PageMessage::JobMarketRefresh { id }) => {
                    if let Some(overtaken) = job_market.ask_refresh(&bridge.bridge().job_market, id, Instant::now()) {
                        let _ = webview.post_json(&overtaken);
                    }
                }
                Some(PageMessage::JobMarketCancel { id }) => {
                    if let Some(overtaken) = job_market.ask_cancel(&bridge.bridge().job_market, id, Instant::now()) {
                        let _ = webview.post_json(&overtaken);
                    }
                }
                Some(PageMessage::JobMarketAccept { id, mode, company_ptr, offer_ptr }) => {
                    match job_market.ask_accept(
                        &bridge.bridge().job_market,
                        id,
                        &mode,
                        &company_ptr,
                        &offer_ptr,
                        Instant::now(),
                    ) {
                        Ok(Some(overtaken)) => {
                            let _ = webview.post_json(&overtaken);
                        }
                        Ok(None) => {}
                        Err(immediate) => {
                            let _ = webview.post_json(&immediate);
                        }
                    }
                }
                Some(PageMessage::JobMarketIcon { id, icon, cargo_id }) => {
                    cargo_icons.ask(id, icon, cargo_id, config.game.get());
                }
                Some(PageMessage::FleetRefresh { id }) => {
                    if let Some(overtaken) = fleet.ask_refresh(&bridge.bridge().fleet, id, Instant::now()) {
                        let _ = webview.post_json(&overtaken);
                    }
                }
                Some(PageMessage::FleetDriveTruck { id, truck_ptr }) => {
                    match fleet.ask_drive_truck(&bridge.bridge().fleet, id, &truck_ptr, Instant::now()) {
                        Ok(Some(overtaken)) => {
                            let _ = webview.post_json(&overtaken);
                        }
                        Ok(None) => {}
                        Err(immediate) => {
                            let _ = webview.post_json(&immediate);
                        }
                    }
                }
                Some(PageMessage::FleetUseTrailer { id, trailer_ptr }) => {
                    match fleet.ask_use_trailer(&bridge.bridge().fleet, id, &trailer_ptr, Instant::now()) {
                        Ok(Some(overtaken)) => {
                            let _ = webview.post_json(&overtaken);
                        }
                        Ok(None) => {}
                        Err(immediate) => {
                            let _ = webview.post_json(&immediate);
                        }
                    }
                }
                Some(PageMessage::FleetStoreTrailer { id }) => {
                    if let Some(overtaken) = fleet.ask_store_trailer(&bridge.bridge().fleet, id, Instant::now()) {
                        let _ = webview.post_json(&overtaken);
                    }
                }
                Some(PageMessage::FleetUpgradeGarage { id, garage_ptr }) => {
                    match fleet.ask_upgrade_garage(&bridge.bridge().fleet, id, &garage_ptr, Instant::now()) {
                        Ok(Some(overtaken)) => {
                            let _ = webview.post_json(&overtaken);
                        }
                        Ok(None) => {}
                        Err(immediate) => {
                            let _ = webview.post_json(&immediate);
                        }
                    }
                }
                Some(PageMessage::PhoneDevice { device }) => {
                    let wanted = if device == "ipad" {
                        (westplay_shared::IPAD_WIDTH, westplay_shared::IPAD_HEIGHT)
                    } else {
                        (westplay_shared::PHONE_WIDTH, westplay_shared::PHONE_HEIGHT)
                    };
                    if wanted != phone_dims {
                        phone_dims = wanted;
                        host.phone_width.store(wanted.0, Ordering::Release);
                        host.phone_height.store(wanted.1, Ordering::Release);
                        if let Some(handset) = &handset {
                            let _ = handset.place(0.0, 0.0, wanted.0, wanted.1);
                        }
                        if let Some(layers) = &phone_layers {
                            let _ = layers.resize(wanted.0, wanted.1);
                        }
                        if let Some(tt) = &tiktok {
                            tt.set_bounds(wanted.0, wanted.1);
                        }
                        handset_pointer = Pointer::new(wanted.0, wanted.1);
                        let interaction = config.settings.get().interaction;
                        let phone_scale = if wanted.0 > westplay_shared::PHONE_WIDTH {
                            HANDSET_SENSITIVITY * 1.35
                        } else {
                            HANDSET_SENSITIVITY
                        };
                        let bp_scale = if handset_backpack { 0.68 } else { 1.0 };
            handset_pointer.set_sensitivity(interaction.sensitivity.get() * phone_scale * bp_scale);
                        if let (Some(built), Some(layers)) = (pipeline.as_mut(), phone_layers.as_ref()) {
                            host.phone_generation.store(0, Ordering::Release);
                            built.phone = None;
                            generation_counter = generation_counter.wrapping_add(1);
                            let generation =
                                ((std::process::id() & 0x00ff_ffff) << 8) | (generation_counter & 0xff);
                            let name = westplay_shared::phone_texture_name(generation);
                            let restarted = (|| -> Result<Capture, Error> {
                                let shared = Arc::new(SharedFrame::new(&built.gpu, wanted.0, wanted.1, &name)?);
                                Ok(Capture::start(
                                    &built.gpu,
                                    &layers.visual()?,
                                    shared,
                                    bridge.clone(),
                                    Published::Phone,
                                )?)
                            })();
                            match restarted {
                                Ok(cap) => {
                                    built.phone = Some(cap);
                                    host.phone_generation.store(generation, Ordering::Release);
                                    log!(
                                        "[handset] device switched to {device} ({}x{}, gen {generation})",
                                        wanted.0,
                                        wanted.1
                                    );
                                }
                                Err(e) => log!("[handset] failed to resize capture to {device}: {e}"),
                            }
                        }
                    }
                }
                Some(PageMessage::MirrorCamera { x, y, width, height }) => {
                    let rect = mirror_rect(x, y, width, height);
                    for (slot, value) in host.mirror_rect.iter().zip(rect) {
                        slot.store(value, Ordering::Release);
                    }
                    // The videos' pictures lie under the page, where the camera is seen through it: put away while
                    // it shows (owner 2026-11-18: with YouTube playing, only the guide lines), their sound plays on.
                    let covered = rect[2] > 0;
                    if let Some(player) = &youtube {
                        let _ = player.set_cab_covered(&stage, phone_layers.as_ref(), covered);
                    }
                    if let Some(music) = &youtube_music {
                        let _ = music.cover(covered);
                    }
                }
                Some(PageMessage::CursorLight { light }) => cursor.set_light(light, Instant::now()),
                Some(PageMessage::TruckCommand { command, down }) => {
                    truck_commands.press(&command, down, Instant::now());
                    // The player's own suspension press: the suspension by itself waits.
                    if down && command.contains("susp") {
                        auto_suspension.manual(Instant::now());
                    }
                    // The player's own headlight switch press: pause auto-headlights for 60 s.
                    if down && matches!(command.as_str(), "light" | "lightoff" | "lightpark" | "lighton") {
                        auto_lights.note_manual(Instant::now());
                    }
                }
                Some(PageMessage::HeadlightsFlash) => {
                    auto_lights.trigger_double_flash(Instant::now());
                }
                Some(PageMessage::GearHud {
                    enabled,
                    corner,
                    size,
                    on_foot,
                    show_rpm,
                    offset_x,
                    offset_y,
                    scale_pct,
                    opacity_pct,
                    g29_rpm_leds,
                }) => {
                    let mut settings = config.settings.get();
                    if let Some(on) = enabled {
                        settings.gear_hud.enabled = on;
                    }
                    if let Some(c) = corner {
                        settings.gear_hud.corner = c;
                    }
                    if let Some(sz) = size {
                        settings.gear_hud.size = sz;
                    }
                    if let Some(on) = on_foot {
                        settings.gear_hud.on_foot = on;
                    }
                    if let Some(on) = show_rpm {
                        settings.gear_hud.show_rpm = on;
                    }
                    if let Some(v) = offset_x {
                        settings.gear_hud.offset_x = v;
                    }
                    if let Some(v) = offset_y {
                        settings.gear_hud.offset_y = v;
                    }
                    if let Some(v) = scale_pct {
                        settings.gear_hud.scale_pct = v;
                    }
                    if let Some(v) = opacity_pct {
                        settings.gear_hud.opacity_pct = v;
                    }
                    if let Some(on) = g29_rpm_leds {
                        settings.gear_hud.g29_rpm_leds = on;
                    }
                    settings.gear_hud = settings.gear_hud.sanitized();
                    bridge.bridge().host.gear_hud.store(settings.gear_hud.pack(), Ordering::Release);
                    if settings != config.settings.get() {
                        config.settings.set(settings.clone());
                        (config.on_settings)(&settings);
                        log!("[handset] gear hud: {:?}", settings.gear_hud);
                    }
                }
                Some(PageMessage::NeedsConfig { patch }) => {
                    let mut settings = config.settings.get();
                    match settings.needs.patched(&patch) {
                        Some(next) if next != settings.needs => {
                            settings.needs = next;
                            config.settings.set(settings.clone());
                            (config.on_settings)(&settings);
                        }
                        Some(_) => {}
                        None => log!("[needs] not a change known: {patch}"),
                    }
                }
                Some(PageMessage::NeedsHad { item }) => {
                    if needs.had(&item) {
                        log!("[needs] had {item}");
                    }
                }
                Some(PageMessage::NeedsFill) => needs.fill(),
                Some(message @ (PageMessage::ShopKey { key } | PageMessage::PumpKey { key } | PageMessage::HotelKey { key })) => {
                    let marks = match message {
                        PageMessage::PumpKey { .. } => Keybind::Pump,
                        PageMessage::HotelKey { .. } => Keybind::Hotel,
                        _ => Keybind::Shop,
                    };
                    let mut settings = config.settings.get();
                    if let Some(keybinds) = settings.keybinds.with_letter(marks, key) {
                        settings.keybinds = keybinds;
                        config.settings.set(settings.clone());
                        (config.on_settings)(&settings);
                        log!("[needs] the key for {marks:?}: {key:#x}");
                    }
                }
                Some(PageMessage::Headlights {
                    auto_lights: auto_on,
                    drl,
                    low_color,
                    high_color,
                    intensity,
                    range,
                    angle,
                    pitch,
                    high_intensity,
                    high_range,
                    high_angle,
                    high_pitch,
                }) => {
                    let mut settings = config.settings.get();
                    let prev = settings.headlights;
                    if let Some(on) = auto_on {
                        settings.headlights.auto_lights = on;
                    }
                    if let Some(mode) = drl {
                        settings.headlights.drl = mode;
                    }
                    if let Some(c) = low_color {
                        settings.headlights.beam.low_color = c;
                    }
                    if let Some(c) = high_color {
                        settings.headlights.beam.high_color = c;
                    }
                    if let Some(v) = intensity {
                        settings.headlights.beam.intensity = v;
                    }
                    if let Some(v) = range {
                        settings.headlights.beam.range = v;
                    }
                    if let Some(v) = angle {
                        settings.headlights.beam.angle = v;
                    }
                    if let Some(v) = pitch {
                        settings.headlights.beam.pitch = v;
                    }
                    if let Some(v) = high_intensity {
                        settings.headlights.beam.high_intensity = v;
                    }
                    if let Some(v) = high_range {
                        settings.headlights.beam.high_range = v;
                    }
                    if let Some(v) = high_angle {
                        settings.headlights.beam.high_angle = v;
                    }
                    if let Some(v) = high_pitch {
                        settings.headlights.beam.high_pitch = v;
                    }
                    settings.headlights.beam = settings.headlights.beam.sanitized();
                    let b = settings.headlights.beam;
                    bridge.bridge().host.headlight_beam.store(
                        westplay_shared::pack_headlight_beam(
                            b.low_color.code(),
                            b.intensity,
                            b.range,
                            b.angle,
                            b.pitch,
                        ),
                        Ordering::Release,
                    );
                    bridge.bridge().host.headlight_high_beam.store(
                        westplay_shared::pack_headlight_beam(
                            b.high_color.code(),
                            b.high_intensity,
                            b.high_range,
                            b.high_angle,
                            b.high_pitch,
                        ),
                        Ordering::Release,
                    );
                    if settings.headlights != prev {
                        config.settings.set(settings.clone());
                        (config.on_settings)(&settings);
                        log!("[handset] headlights updated: {:?}", settings.headlights);
                    }
                }
                Some(PageMessage::VolumeShown { volume }) => {
                    let _ =
                        webview.post_json(&format!(r#"{{"type":"volumeShown","volume":{}}}"#, volume.clamp(0.0, 1.0)));
                }
                Some(PageMessage::Equalizer { equalizer: curve, custom }) => {
                    let sound = settings::SoundSettings { equalizer: curve.clamped(), custom };
                    equalizer = sound.playing();
                    let mut settings = config.settings.get();
                    if settings.sound != sound {
                        settings.sound = sound;
                        config.settings.set(settings.clone());
                        (config.on_settings)(&settings);
                    }
                }
                Some(PageMessage::Wallpaper { id }) => {
                    let mut settings = config.settings.get();
                    if settings.look.wallpaper.as_deref() != Some(id.as_str()) && id.len() <= 300 {
                        settings.look.wallpaper = Some(id);
                        config.settings.set(settings.clone());
                        (config.on_settings)(&settings);
                    }
                }
                Some(PageMessage::Youtube { command }) => {
                    if command == youtube::Command::Close {
                        if let Some(closing) = youtube.take() {
                            closing.close(&stage, phone_layers.as_ref());
                        }
                        youtube_message = None;
                        let _ = webview.post_json(&youtube::state_message(None));
                    } else if youtube.is_none() && matches!(command, youtube::Command::Hide) {
                        // Nothing to hide: YouTube isn't running (a page reloading says it anyway).
                    } else if let Some(player) = start_youtube(&mut youtube, &stage, &config) {
                        match &command {
                            youtube::Command::Show { x, y, width, height, crop } => {
                                let _ = player.cab_show(
                                    &stage,
                                    phone_layers.as_ref(),
                                    *x,
                                    *y,
                                    *width,
                                    *height,
                                    *crop,
                                );
                            }
                            youtube::Command::Hide => {
                                let _ = player.cab_hide(&stage, phone_layers.as_ref());
                            }
                            _ => {
                                let _ = player.command(&command);
                                // YouTube Music shares the sign-in: its page again, signed out.
                                if command == youtube::Command::SignOut
                                    && let Some(music) = &youtube_music
                                {
                                    let _ = music.reload();
                                }
                            }
                        }
                    }
                }
                Some(PageMessage::Spotify { command }) => {
                    if spotify.is_none() && matches!(command, spotify::Command::Pause) {
                        // Nothing to pause: Spotify isn't running.
                    } else if let Some(player) = start_spotify(&mut spotify, &stage, &config) {
                        let _ = player.command(&command);
                    }
                }
                Some(PageMessage::AppleMusic { command }) => {
                    if apple_music.is_none() && matches!(command, apple_music::Command::Pause) {
                        // Nothing to pause: Apple Music isn't running.
                    } else if let Some(player) = start_apple_music(&mut apple_music, &stage, &config) {
                        let _ = player.command(&command);
                    }
                }
                Some(PageMessage::YoutubeMusic { command }) => {
                    if youtube_music.is_none() && matches!(command, youtube_music::Command::Pause) {
                        // Nothing to pause: YouTube Music isn't running.
                    } else if let Some(player) = start_youtube_music(&mut youtube_music, &stage, &config) {
                        let _ = player.command(&command);
                        // YouTube shares the sign-in: its page again, signed out.
                        if command == youtube_music::Command::SignOut
                            && let Some(youtube) = &youtube
                        {
                            let _ = youtube.reload();
                        }
                    }
                }
                Some(PageMessage::Typing { selection }) => {
                    if selection != 0 {
                        handset_typing = false;
                    }
                    bridge.bridge().typing.selection.store(selection, Ordering::Release);
                }
                Some(PageMessage::Routes { id, node }) => {
                    let to = u64::from_str_radix(&node, 16).unwrap_or(0);
                    match (&map_shown.0, &last_telemetry) {
                        (Some(folder), Some(t)) => {
                            planner.ask(id, &maps_dir, folder, (t.x as f32, t.z as f32, t.heading), to)
                        }
                        _ => {
                            let _ = webview.post_json(
                                &serde_json::json!({ "type": "routes", "id": id, "routes": [] }).to_string(),
                            );
                        }
                    }
                }
                Some(PageMessage::Route { id, action, node }) => {
                    let node = node.as_deref().and_then(|node| u64::from_str_radix(node, 16).ok()).unwrap_or(0);
                    let block = &bridge.bridge().route;
                    following = None;
                    if let Some(overtaken) = route_changes.ask(block, id, action.into(), node, &[], Instant::now()) {
                        let _ = webview.post_json(&overtaken);
                    }
                }
                Some(PageMessage::Detours { id, nodes }) => {
                    // The trip's end: the last map node of the game's route.
                    let end = route_uids.as_ref().and_then(|uids| uids.iter().rev().find(|&&uid| uid != 0).copied());
                    let stops = nodes.iter().map(|node| u64::from_str_radix(node, 16).unwrap_or(0)).collect();
                    if let (Some(folder), Some(t), Some(end)) = (&map_shown.0, &last_telemetry, end) {
                        planner.ask_detours(id, &maps_dir, folder, (t.x as f32, t.z as f32, t.heading), end, stops);
                    }
                }
                Some(PageMessage::JobRoute { id, ends }) => {
                    let asked =
                        map_shown.0.as_ref().is_some_and(|folder| planner.ask_job(id, &maps_dir, folder, ends));
                    if !asked {
                        let _ = webview.post_json(&planner::job_message(id, None, &ends));
                    }
                }
                Some(PageMessage::Follow { id, index }) => {
                    let picked = planner.last.as_ref().filter(|last| last.id == id).and_then(|last| {
                        Some((
                            last.routes.get(index)?.clone(),
                            last.roads.get(index)?.clone(),
                            last.positions.get(index)?.clone(),
                        ))
                    });
                    match picked {
                        Some((picked, roads, positions)) if picked.len() > 1 => {
                            let end = picked[picked.len() - 1];
                            let block = &bridge.bridge().route;
                            let _ = route_changes.ask(
                                block,
                                id | FOLLOWING,
                                westplay_shared::RouteAction::Follow,
                                end,
                                &[],
                                Instant::now(),
                            );
                            let handover = handover::Handover::new(picked, roads, &positions);
                            // The last hand-over's waypoints go as this one sets the game's (without them).
                            held_vias.clear();
                            following =
                                Some(Following { id, handover, positions, asked: route_number, answered: None });
                        }
                        _ => {
                            let _ = webview.post_json(&followed_message(id, false, "unexpected"));
                        }
                    }
                }
                None => {}
            }
        }
        if let Some(routes) = planner.answer() {
            let _ = webview.post_json(&routes);
        }
        if let Some(job_route) = planner.job_route() {
            let _ = webview.post_json(&job_route);
        }
        if let Some(detours) = planner.detours() {
            let _ = webview.post_json(&detours);
        }
        if let Some(answer) = route_changes.answer(&bridge.bridge().route, Instant::now()) {
            let reply: serde_json::Value = serde_json::from_str(&answer).unwrap_or_default();
            let id = reply["id"].as_u64().unwrap_or(0) as u32;
            if id & FOLLOWING == 0 {
                let _ = webview.post_json(&answer);
            } else if let Some(follow) = following.as_mut().filter(|follow| follow.id == id & !FOLLOWING) {
                // Handing a route over: once the game has it, its new route is compared (below).
                match reply["answer"].as_str() {
                    Some("done") => follow.answered = Some((Instant::now(), follow.asked)),
                    other => {
                        let _ = webview.post_json(&followed_message(follow.id, false, other.unwrap_or("noAnswer")));
                        following = None;
                    }
                }
            }
        }
        if let Some(msg) = job_market.poll(
            &bridge.bridge().job_market,
            &maps_dir,
            map_shown.0.as_deref(),
            config.game.get().as_deref(),
            None,
            last_telemetry.map(|t| [t.x, t.z]),
            Instant::now(),
        ) {
            let _ = webview.post_json(&msg);
        }
        if let Some(msg) = bank_rpc.poll(&bridge.bridge().bank, &mut wallet, Instant::now()) {
            let _ = webview.post_json(&wallet.message());
            let _ = webview.post_json(&msg);
        }
        if let Some(msg) = fleet.poll(&bridge.bridge().fleet, &maps_dir, map_shown.0.as_deref(), Instant::now()) {
            if wallet.poll_live_bank(&bridge.bridge().bank) {
                let _ = webview.post_json(&wallet.message());
            }
            let _ = webview.post_json(&msg);
        }
        for icon_msg in cargo_icons.poll_all() {
            let _ = webview.post_json(&icon_msg);
        }
        // The game's route after handing one over: follows the one picked, or is held to it by another
        // waypoint, or the game won't (handover.rs).
        if let Some(follow) = following.as_mut()
            && let Some((since, before)) = follow.answered
        {
            if route_number != before
                && let Some(game) = &route_uids
            {
                let step = follow.handover.read(game);
                let picked = follow.handover.picked();
                let end = picked[picked.len() - 1];
                let block = &bridge.bridge().route;
                match step {
                    handover::Step::Follows => {
                        log!("route handed over: the game follows it ({} waypoints)", follow.handover.handed().len());
                        let _ = webview.post_json(&followed_message(follow.id, true, "done"));
                        // Its waypoints stay in the game's route: never the player's stops.
                        held_vias = follow.handover.handed().to_vec();
                        let stops = stops_message(route_number, route_uids.as_deref(), &route_waypoints, &held_vias);
                        let _ = webview.post_json(&stops);
                        route_stops_message = Some(stops);
                        following = None;
                    }
                    handover::Step::GivesUp => {
                        log!("route handed over: the game takes its own way");
                        held_vias.clear();
                        // Its own way, with none of the waypoints that tried to hold it (owner 2026-10-21: they
                        // were left in the game).
                        if !follow.handover.handed().is_empty() {
                            let _ = route_changes.ask(
                                block,
                                follow.id | FOLLOWING,
                                westplay_shared::RouteAction::Follow,
                                end,
                                &[],
                                Instant::now(),
                            );
                        }
                        let _ = webview.post_json(&followed_message(follow.id, false, "ownWay"));
                        following = None;
                    }
                    step => {
                        match step {
                            handover::Step::Hold { parts, via } => {
                                // Where the game leaves the route picked, and where the waypoint holds it: a route
                                // of ours the game won't take is looked into from these (owner 2026-10-21).
                                let at = |index: usize| follow.positions.get(index).copied().unwrap_or_default();
                                let (left, held) = (at(parts), at(via));
                                log!(
                                    "route handed over: the game leaves the route picked at node {:x} ({:.0}, {:.0}); waypoint at node {:x} ({:.0}, {:.0}), {} in all",
                                    picked[parts],
                                    left[0],
                                    left[1],
                                    picked[via],
                                    held[0],
                                    held[1],
                                    follow.handover.handed().len()
                                );
                            }
                            handover::Step::TryWithout(via) => {
                                log!(
                                    "route handed over: the game follows it; trying without the waypoint at node {via:x}"
                                );
                            }
                            handover::Step::PutBack => {
                                log!(
                                    "route handed over: that waypoint is needed; the ones that held the game handed back"
                                )
                            }
                            handover::Step::Follows | handover::Step::GivesUp => {}
                        }
                        let vias = follow.handover.handed();
                        let _ = route_changes.ask(
                            block,
                            follow.id | FOLLOWING,
                            westplay_shared::RouteAction::Follow,
                            end,
                            vias,
                            Instant::now(),
                        );
                        follow.asked = route_number;
                        follow.answered = None;
                    }
                }
            } else if since.elapsed() >= Duration::from_secs(6) {
                // The game took it, but its route can't be read in a game run as administrator: said so.
                let answer = if game_elevated { "elevated" } else { "noAnswer" };
                let _ = webview.post_json(&followed_message(follow.id, false, answer));
                following = None;
            }
        }

        // How YouTube's player plays, for the page; its WebView failing closes it (the page opens it again).
        if let Some(player) = &youtube {
            if player.failed() || players_closing {
                if players_closing {
                    log!("[youtube] closed with the game");
                } else {
                    log!("[youtube] its browser failed: closed, the page opens it again");
                }
                if let Some(line) = youtube_log.heard(None) {
                    log!("{line}");
                }
                if let Some(failed) = youtube.take() {
                    failed.close(&stage, phone_layers.as_ref());
                }
                youtube_message = None;
                let _ = webview.post_json(&youtube::state_message(None));
            } else {
                // Every answer, and how the player plays now.
                let mut state = None;
                for report in player.take_reports() {
                    match report {
                        youtube::Report::Spectrum(bars) => {
                            let _ = webview.post_json(&speakers::spectrum_message(&bars));
                        }
                        youtube::Report::Answer(answer) => {
                            let _ = webview.post_json(&youtube::answer_message(&answer));
                        }
                        youtube::Report::Account(account) => {
                            let message = youtube::account_message(&account);
                            let _ = webview.post_json(&message);
                            youtube_account_message = Some(message);
                            if status.youtube_signed_in != Some(account.signed_in) {
                                status.youtube_signed_in = Some(account.signed_in);
                                (config.on_status)(&status);
                            }
                        }
                        youtube::Report::SignInWindow(open) => {
                            let _ = webview.post_json(&youtube::sign_in_message(open));
                            youtube_window_open = open;
                            status.youtube_signing_in = youtube_window_open || youtube_confirming;
                            (config.on_status)(&status);
                        }
                        youtube::Report::Confirming(confirming) => {
                            // Signed in in YouTube's window: YouTube Music (the same sign-in) loads again too.
                            if confirming && let Some(music) = &youtube_music {
                                let _ = music.reload();
                            }
                            youtube_confirming = confirming;
                            status.youtube_signing_in = youtube_window_open || youtube_confirming;
                            (config.on_status)(&status);
                        }
                        youtube::Report::State(latest) => {
                            let heard = youtube_heard(&latest);
                            let loading = heard.doing == play_log::Doing::Loading;
                            if let Some(line) = youtube_log.heard(Some(heard)) {
                                log!("{line}");
                            }
                            // Still loading a while after it began: why not yet, as the page reads it.
                            if youtube_stuck.heard(latest.video.as_deref(), loading, Instant::now()) {
                                let video = latest.video.as_deref().unwrap_or("?");
                                let why =
                                    latest.diag.as_ref().map_or("nothing read".to_owned(), |diag| diag.to_string());
                                log!(
                                    "[youtube] {video} still loading after {} s: {why}",
                                    play_log::STUCK_AFTER.as_secs()
                                );
                            }
                            if youtube_was_playing && latest.state == 3 {
                                let video = latest.video.as_deref().unwrap_or("?");
                                log!("[youtube] {video} stopped to buffer at {:.1} s", latest.time);
                            }
                            youtube_was_playing = latest.state == 1;
                            // Playing with its picture not over the whole page (players, 2026-10-27: the next
                            // video small in the top left): what the page has, once a video and look.
                            if let Some(picture) = &latest.picture {
                                let seen = (latest.video.clone(), picture.clone());
                                if youtube_picture.as_ref() != Some(&seen) {
                                    let video = latest.video.as_deref().unwrap_or("?");
                                    log!("[youtube] {video}'s picture isn't over the whole page: {picture}");
                                    youtube_picture = Some(seen);
                                }
                            }
                            state = Some(latest);
                        }
                    }
                }
                if let Some(state) = state {
                    let message = youtube::state_message(Some(&state));
                    let _ = webview.post_json(&message);
                    youtube_message = Some(message);
                }
            }
        }

        // What Spotify's page says (signed in, playing) and its sign-in window, for the page; its WebView
        // failing closes it (the page opens it again).
        if let Some(player) = &spotify {
            if player.failed() || players_closing {
                if players_closing {
                    log!("[spotify] closed with the game");
                } else {
                    log!("[spotify] its browser failed: closed, the page opens it again");
                }
                if let Some(line) = spotify_log.heard(None) {
                    log!("{line}");
                }
                if let Some(failed) = spotify.take() {
                    failed.close(&stage);
                }
                spotify_state = None;
                spotify_playback = None;
                status.spotify_signed_in = None;
                status.spotify_signing_in = false;
                spotify_confirming = false;
                (config.on_status)(&status);
                let _ = webview.post_json(&spotify::state_message(None, false));
                let _ = webview.post_json(&spotify::playback_message(None));
            } else {
                let mut state_changed = false;
                for report in player.take_reports() {
                    match report {
                        spotify::Report::Spectrum(bars) => {
                            let _ = webview.post_json(&speakers::spectrum_message(&bars));
                        }
                        spotify::Report::State(state) => {
                            if status.spotify_signed_in != Some(state.signed_in) {
                                status.spotify_signed_in = Some(state.signed_in);
                                (config.on_status)(&status);
                            }
                            spotify_state = Some(state);
                            state_changed = true;
                        }
                        spotify::Report::SignInWindow(open) => {
                            spotify_signing_in = open;
                            status.spotify_signing_in = spotify_signing_in || spotify_confirming;
                            (config.on_status)(&status);
                            state_changed = true;
                        }
                        spotify::Report::Confirming(confirming) => {
                            spotify_confirming = confirming;
                            status.spotify_signing_in = spotify_signing_in || spotify_confirming;
                            (config.on_status)(&status);
                        }
                        // Answers and what plays go straight on to the page (never logged).
                        spotify::Report::Answer(answer) => {
                            let _ = webview.post_json(&spotify::answer_message(&answer));
                        }
                        spotify::Report::Timing(timing) => log!("{}", timing.line()),
                        spotify::Report::Playback(playback) => {
                            // What plays on the account's other devices (a phone) isn't this player's.
                            let here = playback.as_deref().filter(|playback| playback.here != Some(false));
                            let heard = here.map(|playback| play_log::Heard {
                                doing: if playback.playing {
                                    play_log::Doing::Playing
                                } else {
                                    play_log::Doing::Paused
                                },
                                track: playback.track.as_ref().map(|track| track.uri.as_str()),
                                position: playback.position,
                            });
                            if let Some(line) = spotify_log.heard(heard) {
                                log!("{line}");
                            }
                            let message = spotify::playback_message(playback.as_deref());
                            let _ = webview.post_json(&message);
                            spotify_playback = Some(message);
                        }
                    }
                }
                if state_changed {
                    let _ = webview.post_json(&spotify::state_message(spotify_state.as_ref(), spotify_signing_in));
                }
            }
        }

        // What Apple Music's page says, and its sign-in window, for the page; its WebView failing closes it.
        if let Some(player) = &apple_music {
            if player.failed() || players_closing {
                if players_closing {
                    log!("[apple music] closed with the game");
                } else {
                    log!("[apple music] its browser failed: closed, the page opens it again");
                }
                if let Some(line) = apple_music_log.heard(None) {
                    log!("{line}");
                }
                if let Some(failed) = apple_music.take() {
                    failed.close(&stage);
                }
                apple_music_state = None;
                apple_music_playback = None;
                (apple_music_window_open, apple_music_confirming) = (false, false);
                status.apple_music_signed_in = None;
                status.apple_music_signing_in = false;
                (config.on_status)(&status);
                let _ = webview.post_json(&apple_music::state_message(None, false));
                let _ = webview.post_json(&apple_music::playback_message(None));
            } else {
                let mut state_changed = false;
                for report in player.take_reports() {
                    match report {
                        apple_music::Report::Spectrum(bars) => {
                            let _ = webview.post_json(&speakers::spectrum_message(&bars));
                        }
                        apple_music::Report::State(state) => {
                            if status.apple_music_signed_in != Some(state.signed_in) {
                                status.apple_music_signed_in = Some(state.signed_in);
                                (config.on_status)(&status);
                            }
                            apple_music_state = Some(state);
                            state_changed = true;
                        }
                        apple_music::Report::SignInWindow(open) => {
                            apple_music_window_open = open;
                            state_changed = true;
                        }
                        // The cab shows it signing in until the page here says it's signed in (not signed out
                        // for a moment as it loads again).
                        apple_music::Report::Confirming(confirming) => {
                            apple_music_confirming = confirming;
                            state_changed = true;
                        }
                        // Answers and what plays go straight on to the page (never logged).
                        apple_music::Report::Answer(answer) => {
                            let _ = webview.post_json(&apple_music::answer_message(&answer));
                        }
                        // Times only (never what played): for the log.
                        apple_music::Report::Timing(timing) => log!("{}", timing.line()),
                        apple_music::Report::Playback(playback) => {
                            let heard = playback.as_deref().map(|playback| play_log::Heard {
                                doing: play_log::doing(playback.loading, playback.playing),
                                track: playback.track.as_ref().map(|track| track.id.as_str()),
                                position: playback.position,
                            });
                            if let Some(line) = apple_music_log.heard(heard) {
                                log!("{line}");
                            }
                            let message = apple_music::playback_message(playback.as_deref());
                            let _ = webview.post_json(&message);
                            apple_music_playback = Some(message);
                        }
                    }
                }
                if state_changed {
                    let signing_in = apple_music_window_open || apple_music_confirming;
                    if status.apple_music_signing_in != signing_in {
                        status.apple_music_signing_in = signing_in;
                        (config.on_status)(&status);
                    }
                    let message = apple_music::state_message(apple_music_state.as_ref(), signing_in);
                    let _ = webview.post_json(&message);
                }
            }
        }

        // What YouTube Music's page says, and its sign-in window, for the page; its WebView failing closes it.
        if let Some(player) = &youtube_music {
            if player.failed() || players_closing {
                if players_closing {
                    log!("[youtube music] closed with the game");
                } else {
                    log!("[youtube music] its browser failed: closed, the page opens it again");
                }
                if let Some(line) = youtube_music_log.heard(None) {
                    log!("{line}");
                }
                if let Some(failed) = youtube_music.take() {
                    failed.close(&stage);
                }
                youtube_music_state = None;
                youtube_music_playback = None;
                (youtube_music_window_open, youtube_music_confirming) = (false, false);
                let _ = webview.post_json(&youtube_music::state_message(None, false));
                let _ = webview.post_json(&youtube_music::playback_message(None));
            } else {
                let mut state_changed = false;
                for report in player.take_reports() {
                    match report {
                        youtube_music::Report::Spectrum(bars) => {
                            let _ = webview.post_json(&speakers::spectrum_message(&bars));
                        }
                        youtube_music::Report::State(state) => {
                            // One sign-in for both: the companion hears it as YouTube's.
                            if status.youtube_signed_in != Some(state.signed_in) {
                                status.youtube_signed_in = Some(state.signed_in);
                                (config.on_status)(&status);
                            }
                            youtube_music_state = Some(state);
                            state_changed = true;
                        }
                        youtube_music::Report::SignInWindow(open) => {
                            youtube_music_window_open = open;
                            state_changed = true;
                        }
                        // The cab shows it signing in until the page here says it's signed in; YouTube (the same
                        // sign-in) loads again too.
                        youtube_music::Report::Confirming(confirming) => {
                            if confirming && let Some(youtube) = &youtube {
                                let _ = youtube.reload();
                            }
                            youtube_music_confirming = confirming;
                            state_changed = true;
                        }
                        // Answers and what plays go straight on to the page (never logged).
                        youtube_music::Report::Answer(answer) => {
                            let _ = webview.post_json(&youtube_music::answer_message(&answer));
                        }
                        // Times only (never what played): for the log.
                        youtube_music::Report::Timing(timing) => log!("{}", timing.line()),
                        youtube_music::Report::Playback(playback) => {
                            let heard = playback.as_deref().map(|playback| play_log::Heard {
                                doing: play_log::doing(playback.loading, playback.playing),
                                track: Some(playback.track.video.as_str()),
                                position: playback.position,
                            });
                            if let Some(line) = youtube_music_log.heard(heard) {
                                log!("{line}");
                            }
                            let message = youtube_music::playback_message(playback.as_deref());
                            let _ = webview.post_json(&message);
                            youtube_music_playback = Some(message);
                        }
                    }
                }
                if state_changed {
                    let signing_in = youtube_music_window_open || youtube_music_confirming;
                    let message = youtube_music::state_message(youtube_music_state.as_ref(), signing_in);
                    let _ = webview.post_json(&message);
                }
            }
        }

        // What TikTok's page says, its sign-in window, and the player's LIVE, for the phone and the companion; its
        // WebView failing closes it.
        if let Some(app) = &tiktok {
            if app.failed() || players_closing {
                if players_closing {
                    log!("[tiktok] closed with the game");
                } else {
                    log!("[tiktok] its browser failed: closed, the phone opens it again");
                }
                if let (Some(failed), Some(layers)) = (tiktok.take(), &phone_layers) {
                    failed.close(layers);
                }
                tiktok_state = None;
                (tiktok_window_open, tiktok_confirming) = (false, false);
                status.tiktok_signed_in = None;
                status.tiktok_signing_in = false;
                (config.on_status)(&status);
                if let Some(handset) = &handset {
                    let _ = handset.post_json(&tiktok::state_message(None, false, false));
                }
            } else {
                let mut state_changed = false;
                for report in app.take_reports(&stage) {
                    match report {
                        tiktok::Report::State(state) => {
                            if status.tiktok_signed_in != Some(state.signed_in) {
                                status.tiktok_signed_in = Some(state.signed_in);
                                (config.on_status)(&status);
                                log!("[tiktok] signed {}", if state.signed_in { "in" } else { "out" });
                            }
                            tiktok_state = Some(state);
                            state_changed = true;
                        }
                        tiktok::Report::SignInWindow(open) => {
                            tiktok_window_open = open;
                            state_changed = true;
                        }
                        tiktok::Report::Confirming(confirming) => {
                            tiktok_confirming = confirming;
                            state_changed = true;
                        }
                        tiktok::Report::Live(_) => state_changed = true,
                        tiktok::Report::Typing(_) => {}
                        // A follow, a gift: on the phone, its top showing for it while it's put away. Never
                        // logged (who did what on the player's LIVE is theirs).
                        tiktok::Report::Event(event) => notify_phone!(&tiktok::notification_message(&event)),
                    }
                }
                if state_changed {
                    let signing_in = tiktok_window_open || tiktok_confirming;
                    if status.tiktok_signing_in != signing_in {
                        status.tiktok_signing_in = signing_in;
                        (config.on_status)(&status);
                    }
                    if let Some(handset) = &handset {
                        let message = tiktok::state_message(tiktok_state.as_ref(), signing_in, app.live());
                        let _ = handset.post_json(&message);
                    }
                }
            }
        }

        // What the player typed on their own keyboard, and whether it types (the plugin decides: the truck
        // standing still, a field selected then).
        let typing_block = &bridge.bridge().typing;
        // Keep YouTube's phone/cab visual mirroring synced with every phone show/hide/resize transition.
        if let Some(player) = &youtube {
            let _ = player.set_phone_state(&stage, phone_layers.as_ref(), phone_dims, handset_shown && !handset_backpack);
        }
        // The cab told whether YouTube is active on the phone (so truck ignition off doesn't pause phone playback).
        let on_handset = youtube.as_ref().is_some_and(youtube::YouTube::showing_on_phone);
        if youtube_on_handset_told != Some(on_handset) {
            youtube_on_handset_told = Some(on_handset);
            let _ = webview.post_json(&serde_json::json!({ "type": "youtubeHandset", "on": on_handset }).to_string());
        }
        if handset_typing && !handset_shown {
            handset_typing = false;
            typing_block.selection.store(0, Ordering::Release);
        }
        let typed: Vec<u32> = std::iter::from_fn(|| typing_block.keys.pop()).collect();
        if let Some(message) = typing::typed_message(&typed, typing::clipboard_text) {
            // Into TikTok's field while it has the keyboard, else the handset's if selected, else the cab's page's.
            match tiktok.as_ref().filter(|app| app.typing()) {
                Some(app) => drop(app.typed(&message)),
                None if handset_typing => {
                    if let Some(handset) = &handset {
                        let _ = handset.post_json(&message);
                    }
                }
                None => drop(webview.post_json(&message)),
            }
        }
        // A field of TikTok's page selected: the plugin's keys type (a number of its own, no page's selection).
        let types = tiktok.as_ref().is_some_and(tiktok::TikTok::typing);
        if types != tiktok_typing {
            tiktok_typing = types;
            typing_block.selection.store(if types { TIKTOK_SELECTION } else { 0 }, Ordering::Release);
        }
        let state = westplay_shared::TypingState::from_code(typing_block.state.load(Ordering::Acquire));
        if typing_state != Some(state) {
            typing_state = Some(state);
            let message = typing::state_message(state);
            let _ = webview.post_json(&message);
            if let Some(handset) = &handset {
                let _ = handset.post_json(&message);
            }
        }

        // YouTube's, Apple Music's, YouTube Music's and Spotify's sound from the truck's own speakers, heard from the
        // driver's head (as last told, every 50 ms); muffled with the camera outside the cab, seen on every pass (as
        // quick as the game's cut).
        if let (Some(truck), Some(telemetry)) = (&last_truck, &last_telemetry) {
            let plugin = &bridge.bridge().plugin;
            // The cab drawn: WestPlay's screen, or the cab's mark (the tablet's left out as the player looks away).
            let cab_drawn = camera::drawn_frame(
                plugin.screen_frame.load(Ordering::Acquire),
                plugin.cab_frame.load(Ordering::Acquire),
            );
            let game_frame = plugin.heartbeat.load(Ordering::Acquire);
            let (electrics, paused) = (telemetry.electric_enabled, telemetry.paused);
            let effective_electrics = electrics;
            // On foot (the plugin's Modo Personagem) or camera physically far from the driver's head (> 1.4 m):
            // outside the cab, even if a floating screen or through-window draw stamped `cab_frame`/`screen_frame`.
            let on_foot = plugin.on_foot.load(Ordering::Acquire) == 1;
            let on_foot_changed = on_foot != last_on_foot;
            if on_foot_changed {
                last_on_foot = on_foot;
                let msg = serde_json::json!({ "type": "onFoot", "on": on_foot }).to_string();
                if let Some(handset) = &handset {
                    let _ = handset.post_json(&msg);
                }
            }
            // Auto-close the Backpack overlay when:
            // - entering the game menu (`paused`),
            // - entering or exiting the truck (`on_foot_changed`),
            // - running on foot (`on_foot` + Shift held).
            if handset_backpack {
                let running_on_foot = on_foot
                    && unsafe {
                        windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(0x10) < 0
                    };
                if paused || on_foot_changed || running_on_foot {
                    handset_backpack = false;
                    handset_shown = false;
                    backpack_reveal = None;
                    if let Some(handset) = &handset {
                        let _ = handset.post_json(r#"{"type":"backpackOverlay","open":false}"#);
                        let _ = handset.show(false);
                    }
                    host.phone_shown.store(0, Ordering::Release);
                    log!(
                        "[handset] Mochila auto-closed (paused={}, on_foot_changed={}, running={})",
                        paused,
                        on_foot_changed,
                        running_on_foot
                    );
                }
            }
            // From the seat sat on (the passenger's, in a wide cab, is further than that from the wheel).
            let seat = plugin.seat_offset.each_ref().map(|v| f32::from_bits(v.load(Ordering::Acquire)));
            let far_from_head = telemetry.camera_known.then(|| camera::Camera::is_far_from_head(telemetry, seat));
            let outside =
                camera.outside_or_far(truck.id.as_str(), cab_drawn, game_frame, effective_electrics, paused, far_from_head, Instant::now())
                    || on_foot;
            if outside != was_outside {
                was_outside = outside;
                log!("camera: {} the cab", if outside { "outside" } else { "in" });
            }
            // The game's menu gone while it's still paused: the music back as its still picture shows.
            let gone = menu.update(paused, camera::drawn(cab_drawn, game_frame), outside);
            if gone != menu_gone {
                menu_gone = gone;
                if gone {
                    log!("the game's menu has gone, the game about to run again");
                }
                let _ = webview.post_json(&serde_json::json!({ "type": "menuGone", "gone": gone }).to_string());
            }
            let distance = camera::Camera::distance(telemetry, outside).unwrap_or(0.0) as f32;
            let (win_l, win_r) =
                westplay_shared::unpack_windows_open(plugin.windows_open.load(Ordering::Acquire)).unwrap_or((0.0, 0.0));
            let window_open = if outside {
                camera::effective_window_open(win_l, win_r, camera::Camera::local_x(telemetry))
            } else {
                0.0
            };
            let turn = game_settings.camera().steering_turn(telemetry.steering);
            // Heard from the seat sat on (another seat moves the eyes and ears: owner 2026-12-11).
            let in_seat = speakers::Head::of(telemetry).turned(turn).moved(seat);
            // Outside, heard from the camera, facing where the player looks on foot (the plugin's, a world heading
            // in radians), or else the truck: the music from the cab's side as the camera turns.
            let look = on_foot.then(|| {
                let world = f32::from_bits(plugin.look_heading.load(Ordering::Acquire));
                world / std::f32::consts::TAU - telemetry.heading
            });
            let head = outside
                .then(|| camera::Camera::in_cab(telemetry))
                .flatten()
                .and_then(|at| speakers::Head::outside(at.map(|v| v as f32), look))
                .unwrap_or(in_seat);
            // The truck's speakers: its parts' for a truck whose speakers come with them (none until they're
            // found), else its own.
            let own_speakers = match &part_speakers {
                Some(found) if found.truck == *truck => found.speakers.as_deref(),
                _ if speakers::by_parts(truck.id.as_str()) => None,
                _ => speakers::in_truck(truck.id.as_str()),
            };
            // Placing the speakers in the cab itself (the cab's Settings › Sound): started with the player's own, or
            // else the truck's (or, none known, a pair and a sub around the head); each change played at once, kept
            // a moment after; kept and ended as the player finishes, the page asks or the truck changes.
            let truck_id = truck.id.as_str();
            let now = Instant::now();
            let mut keep = |list: &[cab_layout::CabSpeaker], truck_id: &str| {
                let mut settings = config.settings.get();
                settings.cab_speakers.set(truck_id, Some(list));
                config.settings.set(settings.clone());
                (config.on_settings)(&settings);
            };
            if let Some(p) = placing.as_mut() {
                let said = p.take(&bridge.bridge().plugin, now);
                let finish = said == cab_placing::Said::Done || p.truck != truck_id || placing_wanted == Some(false);
                if finish || p.due(now) {
                    keep(&p.list, &p.truck);
                }
                if finish && let Some(p) = placing.take() {
                    log!("speakers: placed in the cab ({} of them, {})", p.list.len(), p.truck);
                    p.stop(&bridge.bridge().host);
                    let _ = webview.post_json(r#"{"type":"placingSpeakers","on":false}"#);
                    cab_told = now - Duration::from_secs(10);
                }
            }
            if placing_wanted.take() == Some(true) && placing.is_none() {
                let list = config.settings.get().cab_speakers.of(truck_id).unwrap_or_else(|| match own_speakers {
                    Some(own) => cab_layout::from_speakers(own),
                    None => cab_layout::starter(truck.head),
                });
                placing_session = cab_placing::next_session(placing_session);
                log!("speakers: placing in the cab ({} of them, {truck_id})", list.len());
                placing = Some(cab_placing::Placing::start(&bridge.bridge().host, placing_session, truck_id, list));
                let _ = webview.post_json(r#"{"type":"placingSpeakers","on":true}"#);
                cab_told = now - Duration::from_secs(10);
            }
            // The player's own, as placed: in place of the truck's.
            let generation = config.settings.generation();
            if placed_speakers.as_ref().is_none_or(|(g, id, _)| *g != generation || id != truck_id) {
                let placed = config.settings.get().cab_speakers.of(truck_id).map(|list| cab_layout::to_speakers(&list));
                placed_speakers = Some((generation, truck_id.to_owned(), placed));
            }
            let placing_now = placing.as_ref().map(|p| cab_layout::to_speakers(&p.list));
            // None known (a truck just bought isn't in the save until the game saves it, so its parts' speakers
            // aren't found; a truck no speakers are known for): a pair and a sub around the head, as placing starts
            // with, not the page's plain stereo (owner 2026-12-20: in a new truck the music came "as if on the
            // iPad", back only after opening the speakers' placing).
            let starter = own_speakers.is_none().then(|| cab_layout::to_speakers(&cab_layout::starter(truck.head)));
            let truck_speakers = match (&placing_now, &placed_speakers) {
                (Some(now), _) => Some(now.as_slice()),
                (None, Some((_, _, Some(placed)))) => Some(placed.as_slice()),
                _ => own_speakers.or(starter.as_deref()),
            };
            // What the Launcher's "Som da cabine" shows, twice a second at most.
            if now.saturating_duration_since(cab_told) >= Duration::from_millis(500) {
                cab_told = now;
                let cab = Some(cab_layout::CabStatus {
                    truck_id: cab_layout::key(truck_id).to_owned(),
                    truck_name: format!("{} {}", truck.brand.as_str(), truck.name.as_str()).trim().to_owned(),
                    head: truck.head,
                    own: own_speakers.map_or_else(|| cab_layout::starter(truck.head), cab_layout::from_speakers),
                    known: own_speakers.is_some(),
                    placed: placing
                        .as_ref()
                        .map(|p| p.list.clone())
                        .or_else(|| config.settings.get().cab_speakers.of(truck_id)),
                    placing: placing.is_some(),
                });
                if status.cab != cab {
                    status.cab = cab;
                    (config.on_status)(&status);
                }
            }
            // When audio output is routed to the phone/iPad (`Device`), play clean stereo directly without truck
            // speaker spatialization or outside-cab muffling (so YouTube & music work cleanly in Modo Personagem).
            // In the hotel room it comes from beside the computer's monitor.
            let computer = (plugin.computer.load(Ordering::Acquire) == 1).then(|| {
                let [x, y, z, heading] = plugin.computer_ears.each_ref().map(|v| f32::from_bits(v.load(Ordering::Relaxed)));
                speakers::Head { x, y, z, heading, pitch: 0.0, outside: false }
            });
            let computer = computer.filter(speakers::Head::is_sound);
            let head = computer.unwrap_or(head);
            let by_monitor = computer.map(|_| cab_layout::to_speakers(&cab_layout::beside_monitor()));
            let (eff_speakers, eff_outside, eff_distance, eff_window_open) =
                if audio_output == settings::AudioOutput::Device {
                    (None, false, 0.0, 0.0)
                } else if by_monitor.is_some() {
                    (by_monitor.as_deref(), false, 0.0, 0.0)
                } else {
                    (truck_speakers, outside, distance, window_open)
                };
            if let Some(player) = &youtube {
                let _ = player.cab(eff_speakers, head, eff_outside, eff_distance, eff_window_open, equalizer, spectrum);
            }
            if let Some(player) = &apple_music {
                let _ = player.cab(eff_speakers, head, eff_outside, eff_distance, eff_window_open, equalizer, spectrum);
            }
            if let Some(player) = &youtube_music {
                let _ = player.cab(eff_speakers, head, eff_outside, eff_distance, eff_window_open, equalizer, spectrum);
            }
            if let Some(player) = &spotify {
                let _ = player.cab(eff_speakers, head, eff_outside, eff_distance, eff_window_open, equalizer, spectrum);
            }
        }

        // TruckersMP's players around the player, as the plugin last wrote them: to the page as they change (each
        // game frame's), at most 30 times a second; none when the game isn't under TruckersMP.
        let probes = westplay_shared::probes::effective(bridge.bridge().host.probes.load(Ordering::Acquire));
        // On in the Launcher's Multijogador screen, or by the admin's probe.
        // Only with the game running and not under TruckersMP: a game that closed badly leaves "in a session" as the
        // last word of its log, and the search would go on without it.
        let multiplayer = (multiplayer_on || probes & westplay_shared::probes::Probe::Multiplayer.bit() != 0)
            && game_running
            && !truckersmp;
        if multiplayer && !multiplayer_was {
            // On again: the session read anew (the follower tells only what changes).
            convoy = convoy::Follower::ets2();
            // With the player's Steam name already: a log with nothing of the session changes nothing, and they were
            // "Jogador 676" to the others (owner 2026-12-27).
            session = convoy.as_ref().map(|c| c.roster().clone()).unwrap_or_default();
        }
        multiplayer_was = multiplayer;
        // In a Convoy, by the game's own telemetry: 0 now and then as the two clocks meet, so held a while.
        if !multiplayer {
            convoy_clock = None;
        } else if let Some((clock, offset)) = last_telemetry.as_ref().and_then(|t| {
            let offset = t.multiplayer_time_offset;
            Some((convoy::clock(t.game_time, offset, session.cut)?, offset))
        }) {
            if convoy_clock.is_none() {
                log!(
                    "multijogador: relógio da sessão {clock} (diferença {offset}, log do jogo {})",
                    if session.cut { "cheio" } else { "inteiro" }
                );
            }
            convoy_clock = Some((clock, Instant::now()));
        } else if convoy_clock.is_some_and(|(_, at)| at.elapsed() > Duration::from_secs(30)) {
            convoy_clock = None;
        }
        if multiplayer {
            // Where the player is for the others (and hears them from): the camera, else the truck; facing as the
            // camera does on foot, else as the truck and the head in it.
            let plugin = &bridge.bridge().plugin;
            net.here(last_telemetry.as_ref().map(|t| {
                let pos = if t.camera_known {
                    [f64::from(t.camera_x), f64::from(t.camera_y), f64::from(t.camera_z)]
                } else {
                    [t.x, t.y, t.z]
                };
                let heading = if plugin.on_foot.load(Ordering::Acquire) == 1 {
                    f64::from(f32::from_bits(plugin.look_heading.load(Ordering::Acquire)))
                } else {
                    f64::from(t.heading + t.head_heading) * std::f64::consts::TAU
                };
                let walker = plugin.walker.read().filter(|w| w.on_foot == 1);
                let ground = walker.map_or([t.x, t.y, t.z], |w| w.feet);
                mp::Here { pos, heading, ground, walker }
            }));
        } else {
            net.want(mp::Wanted::default());
        }
        // Who's speaking, for the plugin's voice card (none while the multiplayer is off).
        let mut talkers = if multiplayer { net.talkers() } else { westplay_shared::Talkers::default() };
        // And who connected or left, a few seconds each; held while the game is in a menu or loading.
        let asked = mp::AGAIN.load(Ordering::Relaxed);
        if asked != asked_again {
            asked_again = asked;
            notices.again();
        }
        if !multiplayer {
            notice = notices.tick(Instant::now(), false, &[]);
        } else if last_telemetry.as_ref().is_some_and(|t| !t.paused) {
            let (phase, people) = mp::room_status();
            let linked: Vec<String> = people.into_iter().map(|p| p.name).collect();
            notice = notices.tick(Instant::now(), phase != "fora", &linked);
        }
        if let Some((kind, name)) = &notice {
            talkers.set_notice(*kind, name);
        }
        if host.talkers.read() != Some(talkers) {
            host.talkers.write(&talkers);
        }
        // The other players on foot, for the plugin to put their people in the game.
        let avatars = if multiplayer { net.avatars() } else { westplay_shared::Avatars::default() };
        if host.avatars.read() != Some(avatars) {
            host.avatars.write(&avatars);
        }
        // The stores and hotels marked: the player's to the others, theirs to the plugin.
        net.marked(bridge.bridge().plugin.marked.read().unwrap_or_default());
        let friends = if multiplayer { net.friends_marked() } else { westplay_shared::Marked::default() };
        if host.friends_marked.read() != Some(friends) {
            host.friends_marked.write(&friends);
        }
        if multiplayer
            && let Some(roster) = convoy.as_mut().and_then(convoy::Follower::poll)
        {
            session = roster.clone();
            let names: Vec<String> = roster.players.iter().map(|(id, name)| format!("{id} {name}")).collect();
            log!(
                "multijogador: na sessão={}, eu={:?} (meu número: {:?}), {} jogador(es): {}",
                roster.joined,
                roster.me,
                roster.my_id(),
                names.len(),
                names.join(" | ")
            );
        }
        if multiplayer && last_wanted.elapsed() >= Duration::from_millis(500) {
            last_wanted = Instant::now();
            let fake = probes & westplay_shared::probes::Probe::FakePlayer.bit() != 0;
            net.want(mp::Wanted {
                me: session.name_in(multiplayer_room.is_some(), convoy_clock.is_some()),
                fake: session.players.values().next().cloned().filter(|_| fake && session.joined),
                session: session.players.values().cloned().collect(),
                blind: session.cut || !session.joined,
                clock: convoy_clock.map(|(clock, _)| clock),
                room: multiplayer_room.clone(),
                web: probes & westplay_shared::probes::Probe::WebPath.bit() != 0,
            });
        }
        if last_nearby_post.elapsed() >= NEARBY_POST_EVERY {
            last_nearby_post = Instant::now();
            let nearby = if truckersmp { bridge.bridge().plugin.nearby.read() } else { None };
            let frame = nearby.as_ref().map(|nearby| nearby.frame).filter(|&frame| frame != 0);
            if frame != nearby_sent {
                nearby_sent = frame;
                let _ = webview.post_json(&nearby_message(nearby.as_ref().filter(|_| frame.is_some())));
            }
        }

        // In reverse, the reversing camera follows the truck: telemetry as often as the screen shows frames. The
        // dashboard's gear as well as the engine's: stopped with an automatic gearbox, the engine's is neutral though
        // reverse is chosen (as the page's `inReverse`, cabin/reversing/shown.ts).
        let reversing =
            last_telemetry.as_ref().is_some_and(|telemetry| telemetry.displayed_gear < 0 || telemetry.gear < 0);
        let telemetry_every = Duration::from_millis(if reversing { TELEMETRY_REVERSING_MS } else { TELEMETRY_MS });
        if last_telemetry_post.elapsed() >= telemetry_every {
            last_telemetry_post = Instant::now();
            let plugin = &bridge.bridge().plugin;
            // Whether the truck stands at a fuel pump (refuelling by hand) or at a gas station / garage / workshop (WAP wash).
            let mut at_wash_site = false;
            let mut at_company = false;
            if let Some(telemetry) = plugin.telemetry.read() {
                let at = pumps::told(map_pumps.as_deref(), [telemetry.x, telemetry.z]);
                bridge.bridge().host.at_pump.store(at, Ordering::Release);
                at_wash_site = at == 1 || pumps::at_wash_site(&map_wash_sites, [telemetry.x, telemetry.z]);
                at_company = pumps::near_company(&map_companies, [telemetry.x, telemetry.z]);
            }
            // Keep 3D dirt & bodywork rain-drops config synced to plugin, and forward live state to phone/iPad.
            let rain_pct = last_weather.as_ref().and_then(|w| w.wetness).map_or(0, u32::from).min(100);
            let active_rain_pct: u8 = last_weather.as_ref().map_or(0, |w| {
                let wet = w.wetness.unwrap_or(0).min(100);
                if w.now == weather::Sky::Rain { wet.max(65) } else { wet }
            });
            let dirt_cfg = (dirt_intensity & 0x7)
                | (u32::from(dirt_simulate_station) << 3)
                | (u32::from(dirt_show_pieces) << 18)
                | (u32::from(at_company) << 19)
                | (u32::from(at_wash_site) << 4)
                | ((rain_pct & 0xFF) << 8)
                | (u32::from(last_weather.as_ref().is_some_and(|w| w.now == weather::Sky::Rain)) << 17)
                | (1 << 16);
            bridge.bridge().host.dirt_config.store(dirt_cfg, Ordering::Release);
            // The dirt's pace per situation and the mud after the rain, as the chosen preset (or Personalizado) has them.
            let (dirt_steps, dirt_mud_after) =
                settings::dirt_in_force(dirt_intensity as u8, &config.settings.get().dirt_custom);
            let [rates_a, rates_b] = westplay_shared::dirt_rates::pack(dirt_steps);
            bridge.bridge().host.dirt_rates[0].store(rates_a, Ordering::Release);
            bridge.bridge().host.dirt_rates[1].store(rates_b, Ordering::Release);
            bridge
                .bridge()
                .host
                .dirt_mud_after
                .store(westplay_shared::dirt_rates::pack_mud_after(dirt_mud_after), Ordering::Release);
            bridge.bridge().host.rain_drops_config.store(
                westplay_shared::pack_rain_drops_config(
                    rain_drops_intensity as u8,
                    rain_drops_test,
                    active_rain_pct,
                    config.settings.get().rain_drops_dry_s,
                ),
                Ordering::Release,
            );
            // Sync live Gear HUD settings to plugin (`HostBlock::gear_hud`) and forward live gearbox snapshot to phone.
            bridge.bridge().host.gear_hud.store(config.settings.get().gear_hud.pack(), Ordering::Release);
            {
                let settings = config.settings.get();
                let (block, now) = (bridge.bridge(), Instant::now());
                let slept = block.plugin.slept.load(Ordering::Acquire);
                let sleeping_now = block.plugin.computer.load(Ordering::Acquire) == 2;
                let sleep_began = sleeping_now && !hotel_sleeping;
                hotel_sleeping = sleeping_now;
                if sleep_began || slept > slept_seen {
                    if let Some(player) = &youtube {
                        let _ = player.command(&youtube::Command::Pause);
                    }
                    if let Some(player) = &spotify {
                        let _ = player.command(&spotify::Command::Pause);
                    }
                    if let Some(player) = &apple_music {
                        let _ = player.command(&apple_music::Command::Pause);
                    }
                    if let Some(player) = &youtube_music {
                        let _ = player.command(&youtube_music::Command::Pause);
                    }
                    if let Some(app) = &tiktok {
                        let _ = app.out(false);
                    }
                    log!("[needs] paused active media for sleep");
                }
                // (A count started again: another run of the game.)
                if slept > slept_seen {
                    needs.slept();
                    log!("[needs] slept on the bed");
                }
                slept_seen = slept;
                let relieved = block.plugin.relieved.load(Ordering::Acquire);
                if relieved > relieved_seen {
                    needs.relieved(relieved - relieved_seen);
                }
                relieved_seen = relieved;
                let washed = block.plugin.washed.load(Ordering::Acquire);
                if washed > washed_seen {
                    needs.washed();
                    log!("[needs] a shower at the shop");
                }
                washed_seen = washed;
                if let Some(t) = &last_telemetry {
                    let doing = block.plugin.walker.read().map_or(0, |w| if w.on_foot == 1 { w.doing } else { 0 });
                    let moment = needs::Moment {
                        game_time: t.game_time,
                        paused: t.paused,
                        speed: t.speed,
                        sitting: westplay_shared::gesture_in(doing) == Some(8),
                        wear: t.wear.iter().sum(),
                    };
                    needs.tick(now, moment, &settings.needs);
                }
                needs.keep(now);
                block.host.needs_look.store(settings.needs.look().pack(), Ordering::Release);
                block.host.needs_now.store(needs.word(&settings.needs), Ordering::Release);
                block.host.needs_had.store(needs.had_word(), Ordering::Release);
                let keys = [settings.keybinds.needs, settings.keybinds.shop, settings.keybinds.pump, settings.keybinds.hotel].map(|key| {
                    (key.key.virtual_key(), key.with_interaction_key.then(|| settings.interaction.key.virtual_key()))
                });
                let quick = westplay_shared::Keybind::QUICK.map(|keybind| {
                    let (key, held) = westplay_shared::keybind_of(settings.keybinds.bridge_values()[keybind as usize]).unwrap_or_default();
                    // (Shift.)
                    (key, held.then_some(0x10))
                });
                // (The hotel, while it's being tried: how long the room is theirs still, the game's minutes.)
                let until = block.plugin.hotel_until.load(Ordering::Acquire);
                let left = last_telemetry.as_ref().map_or(0, |t| until.saturating_sub(t.game_time));
                let tried = westplay_shared::probes::effective(block.host.probes.load(Ordering::Acquire)) & westplay_shared::probes::Probe::Hotel.bit() != 0;
                let hotel = tried.then_some(left);
                if let Some(message) = needs.message(now, keys, quick, hotel) {
                    let _ = webview.post_json(&message);
                }
            }
            let gb_raw = bridge.bridge().plugin.gearbox_state.load(Ordering::Acquire);
            if gb_raw != last_gearbox_raw
                && let Some(gb) = westplay_shared::unpack_gearbox_state(gb_raw)
            {
                last_gearbox_raw = gb_raw;
                if gb.rpm_limit_100 > 0 {
                    last_rpm_limit = f32::from(gb.rpm_limit_100) * 100.0;
                }
                let shifter_word = match gb.shifter {
                    westplay_shared::ShifterKind::Arcade => "arcade",
                    westplay_shared::ShifterKind::Automatic => "automatic",
                    westplay_shared::ShifterKind::Sequential => "sequential",
                    westplay_shared::ShifterKind::HShifter => "hshifter",
                };
                let msg = serde_json::json!({
                    "type": "gearbox",
                    "shifter": shifter_word,
                    "forwardGears": gb.forward_gears,
                    "reverseGears": gb.reverse_gears,
                    "hasRange": gb.has_range,
                    "rangeHigh": gb.range_high,
                    "hasSplit": gb.has_split,
                    "splitHigh": gb.split_high,
                    "crawler": gb.crawler,
                    "slot": gb.slot,
                    "rpmLimit": u32::from(gb.rpm_limit_100) * 100,
                });
                let _ = webview.post_json(&msg.to_string());
            }
            let hl = config.settings.get().headlights.beam.sanitized();
            bridge.bridge().host.headlight_beam.store(
                westplay_shared::pack_headlight_beam(
                    hl.low_color.code(),
                    hl.intensity,
                    hl.range,
                    hl.angle,
                    hl.pitch,
                ),
                Ordering::Release,
            );
            bridge.bridge().host.headlight_high_beam.store(
                westplay_shared::pack_headlight_beam(
                    hl.high_color.code(),
                    hl.high_intensity,
                    hl.high_range,
                    hl.high_angle,
                    hl.high_pitch,
                ),
                Ordering::Release,
            );
            let dirt_raw = plugin.dirt_state.load(Ordering::Acquire);
            if dirt_raw != last_dirt_packed {
                last_dirt_packed = dirt_raw;
                let truck_pct = dirt_raw & 0xFF;
                let trailer_pct = (dirt_raw >> 8) & 0xFF;
                let at_station = (dirt_raw & (1 << 16)) != 0;
                let washing = (dirt_raw & (1 << 17)) != 0;
                let wet_pct = ((dirt_raw >> 24) & 0xFF).min(100);
                let custom = config.settings.get().dirt_custom;
                let (steps, mud_after) = settings::dirt_in_force(dirt_intensity as u8, &custom);
                let msg = serde_json::json!({
                    "type": "dirt",
                    "truckPct": truck_pct,
                    "trailerPct": trailer_pct,
                    "atStation": at_station,
                    "washing": washing,
                    "intensity": dirt_intensity,
                    "simulateStation": dirt_simulate_station,
                    "showPieces": dirt_show_pieces,
                    "rainIntensity": rain_drops_intensity,
                    "rainTest": rain_drops_test,
                    // Seconds the drops take to dry after the rain, as the plugin uses them (45 unless chosen).
                    "rainDryS": westplay_shared::rain_drops_dry_s(config.settings.get().rain_drops_dry_s),
                    "wetPct": wet_pct,
                    // The sliders: the pace in force per situation (the preset's or Personalizado's), and
                    // Personalizado's own, kept while a preset is chosen.
                    "rates": settings::DirtCustom::from_steps(steps, mud_after),
                    "custom": custom,
                });
                let json = msg.to_string();
                let _ = webview.post_json(&json);
            }
            // A write the game never finished (it crashed in the middle) reads as nothing: nothing to send. A
            // game that closed leaves its last telemetry behind: not sent (a page reloading would power on).
            if game_running
                && let Some(telemetry) = plugin.telemetry.read()
                && (last_telemetry != Some(telemetry) || computer_told != (plugin.computer.load(Ordering::Acquire) == 1))
            {
                last_telemetry = Some(telemetry);
                computer_told = plugin.computer.load(Ordering::Acquire) == 1;
                // The hotel room's computer is on whatever the truck's key.
                let mut shown = telemetry;
                shown.electric_enabled |= computer_told;
                let message = serde_json::json!({ "type": "telemetry", "data": shown });
                let _ = webview.post_json(&message.to_string());
            }
            if let Some(truck) = plugin.truck.read()
                && last_truck != Some(truck)
            {
                if truck != TruckInfo::default() {
                    startup::mark("host: truck sent to the page");
                }
                last_truck = Some(truck);
                player_watch.truck(truck);
                let message = serde_json::json!({ "type": "truck", "data": truck });
                let _ = webview.post_json(&message.to_string());
            }
            if let Some(job) = plugin.job.read()
                && last_job != Some(job)
            {
                last_job = Some(job);
                let message = serde_json::json!({ "type": "job", "data": job });
                let _ = webview.post_json(&message.to_string());
            }
            // The game's news for the phone (alerts.rs): the truck's damage, its fuel, the rest, the job.
            if game_running && let Some(telemetry) = last_telemetry {
                let truck = last_truck.map(|truck| truck.id.as_str().to_owned()).unwrap_or_default();
                for alert in alert_watch.tick(&telemetry, last_job.as_ref(), &truck, Instant::now()) {
                    if alert_filter.allows(&alert) {
                        notify_phone!(&alert.message());
                    }
                }
            }
            let layout = plugin.screen_layout.load(Ordering::Acquire);
            if last_layout != Some(layout) {
                last_layout = Some(layout);
                // The page in the shape the game shows it in on this screen (none drawn yet: as it was), before
                // the page hears of the screen and lays itself out for it.
                if let Some(index) = (layout as usize).checked_sub(1) {
                    let height = page_height_on(index);
                    if height != page_height {
                        page_height = height;
                        log!("the page laid out {}x{height}, shown in the {}-row frame", config.width, config.height);
                        let _ = stage.set_page_height(height);
                        let _ = webview.place(0.0, 0.0, config.width, height);
                        pointer.set_size(config.width, height);
                    }
                }
                let _ = webview.post_json(&screen_message(layout));
            }
        }

        // Logitech G29 RPM shift-indicator LEDs (updates only when the 5-bit LED mask changes).
        {
            let g29_on = config.settings.get().gear_hud.g29_rpm_leds;
            let (active, rpm) = match last_telemetry {
                Some(t) if game_running && !t.paused && t.engine_enabled => (true, t.engine_rpm),
                _ => (false, 0.0),
            };
            g29_leds.update(g29_on, active, rpm, last_rpm_limit, Instant::now());
        }

        std::thread::sleep(Duration::from_millis(1));
    }

    host.frame_generation.store(0, Ordering::Release);
    host.phone_generation.store(0, Ordering::Release);
    host.phone_shown.store(0, Ordering::Release);
    host.note_done.store(0, Ordering::Release);
    for slot in &host.mirror_rect {
        slot.store(0, Ordering::Release);
    }
    host.fuel_paid.store(0, Ordering::Release);
    host.truck_commands.store(0, Ordering::Release);
    host.wheel_active.store(0, Ordering::Release);
    host.screen_enabled.store(0, Ordering::Release);
    host.pid.store(0, Ordering::Release);
    drop(pipeline);
    if browser_gone {
        return Err(Box::new(BrowserGone));
    }
    if gpu_changed {
        return Err(Box::new(graphics::GpuChanged));
    }
    Ok(())
}

/// Applies a live 3D Air Hose (Mangueira de Ar) configuration action from the in-game phone app
/// by updating `Documents\MaxDevMod\ets2\mangueira-ar.txt` (and `ats` if present), which the
/// D3D11 plugin hot-reloads every ~150 ms.
fn apply_air_hose_action(action: &str, value: Option<f64>) {
    // The real Documents folder (OneDrive moves it), the one the plugin reads (`log::documents_dir`).
    let Some(documents) = westplay_setup::places::documents()
        .or_else(|| std::env::var_os("USERPROFILE").map(|home| PathBuf::from(home).join("Documents")))
    else {
        return;
    };
    let root = documents.join("MaxDevMod");
    let mut dirs = Vec::new();
    for sub in ["ets2", "ats"] {
        let d = root.join(sub);
        if d.is_dir() {
            dirs.push(d);
        }
    }
    if dirs.is_empty() {
        let ets2 = root.join("ets2");
        let _ = std::fs::create_dir_all(&ets2);
        dirs.push(ets2);
    }

    let mut on = false;
    let mut show_hud = true;
    let mut base = [0.34f32, -0.44, -0.52];
    let mut gun = [0.18f32, -0.34, -0.50];
    let mut gun_yaw = 0.0f32;
    let mut gun_pitch = 0.0f32;
    let mut scale = 1.0f32;
    let mut flip = false;
    let mut key_grab = 0x45i32;
    let mut key_blow = 0x01i32;
    let mut key_aim = 0x02i32;
    let mut key_edit = 0x78i32;
    let mut key_toggle = 0x79i32;
    let mut listen: &str = "none";
    // The plugin's own (whether each stands against the panel, the truck...), kept as they are.
    let mut kept: Vec<(String, String)> = Vec::new();

    if let Some(text) = dirs.iter().find_map(|d| std::fs::read_to_string(d.join("mangueira-ar.txt")).ok()) {
        for line in text.lines() {
            if let Some((k, v)) = line.split_once('=') {
                let v = v.trim();
                match k.trim() {
                    "on" => on = v != "0" && v != "false",
                    "show_hud" => show_hud = v != "0" && v != "false",
                    "base_x" | "x" => { if let Ok(n) = v.parse() { base[0] = n; } }
                    "base_y" | "y" => { if let Ok(n) = v.parse() { base[1] = n; } }
                    "base_z" | "z" => { if let Ok(n) = v.parse() { base[2] = n; } }
                    "gun_x" => { if let Ok(n) = v.parse() { gun[0] = n; } }
                    "gun_y" => { if let Ok(n) = v.parse() { gun[1] = n; } }
                    "gun_z" => { if let Ok(n) = v.parse() { gun[2] = n; } }
                    "gun_yaw" => { if let Ok(n) = v.parse() { gun_yaw = n; } }
                    "gun_pitch" => { if let Ok(n) = v.parse() { gun_pitch = n; } }
                    "scale" => { if let Ok(n) = v.parse() { scale = n; } }
                    "flip" => flip = v == "1" || v == "true",
                    "key_grab" => { if let Ok(n) = v.parse() { key_grab = n; } }
                    "key_blow" => { if let Ok(n) = v.parse() { key_blow = n; } }
                    "key_aim" => { if let Ok(n) = v.parse() { key_aim = n; } }
                    "key_edit" => { if let Ok(n) = v.parse() { key_edit = n; } }
                    "key_toggle" => { if let Ok(n) = v.parse() { key_toggle = n; } }
                    "listen" | "edit" => {}
                    other => kept.push((other.to_string(), v.to_string())),
                }
            }
        }
    }

    let set = |kept: &mut Vec<(String, String)>, key: &str, value: &str| {
        kept.retain(|(k, _)| k != key);
        kept.push((key.to_string(), value.to_string()));
    };
    // From before the nozzle looked ahead (the plugin does the same, `air_hose`).
    if !kept.iter().any(|(k, _)| k == "bico") {
        (gun_yaw, gun_pitch) = (-15.0, 0.0);
        for key in ["bico", "base_panel", "gun_panel", "base_ask", "gun_ask"] {
            set(&mut kept, key, "1");
        }
    }

    match action {
        "baseForward" | "baseBack" => set(&mut kept, "base_panel", "0"),
        "gunForward" | "gunBack" => set(&mut kept, "gun_panel", "0"),
        "panel" | "reset" => {
            for key in ["base_panel", "gun_panel", "base_ask", "gun_ask"] {
                set(&mut kept, key, "1");
            }
        }
        "edit" => set(&mut kept, "edit", "1"),
        _ => {}
    }

    let step = 0.03f32;
    match action {
        "panel" | "edit" => {}
        "on" => on = true,
        "off" => on = false,
        "toggle" => on = !on,
        "hudOn" => show_hud = true,
        "hudOff" => show_hud = false,
        "flip" => flip = !flip,
        "baseLeft" => base[0] = (base[0] - step).clamp(-1.8, 2.6),
        "baseRight" => base[0] = (base[0] + step).clamp(-1.8, 2.6),
        "baseUp" => base[1] = (base[1] + step).clamp(-1.6, 1.0),
        "baseDown" => base[1] = (base[1] - step).clamp(-1.6, 1.0),
        "baseForward" => base[2] = (base[2] - step).clamp(-2.2, 1.0),
        "baseBack" => base[2] = (base[2] + step).clamp(-2.2, 1.0),
        "gunLeft" => gun[0] = (gun[0] - step).clamp(-1.8, 2.6),
        "gunRight" => gun[0] = (gun[0] + step).clamp(-1.8, 2.6),
        "gunUp" => gun[1] = (gun[1] + step).clamp(-1.6, 1.0),
        "gunDown" => gun[1] = (gun[1] - step).clamp(-1.6, 1.0),
        "gunForward" => gun[2] = (gun[2] - step).clamp(-2.2, 1.0),
        "gunBack" => gun[2] = (gun[2] + step).clamp(-2.2, 1.0),
        "gunYawLeft" => gun_yaw = (gun_yaw - 10.0).clamp(-180.0, 180.0),
        "gunYawRight" => gun_yaw = (gun_yaw + 10.0).clamp(-180.0, 180.0),
        "gunPitchUp" => gun_pitch = (gun_pitch + 8.0).clamp(-85.0, 85.0),
        "gunPitchDown" => gun_pitch = (gun_pitch - 8.0).clamp(-85.0, 85.0),
        "bigger" => scale = (scale + 0.08).clamp(0.45, 2.0),
        "smaller" => scale = (scale - 0.08).clamp(0.45, 2.0),
        "keyGrab" => { if let Some(vk) = value { key_grab = (vk as i32).max(1); } }
        "keyBlow" => { if let Some(vk) = value { key_blow = (vk as i32).max(1); } }
        "keyAim" => { if let Some(vk) = value { key_aim = (vk as i32).max(1); } }
        "listenGrab" => listen = "grab",
        "listenBlow" => listen = "blow",
        "listenAim" => listen = "aim",
        "listenCancel" => listen = "none",
        "reset" => {
            on = true;
            show_hud = true;
            base = [0.34, -0.44, -0.52];
            gun = [0.18, -0.34, -0.50];
            gun_yaw = -15.0;
            gun_pitch = 0.0;
            scale = 1.0;
            flip = false;
            key_grab = 0x45;
            key_blow = 0x01;
            key_aim = 0x02;
            key_edit = 0x78;
            key_toggle = 0x79;
        }
        _ => return,
    }

    let mut body = format!(
        "on={}\nshow_hud={}\nbase_x={:.3}\nbase_y={:.3}\nbase_z={:.3}\ngun_x={:.3}\ngun_y={:.3}\ngun_z={:.3}\ngun_yaw={:.1}\ngun_pitch={:.1}\nscale={:.2}\nflip={}\nkey_grab={}\nkey_blow={}\nkey_aim={}\nkey_edit={}\nkey_toggle={}\nlisten={}\n",
        if on { 1 } else { 0 },
        if show_hud { 1 } else { 0 },
        base[0], base[1], base[2],
        gun[0], gun[1], gun[2],
        gun_yaw, gun_pitch, scale,
        if flip { 1 } else { 0 },
        key_grab, key_blow, key_aim, key_edit, key_toggle, listen,
    );
    for (key, value) in &kept {
        body.push_str(&format!("{key}={value}\n"));
    }
    for d in dirs {
        let _ = std::fs::write(d.join("mangueira-ar.txt"), &body);
    }
}

/// What's been taken off the shop's shelves, not paid yet.
fn shop_basket(bridge: &westplay_shared::Bridge) -> [u32; westplay_shared::needs::HAD_ITEMS.len()] {
    bridge.plugin.shop_basket.each_ref().map(|count| count.load(Ordering::Acquire))
}

/// What this shop still has of each; `None`: not said.
fn shop_stock(bridge: &westplay_shared::Bridge) -> [Option<u32>; westplay_shared::needs::HAD_ITEMS.len()] {
    bridge.plugin.shop_stock.each_ref().map(|count| count.load(Ordering::Acquire).checked_sub(1))
}

#[cfg(test)]
mod tests {
    use super::{PageMessage, PageRouteAction, parse_page_message, screen_message, settings_message};

    #[test]
    fn a_game_run_normally_isnt_elevated() {
        use windows::Win32::System::Threading::GetCurrentProcessId;
        // GitHub's machines (CI) run everything as administrator: this one runs on a player's PC only.
        if std::env::var_os("CI").is_some() {
            return;
        }
        assert!(!super::is_elevated(0));
        // This test, run as the player runs WestPlay (not as administrator): not elevated.
        // SAFETY: a plain query.
        let this = unsafe { GetCurrentProcessId() };
        assert!(!super::is_elevated(this));
    }

    /// Every process on this PC, elevated or not, for a look by eye (`--ignored --nocapture`): the system's own
    /// services elevated, the player's own programs not.
    #[test]
    #[ignore]
    fn lists_which_processes_are_elevated() {
        use windows::Win32::System::Diagnostics::ToolHelp::{
            CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
        };
        // SAFETY: a snapshot walked with an entry of its size set, as the calls require.
        unsafe {
            let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).unwrap();
            let mut entry = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
            let mut more = Process32FirstW(snapshot, &mut entry).is_ok();
            while more {
                let length = entry.szExeFile.iter().position(|&c| c == 0).unwrap_or(0);
                let name = String::from_utf16_lossy(&entry.szExeFile[..length]);
                println!("{:>6} {:<5} {name}", entry.th32ProcessID, super::is_elevated(entry.th32ProcessID));
                more = Process32NextW(snapshot, &mut entry).is_ok();
            }
        }
    }

    #[test]
    fn the_game_is_told_once_the_page_as_it_is_has_gone_out() {
        let since = std::time::Instant::now();
        let (unveiling, after) = (super::Unveiling { since, pages: 7 }, |ms| since + std::time::Duration::from_millis(ms));
        assert!(!unveiling.done(after(20), 8) && unveiling.done(after(60), 8));
        assert!(!unveiling.done(after(300), 7) && unveiling.done(after(500), 7));
    }

    #[test]
    fn a_window_gone_for_a_moment_is_still_there() {
        let (start, mut since) = (std::time::Instant::now(), None);
        let mut at = |shown, ms| super::still_shown(shown, &mut since, start + std::time::Duration::from_millis(ms));
        assert!(at(true, 0) && at(false, 200) && at(false, 800) && at(true, 1000));
        assert!(at(false, 1200) && at(false, 2000));
        assert!(!at(false, 2200) && !at(false, 2400));
        assert!(at(true, 2600));
    }

    #[test]
    fn the_game_shows_while_its_window_does_in_front_or_not() {
        use windows::Win32::System::Threading::GetCurrentProcessId;
        use windows::Win32::UI::WindowsAndMessaging::{
            CreateWindowExW, DestroyWindow, SW_HIDE, SW_MINIMIZE, SW_SHOWNOACTIVATE, ShowWindow, WINDOW_EX_STYLE,
            WS_OVERLAPPEDWINDOW,
        };
        use windows::core::w;
        // SAFETY: a plain query.
        let this = unsafe { GetCurrentProcessId() };
        // No game: nothing to be away from.
        assert!(super::is_shown(0));
        // No window of its own yet.
        assert!(!super::is_shown(this));
        // SAFETY: a window of this test's own, shown, minimised, hidden and destroyed here.
        unsafe {
            let window = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("STATIC"),
                w!("game"),
                WS_OVERLAPPEDWINDOW,
                0,
                0,
                200,
                100,
                None,
                None,
                None,
                None,
            )
            .unwrap();
            // Shown without being brought to the front: it shows.
            let _ = ShowWindow(window, SW_SHOWNOACTIVATE);
            assert!(super::is_shown(this));
            let _ = ShowWindow(window, SW_MINIMIZE);
            assert!(!super::is_shown(this));
            let _ = ShowWindow(window, SW_HIDE);
            assert!(!super::is_shown(this));
            let _ = DestroyWindow(window);
        }
    }

    #[test]
    fn the_players_stops_are_the_waypoints_but_westplays_and_the_destination() {
        let route = [10, 11, 12, 13, 14, 15];
        // The game's: a stop at 13, WestPlay's own at 11, another stop at 12, the destination at 15, one off
        // the route.
        let message = super::stops_message(Some(7), Some(&route), &[13, 11, 12, 15, 99], &[11]);
        assert_eq!(message, r#"{"id":7,"stops":[2,3],"type":"routeStops"}"#);
        // No route: none.
        assert_eq!(super::stops_message(None, None, &[13], &[]), r#"{"id":null,"stops":[],"type":"routeStops"}"#);
    }

    #[test]
    fn reads_the_pages_messages() {
        assert_eq!(parse_page_message(r#"{"type":"ready"}"#), Some(PageMessage::Ready));
        assert_eq!(
            parse_page_message(r#"{"type":"cameraNudge","action":"back"}"#),
            Some(PageMessage::CameraNudge { action: "back".into() })
        );
        assert_eq!(
            parse_page_message(r#"{"type":"floatScreen","action":"toggle"}"#),
            Some(PageMessage::FloatScreen { action: "toggle".into() })
        );
        assert_eq!(
            parse_page_message(r#"{"type":"mirrorCamera","x":0,"y":0,"width":900.5,"height":720}"#),
            Some(PageMessage::MirrorCamera { x: 0.0, y: 0.0, width: 900.5, height: 720.0 })
        );
        assert_eq!(super::mirror_rect(10.4, -3.0, 900.0, 800.0), [10, 0, 900, 720]);
        assert_eq!(super::mirror_rect(0.0, 0.0, 0.0, 0.0), [0; 4]);
        assert_eq!(parse_page_message(r#"{"type":"walletClear"}"#), Some(PageMessage::WalletClear));
        assert_eq!(
            parse_page_message(r#"{"type":"virtualMirrors","which":"left"}"#),
            Some(PageMessage::VirtualMirrors { which: "left".to_owned() })
        );
        // The PC's own music apps aren't followed (removed 2026-10-17): their controls are no message.
        assert_eq!(parse_page_message(r#"{"type":"media","source":"AppleMusic.exe","action":"playPause"}"#), None);
        assert_eq!(
            parse_page_message(r#"{"type":"startup","stage":"power splash"}"#),
            Some(PageMessage::Startup { stage: "power splash".into() })
        );
        assert_eq!(
            parse_page_message(r#"{"type":"westplay","open":false}"#),
            Some(PageMessage::Westplay { open: false })
        );
        assert_eq!(parse_page_message(r#"{"type":"westplay"}"#), None);
        assert_eq!(
            parse_page_message(r#"{"type":"wallpaper","id":"custom:Dusk"}"#),
            Some(PageMessage::Wallpaper { id: "custom:Dusk".into() })
        );
        assert_eq!(
            parse_page_message(r#"{"type":"truckStrip","strip":"off"}"#),
            Some(PageMessage::TruckStrip { strip: crate::settings::TruckStrip::Off })
        );
        assert_eq!(parse_page_message(r#"{"type":"truckStrip","strip":"sideways"}"#), None);
        assert_eq!(
            parse_page_message(r#"{"type":"equalizer","bass":-3,"mid":0,"treble":2,"custom":true}"#),
            Some(PageMessage::Equalizer {
                equalizer: crate::speakers::Equalizer { bass: -3, mid: 0, treble: 2 },
                custom: true
            })
        );
        // A band not said is flat; one past a byte is no message (one past the range is kept to it as it's set).
        assert_eq!(
            parse_page_message(r#"{"type":"equalizer","bass":4}"#),
            Some(PageMessage::Equalizer {
                equalizer: crate::speakers::Equalizer { bass: 4, mid: 0, treble: 0 },
                custom: false
            })
        );
        assert_eq!(parse_page_message(r#"{"type":"equalizer","bass":400}"#), None);
        assert_eq!(parse_page_message(r#"{"type":"spectrum","on":true}"#), Some(PageMessage::Spectrum { on: true }));
        assert_eq!(
            parse_page_message(r#"{"type":"placeSpeakers","on":true}"#),
            Some(PageMessage::PlaceSpeakers { on: true })
        );
        assert_eq!(
            parse_page_message(r#"{"type":"cursorLight","light":true}"#),
            Some(PageMessage::CursorLight { light: true })
        );
        assert_eq!(
            parse_page_message(r#"{"type":"route","id":3,"action":"addStop","node":"478ef4c4cd160002"}"#),
            Some(PageMessage::Route { id: 3, action: PageRouteAction::AddStop, node: Some("478ef4c4cd160002".into()) })
        );
        assert_eq!(
            parse_page_message(r#"{"type":"route","id":4,"action":"end"}"#),
            Some(PageMessage::Route { id: 4, action: PageRouteAction::End, node: None })
        );
        assert_eq!(parse_page_message(r#"{"type":"route","id":5,"action":"teleport"}"#), None);
        assert_eq!(
            parse_page_message(r#"{"type":"typing","selection":3}"#),
            Some(PageMessage::Typing { selection: 3 })
        );
        assert_eq!(
            parse_page_message(r#"{"type":"youtube","command":{"action":"pause"}}"#),
            Some(PageMessage::Youtube { command: crate::youtube::Command::Pause })
        );
        assert_eq!(parse_page_message(r#"{"type":"other"}"#), None);
        assert_eq!(parse_page_message("not json"), None);
    }

    #[test]
    fn only_one_westplay_claims_the_session() {
        // A name of the test's own (a WestPlay may be running on this PC).
        let name = windows::core::w!(r"Local\MaxDevMod.Instance.Test");
        let first = super::Instance::claim_named(name).expect("the first claims it");
        assert!(super::Instance::claim_named(name).is_none(), "a second must not");
        drop(first);
        assert!(super::Instance::claim_named(name).is_some(), "once let go, it can be claimed again");
    }

    #[test]
    fn tells_the_page_truckersmps_players_around_the_player() {
        use westplay_shared::{Nearby, NearbyPlayer};
        let mut nearby = Nearby { frame: 9, server: 4, local: 113, count: 1, ..Nearby::default() };
        nearby.players[0] = NearbyPlayer { id: 7, heading: 0.25, x: -6175.5, z: 2139.0 };
        assert_eq!(
            super::nearby_message(Some(&nearby)),
            r#"{"local":113,"players":[[7,-6175.5,2139.0,0.25]],"server":4,"type":"nearby"}"#
        );
        assert_eq!(super::nearby_message(None), r#"{"local":null,"players":[],"server":null,"type":"nearby"}"#);
    }

    #[test]
    fn finds_a_module_a_process_has_loaded() {
        use super::has_module;
        let me = std::process::id();
        assert!(has_module(me, &["NTDLL.dll"]));
        assert!(!has_module(me, &["core_ets2mp.dll"]));
        assert!(!has_module(0, &["ntdll.dll"]));
    }

    #[test]
    fn a_game_runs_while_its_process_does() {
        use super::is_running;
        assert!(!is_running(0));
        assert!(is_running(std::process::id()));
        // A game that crashed: its pid left behind, its process ended.
        let mut ended = std::process::Command::new("cmd").args(["/c", "exit"]).spawn().unwrap();
        let pid = ended.id();
        ended.wait().unwrap();
        assert!(!is_running(pid));
    }

    #[test]
    fn a_game_is_alive_while_its_heartbeat_moves() {
        use std::time::{Duration, Instant};
        let start = Instant::now() + Duration::from_secs(60);
        let mut liveness = super::Liveness::default();
        // A heartbeat already there proves nothing (a crashed game leaves it behind).
        assert!(!liveness.update(500, start));
        assert!(!liveness.update(500, start + Duration::from_secs(1)));
        // Moving: alive.
        assert!(liveness.update(560, start + Duration::from_secs(2)));
        assert!(liveness.update(560, start + Duration::from_secs(4)));
        // Standing still past the timeout (the game crashed): gone.
        assert!(!liveness.update(560, start + Duration::from_secs(2) + super::GAME_TIMEOUT));
        // Moving again (a new game): alive.
        assert!(liveness.update(3, start + Duration::from_secs(20)));
    }

    #[test]
    fn passes_the_latest_open_request_on_once() {
        let request = super::OpenRequest::default();
        assert_eq!(request.take(), None);
        request.request(false);
        request.request(true);
        assert_eq!(request.take(), Some(true));
        assert_eq!(request.take(), None);
        request.request(false);
        assert_eq!(request.take(), Some(false));
        assert_eq!(super::westplay_message(true), r#"{"open":true,"type":"westplay"}"#);
    }

    #[test]
    fn passes_on_the_companions_sign_ins_once() {
        use super::{AccountAction, AccountRequests};
        let requests = AccountRequests::default();
        assert_eq!(requests.youtube.take(), None);
        requests.youtube.request(AccountAction::SignOut);
        requests.youtube.request(AccountAction::SignIn);
        requests.spotify.request(AccountAction::Check);
        assert_eq!(requests.youtube.take(), Some(AccountAction::SignIn));
        assert_eq!(requests.youtube.take(), None);
        assert_eq!(requests.spotify.take(), Some(AccountAction::Check));
        assert_eq!(requests.spotify.take(), None);
        // The companion hears whether YouTube is signed in, and nothing more of the account.
        let status = super::Status { youtube_signed_in: Some(true), youtube_signing_in: false, ..Default::default() };
        let json = serde_json::to_value(&status).unwrap();
        assert_eq!((json["youtubeSignedIn"].as_bool(), json["youtubeSigningIn"].as_bool()), (Some(true), Some(false)));
        let status = super::Status { spotify_signed_in: Some(false), spotify_signing_in: true, ..Default::default() };
        let json = serde_json::to_value(&status).unwrap();
        assert_eq!((json["spotifySignedIn"].as_bool(), json["spotifySigningIn"].as_bool()), (Some(false), Some(true)));
        let status =
            super::Status { apple_music_signed_in: Some(true), apple_music_signing_in: true, ..Default::default() };
        let json = serde_json::to_value(&status).unwrap();
        let apple_music = (json["appleMusicSignedIn"].as_bool(), json["appleMusicSigningIn"].as_bool());
        assert_eq!(apple_music, (Some(true), Some(true)));
    }

    #[test]
    fn reports_whether_westplay_is_open_to_the_companion() {
        let status = super::Status { westplay_open: Some(false), ..Default::default() };
        let json = serde_json::to_value(&status).unwrap();
        assert_eq!(json["westplayOpen"], serde_json::json!(false));
        let unknown = serde_json::to_value(super::Status::default()).unwrap();
        assert_eq!(unknown["westplayOpen"], serde_json::Value::Null);
    }

    #[test]
    fn tells_the_page_the_truck_strip_wallpaper_and_icons() {
        let mut settings = crate::settings::Settings::default();
        let mut message: serde_json::Value = serde_json::from_str(&settings_message(&settings)).unwrap();
        // The gear HUD and the headlights, checked apart below (one json! for all would pass the macro's depth).
        let fields = message.as_object_mut().unwrap();
        let gear_hud = fields.remove("gearHud").unwrap();
        assert_eq!(fields.remove("needs").unwrap()["level"], 0);
        let brake_hud_layout = fields.remove("brakeHudLayout").unwrap();
        assert_eq!(
            brake_hud_layout,
            serde_json::json!({ "offsetX": 0, "offsetY": 0, "scalePct": 100, "opacityPct": 100 })
        );
        let headlights = fields.remove("headlights").unwrap();
        assert_eq!(fields.remove("intro"), Some(serde_json::json!("ignicao")));
        assert_eq!(
            message,
            serde_json::json!({
                "type": "settings",
                "truckStrip": "auto",
                "split": "off",
                "screenResolution": "gameDefault",
                "keepScreenOn": false,
                "wallpaper": null,
                "iconSet": null,
                "iconStyle": "auto",
                "equalizer": { "bass": 0, "mid": 0, "treble": 0 },
                "equalizerCustom": false,
                "characterPerson": 0,
                "freightPapers": true,
                "manualCoupling": true,
                "manualRefuel": true,
                "payAttendant": true,
                "virtualMirrors": "right",
                "virtualMirrorsAlways": false,
                "suspensionAutoReset": true,
                "suspensionLowFront": "normal",
                "suspensionDamping": "normal",
                "cursorSize": "normal",
                "suspensionAuto": false,
                "suspensionAutoDelay": 3,
                "suspensionAutoReturn": 7,
                "suspensionAutoBrake": 2,
                "brakeFade": true,
                "brakeFadeLevel": "realistic",
                "brakeSquealVolume": 70,
                "brakeWarningVolume": 70,
                "brakeHud": true,
                "brakeHudCorner": "bottomLeft",
                "brakeHudSize": "small",
                "brakeHudOnFoot": false,
                "brakeSmoke": true,
                "policeInspection": true,
                "brakeAlarm": 360,
                "audioOutput": "cabin",
            })
        );
        assert_eq!(
            gear_hud,
            serde_json::json!({
                "enabled": true, "corner": "bottomRight", "size": "medium", "scalePct": 100, "opacityPct": 88,
                "offsetX": 0, "offsetY": 0, "showRpm": true, "onFoot": false, "g29RpmLeds": false,
            })
        );
        assert_eq!(
            headlights,
            serde_json::json!({
                "autoLights": false,
                "drl": "off",
                "beam": {
                    "lowColor": "original", "highColor": "sameAsLow", "intensity": 100, "highIntensity": 100,
                    "range": 100, "highRange": 100, "angle": 100, "highAngle": 100, "pitch": 0, "highPitch": 0,
                },
            })
        );
        settings.screen.truck_strip = crate::settings::TruckStrip::Off;
        settings.sound.equalizer = crate::speakers::Equalizer { bass: -9, mid: 2, treble: 6 };
        settings.look.wallpaper = Some("custom:Dusk".into());
        settings.look.icon_set = Some("Retro".into());
        let message: serde_json::Value = serde_json::from_str(&settings_message(&settings)).unwrap();
        assert_eq!(message["truckStrip"], "off");
        assert_eq!(message["wallpaper"], "custom:Dusk");
        assert_eq!(message["iconSet"], "Retro");
        // Within the range, whatever the file says.
        assert_eq!(message["equalizer"], serde_json::json!({ "bass": -6, "mid": 2, "treble": 6 }));
        // The curve is kept whichever is chosen; what plays is it, with Custom only.
        assert_eq!(settings.sound.playing(), crate::speakers::Equalizer::default());
        settings.sound.custom = true;
        assert_eq!(settings.sound.playing(), crate::speakers::Equalizer { bass: -6, mid: 2, treble: 6 });
    }

    #[test]
    fn tells_the_page_the_players_wallpapers_and_icon_sets() {
        let customizations = crate::customize::Customizations {
            wallpapers: vec![crate::customize::Wallpaper {
                id: "custom:Dusk".into(),
                name: "Dusk".into(),
                dark: Some("wallpapers/Dusk.dark.jpg".into()),
                light: None,
            }],
            icon_sets: vec![crate::customize::IconSet {
                name: "Retro".into(),
                icons: [(
                    "youtubeMusic",
                    crate::customize::Icon { light: None, dark: Some("icons/Retro/youtube-music.dark.png".into()) },
                )]
                .into(),
            }],
        };
        let message: serde_json::Value = serde_json::from_str(&super::customize_list_message(&customizations)).unwrap();
        assert_eq!(
            message,
            serde_json::json!({
                "type": "customize",
                "wallpapers": [{ "id": "custom:Dusk", "name": "Dusk", "dark": "wallpapers/Dusk.dark.jpg", "light": null }],
                "iconSets": [{ "name": "Retro", "icons": { "youtubeMusic": { "light": null, "dark": "icons/Retro/youtube-music.dark.png" } } }],
            })
        );
    }

    #[test]
    fn player_messages_list_the_owned_garages_and_a_blocked_map() {
        let player = crate::player::Player {
            garages: westplay_mapdata::save::Garages {
                owned: ["calais".to_owned(), "dover".to_owned()].into(),
                headquarters: Some("calais".into()),
            },
            hvt_map: true,
            language: Some("tr_tr".into()),
            time_zones: true,
            money: None,
            loans: Vec::new(),
            save_path: None,
        };
        assert_eq!(
            super::player_messages_for(&player),
            [
                r#"{"headquarters":"calais","owned":["calais","dover"],"type":"garages"}"#,
                r#"{"hvt":true,"language":"tr_tr","type":"mapBlock"}"#,
                r#"{"on":true,"type":"timeZones"}"#
            ]
        );
    }

    #[test]
    fn weather_messages_say_the_weather_there_is_and_coming() {
        use crate::weather::{Sky, Weather};
        let turning = Weather { change_in: Some(102), wetness: Some(0), ..Weather::sky(Sky::Clear, Sky::Rain) };
        let message: serde_json::Value = serde_json::from_str(&super::weather_message_for(Some(turning))).unwrap();
        assert_eq!(
            message,
            serde_json::json!({
                "type": "weather",
                "weather": { "now": "clear", "coming": "rain", "changeIn": 102, "wetness": 0 }
            })
        );
        let unknown: serde_json::Value =
            serde_json::from_str(&super::weather_message_for(Some(Weather::sky(Sky::Rain, Sky::Rain)))).unwrap();
        assert_eq!(unknown["weather"]["changeIn"], serde_json::Value::Null);
        assert_eq!(super::weather_message_for(None), r#"{"type":"weather","weather":null}"#);
    }

    #[test]
    fn route_messages_carry_the_nodes_and_the_progress() {
        use crate::route::{RouteNode, RouteUpdate};
        use westplay_mapdata::junctions::{Maneuver, Turn};
        let node = RouteNode { position: [1.0, 2.0], forward: [0.0, -1.0], uid: 7, distance_left: 1500.0 };
        assert_eq!(
            super::route_message_for(&RouteUpdate::Route { id: 5, nodes: vec![node], waypoints: vec![] }),
            r#"{"id":5,"nodes":[[1.0,2.0,0.0,-1.0,1500.0]],"type":"route"}"#
        );
        assert_eq!(super::route_message_for(&RouteUpdate::Next(3)), r#"{"next":3,"type":"routeNext"}"#);
        assert_eq!(
            super::route_message_for(&RouteUpdate::Paths {
                id: 5,
                paths: vec![(2, vec![[1.0, 2.0], [3.0, 4.0]])],
                maneuvers: vec![
                    (2, Maneuver { turn: Turn::Roundabout(3), angle: -89.6 }),
                    (7, Maneuver { turn: Turn::ExitRight, angle: 17.2 }),
                ],
                shifts: vec![(3, 6.5)],
            }),
            r#"{"id":5,"maneuvers":[[2,"roundabout",-90.0,3],[7,"exit-right",17.0,null]],"paths":[[2,[[1.0,2.0],[3.0,4.0]]]],"shifts":[[3,6.5]],"type":"routePaths"}"#
        );
        assert_eq!(super::route_message_for(&RouteUpdate::None), r#"{"id":null,"nodes":null,"type":"route"}"#);
    }

    #[test]
    fn screen_message_names_the_layout() {
        assert_eq!(screen_message(0), r#"{"layout":null,"type":"screen"}"#);
        assert_eq!(screen_message(1), r#"{"layout":"generic","type":"screen"}"#);
        assert_eq!(screen_message(999), r#"{"layout":null,"type":"screen"}"#);
    }
}
