//! Tyre tracks on earth roads (owner, 2026-12-25: "it leaves the tyre's marks after it passes"; study in
//! `docs/estrada-de-terra/ESTUDO.md`).
//!
//! The ground round the truck is kept as a map of its relief ([`Map`]: [`N`] x [`N`] cells of [`CELL`] metres, glued to
//! the world and rolling over as the truck goes): each wheel on earth, gravel, grass or mud presses its groove into it,
//! deeper each time another passes, deeper in the wet, with the earth pushed up at its sides. At the frame's end one
//! pass finds each pixel's place in the world by the game's depth and shades the grooves over the finished picture. The
//! ground's own shape doesn't change, nor how the truck drives.
//!
//! Only with the dirt on, seen from outside the cab, and only this truck and its trailers.

use std::ffi::c_void;
use std::sync::Mutex;

use windows::Win32::Graphics::Direct3D::D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_R16G16_UNORM, DXGI_SAMPLE_DESC};
use windows::Win32::Graphics::Dxgi::IDXGISwapChain;
use windows::core::{Interface, s};

use crate::brake_smoke::math::VehiclePose;
use crate::dirt::SurfaceKind;
use crate::dirt_render::{M4, MAX_UNITS, WheelLayout, compile_shader, invert_m4};
use crate::log;
use crate::reversing::MOST_WHEELS;

/// Off: the owner set the earth roads aside for later (2026-12-25). Nothing is kept nor drawn.
const ENABLED: bool = false;

/// Cells along each side of the map, and a cell's size (metres).
const N: usize = 2048;
const CELL: f64 = 0.05;
const SPAN: f64 = N as f64 * CELL;
/// The map follows the truck by this many cells at a time (a divisor of `N`).
const STEP: i64 = 32;
/// A cell's relief when nothing passed (below: pressed in, down to 0; above: pushed up).
const FLAT: u16 = 32768;
/// The heights in the map go round every this many metres.
const TALL: f64 = 64.0;
/// The earth pushed up beside a groove: how wide (metres).
const BERM: f64 = 0.12;
/// A wheel is stamped once it has rolled this far; farther than `JUMP` in a frame it was moved, not driven (metres).
const ROLLED: f64 = 0.05;
const JUMP: f64 = 4.0;
/// Tracks farther than this from the truck aren't drawn: the map sleeps (metres).
const ASLEEP: f64 = 50.0;
/// More changed places than this waiting for the graphics card: the whole map goes at once.
const MOST_DIRTY: usize = 512;

/// How deep one wheel after another can press this ground (0..1), dry or wet; none on paved roads.
fn deepest(kind: SurfaceKind, wet: f32) -> f32 {
    let (dry, soaked) = match kind {
        SurfaceKind::Paved => return 0.0,
        SurfaceKind::Grass => (0.30, 0.60),
        SurfaceKind::Gravel => (0.42, 0.75),
        SurfaceKind::Dirt => (0.55, 0.95),
        SurfaceKind::Snow | SurfaceKind::Mud => (0.80, 1.0),
    };
    dry + (soaked - dry) * wet.clamp(0.0, 1.0)
}

/// Cells changed: `[x0, z0, x1, z1)` in the texture.
type Rect = [usize; 4];

struct Map {
    /// Each cell's relief and height (`TALL`).
    cells: Vec<[u16; 2]>,
    /// The middle cell, in the world.
    centre: Option<[i64; 2]>,
    dirty: Vec<Rect>,
    all_dirty: bool,
    /// Where a wheel last left a mark.
    last_mark: Option<[f64; 2]>,
    /// Where each wheel was last stamped, and how far it has rolled.
    wheels: [[Option<[f64; 3]>; MOST_WHEELS]; MAX_UNITS],
    rolled: [[f64; MOST_WHEELS]; MAX_UNITS],
}

/// One wheel's way since last stamped.
struct Roll {
    from: [f64; 3],
    to: [f64; 3],
    half_width: f64,
    /// Twin tyres: the gap between them.
    twin: bool,
    deepest: f32,
    rolled: f64,
}

impl Map {
    const fn new() -> Self {
        Self {
            cells: Vec::new(),
            centre: None,
            dirty: Vec::new(),
            all_dirty: true,
            last_mark: None,
            wheels: [[None; MOST_WHEELS]; MAX_UNITS],
            rolled: [[0.0; MOST_WHEELS]; MAX_UNITS],
        }
    }

    fn clear(&mut self) {
        self.cells.clear();
        self.cells.resize(N * N, [FLAT, 0]);
        self.dirty.clear();
        self.all_dirty = true;
    }

    fn changed(&mut self, rect: Rect) {
        if self.all_dirty {
            return;
        }
        if self.dirty.len() >= MOST_DIRTY {
            self.dirty.clear();
            self.all_dirty = true;
        } else {
            self.dirty.push(rect);
        }
    }

    /// Moves the map to round `at`, the cells it comes over emptied.
    fn follow(&mut self, at: [f64; 2]) {
        let want = at.map(|v| ((v / CELL).floor() as i64).div_euclid(STEP) * STEP);
        let half = N as i64 / 2;
        let Some(old) = self.centre else {
            self.clear();
            self.centre = Some(want);
            return;
        };
        if old == want {
            return;
        }
        self.centre = Some(want);
        if (0..2).any(|k| (want[k] - old[k]).abs() >= N as i64) {
            self.clear();
            return;
        }
        for axis in 0..2 {
            // The strips that came in on this side.
            let (from, to) = if want[axis] > old[axis] {
                (old[axis] + half, want[axis] + half)
            } else {
                (want[axis] - half, old[axis] - half)
            };
            let mut strip = from;
            while strip < to {
                let at = strip.rem_euclid(N as i64) as usize;
                let wide = STEP as usize;
                if axis == 0 {
                    for row in self.cells.chunks_exact_mut(N) {
                        row[at..at + wide].fill([FLAT, 0]);
                    }
                    self.changed([at, 0, at + wide, N]);
                } else {
                    self.cells[at * N..(at + wide) * N].fill([FLAT, 0]);
                    self.changed([0, at, N, at + wide]);
                }
                strip += STEP;
            }
        }
    }

    /// Presses a wheel's way into the map.
    fn press(&mut self, roll: &Roll) {
        let Some(centre) = self.centre else { return };
        let (dx, dz) = (roll.to[0] - roll.from[0], roll.to[2] - roll.from[2]);
        let long = dx.hypot(dz);
        if long < 1e-6 {
            return;
        }
        let (dx, dz) = (dx / long, dz / long);
        let reach = roll.half_width + BERM;
        let cell = |v: f64| (v / CELL).floor() as i64;
        let half = N as i64 / 2;
        let lo = [0, 2].map(|k| cell(roll.from[k].min(roll.to[k]) - reach));
        let hi = [0, 2].map(|k| cell(roll.from[k].max(roll.to[k]) + reach) + 1);
        if (0..2).any(|k| lo[k] < centre[k] - half || hi[k] > centre[k] + half) {
            return;
        }
        let deepest = f64::from(roll.deepest);
        for cz in lo[1]..hi[1] {
            let row = cz.rem_euclid(N as i64) as usize * N;
            for cx in lo[0]..hi[0] {
                let (px, pz) = ((cx as f64 + 0.5) * CELL - roll.from[0], (cz as f64 + 0.5) * CELL - roll.from[2]);
                let along = px * dx + pz * dz;
                // Each cell once in a wheel's way: the next piece of it begins where this one ends.
                if !(0.0..long).contains(&along) {
                    continue;
                }
                let across = (px * dz - pz * dx).abs();
                if across >= reach {
                    continue;
                }
                let at = &mut self.cells[row + cx.rem_euclid(N as i64) as usize];
                let relief = (f64::from(at[0]) - f64::from(FLAT)) / f64::from(FLAT);
                let new = if across < roll.half_width && !(roll.twin && across < 0.03) {
                    // The tread's blocks, slanted to its middle.
                    let block = ((roll.rolled + along + across * 0.6) / 0.16).fract() < 0.6;
                    let to = -deepest * if block { 1.0 } else { 0.72 };
                    if relief <= to { relief } else { relief + (to - relief) * 0.55 }
                } else if relief < -0.02 {
                    // Another wheel's groove stays.
                    relief
                } else {
                    let out = (across - roll.half_width).max(0.0) / BERM;
                    relief.max(deepest * 0.45 * (1.0 - out))
                };
                let height = f64::from(roll.from[1] + (roll.to[1] - roll.from[1]) * along / long);
                *at = [
                    ((new + 1.0) * f64::from(FLAT)).clamp(0.0, 65535.0) as u16,
                    (height.rem_euclid(TALL) / TALL * 65535.0) as u16,
                ];
            }
        }
        // Its place in the texture, in as many pieces as the map's edge cuts it.
        let cut = |lo: i64, hi: i64| -> [(usize, usize); 2] {
            let (a, long) = (lo.rem_euclid(N as i64) as usize, (hi - lo) as usize);
            if a + long <= N { [(a, a + long), (0, 0)] } else { [(a, N), (0, a + long - N)] }
        };
        for (x0, x1) in cut(lo[0], hi[0]) {
            for (z0, z1) in cut(lo[1], hi[1]) {
                if x1 > x0 && z1 > z0 {
                    self.changed([x0, z0, x1, z1]);
                }
            }
        }
        self.last_mark = Some([roll.to[0], roll.to[2]]);
    }

    /// Whether a mark lies near `at`.
    fn near(&self, at: [f64; 3]) -> bool {
        self.last_mark.is_some_and(|mark| (mark[0] - at[0]).hypot(mark[1] - at[2]) < ASLEEP)
    }
}

static MAP: Mutex<Map> = Mutex::new(Map::new());

/// The wheels' ways since the last frame, pressed into the map; whether there are tracks near the truck to draw.
/// Once a frame, on the game's render thread, the game not paused.
pub(crate) fn frame() -> bool {
    if !ENABLED {
        return false;
    }
    let truck = crate::telemetry::truck();
    if truck.position == [0.0; 3] || crate::truckersmp::loaded() {
        return false;
    }
    let mut map = MAP.lock().unwrap_or_else(|e| e.into_inner());
    let Some((surfaces, wet)) = crate::dirt::wheel_surfaces() else {
        // The dirt off: no tracks, and the wheels start anew when it's on again.
        if map.centre.is_some() {
            *map = Map::new();
        }
        return false;
    };
    let trailer = crate::telemetry::trailer();
    let extras = crate::telemetry::extra_trailers();
    let mut poses = [None; MAX_UNITS];
    poses[0] = Some(VehiclePose::new(truck.position, truck.heading, truck.pitch, truck.roll));
    if trailer.connected && trailer.placed {
        poses[1] = Some(VehiclePose::new(trailer.position, trailer.heading, trailer.pitch, trailer.roll));
    }
    for (pose, extra) in poses[2..].iter_mut().zip(&extras) {
        if extra.connected && extra.placed {
            *pose = Some(VehiclePose::new(extra.position, extra.heading, extra.pitch, extra.roll));
        }
    }
    let layouts = WheelLayout::of_units();
    // (Copied out: the lock isn't held while the map is written.)
    let (at, lift, count, front) = {
        let v = crate::reversing::VEHICLES.lock().unwrap_or_else(|e| e.into_inner());
        let mut at = [[[0.0f32; 3]; MOST_WHEELS]; MAX_UNITS];
        let mut lift = [[0.0f32; MOST_WHEELS]; MAX_UNITS];
        let mut count = [0usize; MAX_UNITS];
        (at[0], lift[0], count[0]) = (v.truck_wheel_at, v.truck_wheel_lift, v.truck_wheels.min(MOST_WHEELS));
        (at[1], lift[1], count[1]) = (v.trailer_wheel_at, v.trailer_wheel_lift, v.trailer_wheels.min(MOST_WHEELS));
        for (i, extra) in extras.iter().enumerate().take(MAX_UNITS - 2) {
            (at[i + 2], count[i + 2]) = (extra.wheel_at, extra.wheel_count.min(MOST_WHEELS));
        }
        (at, lift, count, v.front)
    };
    let mut rolls = Vec::new();
    for unit in 0..MAX_UNITS {
        let (Some(pose), Some(layout)) = (&poses[unit], &layouts[unit]) else {
            map.wheels[unit] = [None; MOST_WHEELS];
            continue;
        };
        for wheel in 0..count[unit] {
            let hub = at[unit][wheel];
            let kind = surfaces[unit.min(2)][wheel];
            // A lifted axle touches nothing.
            if hub == [0.0; 3] || lift[unit][wheel] > 0.02 {
                map.wheels[unit][wheel] = None;
                continue;
            }
            let to = pose.local_to_world([hub[0], layout.hub_y - layout.radius, hub[2]]);
            let Some(from) = map.wheels[unit][wheel] else {
                map.wheels[unit][wheel] = Some(to);
                continue;
            };
            let gone = (to[0] - from[0]).hypot(to[2] - from[2]);
            if gone < ROLLED {
                continue;
            }
            map.wheels[unit][wheel] = Some(to);
            let deepest = kind.map_or(0.0, |kind| deepest(kind, wet));
            if gone > JUMP || deepest <= 0.0 {
                continue;
            }
            let twin = !(unit == 0 && front[wheel]);
            let rolled = map.rolled[unit][wheel];
            map.rolled[unit][wheel] = (rolled + gone) % 1000.0;
            rolls.push(Roll { from, to, half_width: if twin { 0.29 } else { 0.16 }, twin, deepest, rolled });
        }
    }
    if rolls.is_empty() && !map.near(truck.position) {
        // Asleep: the map kept until the next mark, then begun again there.
        return false;
    }
    if !map.near(truck.position) {
        map.centre = None;
    }
    map.follow([truck.position[0], truck.position[2]]);
    for roll in &rolls {
        map.press(roll);
    }
    map.near(truck.position)
}

const SHADER: &str = r#"
cbuffer TracksCB : register(b0) {
    row_major float4x4 gInvProj;
    float4 gToWorld0; float4 gToWorld1; float4 gToWorld2; // view -> world axes, w = the camera in the map
    float4 gViewport;  // 1/w, 1/h, zMin, zMax
    float4 gDepthInfo; // scale x, y, last x, y
    float4 gMid;       // xy = the map's middle from the camera, z = span, w = tall
    float4 gLook;      // x = wet, y = daylight, z = cell / span
};
Texture2D<float>  gDepth  : register(t0);
Texture2D<float2> gRelief : register(t1);
SamplerState gWrap : register(s0);

float4 TracksVS(uint id : SV_VertexID) : SV_Position {
    return float4(id == 2 ? 3.0 : -1.0, id == 1 ? 3.0 : -1.0, 0.0, 1.0);
}

float relief(float2 uv) { return gRelief.SampleLevel(gWrap, uv, 0).x * 2.0 - 1.0; }

// Blended as 2 * picture * this: 0.5 leaves the picture as it is.
float4 TracksPS(float4 pos : SV_Position) : SV_Target {
    int2 px = clamp(int2(pos.xy * gDepthInfo.xy), int2(0, 0), int2(gDepthInfo.zw));
    float raw = gDepth.Load(int3(px, 0));
    if (raw <= gViewport.z + 1e-6) discard;
    float2 uv = pos.xy * gViewport.xy;
    float ndcZ = (raw - gViewport.z) / max(abs(gViewport.w - gViewport.z), 1e-4);
    float4 viewH = mul(gInvProj, float4(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, ndcZ, 1.0));
    if (abs(viewH.w) < 1e-7) discard;
    float3 view = viewH.xyz / viewH.w;
    float3 rel = float3(dot(gToWorld0.xyz, view), dot(gToWorld1.xyz, view), dot(gToWorld2.xyz, view));
    float2 off = abs(rel.xz - gMid.xy);
    float edge = max(off.x, off.y) / (gMid.z * 0.5);
    if (edge > 0.97) discard;
    float2 at = (float2(gToWorld0.w, gToWorld2.w) + rel.xz) / gMid.z;
    float here = relief(at);
    float h = gRelief.Load(int3(int2(floor(frac(at) / gLook.z)), 0)).y * gMid.w;
    float up = (frac((gToWorld1.w + rel.y - h) / gMid.w + 0.5) - 0.5) * gMid.w;
    float2 slope = float2(relief(at + float2(gLook.z, 0)) - relief(at - float2(gLook.z, 0)),
                          relief(at + float2(0, gLook.z)) - relief(at - float2(0, gLook.z)));
    float some = abs(here) + abs(slope.x) + abs(slope.y);
    if (some < 0.01) discard;
    float strength = (1.0 - smoothstep(0.80, 0.97, edge)) * (1.0 - smoothstep(0.14, 0.32, abs(up)));
    float groove = saturate(-here);
    float ridge = saturate(here);
    float wet = gLook.x;
    float shade = 1.0 - groove * lerp(0.34, 0.58, wet) + ridge * lerp(0.16, 0.05, wet);
    shade += dot(slope, float2(0.55, 0.40)) * lerp(0.12, 0.34, gLook.y);
    float3 tint = lerp(float3(1, 1, 1), float3(1.0, 0.95, 0.88), groove * wet);
    float3 f = lerp(float3(1, 1, 1), clamp(shade, 0.30, 1.35) * tint, strength);
    return float4(f * 0.5, 1.0);
}
"#;

#[repr(C)]
#[derive(Clone, Copy)]
struct Constants {
    inv_proj: M4,
    to_world: [[f32; 4]; 3],
    viewport: [f32; 4],
    depth_info: [f32; 4],
    mid: [f32; 4],
    look: [f32; 4],
}

struct Renderer {
    device: ID3D11Device,
    vs: ID3D11VertexShader,
    ps: ID3D11PixelShader,
    constants: ID3D11Buffer,
    relief: ID3D11Texture2D,
    relief_view: ID3D11ShaderResourceView,
    wrap: ID3D11SamplerState,
    blend: ID3D11BlendState,
    no_depth: ID3D11DepthStencilState,
    raster: ID3D11RasterizerState,
}

// SAFETY: used only on the game's render thread, under `RENDERER`'s lock.
unsafe impl Send for Renderer {}

static RENDERER: Mutex<Option<Result<Renderer, ID3D11Device>>> = Mutex::new(None);

/// What the pass needs of the frame.
pub(crate) struct Scene<'a> {
    pub proj: M4,
    /// World -> view, and where the camera is.
    pub rot: [[f32; 3]; 3],
    pub cam: [f64; 3],
    pub depth: &'a ID3D11ShaderResourceView,
    pub depth_size: (u32, u32),
    pub z: (f32, f32),
    pub daylight: f32,
}

impl Renderer {
    fn new(device: &ID3D11Device) -> Result<Self, String> {
        let said = |e: windows::core::Error| e.to_string();
        let vs = compile_shader(SHADER, s!("TracksVS"), s!("vs_4_0"))?;
        let ps = compile_shader(SHADER, s!("TracksPS"), s!("ps_4_0"))?;
        // SAFETY: a live device; each blob's bytes are its own; every out-pointer is a local.
        unsafe {
            let bytes = |b: &windows::Win32::Graphics::Direct3D::ID3DBlob| {
                std::slice::from_raw_parts(b.GetBufferPointer() as *const u8, b.GetBufferSize())
            };
            let (mut v, mut p, mut cb) = (None, None, None);
            device.CreateVertexShader(bytes(&vs), None, Some(&mut v)).map_err(said)?;
            device.CreatePixelShader(bytes(&ps), None, Some(&mut p)).map_err(said)?;
            let desc = D3D11_BUFFER_DESC {
                ByteWidth: size_of::<Constants>() as u32,
                Usage: D3D11_USAGE_DYNAMIC,
                BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32,
                CPUAccessFlags: D3D11_CPU_ACCESS_WRITE.0 as u32,
                ..Default::default()
            };
            device.CreateBuffer(&desc, None, Some(&mut cb)).map_err(said)?;
            let (mut relief, mut relief_view) = (None, None);
            let desc = D3D11_TEXTURE2D_DESC {
                Width: N as u32,
                Height: N as u32,
                MipLevels: 1,
                ArraySize: 1,
                Format: DXGI_FORMAT_R16G16_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                Usage: D3D11_USAGE_DEFAULT,
                BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
                ..Default::default()
            };
            device.CreateTexture2D(&desc, None, Some(&mut relief)).map_err(said)?;
            let relief = relief.ok_or("no texture")?;
            device.CreateShaderResourceView(&relief, None, Some(&mut relief_view)).map_err(said)?;
            let (mut wrap, mut blend, mut no_depth, mut raster) = (None, None, None, None);
            let desc = D3D11_SAMPLER_DESC {
                Filter: D3D11_FILTER_MIN_MAG_MIP_LINEAR,
                AddressU: D3D11_TEXTURE_ADDRESS_WRAP,
                AddressV: D3D11_TEXTURE_ADDRESS_WRAP,
                AddressW: D3D11_TEXTURE_ADDRESS_WRAP,
                MaxLOD: f32::MAX,
                ..Default::default()
            };
            device.CreateSamplerState(&desc, Some(&mut wrap)).map_err(said)?;
            let mut desc = D3D11_BLEND_DESC::default();
            desc.RenderTarget[0] = D3D11_RENDER_TARGET_BLEND_DESC {
                BlendEnable: true.into(),
                SrcBlend: D3D11_BLEND_DEST_COLOR,
                DestBlend: D3D11_BLEND_SRC_COLOR,
                BlendOp: D3D11_BLEND_OP_ADD,
                SrcBlendAlpha: D3D11_BLEND_ZERO,
                DestBlendAlpha: D3D11_BLEND_ONE,
                BlendOpAlpha: D3D11_BLEND_OP_ADD,
                RenderTargetWriteMask: D3D11_COLOR_WRITE_ENABLE_ALL.0 as u8,
            };
            device.CreateBlendState(&desc, Some(&mut blend)).map_err(said)?;
            device.CreateDepthStencilState(&D3D11_DEPTH_STENCIL_DESC::default(), Some(&mut no_depth)).map_err(said)?;
            let desc = D3D11_RASTERIZER_DESC { FillMode: D3D11_FILL_SOLID, CullMode: D3D11_CULL_NONE, ..Default::default() };
            device.CreateRasterizerState(&desc, Some(&mut raster)).map_err(said)?;
            let none = "nothing made";
            Ok(Self {
                device: device.clone(),
                vs: v.ok_or(none)?,
                ps: p.ok_or(none)?,
                constants: cb.ok_or(none)?,
                relief,
                relief_view: relief_view.ok_or(none)?,
                wrap: wrap.ok_or(none)?,
                blend: blend.ok_or(none)?,
                no_depth: no_depth.ok_or(none)?,
                raster: raster.ok_or(none)?,
            })
        }
    }

    /// Gives the graphics card what changed in the map.
    ///
    /// # Safety
    /// The game's live immediate context, on its render thread.
    unsafe fn upload(&self, context: &ID3D11DeviceContext, map: &mut Map) {
        let pitch = (N * size_of::<[u16; 2]>()) as u32;
        // SAFETY: each box lies in the texture and its source in `cells`, `pitch` apart.
        unsafe {
            if map.all_dirty {
                context.UpdateSubresource(&self.relief, 0, None, map.cells.as_ptr().cast::<c_void>(), pitch, 0);
            } else {
                for &[x0, z0, x1, z1] in &map.dirty {
                    let place = D3D11_BOX {
                        left: x0 as u32,
                        top: z0 as u32,
                        front: 0,
                        right: x1 as u32,
                        bottom: z1 as u32,
                        back: 1,
                    };
                    let from = map.cells.as_ptr().add(z0 * N + x0).cast::<c_void>();
                    context.UpdateSubresource(&self.relief, 0, Some(&place), from, pitch, 0);
                }
            }
        }
        map.all_dirty = false;
        map.dirty.clear();
    }

    /// # Safety
    /// As [`Self::upload`]; `target` is a view of a picture `width` x `height`.
    unsafe fn draw(
        &self,
        context: &ID3D11DeviceContext,
        target: &ID3D11RenderTargetView,
        (width, height): (u32, u32),
        scene: &Scene<'_>,
        map: &mut Map,
        wet: f32,
    ) {
        let (Some(inv_proj), Some(centre)) = (invert_m4(&scene.proj), map.centre) else { return };
        if map.cells.len() != N * N {
            return;
        }
        let axis = |k: usize, w: f64| [scene.rot[0][k], scene.rot[1][k], scene.rot[2][k], w as f32];
        let mid = |k: usize, c: i64| (c as f64 * CELL - scene.cam[k]) as f32;
        let constants = Constants {
            inv_proj,
            to_world: [
                axis(0, scene.cam[0].rem_euclid(SPAN)),
                axis(1, scene.cam[1].rem_euclid(TALL)),
                axis(2, scene.cam[2].rem_euclid(SPAN)),
            ],
            viewport: [1.0 / width as f32, 1.0 / height as f32, scene.z.0, scene.z.1],
            depth_info: [
                scene.depth_size.0 as f32 / width as f32,
                scene.depth_size.1 as f32 / height as f32,
                scene.depth_size.0.saturating_sub(1) as f32,
                scene.depth_size.1.saturating_sub(1) as f32,
            ],
            mid: [mid(0, centre[0]), mid(2, centre[1]), SPAN as f32, TALL as f32],
            look: [wet, scene.daylight, 1.0 / N as f32, 0.0],
        };
        // SAFETY: the caller's contract; the game's state is put back by the guard.
        unsafe {
            self.upload(context, map);
            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            if context.Map(&self.constants, 0, D3D11_MAP_WRITE_DISCARD, 0, Some(&mut mapped)).is_err() {
                return;
            }
            std::ptr::copy_nonoverlapping(&constants, mapped.pData.cast::<Constants>(), 1);
            context.Unmap(&self.constants, 0);
            let _state = crate::d3d::D3dStateGuard::save(context);
            let viewport = D3D11_VIEWPORT { Width: width as f32, Height: height as f32, MaxDepth: 1.0, ..Default::default() };
            context.RSSetViewports(Some(&[viewport]));
            context.OMSetRenderTargets(Some(&[Some(target.clone())]), None);
            context.OMSetBlendState(&self.blend, None, 0xFFFF_FFFF);
            context.OMSetDepthStencilState(&self.no_depth, 0);
            context.RSSetState(&self.raster);
            context.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            context.IASetInputLayout(None);
            context.VSSetShader(&self.vs, None);
            context.PSSetShader(&self.ps, None);
            context.PSSetShaderResources(0, Some(&[Some(scene.depth.clone()), Some(self.relief_view.clone())]));
            context.PSSetSamplers(0, Some(&[Some(self.wrap.clone())]));
            context.PSSetConstantBuffers(0, Some(&[Some(self.constants.clone())]));
            context.Draw(3, 0);
            context.PSSetShaderResources(0, Some(&[None, None]));
            context.OMSetRenderTargets(Some(&[None]), None);
        }
    }
}

/// Draws the tracks over the finished picture.
///
/// # Safety
/// The game's live swap chain, on its render thread inside Present.
pub(crate) unsafe fn render(swapchain: &IDXGISwapChain, scene: &Scene<'_>) {
    // SAFETY: the caller's contract.
    unsafe {
        let Ok(device) = swapchain.GetDevice::<ID3D11Device>() else { return };
        let mut renderer = RENDERER.lock().unwrap_or_else(|e| e.into_inner());
        let mut map = MAP.lock().unwrap_or_else(|e| e.into_inner());
        let same = match renderer.as_ref() {
            Some(Ok(made)) => made.device == device,
            Some(Err(failed)) => *failed == device,
            None => false,
        };
        if !same {
            map.all_dirty = true;
            *renderer = Some(Renderer::new(&device).map_err(|error| {
                log!("tyre tracks: not drawn ({error})");
                device.clone()
            }));
            if matches!(*renderer, Some(Ok(_))) {
                log!("tyre tracks: ready");
            }
        }
        let Some(Ok(made)) = renderer.as_ref() else { return };
        let Ok(context) = device.GetImmediateContext() else { return };
        let Ok(picture) = swapchain.GetBuffer::<ID3D11Texture2D>(0) else { return };
        let mut desc = D3D11_TEXTURE2D_DESC::default();
        picture.GetDesc(&mut desc);
        let mut target = None;
        if desc.Width == 0
            || desc.Height == 0
            || device.CreateRenderTargetView(&picture, None, Some(&mut target)).is_err()
        {
            return;
        }
        let Some(target) = target else { return };
        let wet = crate::dirt::weather().road_wet.clamp(0.0, 1.0);
        crate::dirt_render::while_drawing(|| {
            made.draw(&context, &target, (desc.Width, desc.Height), scene, &mut map, wet);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn roll(from: [f64; 3], to: [f64; 3]) -> Roll {
        Roll { from, to, half_width: 0.16, twin: false, deepest: 0.9, rolled: 0.0 }
    }

    fn relief(map: &Map, x: f64, z: f64) -> f64 {
        let cell = |v: f64| ((v / CELL).floor() as i64).rem_euclid(N as i64) as usize;
        f64::from(map.cells[cell(z) * N + cell(x)][0]) / f64::from(FLAT) - 1.0
    }

    #[test]
    fn a_wheel_leaves_its_groove_and_another_deepens_it() {
        let mut map = Map::new();
        map.follow([-30_000.0, 51_000.0]);
        let way = roll([-30_000.0, 80.0, 51_000.0], [-30_000.0, 80.0, 51_004.0]);
        map.press(&way);
        let once = relief(&map, -30_000.0, 51_002.0);
        assert!(once < -0.2, "{once}");
        assert!(relief(&map, -29_999.79, 51_002.0) > 0.05, "earth pushed up beside it");
        assert_eq!(relief(&map, -29_999.0, 51_002.0), 0.0, "nothing a metre away");
        map.press(&way);
        assert!(relief(&map, -30_000.0, 51_002.0) < once - 0.05, "deeper the second time");
        for _ in 0..40 {
            map.press(&way);
        }
        assert!(relief(&map, -30_000.0, 51_002.0) >= -0.901, "never deeper than the ground lets");
    }

    #[test]
    fn a_way_in_pieces_is_pressed_as_one() {
        let (mut whole, mut pieces) = (Map::new(), Map::new());
        whole.follow([0.0, 0.0]);
        pieces.follow([0.0, 0.0]);
        whole.press(&roll([1.0, 0.0, 0.0], [1.0, 0.0, 2.0]));
        let mut at = 0.0;
        while at < 1.99 {
            pieces.press(&Roll { rolled: at, ..roll([1.0, 0.0, at], [1.0, 0.0, at + 0.1]) });
            at += 0.1;
        }
        for k in 1..38 {
            let z = f64::from(k) * 0.05 + 0.02;
            let (a, b) = (relief(&whole, 1.0, z), relief(&pieces, 1.0, z));
            assert!((a - b).abs() < 0.2, "at {z}: {a} and {b}");
        }
    }

    #[test]
    fn the_map_follows_and_forgets_what_it_left() {
        let mut map = Map::new();
        map.follow([0.0, 0.0]);
        map.press(&roll([0.0, 0.0, 0.0], [0.0, 0.0, 1.0]));
        map.follow([40.0, 0.0]);
        assert!(relief(&map, 0.0, 0.5) < -0.1, "still in it");
        map.follow([70.0, 0.0]);
        assert_eq!(relief(&map, 0.0 + SPAN, 0.5), 0.0, "the same cell is new ground now");
        map.follow([-30.0, 0.0]);
        assert_eq!(relief(&map, 0.0, 0.5), 0.0);
        map.follow([9000.0, 0.0]);
        assert!(map.all_dirty);
    }

    #[test]
    fn only_loose_ground_takes_marks_deeper_wet() {
        assert_eq!(deepest(SurfaceKind::Paved, 1.0), 0.0);
        for kind in [SurfaceKind::Grass, SurfaceKind::Gravel, SurfaceKind::Dirt, SurfaceKind::Mud] {
            assert!(deepest(kind, 0.0) > 0.0 && deepest(kind, 1.0) > deepest(kind, 0.0));
        }
    }

    const PROJ: M4 = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 0.0, 0.25], [0.0, 0.0, -1.0, 0.0]];

    /// Seen from 5 m straight above flat ground: the picture over the grooves changes, nowhere else, and not where what
    /// is seen stands over the ground. Returns how long the pass took on `kind`'s device, in milliseconds.
    unsafe fn seen_from_above(kind: windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE, size: (u32, u32), over: f64) -> (Vec<u8>, f64) {
        use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_FORMAT_R32_FLOAT};
        // SAFETY: a device of the test's own.
        unsafe {
            let (mut device, mut context) = (None, None);
            D3D11CreateDevice(
                None, kind, windows::Win32::Foundation::HMODULE::default(), D3D11_CREATE_DEVICE_FLAG(0), None,
                D3D11_SDK_VERSION, Some(&mut device), None, Some(&mut context),
            )
            .expect("a device");
            let (device, context) = (device.unwrap(), context.unwrap());
            let (w, h) = size;
            let texture = |format, bind: i32, usage, cpu: i32, data: Option<&[u8]>| {
                let desc = D3D11_TEXTURE2D_DESC {
                    Width: w, Height: h, MipLevels: 1, ArraySize: 1, Format: format,
                    SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                    Usage: usage, BindFlags: bind as u32, CPUAccessFlags: cpu as u32, ..Default::default()
                };
                let data = data.map(|d| D3D11_SUBRESOURCE_DATA { pSysMem: d.as_ptr().cast(), SysMemPitch: w * 4, SysMemSlicePitch: 0 });
                let mut made = None;
                device.CreateTexture2D(&desc, data.as_ref().map(|d| d as *const _), Some(&mut made)).unwrap();
                made.unwrap()
            };
            // Depth 0.25 / 5 m everywhere (z 0..1).
            let depth: Vec<u8> = (0..w * h).flat_map(|_| 0.05f32.to_le_bytes()).collect();
            let depth = texture(DXGI_FORMAT_R32_FLOAT, D3D11_BIND_SHADER_RESOURCE.0, D3D11_USAGE_DEFAULT, 0, Some(&depth));
            let mut depth_view = None;
            device.CreateShaderResourceView(&depth, None, Some(&mut depth_view)).unwrap();
            let picture = texture(DXGI_FORMAT_B8G8R8A8_UNORM, D3D11_BIND_RENDER_TARGET.0, D3D11_USAGE_DEFAULT, 0, None);
            let mut target = None;
            device.CreateRenderTargetView(&picture, None, Some(&mut target)).unwrap();
            let target = target.unwrap();
            context.ClearRenderTargetView(&target, &[0.5, 0.5, 0.5, 1.0]);

            let cam = [-30_010.0, 85.0, 51_020.0];
            let mut map = Map::new();
            map.follow([cam[0], cam[2]]);
            // Along the world's z, 1 m to the camera's right.
            map.press(&roll([cam[0] + 1.0, 80.0 + over, cam[2] - 6.0], [cam[0] + 1.0, 80.0 + over, cam[2] + 6.0]));
            let scene = Scene {
                proj: PROJ,
                // Looking down (view -z = world -y), the picture's up = world -z.
                rot: [[1.0, 0.0, 0.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0]],
                cam,
                depth: depth_view.as_ref().unwrap(),
                depth_size: size,
                z: (0.0, 1.0),
                daylight: 1.0,
            };
            let made = Renderer::new(&device).unwrap();
            made.draw(&context, &target, size, &scene, &mut map, 0.0);
            // Timed over many, the card's own clock (after the first, which uploads the map).
            let query = |kind| {
                let mut q = None;
                device.CreateQuery(&D3D11_QUERY_DESC { Query: kind, MiscFlags: 0 }, Some(&mut q)).unwrap();
                q.unwrap()
            };
            let (whole, start, end) =
                (query(D3D11_QUERY_TIMESTAMP_DISJOINT), query(D3D11_QUERY_TIMESTAMP), query(D3D11_QUERY_TIMESTAMP));
            let scratch = texture(DXGI_FORMAT_B8G8R8A8_UNORM, D3D11_BIND_RENDER_TARGET.0, D3D11_USAGE_DEFAULT, 0, None);
            let mut other = None;
            device.CreateRenderTargetView(&scratch, None, Some(&mut other)).unwrap();
            let other = other.unwrap();
            let times = if size.0 > 100 { 50 } else { 1 };
            context.Begin(&whole);
            context.End(&start);
            for _ in 0..times {
                made.draw(&context, &other, size, &scene, &mut map, 0.0);
            }
            context.End(&end);
            context.End(&whole);
            let read = |q: &ID3D11Query, out: *mut c_void, long: usize| {
                let until = std::time::Instant::now() + std::time::Duration::from_secs(10);
                let q: ID3D11Asynchronous = q.cast().unwrap();
                while std::time::Instant::now() < until {
                    if context.GetData(&q, Some(out), long as u32, 0).is_ok() && *(out as *const u64) != 0 {
                        break;
                    }
                    std::thread::yield_now();
                }
            };
            let mut clock = D3D11_QUERY_DATA_TIMESTAMP_DISJOINT::default();
            let (mut a, mut b) = (0u64, 0u64);
            read(&whole, (&raw mut clock).cast(), size_of_val(&clock));
            read(&start, (&raw mut a).cast(), 8);
            read(&end, (&raw mut b).cast(), 8);
            let ms = b.saturating_sub(a) as f64 / clock.Frequency.max(1) as f64 * 1e3 / f64::from(times);

            let copy = texture(DXGI_FORMAT_B8G8R8A8_UNORM, 0, D3D11_USAGE_STAGING, D3D11_CPU_ACCESS_READ.0, None);
            context.CopyResource(&copy, &picture);
            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            context.Map(&copy, 0, D3D11_MAP_READ, 0, Some(&mut mapped)).unwrap();
            let row = (0..w as usize)
                .map(|x| *(mapped.pData as *const u8).add(h as usize / 2 * mapped.RowPitch as usize + x * 4))
                .collect();
            context.Unmap(&copy, 0);
            (row, ms)
        }
    }

    #[test]
    fn the_grooves_are_seen_where_they_are() {
        use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_WARP;
        // 64 pixels over 10 m: 1 m to the right is pixel 38.
        // SAFETY: the test's own device.
        let (row, _) = unsafe { seen_from_above(D3D_DRIVER_TYPE_WARP, (64, 64), 0.0) };
        assert!(row[37..=39].iter().any(|&p| p < 115), "the groove darkens the ground: {row:?}");
        assert!(row[..34].iter().chain(&row[43..]).all(|&p| (126..=129).contains(&p)), "nothing else: {row:?}");
        // The same map with what's seen 1 m under the marks (a road under a bridge): nothing drawn.
        // SAFETY: as above.
        let (row, _) = unsafe { seen_from_above(D3D_DRIVER_TYPE_WARP, (64, 64), 1.0) };
        assert!(row.iter().all(|&p| (126..=129).contains(&p)), "{row:?}");
    }

    /// The pass's cost on this computer's graphics card: `cargo test ... tyre_tracks_cost -- --ignored --nocapture`.
    #[test]
    #[ignore = "measures the graphics card"]
    fn tyre_tracks_cost() {
        use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_HARDWARE;
        // SAFETY: the test's own device.
        let (_, ms) = unsafe { seen_from_above(D3D_DRIVER_TYPE_HARDWARE, (1920, 1080), 0.0) };
        println!("tyre tracks: {ms:.3} ms a frame at 1920x1080");
    }

    /// A picture of a truck's tracks on flat earth, dry on the left and wet on the right, to look at:
    /// `TRACKS_PICTURE=<file.bgra> cargo test ... tyre_tracks_picture -- --ignored` (1280x720, 4 bytes a pixel).
    #[test]
    #[ignore = "makes a picture to look at"]
    fn tyre_tracks_picture() {
        use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_WARP;
        use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_FORMAT_R32_FLOAT};
        let Ok(file) = std::env::var("TRACKS_PICTURE") else { return };
        let (w, h) = (1280u32, 720u32);
        // The camera 2.2 m up, looking along world -z and 18 degrees down.
        let (sin, cos) = 18f32.to_radians().sin_cos();
        let rot = [[1.0, 0.0, 0.0], [0.0, cos, -sin], [0.0, sin, cos]];
        let proj: M4 = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.7778, 0.0, 0.0], [0.0, 0.0, 0.0, 0.25], [0.0, 0.0, -1.0, 0.0]];
        let cam = [0.0, 2.2, 0.0];
        let (mut depth, mut earth) = (Vec::new(), Vec::new());
        for y in 0..h {
            for x in 0..w {
                let ray = [
                    (x as f32 + 0.5) / w as f32 * 2.0 - 1.0,
                    (1.0 - (y as f32 + 0.5) / h as f32 * 2.0) / 1.7778,
                    -1.0f32,
                ];
                let down = rot[0][1] * ray[0] + rot[1][1] * ray[1] + rot[2][1] * ray[2];
                let far = if down < -1e-3 { 2.2 / -down } else { 0.0 };
                depth.extend((if far > 0.0 { 0.25 / far } else { 0.0 }).to_le_bytes());
                let grain = ((x * 7919 + y * 104_729) % 97) as f32 / 97.0 * 14.0;
                let c = if far > 0.0 { [62.0, 92.0, 138.0] } else { [235.0, 205.0, 170.0] };
                earth.extend(c.map(|v: f32| (v + grain) as u8));
                earth.push(255);
            }
        }
        // SAFETY: a device of the test's own.
        unsafe {
            let (mut device, mut context) = (None, None);
            D3D11CreateDevice(
                None, D3D_DRIVER_TYPE_WARP, windows::Win32::Foundation::HMODULE::default(), D3D11_CREATE_DEVICE_FLAG(0),
                None, D3D11_SDK_VERSION, Some(&mut device), None, Some(&mut context),
            )
            .unwrap();
            let (device, context) = (device.unwrap(), context.unwrap());
            let texture = |format, bind: i32, usage, cpu: i32, data: Option<&[u8]>| {
                let desc = D3D11_TEXTURE2D_DESC {
                    Width: w, Height: h, MipLevels: 1, ArraySize: 1, Format: format,
                    SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                    Usage: usage, BindFlags: bind as u32, CPUAccessFlags: cpu as u32, ..Default::default()
                };
                let data = data.map(|d| D3D11_SUBRESOURCE_DATA { pSysMem: d.as_ptr().cast(), SysMemPitch: w * 4, SysMemSlicePitch: 0 });
                let mut made = None;
                device.CreateTexture2D(&desc, data.as_ref().map(|d| d as *const _), Some(&mut made)).unwrap();
                made.unwrap()
            };
            let depth = texture(DXGI_FORMAT_R32_FLOAT, D3D11_BIND_SHADER_RESOURCE.0, D3D11_USAGE_DEFAULT, 0, Some(&depth));
            let mut depth_view = None;
            device.CreateShaderResourceView(&depth, None, Some(&mut depth_view)).unwrap();
            let picture = texture(DXGI_FORMAT_B8G8R8A8_UNORM, D3D11_BIND_RENDER_TARGET.0, D3D11_USAGE_DEFAULT, 0, Some(&earth));
            let mut target = None;
            device.CreateRenderTargetView(&picture, None, Some(&mut target)).unwrap();
            let made = Renderer::new(&device).unwrap();
            // Two trucks' ways, gently turning: steered wheels, then two twin axles.
            for (middle, wet) in [(-2.6, 0.0f32), (2.6, 1.0)] {
                let mut map = Map::new();
                map.follow([0.0, 0.0]);
                for (axle, twin) in [(0.0, false), (0.04, true), (0.02, true)] {
                    for side in [-1.0, 1.0] {
                        let place = |k: i32| {
                            let z = -f64::from(k) * 0.3;
                            [middle + side * (if twin { 0.93 } else { 1.02 }) + axle + 0.004 * z * z, 0.0, z]
                        };
                        for k in 0..130 {
                            map.press(&Roll {
                                from: place(k), to: place(k + 1), half_width: if twin { 0.29 } else { 0.16 }, twin,
                                deepest: deepest(SurfaceKind::Dirt, wet), rolled: f64::from(k) * 0.3,
                            });
                        }
                    }
                }
                let scene = Scene {
                    proj, rot, cam, depth: depth_view.as_ref().unwrap(), depth_size: (w, h), z: (0.0, 1.0), daylight: 1.0,
                };
                made.draw(&context, target.as_ref().unwrap(), (w, h), &scene, &mut map, wet);
            }
            let copy = texture(DXGI_FORMAT_B8G8R8A8_UNORM, 0, D3D11_USAGE_STAGING, D3D11_CPU_ACCESS_READ.0, None);
            context.CopyResource(&copy, &picture);
            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            context.Map(&copy, 0, D3D11_MAP_READ, 0, Some(&mut mapped)).unwrap();
            let mut out = Vec::new();
            for y in 0..h as usize {
                let row = (mapped.pData as *const u8).add(y * mapped.RowPitch as usize);
                out.extend_from_slice(std::slice::from_raw_parts(row, w as usize * 4));
            }
            context.Unmap(&copy, 0);
            std::fs::write(file, out).unwrap();
        }
    }
}
