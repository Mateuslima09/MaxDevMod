//! MAXDEV LIFE — Animation Manager catalog & timing profiles.
//!
//! Pure, safe animation timing descriptors (Gait, Once, Crouch, Stop, Phone, Settle, CrouchWalk),
//! individual animation clock step/piece helpers, and the roster of MaxDevMod character profiles (PEOPLE).
//! Preserves exact Mixamo 30 FPS timings and footstep phases for all 7 built-in characters.

/// An animation's steps: its cycle (seconds) and when in it each foot comes down (seconds from its start), so
/// the step's sound is heard as the foot is seen to land (owner 2026-11-05: "the sound isn't in step").
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Gait {
    pub cycle: f32,
    pub steps: [f32; 2],
}

impl Gait {
    /// Whether a foot came down between the animation at `before` and at `now` (seconds of it).
    pub(super) fn stepped(&self, before: f32, now: f32) -> bool {
        now > before
            && self.steps.iter().any(|&at| ((now - at) / self.cycle).floor() > ((before - at) / self.cycle).floor())
    }
}

/// The game's walking people (`walk/walk_01.pma`): a step each 0.75 m at 1.6 m/s, as their sound always was.
pub(super) const GAME_WALK: Gait = Gait { cycle: 0.9375, steps: [0.0, 0.46875] };
/// The steps of the person walking as `walking` (a `CHARACTER_PEOPLE` name), and running if it has a running
/// animation of its own (the game's people have none: they run with the walking one played faster).
pub(super) fn gaits(walking: &str) -> (Gait, Option<Gait>) {
    profile(walking).map_or((GAME_WALK, None), |person| (person.walk, person.run))
}

/// How high the eyes of the person walking as `walking` are over their feet (metres), where the first-person camera
/// goes (the walking camera's eyes are 1.8 m up).
pub(super) fn eye_height(walking: &str) -> f64 {
    profile(walking).map_or(1.62, |person| person.eyes)
}

/// A jump's animation, played once straight through, the physics' jump starting at its take-off (seconds of it):
/// its length, where it starts, where the feet leave the ground (the physics lifting the body then), and from when
/// on walking cuts it (the feet down). Its time in the air is about the physics' (0.6 s at 3 m/s). It was held at
/// its top while in the air and sent to its landing as the physics landed: frozen poses, "climbing something" and
/// "the cylinder goes up and down, then the animation" (owner's tests, 2026-11-05).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Once {
    pub length: f32,
    pub from: f32,
    pub takeoff: f32,
    pub land: f32,
    pub cut_after: f32,
}

/// How long before its feet come down a jump's animation waits while the physics is still in the air (seconds).
pub(super) const BEFORE_LANDING: f32 = 1.0 / 30.0;
/// How far short of its end a jump's animation stops (seconds): its end is its loop's start, its first frame.
pub(super) const END_MARGIN: f32 = 1.0 / 120.0;

/// A crouch's animation (seconds of it): its length, where it's at the bottom (held while the crouch key is), and
/// where it's stood up again (done).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Crouch {
    pub length: f32,
    pub bottom: f32,
    pub up: f32,
}

/// One second of an animation at 30 frames a second, Mixamo's (its frame `f`, counted from 1, is at `frame(f)`).
const fn frame(f: f32) -> f32 {
    (f - 1.0) / 30.0
}

/// Stopping's animation, played as walking or running stops (walking again cuts it): where it starts and its
/// length (seconds).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Stop {
    pub from: f32,
    pub length: f32,
}

/// The phone's animations: standing with it (`<prefix>_text`, from its start as the phone opens, looping back to
/// `back`, not taking the phone up again, over its `length`) and walking with it (`<prefix>_txwalk`, looping).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Phone {
    pub back: f32,
    /// Where typing goes back from: after it Mixamo's puts the phone down by itself (a jump of 59 cm each ~17 s).
    pub end: f32,
    pub length: f32,
}

/// Walking into standing (owner 2026-11-06, "no sudden change to standing": `docs/personagem/TRANSICOES.md`): the
/// engine blends no animations, so one was made in Blender (`tools/personagem/transicao_parar.py`,
/// `<prefix>_settle`): [`PIECES`] pieces of `piece` seconds each, a piece from the walk's pose at that piece of its
/// cycle, held, into standing's first frame. As walking stops, the piece nearest to where the walk was plays (at once:
/// no step more), then standing from its first frame. The first try had the walk go on into standing, after
/// waiting for its next quarter: "two, three steps, as if sliding", with the body already still (owner). Its pieces'
/// length (from its first frame to its last, standing's), and standing's (seconds).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Settle {
    pub piece: f32,
    pub idle: f32,
    /// How many pieces the animation has: [`PIECES`] walking into standing, or twice that when running into standing
    /// follows them (pieces `PIECES..2 × PIECES`, `tools/personagem/transicao_parar_v2.py`, padrão v1.1, 2026-12-11).
    pub pieces: usize,
    /// Pieces for each gait's cycle ([`PIECES`], or 16 for the tattooed man: the way in starts at most 1/32 of a
    /// cycle, about a frame, from where the walk or the run was, so the switch shows no jump; owner 2026-12-11).
    pub per_gait: usize,
    /// Seconds held before and after each piece in the animation (each piece's first frame before, standing's first
    /// after), never played if the game draws it where the plugin counts: a margin, so the game drawing it a little
    /// ahead (or behind) shows standing (or the walk's pose) held, not the next piece's walking pose ("at the end of
    /// stopping it starts the animation again", owner 2026-12-11; `TRANSICOES.md` §11). 0 for the first pieces.
    pub lead: f32,
    pub tail: f32,
}

/// How many pieces of the walk's cycle have a way into standing ([`Settle`]).
pub(super) const PIECES: usize = 8;

/// Walking into standing as it goes ([`Settle`]): `piece`'s way playing, `at` seconds into it (`started` once its
/// clock is there).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Settling {
    pub(super) piece: usize,
    pub(super) at: f32,
    pub(super) started: bool,
}

/// Where walking stops, its clock at `clock` (seconds) on a cycle of `cycle`: the piece of it nearest.
pub(super) fn nearest_piece(clock: f32, cycle: f32) -> usize {
    ((clock.rem_euclid(cycle) / cycle * PIECES as f32).round() as usize) % PIECES
}

impl Settle {
    /// Where in the animation `piece`'s way starts (seconds: each piece has its frames, and a frame more between,
    /// with its margins before and after: `lead`, `tail`).
    pub(super) fn start(&self, piece: usize) -> f32 {
        piece as f32 * self.span() + self.lead
    }

    /// One piece with its margins, to the next one's first frame (seconds).
    fn span(&self) -> f32 {
        self.lead + self.piece + 1.0 / 30.0 + self.tail
    }

    /// Whether it has running into standing too (pieces from [`PIECES`] on).
    pub(super) fn runs(&self) -> bool {
        self.pieces >= 2 * self.per_gait
    }

    /// Where a gait stops, its clock at `clock` on a cycle of `cycle`: the nearest of its `per_gait` pieces.
    pub(super) fn nearest(&self, clock: f32, cycle: f32) -> usize {
        let n = self.per_gait.max(1);
        ((clock.rem_euclid(cycle) / cycle * n as f32).round() as usize) % n
    }

    /// The whole animation's length (seconds), as the game loops it.
    pub(super) fn length(&self) -> f32 {
        self.pieces as f32 * self.span() - 1.0 / 30.0
    }
}

/// A gait on the move: walking, running, or walking crouched.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Pace {
    Walk,
    Run,
    Low,
}

/// From one gait to another on the move (owner 2026-12-22: "running, I let go and just go on walking: the animation
/// freezes, a harsh switch"): the engine blends no animations, so they come blended
/// (`tools/personagem/passo_v3.py`, `<prefix>_shift`): for each way ([`Shift::way`]) 16 pieces, one for each
/// sixteenth of the cycle of the gait left, both gaits at the same foot all along.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Shift {
    /// How many ways it has: 2 (running and walking), or 4 with walking crouched.
    pub ways: usize,
}

/// Changing gait as it goes: from one to another, `at` seconds into the piece starting at `start` in the animation
/// (a little under 0 or over it as it begins: exactly where the gait left was), walking's cycle at `phase` at the
/// piece's first frame; `started` once its clock is there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Shifting {
    pub from: Pace,
    pub to: Pace,
    pub start: f32,
    pub at: f32,
    pub phase: f32,
    pub started: bool,
}

impl Shift {
    /// A piece (its first frame to its last), and what is before it (the gait left) and after (the gait come to).
    pub(super) const PIECE: f32 = 13.0 / 30.0;
    const LEAD: f32 = 4.0 / 30.0;
    const BLOCK: f32 = 28.0 / 30.0;
    const WAYS: usize = 16;

    /// The way from `from` toward `to`, and the gait it comes to: between running and walking crouched, by walking.
    fn way(from: Pace, to: Pace) -> Option<(usize, Pace)> {
        match (from, to) {
            (Pace::Run, Pace::Walk | Pace::Low) => Some((0, Pace::Walk)),
            (Pace::Walk, Pace::Run) => Some((1, Pace::Run)),
            (Pace::Walk, Pace::Low) => Some((2, Pace::Low)),
            (Pace::Low, Pace::Walk | Pace::Run) => Some((3, Pace::Walk)),
            _ => None,
        }
    }

    /// Leaving `from` toward `to`, the gait left at `fraction` of its cycle (`cycle` seconds), its phase after
    /// walking's `offset`: the nearest piece, from the very point where the gait is.
    pub(super) fn begin(&self, from: Pace, to: Pace, fraction: f32, cycle: f32, offset: f32) -> Option<Shifting> {
        let (way, to) = Self::way(from, to).filter(|(way, _)| *way < self.ways)?;
        let fraction = fraction.rem_euclid(1.0);
        let nearest = (fraction * Self::WAYS as f32).round();
        let piece = nearest as usize % Self::WAYS;
        Some(Shifting {
            from,
            to,
            start: Self::region(way) + piece as f32 * Self::BLOCK + Self::LEAD,
            at: (fraction - nearest / Self::WAYS as f32) * cycle,
            phase: piece as f32 / Self::WAYS as f32 - offset,
            started: false,
        })
    }

    /// Where in the animation a way's pieces start (seconds).
    fn region(way: usize) -> f32 {
        (way * Self::WAYS) as f32 * Self::BLOCK
    }

    /// Where its person waits, going at `pace`: before the pieces it would play next (an animation is sent on frame
    /// by frame, `person::STEP`: from its end it would be hundreds in one).
    pub(super) fn waits(&self, pace: Pace) -> f32 {
        Self::region(match pace {
            Pace::Run => 0,
            Pace::Walk => 1,
            Pace::Low => 3.min(self.ways - 1),
        })
    }

    /// The whole animation's length (seconds), as the game loops it.
    pub(super) fn length(&self) -> f32 {
        Self::region(self.ways) - 1.0 / 30.0
    }
}

impl Shifting {
    /// Walking's cycle (a fraction) as it is now, the cycles `from` and `to` (seconds): the cadence going from one's
    /// to the other's as the pieces were made (`passo_v3.py`: smootherstep).
    pub(super) fn phase(&self, from: f32, to: f32) -> f32 {
        let u = (self.at / Shift::PIECE).clamp(0.0, 1.0);
        // How much of the time was the other gait's: the smootherstep's integral.
        let other = Shift::PIECE * (u.powi(6) - 3.0 * u.powi(5) + 2.5 * u.powi(4)) + (self.at - Shift::PIECE).max(0.0);
        self.phase + (self.at - other) / from + other / to
    }

    /// Whether it looks like `pace` now (the nearer of the two).
    pub(super) fn nearer(&self, pace: Pace) -> bool {
        pace == if self.at < Shift::PIECE / 2.0 { self.from } else { self.to }
    }
}

/// Setting off from standing (owner 2026-12-22, "the way out smooth too"; `sair_e_guardar.py`, `<prefix>_go`): 32 points
/// of standing, each into walking and into running, the planted foot held, the other one taking the first step. Each
/// piece is followed by the same backwards: the key let go halfway, the foot goes back. Walking's cycle at its first
/// frame, for each gait (running's less `Profile::run_phase`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Go {
    pub walk: f32,
    pub run: f32,
}

/// Setting off as it goes: `at` seconds from its first frame (a little under 0: standing still), `back` once let go.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Going {
    pub piece: usize,
    pub to: Pace,
    pub at: f32,
    pub back: bool,
}

impl Go {
    /// From standing to the gait (seconds, 14 frames); past `TURNS` it goes on to its end though the key's let go.
    pub(super) const PIECE: f32 = 13.0 / 30.0;
    pub(super) const TURNS: f32 = 8.0 / 30.0;
    const POINTS: usize = 32;
    /// Its blocks' frames, and the whole animation's length (seconds), as the game loops it.
    const BLOCK: f32 = 43.0;
    pub(super) const LENGTH: f32 = (64.0 * Self::BLOCK - 1.0) / 30.0;

    /// Setting off `to` a gait, standing's animation at `clock` (of `idle` seconds): from the nearest point of it.
    pub(super) fn begin(clock: f32, idle: f32, to: Pace) -> Going {
        let points = clock.rem_euclid(idle) / idle * Self::POINTS as f32;
        let nearest = points.round();
        let off = (points - nearest) / Self::POINTS as f32 * idle;
        Going { piece: nearest as usize % Self::POINTS, to, at: off.clamp(-4.0 / 30.0, 3.0 / 30.0), back: false }
    }

    /// Where its person waits, standing at `clock`: a frame before the earliest it would begin.
    pub(super) fn waits(clock: f32, idle: f32) -> f32 {
        Going { at: -5.0 / 30.0, ..Self::begin(clock, idle, Pace::Walk) }.clock()
    }
}

impl Going {
    /// Where in the animation it is (seconds).
    pub(super) fn clock(&self) -> f32 {
        let block = (self.piece * 2 + usize::from(self.to == Pace::Run)) as f32 * Go::BLOCK;
        if self.back { (block + 38.0) / 30.0 - self.at } else { (block + 7.0) / 30.0 + self.at }
    }

    /// Let go, or pressed again: the same pose going the other way. Always further on in the animation (they only go
    /// forward): pressed again, at the next point of standing.
    pub(super) fn turn(&mut self) {
        if self.back {
            self.piece = (self.piece + 1) % Go::POINTS;
        }
        self.back = !self.back;
    }

    pub(super) fn go_on(&mut self, seconds: f32) {
        self.at += if self.back { -seconds } else { seconds };
    }

    /// In the gait, its first step taken; or stood again.
    pub(super) fn done(&self) -> bool {
        !self.back && self.at >= Go::PIECE
    }
    pub(super) fn stood(&self) -> bool {
        self.back && self.at <= 0.0
    }

    /// Standing's clock (of `idle` seconds) as it stands again.
    pub(super) fn standing(&self, idle: f32) -> f32 {
        self.piece as f32 / Go::POINTS as f32 * idle
    }

    /// Walking's cycle (a fraction) as it is now, `cycle` that of the gait it goes to: the cadence growing from a part
    /// of the gait's own (`RATE` in the script) as the smootherstep.
    pub(super) fn phase(&self, go: Go, cycle: f32) -> f32 {
        let (start, slow) = if self.to == Pace::Run { (go.run, 0.35) } else { (go.walk, 0.5) };
        let u = (self.at / Go::PIECE).clamp(0.0, 1.0);
        let grown = u.powi(6) - 3.0 * u.powi(5) + 2.5 * u.powi(4);
        start + (Go::PIECE * (slow * u + (1.0 - slow) * grown) + (self.at - Go::PIECE).max(0.0)) / cycle
    }
}

/// Walking again in the middle of a stop: the walk's frame (of 31) nearest to each of the 32 pieces of [`Settle`],
/// every 3 frames of it (measured in Blender, `sair_e_guardar.py`: VOLTA). Later than these it stands: [`Go`].
const WALK_AGAIN: [[u8; 6]; 32] = [
    [0, 1, 2, 2, 2, 1],
    [2, 3, 3, 3, 2, 2],
    [4, 5, 4, 3, 3, 2],
    [6, 6, 5, 3, 3, 3],
    [8, 8, 5, 3, 3, 3],
    [10, 10, 4, 3, 3, 2],
    [12, 13, 15, 2, 2, 2],
    [14, 14, 16, 17, 17, 17],
    [16, 16, 17, 17, 17, 17],
    [17, 18, 18, 18, 18, 17],
    [19, 20, 20, 18, 18, 18],
    [21, 23, 20, 20, 19, 18],
    [23, 24, 20, 20, 19, 18],
    [25, 26, 20, 18, 18, 18],
    [27, 28, 0, 18, 18, 18],
    [29, 30, 1, 1, 17, 17],
    [1, 13, 13, 5, 3, 2],
    [13, 10, 9, 5, 4, 2],
    [11, 10, 9, 4, 3, 2],
    [10, 10, 13, 3, 3, 3],
    [10, 12, 14, 3, 3, 3],
    [12, 12, 16, 16, 2, 2],
    [12, 14, 0, 18, 17, 16],
    [14, 16, 30, 20, 19, 18],
    [16, 29, 26, 24, 19, 0],
    [28, 26, 24, 25, 26, 29],
    [26, 26, 26, 21, 20, 18],
    [26, 26, 27, 19, 19, 19],
    [26, 27, 29, 18, 18, 19],
    [26, 28, 0, 0, 0, 18],
    [27, 30, 1, 2, 1, 0],
    [30, 1, 3, 4, 3, 2],
];

/// Walking's cycle (a fraction) to go on from, `seconds` into `piece` of the stop; none: it's nearly standing.
pub(super) fn walk_again(piece: usize, seconds: f32) -> Option<f32> {
    let at = (seconds.max(0.0) * 10.0).round() as usize;
    WALK_AGAIN.get(piece)?.get(at).map(|&frame| f32::from(frame) / 31.0)
}

/// Putting the phone in the pocket (owner 2026-12-22, "a harsh cut"; `sair_e_guardar.py`): the hand down with the phone
/// (`<prefix>_putin`, the model with it), then out of the pocket without it (`_putout`). 28 points of standing with the
/// phone, 12 of walking with it. `at`: seconds from its first frame (a little under 0: still typing).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Putting {
    pub walking: bool,
    pub piece: usize,
    pub at: f32,
}

impl Putting {
    /// The whole gesture (30 frames), and from when it's the hand without the phone.
    pub(super) const PIECE: f32 = 29.0 / 30.0;
    pub(super) const POCKET: f32 = 16.0 / 30.0;
    /// The two animations' lengths (seconds), as the game loops them.
    pub(super) const IN_LENGTH: f32 = 1119.0 / 30.0;
    pub(super) const OUT_LENGTH: f32 = 999.0 / 30.0;
    const STANDING: usize = 28;
    const STROLLING: usize = 12;
    /// Walking with the phone's cycle (seconds): three of walking's, from the same foot.
    pub(super) const STROLL: f32 = 99.0 / 30.0;

    fn begin(walking: bool, piece: usize, off: f32) -> Self {
        Self { walking, piece, at: off.clamp(-6.0 / 30.0, 2.0 / 30.0) }
    }

    /// Standing with the phone, `at` seconds into its animation.
    pub(super) fn standing(at: f32) -> Self {
        const RAISING: [f32; 4] = [5.0, 12.0, 19.0, 26.0];
        const EVERY: f32 = 493.0 / 24.0;
        let now = at * 30.0 + 1.0;
        if now < 28.5 {
            let near = |i: &usize| (now - RAISING[*i]).abs();
            let piece = (0..4).min_by(|a, b| near(a).total_cmp(&near(b))).unwrap_or(0);
            return Self::begin(false, piece, (now - RAISING[piece]) / 30.0);
        }
        let nearest = ((now - 31.0) / EVERY).round();
        Self::begin(false, 4 + nearest.max(0.0) as usize % 24, (now - 31.0 - nearest * EVERY) / 30.0)
    }

    /// Walking with the phone, its animation at `clock`.
    pub(super) fn strolling(clock: f32) -> Self {
        let points = clock.rem_euclid(Self::STROLL) / Self::STROLL * Self::STROLLING as f32;
        let nearest = points.round();
        let off = (points - nearest) / Self::STROLLING as f32 * Self::STROLL;
        Self::begin(true, nearest as usize % Self::STROLLING, off)
    }

    /// Setting off meanwhile: the same moment of the gesture walking, the feet side by side as standing has them
    /// (walking's cycle at `side_by_side`, of `cycle` seconds).
    pub(super) fn set_off(&mut self, side_by_side: f32, cycle: f32) {
        self.walking = true;
        let far = |piece: &usize| {
            let phase = Self { piece: *piece, ..*self }.phase(cycle);
            ((phase - side_by_side + 0.5).rem_euclid(1.0) - 0.5).abs()
        };
        self.piece = (0..4).min_by(|a, b| far(a).total_cmp(&far(b))).unwrap_or(0);
    }

    fn place(&self) -> f32 {
        (self.piece + if self.walking { Self::STANDING } else { 0 }) as f32
    }

    pub(super) fn pocketed(&self) -> bool {
        self.at >= Self::POCKET
    }

    /// Where it is in each of the two animations (seconds).
    pub(super) fn in_clock(&self) -> f32 {
        (self.place() * 28.0 + 8.0) / 30.0 + self.at
    }
    pub(super) fn out_clock(&self) -> f32 {
        (self.place() * 25.0 + 3.0) / 30.0 + self.at - Self::POCKET
    }

    /// Where their people wait: before the earliest they would begin.
    pub(super) fn waits(&self) -> (f32, f32) {
        (Self { at: -7.0 / 30.0, ..*self }.in_clock(), Self { at: Self::POCKET - 2.0 / 30.0, ..*self }.out_clock())
    }

    /// Walking's cycle (a fraction, of `cycle` seconds) as it is now, on the move.
    pub(super) fn phase(&self, cycle: f32) -> f32 {
        let own = if self.at < 0.0 { 3.0 / Self::STROLL } else { 1.0 / cycle };
        self.piece as f32 / 4.0 + self.at * own
    }

    /// The phone asked for again meanwhile: the hand goes back, from about the same pose.
    pub(super) fn turned(&self, cycle: f32) -> Taking {
        let at = Self::PIECE - self.at.max(0.0);
        let piece = if self.walking { nearest_phase(16, self.phase(cycle) - at / cycle) } else { 0 };
        Taking { walking: self.walking, piece, at }
    }
}

/// Which of `points` round a cycle is nearest to `phase` (a fraction of it).
fn nearest_phase(points: usize, phase: f32) -> usize {
    (phase.rem_euclid(1.0) * points as f32).round() as usize % points
}

/// Taking the phone out of the pocket (owner 2026-12-23, "the same cut taking it"; `pegar_celular.py`): the empty hand
/// down to the pocket (`<prefix>_take`), then up with the phone (`_raise`, the model with it), into typing's loop or
/// walking with it. 32 points of standing, 16 of walking. `at` as in [`Putting`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Taking {
    pub walking: bool,
    pub piece: usize,
    pub at: f32,
}

impl Taking {
    pub(super) const PIECE: f32 = Putting::PIECE;
    pub(super) const TAKE_LENGTH: f32 = 1343.0 / 30.0;
    pub(super) const RAISE_LENGTH: f32 = 1199.0 / 30.0;
    const STANDING: usize = 32;
    const WALKING: usize = 16;

    fn begin(walking: bool, points: usize, fraction: f32, cycle: f32) -> Self {
        let at = fraction.rem_euclid(1.0) * points as f32;
        let off = (at - at.round()) / points as f32 * cycle;
        Self { walking, piece: at.round() as usize % points, at: off.clamp(-6.0 / 30.0, 2.0 / 30.0) }
    }

    /// From standing, its animation (`idle` seconds) at `clock`.
    pub(super) fn standing(clock: f32, idle: f32) -> Self {
        Self::begin(false, Self::STANDING, clock / idle, idle)
    }

    /// From walking, its cycle (`cycle` seconds) at `phase`.
    pub(super) fn walking(phase: f32, cycle: f32) -> Self {
        Self::begin(true, Self::WALKING, phase, cycle)
    }

    /// Setting off, or stopping, meanwhile: the same moment of the gesture; walking, with the feet side by side.
    pub(super) fn change(&mut self, walking: bool, side_by_side: f32, cycle: f32) {
        self.piece = if walking { nearest_phase(Self::WALKING, side_by_side - self.at / cycle) } else { 0 };
        self.walking = walking;
    }

    /// Put away again meanwhile.
    pub(super) fn turned(&self, cycle: f32) -> Putting {
        let at = Self::PIECE - self.at.max(0.0);
        let piece = if self.walking { nearest_phase(4, self.phase(cycle) - at / cycle) } else { 4 };
        Putting { walking: self.walking, piece, at }
    }

    fn place(&self) -> f32 {
        (self.piece + if self.walking { Self::STANDING } else { 0 }) as f32
    }

    /// Whether the phone is in the hand by now.
    pub(super) fn has_it(&self) -> bool {
        self.at >= Putting::POCKET
    }

    pub(super) fn take_clock(&self) -> f32 {
        (self.place() * 28.0 + 8.0) / 30.0 + self.at
    }
    pub(super) fn raise_clock(&self) -> f32 {
        (self.place() * 25.0 + 3.0) / 30.0 + self.at - Putting::POCKET
    }

    pub(super) fn waits(&self) -> (f32, f32) {
        (Self { at: -7.0 / 30.0, ..*self }.take_clock(), Self { at: Putting::POCKET - 2.0 / 30.0, ..*self }.raise_clock())
    }

    /// Walking's cycle (a fraction) as it is now.
    pub(super) fn phase(&self, cycle: f32) -> f32 {
        self.piece as f32 / Self::WALKING as f32 + self.at / cycle
    }

    /// Where walking with the phone goes on from at its end (its animation's seconds: three strides).
    pub(super) fn stroll_clock(&self, cycle: f32) -> f32 {
        Self { at: self.at.max(Self::PIECE), ..*self }.phase(cycle) / 3.0 * Putting::STROLL
    }
}

/// Cranking the trailer's legs (owner 2026-12-24; `girar_manivela.py`): from standing to the crank, turning it (a loop
/// for each way, `<prefix>_crup` and `_crdown`), and back to standing from a sixteenth of the turn (`_crank` holds
/// both). `at`: seconds into the reach, below 0 still standing; `turned`: turns since the crank was taken.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Crank {
    Taking { piece: usize, at: f32 },
    Turning { turned: f32 },
    Letting { piece: usize, at: f32 },
}

impl Crank {
    pub(super) const LENGTH: f32 = 1855.0 / 30.0;
    /// A turn's loop (seconds of it).
    pub(super) const TURN: f32 = 2.0;
    const REACH: f32 = 24.0 / 30.0;
    /// Standing's points it's taken from, their blocks (frames), and how many of standing they begin with.
    const FROM: usize = 32;
    const FROM_BLOCK: usize = 42;
    const STANDS: f32 = 13.0 / 30.0;
    /// The turn's points it's let go at, their blocks, and which the crank is taken at.
    const POINTS: usize = 16;
    const TO_BLOCK: usize = 32;
    const TAKEN_AT: i32 = 12;
    /// The most it turns on by itself to a point it can be let go at (turns a second).
    pub(super) const LEAVES_AT: f32 = 0.4;

    /// From standing, its animation (`idle` seconds) at `clock`: at the next of the points, standing until it.
    pub(super) fn taking(clock: f32, idle: f32) -> Self {
        let at = clock.rem_euclid(idle) / idle * Self::FROM as f32;
        let next = at.ceil();
        let off = (at - next) / Self::FROM as f32 * idle;
        Self::Taking { piece: next as usize % Self::FROM, at: off.max(-Self::STANDS) }
    }

    /// Where the next one would wait, standing at `clock`.
    pub(super) fn waits(clock: f32, idle: f32) -> f32 {
        match Self::taking(clock, idle) {
            Self::Taking { piece, .. } => Self::Taking { piece, at: -Self::STANDS }.clock(),
            _ => 0.0,
        }
    }

    /// Let go after `turned` turns (a whole number of sixteenths), `up` or down.
    pub(super) fn letting(turned: f32, up: bool) -> Self {
        let points = (turned * Self::POINTS as f32).round() as i32;
        let piece = (Self::TAKEN_AT + if up { points } else { -points }).rem_euclid(Self::POINTS as i32);
        Self::Letting { piece: piece as usize, at: 0.0 }
    }

    /// The next place it can be let go at, from `turned`.
    pub(super) fn leaves(turned: f32) -> f32 {
        (turned * Self::POINTS as f32 - 1e-3).ceil() / Self::POINTS as f32
    }

    pub(super) fn done(&self) -> bool {
        match *self {
            Self::Taking { at, .. } | Self::Letting { at, .. } => at >= Self::REACH,
            Self::Turning { .. } => false,
        }
    }

    /// Where it is in its animation (seconds): the reaches' or the turn's.
    pub(super) fn clock(&self) -> f32 {
        match *self {
            Self::Taking { piece, at } => (piece * Self::FROM_BLOCK) as f32 / 30.0 + Self::STANDS + at,
            Self::Turning { turned } => (turned * Self::TURN).rem_euclid(Self::TURN),
            Self::Letting { piece, at } => {
                (Self::FROM * Self::FROM_BLOCK + piece * Self::TO_BLOCK + 2) as f32 / 30.0 + at
            }
        }
    }
}

/// A gesture of the wheel (owner 2026-12-24; `gesture_wheel`, `gestos.py`): from standing to standing's first frame, the
/// gesture itself from there (`<prefix>_gesture2`: raised, then its loop), and back from an eighth of it
/// (`_gesture1` holds both ways). `at`: seconds into each; below 0, still standing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Gesture {
    pub which: usize,
    pub now: Gesturing,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Gesturing {
    Coming { piece: usize, at: f32 },
    Doing { at: f32 },
    Going { eighth: usize, at: f32 },
    /// Sitting on the beach chair with a cigarette, food or a drink (`what`: [`Gesture::SMOKING`] and those after it; owner
    /// 2026-12-31; `sentado/fuma_come_sentado.py`): raised and going on, in the ways' animation.
    With { what: usize, at: f32 },
    /// Lowered again, in the gestures' own; then sitting on, there where it ended.
    Without { what: usize, at: f32 },
}

impl Gesture {
    /// How many there are, and sitting on the beach chair (owner 2026-12-27; `cadeira/senta_todos.py`): the last of both
    /// animations, its one way back alone (one kept is always let go by the first).
    /// After it, peeing and (not in the wheel: begun from the backpack) smoking (owner 2026-12-28; `fumar/fuma_todos.py`).
    /// And eating and drinking, begun the same way and going as smoking does (owner 2026-12-29; `comer/come_bebe.py`).
    pub(super) const ALL: usize = crate::gesture_wheel::GESTURES + 3;
    pub(super) const SITTING: usize = 8;
    pub(super) const PEEING: usize = 9;
    pub(super) const SMOKING: usize = 10;
    pub(super) const EATING: usize = 11;
    pub(super) const DRINKING: usize = 12;
    /// Frames each takes to be raised and to be lowered, and whether it's kept until the player does something else.
    const RAISE: [usize; Self::ALL] = [18, 18, 18, 18, 18, 26, 28, 44, 52, 30, 34, 34, 34];
    const LOWER: [usize; Self::ALL] = [18, 18, 18, 18, 18, 24, 26, 30, 44, 24, 26, 26, 26];
    const KEPT: [bool; Self::ALL] = [false, false, false, false, true, true, true, true, true, true, true, true, true];
    const LOOP: usize = 64;
    /// Going on, those with a time of their own: peeing, and a cigarette's four breaths ([`Self::BREATH`] frames each).
    const LOOPS: [usize; Self::ALL] = [64, 64, 64, 64, 64, 64, 64, 64, 64, 360, 720, 360, 360];
    pub(super) const BREATH: f32 = 180.0;
    /// In a breath the hand is up between these frames of it: it's let go only out of them.
    const HAND_UP: [f32; 2] = [70.0, 152.0];
    const EIGHTH: usize = Self::LOOP / 8;
    /// Those not kept end by themselves here, short of the loop's end (their lowerings follow one another in the file).
    const ENDS: usize = 7 * Self::EIGHTH;
    /// The way from standing: its points, their blocks (frames), of which standing, and to standing's first frame.
    const FROM: usize = 32;
    const FROM_BLOCK: usize = 20;
    const STANDS: f32 = 13.0 / 30.0;
    const EASE: f32 = 6.0 / 30.0;
    /// The two animations' lengths (seconds): the ways from and to standing, and the gestures.
    pub(super) const WAYS_LENGTH: f32 = 4107.0 / 30.0;
    pub(super) const MOVES_LENGTH: f32 = 2869.0 / 30.0;
    /// Where those had sitting begin in each (frames), after all the others.
    const SEATED: [usize; 2] = [2560, 2774];

    /// From standing, its animation (`idle` seconds) at `clock`: at the next of the points, standing until it.
    pub(super) fn coming(which: usize, clock: f32, idle: f32) -> Self {
        let at = clock.rem_euclid(idle) / idle * Self::FROM as f32;
        let next = at.ceil();
        let off = (at - next) / Self::FROM as f32 * idle;
        let piece = next as usize % Self::FROM;
        Self { which, now: Gesturing::Coming { piece, at: off.max(-Self::STANDS) } }
    }

    /// Whether it goes by rounds of [`Self::BREATH`], the hand up in the middle of each: smoking, eating and drinking.
    pub(super) const fn by_breaths(which: usize) -> bool {
        matches!(which, Self::SMOKING | Self::EATING | Self::DRINKING)
    }

    /// Where the ways' animation would wait, standing at `clock`.
    pub(super) fn waits(clock: f32, idle: f32) -> f32 {
        match Self::coming(0, clock, idle).now {
            Gesturing::Coming { piece, .. } => (piece * Self::FROM_BLOCK) as f32 / 30.0,
            _ => 0.0,
        }
    }

    /// Where the gesture itself begins in its animation (seconds).
    pub(super) fn starts(which: usize) -> f32 {
        Self::RAISE[..which].iter().zip(Self::LOOPS).map(|(raise, goes)| raise + goes + 2).sum::<usize>() as f32 / 30.0
    }

    /// Frames `which` takes to be raised, and how long it is with going on to its end (seconds).
    pub(super) fn raise(which: usize) -> usize {
        Self::RAISE[which]
    }

    pub(super) fn lasts(which: usize) -> f32 {
        (Self::RAISE[which] + Self::LOOPS[which]) as f32 / 30.0
    }

    /// Where the way back from an eighth of it begins in the ways' animation (seconds).
    pub(super) fn goes(which: usize, eighth: usize) -> f32 {
        let before: usize = Self::LOWER[..which]
            .iter()
            .enumerate()
            .map(|(i, lower)| if i < Self::SITTING { 8 * (lower + 6) } else { lower + 6 })
            .sum();
        (Self::FROM * Self::FROM_BLOCK + before + eighth * (Self::LOWER[which] + 6) + 1) as f32 / 30.0
    }

    /// Where `what`, had sitting, begins to be raised in the ways' animation (seconds).
    pub(super) fn with_starts(what: usize) -> f32 {
        let before = |which| Self::RAISE[which] + Self::LOOPS[which] + 2;
        (Self::SEATED[0] + (Self::SMOKING..what).map(before).sum::<usize>()) as f32 / 30.0
    }

    /// Where it's lowered in the gestures' animation (seconds).
    pub(super) fn without_starts(what: usize) -> f32 {
        let before = |which| Self::LOWER[which] + 6;
        (Self::SEATED[1] + (Self::SMOKING..what).map(before).sum::<usize>() + 1) as f32 / 30.0
    }

    /// Whether it plays in the ways' animation; else in the gestures'.
    pub(super) fn in_ways(&self) -> bool {
        !matches!(self.now, Gesturing::Doing { .. } | Gesturing::Without { .. })
    }

    /// Sitting still, nothing in the hand: something can be had.
    pub(super) fn rests(&self) -> bool {
        match self.now {
            Gesturing::Doing { at } => self.which == Self::SITTING && at * 30.0 >= Self::RAISE[Self::SITTING] as f32 - 0.01,
            Gesturing::Without { what, at } => at * 30.0 >= Self::LOWER[what] as f32 - 0.01,
            _ => false,
        }
    }

    /// What's had sitting; none once it's being lowered.
    pub(super) fn with(&self) -> Option<usize> {
        if let Gesturing::With { what, .. } = self.now { Some(what) } else { None }
    }

    /// The gesture as what's in the hand goes by it: had sitting, it's had as standing.
    pub(super) fn in_hand(self) -> Self {
        match self.now {
            Gesturing::With { what, at } => Self { which: what, now: Gesturing::Doing { at } },
            Gesturing::Without { what, at } if !self.rests() => Self { which: what, now: Gesturing::Going { eighth: 0, at } },
            _ => self,
        }
    }

    /// Where it is in its animation (seconds).
    pub(super) fn clock(&self) -> f32 {
        match self.now {
            Gesturing::With { what, at } => Self::with_starts(what) + at,
            Gesturing::Without { what, at } => Self::without_starts(what) + at,
            Gesturing::Coming { piece, at } => (piece * Self::FROM_BLOCK) as f32 / 30.0 + Self::STANDS + at,
            Gesturing::Doing { at } => Self::starts(self.which) + at,
            Gesturing::Going { eighth, at } => Self::goes(self.which, eighth) + at,
        }
    }

    /// Sitting: how far down they are on the chair (0 to 1); none at another gesture.
    pub(super) fn sat(&self) -> Option<f32> {
        let part = |at: f32, frames: usize| ((at * 30.0 / frames as f32).clamp(0.0, 1.0) / 0.78).min(1.0);
        let down = match self.now {
            Gesturing::Coming { .. } => 0.0,
            Gesturing::Doing { at } => part(at, Self::RAISE[Self::SITTING]),
            Gesturing::With { .. } | Gesturing::Without { .. } => 1.0,
            Gesturing::Going { at, .. } => {
                part(Self::LOWER[Self::SITTING] as f32 / 30.0 - at, Self::LOWER[Self::SITTING])
            }
        };
        (self.which == Self::SITTING).then_some(down * down * (3.0 - 2.0 * down))
    }

    /// The eighth it can be let go at next, `at` seconds into it, and when that is. One kept is as good as still.
    pub(super) fn leaves(&self, at: f32) -> (usize, f32) {
        let raised = Self::RAISE[self.which] as f32 / 30.0;
        if Self::KEPT[self.which] {
            let up = (at.max(raised) - raised) * 30.0;
            let of_breath = up.rem_euclid(Self::BREATH);
            if Self::by_breaths(self.which) && of_breath > Self::HAND_UP[0] && of_breath < Self::HAND_UP[1] {
                return (0, raised + (up - of_breath + Self::HAND_UP[1]) / 30.0);
            }
            return (0, at.max(raised));
        }
        let eighth = ((at - raised) * 30.0 / Self::EIGHTH as f32 - 1e-3).ceil().clamp(0.0, 7.0) as usize;
        (eighth, raised + (eighth * Self::EIGHTH) as f32 / 30.0)
    }

    /// Where it stops going on: the loop's end for one kept (held there), its own end for the others.
    fn last(&self) -> f32 {
        let of_loop = if Self::KEPT[self.which] { Self::LOOPS[self.which] } else { Self::ENDS };
        (Self::RAISE[self.which] + of_loop) as f32 / 30.0
    }

    /// `seconds` later; `stop`: to be let go; `ready`: its way back (from `leaves`) is in its place. None: standing again.
    pub(super) fn after(self, seconds: f32, stop: bool, ready: bool) -> Option<Self> {
        let now = match self.now {
            Gesturing::Coming { at, .. } if at + seconds >= Self::EASE => Gesturing::Doing { at: 0.0 },
            Gesturing::Coming { piece, at } => Gesturing::Coming { piece, at: at + seconds },
            Gesturing::Doing { at } => {
                let by_itself = !Self::KEPT[self.which] || Self::by_breaths(self.which);
                let ends = stop || by_itself && at >= self.last() - 1e-3;
                let (eighth, when) = self.leaves(at);
                if ends && at >= when - 1e-3 && ready {
                    Gesturing::Going { eighth, at: 0.0 }
                } else {
                    let most = if stop { when } else { self.last() };
                    Gesturing::Doing { at: (at + seconds).min(most.max(at)) }
                }
            }
            // Let go as standing: out of the mouth, and down.
            Gesturing::With { what, at } => {
                match (Self { which: what, now: Gesturing::Doing { at } }).after(seconds, stop, ready)?.now {
                    Gesturing::Doing { at } => Gesturing::With { what, at },
                    _ => Gesturing::Without { what, at: 0.0 },
                }
            }
            Gesturing::Without { .. } if self.rests() && stop && ready => Gesturing::Going { eighth: 0, at: 0.0 },
            Gesturing::Without { what, at } => {
                Gesturing::Without { what, at: (at + seconds).min(Self::LOWER[what] as f32 / 30.0) }
            }
            Gesturing::Going { at, .. } if at + seconds >= Self::LOWER[self.which] as f32 / 30.0 => return None,
            Gesturing::Going { eighth, at } => Gesturing::Going { eighth, at: at + seconds },
        };
        Some(Self { which: self.which, now })
    }
}

/// A gesture of the wheel walked with (owner 2026-12-24: "hands on the head walking, the thumbs up walking";
/// `gestos_andando.py`): the legs are walking's, the arms the gesture's, tied to walking's cycle, so its phase says the
/// whole pose. `with`: seconds it's been walked with (one not kept ends by itself); `cycle`: the person's walking's
/// (seconds).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Strolled {
    pub which: usize,
    pub now: Strolling,
    pub with: f32,
    pub cycle: f32,
    /// Smoking, stopping: frames into the breath as it began to.
    pub breath: f32,
}

/// A cigarette in the hand, walked with: which row of its places (`stroll_smoke`), how far into a breath of it (frames;
/// none while it's raised), and how much is burnt (0 to 1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Smoked {
    pub which: usize,
    pub row: f32,
    pub breath: Option<f32>,
    pub burnt: f32,
}

/// `at`: seconds into the piece; a little under 0, still as it was before it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Strolling {
    /// Raised and lowered walking, from an eighth of the cycle (`<prefix>_gwalk1`).
    Raising { eighth: usize, at: f32 },
    Lowering { eighth: usize, at: f32 },
    /// Walked with, walking's cycle at `phase` (two cycles in the file, `_gwalk2`).
    With { phase: f32 },
    /// Set off from the gesture stood still, and stopped with it from a sixteenth of the cycle (`_gwalk3`).
    Setting { point: usize, at: f32 },
    Stopping { piece: usize, at: f32 },
}

/// What a gesture walked with goes on as.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Strolls {
    On(Strolled),
    /// Lowered: walking, its cycle here.
    Walking(f32),
    /// Stopped: standing from its first frame, or the gesture kept, stood still.
    Standing,
    Held,
}

impl Strolled {
    /// The wheel's it's for: all but leaning on the wall and sitting; and smoking (owner 2026-12-29: "to smoke and be able
    /// to walk"; `fumar/fuma_andando.py`), last in each file.
    const WHICH: usize = 7;
    /// Frames each takes to be raised and lowered walking, and those before and after each piece.
    const RAISE: [usize; 10] = [18, 18, 18, 18, 18, 24, 24, 24, 24, 24];
    const LOWER: [usize; 10] = [18, 18, 18, 18, 18, 22, 22, 22, 22, 22];
    const BEFORE: usize = 4;
    const AFTER: usize = 6;
    const EIGHTHS: usize = 8;
    const WITH_BLOCK: usize = 64;
    /// One not kept is walked with for two cycles.
    const FOR: f32 = 2.0;
    /// Setting off: from every `EVERY` frames of its raising, then its loop (any point of one kept, else each eighth).
    const EVERY: usize = 6;
    const SET_BLOCK: usize = 22;
    const SET: f32 = 13.0 / 30.0;
    const PIECES: usize = 16;
    const STOP_BLOCK: usize = 36;
    const STOP: f32 = 25.0 / 30.0;
    /// One not kept can be walked with again only this soon into stopping: its arms go down.
    const AGAIN: f32 = 0.2;
    /// Smoking: a breath of it over this many of walking's cycles (a cycle's 30 frames of it); set off with from its
    /// raising, from the arm at rest, and with the hand up every `EVERY` frames from here; stopped with from any
    /// sixteenth at rest, and from each of these of the six cycles with the hand up. Lowered only between these frames.
    const BREATH_CYCLES: f32 = 6.0;
    const OF_BREATH: f32 = Gesture::BREATH / Self::BREATH_CYCLES;
    const UP_FROM: f32 = 72.0;
    const UPS: usize = 14;
    const STOPS_UP: std::ops::RangeInclusive<i32> = 24..=81;
    const AT_REST: [f32; 2] = [64.0, 152.0];
    /// The three animations' lengths (seconds).
    pub(super) const TIES_LENGTH: f32 = 4879.0 / 30.0;
    pub(super) const WITH_LENGTH: f32 = 1023.0 / 30.0;
    pub(super) const ENDS_LENGTH: f32 = 14_509.0 / 30.0;

    /// Whether a gesture can be walked with.
    pub(super) const fn can(which: usize) -> bool {
        which < Self::WHICH || Gesture::by_breaths(which)
    }

    /// Its place among them in the files.
    const fn slot(which: usize) -> usize {
        if Gesture::by_breaths(which) { which - Gesture::SMOKING + Self::WHICH } else { which }
    }

    /// The one in that place.
    const fn in_slot(slot: usize) -> usize {
        if slot < Self::WHICH { slot } else { slot - Self::WHICH + Gesture::SMOKING }
    }

    fn smokes(&self) -> bool {
        Gesture::by_breaths(self.which)
    }

    /// Walking's cycles its pose comes round in.
    fn round(&self) -> f32 {
        if self.smokes() { Self::BREATH_CYCLES } else { 2.0 }
    }

    fn rests(breath: f32) -> bool {
        let breath = breath.rem_euclid(Gesture::BREATH);
        breath <= Self::AT_REST[0] || breath >= Self::AT_REST[1]
    }

    /// Smoking, the frame of a breath it's set off at from `point`; none at rest or still raised.
    fn breath_at(point: usize) -> Option<f32> {
        let up = point.checked_sub(Self::raised_points(Gesture::SMOKING) + 1)?;
        Some(Self::UP_FROM + (up * Self::EVERY) as f32)
    }

    /// Raised walking, its cycle at `phase` (a fraction): from the next eighth, walking until it.
    pub(super) fn raising(which: usize, phase: f32, cycle: f32) -> Self {
        let (eighth, at) = Self::next_eighth(phase, cycle);
        Self { which, now: Strolling::Raising { eighth, at }, with: 0.0, cycle, breath: 0.0 }
    }

    fn next_eighth(phase: f32, cycle: f32) -> (usize, f32) {
        let eighths = phase.rem_euclid(1.0) * Self::EIGHTHS as f32;
        let next = (eighths - 1e-3).ceil();
        (next as usize % Self::EIGHTHS, (eighths - next) / Self::EIGHTHS as f32 * cycle)
    }

    fn raised_points(which: usize) -> usize {
        (Gesture::RAISE[which] - 1) / Self::EVERY
    }

    fn points(which: usize) -> usize {
        if Gesture::by_breaths(which) {
            return Self::raised_points(which) + 1 + Self::UPS;
        }
        Self::raised_points(which) + if Gesture::KEPT[which] { 1 } else { Self::EIGHTHS }
    }

    /// Where the gesture stood still, `at` seconds into it, can be set off with next: the point, and when that is.
    pub(super) fn sets_off(which: usize, at: f32) -> (usize, f32) {
        let raised = Gesture::RAISE[which] as f32 / 30.0;
        let next = ((at * 30.0 / Self::EVERY as f32 - 1e-3).ceil() as usize).max(1);
        if at < raised && next <= Self::raised_points(which) {
            return (next - 1, (next * Self::EVERY) as f32 / 30.0);
        }
        if Gesture::by_breaths(which) {
            let up = (at - raised) * 30.0;
            let breath = up.rem_euclid(Gesture::BREATH);
            let rest = Self::raised_points(which);
            let last = Self::UP_FROM + ((Self::UPS - 1) * Self::EVERY) as f32;
            return if breath <= Self::AT_REST[0] + 3.0 || breath >= Self::AT_REST[1] - 0.05 {
                (rest, at)
            } else if breath > last {
                (rest, raised + (up - breath + Self::AT_REST[1]) / 30.0)
            } else {
                let next = ((breath - Self::UP_FROM) / Self::EVERY as f32 - 1e-2).ceil().max(0.0);
                (rest + 1 + next as usize, raised + (up - breath + Self::UP_FROM + next * Self::EVERY as f32) / 30.0)
            };
        }
        let (eighth, when) = Gesture { which, now: Gesturing::Doing { at } }.leaves(at);
        (Self::raised_points(which) + eighth, when)
    }

    /// Set off with it, from one of those points, `at` seconds into the gesture stood still.
    pub(super) fn setting(which: usize, point: usize, at: f32, cycle: f32) -> Self {
        let with = (at - Gesture::RAISE[which] as f32 / 30.0).max(0.0);
        Self { which, now: Strolling::Setting { point, at: 0.0 }, with, cycle, breath: 0.0 }
    }

    /// Where the third animation waits to be set off with `gesture`, stood still.
    pub(super) fn off_waits(gesture: Gesture) -> f32 {
        match gesture.now {
            Gesturing::Doing { at } if Gesture::by_breaths(gesture.which) => {
                let (point, _) = Self::sets_off(gesture.which, at);
                Self::ends(gesture.which, false) + (point * Self::SET_BLOCK) as f32 / 30.0
            }
            _ => Self::ends(gesture.which, false),
        }
    }

    /// And where it waits to be stopped with this.
    pub(super) fn stop_waits(&self) -> f32 {
        let piece = match self.now {
            Strolling::With { phase } if self.smokes() => {
                let (from, to) = (*Self::STOPS_UP.start(), *Self::STOPS_UP.end());
                let now = (phase * Self::PIECES as f32) as i32;
                if now >= from - 3 && now <= to { Self::PIECES + (now - from).max(0) as usize } else { 0 }
            }
            _ => 0,
        };
        Self::ends(self.which, true) + (piece * Self::STOP_BLOCK) as f32 / 30.0
    }

    /// Smoking stood still (`gesture`), as a friend's is, walking's cycle at `phase`: gone on with walking.
    pub(super) fn onto(gesture: Gesture, phase: f32, cycle: f32) -> Self {
        let raised = Gesture::RAISE[gesture.which] as f32 / 30.0;
        let mut on = Self { which: gesture.which, now: Strolling::With { phase }, with: 0.0, cycle, breath: 0.0 };
        if let Gesturing::Doing { at } = gesture.now
            && on.smokes()
        {
            on.with = (at - raised).max(0.0);
            let whole = (on.with * 30.0).rem_euclid(Gesture::BREATH) / Self::OF_BREATH - phase.fract();
            on.now = Strolling::With { phase: (phase.fract() + whole.round().max(0.0)).rem_euclid(Self::BREATH_CYCLES) };
        }
        on
    }

    /// Where each gesture's part begins (seconds): raising, or lowering, in the first animation; and in the third
    /// setting off, or stopping.
    pub(super) fn ties(which: usize, lowering: bool) -> f32 {
        let blocks = |frames: &[usize]| frames.iter().map(|n| Self::EIGHTHS * (Self::BEFORE + n + Self::AFTER)).sum::<usize>();
        let n = Self::slot(which);
        // (Smoking came after all of the others' both ways, then each of the rest with both of its own.)
        let others = blocks(&Self::RAISE[..Self::WHICH]) + blocks(&Self::LOWER[..Self::WHICH]);
        let before = match (n < Self::WHICH, lowering) {
            (true, false) => blocks(&Self::RAISE[..n]),
            (true, true) => blocks(&Self::RAISE[..Self::WHICH]) + blocks(&Self::LOWER[..n]),
            (false, _) => {
                let own = if lowering { n + 1 } else { n };
                others + blocks(&Self::RAISE[Self::WHICH..own]) + blocks(&Self::LOWER[Self::WHICH..n])
            }
        };
        before as f32 / 30.0
    }
    pub(super) fn ends(which: usize, stopping: bool) -> f32 {
        let sets = |which: usize| Self::points(which) * Self::SET_BLOCK;
        let stops = |which: usize| Self::PIECES + if Gesture::by_breaths(which) { Self::STOPS_UP.count() } else { 0 };
        let before: usize = (0..Self::slot(which)).map(Self::in_slot).map(|which| sets(which) + stops(which) * Self::STOP_BLOCK).sum();
        (before + if stopping { sets(which) } else { 0 }) as f32 / 30.0
    }
    /// Where it's walked with begins in the second (seconds).
    pub(super) fn starts(which: usize) -> f32 {
        // (Those by breaths have three blocks each.)
        let n = Self::slot(which);
        ((n + 2 * n.saturating_sub(Self::WHICH)) * Self::WITH_BLOCK) as f32 / 30.0
    }

    /// Where it is in its animation (seconds).
    pub(super) fn clock(&self) -> f32 {
        let lead = Self::BEFORE as f32 / 30.0;
        let tie = |eighth: usize, frames: usize| (eighth * (Self::BEFORE + frames + Self::AFTER)) as f32 / 30.0 + lead;
        match self.now {
            Strolling::Raising { eighth, at } => Self::ties(self.which, false) + tie(eighth, Self::RAISE[Self::slot(self.which)]) + at,
            Strolling::Lowering { eighth, at } => Self::ties(self.which, true) + tie(eighth, Self::LOWER[Self::slot(self.which)]) + at,
            Strolling::With { phase } => Self::starts(self.which) + phase * self.cycle,
            Strolling::Setting { point, at } => {
                Self::ends(self.which, false) + (point * Self::SET_BLOCK) as f32 / 30.0 + lead + at
            }
            Strolling::Stopping { piece, at } => {
                Self::ends(self.which, true) + (piece * Self::STOP_BLOCK) as f32 / 30.0 + lead + at
            }
        }
    }

    /// Walking's cycle (a fraction) as it is now, `go` its setting off's; none stopping.
    pub(super) fn phase(&self, go: Go) -> Option<f32> {
        match self.now {
            Strolling::Raising { eighth, at } | Strolling::Lowering { eighth, at } => {
                Some(eighth as f32 / Self::EIGHTHS as f32 + at / self.cycle)
            }
            Strolling::With { phase } => Some(phase),
            Strolling::Setting { at, .. } => {
                Some(Going { piece: 0, to: Pace::Walk, at, back: false }.phase(go, self.cycle))
            }
            Strolling::Stopping { .. } => None,
        }
    }

    /// On its way to be walked with, or down from it: the step goes on to its end though the key's let go.
    pub(super) fn carries(&self) -> bool {
        matches!(self.now, Strolling::Raising { .. } | Strolling::Lowering { .. } | Strolling::Setting { .. })
    }

    /// Smoking: the cigarette's place in the hand, and what's seen of it; none before the arm's raised or as it's lowered.
    /// Eating and drinking, what's held is in the hand as it's lowered too.
    pub(super) fn smoked(&self) -> Option<Smoked> {
        if !self.smokes() {
            return None;
        }
        let raised = (Self::EIGHTHS * (Self::BEFORE + Self::RAISE[Self::WHICH] + Self::AFTER)) as f32;
        let ends = raised + (3 * Self::WITH_BLOCK) as f32;
        let from = |base: f32| base + 1.0;
        let which = self.which;
        let burnt = |with: f32| (with * 30.0 / Gesture::LOOPS[which] as f32).clamp(0.0, 1.0);
        let row = |start: f32| (self.clock() - start) * 30.0;
        Some(match self.now {
            Strolling::Raising { at, .. } if at < 0.0 => return None,
            Strolling::Lowering { .. } if which == Gesture::SMOKING => return None,
            Strolling::Lowering { .. } => Smoked {
                which,
                row: from(ends + (Self::points(which) * Self::SET_BLOCK + (Self::PIECES + Self::STOPS_UP.count()) * Self::STOP_BLOCK) as f32 + row(Self::ties(which, true))),
                breath: None,
                burnt: burnt(self.with),
            },
            Strolling::Raising { .. } => Smoked { which, row: from(row(Self::ties(self.which, false))), breath: None, burnt: 0.0 },
            Strolling::With { phase } => Smoked {
                which,
                row: from(raised + row(Self::starts(self.which))),
                breath: Some((phase * Self::OF_BREATH).rem_euclid(Gesture::BREATH)),
                burnt: burnt(self.with),
            },
            Strolling::Setting { point, at } => Smoked {
                which,
                row: from(ends + row(Self::ends(self.which, false))),
                breath: Self::breath_at(point).map(|breath| breath + at * 30.0),
                burnt: burnt(self.with + at),
            },
            Strolling::Stopping { at, .. } => Smoked {
                which,
                row: from(ends + row(Self::ends(self.which, false))),
                breath: Some((self.breath + at * 30.0).rem_euclid(Gesture::BREATH)),
                burnt: burnt(self.with + at),
            },
        })
    }

    /// Stopping, whether it can still be walked with again: walking's cycle to go on from.
    pub(super) fn again(&self) -> Option<f32> {
        match self.now {
            Strolling::Stopping { piece, .. } if self.smokes() && piece >= Self::PIECES => None,
            Strolling::Stopping { piece, at } if Gesture::KEPT[self.which] || at < Self::AGAIN => walk_again(piece, at),
            _ => None,
        }
    }

    /// `seconds` later; `moving`: walking still, or (stopping) asked to again; `stop`: to be lowered.
    pub(super) fn after(self, seconds: f32, moving: bool, stop: bool, go: Go) -> Strolls {
        let kept = Gesture::KEPT[self.which];
        let with = |phase: f32, with: f32| {
            Strolls::On(Self { now: Strolling::With { phase: phase.rem_euclid(self.round()) }, with, ..self })
        };
        let on = |now| Strolls::On(Self { now, ..self });
        match self.now {
            Strolling::Raising { eighth, at } => {
                let next = Self { now: Strolling::Raising { eighth, at: at + seconds }, ..self };
                let ended = at + seconds >= Self::RAISE[Self::slot(self.which)] as f32 / 30.0;
                if ended { with(next.phase(go).unwrap_or(0.0), 0.0) } else { Strolls::On(next) }
            }
            Strolling::Setting { point, at } => {
                let next = Self { now: Strolling::Setting { point, at: at + seconds }, ..self };
                if at + seconds < Self::SET {
                    return Strolls::On(next);
                }
                let phase = next.phase(go).unwrap_or(0.0);
                if !self.smokes() {
                    return with(phase, self.with);
                }
                // (As the tool worked it out: the whole cycles after which the breath is the same.)
                let whole = |breath: f32| ((breath + 13.0) / Self::OF_BREATH - phase + at + seconds - Self::SET).round().max(0.0);
                with(phase + Self::breath_at(point).map_or(0.0, whole), self.with + at + seconds)
            }
            Strolling::Lowering { eighth, at } => {
                let next = Self { now: Strolling::Lowering { eighth, at: at + seconds }, ..self };
                let ended = at + seconds >= Self::LOWER[Self::slot(self.which)] as f32 / 30.0;
                if ended { Strolls::Walking(next.phase(go).unwrap_or(0.0).rem_euclid(1.0)) } else { Strolls::On(next) }
            }
            Strolling::With { phase } if !moving => {
                let sixteenths = phase.rem_euclid(self.round()) * Self::PIECES as f32;
                let nearest = sixteenths.round();
                let at = (sixteenths - nearest) / Self::PIECES as f32 * self.cycle;
                let up = Some(nearest as i32).filter(|n| self.smokes() && Self::STOPS_UP.contains(n));
                let piece = match up {
                    Some(n) => Self::PIECES + (n - Self::STOPS_UP.start()) as usize,
                    None => nearest as usize % Self::PIECES,
                };
                let breath = nearest / Self::PIECES as f32 * Self::OF_BREATH;
                Strolls::On(Self { now: Strolling::Stopping { piece, at }, breath, ..self })
            }
            Strolling::With { phase } => {
                let phase = phase + seconds / self.cycle;
                let ends = match self.smokes() {
                    true => (stop || self.with * 30.0 >= Gesture::LOOPS[self.which] as f32) && Self::rests(phase * Self::OF_BREATH),
                    false => stop || !kept && self.with + seconds >= Self::FOR * self.cycle,
                };
                if ends {
                    let (eighth, at) = Self::next_eighth(phase, self.cycle);
                    return on(Strolling::Lowering { eighth, at });
                }
                with(phase, self.with + seconds)
            }
            Strolling::Stopping { piece, at } => match self.again().filter(|_| moving) {
                Some(phase) => with(phase, self.with),
                None if at + seconds < Self::STOP => on(Strolling::Stopping { piece, at: at + seconds }),
                None if kept => Strolls::Held,
                None => Strolls::Standing,
            },
        }
    }

    /// The gesture stood still, once this is stopped with: smoking goes on from where it was.
    pub(super) fn stood(&self) -> Gesture {
        let (breath, with) = match self.now {
            _ if !self.smokes() => return Self::held(self.which),
            Strolling::Stopping { .. } => (self.breath + Self::STOP * 30.0, self.with + Self::STOP),
            Strolling::With { phase } => (phase * Self::OF_BREATH, self.with),
            _ => (0.0, self.with),
        };
        let breath = breath.rem_euclid(Gesture::BREATH);
        let most = Gesture::LOOPS[self.which] as f32 / Gesture::BREATH - 1.0;
        let breaths = ((with * 30.0 - breath) / Gesture::BREATH).round().max(0.0);
        // Smoked to its end, the hand down: over.
        let (breaths, breath) = match breaths > most && breath <= Self::AT_REST[0] {
            true => (most + 1.0, 0.0),
            false => (breaths.min(most), breath),
        };
        let at = (Gesture::RAISE[self.which] as f32 + breaths * Gesture::BREATH + breath) / 30.0;
        Gesture { which: self.which, now: Gesturing::Doing { at } }
    }

    /// The gesture stood still, as one kept is once it's stopped with: at its loop's start.
    pub(super) fn held(which: usize) -> Gesture {
        Gesture { which, now: Gesturing::Doing { at: Gesture::RAISE[which] as f32 / 30.0 } }
    }
}

/// Where the eyes go crouching (parts of their height): how far down and ahead of the feet on the knee, and walking
/// crouched, with how far to the right there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct CrouchedEyes {
    pub knee_drop: f32,
    pub knee_ahead: f32,
    pub walk_drop: f32,
    pub walk_ahead: f32,
    pub walk_right: f32,
}

/// Mixamo's crouch and "Crouched Walking" (measured in Blender 2026-11-06): on the knee the woman's head 0.71 m down of
/// 1.42, 0.31 m ahead of her 1.56 (the man's 0.39 of 1.64); walking crouched ahead 0.30 / 0.34, to the right 0.21 / 0.23.
const MIXAMO_CROUCHED: CrouchedEyes =
    CrouchedEyes { knee_drop: 0.5, knee_ahead: 0.22, walk_drop: 0.22, walk_ahead: 0.2, walk_right: 0.14 };
/// The tattooed man's own (`agachar_v3.py`, measured by `medir_agachar.py` 2026-12-22): upright on one knee, and
/// walking crouched straight ahead.
const WT_CROUCHED: CrouchedEyes =
    CrouchedEyes { knee_drop: 0.28, knee_ahead: -0.03, walk_drop: 0.14, walk_ahead: 0.07, walk_right: 0.0 };

/// The eyes crouching of the person walking as `walking`; the game's people as Mixamo's.
pub(super) fn crouched_eyes(walking: &str) -> CrouchedEyes {
    profile(walking).map_or(MIXAMO_CROUCHED, |person| person.crouched)
}

/// The beach chair of the person walking as `walking`, as they sit on it (measured by `senta_todos.py`, metres):
/// where it stands from their feet (right, back), and how far their head goes down and back.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Chair {
    pub stands: [f32; 2],
    pub drop: f32,
    pub back: f32,
}

pub(super) fn chair(walking: &str) -> Chair {
    let (stands, drop, back) = match walking.split('_').next().unwrap_or_default() {
        "wh" => ([-0.0018, 0.0391], 0.526, 0.472),
        "wc" => ([-0.0021, -0.0164], 0.367, 0.407),
        "wg" => ([-0.0024, 0.0129], 0.365, 0.451),
        "wo" => ([0.0063, 0.1004], 0.403, 0.567),
        "wt" => ([-0.0019, 0.0416], 0.336, 0.519),
        "wm" => ([0.0062, 0.0666], 0.396, 0.508),
        // The one with pieces to dress, and the one in the MaxDevMod shirt: the same skeleton.
        _ => ([-0.0016, 0.0287], 0.485, 0.494),
    };
    Chair { stands, drop, back }
}

/// One of WestPlay's own people, all the plugin knows of them (`docs/personagem/INCLUIR_PERSONAGEM.md`, step 8):
/// the first part of their movers' names (`mover.<prefix>_walk`, `_idle`, `_run`, `_jump`, `_jumprun`, `_crouch`,
/// `_stop`, `_text`, `_txwalk`: `westplay_setup::own_character`), how high their eyes are (metres: the Head bone's
/// height plus 45% of the way to its top, in Blender), their steps walking and running (each foot down where its
/// heel meets the ground: the toes' height over the frames), and the timings of the animations they have (none,
/// the person does without: standing still for a stop, walking on for the phone). Each must have walking; a mover
/// that isn't in the mod (its file not there) is done without too.
pub(super) struct Profile {
    pub prefix: &'static str,
    pub eyes: f64,
    pub walk: Gait,
    pub run: Option<Gait>,
    pub jump: Option<Once>,
    pub jumprun: Option<Once>,
    pub crouch: Option<Crouch>,
    pub stop: Option<Stop>,
    pub phone: Option<Phone>,
    pub settle: Option<Settle>,
    pub crouch_walk: Option<CrouchWalk>,
    /// Where running's cycle is when walking's is at the same foot (a fraction of a cycle: running's = walking's +
    /// this), so a switch between them lands on the same foot (owner 2026-12-06, "more natural"; measured in
    /// Blender, each heel's most forward point: `docs/personagem/TRANSICOES.md` §8).
    pub run_phase: f32,
    /// The capsule's walking limit (m/s) for this person, if not the usual (`WALK_SPEED`): the body then goes at
    /// its feet's pace (padrão v1.1, owner 2026-12-11; the game adds ~0.55 m/s to the limit: `TRANSICOES.md` §7.8).
    pub walk_speed: Option<f32>,
    /// From one gait to another on the move ([`Shift`]).
    pub shift: Option<Shift>,
    /// Setting off from standing ([`Go`]), and putting the phone in the pocket ([`Putting`]).
    pub go: Option<Go>,
    pub puts_away: bool,
    /// Turning the crank of the trailer's legs ([`Crank`]).
    pub cranks: bool,
    /// The wheel's gestures ([`Gesture`]).
    pub gestures: bool,
    /// Where the eyes go crouching.
    pub crouched: CrouchedEyes,
}

/// Running's cycle after walking's, the same foot ([`Profile::run_phase`]): the man's walking (left heel down at
/// 0.226 of it, right 0.710) and running (0.238, 0.762); the woman's (0.241, 0.690) and (0.286, 0.762).
const MAN_RUN_PHASE: f32 = 0.03;
const WOMAN_RUN_PHASE: f32 = 0.06;

/// The tattooed man's walking limit: his walk's feet go 1.45-1.52 m/s (measured 2026-12-11 in Blender), the body
/// ~0.55 m/s over the limit set: 0.95 for ~1.5 m/s. To confirm in the log (`measure:`).
const WT_WALK_SPEED: f32 = 0.95;
/// The women's, the same way (measured 2026-12-22: the woman's feet go 1.29 m/s, the one in the vest's 1.46).
const WM_WALK_SPEED: f32 = 0.8;
const WO_WALK_SPEED: f32 = 0.9;

/// The capsule's walking limit for the person walking as `walking`, if its own ([`Profile::walk_speed`]).
pub(super) fn walk_speed(walking: &str) -> Option<f32> {
    profile(walking).and_then(|person| person.walk_speed)
}

/// Running's phase after walking's ([`Profile::run_phase`]) for the person walking as `walking`; 0 for the game's.
pub(super) fn run_phase(walking: &str) -> f32 {
    profile(walking).map_or(0.0, |person| person.run_phase)
}

/// Seconds to send an animation at `clock` (seconds, on a cycle of `cycle`) on so it's at `fraction` of its cycle:
/// none if it's there or just past (a whole cycle sent for a hair would be a cycle's steps' sounds for nothing).
pub(super) fn to_phase(clock: f32, cycle: f32, fraction: f32) -> f32 {
    let by = (fraction.rem_euclid(1.0) * cycle - clock).rem_euclid(cycle);
    if by > cycle - 0.01 { 0.0 } else { by }
}

/// Walking crouched (`<prefix>_cwalk`, looping), the way into it from the knee (`_cstart`) and out of it into the
/// knee (`_csettle`, in pieces as [`Settle`]): its cycle, the way in's last frame (seconds: the walk goes on from the
/// frame after), and the way out's pieces.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct CrouchWalk {
    pub cycle: f32,
    pub start: f32,
    pub settle: Settle,
}

/// Walking crouched as it goes: into it from the knee (`at` seconds into the way in), walking, or out of it into the
/// knee (the piece nearest to where the walk was, `at` seconds into the whole of the way out).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum CrouchMove {
    Starting { at: f32, started: bool },
    Walking,
    Settling { piece: usize, at: f32, started: bool },
}

// The animations WestPlay's people have (Mixamo's, 30 frames a second), their timings: one person's may be
// another's (`tools/personagem/reaproveitar_animacoes.py`), the same frames on another skeleton.

/// The first man's walking ("Walking", 32 frames) and running ("Running", 22), each foot down where its heel meets
/// the ground (measured in Blender: the toes' height over the frames).
const MAN_WALK: Gait = Gait { cycle: 31.0 / 30.0, steps: [0.31, 0.84] };
const MAN_RUN: Gait = Gait { cycle: 21.0 / 30.0, steps: [0.25, 0.59] };
/// The woman's ("Walking", 30 frames; "Running", 22).
const WOMAN_WALK: Gait = Gait { cycle: 29.0 / 30.0, steps: [0.29, 0.77] };
const WOMAN_RUN: Gait = Gait { cycle: 21.0 / 30.0, steps: [0.22, 0.57] };
// No jump standing still (owner 2026-11-06, the standard: "no standing jump, it's not coming out right"): after
// Mixamo's "Jump" and "Jumping", cut and turned many ways (`docs/personagem/TRANSICOES.md` 7.10–7.14), none looked as
// the owner wanted. WestPlay's people jump only on the move (`LEAPING`); standing, Space does nothing.
/// On the move, walking or running (owner 2026-11-05: "on the move it doesn't need the push … land and go on
/// walking"): "Jump" running (31 frames, no push: off the ground from frame 1, the feet down at 21), cut as one
/// lands still moving, else played to its end.
const LEAPING: Once = Once { length: frame(31.0), from: 0.0, takeoff: 0.0, land: frame(21.0), cut_after: frame(21.0) };
/// Crouching (owner 2026-11-06, "smooth, nothing strange"; `tools/personagem/agachar_completo.py`): Mixamo's
/// "Standing To Crouched", down to one knee by frame 20 and held there while Ctrl is, then the same backwards, up by
/// 40, both ends standing's first frame (the "Air Squat Bent Arms" before it had the arms out in front, "open").
const SQUATTING: Crouch = Crouch { length: frame(40.0), bottom: frame(20.0), up: frame(40.0) };
/// Walking crouched: Mixamo's "Crouched Walking" (32 frames, its feet at 1.24 m/s), from the knee into it in 10
/// frames (`cstart`, the legs already stepping, the walk going on from its 11th), into the knee from the nearest
/// eighth of its cycle in 10 (`csettle`, as walking into standing: `Settle`).
const CROUCH_WALKING: CrouchWalk = CrouchWalk {
    cycle: 31.0 / 30.0,
    start: frame(10.0),
    settle: Settle { piece: frame(10.0), idle: 0.0, pieces: PIECES, per_gait: PIECES, lead: 0.0, tail: 0.0 },
};
/// The tattooed man's (owner 2026-12-22, of the one before: "very odd, not natural at all"; `agachar_v3.py`): down on
/// one knee, upright; walking crouched is his own walk, lower, in step with it; into it in 12 frames, out of it in
/// pieces of 22 (0.7 s: one foot to its place, then the other).
const WT_CROUCH_WALKING: CrouchWalk = CrouchWalk {
    cycle: 31.0 / 30.0,
    start: frame(12.0),
    settle: Settle {
        piece: frame(22.0),
        idle: 0.0,
        pieces: PIECES,
        per_gait: PIECES,
        lead: MARGIN_BEFORE,
        tail: MARGIN_AFTER,
    },
};
/// "Female Stop Walking" (47 frames, held in place in Blender): only its end, from frame 31, the last foot just
/// down (its three steps before, 1.1 s, would walk on the spot: "slides on the spot", 2026-11-05).
const STOPPING: Stop = Stop { from: frame(31.0), length: frame(47.0) };
/// "Texting" (557 frames: the phone up to the chest by frame 31, then typing) and "Texting And Walking", the
/// phone in the right hand (the person's phone models).
const TEXTING: Phone = Phone { back: frame(31.0), end: frame(524.0), length: frame(557.0) };
/// Working with the hands at something low in front (`tools/personagem/engatar.py`, made in Blender from each
/// person's own crouch: no Mixamo animation): down on the knee by frame 20, the hands at work to 80, up again by
/// 100, standing's first frame. Played once, start to end, never sent back nor on (owner 2026-11-11: looped in its
/// middle, "it crouches three times"); `character::freight` couples as it starts getting up (`WORK_UP`).
pub(super) const WORK_UP: f32 = frame(80.0);
pub(super) const WORK_LENGTH: f32 = frame(100.0);
/// What the work person is sent of each second: the game played it twice as fast as it was sent (owner 2026-11-11,
/// filmed twice, 10 pictures a second: down, the hands, up by 1.5 s, down again, the hands, cut at 3.3 s; its file
/// is 100 frames of 1/30 s, as the crouch's 40). Its person is new each time (from its first frame: nothing sent).
pub(super) const WORK_RATE: f32 = 0.5;

/// Walking and running into standing, padrão de animação v1.1 (owner 2026-12-11: stopping "I can see the switch … no natural
/// braking", walking and running): `transicao_parar_v2.py`, 26 frames a piece (0.83 s), the body carrying on and
/// braking, the planted foot held on the ground, the other one stepping to its place in standing; 16 pieces walking,
/// then 16 running. The tattooed man's first; everyone's since 2026-12-22 (owner: "excellent, wonderful; apply it to the
/// others"), into the men's standing ("Standing W_Briefcase Idle", 419 frames) or the women's ("Idle", 500).
/// Each piece held 6 frames before and 12 after ([`Settle::lead`], `tail`): the game may draw it up to 0.4 s ahead and
/// still show standing (`MARGEM_ANTES`, `MARGEM_DEPOIS` in the Blender scripts).
const MAN_SETTLE: Settle = Settle {
    piece: frame(26.0),
    idle: frame(419.0),
    pieces: 32,
    per_gait: 16,
    lead: MARGIN_BEFORE,
    tail: MARGIN_AFTER,
};
const WOMAN_SETTLE: Settle = Settle { idle: frame(500.0), ..MAN_SETTLE };
/// The margins of the ways into standing and into the crouch (seconds: 6 and 12 frames).
const MARGIN_BEFORE: f32 = 6.0 / 30.0;
const MARGIN_AFTER: f32 = 12.0 / 30.0;

/// WestPlay's own people, in the order the player chooses among them (`westplay_shared::CHARACTER_PEOPLE`).
pub(super) const PEOPLE: [Profile; 8] = [
    // The tattooed man (`wt_`, owner 2026-11-06, in place of the first man, `wp_`): the first man's walking,
    // running and standing (a man's), the woman's other animations (`reaproveitar_animacoes.py`).
    Profile {
        prefix: "wt",
        eyes: 1.64,
        walk: MAN_WALK,
        run: Some(MAN_RUN),
        jump: None,
        jumprun: Some(LEAPING),
        crouch: Some(SQUATTING),
        stop: Some(STOPPING),
        phone: Some(TEXTING),
        settle: Some(MAN_SETTLE),
        crouch_walk: Some(WT_CROUCH_WALKING),
        run_phase: MAN_RUN_PHASE,
        walk_speed: Some(WT_WALK_SPEED),
        shift: Some(Shift { ways: 4 }),
        go: Some(Go { walk: 0.4950, run: 0.4125 }),
        puts_away: true,
        cranks: true,
        gestures: true,
        crouched: WT_CROUCHED,
    },
    // The woman (`wm_`, owner 2026-11-05).
    Profile {
        prefix: "wm",
        eyes: 1.56,
        walk: WOMAN_WALK,
        run: Some(WOMAN_RUN),
        jump: None,
        jumprun: Some(LEAPING),
        crouch: Some(SQUATTING),
        stop: Some(STOPPING),
        phone: Some(TEXTING),
        settle: Some(WOMAN_SETTLE),
        crouch_walk: Some(CROUCH_WALKING),
        run_phase: WOMAN_RUN_PHASE,
        walk_speed: Some(WM_WALK_SPEED),
        shift: Some(Shift { ways: 2 }),
        go: Some(Go { walk: 0.5275, run: 0.3975 }),
        puts_away: true,
        cranks: true,
        gestures: true,
        crouched: MIXAMO_CROUCHED,
    },
    // The cowboy (`wc_`, owner 2026-11-06): his own Mixamo rig ("3 Chain Fingers": the ring fingers turn as the
    // index, `anelar_como_indicador.py`), at the man's height, with all the tattooed man's animations
    // (`reaproveitar_animacoes.py`): his timings.
    Profile {
        prefix: "wc",
        eyes: 1.64,
        walk: MAN_WALK,
        run: Some(MAN_RUN),
        jump: None,
        jumprun: Some(LEAPING),
        crouch: Some(SQUATTING),
        stop: Some(STOPPING),
        phone: Some(TEXTING),
        settle: Some(MAN_SETTLE),
        crouch_walk: Some(CROUCH_WALKING),
        run_phase: MAN_RUN_PHASE,
        walk_speed: Some(WT_WALK_SPEED),
        shift: Some(Shift { ways: 2 }),
        go: Some(Go { walk: 0.4950, run: 0.4150 }),
        puts_away: true,
        cranks: true,
        gestures: true,
        crouched: MIXAMO_CROUCHED,
    },
    // The man in black with the wide hat (`wh_`, owner 2026-11-14): made as the cowboy (his own "3 Chain Fingers"
    // rig, the tattooed man's animations): his timings.
    Profile {
        prefix: "wh",
        eyes: 1.64,
        walk: MAN_WALK,
        run: Some(MAN_RUN),
        jump: None,
        jumprun: Some(LEAPING),
        crouch: Some(SQUATTING),
        stop: Some(STOPPING),
        phone: Some(TEXTING),
        settle: Some(MAN_SETTLE),
        crouch_walk: Some(CROUCH_WALKING),
        run_phase: MAN_RUN_PHASE,
        walk_speed: Some(WT_WALK_SPEED),
        shift: Some(Shift { ways: 2 }),
        go: Some(Go { walk: 0.4950, run: 0.4125 }),
        puts_away: true,
        cranks: true,
        gestures: true,
        crouched: MIXAMO_CROUCHED,
    },
    // The stout man (`wg_`, owner 2026-11-14): made as the man in black (his own "3 Chain Fingers" rig, the
    // tattooed man's animations): his timings.
    Profile {
        prefix: "wg",
        eyes: 1.64,
        walk: MAN_WALK,
        run: Some(MAN_RUN),
        jump: None,
        jumprun: Some(LEAPING),
        crouch: Some(SQUATTING),
        stop: Some(STOPPING),
        phone: Some(TEXTING),
        settle: Some(MAN_SETTLE),
        crouch_walk: Some(CROUCH_WALKING),
        run_phase: MAN_RUN_PHASE,
        walk_speed: Some(WT_WALK_SPEED),
        shift: Some(Shift { ways: 2 }),
        go: Some(Go { walk: 0.4975, run: 0.4175 }),
        puts_away: true,
        cranks: true,
        gestures: true,
        crouched: MIXAMO_CROUCHED,
    },
    // The woman in the hard hat and safety vest (`wo_`, owner 2026-11-20): her own "2 Chain Fingers" rig at the
    // woman's height, with the woman's animations (`reaproveitar_animacoes.py`): the woman's timings.
    Profile {
        prefix: "wo",
        eyes: 1.56,
        walk: WOMAN_WALK,
        run: Some(WOMAN_RUN),
        jump: None,
        jumprun: Some(LEAPING),
        crouch: Some(SQUATTING),
        stop: Some(STOPPING),
        phone: Some(TEXTING),
        settle: Some(WOMAN_SETTLE),
        crouch_walk: Some(CROUCH_WALKING),
        run_phase: WOMAN_RUN_PHASE,
        walk_speed: Some(WO_WALK_SPEED),
        shift: Some(Shift { ways: 2 }),
        go: Some(Go { walk: 0.5250, run: 0.3925 }),
        puts_away: true,
        cranks: true,
        gestures: true,
        crouched: MIXAMO_CROUCHED,
    },
    // The MaxDevMod branded man (`wx_`, owner 2026-11-29): his own "3 Chain Fingers" rig at the man's height,
    // with the tattooed man's animations (`reaproveitar_animacoes.py`): his timings.
    Profile {
        prefix: "wx",
        eyes: 1.64,
        walk: MAN_WALK,
        run: Some(MAN_RUN),
        jump: None,
        jumprun: Some(LEAPING),
        crouch: Some(SQUATTING),
        stop: Some(STOPPING),
        phone: Some(TEXTING),
        settle: Some(MAN_SETTLE),
        crouch_walk: Some(CROUCH_WALKING),
        run_phase: MAN_RUN_PHASE,
        walk_speed: Some(WT_WALK_SPEED),
        shift: Some(Shift { ways: 2 }),
        go: Some(Go { walk: 0.4950, run: 0.4125 }),
        puts_away: true,
        cranks: true,
        gestures: true,
        crouched: MIXAMO_CROUCHED,
    },
    // The base man (`wb_`, owner 2026-12-25): the MaxDevMod man's skeleton and animations, so his timings.
    Profile {
        prefix: "wb",
        eyes: 1.64,
        walk: MAN_WALK,
        run: Some(MAN_RUN),
        jump: None,
        jumprun: Some(LEAPING),
        crouch: Some(SQUATTING),
        stop: Some(STOPPING),
        phone: Some(TEXTING),
        settle: Some(MAN_SETTLE),
        crouch_walk: Some(CROUCH_WALKING),
        run_phase: MAN_RUN_PHASE,
        walk_speed: Some(WT_WALK_SPEED),
        shift: Some(Shift { ways: 2 }),
        go: Some(Go { walk: 0.4950, run: 0.4125 }),
        puts_away: true,
        cranks: true,
        gestures: true,
        crouched: MIXAMO_CROUCHED,
    },
];

/// The profile of the person walking as `walking` (`<prefix>_walk`), if they're one of WestPlay's own.
pub(super) fn profile(walking: &str) -> Option<&'static Profile> {
    PEOPLE.iter().find(|person| walking.strip_suffix("_walk") == Some(person.prefix))
}

#[cfg(test)]
mod taking_tests {
    use super::*;

    #[test]
    fn the_phone_comes_out_from_where_the_person_is() {
        let (idle, cycle) = (418.0 / 30.0, 31.0 / 30.0);
        for k in 0..200 {
            let clock = k as f32 / 200.0 * idle;
            let taking = Taking::standing(clock, idle);
            assert!(taking.piece < 32 && taking.at.abs() <= 6.6 / 30.0, "{clock}: {taking:?}");
            let walking = Taking::walking(k as f32 / 50.0, cycle);
            let far = (walking.phase(cycle) - k as f32 / 50.0 + 0.5).rem_euclid(1.0) - 0.5;
            assert!(walking.piece < 16 && far.abs() < 1e-3, "{walking:?}");
        }
        let last = Taking { walking: true, piece: 15, at: Taking::PIECE };
        assert!(last.take_clock() < Taking::TAKE_LENGTH + 1.0 && last.raise_clock() < Taking::RAISE_LENGTH);
        let pocket = Taking { at: Putting::POCKET, ..last };
        assert!(pocket.has_it() && (pocket.raise_clock() * 30.0 - (47.0 * 25.0 + 3.0)).abs() < 1e-2);
        assert!((pocket.take_clock() * 30.0 - (47.0 * 28.0 + 24.0)).abs() < 1e-2);
    }

    #[test]
    fn turned_halfway_it_goes_back_from_the_same_moment() {
        let cycle = 31.0 / 30.0;
        for at in [0.1, 0.4, 0.6, 0.9] {
            for (walking, piece) in [(false, 9), (true, 5)] {
                let taking = Taking { walking, piece, at };
                let back = taking.turned(cycle);
                assert!((back.at - (Putting::PIECE - at)).abs() < 1e-5 && back.walking == walking);
                assert_eq!(back.turned(cycle).walking, walking);
                if walking {
                    let far = (back.phase(cycle) - taking.phase(cycle) + 0.5).rem_euclid(1.0) - 0.5;
                    assert!(far.abs() <= 0.126, "the feet about where they were: {far}");
                }
            }
        }
        let mut taking = Taking { walking: false, piece: 20, at: 0.5 };
        taking.change(true, 0.495, cycle);
        assert!(((taking.phase(cycle) - 0.495 + 0.5).rem_euclid(1.0) - 0.5).abs() < 0.04);
    }
}

#[cfg(test)]
mod crank_tests {
    use super::*;

    #[test]
    fn the_crank_is_taken_from_where_the_person_stands() {
        let idle = 419.0 / 30.0;
        for k in 0..500 {
            let clock = k as f32 / 100.0 * idle;
            let taking = Crank::taking(clock, idle);
            let Crank::Taking { piece, at } = taking else { panic!() };
            assert!(piece < 32 && at <= 0.0 && at >= -13.1 / 30.0, "{taking:?}");
            // Standing's own moment, kept: the point less what's left to it.
            let there = (piece as f32 / 32.0 * idle + at - clock + idle / 2.0).rem_euclid(idle) - idle / 2.0;
            assert!(there.abs() < 0.01, "{clock}: {there}");
            // It waits before it, a few frames.
            let ahead = taking.clock() - Crank::waits(clock, idle);
            assert!((0.0..=13.1 / 30.0).contains(&ahead), "{ahead}");
        }
    }

    #[test]
    fn it_is_let_go_where_the_turn_is() {
        assert_eq!(Crank::letting(3.0, true), Crank::Letting { piece: 12, at: 0.0 });
        assert_eq!(Crank::letting(3.0, false), Crank::Letting { piece: 12, at: 0.0 });
        assert_eq!(Crank::letting(0.25, true), Crank::Letting { piece: 0, at: 0.0 });
        assert_eq!(Crank::letting(0.25, false), Crank::Letting { piece: 8, at: 0.0 });
        assert!((Crank::leaves(0.26) - 0.3125).abs() < 1e-6 && (Crank::leaves(0.25) - 0.25).abs() < 1e-6);
        let last = Crank::Letting { piece: 15, at: Crank::REACH };
        assert!(last.done() && last.clock() < Crank::LENGTH);
        assert!((Crank::Turning { turned: 2.5 }.clock() - 1.0).abs() < 1e-6);
    }
}

#[cfg(test)]
mod gesture_tests {
    use super::*;

    #[test]
    fn the_files_are_as_long_as_the_gestures() {
        // Sitting and those after it have one way back, not eight.
        let end = Gesture::ALL - 1;
        let last = Gesture::goes(end, 0) + (Gesture::LOWER[end] + 4) as f32 / 30.0;
        let seated = |which: usize| (Gesture::SEATED[which] - 1) as f32 / 30.0;
        assert!((last - seated(0)).abs() < 1e-3, "{last}");
        let last = Gesture::starts(end) + (Gesture::RAISE[end] + Gesture::LOOPS[end] + 1) as f32 / 30.0;
        assert!((last - seated(1)).abs() < 1e-3, "{last}");
        // Then those had sitting: raised and going on in the ways', lowered in the gestures'.
        let last = Gesture::with_starts(end) + (Gesture::RAISE[end] + Gesture::LOOPS[end] + 1) as f32 / 30.0;
        assert!((last - Gesture::WAYS_LENGTH).abs() < 1e-3, "{last}");
        let last = Gesture::without_starts(end) + (Gesture::LOWER[end] + 4) as f32 / 30.0;
        assert!((last - Gesture::MOVES_LENGTH).abs() < 1e-3, "{last}");
    }

    #[test]
    fn a_cigarette_is_let_go_with_the_hand_down_and_ends_by_itself() {
        let at = |frames: f32| Gesture { which: Gesture::SMOKING, now: Gesturing::Doing { at: (34.0 + frames) / 30.0 } };
        let leaves = |frames: f32| (at(frames).leaves((34.0 + frames) / 30.0).1 * 30.0 - 34.0).round();
        assert_eq!([leaves(20.0), leaves(100.0), leaves(160.0), leaves(290.0)], [20.0, 152.0, 160.0, 332.0]);
        let mut now = Some(at(0.0));
        let mut frames = 0;
        while now.is_some() {
            now = now.and_then(|g| g.after(1.0 / 30.0, false, true));
            frames += 1;
            assert!(frames < 800);
        }
        assert!(frames > 720);
    }

    #[test]
    fn a_gesture_comes_from_standing_and_goes_back_to_it() {
        let idle = 419.0 / 30.0;
        for which in 0..Gesture::ALL {
            for k in 0..60 {
                let clock = k as f32 * 0.231;
                let mut now = Gesture::coming(which, clock, idle);
                let (Gesturing::Coming { at, .. }, waits) = (now.now, Gesture::waits(clock, idle)) else { panic!() };
                assert!(at <= 0.0 && (0.0..0.44).contains(&(now.clock() - waits)));
                let (mut time, mut done, mut left) = (0.0, false, None);
                loop {
                    // One kept is let go when asked (here after 5 s); the others end by themselves.
                    let stop = Gesture::KEPT[which] && time > 5.0;
                    let was = now;
                    match now.after(1.0 / 60.0, stop, true) {
                        Some(next) => now = next,
                        None => break,
                    }
                    if let (Gesturing::Doing { at }, Gesturing::Going { eighth, .. }) = (was.now, now.now) {
                        assert_eq!(eighth, if Gesture::KEPT[which] { 0 } else { 7 });
                        left = Some(at);
                    }
                    done |= matches!(now.now, Gesturing::Doing { .. });
                    time += 1.0 / 60.0;
                    assert!(time < 9.0, "{which}: it ends");
                }
                assert!(done && left.is_some(), "{which}");
            }
        }
    }

    #[test]
    fn sitting_goes_down_stays_and_comes_up() {
        let at = |now| Gesture { which: Gesture::SITTING, now }.sat().unwrap();
        assert_eq!(at(Gesturing::Coming { piece: 0, at: 0.1 }), 0.0);
        assert_eq!((at(Gesturing::Doing { at: 0.0 }), at(Gesturing::Doing { at: 1.5 }), at(Gesturing::Doing { at: 3.0 })), (0.0, 1.0, 1.0));
        assert_eq!((at(Gesturing::Going { eighth: 0, at: 0.0 }), at(Gesturing::Going { eighth: 0, at: 44.0 / 30.0 })), (1.0, 0.0));
        assert_eq!(Gesture { which: 7, now: Gesturing::Doing { at: 1.0 } }.sat(), None);
    }

    /// Had sitting: raised, over by itself, sitting on; let go in the middle, lowered first and then up.
    #[test]
    fn something_is_had_sitting() {
        const DT: f32 = 1.0 / 60.0;
        let sat = Gesture { which: Gesture::SITTING, now: Gesturing::Doing { at: 3.0 } };
        assert!(sat.rests() && !Gesture { which: Gesture::SITTING, now: Gesturing::Doing { at: 1.0 } }.rests());
        for what in [Gesture::SMOKING, Gesture::EATING, Gesture::DRINKING] {
            let begun = Gesture { now: Gesturing::With { what, at: 0.0 }, ..sat };
            assert_eq!((begun.with(), begun.in_hand().which, begun.sat()), (Some(what), what, Some(1.0)));
            let (mut now, mut seconds) = (begun, 0.0);
            while !now.rests() {
                now = now.after(DT, false, true).unwrap();
                seconds += DT;
                assert!(seconds < 40.0 && now.sat() == Some(1.0));
            }
            assert!(seconds > Gesture::lasts(what), "{what}: {seconds}");
            assert_eq!((now.with(), now.in_hand().which), (None, Gesture::SITTING));
            now = now.after(5.0, false, true).unwrap();
            assert!(now.rests(), "sitting on");
            // Got up in the middle of it, the hand at the mouth.
            let mut now = Some(Gesture { now: Gesturing::With { what, at: (34.0 + 100.0) / 30.0 }, ..sat });
            let (mut lowered, mut seconds) = (false, 0.0);
            while let Some(at) = now {
                lowered |= matches!(at.now, Gesturing::Without { .. });
                now = at.after(DT, true, true);
                seconds += DT;
                assert!(seconds < 8.0);
            }
            assert!(lowered);
        }
    }

    #[test]
    fn let_go_early_it_goes_from_the_next_eighth_once_the_way_is_ready() {
        let mut now = Gesture { which: 0, now: Gesturing::Doing { at: (18.0 + 10.0) / 30.0 } };
        for _ in 0..30 {
            now = now.after(1.0 / 60.0, true, false).unwrap();
        }
        let Gesturing::Doing { at } = now.now else { panic!("{now:?}") };
        assert!((at - (18.0 + 16.0) / 30.0).abs() < 1e-3, "it waits at the second eighth: {at}");
        assert_eq!(now.after(1.0 / 60.0, true, true).unwrap().now, Gesturing::Going { eighth: 2, at: 0.0 });
        // Not raised yet: raised first.
        let early = Gesture { which: 5, now: Gesturing::Doing { at: 0.2 } };
        assert!(matches!(early.after(0.1, true, true).unwrap().now, Gesturing::Doing { .. }));
    }

    /// The pieces are where `gestos_andando.py` writes them, and each way through them goes on frame after frame.
    #[test]
    fn a_gesture_is_walked_with_piece_by_piece() {
        let go = Go { walk: 0.4950, run: 0.4125 };
        let frames = |seconds: f32| (seconds * 30.0).round() as usize;
        assert_eq!(frames(Strolled::ties(6, true)) + 8 * 32, 3296);
        assert_eq!(frames(Strolled::ends(6, true)) + 16 * 36, 5198);
        assert_eq!(frames(Strolled::starts(6)) + 64, 448);
        // And smoking after them all.
        let smoking = Gesture::SMOKING;
        assert_eq!((frames(Strolled::ties(smoking, false)), frames(Strolled::ties(smoking, true)) + 8 * 32), (3296, 3824));
        assert_eq!((frames(Strolled::starts(smoking)), frames(Strolled::starts(smoking)) + 192), (448, 640));
        assert_eq!((frames(Strolled::ends(smoking, false)), Strolled::points(smoking)), (5198, 20));
        assert_eq!(frames(Strolled::ends(smoking, true)) + (16 + Strolled::STOPS_UP.count()) * 36, 8302);
        // Then eating and drinking (`come_bebe.py`), to the files' ends.
        for (n, which) in [(0, Gesture::EATING), (1, Gesture::DRINKING)] {
            assert_eq!((frames(Strolled::ties(which, false)), frames(Strolled::ties(which, true))), (3824 + n * 528, 4096 + n * 528));
            assert_eq!((frames(Strolled::starts(which)), frames(Strolled::ends(which, false))), (640 + n * 192, 8302 + n * 3104));
            assert_eq!((frames(Gesture::starts(which)), frames(Gesture::goes(which, 0))), (1982 + n * 396, 2496 + n * 32 + 1));
        }
        assert_eq!((frames(Strolled::TIES_LENGTH), frames(Strolled::WITH_LENGTH), frames(Strolled::ENDS_LENGTH)), (4879, 1023, 14_509));
        // And had sitting, after them all.
        assert_eq!([10, 11, 12].map(|what| frames(Gesture::with_starts(what))), [2560, 3316, 3712]);
        assert_eq!([10, 11, 12].map(|what| frames(Gesture::without_starts(what))), [2775, 2807, 2839]);
        assert_eq!((frames(Gesture::WAYS_LENGTH), frames(Gesture::MOVES_LENGTH)), (4107, 2869));
        // The men's walk and the women's.
        for (which, cycle) in (0..Strolled::WHICH).flat_map(|which| [(which, MAN_WALK.cycle), (which, WOMAN_WALK.cycle)]) {
            for fps in [30.0, 60.0, 144.0] {
                let dt = 1.0 / fps;
                for start in 0..13 {
                    // Raised from any point of the walk, walked with, lowered: the same step all along.
                    let mut phase = start as f32 / 13.0;
                    let mut now = Strolled::raising(which, phase, cycle);
                    let mut lowered = false;
                    for frame in 0..(6.0 * fps) as usize {
                        let at = now.phase(go).unwrap();
                        let off = (at - phase + 0.5).rem_euclid(1.0) - 0.5;
                        assert!(off.abs() < 0.01, "{which} at {fps}, frame {frame}: {off} of a step");
                        phase += dt / cycle;
                        match now.after(dt, true, frame as f32 > 3.0 * fps, go) {
                            Strolls::On(next) => now = next,
                            Strolls::Walking(at) => {
                                let off = (at - phase + 0.5).rem_euclid(1.0) - 0.5;
                                assert!(off.abs() < 0.01, "{which}: {off} of a step as it ends");
                                lowered = true;
                                break;
                            }
                            other => panic!("{which}: {other:?}"),
                        }
                    }
                    assert!(lowered, "{which}");
                }
                // Stopped with, and set off with again from wherever the gesture stood still is.
                let mut now = Strolled { which, now: Strolling::With { phase: 0.3 }, with: 0.0, cycle, breath: 0.0 };
                let end = loop {
                    match now.after(dt, false, false, go) {
                        Strolls::On(next) => now = next,
                        end => break end,
                    }
                };
                assert_eq!(end, if Gesture::KEPT[which] { Strolls::Held } else { Strolls::Standing });
                for tenth in 0..25 {
                    let at = tenth as f32 / 10.0;
                    let (point, when) = Strolled::sets_off(which, at);
                    assert!(point < Strolled::points(which) && when >= at - 1e-3 || at > 2.4, "{which} {at}: {point} {when}");
                    assert!(when - at < 0.28, "{which} {at}: waits {}", when - at);
                }
            }
        }
    }

    /// What the file's poses are compared by (`conferir_gestos_andando.py`): each frame's animation and place in it.
    #[test]
    #[ignore = "writes a list for the Blender check"]
    fn the_walked_gestures_frames() {
        use std::fmt::Write;
        // The person the list is for (`GESTOS_QUEM`, their prefix; the tattooed man if none).
        let who = std::env::var("GESTOS_QUEM").unwrap_or("wt".into());
        let person = PEOPLE.iter().find(|person| person.prefix == who).unwrap();
        let (go, cycle) = (person.go.unwrap(), person.walk.cycle);
        let steps = (cycle * 30.0).round();
        let mut text = String::new();
        for which in 0..Strolled::WHICH {
            for case in 0..6 {
                writeln!(text, "# {which} {case}").unwrap();
                let (mut held, mut now, mut phase) = (None, None, case as f32 / 6.0 + 0.03);
                if case < 3 {
                    for _ in 0..6 {
                        writeln!(text, "andar {}", 1.0 + phase.rem_euclid(1.0) * steps).unwrap();
                        phase += 1.0 / steps;
                    }
                    now = Some(Strolled::raising(which, phase, cycle));
                } else {
                    held = Some([0.13, 0.41, 1.7][case - 3]);
                }
                for frame in 0..170 {
                    if let Some(at) = held {
                        writeln!(text, "gesto_2 {}", 1.0 + (Gesture::starts(which) + at) * 30.0).unwrap();
                        let (point, when) = Strolled::sets_off(which, at);
                        if at >= when - 1e-3 && frame < 60 {
                            (held, now) = (None, Some(Strolled::setting(which, point, at, cycle)));
                        } else {
                            held = Some(if frame < 60 { (at + 1.0 / 30.0).min(when) } else { at });
                        }
                    } else if let Some(stroll) = now {
                        let action = match stroll.now {
                            Strolling::Raising { .. } | Strolling::Lowering { .. } => "gandar_1",
                            Strolling::With { .. } => "gandar_2",
                            _ => "gandar_3",
                        };
                        writeln!(text, "{action} {}", 1.0 + stroll.clock() * 30.0).unwrap();
                        let moving = case % 3 != 1 || frame < 45;
                        match stroll.after(1.0 / 30.0, moving, case % 3 == 2 && frame > 50, go) {
                            Strolls::On(next) => now = Some(next),
                            Strolls::Held => (held, now) = (Some(Gesture::RAISE[which] as f32 / 30.0), None),
                            Strolls::Standing => {
                                writeln!(text, "parado 1").unwrap();
                                break;
                            }
                            Strolls::Walking(at) => {
                                for i in 0..5 {
                                    writeln!(text, "andar {}", 1.0 + (at * steps + i as f32).rem_euclid(steps)).unwrap();
                                }
                                break;
                            }
                        }
                    }
                }
            }
        }
        std::fs::write(std::env::var("GESTOS_LISTA").unwrap(), text).unwrap();
    }
}
