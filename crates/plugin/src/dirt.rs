//! Phase 1: Real-time Truck & Trailer Dirt/Mud Simulation Engine (pure CPU telemetry, zero GPU impact).
//!
//! Tracks independent surface-driven dirt accumulation (`dust`, `mud`, `grime`, `wetness`) for the player's
//! tractor and up to 4 coupled trailers using official SCS Telemetry SDK channels:
//! - `SCS_TELEMETRY_CONFIG_substances` -> maps each numeric substance index to `SurfaceKind`
//! - `truck.wheel.substance[i]` & `trailer.wheel.substance[i]` -> exact road surface under each wheel
//! - `truck.speed`, `paused`, `trailer.connected`, and rain/wetness state.
//!
//! Includes rate-limited diagnostic logging and unit tests so Phase 1 can be verified in-game
//! before Phase 2 adds the D3D11 deferred 3D projection pass.

use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

use crate::{bridge, log};

/// Maximum coupled trailers tracked independently (primary trailer 0 + 3 extra trailers).
pub const MAX_TRAILERS: usize = 4;
/// Total vehicle units (`0` = tractor, `1..=4` = trailers).
pub const MAX_UNITS: usize = 5;
/// 3D per-unit wash/foam mask resolution (`16 × 12 × 32`, 2 bytes per voxel = `R8G8_UNORM`: `[washed, foam]`).
/// Sampled with hardware trilinear filtering so the 1st-person WAP pressure washer applies creamy white
/// snow-foam first and rinses dirt clean **only** where soap has been applied!
pub const WASH_NX: usize = 16;
pub const WASH_NY: usize = 12;
pub const WASH_NZ: usize = 32;
pub const WASH_VOXELS: usize = WASH_NX * WASH_NY * WASH_NZ;
/// Fraction of the reachable exterior shell that triggers automatic 100% completion once rinsed.
const WASH_COMPLETE_THRESHOLD: f32 = 0.72;

struct WashGrid {
    /// Interleaved `[washed, foam]` bytes for GPU `R8G8_UNORM` upload (`WASH_VOXELS * 2` bytes).
    voxels: Vec<u8>,
    /// Peak soap coverage (`0..=255`) per voxel: dirt can only be rinsed clean up to the level soaped!
    soaped: Vec<u8>,
    version: u64,
    dirty_acc: f32,
}

impl Default for WashGrid {
    fn default() -> Self {
        Self {
            voxels: vec![0u8; WASH_VOXELS * 2],
            soaped: vec![0u8; WASH_VOXELS],
            version: 1,
            dirty_acc: 0.0,
        }
    }
}

impl WashGrid {
    fn reset(&mut self) {
        if self.voxels.iter().any(|&v| v != 0) || self.soaped.iter().any(|&v| v != 0) {
            self.voxels.fill(0);
            self.soaped.fill(0);
            self.dirty_acc = 0.0;
            self.version = self.version.wrapping_add(1);
        }
    }

    fn has_foam(&self) -> bool {
        self.voxels.chunks_exact(2).any(|px| px[1] > 4)
    }

    /// Gradually fades previously washed/soaped voxels back to 0 when new road dirt builds up on top.
    fn decay(&mut self, amount: f32) {
        if amount <= 0.0 || (!self.voxels.iter().any(|&v| v != 0) && !self.soaped.iter().any(|&v| v != 0)) {
            return;
        }
        self.dirty_acc += amount * 255.0;
        if self.dirty_acc >= 2.0 {
            let sub = self.dirty_acc.floor().min(255.0) as u8;
            self.dirty_acc -= f32::from(sub);
            for px in self.voxels.chunks_exact_mut(2) {
                px[0] = px[0].saturating_sub(sub);
                px[1] = px[1].saturating_sub(sub.saturating_mul(2));
            }
            for s in &mut self.soaped {
                *s = s.saturating_sub(sub);
            }
            self.version = self.version.wrapping_add(1);
        }
    }

    /// Applies either Snow-Foam soap (`soap_mode == true`) or High-Pressure Water Rinse (`soap_mode == false`)
    /// centered at `uvw` (`0..=1` in unit bounds).
    /// - **Soap mode**: coats the truck/trailer in creamy white foam (`foam -> 255`, `soaped -> 255`).
    /// - **Water rinse mode**: rinses away foam (`foam -> 0`) and cleans dirt (`washed -> up to soaped`).
    ///   Unsoaped mud (`soaped == 0`) resists pure water (capped at ~11% superficial dust rinse), so you
    ///   must apply soap first and then rinse with water!
    fn spray(&mut self, uvw: [f32; 3], dt: f32, is_trailer: bool, soap_mode: bool) -> bool {
        let dt = dt.clamp(0.0, 0.1);
        if dt <= 0.0 {
            return false;
        }
        let rx = if soap_mode { 0.34f32 } else { 0.30f32 };
        let ry = if soap_mode { 0.32f32 } else { 0.28f32 };
        let rz = if is_trailer {
            if soap_mode { 0.15f32 } else { 0.13f32 }
        } else if soap_mode {
            0.23f32
        } else {
            0.20f32
        };
        let strength = 255.0 * if soap_mode { 3.2 } else { 2.9 } * dt;

        let cx = uvw[0].clamp(0.0, 1.0);
        let cy = uvw[1].clamp(0.0, 1.0);
        let cz = uvw[2].clamp(0.0, 1.0);

        let x0 = (((cx - rx) * WASH_NX as f32).floor().max(0.0) as usize).min(WASH_NX - 1);
        let x1 = (((cx + rx) * WASH_NX as f32).ceil().min((WASH_NX - 1) as f32) as usize).min(WASH_NX - 1);
        let y0 = (((cy - ry) * WASH_NY as f32).floor().max(0.0) as usize).min(WASH_NY - 1);
        let y1 = (((cy + ry) * WASH_NY as f32).ceil().min((WASH_NY - 1) as f32) as usize).min(WASH_NY - 1);
        let z0 = (((cz - rz) * WASH_NZ as f32).floor().max(0.0) as usize).min(WASH_NZ - 1);
        let z1 = (((cz + rz) * WASH_NZ as f32).ceil().min((WASH_NZ - 1) as f32) as usize).min(WASH_NZ - 1);

        let mut changed = false;
        for z in z0..=z1 {
            let dz = ((z as f32 + 0.5) / WASH_NZ as f32 - cz) / rz;
            let dz2 = dz * dz;
            if dz2 >= 1.0 {
                continue;
            }
            for y in y0..=y1 {
                let dy = ((y as f32 + 0.5) / WASH_NY as f32 - cy) / ry;
                let dyz2 = dz2 + dy * dy;
                if dyz2 >= 1.0 {
                    continue;
                }
                let row = (z * WASH_NY + y) * WASH_NX;
                for x in x0..=x1 {
                    let dx = ((x as f32 + 0.5) / WASH_NX as f32 - cx) / rx;
                    let d2 = dyz2 + dx * dx;
                    if d2 >= 1.0 {
                        continue;
                    }
                    let falloff = (1.0 - d2).powi(2);
                    let delta = (strength * falloff).ceil().max(1.0) as u8;
                    let idx = row + x;
                    let pair = &mut self.voxels[idx * 2..idx * 2 + 2];
                    let s_slot = &mut self.soaped[idx];
                    if soap_mode {
                        let next_f = pair[1].saturating_add(delta);
                        let next_s = (*s_slot).max(next_f);
                        if next_f != pair[1] || next_s != *s_slot {
                            pair[1] = next_f;
                            *s_slot = next_s;
                            changed = true;
                        }
                    } else {
                        // Rinse away visible soap foam AND clean dirt up to how thoroughly this area was soaped.
                        let rinse_foam = delta.saturating_mul(2);
                        let next_f = pair[1].saturating_sub(rinse_foam);
                        // Without soap (`soaped == 0`), water alone only rinses ~11% loose dust (`cap = 28`);
                        // once soaped, water rinses cleanly up to `soaped` (100% clean!).
                        let cap = (*s_slot).max(28);
                        let next_w = pair[0].saturating_add(delta).min(cap);
                        if next_f != pair[1] || next_w != pair[0] {
                            pair[1] = next_f;
                            pair[0] = next_w;
                            changed = true;
                        }
                    }
                }
            }
        }
        if changed {
            self.version = self.version.wrapping_add(1);
        }
        changed
    }

    /// Fraction (`0.0..=1.0`) of the reachable exterior shell washed clean **and** rinsed of foam.
    fn reachable_ratio(&self) -> f32 {
        let mut sum = 0u64;
        let mut count = 0u64;
        for z in 1..(WASH_NZ - 1) {
            for y in 0..7 {
                let row = (z * WASH_NY + y) * WASH_NX;
                for x in 1..(WASH_NX - 1) {
                    let on_shell = x <= 3 || x >= WASH_NX - 4 || z <= 3 || z >= WASH_NZ - 4;
                    if on_shell {
                        let idx = row + x;
                        let washed = self.voxels[idx * 2];
                        let foam = self.voxels[idx * 2 + 1];
                        // Require rinsing the foam off too before counting a voxel as 100% finished.
                        sum += u64::from(washed.saturating_sub(foam / 2));
                        count += 255;
                    }
                }
            }
        }
        if count == 0 { 0.0 } else { (sum as f32 / count as f32).clamp(0.0, 1.0) }
    }
}

/// Classified road surface under a wheel from SCS `substances` config names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SurfaceKind {
    /// Clean paved road (asphalt, concrete, tarmac, bridge, metal, wood).
    Paved = 0,
    /// Dry loose surface (dirt, gravel, sand, grass, terrain, shoulder, offroad).
    Dusty = 1,
    /// Heavy wet/muddy surface (mud, clay, swamp, water, puddle, snow, slush).
    Muddy = 2,
}

impl SurfaceKind {
    /// Classifies an SCS substance name (e.g. `"asphalt"`, `"dirt"`, `"gravel"`, `"mud"`, `"grass"`).
    pub fn from_name(name: &str) -> Self {
        let lower = name.to_ascii_lowercase();
        if ["mud", "clay", "swamp", "water", "puddle", "snow", "slush", "wet_dirt"]
            .iter()
            .any(|k| lower.contains(k))
        {
            Self::Muddy
        } else if ["dirt", "gravel", "sand", "soil", "earth", "grass", "terrain", "field", "offroad", "shoulder", "forest"]
            .iter()
            .any(|k| lower.contains(k))
        {
            Self::Dusty
        } else {
            Self::Paved
        }
    }
}

/// Accumulation intensity preset (configurable from the phone).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DirtIntensity {
    Off,
    Light,
    Realistic,
    Intense,
    Test,
}

impl DirtIntensity {
    fn from_u32(v: u32) -> Self {
        match v & 0x7 {
            0 => Self::Off,
            1 => Self::Light,
            3 => Self::Intense,
            4 => Self::Test,
            _ => Self::Realistic,
        }
    }

    fn multiplier(self) -> f32 {
        match self {
            Self::Off => 0.0,
            // Tuned so Light / Realistic / Intense build up naturally over real trips instead of saturating in seconds;
            // Test keeps high speed strictly for quick testing of dirt & WAP washing.
            Self::Light => 0.12,
            Self::Realistic => 0.28,
            Self::Intense => 0.65,
            Self::Test => 3.0,
        }
    }
}

/// Independent dirt layers for a single vehicle unit (tractor or one trailer).
#[derive(Debug, Clone, Copy, Default)]
pub struct UnitDirt {
    /// Dry tan/ochre dust (0.0..=1.0).
    pub dust: f32,
    /// Heavy dark-brown mud on lower body & wheel arches (0.0..=1.0).
    pub mud: f32,
    /// Dark grey wet-asphalt road spray / soot (0.0..=1.0).
    pub grime: f32,
    /// Current moisture level of the dirt (0.0 = dry matte, 1.0 = wet glossy dark).
    pub wetness: f32,
    /// Tire tread cleanliness (0.0 = muddy tread, 1.0 = tread worn clean by rolling on paved asphalt).
    pub tread_clean: f32,
}

impl UnitDirt {
    /// Combined visual dirt level in `0.0..=1.0` for HUD/phone percentage display.
    pub fn total(&self) -> f32 {
        (self.dust * 0.65 + self.mud * 1.0 + self.grime * 0.75).clamp(0.0, 1.0)
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// Advances dirt simulation for one unit over `dt` seconds.
    pub fn step(&mut self, dt: f32, speed_mps: f32, rain: f32, surface: SurfaceKind, mult: f32) {
        if dt <= 0.0 || !dt.is_finite() || mult <= 0.0 {
            return;
        }
        let dt = dt.min(0.5);
        let speed = speed_mps.abs();
        let rain = rain.clamp(0.0, 1.0);

        // Wetness tracks rain quickly and dries gradually in dry weather / wind.
        let target_wet = if surface == SurfaceKind::Muddy {
            rain.max(0.85)
        } else {
            rain
        };
        let wet_rate = if target_wet > self.wetness { 0.08 } else { 0.012 + (speed / 30.0) * 0.02 };
        self.wetness = (self.wetness + (target_wet - self.wetness) * (wet_rate * dt).min(1.0)).clamp(0.0, 1.0);

        // Moving factor: 0 while stopped (< ~1.5 km/h), ramps smoothly up to highway speed (~80 km/h).
        if speed < 0.4 {
            // Heavy rain while parked gently rinses loose surface dust.
            if rain > 0.35 && self.dust > 0.0 {
                self.dust = (self.dust - 0.004 * rain * dt).max(0.0);
            }
            return;
        }
        let speed_factor = (speed / 22.2).clamp(0.08, 1.4);
        let k = dt * speed_factor * mult;
        let dist_m = speed * dt;

        match surface {
            SurfaceKind::Paved => {
                // Rolling on paved asphalt cleans the tire contact tread within ~100 m while sidewalls & chassis stay dirty.
                let clean_dist = if rain > 0.15 { 70.0 } else { 120.0 };
                self.tread_clean = (self.tread_clean + dist_m / clean_dist).clamp(0.0, 1.0);
                if rain > 0.15 {
                    // Wet asphalt road spray builds dark grime and slightly rinses dry dust.
                    self.grime = (self.grime + 0.0022 * rain * k).clamp(0.0, 1.0);
                    self.mud = (self.mud + 0.0004 * rain * k).clamp(0.0, 1.0);
                    self.dust = (self.dust - 0.0015 * rain * k).max(0.0);
                } else {
                    // Dry paved highway: very subtle dust & exhaust grime over long trips.
                    self.dust = (self.dust + 0.00018 * k).clamp(0.0, 1.0);
                    self.grime = (self.grime + 0.00012 * k).clamp(0.0, 1.0);
                }
            }
            SurfaceKind::Dusty => {
                self.tread_clean = (self.tread_clean - dist_m / 30.0).clamp(0.0, 1.0);
                if rain > 0.15 {
                    // Wet dirt/gravel turns into mud rapidly and converts existing dust into mud.
                    let converted = (self.dust * 0.06 * rain * dt).min(self.dust);
                    self.dust = (self.dust - converted).max(0.0);
                    self.mud = (self.mud + converted + 0.014 * (0.4 + rain) * k).clamp(0.0, 1.0);
                    self.grime = (self.grime + 0.002 * rain * k).clamp(0.0, 1.0);
                } else {
                    // Dry dirt/gravel road kicks up heavy dust quickly.
                    self.dust = (self.dust + 0.011 * k).clamp(0.0, 1.0);
                    self.mud = (self.mud + 0.0012 * k).clamp(0.0, 1.0);
                }
            }
            SurfaceKind::Muddy => {
                self.tread_clean = (self.tread_clean - dist_m / 20.0).clamp(0.0, 1.0);
                // Direct mud / swamp / puddle: fastest mud accumulation.
                self.mud = (self.mud + 0.022 * k).clamp(0.0, 1.0);
                self.grime = (self.grime + 0.004 * k).clamp(0.0, 1.0);
            }
        }
    }

    /// Gradually washes the unit over `dt` seconds (for realistic gas-station washing).
    pub fn wash_step(&mut self, dt: f32) -> bool {
        let rate = (dt.clamp(0.0, 0.5)) * 0.35;
        self.dust = (self.dust - rate).max(0.0);
        self.mud = (self.mud - rate * 0.85).max(0.0);
        self.grime = (self.grime - rate).max(0.0);
        self.wetness = (self.wetness + rate * 1.5).clamp(0.0, 1.0);
        self.total() <= 0.005
    }
}

struct State {
    substances: HashMap<u32, SurfaceKind>,
    truck_wheels: [u32; crate::reversing::MOST_WHEELS],
    trailer_wheels: [u32; crate::reversing::MOST_WHEELS],
    truck_id: String,
    truck: UnitDirt,
    trailers: [UnitDirt; MAX_TRAILERS],
    wash_grids: [WashGrid; MAX_UNITS],
    intensity: DirtIntensity,
    simulate_station: bool,
    at_wash_site: bool,
    washing: bool,
    last_wash_seq: u32,
    last_frame: Option<Instant>,
    last_save: Instant,
    last_surface: SurfaceKind,
    last_logged_bucket: u8,
    /// Smoothed `0.0..=1.0` factor indicating the truck/trailer is actively kicking up a trailing road-dust cloud.
    active_road_dust: f32,
    /// Exterior bodywork water-droplets intensity (`0` = Off by default, `1` = Light, `2` = Realistic, `3` = Heavy).
    rain_drops_intensity: u8,
    /// Session-only test toggle to preview rain droplets & wind flow on dry days.
    rain_drops_test: bool,
    /// Live bodywork water film / droplet wetness (`0.0..=1.0`), builds in rain/WAP/test and dries with wind.
    body_wetness: f32,
    /// Smoothed active rainfall intensity (`0.0..=1.0`).
    active_rain: f32,
    /// Smoothed forward relative wind (`speed_mps / 25.0`, clamped `-0.4..=1.3`).
    wind_speed: f32,
    /// Monotonic animation time in seconds for water droplet flow (pauses when game pauses).
    rain_time: f32,
}

impl Default for State {
    fn default() -> Self {
        Self {
            substances: HashMap::new(),
            truck_wheels: [0; crate::reversing::MOST_WHEELS],
            trailer_wheels: [0; crate::reversing::MOST_WHEELS],
            truck_id: String::new(),
            truck: UnitDirt::default(),
            trailers: [UnitDirt::default(); MAX_TRAILERS],
            wash_grids: std::array::from_fn(|_| WashGrid::default()),
            intensity: DirtIntensity::Off,
            simulate_station: true,
            at_wash_site: false,
            washing: false,
            last_wash_seq: 0,
            last_frame: None,
            last_save: Instant::now(),
            last_surface: SurfaceKind::Paved,
            last_logged_bucket: 0,
            active_road_dust: 0.0,
            rain_drops_intensity: 0,
            rain_drops_test: false,
            body_wetness: 0.0,
            active_rain: 0.0,
            wind_speed: 0.0,
            rain_time: 0.0,
        }
    }
}

/// Snapshot of live wind-reactive exterior bodywork rain-droplet physics for the GPU shader.
#[derive(Clone, Copy, Debug, Default)]
pub struct RainDropsState {
    pub wetness: f32,
    pub wind: f32,
    pub time: f32,
    pub scale: f32,
    pub active_rain: f32,
}

impl RainDropsState {
    pub fn is_visible(self) -> bool {
        self.scale > 0.01 && self.wetness > 0.015
    }
}

fn rain_intensity_scale(level: u8) -> f32 {
    match level {
        1 => 0.65,
        2 => 1.00,
        3 => 1.45,
        _ => 0.0,
    }
}

static STATE: LazyLock<Mutex<State>> = LazyLock::new(|| Mutex::new(State::default()));

/// Records the SDK's `substances` table (`index -> substance name`) from `SCS_TELEMETRY_EVENT_CONFIGURATION`.
pub fn set_substances(entries: &[(u32, String)]) {
    let mut s = STATE.lock().unwrap_or_else(|e| e.into_inner());
    s.substances.clear();
    let mut dusty = 0usize;
    let mut muddy = 0usize;
    for (idx, name) in entries {
        let kind = SurfaceKind::from_name(name);
        if kind == SurfaceKind::Dusty {
            dusty += 1;
        } else if kind == SurfaceKind::Muddy {
            muddy += 1;
        }
        s.substances.insert(*idx, kind);
    }
    log!(
        "dirt: {} substances mapped ({} dusty, {} muddy)",
        s.substances.len(),
        dusty,
        muddy
    );
}

/// Updates a single wheel's live substance index from `truck.wheel.substance[i]` or `trailer.wheel.substance[i]`.
pub fn set_wheel_substance(is_trailer: bool, wheel: usize, substance_index: u32) {
    let mut s = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let arr = if is_trailer { &mut s.trailer_wheels } else { &mut s.truck_wheels };
    if let Some(slot) = arr.get_mut(wheel) {
        *slot = substance_index;
    }
}

fn state_file_path() -> PathBuf {
    crate::log::game_dir().join("dirt_state.txt")
}

fn load_saved_dirt(truck_id: &str) -> Option<(UnitDirt, UnitDirt)> {
    if truck_id.is_empty() {
        return None;
    }
    let text = fs::read_to_string(state_file_path()).ok()?;
    for line in text.lines() {
        let mut parts = line.split('|');
        let id = parts.next()?.trim();
        if id != truck_id {
            continue;
        }
        let nums: Vec<f32> = parts.filter_map(|p| p.trim().parse::<f32>().ok()).collect();
        if nums.len() >= 8 {
            return Some((
                UnitDirt {
                    dust: nums[0].clamp(0.0, 1.0),
                    mud: nums[1].clamp(0.0, 1.0),
                    grime: nums[2].clamp(0.0, 1.0),
                    wetness: nums[3].clamp(0.0, 1.0),
                    tread_clean: nums.get(8).copied().unwrap_or(0.0).clamp(0.0, 1.0),
                },
                UnitDirt {
                    dust: nums[4].clamp(0.0, 1.0),
                    mud: nums[5].clamp(0.0, 1.0),
                    grime: nums[6].clamp(0.0, 1.0),
                    wetness: nums[7].clamp(0.0, 1.0),
                    tread_clean: nums.get(9).copied().unwrap_or(0.0).clamp(0.0, 1.0),
                },
            ));
        }
    }
    None
}

fn save_dirt(truck_id: &str, truck: UnitDirt, trailer: UnitDirt) {
    if truck_id.is_empty() {
        return;
    }
    let path = state_file_path();
    let mut lines: Vec<String> = fs::read_to_string(&path)
        .ok()
        .map(|t| {
            t.lines()
                .filter(|l| !l.trim().is_empty() && l.split('|').next().map(str::trim) != Some(truck_id))
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default();
    if lines.len() > 32 {
        lines.drain(0..(lines.len() - 32));
    }
    lines.push(format!(
        "{truck_id}|{:.4}|{:.4}|{:.4}|{:.4}|{:.4}|{:.4}|{:.4}|{:.4}|{:.4}|{:.4}",
        truck.dust,
        truck.mud,
        truck.grime,
        truck.wetness,
        trailer.dust,
        trailer.mud,
        trailer.grime,
        trailer.wetness,
        truck.tread_clean,
        trailer.tread_clean,
    ));
    let _ = fs::write(&path, lines.join("\n"));
}

/// Switches persisted dirt state when the player changes trucks.
pub fn truck_changed(truck_id: &str) {
    if truck_id.is_empty() {
        return;
    }
    let mut s = STATE.lock().unwrap_or_else(|e| e.into_inner());
    if s.truck_id == truck_id {
        return;
    }
    if !s.truck_id.is_empty() {
        save_dirt(&s.truck_id, s.truck, s.trailers[0]);
    }
    s.truck_id = truck_id.to_owned();
    s.washing = false;
    s.last_frame = None;
    s.last_logged_bucket = 0;
    for g in &mut s.wash_grids {
        g.reset();
    }
    if let Some((saved_truck, saved_trailer)) = load_saved_dirt(truck_id) {
        s.truck = saved_truck;
        for t in &mut s.trailers {
            *t = saved_trailer;
        }
        log!(
            "dirt: restored saved state for {truck_id} (truck {:.0}%, trailer {:.0}%)",
            s.truck.total() * 100.0,
            s.trailers[0].total() * 100.0
        );
    } else {
        s.truck.clear();
        for t in &mut s.trailers {
            t.clear();
        }
    }
}

/// Immediately washes the truck and all trailers (for instant phone wash).
#[allow(dead_code)]
pub fn wash_all() {
    let mut s = STATE.lock().unwrap_or_else(|e| e.into_inner());
    s.truck.clear();
    for t in &mut s.trailers {
        t.clear();
    }
    s.last_logged_bucket = 0;
    log!("dirt: truck and trailers washed");
}

/// Returns true if any vehicle unit has enough dirt OR soap foam to warrant GPU overlay rendering.
pub fn has_visible_dirt() -> bool {
    let s = STATE.lock().unwrap_or_else(|e| e.into_inner());
    s.intensity != DirtIntensity::Off
        && (s.truck.total() > 0.015
            || s.trailers.iter().any(|t| t.total() > 0.015)
            || s.wash_grids.iter().any(WashGrid::has_foam))
}

/// Returns the current live bodywork rain-droplet & wind state for the GPU shader.
pub fn rain_drops_state() -> RainDropsState {
    let s = STATE.lock().unwrap_or_else(|e| e.into_inner());
    RainDropsState {
        wetness: s.body_wetness,
        wind: s.wind_speed,
        time: s.rain_time,
        scale: rain_intensity_scale(s.rain_drops_intensity),
        active_rain: s.active_rain,
    }
}

/// Returns true if exterior bodywork water droplets are enabled and visible.
pub fn has_visible_rain_drops() -> bool {
    rain_drops_state().is_visible()
}

/// Returns true if EITHER 3D dirt/foam OR exterior bodywork water droplets need the per-piece GPU pass.
pub fn has_visible_surface_fx() -> bool {
    has_visible_dirt() || has_visible_rain_drops()
}

/// Whether unit `u` currently has visible soap foam on it (even if dirt is already low).
pub fn unit_has_foam(unit_idx: usize) -> bool {
    if unit_idx >= MAX_UNITS {
        return false;
    }
    STATE.lock().unwrap_or_else(|e| e.into_inner()).wash_grids[unit_idx].has_foam()
}

/// Returns all 5 vehicle units' dirt states (`[0]` = truck, `[1..=4]` = trailers `0..=3`).
pub fn all_units() -> [UnitDirt; 5] {
    let s = STATE.lock().unwrap_or_else(|e| e.into_inner());
    [s.truck, s.trailers[0], s.trailers[1], s.trailers[2], s.trailers[3]]
}

/// Returns `0.0..=1.0` indicating whether the game is currently kicking up a dense road-dust cloud behind the rig.
pub fn active_road_dust() -> f32 {
    STATE.lock().unwrap_or_else(|e| e.into_inner()).active_road_dust
}

/// Whether the truck is currently parked at a valid washing location (gas station, garage, or workshop),
/// or station restriction is disabled in settings.
pub fn can_use_wap() -> bool {
    let s = STATE.lock().unwrap_or_else(|e| e.into_inner());
    s.intensity != DirtIntensity::Off
        && (s.at_wash_site || crate::character::at_wash_notice() || !s.simulate_station)
}

/// Applies the 1st-person WAP pressure-washer jet (`soap_mode == true`: snow-foam soap; `false`: water rinse)
/// at `uvw` (`0..=1` inside `unit_idx`'s bounds). Returns `(completed_unit, remaining_dirt_01)`.
pub fn spray_at(unit_idx: usize, uvw: [f32; 3], dt: f32, soap_mode: bool) -> (bool, f32) {
    if unit_idx >= MAX_UNITS {
        return (false, 0.0);
    }
    let mut s = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let total_before = if unit_idx == 0 { s.truck.total() } else { s.trailers[unit_idx - 1].total() };
    let has_foam = s.wash_grids[unit_idx].has_foam();
    if !soap_mode && total_before <= 0.015 && !has_foam {
        return (false, 0.0);
    }
    let is_trailer = unit_idx >= 1;
    let changed = s.wash_grids[unit_idx].spray(uvw, dt, is_trailer, soap_mode);
    let ratio = s.wash_grids[unit_idx].reachable_ratio();
    if !soap_mode && s.rain_drops_intensity > 0 {
        s.body_wetness = (s.body_wetness + 0.35 * dt).clamp(0.0, 0.95);
    }
    let unit = if unit_idx == 0 { &mut s.truck } else { &mut s.trailers[unit_idx - 1] };
    unit.wetness = (unit.wetness + 0.55 * dt).clamp(0.0, 0.78);
    if !soap_mode && changed && total_before > 0.015 && ratio >= WASH_COMPLETE_THRESHOLD {
        unit.clear();
        s.wash_grids[unit_idx].reset();
        let truck_id = s.truck_id.clone();
        let truck = s.truck;
        let trailer0 = s.trailers[0];
        if unit_idx == 0 {
            s.last_logged_bucket = 0;
        }
        save_dirt(&truck_id, truck, trailer0);
        log!("dirt: WAP soap + rinse complete on unit {unit_idx}");
        return (true, 0.0);
    }
    let remaining = (total_before * (1.0 - (ratio / WASH_COMPLETE_THRESHOLD).clamp(0.0, 1.0))).clamp(0.0, 1.0);
    (false, remaining)
}

/// Returns `(truck_clean_pct, trailer_clean_pct)` in `0.0..=1.0` for the WAP HUD progress bar.
pub fn wap_clean_progress(trailer_connected: bool) -> (f32, Option<f32>) {
    let s = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let unit_clean = |u: UnitDirt, grid: &WashGrid| -> f32 {
        let tot = u.total();
        if tot <= 0.015 {
            1.0
        } else {
            let washed = (grid.reachable_ratio() / WASH_COMPLETE_THRESHOLD).clamp(0.0, 1.0);
            (1.0 - tot * (1.0 - washed)).clamp(0.0, 1.0)
        }
    };
    let truck_p = unit_clean(s.truck, &s.wash_grids[0]);
    let trailer_p = trailer_connected.then(|| unit_clean(s.trailers[0], &s.wash_grids[1]));
    (truck_p, trailer_p)
}

/// Copies `unit_idx`'s 3D wash grid bytes (`WASH_NX * WASH_NY * WASH_NZ`) if its version changed since `last_version`.
pub fn wash_grid_snapshot(unit_idx: usize, last_version: u64) -> Option<(u64, Vec<u8>)> {
    if unit_idx >= MAX_UNITS {
        return None;
    }
    let s = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let g = &s.wash_grids[unit_idx];
    (g.version != last_version).then(|| (g.version, g.voxels.clone()))
}

/// Returns a read-only snapshot of `(truck_dirt, trailer_0_dirt)`.
#[allow(dead_code)]
pub fn snapshot() -> (UnitDirt, UnitDirt) {
    let s = STATE.lock().unwrap_or_else(|e| e.into_inner());
    (s.truck, s.trailers[0])
}

/// Advances dirt simulation on `SCS_TELEMETRY_EVENT_FRAME_END`, syncs host config/rain/wash commands,
/// persists state periodically, and publishes live percentages to `PluginBlock::dirt_state`.
pub fn on_frame_end(speed_mps: f32, paused: bool, trailer_connected: bool) {
    let now = Instant::now();
    let mut s = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let prev = s.last_frame.replace(now);

    let (rain, at_station, wash_requested, rain_drops_cfg) = if let Some(b) = bridge::get() {
        let cfg = b.host.dirt_config.load(Ordering::Acquire);
        if (cfg & (1 << 16)) != 0 {
            s.intensity = DirtIntensity::from_u32(cfg & 0x7);
            s.simulate_station = (cfg & (1 << 3)) != 0;
        }
        let rain_pct = ((cfg >> 8) & 0xFF).min(100) as f32 / 100.0;
        let at_pump = b.host.at_pump.load(Ordering::Acquire) == 1 && speed_mps.abs() < 1.0;
        let at_map_wash = (cfg & (1 << 4)) != 0 && speed_mps.abs() < 1.0;
        let at_notice_wash = crate::character::at_wash_notice() && speed_mps.abs() < 1.0;
        let at_site = at_pump || at_map_wash || at_notice_wash;
        let seq = b.host.dirt_wash_seq.load(Ordering::Acquire);
        let wash_req = seq != s.last_wash_seq;
        if wash_req {
            s.last_wash_seq = seq;
        }
        let rd_cfg = westplay_shared::unpack_rain_drops_config(b.host.rain_drops_config.load(Ordering::Acquire));
        (rain_pct, at_site, wash_req, rd_cfg)
    } else {
        (0.0, false, false, None)
    };
    if let Some((rd_intensity, rd_test, _)) = rain_drops_cfg {
        s.rain_drops_intensity = rd_intensity;
        s.rain_drops_test = rd_test;
    }
    s.at_wash_site = at_station;

    if wash_requested {
        if !s.simulate_station {
            s.truck.clear();
            for t in &mut s.trailers {
                t.clear();
            }
            for g in &mut s.wash_grids {
                g.reset();
            }
            s.washing = false;
            s.last_logged_bucket = 0;
            save_dirt(&s.truck_id, s.truck, s.trailers[0]);
            log!("dirt: instant wash from phone");
        } else if at_station {
            if crate::character::walking() {
                // On foot at a gas station / garage / workshop: activate the 1st-person WAP pressure washer!
                crate::wash_mode::request_enter();
            } else {
                s.washing = true;
                log!("dirt: starting gradual gas-station wash");
            }
        }
    }

    if !paused && let Some(prev) = prev {
        let dt = now.duration_since(prev).as_secs_f32();
        if s.washing {
            if !at_station {
                // Drove away before finishing wash.
                s.washing = false;
            } else {
                let done_truck = s.truck.wash_step(dt);
                let mut done_all = done_truck;
                for t in &mut s.trailers {
                    if !t.wash_step(dt) {
                        done_all = false;
                    }
                }
                if done_all {
                    s.washing = false;
                    s.last_logged_bucket = 0;
                    save_dirt(&s.truck_id, s.truck, s.trailers[0]);
                    log!("dirt: gas-station wash complete");
                }
            }
        } else {
            let mult = s.intensity.multiplier();
            if mult > 0.0 {
                let truck_surface = s
                    .truck_wheels
                    .iter()
                    .filter_map(|id| s.substances.get(id).copied())
                    .max()
                    .unwrap_or(SurfaceKind::Paved);

                let trailer_surface = if trailer_connected {
                    s.trailer_wheels
                        .iter()
                        .filter_map(|id| s.substances.get(id).copied())
                        .max()
                        .unwrap_or(truck_surface)
                } else {
                    SurfaceKind::Paved
                };

                let before_truck = s.truck.total();
                s.truck.step(dt, speed_mps, rain, truck_surface, mult);
                let delta_truck = (s.truck.total() - before_truck).max(0.0);
                if delta_truck > 0.0 {
                    s.wash_grids[0].decay(delta_truck * 1.4);
                }
                if trailer_connected {
                    for i in 0..MAX_TRAILERS {
                        let before_t = s.trailers[i].total();
                        s.trailers[i].step(dt, speed_mps, rain, trailer_surface, mult);
                        let dt_val = (s.trailers[i].total() - before_t).max(0.0);
                        if dt_val > 0.0 {
                            s.wash_grids[i + 1].decay(dt_val * 1.4);
                        }
                    }
                }

                // Track whether the game is currently generating a trailing road-dust cloud behind the wheels.
                let on_loose = truck_surface != SurfaceKind::Paved || trailer_surface != SurfaceKind::Paved;
                let dust_target = if on_loose && rain < 0.45 && speed_mps.abs() > 2.0 {
                    ((speed_mps.abs() - 2.0) / 5.5).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let dust_rate = if dust_target > s.active_road_dust { 3.5 } else { 0.65 };
                s.active_road_dust =
                    (s.active_road_dust + (dust_target - s.active_road_dust) * (dust_rate * dt).min(1.0))
                        .clamp(0.0, 1.0);

                if truck_surface != s.last_surface {
                    s.last_surface = truck_surface;
                    log!("dirt: road surface -> {:?} (truck {:.0}%)", truck_surface, s.truck.total() * 100.0);
                }

                let bucket = ((s.truck.total() * 10.0).floor() as u8).min(10);
                if bucket > s.last_logged_bucket {
                    s.last_logged_bucket = bucket;
                    log!(
                        "dirt: truck {:.0}% (dust={:.2} mud={:.2} grime={:.2}) trailer={:.0}%",
                        s.truck.total() * 100.0,
                        s.truck.dust,
                        s.truck.mud,
                        s.truck.grime,
                        s.trailers[0].total() * 100.0
                    );
                }
            }
        }

        if now.duration_since(s.last_save) >= Duration::from_secs(30) && !s.truck_id.is_empty() {
            s.last_save = now;
            save_dirt(&s.truck_id, s.truck, s.trailers[0]);
        }

        // Independent bodywork rain-droplets & wind-drying physics (runs even when 3D dirt is Off!).
        let live_rain = rain_drops_cfg.map_or(rain, |(_, _, p)| f32::from(p) / 100.0).max(rain);
        step_rain_drops(&mut s, dt.clamp(0.0, 0.1), speed_mps, live_rain);
    }

    if let Some(b) = bridge::get() {
        let eff_dirt = |u: UnitDirt, g: &WashGrid| -> u32 {
            let washed = (g.reachable_ratio() / WASH_COMPLETE_THRESHOLD).clamp(0.0, 1.0);
            (u.total() * (1.0 - washed) * 100.0).round().clamp(0.0, 100.0) as u32
        };
        let truck_pct = eff_dirt(s.truck, &s.wash_grids[0]);
        let trailer_pct = if trailer_connected { eff_dirt(s.trailers[0], &s.wash_grids[1]) } else { 0 };
        let wet_pct = (s.body_wetness * 100.0).round().clamp(0.0, 100.0) as u32;
        let packed = (truck_pct & 0xFF)
            | ((trailer_pct & 0xFF) << 8)
            | (u32::from(at_station) << 16)
            | (u32::from(s.washing || crate::wash_mode::is_active()) << 17)
            | ((wet_pct & 0xFF) << 24);
        b.plugin.dirt_state.store(packed, Ordering::Release);
    }
}

/// Advances bodywork wetness, wind airflow, and droplet animation clock for a single unpaused frame.
fn step_rain_drops(s: &mut State, dt: f32, speed_mps: f32, live_rain: f32) {
    if s.rain_drops_intensity == 0 {
        s.body_wetness = 0.0;
        s.active_rain = 0.0;
        s.wind_speed = 0.0;
        return;
    }
    let target_rain = if s.rain_drops_test { 1.0 } else { live_rain.clamp(0.0, 1.0) };
    s.active_rain = (s.active_rain + (target_rain - s.active_rain) * (2.5 * dt).min(1.0)).clamp(0.0, 1.0);

    if target_rain > 0.04 {
        let target_wet = if s.rain_drops_test { 1.0 } else { (0.35 + 0.65 * target_rain).clamp(0.0, 1.0) };
        let wet_rate = if s.rain_drops_test { 1.1 } else { 0.14 + 0.18 * target_rain };
        s.body_wetness = (s.body_wetness + (target_wet - s.body_wetness) * (wet_rate * dt).min(1.0)).clamp(0.0, 1.0);
    } else if s.body_wetness > 0.0 {
        // Dry faster at highway speed due to wind evaporation; gentle evaporation while parked.
        let wind_dry = (speed_mps.abs() / 25.0).clamp(0.0, 1.2);
        let dry_rate = 0.012 + 0.035 * wind_dry;
        s.body_wetness = (s.body_wetness - dry_rate * dt).max(0.0);
    }

    let target_wind = (speed_mps / 25.0).clamp(-0.4, 1.3);
    s.wind_speed = (s.wind_speed + (target_wind - s.wind_speed) * (3.5 * dt).min(1.0)).clamp(-0.4, 1.3);
    s.rain_time = (s.rain_time + dt) % 7200.0;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_scs_substances_accurately() {
        assert_eq!(SurfaceKind::from_name("asphalt"), SurfaceKind::Paved);
        assert_eq!(SurfaceKind::from_name("road_concrete"), SurfaceKind::Paved);
        assert_eq!(SurfaceKind::from_name("dirt"), SurfaceKind::Dusty);
        assert_eq!(SurfaceKind::from_name("gravel_road"), SurfaceKind::Dusty);
        assert_eq!(SurfaceKind::from_name("grass"), SurfaceKind::Dusty);
        assert_eq!(SurfaceKind::from_name("mud_deep"), SurfaceKind::Muddy);
        assert_eq!(SurfaceKind::from_name("water_puddle"), SurfaceKind::Muddy);
    }

    #[test]
    fn dirt_accumulates_faster_on_dusty_and_muddy_roads_and_stays_clamped() {
        let mut paved = UnitDirt::default();
        let mut dusty = UnitDirt::default();
        let mut muddy = UnitDirt::default();

        for _ in 0..60 {
            paved.step(0.5, 20.0, 0.0, SurfaceKind::Paved, 1.0);
            dusty.step(0.5, 20.0, 0.0, SurfaceKind::Dusty, 1.0);
            muddy.step(0.5, 20.0, 0.8, SurfaceKind::Muddy, 1.0);
        }

        assert!(paved.total() < 0.05, "paved should stay nearly clean: {}", paved.total());
        assert!(dusty.dust > 0.2, "dusty road should build dust: {}", dusty.dust);
        assert!(muddy.mud > dusty.mud, "muddy road should build more mud than dry dirt");
        assert!(muddy.total() <= 1.0 && muddy.total().is_finite());
    }

    #[test]
    fn stationary_truck_does_not_accumulate_dirt_and_wash_cleans_gradually() {
        let mut unit = UnitDirt { dust: 0.6, mud: 0.8, grime: 0.4, wetness: 0.2, tread_clean: 0.0 };
        let before = unit.total();
        unit.step(1.0, 0.0, 0.0, SurfaceKind::Muddy, 1.0);
        assert!((unit.total() - before).abs() < 1e-6);

        let mut clean = false;
        for _ in 0..20 {
            if unit.wash_step(0.25) {
                clean = true;
                break;
            }
        }
        assert!(clean, "gradual washing should finish cleanly");
        assert!(unit.total() <= 0.005);
    }

    #[test]
    fn water_without_soap_resists_cleaning_while_soap_then_water_cleans_fully() {
        let mut grid = WashGrid::default();
        // Stage A: spray pure water WITHOUT soap first — mud should resist (< 15% clean).
        for _ in 0..20 {
            grid.spray([0.5, 0.3, 0.5], 0.1, false, false);
        }
        let center_idx = ((WASH_NZ / 2) * WASH_NX * WASH_NY + 3 * WASH_NX + (WASH_NX / 2)) * 2;
        assert!(grid.voxels[center_idx] <= 28, "unsoaped mud must resist pure water: {}", grid.voxels[center_idx]);
        assert!(!grid.has_foam(), "pure water should not create soap foam");

        // Stage B: apply snow-foam soap — builds visible foam without removing mud yet.
        for _ in 0..15 {
            grid.spray([0.5, 0.3, 0.5], 0.1, false, true);
        }
        assert!(grid.has_foam(), "soap mode must build visible 3D snow-foam");
        assert!(grid.voxels[center_idx + 1] > 200, "center voxel should be heavily foamed");

        // Stage C: rinse with high-pressure water — dissolves foam AND cleans mud to 100%!
        for _ in 0..25 {
            grid.spray([0.5, 0.3, 0.5], 0.1, false, false);
        }
        assert!(grid.voxels[center_idx] >= 250, "soaped area must rinse 100% clean: {}", grid.voxels[center_idx]);
        assert!(grid.voxels[center_idx + 1] <= 5, "rinsed foam should dissolve away: {}", grid.voxels[center_idx + 1]);
    }

    #[test]
    fn rain_drops_default_off_wet_in_rain_and_dry_faster_with_wind() {
        let mut s = State::default();
        assert_eq!(s.rain_drops_intensity, 0);
        step_rain_drops(&mut s, 0.1, 20.0, 1.0);
        assert_eq!(s.body_wetness, 0.0, "must stay off when rain_drops_intensity == 0");

        // Enable Realistic mode and soak in rain.
        s.rain_drops_intensity = 2;
        for _ in 0..80 {
            step_rain_drops(&mut s, 0.1, 0.0, 0.9);
        }
        assert!(s.body_wetness > 0.70, "rain must wet the bodywork: {}", s.body_wetness);

        // Compare drying parked vs highway speed (wind evaporates faster).
        let mut parked = State { rain_drops_intensity: 2, body_wetness: 0.9, ..State::default() };
        let mut highway = State { rain_drops_intensity: 2, body_wetness: 0.9, ..State::default() };
        for _ in 0..100 {
            step_rain_drops(&mut parked, 0.1, 0.0, 0.0);
            step_rain_drops(&mut highway, 0.1, 25.0, 0.0);
        }
        assert!(
            highway.body_wetness < parked.body_wetness - 0.15,
            "highway wind must dry bodywork faster (highway={}, parked={})",
            highway.body_wetness,
            parked.body_wetness
        );
        assert!(highway.wind_speed > 0.85, "wind_speed must track forward highway velocity: {}", highway.wind_speed);
    }
}
