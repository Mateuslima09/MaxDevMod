//! SCS Engine binary pattern scanning, walking-camera / physics memory bindings, and safe process memory reads.
//!
//! Preserves 100% of ETS2 1.62 and ATS 1.62 pattern signatures, offsets, and capsule collision layers
//! (`BODY_LAYER = 9`, `BUMP_LAYER = 3`, `TRAFFIC_LAYER = 22`).

use windows::Win32::System::Diagnostics::Debug::ReadProcessMemory;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::GetCurrentProcess;
use windows::core::w;

use crate::log;
use crate::navigation::Image;

use super::{driver, notice, person};

/// The configuration scene starting its walking camera: `mov r8, [rsi+world]; lea rdx, [rsi+placement];
/// mov rcx, r15; call start; mov eax, 0xdfffffff; lock xadd [rdi], eax; mov rdx, r15; mov rcx, r14; call assign`.
pub(super) const START_SITE: &str = "4C 8B 86 ?? ?? ?? ?? 48 8D 96 ?? ?? ?? ?? 49 8B CF E8 ?? ?? ?? ?? B8 FF FF FF DF F0 0F C1 07 \
                          49 8B D7 49 8B CE E8 ?? ?? ?? ??";
/// Just before it, making the camera: `mov eax, [mode]; cmp eax, 4; je ..; lea rcx, [table]; mov rcx,
/// [rcx+rax*8]; test rcx, rcx; je ..; call factory; mov r15, rax`.
pub(super) const FACTORY_SITE: &str = "8B 05 ?? ?? ?? ?? 83 F8 04 0F 84 ?? ?? ?? ?? 48 8D 0D ?? ?? ?? ?? 48 8B 0C C1 48 85 C9 \
                            0F 84 ?? ?? ?? ?? E8 ?? ?? ?? ?? 4C 8B F8";
/// The game creating its road physics world: `mov rcx, [rdi+system]; movss [..], xmm0; call create_world;
/// mov rcx, [rdi+world]; mov rbx, rax; test rcx, rcx; je ..; mov r8, [rcx]; mov edx, r15d; call [r8];
/// mov [rdi+world], rbx`.
pub(super) const WORLD_SITE: &str = "48 8B 8F ?? ?? ?? ?? F3 0F 11 05 ?? ?? ?? ?? E8 ?? ?? ?? ?? 48 8B 8F ?? ?? ?? ?? 48 8B D8 \
                          48 85 C9 74 09 4C 8B 01 41 8B D7 41 FF 10 48 89 9F ?? ?? ?? ??";
/// Code reading the core object's global and its physics system, then creating a world from it: `mov rax,
/// [core]; mov r14, [rax+system]; mov rcx, r14; call create_world`.
pub(super) const CORE_SITE: &str = "48 8B 05 ?? ?? ?? ?? 4C 8B B0 ?? ?? ?? ?? 49 8B CE E8 ?? ?? ?? ??";
/// The walking camera's "activate" (its vtable's slot 29): `mov rdx, [input]; mov rax, [mode]; mov
/// [rdx+context], rax; movzx eax, byte [rcx+..]; cmp [rdx+flag], al; je ..; mov rcx, rdx; mov [rdx+flag], al;
/// jmp apply; ret`. Read to put the input back as it was.
pub(super) const ACTIVATE: &str = "48 8B 15 ?? ?? ?? ?? 48 8B 05 ?? ?? ?? ?? 48 89 82 ?? ?? ?? ?? 0F B6 81 ?? ?? ?? ?? \
                        38 82 ?? ?? ?? ?? 74 0E 48 8B CA 88 82 ?? ?? ?? ?? E9 ?? ?? ?? ?? C3";

/// The walking camera's start putting its capsule body on its collision layer: `mov rcx, [rbx+body]; mov edx,
/// 0x12; call set_layer` (layer 18, which collides with the player's truck and trailer and so damages them:
/// docs/personagem/INVESTIGACAO.md §7.1).
pub(super) const LAYER_SITE: &str = "48 8B 8B ?? ?? ?? ?? BA 12 00 00 00 E8 ?? ?? ?? ??";
/// Its making the capsule's shape: `call create_shape; movss xmm3, [rbx+..]; lea rcx, [rbp+..]; movss xmm4,
/// [rbx+..]; xorps xmm1, xmm1; mov [rbx+shape], rax`.
pub(super) const SHAPE_SITE: &str =
    "E8 ?? ?? ?? ?? F3 0F 10 9B ?? ?? ?? ?? 48 8D 4D ?? F3 0F 10 A3 ?? ?? ?? ?? 0F 57 C9 48 89 83 ?? ?? ?? ??";
/// Its first lines: `mov [rcx+world], r8; mov rdi, [r8+system]` (the world's physics system).
pub(super) const SYSTEM_SITE: &str = "4C 89 81 ?? ?? ?? ?? 49 8B B8 ?? ?? ?? ??";
/// The shape's margin, by the system's kind: `movsxd rax, [rdi+kind]; lea rcx, [margins]`.
pub(super) const MARGIN_SITE: &str = "48 63 47 ?? 48 8D 0D ?? ?? ?? ??";
/// The game's set_layer itself: `and dword [rcx+field], 0xfffff03f` (bits 6..11 of the body's collision field),
/// then, for each shape, `mov rcx, [rbx]; mov edx, edi; mov rax, [rcx]; call [rax+slot]` (the shape's own).
pub(super) const SET_LAYER: &str = "48 89 5C 24 08 48 89 74 24 10 57 48 83 EC 20 81 A1 ?? ?? ?? ?? 3F F0 FF FF";
pub(super) const SET_SHAPE_LAYER: &str = "48 8B 0B 8B D7 48 8B 01 FF 90 ?? ?? ?? ??";
/// The walking camera's destructor letting its shape and body go: `mov rax, [rbx+world]; mov rdx, [rbx+shape];
/// mov [rsp+30h], rdi; mov rdi, [rax+system]; test rdx, rdx; je ..; mov rax, [rdi]; mov rcx, rdi; call
/// [rax+destroy_shape]`.
pub(super) const RELEASE_SITE: &str = "48 8B 83 ?? ?? ?? ?? 48 8B 93 ?? ?? ?? ?? 48 89 7C 24 30 48 8B B8 ?? ?? ?? ?? 48 85 D2 74 13 \
                            48 8B 07 48 8B CF FF 90 ?? ?? ?? ??";
/// The layers (the road world's collision table, read in the game: INVESTIGACAO.md §7.1). 9: the ground and the
/// world's fixed things, no vehicle at all (4 traffic, 6 and 7 the player's truck, 8 the trailer), so no damage.
/// 3: only 6, 8 and 20, and the truck's and trailer's contact listeners skip it for damage: a second shape on
/// it bumps into the truck without damaging it (owner 2026-11-04: "bump, but no damage").
pub(super) const BODY_LAYER: u32 = 9;
pub(super) const BUMP_LAYER: u32 = 3;
/// 22: meets the traffic (4) and not the player's truck (6, 7) nor the trailer (8): a third shape on it bumps into
/// the game's cars (owner 2026-11-19: "the game's cars have no physics; my person goes inside them"), the truck's
/// listener never told (no damage there).
pub(super) const TRAFFIC_LAYER: u32 = 22;
/// 16: meets only the player's truck (6 chassis, 7 cab) and 9, and the truck's listener skips it for damage: a
/// fourth shape on it bumps into the cab, which 3 doesn't meet (owner 2026-12-06: walking through a Scania 143's
/// bonnet, part of its cab).
pub(super) const CAB_LAYER: u32 = 16;
/// A body whose shapes have layers of their own (what the game's attach writes when they differ).
pub(super) const MIXED_LAYERS: u32 = 0x20;
/// The capsule shape's turn in its body (the start's own: (0.7071, 0.7071, 0, 0)).
pub(super) const SHAPE_TURN: u32 = 0x3f35_04f3;

/// Where a camera keeps its placement (the `core_camera` part of it).
pub(super) const PLACEMENT: usize = 0x40;
/// The cameras' virtual functions used: `get_class`, the update (`this`, seconds), and "activate".
pub(super) const CLASS_SLOT: usize = 5;
pub(super) const UPDATE_SLOT: usize = 13;
pub(super) const ACTIVATE_SLOT: usize = 29;
/// The walking camera's controls (`camwalk_*`): where it keeps each one's object, from +0x3f0 every 0x10 bytes,
/// in the order forward, back, left, right, run, jump, crouch (as its movement reads them); the key giving each
/// (the player's controls.sii: W, S, A, D, left Shift, Space, left Ctrl), as a virtual key and a scan code.
pub(super) const CONTROLS: usize = 0x3f0;

/// A control's state (2: down, 0: up), in its object.
pub(super) const CONTROL_STATE: usize = 0xf8;
pub(super) const DOWN: u32 = 2;
/// Where the walking camera's view turns (radians about the vertical, 0..2π): its own heading, which its
/// steps go by.
pub(super) const YAW: usize = 0x66c;
/// The walking camera's mode (the scene sets 0 unless the game is in its bus mode): +0x6a0.
pub(super) const WALKING_MODE: usize = 0x6a0;
/// The camera manager's list of cameras: data, count.
pub(super) const MANAGER_LIST: usize = 0x38;
/// How far into the core object (`game_ctrl`, 0x4750 bytes in 1.61) its camera manager is looked for.
pub(super) const CORE_SIZE: usize = 0x4750;
/// A sector's side, in metres.
pub(super) const SECTOR: f64 = 512.0;

pub(super) type Factory = unsafe extern "system" fn(*mut u8) -> *mut u8;
pub(super) type Start = unsafe extern "system" fn(*mut u8, *const Placement, *mut u8);
pub(super) type Assign = unsafe extern "system" fn(*mut *mut u8, *mut u8);
pub(super) type Update = unsafe extern "system" fn(*mut u8, f32);
pub(super) type Activate = unsafe extern "system" fn(*mut u8);
pub(super) type Apply = unsafe extern "system" fn(*mut u8);
pub(super) type SetLayer = unsafe extern "system" fn(*mut u8, u32);
/// (system, body, the shape's two sizes as its +0x1c and +0x18 keep them, margin, its place in the body).
pub(super) type CreateShape = unsafe extern "system" fn(*mut u8, *mut u8, f32, f32, f32, *const Placement) -> *mut u8;
pub(super) type SetShapeLayer = unsafe extern "system" fn(*mut u8, u32);
pub(super) type DestroyShape = unsafe extern "system" fn(*mut u8, *mut u8);

/// The walking camera's capsule body, as its start makes it: what's needed to put it on other collision layers.
pub(super) struct Physics {
    /// Offsets in the walking camera (its body, its shape, its world) and in the world (its physics system).
    pub(super) body: usize,
    pub(super) shape: usize,
    pub(super) world: usize,
    pub(super) system: usize,
    pub(super) set_layer: SetLayer,
    /// The body's collision field (its layer in bits 6..11), and the shape's virtual setting a shape's layer.
    pub(super) layer_field: usize,
    pub(super) shape_layer_slot: usize,
    pub(super) create_shape: CreateShape,
    /// The margins by the system's kind (its field at `kind`), and the system's virtual letting a shape go.
    pub(super) kind: usize,
    pub(super) margins: usize,
    pub(super) destroy_shape_slot: usize,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Placement {
    pub(super) local: [f32; 3],
    pub(super) sector: [i16; 2],
    pub(super) rotation: [f32; 4],
}

impl Placement {
    /// The world position (metres).
    pub(super) fn world(&self) -> [f64; 3] {
        [
            f64::from(self.sector[0]) * SECTOR + f64::from(self.local[0]),
            f64::from(self.local[1]),
            f64::from(self.sector[1]) * SECTOR + f64::from(self.local[2]),
        ]
    }

    /// At a world position, turned by `heading` (turns) about the vertical.
    pub(super) fn at(world: [f64; 3], heading: f32) -> Self {
        let sector = |v: f64| (v / SECTOR).round() as i16;
        let (sx, sz) = (sector(world[0]), sector(world[2]));
        let half = heading * std::f32::consts::PI;
        Placement {
            local: [
                (world[0] - f64::from(sx) * SECTOR) as f32,
                world[1] as f32,
                (world[2] - f64::from(sz) * SECTOR) as f32,
            ],
            sector: [sx, sz],
            rotation: [half.cos(), 0.0, half.sin(), 0.0],
        }
    }
}

/// Where a rotation (w, x, y, z) looks, turned about the vertical: radians, 0..2π, as the walking camera keeps
/// its heading (its own rotation is made from it the same way: a turn of θ is (cos θ/2, 0, sin θ/2, 0)).
pub(super) fn yaw_of([w, x, y, z]: [f32; 4]) -> f32 {
    (2.0 * (x * z + w * y)).atan2(1.0 - 2.0 * (x * x + y * y)).rem_euclid(std::f32::consts::TAU)
}

/// What was found in the game's code.
pub(super) struct Game {
    pub(super) image: Image,
    pub(super) factory: Factory,
    /// The global the scene indexes its factory's argument by, and the table it indexes.
    pub(super) allocator_mode: usize,
    pub(super) allocator_table: usize,
    pub(super) start: Start,
    pub(super) assign: Assign,
    /// The global holding the core object, and the road physics world's offset in it.
    pub(super) core: usize,
    pub(super) world: usize,
    /// The capsule's layers (none found: walking goes on with the game's layer, as before).
    pub(super) physics: Option<Physics>,
    /// The game's people (none found: F9 does nothing).
    pub(super) people: Option<person::Game>,
    /// The game's notices in the screen's corner (none found: the log only).
    pub(super) notices: Option<notice::Notices>,
}

// SAFETY: addresses in the game's executable, used only on its main thread.
unsafe impl Send for Game {}

/// The input as it was before walking (to put it back).
pub(super) struct Input {
    pub(super) input: usize,
    pub(super) context: usize,
    pub(super) context_was: u64,
    pub(super) flag: usize,
    pub(super) flag_was: u8,
    pub(super) apply: Apply,
}


/// The game's camera 0 (`debug_camera`) from its camera manager, found in the core object by class name.
///
/// # Safety
/// `core` is the game's core object.
pub(super) unsafe fn debug_camera(image: &Image, core: usize) -> Result<usize, &'static str> {
    // SAFETY: every read guarded.
    unsafe {
        let manager = (0..CORE_SIZE)
            .step_by(8)
            .filter_map(|off| read::<usize>(core + off))
            .find(|&p| class_name(image, p).as_deref() == Some("camera_manager"))
            .ok_or("no camera manager")?;
        let list = read::<usize>(manager + MANAGER_LIST).ok_or("no camera list")?;
        let count = read::<usize>(manager + MANAGER_LIST + 8).filter(|&c| c <= 64).ok_or("no camera count")?;
        (0..count)
            .filter_map(|i| read::<usize>(list + i * 8))
            .find(|&c| class_name(image, c).as_deref() == Some("debug_camera"))
            .ok_or("no camera 0 (debug_camera) in the camera manager")
    }
}

/// Every camera in the game's camera manager, with its class name (`seats`: the cab's own camera among them).
///
/// # Safety
/// `core` is the game's core object.
pub(super) unsafe fn cameras(image: &Image, core: usize) -> Result<Vec<(usize, String)>, &'static str> {
    // SAFETY: every read guarded.
    unsafe {
        let manager = (0..CORE_SIZE)
            .step_by(8)
            .filter_map(|off| read::<usize>(core + off))
            .find(|&p| class_name(image, p).as_deref() == Some("camera_manager"))
            .ok_or("no camera manager")?;
        let list = read::<usize>(manager + MANAGER_LIST).ok_or("no camera list")?;
        let count = read::<usize>(manager + MANAGER_LIST + 8).filter(|&c| c <= 64).ok_or("no camera count")?;
        Ok((0..count)
            .filter_map(|i| read::<usize>(list + i * 8))
            .filter_map(|c| class_name(image, c).map(|name| (c, name)))
            .collect())
    }
}

/// An object's class name, from its `get_class` (`lea rax, [descriptor]; ret`) and the descriptor's name.
///
/// # Safety
/// None beyond the reads being guarded; `object` may be anything.
pub(super) unsafe fn class_name(image: &Image, object: usize) -> Option<String> {
    // SAFETY: every read guarded, or within the image (`code_at`).
    unsafe {
        if object < 0x10000 {
            return None;
        }
        let vtable = read::<usize>(object).filter(|&v| image.in_constants(v))?;
        let get_class = read::<usize>(vtable + CLASS_SLOT * 8).filter(|&f| image.in_code(f))?;
        let b = image.code_at(get_class, 8)?;
        if b[..3] != [0x48, 0x8d, 0x05] || b[7] != 0xc3 {
            return None;
        }
        let descriptor = (get_class + 7).wrapping_add_signed(i32::from_le_bytes(b[3..7].try_into().ok()?) as isize);
        let record = read::<usize>(descriptor).filter(|&r| image.contains(r))?;
        let name = read::<usize>(record).filter(|&n| image.in_constants(n))?;
        let bytes = image.code_at(name, 48)?;
        let end = bytes.iter().position(|&c| c == 0)?;
        std::str::from_utf8(&bytes[..end]).ok().map(str::to_owned)
    }
}

/// The input object and the two fields the walking camera's activate writes, and the function applying them.
///
/// # Safety
/// `activate` is the walking camera's activate (its vtable's).
pub(super) unsafe fn input_of(image: &Image, activate: usize) -> Option<(usize, usize, usize, Apply)> {
    let b = image.code_at(activate, 51)?;
    if !fits(b, &pattern(ACTIVATE)) {
        return None;
    }
    let disp = |at: usize| u32::from_le_bytes(b[at..at + 4].try_into().unwrap()) as usize;
    let global = rel(image, activate + 3)?;
    let context = disp(17);
    let flag = disp(30);
    if disp(41) != flag {
        return None;
    }
    let apply = rel(image, activate + 46).filter(|&f| image.in_code(f))?;
    // SAFETY: a global of the game's executable, read guarded.
    let input = unsafe { read::<usize>(global) }.filter(|&i| i != 0)?;
    // SAFETY: the game's code, at the address its own jump goes to.
    Some((input, context, flag, unsafe { std::mem::transmute::<usize, Apply>(apply) }))
}

/// Finds everything in the game's code; logs what wasn't.
///
/// # Safety
/// In the game's process.
pub(super) unsafe fn locate() -> Option<Game> {
    let found = (|| {
        // SAFETY: no name: the game's own executable, mapped for the process's life.
        let base = unsafe { GetModuleHandleW(None) }.ok()?.0 as usize;
        // SAFETY: `base` is the game's executable, as mapped.
        let image = unsafe { Image::of(base) }?;
        let site = image.unique_masked(&pattern(START_SITE)).or_else(|| missing("the walking camera's start"))?;
        let start = rel(&image, site + 18)?;
        let assign = rel(&image, site + 38)?;
        let factory_site = image
            .unique_masked_in(&pattern(FACTORY_SITE), site.saturating_sub(0x100), site)
            .or_else(|| missing("the walking camera's factory"))?;
        let factory = rel(&image, factory_site + 36)?;
        let allocator_mode = rel(&image, factory_site + 2)?;
        let allocator_table = rel(&image, factory_site + 18)?;
        let world_site = image.unique_masked(&pattern(WORLD_SITE)).or_else(|| missing("the road physics world"))?;
        let u32_at = |at: usize| image.code_at(at, 4).map(|b| u32::from_le_bytes(b.try_into().unwrap()) as usize);
        let system = u32_at(world_site + 3)?;
        let create_world = rel(&image, world_site + 16)?;
        let world = u32_at(world_site + 23)?;
        if u32_at(world_site + 47)? != world {
            return missing("the road physics world (offsets disagree)");
        }
        let mut cores = image
            .all_masked(&pattern(CORE_SITE))
            .into_iter()
            .filter(|&at| u32_at(at + 10) == Some(system) && rel(&image, at + 18) == Some(create_world));
        let core_site = cores.next().or_else(|| missing("the core object"))?;
        if cores.next().is_some() {
            return missing("the core object (more than one)");
        }
        let core = rel(&image, core_site + 3)?;
        if ![start, assign, factory].iter().all(|&f| image.in_code(f))
            || ![allocator_mode, allocator_table, core].iter().all(|&g| image.contains(g))
        {
            return missing("the walking camera's pieces (outside the game's image)");
        }
        let people = person::locate(&image, base);
        // SAFETY: `image` is the game's live mapped executable at `base`.
        unsafe { driver::install(&image, base) };
        let notices = notice::locate(&image, core);
        let physics = physics_of(&image, start);
        if physics.is_none() {
            log!("character: not found: the capsule's collision layers (walking keeps the game's)");
        }
        log!(
            "character: found (+{:#x} factory, +{:#x} start, +{:#x} assign, core +{:#x}, world at +{world:#x})",
            factory - base,
            start - base,
            assign - base,
            core - base
        );
        // SAFETY: each address is the game's code where its own calls go, of the type its call sites give.
        Some(unsafe {
            Game {
                factory: std::mem::transmute::<usize, Factory>(factory),
                allocator_mode,
                allocator_table,
                start: std::mem::transmute::<usize, Start>(start),
                assign: std::mem::transmute::<usize, Assign>(assign),
                core,
                world,
                physics,
                people,
                notices,
                image,
            }
        })
    })();
    if found.is_none() {
        log!("character: the game's walking camera code isn't the version WestPlay knows; the test is off");
    }
    found
}

/// The capsule's physics pieces, from the walking camera's start (`start`) and the game's set_layer and
/// destructor, each checked against the others (the same offsets wherever two of them say one).
pub(super) fn physics_of(image: &Image, start: usize) -> Option<Physics> {
    let u32_at = |at: usize| image.code_at(at, 4).map(|b| u32::from_le_bytes(b.try_into().unwrap()) as usize);
    let within = |text: &str, from: usize, len: usize| image.unique_masked_in(&pattern(text), from, from + len);
    let system_site = within(SYSTEM_SITE, start, 0x40)?;
    let (world, system) = (u32_at(system_site + 3)?, u32_at(system_site + 10)?);
    let layer_site = within(LAYER_SITE, start, 0x300)?;
    let body = u32_at(layer_site + 3)?;
    let set_layer = rel(image, layer_site + 13).filter(|&f| image.in_code(f))?;
    if !fits(image.code_at(set_layer, 25)?, &pattern(SET_LAYER)) {
        return None;
    }
    let layer_field = u32_at(set_layer + 17)?;
    let shape_layer_slot = u32_at(within(SET_SHAPE_LAYER, set_layer, 0x70)? + 10)?;
    let shape_site = within(SHAPE_SITE, start, 0x300)?;
    let create_shape = rel(image, shape_site + 1).filter(|&f| image.in_code(f))?;
    let shape = u32_at(shape_site + 31)?;
    let margin_site = within(MARGIN_SITE, start, 0x300)?;
    let kind = usize::from(image.code_at(margin_site + 3, 1)?[0]);
    let margins = rel(image, margin_site + 7).filter(|&m| image.contains(m))?;
    let release = image.unique_masked(&pattern(RELEASE_SITE))?;
    if u32_at(release + 3)? != world || u32_at(release + 10)? != shape || u32_at(release + 22)? != system {
        return None;
    }
    let destroy_shape_slot = u32_at(release + 39)?;
    if [layer_field, shape_layer_slot, destroy_shape_slot].iter().any(|&o| o > 0x1000) || shape != body + 8 {
        return None;
    }
    // SAFETY: each is the game's code where its own calls go, with the arguments its call sites give.
    Some(unsafe {
        Physics {
            body,
            shape,
            world,
            system,
            set_layer: std::mem::transmute::<usize, SetLayer>(set_layer),
            layer_field,
            shape_layer_slot,
            create_shape: std::mem::transmute::<usize, CreateShape>(create_shape),
            kind,
            margins,
            destroy_shape_slot,
        }
    })
}

pub(super) fn missing<T>(what: &str) -> Option<T> {
    log!("character: not found: {what}");
    None
}

/// Whether TruckersMP's client is in the game (its core module loaded).
pub(super) fn under_truckersmp() -> bool {
    // SAFETY: plain queries of the process's modules by name.
    unsafe { GetModuleHandleW(w!("core_ets2mp.dll")).is_ok() || GetModuleHandleW(w!("core_atsmp.dll")).is_ok() }
}

/// Where a RIP-relative displacement at `at` (four bytes, its instruction ending right after) points.
pub(super) fn rel(image: &Image, at: usize) -> Option<usize> {
    let b = image.code_at(at, 4)?;
    Some((at + 4).wrapping_add_signed(i32::from_le_bytes(b.try_into().ok()?) as isize))
}

/// A pattern written as hex bytes, `??` for any.
pub(super) fn pattern(text: &str) -> Vec<Option<u8>> {
    text.split_whitespace().map(|t| if t == "??" { None } else { u8::from_str_radix(t, 16).ok() }).collect()
}

pub(super) fn fits(bytes: &[u8], pattern: &[Option<u8>]) -> bool {
    bytes.len() >= pattern.len() && bytes.iter().zip(pattern).all(|(b, p)| p.is_none_or(|p| *b == p))
}

/// Reads a `T` at `at` in the game's memory, if it's readable there.
///
/// # Safety
/// `T` is plain data (any bytes are a valid `T`).
pub(super) unsafe fn read<T: Copy + Default>(at: usize) -> Option<T> {
    let mut value = T::default();
    let mut got = 0usize;
    // SAFETY: reads into `value`, its own size; the process's own memory, through the system's checked copy.
    let ok = unsafe {
        ReadProcessMemory(
            GetCurrentProcess(),
            at as *const _,
            (&mut value as *mut T).cast(),
            size_of::<T>(),
            Some(&mut got),
        )
    };
    (ok.is_ok() && got == size_of::<T>()).then_some(value)
}

