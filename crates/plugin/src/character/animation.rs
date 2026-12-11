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
}

/// Running's cycle after walking's, the same foot ([`Profile::run_phase`]): the man's walking (left heel down at
/// 0.226 of it, right 0.710) and running (0.238, 0.762); the woman's (0.241, 0.690) and (0.286, 0.762).
const MAN_RUN_PHASE: f32 = 0.03;
const WOMAN_RUN_PHASE: f32 = 0.06;

/// The tattooed man's walking limit: his walk's feet go 1.45-1.52 m/s (measured 2026-12-11 in Blender), the body
/// ~0.55 m/s over the limit set: 0.95 for ~1.5 m/s. To confirm in the log (`measure:`).
const WT_WALK_SPEED: f32 = 0.95;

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
/// The tattooed man's, padrão v1.1 (owner 2026-12-11, the crouch "horrible, all buggy";
/// `tools/personagem/agachar_v2.py`): the same walk lower and in the crouch's posture, its way into the crouch in
/// pieces of 16 frames (0.5 s: the planted foot held, the other stepping), the crouch itself with the feet where
/// standing has them.
const WT_CROUCH_WALKING: CrouchWalk = CrouchWalk {
    cycle: 31.0 / 30.0,
    start: frame(10.0),
    settle: Settle {
        piece: frame(16.0),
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
const TEXTING: Phone = Phone { back: frame(31.0), length: frame(557.0) };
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

/// Walking into standing: pieces of 10 frames (from the first to the last: 0.3 s), into the first man's standing
/// ("Standing W_Briefcase Idle", 419 frames) or the woman's ("Idle", 500).
const MAN_SETTLE: Settle =
    Settle { piece: frame(10.0), idle: frame(419.0), pieces: PIECES, per_gait: PIECES, lead: 0.0, tail: 0.0 };
const WOMAN_SETTLE: Settle =
    Settle { piece: frame(10.0), idle: frame(500.0), pieces: PIECES, per_gait: PIECES, lead: 0.0, tail: 0.0 };
/// The tattooed man's, padrão de animação v1.1 (owner 2026-12-11: stopping "I can see the switch … no natural
/// braking", walking and running): `transicao_parar_v2.py`, 26 frames a piece (0.83 s), the body carrying on and
/// braking, the planted foot held on the ground, the other one stepping to its place in standing; 16 pieces walking,
/// then 16 running.
/// Each piece held 6 frames before and 12 after ([`Settle::lead`], `tail`): the game may draw it up to 0.4 s ahead and
/// still show standing (`MARGEM_ANTES`, `MARGEM_DEPOIS` in the Blender scripts).
const WT_SETTLE: Settle = Settle {
    piece: frame(26.0),
    idle: frame(419.0),
    pieces: 32,
    per_gait: 16,
    lead: MARGIN_BEFORE,
    tail: MARGIN_AFTER,
};
/// The margins of the tattooed man's ways into standing and into the crouch (seconds: 6 and 12 frames).
const MARGIN_BEFORE: f32 = 6.0 / 30.0;
const MARGIN_AFTER: f32 = 12.0 / 30.0;

/// WestPlay's own people, in the order the player chooses among them (`westplay_shared::CHARACTER_PEOPLE`).
pub(super) const PEOPLE: [Profile; 7] = [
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
        settle: Some(WT_SETTLE),
        crouch_walk: Some(WT_CROUCH_WALKING),
        run_phase: MAN_RUN_PHASE,
        walk_speed: Some(WT_WALK_SPEED),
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
        walk_speed: None,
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
        walk_speed: None,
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
        walk_speed: None,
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
        walk_speed: None,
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
        walk_speed: None,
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
        walk_speed: None,
    },
];

/// The profile of the person walking as `walking` (`<prefix>_walk`), if they're one of WestPlay's own.
pub(super) fn profile(walking: &str) -> Option<&'static Profile> {
    PEOPLE.iter().find(|person| walking.strip_suffix("_walk") == Some(person.prefix))
}
