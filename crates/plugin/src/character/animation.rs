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
    /// Where in the animation `piece`'s way starts (seconds: each piece has its frames, and a frame more between).
    pub(super) fn start(&self, piece: usize) -> f32 {
        piece as f32 * (self.piece + 1.0 / 30.0)
    }

    /// The whole animation's length (seconds), as the game loops it.
    pub(super) fn length(&self) -> f32 {
        self.start(PIECES) - 1.0 / 30.0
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
    pub strides: Strides,
    pub phases: Phases,
}

/// Where in its cycle a moving animation starts as another one hands over to it (parts of the cycle, 0..1), so the
/// pose goes on instead of jumping (owner 2026-12-03, "smooth, without a single jerk"): measured over the animations'
/// own files (`docs/personagem/TRANSICOES.md` 9), the point of each where the pose is nearest to the one before.
/// Before, the animation handed to was wherever its clock was: a jump of 15 cm (standing into walking) to 39 cm
/// (a running jump into walking), on average over the joints.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Phases {
    /// Walking from standing (standing's first frame, where walking into standing ends).
    pub walk_from_idle: f32,
    /// Running from walking, and walking from running: this much of a cycle on from where the other was.
    pub run_after_walk: f32,
    pub walk_after_run: f32,
    /// Walking or running on from a running jump, cut as it lands moving ([`LEAPING`]'s `cut_after`).
    pub walk_after_leap: f32,
    pub run_after_leap: f32,
}

/// The woman's animations' (the woman, the engineer).
const WOMAN_PHASES: Phases = Phases {
    walk_from_idle: 0.047,
    run_after_walk: 0.969,
    walk_after_run: 0.031,
    walk_after_leap: 0.328,
    run_after_leap: 0.422,
};
/// The tattooed man's (all the men: the same animations on each one's rig, measured on the tattooed man and the
/// cowboy alike).
const MAN_PHASES: Phases = Phases {
    walk_from_idle: 0.539,
    run_after_walk: 0.953,
    walk_after_run: 0.047,
    walk_after_leap: 0.281,
    run_after_leap: 0.375,
};

/// How fast each moving animation's feet go back along the ground (m/s: the foot down's speed, measured in Blender,
/// `docs/personagem/TRANSICOES.md` 3): the body going at that speed, the feet stay put. Walking, running and walking
/// with the phone.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Strides {
    pub walk: f32,
    pub run: f32,
    pub phone: f32,
}

/// How fast a moving animation is played (its seconds a second), the body going `ground` m/s and its feet `natural`
/// (owner 2026-12-03: "a smooth animation, not like a robot"): the legs keep up with the body, so the feet don't
/// slide (the body went 44% faster than the walk's feet, `TRANSICOES.md` 7.8). Never slower than [`SLOWEST_STRIDE`]
/// (setting off or stopping, the legs would all but stand still: "a statue") nor faster than [`FASTEST_STRIDE`]
/// (hurried steps look worse than a little slide).
pub(super) fn stride_rate(ground: f32, natural: f32) -> f32 {
    if natural.is_nan() || natural <= 0.0 || !ground.is_finite() {
        return 1.0;
    }
    (ground / natural).clamp(SLOWEST_STRIDE, FASTEST_STRIDE)
}

pub(super) const SLOWEST_STRIDE: f32 = 0.75;
pub(super) const FASTEST_STRIDE: f32 = 1.35;

/// The woman's (`TRANSICOES.md` 3, 11 to 99 frames each; 1.48, 3.23 and 1.09 over the exported files, 9): walking
/// 1.49, running 3.27, with the phone 1.10.
const WOMAN_STRIDES: Strides = Strides { walk: 1.49, run: 3.27, phone: 1.10 };
/// The men's (the tattooed man's animations on each rig), measured again over the exported files (2026-12-03,
/// `TRANSICOES.md` 9): walking 1.41 (the tattooed man) to 1.50 (the cowboy), running 3.56 to 3.83 (not the 4.2 of
/// two frames, 7.1), with the phone 0.99 to 1.06.
const MAN_STRIDES: Strides = Strides { walk: 1.45, run: 3.7, phone: 1.02 };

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
/// lands still moving, else played to its end. Cut at 26, not at the landing (21): at 21 the other leg is still up
/// in front, no walking pose near it (39 cm off on average); by 26 it's down in a stride, the walk or the run going
/// on from their nearest point ([`Phases`]: 16 to 20 cm). (Owner 2026-12-03, "smooth".)
const LEAPING: Once = Once { length: frame(31.0), from: 0.0, takeoff: 0.0, land: frame(21.0), cut_after: frame(26.0) };
/// Crouching (owner 2026-11-06, "smooth, nothing strange"; `tools/personagem/agachar_completo.py`): Mixamo's
/// "Standing To Crouched", down to one knee by frame 20 and held there while Ctrl is, then the same backwards, up by
/// 40, both ends standing's first frame (the "Air Squat Bent Arms" before it had the arms out in front, "open").
const SQUATTING: Crouch = Crouch { length: frame(40.0), bottom: frame(20.0), up: frame(40.0) };
/// Walking crouched: Mixamo's "Crouched Walking" (32 frames, its feet at 1.24 m/s), from the knee into it in 10
/// frames (`cstart`, the legs already stepping, the walk going on from its 11th), into the knee from the nearest
/// eighth of its cycle in 10 (`csettle`, as walking into standing: `Settle`).
const CROUCH_WALKING: CrouchWalk =
    CrouchWalk { cycle: 31.0 / 30.0, start: frame(10.0), settle: Settle { piece: frame(10.0), idle: 0.0 } };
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
const MAN_SETTLE: Settle = Settle { piece: frame(10.0), idle: frame(419.0) };
const WOMAN_SETTLE: Settle = Settle { piece: frame(10.0), idle: frame(500.0) };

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
        settle: Some(MAN_SETTLE),
        crouch_walk: Some(CROUCH_WALKING),
        strides: MAN_STRIDES,
        phases: MAN_PHASES,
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
        strides: WOMAN_STRIDES,
        phases: WOMAN_PHASES,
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
        strides: MAN_STRIDES,
        phases: MAN_PHASES,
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
        strides: MAN_STRIDES,
        phases: MAN_PHASES,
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
        strides: MAN_STRIDES,
        phases: MAN_PHASES,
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
        strides: WOMAN_STRIDES,
        phases: WOMAN_PHASES,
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
        strides: MAN_STRIDES,
        phases: MAN_PHASES,
    },
];

/// Where the person walking as `walking` hands over between moving animations ([`Phases`]), if they're one of
/// WestPlay's own.
pub(super) fn phases(walking: &str) -> Option<Phases> {
    profile(walking).map(|person| person.phases)
}

/// The feet's speeds of the person walking as `walking`, if they're one of WestPlay's own (the game's people keep
/// their pace as it always was).
pub(super) fn strides(walking: &str) -> Option<Strides> {
    profile(walking).map(|person| person.strides)
}

/// The profile of the person walking as `walking` (`<prefix>_walk`), if they're one of WestPlay's own.
pub(super) fn profile(walking: &str) -> Option<&'static Profile> {
    PEOPLE.iter().find(|person| walking.strip_suffix("_walk") == Some(person.prefix))
}

