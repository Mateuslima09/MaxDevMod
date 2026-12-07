//! Where the game keeps the seat's adjustment (owner 2026-12-06: "a way to go to the passenger's seat, and to the
//! bed, sat on it; without leaving the cab, only where you are"). The plan: the game's own interior camera, with
//! its head moved past the seat's limits, so the interior stays the game's. First, where that head's offset is.
//!
//! In the log only (`seat probe:` lines): the camera manager's cameras by class name, once; then, five times a
//! second, the cameras' objects, the core object and what the interior camera points to, read as floats; each
//! float's correlation with the SDK's head offset (each axis) kept as it goes. Every 15 s, once the head has moved
//! 3 cm or more on some axis, the floats that follow it best: where, which axis, how well, how much per metre.
//! The player adjusts the seat with the game's keys, looking ahead, for a minute.

use std::time::Instant;

use super::memory::{CORE_SIZE, MANAGER_LIST, class_name, read};
use crate::log;
use crate::navigation::Image;

/// How much of each camera, of each thing the interior camera points to, and of the core object is read (bytes);
/// and where in the interior camera pointers are followed.
const CAMERA_ROOM: usize = 0x1000;
const POINTED_ROOM: usize = 0x400;
const POINTERS_IN: usize = 0x800;
/// Samples a second, and seconds between reports.
const EVERY: f32 = 0.2;
const REPORT: f32 = 15.0;
/// The head's movement (metres) on an axis before a report, and a candidate's least range.
const MOVED: f64 = 0.03;
const LEAST_RANGE: f64 = 0.01;
const MOST_FOUND: usize = 16;

struct Block {
    at: usize,
    len: usize,
    name: String,
}

/// Running sums for one float against the three axes.
#[derive(Clone, Default)]
struct Sums {
    bad: bool,
    x: f64,
    xx: f64,
    xy: [f64; 3],
    low: f64,
    high: f64,
    last: f32,
}

pub(super) struct SeatProbe {
    blocks: Vec<Block>,
    sums: Vec<Sums>,
    n: f64,
    y: [f64; 3],
    yy: [f64; 3],
    y_low: [f64; 3],
    y_high: [f64; 3],
    last_sample: Instant,
    last_report: Instant,
}

impl SeatProbe {
    /// The blocks to read: every camera, the core object, and what the interior camera points to.
    ///
    /// # Safety
    /// `core` is the game's core object; reads are guarded.
    pub(super) unsafe fn new(image: &Image, core: usize) -> Result<Self, &'static str> {
        // SAFETY: every read guarded.
        unsafe {
            let manager = (0..CORE_SIZE)
                .step_by(8)
                .filter_map(|off| read::<usize>(core + off))
                .find(|&p| class_name(image, p).as_deref() == Some("camera_manager"))
                .ok_or("no camera manager")?;
            let list = read::<usize>(manager + MANAGER_LIST).ok_or("no camera list")?;
            let count = read::<usize>(manager + MANAGER_LIST + 8).filter(|&c| c <= 64).ok_or("no camera count")?;
            let mut blocks = vec![Block { at: core, len: CORE_SIZE & !3, name: "core".into() }];
            let mut names = Vec::new();
            let mut interior = Vec::new();
            for i in 0..count {
                let Some(camera) = read::<usize>(list + i * 8).filter(|&c| c > 0x10000) else { continue };
                let name = class_name(image, camera).unwrap_or_else(|| "?".into());
                names.push(format!("{i}={name}"));
                if name.contains("interior") || name.contains("cabin") {
                    interior.push(camera);
                }
                blocks.push(Block { at: camera, len: CAMERA_ROOM, name: format!("cam{i}:{name}") });
            }
            log!("seat probe: cameras {} (manager +{:#x} in core)", names.join(", "), manager - core);
            if interior.is_empty() {
                log!("seat probe: no interior camera by name; pointers followed from every camera");
                interior = blocks.iter().skip(1).map(|b| b.at).collect();
            }
            for &camera in &interior {
                let mut seen = 0;
                for off in (0..POINTERS_IN).step_by(8) {
                    let Some(p) = read::<usize>(camera + off) else { continue };
                    if p < 0x10000 || p & 7 != 0 || image.contains(p) || blocks.iter().any(|b| b.at == p) {
                        continue;
                    }
                    if read::<[u8; 16]>(p).is_none() || read::<[u8; 16]>(p + POINTED_ROOM - 16).is_none() {
                        continue;
                    }
                    let name = class_name(image, p).unwrap_or_default();
                    blocks.push(Block { at: p, len: POINTED_ROOM, name: format!("cam@{camera:#x}+{off:#x}->{name}") });
                    seen += 1;
                }
                log!("seat probe: camera {camera:#x}: {seen} pointed blocks");
            }
            let floats: usize = blocks.iter().map(|b| b.len / 4).sum();
            log!("seat probe: {} blocks, {floats} floats watched", blocks.len());
            Ok(Self {
                blocks,
                sums: vec![Sums { low: f64::MAX, high: f64::MIN, ..Sums::default() }; floats],
                n: 0.0,
                y: [0.0; 3],
                yy: [0.0; 3],
                y_low: [f64::MAX; 3],
                y_high: [f64::MIN; 3],
                last_sample: Instant::now(),
                last_report: Instant::now(),
            })
        }
    }

    /// One frame: a sample now and then, and a report. `offset` is the SDK's head offset (the cab's space).
    pub(super) fn frame(&mut self, offset: [f32; 3]) {
        if self.last_sample.elapsed().as_secs_f32() < EVERY {
            return;
        }
        self.last_sample = Instant::now();
        let mut values = Vec::with_capacity(self.sums.len());
        for block in &self.blocks {
            // SAFETY: guarded read of the game's memory.
            let Some(bytes) = (unsafe { read_bytes(block.at, block.len) }) else {
                values.extend(std::iter::repeat_n(f32::NAN, block.len / 4));
                continue;
            };
            values.extend(bytes.chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())));
        }
        self.n += 1.0;
        let y = offset.map(f64::from);
        for k in 0..3 {
            self.y[k] += y[k];
            self.yy[k] += y[k] * y[k];
            self.y_low[k] = self.y_low[k].min(y[k]);
            self.y_high[k] = self.y_high[k].max(y[k]);
        }
        for (s, &v) in self.sums.iter_mut().zip(&values) {
            if s.bad {
                continue;
            }
            if !v.is_finite() || v.abs() > 1.0e4 {
                s.bad = true;
                continue;
            }
            let x = f64::from(v);
            s.x += x;
            s.xx += x * x;
            for k in 0..3 {
                s.xy[k] += x * y[k];
            }
            s.low = s.low.min(x);
            s.high = s.high.max(x);
            s.last = v;
        }
        if self.last_report.elapsed().as_secs_f32() >= REPORT {
            self.last_report = Instant::now();
            self.report(offset);
        }
    }

    fn report(&self, offset: [f32; 3]) {
        let moved: Vec<usize> = (0..3).filter(|&k| self.y_high[k] - self.y_low[k] >= MOVED).collect();
        log!(
            "seat probe: {} samples; head offset now {:.3} {:.3} {:.3}, ranges {:.3} {:.3} {:.3}",
            self.n,
            offset[0],
            offset[1],
            offset[2],
            self.y_high[0] - self.y_low[0],
            self.y_high[1] - self.y_low[1],
            self.y_high[2] - self.y_low[2]
        );
        if moved.is_empty() || self.n < 20.0 {
            return;
        }
        let n = self.n;
        // (r, block, offset in it, axis, slope, last, range)
        let mut found: Vec<(f64, usize, usize, usize, f64, f32, f64)> = Vec::new();
        let mut index = 0;
        for (b, block) in self.blocks.iter().enumerate() {
            for f in 0..block.len / 4 {
                let s = &self.sums[index];
                index += 1;
                if s.bad || s.high - s.low < LEAST_RANGE {
                    continue;
                }
                let vx = s.xx - s.x * s.x / n;
                for &k in &moved {
                    let vy = self.yy[k] - self.y[k] * self.y[k] / n;
                    let cov = s.xy[k] - s.x * self.y[k] / n;
                    if vx <= 0.0 || vy <= 0.0 {
                        continue;
                    }
                    let r = cov / (vx * vy).sqrt();
                    if r.abs() >= 0.9 {
                        found.push((r, b, f * 4, k, cov / vy, s.last, s.high - s.low));
                    }
                }
            }
        }
        found.sort_by(|a, b| b.0.abs().total_cmp(&a.0.abs()));
        log!("seat probe: {} floats follow the head (|r| >= 0.9)", found.len());
        for (r, b, off, k, slope, last, range) in found.into_iter().take(MOST_FOUND) {
            let block = &self.blocks[b];
            log!(
                "seat probe:   {} +{off:#x} (at {:#x}) axis {} r {r:.4} slope {slope:.3} now {last:.4} range {range:.3}",
                block.name,
                block.at + off,
                ["x", "y", "z"][k]
            );
        }
    }
}

/// `len` bytes at `at`, if readable.
///
/// # Safety
/// None beyond the read being the system's checked copy.
unsafe fn read_bytes(at: usize, len: usize) -> Option<Vec<u8>> {
    use windows::Win32::System::Diagnostics::Debug::ReadProcessMemory;
    use windows::Win32::System::Threading::GetCurrentProcess;
    let mut bytes = vec![0u8; len];
    let mut got = 0usize;
    // SAFETY: into `bytes`, its own length; the process's own memory, through the system's checked copy.
    let ok = unsafe {
        ReadProcessMemory(GetCurrentProcess(), at as *const _, bytes.as_mut_ptr().cast(), len, Some(&mut got))
    };
    (ok.is_ok() && got == len).then_some(bytes)
}
