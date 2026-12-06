//! MAXDEV MOBILE — Offscreen media/handset WebView launchers, capture pipeline builder, and service facade.

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use westplay_shared::BridgeMapping;
use windows::Win32::Foundation::LUID;

use crate::capture::{Capture, Published};
use crate::gpu::{Gpu, SharedFrame};
use crate::webview::{Error, OffscreenWebView, Stage};
use crate::{Config, apple_music, play_log, spotify, startup, tiktok, webview, youtube, youtube_music};

#[allow(unused_imports)]
pub(crate) use crate::{
    apple_music as apple_music_service, lyrics, remote, signin, spotify as spotify_service, tiktok as tiktok_service,
    wheel, youtube as youtube_service, youtube_music as youtube_music_service,
};

pub(crate) struct Pipeline {
    pub(crate) gpu: Gpu,
    /// Holds the shared frame texture (and its name) alive.
    pub(crate) capture: Capture,
    /// The phone in the game's frame, as `capture` the screen's (`None`: no phone).
    pub(crate) phone: Option<Capture>,
}


/// Logs the startup stages the host sees by watching: the game connecting, the first frame captured, the
/// game first drawing one on the truck's screen (its frame counter moving on from `screen_frame_before`).
/// Whether any are still to come.
pub(crate) fn log_startup(bridge: &BridgeMapping, pipeline: Option<&Pipeline>, screen_frame_before: u64) -> bool {
    let plugin = &bridge.bridge().plugin;
    let stages = [
        (plugin.pid.load(Ordering::Relaxed) != 0, "game: connected"),
        (pipeline.is_some_and(|p| p.capture.frames.load(Ordering::Relaxed) > 0), "host: first frame captured"),
        (
            plugin.screen_frame.load(Ordering::Relaxed) != screen_frame_before,
            "game: drawing WestPlay on the truck's screen",
        ),
    ];
    for (reached, stage) in stages {
        if reached {
            startup::mark(stage);
        }
    }
    !stages.iter().all(|(reached, _)| *reached)
}


/// TikTok, started as the phone's app first shows it (on a WebView2 profile of its own: signing out of TikTok
/// forgets nothing else), under the phone's page; `None` if it couldn't start, or there's no phone.
pub(crate) fn start_tiktok<'a>(
    tiktok: &'a mut Option<tiktok::TikTok>,
    stage: &Stage,
    layers: Option<&webview::Layers>,
    config: &Config,
) -> Option<&'a tiktok::TikTok> {
    if tiktok.is_none() {
        let user_data = config.data_dir.join("webview2-tiktok");
        match tiktok::TikTok::start(stage, layers?, &user_data) {
            Ok(started) => {
                log!("[tiktok] opened");
                *tiktok = Some(started)
            }
            Err(e) => startup::mark(&format!("host: TikTok couldn't start: {e}")),
        }
    }
    tiktok.as_ref()
}


/// The phone in the game's page (ui/handset.html), beside the cab's on its browser, with the cab's folders.
pub(crate) fn open_handset(cab: &OffscreenWebView, stage: &Stage, root: &Path, maps: &Path) -> Result<OffscreenWebView, Error> {
    let handset = cab.beside(stage, westplay_shared::PHONE_WIDTH, westplay_shared::PHONE_HEIGHT)?;
    handset.map_folder("westplay.cabin", root)?;
    handset.map_folder_to_any_page("westplay.maps", maps)?;
    // The phone's photos (the fleet's, its Câmera's) and the game's own screenshots (gallery.rs).
    if let Some(photos) = crate::fleet::photos_folder() {
        let _ = std::fs::create_dir_all(photos.join(westplay_shared::GALLERY_FOLDER));
        // The player's own picture per brand (`marcas\<brand>.jpg`), shown on the garage's cards without a photo.
        let _ = std::fs::create_dir_all(photos.join("marcas"));
        handset.map_folder_to_any_page(crate::fleet::PHOTOS_HOST, &photos)?;
    }
    if let Some(captures) = crate::gallery::captures_folder() {
        let _ = std::fs::create_dir_all(&captures);
        handset.map_folder_to_any_page(crate::gallery::CAPTURES_HOST, &captures)?;
    }
    handset.navigate("https://westplay.cabin/handset.html")?;
    handset.show(false)?;
    Ok(handset)
}


/// What YouTube's player does, for the log (play_log.rs), from its state (-1 unstarted, 0 ended, 1 playing,
/// 2 paused, 3 buffering, 5 cued).
pub(crate) fn youtube_heard(state: &youtube::State) -> play_log::Heard<'_> {
    let doing = match state.state {
        1 => play_log::Doing::Playing,
        3 | -1 => play_log::Doing::Loading,
        _ => play_log::Doing::Paused,
    };
    play_log::Heard { doing, track: state.video.as_deref(), position: state.time }
}

/// YouTube, started as it's first needed (on the profile the cabin page's WebView uses), or `None` if it
/// couldn't start.
pub(crate) fn start_youtube<'a>(
    youtube: &'a mut Option<youtube::YouTube>,
    stage: &Stage,
    config: &Config,
) -> Option<&'a youtube::YouTube> {
    if youtube.is_none() {
        let user_data = config.data_dir.join("webview2");
        match youtube::YouTube::start(stage, config.width, config.height, &user_data) {
            Ok(started) => {
                log!("[youtube] opened");
                *youtube = Some(started)
            }
            Err(e) => startup::mark(&format!("host: YouTube couldn't start: {e}")),
        }
    }
    youtube.as_ref()
}

/// Apple Music's web player, started as the page first shows it (on a WebView2 profile of its own), or `None`
/// if it couldn't start.
pub(crate) fn start_apple_music<'a>(
    apple_music: &'a mut Option<apple_music::AppleMusic>,
    stage: &Stage,
    config: &Config,
) -> Option<&'a apple_music::AppleMusic> {
    if apple_music.is_none() {
        let user_data = config.data_dir.join("webview2-apple-music");
        match apple_music::AppleMusic::start(stage, config.width, config.height, &user_data) {
            Ok(started) => {
                log!("[apple music] opened");
                *apple_music = Some(started)
            }
            Err(e) => startup::mark(&format!("host: Apple Music couldn't start: {e}")),
        }
    }
    apple_music.as_ref()
}

/// YouTube Music's web player, started as the page first shows it (on the cabin page's profile, as YouTube's:
/// they share the sign-in), or `None` if it couldn't start.
pub(crate) fn start_youtube_music<'a>(
    youtube_music: &'a mut Option<youtube_music::YouTubeMusic>,
    stage: &Stage,
    config: &Config,
) -> Option<&'a youtube_music::YouTubeMusic> {
    if youtube_music.is_none() {
        let user_data = config.data_dir.join("webview2");
        match youtube_music::YouTubeMusic::start(stage, config.width, config.height, &user_data) {
            Ok(started) => {
                log!("[youtube music] opened");
                *youtube_music = Some(started)
            }
            Err(e) => startup::mark(&format!("host: YouTube Music couldn't start: {e}")),
        }
    }
    youtube_music.as_ref()
}

/// Spotify's web player, started as the page first shows it (on a WebView2 profile of its own: signing out
/// of Spotify forgets nothing else), or `None` if it couldn't start.
pub(crate) fn start_spotify<'a>(
    spotify: &'a mut Option<spotify::Spotify>,
    stage: &Stage,
    config: &Config,
) -> Option<&'a spotify::Spotify> {
    if spotify.is_none() {
        let user_data = config.data_dir.join("webview2-spotify");
        match spotify::Spotify::start(stage, config.width, config.height, &user_data) {
            Ok(started) => {
                log!("[spotify] opened");
                *spotify = Some(started)
            }
            Err(e) => startup::mark(&format!("host: Spotify couldn't start: {e}")),
        }
    }
    spotify.as_ref()
}

pub(crate) fn build_pipeline(
    config: &Config,
    stage: &Stage,
    phone: Option<&webview::Layers>,
    phone_dims: (u32, u32),
    bridge: &Arc<BridgeMapping>,
    luid: Option<LUID>,
    generation: u32,
) -> Result<Pipeline, Error> {
    let gpu = Gpu::new(luid)?;
    let name = westplay_shared::frame_texture_name(generation);
    let shared = Arc::new(SharedFrame::new(&gpu, config.width, config.height, &name)?);
    let capture = Capture::start(&gpu, &stage.visual()?, shared, bridge.clone(), Published::Screen)?;
    // The phone's frame, the cab's without it if it can't be had.
    let phone = phone.and_then(|layers| {
        let started = (|| -> Result<Capture, Error> {
            let (width, height) = phone_dims;
            let name = westplay_shared::phone_texture_name(generation);
            let shared = Arc::new(SharedFrame::new(&gpu, width, height, &name)?);
            Ok(Capture::start(&gpu, &layers.visual()?, shared, bridge.clone(), Published::Phone)?)
        })();
        started.map_err(|e| log!("[handset] no frame: {e}")).ok()
    });
    Ok(Pipeline { gpu, capture, phone })
}

