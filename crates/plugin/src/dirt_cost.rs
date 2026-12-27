//! What the dirt and the drops cost a frame, in the log only, with the dirt's switch on the Launcher's admin screen
//! (owner, 2026-12-24: in the rain, seen from outside, the game fell from ~150 fps to 31-66 with the drops on).
//! Three parts, all on the game's render thread: reading the draws' blocks and telling whose piece each is, drawing
//! each piece again to tag it, and the composite at the frame's end. The processor's time, not the graphics card's.

use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use std::sync::Mutex;

use crate::log;

#[derive(Clone, Copy)]
pub(crate) enum Part {
    Blocks = 0,
    Tags = 1,
    Composite = 2,
    /// The tyre tracks: pressed into their map, and drawn.
    Tracks = 3,
}

/// How often it's written.
const EVERY: Duration = Duration::from_secs(3);

static NANOS: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];
static TIMES: [AtomicU32; 4] = [const { AtomicU32::new(0) }; 4];
/// Since when the sums are, and the frames in them.
static SINCE: Mutex<Option<(Instant, u32)>> = Mutex::new(None);

/// The blocks read back, in the sums: the units' own pieces, others by them, and the rest of the world's.
static READ: [AtomicU32; 3] = [const { AtomicU32::new(0) }; 3];

/// A block read back: `piece`, one of the units' pieces; `ours`, that or by them.
pub(crate) fn read_one(piece: bool, ours: bool) {
    READ[if piece { 0 } else { 2 - usize::from(ours) }].fetch_add(1, Ordering::Relaxed);
}

/// The steps of reading a block.
#[derive(Clone, Copy)]
pub(crate) enum Step {
    Map = 0,
    Copy = 1,
    Unmap = 2,
    Match = 3,
}
static STEPS: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];

/// `work`, timed as `which`'s if the switch is on.
#[inline]
pub(crate) fn step<R>(which: Step, work: impl FnOnce() -> R) -> R {
    if !crate::probes::on(crate::probes::Probe::Dirt) {
        return work();
    }
    let start = Instant::now();
    let done = work();
    STEPS[which as usize].fetch_add(start.elapsed().as_nanos() as u64, Ordering::Relaxed);
    done
}


/// `work`, timed as `part`'s if the switch is on.
#[inline]
pub(crate) fn timed<R>(part: Part, work: impl FnOnce() -> R) -> R {
    if !crate::probes::on(crate::probes::Probe::Dirt) {
        return work();
    }
    let start = Instant::now();
    let done = work();
    NANOS[part as usize].fetch_add(start.elapsed().as_nanos() as u64, Ordering::Relaxed);
    TIMES[part as usize].fetch_add(1, Ordering::Relaxed);
    done
}

/// A frame ended.
pub(crate) fn frame() {
    if !crate::probes::on(crate::probes::Probe::Dirt) {
        return;
    }
    let mut since = SINCE.lock().unwrap_or_else(|e| e.into_inner());
    let (start, frames) = since.get_or_insert((Instant::now(), 0));
    *frames += 1;
    let (took, frames) = (start.elapsed(), *frames);
    if took < EVERY {
        return;
    }
    *since = Some((Instant::now(), 0));
    drop(since);
    let of = |part: Part| {
        let nanos = NANOS[part as usize].swap(0, Ordering::Relaxed);
        let times = TIMES[part as usize].swap(0, Ordering::Relaxed);
        (nanos as f64 / 1e6 / f64::from(frames), times / frames)
    };
    let [pieces, by, world] = READ.each_ref().map(|r| r.swap(0, Ordering::Relaxed));
    let each = f64::from((pieces + by + world).max(1)) * 1e3;
    let [map, copy, unmap, matching] = STEPS.each_ref().map(|s| s.swap(0, Ordering::Relaxed) as f64 / each);
    let (pieces, by, world) = (pieces / frames, by / frames, world / frames);
    let ((blocks, reads), (tags, tagged), (composite, _)) = (of(Part::Blocks), of(Part::Tags), of(Part::Composite));
    let (tracks, _) = of(Part::Tracks);
    log!(
        "dirt cost: a frame {:.1} ms; blocks {blocks:.2} ms ({reads} looked at; read: {pieces} pieces, {by} by them, {world} of the world; each: open {map:.2} us, copy {copy:.2}, close {unmap:.2}, match {matching:.2}), pieces drawn again {tags:.2} ms ({tagged} draws looked at), composite {composite:.2} ms, tyre tracks {tracks:.2} ms; drops {}",
        took.as_secs_f64() * 1e3 / f64::from(frames),
        if crate::dirt::has_visible_rain_drops() { "on" } else { "off" },
    );
}
