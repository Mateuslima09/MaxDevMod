//! Walking about in a room of the plugin's own (the convenience store's, `room`; the hotel's, `hotel`), which the game's
//! physics know nothing of: what stands in it, a step along its walls, and the third-person camera kept in it. All in the
//! room's own space (metres, `x` right, `y` up, `z` back).

/// Something in the way: its corners `[x0, z0, x1, z1]`, from how high to how high.
pub(super) type Thing = ([f64; 4], f64, f64);

pub(super) struct Plan<'a> {
    /// Half its size along `x` and `z`, and its height.
    pub half: [f64; 2],
    pub high: f64,
    /// How near a wall or a thing the player comes.
    pub body: f64,
    pub things: &'a [Thing],
}

/// How near a wall or a thing the camera comes (metres).
const CAMERA: f64 = 0.2;
const UNDER_LAMPS: f64 = 2.5;
/// Walking about, the camera turns round the head, this high at least (over the gondolas, the counter, the hot case: only
/// the walls and the fridges bring it nearer) and this far at most; back out this fast (metres a second). From the chest
/// and as far as outside, every shelf by the player threw it in and out, into their back (owner 2026-12-30: "odd").
const OVER_SHELVES: f64 = 1.82;
const FAR: f64 = 2.8;
const BACK_OUT: f64 = 2.5;
/// A corner about to come between is seen this many ways to each side, `FEELS` radians apart: the camera is already nearer
/// by then, `EASES` metres for each radian, not thrown in.
const FEELERS: i32 = 16;
const FEELS: f64 = 0.06;
const EASES: f64 = 3.0;
/// Nearer than this it goes to a side, so far with no room behind: over the shoulder, never in the head.
const NEAR: f64 = 1.3;
const ASIDE: f64 = 0.55;
/// Something this low is walked into; what hangs higher is only in the camera's way.
const HEAD: f64 = 1.9;

pub(super) fn inside(at: [f64; 2], [x0, z0, x1, z1]: [f64; 4], near: f64) -> bool {
    at[0] > x0 - near && at[0] < x1 + near && at[1] > z0 - near && at[1] < z1 + near
}

pub(super) fn apart(a: [f64; 2], b: [f64; 2]) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// Which way the walking keys go (forward, back, left, right) looking `yaw`: along the ground, one long.
pub(super) fn way(keys: u8, yaw: f32) -> Option<[f64; 2]> {
    let key = |i: u8| f64::from(keys >> i & 1);
    let (ahead, right) = (key(0) - key(1), key(3) - key(2));
    let long = ahead.hypot(right);
    let (sin, cos) = f64::from(yaw).sin_cos();
    (long > 0.0).then(|| [(-sin * ahead + cos * right) / long, (-cos * ahead - sin * right) / long])
}

impl Plan<'_> {
    pub(super) fn free(&self, at: [f64; 2]) -> bool {
        at[0].abs() <= self.half[0] - self.body
            && at[1].abs() <= self.half[1] - self.body
            && !self.things.iter().any(|(thing, low, _)| *low < HEAD && inside(at, *thing, self.body))
    }

    /// A step from `at`, along the walls it would go into.
    pub(super) fn stepped(&self, at: [f64; 2], by: [f64; 2]) -> [f64; 2] {
        let mut now = at;
        for i in 0..2 {
            let mut next = now;
            next[i] += by[i];
            if self.free(next) {
                now = next;
            }
        }
        now
    }

    /// The same, and past a doorway's edge: held by one, aside to where there's a way on, if it's near.
    pub(super) fn through(&self, at: [f64; 2], by: [f64; 2]) -> [f64; 2] {
        const PAST: f64 = 0.12;
        let now = self.stepped(at, by);
        let long = by[0].hypot(by[1]);
        let main = usize::from(by[1].abs() > by[0].abs());
        if long < 1e-9 || (now[main] - at[main]).abs() > 1e-9 {
            return now;
        }
        for off in (1..=6).map(|k| f64::from(k) * 0.05) {
            for side in [-1.0, 1.0] {
                let mut beside = at;
                beside[1 - main] += side * off;
                let mut on = beside;
                on[main] += PAST * by[main].signum();
                let mut next = at;
                next[1 - main] += side * long.min(off);
                if self.free(beside) && self.free(on) && self.free(next) {
                    return next;
                }
            }
        }
        now
    }

    /// How far of the way from `from` to `to` the camera may go: within the walls, before what stands there.
    pub(super) fn clear(&self, from: [f64; 3], to: [f64; 3]) -> f64 {
        let d: [f64; 3] = std::array::from_fn(|i| to[i] - from[i]);
        let mut most = 1.0f64;
        let walls = [(-self.half[0], self.half[0]), (0.0, self.high), (-self.half[1], self.half[1])];
        for (i, (low, high)) in walls.into_iter().enumerate() {
            let limit = if d[i] > 0.0 { high - CAMERA } else { low + CAMERA };
            if d[i].abs() > 1e-9 {
                most = most.min((limit - from[i]) / d[i]);
            }
        }
        for &([x0, z0, x1, z1], low, tall) in self.things {
            let foot = if low > 0.0 { low - CAMERA } else { -1.0 };
            let sides = [(x0 - CAMERA, x1 + CAMERA), (foot, tall + CAMERA), (z0 - CAMERA, z1 + CAMERA)];
            let (mut enters, mut leaves) = (0.0f64, 1.0f64);
            for (i, (low, high)) in sides.into_iter().enumerate() {
                if d[i].abs() < 1e-9 {
                    if from[i] < low || from[i] > high {
                        leaves = -1.0;
                    }
                    continue;
                }
                let (a, b) = ((low - from[i]) / d[i], (high - from[i]) / d[i]);
                (enters, leaves) = (enters.max(a.min(b)), leaves.min(a.max(b)));
            }
            if enters <= leaves {
                most = most.min(enters);
            }
        }
        most.max(0.0)
    }
}

pub(super) fn along(from: [f64; 3], to: [f64; 3], share: f64) -> [f64; 3] {
    std::array::from_fn(|i| from[i] + (to[i] - from[i]) * share)
}

/// The third-person camera walking about in one: how far it is from the head, and how much to its right (1) or left (-1)
/// it goes with no room behind.
pub(super) struct Eye {
    reach: f64,
    aside: f64,
}

impl Eye {
    pub(super) const fn new() -> Self {
        Self { reach: FAR, aside: 1.0 }
    }

    /// Where it is this frame, from the player's chest to where it would be outside, looking `look`.
    pub(super) fn behind(&mut self, plan: &Plan, look: f32, chest: [f64; 3], to: [f64; 3], dt: f32) -> [f64; 3] {
        let (sin, cos) = f64::from(look).sin_cos();
        let long = |from: [f64; 3], to: [f64; 3]| (0..3).map(|i| (to[i] - from[i]).powi(2)).sum::<f64>().sqrt();
        let head = [chest[0], OVER_SHELVES, chest[2]];
        let mut far = along(chest, to, (FAR / long(chest, to).max(1e-6)).min(1.0));
        far[1] = far[1].clamp(OVER_SHELVES, UNDER_LAMPS);
        let most = long(head, far).max(1e-6);
        let room_for = (-FEELERS..=FEELERS)
            .map(|k| {
                let off = f64::from(k) * FEELS;
                let ((sin, cos), [x, z]) = (off.sin_cos(), [far[0] - head[0], far[2] - head[2]]);
                most * plan.clear(head, [head[0] + x * cos - z * sin, far[1], head[2] + x * sin + z * cos]) + EASES * off.abs()
            })
            .fold(most, f64::min);
        self.reach = (self.reach + BACK_OUT * f64::from(dt)).min(room_for - 0.01).max(0.0);
        let behind = along(head, far, self.reach / most);
        // No room behind: to the side that has it, the one it's on unless the other has much more.
        let short = (1.0 - self.reach / NEAR).clamp(0.0, 1.0);
        // (Along what stops it, one way and then the other, not held by it.)
        let beside = |side: f64| {
            let mut at = behind;
            for (i, by) in [(0, cos), (2, -sin)] {
                let mut to = at;
                to[i] += by * ASIDE * side * short * (2.0 - short);
                at = along(at, to, plan.clear(at, to));
            }
            at
        };
        let off = |at: [f64; 3]| (at[0] - head[0]).hypot(at[2] - head[2]);
        let now = if self.aside < 0.0 { -1.0 } else { 1.0 };
        let side = if off(beside(-now)) > off(beside(now)) + 0.15 { -now } else { now };
        self.aside += (side - self.aside).clamp(-6.0 * f64::from(dt), 6.0 * f64::from(dt));
        beside(self.aside)
    }
}
