//! Where the fuel pump stands, seen in the game's own picture (owner 2026-12-26: "it comes out at the wrong place, it
//! has to come out from inside the pump"): the game's physics knows only the island's edge, and not always answers, so
//! the frame's depth is read back now and then while the player is on foot at a pump, and an upright flat face as wide
//! and as tall as a pump's is looked for among what it shows. Also the ground's height from the pump to the truck (the
//! island's step), for the hose to lie on.
//!
//! The render thread copies the depth and reads it a few frames later (`on_depth`), only what's beside the truck; the
//! game thread takes it (`take`) and looks (`pumps`, `rise`). Places here are in the truck's own space, in metres: to
//! its right, up from the ground it stands on, behind.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::*;

use crate::dirt_render::{M4, invert_m4};
use crate::log;

type V3 = [f32; 3];
type M3 = [[f32; 3]; 3];

/// The truck standing at the pump: its place and heading (turns), and the ground's height under it.
#[derive(Clone, Copy)]
pub struct Area {
    pub truck: [f64; 3],
    pub heading: f32,
    pub ground: f64,
}

/// What a look saw beside the truck, and from where (to its right, behind).
#[derive(Default)]
pub struct Cloud {
    pub points: Vec<V3>,
    pub eye: [f32; 2],
}

static AREA: Mutex<Option<(Instant, Area)>> = Mutex::new(None);
static SEEN: Mutex<Option<Cloud>> = Mutex::new(None);
/// Exact 3D world point under the screen center while aiming the fuel nozzle (from 1x1 depth sample).
static AIM_HIT: Mutex<Option<(Instant, [f64; 3])>> = Mutex::new(None);
const AIM_HIT_FRESH: Duration = Duration::from_millis(350);
const AIM_SAMPLE_EVERY: Duration = Duration::from_millis(35);
/// Asked for each frame; a look taken no sooner than this after the last.
const FRESH: Duration = Duration::from_millis(400);
const EVERY: Duration = Duration::from_millis(350);
/// Kept: beside the truck, from this far out to this far, this far ahead and behind, from the ground to over a pump.
const OUT: std::ops::Range<f32> = 1.55..7.0;
const ALONG: f32 = 9.0;
const HIGH: std::ops::Range<f32> = -0.2..2.6;
/// The picture's points looked at, across.
const ACROSS: u32 = 360;

/// Looks for the pump by this truck, this frame.
pub fn look(area: Area) {
    *AREA.lock().unwrap_or_else(|e| e.into_inner()) = Some((Instant::now(), area));
}

fn area() -> Option<Area> {
    let area = *AREA.lock().unwrap_or_else(|e| e.into_inner());
    area.filter(|(when, _)| when.elapsed() < FRESH).map(|(_, area)| area)
}

/// Whether the frame's depth and camera are wanted.
pub fn wanted() -> bool {
    area().is_some() || crate::hose_draw::is_aiming()
}

/// Latest 3D world point under the crosshair center while aiming the fuel nozzle, if fresh.
pub fn aim_hit() -> Option<[f64; 3]> {
    let hit = *AIM_HIT.lock().unwrap_or_else(|e| e.into_inner());
    hit.filter(|(when, _)| when.elapsed() < AIM_HIT_FRESH).map(|(_, at)| at)
}

/// What the last look saw, taken.
pub fn take() -> Option<Cloud> {
    SEEN.lock().unwrap_or_else(|e| e.into_inner()).take()
}

/// The frame's camera (world -> view, its place) and lens, and the range of its depth.
#[derive(Clone, Copy)]
pub struct Sight {
    pub rot: M3,
    pub cam: [f64; 3],
    pub proj: M4,
    pub z: (f32, f32),
}

struct Reader {
    device: ID3D11Device,
    copy: ID3D11Texture2D,
    size: (u32, u32),
    format: DXGI_FORMAT,
    /// Copied, not read yet: how it was seen, and frames since.
    waiting: Option<(Sight, Area, u32)>,
    last: Instant,
}
// SAFETY: used only on the game's render thread, the lock only keeping it there.
unsafe impl Send for Reader {}
static READER: Mutex<Option<Reader>> = Mutex::new(None);

/// Lightweight 1x1 staging texture reader for the crosshair center pixel while aiming the fuel nozzle.
struct AimReader {
    device: ID3D11Device,
    pixel: ID3D11Texture2D,
    format: DXGI_FORMAT,
    waiting: Option<(Sight, u32)>,
    last: Instant,
}
// SAFETY: used only on the game's render thread, under `AIM_READER`.
unsafe impl Send for AimReader {}
static AIM_READER: Mutex<Option<AimReader>> = Mutex::new(None);

/// Unprojects a raw depth value at the exact screen center (`uv = 0.5, 0.5`) into 3D world coordinates.
fn unproject_center(raw: f32, sight: &Sight) -> Option<[f64; 3]> {
    let (z_min, z_max) = sight.z;
    if !(raw > z_min + 1e-6 && raw <= z_max) {
        return None;
    }
    let inv = invert_m4(&sight.proj)?;
    let ndc_z = (raw - z_min) / (z_max - z_min).max(1e-4);
    let vx = inv[0][2] * ndc_z + inv[0][3];
    let vy = inv[1][2] * ndc_z + inv[1][3];
    let vz = inv[2][2] * ndc_z + inv[2][3];
    let vw = inv[3][2] * ndc_z + inv[3][3];
    if vw.abs() < 1e-7 {
        return None;
    }
    let v = [vx / vw, vy / vw, vz / vw];
    let world: [f64; 3] = std::array::from_fn(|j| {
        sight.cam[j] + (0..3).map(|i| f64::from(sight.rot[i][j] * v[i])).sum::<f64>()
    });
    world.iter().all(|c| c.is_finite()).then_some(world)
}

/// Samples the single depth pixel under the screen center without stalling the GPU.
///
/// # Safety
/// `depth` is a live texture of `device`/`context`, on the game's render thread.
unsafe fn sample_aim_center(
    device: &ID3D11Device,
    context: &ID3D11DeviceContext,
    depth: &ID3D11Texture2D,
    desc: &D3D11_TEXTURE2D_DESC,
    sight: Sight,
) {
    let Some(each) = stride(desc.Format) else { return };
    if desc.SampleDesc.Count != 1 || desc.Width < 2 || desc.Height < 2 {
        return;
    }
    let mut reader = AIM_READER.lock().unwrap_or_else(|e| e.into_inner());
    // SAFETY: caller's contract; `pixel` is our own 1x1 staging texture.
    unsafe {
        if !matches!(&*reader, Some(r) if r.device == *device && r.format == desc.Format) {
            let wanted = D3D11_TEXTURE2D_DESC {
                Width: 1,
                Height: 1,
                MipLevels: 1,
                ArraySize: 1,
                Format: desc.Format,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                Usage: D3D11_USAGE_STAGING,
                BindFlags: 0,
                CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
                MiscFlags: 0,
            };
            let mut pixel = None;
            if device.CreateTexture2D(&wanted, None, Some(&mut pixel)).is_err() {
                return;
            }
            let Some(pixel) = pixel else { return };
            *reader = Some(AimReader {
                device: device.clone(),
                pixel,
                format: desc.Format,
                waiting: None,
                last: Instant::now() - AIM_SAMPLE_EVERY,
            });
        }
        let Some(made) = reader.as_mut() else { return };
        if let Some((saved_sight, frames)) = made.waiting.as_mut() {
            *frames += 1;
            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            if context.Map(&made.pixel, 0, D3D11_MAP_READ, D3D11_MAP_FLAG_DO_NOT_WAIT.0 as u32, Some(&mut mapped)).is_err()
            {
                if *frames > 30 {
                    made.waiting = None;
                }
                return;
            }
            let bytes = std::slice::from_raw_parts(mapped.pData.cast::<u8>().cast_const(), each);
            let raw = depth_of(made.format, bytes);
            context.Unmap(&made.pixel, 0);
            let hit = unproject_center(raw, saved_sight);
            made.waiting = None;
            *AIM_HIT.lock().unwrap_or_else(|e| e.into_inner()) = hit.map(|at| (Instant::now(), at));
        } else if made.last.elapsed() >= AIM_SAMPLE_EVERY {
            made.last = Instant::now();
            let (cx, cy) = (desc.Width / 2, desc.Height / 2);
            let area = D3D11_BOX { left: cx, top: cy, front: 0, right: cx + 1, bottom: cy + 1, back: 1 };
            context.CopySubresourceRegion(&made.pixel, 0, 0, 0, 0, depth, 0, Some(&area));
            made.waiting = Some((sight, 0));
        }
    }
}

/// A depth as it lies in the copy, by its format; and how many bytes each takes.
fn stride(format: DXGI_FORMAT) -> Option<usize> {
    match format {
        DXGI_FORMAT_R32G8X24_TYPELESS => Some(8),
        DXGI_FORMAT_R24G8_TYPELESS | DXGI_FORMAT_R32_TYPELESS => Some(4),
        DXGI_FORMAT_R16_TYPELESS => Some(2),
        _ => None,
    }
}
fn depth_of(format: DXGI_FORMAT, raw: &[u8]) -> f32 {
    match format {
        DXGI_FORMAT_R24G8_TYPELESS => {
            (u32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]]) & 0xFF_FFFF) as f32 / 16_777_215.0
        }
        DXGI_FORMAT_R16_TYPELESS => f32::from(u16::from_le_bytes([raw[0], raw[1]])) / 65535.0,
        _ => f32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]]),
    }
}

/// The frame's depth (a copy of it the plugin holds), with how it was seen: copied for the processor, and read once the
/// card is done with it, never waited for.
///
/// # Safety
/// `depth` is a live texture of `context`'s device, on the game's render thread.
pub unsafe fn on_depth(context: &ID3D11DeviceContext, depth: &ID3D11Texture2D, sight: Sight) {
    let aiming = crate::hose_draw::is_aiming();
    let area = area();
    if !aiming && area.is_none() {
        return;
    }
    // SAFETY: the caller's contract; the copy is the plugin's own.
    unsafe {
        let Ok(device) = context.GetDevice() else { return };
        let mut desc = D3D11_TEXTURE2D_DESC::default();
        depth.GetDesc(&mut desc);
        if aiming {
            sample_aim_center(&device, context, depth, &desc, sight);
        }
        let Some(area) = area else { return };
        let mut reader = READER.lock().unwrap_or_else(|e| e.into_inner());
        let size = (desc.Width, desc.Height);
        if stride(desc.Format).is_none() || desc.SampleDesc.Count != 1 {
            return;
        }
        if !matches!(&*reader, Some(r) if r.device == device && r.size == size && r.format == desc.Format) {
            let wanted = D3D11_TEXTURE2D_DESC {
                MipLevels: 1,
                ArraySize: 1,
                Usage: D3D11_USAGE_STAGING,
                BindFlags: 0,
                CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
                MiscFlags: 0,
                ..desc
            };
            let mut copy = None;
            if let Err(e) = device.CreateTexture2D(&wanted, None, Some(&mut copy)) {
                log!("pump: the picture can't be read ({e})");
                return;
            }
            let Some(copy) = copy else { return };
            *reader = Some(Reader { device, copy, size, format: desc.Format, waiting: None, last: Instant::now() });
        }
        let Some(made) = reader.as_mut() else { return };
        if let Some((sight, area, frames)) = made.waiting.as_mut() {
            *frames += 1;
            if *frames < 3 {
                return;
            }
            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            if context.Map(&made.copy, 0, D3D11_MAP_READ, D3D11_MAP_FLAG_DO_NOT_WAIT.0 as u32, Some(&mut mapped)).is_err()
            {
                // Not done yet; long not done, let go.
                if *frames > 60 {
                    made.waiting = None;
                }
                return;
            }
            let bytes = std::slice::from_raw_parts(
                mapped.pData.cast::<u8>().cast_const(),
                mapped.RowPitch as usize * made.size.1 as usize,
            );
            let seen = cloud(bytes, mapped.RowPitch as usize, made.format, made.size, sight, area);
            context.Unmap(&made.copy, 0);
            made.waiting = None;
            *SEEN.lock().unwrap_or_else(|e| e.into_inner()) = Some(seen);
        } else if made.last.elapsed() >= EVERY {
            made.last = Instant::now();
            context.CopyResource(&made.copy, depth);
            made.waiting = Some((sight, area, 0));
        }
    }
}

/// What the depth shows beside the truck.
fn cloud(bytes: &[u8], row: usize, format: DXGI_FORMAT, (w, h): (u32, u32), sight: &Sight, area: &Area) -> Cloud {
    let (Some(each), Some(inv)) = (stride(format), invert_m4(&sight.proj)) else { return Cloud::default() };
    let turn = f64::from(area.heading) * std::f64::consts::TAU;
    let (s, c) = (turn.sin() as f32, turn.cos() as f32);
    let from: V3 =
        [0, 1, 2].map(|i| (sight.cam[i] - if i == 1 { area.ground } else { area.truck[i] }) as f32);
    let beside = |x: f32, z: f32| [x * c - z * s, x * s + z * c];
    let step = (w / ACROSS).max(1);
    let (z_min, z_max) = sight.z;
    let mut points = Vec::new();
    for y in (step / 2..h).step_by(step as usize) {
        for x in (step / 2..w).step_by(step as usize) {
            let at = y as usize * row + x as usize * each;
            let Some(raw) = bytes.get(at..at + each) else { continue };
            let raw = depth_of(format, raw);
            // The world's part of it: not the sky, nor the interior's.
            if !(raw > z_min + 1e-6 && raw <= z_max) {
                continue;
            }
            let ndc = [
                (x as f32 + 0.5) / w as f32 * 2.0 - 1.0,
                1.0 - (y as f32 + 0.5) / h as f32 * 2.0,
                (raw - z_min) / (z_max - z_min).max(1e-4),
                1.0,
            ];
            let v: [f32; 4] = std::array::from_fn(|i| (0..4).map(|j| inv[i][j] * ndc[j]).sum());
            if v[3].abs() < 1e-7 {
                continue;
            }
            let v: V3 = [v[0] / v[3], v[1] / v[3], v[2] / v[3]];
            let to: V3 = std::array::from_fn(|j| from[j] + (0..3).map(|i| sight.rot[i][j] * v[i]).sum::<f32>());
            let [side, back] = beside(to[0], to[2]);
            if OUT.contains(&side.abs()) && back.abs() < ALONG && HIGH.contains(&to[1]) {
                points.push([side, to[1], back]);
            }
        }
    }
    Cloud { points, eye: beside(from[0], from[2]) }
}

/// A pump's upright face: as wide as this, flat to this (metres); seen up at its panel, over any low box or car's
/// bonnet, and lower down on the same line as well.
const WIDE: std::ops::Range<f32> = 0.48..1.75;
const FLAT: f32 = 0.03;
const PANEL: std::ops::Range<f32> = 1.32..1.7;
const LOWER: std::ops::Range<f32> = 0.55..0.95;
/// Its middle, this far in from the face.
const INSIDE: f32 = 0.24;
const BIN: f32 = 0.06;

/// The pumps seen: each one's middle (to the truck's right, behind). Not the player's own body, at `player`.
pub fn pumps(cloud: &Cloud, player: [f32; 2]) -> Vec<[f32; 2]> {
    let own = |p: &V3| (p[0] - player[0]).hypot(p[2] - player[1]) < 0.55;
    let of = |high: &std::ops::Range<f32>, most: usize| -> Vec<[f32; 2]> {
        let all: Vec<_> =
            cloud.points.iter().filter(|p| high.contains(&p[1]) && !own(p)).map(|p| [p[0], p[2]]).collect();
        let every = all.len().div_ceil(most).max(1);
        all.into_iter().step_by(every).collect()
    };
    let (mut panel, lower) = (of(&PANEL, 1500), of(&LOWER, 3000));
    let mut found: Vec<([f32; 2], usize)> = Vec::new();
    let mut seed = 0x2545_F491u32;
    let mut any = |below: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed as usize % below.max(1)
    };
    for _ in 0..6 {
        if panel.len() < 12 {
            break;
        }
        let mut best: Option<([f32; 2], [f32; 2], f32, usize)> = None;
        for _ in 0..220 {
            let a = panel[any(panel.len())];
            // Another point of the same face, if it's one: near enough.
            let Some(b) = (0..8).map(|_| panel[any(panel.len())]).find(|b| {
                let far = (b[0] - a[0]).hypot(b[1] - a[1]);
                (0.25..1.3).contains(&far)
            }) else {
                continue;
            };
            let long = (b[0] - a[0]).hypot(b[1] - a[1]);
            let way = [(b[0] - a[0]) / long, (b[1] - a[1]) / long];
            let Some((from, to, count)) = run(&panel, a, way, FLAT) else { continue };
            if !WIDE.contains(&(to - from)) || best.is_some_and(|b| b.3 >= count) {
                continue;
            }
            // Down below as well: the same line, half of it at least.
            let bins = ((to - from) / 0.1).ceil() as usize;
            let mut met = vec![false; bins];
            for p in &lower {
                let d = [p[0] - a[0], p[1] - a[1]];
                let t = d[0] * way[0] + d[1] * way[1];
                if (d[0] * way[1] - d[1] * way[0]).abs() < FLAT * 1.7 && (from..to).contains(&t) {
                    met[(((t - from) / 0.1) as usize).min(bins - 1)] = true;
                }
            }
            if met.iter().filter(|m| **m).count() * 2 < bins {
                continue;
            }
            let middle = (from + to) / 2.0;
            best = Some(([a[0] + way[0] * middle, a[1] + way[1] * middle], way, to - from, count));
        }
        let Some((face, way, _, count)) = best else { break };
        // In from the face, away from the eye.
        let mut inward = [-way[1], way[0]];
        if inward[0] * (face[0] - cloud.eye[0]) + inward[1] * (face[1] - cloud.eye[1]) < 0.0 {
            inward = inward.map(|v| -v);
        }
        let middle = [face[0] + inward[0] * INSIDE, face[1] + inward[1] * INSIDE];
        panel.retain(|p| (p[0] - middle[0]).hypot(p[1] - middle[1]) > 0.95);
        found.push((middle, count));
    }
    found.into_iter().map(|(middle, _)| middle).collect()
}

/// Along the line through `a` going `way`: the unbroken stretch about `a` of points within `flat` of it (from, to:
/// metres along it), and how many of them.
fn run(points: &[[f32; 2]], a: [f32; 2], way: [f32; 2], flat: f32) -> Option<(f32, f32, usize)> {
    const HALF: i32 = 32;
    let mut bins = [0u16; 2 * HALF as usize + 1];
    for p in points {
        let d = [p[0] - a[0], p[1] - a[1]];
        if (d[0] * way[1] - d[1] * way[0]).abs() < flat {
            let k = ((d[0] * way[0] + d[1] * way[1]) / BIN).round() as i32;
            if k.abs() <= HALF {
                bins[(k + HALF) as usize] += 1;
            }
        }
    }
    let there = |k: i32| k.abs() <= HALF && bins[(k + HALF) as usize] > 0;
    // One bin empty is let go (what's seen thins out far away).
    let end = |by: i32| {
        let mut k = 0;
        while there(k + by) || there(k + 2 * by) {
            k += by;
        }
        if there(k) { k } else { k - by }
    };
    let (from, to) = (end(-1), end(1));
    let count = (from..=to).map(|k| usize::from(bins[(k + HALF) as usize])).sum();
    Some((from as f32 * BIN, to as f32 * BIN, count))
}

/// How high the ground is every `RISE_STEP` from the pump at `pump` to the truck (over the ground the truck stands
/// on): the island, its step down, the road.
pub const RISE_STEP: f32 = 0.1;
pub fn rise(cloud: &Cloud, pump: [f32; 2], player: [f32; 2]) -> Vec<f32> {
    let side = pump[0].signum();
    let count = ((pump[0].abs() - OUT.start) / RISE_STEP).max(0.0) as usize + 1;
    let mut seen: Vec<Vec<f32>> = vec![Vec::new(); count];
    for p in &cloud.points {
        let k = (pump[0].abs() - p[0] * side) / RISE_STEP;
        if (p[2] - pump[1]).abs() < 1.6
            && (-0.12..0.35).contains(&p[1])
            && (p[0] - player[0]).hypot(p[2] - player[1]) > 0.45
            && k > -4.0
            && (k as usize) < count
        {
            seen[k.max(0.0) as usize].push(p[1]);
        }
    }
    let known: Vec<Option<f32>> = seen
        .iter_mut()
        .map(|at| {
            at.sort_by(f32::total_cmp);
            (at.len() >= 3).then(|| at[at.len() / 2])
        })
        .collect();
    // Not seen: as the nearest place that was.
    (0..count)
        .map(|i| {
            let near = (0..count).filter(|&j| known[j].is_some()).min_by_key(|&j| i.abs_diff(j));
            near.and_then(|j| known[j]).unwrap_or(0.0)
        })
        .collect()
}

/// Whether a pump seen at `pump` stands on an island: a level floor a step up from the road, on the truck's side of it.
/// A lorry or a car stands on the road, its wheels and sides no floor (owner's test, 2026-12-26: getting out on the
/// far side, another lorry's cab was taken for the pump; both real pumps that day were 0.2 m up, both mistakes on the
/// level).
pub fn on_island(cloud: &Cloud, pump: [f32; 2], player: [f32; 2]) -> bool {
    let rise = rise(cloud, pump, player);
    let mut road: Vec<f32> = rise.iter().rev().take((rise.len() / 4).max(1)).copied().collect();
    road.sort_by(f32::total_cmp);
    let road = road[road.len() / 2];
    // What's a little over the road by it: how high, and at which places (0.1 m squares).
    let side = pump[0].signum();
    let up: Vec<(f32, (i32, i32))> = cloud
        .points
        .iter()
        .filter(|p| {
            (-0.6..1.0).contains(&(pump[0].abs() - p[0] * side))
                && (p[2] - pump[1]).abs() < 1.4
                && (p[0] - player[0]).hypot(p[2] - player[1]) > 0.45
                && (0.07..0.34).contains(&(p[1] - road))
        })
        .map(|p| (p[1] - road, ((p[0] * 10.0).floor() as i32, (p[2] * 10.0).floor() as i32)))
        .collect();
    // A floor: most of it at one height, over many places.
    (0..11).any(|k| {
        let low = 0.07 + k as f32 * 0.02;
        let level: Vec<_> = up.iter().filter(|(h, _)| (low..low + 0.06).contains(h)).map(|(_, at)| *at).collect();
        let places: std::collections::HashSet<_> = level.iter().collect();
        level.len() * 2 > up.len() && places.len() >= 10
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A place seen from `eye`: boxes (middle x and z, half sizes, turn, height) on an island 0.15 m high past 2.6 m
    /// out, the road before it. Rays as the picture's points, so what's behind isn't there.
    fn seen(eye: V3, yaw: f32, boxes: &[([f32; 2], [f32; 2], f32, f32)], round: &[([f32; 2], f32, f32)]) -> Cloud {
        let mut points = Vec::new();
        let (sy, cy) = yaw.sin_cos();
        for j in 0..200 {
            for i in 0..360 {
                let (u, v) = ((i as f32 / 180.0 - 1.0) * 0.76, 0.12 - (j as f32 / 100.0 - 1.0) * 0.43 - 0.35);
                let d = [-sy + u * cy, v, -cy - u * sy];
                let mut t = f32::MAX;
                let road = -eye[1] / d[1];
                if d[1] < 0.0 {
                    let island = (0.15 - eye[1]) / d[1];
                    t = if eye[0] + d[0] * island < -2.6 { island } else { road };
                }
                for (m, half, turn, high) in boxes {
                    let (s, c) = turn.sin_cos();
                    let l = |x: f32, z: f32| [x * c - z * s, x * s + z * c];
                    let (o, q) = (l(eye[0] - m[0], eye[2] - m[1]), l(d[0], d[2]));
                    let slab = |o: f32, d: f32, h: f32| {
                        let (a, b) = ((-h - o) / d, (h - o) / d);
                        (a.min(b), a.max(b))
                    };
                    let (a, b, y) = (slab(o[0], q[0], half[0]), slab(o[1], q[1], half[1]), {
                        let (a, b) = (-eye[1] / d[1], (high - eye[1]) / d[1]);
                        (a.min(b), a.max(b))
                    });
                    let (n, f) = (a.0.max(b.0).max(y.0), a.1.min(b.1).min(y.1));
                    if n < f && n > 0.0 {
                        t = t.min(n);
                    }
                }
                for (m, r, high) in round {
                    let o = [eye[0] - m[0], eye[2] - m[1]];
                    let (a, b, c) =
                        (d[0] * d[0] + d[2] * d[2], o[0] * d[0] + o[1] * d[2], o[0] * o[0] + o[1] * o[1] - r * r);
                    let k = b * b - a * c;
                    if k > 0.0 {
                        let n = (-b - k.sqrt()) / a;
                        if n > 0.0 && eye[1] + d[1] * n < *high {
                            t = t.min(n);
                        }
                    }
                }
                if t < 30.0 {
                    // Not quite right, as a depth read is.
                    let t = t * (1.0 + (((i * 7919 + j * 104_729) % 100) as f32 / 100.0 - 0.5) * 0.002);
                    let p: V3 = std::array::from_fn(|k| eye[k] + d[k] * t);
                    if OUT.contains(&p[0].abs()) && p[2].abs() < ALONG && HIGH.contains(&p[1]) {
                        points.push(p);
                    }
                }
            }
        }
        Cloud { points, eye: [eye[0], eye[2]] }
    }

    /// The owner's petrol station (pictures of 2026-12-26): the pump, a low box beside it on the island, an attendant,
    /// the canopy's post, the player.
    #[test]
    fn it_is_the_pump_not_the_low_box_the_attendant_nor_the_post() {
        let pump = [-3.4, 1.0];
        let boxes = [
            (pump, [0.3, 0.45], 0.05, 2.1),
            ([-3.4, -1.2], [0.2, 0.45], 0.05, 1.25),
            ([-3.5, 3.4], [0.17, 0.17], 0.05, 6.0),
        ];
        let round = [([-3.5, 2.3], 0.24, 1.75), ([-2.1, 1.0], 0.25, 1.75)];
        for (eye, yaw) in [
            ([0.4, 2.4, 2.6], 1.15),
            ([-1.2, 2.6, 4.2], 0.55),
            ([-1.0, 2.3, -2.4], 2.35),
            ([-1.8, 1.7, 1.9], 1.1),
        ] {
            let cloud = seen(eye, yaw, &boxes, &round);
            let found = pumps(&cloud, [-2.1, 1.0]);
            assert_eq!(found.len(), 1, "from {eye:?}: {found:?}");
            let off = (found[0][0] - pump[0]).hypot(found[0][1] - pump[1]);
            assert!(off < 0.3, "from {eye:?}: {:?}, {off} m off", found[0]);
        }
    }

    #[test]
    fn with_no_pump_there_is_none() {
        let round = [([-3.5, 2.3], 0.24, 1.75), ([-2.1, 1.0], 0.25, 1.75)];
        let boxes = [([-3.4, -1.2], [0.2, 0.45], 0.0, 1.25), ([-5.0, 0.0], [1.2, 6.0], 0.0, 3.5)];
        assert!(pumps(&seen([0.4, 2.4, 2.6], 1.15, &boxes, &round), [-2.1, 1.0]).is_empty(), "a trailer isn't one");
    }

    /// The owner's picture: the pump on one side of his lorry, another lorry standing on the other.
    #[test]
    fn a_lorry_on_the_other_side_is_not_on_an_island() {
        let pump = [-2.9, 0.1];
        let lorry = [([3.9, -2.3], [0.8, 0.85], 0.0, 2.5), ([4.0, 2.4], [1.2, 3.4], 0.0, 3.6)];
        let mut boxes = vec![(pump, [0.25, 0.42], 0.0, 2.0)];
        boxes.extend(lorry);
        let own = [0.0, -6.0];
        let mut lorries = 0;
        for (eye, yaw) in [([0.6, 2.3, -6.5], 3.7), ([1.7, 2.2, -5.5], 3.8), ([-1.6, 2.2, -3.6], 2.75), ([-1.5, 1.8, 2.0], 0.6)] {
            let cloud = seen(eye, yaw, &boxes, &[]);
            for at in pumps(&cloud, own) {
                let there = on_island(&cloud, at, own);
                lorries += u32::from(at[0] > 0.0);
                assert_eq!(there, at[0] < 0.0, "from {eye:?}: {at:?}");
            }
        }
        assert!(lorries > 0, "the lorry does look like one, or this says nothing");
        assert!(!on_island(&Cloud::default(), [2.0, 0.0], own));
    }

    #[test]
    fn the_islands_step_is_in_the_grounds_height() {
        let pump = [-3.4, 1.0];
        let cloud = seen([0.4, 2.4, 2.6], 1.15, &[(pump, [0.3, 0.45], 0.0, 2.1)], &[]);
        let rise = rise(&cloud, pump, [0.0, 0.0]);
        // On the island by the pump, on the road past its edge (0.8 m from the pump's middle).
        assert!((rise[2] - 0.15).abs() < 0.03 && (rise[6] - 0.15).abs() < 0.03, "{rise:?}");
        assert!(rise[11].abs() < 0.03 && rise.last().unwrap().abs() < 0.03, "{rise:?}");
    }

    #[test]
    fn a_depth_is_read_and_put_in_its_place() {
        // One point ahead of a camera looking along -z, 4 m away, in the picture's middle.
        let near = 0.1f32;
        let mut bytes = vec![0u8; 720 * 400 * 4];
        for y in 0..400 {
            for x in 0..720 {
                let raw: f32 = 0.01 + 0.89 * (near / 4.0);
                bytes[(y * 720 + x) * 4..][..4].copy_from_slice(&raw.to_le_bytes());
            }
        }
        let proj = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.8, 0.0, 0.0], [0.0, 0.0, 0.0, near], [0.0, 0.0, -1.0, 0.0]];
        let sight = Sight {
            rot: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
            cam: [1003.0, 51.5, 2000.0],
            proj,
            z: (0.01, 0.9),
        };
        let area = Area { truck: [1000.0, 50.0, 2000.0], heading: 0.0, ground: 50.0 };
        let seen = cloud(&bytes, 720 * 4, DXGI_FORMAT_R32_TYPELESS, (720, 400), &sight, &area);
        let middle = seen.points.iter().min_by(|a, b| {
            let off = |p: &V3| (p[0] - 3.0).hypot(p[1] - 1.5);
            off(a).total_cmp(&off(b))
        });
        let p = middle.expect("seen");
        assert!((p[0] - 3.0).abs() < 0.03 && (p[1] - 1.5).abs() < 0.03 && (p[2] + 4.0).abs() < 0.02, "{p:?}");
        assert_eq!(depth_of(DXGI_FORMAT_R24G8_TYPELESS, &[0xFF, 0xFF, 0xFF, 0x12]), 1.0);
    }
}
