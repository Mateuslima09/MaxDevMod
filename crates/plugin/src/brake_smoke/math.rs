//! Pure 3D pose, matrix, AABB occlusion, and camera-extraction math shared by scene capture and smoke projection.

pub(crate) type M3 = [[f32; 3]; 3];
pub(crate) type M4 = [[f32; 4]; 4];

/// Maximum distance (metres) from the driver's head considered inside the cab (no main-view smoke/dirt/rain over dashboard).
pub(super) const CAB_CAMERA_MAX_DIST: f64 = 1.75;

pub(super) fn to_world(origin: [f64; 3], heading: f32, pitch: f32, roll: f32, local: [f32; 3]) -> [f64; 3] {
    let dir = rotate_to_world(heading, pitch, roll, local);
    [origin[0] + dir[0], origin[1] + dir[1], origin[2] + dir[2]]
}

/// Rotates a vehicle-local direction vector into world space.
pub(super) fn rotate_to_world(heading: f32, pitch: f32, roll: f32, local: [f32; 3]) -> [f64; 3] {
    let turn = |t: f32| f64::from(t) * std::f64::consts::TAU;
    let (h, p, r) = (turn(heading), turn(pitch), turn(roll));
    let [mut x, mut y, mut z] = local.map(f64::from);
    (x, y) = (x * r.cos() - y * r.sin(), x * r.sin() + y * r.cos());
    (y, z) = (y * p.cos() - z * p.sin(), y * p.sin() + z * p.cos());
    (x, z) = (x * h.cos() + z * h.sin(), -x * h.sin() + z * h.cos());
    [x, y, z]
}

/// Vehicle's world axes as rows `[right, up, back]` (`= R_vehicle^T`), matching `rear_camera::tilted_axes`.
pub(super) fn tilted_axes(heading: f32, pitch: f32, roll: f32) -> M3 {
    let (h, p, r) = (heading * std::f32::consts::TAU, pitch * std::f32::consts::TAU, roll * std::f32::consts::TAU);
    let turn_y = |v: [f32; 3]| [v[0] * h.cos() + v[2] * h.sin(), v[1], -v[0] * h.sin() + v[2] * h.cos()];
    let turn_x = |v: [f32; 3]| [v[0], v[1] * p.cos() - v[2] * p.sin(), v[1] * p.sin() + v[2] * p.cos()];
    let turn_z = |v: [f32; 3]| [v[0] * r.cos() - v[1] * r.sin(), v[0] * r.sin() + v[1] * r.cos(), v[2]];
    [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]].map(|v| turn_y(turn_x(turn_z(v))))
}

/// Whether the main camera is physically inside the cab (close to the driver's head and not outside the truck).
pub(super) fn camera_inside_cab(cam: [f64; 3], truck: &crate::telemetry::Truck) -> bool {
    if truck.position == [0.0; 3] {
        return false;
    }
    let head_world = to_world(truck.position, truck.heading, truck.pitch, truck.roll, truck.head);
    let dist_sq: f64 = cam.iter().zip(head_world).map(|(c, h)| (c - h).powi(2)).sum();
    dist_sq <= CAB_CAMERA_MAX_DIST * CAB_CAMERA_MAX_DIST
}

// ---------------------------------------------------------------------------------------------------------------
// Vehicle poses & fallback OBB visibility (used only when ETS2 scaling != 100% prevents binding the G-buffer DSV).

#[derive(Clone, Copy)]
pub(crate) struct VehiclePose {
    pub(crate) origin: [f64; 3],
    heading: f32,
    pitch: f32,
    roll: f32,
    pub(crate) axes: M3,
}

impl VehiclePose {
    pub(crate) fn new(origin: [f64; 3], heading: f32, pitch: f32, roll: f32) -> Self {
        Self { origin, heading, pitch, roll, axes: tilted_axes(heading, pitch, roll) }
    }

    pub(crate) fn local_to_world(&self, local: [f32; 3]) -> [f64; 3] {
        to_world(self.origin, self.heading, self.pitch, self.roll, local)
    }

    pub(super) fn world_to_local(&self, world: [f64; 3]) -> [f32; 3] {
        let d = [
            (world[0] - self.origin[0]) as f32,
            (world[1] - self.origin[1]) as f32,
            (world[2] - self.origin[2]) as f32,
        ];
        [
            self.axes[0][0] * d[0] + self.axes[0][1] * d[1] + self.axes[0][2] * d[2],
            self.axes[1][0] * d[0] + self.axes[1][1] * d[1] + self.axes[1][2] * d[2],
            self.axes[2][0] * d[0] + self.axes[2][1] * d[1] + self.axes[2][2] * d[2],
        ]
    }
}

#[derive(Clone, Copy)]
pub(super) struct BodyBox {
    pub(super) pose: VehiclePose,
    pub(super) min: [f32; 3],
    pub(super) max: [f32; 3],
}

impl BodyBox {
    pub(super) fn visibility(&self, cam_world: [f64; 3], point_world: [f64; 3]) -> f32 {
        let a = self.pose.world_to_local(cam_world);
        if (0..3).all(|i| a[i] >= self.min[i] && a[i] <= self.max[i]) {
            return 1.0;
        }
        let b = self.pose.world_to_local(point_world);
        if segment_hits_aabb(a, b, self.min, self.max) {
            return 0.0;
        }
        let pad = 0.24f32;
        let outer_min = [self.min[0] - pad, self.min[1] - pad, self.min[2] - pad];
        let outer_max = [self.max[0] + pad, self.max[1] + pad, self.max[2] + pad];
        if !segment_hits_aabb(a, b, outer_min, outer_max) {
            return 1.0;
        }
        (segment_distance_to_aabb(a, b, self.min, self.max) / pad).clamp(0.0, 1.0)
    }
}

pub(super) fn segment_hits_aabb(a: [f32; 3], b: [f32; 3], min: [f32; 3], max: [f32; 3]) -> bool {
    let mut t_min = 0.02f32;
    let mut t_max = 0.94f32;
    for i in 0..3 {
        let d = b[i] - a[i];
        if d.abs() < 1e-6 {
            if a[i] < min[i] || a[i] > max[i] {
                return false;
            }
        } else {
            let inv = 1.0 / d;
            let t1 = (min[i] - a[i]) * inv;
            let t2 = (max[i] - a[i]) * inv;
            t_min = t_min.max(t1.min(t2));
            t_max = t_max.min(t1.max(t2));
            if t_min > t_max {
                return false;
            }
        }
    }
    t_min <= t_max
}

pub(super) fn segment_distance_to_aabb(a: [f32; 3], b: [f32; 3], min: [f32; 3], max: [f32; 3]) -> f32 {
    let mut best = f32::MAX;
    for s in 1..=5 {
        let t = s as f32 / 6.0;
        let p = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t];
        let dx = (min[0] - p[0]).max(0.0).max(p[0] - max[0]);
        let dy = (min[1] - p[1]).max(0.0).max(p[1] - max[1]);
        let dz = (min[2] - p[2]).max(0.0).max(p[2] - max[2]);
        best = best.min((dx * dx + dy * dy + dz * dz).sqrt());
    }
    best
}



pub(super) fn rot_key(rot: &M3, scale: f32) -> [i32; 6] {
    std::array::from_fn(|i| (rot[i / 3][i % 3] * scale).round() as i32)
}

pub(super) fn rot_close(a: &M3, b: &M3, tol: f32) -> bool {
    (0..3).all(|r| (0..3).all(|c| (a[r][c] - b[r][c]).abs() < tol))
}

/// Extracts `(R_mv, P, is_unit_scale)` from a 32-float `b0` block (`MV` in rows 0..3, `PMV` in rows 4..7),
/// rejecting screen-space passes and short-far-plane cab-interior projections.
/// Normalizes column axes so slightly scaled or mirrored mod tires/accessories (`scale` in `0.70..1.45`) never
/// flicker on/off at oblique camera angles while keeping world/camera votes restricted to unit-scale blocks.
pub(super) fn extract_view_and_proj(numbers: &[f32; 32]) -> Option<(M3, M4, bool)> {
    let mv = rows(numbers, 0);
    if mv[3] != [0.0, 0.0, 0.0, 1.0] {
        return None;
    }
    let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let mut cols: [[f32; 3]; 3] = std::array::from_fn(|c| [mv[0][c], mv[1][c], mv[2][c]]);
    let mut lens = [0.0f32; 3];
    for c in 0..3 {
        let len_sq = dot(cols[c], cols[c]);
        if !(0.16..=4.50).contains(&len_sq) {
            return None;
        }
        let len = len_sq.sqrt();
        lens[c] = len;
        cols[c] = [cols[c][0] / len, cols[c][1] / len, cols[c][2] / len];
    }
    if dot(cols[0], cols[1]).abs() > 0.03 || dot(cols[1], cols[2]).abs() > 0.03 || dot(cols[0], cols[2]).abs() > 0.03 {
        return None;
    }
    let det = cols[0][0] * (cols[1][1] * cols[2][2] - cols[1][2] * cols[2][1])
        - cols[0][1] * (cols[1][0] * cols[2][2] - cols[1][2] * cols[2][0])
        + cols[0][2] * (cols[1][0] * cols[2][1] - cols[1][1] * cols[2][0]);
    if det.abs() < 0.9 {
        return None;
    }
    let right_handed = det > 0.0;
    if !right_handed {
        // Mirrored right-side tire/accessory (`scale_x < 0`): flip column 0 to recover a pure right-handed rotation.
        cols[0] = [-cols[0][0], -cols[0][1], -cols[0][2]];
    }
    let rot: M3 = std::array::from_fn(|r| [cols[0][r], cols[1][r], cols[2][r]]);
    let identity = (0..3).all(|r| (0..3).all(|c| (rot[r][c] - if r == c { 1.0 } else { 0.0 }).abs() < 1e-4));
    if identity {
        return None;
    }
    let is_unit_scale = right_handed && lens.iter().all(|&l| (l - 1.0).abs() < 0.02);
    let inv = affine_inverse(&mv)?;
    let proj = product(&rows(numbers, 4), &inv);
    if (proj[3][2] + 1.0).abs() >= 0.05 || proj[0][0] <= 0.2 || proj[1][1] <= 0.2 {
        return None;
    }
    let z_ndc = |z: f32| (proj[2][2] * z + proj[2][3]) / (-z);
    let (zn2, zn50) = (z_ndc(-2.0), z_ndc(-50.0));
    if !(0.0..=1.0).contains(&zn2) || !(0.0..=1.0).contains(&zn50) {
        return None;
    }
    Some((rot, proj, is_unit_scale))
}


/// Builds an analytical 4×4 view-space `MV` matrix from a vehicle's world pose and the camera `(cam, rot)`.
/// Used as a seamless fallback when the GPU constant-buffer lock misses a unit at extreme camera angles.
pub(super) fn analytical_mv(pose: &VehiclePose, cam: [f64; 3], rot: &M3) -> M4 {
    let r_veh: M3 = std::array::from_fn(|r| std::array::from_fn(|c| pose.axes[c][r]));
    let r_mv = mul3(rot, &r_veh);
    let d = [(pose.origin[0] - cam[0]) as f32, (pose.origin[1] - cam[1]) as f32, (pose.origin[2] - cam[2]) as f32];
    let t = [
        rot[0][0] * d[0] + rot[0][1] * d[1] + rot[0][2] * d[2],
        rot[1][0] * d[0] + rot[1][1] * d[1] + rot[1][2] * d[2],
        rot[2][0] * d[0] + rot[2][1] * d[1] + rot[2][2] * d[2],
    ];
    [
        [r_mv[0][0], r_mv[0][1], r_mv[0][2], t[0]],
        [r_mv[1][0], r_mv[1][1], r_mv[1][2], t[1]],
        [r_mv[2][0], r_mv[2][1], r_mv[2][2], t[2]],
        [0.0, 0.0, 0.0, 1.0],
    ]
}

/// Builds the 4x4 matrix mapping live chassis-local coordinates back into rest-state cab coordinates
/// (`p_rest = pivot + R_cab^T * (p_chassis - (pivot + offset))`), keeping painted cab dirt and raindrops
/// rigidly attached to the cab panels as they rock, pitch, roll, and bounce on the cab air suspension.
pub(super) fn cab_inv_matrix(pivot: [f32; 3], offset: [f32; 3], rot: [f32; 3]) -> M4 {
    let rt = tilted_axes(rot[0], rot[1], rot[2]);
    let q = [pivot[0] + offset[0], pivot[1] + offset[1], pivot[2] + offset[2]];
    let t: [f32; 3] = std::array::from_fn(|r| pivot[r] - (rt[r][0] * q[0] + rt[r][1] * q[1] + rt[r][2] * q[2]));
    [
        [rt[0][0], rt[0][1], rt[0][2], t[0]],
        [rt[1][0], rt[1][1], rt[1][2], t[1]],
        [rt[2][0], rt[2][1], rt[2][2], t[2]],
        [0.0, 0.0, 0.0, 1.0],
    ]
}

/// Projects vehicle-local particles into a camera's view space, using each unit's exact GPU `MV` when locked.


pub(super) fn rows(numbers: &[f32; 32], first: usize) -> M4 {
    std::array::from_fn(|r| std::array::from_fn(|c| numbers[(first + r) * 4 + c]))
}

pub(super) fn product(a: &M4, b: &M4) -> M4 {
    std::array::from_fn(|r| std::array::from_fn(|c| (0..4).map(|k| a[r][k] * b[k][c]).sum()))
}

pub(super) fn mul3(a: &M3, b: &M3) -> M3 {
    std::array::from_fn(|r| std::array::from_fn(|c| (0..3).map(|k| a[r][k] * b[k][c]).sum()))
}

pub(super) fn affine_inverse(m: &M4) -> Option<M4> {
    let [a, b, c] = [m[0][0], m[0][1], m[0][2]];
    let [d, e, f] = [m[1][0], m[1][1], m[1][2]];
    let [g, h, i] = [m[2][0], m[2][1], m[2][2]];
    let det = a * (e * i - f * h) - b * (d * i - f * g) + c * (d * h - e * g);
    if det.abs() < 1e-9 {
        return None;
    }
    let r = [
        [(e * i - f * h) / det, (c * h - b * i) / det, (b * f - c * e) / det],
        [(f * g - d * i) / det, (a * i - c * g) / det, (c * d - a * f) / det],
        [(d * h - e * g) / det, (b * g - a * h) / det, (a * e - b * d) / det],
    ];
    let t = [m[0][3], m[1][3], m[2][3]];
    let mut out = [[0.0; 4]; 4];
    for row in 0..3 {
        out[row][..3].copy_from_slice(&r[row]);
        out[row][3] = -(r[row][0] * t[0] + r[row][1] * t[1] + r[row][2] * t[2]);
    }
    out[3][3] = 1.0;
    Some(out)
}


/// The trailer standing apart (`telemetry::parked_trailer`), if any: the matrix from the truck's space to the trailer's,
/// and its coupling pin there, so the dirt leaves its body alone where it stands in the truck's boxes.
pub(super) fn parked_trailer_frame(truck: Option<VehiclePose>) -> Option<(M4, [f32; 3], bool)> {
    let truck = truck?;
    let t = crate::telemetry::parked_trailer()?;
    let trailer = VehiclePose::new(t.position, t.heading, t.pitch, t.roll);
    Some((truck_to_other(&truck, &trailer), t.hook?, t.connected))
}

/// `other_local = A_o * (A_t^T * truck_local + O_t - O_o)` as a row-major 4x4 (`mul(M, float4(p, 1))`).
pub(super) fn truck_to_other(truck: &VehiclePose, other: &VehiclePose) -> M4 {
    let (a, b) = (&other.axes, &truck.axes);
    let d = [
        (truck.origin[0] - other.origin[0]) as f32,
        (truck.origin[1] - other.origin[1]) as f32,
        (truck.origin[2] - other.origin[2]) as f32,
    ];
    let mut m = [[0.0f32; 4]; 4];
    for r in 0..3 {
        for c in 0..3 {
            m[r][c] = (0..3).map(|k| a[r][k] * b[c][k]).sum();
        }
        m[r][3] = (0..3).map(|k| a[r][k] * d[k]).sum();
    }
    m[3][3] = 1.0;
    m
}

#[cfg(test)]
mod parked_trailer_tests {
    use super::*;

    #[test]
    fn truck_space_maps_onto_the_parked_trailers_space() {
        let truck = VehiclePose::new([1000.0, 50.0, -2000.0], 0.13, 0.01, -0.005);
        let trailer = VehiclePose::new([1003.5, 50.2, -1994.0], 0.11, -0.008, 0.004);
        let m = truck_to_other(&truck, &trailer);
        for l in [[0.0f32, 1.5, 6.0], [1.2, 0.4, -2.0], [-0.9, 3.1, 2.5]] {
            let want = trailer.world_to_local(truck.local_to_world(l));
            for r in 0..3 {
                let got = m[r][0] * l[0] + m[r][1] * l[1] + m[r][2] * l[2] + m[r][3];
                assert!((got - want[r]).abs() < 1e-3, "{l:?} row {r}: {got} vs {}", want[r]);
            }
        }
    }
}
