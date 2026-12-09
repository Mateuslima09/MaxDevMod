//! Sondas da sujeira (fase 1, Ver peças ligado): what happens to every truck and trailer piece, frame by frame, so a
//! flicker the owner films is traced to its cause from the log alone, without guessing and testing again
//! (owner, 2026-12-05: "já ir na raiz do problema").
//!
//! Only with Ver peças on. It notes:
//! - the frame's camera: whether it locked (from a unit's chassis draw), at which of the frame's draws, and how far the
//!   estimate used before the lock was from the locked one;
//! - every draw pivoting near an SDK wheel hub: what it was taken for (wheel, body, nothing) and, for a tyre that was
//!   not taken for a wheel, the tests' values, how it was tagged after all (by its material or not at all), and how far
//!   from its hub it would have been with the frame's locked camera (so a miss is told camera vs. piece);
//! - every tag draw's outcome (geometry, material, or why none);
//! - with occlusion queries, how many pixels a matched piece drew and how many its tag drew (the tag passes only where
//!   the depth is equal: a visible piece whose tag drew nothing is black in Ver peças though it was matched);
//! - matched pieces drawn without an index buffer (never tagged) and the frame's read cap.
//!
//! Each second one line (`sonda HH:MM:SS`, UTC: the clock the Windows screen recorder names its files by) and one per
//! tyre miss (`sonda falha`), capped.

use std::ffi::c_void;
use std::sync::{LazyLock, Mutex};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use windows::Win32::Graphics::Direct3D11::{
    D3D11_ASYNC_GETDATA_DONOTFLUSH, D3D11_QUERY_DESC, D3D11_QUERY_OCCLUSION, ID3D11Device, ID3D11DeviceContext,
    ID3D11Query,
};
use windows::core::Interface;

use crate::log;

/// Tyre-miss lines written per second, and per minute.
const FAILS_PER_SECOND: u32 = 12;
const FAILS_PER_MINUTE: u32 = 300;
/// Occlusion query pairs in flight.
const QUERY_SLOTS: usize = 384;

pub fn enabled() -> bool {
    // With Ver peças, and its switch (the Launcher's admin screen, off by default, owner 2026-12-09).
    crate::dirt::show_pieces() && crate::probes::on(crate::probes::Probe::Dirt)
}

/// How a G-buffer draw's tag came out in `dirt_render::tag_current_draw`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TagKind {
    Geometry,
    MatWheelNear,
    MatWheelFar,
    MatBodyNear,
    MatBodyFar,
    /// Unmatched, its material not a vehicle's.
    MatRefused,
    NoProjection,
    NoTargets,
    BadViewport,
    NoDepthBuffer,
    DepthTestOff,
    MapFailed,
}

const TAG_KINDS: usize = 12;

impl TagKind {
    fn index(self) -> usize {
        self as usize
    }
    fn name(self) -> &'static str {
        match self {
            TagKind::Geometry => "geometria",
            TagKind::MatWheelNear => "material-roda",
            TagKind::MatWheelFar => "material-roda-longe",
            TagKind::MatBodyNear => "material-carroceria",
            TagKind::MatBodyFar => "material-carroceria-longe",
            TagKind::MatRefused => "material-recusado",
            TagKind::NoProjection => "sem-projecao",
            TagKind::NoTargets => "sem-alvos",
            TagKind::BadViewport => "viewport-ruim",
            TagKind::NoDepthBuffer => "sem-profundidade",
            TagKind::DepthTestOff => "teste-profundidade-desligado",
            TagKind::MapFailed => "map-falhou",
        }
    }
    fn name_at(i: usize) -> &'static str {
        [
            TagKind::Geometry,
            TagKind::MatWheelNear,
            TagKind::MatWheelFar,
            TagKind::MatBodyNear,
            TagKind::MatBodyFar,
            TagKind::MatRefused,
            TagKind::NoProjection,
            TagKind::NoTargets,
            TagKind::BadViewport,
            TagKind::NoDepthBuffer,
            TagKind::DepthTestOff,
            TagKind::MapFailed,
        ][i]
        .name()
    }
}

/// A draw pivoting near an SDK hub, as the matcher saw it.
pub struct HubDraw {
    /// The unit whose hub is nearest, and how far (m).
    pub unit_near: u8,
    pub hub_d: f32,
    /// |piece X · unit right|, and the piece X's world vertical.
    pub axle: f32,
    pub vertical: f32,
    pub locked: bool,
    /// What it was taken for: `(unit, is_wheel)`.
    pub outcome: Option<(u8, bool)>,
    /// Its pivot in view space and the view rotation used (to redo it with the locked camera at the frame's end).
    pub t: [f32; 3],
    pub view: [[f32; 3]; 3],
    /// The other tests' values, as text.
    pub tests: String,
}

struct Fail {
    utc_ms: u64,
    draw_idx: u32,
    h: HubDraw,
    tag: Option<TagKind>,
}

#[derive(Default)]
struct FrameAcc {
    draws: u32,
    lock_idx: Option<u32>,
    wheel_ok: [u16; 5],
    body: [u16; 5],
    hub_before_lock: u16,
    fails: Vec<Fail>,
    /// The last hub draw's miss waits for its tag's outcome.
    awaiting_fail: Option<usize>,
    /// A matched draw whose tag hasn't come yet.
    pending_match: bool,
    /// Draws tagged since the last constant-buffer read (a second one reuses the first's piece).
    since_read: u32,
}

struct SecAcc {
    start: Instant,
    frames: u32,
    locked: u32,
    lock_idx_sum: u64,
    lock_idx_max: u32,
    draws_sum: u64,
    pred_err_sum: f64,
    pred_err_max: f64,
    pred_n: u32,
    lag_max: f64,
    per_frame: Vec<([u16; 5], [u16; 5])>,
    hub_before_lock: u32,
    fails_black: u32,
    fails_yellow: u32,
    fails_camera: u32,
    fails_piece: u32,
    tags: [u32; TAG_KINDS],
    read_cap: u32,
    nonindexed: u32,
    matched_untagged: u32,
    occl_wheel: u32,
    occl_wheel_zero: u32,
    occl_wheel_cover: f64,
    occl_body: u32,
    occl_body_zero: u32,
    occl_body_cover: f64,
    /// Geometry tags by unit, wheel/body, own or inherited piece, instanced.
    tag_kinds: std::collections::HashMap<String, u32>,
    /// By how the game drew it: draws, tags with no pixel, summed coverage.
    sigs: std::collections::HashMap<String, (u32, u32, f64)>,
    fails_written: u32,
}

impl Default for SecAcc {
    fn default() -> Self {
        SecAcc {
            start: Instant::now(),
            frames: 0,
            locked: 0,
            lock_idx_sum: 0,
            lock_idx_max: 0,
            draws_sum: 0,
            pred_err_sum: 0.0,
            pred_err_max: 0.0,
            pred_n: 0,
            lag_max: 0.0,
            per_frame: Vec::new(),
            hub_before_lock: 0,
            fails_black: 0,
            fails_yellow: 0,
            fails_camera: 0,
            fails_piece: 0,
            tags: [0; TAG_KINDS],
            read_cap: 0,
            nonindexed: 0,
            matched_untagged: 0,
            occl_wheel: 0,
            occl_wheel_zero: 0,
            occl_wheel_cover: 0.0,
            occl_body: 0,
            occl_body_zero: 0,
            occl_body_cover: 0.0,
            sigs: std::collections::HashMap::new(),
            tag_kinds: std::collections::HashMap::new(),
            fails_written: 0,
        }
    }
}

#[derive(Default)]
struct Trace {
    frame: FrameAcc,
    sec: SecAcc,
    minute_start: Option<Instant>,
    minute_fails: u32,
}

static TRACE: LazyLock<Mutex<Trace>> = LazyLock::new(|| Mutex::new(Trace::default()));

fn utc_now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

fn clock(ms: u64) -> String {
    let day = ms % 86_400_000;
    format!(
        "{:02}:{:02}:{:02}.{:03}",
        day / 3_600_000,
        day / 60_000 % 60,
        day / 1000 % 60,
        day % 1000
    )
}

/// A `VSSetConstantBuffers1` of the main G-buffer pass (one per draw, about).
pub fn on_read() {
    let mut t = TRACE.lock().unwrap_or_else(|e| e.into_inner());
    if t.frame.pending_match {
        t.frame.pending_match = false;
        t.sec.matched_untagged += 1;
    }
    t.frame.awaiting_fail = None;
    t.frame.since_read = 0;
    t.frame.draws += 1;
}

/// The instance count of the draw about to be tagged (`DrawIndexedInstanced`), 1 for `DrawIndexed`.
static NEXT_INSTANCES: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1);

pub fn note_instances(n: u32) {
    NEXT_INSTANCES.store(n, std::sync::atomic::Ordering::Relaxed);
}

/// A geometry tag drew for a piece `(unit, wheel)`: whether its piece came from a read an earlier draw already used
/// (a mesh drawn in several draws, or a draw the game made without setting its own matrix: then the piece is the
/// previous draw's), and whether it was instanced (one draw, many objects, their matrices not in the read).
pub fn on_geometry_tag(unit: u8, wheel: bool) {
    let instances = NEXT_INSTANCES.swap(1, std::sync::atomic::Ordering::Relaxed);
    let mut t = TRACE.lock().unwrap_or_else(|e| e.into_inner());
    let reused = t.frame.since_read > 0;
    t.frame.since_read += 1;
    let key = format!(
        "u{unit} {} {}{}",
        if wheel { "roda" } else { "peca" },
        if reused { "herdada" } else { "propria" },
        if instances > 1 { format!(" instanciada x{instances}") } else { String::new() }
    );
    if t.sec.tag_kinds.len() < 40 || t.sec.tag_kinds.contains_key(&key) {
        *t.sec.tag_kinds.entry(key).or_insert(0) += 1;
    }
}

/// A constant-buffer set the matcher skips (not slot 0): the piece bound stays the previous one.
pub fn on_ignored_read(why: &str) {
    let mut t = TRACE.lock().unwrap_or_else(|e| e.into_inner());
    let key = format!("leitura ignorada ({why})");
    if t.sec.tag_kinds.len() < 40 || t.sec.tag_kinds.contains_key(&key) {
        *t.sec.tag_kinds.entry(key).or_insert(0) += 1;
    }
}

/// The frame's read cap was hit: the rest of its draws are never matched.
pub fn on_read_cap() {
    TRACE.lock().unwrap_or_else(|e| e.into_inner()).sec.read_cap += 1;
}

/// The frame's camera locked (or a better lock came).
pub fn on_lock() {
    let mut t = TRACE.lock().unwrap_or_else(|e| e.into_inner());
    if t.frame.lock_idx.is_none() {
        t.frame.lock_idx = Some(t.frame.draws);
    }
}

/// A draw by a hub: counted; a tyre (its axle along the unit's) not taken for a wheel is kept for its line.
pub fn on_hub_draw(h: HubDraw) {
    let mut t = TRACE.lock().unwrap_or_else(|e| e.into_inner());
    if !h.locked {
        t.frame.hub_before_lock = t.frame.hub_before_lock.saturating_add(1);
    }
    let tyre_like = h.axle >= 0.85 && h.vertical.abs() < 0.48 && h.hub_d < 1.5;
    if tyre_like && !matches!(h.outcome, Some((_, true))) {
        if h.outcome.is_some() {
            t.sec.fails_yellow += 1;
        } else {
            t.sec.fails_black += 1;
        }
        let draw_idx = t.frame.draws;
        t.frame.fails.push(Fail { utc_ms: utc_now_ms(), draw_idx, h, tag: None });
        let idx = t.frame.fails.len() - 1;
        t.frame.awaiting_fail = Some(idx);
    }
}

/// What the matcher decided for the draw now bound.
pub fn on_match(piece: Option<(u8, bool)>) {
    let mut t = TRACE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((u, wheel)) = piece {
        let u = usize::from(u.min(4));
        if wheel {
            t.frame.wheel_ok[u] = t.frame.wheel_ok[u].saturating_add(1);
        } else {
            t.frame.body[u] = t.frame.body[u].saturating_add(1);
        }
        t.frame.pending_match = true;
    }
}

/// How the bound draw's tag came out.
pub fn on_tag(kind: TagKind) {
    let mut t = TRACE.lock().unwrap_or_else(|e| e.into_inner());
    t.sec.tags[kind.index()] += 1;
    t.frame.pending_match = false;
    if let Some(i) = t.frame.awaiting_fail.take()
        && let Some(f) = t.frame.fails.get_mut(i)
    {
        f.tag = Some(kind);
    }
}

/// A matched piece drawn with `Draw` / `DrawInstanced` (no index buffer): the tag pass never sees it.
pub fn on_nonindexed() {
    TRACE.lock().unwrap_or_else(|e| e.into_inner()).sec.nonindexed += 1;
}

/// The frame ended. `locked`: whether its camera locked; `pred_err`: how far the camera used before the lock was from
/// the locked one (m), when standing; `lag`: the locked camera's distance from the game's reported one (m).
/// `hub_with_cam` redoes a hub draw with the locked camera: the nearest hub's unit and distance.
pub fn on_frame_end(
    locked: bool,
    pred_err: Option<f64>,
    lag: Option<f64>,
    hub_with_cam: &dyn Fn([f32; 3], [[f32; 3]; 3]) -> Option<(u8, f32)>,
) {
    let mut guard = TRACE.lock().unwrap_or_else(|e| e.into_inner());
    let t = &mut *guard;
    let frame = std::mem::take(&mut t.frame);
    if frame.pending_match {
        t.sec.matched_untagged += 1;
    }
    let s = &mut t.sec;
    s.frames += 1;
    s.draws_sum += u64::from(frame.draws);
    if locked {
        s.locked += 1;
    }
    if let Some(i) = frame.lock_idx {
        s.lock_idx_sum += u64::from(i);
        s.lock_idx_max = s.lock_idx_max.max(i);
    }
    if let Some(e) = pred_err {
        s.pred_err_sum += e;
        s.pred_err_max = s.pred_err_max.max(e);
        s.pred_n += 1;
    }
    if let Some(l) = lag {
        s.lag_max = s.lag_max.max(l);
    }
    s.hub_before_lock += u32::from(frame.hub_before_lock);
    s.per_frame.push((frame.wheel_ok, frame.body));

    let minute_due = t.minute_start.is_none_or(|m| m.elapsed().as_secs() >= 60);
    if minute_due {
        t.minute_start = Some(Instant::now());
        t.minute_fails = 0;
    }
    for f in frame.fails {
        let redo = if locked { hub_with_cam(f.h.t, f.h.view) } else { None };
        // With the right camera on a hub: the camera made the miss; still off: the piece's own pivot.
        match redo {
            Some((_, d)) if d < 0.30 => t.sec.fails_camera += 1,
            Some(_) => t.sec.fails_piece += 1,
            None => {}
        }
        if t.sec.fails_written >= FAILS_PER_SECOND || t.minute_fails >= FAILS_PER_MINUTE {
            continue;
        }
        t.sec.fails_written += 1;
        t.minute_fails += 1;
        let what = match f.h.outcome {
            Some((u, false)) => format!("carroceria u{u} (amarela)"),
            Some((u, true)) => format!("roda u{u}"),
            None => "nada (preta se o material nao marcar)".into(),
        };
        let redo_text = match redo {
            Some((u, d)) => format!("com a camera travada: cubo u{u} a {d:.2} m"),
            None if locked => "com a camera travada: nenhum cubo perto".into(),
            None => "quadro sem trava".into(),
        };
        log!(
            "sonda falha {} desenho #{} | {} | cubo u{} a {:.2} m, eixo {:.2}, vertical {:.2}, camera {} | marca: {} | {} | {}",
            clock(f.utc_ms),
            f.draw_idx,
            what,
            f.h.unit_near,
            f.h.hub_d,
            f.h.axle,
            f.h.vertical,
            if f.h.locked { "travada" } else { "prevista" },
            f.tag.map_or("nenhuma tentativa", TagKind::name),
            redo_text,
            f.h.tests
        );
    }

    if t.sec.start.elapsed().as_millis() >= 1000 {
        let sec = std::mem::take(&mut t.sec);
        write_second(&sec);
    }
}

fn write_second(s: &SecAcc) {
    if s.frames == 0 {
        return;
    }
    let frames = s.frames;
    let mut wheel_txt = Vec::new();
    let mut missing_txt = Vec::new();
    let mut body_txt = Vec::new();
    let mut dips_txt = Vec::new();
    for u in 0..5 {
        let w_max = s.per_frame.iter().map(|f| f.0[u]).max().unwrap_or(0);
        let w_min = s.per_frame.iter().map(|f| f.0[u]).min().unwrap_or(0);
        let b_max = s.per_frame.iter().map(|f| f.1[u]).max().unwrap_or(0);
        let b_min = s.per_frame.iter().map(|f| f.1[u]).min().unwrap_or(0);
        if w_max == 0 && b_max == 0 {
            continue;
        }
        wheel_txt.push(format!("u{u} {w_min}-{w_max}"));
        body_txt.push(format!("u{u} {b_min}-{b_max}"));
        // A frame missing a good part of what the unit usually has: what flickers in the video.
        let short_w = s.per_frame.iter().filter(|f| w_max >= 4 && f64::from(f.0[u]) < f64::from(w_max) * 0.7).count();
        let short_b = s.per_frame.iter().filter(|f| b_max >= 8 && f64::from(f.1[u]) < f64::from(b_max) * 0.6).count();
        if short_w + short_b > 0 {
            missing_txt.push(format!("u{u} rodas {short_w} pecas {short_b}"));
        }
        // A frame below both its neighbours: a one-frame flicker (not the camera panning away, which lasts).
        let dips = s
            .per_frame
            .windows(3)
            .filter(|w| {
                let (a, b, c) = (f64::from(w[0].0[u]), f64::from(w[1].0[u]), f64::from(w[2].0[u]));
                a >= 4.0 && c >= 4.0 && b < a * 0.85 && b < c * 0.85
            })
            .count();
        if dips > 0 {
            dips_txt.push(format!("u{u} {dips}"));
        }
    }
    let tags: Vec<String> = s
        .tags
        .iter()
        .enumerate()
        .filter(|(_, n)| **n > 0)
        .map(|(i, n)| format!("{} {n}", TagKind::name_at(i)))
        .collect();
    let mut sigs: Vec<_> = s.sigs.iter().collect();
    sigs.sort_by_key(|(_, v)| std::cmp::Reverse(v.0));
    let sigs_txt: Vec<String> = sigs
        .iter()
        .take(6)
        .map(|(k, v)| format!("[{k}: {} desenhos, {} sem marca, cobertura {:.0}%]", v.0, v.1, v.2 / f64::from(v.0.max(1)) * 100.0))
        .collect();
    let mut kinds: Vec<_> = s.tag_kinds.iter().collect();
    kinds.sort_by(|a, b| a.0.cmp(b.0));
    let kinds_txt: Vec<String> = kinds.iter().map(|(k, n)| format!("{k} {n}")).collect();
    let occl = if s.occl_wheel + s.occl_body > 0 {
        format!(
            " | pixels da marca: rodas {} desenhos, {} visiveis sem marca, cobertura {:.0}%; pecas {} desenhos, {} sem marca, cobertura {:.0}%",
            s.occl_wheel,
            s.occl_wheel_zero,
            if s.occl_wheel > 0 { s.occl_wheel_cover / f64::from(s.occl_wheel) * 100.0 } else { 0.0 },
            s.occl_body,
            s.occl_body_zero,
            if s.occl_body > 0 { s.occl_body_cover / f64::from(s.occl_body) * 100.0 } else { 0.0 },
        )
    } else {
        String::new()
    };
    log!(
        "sonda {} | piscas de 1 quadro nas rodas: {} | quadros {frames}, camera travada em {} (no desenho ~{} de ~{}, o mais tarde {}), desenhos de roda antes da trava {} | previsao errou {:.2} m em media, {:.2} no maximo; atraso do jogo ate {:.2} m | rodas casadas por quadro: {} | pecas casadas por quadro: {} | quadros faltando: {} | pneus nao tomados por roda: pretos {} amarelos {} (camera {}, a propria peca {}) | marcas: {} | casada sem marca {} | sem indice {} | teto de leituras {}{}{}{}",
        clock(utc_now_ms()),
        if dips_txt.is_empty() { "nenhum".into() } else { dips_txt.join(", ") },
        s.locked,
        if s.locked > 0 { s.lock_idx_sum / u64::from(s.locked) } else { 0 },
        s.draws_sum / u64::from(frames),
        s.lock_idx_max,
        s.hub_before_lock,
        if s.pred_n > 0 { s.pred_err_sum / f64::from(s.pred_n) } else { 0.0 },
        s.pred_err_max,
        s.lag_max,
        wheel_txt.join(", "),
        body_txt.join(", "),
        if missing_txt.is_empty() { "nenhum".into() } else { missing_txt.join(", ") },
        s.fails_black,
        s.fails_yellow,
        s.fails_camera,
        s.fails_piece,
        if tags.is_empty() { "nenhuma".into() } else { tags.join(", ") },
        s.matched_untagged,
        s.nonindexed,
        s.read_cap,
        occl,
        if sigs_txt.is_empty() { String::new() } else { format!(" | como o jogo desenhou: {}", sigs_txt.join(" ")) },
        if kinds_txt.is_empty() { String::new() } else { format!(" | marcas por peca: {}", kinds_txt.join(", ")) }
    );
}

// ---- Occlusion queries: pixels a matched piece drew vs. pixels its tag drew ----

struct Slot {
    orig: ID3D11Query,
    tag: ID3D11Query,
    wheel: bool,
    /// How the game drew it and how the tag tested (`tag_signature`).
    sig: String,
    /// 0 free, 1 original running, 2 original done, 3 tag done.
    state: u8,
    issued: Instant,
}

#[derive(Default)]
struct Pool {
    slots: Vec<Slot>,
    /// The slot of the draw whose original just ran (its tag comes next).
    current: Option<usize>,
    failed: bool,
}

// SAFETY: the queries are only touched on the game's render thread (inside its draw calls), under the mutex.
unsafe impl Send for Pool {}

static POOL: LazyLock<Mutex<Pool>> = LazyLock::new(|| Mutex::new(Pool::default()));

/// Reads finished pairs into the second's counts (never waits).
///
/// # Safety
/// `context` is the game's live immediate context on its render thread.
unsafe fn poll(pool: &mut Pool, context: &ID3D11DeviceContext) {
    let mut results = Vec::new();
    for slot in pool.slots.iter_mut() {
        if slot.state == 0 {
            continue;
        }
        if slot.state != 3 {
            // A pair never finished (its tag never came): free it after a while.
            if slot.issued.elapsed().as_secs() >= 2 {
                slot.state = 0;
            }
            continue;
        }
        let mut a: u64 = 0;
        let mut b: u64 = 0;
        // SAFETY: live context and queries; `GetData` with DONOTFLUSH never blocks; S_FALSE (1) means not ready.
        let (ha, hb) = unsafe {
            let get = Interface::vtable(context).GetData;
            (
                get(
                    Interface::as_raw(context),
                    Interface::as_raw(&slot.orig),
                    (&mut a as *mut u64).cast::<c_void>(),
                    8,
                    D3D11_ASYNC_GETDATA_DONOTFLUSH.0 as u32,
                ),
                get(
                    Interface::as_raw(context),
                    Interface::as_raw(&slot.tag),
                    (&mut b as *mut u64).cast::<c_void>(),
                    8,
                    D3D11_ASYNC_GETDATA_DONOTFLUSH.0 as u32,
                ),
            )
        };
        if ha.0 == 0 && hb.0 == 0 {
            slot.state = 0;
            if a > 0 {
                results.push((slot.wheel, a, b, std::mem::take(&mut slot.sig)));
            }
        } else if ha.0 < 0 || hb.0 < 0 || slot.issued.elapsed().as_secs() >= 2 {
            slot.state = 0;
        }
    }
    if results.is_empty() {
        return;
    }
    let mut t = TRACE.lock().unwrap_or_else(|e| e.into_inner());
    for (wheel, a, b, sig) in results {
        let cover = (b as f64 / a as f64).min(1.0);
        if !sig.is_empty() && (t.sec.sigs.len() < 40 || t.sec.sigs.contains_key(&sig)) {
            let e = t.sec.sigs.entry(format!("{} {sig}", if wheel { "roda" } else { "peca" })).or_insert((0, 0, 0.0));
            e.0 += 1;
            if b == 0 {
                e.1 += 1;
            }
            e.2 += cover;
        }
        if wheel {
            t.sec.occl_wheel += 1;
            t.sec.occl_wheel_cover += cover;
            if b == 0 {
                t.sec.occl_wheel_zero += 1;
            }
        } else {
            t.sec.occl_body += 1;
            t.sec.occl_body_cover += cover;
            if b == 0 {
                t.sec.occl_body_zero += 1;
            }
        }
    }
}

/// Before the game's original draw of a matched piece: starts counting its pixels.
///
/// # Safety
/// `context_raw` is the game's live immediate context, inside its draw call.
pub unsafe fn original_begin(context_raw: *mut c_void, wheel: bool) {
    // SAFETY: as this function's contract says.
    let Some(context) = (unsafe { ID3D11DeviceContext::from_raw_borrowed(&context_raw) }) else { return };
    let mut pool = POOL.lock().unwrap_or_else(|e| e.into_inner());
    if pool.failed {
        return;
    }
    // SAFETY: live context on the render thread.
    unsafe {
        poll(&mut pool, context);
        if pool.slots.len() < QUERY_SLOTS && !pool.slots.iter().any(|s| s.state == 0) {
            let device: ID3D11Device = match context.GetDevice() {
                Ok(d) => d,
                Err(_) => {
                    pool.failed = true;
                    return;
                }
            };
            let desc = D3D11_QUERY_DESC { Query: D3D11_QUERY_OCCLUSION, MiscFlags: 0 };
            let mut a: Option<ID3D11Query> = None;
            let mut b: Option<ID3D11Query> = None;
            if device.CreateQuery(&desc, Some(&mut a)).is_err() || device.CreateQuery(&desc, Some(&mut b)).is_err() {
                pool.failed = true;
                log!("sonda: consultas de oclusao indisponiveis");
                return;
            }
            let (Some(a), Some(b)) = (a, b) else { return };
            pool.slots.push(Slot { orig: a, tag: b, wheel, sig: String::new(), state: 0, issued: Instant::now() });
        }
        let Some(i) = pool.slots.iter().position(|s| s.state == 0) else {
            pool.current = None;
            return;
        };
        let slot = &mut pool.slots[i];
        slot.wheel = wheel;
        slot.sig.clear();
        slot.state = 1;
        slot.issued = Instant::now();
        context.Begin(&slot.orig);
        pool.current = Some(i);
    }
}

/// After the game's original draw.
///
/// # Safety
/// As [`original_begin`].
pub unsafe fn original_end(context_raw: *mut c_void) {
    // SAFETY: as this function's contract says.
    let Some(context) = (unsafe { ID3D11DeviceContext::from_raw_borrowed(&context_raw) }) else { return };
    let mut pool = POOL.lock().unwrap_or_else(|e| e.into_inner());
    let Some(i) = pool.current else { return };
    let slot = &mut pool.slots[i];
    if slot.state == 1 {
        // SAFETY: live context; the query was begun on it.
        unsafe { context.End(&slot.orig) };
        slot.state = 2;
    }
}

/// Around the tag's own draw (in `tag_current_draw`): `begin` true before it, false after.
///
/// # Safety
/// `context` is the game's live immediate context, inside its draw call.
pub unsafe fn tag_query(context: &ID3D11DeviceContext, begin: bool) {
    let mut pool = POOL.lock().unwrap_or_else(|e| e.into_inner());
    let Some(i) = pool.current else { return };
    let slot = &mut pool.slots[i];
    // SAFETY: live context; begun and ended in order on it.
    unsafe {
        if begin && slot.state == 2 {
            context.Begin(&slot.tag);
        } else if !begin && slot.state == 2 {
            context.End(&slot.tag);
            slot.state = 3;
            pool.current = None;
        }
    }
}

/// How the game drew the piece whose tag is about to draw (depth test, writes, blending, bias) and how the tag tests.
pub fn tag_signature(sig: String) {
    let mut pool = POOL.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(i) = pool.current {
        pool.slots[i].sig = sig;
    }
}

/// The draw's original ran but no tag followed: its pair is let go.
pub fn tag_skipped() {
    let mut pool = POOL.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(i) = pool.current.take()
        && pool.slots[i].state == 2
    {
        pool.slots[i].state = 0;
    }
}
