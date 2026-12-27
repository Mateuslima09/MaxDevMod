//! Where each trailer's crank is, and the person at it (owner 2026-12-24: "stick the character to that crank, and turn the
//! way it does"): the body stands where its hands meet the crank's grip, and the legs go by the crank's own angle.
//! docs/personagem/TRANSICOES.md §20.

/// A trailer leg's crank, in the trailer's own space (right, up, back; metres).
pub(super) struct Crank {
    /// The leg's model.
    pub leg: &'static str,
    /// The middle of its grip, on the shaft it turns about.
    pub shaft: [f32; 3],
    pub radius: f32,
    /// Frames of the leg's animation (down to up), the one its crank begins to turn at, and the grip's angle in each
    /// from there (degrees: 0 toward the trailer's front, 90 up); before and after them it unfolds and folds away.
    pub frames: usize,
    pub first: usize,
    pub angles: &'static [i16],
}

/// The person's animation (`girar_manivela.py`): the shaft ahead of the feet and over them, and the hands' circle.
const AHEAD: f64 = 0.381;
pub(super) const HEIGHT: f64 = 1.02;
const RADIUS: f64 = 0.237;
/// Where the hands take it (degrees): at the bottom. The crank this little past it already is taken there too, the hands
/// catching up with it over the first `EVENS` of a turn.
const TAKEN: f32 = -90.0;
const NEAR: f32 = 25.0;
const EVENS: f32 = 0.35;

pub(super) fn find(leg: &str) -> Option<&'static Crank> {
    super::cranks_table::CRANKS.iter().find(|crank| crank.leg == leg)
}

/// A crank being turned, the legs `up` or down.
#[derive(Clone, Copy)]
pub(super) struct Turning {
    crank: &'static Crank,
    up: bool,
    /// The grip's angle as it's taken, at the end, and how far behind it the hands are at first (degrees).
    from: f32,
    to: f32,
    behind: f32,
}

/// Where the body stands (the trailer's right and back, metres), whether it looks to the trailer's back, and how far the
/// grip is over where the animation has it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Stand {
    pub right: f64,
    pub back: f64,
    pub faces_back: bool,
    pub over: f64,
}

impl Turning {
    /// None if the crank is on the trailer's other side.
    pub(super) fn new(crank: &'static Crank, up: bool, on_right: bool) -> Option<Self> {
        if (crank.shaft[0] > 0.0) != on_right {
            return None;
        }
        let (low, high) = (f32::from(*crank.angles.first()?), f32::from(*crank.angles.last()?));
        let (rest, to) = if up { (low, high) } else { (high, low) };
        let way = (to - rest).signum();
        let ahead = ((TAKEN - rest) * way).rem_euclid(360.0);
        let (from, behind) = if ahead > 360.0 - NEAR { (rest, 360.0 - ahead) } else { (rest + way * ahead, 0.0) };
        Some(Self { crank, up, from, to, behind })
    }

    /// The crank's turns, taken to let go.
    pub(super) fn turns(&self) -> f32 {
        (self.to - self.from).abs() / 360.0
    }

    /// The person's turns once the crank has turned this far.
    pub(super) fn person(&self, turned: f32) -> f32 {
        let t = (turned / EVENS).clamp(0.0, 1.0);
        turned + self.behind / 360.0 * t * t * (3.0 - 2.0 * t)
    }

    /// Whether the person turns it as the legs' "up" animation goes (over the top, away from them).
    pub(super) fn over_the_top(&self) -> bool {
        (self.to > self.from) == (self.crank.shaft[0] > 0.0)
    }

    fn angle(&self, turned: f32) -> f32 {
        self.from + (self.to - self.from).signum() * 360.0 * turned.clamp(0.0, self.turns())
    }

    /// The legs' place (0 down, 1 up): `ready` of the way (0 to 1) from folded to where it's taken, then `turned`.
    pub(super) fn place(&self, ready: f32, turned: f32) -> f32 {
        let angles = self.crank.angles;
        let (angle, rising) = (self.angle(turned), angles[angles.len() - 1] > angles[0]);
        let past = angles.iter().position(|&a| if rising { f32::from(a) >= angle } else { f32::from(a) <= angle });
        let at = match past {
            Some(0) => 0.0,
            Some(k) => {
                let (a, b) = (f32::from(angles[k - 1]), f32::from(angles[k]));
                (k - 1) as f32 + (angle - a) / (b - a)
            }
            None => (angles.len() - 1) as f32,
        };
        let place = (self.crank.first as f32 + at) / (self.crank.frames - 1) as f32;
        let folded = if self.up { 0.0 } else { 1.0 };
        folded + (place - folded) * ready.clamp(0.0, 1.0)
    }

    /// Where the body stands for its hands to be on the grip, the crank `turned` this far: a crank bigger or smaller than
    /// the animation's takes the body a little with it.
    pub(super) fn stand(&self, turned: f32) -> Stand {
        let [right, up, back] = self.crank.shaft.map(f64::from);
        let faces_back = right > 0.0;
        // Along the way the body looks, as the trailer's back.
        let way = if faces_back { 1.0 } else { -1.0 };
        let psi = f64::from(self.angle(turned)).to_radians();
        let more = f64::from(self.crank.radius) - RADIUS;
        Stand { right, back: back - way * AHEAD - more * psi.cos(), faces_back, over: up - HEIGHT + more * psi.sin() }
    }
}

#[cfg(test)]
mod tests {
    use super::super::cranks_table::CRANKS;
    use super::*;

    const CURTAIN: &str = "/vehicle/trailer_eu/scs_box/curtain_sider/trailer_brace.pmd";

    #[test]
    fn every_crank_turns_one_way_only() {
        assert!(CRANKS.len() >= 70);
        for crank in CRANKS {
            let way = (crank.angles[crank.angles.len() - 1] - crank.angles[0]).signum();
            assert!(crank.angles.windows(2).all(|two| (two[1] - two[0]) * way >= 0), "{}", crank.leg);
            assert!(crank.first + crank.angles.len() <= crank.frames, "{}", crank.leg);
            assert!((0.8..1.4).contains(&crank.shaft[1]) && (0.1..0.42).contains(&crank.radius), "{}", crank.leg);
        }
    }

    #[test]
    fn the_legs_go_all_the_way_and_never_back() {
        for crank in CRANKS {
            for up in [true, false] {
                let turning = Turning::new(crank, up, crank.shaft[0] > 0.0).unwrap();
                assert!(Turning::new(crank, up, crank.shaft[0] < 0.0).is_none());
                assert!((3.9..=10.3).contains(&turning.turns()), "{} {}", crank.leg, turning.turns());
                let folded = if up { 0.0 } else { 1.0 };
                assert_eq!(turning.place(0.0, 0.0), folded);
                let way = if up { 1.0 } else { -1.0 };
                let (mut place, mut person) = (folded, -1.0);
                for k in 0..=200 {
                    let turned = turning.turns() * k as f32 / 200.0;
                    let next = turning.place(1.0, turned);
                    assert!((next - place) * way >= -1e-4, "{} {up} {k}: {place} {next}", crank.leg);
                    assert!(turning.person(turned) > person);
                    (place, person) = (next, turning.person(turned));
                }
                assert!((place - (1.0 - folded)).abs() < 0.13, "{} {up}: {place}", crank.leg);
            }
        }
    }

    /// The hands (as the animation has them, from where the body stands) on the crank's grip, all the way round.
    #[test]
    fn the_hands_are_on_the_grip() {
        for crank in CRANKS {
            for up in [true, false] {
                let turning = Turning::new(crank, up, crank.shaft[0] > 0.0).unwrap();
                for k in 0..=100 {
                    let turned = turning.turns() * k as f32 / 100.0;
                    if turned < EVENS && turning.behind > 0.0 {
                        continue;
                    }
                    let sign = if turning.over_the_top() { 1.0 } else { -1.0 };
                    let psi = f64::from((0.75 + sign * turning.person(turned)) * 360.0).to_radians();
                    let stand = turning.stand(turned);
                    let way = if stand.faces_back { 1.0 } else { -1.0 };
                    let hands = [HEIGHT + stand.over + RADIUS * psi.sin(), stand.back + way * (AHEAD - RADIUS * psi.cos())];
                    let angle = f64::from(turning.angle(turned)).to_radians();
                    let (r, [_, y, z]) = (f64::from(crank.radius), crank.shaft.map(f64::from));
                    let off = (hands[0] - y - r * angle.sin()).hypot(hands[1] - z + r * angle.cos());
                    // Facing the front, the circle's correction is the same: toward the trailer's front is ahead.
                    assert!(off < 0.002, "{} {up} {turned}: {off}", crank.leg);
                }
            }
        }
    }

    #[test]
    fn the_curtain_trailers_crank_turns_toward_the_person_going_up() {
        let turning = Turning::new(find(CURTAIN).unwrap(), true, true).unwrap();
        assert!(!turning.over_the_top());
        assert!((turning.turns() - 5.0).abs() < 0.01);
        assert!(find("/vehicle/trailer_eu/nothing.pmd").is_none());
    }
}
