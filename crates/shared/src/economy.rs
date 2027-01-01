//! Economy, routing, fuel billing, job market, bank, and fleet RPC blocks shared between plugin and host.

use std::sync::atomic::{AtomicI32, AtomicU32, AtomicU64};

use crate::seqlock::{FixedStr, Plain, SeqLock};

/// The fuel filled by hand at a pump, as its meter said it (owner 2026-11-12: "pay at the attendant, on the phone"):
/// a number of its own (the host answers it, [`crate::HostBlock::fuel_paid`]), how much (litres, or gallons), the price for
/// one and the total, in the money the game's pump showed (its sign: `R$`, `$`, `€`).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FuelBill {
    pub id: u32,
    /// 1: the amount is gallons (the American game), 0: litres.
    pub gallons: u32,
    pub amount: f32,
    pub price: f32,
    pub total: f32,
    pub sign: FixedStr<8>,
}

/// [`crate::HostBlock::fuel_paid`]: the bill put down on the phone without paying (its id with this bit).
pub const FUEL_NOT_PAID: u32 = 0x8000_0000;

/// How many of the latest money events the bridge keeps: more than a player makes between two looks of the app.
pub const MONEY_EVENTS: usize = 16;

/// The money the game moved (the SDK's gameplay events): how many so far, and the latest of them, the `n`th at
/// `events[n % MONEY_EVENTS]`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MoneyEvents {
    pub count: u64,
    pub events: [MoneyEvent; MONEY_EVENTS],
}

/// One sum of money the game moved: what for ([`MoneyKind`]), how much (dollars, an expense negative), about what
/// (the cargo, the offence, where to), and when in the game (minutes, as `Telemetry::game_time`).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MoneyEvent {
    pub kind: u32,
    pub game_time: u32,
    pub amount: i64,
    pub detail: FixedStr<64>,
}

/// What a [`MoneyEvent`] was (its `kind`), as the SDK's gameplay event ids.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum MoneyKind {
    /// `job.delivered`: the job's revenue.
    Delivered = 1,
    /// `job.cancelled`: its penalty.
    Cancelled = 2,
    /// `player.fined`.
    Fined = 3,
    /// `player.tollgate.paid`.
    Toll = 4,
    /// `player.use.ferry`.
    Ferry = 5,
    /// `player.use.train`.
    Train = 6,
}

impl MoneyKind {
    pub const ALL: [MoneyKind; 6] =
        [Self::Delivered, Self::Cancelled, Self::Fined, Self::Toll, Self::Ferry, Self::Train];

    pub fn from_code(code: u32) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| *kind as u32 == code)
    }

    /// Its name for the pages (`delivered`…).
    pub fn name(self) -> &'static str {
        match self {
            Self::Delivered => "delivered",
            Self::Cancelled => "cancelled",
            Self::Fined => "fined",
            Self::Toll => "toll",
            Self::Ferry => "ferry",
            Self::Train => "train",
        }
    }
}

/// A change to the game's GPS route the app asks for (Maps' search: go, add a stop, end the route): the app
/// writes the request, the plugin the answer. The game's own route: its waypoints, on its map, planned by
/// its GPS, changed there as any other.
#[repr(C)]
pub struct RouteBlock {
    /// What to do (a [`RouteAction`] code) and at which map node (its uid, as in the map's files), both
    /// written before `request` changes.
    pub action: AtomicU32,
    pub node: AtomicU64,
    /// Incremented by the app for each new request.
    pub request: AtomicU32,
    /// The plugin: the `request` it last answered, and how (a [`RouteAnswer`] code), `answer` written first.
    pub answered: AtomicU32,
    pub answer: AtomicI32,
    /// [`RouteAction::Follow`]'s waypoints (map node uids), in route order: the first `via_count`, written
    /// before `request` changes.
    pub vias: [AtomicU64; MAX_VIAS],
    pub via_count: AtomicU32,
}

/// The most waypoints a [`RouteAction::Follow`] holds a route with: the game takes ten, the destination one of
/// them.
pub const MAX_VIAS: usize = 9;

/// What the app asks of the game's route.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum RouteAction {
    /// A waypoint at the node, before a job's destination.
    AddStop = 1,
    /// The route to the node alone (as the game's map with a single waypoint); not while on a job, whose
    /// destination the game keeps.
    Go = 2,
    /// No more waypoints: to a job's destination still, or no route at all.
    End = 3,
    /// The route to the node through the waypoints `vias` (in order), as WestPlay planned it: the route the
    /// player picked, held by them. Not while on a job.
    Follow = 4,
}

impl RouteAction {
    pub fn from_code(code: u32) -> Option<Self> {
        [Self::AddStop, Self::Go, Self::End, Self::Follow].into_iter().find(|action| *action as u32 == code)
    }
}

/// How the plugin answered a route request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum RouteAnswer {
    Done = 1,
    /// Already one of the route's waypoints.
    AlreadyThere = 2,
    /// On a job, whose destination the game keeps: only stops can be added.
    OnJob = -5,
    /// The route has as many waypoints as the game allows.
    Full = -3,
    /// The game has no node with that uid.
    NoSuchNode = -2,
    /// The game's code isn't the version WestPlay knows: nothing was done.
    Unsupported = -1,
    /// The game's route wasn't as expected, or the request made no sense: nothing was done.
    Unexpected = -4,
}

impl RouteAnswer {
    pub fn from_code(code: i32) -> Option<Self> {
        [Self::Done, Self::AlreadyThere, Self::OnJob, Self::Full, Self::NoSuchNode, Self::Unsupported, Self::Unexpected]
            .into_iter()
            .find(|answer| *answer as i32 == code)
    }
}

/// Live in-memory job market file written atomically by the plugin inside `Documents\WestPlay\` when the phone
/// app refreshes the job board.
pub const JOB_MARKET_FILE: &str = "job_market.json";

/// Phone Job Market (Bolsa de Fretes) RPC block: the host asks the plugin to snapshot live Freight / Cargo / Quick
/// offers or accept a chosen offer on the game's main thread without opening the game menu or restarting.
#[repr(C)]
pub struct JobMarketBlock {
    /// Action requested by the host ([`JobMarketAction`]).
    pub action: AtomicU32,
    /// Market tab for `Accept` ([`JobMarketMode`]).
    pub mode: AtomicU32,
    /// Live `company_u*` pointer from the latest snapshot (re-validated against live `economy_u->companies`).
    pub company_ptr: AtomicU64,
    /// Live `job_offer_data_u*` / `cargo_offer_data_u*` pointer from the latest snapshot (re-validated before call).
    pub offer_ptr: AtomicU64,
    /// Incremented by the host (Release) after setting the fields above.
    pub request: AtomicU32,
    /// Set to `request` by the plugin (Release) after writing `answer` (and `snapshot_seq` on Refresh).
    pub answered: AtomicU32,
    /// Result code ([`JobMarketAnswer`]).
    pub answer: AtomicI32,
    /// Incremented whenever the plugin writes a fresh [`JOB_MARKET_FILE`].
    pub snapshot_seq: AtomicU32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum JobMarketAction {
    /// Read live offers from `economy_u->companies` and write [`JOB_MARKET_FILE`].
    Refresh = 1,
    /// Accept `(company_ptr, offer_ptr)` in `mode` directly via the game's native take-job function.
    Accept = 2,
    /// Cancel the player's currently active job via the game's native `cancel_player_job` function.
    Cancel = 3,
}

impl JobMarketAction {
    pub fn from_code(code: u32) -> Option<Self> {
        [Self::Refresh, Self::Accept, Self::Cancel].into_iter().find(|a| *a as u32 == code)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum JobMarketMode {
    /// Freight Market (frete normal com caminhão próprio e carreta da empresa).
    Freight = 0,
    /// Cargo Market (mercado de cargas com carreta própria acoplada).
    Cargo = 1,
    /// Quick Job (trabalho rápido com caminhão da empresa).
    Quick = 2,
}

impl JobMarketMode {
    pub fn from_code(code: u32) -> Option<Self> {
        [Self::Freight, Self::Cargo, Self::Quick].into_iter().find(|m| *m as u32 == code)
    }

    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "freight" => Some(Self::Freight),
            "cargo" => Some(Self::Cargo),
            "quick" => Some(Self::Quick),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Freight => "freight",
            Self::Cargo => "cargo",
            Self::Quick => "quick",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum JobMarketAnswer {
    Ok = 1,
    Unsupported = -1,
    Multiplayer = -2,
    OnJob = -3,
    NoTruck = -4,
    NoTrailer = -5,
    OfferExpired = -6,
    NotReady = -7,
    Failed = -8,
}

impl JobMarketAnswer {
    pub fn from_code(code: i32) -> Option<Self> {
        [
            Self::Ok,
            Self::Unsupported,
            Self::Multiplayer,
            Self::OnJob,
            Self::NoTruck,
            Self::NoTrailer,
            Self::OfferExpired,
            Self::NotReady,
            Self::Failed,
        ]
        .into_iter()
        .find(|a| *a as i32 == code)
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::Unsupported => "unsupported",
            Self::Multiplayer => "multiplayer",
            Self::OnJob => "onJob",
            Self::NoTruck => "noTruck",
            Self::NoTrailer => "noTrailer",
            Self::OfferExpired => "offerExpired",
            Self::NotReady => "notReady",
            Self::Failed => "failed",
        }
    }
}

/// Maximum number of active bank loans mirrored live from `bank_u->loans`.
pub const LIVE_LOANS_MAX: usize = 16;
/// Maximum number of bank loan offers mirrored live from `bank_data_u->loan_offers`.
pub const LIVE_OFFERS_MAX: usize = 16;

/// One active in-game bank loan read live from `bank_loan_u`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LiveLoan {
    /// Remaining principal owed (`bank_loan_u::amount`).
    pub amount: i64,
    /// Initial loan amount (`bank_loan_u::original_amount`).
    pub original_amount: i64,
    /// Exact daily installment (principal + interest) computed with ETS2/ATS's native formula.
    pub daily_payment: i64,
    /// Daily principal reduction (`ceil(original_amount / days_total)`).
    pub daily_principal: i64,
    /// Game time (minutes) when the loan was taken (`bank_loan_u::time_stamp`).
    pub time_stamp: u32,
    /// Duration in weeks (`bank_loan_u::duration`, e.g. 5 = 35 days, 10 = 70 days).
    pub duration_weeks: u32,
    /// Annual interest rate (e.g. `0.12` = 12%).
    pub interest_rate: f32,
    /// Total daily installments (`duration_weeks * 7`).
    pub days_total: u32,
    /// Daily installments already paid.
    pub days_paid: u32,
    /// Daily installments still remaining.
    pub days_remaining: u32,
    /// 1 if the player currently has enough funds to pay off this loan (`money_account >= amount + min_after_repay`).
    pub can_repay: u32,
    pub _pad: u32,
}

/// One in-game bank loan offer read live from `bank_data_u->loan_offers`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LiveLoanOffer {
    pub amount: i64,
    pub daily_payment: i64,
    pub total_repayment: i64,
    pub index: u32,
    /// Duration in weeks (`bank_loan_data_u::duration`; days = `duration_weeks * 7`).
    pub duration_weeks: u32,
    pub interest_rate: f32,
    /// 1 if the player can take this loan right now (`app_enabled` and fits in `available_credit`).
    pub can_take: u32,
}

/// Live snapshot of the game's `bank_u` & `bank_data_u`, updated continuously by the plugin in memory.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LiveBank {
    /// 1 when populated from a live running game's `economy_u->bank`.
    pub valid: u32,
    /// 1 when the in-game bank is unlocked (`bank_u::app_enabled != 0`).
    pub app_enabled: u32,
    pub game_time: u32,
    pub payment_timer: u32,
    /// Exact live in-game account balance (`bank_u::money_account`).
    pub balance: i64,
    /// Total maximum credit line (`bank_u::loan_limit`).
    pub loan_limit: i64,
    /// Remaining credit available to borrow right now.
    pub available_credit: i64,
    /// Minimum balance the game requires to remain after repaying a loan (`bank_data_u::min_after_loan_repay`).
    pub min_after_repay: i32,
    pub loans_count: u32,
    pub offers_count: u32,
    pub _pad: u32,
    pub loans: [LiveLoan; LIVE_LOANS_MAX],
    pub offers: [LiveLoanOffer; LIVE_OFFERS_MAX],
}

impl Default for LiveBank {
    fn default() -> Self {
        Self {
            valid: 0,
            app_enabled: 0,
            game_time: 0,
            payment_timer: 0,
            balance: 0,
            loan_limit: 0,
            available_credit: 0,
            min_after_repay: 0,
            loans_count: 0,
            offers_count: 0,
            _pad: 0,
            loans: [LiveLoan::default(); LIVE_LOANS_MAX],
            offers: [LiveLoanOffer::default(); LIVE_OFFERS_MAX],
        }
    }
}

/// Phone Nupay live Bank RPC & telemetry block: keeps balance, active loans, and game loan offers synced
/// directly from memory and lets the player take or repay loans immediately without restarting the game.
#[repr(C)]
pub struct BankBlock {
    pub live: SeqLock<LiveBank>,
    /// Incremented whenever `live` changes so the host can detect updates cheaply.
    pub live_seq: AtomicU32,
    /// Requested RPC action ([`BankAction`]).
    pub action: AtomicU32,
    /// Offer index for `TakeLoan`, active loan index for `RepayLoan`, or how much for `Pay`.
    pub index: AtomicU32,
    pub request: AtomicU32,
    pub answered: AtomicU32,
    pub answer: AtomicI32,
}

/// The most one `BankAction::Pay` takes (the game's money).
pub const PAY_MOST: u32 = 5_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum BankAction {
    Refresh = 1,
    TakeLoan = 2,
    RepayLoan = 3,
    /// Something bought on foot (the station's shop, owner 2026-12-28): `index` is how much, in the game's money.
    Pay = 4,
}

impl BankAction {
    pub fn from_code(code: u32) -> Option<Self> {
        [Self::Refresh, Self::TakeLoan, Self::RepayLoan, Self::Pay].into_iter().find(|a| *a as u32 == code)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum BankAnswer {
    Ok = 1,
    Unsupported = -1,
    Multiplayer = -2,
    Locked = -3,
    LimitExceeded = -4,
    InsufficientFunds = -5,
    InvalidIndex = -6,
    NotReady = -7,
    Failed = -8,
}

impl BankAnswer {
    pub fn from_code(code: i32) -> Option<Self> {
        [
            Self::Ok,
            Self::Unsupported,
            Self::Multiplayer,
            Self::Locked,
            Self::LimitExceeded,
            Self::InsufficientFunds,
            Self::InvalidIndex,
            Self::NotReady,
            Self::Failed,
        ]
        .into_iter()
        .find(|a| *a as i32 == code)
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::Unsupported => "unsupported",
            Self::Multiplayer => "multiplayer",
            Self::Locked => "locked",
            Self::LimitExceeded => "limitExceeded",
            Self::InsufficientFunds => "insufficientFunds",
            Self::InvalidIndex => "invalidIndex",
            Self::NotReady => "notReady",
            Self::Failed => "failed",
        }
    }
}

/// Live in-memory fleet/garage snapshot file written atomically by the plugin inside `Documents\WestPlay\`.
pub const FLEET_FILE: &str = "fleet.json";

/// The photos the plugin takes of the player's own truck and trailers, in MaxDevMod's Documents folder (the phone's
/// garage app shows them).
pub const FLEET_PHOTOS_FOLDER: &str = "fotos";
/// The phone's gallery (its Câmera app's photos), inside [`FLEET_PHOTOS_FOLDER`].
pub const GALLERY_FOLDER: &str = "galeria";

/// The last photo taken in the game's view: saved in [`GALLERY_FOLDER`], the player went back without one, or it
/// couldn't be taken (`PluginBlock::photo_state`'s low byte).
pub const PHOTO_SAVED: u32 = 1;
pub const PHOTO_CANCELLED: u32 = 2;
pub const PHOTO_FAILED: u32 = 3;

/// `PluginBlock::photo_state` after `previous`, with `outcome` ([`PHOTO_SAVED`]…): one more photo.
pub fn photo_state(previous: u32, outcome: u32) -> u32 {
    (((previous >> 8).wrapping_add(1)) << 8) | (outcome & 0xFF)
}

/// A gallery photo's file name for the moment it was taken (`2026-12-06_15-58-03`), without its extension.
pub fn gallery_photo_name(year: u32, month: u32, day: u32, hour: u32, minute: u32, second: u32) -> String {
    format!("{year:04}-{month:02}-{day:02}_{hour:02}-{minute:02}-{second:02}")
}

/// A vehicle's photo's file name, by its plate (the SDK and the fleet write a plate each their own way: `"DV 456EZ   "`,
/// `"FHE - 6715"`; only its letters and digits count). `None` without a plate.
pub fn fleet_photo_file(country: &str, plate: &str) -> Option<String> {
    let plate: String = plate.chars().filter(char::is_ascii_alphanumeric).map(|c| c.to_ascii_uppercase()).collect();
    if plate.is_empty() {
        return None;
    }
    let country: String = country.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
    Some(format!("{}_{plate}.jpg", country.to_ascii_lowercase()))
}

/// Phone "Minha Empresa / Garagem" RPC block: browse owned trucks, trailers, and garages, switch trucks,
/// attach/store owned trailers, and upgrade garage capacity live in memory without restarting the game.
#[repr(C)]
pub struct FleetBlock {
    pub action: AtomicU32,
    /// Live `vehicle_u*` / `trailer_u*` / `garage_u*` pointer from the latest snapshot (re-validated before call).
    pub target_ptr: AtomicU64,
    pub request: AtomicU32,
    pub answered: AtomicU32,
    pub answer: AtomicI32,
    pub snapshot_seq: AtomicU32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum FleetAction {
    Refresh = 1,
    DriveTruck = 2,
    UseTrailer = 3,
    StoreTrailer = 4,
    UpgradeGarage = 5,
}

impl FleetAction {
    pub fn from_code(code: u32) -> Option<Self> {
        [Self::Refresh, Self::DriveTruck, Self::UseTrailer, Self::StoreTrailer, Self::UpgradeGarage]
            .into_iter()
            .find(|a| *a as u32 == code)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum FleetAnswer {
    Ok = 1,
    Unsupported = -1,
    Multiplayer = -2,
    OnJob = -3,
    AlreadyActive = -4,
    InsufficientFunds = -5,
    AlreadyMax = -6,
    NotFound = -7,
    NotReady = -8,
    Failed = -9,
}

impl FleetAnswer {
    pub fn from_code(code: i32) -> Option<Self> {
        [
            Self::Ok,
            Self::Unsupported,
            Self::Multiplayer,
            Self::OnJob,
            Self::AlreadyActive,
            Self::InsufficientFunds,
            Self::AlreadyMax,
            Self::NotFound,
            Self::NotReady,
            Self::Failed,
        ]
        .into_iter()
        .find(|a| *a as i32 == code)
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::Unsupported => "unsupported",
            Self::Multiplayer => "multiplayer",
            Self::OnJob => "onJob",
            Self::AlreadyActive => "alreadyActive",
            Self::InsufficientFunds => "insufficientFunds",
            Self::AlreadyMax => "alreadyMax",
            Self::NotFound => "notFound",
            Self::NotReady => "notReady",
            Self::Failed => "failed",
        }
    }
}

// SAFETY: plain numbers and bytes, any bits a value.
unsafe impl Plain for FuelBill {}
// SAFETY: integers and byte strings only (see `Plain`); a count read torn only says which events are new.
unsafe impl Plain for MoneyEvents {}
// SAFETY: plain integers and floats only (see `Plain`); counts are bounded by `LIVE_LOANS_MAX` / `LIVE_OFFERS_MAX`.
unsafe impl Plain for LiveBank {}

#[cfg(test)]
mod fleet_photo_tests {
    use super::fleet_photo_file;

    #[test]
    fn the_sdks_plate_and_the_fleets_name_the_same_photo() {
        assert_eq!(fleet_photo_file("brasil", "DV 456EZ   "), fleet_photo_file("brasil", "DV456EZ"));
        assert_eq!(fleet_photo_file("parana", "FHE - 6715").as_deref(), Some("parana_FHE6715.jpg"));
        assert_eq!(super::photo_state(super::photo_state(0, super::PHOTO_SAVED), super::PHOTO_CANCELLED), 0x202);
        assert_eq!(super::gallery_photo_name(2026, 12, 6, 15, 8, 3), "2026-12-06_15-08-03");
        assert_eq!(fleet_photo_file("brasil", "  "), None);
    }
}
