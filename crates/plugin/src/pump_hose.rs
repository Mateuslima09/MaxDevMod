//! The fuel pump's hose (owner 2026-12-26: "the hose comes out of the pump and stretches as I walk with it, not
//! straight: along the ground, like a hose in real life"): a rope of points from the pump to the nozzle in the hand,
//! with its weight, its stiffness and the ground's grip. The pump lets more of it out as the nozzle goes away, and what
//! isn't needed any more lies where it fell. Only the shape is worked out here (no game nor drawing), in metres from
//! any origin near the pump, y up.

type V3 = [f32; 3];

/// The hose's radius, and between two of its points.
pub const RADIUS: f32 = 0.0145;
const LINK: f32 = 0.08;
/// Out of the pump at first, and at most (metres).
const FIRST: f32 = 3.2;
pub const LONGEST: f32 = 12.0;
/// How much longer than the way to the nozzle it's kept (the drop to the ground besides), and how fast it's let out.
const SLACK: f32 = 1.24;
const LET_OUT: f32 = 4.0;
/// The person's legs, for the hose to go round (a post this wide, up to the hips).
const LEGS: f32 = 0.19;
const HIPS: f32 = 0.95;
const STEP: f32 = 1.0 / 120.0;
/// How softly the drawn hose follows (seconds), and how fast the legs and the truck may push it aside (metres a step).
const SOFT: f32 = 0.08;
const ASIDE: f32 = 0.010;
/// Lying, less than this a step it stays where it is (metres).
const GRIP: f32 = 0.0003;
/// The part of a correction kept as speed: along and down, and up.
const KICK: f32 = 0.3;
const KICK_UP: f32 = 0.3;
const ROUNDS: usize = 24;

/// An end of it: where it's held, and which way the hose leaves it.
#[derive(Clone, Copy)]
pub struct End {
    pub at: V3,
    pub out: V3,
}

/// What it lies on and goes round: the ground's height at an x and z, and where the person stands (x and z).
pub struct Round<'a> {
    pub ground: &'a dyn Fn(f32, f32) -> f32,
    pub person: Option<[f32; 2]>,
    /// The truck's side: a place on it and the way out from it (x and z). What lies low stays out of it.
    pub wall: Option<([f32; 2], [f32; 2])>,
}

/// Up to this high the hose stays out of the truck (its wheels, its tank).
const WALL_HIGH: f32 = 0.6;

/// The rope: the first point at the pump, the last at the nozzle.
#[derive(Default)]
pub struct Hose {
    points: Vec<V3>,
    before: Vec<V3>,
    /// The link by the pump, growing as the hose is let out: whole, another begins (none pops in).
    spare: f32,
    left: f32,
    /// The nozzle's end as the hose has it, following the hand smoothly between frames.
    held: Option<End>,
    /// Which side of the legs it passes (kept till it's well over on the other).
    side: f32,
    /// As drawn: the points followed softly.
    shown: Vec<V3>,
}

fn sub(a: V3, b: V3) -> V3 {
    std::array::from_fn(|i| a[i] - b[i])
}
fn along(a: V3, d: V3, by: f32) -> V3 {
    std::array::from_fn(|i| a[i] + d[i] * by)
}
fn len(a: V3) -> f32 {
    a.iter().map(|v| v * v).sum::<f32>().sqrt()
}

impl Hose {
    pub fn points(&self) -> &[V3] {
        &self.shown
    }

    /// How much of it is out of the pump (metres).
    pub fn out(&self) -> f32 {
        self.points.len().saturating_sub(2) as f32 * LINK + self.spare
    }

    /// `dt` seconds on, held at both ends.
    pub fn step(&mut self, dt: f32, pump: End, nozzle: End, round: &Round) {
        let lost = self.points.first().is_none_or(|p| len(sub(*p, pump.at)) > 0.5)
            || self.points.iter().flatten().any(|v| !v.is_finite());
        if lost {
            self.lay(pump, nozzle, round);
            self.held = None;
        }
        self.left = (self.left + dt.max(0.0)).min(0.05);
        // The hand goes from where it was to where it is over the frame's steps, not in one jerk at the first of them.
        let from = self.held.filter(|was| len(sub(was.at, nozzle.at)) < 0.5).unwrap_or(nozzle);
        let to = nozzle;
        let steps = (self.left / STEP).floor().max(1.0);
        let mut done = 0.0;
        while self.left >= STEP {
            self.left -= STEP;
            done += 1.0;
            let t = done / steps;
            let nozzle =
                End { at: along(from.at, sub(to.at, from.at), t), out: along(from.out, sub(to.out, from.out), t) };
            self.held = Some(nozzle);
            self.let_out(pump, nozzle, round);
            self.once(pump, nozzle, round);
        }
        if self.points.len() > 3 {
            self.hold(pump, nozzle);
        }
        self.show(dt);
    }

    /// The drawn hose follows the worked-out one softly, close to its ends (held in the hand, at the pump) at once.
    fn show(&mut self, dt: f32) {
        let n = self.points.len();
        if self.shown.len() != n {
            self.shown = self.points.clone();
            return;
        }
        for i in 0..n {
            let from_end = i.min(n - 1 - i) as f32;
            let slow = SOFT * (from_end / 12.0).min(1.0);
            let part = if slow < 1e-4 { 1.0 } else { 1.0 - (-dt.max(0.0) / slow).exp() };
            self.shown[i] = along(self.shown[i], sub(self.points[i], self.shown[i]), part);
        }
    }

    /// Just taken: down from the pump, along the ground in a lazy curve, up to the nozzle.
    fn lay(&mut self, pump: End, nozzle: End, round: &Round) {
        let count = (FIRST.max(self.needed(pump, nozzle, round)) / LINK).ceil() as usize + 1;
        let way = sub(nozzle.at, pump.at);
        self.points = (0..count)
            .map(|i| {
                let t = i as f32 / (count - 1) as f32;
                let mut p = along(pump.at, way, t);
                let aside = (t * std::f32::consts::PI).sin() * 0.35;
                let flat = (way[0] * way[0] + way[2] * way[2]).sqrt().max(0.01);
                p[0] += way[2] / flat * aside;
                p[2] -= way[0] / flat * aside;
                p[1] = p[1].max((round.ground)(p[0], p[2]) + RADIUS);
                p
            })
            .collect();
        self.before = self.points.clone();
        self.spare = LINK;
        self.shown.clear();
        // Fallen and still before it's first seen.
        for _ in 0..240 {
            self.once(pump, nozzle, round);
        }
    }

    /// The hose the nozzle's place asks for: down to the ground at both ends, and along it.
    fn needed(&self, pump: End, nozzle: End, round: &Round) -> f32 {
        let drop = |e: End| (e.at[1] - (round.ground)(e.at[0], e.at[2])).max(0.0);
        let flat = ((nozzle.at[0] - pump.at[0]).powi(2) + (nozzle.at[2] - pump.at[2]).powi(2)).sqrt();
        ((drop(pump) + drop(nozzle)) * 0.85 + flat * SLACK).min(LONGEST)
    }

    fn let_out(&mut self, pump: End, nozzle: End, round: &Round) {
        let short = self.needed(pump, nozzle, round) - self.out();
        if short <= 0.0 {
            return;
        }
        self.spare += short.min(LET_OUT * STEP);
        while self.spare >= LINK {
            self.spare -= LINK;
            // From the pump: where the hose leaves it, the rest already a link away.
            let at = along(self.points[1], pump.out, 0.002);
            self.points.insert(2, at);
            self.before.insert(2, at);
            if self.shown.len() > 2 {
                self.shown.insert(2, at);
            }
        }
    }

    fn hold(&mut self, pump: End, nozzle: End) {
        let n = self.points.len();
        self.points[0] = pump.at;
        self.points[1] = along(pump.at, pump.out, LINK);
        self.points[n - 1] = nozzle.at;
        self.points[n - 2] = along(nozzle.at, nozzle.out, LINK);
    }

    fn once(&mut self, pump: End, nozzle: End, round: &Round) {
        for (p, b) in self.points.iter_mut().zip(&mut self.before) {
            let lying = p[1] <= (round.ground)(p[0], p[2]) + RADIUS * 1.3;
            let mut speed = sub(*p, *b);
            // Rubber on concrete: it drags, and slow enough it stays.
            let keep = if lying { 0.80 } else { 0.985 };
            speed = speed.map(|v| v * keep);
            if lying && len([speed[0], 0.0, speed[2]]) < 0.00012 {
                speed = [0.0, speed[1], 0.0];
            }
            // Never faster than 12 m/s.
            let fast = len(speed);
            if fast > 0.1 {
                speed = speed.map(|v| v * 0.1 / fast);
            }
            *b = *p;
            *p = along(*p, speed, 1.0);
            p[1] -= 9.8 * STEP * STEP;
        }
        let n = self.points.len();
        self.aside(nozzle, round);
        let fell = self.points.clone();
        for _ in 0..ROUNDS {
            self.hold(pump, nozzle);
            for i in (0..n - 1).chain((0..n - 1).rev()) {
                self.pull(i, i + 1, if i == 1 { self.spare } else { LINK }, 0.5);
            }
            // Thick rubber: it bends wide (no tighter than about 45 cm across), and holds a little of itself up.
            for (skip, least, by) in [(2, 1.93, 0.25), (4, 3.62, 0.2), (7, 5.4, 0.12)] {
                for i in 2..n.saturating_sub(skip) {
                    if len(sub(self.points[i], self.points[i + skip])) < LINK * least {
                        let high = [self.points[i][1], self.points[i + skip][1]];
                        self.pull(i, i + skip, LINK * least, by);
                        // Along the ground, not up off it: a bend coming tight lay down, it didn't hop.
                        for (at, high) in [i, i + skip].into_iter().zip(high) {
                            let p = &mut self.points[at];
                            if p[1] > high && high < (round.ground)(p[0], p[2]) + 0.06 {
                                p[1] = high;
                            }
                        }
                    }
                }
            }
            for p in &mut self.points {
                p[1] = p[1].max((round.ground)(p[0], p[2]) + RADIUS);
            }
        }
        self.hold(pump, nozzle);
        // What the links, the bends and the ground put right moves a point, but hardly throws it: left whole, each
        // step of the hand came back as a kick and the hose hopped (owner 2026-12-26: "it keeps jumping").
        for ((p, b), fell) in self.points.iter_mut().zip(&mut self.before).zip(&fell) {
            // Lying, what would hardly move it doesn't: the ground grips it.
            let floor = (round.ground)(p[0], p[2]) + RADIUS * 1.3;
            if p[1] <= floor && b[1] <= floor && len([p[0] - b[0], 0.0, p[2] - b[2]]) < GRIP {
                (p[0], p[2]) = (b[0], b[2]);
                *b = *p;
                continue;
            }
            let put = sub(*p, *fell);
            let up = if put[1] > 0.0 { KICK_UP } else { KICK };
            *b = [b[0] + put[0] * (1.0 - KICK), b[1] + put[1] * (1.0 - up), b[2] + put[2] * (1.0 - KICK)];
        }
    }

    /// Out of the legs and of the truck: slid a little each step, both now and before, so with no speed from it.
    fn aside(&mut self, nozzle: End, round: &Round) {
        let n = self.points.len();
        let mut ways = Vec::new();
        if let Some([x, z]) = round.person {
            // Always out on the side of the hand that holds the nozzle, never between the legs nor round the front.
            let flat = (nozzle.out[0].powi(2) + nozzle.out[2].powi(2)).sqrt().max(1e-3);
            let back = [nozzle.out[0] / flat, nozzle.out[2] / flat];
            let hand = (nozzle.at[0] - x) * -back[1] + (nozzle.at[2] - z) * back[0];
            if self.side == 0.0 || hand * self.side < -0.08 {
                self.side = if hand < 0.0 { -1.0 } else { 1.0 };
            }
            let side = [-back[1] * self.side, back[0] * self.side];
            for (i, p) in self.points.iter().enumerate().take(n - 2).skip(2) {
                let (dx, dz) = (p[0] - x, p[2] - z);
                if dx * dx + dz * dz < LEGS * LEGS && p[1] < (round.ground)(x, z) + HIPS {
                    let along = dx * back[0] + dz * back[1];
                    let out = (LEGS * LEGS - along * along).max(0.0).sqrt() - (dx * side[0] + dz * side[1]);
                    ways.push((i, side.map(|v| v * out)));
                }
            }
        }
        if let Some((at, out)) = round.wall {
            for (i, p) in self.points.iter().enumerate().take(n - 2).skip(2) {
                let inside = (at[0] - p[0]) * out[0] + (at[1] - p[2]) * out[1];
                if inside > 0.0 && p[1] < (round.ground)(p[0], p[2]) + WALL_HIGH {
                    ways.push((i, out.map(|v| v * inside)));
                }
            }
        }
        for (i, way) in ways {
            let part = 0.25_f32.min(ASIDE / (way[0] * way[0] + way[1] * way[1]).sqrt().max(1e-6));
            for at in [&mut self.points[i], &mut self.before[i]] {
                at[0] += way[0] * part;
                at[2] += way[1] * part;
            }
        }
    }

    fn pull(&mut self, a: usize, b: usize, long: f32, by: f32) {
        let between = sub(self.points[b], self.points[a]);
        let now = len(between).max(1e-6);
        let fix = (now - long) / now * by;
        self.points[a] = along(self.points[a], between, fix);
        self.points[b] = along(self.points[b], between, -fix);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PUMP: End = End { at: [0.0, 1.1, 0.0], out: [1.0, 0.0, 0.0] };

    fn hand(x: f32, z: f32) -> End {
        End { at: [x, 0.95, z], out: [-0.85, -0.53, 0.0] }
    }

    fn walked(hose: &mut Hose, from: [f32; 2], to: [f32; 2], secs: f32) {
        let frames = (secs * 60.0) as usize;
        for f in 1..=frames {
            let t = f as f32 / frames as f32;
            let at = hand(from[0] + (to[0] - from[0]) * t, from[1] + (to[1] - from[1]) * t);
            hose.step(1.0 / 60.0, PUMP, at, &Round { ground: &|_, _| 0.0, person: None, wall: None });
        }
    }

    #[test]
    fn it_hangs_to_the_ground_and_lies_on_it() {
        let mut hose = Hose::default();
        walked(&mut hose, [2.5, 0.0], [2.5, 0.0], 2.0);
        let lying = hose.points().iter().filter(|p| p[1] < RADIUS * 1.5).count();
        assert!(lying > 5, "{lying} on the ground");
        assert!(hose.points().iter().all(|p| p[1] >= RADIUS * 0.99), "none under it");
    }

    #[test]
    fn more_comes_out_as_the_nozzle_goes_and_its_links_hold() {
        let mut hose = Hose::default();
        walked(&mut hose, [1.0, 0.0], [1.0, 0.0], 1.0);
        let first = hose.out();
        walked(&mut hose, [1.0, 0.0], [7.0, 2.0], 5.0);
        assert!(hose.out() > first + 3.0, "{first} then {}", hose.out());
        for w in hose.points().windows(2) {
            let l = len(sub(w[1], w[0]));
            assert!((0.5..1.35).contains(&(l / LINK)), "a link of {l}");
        }
        let far = hose.out();
        walked(&mut hose, [7.0, 2.0], [3.0, 0.0], 4.0);
        assert!((hose.out() - far).abs() < 0.2, "it stays out, on the ground");
    }

    #[test]
    fn left_alone_it_lies_still() {
        let mut hose = Hose::default();
        walked(&mut hose, [1.0, 0.0], [4.0, 1.0], 3.0);
        walked(&mut hose, [4.0, 1.0], [4.0, 1.0], 4.0);
        let was = hose.points().to_vec();
        walked(&mut hose, [4.0, 1.0], [4.0, 1.0], 1.0);
        let moved = was.iter().zip(hose.points()).map(|(a, b)| len(sub(*a, *b))).fold(0.0, f32::max);
        assert!(moved < 0.01, "moved {moved}");
    }

    /// Owner 2026-12-26: "depending on where it goes it shakes like mad, as if something touched it". Turning about with
    /// it round the legs, points went 79 cm off their way in a frame.
    #[test]
    fn round_the_legs_it_slides_and_never_jumps() {
        let mut hose = Hose::default();
        let mut seen: Vec<Vec<V3>> = Vec::new();
        for frame in 0..480 {
            let turn = ((frame as f32 / 60.0 - 1.0) / 5.0).clamp(0.0, 1.0) * std::f32::consts::TAU;
            let (s, c) = turn.sin_cos();
            let nozzle =
                End { at: [3.0 + 0.25 * c - 0.22 * s, 0.95, 0.25 * s + 0.22 * c], out: [-0.82 * c, -0.57, -0.82 * s] };
            hose.step(1.0 / 60.0, PUMP, nozzle, &Round { ground: &|_, _| 0.0, person: Some([3.0, 0.0]), wall: None });
            seen.push(hose.points().to_vec());
        }
        for w in seen[40..].windows(3) {
            let least = w.iter().map(Vec::len).min().unwrap();
            for i in 3..least - 3 {
                let [a, b, c] = [0, 1, 2].map(|k| w[k][w[k].len() - 1 - i]);
                let off = len(sub(sub(c, b), sub(b, a)));
                assert!(off < 0.03, "{off} m off its way in a frame");
            }
        }
    }
}
