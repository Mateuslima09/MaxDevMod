//! Shared D3D11 3D scene-capture infrastructure: G-buffer depth/RT snapshots, camera projection voting,
//! and per-vehicle GPU model-view matrix locking used by brake smoke, exterior dirt, WAP wash, and PBR flashlight.

use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{LazyLock, Mutex};
use std::time::Instant;

use windows::Win32::Graphics::Direct3D::D3D11_SRV_DIMENSION_TEXTURE2D;
use windows::Win32::Graphics::Direct3D11::{
    D3D11_BIND_SHADER_RESOURCE, D3D11_CPU_ACCESS_READ, D3D11_DEVICE_CONTEXT_IMMEDIATE, D3D11_MAP_READ,
    D3D11_MAP_WRITE_NO_OVERWRITE, D3D11_MAPPED_SUBRESOURCE, D3D11_SHADER_RESOURCE_VIEW_DESC,
    D3D11_SHADER_RESOURCE_VIEW_DESC_0, D3D11_TEX2D_SRV, D3D11_TEXTURE2D_DESC, D3D11_USAGE_DEFAULT,
    D3D11_USAGE_STAGING, D3D11_VIEWPORT, ID3D11Buffer, ID3D11DepthStencilView, ID3D11Device, ID3D11DeviceContext,
    ID3D11RenderTargetView, ID3D11ShaderResourceView, ID3D11Texture2D,
};
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_FORMAT, DXGI_FORMAT_B8G8R8A8_TYPELESS, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_FORMAT_B8G8R8A8_UNORM_SRGB,
    DXGI_FORMAT_D16_UNORM, DXGI_FORMAT_D24_UNORM_S8_UINT, DXGI_FORMAT_D32_FLOAT, DXGI_FORMAT_D32_FLOAT_S8X24_UINT,
    DXGI_FORMAT_R8G8B8A8_TYPELESS, DXGI_FORMAT_R8G8B8A8_UNORM, DXGI_FORMAT_R8G8B8A8_UNORM_SRGB,
    DXGI_FORMAT_R16_TYPELESS, DXGI_FORMAT_R16_UNORM, DXGI_FORMAT_R16G16B16A16_FLOAT,
    DXGI_FORMAT_R16G16B16A16_TYPELESS, DXGI_FORMAT_R16G16B16A16_UINT, DXGI_FORMAT_R24_UNORM_X8_TYPELESS,
    DXGI_FORMAT_R24G8_TYPELESS, DXGI_FORMAT_R32_FLOAT, DXGI_FORMAT_R32_FLOAT_X8X24_TYPELESS, DXGI_FORMAT_R32_TYPELESS,
    DXGI_FORMAT_R32G8X24_TYPELESS, DXGI_SAMPLE_DESC,
};
use windows::core::Interface;

use crate::log;

use super::math::{M3, M4, VehiclePose, extract_view_and_proj, mul3, rot_close, rot_key, rows, tilted_axes};
use super::renderer::IN_DRAW;
use super::sim::SIM;

/// Maximum G-buffer constant-buffer blocks inspected per frame for the main view while dirt/rain is active.
const MAX_READS: u32 = 48000;
/// Lighter cap when dirt & rain are OFF (only camera & truck pose needed for brake smoke / cab light):
/// avoids tens of thousands of slow Write-Combined GPU `Map()` readbacks in dense farms & cities.
const MAX_READS_LIGHT: u32 = 1500;
/// Maximum constants in an object transform block in ETS2/ATS (`b0`).
/// Standard meshes use <=24 constants, while painted cab/bumper/trailer meshes (`eut2.truckpaint`)
/// carry extra paintjob/metallic parameters in the same `b0` block (>24 constants).
const MAX_BLOCK_CONSTANTS: u32 = 128;
/// Minimum G-buffer render targets identifying the main 3D scene pass.
const GBUFFER_TARGETS: u32 = 3;
/// Minimum votes required for a standalone camera candidate.
const MIN_VIEW_VOTES: u32 = 3;

/// Whether smoke is enabled and either emitting or still has live puffs (0% work when false).
pub(super) static ACTIVE: AtomicBool = AtomicBool::new(false);
/// Whether `VSSetConstantBuffers1` needs to inspect G-buffer draws this frame (`false` in cab view when dirt isn't drawn in cab).
pub(super) static NEEDS_VS_CB: AtomicBool = AtomicBool::new(false);
/// Re-entrancy guard lives in `renderer::IN_DRAW` (imported above).
/// Whether the main 3D G-buffer pass is currently bound on the immediate context.
pub(super) static IN_MAIN_GBUFFER: AtomicBool = AtomicBool::new(false);

/// Whether the game is drawing its main 3D G-buffer pass now (tracked while the brake smoke / dirt capture is on).
pub(crate) fn in_main_gbuffer() -> bool {
    IN_MAIN_GBUFFER.load(Ordering::Relaxed)
}
/// Constant-buffer blocks read this frame for the main view.
pub(super) static READS: AtomicU32 = AtomicU32::new(0);
/// Valid world 3D blocks seen in the current G-buffer pass (to distinguish real 3D passes from clears).
static PASS_WORLD_BLOCKS: AtomicU32 = AtomicU32::new(0);
/// Presents counted.
pub(super) static PRESENTS: AtomicU64 = AtomicU64::new(0);

/// Depth-stencil view currently bound by the game's main G-buffer pass (and one queued to copy right after unbind).
pub(super) struct ActiveDsv(pub(super) Option<ID3D11DepthStencilView>);
// SAFETY: accessed only on the game's render thread (OMSetRenderTargets / Present).
unsafe impl Send for ActiveDsv {}
pub(super) static ACTIVE_GBUFFER_DSV: Mutex<ActiveDsv> = Mutex::new(ActiveDsv(None));
pub(super) static PENDING_DEPTH_COPY: Mutex<ActiveDsv> = Mutex::new(ActiveDsv(None));
/// G-buffer RTVs (`RT0` normals, `RT1` specular/shininess, `RT2` diffuse albedo) snapshotted while flashlight is active.
struct ActiveGbufRts([Option<ID3D11RenderTargetView>; 3]);
// SAFETY: accessed only on the game's render thread (OMSetRenderTargets / Present).
unsafe impl Send for ActiveGbufRts {}
static ACTIVE_GBUFFER_RTS: Mutex<ActiveGbufRts> = Mutex::new(ActiveGbufRts([None, None, None]));
static PENDING_GBUFFER_RTS: Mutex<ActiveGbufRts> = Mutex::new(ActiveGbufRts([None, None, None]));
struct ProbeRtvs([Option<ID3D11RenderTargetView>; 4]);
// SAFETY: accessed only on the game's render thread.
unsafe impl Send for ProbeRtvs {}
static ACTIVE_GBUFFER_PROBE: Mutex<ProbeRtvs> = Mutex::new(ProbeRtvs([None, None, None, None]));
static PENDING_ALBEDO_PROBE: Mutex<ProbeRtvs> = Mutex::new(ProbeRtvs([None, None, None, None]));
/// Locked G-buffer render-target index (`0..3`) holding diffuse albedo (`usize::MAX` until auto-detected once).
static ALBEDO_SLOT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(usize::MAX);
static ALBEDO_LOGGED: AtomicBool = AtomicBool::new(false);

pub(super) struct SavedAlbedo {
    device: ID3D11Device,
    pub(super) width: u32,
    pub(super) height: u32,
    src_format: u32,
    pub(super) is_linear: bool,
    texture: ID3D11Texture2D,
    pub(super) srv: ID3D11ShaderResourceView,
    pub(super) captured_present: u64,
}
// SAFETY: accessed only on the game's render thread (OMSetRenderTargets / Present).
unsafe impl Send for SavedAlbedo {}
pub(super) static SAVED_ALBEDO: Mutex<Option<SavedAlbedo>> = Mutex::new(None);
pub(super) static SAVED_GBUF_NORMAL: Mutex<Option<SavedAlbedo>> = Mutex::new(None);
pub(super) static SAVED_GBUF_SPEC: Mutex<Option<SavedAlbedo>> = Mutex::new(None);
/// Raw pointer of this frame's main 3D G-buffer DSV so subsequent opaque passes sharing the exact same
/// depth buffer (such as `eut2.truckpaint` painted cab/bumper/trailer body passes with 1-2 RTVs) are also tagged.
pub(super) static MAIN_GBUFFER_DSV_RAW: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// GPU-copied SRV snapshot of the main 3D G-buffer's depth texture, sampled in the pixel shader for soft volumetric
/// depth occlusion at any ETS2 resolution scaling (never bound as a backbuffer DSV).
pub(super) struct SavedDepth {
    device: ID3D11Device,
    pub(super) width: u32,
    pub(super) height: u32,
    pub(super) src_format: u32,
    pub(super) min_depth: f32,
    pub(super) max_depth: f32,
    pub(super) texture: ID3D11Texture2D,
    pub(super) srv: ID3D11ShaderResourceView,
    pub(super) captured_present: u64,
    pub(super) copies_this_frame: u32,
}
// SAFETY: accessed only on the game's render thread (OMSetRenderTargets / Present).
unsafe impl Send for SavedDepth {}
pub(super) static SAVED_DEPTH: Mutex<Option<SavedDepth>> = Mutex::new(None);
/// The depth as the frame's G-buffer pass left it, for what's drawn in the cab (`cab_depth`, the ceiling light).
/// `SAVED_DEPTH` is the frame's last copy, taken again after the passes that follow, and by then the game has written
/// over the interior's part: only scattered texels of it are left (measured with `depth_probe`, owner's recording
/// 2026-12-25: 775 thousand interior texels after the G-buffer, 108 thousand at the end). That was the ceiling light in
/// little squares and the screen and radio losing pixels.
pub(super) static SAVED_CAB_DEPTH: Mutex<Option<SavedDepth>> = Mutex::new(None);
/// Whether the main pass now drawn has the G-buffer's targets (not a later one on the same depth), and whether the
/// queued copy (`PENDING_DEPTH_COPY`) is of one.
static PASS_IS_GBUFFER: AtomicBool = AtomicBool::new(false);
static PENDING_IS_GBUFFER: AtomicBool = AtomicBool::new(false);
/// Viewport `(MinDepth, MaxDepth)` read during the active G-buffer pass (ETS2 uses `[0.01, 0.90]` for the 3D world;
/// `None` until a real 3D viewport with `MaxDepth - MinDepth >= 0.25` is seen so skybox `[0.00, 0.01]` passes never
/// overwrite `SAVED_DEPTH`).
static PASS_VIEWPORT_DEPTH: Mutex<Option<(f32, f32)>> = Mutex::new(None);
static PENDING_VIEWPORT_DEPTH: Mutex<(f32, f32)> = Mutex::new((0.0, 1.0));

/// Known vehicle transpose orientations (`R_vehicle^T`, rows = `[right, up, back]` in world space) for the truck
/// and all coupled trailers, used to verify `R_view` against vehicle submeshes in the G-buffer.
static VEHICLE_AXES: LazyLock<Mutex<Vec<M3>>> = LazyLock::new(|| Mutex::new(Vec::new()));

/// Per-frame votes for the main 3D world view.
pub(super) static WORLD_VOTES: LazyLock<Mutex<HashMap<[i32; 6], (u32, M3, M4)>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
pub(super) static VEHICLE_VOTES: LazyLock<Mutex<HashMap<[i32; 6], (u32, M3, M4)>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
/// Live current-frame `R_view` leader updated as `WORLD_VOTES` accumulate during this G-buffer pass (eliminates
/// 1-frame camera lag / flickering during fast camera rotation when tagging per-piece dirt draws).
pub(super) static FRAME_VIEW_ROT: Mutex<Option<(u32, M3)>> = Mutex::new(None);
/// Live current-frame GPU-implied camera position `(is_tractor, votes, cost, cam_imp)` updated whenever a stronger
/// verified chassis-origin cluster arrives (so a stray 1-vote sub-pivot can NEVER hijack the frame's camera lock!).
pub(super) static FRAME_CAM_IMP: Mutex<Option<(bool, u32, f64, [f64; 3])>> = Mutex::new(None);
/// Latest signed truck speed (m/s, f32 bits: positive = forward, negative = reverse) for phase-lag prediction.
pub(super) static SPEED_MPS: AtomicU32 = AtomicU32::new(0);
/// Exponentially smoothed SDK-vs-GPU longitudinal phase offset in seconds (f32 bits, clamped to `[-0.08, 0.08]`),
/// so even Draw #0 of a moving frame predicts the exact GPU vehicle origin within ~5 cm before any chassis draw runs!
pub(super) static LAST_PHASE_DT: AtomicU32 = AtomicU32::new(0);
/// Ensures `POSES_SNAPSHOT` and `CAM_AT_GBUFFER` are frozen once per frame at main G-buffer start (zero mid-pass tear).
pub(super) static GBUFFER_POSES_REFRESHED: AtomicBool = AtomicBool::new(false);
pub(super) static GBUFFER_CAM_FROZEN: AtomicBool = AtomicBool::new(false);
/// Camera position snapshotted once at the start of the main G-buffer pass (in phase with that frame's GPU draws).
pub(super) static CAM_AT_GBUFFER: Mutex<Option<[f64; 3]>> = Mutex::new(None);
/// What the camera the game reports lagged the one its draws were made with, the last frame that locked (world metres).
/// Standing, on foot, the camera follows the walker and orbits with the mouse, and the game's reported position trailed
/// the drawn one by up to ~1 m: the frame's draws before its lock missed their hubs and a trailer's tyre went untagged
/// (black) or a body piece (yellow) for a frame (Ver peças, owner's video 2026-12-05).
pub(super) static CAM_LAG: Mutex<Option<[f64; 3]>> = Mutex::new(None);

/// Learns `CAM_LAG` from the frame that just ended (before `FRAME_CAM_IMP` is cleared): kept while frames don't lock,
/// fading, so a stale one never outlives the walk it came from.
pub(super) fn learn_cam_lag() {
    let locked = FRAME_CAM_IMP.lock().unwrap_or_else(|e| e.into_inner()).map(|(_, _, _, c)| c);
    let reported = *CAM_AT_GBUFFER.lock().unwrap_or_else(|e| e.into_inner());
    if crate::dirt_trace::enabled() {
        trace_frame_end(locked, reported);
    }
    let mut lag = CAM_LAG.lock().unwrap_or_else(|e| e.into_inner());
    match (locked, reported) {
        (Some(l), Some(r)) => {
            let d = [l[0] - r[0], l[1] - r[1], l[2] - r[2]];
            *lag = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2] < 2.5 * 2.5).then_some(d);
        }
        _ => {
            *lag = lag.map(|d| d.map(|v| v * 0.85)).filter(|d| d.iter().any(|v| v.abs() > 0.02));
        }
    }
}

/// The probes' frame end: how far the estimate used before the lock was from the locked camera, and each tyre miss
/// redone with the locked camera.
fn trace_frame_end(locked: Option<[f64; 3]>, reported: Option<[f64; 3]>) {
    let dist = |a: [f64; 3], b: [f64; 3]| ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt();
    let standing = f32::from_bits(SPEED_MPS.load(Ordering::Relaxed)).abs() < 1.0;
    let (pred_err, lag) = match (locked, reported) {
        (Some(l), Some(r)) => (standing.then(|| dist(l, lag_corrected(r))), Some(dist(l, r))),
        _ => (None, None),
    };
    let poses = *POSES_SNAPSHOT.lock().unwrap_or_else(|e| e.into_inner());
    let wheels = WHEELS_SNAPSHOT.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let redo = |t: [f32; 3], view: M3| -> Option<(u8, f32)> {
        let cam = locked?;
        let world: [f64; 3] =
            std::array::from_fn(|i| cam[i] + f64::from(view[0][i] * t[0] + view[1][i] * t[1] + view[2][i] * t[2]));
        poses
            .iter()
            .enumerate()
            .filter_map(|(u, pose)| {
                let loc = pose.as_ref()?.world_to_local(world);
                let d = wheels[u].iter().map(|w| dist3(*w, loc)).fold(f32::INFINITY, f32::min);
                d.is_finite().then_some((u as u8, d))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .filter(|(_, d)| *d < 1.5)
    };
    crate::dirt_trace::on_frame_end(locked.is_some(), pred_err, lag, &redo);
}

/// The camera position to use before this frame locks: the reported one corrected by the last lag. Not when driving:
/// there the learned phase (`LAST_PHASE_DT`) already carries the camera with the truck.
fn lag_corrected(cam: [f64; 3]) -> [f64; 3] {
    if f32::from_bits(SPEED_MPS.load(Ordering::Relaxed)).abs() >= 1.0 {
        return cam;
    }
    CAM_LAG
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .map_or(cam, |d| [cam[0] + d[0], cam[1] + d[1], cam[2] + d[2]])
}
/// Per-unit (`0` = truck, `1` = trailer 0, `2..=4` = extra trailers) GPU `MV` votes from this frame's `b0` blocks,
/// keyed by quantized translation so dirt/foam & smoke lock ONLY to the high-vote true chassis origin — never jumping
/// to offset cab, bumper, or dump-body sub-pivots when driving at speed or panning the camera!
#[derive(Clone, Copy)]
pub(super) struct UnitMvEntry {
    pub(super) votes: u32,
    pub(super) mv: M4,
    pub(super) view_rot: M3,
    pub(super) proj: M4,
    pub(super) cam_imp: [f64; 3],
    pub(super) lat_vert_sq: f64,
    pub(super) ez_raw: f64,
    pub(super) ez_pred: f64,
    pub(super) rank_sq: f64,
}

pub(super) fn unit_mv_cost(e: &UnitMvEntry, speed_abs: f32) -> f64 {
    let z_w = if speed_abs < 1.0 { 1.0 } else { 0.20 };
    e.lat_vert_sq + z_w * e.ez_pred * e.ez_pred + 0.15 / f64::from(e.votes.max(1)).sqrt()
}

pub(super) static UNIT_MV_VOTES: LazyLock<Mutex<[HashMap<[i32; 3], UnitMvEntry>; 5]>> =
    LazyLock::new(|| Mutex::new(std::array::from_fn(|_| HashMap::new())));
/// Last resolved main camera `(R_view, P, present_index)` for temporal continuity (prevents 1-frame flicker).
pub(super) static LAST_CAMERA: Mutex<Option<(M3, M4, u64)>> = Mutex::new(None);

/// Snapshot of live vehicle poses, tight local boxes, and exact SDK wheel hub positions updated each frame.
pub(super) static POSES_SNAPSHOT: LazyLock<Mutex<[Option<VehiclePose>; 5]>> = LazyLock::new(|| Mutex::new([None; 5]));
pub(super) static BOXES_SNAPSHOT: LazyLock<Mutex<[Option<([f32; 3], [f32; 3])>; 5]>> = LazyLock::new(|| Mutex::new([None; 5]));
fn dist3(a: [f32; 3], b: [f32; 3]) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

pub(super) static WHEELS_SNAPSHOT: LazyLock<Mutex<[Vec<[f32; 3]>; 5]>> =
    LazyLock::new(|| Mutex::new(std::array::from_fn(|_| Vec::new())));

/// Diagnostic counters `(window_start, cam_hits, cam_misses, min_tags, max_tags, min_locked)` logged every 3 s.
pub(super) static DIAG_START: LazyLock<Mutex<(Instant, u32, u32, u32, u32, usize)>> =
    LazyLock::new(|| Mutex::new((Instant::now(), 0, 0, u32::MAX, 0, usize::MAX)));


// ---------------------------------------------------------------------------------------------------------------
// Camera & G-buffer depth capture hooks (pure read/CopyResource only — zero D3D pipeline state mutation mid-frame).

/// Maps a D3D11 depth-stencil texture format to `(typeless_copy_format, float_srv_format)` in the same typeless group
/// so `CopyResource` + pixel-shader `Texture2D<float>` sampling works without binding a DSV to the swapchain.
pub(super) fn depth_srv_formats(src: DXGI_FORMAT) -> Option<(DXGI_FORMAT, DXGI_FORMAT)> {
    match src {
        DXGI_FORMAT_D32_FLOAT_S8X24_UINT | DXGI_FORMAT_R32G8X24_TYPELESS => {
            Some((DXGI_FORMAT_R32G8X24_TYPELESS, DXGI_FORMAT_R32_FLOAT_X8X24_TYPELESS))
        }
        DXGI_FORMAT_D24_UNORM_S8_UINT | DXGI_FORMAT_R24G8_TYPELESS => {
            Some((DXGI_FORMAT_R24G8_TYPELESS, DXGI_FORMAT_R24_UNORM_X8_TYPELESS))
        }
        DXGI_FORMAT_D32_FLOAT | DXGI_FORMAT_R32_TYPELESS => Some((DXGI_FORMAT_R32_TYPELESS, DXGI_FORMAT_R32_FLOAT)),
        DXGI_FORMAT_D16_UNORM | DXGI_FORMAT_R16_TYPELESS => Some((DXGI_FORMAT_R16_TYPELESS, DXGI_FORMAT_R16_UNORM)),
        _ => None,
    }
}

/// Snapshots the just-finished G-buffer depth texture into a typeless SRV texture via pure GPU `CopyResource`
/// (called immediately after `OMSetRenderTargets` unbinds the G-buffer; never mutates D3D pipeline state).
///
/// # Safety
/// Live immediate `context` and `dsv` on the game's render thread.
unsafe fn snapshot_gbuffer_depth(
    context: &ID3D11DeviceContext,
    dsv: &ID3D11DepthStencilView,
    vp_depth: (f32, f32),
    into: &Mutex<Option<SavedDepth>>,
) {
    // SAFETY: live D3D11 context, DSV, and device on the render thread.
    unsafe {
        let Ok(src_tex) = dsv.GetResource().and_then(|r| r.cast::<ID3D11Texture2D>()) else { return };
        let mut src_desc = D3D11_TEXTURE2D_DESC::default();
        src_tex.GetDesc(&mut src_desc);
        if src_desc.Width < 640
            || src_desc.Width <= src_desc.Height
            || src_desc.ArraySize != 1
            || src_desc.SampleDesc.Count != 1
        {
            return;
        }
        let Some((tex_fmt, srv_fmt)) = depth_srv_formats(src_desc.Format) else { return };
        let Ok(device) = context.GetDevice() else { return };
        let mut saved = into.lock().unwrap_or_else(|e| e.into_inner());
        let needs_new = !matches!(
            &*saved,
            Some(s)
                if s.device == device
                    && s.width == src_desc.Width
                    && s.height == src_desc.Height
                    && s.src_format == src_desc.Format.0 as u32
        );
        if needs_new {
            let mut dst_desc = src_desc;
            dst_desc.Format = tex_fmt;
            dst_desc.Usage = D3D11_USAGE_DEFAULT;
            dst_desc.BindFlags = D3D11_BIND_SHADER_RESOURCE.0 as u32;
            dst_desc.CPUAccessFlags = 0;
            dst_desc.MiscFlags = 0;
            let mut copy_tex = None;
            if device.CreateTexture2D(&dst_desc, None, Some(&mut copy_tex)).is_err() {
                return;
            }
            let Some(copy_tex) = copy_tex else { return };
            let srv_desc = D3D11_SHADER_RESOURCE_VIEW_DESC {
                Format: srv_fmt,
                ViewDimension: D3D11_SRV_DIMENSION_TEXTURE2D,
                Anonymous: D3D11_SHADER_RESOURCE_VIEW_DESC_0 {
                    Texture2D: D3D11_TEX2D_SRV { MostDetailedMip: 0, MipLevels: 1 },
                },
            };
            let mut copy_srv = None;
            if device.CreateShaderResourceView(&copy_tex, Some(&srv_desc), Some(&mut copy_srv)).is_err() {
                return;
            }
            let Some(copy_srv) = copy_srv else { return };
            *saved = Some(SavedDepth {
                device,
                width: src_desc.Width,
                height: src_desc.Height,
                src_format: src_desc.Format.0 as u32,
                min_depth: vp_depth.0,
                max_depth: vp_depth.1,
                texture: copy_tex,
                srv: copy_srv,
                captured_present: 0,
                copies_this_frame: 0,
            });
        }
        if let Some(s) = saved.as_mut() {
            context.CopyResource(&s.texture, &src_tex);
            if crate::depth_probe::taking() && std::ptr::eq(into, &SAVED_DEPTH) {
                crate::depth_probe::on_copy(context, &src_tex, vp_depth);
            }
            s.min_depth = vp_depth.0;
            s.max_depth = vp_depth.1;
            let target_present = PRESENTS.load(Ordering::Relaxed) + 1;
            if s.captured_present != target_present {
                s.captured_present = target_present;
                s.copies_this_frame = 1;
            } else {
                s.copies_this_frame += 1;
            }
        }
    }
}

fn albedo_srv_formats(src: DXGI_FORMAT) -> Option<(DXGI_FORMAT, DXGI_FORMAT, bool)> {
    match src {
        DXGI_FORMAT_R16G16B16A16_FLOAT | DXGI_FORMAT_R16G16B16A16_TYPELESS => {
            Some((DXGI_FORMAT_R16G16B16A16_TYPELESS, DXGI_FORMAT_R16G16B16A16_FLOAT, true))
        }
        DXGI_FORMAT_R8G8B8A8_UNORM | DXGI_FORMAT_R8G8B8A8_UNORM_SRGB | DXGI_FORMAT_R8G8B8A8_TYPELESS => {
            Some((DXGI_FORMAT_R8G8B8A8_TYPELESS, DXGI_FORMAT_R8G8B8A8_UNORM, false))
        }
        DXGI_FORMAT_B8G8R8A8_UNORM | DXGI_FORMAT_B8G8R8A8_UNORM_SRGB | DXGI_FORMAT_B8G8R8A8_TYPELESS => {
            Some((DXGI_FORMAT_B8G8R8A8_TYPELESS, DXGI_FORMAT_B8G8R8A8_UNORM, false))
        }
        _ => None,
    }
}

fn f16_to_f32(h: u16) -> f32 {
    let sign = ((h >> 15) as u32) << 31;
    let exp = ((h >> 10) & 0x1F) as i32;
    let mant = (h & 0x03FF) as u32;
    let bits = if exp == 0 {
        if mant == 0 {
            sign
        } else {
            let mut m = mant;
            let mut e = -14i32;
            while (m & 0x0400) == 0 {
                m <<= 1;
                e -= 1;
            }
            sign | (((e + 127) as u32) << 23) | ((m & 0x03FF) << 13)
        }
    } else if exp == 31 {
        sign | (0xFF << 23) | (mant << 13)
    } else {
        sign | (((exp - 15 + 127) as u32) << 23) | (mant << 13)
    };
    f32::from_bits(bits)
}

/// One-time tiny center-screen probe across G-buffer RTs (`RT0..RT3`):
/// In Prism3D DX11 (`ETS2/ATS 1.50+`), `RT0` = World Normals (`RGBA16F`), `RT1` = Specular/Gloss (`RGBA16F`),
/// `RT2` = Linear HDR Pre-Tonemap Scene (`RGBA16F` — retains full 10-bit float color ratios even at 0.004 midnight!),
/// and `RT3` = Packed `RGBA16_UINT`. Picks `RT2` (HDR color) instead of grayscale `RT1` specular, and logs `RT2`/`RT3`!
///
/// # Safety
/// Live immediate `context` and G-buffer `rtvs` right after G-buffer unbind on the render thread.
unsafe fn probe_gbuffer_albedo_slot(context: &ID3D11DeviceContext, rtvs: &[Option<ID3D11RenderTargetView>; 4]) {
    use windows::Win32::Graphics::Direct3D11::D3D11_BOX;
    // SAFETY: live D3D11 device & immediate context on the render thread.
    unsafe {
        let Ok(device) = context.GetDevice() else { return };
        let mut summary = String::new();
        let mut float_slots = Vec::new();
        for (idx, rtv_opt) in rtvs.iter().enumerate() {
            let Some(rtv) = rtv_opt else { continue };
            let Ok(tex) = rtv.GetResource().and_then(|r| r.cast::<ID3D11Texture2D>()) else { continue };
            let mut desc = D3D11_TEXTURE2D_DESC::default();
            tex.GetDesc(&mut desc);
            if desc.Width < 640 || desc.Height < 360 || desc.SampleDesc.Count != 1 {
                continue;
            }
            if desc.Format == DXGI_FORMAT_R16G16B16A16_UINT {
                let mut stg = None;
                if device
                    .CreateTexture2D(
                        &D3D11_TEXTURE2D_DESC {
                            Width: 4,
                            Height: 1,
                            MipLevels: 1,
                            ArraySize: 1,
                            Format: DXGI_FORMAT_R16G16B16A16_UINT,
                            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                            Usage: D3D11_USAGE_STAGING,
                            BindFlags: 0,
                            CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
                            ..Default::default()
                        },
                        None,
                        Some(&mut stg),
                    )
                    .is_ok()
                    && let Some(stg) = stg
                {
                    let pts = [
                        (desc.Width / 2, desc.Height / 2),
                        (desc.Width / 3, desc.Height / 2),
                        (desc.Width * 2 / 3, desc.Height / 2),
                        (desc.Width / 2, desc.Height * 3 / 4),
                    ];
                    for (k, (px, py)) in pts.iter().enumerate() {
                        let b = D3D11_BOX { left: *px, top: *py, front: 0, right: *px + 1, bottom: *py + 1, back: 1 };
                        context.CopySubresourceRegion(&stg, 0, k as u32, 0, 0, &tex, 0, Some(&b));
                    }
                    let mut rm = D3D11_MAPPED_SUBRESOURCE::default();
                    if context.Map(&stg, 0, D3D11_MAP_READ, 0, Some(&mut rm)).is_ok() {
                        let p = rm.pData as *const u16;
                        use std::fmt::Write;
                        let _ = write!(summary, "RT{idx}(UINT): ");
                        for k in 0..4 {
                            let (a, b, c, d) = (*p.add(k * 4), *p.add(k * 4 + 1), *p.add(k * 4 + 2), *p.add(k * 4 + 3));
                            let _ = write!(summary, "[{a:04x},{b:04x},{c:04x},{d:04x}] ");
                        }
                        context.Unmap(&stg, 0);
                    }
                }
                continue;
            }
            if desc.Format != DXGI_FORMAT_R16G16B16A16_FLOAT {
                continue;
            }
            float_slots.push(idx);
            let mut stg = None;
            if device
                .CreateTexture2D(
                    &D3D11_TEXTURE2D_DESC {
                        Width: 4,
                        Height: 1,
                        MipLevels: 1,
                        ArraySize: 1,
                        Format: DXGI_FORMAT_R16G16B16A16_FLOAT,
                        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                        Usage: D3D11_USAGE_STAGING,
                        BindFlags: 0,
                        CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
                        ..Default::default()
                    },
                    None,
                    Some(&mut stg),
                )
                .is_ok()
                && let Some(stg) = stg
            {
                let pts = [
                    (desc.Width / 2, desc.Height / 2),
                    (desc.Width / 3, desc.Height / 2),
                    (desc.Width * 2 / 3, desc.Height / 2),
                    (desc.Width / 2, desc.Height * 3 / 4),
                ];
                for (k, (px, py)) in pts.iter().enumerate() {
                    let b = D3D11_BOX { left: *px, top: *py, front: 0, right: *px + 1, bottom: *py + 1, back: 1 };
                    context.CopySubresourceRegion(&stg, 0, k as u32, 0, 0, &tex, 0, Some(&b));
                }
                let mut rm = D3D11_MAPPED_SUBRESOURCE::default();
                if context.Map(&stg, 0, D3D11_MAP_READ, 0, Some(&mut rm)).is_ok() {
                    let p = rm.pData as *const u16;
                    use std::fmt::Write;
                    let _ = write!(summary, "RT{idx}(F16): ");
                    for k in 0..4 {
                        let r = f16_to_f32(*p.add(k * 4));
                        let g = f16_to_f32(*p.add(k * 4 + 1));
                        let b = f16_to_f32(*p.add(k * 4 + 2));
                        let a = f16_to_f32(*p.add(k * 4 + 3));
                        let _ = write!(summary, "({r:.4},{g:.4},{b:.4},{a:.2}) ");
                    }
                    context.Unmap(&stg, 0);
                }
            }
        }
        // In ETS2/ATS 1.50+ (RT0=Normals, RT1=Specular+Shininess, RT2=Linear Diffuse Albedo), lock onto RT2!
        let chosen = if float_slots.contains(&2) { 2 } else { *float_slots.last().unwrap_or(&0) };
        ALBEDO_SLOT.store(chosen, Ordering::Release);
        log!("flashlight: G-buffer HDR color probe -> picked RT{chosen} | {summary}");
        if let Some(rtv) = &rtvs[chosen] {
            snapshot_gbuffer_rt(context, rtv, &SAVED_ALBEDO);
        }
        if chosen == 2 {
            if let Some(rtv) = &rtvs[0] {
                snapshot_gbuffer_rt(context, rtv, &SAVED_GBUF_NORMAL);
            }
            if let Some(rtv) = &rtvs[1] {
                snapshot_gbuffer_rt(context, rtv, &SAVED_GBUF_SPEC);
            }
        }
    }
}

/// Snapshots a main G-buffer render target (`RT0` normals, `RT1` specular/shininess, or `RT2` diffuse albedo) via
/// pure GPU `CopyResource` while the flashlight is active, giving full PBR material & clearcoat lighting at night.
///
/// # Safety
/// Live immediate `context` and `rtv` on the game's render thread.
unsafe fn snapshot_gbuffer_rt(
    context: &ID3D11DeviceContext,
    rtv: &ID3D11RenderTargetView,
    slot: &Mutex<Option<SavedAlbedo>>,
) {
    // SAFETY: live D3D11 context, RTV, and device on the render thread.
    unsafe {
        let Ok(src_tex) = rtv.GetResource().and_then(|r| r.cast::<ID3D11Texture2D>()) else { return };
        let mut src_desc = D3D11_TEXTURE2D_DESC::default();
        src_tex.GetDesc(&mut src_desc);
        if src_desc.Width < 640
            || src_desc.Width <= src_desc.Height
            || src_desc.ArraySize != 1
            || src_desc.SampleDesc.Count != 1
        {
            return;
        }
        let Some((tex_fmt, srv_fmt, is_linear)) = albedo_srv_formats(src_desc.Format) else { return };
        let Ok(device) = context.GetDevice() else { return };
        let mut saved = slot.lock().unwrap_or_else(|e| e.into_inner());
        let needs_new = !matches!(
            &*saved,
            Some(s)
                if s.device == device
                    && s.width == src_desc.Width
                    && s.height == src_desc.Height
                    && s.src_format == src_desc.Format.0 as u32
        );
        if needs_new {
            let mut dst_desc = src_desc;
            dst_desc.Format = tex_fmt;
            dst_desc.Usage = D3D11_USAGE_DEFAULT;
            dst_desc.BindFlags = D3D11_BIND_SHADER_RESOURCE.0 as u32;
            dst_desc.CPUAccessFlags = 0;
            dst_desc.MiscFlags = 0;
            let mut copy_tex = None;
            if device.CreateTexture2D(&dst_desc, None, Some(&mut copy_tex)).is_err() {
                return;
            }
            let Some(copy_tex) = copy_tex else { return };
            let srv_desc = D3D11_SHADER_RESOURCE_VIEW_DESC {
                Format: srv_fmt,
                ViewDimension: D3D11_SRV_DIMENSION_TEXTURE2D,
                Anonymous: D3D11_SHADER_RESOURCE_VIEW_DESC_0 {
                    Texture2D: D3D11_TEX2D_SRV { MostDetailedMip: 0, MipLevels: 1 },
                },
            };
            let mut copy_srv = None;
            if device.CreateShaderResourceView(&copy_tex, Some(&srv_desc), Some(&mut copy_srv)).is_err() {
                return;
            }
            let Some(copy_srv) = copy_srv else { return };
            *saved = Some(SavedAlbedo {
                device,
                width: src_desc.Width,
                height: src_desc.Height,
                src_format: src_desc.Format.0 as u32,
                is_linear,
                texture: copy_tex,
                srv: copy_srv,
                captured_present: 0,
            });
        }
        if let Some(s) = saved.as_mut() {
            context.CopyResource(&s.texture, &src_tex);
            s.captured_present = PRESENTS.load(Ordering::Relaxed) + 1;
        }
    }
}

/// `OMSetRenderTargets*` (before original): tracks the main 3D G-buffer pass and queues its depth texture for copy.
///
/// # Safety
/// The game's live context and arguments: `count` views, each live or null; `depth` live or null.
pub unsafe fn on_set_render_targets(context: *mut c_void, count: u32, views: *const *mut c_void, depth: *mut c_void) {
    if IN_DRAW.load(Ordering::Relaxed) || crate::dirt_render::in_draw() {
        return;
    }
    crate::game_menu::on_targets(count, !depth.is_null());
    crate::dirt_render::set_current_piece(None);
    let was_gbuffer = IN_MAIN_GBUFFER.swap(false, Ordering::Relaxed);
    let had_its_targets = PASS_IS_GBUFFER.swap(false, Ordering::Relaxed);
    let pass_blocks = PASS_WORLD_BLOCKS.swap(0, Ordering::Relaxed);
    *PENDING_BLOCK.lock().unwrap_or_else(|e| e.into_inner()) = None;
    HAS_PENDING_BLOCK.store(false, Ordering::Relaxed);
    let prev_dsv = if was_gbuffer { ACTIVE_GBUFFER_DSV.lock().unwrap_or_else(|e| e.into_inner()).0.take() } else { None };
    let prev_rts = if was_gbuffer {
        std::mem::replace(&mut ACTIVE_GBUFFER_RTS.lock().unwrap_or_else(|e| e.into_inner()).0, [None, None, None])
    } else {
        [None, None, None]
    };
    let prev_probe = if was_gbuffer {
        std::mem::replace(&mut ACTIVE_GBUFFER_PROBE.lock().unwrap_or_else(|e| e.into_inner()).0, [None, None, None, None])
    } else {
        [None, None, None, None]
    };
    if crate::depth_probe::taking() {
        crate::depth_probe::on_targets(was_gbuffer, count, depth as usize);
    }
    let pass_vp = *PASS_VIEWPORT_DEPTH.lock().unwrap_or_else(|e| e.into_inner());

    if !ACTIVE.load(Ordering::Relaxed) {
        return;
    }

    // SAFETY: live immediate context on the game's render thread.
    unsafe {
        let Some(context) = ID3D11DeviceContext::from_raw_borrowed(&context) else { return };
        if context.GetType() != D3D11_DEVICE_CONTEXT_IMMEDIATE {
            return;
        }
        if was_gbuffer
            && pass_blocks >= 3
            && let Some(vp) = pass_vp
            && let Some(prev) = prev_dsv
        {
            *PENDING_VIEWPORT_DEPTH.lock().unwrap_or_else(|e| e.into_inner()) = vp;
            PENDING_DEPTH_COPY.lock().unwrap_or_else(|e| e.into_inner()).0 = Some(prev);
            PENDING_IS_GBUFFER.store(had_its_targets, Ordering::Relaxed);
            if prev_rts.iter().any(Option::is_some) {
                PENDING_GBUFFER_RTS.lock().unwrap_or_else(|e| e.into_inner()).0 = prev_rts;
            }
            if prev_probe.iter().any(Option::is_some) {
                PENDING_ALBEDO_PROBE.lock().unwrap_or_else(|e| e.into_inner()).0 = prev_probe;
            }
        }
        if views.is_null() || count == 0 || count > 8 || depth.is_null() {
            return;
        }
        let depth_res_raw = ID3D11DepthStencilView::from_raw_borrowed(&depth)
            .and_then(|d| d.GetResource().ok())
            .map_or(depth as usize, |r| r.as_raw() as usize);
        let same_main_dsv = MAIN_GBUFFER_DSV_RAW.load(Ordering::Relaxed) == depth_res_raw && depth_res_raw != 0;
        if count < GBUFFER_TARGETS && !same_main_dsv {
            return;
        }
        let Some(view) = ID3D11RenderTargetView::from_raw_borrowed(&*views) else { return };
        let Ok(texture) = view.GetResource().and_then(|r| r.cast::<ID3D11Texture2D>()) else { return };
        let mut desc = D3D11_TEXTURE2D_DESC::default();
        texture.GetDesc(&mut desc);
        if desc.Width >= 640 && desc.Width > desc.Height && desc.ArraySize == 1 {
            IN_MAIN_GBUFFER.store(true, Ordering::Relaxed);
            *PASS_VIEWPORT_DEPTH.lock().unwrap_or_else(|e| e.into_inner()) = None;
            if count >= GBUFFER_TARGETS {
                PASS_IS_GBUFFER.store(true, Ordering::Relaxed);
                MAIN_GBUFFER_DSV_RAW.store(depth_res_raw, Ordering::Relaxed);
                // Refresh live SDK poses ONCE right before this frame's G-buffer draws run so moving vehicles
                // don't suffer a stale 1-frame lag from the previous `Present`.
                if !GBUFFER_POSES_REFRESHED.swap(true, Ordering::AcqRel) {
                    refresh_live_poses_for_gbuffer();
                }
                if !GBUFFER_CAM_FROZEN.load(Ordering::Acquire)
                    && let Some(c) = crate::camera::position()
                {
                    *CAM_AT_GBUFFER.lock().unwrap_or_else(|e| e.into_inner()) =
                        Some([f64::from(c[0]), f64::from(c[1]), f64::from(c[2])]);
                }
                // Capture the G-buffer's normal/specular/albedo RTs only while the flashlight is active (zero cost otherwise).
                if crate::flashlight_mode::wants_gbuffer() {
                    let locked_slot = ALBEDO_SLOT.load(Ordering::Acquire);
                    if locked_slot < (count as usize).min(4) {
                        let grab = |idx: usize| -> Option<ID3D11RenderTargetView> {
                            if idx >= (count as usize).min(4) {
                                return None;
                            }
                            let raw_rt = *views.add(idx);
                            if raw_rt.is_null() {
                                return None;
                            }
                            ID3D11RenderTargetView::from_raw_borrowed(&raw_rt).map(|r| r.clone())
                        };
                        let rts = if locked_slot == 2 {
                            [grab(0), grab(1), grab(2)]
                        } else {
                            [None, None, grab(locked_slot)]
                        };
                        ACTIVE_GBUFFER_RTS.lock().unwrap_or_else(|e| e.into_inner()).0 = rts;
                    } else {
                        let mut srgb_pick: Option<usize> = None;
                        let mut probe_rts: [Option<ID3D11RenderTargetView>; 4] = [None, None, None, None];
                        let log_rts = !ALBEDO_LOGGED.swap(true, Ordering::Relaxed);
                        let mut log_summary = String::new();
                        for i in 0..(count as usize).min(4) {
                            let raw_rt = *views.add(i);
                            if raw_rt.is_null() {
                                continue;
                            }
                            let Some(rtv) = ID3D11RenderTargetView::from_raw_borrowed(&raw_rt) else { continue };
                            let Ok(rt_tex) = rtv.GetResource().and_then(|r| r.cast::<ID3D11Texture2D>()) else { continue };
                            let mut rdesc = D3D11_TEXTURE2D_DESC::default();
                            rt_tex.GetDesc(&mut rdesc);
                            let mut vdesc = windows::Win32::Graphics::Direct3D11::D3D11_RENDER_TARGET_VIEW_DESC::default();
                            rtv.GetDesc(&mut vdesc);
                            if log_rts {
                                use std::fmt::Write;
                                let _ = write!(
                                    log_summary,
                                    "RT{i}={}x{} tex={:?} rtv={:?}; ",
                                    rdesc.Width, rdesc.Height, rdesc.Format, vdesc.Format
                                );
                            }
                            if rdesc.Width == desc.Width && rdesc.Height == desc.Height {
                                let is_srgb = matches!(
                                    vdesc.Format,
                                    DXGI_FORMAT_R8G8B8A8_UNORM_SRGB | DXGI_FORMAT_B8G8R8A8_UNORM_SRGB
                                ) || matches!(
                                    rdesc.Format,
                                    DXGI_FORMAT_R8G8B8A8_UNORM_SRGB | DXGI_FORMAT_B8G8R8A8_UNORM_SRGB
                                );
                                if is_srgb && srgb_pick.is_none() {
                                    srgb_pick = Some(i);
                                }
                                if albedo_srv_formats(rdesc.Format).is_some()
                                    || rdesc.Format == DXGI_FORMAT_R16G16B16A16_UINT
                                {
                                    probe_rts[i] = Some(rtv.clone());
                                }
                            }
                        }
                        if log_rts {
                            log!("flashlight: G-buffer targets ({count}): {log_summary}");
                        }
                        if let Some(slot) = srgb_pick {
                            ALBEDO_SLOT.store(slot, Ordering::Release);
                            ACTIVE_GBUFFER_RTS.lock().unwrap_or_else(|e| e.into_inner()).0 =
                                [None, None, probe_rts[slot].clone()];
                        } else if probe_rts.iter().any(Option::is_some) {
                            ACTIVE_GBUFFER_PROBE.lock().unwrap_or_else(|e| e.into_inner()).0 = probe_rts;
                        }
                    }
                }
            }
            if let Some(dsv) = ID3D11DepthStencilView::from_raw_borrowed(&depth) {
                ACTIVE_GBUFFER_DSV.lock().unwrap_or_else(|e| e.into_inner()).0 = Some(dsv.clone());
            }
            crate::dirt_render::begin_gbuffer_pass(context, desc.Width, desc.Height);
        }
    }
}

/// `OMSetRenderTargets*` (immediately after original): executes any queued G-buffer depth copy now that the G-buffer
/// render targets have been unbound. Pure `CopyResource` only — zero D3D pipeline state mutation.
///
/// # Safety
/// The game's live context on the render thread.
pub unsafe fn after_set_render_targets(context: *mut c_void) {
    if IN_DRAW.load(Ordering::Relaxed) || crate::dirt_render::in_draw() {
        return;
    }
    let prev_depth = PENDING_DEPTH_COPY.lock().unwrap_or_else(|e| e.into_inner()).0.take();
    let prev_rts =
        std::mem::replace(&mut PENDING_GBUFFER_RTS.lock().unwrap_or_else(|e| e.into_inner()).0, [None, None, None]);
    let prev_probe =
        std::mem::replace(&mut PENDING_ALBEDO_PROBE.lock().unwrap_or_else(|e| e.into_inner()).0, [None, None, None, None]);
    let has_rts = prev_rts.iter().any(Option::is_some);
    let has_probe = prev_probe.iter().any(Option::is_some);
    if prev_depth.is_none() && !has_rts && !has_probe {
        return;
    }
    let vp_depth = *PENDING_VIEWPORT_DEPTH.lock().unwrap_or_else(|e| e.into_inner());
    // SAFETY: live immediate context on the game's render thread.
    unsafe {
        let Some(context) = ID3D11DeviceContext::from_raw_borrowed(&context) else { return };
        if context.GetType() != D3D11_DEVICE_CONTEXT_IMMEDIATE {
            return;
        }
        if let Some(prev) = prev_depth {
            snapshot_gbuffer_depth(context, &prev, vp_depth, &SAVED_DEPTH);
            if PENDING_IS_GBUFFER.load(Ordering::Relaxed) && (crate::cab_light::is_on() || crate::cab_depth::wanted()) {
                snapshot_gbuffer_depth(context, &prev, vp_depth, &SAVED_CAB_DEPTH);
            }
        }
        if has_probe && ALBEDO_SLOT.load(Ordering::Acquire) == usize::MAX {
            probe_gbuffer_albedo_slot(context, &prev_probe);
        } else if has_rts {
            if let Some(rtv) = &prev_rts[0] {
                snapshot_gbuffer_rt(context, rtv, &SAVED_GBUF_NORMAL);
            }
            if let Some(rtv) = &prev_rts[1] {
                snapshot_gbuffer_rt(context, rtv, &SAVED_GBUF_SPEC);
            }
            if let Some(rtv) = &prev_rts[2] {
                snapshot_gbuffer_rt(context, rtv, &SAVED_ALBEDO);
            }
        }
    }
}

/// `VSSetConstantBuffers1`: votes for the main camera `(R_view, P)` and locks each vehicle unit's GPU `MV`.
///
/// # Safety
/// The game's live context and arguments: `count` buffers, and as many firsts and counts if not null.
/// Fast atomic pre-check for `VSSetConstantBuffers*` hooks.
#[inline]
pub fn wants_vs_cb() -> bool {
    ACTIVE.load(Ordering::Relaxed)
        && NEEDS_VS_CB.load(Ordering::Relaxed)
        && IN_MAIN_GBUFFER.load(Ordering::Relaxed)
}

/// Whether the main pass's draws are only counted: in the cab, for the depth of what's drawn there (`cab_depth`, the
/// ceiling light), with no block read. (Counted only with the blocks read, the depth was never kept inside the cab:
/// owner's test, 2026-12-22, "no panel behind it".)
#[inline]
pub fn wants_pass_count() -> bool {
    ACTIVE.load(Ordering::Relaxed)
        && IN_MAIN_GBUFFER.load(Ordering::Relaxed)
        && !NEEDS_VS_CB.load(Ordering::Relaxed)
        && (crate::cab_depth::wanted() || crate::cab_light::is_on())
}

/// The world's depth range, not the sky's or the interior's narrow ones.
fn is_world_range(min: f32, max: f32) -> bool {
    max - min >= 0.25
}

/// A draw's block set in the main pass while [`wants_pass_count`]: counted, and the world's depth range taken from
/// the first draw that has it.
///
/// # Safety
/// The game's live context, on its render thread.
pub unsafe fn count_pass_draw(context: *mut c_void, start: u32, count: u32) {
    if start != 0 || count == 0 {
        return;
    }
    PASS_WORLD_BLOCKS.fetch_add(1, Ordering::Relaxed);
    if crate::depth_probe::taking() {
        // SAFETY: live context (the caller's contract).
        if let Some(context) = unsafe { ID3D11DeviceContext::from_raw_borrowed(&context) } {
            // SAFETY: as above.
            unsafe { crate::depth_probe::on_draw(context) };
        }
    }
    let mut range = PASS_VIEWPORT_DEPTH.lock().unwrap_or_else(|e| e.into_inner());
    if range.is_some() {
        return;
    }
    // SAFETY: live context (the caller's contract); a read-only query.
    unsafe {
        let Some(context) = ID3D11DeviceContext::from_raw_borrowed(&context) else { return };
        if context.GetType() != D3D11_DEVICE_CONTEXT_IMMEDIATE {
            return;
        }
        let mut n = 1u32;
        let mut vp = D3D11_VIEWPORT::default();
        context.RSGetViewports(&mut n, Some(&mut vp));
        if n >= 1 && is_world_range(vp.MinDepth, vp.MaxDepth) {
            *range = Some((vp.MinDepth, vp.MaxDepth));
        }
    }
}

/// Whether exterior 3D scene capture (`VSSetConstantBuffers1` / dirt tagging) is active this frame.
#[inline]
pub fn needs_vs_cb() -> bool {
    NEEDS_VS_CB.load(Ordering::Relaxed)
}

pub unsafe fn on_vs_constant_buffers1(
    context: *mut c_void,
    start: u32,
    count: u32,
    buffers: *const *mut c_void,
    firsts: *const u32,
    counts: *const u32,
) {
    if !ACTIVE.load(Ordering::Relaxed)
        || !NEEDS_VS_CB.load(Ordering::Relaxed)
        || !IN_MAIN_GBUFFER.load(Ordering::Relaxed)
    {
        return;
    }
    if start != 0 || count == 0 || buffers.is_null() {
        // The piece bound stays the previous draw's for whatever this sets up (the probes count it).
        if crate::dirt_trace::enabled() {
            crate::dirt_trace::on_ignored_read(&format!("b{start}"));
        }
        return;
    }
    // SAFETY: the game's first buffer and its range (the caller's contract).
    let (raw, first, constants) = unsafe {
        (*buffers, if firsts.is_null() { 0 } else { *firsts }, if counts.is_null() { 0 } else { *counts })
    };
    if raw.is_null() || (constants > 0 && constants < 8) {
        if crate::dirt_trace::enabled() {
            crate::dirt_trace::on_ignored_read("curta");
        }
        crate::dirt_render::set_current_piece(None);
        *PENDING_BLOCK.lock().unwrap_or_else(|e| e.into_inner()) = None;
        HAS_PENDING_BLOCK.store(false, Ordering::Relaxed);
        return;
    }
    // Read at its draw, which says what mesh it is (`before_draw`).
    crate::dirt_render::set_current_piece(None);
    *PENDING_BLOCK.lock().unwrap_or_else(|e| e.into_inner()) = Some((raw as usize, first));
    HAS_PENDING_BLOCK.store(true, Ordering::Relaxed);
}

/// The block bound last in the main pass and not read yet: its buffer (the game keeps it bound, so alive, until the
/// next one is) and its first constant.
static PENDING_BLOCK: Mutex<Option<(usize, u32)>> = Mutex::new(None);
static HAS_PENDING_BLOCK: AtomicBool = AtomicBool::new(false);

/// What's known of the meshes drawn in the main pass: whose they are changes seldom, so the world's aren't told again at
/// every draw (~0.65 us each, 1200 a frame).
#[derive(Default)]
struct Meshes(HashMap<u64, Mesh>);

#[derive(Clone, Copy, Default)]
struct Mesh {
    /// The frames in a row it was read and wasn't of the units, nor by them.
    away: u8,
    /// The frame it was last read in.
    read: u64,
    /// Always read until this frame: it was the units'.
    ours_until: u64,
}

impl Meshes {
    /// Frames in a row a mesh must be the world's before it's read less.
    const SURE: u8 = 3;
    /// Then it's read again this often (frames), each mesh on its own turn.
    const AGAIN: u64 = 24;
    /// How long a mesh of the units' is read at every draw after it last was (frames).
    const OURS: u64 = 1200;
    const MOST: usize = 20_000;

    fn key(count: u32, start: u32, base: i32) -> u64 {
        (u64::from(count) << 40) ^ (u64::from(start) << 16) ^ u64::from(base as u32).wrapping_mul(0x9E37_79B9_7F4A_7C15)
    }

    /// Whether this draw's block may be left unread.
    fn known_away(&self, key: u64, frame: u64) -> bool {
        self.0.get(&key).is_some_and(|m| {
            m.away >= Self::SURE && frame >= m.ours_until && frame.saturating_sub(m.read) < Self::AGAIN + key % 8
        })
    }

    /// The mesh was read: the units' (or by them), or the world's.
    fn learn(&mut self, key: u64, frame: u64, ours: bool) {
        if self.0.len() >= Self::MOST && !self.0.contains_key(&key) {
            self.0.clear();
        }
        let m = self.0.entry(key).or_default();
        if ours {
            *m = Mesh { away: 0, read: frame, ours_until: frame + Self::OURS };
        } else if m.read != frame {
            m.away = m.away.saturating_add(1);
            m.read = frame;
        }
    }
}

static MESHES: LazyLock<Mutex<Meshes>> = LazyLock::new(|| Mutex::new(Meshes::default()));

/// The frame's first blocks are read whatever they are: the camera is told from them.
const ALWAYS_READ: u32 = 64;

/// Whether a draw has a block waiting to be read (`before_draw`).
#[inline]
pub fn block_waiting() -> bool {
    HAS_PENDING_BLOCK.load(Ordering::Relaxed)
}

/// An indexed draw of the main pass, before it's made: its block is read and told whose piece it is, unless its mesh is
/// known to be the world's.
///
/// # Safety
/// The game's live context, inside its draw call.
pub unsafe fn before_draw(context: *mut c_void, count: u32, start: u32, base: i32) {
    use crate::dirt_cost::{Step, step};
    if !wants_vs_cb() {
        return;
    }
    let Some((raw, first)) = *PENDING_BLOCK.lock().unwrap_or_else(|e| e.into_inner()) else { return };
    let raw = raw as *mut c_void;
    let key = Meshes::key(count, start, base);
    let frame = PRESENTS.load(Ordering::Relaxed);
    let camera_known = FRAME_VIEW_ROT.lock().unwrap_or_else(|e| e.into_inner()).is_some();
    // The pass's second block tells its depth range (`match_block`): the first ones of every pass are read.
    if camera_known
        && PASS_WORLD_BLOCKS.load(Ordering::Relaxed) >= 2
        && READS.load(Ordering::Relaxed) >= ALWAYS_READ
        && !crate::dirt::show_pieces()
        && MESHES.lock().unwrap_or_else(|e| e.into_inner()).known_away(key, frame)
    {
        // Counted still: the pass is told by how many of the world's it has. The block waits for the next draw.
        PASS_WORLD_BLOCKS.fetch_add(1, Ordering::Relaxed);
        return;
    }
    *PENDING_BLOCK.lock().unwrap_or_else(|e| e.into_inner()) = None;
    HAS_PENDING_BLOCK.store(false, Ordering::Relaxed);
    let trace = crate::dirt_trace::enabled();
    if trace {
        crate::dirt_trace::on_read();
    }
    let cap = if crate::dirt::shows_to_draws() || crate::dirt::show_pieces() {
        MAX_READS
    } else {
        MAX_READS_LIGHT
    };
    if READS.fetch_add(1, Ordering::Relaxed) >= cap {
        if trace {
            crate::dirt_trace::on_read_cap();
        }
        crate::dirt_render::set_current_piece(None);
        return;
    }
    // SAFETY: live context and buffer, bound range >= 8 constants (32 floats).
    let numbers = unsafe {
        let Some(ctx_ref) = ID3D11DeviceContext::from_raw_borrowed(&context) else { return };
        if ctx_ref.GetType() != D3D11_DEVICE_CONTEXT_IMMEDIATE {
            return;
        }
        let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
        let opened = step(Step::Map, || {
            crate::d3d::call_real_map(context, raw, 0, D3D11_MAP_WRITE_NO_OVERWRITE, 0, &mut mapped)
        });
        if opened.is_err() {
            crate::dirt_render::set_current_piece(None);
            return;
        }
        let mut numbers = [0f32; 32];
        step(Step::Copy, || {
            let from = (mapped.pData as *const f32).add(first as usize * 4);
            std::ptr::copy_nonoverlapping(from, numbers.as_mut_ptr(), 32);
        });
        step(Step::Unmap, || crate::d3d::call_real_unmap(context, raw, 0));
        numbers
    };
    // SAFETY: the game's live context (the caller's contract).
    let ours = step(Step::Match, || unsafe { match_block(context, &numbers) });
    crate::dirt_cost::read_one(crate::dirt_render::has_active_piece(), ours);
    // Only learnt as the world's with this frame's camera known: without it the truck's own look far too.
    let camera_known = FRAME_VIEW_ROT.lock().unwrap_or_else(|e| e.into_inner()).is_some();
    if ours || camera_known {
        MESHES.lock().unwrap_or_else(|e| e.into_inner()).learn(key, frame, ours);
    }
}

/// What a draw's block (its first 32 numbers) says: the camera's votes, the units' matrices, and whose piece it is.
/// Whether it's of the units, or by them.
///
/// # Safety
/// The game's live immediate context, or null (then the pass's viewport isn't read).
unsafe fn match_block(context: *mut c_void, numbers: &[f32; 32]) -> bool {
    let Some((rot, proj, is_unit_scale)) = extract_view_and_proj(numbers) else {
        if crate::dirt::show_pieces() {
            let lens: [f32; 3] = std::array::from_fn(|c| {
                (numbers[c] * numbers[c] + numbers[4 + c] * numbers[4 + c] + numbers[8 + c] * numbers[8 + c]).sqrt()
            });
            note_truck_miss(
                [numbers[3], numbers[7], numbers[11]],
                &format!("matriz recusada (escalas {:.1} {:.1} {:.1}, linha4 {:.1?})", lens[0], lens[1], lens[2], &numbers[12..16]),
            );
        }
        crate::dirt_render::set_current_piece(None);
        // A scaled piece (a mod's mudguards and tyres, owner's video 2026-12-04) is refused here but its material may
        // still tag it: by its pivot, as any other unmatched draw.
        let near = pivot_near_units([numbers[3], numbers[7], numbers[11]]);
        if crate::dirt_render::wants_material_tags() {
            crate::dirt_render::set_material_near(near);
        }
        return near;
    };
    let block_idx = PASS_WORLD_BLOCKS.fetch_add(1, Ordering::Relaxed);
    if block_idx == 1 {
        // Read the exact viewport `(MinDepth, MaxDepth)` used by the game's 3D G-buffer draws (ETS2 uses `[0.01, 0.90]`).
        // Reject narrow skybox/far-clip viewports (`[0.00, 0.01]`, span < 0.25) so they never corrupt `SAVED_DEPTH`.
        // SAFETY: live immediate context on the render thread; pure read-only query.
        unsafe {
            if let Some(ctx) = ID3D11DeviceContext::from_raw_borrowed(&context) {
                let mut n = 1u32;
                let mut vp = D3D11_VIEWPORT::default();
                ctx.RSGetViewports(&mut n, Some(&mut vp));
                if n >= 1 && is_world_range(vp.MinDepth, vp.MaxDepth) {
                    *PASS_VIEWPORT_DEPTH.lock().unwrap_or_else(|e| e.into_inner()) = Some((vp.MinDepth, vp.MaxDepth));
                }
            }
        }
    }
    let mv = rows(numbers, 0);
    let of_room = is_unit_scale && match_room(&rot, &proj, [mv[0][3], mv[1][3], mv[2][3]]);

    if is_unit_scale && rot[1][1] >= -0.1 {
        let key = rot_key(&rot, 200.0);
        let votes = {
            let mut wv = WORLD_VOTES.lock().unwrap_or_else(|e| e.into_inner());
            let entry = wv.entry(key).or_insert((0, rot, proj));
            entry.0 += 1;
            entry.0
        };
        // Only promote a world candidate into `FRAME_VIEW_ROT` when it has zero camera roll, real consensus,
        // and agrees with the recent camera — allowing faster mouse turns (~25°) once >= 6 world draws agree.
        if votes >= 4 && rot[0][1].abs() < 0.25 {
            let tol = if votes >= 6 { 0.45 } else { 0.18 };
            let close_to_last = LAST_CAMERA
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .is_none_or(|(last_r, _, _)| rot_close(&rot, &last_r, tol));
            if close_to_last {
                let prio = votes.min(200);
                let mut fvr = FRAME_VIEW_ROT.lock().unwrap_or_else(|e| e.into_inner());
                if fvr.is_none_or(|(best, _)| prio >= best) {
                    *fvr = Some((prio, rot));
                }
            }
        }
    }

    let axes_list = if is_unit_scale {
        VEHICLE_AXES.lock().unwrap_or_else(|e| e.into_inner()).clone()
    } else {
        Vec::new()
    };
    if !axes_list.is_empty() {
        let mut seen = Vec::with_capacity(axes_list.len());
        let mut v_votes = VEHICLE_VOTES.lock().unwrap_or_else(|e| e.into_inner());
        for axes in axes_list {
            let cand = mul3(&rot, &axes);
            if cand[1][1] < -0.1 {
                continue;
            }
            let ckey = rot_key(&cand, 100.0);
            if !seen.contains(&ckey) {
                seen.push(ckey);
                v_votes.entry(ckey).or_insert((0, cand, proj)).0 += 1;
            }
        }
    }

    // Freeze ONE consistent main-view camera position for the entire G-buffer pass on `block_idx == 1` of the first
    // main G-buffer pass (after preceding cab mirror passes have finished), instead of re-reading `camera::position()`
    // on every draw — prevents mid-pass camera tearing when the game thread advances while draws are still running!
    let cam_live = if block_idx == 1 && !GBUFFER_CAM_FROZEN.swap(true, Ordering::AcqRel) {
        let fresh = crate::camera::position().map(|c| [f64::from(c[0]), f64::from(c[1]), f64::from(c[2])]);
        if let Some(c) = fresh {
            *CAM_AT_GBUFFER.lock().unwrap_or_else(|e| e.into_inner()) = Some(c);
            Some(c)
        } else {
            *CAM_AT_GBUFFER.lock().unwrap_or_else(|e| e.into_inner())
        }
    } else {
        (*CAM_AT_GBUFFER.lock().unwrap_or_else(|e| e.into_inner()))
            .or_else(|| crate::camera::position().map(|c| [f64::from(c[0]), f64::from(c[1]), f64::from(c[2])]))
    };

    // Match this block directly against each vehicle unit's origin (`MV_trans ≈ R_view * (origin - cam)`)
    // so wheel smoke & dirt lock pixel-perfectly to the GPU's exact `MV` matrix for this frame with zero wobble.
    let mut matched_piece: Option<crate::dirt_render::ActivePiece> = None;
    // At a unit's origin: one of those the frame's camera is locked by.
    let mut at_origin = false;
    // Ver peças: which of the truck's body tests turned this draw down, for the report.
    // Only with Ver peças: writing them for every object of the world took over a third of telling the pieces apart (0.81 to 0.50 ms).
    let telling = crate::dirt::show_pieces();
    let mut miss_u0: Option<String> = None;
    if let Some(cam_approx) = cam_live.map(lag_corrected) {
        let poses = *POSES_SNAPSHOT.lock().unwrap_or_else(|e| e.into_inner());
        let boxes_snap = *BOXES_SNAPSHOT.lock().unwrap_or_else(|e| e.into_inner());
        let wheels_snap = WHEELS_SNAPSHOT.lock().unwrap_or_else(|e| e.into_inner());
        let speed_signed = f32::from_bits(SPEED_MPS.load(Ordering::Relaxed));
        let speed_mps = speed_signed.abs();
        let phase_dt = f32::from_bits(LAST_PHASE_DT.load(Ordering::Relaxed));
        let ez_expected = f64::from(speed_signed * phase_dt);
        // Tight lateral/vertical gates reject offset cab (+1.2 m), wheel-hub (±1.0 m), and fuel-tank (±0.9 m)
        // sub-pivots even at highway speed, while longitudinal error is centered on the phase-predicted position!
        let ex_tol = 0.42 + f64::from((speed_mps * 0.015).min(0.32));
        let ey_tol = 0.50;
        let z_tol = 0.55 + f64::from((speed_mps * 0.10).min(3.0));
        let z_weight = if speed_mps < 1.0 { 1.0 } else { 0.20 };
        let t = [mv[0][3], mv[1][3], mv[2][3]];
        let mut mv_votes = UNIT_MV_VOTES.lock().unwrap_or_else(|e| e.into_inner());
        if is_unit_scale {
            for (u, pose) in poses.iter().enumerate() {
                let Some(pose) = pose else { continue };
                let cand = mul3(&rot, &pose.axes);
                if cand[1][1] < -0.1 {
                    continue;
                }
                let off = [
                    cand[0][0] * t[0] + cand[1][0] * t[1] + cand[2][0] * t[2],
                    cand[0][1] * t[0] + cand[1][1] * t[1] + cand[2][1] * t[2],
                    cand[0][2] * t[0] + cand[1][2] * t[1] + cand[2][2] * t[2],
                ];
                let cam_imp = [
                    pose.origin[0] - f64::from(off[0]),
                    pose.origin[1] - f64::from(off[1]),
                    pose.origin[2] - f64::from(off[2]),
                ];
                let dx = cam_imp[0] - cam_approx[0];
                let dy = cam_imp[1] - cam_approx[1];
                let dz = cam_imp[2] - cam_approx[2];
                let ex = dx * f64::from(pose.axes[0][0])
                    + dy * f64::from(pose.axes[0][1])
                    + dz * f64::from(pose.axes[0][2]);
                let ey = dx * f64::from(pose.axes[1][0])
                    + dy * f64::from(pose.axes[1][1])
                    + dz * f64::from(pose.axes[1][2]);
                let ez_raw = dx * f64::from(pose.axes[2][0])
                    + dy * f64::from(pose.axes[2][1])
                    + dz * f64::from(pose.axes[2][2]);
                let ez_pred = ez_raw - ez_expected;
                let lat_vert_sq = ex * ex + ey * ey;
                let rank_sq = lat_vert_sq + z_weight * ez_pred * ez_pred;
                if ex.abs() < ex_tol
                    && ey.abs() < ey_tol
                    && (ez_pred.abs() < 0.95 || ez_raw.abs() < z_tol)
                    && cand[0][1].abs() < 0.25
                {
                    at_origin = true;
                    let tkey = [
                        (t[0] * 25.0).round() as i32,
                        (t[1] * 25.0).round() as i32,
                        (t[2] * 25.0).round() as i32,
                    ];
                    let entry = mv_votes[u].entry(tkey).or_insert(UnitMvEntry {
                        votes: 0,
                        mv,
                        view_rot: cand,
                        proj,
                        cam_imp,
                        lat_vert_sq,
                        ez_raw,
                        ez_pred,
                        rank_sq,
                    });
                    entry.votes += 1;
                    if rank_sq < entry.rank_sq {
                        entry.mv = mv;
                        entry.view_rot = cand;
                        entry.proj = proj;
                        entry.cam_imp = cam_imp;
                        entry.lat_vert_sq = lat_vert_sq;
                        entry.ez_raw = ez_raw;
                        entry.ez_pred = ez_pred;
                        entry.rank_sq = rank_sq;
                    }
                    let entry_votes = entry.votes;
                    let entry_cost = unit_mv_cost(entry, speed_mps);
                    let entry_cam = entry.cam_imp;
                    // Lock THIS frame's exact `R_view` and GPU-implied camera position from the highest-confidence
                    // chassis-origin cluster: NEVER let a stray 1-vote front-bumper or fifth-wheel sub-pivot freeze
                    // `FRAME_CAM_IMP` for the rest of the frame!
                    if cand[1][1] > 0.05 {
                        let close_to_last = LAST_CAMERA
                            .lock()
                            .unwrap_or_else(|e| e.into_inner())
                            .is_none_or(|(last_r, _, _)| {
                                (0..3)
                                    .map(|r| cand[r][0] * last_r[r][0] + cand[r][1] * last_r[r][1] + cand[r][2] * last_r[r][2])
                                    .fold(1.0f32, f32::min)
                                    > 0.40
                            });
                        let tight_origin = ex.abs() < 0.35 && ey.abs() < 0.35 && ez_pred.abs() < 0.90;
                        if close_to_last || (tight_origin && entry_votes >= 2) {
                            let fvr_prio = 10_000 + entry_votes.min(500);
                            let mut fvr = FRAME_VIEW_ROT.lock().unwrap_or_else(|e| e.into_inner());
                            if fvr.is_none_or(|(best, _)| fvr_prio >= best) {
                                *fvr = Some((fvr_prio, cand));
                            }
                            if tight_origin || entry_votes >= 3 {
                                let is_tractor = u == 0;
                                let mut fci = FRAME_CAM_IMP.lock().unwrap_or_else(|e| e.into_inner());
                                let better = match *fci {
                                    None => true,
                                    Some((prev_tr, prev_v, prev_cost, _)) => {
                                        // Prefer tractor over trailer once verified, and always prefer lower vote-weighted cost.
                                        if is_tractor != prev_tr {
                                            is_tractor && (entry_votes >= 2 || prev_v < 2)
                                        } else {
                                            entry_cost < prev_cost || (entry_votes > prev_v && entry_cost <= prev_cost + 0.05)
                                        }
                                    }
                                };
                                if better {
                                    *fci = Some((is_tractor, entry_votes, entry_cost, entry_cam));
                                    if crate::dirt_trace::enabled() {
                                        crate::dirt_trace::on_lock();
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        drop(mv_votes);

        // True per-piece dirt tagging: match ONLY actual truck & trailer pieces by BOTH orientation AND tight local
        // pivot (never curbs, roads, fences, AI traffic, or the walking character), using THIS frame's live `R_view`
        // and phase-predicted / GPU-locked camera position so dirt stays 100% locked with zero flickering at any speed!
        let live_view = FRAME_VIEW_ROT
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .map(|(_, r)| r)
            .or_else(|| LAST_CAMERA.lock().unwrap_or_else(|e| e.into_inner()).map(|(r, _, _)| r));
        let frame_cam = FRAME_CAM_IMP.lock().unwrap_or_else(|e| e.into_inner()).map(|(_, _, _, c)| c);
        // Before `FRAME_CAM_IMP` locks on Draw #0..k, shift `cam_approx` by the learned phase offset along tractor's
        // back axis (`cam_pred = cam_approx + back * speed * phase_dt`), eliminating 1-frame longitudinal drift!
        let cam_pred = poses[0].map_or(cam_approx, |p| {
            [
                cam_approx[0] + f64::from(p.axes[2][0]) * ez_expected,
                cam_approx[1] + f64::from(p.axes[2][1]) * ez_expected,
                cam_approx[2] + f64::from(p.axes[2][2]) * ez_expected,
            ]
        });
        let cam_tag = frame_cam.unwrap_or(cam_pred);
        let z_pad = if frame_cam.is_some() { 0.30 } else { 0.55 + (speed_mps * 0.05).min(1.5) };
        if (crate::dirt::shows_to_draws() || crate::dirt::show_pieces())
            && let Some(view_rot) = live_view
        {
            let world_off = [
                view_rot[0][0] * t[0] + view_rot[1][0] * t[1] + view_rot[2][0] * t[2],
                view_rot[0][1] * t[0] + view_rot[1][1] * t[1] + view_rot[2][1] * t[2],
                view_rot[0][2] * t[0] + view_rot[1][2] * t[1] + view_rot[2][2] * t[2],
            ];
            let piece_world = [
                cam_tag[0] + f64::from(world_off[0]),
                cam_tag[1] + f64::from(world_off[1]),
                cam_tag[2] + f64::from(world_off[2]),
            ];
            // Only exclude the 3rd-person walking character model (never exclude a verified wheel hub or chassis origin,
            // so standing right next to a tire in 3rd-person Modo Personagem never makes its dirt disappear!).
            let walker_pos = if crate::character::body_visible() {
                crate::character::world_position()
            } else {
                None
            };
            let walker_dist = walker_pos.map(|cpos| (piece_world[0] - cpos[0]).hypot(piece_world[2] - cpos[2]));
            {
                let dirt_units = crate::dirt::all_units();
                // Piece's local X-axis in world space (used to identify spinning/steered wheel hubs).
                let rot_col0 = [rot[0][0], rot[1][0], rot[2][0]];
                let wheel_axis_w = [
                    view_rot[0][0] * rot_col0[0] + view_rot[1][0] * rot_col0[1] + view_rot[2][0] * rot_col0[2],
                    view_rot[0][1] * rot_col0[0] + view_rot[1][1] * rot_col0[1] + view_rot[2][1] * rot_col0[2],
                    view_rot[0][2] * rot_col0[0] + view_rot[1][2] * rot_col0[1] + view_rot[2][2] * rot_col0[2],
                ];
                // Pick the BEST matching unit `u` (closest origin distance to `piece_world`, weighted by alignment)
                // instead of breaking on `u == 0`: a trailer's origin sits right at the tractor's fifth-wheel kingpin
                // (`hook_z ≈ +2.0 m`, inside the tractor's box!), so `break` on `u == 0` made the tractor steal the
                // trailer's chassis & body and clip them at the tractor's rear bumper!
                let rain_on = crate::dirt::has_visible_rain_drops();
                let mut best_match: Option<(u8, f32, bool)> = None;
                for (u, pose) in poses.iter().enumerate() {
                    let Some(pose) = pose else { continue };
                    let Some((bmin, bmax)) = boxes_snap[u] else { continue };
                    // Ver peças shows a clean trailer's pieces too (owner's test, 2026-12-03: a clean trailer
                    // looked unrecognised, its front by material only).
                    // Nor a clean coupled trailer (owner's test, 2026-12-03): unmatched, its pieces near the
                    // truck were taken for the truck's and took its mud; matched, its unit draws nothing.
                    if u != 1
                        && !rain_on
                        && dirt_units[u].total() <= 0.015
                        && !crate::dirt::foam_to_draws(u)
                        && !crate::dirt::show_pieces()
                    {
                        continue;
                    }
                    let ground_y = bmin[1] - 0.35;
                    let z_min = bmin[2] - 1.20 - z_pad;
                    let z_max = if u == 0 { bmax[2] + 0.80 + z_pad } else { bmax[2] + 1.20 + z_pad };
                    // Identical hub-matching helper for BOTH Case A and Case B so a spinning wheel passing through
                    // 0° rotation NEVER flips between `is_wheel = true` and `is_wheel = false` while driving!
                    let hub_z_tol = 0.85 + z_pad * 0.5;
                    let find_hub_dist = |loc: [f32; 3]| -> f32 {
                        wheels_snap[u]
                            .iter()
                            .filter(|w| {
                                (loc[0] - w[0]).abs() < 0.95
                                    && (loc[1] - w[1]).abs() < 0.70
                                    && (loc[2] - w[2]).abs() < hub_z_tol
                            })
                            .map(|w| {
                                ((loc[0] - w[0]).powi(2) + (loc[1] - w[1]).powi(2) + (loc[2] - w[2]).powi(2)).sqrt()
                            })
                            .fold(f32::INFINITY, f32::min)
                    };

                    // Case A: Chassis / cab / painted body / bumper / tank / fender / trailer body.
                    // `cand = rot * pose.axes` equals THIS frame's exact `view_rot` (zero camera roll; generous margin
                    // covers cab air-suspension roll and fast 1-frame mouse whips while rejecting tilted world props).
                    let cand = mul3(&rot, &pose.axes);
                    let align = (0..3)
                        .map(|r| cand[r][0] * view_rot[r][0] + cand[r][1] * view_rot[r][1] + cand[r][2] * view_rot[r][2])
                        .fold(1.0f32, f32::min);
                    // A wheel first, by its true pivot (`view_rot`, not `cand`) on one of the SDK's hubs, its axle
                    // along the unit's: turned less than ~65° on its axle it passed the body test below, which places
                    // its pivot with its own spin and so off any hub, and it was taken for a body piece (Ver peças,
                    // owner's video 2026-12-03: trailer wheels yellow for a moment, their dirt flickering).
                    let hub_first = {
                        let right = pose.axes[0];
                        let axle_dot = (wheel_axis_w[0] * right[0] + wheel_axis_w[1] * right[1] + wheel_axis_w[2] * right[2]).abs();
                        let hub = find_hub_dist(pose.world_to_local(piece_world));
                        // Before the frame's camera locks its pivot is off by what the estimate still misses (the
                        // report: tyres 0.1-0.9 m off their hub then, some taken for the body): a wider reach then.
                        // A mudguard caught so is still given the body past the tyre's radius by the composite.
                        let reach = if frame_cam.is_some() { 0.45 } else { 0.75 };
                        (axle_dot > 0.85 && wheel_axis_w[1].abs() < 0.48 && hub < reach).then_some((hub * 0.05, true))
                    };
                    let body_score = if hub_first.is_some() {
                        hub_first
                    } else if align > 0.42 && cand[0][1].abs() < 0.38 && cand[1][1] > 0.02 {
                        // Compute local pivot with `cand` itself (zero camera-lag error even on draw #0!).
                        let off_c = [
                            cand[0][0] * t[0] + cand[1][0] * t[1] + cand[2][0] * t[2],
                            cand[0][1] * t[0] + cand[1][1] * t[1] + cand[2][1] * t[2],
                            cand[0][2] * t[0] + cand[1][2] * t[1] + cand[2][2] * t[2],
                        ];
                        let pw_c = [
                            cam_tag[0] + f64::from(off_c[0]),
                            cam_tag[1] + f64::from(off_c[1]),
                            cam_tag[2] + f64::from(off_c[2]),
                        ];
                        let loc_c = pose.world_to_local(pw_c);
                        if loc_c[0].abs() <= bmax[0] + 0.90
                            && loc_c[1] >= ground_y - 0.30
                            && loc_c[1] <= bmax[1] + 0.95
                            && loc_c[2] >= z_min
                            && loc_c[2] <= z_max
                        {
                            let dist = (loc_c[0].powi(2) + loc_c[1].powi(2) + loc_c[2].powi(2)).sqrt();
                            let hub_dist = find_hub_dist(loc_c);
                            let base_score = dist + (1.0 - align).max(0.0) * 8.0;
                            let wdist_c = walker_pos
                                .map(|cpos| (pw_c[0] - cpos[0]).hypot(pw_c[2] - cpos[2]))
                                .unwrap_or(f64::INFINITY);
                            let near_character =
                                wdist_c < 0.95 || walker_dist.is_some_and(|d| d < 0.95);
                            if hub_dist.is_finite() && hub_dist < 0.65 {
                                Some((hub_dist * 0.05, true))
                            } else if near_character && dist > 0.35 {
                                if u == 0 && telling {
                                    miss_u0 = Some("personagem perto".into());
                                }
                                None
                            } else if hub_dist.is_finite() {
                                Some((hub_dist * 0.05, true))
                            } else {
                                Some((base_score, false))
                            }
                        } else {
                            if u == 0 && telling {
                                let half = |v: f32| (v * 2.0).round() / 2.0;
                                miss_u0 = Some(format!(
                                    "fora da caixa pelo giro da peca (x {:.1} alt {:.1} z {:.1})",
                                    half(loc_c[0]),
                                    half(loc_c[1] - ground_y),
                                    half(loc_c[2])
                                ));
                            }
                            None
                        }
                    } else {
                        if u == 0 && telling {
                            miss_u0 = Some(
                                if align <= 0.42 {
                                    "alinhamento"
                                } else if cand[0][1].abs() >= 0.38 {
                                    "inclinacao"
                                } else {
                                    "cima"
                                }
                                .into(),
                            );
                        }
                        None
                    };

                    // Case B: Spinning / steerable wheel hub (axle horizontal & aligned with truck right,
                    // pivot at wheel track |x| >= 0.40m and hub height -0.25..1.55m above ground).
                    let wheel_score = if body_score.is_none() {
                        let right = pose.axes[0];
                        let axle_dot = (wheel_axis_w[0] * right[0] + wheel_axis_w[1] * right[1] + wheel_axis_w[2] * right[2]).abs();
                        if wheel_axis_w[1].abs() < 0.48 && axle_dot > 0.15 {
                            let loc = pose.world_to_local(piece_world);
                            if loc[0].abs() >= 0.40
                                && loc[0].abs() <= bmax[0] + 1.20
                                && loc[1] >= ground_y - 0.25
                                && loc[1] <= ground_y + 1.55
                                && loc[2] >= z_min
                                && loc[2] <= z_max
                            {
                                let dist = (loc[0].powi(2) + loc[1].powi(2) + loc[2].powi(2)).sqrt();
                                let hub_dist = find_hub_dist(loc);
                                if hub_dist.is_finite() && hub_dist < 0.65 {
                                    Some((hub_dist * 0.05, true))
                                } else if walker_dist.is_some_and(|d| d < 0.95) {
                                    None
                                } else if hub_dist.is_finite() {
                                    Some((hub_dist * 0.05, true))
                                } else {
                                    // Penalize matching a wheel to a unit whose own SDK hubs are nowhere nearby
                                    // (prevents Trailer 1's overlapping front nose from stealing Trailer 0's rear wheels!).
                                    let penalty = if wheels_snap[u].is_empty() { 0.0 } else { 12.0 };
                                    let base_score = dist + (1.0 - axle_dot).max(0.0) * 4.0 + penalty;
                                    Some((base_score, true))
                                }
                            } else {
                                None
                            }
                        } else {
                            None
                        }
                    } else {
                        None
                    };

                    if let Some((score, is_wheel)) = body_score.or(wheel_score)
                        && best_match.is_none_or(|(_, best, _)| score < best)
                    {
                        best_match = Some((u as u8, score, is_wheel));
                        // Any matched Case A body draw (even an offset cab or trailer dump body!) still has
                        // `cand = rot * pose.axes == R_view` for THIS exact frame with zero camera lag — lock
                        // `FRAME_VIEW_ROT` immediately so wheels & later draws never see 1-frame-stale `LAST_CAMERA`!
                        if body_score.is_some() && cand[0][1].abs() < 0.25 && cand[1][1] > 0.05 {
                            let mut fvr = FRAME_VIEW_ROT.lock().unwrap_or_else(|e| e.into_inner());
                            if fvr.is_none_or(|(best, _)| best < 9_000) {
                                *fvr = Some((9_000, cand));
                            }
                        }
                    }
                }
                // A body piece the tests took before is still the unit's when they turn it down for a frame (owner's
                // video 2026-12-05 18:45: driving on a dirt road, the tractor's cab came out by its material, magenta,
                // in a few frames a second, its ~60 draws at once): the camera locked, a draw whose pivot and turn in a
                // unit are those of a piece matched there in the last two seconds is that piece.
                // A part by a hub that is no tyre (a mudguard's bracket, an axle, the suspension: its pivot off the
                // hub) was taken for a wheel in some frames and for the body in others, each with its own dirt
                // pattern: under the rodotrem's mudguards the dirt flickered while driving (owner, 2026-12-05). It keeps
                // what it was taken for most in the last two seconds. A tyre itself (pivot on its hub) is left as is.
                if frame_cam.is_some() {
                    match best_match {
                        Some((u, score, wheel)) if !wheel || score >= TRUE_TYRE_SCORE => {
                            if let Some(pose) = poses[usize::from(u)].as_ref() {
                                let kept = remember_piece(u, wheel, pose, piece_world, &view_rot, &rot);
                                best_match = Some((u, score, kept));
                            }
                        }
                        None => {
                            if let Some((u, wheel)) = recall_piece(&poses, &boxes_snap, piece_world, &view_rot, &rot) {
                                best_match = Some((u, 0.0, wheel));
                                miss_u0 = None;
                                if crate::dirt_trace::enabled() {
                                    crate::dirt_probe::note_truck_miss("lembrada (peca que os testes recusaram)", [0.0; 3]);
                                }
                            }
                        }
                        _ => {}
                    }
                }
                // Ver peças: a draw pivoting by a hub is counted by what it was taken for and the tests' values, so the
                // report says why a tyre flickers (owner's videos 2026-12-04). Its switch on too (`dirt_trace`).
                if crate::dirt_trace::enabled() {
                    let near = poses.iter().enumerate().filter_map(|(u, pose)| {
                        let pose = pose.as_ref()?;
                        let loc = pose.world_to_local(piece_world);
                        let d = wheels_snap[u].iter().map(|w| dist3(*w, loc)).fold(f32::INFINITY, f32::min);
                        Some((u, d, pose.axes[0]))
                    }).min_by(|a, b| a.1.total_cmp(&b.1));
                    if let Some((u, d, right)) = near
                        && d < 1.5
                    {
                        let axle = (wheel_axis_w[0] * right[0] + wheel_axis_w[1] * right[1] + wheel_axis_w[2] * right[2]).abs();
                        if d < 0.9 {
                            let what = match best_match {
                                Some((m, _, true)) => format!("roda u{m}"),
                                Some((m, _, false)) => format!("carroceria u{m}"),
                                None => "nada".into(),
                            };
                            crate::dirt_probe::note_wheel_outcome(format!(
                                "{what} | cubo u{u} a {:.1} m, eixo {:.1}, vertical {:.1}, camera {}",
                                d,
                                axle,
                                wheel_axis_w[1],
                                if frame_cam.is_some() { "travada" } else { "prevista" }
                            ));
                        }
                        // The body test's values for the hub's unit, and where the pivot sits in it.
                        let tests = poses[u].as_ref().map_or_else(String::new, |pose| {
                            let cand = mul3(&rot, &pose.axes);
                            let align = (0..3)
                                .map(|r| cand[r][0] * view_rot[r][0] + cand[r][1] * view_rot[r][1] + cand[r][2] * view_rot[r][2])
                                .fold(1.0f32, f32::min);
                            let loc = pose.world_to_local(piece_world);
                            format!(
                                "testes: alinhamento {align:.2}, inclinacao {:.2}, prumo {:.2}, pivo local x {:.2} alt {:.2} z {:.2}, folga z {z_pad:.2}, personagem {}",
                                cand[0][1],
                                cand[1][1],
                                loc[0],
                                loc[1],
                                loc[2],
                                walker_dist.map_or("longe".into(), |w| format!("{w:.1} m"))
                            )
                        });
                        if crate::dirt_trace::enabled() {
                            crate::dirt_trace::on_hub_draw(crate::dirt_trace::HubDraw {
                                unit_near: u as u8,
                                hub_d: d,
                                axle,
                                vertical: wheel_axis_w[1],
                                locked: frame_cam.is_some(),
                                outcome: best_match.map(|(m, _, w)| (m, w)),
                                t,
                                view: view_rot,
                                tests,
                            });
                        }
                    }
                }
                if let Some((unit_idx, _, is_wheel)) = best_match
                    && let (Some(inv_piece_mv), Some(inv_proj)) =
                        (crate::dirt_render::invert_m4(&mv), crate::dirt_render::invert_m4(&proj))
                {
                    matched_piece = Some(crate::dirt_render::ActivePiece {
                        unit_idx,
                        is_wheel,
                        inv_piece_mv,
                        inv_proj,
                    });
                }
            }
        }
    }
    if matched_piece.is_none() && crate::dirt::show_pieces() && crate::dirt::shows_to_draws() {
        let pose_axes = POSES_SNAPSHOT.lock().unwrap_or_else(|e| e.into_inner())[0].map(|p| p.axes);
        let live_view = FRAME_VIEW_ROT.lock().unwrap_or_else(|e| e.into_inner()).map(|(_, r)| r);
        let align = match (pose_axes, live_view) {
            (Some(axes), Some(view)) => {
                let cand = mul3(&rot, &axes);
                let a = (0..3)
                    .map(|r| cand[r][0] * view[r][0] + cand[r][1] * view[r][1] + cand[r][2] * view[r][2])
                    .fold(1.0f32, f32::min);
                format!("alinhamento {a:.1}, inclinacao {:.1}, cima {:.1}", cand[0][1], cand[1][1])
            }
            _ => "sem camera".into(),
        };
        let why = match miss_u0 {
            Some(test) => format!("nao casou: {test}"),
            None => format!("nao casou ({align})"),
        };
        note_truck_miss([mv[0][3], mv[1][3], mv[2][3]], &why);
    }
    let unmatched = matched_piece.is_none();
    if crate::dirt_trace::enabled() {
        crate::dirt_trace::on_match(matched_piece.map(|p| (p.unit_idx, p.is_wheel)));
    }
    crate::dirt_render::set_current_piece(matched_piece);
    let near = unmatched && pivot_near_units([mv[0][3], mv[1][3], mv[2][3]]);
    if unmatched && crate::dirt_render::wants_material_tags() {
        crate::dirt_render::set_material_near(near);
    }
    // (The room's are read every frame, as the units'.)
    !unmatched || at_origin || near || of_room
}

/// A body piece matched by the tests: its unit, its pivot and turn in the unit, and the frame it was last matched.
#[derive(Clone, Copy)]
struct KnownPiece {
    unit: u8,
    at: [f32; 3],
    turn: M3,
    frame: u64,
    /// How often it was taken for a wheel and for the body (halved past 40, so the last few seconds count).
    wheel_votes: u16,
    body_votes: u16,
}

impl KnownPiece {
    fn is_wheel(&self) -> bool {
        self.wheel_votes > self.body_votes
    }
}

/// A wheel match's score is its pivot's distance to the hub × 0.05: under 8 cm it is the tyre (or rim) itself.
const TRUE_TYRE_SCORE: f32 = 0.08 * 0.05;

static KNOWN_PIECES: Mutex<Vec<KnownPiece>> = Mutex::new(Vec::new());
const KNOWN_PIECES_MAX: usize = 1200;
/// How long a matched piece is remembered: two seconds' frames.
const KNOWN_PIECE_FRAMES: u64 = 120;

/// A piece's turn in a unit: `axes * R_view^T * R_mv` (piece axes to the unit's).
fn turn_in_unit(pose: &VehiclePose, view_rot: &M3, rot: &M3) -> M3 {
    let view_t: M3 = std::array::from_fn(|r| std::array::from_fn(|c| view_rot[c][r]));
    mul3(&pose.axes, &mul3(&view_t, rot))
}

/// Notes a piece the tests matched to unit `u` (the camera locked), as a wheel or the body, so a frame they turn it
/// down can still take it. Returns what it is to be taken for: what it was taken for most of late.
fn remember_piece(u: u8, wheel: bool, pose: &VehiclePose, piece_world: [f64; 3], view_rot: &M3, rot: &M3) -> bool {
    let at = pose.world_to_local(piece_world);
    let turn = turn_in_unit(pose, view_rot, rot);
    let frame = PRESENTS.load(Ordering::Relaxed);
    let mut known = KNOWN_PIECES.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(k) = known.iter_mut().find(|k| {
        k.unit == u && (0..3).all(|i| (k.at[i] - at[i]).abs() < 0.10) && rot_close(&k.turn, &turn, 0.04)
    }) {
        k.at = at;
        k.turn = turn;
        k.frame = frame;
        if wheel {
            k.wheel_votes += 1;
        } else {
            k.body_votes += 1;
        }
        if k.wheel_votes.max(k.body_votes) > 40 {
            k.wheel_votes /= 2;
            k.body_votes /= 2;
        }
        return if k.wheel_votes == k.body_votes { wheel } else { k.is_wheel() };
    }
    if known.len() >= KNOWN_PIECES_MAX {
        known.retain(|k| frame.saturating_sub(k.frame) <= KNOWN_PIECE_FRAMES);
        if known.len() >= KNOWN_PIECES_MAX {
            if let Some(oldest) = known.iter().enumerate().min_by_key(|(_, k)| k.frame).map(|(i, _)| i) {
                known.swap_remove(oldest);
            }
        }
    }
    known.push(KnownPiece {
        unit: u,
        at,
        turn,
        frame,
        wheel_votes: u16::from(wheel),
        body_votes: u16::from(!wheel),
    });
    wheel
}

/// The unit whose piece, matched in the last two seconds, has this draw's pivot (within the suspension's and the
/// game's lag's play) and turn (within ~6°).
fn recall_piece(
    poses: &[Option<VehiclePose>; 5],
    boxes: &[Option<([f32; 3], [f32; 3])>; 5],
    piece_world: [f64; 3],
    view_rot: &M3,
    rot: &M3,
) -> Option<(u8, bool)> {
    let frame = PRESENTS.load(Ordering::Relaxed);
    let known = KNOWN_PIECES.lock().unwrap_or_else(|e| e.into_inner());
    if known.is_empty() {
        return None;
    }
    let mut best: Option<(u8, f32, bool)> = None;
    for (u, pose) in poses.iter().enumerate() {
        let (Some(pose), Some((bmin, bmax))) = (pose, boxes[u]) else { continue };
        let at = pose.world_to_local(piece_world);
        if at[0].abs() > bmax[0].max(-bmin[0]) + 1.0
            || at[1] < bmin[1] - 1.0
            || at[1] > bmax[1] + 1.0
            || at[2] < bmin[2] - 1.5
            || at[2] > bmax[2] + 1.5
        {
            continue;
        }
        let turn = turn_in_unit(pose, view_rot, rot);
        for k in known.iter().filter(|k| usize::from(k.unit) == u) {
            if frame.saturating_sub(k.frame) > KNOWN_PIECE_FRAMES || !rot_close(&k.turn, &turn, 0.10) {
                continue;
            }
            let d = [at[0] - k.at[0], at[1] - k.at[1], at[2] - k.at[2]];
            if d[0].abs() < 0.30 && d[1].abs() < 0.30 && d[2].abs() < 0.60 {
                let score = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
                if best.is_none_or(|(_, b, _)| score < b) {
                    best = Some((u as u8, score, k.is_wheel()));
                }
            }
        }
    }
    best.map(|(u, _, w)| (u, w))
}

/// Whether a draw's pivot `t` (view space) lies in or just by a unit's box: a mod truck's own panel hangs from the
/// truck's or the trailer's pivot; a traffic car's or a bush's pivot is its own, metres away.
fn pivot_near_units(t: [f32; 3]) -> bool {
    let Some(view) = FRAME_VIEW_ROT
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .map(|(_, r)| r)
        .or_else(|| LAST_CAMERA.lock().unwrap_or_else(|e| e.into_inner()).map(|(r, _, _)| r))
    else {
        return false;
    };
    let Some(cam) = FRAME_CAM_IMP
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .map(|(_, _, _, c)| c)
        .or((*CAM_AT_GBUFFER.lock().unwrap_or_else(|e| e.into_inner())).map(lag_corrected))
    else {
        return false;
    };
    let world: [f64; 3] =
        std::array::from_fn(|i| cam[i] + f64::from(view[0][i] * t[0] + view[1][i] * t[1] + view[2][i] * t[2]));
    let poses = *POSES_SNAPSHOT.lock().unwrap_or_else(|e| e.into_inner());
    let boxes = *BOXES_SNAPSHOT.lock().unwrap_or_else(|e| e.into_inner());
    poses.iter().zip(boxes.iter()).any(|(pose, b)| {
        let (Some(pose), Some((bmin, bmax))) = (pose, b) else { return false };
        let loc = pose.world_to_local(world);
        loc[0].abs() <= bmax[0].max(-bmin[0]) + 0.5
            && loc[1] >= bmin[1] - 1.0
            && loc[1] <= bmax[1] + 1.0
            && loc[2] >= bmin[2] - 1.0
            && loc[2] <= bmax[2] + 1.0
    })
}

/// Ver peças on: a G-buffer draw that wasn't matched to a piece but whose pivot lies in the truck's box (a mod cab's
/// panel, most likely) is noted with why, so the support report says what keeps it out (fase 1 of the dirt).
fn note_truck_miss(t: [f32; 3], why: &str) {
    let Some(view) = FRAME_VIEW_ROT
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .map(|(_, r)| r)
        .or_else(|| LAST_CAMERA.lock().unwrap_or_else(|e| e.into_inner()).map(|(r, _, _)| r))
    else {
        return;
    };
    let Some(cam) = FRAME_CAM_IMP
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .map(|(_, _, _, c)| c)
        .or((*CAM_AT_GBUFFER.lock().unwrap_or_else(|e| e.into_inner())).map(lag_corrected))
    else {
        return;
    };
    let world: [f64; 3] =
        std::array::from_fn(|i| cam[i] + f64::from(view[0][i] * t[0] + view[1][i] * t[1] + view[2][i] * t[2]));
    let (poses, boxes) = (
        *POSES_SNAPSHOT.lock().unwrap_or_else(|e| e.into_inner()),
        *BOXES_SNAPSHOT.lock().unwrap_or_else(|e| e.into_inner()),
    );
    // The trailers' too, said so (a protected mod's tipper, its box unknown: owner, 2026-12-25).
    for (u, (pose, b)) in poses.iter().zip(boxes.iter()).enumerate() {
    let (Some(pose), Some((bmin, bmax))) = (pose, b) else { continue };
    let loc = pose.world_to_local(world);
    let ground = bmin[1] - 0.35;
    if loc[0].abs() <= bmax[0] + 0.9
        && loc[1] >= ground - 0.3
        && loc[1] <= bmax[1] + 1.5
        && loc[2] >= bmin[2] - 1.5
        && loc[2] <= bmax[2] + 1.0
    {
        crate::dirt_probe::note_truck_miss(&format!("u{u} {why}"), [loc[0], loc[1] - ground, loc[2]]);
    }
    }
}

/// The shop's room (`character::room`) as this frame's draws have it: how far the camera it tells is from the walking
/// one's last places, and that camera (its turn, lens and place). Its own models stand unturned at a place known to the
/// millimetre, so it's the very camera of the picture. Guessed from whatever is turned nearest to the walking one, with
/// a place of some frame before, the till's screen shook on its glass and lost parts (owner, 2026-12-30).
pub(super) static ROOM_SEEN: Mutex<Option<(f64, M3, M4, [f64; 3])>> = Mutex::new(None);
/// Farther than this from the walking camera's places it isn't the room's own model but another, with its pivot elsewhere.
const ROOM_WITHIN: f64 = 0.30;

/// Where the camera is that sees what stands unturned at `origin` turned as `rot`, at `t` from the eye.
pub(super) fn seen_from(origin: [f64; 3], rot: &M3, t: [f32; 3]) -> [f64; 3] {
    std::array::from_fn(|i| origin[i] - (0..3).map(|r| f64::from(rot[r][i]) * f64::from(t[r])).sum::<f64>())
}

/// Whether the draw is one of the room's own models; the camera it tells is kept.
fn match_room(rot: &M3, proj: &M4, t: [f32; 3]) -> bool {
    let Some(room) = crate::till_screen::room() else { return false };
    let at = seen_from(room, rot, t);
    let Some(off) = crate::name_tags::off_walked(at).filter(|off| *off < ROOM_WITHIN) else { return false };
    let mut seen = ROOM_SEEN.lock().unwrap_or_else(|e| e.into_inner());
    if seen.is_none_or(|(best, ..)| off < best) {
        *seen = Some((off, *rot, *proj, at));
    }
    true
}

pub(super) struct CameraPick {
    /// Its place, if the picture told that too.
    pub(super) at: Option<[f64; 3]>,
    pub(super) rot: M3,
    pub(super) proj: M4,
    pub(super) source: &'static str,
}

pub(super) fn take_camera(presents: u64) -> Option<CameraPick> {
    let walking = if crate::character::walking() { crate::name_tags::walking_turn() } else { None };
    let room = ROOM_SEEN.lock().unwrap_or_else(|e| e.into_inner()).take();
    let pick = take_camera_near(presents, walking);
    let Some((_, rot, proj, at)) = room else { return pick };
    *LAST_CAMERA.lock().unwrap_or_else(|e| e.into_inner()) = Some((rot, proj, presents));
    Some(CameraPick { at: Some(at), rot, proj, source: "room" })
}

/// How far from the walking camera's turn the picture's may be: a few frames of a quick mouse.
const WALKING_WITHIN: f32 = 0.30;

/// `walking`: the walking camera's turn, on foot. Known, only a turn near it is the picture's: a building stood askew,
/// its hundred meshes all turned alike, was taken for the camera with the truck out of the picture, and what's held in
/// the hand was drawn off somewhere else (owner's video, 2026-12-30).
pub(super) fn take_camera_near(presents: u64, walking: Option<M3>) -> Option<CameraPick> {
    let mut w_votes = WORLD_VOTES.lock().unwrap_or_else(|e| e.into_inner());
    let mut v_votes = VEHICLE_VOTES.lock().unwrap_or_else(|e| e.into_inner());
    READS.store(0, Ordering::Relaxed);

    let last = *LAST_CAMERA.lock().unwrap_or_else(|e| e.into_inner());
    let recent_rot = last.filter(|(_, _, at)| presents.saturating_sub(*at) <= 6).map(|(r, _, _)| r);
    let continuous = |rot: &M3| recent_rot.is_some_and(|prev| rot_close(rot, &prev, 0.30));

    // Priority #0 (`unit_lock`): verified 3D position + orientation match from `UNIT_MV_VOTES` (the player's actual
    // truck/trailer chassis origin!). A rotated city gas-station prefab with 300+ meshes can NEVER match BOTH the
    // truck's 3D world position and orientation, so `unit_lock` makes camera resolution 100% immune to prefab hijacking!
    let by_unit_lock = {
        let speed_abs = f32::from_bits(SPEED_MPS.load(Ordering::Relaxed)).abs();
        let all = UNIT_MV_VOTES.lock().unwrap_or_else(|e| e.into_inner());
        let mut clusters: HashMap<[i32; 6], (u32, f64, M3, M4)> = HashMap::new();
        for map in all.iter() {
            for e in map.values() {
                if e.view_rot[0][1].abs() >= 0.25 || e.view_rot[1][1] <= 0.05 {
                    continue;
                }
                let k = rot_key(&e.view_rot, 50.0);
                let cost = unit_mv_cost(e, speed_abs);
                let c = clusters.entry(k).or_insert((0, f64::INFINITY, e.view_rot, e.proj));
                c.0 += e.votes;
                if cost < c.1 {
                    c.1 = cost;
                    c.2 = e.view_rot;
                    c.3 = e.proj;
                }
            }
        }
        clusters
            .into_values()
            .filter(|&(votes, cost, _, _)| votes >= 2 || (votes >= 1 && cost < 0.28))
            .max_by(|a, b| a.0.cmp(&b.0).then_with(|| b.1.total_cmp(&a.1)))
            .map(|(_, _, rot, proj)| (rot, proj, "unit_lock"))
    };

    let w_list: Vec<(u32, M3, M4)> = w_votes.values().copied().collect();

    let agreed = w_list
        .iter()
        .filter(|(wc, wrot, _)| *wc >= 2 && wrot[0][1].abs() < 0.25)
        .filter_map(|&(wc, wrot, wproj)| {
            let vc: u32 = v_votes
                .values()
                .filter(|(_, vrot, _)| rot_close(&wrot, vrot, 0.10))
                .map(|(c, _, _)| *c)
                .sum();
            (vc >= 2).then_some((continuous(&wrot), wc + vc, wrot, wproj))
        })
        .max_by_key(|(cont, score, _, _)| (*cont, *score))
        .map(|(_, _, rot, proj)| (rot, proj, "agreed"));

    let by_vehicle_cont = v_votes
        .values()
        .filter(|(c, rot, _)| *c >= 2 && rot[0][1].abs() < 0.25 && continuous(rot))
        .max_by_key(|(c, _, _)| *c)
        .map(|&(_, rot, proj)| (rot, proj, "vehicle_cont"));

    let by_world_cont = w_list
        .iter()
        .filter(|(c, rot, _)| *c >= MIN_VIEW_VOTES && rot[0][1].abs() < 0.25 && continuous(rot))
        .max_by_key(|(c, _, _)| *c)
        .map(|&(_, rot, proj)| (rot, proj, "world"));

    let by_world_any = w_list
        .iter()
        .filter(|(c, rot, _)| *c >= MIN_VIEW_VOTES && rot[0][1].abs() < 0.25)
        .max_by_key(|(c, _, _)| *c)
        .map(|&(_, rot, proj)| (rot, proj, "world_any"));

    let by_vehicle_any = v_votes
        .values()
        .filter(|(c, rot, _)| *c >= MIN_VIEW_VOTES && rot[0][1].abs() < 0.25)
        .max_by_key(|(c, _, _)| *c)
        .map(|&(_, rot, proj)| (rot, proj, "vehicle"));

    let chosen = if let Some(walking) = walking {
        let off = |rot: &M3| (0..9).map(|i| (rot[i / 3][i % 3] - walking[i / 3][i % 3]).abs()).fold(0.0f32, f32::max);
        let near = w_votes.values().chain(v_votes.values()).filter(|(c, rot, _)| *c >= 2 && off(rot) < WALKING_WITHIN);
        by_unit_lock.or_else(|| near.min_by(|a, b| off(&a.1).total_cmp(&off(&b.1))).map(|&(_, rot, proj)| (rot, proj, "walking")))
    } else {
        by_unit_lock
            .or(agreed)
            .or(by_vehicle_cont)
            .or(by_world_cont)
            .or(by_vehicle_any)
            .or(by_world_any)
    };

    w_votes.clear();
    v_votes.clear();

    if let Some((rot, proj, source)) = chosen {
        *LAST_CAMERA.lock().unwrap_or_else(|e| e.into_inner()) = Some((rot, proj, presents));
        return Some(CameraPick { at: None, rot, proj, source });
    }
    let held = |rot: &M3| walking.is_none_or(|walking| rot_close(rot, &walking, 0.02));
    last.filter(|(rot, _, at)| presents.saturating_sub(*at) <= 3 && held(rot)).map(|(rot, proj, _)| CameraPick {
        at: None,
        rot,
        proj,
        source: "held",
    })
}

pub(super) fn take_unit_mvs(rot: &M3, speed_abs: f32) -> ([Option<M4>; 5], Option<[f64; 3]>, Option<(f64, u32)>) {
    let mut all = UNIT_MV_VOTES.lock().unwrap_or_else(|e| e.into_inner());
    let mut out = [None; 5];
    let mut best_cam: Option<(f64, [f64; 3])> = None;
    let mut truck_phase: Option<(f64, u32)> = None;
    for (u, map) in all.iter_mut().enumerate() {
        // Pick the highest-confidence chassis-origin cluster using vote-weighted cost (`unit_mv_cost`) so a stray
        // 1-vote front-bumper or fifth-wheel sub-pivot can NEVER beat the 30-vote true chassis origin while moving!
        let winner = map
            .values()
            .filter(|e| e.votes >= 1 && rot_close(&e.view_rot, rot, 0.22))
            .min_by(|a, b| unit_mv_cost(a, speed_abs).total_cmp(&unit_mv_cost(b, speed_abs)).then_with(|| b.votes.cmp(&a.votes)))
            .copied();
        map.clear();
        if let Some(e) = winner {
            out[u] = Some(e.mv);
            let cost = unit_mv_cost(&e, speed_abs);
            if best_cam.is_none_or(|(bc, _)| cost < bc) {
                best_cam = Some((cost, e.cam_imp));
            }
            if u == 0 {
                truck_phase = Some((e.ez_raw, e.votes));
            }
        }
    }
    (out, best_cam.map(|(_, c)| c), truck_phase)
}

pub(super) fn clear_unit_mvs() {
    let mut all = UNIT_MV_VOTES.lock().unwrap_or_else(|e| e.into_inner());
    for map in all.iter_mut() {
        map.clear();
    }
}


pub(super) fn deactivate() {
    ACTIVE.store(false, Ordering::Relaxed);
    NEEDS_VS_CB.store(false, Ordering::Relaxed);
    GBUFFER_POSES_REFRESHED.store(false, Ordering::Release);
    GBUFFER_CAM_FROZEN.store(false, Ordering::Release);
    LAST_PHASE_DT.store(0, Ordering::Relaxed);
    SIM.lock().unwrap_or_else(|e| e.into_inner()).clear();
    WORLD_VOTES.lock().unwrap_or_else(|e| e.into_inner()).clear();
    VEHICLE_VOTES.lock().unwrap_or_else(|e| e.into_inner()).clear();
    clear_unit_mvs();
    *ROOM_SEEN.lock().unwrap_or_else(|e| e.into_inner()) = None;
    *CAM_AT_GBUFFER.lock().unwrap_or_else(|e| e.into_inner()) = None;
    *CAM_LAG.lock().unwrap_or_else(|e| e.into_inner()) = None;
    *SAVED_DEPTH.lock().unwrap_or_else(|e| e.into_inner()) = None;
    *SAVED_CAB_DEPTH.lock().unwrap_or_else(|e| e.into_inner()) = None;
    PENDING_DEPTH_COPY.lock().unwrap_or_else(|e| e.into_inner()).0 = None;
    READS.store(0, Ordering::Relaxed);
}

/// Refreshes live SDK vehicle poses, axes, and signed speed once at the start of the main 3D G-buffer pass
/// so moving trucks and coupled trailers don't suffer 1-frame stale-pose lag during per-piece dirt tagging.
fn refresh_live_poses_for_gbuffer() {
    let truck = crate::telemetry::truck();
    let trailer = crate::telemetry::trailer();
    let extras = crate::telemetry::extra_trailers();
    let mut poses: [Option<VehiclePose>; 5] = [None; 5];
    if truck.position != [0.0; 3] {
        poses[0] = Some(VehiclePose::new(truck.position, truck.heading, truck.pitch, truck.roll));
    }
    if trailer.connected && trailer.placed && trailer.position != [0.0; 3] {
        poses[1] = Some(VehiclePose::new(trailer.position, trailer.heading, trailer.pitch, trailer.roll));
    }
    for (idx, extra) in extras.iter().enumerate().take(3) {
        if extra.connected && extra.placed && extra.position != [0.0; 3] && extra.wheel_count > 0 {
            poses[idx + 2] = Some(VehiclePose::new(extra.position, extra.heading, extra.pitch, extra.roll));
        }
    }
    SPEED_MPS.store(truck.speed.to_bits(), Ordering::Relaxed);
    update_vehicle_axes(&truck, &trailer, &extras);
    *POSES_SNAPSHOT.lock().unwrap_or_else(|e| e.into_inner()) = poses;
}

pub(super) fn update_vehicle_axes(
    truck: &crate::telemetry::Truck,
    trailer: &crate::telemetry::Trailer,
    extras: &[crate::telemetry::ExtraTrailer; crate::telemetry::EXTRA_TRAILERS_COUNT],
) {
    let mut axes = Vec::with_capacity(10);
    if truck.position != [0.0; 3] {
        for (ps, rs) in [(1.0f32, 1.0f32), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
            axes.push(tilted_axes(truck.heading, truck.pitch * ps, truck.roll * rs));
        }
    }
    if trailer.connected && trailer.placed && trailer.position != [0.0; 3] {
        axes.push(tilted_axes(trailer.heading, trailer.pitch, trailer.roll));
        axes.push(tilted_axes(trailer.heading, -trailer.pitch, -trailer.roll));
    }
    for extra in extras {
        if extra.connected && extra.placed && extra.position != [0.0; 3] {
            axes.push(tilted_axes(extra.heading, extra.pitch, extra.roll));
            axes.push(tilted_axes(extra.heading, -extra.pitch, -extra.roll));
        }
    }
    *VEHICLE_AXES.lock().unwrap_or_else(|e| e.into_inner()) = axes;
}


#[cfg(test)]
mod tests {
    use super::*;

    /// The same, with the game's own writes and draws between the reads
    /// (`cargo test --release -p westplay-plugin the_blocks_read_among -- --ignored --nocapture`).
    #[test]
    #[ignore = "a measurement, on the real graphics card"]
    fn the_blocks_read_among_draws_cost() {
        use windows::Win32::Foundation::HMODULE;
        use windows::Win32::Graphics::Direct3D::{D3D_DRIVER_TYPE_HARDWARE, D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST};
        use windows::Win32::Graphics::Direct3D11::*;
        use windows::core::s;
        // SAFETY: a device of our own, its buffers alive throughout.
        unsafe {
            let (mut device, mut context) = (None, None);
            D3D11CreateDevice(None, D3D_DRIVER_TYPE_HARDWARE, HMODULE::default(), D3D11_CREATE_DEVICE_FLAG(0), None,
                D3D11_SDK_VERSION, Some(&mut device), None, Some(&mut context)).unwrap();
            let (device, context): (ID3D11Device, ID3D11DeviceContext) = (device.unwrap(), context.unwrap());
            let context1: ID3D11DeviceContext1 = context.cast().unwrap();
            let blob = super::super::renderer::compile_src(
                "cbuffer b:register(b0){float4 m[16];}; float4 main(uint i:SV_VertexID):SV_Position{return m[i&15]*1e-3;}", s!("main"), s!("vs_5_0")).unwrap();
            let code = std::slice::from_raw_parts(blob.GetBufferPointer() as *const u8, blob.GetBufferSize());
            let mut vs = None;
            device.CreateVertexShader(code, None, Some(&mut vs)).unwrap();
            context.VSSetShader(&vs.unwrap(), None);
            context.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            context.RSSetViewports(Some(&[D3D11_VIEWPORT { Width: 64.0, Height: 64.0, MaxDepth: 1.0, ..Default::default() }]));
            let mut query = None;
            device.CreateQuery(&D3D11_QUERY_DESC { Query: D3D11_QUERY_EVENT, MiscFlags: 0 }, Some(&mut query)).unwrap();
            let query = query.unwrap();
            for size in [1u32 << 20, 1 << 23] {
                let mut buffer = None;
                device.CreateBuffer(&D3D11_BUFFER_DESC { ByteWidth: size, Usage: D3D11_USAGE_DYNAMIC,
                    BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32, CPUAccessFlags: D3D11_CPU_ACCESS_WRITE.0 as u32,
                    ..Default::default() }, None, Some(&mut buffer)).unwrap();
                let buffer: ID3D11Buffer = buffer.unwrap();
                const DRAWS: usize = 1200;
                const FRAMES: usize = 60;
                for (name, way) in [("sem ler", 0), ("so Map+Unmap", 1), ("Map+ler", 3)] {
                    let (mut ours, mut map_ns, mut sum) = (0u128, 0u128, 0.0f64);
                    let whole = Instant::now();
                    for frame in 0..FRAMES {
                        for draw in 0..DRAWS {
                            let first = ((frame * DRAWS + draw) * 256) % size as usize;
                            let mut m = D3D11_MAPPED_SUBRESOURCE::default();
                            let kind = if first == 0 { D3D11_MAP_WRITE_DISCARD } else { D3D11_MAP_WRITE_NO_OVERWRITE };
                            context.Map(&buffer, 0, kind, 0, Some(&mut m)).unwrap();
                            let block = [draw as f32; 64];
                            std::ptr::copy_nonoverlapping(block.as_ptr(), (m.pData as *mut u8).add(first) as *mut f32, 64);
                            context.Unmap(&buffer, 0);
                            let (at, long, bound) = (first as u32 / 16, 16u32, Some(buffer.clone()));
                            context1.VSSetConstantBuffers1(0, 1, Some(&bound), Some(&at), Some(&long));
                            if way > 0 {
                                let t = Instant::now();
                                context.Map(&buffer, 0, D3D11_MAP_WRITE_NO_OVERWRITE, 0, Some(&mut m)).unwrap();
                                map_ns += t.elapsed().as_nanos();
                                let from = (m.pData as *const u8).add(first) as *const f32;
                                if way == 3 {
                                    let mut n = [0f32; 32];
                                    std::ptr::copy_nonoverlapping(from, n.as_mut_ptr(), 32);
                                    sum += f64::from(std::hint::black_box(n)[31]);
                                }
                                context.Unmap(&buffer, 0);
                                ours += t.elapsed().as_nanos();
                            }
                            context.Draw(3, 0);
                        }
                        context.End(&query);
                        let mut done = 0i32;
                        while context.GetData(&query, Some(&mut done as *mut _ as *mut c_void), 4, 0).is_err() || done == 0 {}
                    }
                    let n = (FRAMES * DRAWS) as f64 * 1000.0;
                    println!("MEDIDA {} MB {name}: nosso {:.2} us por leitura (Map {:.2}); quadro {:.2} ms; soma {sum}", size >> 20,
                        ours as f64 / n, map_ns as f64 / n, whole.elapsed().as_secs_f64() * 1e3 / FRAMES as f64);
                }
            }
        }
    }

    #[test]
    fn the_worlds_meshes_are_read_less_and_the_trucks_always() {
        let mut meshes = Meshes::default();
        let (tree, door) = (Meshes::key(300, 0, 0), Meshes::key(900, 12, 5));
        for frame in 1..=3 {
            assert!(!meshes.known_away(tree, frame), "not sure yet");
            meshes.learn(tree, frame, false);
            // Drawn many times in one frame counts once.
            meshes.learn(tree, frame, false);
            meshes.learn(door, frame, true);
        }
        let reads = (4..=203).filter(|&frame| {
            let read = !meshes.known_away(tree, frame);
            if read {
                meshes.learn(tree, frame, false);
            }
            assert!(!meshes.known_away(door, frame));
            read
        });
        assert!((5..=10).contains(&reads.count()), "a few in 200 frames");
        // The same mesh turns out to be the truck's: read at every draw again, also when another of it is the world's.
        meshes.learn(tree, 204, true);
        meshes.learn(tree, 205, false);
        meshes.learn(tree, 206, false);
        meshes.learn(tree, 207, false);
        assert!((208..1300).all(|frame| !meshes.known_away(tree, frame)));
    }


    /// What reading a draw's block back costs on this computer's graphics card, by way of reading
    /// (`cargo test --release -p westplay-plugin the_blocks_read_back -- --ignored --nocapture`).
    #[test]
    #[ignore = "a measurement, on the real graphics card"]
    fn the_blocks_read_back_cost() {
        use std::arch::x86_64::{__m128i, _mm_mfence, _mm_store_si128, _mm_stream_load_si128};
        use windows::Win32::Foundation::HMODULE;
        use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_HARDWARE;
        use windows::Win32::Graphics::Direct3D11::{
            D3D11_BIND_CONSTANT_BUFFER, D3D11_BUFFER_DESC, D3D11_CPU_ACCESS_WRITE, D3D11_CREATE_DEVICE_FLAG,
            D3D11_MAP_WRITE_DISCARD, D3D11_SDK_VERSION, D3D11_USAGE_DYNAMIC, D3D11CreateDevice,
        };
        #[repr(align(64))]
        struct Lines([f32; 48]);
        // SAFETY: a device of our own, its buffer mapped while it's read.
        unsafe {
            let (mut device, mut context) = (None, None);
            D3D11CreateDevice(None, D3D_DRIVER_TYPE_HARDWARE, HMODULE::default(), D3D11_CREATE_DEVICE_FLAG(0), None,
                D3D11_SDK_VERSION, Some(&mut device), None, Some(&mut context)).unwrap();
            let (device, context): (ID3D11Device, ID3D11DeviceContext) = (device.unwrap(), context.unwrap());
            const SIZE: u32 = 1 << 20;
            let mut buffer = None;
            device.CreateBuffer(&D3D11_BUFFER_DESC { ByteWidth: SIZE, Usage: D3D11_USAGE_DYNAMIC,
                BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32, CPUAccessFlags: D3D11_CPU_ACCESS_WRITE.0 as u32,
                ..Default::default() }, None, Some(&mut buffer)).unwrap();
            let buffer = buffer.unwrap();
            let mut m = D3D11_MAPPED_SUBRESOURCE::default();
            context.Map(&buffer, 0, D3D11_MAP_WRITE_DISCARD, 0, Some(&mut m)).unwrap();
            for i in 0..SIZE as usize / 4 { (m.pData as *mut f32).add(i).write(i as f32); }
            context.Unmap(&buffer, 0);
            const N: usize = 1000;
            let at = |i: usize| (i * 7 % 4000) * 256;
            let each = |t: Instant| t.elapsed().as_secs_f64() * 1e6 / N as f64;
            for round in 0..3 {
                let t = Instant::now();
                for _ in 0..N {
                    context.Map(&buffer, 0, D3D11_MAP_WRITE_NO_OVERWRITE, 0, Some(&mut m)).unwrap();
                    context.Unmap(&buffer, 0);
                }
                let map = each(t);
                context.Map(&buffer, 0, D3D11_MAP_WRITE_NO_OVERWRITE, 0, Some(&mut m)).unwrap();
                let base = m.pData as *const u8;
                let mut sum = 0.0f64;
                let t = Instant::now();
                for i in 0..N {
                    let mut n = [0f32; 32];
                    std::ptr::copy_nonoverlapping(base.add(at(i)) as *const f32, n.as_mut_ptr(), 32);
                    sum += f64::from(std::hint::black_box(n)[31]);
                }
                let plain = each(t);
                let t = Instant::now();
                for i in 0..N {
                    let mut l = Lines([0.0; 48]);
                    _mm_mfence();
                    let from = base.add(at(i)) as *const __m128i;
                    for k in 0..8 { _mm_store_si128((l.0.as_mut_ptr() as *mut __m128i).add(k), _mm_stream_load_si128(from.add(k) as *const _)); }
                    sum -= f64::from(std::hint::black_box(l).0[31]);
                }
                let stream = each(t);
                let mut big = vec![0u128; 4096];
                let t = Instant::now();
                for k in 0..4096 { _mm_store_si128((big.as_mut_ptr() as *mut __m128i).add(k), _mm_stream_load_si128((base as *const __m128i).add(k) as *const _)); }
                let bulk = t.elapsed().as_secs_f64() * 1e6;
                std::hint::black_box(&big);
                context.Unmap(&buffer, 0);
                println!("MEDIDA {round}: Map+Unmap {map:.2} us; 128 bytes simples {plain:.2} us; por linhas {stream:.2} us; 64 KB por linhas {bulk:.0} us; confere {}", sum == 0.0);
            }
        }
    }

    /// What working out whose piece each draw is costs a frame, the truck and trailer among a town's objects
    /// (`cargo test --release -p westplay-plugin the_drops_cost -- --ignored --nocapture`).
    #[test]
    #[ignore = "a measurement"]
    fn the_drops_cost_of_matching_each_draw() {
        let pose = |z: f64| VehiclePose::new([1000.0, 20.0, 2000.0 + z], 0.1, 0.0, 0.0);
        let units = [pose(0.0), pose(6.0)];
        let mut poses = [None; 5];
        let mut boxes = [None; 5];
        for u in 0..2 {
            poses[u] = Some(units[u]);
            boxes[u] = Some(([-1.3, 0.3, -3.5], [1.3, 3.6, if u == 0 { 3.5 } else { 11.0 }]));
        }
        *POSES_SNAPSHOT.lock().unwrap() = poses;
        *BOXES_SNAPSHOT.lock().unwrap() = boxes;
        *VEHICLE_AXES.lock().unwrap() = units.iter().map(|p| p.axes).collect();
        let hubs: Vec<[f32; 3]> = (0..6).map(|i| [if i % 2 == 0 { 1.0 } else { -1.0 }, 0.5, i as f32 - 2.0]).collect();
        *WHEELS_SNAPSHOT.lock().unwrap() = [hubs.clone(), hubs, Vec::new(), Vec::new(), Vec::new()];
        let cam = [1006.0, 23.0, 2012.0];
        *CAM_AT_GBUFFER.lock().unwrap() = Some(cam);
        GBUFFER_CAM_FROZEN.store(true, Ordering::Release);
        crate::dirt::force_rain_drops_for_test();
        let view = VehiclePose::new([0.0; 3], 0.6, -0.1, 0.0);
        let rot: M3 = std::array::from_fn(|r| view.axes[r]);
        let proj: M4 = [[1.2, 0.0, 0.0, 0.0], [0.0, 2.1, 0.0, 0.0], [0.0, 0.0, 0.0, 0.1], [0.0, 0.0, -1.0, 0.0]];
        let block = |origin: [f64; 3], heading: f32| -> [f32; 32] {
            let mv = crate::brake_smoke::math::analytical_mv(&VehiclePose::new(origin, heading, 0.0, 0.0), cam, &rot);
            let mvp: M4 = std::array::from_fn(|r| std::array::from_fn(|c| (0..4).map(|k| proj[r][k] * mv[k][c]).sum()));
            std::array::from_fn(|i| if i < 16 { mv[i / 4][i % 4] } else { mvp[i / 4 - 4][i % 4] })
        };
        let mut blocks = vec![block([1000.0, 20.0, 2000.0], 0.1); 40];
        blocks.extend(vec![block([1000.0, 20.0, 2006.0], 0.1); 40]);
        for i in 0..160 {
            blocks.push(block([1000.0 + f64::from(i % 3) - 1.0, 21.0, 1998.0 + f64::from(i % 14)], 0.1));
        }
        for i in 0..1000 {
            let a = f64::from(i) * 0.7;
            let far = 25.0 + f64::from(i % 150);
            blocks.push(block([1000.0 + a.cos() * far, 20.0, 2000.0 + a.sin() * far], (i % 8) as f32 / 8.0));
        }
        let (mut ours, mut best) = (Vec::new(), f64::INFINITY);
        for frame in 0..60 {
            ours.clear();
            WORLD_VOTES.lock().unwrap().clear();
            VEHICLE_VOTES.lock().unwrap().clear();
            clear_unit_mvs();
            PASS_WORLD_BLOCKS.store(2, Ordering::Relaxed);
            PRESENTS.fetch_add(1, Ordering::Relaxed);
            let start = Instant::now();
            for b in &blocks {
                // SAFETY: no context.
                unsafe { match_block(std::ptr::null_mut(), b) };
                ours.push(crate::dirt_render::current_piece_for_test());
            }
            if frame > 5 {
                best = best.min(start.elapsed().as_secs_f64());
            }
        }
        let count = |range: std::ops::Range<usize>| ours[range].iter().filter(|p| p.is_some()).count();
        let sum = ours.iter().flatten().fold(0u64, |a, (u, w)| a.wrapping_mul(31) + u64::from(*u) * 2 + u64::from(*w));
        println!(
            "MEDIDA: {:.2} ms um quadro de {} desenhos ({:.2} us cada); nossas {} de 240, do mundo {} de 1000, soma {sum:x}",
            best * 1e3,
            blocks.len(),
            best * 1e6 / blocks.len() as f64,
            count(0..240),
            count(240..1240),
        );
        assert!(count(0..240) > 200, "the truck's pieces are found");
    }

    #[test]
    fn a_piece_the_tests_matched_is_recalled_by_its_place_and_turn() {
        let pose = VehiclePose::new([100.0, 5.0, -40.0], 0.3, 0.0, 0.0);
        let mut poses = [None; 5];
        poses[0] = Some(pose);
        let mut boxes = [None; 5];
        boxes[0] = Some(([-1.0, 0.3, -3.0], [1.0, 3.8, 4.0]));
        let view_rot = tilted_axes(-0.8, 0.1, 0.0);
        // A cab panel turned 2° in the truck, its pivot 2.7 m up, 1 m ahead.
        let tilt = tilted_axes(0.0, 0.035, 0.0);
        let world_from_piece = mul3(&std::array::from_fn(|r| std::array::from_fn(|c| pose.axes[c][r])), &tilt);
        let rot = mul3(&view_rot, &world_from_piece);
        let at = pose.local_to_world([0.0, 2.7, -1.0]);
        assert!(!remember_piece(0, false, &pose, at, &view_rot, &rot));
        assert_eq!(recall_piece(&poses, &boxes, at, &view_rot, &rot), Some((0, false)));
        // The cab bounced 10 cm and the game lagged 0.4 m: still it.
        let moved = pose.local_to_world([0.0, 2.8, -0.6]);
        assert_eq!(recall_piece(&poses, &boxes, moved, &view_rot, &rot), Some((0, false)));
        // A metre aside, or turned 30°: not it.
        let aside = pose.local_to_world([1.0, 2.7, -1.0]);
        assert_eq!(recall_piece(&poses, &boxes, aside, &view_rot, &rot), None);
        let turned = mul3(&view_rot, &mul3(&world_from_piece, &tilted_axes(0.52, 0.0, 0.0)));
        assert_eq!(recall_piece(&poses, &boxes, at, &view_rot, &turned), None);
    }

    #[test]
    fn a_part_by_a_hub_keeps_what_it_was_taken_for_most() {
        let pose = VehiclePose::new([10.0, 2.0, 30.0], 1.1, 0.0, 0.0);
        let mut poses = [None; 5];
        poses[3] = Some(pose);
        let mut boxes = [None; 5];
        boxes[3] = Some(([-1.0, 0.3, -1.0], [1.0, 3.8, 9.0]));
        let view_rot = tilted_axes(0.4, 0.05, 0.0);
        let rot = mul3(&view_rot, &std::array::from_fn(|r| std::array::from_fn(|c| pose.axes[c][r])));
        let at = pose.local_to_world([0.9, 0.55, 6.2]);
        // Taken for the body four frames, then for a wheel one: still the body.
        for _ in 0..4 {
            assert!(!remember_piece(3, false, &pose, at, &view_rot, &rot));
        }
        assert!(!remember_piece(3, true, &pose, at, &view_rot, &rot));
        assert_eq!(recall_piece(&poses, &boxes, at, &view_rot, &rot), Some((3, false)));
        // A wheel from then on: it turns once the wheel's votes pass the body's.
        let mut last = false;
        for _ in 0..6 {
            last = remember_piece(3, true, &pose, at, &view_rot, &rot);
        }
        assert!(last);
    }
}
