//! Per-Piece Deferred GPU Dirt & Mud Renderer (D3D11).
//!
//! Instead of projecting a rigid bounding box over the truck (which stains adjacent curbs/roads and
//! slides over moving wheels, fuel tanks, and cab suspension), this renderer tags **only** the actual
//! `DrawIndexed` / `DrawIndexedInstanced` calls belonging to the player's truck and coupled trailers
//! during the game's G-buffer pass:
//!
//! 1. **Per-Piece Tag Pass (G-buffer)**: right after each vehicle piece draw, we re-invoke the exact
//!    same draw with the game's own Vertex Shader & Depth Buffer (`DepthFunc = EQUAL`, `DepthWrite = OFF`)
//!    and a tiny 2-target Pixel Shader that writes:
//!    - `piece_pos_tex` (`RGBA16F`): `rgb = inv(piece_mv) * viewPos` (3D coordinate glued to THAT piece!),
//!      `a = unit_idx + 1.0`.
//!    - `piece_depth_tex` (`R32F`): `r = SV_Position.z` (exact piece depth for foreground occlusion).
//! 2. **Final Composite Pass (`Present`)**: a single fullscreen triangle samples `piece_pos_tex`,
//!    `piece_depth_tex`, and the final `SAVED_DEPTH`:
//!    - Pixels not tagged (`a < 0.5`: curbs, road, grass, traffic) are discarded immediately.
//!    - Pixels occluded by a foreground object drawn later (`|rawD - pieceDepth| > 0.0008`) are discarded.
//!    - Vehicle pixels evaluate procedural triplanar dust, mud splatters, and grime directly in
//!      `pieceLocal` space — so dirt rotates/steers/lifts with every wheel, sways with the cab, moves
//!      with every tank/fender/accessory, and works on 100% of stock trucks, trailers, and locked mods!

use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Mutex;

use windows::Win32::Graphics::Direct3D::Fxc::D3DCompile;
use windows::Win32::Graphics::Direct3D::{D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST, ID3DBlob};
use windows::Win32::Graphics::Direct3D11::{
    D3D11_BIND_CONSTANT_BUFFER, D3D11_BIND_RENDER_TARGET, D3D11_BIND_SHADER_RESOURCE, D3D11_BLEND_DESC,
    D3D11_BLEND_INV_SRC_ALPHA, D3D11_BLEND_ONE, D3D11_BLEND_OP_ADD, D3D11_BLEND_SRC_ALPHA, D3D11_BOX,
    D3D11_BUFFER_DESC, D3D11_COLOR_WRITE_ENABLE_ALL, D3D11_COMPARISON_EQUAL, D3D11_COMPARISON_GREATER,
    D3D11_COMPARISON_GREATER_EQUAL, D3D11_COMPARISON_LESS, D3D11_COMPARISON_LESS_EQUAL, D3D11_CULL_NONE, D3D11_DEPTH_STENCIL_DESC, D3D11_DEPTH_WRITE_MASK_ZERO, D3D11_FILL_SOLID,
    D3D11_CPU_ACCESS_READ, D3D11_FILTER_MIN_MAG_MIP_LINEAR, D3D11_MAP_FLAG_DO_NOT_WAIT, D3D11_MAP_READ,
    D3D11_MAP_WRITE_DISCARD, D3D11_USAGE_STAGING, D3D11_MAPPED_SUBRESOURCE, D3D11_RASTERIZER_DESC,
    D3D11_RENDER_TARGET_BLEND_DESC, D3D11_SAMPLER_DESC, D3D11_TEXTURE_ADDRESS_CLAMP,
    D3D11_TEXTURE2D_DESC, D3D11_TEXTURE3D_DESC, D3D11_USAGE_DEFAULT, D3D11_USAGE_DYNAMIC, D3D11_VIEWPORT,
    ID3D11BlendState, ID3D11Buffer, ID3D11DepthStencilState, ID3D11DepthStencilView, ID3D11Device, ID3D11DeviceContext, ID3D11DeviceContext1, ID3D11PixelShader, ID3D11RasterizerState, ID3D11RenderTargetView,
    ID3D11SamplerState, ID3D11ShaderResourceView, ID3D11Texture2D, ID3D11Texture3D, ID3D11VertexShader,
    };
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_FORMAT_R8G8_UNORM, DXGI_FORMAT_R32_FLOAT, DXGI_FORMAT_R32G32B32A32_FLOAT, DXGI_SAMPLE_DESC,
};
use windows::Win32::Graphics::Dxgi::IDXGISwapChain;
use windows::core::{Interface, PCSTR, s};

use crate::dirt::UnitDirt;
use crate::log;

pub type M4 = [[f32; 4]; 4];

pub const MAX_UNITS: usize = 5;

static IN_DRAW: AtomicBool = AtomicBool::new(false);
static HAS_ACTIVE_PIECE: AtomicBool = AtomicBool::new(false);
static TAGGED_THIS_FRAME: AtomicU32 = AtomicU32::new(0);
static PASS_READY: AtomicBool = AtomicBool::new(false);
static CLEARED_THIS_FRAME: AtomicBool = AtomicBool::new(false);

/// `work`, its draws the plugin's own (the hooks leave them alone).
pub(crate) fn while_drawing(work: impl FnOnce()) {
    IN_DRAW.store(true, Ordering::Release);
    work();
    IN_DRAW.store(false, Ordering::Release);
}

pub fn in_draw() -> bool {
    IN_DRAW.load(Ordering::Acquire)
}

/// Whether the piece bound now was taken for a wheel (the probes' pixel count).
pub fn current_is_wheel() -> bool {
    CURRENT_PIECE.lock().unwrap_or_else(|e| e.into_inner()).is_some_and(|p| p.is_wheel)
}

pub fn has_active_piece() -> bool {
    HAS_ACTIVE_PIECE.load(Ordering::Acquire) && PASS_READY.load(Ordering::Acquire)
}

/// Whether a draw the geometry didn't match may still be tagged by its material (main G-buffer pass with the dirt
/// targets ready). [`tag_current_draw`] decides by the draw's pixel shader.
pub fn wants_material_tags() -> bool {
    PASS_READY.load(Ordering::Acquire)
        && MATERIAL_TAGS_ON.load(Ordering::Relaxed)
        && crate::brake_smoke::scene_capture::in_main_gbuffer()
}

/// Whether dirt (or "Ver peças") shows this frame, read once when the pass starts (not per draw).
static MATERIAL_TAGS_ON: AtomicBool = AtomicBool::new(false);

/// The tag id of a pixel recognised only by its material (`dirt_probe::vehicle_material`): which unit it is on is
/// decided per pixel by the composite, from the units' boxes.
const MATERIAL_TAG: f32 = 30.0;
/// The same, for a draw whose pivot was not by any unit (a mod's mudguards drawn so, owner's video 2026-12-04, or a
/// traffic car with the same shader): the composite takes only what lies well inside a unit's real body.
const MATERIAL_TAG_FAR: f32 = 31.0;
/// Added to either for a tyre's material ([`crate::dirt_probe::vehicle_material`]): the pixel is a wheel's.
const MATERIAL_TAG_WHEEL: f32 = 2.0;

/// The scene projection's inverse as the last matched piece had it (the same all frame), for material tags.
static LAST_INV_PROJ: Mutex<Option<M4>> = Mutex::new(None);

pub fn tagged_draws_this_frame() -> u32 {
    TAGGED_THIS_FRAME.load(Ordering::Relaxed)
}

/// Active vehicle piece identified from the latest `VSSetConstantBuffers1` (`b0`) during G-buffer rendering.
#[derive(Clone, Copy)]
pub struct ActivePiece {
    /// Unit index: `0` = tractor, `1..=4` = coupled trailers.
    pub unit_idx: u8,
    /// True ONLY when this draw belongs to a wheel/tire hub (prevents tread asphalt cleaning from ever
    /// touching fuel tanks, mudflaps, or fenders).
    pub is_wheel: bool,
    /// Inverse of this specific piece's GPU `MV` matrix (`pieceLocal = inv_piece_mv * viewPos`).
    pub inv_piece_mv: M4,
    /// Inverse of the scene projection matrix.
    pub inv_proj: M4,
}

static CURRENT_PIECE: Mutex<Option<ActivePiece>> = Mutex::new(None);

/// The draw bound now, unmatched, has its pivot in or by one of the units' boxes: only then may its material tag it
/// (owner's video, 2026-12-04: a traffic car behind the trailer and bushes by the cab, drawn with the same shader as a
/// mod truck's body, took its dirt). Reset by every [`set_current_piece`].
static MATERIAL_NEAR: AtomicBool = AtomicBool::new(false);

/// See [`MATERIAL_NEAR`].
pub fn set_material_near(near: bool) {
    MATERIAL_NEAR.store(near, Ordering::Release);
}

#[cfg(test)]
pub fn current_piece_for_test() -> Option<(u8, bool)> {
    CURRENT_PIECE.lock().unwrap_or_else(|e| e.into_inner()).map(|p| (p.unit_idx, p.is_wheel))
}

/// Sets (or clears) the currently bound vehicle piece during the G-buffer pass.
pub fn set_current_piece(piece: Option<ActivePiece>) {
    if piece.is_none() && !HAS_ACTIVE_PIECE.load(Ordering::Relaxed) {
        if MATERIAL_NEAR.load(Ordering::Relaxed) {
            MATERIAL_NEAR.store(false, Ordering::Release);
        }
        return;
    }
    if let Some(p) = piece.as_ref() {
        *LAST_INV_PROJ.lock().unwrap_or_else(|e| e.into_inner()) = Some(p.inv_proj);
    }
    HAS_ACTIVE_PIECE.store(piece.is_some(), Ordering::Release);
    MATERIAL_NEAR.store(false, Ordering::Release);
    *CURRENT_PIECE.lock().unwrap_or_else(|e| e.into_inner()) = piece;
}

/// Per-unit info passed at `Present` for height-gradient shading and dirt amounts.
#[derive(Clone, Copy)]
pub struct DirtUnitInfo {
    /// Vehicle chassis `MV` (used only to compute height `h` above ground for vertical mud/glass gradient).
    pub mv: M4,
    pub ground_y: f32,
    /// Tight physical chassis-space bounds `[min_x, max_x, min_z, max_z]` so stray road/curb geometry can never leak.
    pub bounds: [f32; 4],
    /// Where the body really ends at the back (`bounds` leave room past a guess): what's behind it isn't the trailer.
    pub rear_z: f32,
    pub dirt: UnitDirt,
}

/// Per-frame scene data passed from `brake_smoke::on_present`.
pub struct DirtScene<'a> {
    pub proj: M4,
    pub depth_srv: &'a ID3D11ShaderResourceView,
    pub depth_w: u32,
    pub depth_h: u32,
    pub z_min: f32,
    pub z_max: f32,
    /// Daylight illumination multiplier (`0.20` at night .. `1.0` in bright daylight).
    pub daylight: f32,
    /// `0.0..=1.0` active trailing road-dust cloud factor (only > 0 while driving on loose/dirt roads).
    pub road_dust: f32,
    /// Walking character `[x, z]` in truck chassis space (`[999.0, 999.0]` when in cab) so fallback cab paint
    /// coverage never touches the character.
    pub walker_local: [f32; 2],
    /// Live exterior bodywork rain-droplets & wind physics state.
    pub rain: crate::dirt::RainDropsState,
    /// True when the camera is inside the truck's cab interior (prevents fallback rain drops on dash/steering wheel).
    pub in_cab: bool,
    /// Inverse cab-suspension matrix (`p_rest = pivot + R_cab^T * (p_chassis - pivot - offset)`) so painted cab
    /// dirt and raindrops move in locked step with the suspended cab as it pitches, rolls, and bounces.
    pub cab_inv: M4,
    pub units: [Option<DirtUnitInfo>; MAX_UNITS],
    /// Each unit's axles ([`WheelLayout::of_units`]; none: the old height gradient).
    pub layouts: [Option<WheelLayout>; MAX_UNITS],
    /// A trailer standing against the truck without being coupled (it has no unit of its own): truck space -> its
    /// space, and its coupling pin there. What of the truck's boxes lies in its body is the trailer, not the truck.
    pub parked_trailer: Option<(M4, [f32; 3], bool)>,
    /// The G-buffer's albedo this frame (srv, width, height, linear): the surface's own colour before the light, so
    /// the dirt is lit by the light on the pixel, not by how dark the paint or rubber under it is (fase 3.2).
    pub albedo: Option<(ID3D11ShaderResourceView, u32, u32, bool)>,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct TagConstants {
    inv_piece_mv: M4,
    inv_proj: M4,
    viewport: [f32; 4], // x = invW, y = invH, z = zMin, w = zMax
    meta: [f32; 4],     // x = unitId (1..5)
}

#[repr(C)]
#[derive(Clone, Copy)]
struct CompositeConstants {
    inv_proj: M4,
    inv_unit_mv: [M4; MAX_UNITS],
    unit_dirt: [[f32; 4]; MAX_UNITS],   // x = dust, y = mud, z = grime, w = wetness
    unit_meta: [[f32; 4]; MAX_UNITS],   // x = ground_y, y = active (1/0), z = tread_clean, w = the body's real rear
    unit_bounds: [[f32; 4]; MAX_UNITS], // x = min_x, y = max_x, z = min_z, w = max_z
    viewport: [f32; 4],                 // x = 1/bb_w, y = 1/bb_h, z = zMin, w = zMax
    depth_info: [f32; 4],               // x = depth_w/bb_w, y = depth_h/bb_h, z = depth_w-1, w = depth_h-1
    piece_info: [f32; 4],               // x = piece_w/bb_w, y = piece_h/bb_h, z = piece_w-1, w = piece_h-1
    scene_meta: [f32; 4],               // x = daylight, y = road_dust, z = walker_x, w = walker_z
    rain_meta: [f32; 4],                // x = wetness, y = wind, z = time, w = scale
    rain_extra: [f32; 4],               // x = in_cab (0/1), y = active_rain, z = show pieces (0/1), w = 0
    cab_inv: M4,                        // chassis-local -> rest-state cab-local (cancels live cab suspension motion)
    unit_axles_a: [[f32; 4]; MAX_UNITS], // axle z 0..3 (unused: 999)
    unit_axles_b: [[f32; 4]; MAX_UNITS], // axle z 4..7
    unit_wheel: [[f32; 4]; MAX_UNITS],  // x = tyre radius, y = half track, z = hub y, w = axle count (0: unknown)
    unit_dust_col: [[f32; 4]; MAX_UNITS], // rgb = dust colour, w = salt
    unit_mud_col: [[f32; 4]; MAX_UNITS], // rgb = mud colour, w = sprayed by a unit ahead (1/0)
    weather: [f32; 4],                  // x = raining now, y = road wetness, z = albedo kind
    ground_pts: [[f32; 4]; GROUND_SAMPLES], // xy = screen uv, z = ndc depth, w = 1: a ground spot to read
    parked_trailer: M4,                 // truck space -> an uncoupled trailer's space
    parked_hook: [f32; 4],              // x = its pin's y, y = its pin's z, w = 1: there is one
    unit_axle_y_a: [[f32; 4]; MAX_UNITS], // each axle's hub y, axles 0..3
    unit_axle_y_b: [[f32; 4]; MAX_UNITS], // axles 4..7
    unit_axle_turn_a: [[f32; 4]; MAX_UNITS], // each axle's wheel rotation (turns), axles 0..3
    unit_axle_turn_b: [[f32; 4]; MAX_UNITS], // axles 4..7
    unit_base_dust: [[f32; 4]; MAX_UNITS], // rgb = the dust colour under the new one, w = how far the new has spread
    unit_base_mud: [[f32; 4]; MAX_UNITS],  // rgb = the mud colour under the new one
}

/// Spots on the ground around the truck whose colour is read back to tint the dirt ([`crate::dirt::observe_ground`]).
const GROUND_SAMPLES: usize = 8;
/// Every how many frames the ground is read (a few times a second is plenty).
const GROUND_EVERY: u32 = 8;

/// A vehicle's axles as the dirt shader takes them: where they are along it (vehicle space, z back), its tyres'
/// radius, how far out its outer tyres are, and its hubs' height.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WheelLayout {
    pub axles: [f32; 8],
    pub count: usize,
    pub radius: f32,
    pub half_track: f32,
    pub hub_y: f32,
    /// Each axle's own hub height (same slots as `axles`; a lifted axle's raised by its lift).
    pub axle_y: [f32; 8],
}

impl WheelLayout {
    /// How far back its last axle is.
    pub fn last_axle(&self) -> f32 {
        self.axles.iter().take(self.count as usize).copied().fold(f32::NEG_INFINITY, f32::max)
    }

    /// Groups wheels (`at` = hub positions, `radius` each; ≤ 0 means not said) into axles: wheels within 0.35 m
    /// along the vehicle are one axle (twin tyres, both sides). `None` without wheels.
    pub fn from_wheels(at: &[[f32; 3]], radius: &[f32]) -> Option<Self> {
        Self::from_lifted_wheels(at, radius, &[])
    }

    /// As [`Self::from_wheels`], each wheel raised by its live lift (`lift[i]`, metres; missing: 0).
    pub fn from_lifted_wheels(at: &[[f32; 3]], radius: &[f32], lift: &[f32]) -> Option<Self> {
        Self::from_live_wheels(at, radius, lift, &[])
    }

    /// As [`Self::from_lifted_wheels`], also accounting for live air-suspension spring compression (`deflection[i]`,
    /// positive = chassis lowered / hub higher in chassis space) so ground rejection and wheel circles stay glued to
    /// the real asphalt when the truck is lowered or raised.
    pub fn from_live_wheels(at: &[[f32; 3]], radius: &[f32], lift: &[f32], deflection: &[f32]) -> Option<Self> {
        let mut lifted: Vec<[f32; 3]> = Vec::new();
        let mut grounded_hub_sum = 0.0f32;
        let mut grounded_count = 0usize;
        let mut all_hub_sum = 0.0f32;
        let mut half_track = 0.0f32;
        for (i, w) in at.iter().enumerate() {
            if !w.iter().any(|v| v.abs() > 1e-3) {
                continue;
            }
            let lift_y = lift.get(i).copied().filter(|v| v.is_finite()).unwrap_or(0.0).clamp(0.0, 0.50);
            let defl_y = deflection.get(i).copied().filter(|v| v.is_finite()).unwrap_or(0.0).clamp(-0.30, 0.30);
            let y_live = w[1] + lift_y + defl_y;
            lifted.push([w[0], y_live, w[2]]);
            half_track = half_track.max(w[0].abs());
            all_hub_sum += w[1] + defl_y;
            if lift_y < 0.02 {
                grounded_hub_sum += w[1] + defl_y;
                grounded_count += 1;
            }
        }
        if lifted.is_empty() {
            return None;
        }
        let mut by_z: Vec<[f32; 3]> = lifted.clone();
        by_z.sort_by(|a, b| a[2].total_cmp(&b[2]));
        let mut axles = [999.0f32; 8];
        let mut axle_y = [0.0f32; 8];
        // (sum of z, sum of hub y, wheels)
        let mut groups: Vec<(f32, f32, usize)> = Vec::new();
        for w in by_z {
            match groups.last_mut() {
                Some((sum, sum_y, n)) if (w[2] - *sum / *n as f32).abs() < 0.35 => {
                    *sum += w[2];
                    *sum_y += w[1];
                    *n += 1;
                }
                _ => groups.push((w[2], w[1], 1)),
            }
        }
        let count = groups.len().min(8);
        for ((slot, slot_y), (sum, sum_y, n)) in axles.iter_mut().zip(axle_y.iter_mut()).zip(groups.iter()) {
            *slot = sum / *n as f32;
            *slot_y = sum_y / *n as f32;
        }
        let said: Vec<f32> = radius.iter().copied().filter(|r| *r > 0.05).collect();
        let radius = if said.is_empty() { 0.5 } else { said.iter().sum::<f32>() / said.len() as f32 };
        let half_track = half_track.max(0.5);
        let hub_y = if grounded_count > 0 {
            grounded_hub_sum / grounded_count as f32
        } else {
            all_hub_sum / lifted.len() as f32
        };
        Some(Self { axles, count, radius, half_track, hub_y, axle_y })
    }

    /// How far each axle's wheels have turned (turns, `0..1`; the SDK's `wheel.rotation`), by `layouts`' axle slots:
    /// the truck's and the first trailer's (the SDK says no more); 0 for the rest.
    pub fn axle_turns(layouts: &[Option<Self>; MAX_UNITS]) -> [[f32; 8]; MAX_UNITS] {
        let vehicles = crate::reversing::VEHICLES.lock().unwrap_or_else(|e| e.into_inner());
        let mut out = [[0.0f32; 8]; MAX_UNITS];
        let units: [(&[[f32; 3]], &[f32]); 2] = [
            (&vehicles.truck_wheel_at[..vehicles.truck_wheels.min(crate::reversing::MOST_WHEELS)], &vehicles.truck_wheel_rotation),
            (&vehicles.trailer_wheel_at[..vehicles.trailer_wheels.min(crate::reversing::MOST_WHEELS)], &vehicles.trailer_wheel_rotation),
        ];
        for (u, (at, turns)) in units.iter().enumerate() {
            let Some(l) = layouts[u] else { continue };
            for k in 0..l.count {
                if let Some(j) = at.iter().position(|w| (w[2] - l.axles[k]).abs() < 0.35 && w.iter().any(|v| v.abs() > 1e-3)) {
                    out[u][k] = turns.get(j).copied().filter(|t| t.is_finite()).unwrap_or(0.0);
                }
            }
        }
        out
    }

    /// Each unit's (0 = the truck, 1 = first trailer, 2.. = the trailers behind it), as the configurations said.
    pub fn of_units() -> [Option<Self>; MAX_UNITS] {
        let vehicles = crate::reversing::VEHICLES.lock().unwrap_or_else(|e| e.into_inner());
        let mut out = [None; MAX_UNITS];
        let n = vehicles.truck_wheels.min(crate::reversing::MOST_WHEELS);
        out[0] = Self::from_live_wheels(
            &vehicles.truck_wheel_at[..n],
            &vehicles.truck_wheel_radius[..n],
            &vehicles.truck_wheel_lift[..n],
            &vehicles.deflection[..n],
        );
        let n = vehicles.trailer_wheels.min(crate::reversing::MOST_WHEELS);
        out[1] = Self::from_live_wheels(
            &vehicles.trailer_wheel_at[..n],
            &vehicles.trailer_wheel_radius[..n],
            &vehicles.trailer_wheel_lift[..n],
            &vehicles.trailer_deflection[..n],
        );
        let trailer_r = out[1].map_or(0.5, |l| l.radius);
        drop(vehicles);
        for (slot, extra) in out.iter_mut().skip(2).zip(crate::telemetry::extra_trailers()) {
            let n = extra.wheel_count.min(crate::reversing::MOST_WHEELS);
            *slot = Self::from_wheels(&extra.wheel_at[..n], &[trailer_r]);
        }
        // Logged when static wheel layout (count/radius/track/axles) changes — ignore tiny live suspension jitter.
        let sig = |l: &Option<WheelLayout>| {
            l.map(|w| (w.count, (w.radius * 100.0).round() as i32, (w.half_track * 100.0).round() as i32, w.axles.map(|z| (z * 20.0).round() as i32)))
        };
        static LOGGED: Mutex<[Option<(usize, i32, i32, [i32; 8])>; MAX_UNITS]> = Mutex::new([None; MAX_UNITS]);
        let current_sig: [_; MAX_UNITS] = std::array::from_fn(|i| sig(&out[i]));
        let mut logged = LOGGED.lock().unwrap_or_else(|e| e.into_inner());
        if *logged != current_sig {
            *logged = current_sig;
            for (u, l) in out.iter().enumerate() {
                if let Some(l) = l {
                    log!(
                        "dirt: unit {u} wheels: radius {:.3}, half track {:.3}, hub y {:.3}, axles {:?}, hub y by axle {:?}",
                        l.radius,
                        l.half_track,
                        l.hub_y,
                        &l.axles[..l.count],
                        &l.axle_y[..l.count]
                    );
                }
            }
        }
        out
    }
}

struct PieceTargets {
    width: u32,
    height: u32,
    _pos_tex: ID3D11Texture2D,
    pos_rtv: ID3D11RenderTargetView,
    pos_srv: ID3D11ShaderResourceView,
    _depth_tex: ID3D11Texture2D,
    depth_rtv: ID3D11RenderTargetView,
    depth_srv: ID3D11ShaderResourceView,
    /// The same two for pieces recognised by their material only (never over a geometry-matched piece).
    _mat_tex: ID3D11Texture2D,
    mat_rtv: ID3D11RenderTargetView,
    mat_srv: ID3D11ShaderResourceView,
    _mat_depth_tex: ID3D11Texture2D,
    mat_depth_rtv: ID3D11RenderTargetView,
    mat_depth_srv: ID3D11ShaderResourceView,
    /// The tags' own depth buffers (geometry's, material's): an opaque piece's tag is kept where it is the nearest
    /// tagged surface, whatever order the game drew the pieces in (see `tag_current_draw_inner`).
    _geo_ds_tex: ID3D11Texture2D,
    geo_dsv: ID3D11DepthStencilView,
    _mat_ds_tex: ID3D11Texture2D,
    mat_dsv: ID3D11DepthStencilView,
}

struct SceneColorCopy {
    width: u32,
    height: u32,
    format: i32,
    tex: ID3D11Texture2D,
    srv: ID3D11ShaderResourceView,
}

struct Renderer {
    device: ID3D11Device,
    // Tag pass (runs per vehicle piece during G-buffer)
    tag_ps: ID3D11PixelShader,
    tag_cb: ID3D11Buffer,
    depth_eq_ro: ID3D11DepthStencilState,
    /// The tolerant test for an opaque draw in a pass that is not reversed-Z: its own surface or a hair in front of
    /// it (with [`biased_raster`] nudging the tag a hair toward the camera).
    depth_le_ro: ID3D11DepthStencilState,
    /// The nearest-wins test on the tags' own depth buffer (reversed-Z, writing).
    depth_ge_rw: ID3D11DepthStencilState,
    blend_opaque: ID3D11BlendState,
    targets: Option<PieceTargets>,
    // Composite pass (runs once during Present)
    comp_vs: ID3D11VertexShader,
    comp_ps: ID3D11PixelShader,
    comp_cb: ID3D11Buffer,
    blend_alpha: ID3D11BlendState,
    raster: ID3D11RasterizerState,
    depth_off: ID3D11DepthStencilState,
    scene_copy: Option<SceneColorCopy>,
    wash_tex: ID3D11Texture3D,
    wash_srv: ID3D11ShaderResourceView,
    wash_sampler: ID3D11SamplerState,
    // Fase 3: our dirt textures (`dirt_tex.rs`) and the sampler that repeats them.
    dirt_tex_srv: ID3D11ShaderResourceView,
    wrap_sampler: ID3D11SamplerState,
    wash_versions: [u64; MAX_UNITS],
    // Ground colour read-back: a row of `GROUND_SAMPLES` pixels, copied to a ring of staging textures and read a
    // couple of reads later (never waiting for the GPU).
    ground_ps: ID3D11PixelShader,
    ground_tex: ID3D11Texture2D,
    ground_rtv: ID3D11RenderTargetView,
    ground_staging: Vec<ID3D11Texture2D>,
    ground_frame: u32,
}

// SAFETY: accessed only on the game's D3D11 render thread under `RENDERER` mutex.
unsafe impl Send for Renderer {}

static RENDERER: Mutex<Option<Result<Renderer, ()>>> = Mutex::new(None);

const TAG_SHADER_SRC: &str = r#"
cbuffer TagCB : register(b0) {
    row_major float4x4 gInvPieceMV;
    row_major float4x4 gInvProj;
    float4 gViewport; // x = invW, y = invH, z = zMin, w = zMax
    float4 gMeta;     // x = unitId (1..5)
};

struct TagOut {
    float4 piecePos   : SV_Target0;
    float  pieceDepth : SV_Target1;
};

TagOut TagPS(float4 pos : SV_Position) {
    TagOut o;
    float2 uv = pos.xy * gViewport.xy;
    float zSpan = max(abs(gViewport.w - gViewport.z), 1e-4);
    float ndcZ = (pos.z - gViewport.z) / zSpan;
    float2 ndcXY = float2(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0);
    float4 viewH = mul(gInvProj, float4(ndcXY, ndcZ, 1.0));
    float3 viewPos = viewH.xyz / max(abs(viewH.w), 1e-6) * (viewH.w < 0.0 ? -1.0 : 1.0);
    float3 pieceLocal = mul(gInvPieceMV, float4(viewPos, 1.0)).xyz;
    o.piecePos = float4(pieceLocal, gMeta.x);
    o.pieceDepth = pos.z;
    return o;
}
"#;

const COMPOSITE_SHADER_SRC: &str = r#"
cbuffer CompCB : register(b0) {
    row_major float4x4 gInvProj;
    row_major float4x4 gInvUnitMV[5];
    float4 gUnitDirt[5];   // x = dust, y = mud, z = grime, w = wetness
    float4 gUnitMeta[5];   // x = ground_y, y = active, z = tread_clean
    float4 gUnitBounds[5]; // x = min_x, y = max_x, z = min_z, w = max_z
    float4 gViewport;      // x = invW, y = invH, z = zMin, w = zMax
    float4 gDepthInfo;     // x = scaleX, y = scaleY, z = maxPxX, w = maxPxY
    float4 gPieceInfo;     // x = scaleX, y = scaleY, z = maxPxX, w = maxPxY
    float4 gSceneMeta;     // x = daylight, y = road_dust, z = walker_x, w = walker_z
    float4 gRainMeta;      // x = wetness, y = wind, z = time, w = scale
    float4 gRainExtra;     // x = in_cab, y = active_rain, z = show pieces
    row_major float4x4 gCabInv; // chassis-local -> rest-state cab-local (live cab suspension lock)
    float4 gUnitAxlesA[5];  // axle z (vehicle space, z back) 0..3 (unused: 999)
    float4 gUnitAxlesB[5];  // axle z 4..7
    float4 gUnitWheel[5];   // x = tyre radius, y = half track (outer tyre middle x), z = hub y, w = axle count (0: unknown)
    float4 gUnitDustCol[5]; // rgb = dust colour (from the ground driven on), w = road salt
    float4 gUnitMudCol[5];  // rgb = mud colour, w = 1: something ahead sprays its front (a coupled trailer)
    float4 gWeather;        // x = raining now, y = road wetness, z = albedo in t8 (0 none, 1 linear, 2 sRGB-coded)
    float4 gGroundPts[8];   // xy = screen uv, z = ndc depth, w = 1: a ground spot to read
    row_major float4x4 gParkedTrailer; // truck space -> an uncoupled trailer's space
    float4 gParkedHook;     // x = its pin's y, y = its pin's z, z = 1: coupled, w = 1: there is one
    float4 gUnitAxleYA[5];  // each axle's hub y (a lifted axle's raised), axles 0..3
    float4 gUnitAxleYB[5];  // axles 4..7
    float4 gUnitAxleTurnA[5]; // each axle's wheel rotation (turns, the SDK's; 0 where it says none), axles 0..3
    float4 gUnitAxleTurnB[5]; // axles 4..7
    float4 gUnitBaseDust[5];  // rgb = the dust colour the new one spreads over, w = how far it has (0..1)
    float4 gUnitBaseMud[5];   // rgb = the mud colour under the new one
};

Texture2D<float>  gDepth      : register(t0);
Texture2D<float4> gPiecePos   : register(t1);
Texture2D<float>  gPieceDepth : register(t2);
Texture2D<float4> gSceneColor : register(t3);
Texture3D<float2> gWashMask   : register(t4);
// Pieces recognised only by their material, in targets of their own: a later pass of the same surface drawn with a
// shared material (a tyre's, owner's screenshot 2026-12-04: treads black in Ver peças) no longer overwrites a piece
// the geometry matched.
Texture2D<float4> gMatPos     : register(t5);
Texture2D<float>  gMatDepth   : register(t6);
// Our own tiling dirt textures (`dirt_tex.rs`): 0 dust, 1 mud, 2 streaks, 3 the relief slopes of dust and mud.
Texture2DArray<float4> gDirtTex : register(t7);
// The G-buffer's albedo (`gWeather.z` says if bound and how coded), at the depth's pixels.
Texture2D<float4> gAlbedo : register(t8);
SamplerState      gLinearClamp : register(s0);
SamplerState      gWrap        : register(s1);

struct VSOut {
    float4 pos : SV_Position;
};

VSOut CompVS(uint id : SV_VertexID) {
    VSOut o;
    float2 uv = float2((id << 1) & 2, id & 2);
    o.pos = float4(uv * float2(2.0, -2.0) + float2(-1.0, 1.0), 0.0, 1.0);
    return o;
}

float hash31(float3 p) {
    p = frac(p * 0.1031);
    p += dot(p, p.yzx + 33.33);
    return frac((p.x + p.y) * p.z);
}

float noise3(float3 p) {
    float3 i = floor(p);
    float3 f = frac(p);
    f = f * f * (3.0 - 2.0 * f);
    float n000 = hash31(i + float3(0,0,0));
    float n100 = hash31(i + float3(1,0,0));
    float n010 = hash31(i + float3(0,1,0));
    float n110 = hash31(i + float3(1,1,0));
    float n001 = hash31(i + float3(0,0,1));
    float n101 = hash31(i + float3(1,0,1));
    float n011 = hash31(i + float3(0,1,1));
    float n111 = hash31(i + float3(1,1,1));
    float nx00 = lerp(n000, n100, f.x);
    float nx10 = lerp(n010, n110, f.x);
    float nx01 = lerp(n001, n101, f.x);
    float nx11 = lerp(n011, n111, f.x);
    return lerp(lerp(nx00, nx10, f.y), lerp(nx01, nx11, f.y), f.z);
}

float fbm3(float3 p) {
    float v = 0.0;
    float a = 0.52;
    v += a * noise3(p); p *= 2.07; a *= 0.5;
    v += a * noise3(p); p *= 2.11; a *= 0.5;
    v += a * noise3(p);
    return v;
}

// Fase 3 (estudo §3.4): the dirt textures laid on from the three sides of the piece's frame, each side weighted by
// how much the surface faces it. On the sides `v` runs down, so streaks fall. The mip comes from the pixel's size
// on the surface (`meterPerPx`), not from screen derivatives, which jump at a piece's edge: far away a smaller mip,
// already averaged, and nothing to shimmer. `a` dust, `b` mud, `r` relief slopes (same place on the tile as both).
static const float DIRT_TILE = 0.80;   // tiles per metre: one dust/mud tile covers 1.25 m
static const float STREAK_TILE = 0.62; // the streaks' tile, 1.6 m
void dirtTri(float3 p, float3 n, float mpp, out float4 a, out float4 b, out float4 r) {
    float3 w = n * n;
    w *= w;
    w /= max(w.x + w.y + w.z, 1e-5);
    float g = mpp * DIRT_TILE;
    float2 gx = float2(g, 0.0);
    float2 gy = float2(0.0, g);
    a = 0.0; b = 0.0; r = 0.0;
    float used = 0.0;
    [branch] if (w.x > 0.03) {
        float2 uv = float2(p.z, -p.y) * DIRT_TILE;
        a += w.x * gDirtTex.SampleGrad(gWrap, float3(uv, 0.0), gx, gy);
        b += w.x * gDirtTex.SampleGrad(gWrap, float3(uv, 1.0), gx, gy);
        r += w.x * gDirtTex.SampleGrad(gWrap, float3(uv, 3.0), gx, gy);
        used += w.x;
    }
    [branch] if (w.y > 0.03) {
        float2 uv = float2(p.x, p.z) * DIRT_TILE + float2(0.31, 0.57);
        a += w.y * gDirtTex.SampleGrad(gWrap, float3(uv, 0.0), gx, gy);
        b += w.y * gDirtTex.SampleGrad(gWrap, float3(uv, 1.0), gx, gy);
        // A top face has no up or down to lean the relief toward: flat slopes.
        r += w.y * float4(0.5, 0.5, 0.5, 0.5);
        used += w.y;
    }
    [branch] if (w.z > 0.03) {
        float2 uv = float2(p.x, -p.y) * DIRT_TILE + float2(0.73, 0.19);
        a += w.z * gDirtTex.SampleGrad(gWrap, float3(uv, 0.0), gx, gy);
        b += w.z * gDirtTex.SampleGrad(gWrap, float3(uv, 1.0), gx, gy);
        r += w.z * gDirtTex.SampleGrad(gWrap, float3(uv, 3.0), gx, gy);
        used += w.z;
    }
    float inv = 1.0 / max(used, 1e-5);
    a *= inv; b *= inv; r *= inv;
}

// The streak layer from the sides only (a top face takes none): `x` 0 where it faces up.
// Snow foam (layer 4): the sheet (R alpha, G brightness) the owner's drips repeating every 60 cm across, 33.3 cm down; the
// curtain of drips (B alpha, A brightness), the owner's own picture of foam running down a panel (2026-12-06), 60 cm
// across and 57.7 cm long, hangs from the sheet's lower edge and does not repeat. `u` runs along the piece on its sides and across it on its
// front and back; on a face looking up or down the sheet lies both ways (`x`, `z`).
static const float FOAM_W = 0.60;
static const float FOAM_SHEET = 0.333; // the drips' tile: 60 cm across, 33.3 cm down (its picture 1045 x 580 px)
static const float FOAM_CURTAIN_H = 0.577;
float foamU(float3 p, float3 n) {
    return (abs(n.x) >= abs(n.z) ? p.z : p.x) / FOAM_W;
}
// `slide` metres it has crept down (the picture's `v` runs down, so the sample point goes up it).
float2 foamSheet(float3 p, float3 n, float mpp, float slide) {
    float2 uv = abs(n.y) > 0.75
        ? float2(p.x / FOAM_W, p.z / FOAM_SHEET)
        : float2((abs(n.x) >= abs(n.z) ? p.z : p.x) / FOAM_W, (-p.y - slide) / FOAM_SHEET);
    return gDirtTex.SampleGrad(gWrap, float3(uv, 4.0), float2(mpp / FOAM_W, 0.0), float2(0.0, mpp / FOAM_SHEET)).rg;
}
float2 foamCurtain(float u, float v, float mpp) {
    float g = mpp / FOAM_CURTAIN_H;
    return gDirtTex.SampleGrad(gWrap, float3(u, clamp(v, 0.004, 0.996), 4.0), float2(mpp / FOAM_W, 0.0), float2(0.0, g)).ba;
}
float4 streakTri(float3 p, float3 n, float mpp) {
    float sx = n.x * n.x;
    float sz = n.z * n.z;
    float side = sx + sz;
    if (side < 0.05) return float4(0.0, 0.5, 0.0, 0.0);
    float g = mpp * STREAK_TILE;
    float2 gx = float2(g, 0.0);
    float2 gy = float2(0.0, g);
    float4 s = 0.0;
    [branch] if (sx > 0.02) s += sx * gDirtTex.SampleGrad(gWrap, float3(float2(p.z, -p.y) * STREAK_TILE, 2.0), gx, gy);
    [branch] if (sz > 0.02) s += sz * gDirtTex.SampleGrad(gWrap, float3(float2(p.x, -p.y) * STREAK_TILE + 0.41, 2.0), gx, gy);
    return s / side * saturate(side * 1.4);
}

// The wet-asphalt spray (layer 5, owner's references 2026-12-09): laid on the sides as the streaks are, v running down;
// its tile 0.8 m.
static const float SPRAY_TILE = 1.25;
float4 sprayTri(float3 p, float3 n, float mpp) {
    float sx = n.x * n.x;
    float sz = n.z * n.z;
    float side = sx + sz;
    if (side < 0.05) return float4(0.0, 0.0, 0.0, 0.5);
    float g = mpp * SPRAY_TILE;
    float2 gx = float2(g, 0.0);
    float2 gy = float2(0.0, g);
    float4 s = 0.0;
    [branch] if (sx > 0.02) s += sx * gDirtTex.SampleGrad(gWrap, float3(float2(p.z, -p.y) * SPRAY_TILE, 5.0), gx, gy);
    [branch] if (sz > 0.02) s += sz * gDirtTex.SampleGrad(gWrap, float3(float2(p.x, -p.y) * SPRAY_TILE + 0.29, 5.0), gx, gy);
    s /= side;
    // What faces up or down (a step, a tank's top) takes it without its pattern: the old even film.
    float k = saturate(side * 1.4);
    return lerp(float4(0.12, 0.24, 0.14, 0.5), s, k);
}

float hash21(float2 p) {
    p = frac(p * float2(123.34, 456.21));
    p += dot(p, p + 45.32);
    return frac(p.x * p.y);
}

// Physical metric-space sliding raindrop + wake beadlets (undistorted 1:1 metres, checks 2 vertical cells so drops
// never clip at cell edges). Returns:
//   maskOut   = crisp liquid meniscus mask (0..1)
//   shadowOut = contact shadow right beneath the droplet (0..1)
//   trailOut  = subtle dark wet track behind sliding drop (0..1)
//   gradOut   = 2D dome normal XY in (-1..1) for lens refraction & dark total-internal-reflection rim.
void evalSlidingLayer(
    float2 pMeters,
    float t,
    float wet,
    float cellW,
    float cellH,
    float windStretch,
    float seedOff,
    float distBoost,
    float meterPerPx,
    inout float maskOut,
    inout float shadowOut,
    inout float trailOut,
    inout float2 gradOut
) {
    float2 baseSt = float2(pMeters.x / cellW, pMeters.y / cellH) + float2(seedOff * 7.13, seedOff * 3.71);
    float2 baseCell = floor(baseSt);

    [unroll]
    for (int dy = -1; dy <= 1; dy++) {
        float2 cell = baseCell + float2(0.0, float(dy));
        float h = hash21(cell + seedOff * 19.7);
        float presence = smoothstep(1.04 - wet * 0.94, 1.12 - wet * 0.94, frac(h * 91.37));
        if (presence <= 0.001) continue;

        // Cell-local coordinates in exact real-world metres relative to `cell` center.
        float2 gv = baseSt - (cell + 0.5);
        float2 localM = float2(gv.x * cellW, gv.y * cellH);

        // Organic meandering path + stick-slip gravity/wind surge.
        float rate = 0.24 + 0.38 * frac(h * 17.31);
        float phase = t * rate + h * 6.28318;
        float slide = phase + 0.38 * sin(phase + sin(phase));
        float dropFracY = frac(slide) - 0.5;
        float wiggleM = (sin(pMeters.y * 10.0 + h * 6.28318) * 0.14 + sin(pMeters.y * 23.0 + h * 11.3) * 0.04) * cellW;
        float dropXM = (frac(h * 31.73) - 0.5) * cellW * 0.56 + wiggleM;
        float dropYM = dropFracY * cellH;

        // Realistic plump teardrop head: 3.0–5.6 mm radius (6–11 mm diameter) up close, gentle boost at chase-cam range.
        float headR = (0.0030 + 0.0026 * frac(h * 53.19)) * lerp(0.85, 1.12, wet) * distBoost;
        float2 dM = localM - float2(dropXM, dropYM);
        // Advancing nose (dM.y >= 0) stays plump round; trailing tail (dM.y < 0) tapers smoothly into a teardrop.
        float tailStretch = lerp(1.55, 2.20, windStretch);
        float yDiv = (dM.y >= 0.0) ? (headR * 0.94) : (headR * tailStretch);
        float xNarrow = (dM.y < 0.0) ? (1.0 + saturate(-dM.y / (headR * tailStretch)) * 0.52) : 1.0;
        float2 q = float2((dM.x * xNarrow) / headR, dM.y / yDiv);
        float r2 = dot(q, q);
        float r = sqrt(max(r2, 1e-6));

        // Pixel-aware anti-aliased meniscus: razor-sharp up close, silky smooth at chase-camera distance!
        float aaEdge = clamp(meterPerPx / max(headR, 0.004) * 0.95, 0.0, 0.38);
        float headMask = smoothstep(1.0 + aaEdge * 0.4, 0.80 - aaEdge, r) * presence;
        // Contact shadow offset slightly ahead/below the droplet so it visibly sits ON TOP of the paint.
        float2 dSh = localM - float2(dropXM, dropYM + headR * 0.28);
        float headSh = smoothstep(1.16 + aaEdge * 0.3, 0.74 - aaEdge * 0.5, length(dSh / headR)) * (1.0 - headMask) * presence;

        if (headMask > maskOut) {
            maskOut = headMask;
            gradOut = q * headMask;
        }
        shadowOut = max(shadowOut, headSh);

        // Wake behind the advancing droplet: subtle dark wet track + sparse crisp residual beadlets.
        float behindM = dropYM - localM.y;
        float wakeLen = cellH * 0.68;
        if (behindM > headR * 0.7 && behindM < wakeLen) {
            float wakeFrac = saturate(behindM / wakeLen);
            float trackW = headR * 0.36 * (1.0 - wakeFrac * 0.65);
            float tr = smoothstep(trackW, trackW * 0.2, abs(dM.x)) * (1.0 - wakeFrac) * presence;
            trailOut = max(trailOut, tr);

            // Sparse residual beadlets left behind along the wake every ~3.6 cm (fades cleanly when far).
            if (meterPerPx < 0.008) {
                float beadStep = 0.036;
                float beadIdx = floor((pMeters.y + h * 10.0) / beadStep);
                float bh = hash21(float2(cell.x * 13.7 + beadIdx, cell.y * 7.3 + seedOff));
                if (bh > 0.68) {
                    float beadRelY = (frac((pMeters.y + h * 10.0) / beadStep) - 0.5) * beadStep;
                    float beadOffX = (frac(bh * 29.1) - 0.5) * headR * 0.35;
                    float beadR = (0.0028 + 0.0024 * frac(bh * 47.3)) * (1.0 - wakeFrac * 0.45);
                    float2 bq = float2(dM.x - beadOffX, beadRelY) / max(beadR, 0.001);
                    float br = length(bq);
                    float bAA = clamp(meterPerPx / max(beadR, 0.002) * 0.85, 0.0, 0.35);
                    float bMask = smoothstep(1.0 + bAA * 0.3, 0.76 - bAA, br) * (1.0 - wakeFrac * 0.5) * presence;
                    float bSh = smoothstep(1.20, 0.76, length((float2(dM.x - beadOffX, beadRelY - beadR * 0.26)) / max(beadR, 0.001)))
                        * (1.0 - bMask) * (1.0 - wakeFrac * 0.5) * presence * 0.65;
                    if (bMask > maskOut) {
                        maskOut = bMask;
                        gradOut = bq * bMask;
                    }
                    shadowOut = max(shadowOut, bSh);
                }
            }
        }
    }
}

// Sparse static plump rain beads in exact 1:1 metre space (cleanly spaced, zero pixel-carpet noise).
void evalStaticBeads(
    float2 pMeters,
    float cellM,
    float t,
    float wet,
    float activeRain,
    float seedOff,
    float occupancy,
    float meterPerPx,
    inout float maskOut,
    inout float shadowOut,
    inout float2 gradOut
) {
    float2 st = pMeters / cellM + float2(seedOff * 11.3, seedOff * 5.7);
    float2 cell = floor(st);
    float2 gvM = (frac(st) - 0.5) * cellM;
    float h = hash21(cell + seedOff * 23.1);

    float cycle = frac(h * 7.3 + t * (0.02 + 0.08 * activeRain));
    float life = smoothstep(0.0, 0.16, cycle) * (1.0 - smoothstep(0.85, 1.0, cycle) * activeRain * 0.50);
    float thresh = 1.0 - saturate(wet * occupancy);
    float show = smoothstep(thresh, thresh + 0.08, frac(h * 63.7)) * life;
    if (show <= 0.001) return;

    float2 offM = (float2(frac(h * 19.3), frac(h * 41.7)) - 0.5) * cellM * 0.56;
    // Delicate realistic clinging rain beads: ~1.8–3.5 mm radius (~3.6–7.0 mm diameter), scaling cleanly with cell size.
    float sizeMul = clamp(cellM / 0.044, 0.72, 1.05);
    float rM = (0.0018 + 0.0017 * frac(h * 29.1)) * sizeMul * lerp(0.85, 1.12, wet);
    float2 dM = gvM - offM;
    // Slight gravity droop (round plump dome, 1.12x slightly elongated along flow).
    float2 q = float2(dM.x / rM, dM.y / (rM * 1.12));
    float r = length(q);
    float aaEdge = clamp(meterPerPx / max(rM, 0.003) * 0.90, 0.0, 0.38);
    float bMask = smoothstep(1.0 + aaEdge * 0.3, 0.78 - aaEdge, r) * show;
    float2 dSh = dM - float2(0.0, rM * 0.26);
    float bSh = smoothstep(1.18, 0.74, length(dSh / rM)) * (1.0 - bMask) * show * 0.72;
    if (bMask > maskOut) {
        maskOut = bMask;
        gradOut = q * bMask;
    }
    shadowOut = max(shadowOut, bSh);
}

float3 reconstructViewPos(int2 dPx, float d, float zSpan) {
    float2 pxUV = (float2(dPx) + 0.5) / max(gDepthInfo.zw + 1.0, float2(1.0, 1.0));
    float ndcZ = (d - gViewport.z) / zSpan;
    float2 ndcXY = float2(pxUV.x * 2.0 - 1.0, 1.0 - pxUV.y * 2.0);
    float4 vh = mul(gInvProj, float4(ndcXY, ndcZ, 1.0));
    float w = abs(vh.w) < 1e-6 ? 1e-6 : vh.w;
    return vh.xyz / w;
}

// Branch-safe, edge-preserving normal and metric pixel-footprint reconstruction (replaces divergent `ddx`/`ddy`
// inside `if` branches so panel edges, wheel arches, and moving silhouettes NEVER flicker with 2x2 quad artifacts!).
void computeEdgeSafeBasis(
    int2 dPx,
    int2 maxD,
    float centerD,
    float3 centerViewPos,
    float4x4 invUnitMV,
    float zSpan,
    out float3 nrmOut,
    out float meterPerPxOut
) {
    int2 pxL = int2(max(dPx.x - 1, 0), dPx.y);
    int2 pxR = int2(min(dPx.x + 1, maxD.x), dPx.y);
    int2 pxU = int2(dPx.x, max(dPx.y - 1, 0));
    int2 pxD = int2(dPx.x, min(dPx.y + 1, maxD.y));
    float dL = gDepth.Load(int3(pxL, 0));
    float dR = gDepth.Load(int3(pxR, 0));
    float dU = gDepth.Load(int3(pxU, 0));
    float dD = gDepth.Load(int3(pxD, 0));

    float3 dpX;
    if (abs(dR - centerD) <= abs(dL - centerD) && pxR.x != dPx.x) {
        dpX = reconstructViewPos(pxR, dR, zSpan) - centerViewPos;
    } else {
        dpX = centerViewPos - reconstructViewPos(pxL, dL, zSpan);
    }
    float3 dpY;
    if (abs(dD - centerD) <= abs(dU - centerD) && pxD.y != dPx.y) {
        dpY = reconstructViewPos(pxD, dD, zSpan) - centerViewPos;
    } else {
        dpY = centerViewPos - reconstructViewPos(pxU, dU, zSpan);
    }
    float3 vN = cross(dpX, dpY);
    float vLen = length(vN);
    if (vLen > 1e-7) {
        vN /= vLen;
        if (dot(vN, -centerViewPos) < 0.0) {
            vN = -vN;
        }
        float3 cN = mul((float3x3)invUnitMV, vN);
        float cLen = length(cN);
        nrmOut = (cLen > 1e-6) ? (cN / cLen) : float3(0.0, 1.0, 0.0);
    } else {
        nrmOut = float3(0.0, 1.0, 0.0);
    }
    float pxWorldEst = max(length(centerViewPos) * gViewport.y * 1.15, 1e-4);
    float dxLen = length(dpX);
    float dyLen = length(dpY);
    float minStep = min(dxLen, dyLen);
    float maxStep = max(dxLen, dyLen);
    meterPerPxOut = clamp(max(minStep, min(maxStep, pxWorldEst * 3.5)), pxWorldEst * 0.5, 0.25);
}

// Where a unit's own wheels throw mud and water (`0..1`), from the real axles (`gUnitAxles*`, `gUnitWheel`):
// - round each tyre: the wheel arch, fender and mudflap, up to a little over the tyre;
// - behind each axle: a spray that rises slowly and spreads sideways as it goes back, fading over a few metres;
// - in front of a tyre: a short forward fling at its foot;
// - everything low under the hubs (chassis rails, tank bottoms, steps) gets some.
// Whether `p` (vehicle space) lies outside every tyre's disc, seen from the side, by the SDK's hubs: the ground, not a
// rim's barrel facing up at its bottom. Unknown hubs: outside.
bool outsideTyres(uint u, float3 p) {
    float4 w = gUnitWheel[u];
    if (w.x < 0.2) return true;
    float4 za4 = gUnitAxlesA[u];
    float4 zb4 = gUnitAxlesB[u];
    float4 ya4 = gUnitAxleYA[u];
    float4 yb4 = gUnitAxleYB[u];
    float axleZ[8] = { za4.x, za4.y, za4.z, za4.w, zb4.x, zb4.y, zb4.z, zb4.w };
    float axleY[8] = { ya4.x, ya4.y, ya4.z, ya4.w, yb4.x, yb4.y, yb4.z, yb4.w };
    float best = 999.0;
    [unroll] for (int i = 0; i < 8; i++) best = min(best, length(float2(p.y - axleY[i], p.z - axleZ[i])));
    return best > w.x - 0.08;
}

// A pixel of a piece taken for a wheel but well outside every tyre's circle (on the unit's axles, the SDK's radius):
// a frame drawn with its pivot by an axle, not a wheel (Ver peças, owner's videos 2026-12-04: a rodotrem's dolly,
// frame and drawbar, all blue). Wheel unknown: kept a wheel.
bool beyondTyres(uint u, float3 p, float margin) {
    float4 w = gUnitWheel[u];
    if (w.x < 0.2) return false;
    float4 za4 = gUnitAxlesA[u];
    float4 zb4 = gUnitAxlesB[u];
    float axleZ[8] = { za4.x, za4.y, za4.z, za4.w, zb4.x, zb4.y, zb4.z, zb4.w };
    float best = 999.0;
    [unroll] for (int i = 0; i < 8; i++) best = min(best, length(float2(p.y - w.z, p.z - axleZ[i])));
    return best > w.x + margin;
}

// Whether `p` (vehicle space) lies on one of the unit's tyres, by the SDK's hubs, radius and track: inside a tyre's
// circle seen from the side (its very bottom, where it meets the road, left out) and across the tyres' width, the
// outer one's face to the inner twin's. Unknown wheels or track: never.
int tyreAxle(uint u, float3 p) {
    float4 w = gUnitWheel[u];
    if (w.x < 0.2 || w.y < 0.3) return -1;
    float ax = abs(p.x);
    // Out to a twin pair's outer face: the SDK's hub is the pair's middle (owner's video 2026-12-05: the rodotrem's
    // outer tyres' faces, seen from behind, stayed yellow).
    if (ax > w.y + 0.42 || ax < max(w.y - 0.55, 0.25)) return -1;
    float4 za4 = gUnitAxlesA[u];
    float4 zb4 = gUnitAxlesB[u];
    float4 ya4 = gUnitAxleYA[u];
    float4 yb4 = gUnitAxleYB[u];
    float axleZ[8] = { za4.x, za4.y, za4.z, za4.w, zb4.x, zb4.y, zb4.z, zb4.w };
    float axleY[8] = { ya4.x, ya4.y, ya4.z, ya4.w, yb4.x, yb4.y, yb4.z, yb4.w };
    int hit = -1;
    [unroll] for (int i = 0; i < 8; i++) {
        // Each axle by its own hub height (lifted axle + live air suspension deflection), never its very bottom (the road).
        float dy = p.y - axleY[i];
        float vy = max(abs(dy) - 0.03, 0.0);
        if (dy > -(w.x - 0.08) && length(float2(vy, p.z - axleZ[i])) <= w.x + 0.04) hit = i;
    }
    return hit;
}

bool onTyre(uint u, float3 p) { return tyreAxle(u, p) >= 0; }

// The axle a wheel's pixel belongs to: the nearest hub seen from the side, within a little past the tyre; across the
// width, anywhere (its outer face, its inner one). -1: none (unknown wheels, or a piece far from every hub).
int wheelAxle(uint u, float3 p) {
    float4 w = gUnitWheel[u];
    if (w.x < 0.2 || w.y < 0.3) return -1;
    float4 za4 = gUnitAxlesA[u];
    float4 zb4 = gUnitAxlesB[u];
    float4 ya4 = gUnitAxleYA[u];
    float4 yb4 = gUnitAxleYB[u];
    float axleZ[8] = { za4.x, za4.y, za4.z, za4.w, zb4.x, zb4.y, zb4.z, zb4.w };
    float axleY[8] = { ya4.x, ya4.y, ya4.z, ya4.w, yb4.x, yb4.y, yb4.z, yb4.w };
    int best = -1;
    float bestD = w.x + 0.15;
    [unroll] for (int i = 0; i < 8; i++) {
        float d = length(float2(p.y - axleY[i], p.z - axleZ[i]));
        if (d <= bestD) { bestD = d; best = i; }
    }
    return best;
}

// A tyre pixel's place on its wheel (`i`: its axle): from the hub, x out, turning with the wheel by the SDK's rotation
// where it says it. Every pixel of a tyre gets its pattern here, whatever recognised it (the wheel's draw, or its
// circle): one pattern, not two swapping frame to frame (owner's video 2026-12-05: tyres flickering).
// Axle `i`'s wheel rotation (turns), as `tyreLocal` turns by it.
float wheelTurn(uint u, int i) {
    float4 ta4 = gUnitAxleTurnA[u];
    float4 tb4 = gUnitAxleTurnB[u];
    float turn[8] = { ta4.x, ta4.y, ta4.z, ta4.w, tb4.x, tb4.y, tb4.z, tb4.w };
    float t = 0.0;
    [unroll] for (int k = 0; k < 8; k++) {
        if (k == i) t = turn[k];
    }
    return t;
}

float3 tyreLocal(uint u, float3 p, int i) {
    float4 za4 = gUnitAxlesA[u];
    float4 zb4 = gUnitAxlesB[u];
    float4 ya4 = gUnitAxleYA[u];
    float4 yb4 = gUnitAxleYB[u];
    float4 ta4 = gUnitAxleTurnA[u];
    float4 tb4 = gUnitAxleTurnB[u];
    float axleZ[8] = { za4.x, za4.y, za4.z, za4.w, zb4.x, zb4.y, zb4.z, zb4.w };
    float axleY[8] = { ya4.x, ya4.y, ya4.z, ya4.w, yb4.x, yb4.y, yb4.z, yb4.w };
    float turn[8] = { ta4.x, ta4.y, ta4.z, ta4.w, tb4.x, tb4.y, tb4.z, tb4.w };
    float hy = 0.0;
    float hz = 0.0;
    float t = 0.0;
    [unroll] for (int k = 0; k < 8; k++) {
        if (k == i) { hy = axleY[k]; hz = axleZ[k]; t = turn[k]; }
    }
    float y = p.y - hy;
    float z = p.z - hz;
    float a = t * 6.2831853;
    float ca = cos(a);
    float sa = sin(a);
    return float3(abs(p.x) - gUnitWheel[u].y, y * ca - z * sa, y * sa + z * ca);
}

// A coupled trailer's front also takes the spray of what pulls it (`gUnitMudCol.w`).
float sprayExposure(uint u, float3 p, float frontZ) {
    float4 w = gUnitWheel[u];
    float r = max(w.x, 0.30);
    float tyreX = max(w.y - 0.17, 0.30);
    float y = p.y - w.z;
    float latDist = abs(abs(p.x) - tyreX);
    // Unused slots hold z = 999: far from everything, they add nothing.
    float4 za4 = gUnitAxlesA[u];
    float4 zb4 = gUnitAxlesB[u];
    float axleZ[8] = { za4.x, za4.y, za4.z, za4.w, zb4.x, zb4.y, zb4.z, zb4.w };
    float best = 0.0;
    [unroll] for (int i = 0; i < 8; i++) {
        float d = p.z - axleZ[i];
        float arch = (1.0 - smoothstep(r + 0.15, r + 0.60, abs(d)))
            * (1.0 - smoothstep(r + 0.25, r + 0.75, y))
            * (1.0 - smoothstep(0.35, 1.10, latDist));
        float back = max(d, 0.0);
        float trail = (d > 0.0)
            ? exp(-back / 3.2)
                * (1.0 - smoothstep(r + 0.20 + 0.18 * back, r + 0.80 + 0.30 * back, y))
                * (1.0 - smoothstep(0.30 + 0.10 * back, 1.20 + 0.28 * back, latDist))
            : 0.0;
        float fling = (d < 0.0)
            ? exp(d / 0.5) * (1.0 - smoothstep(r * 0.6, r + 0.35, y)) * (1.0 - smoothstep(0.25, 0.80, latDist)) * 0.6
            : 0.0;
        best = max(best, max(arch, max(trail, fling)));
    }
    float low = 1.0 - smoothstep(-0.1 * r, r + 0.25, y);
    float front = gUnitMudCol[u].w * (1.0 - smoothstep(0.2, 1.8, p.z - frontZ)) * (1.0 - smoothstep(r + 0.6, r + 1.9, y));
    return saturate(max(max(best, 0.35 * low), 0.65 * front));
}

// Where fine dust settles (`0..1`): the swirl along the sides grows toward the back and fades with height; the
// rear faces sit in the low-pressure wake behind a moving truck and take the most; faces into the wind the least.
float dustExposure(float3 p, float3 n, float frontZ, float rearZ, float h, bool trailer) {
    float along = saturate((p.z - frontZ) / max(rearZ - frontZ, 1.0));
    float side = (0.35 + 0.55 * along) * (1.0 - 0.6 * smoothstep(1.0, trailer ? 3.6 : 2.8, h));
    float rearFace = smoothstep(0.55, 0.85, n.z);
    float frontFace = smoothstep(0.55, 0.85, -n.z);
    // The front faces take the road dust the wind drives at them (owner's test, 2026-12-03: the front stayed too clean
    // with only the swirl's share): a film, thickest on the bumper and grille, thinning toward the roof.
    float windDust = frontFace * (0.80 - 0.40 * smoothstep(0.8, 2.6, h));
    return saturate(max(max(side * (1.0 - 0.6 * frontFace), 0.95 * rearFace), windDust));
}

// One pixel per ground spot around the truck (`gGroundPts`): the picture's colour there, averaged over a few pixels,
// only where the depth is the ground's (not the truck, a pole, grass in front) and not a tagged vehicle piece.
// `a` = the share of pixels that were ground (0: none).
float4 GroundPS(VSOut inp) : SV_Target {
    uint i = min((uint)inp.pos.x, 7u);
    float4 g = gGroundPts[i];
    if (g.w < 0.5) return float4(0.0, 0.0, 0.0, 0.0);
    float zSpan = max(abs(gViewport.w - gViewport.z), 1e-4);
    float dExp = gViewport.z + g.z * zSpan;
    int2 maxD = int2(int(gDepthInfo.z), int(gDepthInfo.w));
    int2 maxP = int2(int(gPieceInfo.z), int(gPieceInfo.w));
    float3 sum = float3(0.0, 0.0, 0.0);
    float n = 0.0;
    // When nothing matched, why (the probe logs it, owner's tests 2026-12-06: no ground read for minutes): the
    // closest depth's relative miss among the untagged pixels, and its colour; or all of them the truck.
    float bestErr = 1e9;
    float3 bestCol = float3(0.0, 0.0, 0.0);
    [unroll] for (int k = 0; k < 9; k++) {
        float2 off = float2((float)(k % 3) - 1.0, (float)(k / 3) - 1.0) * 5.0;
        float2 px = g.xy / gViewport.xy + off;
        float d = gDepth.Load(int3(clamp(int2(px * gDepthInfo.xy), int2(0, 0), maxD), 0));
        int2 tPx = clamp(int2(px * gPieceInfo.xy), int2(0, 0), maxP);
        float tagged = max(gPiecePos.Load(int3(tPx, 0)).a, gMatPos.Load(int3(tPx, 0)).a);
        // Loose: on a hill the road leaves the truck's plane a little (2026-12-06: a sloping red road read as never
        // ground); what isn't soil is turned away by its colour afterwards (`dirt::soil_hue`).
        float relErr = abs(d - dExp) / max(dExp, 1e-6);
        if (tagged < 0.5 && relErr < bestErr) {
            bestErr = relErr;
            bestCol = gSceneColor.SampleLevel(gLinearClamp, px * gViewport.xy, 0).rgb;
        }
        // A tagged pixel right at the ground's depth is the ground all the same: the spots lie 1.2 m off the truck's
        // sides, its body far nearer the camera than that (owner's test, 2026-12-06: after the first minute every
        // spot read as the truck, 1 000+ an interval, and the colour stayed red on a grey road for good).
        bool atGround = abs(d - dExp) <= 0.00005 + dExp * 0.04;
        if (abs(d - dExp) <= 0.00005 + dExp * 0.15 && (tagged < 0.5 || atGround)) {
            // The ground's own colour (the G-buffer's albedo, shown as on screen) when bound: not darker in shade or
            // brighter in sun; else the picture's.
            float3 c = gSceneColor.SampleLevel(gLinearClamp, px * gViewport.xy, 0).rgb;
            if (gWeather.z > 0.5) {
                float3 a = gAlbedo.Load(int3(clamp(int2(px * gDepthInfo.xy), int2(0, 0), maxD), 0)).rgb;
                if (gWeather.z < 1.5) a = pow(saturate(a), 1.0 / 2.2);
                if (dot(a, float3(0.2126, 0.7152, 0.0722)) > 0.02) c = a;
            }
            sum += c;
            n += 1.0;
        }
    }
    if (n > 0.0) return float4(sum / n, n / 9.0);
    // `a` < 0: no match; -1 - its relative depth miss (capped), or -100 when every pixel was the truck.
    return bestErr < 1e8 ? float4(bestCol, -1.0 - min(bestErr, 50.0)) : float4(0.0, 0.0, 0.0, -100.0);
}

// "Ver peças": a pixel of the truck the dirt refuses is shown in `col` instead of dropped (white = a tagged piece's
// pixel out of its unit's box, orange = untagged and outside every fallback box, cyan = refused as flat ground), so the
// owner's screenshots say why an edge stays clean. Anything else, or with Ver peças off, is dropped as before.
float4 rejectShown(float3 c, float g, bool truckFrame, float3 col, float nrmY) {
    // The ground around the truck is refused rightly: not shown (it filled the view in front of the bumper).
    bool ground = c.y < g + 0.60 && abs(nrmY) > 0.80;
    if (gRainExtra.z > 0.5 && truckFrame && !ground) {
        float4 b = gUnitBounds[0];
        if (abs(c.x) < 2.2 && c.y > g + 0.15 && c.y < g + 4.6 && c.z > b.z - 0.3 && c.z < b.w + 0.3)
            return float4(col, 0.70);
    }
    // A trailer's piece refused (`c` in its own frame then): shown too, but never the ground (owner's videos,
    // 2026-12-04: trailer tyres went black now and then, with nothing to say why).
    if (gRainExtra.z > 0.5 && !truckFrame && !ground && abs(c.x) < 2.2 && c.y > g + 0.05 && c.y < g + 4.6)
        return float4(col, 0.70);
    discard;
    return float4(0.0, 0.0, 0.0, 0.0);
}

// A trailer standing against the truck without being coupled (owner's test, 2026-12-03, brought by the garage app) has
// no unit of its own: its body, from just above its coupling pin (the floor's underside) and from a little ahead of the
// pin, fell in the truck's boxes and took its mud. `c` in the truck's space.
// Coupled too, for what no piece tells (`gParkedHook.z` = 1 then).
bool inParkedTrailer(float3 c) {
    if (gParkedHook.w < 0.5) return false;
    float3 t = mul(gParkedTrailer, float4(c, 1.0)).xyz;
    if (abs(t.x) > 1.40 || t.y > gParkedHook.x + 4.60 || t.z < gParkedHook.y - 1.75) return false;
    // Under its floor only past the truck's real rear end (`w` is it + 0.8 m): its landing legs (Ver peças, 2026-12-03:
    // magenta there), not the truck's fenders and frame below it.
    return t.y >= gParkedHook.x + 0.10 || c.z > gUnitBounds[0].w - 0.80;
}

float4 CompPS(VSOut inp) : SV_Target {
    int2 maxP = int2(int(gPieceInfo.z), int(gPieceInfo.w));
    int2 pPx = clamp(int2(inp.pos.xy * gPieceInfo.xy), int2(0, 0), maxP);
    float4 pData = gPiecePos.Load(int3(pPx, 0));
    float pDepthSel = gPieceDepth.Load(int3(pPx, 0));

    int2 maxD = int2(int(gDepthInfo.z), int(gDepthInfo.w));
    int2 dPx = clamp(int2(inp.pos.xy * gDepthInfo.xy), int2(0, 0), maxD);
    float rawD = gDepth.Load(int3(dPx, 0));
    if (rawD <= gViewport.z + 1e-6) discard;

    // The geometry's piece first; the material's where none is there or it is covered, or where both are seen and
    // the material's lies in front (reversed Z: the greater). The two tags keep separate depths, so a piece tagged by
    // geometry just behind one tagged by material passes the tolerance too (owner's video 2026-12-05 20:46: the rear
    // mudguards' lower edge, a few cm in front of its tyre, went yellow in the frames the tyre's draw was matched:
    // taken for that draw's pixel off the tyre).
    {
        bool geoSeen = pData.a >= 0.5 && rawD <= pDepthSel + 0.00008 + rawD * 0.0035;
        float4 mData = gMatPos.Load(int3(pPx, 0));
        if (mData.a >= 29.5) {
            float mDepth = gMatDepth.Load(int3(pPx, 0));
            bool matSeen = rawD <= mDepth + 0.00008 + rawD * 0.0035;
            bool matNearer = matSeen && mDepth > pDepthSel + 0.000002;
            if ((!geoSeen && (pData.a < 0.5 || matSeen)) || (geoSeen && matNearer)) {
                pData = mData;
                pDepthSel = mDepth;
            }
        }
    }

    float2 uv = inp.pos.xy * gViewport.xy;
    float zSpan = max(abs(gViewport.w - gViewport.z), 1e-4);

    uint unitIdx = 0u;
    float3 chassisPos = float3(0.0, 0.0, 0.0);
    float3 sp = float3(0.0, 0.0, 0.0);
    float3 nrm = float3(0.0, 1.0, 0.0);
    float meterPerPx = 0.01;
    float camDist = 0.0;
    bool cabPaintFallback = false;
    bool mirrorFallback = false;
    bool isWheel = false;
    bool taggedHit = false;
    bool matTagged = false;
    // A tagged pixel whose piece something closer covered by the end of the G-buffer pass: the box fallback takes it.
    bool hiddenTag = false;
    // A wheel known by the tyre's circle (`onTyre`), not by its draw.
    bool tyreByCircle = false;
    // Ver peças: a trailer's piece covered by something closer, shown grey unless a tyre's circle takes the pixel.
    bool hiddenTrailerTag = false;

    if (pData.a >= 0.5) {
        // Tagged vehicle piece pixel: use it only when not occluded by a closer foreground surface in Reversed-Z.
        // When an untagged `eut2.truckpaint` panel (red cab/bumper) sits in front of a tagged tire/radiator behind it
        // (`rawD > pDepth`), fall through to `cabPaintFallback` using `rawD` — zero tire-shaped holes or parallax!
        float pDepth = pDepthSel;
        // Scale Reversed-Z occlusion tolerance slightly with depth so neither close-up curved tires nor medium-range
        // multi-pass decals drop out from tiny sub-pixel depth differences while foreground poles/trees still occlude.
        if (rawD <= pDepth + 0.00008 + rawD * 0.0035) {
            float useD = max(rawD, pDepth);
            // Tag 30: a piece the geometry missed, recognised by its material (a mod's cab): the unit is the one
            // whose real body box holds the pixel (nearest its middle when two do, as at the fifth wheel).
            matTagged = (pData.a >= 29.5);
            // Tag 31 (33): its draw's pivot was by no unit: only what lies well inside a unit's real body.
            // 32/33: a tyre's material, a wheel's pixel.
            bool matWheel = (pData.a >= 31.5);
            bool matFar = matWheel ? (pData.a >= 32.5) : (pData.a >= 30.5);
            isWheel = !matTagged && (pData.a >= 10.5);
            unitIdx = matTagged ? 0u : min((uint)round(pData.a - (isWheel ? 10.0 : 0.0)) - 1u, 4u);
            float ndcZ = (useD - gViewport.z) / zSpan;
            float2 ndcXY = float2(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0);
            float4 viewH = mul(gInvProj, float4(ndcXY, ndcZ, 1.0));
            if (matTagged) {
                if (abs(viewH.w) < 1e-6) discard;
                float3 vp0 = viewH.xyz / viewH.w;
                float best = 1e9;
                uint pick = 99u;
                [unroll] for (uint u = 0u; u < 5u; u++) {
                    if (gUnitMeta[u].y < 0.5) continue;
                    float3 c = mul(gInvUnitMV[u], float4(vp0, 1.0)).xyz;
                    float4 b = gUnitBounds[u];
                    float fz = b.z + 1.20 - 0.60;
                    float rz = b.w - (u == 0u ? 0.80 : 1.20) + 0.40;
                    float halfX = max(b.y - 0.45, 0.90);
                    if (matFar) {
                        fz = b.z + 1.20;
                        rz = b.w - (u == 0u ? 0.80 : 1.20);
                        // Its width as a near one's: whether a mudguard's pivot counts as near changed frame to frame
                        // and its outer half flickered (owner's screenshots, 2026-12-04). The traffic car stood behind.
                    }
                    // At the wheels' height out to the outer tyre's face and its mudguard's lip (owner's video
                    // 2026-12-05 19:16: the rodotrem's mudguards' black outer edge never took dirt, cut off at 0.95 m).
                    if (gUnitWheel[u].x > 0.2 && gUnitWheel[u].y > 0.3
                        && c.y < gUnitWheel[u].z + gUnitWheel[u].x + 0.40)
                        halfX = max(halfX, gUnitWheel[u].y + 0.34);
                    if (abs(c.x) > halfX || c.z < fz || c.z > rz) continue;
                    if (c.y < gUnitMeta[u].x - 0.10 || c.y > gUnitMeta[u].x + 4.60) continue;
                    // Behind the cab the tractor is only chassis, fenders and fifth wheel, all low: what stands higher
                    // there is the trailer's front (owner's test, 2026-12-03: a clean trailer's front took the
                    // tractor's mud).
                    // A trailer parked behind without being coupled (owner's test, 2026-12-03, trailer brought by the
                    // garage app) has no unit of its own: its lower rail, ~1.2-1.6 m up, fell in the tractor's box.
                    // Behind the cab the tractor's own tallest low pieces (fenders, fifth wheel) end near 1.25 m.
                    if (u == 0u && c.z > 1.45 && c.y > gUnitMeta[u].x + 1.30) continue;
                    if (u == 0u && inParkedTrailer(c)) continue;
                    // Grass tufts by the wheels, drawn with a shader that also draws bodies (Ver peças, owner's video
                    // 2026-12-03: magenta tufts): nothing of a vehicle hangs within ~0.22 m of where its tyres meet
                    // the ground (the SDK's hubs less the tyre's radius).
                    if (!matWheel && gUnitWheel[u].x > 0.2 && c.y < gUnitWheel[u].z - gUnitWheel[u].x + 0.22) continue;
                    float d = abs(c.z - 0.5 * (fz + rz)) / max(0.5 * (rz - fz), 0.5);
                    if (d < best) { best = d; pick = u; }
                }
                if (pick > 4u) discard;
                unitIdx = pick;
                isWheel = matWheel;
            }
            if (gUnitMeta[unitIdx].y >= 0.5) {
                if (abs(viewH.w) >= 1e-6) {
                    float3 viewPos = viewH.xyz / viewH.w;
                    camDist = length(viewPos);
                    chassisPos = mul(gInvUnitMV[unitIdx], float4(viewPos, 1.0)).xyz;
                    computeEdgeSafeBasis(dPx, maxD, useD, viewPos, gInvUnitMV[unitIdx], zSpan, nrm, meterPerPx);

                    float groundY = gUnitMeta[unitIdx].x;
                    float4 uBounds = gUnitBounds[unitIdx];
                    // Reject flat horizontal ground/road/fakeshadow quads at ground level while keeping
                    // verified wheel/tire pieces dirty all the way down to the tire contact patch!
                    float minY = isWheel ? (groundY - 0.30) : (groundY - 0.10);
                    if (chassisPos.y >= minY
                        // The model's flat shadow quad under the vehicle: on a hill's crest the ground between
                        // the axles rises above the wheels' line, so it sits well above `groundY` (owner's test,
                        // 2026-12-02: a pale patch on the ground under truck and trailer). No body panel lies flat
                        // that low (the lowest steps are ~0.45 m up).
                        && (isWheel || !(chassisPos.y < groundY + 0.35 && abs(nrm.y) > 0.85))
                        // Still flickered (owner's video, 2026-12-03): with the suspension bouncing or diving under
                        // braking, a ground-hugging quad drawn with the truck rose past those margins for a frame.
                        // Nothing of the truck lies flat that low, body or wheel: the cab fallback's own rule.
                        // Not for a wheel: the rim's barrel faces up at its bottom, ~0.25 m up (owner's test,
                        // 2026-12-03: a clean crescent low in every rim).
                        && (isWheel || !(chassisPos.y < groundY + 0.60 && abs(nrm.y) > 0.80))
                        // The patch stayed (owner's test, 2026-12-02 22:40): a flat ground-level draw taken for a
                        // wheel (its pivot near a hub) skipped the test above. A tyre has no flat face lying that low
                        // (its contact patch is hidden under it), so the ground is refused for wheels too: up to just
                        // above where the tyre meets the road (its hub less its radius, when the SDK said them).
                        // Never paint flat asphalt within 16 cm of the live ground (even inside a tyre's side projection;
                        // rim inner barrels sit >= ~22 cm above ground and remain unaffected).
                        && !(isWheel && abs(nrm.y) > 0.72 && chassisPos.y < groundY + 0.16)
                        && !(isWheel && abs(nrm.y) > 0.78 && chassisPos.y < groundY + 0.60
                            && outsideTyres(unitIdx, chassisPos))
                        && chassisPos.x >= uBounds.x && chassisPos.x <= uBounds.y
                        && chassisPos.z >= uBounds.z && chassisPos.z <= uBounds.w
                        // A piece the truck's own: only an uncoupled trailer's body is taken for it (a coupled one's
                        // pieces are its own unit's); coupled, the truck's fender tops just under it stayed clean.
                        && !(unitIdx == 0u && !isWheel && gParkedHook.z < 0.5 && inParkedTrailer(chassisPos)))
                    {
                        sp = matTagged ? chassisPos : pData.xyz;
                        taggedHit = true;
                        // A tyre's material is also its mudguard's (a mod rodotrem's, owner's video 2026-12-05: the
                        // mudguard's part over the tyre turned blue, a wheel's, and looked gone as the camera
                        // turned): by material only, a wheel's pixel lies on the tyre's circle, the mudguard just off it.
                        if (isWheel && beyondTyres(unitIdx, chassisPos, matTagged ? 0.01 : 0.12)) isWheel = false;
                        // Its skirt hangs outside the tyre's outer face (the SDK's outer tyre middle + half a tread).
                        if (isWheel && matTagged && gUnitWheel[unitIdx].y > 0.3
                            && abs(chassisPos.x) > gUnitWheel[unitIdx].y + 0.17) isWheel = false;
                        // A tyre's pixel tagged as a body piece (a mod's rubber drawn with a body's matrix or
                        // material, owner's videos 2026-12-05: yellow tyres on the rodotrem): on the unit's own tyre
                        // it is a wheel, whatever drew it.
                        // Any unit's: a rubber drawn right after another unit's piece took that piece's tag (Ver
                        // peças, owner's video 2026-12-05: the last trailer's tyres yellow, then blue, frame to frame).
                        if (!isWheel) {
                            [unroll] for (uint ou = 0u; ou < 5u; ou++) {
                                if (tyreByCircle || gUnitMeta[ou].y < 0.5) continue;
                                float3 oc = mul(gInvUnitMV[ou], float4(viewPos, 1.0)).xyz;
                                if (onTyre(ou, oc)) {
                                    isWheel = true;
                                    tyreByCircle = true;
                                    unitIdx = ou;
                                    chassisPos = oc;
                                    sp = oc;
                                    matTagged = true;
                                }
                            }
                        }
                    } else {
                        return rejectShown(chassisPos, groundY, unitIdx == 0u, isWheel ? float3(0.75, 0.75, 1.0) : float3(1.0, 1.0, 1.0), nrm.y);
                    }
                } else {
                    discard;
                }
            } else {
                discard;
            }
        } else {
            hiddenTag = true;
            // Ver peças: a trailer's piece covered by something closer (the truck's fallback never takes it) in grey.
            uint tagU = (pData.a >= 29.5) ? 99u : min((uint)round(pData.a - (pData.a >= 10.5 ? 10.0 : 0.0)) - 1u, 4u);
            hiddenTrailerTag = tagU >= 1u && tagU <= 4u;
        }
    }

    if (!taggedHit) {
        // Elevated cab-body paint fallback for `eut2.truckpaint` surfaces (e.g. stock SCS painted cab/bumper/doors)
        // whose shader skips per-piece tagging: strictly elevated >= 0.25 m above ground (zero road/curb bleed),
        // full physical tractor cab/bumper width (~2.64 m), and excluded around the walking character.
        bool truckOn = gUnitMeta[0].y >= 0.5;
        if (!truckOn && gUnitMeta[1].y < 0.5) discard;
        float ndcZ = (rawD - gViewport.z) / zSpan;
        float2 ndcXY = float2(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0);
        float4 viewH = mul(gInvProj, float4(ndcXY, ndcZ, 1.0));
        if (abs(viewH.w) < 1e-6) discard;
        float3 viewPos = viewH.xyz / viewH.w;
        camDist = length(viewPos);
        chassisPos = mul(gInvUnitMV[0], float4(viewPos, 1.0)).xyz;
        // A pixel on a unit's tyre that no tag reached (a mod's rubber drawn by no draw the plugin recognises, owner's
        // video 2026-12-05: a red ring round the tractor's middle tyre, its rim blue): a wheel of that unit by the
        // tyre's circle. Never the walking character standing against it.
        unitIdx = 0u;
        float2 dTyreWalker = chassisPos.xz - gSceneMeta.zw;
        if (truckOn && dot(dTyreWalker, dTyreWalker) >= 0.90 * 0.90) {
            [unroll] for (uint tu = 0u; tu < 5u; tu++) {
                if (tyreByCircle || gUnitMeta[tu].y < 0.5) continue;
                float3 tc = mul(gInvUnitMV[tu], float4(viewPos, 1.0)).xyz;
                if (onTyre(tu, tc)) {
                    tyreByCircle = true;
                    unitIdx = tu;
                    chassisPos = tc;
                }
            }
        }
        if (truckOn) computeEdgeSafeBasis(dPx, maxD, rawD, viewPos, gInvUnitMV[unitIdx], zSpan, nrm, meterPerPx);
        // Never let the untagged tyre-circle fallback bleed onto flat asphalt beside/under a wheel
        // (e.g. when air suspension is lowered or on uneven pavement).
        if (tyreByCircle && abs(nrm.y) > 0.72 && chassisPos.y < gUnitMeta[unitIdx].x + 0.30) {
            tyreByCircle = false;
            unitIdx = 0u;
            chassisPos = mul(gInvUnitMV[0], float4(viewPos, 1.0)).xyz;
            computeEdgeSafeBasis(dPx, maxD, rawD, viewPos, gInvUnitMV[0], zSpan, nrm, meterPerPx);
        }
        if (!tyreByCircle && hiddenTrailerTag && gRainExtra.z > 0.5) return float4(0.35, 0.35, 0.35, 0.70);
        if (tyreByCircle) {
            isWheel = true;
            taggedHit = true;
            matTagged = true;
            sp = chassisPos;
        } else {

        float groundY = gUnitMeta[0].x;
        float4 uBounds = gUnitBounds[0];
        // Full tractor cab & front bumper width (~±1.32 m = 2.64 m); extend height up to 3.65 m when rain drops
        // are active so tall sleepers/roofs get seamless droplets with no horizontal cutoff.
        float cabHalfW = clamp(uBounds.y - 0.18, 1.32, 1.42);
        // `uBounds.z` is the front axle - 2.2 m (room for tagging); the bumper is ~1.5 m ahead of the axle.
        float cabMinZ = uBounds.z + 0.65;
        float cabMaxZ = min(uBounds.w, 1.45);
        // The whole cab, roof included, rain or not (owner's test, 2026-12-03: a mod Scania's cab is drawn by no piece
        // the plugin recognises, and above 2.35 m it got no dirt at all, a clean band under the roof).
        float cabMaxY = 3.95;
        float ax = abs(chassisPos.x);
        float hy = chassisPos.y - groundY;
        bool inCab = ax <= cabHalfW && hy >= 0.25 && hy <= cabMaxY
            && chassisPos.z >= cabMinZ && chassisPos.z <= cabMaxZ;
        // The rear wheels' fenders (owner's test, 2026-12-03: a mod Scania's stayed clean): outside the frame rails, at
        // wheel-arch height, from behind the cab to just past the last axle (`uBounds.w` is the rear + 0.8 m).
        // Its lower lip, above the mud flap, sits ~0.35 m up (owner's test, 2026-12-03: a clean strip along it).
        // Its inner edge, toward the frame, reaches in to ~0.40 m from the middle (Ver peças, 2026-12-03: orange there).
        // Its top ends ~1.25 m up: above that, behind the cab, is a trailer parked without being coupled, which has no
        // unit of its own (owner's test, 2026-12-03: its lower band, up to 1.50 m, took the tractor's mud).
        bool inFender = ax >= 0.35 && ax <= cabHalfW + 0.15 && hy >= 0.30 && hy <= 1.30
            && chassisPos.z > cabMaxZ && chassisPos.z <= uBounds.w - 0.40;
        // The rear end's cross bar and lamp bar, across the middle (same screenshots: orange over the lamps).
        bool inRearEnd = ax <= cabHalfW + 0.15 && hy >= 0.30 && hy <= 1.30
            && chassisPos.z >= uBounds.w - 1.60 && chassisPos.z <= uBounds.w - 0.20;
        // The mirrors stand out of the cab's sides at the front, ~1.5-2.9 m up (same test: their housings stayed clean).
        bool inMirror = ax > cabHalfW && ax <= cabHalfW + 0.45 && hy >= 1.40 && hy <= 2.95
            && chassisPos.z >= cabMinZ && chassisPos.z <= cabMinZ + 1.40;
        bool onTruck = truckOn && (inCab || inFender || inMirror || inRearEnd);
        // A trailer's body no draw told (owner's screenshots, 2026-12-25: a protected mod's tipper, its frame known and
        // its whole box not, so clean while the rest was dirty): what stands inside a trailer's own body is that trailer.
        // Its width is the road's most (2.6 m), its rear the real one, and low down only past the truck's own end.
        if (!onTruck || (!inCab && hy > 1.30)) {
            uint inside = 0u;
            float3 at = float3(0.0, 0.0, 0.0);
            [unroll] for (uint v = 1u; v < 5u; v++) {
                if (inside != 0u || gUnitMeta[v].y < 0.5) continue;
                float3 c = mul(gInvUnitMV[v], float4(viewPos, 1.0)).xyz;
                float up = c.y - gUnitMeta[v].x;
                float low = (!truckOn || chassisPos.z > uBounds.w) ? 0.80 : 1.30;
                if (abs(c.x) <= 1.33 && up >= low && up <= 4.40 && c.z >= gUnitBounds[v].z + 0.60 && c.z <= gUnitMeta[v].w) {
                    inside = v;
                    at = c;
                }
            }
            float2 dMan = chassisPos.xz - gSceneMeta.zw;
            if (inside != 0u && !(truckOn && dot(dMan, dMan) < 0.45 * 0.45)) {
                unitIdx = inside;
                chassisPos = at;
                sp = at;
                computeEdgeSafeBasis(dPx, maxD, rawD, viewPos, gInvUnitMV[unitIdx], zSpan, nrm, meterPerPx);
                cabPaintFallback = true;
            }
        }
        if (!cabPaintFallback) {
        if (!truckOn) discard;
        if (!onTruck) return rejectShown(chassisPos, groundY, true, float3(1.0, 0.55, 0.0), nrm.y);
        if (inParkedTrailer(chassisPos)) return rejectShown(chassisPos, groundY, true, float3(1.0, 0.92, 0.10), nrm.y);
        mirrorFallback = inMirror && !inCab;
        if (hy < 0.60 && abs(nrm.y) > 0.80) // the ground on a crest, not the cab
            return rejectShown(chassisPos, groundY, true, float3(0.0, 0.95, 0.95), nrm.y);
        // Never touch the walking character in Modo Personagem (generous 0.90 m radius covers arms/legs while running).
        float2 dWalker = chassisPos.xz - gSceneMeta.zw;
        if (dot(dWalker, dWalker) < 0.90 * 0.90) discard;

        unitIdx = 0u;
        sp = chassisPos;
        cabPaintFallback = true;
        }
        }
    }

    float4 dirt = gUnitDirt[unitIdx];
    float groundY = gUnitMeta[unitIdx].x;
    float4 ub = gUnitBounds[unitIdx];
    bool isTrailer = (unitIdx >= 1u);

    // Flat ground ahead of or behind the vehicle (owner's test, 2026-12-02 23:30): with the truck in a dip the road
    // ahead rises above its floor and got painted, a beige patch in front of the bumper. Nothing flat and low lies
    // outside the axles' box (front axle - 1 m .. rear), the bumpers are upright.
    float bodyFrontZ = ub.z + 1.20;
    float bodyRearZ = ub.w - (isTrailer ? 1.20 : 0.80);
    if (chassisPos.y < groundY + 0.60 && abs(nrm.y) > 0.70 && (chassisPos.z < bodyFrontZ || chassisPos.z > bodyRearZ))
        return rejectShown(chassisPos, groundY, unitIdx == 0u, float3(0.0, 0.95, 0.95), nrm.y);

    // "Ver peças" (phone): each pixel the dirt would go on, coloured by how it was recognised: green = truck body
    // piece, yellow = trailer body piece, blue = wheel, magenta = recognised by its material only (fase 1), red = the
    // cab's paint fallback (a guess by box, no piece), pink = that fallback for a piece's pixel something closer covered.
    if (gRainExtra.z > 0.5) {
        float3 c = (cabPaintFallback && hiddenTag) ? float3(1.0, 0.62, 0.78)
                 : cabPaintFallback ? float3(1.0, 0.12, 0.08)
                 : (matTagged && !isWheel) ? float3(0.95, 0.20, 0.95)
                 : tyreByCircle     ? float3(0.40, 0.80, 1.0)
                 : isWheel          ? float3(0.15, 0.45, 1.0)
                 : isTrailer        ? float3(1.0, 0.85, 0.10)
                 :                    float3(0.15, 1.0, 0.25);
        return float4(c, 0.62);
    }

    // Lock tractor cab dirt, wash mask, and raindrops to the live suspended cab (`truck.cabin.offset`):
    // smooth blend across the physical bumper-to-cab seam (`h ~ 0.76..0.92 m`) and ahead of the fuel tanks so
    // the cab rocks/pitches/rolls with its dirt & water droplets while lower bumper, wheels & tanks stay on chassis.
    float rawH = max(chassisPos.y - groundY, 0.0);
    float frontAxleZ0 = ub.z + 2.20;
    float cabWeight = (!isTrailer && !isWheel)
        ? (smoothstep(0.76, 0.92, rawH) * (1.0 - smoothstep(frontAxleZ0 + 2.25, frontAxleZ0 + 2.65, chassisPos.z)))
        : 0.0;
    float3 surfPos = (cabWeight > 0.001)
        ? lerp(chassisPos, mul(gCabInv, float4(chassisPos, 1.0)).xyz, cabWeight)
        : chassisPos;
    // A piece matched by geometry keeps its pattern in its own frame, exact with the GPU's (the unit's frame, from the
    // depth, made the pattern swim a little on fenders and tanks as the truck moved: owner's test, 2026-12-03).
    if (cabPaintFallback || matTagged) {
        sp = surfPos;
    }
    // A wheel's pattern by where on the wheel, not which way it has turned: across its width and out from its hub,
    // the same however it was recognised (its draw's own frame, or its tyre's circle from the unit's) and however it
    // spins. Its rings stay put on a rolling wheel and under a moving camera (owner's videos 2026-12-05: a tyre
    // flickered parked, swapping between two patterns, then while driving, a pattern turned by the SDK's rotation or
    // drawn from the unit's frame shimmering on the spinning tyre).
    // Where round the tyre (its own frame: a clod turns with the wheel drawn by itself), for the clods of mud.
    // The tyre's face flat in its own frame (`wheelFace`) and which way is up on it (`wheelUp`): the textures laid
    // on that face, not by radius alone, which drew them as rings round the hub and streaks on the rim (owner's
    // test in mud, 2026-12-06: "a textura do pneu ficou estranha").
    float wheelAngle = 0.0;
    float wheelRadius = 0.0;
    float2 wheelFace = float2(0.0, 0.0);
    float2 wheelUp = float2(1.0, 0.0);
    if (isWheel) {
        bool byDraw = !tyreByCircle && !matTagged;
        float wheelLat = abs(sp.x);
        float wheelRad = length(sp.yz);
        wheelAngle = atan2(sp.y, sp.z);
        wheelFace = sp.yz;
        bool onWheel = byDraw;
        if (!byDraw) {
            int tAxle = wheelAxle(unitIdx, chassisPos);
            if (tAxle >= 0) {
                float3 tl = tyreLocal(unitIdx, chassisPos, tAxle);
                wheelLat = abs(tl.x);
                wheelRad = length(tl.yz);
                wheelAngle = atan2(tl.y, tl.z);
                wheelFace = tl.yz;
                float turnA = wheelTurn(unitIdx, tAxle) * 6.2831853;
                wheelUp = float2(cos(turnA), sin(turnA));
                onWheel = true;
            }
        }
        if (onWheel) sp = float3(wheelLat, wheelFace.x, wheelFace.y);
        wheelRadius = wheelRad;
    }

    // 3D per-unit WAP pressure-washer mask: R = washed progress, G = 3D snow-foam coat.
    float3 washUvw = float3(
        saturate((surfPos.x - ub.x) / max(ub.y - ub.x, 0.1)),
        saturate((surfPos.y - groundY) / 3.6),
        saturate((surfPos.z - ub.z) / max(ub.w - ub.z, 0.1))
    );
    float washW = (float(unitIdx) + clamp(washUvw.z, 0.016, 0.984)) * 0.2;
    float2 wf = gWashMask.SampleLevel(gLinearClamp, float3(washUvw.x, washUvw.y, washW), 0.0);
    float washed = wf.r;
    float foam = wf.g;
    // The foam a hand's width above: what slides down from it runs over here (owner, 2026-12-06: "que fique
    // escorrendo igual na vida real").
    float foamAbove = isWheel ? 0.0 : gWashMask.SampleLevel(gLinearClamp,
        float3(washUvw.x, saturate(washUvw.y + 0.30 / 3.6), washW), 0.0).g;

    bool rainAllowed = (gRainMeta.w > 0.01 && gRainMeta.x > 0.015 && !isWheel && !(cabPaintFallback && gRainExtra.x > 0.5));
    if (dirt.x + dirt.y + dirt.z + gUnitDustCol[unitIdx].w <= 0.015 && foam <= 0.025 && foamAbove <= 0.05 && !rainAllowed) discard;

    float h = max(surfPos.y - groundY, 0.0);
    float sideMask = saturate(abs(nrm.x) * 1.15);
    float topMask = saturate(abs(nrm.y));
    // A trailer's top (its tarp, its box's roof, the tipper's rim): the road's dust settles on what faces up, however
    // high, as a thin film; dust only, never mud (owner 2026-12-06: "só poeira, não lama ... em cima da carreta",
    // the rain rinsing it off as it does the rest: `raining` below, `dirt.rs` the dust's own).
    float roofDust = isTrailer ? smoothstep(0.55, 0.85, nrm.y) : 0.0;

    // Height gradients modeled from real dirty trucks:
    // - Dense crust on tires, fenders, fuel tanks, steps, lower bumper & chassis (0..1.45m)
    // - Smooth aerodynamic dust/spray gradient climbing cab doors & trailer sides (1.15..2.50m)
    float lowerCrust = saturate(1.0 - smoothstep(0.85, 1.50, h));
    float sideSpray  = saturate(1.0 - smoothstep(1.20, isTrailer ? 3.00 : 2.40, h));
    float topDust    = saturate(1.0 - smoothstep(1.50, isTrailer ? 3.20 : 2.55, h));

    // With the vehicle's real axles known (the SDK's wheel positions), where it gets dirty comes from what throws
    // the dirt (see `sprayExposure`, `dustExposure`) instead of fixed heights; a little of the old gradient stays as
    // a floor so nothing goes suddenly clean. Without them (a trailer not configured yet), the old gradient.
    float sprayZone = lowerCrust;
    if (gUnitWheel[unitIdx].w > 0.5) {
        float frontZ = ub.z + 1.20;
        float rearZ = ub.w - (isTrailer ? 1.20 : 0.80);
        sprayZone = sprayExposure(unitIdx, chassisPos, frontZ);
        // The tractor's bumper meets the spray and splashes of the road ahead (same test): mud low on its front faces.
        if (!isTrailer)
            sprayZone = max(sprayZone, 0.75 * smoothstep(0.55, 0.85, -nrm.z) * (1.0 - smoothstep(0.75, 1.55, h)));
        float dustZone = dustExposure(chassisPos, nrm, frontZ, rearZ, h, isTrailer);
        lowerCrust = saturate(0.30 * lowerCrust + 0.95 * sprayZone);
        // A trailer's sides keep more of the old gradient: its body rides high over its wheels and was left nearly
        // clean (owner's test, 2026-12-06: "a carreta também tá sujando muito pouco").
        sideSpray = saturate((isTrailer ? 0.60 : 0.35) * sideSpray + 0.85 * max(dustZone, 0.8 * sprayZone));
    }

    // Gentle 3D domain warp for natural organic flow (no repetitive tiling).
    float3 warp = float3(
        noise3(sp * 1.9 + float3(3.1, 1.7, 5.2)),
        noise3(sp * 1.9 + float3(8.4, 2.9, 1.3)),
        noise3(sp * 1.9 + float3(2.2, 7.6, 4.1))
    ) - 0.5;
    float3 wp = sp + warp * 0.25;

    // Fase 3: our textures (`dirtTri`). Each unit its own place on the tiles, so a semi and its dolly don't wear
    // the same splashes. A wheel by its width and radius, the same however it spins (`sp` above).
    float3 tp = wp + float3(float(unitIdx) * 3.71, float(unitIdx) * 1.13, float(unitIdx) * 5.29);
    float3 tn = isWheel ? float3(1.0, 0.0, 0.0) : nrm;
    float4 tDust, tMud, tRel;
    // A tyre's mud in bigger lumps (the tiles 1.7x larger on it): clods, not specks.
    float tScale = isWheel ? 0.6 : 1.0;
    dirtTri(tp * tScale, tn, meterPerPx * tScale, tDust, tMud, tRel);
    float4 tStr = isWheel ? float4(0.0, 0.5, 0.0, 0.0) : streakTri(sp + float3(float(unitIdx) * 2.3, 0.0, 0.0), nrm, meterPerPx);

    // 1) Smooth continuous road-dust coat (like the Volvo FH & 1620 references — NOT big cow-spot blobs!): the
    //    broad noise keeps it from repeating, the texture's coat gives it its texture.
    float broadVar = fbm3(wp * float3(1.6, 1.8, 1.4));
    // The owner's dust picture (2026-12-06) gives the coat its clouds and runs down the sides, so it leads now; its
    // mean is 0.5, so far away (the mip's mean) the coat is what it was.
    float coat = saturate(0.50 + 0.30 * broadVar + 0.90 * (tDust.r - 0.5));

    // 2) Fine gritty sand/clay micro-grain: the texture's, its mips averaging it far away (no shimmer).
    float grain = tDust.g;

    // 3) Fine mud speckles and splashes & vertical rain/wheel-spray streaks, from the textures.
    float drips = tStr.r;
    // Around the far value the old noise had (0.32), the texture only adding its detail: a texture's mip far away
    // is its mean (0.175 here), and fed straight in it made the sides' dirt thin out whenever the camera drew back
    // (owner, 2026-12-06: the sides cleaner at speed, dirty again when stopped). The means: `dirt_tex::tests::means`.
    float fineSpeckles = saturate(0.32 + (tDust.b * 0.80 + tMud.r * 0.65) - 0.175);
    float dripStreaks = saturate((drips - 0.082) * 1.5) * (0.55 + 0.45 * sideMask);
    float detailSpray = saturate(fineSpeckles * 0.85 + dripStreaks * 0.55);

    // Layer weights:
    // - Dry dust forms a realistic continuous gradient up fenders, tanks, doors, and trailer body.
    float dustAmt = saturate(dirt.x * (
        lowerCrust * coat * (0.78 + 0.22 * grain)
        + sideSpray * coat * (0.52 + 0.48 * detailSpray) * (0.70 + 0.30 * sideMask)
        + topDust * topMask * coat * 0.45
        + roofDust * coat * (0.80 + 0.20 * grain) * 0.50
    ));
    // - Mud builds thicker at wheel/tank/bumper height with fine splatters & vertical streaks above.
    //   Thick (owner's test, 2026-12-06: "mesmo no 100% o barro tá ralo"): a crust low down that the coat's clouds
    //   only vary, not break up.
    float mudAmt = saturate(dirt.y * 1.30 * (
        lowerCrust * (0.45 + 0.40 * coat + 0.45 * detailSpray) * (0.72 + 0.28 * grain)
        + sideSpray * (0.20 + detailSpray) * 0.85
    ) * (1.0 - roofDust * smoothstep(2.6, 3.2, h)));
    // - A wheel rolls through the mud itself: more of it, thickest where the texture's splashes and crust are (the
    //   owner, 2026-12-06: tyres in mud end up caked).
    //   In rain or on a wet dirt road the tyre picks it up by the lump (the owner, 2026-12-06: "lama com volume").
    float wheelWet = saturate(dirt.w + gWeather.y);
    // Clods stuck on the tyre (owner's test, 2026-12-06: "os toletes de lama ... grudada na beirada do pneu", not a
    // painted film): the mud photo laid round the tyre (4 tiles to a turn, so it meets itself) and out from the hub,
    // its lumps kept solid where they stand high, most on the tyre's outer edge; between them only a thin film.
    float wheelClods = 0.0;
    float wheelClodTop = 0.0;
    if (isWheel) {
        float g = meterPerPx * 1.6;
        // Laid flat on the tyre's face (and across the tread by its width), each unit elsewhere on the photo.
        // Across the tread only (where the face turns outward): on the dished rim the width smeared it in swirls.
        float onTread = 1.0 - smoothstep(0.20, 0.42, abs(nrm.x));
        float2 cuv = float2(wheelFace.y + sp.x * 0.7 * onTread, -wheelFace.x) * 1.6 + float2(float(unitIdx) * 0.37, float(unitIdx) * 0.61);
        float4 cm = gDirtTex.SampleGrad(gWrap, float3(cuv, 1.0), float2(g, 0.0), float2(0.0, g));
        // A little higher up on the face: how the lump leans, so its top is lit and its underside in shade.
        float2 cuvUp = cuv + float2(wheelUp.y, -wheelUp.x) * 0.035;
        float4 cmUp = gDirtTex.SampleGrad(gWrap, float3(cuvUp, 1.0), float2(g, 0.0), float2(0.0, g));
        float field = saturate((cm.b - 0.10) * 3.0 + cm.r * 0.6);
        float fieldUp = saturate((cmUp.b - 0.10) * 3.0 + cmUp.r * 0.6);
        float edge = smoothstep(0.33, 0.42, wheelRadius) * (1.0 - smoothstep(0.54, 0.59, wheelRadius));
        // The rim takes a few splashes, the rubber the lumps (owner's test 2026-12-06: the rim patched all over).
        float reach = saturate(dirt.y * 1.5) * (0.80 + 0.20 * wheelWet) * lerp(0.35, 1.0, smoothstep(0.30, 0.38, wheelRadius));
        // Soft-edged lumps, not cut-out patches.
        wheelClods = smoothstep(0.50, 0.74, field + 0.28 * edge + 0.08 * wheelWet - 0.05) * reach;
        // -1 underside .. +1 top: the lump rising toward up there is its underside, falling away its top.
        wheelClodTop = saturate(0.5 + (field - fieldUp) * 4.0) * 2.0 - 1.0;
        float film = dirt.y * (0.40 + 0.25 * wheelWet) * (0.55 + 0.45 * coat);
        mudAmt = saturate(max(mudAmt * 0.55 + film, wheelClods));
    }
    // - Wet-asphalt grime concentrates low on chassis, tanks, and rear: the road's grey spray of water and soot as the
    //   owner's references have it (2026-12-09): fine speckles first, then the spray running down in streaks as it builds.
    //   The texture's means (R 0.12, G 0.24, B 0.14) keep it about as much as the even film was, far away.
    float4 tSpr = isWheel ? float4(0.12, 0.24, 0.14, 0.5) : sprayTri(sp + float3(float(unitIdx) * 1.7, 0.0, 0.0), nrm, meterPerPx);
    float sprayPat = lerp(tSpr.r * 2.0, tSpr.g + 0.8 * tSpr.b, smoothstep(0.15, 0.75, dirt.z));
    float grimeAmt = saturate(dirt.z * lowerCrust * (0.22 * coat + 1.55 * sprayPat) * (0.80 + 0.20 * grain));
    // - Winter road salt: where the slush spray reaches, showing white as the brine dries.
    float saltAmt = saturate(gUnitDustCol[unitIdx].w * sprayZone * coat * (0.55 + 0.45 * grain) * (1.0 - 0.75 * dirt.w));

    // Rain falling now rinses the loose dust off what faces up and into it, and leaves it in streaks on the sides.
    float raining = gWeather.x;
    if (raining > 0.01) {
        float facing = saturate(max(nrm.y, 0.0) + 0.6 * max(-nrm.z, 0.0));
        float streaks = saturate(drips * 1.6);
        dustAmt *= 1.0 - raining * (0.75 * facing + 0.45 * sideMask * (1.0 - streaks));
        saltAmt *= 1.0 - 0.5 * raining * facing;
    }

    // Protect cab upper windows/windshield cleanly (actual door paint runs up to ~1.95 m on high-cab Euro trucks;
    // on untagged fallback pixels keep front windshield & wipers clean above ~1.60 m while side doors dirty up to ~1.95 m).
    // The windshield's lower limit only on the front's middle, where the glass is, and eased in by the facing: the
    // cab's front corners took it (it switched at |n.z| 0.55) and showed a clean area cut by a line beside the
    // headlight (owner's test, 2026-12-06).
    float windshieldFace = smoothstep(0.45, 0.75, abs(nrm.z)) * (1.0 - smoothstep(0.80, 1.05, abs(chassisPos.x)));
    float glassGuard = isTrailer
        ? 1.0
        : (cabPaintFallback
            ? (mirrorFallback ? 1.0 : lerp(1.0 - 0.96 * smoothstep(1.80, 2.10, h),
                                           1.0 - 0.96 * smoothstep(1.55, 1.82, h), windshieldFace))
            : (1.0 - 0.88 * smoothstep(1.95, 2.35, h)));
    // Tire tread asphalt cleaning: ONLY runs on genuine wheel/tire pieces (`isWheel == true`), combining
    // the wheel's exact local radius (`length(sp.yz)`) with the full 32-bit depth normal `nrm.x` (never
    // `ddx(sp)` from RGBA16F, which quantizes to zero when standing 0.5 m from the tire in 1st person!).
    // Works identically at any camera distance/angle and NEVER touches tanks, mudflaps, or fenders!
    float treadKeep = 1.0;
    if (isWheel) {
        float wheelR = length(sp.yz);
        float treadNorm = saturate(1.0 - smoothstep(0.20, 0.42, abs(nrm.x)));
        float outerCrown = smoothstep(0.475, 0.515, wheelR);
        // Past the tyre (owner's test, 2026-12-03): a mod's fender drawn with the wheel (its pivot the hub) was taken
        // for the crown and cleaned, purple edges on dirty fenders. A truck tyre ends by ~0.55 m from the hub.
        float pastTyre = smoothstep(0.56, 0.61, wheelR);
        float treadBand = smoothstep(0.40, 0.46, wheelR) * max(treadNorm, outerCrown) * (1.0 - pastTyre);
        treadKeep = 1.0 - gUnitMeta[unitIdx].z * treadBand * 0.96;
    }

    float washKeep = saturate(1.0 - washed * 1.15);
    float wetEdge = saturate(washed * (1.0 - washed) * 4.0);

    // The cab's inside seen through its glass (owner's test, 2026-12-06: dirt on the dash, seat and back wall behind
    // the windshield): the hollow the rain also keeps out of, well in from the shell. Not a bonnet's top (a Scania
    // 143's, under ~1.88 m ahead of the cab), not a low roof, not the cab's back wall facing back.
    float cabHollow = 0.0;
    if (!isTrailer && !isWheel) {
        float axleZ = ub.z + 2.20;
        bool bonnet = nrm.y > 0.80 && h < 1.88 && chassisPos.z < axleZ + 0.30;
        bool roof = nrm.y > 0.80 && h > 2.40;
        // A side wall facing out is the shell's; facing in (its normal turned toward the camera, outside), the
        // inside's: so the hollow can reach right to the walls and up under a high roof (owner's test, 2026-12-06:
        // a Scania 143's upper corners and pillars still muddy inside).
        bool facesOut = nrm.x * sign(chassisPos.x) > 0.35;
        // A bonnet truck's cowl and windshield frame, facing forward over its front axle, are the shell's too.
        bool cowl = nrm.z < -0.50 && chassisPos.z < axleZ + 0.40;
        if (!bonnet && !roof && !facesOut && !cowl && nrm.z < 0.55)
            cabHollow = (1.0 - smoothstep(1.14, 1.26, abs(chassisPos.x)))
                * smoothstep(1.40, 1.50, h) * (1.0 - smoothstep(3.45, 3.60, h))
                * smoothstep(axleZ - 1.40, axleZ - 1.30, chassisPos.z) * (1.0 - smoothstep(axleZ + 2.15, axleZ + 2.25, chassisPos.z));
    }
    float rawAlpha = (dirt.x + dirt.y + dirt.z + gUnitDustCol[unitIdx].w > 0.015)
        ? ((dustAmt * 0.82 + mudAmt * 0.92 + grimeAmt * 0.55 + saltAmt * 0.50) * glassGuard * treadKeep * washKeep * (1.0 - cabHollow))
        : 0.0;
    float alpha = saturate(smoothstep(0.04, 0.94, rawAlpha));

    // Snow foam (fase 3, owner 2026-12-06: "textura realista ... e que fique escorrendo"; the drawn foam looked fake,
    // so his own picture of it, layer 4): where the wash mask holds foam, the picture's sheet, creeping down; under
    // the sheet's lower edge, the picture's curtain of drips hanging from it, measured from that edge (searched up the
    // mask), its drips running on down below their roots.
    float foamAlpha = 0.0;
    float3 foamCol = float3(0.95, 0.97, 0.99);
    float foamGloss = 0.0;
    float foamFresh = 0.0;
    if (foam > 0.025 || foamAbove > 0.05) {
        static const float FOAM_EDGE = 0.10;
        float t = gRainMeta.z;
        float3 fp = surfPos + float3(float(unitIdx) * 1.37, 0.0, float(unitIdx) * 2.11);
        float sideFace = saturate((1.0 - abs(nrm.y)) * 1.5);
        // The sheet: the owner's picture's drips over the whole foamed face (2026-12-06: "igual tá ali embaixo, no
        // chassi, escorrendo daquele jeitinho"), running down about 1 cm a second. Fresh foam (the mask full, just
        // sprayed) is thick and opaque; as it stands it thins (`dirt.rs` WashGrid::age_foam, ~25 s) into the drips.
        float sheetCover = smoothstep(FOAM_EDGE - 0.005, FOAM_EDGE + 0.015, foam);
        float2 sheet = sheetCover > 0.0 ? foamSheet(fp, nrm, meterPerPx, t * 0.010) : float2(0.0, 0.9);
        // Fresh it hides the paint whole and is matte, a soft cream-white with only a broad unevenness (owner's test,
        // 2026-12-06: fresh it was see-through, too bright, the drips' pattern showing in it, "tem que ficar mais
        // opaco").
        float fresh = smoothstep(0.50, 0.92, foam);
        foamFresh = fresh * sheetCover;
        float sheetA = lerp(sheet.r, saturate(0.95 + 0.20 * sheet.r), fresh) * sheetCover;
        float lump = fbm3(fp * float3(5.0, 3.0, 5.0));
        sheet.g = lerp(sheet.g, 0.66 + 0.10 * lump + 0.03 * sheet.r, fresh);
        // The curtain: how far below the sheet's edge this is (5 cm steps up the mask, then halved four times).
        float curtA = 0.0;
        float curtG = 0.9;
        if (foam < FOAM_EDGE + 0.015 && foamAbove > 0.02 && sideFace > 0.2) {
            float lo = 0.0;
            float hi = -1.0;
            [loop] for (int k = 1; k <= 12; k++) {
                float d = 0.05 * k;
                float f = gWashMask.SampleLevel(gLinearClamp, float3(washUvw.x, saturate(washUvw.y + d / 3.6), washW), 0.0).g;
                if (f >= FOAM_EDGE) { hi = d; break; }
                lo = d;
            }
            if (hi > 0.0) {
                [unroll] for (int i = 0; i < 4; i++) {
                    float m = 0.5 * (lo + hi);
                    float f = gWashMask.SampleLevel(gLinearClamp, float3(washUvw.x, saturate(washUvw.y + m / 3.6), washW), 0.0).g;
                    if (f >= FOAM_EDGE) hi = m; else lo = m;
                }
                float edgeD = 0.5 * (lo + hi);
                float u = foamU(fp, nrm);
                float v = edgeD / FOAM_CURTAIN_H;
                if (v < 1.0) {
                    // The roots stay; below them the drips keep running (~7 mm a second): two copies of the curtain
                    // half a period apart, each sliding down and fading out as the other fades in (a flow map's trick).
                    float2 still = foamCurtain(u, v, meterPerPx);
                    float runK = smoothstep(0.10, 0.22, v);
                    float2 c = still;
                    if (runK > 0.0) {
                        float ph0 = frac(t / 12.0);
                        float ph1 = frac(t / 12.0 + 0.5);
                        float w0 = 1.0 - abs(2.0 * ph0 - 1.0);
                        float2 r0 = foamCurtain(u, max(v - ph0 * 0.15, 0.10), meterPerPx);
                        float2 r1 = foamCurtain(u + 0.5, max(v - ph1 * 0.15, 0.10), meterPerPx);
                        float2 run = float2(max(r0.x * saturate(w0 * 1.6), r1.x * saturate((1.0 - w0) * 1.6)),
                                            lerp(r1.y, r0.y, w0));
                        c = lerp(still, run, runK);
                    }
                    curtA = c.x * sideFace * (1.0 - smoothstep(0.85, 1.0, v));
                    curtG = c.y;
                }
            }
        }
        foamAlpha = saturate(max(sheetA, curtA));
        float bright = sheetA >= curtA ? sheet.g : curtG;
        foamCol = float3(0.97, 0.98, 0.99) * saturate(bright * 1.10);
    }

    if (alpha < 0.018 && foamAlpha < 0.018 && !rainAllowed) discard;

    // Dust and mud take the colour of the ground they came from (`dirt.rs` mixes it as they build up: ochre earth,
    // grey-beige gravel, green-brown grass, grey slush); the grain varies it around that, as the old palette did.
    // Matte, a shade under the ground's own (0.84..1.16 shone pale on dark paint: owner's test 2026-12-06, "a poeira
    // tá brilhando").
    // A new ground's colour spreads patch by patch over the old (owner, 2026-12-06: "de início ... algumas
    // beiradinhas, e depois vai aumentando"): first low down, by the wheels and in the spray, then the rest, by
    // how far it has spread (`dirt.rs` UnitDirt::cover).
    float spreadPatch = saturate(0.5 + fbm3(wp * float3(2.3, 2.0, 2.3) + float3(11.7, 3.1, 7.9)));
    float spreadField = saturate(0.40 * sprayZone + 0.20 * (1.0 - smoothstep(0.3, 1.6, h)) + 0.55 * spreadPatch - 0.05
                                 + (isWheel ? 0.35 : 0.0));
    float spreadAt = 1.0 - gUnitBaseDust[unitIdx].w * 1.3;
    float newCol = smoothstep(spreadAt - 0.06, spreadAt + 0.06, spreadField);
    float3 dustBase = lerp(gUnitBaseDust[unitIdx].rgb, gUnitDustCol[unitIdx].rgb, newCol);
    float3 mudBase = lerp(gUnitBaseMud[unitIdx].rgb, gUnitMudCol[unitIdx].rgb, newCol);
    float3 dustCol  = dustBase * lerp(0.72, 0.98, grain);
    // A shade under the ground's own, as the dust (owner's Scania 143, 2026-12-06: "as texturas de sujeira tá muito
    // brilhante"): the ground's colour is read from the picture, already in the sun, and the light below is put on it
    // again; at 0.80..1.21 the mud came out about a third lighter than the road it came from.
    float3 mudDry   = mudBase * lerp(0.64, 0.94, grain);
    // Wet mud darker but still the earth's colour (it was taken down to a third: black splashes, mud gone on rubber).
    // (0.54..0.78 still read black on the red road: owner's test 2026-12-06, "a lama continua preta".)
    // Wet earth is deeper in colour, not greyer (owner's Scania 143 on the red road, 2026-12-06: the wet mud a
    // grey-brown beside the vivid road): its colour pushed a little further from its grey.
    float mudLum = dot(mudBase, float3(0.299, 0.587, 0.114));
    float3 mudWet   = saturate(lerp(float3(mudLum, mudLum, mudLum), mudBase, 1.12)) * lerp(0.58, 0.80, grain);
    float3 mudCol   = lerp(mudDry, mudWet, max(dirt.w, rainAllowed ? gRainMeta.x * 0.85 : 0.0));
    // The mud photo's own light and dark (its mean 0.5: far away, the mip's mean, no change).
    // On a tyre half as much: its blotches over the lumps read as camouflage.
    mudCol *= lerp(0.5 + tMud.a, 1.0, isWheel ? 0.5 : 0.0);
    // Grey with the road's soot, a little warm, darker while wet; the drops' sheen lightens it (owner's references).
    float3 grimeCol = lerp(float3(0.17, 0.17, 0.17), float3(0.30, 0.29, 0.27), grain)
        * lerp(1.0, 0.72, dirt.w) * (0.90 + 0.40 * (tSpr.a - 0.5));
    float3 saltCol  = lerp(float3(0.74, 0.74, 0.72), float3(0.86, 0.86, 0.84), grain);

    // Layers in the order they lie: the road film under the mud, the dust over both, the salt on top. What lies on
    // top shows (owner, 2026-12-06: fresh red-earth dust looked grey, averaged evenly with old grey mud and film).
    float wSum = max(dustAmt + mudAmt + grimeAmt + saltAmt, 1e-4);
    float3 col = grimeCol;
    col = lerp(col, mudCol, saturate(mudAmt / max(mudAmt + 0.45 * grimeAmt, 1e-4)));
    col = lerp(col, dustCol, saturate(dustAmt * 1.6 / max(dustAmt * 1.6 + mudAmt + 0.45 * grimeAmt, 1e-4)));
    col = lerp(col, saltCol, saturate(saltAmt / max(wSum, 1e-4)));
    col *= lerp(1.0, 0.76, fineSpeckles * 0.45);

    // Fase 3 relief: the crust's height and slopes shade it as if lit from above (a ridge's top lighter, its
    // underside and the hollows darker), where it lies thick; the mips flatten it with distance. Dried mud cracks.
    float mudShare = saturate(mudAmt / wSum);
    // Centred on the textures' mean heights, so far away (the mip's mean) it neither darkens nor lightens.
    float reliefH = 0.5 + lerp(tDust.a - 0.369, tMud.b - 0.208, mudShare);
    float reliefUp = (lerp(tRel.g, tRel.a, mudShare) - 0.5) * 2.0;
    float thickness = saturate(alpha * 1.4);
    // A tyre's caked mud stands out more: deeper hollows, brighter tops.
    float reliefK = isWheel ? 0.24 : 0.18;
    col *= lerp(1.0, lerp(isWheel ? 0.84 : 0.86, isWheel ? 1.10 : 1.08, reliefH) * (1.0 + reliefK * reliefUp), thickness);
    col *= 1.0 - 0.32 * tMud.g * mudShare * (1.0 - dirt.w) * thickness;
    // A tyre's caked mud (owner, 2026-12-06: "lama grudada no pneu"): clods standing off the rubber. Their tops catch
    // the light; the gaps between them and each clod's rim sit in shade, so the crust reads thick.
    if (isWheel) {
        // Each clod's top catches the light, its rim and the rubber round it sit in its shade.
        // Lit from above like the paint's relief: the film between the lumps a shade darker (wet, thin over the
        // rubber), each lump's top bright, its underside and lower rim in its own shade.
        float rim = saturate(wheelClods * (1.0 - wheelClods) * 4.0);
        // Gentle (owner's test 2026-12-06: light lumps on a dark film read as camouflage): one mud, its lumps only
        // standing out by their light and shade.
        col *= lerp(0.95, 1.0 + 0.10 * wheelClodTop, wheelClods) * (1.0 - 0.12 * rim * saturate(-wheelClodTop + 0.3));
    }

    // Match the game's real sunlit vs shadowed pixel luminance so dirt & snow-foam shade naturally and never glow!
    float3 bgCol = gSceneColor.Load(int3(inp.pos.xy, 0)).rgb;
    float bgLuma = dot(bgCol, float3(0.299, 0.587, 0.114));

    // Active road-dust cloud veil: strictly restricted to low outer wheel-wake zones (`h < 1.05 m`) while driving on
    // a dirt/gravel road so white/silver fuel tanks, chrome grilles, and painted panels NEVER fade in/out while moving!
    float minCh = min(bgCol.r, min(bgCol.g, bgCol.b));
    float maxCh = max(bgCol.r, max(bgCol.g, bgCol.b));
    float sat = (maxCh - minCh) / max(maxCh, 0.01);
    float dustTone = saturate(1.0 - smoothstep(0.32, 0.55, sat))
        * saturate((bgCol.r - bgCol.b + 0.04) * 12.0);
    float wakeZone = (1.0 - smoothstep(0.65, 1.05, h)) * (isWheel ? 1.0 : smoothstep(0.65, 0.95, abs(chassisPos.x)));
    // Off (owner's test, 2026-12-06): driving on a dirt road it made the dirt at wheel height up to 90 % see-through,
    // olive paint taken for the game's dust cloud: the side skirts went clean at speed and came back when stopping.
    float dustVeil = 0.0 * gSceneMeta.y * wakeZone * smoothstep(0.18, 0.34, minCh) * (1.0 - smoothstep(0.58, 0.74, maxCh)) * dustTone;

    // Fase 3.2: the light on the pixel is its colour over the surface's own (the G-buffer's albedo), shown as it
    // would on a mid-grey (0.30 on screen, 0.071 linear). The pixel's brightness alone took black rubber and dark
    // plastic for shade and dimmed the mud on them to nothing (owner's video 2026-12-06 01:29: tyres clean in mud).
    float lightLuma = bgLuma;
    if (gWeather.z > 0.5) {
        float3 alb = gAlbedo.Load(int3(dPx, 0)).rgb;
        if (gWeather.z > 1.5) alb = pow(saturate(alb), 2.2);
        float albLin = dot(alb, float3(0.2126, 0.7152, 0.0722));
        float sceneLin = pow(saturate(bgLuma), 2.2);
        // The light falling on it, without the sky it mirrors (owner's tests, 2026-12-06: the dirt in the shade
        // "brilha bastante", the fuel tank most): glossy paint and chrome in the shade mirror the bright sky, and
        // that was taken for sunlight. Two ways to tell them apart:
        // 1) A reflection runs in streaks and spots, the shade is even: the darkest of the pixel and four
        //    neighbours of the same material (the same albedo), as light.
        float3 sceneC = pow(saturate(bgCol), 2.2);
        [unroll] for (int k = 0; k < 4; k++) {
            float2 o = float2(k == 0 ? 9.0 : (k == 1 ? -9.0 : 0.0), k == 2 ? 9.0 : (k == 3 ? -9.0 : 0.0));
            int2 nPx = clamp(int2((inp.pos.xy + o) * gDepthInfo.xy), int2(0, 0), maxD);
            float3 nAlb = gAlbedo.Load(int3(nPx, 0)).rgb;
            if (gWeather.z > 1.5) nAlb = pow(saturate(nAlb), 2.2);
            float3 nCol = pow(saturate(gSceneColor.Load(int3(inp.pos.xy + o, 0)).rgb), 2.2);
            float sameMat = 1.0 - smoothstep(0.03, 0.08, max(abs(nAlb.r - alb.r), max(abs(nAlb.g - alb.g), abs(nAlb.b - alb.b))));
            float3 lower = min(sceneC, nCol);
            sceneC = lerp(sceneC, lower, sameMat);
        }
        float ratio = dot(sceneC, float3(0.2126, 0.7152, 0.0722)) / max(albLin, 0.012);
        // 2) The sky's reflection has hardly any colour, the light keeps the paint's: the picture as the paint's
        //    colour times the light plus a grey, solved for both (least squares over r, g, b); where the paint has
        //    colour enough to tell (not a grey tank), the light without the grey.
        float am = (alb.r + alb.g + alb.b) / 3.0;
        float sm = (sceneC.r + sceneC.g + sceneC.b) / 3.0;
        float3 da = alb - am;
        float va = dot(da, da);
        float lsLight = dot(da, sceneC - sm) / max(va, 1e-6);
        float trust = smoothstep(0.002, 0.02, va) * step(0.0, sm - lsLight * am);
        float lightOnly = lerp(ratio, clamp(lsLight, 0.0, ratio), trust);
        float asGrey = pow(saturate(lightOnly * 0.071), 1.0 / 2.2);
        // Nothing written there (sky, glass, light): keep the old guess.
        // Capped at full sun on grey: on black plastic and rubber the ratio runs away (their gloss over a tiny
        // albedo) and lit the dirt up bright (owner, 2026-12-06: the toolbox's dirt shining).
        // Dimmer with less daylight and in rain (owner, 2026-12-06: the dirt's shine "mais nítido quando tá escuro,
        // principalmente ... chovendo e ... com sombra"): wet paint in the shade mirrors the sky, and that mirror was
        // taken for light falling on it.
        float lightCap = 0.40 * lerp(0.55, 1.0, saturate(gSceneMeta.x)) * (1.0 - 0.35 * saturate(gWeather.x));
        if (albLin > 0.004) lightLuma = min(asGrey, lightCap);
    } else if (isWheel) {
        // No albedo this session (the G-buffer not found: owner's test 2026-12-06, tyres black in mud): a tyre is
        // black rubber (albedo ~0.04), so its pixel's light is its brightness over that, not the brightness itself.
        float sceneLin = pow(saturate(bgLuma), 2.2);
        lightLuma = min(pow(saturate(sceneLin / 0.035 * 0.071), 1.0 / 2.2), 0.40);
    }
    float effLuma = lerp(lightLuma, min(lightLuma, 0.08), dustVeil);
    // At night (`gSceneMeta.x` ~ 0.20), surfaces actively illuminated by our flashlight, headlights, or streetlights
    // have elevated `effLuma`; smoothly lift effective illumination so mud, dust, and foam show clearly in the beam
    // while staying naturally dark in unlit midnight shadows!
    float localLit = smoothstep(0.035, 0.26, effLuma);
    // At night only: at dusk or under rain clouds it lifted the dirt where the wet paint mirrored the sky (above).
    float nightK = 1.0 - smoothstep(0.25, 0.60, gSceneMeta.x);
    float effDay = max(gSceneMeta.x, lerp(gSceneMeta.x, 1.05, localLit * nightK));
    float shadowMatch = lerp(0.30, 1.08, smoothstep(0.015, 0.30, effLuma));
    float hemiLight = 0.76 + 0.24 * saturate(nrm.y * 0.5 + 0.5);
    float effWet = saturate(dirt.w + wetEdge * 0.75 + (rainAllowed ? gRainMeta.x * 0.65 : 0.0));
    col *= shadowMatch * hemiLight * lerp(1.0, 0.90, effWet * 0.55) * effDay;
    // Wet mud glints on the tops of its lumps (the light from above, like the relief's).
    // Faint (owner, 2026-12-06: the mud in the rain "muito brilhante", as plastic): earth soaks the water up.
    col += effWet * mudShare * thickness * saturate(reliefUp) * (isWheel ? 0.06 : 0.035) * shadowMatch * effDay;

    // Bright milky snow-foam stays cleanly legible even in shadows while still adapting to dusk/night.
    float foamShadow = lerp(0.44, 1.06, smoothstep(0.015, 0.30, effLuma));
    float foamHemi = 0.82 + 0.18 * saturate(nrm.y * 0.5 + 0.5);
    foamCol *= foamShadow * foamHemi * effDay;
    foamCol += foamGloss * 0.10 * foamShadow * effDay;

    // Porter-Duff composite: creamy snow-foam sits cleanly over dirt, then dissolves away as water rinses it.
    // A thick crust hides what is under it: a tyre's mud covers the rubber whole.
    // Thick dirt hides the paint's gloss: the game's paint under it, its sky reflection most of all, showed through
    // the dust on the shaded side and made it shine (owner's test, 2026-12-06: "o lado que não tem o sol fica
    // brilhando"). Thin dust still lets a little through.
    // (0.86..0.96 let the paint's sky reflection shine through thin mud: owner, 2026-12-06, "muito brilhante".)
    float dA = alpha * lerp(0.92, isWheel ? 0.99 : 0.985, saturate(thickness * 1.2));
    float fA = foamAlpha * lerp(0.91, 0.99, foamFresh);
    float outA = fA + dA * (1.0 - fA);
    float3 outCol = outA > 1e-4
        ? (foamCol * fA + col * dA * (1.0 - fA)) / max(outA, 1e-4)
        : bgCol;

    // Wind-reactive exterior bodywork liquid-glass water droplets:
    // - Uses FULL 32-bit `chassisPos` (never quantized `RGBA16F` `sp`) so trailer & cab droplets are razor-smooth!
    // - Strictly restricted to painted bodywork (`lata` of cab & trailer cargo body — NEVER chassis rails, fuel tanks,
    //   wheel arches, landing gear, toolboxes, or interior seats/dash seen through windows from Modo Personagem!).
    // - Cleanly spaced realistic density + `fwidth` anti-aliasing + long chase-camera render distance!
    if (rainAllowed && nrm.y > -0.25) {
        // Compute strict painted-bodywork mask (`bodyMask`):
        // - Trailers: painted cargo body sits above chassis/deck (~1.38 m+); exclude landing gear, chassis rails, toolboxes, wheel arches.
        // - Tractor: use exact runtime `frontAxleZ = ub.z + 2.20` so it adapts to every Euro & American truck:
        //   * Front bumper/nose (`z < frontAxleZ - 0.45`): painted bumper/mask from `h >= 0.50 m` up.
        //   * Cab doors & side panels (`frontAxleZ - 0.45 .. frontAxleZ + 2.05`): starts above black front wheel arch (`h >= 1.18 m`).
        //   * Behind cab (`z > frontAxleZ + 2.05`): strictly excludes silver fuel tanks, battery boxes, chassis rails & rear wheel arches (`h < 1.38 m`), keeping only tall sleeper walls!
        //   * Cab interior hollow & front glass opening: strictly excluded so Modo Personagem NEVER shows drops inside the cab through windows.
        float bodyMask = 1.0;
        if (isTrailer) {
            bodyMask = smoothstep(1.30, 1.48, h);
        } else {
            float frontAxleZ = ub.z + 2.20;
            float behindCab  = smoothstep(frontAxleZ + 1.85, frontAxleZ + 2.20, chassisPos.z);
            float rearLimit  = 1.0 - smoothstep(frontAxleZ + 3.15, frontAxleZ + 3.55, chassisPos.z);
            float frontWrap  = 1.0 - smoothstep(frontAxleZ - 0.65, frontAxleZ - 0.30, chassisPos.z);
            float lowCutCab  = lerp(smoothstep(1.08, 1.26, h), smoothstep(0.46, 0.64, h), frontWrap);
            float lowCutRear = smoothstep(1.36, 1.52, h) * rearLimit;
            float heightMask = lerp(lowCutCab, lowCutRear, behindCab);
            bool inCabHollow = (abs(chassisPos.x) < 1.14
                && chassisPos.z > frontAxleZ - 0.55
                && chassisPos.z < frontAxleZ + 2.25
                && h > 1.42
                && h < 2.85);
            bool inFrontGlass = (nrm.z < -0.50 && chassisPos.z < frontAxleZ + 0.25 && abs(chassisPos.x) < 1.15 && h > 1.58 && h < 2.75);
            bodyMask = (inCabHollow || inFrontGlass) ? 0.0 : heightMask;
        }
        // Exclude matte-black plastic/rubber/chassis/wheel-arches/grille-slats/window-pillars while keeping dark colored paint (like dark red DAF in shadow!).
        float paintSignal = max(bgLuma, maxCh * 0.55);
        float dayThresh = lerp(0.35, 1.0, gSceneMeta.x);
        float paintLumaMask = smoothstep(0.045 * dayThresh, 0.095 * dayThresh, paintSignal);
        bodyMask *= paintLumaMask;

        if (bodyMask > 0.01) {
            // Extended chase-camera render distance (full clarity up to ~18 m, smooth fade out to 48 m!).
            float nearFade  = smoothstep(48.0, 10.0, camDist);
            float midFade   = smoothstep(20.0, 4.5, camDist);
            float closeFade = smoothstep(8.0, 2.0, camDist);
            float sheenFade = smoothstep(60.0, 10.0, camDist);
            float distBoost = lerp(1.0, 1.48, smoothstep(7.0, 32.0, camDist));
            float intensityFactor = saturate((gRainMeta.w - 0.25) / 1.25);
            float rainWet   = saturate(gRainMeta.x * lerp(0.68, 1.18, intensityFactor));
            float wind      = gRainMeta.y;
            float absWind   = abs(wind);
            float rTime     = gRainMeta.z;
            float actRain   = gRainExtra.y;

            float absNx = abs(nrm.x);
            float absNy = max(nrm.y, 0.0);
            float absNz = abs(nrm.z);

            // Use FULL 32-bit `surfPos` (cab-suspension locked on tractor cab, zero 16-bit blockiness on trailers!).
            float2 flowP = float2(0.0, 0.0);
            float flowSpeed = 0.45;
            float windStretch = saturate(absWind * 0.9);
            if (absNx >= absNy && absNx >= absNz) {
                // Left/right doors, cab side panels & trailer painted walls: gravity down (-y) + headwind back (+z).
                float2 fv = float2(wind * 2.35, -1.0);
                float fLen = max(length(fv), 0.1);
                float2 fDir = fv / fLen;
                float2 fPerp = float2(-fDir.y, fDir.x);
                float2 sv = float2(surfPos.z, surfPos.y);
                flowP = float2(dot(sv, fPerp), dot(sv, fDir));
                flowSpeed = 0.40 + 0.85 * fLen;
            } else if (absNy >= absNx && absNy >= absNz) {
                // Hood, cab roof & trailer top: static beads parked, swept back (+z) by wind at speed!
                flowP = float2(surfPos.x, surfPos.z * (wind < -0.05 ? -1.0 : 1.0));
                flowSpeed = (absWind < 0.10) ? 0.03 : (0.20 + absWind * 1.55);
            } else {
                // Front painted mask / sleeper rear / trailer rear doors: gravity down + outward wind deflection.
                float sidePush = (nrm.z < 0.0) ? ((surfPos.x >= 0.0 ? 1.0 : -1.0) * wind * 0.85) : 0.0;
                float2 fv = float2(sidePush, -1.0);
                float fLen = max(length(fv), 0.1);
                float2 fDir = fv / fLen;
                float2 fPerp = float2(-fDir.y, fDir.x);
                float2 sv = float2(surfPos.x, surfPos.y);
                flowP = float2(dot(sv, fPerp), dot(sv, fDir));
                flowSpeed = 0.34 + 0.55 * fLen;
            }

            // Screen-space pixel density (`meterPerPx`): keeps hero droplets visible all the way out to chase cameras
            // while fading smaller beads cleanly before they can ever shimmer as low-res static!
            float heroAA   = smoothstep(0.058, 0.012, meterPerPx);
            float mediumAA = smoothstep(0.018, 0.0040, meterPerPx);
            float closeAA  = smoothstep(0.0068, 0.0018, meterPerPx);

            // Balanced realistic coverage scaling clearly across Leve / Realista / Forte.
            float dropMask = 0.0;
            float dropShadow = 0.0;
            float trailMask = 0.0;
            float2 dropGrad = float2(0.0, 0.0);

            float densityScale = lerp(0.85, 1.38, intensityFactor);
            float slideOcc1 = saturate(rainWet * lerp(0.55, 0.88, intensityFactor));
            float slideOcc2 = saturate(rainWet * lerp(0.48, 0.80, intensityFactor));
            if (nearFade > 0.01 && heroAA > 0.01) {
                // Hero sliding teardrops: crisp spaced lanes reacting to gravity + wind.
                evalSlidingLayer(flowP, rTime * flowSpeed, slideOcc1,
                                 0.115 / densityScale, 0.28 / densityScale, windStretch, 0.0, distBoost, meterPerPx,
                                 dropMask, dropShadow, trailMask, dropGrad);
                // Secondary offset sliding drops for organic non-grid distribution.
                evalSlidingLayer(flowP + float2(0.053, 0.117), rTime * flowSpeed * 0.76, slideOcc2,
                                 0.095 / densityScale, 0.23 / densityScale, windStretch, 1.73, distBoost, meterPerPx,
                                 dropMask, dropShadow, trailMask, dropGrad);
            }
            if (midFade > 0.01 && mediumAA > 0.01) {
                float sMask = 0.0;
                float sSh = 0.0;
                float2 sGrad = float2(0.0, 0.0);
                // Delicate clinging rain beads (3.6–7.0 mm diameter), scaling cleanly with Leve / Realista / Forte.
                float medOcc = lerp(0.32, 0.66, intensityFactor);
                evalStaticBeads(flowP, 0.044 / densityScale, rTime, rainWet, actRain, 2.41, medOcc, meterPerPx, sMask, sSh, sGrad);
                float mWeight = midFade * mediumAA;
                sMask *= mWeight;
                sSh *= mWeight;
                if (sMask > dropMask) {
                    dropMask = sMask;
                    dropGrad = sGrad * mWeight;
                }
                dropShadow = max(dropShadow, sSh);
            }
            if (closeFade > 0.01 && closeAA > 0.01) {
                float cMask = 0.0;
                float cSh = 0.0;
                float2 cGrad = float2(0.0, 0.0);
                // Fine close-up raindrop variety (2.6–5.0 mm diameter) visible only within ~8 m (zero far noise!).
                float fineOcc = lerp(0.24, 0.52, intensityFactor);
                evalStaticBeads(flowP + float2(0.019, 0.027), 0.032 / densityScale, rTime, rainWet, actRain, 5.17, fineOcc, meterPerPx, cMask, cSh, cGrad);
                float cWeight = closeFade * closeAA;
                cMask *= cWeight;
                cSh *= cWeight;
                if (cMask > dropMask) {
                    dropMask = cMask;
                    dropGrad = cGrad * cWeight;
                }
                dropShadow = max(dropShadow, cSh);
            }

            float foamClear = (1.0 - fA * 0.92) * bodyMask;
            float dropVis = nearFade * heroAA * foamClear;
            dropMask *= dropVis;
            dropShadow *= dropVis;
            trailMask *= dropVis;
            dropGrad *= dropVis;

            // Exact 3D spherical dome surface normal for liquid-glass optics.
            float gLen2 = saturate(dot(dropGrad, dropGrad));
            float gLen = sqrt(gLen2);
            float3 dropN = normalize(float3(dropGrad, sqrt(max(0.02, 1.0 - gLen2))));

            // True convex-lens screen-space refraction of the real truck/trailer paint, decals & sky reflections!
            float2 refrUV = clamp(uv - dropN.xy * (0.0095 * nearFade * heroAA), float2(0.001, 0.001), float2(0.999, 0.999));
            float3 refrCol = gSceneColor.SampleLevel(gLinearClamp, refrUV, 0.0).rgb;

            // Base surface color before water optics (either composite dirt or original paint).
            float3 surfCol = lerp(bgCol, outCol, outA);
            // Subtle wet clearcoat darkening (wet paint looks deeper & richer, wet tracks darken gently — NEVER white!).
            float wetCoat = saturate(gRainMeta.x * gRainMeta.w * 0.72) * sheenFade * foamClear;
            float wetDarken = saturate(wetCoat * (0.10 + 0.07 * absNy) + trailMask * 0.15) * (1.0 - outA * 0.70);
            float3 wetSurf = surfCol * (1.0 - wetDarken);
            // Crisp dark contact shadow cast on the paint right underneath each droplet.
            wetSurf *= (1.0 - dropShadow * 0.48);

            // Real liquid-glass optics (identical to the photorealistic red DAF close-up):
            // 1) Crisp dark total-internal-reflection meniscus rim + upper inverted crescent
            // 2) Bright focused caustic inside lower half inheriting real paint/sky color
            // 3) Razor-sharp pinpoint specular catchlight (attenuated by `heroAA` so far views never sparkle like noise!)
            float envLight = lerp(0.26, 1.0, gSceneMeta.x);
            float3 skyTint = lerp(float3(0.60, 0.70, 0.88), float3(0.96, 0.98, 1.0), gSceneMeta.x);

            float edgeRing = smoothstep(0.44, 0.95, gLen);
            float upperDark = saturate(-dropN.y * 0.72 + 0.20) * 0.50 + edgeRing * 0.68;
            float lowerCaustic = pow(saturate(dropN.y * 0.90 + 0.18), 2.0) * (1.0 - edgeRing * 0.42);
            float specPin = pow(saturate(dot(dropN, normalize(float3(-0.30, -0.58, 0.76)))), 68.0) * heroAA;
            float specRim = pow(saturate(dot(dropN, normalize(float3(0.22, 0.64, 0.73)))), 26.0) * 0.34 * heroAA;

            float3 liquidCol = refrCol * lerp(1.0, 0.22, saturate(upperDark));
            liquidCol += (refrCol * 0.62 + skyTint * 0.28) * lowerCaustic * envLight;
            liquidCol += skyTint * (specPin * 1.65 + specRim) * envLight * lerp(0.60, 1.22, smoothstep(0.02, 0.30, bgLuma));

            // Mud and dust soak the drops up: they bead on the paint, not on the dirt (owner's photo, 2026-12-06: blue
            // glints all over the mud in the rain).
            dropMask *= 1.0 - 0.85 * outA;
            dropShadow *= 1.0 - 0.85 * outA;
            // Combine crisp liquid droplet over shadowed wet paint.
            float3 waterCol = lerp(wetSurf, liquidCol, dropMask);
            float waterAlpha = saturate(max(dropMask * 0.95, max(dropShadow * 0.46, max(trailMask * 0.20, wetCoat * 0.16))));

            float finalA = saturate(max(outA, waterAlpha));
            if (finalA < 0.015) discard;
            float3 finalCol = lerp(outCol, waterCol, waterAlpha / max(finalA, 1e-4));
            finalCol = lerp(finalCol, bgCol, dustVeil * 0.85);
            return float4(finalCol, finalA * (1.0 - dustVeil * 0.90));
        }
    }

    if (outA < 0.015) discard;
    outCol = lerp(outCol, bgCol, dustVeil * 0.85);
    return float4(outCol, outA * (1.0 - dustVeil * 0.90));
}
"#;

/// Compiled once on this PC and kept (shaders.rs): from then on handed over without compiling on the game's
/// render thread (owner 2026-12-01: the game hitched entering the cab).
pub(crate) fn compile_shader(src: &str, entry: PCSTR, target: PCSTR) -> Result<ID3DBlob, String> {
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
    // SAFETY: valid static HLSL source slice and null-terminated entry/target strings.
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

impl PieceTargets {
    /// Empties the tags' own depth buffers (reversed-Z: 0 is the farthest).
    unsafe fn clear_tag_depth(&self, context: &ID3D11DeviceContext) {
        // SAFETY: live views of this device, on the render thread.
        unsafe {
            context.ClearDepthStencilView(&self.geo_dsv, windows::Win32::Graphics::Direct3D11::D3D11_CLEAR_DEPTH.0 as u32, 0.0, 0);
            context.ClearDepthStencilView(&self.mat_dsv, windows::Win32::Graphics::Direct3D11::D3D11_CLEAR_DEPTH.0 as u32, 0.0, 0);
        }
    }

    fn new(device: &ID3D11Device, width: u32, height: u32) -> Result<Self, String> {
        // SAFETY: live D3D11 device with valid non-zero dimensions.
        unsafe {
            let make_rt = |fmt| -> Result<(ID3D11Texture2D, ID3D11RenderTargetView, ID3D11ShaderResourceView), String> {
                let desc = D3D11_TEXTURE2D_DESC {
                    Width: width,
                    Height: height,
                    MipLevels: 1,
                    ArraySize: 1,
                    Format: fmt,
                    SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                    Usage: D3D11_USAGE_DEFAULT,
                    BindFlags: (D3D11_BIND_RENDER_TARGET | D3D11_BIND_SHADER_RESOURCE).0 as u32,
                    ..Default::default()
                };
                let mut tex = None;
                device.CreateTexture2D(&desc, None, Some(&mut tex)).map_err(|e| format!("tex: {e}"))?;
                let tex = tex.ok_or("tex null")?;
                let mut rtv = None;
                device.CreateRenderTargetView(&tex, None, Some(&mut rtv)).map_err(|e| format!("rtv: {e}"))?;
                let rtv = rtv.ok_or("rtv null")?;
                let mut srv = None;
                device.CreateShaderResourceView(&tex, None, Some(&mut srv)).map_err(|e| format!("srv: {e}"))?;
                let srv = srv.ok_or("srv null")?;
                Ok((tex, rtv, srv))
            };
            // Full 32-bit float piece-local coordinates eliminate FP16 7.8 mm quantization stair-stepping on 13-25 m trailers.
            let (pos_tex, pos_rtv, pos_srv) = make_rt(DXGI_FORMAT_R32G32B32A32_FLOAT)?;
            let (depth_tex, depth_rtv, depth_srv) = make_rt(DXGI_FORMAT_R32_FLOAT)?;
            let (mat_tex, mat_rtv, mat_srv) = make_rt(DXGI_FORMAT_R32G32B32A32_FLOAT)?;
            let (mat_depth_tex, mat_depth_rtv, mat_depth_srv) = make_rt(DXGI_FORMAT_R32_FLOAT)?;
            let make_ds = || -> Result<(ID3D11Texture2D, ID3D11DepthStencilView), String> {
                let desc = D3D11_TEXTURE2D_DESC {
                    Width: width,
                    Height: height,
                    MipLevels: 1,
                    ArraySize: 1,
                    Format: windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_D32_FLOAT,
                    SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                    Usage: D3D11_USAGE_DEFAULT,
                    BindFlags: windows::Win32::Graphics::Direct3D11::D3D11_BIND_DEPTH_STENCIL.0 as u32,
                    ..Default::default()
                };
                let mut tex = None;
                device.CreateTexture2D(&desc, None, Some(&mut tex)).map_err(|e| format!("ds tex: {e}"))?;
                let tex = tex.ok_or("ds tex null")?;
                let mut dsv = None;
                device.CreateDepthStencilView(&tex, None, Some(&mut dsv)).map_err(|e| format!("dsv: {e}"))?;
                Ok((tex, dsv.ok_or("dsv null")?))
            };
            let (geo_ds_tex, geo_dsv) = make_ds()?;
            let (mat_ds_tex, mat_dsv) = make_ds()?;
            Ok(Self {
                width,
                height,
                _pos_tex: pos_tex,
                pos_rtv,
                pos_srv,
                _depth_tex: depth_tex,
                depth_rtv,
                depth_srv,
                _mat_tex: mat_tex,
                mat_rtv,
                mat_srv,
                _mat_depth_tex: mat_depth_tex,
                mat_depth_rtv,
                mat_depth_srv,
                _geo_ds_tex: geo_ds_tex,
                geo_dsv,
                _mat_ds_tex: mat_ds_tex,
                mat_dsv,
            })
        }
    }
}

impl Renderer {
    fn new(device: &ID3D11Device) -> Result<Self, String> {
        let tag_ps_blob = compile_shader(TAG_SHADER_SRC, s!("TagPS"), s!("ps_4_0"))?;
        let comp_vs_blob = compile_shader(COMPOSITE_SHADER_SRC, s!("CompVS"), s!("vs_4_0"))?;
        let comp_ps_blob = compile_shader(COMPOSITE_SHADER_SRC, s!("CompPS"), s!("ps_4_0"))?;
        let ground_ps_blob = compile_shader(COMPOSITE_SHADER_SRC, s!("GroundPS"), s!("ps_4_0"))?;
        // SAFETY: valid compiled bytecode blobs and live D3D11 device.
        unsafe {
            let mut tag_ps = None;
            device
                .CreatePixelShader(
                    std::slice::from_raw_parts(tag_ps_blob.GetBufferPointer() as *const u8, tag_ps_blob.GetBufferSize()),
                    None,
                    Some(&mut tag_ps),
                )
                .map_err(|e| format!("TagPS: {e}"))?;
            let tag_ps = tag_ps.ok_or("TagPS null")?;

            let mut comp_vs = None;
            device
                .CreateVertexShader(
                    std::slice::from_raw_parts(comp_vs_blob.GetBufferPointer() as *const u8, comp_vs_blob.GetBufferSize()),
                    None,
                    Some(&mut comp_vs),
                )
                .map_err(|e| format!("CompVS: {e}"))?;
            let comp_vs = comp_vs.ok_or("CompVS null")?;

            let mut comp_ps = None;
            device
                .CreatePixelShader(
                    std::slice::from_raw_parts(comp_ps_blob.GetBufferPointer() as *const u8, comp_ps_blob.GetBufferSize()),
                    None,
                    Some(&mut comp_ps),
                )
                .map_err(|e| format!("CompPS: {e}"))?;
            let comp_ps = comp_ps.ok_or("CompPS null")?;

            let mut ground_ps = None;
            device
                .CreatePixelShader(
                    std::slice::from_raw_parts(ground_ps_blob.GetBufferPointer() as *const u8, ground_ps_blob.GetBufferSize()),
                    None,
                    Some(&mut ground_ps),
                )
                .map_err(|e| format!("GroundPS: {e}"))?;
            let ground_ps = ground_ps.ok_or("GroundPS null")?;
            let ground_desc = D3D11_TEXTURE2D_DESC {
                Width: GROUND_SAMPLES as u32,
                Height: 1,
                MipLevels: 1,
                ArraySize: 1,
                Format: DXGI_FORMAT_R32G32B32A32_FLOAT,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                Usage: D3D11_USAGE_DEFAULT,
                BindFlags: D3D11_BIND_RENDER_TARGET.0 as u32,
                ..Default::default()
            };
            let mut ground_tex = None;
            device.CreateTexture2D(&ground_desc, None, Some(&mut ground_tex)).map_err(|e| format!("GroundTex: {e}"))?;
            let ground_tex = ground_tex.ok_or("GroundTex null")?;
            let mut ground_rtv = None;
            device.CreateRenderTargetView(&ground_tex, None, Some(&mut ground_rtv)).map_err(|e| format!("GroundRTV: {e}"))?;
            let ground_rtv = ground_rtv.ok_or("GroundRTV null")?;
            let staging_desc = D3D11_TEXTURE2D_DESC {
                Usage: D3D11_USAGE_STAGING,
                BindFlags: 0,
                CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
                ..ground_desc
            };
            let mut ground_staging = Vec::with_capacity(3);
            for _ in 0..3 {
                let mut tex = None;
                device.CreateTexture2D(&staging_desc, None, Some(&mut tex)).map_err(|e| format!("GroundStaging: {e}"))?;
                ground_staging.push(tex.ok_or("GroundStaging null")?);
            }

            let make_cb = |size: usize| -> Result<ID3D11Buffer, String> {
                let desc = D3D11_BUFFER_DESC {
                    ByteWidth: ((size + 15) & !15) as u32,
                    Usage: D3D11_USAGE_DYNAMIC,
                    BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32,
                    CPUAccessFlags: windows::Win32::Graphics::Direct3D11::D3D11_CPU_ACCESS_WRITE.0 as u32,
                    ..Default::default()
                };
                let mut cb = None;
                device.CreateBuffer(&desc, None, Some(&mut cb)).map_err(|e| format!("CB: {e}"))?;
                cb.ok_or_else(|| "CB null".into())
            };
            let tag_cb = make_cb(std::mem::size_of::<TagConstants>())?;
            let comp_cb = make_cb(std::mem::size_of::<CompositeConstants>())?;

            let ds_eq = D3D11_DEPTH_STENCIL_DESC {
                DepthEnable: true.into(),
                DepthWriteMask: D3D11_DEPTH_WRITE_MASK_ZERO,
                DepthFunc: D3D11_COMPARISON_EQUAL,
                ..Default::default()
            };
            let mut depth_eq_ro = None;
            device.CreateDepthStencilState(&ds_eq, Some(&mut depth_eq_ro)).map_err(|e| format!("DSEq: {e}"))?;
            let depth_eq_ro = depth_eq_ro.ok_or("DSEq null")?;
            let make_ds = |func| -> Result<ID3D11DepthStencilState, String> {
                let desc = D3D11_DEPTH_STENCIL_DESC {
                    DepthEnable: true.into(),
                    DepthWriteMask: D3D11_DEPTH_WRITE_MASK_ZERO,
                    DepthFunc: func,
                    ..Default::default()
                };
                let mut out = None;
                device.CreateDepthStencilState(&desc, Some(&mut out)).map_err(|e| format!("DSTol: {e}"))?;
                out.ok_or_else(|| "DSTol null".into())
            };
            let depth_le_ro = make_ds(D3D11_COMPARISON_LESS_EQUAL)?;
            let ds_rw = D3D11_DEPTH_STENCIL_DESC {
                DepthEnable: true.into(),
                DepthWriteMask: windows::Win32::Graphics::Direct3D11::D3D11_DEPTH_WRITE_MASK_ALL,
                DepthFunc: D3D11_COMPARISON_GREATER_EQUAL,
                ..Default::default()
            };
            let mut depth_ge_rw = None;
            device.CreateDepthStencilState(&ds_rw, Some(&mut depth_ge_rw)).map_err(|e| format!("DSRw: {e}"))?;
            let depth_ge_rw = depth_ge_rw.ok_or("DSRw null")?;

            let ds_off = D3D11_DEPTH_STENCIL_DESC {
                DepthEnable: false.into(),
                DepthWriteMask: D3D11_DEPTH_WRITE_MASK_ZERO,
                ..Default::default()
            };
            let mut depth_off = None;
            device.CreateDepthStencilState(&ds_off, Some(&mut depth_off)).map_err(|e| format!("DSOff: {e}"))?;
            let depth_off = depth_off.ok_or("DSOff null")?;

            let mut op_desc = D3D11_BLEND_DESC::default();
            for rt in op_desc.RenderTarget.iter_mut().take(2) {
                *rt = D3D11_RENDER_TARGET_BLEND_DESC {
                    BlendEnable: false.into(),
                    RenderTargetWriteMask: D3D11_COLOR_WRITE_ENABLE_ALL.0 as u8,
                    ..Default::default()
                };
            }
            let mut blend_opaque = None;
            device.CreateBlendState(&op_desc, Some(&mut blend_opaque)).map_err(|e| format!("BlendOp: {e}"))?;
            let blend_opaque = blend_opaque.ok_or("BlendOp null")?;

            let mut al_desc = D3D11_BLEND_DESC::default();
            al_desc.RenderTarget[0] = D3D11_RENDER_TARGET_BLEND_DESC {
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
            device.CreateBlendState(&al_desc, Some(&mut blend_alpha)).map_err(|e| format!("BlendAl: {e}"))?;
            let blend_alpha = blend_alpha.ok_or("BlendAl null")?;

            let raster_desc = D3D11_RASTERIZER_DESC {
                FillMode: D3D11_FILL_SOLID,
                CullMode: D3D11_CULL_NONE,
                DepthClipEnable: false.into(),
                ..Default::default()
            };
            let mut raster = None;
            device.CreateRasterizerState(&raster_desc, Some(&mut raster)).map_err(|e| format!("Raster: {e}"))?;
            let raster = raster.ok_or("Raster null")?;

            let wash_desc = D3D11_TEXTURE3D_DESC {
                Width: crate::dirt::WASH_NX as u32,
                Height: crate::dirt::WASH_NY as u32,
                Depth: (crate::dirt::WASH_NZ * MAX_UNITS) as u32,
                MipLevels: 1,
                Format: DXGI_FORMAT_R8G8_UNORM,
                Usage: D3D11_USAGE_DEFAULT,
                BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
                ..Default::default()
            };
            let mut wash_tex = None;
            device.CreateTexture3D(&wash_desc, None, Some(&mut wash_tex)).map_err(|e| format!("Wash3D: {e}"))?;
            let wash_tex = wash_tex.ok_or("Wash3D null")?;
            let mut wash_srv = None;
            device.CreateShaderResourceView(&wash_tex, None, Some(&mut wash_srv)).map_err(|e| format!("WashSRV: {e}"))?;
            let wash_srv = wash_srv.ok_or("WashSRV null")?;

            let samp_desc = D3D11_SAMPLER_DESC {
                Filter: D3D11_FILTER_MIN_MAG_MIP_LINEAR,
                AddressU: D3D11_TEXTURE_ADDRESS_CLAMP,
                AddressV: D3D11_TEXTURE_ADDRESS_CLAMP,
                AddressW: D3D11_TEXTURE_ADDRESS_CLAMP,
                MaxLOD: f32::MAX,
                ..Default::default()
            };
            let mut wash_sampler = None;
            device.CreateSamplerState(&samp_desc, Some(&mut wash_sampler)).map_err(|e| format!("WashSamp: {e}"))?;
            let wash_sampler = wash_sampler.ok_or("WashSamp null")?;

            // Fase 3: the dirt textures, drawn here (half a second, once) and handed to the GPU with every mip.
            let started = std::time::Instant::now();
            let layers = crate::dirt_tex::ready();
            let mip_levels = layers[0].len();
            let init: Vec<windows::Win32::Graphics::Direct3D11::D3D11_SUBRESOURCE_DATA> = layers
                .iter()
                .flat_map(|mips| {
                    mips.iter().map(|(size, px)| windows::Win32::Graphics::Direct3D11::D3D11_SUBRESOURCE_DATA {
                        pSysMem: px.as_ptr() as *const c_void,
                        SysMemPitch: (*size * 4) as u32,
                        SysMemSlicePitch: 0,
                    })
                })
                .collect();
            let tex_desc = D3D11_TEXTURE2D_DESC {
                Width: crate::dirt_tex::SIZE as u32,
                Height: crate::dirt_tex::SIZE as u32,
                MipLevels: mip_levels as u32,
                ArraySize: crate::dirt_tex::LAYERS as u32,
                Format: windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_R8G8B8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                Usage: windows::Win32::Graphics::Direct3D11::D3D11_USAGE_IMMUTABLE,
                BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
                ..Default::default()
            };
            let mut dirt_tex = None;
            device
                .CreateTexture2D(&tex_desc, Some(init.as_ptr()), Some(&mut dirt_tex))
                .map_err(|e| format!("DirtTex: {e}"))?;
            let dirt_tex = dirt_tex.ok_or("DirtTex null")?;
            let mut dirt_tex_srv = None;
            device
                .CreateShaderResourceView(&dirt_tex, None, Some(&mut dirt_tex_srv))
                .map_err(|e| format!("DirtTexSRV: {e}"))?;
            let dirt_tex_srv = dirt_tex_srv.ok_or("DirtTexSRV null")?;
            drop(init);
            log::write(&format!("dirt: texturas proprias na GPU (espera {} ms)", started.elapsed().as_millis()));

            let wrap_desc = D3D11_SAMPLER_DESC {
                Filter: D3D11_FILTER_MIN_MAG_MIP_LINEAR,
                AddressU: windows::Win32::Graphics::Direct3D11::D3D11_TEXTURE_ADDRESS_WRAP,
                AddressV: windows::Win32::Graphics::Direct3D11::D3D11_TEXTURE_ADDRESS_WRAP,
                AddressW: windows::Win32::Graphics::Direct3D11::D3D11_TEXTURE_ADDRESS_WRAP,
                MaxLOD: f32::MAX,
                ..Default::default()
            };
            let mut wrap_sampler = None;
            device.CreateSamplerState(&wrap_desc, Some(&mut wrap_sampler)).map_err(|e| format!("WrapSamp: {e}"))?;
            let wrap_sampler = wrap_sampler.ok_or("WrapSamp null")?;

            log!("dirt_render: per-piece D3D11 pipeline ready");

            Ok(Self {
                device: device.clone(),
                tag_ps,
                tag_cb,
                depth_eq_ro,
                depth_ge_rw,
                depth_le_ro,
                blend_opaque,
                targets: None,
                comp_vs,
                comp_ps,
                comp_cb,
                blend_alpha,
                raster,
                depth_off,
                scene_copy: None,
                wash_tex,
                wash_srv,
                wash_sampler,
                dirt_tex_srv,
                wrap_sampler,
                wash_versions: [0; MAX_UNITS],
                ground_ps,
                ground_tex,
                ground_rtv,
                ground_staging,
                ground_frame: 0,
            })
        }
    }

    fn ensure_scene_copy(&mut self, desc: &D3D11_TEXTURE2D_DESC) -> Option<ID3D11ShaderResourceView> {
        let matches = self.scene_copy.as_ref().is_some_and(|c| {
            c.width == desc.Width && c.height == desc.Height && c.format == desc.Format.0
        });
        if !matches {
            // SAFETY: live device creating a same-size copy of the backbuffer for read-only shadow luminance sampling.
            unsafe {
                let copy_desc = D3D11_TEXTURE2D_DESC {
                    Width: desc.Width,
                    Height: desc.Height,
                    MipLevels: 1,
                    ArraySize: 1,
                    Format: desc.Format,
                    SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                    Usage: D3D11_USAGE_DEFAULT,
                    BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
                    ..Default::default()
                };
                let mut tex = None;
                if self.device.CreateTexture2D(&copy_desc, None, Some(&mut tex)).is_err() {
                    self.scene_copy = None;
                    return None;
                }
                let tex = tex?;
                let mut srv = None;
                if self.device.CreateShaderResourceView(&tex, None, Some(&mut srv)).is_err() {
                    self.scene_copy = None;
                    return None;
                }
                let srv = srv?;
                self.scene_copy = Some(SceneColorCopy {
                    width: desc.Width,
                    height: desc.Height,
                    format: desc.Format.0,
                    tex,
                    srv,
                });
            }
        }
        self.scene_copy.as_ref().map(|c| c.srv.clone())
    }

    fn ensure_targets(&mut self, width: u32, height: u32) -> bool {
        if width == 0 || height == 0 {
            return false;
        }
        let matches = self.targets.as_ref().is_some_and(|t| t.width == width && t.height == height);
        if !matches {
            match PieceTargets::new(&self.device, width, height) {
                Ok(t) => self.targets = Some(t),
                Err(e) => {
                    log!("dirt_render: failed to create piece targets {width}x{height}: {e}");
                    self.targets = None;
                    return false;
                }
            }
        }
        self.targets.is_some()
    }
}

/// Called when the game binds the main 3D G-buffer pass (`OMSetRenderTargets`).
/// Ensures our per-piece targets match the G-buffer dimensions and clears them once per frame.
///
/// # Safety
/// Must be called on the game's immediate render thread with a live `ID3D11DeviceContext`.
pub unsafe fn begin_gbuffer_pass(context: &ID3D11DeviceContext, width: u32, height: u32) {
    if !crate::dirt::has_visible_surface_fx() || !crate::brake_smoke::scene_capture::needs_vs_cb() {
        PASS_READY.store(false, Ordering::Release);
        return;
    }
    // SAFETY: live immediate context on render thread.
    unsafe {
        let Ok(device) = context.GetDevice() else { return };
        let mut guard = RENDERER.lock().unwrap_or_else(|e| e.into_inner());
        if matches!(&*guard, Some(Ok(r)) if r.device != device) {
            *guard = None;
        }
        if guard.is_none() {
            *guard = Some(Renderer::new(&device).map_err(|e| {
                log!("dirt_render: failed to initialize per-piece pipeline: {e}");
            }));
        }
        let Some(Ok(r)) = guard.as_mut() else {
            PASS_READY.store(false, Ordering::Release);
            return;
        };
        if !r.ensure_targets(width, height) {
            PASS_READY.store(false, Ordering::Release);
            return;
        }
        if !CLEARED_THIS_FRAME.swap(true, Ordering::AcqRel)
            && let Some(t) = r.targets.as_ref()
        {
            context.ClearRenderTargetView(&t.pos_rtv, &[0.0, 0.0, 0.0, 0.0]);
            context.ClearRenderTargetView(&t.depth_rtv, &[0.0, 0.0, 0.0, 0.0]);
            context.ClearRenderTargetView(&t.mat_rtv, &[0.0, 0.0, 0.0, 0.0]);
            context.ClearRenderTargetView(&t.mat_depth_rtv, &[0.0, 0.0, 0.0, 0.0]);
            t.clear_tag_depth(context);
        }
        MATERIAL_TAGS_ON.store(crate::dirt::has_visible_surface_fx() || crate::dirt::show_pieces(), Ordering::Relaxed);
        PASS_READY.store(true, Ordering::Release);
    }
}

/// Resets per-frame tagging state after `Present`.
pub fn end_frame() {
    TAGGED_THIS_FRAME.store(0, Ordering::Release);
    set_current_piece(None);
    PASS_READY.store(false, Ordering::Release);
    CLEARED_THIS_FRAME.store(false, Ordering::Release);
}

/// The game's rasterizer states copied with the tag's nudge toward the camera, by (state, direction).
struct BiasedRaster(std::collections::HashMap<(usize, i8), ID3D11RasterizerState>);
// SAFETY: used only on the game's render thread, under the mutex.
unsafe impl Send for BiasedRaster {}
static BIASED_RASTER: std::sync::LazyLock<Mutex<BiasedRaster>> =
    std::sync::LazyLock::new(|| Mutex::new(BiasedRaster(std::collections::HashMap::new())));

/// The game's rasterizer state `game` (its default when none) with its depth bias moved a hair toward the camera
/// (`dir` +1: greater depth is nearer, reversed Z; -1: smaller is): ~1e-4 of the depth and a pixel's slope, far under
/// what separates a mudguard from its tyre, enough for the depth the piece left to differ in its last bits.
fn biased_raster(device: &ID3D11Device, game: Option<&ID3D11RasterizerState>, dir: i8) -> Option<ID3D11RasterizerState> {
    let key = (game.map_or(0, |g| g.as_raw() as usize), dir);
    let mut cache = BIASED_RASTER.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(rs) = cache.0.get(&key) {
        return Some(rs.clone());
    }
    if cache.0.len() >= 256 {
        cache.0.clear();
    }
    let mut desc = D3D11_RASTERIZER_DESC {
        FillMode: D3D11_FILL_SOLID,
        CullMode: windows::Win32::Graphics::Direct3D11::D3D11_CULL_BACK,
        DepthClipEnable: true.into(),
        ..Default::default()
    };
    if let Some(g) = game {
        // SAFETY: a live rasterizer state the game bound.
        unsafe { g.GetDesc(&mut desc) };
    }
    let sign = i32::from(dir);
    desc.DepthBias = desc.DepthBias.saturating_add(1000 * sign);
    desc.SlopeScaledDepthBias += f32::from(dir);
    let mut out = None;
    // SAFETY: the game's live device.
    unsafe { device.CreateRasterizerState(&desc, Some(&mut out)) }.ok()?;
    let rs = out?;
    cache.0.insert(key, rs.clone());
    Some(rs)
}

/// The draw about to be tagged draws more than one instance (set by the `DrawIndexedInstanced` hook).
static INSTANCED_DRAW: AtomicBool = AtomicBool::new(false);

/// See [`INSTANCED_DRAW`].
pub fn set_instanced_draw(instanced: bool) {
    INSTANCED_DRAW.store(instanced, Ordering::Release);
}

/// Re-invokes the current vehicle piece's `DrawIndexed` / `DrawIndexedInstanced` into our per-piece
/// `piece_pos_tex` + `piece_depth_tex` using the game's own Vertex Shader, buffers, and Depth Buffer.
///
/// # Safety
/// Must be called immediately after the original vehicle draw on the game's immediate context.
pub unsafe fn tag_current_draw(context_raw: *mut c_void, draw_fn: impl FnOnce()) {
    // SAFETY: as this function's contract says.
    let kind = unsafe { tag_current_draw_inner(context_raw, draw_fn) };
    if crate::dirt_trace::enabled() {
        if let Some(kind) = kind {
            crate::dirt_trace::on_tag(kind);
        }
        if !matches!(kind, Some(k) if is_tagged(k)) {
            crate::dirt_trace::tag_skipped();
        }
    }
}

fn is_tagged(kind: crate::dirt_trace::TagKind) -> bool {
    use crate::dirt_trace::TagKind as K;
    matches!(kind, K::Geometry | K::MatWheelNear | K::MatWheelFar | K::MatBodyNear | K::MatBodyFar)
}

/// [`tag_current_draw`]'s work: how its tag came out (`None`: not a draw of ours to look at).
///
/// # Safety
/// As [`tag_current_draw`].
unsafe fn tag_current_draw_inner(context_raw: *mut c_void, draw_fn: impl FnOnce()) -> Option<crate::dirt_trace::TagKind> {
    use crate::dirt_trace::TagKind as K;
    // An instanced draw places each of its objects by its own instance data, not by the matrix the matcher read: one
    // piece's transform would tag them all as that piece (probes, 2026-12-05: a 200-object draw tagged as the first
    // trailer's body every frame, 4-tyre draws as one wheel; the tyres' rubber yellow, the tractor's red). Its
    // material tags it instead, and the composite places each pixel.
    let matched = if INSTANCED_DRAW.swap(false, Ordering::AcqRel) {
        crate::dirt_trace::note_instances(1);
        None
    } else if HAS_ACTIVE_PIECE.load(Ordering::Relaxed) {
        *CURRENT_PIECE.lock().unwrap_or_else(|e| e.into_inner())
    } else {
        None
    };
    // SAFETY: live immediate context on the render thread inside DrawIndexed*.
    unsafe {
        let Some(context) = ID3D11DeviceContext::from_raw_borrowed(&context_raw) else { return None };
        if context.GetType() != windows::Win32::Graphics::Direct3D11::D3D11_DEVICE_CONTEXT_IMMEDIATE {
            return None;
        }
        // Every state read and write below goes straight to `d3d11.dll` (`d3d::real_ctx`), never half through a proxy's
        // wrapped vtable (SnowyMoon): see that module for the crash the mix caused.
        use crate::d3d::real_ctx;
        if !real_ctx::ready() {
            return None;
        }
        // Not matched by geometry: tagged still when drawn with a truck body material, in view space (the composite
        // finds the unit). Identity "piece" transform: the tag keeps the view position.
        let mut material_wheel = false;
        let (piece, by_material) = match matched {
            Some(piece) => (piece, false),
            None => {
                if !crate::dirt_probe::has_learned_materials() {
                    return Some(K::MatRefused);
                }
                let ps: Option<ID3D11PixelShader> = real_ctx::ps_get_shader(context_raw);
                let raw = ps.as_ref().map_or(0, |p| p.as_raw() as usize);
                let Some(wheel) = crate::dirt_probe::vehicle_material(raw) else { return Some(K::MatRefused) };
                let Some(inv_proj) = *LAST_INV_PROJ.lock().unwrap_or_else(|e| e.into_inner()) else { return Some(K::NoProjection) };
                material_wheel = wheel;
                let identity = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]];
                (ActivePiece { unit_idx: 0, is_wheel: false, inv_piece_mv: identity, inv_proj }, true)
            }
        };
        let guard = RENDERER.lock().unwrap_or_else(|e| e.into_inner());
        let Some(Ok(r)) = guard.as_ref() else { return Some(K::NoTargets) };
        let Some(targets) = r.targets.as_ref() else { return Some(K::NoTargets) };

        // Read the game's active viewport to match SV_Position -> NDC mapping identically.
        let mut vp_count = 1u32;
        let mut vp = D3D11_VIEWPORT::default();
        real_ctx::rs_get_viewports(context_raw, &mut vp_count, &mut vp);
        if vp_count == 0 || vp.Width < 1.0 || vp.Height < 1.0 {
            return Some(K::BadViewport);
        }

        // Save the minimal game pipeline state we touch.
        let mut prev_rtvs: [Option<ID3D11RenderTargetView>; 8] = Default::default();
        let mut prev_dsv: Option<ID3D11DepthStencilView> = None;
        real_ctx::om_get_render_targets(context_raw, &mut prev_rtvs, &mut prev_dsv);
        if prev_dsv.is_none() {
            return Some(K::NoDepthBuffer);
        }
        let (prev_ds, prev_stencil_ref) = real_ctx::om_get_depth_stencil_state(context_raw);
        // Only skip draws that disable depth testing (UI/HUD/sky).
        // Because our tag pass uses `DepthFunc = EQUAL` (`depth_eq_ro`), true translucent draws that never wrote
        // depth (glass, dust particles, smoke) automatically fail hardware `EQUAL` (0 pixels tagged!).
        let mut game_ds: Option<D3D11_DEPTH_STENCIL_DESC> = None;
        if let Some(ds) = prev_ds.as_ref() {
            let mut ds_desc = D3D11_DEPTH_STENCIL_DESC::default();
            ds.GetDesc(&mut ds_desc);
            if !ds_desc.DepthEnable.as_bool() {
                return Some(K::DepthTestOff);
            }
            game_ds = Some(ds_desc);
        }

        let (prev_bs, prev_bf, prev_mask): (Option<ID3D11BlendState>, [f32; 4], u32) =
            real_ctx::om_get_blend_state(context_raw);

        let prev_ps: Option<ID3D11PixelShader> = real_ctx::ps_get_shader(context_raw);
        if !by_material {
            // Only geometry-matched draws teach the probe which materials are the truck's.
            crate::dirt_probe::on_vehicle_draw(context, prev_ps.as_ref(), usize::from(piece.unit_idx), piece.is_wheel, &prev_rtvs);
        }
        let prev_cb0: Option<ID3D11Buffer> = real_ctx::ps_get_constant_buffer0(context_raw);

        // Upload piece-local inverse transform (meta.x = 1..5 for body, 11..15 for wheel/tire).
        let tag_data = TagConstants {
            inv_piece_mv: piece.inv_piece_mv,
            inv_proj: piece.inv_proj,
            viewport: [1.0 / vp.Width, 1.0 / vp.Height, vp.MinDepth, vp.MaxDepth],
            meta: [
                if by_material {
                    (if MATERIAL_NEAR.load(Ordering::Acquire) { MATERIAL_TAG } else { MATERIAL_TAG_FAR })
                        + if material_wheel { MATERIAL_TAG_WHEEL } else { 0.0 }
                } else { (piece.unit_idx as f32) + if piece.is_wheel { 11.0 } else { 1.0 } },
                0.0,
                0.0,
                0.0,
            ],
        };
        let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
        if crate::d3d::call_real_map(
            context_raw,
            r.tag_cb.as_raw(),
            0,
            D3D11_MAP_WRITE_DISCARD,
            0,
            &mut mapped,
        )
        .is_err()
        {
            return Some(K::MapFailed);
        }
        std::ptr::copy_nonoverlapping(&tag_data, mapped.pData as *mut TagConstants, 1);
        crate::d3d::call_real_unmap(context_raw, r.tag_cb.as_raw(), 0);

        IN_DRAW.store(true, Ordering::Release);
        let (pos_rtv, depth_rtv, own_dsv) = if by_material {
            (&targets.mat_rtv, &targets.mat_depth_rtv, &targets.mat_dsv)
        } else {
            (&targets.pos_rtv, &targets.depth_rtv, &targets.geo_dsv)
        };
        // EQUAL to the depth the piece just left (owner's video and the probes, 2026-12-05: a matched tyre's tag drew
        // 0 pixels in 5-10% of draws and covered ~88% on average; the tractor's rear tyre showed a red ring, the box
        // guess, where its tag missed). An opaque piece (no blending) is tagged on its own surface or a hair in front
        // of it instead; a blended one (glass) keeps EQUAL, so it never tags what lies behind it.
        let opaque = prev_bs.as_ref().is_none_or(|bs| {
            let mut d = D3D11_BLEND_DESC::default();
            bs.GetDesc(&mut d);
            !d.RenderTarget[0].BlendEnable.as_bool()
        });
        let dir = match game_ds.map(|d| d.DepthFunc) {
            Some(f) if opaque && (f == D3D11_COMPARISON_GREATER || f == D3D11_COMPARISON_GREATER_EQUAL) => 1i8,
            Some(f) if opaque && (f == D3D11_COMPARISON_LESS || f == D3D11_COMPARISON_LESS_EQUAL) => -1i8,
            _ => 0i8,
        };
        // An opaque piece in a reversed-Z pass (all the game's vehicle draws) is tagged against the tags' own depth
        // buffer, nearest wins, with no tolerance: the composite then keeps it where it is what the game shows. The
        // tolerant test against the game's depth (a bias toward the camera) let a piece drawn later just behind take
        // over (Ver peças, owner's videos 2026-12-05: jagged yellow patches on the rodotrem's tyres, blue blots on
        // the body over them, changing as the camera turned) and EQUAL left holes; neither happens with its own.
        let own_depth = dir == 1;
        let tag_dsv = if own_depth { Some(own_dsv.clone()) } else { prev_dsv.clone() };
        let tag_rtv_ptrs = [pos_rtv.as_raw(), depth_rtv.as_raw()];
        let tag_dsv_ptr = tag_dsv.as_ref().map_or(std::ptr::null_mut(), |d| d.as_raw());
        // Call `d3d11.dll`'s real `OMSetRenderTargets` directly so proxy wrappers (SnowyMoon) never see this temporary
        // mid-G-buffer target switch and never lose track of the main G-buffer / skybox pass.
        crate::d3d::call_real_om_set_render_targets(context_raw, 2, tag_rtv_ptrs.as_ptr(), tag_dsv_ptr);
        let prev_rs: Option<ID3D11RasterizerState> = real_ctx::rs_get_state(context_raw);
        let tag_rs = if dir == -1 { biased_raster(&r.device, prev_rs.as_ref(), dir) } else { None };
        if crate::dirt_trace::enabled() && !by_material {
            let mut rs_desc = D3D11_RASTERIZER_DESC::default();
            if let Some(rs) = prev_rs.as_ref() {
                rs.GetDesc(&mut rs_desc);
            }
            crate::dirt_trace::tag_signature(format!(
                "teste {} escrita {} estencil {} mistura {} vies {}/{:.1} | marca {}",
                game_ds.map_or(0, |d| d.DepthFunc.0),
                game_ds.map_or(-1, |d| d.DepthWriteMask.0),
                game_ds.is_some_and(|d| d.StencilEnable.as_bool()),
                !opaque,
                rs_desc.DepthBias,
                rs_desc.SlopeScaledDepthBias,
                match (dir, tag_rs.is_some()) {
                    (0, _) => "igual",
                    (1, _) => "propria",
                    (_, true) => "tolerante",
                    (_, false) => "tolerante-sem-vies",
                }
            ));
        }
        let tag_ds = match dir {
            1 => &r.depth_ge_rw,
            -1 => &r.depth_le_ro,
            _ => &r.depth_eq_ro,
        };
        real_ctx::om_set_depth_stencil_state(context_raw, Some(tag_ds), prev_stencil_ref);
        if let Some(rs) = tag_rs.as_ref() {
            real_ctx::rs_set_state(context_raw, Some(rs));
        }
        real_ctx::om_set_blend_state(context_raw, Some(&r.blend_opaque), None, 0xFFFF_FFFF);
        real_ctx::ps_set_shader(context_raw, Some(&r.tag_ps));
        real_ctx::ps_set_constant_buffer0(context_raw, Some(&r.tag_cb));

        let trace = crate::dirt_trace::enabled() && !by_material;
        if trace {
            crate::dirt_trace::tag_query(context, true);
        }
        if trace {
            crate::dirt_trace::on_geometry_tag(piece.unit_idx, piece.is_wheel);
        }
        draw_fn();
        if trace {
            crate::dirt_trace::tag_query(context, false);
        }
        TAGGED_THIS_FRAME.fetch_add(1, Ordering::Relaxed);

        // Restore the game's G-buffer pipeline state identically (via `d3d11.dll` directly to stay invisible to proxies).
        let prev_rtv_ptrs: [*mut c_void; 8] =
            std::array::from_fn(|i| prev_rtvs[i].as_ref().map_or(std::ptr::null_mut(), |r| r.as_raw()));
        let prev_dsv_ptr = prev_dsv.as_ref().map_or(std::ptr::null_mut(), |d| d.as_raw());
        crate::d3d::call_real_om_set_render_targets(context_raw, 8, prev_rtv_ptrs.as_ptr(), prev_dsv_ptr);
        real_ctx::om_set_depth_stencil_state(context_raw, prev_ds.as_ref(), prev_stencil_ref);
        if tag_rs.is_some() {
            real_ctx::rs_set_state(context_raw, prev_rs.as_ref());
        }
        real_ctx::om_set_blend_state(context_raw, prev_bs.as_ref(), Some(&prev_bf), prev_mask);
        real_ctx::ps_set_shader(context_raw, prev_ps.as_ref());
        real_ctx::ps_set_constant_buffer0(context_raw, prev_cb0.as_ref());
        IN_DRAW.store(false, Ordering::Release);
        Some(match (by_material, material_wheel, MATERIAL_NEAR.load(Ordering::Acquire)) {
            (false, _, _) => K::Geometry,
            (true, true, true) => K::MatWheelNear,
            (true, true, false) => K::MatWheelFar,
            (true, false, true) => K::MatBodyNear,
            (true, false, false) => K::MatBodyFar,
        })
    }
}

impl Renderer {
    unsafe fn composite_into_rtv(
        &mut self,
        context: &ID3D11DeviceContext,
        backbuffer: &ID3D11Texture2D,
        bb_desc: &D3D11_TEXTURE2D_DESC,
        rtv: &ID3D11RenderTargetView,
        scene: &DirtScene<'_>,
        inv_proj: &M4,
    ) {
        let (width, height) = (bb_desc.Width, bb_desc.Height);
        let Some(scene_srv) = self.ensure_scene_copy(bb_desc) else { return };
        if let Some(copy) = self.scene_copy.as_ref() {
            // SAFETY: same-size, same-format CopyResource from backbuffer before alpha-blending dirt.
            unsafe { context.CopyResource(&copy.tex, backbuffer) };
        }
        let Some(targets) = self.targets.as_ref() else { return };
        let mut inv_unit_mv = [[[0.0f32; 4]; 4]; MAX_UNITS];
        let mut unit_dirt = [[0.0f32; 4]; MAX_UNITS];
        let mut unit_meta = [[0.0f32; 4]; MAX_UNITS];
        let mut unit_bounds = [[0.0f32; 4]; MAX_UNITS];
        let mut unit_axles_a = [[999.0f32; 4]; MAX_UNITS];
        let mut unit_axles_b = [[999.0f32; 4]; MAX_UNITS];
        let mut unit_axle_y_a = [[0.0f32; 4]; MAX_UNITS];
        let mut unit_axle_y_b = [[0.0f32; 4]; MAX_UNITS];
        let turns = WheelLayout::axle_turns(&scene.layouts);
        let mut unit_axle_turn_a = [[0.0f32; 4]; MAX_UNITS];
        let mut unit_axle_turn_b = [[0.0f32; 4]; MAX_UNITS];
        for (u, t) in turns.iter().enumerate() {
            unit_axle_turn_a[u].copy_from_slice(&t[..4]);
            unit_axle_turn_b[u].copy_from_slice(&t[4..]);
        }
        let mut unit_wheel = [[0.0f32; 4]; MAX_UNITS];
        let mut unit_dust_col = [[0.0f32; 4]; MAX_UNITS];
        let mut unit_mud_col = [[0.0f32; 4]; MAX_UNITS];
        let mut unit_base_dust = [[0.0f32; 4]; MAX_UNITS];
        let mut unit_base_mud = [[0.0f32; 4]; MAX_UNITS];
        let mut any_unit = false;
        for (i, u) in scene.units.iter().enumerate() {
            if let Some(info) = u
                && let Some(inv) = invert_m4(&info.mv)
            {
                inv_unit_mv[i] = inv;
                unit_dirt[i] = [info.dirt.dust, info.dirt.mud, info.dirt.grime, info.dirt.wetness];
                unit_meta[i] = [info.ground_y, 1.0, info.dirt.tread_clean, info.rear_z];
                unit_bounds[i] = info.bounds;
                let [dr, dg, db] = info.dirt.dust_rgb;
                let [mr, mg, mb] = info.dirt.mud_rgb;
                unit_dust_col[i] = [dr, dg, db, info.dirt.salt];
                unit_mud_col[i] = [mr, mg, mb, if i > 0 { 1.0 } else { 0.0 }];
                let [br, bg, bb] = info.dirt.base_dust_rgb;
                let [nr, ng, nb] = info.dirt.base_mud_rgb;
                unit_base_dust[i] = [br, bg, bb, info.dirt.cover];
                unit_base_mud[i] = [nr, ng, nb, 0.0];
                if let Some(l) = scene.layouts[i] {
                    unit_axles_a[i].copy_from_slice(&l.axles[..4]);
                    unit_axles_b[i].copy_from_slice(&l.axles[4..]);
                    unit_axle_y_a[i].copy_from_slice(&l.axle_y[..4]);
                    unit_axle_y_b[i].copy_from_slice(&l.axle_y[4..]);
                    unit_wheel[i] = [l.radius, l.half_track, l.hub_y, l.count as f32];
                }
                any_unit = true;
            }
        }
        let weather = crate::dirt::weather();
        // The albedo only where its pixels are the depth's (the same G-buffer pass); otherwise the old light guess.
        let albedo_srv = scene
            .albedo
            .as_ref()
            .filter(|(_, w, h, _)| *w == scene.depth_w && *h == scene.depth_h)
            .map(|(srv, _, _, _)| srv.clone());
        let albedo_kind = match (&albedo_srv, scene.albedo.as_ref().map(|a| a.3)) {
            (Some(_), Some(true)) => 1.0,
            (Some(_), _) => 2.0,
            _ => 0.0,
        };
        if !any_unit {
            return;
        }
        self.ground_frame = self.ground_frame.wrapping_add(1);
        let read_ground = self.ground_frame % GROUND_EVERY == 0 && scene.daylight >= 0.55;
        let ground_pts = if read_ground { ground_spots(scene) } else { [[0.0; 4]; GROUND_SAMPLES] };
        if self.ground_frame % GROUND_EVERY == 0 {
            crate::dirt::ground_read_turn(scene.daylight, albedo_kind, read_ground, ground_pts.iter().any(|p| p[3] > 0.5));
        }

        // Upload any modified 3D per-unit WAP wash/foam-mask slices (12 KB each, only when sprayed).
        for u in 0..MAX_UNITS {
            if let Some((ver, bytes)) = crate::dirt::wash_grid_snapshot(u, self.wash_versions[u]) {
                self.wash_versions[u] = ver;
                let z0 = (u * crate::dirt::WASH_NZ) as u32;
                let dst_box = D3D11_BOX {
                    left: 0,
                    top: 0,
                    front: z0,
                    right: crate::dirt::WASH_NX as u32,
                    bottom: crate::dirt::WASH_NY as u32,
                    back: z0 + crate::dirt::WASH_NZ as u32,
                };
                // SAFETY: `bytes.len() == WASH_NX * WASH_NY * WASH_NZ * 2` matching `dst_box` and `R8G8_UNORM`.
                unsafe {
                    context.UpdateSubresource(
                        &self.wash_tex,
                        0,
                        Some(&dst_box),
                        bytes.as_ptr() as *const c_void,
                        (crate::dirt::WASH_NX * 2) as u32,
                        (crate::dirt::WASH_NX * crate::dirt::WASH_NY * 2) as u32,
                    );
                }
            }
        }

        // SAFETY: live immediate context, RTV, and SRVs; DeviceContextState restores ETS2 state cleanly.
        unsafe {
            IN_DRAW.store(true, Ordering::Release);
            let _state_guard = crate::d3d::D3dStateGuard::save(context);

            let data = CompositeConstants {
                inv_proj: *inv_proj,
                inv_unit_mv,
                unit_dirt,
                unit_meta,
                unit_bounds,
                viewport: [1.0 / width as f32, 1.0 / height as f32, scene.z_min, scene.z_max],
                depth_info: [
                    scene.depth_w as f32 / width.max(1) as f32,
                    scene.depth_h as f32 / height.max(1) as f32,
                    scene.depth_w.saturating_sub(1) as f32,
                    scene.depth_h.saturating_sub(1) as f32,
                ],
                piece_info: [
                    targets.width as f32 / width.max(1) as f32,
                    targets.height as f32 / height.max(1) as f32,
                    targets.width.saturating_sub(1) as f32,
                    targets.height.saturating_sub(1) as f32,
                ],
                scene_meta: [scene.daylight, scene.road_dust, scene.walker_local[0], scene.walker_local[1]],
                rain_meta: [scene.rain.wetness, scene.rain.wind, scene.rain.time, scene.rain.scale],
                rain_extra: [
                    if scene.in_cab { 1.0 } else { 0.0 },
                    scene.rain.active_rain,
                    if crate::dirt::show_pieces() { 1.0 } else { 0.0 },
                    0.0,
                ],
                cab_inv: scene.cab_inv,
                unit_axles_a,
                unit_axles_b,
                unit_wheel,
                unit_dust_col,
                unit_mud_col,
                weather: [weather.raining, weather.road_wet, albedo_kind, 0.0],
                ground_pts,
                parked_trailer: scene.parked_trailer.map_or([[0.0; 4]; 4], |(m, _, _)| m),
                parked_hook: scene.parked_trailer.map_or([0.0; 4], |(_, h, coupled)| [h[1], h[2], f32::from(u8::from(coupled)), 1.0]),

                unit_axle_y_a,
                unit_axle_y_b,
                unit_axle_turn_a,
                unit_axle_turn_b,
                unit_base_dust,
                unit_base_mud,
            };
            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            if context.Map(&self.comp_cb, 0, D3D11_MAP_WRITE_DISCARD, 0, Some(&mut mapped)).is_ok() {
                std::ptr::copy_nonoverlapping(&data, mapped.pData as *mut CompositeConstants, 1);
                context.Unmap(&self.comp_cb, 0);

                let vp = D3D11_VIEWPORT {
                    TopLeftX: 0.0,
                    TopLeftY: 0.0,
                    Width: width as f32,
                    Height: height as f32,
                    MinDepth: 0.0,
                    MaxDepth: 1.0,
                };
                context.RSSetViewports(Some(&[vp]));
                context.OMSetRenderTargets(Some(&[Some(rtv.clone())]), None);
                context.OMSetBlendState(&self.blend_alpha, None, 0xFFFF_FFFF);
                context.OMSetDepthStencilState(&self.depth_off, 0);
                context.RSSetState(&self.raster);
                context.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
                context.IASetInputLayout(None);
                context.VSSetShader(&self.comp_vs, None);
                context.PSSetShader(&self.comp_ps, None);
                context.PSSetShaderResources(
                    0,
                    Some(&[
                        Some(scene.depth_srv.clone()),
                        Some(targets.pos_srv.clone()),
                        Some(targets.depth_srv.clone()),
                        Some(scene_srv),
                        Some(self.wash_srv.clone()),
                        Some(targets.mat_srv.clone()),
                        Some(targets.mat_depth_srv.clone()),
                        Some(self.dirt_tex_srv.clone()),
                        albedo_srv.clone(),
                    ]),
                );
                context.PSSetSamplers(0, Some(&[Some(self.wash_sampler.clone()), Some(self.wrap_sampler.clone())]));
                context.PSSetConstantBuffers(0, Some(&[Some(self.comp_cb.clone())]));
                context.Draw(3, 0);

                if read_ground && ground_pts.iter().any(|p| p[3] > 0.5) {
                    let slot = (self.ground_frame / GROUND_EVERY) as usize % self.ground_staging.len();
                    let gvp = D3D11_VIEWPORT { Width: GROUND_SAMPLES as f32, Height: 1.0, MaxDepth: 1.0, ..vp };
                    context.RSSetViewports(Some(&[gvp]));
                    context.OMSetRenderTargets(Some(&[Some(self.ground_rtv.clone())]), None);
                    context.OMSetBlendState(&self.blend_opaque, None, 0xFFFF_FFFF);
                    context.PSSetShader(&self.ground_ps, None);
                    context.Draw(3, 0);
                    context.CopyResource(&self.ground_staging[slot], &self.ground_tex);
                    // The copy made two reads ago is ready by now (or skipped, never waited for).
                    let older = &self.ground_staging[(slot + 1) % self.ground_staging.len()];
                    let mut rm = D3D11_MAPPED_SUBRESOURCE::default();
                    if context.Map(older, 0, D3D11_MAP_READ, D3D11_MAP_FLAG_DO_NOT_WAIT.0 as u32, Some(&mut rm)).is_ok() {
                        let px = std::slice::from_raw_parts(rm.pData as *const [f32; 4], GROUND_SAMPLES);
                        let samples = px.to_vec();
                        context.Unmap(older, 0);
                        crate::dirt::observe_ground(&samples);
                    }
                }

                context.PSSetShaderResources(0, Some(&[None, None, None, None, None, None, None, None, None]));
                context.OMSetRenderTargets(Some(&[None]), None);
            }

            drop(_state_guard);
            IN_DRAW.store(false, Ordering::Release);
        }
    }
}

/// Where to read the ground's colour: spots on the ground ahead of the truck, beside its front axle and behind the
/// last unit, as screen `uv` and depth (`w` = 1), or `w` = 0 for those off screen or behind the camera.
fn ground_spots(scene: &DirtScene<'_>) -> [[f32; 4]; GROUND_SAMPLES] {
    let mut out = [[0.0f32; 4]; GROUND_SAMPLES];
    let Some(truck) = scene.units[0].as_ref() else { return out };
    let last = scene.units.iter().rev().flatten().next().unwrap_or(truck);
    let [min_x, max_x, min_z, _] = truck.bounds;
    let back_z = last.bounds[3];
    let y = truck.ground_y + 0.02;
    let spots: [(&DirtUnitInfo, [f32; 3]); GROUND_SAMPLES] = [
        (truck, [0.0, y, min_z - 4.0]),
        (truck, [-1.3, y, min_z - 7.0]),
        (truck, [1.3, y, min_z - 7.0]),
        // Beside the rear axles, where a low camera by the wheels still sees the road (owner's test, 2026-12-06:
        // the spots ahead out of sight or off a sloping road's plane, no ground read for minutes).
        (truck, [min_x - 1.2, y, truck.bounds[3] - 1.0]),
        (truck, [min_x - 1.0, y, min_z + 1.2]),
        (truck, [max_x + 1.2, y, truck.bounds[3] - 1.0]),
        (last, [-0.8, last.ground_y + 0.02, back_z + 2.5]),
        (last, [0.8, last.ground_y + 0.02, back_z + 2.5]),
    ];
    let apply = |m: &M4, v: [f32; 4]| -> [f32; 4] { std::array::from_fn(|r| (0..4).map(|c| m[r][c] * v[c]).sum()) };
    for (slot, (unit, [x, y, z])) in out.iter_mut().zip(spots) {
        let view = apply(&unit.mv, [x, y, z, 1.0]);
        let clip = apply(&scene.proj, view);
        if clip[3] <= 0.5 {
            continue;
        }
        let ndc = [clip[0] / clip[3], clip[1] / clip[3], clip[2] / clip[3]];
        if ndc[0].abs() > 0.95 || ndc[1].abs() > 0.95 || !(0.0..=1.0).contains(&ndc[2]) {
            continue;
        }
        *slot = [ndc[0] * 0.5 + 0.5, 0.5 - ndc[1] * 0.5, ndc[2], 1.0];
    }
    out
}

/// Composites per-piece 3D dirt directly onto the swapchain backbuffer during `Present`.
///
/// # Safety
/// Must be called on the game's render thread inside `Present` with a live `IDXGISwapChain`.
pub unsafe fn render_into(swapchain: &IDXGISwapChain, scene: &DirtScene<'_>) {
    if (TAGGED_THIS_FRAME.load(Ordering::Acquire) == 0 && !scene.units.iter().any(Option::is_some))
        || scene.depth_w == 0
        || scene.depth_h == 0
    {
        return;
    }
    let Some(inv_proj) = invert_m4(&scene.proj) else { return };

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

        let mut guard = RENDERER.lock().unwrap_or_else(|e| e.into_inner());
        let Some(Ok(r)) = guard.as_mut() else { return };
        if r.device != device || r.targets.is_none() {
            return;
        }

        let mut rtv: Option<ID3D11RenderTargetView> = None;
        if device.CreateRenderTargetView(&backbuffer, None, Some(&mut rtv)).is_err() {
            return;
        }
        let Some(rtv) = rtv else { return };

        r.composite_into_rtv(&context, &backbuffer, &bb_desc, &rtv, scene, &inv_proj);
    }
}

/// General 4×4 matrix inverse (Gauss-Jordan with partial pivoting). Returns `None` if singular.
pub fn invert_m4(m: &M4) -> Option<M4> {
    let mut a = [[0.0f64; 8]; 4];
    for r in 0..4 {
        for c in 0..4 {
            a[r][c] = f64::from(m[r][c]);
            a[r][c + 4] = if r == c { 1.0 } else { 0.0 };
        }
    }
    for col in 0..4 {
        let mut pivot = col;
        let mut best = a[col][col].abs();
        for r in (col + 1)..4 {
            let v = a[r][col].abs();
            if v > best {
                best = v;
                pivot = r;
            }
        }
        if best < 1e-12 || !best.is_finite() {
            return None;
        }
        a.swap(col, pivot);
        let div = a[col][col];
        for c in 0..8 {
            a[col][c] /= div;
        }
        for r in 0..4 {
            if r == col {
                continue;
            }
            let factor = a[r][col];
            for c in 0..8 {
                a[r][c] -= factor * a[col][c];
            }
        }
    }
    let mut out = [[0.0f32; 4]; 4];
    for r in 0..4 {
        for c in 0..4 {
            out[r][c] = a[r][c + 4] as f32;
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::Graphics::Direct3D11::D3D11_SDK_VERSION;

    /// The dirt's shaders compile (they're compiled only in the game otherwise: a typo there is no dirt at all).
    #[test]
    fn the_dirt_shaders_compile() {
        for (entry, target) in [(s!("CompVS"), s!("vs_4_0")), (s!("CompPS"), s!("ps_4_0")), (s!("GroundPS"), s!("ps_4_0"))] {
            if let Err(why) = compile_shader_uncached(COMPOSITE_SHADER_SRC, entry, target) {
                panic!("{why}");
            }
        }
    }

    #[test]
    fn invert_m4_recovers_identity() {
        let m: M4 = [
            [1.5, 0.2, 0.0, 3.0],
            [-0.2, 1.2, 0.3, -1.5],
            [0.0, -0.3, 2.0, 4.0],
            [0.0, 0.0, 0.0, 1.0],
        ];
        let inv = invert_m4(&m).expect("invertible");
        for r in 0..4 {
            for c in 0..4 {
                let sum: f32 = (0..4).map(|k| m[r][k] * inv[k][c]).sum();
                let expected = if r == c { 1.0 } else { 0.0 };
                assert!((sum - expected).abs() < 1e-4, "cell ({r},{c}) = {sum}");
            }
        }
    }

    #[test]
    fn wheels_group_into_axles_for_the_spray() {
        // A 6x2 tractor: steered axle, drive axle with twin tyres, a tag axle 1.35 m behind (z back).
        let at = [
            [-1.02, 0.52, -1.80],
            [1.02, 0.52, -1.80],
            [-0.88, 0.52, 1.80],
            [-1.20, 0.52, 1.80],
            [0.88, 0.52, 1.80],
            [1.20, 0.52, 1.80],
            [-1.02, 0.50, 3.15],
            [1.02, 0.50, 3.15],
        ];
        let l = WheelLayout::from_wheels(&at, &[0.52, 0.52, 0.52, 0.52, 0.52, 0.52, 0.50, 0.50]).unwrap();
        assert_eq!(l.count, 3);
        assert!((l.axles[0] + 1.80).abs() < 1e-4 && (l.axles[1] - 1.80).abs() < 1e-4 && (l.axles[2] - 3.15).abs() < 1e-4);
        assert!(l.axles[3] > 900.0, "unused slots stay far away");
        assert!((l.half_track - 1.20).abs() < 1e-4 && (l.radius - 0.515).abs() < 1e-3);
        // Each axle keeps its own hub height; a lifted one is raised by its lift.
        let at = [[-1.0, 0.52, -1.6], [1.0, 0.52, -1.6], [-0.9, 0.50, 1.9], [0.9, 0.50, 1.9], [-0.9, 0.50, 3.2], [0.9, 0.50, 3.2]];
        let l = WheelLayout::from_lifted_wheels(&at, &[0.5; 6], &[0.0, 0.0, 0.0, 0.0, 0.18, 0.18]).unwrap();
        assert_eq!(l.count, 3);
        assert!((l.axle_y[0] - 0.52).abs() < 1e-4 && (l.axle_y[1] - 0.50).abs() < 1e-4 && (l.axle_y[2] - 0.68).abs() < 1e-4);
        assert!(WheelLayout::from_wheels(&[], &[]).is_none());
        assert!(WheelLayout::from_wheels(&[[0.0; 3]; 4], &[]).is_none(), "unconfigured wheels are none");
    }

    #[test]
    fn per_piece_dirt_stains_tagged_truck_only_and_never_curb_on_warp() {
        use windows::Win32::Graphics::Direct3D::{D3D_DRIVER_TYPE_WARP, D3D_SRV_DIMENSION_TEXTURE2D};
        use windows::Win32::Graphics::Direct3D11::{
            D3D11_BIND_DEPTH_STENCIL, D3D11_CPU_ACCESS_READ, D3D11_CREATE_DEVICE_FLAG,
            D3D11_DSV_DIMENSION_TEXTURE2D, D3D11_DEPTH_STENCIL_VIEW_DESC, D3D11_DEPTH_STENCIL_VIEW_DESC_0,
            D3D11_MAP_READ, D3D11_SHADER_RESOURCE_VIEW_DESC, D3D11_SHADER_RESOURCE_VIEW_DESC_0, D3D11_TEX2D_DSV,
            D3D11_TEX2D_SRV, D3D11_USAGE_STAGING, D3D11CreateDevice,
        };
        use windows::Win32::Graphics::Dxgi::Common::{
            DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_FORMAT_R32_TYPELESS,
        };

        // Simple test VS drawing a quad covering the left half (truck piece) at reversed-Z depth of z=-5.
        const QUAD_VS: &str = r#"
        float4 QuadVS(uint id : SV_VertexID) : SV_Position {
            float2 p[6] = {
                float2(-0.6, -0.5), float2(-0.6, 0.5), float2(0.0, 0.5),
                float2(-0.6, -0.5), float2(0.0, 0.5),  float2(0.0, -0.5)
            };
            return float4(p[id], 0.050125, 1.0);
        }
        "#;
        const DUMMY_PS: &str = r#"float4 DummyPS() : SV_Target { return float4(0.8, 0.1, 0.1, 1.0); }"#;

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
                BindFlags: D3D11_BIND_RENDER_TARGET.0 as u32,
                ..Default::default()
            };
            let mut color_tex = None;
            device.CreateTexture2D(&color_desc, None, Some(&mut color_tex)).unwrap();
            let color_tex = color_tex.unwrap();
            let mut rtv = None;
            device.CreateRenderTargetView(&color_tex, None, Some(&mut rtv)).unwrap();
            let rtv = rtv.unwrap();
            // Clear to bright white (like the white curb next to the truck!).
            context.ClearRenderTargetView(&rtv, &[0.9, 0.9, 0.9, 1.0]);

            // Create typeless depth buffer (DSV = D32_FLOAT, SRV = R32_FLOAT), cleared to 0.0 (reversed-Z sky).
            let depth_desc = D3D11_TEXTURE2D_DESC {
                Width: w,
                Height: h,
                MipLevels: 1,
                ArraySize: 1,
                Format: DXGI_FORMAT_R32_TYPELESS,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                Usage: D3D11_USAGE_DEFAULT,
                BindFlags: (D3D11_BIND_DEPTH_STENCIL | D3D11_BIND_SHADER_RESOURCE).0 as u32,
                ..Default::default()
            };
            let mut depth_tex = None;
            device.CreateTexture2D(&depth_desc, None, Some(&mut depth_tex)).unwrap();
            let depth_tex = depth_tex.unwrap();
            let dsv_desc = D3D11_DEPTH_STENCIL_VIEW_DESC {
                Format: windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_D32_FLOAT,
                ViewDimension: D3D11_DSV_DIMENSION_TEXTURE2D,
                Anonymous: D3D11_DEPTH_STENCIL_VIEW_DESC_0 { Texture2D: D3D11_TEX2D_DSV { MipSlice: 0 } },
                ..Default::default()
            };
            let mut dsv = None;
            device.CreateDepthStencilView(&depth_tex, Some(&dsv_desc), Some(&mut dsv)).unwrap();
            let dsv = dsv.unwrap();
            context.ClearDepthStencilView(&dsv, windows::Win32::Graphics::Direct3D11::D3D11_CLEAR_DEPTH.0 as u32, 0.0, 0);

            let srv_desc = D3D11_SHADER_RESOURCE_VIEW_DESC {
                Format: DXGI_FORMAT_R32_FLOAT,
                ViewDimension: D3D_SRV_DIMENSION_TEXTURE2D,
                Anonymous: D3D11_SHADER_RESOURCE_VIEW_DESC_0 {
                    Texture2D: D3D11_TEX2D_SRV { MostDetailedMip: 0, MipLevels: 1 },
                },
            };
            let mut depth_srv = None;
            device.CreateShaderResourceView(&depth_tex, Some(&srv_desc), Some(&mut depth_srv)).unwrap();
            let depth_srv = depth_srv.unwrap();

            let qvs_b = compile_shader(QUAD_VS, s!("QuadVS"), s!("vs_4_0")).unwrap();
            let qps_b = compile_shader(DUMMY_PS, s!("DummyPS"), s!("ps_4_0")).unwrap();
            let mut qvs = None;
            device
                .CreateVertexShader(
                    std::slice::from_raw_parts(qvs_b.GetBufferPointer() as *const u8, qvs_b.GetBufferSize()),
                    None,
                    Some(&mut qvs),
                )
                .unwrap();
            let qvs = qvs.unwrap();
            let mut qps = None;
            device
                .CreatePixelShader(
                    std::slice::from_raw_parts(qps_b.GetBufferPointer() as *const u8, qps_b.GetBufferSize()),
                    None,
                    Some(&mut qps),
                )
                .unwrap();
            let qps = qps.unwrap();

            // 1) Simulate the game's G-buffer draw of a truck piece on the left half of the screen.
            let vp = D3D11_VIEWPORT {
                TopLeftX: 0.0,
                TopLeftY: 0.0,
                Width: w as f32,
                Height: h as f32,
                MinDepth: 0.01,
                MaxDepth: 0.90,
            };
            context.RSSetViewports(Some(&[vp]));
            context.OMSetRenderTargets(Some(&[Some(rtv.clone())]), Some(&dsv));
            context.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            context.IASetInputLayout(None);
            context.VSSetShader(&qvs, None);
            context.PSSetShader(&qps, None);
            // Write depth (reversed-Z: GREATER)
            let mut ds_write = None;
            device
                .CreateDepthStencilState(
                    &D3D11_DEPTH_STENCIL_DESC {
                        DepthEnable: true.into(),
                        DepthWriteMask: windows::Win32::Graphics::Direct3D11::D3D11_DEPTH_WRITE_MASK_ALL,
                        DepthFunc: windows::Win32::Graphics::Direct3D11::D3D11_COMPARISON_GREATER,
                        ..Default::default()
                    },
                    Some(&mut ds_write),
                )
                .unwrap();
            context.OMSetDepthStencilState(ds_write.as_ref(), 0);
            context.Draw(6, 0);

            // 2) Tag that piece draw into our per-piece targets!
            let proj: M4 = [[1.2, 0.0, 0.0, 0.0], [0.0, 1.2, 0.0, 0.0], [0.0, 0.0, 0.000125, 0.25], [0.0, 0.0, -1.0, 0.0]];
            let mv: M4 = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, -0.6], [0.0, 0.0, 1.0, -5.0], [0.0, 0.0, 0.0, 1.0]];
            let inv_proj = invert_m4(&proj).unwrap();
            let inv_mv = invert_m4(&mv).unwrap();

            let mut renderer = Renderer::new(&device).unwrap();
            assert!(renderer.ensure_targets(w, h));
            let t = renderer.targets.as_ref().unwrap();
            context.ClearRenderTargetView(&t.pos_rtv, &[0.0; 4]);
            context.ClearRenderTargetView(&t.depth_rtv, &[0.0; 4]);
            context.ClearRenderTargetView(&t.mat_rtv, &[0.0; 4]);
            context.ClearRenderTargetView(&t.mat_depth_rtv, &[0.0; 4]);

            // Tag pass using EQUAL depth test against the game's DSV!
            let tag_data = TagConstants {
                inv_piece_mv: inv_mv,
                inv_proj,
                viewport: [1.0 / w as f32, 1.0 / h as f32, 0.01, 0.90],
                meta: [1.0, 0.0, 0.0, 0.0],
            };
            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            context.Map(&renderer.tag_cb, 0, D3D11_MAP_WRITE_DISCARD, 0, Some(&mut mapped)).unwrap();
            std::ptr::copy_nonoverlapping(&tag_data, mapped.pData as *mut TagConstants, 1);
            context.Unmap(&renderer.tag_cb, 0);
            context.OMSetRenderTargets(Some(&[Some(t.pos_rtv.clone()), Some(t.depth_rtv.clone())]), Some(&dsv));
            context.OMSetDepthStencilState(&renderer.depth_eq_ro, 0);
            context.OMSetBlendState(&renderer.blend_opaque, None, 0xFFFF_FFFF);
            context.PSSetShader(&renderer.tag_ps, None);
            context.PSSetConstantBuffers(0, Some(&[Some(renderer.tag_cb.clone())]));
            context.Draw(6, 0);
            context.OMSetRenderTargets(Some(&[None, None]), None);

            // 3) Composite at Present!
            let mut units: [Option<DirtUnitInfo>; MAX_UNITS] = [None; MAX_UNITS];
            units[0] = Some(DirtUnitInfo {
                mv,
                ground_y: 0.0,
                bounds: [-1.5, 1.5, -5.0, 5.0],
                rear_z: 4.2,
                dirt: UnitDirt { dust: 1.0, mud: 0.9, grime: 0.2, ..UnitDirt::default() },
            });
            let scene = DirtScene {
                proj,
                depth_srv: &depth_srv,
                depth_w: w,
                depth_h: h,
                z_min: 0.01,
                z_max: 0.90,
                daylight: 1.0,
                road_dust: 0.0,
                walker_local: [999.0, 999.0],
                rain: crate::dirt::RainDropsState::default(),
                in_cab: false,
                cab_inv: [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]],
                units,
                layouts: [None; MAX_UNITS],
                parked_trailer: None,
                albedo: None,
            };
            renderer.composite_into_rtv(&context, &color_tex, &color_desc, &rtv, &scene, &inv_proj);

            let staging_desc = D3D11_TEXTURE2D_DESC {
                Usage: D3D11_USAGE_STAGING,
                BindFlags: 0,
                CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
                ..color_desc
            };
            let mut staging = None;
            device.CreateTexture2D(&staging_desc, None, Some(&mut staging)).unwrap();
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
            let truck_px = px(20, 32); // inside tagged truck piece (was red R=204)
            let curb_px = px(48, 32);  // untagged curb on the right (was white 230,230,230)
            context.Unmap(&staging, 0);

            assert!(truck_px[2] < 195, "tagged truck piece must be dirty, got BGRA={truck_px:?}");
            assert_eq!(curb_px[0], 230, "untagged curb must stay 100% clean, got BGRA={curb_px:?}");
            assert_eq!(curb_px[1], 230, "untagged curb must stay 100% clean, got BGRA={curb_px:?}");
            assert_eq!(curb_px[2], 230, "untagged curb must stay 100% clean, got BGRA={curb_px:?}");

            // 3b) The same with the truck's axles known (spray from the wheels, salt, gravel-coloured dust, rain):
            //     still dirty where tagged, still nothing on the curb.
            let mut layouts = [None; MAX_UNITS];
            layouts[0] = WheelLayout::from_wheels(
                &[[-1.0, 0.5, 3.6], [1.0, 0.5, 3.6], [-1.0, 0.5, 5.4], [1.0, 0.5, 5.4]],
                &[0.5, 0.5, 0.5, 0.5],
            );
            let mut wheeled = scene;
            wheeled.layouts = layouts;
            if let Some(u) = wheeled.units[0].as_mut() {
                u.dirt.salt = 0.6;
                u.dirt.dust_rgb = [0.62, 0.58, 0.50];
            }
            crate::dirt::set_weather_for_test(crate::dirt::Weather { road_wet: 0.5, raining: 0.5 });
            renderer.composite_into_rtv(&context, &color_tex, &color_desc, &rtv, &wheeled, &inv_proj);
            crate::dirt::set_weather_for_test(crate::dirt::Weather::default());
            context.CopyResource(&staging, &color_tex);
            context.Map(&staging, 0, D3D11_MAP_READ, 0, Some(&mut rm)).unwrap();
            let bytes = std::slice::from_raw_parts(rm.pData as *const u8, pitch * h as usize);
            let px = |x: usize, y: usize| -> [u8; 4] {
                let off = y * pitch + x * 4;
                [bytes[off], bytes[off + 1], bytes[off + 2], bytes[off + 3]]
            };
            let (truck_px, curb_px) = (px(20, 32), px(48, 32));
            context.Unmap(&staging, 0);
            assert!(truck_px[2] < 195, "with axles, the tagged piece must still be dirty, got BGRA={truck_px:?}");
            assert_eq!(&curb_px[..3], &[230, 230, 230], "with axles, the curb must stay clean, got BGRA={curb_px:?}");

            // 3c) A trailer's body that no draw told (a protected mod's tipper): dirty where it stands inside the
            //     trailer's own body, the curb beside it clean; clean too past the trailer's real rear.
            let told = renderer.targets.as_ref().map(|t| [t.pos_rtv.clone(), t.depth_rtv.clone()]).unwrap();
            told.iter().for_each(|rtv| context.ClearRenderTargetView(rtv, &[0.0; 4]));
            let mut tipper = wheeled;
            tipper.layouts = [None; MAX_UNITS];
            for (rear_z, dirty) in [(4.2, true), (-1.0, false)] {
                context.ClearRenderTargetView(&rtv, &[0.8, 0.2, 0.2, 1.0]);
                tipper.units = [None; MAX_UNITS];
                tipper.units[1] = Some(DirtUnitInfo {
                    mv: [[1.0, 0.0, 0.0, -1.4], [0.0, 1.0, 0.0, -1.6], [0.0, 0.0, 1.0, -5.0], [0.0, 0.0, 0.0, 1.0]],
                    ground_y: 0.0,
                    bounds: [-1.5, 1.5, -5.0, 5.0],
                    rear_z,
                    dirt: UnitDirt { dust: 1.0, mud: 0.9, grime: 0.2, ..UnitDirt::default() },
                });
                renderer.composite_into_rtv(&context, &color_tex, &color_desc, &rtv, &tipper, &inv_proj);
                context.CopyResource(&staging, &color_tex);
                context.Map(&staging, 0, D3D11_MAP_READ, 0, Some(&mut rm)).unwrap();
                let bytes = std::slice::from_raw_parts(rm.pData as *const u8, pitch * h as usize);
                let mut changed = [0usize; 2];
                for y in 20..44 {
                    for x in 0..w as usize {
                        let off = y * pitch + x * 4;
                        if bytes[off..off + 3] != [51, 51, 204] {
                            changed[usize::from(x >= 34)] += 1;
                        }
                    }
                }
                context.Unmap(&staging, 0);
                println!("tipper, rear {rear_z}: {changed:?} pixels dirty");
                assert_eq!(changed[0] > 200, dirty, "the trailer's untold body, rear {rear_z}: {changed:?}");
                assert_eq!(changed[1], 0, "nothing beside it: {changed:?}");
            }

            // 4) Independent Rain-Drops test: zero dirt, active wind-driven raindrops -> alters tagged truck
            //    bodywork pixels cleanly while keeping the untagged curb 100% untouched!
            context.ClearRenderTargetView(&rtv, &[0.8, 0.2, 0.2, 1.0]);
            units[0] = Some(DirtUnitInfo {
                mv,
                ground_y: 0.0,
                bounds: [-1.5, 1.5, -5.0, 5.0],
                rear_z: 4.2,
                dirt: UnitDirt::default(),
            });
            let rain_scene = DirtScene {
                proj,
                depth_srv: &depth_srv,
                depth_w: w,
                depth_h: h,
                z_min: 0.01,
                z_max: 0.90,
                daylight: 1.0,
                road_dust: 0.0,
                walker_local: [999.0, 999.0],
                rain: crate::dirt::RainDropsState {
                    wetness: 1.0,
                    wind: 0.85,
                    time: 2.5,
                    scale: 1.45,
                    active_rain: 1.0,
                },
                in_cab: false,
                cab_inv: [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]],
                units,
                layouts: [None; MAX_UNITS],
                parked_trailer: None,
                albedo: None,
            };
            renderer.composite_into_rtv(&context, &color_tex, &color_desc, &rtv, &rain_scene, &inv_proj);
            context.CopyResource(&staging, &color_tex);
            let mut rm2 = D3D11_MAPPED_SUBRESOURCE::default();
            context.Map(&staging, 0, D3D11_MAP_READ, 0, Some(&mut rm2)).unwrap();
            let bytes2 = std::slice::from_raw_parts(rm2.pData as *const u8, (rm2.RowPitch as usize) * h as usize);
            let mut changed_truck = 0usize;
            for y in 16..48 {
                for x in 8..28 {
                    let off = y * (rm2.RowPitch as usize) + x * 4;
                    if bytes2[off] != 51 || bytes2[off + 1] != 51 || bytes2[off + 2] != 204 {
                        changed_truck += 1;
                    }
                }
            }
            let curb_off = 32 * (rm2.RowPitch as usize) + 48 * 4;
            let curb_after = [bytes2[curb_off], bytes2[curb_off + 1], bytes2[curb_off + 2]];
            context.Unmap(&staging, 0);
            assert!(changed_truck > 50, "rain drops should shade wet tagged truck bodywork even with dirt=0");
            assert_eq!(curb_after, [51, 51, 204], "untagged right half must stay untouched by rain drops");
        }
    }
}
