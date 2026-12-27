//! Where the air hose's base and pistol stand in the cab (owner 2026-12-23: "the same as the screen and the radio"):
//! put against what the cab has behind them, so they don't slide as the game leans the driver's head, and moved with
//! the mouse in the hose's position mode. The hose itself is `air_hose`.

use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, Ordering};

use crate::cab_depth::Reader;
use crate::dirt_render::M4;
use crate::float_panel::{Done, Snap};

type V3 = [f32; 3];

pub const BASE: usize = 0;
pub const GUN: usize = 1;

/// The mouse is the position mode's; something is to be measured.
static MOUSE: AtomicBool = AtomicBool::new(false);
static MEASURING: AtomicBool = AtomicBool::new(false);
static MOUSE_X: AtomicI32 = AtomicI32::new(0);
static MOUSE_Y: AtomicI32 = AtomicI32::new(0);
static WHEEL: AtomicI32 = AtomicI32::new(0);
static BUTTONS: AtomicU32 = AtomicU32::new(0);

const NOTCH: i32 = 120;
/// A press this near a spot (pixels at 1080 lines) takes that one; elsewhere, the one chosen before.
const NEAR: f32 = 150.0;
/// Out of the panel by this much (metres), as the radio.
const OUT: f32 = 0.012;
/// Half the patch measured round a spot (metres).
const PATCH: f32 = 0.035;
/// Measured again this many times (the head moving, no cab there) before it's left where it is.
const TRIES: u32 = 4;

pub fn takes_mouse() -> bool {
    MOUSE.load(Ordering::Acquire)
}

pub fn mouse_moved(dx: i32, dy: i32) {
    MOUSE_X.fetch_add(dx, Ordering::Relaxed);
    MOUSE_Y.fetch_add(dy, Ordering::Relaxed);
}

pub fn wheel(by: i32) {
    WHEEL.fetch_add(by, Ordering::Relaxed);
}

pub fn button(index: usize, down: bool) {
    if down {
        BUTTONS.fetch_or(1 << index, Ordering::AcqRel);
    } else {
        BUTTONS.fetch_and(!(1 << index), Ordering::AcqRel);
    }
}

/// Whether the cab's depth is needed for it.
pub fn needs_depth() -> bool {
    MEASURING.load(Ordering::Relaxed) || takes_mouse()
}

pub fn set_measuring(on: bool) {
    MEASURING.store(on, Ordering::Relaxed);
}

/// This frame's picture and camera.
pub struct View<'a> {
    pub picture: [f32; 2],
    pub projection: &'a M4,
    pub modelview: &'a M4,
    pub from_view: &'a M4,
}

/// What the mouse did: the spot chosen, where it goes now, whether it's on the panel (else moved freely), the wheel.
pub struct Moved {
    pub chosen: usize,
    pub to: Option<(V3, bool)>,
    pub notches: i32,
    /// Where the pointer is drawn (the cab's space).
    pub pointer: V3,
}

pub struct Placing {
    using: bool,
    cursor: [f32; 2],
    was_buttons: u32,
    wheel_left: i32,
    under: Reader<(V3, V3)>,
    panel: Option<V3>,
    snaps: [Snap; 2],
    asked: [bool; 2],
    tries: [u32; 2],
}

fn point(m: &M4, p: V3) -> V3 {
    std::array::from_fn(|r| m[r][0] * p[0] + m[r][1] * p[1] + m[r][2] * p[2] + m[r][3])
}

fn along(a: V3, way: V3, t: f32) -> V3 {
    std::array::from_fn(|i| a[i] + way[i] * t)
}

fn less(a: V3, b: V3) -> V3 {
    std::array::from_fn(|i| a[i] - b[i])
}

fn unit(a: V3) -> V3 {
    let l = a.iter().map(|v| v * v).sum::<f32>().sqrt().max(1e-6);
    a.map(|v| v / l)
}

impl View<'_> {
    fn eye(&self) -> V3 {
        point(self.from_view, [0.0; 3])
    }

    /// The pixel a point of the cab is seen at; `None`: behind the eyes.
    fn pixel(&self, p: V3) -> Option<[f32; 2]> {
        let v = point(self.modelview, p);
        let away = -v[2];
        if away < 0.05 {
            return None;
        }
        let ndc = [0, 1].map(|r: usize| {
            let row = &self.projection[r];
            (row[0] * v[0] + row[1] * v[1] + row[2] * v[2]) / away
        });
        Some([(ndc[0] * 0.5 + 0.5) * self.picture[0], (0.5 - ndc[1] * 0.5) * self.picture[1]])
    }

    /// From the eyes through a pixel, one metre along the look (the cab's space).
    fn way(&self, pixel: [f32; 2]) -> V3 {
        let ndc = [pixel[0] / self.picture[0] * 2.0 - 1.0, 1.0 - pixel[1] / self.picture[1] * 2.0];
        let p = self.projection;
        let ray = [(ndc[0] + p[0][2]) / p[0][0], (ndc[1] + p[1][2]) / p[1][1], -1.0];
        less(point(self.from_view, ray), self.eye())
    }

    fn well_inside(&self, pixel: [f32; 2]) -> bool {
        (0..2).all(|i| (0.08..0.92).contains(&(pixel[i] / self.picture[i])))
    }
}

impl Placing {
    pub const fn new() -> Self {
        Self {
            using: false,
            cursor: [0.0; 2],
            was_buttons: 0,
            wheel_left: 0,
            under: Reader { texel: None, asked: None },
            panel: None,
            snaps: [Snap::new("mangueira (base)"), Snap::new("mangueira (pistola)")],
            asked: [false; 2],
            tries: [0; 2],
        }
    }

    /// The mouse given back.
    pub fn leave(&mut self) {
        MOUSE.store(false, Ordering::Release);
        BUTTONS.store(0, Ordering::Release);
        self.using = false;
        self.was_buttons = 0;
        self.panel = None;
        self.under.forget();
    }

    /// The spot `which`, at `at`, measured while it's in sight: `Some(Some(place))` once it's against the cab,
    /// `Some(None)` when there's nothing behind it. Out of sight it waits.
    ///
    /// # Safety
    /// On the game's render thread.
    pub unsafe fn measure(&mut self, which: usize, at: V3, view: &View) -> Option<Option<V3>> {
        if !view.pixel(at).is_some_and(|p| view.well_inside(p)) {
            return None;
        }
        if !self.asked[which] {
            self.asked[which] = true;
            self.snaps[which].ask();
        }
        let v = point(view.modelview, at);
        let place = [[1.0, 0.0, 0.0, v[0]], [0.0, 1.0, 0.0, v[1]], [0.0, 0.0, 1.0, v[2]], [0.0, 0.0, 0.0, 1.0]];
        // SAFETY: on the game's render thread (the caller's contract).
        let done = unsafe {
            self.snaps[which].step(view.picture, view.projection, &place, [-PATCH, -PATCH, PATCH, PATCH], view.eye())
        }?;
        self.asked[which] = false;
        match done {
            Done::Scaled(times, eye) => {
                self.tries[which] = 0;
                Some(Some(along(eye, less(at, eye), times)))
            }
            Done::Nothing => {
                self.tries[which] += 1;
                (self.tries[which] >= TRIES).then(|| {
                    self.tries[which] = 0;
                    None
                })
            }
        }
    }

    /// Moved meanwhile: what was measured isn't its place any more.
    pub fn forget(&mut self, which: usize) {
        self.snaps[which].drop_it();
        (self.asked[which], self.tries[which]) = (false, 0);
    }

    /// A frame of the position mode's mouse: left puts the spot on what's under the pointer, right moves it freely
    /// (the wheel nearer and further).
    ///
    /// # Safety
    /// On the game's render thread.
    pub unsafe fn mouse(&mut self, spots: [V3; 2], chosen: usize, dt: f32, view: &View) -> Moved {
        let size = view.picture;
        if !self.using {
            self.using = true;
            let inside = |p: &[f32; 2]| (0..2).all(|i| (0.0..size[i]).contains(&p[i]));
            self.cursor = view.pixel(spots[chosen]).filter(inside).unwrap_or([size[0] * 0.5, size[1] * 0.5]);
            (MOUSE_X.store(0, Ordering::Relaxed), MOUSE_Y.store(0, Ordering::Relaxed));
            WHEEL.store(0, Ordering::Relaxed);
            BUTTONS.store(0, Ordering::Release);
            MOUSE.store(true, Ordering::Release);
        }
        let speed = size[1] / 1080.0;
        let by = [MOUSE_X.swap(0, Ordering::Relaxed) as f32 * speed, MOUSE_Y.swap(0, Ordering::Relaxed) as f32 * speed];
        for i in 0..2 {
            self.cursor[i] = (self.cursor[i] + by[i]).clamp(0.0, size[i] - 1.0);
        }
        self.wheel_left += WHEEL.swap(0, Ordering::Relaxed);
        let notches = self.wheel_left / NOTCH;
        self.wheel_left -= notches * NOTCH;

        let buttons = BUTTONS.load(Ordering::Acquire) & 3;
        let mut chosen = chosen;
        if buttons != 0 && self.was_buttons == 0 {
            chosen = self.nearest(&spots, view, speed).unwrap_or(chosen);
        }
        self.was_buttons = buttons;

        let (eye, way) = (view.eye(), view.way(self.cursor));
        let pointer = along(eye, way, 0.30);
        let at = spots[chosen];
        let seen = point(view.modelview, at);
        let away = (-seen[2]).max(0.15);
        let across = [
            by[0] * 2.0 / size[0] / view.projection[0][0] * away,
            -by[1] * 2.0 / size[1] / view.projection[1][1] * away,
            0.0,
        ];
        let still = across == [0.0; 3];
        let free = |nearer: f32| point(view.from_view, along(along(seen, across, 1.0), unit(seen), nearer));
        let mut to = None;
        if buttons == 1 {
            // SAFETY: on the game's render thread (the caller's contract).
            if let Some((away, (eye, way))) = unsafe { self.under.step(self.cursor, size, view.projection, (eye, way)) } {
                self.panel = away.map(|away| along(eye, way, away));
            }
            to = match self.panel {
                Some(panel) => {
                    let there = along(panel, unit(less(eye, panel)), OUT);
                    Some((along(at, less(there, at), (dt * 18.0).min(1.0)), true))
                }
                None if still => None,
                None => Some((free(0.0), false)),
            };
        } else {
            self.panel = None;
            self.under.forget();
            if buttons & 2 != 0 && (!still || notches != 0) {
                to = Some((free(notches as f32 * 0.015), false));
            }
        }
        Moved { chosen, to, notches: if buttons == 0 { notches } else { 0 }, pointer }
    }

    fn nearest(&self, spots: &[V3; 2], view: &View, speed: f32) -> Option<usize> {
        let far = |i: usize| view.pixel(spots[i]).map(|p| (p[0] - self.cursor[0]).hypot(p[1] - self.cursor[1]));
        [BASE, GUN]
            .into_iter()
            .filter_map(|i| far(i).map(|far| (i, far)))
            .filter(|(_, far)| *far < NEAR * speed)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pixel_and_the_way_through_it_are_the_same_point() {
        let projection: M4 = [[0.9, 0.0, 0.02, 0.0], [0.0, 1.7, -0.01, 0.0], [0.0, 0.0, 0.0066, 0.1], [0.0, 0.0, -1.0, 0.0]];
        // The head turned a quarter to the right, and moved.
        let modelview: M4 = [[0.0, 0.0, 1.0, 0.3], [0.0, 1.0, 0.0, -0.1], [-1.0, 0.0, 0.0, 0.2], [0.0, 0.0, 0.0, 1.0]];
        let from_view = crate::dirt_render::invert_m4(&modelview).unwrap();
        let view = View { picture: [1920.0, 1080.0], projection: &projection, modelview: &modelview, from_view: &from_view };
        let p = [1.1, -0.2, -0.35];
        let pixel = view.pixel(p).unwrap();
        let away = -point(&modelview, p)[2];
        let back = along(view.eye(), view.way(pixel), away);
        assert!((0..3).all(|i| (back[i] - p[i]).abs() < 1e-4), "{back:?}");
        assert_eq!(view.pixel([-1.1, 0.0, 0.0]), None);
    }
}
