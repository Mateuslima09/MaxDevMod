//! Adaptive truck/trailer connector anchor calculation and procedural 3D spiral hose mesh builder.
//!
//! Anchors the cab and trailer hose panels directly from the real fifth-wheel (`truck_hook`) and
//! trailer kingpin (`trailer.hook`) telemetry so hoses sit at true chassis/catwalk height right
//! between the rear of the cab and the front bulkhead of the trailer (matching the game's real
//! cable gap across cabover, conventional, and modded trucks).

use std::f32::consts::TAU;

use crate::brake_smoke::math::VehiclePose;
use crate::telemetry::{Trailer, Truck};

use super::alignment::{add3, dist3, dot3, normalize3, scale3, sub3};
use super::state::{FeedbackKind, HoseGameState, HoseKind, HoseMode, LineStatus};

/// Single 3D vertex in camera-relative coordinates (avoids float32 jitter at large world coords).
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct HoseVertex {
    pub pos: [f32; 3],
    pub normal: [f32; 3],
    pub color: [f32; 4],
}

/// World-space anchors for the cab panel, trailer panel, and resting holders for the current vehicles.
#[derive(Clone, Debug)]
pub struct HoseRig {
    /// World midpoint of the gap between cab back and trailer front.
    pub gap_center: [f64; 3],
    /// Truck right (+X), up (+Y), and backward (+Z) unit axes in world space.
    pub truck_right: [f64; 3],
    pub truck_up: [f64; 3],
    pub truck_back: [f64; 3],
    /// Cab panel center in world space.
    pub cab_panel: [f64; 3],
    /// Trailer panel center in world space.
    pub trailer_panel: [f64; 3],
    /// Outward unit normal of the trailer front panel (points roughly forward toward the cab).
    pub trailer_normal: [f64; 3],
    /// Fixed origin of each hose at the cab back panel `[Red, Yellow, Electric]`.
    pub cab_origins: [[f64; 3]; 3],
    /// Dummy holder resting positions on the cab back `[Red, Yellow, Electric]`.
    pub cab_rest: [[f64; 3]; 3],
    /// Target sockets on the trailer front panel `[Red, Yellow, Electric]`.
    pub trailer_sockets: [[f64; 3]; 3],
}

impl HoseRig {
    /// Computes adaptive connector anchors from the live `Truck` and `Trailer` geometry.
    pub fn from_vehicles(truck: &Truck, trailer: &Trailer) -> Self {
        let truck_pose = VehiclePose::new(truck.position, truck.heading, truck.pitch, truck.roll);
        let truck_right = [
            f64::from(truck_pose.axes[0][0]),
            f64::from(truck_pose.axes[0][1]),
            f64::from(truck_pose.axes[0][2]),
        ];
        let truck_up = [
            f64::from(truck_pose.axes[1][0]),
            f64::from(truck_pose.axes[1][1]),
            f64::from(truck_pose.axes[1][2]),
        ];
        let truck_back = [
            f64::from(truck_pose.axes[2][0]),
            f64::from(truck_pose.axes[2][1]),
            f64::from(truck_pose.axes[2][2]),
        ];

        // Real fifth-wheel hook in truck chassis coordinates (ETS2/ATS: +Z is rear, +Y is up).
        let hook = crate::telemetry::truck_hook().unwrap_or([0.0, 1.12, truck.head[2] + 3.6]);
        let hook_y = hook[1].clamp(0.85, 1.55);
        let hook_z = hook[2];

        // Real trailer hoses sit just above the fifth wheel / catwalk deck (not up at the cab window!).
        let cab_y = hook_y + 0.16;
        let tr_y_local_fallback = hook_y + 0.22;
        // Slightly left-of-center on the chassis (matches ETS2/ATS real suzie-coil placement).
        let lateral_x = -0.10f32;

        // 1. Locate the real front bulkhead of the trailer from `trailer.hook` (kingpin).
        let (trailer_panel, trailer_normal, trailer_right, trailer_up) = if trailer.placed {
            let tr_pose = VehiclePose::new(trailer.position, trailer.heading, trailer.pitch, trailer.roll);
            let tr_hook = trailer.hook.unwrap_or([0.0, hook_y, -3.8]);
            // The trailer's front bulkhead / air-line manifold sits ~0.85 m ahead of its kingpin.
            let front_z = tr_hook[2] - 0.85;
            let tr_y = (tr_hook[1] + 0.22).clamp(1.0, 1.80);
            let tr_panel = tr_pose.local_to_world([lateral_x, tr_y, front_z]);
            let tr_normal = [
                -f64::from(tr_pose.axes[2][0]),
                -f64::from(tr_pose.axes[2][1]),
                -f64::from(tr_pose.axes[2][2]),
            ];
            let tr_right = [
                f64::from(tr_pose.axes[0][0]),
                f64::from(tr_pose.axes[0][1]),
                f64::from(tr_pose.axes[0][2]),
            ];
            let tr_up = [
                f64::from(tr_pose.axes[1][0]),
                f64::from(tr_pose.axes[1][1]),
                f64::from(tr_pose.axes[1][2]),
            ];
            // Validate trailer panel is reasonably close to the truck's fifth wheel (< 3.5 m).
            let hook_world = truck_pose.local_to_world(hook);
            if dist3(hook_world, tr_panel) <= 3.5 {
                (tr_panel, normalize3(tr_normal), tr_right, tr_up)
            } else {
                let fallback = truck_pose.local_to_world([lateral_x, tr_y_local_fallback, hook_z - 0.85]);
                (fallback, scale3(truck_back, -1.0), truck_right, truck_up)
            }
        } else {
            let fallback = truck_pose.local_to_world([lateral_x, tr_y_local_fallback, hook_z - 0.85]);
            (fallback, scale3(truck_back, -1.0), truck_right, truck_up)
        };

        // 2. Place the cab rear connector right behind the cab sleeper/fairing, facing the trailer panel.
        // Project trailer_panel onto the truck's longitudinal (+Z) axis to measure the real gap.
        let tr_rel_z = dot3(sub3(trailer_panel, truck.position), truck_back) as f32;
        // Standard cable span across the catwalk between cab rear and trailer bulkhead is ~1.10 m.
        // Never place it forward of `head[2] + 1.35` (which would land inside the sleeper door!).
        let min_cab_back = (truck.head[2] + 1.35).min(tr_rel_z - 0.72);
        let ideal_cab_back = (tr_rel_z - 1.08).clamp(min_cab_back, tr_rel_z - 0.70);
        let cab_panel = truck_pose.local_to_world([lateral_x, cab_y, ideal_cab_back]);

        // Compact, realistic connector layout (Red upper-left, Yellow lower-left, Electric right/middle).
        let line_offsets: [(f64, f64); 3] = [
            (-0.055, 0.065),  // Red (emergency)
            (-0.055, -0.045), // Yellow (service brake)
            (0.060, 0.010),   // Electric (7-pin power)
        ];

        let mut cab_origins = [[0.0; 3]; 3];
        let mut cab_rest = [[0.0; 3]; 3];
        let mut trailer_sockets = [[0.0; 3]; 3];

        for i in 0..3 {
            let (ox, oy) = line_offsets[i];
            let cab_off = add3(scale3(truck_right, ox), scale3(truck_up, oy));
            cab_origins[i] = add3(add3(cab_panel, cab_off), scale3(truck_back, 0.035));
            // Resting dummy holders sit neatly just below the cab outlets above the catwalk.
            cab_rest[i] = add3(
                add3(cab_panel, add3(scale3(truck_right, ox * 1.2), scale3(truck_up, oy - 0.18))),
                scale3(truck_back, 0.14),
            );

            let tr_off = add3(scale3(trailer_right, ox), scale3(trailer_up, oy));
            trailer_sockets[i] = add3(add3(trailer_panel, tr_off), scale3(trailer_normal, 0.035));
        }

        let gap_center = scale3(add3(cab_panel, trailer_panel), 0.5);

        Self {
            gap_center,
            truck_right,
            truck_up,
            truck_back,
            cab_panel,
            trailer_panel,
            trailer_normal,
            cab_origins,
            cab_rest,
            trailer_sockets,
        }
    }
}

/// Builds the complete 3D triangle list (camera-relative) for the compact mounting brackets,
/// sockets, alignment guide rings, spiral hoses, and gladhand connectors.
pub fn build_scene_mesh(state: &HoseGameState, rig: &HoseRig, cam_world: [f64; 3]) -> Vec<HoseVertex> {
    let mut verts = Vec::with_capacity(9500);
    let to_rel = |w: [f64; 3]| -> [f32; 3] {
        [(w[0] - cam_world[0]) as f32, (w[1] - cam_world[1]) as f32, (w[2] - cam_world[2]) as f32]
    };

    // 1. Compact, realistic metal manifold brackets (not oversized blocks).
    let bracket_col = [0.13, 0.14, 0.16, 1.0];
    append_box(
        &mut verts,
        to_rel(rig.cab_panel),
        as_f32(rig.truck_right),
        as_f32(rig.truck_up),
        as_f32(rig.truck_back),
        [0.125, 0.105, 0.022],
        bracket_col,
    );
    append_box(
        &mut verts,
        to_rel(rig.trailer_panel),
        as_f32(rig.truck_right),
        as_f32(rig.truck_up),
        as_f32(scale3(rig.trailer_normal, -1.0)),
        [0.13, 0.105, 0.024],
        bracket_col,
    );

    // 2. Cab outlet fittings & Trailer target sockets + alignment guide rings.
    for kind in HoseKind::ALL {
        let i = kind as usize;
        let col = kind.connector_rgb();
        let socket_col = [col[0], col[1], col[2], 1.0];

        // Cab fixed fitting + metallic collar.
        append_cylinder(
            &mut verts,
            to_rel(add3(rig.cab_origins[i], scale3(rig.truck_back, -0.025))),
            to_rel(add3(rig.cab_origins[i], scale3(rig.truck_back, 0.032))),
            0.019,
            10,
            socket_col,
        );

        // Trailer target socket.
        let socket_w = rig.trailer_sockets[i];
        let is_target_for_drag = state.active_hose == Some(kind) && state.mode == HoseMode::Connect;
        let ring_col = if let Some(fb) = state.feedback
            && fb.target_socket == Some(kind)
            && fb.kind == FeedbackKind::WrongSocket
        {
            Some([0.96, 0.18, 0.18, 0.96])
        } else if is_target_for_drag {
            let align = state.lines[i].alignment;
            if align >= 0.42 {
                Some([0.14, 0.94, 0.36, 0.96])
            } else {
                Some([0.98, 0.85, 0.22, 0.90])
            }
        } else {
            None
        };

        append_cylinder(
            &mut verts,
            to_rel(add3(socket_w, scale3(rig.trailer_normal, -0.025))),
            to_rel(add3(socket_w, scale3(rig.trailer_normal, 0.026))),
            0.024,
            12,
            socket_col,
        );

        // Metallic flange ring around socket (expands into glowing alignment ring when dragging).
        let flange_col = ring_col.unwrap_or([0.62, 0.65, 0.70, 1.0]);
        let flange_r = if ring_col.is_some() { 0.044 } else { 0.030 };
        append_ring(
            &mut verts,
            to_rel(add3(socket_w, scale3(rig.trailer_normal, 0.022))),
            as_f32(rig.trailer_normal),
            flange_r,
            0.006,
            16,
            flange_col,
        );
    }

    // 3. The three dynamic 3D spiral hoses + movable gladhand/plug tips.
    for kind in HoseKind::ALL {
        let i = kind as usize;
        let line = &state.lines[i];
        let start = to_rel(rig.cab_origins[i]);
        let end = to_rel(line.tip_world);
        let hovered = state.hovered == Some(kind);
        let active = state.active_hose == Some(kind);

        let base_rgb = kind.hose_rgb();
        let boost = if active { 1.24 } else if hovered { 1.14 } else { 1.0 };
        let hose_col = [
            (base_rgb[0] * boost).min(1.0),
            (base_rgb[1] * boost).min(1.0),
            (base_rgb[2] * boost).min(1.0),
            1.0,
        ];

        // Realistic catenary sag: deeper when resting/relaxed, tauter when stretched across the gap.
        let span = dist3(rig.cab_origins[i], line.tip_world) as f32;
        let taut = ((span - 0.50) / 1.05).clamp(0.0, 1.0);
        let base_sag = if line.status == LineStatus::Resting {
            0.16
        } else {
            0.28 - taut * 0.16
        };
        let sag = (base_sag + line.settle_bounce * 0.05).max(0.04);
        // Realistic rubber/nylon suzie coil proportions.
        let coil_radius = match kind {
            HoseKind::Electric => 0.022 - taut * 0.005,
            _ => 0.036 - taut * 0.011,
        };
        let tube_radius = match kind {
            HoseKind::Electric => 0.0068,
            _ => 0.0085,
        };
        let turns = match kind {
            HoseKind::Electric => 17.0,
            _ => 24.0,
        };

        append_spiral_hose(&mut verts, start, end, sag, coil_radius, tube_radius, turns, hose_col);

        // Movable gladhand / electric plug connector + steel collar at `end`.
        let conn_rgb = kind.connector_rgb();
        let conn_col = [
            (conn_rgb[0] * boost).min(1.0),
            (conn_rgb[1] * boost).min(1.0),
            (conn_rgb[2] * boost).min(1.0),
            1.0,
        ];
        let dir = normalize_f32([end[0] - start[0], end[1] - start[1], end[2] - start[2]]);
        let tip_back = [end[0] - dir[0] * 0.068, end[1] - dir[1] * 0.068, end[2] - dir[2] * 0.068];
        let tip_mid = [end[0] - dir[0] * 0.012, end[1] - dir[1] * 0.012, end[2] - dir[2] * 0.012];
        let tip_front = [end[0] + dir[0] * 0.020, end[1] + dir[1] * 0.020, end[2] + dir[2] * 0.020];
        append_cylinder(&mut verts, tip_back, tip_mid, 0.017, 10, conn_col);
        append_cylinder(&mut verts, tip_mid, tip_front, 0.020, 10, [0.72, 0.75, 0.78, 1.0]);

        // Clear grab halo on hovered/active tip.
        if hovered || active {
            let halo_col = if active { [1.0, 0.95, 0.72, 0.95] } else { [1.0, 1.0, 1.0, 0.88] };
            append_ring(&mut verts, end, dir, 0.036, 0.005, 14, halo_col);
        }
    }

    verts
}

/// Generates a 3D helical coil tube along a catenary curve between `start` and `end`.
#[allow(clippy::too_many_arguments)]
fn append_spiral_hose(
    out: &mut Vec<HoseVertex>,
    start: [f32; 3],
    end: [f32; 3],
    sag: f32,
    coil_radius: f32,
    tube_radius: f32,
    turns: f32,
    color: [f32; 4],
) {
    const STEPS: usize = 112;
    const SIDES: usize = 6;

    let mut pts = [[0.0f32; 3]; STEPS + 1];
    let chord = [end[0] - start[0], end[1] - start[1], end[2] - start[2]];
    let tangent_main = normalize_f32(chord);
    let up_ref = if tangent_main[1].abs() > 0.92 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] };
    let side_a = normalize_f32(cross_f32(tangent_main, up_ref));
    let side_b = normalize_f32(cross_f32(side_a, tangent_main));

    for (k, pt) in pts.iter_mut().enumerate() {
        let t = k as f32 / STEPS as f32;
        let droop = 4.0 * t * (1.0 - t) * sag;
        let cx = start[0] + chord[0] * t;
        let cy = start[1] + chord[1] * t - droop;
        let cz = start[2] + chord[2] * t;

        // Smooth straight pigtails at both ends so the coils flow cleanly into the connectors.
        let env = ((t * 8.0).min(1.0) * (((1.0 - t) * 8.0).min(1.0))).clamp(0.0, 1.0);
        let r = coil_radius * env;
        let angle = t * turns * TAU;
        let ca = angle.cos() * r;
        let sa = angle.sin() * r;

        *pt = [
            cx + side_a[0] * ca + side_b[0] * sa,
            cy + side_a[1] * ca + side_b[1] * sa,
            cz + side_a[2] * ca + side_b[2] * sa,
        ];
    }

    let mut prev_ring = [[0.0f32; 3]; SIDES];
    let mut prev_norm = [[0.0f32; 3]; SIDES];

    for k in 0..=STEPS {
        let tang = if k == 0 {
            normalize_f32(sub_f32(pts[1], pts[0]))
        } else if k == STEPS {
            normalize_f32(sub_f32(pts[STEPS], pts[STEPS - 1]))
        } else {
            normalize_f32(sub_f32(pts[k + 1], pts[k - 1]))
        };
        let ref_v = if tang[1].abs() > 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] };
        let u = normalize_f32(cross_f32(tang, ref_v));
        let v = normalize_f32(cross_f32(u, tang));

        let mut ring = [[0.0f32; 3]; SIDES];
        let mut norms = [[0.0f32; 3]; SIDES];
        for s in 0..SIDES {
            let a = s as f32 * TAU / SIDES as f32;
            let n = [u[0] * a.cos() + v[0] * a.sin(), u[1] * a.cos() + v[1] * a.sin(), u[2] * a.cos() + v[2] * a.sin()];
            norms[s] = n;
            ring[s] = [
                pts[k][0] + n[0] * tube_radius,
                pts[k][1] + n[1] * tube_radius,
                pts[k][2] + n[2] * tube_radius,
            ];
        }

        if k > 0 {
            for s in 0..SIDES {
                let s1 = (s + 1) % SIDES;
                let a = HoseVertex { pos: prev_ring[s], normal: prev_norm[s], color };
                let b = HoseVertex { pos: prev_ring[s1], normal: prev_norm[s1], color };
                let c = HoseVertex { pos: ring[s1], normal: norms[s1], color };
                let d = HoseVertex { pos: ring[s], normal: norms[s], color };
                out.extend_from_slice(&[a, b, c, a, c, d]);
            }
        }
        prev_ring = ring;
        prev_norm = norms;
    }
}

fn append_cylinder(
    out: &mut Vec<HoseVertex>,
    p0: [f32; 3],
    p1: [f32; 3],
    radius: f32,
    sides: usize,
    color: [f32; 4],
) {
    let axis = normalize_f32(sub_f32(p1, p0));
    let ref_v = if axis[1].abs() > 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] };
    let u = normalize_f32(cross_f32(axis, ref_v));
    let v = normalize_f32(cross_f32(u, axis));

    for s in 0..sides {
        let a0 = s as f32 * TAU / sides as f32;
        let a1 = (s + 1) as f32 * TAU / sides as f32;
        let n0 = [u[0] * a0.cos() + v[0] * a0.sin(), u[1] * a0.cos() + v[1] * a0.sin(), u[2] * a0.cos() + v[2] * a0.sin()];
        let n1 = [u[0] * a1.cos() + v[0] * a1.sin(), u[1] * a1.cos() + v[1] * a1.sin(), u[2] * a1.cos() + v[2] * a1.sin()];
        let v00 = [p0[0] + n0[0] * radius, p0[1] + n0[1] * radius, p0[2] + n0[2] * radius];
        let v01 = [p0[0] + n1[0] * radius, p0[1] + n1[1] * radius, p0[2] + n1[2] * radius];
        let v10 = [p1[0] + n0[0] * radius, p1[1] + n0[1] * radius, p1[2] + n0[2] * radius];
        let v11 = [p1[0] + n1[0] * radius, p1[1] + n1[1] * radius, p1[2] + n1[2] * radius];
        out.extend_from_slice(&[
            HoseVertex { pos: v00, normal: n0, color },
            HoseVertex { pos: v01, normal: n1, color },
            HoseVertex { pos: v11, normal: n1, color },
            HoseVertex { pos: v00, normal: n0, color },
            HoseVertex { pos: v11, normal: n1, color },
            HoseVertex { pos: v10, normal: n0, color },
        ]);
        out.extend_from_slice(&[
            HoseVertex { pos: p1, normal: axis, color },
            HoseVertex { pos: v10, normal: axis, color },
            HoseVertex { pos: v11, normal: axis, color },
        ]);
    }
}

fn append_ring(
    out: &mut Vec<HoseVertex>,
    center: [f32; 3],
    normal: [f32; 3],
    radius: f32,
    thickness: f32,
    sides: usize,
    color: [f32; 4],
) {
    let n = normalize_f32(normal);
    let ref_v = if n[1].abs() > 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] };
    let u = normalize_f32(cross_f32(n, ref_v));
    let v = normalize_f32(cross_f32(u, n));
    let r_in = (radius - thickness).max(0.004);
    let r_out = radius + thickness;

    for s in 0..sides {
        let a0 = s as f32 * TAU / sides as f32;
        let a1 = (s + 1) as f32 * TAU / sides as f32;
        let d0 = [u[0] * a0.cos() + v[0] * a0.sin(), u[1] * a0.cos() + v[1] * a0.sin(), u[2] * a0.cos() + v[2] * a0.sin()];
        let d1 = [u[0] * a1.cos() + v[0] * a1.sin(), u[1] * a1.cos() + v[1] * a1.sin(), u[2] * a1.cos() + v[2] * a1.sin()];
        let p_in0 = [center[0] + d0[0] * r_in, center[1] + d0[1] * r_in, center[2] + d0[2] * r_in];
        let p_in1 = [center[0] + d1[0] * r_in, center[1] + d1[1] * r_in, center[2] + d1[2] * r_in];
        let p_out0 = [center[0] + d0[0] * r_out, center[1] + d0[1] * r_out, center[2] + d0[2] * r_out];
        let p_out1 = [center[0] + d1[0] * r_out, center[1] + d1[1] * r_out, center[2] + d1[2] * r_out];
        out.extend_from_slice(&[
            HoseVertex { pos: p_in0, normal: n, color },
            HoseVertex { pos: p_out0, normal: n, color },
            HoseVertex { pos: p_out1, normal: n, color },
            HoseVertex { pos: p_in0, normal: n, color },
            HoseVertex { pos: p_out1, normal: n, color },
            HoseVertex { pos: p_in1, normal: n, color },
        ]);
    }
}

fn append_box(
    out: &mut Vec<HoseVertex>,
    center: [f32; 3],
    rx: [f32; 3],
    ry: [f32; 3],
    rz: [f32; 3],
    half: [f32; 3],
    color: [f32; 4],
) {
    let pt = |sx: f32, sy: f32, sz: f32| -> [f32; 3] {
        [
            center[0] + rx[0] * sx * half[0] + ry[0] * sy * half[1] + rz[0] * sz * half[2],
            center[1] + rx[1] * sx * half[0] + ry[1] * sy * half[1] + rz[1] * sz * half[2],
            center[2] + rx[2] * sx * half[0] + ry[2] * sy * half[1] + rz[2] * sz * half[2],
        ]
    };
    let faces: [([f32; 3], [[f32; 3]; 4]); 6] = [
        (rz, [pt(-1.0, -1.0, 1.0), pt(1.0, -1.0, 1.0), pt(1.0, 1.0, 1.0), pt(-1.0, 1.0, 1.0)]),
        ([-rz[0], -rz[1], -rz[2]], [pt(1.0, -1.0, -1.0), pt(-1.0, -1.0, -1.0), pt(-1.0, 1.0, -1.0), pt(1.0, 1.0, -1.0)]),
        (rx, [pt(1.0, -1.0, 1.0), pt(1.0, -1.0, -1.0), pt(1.0, 1.0, -1.0), pt(1.0, 1.0, 1.0)]),
        ([-rx[0], -rx[1], -rx[2]], [pt(-1.0, -1.0, -1.0), pt(-1.0, -1.0, 1.0), pt(-1.0, 1.0, 1.0), pt(-1.0, 1.0, -1.0)]),
        (ry, [pt(-1.0, 1.0, 1.0), pt(1.0, 1.0, 1.0), pt(1.0, 1.0, -1.0), pt(-1.0, 1.0, -1.0)]),
        ([-ry[0], -ry[1], -ry[2]], [pt(-1.0, -1.0, -1.0), pt(1.0, -1.0, -1.0), pt(1.0, -1.0, 1.0), pt(-1.0, -1.0, 1.0)]),
    ];
    for (n, q) in faces {
        out.extend_from_slice(&[
            HoseVertex { pos: q[0], normal: n, color },
            HoseVertex { pos: q[1], normal: n, color },
            HoseVertex { pos: q[2], normal: n, color },
            HoseVertex { pos: q[0], normal: n, color },
            HoseVertex { pos: q[2], normal: n, color },
            HoseVertex { pos: q[3], normal: n, color },
        ]);
    }
}

#[inline]
fn as_f32(v: [f64; 3]) -> [f32; 3] {
    [v[0] as f32, v[1] as f32, v[2] as f32]
}

#[inline]
fn sub_f32(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

#[inline]
fn cross_f32(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

#[inline]
fn normalize_f32(v: [f32; 3]) -> [f32; 3] {
    let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if len > 1e-6 { [v[0] / len, v[1] / len, v[2] / len] } else { [0.0, 1.0, 0.0] }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spiral_hose_mesh_has_valid_triangles() {
        let mut verts = Vec::new();
        append_spiral_hose(&mut verts, [0.0, 1.3, 0.0], [0.0, 1.3, 1.1], 0.22, 0.035, 0.0085, 22.0, [0.8, 0.1, 0.1, 1.0]);
        assert!(verts.len() > 2500);
        assert_eq!(verts.len() % 3, 0);
        assert!(verts.iter().all(|v| v.pos.iter().all(|c| c.is_finite())));
    }
}
