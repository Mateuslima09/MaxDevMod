//! 1st-Person High-Pressure Washer (WAP) Mode (D3D11 + 3D Per-Unit Wash Mask + Synthesized Audio).
//!
//! When on foot at a gas station, garage, or workshop (or anywhere if station restriction is off),
//! pressing `L` (or clicking Wash on the phone while on foot) equips a sculpted 3D Kärcher/WAP
//! pressure-washer lance in 1st-person view:
//! - Hold **Left Mouse Button** (`VK_LBUTTON`) to fire the pressurized water jet.
//! - Uses a zero-stall 1×1 GPU readback of `SAVED_DEPTH` at screen center to find the exact 3D impact
//!   point on the truck and/or coupled trailers, scrubbing every overlapping 3D `WashGrid` (`dirt::spray_at`).
//! - Renders:
//!   1. Smooth sculpted 3D pressure-washer pistol (rounded superelliptic lofted body, ergonomic grip,
//!      curved trigger guard & animated trigger, curved pressure hose, chrome lance & Vario fan nozzle).
//!   2. Volumetric 16-sided conical pressurized water jet with Fresnel edge softness & high-speed streaks.
//!   3. Dual-layer 3D impact physics: crisp fast water droplets + delicate vapor mist.
//!   4. Clean crosshair + top-left washing progress pill (never collides with SCS station notices).

use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{LazyLock, Mutex};
use std::time::Instant;

use windows::Win32::Graphics::Direct3D::Fxc::D3DCompile;
use windows::Win32::Graphics::Direct3D::{D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST, ID3DBlob};
use windows::Win32::Graphics::Direct3D11::{
    D3D11_BIND_CONSTANT_BUFFER, D3D11_BIND_DEPTH_STENCIL, D3D11_BIND_RENDER_TARGET, D3D11_BIND_SHADER_RESOURCE,
    D3D11_BIND_VERTEX_BUFFER, D3D11_BLEND_DESC, D3D11_BLEND_INV_SRC_ALPHA, D3D11_BLEND_ONE, D3D11_BLEND_OP_ADD,
    D3D11_BLEND_SRC_ALPHA, D3D11_BUFFER_DESC, D3D11_CLEAR_DEPTH, D3D11_COLOR_WRITE_ENABLE_ALL,
    D3D11_COMPARISON_LESS_EQUAL, D3D11_CPU_ACCESS_READ, D3D11_CPU_ACCESS_WRITE, D3D11_CREATE_DEVICE_SINGLETHREADED,
    D3D11_CULL_NONE, D3D11_DEPTH_STENCIL_DESC, D3D11_DEPTH_WRITE_MASK_ALL, D3D11_DEPTH_WRITE_MASK_ZERO,
    D3D11_FILL_SOLID, D3D11_INPUT_ELEMENT_DESC, D3D11_INPUT_PER_VERTEX_DATA, D3D11_MAP_FLAG_DO_NOT_WAIT,
    D3D11_MAP_READ, D3D11_MAP_WRITE_DISCARD, D3D11_MAPPED_SUBRESOURCE, D3D11_RASTERIZER_DESC,
    D3D11_RENDER_TARGET_BLEND_DESC, D3D11_SDK_VERSION, D3D11_SUBRESOURCE_DATA, D3D11_TEXTURE2D_DESC,
    D3D11_USAGE_DEFAULT, D3D11_USAGE_DYNAMIC, D3D11_USAGE_IMMUTABLE, D3D11_USAGE_STAGING, D3D11_VIEWPORT,
    ID3D11BlendState, ID3D11Buffer, ID3D11DepthStencilState, ID3D11DepthStencilView, ID3D11Device, ID3D11Device1,
    ID3D11DeviceContext, ID3D11DeviceContext1, ID3D11InputLayout, ID3D11PixelShader, ID3D11RasterizerState,
    ID3D11RenderTargetView, ID3D11ShaderResourceView, ID3D11Texture2D, ID3D11VertexShader, ID3DDeviceContextState,
};
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_FORMAT_D32_FLOAT, DXGI_FORMAT_R32_FLOAT, DXGI_FORMAT_R32G32B32_FLOAT, DXGI_FORMAT_R32G32B32A32_FLOAT,
    DXGI_SAMPLE_DESC,
};
use windows::Win32::Graphics::Dxgi::IDXGISwapChain;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON, VK_RBUTTON};
use windows::core::{Interface, PCSTR, s};

use crate::dirt_render::{M4, MAX_UNITS, invert_m4};
use crate::log;

/// Maximum effective reach of the pressure-washer water jet (metres).
const MAX_REACH: f32 = 6.0;
/// Maximum simultaneous 3D impact splash droplets + fine vapor mist puffs.
const MAX_DROPLETS: usize = 128;
/// Radial segments of the volumetric conical water stream (`16 * 6 = 96` vertices).
const JET_SEGMENTS: u32 = 16;

static ACTIVE: AtomicBool = AtomicBool::new(false);
static SPRAYING: AtomicBool = AtomicBool::new(false);
static SOAP_MODE: AtomicBool = AtomicBool::new(true);
static WAS_RMB: AtomicBool = AtomicBool::new(false);
static ENTER_REQUESTED: AtomicBool = AtomicBool::new(false);
static HITTING_VEHICLE: AtomicBool = AtomicBool::new(false);

pub fn is_active() -> bool {
    ACTIVE.load(Ordering::Acquire)
}

pub fn is_spraying() -> bool {
    ACTIVE.load(Ordering::Acquire) && SPRAYING.load(Ordering::Acquire)
}

pub fn is_soap_mode() -> bool {
    SOAP_MODE.load(Ordering::Acquire)
}

pub fn request_enter() {
    ENTER_REQUESTED.store(true, Ordering::Release);
}

pub fn take_enter_request() -> bool {
    ENTER_REQUESTED.swap(false, Ordering::AcqRel)
}

pub fn set_active(on: bool) {
    let prev = ACTIVE.swap(on, Ordering::AcqRel);
    if !on {
        SPRAYING.store(false, Ordering::Release);
        HITTING_VEHICLE.store(false, Ordering::Release);
        WAS_RMB.store(false, Ordering::Release);
        crate::character::wash_loop(false, false, 0.0);
        if prev {
            log!("wash_mode: deactivated");
        }
    } else if !prev {
        // Start in Stage 1 (Snow-Foam Soap) so the player soaps the dirty vehicle first, then switches to Water Rinse.
        SOAP_MODE.store(true, Ordering::Release);
        WAS_RMB.store(false, Ordering::Release);
        log!("wash_mode: activated (1st-person WAP, soap mode)");
    }
}

/// Polls left mouse button (spray) and right mouse button (toggle Soap <-> Water), and updates WAP audio.
pub fn update_input(can_spray: bool) {
    if !is_active() || !can_spray {
        SPRAYING.store(false, Ordering::Release);
        HITTING_VEHICLE.store(false, Ordering::Release);
        WAS_RMB.store(false, Ordering::Release);
        crate::character::wash_loop(false, false, 0.0);
        return;
    }
    let mut lmb = false;
    let mut rmb = false;
    // SAFETY: plain Windows key state queries.
    crate::hooks::guarded(|| unsafe {
        lmb = GetAsyncKeyState(i32::from(VK_LBUTTON.0)) as u16 & 0x8000 != 0;
        rmb = GetAsyncKeyState(i32::from(VK_RBUTTON.0)) as u16 & 0x8000 != 0;
    });
    let prev_rmb = WAS_RMB.swap(rmb, Ordering::AcqRel);
    if rmb && !prev_rmb {
        let now_soap = !SOAP_MODE.fetch_xor(true, Ordering::AcqRel);
        log!("wash_mode: switched nozzle to {}", if now_soap { "SOAP (snow-foam)" } else { "WATER (high-pressure rinse)" });
    }
    SPRAYING.store(lmb, Ordering::Release);
    let hitting = lmb && HITTING_VEHICLE.load(Ordering::Acquire);
    let vol = if is_soap_mode() { 0.64 } else { 0.82 };
    crate::character::wash_loop(lmb, hitting, vol);
}

#[derive(Clone, Copy)]
pub struct WapUnit {
    pub mv: M4,
    pub ground_y: f32,
    pub bounds: [f32; 4], // min_x, max_x, min_z, max_z
}

pub struct WapRenderFrame<'a> {
    pub proj: M4,
    pub depth_srv: &'a ID3D11ShaderResourceView,
    pub depth_w: u32,
    pub depth_h: u32,
    pub z_min: f32,
    pub z_max: f32,
    pub trailer_connected: bool,
    pub units: [Option<WapUnit>; MAX_UNITS],
}

#[repr(C)]
#[derive(Clone, Copy)]
struct GunVertex {
    pos: [f32; 3],
    nrm: [f32; 3],
    col: [f32; 4], // rgb = albedo, a = gloss/metallic (0.15 = rubber, 0.55 = molded yellow, 0.95 = chrome)
}

#[repr(C)]
#[derive(Clone, Copy)]
struct GunCB {
    mvp: M4,
    mv: M4,
    params: [f32; 4], // x = trigger (0..1), y = time, z = spraying, w = soap_mode (1 = snow-foam canister on)
}

#[repr(C)]
#[derive(Clone, Copy)]
struct JetCB {
    proj: M4,
    nozzle_view: [f32; 4], // xyz = nozzle tip in camera view space, w = time
    hit_view: [f32; 4],    // xyz = impact point in camera view space, w = intensity (0..1)
    depth_info: [f32; 4],  // x = depth_w/bb_w, y = depth_h/bb_h, z = depth_w-1, w = depth_h-1
    depth_z: [f32; 4],     // x = z_min, y = z_max, z = proj[2][2], w = proj[2][3]
    mode: [f32; 4],        // x = soap_mode (0 = water, 1 = snow-foam), y = hitting_veh
    drop_pos: [[f32; 4]; MAX_DROPLETS],  // xyz = view pos, w = radius
    drop_meta: [[f32; 4]; MAX_DROPLETS], // x = kind (0=droplet, 1=water mist, 2=soap foam flake/mist), y = alpha, z = seed, w = stretch
}

#[repr(C)]
#[derive(Clone, Copy)]
struct HudCB {
    screen: [f32; 4], // x = bb_w, y = bb_h, z = truck_clean (0..1), w = trailer_clean (-1 if none)
    state: [f32; 4],  // x = spraying (0..1), y = hitting (0..1), z = soap_mode (0/1), w = in_range (0..1)
}

#[repr(C)]
#[derive(Clone, Copy)]
struct ProbeCB {
    px: [u32; 4],
}

#[derive(Clone, Copy)]
struct Droplet {
    pos: [f32; 3],
    vel: [f32; 3],
    age: f32,
    life: f32,
    radius: f32,
    seed: f32,
    /// `0` = crisp water droplet, `1` = fine water mist fog, `2` = creamy soap foam puff/flake.
    kind: u8,
}

const GUN_SHADER_SRC: &str = r#"
cbuffer GunCB : register(b0) {
    row_major float4x4 gMvp;
    row_major float4x4 gMv;
    float4 gParams; // x = trigger, y = time, z = spraying, w = hitting
};

struct VSIn {
    float3 pos : POSITION;
    float3 nrm : NORMAL;
    float4 col : COLOR;
};

struct VSOut {
    float4 pos  : SV_Position;
    float3 nrmV : TEXCOORD0;
    float3 posV : TEXCOORD1;
    float4 col  : COLOR;
};

VSOut GunVS(VSIn v) {
    VSOut o;
    float3 p = v.pos;
    float gloss = v.col.a;
    // Vertices belonging to the attachable snow-foam soap canister carry `col.a >= 1.5`.
    if (gloss >= 1.5) {
        gloss -= 2.0;
        if (gParams.w < 0.5) {
            o.pos = float4(0.0, 0.0, 2.0, 1.0);
            o.posV = float3(0.0, 0.0, -1.0);
            o.nrmV = float3(0.0, 1.0, 0.0);
            o.col = float4(v.col.rgb, gloss);
            return o;
        }
    }
    // Animate ergonomic trigger pull (red trigger blade).
    if (v.col.r > 0.72 && v.col.g < 0.25 && v.col.b < 0.25) {
        p.z += gParams.x * 0.015;
    }
    o.pos = mul(gMvp, float4(p, 1.0));
    o.posV = mul(gMv, float4(p, 1.0)).xyz;
    o.nrmV = normalize(mul((float3x3)gMv, v.nrm));
    o.col = float4(v.col.rgb, gloss);
    return o;
}

float4 GunPS(VSOut inp) : SV_Target {
    float3 n = normalize(inp.nrmV);
    float3 v = normalize(-inp.posV);
    float3 r = reflect(-v, n);

    float gloss = inp.col.a;
    float isMetal = smoothstep(0.72, 0.92, gloss);

    // Outdoor sky/horizon/asphalt environment reflection for realistic chrome lance & glossy yellow ABS housing.
    float skyT = saturate(r.y * 0.5 + 0.5);
    float3 envLow = float3(0.14, 0.15, 0.17);
    float3 envMid = float3(0.68, 0.74, 0.80);
    float3 envTop = float3(0.45, 0.64, 0.88);
    float3 envCol = lerp(envLow, envMid, smoothstep(0.28, 0.52, skyT));
    envCol = lerp(envCol, envTop, smoothstep(0.55, 0.92, skyT));

    float3 l1 = normalize(float3(0.42, 0.78, 0.46));
    float3 l2 = normalize(float3(-0.62, 0.25, 0.35));
    float ndl1 = saturate(dot(n, l1));
    float ndl2 = saturate(dot(n, l2));
    float3 h1 = normalize(l1 + v);
    float specPow = lerp(14.0, 96.0, gloss);
    float spec = pow(saturate(dot(n, h1)), specPow) * lerp(0.14, 1.10, gloss);
    float fresnel = pow(1.0 - saturate(dot(n, v)), 4.0);

    float3 hemi = lerp(float3(0.18, 0.19, 0.21), float3(0.44, 0.48, 0.52), n.y * 0.5 + 0.5);
    float3 litDiffuse = inp.col.rgb * (hemi + ndl1 * 0.78 + ndl2 * 0.22);
    float3 metalRefl = envCol * inp.col.rgb * 1.15;
    float3 base = lerp(litDiffuse, metalRefl, isMetal * 0.72);

    float3 col = base + envCol * fresnel * lerp(0.10, 0.45, gloss) + float3(1.0, 0.99, 0.97) * spec;
    // Slight subtle water-sheen boost when actively spraying.
    col += float3(0.06, 0.08, 0.10) * fresnel * gParams.z * (1.0 - isMetal);
    return float4(saturate(col), 1.0);
}
"#;

const JET_SHADER_SRC: &str = r#"
cbuffer JetCB : register(b0) {
    row_major float4x4 gProj;
    float4 gNozzle;    // xyz = view pos, w = time
    float4 gHit;       // xyz = view pos, w = intensity (0..1)
    float4 gDepthInfo; // x = dw/bbw, y = dh/bbh, z = dw-1, w = dh-1
    float4 gDepthZ;    // x = z_min, y = z_max, z = proj22, w = proj23
    float4 gMode;      // x = soap_mode (0 = water, 1 = snow-foam), y = hitting_veh
    float4 gDropPos[128];
    float4 gDropMeta[128]; // x = kind (0=droplet, 1=water mist, 2=soap foam), y = alpha, z = seed, w = stretch
};
Texture2D<float> gDepth : register(t0);

struct JetVSOut {
    float4 pos    : SV_Position;
    float2 uv     : TEXCOORD0; // x = angle01 (0..1), y = along (0 = nozzle, 1 = impact)
    float3 nrmV   : TEXCOORD1;
    float3 posV   : TEXCOORD2;
    float  viewZ  : TEXCOORD3;
};

JetVSOut JetVS(uint vid : SV_VertexID) {
    // Smooth 16-sided volumetric conical stream from the brass nozzle tip to the exact impact surface.
    uint seg = vid / 6u;
    uint c = vid % 6u;
    uint idx = (c == 0u) ? 0u : (c == 1u) ? 1u : (c == 2u) ? 2u :
               (c == 3u) ? 0u : (c == 4u) ? 2u : 3u;
    float u0 = float(seg) / 16.0;
    float u1 = float(seg + 1u) / 16.0;
    float ang01 = ((idx & 1u) != 0u) ? u1 : u0;
    float along = ((idx & 2u) != 0u) ? 1.0 : 0.0;
    float ang = ang01 * 6.2831853;

    float3 a = gNozzle.xyz;
    float3 b = gHit.xyz;
    float3 dir = normalize(b - a + float3(0.0, 0.0, -1e-5));
    float3 upRef = (abs(dir.y) > 0.92) ? float3(1.0, 0.0, 0.0) : float3(0.0, 1.0, 0.0);
    float3 right = normalize(cross(dir, upRef));
    float3 up = normalize(cross(right, dir));

    // Water mode: tight pressurized 8 mm jet fanning into a 19 cm misty cone.
    // Soap mode: wide frothy snow-foam cannon fan opening up to 27 cm!
    float soap = gMode.x;
    float rx0 = lerp(0.008, 0.013, soap);
    float ry0 = lerp(0.008, 0.011, soap);
    float rx1 = lerp(0.195, 0.275, soap);
    float ry1 = lerp(0.115, 0.175, soap);
    float rx = lerp(rx0, rx1, pow(along, 0.88));
    float ry = lerp(ry0, ry1, pow(along, 0.88));
    float ca = cos(ang);
    float sa = sin(ang);
    float3 radialDir = normalize(right * ca + up * sa);
    float3 p = lerp(a, b, along) + right * (ca * rx) + up * (sa * ry);

    JetVSOut o;
    o.pos = mul(gProj, float4(p, 1.0));
    o.uv = float2(ang01, along);
    o.nrmV = radialDir;
    o.posV = p;
    o.viewZ = -p.z;
    return o;
}

float hash21(float2 p) {
    p = frac(p * float2(127.1, 311.7));
    p += dot(p, p + 34.5);
    return frac(p.x * p.y);
}

float noise2(float2 p) {
    float2 i = floor(p);
    float2 f = frac(p);
    f = f * f * (3.0 - 2.0 * f);
    return lerp(
        lerp(hash21(i), hash21(i + float2(1, 0)), f.x),
        lerp(hash21(i + float2(0, 1)), hash21(i + float2(1, 1)), f.x),
        f.y
    );
}

float fbm2(float2 p) {
    float v = 0.0;
    float a = 0.55;
    v += a * noise2(p); p *= 2.04; a *= 0.5;
    v += a * noise2(p); p *= 2.07; a *= 0.5;
    v += a * noise2(p);
    return v;
}

float sceneLinearZ(float2 screenPos) {
    int2 maxPx = int2(int(gDepthInfo.z), int(gDepthInfo.w));
    int2 px = clamp(int2(screenPos * gDepthInfo.xy), int2(0, 0), maxPx);
    float rawD = gDepth.Load(int3(px, 0));
    if (rawD <= gDepthZ.x + 1e-6) return 1e5;
    float span = max(abs(gDepthZ.y - gDepthZ.x), 1e-5);
    float ndcZ = (rawD - gDepthZ.x) / span;
    return gDepthZ.w / max(ndcZ + gDepthZ.z, 1e-5);
}

float4 JetPS(JetVSOut inp) : SV_Target {
    if (gHit.w <= 0.01) discard;
    float3 viewDir = normalize(-inp.posV);
    float facing = abs(dot(normalize(inp.nrmV), viewDir));
    float softCyl = pow(saturate(facing), 1.20);
    float mistHalo = pow(saturate(facing), 0.72);
    float brightCore = pow(saturate(facing), 3.0);

    float t = gNozzle.w;
    float along = inp.uv.y;
    float ang = inp.uv.x * 6.2831853;
    float2 wrapUv = float2(sin(ang) * 2.5 + cos(ang) * 2.5, along);

    float soap = gMode.x;
    float speed = lerp(54.0, 34.0, soap);
    float fineStreaks = noise2(float2(wrapUv.x * 5.0, along * 22.0 - t * speed));
    float microSpray = noise2(float2(wrapUv.x * 11.0 + 4.2, along * 42.0 - t * (speed * 1.45)));
    float mistBillow = fbm2(float2(wrapUv.x * 2.4 + t * 0.8, along * 9.0 - t * 22.0));
    float shimmer = pow(saturate(fineStreaks * 0.52 + microSpray * 0.48), 1.35);

    // Real pressure-washer water has a bright crystalline core plus a soft misty fog envelope expanding along the jet.
    // Snow-foam soap forms a thick frothy opaque-white aerated fan stream.
    float waterCore = brightCore * lerp(1.0, 0.48, along);
    float waterMist = mistHalo * (0.28 + 0.72 * mistBillow) * lerp(0.32, 0.78, along);
    float waterShape = saturate(waterCore * 0.92 + softCyl * (0.38 + 0.62 * shimmer) * lerp(0.95, 0.46, along) + waterMist * 0.58);

    float foamBubbles = fbm2(float2(wrapUv.x * 6.5, along * 26.0 - t * 32.0));
    float foamShape = saturate(softCyl * (0.58 + 0.42 * foamBubbles) * lerp(1.0, 0.76, along) + mistHalo * 0.28 * mistBillow);

    float shape = lerp(waterShape, foamShape, soap);
    float ends = smoothstep(0.0, 0.035, along) * (1.0 - 0.08 * smoothstep(0.90, 1.0, along));
    float sceneZ = sceneLinearZ(inp.pos.xy);
    float depthVis = smoothstep(-0.12, 0.06, sceneZ - inp.viewZ);

    float maxA = lerp(0.76, 0.88, soap);
    float alpha = saturate(shape * ends * depthVis * gHit.w * maxA);
    if (alpha < 0.008) discard;
    float3 waterCol = lerp(float3(0.78, 0.91, 0.99), float3(0.98, 0.996, 1.0), saturate(brightCore + mistBillow * 0.45));
    float3 foamCol = lerp(float3(0.90, 0.95, 0.99), float3(1.0, 1.0, 1.0), 0.55 + 0.45 * foamBubbles);
    return float4(lerp(waterCol, foamCol, soap), alpha);
}

struct DropVSOut {
    float4 pos   : SV_Position;
    float2 uv    : TEXCOORD0;
    float3 meta  : TEXCOORD1; // x = kind (0=droplet, 1=water mist, 2=soap foam), y = alpha, z = seed
    float  viewZ : TEXCOORD2;
};

DropVSOut DropVS(uint vid : SV_VertexID, uint iid : SV_InstanceID) {
    uint idx = (vid == 0u) ? 0u : (vid == 1u) ? 1u : (vid == 2u) ? 2u :
               (vid == 3u) ? 0u : (vid == 4u) ? 2u : 3u;
    float2 c = float2(((idx & 1u) != 0u) ? 1.0 : -1.0, ((idx & 2u) != 0u) ? -1.0 : 1.0);
    float4 pr = gDropPos[iid];
    float4 dm = gDropMeta[iid];
    // Elongate crisp droplets; keep mist & foam puffs soft and round.
    float stretch = (dm.x < 0.5) ? dm.w : 1.0;
    float2 sz = float2(pr.w, pr.w * stretch);
    float3 vp = pr.xyz + float3(c * sz, 0.0);
    DropVSOut o;
    o.pos = mul(gProj, float4(vp, 1.0));
    o.uv = c;
    o.meta = float3(dm.x, dm.y, dm.z);
    o.viewZ = -pr.z;
    return o;
}

float4 DropPS(DropVSOut inp) : SV_Target {
    float r = length(inp.uv);
    if (r >= 1.0) discard;
    float sceneZ = sceneLinearZ(inp.pos.xy);
    float depthVis = smoothstep(-0.18, 0.12, sceneZ - inp.viewZ);

    if (inp.meta.x < 0.5) {
        // Crisp glistening water droplet with bright specular highlight.
        float dropMask = smoothstep(1.0, 0.25, r);
        float glint = smoothstep(0.45, 0.05, length(inp.uv - float2(-0.22, 0.24)));
        float alpha = saturate(dropMask * inp.meta.y * depthVis);
        if (alpha < 0.01) discard;
        float3 col = lerp(float3(0.74, 0.89, 0.98), float3(1.0, 1.0, 1.0), 0.50 + 0.50 * glint);
        return float4(col, alpha);
    } else if (inp.meta.x < 1.5) {
        // Realistic aerated high-pressure water mist / fog cloud!
        float n = fbm2(inp.uv * 2.1 + float2(inp.meta.z * 7.3, inp.meta.z * 13.1));
        float radial = pow(saturate(1.0 - r * r), 1.55);
        float cloud = radial * (0.42 + 0.58 * n);
        float alpha = saturate(cloud * inp.meta.y * depthVis);
        if (alpha < 0.005) discard;
        float3 col = lerp(float3(0.84, 0.92, 0.98), float3(0.98, 0.995, 1.0), 0.48 + 0.42 * n);
        return float4(col, alpha);
    } else {
        // Creamy bubbly snow-foam soap puff / flake!
        float n = fbm2(inp.uv * 3.4 + float2(inp.meta.z * 9.7, inp.meta.z * 5.3));
        float radial = pow(saturate(1.0 - r * r), 1.25);
        float cloud = radial * (0.55 + 0.45 * n);
        float alpha = saturate(cloud * inp.meta.y * depthVis);
        if (alpha < 0.008) discard;
        float3 col = lerp(float3(0.91, 0.95, 0.99), float3(1.0, 1.0, 1.0), 0.55 + 0.45 * n);
        return float4(col, alpha);
    }
}
"#;

const HUD_SHADER_SRC: &str = r#"
cbuffer HudCB : register(b0) {
    float4 gScreen; // x = w, y = h, z = truck_clean (0..1), w = trailer_clean (-1 if none)
    float4 gState;  // x = spraying, y = hitting, z = soap_mode (0=water, 1=soap), w = in_range
};

struct VSOut {
    float4 pos : SV_Position;
};

VSOut HudVS(uint id : SV_VertexID) {
    VSOut o;
    float2 uv = float2((id << 1) & 2, id & 2);
    o.pos = float4(uv * float2(2.0, -2.0) + float2(-1.0, 1.0), 0.0, 1.0);
    return o;
}

float roundedBox(float2 p, float2 b, float r) {
    float2 q = abs(p) - b + r;
    return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - r;
}

float4 HudPS(VSOut inp) : SV_Target {
    float2 px = inp.pos.xy;
    float2 center = gScreen.xy * 0.5;
    float4 outCol = float4(0.0, 0.0, 0.0, 0.0);
    float soap = gState.z;

    // 1) Pressure-washer aim reticle at screen center (white foam ring in Soap mode, aqua-cyan in Water mode).
    float d = length(px - center);
    float rad = lerp(10.0, lerp(14.0, 17.0, soap), gState.x);
    float ring = smoothstep(1.8, 0.5, abs(d - rad));
    float dotC = smoothstep(2.4, 1.0, d);
    if (ring > 0.01 || dotC > 0.01) {
        float3 activeCol = (soap > 0.5) ? float3(0.98, 0.99, 1.0) : float3(0.25, 0.86, 1.0);
        float3 readyCol = (soap > 0.5) ? float3(0.88, 0.94, 0.99) : float3(0.72, 0.94, 1.0);
        float3 aimCol = (gState.y > 0.5) ? activeCol : (gState.w > 0.5 ? readyCol : float3(0.92, 0.94, 0.96));
        float a = saturate(ring * 0.72 + dotC * 0.88);
        outCol = float4(aimCol, a);
    }

    // 2) Top-left sleek progress pill with Soap/Water mode badge on the left.
    bool hasTrailer = (gScreen.w >= 0.0);
    float pillW = 248.0;
    float pillH = hasTrailer ? 44.0 : 28.0;
    float2 pillCenter = float2(24.0 + pillW * 0.5, 24.0 + pillH * 0.5);
    float2 lp = px - pillCenter;
    float sdPill = roundedBox(lp, float2(pillW * 0.5, pillH * 0.5), 10.0);
    if (sdPill < 1.5) {
        float bgA = smoothstep(1.5, -0.5, sdPill) * 0.78;
        float border = smoothstep(1.6, 0.3, abs(sdPill)) * 0.38;
        float3 accent = (soap > 0.5) ? float3(0.94, 0.97, 1.0) : float3(0.22, 0.76, 1.0);
        float3 bg = float3(0.06, 0.08, 0.11) + accent * border;
        float4 pill = float4(bg, saturate(bgA + border));

        // Left mode indicator orb: frosty bubbly white for Soap, bright aqua-cyan for Water.
        float2 orbPos = lp - float2(-pillW * 0.5 + 16.0, 0.0);
        float orbD = length(orbPos);
        if (orbD < 8.5) {
            float orbM = smoothstep(6.8, 5.4, orbD);
            float halo = smoothstep(8.5, 4.5, orbD) * 0.32;
            float glint = smoothstep(3.2, 0.6, length(orbPos - float2(-1.8, -1.8)));
            float3 orbCol = lerp(accent * 0.78, float3(1.0, 1.0, 1.0), 0.35 + 0.65 * glint);
            pill.rgb = lerp(pill.rgb, orbCol, saturate(orbM + halo));
            pill.a = max(pill.a, orbM * 0.96);
        }

        float barW = pillW - 46.0;
        float barX = 9.0;
        float barH = 8.0;
        float y1 = hasTrailer ? -8.0 : 0.0;
        float2 bp1 = lp - float2(barX, y1);
        float sdB1 = roundedBox(bp1, float2(barW * 0.5, barH * 0.5), 4.0);
        if (sdB1 < 0.8) {
            float m = smoothstep(0.8, -0.5, sdB1);
            float t = saturate((bp1.x + barW * 0.5) / barW);
            float fill = step(t, gScreen.z);
            float3 fCol = (gScreen.z >= 0.995) ? float3(0.20, 0.86, 0.48) : float3(0.18, 0.74, 0.98);
            float3 bCol = lerp(float3(0.18, 0.22, 0.28), fCol, fill);
            pill.rgb = lerp(pill.rgb, bCol, m);
            pill.a = max(pill.a, m * 0.95);
        }

        if (hasTrailer) {
            float2 bp2 = lp - float2(barX, 9.0);
            float sdB2 = roundedBox(bp2, float2(barW * 0.5, barH * 0.5), 4.0);
            if (sdB2 < 0.8) {
                float m = smoothstep(0.8, -0.5, sdB2);
                float t = saturate((bp2.x + barW * 0.5) / barW);
                float fill = step(t, gScreen.w);
                float3 fCol = (gScreen.w >= 0.995) ? float3(0.20, 0.86, 0.48) : float3(0.26, 0.82, 0.96);
                float3 bCol = lerp(float3(0.18, 0.22, 0.28), fCol, fill);
                pill.rgb = lerp(pill.rgb, bCol, m);
                pill.a = max(pill.a, m * 0.95);
            }
        }
        outCol = pill;
    }

    if (outCol.a < 0.01) discard;
    return outCol;
}
"#;

const PROBE_SHADER_SRC: &str = r#"
cbuffer ProbeCB : register(b0) {
    uint4 gPx;
};
Texture2D<float> gDepth : register(t0);

float4 ProbeVS(uint id : SV_VertexID) : SV_Position {
    float2 uv = float2((id << 1) & 2, id & 2);
    return float4(uv * float2(2.0, -2.0) + float2(-1.0, 1.0), 0.0, 1.0);
}

float ProbePS() : SV_Target {
    return gDepth.Load(int3(int(gPx.x), int(gPx.y), 0));
}
"#;

/// Compiled once on this PC and kept (shaders.rs): from then on handed over without compiling on the game's
/// render thread (owner 2026-12-01: the game hitched entering the cab).
fn compile_shader(src: &str, entry: PCSTR, target: PCSTR) -> Result<ID3DBlob, String> {
    if let Some(blob) = crate::shaders::cached(src.as_bytes(), entry, target) {
        return Ok(blob);
    }
    let blob = compile_shader_uncached(src, entry, target)?;
    crate::shaders::keep(src.as_bytes(), entry, target, &blob);
    Ok(blob)
}

fn compile_shader_uncached(src: &str, entry: PCSTR, target: PCSTR) -> Result<ID3DBlob, String> {
    let mut blob = None;
    let mut errors = None;
    // SAFETY: static HLSL source and null-terminated entry/target strings.
    let hr = unsafe {
        D3DCompile(
            src.as_ptr() as *const c_void,
            src.len(),
            None,
            None,
            None,
            entry,
            target,
            0,
            0,
            &mut blob,
            Some(&mut errors),
        )
    };
    if let Err(e) = hr {
        let msg = errors
            .map(|b| unsafe {
                std::str::from_utf8(std::slice::from_raw_parts(b.GetBufferPointer() as *const u8, b.GetBufferSize()))
                    .unwrap_or("utf8")
                    .to_owned()
            })
            .unwrap_or_else(|| e.to_string());
        return Err(msg);
    }
    blob.ok_or_else(|| "empty shader blob".into())
}

fn norm3(v: [f32; 3]) -> [f32; 3] {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if l < 1e-6 { [0.0, 1.0, 0.0] } else { [v[0] / l, v[1] / l, v[2] / l] }
}

/// Superellipse point on unit circle with exponent `p` (`p = 1.0` = smooth ellipse, `p = 0.72` = sculpted rounded ABS).
fn superellipse(angle: f32, p: f32) -> (f32, f32) {
    let (c, s) = (angle.cos(), angle.sin());
    (c.signum() * c.abs().powf(p), s.signum() * s.abs().powf(p))
}

/// Generates a smooth lofted sculpted tube along a sequence of `(center_xyz, rx, ry, superellipse_p)` cross-sections
/// oriented along Z, with smooth interpolated normals and rounded end caps.
fn push_loft_z(
    verts: &mut Vec<GunVertex>,
    sections: &[([f32; 3], f32, f32, f32)],
    segs: usize,
    col: [f32; 4],
    cap_start: bool,
    cap_end: bool,
) {
    if sections.len() < 2 {
        return;
    }
    let ring = |sec: ([f32; 3], f32, f32, f32)| -> Vec<([f32; 3], [f32; 3])> {
        let (c, rx, ry, p) = sec;
        (0..segs)
            .map(|i| {
                let a = (i as f32 / segs as f32) * std::f32::consts::TAU;
                let (sx, sy) = superellipse(a, p);
                let pos = [c[0] + sx * rx, c[1] + sy * ry, c[2]];
                let nrm = norm3([sx / rx.max(1e-4), sy / ry.max(1e-4), 0.0]);
                (pos, nrm)
            })
            .collect()
    };
    let rings: Vec<_> = sections.iter().map(|&s| ring(s)).collect();
    for s_idx in 0..(rings.len() - 1) {
        let r0 = &rings[s_idx];
        let r1 = &rings[s_idx + 1];
        let dz = sections[s_idx + 1].0[2] - sections[s_idx].0[2];
        let dr = ((sections[s_idx + 1].1 - sections[s_idx].1) + (sections[s_idx + 1].2 - sections[s_idx].2)) * 0.5;
        let slope_z = if dz.abs() > 1e-5 { -dr / dz } else { 0.0 };
        for i in 0..segs {
            let j = (i + 1) % segs;
            let (p00, n00) = r0[i];
            let (p10, n10) = r0[j];
            let (p11, n11) = r1[j];
            let (p01, n01) = r1[i];
            let tilt = |n: [f32; 3]| norm3([n[0], n[1], n[2] + slope_z]);
            let (m00, m10, m11, m01) = (tilt(n00), tilt(n10), tilt(n11), tilt(n01));
            // Outward CCW winding when lofting toward -Z (`r0 -> r1` steps in -Z, `i -> j` steps CCW around +Z).
            if dz < 0.0 {
                verts.push(GunVertex { pos: p00, nrm: m00, col });
                verts.push(GunVertex { pos: p01, nrm: m01, col });
                verts.push(GunVertex { pos: p11, nrm: m11, col });
                verts.push(GunVertex { pos: p00, nrm: m00, col });
                verts.push(GunVertex { pos: p11, nrm: m11, col });
                verts.push(GunVertex { pos: p10, nrm: m10, col });
            } else {
                verts.push(GunVertex { pos: p00, nrm: m00, col });
                verts.push(GunVertex { pos: p10, nrm: m10, col });
                verts.push(GunVertex { pos: p11, nrm: m11, col });
                verts.push(GunVertex { pos: p00, nrm: m00, col });
                verts.push(GunVertex { pos: p11, nrm: m11, col });
                verts.push(GunVertex { pos: p01, nrm: m01, col });
            }
        }
    }
    if cap_start {
        let c = sections[0].0;
        let n = [0.0, 0.0, if sections[1].0[2] < c[2] { 1.0 } else { -1.0 }];
        let r = &rings[0];
        for i in 0..segs {
            let j = (i + 1) % segs;
            if n[2] > 0.0 {
                verts.push(GunVertex { pos: c, nrm: n, col });
                verts.push(GunVertex { pos: r[j].0, nrm: n, col });
                verts.push(GunVertex { pos: r[i].0, nrm: n, col });
            } else {
                verts.push(GunVertex { pos: c, nrm: n, col });
                verts.push(GunVertex { pos: r[i].0, nrm: n, col });
                verts.push(GunVertex { pos: r[j].0, nrm: n, col });
            }
        }
    }
    if cap_end {
        let last = sections.len() - 1;
        let c = sections[last].0;
        let n = [0.0, 0.0, if c[2] < sections[last - 1].0[2] { -1.0 } else { 1.0 }];
        let r = &rings[last];
        for i in 0..segs {
            let j = (i + 1) % segs;
            if n[2] < 0.0 {
                verts.push(GunVertex { pos: c, nrm: n, col });
                verts.push(GunVertex { pos: r[i].0, nrm: n, col });
                verts.push(GunVertex { pos: r[j].0, nrm: n, col });
            } else {
                verts.push(GunVertex { pos: c, nrm: n, col });
                verts.push(GunVertex { pos: r[j].0, nrm: n, col });
                verts.push(GunVertex { pos: r[i].0, nrm: n, col });
            }
        }
    }
}

/// Generates a smooth tube swept along an arbitrary 3D polyline (for ergonomic grip, curved trigger guard, and flexible hose).
fn push_tube_path(verts: &mut Vec<GunVertex>, pts: &[([f32; 3], f32, f32)], segs: usize, col: [f32; 4]) {
    if pts.len() < 2 {
        return;
    }
    let mut rings: Vec<Vec<([f32; 3], [f32; 3])>> = Vec::with_capacity(pts.len());
    for i in 0..pts.len() {
        let (p, rx, ry) = pts[i];
        let tan = if i == 0 {
            norm3([pts[1].0[0] - p[0], pts[1].0[1] - p[1], pts[1].0[2] - p[2]])
        } else if i + 1 == pts.len() {
            norm3([p[0] - pts[i - 1].0[0], p[1] - pts[i - 1].0[1], p[2] - pts[i - 1].0[2]])
        } else {
            norm3([
                pts[i + 1].0[0] - pts[i - 1].0[0],
                pts[i + 1].0[1] - pts[i - 1].0[1],
                pts[i + 1].0[2] - pts[i - 1].0[2],
            ])
        };
        let right = [1.0f32, 0.0, 0.0];
        let binorm = norm3([
            tan[1] * right[2] - tan[2] * right[1],
            tan[2] * right[0] - tan[0] * right[2],
            tan[0] * right[1] - tan[1] * right[0],
        ]);
        let ortho_r = norm3([
            binorm[1] * tan[2] - binorm[2] * tan[1],
            binorm[2] * tan[0] - binorm[0] * tan[2],
            binorm[0] * tan[1] - binorm[1] * tan[0],
        ]);
        let ring = (0..segs)
            .map(|k| {
                let a = (k as f32 / segs as f32) * std::f32::consts::TAU;
                let (ca, sa) = (a.cos(), a.sin());
                let n = norm3([
                    ortho_r[0] * ca + binorm[0] * sa,
                    ortho_r[1] * ca + binorm[1] * sa,
                    ortho_r[2] * ca + binorm[2] * sa,
                ]);
                let pos = [
                    p[0] + ortho_r[0] * ca * rx + binorm[0] * sa * ry,
                    p[1] + ortho_r[1] * ca * rx + binorm[1] * sa * ry,
                    p[2] + ortho_r[2] * ca * rx + binorm[2] * sa * ry,
                ];
                (pos, n)
            })
            .collect();
        rings.push(ring);
    }
    for s in 0..(rings.len() - 1) {
        let r0 = &rings[s];
        let r1 = &rings[s + 1];
        for i in 0..segs {
            let j = (i + 1) % segs;
            let (p00, n00) = r0[i];
            let (p10, n10) = r0[j];
            let (p11, n11) = r1[j];
            let (p01, n01) = r1[i];
            verts.push(GunVertex { pos: p00, nrm: n00, col });
            verts.push(GunVertex { pos: p11, nrm: n11, col });
            verts.push(GunVertex { pos: p10, nrm: n10, col });
            verts.push(GunVertex { pos: p00, nrm: n00, col });
            verts.push(GunVertex { pos: p01, nrm: n01, col });
            verts.push(GunVertex { pos: p11, nrm: n11, col });
        }
    }
}

/// Builds a smooth, sculpted 3D Kärcher/WAP professional pressure-washer gun + stainless steel lance + Vario fan nozzle.
/// Local `-Z` points forward; brass nozzle tip sits at `[0.0, 0.004, -0.80]`.
fn build_wap_gun_mesh() -> Vec<GunVertex> {
    let mut v = Vec::with_capacity(4800);
    let yellow = [0.96, 0.76, 0.04, 0.56]; // glossy molded WAP/Kärcher yellow ABS
    let black = [0.10, 0.11, 0.13, 0.22];  // matte rubberized black grip & housing accents
    let dark = [0.17, 0.19, 0.22, 0.34];   // satin charcoal polymer
    let red = [0.90, 0.14, 0.09, 0.42];    // sculpted red trigger
    let chrome = [0.84, 0.87, 0.90, 0.96]; // polished stainless steel lance
    let brass = [0.86, 0.68, 0.24, 0.92];  // machined brass fittings & fan nozzle

    // 1) Sculpted rounded yellow receiver body (smooth superelliptic taper front-to-back).
    push_loft_z(
        &mut v,
        &[
            ([0.0, 0.002, 0.075], 0.015, 0.020, 0.95),
            ([0.0, 0.004, 0.062], 0.024, 0.032, 0.80),
            ([0.0, 0.008, 0.020], 0.028, 0.038, 0.76),
            ([0.0, 0.008, -0.085], 0.027, 0.036, 0.76),
            ([0.0, 0.006, -0.165], 0.024, 0.030, 0.82),
            ([0.0, 0.004, -0.195], 0.019, 0.022, 0.95),
        ],
        20,
        yellow,
        true,
        true,
    );

    // 2) Top contoured black rubber spine & rear thumb rest.
    push_loft_z(
        &mut v,
        &[
            ([0.0, 0.030, 0.055], 0.014, 0.010, 0.90),
            ([0.0, 0.041, 0.015], 0.019, 0.011, 0.82),
            ([0.0, 0.040, -0.095], 0.018, 0.010, 0.82),
            ([0.0, 0.031, -0.160], 0.014, 0.008, 0.90),
        ],
        16,
        black,
        true,
        true,
    );

    // 3) Front tapered black rubber nose shroud + bayonet lock collar.
    push_loft_z(
        &mut v,
        &[
            ([0.0, 0.004, -0.185], 0.022, 0.024, 0.88),
            ([0.0, 0.004, -0.245], 0.020, 0.021, 0.96),
            ([0.0, 0.004, -0.275], 0.017, 0.017, 1.00),
        ],
        20,
        black,
        true,
        true,
    );
    // Machined brass quick-connect collar.
    push_loft_z(
        &mut v,
        &[
            ([0.0, 0.004, -0.272], 0.0165, 0.0165, 1.0),
            ([0.0, 0.004, -0.296], 0.0165, 0.0165, 1.0),
            ([0.0, 0.004, -0.305], 0.0135, 0.0135, 1.0),
        ],
        18,
        brass,
        false,
        true,
    );

    // 4) Ergonomic curved pistol grip (swept smooth oval with palm swell and flared base).
    push_tube_path(
        &mut v,
        &[
            ([0.0, -0.018, 0.008], 0.021, 0.026),
            ([0.0, -0.052, 0.018], 0.019, 0.024),
            ([0.0, -0.092, 0.030], 0.021, 0.027),
            ([0.0, -0.132, 0.043], 0.020, 0.026),
            ([0.0, -0.168, 0.054], 0.022, 0.029),
            ([0.0, -0.184, 0.058], 0.018, 0.022),
        ],
        16,
        black,
    );

    // 5) Smooth curved trigger guard loop.
    push_tube_path(
        &mut v,
        &[
            ([0.0, -0.024, -0.112], 0.007, 0.008),
            ([0.0, -0.068, -0.110], 0.007, 0.008),
            ([0.0, -0.106, -0.096], 0.007, 0.008),
            ([0.0, -0.120, -0.060], 0.007, 0.008),
            ([0.0, -0.118, -0.012], 0.007, 0.008),
            ([0.0, -0.112, 0.022], 0.008, 0.009),
        ],
        10,
        dark,
    );

    // 6) Sculpted curved red trigger blade (slides +Z on pull in GunVS).
    push_tube_path(
        &mut v,
        &[
            ([0.0, -0.028, -0.042], 0.0075, 0.009),
            ([0.0, -0.056, -0.054], 0.0075, 0.010),
            ([0.0, -0.088, -0.062], 0.0070, 0.009),
            ([0.0, -0.102, -0.058], 0.0055, 0.007),
        ],
        10,
        red,
    );

    // 7) Swivel brass hose fitting + curved flexible high-pressure rubber hose hanging from grip base.
    push_tube_path(
        &mut v,
        &[
            ([0.0, -0.180, 0.056], 0.013, 0.013),
            ([0.0, -0.205, 0.062], 0.012, 0.012),
        ],
        12,
        brass,
    );
    push_tube_path(
        &mut v,
        &[
            ([0.0, -0.202, 0.061], 0.0105, 0.0105),
            ([0.0, -0.245, 0.066], 0.0100, 0.0100),
            ([0.0, -0.295, 0.058], 0.0100, 0.0100),
            ([0.0, -0.355, 0.036], 0.0100, 0.0100),
            ([0.0, -0.420, 0.005], 0.0100, 0.0100),
        ],
        12,
        black,
    );

    // 8) Polished stainless steel lance barrel (20-sided smooth chrome cylinder).
    push_loft_z(
        &mut v,
        &[
            ([0.0, 0.004, -0.300], 0.0092, 0.0092, 1.0),
            ([0.0, 0.004, -0.680], 0.0086, 0.0086, 1.0),
        ],
        20,
        chrome,
        false,
        false,
    );

    // 9) Ergonomic ribbed black heat-shield grip sleeve on the mid-lance.
    push_loft_z(
        &mut v,
        &[
            ([0.0, 0.004, -0.330], 0.0096, 0.0096, 1.0),
            ([0.0, 0.004, -0.345], 0.0140, 0.0140, 1.0),
            ([0.0, 0.004, -0.475], 0.0135, 0.0135, 1.0),
            ([0.0, 0.004, -0.495], 0.0094, 0.0094, 1.0),
        ],
        18,
        black,
        false,
        false,
    );
    // Accent yellow band on lance sleeve.
    push_loft_z(
        &mut v,
        &[
            ([0.0, 0.004, -0.445], 0.0144, 0.0144, 1.0),
            ([0.0, 0.004, -0.462], 0.0144, 0.0144, 1.0),
        ],
        18,
        yellow,
        true,
        true,
    );

    // 10) Vario Power fan-jet nozzle head (contoured black body + yellow pressure ring + brass fan tip at z = -0.80).
    push_loft_z(
        &mut v,
        &[
            ([0.0, 0.004, -0.665], 0.0092, 0.0092, 1.0),
            ([0.0, 0.004, -0.690], 0.0155, 0.0155, 1.0),
            ([0.0, 0.004, -0.742], 0.0172, 0.0172, 1.0),
            ([0.0, 0.004, -0.752], 0.0145, 0.0145, 1.0),
        ],
        20,
        black,
        false,
        true,
    );
    push_loft_z(
        &mut v,
        &[
            ([0.0, 0.004, -0.750], 0.0152, 0.0152, 1.0),
            ([0.0, 0.004, -0.774], 0.0132, 0.0132, 1.0),
            ([0.0, 0.004, -0.785], 0.0095, 0.0095, 1.0),
        ],
        18,
        yellow,
        false,
        true,
    );
    push_loft_z(
        &mut v,
        &[
            ([0.0, 0.004, -0.783], 0.0072, 0.0072, 1.0),
            ([0.0, 0.004, -0.802], 0.0052, 0.0038, 0.85),
        ],
        14,
        brass,
        false,
        true,
    );

    // 11) Attachable Snow-Foam Soap Cannon Canister hanging beneath the nozzle (`col.a += 2.0` so GunVS hides it cleanly in Water mode).
    let soap_cap = [0.10, 0.11, 0.13, 2.28];      // matte black threaded bottle collar
    let soap_dial = [0.96, 0.76, 0.04, 2.56];     // yellow foam-mix dial on top of nozzle
    let soap_bottle = [0.84, 0.93, 0.99, 2.62];   // frosty translucent-look white-blue snow-foam bottle
    let soap_liquid = [0.22, 0.74, 0.98, 2.52];   // vibrant blue detergent stripe around mid-bottle
    // Top foam-mix dial on the nozzle block.
    push_tube_path(
        &mut v,
        &[
            ([0.0, 0.015, -0.720], 0.011, 0.011),
            ([0.0, 0.032, -0.720], 0.012, 0.012),
            ([0.0, 0.036, -0.720], 0.008, 0.008),
        ],
        14,
        soap_dial,
    );
    // Threaded black neck dropping from under the nozzle head.
    push_tube_path(
        &mut v,
        &[
            ([0.0, -0.008, -0.718], 0.015, 0.015),
            ([0.0, -0.034, -0.718], 0.018, 0.018),
            ([0.0, -0.042, -0.718], 0.020, 0.020),
        ],
        16,
        soap_cap,
    );
    // Sculpted rounded snow-foam detergent bottle (upper shoulder -> blue detergent belly -> rounded bottom).
    push_tube_path(
        &mut v,
        &[
            ([0.0, -0.040, -0.718], 0.019, 0.019),
            ([0.0, -0.056, -0.718], 0.036, 0.036),
            ([0.0, -0.078, -0.718], 0.040, 0.040),
        ],
        18,
        soap_bottle,
    );
    push_tube_path(
        &mut v,
        &[
            ([0.0, -0.076, -0.718], 0.0405, 0.0405),
            ([0.0, -0.126, -0.718], 0.0395, 0.0395),
            ([0.0, -0.144, -0.718], 0.0330, 0.0330),
            ([0.0, -0.150, -0.718], 0.0050, 0.0050),
        ],
        18,
        soap_liquid,
    );

    v
}

struct GunDepth {
    width: u32,
    height: u32,
    _tex: ID3D11Texture2D,
    dsv: ID3D11DepthStencilView,
}

struct WapRenderer {
    device: ID3D11Device,
    gun_vs: ID3D11VertexShader,
    gun_ps: ID3D11PixelShader,
    gun_layout: ID3D11InputLayout,
    gun_vb: ID3D11Buffer,
    gun_verts: u32,
    gun_cb: ID3D11Buffer,
    gun_depth: Option<GunDepth>,
    ds_less: ID3D11DepthStencilState,
    rs_back: ID3D11RasterizerState,
    jet_vs: ID3D11VertexShader,
    jet_ps: ID3D11PixelShader,
    drop_vs: ID3D11VertexShader,
    drop_ps: ID3D11PixelShader,
    jet_cb: ID3D11Buffer,
    hud_vs: ID3D11VertexShader,
    hud_ps: ID3D11PixelShader,
    hud_cb: ID3D11Buffer,
    probe_vs: ID3D11VertexShader,
    probe_ps: ID3D11PixelShader,
    probe_cb: ID3D11Buffer,
    probe_rt_tex: ID3D11Texture2D,
    probe_rtv: ID3D11RenderTargetView,
    probe_staging: ID3D11Texture2D,
    probe_pending: bool,
    last_center_depth: f32,
    blend_alpha: ID3D11BlendState,
    blend_opaque: ID3D11BlendState,
    ds_off: ID3D11DepthStencilState,
    rs_none: ID3D11RasterizerState,
    ctx_state: Option<ID3DDeviceContextState>,
    started: Instant,
    last_tick: Instant,
    trigger_smooth: f32,
    droplets: Vec<Droplet>,
    rng: u32,
}

// SAFETY: accessed only on the game's D3D11 render thread under `RENDERER` mutex.
unsafe impl Send for WapRenderer {}

static RENDERER: LazyLock<Mutex<Option<Result<WapRenderer, ()>>>> = LazyLock::new(|| Mutex::new(None));

impl WapRenderer {
    fn new(device: &ID3D11Device) -> Result<Self, String> {
        let gun_vs_b = compile_shader(GUN_SHADER_SRC, s!("GunVS"), s!("vs_4_0"))?;
        let gun_ps_b = compile_shader(GUN_SHADER_SRC, s!("GunPS"), s!("ps_4_0"))?;
        let jet_vs_b = compile_shader(JET_SHADER_SRC, s!("JetVS"), s!("vs_4_0"))?;
        let jet_ps_b = compile_shader(JET_SHADER_SRC, s!("JetPS"), s!("ps_4_0"))?;
        let drop_vs_b = compile_shader(JET_SHADER_SRC, s!("DropVS"), s!("vs_4_0"))?;
        let drop_ps_b = compile_shader(JET_SHADER_SRC, s!("DropPS"), s!("ps_4_0"))?;
        let hud_vs_b = compile_shader(HUD_SHADER_SRC, s!("HudVS"), s!("vs_4_0"))?;
        let hud_ps_b = compile_shader(HUD_SHADER_SRC, s!("HudPS"), s!("ps_4_0"))?;
        let probe_vs_b = compile_shader(PROBE_SHADER_SRC, s!("ProbeVS"), s!("vs_4_0"))?;
        let probe_ps_b = compile_shader(PROBE_SHADER_SRC, s!("ProbePS"), s!("ps_4_0"))?;

        // SAFETY: live D3D11 device and valid compiled HLSL bytecode blobs.
        unsafe {
            let make_vs = |b: &ID3DBlob| -> Result<ID3D11VertexShader, String> {
                let mut vs = None;
                device
                    .CreateVertexShader(
                        std::slice::from_raw_parts(b.GetBufferPointer() as *const u8, b.GetBufferSize()),
                        None,
                        Some(&mut vs),
                    )
                    .map_err(|e| format!("VS: {e}"))?;
                vs.ok_or_else(|| "VS null".into())
            };
            let make_ps = |b: &ID3DBlob| -> Result<ID3D11PixelShader, String> {
                let mut ps = None;
                device
                    .CreatePixelShader(
                        std::slice::from_raw_parts(b.GetBufferPointer() as *const u8, b.GetBufferSize()),
                        None,
                        Some(&mut ps),
                    )
                    .map_err(|e| format!("PS: {e}"))?;
                ps.ok_or_else(|| "PS null".into())
            };
            let make_cb = |size: usize| -> Result<ID3D11Buffer, String> {
                let desc = D3D11_BUFFER_DESC {
                    ByteWidth: ((size + 15) & !15) as u32,
                    Usage: D3D11_USAGE_DYNAMIC,
                    BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32,
                    CPUAccessFlags: D3D11_CPU_ACCESS_WRITE.0 as u32,
                    ..Default::default()
                };
                let mut cb = None;
                device.CreateBuffer(&desc, None, Some(&mut cb)).map_err(|e| format!("CB: {e}"))?;
                cb.ok_or_else(|| "CB null".into())
            };

            let gun_vs = make_vs(&gun_vs_b)?;
            let gun_ps = make_ps(&gun_ps_b)?;
            let jet_vs = make_vs(&jet_vs_b)?;
            let jet_ps = make_ps(&jet_ps_b)?;
            let drop_vs = make_vs(&drop_vs_b)?;
            let drop_ps = make_ps(&drop_ps_b)?;
            let hud_vs = make_vs(&hud_vs_b)?;
            let hud_ps = make_ps(&hud_ps_b)?;
            let probe_vs = make_vs(&probe_vs_b)?;
            let probe_ps = make_ps(&probe_ps_b)?;

            let layout_desc = [
                D3D11_INPUT_ELEMENT_DESC {
                    SemanticName: s!("POSITION"),
                    SemanticIndex: 0,
                    Format: DXGI_FORMAT_R32G32B32_FLOAT,
                    InputSlot: 0,
                    AlignedByteOffset: 0,
                    InputSlotClass: D3D11_INPUT_PER_VERTEX_DATA,
                    InstanceDataStepRate: 0,
                },
                D3D11_INPUT_ELEMENT_DESC {
                    SemanticName: s!("NORMAL"),
                    SemanticIndex: 0,
                    Format: DXGI_FORMAT_R32G32B32_FLOAT,
                    InputSlot: 0,
                    AlignedByteOffset: 12,
                    InputSlotClass: D3D11_INPUT_PER_VERTEX_DATA,
                    InstanceDataStepRate: 0,
                },
                D3D11_INPUT_ELEMENT_DESC {
                    SemanticName: s!("COLOR"),
                    SemanticIndex: 0,
                    Format: DXGI_FORMAT_R32G32B32A32_FLOAT,
                    InputSlot: 0,
                    AlignedByteOffset: 24,
                    InputSlotClass: D3D11_INPUT_PER_VERTEX_DATA,
                    InstanceDataStepRate: 0,
                },
            ];
            let mut gun_layout = None;
            device
                .CreateInputLayout(
                    &layout_desc,
                    std::slice::from_raw_parts(gun_vs_b.GetBufferPointer() as *const u8, gun_vs_b.GetBufferSize()),
                    Some(&mut gun_layout),
                )
                .map_err(|e| format!("Layout: {e}"))?;
            let gun_layout = gun_layout.ok_or("Layout null")?;

            let mesh = build_wap_gun_mesh();
            let vb_desc = D3D11_BUFFER_DESC {
                ByteWidth: std::mem::size_of_val(mesh.as_slice()) as u32,
                Usage: D3D11_USAGE_IMMUTABLE,
                BindFlags: D3D11_BIND_VERTEX_BUFFER.0 as u32,
                ..Default::default()
            };
            let vb_init = D3D11_SUBRESOURCE_DATA { pSysMem: mesh.as_ptr() as *const c_void, ..Default::default() };
            let mut gun_vb = None;
            device.CreateBuffer(&vb_desc, Some(&vb_init), Some(&mut gun_vb)).map_err(|e| format!("VB: {e}"))?;
            let gun_vb = gun_vb.ok_or("VB null")?;

            let gun_cb = make_cb(std::mem::size_of::<GunCB>())?;
            let jet_cb = make_cb(std::mem::size_of::<JetCB>())?;
            let hud_cb = make_cb(std::mem::size_of::<HudCB>())?;
            let probe_cb = make_cb(std::mem::size_of::<ProbeCB>())?;

            let p_rt_desc = D3D11_TEXTURE2D_DESC {
                Width: 1,
                Height: 1,
                MipLevels: 1,
                ArraySize: 1,
                Format: DXGI_FORMAT_R32_FLOAT,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                Usage: D3D11_USAGE_DEFAULT,
                BindFlags: (D3D11_BIND_RENDER_TARGET | D3D11_BIND_SHADER_RESOURCE).0 as u32,
                ..Default::default()
            };
            let mut probe_rt_tex = None;
            device.CreateTexture2D(&p_rt_desc, None, Some(&mut probe_rt_tex)).map_err(|e| format!("PRT: {e}"))?;
            let probe_rt_tex = probe_rt_tex.ok_or("PRT null")?;
            let mut probe_rtv = None;
            device.CreateRenderTargetView(&probe_rt_tex, None, Some(&mut probe_rtv)).map_err(|e| format!("PRTV: {e}"))?;
            let probe_rtv = probe_rtv.ok_or("PRTV null")?;
            let p_stg_desc = D3D11_TEXTURE2D_DESC {
                Usage: D3D11_USAGE_STAGING,
                BindFlags: 0,
                CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
                ..p_rt_desc
            };
            let mut probe_staging = None;
            device.CreateTexture2D(&p_stg_desc, None, Some(&mut probe_staging)).map_err(|e| format!("PSTG: {e}"))?;
            let probe_staging = probe_staging.ok_or("PSTG null")?;

            let mut al = D3D11_BLEND_DESC::default();
            al.RenderTarget[0] = D3D11_RENDER_TARGET_BLEND_DESC {
                BlendEnable: true.into(),
                SrcBlend: D3D11_BLEND_SRC_ALPHA,
                DestBlend: D3D11_BLEND_INV_SRC_ALPHA,
                BlendOp: D3D11_BLEND_OP_ADD,
                SrcBlendAlpha: D3D11_BLEND_ONE,
                DestBlendAlpha: D3D11_BLEND_INV_SRC_ALPHA,
                BlendOpAlpha: D3D11_BLEND_OP_ADD,
                RenderTargetWriteMask: D3D11_COLOR_WRITE_ENABLE_ALL.0 as u8,
            };
            let mut blend_alpha = None;
            device.CreateBlendState(&al, Some(&mut blend_alpha)).map_err(|e| format!("BA: {e}"))?;
            let blend_alpha = blend_alpha.ok_or("BA null")?;

            let mut op = D3D11_BLEND_DESC::default();
            op.RenderTarget[0] = D3D11_RENDER_TARGET_BLEND_DESC {
                BlendEnable: false.into(),
                RenderTargetWriteMask: D3D11_COLOR_WRITE_ENABLE_ALL.0 as u8,
                ..Default::default()
            };
            let mut blend_opaque = None;
            device.CreateBlendState(&op, Some(&mut blend_opaque)).map_err(|e| format!("BO: {e}"))?;
            let blend_opaque = blend_opaque.ok_or("BO null")?;

            let ds_less_desc = D3D11_DEPTH_STENCIL_DESC {
                DepthEnable: true.into(),
                DepthWriteMask: D3D11_DEPTH_WRITE_MASK_ALL,
                DepthFunc: D3D11_COMPARISON_LESS_EQUAL,
                ..Default::default()
            };
            let mut ds_less = None;
            device.CreateDepthStencilState(&ds_less_desc, Some(&mut ds_less)).map_err(|e| format!("DSL: {e}"))?;
            let ds_less = ds_less.ok_or("DSL null")?;

            let ds_off_desc = D3D11_DEPTH_STENCIL_DESC {
                DepthEnable: false.into(),
                DepthWriteMask: D3D11_DEPTH_WRITE_MASK_ZERO,
                ..Default::default()
            };
            let mut ds_off = None;
            device.CreateDepthStencilState(&ds_off_desc, Some(&mut ds_off)).map_err(|e| format!("DSO: {e}"))?;
            let ds_off = ds_off.ok_or("DSO null")?;

            let rs_back_desc = D3D11_RASTERIZER_DESC {
                FillMode: D3D11_FILL_SOLID,
                CullMode: D3D11_CULL_NONE,
                FrontCounterClockwise: true.into(),
                DepthClipEnable: true.into(),
                ..Default::default()
            };
            let mut rs_back = None;
            device.CreateRasterizerState(&rs_back_desc, Some(&mut rs_back)).map_err(|e| format!("RSB: {e}"))?;
            let rs_back = rs_back.ok_or("RSB null")?;

            let rs_none_desc = D3D11_RASTERIZER_DESC {
                FillMode: D3D11_FILL_SOLID,
                CullMode: D3D11_CULL_NONE,
                DepthClipEnable: false.into(),
                ..Default::default()
            };
            let mut rs_none = None;
            device.CreateRasterizerState(&rs_none_desc, Some(&mut rs_none)).map_err(|e| format!("RSN: {e}"))?;
            let rs_none = rs_none.ok_or("RSN null")?;

            let flags = if device.GetCreationFlags() & D3D11_CREATE_DEVICE_SINGLETHREADED.0 != 0 { 1 } else { 0 };
            let ctx_state = device.cast::<ID3D11Device1>().ok().and_then(|d1| {
                let mut st = None;
                let levels = [device.GetFeatureLevel()];
                let _ = d1.CreateDeviceContextState(
                    flags,
                    &levels,
                    D3D11_SDK_VERSION,
                    &ID3D11Device::IID,
                    None,
                    Some(&mut st),
                );
                st
            });

            let now = Instant::now();
            log!("wash_mode: sculpted 1st-person WAP D3D11 renderer ready ({} verts)", mesh.len());
            Ok(Self {
                device: device.clone(),
                gun_vs,
                gun_ps,
                gun_layout,
                gun_vb,
                gun_verts: mesh.len() as u32,
                gun_cb,
                gun_depth: None,
                ds_less,
                rs_back,
                jet_vs,
                jet_ps,
                drop_vs,
                drop_ps,
                jet_cb,
                hud_vs,
                hud_ps,
                hud_cb,
                probe_vs,
                probe_ps,
                probe_cb,
                probe_rt_tex,
                probe_rtv,
                probe_staging,
                probe_pending: false,
                last_center_depth: 0.0,
                blend_alpha,
                blend_opaque,
                ds_off,
                rs_none,
                ctx_state,
                started: now,
                last_tick: now,
                trigger_smooth: 0.0,
                droplets: Vec::with_capacity(MAX_DROPLETS),
                rng: 0x3a7f_19c5,
            })
        }
    }

    fn rand01(&mut self) -> f32 {
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng = x;
        (x as f32) * (1.0 / u32::MAX as f32)
    }

    fn ensure_gun_depth(&mut self, width: u32, height: u32) -> Option<ID3D11DepthStencilView> {
        let matches = self.gun_depth.as_ref().is_some_and(|d| d.width == width && d.height == height);
        if !matches {
            // SAFETY: live device creating a same-size D32_FLOAT depth buffer for the 3D WAP viewmodel.
            unsafe {
                let desc = D3D11_TEXTURE2D_DESC {
                    Width: width,
                    Height: height,
                    MipLevels: 1,
                    ArraySize: 1,
                    Format: DXGI_FORMAT_D32_FLOAT,
                    SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                    Usage: D3D11_USAGE_DEFAULT,
                    BindFlags: D3D11_BIND_DEPTH_STENCIL.0 as u32,
                    ..Default::default()
                };
                let mut tex = None;
                if self.device.CreateTexture2D(&desc, None, Some(&mut tex)).is_err() {
                    self.gun_depth = None;
                    return None;
                }
                let tex = tex?;
                let mut dsv = None;
                if self.device.CreateDepthStencilView(&tex, None, Some(&mut dsv)).is_err() {
                    self.gun_depth = None;
                    return None;
                }
                let dsv = dsv?;
                self.gun_depth = Some(GunDepth { width, height, _tex: tex, dsv });
            }
        }
        self.gun_depth.as_ref().map(|d| d.dsv.clone())
    }

    unsafe fn poll_probe(&mut self, context: &ID3D11DeviceContext) {
        if !self.probe_pending {
            return;
        }
        // SAFETY: staging texture is 1×1 R32_FLOAT with CPU_ACCESS_READ.
        unsafe {
            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            if context
                .Map(&self.probe_staging, 0, D3D11_MAP_READ, D3D11_MAP_FLAG_DO_NOT_WAIT.0 as u32, Some(&mut mapped))
                .is_ok()
            {
                let d = *(mapped.pData as *const f32);
                context.Unmap(&self.probe_staging, 0);
                if d.is_finite() {
                    self.last_center_depth = d;
                }
                self.probe_pending = false;
            }
        }
    }

    fn step_droplets(
        &mut self,
        dt: f32,
        nozzle_view: [f32; 3],
        hit_view: [f32; 3],
        spraying: bool,
        hit_surface: bool,
        soap_mode: bool,
    ) {
        let mut i = 0;
        while i < self.droplets.len() {
            let d = &mut self.droplets[i];
            d.age += dt;
            if d.age >= d.life {
                self.droplets.swap_remove(i);
                continue;
            }
            match d.kind {
                1 => {
                    // Realistic pressurized water mist / fog: drifts outward, rises gently, and expands into soft vapor.
                    d.vel[1] += 0.48 * dt;
                    d.vel[0] *= (-2.8 * dt).exp();
                    d.vel[1] *= (-2.2 * dt).exp();
                    d.vel[2] *= (-2.8 * dt).exp();
                    d.radius += 0.58 * dt;
                }
                2 => {
                    // Creamy snow-foam puffs & soap flakes: float lightly and drift down slowly.
                    d.vel[1] -= 1.45 * dt;
                    d.vel[0] *= (-3.2 * dt).exp();
                    d.vel[1] *= (-2.4 * dt).exp();
                    d.vel[2] *= (-3.2 * dt).exp();
                    d.radius += 0.16 * dt;
                }
                _ => {
                    // Crisp splashing water droplets arc outward rapidly and drop under real gravity.
                    d.vel[1] -= 7.8 * dt;
                    d.vel[0] *= (-1.8 * dt).exp();
                    d.vel[2] *= (-1.8 * dt).exp();
                }
            }
            d.pos[0] += d.vel[0] * dt;
            d.pos[1] += d.vel[1] * dt;
            d.pos[2] += d.vel[2] * dt;
            i += 1;
        }
        if spraying {
            // 1) Continuous mid-stream aerated mist halo along the jet (even in open air, like a real WAP!).
            let stream_puffs = ((dt * 55.0).round() as usize).clamp(1, 3);
            for _ in 0..stream_puffs {
                if self.droplets.len() >= MAX_DROPLETS {
                    break;
                }
                let along = 0.35 + self.rand01() * 0.62;
                let seed = self.rand01();
                let jx = (self.rand01() - 0.5) * 0.12;
                let jy = (self.rand01() - 0.5) * 0.10;
                let vx = (self.rand01() - 0.5) * 0.55;
                let vy = 0.12 + self.rand01() * 0.38;
                let vz = (self.rand01() - 0.5) * 0.35;
                let pos = [
                    nozzle_view[0] + (hit_view[0] - nozzle_view[0]) * along + jx,
                    nozzle_view[1] + (hit_view[1] - nozzle_view[1]) * along + jy,
                    nozzle_view[2] + (hit_view[2] - nozzle_view[2]) * along,
                ];
                let life = 0.24 + self.rand01() * 0.22;
                let radius = if soap_mode { 0.055 + self.rand01() * 0.055 } else { 0.090 + self.rand01() * 0.075 };
                self.droplets.push(Droplet {
                    pos,
                    vel: [vx, vy, vz],
                    age: 0.0,
                    life,
                    radius,
                    seed,
                    kind: if soap_mode { 2 } else { 1 },
                });
            }

            // 2) Rich impact mist plume + splashing droplets (or creamy snow-foam burst in soap mode).
            if hit_surface {
                let to_spawn = ((dt * 240.0).round() as usize).clamp(3, 9);
                for _ in 0..to_spawn {
                    if self.droplets.len() >= MAX_DROPLETS {
                        break;
                    }
                    let ang = self.rand01() * std::f32::consts::TAU;
                    let seed = self.rand01();
                    let jx = (self.rand01() - 0.5) * 0.10;
                    let jy = (self.rand01() - 0.5) * 0.10;
                    let (kind, spd, vy_bias, vz, life, radius) = if soap_mode {
                        (
                            2u8,
                            0.45 + self.rand01() * 1.15,
                            0.25 + self.rand01() * 0.45,
                            0.22 + self.rand01() * 0.55,
                            0.28 + self.rand01() * 0.30,
                            0.045 + self.rand01() * 0.065,
                        )
                    } else if self.rand01() < 0.54 {
                        // Dense, realistic vapor mist billowing off the impacted panel!
                        (
                            1u8,
                            0.45 + self.rand01() * 1.05,
                            0.24 + self.rand01() * 0.35,
                            0.30 + self.rand01() * 0.70,
                            0.34 + self.rand01() * 0.34,
                            0.115 + self.rand01() * 0.095,
                        )
                    } else {
                        (
                            0u8,
                            1.40 + self.rand01() * 2.40,
                            0.75 + self.rand01() * 0.85,
                            0.55 + self.rand01() * 1.15,
                            0.20 + self.rand01() * 0.26,
                            0.011 + self.rand01() * 0.014,
                        )
                    };
                    self.droplets.push(Droplet {
                        pos: [hit_view[0] + jx, hit_view[1] + jy, hit_view[2] + 0.08],
                        vel: [ang.cos() * spd, ang.sin() * spd * 0.78 + vy_bias, vz],
                        age: 0.0,
                        life,
                        radius,
                        seed,
                        kind,
                    });
                }
            }
        }
    }
}

fn perspective_rh(fov_y_rad: f32, aspect: f32, near: f32, far: f32) -> M4 {
    let f = 1.0 / (fov_y_rad * 0.5).tan();
    let inv = 1.0 / (near - far);
    [
        [f / aspect.max(0.1), 0.0, 0.0, 0.0],
        [0.0, f, 0.0, 0.0],
        [0.0, 0.0, far * inv, (far * near) * inv],
        [0.0, 0.0, -1.0, 0.0],
    ]
}

fn mat_mul(a: &M4, b: &M4) -> M4 {
    std::array::from_fn(|r| std::array::from_fn(|c| (0..4).map(|k| a[r][k] * b[k][c]).sum()))
}

fn gun_model_view(t: f32, trigger: f32, spraying: bool) -> (M4, [f32; 3]) {
    let breathe_y = (t * 2.1).sin() * 0.004;
    let breathe_x = (t * 1.3).cos() * 0.003;
    let vib_x = if spraying { (t * 53.0).sin() * 0.0020 } else { 0.0 };
    let vib_y = if spraying { (t * 47.0).cos() * 0.0022 } else { 0.0 };
    let recoil_z = trigger * 0.020;

    let tx = 0.225 + breathe_x + vib_x;
    let ty = -0.195 + breathe_y + vib_y;
    let tz = -0.265 + recoil_z;

    let yaw = 0.140f32;
    let pitch = 0.090 + trigger * 0.024;
    let (cy, sy) = (yaw.cos(), yaw.sin());
    let (cp, sp) = (pitch.cos(), pitch.sin());

    let mv: M4 = [
        [cy, sy * sp, sy * cp, tx],
        [0.0, cp, -sp, ty],
        [-sy, cy * sp, cy * cp, tz],
        [0.0, 0.0, 0.0, 1.0],
    ];
    let (lx, ly, lz) = (0.0f32, 0.004f32, -0.805f32);
    let nozzle_view = [
        mv[0][0] * lx + mv[0][1] * ly + mv[0][2] * lz + mv[0][3],
        mv[1][0] * lx + mv[1][1] * ly + mv[1][2] * lz + mv[1][3],
        mv[2][0] * lx + mv[2][1] * ly + mv[2][2] * lz + mv[2][3],
    ];
    (mv, nozzle_view)
}

/// Renders the sculpted 1st-person WAP pressure washer, volumetric water jet, dual-layer impact splash,
/// and wash HUD, scrubbing EVERY overlapping vehicle unit (`truck` + `trailer`) where the jet hits.
///
/// # Safety
/// Must be called on the game's render thread inside `Present` with a live `IDXGISwapChain`.
pub unsafe fn render_on_present(swapchain: &IDXGISwapChain, frame: &WapRenderFrame<'_>) {
    if !is_active() || frame.depth_w == 0 || frame.depth_h == 0 {
        return;
    }
    let Some(inv_proj) = invert_m4(&frame.proj) else { return };

    // SAFETY: live swapchain on render thread inside Present.
    unsafe {
        let Ok(device) = swapchain.GetDevice::<ID3D11Device>() else { return };
        let Ok(context) = device.GetImmediateContext() else { return };
        let Ok(backbuffer) = swapchain.GetBuffer::<ID3D11Texture2D>(0) else { return };
        let mut bb_desc = D3D11_TEXTURE2D_DESC::default();
        backbuffer.GetDesc(&mut bb_desc);
        if bb_desc.Width == 0 || bb_desc.Height == 0 {
            return;
        }
        let mut rtv: Option<ID3D11RenderTargetView> = None;
        if device.CreateRenderTargetView(&backbuffer, None, Some(&mut rtv)).is_err() {
            return;
        }
        let Some(rtv) = rtv else { return };

        let mut guard = RENDERER.lock().unwrap_or_else(|e| e.into_inner());
        if matches!(&*guard, Some(Ok(r)) if r.device != device) {
            *guard = None;
        }
        if guard.is_none() {
            *guard = Some(WapRenderer::new(&device).map_err(|e| {
                log!("wash_mode: failed to init WAP D3D11 renderer: {e}");
            }));
        }
        let Some(Ok(r)) = guard.as_mut() else { return };
        let Some(gun_dsv) = r.ensure_gun_depth(bb_desc.Width, bb_desc.Height) else { return };

        let now = Instant::now();
        let dt = now.duration_since(r.last_tick).as_secs_f32().clamp(0.001, 0.05);
        r.last_tick = now;
        let time = now.duration_since(r.started).as_secs_f32();

        r.poll_probe(&context);

        let spraying = is_spraying();
        let target_trig = if spraying { 1.0 } else { 0.0 };
        r.trigger_smooth += (target_trig - r.trigger_smooth) * (16.0 * dt).min(1.0);

        let raw_d = r.last_center_depth;
        let z_span = (frame.z_max - frame.z_min).abs().max(1e-5);
        let mut hit_dist = MAX_REACH;
        let mut hit_surface = false;
        if raw_d > frame.z_min + 1e-6 {
            let ndc_z = (raw_d - frame.z_min) / z_span;
            let vw = inv_proj[3][2] * ndc_z + inv_proj[3][3];
            if vw.abs() > 1e-6 {
                let vz = (inv_proj[2][2] * ndc_z + inv_proj[2][3]) / vw;
                let dist = -vz;
                if dist.is_finite() && dist > 0.35 && dist <= MAX_REACH {
                    hit_dist = dist;
                    hit_surface = true;
                }
            }
        }
        let hit_view = [0.0f32, 0.0f32, -hit_dist];

        // Collect ALL vehicle units containing the aimed impact point (never `break` on unit 0 so fifth-wheel /
        // rear tractor axles / trailer front wash BOTH units seamlessly even after the tractor hits 100%!).
        let mut aimed_units: [(bool, [f32; 3]); MAX_UNITS] = [(false, [0.0; 3]); MAX_UNITS];
        let mut any_aimed = false;
        if hit_surface {
            for (u, info) in frame.units.iter().enumerate() {
                let Some(info) = info else { continue };
                let Some(inv_mv) = invert_m4(&info.mv) else { continue };
                let cx = inv_mv[0][0] * hit_view[0] + inv_mv[0][1] * hit_view[1] + inv_mv[0][2] * hit_view[2] + inv_mv[0][3];
                let cy = inv_mv[1][0] * hit_view[0] + inv_mv[1][1] * hit_view[1] + inv_mv[1][2] * hit_view[2] + inv_mv[1][3];
                let cz = inv_mv[2][0] * hit_view[0] + inv_mv[2][1] * hit_view[1] + inv_mv[2][2] * hit_view[2] + inv_mv[2][3];
                let pad = 0.45f32;
                if cx >= info.bounds[0] - pad
                    && cx <= info.bounds[1] + pad
                    && cy >= info.ground_y - 0.25
                    && cy <= info.ground_y + 3.85
                    && cz >= info.bounds[2] - pad
                    && cz <= info.bounds[3] + pad
                {
                    let u_coord = ((cx - info.bounds[0]) / (info.bounds[1] - info.bounds[0]).max(0.1)).clamp(0.0, 1.0);
                    let v_coord = ((cy - info.ground_y) / 3.6).clamp(0.0, 1.0);
                    let w_coord = ((cz - info.bounds[2]) / (info.bounds[3] - info.bounds[2]).max(0.1)).clamp(0.0, 1.0);
                    aimed_units[u] = (true, [u_coord, v_coord, w_coord]);
                    any_aimed = true;
                }
            }
        }

        let soap_mode = is_soap_mode();
        let hitting_veh = spraying && any_aimed;
        HITTING_VEHICLE.store(hitting_veh, Ordering::Release);
        if spraying && any_aimed {
            for (u, (hit, uvw)) in aimed_units.iter().enumerate() {
                if *hit {
                    crate::dirt::spray_at(u, *uvw, dt, soap_mode);
                }
            }
        }

        let (gun_mv, nozzle_view) = gun_model_view(time, r.trigger_smooth, spraying);
        r.step_droplets(dt, nozzle_view, hit_view, spraying, hit_surface, soap_mode);
        let gun_proj = perspective_rh(52.0f32.to_radians(), bb_desc.Width as f32 / bb_desc.Height as f32, 0.04, 4.0);
        let gun_mvp = mat_mul(&gun_proj, &gun_mv);

        let ctx1 = context.cast::<ID3D11DeviceContext1>().ok();
        let mut prev_state: Option<ID3DDeviceContextState> = None;
        if let (Some(c1), Some(st)) = (&ctx1, &r.ctx_state) {
            c1.SwapDeviceContextState(st, Some(&mut prev_state));
        }

        // 0) Dispatch next 1×1 center-depth probe.
        if !r.probe_pending {
            let pdata = ProbeCB { px: [frame.depth_w / 2, frame.depth_h / 2, 0, 0] };
            let mut m = D3D11_MAPPED_SUBRESOURCE::default();
            if context.Map(&r.probe_cb, 0, D3D11_MAP_WRITE_DISCARD, 0, Some(&mut m)).is_ok() {
                std::ptr::copy_nonoverlapping(&pdata, m.pData as *mut ProbeCB, 1);
                context.Unmap(&r.probe_cb, 0);
                let vp1 = D3D11_VIEWPORT { Width: 1.0, Height: 1.0, MaxDepth: 1.0, ..Default::default() };
                context.RSSetViewports(Some(&[vp1]));
                context.OMSetRenderTargets(Some(&[Some(r.probe_rtv.clone())]), None);
                context.OMSetBlendState(&r.blend_opaque, None, 0xFFFF_FFFF);
                context.OMSetDepthStencilState(&r.ds_off, 0);
                context.RSSetState(&r.rs_none);
                context.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
                context.IASetInputLayout(None);
                context.VSSetShader(&r.probe_vs, None);
                context.PSSetShader(&r.probe_ps, None);
                context.PSSetConstantBuffers(0, Some(&[Some(r.probe_cb.clone())]));
                context.PSSetShaderResources(0, Some(&[Some(frame.depth_srv.clone())]));
                context.Draw(3, 0);
                context.PSSetShaderResources(0, Some(&[None]));
                context.OMSetRenderTargets(Some(&[None]), None);
                context.CopyResource(&r.probe_staging, &r.probe_rt_tex);
                r.probe_pending = true;
            }
        }

        let vp = D3D11_VIEWPORT {
            TopLeftX: 0.0,
            TopLeftY: 0.0,
            Width: bb_desc.Width as f32,
            Height: bb_desc.Height as f32,
            MinDepth: 0.0,
            MaxDepth: 1.0,
        };
        context.RSSetViewports(Some(&[vp]));

        // 1) Draw volumetric 16-sided water/foam cone + glistening droplets & realistic vapor mist.
        if r.trigger_smooth > 0.02 || !r.droplets.is_empty() {
            let mut drop_pos = [[0.0f32; 4]; MAX_DROPLETS];
            let mut drop_meta = [[0.0f32; 4]; MAX_DROPLETS];
            let d_count = r.droplets.len().min(MAX_DROPLETS);
            for (i, d) in r.droplets.iter().take(d_count).enumerate() {
                let age01 = (d.age / d.life).clamp(0.0, 1.0);
                let fade = (1.0 - age01).powf(1.25) * (age01 * 9.0).min(1.0);
                drop_pos[i] = [d.pos[0], d.pos[1], d.pos[2], d.radius];
                let (kind, alpha, stretch) = match d.kind {
                    1 => (1.0, fade * 0.34, 1.0),
                    2 => (2.0, fade * 0.62, 1.0),
                    _ => {
                        let speed = (d.vel[0] * d.vel[0] + d.vel[1] * d.vel[1]).sqrt();
                        (0.0, fade * 0.74, (1.15 + speed * 0.25).min(2.0))
                    }
                };
                drop_meta[i] = [kind, alpha, d.seed, stretch];
            }
            let jdata = JetCB {
                proj: frame.proj,
                nozzle_view: [nozzle_view[0], nozzle_view[1], nozzle_view[2], time],
                hit_view: [hit_view[0], hit_view[1], hit_view[2], r.trigger_smooth],
                depth_info: [
                    frame.depth_w as f32 / bb_desc.Width as f32,
                    frame.depth_h as f32 / bb_desc.Height as f32,
                    frame.depth_w.saturating_sub(1) as f32,
                    frame.depth_h.saturating_sub(1) as f32,
                ],
                depth_z: [frame.z_min, frame.z_max, frame.proj[2][2], frame.proj[2][3]],
                mode: [if soap_mode { 1.0 } else { 0.0 }, if hitting_veh { 1.0 } else { 0.0 }, 0.0, 0.0],
                drop_pos,
                drop_meta,
            };
            let mut m = D3D11_MAPPED_SUBRESOURCE::default();
            if context.Map(&r.jet_cb, 0, D3D11_MAP_WRITE_DISCARD, 0, Some(&mut m)).is_ok() {
                std::ptr::copy_nonoverlapping(&jdata, m.pData as *mut JetCB, 1);
                context.Unmap(&r.jet_cb, 0);

                context.OMSetRenderTargets(Some(&[Some(rtv.clone())]), None);
                context.OMSetBlendState(&r.blend_alpha, None, 0xFFFF_FFFF);
                context.OMSetDepthStencilState(&r.ds_off, 0);
                context.RSSetState(&r.rs_none);
                context.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
                context.IASetInputLayout(None);
                context.VSSetConstantBuffers(0, Some(&[Some(r.jet_cb.clone())]));
                context.PSSetConstantBuffers(0, Some(&[Some(r.jet_cb.clone())]));
                context.PSSetShaderResources(0, Some(&[Some(frame.depth_srv.clone())]));

                if r.trigger_smooth > 0.02 {
                    context.VSSetShader(&r.jet_vs, None);
                    context.PSSetShader(&r.jet_ps, None);
                    context.Draw(JET_SEGMENTS * 6, 0);
                }
                if d_count > 0 {
                    context.VSSetShader(&r.drop_vs, None);
                    context.PSSetShader(&r.drop_ps, None);
                    context.DrawInstanced(6, d_count as u32, 0, 0);
                }
                context.PSSetShaderResources(0, Some(&[None]));
            }
        }

        // 2) Draw sculpted 3D WAP pressure-washer pistol + stainless steel lance (+ attachable Snow-Foam canister).
        context.ClearDepthStencilView(&gun_dsv, D3D11_CLEAR_DEPTH.0 as u32, 1.0, 0);
        let gdata = GunCB {
            mvp: gun_mvp,
            mv: gun_mv,
            params: [r.trigger_smooth, time, if spraying { 1.0 } else { 0.0 }, if soap_mode { 1.0 } else { 0.0 }],
        };
        let mut m = D3D11_MAPPED_SUBRESOURCE::default();
        if context.Map(&r.gun_cb, 0, D3D11_MAP_WRITE_DISCARD, 0, Some(&mut m)).is_ok() {
            std::ptr::copy_nonoverlapping(&gdata, m.pData as *mut GunCB, 1);
            context.Unmap(&r.gun_cb, 0);

            let stride = std::mem::size_of::<GunVertex>() as u32;
            let offset = 0u32;
            context.OMSetRenderTargets(Some(&[Some(rtv.clone())]), Some(&gun_dsv));
            context.OMSetBlendState(&r.blend_opaque, None, 0xFFFF_FFFF);
            context.OMSetDepthStencilState(&r.ds_less, 0);
            context.RSSetState(&r.rs_back);
            context.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            context.IASetInputLayout(&r.gun_layout);
            context.IASetVertexBuffers(0, 1, Some(&Some(r.gun_vb.clone())), Some(&stride), Some(&offset));
            context.VSSetShader(&r.gun_vs, None);
            context.PSSetShader(&r.gun_ps, None);
            context.VSSetConstantBuffers(0, Some(&[Some(r.gun_cb.clone())]));
            context.PSSetConstantBuffers(0, Some(&[Some(r.gun_cb.clone())]));
            context.Draw(r.gun_verts, 0);
        }

        // 3) Draw crosshair + top-left sleek washing progress pill with Soap/Water mode badge.
        let (truck_clean, trailer_clean) = crate::dirt::wap_clean_progress(frame.trailer_connected);
        let hdata = HudCB {
            screen: [bb_desc.Width as f32, bb_desc.Height as f32, truck_clean, trailer_clean.unwrap_or(-1.0)],
            state: [
                r.trigger_smooth,
                if hitting_veh { 1.0 } else { 0.0 },
                if soap_mode { 1.0 } else { 0.0 },
                if any_aimed { 1.0 } else { 0.0 },
            ],
        };
        let mut m = D3D11_MAPPED_SUBRESOURCE::default();
        if context.Map(&r.hud_cb, 0, D3D11_MAP_WRITE_DISCARD, 0, Some(&mut m)).is_ok() {
            std::ptr::copy_nonoverlapping(&hdata, m.pData as *mut HudCB, 1);
            context.Unmap(&r.hud_cb, 0);

            context.OMSetRenderTargets(Some(&[Some(rtv.clone())]), None);
            context.OMSetBlendState(&r.blend_alpha, None, 0xFFFF_FFFF);
            context.OMSetDepthStencilState(&r.ds_off, 0);
            context.RSSetState(&r.rs_none);
            context.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            context.IASetInputLayout(None);
            context.VSSetShader(&r.hud_vs, None);
            context.PSSetShader(&r.hud_ps, None);
            context.PSSetConstantBuffers(0, Some(&[Some(r.hud_cb.clone())]));
            context.Draw(3, 0);
        }

        context.OMSetRenderTargets(Some(&[None]), None);
        if let (Some(c1), Some(prev)) = (&ctx1, prev_state) {
            c1.SwapDeviceContextState(&prev, None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wap_renderer_compiles_all_shaders_and_mesh_on_warp() {
        use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_WARP;
        use windows::Win32::Graphics::Direct3D11::{D3D11_CREATE_DEVICE_FLAG, D3D11CreateDevice};

        let mesh = build_wap_gun_mesh();
        assert!(mesh.len() > 1500, "sculpted WAP gun mesh should have rich smooth geometry, got {}", mesh.len());

        // SAFETY: self-contained WARP D3D11 test.
        unsafe {
            let mut device = None;
            let mut context = None;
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
            .expect("WARP device");
            let device = device.unwrap();
            let r = WapRenderer::new(&device).expect("all WAP shaders & D3D11 states must compile cleanly");
            assert_eq!(r.gun_verts as usize, mesh.len());
        }
    }
}
