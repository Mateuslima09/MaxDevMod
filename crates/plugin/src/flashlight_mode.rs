//! 1st/3rd-Person Tactical LED Flashlight ("Lanterna") Mode (D3D11 Deferred Spotlight + Sculpted 3D Torch).
//!
//! When on foot in Modo Personagem, pressing `F` equips a sculpted 3D tactical LED flashlight in 1st-person view
//! (and seamlessly keeps shining its real 3D spotlight if the player switches to 3rd-person with `V`):
//! - **Deferred 3D Spotlight Illumination**: reads the game's real hardware G-buffer depth (`SAVED_DEPTH`) and
//!   scene backbuffer (`gSceneColor`) at `Present`, reconstructs exact 3D view-space positions & normals, and casts
//!   a physically attenuated dual-cone tactical LED beam (focused hotspot + reflector corona + wide peripheral spill)
//!   with chroma-preserving linear lighting and a subtle depth-clipped volumetric air beam.
//! - **Three Focus / Color Modes (Right Mouse Button)**:
//!   - `0` Normal (5500K balanced wide inspection beam, ~30 m reach)
//!   - `1` Turbo (6200K intense narrow long-throw tactical beam, ~48 m reach)
//!   - `2` Quente (3200K warm amber beam for rain/fog with low glare, ~28 m reach)
//! - **Sculpted 3D Tactical Flashlight** (1st-person): matte-black anodized aluminum barrel, knurled grip bands,
//!   machined cooling fins, glowing mode/status LED, crenellated strike bezel, parabolic silver reflector, and
//!   luminous LED lens with natural equip raise, breathing sway, walking bob, and button-click animation.

use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, Ordering};
use std::sync::{LazyLock, Mutex};
use std::time::Instant;

use windows::Win32::Graphics::Direct3D::Fxc::D3DCompile;
use windows::Win32::Graphics::Direct3D::{D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST, ID3DBlob};
use windows::Win32::Graphics::Direct3D11::{
    D3D11_BIND_CONSTANT_BUFFER, D3D11_BIND_DEPTH_STENCIL, D3D11_BIND_SHADER_RESOURCE, D3D11_BIND_VERTEX_BUFFER,
    D3D11_BLEND_DESC, D3D11_BUFFER_DESC, D3D11_CLEAR_DEPTH, D3D11_COLOR_WRITE_ENABLE_ALL,
    D3D11_COMPARISON_LESS_EQUAL, D3D11_CPU_ACCESS_WRITE, D3D11_CULL_NONE,
    D3D11_DEPTH_STENCIL_DESC, D3D11_DEPTH_WRITE_MASK_ALL, D3D11_FILL_SOLID, D3D11_INPUT_ELEMENT_DESC,
    D3D11_INPUT_PER_VERTEX_DATA, D3D11_MAP_WRITE_DISCARD, D3D11_MAPPED_SUBRESOURCE, D3D11_RASTERIZER_DESC,
    D3D11_RENDER_TARGET_BLEND_DESC, D3D11_SHADER_RESOURCE_VIEW_DESC,
    D3D11_SHADER_RESOURCE_VIEW_DESC_0, D3D11_SUBRESOURCE_DATA, D3D11_TEX2D_SRV, D3D11_TEXTURE2D_DESC,
    D3D11_USAGE_DEFAULT, D3D11_USAGE_DYNAMIC, D3D11_USAGE_IMMUTABLE, D3D11_VIEWPORT, ID3D11BlendState, ID3D11Buffer,
    ID3D11DepthStencilState, ID3D11DepthStencilView, ID3D11Device, ID3D11DeviceContext,
    ID3D11DeviceContext1, ID3D11InputLayout, ID3D11PixelShader, ID3D11RasterizerState, ID3D11RenderTargetView,
    ID3D11ShaderResourceView, ID3D11Texture2D, ID3D11VertexShader, };
use windows::Win32::Graphics::Direct3D::D3D_SRV_DIMENSION_TEXTURE2D;
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_FORMAT, DXGI_FORMAT_B8G8R8A8_TYPELESS, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_FORMAT_B8G8R8A8_UNORM_SRGB,
    DXGI_FORMAT_D32_FLOAT, DXGI_FORMAT_R8G8B8A8_TYPELESS, DXGI_FORMAT_R8G8B8A8_UNORM,
    DXGI_FORMAT_R8G8B8A8_UNORM_SRGB, DXGI_FORMAT_R10G10B10A2_TYPELESS, DXGI_FORMAT_R10G10B10A2_UNORM,
    DXGI_FORMAT_R16G16B16A16_FLOAT, DXGI_FORMAT_R16G16B16A16_TYPELESS, DXGI_FORMAT_R32G32B32_FLOAT,
    DXGI_FORMAT_R32G32B32A32_FLOAT, DXGI_SAMPLE_DESC,
};
use windows::Win32::Graphics::Dxgi::IDXGISwapChain;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_RBUTTON};
use windows::core::{PCSTR, s};

use crate::dirt_render::{M4, invert_m4};
use crate::log;

/// Active beam profile: `0` = Normal (wide 5500K), `1` = Turbo (long-throw 6200K), `2` = Warm (amber 3200K).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum BeamMode {
    Normal = 0,
    Turbo = 1,
    Warm = 2,
}

impl BeamMode {
    fn from_u8(v: u8) -> Self {
        match v % 3 {
            1 => Self::Turbo,
            2 => Self::Warm,
            _ => Self::Normal,
        }
    }

    fn next(self) -> Self {
        Self::from_u8((self as u8) + 1)
    }

    fn name(self) -> &'static str {
        match self {
            Self::Normal => "Normal (5500K)",
            Self::Turbo => "Turbo (Foco Longo)",
            Self::Warm => "Quente (3200K)",
        }
    }
}

static ACTIVE: AtomicBool = AtomicBool::new(false);
static BEAM_MODE: AtomicU8 = AtomicU8::new(0);
static FIRST_PERSON: AtomicBool = AtomicBool::new(true);
static WAS_RMB: AtomicBool = AtomicBool::new(false);
static WALK_SPEED_BITS: AtomicU32 = AtomicU32::new(0);
static EQUIP_EPOCH: LazyLock<Mutex<Option<Instant>>> = LazyLock::new(|| Mutex::new(None));
static CLICK_EPOCH: LazyLock<Mutex<Option<Instant>>> = LazyLock::new(|| Mutex::new(None));

pub fn is_active() -> bool {
    ACTIVE.load(Ordering::Acquire)
}

pub fn beam_mode() -> BeamMode {
    BeamMode::from_u8(BEAM_MODE.load(Ordering::Acquire))
}

pub fn set_active(on: bool) {
    let prev = ACTIVE.swap(on, Ordering::AcqRel);
    if !on {
        WAS_RMB.store(false, Ordering::Release);
        if prev {
            crate::character::flashlight_click(true);
            log!("flashlight: deactivated");
        }
    } else if !prev {
        WAS_RMB.store(false, Ordering::Release);
        *EQUIP_EPOCH.lock().unwrap_or_else(|e| e.into_inner()) = Some(Instant::now());
        crate::character::flashlight_click(true);
        log!("flashlight: activated ({})", beam_mode().name());
    }
}

/// Polls Right Mouse Button (cycles Normal -> Turbo -> Warm beam focus) and updates movement bob & view mode.
pub fn update_input(can_interact: bool, first_person: bool, walk_speed: f32) {
    FIRST_PERSON.store(first_person, Ordering::Release);
    WALK_SPEED_BITS.store(walk_speed.max(0.0).to_bits(), Ordering::Release);
    if !is_active() || !can_interact {
        WAS_RMB.store(false, Ordering::Release);
        return;
    }
    let mut rmb = false;
    // SAFETY: plain Windows key state query.
    crate::hooks::guarded(|| unsafe {
        rmb = GetAsyncKeyState(i32::from(VK_RBUTTON.0)) as u16 & 0x8000 != 0;
    });
    let prev_rmb = WAS_RMB.swap(rmb, Ordering::AcqRel);
    if rmb && !prev_rmb {
        let next = beam_mode().next();
        BEAM_MODE.store(next as u8, Ordering::Release);
        *CLICK_EPOCH.lock().unwrap_or_else(|e| e.into_inner()) = Some(Instant::now());
        crate::character::flashlight_click(false);
        log!("flashlight: switched mode to {}", next.name());
    }
}

pub struct FlashlightRenderFrame<'a> {
    pub proj: M4,
    pub depth_srv: &'a ID3D11ShaderResourceView,
    pub depth_w: u32,
    pub depth_h: u32,
    /// Optional snapshot of the game's deferred G-buffer diffuse albedo RT (full daylight material color at night).
    pub albedo_srv: Option<&'a ID3D11ShaderResourceView>,
    pub albedo_w: u32,
    pub albedo_h: u32,
    /// True when `albedo_srv` is already linear HDR (`R16G16B16A16_FLOAT`), false when sRGB-encoded (`R8G8B8A8`).
    pub albedo_linear: bool,
    /// Optional snapshot of the game's G-buffer smooth view-space normals (`RT0`, `RGBA16F`).
    pub normal_srv: Option<&'a ID3D11ShaderResourceView>,
    /// Optional snapshot of the game's G-buffer specular reflectance + shininess (`RT1`, `RGBA16F`).
    pub spec_srv: Option<&'a ID3D11ShaderResourceView>,
    pub z_min: f32,
    pub z_max: f32,
    /// `0.20` at night .. `1.0` in bright daylight.
    pub daylight: f32,
    /// `0.0..=1.0` active rain/mist intensity for volumetric air-beam density.
    pub rain_mist: f32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct TorchVertex {
    pos: [f32; 3],
    nrm: [f32; 3],
    /// `rgb` = albedo/emissive tint, `a` = material (`0.15` rubber, `0.45` anodized metal, `0.95` silver reflector, `>= 1.5` glowing LED/lens).
    col: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy)]
struct LightCB {
    inv_proj: M4,
    viewport: [f32; 4],     // x = 1/bb_w, y = 1/bb_h, z = z_min, w = z_max
    depth_info: [f32; 4],   // x = depth_w/bb_w, y = depth_h/bb_h, z = depth_w-1, w = depth_h-1
    albedo_info: [f32; 4],  // x = albedo_w/bb_w, y = albedo_h/bb_h, z = albedo_w-1, w = albedo_h-1
    light_origin: [f32; 4], // xyz = emitter lens in view space, w = max_range
    light_dir: [f32; 4],    // xyz = unit aim direction in view space, w = power
    cone: [f32; 4],         // x = cosInnerIn, y = cosInnerOut, z = cosSpillIn, w = cosSpillOut
    tint: [f32; 4],         // rgb = linear light tint, w = volumetric_haze
    atten: [f32; 4],        // x = kLin, y = kQuad, z = night_boost, w = has_albedo (0/1)
    extra: [f32; 4],        // x = time, yzw = unused
    /// x = 1 for the cab's ceiling light: only the cab's interior lit, its depth read in its own range (y..z: the
    /// game draws the interior past the world's range, `viewport.w`..1, with the interior's projection); 0 the
    /// flashlight (every pixel, the world's range).
    interior: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy)]
struct TorchCB {
    mvp: M4,
    mv: M4,
    tint: [f32; 4],   // rgb = active LED emitter tint, w = intensity
    params: [f32; 4], // x = button_press (0..1), y = daylight (0.2..1.0), z = mode (0/1/2), w = time
}

const LIGHT_SHADER_SRC: &str = r#"
cbuffer LightCB : register(b0) {
    row_major float4x4 gInvProj;
    float4 gViewport;    // x = invW, y = invH, z = zMin, w = zMax
    float4 gDepthInfo;   // x = scaleX, y = scaleY, z = maxPxX, w = maxPxY
    float4 gAlbedoInfo;  // x = scaleX, y = scaleY, z = maxPxX, w = maxPxY
    float4 gLightOrigin; // xyz = emitter in view space, w = maxRange
    float4 gLightDir;    // xyz = normalized beam dir in view space, w = power
    float4 gCone;        // x = cosInnerIn, y = cosInnerOut, z = cosSpillIn, w = cosSpillOut
    float4 gTint;        // rgb = light color, w = hazeStrength
    float4 gAtten;       // x = kLin, y = kQuad, z = nightBoost, w = hasAlbedo
    float4 gExtra;       // x = time, y = albedoIsLinearHdr, z = hasNormal, w = hasSpec
    float4 gInterior;    // x = interior only (the cab's light), y..z = the interior's depth range
};

Texture2D<float>  gDepth      : register(t0);
Texture2D<float4> gSceneColor : register(t1);
Texture2D<float4> gAlbedo     : register(t2);
Texture2D<float4> gNormal     : register(t3);
Texture2D<float4> gSpec       : register(t4);

struct VSOut {
    float4 pos : SV_Position;
};

VSOut LightVS(uint id : SV_VertexID) {
    VSOut o;
    float2 uv = float2((id << 1) & 2, id & 2);
    o.pos = float4(uv * float2(2.0, -2.0) + float2(-1.0, 1.0), 0.0, 1.0);
    return o;
}

float hash21(float2 p) {
    p = frac(p * float2(123.34, 456.21));
    p += dot(p, p + 45.32);
    return frac(p.x * p.y);
}

float4 LightPS(VSOut inp) : SV_Target {
    int2 px = int2(inp.pos.xy);
    float3 bgCol = gSceneColor.Load(int3(px, 0)).rgb;

    int2 maxD = int2(int(gDepthInfo.z), int(gDepthInfo.w));
    int2 dPx = clamp(int2(inp.pos.xy * gDepthInfo.xy), int2(0, 0), maxD);
    float rawD = gDepth.Load(int3(dPx, 0));

    float2 uv = inp.pos.xy * gViewport.xy;
    float zSpan = max(abs(gViewport.w - gViewport.z), 1e-4);
    float2 ndcXY = float2(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0);

    // Reconstruct camera view ray for volumetric air cone (works even looking at sky).
    float4 farH = mul(gInvProj, float4(ndcXY, 0.05, 1.0));
    float3 rayDir = normalize(farH.xyz / max(abs(farH.w), 1e-6) * (farH.w < 0.0 ? -1.0 : 1.0));
    if (rayDir.z > 0.0) rayDir = -rayDir;

    bool isSky = (rawD <= gViewport.z + 1e-5);
    float ndcZ = (rawD - gViewport.z) / zSpan;
    if (gInterior.x > 0.5) {
        // The cab's light: the world (the road, the mirrors, the bonnet through the glass) is left as it is; the
        // interior's depth is in its own range, past the world's.
        if (rawD <= gViewport.w + 1e-5) return float4(bgCol, 1.0);
        ndcZ = (rawD - gInterior.y) / max(gInterior.z - gInterior.y, 1e-5);
    }
    float sceneDist = 100.0;
    float3 viewPos = rayDir * 100.0;
    if (!isSky) {
        float4 viewH = mul(gInvProj, float4(ndcXY, ndcZ, 1.0));
        if (abs(viewH.w) >= 1e-6) {
            viewPos = viewH.xyz / viewH.w;
            sceneDist = length(viewPos);
        } else {
            isSky = true;
        }
    }

    // Compute fallback view-space surface normal unconditionally (branch-safe derivatives), then prefer the game's
    // smooth per-pixel normal-mapped G-buffer `RT0` whenever available so curved cabs & clearcoat shine smoothly!
    float3 dpx = ddx(viewPos);
    float3 dpy = ddy(viewPos);
    float3 nrm = cross(dpx, dpy);
    float nLen = length(nrm);
    nrm = (nLen > 1e-6) ? (nrm / nLen) : float3(0.0, 0.0, 1.0);
    int2 maxA = int2(int(gAlbedoInfo.z), int(gAlbedoInfo.w));
    int2 aPx = clamp(int2(inp.pos.xy * gAlbedoInfo.xy), int2(0, 0), maxA);
    if (!isSky && gExtra.z > 0.5) {
        float3 gN = gNormal.Load(int3(aPx, 0)).xyz;
        float gLen = length(gN);
        if (gLen > 0.25 && gLen < 2.5) {
            nrm = gN / gLen;
        }
    }
    if (dot(nrm, -rayDir) < 0.0) nrm = -nrm;

    float3 linBg = pow(max(bgCol, 0.0), 2.2);
    float bgLuma = dot(bgCol, float3(0.299, 0.587, 0.114));
    float3 litLin = linBg;

    float maxRange = gLightOrigin.w;
    if (!isSky && sceneDist < maxRange * 1.08 && sceneDist > 0.12) {
        float3 Lvec = viewPos - gLightOrigin.xyz;
        float dist = length(Lvec);
        float3 Ldir = Lvec / max(dist, 1e-4);

        float cosA = dot(Ldir, gLightDir.xyz);
        // Authentic dual-cone tactical LED beam: bright hotspot + reflector corona ring + wide spill!
        float hotspot = smoothstep(gCone.y, gCone.x, cosA);
        float spill   = smoothstep(gCone.w, gCone.z, cosA);
        float coronaMid = lerp(gCone.y, gCone.x, 0.22);
        float corona = exp(-pow((cosA - coronaMid) * 34.0, 2.0)) * 0.16;
        float beam = hotspot * 0.86 + spill * 0.30 + corona;

        if (beam > 0.001) {
            float rangeFade = smoothstep(maxRange, maxRange * 0.58, dist);
            float atten = rangeFade / (1.0 + gAtten.x * dist + gAtten.y * dist * dist);

            // Crisp 3D surface shading: indoor room fill (`gInterior.w > 0.5`) uses soft overhead room bounce so
            // dynamic characters (player, hotel receptionist, shop clerk) look naturally lit inside the room at night.
            float ndotl = saturate(dot(nrm, -Ldir));
            float diffTerm = (gInterior.w > 0.5)
                ? (0.48 + 0.52 * saturate(dot(nrm, normalize(float3(0.15, 0.85, 0.50)))))
                : (pow(ndotl, 0.90) * 0.93 + 0.07);

            float3 halfV = normalize(-rayDir - Ldir);
            float ndoth = saturate(dot(nrm, halfV));
            float ndotv = saturate(dot(nrm, -rayDir));
            float fresnel = pow(1.0 - ndotv, 4.0);

            // Headroom protection: in indoor room fill mode (`gInterior.w > 0.5`), illuminate ONLY dark unlit models
            // while keeping already-bright baked walls/furniture untouched!
            float headroom = (gInterior.w > 0.5)
                ? (1.0 - smoothstep(0.06, 0.24, bgLuma))
                : (1.0 - smoothstep(0.62, 0.97, bgLuma));
            float irr = beam * atten * gLightDir.w * gAtten.z * headroom;

            if (gAtten.w > 0.5) {
                // ETS2/ATS 1.50+ RT2 (`RGBA16F`) is linear Diffuse Albedo, while RT1 (`RGBA16F`) carries the real
                // per-pixel Specular/Metallic reflectance (`rgb`) and Blinn-Phong shininess (`a`, 15 on matte dirt
                // vs 50..256 on glossy truck paint, clearcoat & chrome rims/tanks)!
                float3 albRaw = max(gAlbedo.Load(int3(aPx, 0)).rgb, 0.0);
                float3 linAlb = (gExtra.y > 0.5) ? albRaw : pow(albRaw, 2.2);
                float albMax = max(linAlb.r, max(linAlb.g, linAlb.b));
                float albMin = min(linAlb.r, min(linAlb.g, linAlb.b));
                float albSat = (albMax > 0.002) ? saturate((albMax - albMin) / albMax) : 0.0;
                float3 paintChroma = (albMax > 0.002) ? (linAlb / albMax) : float3(1.0, 1.0, 1.0);
                float3 effAlb = (albMax > 0.0004) ? max(linAlb, linBg) : max(linBg, float3(0.002, 0.002, 0.002));
                float3 diffuseLit = effAlb * (irr * diffTerm * 1.78);

                if (gExtra.w > 0.5) {
                    float4 specSample = gSpec.Load(int3(aPx, 0));
                    float3 specCol = max(specSample.rgb, 0.0);
                    float specMax = max(specCol.r, max(specCol.g, specCol.b));
                    // Over 1 it's no reflectance: SnowyMoon writes codes there on the roads (30, 0.07, 10), lit as a
                    // pink metal. The ground as the game's own: matte.
                    if (specMax > 1.01) {
                        specCol = float3(0.003, 0.003, 0.003);
                        specMax = 0.003;
                        specSample.a = 15.0;
                    }
                    float shininess = clamp(specSample.a, 4.0, 256.0);

                    // Gloss indicator: ~0 on matte dirt/asphalt (specMax ~0.003, shininess 15), 1 on car paint & chrome!
                    float glossMask = saturate(max(smoothstep(0.010, 0.055, specMax), smoothstep(22.0, 56.0, shininess)));
                    // Distinguish saturated automotive paint (red/blue/green cabs) from unpainted chrome/aluminum/black.
                    // ETS2 truckpaint writes a strong neutral-white RT1 specular (0.15..0.30, shininess ~60) which would
                    // turn a red cab pastel pink if added as a broad white lobe!
                    float paintMask = smoothstep(0.12, 0.35, albSat);

                    // 1) Physical dielectric clearcoat highlight: tight, crisp glint (F0 = 0.04), never a white blanket!
                    float clearExp = clamp(max(shininess * 1.65, 84.0), 84.0, 256.0);
                    float clearNorm = (clearExp + 8.0) / 25.1327;
                    float clearF = 0.04 + 0.96 * (fresnel * 0.45);
                    float3 clearSpec = float3(clearF, clearF, clearF)
                        * (pow(ndoth, clearExp) * clearNorm * 0.24 * glossMask);

                    // 2) Metallic flake / paint sheen: tinted by the paint's own chroma on colored cabs (deep metallic red
                    // instead of pink!), neutral silver-white on unpainted chrome rims & aluminum tanks!
                    float flakeExp = clamp(shininess * 0.55, 22.0, 68.0);
                    float3 flakeTint = lerp(specCol, paintChroma * min(specMax, 0.16), paintMask);
                    float flakeLobe = pow(ndoth, flakeExp) * (0.20 + 0.26 * smoothstep(0.05, 0.35, specMax)) * glossMask;
                    float3 flakeSpec = flakeTint * flakeLobe;

                    // 3) Bare/dark achromatic metal lift ONLY (chrome, tanks, dark black cabs) — zero white wash on colored paint!
                    float bareMetalLift = (1.0 - paintMask) * saturate((specMax - albMax) * 2.0) * (0.20 + 0.80 * ndotl);

                    float3 specLit = ((clearSpec + flakeSpec) * (0.25 + 0.75 * ndotl)
                        + specCol * (bareMetalLift * 0.48)) * irr;
                    litLin += (diffuseLit + specLit) * gTint.rgb;
                } else {
                    float spec = pow(ndoth, 72.0);
                    float specScale = 0.04 + 0.12 * smoothstep(0.02, 0.35, albMax);
                    litLin += (diffuseLit + float3(spec, spec, spec) * (irr * specScale)) * gTint.rgb;
                }
            } else {
                // Fallback when G-buffer albedo is unavailable: chroma-preserving lift from backbuffer.
                float bgMaxLin = max(linBg.r, max(linBg.g, linBg.b));
                float3 chroma = (bgMaxLin > 1e-4) ? (linBg / bgMaxLin) : float3(1.0, 1.0, 1.0);
                float3 floorAlbedo = lerp(float3(1.0, 1.0, 1.0), chroma, smoothstep(0.00015, 0.0022, bgMaxLin)) * 0.0038;
                float3 effAlbedo = linBg * 1.15 + floorAlbedo;
                float spec = pow(ndoth, 64.0);
                litLin += (effAlbedo * (irr * diffTerm * 36.0) + float3(spec, spec, spec) * (irr * 0.08)) * gTint.rgb;
            }
        }
    }

    // Crisp, subtle 6-step depth-clipped volumetric light beam (low haze in clear air so blacks & colors stay punchy!).
    float hazeStrength = gTint.w;
    if (hazeStrength > 0.0005) {
        float marchMax = min(sceneDist, 9.5);
        if (marchMax > 0.45) {
            float jitter = hash21(inp.pos.xy + gExtra.x * 17.0);
            float hazeAcc = 0.0;
            float stepLen = (marchMax - 0.35) / 6.0;
            [unroll]
            for (int i = 0; i < 6; i++) {
                float t = 0.35 + (float(i) + jitter) * stepLen;
                float3 sampleP = rayDir * t;
                float3 vL = sampleP - gLightOrigin.xyz;
                float dL = length(vL);
                float3 dDir = vL / max(dL, 1e-4);
                float cA = dot(dDir, gLightDir.xyz);
                float coneV = smoothstep(gCone.y - 0.04, gCone.x, cA) * 0.80 + smoothstep(gCone.w, gCone.z, cA) * 0.20;
                float nearCut = smoothstep(0.28, 1.10, dL);
                hazeAcc += coneV * nearCut / (1.0 + 0.45 * dL + 0.18 * dL * dL);
            }
            float vol = (hazeAcc / 6.0) * (marchMax / 9.5) * hazeStrength;
            litLin += gTint.rgb * vol;
        }
    }

    // Luminance-preserving highlight roll-off: keeps saturated red/green automotive paint deep & glossy instead of
    // washing out into chalky pastel, while letting extreme clearcoat/chrome glints peak cleanly!
    float3 deltaLin = max(litLin - linBg, 0.0);
    float dLuma = dot(deltaLin, float3(0.2126, 0.7152, 0.0722));
    float mappedLuma = dLuma / (1.0 + dLuma * 0.46);
    float3 mappedDelta = (dLuma > 1e-5) ? (deltaLin * (mappedLuma / dLuma)) : deltaLin;
    float peak = max(mappedDelta.r, max(mappedDelta.g, mappedDelta.b));
    if (peak > 1.0) {
        mappedDelta = lerp(mappedDelta / peak, float3(1.0, 1.0, 1.0), saturate((peak - 1.35) * 0.18));
    }
    float3 finalLin = linBg + mappedDelta;
    float3 outCol = pow(saturate(finalLin), 1.0 / 2.2);
    return float4(outCol, 1.0);
}
"#;

const TORCH_SHADER_SRC: &str = r#"
cbuffer TorchCB : register(b0) {
    row_major float4x4 gMvp;
    row_major float4x4 gMv;
    float4 gTint;   // rgb = active LED tint, w = emitter glow strength
    float4 gParams; // x = button_press (0..1), y = daylight (0.2..1.0), z = mode (0/1/2), w = time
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

VSOut TorchVS(VSIn v) {
    VSOut o;
    float3 p = v.pos;
    // Depress side power/mode switch slightly on click.
    if (v.col.r > 0.70 && v.col.g < 0.35 && v.col.b < 0.20 && v.col.a < 1.2) {
        p.y -= gParams.x * 0.0028;
    }
    o.pos = mul(gMvp, float4(p, 1.0));
    o.posV = mul(gMv, float4(p, 1.0)).xyz;
    o.nrmV = normalize(mul((float3x3)gMv, v.nrm));
    o.col = v.col;
    return o;
}

float4 TorchPS(VSOut inp) : SV_Target {
    float3 n = normalize(inp.nrmV);
    float3 v = normalize(-inp.posV);
    float3 r = reflect(-v, n);
    float mat = inp.col.a;

    // Glowing LED lens / emitter (`mat >= 1.5`) or tiny mode status LED (`mat >= 1.2`).
    if (mat >= 1.5) {
        float facing = saturate(dot(n, v));
        float3 glow = lerp(gTint.rgb * 0.75, float3(1.0, 1.0, 1.0), pow(facing, 1.6)) * (0.95 + 0.35 * gTint.w);
        return float4(saturate(glow), 1.0);
    }
    if (mat >= 1.2) {
        // Mode indicator ring on the side switch: cyan-white = Normal, bright blue = Turbo, amber = Warm.
        float3 led = (gParams.z > 1.5)
            ? float3(1.0, 0.62, 0.14)
            : ((gParams.z > 0.5) ? float3(0.32, 0.76, 1.0) : float3(0.35, 0.98, 0.55));
        return float4(led, 1.0);
    }

    float gloss = saturate(mat);
    float day = lerp(0.42, 1.0, gParams.y);

    // Subtle key light + warm bounce from the torch's own forward beam illuminating the knurled aluminum bezel!
    float3 lKey   = normalize(float3(-0.35, 0.75, 0.55));
    float3 lBeam  = normalize(float3(0.10, 0.15, -0.98)); // bounce back from the lit scene ahead
    float diffKey  = saturate(dot(n, lKey));
    float diffBeam = saturate(dot(n, lBeam));

    float shininess = lerp(14.0, 96.0, gloss);
    float specKey  = pow(saturate(dot(n, normalize(lKey + v))), shininess);
    float specBeam = pow(saturate(dot(n, normalize(lBeam + v))), shininess * 0.7);
    float fresnel  = pow(1.0 - saturate(dot(n, v)), 3.2);

    float envY = saturate(r.y * 0.5 + 0.5);
    float3 envCol = lerp(float3(0.05, 0.06, 0.08), float3(0.34, 0.40, 0.48), envY) * day;

    float3 albedo = inp.col.rgb;
    float3 c = albedo * (0.20 * day + 0.58 * day * diffKey + 0.28 * diffBeam * gTint.rgb);
    c += float3(0.95, 0.97, 1.0) * (specKey * day * lerp(0.12, 0.85, gloss));
    c += gTint.rgb * (specBeam * lerp(0.10, 0.65, gloss) * 0.55);
    c += envCol * (fresnel * lerp(0.10, 0.65, gloss));

    return float4(saturate(c), 1.0);
}
"#;

/// Builds a sculpted 3D tactical LED flashlight mesh centered along `-Z` (emitter lens at `z ≈ -0.155 m`).
fn build_torch_mesh() -> Vec<TorchVertex> {
    let mut verts = Vec::with_capacity(6000);
    let add_ring_strip = |verts: &mut Vec<TorchVertex>,
                          z0: f32,
                          r0: f32,
                          z1: f32,
                          r1: f32,
                          segs: usize,
                          col: [f32; 4],
                          knurl: f32| {
        let dz = z1 - z0;
        let dr = r1 - r0;
        let len = (dz * dz + dr * dr).sqrt().max(1e-5);
        // Outward normal for cylinder progressing from +z toward -z:
        let nz = dr / len;
        let nr = -dz / len;
        for i in 0..segs {
            let a0 = (i as f32 / segs as f32) * std::f32::consts::TAU;
            let a1 = ((i + 1) as f32 / segs as f32) * std::f32::consts::TAU;
            let k0 = 1.0 + knurl * if i % 2 == 0 { 1.0 } else { -1.0 };
            let k1 = 1.0 + knurl * if (i + 1) % 2 == 0 { 1.0 } else { -1.0 };
            let (c0, s0) = (a0.cos(), a0.sin());
            let (c1, s1) = (a1.cos(), a1.sin());
            let p00 = [c0 * r0 * k0, s0 * r0 * k0, z0];
            let p10 = [c1 * r0 * k1, s1 * r0 * k1, z0];
            let p01 = [c0 * r1 * k0, s0 * r1 * k0, z1];
            let p11 = [c1 * r1 * k1, s1 * r1 * k1, z1];
            let n0 = [c0 * nr, s0 * nr, nz];
            let n1 = [c1 * nr, s1 * nr, nz];
            verts.push(TorchVertex { pos: p00, nrm: n0, col });
            verts.push(TorchVertex { pos: p10, nrm: n1, col });
            verts.push(TorchVertex { pos: p11, nrm: n1, col });
            verts.push(TorchVertex { pos: p00, nrm: n0, col });
            verts.push(TorchVertex { pos: p11, nrm: n1, col });
            verts.push(TorchVertex { pos: p01, nrm: n0, col });
        }
    };

    let segs = 28;
    let body_black = [0.09, 0.10, 0.12, 0.42];
    let grip_dark = [0.06, 0.07, 0.08, 0.20];
    let ring_gunmetal = [0.22, 0.24, 0.28, 0.72];
    let bezel_steel = [0.42, 0.45, 0.50, 0.90];
    let reflector_silver = [0.78, 0.82, 0.88, 0.96];
    let lens_glow = [1.0, 1.0, 1.0, 1.80]; // mat >= 1.5 -> active LED emitter glow

    // Sculpted lathe profile from rear tailcap (`z = +0.085`) forward to strike bezel (`z = -0.155`).
    let profile: &[(f32, f32, [f32; 4], f32)] = &[
        (0.086, 0.001, body_black, 0.0),
        (0.086, 0.017, body_black, 0.0),
        (0.082, 0.0195, body_black, 0.02),
        (0.064, 0.0195, body_black, 0.02),
        (0.061, 0.0175, ring_gunmetal, 0.0),
        // Knurled rubberized grip barrel
        (0.058, 0.0182, grip_dark, 0.022),
        (-0.024, 0.0182, grip_dark, 0.022),
        (-0.028, 0.0175, ring_gunmetal, 0.0),
        // Machined switch collar
        (-0.032, 0.0205, body_black, 0.0),
        (-0.062, 0.0205, body_black, 0.0),
        // 4 machined aluminum cooling fins
        (-0.065, 0.0180, body_black, 0.0),
        (-0.068, 0.0235, body_black, 0.0),
        (-0.072, 0.0235, body_black, 0.0),
        (-0.074, 0.0188, body_black, 0.0),
        (-0.077, 0.0245, body_black, 0.0),
        (-0.081, 0.0245, body_black, 0.0),
        (-0.083, 0.0195, body_black, 0.0),
        (-0.086, 0.0258, body_black, 0.0),
        (-0.090, 0.0258, body_black, 0.0),
        (-0.092, 0.0205, body_black, 0.0),
        // Flared tactical aluminum head
        (-0.098, 0.0285, body_black, 0.0),
        (-0.138, 0.0305, body_black, 0.0),
        // Brushed steel tactical strike bezel crown
        (-0.141, 0.0312, bezel_steel, 0.015),
        (-0.156, 0.0302, bezel_steel, 0.015),
        (-0.156, 0.0265, bezel_steel, 0.0),
        // Deep concave silver parabolic reflector leading inward to the LED emitter
        (-0.132, 0.0115, reflector_silver, 0.0),
    ];

    for w in profile.windows(2) {
        let (z0, r0, _, _) = w[0];
        let (z1, r1, col, knurl) = w[1];
        add_ring_strip(&mut verts, z0, r0, z1, r1, segs, col, knurl);
    }

    // Glowing LED emitter disc recessed inside the parabolic reflector (`z = -0.132`).
    for i in 0..segs {
        let a0 = (i as f32 / segs as f32) * std::f32::consts::TAU;
        let a1 = ((i + 1) as f32 / segs as f32) * std::f32::consts::TAU;
        let r = 0.0125;
        let c = [0.0, 0.0, -0.132];
        let p0 = [a0.cos() * r, a0.sin() * r, -0.132];
        let p1 = [a1.cos() * r, a1.sin() * r, -0.132];
        let n = [0.0, 0.0, -1.0];
        verts.push(TorchVertex { pos: c, nrm: n, col: lens_glow });
        verts.push(TorchVertex { pos: p0, nrm: n, col: lens_glow });
        verts.push(TorchVertex { pos: p1, nrm: n, col: lens_glow });
    }

    // Tactile top-side power/mode switch button + glowing status indicator ring (at `y = +0.0205, z = -0.047`).
    let mut add_box = |cx: f32, cy: f32, cz: f32, hx: f32, hy: f32, hz: f32, col: [f32; 4]| {
        let faces: [([f32; 3], [[f32; 3]; 4]); 6] = [
            ([0.0, 1.0, 0.0], [[-hx, hy, -hz], [hx, hy, -hz], [hx, hy, hz], [-hx, hy, hz]]),
            ([0.0, -1.0, 0.0], [[-hx, -hy, hz], [hx, -hy, hz], [hx, -hy, -hz], [-hx, -hy, -hz]]),
            ([1.0, 0.0, 0.0], [[hx, -hy, -hz], [hx, hy, -hz], [hx, hy, hz], [hx, -hy, hz]]),
            ([-1.0, 0.0, 0.0], [[-hx, -hy, hz], [-hx, hy, hz], [-hx, hy, -hz], [-hx, -hy, -hz]]),
            ([0.0, 0.0, -1.0], [[-hx, -hy, -hz], [hx, -hy, -hz], [hx, hy, -hz], [-hx, hy, -hz]]),
            ([0.0, 0.0, 1.0], [[hx, -hy, hz], [-hx, -hy, hz], [-hx, hy, hz], [hx, hy, hz]]),
        ];
        for (n, q) in faces {
            let p = q.map(|v| [cx + v[0], cy + v[1], cz + v[2]]);
            verts.push(TorchVertex { pos: p[0], nrm: n, col });
            verts.push(TorchVertex { pos: p[1], nrm: n, col });
            verts.push(TorchVertex { pos: p[2], nrm: n, col });
            verts.push(TorchVertex { pos: p[0], nrm: n, col });
            verts.push(TorchVertex { pos: p[2], nrm: n, col });
            verts.push(TorchVertex { pos: p[3], nrm: n, col });
        }
    };
    // Machined metallic switch bezel
    add_box(0.0, 0.0212, -0.047, 0.0068, 0.0022, 0.0095, bezel_steel);
    // Glowing mode indicator strip (`mat = 1.35`)
    add_box(0.0, 0.0230, -0.053, 0.0042, 0.0012, 0.0016, [0.4, 1.0, 0.6, 1.35]);
    // Tactile orange-red rubber power/mode button (animates depressed in TorchVS)
    add_box(0.0, 0.0234, -0.045, 0.0046, 0.0026, 0.0052, [0.85, 0.20, 0.10, 0.22]);

    verts
}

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
    // SAFETY: static HLSL source slice and null-terminated entry/target strings.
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
    if let Err(err) = hr {
        let msg = errors
            .map(|e| unsafe {
                let ptr = e.GetBufferPointer() as *const u8;
                let len = e.GetBufferSize();
                String::from_utf8_lossy(std::slice::from_raw_parts(ptr, len)).into_owned()
            })
            .unwrap_or_else(|| err.to_string());
        return Err(msg);
    }
    blob.ok_or_else(|| "D3DCompile returned null blob".into())
}

fn srv_format_for(fmt: DXGI_FORMAT) -> DXGI_FORMAT {
    match fmt {
        DXGI_FORMAT_R8G8B8A8_TYPELESS => DXGI_FORMAT_R8G8B8A8_UNORM,
        DXGI_FORMAT_B8G8R8A8_TYPELESS => DXGI_FORMAT_B8G8R8A8_UNORM,
        DXGI_FORMAT_R10G10B10A2_TYPELESS => DXGI_FORMAT_R10G10B10A2_UNORM,
        DXGI_FORMAT_R16G16B16A16_TYPELESS => DXGI_FORMAT_R16G16B16A16_FLOAT,
        DXGI_FORMAT_R8G8B8A8_UNORM_SRGB => DXGI_FORMAT_R8G8B8A8_UNORM,
        DXGI_FORMAT_B8G8R8A8_UNORM_SRGB => DXGI_FORMAT_B8G8R8A8_UNORM,
        other => other,
    }
}

fn mat_mul(a: &M4, b: &M4) -> M4 {
    let mut out = [[0.0f32; 4]; 4];
    for r in 0..4 {
        for c in 0..4 {
            out[r][c] = a[r][0] * b[0][c] + a[r][1] * b[1][c] + a[r][2] * b[2][c] + a[r][3] * b[3][c];
        }
    }
    out
}

fn make_torch_mv(pos: [f32; 3], yaw: f32, pitch: f32, roll: f32) -> M4 {
    let (cy, sy) = (yaw.cos(), yaw.sin());
    let (cp, sp) = (pitch.cos(), pitch.sin());
    let (cr, sr) = (roll.cos(), roll.sin());
    // R = Ry * Rx * Rz
    let r00 = cy * cr + sy * sp * sr;
    let r01 = -cy * sr + sy * sp * cr;
    let r02 = sy * cp;
    let r10 = cp * sr;
    let r11 = cp * cr;
    let r12 = -sp;
    let r20 = -sy * cr + cy * sp * sr;
    let r21 = sy * sr + cy * sp * cr;
    let r22 = cy * cp;
    [
        [r00, r01, r02, pos[0]],
        [r10, r11, r12, pos[1]],
        [r20, r21, r22, pos[2]],
        [0.0, 0.0, 0.0, 1.0],
    ]
}

fn make_torch_proj(aspect: f32) -> M4 {
    let fov_y = 54.0f32.to_radians();
    let f = 1.0 / (fov_y * 0.5).tan();
    let near = 0.04f32;
    let far = 5.0f32;
    let q = far / (near - far);
    [
        [f / aspect.max(0.5), 0.0, 0.0, 0.0],
        [0.0, f, 0.0, 0.0],
        [0.0, 0.0, q, q * near],
        [0.0, 0.0, -1.0, 0.0],
    ]
}

struct FlashlightRenderer {
    device: ID3D11Device,
    light_vs: ID3D11VertexShader,
    light_ps: ID3D11PixelShader,
    light_cb: ID3D11Buffer,
    torch_vs: ID3D11VertexShader,
    torch_ps: ID3D11PixelShader,
    torch_layout: ID3D11InputLayout,
    torch_vb: ID3D11Buffer,
    torch_vert_count: u32,
    torch_cb: ID3D11Buffer,
    blend_off: ID3D11BlendState,
    depth_off: ID3D11DepthStencilState,
    depth_le: ID3D11DepthStencilState,
    raster: ID3D11RasterizerState,
    scene_copy: Option<(ID3D11Texture2D, ID3D11ShaderResourceView, u32, u32, DXGI_FORMAT)>,
    local_depth: Option<(ID3D11Texture2D, ID3D11DepthStencilView, u32, u32)>,
    epoch: Instant,
    walk_phase: f32,
    last_frame: Instant,
}

// SAFETY: accessed only from the game's render thread behind `RENDERER` mutex.
unsafe impl Send for FlashlightRenderer {}

static RENDERER: LazyLock<Mutex<Option<Result<FlashlightRenderer, ()>>>> = LazyLock::new(|| Mutex::new(None));

impl FlashlightRenderer {
    fn new(device: &ID3D11Device) -> Result<Self, String> {
        let lvs_b = compile_shader(LIGHT_SHADER_SRC, s!("LightVS"), s!("vs_5_0"))?;
        let lps_b = compile_shader(LIGHT_SHADER_SRC, s!("LightPS"), s!("ps_5_0"))?;
        let tvs_b = compile_shader(TORCH_SHADER_SRC, s!("TorchVS"), s!("vs_5_0"))?;
        let tps_b = compile_shader(TORCH_SHADER_SRC, s!("TorchPS"), s!("ps_5_0"))?;

        // SAFETY: valid D3D11 device & compiled shader bytecode.
        unsafe {
            let lvs_bytes = std::slice::from_raw_parts(lvs_b.GetBufferPointer() as *const u8, lvs_b.GetBufferSize());
            let lps_bytes = std::slice::from_raw_parts(lps_b.GetBufferPointer() as *const u8, lps_b.GetBufferSize());
            let tvs_bytes = std::slice::from_raw_parts(tvs_b.GetBufferPointer() as *const u8, tvs_b.GetBufferSize());
            let tps_bytes = std::slice::from_raw_parts(tps_b.GetBufferPointer() as *const u8, tps_b.GetBufferSize());

            let mut light_vs = None;
            device.CreateVertexShader(lvs_bytes, None, Some(&mut light_vs)).map_err(|e| format!("LightVS: {e}"))?;
            let mut light_ps = None;
            device.CreatePixelShader(lps_bytes, None, Some(&mut light_ps)).map_err(|e| format!("LightPS: {e}"))?;
            let mut torch_vs = None;
            device.CreateVertexShader(tvs_bytes, None, Some(&mut torch_vs)).map_err(|e| format!("TorchVS: {e}"))?;
            let mut torch_ps = None;
            device.CreatePixelShader(tps_bytes, None, Some(&mut torch_ps)).map_err(|e| format!("TorchPS: {e}"))?;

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
            let mut torch_layout = None;
            device
                .CreateInputLayout(&layout_desc, tvs_bytes, Some(&mut torch_layout))
                .map_err(|e| format!("TorchLayout: {e}"))?;

            let mesh = build_torch_mesh();
            let torch_vert_count = mesh.len() as u32;
            let mut torch_vb = None;
            device
                .CreateBuffer(
                    &D3D11_BUFFER_DESC {
                        ByteWidth: (mesh.len() * std::mem::size_of::<TorchVertex>()) as u32,
                        Usage: D3D11_USAGE_IMMUTABLE,
                        BindFlags: D3D11_BIND_VERTEX_BUFFER.0 as u32,
                        ..Default::default()
                    },
                    Some(&D3D11_SUBRESOURCE_DATA { pSysMem: mesh.as_ptr() as *const c_void, ..Default::default() }),
                    Some(&mut torch_vb),
                )
                .map_err(|e| format!("TorchVB: {e}"))?;

            let make_cb = |size: usize| -> Result<ID3D11Buffer, String> {
                let mut cb = None;
                device
                    .CreateBuffer(
                        &D3D11_BUFFER_DESC {
                            ByteWidth: ((size + 15) & !15) as u32,
                            Usage: D3D11_USAGE_DYNAMIC,
                            BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32,
                            CPUAccessFlags: D3D11_CPU_ACCESS_WRITE.0 as u32,
                            ..Default::default()
                        },
                        None,
                        Some(&mut cb),
                    )
                    .map_err(|e| format!("CB: {e}"))?;
                cb.ok_or_else(|| "null CB".into())
            };
            let light_cb = make_cb(std::mem::size_of::<LightCB>())?;
            let torch_cb = make_cb(std::mem::size_of::<TorchCB>())?;

            let mut blend_desc = D3D11_BLEND_DESC::default();
            blend_desc.RenderTarget[0] = D3D11_RENDER_TARGET_BLEND_DESC {
                BlendEnable: false.into(),
                RenderTargetWriteMask: D3D11_COLOR_WRITE_ENABLE_ALL.0 as u8,
                ..Default::default()
            };
            let mut blend_off = None;
            device.CreateBlendState(&blend_desc, Some(&mut blend_off)).map_err(|e| format!("Blend: {e}"))?;

            let mut depth_off = None;
            device
                .CreateDepthStencilState(
                    &D3D11_DEPTH_STENCIL_DESC { DepthEnable: false.into(), ..Default::default() },
                    Some(&mut depth_off),
                )
                .map_err(|e| format!("DepthOff: {e}"))?;

            let mut depth_le = None;
            device
                .CreateDepthStencilState(
                    &D3D11_DEPTH_STENCIL_DESC {
                        DepthEnable: true.into(),
                        DepthWriteMask: D3D11_DEPTH_WRITE_MASK_ALL,
                        DepthFunc: D3D11_COMPARISON_LESS_EQUAL,
                        ..Default::default()
                    },
                    Some(&mut depth_le),
                )
                .map_err(|e| format!("DepthLE: {e}"))?;

            let mut raster = None;
            device
                .CreateRasterizerState(
                    &D3D11_RASTERIZER_DESC {
                        FillMode: D3D11_FILL_SOLID,
                        CullMode: D3D11_CULL_NONE,
                        DepthClipEnable: true.into(),
                        ..Default::default()
                    },
                    Some(&mut raster),
                )
                .map_err(|e| format!("Raster: {e}"))?;


            let now = Instant::now();
            log!("flashlight: D3D11 deferred spotlight & sculpted 3D torch ready ({torch_vert_count} verts)");
            Ok(Self {
                device: device.clone(),
                light_vs: light_vs.ok_or("null LightVS")?,
                light_ps: light_ps.ok_or("null LightPS")?,
                light_cb,
                torch_vs: torch_vs.ok_or("null TorchVS")?,
                torch_ps: torch_ps.ok_or("null TorchPS")?,
                torch_layout: torch_layout.ok_or("null TorchLayout")?,
                torch_vb: torch_vb.ok_or("null TorchVB")?,
                torch_vert_count,
                torch_cb,
                blend_off: blend_off.ok_or("null Blend")?,
                depth_off: depth_off.ok_or("null DepthOff")?,
                depth_le: depth_le.ok_or("null DepthLE")?,
                raster: raster.ok_or("null Raster")?,
                scene_copy: None,
                local_depth: None,
                epoch: now,
                walk_phase: 0.0,
                last_frame: now,
            })
        }
    }

    fn ensure_scene_copy(
        &mut self,
        w: u32,
        h: u32,
        fmt: DXGI_FORMAT,
    ) -> Option<(ID3D11Texture2D, ID3D11ShaderResourceView)> {
        if let Some((tex, srv, cw, ch, cfmt)) = &self.scene_copy
            && *cw == w
            && *ch == h
            && *cfmt == fmt
        {
            return Some((tex.clone(), srv.clone()));
        }
        // SAFETY: valid device & backbuffer dimensions.
        unsafe {
            let mut tex = None;
            self.device
                .CreateTexture2D(
                    &D3D11_TEXTURE2D_DESC {
                        Width: w,
                        Height: h,
                        MipLevels: 1,
                        ArraySize: 1,
                        Format: fmt,
                        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                        Usage: D3D11_USAGE_DEFAULT,
                        BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
                        ..Default::default()
                    },
                    None,
                    Some(&mut tex),
                )
                .ok()?;
            let tex = tex?;
            let mut srv = None;
            self.device
                .CreateShaderResourceView(
                    &tex,
                    Some(&D3D11_SHADER_RESOURCE_VIEW_DESC {
                        Format: srv_format_for(fmt),
                        ViewDimension: D3D_SRV_DIMENSION_TEXTURE2D,
                        Anonymous: D3D11_SHADER_RESOURCE_VIEW_DESC_0 {
                            Texture2D: D3D11_TEX2D_SRV { MostDetailedMip: 0, MipLevels: 1 },
                        },
                    }),
                    Some(&mut srv),
                )
                .ok()?;
            let srv = srv?;
            self.scene_copy = Some((tex.clone(), srv.clone(), w, h, fmt));
            Some((tex, srv))
        }
    }

    fn ensure_local_depth(&mut self, w: u32, h: u32) -> Option<ID3D11DepthStencilView> {
        if let Some((_, dsv, dw, dh)) = &self.local_depth
            && *dw == w
            && *dh == h
        {
            return Some(dsv.clone());
        }
        // SAFETY: valid device & dimensions.
        unsafe {
            let mut tex = None;
            self.device
                .CreateTexture2D(
                    &D3D11_TEXTURE2D_DESC {
                        Width: w,
                        Height: h,
                        MipLevels: 1,
                        ArraySize: 1,
                        Format: DXGI_FORMAT_D32_FLOAT,
                        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                        Usage: D3D11_USAGE_DEFAULT,
                        BindFlags: D3D11_BIND_DEPTH_STENCIL.0 as u32,
                        ..Default::default()
                    },
                    None,
                    Some(&mut tex),
                )
                .ok()?;
            let tex = tex?;
            let mut dsv = None;
            self.device.CreateDepthStencilView(&tex, None, Some(&mut dsv)).ok()?;
            let dsv = dsv?;
            self.local_depth = Some((tex, dsv.clone(), w, h));
            Some(dsv)
        }
    }

    fn render_into_rtv(
        &mut self,
        context: &ID3D11DeviceContext,
        backbuffer: &ID3D11Texture2D,
        bb_desc: &D3D11_TEXTURE2D_DESC,
        rtv: &ID3D11RenderTargetView,
        frame: &FlashlightRenderFrame<'_>,
        first_person: bool,
        mode: BeamMode,
        draw_beam: bool,
        draw_torch: bool,
    ) {
        let Some(inv_proj) = invert_m4(&frame.proj) else { return };
        let (w, h) = (bb_desc.Width, bb_desc.Height);
        if w == 0 || h == 0 || frame.depth_w == 0 || frame.depth_h == 0 {
            return;
        }
        let scene_copy = if draw_beam { self.ensure_scene_copy(w, h, bb_desc.Format) } else { None };
        let local_dsv = if draw_torch && first_person { self.ensure_local_depth(w, h) } else { None };

        let now = Instant::now();
        if draw_beam {
            let dt = now.saturating_duration_since(self.last_frame).as_secs_f32().clamp(0.001, 0.05);
            self.last_frame = now;
            let walk_speed = f32::from_bits(WALK_SPEED_BITS.load(Ordering::Acquire));
            let move_blend = (walk_speed / 2.2).clamp(0.0, 1.4);
            self.walk_phase += dt * (2.4 + move_blend * 5.8);
        }
        let t = now.saturating_duration_since(self.epoch).as_secs_f32();
        let walk_speed = f32::from_bits(WALK_SPEED_BITS.load(Ordering::Acquire));
        let move_blend = (walk_speed / 2.2).clamp(0.0, 1.4);

        // Smooth equip raise ease-out (0.24 s).
        let equip_t = EQUIP_EPOCH
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .map_or(1.0, |st| (now.saturating_duration_since(st).as_secs_f32() / 0.24).clamp(0.0, 1.0));
        let equip_ease = 1.0 - (1.0 - equip_t).powi(3);

        // Brief button-press click impulse when switching modes (0.14 s).
        let click_t = CLICK_EPOCH
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .map_or(0.0, |st| {
                let s = now.saturating_duration_since(st).as_secs_f32();
                if s < 0.14 { (1.0 - s / 0.14).powi(2) } else { 0.0 }
            });

        // Natural breathing & walking sway.
        let bob_x = (self.walk_phase * 0.5).sin() * (0.003 + 0.008 * move_blend);
        let bob_y = (self.walk_phase).sin().abs() * (0.002 + 0.010 * move_blend);
        let sway_yaw = (t * 1.1).sin() * 0.006 + bob_x * 0.65;
        let sway_pitch = (t * 0.85).cos() * 0.005 - bob_y * 0.55 - (1.0 - equip_ease) * 0.35;

        // Beam optics per mode: (tint_rgb, max_range, power, inner_in_deg, inner_out_deg, spill_in_deg, spill_out_deg, k_lin, k_quad, haze)
        let (tint_rgb, max_range, power, in_in, in_out, sp_in, sp_out, k_lin, k_quad, base_haze) = match mode {
            BeamMode::Normal => ([0.97, 0.98, 1.00], 38.0f32, 1.28f32, 9.0f32, 19.0f32, 20.0f32, 48.0f32, 0.048f32, 0.013f32, 0.0060f32),
            BeamMode::Turbo => ([0.92, 0.97, 1.00], 56.0f32, 1.85f32, 6.0f32, 12.5f32, 13.5f32, 38.0f32, 0.030f32, 0.0070f32, 0.0105f32),
            BeamMode::Warm => ([1.00, 0.82, 0.54], 34.0f32, 1.24f32, 10.0f32, 21.0f32, 22.0f32, 50.0f32, 0.052f32, 0.015f32, 0.0075f32),
        };

        // Strong & dramatic at night/dusk, still subtly visible if tested during daytime.
        let night_factor = 1.0 - ((frame.daylight - 0.20) / 0.80).clamp(0.0, 1.0);
        let night_boost = 0.36 + 0.84 * night_factor;
        let haze_strength = base_haze * (0.15 + 0.85 * night_factor) * (1.0 + frame.rain_mist * 2.2) * equip_ease;

        // Flashlight origin & aim in view space (converges cleanly on screen center ~6 m ahead!).
        let origin = if first_person {
            [0.24 + bob_x, -0.15 - bob_y - (1.0 - equip_ease) * 0.14, -0.44]
        } else {
            [0.26 + bob_x, -0.10 - bob_y, -2.05]
        };
        let target = [sway_yaw * 4.5, sway_pitch * 3.5, -7.5];
        let raw_dir = [target[0] - origin[0], target[1] - origin[1], target[2] - origin[2]];
        let dir_len = (raw_dir[0] * raw_dir[0] + raw_dir[1] * raw_dir[1] + raw_dir[2] * raw_dir[2]).sqrt().max(1e-4);
        let light_dir = [raw_dir[0] / dir_len, raw_dir[1] / dir_len, raw_dir[2] / dir_len];

        let has_albedo = frame.albedo_srv.is_some() && frame.albedo_w > 0 && frame.albedo_h > 0;
        let has_normal = has_albedo && frame.normal_srv.is_some();
        let has_spec = has_albedo && frame.spec_srv.is_some();
        let light_data = LightCB {
            inv_proj,
            viewport: [1.0 / w as f32, 1.0 / h as f32, frame.z_min, frame.z_max],
            depth_info: [
                frame.depth_w as f32 / w as f32,
                frame.depth_h as f32 / h as f32,
                frame.depth_w.saturating_sub(1) as f32,
                frame.depth_h.saturating_sub(1) as f32,
            ],
            albedo_info: if has_albedo {
                [
                    frame.albedo_w as f32 / w as f32,
                    frame.albedo_h as f32 / h as f32,
                    frame.albedo_w.saturating_sub(1) as f32,
                    frame.albedo_h.saturating_sub(1) as f32,
                ]
            } else {
                [0.0; 4]
            },
            light_origin: [origin[0], origin[1], origin[2], max_range],
            light_dir: [light_dir[0], light_dir[1], light_dir[2], power * equip_ease],
            cone: [
                in_in.to_radians().cos(),
                in_out.to_radians().cos(),
                sp_in.to_radians().cos(),
                sp_out.to_radians().cos(),
            ],
            tint: [tint_rgb[0], tint_rgb[1], tint_rgb[2], haze_strength],
            atten: [k_lin, k_quad, night_boost, if has_albedo { 1.0 } else { 0.0 }],
            extra: [
                t,
                if frame.albedo_linear { 1.0 } else { 0.0 },
                if has_normal { 1.0 } else { 0.0 },
                if has_spec { 1.0 } else { 0.0 },
            ],
            interior: [0.0; 4],
        };

        // SAFETY: live immediate context, RTV, and SRVs on the game's render thread; state restored via DeviceContextState.
        unsafe {
            if let Some((ref copy_tex, _)) = scene_copy {
                context.CopyResource(copy_tex, backbuffer);
            }

            let _state_guard = crate::d3d::D3dStateGuard::save(context);

            let vp = D3D11_VIEWPORT {
                TopLeftX: 0.0,
                TopLeftY: 0.0,
                Width: w as f32,
                Height: h as f32,
                MinDepth: 0.0,
                MaxDepth: 1.0,
            };
            context.RSSetViewports(Some(&[vp]));
            context.RSSetState(&self.raster);
            context.OMSetBlendState(&self.blend_off, None, 0xFFFF_FFFF);

            // Pass 1: Deferred 3D PBR tactical spotlight + volumetric air beam over scene copy.
            if let Some((_, scene_srv)) = scene_copy {
                let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
                if context.Map(&self.light_cb, 0, D3D11_MAP_WRITE_DISCARD, 0, Some(&mut mapped)).is_ok() {
                    std::ptr::copy_nonoverlapping(&light_data, mapped.pData as *mut LightCB, 1);
                    context.Unmap(&self.light_cb, 0);

                    context.OMSetRenderTargets(Some(&[Some(rtv.clone())]), None);
                    context.OMSetDepthStencilState(&self.depth_off, 0);
                    context.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
                    context.IASetInputLayout(None);
                    context.VSSetShader(&self.light_vs, None);
                    context.PSSetShader(&self.light_ps, None);
                    context.PSSetShaderResources(
                        0,
                        Some(&[
                            Some(frame.depth_srv.clone()),
                            Some(scene_srv),
                            frame.albedo_srv.cloned(),
                            frame.normal_srv.cloned(),
                            frame.spec_srv.cloned(),
                        ]),
                    );
                    context.PSSetConstantBuffers(0, Some(&[Some(self.light_cb.clone())]));
                    context.Draw(3, 0);
                    context.PSSetShaderResources(0, Some(&[None, None, None, None, None]));
                }
            }

            // Pass 2: Sculpted 3D handheld tactical flashlight in 1st-person view.
            if draw_torch
                && first_person
                && let Some(dsv) = local_dsv
            {
                context.ClearDepthStencilView(&dsv, D3D11_CLEAR_DEPTH.0 as u32, 1.0, 0);
                let aspect = w as f32 / h.max(1) as f32;
                let torch_proj = make_torch_proj(aspect);
                let torch_pos = [
                    0.195 + bob_x * 1.15,
                    -0.145 - bob_y * 1.15 - (1.0 - equip_ease) * 0.16,
                    -0.31 + click_t * 0.008,
                ];
                let torch_mv = make_torch_mv(
                    torch_pos,
                    0.18 + sway_yaw * 1.4,
                    0.07 + sway_pitch * 1.3 - click_t * 0.04,
                    -0.08 - bob_x * 2.2,
                );
                let torch_mvp = mat_mul(&torch_proj, &torch_mv);
                let torch_data = TorchCB {
                    mvp: torch_mvp,
                    mv: torch_mv,
                    tint: [tint_rgb[0], tint_rgb[1], tint_rgb[2], power],
                    params: [click_t, frame.daylight, (mode as u8) as f32, t],
                };
                let mut tmapped = D3D11_MAPPED_SUBRESOURCE::default();
                if context.Map(&self.torch_cb, 0, D3D11_MAP_WRITE_DISCARD, 0, Some(&mut tmapped)).is_ok() {
                    std::ptr::copy_nonoverlapping(&torch_data, tmapped.pData as *mut TorchCB, 1);
                    context.Unmap(&self.torch_cb, 0);

                    context.OMSetRenderTargets(Some(&[Some(rtv.clone())]), Some(&dsv));
                    context.OMSetDepthStencilState(&self.depth_le, 0);
                    context.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
                    context.IASetInputLayout(&self.torch_layout);
                    let stride = std::mem::size_of::<TorchVertex>() as u32;
                    let offset = 0u32;
                    context.IASetVertexBuffers(0, 1, Some(&Some(self.torch_vb.clone())), Some(&stride), Some(&offset));
                    context.VSSetShader(&self.torch_vs, None);
                    context.PSSetShader(&self.torch_ps, None);
                    context.VSSetConstantBuffers(0, Some(&[Some(self.torch_cb.clone())]));
                    context.PSSetConstantBuffers(0, Some(&[Some(self.torch_cb.clone())]));
                    context.Draw(self.torch_vert_count, 0);
                }
            }

            context.OMSetRenderTargets(Some(&[None]), None);
        }
    }
}

impl FlashlightRenderer {
    /// The cab's ceiling light (`cab_light`): the beam's light pass with a lamp that shines every way, from its place
    /// in the cab, no haze, over the game's finished picture.
    fn render_lamp(
        &mut self,
        context: &ID3D11DeviceContext,
        backbuffer: &ID3D11Texture2D,
        bb_desc: &D3D11_TEXTURE2D_DESC,
        rtv: &ID3D11RenderTargetView,
        frame: &FlashlightRenderFrame<'_>,
        lamp: &crate::cab_light::Lamp,
    ) {
        let Some(inv_proj) = invert_m4(&frame.proj) else { return };
        let (w, h) = (bb_desc.Width, bb_desc.Height);
        if w == 0 || h == 0 || frame.depth_w == 0 || frame.depth_h == 0 {
            return;
        }
        let Some((copy_tex, scene_srv)) = self.ensure_scene_copy(w, h, bb_desc.Format) else { return };
        // Night or a dark cab: as the flashlight, stronger the darker it is outside.
        let night_factor = 1.0 - ((frame.daylight - 0.20) / 0.80).clamp(0.0, 1.0);
        let night_boost = 0.36 + 0.84 * night_factor;
        let has_albedo = frame.albedo_srv.is_some() && frame.albedo_w > 0 && frame.albedo_h > 0;
        let has_normal = has_albedo && frame.normal_srv.is_some();
        let has_spec = has_albedo && frame.spec_srv.is_some();
        let t = Instant::now().saturating_duration_since(self.epoch).as_secs_f32();
        let light_data = LightCB {
            inv_proj,
            viewport: [1.0 / w as f32, 1.0 / h as f32, frame.z_min, frame.z_max],
            depth_info: [
                frame.depth_w as f32 / w as f32,
                frame.depth_h as f32 / h as f32,
                frame.depth_w.saturating_sub(1) as f32,
                frame.depth_h.saturating_sub(1) as f32,
            ],
            albedo_info: if has_albedo {
                [
                    frame.albedo_w as f32 / w as f32,
                    frame.albedo_h as f32 / h as f32,
                    frame.albedo_w.saturating_sub(1) as f32,
                    frame.albedo_h.saturating_sub(1) as f32,
                ]
            } else {
                [0.0; 4]
            },
            light_origin: [lamp.at[0], lamp.at[1], lamp.at[2], lamp.reach],
            // Any direction: the cone's edges past every angle (a lamp, not a beam).
            light_dir: [0.0, -1.0, 0.0, lamp.power],
            cone: [-1.0, -3.0, -1.0, -3.0],
            tint: [lamp.tint[0], lamp.tint[1], lamp.tint[2], 0.0],
            atten: [LAMP_K_LIN, LAMP_K_QUAD, night_boost, if has_albedo { 1.0 } else { 0.0 }],
            extra: [
                t,
                if frame.albedo_linear { 1.0 } else { 0.0 },
                if has_normal { 1.0 } else { 0.0 },
                if has_spec { 1.0 } else { 0.0 },
            ],
            // Measured 2026-12-06 (the log): the world's range 0.01..0.90, and the interior's projection's depth past
            // it (in the cab, the light read with the world's range put the dash 10 cm from the eye).
            interior: [1.0, frame.z_max, 1.0, 0.0],
        };
        // SAFETY: live immediate context, RTV, and SRVs on the game's render thread; state restored via DeviceContextState.
        unsafe {
            context.CopyResource(&copy_tex, backbuffer);
            let _state_guard = crate::d3d::D3dStateGuard::save(context);
            let vp = D3D11_VIEWPORT { TopLeftX: 0.0, TopLeftY: 0.0, Width: w as f32, Height: h as f32, MinDepth: 0.0, MaxDepth: 1.0 };
            context.RSSetViewports(Some(&[vp]));
            context.RSSetState(&self.raster);
            context.OMSetBlendState(&self.blend_off, None, 0xFFFF_FFFF);
            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            if context.Map(&self.light_cb, 0, D3D11_MAP_WRITE_DISCARD, 0, Some(&mut mapped)).is_ok() {
                std::ptr::copy_nonoverlapping(&light_data, mapped.pData as *mut LightCB, 1);
                context.Unmap(&self.light_cb, 0);
                context.OMSetRenderTargets(Some(&[Some(rtv.clone())]), None);
                context.OMSetDepthStencilState(&self.depth_off, 0);
                context.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
                context.IASetInputLayout(None);
                context.VSSetShader(&self.light_vs, None);
                context.PSSetShader(&self.light_ps, None);
                context.PSSetShaderResources(
                    0,
                    Some(&[
                        Some(frame.depth_srv.clone()),
                        Some(scene_srv),
                        frame.albedo_srv.cloned(),
                        frame.normal_srv.cloned(),
                        frame.spec_srv.cloned(),
                    ]),
                );
                context.PSSetConstantBuffers(0, Some(&[Some(self.light_cb.clone())]));
                context.Draw(3, 0);
                context.PSSetShaderResources(0, Some(&[None, None, None, None, None]));
            }
            context.OMSetRenderTargets(Some(&[None]), None);
        }
    }
    /// Indoor warm room fill light for underground rooms (hotel & convenience store) at night: uses world depth +
    /// G-buffer albedo/normals with `interior.w = 1.0` so ONLY dark dynamic characters (player, receptionist, clerk)
    /// receive soft overhead indoor lighting while baked room walls remain untouched.
    fn render_indoor(
        &mut self,
        context: &ID3D11DeviceContext,
        backbuffer: &ID3D11Texture2D,
        bb_desc: &D3D11_TEXTURE2D_DESC,
        rtv: &ID3D11RenderTargetView,
        frame: &FlashlightRenderFrame<'_>,
    ) {
        let night_factor = 1.0 - ((frame.daylight - 0.20) / 0.80).clamp(0.0, 1.0);
        if night_factor <= 0.02 {
            return;
        }
        let Some(inv_proj) = invert_m4(&frame.proj) else { return };
        let (w, h) = (bb_desc.Width, bb_desc.Height);
        if w == 0 || h == 0 || frame.depth_w == 0 || frame.depth_h == 0 {
            return;
        }
        let Some((copy_tex, scene_srv)) = self.ensure_scene_copy(w, h, bb_desc.Format) else { return };
        let has_albedo = frame.albedo_srv.is_some() && frame.albedo_w > 0 && frame.albedo_h > 0;
        let has_normal = has_albedo && frame.normal_srv.is_some();
        let has_spec = has_albedo && frame.spec_srv.is_some();
        let t = Instant::now().saturating_duration_since(self.epoch).as_secs_f32();
        let light_data = LightCB {
            inv_proj,
            viewport: [1.0 / w as f32, 1.0 / h as f32, frame.z_min, frame.z_max],
            depth_info: [
                frame.depth_w as f32 / w as f32,
                frame.depth_h as f32 / h as f32,
                frame.depth_w.saturating_sub(1) as f32,
                frame.depth_h.saturating_sub(1) as f32,
            ],
            albedo_info: if has_albedo {
                [
                    frame.albedo_w as f32 / w as f32,
                    frame.albedo_h as f32 / h as f32,
                    frame.albedo_w.saturating_sub(1) as f32,
                    frame.albedo_h.saturating_sub(1) as f32,
                ]
            } else {
                [0.0; 4]
            },
            light_origin: [0.0, 1.8, -1.5, 16.0],
            light_dir: [0.0, -1.0, 0.0, 0.72],
            cone: [-1.0, -3.0, -1.0, -3.0],
            tint: [1.0, 0.92, 0.80, 0.0],
            atten: [0.03, 0.005, night_factor, if has_albedo { 1.0 } else { 0.0 }],
            extra: [
                t,
                if frame.albedo_linear { 1.0 } else { 0.0 },
                if has_normal { 1.0 } else { 0.0 },
                if has_spec { 1.0 } else { 0.0 },
            ],
            // World depth (`x = 0.0`), indoor dark-model fill mask (`w = 1.0`).
            interior: [0.0, frame.z_max, 1.0, 1.0],
        };
        // SAFETY: live immediate context, RTV, and SRVs on the game's render thread; state restored via DeviceContextState.
        unsafe {
            context.CopyResource(&copy_tex, backbuffer);
            let _state_guard = crate::d3d::D3dStateGuard::save(context);
            let vp = D3D11_VIEWPORT { TopLeftX: 0.0, TopLeftY: 0.0, Width: w as f32, Height: h as f32, MinDepth: 0.0, MaxDepth: 1.0 };
            context.RSSetViewports(Some(&[vp]));
            context.RSSetState(&self.raster);
            context.OMSetBlendState(&self.blend_off, None, 0xFFFF_FFFF);
            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            if context.Map(&self.light_cb, 0, D3D11_MAP_WRITE_DISCARD, 0, Some(&mut mapped)).is_ok() {
                std::ptr::copy_nonoverlapping(&light_data, mapped.pData as *mut LightCB, 1);
                context.Unmap(&self.light_cb, 0);
                context.OMSetRenderTargets(Some(&[Some(rtv.clone())]), None);
                context.OMSetDepthStencilState(&self.depth_off, 0);
                context.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
                context.IASetInputLayout(None);
                context.VSSetShader(&self.light_vs, None);
                context.PSSetShader(&self.light_ps, None);
                context.PSSetShaderResources(
                    0,
                    Some(&[
                        Some(frame.depth_srv.clone()),
                        Some(scene_srv),
                        frame.albedo_srv.cloned(),
                        frame.normal_srv.cloned(),
                        frame.spec_srv.cloned(),
                    ]),
                );
                context.PSSetConstantBuffers(0, Some(&[Some(self.light_cb.clone())]));
                context.Draw(3, 0);
                context.PSSetShaderResources(0, Some(&[None, None, None, None, None]));
            }
            context.OMSetRenderTargets(Some(&[None]), None);
        }
    }
}

/// Draws warm indoor ceiling fill lighting for underground rooms (hotel & convenience store) at night.
///
/// # Safety
/// Must be called on the game's render thread inside `Present` with a live `IDXGISwapChain`.
pub unsafe fn render_indoor_on_present(swapchain: &IDXGISwapChain, frame: &FlashlightRenderFrame<'_>) {
    if frame.depth_w == 0 || frame.depth_h == 0 {
        return;
    }
    // SAFETY: live swapchain on the game's render thread.
    unsafe {
        let Ok(device) = swapchain.GetDevice::<ID3D11Device>() else { return };
        let Ok(context) = device.GetImmediateContext() else { return };
        let Ok(backbuffer) = swapchain.GetBuffer::<ID3D11Texture2D>(0) else { return };
        let mut bb_desc = D3D11_TEXTURE2D_DESC::default();
        backbuffer.GetDesc(&mut bb_desc);
        if bb_desc.Width == 0 || bb_desc.Height == 0 {
            return;
        }
        let mut guard = RENDERER.lock().unwrap_or_else(|e| e.into_inner());
        let needs_init = match guard.as_ref() {
            None => true,
            Some(Ok(r)) => r.device != device,
            Some(Err(())) => false,
        };
        if needs_init {
            *guard = Some(FlashlightRenderer::new(&device).map_err(|e| {
                log!("flashlight: failed to init D3D11 renderer: {e}");
            }));
        }
        let Some(Ok(r)) = guard.as_mut() else { return };
        let mut rtv: Option<ID3D11RenderTargetView> = None;
        if device.CreateRenderTargetView(&backbuffer, None, Some(&mut rtv)).is_err() {
            return;
        }
        let Some(rtv) = rtv else { return };
        r.render_indoor(&context, &backbuffer, &bb_desc, &rtv, frame);
    }
}

/// The ceiling light's fall with distance (`1 / (1 + k_lin d + k_quad d²)`): a small lamp, most of it within a metre
/// or two.
const LAMP_K_LIN: f32 = 0.35;
const LAMP_K_QUAD: f32 = 0.55;

/// Draws the cab's ceiling light over the game's picture (with the flashlight's renderer), BEFORE `dirt_render`.
///
/// # Safety
/// Must be called on the game's render thread inside `Present` with a live `IDXGISwapChain`.
pub unsafe fn render_lamp_on_present(
    swapchain: &IDXGISwapChain,
    frame: &FlashlightRenderFrame<'_>,
    lamp: &crate::cab_light::Lamp,
) {
    if frame.depth_w == 0 || frame.depth_h == 0 {
        return;
    }
    // SAFETY: live swapchain on the game's render thread.
    unsafe {
        let Ok(device) = swapchain.GetDevice::<ID3D11Device>() else { return };
        let Ok(context) = device.GetImmediateContext() else { return };
        let Ok(backbuffer) = swapchain.GetBuffer::<ID3D11Texture2D>(0) else { return };
        let mut bb_desc = D3D11_TEXTURE2D_DESC::default();
        backbuffer.GetDesc(&mut bb_desc);
        if bb_desc.Width == 0 || bb_desc.Height == 0 {
            return;
        }
        let mut guard = RENDERER.lock().unwrap_or_else(|e| e.into_inner());
        let needs_init = match guard.as_ref() {
            None => true,
            Some(Ok(r)) => r.device != device,
            Some(Err(())) => false,
        };
        if needs_init {
            *guard = Some(FlashlightRenderer::new(&device).map_err(|e| {
                log!("flashlight: failed to init D3D11 renderer: {e}");
            }));
        }
        let Some(Ok(r)) = guard.as_mut() else { return };
        let mut rtv: Option<ID3D11RenderTargetView> = None;
        if device.CreateRenderTargetView(&backbuffer, None, Some(&mut rtv)).is_err() {
            return;
        }
        let Some(rtv) = rtv else { return };
        r.render_lamp(&context, &backbuffer, &bb_desc, &rtv, frame, lamp);
    }
}

/// Whether the G-buffer's targets are wanted this frame (flashlight, cab ceiling light, or indoor room night fill).
pub fn wants_gbuffer() -> bool {
    is_active() || crate::cab_light::is_on() || crate::rain::is_indoors()
}

unsafe fn render_passes_on_present(
    swapchain: &IDXGISwapChain,
    frame: &FlashlightRenderFrame<'_>,
    draw_beam: bool,
    draw_torch: bool,
) {
    if !is_active() || frame.depth_w == 0 || frame.depth_h == 0 {
        return;
    }
    let first_person = FIRST_PERSON.load(Ordering::Acquire);
    if !draw_beam && (!draw_torch || !first_person) {
        return;
    }
    // SAFETY: live swapchain on the game's render thread.
    unsafe {
        let Ok(device) = swapchain.GetDevice::<ID3D11Device>() else { return };
        let Ok(context) = device.GetImmediateContext() else { return };
        let Ok(backbuffer) = swapchain.GetBuffer::<ID3D11Texture2D>(0) else { return };
        let mut bb_desc = D3D11_TEXTURE2D_DESC::default();
        backbuffer.GetDesc(&mut bb_desc);
        if bb_desc.Width == 0 || bb_desc.Height == 0 {
            return;
        }

        let mut guard = RENDERER.lock().unwrap_or_else(|e| e.into_inner());
        let needs_init = match guard.as_ref() {
            None => true,
            Some(Ok(r)) => r.device != device,
            Some(Err(())) => false,
        };
        if needs_init {
            *guard = Some(FlashlightRenderer::new(&device).map_err(|e| {
                log!("flashlight: failed to init D3D11 renderer: {e}");
            }));
        }
        let Some(Ok(r)) = guard.as_mut() else { return };

        let mut rtv: Option<ID3D11RenderTargetView> = None;
        if device.CreateRenderTargetView(&backbuffer, None, Some(&mut rtv)).is_err() {
            return;
        }
        let Some(rtv) = rtv else { return };

        r.render_into_rtv(&context, &backbuffer, &bb_desc, &rtv, frame, first_person, beam_mode(), draw_beam, draw_torch);
    }
}

/// Renders Pass 1 (deferred PBR spotlight beam) during `Present`, BEFORE `dirt_render` so vehicle dirt is lit by the beam.
///
/// # Safety
/// Must be called on the game's render thread inside `Present` with a live `IDXGISwapChain`.
pub unsafe fn render_beam_on_present(swapchain: &IDXGISwapChain, frame: &FlashlightRenderFrame<'_>) {
    // SAFETY: forwarded to render_passes_on_present on the game's render thread.
    unsafe { render_passes_on_present(swapchain, frame, true, false) };
}

/// Renders Pass 2 (1st-person sculpted 3D tactical flashlight) during `Present`, AFTER `dirt_render`.
///
/// # Safety
/// Must be called on the game's render thread inside `Present` with a live `IDXGISwapChain`.
pub unsafe fn render_torch_on_present(swapchain: &IDXGISwapChain, frame: &FlashlightRenderFrame<'_>) {
    // SAFETY: forwarded to render_passes_on_present on the game's render thread.
    unsafe { render_passes_on_present(swapchain, frame, false, true) };
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::Graphics::Direct3D11::D3D11_SDK_VERSION;
    use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_WARP;
    use windows::Win32::Graphics::Direct3D11::{
        D3D11_BIND_RENDER_TARGET, D3D11_CPU_ACCESS_READ, D3D11_MAP_READ, D3D11_USAGE_STAGING, D3D11CreateDevice,
    };
    use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_R32_FLOAT, DXGI_FORMAT_R32_TYPELESS};

    #[test]
    fn flashlight_shaders_compile_and_illuminate_night_wall_without_lighting_sky_on_warp() {
        // SAFETY: self-contained software WARP D3D11 device for offline GPU shader verification.
        unsafe {
            let mut device = None;
            let mut context = None;
            D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_WARP,
                windows::Win32::Foundation::HMODULE::default(),
                windows::Win32::Graphics::Direct3D11::D3D11_CREATE_DEVICE_FLAG(0),
                None,
                D3D11_SDK_VERSION,
                Some(&mut device),
                None,
                Some(&mut context),
            )
            .unwrap();
            let device = device.unwrap();
            let context = context.unwrap();

            let (w, h) = (64u32, 64u32);
            let color_desc = D3D11_TEXTURE2D_DESC {
                Width: w,
                Height: h,
                MipLevels: 1,
                ArraySize: 1,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                Usage: D3D11_USAGE_DEFAULT,
                BindFlags: (D3D11_BIND_RENDER_TARGET | D3D11_BIND_SHADER_RESOURCE).0 as u32,
                ..Default::default()
            };
            let mut color_tex = None;
            device.CreateTexture2D(&color_desc, None, Some(&mut color_tex)).unwrap();
            let color_tex = color_tex.unwrap();
            let mut rtv = None;
            device.CreateRenderTargetView(&color_tex, None, Some(&mut rtv)).unwrap();
            let rtv = rtv.unwrap();

            // Simulate crushed pitch-black midnight backbuffer (`R=3, G=3, B=4` grey/black!) while G-buffer diffuse
            // albedo holds the true full-color red DAF paint (`R=170, G=16, B=16`)!
            context.ClearRenderTargetView(&rtv, &[0.012, 0.012, 0.016, 1.0]);

            let albedo_init = vec![[170u8, 16u8, 16u8, 255u8]; (w * h) as usize];
            let mut albedo_tex = None;
            device
                .CreateTexture2D(
                    &D3D11_TEXTURE2D_DESC {
                        Width: w,
                        Height: h,
                        MipLevels: 1,
                        ArraySize: 1,
                        Format: DXGI_FORMAT_R8G8B8A8_UNORM,
                        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                        Usage: D3D11_USAGE_DEFAULT,
                        BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
                        ..Default::default()
                    },
                    Some(&D3D11_SUBRESOURCE_DATA {
                        pSysMem: albedo_init.as_ptr() as *const c_void,
                        SysMemPitch: w * 4,
                        SysMemSlicePitch: 0,
                    }),
                    Some(&mut albedo_tex),
                )
                .unwrap();
            let albedo_tex = albedo_tex.unwrap();
            let mut albedo_srv = None;
            device.CreateShaderResourceView(&albedo_tex, None, Some(&mut albedo_srv)).unwrap();
            let albedo_srv = albedo_srv.unwrap();

            // Create reversed-Z depth texture: center block at ~4 m (rawD = 0.0625), corners = sky (rawD = 0.01).
            let mut depth_init = vec![0.01f32; (w * h) as usize];
            for y in 16..48 {
                for x in 16..48 {
                    depth_init[(y * w + x) as usize] = 0.0725;
                }
            }
            let mut depth_tex = None;
            device
                .CreateTexture2D(
                    &D3D11_TEXTURE2D_DESC {
                        Width: w,
                        Height: h,
                        MipLevels: 1,
                        ArraySize: 1,
                        Format: DXGI_FORMAT_R32_TYPELESS,
                        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                        Usage: D3D11_USAGE_DEFAULT,
                        BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
                        ..Default::default()
                    },
                    Some(&D3D11_SUBRESOURCE_DATA {
                        pSysMem: depth_init.as_ptr() as *const c_void,
                        SysMemPitch: w * 4,
                        SysMemSlicePitch: 0,
                    }),
                    Some(&mut depth_tex),
                )
                .unwrap();
            let depth_tex = depth_tex.unwrap();
            let mut depth_srv = None;
            device
                .CreateShaderResourceView(
                    &depth_tex,
                    Some(&D3D11_SHADER_RESOURCE_VIEW_DESC {
                        Format: DXGI_FORMAT_R32_FLOAT,
                        ViewDimension: D3D_SRV_DIMENSION_TEXTURE2D,
                        Anonymous: D3D11_SHADER_RESOURCE_VIEW_DESC_0 {
                            Texture2D: D3D11_TEX2D_SRV { MostDetailedMip: 0, MipLevels: 1 },
                        },
                    }),
                    Some(&mut depth_srv),
                )
                .unwrap();
            let depth_srv = depth_srv.unwrap();

            let mut renderer = FlashlightRenderer::new(&device).unwrap();
            let proj: M4 = [[1.2, 0.0, 0.0, 0.0], [0.0, 1.2, 0.0, 0.0], [0.0, 0.0, 0.000125, 0.25], [0.0, 0.0, -1.0, 0.0]];
            let frame = FlashlightRenderFrame {
                proj,
                depth_srv: &depth_srv,
                depth_w: w,
                depth_h: h,
                albedo_srv: Some(&albedo_srv),
                albedo_w: w,
                albedo_h: h,
                albedo_linear: false,
                normal_srv: None,
                spec_srv: None,
                z_min: 0.01,
                z_max: 0.90,
                daylight: 0.20,
                rain_mist: 0.0,
            };
            // Ensure equip ease is fully raised for test.
            *EQUIP_EPOCH.lock().unwrap_or_else(|e| e.into_inner()) = None;
            renderer.render_into_rtv(&context, &color_tex, &color_desc, &rtv, &frame, true, BeamMode::Normal, true, true);

            let mut staging = None;
            device
                .CreateTexture2D(
                    &D3D11_TEXTURE2D_DESC {
                        Usage: D3D11_USAGE_STAGING,
                        BindFlags: 0,
                        CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
                        ..color_desc
                    },
                    None,
                    Some(&mut staging),
                )
                .unwrap();
            let staging = staging.unwrap();
            context.CopyResource(&staging, &color_tex);
            let mut rm = D3D11_MAPPED_SUBRESOURCE::default();
            context.Map(&staging, 0, D3D11_MAP_READ, 0, Some(&mut rm)).unwrap();
            let pitch = rm.RowPitch as usize;
            let bytes = std::slice::from_raw_parts(rm.pData as *const u8, pitch * h as usize);
            let px = |x: usize, y: usize| -> [u8; 4] {
                let off = y * pitch + x * 4;
                [bytes[off], bytes[off + 1], bytes[off + 2], bytes[off + 3]]
            };
            let center_wall = px(32, 32); // BGRA: should be strongly lit red (R >> original 20)
            let sky_corner = px(2, 2);    // BGRA: far outside cone + sky -> unchanged (~[5, 5, 20])
            context.Unmap(&staging, 0);

            assert!(
                center_wall[2] > 160 && center_wall[2] > center_wall[1].saturating_mul(2),
                "flashlight must reveal vivid true red from G-buffer albedo even on crushed midnight backbuffer, got BGRA={center_wall:?}"
            );
            assert!(
                sky_corner[2] <= 10 && sky_corner[1] <= 10,
                "far sky corner outside cone must stay dark/unlit, got BGRA={sky_corner:?}"
            );

            // The asphalt by day with SnowyMoon (owner 2026-12-22: "the light comes out pink"): its RT1 holds the
            // road's codes (30, 0.07, 10), not a reflectance. The light on it stays the lamp's own.
            let flat = |rgba: [f32; 4]| {
                let init = vec![rgba; (w * h) as usize];
                let (mut tex, mut srv) = (None, None);
                let desc = D3D11_TEXTURE2D_DESC {
                    Width: w,
                    Height: h,
                    MipLevels: 1,
                    ArraySize: 1,
                    Format: DXGI_FORMAT_R32G32B32A32_FLOAT,
                    SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                    Usage: D3D11_USAGE_DEFAULT,
                    BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
                    ..Default::default()
                };
                let data = D3D11_SUBRESOURCE_DATA { pSysMem: init.as_ptr().cast(), SysMemPitch: w * 16, SysMemSlicePitch: 0 };
                device.CreateTexture2D(&desc, Some(&data), Some(&mut tex)).unwrap();
                device.CreateShaderResourceView(&tex.unwrap(), None, Some(&mut srv)).unwrap();
                srv.unwrap()
            };
            let (asphalt, codes) = (flat([0.0865, 0.0808, 0.0780, 0.0]), flat([30.0, 0.0734, 10.0, 15.0]));
            context.ClearRenderTargetView(&rtv, &[0.38, 0.37, 0.37, 1.0]);
            let road =
                FlashlightRenderFrame { albedo_srv: Some(&asphalt), albedo_linear: true, spec_srv: Some(&codes), ..frame };
            renderer.render_into_rtv(&context, &color_tex, &color_desc, &rtv, &road, true, BeamMode::Normal, true, false);
            context.CopyResource(&staging, &color_tex);
            context.Map(&staging, 0, D3D11_MAP_READ, 0, Some(&mut rm)).unwrap();
            // Every lit point, not the centre alone (so bright there that any colour ends white).
            let pitch = rm.RowPitch as usize;
            let bytes = std::slice::from_raw_parts(rm.pData as *const u8, pitch * h as usize);
            let points = (17..47).flat_map(|y| (17..47).map(move |x| y * pitch + x * 4));
            let lit: Vec<[u8; 3]> = points.map(|at| [bytes[at], bytes[at + 1], bytes[at + 2]]).collect();
            context.Unmap(&staging, 0);
            let pinkest = lit.iter().max_by_key(|[_, green, red]| red.saturating_sub(*green)).unwrap();
            assert!(
                pinkest[2].saturating_sub(pinkest[1]) < 25 && lit.iter().any(|[_, green, _]| *green > 110),
                "asphalt lit by the lamp must not turn pink, got BGR={pinkest:?}"
            );
        }
    }
}
