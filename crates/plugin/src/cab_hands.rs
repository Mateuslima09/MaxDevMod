//! The driver's right hand in the cab (owner 2026-12-28: "eating, smoking and drinking inside the cab"): what was had from the
//! backpack brought to the mouth by a hand of its own, with the skin, the tattoos or the sleeve of the person chosen, and the cigarette's
//! smoke. The arm, its movements and the things held are made by `tools/personagem/base/cabine` and come with the
//! people's files (`cabine/`): without them there's only the smoke. Drawn over the finished picture from the driver's
//! eyes, always through the same lens, in a picture of its own with its own depth.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use windows::Win32::Graphics::Direct3D::D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::IDXGISwapChain;
use windows::core::{Interface, s};

use crate::dirt_render::compile_shader;
use crate::log;
use westplay_shared::needs::{HAD_DRINK, HAD_FOOD, HAD_ITEMS, HAD_SMOKE};

type V3 = [f32; 3];
/// Three rows of four: a turn and a place.
type Place = [[f32; 4]; 3];

/// The movements' frames a second, and which they are in the arm's file.
const FPS: f32 = 15.0;
const SMOKES: usize = 0;
const DRINKS: usize = 1;
/// The most bones an arm has, what's held after them.
const BONES: usize = 24;
/// The cigarette among the things held.
const LIT: &str = "aceso";
/// A cigarette is this many breaths; how far it burns down.
const BREATH: f32 = 6.0;
const BREATHS: f32 = 4.0;
const BURNT: f32 = 0.55;
/// Its lit end from between the fingers, and where its paper begins, along it.
const TIP: f32 = 0.059;
/// The eyes look this much over the hand's middle.
const DOWN: f32 = 9.0;
/// Half of the lens's height, a metre away.
const LENS: f32 = 0.44;
/// The mouth from the eyes.
const MOUTH: V3 = [0.0, -0.13, -0.16];
/// How long it's waited for: the phone put away, the files read.
const WAITS: f32 = 6.0;
/// Seconds into the movements: each bite, and each sip.
const BITES: [f32; 3] = [1.55, 4.25, 6.95];
const SIPS: [f32; 2] = [2.1, 5.75];

// ---- The files ----------------------------------------------------------------------------------------------------

struct Mesh {
    vertices: Vec<u8>,
    indices: Vec<u16>,
}

struct Arm {
    bones: usize,
    /// The skin, the long sleeve, the hoodie's, and the arm's skin when neither's worn.
    parts: Vec<Mesh>,
    /// Each movement's frames, one after another: every bone's place and then what's held.
    moves: Vec<Vec<Place>>,
}

pub(crate) struct Thing {
    name: String,
    movement: usize,
    shine: f32,
    /// Its bottom and its top, along it.
    ends: [f32; 2],
    /// Its colour where bitten, if it's bitten.
    inside: [f32; 4],
    mesh: Mesh,
    /// [`ITEM_PICTURE`].
    texture: Vec<u8>,
}

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let (now, rest) = self.0.split_at_checked(n)?;
        self.0 = rest;
        Some(now)
    }
    fn word(&mut self) -> Option<usize> {
        self.take(4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize)
    }
    fn number(&mut self) -> Option<f32> {
        self.word().map(|w| f32::from_bits(w as u32)).filter(|n| n.is_finite())
    }
    /// `vertices` of `stride` bytes and `indices`, none past the last of them.
    fn mesh(&mut self, vertices: usize, stride: usize, indices: usize) -> Option<Mesh> {
        let kept = self.take(vertices.checked_mul(stride)?)?.to_vec();
        let words = self.take(indices.checked_mul(2)?)?;
        let indices: Vec<u16> = words.chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])).collect();
        self.take(indices.len() % 2 * 2)?;
        indices.iter().all(|&i| usize::from(i) < vertices).then_some(Mesh { vertices: kept, indices })
    }
}

const ARM_VERTEX: usize = 32;
pub(crate) const ITEM_VERTEX: usize = 24;
/// How wide a thing's picture is, and its levels (down to 4).
const ITEM_PICTURE: (u32, u32) = (512, 8);

fn read_arm(bytes: &[u8]) -> Option<Arm> {
    let mut file = Reader(bytes.strip_prefix(b"BRA1")?);
    let (bones, parts) = (file.word()?, file.word()?);
    if bones == 0 || bones >= BONES || parts != 4 {
        return None;
    }
    let parts = (0..parts)
        .map(|_| {
            let (vertices, indices) = (file.word()?, file.word()?);
            let mesh = file.mesh(vertices, ARM_VERTEX, indices)?;
            mesh.vertices.chunks_exact(ARM_VERTEX).all(|v| v[24..28].iter().all(|&b| usize::from(b) < bones)).then_some(mesh)
        })
        .collect::<Option<Vec<_>>>()?;
    let moves = (0..file.word()?.min(8))
        .map(|_| {
            let places = file.word()?.checked_mul(bones + 1)?;
            let all = file.take(places.checked_mul(24)?)?;
            let place = |b: &[u8]| -> Place {
                let n: [f32; 12] = std::array::from_fn(|i| {
                    f32::from(i16::from_le_bytes([b[i * 2], b[i * 2 + 1]])) / if i < 9 { 16_384.0 } else { 10_000.0 }
                });
                std::array::from_fn(|r| [n[r * 3], n[r * 3 + 1], n[r * 3 + 2], n[9 + r]])
            };
            (places > bones).then(|| all.chunks_exact(24).map(place).collect())
        })
        .collect::<Option<Vec<_>>>()?;
    (moves.len() == 4).then_some(Arm { bones, parts, moves })
}

/// The thing called `name` in the things' file.
fn read_item(bytes: &[u8], name: &str) -> Option<Thing> {
    let mut file = Reader(bytes.strip_prefix(b"ITE1")?);
    for _ in 0..file.word()?.min(64) {
        let called = String::from_utf8_lossy(file.take(16)?).trim_end_matches('\0').to_owned();
        let movement = file.word()?;
        let (shine, bottom, top) = (file.number()?, file.number()?, file.number()?);
        let inside = [file.number()?, file.number()?, file.number()?, file.number()?];
        let (vertices, indices, texture) = (file.word()?, file.word()?, file.word()?);
        let mesh = file.mesh(vertices, ITEM_VERTEX, indices)?;
        let texture = file.take(texture)?;
        if called == name {
            return (movement < 4 && texture.len() == levels(ITEM_PICTURE.0, ITEM_PICTURE.0, ITEM_PICTURE.1).map(|l| l.2).sum::<usize>()).then(|| Thing {
                name: called,
                movement,
                shine,
                ends: [bottom, top],
                inside,
                mesh,
                texture: texture.to_vec(),
            });
        }
    }
    None
}

/// Each level of a BC1 picture: its width, its height and its bytes.
fn levels(width: u32, height: u32, count: u32) -> impl Iterator<Item = (u32, u32, usize)> {
    (0..count).map(move |i| {
        let (w, h) = ((width >> i).max(1), (height >> i).max(1));
        (w, h, (w.div_ceil(4) * h.div_ceil(4) * 8) as usize)
    })
}

/// A BC1 picture and its levels.
struct Picture {
    width: u32,
    height: u32,
    count: u32,
    bytes: Vec<u8>,
}

/// A BC1 .dds as the characters' are, its levels over 2048 left out.
fn read_dds(bytes: &[u8]) -> Option<Picture> {
    let word = |at: usize| bytes.get(at..at + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    if bytes.get(..4)? != b"DDS " || bytes.get(84..88)? != b"DX10" || !matches!(word(128)?, 71 | 72) {
        return None;
    }
    let (height, width, count) = (word(12)?, word(16)?, word(28)?.clamp(1, 14));
    if !(4..=8192).contains(&width) || !(4..=8192).contains(&height) {
        return None;
    }
    let left_out = (0..count).find(|i| (width.max(height) >> i) <= 2048)?;
    let sizes: Vec<_> = levels(width, height, count).collect();
    let from = 148 + sizes[..left_out as usize].iter().map(|l| l.2).sum::<usize>();
    let long = sizes[left_out as usize..].iter().map(|l| l.2).sum::<usize>();
    let (width, height, _) = sizes[left_out as usize];
    Some(Picture { width, height, count: count - left_out, bytes: bytes.get(from..from + long)?.to_vec() })
}

/// Who's at the wheel: the files' prefix, and what's on their arm.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Driver {
    /// `wb`…, two letters.
    pub prefix: [u8; 2],
    pub skin: u8,
    /// 0 bare, 1 long sleeves, 2 the hoodie, 3 their own jacket; and their colour.
    pub sleeve: u8,
    pub colour: u8,
}

struct Loaded {
    who: Driver,
    arm: Arm,
    item: Thing,
    /// The skin's, and the sleeve's.
    skin: Picture,
    sleeve: Option<Picture>,
}

/// The sleeve of the one whose jacket is a part of them (`wh`).
pub(crate) const JACKET: u8 = 3;

fn folder() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("WestPlay").join("personagem"))
}

fn load(root: &Path, who: Driver, item: &str) -> Option<Loaded> {
    let prefix = std::str::from_utf8(&who.prefix).ok()?;
    let person = westplay_shared::CHARACTER_FOLDERS.iter().find(|(p, _)| *p == prefix)?.1;
    let read = |path: String| std::fs::read(root.join(path)).ok();
    let picture = |folder: &str, name: &str, of: u8| {
        let of = if of == 0 { String::new() } else { format!("_{of}") };
        read_dds(&read(format!("{folder}/{prefix}_{name}{of}.dds"))?)
    };
    let clothes = format!("model/westplay/{person}");
    Some(Loaded {
        who,
        arm: read_arm(&read(format!("cabine/{prefix}.bin"))?)?,
        item: read_item(&read("cabine/itens.bin".to_owned())?, item)?,
        skin: picture("cabine", "pele", who.skin)?,
        sleeve: match who.sleeve {
            1 => Some(picture(&clothes, "camisa", who.colour)?),
            2 => Some(picture(&clothes, "ac_moletom", who.colour)?),
            JACKET => Some(picture(&clothes, "player", 0)?),
            _ => None,
        },
    })
}

/// The thing called `name`, for the hand of one on foot (`held_draw`).
pub(crate) fn thing(name: &str) -> Option<Thing> {
    read_item(&std::fs::read(folder()?.join("cabine/itens.bin")).ok()?, name)
}

impl Thing {
    pub(crate) fn is_bitten(&self) -> bool {
        self.inside[3] > 0.5
    }
    pub(crate) fn shine(&self) -> f32 {
        self.shine
    }
    pub(crate) fn inside(&self) -> [f32; 4] {
        self.inside
    }
    pub(crate) fn top(&self) -> f32 {
        self.ends[1]
    }
    /// Up to where it's still there after so many bites of four on foot (along it).
    pub(crate) fn left_after(&self, bites: usize) -> f32 {
        if !self.is_bitten() || bites == 0 {
            return 9.0;
        }
        self.ends[1] - (self.ends[1] - self.ends[0]) * (0.08 + 0.13 * bites as f32)
    }
    pub(crate) fn upload(&self, device: &ID3D11Device) -> Result<(ID3D11Buffer, ID3D11Buffer, u32, ID3D11ShaderResourceView), String> {
        upload(device, &self.mesh, (ITEM_PICTURE.0, ITEM_PICTURE.0, ITEM_PICTURE.1, &self.texture))
    }
}

// ---- What's done, frame by frame ------------------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Heard {
    Open,
    Sip,
    Crunch,
    Bite,
    Chew,
}

/// A bit of smoke: its place from the eyes, how wide and how solid.
pub(crate) type Smoke = (V3, f32, f32);

struct Doing {
    kind: u32,
    item: &'static str,
    who: Driver,
    /// Seconds waited before it, and into it.
    waited: f32,
    at: Option<f32>,
    /// `None` while it's read.
    loaded: Arc<Mutex<Option<Option<Arc<Loaded>>>>>,
}

#[derive(Default)]
struct Hands {
    next: VecDeque<(u32, &'static str)>,
    doing: Option<Doing>,
}

static HANDS: Mutex<Option<Hands>> = Mutex::new(None);
/// What's to be drawn now: written on the game's thread, read at the present.
static SHOWN: Mutex<Option<(Instant, Shown)>> = Mutex::new(None);
const FRESH: Duration = Duration::from_millis(400);

#[derive(Clone)]
struct Shown {
    arm: Option<(Arc<Loaded>, f32)>,
    smoke: Vec<Smoke>,
}

/// What the word of the app's says was had: its kind and its name.
fn had(word: u32) -> Option<(u32, &'static str)> {
    let kind = word & 0xF;
    let item = HAD_ITEMS.get((word >> 4 & 0xF).checked_sub(1)? as usize)?;
    match kind {
        HAD_FOOD | HAD_DRINK => Some((kind, item)),
        HAD_SMOKE => Some((kind, LIT)),
        _ => None,
    }
}

/// Something had at the wheel, to be seen in the hand after what's there.
pub(crate) fn take(word: u32) {
    let Some(what) = had(word) else { return };
    let mut hands = HANDS.lock().unwrap_or_else(|e| e.into_inner());
    let hands = hands.get_or_insert_default();
    if hands.next.len() < 4 {
        hands.next.push_back(what);
    }
}

/// Nothing in the hand: out of the cab.
pub(crate) fn drop_all() {
    *HANDS.lock().unwrap_or_else(|e| e.into_inner()) = None;
    *SHOWN.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

/// Whether there's nothing in the hand, nor to come.
pub(crate) fn empty() -> bool {
    HANDS.lock().unwrap_or_else(|e| e.into_inner()).is_none()
}

/// What the cigarette does this frame.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Lit {
    /// Lit now.
    pub now: bool,
    /// Its lit end, from the eyes.
    pub tip: V3,
}

/// A frame on: `busy` with the phone out. The cigarette's if it's one, and what's heard.
pub(crate) fn frame(who: Driver, busy: bool, dt: f32) -> (Option<Lit>, Vec<Heard>) {
    let mut hands = HANDS.lock().unwrap_or_else(|e| e.into_inner());
    let Some(all) = hands.as_mut() else { return (None, Vec::new()) };
    if all.doing.is_none() {
        all.doing = all.next.pop_front().map(|(kind, item)| {
            log!("cab hands: {item}");
            let loaded = Arc::new(Mutex::new(None));
            let to = loaded.clone();
            let read = move || {
                let made = folder().and_then(|root| load(&root, who, item)).map(Arc::new);
                if made.is_none() {
                    log!("cab hands: no files for {item}");
                }
                *to.lock().unwrap_or_else(|e| e.into_inner()) = Some(made);
            };
            if std::thread::Builder::new().name("westplay-hands".into()).spawn(read).is_err() {
                *loaded.lock().unwrap_or_else(|e| e.into_inner()) = Some(None);
            }
            Doing { kind, item, who, waited: 0.0, at: None, loaded }
        });
    }
    let Some(doing) = all.doing.as_mut() else {
        *hands = None;
        return (None, Vec::new());
    };
    let (lit, heard, over) = doing.frame(busy, dt.clamp(0.0, 0.1));
    let arm = match (doing.at, doing.loaded.lock().unwrap_or_else(|e| e.into_inner()).as_ref()) {
        (Some(at), Some(Some(loaded))) if loaded.who == doing.who => Some((loaded.clone(), at)),
        _ => None,
    };
    if over {
        all.doing = None;
    }
    drop(hands);
    *SHOWN.lock().unwrap_or_else(|e| e.into_inner()) = arm.map(|arm| (Instant::now(), Shown { arm: Some(arm), smoke: Vec::new() }));
    (lit, heard)
}

/// The cigarette's smoke this frame, with the arm (after [`frame`]).
pub(crate) fn smoke(puffs: Vec<Smoke>) {
    let mut shown = SHOWN.lock().unwrap_or_else(|e| e.into_inner());
    match shown.as_mut() {
        Some((_, shown)) => shown.smoke = puffs,
        None if !puffs.is_empty() => *shown = Some((Instant::now(), Shown { arm: None, smoke: puffs })),
        None => {}
    }
}

impl Doing {
    fn frame(&mut self, busy: bool, dt: f32) -> (Option<Lit>, Vec<Heard>, bool) {
        let loaded = self.loaded.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let Some(at) = self.at else {
            self.waited += dt;
            let ready = loaded.is_some() && !busy;
            if !ready && self.waited < WAITS {
                return (None, Vec::new(), false);
            }
            self.at = Some(0.0);
            let canned = matches!(self.item, "refrigerante" | "energetico" | "cervejaLata" | "cervejaGarrafa");
            let lit = (self.kind == HAD_SMOKE).then(|| Lit { now: true, tip: self.tip(loaded.flatten().as_deref(), 0.0) });
            return (lit, if canned { vec![Heard::Open] } else { Vec::new() }, false);
        };
        let next = at + dt;
        self.at = Some(next);
        let passed = |mark: f32| at < mark && next >= mark;
        let mut heard = Vec::new();
        match self.kind {
            HAD_DRINK => heard.extend(SIPS.iter().filter(|&&s| passed(s)).map(|_| Heard::Sip)),
            HAD_FOOD => {
                for bite in BITES {
                    if passed(bite) {
                        heard.push(if self.item == "batata" { Heard::Crunch } else { Heard::Bite });
                    }
                    if passed(bite + 0.45) {
                        heard.push(Heard::Chew);
                    }
                }
            }
            _ => {}
        }
        let lasts = match self.kind {
            HAD_SMOKE => BREATH * BREATHS,
            HAD_DRINK => 8.0,
            _ => 9.2,
        };
        let lit = (self.kind == HAD_SMOKE).then(|| Lit { now: false, tip: self.tip(loaded.flatten().as_deref(), next) });
        (lit, heard, next >= lasts)
    }

    fn tip(&self, loaded: Option<&Loaded>, at: f32) -> V3 {
        let Some(loaded) = loaded else { return [0.24, -0.27, -0.52] };
        let held = places(&loaded.arm, SMOKES, at.rem_euclid(BREATH))[loaded.arm.bones];
        let along = TIP * burnt(at);
        std::array::from_fn(|r| held[r][3] + held[r][2] * along)
    }
}

/// How much of its paper is left, `at` seconds into the cigarette.
fn burnt(at: f32) -> f32 {
    1.0 - BURNT * (at / (BREATH * BREATHS)).clamp(0.0, 1.0)
}

/// Every bone's place and what's held's, `at` seconds into a movement, from the eyes as they look.
fn places(arm: &Arm, movement: usize, at: f32) -> Vec<Place> {
    let all = &arm.moves[movement];
    let (each, last) = (arm.bones + 1, all.len() / (arm.bones + 1) - 1);
    let frame = (at * FPS).clamp(0.0, last as f32);
    let (i, part) = ((frame as usize).min(last), frame.fract());
    let (s, c) = DOWN.to_radians().sin_cos();
    (0..each)
        .map(|b| {
            let (from, to) = (&all[i * each + b], &all[(i + 1).min(last) * each + b]);
            let m: Place = std::array::from_fn(|r| std::array::from_fn(|k| from[r][k] + (to[r][k] - from[r][k]) * part));
            [m[0], std::array::from_fn(|k| m[1][k] * c - m[2][k] * s), std::array::from_fn(|k| m[1][k] * s + m[2][k] * c)]
        })
        .collect()
}

/// Up to where what's eaten is still there, `at` seconds into it (along it), from its bottom to its top.
fn eaten(item: &Thing, at: f32) -> f32 {
    let bites = BITES.iter().filter(|&&b| at >= b).count() as f32;
    if item.inside[3] < 0.5 || bites == 0.0 {
        return 9.0;
    }
    item.ends[1] - (item.ends[1] - item.ends[0]) * (0.06 + 0.15 * bites)
}

// ---- Drawn ----------------------------------------------------------------------------------------------------------

const SHADER: &str = r#"
cbuffer HandCB : register(b0) {
    float4 gBone[72];  // each its three rows
    float4 gLens;      // x, y scale; z = near, w = 1 for a picture kept linear
    float4 gLight;     // toward it, w = the day's
    float4 gThing;     // shine, cut above this, its paper left, its end's glow
    float4 gInside;    // w = a thing held (not the arm)
};
Texture2D gColour : register(t0);
SamplerState gSmooth : register(s0);

struct ArmIn { float3 pos : POSITION; float4 normal : NORMAL; float2 uv : TEXCOORD0; uint4 bone : BLENDINDICES; float4 weight : BLENDWEIGHT; };
struct ItemIn { float3 pos : POSITION; float4 normal : NORMAL; float2 uv : TEXCOORD0; };
struct Out { float4 clip : SV_Position; float3 view : TEXCOORD0; float3 normal : TEXCOORD1; float2 uv : TEXCOORD2; float3 own : TEXCOORD3; };

float4 Clip(float3 v) { return float4(v.x * gLens.x, v.y * gLens.y, gLens.z, -v.z); }
float3 At(uint b, float4 p) { return float3(dot(gBone[b * 3], p), dot(gBone[b * 3 + 1], p), dot(gBone[b * 3 + 2], p)); }

Out ArmVS(ArmIn v) {
    Out o;
    float3 p = 0, n = 0;
    for (int i = 0; i < 4; i++) {
        p += At(v.bone[i], float4(v.pos, 1)) * v.weight[i];
        n += At(v.bone[i], float4(v.normal.xyz, 0)) * v.weight[i];
    }
    o.view = p; o.normal = n; o.clip = Clip(p); o.uv = v.uv; o.own = 0;
    return o;
}

Out ItemVS(ItemIn v) {
    Out o;
    float3 own = v.pos;
    if (own.z > 0) own.z *= gThing.z;
    o.view = At(23, float4(own, 1));
    o.normal = At(23, float4(v.normal.xyz, 0));
    o.clip = Clip(o.view); o.uv = v.uv; o.own = own;
    return o;
}

float4 HandPS(Out v, bool front : SV_IsFrontFace) : SV_Target {
    float3 n = normalize(v.normal);
    float3 colour = gColour.Sample(gSmooth, v.uv).rgb;
    float3 eye = normalize(-v.view);
    float shine = gThing.x;
    if (gInside.w > 0.5) {
        // Bitten: gone above a line of teeth, its inside seen where it was cut.
        float2 q = v.own.xy * 260.0;
        float teeth = 0.0035 * sin(q.x * 1.3 + 1.7 * sin(q.y)) + 0.0022 * sin(q.y * 2.1 + q.x) - 16.0 * dot(v.own.xy, v.own.xy) * step(0.5, gInside.w - 1.0);
        if (v.own.z > gThing.y + teeth) discard;
        if (!front && gThing.y < 5.0) {
            float grain = 0.82 + 0.18 * sin(q.x * 3.1 + sin(q.y * 4.3)) * sin(q.y * 3.7 + v.own.z * 900.0);
            colour = gInside.rgb * gInside.rgb * grain; n = normalize(eye + float3(0, 0.6, 0)); shine = 0;
        }
    }
    if (dot(n, eye) < 0) n = normalize(n - 1.02 * dot(n, eye) * eye);
    float key = saturate((dot(n, gLight.xyz) + 0.25) / 1.25);
    float sky = n.y * 0.5 + 0.5;
    float3 light = lerp(float3(0.20, 0.17, 0.15), float3(0.50, 0.54, 0.60), sky) + float3(0.78, 0.74, 0.67) * key;
    float3 half_way = normalize(eye + gLight.xyz);
    float bright = pow(saturate(dot(n, half_way)), 48.0) * shine * 0.5 + pow(1.0 - saturate(dot(n, eye)), 4.0) * (0.03 + 0.10 * shine);
    float3 seen = (colour * light + bright) * gLight.w;
    if (gThing.w > 0 && v.own.z > (0.055) * gThing.z) seen += float3(1.0, 0.16, 0.015) * gThing.w;
    seen = saturate(seen);
    if (gLens.w < 0.5) seen = pow(seen, 1.0 / 2.2);
    return float4(seen, 1);
}

struct PuffIn { float3 pos : POSITION; float3 round : TEXCOORD0; };
struct PuffOut { float4 clip : SV_Position; float3 round : TEXCOORD0; };
PuffOut PuffVS(PuffIn v) { PuffOut o; o.clip = Clip(v.pos); o.round = v.round; return o; }
float4 PuffPS(PuffOut v) : SV_Target {
    float a = saturate(1.0 - dot(v.round.xy, v.round.xy));
    a = a * a * v.round.z;
    float3 c = float3(0.82, 0.83, 0.86) * lerp(0.35, 1.0, gLight.w);
    if (gLens.w > 0.5) c = pow(c, 2.2);
    return float4(c * a, a);
}
"#;

#[repr(C)]
#[derive(Clone, Copy)]
struct Constants {
    bones: [Place; BONES],
    lens: [f32; 4],
    light: [f32; 4],
    thing: [f32; 4],
    inside: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Corner {
    at: V3,
    round: V3,
}

/// The most smoke drawn.
const PUFFS: usize = 128;

struct Kept {
    of: Arc<Loaded>,
    /// The arm's pieces worn, each with its picture; then what's held.
    arm: Vec<(ID3D11Buffer, ID3D11Buffer, u32, ID3D11ShaderResourceView)>,
    item: (ID3D11Buffer, ID3D11Buffer, u32, ID3D11ShaderResourceView),
}

/// The picture it's drawn in, and its depth; then with its edges smoothed.
struct Canvas {
    size: (u32, u32),
    colour: ID3D11Texture2D,
    target: ID3D11RenderTargetView,
    depth: ID3D11DepthStencilView,
    done: ID3D11Texture2D,
    view: ID3D11ShaderResourceView,
}

struct Renderer {
    device: ID3D11Device,
    arm_vs: ID3D11VertexShader,
    item_vs: ID3D11VertexShader,
    puff_vs: ID3D11VertexShader,
    ps: ID3D11PixelShader,
    puff_ps: ID3D11PixelShader,
    arm_layout: ID3D11InputLayout,
    item_layout: ID3D11InputLayout,
    puff_layout: ID3D11InputLayout,
    constants: ID3D11Buffer,
    puffs: ID3D11Buffer,
    solid: ID3D11BlendState,
    over: ID3D11BlendState,
    depth: ID3D11DepthStencilState,
    seen_only: ID3D11DepthStencilState,
    raster: ID3D11RasterizerState,
    smooth: ID3D11SamplerState,
    quad: Option<crate::handset::Quad>,
    kept: Option<Kept>,
    canvas: Option<Canvas>,
}

// SAFETY: used only on the game's render thread (Present), the lock only keeping it there.
unsafe impl Send for Renderer {}
static RENDERER: Mutex<Option<Result<Renderer, ID3D11Device>>> = Mutex::new(None);

fn said(e: windows::core::Error) -> String {
    e.to_string()
}
const NOTHING: &str = "nothing made";

/// A mesh and its picture as the device keeps them.
fn upload(device: &ID3D11Device, mesh: &Mesh, picture: (u32, u32, u32, &[u8])) -> Result<(ID3D11Buffer, ID3D11Buffer, u32, ID3D11ShaderResourceView), String> {
    // SAFETY: a live device; the data is as long as each description says (`levels`, checked as it was read).
    unsafe {
        let still = |data: *const std::ffi::c_void, long: usize, bind: D3D11_BIND_FLAG| {
            let desc = D3D11_BUFFER_DESC {
                ByteWidth: long as u32,
                Usage: D3D11_USAGE_IMMUTABLE,
                BindFlags: bind.0 as u32,
                ..Default::default()
            };
            let mut made = None;
            let first = D3D11_SUBRESOURCE_DATA { pSysMem: data, ..Default::default() };
            device.CreateBuffer(&desc, Some(&first), Some(&mut made)).map_err(said)?;
            Ok::<_, String>(made.ok_or(NOTHING)?)
        };
        let (width, height, count, bytes) = picture;
        let mut at = 0;
        let first: Vec<_> = levels(width, height, count)
            .map(|(w, _, long)| {
                let level = D3D11_SUBRESOURCE_DATA { pSysMem: bytes[at..at + long].as_ptr().cast(), SysMemPitch: w.div_ceil(4) * 8, SysMemSlicePitch: 0 };
                at += long;
                level
            })
            .collect();
        let desc = D3D11_TEXTURE2D_DESC {
            Width: width,
            Height: height,
            MipLevels: count,
            ArraySize: 1,
            Format: DXGI_FORMAT_BC1_UNORM_SRGB,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Usage: D3D11_USAGE_IMMUTABLE,
            BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
            ..Default::default()
        };
        let (mut texture, mut view) = (None, None);
        device.CreateTexture2D(&desc, Some(first.as_ptr()), Some(&mut texture)).map_err(said)?;
        device.CreateShaderResourceView(&texture.ok_or(NOTHING)?, None, Some(&mut view)).map_err(said)?;
        Ok((
            still(mesh.vertices.as_ptr().cast(), mesh.vertices.len(), D3D11_BIND_VERTEX_BUFFER)?,
            still(mesh.indices.as_ptr().cast(), mesh.indices.len() * 2, D3D11_BIND_INDEX_BUFFER)?,
            mesh.indices.len() as u32,
            view.ok_or(NOTHING)?,
        ))
    }
}

impl Renderer {
    fn new(device: &ID3D11Device) -> Result<Self, String> {
        // SAFETY: a live device; each blob's bytes are its own; every description and out-pointer is a local.
        unsafe {
            let bytes = |b: &windows::Win32::Graphics::Direct3D::ID3DBlob| {
                std::slice::from_raw_parts(b.GetBufferPointer() as *const u8, b.GetBufferSize())
            };
            let part = |name, format, at| D3D11_INPUT_ELEMENT_DESC {
                SemanticName: name,
                SemanticIndex: 0,
                Format: format,
                InputSlot: 0,
                AlignedByteOffset: at,
                InputSlotClass: D3D11_INPUT_PER_VERTEX_DATA,
                InstanceDataStepRate: 0,
            };
            let vertex = |entry, parts: &[D3D11_INPUT_ELEMENT_DESC]| {
                let code = compile_shader(SHADER, entry, s!("vs_4_0"))?;
                let (mut made, mut layout) = (None, None);
                device.CreateVertexShader(bytes(&code), None, Some(&mut made)).map_err(said)?;
                device.CreateInputLayout(parts, bytes(&code), Some(&mut layout)).map_err(said)?;
                Ok::<_, String>((made.ok_or(NOTHING)?, layout.ok_or(NOTHING)?))
            };
            let pixel = |entry| {
                let code = compile_shader(SHADER, entry, s!("ps_4_0"))?;
                let mut made = None;
                device.CreatePixelShader(bytes(&code), None, Some(&mut made)).map_err(said)?;
                Ok::<_, String>(made.ok_or(NOTHING)?)
            };
            let item = [
                part(s!("POSITION"), DXGI_FORMAT_R32G32B32_FLOAT, 0),
                part(s!("NORMAL"), DXGI_FORMAT_R8G8B8A8_SNORM, 12),
                part(s!("TEXCOORD"), DXGI_FORMAT_R32G32_FLOAT, 16),
            ];
            let arm = [
                item[0],
                item[1],
                item[2],
                part(s!("BLENDINDICES"), DXGI_FORMAT_R8G8B8A8_UINT, 24),
                part(s!("BLENDWEIGHT"), DXGI_FORMAT_R8G8B8A8_UNORM, 28),
            ];
            let puff = [item[0], part(s!("TEXCOORD"), DXGI_FORMAT_R32G32B32_FLOAT, 12)];
            let (arm_vs, arm_layout) = vertex(s!("ArmVS"), &arm)?;
            let (item_vs, item_layout) = vertex(s!("ItemVS"), &item)?;
            let (puff_vs, puff_layout) = vertex(s!("PuffVS"), &puff)?;
            let changing = |size: usize, bind: D3D11_BIND_FLAG| {
                let desc = D3D11_BUFFER_DESC {
                    ByteWidth: size as u32,
                    Usage: D3D11_USAGE_DYNAMIC,
                    BindFlags: bind.0 as u32,
                    CPUAccessFlags: D3D11_CPU_ACCESS_WRITE.0 as u32,
                    ..Default::default()
                };
                let mut made = None;
                device.CreateBuffer(&desc, None, Some(&mut made)).map_err(said)?;
                Ok::<_, String>(made.ok_or(NOTHING)?)
            };
            let blend = |on: bool| {
                let mut desc = D3D11_BLEND_DESC::default();
                desc.RenderTarget[0] = D3D11_RENDER_TARGET_BLEND_DESC {
                    BlendEnable: on.into(),
                    SrcBlend: D3D11_BLEND_ONE,
                    DestBlend: D3D11_BLEND_INV_SRC_ALPHA,
                    BlendOp: D3D11_BLEND_OP_ADD,
                    SrcBlendAlpha: D3D11_BLEND_ONE,
                    DestBlendAlpha: D3D11_BLEND_INV_SRC_ALPHA,
                    BlendOpAlpha: D3D11_BLEND_OP_ADD,
                    RenderTargetWriteMask: D3D11_COLOR_WRITE_ENABLE_ALL.0 as u8,
                };
                let mut made = None;
                device.CreateBlendState(&desc, Some(&mut made)).map_err(said)?;
                Ok::<_, String>(made.ok_or(NOTHING)?)
            };
            // Nearer is more (the depth is near / distance).
            let depth = |writes: D3D11_DEPTH_WRITE_MASK| {
                let desc = D3D11_DEPTH_STENCIL_DESC {
                    DepthEnable: true.into(),
                    DepthWriteMask: writes,
                    DepthFunc: D3D11_COMPARISON_GREATER,
                    ..Default::default()
                };
                let mut made = None;
                device.CreateDepthStencilState(&desc, Some(&mut made)).map_err(said)?;
                Ok::<_, String>(made.ok_or(NOTHING)?)
            };
            let (mut raster, mut smooth) = (None, None);
            let desc = D3D11_RASTERIZER_DESC {
                FillMode: D3D11_FILL_SOLID,
                CullMode: D3D11_CULL_NONE,
                FrontCounterClockwise: true.into(),
                DepthClipEnable: true.into(),
                MultisampleEnable: true.into(),
                ..Default::default()
            };
            device.CreateRasterizerState(&desc, Some(&mut raster)).map_err(said)?;
            let desc = D3D11_SAMPLER_DESC {
                Filter: D3D11_FILTER_ANISOTROPIC,
                AddressU: D3D11_TEXTURE_ADDRESS_WRAP,
                AddressV: D3D11_TEXTURE_ADDRESS_WRAP,
                AddressW: D3D11_TEXTURE_ADDRESS_WRAP,
                MaxAnisotropy: 4,
                MaxLOD: f32::MAX,
                ..Default::default()
            };
            device.CreateSamplerState(&desc, Some(&mut smooth)).map_err(said)?;
            Ok(Self {
                device: device.clone(),
                arm_vs,
                item_vs,
                puff_vs,
                ps: pixel(s!("HandPS"))?,
                puff_ps: pixel(s!("PuffPS"))?,
                arm_layout,
                item_layout,
                puff_layout,
                constants: changing(size_of::<Constants>(), D3D11_BIND_CONSTANT_BUFFER)?,
                puffs: changing(PUFFS * 6 * size_of::<Corner>(), D3D11_BIND_VERTEX_BUFFER)?,
                solid: blend(false)?,
                over: blend(true)?,
                depth: depth(D3D11_DEPTH_WRITE_MASK_ALL)?,
                seen_only: depth(D3D11_DEPTH_WRITE_MASK_ZERO)?,
                raster: raster.ok_or(NOTHING)?,
                smooth: smooth.ok_or(NOTHING)?,
                quad: None,
                kept: None,
                canvas: None,
            })
        }
    }

    fn keep(&mut self, of: &Arc<Loaded>) -> Result<(), String> {
        if self.kept.as_ref().is_some_and(|kept| Arc::ptr_eq(&kept.of, of)) {
            return Ok(());
        }
        self.kept = None;
        fn whole(p: &Picture) -> (u32, u32, u32, &[u8]) {
            (p.width, p.height, p.count, &p.bytes)
        }
        // The skin always; over it the sleeve, or the arm's skin.
        let second = match of.who.sleeve {
            1 | JACKET => (1, of.sleeve.as_ref()),
            2 => (2, of.sleeve.as_ref()),
            _ => (3, Some(&of.skin)),
        };
        let mut arm = Vec::new();
        for (part, picture) in [(0, Some(&of.skin)), second] {
            if let Some(picture) = picture.filter(|_| !of.arm.parts[part].indices.is_empty()) {
                arm.push(upload(&self.device, &of.arm.parts[part], whole(picture))?);
            }
        }
        let item = of.item.upload(&self.device)?;
        self.kept = Some(Kept { of: of.clone(), arm, item });
        Ok(())
    }

    fn canvas(&mut self, size: (u32, u32)) -> Result<(), String> {
        if self.canvas.as_ref().is_some_and(|c| c.size == size) {
            return Ok(());
        }
        self.canvas = None;
        // SAFETY: a live device; every description and out-pointer is a local.
        unsafe {
            let texture = |format, samples, bind: i32| {
                let desc = D3D11_TEXTURE2D_DESC {
                    Width: size.0,
                    Height: size.1,
                    MipLevels: 1,
                    ArraySize: 1,
                    Format: format,
                    SampleDesc: DXGI_SAMPLE_DESC { Count: samples, Quality: 0 },
                    Usage: D3D11_USAGE_DEFAULT,
                    BindFlags: bind as u32,
                    ..Default::default()
                };
                let mut made = None;
                self.device.CreateTexture2D(&desc, None, Some(&mut made)).map_err(said)?;
                Ok::<_, String>(made.ok_or(NOTHING)?)
            };
            let colour = texture(DXGI_FORMAT_R8G8B8A8_UNORM, 4, D3D11_BIND_RENDER_TARGET.0)?;
            let deep = texture(DXGI_FORMAT_D32_FLOAT, 4, D3D11_BIND_DEPTH_STENCIL.0)?;
            let done = texture(DXGI_FORMAT_R8G8B8A8_UNORM, 1, D3D11_BIND_SHADER_RESOURCE.0)?;
            let (mut target, mut depth, mut view) = (None, None, None);
            self.device.CreateRenderTargetView(&colour, None, Some(&mut target)).map_err(said)?;
            self.device.CreateDepthStencilView(&deep, None, Some(&mut depth)).map_err(said)?;
            self.device.CreateShaderResourceView(&done, None, Some(&mut view)).map_err(said)?;
            self.canvas = Some(Canvas {
                size,
                colour,
                target: target.ok_or(NOTHING)?,
                depth: depth.ok_or(NOTHING)?,
                done,
                view: view.ok_or(NOTHING)?,
            });
        }
        Ok(())
    }

    /// Its picture (`size` across) made and put over the swap chain's, in the middle `across` of it.
    ///
    /// # Safety
    /// As [`Self::paint`]; the swap chain of this device.
    #[allow(clippy::too_many_arguments)]
    unsafe fn draw(&mut self, context: &ID3D11DeviceContext, swapchain: &IDXGISwapChain, size: (u32, u32), across: f32, shown: &Shown, daylight: f32, linear: bool) -> Result<(), String> {
        // SAFETY: the caller's contract.
        unsafe {
            self.paint(context, size, shown, daylight, linear)?;
            if self.quad.is_none() {
                self.quad = Some(crate::handset::Quad::new(&self.device).map_err(said)?);
            }
            let (Some(quad), Some(canvas)) = (&self.quad, &self.canvas) else { return Ok(()) };
            quad.draw(&self.device, context, swapchain, &canvas.view, [-across, 1.0, across, -1.0]).map_err(said)
        }
    }

    /// Draws it in its own picture, `size` across.
    ///
    /// # Safety
    /// The device's live immediate context, on its thread.
    unsafe fn paint(&mut self, context: &ID3D11DeviceContext, size: (u32, u32), shown: &Shown, daylight: f32, linear: bool) -> Result<(), String> {
        self.canvas(size)?;
        if let Some((loaded, _)) = &shown.arm {
            self.keep(loaded)?;
        }
        let Some(canvas) = &self.canvas else { return Ok(()) };
        const NEAR: f32 = 0.02;
        let mut constants = Constants {
            bones: [[[0.0; 4]; 3]; BONES],
            lens: [size.1 as f32 / size.0 as f32 / LENS, 1.0 / LENS, NEAR, f32::from(u8::from(linear))],
            light: [-0.42, 0.80, 0.43, 0.10 + 0.90 * daylight.clamp(0.0, 1.0)],
            thing: [0.08, 9.0, 1.0, 0.0],
            inside: [0.0; 4],
        };
        // SAFETY: the caller's contract; the game's state is put back by the guard; each buffer is as long as written.
        unsafe {
            let fill = |buffer: &ID3D11Buffer, data: *const u8, long: usize| {
                let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
                context.Map(buffer, 0, D3D11_MAP_WRITE_DISCARD, 0, Some(&mut mapped)).map_err(said)?;
                std::ptr::copy_nonoverlapping(data, mapped.pData.cast::<u8>(), long);
                context.Unmap(buffer, 0);
                Ok::<_, String>(())
            };
            let _state = crate::d3d::D3dStateGuard::save(context);
            context.ClearRenderTargetView(&canvas.target, &[0.0; 4]);
            context.ClearDepthStencilView(&canvas.depth, D3D11_CLEAR_DEPTH.0, 0.0, 0);
            context.RSSetViewports(Some(&[D3D11_VIEWPORT { Width: size.0 as f32, Height: size.1 as f32, MaxDepth: 1.0, ..Default::default() }]));
            context.OMSetRenderTargets(Some(&[Some(canvas.target.clone())]), &canvas.depth);
            context.RSSetState(&self.raster);
            context.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            context.VSSetConstantBuffers(0, Some(&[Some(self.constants.clone())]));
            context.PSSetConstantBuffers(0, Some(&[Some(self.constants.clone())]));
            context.PSSetSamplers(0, Some(&[Some(self.smooth.clone())]));
            context.PSSetShader(&self.ps, None);
            context.OMSetBlendState(&self.solid, None, 0xFFFF_FFFF);
            context.OMSetDepthStencilState(&self.depth, 0);
            let draw = |(vertices, indices, count, picture): &(ID3D11Buffer, ID3D11Buffer, u32, ID3D11ShaderResourceView), stride: usize| {
                let (stride, offset) = (stride as u32, 0u32);
                context.IASetVertexBuffers(0, 1, Some(&Some(vertices.clone())), Some(&stride), Some(&offset));
                context.IASetIndexBuffer(indices, DXGI_FORMAT_R16_UINT, 0);
                context.PSSetShaderResources(0, Some(&[Some(picture.clone())]));
                context.DrawIndexed(*count, 0, 0);
            };
            if let (Some((loaded, at)), Some(kept)) = (&shown.arm, &self.kept) {
                let item = &loaded.item;
                let cigarette = item.movement == SMOKES;
                let within = if cigarette { at.rem_euclid(BREATH) } else { *at };
                let all = places(&loaded.arm, item.movement, within);
                constants.bones[..loaded.arm.bones].copy_from_slice(&all[..loaded.arm.bones]);
                constants.bones[BONES - 1] = all[loaded.arm.bones];
                fill(&self.constants, (&raw const constants).cast(), size_of::<Constants>())?;
                context.IASetInputLayout(&self.arm_layout);
                context.VSSetShader(&self.arm_vs, None);
                for piece in &kept.arm {
                    draw(piece, ARM_VERTEX);
                }
                // Drawn on, it glows.
                let drawn = 1.0 - ((within - 3.6).abs() / 0.6).clamp(0.0, 1.0);
                constants.thing = if cigarette { [0.0, 9.0, burnt(*at), 0.22 + 0.7 * drawn] } else { [item.shine, eaten(item, *at), 1.0, 0.0] };
                constants.inside = [item.inside[0], item.inside[1], item.inside[2], 1.0];
                fill(&self.constants, (&raw const constants).cast(), size_of::<Constants>())?;
                context.IASetInputLayout(&self.item_layout);
                context.VSSetShader(&self.item_vs, None);
                draw(&kept.item, ITEM_VERTEX);
            } else {
                fill(&self.constants, (&raw const constants).cast(), size_of::<Constants>())?;
            }
            let corners: Vec<Corner> = shown
                .smoke
                .iter()
                .filter(|(at, half, _)| at[2] < -0.05 - half * 0.2)
                .take(PUFFS)
                .flat_map(|&(at, half, solid)| {
                    // Thinner right before the eyes.
                    let solid = solid * ((-at[2] - 0.08) / 0.25).clamp(0.0, 1.0);
                    [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]]
                        .map(|[x, y]| Corner { at: [at[0] + x * half, at[1] + y * half, at[2]], round: [x, y, solid] })
                })
                .collect();
            if !corners.is_empty() {
                fill(&self.puffs, corners.as_ptr().cast(), corners.len() * size_of::<Corner>())?;
                context.OMSetBlendState(&self.over, None, 0xFFFF_FFFF);
                context.OMSetDepthStencilState(&self.seen_only, 0);
                context.IASetInputLayout(&self.puff_layout);
                context.VSSetShader(&self.puff_vs, None);
                context.PSSetShader(&self.puff_ps, None);
                let (stride, offset) = (size_of::<Corner>() as u32, 0u32);
                context.IASetVertexBuffers(0, 1, Some(&Some(self.puffs.clone())), Some(&stride), Some(&offset));
                context.Draw(corners.len() as u32, 0);
            }
            context.PSSetShaderResources(0, Some(&[None]));
            context.OMSetRenderTargets(Some(&[None]), None);
            context.ResolveSubresource(&canvas.done, 0, &canvas.colour, 0, DXGI_FORMAT_R8G8B8A8_UNORM);
        }
        Ok(())
    }
}

/// Over the finished picture, while there's something in the hand and the cab is what's seen.
///
/// # Safety
/// The game's live swap chain, on its render thread inside Present.
pub unsafe fn on_present(swapchain: *mut std::ffi::c_void) {
    let shown = SHOWN.lock().unwrap_or_else(|e| e.into_inner()).as_ref().filter(|(when, _)| when.elapsed() < FRESH).map(|(_, shown)| shown.clone());
    let Some(shown) = shown else {
        // Its pictures let go once it's over.
        if let Ok(mut renderer) = RENDERER.try_lock()
            && let Some(Ok(made)) = renderer.as_mut()
        {
            (made.kept, made.canvas) = (None, None);
        }
        return;
    };
    if crate::telemetry::paused() || crate::character::walking() || crate::float_screen::camera_outside_cab() {
        return;
    }
    let daylight = crate::bridge::get().map_or(1.0, |b| crate::brake_smoke::daylight_now(b));
    // SAFETY: the caller's contract.
    unsafe {
        let Some(swapchain) = IDXGISwapChain::from_raw_borrowed(&swapchain) else { return };
        let Ok(device) = swapchain.GetDevice::<ID3D11Device>() else { return };
        let mut renderer = RENDERER.lock().unwrap_or_else(|e| e.into_inner());
        let same = match renderer.as_ref() {
            Some(Ok(made)) => made.device == device,
            Some(Err(failed)) => *failed == device,
            None => false,
        };
        if !same {
            *renderer = Some(Renderer::new(&device).map_err(|error| {
                log!("cab hands: not drawn ({error})");
                device.clone()
            }));
        }
        let Some(Ok(made)) = renderer.as_mut() else { return };
        let (Ok(context), Ok(desc)) = (device.GetImmediateContext(), swapchain.GetDesc()) else { return };
        let (width, height) = (desc.BufferDesc.Width, desc.BufferDesc.Height);
        if width < 64 || height < 64 {
            return;
        }
        // As wide as 16:9 in the middle of the picture (no more on a wide or triple screen), no taller than 1440.
        let tall = height.min(1440);
        let wide = (width as f32 / height as f32).min(16.0 / 9.0);
        let across = wide / (width as f32 / height as f32);
        let linear = crate::handset::view_format(desc.BufferDesc.Format) == DXGI_FORMAT_B8G8R8A8_UNORM_SRGB;
        let mut drawn = Ok(());
        crate::dirt_render::while_drawing(|| {
            drawn = made.draw(&context, swapchain, ((tall as f32 * wide) as u32, tall), across, &shown, daylight, linear);
        });
        if let Err(error) = drawn {
            log!("cab hands: not drawn ({error})");
            *renderer = Some(Err(device));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use westplay_shared::needs::had_word;

    fn doing(item: &str) -> Doing {
        let (kind, item) = had(had_word(item)).unwrap();
        let who = Driver { prefix: *b"wb", skin: 0, sleeve: 0, colour: 0 };
        Doing { kind, item, who, waited: 0.0, at: None, loaded: Arc::new(Mutex::new(Some(None))) }
    }

    fn heard(item: &str) -> (Vec<Heard>, f32) {
        let (mut doing, mut all, mut frames) = (doing(item), Vec::new(), 0);
        loop {
            let (_, heard, over) = doing.frame(false, 1.0 / 60.0);
            all.extend(heard);
            frames += 1;
            if over {
                return (all, frames as f32 / 60.0);
            }
            assert!(frames < 60 * 60);
        }
    }

    #[test]
    fn each_thing_is_told_apart_and_heard() {
        for item in HAD_ITEMS {
            let (kind, name) = had(had_word(item)).unwrap();
            assert_eq!(name, if kind == HAD_SMOKE { LIT } else { item });
        }
        assert_eq!(had(had_word("nada")), None);
        assert_eq!(heard("agua").0, [Heard::Sip; 2]);
        assert_eq!(heard("energetico").0, [Heard::Open, Heard::Sip, Heard::Sip]);
        assert_eq!(heard("coxinha").0, [Heard::Bite, Heard::Chew].repeat(3));
        assert_eq!(heard("batata").0[0], Heard::Crunch);
        let (sounds, lasts) = heard("cigarro");
        assert!(sounds.is_empty() && (lasts - 24.0).abs() < 0.2, "{lasts}");
    }

    #[test]
    fn it_waits_for_the_phone_but_not_for_ever() {
        let mut doing = doing("agua");
        for _ in 0..60 * 5 {
            doing.frame(true, 1.0 / 60.0);
        }
        assert_eq!(doing.at, None);
        for _ in 0..60 * 2 {
            doing.frame(true, 1.0 / 60.0);
        }
        assert!(doing.at.is_some());
    }

    #[test]
    fn a_broken_file_is_nothing() {
        assert!(read_arm(b"BRA1\x01\0\0\0\x04\0\0\0\xff\xff\xff\xff").is_none());
        assert!(read_item(b"ITE1\x02\0\0\0abc", "cafe").is_none());
        assert!(read_dds(&[0; 200]).is_none());
    }

    /// Every person's arm with everything held, drawn on the processor from this PC's files: `MAOS=<folder>` writes some
    /// (RGBA, premultiplied, 960 x 540).
    #[test]
    #[ignore]
    fn every_hand_with_everything_held() {
        use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_WARP;
        let root = std::env::var_os("MAOS_DE").map(PathBuf::from).or_else(folder).unwrap();
        let out = std::env::var("MAOS").ok();
        let (mut device, mut context) = (None, None);
        // SAFETY: a device of the test's own, everything made on it here.
        unsafe {
            D3D11CreateDevice(None, D3D_DRIVER_TYPE_WARP, Default::default(), D3D11_CREATE_DEVICE_FLAG(0), None, D3D11_SDK_VERSION, Some(&mut device), None, Some(&mut context)).unwrap();
        }
        let (device, context) = (device.unwrap(), context.unwrap());
        let mut made = Renderer::new(&device).unwrap();
        let mut show = |name: String, who: Driver, item: &str, at: f32, smoke: Vec<Smoke>| {
            let loaded = Arc::new(load(&root, who, item).unwrap_or_else(|| panic!("{who:?} {item}")));
            let shown = Shown { arm: Some((loaded, at)), smoke };
            // SAFETY: the test's own device and pictures.
            let all: Vec<u8> = unsafe {
                made.paint(&context, (960, 540), &shown, 1.0, false).unwrap();
                let done = &made.canvas.as_ref().unwrap().done;
                let mut desc = D3D11_TEXTURE2D_DESC::default();
                done.GetDesc(&mut desc);
                (desc.Usage, desc.BindFlags, desc.CPUAccessFlags) = (D3D11_USAGE_STAGING, 0, D3D11_CPU_ACCESS_READ.0 as u32);
                let mut copy = None;
                device.CreateTexture2D(&desc, None, Some(&mut copy)).unwrap();
                let copy = copy.unwrap();
                context.CopyResource(&copy, done);
                let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
                context.Map(&copy, 0, D3D11_MAP_READ, 0, Some(&mut mapped)).unwrap();
                let rows = (0..540).flat_map(|y| std::slice::from_raw_parts(mapped.pData.cast::<u8>().add(y * mapped.RowPitch as usize), 960 * 4).to_vec()).collect();
                context.Unmap(&copy, 0);
                rows
            };
            let seen = all.chunks_exact(4).filter(|p| p[3] > 128).count();
            if let Some(out) = &out {
                std::fs::write(format!("{out}/{name}.rgba"), &all).unwrap();
            }
            seen
        };
        for (prefix, _) in westplay_shared::CHARACTER_FOLDERS {
            let prefix: [u8; 2] = prefix.as_bytes().try_into().unwrap();
            let name = String::from_utf8(prefix.to_vec()).unwrap();
            for sleeve in if name == "wb" { 0..3u8 } else { 0..1 } {
                let who = Driver { prefix, skin: 0, sleeve: if name == "wh" { JACKET } else { sleeve }, colour: 0 };
                for (item, at) in [(LIT, 2.0), (LIT, 3.6), ("cafe", 1.0), ("cafe", 2.8), ("coxinha", 0.95), ("coxinha", 3.0)] {
                    let seen = show(format!("{name}{sleeve}_{item}_{}", (at * 10.0) as u32), who, item, at, Vec::new());
                    assert!((8_000..300_000).contains(&seen), "{name} {sleeve} {item} {at}: {seen}");
                }
                assert!(show(format!("{name}{sleeve}_antes"), who, "agua", 0.0, Vec::new()) < 6_000, "{name}: in sight before it's raised");
            }
        }
        let who = Driver { prefix: *b"wx", skin: 0, sleeve: 0, colour: 0 };
        for item in HAD_ITEMS.into_iter().filter(|i| *i != "cigarro") {
            show(format!("item_{item}"), who, item, 1.0, Vec::new());
            show(format!("item_{item}_meio"), who, item, 5.9, Vec::new());
        }
    }
}
