//! Brake-fade smoke particle simulation, emitter collection, and view-space projection.

use std::sync::{LazyLock, Mutex};
use std::time::Instant;

use super::math::{BodyBox, M3, M4, VehiclePose};

/// Maximum simultaneous smoke puffs drawn in a single instanced draw call.
pub(super) const MAX_PARTICLES: usize = 384;

/// Temperature shift (°C) packed in `HostBlock::brake_hud` bits 9..10 for Light / Realistic / Hard brake fade.
pub fn level_shift(flags: u32) -> f32 {
    match (flags >> 9) & 3 {
        1 => 100.0, // Light: +100 °C later
        2 => -50.0, // Hard: -50 °C sooner
        _ => 0.0,   // Realistic
    }
}

/// Maps disc temperature (°C) to smoke intensity `0.0..=1.0`, matching `brake_hud::disc_colour` and `brake_fade`:
/// - `< 290 °C` (blue / green / yellow): `0.0` (no smoke)
/// - `290..360 °C` (orange): light airy pale-grey smoke `0.08..0.40`
/// - `360..425+ °C` (red / no brakes at 400 °C): fuller -> dark charcoal smoke `0.40..1.0`
pub fn smoke_intensity(celsius: f32) -> f32 {
    if !celsius.is_finite() || celsius < 290.0 {
        return 0.0;
    }
    if celsius < 360.0 {
        let t = (celsius - 290.0) / 70.0;
        0.08 + 0.32 * t
    } else {
        let t = ((celsius - 360.0) / 65.0).clamp(0.0, 1.0);
        0.40 + 0.60 * t
    }
}

/// Transforms a vehicle-local point `(x right, y up, z back)` into world space (`Pose::to_world`).

// ---------------------------------------------------------------------------------------------------------------
// Wheel-concentrated vehicle-local particle simulation with subtle, natural wind drift.

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct UnitId(pub(super) u8);

#[derive(Clone, Copy)]
pub(super) struct Emitter {
    pub(super) unit: UnitId,
    pub(super) local: [f32; 3],
    pub(super) side: f32,
}

#[derive(Clone, Copy)]
pub(super) struct Particle {
    pub(super) unit: UnitId,
    pub(super) local_pos: [f32; 3],
    local_vel: [f32; 3],
    age: f32,
    life: f32,
    r_start: f32,
    r_end: f32,
    angle: f32,
    spin: f32,
    opacity: f32,
    darkness: f32,
    seed: f32,
}

pub(super) struct Sim {
    pub(super) particles: Vec<Particle>,
    truck_accum: f32,
    trailer_accum: f32,
    wheel_cursor_truck: usize,
    wheel_cursor_trailer: usize,
    rng: u32,
    pub(super) last_tick: Option<Instant>,
}

impl Default for Sim {
    fn default() -> Self {
        Self {
            particles: Vec::with_capacity(MAX_PARTICLES),
            truck_accum: 0.0,
            trailer_accum: 0.0,
            wheel_cursor_truck: 0,
            wheel_cursor_trailer: 0,
            rng: 0x9e37_79b9,
            last_tick: None,
        }
    }
}

impl Sim {
    fn rand01(&mut self) -> f32 {
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng = x;
        (x as f32) * (1.0 / (u32::MAX as f32))
    }

    fn rand_range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.rand01()
    }

    pub(super) fn clear(&mut self) {
        self.particles.clear();
        self.truck_accum = 0.0;
        self.trailer_accum = 0.0;
        self.last_tick = None;
    }

    pub(super) fn step(
        &mut self,
        dt: f32,
        truck_intensity: f32,
        trailer_intensity: f32,
        truck_wheels: &[Emitter],
        trailer_wheels: &[Emitter],
        speed: f32,
    ) {
        let lat_drag = (-2.2 * dt).exp();
        let wind_back = (speed * 0.085).clamp(-1.4, 2.2);
        let mut i = 0;
        while i < self.particles.len() {
            let p = &mut self.particles[i];
            p.age += dt;
            if p.age >= p.life {
                self.particles.swap_remove(i);
                continue;
            }
            p.local_pos[0] += p.local_vel[0] * dt;
            p.local_pos[1] += p.local_vel[1] * dt;
            p.local_pos[2] += p.local_vel[2] * dt;
            p.local_vel[0] *= lat_drag;
            p.local_vel[2] += (wind_back - p.local_vel[2]) * (2.2 * dt).min(1.0);
            let target_rise = (0.34 + 0.34 * p.darkness) / (1.0 + speed.abs() * 0.035);
            p.local_vel[1] += (target_rise - p.local_vel[1]) * (2.2 * dt).min(1.0);
            p.angle += p.spin * dt;
            i += 1;
        }

        if truck_intensity > 0.0 && !truck_wheels.is_empty() {
            let per_wheel = 2.6 + 9.5 * truck_intensity * truck_intensity.sqrt();
            let rate = (per_wheel * truck_wheels.len() as f32).min(100.0);
            self.truck_accum = (self.truck_accum + rate * dt).min(12.0);
            while self.truck_accum >= 1.0 {
                self.truck_accum -= 1.0;
                let idx = self.wheel_cursor_truck % truck_wheels.len();
                self.wheel_cursor_truck = self.wheel_cursor_truck.wrapping_add(1);
                self.spawn(truck_wheels[idx], truck_intensity, wind_back);
            }
        } else {
            self.truck_accum = 0.0;
        }

        if trailer_intensity > 0.0 && !trailer_wheels.is_empty() {
            let per_wheel = 2.6 + 9.5 * trailer_intensity * trailer_intensity.sqrt();
            let rate = (per_wheel * trailer_wheels.len() as f32).min(150.0);
            self.trailer_accum = (self.trailer_accum + rate * dt).min(14.0);
            while self.trailer_accum >= 1.0 {
                self.trailer_accum -= 1.0;
                let idx = self.wheel_cursor_trailer % trailer_wheels.len();
                self.wheel_cursor_trailer = self.wheel_cursor_trailer.wrapping_add(1);
                self.spawn(trailer_wheels[idx], trailer_intensity, wind_back);
            }
        } else {
            self.trailer_accum = 0.0;
        }
    }

    fn spawn(&mut self, emitter: Emitter, intensity: f32, wind_back: f32) {
        let theta = self.rand_range(0.0, std::f32::consts::TAU);
        let ring = self.rand_range(0.06, 0.28);
        let local_pos = [
            emitter.local[0] + emitter.side * self.rand_range(-0.04, 0.08),
            emitter.local[1] + theta.sin() * ring + self.rand_range(0.0, 0.10),
            emitter.local[2] + theta.cos() * ring,
        ];
        // Subtle outward curl clears the outer rim/wheel-arch lip so hardware depth testing keeps the puff crisp.
        let out_push = self.rand_range(0.22, 0.46) * (0.7 + 0.4 * intensity);
        let local_vel = [
            emitter.side * out_push + self.rand_range(-0.08, 0.08),
            self.rand_range(0.16, 0.42) * (0.75 + 0.45 * intensity),
            wind_back * self.rand_range(0.65, 1.25) + self.rand_range(-0.18, 0.24),
        ];
        let life = self.rand_range(0.95, 1.65) * (0.85 + 0.30 * intensity);
        let r_start = self.rand_range(0.20, 0.32) * (0.88 + 0.22 * intensity);
        let r_end = self.rand_range(0.55, 0.92) * (0.85 + 0.35 * intensity);
        let opacity = (0.14 + 0.32 * intensity) * self.rand_range(0.82, 1.18);
        let p = Particle {
            unit: emitter.unit,
            local_pos,
            local_vel,
            age: 0.0,
            life: life.max(0.55),
            r_start,
            r_end,
            angle: self.rand_range(0.0, std::f32::consts::TAU),
            spin: self.rand_range(-0.75, 0.75),
            opacity: opacity.min(0.48),
            darkness: intensity,
            seed: self.rand_range(0.0, 100.0),
        };
        if self.particles.len() < MAX_PARTICLES {
            self.particles.push(p);
        } else if let Some((oldest, _)) =
            self.particles.iter().enumerate().max_by(|(_, a), (_, b)| a.age.total_cmp(&b.age))
        {
            self.particles[oldest] = p;
        }
    }
}

pub(super) static SIM: LazyLock<Mutex<Sim>> = LazyLock::new(|| Mutex::new(Sim::default()));


/// When `use_obb_fallback` is true (e.g. ETS2 resolution scaling != 100% where hardware DSV cannot be bound),
/// applies analytical OBB fading against the vehicle bodies.
pub(super) fn project_particles(
    particles: &[Particle],
    poses: &[Option<VehiclePose>; 5],
    unit_mvs: &[Option<M4>; 5],
    boxes: &[BodyBox],
    cam: [f64; 3],
    rot: &M3,
    use_obb_fallback: bool,
) -> Vec<([f32; 4], [f32; 4])> {
    particles
        .iter()
        .filter_map(|p| {
            let u = p.unit.0 as usize;
            let pose = poses.get(u).and_then(|o| *o)?;
            let mut vis = 1.0f32;
            if use_obb_fallback {
                let world = pose.local_to_world(p.local_pos);
                for b in boxes {
                    vis = vis.min(b.visibility(cam, world));
                    if vis <= 0.01 {
                        return None;
                    }
                }
            }
            let (vx, vy, vz) = if let Some(mv) = unit_mvs.get(u).and_then(|m| *m) {
                let [lx, ly, lz] = p.local_pos;
                (
                    mv[0][0] * lx + mv[0][1] * ly + mv[0][2] * lz + mv[0][3],
                    mv[1][0] * lx + mv[1][1] * ly + mv[1][2] * lz + mv[1][3],
                    mv[2][0] * lx + mv[2][1] * ly + mv[2][2] * lz + mv[2][3],
                )
            } else {
                let world = pose.local_to_world(p.local_pos);
                let dx = (world[0] - cam[0]) as f32;
                let dy = (world[1] - cam[1]) as f32;
                let dz = (world[2] - cam[2]) as f32;
                (
                    rot[0][0] * dx + rot[0][1] * dy + rot[0][2] * dz,
                    rot[1][0] * dx + rot[1][1] * dy + rot[1][2] * dz,
                    rot[2][0] * dx + rot[2][1] * dy + rot[2][2] * dz,
                )
            };
            if vz > -0.35 || vz < -160.0 {
                return None;
            }
            let age01 = (p.age / p.life).clamp(0.0, 1.0);
            let radius = p.r_start + (p.r_end - p.r_start) * age01.sqrt();
            Some(([vx, vy, vz, radius], [age01, p.angle + p.seed, p.opacity * vis, p.darkness]))
        })
        .collect()
}


/// Builds live vehicle poses, fallback OBBs, and wheel emitters for truck & all coupled trailers.
pub(super) fn collect_vehicles(
    truck: &crate::telemetry::Truck,
    trailer: &crate::telemetry::Trailer,
    extras: &[crate::telemetry::ExtraTrailer; crate::telemetry::EXTRA_TRAILERS_COUNT],
    truck_intensity: f32,
    trailer_intensity: f32,
) -> ([Option<VehiclePose>; 5], Vec<BodyBox>, Vec<Emitter>, Vec<Emitter>, usize) {
    let vehicles = crate::reversing::VEHICLES.lock().unwrap_or_else(|e| e.into_inner());
    let mut poses: [Option<VehiclePose>; 5] = [None; 5];
    let mut boxes = Vec::with_capacity(5);
    let mut truck_out = Vec::new();
    let mut trailer_out = Vec::new();
    let mut trailer_units = 0usize;

    // Unit 0: tractor.
    if truck.position != [0.0; 3] {
        let pose = VehiclePose::new(truck.position, truck.heading, truck.pitch, truck.roll);
        poses[0] = Some(pose);
        let n = vehicles.truck_wheels.min(crate::reversing::MOST_WHEELS);
        let max_x = vehicles.truck_wheel_at.iter().take(n).map(|w| w[0].abs()).fold(0.85f32, f32::max);
        let min_z = vehicles.truck.front_axle_z.min(-1.5) - 1.0;
        let max_z = vehicles.truck.rear_z.max(3.0);
        let g = vehicles.truck.ground_y;
        boxes.push(BodyBox {
            pose,
            min: [-(max_x - 0.16).max(0.50), g + 0.35, min_z],
            max: [(max_x - 0.16).max(0.50), g + 3.5, max_z],
        });
        if truck_intensity > 0.0 {
            for at in vehicles.truck_wheel_at.iter().take(n) {
                let side = if at[0] >= 0.0 { 1.0 } else { -1.0 };
                let local = [at[0] + side * 0.16, at[1] + 0.05, at[2]];
                truck_out.push(Emitter { unit: UnitId(0), local, side });
            }
        }
    }

    // Unit 1: first trailer (`trailer.0`).
    if trailer.connected && trailer.placed && trailer.position != [0.0; 3] {
        let pose = VehiclePose::new(trailer.position, trailer.heading, trailer.pitch, trailer.roll);
        poses[1] = Some(pose);
        let n = vehicles.trailer_wheels.min(crate::reversing::MOST_WHEELS);
        let max_x = vehicles.trailer_wheel_at.iter().take(n).map(|w| w[0].abs()).fold(0.85f32, f32::max);
        let min_wz = vehicles.trailer_wheel_at.iter().take(n).map(|w| w[2]).fold(f32::INFINITY, f32::min);
        let max_wz = vehicles.trailer_wheel_at.iter().take(n).map(|w| w[2]).fold(f32::NEG_INFINITY, f32::max);
        let min_z = vehicles.trailer.hook_z.min(min_wz - 2.0).min(-2.4) - 1.0;
        let max_z = vehicles.trailer.rear_z.max(max_wz + 2.6).max(3.0) + 0.8;
        let g = vehicles.trailer.ground_y;
        boxes.push(BodyBox {
            pose,
            min: [-(max_x - 0.14).max(0.50), g + 0.35, min_z],
            max: [(max_x - 0.14).max(0.50), g + 3.6, max_z],
        });
        if trailer_intensity > 0.0 && n > 0 {
            trailer_units += 1;
            for at in vehicles.trailer_wheel_at.iter().take(n) {
                let side = if at[0] >= 0.0 { 1.0 } else { -1.0 };
                let local = [at[0] + side * 0.18, at[1] + 0.05, at[2]];
                trailer_out.push(Emitter { unit: UnitId(1), local, side });
            }
        }
    }
    drop(vehicles);

    // Units 2..=4: additional trailers (`trailer.1`..`trailer.3`, e.g. bitrem / rodotrem).
    for (idx, extra) in extras.iter().enumerate() {
        if extra.connected && extra.placed && extra.position != [0.0; 3] && extra.wheel_count > 0 {
            let unit = UnitId((idx + 2) as u8);
            let pose = VehiclePose::new(extra.position, extra.heading, extra.pitch, extra.roll);
            poses[unit.0 as usize] = Some(pose);
            let n = extra.wheel_count.min(crate::reversing::MOST_WHEELS);
            let max_x = extra.wheel_at.iter().take(n).map(|w| w[0].abs()).fold(0.85f32, f32::max);
            let min_wz = extra.wheel_at.iter().take(n).map(|w| w[2]).fold(f32::INFINITY, f32::min);
            let max_wz = extra.wheel_at.iter().take(n).map(|w| w[2]).fold(f32::NEG_INFINITY, f32::max);
            let avg_y = extra.wheel_at.iter().take(n).map(|w| w[1]).sum::<f32>() / n as f32;
            let g = (avg_y - 0.62).min(0.0);
            // Bitrem/rodotrem extra trailers have axles at the rear while their kingpin (`extra.hook_z`, e.g. -3.76 m)
            // and front headboard (~1.5 m ahead of the kingpin) sit far forward of `min_wz`: use exact SDK `hook_z`!
            let min_z = extra.hook_z.min(min_wz - 2.0).min(-2.8) - 1.2;
            let max_z = (max_wz + 3.0).max(3.0);
            boxes.push(BodyBox {
                pose,
                min: [-(max_x - 0.14).max(0.50), g + 0.35, min_z],
                max: [(max_x - 0.14).max(0.50), g + 3.6, max_z],
            });
            if trailer_intensity > 0.0 {
                trailer_units += 1;
                for at in extra.wheel_at.iter().take(n) {
                    let side = if at[0] >= 0.0 { 1.0 } else { -1.0 };
                    let local = [at[0] + side * 0.18, at[1] + 0.05, at[2]];
                    trailer_out.push(Emitter { unit, local, side });
                }
            }
        }
    }

    (poses, boxes, truck_out, trailer_out, trailer_units)
}

