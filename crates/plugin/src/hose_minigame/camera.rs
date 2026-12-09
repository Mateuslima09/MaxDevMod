//! Lateral closeup camera positioning (`HoseGameCamera`), matching the reference photograph:
//! positioned beside the gap between the rear of the cab and the front of the trailer,
//! looking slightly inward across the red, yellow, and electric coiled hoses.

use super::alignment::{add3, normalize3, scale3, sub3};
use super::geometry::HoseRig;
use super::state::{HoseGameState, HosePhase};

/// Lateral distance (metres) from the hose centerline to the closeup camera (matches user's side photo).
const LATERAL_DIST: f64 = 1.88;
/// Slight longitudinal offset (metres) so both rear cab wall and front trailer bulkhead frame cleanly.
const BACK_BIAS: f64 = 0.04;
/// Slight vertical offset (metres) relative to the hose panel midpoint (eye slightly above catwalk/tanks).
const HEIGHT_BIAS: f64 = 0.14;
/// Blend speed (1/seconds) for smooth entry & exit camera easing.
const BLEND_SPEED: f32 = 3.2;

/// Target camera placement `(world_pos, yaw_rad, pitch_rad)` in ETS2/ATS walking-camera convention.
pub fn target_camera(rig: &HoseRig, view_side: f64) -> ([f64; 3], f32, f32) {
    let side = if view_side >= 0.0 { 1.0 } else { -1.0 };
    let cam_pos = add3(
        add3(rig.gap_center, scale3(rig.truck_right, side * LATERAL_DIST)),
        add3(scale3(rig.truck_back, BACK_BIAS), scale3(rig.truck_up, HEIGHT_BIAS)),
    );
    let look_target = add3(rig.gap_center, scale3(rig.truck_up, -0.08));
    let forward = normalize3(sub3(look_target, cam_pos));
    // SCS walking camera yaw: `atan2(-fx, -fz)` (0 faces -Z); pitch: `asin(fy)`.
    let yaw = (-forward[0]).atan2(-forward[2]) as f32;
    let pitch = forward[1].clamp(-0.95, 0.95).asin() as f32;
    (cam_pos, yaw, pitch)
}

/// Advances the smooth camera blend (`CameraIn` / `CameraOut`) and returns the interpolated
/// `(world_pos, yaw, pitch)` override while the minigame is active.
pub fn step_camera(state: &mut HoseGameState, rig: &HoseRig, dt: f32) -> Option<([f64; 3], f32, f32)> {
    match state.phase {
        HosePhase::Idle => return None,
        HosePhase::CameraIn => {
            state.cam_blend = (state.cam_blend + dt * BLEND_SPEED).min(1.0);
            if state.cam_blend >= 1.0 {
                state.phase = HosePhase::Playing;
            }
        }
        HosePhase::Playing => {
            state.cam_blend = 1.0;
        }
        HosePhase::CameraOut => {
            state.cam_blend = (state.cam_blend - dt * BLEND_SPEED).max(0.0);
            if state.cam_blend <= 0.0 {
                state.phase = HosePhase::Idle;
                return None;
            }
        }
    }

    let (t_pos, t_yaw, t_pitch) = target_camera(rig, state.view_side);
    let s = smoothstep(state.cam_blend);
    if let Some((s_pos, s_yaw, s_pitch)) = state.saved_cam {
        let pos = [
            s_pos[0] + (t_pos[0] - s_pos[0]) * f64::from(s),
            s_pos[1] + (t_pos[1] - s_pos[1]) * f64::from(s),
            s_pos[2] + (t_pos[2] - s_pos[2]) * f64::from(s),
        ];
        let yaw = lerp_angle(s_yaw, t_yaw, s);
        let pitch = s_pitch + (t_pitch - s_pitch) * s;
        Some((pos, yaw, pitch))
    } else {
        Some((t_pos, t_yaw, t_pitch))
    }
}

#[inline]
fn smoothstep(t: f32) -> f32 {
    let x = t.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

#[inline]
fn lerp_angle(a: f32, b: f32, t: f32) -> f32 {
    let mut diff = (b - a) % std::f32::consts::TAU;
    if diff > std::f32::consts::PI {
        diff -= std::f32::consts::TAU;
    } else if diff < -std::f32::consts::PI {
        diff += std::f32::consts::TAU;
    }
    a + diff * t
}
