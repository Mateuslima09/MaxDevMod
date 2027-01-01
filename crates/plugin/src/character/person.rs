//! Modo Personagem, etapa A's write test (docs/personagem/INVESTIGACAO.md §7.8): one of the game's own people
//! (a mover: its model, its look, its animation) put where the plugin wants, as the game puts a bus passenger.
//!
//! The game makes its bus passengers on the spot: an owner object (0x110 bytes, made by its constructor) holding
//! a scene node (`+0x90`: local placement at `+0x20`, parent at `+0x40`), a "placed" flag (`+0x88`), the
//! mover's model (`+0xf8`), its levels of detail (`+0x100`) and the mover instance (`+0x108`); its look it says by a
//! virtual (`LOOK_SLOT`). Its spawn makes the instance
//! from a `mover_model`/`mover_model_group` unit and hangs it under the owner's node; moving the node (the
//! game's set_world) moves the person. Its release lets the instance go. The plugin does the same with an owner
//! of its own, made by the game's constructor (so its virtuals are the game's), and a model the game finds by
//! name, as its prefabs' `mover.%s` does.
//!
//! Every piece is found by the shape of the game's code (each once, the same in ETS2 1.61 and ATS 1.62); nothing
//! found, nothing done (the log says what).

use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};

use windows::Win32::System::Threading::GetCurrentThreadId;

use super::{Placement, fits, pattern, read, rel};
use crate::log;
use crate::navigation::Image;

/// The passenger owner's constructor: `mov [rsp+8], rbx; push rdi; sub rsp, 20h; lea rax, [vtable]; xor edi,
/// edi; mov [rcx], rax; mov rbx, rcx; mov [rcx+8], edi; lea rax, [..]; mov dword [rcx+18h], 2e35d5ffh`.
const OWNER_CTOR: &str = "48 89 5C 24 08 57 48 83 EC 20 48 8D 05 ?? ?? ?? ?? 33 FF 48 89 01 48 8B D9 89 79 08 48 8D 05 \
                          ?? ?? ?? ?? C7 41 18 FF D5 35 2E";
/// The passenger's spawn, its first lines: `... sub rsp, 0d0h; cmp byte [rcx+placed], 0; mov rsi, r8; mov rdi,
/// rdx; mov rbx, rcx`.
const SPAWN: &str =
    "48 89 5C 24 08 48 89 74 24 10 57 48 81 EC D0 00 00 00 80 B9 ?? ?? ?? ?? 00 49 8B F0 48 8B FA 48 8B D9";
/// In it, hanging the instance under the node: `mov rcx, [rbx+instance]; lea rdx, [rbx+node]; call attach`; and,
/// when the instance fails, `mov rcx, rbx; call release; mov edx, [rdi+0ch]`.
const SPAWN_ATTACH: &str = "48 8B 8B ?? ?? ?? ?? 48 8D 93 ?? ?? ?? ?? E8 ?? ?? ?? ??";
const SPAWN_RELEASE: &str = "48 8B CB E8 ?? ?? ?? ?? 8B 57 0C";
/// In attach: `call set_parent; lea rdx, [rsp+20h]; mov rcx, rdi; call set_world`.
const ATTACH_WORLD: &str = "E8 ?? ?? ?? ?? 48 8D 54 24 20 48 8B CF E8 ?? ?? ?? ??";
/// The prefabs finding their mover by name: `lea rdx, ["mover.%s"]; lea rcx, [rbp+..]; call format; lea rcx,
/// [rbp+..]; call find_unit; mov rdx, [rbx+..]`.
const FIND_UNIT: &str = "48 8D 15 ?? ?? ?? ?? 48 8D 4D ?? E8 ?? ?? ?? ?? 48 8D 4D ?? E8 ?? ?? ?? ?? 48 8B 93";

/// A mover instance's update, as its own first lines read (`push rbp; push rsi; lea rbp, [rsp-58h]; sub rsp,
/// 158h; mov rax, [rcx+model]; mov rsi, rcx; movaps [rsp+100h], xmm8; movaps xmm8, xmm1`): (instance, seconds).
/// Every owner of movers calls it each frame (the map's, the prefabs', the bus passengers'); it shows the
/// instance (`+0x158` bit 8) once its model is ready, and plays its animation.
const UPDATE: &str = "40 55 56 48 8D 6C 24 A8 48 81 EC 58 01 00 00 48 8B 81 ?? ?? ?? ?? 48 8B F1 44 0F 29 84 24 00 01 00 \
                      00 44 0F 28 C1";
/// The game putting its bus passengers into a frame's drawing: `mov rcx, [rsi+220h]; test rcx, rcx; je ..; mov
/// rdx, rdi; call draw; add rsi, 228h` (each passenger's mover instance, drawn with the frame's draw context), in
/// the function gathering the player's world things to draw (a virtual: hooked, to draw ours there too).
const DRAW_SITE: &str = "48 8B 8E 20 02 00 00 48 85 C9 74 08 48 8B D7 E8 ?? ?? ?? ?? 48 81 C6 28 02 00 00";
/// That function's first lines: `mov [rsp+18h], rbx; push rdi; sub rsp, 50h; mov rax, [rcx+0f0h]; mov rdi, rdx`.
const GATHER: &str = "48 89 5C 24 18 57 48 83 EC 50 48 8B 81 F0 00 00 00 48 8B FA";

/// The player's person: one, always the same, chosen on the companion's Personagem page among WestPlay's own
/// (`westplay_shared::CHARACTER_PEOPLE`, in WestPlay's mod: `westplay_setup::own_character`), each standing with
/// their own idle animation. Without their files, the game's man `m_vanilla_ice_01` (`CHARACTER_GAME_PERSON`), with
/// crossed arms standing (`m_idle01` in ATS, `idle_event01` in ETS2, then the same man angry: read from
/// /def/world/mover*.sii of ETS2 1.61 and ATS 1.62).
/// (WestPlay's own people stand as `<prefix>_idle`: `Profile`.)
const STANDING: [(&str, &[&str]); 1] = [("m_walk_06", &["m_idle01", "idle_event01", "m_angry01"])];

/// The mover of a person's headless body (WestPlay's mod: `westplay_setup::own_character`, `<prefix>f_`): the same
/// animation, `wt_walk` → `wtf_walk`.
fn headless(name: &str) -> String {
    name.replacen('_', "f_", 1)
}

/// The owner's virtuals: how many the spawn may call, and the one saying the variant (the one before says
/// the look; ETS2 1.61's log told them apart: "Unknown variant name 'p4410111'").
const OWNER_VIRTUALS: usize = 11;
const LOOK_SLOT: usize = 6;
const VARIANT_SLOT: usize = 7;
/// Both as the game has them, saying none: `mov rax, [none]; mov [rdx], rax; mov rax, rdx; ret`.
const SAYS_NONE: [(usize, u8); 10] = [
    (0, 0x48),
    (1, 0x8b),
    (2, 0x05),
    (7, 0x48),
    (8, 0x89),
    (9, 0x02),
    (10, 0x48),
    (11, 0x8b),
    (12, 0xc2),
    (13, 0xc3),
];
/// The look [`given_look`] says (the outfit's colours), and the variant [`given_variant`] does (its pieces).
static LOOK: AtomicU64 = AtomicU64::new(0);
static VARIANT: AtomicU64 = AtomicU64::new(0);
/// Whether the player is currently lying awake on the hotel bed (switches to `<prefix>_lie` animation).
static LYING: AtomicBool = AtomicBool::new(false);
/// Whether the currently shown character has a dedicated `<prefix>_lie` mover loaded.
static HAS_LYING: AtomicBool = AtomicBool::new(false);

pub(super) fn set_lying(on: bool) {
    LYING.store(on, Ordering::Release);
}

pub(super) fn has_lying() -> bool {
    HAS_LYING.load(Ordering::Acquire)
}

/// Our answer to the game asking an owner's look.
unsafe extern "system" fn given_look(_owner: *mut u8, look: *mut u64) -> *mut u64 {
    // SAFETY: the game's room for the answer.
    unsafe { look.write(LOOK.load(Ordering::Acquire)) };
    look
}

/// The same for its variant.
unsafe extern "system" fn given_variant(_owner: *mut u8, variant: *mut u64) -> *mut u64 {
    // SAFETY: the game's room for the answer.
    unsafe { variant.write(VARIANT.load(Ordering::Acquire)) };
    variant
}

/// The owner's virtuals (`vtable`, its type's pointer before them) with the look's and the variant's ours, if
/// they're as known.
///
/// # Safety
/// `vtable` in the game's constants.
unsafe fn dressed_virtuals(vtable: usize) -> Option<Box<[usize; OWNER_VIRTUALS + 1]>> {
    let mut table = Box::new([0usize; OWNER_VIRTUALS + 1]);
    for (i, slot) in table.iter_mut().enumerate() {
        // SAFETY: read guarded.
        *slot = unsafe { read::<usize>(vtable - 8 + i * 8) }?;
    }
    let look = table[LOOK_SLOT + 1];
    // SAFETY: read guarded.
    let known = look == table[VARIANT_SLOT + 1]
        && SAYS_NONE.iter().all(|&(at, byte)| unsafe { read::<u8>(look + at) } == Some(byte));
    table[LOOK_SLOT + 1] = given_look as *const () as usize;
    table[VARIANT_SLOT + 1] = given_variant as *const () as usize;
    known.then_some(table)
}

/// Whether a mover (`mover.wb_walk`, `mover.wbf_walk`) is of the person with pieces to choose.
fn has_pieces(unit: &str) -> bool {
    let person = westplay_shared::CHARACTER_PEOPLE[westplay_shared::CHARACTER_DRESSED];
    let prefix = person.split('_').next().unwrap_or(person);
    unit.strip_prefix("mover.").and_then(|name| name.strip_prefix(prefix)).is_some_and(|rest| {
        rest.split('_').next().is_some_and(|kind| kind.len() <= 1)
    })
}

/// Whether that person's mover (`mover.wbf_walk`) is of a model without a head: its variants don't name the head's pieces.
fn is_headless(unit: &str) -> bool {
    unit.split('_').next().is_some_and(|prefix| prefix.ends_with('f'))
}

/// A `mover_model`'s unit name, as the game looks one up (`mover.<name>`, NUL-ended).
fn unit_name(name: &str) -> Vec<u8> {
    format!("mover.{name}\0").into_bytes()
}
/// Where a mover instance keeps its animated model (the update's and the draw's first read).
const MODEL_INSTANCE: usize = 0xa8;
/// Room for the owner: the game's is 0x110 bytes (its destructor's size), checked against this.
const OWNER_ROOM: usize = 0x200;

type Ctor = unsafe extern "system" fn(*mut u8) -> *mut u8;
type Dtor = unsafe extern "system" fn(*mut u8, u32);
type Spawn = unsafe extern "system" fn(*mut u8, *mut u8, *const u64);
type Release = unsafe extern "system" fn(*mut u8);
type SetWorld = unsafe extern "system" fn(*mut u8, *const Placement);
type FindUnit = unsafe extern "system" fn(*const *const u8) -> *mut u8;
type Update = unsafe extern "system" fn(*mut u8, f32);
type Draw = unsafe extern "system" fn(*mut u8, *mut u8);
type Gather = unsafe extern "system" fn(*mut u8, *mut u8) -> usize;

/// The person's mover instance to draw (0: none), the game's draw, and the thread the plugin's frame runs on: the
/// hooked gathering draws the person only there (where `show` and `hide` run, so never while it's let go).
static DRAWN: AtomicUsize = AtomicUsize::new(0);
/// What the player's person was made wearing, and what the one being made wears (`westplay_shared::Outfit`, packed; 0 the
/// model's own look): the player's, but for another player's while `show_remote` makes them.
static PLAYER_WEARS: AtomicU32 = AtomicU32::new(0);
static WEARS: AtomicU32 = AtomicU32::new(0);

/// What the player's person was last made wearing.
pub(super) fn worn() -> u32 {
    PLAYER_WEARS.load(Ordering::Relaxed)
}
/// Whether the twins of `probe::Twins` were made this session.
static TWINS_MADE: AtomicBool = AtomicBool::new(false);
/// A thing of the player's drawn too (the flashlight's mover: its light is drawn with it), 0: none.
static DRAWN_TOO: AtomicUsize = AtomicUsize::new(0);
/// The person shown before a switch, drawn too for a few frames after it (`place`), 0: none; and how many.
static DRAWN_BEFORE: AtomicUsize = AtomicUsize::new(0);
/// Someone else drawn too, the player on foot or not (the clerk by the trailer: `freight`), 0: none.
static DRAWN_OTHER: AtomicUsize = AtomicUsize::new(0);
/// The other players' people in the Convoy's multiplayer (`remote`), each in a slot of its own, 0: none.
pub(super) const REMOTE_SLOTS: usize = westplay_shared::MOST_TALKERS;
static DRAWN_REMOTE: [AtomicUsize; REMOTE_SLOTS] = [const { AtomicUsize::new(0) }; REMOTE_SLOTS];
/// The one drawn in each of those slots before its last switch, drawn too for `OVERLAP` frames more as the player's own is
/// (`DRAWN_BEFORE`): without it a friend blinked at each change of animation (owner 2026-12-29). And the frames left.
static REMOTE_BEFORE: [AtomicUsize; REMOTE_SLOTS] = [const { AtomicUsize::new(0) }; REMOTE_SLOTS];
static REMOTE_LEFT: [AtomicUsize; REMOTE_SLOTS] = [const { AtomicUsize::new(0) }; REMOTE_SLOTS];
/// The beach chairs they sit on: the other players' in their own slots, the player's in the last one.
static DRAWN_CHAIR: [AtomicUsize; REMOTE_SLOTS + 1] = [const { AtomicUsize::new(0) }; REMOTE_SLOTS + 1];
/// The other players' nozzles, on their own.
static DRAWN_NOZZLE: [AtomicUsize; REMOTE_SLOTS] = [const { AtomicUsize::new(0) }; REMOTE_SLOTS];
/// The convenience store's room (`room`), its parts.
const ROOM_PARTS: usize = westplay_shared::shop_room::MOVERS.len();
static DRAWN_ROOM: [AtomicUsize; ROOM_PARTS + 1] = [const { AtomicUsize::new(0) }; ROOM_PARTS + 1];
/// What's seen through its windows (two views in the hotel), and the basket last.
const OUTSIDES: usize = 4;
static DRAWN_OUTSIDE: [AtomicUsize; OUTSIDES + 1] = [const { AtomicUsize::new(0) }; OUTSIDES + 1];
/// What's on its shelves, each place's two at most (one going, one coming), and the ones on their own: in the basket, on the
/// counter, in the clerk's hand.
pub(super) const PILES: usize = westplay_shared::shop_room::SPOTS.len() * 2;
pub(super) const LOOSE: usize = 14;
static DRAWN_GOODS: [AtomicUsize; PILES + LOOSE] = [const { AtomicUsize::new(0) }; PILES + LOOSE];
/// The clerk passing things over the scanner, in the place of the one standing.
static DRAWN_SCANNER: AtomicUsize = AtomicUsize::new(0);
pub(super) const OWN_CHAIR: usize = REMOTE_SLOTS;
const CHAIR: &str = "mover.wp_chair";
const OVERLAP: u8 = 2;
static DRAW: AtomicUsize = AtomicUsize::new(0);
static GATHER_ORIGINAL: AtomicUsize = AtomicUsize::new(0);
static FRAME_THREAD: AtomicU32 = AtomicU32::new(0);
static OTHER_THREAD_SEEN: AtomicBool = AtomicBool::new(false);

/// At each frame's end (the plugin's): the thread the person may be drawn on.
pub(super) fn on_frame() {
    // SAFETY: a plain query.
    FRAME_THREAD.store(unsafe { GetCurrentThreadId() }, Ordering::Release);
}

/// In place of the game's gathering of the player's world things to draw: the game's, then the person.
///
/// # Safety
/// Called by the game in place of its own function, with its arguments.
unsafe extern "system" fn gather(this: *mut u8, context: *mut u8) -> usize {
    // SAFETY: the trampoline stored before the hook was switched on: the original function.
    let result =
        unsafe { std::mem::transmute::<usize, Gather>(GATHER_ORIGINAL.load(Ordering::Acquire))(this, context) };
    let instance = DRAWN.load(Ordering::Acquire);
    let too = DRAWN_TOO.load(Ordering::Acquire);
    let other = DRAWN_OTHER.load(Ordering::Acquire);
    let remote = DRAWN_REMOTE.each_ref().map(|slot| slot.load(Ordering::Acquire));
    let remote_before = REMOTE_BEFORE.each_ref().map(|slot| slot.load(Ordering::Acquire));
    let nozzles = DRAWN_NOZZLE.each_ref().map(|slot| slot.load(Ordering::Acquire));
    let chairs = DRAWN_CHAIR.each_ref().map(|slot| slot.load(Ordering::Acquire));
    let room = DRAWN_ROOM.each_ref().map(|part| part.load(Ordering::Acquire));
    let outside = DRAWN_OUTSIDE.each_ref().map(|part| part.load(Ordering::Acquire));
    let goods = DRAWN_GOODS.each_ref().map(|part| part.load(Ordering::Acquire));
    let scanner = DRAWN_SCANNER.load(Ordering::Acquire);
    if instance == 0 && too == 0 && other == 0 && scanner == 0 && goods.iter().all(|&r| r == 0) && remote.iter().chain(&chairs).chain(&nozzles).chain(&room).chain(&outside).all(|&r| r == 0) {
        return result;
    }
    // SAFETY: a plain query.
    if unsafe { GetCurrentThreadId() } != FRAME_THREAD.load(Ordering::Acquire) {
        if !OTHER_THREAD_SEEN.swap(true, Ordering::AcqRel) {
            log!("character: the game draws on another thread than the plugin's frame: the person isn't drawn");
        }
        return result;
    }
    crate::hooks::guarded(|| {
        // The passes the game draws its passengers in (`[context+18h] & 0fh`, as its own loop checks).
        // SAFETY: the context the game passed, read guarded; the game's draw, called as its own loop calls it,
        // with an instance `show` made (let go only on this thread, after `DRAWN` is cleared).
        unsafe {
            if read::<u32>(context as usize + 0x18).is_some_and(|passes| passes & 0xf != 0) {
                let draw = std::mem::transmute::<usize, Draw>(DRAW.load(Ordering::Acquire));
                let before = DRAWN_BEFORE.load(Ordering::Acquire);
                for drawn in [before, instance, too, other, scanner].into_iter().chain(goods).chain(remote_before).chain(remote).chain(chairs).chain(nozzles).chain(room).chain(outside).filter(|&i| i != 0) {
                    draw(drawn as *mut u8, context);
                }
            }
        }
    });
    result
}

/// What was found in the game's code.
pub(super) struct Game {
    ctor: Ctor,
    vtable: usize,
    spawn: Spawn,
    release: Release,
    set_world: SetWorld,
    find_unit: FindUnit,
    /// Offsets in the owner: the "placed" flag, the node, the levels of detail, the instance.
    placed: usize,
    node: usize,
    lod: usize,
    /// The owner's virtuals with its look's ours ([`given_look`]), its type's pointer first; none if this game's
    /// aren't as known (then every outfit is the model's own look).
    dressed: Option<Box<[usize; OWNER_VIRTUALS + 1]>>,
    instance: usize,
    update: Update,
    /// Whether the update is the one known to start an animation at a random moment ([`start_at_zero`]).
    random_start: bool,
}

// SAFETY: addresses in the game's executable, used only on its main thread.
unsafe impl Send for Game {}

/// A person of the game's, shown.
pub(super) struct Person {
    /// The owner, the plugin's memory (16-byte aligned), made by the game's constructor.
    owner: Box<[u128; OWNER_ROOM / 16]>,
    /// How far its animation has played (seconds, all it was updated by): where its steps are (`Gait`).
    clock: f32,
    /// Where the game keeps its animation time, looked for in its first updates (`probe`: the log only).
    probe: Option<Box<super::probe::Probe>>,
}

// SAFETY: used only on the game's main thread.
unsafe impl Send for Person {}

// Animation timing descriptors and character profiles live in character::animation (MAXDEV LIFE).
pub(super) use super::animation::*;

/// The player's body: the person standing, the same person walking (and running, jumping, if it has animations
/// for them), all kept placed and updated, the one that fits drawn (switching at once: all ready).
pub(super) struct Body {
    standing: Option<Person>,
    walking: Option<Person>,
    running: Option<Person>,
    jumping: Option<(Person, Once)>,
    leaping: Option<(Person, Once)>,
    /// How far into the jump it is (seconds of its animation) while it plays, whether it has started, and whether
    /// it's the jump on the move (`leaping`).
    jump: Option<(f32, bool, bool)>,
    crouching: Option<(Person, Crouch)>,
    /// Working with the hands (`WORK_DOWN`…), and how far into it while it plays and whether it has started.
    working: Option<Person>,
    /// Its mover's name, to make it again each time it works (`place`).
    work_model: Option<Vec<u8>>,
    work: Option<(f32, bool)>,
    /// Whether the person was asked to work last frame: it starts as they're asked, once.
    work_asked: bool,
    /// The stop (its start and length), how far into it while it plays and whether started, and whether the person
    /// was walking last frame (a stop plays as it stops).
    stopping: Option<(Person, f32, f32)>,
    /// The phone's people (standing, its timings; walking), and how far into standing with it.
    texting: Option<(Person, Phone)>,
    txwalking: Option<Person>,
    /// The pump's nozzle in the hand (`super::refuel`, owner 2026-12-26): its people's movers (standing, walking), and
    /// they, made at a pump and let go away from it, with how many frames they've been.
    nozzle_models: Option<[Vec<u8>; 2]>,
    /// The same without the nozzle, to carry the shop's basket (`room`); and whether the two made are those.
    basket_models: Option<[Vec<u8>; 2]>,
    holds_basket: bool,
    /// Whether those models have the nozzle in them (`wb`'s); else the one on its own goes in the hand.
    nozzle_in_model: bool,
    holding: Option<(Person, Person, u8)>,
    text: Option<(f32, bool)>,
    stop: Option<(f32, bool)>,
    was_moving: bool,
    /// Whether it was running last frame (on the move with the running one): a stop from a run plays running into
    /// standing, if the person has it ([`Settle::runs`]).
    was_running: bool,
    /// How far into the crouch it is (seconds of its animation) while it plays, and whether it has started.
    crouch: Option<(f32, bool)>,
    /// Walking crouched ([`CrouchWalk`]): its people (walking, the way in, the way out: all, or none), its timings,
    /// and where in it it is.
    crouch_walking: Option<(Person, Person, Person, CrouchWalk)>,
    crouch_move: Option<CrouchMove>,
    /// Walking into standing ([`Settle`]): its person and timings, and where in it it is.
    settling: Option<(Person, Settle)>,
    /// Two running people made alike, never drawn, for the log (`probe::Twins`), once a session.
    twins: Option<(Person, Person, super::probe::Twins)>,
    settle: Option<Settling>,
    /// Changing gait on the move ([`Shift`]): its person and timings, where in it it is, and the gait it goes at (none
    /// standing, jumping, on the knee…).
    shifter: Option<(Person, Shift)>,
    shift: Option<Shifting>,
    pace: Option<Pace>,
    /// Setting off from standing ([`Go`]): its person and timings, and where in it it is.
    goer: Option<(Person, Go)>,
    go: Option<Going>,
    /// Putting the phone in the pocket ([`Putting`]): its people (with the phone, without), and where in it it is.
    putter: Option<(Person, Person)>,
    /// Taking it out ([`Taking`]): its people (without the phone, with it), and where in it it is.
    taker: Option<(Person, Person)>,
    take: Option<Taking>,
    put: Option<Putting>,
    /// Cranking the trailer's legs ([`Crank`]): its people (to it and from it, a turn up, a turn down), and where in
    /// it it is.
    cranker: Option<(Person, Person, Person)>,
    crank: Option<Crank>,
    /// The wheel's gestures ([`Gesture`]): their people (the ways from and to standing, the gestures), and the one going on.
    gesturer: Option<(Person, Person)>,
    gesture: Option<Gesture>,
    /// Walking with them ([`Strolled`]): their people (raised and lowered, walked with, set off and stopped with), and it.
    stroller: Option<(Person, Person, Person)>,
    stroll: Option<Strolled>,
    /// Lying relaxed on the hotel bed (`<prefix>_lie`), when present in the character pack.
    lying: Option<Person>,
    gaits: (Gait, Option<Gait>),
    /// Running's cycle after walking's at the same foot (`Profile::run_phase`).
    run_phase: f32,
    /// Whether it's one of WestPlay's own people (`PEOPLE`), not one of the game's.
    own: bool,
    /// Which one was shown last (0 standing, 1 walking, 2 running, 3 jumping, 4 leaping, 5 crouching, 6 stopping, 7 with the phone, 8 walking with it), for the log.
    shown: Option<usize>,
    /// Frames the one shown before the last switch is still drawn (`DRAWN_BEFORE`).
    overlap: u8,
}

impl Body {
    /// For the log: the standing person's owner, model unit and mover instance.
    pub(super) fn parts(&mut self, game: &Game) -> (usize, usize, usize) {
        self.standing.as_mut().or(self.walking.as_mut()).map_or((0, 0, 0), |person| person.parts(game))
    }

    /// The hose's end at the nozzle in its hand, this frame (its place and the way the hose leaves it, in the person's
    /// own space: right, up, back); none when it isn't shown holding it.
    pub(super) fn nozzle_end(&self) -> Option<[f32; 6]> {
        self.hand_end().filter(|_| !self.holds_basket)
    }

    /// The same of the hand that carries the shop's basket, the nozzle there would be in it.
    pub(super) fn basket_end(&self) -> Option<[f32; 6]> {
        self.hand_end().filter(|_| self.holds_basket)
    }

    fn hand_end(&self) -> Option<[f32; 6]> {
        match self.shown {
            Some(HOLDING) => Some(super::hose_end::STANDING),
            Some(HOLDING_WALKING) => {
                let (_, walker, _) = self.holding.as_ref()?;
                Some(super::hose_end::walking(walker.clock / self.gaits.0.cycle))
            }
            _ => None,
        }
    }

    /// The gesture it's at, stood still.
    pub(super) fn gesture(&self) -> Option<Gesture> {
        self.gesture
    }

    /// Sitting on the beach chair, how far down (0 to 1); none when it isn't ([`Gesture::sat`]).
    pub(super) fn sat(&self) -> Option<f32> {
        self.gesture.and_then(|gesture| gesture.sat())
    }

    /// Whether the nozzle it holds is part of it ([`Self::nozzle_end`]); else it's put in its hand.
    pub(super) fn has_nozzle(&self) -> bool {
        self.nozzle_in_model
    }

    /// Whether it runs with a running animation of its own (else the walking one, played faster).
    pub(super) fn runs(&self) -> bool {
        self.running.is_some()
    }

    /// How many people it has made (each moved and updated every frame, shown or not), for the log.
    pub(super) fn people(&self) -> usize {
        [
            self.standing.is_some(),
            self.walking.is_some(),
            self.running.is_some(),
            self.jumping.is_some(),
            self.leaping.is_some(),
            self.crouching.is_some(),
            self.working.is_some(),
            self.stopping.is_some(),
            self.texting.is_some(),
            self.txwalking.is_some(),
            self.holding.is_some(),
            self.holding.is_some(),
            self.settling.is_some(),
            self.shifter.is_some(),
            self.goer.is_some(),
            self.putter.is_some(),
            self.putter.is_some(),
            self.taker.is_some(),
            self.taker.is_some(),
            self.cranker.is_some(),
            self.cranker.is_some(),
            self.cranker.is_some(),
            self.gesturer.is_some(),
            self.gesturer.is_some(),
            self.stroller.is_some(),
            self.stroller.is_some(),
            self.stroller.is_some(),
        ]
        .into_iter()
        .filter(|&made| made)
        .count()
    }

    /// Whether it has a jump of its own (standing, or `moving`).
    pub(super) fn jumps(&self, moving: bool) -> bool {
        self.jumping.is_some() || (moving && self.leaping.is_some())
    }

    /// Whether it sets off with a step of its own (the body's speed grows with it).
    pub(super) fn sets_off(&self) -> bool {
        self.goer.is_some()
    }

    /// Whether it's walking crouched now (or going into it from the knee): the eyes higher than on the knee.
    pub(super) fn walks_crouched(&self) -> bool {
        matches!(self.crouch_move, Some(CrouchMove::Starting { .. } | CrouchMove::Walking))
    }

    /// Whether Space does nothing now: one of WestPlay's own people standing still, who has no jump standing (the
    /// standard: they jump only on the move, owner 2026-11-06). The game's people jump as ever, with no animation.
    pub(super) fn stays_down(&self, moving: bool) -> bool {
        self.own && !moving && self.jumping.is_none()
    }

    /// Whether a jump's animation is playing.
    pub(super) fn jump_playing(&self) -> bool {
        self.jump.is_some()
    }

    /// Whether the jump playing has come to its feet leaving the ground (the physics' jump goes then).
    pub(super) fn taking_off(&self) -> bool {
        let Some((at, _, leap)) = self.jump else { return false };
        let once = if leap { self.leaping.as_ref() } else { self.jumping.as_ref() };
        once.is_some_and(|(_, once)| at >= once.takeoff)
    }

    /// A jump begins (Space): its animation from its start, if it has one; `moving`, the jump on the move.
    pub(super) fn jump(&mut self, moving: bool) {
        let leap = moving && self.leaping.is_some();
        if let Some((_, once)) = if leap { &self.leaping } else { &self.jumping } {
            self.jump = Some((once.from, false, leap));
        }
    }

    /// The animation drawn moving (`running` or walking): which (1 running, 0 walking), how far it has played and
    /// its steps.
    pub(super) fn steps(&self, running: bool) -> Option<(u8, f32, Gait)> {
        match (running, &self.running, self.gaits.1) {
            (true, Some(run), Some(gait)) => Some((1, run.clock, gait)),
            _ => self.walking.as_ref().map(|walk| (0, walk.clock, self.gaits.0)),
        }
    }
}

/// The nozzle in the hand: which ones they are among those shown (`Body::shown`).
const HOLDING: usize = 27;
const HOLDING_WALKING: usize = 28;

impl Person {
    fn instance(&mut self, game: &Game) -> usize {
        // SAFETY: a read guarded, within the owner's room.
        unsafe { read::<usize>(self.at() as usize + game.instance) }.unwrap_or(0)
    }

    fn at(&mut self) -> *mut u8 {
        self.owner.as_mut_ptr().cast()
    }

    /// For the log: the owner, its model unit and its mover instance (addresses).
    pub(super) fn parts(&mut self, game: &Game) -> (usize, usize, usize) {
        let owner = self.at() as usize;
        // SAFETY: reads guarded, within the owner's room.
        let read_at = |off: usize| unsafe { read::<usize>(owner + off) }.unwrap_or(0);
        (owner, read_at(0xf8), read_at(game.instance))
    }
}

/// Finds the pieces; logs what wasn't found.
pub(super) fn locate(image: &Image, base: usize) -> Option<Game> {
    let found = (|| {
        let u32_at = |at: usize| image.code_at(at, 4).map(|b| u32::from_le_bytes(b.try_into().unwrap()) as usize);
        let within = |text: &str, from: usize, len: usize| image.unique_masked_in(&pattern(text), from, from + len);
        let ctor = image.unique_masked(&pattern(OWNER_CTOR))?;
        let vtable = rel(image, ctor + 13).filter(|&v| image.in_constants(v))?;
        // The owner's virtuals as known: the model's getter (`mov rax, [rcx+0f8h]; ret`), and the destructor's
        // size fitting the room.
        // SAFETY: the vtable lies in the game's constants (checked), read guarded.
        let slot = |i: usize| unsafe { read::<usize>(vtable + i * 8) }.filter(|&f| image.in_code(f));
        if image.code_at(slot(5)?, 8)? != [0x48, 0x8b, 0x81, 0xf8, 0x00, 0x00, 0x00, 0xc3] {
            return None;
        }
        let dtor = image.code_at(slot(0)?, 0x30)?;
        let size = dtor.windows(5).find(|w| w[0] == 0xba).map(|w| u32::from_le_bytes(w[1..5].try_into().unwrap()));
        if !size.is_some_and(|s| (0x100..=OWNER_ROOM as u32).contains(&s)) {
            return None;
        }
        let spawn = image.unique_masked(&pattern(SPAWN))?;
        let placed = u32_at(spawn + 20)?;
        let attach_site = within(SPAWN_ATTACH, spawn, 0x160)?;
        let (instance, node) = (u32_at(attach_site + 3)?, u32_at(attach_site + 10)?);
        let attach = rel(image, attach_site + 15).filter(|&f| image.in_code(f))?;
        let release = rel(image, within(SPAWN_RELEASE, spawn, 0x160)? + 4).filter(|&f| image.in_code(f))?;
        let set_world = rel(image, within(ATTACH_WORLD, attach, 0x60)? + 14).filter(|&f| image.in_code(f))?;
        let format = image.constant(b"mover.%s\0")?;
        let mut finds = image
            .all_masked(&pattern(FIND_UNIT))
            .into_iter()
            .filter(|&at| rel(image, at + 3) == Some(format))
            .filter_map(|at| rel(image, at + 21));
        let find_unit = finds.next().filter(|&f| image.in_code(f))?;
        if finds.next().is_some() || ![placed, node, instance].iter().all(|&o| o < 0x200) {
            return None;
        }
        let update = image.unique_masked(&pattern(UPDATE))?;
        if u32_at(update + 18)? != MODEL_INSTANCE {
            return None;
        }
        let random_start = image.code_at(update + STARTED_CHECK.0, 7) == Some(&STARTED_CHECK.1[..])
            && image.code_at(update + RANDOM_READ.0, 6) == Some(&RANDOM_READ.1[..]);
        if !random_start {
            log!("character: the game's start of an animation isn't as known (the ways between animations may miss)");
        }
        let draw_site = image.unique_masked(&pattern(DRAW_SITE))?;
        let draw = rel(image, draw_site + 16).filter(|&f| image.in_code(f))?;
        let gather_fn = image.function_start(draw_site)?;
        if !fits(image.code_at(gather_fn, 20)?, &pattern(GATHER)) {
            return None;
        }
        DRAW.store(draw, Ordering::Release);
        if GATHER_ORIGINAL.load(Ordering::Acquire) == 0 {
            // SAFETY: the game's own function (its start, checked), hooked with a detour of its signature that
            // calls on through the trampoline.
            let hooked = unsafe {
                crate::hooks::hook_now(gather_fn, gather as *mut c_void, &GATHER_ORIGINAL, "the world's drawing")
            };
            if let Err(why) = hooked {
                log!("character: {why}");
                return None;
            }
        }
        // The levels of detail follow the model, as the owner's own getters keep them (`+0xf8`, `+0x100`).
        let lod = 0x100;
        // SAFETY: the game's constants, read guarded.
        let dressed = unsafe { dressed_virtuals(vtable) };
        if dressed.is_none() {
            log!("character: the game's looks aren't as known: the person always in their own clothes");
        }
        log!(
            "character: found the game's people (owner +{:#x}, spawn +{:#x}, set_world +{:#x})",
            ctor - base,
            spawn - base,
            set_world - base
        );
        // SAFETY: each is the game's code where its own calls go, of the type its call sites give.
        Some(unsafe {
            Game {
                ctor: std::mem::transmute::<usize, Ctor>(ctor),
                vtable,
                spawn: std::mem::transmute::<usize, Spawn>(spawn),
                release: std::mem::transmute::<usize, Release>(release),
                set_world: std::mem::transmute::<usize, SetWorld>(set_world),
                find_unit: std::mem::transmute::<usize, FindUnit>(find_unit),
                placed,
                node,
                lod,
                dressed,
                instance,
                update: std::mem::transmute::<usize, Update>(update),
                random_start,
            }
        })
    })();
    if found.is_none() {
        log!("character: the game's people code isn't the version WestPlay knows (no person shown)");
    }
    found
}

/// Makes the chosen person at `placement` (`person`: a place in `westplay_shared::CHARACTER_PEOPLE`); the game's
/// own (`CHARACTER_GAME_PERSON`) if the chosen one isn't in this game (their files not on the PC). In `first`
/// person, the chosen one's headless body (`headless`), or none (the game's person has its head).
///
/// # Safety
/// On the game's main thread, `game` as `locate` found it.
pub(super) unsafe fn show(
    game: &Game,
    placement: &Placement,
    person: usize,
    outfit: u32,
    first: bool,
) -> Result<Body, &'static str> {
    use westplay_shared::{CHARACTER_GAME_PERSON, CHARACTER_PEOPLE, CHARACTER_PERSON};
    PLAYER_WEARS.store(outfit, Ordering::Relaxed);
    WEARS.store(outfit, Ordering::Relaxed);
    // SAFETY: as `show_one` (the caller's contract).
    unsafe {
        let chosen = CHARACTER_PEOPLE.get(person).copied().unwrap_or(CHARACTER_PEOPLE[CHARACTER_PERSON]);
        let body = show_as(game, placement, chosen, first);
        if body.is_err() && first {
            log!("character: no headless body of {chosen} (its files aren't on the PC): none in first person");
            return body;
        }
        if body.is_err() {
            log!("character: {chosen} isn't in this game (its files aren't on the PC): the game's own person");
            return show_as(game, placement, CHARACTER_GAME_PERSON, false);
        }
        body
    }
}

/// The person walking as `walking` (a `mover_model`'s name) and, if the game has one, standing as the same model;
/// `first`, their headless body's movers (`headless`).
///
/// # Safety
/// As `show`.
unsafe fn show_as(game: &Game, placement: &Placement, walking: &str, first: bool) -> Result<Body, &'static str> {
    let mover = |name: &str| unit_name(&if first { headless(name) } else { name.to_owned() });
    // SAFETY: as `show_one` (the caller's contract).
    unsafe {
        let own = profile(walking);
        // One of WestPlay's own people's animations, by its name (`walk` → `wm_walk`).
        let named = |animation: &str| own.map(|person| format!("{}_{animation}", person.prefix));
        let standing_names: Vec<Vec<u8>> = match named("idle") {
            Some(idle) => vec![mover(&idle)],
            None => STANDING
                .iter()
                .find(|(walk, _)| *walk == walking)
                .map_or(&[][..], |(_, names)| names)
                .iter()
                .map(|name| mover(name))
                .collect(),
        };
        let mut standing = if standing_names.is_empty() {
            None
        } else {
            show_one(game, placement, &standing_names)
                .inspect_err(|why| log!("character: no standing person (walking only): {why}"))
                .ok()
        };
        let gaits = gaits(walking);
        let run_phase = run_phase(walking);
        let running_name = own.and_then(|person| person.run.and(named("run")));
        let jumping_name = own.and_then(|person| Some((named("jump")?, person.jump?)));
        let leaping_name = own.and_then(|person| Some((named("jumprun")?, person.jumprun?)));
        let crouching_name = own.and_then(|person| Some((named("crouch")?, person.crouch?)));
        let phoning = own.and_then(|person| Some((named("text")?, named("txwalk")?, person.phone?)));
        let stopping_name = own.and_then(|person| Some((named("stop")?, person.stop?)));
        let walking = show_one(game, placement, &[mover(walking)])
            .inspect_err(|why| log!("character: no walking person ({walking}): {why}"))
            .ok();
        let Some(walking) = walking else {
            // Walking is the chosen one: without it, this one isn't there.
            if let Some(standing) = standing.take() {
                hide_one(game, standing);
            }
            return Err("the chosen person isn't in this game");
        };
        let running = running_name.and_then(|name| {
            show_one(game, placement, &[mover(&name)])
                .inspect_err(|why| log!("character: no running person ({name}, the walking one faster): {why}"))
                .ok()
        });
        let once_person = |(name, once): (String, Once)| {
            show_one(game, placement, &[mover(&name)])
                .inspect_err(|why| log!("character: no jumping person ({name}): {why}"))
                .ok()
                .map(|person| (person, once))
        };
        let jumping = jumping_name.and_then(once_person);
        let leaping = leaping_name.and_then(once_person);
        let phone_person = |name: &str| {
            show_one(game, placement, &[mover(name)])
                .inspect_err(|why| log!("character: no person with the phone ({name}): {why}"))
                .ok()
        };
        let texting =
            phoning.as_ref().and_then(|(text, _, phone)| phone_person(text).map(|p| (p, *phone)));
        let txwalking = phoning.as_ref().and_then(|(_, walk, _)| phone_person(walk));
        let nozzle_models = own
            .and_then(|_| Some([mover(&named("fuel")?), mover(&named("nzwalk")?)]));
        let basket_models = match own {
            Some(own) if own.prefix == "wb" => named("bsk").zip(named("bskwalk")).map(|(stood, walked)| [mover(&stood), mover(&walked)]),
            _ => nozzle_models.clone(),
        };
        let stopping = stopping_name.and_then(|(name, stop)| {
            show_one(game, placement, &[mover(&name)])
                .inspect_err(|why| log!("character: no stopping person ({name}): {why}"))
                .ok()
                .map(|person| (person, stop.from, stop.length))
        });
        let crouching = crouching_name.and_then(|(name, crouch)| {
            show_one(game, placement, &[mover(&name)])
                .inspect_err(|why| log!("character: no crouching person ({name}): {why}"))
                .ok()
                .map(|person| (person, crouch))
        });
        let work_model = own.and_then(|_| named("work")).map(|name| mover(&name));
        let working = own.and_then(|_| named("work")).and_then(|name| {
            show_one(game, placement, &[mover(&name)])
                .inspect_err(|why| log!("character: no working person ({name}, crouching instead): {why}"))
                .ok()
        });
        let settling = own.and_then(|person| Some((named("settle")?, person.settle?))).and_then(|(name, settle)| {
            show_one(game, placement, &[mover(&name)])
                .inspect_err(|why| log!("character: no way into standing ({name}): {why}"))
                .ok()
                .map(|person| (person, settle))
        });
        let shifter = own.and_then(|person| Some((named("shift")?, person.shift?))).and_then(|(name, shift)| {
            show_one(game, placement, &[mover(&name)])
                .inspect_err(|why| log!("character: no way between walking and running ({name}): {why}"))
                .ok()
                .map(|person| (person, shift))
        });
        let goer = own.and_then(|person| Some((named("go")?, person.go?))).and_then(|(name, go)| {
            show_one(game, placement, &[mover(&name)])
                .inspect_err(|why| log!("character: no setting off ({name}): {why}"))
                .ok()
                .map(|person| (person, go))
        });
        let putter = own.filter(|person| person.puts_away).and_then(|_| {
            let into = phone_person(&named("putin")?)?;
            match phone_person(&named("putout")?) {
                Some(out) => Some((into, out)),
                None => {
                    hide_one(game, into);
                    None
                }
            }
        });
        let taker = own.filter(|person| person.puts_away).and_then(|_| {
            let take = show_one(game, placement, &[mover(&named("take")?)])
                .inspect_err(|why| log!("character: no taking the phone out: {why}"))
                .ok()?;
            match named("raise").and_then(|name| phone_person(&name)) {
                Some(raise) => Some((take, raise)),
                None => {
                    hide_one(game, take);
                    None
                }
            }
        });
        // Cranking the trailer's legs: its three people, all or none.
        let cranker = own.filter(|person| person.cranks).and_then(|_| {
            let mut made = Vec::new();
            for animation in ["crank", "crup", "crdown"] {
                let name = named(animation)?;
                match show_one(game, placement, &[mover(&name)]) {
                    Ok(person) => made.push(person),
                    Err(why) => {
                        log!("character: no cranking ({name}): {why}");
                        for person in made {
                            hide_one(game, person);
                        }
                        return None;
                    }
                }
            }
            let down = made.pop()?;
            let up = made.pop()?;
            Some((made.pop()?, up, down))
        });
        // The wheel's gestures: their two people, both or none.
        let gesturer = own.filter(|person| person.gestures).and_then(|_| {
            let (ways, moves) = (named("gesture1")?, named("gesture2")?);
            let ways = show_one(game, placement, &[mover(&ways)])
                .map_err(|why| log!("character: no gestures ({ways}): {why}"))
                .ok()?;
            match show_one(game, placement, &[mover(&moves)]) {
                Ok(moves) => Some((ways, moves)),
                Err(why) => {
                    log!("character: no gestures ({moves}): {why}");
                    hide_one(game, ways);
                    None
                }
            }
        });
        // Walking with a gesture: its three people, all or none.
        let stroller = own.filter(|person| person.gestures && person.go.is_some() && gesturer.is_some()).and_then(|_| {
            let mut made = Vec::new();
            for animation in ["gwalk1", "gwalk2", "gwalk3"] {
                let name = named(animation)?;
                match show_one(game, placement, &[mover(&name)]) {
                    Ok(person) => made.push(person),
                    Err(why) => {
                        log!("character: no walking with a gesture ({name}): {why}");
                        for person in made {
                            hide_one(game, person);
                        }
                        return None;
                    }
                }
            }
            let ends = made.pop()?;
            let with = made.pop()?;
            Some((made.pop()?, with, ends))
        });
        // Walking crouched: its three people, all or none.
        let crouch_walking = own.and_then(|person| person.crouch_walk).and_then(|timing| {
            let mut made = Vec::new();
            for animation in ["cwalk", "cstart", "csettle"] {
                let name = named(animation)?;
                match show_one(game, placement, &[mover(&name)]) {
                    Ok(person) => made.push(person),
                    Err(why) => {
                        log!("character: no walking crouched ({name}): {why}");
                        for person in made {
                            hide_one(game, person);
                        }
                        return None;
                    }
                }
            }
            let settler = made.pop()?;
            let starter = made.pop()?;
            let walker = made.pop()?;
            Some((walker, starter, settler, timing))
        });
        let lying = own.and_then(|_| {
            let name = named("lie")?;
            show_one(game, placement, &[mover(&name)])
                .inspect_err(|why| log!("character: no lying ({name}): {why}"))
                .ok()
        });
        HAS_LYING.store(lying.is_some(), Ordering::Release);
        // Twins of the running person, once a session, for the log (`probe::Twins`).
        // Only with its switch (the Launcher's admin screen, off by default).
        let twins = if !crate::probes::on(crate::probes::Probe::Animation) || TWINS_MADE.swap(true, Ordering::AcqRel) {
            None
        } else {
            named("run").and_then(|name| {
                let a = show_one(game, placement, &[mover(&name)]).ok()?;
                let Ok(b) = show_one(game, placement, &[mover(&name)]) else {
                    hide_one(game, a);
                    return None;
                };
                let (mut a, mut b) = (a, b);
                a.probe = None;
                b.probe = None;
                match super::probe::Twins::new(a.instance(game), b.instance(game)) {
                    Some(twins) => Some((a, b, twins)),
                    None => {
                        hide_one(game, a);
                        hide_one(game, b);
                        None
                    }
                }
            })
        };
        let mut body = Body {
            standing,
            walking: Some(walking),
            running,
            jumping,
            leaping,
            jump: None,
            crouching,
            crouch: None,
            working,
            work_model,
            work: None,
            work_asked: false,
            settling,
            crouch_walking,
            crouch_move: None,
            twins,
            settle: None,
            shifter,
            shift: None,
            pace: None,
            goer,
            go: None,
            putter,
            put: None,
            taker,
            take: None,
            cranker,
            crank: None,
            gesturer,
            gesture: None,
            stroller,
            stroll: None,
            lying,
            stopping,
            stop: None,
            texting,
            txwalking,
            nozzle_models,
            basket_models,
            holds_basket: false,
            nozzle_in_model: own.is_some_and(|person| person.prefix == "wb"),
            holding: None,
            text: None,
            was_moving: false,
            was_running: false,
            gaits,
            run_phase,
            own: own.is_some(),
            shown: None,
            overlap: 0,
        };
        let drawn = match body.standing.as_mut() {
            Some(standing) => standing.instance(game),
            None => body.walking.as_mut().map_or(0, |walking| walking.instance(game)),
        };
        DRAWN.store(drawn, Ordering::Release);
        Ok(body)
    }
}

/// Makes one of the game's people at `placement`, the first of `models` found (unit names, NUL-ended).
///
/// # Safety
/// On the game's main thread, `game` as `locate` found it.
unsafe fn show_one(game: &Game, placement: &Placement, models: &[Vec<u8>]) -> Result<Person, &'static str> {
    // SAFETY: the game's own functions, called as its passenger code calls them, on an owner its constructor
    // made in the plugin's memory (room checked against its size).
    unsafe {
        let mut person = Person { owner: Box::new([0; OWNER_ROOM / 16]), clock: 0.0, probe: None };
        let owner = person.at();
        (game.ctor)(owner);
        if read::<usize>(owner as usize) != Some(game.vtable) {
            return Err("the owner isn't as the game makes it");
        }
        (game.set_world)(owner.add(game.node), placement);
        owner.add(game.placed).write(1);
        let model = models.iter().find_map(|name| {
            let text = name.as_ptr();
            let unit = (game.find_unit)(&text);
            (!unit.is_null()).then(|| (unit, String::from_utf8_lossy(&name[..name.len() - 1]).into_owned()))
        });
        let Some((model, name)) = model else {
            drop_owner(game, &mut person);
            return Err("none of the game's people models found");
        };
        // The person with pieces to choose: the variant and the look of what they wear (the model has them all), asked of the
        // owner while the spawn makes the instance.
        let outfit = westplay_shared::Outfit::unpack(WEARS.load(Ordering::Relaxed)).filter(|_| has_pieces(&name));
        if let (Some(outfit), Some(dressed)) = (outfit, game.dressed.as_ref()) {
            let headless = is_headless(&name);
            LOOK.store(outfit.look(headless), Ordering::Release);
            VARIANT.store(outfit.variant(headless), Ordering::Release);
            owner.cast::<usize>().write(dressed.as_ptr().add(1) as usize);
        }
        (game.spawn)(owner, model, owner.add(game.lod).cast());
        owner.cast::<usize>().write(game.vtable);
        if read::<usize>(owner as usize + game.instance).is_none_or(|i| i == 0) {
            drop_owner(game, &mut person);
            return Err("the game made no person (its log says why)");
        }
        match outfit {
            Some(outfit) if name.ends_with("_idle") => log!("character: a person of the game's shown ({name}, {outfit:?})"),
            _ => log!("character: a person of the game's shown ({name})"),
        }
        // Standing, walking, running and the way into standing: where the game keeps their animation time, against
        // the plugin's clock (the log only).
        let watched = ["_idle", "_walk", "_run", "_settle"].iter().any(|end| name.ends_with(end));
        if watched && crate::probes::on(crate::probes::Probe::Animation) {
            person.probe = read::<usize>(owner as usize + game.instance)
                .and_then(|instance| super::probe::Probe::new(&name, instance, name.ends_with("_run")))
                .map(Box::new);
        }
        Ok(person)
    }
}

/// Puts the person at `placement`: standing still, the standing one if there is one, else the walking one with
/// its animation stopped (updated by no time); moving, the walking one, or the running one `running` if it has
/// one.
///
/// # Safety
/// On the game's main thread, `person` as `show` made it.
pub(super) unsafe fn place(
    game: &Game,
    body: &mut Body,
    placement: &Placement,
    seconds: f32,
    moving: bool,
    running: bool,
    airborne: bool,
    crouch_held: bool,
    phone: bool,
) {
    // Setting off (`Go`): the key let go early, back the same way; later, the step is ended first, then it stops.
    let (mut moving, mut running) = (moving, running);
    // Walking with a gesture (`Strolled`): never running; its step ended though the key's let go (`GESTURE_CARRIES`).
    if let Some(stroll) = body.stroll {
        running = false;
        moving |= stroll.carries();
    }
    let mut turned = false;
    if let Some(go) = body.go.as_mut() {
        if body.jump.is_some() || crouch_held || phone || super::WORKING.load(Ordering::Acquire) {
            // Walking on from here (into walking crouched, blended: `Shift`).
            if moving {
                body.pace = Some(Pace::Walk);
            }
            body.go = None;
        } else if moving == go.back {
            if go.back || go.at < Go::TURNS {
                go.turn();
                turned = true;
            } else {
                (moving, running) = (true, go.to == Pace::Run);
            }
        }
    }
    // The jump, played once (`Once`): from its start (the jumping one's clock brought there the first frame: its
    // animation loops over its length), the physics' jump going as its feet leave the ground (`Body::taking_off`);
    // in the air for longer than it is, it waits just before its feet come down (the legs down, as one falling),
    // and lands as the physics does (sent on to its feet down if the physics lands first); cut by walking once the
    // feet are down, done at its end. Not jumping, its clock stays.
    let mut jump_by = 0.0;
    let mut jumping = None;
    // Standing's clock sent to its first frame this frame (`stand_by`): as a jump that ends in its pose ends, or the
    // way into standing (`Settle`).
    let mut stand_by = None;
    let jumper = |leap: bool| if leap { body.leaping.as_ref() } else { body.jumping.as_ref() };
    if let Some((at, going, leap)) = body.jump
        && let Some((jumper, once)) = jumper(leap)
    {
        // Its end is its loop's start: never sent past it (the owner, 2026-11-06: at the jump's end "as if she
        // reset the animation, she opens her arms": its first frame, drawn as it switched to standing).
        let last = once.length - END_MARGIN;
        if at >= last || (moving && at > once.cut_after) {
            body.jump = None;
            // Ended standing (not cut walking): standing from its first frame, the pose the jump ends in
            // (`tools/personagem/emendar_no_parado.py`).
            if at >= last
                && !moving
                && let (Some(standing), Some((_, settle))) = (body.standing.as_ref(), body.settling.as_ref())
            {
                stand_by = Some((-standing.clock).rem_euclid(settle.idle));
            }
        } else {
            jumping = Some(leap);
            let up = at >= once.takeoff;
            let next = if !going {
                at
            } else if up && airborne {
                (at + seconds).min((once.land - BEFORE_LANDING).max(at))
            } else if up && at < once.land {
                once.land
            } else {
                at + seconds
            }
            .min(last);
            jump_by = if going { next - at } else { (at - jumper.clock).rem_euclid(once.length) };
            body.jump = Some((next, true, leap));
        }
    }
    // The crouch, while the crouch key is held (`Crouch`): down to its bottom and held there, up once let go, done
    // when stood; let go or held again halfway, turned round there. Not while jumping.
    let mut crouch_by = 0.0;
    let mut crouched = false;
    // Ctrl let go walking crouched: up at once, walking (standing up on the spot would slide along).
    if !crouch_held && moving && body.crouch_move.is_some() {
        body.crouch = None;
        body.crouch_move = None;
    }
    // Ctrl pressed on the move, for a person whose walks blend (`Shift`): straight into walking crouched, not down on
    // the knee first, sliding along (owner 2026-12-22, the crouch "very odd").
    if let (Some((_, crouch)), Some((_, shift)), true) =
        (body.crouching.as_ref(), body.shifter.as_ref(), body.crouch_walking.is_some())
        && shift.ways == 4
        && crouch_held
        && moving
        && jumping.is_none()
        && body.crouch.is_none()
        && body.pace.is_some()
    {
        body.crouch = Some((crouch.bottom, false));
        body.crouch_move = Some(CrouchMove::Walking);
    }
    if let Some((croucher, crouch)) = body.crouching.as_ref() {
        if body.crouch.is_none() && crouch_held && jumping.is_none() {
            body.crouch = Some((0.0, false));
        }
        if let Some((was, going)) = body.crouch {
            // Turned round where it is, the way up being the way down backwards (`SQUATTING`): let go on the way
            // down, up from the same pose; held again on the way up, down from it (owner 2026-11-06: a quick press
            // "bugged the animation", down all the way before up, and pressed again standing up, nothing).
            let turned = going && (crouch_held && was > crouch.bottom || !crouch_held && was < crouch.bottom);
            let at = if turned { crouch.length - was } else { was };
            let next = if !going {
                at
            } else if crouch_held && at <= crouch.bottom {
                (at + seconds).min(crouch.bottom)
            } else {
                at + seconds
            };
            if going && next >= crouch.up {
                body.crouch = None;
                // Up: standing from its first frame, the pose the crouch ends in.
                if let (Some(standing), Some((_, settle))) = (body.standing.as_ref(), body.settling.as_ref()) {
                    stand_by = Some((-standing.clock).rem_euclid(settle.idle));
                }
            } else {
                crouched = true;
                crouch_by = if going {
                    (next - was).rem_euclid(crouch.length)
                } else {
                    (at - croucher.clock).rem_euclid(crouch.length)
                };
                body.crouch = Some((next, true));
            }
        }
    }
    // The nozzle in the hand: its two people made as the player comes to a pump on foot, let go away from it.
    let unseen_holding =
        !matches!(body.shown, Some(HOLDING | HOLDING_WALKING)) && DRAWN_BEFORE.load(Ordering::Acquire) == 0;
    // (Or the shop's basket, once in there: the one hand or the other's people.)
    let basket_soon = super::room::basket_soon();
    if (basket_soon || super::refuel::hose_soon()) && (body.holding.is_none() || body.holds_basket == basket_soon) {
        let models = if basket_soon { &body.basket_models } else { &body.nozzle_models };
        if body.holding.is_none() && let Some([standing, walking]) = models.clone() {
            // SAFETY: as `place` (the caller's contract).
            let made = unsafe {
                match (show_one(game, placement, &[standing]), show_one(game, placement, &[walking])) {
                    (Ok(standing), Ok(walking)) => Ok((standing, walking, 0)),
                    (Ok(one), Err(why)) | (Err(why), Ok(one)) => {
                        hide_one(game, one);
                        Err(why)
                    }
                    (Err(why), Err(_)) => Err(why),
                }
            };
            match made {
                Ok(made) => (body.holding, body.holds_basket) = (Some(made), basket_soon),
                Err(why) => {
                    log!("character: no person holding the {}: {why}", if basket_soon { "basket" } else { "nozzle" });
                    *(if basket_soon { &mut body.basket_models } else { &mut body.nozzle_models }) = None;
                }
            }
        }
    } else if unseen_holding && let Some((standing, walking, _)) = body.holding.take() {
        // SAFETY: as `place` (the caller's contract).
        unsafe {
            hide_one(game, standing);
            hide_one(game, walking);
        }
    }
    // Working with the hands (`super::WORKING`: coupling the trailer), for a person who has it: down, the hands at
    // work, up, once, as it's asked. The crouch (the eyes go down with it) isn't shown meanwhile, nor left to play
    // after.
    let mut work_by = 0.0;
    let mut worked = false;
    // Each time on a person made for it, its animation from its first frame: the one kept from the last time was
    // found elsewhere in it than its clock said (owner 2026-11-11, filmed: it began with the hands, got up, went
    // down again, "twice"), and sent back to the start from there.
    let start_work = body.working.is_some()
        && super::WORKING.load(Ordering::Acquire)
        && jumping.is_none()
        && !body.work_asked
        && body.work.is_none();
    if start_work && let Some(model) = body.work_model.clone() {
        // SAFETY: as `place` (the caller's contract): the old one let go as `show_one` made it.
        match unsafe { show_one(game, placement, &[model]) } {
            Ok(fresh) => {
                if let Some(old) = body.working.replace(fresh) {
                    unsafe { hide_one(game, old) };
                }
            }
            Err(why) => log!("character: no new working person ({why}): the one there plays"),
        }
    }
    if body.working.is_some() {
        let wanted = super::WORKING.load(Ordering::Acquire) && jumping.is_none();
        if wanted && !body.work_asked && body.work.is_none() {
            body.work = Some((0.0, false));
        }
        body.work_asked = wanted;
        if let Some((at, going)) = body.work {
            let next = if going { at + seconds } else { at };
            if going && next >= WORK_LENGTH - END_MARGIN {
                body.work = None;
                if let (Some(standing), Some((_, settle))) = (body.standing.as_ref(), body.settling.as_ref()) {
                    stand_by = Some((-standing.clock).rem_euclid(settle.idle));
                }
            } else {
                worked = true;
                work_by = if going { (next - at).rem_euclid(WORK_LENGTH) * WORK_RATE } else { 0.0 };
                body.work = Some((next, true));
                body.crouch = None;
                body.crouch_move = None;
                crouched = false;
            }
        }
    }
    // Walking crouched (`CrouchWalk`), down on the knee with Ctrl held: moving, from the knee into the walk, then
    // walking; still again, from the nearest eighth of its cycle into the knee. `crouch_role`: which of them shows.
    let (mut cwalk_by, mut cstart_by, mut csettle_by) = (0.0, 0.0, 0.0);
    let mut crouch_role = None;
    if let (Some((walker, starter, settler, timing)), Some((_, crouch))) =
        (body.crouch_walking.as_ref(), body.crouching.as_ref())
    {
        let down = crouched && crouch_held && body.crouch.is_some_and(|(at, _)| at >= crouch.bottom);
        let settle = timing.settle;
        body.crouch_move = match (down, body.crouch_move) {
            (false, _) => None,
            (true, None) if moving => {
                // Its first frame (its loop is its length: its last frame is at `start`).
                cstart_by = (-starter.clock).rem_euclid(timing.start);
                crouch_role = Some(10);
                Some(CrouchMove::Starting { at: 0.0, started: true })
            }
            (true, None) => None,
            (true, Some(CrouchMove::Starting { at, .. })) if at + seconds >= timing.start => {
                // Into the walk at the frame after the way in's last.
                cwalk_by = (timing.start + 1.0 / 30.0 - walker.clock).rem_euclid(timing.cycle);
                crouch_role = Some(11);
                Some(CrouchMove::Walking)
            }
            (true, Some(CrouchMove::Starting { at, .. })) => {
                cstart_by = seconds;
                crouch_role = Some(10);
                Some(CrouchMove::Starting { at: at + seconds, started: true })
            }
            (true, Some(CrouchMove::Walking)) if !moving => {
                let piece = nearest_piece(walker.clock, timing.cycle);
                let at = settle.start(piece);
                csettle_by = (at - settler.clock).rem_euclid(settle.length());
                crouch_role = Some(12);
                Some(CrouchMove::Settling { piece, at, started: true })
            }
            (true, Some(CrouchMove::Walking)) => {
                cwalk_by = seconds;
                crouch_role = Some(11);
                Some(CrouchMove::Walking)
            }
            (true, Some(CrouchMove::Settling { .. })) if moving => {
                cwalk_by = seconds;
                crouch_role = Some(11);
                Some(CrouchMove::Walking)
            }
            (true, Some(CrouchMove::Settling { piece, at, .. }))
                if at + seconds >= settle.start(piece) + settle.piece =>
            {
                // On the knee: the crouch's own person, held at its bottom (its pose).
                None
            }
            (true, Some(CrouchMove::Settling { piece, at, started })) => {
                csettle_by = seconds;
                crouch_role = Some(12);
                Some(CrouchMove::Settling { piece, at: at + seconds, started })
            }
        };
    }
    // Walking into standing (`Settle`): walking (not running) stops, the phone away, not jumping nor crouching: the
    // piece nearest to where the walk was plays at once, then standing from its first frame (`stand_by`: standing's
    // clock sent there). Moving again cuts it, the walk on from where it was.
    let mut settle_by = 0.0;
    let mut settling_now = false;
    let stopping_was = body.settle;
    if let (Some((settler, settle)), Some(walk)) = (body.settling.as_ref(), body.walking.as_ref()) {
        let held = phone || jumping.is_some() || crouch_held;
        // From a run, running into standing (pieces `per_gait..`: padrão v1.1, owner 2026-12-11, "when I stop running it
        // stops out of nowhere, no natural braking"), its piece by where the run was; else walking's, as it was.
        let from_run = body.was_running && settle.runs();
        if body.was_moving && !moving && (!running || settle.runs()) && !held && body.settle.is_none() && body.go.is_none() && body.stroll.is_none() {
            let piece = match (from_run, body.running.as_ref(), body.gaits.1) {
                (true, Some(runner), Some(run_gait)) => settle.per_gait + settle.nearest(runner.clock, run_gait.cycle),
                _ => settle.nearest(walk.clock, body.gaits.0.cycle),
            };
            body.settle = Some(Settling { piece, at: settle.start(piece), started: false });
            // Which piece, from where (with its switch: the Launcher's admin screen, off by default).
            if crate::probes::on(crate::probes::Probe::Animation) {
                log!(
                    "character: settling piece {piece}{} at {:.3} s, its person's clock {:.3} s",
                    if from_run { " (from running)" } else { "" },
                    settle.start(piece),
                    settler.clock
                );
            }
        }
        match body.settle {
            Some(_) if moving || held => body.settle = None,
            Some(Settling { piece, at, started }) => {
                if started && at + seconds >= settle.start(piece) + settle.piece {
                    body.settle = None;
                    if let Some(standing) = body.standing.as_ref() {
                        stand_by = Some((-standing.clock).rem_euclid(settle.idle));
                    }
                } else {
                    settle_by = if started { seconds } else { (at - settler.clock).rem_euclid(settle.length()) };
                    body.settle = Some(Settling { piece, at: if started { at + seconds } else { at }, started: true });
                    settling_now = true;
                }
            }
            None => {}
        }
    }
    // The stop, as walking or running stops (`STOPPING`): from its start to its end, cut by walking again, a jump or
    // a crouch.
    let mut stop_by = 0.0;
    let mut stopped = false;
    if let Some((stopper, from, length)) = body.stopping.as_ref() {
        if body.was_moving && !moving && jumping.is_none() && !crouched && body.settle.is_none() && stand_by.is_none() && body.go.is_none() && body.stroll.is_none() {
            body.stop = Some((*from, false));
        }
        if let Some((at, going)) = body.stop {
            if moving || jumping.is_some() || crouched || (going && at + seconds >= *length) {
                body.stop = None;
            } else {
                stopped = true;
                stop_by = if going { seconds } else { (at - stopper.clock).rem_euclid(*length) };
                body.stop = Some((if going { at + seconds } else { at }, true));
            }
        }
    }
    body.was_moving = moving;
    // The phone out (`phone`), not jumping nor crouching: standing with it (taking it up first), or walking with it
    // (not running).
    let mut text_by = 0.0;
    let with_phone = phone && jumping.is_none() && !crouched;
    let walking_with_phone = with_phone && moving && !running && body.txwalking.is_some();
    let mut texting = false;
    let text_was = body.text;
    if let Some((texter, Phone { back, end, length })) = body.texting.as_ref() {
        if with_phone && !moving {
            let (at, going) = body.text.unwrap_or((0.0, false));
            let mut next = if going { at + seconds } else { at };
            if next >= *end {
                next = next - end + back;
            }
            text_by = if going { (next - at).rem_euclid(*length) } else { (at - texter.clock).rem_euclid(*length) };
            body.text = Some((next, true));
            texting = true;
        } else if !with_phone {
            body.text = None;
        }
    }
    // Putting the phone in the pocket (`Putting`), and setting off (`Go`): each from the nearest point of the animation it
    // was in. `resume`: walking's cycle as the person comes into a gait from them.
    let free = jumping.is_none() && !crouched && !worked && !phone;
    let walk_cycle = body.gaits.0.cycle;
    let run_cycle = body.gaits.1.map_or(walk_cycle, |run| run.cycle);
    let mut resume = None;
    let (mut go_by, mut in_by, mut out_by) = (0.0, 0.0, 0.0);
    let (mut take_by, mut raise_by) = (0.0, 0.0);
    let mut stroll_by = if walking_with_phone { seconds } else { 0.0 };
    let side_by_side = body.goer.as_ref().map_or(0.5, |(_, go)| go.walk);
    let idle = body.settling.as_ref().map(|(_, settle)| settle.idle);
    // Taking the phone out (`Taking`): from standing or walking as they were, into typing's loop or walking with it.
    let taking_was = body.take;
    if let (Some((take, raise)), Some(idle)) = (body.taker.as_ref(), idle) {
        let out = with_phone && !worked && !(moving && running);
        let walk = body.walking.as_ref().map_or(0.0, |walker| walker.clock) / walk_cycle;
        body.take = match (taking_was, body.put) {
            _ if !out => None,
            (Some(now), _) => Some(Taking { at: now.at + seconds, ..now }),
            (None, Some(put)) => Some(put.turned(walk_cycle)),
            (None, None) => match body.shown {
                // Just come on screen with it, or it's out already.
                None | Some(7 | 8 | 18 | 19) => None,
                Some(1 | 2 | 14 | 15 | 24 | 25) if moving => Some(Taking::walking(walk, walk_cycle)),
                Some(0) => body.standing.as_ref().map(|standing| Taking::standing(standing.clock, idle)),
                _ => Some(Taking::standing(0.0, idle)),
            },
        };
        if let Some(now) = body.take.as_mut() {
            if now.walking != moving {
                now.change(moving, side_by_side, walk_cycle);
            }
            let now = *now;
            let same = taking_was.is_some_and(|was| (was.walking, was.piece) == (now.walking, now.piece));
            let ended = now.at >= Taking::PIECE;
            texting = false;
            if let Some((texter, Phone { back, length, .. })) = body.texting.as_ref() {
                let to = back + (now.at - Taking::PIECE).max(0.0);
                text_by = if ended { (to - texter.clock).rem_euclid(*length) } else { toward(texter.clock, to, *length) };
                body.text = (ended && !moving).then_some((to, true));
                texting = ended && !moving;
            }
            if let Some(walker) = body.txwalking.as_ref() {
                let to = now.stroll_clock(walk_cycle);
                stroll_by = if ended { (to - walker.clock).rem_euclid(Putting::STROLL) } else { toward(walker.clock, to, Putting::STROLL) };
            }
            if ended {
                resume = now.walking.then(|| now.phase(walk_cycle));
                body.take = None;
            } else if !now.has_it() {
                take_by = if same { seconds } else { (now.take_clock() - take.clock).rem_euclid(Taking::TAKE_LENGTH) };
                raise_by = toward(raise.clock, now.waits().1, Taking::RAISE_LENGTH);
            } else {
                let on = same && taking_was.is_some_and(|was| was.has_it());
                raise_by = if on { seconds } else { (now.raise_clock() - raise.clock).rem_euclid(Taking::RAISE_LENGTH) };
            }
        }
    }
    if let Some((into, out)) = body.putter.as_ref() {
        let was = body.put;
        body.put = match was {
            _ if !free || body.settle.is_some() => None,
            None => match body.shown {
                Some(7) if !(moving && running) => text_was.map(|(at, _)| Putting::standing(at)),
                // Put away again before it was out.
                Some(18 | 19) if !(moving && running) => taking_was.map(|taking| taking.turned(walk_cycle)),
                Some(8) if moving => body.txwalking.as_ref().map(|walker| Putting::strolling(walker.clock)),
                _ => None,
            },
            // Set off running: at once from standing; walking, once the phone's in the pocket.
            Some(put) if moving && running && !put.walking => None,
            Some(put) if moving && running && put.pocketed() => {
                body.pace = Some(Pace::Walk);
                resume = Some(put.phase(walk_cycle) + seconds / walk_cycle);
                None
            }
            Some(put) if put.walking && !moving => None,
            Some(put) => Some(Putting { at: put.at + seconds, ..put }),
        };
        if let Some(put) = body.put.as_mut() {
            if moving && !put.walking {
                put.set_off(side_by_side, walk_cycle);
            }
            let same = was.is_some_and(|was| (was.walking, was.piece) == (put.walking, put.piece));
            if put.at >= Putting::PIECE {
                if put.walking {
                    body.pace = Some(Pace::Walk);
                    resume = Some(put.phase(walk_cycle));
                } else if let (Some(standing), Some(idle)) = (body.standing.as_ref(), idle) {
                    stand_by = Some((-standing.clock).rem_euclid(idle));
                }
                body.put = None;
            } else if !put.pocketed() {
                in_by = if same { seconds } else { (put.in_clock() - into.clock).rem_euclid(Putting::IN_LENGTH) };
                out_by = toward(out.clock, put.waits().1, Putting::OUT_LENGTH);
            } else {
                let on = same && was.is_some_and(|was| was.pocketed());
                out_by = if on { seconds } else { (put.out_clock() - out.clock).rem_euclid(Putting::OUT_LENGTH) };
            }
        }
    }
    // Cranking the trailer's legs (`Crank`), as `freight` asks: taken from standing, turned as far as it says, let go once
    // its place in the animation is ready.
    let (mut crank_by, mut turn_by) = (0.0, 0.0);
    let crank_up = super::CRANK_UP.load(Ordering::Acquire);
    if let (Some((reach, up, down)), Some(idle)) = (body.cranker.as_ref(), idle) {
        let was = body.crank;
        let asked = super::CRANKING.load(Ordering::Acquire);
        let turning = if crank_up { up } else { down };
        // The reaches' person while the turn's is drawn: sent on to where it would be let go.
        let unseen = body.shown == Some(21) && DRAWN_BEFORE.load(Ordering::Acquire) == 0;
        body.crank = match was {
            _ if moving || jumping.is_some() || crouched || worked || phone => None,
            None if asked && body.shown == Some(0) => {
                body.standing.as_ref().map(|standing| Crank::taking(standing.clock + seconds, idle))
            }
            None => None,
            Some(Crank::Taking { piece, at }) => {
                let next = Crank::Taking { piece, at: at + seconds };
                Some(if next.done() { Crank::Turning { turned: 0.0 } } else { next })
            }
            Some(Crank::Turning { turned }) => {
                let to = if asked {
                    f32::from_bits(super::CRANK_TURNED.load(Ordering::Acquire)).max(turned)
                } else {
                    (turned + Crank::LEAVES_AT * seconds).min(Crank::leaves(turned))
                };
                // Asked, most likely let go after whole turns.
                let letting = Crank::letting(if asked { 0.0 } else { Crank::leaves(turned) }, crank_up);
                let left = (letting.clock() - reach.clock).rem_euclid(Crank::LENGTH);
                if !asked && Crank::leaves(turned) - turned < 2e-3 && left <= 4.0 / 30.0 {
                    crank_by = left;
                    Some(letting)
                } else {
                    if unseen {
                        crank_by = toward(reach.clock, letting.clock() - 2.0 / 30.0, Crank::LENGTH);
                    }
                    Some(Crank::Turning { turned: to })
                }
            }
            Some(Crank::Letting { piece, at }) => {
                let next = Crank::Letting { piece, at: at + seconds };
                if next.done() {
                    stand_by = body.standing.as_ref().map(|standing| (-standing.clock).rem_euclid(idle));
                    None
                } else {
                    Some(next)
                }
            }
        };
        match body.crank {
            Some(now @ Crank::Taking { .. }) => {
                crank_by = if was.is_some() { seconds } else { (now.clock() - reach.clock).rem_euclid(Crank::LENGTH) };
                turn_by = to_phase(turning.clock, Crank::TURN, 0.0);
            }
            Some(Crank::Turning { turned }) => turn_by = to_phase(turning.clock, Crank::TURN, turned),
            Some(Crank::Letting { .. }) if matches!(was, Some(Crank::Letting { .. })) => crank_by = seconds,
            _ => {}
        }
    }
    super::CRANKS.store(body.cranker.is_some(), Ordering::Release);
    super::CRANK_BUSY.store(body.crank.is_some(), Ordering::Release);
    super::CRANK_HELD.store(matches!(body.crank, Some(Crank::Turning { .. })), Ordering::Release);
    // The wheel's gesture (`Gesture`), as asked: from standing once both its animations are where it begins.
    let (mut ways_by, mut moves_by) = (0.0, 0.0);
    let mut strolls = None;
    if let (Some((ways, moves)), Some(idle)) = (body.gesturer.as_ref(), idle) {
        let was = body.gesture;
        let asked = usize::try_from(super::GESTURE_ASKED.load(Ordering::Acquire)).ok().filter(|&which| which < Gesture::ALL);
        let stop = super::GESTURE_STOP.load(Ordering::Acquire) || asked.is_some();
        let before = DRAWN_BEFORE.load(Ordering::Acquire) != 0;
        let (ways_free, moves_free) = (!before && body.shown != Some(22), !before && body.shown != Some(23));
        let frame = 1.0 / 30.0;
        // To walk with it (`Strolled`): wanted by the keys, for a gesture that can be.
        let go = super::GESTURE_GO.load(Ordering::Acquire);
        let mut sets_off = false;
        // Something to be had sitting (`Gesturing::With`): the ways' animation sent to where it begins, then begun.
        let had = usize::try_from(super::SEAT_ASKED.load(Ordering::Acquire))
            .ok()
            .filter(|_| !stop && was.is_some_and(|gesture| gesture.rests()));
        if let (Some(Gesture { which, now: Gesturing::Doing { at } }), Some((.., ends))) = (was, body.stroller.as_ref())
            && go
            && !stop
            && Strolled::can(which)
        {
            let (point, when) = Strolled::sets_off(which, at);
            let setting = Strolled::setting(which, point, at, body.gaits.0.cycle);
            let near = ahead(ends.clock, setting.clock(), Strolled::ENDS_LENGTH) <= 400.0 * frame;
            if at >= when - 1e-3 && near && !before && body.shown == Some(23) {
                strolls = Some(setting);
            } else {
                body.gesture = Some(Gesture { which, now: Gesturing::Doing { at: (at + seconds).min(when.max(at)) } });
            }
            sets_off = true;
        }
        body.gesture = match was {
            _ if sets_off && jumping.is_none() && !crouched && !worked && !phone && body.crank.is_none() => {
                body.gesture.filter(|_| strolls.is_none())
            }
            // Not begun yet: walking first, then raised walking.
            Some(Gesture { which, now: Gesturing::Coming { at, .. } })
                if go && at < 0.0 && Strolled::can(which) && body.stroller.is_some() =>
            {
                super::GESTURE_ASKED.store(which as i32, Ordering::Release);
                None
            }
            _ if body.stroll.is_some() => None,
            None if go && asked.is_some_and(|which| Strolled::can(which)) && body.stroller.is_some() => None,
            _ if jumping.is_some() || crouched || worked || phone || body.crank.is_some() => {
                strolls = None;
                super::GESTURE_ASKED.store(-1, Ordering::Release);
                None
            }
            // Stopping first: it's done once they stand.
            _ if moving => None,
            None => match (asked, body.standing.as_ref()) {
                (Some(which), Some(standing)) if body.shown == Some(0) => {
                    let next = Gesture::coming(which, standing.clock + seconds, idle);
                    let ready = ahead(ways.clock, next.clock(), Gesture::WAYS_LENGTH) <= 40.0 * frame
                        && ahead(moves.clock, Gesture::starts(which), Gesture::MOVES_LENGTH) <= 2.0 * frame;
                    if ready {
                        super::GESTURE_ASKED.store(-1, Ordering::Release);
                        super::GESTURE_STOP.store(false, Ordering::Release);
                    }
                    ready.then_some(next)
                }
                _ => None,
            },
            Some(gesture)
                if had.is_some_and(|what| ahead(ways.clock, Gesture::with_starts(what), Gesture::WAYS_LENGTH) <= 2.0 * frame)
                    && ways_free =>
            {
                super::SEAT_ASKED.store(-1, Ordering::Release);
                had.map(|what| Gesture { now: Gesturing::With { what, at: 0.0 }, ..gesture })
            }
            Some(gesture) => {
                let ready = match gesture.now {
                    Gesturing::With { what, .. } => {
                        ahead(moves.clock, Gesture::without_starts(what), Gesture::MOVES_LENGTH) <= 4.0 * frame
                    }
                    Gesturing::Without { .. } => {
                        ahead(ways.clock, Gesture::goes(gesture.which, 0), Gesture::WAYS_LENGTH) <= 4.0 * frame
                    }
                    Gesturing::Doing { at } => {
                        let to = Gesture::goes(gesture.which, gesture.leaves(at).0);
                        ahead(ways.clock, to, Gesture::WAYS_LENGTH) <= 4.0 * frame
                    }
                    _ => true,
                };
                let next = gesture.after(seconds, stop, ready);
                if next.is_none() {
                    stand_by = body.standing.as_ref().map(|standing| (-standing.clock).rem_euclid(idle));
                }
                next
            }
        };
        let begins = |which: usize| ahead(moves.clock, Gesture::starts(which), Gesture::MOVES_LENGTH).min(40.0 * STEP);
        match body.gesture {
            Some(now) => match now.now {
                Gesturing::Coming { .. } => {
                    ways_by = if was.is_some() { seconds } else { ahead(ways.clock, now.clock(), Gesture::WAYS_LENGTH) };
                    if moves_free {
                        moves_by = begins(now.which);
                    }
                }
                Gesturing::With { what, .. } => {
                    ways_by = ahead(ways.clock, now.clock(), Gesture::WAYS_LENGTH);
                    if moves_free {
                        let to = Gesture::without_starts(what);
                        moves_by = ahead(moves.clock, to, Gesture::MOVES_LENGTH).min(40.0 * STEP);
                    }
                }
                Gesturing::Doing { .. } | Gesturing::Without { .. } if had.is_some() => {
                    moves_by = ahead(moves.clock, now.clock(), Gesture::MOVES_LENGTH);
                    if ways_free && let Some(what) = had {
                        let to = Gesture::with_starts(what);
                        ways_by = ahead(ways.clock, to, Gesture::WAYS_LENGTH).min(40.0 * STEP);
                    }
                }
                Gesturing::Doing { at } | Gesturing::Without { at, .. } => {
                    moves_by = ahead(moves.clock, now.clock(), Gesture::MOVES_LENGTH);
                    if ways_free {
                        let to = Gesture::goes(now.which, now.leaves(at).0) - frame;
                        ways_by = ahead(ways.clock, to, Gesture::WAYS_LENGTH).min(40.0 * STEP);
                        // Past it already, about to be let go there.
                        if ahead(ways.clock, to + frame, Gesture::WAYS_LENGTH) <= frame {
                            ways_by = 0.0;
                        }
                    }
                }
                Gesturing::Going { .. } => {
                    let same = matches!(was, Some(Gesture { now: Gesturing::Going { .. }, .. }));
                    ways_by = if same { seconds } else { ahead(ways.clock, now.clock(), Gesture::WAYS_LENGTH) };
                }
            },
            None => {
                if ways_free && let (Some(0), Some(standing)) = (body.shown, body.standing.as_ref()) {
                    ways_by = toward(ways.clock, Gesture::waits(standing.clock, idle), Gesture::WAYS_LENGTH);
                }
                // The one asked for, or that the wheel is on, made ready.
                if moves_free && let Some(which) = asked.or_else(crate::gesture_wheel::aimed) {
                    moves_by = begins(which);
                }
            }
        }
    }
    // Walking with it (`Strolled`): set off with (above), raised walking as asked, or going on.
    let (mut ties_by, mut with_by, mut ends_by) = (0.0, 0.0, 0.0);
    if let (Some((ties, with, ends)), Some((_, go)), Some(idle)) = (body.stroller.as_ref(), body.goer.as_ref(), idle) {
        let was = body.stroll;
        let asked = usize::try_from(super::GESTURE_ASKED.load(Ordering::Acquire)).ok().filter(|&which| which < Gesture::ALL);
        let wanted = asked.filter(|&which| Strolled::can(which));
        let stop = super::GESTURE_STOP.load(Ordering::Acquire) || asked.is_some();
        let before = DRAWN_BEFORE.load(Ordering::Acquire) != 0;
        let free = |role: usize| !before && body.shown != Some(role);
        let frame = 1.0 / 30.0;
        let walk = body.walking.as_ref().map(|walker| (walker.clock + seconds) / walk_cycle);
        let walks = body.shown == Some(1) && body.pace == Some(Pace::Walk) && body.shift.is_none() && body.settle.is_none();
        body.stroll = match was {
            _ if jumping.is_some() || crouched || worked || phone || body.crank.is_some() => {
                // On from the same step, without it.
                if let Some(phase) = was.filter(|_| moving).and_then(|was| was.phase(*go)) {
                    resume = Some(phase);
                    body.pace = Some(Pace::Walk);
                }
                None
            }
            None if strolls.is_some() => strolls,
            None => match (wanted, walk) {
                (Some(which), Some(phase)) if moving && !running && walks && body.gesture.is_none() => {
                    let next = Strolled::raising(which, phase, walk_cycle);
                    let ready = free(24) && ahead(ties.clock, next.clock(), Strolled::TIES_LENGTH) <= 300.0 * frame;
                    if ready {
                        super::GESTURE_ASKED.store(-1, Ordering::Release);
                        super::GESTURE_STOP.store(false, Ordering::Release);
                    }
                    ready.then_some(next)
                }
                _ => None,
            },
            Some(now) => {
                let stopping = matches!(now.now, Strolling::Stopping { .. });
                let on = if stopping { super::GESTURE_GO.load(Ordering::Acquire) } else { moving };
                match now.after(seconds, on, stop, *go) {
                    Strolls::On(next) => Some(next),
                    Strolls::Walking(phase) => {
                        resume = Some(phase);
                        body.pace = Some(Pace::Walk);
                        None
                    }
                    Strolls::Standing => {
                        stand_by = body.standing.as_ref().map(|standing| (-standing.clock).rem_euclid(idle));
                        None
                    }
                    Strolls::Held => {
                        body.gesture = Some(now.stood());
                        None
                    }
                }
            }
        };
        // Each of its people where it plays, or waiting where it would next.
        let waits = |clock: f32, to: f32, length: f32, most: f32| ahead(clock, to, length).min(most * STEP);
        let aimed = wanted.or_else(crate::gesture_wheel::aimed).filter(|&which| Strolled::can(which));
        if let Some(now) = body.stroll {
            let to = now.clock();
            match now.now {
                Strolling::Raising { .. } | Strolling::Lowering { .. } => ties_by = ahead(ties.clock, to, Strolled::TIES_LENGTH),
                Strolling::With { .. } => with_by = ahead(with.clock, to, Strolled::WITH_LENGTH),
                Strolling::Setting { .. } | Strolling::Stopping { .. } => ends_by = ahead(ends.clock, to, Strolled::ENDS_LENGTH),
            }
            if !matches!(now.now, Strolling::Raising { .. } | Strolling::Lowering { .. }) && free(24) {
                ties_by = waits(ties.clock, Strolled::ties(now.which, true), Strolled::TIES_LENGTH, 40.0);
            }
            if !matches!(now.now, Strolling::With { .. }) && free(25) {
                with_by = waits(with.clock, Strolled::starts(now.which), Strolled::WITH_LENGTH, 40.0);
            }
            if !matches!(now.now, Strolling::Setting { .. } | Strolling::Stopping { .. }) && free(26) {
                ends_by = waits(ends.clock, now.stop_waits(), Strolled::ENDS_LENGTH, 120.0);
            }
            if let (Some((_, moves)), true) = (body.gesturer.as_ref(), free(23)) {
                moves_by = waits(moves.clock, now.stood().clock(), Gesture::MOVES_LENGTH, 40.0);
            }
        } else {
            if let Some(gesture) = body.gesture.filter(|gesture| Strolled::can(gesture.which)) {
                if was.is_some() && let Some((_, moves)) = body.gesturer.as_ref() {
                    moves_by = ahead(moves.clock, gesture.clock(), Gesture::MOVES_LENGTH);
                }
                if free(26) {
                    ends_by = waits(ends.clock, Strolled::off_waits(gesture), Strolled::ENDS_LENGTH, 120.0);
                }
            }
            if let (Some(which), true) = (aimed, free(24)) {
                ties_by = waits(ties.clock, Strolled::ties(which, false), Strolled::TIES_LENGTH, 120.0);
            }
        }
    }
    let stroll = body.stroll;
    super::GESTURES.store(body.gesturer.is_some(), Ordering::Release);
    super::GESTURE_STROLLER.store(body.stroller.is_some(), Ordering::Release);
    super::GESTURE_STROLLS.store(stroll.is_some(), Ordering::Release);
    super::GESTURE_CARRIES.store(stroll.is_some_and(|stroll| stroll.carries()), Ordering::Release);
    // Held still: at a gesture standing, or stopping with one past walking again.
    let stopping = stroll.is_some_and(|stroll| matches!(stroll.now, Strolling::Stopping { .. }) && stroll.again().is_none());
    super::GESTURE_BUSY.store(body.gesture.is_some() || stopping, Ordering::Release);
    super::SEATED.store(body.gesture.is_some_and(|gesture| gesture.rests()), Ordering::Release);
    super::GESTURE_WALKS.store(
        body.stroller.is_some() && body.gesture.is_some_and(|gesture| Strolled::can(gesture.which)),
        Ordering::Release,
    );
    if let (Some((goer, timing)), Some(idle)) = (body.goer.as_ref(), idle) {
        let to = if running && body.running.is_some() { Pace::Run } else { Pace::Walk };
        if let Some(go) = body.go.as_mut() {
            go.go_on(seconds);
            go_by = if turned { (go.clock() - goer.clock).rem_euclid(Go::LENGTH) } else { seconds };
            if go.done() {
                resume = Some(go.phase(*timing, if go.to == Pace::Run { run_cycle } else { walk_cycle }));
                body.pace = Some(go.to);
                body.go = None;
            } else if go.stood() {
                if let Some(standing) = body.standing.as_ref() {
                    stand_by = Some((go.standing(idle) - standing.clock).rem_euclid(idle));
                }
                body.go = None;
            }
        } else if free && moving && body.put.is_none() && body.pace.is_none() && body.stroll.is_none() {
            // Walking again in the middle of a stop: the walk from where its legs are.
            let again = stopping_was.zip(body.settling.as_ref()).and_then(|(was, (_, settle))| {
                walk_again(was.piece, was.at - settle.start(was.piece))
            });
            if again.is_some() {
                resume = again;
                body.pace = Some(Pace::Walk);
            } else {
                body.go = match (body.shown, body.standing.as_ref()) {
                    (Some(0), Some(standing)) => Some(Go::begin(standing.clock, idle, to)),
                    (Some(7 | 9 | 16 | 17), _) => Some(Go::begin(0.0, idle, to)),
                    _ => None,
                };
                if let Some(go) = body.go {
                    go_by = (go.clock() - goer.clock).rem_euclid(Go::LENGTH);
                }
            }
        }
    }
    // Which one is in use: jumping (standing or on the move), crouching, running, walking, or standing (walking if
    // there's no standing one, its animation stopped).
    let role: usize = if let Some(leap) = jumping {
        if leap { 4 } else { 3 }
    } else if worked {
        13
    } else if crouched {
        crouch_role.unwrap_or(5)
    } else if let Some(crank) = body.crank {
        if matches!(crank, Crank::Turning { .. }) { 21 } else { 20 }
    } else if let Some(stroll) = body.stroll {
        match stroll.now {
            Strolling::Raising { .. } | Strolling::Lowering { .. } => 24,
            Strolling::With { .. } => 25,
            Strolling::Setting { .. } | Strolling::Stopping { .. } => 26,
        }
    } else if let Some(gesture) = body.gesture {
        if gesture.in_ways() { 22 } else { 23 }
    } else if let Some(take) = body.take {
        if take.has_it() { 19 } else { 18 }
    } else if texting {
        7
    } else if walking_with_phone {
        8
    } else if body.go.is_some() {
        15
    } else if let Some(put) = body.put {
        if put.pocketed() { 17 } else { 16 }
    } else if settling_now {
        9
    } else if stopped {
        6
    } else if moving && running && body.running.is_some() {
        2
    } else if (moving || body.standing.is_none()) && body.walking.is_some() {
        1
    } else {
        0
    };
    // The gait on the move, and changing it (`Shift`): the piece from where the one left is, to its end; then the next.
    let wanted = match role {
        1 if moving => Some(Pace::Walk),
        2 => Some(Pace::Run),
        11 => Some(Pace::Low),
        _ => None,
    };
    let cycle_of = |pace| if pace == Pace::Run { run_cycle } else { walk_cycle };
    let mut shift_by = 0.0;
    // Those waiting are sent on only once nothing of them is on screen (owner 2026-12-22: "it blinks again, as if it
    // changed animation": the way just played was sent off to its waiting place while still drawn over the next one).
    let unseen = out_of_sight(body.shown, DRAWN_BEFORE.load(Ordering::Acquire) != 0);
    match (wanted, body.pace, body.shifter.as_ref()) {
        (Some(wanted), Some(pace), Some((shifter, shift))) => {
            if let Some(now) = body.shift.as_mut() {
                now.at += seconds;
                shift_by = seconds;
                if now.at >= Shift::PIECE {
                    body.pace = Some(now.to);
                }
            } else if wanted != pace {
                let (clock, offset) = match pace {
                    Pace::Run => (body.running.as_ref().map(|run| run.clock), body.run_phase),
                    _ => (body.walking.as_ref().map(|walk| walk.clock), 0.0),
                };
                let cycle = cycle_of(pace);
                // From where the gait left would be now, this frame's time gone (or where it's just been come into).
                body.shift = clock
                    .map(|clock| resume.map_or((clock + seconds) / cycle, |phase| phase + offset))
                    .and_then(|fraction| shift.begin(pace, wanted, fraction, cycle, offset))
                    .map(|new| Shifting { started: true, ..new });
                match body.shift {
                    Some(new) => shift_by = (new.start + new.at - shifter.clock).rem_euclid(shift.length()),
                    None => body.pace = Some(wanted),
                }
            } else if unseen {
                // Waiting where the next one would begin, brought there a little each frame.
                shift_by = toward(shifter.clock, shift.waits(pace), shift.length());
            }
        }
        _ => {
            body.pace = wanted;
            body.shift = None;
        }
    }
    // Walking's cycle through the change (its last frame included: the gait come to goes on from there).
    let shift_phase = body.shift.map(|now| now.phase(cycle_of(now.from), cycle_of(now.to)));
    if body.shift.is_some_and(|now| now.at >= Shift::PIECE) {
        body.shift = None;
        shift_by = 0.0;
    }
    let role = match (body.shift, body.pace) {
        (Some(_), _) => 14,
        // Changed: the gait come to, whatever is asked now (another change begins next frame).
        (None, Some(Pace::Walk)) if wanted.is_some() && body.walking.is_some() => 1,
        (None, Some(Pace::Run)) if wanted.is_some() && body.running.is_some() => 2,
        (None, Some(Pace::Low)) if wanted.is_some() && body.crouch_walking.is_some() => 11,
        _ => role,
    };
    // The nozzle in the hand: over all but a jump, the knee, the hands at work and the crank.
    // (The basket gives way to a gesture and the phone too.)
    let holds = (super::refuel::in_hand() && !body.holds_basket && !matches!(role, 3..=5 | 10..=13 | 20 | 21)
        || super::room::basket_in_hand() && body.holds_basket && matches!(role, 0..=2 | 6 | 9 | 14 | 15))
        && body.holding.as_ref().is_some_and(|(_, _, frames)| *frames >= 2);
    let role = if LYING.load(Ordering::Acquire) && body.lying.is_some() {
        29
    } else {
        match holds {
            true if moving => HOLDING_WALKING,
            true => HOLDING,
            false => role,
        }
    };
    body.was_running = match (body.shift, body.pace) {
        // In a jump, as it was before it.
        _ if jumping.is_some() => body.was_running,
        (Some(now), _) => now.nearer(Pace::Run),
        (None, pace) => pace == Some(Pace::Run),
    };
    // Its way into standing waits too, before the pieces of the gait it goes at.
    if !settling_now
        && unseen
        && let (Some((settler, settle)), Some(pace)) = (body.settling.as_ref(), body.pace)
    {
        let piece = if pace == Pace::Run && settle.runs() { settle.per_gait } else { 0 };
        settle_by = toward(settler.clock, settle.start(piece) - settle.lead, settle.length());
    }
    // Setting off and putting the phone away wait near where they would begin, too.
    if unseen {
        if let (None, Some((goer, _)), Some(idle)) = (body.go, body.goer.as_ref(), idle) {
            let clock = body.standing.as_ref().filter(|_| role == 0).map_or(0.0, |standing| standing.clock);
            go_by = toward(goer.clock, Go::waits(clock, idle), Go::LENGTH);
        }
        if let (None, Some((take, raise)), Some(idle)) = (body.take, body.taker.as_ref(), idle) {
            let next = match (role, body.standing.as_ref(), body.walking.as_ref()) {
                (0, Some(standing), _) => Some(Taking::standing(standing.clock, idle)),
                (1, _, Some(walker)) => Some(Taking::walking(walker.clock / walk_cycle, walk_cycle)),
                _ => None,
            };
            if let Some((take_at, raise_at)) = next.map(|taking| taking.waits()) {
                take_by = toward(take.clock, take_at, Taking::TAKE_LENGTH);
                raise_by = toward(raise.clock, raise_at, Taking::RAISE_LENGTH);
            }
        }
        if let (None, 0, Some((reach, ..)), Some(standing), Some(idle)) =
            (body.crank, role, body.cranker.as_ref(), body.standing.as_ref(), idle)
        {
            crank_by = toward(reach.clock, Crank::waits(standing.clock, idle), Crank::LENGTH);
        }
        if let (None, Some((into, out))) = (body.put, body.putter.as_ref()) {
            let next = match (body.text, body.txwalking.as_ref()) {
                (_, Some(walker)) if walking_with_phone => Some(Putting::strolling(walker.clock)),
                (Some((at, _)), _) if texting => Some(Putting::standing(at)),
                _ => None,
            };
            if let Some((into_at, out_at)) = next.map(|put| put.waits()) {
                in_by = toward(into.clock, into_at, Putting::IN_LENGTH);
                out_by = toward(out.clock, out_at, Putting::OUT_LENGTH);
            }
        }
    }
    // Walking's cycle where these have it (standing, where setting off begins: no step heard getting there).
    let kept_phase = shift_phase.or(resume).or_else(|| {
        if let (Some(stroll), Some((_, timing))) = (body.stroll, body.goer.as_ref())
            && let Some(phase) = stroll.phase(*timing)
        {
            return Some(phase);
        }
        if let Some(take) = body.take {
            return take.walking.then(|| take.phase(walk_cycle));
        }
        let (_, timing) = body.goer.as_ref()?;
        match (body.go, body.put) {
            (Some(go), _) => Some(go.phase(*timing, cycle_of(go.to))),
            (_, Some(put)) => put.walking.then(|| put.phase(walk_cycle)),
            _ => (role == 0 && body.shown == Some(0) && unseen).then_some(timing.walk.min(timing.run)),
        }
    });
    // Walking crouched in step with walking, for a person whose walks blend (`agachar_v3.py`: the same steps).
    let low_in_step = body.shifter.as_ref().is_some_and(|(_, shift)| shift.ways == 4);
    // SAFETY: as `place_one` (the caller's contract).
    unsafe {
        let standing = body.standing.as_mut().map(|standing| {
            place_one(game, standing, placement, stand_by.unwrap_or(seconds));
            standing.instance(game)
        });
        let still = if standing.is_none() && !moving { 0.0 } else { seconds };
        // Walking and running in step (owner 2026-12-06, "more natural"; `TRANSICOES.md` §8): the one drawn goes on,
        // the other is kept at the same point of the stride, the same foot (`run_phase`), so switching between them
        // the legs go on as they were, not from wherever the other's own clock was.
        let (mut walk_by, mut run_by) = (still, seconds);
        if let (Some(walker), Some(runner), Some(run_gait)) =
            (body.walking.as_ref(), body.running.as_ref(), body.gaits.1)
        {
            if let Some(phase) = kept_phase {
                walk_by = to_phase(walker.clock, walk_cycle, phase);
                run_by = to_phase(runner.clock, run_gait.cycle, phase + body.run_phase);
            } else if let (11, true, Some((low, ..))) = (role, low_in_step, body.crouch_walking.as_ref()) {
                let at = (low.clock + cwalk_by) / walk_cycle;
                walk_by = to_phase(walker.clock, walk_cycle, at);
                run_by = to_phase(runner.clock, run_gait.cycle, at + body.run_phase);
            } else if role == 2 {
                let at = (runner.clock + seconds).rem_euclid(run_gait.cycle) / run_gait.cycle;
                walk_by = to_phase(walker.clock, walk_cycle, at - body.run_phase);
            } else {
                let at = (walker.clock + still).rem_euclid(walk_cycle) / walk_cycle;
                run_by = to_phase(runner.clock, run_gait.cycle, at + body.run_phase);
            }
        }
        if low_in_step
            && (shift_phase.is_some() || matches!(role, 1 | 2))
            && let (Some((low, ..)), Some(walker)) = (body.crouch_walking.as_ref(), body.walking.as_ref())
        {
            cwalk_by = to_phase(low.clock, walk_cycle, (walker.clock + walk_by) / walk_cycle);
        }
        // Walking with the nozzle, in step with walking.
        let walk_at = body.walking.as_ref().map_or(0.0, |walker| (walker.clock + walk_by) / walk_cycle);
        let (mut hold, mut hold_walk) = (None, None);
        if let Some((holder, walker, frames)) = body.holding.as_mut() {
            place_one(game, holder, placement, 0.0);
            place_one(game, walker, placement, to_phase(walker.clock, walk_cycle, walk_at));
            *frames = frames.saturating_add(1);
            (hold, hold_walk) = (Some(holder.instance(game)), Some(walker.instance(game)));
        }
        let walking = body.walking.as_mut().map(|walking| {
            place_one(game, walking, placement, walk_by);
            walking.instance(game)
        });
        let run = body.running.as_mut().map(|run| {
            place_one(game, run, placement, run_by);
            run.instance(game)
        });
        // Only the jump playing goes on; the other stays where it is.
        let jump = body.jumping.as_mut().map(|(jumper, _)| {
            place_one(game, jumper, placement, if jumping == Some(false) { jump_by } else { 0.0 });
            jumper.instance(game)
        });
        let leap = body.leaping.as_mut().map(|(leaper, _)| {
            place_one(game, leaper, placement, if jumping == Some(true) { jump_by } else { 0.0 });
            leaper.instance(game)
        });
        let crouch = body.crouching.as_mut().map(|(croucher, _)| {
            place_one(game, croucher, placement, crouch_by);
            croucher.instance(game)
        });
        let work = body.working.as_mut().map(|worker| {
            place_one(game, worker, placement, work_by);
            worker.instance(game)
        });
        let stop = body.stopping.as_mut().map(|(stopper, ..)| {
            place_one(game, stopper, placement, stop_by);
            stopper.instance(game)
        });
        let text = body.texting.as_mut().map(|(texter, ..)| {
            place_one(game, texter, placement, text_by);
            texter.instance(game)
        });
        let txwalk = body.txwalking.as_mut().map(|walker| {
            place_one(game, walker, placement, stroll_by);
            walker.instance(game)
        });
        // The ways into standing: only the one playing goes on.
        let settle = body.settling.as_mut().map(|(settler, _)| {
            place_one(game, settler, placement, settle_by);
            settler.instance(game)
        });
        let shift = body.shifter.as_mut().map(|(shifter, _)| {
            place_one(game, shifter, placement, shift_by);
            shifter.instance(game)
        });
        let go = body.goer.as_mut().map(|(goer, _)| {
            place_one(game, goer, placement, go_by);
            goer.instance(game)
        });
        let (mut putin, mut putout) = (None, None);
        if let Some((into, out)) = body.putter.as_mut() {
            place_one(game, into, placement, in_by);
            place_one(game, out, placement, out_by);
            (putin, putout) = (Some(into.instance(game)), Some(out.instance(game)));
        }
        let (mut take, mut raise) = (None, None);
        if let Some((taker, raiser)) = body.taker.as_mut() {
            place_one(game, taker, placement, take_by);
            place_one(game, raiser, placement, raise_by);
            (take, raise) = (Some(taker.instance(game)), Some(raiser.instance(game)));
        }
        let (mut crank, mut crank_turn) = (None, None);
        if let Some((reach, up, down)) = body.cranker.as_mut() {
            place_one(game, reach, placement, crank_by);
            place_one(game, up, placement, if crank_up { turn_by } else { 0.0 });
            place_one(game, down, placement, if crank_up { 0.0 } else { turn_by });
            crank = Some(reach.instance(game));
            crank_turn = Some(if crank_up { up.instance(game) } else { down.instance(game) });
        }
        let (mut gesture_way, mut gesture) = (None, None);
        if let Some((ways, moves)) = body.gesturer.as_mut() {
            place_one(game, ways, placement, ways_by);
            place_one(game, moves, placement, moves_by);
            (gesture_way, gesture) = (Some(ways.instance(game)), Some(moves.instance(game)));
        }
        let (mut ties, mut with, mut ends) = (None, None, None);
        if let Some((tie, along, end)) = body.stroller.as_mut() {
            place_one(game, tie, placement, ties_by);
            place_one(game, along, placement, with_by);
            place_one(game, end, placement, ends_by);
            (ties, with, ends) = (Some(tie.instance(game)), Some(along.instance(game)), Some(end.instance(game)));
        }
        // Walking crouched: its three people, each going on only as it plays.
        let (mut cwalk, mut cstart, mut csettle) = (None, None, None);
        if let Some((walker, starter, settler, _)) = body.crouch_walking.as_mut() {
            place_one(game, walker, placement, cwalk_by);
            place_one(game, starter, placement, cstart_by);
            place_one(game, settler, placement, csettle_by);
            (cwalk, cstart, csettle) =
                (Some(walker.instance(game)), Some(starter.instance(game)), Some(settler.instance(game)));
        }
        // The twins (never drawn, the log only: `probe::Twins`), let go once done.
        let mut twins_done = false;
        if let Some((a, b, twins)) = body.twins.as_mut() {
            match twins.next() {
                super::probe::TwinStep::Same => {
                    place_one(game, a, placement, seconds);
                    place_one(game, b, placement, seconds);
                    twins.after();
                }
                super::probe::TwinStep::Big => {
                    for _ in 0..60 {
                        place_one(game, a, placement, super::probe::BIG / 60.0);
                    }
                    place_whole(game, b, placement, super::probe::BIG);
                    twins.after();
                }
                super::probe::TwinStep::Done => twins_done = true,
            }
        }
        if twins_done && let Some((a, b, _)) = body.twins.take() {
            hide_one(game, a);
            hide_one(game, b);
        }
        let lying = body.lying.as_mut().map(|person| {
            place_one(game, person, placement, if role == 29 { seconds } else { 0.0 });
            person.instance(game)
        });
        let all = [
            standing, walking, run, jump, leap, crouch, stop, text, txwalk, settle, cstart, cwalk, csettle, work, shift, go,
            putin, putout, take, raise, crank, crank_turn, gesture_way, gesture, ties,
            with, ends, hold, hold_walk, lying,
        ];
        DRAWN.store(all[role].unwrap_or(0), Ordering::Release);
        // Each switch of the person shown, in the log. One a stop (the owner's test, 2026-11-05): the blink is the
        // switch itself, the one switched to drawn wrong its first frame. So the one switched from is drawn too for
        // `OVERLAP` frames, over it.
        if body.shown != Some(role) {
            if let Some(was) = body.shown {
                DRAWN_BEFORE.store(all[was].unwrap_or(0), Ordering::Release);
                body.overlap = OVERLAP;
            }
            body.shown = Some(role);
            log!(
                "character: shown {}",
                [
                    "standing",
                    "walking",
                    "running",
                    "jumping",
                    "leaping",
                    "crouching",
                    "stopping",
                    "with the phone",
                    "walking with the phone",
                    "settling",
                    "starting to walk crouched",
                    "walking crouched",
                    "stopping crouched",
                    "working with the hands",
                    "changing pace",
                    "setting off",
                    "putting the phone away",
                    "out of the pocket",
                    "reaching for the phone",
                    "taking the phone out",
                    "reaching for the crank",
                    "cranking",
                    "coming to a gesture, or back",
                    "a gesture",
                    "raising a gesture walking, or lowering it",
                    "walking with a gesture",
                    "setting off with a gesture, or stopping",
                    "standing with the nozzle",
                    "walking with the nozzle",
                    "lying on the bed"
                ][role]
            );
        } else if body.overlap > 0 {
            body.overlap -= 1;
        } else {
            DRAWN_BEFORE.store(0, Ordering::Release);
        }
    }
}

/// Whether the ways between animations (into standing, `Settle`; between gaits, `Shift`; `Go`, `Putting`) are off the screen, free to be
/// sent on to where they wait: neither the one shown last (it's drawn over the next for `OVERLAP` frames from this one),
/// nor anyone still drawn over (`before`).
fn out_of_sight(shown: Option<usize>, before: bool) -> bool {
    !before && !matches!(shown, Some(9 | 14..=26))
}

/// How far ahead `to` is of `clock` in an animation of `length` (seconds): nothing if it's there, or a hair past it.
pub(super) fn ahead(clock: f32, to: f32, length: f32) -> f32 {
    let left = (to - clock).rem_euclid(length);
    if left > length - 0.01 { 0.0 } else { left }
}

/// How far to send on an animation waiting at `clock` (seconds, of `length`) toward `to`: all the way in some frames, a
/// few of its own frames in each (`STEP`).
fn toward(clock: f32, to: f32, length: f32) -> f32 {
    let left = (to - clock).rem_euclid(length);
    // There, or a hair past it.
    if left > length - 0.01 { 0.0 } else { left.min(40.0 * STEP) }
}

/// Puts one person at `placement` and updates it.
///
/// # Safety
/// On the game's main thread, `person` as `show_one` made it.
unsafe fn place_one(game: &Game, person: &mut Person, placement: &Placement, seconds: f32) {
    // SAFETY: as `place_whole`.
    unsafe { place_in_steps(game, person, placement, seconds, STEP) }
}

/// The most an animation is updated by at once (seconds): a longer update (an animation sent on to a frame of its
/// own: a jump's start, a way into standing, standing's first frame) goes in steps of it, as many as it takes, in
/// the same frame. Sent whole, the game took only part of it (owner 2026-11-06: the standing jump's animation
/// started from its first frame, not its 15th, the body up "stiff" before she bent; a step more stopping;
/// `docs/personagem/TRANSICOES.md` 7.12). A frame's own update (1/60, 1/30 s) goes whole, as ever.
pub(super) const STEP: f32 = 1.0 / 30.0;

/// [`place_one`] with no steps: the update whole, however long (the twins' test of it, `probe::Twins`).
///
/// # Safety
/// As `place_one`.
unsafe fn place_whole(game: &Game, person: &mut Person, placement: &Placement, seconds: f32) {
    // SAFETY: as `place_in_steps` (the caller's contract).
    unsafe { place_in_steps(game, person, placement, seconds, f32::INFINITY) }
}

/// In a mover instance: its flags (`STARTED`: its animation begun, its model ready) and its random numbers' four words.
const FLAGS: usize = 0x158;
const STARTED: u8 = 8;
const RANDOM: usize = 0x15c;
/// Where the update reads them (from its start), as this game does: `test byte [rcx+158h], 8`; `mov eax, [rsi+15ch]`.
const STARTED_CHECK: (usize, [u8; 7]) = (0x43, [0xf6, 0x81, 0x58, 0x01, 0x00, 0x00, 0x08]);
const RANDOM_READ: (usize, [u8; 6]) = (0x12b, [0x8b, 0x86, 0x5c, 0x01, 0x00, 0x00]);

/// Begins `instance`'s animation at its first frame, if it hasn't begun; whether it has now. The game's first update
/// with the model ready sends the animation on by a random time, up to 60 s (so its bus passengers don't move as one),
/// and the plugin counted from 0: a way into standing sent to its piece played another, by luck a near one (owner
/// 2026-12-22: "it stops, but not smooth as it was"; `docs/personagem/TRANSICOES.md` §15). Its random numbers are 0
/// for that update (its generator gives 0 from zeros), and put back after.
///
/// # Safety
/// On the game's main thread, `instance` a mover instance alive, `update` its own (checked: `Game::random_start`).
unsafe fn start_at_zero(update: Update, instance: usize) -> bool {
    // SAFETY: fields of the instance (the caller's contract), used by the game on this thread only.
    unsafe {
        let started = || ((instance + FLAGS) as *const u8).read_volatile() & STARTED != 0;
        if started() {
            return true;
        }
        let random = (instance + RANDOM) as *mut [u32; 4];
        let kept = random.read_unaligned();
        random.write_unaligned([0; 4]);
        update(instance as *mut u8, 0.0);
        random.write_unaligned(kept);
        started()
    }
}

/// # Safety
/// As `place_one`.
unsafe fn place_in_steps(game: &Game, person: &mut Person, placement: &Placement, seconds: f32, step: f32) {
    // SAFETY: the owner's node, moved by the game's own set_world (its children, the person, follow); then the
    // instance's own update, as every owner of movers calls it each frame.
    unsafe {
        (game.set_world)(person.at().add(game.node), placement);
        if let Some(instance) = read::<usize>(person.at() as usize + game.instance).filter(|&i| i != 0) {
            if game.random_start && !start_at_zero(game.update, instance) {
                // Not ready yet: the game played nothing, nor does the clock.
                return;
            }
            let mut left = seconds;
            while left > step {
                (game.update)(instance as *mut u8, step);
                left -= step;
            }
            (game.update)(instance as *mut u8, left);
            person.clock += seconds;
            // Where the game keeps its time, and whether it takes a long update whole (the log only: `probe`).
            if let Some(probe) = person.probe.as_mut() {
                match probe.sample(seconds, person.clock) {
                    super::probe::Next::More => {}
                    super::probe::Next::Big => {
                        (game.update)(instance as *mut u8, super::probe::BIG);
                        person.clock += super::probe::BIG;
                        probe.after_big();
                        person.probe = None;
                    }
                    super::probe::Next::Done => person.probe = None,
                }
            }
        }
    }
}

/// Makes a thing of the player's (a `mover_model` by its unit name, `mover.…`) at `placement`, drawn with the
/// person: the flashlight.
///
/// # Safety
/// As `show`.
pub(super) unsafe fn show_thing(game: &Game, placement: &Placement, name: &str) -> Result<Person, &'static str> {
    // SAFETY: as `show_one` (the caller's contract).
    unsafe {
        let mut thing = show_one(game, placement, &[format!("{name}\0").into_bytes()])?;
        DRAWN_TOO.store(thing.instance(game), Ordering::Release);
        Ok(thing)
    }
}

/// Puts the thing at `placement` (its own update, no time).
///
/// # Safety
/// As `place`, `thing` as `show_thing` made it.
pub(super) unsafe fn place_thing(game: &Game, thing: &mut Person, placement: &Placement) {
    // SAFETY: as `place_one` (the caller's contract).
    unsafe {
        place_one(game, thing, placement, 0.0);
        DRAWN_TOO.store(thing.instance(game), Ordering::Release);
    }
}

/// Lets the thing go.
///
/// # Safety
/// As `hide`, `thing` as `show_thing` made it.
pub(super) unsafe fn hide_thing(game: &Game, thing: Person) {
    DRAWN_TOO.store(0, Ordering::Release);
    // SAFETY: as `hide_one` (the caller's contract).
    unsafe { hide_one(game, thing) };
}

/// The beach chair of `slot` (another player's, or [`OWN_CHAIR`]) this frame: made at `at` the first time, kept there after;
/// let go with no `at`. Whether it's as asked.
///
/// # Safety
/// On the game's main thread, `chair` as an earlier call left it.
pub(super) unsafe fn chair_at(game: &Game, slot: usize, chair: &mut Option<Person>, at: Option<&Placement>) -> bool {
    static MISSING: AtomicBool = AtomicBool::new(false);
    // SAFETY: the caller's contract.
    unsafe { thing_at(game, &DRAWN_CHAIR[slot], (CHAIR, &MISSING), chair, at) }
}

/// The pump's nozzle of the player in `slot`, the same way.
///
/// # Safety
/// As [`chair_at`].
pub(super) unsafe fn nozzle_at(game: &Game, slot: usize, nozzle: &mut Option<Person>, at: Option<&Placement>) -> bool {
    static MISSING: AtomicBool = AtomicBool::new(false);
    // SAFETY: the caller's contract.
    unsafe { thing_at(game, &DRAWN_NOZZLE[slot], (super::NOZZLE, &MISSING), nozzle, at) }
}

/// Whether the game has a thing's model read (its first update done): drawn from then on.
pub(super) fn ready(game: &Game, one: &mut Person) -> bool {
    let instance = one.instance(game);
    // SAFETY: a read guarded, of an instance alive.
    instance != 0 && unsafe { read::<u8>(instance + FLAGS) }.is_some_and(|flags| flags & STARTED != 0)
}

/// The convenience store's clerk ([`show_other`], beside the freight's own): the last of the room's drawn.
///
/// # Safety
/// As `show`.
pub(super) unsafe fn show_clerk(game: &Game, placement: &Placement, names: &[&str]) -> Result<Person, &'static str> {
    let models: Vec<Vec<u8>> = names.iter().map(|name| unit_name(name)).collect();
    // SAFETY: as `show_one` (the caller's contract).
    unsafe {
        let mut clerk = show_one(game, placement, &models)?;
        clerk.probe = None;
        DRAWN_ROOM[ROOM_PARTS].store(clerk.instance(game), Ordering::Release);
        Ok(clerk)
    }
}

/// Puts them at `placement`, their animation `seconds` on.
///
/// # Safety
/// As `place`, `clerk` as `show_clerk` made them.
pub(super) unsafe fn place_clerk(game: &Game, clerk: &mut Person, placement: &Placement, seconds: f32) {
    // SAFETY: as `place_one` (the caller's contract).
    unsafe {
        place_one(game, clerk, placement, seconds);
        DRAWN_ROOM[ROOM_PARTS].store(clerk.instance(game), Ordering::Release);
    }
}

/// Lets them go.
///
/// # Safety
/// As `hide`, `clerk` as `show_clerk` made them.
pub(super) unsafe fn hide_clerk(game: &Game, clerk: Person) {
    DRAWN_ROOM[ROOM_PARTS].store(0, Ordering::Release);
    // SAFETY: as `hide_one` (the caller's contract).
    unsafe { hide_one(game, clerk) };
}

/// The convenience store's room, its part `which`, the same way.
///
/// # Safety
/// As [`chair_at`].
pub(super) unsafe fn room_at(game: &Game, which: usize, part: &mut Option<Person>, at: Option<&Placement>) -> bool {
    static MISSING: [AtomicBool; ROOM_PARTS] = [const { AtomicBool::new(false) }; ROOM_PARTS];
    // SAFETY: the caller's contract.
    unsafe { thing_at(game, &DRAWN_ROOM[which], (westplay_shared::shop_room::MOVERS[which], &MISSING[which]), part, at) }
}

/// The hotel's part `which`, the same way, in the shop's places: one is never in both.
///
/// # Safety
/// As [`chair_at`].
pub(super) unsafe fn hotel_at(game: &Game, which: usize, part: &mut Option<Person>, at: Option<&Placement>) -> bool {
    const PARTS: usize = westplay_shared::hotel_room::MOVERS.len();
    const { assert!(PARTS <= ROOM_PARTS) };
    static MISSING: [AtomicBool; PARTS] = [const { AtomicBool::new(false) }; PARTS];
    // SAFETY: the caller's contract.
    unsafe { thing_at(game, &DRAWN_ROOM[which], (westplay_shared::hotel_room::MOVERS[which], &MISSING[which]), part, at) }
}

/// Some of the shop's things, `count` of `item` together (`shop_room::run`), in the place `slot` of those drawn.
///
/// # Safety
/// As [`chair_at`]; `some` the same thing as in the call before, or none.
pub(super) unsafe fn goods_at(game: &Game, slot: usize, (item, count): (usize, u32), some: &mut Option<Person>, at: Option<&Placement>) -> bool {
    const ITEMS: usize = westplay_shared::needs::HAD_ITEMS.len();
    static MISSING: [AtomicBool; ITEMS * 11] = [const { AtomicBool::new(false) }; ITEMS * 11];
    let missing = &MISSING[item * 11 + count.min(10) as usize];
    // SAFETY: the caller's contract.
    unsafe { thing_at(game, &DRAWN_GOODS[slot], (&westplay_shared::shop_room::run(item, count), missing), some, at) }
}

/// The clerk passing things over the scanner: made not drawn, drawn as `shown`, their animation `seconds` on.
///
/// # Safety
/// As `place`, `clerk` as [`make_scanner`] made them.
pub(super) unsafe fn place_scanner(game: &Game, clerk: &mut Person, placement: &Placement, seconds: f32, shown: bool) {
    // SAFETY: as `place_one` (the caller's contract).
    unsafe { place_one(game, clerk, placement, seconds) };
    DRAWN_SCANNER.store(if shown { clerk.instance(game) } else { 0 }, Ordering::Release);
    if shown {
        DRAWN_ROOM[ROOM_PARTS].store(0, Ordering::Release);
    }
}

/// # Safety
/// As `show`.
pub(super) unsafe fn make_scanner(game: &Game, placement: &Placement) -> Result<Person, &'static str> {
    // SAFETY: as `show_one` (the caller's contract).
    let mut clerk = unsafe { show_one(game, placement, &[unit_name("wm_scan")]) }?;
    clerk.probe = None;
    Ok(clerk)
}

/// # Safety
/// As `hide`, `clerk` as [`make_scanner`] made them.
pub(super) unsafe fn hide_scanner(game: &Game, clerk: Person) {
    DRAWN_SCANNER.store(0, Ordering::Release);
    // SAFETY: as `hide_one` (the caller's contract).
    unsafe { hide_one(game, clerk) };
}

/// What's seen through its windows, its half `which`, a station's by day or by night (`mover`: `shop_room::outside`), and the
/// basket, the same way.
///
/// # Safety
/// As [`chair_at`].
pub(super) unsafe fn outside_at(game: &Game, which: usize, mover: usize, part: &mut Option<Person>, at: Option<&Placement>) -> bool {
    static MISSING: [AtomicBool; 16] = [const { AtomicBool::new(false) }; 16];
    // SAFETY: the caller's contract.
    unsafe { thing_at(game, &DRAWN_OUTSIDE[which], (&westplay_shared::shop_room::outside(mover), &MISSING[mover]), part, at) }
}

/// # Safety
/// As [`chair_at`].
pub(super) unsafe fn basket_at(game: &Game, basket: &mut Option<Person>, at: Option<&Placement>) -> bool {
    static MISSING: AtomicBool = AtomicBool::new(false);
    // SAFETY: the caller's contract.
    unsafe { thing_at(game, &DRAWN_OUTSIDE[OUTSIDES], (westplay_shared::shop_room::BASKET, &MISSING), basket, at) }
}

/// # Safety
/// As [`chair_at`].
unsafe fn thing_at(
    game: &Game,
    drawn: &AtomicUsize,
    (name, missing): (&str, &AtomicBool),
    chair: &mut Option<Person>,
    at: Option<&Placement>,
) -> bool {
    // SAFETY: as `show_one`, `place_one` and `hide_one` (the caller's contract).
    unsafe {
        let Some(at) = at else {
            drawn.store(0, Ordering::Release);
            if let Some(chair) = chair.take() {
                hide_one(game, chair);
            }
            return true;
        };
        match chair {
            Some(chair) => place_one(game, chair, at, 0.0),
            None if missing.load(Ordering::Relaxed) => return false,
            None => match show_one(game, at, &[format!("{name}\0").into_bytes()]) {
                // (Updated at once: its model read before, it's drawn this very frame.)
                Ok(mut made) => {
                    place_one(game, &mut made, at, 0.0);
                    *chair = Some(made);
                }
                Err(why) => {
                    log!("character: no {name} (WestPlay's mod): {why}");
                    missing.store(true, Ordering::Relaxed);
                    return false;
                }
            },
        }
        drawn.store(chair.as_mut().map_or(0, |chair| chair.instance(game)), Ordering::Release);
    }
    true
}

/// Makes someone else at `placement` (the clerk by the trailer), the first of `names` the game has (movers'
/// names: `wc_idle`, `m_idle01`), drawn whether the player is on foot or not.
///
/// # Safety
/// As `show`.
pub(super) unsafe fn show_other(game: &Game, placement: &Placement, names: &[&str]) -> Result<Person, &'static str> {
    let models: Vec<Vec<u8>> = names.iter().map(|name| unit_name(name)).collect();
    // SAFETY: as `show_one` (the caller's contract).
    unsafe {
        let mut other = show_one(game, placement, &models)?;
        // Nothing of theirs is measured (`probe` is the player's standing and running).
        other.probe = None;
        DRAWN_OTHER.store(other.instance(game), Ordering::Release);
        Ok(other)
    }
}

/// Puts them at `placement`, their animation `seconds` on.
///
/// # Safety
/// As `place`, `other` as `show_other` made them.
pub(super) unsafe fn place_other(game: &Game, other: &mut Person, placement: &Placement, seconds: f32) {
    // SAFETY: as `place_one` (the caller's contract).
    unsafe {
        place_one(game, other, placement, seconds);
        DRAWN_OTHER.store(other.instance(game), Ordering::Release);
    }
}

/// Lets them go.
///
/// # Safety
/// As `hide`, `other` as `show_other` made them.
pub(super) unsafe fn hide_other(game: &Game, other: Person) {
    DRAWN_OTHER.store(0, Ordering::Release);
    // SAFETY: as `hide_one` (the caller's contract).
    unsafe { hide_one(game, other) };
}

/// Makes one of another player's people (the Convoy's multiplayer: `remote`, walking or standing) at
/// `placement`, the first of `names` the game has; drawn once [`draw_remote`] says so.
///
/// # Safety
/// As `show`.
pub(super) unsafe fn show_remote(
    game: &Game,
    placement: &Placement,
    names: &[&str],
    outfit: u32,
) -> Result<Person, &'static str> {
    let models: Vec<Vec<u8>> = names.iter().map(|name| unit_name(name)).collect();
    WEARS.store(outfit, Ordering::Relaxed);
    // SAFETY: as `show_one` (the caller's contract).
    let made = unsafe { show_one(game, placement, &models) };
    WEARS.store(worn(), Ordering::Relaxed);
    // SAFETY: as above.
    unsafe {
        let mut other = made?;
        other.probe = None;
        Ok(other)
    }
}

/// Puts them at `placement`, their animation `seconds` on.
///
/// # Safety
/// As `place`, `other` as `show_remote` made them.
pub(super) unsafe fn place_remote(game: &Game, other: &mut Person, placement: &Placement, seconds: f32) {
    // SAFETY: as `place_one` (the caller's contract).
    unsafe { place_one(game, other, placement, seconds) };
}

/// How far `other`'s animation has played (seconds).
pub(super) fn clock_of(other: &Person) -> f32 {
    other.clock
}

/// Smoking on the move, how it goes ([`Smoked`]); none stood still.
pub(super) fn smoked(body: &Body) -> Option<Smoked> {
    body.stroll.and_then(|stroll| stroll.smoked())
}

/// The wheel's gesture the player's body is at, for the others in the multiplayer: until it's let go (they lower it
/// themselves).
pub(super) fn gesture_of(body: &Body) -> Option<usize> {
    let still = body.gesture.filter(|g| !matches!(g.now, Gesturing::Going { .. })).map(|g| g.which);
    still.or_else(|| body.stroll.filter(|s| !matches!(s.now, Strolling::Lowering { .. })).map(|s| s.which))
}

/// What the player has sitting on the beach chair, for the others.
pub(super) fn seated_with(body: &Body) -> Option<usize> {
    body.gesture.and_then(|gesture| gesture.with())
}

/// The trailer's crank in the player's body's hands, for the others: how far they've turned it; none once let go.
pub(super) fn cranking(body: &Body) -> Option<f32> {
    match body.crank? {
        Crank::Taking { .. } => Some(0.0),
        Crank::Turning { turned } => Some(turned),
        Crank::Letting { .. } => None,
    }
}

/// The one drawn in `slot` (below [`REMOTE_SLOTS`]): `other`, the one before over it for a few frames; or none at all.
/// Once a frame.
pub(super) fn draw_remote(game: &Game, slot: usize, other: Option<&mut Person>) {
    let now = other.map_or(0, |other| other.instance(game));
    let was = DRAWN_REMOTE[slot].swap(now, Ordering::AcqRel);
    let over = (REMOTE_BEFORE[slot].load(Ordering::Acquire), REMOTE_LEFT[slot].load(Ordering::Acquire));
    let (before, left) = drawn_over(was, now, over);
    REMOTE_BEFORE[slot].store(before, Ordering::Release);
    REMOTE_LEFT[slot].store(left, Ordering::Release);
}

/// The one drawn over `now` and the frames it has left: `was` the one drawn last frame, `over` what this said then.
fn drawn_over(was: usize, now: usize, over: (usize, usize)) -> (usize, usize) {
    match over {
        _ if now == 0 => (0, 0),
        _ if was != 0 && was != now => (was, usize::from(OVERLAP)),
        (before, left) if left > 0 => (before, left - 1),
        _ => (0, 0),
    }
}

/// Whether `other` is still drawn over the one that came after it: to be kept as it is, and not let go of.
pub(super) fn still_drawn(game: &Game, other: &mut Person) -> bool {
    let instance = other.instance(game);
    instance != 0 && REMOTE_BEFORE.iter().any(|slot| slot.load(Ordering::Acquire) == instance)
}

/// Lets them go (not drawn: [`draw_remote`] told so first).
///
/// # Safety
/// As `hide`, `other` as `show_remote` made them.
pub(super) unsafe fn hide_remote(game: &Game, other: Person) {
    // SAFETY: as `hide_one` (the caller's contract).
    unsafe { hide_one(game, other) };
}

/// What the gestures of the person walking as `walking` need, if they have them: their movers' first part, walking's
/// cycle (seconds) and setting off's timings.
pub(super) fn gestures_of(walking: &str) -> Option<(&'static str, f32, Go)> {
    let own = profile(walking).filter(|person| person.gestures)?;
    Some((own.prefix, own.walk.cycle, own.go?))
}

/// The game's own standing people for its walking man (`STANDING`), and WestPlay's own person's standing one:
/// what the walking `walking` (a `CHARACTER_PEOPLE` name) stands as, best first.
pub(super) fn standing_of(walking: &str) -> Vec<String> {
    let own = walking.strip_suffix("_walk").map(|prefix| format!("{prefix}_idle"));
    own.into_iter().chain(STANDING.iter().flat_map(|(_, idle)| idle.iter().map(|s| (*s).to_owned()))).collect()
}

/// Lets the person go.
///
/// # Safety
/// On the game's main thread, `person` as `show` made it.
pub(super) unsafe fn hide(game: &Game, body: Body) {
    for flag in [&super::CRANKS, &super::CRANK_BUSY, &super::CRANK_HELD, &super::GESTURES, &super::GESTURE_BUSY, &super::SEATED] {
        flag.store(false, Ordering::Release);
    }
    super::SEAT_ASKED.store(-1, Ordering::Release);
    // Keep `LYING` intact across 1st/3rd-person body swaps (`hotel::ended` / `Stay::get_up` clear it).
    HAS_LYING.store(false, Ordering::Release);
    DRAWN.store(0, Ordering::Release);
    DRAWN_BEFORE.store(0, Ordering::Release);
    // SAFETY: as `hide_one` (the caller's contract).
    unsafe {
        if let Some(standing) = body.standing {
            hide_one(game, standing);
        }
        if let Some(walking) = body.walking {
            hide_one(game, walking);
        }
        if let Some(running) = body.running {
            hide_one(game, running);
        }
        if let Some((jumping, _)) = body.jumping {
            hide_one(game, jumping);
        }
        if let Some((leaping, _)) = body.leaping {
            hide_one(game, leaping);
        }
        if let Some((crouching, _)) = body.crouching {
            hide_one(game, crouching);
        }
        if let Some(working) = body.working {
            hide_one(game, working);
        }
        if let Some((stopping, ..)) = body.stopping {
            hide_one(game, stopping);
        }
        if let Some((texting, ..)) = body.texting {
            hide_one(game, texting);
        }
        if let Some(txwalking) = body.txwalking {
            hide_one(game, txwalking);
        }
        if let Some((standing, walking, _)) = body.holding {
            hide_one(game, standing);
            hide_one(game, walking);
        }
        if let Some(lying) = body.lying {
            hide_one(game, lying);
        }
        if let Some((a, b, _)) = body.twins {
            hide_one(game, a);
            hide_one(game, b);
        }
        if let Some((walker, starter, settler, _)) = body.crouch_walking {
            hide_one(game, walker);
            hide_one(game, starter);
            hide_one(game, settler);
        }
        if let Some((shifter, _)) = body.shifter {
            hide_one(game, shifter);
        }
        if let Some((goer, _)) = body.goer {
            hide_one(game, goer);
        }
        if let Some((reach, up, down)) = body.cranker {
            hide_one(game, reach);
            hide_one(game, up);
            hide_one(game, down);
        }
        if let Some((ways, moves)) = body.gesturer {
            hide_one(game, ways);
            hide_one(game, moves);
        }
        if let Some((ties, with, ends)) = body.stroller {
            hide_one(game, ties);
            hide_one(game, with);
            hide_one(game, ends);
        }
        if let Some((take, raise)) = body.taker {
            hide_one(game, take);
            hide_one(game, raise);
        }
        if let Some((into, out)) = body.putter {
            hide_one(game, into);
            hide_one(game, out);
        }
        if let Some((settling, _)) = body.settling {
            hide_one(game, settling);
        }
    }
}

/// Those of `drawn` that are `instance`, drawn no more; the others as they were.
fn not_drawn(drawn: &[&AtomicUsize], instance: usize) {
    for one in drawn {
        let _ = one.compare_exchange(instance, 0, Ordering::AcqRel, Ordering::Acquire);
    }
}

/// Lets one person go.
///
/// # Safety
/// On the game's main thread, `person` as `show_one` made it.
unsafe fn hide_one(game: &Game, mut person: Person) {
    // SAFETY: the passenger's own release (the instance and the model let go), then the owner's own destructor,
    // not freeing (the memory is the plugin's).
    unsafe {
        // Not drawn once let go. Only if it's this one: a thing let go took the player's body with it for a frame (owner
        // 2026-12-30: they blinked at each thing the clerk passed).
        not_drawn(&[&DRAWN, &DRAWN_BEFORE], person.instance(game));
        (game.release)(person.at());
        drop_owner(game, &mut person);
    }
    log!("character: the person hidden");
}

/// The owner's destructor, told not to free it (flag 0).
///
/// # Safety
/// `person`'s owner made by the game's constructor.
unsafe fn drop_owner(game: &Game, person: &mut Person) {
    // SAFETY: the owner's own vtable (the game's), slot 0.
    unsafe {
        if let Some(dtor) = read::<usize>(game.vtable) {
            std::mem::transmute::<usize, Dtor>(dtor)(person.at(), 0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letting_a_thing_go_leaves_the_body_drawn() {
        let (body, before) = (AtomicUsize::new(7), AtomicUsize::new(9));
        not_drawn(&[&body, &before], 5);
        assert_eq!((body.load(Ordering::Relaxed), before.load(Ordering::Relaxed)), (7, 9));
        not_drawn(&[&body, &before], 9);
        assert_eq!((body.load(Ordering::Relaxed), before.load(Ordering::Relaxed)), (7, 0));
    }

    #[test]
    fn a_walker_stands_as_its_own_idle_then_as_the_games_man() {
        let standing = standing_of("wt_walk");
        assert_eq!(standing.first().map(String::as_str), Some("wt_idle"));
        assert!(standing.iter().any(|s| s == "m_idle01"));
        assert_eq!(standing_of("m_walk_06").first().map(String::as_str), Some("m_idle01"));
    }

    #[test]
    fn patterns_read_as_written() {
        assert_eq!(pattern(OWNER_CTOR).len(), 42);
        assert_eq!(pattern(SPAWN).len(), 34);
        assert_eq!(pattern(SPAWN_ATTACH).len(), 19);
        assert_eq!(pattern(SPAWN_RELEASE).len(), 11);
        assert_eq!(pattern(ATTACH_WORLD).len(), 18);
        assert_eq!(pattern(FIND_UNIT).len(), 28);
        assert_eq!(pattern(UPDATE).len(), 38);
        assert_eq!(pattern(DRAW_SITE).len(), 27);
        assert_eq!(pattern(GATHER).len(), 20);
        assert_eq!(unit_name("m_walk_06"), b"mover.m_walk_06\0");
        // Each standing one belongs to a person the player can choose, or to the game's own one walking without them.
        let ours_or_the_games = |walk: &&str| {
            westplay_shared::CHARACTER_PEOPLE.contains(walk) || *walk == westplay_shared::CHARACTER_GAME_PERSON
        };
        assert!(STANDING.iter().all(|(walk, _)| ours_or_the_games(walk)));
        // Each person the player can choose has a profile, in the same order, and each profile is one of them.
        assert_eq!(westplay_shared::CHARACTER_PEOPLE.len(), PEOPLE.len());
        for (walk, person) in westplay_shared::CHARACTER_PEOPLE.iter().zip(&PEOPLE) {
            assert_eq!(*walk, format!("{}_walk", person.prefix));
            assert!(profile(walk).is_some_and(|found| found.prefix == person.prefix));
            // Eyes under the walking camera's (1.8 m); steps inside their cycle.
            assert!((1.3..1.8).contains(&person.eyes), "{}", person.prefix);
            for gait in [Some(person.walk), person.run].into_iter().flatten() {
                assert!(gait.cycle > 0.3 && gait.steps.iter().all(|&at| (0.0..gait.cycle).contains(&at)));
            }
            // A jump starts, leaves the ground, lands and ends in that order (on the move it may start at its
            // first frame, and be cut as it lands).
            for once in [person.jump, person.jumprun].into_iter().flatten() {
                assert!(
                    0.0 <= once.from && once.from <= once.takeoff && once.takeoff < once.land - BEFORE_LANDING,
                    "{once:?}"
                );
                assert!(once.land <= once.cut_after && once.cut_after <= once.length, "{once:?}");
            }
            if let Some(c) = person.crouch {
                assert!(0.0 < c.bottom && c.bottom < c.up && c.up <= c.length, "{c:?}");
            }
            if let Some(stop) = person.stop {
                assert!(0.0 <= stop.from && stop.from < stop.length);
            }
            if let Some(phone) = person.phone {
                assert!(0.0 < phone.back && phone.back < phone.end && phone.end < phone.length);
            }
        }
        assert!(profile("m_walk_06").is_none() && profile("walk").is_none());
        // The woman's timings as they were tuned in the game (frames counted from 1 at 30 a second).
        let woman = profile("wm_walk").unwrap();
        assert!(woman.jump.is_none() && woman.jumprun.is_some());
        assert_eq!(woman.stop.unwrap(), Stop { from: 30.0 / 30.0, length: 46.0 / 30.0 });
        assert!(fits(&[0x48, 0x8b], &pattern("48 ??")));
    }

    #[test]
    fn the_headless_body_is_the_same_person_and_animation() {
        assert_eq!(headless("wt_walk"), "wtf_walk");
        assert_eq!(headless("wm_txwalk"), "wmf_txwalk");
        assert_eq!(unit_name(&headless("wm_idle")), b"mover.wmf_idle\0");
        // Their eyes under the walking camera's (1.8 m), the woman's lower than the man's.
        assert!(eye_height("wm_walk") < eye_height("wt_walk") && eye_height("wt_walk") < 1.8);
    }

    #[test]
    fn walking_stops_from_the_nearest_piece_of_its_cycle() {
        let cycle = 1.0;
        // The nearest of the eight, before or after; past the last, the first again.
        assert_eq!(nearest_piece(0.0, cycle), 0);
        assert_eq!(nearest_piece(0.06, cycle), 0);
        assert_eq!(nearest_piece(0.07, cycle), 1);
        assert_eq!(nearest_piece(0.5, cycle), 4);
        assert_eq!(nearest_piece(0.95, cycle), 0);
        assert_eq!(nearest_piece(12.26, cycle), 2);
        for step in 0..400 {
            let clock = step as f32 * 0.013;
            let piece = nearest_piece(clock, cycle);
            let off = (clock.rem_euclid(cycle) - piece as f32 / PIECES as f32).rem_euclid(cycle);
            assert!(piece < PIECES && off.min(cycle - off) <= 1.0 / 16.0 + 1e-5, "{step}");
        }
        // The pieces in the animation as Blender made them, back to back: 26 frames each, 16 walking and 16 running
        // (`transicao_parar_v2.py`, padrão v1.1), each held 6 frames before and 12 after (44 frames a piece, 1408).
        for person in &PEOPLE {
            let settle = person.settle.unwrap();
            let frames = (settle.piece * 30.0).round() + 1.0;
            let (before, after) = ((settle.lead * 30.0).round(), (settle.tail * 30.0).round());
            assert!(frames == 26.0 && settle.pieces == 32 && settle.per_gait == 16, "{}", person.prefix);
            assert_eq!((before, after), (6.0, 12.0));
            let block = before + frames + after;
            assert!((settle.start(0) - before / 30.0).abs() < 1e-6);
            assert!((settle.start(1) - (block + before) / 30.0).abs() < 1e-6);
            assert!((settle.length() - (settle.pieces as f32 * block - 1.0) / 30.0).abs() < 1e-4);
            // A piece ends (standing shown) a margin before the next one starts.
            assert!(settle.start(0) + settle.piece + settle.tail + 1.0 / 30.0 + settle.lead <= settle.start(1) + 1e-5);
            assert!(settle.start(settle.pieces - 1) + settle.piece <= settle.length() + 1e-5);
            assert!(settle.nearest(0.999, 1.0) == 0 && settle.nearest(0.5, 1.0) == settle.per_gait / 2);
        }
    }

    #[test]
    fn an_animation_begins_at_its_first_frame_not_a_random_one() {
        // The game's update as read in it: ready after one call, begun with its generator's number, then going on.
        // (Its time kept at 0x200 here; the count of calls at 0x204.)
        unsafe extern "system" fn update(at: *mut u8, seconds: f32) {
            unsafe {
                let (time, calls) = (at.add(0x200).cast::<f32>(), at.add(0x204).cast::<u32>());
                calls.write(calls.read() + 1);
                if at.add(FLAGS).read() & STARTED == 0 {
                    if calls.read() < 2 {
                        return;
                    }
                    let words = at.add(RANDOM).cast::<[u32; 4]>();
                    let [x, y, z, w] = words.read();
                    let t = x ^ (x << 11);
                    let new = (((w >> 11) ^ t) >> 8) ^ w ^ t;
                    words.write([y, z, w, new]);
                    time.write((new & 0xff_ffff) as f32 * 60.0 / 16_777_216.0);
                    at.add(FLAGS).write(at.add(FLAGS).read() | STARTED);
                }
                time.write(time.read() + seconds);
            }
        }
        let mut room = vec![0u128; 0x40];
        let at = room.as_mut_ptr() as usize;
        let seed = [0x2e35_d5ff, 0x33fc_90be, 0x2fa7_84ae, 0x4920_d57f];
        unsafe {
            ((at + RANDOM) as *mut [u32; 4]).write(seed);
            assert!(!start_at_zero(update, at) && start_at_zero(update, at) && start_at_zero(update, at));
            assert_eq!(((at + 0x200) as *const f32).read(), 0.0);
            assert_eq!(((at + 0x204) as *const u32).read(), 2);
            assert_eq!(((at + RANDOM) as *const [u32; 4]).read(), seed);
        }
    }

    #[test]
    fn setting_off_begins_where_standing_is_and_goes_back_the_same_way() {
        let (idle, walk, run) = (418.0 / 30.0, 31.0 / 30.0, 21.0 / 30.0);
        let timing = profile("wt_walk").unwrap().go.unwrap();
        for step in 0..900 {
            let clock = step as f32 * 0.0317;
            for to in [Pace::Walk, Pace::Run] {
                let mut go = Go::begin(clock, idle, to);
                // Standing's own pose within 4 frames of it, and the waiting place always before (forward only).
                let off = (go.standing(idle) + go.at - clock + idle / 2.0).rem_euclid(idle) - idle / 2.0;
                assert!(off.abs() < 3.6 / 30.0 + 1e-3, "{step}: {off}");
                let ahead = (go.clock() - Go::waits(clock, idle)).rem_euclid(Go::LENGTH + 1.0 / 30.0);
                assert!((0.02..52.0 / 30.0).contains(&ahead), "{step}: {ahead}");
                // Let go and pressed again: the same pose, further on each time.
                go.at = 0.2;
                let before = go.clock();
                go.turn();
                assert!(go.back && go.clock() > before && go.clock() < before + 1.1);
                let back = go.clock();
                go.turn();
                let on = (go.clock() - back).rem_euclid(Go::LENGTH + 1.0 / 30.0);
                assert!(!go.back && go.at == 0.2 && on < 2.9, "{on}");
                go.turn();
                go.go_on(0.21);
                assert!(go.stood() && !go.done());
            }
        }
        // The cadence as in the script: 13 frames, from half (a third running) of the gait's to all of it.
        for (to, cycle, start, slow) in [(Pace::Walk, walk, timing.walk, 0.5), (Pace::Run, run, timing.run, 0.35)] {
            let mut go = Going { piece: 3, to, at: 0.0, back: false };
            assert_eq!(go.phase(timing, cycle), start);
            go.go_on(Go::PIECE + 1e-4);
            assert!(go.done());
            let gone = go.phase(timing, cycle) - start;
            assert!((gone - Go::PIECE / cycle * (slow + (1.0 - slow) / 2.0)).abs() < 1e-3);
        }
        // The last block ends with the animation.
        let last = Going { piece: 31, to: Pace::Run, at: -4.0 / 30.0, back: true };
        assert!((last.clock() - Go::LENGTH).abs() < 1e-3);
        // Mid-stop, walking goes on from the nearest legs; late, or no such piece, it sets off.
        assert_eq!(walk_again(4, 0.0), Some(8.0 / 31.0));
        assert_eq!(walk_again(31, 0.5), Some(2.0 / 31.0));
        assert!(walk_again(0, 0.6).is_none() && walk_again(32, 0.0).is_none());
    }

    #[test]
    fn the_phone_goes_to_the_pocket_from_where_the_hand_is() {
        let walk = 31.0 / 30.0;
        let phone = profile("wt_walk").unwrap().phone.unwrap();
        for step in 0..1730 {
            let at = step as f32 * 0.01;
            let put = Putting::standing(at.min(phone.end));
            assert!(put.piece < 28 && !put.walking && !put.pocketed(), "{at}");
            assert!(put.waits().0 < put.in_clock() && put.waits().1 < Putting { at: Putting::POCKET, ..put }.out_clock());
        }
        assert_eq!((Putting::standing(4.0 / 30.0).piece, Putting::standing(4.0 / 30.0).at.abs() < 1e-5), (0, true));
        assert_eq!((Putting::standing(1.0).piece, Putting::standing(phone.end).piece), (4, 4));
        // Walking with it: three of walking's cycles in one of its own, the walk's phase kept.
        for step in 0..330 {
            let clock = step as f32 * 0.0101;
            let put = Putting::strolling(clock);
            let off = (put.phase(walk) - clock * 30.0 / 33.0 + 0.5).rem_euclid(1.0) - 0.5;
            assert!(put.piece < 12 && off.abs() < 0.08, "{clock}: {off}");
        }
        // Setting off halfway: the same moment, the feet side by side.
        let mut put = Putting { walking: false, piece: 9, at: 0.3 };
        put.set_off(0.495, walk);
        let off = (put.phase(walk) - 0.495 + 0.5).rem_euclid(1.0) - 0.5;
        assert!(put.walking && put.at == 0.3 && off.abs() <= 0.125 + 1e-4);
        // The last pieces' ends are the animations' ends.
        let last = Putting { walking: true, piece: 11, at: Putting::POCKET + 3.0 / 30.0 };
        assert!((last.in_clock() - Putting::IN_LENGTH).abs() < 1e-3);
        assert!((Putting { at: 37.0 / 30.0, ..last }.out_clock() - Putting::OUT_LENGTH).abs() < 1e-3);
    }

    #[test]
    fn a_way_still_on_screen_is_not_sent_off_to_wait() {
        // Shown last frame (this frame's switch draws it over), or drawn over still: held.
        assert!([9, 14, 15, 16, 17, 18, 19].iter().all(|&way| !out_of_sight(Some(way), false)));
        assert!(!out_of_sight(Some(1), true) && !out_of_sight(Some(9), true));
        assert!(out_of_sight(Some(1), false) && out_of_sight(Some(2), false) && out_of_sight(None, false));
    }

    #[test]
    fn changing_pace_goes_on_from_where_the_gait_was_to_where_the_next_is() {
        let (walk, run, offset) = (31.0 / 30.0, 21.0 / 30.0, 0.03);
        let shift = Shift { ways: 4 };
        assert!((shift.length() - 1791.0 / 30.0).abs() < 1e-3);
        for step in 0..200 {
            let fraction = step as f32 * 0.0137;
            let mut now = shift.begin(Pace::Run, Pace::Walk, fraction, run, offset).unwrap();
            // The very point of the run, inside the piece's margin before it.
            assert!(now.at.abs() <= run / 32.0 + 1e-5 && now.start + now.at > 0.0);
            let off = |a: f32, b: f32| ((a - b + 0.5).rem_euclid(1.0) - 0.5).abs();
            assert!(off(now.phase(run, walk) + offset, fraction) < 1e-4);
            // Never back nor in jumps, faster at first (running) than at the end (walking).
            let mut before = now.phase(run, walk);
            while now.at < Shift::PIECE + 0.1 {
                now.at += 1.0 / 60.0;
                let phase = now.phase(run, walk);
                assert!((0.9 / walk..1.1 / run).contains(&((phase - before) * 60.0)), "{step}");
                before = phase;
            }
        }
        // The cadence over a whole piece: half of each (`passo_v3.py`).
        let mut now = shift.begin(Pace::Walk, Pace::Run, 0.25, walk, 0.0).unwrap();
        now.at = Shift::PIECE;
        assert!((now.phase(walk, run) - 0.25 - Shift::PIECE / 2.0 * (1.0 / walk + 1.0 / run)).abs() < 1e-5);
        // Between running and walking crouched, by walking; a person without it has no way there.
        assert_eq!(shift.begin(Pace::Run, Pace::Low, 0.0, run, offset).unwrap().to, Pace::Walk);
        assert_eq!(shift.begin(Pace::Walk, Pace::Low, 0.0, walk, 0.0).unwrap().to, Pace::Low);
        assert!(Shift { ways: 2 }.begin(Pace::Walk, Pace::Low, 0.0, walk, 0.0).is_none());
        // Waiting, sent on a little a frame, and not round again once there.
        assert_eq!(toward(5.0, 5.0, 10.0), 0.0);
        assert_eq!(toward(5.001, 5.0, 10.0), 0.0);
        assert!((toward(4.9, 5.0, 10.0) - 0.1).abs() < 1e-5);
        assert!(toward(6.0, 5.0, 10.0) <= 40.0 * STEP);
        for person in &PEOPLE {
            assert!(person.shift.is_some_and(|shift| shift.ways == if person.prefix == "wt" { 4 } else { 2 }));
        }
    }

    #[test]
    fn a_step_is_heard_as_each_foot_comes_down() {
        const OWN_WALK: Gait = PEOPLE[0].walk;
        let own_run = PEOPLE[0].run.unwrap();
        // Two steps a cycle, each once, however the frames fall.
        for frame in [1.0 / 30.0, 1.0 / 60.0, 1.0 / 144.0, 0.1] {
            let mut clock = 0.0f32;
            let mut heard = 0;
            while clock < 10.0 * OWN_WALK.cycle {
                if OWN_WALK.stepped(clock, clock + frame) {
                    heard += 1;
                }
                clock += frame;
            }
            assert_eq!(heard, 20, "frames of {frame} s");
        }
        // At the foot's time, not before.
        assert!(!OWN_WALK.stepped(0.0, 0.30));
        assert!(OWN_WALK.stepped(0.30, 0.32));
        assert!(OWN_WALK.stepped(OWN_WALK.cycle + 0.83, OWN_WALK.cycle + 0.85));
        // A clock not going on, no step.
        assert!(!own_run.stepped(0.5, 0.5));
        // Running with its own animation: a step about every 0.35 s (it was every 0.29 s, the sound too fast).
        let gap = own_run.steps[1] - own_run.steps[0];
        assert!((0.3..0.4).contains(&gap) && (0.3..0.4).contains(&(own_run.cycle - gap)));
        assert_eq!(gaits("wt_walk"), (OWN_WALK, Some(own_run)));
        assert_eq!(gaits("m_walk_06"), (GAME_WALK, None));
        // Walking and running in step: running's clock sent to walking's point plus its phase, a hair past it left.
        assert!((to_phase(0.1, 0.7, 0.5) - 0.25).abs() < 1e-5);
        assert_eq!(to_phase(0.351, 0.7, 0.5), 0.0);
        assert!((to_phase(0.6, 0.7, 1.2) - (0.14 + 0.1)).abs() < 1e-5);
        assert_eq!(run_phase("wm_walk"), 0.06);
        assert_eq!(run_phase("m_walk_06"), 0.0);
        assert_eq!(gaits("wm_walk"), (PEOPLE[1].walk, PEOPLE[1].run));
    }
}

#[cfg(test)]
mod drawn_over_tests {
    use super::{OVERLAP, drawn_over};

    #[test]
    fn a_friend_is_never_without_the_one_before_when_they_change() {
        let mut over = (0, 0);
        let mut seen = Vec::new();
        let people = [0, 7, 7, 8, 8, 8, 8, 8, 9, 7, 7, 7, 7, 0, 0];
        for pair in people.windows(2) {
            over = drawn_over(pair[0], pair[1], over);
            seen.push(over.0);
        }
        // Come: nobody before. Changed: the one before that frame and `OVERLAP` more. Gone: at once.
        assert_eq!(OVERLAP, 2);
        assert_eq!(seen, [0, 0, 7, 7, 7, 0, 0, 8, 9, 9, 9, 0, 0, 0]);
    }
}
