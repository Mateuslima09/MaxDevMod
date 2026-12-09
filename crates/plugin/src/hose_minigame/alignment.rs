//! Precision alignment & proximity evaluation (`HoseAlignment`).
//!
//! Validates connector matching (Red->Red, Yellow->Yellow, Electric->Electric), proximity,
//! snap zone, and tip alignment so coupling requires deliberate mouse precision rather than
//! blind clicking.

use super::state::HoseKind;

/// Maximum 3D distance (metres) from a socket where the hose enters the alignment zone.
pub const APPROACH_RADIUS: f64 = 0.42;
/// Maximum 3D distance (metres) from the matching socket for a valid lock-in on release.
pub const SNAP_RADIUS: f64 = 0.22;
/// Minimum alignment score (0..1) required to confirm a connection on mouse release.
pub const MIN_ALIGNMENT_SCORE: f32 = 0.42;
/// Pull distance (metres) away from the trailer socket required to unlock a connected hose.
pub const UNLOCK_PULL_DIST: f64 = 0.20;

/// Result of evaluating a dragged hose tip against all three trailer sockets.
#[derive(Clone, Copy, Debug)]
pub struct AlignmentCheck {
    /// Closest socket in 3D space (if within `APPROACH_RADIUS`).
    pub nearest_socket: Option<HoseKind>,
    /// True when the nearest socket matches the dragged hose's color/type.
    pub matching_socket: bool,
    /// Distance in metres to the matching socket.
    pub dist_to_match: f64,
    /// Alignment quality in `0.0..=1.0` (combines distance + approach direction).
    pub score: f32,
    /// True when releasing the mouse right now will successfully lock the connection.
    pub can_lock: bool,
}

/// Evaluates how well a hose tip at `tip_world` (coming from `cab_anchor`) aligns with
/// the three trailer sockets (`trailer_sockets`).
pub fn evaluate_alignment(
    kind: HoseKind,
    tip_world: [f64; 3],
    cab_anchor: [f64; 3],
    trailer_sockets: [[f64; 3]; 3],
    socket_normal: [f64; 3],
) -> AlignmentCheck {
    let mut nearest_socket = None;
    let mut nearest_dist = APPROACH_RADIUS;
    for candidate in HoseKind::ALL {
        let d = dist3(tip_world, trailer_sockets[candidate as usize]);
        if d < nearest_dist {
            nearest_dist = d;
            nearest_socket = Some(candidate);
        }
    }

    let target = trailer_sockets[kind as usize];
    let dist_to_match = dist3(tip_world, target);
    let matching_socket = nearest_socket == Some(kind);

    // Distance factor (1.0 at exact socket center, 0.0 at APPROACH_RADIUS).
    let dist_factor = (1.0 - (dist_to_match / APPROACH_RADIUS).clamp(0.0, 1.0)) as f32;

    // Directional alignment: hose approach vector from cab -> tip should roughly oppose socket normal
    // (entering straight into the trailer panel rather than coming from behind the trailer).
    let approach = normalize3(sub3(tip_world, cab_anchor));
    let expected = normalize3(scale3(socket_normal, -1.0));
    let dir_dot = dot3(approach, expected).clamp(-1.0, 1.0) as f32;
    let dir_factor = ((dir_dot + 0.35) / 1.35).clamp(0.0, 1.0);

    let score = (dist_factor * 0.78 + dir_factor * 0.22).clamp(0.0, 1.0);
    let can_lock = matching_socket && dist_to_match <= SNAP_RADIUS && score >= MIN_ALIGNMENT_SCORE;

    AlignmentCheck { nearest_socket, matching_socket, dist_to_match, score, can_lock }
}

/// Evaluates how far a connected hose has been pulled away from its trailer socket (0..1)
/// in Disconnect mode. Reaching `1.0` unlocks and releases the hose.
pub fn evaluate_unlock_pull(tip_world: [f64; 3], socket_world: [f64; 3]) -> f32 {
    let pulled = dist3(tip_world, socket_world);
    (pulled / UNLOCK_PULL_DIST).clamp(0.0, 1.0) as f32
}

#[inline]
pub fn dist3(a: [f64; 3], b: [f64; 3]) -> f64 {
    let dx = a[0] - b[0];
    let dy = a[1] - b[1];
    let dz = a[2] - b[2];
    (dx * dx + dy * dy + dz * dz).sqrt()
}

#[inline]
pub fn sub3(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

#[inline]
pub fn add3(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

#[inline]
pub fn scale3(a: [f64; 3], s: f64) -> [f64; 3] {
    [a[0] * s, a[1] * s, a[2] * s]
}

#[inline]
pub fn dot3(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[inline]
pub fn normalize3(v: [f64; 3]) -> [f64; 3] {
    let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if len > 1e-6 { [v[0] / len, v[1] / len, v[2] / len] } else { [0.0, 0.0, 1.0] }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locks_only_on_matching_socket_within_snap_radius() {
        let cab = [0.0, 1.5, 0.0];
        let sockets = [[0.0, 1.5, 1.2], [0.25, 1.5, 1.2], [-0.25, 1.5, 1.2]];
        let normal = [0.0, 0.0, -1.0];

        // Directly on Red socket -> locks.
        let hit = evaluate_alignment(HoseKind::Red, [0.01, 1.51, 1.18], cab, sockets, normal);
        assert!(hit.can_lock);
        assert!(hit.matching_socket);

        // On Yellow socket while dragging Red -> rejected.
        let wrong = evaluate_alignment(HoseKind::Red, [0.25, 1.5, 1.2], cab, sockets, normal);
        assert!(!wrong.can_lock);
        assert!(!wrong.matching_socket);
        assert_eq!(wrong.nearest_socket, Some(HoseKind::Yellow));

        // Too far from Red socket -> rejected.
        let far = evaluate_alignment(HoseKind::Red, [0.0, 1.5, 0.85], cab, sockets, normal);
        assert!(!far.can_lock);
    }

    #[test]
    fn unlock_pull_reaches_one_at_threshold() {
        let socket = [0.0, 1.5, 1.2];
        assert!(evaluate_unlock_pull([0.0, 1.5, 1.2], socket) < 0.01);
        assert!(evaluate_unlock_pull([0.0, 1.5, 1.08], socket) >= 0.45);
        assert!((evaluate_unlock_pull([0.0, 1.5, 0.90], socket) - 1.0).abs() < 1e-4);
    }
}
