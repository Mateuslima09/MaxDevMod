//! The microphone's coiled cord: a chain of points that falls, swings with the truck and pulls back like the spring
//! it is, kept out of the radio; and the coil drawn round it.

use super::math::*;
use super::model::{RUBBER, Vertex};

/// The points, and the coiled cord's length at rest (metres, at the radio's full size).
const POINTS: usize = 22;
const REST: f32 = 0.30;
/// The point the cord lies over the radio's edge by, with the microphone on top.
const OVER: usize = 13;
const STEP: f32 = 1.0 / 120.0;
/// The coil: its turns, its radius and the wire's, and how finely it's drawn.
const TURNS: f32 = 58.0;
const COIL: f32 = 0.0060;
const WIRE: f32 = 0.0018;
const AROUND: usize = 9;
const SIDES: usize = 6;

/// An end of it: where it's held, and which way it leaves.
#[derive(Clone, Copy)]
pub struct End {
    pub at: V3,
    pub out: V3,
}

#[derive(Default)]
pub struct Cord {
    /// Where it lies over the radio's edge, if it does (the cab's space).
    pub over: Option<V3>,
    points: Vec<V3>,
    before: Vec<V3>,
    left: f32,
}

impl Cord {
    pub fn points(&self) -> &[V3] {
        &self.points
    }

    /// `dt` seconds on: held at both ends, pushed by `push` (the truck's own acceleration, m/s²), out of the radio
    /// (`radio`: its space to the cab's; `inverse`: back), at `size` (1 is the radio's own).
    pub fn step(&mut self, dt: f32, from: End, to: End, push: V3, radio: &M4, inverse: &M4, size: f32) {
        let far = self.points.first().is_none_or(|p| len(sub(*p, from.at)) > 0.4)
            || self.points.iter().any(|p| !p.iter().all(|v| v.is_finite()));
        if far {
            self.points = (0..POINTS).map(|i| lerp(from.at, to.at, i as f32 / (POINTS - 1) as f32)).collect();
            self.before = self.points.clone();
            self.left = 0.6;
        }
        self.left = (self.left + dt).min(if far { 0.6 } else { 0.05 });
        while self.left >= STEP {
            self.left -= STEP;
            self.once(from, to, push, radio, inverse, size);
        }
        // The ends follow their holders every frame, whatever's left of a step.
        self.hold(from, to, self.link(from, to, size));
    }

    /// The length between two points: at rest, or stretched with the microphone pulled away.
    fn link(&self, from: End, to: End, size: f32) -> f32 {
        (REST * size).max(len(sub(to.at, from.at)) * 1.12) / (POINTS - 1) as f32
    }

    fn hold(&mut self, from: End, to: End, link: f32) {
        self.points[0] = from.at;
        self.points[1] = add(from.at, scale(from.out, link));
        self.points[POINTS - 1] = to.at;
        self.points[POINTS - 2] = add(to.at, scale(to.out, link));
    }

    fn once(&mut self, from: End, to: End, push: V3, radio: &M4, inverse: &M4, size: f32) {
        let fall = add([0.0, -9.8, 0.0], push);
        for (p, b) in self.points.iter_mut().zip(&mut self.before) {
            let speed = scale(sub(*p, *b), 0.972);
            *b = *p;
            *p = add(add(*p, speed), scale(fall, STEP * STEP));
        }
        let link = self.link(from, to, size);
        // The radio's box, and the coil's own thickness round it.
        let room = COIL + WIRE;
        let half = [0.092 + room, 0.028 + room, 0.0875 + room];
        for _ in 0..12 {
            self.hold(from, to, link);
            if let Some(over) = self.over {
                self.points[OVER] = lerp(self.points[OVER], over, 0.35);
            }
            for i in 0..POINTS - 1 {
                self.pull(i, i + 1, link, 0.5);
            }
            // A coil doesn't fold on itself.
            for i in 0..POINTS - 2 {
                if len(sub(self.points[i], self.points[i + 2])) < link * 1.55 {
                    self.pull(i, i + 2, link * 1.55, 0.18);
                }
            }
            for p in &mut self.points[2..POINTS - 2] {
                let mut at = point(inverse, *p);
                at[2] += 0.0815;
                let deep: V3 = std::array::from_fn(|k| half[k] - at[k].abs());
                if deep.iter().all(|d| *d > 0.0) {
                    let k = (0..3).min_by(|a, b| deep[*a].total_cmp(&deep[*b])).unwrap_or(1);
                    at[k] = half[k].copysign(at[k]);
                    at[2] -= 0.0815;
                    *p = point(radio, at);
                }
            }
        }
        self.hold(from, to, link);
    }

    fn pull(&mut self, a: usize, b: usize, long: f32, by: f32) {
        let between = sub(self.points[b], self.points[a]);
        let now = len(between).max(1e-6);
        let fix = scale(between, (now - long) / now * by);
        self.points[a] = add(self.points[a], fix);
        self.points[b] = sub(self.points[b], fix);
    }

    /// The cord's line at `t` (0..1), smooth through the points (Catmull-Rom).
    fn line(&self, t: f32) -> V3 {
        let last = self.points.len() - 1;
        let x = t.clamp(0.0, 1.0) * last as f32;
        let i = (x as usize).min(last - 1);
        let f = x - i as f32;
        let p = |k: isize| self.points[(i as isize + k).clamp(0, last as isize) as usize];
        let (a, b, c, d) = (p(-1), p(0), p(1), p(2));
        std::array::from_fn(|k| {
            0.5 * (2.0 * b[k]
                + (c[k] - a[k]) * f
                + (2.0 * a[k] - 5.0 * b[k] + 4.0 * c[k] - d[k]) * f * f
                + (3.0 * b[k] - a[k] - 3.0 * c[k] + d[k]) * f * f * f)
        })
    }

    /// The coil's triangles (plain wire at both ends).
    pub fn draw(&self, size: f32, out: &mut Vec<Vertex>) {
        if self.points.len() < POINTS {
            return;
        }
        let rings = (TURNS as usize) * AROUND;
        let long: f32 = self.points.windows(2).map(|w| len(sub(w[1], w[0]))).sum();
        // Pulled, the coil gets thinner.
        let coil = COIL * size / (0.75 + 0.25 * (long / (REST * size)).clamp(1.0, 4.0));
        let wire = WIRE * size;
        let mut side = [0.0; 3];
        let centres: Vec<V3> = (0..=rings)
            .map(|i| {
                let t = i as f32 / rings as f32;
                let at = self.line(t);
                let along = unit(sub(self.line(t + 0.004), self.line(t - 0.004)));
                if i == 0 {
                    side = unit(cross(along, if along[1].abs() < 0.9 { [0.0, 1.0, 0.0] } else { [1.0, 0.0, 0.0] }));
                }
                side = unit(sub(side, scale(along, dot(side, along))));
                let other = cross(along, side);
                let ease = |x: f32| {
                    let x = x.clamp(0.0, 1.0);
                    x * x * (3.0 - 2.0 * x)
                };
                let wide = coil * ease((t - 0.08) / 0.05) * ease((0.90 - t) / 0.05);
                let turn = t * TURNS * std::f32::consts::TAU;
                add(at, add(scale(side, turn.cos() * wide), scale(other, turn.sin() * wide)))
            })
            .collect();
        let mut round = [0.0f32; 3];
        let mut last: Option<[(V3, V3); SIDES]> = None;
        for i in 0..centres.len() {
            let along = unit(sub(centres[(i + 1).min(rings)], centres[i.saturating_sub(1)]));
            if i == 0 {
                round = unit(cross(along, if along[1].abs() < 0.9 { [0.0, 1.0, 0.0] } else { [1.0, 0.0, 0.0] }));
            }
            round = unit(sub(round, scale(along, dot(round, along))));
            let other = cross(along, round);
            let ring: [(V3, V3); SIDES] = std::array::from_fn(|s| {
                let a = s as f32 / SIDES as f32 * std::f32::consts::TAU;
                let n = add(scale(round, a.cos()), scale(other, a.sin()));
                (add(centres[i], scale(n, wire)), n)
            });
            if let Some(last) = last {
                for s in 0..SIDES {
                    let t = (s + 1) % SIDES;
                    for (p, n) in [last[s], last[t], ring[t], last[s], ring[t], ring[s]] {
                        out.push(Vertex::new(p, n, RUBBER, [26, 26, 26]));
                    }
                }
            }
            last = Some(ring);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settled(to: V3) -> Cord {
        let mut cord = Cord::default();
        let from = End { at: [-0.0725, -0.0135, 0.026], out: [0.0, 0.0, 1.0] };
        for _ in 0..240 {
            cord.step(1.0 / 60.0, from, End { at: to, out: [0.0, -1.0, 0.0] }, [0.0; 3], &IDENTITY, &IDENTITY, 1.0);
        }
        cord
    }

    #[test]
    fn it_hangs_still_and_stays_out_of_the_radio() {
        let mut cord = settled([0.12, 0.05, 0.0]);
        assert!(cord.points.iter().any(|p| p[1] < -0.03), "it sags");
        for p in &cord.points[2..POINTS - 2] {
            let inside = p[0].abs() < 0.092 && p[1].abs() < 0.028 && (p[2] + 0.0815).abs() < 0.0875;
            assert!(!inside, "{p:?} in the radio");
        }
        let was = cord.points.clone();
        let from = End { at: [-0.0725, -0.0135, 0.026], out: [0.0, 0.0, 1.0] };
        cord.step(1.0 / 60.0, from, End { at: [0.12, 0.05, 0.0], out: [0.0, -1.0, 0.0] }, [0.0; 3], &IDENTITY, &IDENTITY, 1.0);
        let moved = was.iter().zip(&cord.points).map(|(a, b)| len(sub(*a, *b))).fold(0.0, f32::max);
        assert!(moved < 0.0006, "still trembling: {moved} m a frame");
    }

    #[test]
    fn it_stretches_to_the_mouth() {
        let cord = settled([-0.4, 0.3, 0.6]);
        let longest = cord.points.windows(2).map(|w| len(sub(w[1], w[0]))).fold(0.0, f32::max);
        assert!(longest < 0.07, "no gap in it: {longest}");
        let mut out = Vec::new();
        cord.draw(1.0, &mut out);
        assert!(out.len() > 10_000 && out.iter().all(|v| v.at.iter().all(|x| x.is_finite())));
    }
}
