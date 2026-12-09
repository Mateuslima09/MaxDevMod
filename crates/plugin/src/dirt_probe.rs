//! Sondagem da sujeira (fase 0 de `docs/sujeira/ESTUDO.md`): which of the game's pixel shaders draw the player's
//! truck and trailers, so the next phase can tell paint from chrome, plastic, rubber, glass and lights by the shader a
//! piece is drawn with: that works on any truck, locked (encrypted) mods included, because mods can't bring shaders of
//! their own and everything reaches the GPU decrypted.
//!
//! Changes nothing on screen. It notes:
//! - every pixel shader the game makes (`CreatePixelShader`): a hash of its bytecode and, from its reflection, the
//!   names of its textures and constant buffers (if the game kept them);
//! - for each draw of a tagged truck/trailer piece (`dirt_render::tag_current_draw`): that shader, whether a body or
//!   a wheel, which unit, and (a few times per shader) its bound textures' kind, format and size;
//! - one frame in [`SAMPLE_EVERY_FRAMES`], every draw of the main G-buffer pass by shader (the whole scene's
//!   catalogue: which shaders are only ever on the truck), and the G-buffer's targets' formats once;
//!
//! and writes a summary to the log every [`REPORT_EVERY`] when it has something new, so the support report carries it.

use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

use windows::Win32::Graphics::Direct3D::Fxc::D3DReflect;
use windows::Win32::Graphics::Direct3D11::{
    D3D11_SHADER_DESC, D3D11_SHADER_INPUT_BIND_DESC, D3D11_SHADER_RESOURCE_VIEW_DESC, D3D11_TEXTURE2D_DESC,
    ID3D11DeviceContext, ID3D11PixelShader, ID3D11RenderTargetView, ID3D11ShaderReflection,
    ID3D11ShaderResourceView, ID3D11Texture2D,
};
use windows::core::Interface;

use crate::log;

/// One frame in this many, the whole G-buffer pass is counted by shader.
const SAMPLE_EVERY_FRAMES: u64 = 600;
/// How often the summary is logged (when something changed).
const REPORT_EVERY: Duration = Duration::from_secs(90);
/// How many times per shader its bound textures are looked at.
const TEXTURE_LOOKS: u32 = 3;
/// The most shaders listed in one summary.
const REPORT_MOST: usize = 48;

/// Whether the probe's summaries and sampling run (its switch on the Launcher's admin screen).
fn reporting() -> bool {
    crate::probes::on(crate::probes::Probe::Dirt)
}

/// FNV-1a 64 of a shader's bytecode: the same shader gives the same hash on every PC and every run.
pub fn hash_bytecode(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in bytes {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

#[derive(Default)]
struct ShaderSeen {
    /// Its textures/buffers by name, from reflection (empty: stripped or not reflected).
    names: String,
    /// Draws of truck/trailer bodies and of wheels with it.
    body_draws: u64,
    wheel_draws: u64,
    /// Which units it drew (bit 0 = truck, 1.. = trailers).
    units: u8,
    /// Draws in the sampled whole-scene frames (truck or not).
    scene_draws: u64,
    /// Its bound textures as last looked at, and how many times they were.
    textures: String,
    texture_looks: u32,
    /// Cached `textures.contains(", ")`: avoids scanning the string on every scene draw call.
    multi_texture: bool,
}

#[derive(Default)]
struct Probe {
    /// Live shader objects (their address) → their hash.
    by_object: HashMap<usize, u64>,
    /// By hash: what was seen.
    shaders: HashMap<u64, ShaderSeen>,
    /// Truck/trailer draws whose shader wasn't made while we watched (made before the hooks).
    unknown_draws: u64,
    gbuffer_formats: Option<String>,
    /// Untagged G-buffer draws looked at for a vehicle material (fase 1): tagged by it, refused (a shader seen but not
    /// a truck body's), or with a shader never seen; since the last summary.
    material_tagged: u64,
    material_refused: u64,
    material_unknown: u64,
    /// Draws not matched to a piece with their pivot in the truck's box (Ver peças on): why → count and a pivot
    /// (truck-local, height over the ground).
    truck_misses: HashMap<String, (u64, [f32; 3])>,
    /// Draws pivoting by an SDK hub (Ver peças on): how they came out, and the tests' values, → count.
    wheel_outcomes: HashMap<String, u64>,
    changed: bool,
    last_report: Option<Instant>,
}

static PROBE: LazyLock<Mutex<Probe>> = LazyLock::new(|| Mutex::new(Probe::default()));
static FRAME: AtomicU64 = AtomicU64::new(0);
static SAMPLING: AtomicBool = AtomicBool::new(false);
static HAS_LEARNED_MATERIALS: AtomicBool = AtomicBool::new(false);

/// Fast lock-free check: whether at least one vehicle shader has been learned yet.
#[inline]
pub fn has_learned_materials() -> bool {
    HAS_LEARNED_MATERIALS.load(Ordering::Relaxed)
}

/// Truck/trailer body draws a shader must have had (matched by geometry) to count as a vehicle material.
const MATERIAL_DRAWS: u64 = 64;

/// Whether the pixel shader `shader` (a live object's address) is one the game draws truck and trailer bodies with:
/// it drew matched body pieces often and samples at least 2 textures (the model's flat shadow samples one, and it
/// must never be taken for the truck). Fase 1 of the dirt (docs/sujeira/ESTUDO.md §3.1): a piece the geometry missed
/// (a mod's cab) is still recognised by the material it is drawn with.
/// Drawn more on matched wheels than bodies, it is a tyre's (a mod trailer's tyre rubber, also its mudguards' rubber
/// lips: owner's video 2026-12-04, a tread black in Ver peças when its draw missed the geometry for a frame): `Some(true)`,
/// a wheel. Otherwise `Some(false)`, a body; `None`: not a vehicle material.
pub fn vehicle_material(shader: usize) -> Option<bool> {
    if shader == 0 || !HAS_LEARNED_MATERIALS.load(Ordering::Relaxed) {
        return None;
    }
    let mut probe = PROBE.lock().unwrap_or_else(|e| e.into_inner());
    let Some(hash) = probe.by_object.get(&shader).copied() else {
        probe.material_unknown += 1;
        return None;
    };
    let kind = probe.shaders.get(&hash).and_then(|seen| {
        if !seen.multi_texture {
            None
        } else if seen.body_draws >= MATERIAL_DRAWS && seen.body_draws >= seen.wheel_draws {
            Some(false)
        } else if seen.wheel_draws >= MATERIAL_DRAWS {
            Some(true)
        } else {
            None
        }
    });
    if kind.is_some() {
        probe.material_tagged += 1;
    } else {
        probe.material_refused += 1;
    }
    kind
}

/// A draw of the main G-buffer pass not matched to a piece, its pivot at `pivot` in the truck's box: noted by why.
pub fn note_truck_miss(why: &str, pivot: [f32; 3]) {
    if !reporting() {
        return;
    }
    let mut probe = PROBE.lock().unwrap_or_else(|e| e.into_inner());
    if probe.truck_misses.len() >= 120 && !probe.truck_misses.contains_key(why) {
        return;
    }
    probe.truck_misses.entry(why.to_string()).or_insert((0, pivot)).0 += 1;
}

/// A draw pivoting by a hub, Ver peças on: what it was taken for and why (the report counts them).
pub fn note_wheel_outcome(key: String) {
    if !reporting() {
        return;
    }
    let mut probe = PROBE.lock().unwrap_or_else(|e| e.into_inner());
    if probe.wheel_outcomes.len() >= 400 && !probe.wheel_outcomes.contains_key(&key) {
        return;
    }
    *probe.wheel_outcomes.entry(key).or_insert(0) += 1;
}

/// The key a shader made before the hooks gets (its bytecode was never seen): its object's address, marked.
fn unseen_key(shader: usize) -> u64 {
    (1u64 << 63) | shader as u64
}

/// Called after the game's `CreatePixelShader` made `shader` from `bytecode`.
pub fn on_pixel_shader_created(bytecode: &[u8], shader: usize) {
    if shader == 0 || bytecode.is_empty() {
        return;
    }
    let hash = hash_bytecode(bytecode);
    // The names only for the log's summaries (their switch on): the material's test needs only the hash.
    let names = if reporting() { reflect_names(bytecode) } else { String::new() };
    let mut probe = PROBE.lock().unwrap_or_else(|e| e.into_inner());
    probe.by_object.insert(shader, hash);
    probe.shaders.entry(hash).or_insert_with(|| ShaderSeen { names, ..ShaderSeen::default() });
}

/// Its textures, samplers and constant buffers by name and slot (`t0 texture_base`, `b1 ...`), as far as the shader
/// still says them.
fn reflect_names(bytecode: &[u8]) -> String {
    // SAFETY: `bytecode` is a whole shader's bytecode (the game's, which the driver just took); the reflection object
    // is released when it goes out of scope; the strings it gives live as long as it does and are read before.
    unsafe {
        let mut raw: *mut c_void = std::ptr::null_mut();
        if D3DReflect(bytecode.as_ptr() as *const c_void, bytecode.len(), &ID3D11ShaderReflection::IID, &mut raw)
            .is_err()
            || raw.is_null()
        {
            return String::new();
        }
        let reflection = ID3D11ShaderReflection::from_raw(raw);
        let mut desc = D3D11_SHADER_DESC::default();
        if reflection.GetDesc(&mut desc).is_err() {
            return String::new();
        }
        let mut out = Vec::new();
        for i in 0..desc.BoundResources {
            let mut bind = D3D11_SHADER_INPUT_BIND_DESC::default();
            if reflection.GetResourceBindingDesc(i, &mut bind).is_err() {
                continue;
            }
            let kind = match bind.Type.0 {
                0 => 'b',
                2 => 't',
                3 => 's',
                _ => 'u',
            };
            let name = if bind.Name.is_null() { String::new() } else { bind.Name.to_string().unwrap_or_default() };
            out.push(format!("{kind}{} {name}", bind.BindPoint));
        }
        let mut text = out.join(", ");
        text.truncate(220);
        text
    }
}

/// Called each `Present`: counts frames and picks the sampled ones.
pub fn on_present() {
    let frame = FRAME.fetch_add(1, Ordering::Relaxed) + 1;
    // The whole-scene sampling and the summaries are the probe's (its switch, the Launcher's admin screen, off by
    // default); the shaders' table stays, the dirt's material test reads it.
    if !reporting() {
        SAMPLING.store(false, Ordering::Relaxed);
        return;
    }
    SAMPLING.store(frame.is_multiple_of(SAMPLE_EVERY_FRAMES), Ordering::Relaxed);
    let mut probe = PROBE.lock().unwrap_or_else(|e| e.into_inner());
    let due = probe.last_report.is_none_or(|t| t.elapsed() >= REPORT_EVERY);
    if (probe.changed
        || probe.material_tagged + probe.material_refused + probe.material_unknown > 0
        || !probe.truck_misses.is_empty())
        && due
    {
        probe.changed = false;
        probe.last_report = Some(Instant::now());
        report(&probe);
        probe.material_tagged = 0;
        probe.material_refused = 0;
        probe.material_unknown = 0;
        probe.truck_misses.clear();
        probe.wheel_outcomes.clear();
    }
}

/// Whether this frame's whole G-buffer pass is being counted (cheap: the draw hooks ask on every draw).
pub fn sampling() -> bool {
    SAMPLING.load(Ordering::Relaxed)
}

/// A draw of the sampled frame's main G-buffer pass (any object).
///
/// # Safety
/// `context` is the game's live immediate context, inside its draw call.
pub unsafe fn on_scene_draw(context: &ID3D11DeviceContext) {
    // SAFETY: as this function's contract says.
    let shader = unsafe { current_pixel_shader(context) };
    let mut probe = PROBE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(hash) = probe.by_object.get(&shader).copied()
        && let Some(seen) = probe.shaders.get_mut(&hash)
    {
        seen.scene_draws += 1;
    }
}

/// # Safety
/// `context` is a live device context.
unsafe fn current_pixel_shader(context: &ID3D11DeviceContext) -> usize {
    let mut ps: Option<ID3D11PixelShader> = None;
    // SAFETY: as this function's contract says; the out-parameter takes a reference we drop at once.
    unsafe { context.PSGetShader(&mut ps, None, None) };
    ps.map_or(0, |p| p.as_raw() as usize)
}

/// A truck/trailer piece's draw, right before it is tagged: `shader` is the game's pixel shader for it.
///
/// # Safety
/// `context` is the game's live immediate context inside the piece's draw; `rtvs` its bound render targets.
pub unsafe fn on_vehicle_draw(
    context: &ID3D11DeviceContext,
    shader: Option<&ID3D11PixelShader>,
    unit: usize,
    is_wheel: bool,
    rtvs: &[Option<ID3D11RenderTargetView>],
) {
    let raw = shader.map_or(0, |p| p.as_raw() as usize);
    let mut probe = PROBE.lock().unwrap_or_else(|e| e.into_inner());
    if probe.gbuffer_formats.is_none() {
        // SAFETY: live views of the game's.
        let formats = unsafe { target_formats(rtvs) };
        log!("dirt probe: G-buffer targets during truck draws: {formats}");
        probe.gbuffer_formats = Some(formats);
    }
    if raw == 0 {
        return;
    }
    let hash = match probe.by_object.get(&raw).copied() {
        Some(hash) => hash,
        None => {
            // Made before the hooks (the game builds most of its shaders at start, before us): known from now on by
            // its object, so its draws count and a mod's cab drawn with it is recognised (owner's test, 2026-12-03:
            // nearly all truck draws were by such shaders and the mod's cab stayed untagged).
            let key = unseen_key(raw);
            probe.by_object.insert(raw, key);
            probe.shaders.entry(key).or_insert_with(|| ShaderSeen { names: "(antes)".into(), ..ShaderSeen::default() });
            key
        }
    };
    if hash & (1u64 << 63) != 0 {
        probe.unknown_draws += 1;
    }
    let Some(seen) = probe.shaders.get_mut(&hash) else { return };
    let first = seen.body_draws + seen.wheel_draws == 0;
    if is_wheel {
        seen.wheel_draws += 1;
    } else {
        seen.body_draws += 1;
    }
    let bit = 1u8 << unit.min(7);
    let new_unit = seen.units & bit == 0;
    seen.units |= bit;
    if seen.texture_looks < TEXTURE_LOOKS {
        seen.texture_looks += 1;
        // SAFETY: as this function's contract says.
        seen.textures = unsafe { bound_textures(context) };
        seen.multi_texture = seen.textures.contains(", ");
    }
    if seen.multi_texture && (seen.body_draws >= MATERIAL_DRAWS || seen.wheel_draws >= MATERIAL_DRAWS) {
        HAS_LEARNED_MATERIALS.store(true, Ordering::Release);
    }
    if first || new_unit {
        probe.changed = true;
    }
}

/// The formats of the bound render targets (`R8G8B8A8_UNORM_SRGB, R10G10B10A2_UNORM, ...`).
///
/// # Safety
/// The views are live.
unsafe fn target_formats(rtvs: &[Option<ID3D11RenderTargetView>]) -> String {
    let mut out = Vec::new();
    for (slot, view) in rtvs.iter().enumerate() {
        let Some(view) = view else { continue };
        // SAFETY: as this function's contract says.
        let desc = unsafe {
            let Ok(texture) = view.GetResource().and_then(|r| r.cast::<ID3D11Texture2D>()) else { continue };
            let mut desc = D3D11_TEXTURE2D_DESC::default();
            texture.GetDesc(&mut desc);
            desc
        };
        out.push(format!("{slot}:{}x{} fmt{}", desc.Width, desc.Height, desc.Format.0));
    }
    out.join(", ")
}

/// The pixel shader's bound textures, slots 0..16: kind (`2D`, `CUBE`, `3D`...), format and size.
///
/// # Safety
/// `context` is a live device context.
unsafe fn bound_textures(context: &ID3D11DeviceContext) -> String {
    let mut views: [Option<ID3D11ShaderResourceView>; 16] = Default::default();
    // SAFETY: as this function's contract says.
    unsafe { context.PSGetShaderResources(0, Some(&mut views)) };
    let mut out = Vec::new();
    for (slot, view) in views.iter().enumerate() {
        let Some(view) = view else { continue };
        let mut desc = D3D11_SHADER_RESOURCE_VIEW_DESC::default();
        // SAFETY: a live view the context just gave us.
        unsafe { view.GetDesc(&mut desc) };
        let kind = match desc.ViewDimension.0 {
            1 => "BUF",
            2 | 3 => "1D",
            4 | 5 => "2D",
            6 | 7 => "2DMS",
            8 => "3D",
            9 | 10 => "CUBE",
            _ => "?",
        };
        // SAFETY: as above.
        let size = unsafe {
            view.GetResource()
                .ok()
                .and_then(|r| r.cast::<ID3D11Texture2D>().ok())
                .map(|t| {
                    let mut d = D3D11_TEXTURE2D_DESC::default();
                    t.GetDesc(&mut d);
                    format!(" {}x{}", d.Width, d.Height)
                })
                .unwrap_or_default()
        };
        out.push(format!("t{slot}:{kind} fmt{}{size}", desc.Format.0));
    }
    out.join(", ")
}

fn report(probe: &Probe) {
    let mut truck: Vec<(&u64, &ShaderSeen)> =
        probe.shaders.iter().filter(|(_, s)| s.body_draws + s.wheel_draws > 0).collect();
    truck.sort_by_key(|(_, s)| std::cmp::Reverse(s.body_draws + s.wheel_draws));
    log!(
        "dirt probe: {} pixel shaders known, {} draw the truck/trailers ({} of their draws by shaders made before we watched)",
        probe.shaders.len(),
        truck.len(),
        probe.unknown_draws
    );
    log!(
        "dirt probe: material tags since last: {} draws tagged, {} refused, {} by unseen shaders",
        probe.material_tagged,
        probe.material_refused,
        probe.material_unknown
    );
    let mut misses: Vec<_> = probe.truck_misses.iter().collect();
    misses.sort_by_key(|(_, (n, _))| std::cmp::Reverse(*n));
    for (why, (n, p)) in misses.iter().take(25) {
        log!("dirt probe: peca nao casada no caminhao x{n}: {why} | pivo x {:.2} alt {:.2} z {:.2}", p[0], p[1], p[2]);
    }
    let mut wheels: Vec<_> = probe.wheel_outcomes.iter().collect();
    wheels.sort_by_key(|(_, n)| std::cmp::Reverse(**n));
    for (key, n) in wheels.iter().take(25) {
        log!("dirt probe: roda x{n}: {key}");
    }
    // The rare misses (a tyre, its axle along the unit's, not taken for a wheel) on their own: under the top ones they
    // never showed, though a tyre still flickered now and then (owner's video, 2026-12-05).
    for (key, n) in wheels.iter().filter(|(k, _)| !k.starts_with("roda") && !k.contains("eixo 0.")).take(25) {
        log!("dirt probe: roda falhou x{n}: {key}");
    }
    for (hash, s) in truck.iter().take(REPORT_MOST) {
        log!(
            "dirt probe: ps {hash:016x} body {} wheel {} units {:05b} scene {} | tex [{}] | names [{}]",
            s.body_draws,
            s.wheel_draws,
            s.units,
            s.scene_draws,
            s.textures,
            s.names
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_bytecode_gives_the_same_hash_and_another_another() {
        let a = hash_bytecode(b"DXBC shader one");
        assert_eq!(a, hash_bytecode(b"DXBC shader one"));
        assert_ne!(a, hash_bytecode(b"DXBC shader two"));
        // FNV-1a 64's own check value.
        assert_eq!(hash_bytecode(b"a"), 0xaf63_dc4c_8601_ec8c);
    }

    #[test]
    fn reflects_a_compiled_shaders_texture_names() {
        let src = b"Texture2D texture_base : register(t0); SamplerState s : register(s0);
            float4 main(float4 p : SV_Position) : SV_Target { return texture_base.Sample(s, p.xy); }";
        let mut blob = None;
        // SAFETY: a nul-free source buffer and static strings; the blob is ours.
        unsafe {
            windows::Win32::Graphics::Direct3D::Fxc::D3DCompile(
                src.as_ptr() as *const c_void,
                src.len(),
                None,
                None,
                None,
                windows::core::s!("main"),
                windows::core::s!("ps_5_0"),
                0,
                0,
                &mut blob,
                None,
            )
            .unwrap();
        }
        let blob = blob.unwrap();
        // SAFETY: the blob's own pointer and size.
        let bytes = unsafe { std::slice::from_raw_parts(blob.GetBufferPointer() as *const u8, blob.GetBufferSize()) };
        let names = reflect_names(bytes);
        assert!(names.contains("t0 texture_base"), "{names}");
        assert!(names.contains("s0 s"), "{names}");
    }
}
