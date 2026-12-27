//! Points, directions and turns (row-major, on the left: `m * v`).

pub use crate::dirt_render::M4;
pub type V3 = [f32; 3];

#[cfg(test)]
pub const IDENTITY: M4 = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]];

pub fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
pub fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
pub fn scale(a: V3, s: f32) -> V3 {
    a.map(|v| v * s)
}
pub fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
pub fn len(a: V3) -> f32 {
    dot(a, a).sqrt()
}
pub fn unit(a: V3) -> V3 {
    let l = len(a);
    if l > 1e-7 { scale(a, 1.0 / l) } else { [0.0, 1.0, 0.0] }
}
pub fn lerp(a: V3, b: V3, t: f32) -> V3 {
    add(a, scale(sub(b, a), t))
}
pub fn times(a: &M4, b: &M4) -> M4 {
    std::array::from_fn(|r| std::array::from_fn(|c| (0..4).map(|k| a[r][k] * b[k][c]).sum()))
}
pub fn point(m: &M4, p: V3) -> V3 {
    std::array::from_fn(|r| m[r][0] * p[0] + m[r][1] * p[1] + m[r][2] * p[2] + m[r][3])
}
pub fn direction(m: &M4, d: V3) -> V3 {
    unit(std::array::from_fn(|r| m[r][0] * d[0] + m[r][1] * d[1] + m[r][2] * d[2]))
}
/// A space's axes and origin (its axes `size` long).
pub fn axes(x: V3, y: V3, z: V3, at: V3, size: f32) -> M4 {
    let row = |r: usize| [x[r] * size, y[r] * size, z[r] * size, at[r]];
    [row(0), row(1), row(2), [0.0, 0.0, 0.0, 1.0]]
}
/// Column `c` of a turn: its axis there.
pub fn axis(m: &M4, c: usize) -> V3 {
    [m[0][c], m[1][c], m[2][c]]
}
pub fn moved(by: V3) -> M4 {
    axes([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0], by, 1.0)
}
/// Turned round the axis towards the viewer at `at`, `angle` radians clockwise as seen.
pub fn spun(at: V3, angle: f32) -> M4 {
    let (s, c) = (-angle).sin_cos();
    let turn = axes([c, s, 0.0], [-s, c, 0.0], [0.0, 0.0, 1.0], [0.0; 3], 1.0);
    times(&times(&moved(at), &turn), &moved(scale(at, -1.0)))
}

/// A turn as a quaternion (x, y, z, w), from a matrix whose axes may have a size.
pub fn quat(m: &M4) -> [f32; 4] {
    let (x, y, z) = (unit(axis(m, 0)), unit(axis(m, 1)), unit(axis(m, 2)));
    let trace = x[0] + y[1] + z[2];
    let q = if trace > 0.0 {
        let s = (trace + 1.0).sqrt() * 2.0;
        [(y[2] - z[1]) / s, (z[0] - x[2]) / s, (x[1] - y[0]) / s, 0.25 * s]
    } else if x[0] > y[1] && x[0] > z[2] {
        let s = (1.0 + x[0] - y[1] - z[2]).sqrt() * 2.0;
        [0.25 * s, (y[0] + x[1]) / s, (z[0] + x[2]) / s, (y[2] - z[1]) / s]
    } else if y[1] > z[2] {
        let s = (1.0 + y[1] - x[0] - z[2]).sqrt() * 2.0;
        [(y[0] + x[1]) / s, 0.25 * s, (z[1] + y[2]) / s, (z[0] - x[2]) / s]
    } else {
        let s = (1.0 + z[2] - x[0] - y[1]).sqrt() * 2.0;
        [(z[0] + x[2]) / s, (z[1] + y[2]) / s, 0.25 * s, (x[1] - y[0]) / s]
    };
    let l = q.iter().map(|v| v * v).sum::<f32>().sqrt().max(1e-6);
    q.map(|v| v / l)
}

/// From one place to another, `t` of the way: its turn the short way round, its size and place straight.
pub fn between(a: &M4, b: &M4, t: f32) -> M4 {
    let (p, q) = (quat(a), quat(b));
    let way = if p.iter().zip(&q).map(|(a, b)| a * b).sum::<f32>() < 0.0 { -1.0 } else { 1.0 };
    let mut r: [f32; 4] = std::array::from_fn(|i| p[i] * (1.0 - t) + q[i] * way * t);
    let l = r.iter().map(|v| v * v).sum::<f32>().sqrt().max(1e-6);
    r = r.map(|v| v / l);
    let [x, y, z, w] = r;
    let size = len(axis(a, 0)) * (1.0 - t) + len(axis(b, 0)) * t;
    axes(
        [1.0 - 2.0 * (y * y + z * z), 2.0 * (x * y + z * w), 2.0 * (x * z - y * w)],
        [2.0 * (x * y - z * w), 1.0 - 2.0 * (x * x + z * z), 2.0 * (y * z + x * w)],
        [2.0 * (x * z + y * w), 2.0 * (y * z - x * w), 1.0 - 2.0 * (x * x + y * y)],
        lerp(axis(a, 3), axis(b, 3), t),
        size,
    )
}

/// A turn round up, then towards up, then leaning (radians), at `at`, `size` times as big.
pub fn placed(at: V3, yaw: f32, pitch: f32, roll: f32, size: f32) -> M4 {
    let turn = |x: V3, y: V3, z: V3| axes(x, y, z, [0.0; 3], 1.0);
    let ry = turn([yaw.cos(), 0.0, -yaw.sin()], [0.0, 1.0, 0.0], [yaw.sin(), 0.0, yaw.cos()]);
    let rx = turn([1.0, 0.0, 0.0], [0.0, pitch.cos(), pitch.sin()], [0.0, -pitch.sin(), pitch.cos()]);
    let rz = turn([roll.cos(), roll.sin(), 0.0], [-roll.sin(), roll.cos(), 0.0], [0.0, 0.0, 1.0]);
    let r = times(&times(&ry, &rx), &rz);
    axes(axis(&r, 0), axis(&r, 1), axis(&r, 2), at, size)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn between_ends_where_each_is() {
        let a = placed([0.1, 0.2, 0.3], 0.7, -1.2, 0.4, 1.0);
        let b = placed([-0.1, 0.0, 0.5], 2.9, 0.3, -2.0, 1.3);
        for (t, want) in [(0.0, a), (1.0, b)] {
            let got = between(&a, &b, t);
            for r in 0..3 {
                for c in 0..4 {
                    assert!((got[r][c] - want[r][c]).abs() < 1e-4, "{t}: {got:?} {want:?}");
                }
            }
        }
    }
}
