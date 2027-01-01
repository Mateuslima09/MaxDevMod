//! Over each other player's head in the Convoy's multiplayer (owner 2026-12-21: "aparecer o falantezinho quando a
//! pessoa estiver falando em cima da cabeça do personagem. E também o nome da pessoa"): their name, and a green
//! loudspeaker while they speak. The names can be turned off (the Launcher's Multijogador screen: the app then says
//! none, `Avatar::name`), the loudspeaker stays. `character::remote` says where the heads are, each frame; the camera
//! is the walking one on foot (`character`) or the cab's (`seats`).

use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{COLORREF, SIZE};
use windows::Win32::Graphics::Direct3D11::{
    D3D11_TEXTURE2D_DESC, ID3D11Device, ID3D11ShaderResourceView, ID3D11Texture2D,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT;
use windows::Win32::Graphics::Dxgi::IDXGISwapChain;
use windows::Win32::Graphics::Gdi::{
    ANTIALIASED_QUALITY, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CLIP_DEFAULT_PRECIS, CreateCompatibleDC,
    CreateDIBSection, CreateFontW, CreateSolidBrush, DEFAULT_CHARSET, DIB_RGB_COLORS, DeleteDC, DeleteObject, Ellipse,
    FW_BOLD, FW_NORMAL, GdiFlush, GetStockObject, GetTextExtentPoint32W, HFONT, HGDIOBJ, NULL_PEN,
    OUT_DEFAULT_PRECIS, RoundRect, SelectObject, SetBkMode, SetTextColor, TRANSPARENT, TextOutW,
};
use windows::core::{Interface, w};

use crate::handset::{Quad, view_format};
use crate::log;

/// Over the head this much (metres); farther than this, no tag.
const OVER_HEAD: f64 = 0.3;
const SEEN_WITHIN: f64 = 45.0;
/// Full size up to this far (metres), smaller farther, down to this.
const FULL_WITHIN: f64 = 6.0;
const SMALLEST: f64 = 0.6;
/// A camera or tags not said again within this are gone.
const FRESH: Duration = Duration::from_millis(250);

/// One player's tag: over the head at `eyes` (world metres), the name (empty: none), whether they speak now.
#[derive(Clone, Debug, PartialEq)]
pub struct Tag {
    pub eyes: [f64; 3],
    pub name: String,
    pub talking: bool,
}

#[derive(Clone, Copy)]
struct Camera {
    at: [f64; 3],
    dir: [f64; 3],
    fov_y: f64,
    when: Instant,
}

static CAMERA: Mutex<Option<Camera>> = Mutex::new(None);
static TAGS: Mutex<Option<(Instant, Vec<Tag>)>> = Mutex::new(None);

/// The walking camera this frame: its place and its look (radians, the game's way).
pub fn camera_on_foot(at: [f64; 3], yaw: f32, pitch: f32) {
    let ((sy, cy), (sp, cp)) = (f64::from(yaw).sin_cos(), f64::from(pitch).sin_cos());
    camera(at, [-sy * cp, sp, -cy * cp], crate::brake_smoke::walking_fov_y());
    let mut walked = WALKED.lock().unwrap_or_else(|e| e.into_inner());
    walked.insert(0, (Instant::now(), at, crate::hose_draw::view_of(yaw, pitch)));
    walked.truncate(WALKED_KEPT);
}

type Walked = (Instant, [f64; 3], [[f32; 3]; 3]);
/// The walking camera of the last frames, the newest first: its place and its turn (world -> view).
static WALKED: Mutex<Vec<Walked>> = Mutex::new(Vec::new());
const WALKED_KEPT: usize = 6;

/// The walking camera's turn (world -> view), if it's the one now.
pub fn walking_turn() -> Option<[[f32; 3]; 3]> {
    let walked = WALKED.lock().unwrap_or_else(|e| e.into_inner());
    walked.first().filter(|(when, _, _)| when.elapsed() < FRESH).map(|(_, _, turn)| *turn)
}

/// Where the walking camera was when it was turned as `rot` (the picture is a frame or two behind it); the newest
/// while it isn't turning.
pub fn walked_at(rot: &[[f32; 3]; 3]) -> Option<[f64; 3]> {
    let walked = WALKED.lock().unwrap_or_else(|e| e.into_inner());
    let off = |turn: &[[f32; 3]; 3]| -> f32 { (0..9).map(|i| (turn[i / 3][i % 3] - rot[i / 3][i % 3]).powi(2)).sum::<f32>().sqrt() };
    let mut best: Option<(f32, [f64; 3])> = None;
    for (_, at, turn) in walked.iter().filter(|(when, _, _)| when.elapsed() < FRESH) {
        let off = off(turn);
        if best.is_none_or(|(least, _)| off < least - 1e-3) {
            best = Some((off, *at));
        }
    }
    best.map(|(_, at)| at)
}

/// How far `at` is from where the walking camera was in one of the last frames.
pub fn off_walked(at: [f64; 3]) -> Option<f64> {
    let walked = WALKED.lock().unwrap_or_else(|e| e.into_inner());
    let off = |from: &[f64; 3]| (0..3).map(|i| (from[i] - at[i]).powi(2)).sum::<f64>().sqrt();
    walked.iter().filter(|(when, _, _)| when.elapsed() < FRESH).map(|(_, from, _)| off(from)).min_by(f64::total_cmp)
}

/// The camera this frame: its place, the way it looks (a world direction) and its vertical field of view (radians).
pub fn camera(at: [f64; 3], dir: [f64; 3], fov_y: f64) {
    *CAMERA.lock().unwrap_or_else(|e| e.into_inner()) = Some(Camera { at, dir, fov_y, when: Instant::now() });
}

/// The camera last said, if it still is: its place and the way it looks.
pub fn looking() -> Option<([f64; 3], [f64; 3])> {
    let camera = (*CAMERA.lock().unwrap_or_else(|e| e.into_inner()))?;
    (camera.when.elapsed() < FRESH).then_some((camera.at, camera.dir))
}

/// The camera's turn (world -> view) and place, once it's been still for a few of the caller's frames.
pub fn still_camera() -> Option<([[f32; 3]; 3], [f64; 3])> {
    static WAS: Mutex<Option<([f64; 3], [f64; 3], u32)>> = Mutex::new(None);
    let (at, dir) = looking()?;
    let mut was = WAS.lock().unwrap_or_else(|e| e.into_inner());
    let moved = |a: [f64; 3], b: [f64; 3]| (0..3).any(|i| (a[i] - b[i]).abs() > 0.002);
    let frames = was.filter(|(a, d, _)| !moved(*a, at) && !moved(*d, dir)).map_or(0, |(_, _, frames)| frames + 1);
    *was = Some((at, dir, frames));
    let (yaw, pitch) = ((-dir[0]).atan2(-dir[2]) as f32, dir[1].clamp(-1.0, 1.0).asin() as f32);
    (frames >= 5).then(|| (crate::hose_draw::view_of(yaw, pitch), at))
}

/// The other players' tags this frame.
pub fn set(tags: Vec<Tag>) {
    let mut now = TAGS.lock().unwrap_or_else(|e| e.into_inner());
    *now = (!tags.is_empty()).then(|| (Instant::now(), tags));
}

/// Whether there are tags now (the cab is then looked for in the draws, `float_screen`).
pub fn any() -> bool {
    TAGS.lock().unwrap_or_else(|e| e.into_inner()).as_ref().is_some_and(|(when, _)| when.elapsed() < FRESH)
}

/// Where a world place is on the screen (pixels) seen from the cab, with the camera of the very picture shown: the
/// interior's modelview and lens (`float_screen::cab_this_frame`), whose space is the truck's from the head's default
/// place. (By the look the SDK tells and the options' field of view the names slid as the camera turned: owner
/// 2026-12-22.)
fn from_cab(
    at: [f64; 3],
    truck: &crate::telemetry::Truck,
    head: [f32; 3],
    (modelview, lens): &(crate::dirt_render::M4, crate::dirt_render::M4),
    (sw, sh): (f32, f32),
) -> Option<(f32, f32)> {
    let d = [0, 1, 2].map(|i| at[i] - truck.position[i]);
    let local: [f32; 3] = std::array::from_fn(|i| {
        let axis = crate::character::seats::turned(truck, std::array::from_fn(|k| if k == i { 1.0 } else { 0.0 }));
        (axis[0] * d[0] + axis[1] * d[1] + axis[2] * d[2]) as f32 - head[i]
    });
    let by = |m: &crate::dirt_render::M4, r: usize, p: [f32; 3]| m[r][0] * p[0] + m[r][1] * p[1] + m[r][2] * p[2] + m[r][3];
    let seen = [0, 1, 2].map(|r| by(modelview, r, local));
    let w = by(lens, 3, seen);
    (w > 0.15).then(|| ((by(lens, 0, seen) / w * 0.5 + 0.5) * sw, (0.5 - by(lens, 1, seen) / w * 0.5) * sh))
}

/// How big a tag is at `distance` (metres): 1 near, smaller farther.
fn size_at(distance: f64) -> f64 {
    (FULL_WITHIN / distance.max(0.1)).clamp(SMALLEST, 1.0)
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct PaintKey {
    name: String,
    talking: bool,
    height_px: u32,
}

const BG: u32 = 0x1C1714;
const TALKING: u32 = 0x5FB82E;
const TEXT: u32 = 0xFFFFFF;

/// The tag's pixels (premultiplied BGRA): drawn twice as big, then each 2×2 averaged. `None`: nothing to show.
fn paint(key: &PaintKey) -> Option<(u32, u32, Vec<u8>)> {
    if key.name.is_empty() && !key.talking {
        return None;
    }
    let em = ((key.height_px as f32) * 0.0145).clamp(11.0, 24.0) * 2.0;
    let pad = (em * 0.4).round() as i32;
    let dot = (em * 1.3).round() as i32;
    let gap = (em * 0.35).round() as i32;
    // SAFETY: GDI objects made, drawn into a DIB of our own, flushed, copied out and let go here.
    unsafe {
        let dc = CreateCompatibleDC(None);
        if dc.is_invalid() {
            return None;
        }
        let font = |size: f32, weight: i32, face: windows::core::PCWSTR| -> HFONT {
            CreateFontW(
                -(size.round() as i32),
                0,
                0,
                0,
                weight,
                0,
                0,
                0,
                DEFAULT_CHARSET,
                OUT_DEFAULT_PRECIS,
                CLIP_DEFAULT_PRECIS,
                ANTIALIASED_QUALITY,
                0,
                face,
            )
        };
        let name_font = font(em, FW_BOLD.0 as i32, w!("Segoe UI"));
        let icon = font(em * 0.8, FW_NORMAL.0 as i32, w!("Segoe MDL2 Assets"));
        let measure = |f: HFONT, text: &[u16]| {
            SelectObject(dc, HGDIOBJ(f.0));
            let mut size = SIZE::default();
            let _ = GetTextExtentPoint32W(dc, text, &mut size);
            (size.cx, size.cy)
        };
        let name: Vec<u16> = key.name.encode_utf16().collect();
        let (name_w, name_h) = if name.is_empty() { (0, 0) } else { measure(name_font, &name) };
        let icon_w = if key.talking { dot } else { 0 };
        let between = if key.talking && !name.is_empty() { gap } else { 0 };
        // Even, so nothing is lost halving it.
        let width = (pad * 2 + icon_w + between + name_w + 1) & !1;
        let height = (pad + dot + 1) & !1;
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits: *mut c_void = std::ptr::null_mut();
        let Ok(bitmap) = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0) else {
            for f in [name_font, icon] {
                let _ = DeleteObject(HGDIOBJ(f.0));
            }
            let _ = DeleteDC(dc);
            return None;
        };
        let old_bitmap = SelectObject(dc, HGDIOBJ(bitmap.0));
        let old_pen = SelectObject(dc, GetStockObject(NULL_PEN));
        std::ptr::write_bytes(bits as *mut u8, 0, (width * height * 4) as usize);
        let fill = |color: u32, shape: &dyn Fn()| {
            let brush = CreateSolidBrush(COLORREF(color));
            let before = SelectObject(dc, HGDIOBJ(brush.0));
            shape();
            SelectObject(dc, before);
            let _ = DeleteObject(HGDIOBJ(brush.0));
        };
        fill(BG, &|| {
            let _ = RoundRect(dc, 0, 0, width + 1, height + 1, height, height);
        });
        SetBkMode(dc, TRANSPARENT);
        if key.talking {
            let (dx, dy) = (pad, (height - dot) / 2);
            fill(TALKING, &|| {
                let _ = Ellipse(dc, dx, dy, dx + dot + 1, dy + dot + 1);
            });
            // Segoe MDL2's loudspeaker ("Volume").
            let speaker: Vec<u16> = "\u{E767}".encode_utf16().collect();
            let (sw, sh) = measure(icon, &speaker);
            SetTextColor(dc, COLORREF(TEXT));
            let _ = TextOutW(dc, dx + (dot - sw) / 2, dy + (dot - sh) / 2, &speaker);
        }
        if !name.is_empty() {
            SelectObject(dc, HGDIOBJ(name_font.0));
            SetTextColor(dc, COLORREF(TEXT));
            let _ = TextOutW(dc, pad + icon_w + between, (height - name_h) / 2, &name);
        }
        let _ = GdiFlush();
        let raw = std::slice::from_raw_parts(bits as *const u8, (width * height * 4) as usize).to_vec();
        SelectObject(dc, old_pen);
        SelectObject(dc, old_bitmap);
        let _ = DeleteObject(HGDIOBJ(bitmap.0));
        // The fonts let go by the DC first (deleted with it).
        let _ = DeleteDC(dc);
        for f in [name_font, icon] {
            let _ = DeleteObject(HGDIOBJ(f.0));
        }
        Some(crate::voice_hud::downsample(&raw, width as usize, height as usize, 0.88))
    }
}

struct Painted {
    size: (u32, u32),
    view: ID3D11ShaderResourceView,
}

struct Renderer {
    device: ID3D11Device,
    quad: Quad,
    format: DXGI_FORMAT,
    painted: HashMap<PaintKey, Painted>,
}

// SAFETY: used only on the game's render thread (`Present`), behind the mutex.
unsafe impl Send for Renderer {}

static DRAWING: Mutex<Option<Result<Renderer, ()>>> = Mutex::new(None);
/// More textures kept than this (names come and gone): all painted again.
const MOST_PAINTED: usize = 64;

/// Draws the tags on each presented frame.
///
/// # Safety
/// `swapchain` is the game's live swap chain, on the render thread inside `Present`.
pub unsafe fn on_present(swapchain: *mut c_void) {
    let tags = match &*TAGS.lock().unwrap_or_else(|e| e.into_inner()) {
        Some((when, tags)) if when.elapsed() < FRESH => tags.clone(),
        _ => return,
    };
    let camera = *CAMERA.lock().unwrap_or_else(|e| e.into_inner());
    let Some(camera) = camera.filter(|c| c.when.elapsed() < FRESH) else { return };
    if crate::telemetry::paused() {
        return;
    }
    // SAFETY: the live swap chain on the game's render thread (the caller's contract).
    unsafe {
        let Some(swapchain) = IDXGISwapChain::from_raw_borrowed(&swapchain) else { return };
        let Ok(device) = swapchain.GetDevice::<ID3D11Device>() else { return };
        let Ok(back) = swapchain.GetBuffer::<ID3D11Texture2D>(0) else { return };
        let mut desc = D3D11_TEXTURE2D_DESC::default();
        back.GetDesc(&mut desc);
        drop(back);
        let (sw, sh) = (desc.Width as f32, desc.Height as f32);
        let format = view_format(desc.Format);
        let mut guard = DRAWING.lock().unwrap_or_else(|e| e.into_inner());
        if matches!(&*guard, Some(Ok(r)) if r.device != device || r.format != format) {
            *guard = None;
        }
        if guard.is_none() {
            *guard = Some(
                Quad::new(&device)
                    .map(|quad| Renderer { device: device.clone(), quad, format, painted: HashMap::new() })
                    .map_err(|e| log!("name tags: couldn't make their quad: {e}")),
            );
        }
        let Some(Ok(renderer)) = guard.as_mut() else { return };
        let Ok(context) = device.GetImmediateContext() else { return };
        let cab = if crate::character::walking() { None } else { crate::float_screen::cab_this_frame() };
        let (truck, head) = (crate::telemetry::truck(), crate::telemetry::head_default());
        // The farthest first, the nearest over them.
        let mut placed: Vec<(f64, f32, f32, Tag)> = tags
            .into_iter()
            .filter_map(|tag| {
                let at = [0, 1, 2].map(|i| tag.eyes[i] - camera.at[i] + if i == 1 { OVER_HEAD } else { 0.0 });
                let distance = (at[0] * at[0] + at[1] * at[1] + at[2] * at[2]).sqrt();
                let (x, y) = match &cab {
                    Some(cab) => from_cab([0, 1, 2].map(|i| at[i] + camera.at[i]), &truck, head, cab, (sw, sh))?,
                    None => crate::seat_bubble::project_with(at, camera.dir, sw, sh, camera.fov_y)?,
                };
                (distance < SEEN_WITHIN).then_some((distance, x, y, tag))
            })
            .collect();
        placed.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (distance, x, y, tag) in placed {
            let key = PaintKey { name: tag.name, talking: tag.talking, height_px: desc.Height };
            if !renderer.painted.contains_key(&key) {
                let Some((w, h, pixels)) = paint(&key) else { continue };
                if renderer.painted.len() >= MOST_PAINTED {
                    renderer.painted.clear();
                }
                match crate::hints::upload(&device, w, h, &pixels, format) {
                    Ok(view) => {
                        if renderer.painted.is_empty() {
                            log!("name tags: shown over a player's head");
                        }
                        renderer.painted.insert(key.clone(), Painted { size: (w, h), view });
                    }
                    Err(e) => {
                        log!("name tags: texture upload failed: {e}");
                        return;
                    }
                }
            }
            let Some(tex) = renderer.painted.get(&key) else { continue };
            let size = size_at(distance) as f32;
            let (bw, bh) = ((tex.size.0 as f32 * size).round(), (tex.size.1 as f32 * size).round());
            let (left, top) = ((x - bw / 2.0).round(), (y - bh).round());
            if left + bw < 0.0 || top + bh < 0.0 || left > sw || top > sh {
                continue;
            }
            let rect =
                [left / sw * 2.0 - 1.0, 1.0 - top / sh * 2.0, (left + bw) / sw * 2.0 - 1.0, 1.0 - (top + bh) / sh * 2.0];
            if let Err(e) = renderer.quad.draw(&renderer.device, &context, swapchain, &tex.view, rect) {
                log!("name tags: draw failed: {e}");
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tag_shows_the_name_the_loudspeaker_or_both_and_nothing_without_either() {
        let key = |name: &str, talking| PaintKey { name: name.into(), talking, height_px: 1080 };
        assert!(paint(&key("", false)).is_none());
        let name = paint(&key("Tr Pereira", false)).unwrap();
        let both = paint(&key("Tr Pereira", true)).unwrap();
        let icon = paint(&key("", true)).unwrap();
        assert!(icon.0 < name.0 && name.0 < both.0, "{} {} {}", icon.0, name.0, both.0);
        for (w, h, pixels) in [name, both, icon] {
            assert_eq!(pixels.len(), (w * h * 4) as usize);
        }
    }

    #[test]
    fn the_name_is_over_the_head_away_from_the_middle_too() {
        // The owner's picture (2026-12-22): a head 241 pixels right of the middle had its name at 198.
        let at = |fov: f64| {
            let (x, _) = crate::seat_bubble::project_with([2.23, 0.0, -10.0], [0.0, 0.0, -1.0], 1884.0, 1079.0, fov).unwrap();
            x - 942.0
        };
        // With no picture read yet: its usual.
        assert!((at(crate::brake_smoke::walking_fov_y()) - 280.0).abs() < 3.0, "{}", at(crate::brake_smoke::walking_fov_y()));
        assert!((at(55f64.to_radians()) / at(crate::brake_smoke::walking_fov_y()) - 198.0 / 241.0).abs() < 0.01);
    }

    #[test]
    fn from_the_cab_it_is_where_the_same_camera_puts_it() {
        let truck = crate::telemetry::Truck { position: [1000.0, 20.0, -500.0], heading: 0.2, pitch: 0.01, ..crate::telemetry::truck() };
        let head = [-0.6f32, 2.4, -1.5];
        let fov = 56f64.to_radians();
        let (sw, sh) = (1920.0f32, 1080.0f32);
        let f = (1.0 / (fov / 2.0).tan()) as f32;
        let lens = [[f * sh / sw, 0.0, 0.0, 0.0], [0.0, f, 0.0, 0.0], [0.0, 0.0, 0.0066, 0.1], [0.0, 0.0, -1.0, 0.0]];
        // Looking a quarter of the way to the right, level in the truck.
        let (s, c) = (-0.5f32).sin_cos();
        let modelview = [[c, 0.0, -s, 0.0], [0.0, 1.0, 0.0, 0.0], [s, 0.0, c, 0.0], [0.0, 0.0, 0.0, 1.0]];
        let turned = |v| crate::character::seats::turned(&truck, v);
        let eye = turned(head.map(f64::from));
        let to = turned([6.0, -0.4, -9.0]);
        let at = [0, 1, 2].map(|i| truck.position[i] + eye[i] + to[i]);
        let (x, y) = from_cab(at, &truck, head, &(modelview, lens), (sw, sh)).unwrap();
        // In the truck's own axes, the usual way.
        let dir = [f64::from(-s), 0.0, f64::from(-c)];
        let (wx, wy) = crate::seat_bubble::project_with([6.0, -0.4, -9.0], dir, sw, sh, fov).unwrap();
        assert!((x - wx).abs() < 0.5 && (y - wy).abs() < 0.5, "{x} {y} {wx} {wy}");
    }

    #[test]
    fn a_head_straight_ahead_is_at_the_middle_and_one_behind_nowhere() {
        // Looking north (yaw 0: -z).
        camera_on_foot([10.0, 2.0, 5.0], 0.0, 0.0);
        let camera = CAMERA.lock().unwrap().unwrap();
        let on = |at: [f64; 3]| {
            let at = [0, 1, 2].map(|i| at[i] - camera.at[i]);
            crate::seat_bubble::project_with(at, camera.dir, 1920.0, 1080.0, camera.fov_y)
        };
        let (x, y) = on([10.0, 2.0, -5.0]).unwrap();
        assert!((x - 960.0).abs() < 0.5 && (y - 540.0).abs() < 0.5);
        let (right, _) = on([12.0, 2.0, -5.0]).unwrap();
        assert!(right > 960.0, "east is to the right facing north");
        assert!(on([10.0, 2.0, 15.0]).is_none());
        assert_eq!(size_at(2.0), 1.0);
        assert!(size_at(12.0) < 1.0 && size_at(40.0) == SMALLEST);
    }
}
