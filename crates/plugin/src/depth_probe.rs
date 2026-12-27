//! The cab depth's probe (owner 2026-12-23: the screen and the radio are to go behind the steering wheel, and the depth
//! kept came with single pixels wrong all over, looking to the passenger's side: `cab_depth`). Behind its switch in the
//! Launcher's admin screen (`Probe::CabDepth`): four times, 5 s apart, the middle of the game's depth is written to
//! `logs\profundidade` as it was at each copy of one frame and at its end, with the passes that drew it.

use std::fmt::Write as _;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::core::Interface;

use crate::log;
use crate::probes::{Probe, on};

const SHOTS: u32 = 4;
const EVERY_S: f32 = 5.0;
/// Copies of one frame at most, its end's besides.
const COPIES: usize = 6;
/// Frames waited for the graphics card before the copies are read.
const WAIT_FRAMES: u32 = 6;
/// The part written, texels at most, and where its middle is (parts of the picture).
const PART: [u32; 2] = [1400, 800];
const MIDDLE: [f32; 2] = [0.5, 0.65];

/// Whether this frame's copies are being taken.
static TAKING: AtomicBool = AtomicBool::new(false);

#[derive(Default)]
struct State {
    shots: u32,
    last: Option<Instant>,
    taken: Vec<(String, DXGI_FORMAT, ID3D11Texture2D)>,
    source: Option<ID3D11Texture2D>,
    passes: String,
    /// The pass drawn now: its draws by the viewport's depth range.
    ranges: Vec<([u32; 2], u32)>,
    waited: Option<u32>,
}
struct Shared(State);
// SAFETY: used only on the game's render thread, through the mutex.
unsafe impl Send for Shared {}
static STATE: Mutex<Option<Shared>> = Mutex::new(None);

#[inline]
pub fn taking() -> bool {
    TAKING.load(Ordering::Relaxed)
}

fn with(f: impl FnOnce(&mut State)) {
    let mut state = STATE.lock().unwrap_or_else(|e| e.into_inner());
    f(&mut state.get_or_insert_with(|| Shared(State::default())).0);
}

/// A draw of the main pass, while [`taking`]: its viewport's depth range counted.
///
/// # Safety
/// The game's live context, on its render thread.
pub unsafe fn on_draw(context: &ID3D11DeviceContext) {
    let (mut n, mut vp) = (1u32, D3D11_VIEWPORT::default());
    // SAFETY: a read-only query of the live context.
    unsafe { context.RSGetViewports(&mut n, Some(&mut vp)) };
    let range = [vp.MinDepth.to_bits(), vp.MaxDepth.to_bits()];
    with(|s| {
        if let Some((_, count)) = s.ranges.last_mut().filter(|(last, _)| *last == range) {
            *count += 1;
        } else if s.ranges.len() < 64 {
            s.ranges.push((range, 1));
        }
    });
}

/// The targets set, while [`taking`]: the main pass before them ended (`was_main`), these are `count` with `depth`.
pub fn on_targets(was_main: bool, count: u32, depth: usize) {
    with(|s| {
        if was_main {
            let _ = write!(s.passes, "  main pass ended; draws by depth range:");
            for ([a, b], draws) in std::mem::take(&mut s.ranges) {
                let _ = write!(s.passes, " {:.4}..{:.4} x{draws}", f32::from_bits(a), f32::from_bits(b));
            }
            s.passes.push('\n');
        }
        if depth != 0 && s.passes.len() < 60_000 {
            let _ = writeln!(s.passes, "targets: {count}, depth {depth:#x}");
        }
    });
}

/// The game's depth was just copied for the cab (`scene_capture`), while [`taking`].
///
/// # Safety
/// The game's live context and depth texture, on its render thread.
pub unsafe fn on_copy(context: &ID3D11DeviceContext, source: &ID3D11Texture2D, range: (f32, f32)) {
    with(|s| {
        let name = format!("copia{}", s.taken.len() + 1);
        let _ = writeln!(s.passes, "  {name}: from {:#x}, the world's range {range:.4?}", source.as_raw() as usize);
        s.source = Some(source.clone());
        if s.taken.len() < COPIES {
            // SAFETY: the caller's contract.
            unsafe { keep(s, context, source, name) };
        }
    });
}

/// # Safety
/// As [`on_copy`].
unsafe fn keep(s: &mut State, context: &ID3D11DeviceContext, source: &ID3D11Texture2D, name: String) {
    // SAFETY: the caller's contract; a staging texture of ours, the source's size and format, copied whole.
    unsafe {
        let mut desc = D3D11_TEXTURE2D_DESC::default();
        source.GetDesc(&mut desc);
        if s.taken.is_empty() {
            let _ = writeln!(s.passes, "  the depth's texture: {desc:?}");
        }
        desc.Usage = D3D11_USAGE_STAGING;
        desc.BindFlags = 0;
        desc.CPUAccessFlags = D3D11_CPU_ACCESS_READ.0 as u32;
        desc.MiscFlags = 0;
        let mut made = None;
        let Ok(device) = context.GetDevice() else { return };
        match device.CreateTexture2D(&desc, None, Some(&mut made)) {
            Ok(()) => {
                if let Some(made) = made {
                    context.CopyResource(&made, source);
                    s.taken.push((name, desc.Format, made));
                }
            }
            Err(e) => log!("profundidade: {name} not kept: {e}"),
        }
    }
}

/// At each present: a frame's copies begun, ended, or written.
///
/// # Safety
/// On the game's render thread.
pub unsafe fn on_present() {
    if !on(Probe::CabDepth) {
        if TAKING.swap(false, Ordering::Relaxed) || STATE.try_lock().is_ok_and(|s| s.is_some()) {
            *STATE.lock().unwrap_or_else(|e| e.into_inner()) = None;
        }
        return;
    }
    let was_taking = TAKING.swap(false, Ordering::Relaxed);
    with(|s| {
        if was_taking {
            // The same depth at the frame's end.
            // SAFETY: the texture's own device's context, on its thread (the caller's contract).
            unsafe {
                if let Some(source) = s.source.take()
                    && let Ok(context) = source.GetDevice().and_then(|d| d.GetImmediateContext())
                {
                    keep(s, &context, &source, "fim".to_owned());
                }
            }
            if s.taken.is_empty() {
                log!("profundidade: no copy of the depth in that frame:\n{}", s.passes);
                return;
            }
            s.waited = Some(0);
            return;
        }
        if let Some(waited) = s.waited {
            s.waited = Some(waited + 1);
            if waited >= WAIT_FRAMES {
                s.waited = None;
                s.shots += 1;
                // SAFETY: the caller's contract.
                unsafe { write(s) };
            }
            return;
        }
        if s.shots < SHOTS
            && crate::cab_depth::wanted()
            && !crate::telemetry::paused()
            && s.last.is_none_or(|last| last.elapsed().as_secs_f32() >= EVERY_S)
        {
            s.last = Some(Instant::now());
            s.taken.clear();
            s.passes.clear();
            s.ranges.clear();
            TAKING.store(true, Ordering::Relaxed);
        }
    });
}

/// The copies read and handed to a thread that writes them.
///
/// # Safety
/// On the game's render thread.
unsafe fn write(s: &mut State) {
    let folder = crate::log::log_dir().join("profundidade");
    let shot = s.shots;
    let mut files: Vec<(String, Vec<u8>)> = Vec::new();
    for (name, format, texture) in s.taken.drain(..) {
        // SAFETY: our staging texture, mapped and unmapped here; rows read within its pitch and height.
        unsafe {
            let mut desc = D3D11_TEXTURE2D_DESC::default();
            texture.GetDesc(&mut desc);
            let Ok(context) = texture.GetDevice().and_then(|d| d.GetImmediateContext()) else { continue };
            let texel = match format {
                DXGI_FORMAT_R32G8X24_TYPELESS | DXGI_FORMAT_D32_FLOAT_S8X24_UINT => 8,
                DXGI_FORMAT_R16_TYPELESS | DXGI_FORMAT_D16_UNORM => 2,
                _ => 4,
            };
            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            if let Err(e) = context.Map(&texture, 0, D3D11_MAP_READ, 0, Some(&mut mapped)) {
                log!("profundidade: {name} not read: {e}");
                continue;
            }
            let [x, w] = part(desc.Width, PART[0], MIDDLE[0]);
            let [y, h] = part(desc.Height, PART[1], MIDDLE[1]);
            let kept = texel.min(4);
            let mut bytes = Vec::with_capacity((w * h) as usize * kept);
            for row in y..y + h {
                let line = mapped.pData.cast::<u8>().add(row as usize * mapped.RowPitch as usize);
                for col in x..x + w {
                    bytes.extend_from_slice(std::slice::from_raw_parts(line.add(col as usize * texel), kept));
                }
            }
            context.Unmap(&texture, 0);
            let _ = writeln!(s.passes, "{name}: {w}x{h} at {x},{y} of {}x{}, {format:?}", desc.Width, desc.Height);
            files.push((format!("foto{shot}-{name}.raw"), bytes));
        }
    }
    files.push((format!("foto{shot}.txt"), std::mem::take(&mut s.passes).into_bytes()));
    log!("profundidade: photo {shot} of {SHOTS}, {} files", files.len());
    let _ = std::thread::Builder::new().name("westplay-depth".into()).spawn(move || {
        let _ = std::fs::create_dir_all(&folder);
        for (name, bytes) in files {
            if let Err(e) = std::fs::write(folder.join(&name), bytes) {
                log!("profundidade: {name} not written: {e}");
            }
        }
    });
}

/// Where the part of a side starts and how long it is.
fn part(side: u32, most: u32, middle: f32) -> [u32; 2] {
    let length = side.min(most);
    let start = (side as f32 * middle - length as f32 / 2.0).max(0.0) as u32;
    [start.min(side - length), length]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_part_stays_in_the_picture() {
        assert_eq!(part(1920, 1400, 0.5), [260, 1400]);
        assert_eq!(part(1080, 800, 0.65), [280, 800]);
        assert_eq!(part(720, 800, 0.65), [0, 720]);
    }
}
