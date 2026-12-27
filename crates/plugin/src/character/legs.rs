//! The trailer's legs of the game's own, moved as the player cranks them (owner 2026-12-24: "a system where it goes up as
//! we turn"). A test, behind its switch ([`Probe::TrailerLegs`], off by default); docs/personagem/TRANSICOES.md §20.
//!
//! The game keeps the legs' place in the trailer (0 on the ground, 1 up), where they go and how fast, and moves them
//! each frame while their moving model is there. It makes that model as the legs begin to move, and puts the still one
//! back at either end. The plugin asks the game to begin, then sets the place itself each frame, never quite at an end;
//! let go, the game takes them to the end and finishes as ever. Everything is found by the shape of the game's code;
//! anything not as known, nothing is done, and the log says what.
//!
//! [`Probe::TrailerLegs`]: crate::probes::Probe::TrailerLegs

use super::{pattern, read, rel};
use crate::log;
use crate::navigation::Image;

/// The legs beginning to move, `begin(trailer, down, speed)`: `push rbp; push r14; push r15; sub rsp, 30h; lea r15,
/// [rcx+model]; movss [rcx+speed], xmm2; cmp qword [r15], 0; movzx ebp, dl`.
const BEGIN: &str = "40 55 41 56 41 57 48 83 EC 30 4C 8D B9 ?? ?? 00 00 F3 0F 11 91 ?? ?? 00 00 49 83 3F 00 0F B6 EA";
/// The attach key's code: the core object, its player's vehicles, the truck: `mov rbx, [core]; test rbx, rbx; je ..; mov
/// rbx, [rbx+vehicles]; test rbx, rbx; je ..; test eax, eax; mov [rsp+60h], rdi; mov rax, [rbx+truck]`.
const VEHICLES: &str = "48 8B 1D ?? ?? ?? ?? 48 85 DB 0F 84 ?? ?? ?? ?? 48 8B 9B ?? ?? 00 00 48 85 DB 0F 84 ?? ?? ?? ?? \
                        85 C0 48 89 7C 24 60 48 8B 43 18";
/// The legs raised as the game couples: `movss xmm2, [a third]; xor edx, edx; mov dword [rax+state], 4; mov rcx,
/// [rcx+trailer]; call begin`.
const RAISED: &str = "F3 0F 10 15 ?? ?? ?? ?? 33 D2 C7 80 ?? ?? 00 00 04 00 00 00 48 8B 89 ?? ?? 00 00 E8 ?? ?? ?? ??";
/// The trailer's virtual that puts the still legs back, by its slot, and its first bytes: `push rbx; mov r10,
/// [rcx+160h]`.
const ENDED_SLOT: usize = 0x328;
const ENDED: [u8; 9] = [0x40, 0x53, 0x4c, 0x8b, 0x91, 0x60, 0x01, 0x00, 0x00];
/// In the legs' start: the trailer's data, `mov rdx, [rcx+data]`, and in it the leg's model, `lea rcx, [rdx+leg]` (a
/// path's pointer first): where, and their first bytes.
const DATA_READ: (usize, [u8; 3]) = (0x60, [0x48, 0x8b, 0x91]);
const LEG_READ: (usize, [u8; 3]) = (0x75, [0x48, 0x8d, 0x8a]);
/// The place kept short of its ends while cranked, and how fast the game takes them on once let go (a second: its own).
const SHORT: f32 = 0.001;
const GAME_SPEED: f32 = 1.0 / 3.0;

type Begin = unsafe extern "system" fn(usize, u8, f32);

/// The game's code for the legs, as found.
#[derive(Clone, Copy)]
struct Code {
    begin: Begin,
    /// The global holding the core object, and the offsets on the way to the trailer.
    core: usize,
    vehicles: usize,
    trailer: usize,
    /// In the truck: how it's coupled (the log only).
    state: usize,
    /// In the trailer: the moving model, where the legs go, where they are, their speed.
    model: usize,
    goal: usize,
    place: usize,
    speed: usize,
    /// The trailer's data in the trailer, and the leg's model in it (none: not as known, any crank unknown).
    leg: Option<(usize, usize)>,
}

/// The legs being cranked.
pub(super) struct Legs {
    code: Code,
    trailer: usize,
    up: bool,
    /// Its crank, if it's one of the game's own trailers.
    pub(super) crank: Option<&'static super::cranks::Crank>,
    /// The last place told in the log (tenths).
    told: i32,
}

fn locate(image: &Image) -> Option<Code> {
    let u32_at = |at: usize| image.code_at(at, 4).map(|b| u32::from_le_bytes(b.try_into().unwrap()) as usize);
    let missing = |what: &str| {
        log!("legs: {what} not found in this game: the legs stay as the game has them");
        None
    };
    let Some(begin) = image.unique_masked(&pattern(BEGIN)) else { return missing("their start") };
    let Some(vehicles) = image.unique_masked(&pattern(VEHICLES)) else { return missing("the player's vehicles") };
    let Some(raised) = image.unique_masked(&pattern(RAISED)) else { return missing("the coupling's raising") };
    if rel(image, raised + 28) != Some(begin) {
        return missing("the same start in the coupling");
    }
    let (model, speed) = (u32_at(begin + 13)?, u32_at(begin + 21)?);
    // The goal, the place and the speed follow one another, after the model and its animation's number.
    if speed != model + 0x14 || model > 0x4000 {
        return missing("their place in the trailer");
    }
    let field = |(at, first): (usize, [u8; 3])| {
        image.code_at(begin + at, 3).filter(|code| *code == &first[..]).and_then(|_| u32_at(begin + at + 3))
    };
    Some(Code {
        leg: field(DATA_READ).zip(field(LEG_READ)),
        // SAFETY: the game's own function (its start, checked), of the type its call sites give.
        begin: unsafe { std::mem::transmute::<usize, Begin>(begin) },
        core: rel(image, vehicles + 3)?,
        vehicles: u32_at(vehicles + 19)?,
        trailer: u32_at(raised + 23)?,
        state: u32_at(raised + 12)?,
        model,
        goal: speed - 8,
        place: speed - 4,
        speed,
    })
}

impl Legs {
    /// The legs of the trailer the game has with the truck, coupled or by it, begin to be cranked `up` or down. None if
    /// the switch is off, or anything isn't as known.
    ///
    /// # Safety
    /// On the game's main thread.
    pub(super) unsafe fn begin(image: &Image, up: bool) -> Option<Self> {
        if !crate::probes::on(crate::probes::Probe::TrailerLegs) || crate::truckersmp::loaded() {
            return None;
        }
        let code = locate(image)?;
        // SAFETY: reads guarded; the trailer checked to be one before the game's own function is called with it.
        unsafe {
            let vehicles = read::<usize>(code.core)
                .filter(|&core| core != 0)
                .and_then(|core| read::<usize>(core + code.vehicles))
                .filter(|&at| at != 0);
            let trailer = vehicles.and_then(|at| read::<usize>(at + code.trailer)).filter(|&at| at != 0);
            let state = vehicles
                .and_then(|at| read::<usize>(at + 0x18))
                .and_then(|truck| read::<u32>(truck + code.state));
            let Some(trailer) = trailer.filter(|&at| is_trailer(image, at)) else {
                log!("legs: no trailer the game knows by the truck (coupling state {state:?})");
                return None;
            };
            let place = read::<f32>(trailer + code.place).filter(|at| (0.0..=1.0).contains(at));
            let Some(place) = place else {
                log!("legs: their place isn't as known: left alone");
                return None;
            };
            let leg = code.leg.and_then(|(data, leg)| path_at(read::<usize>(trailer + data)?.checked_add(leg)?));
            let crank = leg.as_deref().and_then(super::cranks::find);
            log!("legs: {} (its crank known: {})", leg.as_deref().unwrap_or("of an unknown model"), crank.is_some());
            let legs = Self { code, trailer, up, crank, told: -1 };
            // As slow as can be: the place is the plugin's from here (`turn`), set before the game's next frame.
            (code.begin)(trailer, u8::from(!up), 0.0001);
            let moving = read::<usize>(trailer + code.model).is_some_and(|model| model != 0);
            log!("legs: to crank {} (were at {place:.2}, coupling state {state:?}, moving model: {moving})", way(up));
            // This trailer has no moving legs: the game showed the still ones, at their end, at once.
            if !moving {
                return None;
            }
            legs.set(place_at(up, 0.0));
            Some(legs)
        }
    }

    /// Whether the trailer is still the game's, its legs moving.
    fn alive(&self, image: &Image) -> bool {
        // SAFETY: reads guarded.
        let kept = unsafe {
            read::<usize>(self.code.core)
                .filter(|&core| core != 0)
                .and_then(|core| read::<usize>(core + self.code.vehicles))
                .filter(|&at| at != 0)
                .and_then(|at| read::<usize>(at + self.code.trailer))
        };
        kept == Some(self.trailer)
            && is_trailer(image, self.trailer)
            // SAFETY: a read guarded.
            && unsafe { read::<usize>(self.trailer + self.code.model) }.is_some_and(|model| model != 0)
    }

    /// # Safety
    /// On the game's main thread, the trailer alive.
    unsafe fn set(&self, place: f32) {
        let place = place.clamp(SHORT, 1.0 - SHORT);
        // SAFETY: the trailer's own fields (the caller's contract).
        unsafe {
            ((self.trailer + self.code.goal) as *mut f32).write_unaligned(place);
            ((self.trailer + self.code.place) as *mut f32).write_unaligned(place);
        }
    }

    /// Cranked to this place (0 down, 1 up). False once there's nothing to move.
    ///
    /// # Safety
    /// On the game's main thread.
    pub(super) unsafe fn turn(&mut self, image: &Image, place: f32) -> bool {
        if !self.alive(image) {
            log!("legs: the game let them go while cranked");
            return false;
        }
        // SAFETY: alive, just checked.
        unsafe { self.set(place) };
        let tenth = (place * 10.0) as i32;
        if tenth != self.told {
            self.told = tenth;
            log!("legs: {} {}%", way(self.up), tenth * 10);
        }
        true
    }

    /// Let go: the game takes them on to the end cranked to (`done`), or back where they were, at its own pace.
    ///
    /// # Safety
    /// On the game's main thread.
    pub(super) unsafe fn let_go(self, image: &Image, done: bool) {
        if !self.alive(image) {
            return;
        }
        let end = if done == self.up { 1.0f32 } else { 0.0 };
        // SAFETY: alive, just checked: the trailer's own fields.
        unsafe {
            ((self.trailer + self.code.speed) as *mut f32).write_unaligned(GAME_SPEED);
            ((self.trailer + self.code.goal) as *mut f32).write_unaligned(end);
        }
        log!("legs: let go, to {end:.0}");
    }
}

fn way(up: bool) -> &'static str {
    if up { "up" } else { "down" }
}

/// The legs' place cranked `share` of the way.
pub(super) fn place_at(up: bool, share: f32) -> f32 {
    (if up { share } else { 1.0 - share }).clamp(SHORT, 1.0 - SHORT)
}

/// The path whose pointer is at `at`.
fn path_at(at: usize) -> Option<String> {
    // SAFETY: reads guarded.
    let bytes = unsafe { read::<[[u8; 32]; 5]>(read::<usize>(at).filter(|&text| text > 0x10000)?) }?;
    let bytes = bytes.concat();
    let text = &bytes[..bytes.iter().position(|&b| b == 0)?];
    std::str::from_utf8(text).ok().filter(|text| text.starts_with('/')).map(str::to_owned)
}

/// Whether the object at `at` is a trailer of the game's: its class's virtual is the legs' own.
fn is_trailer(image: &Image, at: usize) -> bool {
    // SAFETY: reads guarded.
    let ended = unsafe { read::<usize>(at).filter(|&v| image.in_constants(v)).and_then(|v| read::<usize>(v + ENDED_SLOT)) };
    ended.is_some_and(|f| image.code_at(f, ENDED.len()) == Some(&ENDED[..]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cranked_they_never_reach_an_end_by_themselves() {
        for up in [true, false] {
            for k in 0..=20 {
                let at = place_at(up, k as f32 / 20.0);
                assert!(at > 0.0 && at < 1.0, "{up} {k}: {at}");
            }
        }
        assert!(place_at(true, 0.25) == 0.25 && place_at(false, 0.25) == 0.75);
    }

    #[test]
    fn patterns_read_as_written() {
        assert_eq!(pattern(BEGIN).len(), 32);
        assert_eq!(pattern(RAISED).len(), 32);
        assert_eq!(pattern(VEHICLES).len(), 43);
    }
}
