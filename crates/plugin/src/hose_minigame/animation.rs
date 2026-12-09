//! Procedural spring-return, locking, and settling animations (`HoseAnimation`).

use super::alignment::{add3, dist3, scale3, sub3};
use super::geometry::HoseRig;
use super::state::{HoseGameState, HoseKind, LineStatus};

const RETURN_STIFFNESS: f64 = 68.0;
const RETURN_DAMPING: f64 = 13.5;
const LOCK_DURATION: f32 = 0.28;
const SETTLE_DECAY: f32 = 3.8;

/// Advances all hose tip physics, snap-lock animations, and post-connect settling by `dt` seconds.
pub fn step_animations(state: &mut HoseGameState, rig: &HoseRig, dt: f32) {
    let dt64 = f64::from(dt);
    for kind in HoseKind::ALL {
        let i = kind as usize;
        let line = &mut state.lines[i];
        let rest_pos = rig.cab_rest[i];
        let socket_pos = rig.trailer_sockets[i];

        match line.status {
            LineStatus::Resting => {
                line.tip_world = rest_pos;
                line.tip_vel = [0.0; 3];
                line.settle_bounce = 0.0;
            }
            LineStatus::Connected => {
                line.tip_world = socket_pos;
                line.tip_vel = [0.0; 3];
                line.settle_bounce = (line.settle_bounce - dt * SETTLE_DECAY).max(0.0);
            }
            LineStatus::Locking => {
                line.anim_t = (line.anim_t + dt / LOCK_DURATION).min(1.0);
                // Smoothly pull connector firmly into socket along socket normal.
                let push = (1.0 - line.anim_t) * 0.045;
                line.tip_world = add3(socket_pos, scale3(rig.trailer_normal, f64::from(push)));
                line.settle_bounce = (1.0 - line.anim_t * 0.45).max(0.0);
                if line.anim_t >= 1.0 {
                    line.status = LineStatus::Connected;
                    line.tip_world = socket_pos;
                }
            }
            LineStatus::Returning => {
                // Damped spring back to the cab's dummy holder.
                let delta = sub3(rest_pos, line.tip_world);
                for axis in 0..3 {
                    let acc = delta[axis] * RETURN_STIFFNESS - line.tip_vel[axis] * RETURN_DAMPING;
                    line.tip_vel[axis] += acc * dt64;
                    line.tip_world[axis] += line.tip_vel[axis] * dt64;
                }
                let speed =
                    (line.tip_vel[0].powi(2) + line.tip_vel[1].powi(2) + line.tip_vel[2].powi(2)).sqrt();
                if dist3(line.tip_world, rest_pos) < 0.015 && speed < 0.08 {
                    line.tip_world = rest_pos;
                    line.tip_vel = [0.0; 3];
                    line.status = LineStatus::Resting;
                }
            }
            LineStatus::Dragging | LineStatus::Unlocking => {
                // Driven directly by `interaction.rs` on each frame.
            }
        }
    }
}
