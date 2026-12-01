//! Os comandos do motor que as janelas chamam (`invoke`): abrir a tela no caminhão, contas, configurações,
//! suporte e diagnóstico. Ficam num módulo porque o Tauri não aceita comandos públicos na raiz da biblioteca.

use tauri::{AppHandle, State};
use westplay_host::AccountAction;
use westplay_host::settings::Settings;

use crate::{Accounts, SettingsStore, WestplayOpen, aplicar, diagnostics};

#[tauri::command]
pub fn set_westplay_open(open: bool, request: State<WestplayOpen>) {
    request.0.request(open);
}

/// Opens Google's sign-in for YouTube in a window on the desktop (the status then says when it's done).
#[tauri::command]
pub fn youtube_sign_in(accounts: State<Accounts>) {
    accounts.0.youtube.request(AccountAction::SignIn);
}

/// Signs YouTube out.
#[tauri::command]
pub fn youtube_sign_out(accounts: State<Accounts>) {
    accounts.0.youtube.request(AccountAction::SignOut);
}

/// Runs YouTube (hidden), so the status says whether it's signed in.
#[tauri::command]
pub fn youtube_check(accounts: State<Accounts>) {
    accounts.0.youtube.request(AccountAction::Check);
}

/// Opens Spotify's sign-in in a window on the desktop (the status then says when it's done).
#[tauri::command]
pub fn spotify_sign_in(accounts: State<Accounts>) {
    accounts.0.spotify.request(AccountAction::SignIn);
}

/// Signs Spotify out.
#[tauri::command]
pub fn spotify_sign_out(accounts: State<Accounts>) {
    accounts.0.spotify.request(AccountAction::SignOut);
}

/// Runs Spotify's web player (hidden), so the status says whether it's signed in.
#[tauri::command]
pub fn spotify_check(accounts: State<Accounts>) {
    accounts.0.spotify.request(AccountAction::Check);
}

/// Opens TikTok's sign-in (the phone's TikTok app) in a window on the desktop (the status then says when it's done).
#[tauri::command]
pub fn tiktok_sign_in(accounts: State<Accounts>) {
    accounts.0.tiktok.request(AccountAction::SignIn);
}

/// Signs TikTok out.
#[tauri::command]
pub fn tiktok_sign_out(accounts: State<Accounts>) {
    accounts.0.tiktok.request(AccountAction::SignOut);
}

/// Runs TikTok (hidden), so the status says whether it's signed in.
#[tauri::command]
pub fn tiktok_check(accounts: State<Accounts>) {
    accounts.0.tiktok.request(AccountAction::Check);
}

/// Opens Apple's sign-in for Apple Music in a window on the desktop (the status then says when it's done).
#[tauri::command]
pub fn apple_music_sign_in(accounts: State<Accounts>) {
    accounts.0.apple_music.request(AccountAction::SignIn);
}

/// Signs Apple Music out.
#[tauri::command]
pub fn apple_music_sign_out(accounts: State<Accounts>) {
    accounts.0.apple_music.request(AccountAction::SignOut);
}

/// Runs Apple Music's web player (hidden), so the status says whether it's signed in.
#[tauri::command]
pub fn apple_music_check(accounts: State<Accounts>) {
    accounts.0.apple_music.request(AccountAction::Check);
}

/// The project's official GitHub repository page ("Meu Git").
const SUPPORT_PAGE: &str = "https://github.com/Mateuslima09/ETS-ATS-CarPlay";

/// Opens the support page (Support me) in the player's browser. The address is fixed here, so the companion
/// can't open any other.
#[tauri::command]
pub fn open_support_page() {
    westplay_host::browser::open(SUPPORT_PAGE);
}

/// Where this run's `app.log` is (the About page): Documents\WestPlay\logs, or WestPlay's own data folder where
/// Documents refused it; `None` if it couldn't be made.
#[tauri::command]
pub fn app_log_place() -> Option<String> {
    westplay_host::log::place().map(|path| path.display().to_string())
}

/// Generates a full diagnostic support report (.txt) with automated checks and log excerpts,
/// saves it in Documents\WestPlay\logs, and opens Explorer selecting the file.
#[tauri::command]
pub fn generate_diagnostic_report(live_summary: String) -> Result<diagnostics::DiagnosticReportResult, String> {
    diagnostics::generate(&live_summary)
}

/// A keyboard key's name for the player's keyboard, by its virtual-key code (the keybinds' labels); `None`
/// for a mouse button or a key without one.
#[tauri::command]
pub fn key_name(key: u32) -> Option<String> {
    westplay_host::settings::KeyCode::name(key)
}

#[tauri::command]
pub fn get_settings(store: State<SettingsStore>) -> Settings {
    store.shared.get()
}

/// Saves new settings and applies them. Values are corrected on the way in (see `westplay_host::settings`);
/// the settings as saved are returned and announced to every window (`settings-changed`).
#[tauri::command]
pub fn update_settings(settings: Settings, store: State<SettingsStore>, app: AppHandle) -> Result<Settings, String> {
    aplicar(settings, &store, &app)
}
