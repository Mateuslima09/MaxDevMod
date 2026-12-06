//! Our own dirt textures (estudo §3.4, fase 3): drawn by this code when the renderer starts, nothing read from disk,
//! nothing of anyone else's. Each one tiles (its left edge meets its right, its top its bottom) so the composite can
//! repeat it over a whole trailer, sampled from three sides (triplanar) in the piece's own frame.
//!
//! Five layers, RGBA8, 512 px with every mip (about 7 MB):
//! - 0 dust: R broad coat, G sand grain, B speckles, A relief height.
//! - 1 mud: R splashes (blobs with spiky rims and their droplets), G cracks of a dried crust, B relief height,
//!   A rings left by dried drops.
//! - 2 streaks (v runs down the face): R rain/spray streaks, G their fine detail, B relief height, A dried drop marks.
//! - 3 relief slopes: R,G the dust height's slope along u,v; B,A the mud's. 0.5 is flat.
//! - 4 snow foam: R bubbles (white cells, thin dark walls between them), G lumps of thickness, B runs of foam
//!   sliding down (v runs down; the composite scrolls it), A pores (the darkest gaps).
//!
//! The mips are what keeps the pattern still under a moving camera: far away the composite samples a smaller one,
//! already averaged, instead of fading noise octaves by hand.

pub const SIZE: usize = 512;
pub const LAYERS: usize = 5;

/// One layer's mips, largest first: `(size, texels)`.
pub type Mips = Vec<(usize, Vec<[u8; 4]>)>;

fn hash(x: i32, y: i32, seed: u32) -> u32 {
    let mut h = (x as u32).wrapping_mul(0x8da6_b343) ^ (y as u32).wrapping_mul(0xd816_3841) ^ seed.wrapping_mul(0xcb1a_b31f);
    h ^= h >> 13;
    h = h.wrapping_mul(0x5bd1_e995);
    h ^= h >> 15;
    h
}

fn rnd(x: i32, y: i32, seed: u32) -> f32 {
    (hash(x, y, seed) & 0x00ff_ffff) as f32 / 16_777_216.0
}

fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Gradient noise on a lattice that repeats every `px` by `py` cells: about -1..1.
fn noise(x: f32, y: f32, px: i32, py: i32, seed: u32) -> f32 {
    let (xf, yf) = (x.floor(), y.floor());
    let (fx, fy) = (x - xf, y - yf);
    let (xi, yi) = (xf as i32, yf as i32);
    let corner = |cx: i32, cy: i32, ox: f32, oy: f32| {
        let a = rnd(cx.rem_euclid(px), cy.rem_euclid(py), seed) * std::f32::consts::TAU;
        a.cos() * ox + a.sin() * oy
    };
    let fade = |t: f32| t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
    let (u, v) = (fade(fx), fade(fy));
    let a = corner(xi, yi, fx, fy);
    let b = corner(xi + 1, yi, fx - 1.0, fy);
    let c = corner(xi, yi + 1, fx, fy - 1.0);
    let d = corner(xi + 1, yi + 1, fx - 1.0, fy - 1.0);
    let top = a + (b - a) * u;
    let bot = c + (d - c) * u;
    (top + (bot - top) * v) * 1.41
}

/// Octaves of `noise` over the tile (u, v in 0..1), `fx` by `fy` cells at the first: 0..1, mean about 0.5.
fn fbm(u: f32, v: f32, fx: i32, fy: i32, octaves: u32, seed: u32) -> f32 {
    let (mut sum, mut amp, mut norm) = (0.0, 0.5, 0.0);
    let (mut cx, mut cy) = (fx, fy);
    for o in 0..octaves {
        sum += amp * noise(u * cx as f32, v * cy as f32, cx, cy, seed.wrapping_add(o * 7919));
        norm += amp;
        amp *= 0.5;
        cx *= 2;
        cy *= 2;
    }
    (0.5 + 0.5 * sum / norm * 1.6).clamp(0.0, 1.0)
}

/// The nearest feature point of a tiling `n` by `n` cell grid: (distance, second distance, its cell's hash,
/// offset to it), distances in cells.
struct Cell {
    f1: f32,
    f2: f32,
    id: u32,
    dx: f32,
    dy: f32,
}

fn worley(u: f32, v: f32, n: i32, seed: u32) -> Cell {
    let (x, y) = (u * n as f32, v * n as f32);
    let (xi, yi) = (x.floor() as i32, y.floor() as i32);
    let mut best = Cell { f1: 9.0, f2: 9.0, id: 0, dx: 0.0, dy: 0.0 };
    for j in -1..=1 {
        for i in -1..=1 {
            let (cx, cy) = (xi + i, yi + j);
            let (wx, wy) = (cx.rem_euclid(n), cy.rem_euclid(n));
            let px = cx as f32 + rnd(wx, wy, seed);
            let py = cy as f32 + rnd(wx, wy, seed ^ 0x9e37_79b9);
            let (dx, dy) = (px - x, py - y);
            let d = (dx * dx + dy * dy).sqrt();
            if d < best.f1 {
                best.f2 = best.f1;
                best = Cell { f1: d, f2: best.f2, id: hash(wx, wy, seed ^ 0x51ed_270b), dx, dy };
            } else if d < best.f2 {
                best.f2 = d;
            }
        }
    }
    best
}

fn id_rnd(id: u32, k: u32) -> f32 {
    rnd(id as i32, k as i32, 0x2545_f491)
}

/// A field of round dots: each cell has one with chance `chance`, its radius `r0..r1` of a cell, soft rim.
fn dots(u: f32, v: f32, n: i32, chance: f32, r0: f32, r1: f32, seed: u32) -> f32 {
    let c = worley(u, v, n, seed);
    if id_rnd(c.id, 1) > chance {
        return 0.0;
    }
    let r = r0 + (r1 - r0) * id_rnd(c.id, 2);
    smoothstep(r, r * 0.65, c.f1)
}

fn dust(u: f32, v: f32) -> [f32; 4] {
    let coat = fbm(u, v, 4, 4, 5, 11);
    let grain = fbm(u, v, 64, 64, 3, 23);
    let speck = dots(u, v, 40, 0.55, 0.10, 0.32, 31).max(0.8 * dots(u, v, 96, 0.45, 0.12, 0.30, 37));
    let height = (0.35 * coat + 0.30 * grain + 0.45 * speck).clamp(0.0, 1.0);
    [coat, grain, speck, height]
}

/// `u, v` pushed about by a tiling noise, `amount` of the tile: cells and rings come out uneven, not drawn with
/// a compass.
fn warped(u: f32, v: f32, cells: i32, amount: f32, seed: u32) -> (f32, f32) {
    let wu = fbm(u, v, cells, cells, 3, seed) - 0.5;
    let wv = fbm(u, v, cells, cells, 3, seed ^ 0x68e3_1da4) - 0.5;
    (u + 2.0 * amount * wu, v + 2.0 * amount * wv)
}

fn mud(u: f32, v: f32) -> [f32; 4] {
    // Splashes: an uneven blob whose rim breaks into jags at two sizes, the thickest at its middle, with its
    // droplets thrown round it.
    let (su, sv) = warped(u, v, 12, 0.035, 41);
    let c = worley(su, sv, 7, 41);
    let mut blob = 0.0;
    let mut thick = 0.0;
    if id_rnd(c.id, 1) < 0.7 {
        let r = 0.16 + 0.20 * id_rnd(c.id, 2);
        let ang = c.dy.atan2(c.dx) / std::f32::consts::TAU + 0.5;
        let row = id_rnd(c.id, 3) * 64.0;
        let jag = 0.28 * noise(ang * 9.0, row, 9, 64, 43) + 0.18 * noise(ang * 27.0, row, 27, 64, 44);
        let reach = r * (1.0 + jag);
        blob = smoothstep(reach, reach * 0.82, c.f1);
        thick = blob * (1.0 - c.f1 / reach.max(1e-3)).clamp(0.0, 1.0);
    }
    let (du, dv) = warped(u, v, 24, 0.012, 45);
    let drops = dots(du, dv, 28, 0.5, 0.08, 0.22, 47).max(0.8 * dots(du, dv, 70, 0.35, 0.10, 0.26, 48));
    let splash = blob.max(0.85 * drops);
    let body = fbm(u, v, 16, 16, 3, 53);
    // A dried crust's cracks: the seams between cells.
    let (ku, kv) = warped(u, v, 10, 0.025, 59);
    let k = worley(ku, kv, 18, 59);
    let crack = (1.0 - smoothstep(0.0, 0.07, k.f2 - k.f1)) * smoothstep(0.35, 0.6, fbm(u, v, 6, 6, 2, 60));
    // Rings a drop leaves as it dries.
    let (ru, rv) = warped(u, v, 20, 0.012, 61);
    let rc = worley(ru, rv, 22, 61);
    let ring = if id_rnd(rc.id, 1) < 0.4 {
        let r = 0.25 + 0.15 * id_rnd(rc.id, 2);
        let ang = rc.dy.atan2(rc.dx) / std::f32::consts::TAU + 0.5;
        let broken = smoothstep(-0.2, 0.3, noise(ang * 5.0, id_rnd(rc.id, 3) * 64.0, 5, 64, 62));
        smoothstep(0.06, 0.0, (rc.f1 - r).abs()) * (0.6 + 0.4 * body) * broken
    } else {
        0.0
    };
    let height = ((0.25 * body + 0.75 * (0.5 * splash + 0.5 * thick + 0.3 * drops)) * (1.0 - 0.5 * crack)).clamp(0.0, 1.0);
    [splash, crack, height, ring]
}

fn streaks(u: f32, v: f32) -> [f32; 4] {
    // Lines run down the face (v): narrow across, long along, each column its own strength, each starting and
    // stopping where a slower noise says.
    let column = 0.62 + 0.5 * noise(u * 48.0, 0.5, 48, 1, 71);
    let lines = 0.5 + 0.45 * (noise(u * 64.0, v * 4.0, 64, 4, 73) + 0.5 * noise(u * 128.0, v * 8.0, 128, 8, 79));
    let runs = 0.5 + 0.5 * noise(u * 24.0, v * 2.0, 24, 2, 83);
    let mask = smoothstep(0.50, 0.78, lines) * smoothstep(0.30, 0.70, column) * smoothstep(0.35, 0.65, runs);
    let fine = 0.5 + 0.5 * noise(u * 160.0, v * 12.0, 160, 12, 89);
    let (mu, mv) = warped(u, v, 24, 0.008, 97);
    let c = worley(mu, mv, 34, 97);
    let mark = if id_rnd(c.id, 1) < 0.35 {
        let r = 0.18 + 0.14 * id_rnd(c.id, 2);
        (smoothstep(0.05, 0.0, (c.f1 - r).abs()) * 0.9 + smoothstep(r, r * 0.7, c.f1) * 0.25).min(1.0)
    } else {
        0.0
    };
    [mask, fine, mask * (0.45 + 0.25 * fine), mark]
}

/// Snow foam, as it looks on a truck's side (owner's reference picture, 2026-12-06): soft creamy mounds, fingers of
/// foam hanging from them with rounded ends, a thin wet film between, and loose round bubbles in the film.
/// R height of the foam (mounds and fingers; the composite thresholds it by how much foam there is), G the bubbles'
/// bright rims, B their insides (darker, see-through), A how far down a finger reaches (0 at its root, 1 at its tip).
fn foam(u: f32, v: f32) -> [f32; 4] {
    // Mounds: a smooth field, a little taller than wide, soft-topped.
    let mound_at = |u: f32, v: f32| {
        let (wu, wv) = warped(u, v, 4, 0.04, 151);
        ((fbm(wu, wv, 3, 2, 4, 153) - 0.25) / 0.6).clamp(0.0, 1.0)
    };
    let mound = mound_at(u, v);
    // Fingers: the foam's lower edges break into drips. Lanes across, each with its own width and length; a lane
    // hangs a finger wherever there is a mound above it within that length, round in section, thinning to a drop.
    let lane_n = 12;
    let x = u * lane_n as f32;
    let lane = (x.floor() as i32).rem_euclid(lane_n);
    let fx = x - x.floor();
    let mut finger: f32 = 0.0;
    let mut reach: f32 = 0.0;
    if rnd(lane, 0, 157) < 0.75 {
        let centre = 0.5 + (rnd(lane, 1, 157) - 0.5) * 0.3;
        let width = 0.30 + 0.16 * rnd(lane, 2, 157);
        let length = 0.05 + 0.22 * rnd(lane, 4, 157);
        let dx = (fx - centre).abs();
        if dx < width {
            // The nearest foam above within the lane's length: the finger's root; how far down from it, its taper.
            for step in 1..=24 {
                let t = step as f32 / 24.0;
                let m = mound_at(u, v - length * t);
                if m < 0.42 {
                    continue;
                }
                let w = width * (1.0 - 0.30 * t);
                let section = (1.0 - (dx / w).powi(2)).max(0.0).sqrt();
                finger = section * (1.0 - 0.25 * t) * smoothstep(0.42, 0.60, m);
                reach = t;
                break;
            }
        }
    }
    let height = mound.max(finger * 0.90);
    // Loose bubbles: two sizes, a bright rim round a darker see-through middle.
    let bubble = |n: i32, chance: f32, seed: u32| {
        let c = worley(u, v, n, seed);
        if id_rnd(c.id, 1) > chance {
            return (0.0, 0.0);
        }
        let r = 0.12 + 0.26 * id_rnd(c.id, 2);
        let rim = smoothstep(0.07, 0.0, (c.f1 - r).abs()) * (0.6 + 0.4 * (-c.dy / r.max(1e-3)).clamp(0.0, 1.0));
        let inside = smoothstep(r, r * 0.7, c.f1);
        (rim, inside)
    };
    let (r1, i1) = bubble(40, 0.30, 161);
    let (r2, i2) = bubble(96, 0.22, 163);
    [height, r1.max(r2), i1.max(i2), reach]
}

/// A layer's top mip as floats, `size` by `size` (u, v at texel centres).
fn layer(index: usize, size: usize) -> Vec<[f32; 4]> {
    let f: fn(f32, f32) -> [f32; 4] = match index {
        0 => dust,
        1 => mud,
        4 => foam,
        _ => streaks,
    };
    let mut out = Vec::with_capacity(size * size);
    for y in 0..size {
        for x in 0..size {
            out.push(f((x as f32 + 0.5) / size as f32, (y as f32 + 0.5) / size as f32));
        }
    }
    out
}

/// The slopes of two heights (`a` from one layer's channel, `b` from another's), wrapping at the edges.
fn slopes(a: &[[f32; 4]], ac: usize, b: &[[f32; 4]], bc: usize, size: usize) -> Vec<[f32; 4]> {
    // Heights change across a few texels at the top mip: this brings a speck's rim to about ±1.
    let k = 4.0 * size as f32 / 512.0;
    let at = |t: &[[f32; 4]], c: usize, x: usize, y: usize| t[(y % size) * size + (x % size)][c];
    let mut out = Vec::with_capacity(size * size);
    for y in 0..size {
        for x in 0..size {
            let (xl, xr, yu, yd) = ((x + size - 1) % size, x + 1, (y + size - 1) % size, y + 1);
            let s = |t: &[[f32; 4]], c: usize| {
                let du = (at(t, c, xr, y) - at(t, c, xl, y)) * 0.5 * k;
                let dv = (at(t, c, x, yd) - at(t, c, x, yu)) * 0.5 * k;
                (0.5 + 0.5 * du.clamp(-1.0, 1.0), 0.5 + 0.5 * dv.clamp(-1.0, 1.0))
            };
            let (au, av) = s(a, ac);
            let (bu, bv) = s(b, bc);
            out.push([au, av, bu, bv]);
        }
    }
    out
}

fn to_u8(px: &[[f32; 4]]) -> Vec<[u8; 4]> {
    px.iter().map(|p| p.map(|c| (c.clamp(0.0, 1.0) * 255.0 + 0.5) as u8)).collect()
}

/// Every mip down to 1 px, each the 2x2 average of the one above.
fn mips(top: Vec<[u8; 4]>, size: usize) -> Mips {
    let mut out: Mips = vec![(size, top)];
    while out.last().map(|m| m.0).unwrap_or(1) > 1 {
        let (s, prev) = out.last().unwrap();
        let (s, half) = (*s, *s / 2);
        let mut next = Vec::with_capacity(half * half);
        for y in 0..half {
            for x in 0..half {
                let mut acc = [0u32; 4];
                for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    let p = prev[(2 * y + dy) * s + 2 * x + dx];
                    for c in 0..4 {
                        acc[c] += u32::from(p[c]);
                    }
                }
                next.push(acc.map(|a| ((a + 2) / 4) as u8));
            }
        }
        out.push((half, next));
    }
    out
}

static READY: std::sync::OnceLock<Vec<Mips>> = std::sync::OnceLock::new();

/// Draws the textures on a thread of their own when the plugin loads (about a second): the renderer, made on the
/// game's render thread later, then finds them ready instead of stalling a frame.
pub fn warm_up() {
    let _ = std::thread::Builder::new().name("dirt-tex".into()).spawn(|| {
        let _ = ready();
    });
}

/// The textures at [`SIZE`], drawn once (waits if the warm-up thread is still at it).
pub fn ready() -> &'static [Mips] {
    READY.get_or_init(|| generate(SIZE))
}

/// All four layers at `size` (a power of two), each with its mips.
pub fn generate(size: usize) -> Vec<Mips> {
    let d = layer(0, size);
    let m = layer(1, size);
    let s = layer(2, size);
    let r = slopes(&d, 3, &m, 2, size);
    let f = layer(4, size);
    [d, m, s, r, f].into_iter().map(|l| mips(to_u8(&l), size)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_layer_meets_itself_at_the_tile_edges() {
        for f in [dust as fn(f32, f32) -> [f32; 4], mud, streaks, foam] {
            for i in 0..16 {
                let t = i as f32 / 16.0 + 0.013;
                let (a, b) = (f(0.0, t), f(1.0, t));
                let (c, d) = (f(t, 0.0), f(t, 1.0));
                for k in 0..4 {
                    assert!((a[k] - b[k]).abs() < 1e-3, "left/right {k}: {} vs {}", a[k], b[k]);
                    assert!((c[k] - d[k]).abs() < 1e-3, "top/bottom {k}: {} vs {}", c[k], d[k]);
                }
            }
        }
    }

    #[test]
    fn layers_carry_their_detail_and_mips_down_to_one_pixel() {
        let layers = generate(64);
        assert_eq!(layers.len(), LAYERS);
        for l in &layers {
            assert_eq!(l.len(), 7);
            assert_eq!(l.last().unwrap().0, 1);
        }
        // Not flat: each channel of the colour layers spreads.
        for l in layers[..3].iter().chain(&layers[4..]) {
            for c in 0..4 {
                let (mut lo, mut hi) = (255u8, 0u8);
                for p in &l[0].1 {
                    lo = lo.min(p[c]);
                    hi = hi.max(p[c]);
                }
                assert!(hi - lo > 60, "channel {c} flat: {lo}..{hi}");
            }
        }
        // Slopes average out flat.
        let one = layers[3].last().unwrap().1[0];
        for c in 0..4 {
            assert!((i32::from(one[c]) - 128).abs() < 12, "slope {c} mean {}", one[c]);
        }
    }

    /// Prints each channel's mean (the 1 px mip): `cargo test -p westplay-plugin --lib dirt_tex::tests::means -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn means() {
        for (i, l) in generate(256).iter().enumerate() {
            let m = l.last().unwrap().1[0];
            println!("layer {i}: {:.3} {:.3} {:.3} {:.3}", m[0] as f32 / 255.0, m[1] as f32 / 255.0, m[2] as f32 / 255.0, m[3] as f32 / 255.0);
        }
    }

    /// Writes the four layers as pictures to look at: `cargo test -p westplay-plugin --lib dirt_tex -- --ignored`.
    #[test]
    #[ignore]
    fn write_pictures() {
        let dir = std::env::var("DIRT_TEX_OUT").unwrap_or_else(|_| std::env::temp_dir().display().to_string());
        let layers = generate(SIZE);
        for (li, l) in layers.iter().enumerate().filter(|(i, _)| std::env::var("DIRT_TEX_LAYER").map_or(true, |w| w == i.to_string())) {
            for c in 0..4 {
                let (s, px) = &l[0];
                let mut bmp = Vec::new();
                let row = s * 3;
                let data = row * s;
                bmp.extend_from_slice(b"BM");
                bmp.extend_from_slice(&((54 + data) as u32).to_le_bytes());
                bmp.extend_from_slice(&0u32.to_le_bytes());
                bmp.extend_from_slice(&54u32.to_le_bytes());
                bmp.extend_from_slice(&40u32.to_le_bytes());
                bmp.extend_from_slice(&(*s as i32).to_le_bytes());
                bmp.extend_from_slice(&(-(*s as i32)).to_le_bytes());
                bmp.extend_from_slice(&1u16.to_le_bytes());
                bmp.extend_from_slice(&24u16.to_le_bytes());
                bmp.extend_from_slice(&[0u8; 24]);
                for p in px {
                    bmp.extend_from_slice(&[p[c], p[c], p[c]]);
                }
                std::fs::write(format!("{dir}/dirt_tex_{li}_{c}.bmp"), bmp).unwrap();
            }
        }
    }
}
