//! MAXDEV CORE — Host <-> WebView JSON protocol builders and `PageMessage` / `HandsetMessage` decoders.

use std::time::{Duration, Instant};

use westplay_mapdata::junctions::Turn;
use westplay_shared::{Keybind, screen_layouts};

use crate::player::Player;
use crate::route::RouteUpdate;
use crate::weather::{Sky, Weather};
use crate::webview::OffscreenWebView;
use crate::{
    apple_music, customize, handover, remote, settings, speakers, spotify, tiktok, youtube, youtube_music,
};

/// `{"type":"nearby","server":…,"local":…,"players":[[id, x, z, heading], …]}`: TruckersMP's players around
/// the player (`server` its game server's id, `local` the player's own number; `null` for none: not under
/// TruckersMP, or its SDK not answering).
pub(crate) fn nearby_message(nearby: Option<&westplay_shared::Nearby>) -> String {
    match nearby {
        None => serde_json::json!({ "type": "nearby", "server": null, "local": null, "players": [] }).to_string(),
        Some(nearby) => serde_json::json!({
            "type": "nearby",
            "server": nearby.server,
            "local": nearby.local,
            "players": nearby
                .players()
                .iter()
                .map(|player| serde_json::json!([player.id, player.x, player.z, player.heading]))
                .collect::<Vec<_>>(),
        })
        .to_string(),
    }
}

/// `{"type":"cursor","host":…}`: whether the host draws the screen's cursor (`cursor`), or the page draws its own.
pub(crate) fn cursor_message(host: bool) -> String {
    serde_json::json!({ "type": "cursor", "host": host }).to_string()
}

/// `{"type":"truckersmp","on":…}`: whether the game runs under TruckersMP (the page shows its other players).
pub(crate) fn truckersmp_message(on: bool) -> String {
    serde_json::json!({ "type": "truckersmp", "on": on }).to_string()
}

/// `{"type":"game","running":…}`: whether the game runs. As it closes, the page powers off (as with the
/// truck's electrics off) and forgets the game's last telemetry, so the next game starts it afresh.
pub(crate) fn game_message(running: bool) -> String {
    serde_json::json!({ "type": "game", "running": running }).to_string()
}

/// `{"type":"routeStops","id":…,"stops":[…]}`: the player's stops along the route `id`, by the index of
/// their map node in it (ascending): the game's waypoints (`waypoints`, map node uids) but those WestPlay put
/// in to hold a route it handed over (`hidden`), and but the destination (off a job, the game keeps it as the
/// last waypoint: seen 2026-10-21, at the route's last node). A waypoint not on the route is left out.
pub(crate) fn stops_message(id: Option<u32>, route: Option<&[u64]>, waypoints: &[u64], hidden: &[u64]) -> String {
    let mut stops: Vec<usize> = waypoints
        .iter()
        .filter(|uid| !hidden.contains(uid))
        .filter_map(|uid| route?.iter().position(|node| node == uid))
        .filter(|&at| route.is_some_and(|route| at + 1 < route.len()))
        .collect();
    stops.sort_unstable();
    stops.dedup();
    serde_json::json!({ "type": "routeStops", "id": id, "stops": stops }).to_string()
}

/// The phone in the game's pointer speed, of the screen's.
pub(crate) const HANDSET_SENSITIVITY: f32 = 0.45;

/// How long the phone's top shows for a notification while it's put away, each notification anew (its page says
/// when none is left on it), and how long after the last left it (its way out).
pub(crate) const PEEK_FOR: Duration = Duration::from_secs(6);
pub(crate) const PEEK_AFTER: Duration = Duration::from_millis(400);

/// The plugin's number for a field of TikTok's page selected (`TypingBlock::selection`): none of a page's own.
pub(crate) const TIKTOK_SELECTION: u32 = 0x7157_0001;

/// What the phone in the game's page asks of the host alone (ui/src/shared/host.ts `PageMessage`).
#[derive(Debug, PartialEq, serde::Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub(crate) enum HandsetMessage {
    /// The page (re)loaded (the cab's `PageMessage::Ready` too: it's passed on as well).
    Ready,
    /// A command for TikTok under the phone's page (`tiktok`).
    Tiktok { command: tiktok::Command },
    /// A text field on the in-game phone/iPad selected for physical keyboard typing.
    Typing { selection: u32 },
    /// A command for YouTube running in the in-game iPad/phone (shares YouTube's ad-free engine).
    HandsetYoutube { command: youtube::Command },
    /// Whether a notification is on the phone's screen: its top stays in view meanwhile.
    PhoneBanner { showing: bool },
    /// The notifications' groups turned off in the phone's Settings (alerts.rs `Group`'s names).
    Alerts { off: Vec<String> },
    /// One notification of each group, to see and hear them.
    TestAlerts,
    /// The cargo's paper collected (signed), or put down (`collected` false).
    PaperDone {
        collected: bool,
        /// What was bought on the shop's page, how many of each (by its id).
        #[serde(default)]
        bought: std::collections::HashMap<String, u32>,
    },
    /// How much more the backpack takes (grams).
    BackpackRoom { grams: u32 },
    /// The trailer's crank turned so far (0 to 1), not done yet.
    CrankTurned { share: f32 },
    /// The fuel's bill (its `id`) paid on Nupay: `amount` in the game's money (negative), about `detail`.
    FuelPaid { id: u32, amount: i64, detail: String },
    /// The basket of the station's shop, to pay from the game's account: `amount` in the game's money.
    ShopPay { id: u32, amount: u32, detail: String },
    /// The fuel's bill put down without paying.
    FuelPutDown { id: u32 },
    /// The phone's Câmera: the phone put away for the player to frame the game's view and click (gallery.rs).
    PhotoAim,
    /// The phone's Fotos: its photos and the game's screenshots, please.
    GalleryList,
    /// One of the phone's own photos deleted (`galeria/<file>`).
    GalleryDelete { id: String },
    /// A photo given to the truck or trailer with this plate, as its picture in the garage app.
    GalleryUse { id: String, country: String, plate: String },
    /// The truck's or trailer's picture taken away (its brand's again).
    GalleryForget { country: String, plate: String },
    /// The standalone backpack/glovebox overlay closed via its close button.
    CloseBackpack,
    /// A document or the keypad of the backpack's quick places: the backpack opened, for it to be shown on.
    OpenBackpack,
    /// Weigh-station / Police inspection system toggle from the phone.
    PoliceInspection { on: bool },
    /// Manual trigger to spawn the Police Officer NPC for testing the weigh-station inspection.
    PoliceTrigger,
    /// The Central de rastreamento blocked or freed the truck (owner 2026-12-11): `HostBlock::central_block`.
    CentralBlock { on: bool },
    /// Where the cab's camera sits on a seat (0 driver's, 1 passenger's, 2 bed), centimetres (owner 2026-12-12):
    /// `HostBlock::seat_nudges`.
    SeatNudge { seat: u8, side: i32, up: i32, forward: i32 },
}

/// `{"type":"paper","stage":"pickup"}`: the cargo's paper for the phone's page to show in place of the phone
/// (`pickup`: the nota fiscal to sign; `delivery`: the recipient's signature), `null` for none.
///
/// The shop's with what was taken off its shelves (`basket`: each thing's name and how many), if it was walked into.
///
/// And with what it still has of each (`stock`), if said.
pub(crate) fn paper_message(
    paper: Option<u32>,
    basket: [u32; westplay_shared::needs::HAD_ITEMS.len()],
    stock: [Option<u32>; westplay_shared::needs::HAD_ITEMS.len()],
) -> String {
    let stage = paper.map(|kind| match kind {
        westplay_shared::NOTE_DELIVERY => "delivery",
        // The coupling's steps by hand (owner 2026-11-19): the fifth wheel's lock, the trailer's legs.
        westplay_shared::NOTE_LOCK_PULL => "lockPull",
        westplay_shared::NOTE_LOCK_PUSH => "lockPush",
        westplay_shared::NOTE_LEGS_UP => "legsUp",
        westplay_shared::NOTE_LEGS_DOWN => "legsDown",
        westplay_shared::NOTE_INSPECTION => "inspection",
        westplay_shared::NOTE_SHOP => "shop",
        westplay_shared::NOTE_HOTEL => "hotel",
        _ => "pickup",
    });
    let taken: serde_json::Map<String, serde_json::Value> = westplay_shared::needs::HAD_ITEMS
        .iter()
        .zip(basket)
        .filter(|&(_, count)| count > 0 && paper == Some(westplay_shared::NOTE_SHOP))
        .map(|(item, count)| ((*item).to_owned(), count.min(westplay_shared::shop_room::MOST_OF_ONE).into()))
        .collect();
    let basket = (!taken.is_empty()).then_some(taken);
    let left: serde_json::Map<String, serde_json::Value> = westplay_shared::needs::HAD_ITEMS
        .iter()
        .zip(stock)
        .filter(|_| paper == Some(westplay_shared::NOTE_SHOP))
        .filter_map(|(item, count)| Some(((*item).to_owned(), count?.into())))
        .collect();
    let stock = (!left.is_empty()).then_some(left);
    serde_json::json!({ "type": "paper", "stage": stage, "basket": basket, "stock": stock }).to_string()
}

/// `{"type":"fuelBill","bill":{…}}`: the fuel filled by hand for the phone's page to show on Nupay, to pay (`null`:
/// none).
pub(crate) fn bill_message(bill: Option<&westplay_shared::FuelBill>) -> String {
    let bill = bill.map(|bill| {
        serde_json::json!({
            "id": bill.id,
            "gallons": bill.gallons == 1,
            "amount": bill.amount,
            "price": bill.price,
            "total": bill.total,
            "sign": bill.sign.as_str(),
        })
    });
    serde_json::json!({ "type": "fuelBill", "bill": bill }).to_string()
}


/// The most presses of a keybind the page is told of at once.
pub(crate) const MOST_KEYBIND_PRESSES: u32 = 10;

/// `{"type":"keybind","action":"volumeUp"|"volumeDown"|"playPause"}`: the player pressed a keybind in the game
/// (`None`: the phone's, which the host acts on itself).
pub(crate) fn keybind_message(keybind: Keybind) -> Option<String> {
    let action = match keybind {
        Keybind::VolumeUp => "volumeUp",
        Keybind::VolumeDown => "volumeDown",
        Keybind::PlayPause => "playPause",
        Keybind::Phone | Keybind::Character | Keybind::Hints | Keybind::RoughRoad | Keybind::Backpack | Keybind::Needs | Keybind::Shop | Keybind::Pump | Keybind::Hotel => return None,
        Keybind::Quick1 | Keybind::Quick2 | Keybind::Quick3 | Keybind::Quick4 => {
            return Some(serde_json::json!({ "type": "quickSlot", "slot": keybind.quick() }).to_string());
        }
    };
    Some(serde_json::json!({ "type": "keybind", "action": action }).to_string())
}


/// The page's height on the layout at `index` (`westplay_shared::page_height`); a mod screen's slot's, as setup
/// found its screen's shape (`westplay_shared::MOD_SCREENS_FILE`, beside the mod).
pub(crate) fn page_height_on(index: usize) -> u32 {
    let slot = westplay_shared::screen_layouts()
        .get(index)
        .map(|layout| layout.id)
        .filter(|id| westplay_shared::is_mod_slot(id));
    let told = slot.and_then(|id| {
        let file = westplay_setup::places::westplay_documents()?.join(westplay_shared::MOD_SCREENS_FILE);
        westplay_shared::mod_page_height(&std::fs::read_to_string(file).ok()?, id)
    });
    told.unwrap_or_else(|| westplay_shared::page_height(index))
}

/// What the phone in the game's page posted since last taken: what a player's phone may send (remote.rs).
///
/// Apart (first), what it asks of the host alone ([`HandsetMessage`]): its `ready` is both.
pub(crate) fn handset_messages(handset: Option<&OffscreenWebView>) -> (Vec<String>, Vec<String>) {
    let Some(handset) = handset else { return (Vec::new(), Vec::new()) };
    let (mut own, mut rest) = (Vec::new(), Vec::new());
    for message in handset.take_page_messages() {
        if serde_json::from_str::<HandsetMessage>(&message).is_ok() {
            own.push(message.clone());
        }
        if remote::allowed(&message) {
            rest.push(message);
        }
    }
    (own, rest)
}

/// `{"type":"screenSeen","seen":…}`: whether WestPlay's screen is in the game's view (`camera::Unseen`).
pub(crate) fn screen_seen_message(seen: bool) -> String {
    serde_json::json!({ "type": "screenSeen", "seen": seen }).to_string()
}

/// `{"type":"gameShown","shown":…}`: whether the game's window shows (`is_shown`).
pub(crate) fn game_shown_message(shown: bool) -> String {
    serde_json::json!({ "type": "gameShown", "shown": shown }).to_string()
}


/// `{"type":"screen","layout":"scania-2025"}`: which kind of screen the game draws WestPlay on, from the
/// bridge's `screen_layout` (`null` until a screen has been drawn).
pub(crate) fn screen_message(layout: u32) -> String {
    let id = (layout as usize).checked_sub(1).and_then(|index| screen_layouts().get(index)).map(|l| l.id);
    serde_json::json!({ "type": "screen", "layout": id }).to_string()
}

/// `{"type":"settings","truckStrip":"auto","wallpaper":"plain","iconSet":null,"iconStyle":"auto","equalizer":…}`: the
/// settings the cabin page applies itself.
pub(crate) fn settings_message(settings: &settings::Settings) -> String {
    let mut message = serde_json::json!({
        "type": "settings",
        "truckStrip": settings.screen.truck_strip,
        "split": settings.screen.split,
        "screenResolution": settings.screen.resolution,
        "keepScreenOn": false,
        "wallpaper": settings.look.wallpaper,
        "iconSet": settings.look.icon_set,
        "iconStyle": settings.look.icon_style,
        "intro": settings.look.intro,
        "equalizer": settings.sound.equalizer.clamped(),
        "equalizerCustom": settings.sound.custom,
        "characterPerson": settings.character.person.get(),
        "freightPapers": settings.character.papers.0,
        "manualCoupling": settings.character.coupling.0,
        "manualRefuel": settings.character.refuel.0,
        "payAttendant": settings.character.pay_attendant.0,
        "virtualMirrors": settings.virtual_mirrors,
        "virtualMirrorsAlways": settings.virtual_mirrors_always,
        "suspensionAutoReset": settings.suspension_auto_reset.0,
        "suspensionLowFront": settings.suspension_low_front,
        "suspensionDamping": settings.suspension_damping,
        "cursorSize": settings.cursor_size,
        "suspensionAuto": settings.suspension_auto,
        "suspensionAutoDelay": settings::suspension_auto_delay(settings),
        "suspensionAutoReturn": settings::suspension_auto_return(settings),
        "suspensionAutoBrake": settings::suspension_auto_brake(settings),
        "brakeFade": settings.brake_fade.0,
        "brakeFadeLevel": settings.brake_fade_level,
        "brakeSquealVolume": settings.brake_squeal_volume,
        "brakeWarningVolume": settings.brake_warning_volume,
        "brakeHud": settings.brake_hud.0,
        "brakeHudCorner": settings.brake_hud_corner,
        "brakeHudSize": settings.brake_hud_size,
        "brakeHudOnFoot": settings.brake_hud_on_foot,
        "brakeHudLayout": settings.brake_hud_layout,
        "brakeSmoke": settings.brake_smoke.0,
        "policeInspection": settings.police_inspection.0,
        "brakeAlarm": settings::brake_alarm_c(settings),
        "audioOutput": settings.audio_output,
        "headlights": settings.headlights,
        "gearHud": settings.gear_hud,
    });
    // (Apart: one json! for all would pass the macro's depth.)
    message["needs"] = serde_json::json!(settings.needs);
    message.to_string()
}

/// `{"type":"customize","wallpapers":[…],"iconSets":[…]}`: the player's own wallpapers and icon sets
/// (`customize::Customizations`), their files at `https://westplay.customize/`.
pub(crate) fn customize_list_message(customizations: &customize::Customizations) -> String {
    let mut message = serde_json::to_value(customizations).unwrap_or_default();
    message["type"] = "customize".into();
    message.to_string()
}

/// Messages from the cabin page (`PageMessage` in ui/src/shared/host.ts).
#[derive(Debug, PartialEq, serde::Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub(crate) enum PageMessage {
    /// Posted when the page (re)loads.
    Ready,
    /// A startup stage the page reached (the boot screens shown), for the startup log (`startup`).
    Startup { stage: String },
    /// Whether WestPlay is open on the truck's screen: posted as the page loads and whenever it changes.
    Westplay { open: bool },
    /// The wallpaper chosen in the cab's Settings (an id: `wallpapers.ts`), to keep with the settings.
    Wallpaper { id: String },
    /// The truck's information bar beside WestPlay, kept or not, chosen in the cab's Settings (Appearance).
    TruckStrip { strip: settings::TruckStrip },
    /// Live screen sharpness tier chosen in the cab's Settings (Adjust Screen), applied immediately on the next frame.
    ScreenResolution { resolution: westplay_setup::game_mod::ScreenResolution },
    /// Keep the in-cabin screen powered on even when the truck's ignition/electrics are off.
    KeepScreenOn { on: bool },
    /// Live 3D dirt settings & wash command from the phone/iPad.
    #[serde(rename_all = "camelCase")]
    Dirt {
        intensity: Option<u32>,
        simulate_station: Option<bool>,
        wash: Option<bool>,
        rain_intensity: Option<u32>,
        rain_test: Option<bool>,
        /// Seconds the bodywork drops take to dry after the rain (`Settings::rain_drops_dry_s`; 0 the usual).
        rain_dry_s: Option<u16>,
        /// "Ver peças": the plugin colours each truck piece it recognises (for checking, not saved).
        show_pieces: Option<bool>,
        /// Personalizado's pace per situation (a slider moved: `intensity` comes as 5 with it).
        custom: Option<settings::DirtCustom>,
    },
    /// The players' tone, set in the cab's Settings (Equalizer): the player's curve (bass, mid and treble, dB
    /// each), and whether it plays (Custom) or the speakers as tuned (Recommended).
    Equalizer {
        #[serde(flatten)]
        equalizer: speakers::Equalizer,
        #[serde(default)]
        custom: bool,
    },
    /// The music's spectrum wanted (the cab's Equalizer open) or not: the players measure it, and it's passed
    /// on to the page as they say it.
    Spectrum { on: bool },
    /// Placing the truck's speakers in the cab itself (the cab's Settings › Sound, owner 2026-12-10), to start or to
    /// finish (`cab_placing`).
    PlaceSpeakers { on: bool },
    /// Whether what's under the cursor is light (it's drawn dark there: `cursor`).
    CursorLight { light: bool },
    /// One of the truck's commands pressed or let go in the phone (truck_commands.rs).
    TruckCommand { command: String, down: bool },
    /// A volume the player's phone set (remote.rs, 0 to 1): the cab shows it, as for a keybind.
    VolumeShown { volume: f64 },
    /// A command for YouTube's player (`youtube`): what to play, where it shows, and so on.
    Youtube { command: youtube::Command },
    /// A command for Spotify's web player (`spotify`): its sign-in, a question, its controls.
    Spotify { command: spotify::Command },
    /// A command for Apple Music's web player (`appleMusic`): its sign-in, a question, its controls.
    AppleMusic { command: apple_music::Command },
    /// A command for YouTube Music's web player (`youtubeMusic`): its sign-in, a question, its controls.
    YoutubeMusic { command: youtube_music::Command },
    /// The text field selected on the page, a number that changes with every selection (0: none), for the
    /// player's own keyboard to type into (`typing`).
    Typing { selection: u32 },
    /// A change to the game's route (Maps' search): at a map node (its uid in hex) to go or add a stop; `id`
    /// comes back with the game's answer (`route_change`).
    Route { id: u32, action: PageRouteAction, node: Option<String> },
    /// The routes to a map node (its uid in hex) from where the truck is, to offer before Go (`planner`);
    /// `id` comes back with them.
    Routes { id: u32, node: String },
    /// Go along the route at `index` of those offered for request `id`: handed to the game's GPS
    /// (`handover`); `{"type":"followed"}` comes back once the game follows it, or won't.
    Follow { id: u32, index: usize },
    /// What stopping at each of these map nodes (uids in hex) would add to the trip the game's route makes
    /// (`planner`); `{"type":"detours"}` comes back with `id`.
    Detours { id: u32, nodes: Vec<String> },
    /// A job's way from its sender to its receiver, for the job market's map (`planner`);
    /// `{"type":"jobRoute"}` comes back with `id`.
    JobRoute { id: u32, ends: [crate::planner::JobEnd; 2] },
    /// Nupay's history let go, its balance kept (`wallet`): the account comes back without it.
    WalletClear,
    /// Queue a new bank loan in Nupay (offline fallback when the game isn't running).
    WalletLoan { amount: i64, days: i32, rate: f32 },
    WalletLoanCancel,
    /// Live in-memory Nupay Bank RPCs (zero restart).
    BankRefresh { id: u32 },
    #[serde(rename_all = "camelCase")]
    BankTakeLoan { id: u32, offer_index: u32 },
    #[serde(rename_all = "camelCase")]
    BankRepayLoan { id: u32, loan_index: u32 },
    /// Live in-memory Company / Fleet & Garage RPCs (zero restart).
    FleetRefresh { id: u32 },
    #[serde(rename_all = "camelCase")]
    FleetDriveTruck { id: u32, truck_ptr: String },
    #[serde(rename_all = "camelCase")]
    FleetUseTrailer { id: u32, trailer_ptr: String },
    FleetStoreTrailer { id: u32 },
    #[serde(rename_all = "camelCase")]
    FleetUpgradeGarage { id: u32, garage_ptr: String },
    /// Who walks in the Modo Personagem, chosen in the phone's Personagem app (a place in
    /// `westplay_shared::CHARACTER_PEOPLE`): kept with the settings, for the next time out of the truck.
    CharacterPerson { person: f64 },
    /// The Modo Personagem's switches (a phone's Settings): the cargo's papers and coupling by hand, refuelling by
    /// hand, paying at the pump's attendant.
    FreightPapers { on: bool },
    ManualCoupling { on: bool },
    ManualRefuel { on: bool },
    PayAttendant { on: bool },
    /// Which of the game's virtual mirrors show (a phone's Settings): `none`, `right`, `left` or `both`.
    VirtualMirrors { which: String },
    /// The virtual mirrors on all the time in the cab (`true`), or only while reversing (the reversing camera's option).
    VirtualMirrorsAlways { on: bool },
    /// Whether the game sets the suspension back by itself (the phone's Suspensão app).
    SuspensionAutoReset { on: bool },
    /// How low the front may go (the Suspensão app): `normal`, `low` or `lowest`.
    SuspensionLowFront { which: String },
    /// How firm the dampers are (the Suspensão app): `soft`, `normal`, `firm` or `firmest`.
    SuspensionDamping { which: String },
    CursorSize { which: String },
    /// Where media audio plays (`cabin` or `device`).
    AudioOutput { which: String },
    SuspensionAuto { on: bool },
    SuspensionAutoDelay { secs: u8 },
    SuspensionAutoReturn { secs: u8 },
    SuspensionAutoBrake { secs: u8 },
    /// Brake fade (owner 2026-11-21): on or off, and how soon (`light`, `realistic`, `hard`).
    BrakeFade { on: bool },
    BrakeFadeLevel { which: String },
    /// The brake fade's sounds' volumes (0..100; 0 off) and the brakes' HUD (shown, `bottomLeft`… and `small`…).
    BrakeSqueal { volume: f64 },
    BrakeWarning { volume: f64 },
    BrakeHud { on: bool },
    BrakeHudCorner { which: String },
    BrakeHudSize { which: String },
    BrakeHudOnFoot { on: bool },
    /// The brakes' HUD's fine place, size and transparency (owner 2026-12-02); only what changed.
    #[serde(rename_all = "camelCase")]
    BrakeHudLayout { offset_x: Option<i8>, offset_y: Option<i8>, scale_pct: Option<u8>, opacity_pct: Option<u8> },
    BrakeSmoke { on: bool },
    /// When the brake alarm comes (°C on the realistic level).
    BrakeAlarm { celsius: f64 },
    /// Where the reversing camera shows the game's rear-view mirrors (the page see-through there), in the frame's
    /// pixels; a width of 0 while it doesn't (`HostBlock::mirror_rect`).
    MirrorCamera { x: f64, y: f64, width: f64, height: f64 },
    /// The reversing camera moved on its screen (`back`, `forward`, `up`, `down`, `reset`): `HostBlock::camera_nudge`.
    CameraNudge { action: String },
    /// MaxDevMod's floating screen in the cab, from the phone's Tela app (`toggle`, `forward`, `back`, `up`, `down`,
    /// `left`, `right`, `turnLeft`, `turnRight`, `tiltUp`, `tiltDown`, `rollLeft`, `rollRight`, `reset`), and the cab's
    /// ceiling light from the Faróis app (`lightToggle`, `lightForward`…): `HostBlock::float_screen`.
    FloatScreen { action: String },
    /// 3D Cabin Air Hose (Mangueira de Ar) live settings update from the in-game phone app.
    AirHose { action: String, #[serde(default)] value: Option<f64> },
    /// The PX radio in the cab, from the phone's app: a press, or `estado` (only asked how it is): `radio_px.rs`.
    RadioPx { action: String, #[serde(default)] value: Option<f64> },
    /// Live in-memory Job Market (Bolsa de Fretes): snapshot offers from the game's live economy.
    JobMarketRefresh { id: u32 },
    /// Live in-memory Job Market: accept a chosen offer (`freight` | `cargo` | `quick`) directly on the main thread.
    #[serde(rename_all = "camelCase")]
    JobMarketAccept { id: u32, mode: String, company_ptr: String, offer_ptr: String },
    /// Live in-memory Job Market: cancel the player's current job (the game's own cancel, with its penalty).
    JobMarketCancel { id: u32 },
    /// On-demand cargo icon image lookup from game/DLC/mod `.scs` archives.
    #[serde(rename_all = "camelCase")]
    JobMarketIcon { id: u32, icon: String, cargo_id: String },
    /// Live handheld form-factor switch (`phone` = iPhone 340x720, `ipad` = vertical iPad 560x760).
    PhoneDevice { device: String },
    /// Faróis (Headlights) app settings update (auto twilight/rain, DRL, and independent Low/High beam color, intensity, range, angle & pitch).
    #[serde(rename_all = "camelCase")]
    Headlights {
        auto_lights: Option<bool>,
        drl: Option<settings::DrlMode>,
        low_color: Option<westplay_setup::headlights::ColorPreset>,
        high_color: Option<westplay_setup::headlights::HighBeamColor>,
        intensity: Option<u16>,
        range: Option<u16>,
        angle: Option<u16>,
        pitch: Option<i8>,
        high_intensity: Option<u16>,
        high_range: Option<u16>,
        high_angle: Option<u16>,
        high_pitch: Option<i8>,
    },
    /// Faróis app: trigger a crisp 2x courtesy high-beam flash (`lighthorn`).
    HeadlightsFlash,
    /// Câmbio (Gear HUD) settings update from the phone/iPad.
    #[serde(rename_all = "camelCase")]
    GearHud {
        enabled: Option<bool>,
        corner: Option<settings::BrakeHudCorner>,
        size: Option<settings::BrakeHudSize>,
        on_foot: Option<bool>,
        show_rpm: Option<bool>,
        offset_x: Option<i8>,
        offset_y: Option<i8>,
        scale_pct: Option<u8>,
        opacity_pct: Option<u8>,
        g29_rpm_leds: Option<bool>,
    },
    /// Vida do Motorista: what changed of `needs::NeedsSettings`.
    NeedsConfig { patch: serde_json::Value },
    /// Something eaten or drunk from the backpack (its id there).
    NeedsHad { item: String },
    /// Everything full again (Vida do Motorista's button).
    NeedsFill,
    /// The letter that marks the convenience store, with the interaction key.
    ShopKey { key: u32 },
    /// The one that marks the pump.
    PumpKey { key: u32 },
    /// The one that marks the hotel.
    HotelKey { key: u32 },
}

/// The page's rectangle for the mirrors as the bridge has it (whole pixels, within the frame): none (all 0) if it's
/// empty.
pub(crate) fn mirror_rect(x: f64, y: f64, width: f64, height: f64) -> [u32; 4] {
    let (most_x, most_y) = (f64::from(westplay_shared::SCREEN_WIDTH), f64::from(westplay_shared::SCREEN_HEIGHT));
    let left = x.clamp(0.0, most_x).round();
    let top = y.clamp(0.0, most_y).round();
    let right = (x + width).clamp(0.0, most_x).round();
    let bottom = (y + height).clamp(0.0, most_y).round();
    if !(right - left >= 8.0 && bottom - top >= 8.0) {
        return [0; 4];
    }
    [left as u32, top as u32, (right - left) as u32, (bottom - top) as u32]
}

/// A route being handed to the game's GPS: the page's request, the hand-over (the route picked and the
/// waypoints holding the game to it), where each of the route's nodes is, the game's route number as the last
/// change was asked, and, once the game took it, when and that route number (its next route is compared).
pub(crate) struct Following {
    pub(crate) id: u32,
    pub(crate) handover: handover::Handover,
    pub(crate) positions: Vec<[f32; 2]>,
    /// The game's route number as the last change was asked, not as it answered: the game may plan the new route
    /// before its answer is read (2026-11-02, a short route in ETS2: the new route came first, and the hand-over
    /// waited for another until it said the game didn't answer).
    pub(crate) asked: Option<u32>,
    pub(crate) answered: Option<(Instant, Option<u32>)>,
}

/// Marks a route request as the hand-over's own (its answer isn't the page's).
pub(crate) const FOLLOWING: u32 = 1 << 31;

/// `{"type":"followed","id":4,"follows":true,"answer":"done"}`: whether the game's GPS follows the route the
/// player picked (`answer`: "ownWay" when it takes another way however held, else the game's answer).
pub(crate) fn followed_message(id: u32, follows: bool, answer: &str) -> String {
    serde_json::json!({ "type": "followed", "id": id, "follows": follows, "answer": answer }).to_string()
}

/// What the page asks of the game's route.
#[derive(Clone, Copy, Debug, PartialEq, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum PageRouteAction {
    AddStop,
    Go,
    End,
}

impl From<PageRouteAction> for westplay_shared::RouteAction {
    fn from(action: PageRouteAction) -> Self {
        match action {
            PageRouteAction::AddStop => Self::AddStop,
            PageRouteAction::Go => Self::Go,
            PageRouteAction::End => Self::End,
        }
    }
}

/// `{"type":"westplay","open":true}`: open (or close) WestPlay on the truck's screen.
pub(crate) fn westplay_message(open: bool) -> String {
    serde_json::json!({ "type": "westplay", "open": open }).to_string()
}

/// The suspension's auto reset as the games' options have it, looked at now and then: set there as the player chose
/// once the games are closed (they write their options back as they close).
#[derive(Default)]
pub(crate) struct SuspensionOption {
    /// When it was last looked at (`None`: never, or the choice just changed), and whether it was there then.
    pub(crate) checked: Option<Instant>,
    pub(crate) applied: Option<bool>,
}

impl SuspensionOption {
    const EVERY: Duration = Duration::from_secs(5);

    /// Looked at again (every few seconds, or at once after a change): set if it can be; whether auto reset is there
    /// now, if that changed. Also syncs profile spring stiffness (`g_suspension_stiffness` /
    /// `g_cabin_suspension_stiffness`) when a non-Normal damping preset is active (owner 2026-11-22).
    pub(crate) fn check(&mut self, wanted: bool, damping: westplay_setup::low_suspension::Damping) -> Option<bool> {
        if self.checked.is_some_and(|at| at.elapsed() < Self::EVERY) {
            return None;
        }
        self.checked = Some(Instant::now());
        let mut now = westplay_setup::suspension::auto_reset().unwrap_or(true) == wanted;
        if !now && westplay_setup::suspension::set_auto_reset(wanted) {
            log!("[suspension] the game's auto reset set {} in its options", if wanted { "on" } else { "off" });
            now = westplay_setup::suspension::auto_reset().unwrap_or(true) == wanted;
        }
        if !westplay_setup::suspension::stiffness_applied(damping)
            && westplay_setup::suspension::set_stiffness(damping)
        {
            log!("[suspension] the profiles' spring stiffness set for {damping:?}");
        }
        (self.applied != Some(now)).then(|| {
            self.applied = Some(now);
            now
        })
    }
}

pub(crate) fn parse_page_message(message: &str) -> Option<PageMessage> {
    serde_json::from_str(message).ok()
}

/// What the player's latest save says, for the page: `{"type":"garages","owned":["calais",...],
/// "headquarters":"calais"}` (the cities whose garages they own, and their headquarters', `null` if none),
/// `{"type":"mapBlock","hvt":true,"language":"tr_tr"}` (they play on a map by HVT, which WestPlay
/// doesn't allow, and the game's language to say so in), and `{"type":"timeZones","on":true}` (their
/// profile has the game's time zones on: the clock is the time where the truck is).
pub(crate) fn player_messages_for(player: &Player) -> Vec<String> {
    let garages = &player.garages;
    vec![
        serde_json::json!({ "type": "garages", "owned": garages.owned, "headquarters": garages.headquarters })
            .to_string(),
        serde_json::json!({ "type": "mapBlock", "hvt": player.hvt_map, "language": player.language }).to_string(),
        serde_json::json!({ "type": "timeZones", "on": player.time_zones }).to_string(),
    ]
}

/// The game's weather for the page:
/// `{"type":"weather","weather":{"now":"clear","coming":"rain","changeIn":102,"wetness":0}}` (the weather
/// there is and the one it's turning to, game minutes to its next change and how wet the roads are in
/// percent, each `null` when not read), or `{"type":"weather","weather":null}` when it can't be read.
pub(crate) fn weather_message_for(weather: Option<Weather>) -> String {
    let sky = |sky: Sky| match sky {
        Sky::Clear => "clear",
        Sky::Rain => "rain",
    };
    let weather = weather.map(|w| {
        serde_json::json!({ "now": sky(w.now), "coming": sky(w.coming), "changeIn": w.change_in, "wetness": w.wetness })
    });
    serde_json::json!({ "type": "weather", "weather": weather }).to_string()
}

/// The game's route for the page: `{"type":"route","id":5,"nodes":[[x,z,forward x,forward z,distance
/// left],...]}` (its map nodes in order, metres; `"nodes":null` without a route), `{"type":"routePaths",
/// "id":5,"paths":[[2,[[x,z],...]],...],"maneuvers":[[2,"roundabout",-90.0,3],...],"shifts":[[3,6.5],...]}` (the ways through its
/// junctions and the turns there, each by the node it starts at: the turn, its angle, a roundabout's exit)
/// and `{"type":"routeNext","next":3}` (the next node ahead of the truck).
pub(crate) fn route_message_for(update: &RouteUpdate) -> String {
    match update {
        RouteUpdate::Route { id, nodes, .. } => {
            let nodes: Vec<[f32; 5]> = nodes
                .iter()
                .map(|n| [n.position[0], n.position[1], n.forward[0], n.forward[1], n.distance_left])
                .collect();
            serde_json::json!({ "type": "route", "id": id, "nodes": nodes }).to_string()
        }
        RouteUpdate::Paths { id, paths, maneuvers, shifts } => {
            let maneuvers: Vec<serde_json::Value> = maneuvers
                .iter()
                .map(|(span, maneuver)| {
                    let exit = match maneuver.turn {
                        Turn::Roundabout(exit) => Some(exit),
                        _ => None,
                    };
                    serde_json::json!([span, maneuver.turn.name(), maneuver.angle.round(), exit])
                })
                .collect();
            let shifts: Vec<(usize, f32)> =
                shifts.iter().map(|&(node, shift)| (node, (shift * 100.0).round() / 100.0)).collect();
            serde_json::json!({ "type": "routePaths", "id": id, "paths": paths, "maneuvers": maneuvers, "shifts": shifts })
                .to_string()
        }
        RouteUpdate::Next(next) => serde_json::json!({ "type": "routeNext", "next": next }).to_string(),
        RouteUpdate::None => serde_json::json!({ "type": "route", "id": null, "nodes": null }).to_string(),
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_quick_place_with_papers_or_the_keypad_opens_the_backpack() {
        let message = serde_json::from_str::<HandsetMessage>(r#"{"type":"openBackpack"}"#);
        assert!(matches!(message, Ok(HandsetMessage::OpenBackpack)), "{message:?}");
    }

    #[test]
    fn the_shops_page_is_opened_and_its_basket_read() {
        let none = [0; westplay_shared::needs::HAD_ITEMS.len()];
        assert!(paper_message(Some(westplay_shared::NOTE_SHOP), none, [None; westplay_shared::needs::HAD_ITEMS.len()]).contains(r#""basket":null,"stage":"shop","stock":null"#));
        let mut two = none;
        two[1] = 2;
        assert!(paper_message(Some(westplay_shared::NOTE_SHOP), two, [Some(3); westplay_shared::needs::HAD_ITEMS.len()]).contains(r#""basket":{"agua":2}"#));
        assert!(paper_message(Some(westplay_shared::NOTE_PICKUP), two, [Some(3); westplay_shared::needs::HAD_ITEMS.len()]).contains(r#""basket":null"#));
        let pay = r#"{"type":"shopPay","id":7,"amount":22,"detail":"2x Café"}"#;
        assert_eq!(
            serde_json::from_str::<HandsetMessage>(pay).unwrap(),
            HandsetMessage::ShopPay { id: 7, amount: 22, detail: "2x Café".into() }
        );
        assert!(serde_json::from_str::<HandsetMessage>(r#"{"type":"shopPay","id":7,"amount":-5,"detail":""}"#).is_err());
    }
}
