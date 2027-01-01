//! The fuel hose on the screen, and the crosshair that says where the nozzle goes in the tank (owner 2026-12-26): the
//! hose's points (`pump_hose`) made a tube at the frame's end, over the finished picture, behind whatever the game's
//! depth says is nearer; its shadow on the ground under it.

use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use windows::Win32::Graphics::Direct3D::D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_R32G32B32_FLOAT, DXGI_FORMAT_R32G32B32A32_FLOAT};
use windows::Win32::Graphics::Dxgi::IDXGISwapChain;
use windows::core::{Interface, s};

use crate::dirt_render::{M4, compile_shader, invert_m4};
use crate::log;
use crate::pump_hose::RADIUS;

type M3 = [[f32; 3]; 3];
type V3 = [f32; 3];

/// The hose as a frame of the game's left it: its points from `origin` (a world place, y the ground's), and the
/// walking camera then.
#[derive(Clone)]
pub struct Shape {
    pub origin: [f64; 3],
    pub points: Vec<V3>,
    /// How high each point is over the ground.
    pub over: Vec<f32>,
    pub cam: [f64; 3],
    pub yaw: f32,
    pub pitch: f32,
}

/// The last ones, newest last: the picture shown may be a frame or two behind the game's, so the one drawn is the one
/// whose camera is the picture's.
static SHAPES: Mutex<Vec<(Instant, Shape)>> = Mutex::new(Vec::new());
/// The other players' hoses (`character::remote`), seen on foot: by the picture's camera, or the walking one.
static OTHERS: Mutex<Option<(Instant, Vec<Shape>)>> = Mutex::new(None);
const KEPT: usize = 4;
const FRESH: Duration = Duration::from_millis(400);

/// What else is drawn in the world the same way (`character::habits`: cigarettes, smoke, water), its places from another
/// given with it.
#[derive(Clone, Copy, Debug)]
pub enum Thing {
    /// Round, solid at its middle, soft or not at its rim by how see-through it is.
    Puff { at: V3, half: f32, colour: V3, solid: f32 },
    /// A round flat stain on the ground.
    Flat { at: V3, half: f32, colour: V3, solid: f32 },
    /// A thin stick.
    Rod { from: V3, to: V3, half: f32, colour: V3, solid: f32 },
}

type Things = Vec<([f64; 3], Thing)>;
static THINGS: Mutex<[Option<(Instant, Things)>; 2]> = Mutex::new([None, None]);

/// This frame's things: the player's own (0) or the other players' (1).
pub fn set_things(whose: usize, things: Things) {
    THINGS.lock().unwrap_or_else(|e| e.into_inner())[whose] = (!things.is_empty()).then(|| (Instant::now(), things));
}

fn things() -> Things {
    let kept = THINGS.lock().unwrap_or_else(|e| e.into_inner());
    kept.iter().flatten().filter(|(when, _)| when.elapsed() < FRESH).flat_map(|(_, things)| things.iter().copied()).collect()
}

/// This frame's hose, or none.
pub fn set(shape: Option<Shape>) {
    let mut shapes = SHAPES.lock().unwrap_or_else(|e| e.into_inner());
    match shape {
        Some(shape) => {
            if shapes.len() >= KEPT {
                shapes.remove(0);
            }
            shapes.push((Instant::now(), shape));
        }
        None => shapes.clear(),
    }
}

/// The other players' hoses this frame.
pub fn set_others(shapes: Vec<Shape>) {
    let mut others = OTHERS.lock().unwrap_or_else(|e| e.into_inner());
    *others = (!shapes.is_empty()).then(|| (Instant::now(), shapes));
}

fn others() -> Vec<Shape> {
    let others = OTHERS.lock().unwrap_or_else(|e| e.into_inner());
    others.as_ref().filter(|(when, _)| when.elapsed() < FRESH).map(|(_, shapes)| shapes.clone()).unwrap_or_default()
}

/// Whether there's a hose to draw.
pub fn is_on() -> bool {
    if crate::held_draw::is_on() {
        return true;
    }
    if THINGS.lock().unwrap_or_else(|e| e.into_inner()).iter().flatten().any(|(when, _)| when.elapsed() < FRESH) {
        return true;
    }
    if OTHERS.lock().unwrap_or_else(|e| e.into_inner()).as_ref().is_some_and(|(when, _)| when.elapsed() < FRESH) {
        return true;
    }
    SHAPES.lock().unwrap_or_else(|e| e.into_inner()).last().is_some_and(|(when, _)| when.elapsed() < FRESH)
}

/// The one of the picture whose camera is at `cam` (none known: the newest).
fn shape_for(cam: Option<[f64; 3]>) -> Option<Shape> {
    let shapes = SHAPES.lock().unwrap_or_else(|e| e.into_inner());
    let far = |s: &Shape| cam.map_or(0.0, |c| (0..3).map(|i| (s.cam[i] - c[i]).powi(2)).sum::<f64>());
    let fresh = shapes.iter().rev().filter(|(when, _)| when.elapsed() < FRESH);
    fresh.min_by(|(_, a), (_, b)| far(a).total_cmp(&far(b))).map(|(_, shape)| shape.clone())
}

/// The crosshair: none, on nothing, on the tank.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Aim {
    Off = 0,
    Away = 1,
    OnTank = 2,
}
static AIM: AtomicU32 = AtomicU32::new(0);

pub fn aim(at: Aim) {
    AIM.store(at as u32, Ordering::Release);
}

/// Whether the fuel nozzle crosshair is currently active on screen.
pub fn is_aiming() -> bool {
    AIM.load(Ordering::Relaxed) != Aim::Off as u32
}

/// World -> view, looking along `yaw` and `pitch` (radians, the game's way: yaw 0 looks along -z).
pub fn view_of(yaw: f32, pitch: f32) -> M3 {
    let ((sy, cy), (sp, cp)) = (yaw.sin_cos(), pitch.sin_cos());
    [[cy, 0.0, -sy], [sy * sp, cp, cy * sp], [sy * cp, -sp, cy * cp]]
}

const SHADER: &str = r#"
cbuffer HoseCB : register(b0) {
    row_major float4x4 gProj;
    row_major float4x4 gInvProj;
    float4 gViewport;  // 1/w, 1/h, zMin, zMax
    float4 gDepthInfo; // scale x, y, last x, y
    float4 gAim;       // x, y = the middle (pixels), z = on the tank, w = its scale
};
Texture2D<float> gDepth : register(t0);

struct HoseIn { float3 pos : POSITION; float3 normal : NORMAL; float4 look : TEXCOORD0; };
struct HoseOut { float4 clip : SV_Position; float3 view : TEXCOORD0; float3 normal : TEXCOORD1; float4 look : TEXCOORD2; };

HoseOut HoseVS(HoseIn v) {
    HoseOut o;
    o.clip = mul(gProj, float4(v.pos, 1.0));
    o.view = v.pos;
    o.normal = v.normal;
    o.look = v.look;
    return o;
}

float4 HosePS(HoseOut v) : SV_Target {
    int2 px = clamp(int2(v.clip.xy * gDepthInfo.xy), int2(0, 0), int2(gDepthInfo.zw));
    float raw = gDepth.Load(int3(px, 0));
    if (raw > gViewport.z + 1e-6) {
        float2 uv = v.clip.xy * gViewport.xy;
        float ndcZ = (raw - gViewport.z) / max(abs(gViewport.w - gViewport.z), 1e-4);
        float4 h = mul(gInvProj, float4(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, ndcZ, 1.0));
        // What the game drew there is nearer than the hose (a few centimetres let go: the ground's height is a guess).
        if (abs(h.w) > 1e-7 && v.view.z < h.z / h.w - 0.05) discard;
    }
    float facing = dot(normalize(v.normal), normalize(-v.view));
    float a = v.look.a * smoothstep(0.02, 0.30, facing);
    if (a < 0.01) discard;
    return float4(v.look.rgb, a);
}

float4 AimVS(uint id : SV_VertexID) : SV_Position {
    return float4(id == 2 ? 3.0 : -1.0, id == 1 ? 3.0 : -1.0, 0.0, 1.0);
}

float4 AimPS(float4 pos : SV_Position) : SV_Target {
    float2 p = pos.xy - gAim.xy;
    float unit = gAim.w;
    float d = length(p) / unit;
    float on = gAim.z;
    float ring = smoothstep(1.6, 0.6, abs(d - lerp(15.0, 12.0, on)));
    float dotted = smoothstep(3.0, 1.8, d);
    float2 q = abs(p) / unit;
    float arms = (min(q.x, q.y) < 1.0 && max(q.x, q.y) > 19.0 && max(q.x, q.y) < 25.0) ? 1.0 : 0.0;
    float a = saturate(ring + dotted + arms);
    float edge = saturate(smoothstep(3.2, 1.4, abs(d - lerp(15.0, 12.0, on))) + smoothstep(5.0, 3.0, d)) * 0.45;
    float3 c = lerp(float3(0.96, 0.96, 0.96), float3(0.19, 0.82, 0.35), on);
    float all = max(a * 0.95, edge);
    if (all < 0.01) discard;
    return float4(c * (a * 0.95 / max(all, 1e-3)), all);
}
"#;

#[repr(C)]
#[derive(Clone, Copy)]
struct Constants {
    proj: M4,
    inv_proj: M4,
    viewport: [f32; 4],
    depth_info: [f32; 4],
    aim: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Vertex {
    at: V3,
    normal: V3,
    /// Its colour, and how solid.
    look: [f32; 4],
}

/// Between two of the hose's points, this many rings; each of this many sides.
const BETWEEN: usize = 3;
const SIDES: usize = 10;
/// The most vertices drawn (the longest hose, its shadow besides).
const MOST: usize = 48_000;

pub(crate) struct Renderer {
    device: ID3D11Device,
    vs: ID3D11VertexShader,
    ps: ID3D11PixelShader,
    aim_vs: ID3D11VertexShader,
    aim_ps: ID3D11PixelShader,
    layout: ID3D11InputLayout,
    vertices: ID3D11Buffer,
    constants: ID3D11Buffer,
    blend: ID3D11BlendState,
    no_depth: ID3D11DepthStencilState,
    raster: ID3D11RasterizerState,
}

// SAFETY: used only on the game's render thread, under `RENDERER`'s lock.
unsafe impl Send for Renderer {}

static RENDERER: Mutex<Option<Result<Renderer, ID3D11Device>>> = Mutex::new(None);

/// What drawing the hose needs of the frame: the lens, the camera (none: the hose's own, `Shape`) and the depth.
pub struct Scene<'a> {
    pub proj: M4,
    pub camera: Option<(M3, [f64; 3])>,
    pub depth: &'a ID3D11ShaderResourceView,
    pub depth_size: (u32, u32),
    pub z: (f32, f32),
    pub daylight: f32,
}

fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
pub(crate) fn unit(a: V3) -> V3 {
    let long = dot(a, a).sqrt().max(1e-6);
    a.map(|v| v / long)
}

/// The curve through the hose's points, and how high it is over the ground.
fn curve(points: &[V3], over: &[f32]) -> Vec<(V3, f32)> {
    let mut out = Vec::with_capacity(points.len() * BETWEEN);
    let last = points.len() - 1;
    for i in 0..last {
        let [a, b, c, d] = [points[i.saturating_sub(1)], points[i], points[i + 1], points[(i + 2).min(last)]];
        for k in 0..BETWEEN {
            let t = k as f32 / BETWEEN as f32;
            let at = std::array::from_fn(|j| {
                let (a, b, c, d) = (a[j], b[j], c[j], d[j]);
                0.5 * (2.0 * b
                    + (c - a) * t
                    + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t
                    + (3.0 * b - a - 3.0 * c + d) * t * t * t)
            });
            out.push((at, over[i] + (over[i + 1] - over[i]) * t));
        }
    }
    out.push((points[last], over[last]));
    out
}

/// The hose as triangles seen by the camera (`rot`, world -> view; at `cam`): its shadow, then the tube from its
/// farthest piece to its nearest.
fn mesh(shape: &Shape, rot: &M3, cam: [f64; 3], daylight: f32) -> Vec<Vertex> {
    if shape.points.len() < 3 || shape.points.len() != shape.over.len() {
        return Vec::new();
    }
    let from: V3 = std::array::from_fn(|i| (shape.origin[i] - cam[i]) as f32);
    let turn = |v: V3| -> V3 { std::array::from_fn(|i| dot(rot[i], v)) };
    let seen = |v: V3| turn(std::array::from_fn(|i| v[i] + from[i]));
    let line = curve(&shape.points, &shape.over);
    let ways: Vec<V3> = (0..line.len())
        .map(|i| {
            let (a, b) = (line[i.saturating_sub(1)].0, line[(i + 1).min(line.len() - 1)].0);
            unit(std::array::from_fn(|j| b[j] - a[j]))
        })
        .collect();
    let mut out = Vec::new();
    // The shadow: a soft band on the ground, fainter the higher the hose hangs.
    let mut band = |i: usize| -> [Vertex; 3] {
        let ((at, over), way) = (line[i], ways[i]);
        let aside = unit([way[2], 0.0, -way[0]]);
        let wide = RADIUS * (1.9 + over.max(0.0) * 5.0);
        let dark = 0.62 * (1.0 - over / 0.35).clamp(0.0, 1.0) * (0.35 + 0.65 * daylight);
        [-1.0f32, 0.0, 1.0].map(|k| {
            let place = seen([at[0] + aside[0] * wide * k, at[1] - over + 0.004, at[2] + aside[2] * wide * k]);
            Vertex { at: place, normal: place.map(|v| -v), look: [0.0, 0.0, 0.0, if k == 0.0 { dark } else { 0.0 }] }
        })
    };
    let bands: Vec<_> = (0..line.len()).map(&mut band).collect();
    for pair in bands.windows(2) {
        for k in 0..2 {
            let [a, b, c, d] = [pair[0][k], pair[0][k + 1], pair[1][k + 1], pair[1][k]];
            if a.look[3] + b.look[3] + c.look[3] + d.look[3] > 0.0 {
                out.extend([a, b, c, a, c, d]);
            }
        }
    }
    // The tube: black rubber, a soft shine along its top.
    let sun = unit([0.35, 0.85, 0.4]);
    let mut u = unit(cross(ways[0], if ways[0][1].abs() < 0.9 { [0.0, 1.0, 0.0] } else { [1.0, 0.0, 0.0] }));
    let rings: Vec<[Vertex; SIDES]> = line
        .iter()
        .zip(&ways)
        .map(|(&(at, _), &way)| {
            let along = dot(u, way);
            u = unit(std::array::from_fn(|j| u[j] - way[j] * along));
            let v = cross(way, u);
            std::array::from_fn(|k| {
                let (s, c) = (k as f32 / SIDES as f32 * std::f32::consts::TAU).sin_cos();
                let normal: V3 = std::array::from_fn(|j| u[j] * c + v[j] * s);
                let place = std::array::from_fn(|j| at[j] + normal[j] * RADIUS);
                let eye = unit(std::array::from_fn(|j| -(place[j] + from[j])));
                let half = unit(std::array::from_fn(|j| eye[j] + sun[j]));
                let light = 0.075 + 0.075 * normal[1].max(0.0) + 0.26 * dot(normal, half).max(0.0).powi(22);
                let light = light * (0.25 + 0.75 * daylight);
                Vertex { at: seen(place), normal: turn(normal), look: [light, light, light, 1.0] }
            })
        })
        .collect();
    let mut pieces: Vec<usize> = (0..rings.len() - 1).collect();
    let far = |i: &usize| dot(rings[*i][0].at, rings[*i][0].at);
    pieces.sort_by(|a, b| far(b).total_cmp(&far(a)));
    for i in pieces {
        for k in 0..SIDES {
            let next = (k + 1) % SIDES;
            let [a, b, c, d] = [rings[i][k], rings[i][next], rings[i + 1][next], rings[i + 1][k]];
            // Only its near side (it's see-through at its edges).
            if dot(a.normal, a.at) < 0.0 || dot(b.normal, b.at) < 0.0 {
                out.extend([a, b, c, a, c, d]);
            }
        }
    }
    out.truncate(MOST / 3 * 3);
    out
}

/// The things as triangles seen by the camera (as [`mesh`]), from the farthest to the nearest.
fn mesh_things(things: &Things, rot: &M3, cam: [f64; 3], daylight: f32) -> Vec<Vertex> {
    let turn = |v: V3| -> V3 { std::array::from_fn(|i| dot(rot[i], v)) };
    let light = 0.2 + 0.8 * daylight;
    let mut out = Vec::new();
    let place = |origin: &[f64; 3], v: V3| turn(std::array::from_fn(|i| (origin[i] - cam[i] + f64::from(v[i])) as f32));
    let mut sorted: Vec<(f32, &([f64; 3], Thing))> = things
        .iter()
        .map(|thing| {
            let (Thing::Puff { at, .. } | Thing::Flat { at, .. } | Thing::Rod { from: at, .. }) = thing.1;
            let flat = matches!(thing.1, Thing::Flat { .. });
            let at = place(&thing.0, at);
            (if flat { f32::MAX } else { dot(at, at) }, thing)
        })
        .collect();
    sorted.sort_by(|a, b| b.0.total_cmp(&a.0));
    for (_, (origin, thing)) in sorted {
        let shade = |c: V3, by: f32| c.map(|v| v * by);
        match *thing {
            Thing::Puff { at, half, colour, solid } | Thing::Flat { at, half, colour, solid } => {
                let flat = matches!(thing, Thing::Flat { .. });
                let middle = place(origin, at);
                // Too near the eye it would fill the view.
                let solid = solid * ((-middle[2] - 0.12) / 0.3).clamp(0.0, 1.0);
                if solid <= 0.004 {
                    continue;
                }
                let sight = unit(middle);
                let aside = if flat { turn([1.0, 0.0, 0.0]) } else { unit(cross(sight, [0.0, 1.0, 0.0])) };
                let up = if flat { turn([0.0, 0.0, 1.0]) } else { cross(aside, sight) };
                let [r, g, b] = shade(colour, light);
                let point = |far: f32, angle: f32, solid: f32| {
                    let (s, c) = angle.sin_cos();
                    let at: V3 = std::array::from_fn(|j| middle[j] + (aside[j] * c + up[j] * s) * half * far);
                    Vertex { at, normal: at.map(|v| -v), look: [r, g, b, solid] }
                };
                const ROUND: usize = 12;
                let angle = |k: usize| k as f32 / ROUND as f32 * std::f32::consts::TAU;
                for k in 0..ROUND {
                    let (a, b) = (angle(k), angle(k + 1));
                    let inner = solid * 0.55;
                    out.extend([point(0.0, 0.0, solid), point(0.55, a, inner), point(0.55, b, inner)]);
                    out.extend([point(0.55, a, inner), point(1.0, a, 0.0), point(1.0, b, 0.0)]);
                    out.extend([point(0.55, a, inner), point(1.0, b, 0.0), point(0.55, b, inner)]);
                }
            }
            Thing::Rod { from, to, half, colour, solid } => {
                let (a, b) = (place(origin, from), place(origin, to));
                let way = unit(std::array::from_fn(|j| b[j] - a[j]));
                let u = unit(cross(way, if way[1].abs() < 0.9 { [0.0, 1.0, 0.0] } else { [1.0, 0.0, 0.0] }));
                let v = cross(way, u);
                const ROUND: usize = 8;
                let sun = turn(unit([0.35, 0.85, 0.4]));
                let point = |end: V3, k: usize| {
                    let (s, c) = (k as f32 / ROUND as f32 * std::f32::consts::TAU).sin_cos();
                    let normal: V3 = std::array::from_fn(|j| u[j] * c + v[j] * s);
                    let [r, g, b] = shade(colour, light * (0.72 + 0.28 * dot(normal, sun).max(0.0)));
                    Vertex { at: std::array::from_fn(|j| end[j] + normal[j] * half), normal, look: [r, g, b, solid] }
                };
                for k in 0..ROUND {
                    let [p, q, r, s] = [point(a, k), point(a, k + 1), point(b, k + 1), point(b, k)];
                    if dot(p.normal, p.at) < 0.0 || dot(q.normal, q.at) < 0.0 {
                        out.extend([p, q, r, p, r, s]);
                    }
                }
                // Its end toward the eye, closed.
                for (end, out_way) in [(a, way.map(|w| -w)), (b, way)] {
                    if dot(out_way, end) < 0.0 {
                        let mut middle = point(end, 0);
                        (middle.at, middle.normal) = (end, out_way);
                        for k in 0..ROUND {
                            let [mut p, mut q] = [point(end, k), point(end, k + 1)];
                            (p.normal, q.normal) = (out_way, out_way);
                            out.extend([middle, p, q]);
                        }
                    }
                }
            }
        }
    }
    out.truncate(MOST / 3 * 3);
    out
}

impl Renderer {
    fn new(device: &ID3D11Device) -> Result<Self, String> {
        let said = |e: windows::core::Error| e.to_string();
        let vs = compile_shader(SHADER, s!("HoseVS"), s!("vs_4_0"))?;
        let ps = compile_shader(SHADER, s!("HosePS"), s!("ps_4_0"))?;
        let aim_vs = compile_shader(SHADER, s!("AimVS"), s!("vs_4_0"))?;
        let aim_ps = compile_shader(SHADER, s!("AimPS"), s!("ps_4_0"))?;
        // SAFETY: a live device; each blob's bytes are its own; every out-pointer is a local.
        unsafe {
            let bytes = |b: &windows::Win32::Graphics::Direct3D::ID3DBlob| {
                std::slice::from_raw_parts(b.GetBufferPointer() as *const u8, b.GetBufferSize())
            };
            let (mut v, mut p, mut av, mut ap, mut layout) = (None, None, None, None, None);
            device.CreateVertexShader(bytes(&vs), None, Some(&mut v)).map_err(said)?;
            device.CreatePixelShader(bytes(&ps), None, Some(&mut p)).map_err(said)?;
            device.CreateVertexShader(bytes(&aim_vs), None, Some(&mut av)).map_err(said)?;
            device.CreatePixelShader(bytes(&aim_ps), None, Some(&mut ap)).map_err(said)?;
            let part = |name, format, at| D3D11_INPUT_ELEMENT_DESC {
                SemanticName: name,
                SemanticIndex: 0,
                Format: format,
                InputSlot: 0,
                AlignedByteOffset: at,
                InputSlotClass: D3D11_INPUT_PER_VERTEX_DATA,
                InstanceDataStepRate: 0,
            };
            let parts = [
                part(s!("POSITION"), DXGI_FORMAT_R32G32B32_FLOAT, 0),
                part(s!("NORMAL"), DXGI_FORMAT_R32G32B32_FLOAT, 12),
                part(s!("TEXCOORD"), DXGI_FORMAT_R32G32B32A32_FLOAT, 24),
            ];
            device.CreateInputLayout(&parts, bytes(&vs), Some(&mut layout)).map_err(said)?;
            let buffer = |size: usize, bind: D3D11_BIND_FLAG| {
                let desc = D3D11_BUFFER_DESC {
                    ByteWidth: size as u32,
                    Usage: D3D11_USAGE_DYNAMIC,
                    BindFlags: bind.0 as u32,
                    CPUAccessFlags: D3D11_CPU_ACCESS_WRITE.0 as u32,
                    ..Default::default()
                };
                let mut made = None;
                device.CreateBuffer(&desc, None, Some(&mut made)).map_err(said)?;
                made.ok_or_else(|| "nothing made".to_owned())
            };
            let vertices = buffer(MOST * size_of::<Vertex>(), D3D11_BIND_VERTEX_BUFFER)?;
            let constants = buffer(size_of::<Constants>(), D3D11_BIND_CONSTANT_BUFFER)?;
            let (mut blend, mut no_depth, mut raster) = (None, None, None);
            let mut desc = D3D11_BLEND_DESC::default();
            desc.RenderTarget[0] = D3D11_RENDER_TARGET_BLEND_DESC {
                BlendEnable: true.into(),
                SrcBlend: D3D11_BLEND_SRC_ALPHA,
                DestBlend: D3D11_BLEND_INV_SRC_ALPHA,
                BlendOp: D3D11_BLEND_OP_ADD,
                SrcBlendAlpha: D3D11_BLEND_ZERO,
                DestBlendAlpha: D3D11_BLEND_ONE,
                BlendOpAlpha: D3D11_BLEND_OP_ADD,
                RenderTargetWriteMask: D3D11_COLOR_WRITE_ENABLE_ALL.0 as u8,
            };
            device.CreateBlendState(&desc, Some(&mut blend)).map_err(said)?;
            device.CreateDepthStencilState(&D3D11_DEPTH_STENCIL_DESC::default(), Some(&mut no_depth)).map_err(said)?;
            let desc = D3D11_RASTERIZER_DESC {
                FillMode: D3D11_FILL_SOLID,
                CullMode: D3D11_CULL_NONE,
                DepthClipEnable: true.into(),
                ..Default::default()
            };
            device.CreateRasterizerState(&desc, Some(&mut raster)).map_err(said)?;
            let none = "nothing made";
            Ok(Self {
                device: device.clone(),
                vs: v.ok_or(none)?,
                ps: p.ok_or(none)?,
                aim_vs: av.ok_or(none)?,
                aim_ps: ap.ok_or(none)?,
                layout: layout.ok_or(none)?,
                vertices,
                constants,
                blend: blend.ok_or(none)?,
                no_depth: no_depth.ok_or(none)?,
                raster: raster.ok_or(none)?,
            })
        }
    }

    /// Fills one of its buffers.
    ///
    /// # Safety
    /// The live immediate context, on its thread; `data` fits in `buffer`.
    unsafe fn fill<T: Copy>(context: &ID3D11DeviceContext, buffer: &ID3D11Buffer, data: &[T]) -> bool {
        let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
        // SAFETY: the caller's contract.
        unsafe {
            if context.Map(buffer, 0, D3D11_MAP_WRITE_DISCARD, 0, Some(&mut mapped)).is_err() {
                return false;
            }
            std::ptr::copy_nonoverlapping(data.as_ptr(), mapped.pData.cast::<T>(), data.len());
            context.Unmap(buffer, 0);
        }
        true
    }

    /// # Safety
    /// As [`Self::fill`]; `target` is a view of a picture `width` x `height`.
    unsafe fn draw(
        &self,
        context: &ID3D11DeviceContext,
        target: &ID3D11RenderTargetView,
        (width, height): (u32, u32),
        scene: &Scene<'_>,
        vertices: &[Vertex],
    ) {
        let Some(inv_proj) = invert_m4(&scene.proj) else { return };
        if vertices.is_empty() {
            return;
        }
        let constants = Constants {
            proj: scene.proj,
            inv_proj,
            viewport: [1.0 / width as f32, 1.0 / height as f32, scene.z.0, scene.z.1],
            depth_info: [
                scene.depth_size.0 as f32 / width as f32,
                scene.depth_size.1 as f32 / height as f32,
                scene.depth_size.0.saturating_sub(1) as f32,
                scene.depth_size.1.saturating_sub(1) as f32,
            ],
            aim: [0.0; 4],
        };
        // SAFETY: the caller's contract; the game's state is put back by the guard.
        unsafe {
            if !Self::fill(context, &self.constants, &[constants]) || !Self::fill(context, &self.vertices, vertices) {
                return;
            }
            let _state = crate::d3d::D3dStateGuard::save(context);
            let viewport =
                D3D11_VIEWPORT { Width: width as f32, Height: height as f32, MaxDepth: 1.0, ..Default::default() };
            self.begin(context, target, viewport);
            context.IASetInputLayout(&self.layout);
            let (stride, offset) = (size_of::<Vertex>() as u32, 0u32);
            context.IASetVertexBuffers(0, 1, Some(&Some(self.vertices.clone())), Some(&stride), Some(&offset));
            context.VSSetShader(&self.vs, None);
            context.PSSetShader(&self.ps, None);
            context.PSSetShaderResources(0, Some(&[Some(scene.depth.clone())]));
            context.Draw(vertices.len() as u32, 0);
            context.PSSetShaderResources(0, Some(&[None]));
            context.OMSetRenderTargets(Some(&[None]), None);
        }
    }

    /// # Safety
    /// As [`Self::draw`].
    unsafe fn draw_aim(
        &self,
        context: &ID3D11DeviceContext,
        target: &ID3D11RenderTargetView,
        (width, height): (u32, u32),
        on_tank: bool,
    ) {
        let middle = [width as f32 / 2.0, height as f32 / 2.0];
        // As at 1080 lines, never too small to be seen.
        let scale = (height as f32 / 1080.0).max(0.6);
        let constants = Constants {
            proj: [[0.0; 4]; 4],
            inv_proj: [[0.0; 4]; 4],
            viewport: [0.0; 4],
            depth_info: [0.0; 4],
            aim: [middle[0], middle[1], f32::from(u8::from(on_tank)), scale],
        };
        let around = scale * 30.0;
        let viewport = D3D11_VIEWPORT {
            TopLeftX: middle[0] - around,
            TopLeftY: middle[1] - around,
            Width: around * 2.0,
            Height: around * 2.0,
            MaxDepth: 1.0,
            ..Default::default()
        };
        // SAFETY: the caller's contract; the game's state is put back by the guard.
        unsafe {
            if !Self::fill(context, &self.constants, &[constants]) {
                return;
            }
            let _state = crate::d3d::D3dStateGuard::save(context);
            self.begin(context, target, viewport);
            context.IASetInputLayout(None);
            context.VSSetShader(&self.aim_vs, None);
            context.PSSetShader(&self.aim_ps, None);
            context.Draw(3, 0);
            context.OMSetRenderTargets(Some(&[None]), None);
        }
    }

    /// What both have in common.
    ///
    /// # Safety
    /// As [`Self::draw`], the game's state saved.
    unsafe fn begin(&self, context: &ID3D11DeviceContext, target: &ID3D11RenderTargetView, viewport: D3D11_VIEWPORT) {
        // SAFETY: the caller's contract.
        unsafe {
            context.RSSetViewports(Some(&[viewport]));
            context.OMSetRenderTargets(Some(&[Some(target.clone())]), None);
            context.OMSetBlendState(&self.blend, None, 0xFFFF_FFFF);
            context.OMSetDepthStencilState(&self.no_depth, 0);
            context.RSSetState(&self.raster);
            context.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            context.VSSetConstantBuffers(0, Some(&[Some(self.constants.clone())]));
            context.PSSetConstantBuffers(0, Some(&[Some(self.constants.clone())]));
        }
    }
}

/// Runs `draw` with the renderer ready on the swap chain's device and a view of its picture.
///
/// # Safety
/// The game's live swap chain, on its render thread inside Present.
unsafe fn with(
    swapchain: &IDXGISwapChain,
    draw: impl FnOnce(&Renderer, &ID3D11DeviceContext, &ID3D11RenderTargetView, (u32, u32)),
) {
    // SAFETY: the caller's contract.
    unsafe {
        let Ok(device) = swapchain.GetDevice::<ID3D11Device>() else { return };
        let mut renderer = RENDERER.lock().unwrap_or_else(|e| e.into_inner());
        let same = match renderer.as_ref() {
            Some(Ok(made)) => made.device == device,
            Some(Err(failed)) => *failed == device,
            None => false,
        };
        if !same {
            *renderer = Some(Renderer::new(&device).map_err(|error| {
                log!("fuel hose: not drawn ({error})");
                device.clone()
            }));
            if matches!(*renderer, Some(Ok(_))) {
                log!("fuel hose: ready to draw");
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
        crate::dirt_render::while_drawing(|| draw(made, &context, &target, (desc.Width, desc.Height)));
    }
}

/// Draws the hose over the finished picture.
///
/// # Safety
/// As [`with`].
pub unsafe fn render(swapchain: &IDXGISwapChain, scene: &Scene<'_>) {
    let own = shape_for(scene.camera.map(|(_, cam)| cam));
    let mut others = others();
    let things = things();
    let mut camera = scene.camera;
    // The camera not found in the picture: the walking one's, as last said.
    if scene.camera.is_none() {
        let looking = own.as_ref().map(|own| (own.cam, own.yaw, own.pitch)).or_else(|| {
            let (at, dir) = crate::name_tags::looking()?;
            Some((at, (-dir[0]).atan2(-dir[2]) as f32, dir[1].clamp(-1.0, 1.0).asin() as f32))
        });
        match looking {
            Some((cam, yaw, pitch)) => {
                camera = Some((view_of(yaw, pitch), cam));
                others.iter_mut().for_each(|shape| (shape.cam, shape.yaw, shape.pitch) = (cam, yaw, pitch));
            }
            None => others.clear(),
        }
    }
    let things = camera.map(|(rot, cam)| mesh_things(&things, &rot, cam, scene.daylight)).unwrap_or_default();
    let held = crate::held_draw::is_on().then_some(camera).flatten();
    if own.is_none() && others.is_empty() && things.is_empty() && held.is_none() {
        return;
    }
    // SAFETY: the caller's contract.
    unsafe {
        with(swapchain, |made, context, target, size| {
            for shape in others.iter().chain(&own) {
                let (rot, cam) = scene.camera.unwrap_or_else(|| (view_of(shape.yaw, shape.pitch), shape.cam));
                made.draw(context, target, size, scene, &mesh(shape, &rot, cam, scene.daylight));
            }
            if let Some((rot, cam)) = &held {
                let mut picture = D3D11_TEXTURE2D_DESC::default();
                if let Ok(texture) = swapchain.GetBuffer::<ID3D11Texture2D>(0) {
                    texture.GetDesc(&mut picture);
                    crate::held_draw::render(&made.device, context, target, &picture, scene, (rot, *cam));
                }
            }
            if !things.is_empty() {
                made.draw(context, target, size, scene, &things);
            }
        });
    }
}

/// The crosshair, while the nozzle's place is being chosen.
///
/// # Safety
/// `swapchain` is the game's live one, on its render thread inside Present.
pub unsafe fn on_present(swapchain: *mut std::ffi::c_void) {
    let aim = AIM.load(Ordering::Acquire);
    if aim == Aim::Off as u32 || crate::telemetry::paused() {
        return;
    }
    // SAFETY: the caller's contract.
    unsafe {
        let Some(swapchain) = IDXGISwapChain::from_raw_borrowed(&swapchain) else { return };
        with(swapchain, |made, context, target, size| {
            made.draw_aim(context, target, size, aim == Aim::OnTank as u32);
        });
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_WARP;
    use windows::Win32::Graphics::Dxgi::Common::*;

    #[test]
    fn the_view_is_the_games() {
        // Looking along -x (yaw a quarter turn), a little down.
        let rot = view_of(std::f32::consts::FRAC_PI_2, -0.2);
        let ahead: V3 = std::array::from_fn(|i| dot(rot[i], [-(0.2f32.cos()), -(0.2f32.sin()), 0.0]));
        assert!(ahead[0].abs() < 1e-5 && ahead[1].abs() < 1e-5 && (ahead[2] + 1.0).abs() < 1e-5, "{ahead:?}");
        // On its right, -z.
        assert!(dot(rot[0], [0.0, 0.0, -1.0]) > 0.99);
    }

    /// What `draw` draws on the processor over a picture `W` x `H` all `back`, its left half of nothing (sky), its right
    /// one of a wall `wall` metres away, through a 60-degree lens: RGBA.
    pub(crate) fn pictured<const W: u32, const H: u32>(
        back: V3,
        wall: f32,
        draw: impl FnOnce(&Renderer, &ID3D11DeviceContext, &ID3D11RenderTargetView, &Scene<'_>),
    ) -> Vec<[u8; 4]> {
        // SAFETY: a device of the test's own, everything made on it here.
        unsafe {
            let (mut device, mut context) = (None, None);
            D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_WARP,
                windows::Win32::Foundation::HMODULE::default(),
                D3D11_CREATE_DEVICE_FLAG(0),
                None,
                D3D11_SDK_VERSION,
                Some(&mut device),
                None,
                Some(&mut context),
            )
            .unwrap();
            let (device, context) = (device.unwrap(), context.unwrap());
            let made = Renderer::new(&device).unwrap();
            let texture = |format, bind: i32, usage, access: i32, data: Option<&[f32]>| {
                let desc = D3D11_TEXTURE2D_DESC {
                    Width: W,
                    Height: H,
                    MipLevels: 1,
                    ArraySize: 1,
                    Format: format,
                    SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                    Usage: usage,
                    BindFlags: bind as u32,
                    CPUAccessFlags: access as u32,
                    ..Default::default()
                };
                let first = data.map(|d| D3D11_SUBRESOURCE_DATA {
                    pSysMem: d.as_ptr().cast(),
                    SysMemPitch: W * 4,
                    SysMemSlicePitch: 0,
                });
                let mut out = None;
                device.CreateTexture2D(&desc, first.as_ref().map(|f| f as *const _), Some(&mut out)).unwrap();
                out.unwrap()
            };
            let picture =
                texture(DXGI_FORMAT_R8G8B8A8_UNORM, D3D11_BIND_RENDER_TARGET.0, D3D11_USAGE_DEFAULT, 0, None);
            let mut target = None;
            device.CreateRenderTargetView(&picture, None, Some(&mut target)).unwrap();
            let target = target.unwrap();
            let near = 0.1f32;
            let wall: Vec<f32> = (0..W * H).map(|i| if i % W < W / 2 { 0.0 } else { near / wall }).collect();
            let depth =
                texture(DXGI_FORMAT_R32_FLOAT, D3D11_BIND_SHADER_RESOURCE.0, D3D11_USAGE_DEFAULT, 0, Some(&wall));
            let mut view = None;
            device.CreateShaderResourceView(&depth, None, Some(&mut view)).unwrap();
            let view = view.unwrap();
            let fy = 1.0 / (30.0f32.to_radians()).tan();
            let scene = Scene {
                proj: [
                    [fy * H as f32 / W as f32, 0.0, 0.0, 0.0],
                    [0.0, fy, 0.0, 0.0],
                    [0.0, 0.0, 0.0, near],
                    [0.0, 0.0, -1.0, 0.0],
                ],
                camera: None,
                depth: &view,
                depth_size: (W, H),
                z: (0.0, 1.0),
                daylight: 1.0,
            };
            context.ClearRenderTargetView(&target, &[back[0], back[1], back[2], 1.0]);
            draw(&made, &context, &target, &scene);
            let copy = texture(DXGI_FORMAT_R8G8B8A8_UNORM, 0, D3D11_USAGE_STAGING, D3D11_CPU_ACCESS_READ.0, None);
            context.CopyResource(&copy, &picture);
            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            context.Map(&copy, 0, D3D11_MAP_READ, 0, Some(&mut mapped)).unwrap();
            let all = (0..W * H)
                .map(|i| *mapped.pData.cast::<u8>().add((i / W * mapped.RowPitch + i % W * 4) as usize).cast::<[u8; 4]>())
                .collect();
            context.Unmap(&copy, 0);
            all
        }
    }

    /// Things seen from `cam`, over mid grey.
    pub(crate) fn pictured_things<const W: u32, const H: u32>(things: &[([f64; 3], Thing)], cam: [f64; 3], yaw: f32) -> Vec<[u8; 4]> {
        let vertices = mesh_things(&things.to_vec(), &view_of(yaw, 0.0), cam, 1.0);
        pictured::<W, H>([0.35, 0.38, 0.4], 50.0, |made, context, target, scene| {
            // SAFETY: the test's own device and picture.
            unsafe { made.draw(context, target, (W, H), scene, &vertices) };
        })
    }

    #[test]
    fn smoke_is_soft_and_a_stick_is_solid() {
        let puff = |at| ([5.0, 1.0, 5.0], Thing::Puff { at, half: 0.3, colour: [1.0; 3], solid: 0.5 });
        let rod = ([5.0, 1.0, 5.0], Thing::Rod { from: [0.5, 0.0, -2.0], to: [1.0, 0.0, -2.0], half: 0.05, colour: [1.0, 0.0, 0.0], solid: 1.0 });
        let seen = pictured_things::<320, 180>(&[puff([-0.7, 0.0, -2.0]), rod], [5.0, 1.0, 5.0], 0.0);
        let pixel = |x: usize, y: usize| seen[y * 320 + x];
        // 1.7321 is the lens: x pixels = 160 + x / 2 * 1.7321 * 90.
        let [middle, rim, off] = [105, 124, 135].map(|x| pixel(x, 90)[0]);
        assert!(middle > 150 && rim < middle && rim >= off && off.abs_diff(89) <= 1, "{middle} {rim} {off}");
        let red = pixel(218, 90);
        assert!(red[0] > 120 && red[1] < 40, "{red:?}");
        // Right before the eye it isn't there.
        let near = pictured_things::<320, 180>(&[puff([0.0, 0.0, -0.1])], [5.0, 1.0, 5.0], 0.0);
        assert!(near.iter().all(|p| p[0].abs_diff(89) <= 1));
    }

    /// Drawn on the processor: a dark hose across a light picture, gone where the game drew something nearer, and the
    /// crosshair in the middle.
    #[test]
    fn it_is_drawn_and_hidden_by_what_is_nearer() {
        const W: u32 = 320;
        const H: u32 = 180;
        // The hose a level line across, 2 m ahead of the camera, well over the ground.
        let points: Vec<V3> = (0..50).map(|i| [i as f32 * 0.08 - 2.0, 0.3, -2.0]).collect();
        let cam = [1000.0, 50.0, -2000.0];
        let shape = Shape { origin: cam, over: vec![1.0; points.len()], points, cam, yaw: 0.0, pitch: 0.0 };
        let vertices = mesh(&shape, &view_of(0.0, 0.0), cam, 1.0);
        let seen = pictured::<W, H>([0.8; 3], 1.0, |made, context, target, scene| {
            // SAFETY: the test's own device and picture.
            unsafe {
                made.draw(context, target, (W, H), scene, &vertices);
                made.draw_aim(context, target, (W, H), true);
            }
        });
        let pixel = |x: u32, y: u32| seen[(y * W + x) as usize];
        let fy = 1.0 / (30.0f32.to_radians()).tan();
        // 0.3 m up at 2 m: this row.
        let row = (H as f32 / 2.0 * (1.0 - fy * 0.3 / 2.0)) as u32;
        assert!(pixel(40, row)[0] < 120, "the hose is there: {:?}", pixel(40, row));
        assert_eq!(pixel(40, row + 20)[0], 204, "nothing under it");
        assert_eq!(pixel(280, row)[0], 204, "behind the wall");
        let middle = pixel(W / 2, H / 2);
        assert!(middle[1] > middle[0] && middle[1] > middle[2], "the crosshair, green: {middle:?}");
    }
}
