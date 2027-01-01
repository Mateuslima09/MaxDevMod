//! The driver's needs in the game (owner 2026-12-28; the app counts them, `westplay_shared::needs`): the rings of
//! hunger, thirst and sleep over the picture, and the eyes: heavy when sleepy, closing for a moment at the wheel when
//! out of sleep (the truck goes on by itself: nothing here touches the wheel or the pedals), and closed for a sleep on
//! the truck's bed (`character::seats` starts it), after which the app is told ([`PluginBlock::slept`]). And what the
//! others do (the second part, the same day): stressed out, the heart is heard, the view beats dark at its edges with it
//! and the cab's camera trembles ([`tremble`]); parched, the edges are dim; starving or bursting, no running.
//!
//! The rings are painted on the CPU when what they show changes and drawn with the HUD's quad, as `gear_hud`; the eyelids
//! are a black texture, soft at its edge, coming from above and from below. Nothing under TruckersMP.
//!
//! [`PluginBlock::slept`]: westplay_shared::PluginBlock::slept

use std::ffi::c_void;
use std::sync::Mutex;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use westplay_shared::needs::{BATHROOM, CALM, CRITICAL, HUNGER, LOW, NEEDS, NeedsLook, NeedsNow, SLEEP, THIRST, fills_up};
use windows::Win32::Graphics::Direct3D11::{D3D11_TEXTURE2D_DESC, ID3D11Device, ID3D11ShaderResourceView, ID3D11Texture2D};
use windows::Win32::Graphics::Dxgi::IDXGISwapChain;
use windows::core::Interface;

use crate::hud::{HudQuad, blend_over, sd_segment};
use crate::character::{body_sounds::Sound, steps::body as play};
use crate::log;

/// A ring across, of the screen's height; the gap to the next, of the ring.
const RING: f32 = 0.056;
const GAP: f32 = 0.2;
const MARGIN: f32 = 0.025;
/// Shown this long after one of them went up, though only the low ones show.
const RAISED_FOR: Duration = Duration::from_secs(6);

const WHITE: [f32; 3] = [244.0, 243.0, 239.0];
const AMBER: [f32; 3] = [255.0, 179.0, 32.0];
const RED: [f32; 3] = [255.0, 66.0, 56.0];
/// Each need's own, in their order: hunger, thirst, sleep, bladder, stress (as in the phone's `needs.css`).
const OWN: [[f32; 3]; NEEDS] = [[255.0, 138.0, 48.0], [74.0, 176.0, 255.0], [170.0, 128.0, 255.0], [255.0, 214.0, 61.0], [74.0, 212.0, 128.0]];

/// A sleep on the bed (seconds): the eyes close, it's counted, they start to open as the driver gets up, open.
const SLEEP_CLOSED: f32 = 2.2;
const SLEEP_COUNTED: f32 = 5.0;
const SLEEP_UP: f32 = 8.5;
const SLEEP_DONE: f32 = 10.3;
/// From here down the eyes get heavy at the wheel, and from there down they close.
const HEAVY: u8 = 25;
const OUT: u8 = 10;
const HEAVY_EVERY: Duration = Duration::from_secs(25);
const NOD_EVERY: Duration = Duration::from_secs(18);
/// Moving, for falling asleep at the wheel (m/s); faster than this the eyes are closed for less.
const DRIVING: f32 = 2.0;
const FAST: f32 = 60.0 / 3.6;

/// Stressed from here down (of the calm), and as much as it gets there.
const TENSE: u8 = 35;
const FRANTIC: f32 = 5.0;
/// The tremble's most, metres; at speed this much of it.
const TREMBLE: f32 = 0.0055;
const AT_SPEED: f32 = 0.55;
/// From here down, no running; the stomach is heard this often.
const SPENT: u8 = 10;
const STOMACH_EVERY: Duration = Duration::from_secs(50);

#[derive(Clone, Copy, Debug, PartialEq)]
enum Eyes {
    Open,
    /// Closing, closed and opening again (seconds each).
    Nod { at: Instant, shape: [f32; 3] },
    Sleep { at: Instant, counted: bool },
}

struct State {
    eyes: Eyes,
    next_nod: Option<Instant>,
    /// The heart's last beat, and when the stomach is heard next.
    beat: Option<Instant>,
    stomach: Option<Instant>,
}

static STATE: Mutex<State> = Mutex::new(State { eyes: Eyes::Open, next_nod: None, beat: None, stomach: None });

fn lock() -> std::sync::MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

/// The needs as the app has them (none: off, no app, or TruckersMP).
fn now() -> Option<NeedsNow> {
    if crate::truckersmp::loaded() || !crate::bridge::host_alive() {
        return None;
    }
    NeedsNow::unpack(crate::bridge::get()?.host.needs_now.load(Ordering::Acquire))
}

/// Whether there's any sleep to be had on the bed.
pub fn sleepy_enough() -> bool {
    now().and_then(|n| n.levels[SLEEP]).is_some_and(|level| level < 95)
}

/// Lying on the bed: the eyes close, for a sleep.
pub fn sleep() {
    lock().eyes = Eyes::Sleep { at: Instant::now(), counted: false };
    play(Sound::Yawn, 1.0);
}

/// Asleep on the bed, till the eyes open again.
pub fn asleep() -> bool {
    matches!(lock().eyes, Eyes::Sleep { at, .. } if at.elapsed().as_secs_f32() < SLEEP_UP)
}

/// Slept, the eyes opening.
pub fn getting_up() -> bool {
    matches!(lock().eyes, Eyes::Sleep { at, .. } if at.elapsed().as_secs_f32() >= SLEEP_UP)
}

/// Woken before the time (off the bed): the eyes open.
pub fn wake() {
    let mut state = lock();
    if let Eyes::Sleep { at, .. } = state.eyes
        && at.elapsed().as_secs_f32() < SLEEP_UP
    {
        state.eyes = Eyes::Nod { at: Instant::now(), shape: [0.0, 0.0, 0.8] };
    }
}

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How closed the eyes are `t` seconds into a nod (0 open, 1 closed); `None` once done.
fn nodding(t: f32, [close, hold, open]: [f32; 3]) -> Option<f32> {
    if t < close {
        Some(smooth(t / close))
    } else if t < close + hold {
        Some(1.0)
    } else if t < close + hold + open {
        Some(1.0 - smooth((t - close - hold) / open))
    } else {
        None
    }
}

/// The same `t` seconds into a sleep: a slow blink, then closed, then open.
fn sleeping(t: f32) -> Option<f32> {
    match t {
        t if t < 0.5 => Some(0.7 * smooth(t / 0.5)),
        t if t < 1.1 => Some(0.7 - 0.4 * smooth((t - 0.5) / 0.6)),
        t if t < SLEEP_CLOSED => Some(0.3 + 0.7 * smooth((t - 1.1) / (SLEEP_CLOSED - 1.1))),
        t if t < SLEEP_UP => Some(1.0),
        t if t < SLEEP_DONE => Some(1.0 - smooth((t - SLEEP_UP) / (SLEEP_DONE - SLEEP_UP))),
        _ => None,
    }
}

/// The eyes at the wheel with this much sleep left at this speed: what they do, and when next.
fn nod_at(level: u8, speed: f32) -> Option<([f32; 3], Duration)> {
    match level {
        ..=OUT => Some(([0.7, if speed > FAST { 1.2 } else { 2.0 }, 0.35], NOD_EVERY)),
        ..=HEAVY => Some(([0.28, 0.12, 0.4], HEAVY_EVERY)),
        _ => None,
    }
}

/// How closed the eyes are now, going on with whatever they're at.
fn closed(now_at: Instant) -> f32 {
    let truck = crate::telemetry::truck();
    let driving = truck.speed.abs() > DRIVING && !crate::character::walking();
    let nod = now()
        .filter(|n| n.nods && driving)
        .and_then(|n| n.levels[SLEEP])
        .and_then(|level| nod_at(level, truck.speed.abs()));
    let mut state = lock();
    match state.eyes {
        Eyes::Open => {
            let Some((shape, every)) = nod else {
                state.next_nod = None;
                return 0.0;
            };
            // The first a little after it got there, not at once.
            let next = *state.next_nod.get_or_insert(now_at + every / 3);
            if now_at >= next {
                state.eyes = Eyes::Nod { at: now_at, shape };
                state.next_nod = Some(now_at + every);
                if every == HEAVY_EVERY {
                    play(Sound::Yawn, 0.8);
                }
            }
            0.0
        }
        Eyes::Nod { at, shape } => nodding(now_at.duration_since(at).as_secs_f32(), shape).unwrap_or_else(|| {
            state.eyes = Eyes::Open;
            0.0
        }),
        Eyes::Sleep { at, counted } => {
            let t = now_at.duration_since(at).as_secs_f32();
            if t >= SLEEP_COUNTED && !counted {
                state.eyes = Eyes::Sleep { at, counted: true };
                if let Some(bridge) = crate::bridge::get() {
                    bridge.plugin.slept.fetch_add(1, Ordering::AcqRel);
                }
                crate::bank::request_time_advance(crate::bank::SLEEP_ADVANCE_MINUTES);
            }
            sleeping(t).unwrap_or_else(|| {
                state.eyes = Eyes::Open;
                0.0
            })
        }
    }
}

/// How stressed out, 0 to 1.
fn tension(now: &NeedsNow) -> f32 {
    let Some(calm) = now.levels[CALM].filter(|_| now.shakes) else { return 0.0 };
    ((f32::from(TENSE) - f32::from(calm)) / (f32::from(TENSE) - FRANTIC)).clamp(0.0, 1.0)
}

/// Whether the driver on foot is too hungry, or bursting too much, to run.
pub fn cannot_run() -> bool {
    now().is_some_and(|n| n.weak && [HUNGER, BATHROOM].iter().any(|&i| n.levels[i].is_some_and(|level| level <= SPENT)))
}

/// How drunk the driver is, percent.
pub fn drunk() -> u8 {
    now().map_or(0, |n| n.drunk)
}

/// How full the bladder is, percent; none when it isn't counted.
pub fn bladder() -> Option<u8> {
    now().and_then(|n| n.levels[BATHROOM]).map(|level| 100 - level)
}

/// Whether the fuel stations have a convenience store (the phone's Vida do Motorista); so until the app says.
pub fn shops() -> bool {
    crate::bridge::get().and_then(|b| NeedsLook::unpack(b.host.needs_look.load(Ordering::Acquire))).is_none_or(|look| look.shop)
}

/// Whether it's looked for by itself, not only where the player marked it.
pub fn shops_found() -> bool {
    crate::bridge::get().and_then(|b| NeedsLook::unpack(b.host.needs_look.load(Ordering::Acquire))).is_some_and(|look| look.shop_auto)
}

/// Whether the fuel station's pump is looked for by itself, not only where the player marked it.
pub fn pumps_found() -> bool {
    crate::bridge::get().and_then(|b| NeedsLook::unpack(b.host.needs_look.load(Ordering::Acquire))).is_some_and(|look| look.pump_auto)
}

/// Configured fuel price per litre/gallon (e.g. `6.20`), or `None` when set to `0` (use the game's own station price).
pub fn fuel_price() -> Option<f32> {
    let cents = crate::bridge::get()
        .and_then(|b| NeedsLook::unpack(b.host.needs_look.load(Ordering::Acquire)))
        .map_or(620, |look| look.fuel_price_cents);
    (cents > 0).then(|| f32::from(cents) / 100.0)
}

/// Configured refuelling flow rate in L/s, or `None` when set to maximum (255 = full native game speed).
pub fn fuel_speed() -> Option<f32> {
    let raw = crate::bridge::get()
        .and_then(|b| NeedsLook::unpack(b.host.needs_look.load(Ordering::Acquire)))
        .map_or(20, |look| look.fuel_speed);
    match raw {
        255 => None,
        0 => Some(2.0),
        v => Some(f32::from(v.clamp(5, 200)) / 10.0),
    }
}

/// What was just had from the backpack (`westplay_shared::needs::had_word`), once each.
pub fn just_had() -> Option<u32> {
    /// The app's last word; none read yet: what was had before the game opened isn't.
    static LAST: Mutex<Option<u32>> = Mutex::new(None);
    let Some(had) = crate::bridge::get().map(|b| b.host.needs_had.load(Ordering::Acquire)) else { return None };
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    let new = last.is_some_and(|last| last != had);
    *last = Some(had);
    new.then_some(had & 0xFF)
}

/// How far the cab's camera is off its place now (metres), the driver stressed out.
pub fn tremble() -> [f32; 3] {
    static STARTED: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    let much = now().map_or(0.0, |n| tension(&n));
    if much <= 0.0 || crate::telemetry::paused() {
        return [0.0; 3];
    }
    let speed = crate::telemetry::truck().speed.abs();
    let much = much * if speed > FAST { AT_SPEED } else { 1.0 };
    trembling(STARTED.get_or_init(Instant::now).elapsed().as_secs_f32()).map(|v| v * much * TREMBLE)
}

/// The tremble `t` seconds in (-1 to 1 each way): quick, coming in waves.
fn trembling(t: f32) -> [f32; 3] {
    let waves = 0.55 + 0.45 * (t * 1.7).sin() * (t * 0.63).cos();
    [[31.0, 47.0], [37.0, 53.0], [29.0, 43.0]].map(|[a, b]| waves * (0.6 * (t * a).sin() + 0.4 * (t * b + a).sin()))
}

/// How dark the edges of the view are now (0 to 1), and the heart and the stomach heard as they go.
fn edges(now_at: Instant) -> f32 {
    let mut state = lock();
    let Some(now) = now() else {
        (state.beat, state.stomach) = (None, None);
        return 0.0;
    };
    let hungry = now.weak && now.levels[HUNGER].is_some_and(|level| level <= CRITICAL);
    if !hungry {
        state.stomach = None;
    } else if now_at >= *state.stomach.get_or_insert(now_at + STOMACH_EVERY / 6) {
        state.stomach = Some(now_at + STOMACH_EVERY);
        play(Sound::Stomach, 0.9);
    }
    let parched = now.levels[THIRST]
        .filter(|_| now.weak)
        .map_or(0.0, |level| (f32::from(CRITICAL) - f32::from(level)) / f32::from(CRITICAL));
    let tense = tension(&now);
    if tense <= 0.0 {
        state.beat = None;
        return 0.75 * parched.max(0.0);
    }
    let every = 0.95 - 0.35 * tense;
    if state.beat.is_none_or(|at| now_at.duration_since(at).as_secs_f32() >= every) {
        state.beat = Some(now_at);
        play(Sound::Heart, 0.35 + 0.55 * tense);
    }
    let since = state.beat.map_or(9.0, |at| now_at.duration_since(at).as_secs_f32());
    (0.75 * parched.max(0.0)).max(tense * (0.2 + 0.4 * pulse(since))).min(1.0)
}

/// The view with a heartbeat, `t` seconds after it: its two thumps.
fn pulse(t: f32) -> f32 {
    let thump = |t: f32| if t < 0.0 { 0.0 } else { (t / 0.04).min(1.0) * (-(t - 0.04).max(0.0) / 0.13).exp() };
    thump(t).max(0.7 * thump(t - 0.24))
}

struct Lids {
    device: ID3D11Device,
    quad: HudQuad,
    /// The lid from above (its soft edge at the bottom) and from below.
    over: ID3D11ShaderResourceView,
    under: ID3D11ShaderResourceView,
    /// Dark at the edges.
    edges: ID3D11ShaderResourceView,
}

// SAFETY: used only on the game's render thread, through the mutex.
unsafe impl Send for Lids {}

static LIDS: Mutex<Option<Lids>> = Mutex::new(None);

/// A lid's column of pixels: black, its last quarter fading out.
fn lid(upwards: bool) -> Vec<u8> {
    const N: usize = 128;
    let mut pixels = vec![0u8; N * 4];
    for i in 0..N {
        let along = (i as f32 + 0.5) / N as f32;
        let along = if upwards { 1.0 - along } else { along };
        pixels[i * 4 + 3] = (255.0 * (1.0 - smooth((along - 0.75) / 0.25))).round() as u8;
    }
    pixels
}

/// The view's dark edges, clear in the middle.
const EDGES: (u32, u32) = (160, 90);
fn dark_edges() -> Vec<u8> {
    let (w, h) = EDGES;
    let mut pixels = vec![0u8; (w * h * 4) as usize];
    for (i, p) in pixels.chunks_exact_mut(4).enumerate() {
        let (x, y) = (i as u32 % w, i as u32 / w);
        let off = |p: u32, long: u32| (p as f32 + 0.5) / long as f32 * 2.0 - 1.0;
        let r = (off(x, w).powi(2) + off(y, h).powi(2)).sqrt();
        p[3] = (235.0 * smooth((r - 0.45) / 0.85)).round() as u8;
    }
    pixels
}

/// Draws the dark edges and the eyelids over everything, if there are any now.
///
/// # Safety
/// `swapchain` is the game's live swap chain, on its render thread, in `Present`.
pub unsafe fn draw_eyes(swapchain: *mut c_void) {
    if crate::telemetry::paused() {
        return;
    }
    let dim = edges(Instant::now());
    let closed = closed(Instant::now());
    if closed <= 0.0 && dim <= 0.004 {
        return;
    }
    // SAFETY: the caller's contract: the live swap chain on the render thread.
    unsafe {
        let Some(swapchain) = IDXGISwapChain::from_raw_borrowed(&swapchain) else { return };
        let Ok(device) = swapchain.GetDevice::<ID3D11Device>() else { return };
        let mut lids = LIDS.lock().unwrap_or_else(|e| e.into_inner());
        if lids.as_ref().is_some_and(|l| l.device != device) {
            *lids = None;
        }
        if lids.is_none() {
            let Ok(back) = swapchain.GetBuffer::<ID3D11Texture2D>(0) else { return };
            let mut desc = D3D11_TEXTURE2D_DESC::default();
            back.GetDesc(&mut desc);
            let format = crate::handset::view_format(desc.Format);
            let made = HudQuad::new(&device).and_then(|quad| {
                let over = crate::hints::upload(&device, 1, 128, &lid(false), format)?;
                let under = crate::hints::upload(&device, 1, 128, &lid(true), format)?;
                let edges = crate::hints::upload(&device, EDGES.0, EDGES.1, &dark_edges(), format)?;
                Ok(Lids { device: device.clone(), quad, over, under, edges })
            });
            match made {
                Ok(made) => *lids = Some(made),
                Err(e) => {
                    log!("needs: the eyes can't be drawn: {e}");
                    return;
                }
            }
        }
        let Some(made) = lids.as_ref() else { return };
        let Ok(context) = made.device.GetImmediateContext() else { return };
        // Closed, each lid's solid part (three quarters of it) reaches past the middle.
        let reach = closed * 1.45;
        for (view, rect, much) in [
            (&made.edges, [-1.0, 1.0, 1.0, -1.0], dim),
            (&made.over, [-1.0, 1.0, 1.0, 1.0 - reach], f32::from(closed > 0.0)),
            (&made.under, [-1.0, -1.0 + reach, 1.0, -1.0], f32::from(closed > 0.0)),
        ] {
            if much <= 0.0 {
                continue;
            }
            if let Err(e) = made.quad.draw(&made.device, &context, swapchain, view, rect, much, None) {
                log!("needs: the eyes not drawn: {e}");
            }
        }
    }
}

/// Whether a point of a need's icon (from -1 to 1, y down) is in it.
fn in_icon(need: usize, x: f32, y: f32) -> bool {
    let near = |ax, ay, bx, by, r| sd_segment(x, y, ax, ay, bx, by) < r;
    match need {
        HUNGER => {
            let fork = near(-0.33, -0.46, -0.33, -0.16, 0.04)
                || near(-0.2, -0.46, -0.2, -0.16, 0.04)
                || near(-0.07, -0.46, -0.07, -0.16, 0.04)
                || near(-0.27, -0.12, -0.13, -0.12, 0.1)
                || near(-0.2, -0.1, -0.2, 0.46, 0.058);
            // The knife's blade: straight at its right, round at its left.
            let down = (y + 0.5) / 0.56;
            let blade = (0.0..=1.0).contains(&down) && x < 0.3 && x > 0.3 - 0.21 * (1.0 - (1.0 - down).powi(2)).sqrt();
            fork || blade || near(0.24, 0.0, 0.24, 0.46, 0.058)
        }
        THIRST => {
            let down = (y + 0.54) / 0.68;
            let round = x.hypot(y - 0.14) < 0.35;
            let point = (0.0..=1.0).contains(&down) && x.abs() < 0.35 * (down * std::f32::consts::FRAC_PI_2).sin().powf(1.25);
            // A glint in it.
            let glint = (x + 0.02).hypot(y - 0.16) > 0.19 && (x + 0.02).hypot(y - 0.16) < 0.25 && x < -0.06 && y > 0.18;
            (round || point) && !glint
        }
        BATHROOM => {
            // A toilet from its side: the tank, its lid, the seat, the bowl and its foot.
            let within = |l: f32, t: f32, r: f32, b: f32| (l..r).contains(&x) && (t..b).contains(&y);
            let bowl = y > 0.02 && y < 0.36 && (x - 0.08).abs() < 0.36 * (1.0 - ((y - 0.02) / 0.42).powi(2)).max(0.0).sqrt();
            within(-0.42, -0.4, -0.14, 0.02) || near(-0.44, -0.46, -0.12, -0.46, 0.035)
                || near(-0.3, -0.03, 0.44, -0.03, 0.045) || bowl || within(-0.1, 0.3, 0.2, 0.44) || near(-0.14, 0.46, 0.24, 0.46, 0.04)
        }
        CALM => {
            // A bolt.
            const BOLT: [[f32; 2]; 6] = [[0.14, -0.54], [-0.34, 0.1], [-0.04, 0.1], [-0.14, 0.54], [0.34, -0.14], [0.04, -0.14]];
            let mut inside = false;
            for (i, [ax, ay]) in BOLT.into_iter().enumerate() {
                let [bx, by] = BOLT[(i + 1) % BOLT.len()];
                if (ay > y) != (by > y) && x < (bx - ax) * (y - ay) / (by - ay) + ax {
                    inside = !inside;
                }
            }
            inside
        }
        _ => {
            let moon = (x + 0.05).hypot(y - 0.06) < 0.42 && (x - 0.15).hypot(y + 0.12) > 0.37;
            let z = near(0.12, -0.42, 0.38, -0.42, 0.04)
                || near(0.38, -0.42, 0.12, -0.12, 0.04)
                || near(0.12, -0.12, 0.38, -0.12, 0.04);
            moon || z
        }
    }
}

/// What the rings show: the needs counted and how full, how big (pixels), and a red one's bright beat.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Rings {
    levels: [Option<u8>; NEEDS],
    ring: u32,
    beat: bool,
    coloured: bool,
}

impl Rings {
    fn size(&self) -> (u32, u32) {
        let n = self.levels.iter().flatten().count() as u32;
        let gap = (self.ring as f32 * GAP).round() as u32;
        (n * self.ring + n.saturating_sub(1) * gap, self.ring)
    }

    /// Premultiplied BGRA.
    fn paint(&self) -> Vec<u8> {
        let (width, height) = self.size();
        let mut pixels = vec![0u8; (width * height * 4) as usize];
        let gap = (self.ring as f32 * GAP).round() as u32;
        const N: u32 = 4;
        for (place, (need, level)) in self.levels.iter().enumerate().filter_map(|(i, l)| Some((i, (*l)?))).enumerate() {
            let left = place as u32 * (self.ring + gap);
            let colour = match level {
                ..=CRITICAL if self.beat => RED,
                ..=CRITICAL => RED.map(|c| c * 0.62),
                _ if self.coloured => OWN[need],
                ..=LOW => AMBER,
                _ => WHITE,
            };
            let full = f32::from(if fills_up(need) { 100 - level } else { level }) / 100.0;
            for y in 0..self.ring {
                for x in 0..self.ring {
                    // What of the pixel is in the disc, in the ring's track, in its full part, in the icon.
                    let [mut disc, mut track, mut arc, mut icon] = [0u32; 4];
                    for s in 0..N * N {
                        let at = |p: u32, s: u32| (p as f32 + (s as f32 + 0.5) / N as f32) / self.ring as f32 * 2.0 - 1.0;
                        let (u, v) = (at(x, s % N), at(y, s / N));
                        let r = u.hypot(v);
                        disc += u32::from(r < 0.98);
                        if (0.76..0.94).contains(&r) {
                            track += 1;
                            // Round from the top, clockwise.
                            let turn = u.atan2(-v) / std::f32::consts::TAU;
                            arc += u32::from(if turn < 0.0 { turn + 1.0 } else { turn } < full);
                        }
                        icon += u32::from(in_icon(need, u, v));
                    }
                    let share = |n: u32| n as f32 / (N * N) as f32;
                    let out = &mut pixels[((y * width + left + x) * 4) as usize..][..4];
                    blend_over(out, [13.0, 14.0, 16.0], 0.72 * share(disc));
                    blend_over(out, WHITE, 0.18 * share(track));
                    blend_over(out, colour, share(arc));
                    blend_over(out, colour, share(icon));
                }
            }
        }
        pixels
    }
}

/// Where the rings go (clip space), kept on the screen.
fn place_on(screen_w: f32, screen_h: f32, look: &NeedsLook, (w, h): (f32, f32)) -> [f32; 4] {
    let margin = screen_h * MARGIN;
    let along = |side: i8, screen: f32, long: f32, offset: i8| {
        let at = match side {
            ..0 => margin,
            0 => (screen - long) * 0.5,
            1.. => screen - long - margin,
        };
        (at + f32::from(offset) / 100.0 * screen).clamp(6.0, (screen - long - 6.0).max(6.0)).round()
    };
    let left = along(look.across, screen_w, w, look.offset_x);
    let top = along(look.down, screen_h, h, look.offset_y);
    let (x, y) = (|px: f32| px / screen_w * 2.0 - 1.0, |py: f32| 1.0 - py / screen_h * 2.0);
    [x(left), y(top), x(left + w), y(top + h)]
}

struct Drawing {
    device: ID3D11Device,
    quad: HudQuad,
    /// The two last painted (a red one beats between two).
    painted: [Option<(Rings, ID3D11ShaderResourceView)>; 2],
    /// The levels last seen, and when one of them last went up.
    seen: [Option<u8>; NEEDS],
    raised: Option<Instant>,
    started: Instant,
}

// SAFETY: used only on the game's render thread, through the mutex.
unsafe impl Send for Drawing {}

static DRAWING: Mutex<Option<Drawing>> = Mutex::new(None);

/// Draws the rings over the game, while it's on and not paused.
///
/// # Safety
/// `swapchain` is the game's live swap chain, on its render thread, in `Present`.
pub unsafe fn draw_rings(swapchain: *mut c_void) {
    if crate::telemetry::paused() {
        return;
    }
    let Some(now) = now() else { return };
    let Some(look) =
        crate::bridge::get().and_then(|b| NeedsLook::unpack(b.host.needs_look.load(Ordering::Acquire))).filter(|l| l.shown)
    else {
        return;
    };
    if now.levels.iter().all(Option::is_none) {
        return;
    }
    // SAFETY: the caller's contract: the live swap chain on the render thread.
    unsafe {
        let Some(swapchain) = IDXGISwapChain::from_raw_borrowed(&swapchain) else { return };
        let Ok(device) = swapchain.GetDevice::<ID3D11Device>() else { return };
        let Ok(back) = swapchain.GetBuffer::<ID3D11Texture2D>(0) else { return };
        let mut desc = D3D11_TEXTURE2D_DESC::default();
        back.GetDesc(&mut desc);
        drop(back);
        let (screen_w, screen_h) = (desc.Width as f32, desc.Height as f32);
        if screen_w < 64.0 || screen_h < 64.0 {
            return;
        }
        let mut drawing = DRAWING.lock().unwrap_or_else(|e| e.into_inner());
        if drawing.as_ref().is_some_and(|d| d.device != device) {
            *drawing = None;
        }
        if drawing.is_none() {
            match HudQuad::new(&device) {
                Ok(quad) => {
                    *drawing = Some(Drawing {
                        device: device.clone(),
                        quad,
                        painted: [None, None],
                        seen: now.levels,
                        raised: None,
                        started: Instant::now(),
                    });
                }
                Err(e) => {
                    log!("needs: the rings can't be drawn: {e}");
                    return;
                }
            }
        }
        let Some(made) = drawing.as_mut() else { return };
        let went_up = now.levels.iter().zip(made.seen).any(|(is, was)| matches!((is, was), (Some(is), Some(was)) if *is > was));
        if went_up {
            made.raised = Some(Instant::now());
        }
        made.seen = now.levels;
        let low = now.levels.iter().flatten().any(|&level| level <= LOW);
        if look.only_low && !low && made.raised.is_none_or(|at| at.elapsed() > RAISED_FOR) {
            return;
        }
        let critical = now.levels.iter().flatten().any(|&level| level <= CRITICAL);
        let beat = !critical || made.started.elapsed().as_millis() / 550 % 2 == 0;
        let ring = (screen_h * RING * f32::from(look.size) / 100.0).round().max(20.0) as u32;
        let rings = Rings { levels: now.levels, ring, beat, coloured: look.coloured };
        let slot = usize::from(!beat);
        if made.painted[slot].as_ref().is_none_or(|(was, _)| *was != rings) {
            let (w, h) = rings.size();
            let format = crate::handset::view_format(desc.Format);
            match crate::hints::upload(&made.device, w, h, &rings.paint(), format) {
                Ok(view) => made.painted[slot] = Some((rings, view)),
                Err(e) => {
                    log!("needs: the rings not painted: {e}");
                    return;
                }
            }
        }
        let Some((_, view)) = made.painted[slot].as_ref() else { return };
        let (w, h) = rings.size();
        let rect = place_on(screen_w, screen_h, &look, (w as f32, h as f32));
        let Ok(context) = made.device.GetImmediateContext() else { return };
        let opacity = f32::from(look.opacity) / 100.0;
        if let Err(e) = made.quad.draw(&made.device, &context, swapchain, view, rect, opacity, None) {
            log!("needs: the rings not drawn: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_eyes_close_and_open_and_a_sleep_is_counted_with_them_closed() {
        let shape = [0.7, 2.0, 0.35];
        assert_eq!(nodding(0.0, shape), Some(0.0));
        assert_eq!(nodding(1.5, shape), Some(1.0));
        assert_eq!(nodding(3.1, shape), None);
        // Woken: open from closed, no jump.
        assert_eq!(nodding(0.0, [0.0, 0.0, 0.8]), Some(1.0));
        assert_eq!(sleeping(SLEEP_COUNTED), Some(1.0));
        assert_eq!(sleeping(SLEEP_UP), Some(1.0));
        assert_eq!(sleeping(SLEEP_DONE), None);
        for step in 1..1030 {
            let (a, b) = (sleeping(step as f32 / 100.0 - 0.01), sleeping(step as f32 / 100.0));
            assert!((a.unwrap_or(0.0) - b.unwrap_or(0.0)).abs() < 0.06, "a jump at {step}");
        }
    }

    #[test]
    fn the_eyes_only_close_when_out_of_sleep_and_for_less_at_speed() {
        assert_eq!(nod_at(60, 10.0), None);
        let hold = |level, speed| nod_at(level, speed).unwrap().0[1];
        assert!(hold(20, 10.0) < 0.2);
        assert!(hold(5, 25.0) < hold(5, 10.0));
    }

    #[test]
    fn closed_lids_meet_past_the_middle() {
        // Their solid three quarters.
        assert!(1.45 * 0.75 > 1.0);
        assert_eq!((lid(false)[3], lid(true)[3]), (255, 0));
    }

    #[test]
    fn a_ring_is_as_full_as_its_level_and_only_the_counted_ones_are_there() {
        let rings = |levels| Rings { levels, ring: 100, beat: true, coloured: false };
        assert_eq!(rings([Some(50), None, Some(9), None, None]).size(), (220, 100));
        let half = rings([Some(50), None, None, None, None]);
        let pixels = half.paint();
        let at = |x: usize, y: usize| pixels[(y * 100 + x) * 4 + 1];
        assert!(at(92, 50) > 200, "the right side full");
        assert!(at(7, 50) < 80, "the left side empty");
        assert_eq!(pixels[3], 0, "the corner see-through");
        // Each its own colour (blue for the thirst), red when it's critical.
        let coloured = |levels| Rings { levels, ring: 100, beat: true, coloured: true }.paint();
        let right = |pixels: &[u8]| [0, 1, 2].map(|k| pixels[(50 * 100 + 92) * 4 + k]);
        let [b, _, r] = right(&coloured([None, Some(80), None, None, None]));
        assert!(b > 200 && r < 120, "{b} {r}");
        let [b, _, r] = right(&coloured([None, None, None, None, Some(10)]));
        assert!(r > 200 && b < 100, "{b} {r}");
        // The stress fills up as the calm goes.
        let stressed = rings([None, None, None, None, Some(25)]).paint();
        assert!(stressed[(50 * 100 + 92) * 4 + 1] > 120 && stressed[(92 * 100 + 50) * 4 + 1] > 120);
        let calm = rings([None, None, None, None, Some(100)]).paint();
        assert!(calm[(50 * 100 + 92) * 4 + 1] < 80);
    }

    #[test]
    fn stress_shows_only_when_it_is_high_and_never_moves_the_view_far() {
        let now = |calm, shakes| NeedsNow { levels: [None, None, None, None, Some(calm)], nods: true, shakes, weak: true, drunk: 0 };
        assert_eq!((tension(&now(60, true)), tension(&now(2, false)), tension(&now(2, true))), (0.0, 0.0, 1.0));
        assert!(tension(&now(20, true)) > 0.3);
        for i in 0..4000 {
            assert!(trembling(i as f32 * 0.01).iter().all(|v| v.abs() <= 1.0));
        }
        assert!(pulse(0.04) > 0.9 && pulse(0.28) > 0.6 && pulse(0.9) < 0.05);
        let edges = dark_edges();
        assert_eq!((edges[3] > 150, edges[(45 * 160 + 80) * 4 + 3]), (true, 0));
    }

    #[test]
    fn stays_on_the_screen_wherever_it_is_put() {
        for (across, down, offset) in [(-1, 1, 50), (1, -1, -50), (0, 0, 50), (1, 1, 50)] {
            let look = NeedsLook { shown: true, only_low: false, across, down, offset_x: offset, offset_y: offset, shop: true, shop_auto: true, pump_auto: true, coloured: true, size: 200, opacity: 90, fuel_price_cents: 620, fuel_speed: 20 };
            let [l, t, r, b] = place_on(1920.0, 1080.0, &look, (400.0, 120.0));
            assert!(l >= -1.0 && r <= 1.0 && t <= 1.0 && b >= -1.0 && l < r && b < t);
        }
    }

    /// Writes the rings as a picture to look at: `NEEDS_BMP=<file>`.
    #[test]
    #[ignore]
    fn picture() {
        let Ok(path) = std::env::var("NEEDS_BMP") else { return };
        let rings = Rings { levels: [Some(82), Some(27), Some(11), Some(40), Some(22)], ring: 180, beat: true, coloured: true };
        let ((w, h), pixels) = (rings.size(), rings.paint());
        let mut file = b"BM".to_vec();
        for v in [54 + w * h * 4, 0, 54, 40, w, h.wrapping_neg(), 1 | 32 << 16, 0, w * h * 4, 0, 0, 0, 0] {
            file.extend_from_slice(&v.to_le_bytes());
        }
        // Over a road's grey.
        for p in pixels.chunks_exact(4) {
            let over = |c: u8| (f32::from(c) + 120.0 * (1.0 - f32::from(p[3]) / 255.0)) as u8;
            file.extend_from_slice(&[over(p[0]), over(p[1]), over(p[2]), 255]);
        }
        std::fs::write(path, file).unwrap();
    }
}
