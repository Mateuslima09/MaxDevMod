//! MAXDEV MOD — Independent 3D Hose Coupling & Uncoupling Minigame (`HoseMiniGame`).
//!
//! Provides a lateral closeup 3D view between the truck cab and trailer where the player manually
//! grabs, drags, aligns, and locks (or pulls to unlock) the Red (emergency), Yellow (service brake),
//! and Electric lines with the mouse. Required before trailer coupling/uncoupling completes.

pub mod alignment;
pub mod animation;
pub mod audio;
pub mod camera;
pub mod connection;
pub mod geometry;
pub mod interaction;
pub mod renderer;
pub mod state;
pub mod ui;

use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_BACK, VK_LBUTTON};

use crate::brake_smoke::math::{M3, M4};
use crate::log;

use self::connection::{all_done, expire_feedback};
use self::geometry::HoseRig;
pub use self::state::{HoseMode, HoseOutcome, HosePhase};
use self::state::{HoseGameState, HoseKind, HoseLineState};

/// Brief celebration/settlement pause (ms) after all 3 hoses finish before easing camera back.
const FINISH_HOLD: Duration = Duration::from_millis(650);
/// Mouse sensitivity converting DirectInput counts into normalized screen UV `(0..1)`.
const MOUSE_SENS: f32 = 0.00085;

static ACTIVE: AtomicBool = AtomicBool::new(false);
static MOUSE_DX: AtomicI32 = AtomicI32::new(0);
static MOUSE_DY: AtomicI32 = AtomicI32::new(0);
static MOUSE_LEFT: AtomicBool = AtomicBool::new(false);
static STATE: LazyLock<Mutex<HoseGameState>> = LazyLock::new(|| Mutex::new(HoseGameState::default()));

/// Fast lock-free check used by `input.rs`, `brake_smoke`, and `character`.
pub fn is_active() -> bool {
    ACTIVE.load(Ordering::Acquire)
}

/// Receives raw DirectInput mouse movement deltas from `input.rs` while active.
pub fn on_mouse_delta(dx: i32, dy: i32) {
    MOUSE_DX.fetch_add(dx, Ordering::AcqRel);
    MOUSE_DY.fetch_add(dy, Ordering::AcqRel);
}

/// Receives DirectInput left mouse button state from `input.rs` while active.
pub fn set_mouse_left(down: bool) {
    MOUSE_LEFT.store(down, Ordering::Release);
}

/// Starts a 3D hose coupling or uncoupling session.
///
/// `view_side`: `-1.0` for left (driver) side, `+1.0` for right side.
pub fn enter(mode: HoseMode, view_side: f64, saved_cam: Option<([f64; 3], f32, f32)>) {
    if crate::truckersmp::loaded() {
        return;
    }
    let truck = crate::telemetry::truck();
    let trailer = crate::telemetry::trailer();
    let rig = HoseRig::from_vehicles(&truck, &trailer);
    let initially_connected = mode == HoseMode::Disconnect;

    MOUSE_DX.store(0, Ordering::Release);
    MOUSE_DY.store(0, Ordering::Release);
    MOUSE_LEFT.store(false, Ordering::Release);

    let mut st = STATE.lock().unwrap_or_else(|e| e.into_inner());
    st.phase = HosePhase::CameraIn;
    st.mode = mode;
    st.outcome = HoseOutcome::Pending;
    st.view_side = if view_side >= 0.0 { 1.0 } else { -1.0 };
    st.cam_blend = 0.0;
    st.saved_cam = saved_cam;
    st.hovered = None;
    st.active_hose = None;
    st.feedback = None;
    st.completed_at = None;
    st.last_tick = Some(Instant::now());
    st.mouse_uv = [0.5, 0.52];
    st.mouse_down = false;
    st.mouse_was_down = false;
    for kind in HoseKind::ALL {
        let i = kind as usize;
        let tip = if initially_connected { rig.trailer_sockets[i] } else { rig.cab_rest[i] };
        st.lines[i] = HoseLineState::new(kind, initially_connected, tip);
    }
    ACTIVE.store(true, Ordering::Release);
    log!(
        "hose_minigame: entered ({mode:?}) truck_hook={:?} head={:?} trailer_hook={:?} cab={:.2?} tr={:.2?}",
        crate::telemetry::truck_hook(),
        truck.head,
        trailer.hook,
        rig.cab_panel,
        rig.trailer_panel
    );
}

/// Cancels the active session and eases the camera back without completing coupling/uncoupling.
pub fn cancel() {
    let mut st = STATE.lock().unwrap_or_else(|e| e.into_inner());
    if st.phase == HosePhase::Idle {
        return;
    }
    st.outcome = HoseOutcome::Cancelled;
    st.active_hose = None;
    st.phase = HosePhase::CameraOut;
    log!("hose_minigame: cancelled by player");
}

/// Polls and consumes the finished outcome (`Completed` or `Cancelled`) once the camera returns.
pub fn take_outcome() -> Option<HoseOutcome> {
    let mut st = STATE.lock().unwrap_or_else(|e| e.into_inner());
    if st.phase == HosePhase::Idle && st.outcome != HoseOutcome::Pending {
        let out = st.outcome;
        st.outcome = HoseOutcome::Pending;
        return Some(out);
    }
    None
}

/// Called from `character::mod` on the game frame thread to override camera 0 with the lateral
/// hose closeup view while the minigame is active.
pub fn camera_override() -> Option<([f64; 3], f32, f32)> {
    if !is_active() {
        return None;
    }
    let truck = crate::telemetry::truck();
    let trailer = crate::telemetry::trailer();
    let rig = HoseRig::from_vehicles(&truck, &trailer);
    let now = Instant::now();

    let mut st = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let dt = st
        .last_tick
        .replace(now)
        .map_or(1.0 / 60.0, |prev| now.saturating_duration_since(prev).as_secs_f32().clamp(0.001, 0.05));

    // BACKSPACE exits cleanly without opening the game's ESC pause menu (read via `really_down_vk`
    // so our own keyboard hook doesn't mask it from us).
    let back_down = crate::character::really_down_vk(VK_BACK.0);
    if back_down && matches!(st.phase, HosePhase::Playing | HosePhase::CameraIn) {
        st.outcome = HoseOutcome::Cancelled;
        st.active_hose = None;
        st.phase = HosePhase::CameraOut;
        log!("hose_minigame: exited via Backspace");
    }

    // Check completion hold timer.
    if st.phase == HosePhase::Playing {
        if all_done(&st) {
            let since = *st.completed_at.get_or_insert(now);
            if now.saturating_duration_since(since) >= FINISH_HOLD {
                st.outcome = HoseOutcome::Completed(st.mode);
                st.phase = HosePhase::CameraOut;
                log!("hose_minigame: completed ({:?})", st.mode);
            }
        } else {
            st.completed_at = None;
        }
    }

    let cam = camera::step_camera(&mut st, &rig, dt);
    if st.phase == HosePhase::Idle {
        ACTIVE.store(false, Ordering::Release);
    }
    cam
}

/// Called from `brake_smoke::on_present` with the captured frame camera matrices & daylight factor.
/// Updates mouse raycasting, hose physics, 3D spiral mesh rendering, minimalist HUD, and visible cursor.
///
/// # Safety
/// Must be called on the render thread inside `IDXGISwapChain::Present` with a live swapchain.
pub unsafe fn render_frame(
    swapchain: *mut c_void,
    rot: &M3,
    proj: &M4,
    cam_world: [f64; 3],
    daylight: f32,
) {
    if !is_active() {
        return;
    }
    let truck = crate::telemetry::truck();
    let trailer = crate::telemetry::trailer();
    let rig = HoseRig::from_vehicles(&truck, &trailer);
    let now = Instant::now();

    let dx = MOUSE_DX.swap(0, Ordering::AcqRel) as f32;
    let dy = MOUSE_DY.swap(0, Ordering::AcqRel) as f32;
    // Combine DirectInput left-button state with Win32 fallback so clicks always register.
    // SAFETY: Win32 key state query.
    let win_left = unsafe { (GetAsyncKeyState(i32::from(VK_LBUTTON.0)) as u16 & 0x8000) != 0 };
    let lbutton = MOUSE_LEFT.load(Ordering::Acquire) || win_left;

    let (verts, hud_snapshot) = {
        let mut st = STATE.lock().unwrap_or_else(|e| e.into_inner());
        if st.phase == HosePhase::Idle {
            ACTIVE.store(false, Ordering::Release);
            return;
        }
        st.mouse_uv[0] = (st.mouse_uv[0] + dx * MOUSE_SENS).clamp(0.01, 0.99);
        st.mouse_uv[1] = (st.mouse_uv[1] + dy * MOUSE_SENS * 1.45).clamp(0.01, 0.99);
        st.mouse_down = lbutton;
        expire_feedback(&mut st, now);

        if st.phase == HosePhase::Playing && st.completed_at.is_none() {
            interaction::step_interaction(&mut st, &rig, rot, proj, cam_world, now);
        }
        animation::step_animations(&mut st, &rig, 1.0 / 60.0);

        let verts = geometry::build_scene_mesh(&st, &rig, cam_world);
        let snap = (st.mode, st.hovered, st.active_hose, st.feedback, st.lines.clone(), st.mouse_uv);
        (verts, snap)
    };

    // SAFETY: live swapchain on render thread.
    unsafe { renderer::draw_3d(swapchain, rot, proj, daylight, &verts) };

    // Draw compact MaxDevMod HUD + crisp on-screen cursor.
    let mut hud_state = HoseGameState::default();
    hud_state.mode = hud_snapshot.0;
    hud_state.hovered = hud_snapshot.1;
    hud_state.active_hose = hud_snapshot.2;
    hud_state.feedback = hud_snapshot.3;
    hud_state.lines = hud_snapshot.4;
    hud_state.mouse_uv = hud_snapshot.5;
    let lang = crate::character::language();
    // SAFETY: live swapchain on render thread.
    unsafe { ui::draw_hud(swapchain, &hud_state, lang) };
}

/// Cleans up active state and GPU resources on plugin unload.
pub fn shutdown() {
    ACTIVE.store(false, Ordering::Release);
    *STATE.lock().unwrap_or_else(|e| e.into_inner()) = HoseGameState::default();
    renderer::reset();
    ui::reset();
}
