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
    /// What [`Self::age_foam`] has to take off still (under one step).
    foam_age_acc: f32,
}

impl Default for WashGrid {
    fn default() -> Self {
        Self {
            voxels: vec![0u8; WASH_VOXELS * 2],
            soaped: vec![0u8; WASH_VOXELS],
            version: 1,
            dirty_acc: 0.0,
            foam_age_acc: 0.0,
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

    /// The foam thins as it stands (owner, 2026-12-06: "você joga ele é mais denso e aí vai começando a escorrer"):
    /// fresh from the lance it is full (255) and the composite draws it thick and opaque; it drains down to
    /// `FOAM_THINNED` in about 25 s, where the composite draws it as drips running down. Spraying again refreshes it.
    ///
    /// Rain falling (`raining` 0..1) rinses it as the lance's water does, slower (owner, 2026-12-06: "a chuva ...
    /// vai automaticamente tirando o sabão", and with the soap gone "a sujeira também já vai saindo aos poucos"): the
    /// foam runs off in about half a minute of steady rain, and the dirt under it comes clean up to where it was
    /// soaped, as a rinse does. Where it never was soaped the rain alone doesn't wash this mask (the dirt's own rain
    /// rinsing is [`UnitDirt::step_on`]'s).
    fn age_foam(&mut self, dt: f32, raining: f32) {
        const FOAM_THINNED: u8 = 110;
        let rain = raining.clamp(0.0, 1.0);
        self.foam_age_acc += dt.clamp(0.0, 0.5) * (6.0 + 9.0 * rain);
        if self.foam_age_acc < 2.0 {
            return;
        }
        let sub = self.foam_age_acc.floor().min(255.0) as u8;
        self.foam_age_acc -= f32::from(sub);
        let rinsing = rain > 0.05;
        let mut changed = false;
        for (px, soaped) in self.voxels.chunks_exact_mut(2).zip(&self.soaped) {
            if rinsing {
                let foam = px[1].saturating_sub(sub);
                let washed = px[0].saturating_add(sub).min((*soaped).max(px[0]));
                if foam != px[1] || washed != px[0] {
                    px[1] = foam;
                    px[0] = washed;
                    changed = true;
                }
            } else if px[1] > FOAM_THINNED {
                px[1] = px[1].saturating_sub(sub).max(FOAM_THINNED);
                changed = true;
            }
        }
        if changed {
            self.version = self.version.wrapping_add(1);
        }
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
///
/// The game's own physical materials (`docs/personagem/INVESTIGACAO.md` §7.7) are `road`, `road_smooth`,
/// `road_coarse`, `concrete`, `rumble_stripe` (paved), `road_dirt`, `gravel`, `dirt`, `grass`, `snow`, `road_snow`,
/// `ice`, plus non-ground ones (`metal`, `wood`, `glass`...); map mods use their own names, matched by keyword.
/// Ordered by how much a surface dirties a truck: the worst one under any wheel wins.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SurfaceKind {
    /// Asphalt, concrete, bridges, metal, wood: road film and, in the wet, grey spray.
    Paved = 0,
    /// Grass and fields: little dust, dark green-brown mud when wet.
    Grass = 1,
    /// Gravel and unpaved roads: lots of light grey-beige dust, little mud.
    Gravel = 2,
    /// Bare earth, sand, offroad: heavy ochre dust when dry, mud when wet.
    Dirt = 3,
    /// Snow, slush, ice, winter roads: grey slush and white road salt.
    Snow = 4,
    /// Mud, clay, swamp, puddles: the worst.
    Mud = 5,
}

/// What one surface does to a truck: dust/mud/grime/salt it builds per unit of `k` (time × speed × intensity), and
/// the colour its dust and mud have.
#[derive(Debug, Clone, Copy)]
struct SurfaceTraits {
    dust_dry: f32,
    mud_dry: f32,
    dust_wet: f32,
    mud_wet: f32,
    grime: f32,
    salt: f32,
    /// Metres of rolling that clean (> 0) or dirty (< 0) the tyre treads from one end to the other.
    tread_m: f32,
    dust_rgb: [f32; 3],
    mud_rgb: [f32; 3],
}

impl SurfaceKind {
    /// Classifies an SCS substance name (e.g. `"road"`, `"road_dirt"`, `"gravel"`, `"grass"`, `"road_snow"`).
    pub fn from_name(name: &str) -> Self {
        let lower = name.to_ascii_lowercase();
        let has = |keys: &[&str]| keys.iter().any(|k| lower.contains(k));
        // Snow is off for now (owner's call, 2026-12-02): Brazilian map mods give their mud roads the `snow`
        // substance so the truck slides, and the owner plays those, not winter maps. So snow, slush and ice are mud.
        if has(&["mud", "clay", "swamp", "water", "puddle", "bog", "wet_dirt", "snow", "slush", "ice"]) {
            Self::Mud
        } else if has(&["grass", "field", "meadow", "forest", "lawn"]) {
            Self::Grass
        } else if has(&["gravel", "road_dirt", "shoulder", "rock", "stone"]) {
            Self::Gravel
        } else if has(&["dirt", "sand", "soil", "earth", "terrain", "offroad", "dust"]) {
            Self::Dirt
        } else {
            Self::Paved
        }
    }

    fn traits(self) -> SurfaceTraits {
        match self {
            Self::Paved => SurfaceTraits {
                dust_dry: 0.00018,
                mud_dry: 0.0,
                dust_wet: 0.0,
                mud_wet: 0.0004,
                grime: 0.00012,
                salt: 0.0,
                tread_m: 120.0,
                dust_rgb: [0.50, 0.46, 0.40],
                mud_rgb: [0.26, 0.23, 0.20],
            },
            // No mud on dry ground (owner 2026-12-09: "em estrada de terra sem chuva ... deveria ser só poeira").
            Self::Grass => SurfaceTraits {
                dust_dry: 0.0030,
                mud_dry: 0.0,
                dust_wet: 0.0,
                mud_wet: 0.020,
                grime: 0.0008,
                salt: 0.0,
                tread_m: -35.0,
                dust_rgb: [0.52, 0.46, 0.33],
                mud_rgb: [0.25, 0.22, 0.12],
            },
            Self::Gravel => SurfaceTraits {
                dust_dry: 0.0120,
                mud_dry: 0.0,
                dust_wet: 0.0,
                // A wet earth road (the game calls Brazil's red ones gravel) cakes it in mud within a minute or two
                // (owner's test, 2026-12-06: in the rain on the red road the mud stayed faint).
                mud_wet: 0.0220,
                grime: 0.0012,
                salt: 0.0,
                tread_m: -45.0,
                dust_rgb: [0.62, 0.58, 0.50],
                mud_rgb: [0.40, 0.36, 0.30],
            },
            Self::Dirt => SurfaceTraits {
                dust_dry: 0.0110,
                mud_dry: 0.0,
                dust_wet: 0.0,
                mud_wet: 0.0300,
                grime: 0.0020,
                salt: 0.0,
                tread_m: -30.0,
                dust_rgb: [0.57, 0.40, 0.245],
                mud_rgb: [0.38, 0.25, 0.135],
            },
            Self::Snow => SurfaceTraits {
                dust_dry: 0.0,
                mud_dry: 0.0030,
                dust_wet: 0.0,
                mud_wet: 0.0060,
                grime: 0.0035,
                salt: 0.0050,
                tread_m: 60.0,
                dust_rgb: [0.46, 0.46, 0.45],
                mud_rgb: [0.30, 0.29, 0.27],
            },
            Self::Mud => SurfaceTraits {
                dust_dry: 0.0,
                mud_dry: 0.0220,
                dust_wet: 0.0,
                mud_wet: 0.0220,
                grime: 0.0040,
                salt: 0.0,
                tread_m: -20.0,
                dust_rgb: [0.55, 0.40, 0.26],
                mud_rgb: [0.31, 0.20, 0.11],
            },
        }
    }

    /// Whether it's loose ground that raises a dust cloud behind the wheels when dry.
    fn raises_dust(self) -> bool {
        matches!(self, Self::Gravel | Self::Dirt | Self::Grass)
    }
}

fn luminance(c: [f32; 3]) -> f32 {
    0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
}

impl SurfaceTraits {
    /// The dust and mud in the colour of the ground actually under the truck (`ground`, from [`ground_tint`]): red
    /// earth gives red dirt, pale earth pale, hue and brightness both (the hue alone at the old palette's brightness
    /// made a dark brown on the red roads: owner, 2026-12-06, "a cor da lama não segue a da estrada"). Strong on
    /// bare earth and mud, a little on grass, none on asphalt.
    fn tinted(mut self, surface: SurfaceKind, ground: Option<[f32; 3]>) -> Self {
        let Some(soil) = ground else { return self };
        let weight = match surface {
            SurfaceKind::Dirt | SurfaceKind::Mud => 0.85,
            // The red earth roads read as gravel too (2026-12-06): what the ground reading saw is earth anyway.
            SurfaceKind::Gravel => 0.85,
            SurfaceKind::Grass => 0.35,
            SurfaceKind::Paved | SurfaceKind::Snow => 0.0,
        };
        if weight > 0.0 {
            // Dry dust is paler and greyer than the soil it came from; mud is the soil a little darker (damp).
            let l = luminance(soil);
            // (0.80 + 0.32 grey made the red road's dust a pinkish beige: owner's test 2026-12-06, "não identifica a cor".)
            let dust: [f32; 3] = std::array::from_fn(|i| soil[i] * 0.88 + l * 0.18);
            let mud: [f32; 3] = soil.map(|c| c * 0.82);
            for i in 0..3 {
                self.dust_rgb[i] = (self.dust_rgb[i] + (dust[i] - self.dust_rgb[i]) * weight).clamp(0.0, 1.0);
                self.mud_rgb[i] = (self.mud_rgb[i] + (mud[i] - self.mud_rgb[i]) * weight).clamp(0.0, 1.0);
            }
        }
        self
    }
}

/// The colour of the ground seen around the truck: an average of what the renderer reads (the surface's own
/// colour, its G-buffer albedo, when it has it; [`observe_ground`]), smoothed over a few seconds. `None` when it
/// hasn't seen earth lately.
static GROUND: Mutex<Option<([f32; 3], std::time::Instant)>> = Mutex::new(None);

/// A colour's hue if it looks like soil (red, brown, ochre, beige; not grass, sky, asphalt or a black shadow), as a
/// colour of luminance 1.
fn soil_hue(c: [f32; 3]) -> Option<[f32; 3]> {
    let l = luminance(c);
    let [r, g, b] = c;
    let max = r.max(g).max(b);
    let saturation = if max > 0.0 { (max - r.min(g).min(b)) / max } else { 0.0 };
    // Grey earth too (owner's test, 2026-12-06: from the red road onto a grey one the dirt stayed red): only a
    // bluish or greenish grey, or one too dark or too vivid, isn't soil.
    (l > 0.04 && r >= g * 0.95 && r >= b * 0.98 && g >= b * 0.85 && saturation < 0.85)
        .then(|| [r / l, g / l, b / l])
}

/// Probe (owner, 2026-12-06: the dust on the red earth road stayed grey, and no `ground colour` line in that
/// session's log): every 30 s, what the ground reading did in them. `dark` reads skipped for too little daylight,
/// `no_spot` with no ground spot on screen, `reads` copies that came back, `ground` their samples that were the ground,
/// their mean colour, and `earth` how many of those passed as soil ([`soil_hue`]).
struct GroundProbe {
    since: Option<Instant>,
    daylight: f32,
    albedo: f32,
    dark: u32,
    no_spot: u32,
    reads: u32,
    ground: u32,
    earth: u32,
    sum: [f32; 3],
    /// Reads with no ground: every spot the truck itself / the spots' relative depth misses (`-1 - a`).
    all_truck: u32,
    misses: Vec<f32>,
    /// Ground taken from near misses (no exact one), see [`observe_ground`].
    near: u32,
}

static GROUND_PROBE: Mutex<GroundProbe> = Mutex::new(GroundProbe {
    since: None,
    daylight: 0.0,
    albedo: 0.0,
    dark: 0,
    no_spot: 0,
    reads: 0,
    ground: 0,
    earth: 0,
    sum: [0.0; 3],
    all_truck: 0,
    misses: Vec::new(),
    near: 0,
});

/// Off now (owner, 2026-12-06): the ground is read fine, the probe was only to find out why it wasn't. `true` to
/// bring the 30 s line back.
const GROUND_PROBE_LOG: bool = false;

fn ground_probe_tick(p: &mut GroundProbe) {
    if !GROUND_PROBE_LOG {
        return;
    }
    let Some(since) = p.since else {
        p.since = Some(Instant::now());
        return;
    };
    if since.elapsed().as_secs() < 30 {
        return;
    }
    let n = p.ground.max(1) as f32;
    // The truck's dirt colours now (try only: never wait on the dirt state from the render thread).
    let colours = STATE.try_lock().map_or_else(
        |_| String::new(),
        |s| {
            let (d, m) = (s.truck.dust_rgb, s.truck.mud_rgb);
            format!(" | po {:.2} {:.2} {:.2} lama {:.2} {:.2} {:.2}", d[0], d[1], d[2], m[0], m[1], m[2])
        },
    );
    let mut misses = std::mem::take(&mut p.misses);
    misses.sort_by(f32::total_cmp);
    let miss = |q: usize| misses.get(misses.len() * q / 100).map_or("-".to_string(), |m| format!("{m:.3}"));
    let why = format!(
        " | sem chao: so caminhao {} erro de distancia 10% {} mediana {} 90% {} | perto aceitos {}",
        p.all_truck,
        miss(10),
        miss(50),
        miss(90),
        p.near
    );
    let tint = ground_tint().map_or_else(|| "nenhuma".to_string(), |g| format!("{:.2} {:.2} {:.2}", g[0], g[1], g[2]));
    log!(
        "dirt sonda chao: luz {:.2} albedo {} | escuro {} sem ponto {} leituras {} | chao {} cor {:.2} {:.2} {:.2} | terra {} | cor guardada {tint}{colours}{why}",
        p.daylight,
        p.albedo,
        p.dark,
        p.no_spot,
        p.reads,
        p.ground,
        p.sum[0] / n,
        p.sum[1] / n,
        p.sum[2] / n,
        p.earth
    );
    *p = GroundProbe {
        since: Some(Instant::now()),
        daylight: p.daylight,
        albedo: p.albedo,
        dark: 0,
        no_spot: 0,
        reads: 0,
        ground: 0,
        earth: 0,
        sum: [0.0; 3],
        all_truck: 0,
        misses: Vec::new(),
        near: 0,
    };
}

/// The renderer's turn to read the ground came: `read` whether it did (enough daylight), `spots` whether it found
/// ground on screen to read. For the probe.
pub fn ground_read_turn(daylight: f32, albedo_kind: f32, read: bool, spots: bool) {
    let Ok(mut p) = GROUND_PROBE.lock() else { return };
    p.daylight = daylight;
    p.albedo = albedo_kind;
    if !read {
        p.dark += 1;
    } else if !spots {
        p.no_spot += 1;
    }
    ground_probe_tick(&mut p);
}

/// What the renderer saw of the ground around the truck this time (each `rgba`: colour, `a` > 0 when it was the
/// ground and not something in front of it). Only earth-looking colours count.
pub fn observe_ground(samples: &[[f32; 4]]) {
    // A read-back not written yet holds anything (the probe saw a green of 2.6e18): only sane colours.
    let samples: Vec<[f32; 4]> = samples
        .iter()
        .copied()
        .filter(|s| s.iter().all(|c| c.is_finite()) && s[..3].iter().all(|c| (0.0..=4.0).contains(c)) && s[3] >= -101.0)
        .collect();
    // No spot matched the ground's depth exactly: the near misses (within 60 %, the depth off on a slope or with the
    // camera low) count, their colour still filtered as soil (owner's tests 2026-12-06: after the first minute no
    // ground was read for 18 minutes and the dirt went back to the grey palette).
    let exact = samples.iter().any(|s| s[3] > 0.0);
    let near: Vec<[f32; 4]> = if exact {
        Vec::new()
    } else {
        samples.iter().filter(|s| s[3] < 0.0 && s[3] > -1.6).map(|s| [s[0], s[1], s[2], 0.5]).collect()
    };
    if let Ok(mut p) = GROUND_PROBE.lock() {
        for s in samples.iter().filter(|s| s[3] < 0.0) {
            if s[3] <= -99.0 {
                p.all_truck += 1;
            } else if p.misses.len() < 4096 {
                p.misses.push(-1.0 - s[3]);
            }
        }
        if !near.is_empty() {
            p.near += 1;
        }
    }
    let samples: Vec<[f32; 4]> = if exact { samples } else { near };
    let samples = samples.as_slice();
    if let Ok(mut p) = GROUND_PROBE.lock() {
        p.reads += 1;
        for s in samples.iter().filter(|s| s[3] > 0.0) {
            p.ground += 1;
            for i in 0..3 {
                p.sum[i] += s[i];
            }
            if soil_hue([s[0], s[1], s[2]]).is_some() {
                p.earth += 1;
            }
        }
    }
    let soils: Vec<([f32; 3], f32)> = samples
        .iter()
        .filter(|s| s[3] > 0.0)
        .filter_map(|s| {
            let c = [s[0], s[1], s[2]];
            soil_hue(c).map(|h| (h, luminance(c)))
        })
        .collect();
    if soils.len() < 2 {
        return;
    }
    // The truck's own shadow (owner, 2026-12-06: "será que não pode ser a sombra do caminhão?"): the spots beside its
    // wheels and behind it lie in it, and averaged in they made the soil read half as bright (0.27 0.17 0.12 on a road
    // read 0.57 0.33 0.20 in the sun), so the mud came out dark. Only the sunlit ones count: within 60 % of the
    // brightest.
    let top = soils.iter().map(|s| s.1).fold(0.0f32, f32::max);
    let soils: Vec<([f32; 3], f32)> = soils.into_iter().filter(|s| s.1 >= top * 0.60).collect();
    let n = soils.len() as f32;
    // The hue averaged, at the samples' brightness (kept to what soil can be: a lit picture runs brighter).
    let mut bright = (soils.iter().map(|s| s.1).sum::<f32>() / n).clamp(0.10, 0.60);
    let seen_hue: [f32; 3] = std::array::from_fn(|i| soils.iter().map(|s| s.0[i]).sum::<f32>() / n);
    let Ok(mut ground) = GROUND.lock() else { return };
    // Every spot in shade this time (parked with the sun behind it): the hue counts, the brightness stays the sunlit
    // one already known.
    if let Some((old, _)) = *ground {
        let known = luminance(old);
        if bright < known * 0.60 {
            bright = known;
        }
    }
    let seen: [f32; 3] = seen_hue.map(|h| h * bright);
    let now = std::time::Instant::now();
    let rgb = match *ground {
        Some((old, at)) if at.elapsed().as_secs_f32() < 8.0 => std::array::from_fn(|i| old[i] + (seen[i] - old[i]) * 0.15),
        _ => seen,
    };
    static LOGGED: Mutex<Option<([f32; 3], std::time::Instant)>> = Mutex::new(None);
    if let Ok(mut logged) = LOGGED.lock() {
        let moved = logged.is_none_or(|(l, at)| at.elapsed().as_secs() >= 20 && l.iter().zip(rgb).any(|(a, b)| (a - b).abs() > 0.08));
        if moved {
            log!("dirt: ground colour {:.2} {:.2} {:.2} ({} of {} samples earth)", rgb[0], rgb[1], rgb[2], soils.len(), samples.len());
            *logged = Some((rgb, now));
        }
    }
    *ground = Some((rgb, now));
}

/// The ground's colour for the dirt, if seen in the last half hour. The reading only catches the ground now and
/// then (the owner's test, 2026-12-06: twice in the first minute on the red earth road, then never, with the camera
/// low by the wheels), and a region's soil is the same for kilometres: with the old 5 s the dirt fell back to the grey
/// palette between reads and stayed grey.
/// (Five minutes still lost it: in the owner's next tests no ground was read after the first minute. Kept 30 now; a
/// new read replaces it.)
pub fn ground_tint() -> Option<[f32; 3]> {
    GROUND.lock().ok()?.and_then(|(rgb, at)| (at.elapsed().as_secs_f32() < 1800.0).then_some(rgb))
}

/// The weather as the dirt sees it: how wet the road is and how hard it's raining right now (both `0..=1`).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Weather {
    /// The road's wetness (the game's own, it stays after the rain stops and dries off).
    pub road_wet: f32,
    /// Rain falling now.
    pub raining: f32,
}

/// Base colour of dust and of mud before any trip (the old fixed palette, ochre).
const DEFAULT_DUST_RGB: [f32; 3] = [0.57, 0.40, 0.245];
const DEFAULT_MUD_RGB: [f32; 3] = [0.38, 0.25, 0.135];

/// Mixes the colour a layer has toward `added`'s, by how much of it was added on top of `amount`.
fn mix_colour(colour: &mut [f32; 3], amount: f32, added_amount: f32, added: [f32; 3]) {
    if added_amount <= 0.0 {
        return;
    }
    let t = (added_amount / (amount + added_amount).max(1e-4)).clamp(0.0, 1.0);
    for (c, a) in colour.iter_mut().zip(added) {
        *c += (a - *c) * t;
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
    /// Personalizado: the pace per situation is the player's ([`Rates`]).
    Custom,
}

impl DirtIntensity {
    fn from_u32(v: u32) -> Self {
        match v & 0x7 {
            0 => Self::Off,
            1 => Self::Light,
            3 => Self::Intense,
            4 => Self::Test,
            5 => Self::Custom,
            _ => Self::Realistic,
        }
    }

    fn multiplier(self) -> f32 {
        match self {
            Self::Off => 0.0,
            // Tuned so Light / Realistic / Intense build up naturally over real trips instead of saturating in seconds;
            // Test keeps high speed strictly for quick testing of dirt & WAP washing.
            Self::Light => 0.12,
            Self::Realistic | Self::Custom => REALISTIC,
            Self::Intense => 0.65,
            Self::Test => 3.0,
        }
    }
}

/// How fast the dirt goes in each situation (owner 2026-12-09: a slider each, presets like the game's graphics):
/// `dirty` is the pace (Realistic's [`REALISTIC`] times the slider's factor) on dry asphalt, wet asphalt, dry earth,
/// wet earth and mud ([`westplay_shared::dirt_rates::DirtSituation`]'s first five); `rinse` how fast the rain takes
/// it off, `wash` the gas station's wash and `drying` the dirt drying, each against Realistic (1.0).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rates {
    pub dirty: [f32; 5],
    pub rinse: f32,
    pub wash: f32,
    pub drying: f32,
}

impl Rates {
    /// One pace everywhere (`mult`, as the single intensity was), the rain keeping up with it as it did.
    pub fn uniform(mult: f32) -> Self {
        Self { dirty: [mult; 5], rinse: mult.max(REALISTIC) / REALISTIC, wash: 1.0, drying: 1.0 }
    }

    /// From the sliders' steps (Realistic's pace times each one's factor); `Off`, nothing builds.
    pub fn from_steps(intensity: DirtIntensity, steps: [i8; westplay_shared::dirt_rates::SITUATIONS]) -> Self {
        use westplay_shared::dirt_rates::factor;
        let base = if intensity == DirtIntensity::Off { 0.0 } else { REALISTIC };
        Self {
            dirty: std::array::from_fn(|i| base * factor(steps[i])),
            rinse: factor(steps[5]),
            wash: factor(steps[6]),
            drying: factor(steps[7]),
        }
    }

    fn off(&self) -> bool {
        self.dirty.iter().all(|d| *d <= 0.0)
    }
}

/// The caked-on mud and road film the rain can't take off (a wash does).
/// Parked, rain softens the mud only a little: it leaves 85 % (owner's test, 2026-12-06: parked in the rain it
/// "washed" far more than rain does, 0.50 then). Driving on asphalt in the rain it still runs off down to 0.50
/// (owner's test, 2026-12-02: driving in the rain should clean).
const RAIN_LEAVES_MUD: f32 = 0.50;
const RAIN_LEAVES_MUD_PARKED: f32 = 0.85;
const RAIN_LEAVES_GRIME: f32 = 0.25;
/// Of the dust the rain rinses off, the share that turns to mud and stays (up to `RAIN_MUD_CAP`).
const RAIN_DUST_TO_MUD: f32 = 0.85;
const RAIN_MUD_CAP: f32 = 0.90;

/// How fast the Realistic intensity dirties: the pace the rain's rinsing is measured against.
const REALISTIC: f32 = 0.28;
/// How fast a washed patch takes the road's dirt back, per amount thrown. At 1.4 a patch took ~5 min of dry earth
/// road at 50 km/h, and looked clean nearly to the end (owner's test, 2026-12-06: "não sujou de novo"); now about a
/// minute and a half there, under a minute in wet mud, while dry asphalt (almost nothing thrown) keeps it clean.
const RESOIL: f32 = 4.5;

/// Independent dirt layers for a single vehicle unit (tractor or one trailer).
#[derive(Debug, Clone, Copy, PartialEq)]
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
    /// White road salt from winter roads (0.0..=1.0): shows as the brine dries, rain rinses it slowly.
    pub salt: f32,
    /// The dust's colour, from the ground it came from (linear-ish RGB, `0..=1`).
    pub dust_rgb: [f32; 3],
    /// The mud's colour, from the ground it came from.
    pub mud_rgb: [f32; 3],
    /// The colours under it (owner, 2026-12-06: "vai sujando alguns pontos e aí até que suja tudo"): the dirt the
    /// truck had before, which the new colour (`dust_rgb`, `mud_rgb`) covers patch by patch, the low edges and the
    /// wheels first, as `cover` grows `0..=1` while driving. At 1 the new colour is all over and becomes the base.
    pub base_dust_rgb: [f32; 3],
    pub base_mud_rgb: [f32; 3],
    pub cover: f32,
}

impl Default for UnitDirt {
    fn default() -> Self {
        Self {
            dust: 0.0,
            mud: 0.0,
            grime: 0.0,
            wetness: 0.0,
            tread_clean: 0.0,
            salt: 0.0,
            dust_rgb: DEFAULT_DUST_RGB,
            mud_rgb: DEFAULT_MUD_RGB,
            base_dust_rgb: DEFAULT_DUST_RGB,
            base_mud_rgb: DEFAULT_MUD_RGB,
            cover: 1.0,
        }
    }
}

impl UnitDirt {
    /// Combined visual dirt level in `0.0..=1.0` for HUD/phone percentage display.
    pub fn total(&self) -> f32 {
        (self.dust * 0.65 + self.mud * 1.0 + self.grime * 0.75 + self.salt * 0.45).clamp(0.0, 1.0)
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// Advances dirt simulation for one unit over `dt` seconds.
    ///
    /// What happens, by surface (see [`SurfaceKind::traits`]): dry loose ground builds dust (and some mud), wet
    /// ground builds mud and turns the dust already on into mud; wet asphalt sprays grey grime; winter roads leave
    /// slush and salt. Rain falling (not just a wet road) rinses the loose dust off and, hard and at speed, a
    /// little of the mud and salt; then the mud dries (its wetness falls) faster with wind.
    pub fn step(&mut self, dt: f32, speed_mps: f32, weather: Weather, surface: SurfaceKind, mult: f32) {
        self.step_on(dt, speed_mps, weather, surface, &Rates::uniform(mult), None);
    }

    /// [`Self::step`] with the colour of the ground seen under the truck ([`ground_tint`]): the dust and mud take it.
    pub fn step_on(
        &mut self,
        dt: f32,
        speed_mps: f32,
        weather: Weather,
        surface: SurfaceKind,
        rates: &Rates,
        ground: Option<[f32; 3]>,
    ) -> f32 {
        if dt <= 0.0 || !dt.is_finite() || rates.off() {
            return 0.0;
        }
        let dt = dt.min(0.5);
        let speed = speed_mps.abs();
        let road_wet = weather.road_wet.clamp(0.0, 1.0);
        let raining = weather.raining.clamp(0.0, 1.0);
        let wet_ground = road_wet.max(raining);
        // Mud only when it makes sense (owner 2026-12-09: on an earth road with no rain the truck got full of mud): the
        // map's mud roads (Brazilian map mods give theirs the `snow` substance, so the truck slides) are earth while
        // the ground is dry, and turn to mud only in the rain or after it (`weather` says how long: `mud_after`).
        let surface = if wet_ground <= WET_GROUND && matches!(surface, SurfaceKind::Mud | SurfaceKind::Snow) {
            SurfaceKind::Dirt
        } else {
            surface
        };

        // The dirt's own wetness: soaked fast by rain or a muddy/slushy road, dries slowly, faster with wind.
        let target_wet = match surface {
            SurfaceKind::Mud => wet_ground.max(0.85),
            SurfaceKind::Snow => wet_ground.max(0.70),
            // Parked, a wet road no longer splashes it: only the rain (and a little damp) keeps it wet.
            _ if speed < 0.4 => raining.max(0.5 * road_wet),
            _ => wet_ground,
        }
        .clamp(0.0, 1.0);
        let wet_rate = if target_wet > self.wetness { 0.08 } else { (0.012 + (speed / 30.0) * 0.02) * rates.drying };
        self.wetness = (self.wetness + (target_wet - self.wetness) * (wet_rate * dt).min(1.0)).clamp(0.0, 1.0);

        // Rain falling rinses: loose dust first, then it softens the mud and some runs off (parked too, faster with
        // the wind of driving), and a little of the road film. It goes at the same pace as the chosen intensity
        // dirties (Realistic is the base), or in Test mode the spray of a wet road would always win over the rain.
        if raining > 0.10 {
            let wind = (speed / 22.2).clamp(0.0, 1.4);
            let rain = raining * rates.rinse * dt;
            // Rain doesn't wash a truck clean (owner's test, 2026-12-02: parked in the rain it went to 0 %): the
            // caked-on mud and the road film stay, only a wash takes them.
            let dust_before = self.dust;
            self.dust = (self.dust - (0.0040 + 0.0030 * wind) * rain).max(0.0);
            // Driving on loose ground in the rain the wheels throw up more mud than the rain takes off (owner's
            // test, 2026-12-02: on the earth road in the rain the truck kept getting cleaner): the mud stays and all
            // the wet dust turns to mud.
            let splashing = speed >= 0.4 && surface != SurfaceKind::Paved;
            if !splashing {
                let floor = if speed < 0.4 { RAIN_LEAVES_MUD_PARKED } else { RAIN_LEAVES_MUD };
                self.mud = (self.mud - (0.0010 + 0.0015 * wind) * rain).max(self.mud.min(floor));
            }
            // Parked most of it stays as mud; driving on asphalt the wind and the road's spray take more off.
            let share = if splashing {
                1.0
            } else if speed < 0.4 {
                RAIN_DUST_TO_MUD
            } else {
                0.6
            };
            // Wet dust doesn't vanish, it turns to mud and runs down in streaks (owner's test, 2026-12-02: after a
            // dusty earth road the rain left the truck looking clean): part of what the rain takes off stays as mud
            // in the dust's own colour, a little darker.
            let cap = if splashing { 1.0 } else { RAIN_MUD_CAP };
            let to_mud = ((dust_before - self.dust) * share).min((cap - self.mud).max(0.0));
            if to_mud > 0.0 {
                let wet_dust = self.dust_rgb.map(|c| c * 0.78);
                mix_colour(&mut self.mud_rgb, self.mud, to_mud, wet_dust);
                self.mud += to_mud;
            }
            self.grime = (self.grime - 0.0006 * rain).max(self.grime.min(RAIN_LEAVES_GRIME));
            self.salt = (self.salt - 0.0015 * (0.4 + wind) * rain).max(0.0);
        }

        // Moving factor: 0 while stopped (< ~1.5 km/h), ramps smoothly up to highway speed (~80 km/h).
        if speed < 0.4 {
            return 0.0;
        }
        let speed_factor = (speed / 22.2).clamp(0.08, 1.4);
        let dist_m = speed * dt;
        let t = surface.traits().tinted(surface, ground);
        self.spread_cover(dt * speed_factor, t.dust_rgb);
        let wet = wet_ground > WET_GROUND;
        let k = dt * speed_factor * rates.dirty[situation(surface, wet) as usize];

        // Treads: rolling on clean hard ground wipes them (faster in the wet), loose ground fills them.
        let tread_m = if t.tread_m > 0.0 && wet { t.tread_m * 0.6 } else { t.tread_m };
        self.tread_clean = (self.tread_clean + dist_m / tread_m).clamp(0.0, 1.0);

        let (mut add_dust, mut add_mud) = if wet {
            (t.dust_wet * k, t.mud_wet * (0.4 + wet_ground) * k)
        } else {
            (t.dust_dry * k, t.mud_dry * k)
        };
        let mut add_grime = t.grime * k;
        if surface == SurfaceKind::Paved && wet {
            // Wet asphalt: the spray is grey road film, not soil.
            add_grime = 0.0022 * wet_ground * k;
            add_mud = 0.0004 * wet_ground * k;
            self.dust = (self.dust - 0.0015 * wet_ground * k).max(0.0);
        }
        if wet && surface != SurfaceKind::Paved {
            // Wet loose ground: the dust already on turns into mud.
            let converted = (self.dust * 0.15 * wet_ground * dt).min(self.dust);
            self.dust -= converted;
            add_mud += converted;
            add_dust = add_dust.max(0.0);
        }
        // What lands now lies on top and is what shows: it counts three times its amount in the colour, so the dirt
        // takes the new road's colour within a few minutes instead of keeping the last one's.
        mix_colour(&mut self.dust_rgb, self.dust, add_dust * 3.0, t.dust_rgb);
        mix_colour(&mut self.mud_rgb, self.mud, add_mud * 3.0, t.mud_rgb);
        if ground.is_some() && surface != SurfaceKind::Paved {
            // A truck already full of dirt keeps taking on the new ground's: its top layer is renewed as it drives,
            // even when the amounts can't grow (owner's test, 2026-12-06: at 100 % mud from an old gravel road it
            // stayed grey on the red earth, the 3x mix above too small against a full coat). About a minute and a
            // half at road speed to come most of the way.
            let renew = (dt * speed_factor / 45.0).clamp(0.0, 1.0);
            mix_colour(&mut self.dust_rgb, 1.0 - renew, renew, t.dust_rgb);
            mix_colour(&mut self.mud_rgb, 1.0 - renew, renew, t.mud_rgb);
        }
        if surface != SurfaceKind::Paved {
            // Fresh mud covers the grey road film under it; settling dust does too, slower (owner, 2026-12-06: on a
            // dry earth road the dirt stayed grey).
            self.grime = (self.grime - add_mud * 0.6 - add_dust * 0.25).max(0.0);
        }
        self.dust = (self.dust + add_dust).clamp(0.0, 1.0);
        self.mud = (self.mud + add_mud).clamp(0.0, 1.0);
        self.grime = (self.grime + add_grime).clamp(0.0, 1.0);
        self.salt = (self.salt + t.salt * (0.5 + 0.5 * wet_ground) * k).clamp(0.0, 1.0);
        add_dust + add_mud + add_grime
    }

    /// The new colour spreading over the old one ([`Self::cover`]): about a minute and a half at road speed to
    /// cover all. Once it has, it is the base the next one spreads over. Onto a ground of another colour with the last
    /// change done (or nearly: what would still jump is small), the spreading starts again from the edges.
    fn spread_cover(&mut self, drive: f32, ground_dust: [f32; 3]) {
        let far = |a: [f32; 3], b: [f32; 3]| (0..3).map(|i| (a[i] - b[i]).abs()).fold(0.0f32, f32::max);
        let left = far(self.dust_rgb, self.base_dust_rgb).max(far(self.mud_rgb, self.base_mud_rgb)) * (1.0 - self.cover);
        if self.cover >= 1.0 || (far(ground_dust, self.dust_rgb) > 0.10 && left < 0.03) {
            self.base_dust_rgb = self.dust_rgb;
            self.base_mud_rgb = self.mud_rgb;
            self.cover = 0.0;
        }
        self.cover = (self.cover + drive / 90.0).min(1.0);
    }

    /// Gradually washes the unit over `dt` seconds (for realistic gas-station washing).
    pub fn wash_step(&mut self, dt: f32) -> bool {
        self.wash_step_at(dt, 1.0)
    }

    /// [`Self::wash_step`] at `pace` times the Realistic wash (its slider).
    pub fn wash_step_at(&mut self, dt: f32, pace: f32) -> bool {
        let rate = (dt.clamp(0.0, 0.5)) * 0.35 * pace.max(0.05);
        self.dust = (self.dust - rate).max(0.0);
        self.mud = (self.mud - rate * 0.85).max(0.0);
        self.grime = (self.grime - rate).max(0.0);
        self.salt = (self.salt - rate).max(0.0);
        self.wetness = (self.wetness + rate * 1.5).clamp(0.0, 1.0);
        self.total() <= 0.005
    }

    /// This unit as a line of the saved state (`dust|mud|grime|wet|tread|salt|dust rgb|mud rgb`).
    fn to_fields(self) -> String {
        let [dr, dg, db] = self.dust_rgb;
        let [mr, mg, mb] = self.mud_rgb;
        format!(
            "{:.4}|{:.4}|{:.4}|{:.4}|{:.4}|{:.4}|{dr:.3}|{dg:.3}|{db:.3}|{mr:.3}|{mg:.3}|{mb:.3}",
            self.dust, self.mud, self.grime, self.wetness, self.tread_clean, self.salt
        )
    }

    /// The other way round ([`Self::to_fields`]); colours missing (older lines) stay the default.
    fn from_fields(nums: &[f32]) -> Option<Self> {
        if nums.len() < 4 {
            return None;
        }
        let at = |i: usize, default: f32| nums.get(i).copied().unwrap_or(default).clamp(0.0, 1.0);
        let mut unit = Self {
            dust: at(0, 0.0),
            mud: at(1, 0.0),
            grime: at(2, 0.0),
            wetness: at(3, 0.0),
            tread_clean: at(4, 0.0),
            salt: at(5, 0.0),
            ..Self::default()
        };
        if nums.len() >= 12 {
            unit.dust_rgb = [at(6, 0.5), at(7, 0.4), at(8, 0.3)];
            unit.mud_rgb = [at(9, 0.3), at(10, 0.2), at(11, 0.1)];
        }
        Some(unit)
    }
}

/// Above this the ground counts as wet (mud, not dust; grey spray on asphalt).
const WET_GROUND: f32 = 0.15;

/// Which slider's pace a surface goes at, dry or wet.
fn situation(surface: SurfaceKind, wet: bool) -> westplay_shared::dirt_rates::DirtSituation {
    use westplay_shared::dirt_rates::DirtSituation as S;
    match (surface, wet) {
        (SurfaceKind::Paved, false) => S::AsphaltDry,
        (SurfaceKind::Paved, true) => S::AsphaltWet,
        (SurfaceKind::Mud | SurfaceKind::Snow, true) => S::Mud,
        (_, false) => S::EarthDry,
        (_, true) => S::EarthWet,
    }
}

/// How wet the ground is for the dirt (owner 2026-12-09: "por quanto tempo depois que a chuva para o chão continua com
/// lama"): the game's own while it rains; after, wet for `mud_after` game minutes from when it stopped, drying through
/// them, then dry, whatever the game's road wetness says (it stays far longer). Game minutes, the game's clock: its
/// weather turns by it, and a night's sleep dries the roads. `now` (the game's time, minutes) unknown: the game's.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
struct AfterRain {
    /// When the rain last stopped (or, the road found wet, when that was seen), and how wet it was then.
    since: Option<(u32, f32)>,
}

impl AfterRain {
    fn ground(&mut self, weather: Weather, now: Option<u32>, mud_after: u16) -> Weather {
        let Some(now) = now else { return weather };
        if weather.raining > 0.0 {
            self.since = Some((now, weather.road_wet.max(weather.raining)));
            return weather;
        }
        if self.since.is_none() && weather.road_wet > WET_GROUND {
            // Wet when first seen (a save made in the rain): drying from now.
            self.since = Some((now, weather.road_wet));
        }
        let dry = Weather { road_wet: 0.0, raining: 0.0 };
        let Some((at, wet)) = self.since else { return dry };
        if now < at {
            // The clock went back (another profile): what was is no more.
            self.since = None;
            return dry;
        }
        let since = (now - at) as f32;
        if mud_after == 0 || since >= f32::from(mud_after) {
            return dry;
        }
        let left = 1.0 - since / f32::from(mud_after);
        // Wet all through (above `WET_GROUND`), less and less: the mud it throws tapers off.
        Weather { road_wet: wet.max(0.4) * (0.4 + 0.6 * left), raining: 0.0 }
    }
}

/// The game minutes the ground stays muddy after the rain when the engine doesn't say (Realistic's).
const MUD_AFTER_DEFAULT: u16 = 90;

/// The ground most of the wheels are on (a tie: the dirtier). Not the dirtiest of any wheel: a lifted axle's wheels
/// touch nothing, keep the last ground they rolled on, and kept a rodotrem's tyres "on earth" on the asphalt for good,
/// their treads never wiped (owner's test, 2026-12-06: the tractor's treads clean, the trailers' muddy).
/// A wheel slot the vehicle doesn't have: no substance, so it doesn't count. The slots were 0 before, the index of
/// the game's `static` (asphalt): a 3-axle truck's ten empty slots outvoted its six wheels on the earth road and its
/// treads went black there (owner's test, 2026-12-06, Paraná earth road).
const NO_WHEEL: u32 = u32::MAX;

fn most_wheels_on<'a>(wheels: impl Iterator<Item = &'a u32>, substances: &HashMap<u32, SurfaceKind>) -> Option<SurfaceKind> {
    let mut count = [0u32; 6];
    let mut any = false;
    for kind in wheels.filter_map(|id| substances.get(id).copied()) {
        count[(kind as usize).min(5)] += 1;
        any = true;
    }
    if !any {
        return None;
    }
    let best = (0..6).rev().max_by_key(|&i| (count[i], i)).unwrap_or(0);
    [SurfaceKind::Paved, SurfaceKind::Grass, SurfaceKind::Gravel, SurfaceKind::Dirt, SurfaceKind::Snow, SurfaceKind::Mud]
        .into_iter()
        .find(|k| *k as usize == best)
}

struct State {
    substances: HashMap<u32, SurfaceKind>,
    truck_wheels: [u32; crate::reversing::MOST_WHEELS],
    trailer_wheels: [u32; crate::reversing::MOST_WHEELS],
    truck_id: String,
    /// Each coupled trailer's key in the saved state ([`trailer_key`]; empty: not known or none coupled).
    trailer_keys: [String; MAX_TRAILERS],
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
    /// Seconds the drops take to dry after the rain, parked, from soaked (the player's choice; the road's wind dries
    /// them three times faster).
    rain_drops_dry_s: u16,
    /// Live bodywork water film / droplet wetness (`0.0..=1.0`), builds in rain/WAP/test and dries with wind.
    body_wetness: f32,
    /// Smoothed active rainfall intensity (`0.0..=1.0`).
    active_rain: f32,
    /// Smoothed forward relative wind (`speed_mps / 25.0`, clamped `-0.4..=1.3`).
    wind_speed: f32,
    /// Monotonic animation time in seconds for water droplet flow (pauses when game pauses).
    rain_time: f32,
    /// The weather as last read from the app (for the shader: rain rinsing the dust).
    weather: Weather,
    /// The sliders' steps in force (the engine's) and the game minutes of mud after the rain.
    steps: [i8; westplay_shared::dirt_rates::SITUATIONS],
    mud_after: u16,
    after_rain: AfterRain,
}

impl Default for State {
    fn default() -> Self {
        Self {
            substances: HashMap::new(),
            truck_wheels: [NO_WHEEL; crate::reversing::MOST_WHEELS],
            trailer_wheels: [NO_WHEEL; crate::reversing::MOST_WHEELS],
            truck_id: String::new(),
            trailer_keys: Default::default(),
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
            rain_drops_dry_s: westplay_shared::RAIN_DROPS_DRY_DEFAULT_S,
            body_wetness: 0.0,
            active_rain: 0.0,
            wind_speed: 0.0,
            rain_time: 0.0,
            weather: Weather { road_wet: 0.0, raining: 0.0 },
            steps: [0; westplay_shared::dirt_rates::SITUATIONS],
            mud_after: MUD_AFTER_DEFAULT,
            after_rain: AfterRain::default(),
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
    // Every name with its class, once a session: the probe for maps (and map mods) whose names aren't the game's.
    let mut named = Vec::with_capacity(entries.len());
    for (idx, name) in entries {
        let kind = SurfaceKind::from_name(name);
        named.push(format!("{name}={kind:?}"));
        s.substances.insert(*idx, kind);
    }
    log!("dirt: {} substances mapped: {}", s.substances.len(), named.join(", "));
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

/// How many vehicles the saved state remembers (the oldest are forgotten first).
const SAVED_MOST: usize = 64;

/// One saved vehicle: `T` a truck (by its id), `R` a trailer (by [`trailer_key`]).
#[derive(Debug, Clone, PartialEq)]
struct SavedLine {
    kind: char,
    key: String,
    unit: UnitDirt,
}

/// Reads the saved state's lines: `T|id|fields` and `R|key|fields` ([`UnitDirt::to_fields`]), and the older
/// `id|truck 4|trailer 4|truck tread|trailer tread` (its truck taken; its trailer, which was any trailer coupled to
/// that truck, dropped: each trailer now keeps its own).
fn parse_saved(text: &str) -> Vec<SavedLine> {
    let mut out = Vec::new();
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
        let parts: Vec<&str> = line.split('|').map(str::trim).collect();
        let nums = |from: usize| parts[from..].iter().filter_map(|p| p.parse::<f32>().ok()).collect::<Vec<f32>>();
        match parts.first() {
            Some(&kind @ ("T" | "R")) if parts.len() >= 3 => {
                if let Some(unit) = UnitDirt::from_fields(&nums(2)) {
                    out.push(SavedLine { kind: kind.chars().next().unwrap_or('T'), key: parts[1].to_owned(), unit });
                }
            }
            Some(id) if parts.len() >= 9 => {
                let n = nums(1);
                if n.len() >= 8 {
                    let truck = [n[0], n[1], n[2], n[3], n.get(8).copied().unwrap_or(0.0)];
                    if let Some(unit) = UnitDirt::from_fields(&truck) {
                        out.push(SavedLine { kind: 'T', key: (*id).to_owned(), unit });
                    }
                }
            }
            _ => {}
        }
    }
    out
}

/// Puts `updates` into the saved lines (replacing each vehicle's own), the newest last, at most [`SAVED_MOST`].
fn merge_saved(mut lines: Vec<SavedLine>, updates: &[SavedLine]) -> Vec<SavedLine> {
    for update in updates {
        lines.retain(|l| !(l.kind == update.kind && l.key == update.key));
        lines.push(update.clone());
    }
    if lines.len() > SAVED_MOST {
        lines.drain(0..lines.len() - SAVED_MOST);
    }
    lines
}

fn render_saved(lines: &[SavedLine]) -> String {
    lines.iter().map(|l| format!("{}|{}|{}", l.kind, l.key, l.unit.to_fields())).collect::<Vec<_>>().join("\n")
}

fn load_saved(kind: char, key: &str) -> Option<UnitDirt> {
    if key.is_empty() {
        return None;
    }
    let text = fs::read_to_string(state_file_path()).ok()?;
    parse_saved(&text).into_iter().rev().find(|l| l.kind == kind && l.key == key).map(|l| l.unit)
}

/// Saves the truck and every trailer that has a key.
fn save_all(s: &State) {
    let mut updates = Vec::new();
    if !s.truck_id.is_empty() {
        updates.push(SavedLine { kind: 'T', key: s.truck_id.clone(), unit: s.truck });
    }
    for (key, unit) in s.trailer_keys.iter().zip(s.trailers.iter()) {
        if !key.is_empty() {
            updates.push(SavedLine { kind: 'R', key: key.clone(), unit: *unit });
        }
    }
    if updates.is_empty() {
        return;
    }
    let path = state_file_path();
    let lines = parse_saved(&fs::read_to_string(&path).unwrap_or_default());
    let _ = fs::write(&path, render_saved(&merge_saved(lines, &updates)));
}

/// A trailer's key for the saved state, from its configuration: its plate (and country) when it has one, which is
/// the one trailer; else its kind (`id`), so a company trailer of a job keeps its dirt while coupled. `|` and line
/// breaks are dropped (they'd break the file).
pub fn trailer_key(id: &str, plate: &str, plate_country: &str) -> String {
    let clean = |s: &str| s.chars().filter(|c| !matches!(c, '|' | '\n' | '\r')).collect::<String>();
    let (plate, id) = (clean(plate.trim()), clean(id.trim()));
    if !plate.is_empty() {
        format!("{}:{plate}", clean(plate_country.trim()))
    } else {
        id
    }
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
    save_all(&s);
    s.truck_id = truck_id.to_owned();
    s.washing = false;
    s.last_frame = None;
    s.last_logged_bucket = 0;
    s.wash_grids[0].reset();
    s.truck_wheels = [NO_WHEEL; crate::reversing::MOST_WHEELS];
    if let Some(saved) = load_saved('T', truck_id) {
        s.truck = saved;
        log!("dirt: restored saved state for {truck_id} (truck {:.0}%)", s.truck.total() * 100.0);
    } else {
        s.truck.clear();
    }
}

/// Switches a trailer's dirt when another one is coupled in its place (`slot` 0 = the first trailer); an empty
/// `key` means none is coupled there now. Each trailer keeps its own dirt, saved by [`trailer_key`].
pub fn trailer_changed(slot: usize, key: &str) {
    if slot >= MAX_TRAILERS {
        return;
    }
    let mut s = STATE.lock().unwrap_or_else(|e| e.into_inner());
    if s.trailer_keys[slot] == key {
        return;
    }
    save_all(&s);
    s.trailer_keys[slot] = key.to_owned();
    s.wash_grids[slot + 1].reset();
    if slot == 0 {
        s.trailer_wheels = [NO_WHEEL; crate::reversing::MOST_WHEELS];
    }
    s.trailers[slot] = if key.is_empty() { UnitDirt::default() } else { load_saved('R', key).unwrap_or_default() };
    if !key.is_empty() {
        log!("dirt: trailer {} is {key} ({:.0}% dirty)", slot + 1, s.trailers[slot].total() * 100.0);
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

/// The drops on, the bodywork wet.
#[cfg(test)]
pub fn force_rain_drops_for_test() {
    let mut s = STATE.lock().unwrap_or_else(|e| e.into_inner());
    s.body_wetness = 1.0;
    s.rain_drops_intensity = 2;
    s.active_rain = 1.0;
    // As in the game: the dirt on, the truck clean.
    s.intensity = DirtIntensity::Realistic;
    drop(s);
    assert!(frame_begins() && shows_to_draws() && !foam_to_draws(0));
}

/// Returns true if exterior bodywork water droplets are enabled and visible.
pub fn has_visible_rain_drops() -> bool {
    rain_drops_state().is_visible()
}

/// Returns true if EITHER 3D dirt/foam OR exterior bodywork water droplets need the per-piece GPU pass.
/// "Ver peças" on the phone: the renderer colours each recognised piece instead of drawing dirt.
static SHOW_PIECES: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Whether the phone asked to see the recognised pieces ([`SHOW_PIECES`]).
pub fn show_pieces() -> bool {
    SHOW_PIECES.load(Ordering::Relaxed)
}

pub fn has_visible_surface_fx() -> bool {
    has_visible_dirt() || has_visible_rain_drops()
}

/// What a frame's draws ask of the dirt, worked out once a frame ([`frame_begins`]): a bit for each unit with foam, and
/// one for anything to show. Asked of the grids at every draw, a clean truck's five were looked through whole each time
/// (30 thousand voxels, ~10 us, twice a draw: the drops' fall from 150 to 30 fps, owner's tests 2026-12-24).
static FOR_DRAWS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
const SHOWS: u32 = 1 << 31;

/// At each present: whether there's dirt, foam or drops to show, kept for the next frame's draws.
pub fn frame_begins() -> bool {
    let shows = has_visible_surface_fx();
    let foam = (0..MAX_UNITS).fold(0, |bits, u| bits | u32::from(unit_has_foam(u)) << u);
    FOR_DRAWS.store(foam | if shows { SHOWS } else { 0 }, Ordering::Relaxed);
    shows
}

/// [`has_visible_surface_fx`], as of the frame's beginning.
#[inline]
pub fn shows_to_draws() -> bool {
    FOR_DRAWS.load(Ordering::Relaxed) & SHOWS != 0
}

/// [`unit_has_foam`], as of the frame's beginning.
#[inline]
pub fn foam_to_draws(unit: usize) -> bool {
    unit < MAX_UNITS && FOR_DRAWS.load(Ordering::Relaxed) & 1 << unit != 0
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

/// The ground under each wheel (the truck's, the first trailer's; for the trailers behind it, what most of the first's
/// wheels are on), and how wet it is (0..1); `None` with the dirt off. For the tyre tracks.
pub(crate) fn wheel_surfaces() -> Option<([[Option<SurfaceKind>; crate::reversing::MOST_WHEELS]; 3], f32)> {
    let s = STATE.lock().unwrap_or_else(|e| e.into_inner());
    if s.intensity.multiplier() <= 0.0 {
        return None;
    }
    let of = |wheels: &[u32; crate::reversing::MOST_WHEELS]| wheels.map(|id| s.substances.get(&id).copied());
    let behind = most_wheels_on(s.trailer_wheels.iter(), &s.substances);
    let kinds = [of(&s.truck_wheels), of(&s.trailer_wheels), [behind; crate::reversing::MOST_WHEELS]];
    Some((kinds, s.weather.road_wet.clamp(0.0, 1.0)))
}

/// The weather as the dirt last read it (road wetness, rain falling now).
pub fn weather() -> Weather {
    STATE.lock().unwrap_or_else(|e| e.into_inner()).weather
}

#[cfg(test)]
pub fn set_weather_for_test(weather: Weather) {
    STATE.lock().unwrap_or_else(|e| e.into_inner()).weather = weather;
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
        if unit_idx == 0 {
            s.last_logged_bucket = 0;
        }
        save_all(&s);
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

    let (weather, at_station, wash_requested, rain_drops_cfg) = if let Some(b) = bridge::get() {
        let cfg = b.host.dirt_config.load(Ordering::Acquire);
        if (cfg & (1 << 16)) != 0 {
            s.intensity = DirtIntensity::from_u32(cfg & 0x7);
            s.simulate_station = (cfg & (1 << 3)) != 0;
            SHOW_PIECES.store((cfg & (1 << 18)) != 0, Ordering::Relaxed);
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
        if let Some(minutes) = westplay_shared::dirt_rates::unpack_mud_after(b.host.dirt_mud_after.load(Ordering::Acquire)) {
            s.steps = westplay_shared::dirt_rates::unpack([
                b.host.dirt_rates[0].load(Ordering::Acquire),
                b.host.dirt_rates[1].load(Ordering::Acquire),
            ]);
            s.mud_after = minutes;
        }
        let raining_now = (cfg & (1 << 17)) != 0;
        let weather = Weather { road_wet: rain_pct, raining: if raining_now { rain_pct.max(0.65) } else { 0.0 } };
        (weather, at_site, wash_req, rd_cfg)
    } else {
        (Weather::default(), false, false, None)
    };
    s.weather = weather;
    // The ground as the dirt has it: wet while it rains and `mud_after` game minutes after.
    let game_minutes = bridge::get().and_then(|b| b.plugin.telemetry.read()).map(|t| t.game_time);
    let mud_after = s.mud_after;
    let weather = s.after_rain.ground(weather, game_minutes, mud_after);
    let rain = weather.road_wet;
    if let Some(rd) = rain_drops_cfg {
        s.rain_drops_intensity = rd.intensity;
        s.rain_drops_test = rd.test_mode;
        s.rain_drops_dry_s = rd.dry_s;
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
            save_all(&s);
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
        for g in &mut s.wash_grids {
            g.age_foam(dt, weather.raining);
        }
        if s.washing {
            if !at_station {
                // Drove away before finishing wash.
                s.washing = false;
            } else {
                let pace = westplay_shared::dirt_rates::factor(s.steps[westplay_shared::dirt_rates::DirtSituation::Wash as usize]);
                let done_truck = s.truck.wash_step_at(dt, pace);
                let mut done_all = done_truck;
                for t in &mut s.trailers {
                    if !t.wash_step_at(dt, pace) {
                        done_all = false;
                    }
                }
                if done_all {
                    s.washing = false;
                    s.last_logged_bucket = 0;
                    save_all(&s);
                    log!("dirt: gas-station wash complete");
                }
            }
        } else {
            let mult = s.intensity.multiplier();
            // The single levels are presets of the sliders now: the engine's steps set the pace (Realistic's at 0).
            let rates = Rates::from_steps(s.intensity, s.steps);
            if mult > 0.0 {
                let truck_surface = most_wheels_on(s.truck_wheels.iter(), &s.substances).unwrap_or(SurfaceKind::Paved);

                let trailer_surface = if trailer_connected {
                    most_wheels_on(s.trailer_wheels.iter(), &s.substances).unwrap_or(truck_surface)
                } else {
                    SurfaceKind::Paved
                };

                let before_truck = s.truck.total();
                let ground = ground_tint();
                let thrown = s.truck.step_on(dt, speed_mps, weather, truck_surface, &rates, ground);
                // What the road throws dirties a washed patch again even on a truck already full of dirt, whose
                // amounts can't grow (owner's test, 2026-12-06: a patch washed stayed clean for good).
                let delta_truck = (s.truck.total() - before_truck).max(thrown).max(0.0);
                if delta_truck > 0.0 {
                    s.wash_grids[0].decay(delta_truck * RESOIL);
                }
                if trailer_connected {
                    // The first trailer and, behind it, those of a double/triple that are coupled now (each its own).
                    let extras = crate::telemetry::extra_trailers();
                    for i in 0..MAX_TRAILERS {
                        if i > 0 && !extras.get(i - 1).is_some_and(|e| e.connected) {
                            continue;
                        }
                        let before_t = s.trailers[i].total();
                        let thrown = s.trailers[i].step_on(dt, speed_mps, weather, trailer_surface, &rates, ground);
                        let dt_val = (s.trailers[i].total() - before_t).max(thrown).max(0.0);
                        if dt_val > 0.0 {
                            s.wash_grids[i + 1].decay(dt_val * RESOIL);
                        }
                    }
                }

                // Track whether the game is currently generating a trailing road-dust cloud behind the wheels.
                let on_loose = truck_surface.raises_dust() || (trailer_connected && trailer_surface.raises_dust());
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
            save_all(&s);
        }

        // Independent bodywork rain-droplets & wind-drying physics (runs even when 3D dirt is Off!). Only rain
        // falling now wets the body: the road's wetness (both numbers the host sends) stays long after it stops,
        // and the drops stayed with it (the owner, 2026-12-06).
        let live_rain = drops_rain(s.weather, rain_drops_cfg.map(|rd| rd.active_rain_pct));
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

/// How hard it rains on the bodywork (`0..=1`): the host's rain level while the sky rains, nothing once it stops.
fn drops_rain(weather: Weather, host_pct: Option<u8>) -> f32 {
    if weather.raining <= 0.0 {
        return 0.0;
    }
    host_pct.map_or(0.0, |p| f32::from(p) / 100.0).max(weather.raining)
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
        // From soaked, the player's seconds parked (45 unless chosen), a third of them on the highway.
        let parked_rate = 1.0 / f32::from(westplay_shared::rain_drops_dry_s(s.rain_drops_dry_s));
        let dry_rate = parked_rate * (1.0 + 2.0 * wind_dry);
        s.body_wetness = (s.body_wetness - dry_rate * dt).max(0.0);
    }

    let target_wind = (speed_mps / 25.0).clamp(-0.4, 1.3);
    s.wind_speed = (s.wind_speed + (target_wind - s.wind_speed) * (3.5 * dt).min(1.0)).clamp(-0.4, 1.3);
    s.rain_time = (s.rain_time + dt) % 7200.0;
}

#[cfg(test)]
mod tests {
    use super::*;

    const DRY: Weather = Weather { road_wet: 0.0, raining: 0.0 };

    fn drive(unit: &mut UnitDirt, secs: u32, speed: f32, weather: Weather, surface: SurfaceKind) {
        for _ in 0..secs * 2 {
            unit.step(0.5, speed, weather, surface, 1.0);
        }
    }

    #[test]
    fn dry_earth_and_dry_mud_roads_give_dust_not_mud() {
        // Owner 2026-12-09: on an earth road with no rain the truck got full of mud.
        for surface in [SurfaceKind::Dirt, SurfaceKind::Gravel, SurfaceKind::Grass, SurfaceKind::Mud, SurfaceKind::Snow] {
            let mut unit = UnitDirt::default();
            drive(&mut unit, 1800, 20.0, DRY, surface);
            assert_eq!(unit.mud, 0.0, "{surface:?}: mud on dry ground");
            assert!(unit.dust > 0.3, "{surface:?}: dust {}", unit.dust);
        }
        // Wet, the map's mud road is mud again.
        let mut unit = UnitDirt::default();
        drive(&mut unit, 120, 15.0, Weather { road_wet: 0.8, raining: 0.0 }, SurfaceKind::Mud);
        assert!(unit.mud > 0.3, "wet mud road: {}", unit.mud);
    }

    #[test]
    fn the_ground_stays_muddy_only_for_the_minutes_set_after_the_rain() {
        let rain = Weather { road_wet: 0.7, raining: 0.8 };
        // The game's road keeps its wetness long after the rain: it no longer decides.
        let after = Weather { road_wet: 0.6, raining: 0.0 };
        let mut ground = AfterRain::default();
        assert!(ground.ground(rain, Some(1000), 90).road_wet > WET_GROUND);
        assert!(ground.ground(after, Some(1001), 90).road_wet > WET_GROUND);
        assert!(ground.ground(after, Some(1089), 90).road_wet > WET_GROUND);
        assert_eq!(ground.ground(after, Some(1090), 90).road_wet, 0.0);
        assert_eq!(ground.ground(after, Some(1500), 90).road_wet, 0.0);
        // 0 minutes: dry as soon as it stops.
        let mut ground = AfterRain::default();
        ground.ground(rain, Some(10), 0);
        assert_eq!(ground.ground(after, Some(10), 0).road_wet, 0.0);
        // Found wet (a save made in the rain): drying from then.
        let mut ground = AfterRain::default();
        assert!(ground.ground(after, Some(500), 30).road_wet > WET_GROUND);
        assert_eq!(ground.ground(after, Some(531), 30).road_wet, 0.0);
        // Dry from the start: dry.
        assert_eq!(AfterRain::default().ground(DRY, Some(5), 90).road_wet, 0.0);
        // The clock back (another profile): dry, not wet for hours.
        let mut ground = AfterRain::default();
        ground.ground(rain, Some(9000), 90);
        assert_eq!(ground.ground(DRY, Some(100), 90).road_wet, 0.0);
        // No game clock: the game's weather as it is.
        assert_eq!(AfterRain::default().ground(after, None, 90), after);
    }

    #[test]
    fn each_slider_sets_its_own_situations_pace() {
        use westplay_shared::dirt_rates::{DirtSituation, SITUATIONS};
        let mut steps = [0i8; SITUATIONS];
        steps[DirtSituation::EarthDry as usize] = 5;
        let faster = Rates::from_steps(DirtIntensity::Custom, steps);
        let realistic = Rates::from_steps(DirtIntensity::Realistic, [0; SITUATIONS]);
        let (mut a, mut b) = (UnitDirt::default(), UnitDirt::default());
        for _ in 0..120 {
            a.step_on(0.5, 15.0, DRY, SurfaceKind::Dirt, &faster, None);
            b.step_on(0.5, 15.0, DRY, SurfaceKind::Dirt, &realistic, None);
        }
        assert!((a.dust / b.dust - 2.0).abs() < 0.05, "twice as fast: {} vs {}", a.dust, b.dust);
        // Asphalt isn't touched by the earth's slider.
        let (mut a, mut b) = (UnitDirt::default(), UnitDirt::default());
        for _ in 0..120 {
            a.step_on(0.5, 15.0, DRY, SurfaceKind::Paved, &faster, None);
            b.step_on(0.5, 15.0, DRY, SurfaceKind::Paved, &realistic, None);
        }
        assert_eq!(a, b);
        // Off: nothing.
        let mut c = UnitDirt::default();
        c.step_on(0.5, 15.0, DRY, SurfaceKind::Dirt, &Rates::from_steps(DirtIntensity::Off, steps), None);
        assert_eq!(c, UnitDirt::default());
    }

    #[test]
    fn the_presets_dirty_as_the_old_levels_did() {
        use westplay_shared::dirt_rates::{preset, LEVEL_INTENSE, LEVEL_LIGHT, LEVEL_TEST};
        for (level, intensity) in
            [(LEVEL_LIGHT, DirtIntensity::Light), (LEVEL_INTENSE, DirtIntensity::Intense), (LEVEL_TEST, DirtIntensity::Test)]
        {
            let (steps, _) = preset(level).unwrap();
            let new = Rates::from_steps(intensity, steps);
            let old = Rates::uniform(intensity.multiplier());
            for (n, o) in new.dirty.iter().zip(old.dirty) {
                assert!((n - o).abs() / o < 0.06, "{intensity:?}: {n} vs {o}");
            }
            assert!((new.rinse - old.rinse).abs() / old.rinse < 0.06, "{intensity:?} rinse: {} vs {}", new.rinse, old.rinse);
        }
    }

    #[test]
    fn the_wash_slider_washes_faster() {
        let dirty = UnitDirt { dust: 0.8, mud: 0.8, grime: 0.5, ..UnitDirt::default() };
        let (mut slow, mut fast) = (dirty, dirty);
        let mut steps = (0, 0);
        while !slow.wash_step_at(0.5, 1.0) {
            steps.0 += 1;
        }
        while !fast.wash_step_at(0.5, 2.0) {
            steps.1 += 1;
        }
        assert!(steps.1 * 2 <= steps.0 + 2, "{steps:?}");
    }

    #[test]
    fn classifies_the_games_materials_and_map_mod_names() {
        use SurfaceKind::*;
        for (name, kind) in [
            ("road", Paved),
            ("road_smooth", Paved),
            ("road_coarse", Paved),
            ("concrete", Paved),
            ("rumble_stripe", Paved),
            ("metal", Paved),
            ("road_dirt", Gravel),
            ("gravel", Gravel),
            ("gravel_road", Gravel),
            ("dirt", Dirt),
            ("sand_desert", Dirt),
            ("grass", Grass),
            ("snow", Mud),
            ("road_snow", Mud),
            ("ice", Mud),
            ("mud_deep", Mud),
            ("water_puddle", Mud),
        ] {
            assert_eq!(SurfaceKind::from_name(name), kind, "{name}");
        }
        // The worst under any wheel wins.
        assert!(Mud > Snow && Snow > Dirt && Dirt > Gravel && Gravel > Grass && Grass > Paved);
    }

    #[test]
    fn dirt_accumulates_faster_on_dusty_and_muddy_roads_and_stays_clamped() {
        let mut paved = UnitDirt::default();
        let mut dusty = UnitDirt::default();
        let mut muddy = UnitDirt::default();
        drive(&mut paved, 30, 20.0, DRY, SurfaceKind::Paved);
        drive(&mut dusty, 30, 20.0, DRY, SurfaceKind::Dirt);
        drive(&mut muddy, 30, 20.0, Weather { road_wet: 0.8, raining: 0.0 }, SurfaceKind::Mud);

        assert!(paved.total() < 0.05, "paved should stay nearly clean: {}", paved.total());
        assert!(dusty.dust > 0.2, "dusty road should build dust: {}", dusty.dust);
        assert!(muddy.mud > dusty.mud, "muddy road should build more mud than dry dirt");
        assert!(muddy.total() <= 1.0 && muddy.total().is_finite());
    }

    #[test]
    fn each_ground_dirties_its_own_way_and_colours_the_dirt() {
        let mut gravel = UnitDirt::default();
        let mut grass = UnitDirt::default();
        let mut wet_dirt = UnitDirt::default();
        let mut winter = UnitDirt::default();
        drive(&mut gravel, 40, 18.0, DRY, SurfaceKind::Gravel);
        drive(&mut grass, 40, 18.0, DRY, SurfaceKind::Grass);
        drive(&mut wet_dirt, 40, 18.0, Weather { road_wet: 0.9, raining: 0.0 }, SurfaceKind::Dirt);
        drive(&mut winter, 40, 18.0, Weather { road_wet: 0.6, raining: 0.0 }, SurfaceKind::Snow);

        assert!(gravel.dust > 3.0 * grass.dust, "gravel raises far more dust than grass");
        assert!(wet_dirt.mud > 3.0 * wet_dirt.dust, "wet earth is mud, not dust");
        assert!(winter.salt > 0.1 && gravel.salt == 0.0, "only winter roads leave salt");
        // Gravel dust is grey-beige (blue close to red), earth dust ochre (far less blue).
        let blue_ratio = |c: [f32; 3]| c[2] / c[0];
        let mut earth = UnitDirt::default();
        drive(&mut earth, 40, 18.0, DRY, SurfaceKind::Dirt);
        assert!(blue_ratio(gravel.dust_rgb) > blue_ratio(earth.dust_rgb) + 0.2);
        assert!(gravel.tread_clean == 0.0, "loose ground fills the treads");
    }

    #[test]
    fn rain_rinses_dust_but_a_wet_road_alone_does_not_while_parked() {
        let start = UnitDirt { dust: 0.6, mud: 0.95, ..UnitDirt::default() };
        let mut rained = start;
        let mut wet_road = start;
        drive(&mut rained, 120, 0.0, Weather { road_wet: 0.9, raining: 0.9 }, SurfaceKind::Paved);
        drive(&mut wet_road, 120, 0.0, Weather { road_wet: 0.9, raining: 0.0 }, SurfaceKind::Paved);
        assert!(rained.dust < start.dust - 0.3, "rain falling rinses dust: {}", rained.dust);
        assert!((wet_road.dust - start.dust).abs() < 1e-6, "a wet road doesn't rinse a parked truck");
        assert!(rained.mud < start.mud - 0.05, "parked rain softens the mud and some runs off: {}", rained.mud);
        assert!(rained.mud >= RAIN_LEAVES_MUD_PARKED - 1e-4, "but leaves most of it: {}", rained.mud);
        assert!(start.dust - rained.dust > start.mud - rained.mud, "but slower than the loose dust");
        assert!((wet_road.mud - start.mud).abs() < 1e-6, "a wet road alone doesn't wash mud off either");
        assert!(rained.wetness > wet_road.wetness, "rain wets it, a wet road under a parked truck barely does");
    }

    #[test]
    fn driving_in_the_rain_on_asphalt_cleans_even_in_test_mode() {
        // Owner's test (2026-12-02): in Test mode the trailer went from 71 % to 100 % driving in the rain.
        let rain = Weather { road_wet: 1.0, raining: 1.0 };
        for mult in [0.12, REALISTIC, 0.65, 3.0] {
            let start = UnitDirt { dust: 0.5, mud: 0.6, grime: 0.3, ..UnitDirt::default() };
            let mut unit = start;
            for _ in 0..240 {
                unit.step(0.5, 22.0, rain, SurfaceKind::Paved, mult);
            }
            assert!(unit.total() < start.total() - 0.1, "x{mult}: {} -> {}", start.total(), unit.total());
        }
        // However long it rains, the caked-on mud stays: only a wash makes it clean.
        let mut soaked = UnitDirt { dust: 0.8, mud: 0.9, grime: 0.4, ..UnitDirt::default() };
        for _ in 0..2000 {
            soaked.step(0.5, 0.0, rain, SurfaceKind::Paved, 3.0);
        }
        assert!(soaked.dust < 0.01 && (soaked.mud - RAIN_LEAVES_MUD_PARKED).abs() < 1e-4, "{soaked:?}");
        assert!(soaked.total() > 0.3, "still visibly dirty: {}", soaked.total());
    }

    #[test]
    fn mud_on_a_red_earth_road_takes_the_road_colour_not_a_dark_brown() {
        // Owner, 2026-12-06: "a cor da lama não segue a da estrada". The road's own colour, bright orange-red.
        let road = [0.62, 0.33, 0.20];
        let t = SurfaceKind::Dirt.traits().tinted(SurfaceKind::Dirt, Some(road));
        let l = luminance(t.mud_rgb);
        assert!(l > 0.25, "as bright as the soil, a little darker: {:?}", t.mud_rgb);
        assert!(t.mud_rgb[0] > t.mud_rgb[2] * 2.0, "red, not brown-grey: {:?}", t.mud_rgb);
        // A truck muddy from elsewhere turns the road's colour within a few minutes of driving it wet.
        let mut unit = UnitDirt { mud: 0.9, grime: 0.5, mud_rgb: [0.26, 0.23, 0.20], ..UnitDirt::default() };
        let wet = Weather { road_wet: 1.0, raining: 1.0 };
        for _ in 0..600 {
            unit.step_on(0.5, 12.0, wet, SurfaceKind::Dirt, &Rates::uniform(REALISTIC), Some(road));
        }
        assert!(unit.mud_rgb[0] > unit.mud_rgb[2] * 1.8, "took the road's red: {:?}", unit.mud_rgb);
        assert!(unit.grime < 0.3, "fresh mud covers the grey film: {}", unit.grime);
    }

    #[test]
    fn rain_rinses_the_soap_and_the_soaped_dirt_but_not_the_unsoaped() {
        let mut grid = WashGrid::default();
        grid.spray([0.5, 0.3, 0.5], 0.1, false, true);
        let foamed = grid.voxels.chunks_exact(2).filter(|p| p[1] > 0).count();
        assert!(foamed > 0);
        // Dry: the foam only thins.
        let mut dry = WashGrid { voxels: grid.voxels.clone(), soaped: grid.soaped.clone(), ..WashGrid::default() };
        for _ in 0..200 {
            dry.age_foam(0.5, 0.0);
        }
        assert!(dry.has_foam(), "standing foam thins, it doesn't vanish");
        assert!(dry.voxels.chunks_exact(2).all(|p| p[0] == 0), "nothing rinsed");
        // Rain: it runs off and the soaped dirt comes clean.
        for _ in 0..200 {
            grid.age_foam(0.5, 1.0);
        }
        assert!(!grid.has_foam(), "the rain took the soap off");
        for (p, s) in grid.voxels.chunks_exact(2).zip(&grid.soaped) {
            assert!(p[0] <= *s, "never cleaner than it was soaped");
        }
        assert!(
            grid.voxels.chunks_exact(2).zip(&grid.soaped).filter(|(_, s)| **s > 0).all(|(p, s)| p[0] == *s),
            "the soaped part rinsed as clean as it was soaped"
        );
    }

    #[test]
    fn the_ground_colour_is_read_in_the_sun_not_in_the_trucks_shadow() {
        let sun = [0.57, 0.33, 0.20, 1.0];
        let shade = [0.22, 0.13, 0.08, 1.0];
        *GROUND.lock().unwrap() = None;
        observe_ground(&[sun, shade, shade, shade, sun, shade, [0.0; 4], [0.0; 4]]);
        let first = ground_tint().unwrap();
        assert!(luminance(first) > 0.30, "the sunlit spots set it: {first:?}");
        // All in shade next time: the hue may count, the brightness stays.
        for _ in 0..40 {
            observe_ground(&[shade, shade, shade, [0.0; 4], [0.0; 4], [0.0; 4], [0.0; 4], [0.0; 4]]);
        }
        let later = ground_tint().unwrap();
        assert!(luminance(later) > luminance(first) * 0.9, "{first:?} -> {later:?}");
        *GROUND.lock().unwrap() = None;
    }

    #[test]
    fn a_truck_already_full_of_grey_dirt_turns_red_on_red_earth() {
        // Owner's test (2026-12-06): at 100 % dust and mud from an old gravel road, two minutes on the red earth road
        // (dry, sunny) left it the gravel's grey.
        let dry = Weather { road_wet: 0.0, raining: 0.0 };
        let road = [0.65, 0.41, 0.29];
        let grey = UnitDirt {
            dust: 1.0,
            mud: 1.0,
            dust_rgb: [0.62, 0.58, 0.50],
            mud_rgb: [0.40, 0.36, 0.30],
            ..UnitDirt::default()
        };
        let mut unit = grey;
        for _ in 0..240 {
            unit.step_on(0.5, 16.0, dry, SurfaceKind::Gravel, &Rates::uniform(REALISTIC), Some(road));
        }
        assert!(unit.dust_rgb[0] > unit.dust_rgb[2] * 1.6, "red dust: {:?}", unit.dust_rgb);
        assert!(unit.mud_rgb[0] > unit.mud_rgb[2] * 1.6, "red mud: {:?}", unit.mud_rgb);
        // Without the ground seen, the old colours stay.
        let mut unseen = grey;
        for _ in 0..240 {
            unseen.step_on(0.5, 16.0, dry, SurfaceKind::Gravel, &Rates::uniform(REALISTIC), None);
        }
        assert!(unseen.mud_rgb[0] < unseen.mud_rgb[2] * 1.4, "{:?}", unseen.mud_rgb);
    }

    #[test]
    fn a_grey_earth_road_is_soil_but_grass_and_sky_are_not() {
        // Owner's test (2026-12-06): from the red road onto a grey one the dirt stayed red, the grey not taken as soil.
        assert!(soil_hue([0.55, 0.53, 0.50]).is_some());
        assert!(soil_hue([0.66, 0.40, 0.28]).is_some());
        assert!(soil_hue([0.30, 0.42, 0.20]).is_none());
        assert!(soil_hue([0.45, 0.55, 0.70]).is_none());
    }

    #[test]
    fn a_new_grounds_colour_spreads_over_the_old_one_bit_by_bit() {
        // Owner's test (2026-12-06): from the red road to a grey one the colour changed all at once; it should take
        // a few spots first, then the rest.
        let dry = Weather { road_wet: 0.0, raining: 0.0 };
        let red = [0.66, 0.40, 0.28];
        let grey = [0.55, 0.53, 0.50];
        let mut unit = UnitDirt { dust: 1.0, mud: 1.0, ..UnitDirt::default() };
        for _ in 0..600 {
            unit.step_on(0.5, 20.0, dry, SurfaceKind::Dirt, &Rates::uniform(REALISTIC), Some(red));
        }
        for _ in 0..20 {
            unit.step_on(0.5, 20.0, dry, SurfaceKind::Dirt, &Rates::uniform(REALISTIC), Some(grey));
        }
        assert!(unit.cover < 0.25, "ten seconds in, only a little of the new colour: {}", unit.cover);
        assert!(unit.base_dust_rgb[0] > unit.base_dust_rgb[2] * 1.6, "the red under it: {:?}", unit.base_dust_rgb);
        for _ in 0..200 {
            unit.step_on(0.5, 20.0, dry, SurfaceKind::Dirt, &Rates::uniform(REALISTIC), Some(grey));
        }
        assert!(unit.cover > 0.9 || unit.base_dust_rgb[0] < unit.base_dust_rgb[2] * 1.4, "after 110 s, most of it");
    }

    #[test]
    fn a_lifted_axle_doesnt_keep_the_trailer_on_earth() {
        // Owner's test (2026-12-06): a rodotrem's tyres stayed muddy on asphalt, its lifted axle's wheels still
        // "on" the earth road they last touched.
        let subs: HashMap<u32, SurfaceKind> = [(1, SurfaceKind::Paved), (2, SurfaceKind::Dirt)].into_iter().collect();
        let wheels = [1, 1, 1, 1, 1, 1, 1, 1, 2, 2];
        assert_eq!(most_wheels_on(wheels.iter(), &subs), Some(SurfaceKind::Paved));
        assert_eq!(most_wheels_on([1, 2].iter(), &subs), Some(SurfaceKind::Dirt), "a tie: the dirtier");
        assert_eq!(most_wheels_on([7].iter(), &subs), None);
    }

    #[test]
    fn empty_wheel_slots_dont_outvote_the_wheels() {
        // Owner's test (2026-12-06): on the earth road the treads went black, the empty slots counted as asphalt.
        let subs: HashMap<u32, SurfaceKind> = [(0, SurfaceKind::Paved), (3, SurfaceKind::Dirt)].into_iter().collect();
        let mut wheels = [NO_WHEEL; crate::reversing::MOST_WHEELS];
        wheels[..6].fill(3);
        assert_eq!(most_wheels_on(wheels.iter(), &subs), Some(SurfaceKind::Dirt));
        assert_eq!(State::default().truck_wheels, [NO_WHEEL; crate::reversing::MOST_WHEELS]);
    }

    #[test]
    fn a_full_truck_still_throws_dirt_on_a_washed_patch() {
        // Owner's test (2026-12-06): a patch washed on a truck already full of mud stayed clean for good, the patch
        // only fading back as the truck's total grew, and a full truck's can't.
        let rain = Weather { road_wet: 1.0, raining: 1.0 };
        let mut unit = UnitDirt { mud: 1.0, dust: 1.0, ..UnitDirt::default() };
        let mut thrown = 0.0;
        for _ in 0..120 {
            thrown += unit.step_on(0.5, 12.0, rain, SurfaceKind::Dirt, &Rates::uniform(REALISTIC), None);
        }
        assert!(thrown > 0.05, "a minute on a wet earth road throws {thrown}");
        // Parked, nothing is thrown.
        assert_eq!(unit.step_on(0.5, 0.0, rain, SurfaceKind::Dirt, &Rates::uniform(REALISTIC), None), 0.0);
    }

    #[test]
    fn rain_on_a_dusty_truck_leaves_mud_streaks_of_its_colour() {
        // Owner's test (2026-12-02 22:40): 100 % of red-earth dust, parked in the rain, came out at 27 %, called
        // "dusty" and looking clean. The dust wets into mud of its own colour and that stays.
        let rain = Weather { road_wet: 1.0, raining: 1.0 };
        let red = [0.62, 0.32, 0.17];
        let start = UnitDirt { dust: 1.0, mud: 0.14, grime: 0.28, dust_rgb: red, ..UnitDirt::default() };
        let mut unit = start;
        for _ in 0..2000 {
            unit.step(0.5, 0.0, rain, SurfaceKind::Paved, REALISTIC);
        }
        assert!(unit.dust < 0.01, "the loose dust is gone: {}", unit.dust);
        assert!(unit.mud >= RAIN_DUST_TO_MUD, "it left mud behind: {}", unit.mud);
        assert!(unit.total() > 0.38, "still visibly dirty: {}", unit.total());
        assert!(unit.mud_rgb[0] - unit.mud_rgb[2] > 0.25, "red-earth mud, not grey: {:?}", unit.mud_rgb);
    }

    #[test]
    fn driving_an_earth_road_in_the_rain_gets_muddier_not_cleaner() {
        // Owner's test (2026-12-02): on the earth road in the rain the truck kept getting cleaner.
        let rain = Weather { road_wet: 1.0, raining: 1.0 };
        for mult in [0.12, REALISTIC, 0.65, 3.0] {
            for surface in [SurfaceKind::Dirt, SurfaceKind::Gravel, SurfaceKind::Mud] {
                let start = UnitDirt { dust: 0.3, mud: 0.3, grime: 0.15, ..UnitDirt::default() };
                let mut unit = start;
                for _ in 0..240 {
                    unit.step(0.5, 11.0, rain, surface, mult);
                }
                assert!(unit.total() > start.total(), "x{mult} {surface:?}: {} -> {}", start.total(), unit.total());
                assert!(unit.mud > start.mud, "x{mult} {surface:?}: mud {} -> {}", start.mud, unit.mud);
            }
        }
    }

    #[test]
    fn the_dirt_takes_the_colour_of_the_ground_it_came_from() {
        // Owner's test (2026-12-02): Brazilian red earth gave grey dust.
        assert!(soil_hue([0.62, 0.30, 0.16]).is_some(), "red earth is soil");
        // What `ground_tint` gives: the soil's colour, hue and brightness.
        let red_earth = [0.62, 0.30, 0.16];
        assert!(soil_hue([0.30, 0.45, 0.20]).is_none(), "grass is not");
        assert!(soil_hue([0.35, 0.35, 0.36]).is_none(), "grey asphalt is not");
        assert!(soil_hue([0.01, 0.01, 0.01]).is_none(), "a black shadow is not");
        assert!(soil_hue([0.45, 0.60, 0.85]).is_none(), "sky is not");

        let (mut plain, mut tinted) = (UnitDirt::default(), UnitDirt::default());
        for _ in 0..120 {
            plain.step_on(0.5, 11.0, DRY, SurfaceKind::Gravel, &Rates::uniform(1.0), None);
            tinted.step_on(0.5, 11.0, DRY, SurfaceKind::Gravel, &Rates::uniform(1.0), Some(red_earth));
        }
        let redness = |c: [f32; 3]| c[0] - c[2];
        assert!(redness(tinted.dust_rgb) > redness(plain.dust_rgb) + 0.15, "{:?} vs {:?}", tinted.dust_rgb, plain.dust_rgb);
        // Its brightness follows the soil's, the dust a little paler (2026-12-06: the hue alone left it dark).
        let soil_l = luminance(red_earth);
        let dust_l = luminance(tinted.dust_rgb);
        assert!(dust_l > soil_l * 0.9 && dust_l < soil_l * 1.4, "{dust_l} for soil {soil_l}");

        let (mut road, mut road_tinted) = (UnitDirt::default(), UnitDirt::default());
        road.step_on(0.5, 11.0, DRY, SurfaceKind::Paved, &Rates::uniform(1.0), None);
        road_tinted.step_on(0.5, 11.0, DRY, SurfaceKind::Paved, &Rates::uniform(1.0), Some(red_earth));
        assert_eq!(road_tinted.dust_rgb, road.dust_rgb, "asphalt isn't tinted by the earth beside it");
    }

    #[test]
    fn mud_dries_after_the_rain_faster_at_speed() {
        let wet = UnitDirt { mud: 0.6, wetness: 1.0, ..UnitDirt::default() };
        let (mut parked, mut driving) = (wet, wet);
        drive(&mut parked, 60, 0.0, DRY, SurfaceKind::Paved);
        drive(&mut driving, 60, 25.0, DRY, SurfaceKind::Paved);
        assert!(parked.wetness < 0.7 && driving.wetness < parked.wetness);
    }

    #[test]
    fn saved_state_keeps_each_trailer_and_reads_the_old_lines() {
        let old = "scania.s_2016|0.5|0.4|0.3|0.2|0.9|0.9|0.9|0.9|0.7|0.1\n";
        let lines = parse_saved(old);
        assert_eq!(lines.len(), 1, "the old trailer half isn't kept: {lines:?}");
        assert_eq!((lines[0].kind, lines[0].key.as_str()), ('T', "scania.s_2016"));
        assert!((lines[0].unit.dust - 0.5).abs() < 1e-6 && (lines[0].unit.tread_clean - 0.7).abs() < 1e-6);

        let trailer = UnitDirt { mud: 0.8, salt: 0.3, mud_rgb: [0.25, 0.22, 0.12], ..UnitDirt::default() };
        let key = trailer_key("scs_box", "AB 123|4", "pl");
        assert_eq!(key, "pl:AB 1234");
        let merged = merge_saved(lines, &[SavedLine { kind: 'R', key: key.clone(), unit: trailer }]);
        let back = parse_saved(&render_saved(&merged));
        assert_eq!(back.len(), 2);
        let got = back.iter().find(|l| l.kind == 'R').unwrap().unit;
        assert!((got.mud - 0.8).abs() < 1e-3 && (got.salt - 0.3).abs() < 1e-3);
        assert!((got.mud_rgb[2] - 0.12).abs() < 1e-3, "the colour is kept");
        assert_eq!(trailer_key("scs_box", "", ""), "scs_box");

        let many: Vec<SavedLine> =
            (0..100).map(|i| SavedLine { kind: 'R', key: format!("t{i}"), unit: UnitDirt::default() }).collect();
        let kept = merge_saved(Vec::new(), &many);
        assert_eq!(kept.len(), SAVED_MOST);
        assert_eq!(kept.last().unwrap().key, "t99", "the newest stay");
    }

    #[test]
    fn stationary_truck_does_not_accumulate_dirt_and_wash_cleans_gradually() {
        let mut unit = UnitDirt { dust: 0.6, mud: 0.8, grime: 0.4, wetness: 0.2, ..UnitDirt::default() };
        let before = unit.total();
        unit.step(1.0, 0.0, DRY, SurfaceKind::Mud, 1.0);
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

    #[test]
    fn the_drops_follow_the_rain_not_the_wet_road() {
        let after = Weather { road_wet: 0.8, raining: 0.0 };
        assert_eq!(drops_rain(after, Some(80)), 0.0, "a wet road after the rain doesn't wet the body");
        let now = Weather { road_wet: 0.3, raining: 0.65 };
        assert!((drops_rain(now, Some(80)) - 0.8).abs() < 1e-6);
        assert!((drops_rain(now, None) - 0.65).abs() < 1e-6);

        let mut s = State { rain_drops_intensity: 2, body_wetness: 1.0, ..State::default() };
        for _ in 0..600 {
            step_rain_drops(&mut s, 0.1, 0.0, drops_rain(after, Some(80)));
        }
        assert!(s.body_wetness <= 0.015, "parked, a minute after the rain the drops are gone: {}", s.body_wetness);
    }

    #[test]
    fn the_drops_dry_in_the_time_the_player_chose() {
        let dry_after = |dry_s: u16, speed: f32, secs: u32| {
            let mut s = State { rain_drops_intensity: 2, body_wetness: 1.0, rain_drops_dry_s: dry_s, ..State::default() };
            for _ in 0..secs * 10 {
                step_rain_drops(&mut s, 0.1, speed, 0.0);
            }
            s.body_wetness
        };
        // Five minutes chosen: still wet after four, dry after five (parked).
        assert!(dry_after(300, 0.0, 240) > 0.15);
        assert!(dry_after(300, 0.0, 301) <= 0.015);
        // On the highway the wind dries them in a third of it.
        assert!(dry_after(300, 25.0, 101) <= 0.015);
        assert!(dry_after(300, 25.0, 80) > 0.1);
        // 0 (never chosen): the old 45 s.
        assert!(dry_after(0, 0.0, 40) > 0.05);
        assert!(dry_after(0, 0.0, 46) <= 0.015);
    }
}
