//! Mouse raycasting, drag-to-connect, and pull-to-disconnect interaction (`HoseInteraction`).
//!
//! Allows full bidirectional control during either session: the player can drag disconnected hoses
//! into their matching sockets AND pull already-connected hoses back out at any time before finishing.

use std::time::Instant;

use crate::brake_smoke::math::{M3, M4};

use super::alignment::{
    add3, dist3, dot3, evaluate_alignment, evaluate_unlock_pull, normalize3, scale3, sub3,
};
use super::audio::{self, HoseSfx};
use super::connection::{lock_hose, release_to_rest};
use super::geometry::HoseRig;
use super::state::{Feedback, FeedbackKind, HoseGameState, HoseKind, LineStatus};

/// Screen-space pick radius (fraction of viewport height) around a hose tip / connector.
const PICK_RADIUS_UV: f32 = 0.095;
/// Maximum stretch distance (metres) from the cab origin so the player cannot drag hoses infinitely far.
const MAX_HOSE_REACH: f64 = 2.45;

/// Updates hover, drag, alignment check, snap-lock, and pull-to-unlock from the current mouse state.
pub fn step_interaction(
    state: &mut HoseGameState,
    rig: &HoseRig,
    rot: &M3,
    proj: &M4,
    cam_world: [f64; 3],
    now: Instant,
) {
    let mouse_uv = state.mouse_uv;
    let down = state.mouse_down;
    let just_pressed = down && !state.mouse_was_down;
    let just_released = !down && state.mouse_was_down;
    state.mouse_was_down = down;

    // 1. Update hovered selectable hose when not actively dragging one.
    if state.active_hose.is_none() {
        state.hovered = pick_hovered_hose(state, mouse_uv, rot, proj, cam_world);
    }

    // 2. Grab either a resting hose (to connect) OR an already-connected hose (to disconnect).
    if just_pressed
        && state.active_hose.is_none()
        && let Some(kind) = state.hovered
    {
        let line = &mut state.lines[kind as usize];
        if matches!(line.status, LineStatus::Resting | LineStatus::Returning) {
            line.status = LineStatus::Dragging;
            line.tip_vel = [0.0; 3];
            state.active_hose = Some(kind);
            audio::play(HoseSfx::Grab);
        } else if line.status == LineStatus::Connected {
            line.status = LineStatus::Unlocking;
            line.unlock_progress = 0.0;
            state.active_hose = Some(kind);
            audio::play(HoseSfx::Grab);
        }
    }

    // 3. While holding a hose, intersect the mouse ray with the exact vertical plane of THAT hose's
    // target socket so placing the cursor over the socket aligns the tip to 0.00 m error.
    if let Some(kind) = state.active_hose {
        let i = kind as usize;
        let plane_anchor = rig.trailer_sockets[i];
        let is_unlocking = state.lines[i].status == LineStatus::Unlocking;

        if let Some(hit) = intersect_plane(mouse_uv, rot, proj, cam_world, plane_anchor, rig.truck_right) {
            let origin = rig.cab_origins[i];
            let delta = sub3(hit, origin);
            let len = dist3(hit, origin);
            let clamped = if len > MAX_HOSE_REACH {
                add3(origin, scale3(normalize3(delta), MAX_HOSE_REACH))
            } else {
                hit
            };

            if !is_unlocking {
                let check = evaluate_alignment(
                    kind,
                    clamped,
                    origin,
                    rig.trailer_sockets,
                    rig.trailer_normal,
                );
                let line = &mut state.lines[i];
                line.alignment = if check.matching_socket { check.score } else { 0.0 };
                if check.can_lock {
                    let target = rig.trailer_sockets[i];
                    line.tip_world = add3(scale3(clamped, 0.25), scale3(target, 0.75));
                } else {
                    line.tip_world = clamped;
                }

                if just_released {
                    if check.can_lock {
                        lock_hose(state, kind, rig.trailer_sockets[i], now);
                        audio::play(if kind == HoseKind::Electric {
                            HoseSfx::ElectricLock
                        } else {
                            HoseSfx::PneumaticLock
                        });
                    } else if let Some(wrong_sock) = check.nearest_socket
                        && wrong_sock != kind
                    {
                        release_to_rest(state, kind, Some(FeedbackKind::WrongSocket), now);
                        if let Some(fb) = state.feedback.as_mut() {
                            fb.target_socket = Some(wrong_sock);
                        }
                        audio::play(HoseSfx::Error);
                    } else {
                        release_to_rest(state, kind, Some(FeedbackKind::NotAligned), now);
                        audio::play(HoseSfx::Error);
                    }
                }
            } else {
                let socket = rig.trailer_sockets[i];
                let pull = evaluate_unlock_pull(clamped, socket);
                let line = &mut state.lines[i];
                line.unlock_progress = pull;
                let pull_offset = scale3(sub3(clamped, socket), 0.40 + f64::from(pull) * 0.45);
                line.tip_world = add3(socket, pull_offset);

                if pull >= 1.0 {
                    release_to_rest(state, kind, Some(FeedbackKind::Disconnected(kind)), now);
                    audio::play(HoseSfx::Disconnect);
                } else if just_released {
                    line.status = LineStatus::Connected;
                    line.tip_world = socket;
                    line.unlock_progress = 0.0;
                    state.active_hose = None;
                    state.feedback = Some(Feedback {
                        kind: FeedbackKind::NotAligned,
                        target_socket: Some(kind),
                        until: now + std::time::Duration::from_millis(900),
                    });
                    audio::play(HoseSfx::Error);
                }
            }
        } else if just_released {
            if is_unlocking {
                state.lines[i].status = LineStatus::Connected;
                state.lines[i].tip_world = rig.trailer_sockets[i];
                state.active_hose = None;
            } else {
                release_to_rest(state, kind, None, now);
            }
        }
    }
}

/// Finds the closest interactive hose tip (resting OR connected) to the mouse cursor.
fn pick_hovered_hose(
    state: &HoseGameState,
    mouse_uv: [f32; 2],
    rot: &M3,
    proj: &M4,
    cam_world: [f64; 3],
) -> Option<HoseKind> {
    let mut best: Option<(HoseKind, f32)> = None;
    for kind in HoseKind::ALL {
        let line = &state.lines[kind as usize];
        let selectable = matches!(
            line.status,
            LineStatus::Resting | LineStatus::Returning | LineStatus::Connected
        );
        if !selectable {
            continue;
        }
        if let Some([u, v]) = project_world_to_uv(line.tip_world, rot, proj, cam_world) {
            let d = (u - mouse_uv[0]).hypot(v - mouse_uv[1]);
            if d <= PICK_RADIUS_UV && best.is_none_or(|(_, bd)| d < bd) {
                best = Some((kind, d));
            }
        }
    }
    best.map(|(k, _)| k)
}

/// Projects a world-space point into `[0..1, 0..1]` screen UV using the captured view rotation & projection.
pub fn project_world_to_uv(world: [f64; 3], rot: &M3, proj: &M4, cam_world: [f64; 3]) -> Option<[f32; 2]> {
    let rx = (world[0] - cam_world[0]) as f32;
    let ry = (world[1] - cam_world[1]) as f32;
    let rz = (world[2] - cam_world[2]) as f32;
    let vx = rot[0][0] * rx + rot[0][1] * ry + rot[0][2] * rz;
    let vy = rot[1][0] * rx + rot[1][1] * ry + rot[1][2] * rz;
    let vz = rot[2][0] * rx + rot[2][1] * ry + rot[2][2] * rz;

    let cx = proj[0][0] * vx + proj[0][1] * vy + proj[0][2] * vz + proj[0][3];
    let cy = proj[1][0] * vx + proj[1][1] * vy + proj[1][2] * vz + proj[1][3];
    let cw = proj[3][0] * vx + proj[3][1] * vy + proj[3][2] * vz + proj[3][3];
    if cw <= 0.05 {
        return None;
    }
    let ndc_x = cx / cw;
    let ndc_y = cy / cw;
    Some([ndc_x * 0.5 + 0.5, 0.5 - ndc_y * 0.5])
}

/// Unprojects mouse UV `(0..1, 0..1)` into a world-space ray and intersects the vertical plane
/// passing through `plane_anchor` with normal `plane_n`.
fn intersect_plane(
    mouse_uv: [f32; 2],
    rot: &M3,
    proj: &M4,
    cam_world: [f64; 3],
    plane_anchor: [f64; 3],
    plane_n: [f64; 3],
) -> Option<[f64; 3]> {
    let ndc_x = mouse_uv[0] * 2.0 - 1.0;
    let ndc_y = 1.0 - mouse_uv[1] * 2.0;

    let fx = proj[0][0];
    let fy = proj[1][1];
    if fx.abs() < 1e-4 || fy.abs() < 1e-4 {
        return None;
    }
    let z_sign = if proj[3][2] < 0.0 { -1.0f32 } else { 1.0f32 };
    let v_dir = [ndc_x / fx, ndc_y / fy, z_sign];

    let wx = f64::from(rot[0][0] * v_dir[0] + rot[1][0] * v_dir[1] + rot[2][0] * v_dir[2]);
    let wy = f64::from(rot[0][1] * v_dir[0] + rot[1][1] * v_dir[1] + rot[2][1] * v_dir[2]);
    let wz = f64::from(rot[0][2] * v_dir[0] + rot[1][2] * v_dir[1] + rot[2][2] * v_dir[2]);
    let ray_dir = normalize3([wx, wy, wz]);

    let denom = dot3(ray_dir, plane_n);
    if denom.abs() < 1e-4 {
        return None;
    }
    let t = dot3(sub3(plane_anchor, cam_world), plane_n) / denom;
    if !(0.2..=8.0).contains(&t) {
        return None;
    }
    Some(add3(cam_world, scale3(ray_dir, t)))
}
