//! The convenience store walked into (`westplay_shared::shop_room`): the room `tools/conveniencia/interior.py` made, its
//! light baked into its pictures, kept with the people (`own_character::dir`, `sala/`: `sala.bin` and `sala_<n>.dds`).
//! All of it glows by itself (`eut2.dif.lum`, as the game's screens do): the same by day and by night, whatever the sun.
//! Without those files, a plain one of the same size: walls that glow, and boxes for what stands in it.

use std::path::Path;

use westplay_shared::needs::HAD_ITEMS;
use westplay_shared::shop_room::{BASKET, DOOR, FULL, HALF, HIGH, MOVERS, OUTSIDE_FROM, STATIONS, THINGS, outside, run};

use crate::nozzle::{STRIDE, described, made, shaped};

pub(crate) const DIR: &str = "model/westplay";
const NAMES: [&str; 2] = ["wp_room", "wp_roomfur"];
const TEXTURE: &str = "wp_room_all";
/// The texture: four squares of this many pixels (floor and ceiling above, wall and wood below).
const SQUARE: usize = 128;
/// How thick the walls are, seen from outside (metres): so the sun's shadow has something to fall from.
const THICK: f32 = 0.2;

#[derive(Clone, Copy)]
enum Square {
    Floor,
    Ceiling,
    Wall,
    Wood,
}

#[derive(Default)]
struct Shape {
    vertices: Vec<[f32; 8]>,
    indices: Vec<u16>,
}

impl Shape {
    /// A flat piece: its corner, its two sides, the way it faces. Its square of the texture whole on it.
    fn flat(&mut self, corner: [f32; 3], a: [f32; 3], b: [f32; 3], faces: [f32; 3], square: Square) {
        let (u0, v0) = match square {
            Square::Floor => (0.0, 0.0),
            Square::Ceiling => (0.5, 0.0),
            Square::Wall => (0.0, 0.5),
            Square::Wood => (0.5, 0.5),
        };
        let first = self.vertices.len() as u16;
        // (A little in from its edge: the square beside it doesn't show.)
        for (s, t) in [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)] {
            let p: [f32; 3] = std::array::from_fn(|i| corner[i] + a[i] * s + b[i] * t);
            let into = |from: f32, share: f32| from + 0.005 + 0.49 * share;
            self.vertices.push([p[0], p[1], p[2], faces[0], faces[1], faces[2], into(u0, s), into(v0, 1.0 - t)]);
        }
        let cross = [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
        let along: f32 = (0..3).map(|i| cross[i] * faces[i]).sum();
        // The game's front goes round the other way (as the nozzle's and the chair's do).
        let round = if along > 0.0 { [0, 2, 1, 0, 3, 2] } else { [0, 1, 2, 0, 2, 3] };
        self.indices.extend(round.map(|i| first + i));
    }

    /// A box between two corners, seen from outside or from inside.
    fn block(&mut self, low: [f32; 3], high: [f32; 3], inside: bool, squares: [Square; 3]) {
        let size: [f32; 3] = std::array::from_fn(|i| high[i] - low[i]);
        let way = if inside { -1.0 } else { 1.0 };
        let [floor, ceiling, side] = squares;
        for up in [false, true] {
            let y = if up { high[1] } else { low[1] };
            let faces = [0.0, if up { way } else { -way }, 0.0];
            self.flat([low[0], y, low[2]], [size[0], 0.0, 0.0], [0.0, 0.0, size[2]], faces, if up { ceiling } else { floor });
        }
        for far in [false, true] {
            let sign = if far { way } else { -way };
            let x = if far { high[0] } else { low[0] };
            self.flat([x, low[1], low[2]], [0.0, 0.0, size[2]], [0.0, size[1], 0.0], [sign, 0.0, 0.0], side);
            let z = if far { high[2] } else { low[2] };
            self.flat([low[0], low[1], z], [size[0], 0.0, 0.0], [0.0, size[1], 0.0], [0.0, 0.0, sign], side);
        }
    }

    /// As `nozzle::shaped` reads one.
    fn kept(&self) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend((self.vertices.len() as u32).to_le_bytes());
        out.extend((self.indices.len() as u32).to_le_bytes());
        out.extend(self.vertices.iter().flatten().flat_map(|v| v.to_le_bytes()));
        out.extend(self.indices.iter().flat_map(|i| i.to_le_bytes()));
        out
    }
}

fn walls() -> Vec<u8> {
    let (x, z, y) = (HALF[0] as f32, HALF[1] as f32, HIGH as f32);
    let mut shape = Shape::default();
    shape.block([-x, 0.0, -z], [x, y, z], true, [Square::Floor, Square::Ceiling, Square::Wall]);
    shape.block([-x - THICK, -THICK, -z - THICK], [x + THICK, y + THICK, z + THICK], false, [Square::Wall; 3]);
    shape.kept()
}

fn things() -> Vec<u8> {
    let mut shape = Shape::default();
    for ([x0, z0, x1, z1], high) in THINGS {
        shape.block([x0 as f32, 0.0, z0 as f32], [x1 as f32, high as f32, z1 as f32], false, [Square::Wood; 3]);
    }
    // The door, on the wall one came in by.
    let (x, z) = (DOOR.0[0] as f32, HALF[1] as f32);
    shape.block([x - 0.5, 0.0, z - 0.06], [x + 0.5, 2.1, z - 0.01], false, [Square::Wood; 3]);
    shape.kept()
}

/// Blue, green, red, alpha of each pixel.
fn picture() -> Vec<u8> {
    let side = SQUARE * 2;
    let mut out = Vec::with_capacity(side * side * 4);
    for y in 0..side {
        for x in 0..side {
            let (u, v) = (x % SQUARE, y % SQUARE);
            let line = |every: usize| u.is_multiple_of(every) || v.is_multiple_of(every);
            let [r, g, b]: [u8; 3] = match (x < SQUARE, y < SQUARE) {
                // Tiles; the ceiling's panels, two of them lamps; the wall, darker at its foot; boards.
                (true, true) if line(16) => [120, 118, 112],
                (true, true) if (u / 16 + v / 16) % 2 == 0 => [196, 192, 182],
                (true, true) => [178, 174, 164],
                (false, true) if (48..80).contains(&v) && ((16..48).contains(&u) || (80..112).contains(&u)) => [255, 253, 244],
                (false, true) if line(32) => [140, 140, 138],
                (false, true) => [186, 186, 182],
                (true, false) if v > 108 => [120, 44, 38],
                (true, false) => [206, 200, 186],
                (false, false) if v.is_multiple_of(24) => [70, 46, 28],
                (false, false) => [138, 96, 60],
            };
            out.extend([b, g, r, 255]);
        }
    }
    out
}

pub(crate) fn material(glows: bool, texture: &str) -> String {
    let (effect, diffuse, specular, light) = if glows {
        // Baked interiors (hotel & convenience store): zero diffuse/specular response so overhead sun-shadow cascades
        // (trees, buildings, traffic) never project shadows inside the underground rooms.
        (
            "eut2.dif.lum.rfx",
            "0.000000 , 0.000000 , 0.000000",
            "0.000000 , 0.000000 , 0.000000",
            "\tluminance_night : 40.000000\n\tluminance_output : 2400.000000\n",
        )
    } else {
        ("eut2.dif.spec.rfx", "1.000000 , 1.000000 , 1.000000", "0.050000 , 0.050000 , 0.050000", "")
    };
    format!(
        "effect : \"{effect}\" {{\n\tadditional_ambient : 0.000000\n\tdiffuse : {{ {diffuse} }}\n{light}\treflection : 0.000000\n\tshininess : 40.000000\n\tspecular : {{ {specular} }}\n\ttexture : \"texture_base\" {{\n\t\tsource : \"/{DIR}/{texture}.tobj\"\n\t\tu_address : clamp\n\t\tv_address : clamp\n\t}}\n}}\n"
    )
}

pub(crate) fn unit(mover: &str, model: &str) -> (String, Vec<u8>) {
    let text = format!(
        "SiiNunit\n{{\nmover_model : {mover}\n{{\n\tmover_name: \"westplay room\"\n\tmodel_desc: \"/{DIR}/{model}.pmd\"\n}}\n}}\n"
    );
    (format!("def/world/mover.westplay_{model}.sii"), text.into_bytes())
}

/// What's in `sala.bin`: each part's picture's number, its vertices and its indices, as the game keeps them.
pub(crate) fn parts(kept: &[u8]) -> Option<Vec<Part<'_>>> {
    let word = |at: usize| Some(u32::from_le_bytes(kept.get(at..at + 4)?.try_into().ok()?));
    let count = word(4).filter(|&count| kept.starts_with(b"SAL1") && count > 0)?;
    let mut at = 8;
    let mut parts = Vec::new();
    for _ in 0..count {
        let (picture, vertices, indices) = (word(at)?, word(at + 4)? as usize, word(at + 8)? as usize);
        let from = at + 12;
        let middle = from + vertices.checked_mul(STRIDE)?;
        let to = middle + indices.checked_mul(2)?;
        parts.push((picture, kept.get(from..middle)?, kept.get(middle..to)?));
        at = to.next_multiple_of(4);
    }
    Some(parts)
}

/// The room as it was made, from `dir`; `None` with anything missing.
fn furnished(dir: &Path) -> Option<Vec<(String, Vec<u8>)>> {
    let kept = std::fs::read(dir.join("sala.bin")).ok()?;
    let parts = parts(&kept)?;
    let (outside, inside): (Vec<_>, Vec<_>) = parts.into_iter().partition(|part| part.0 >= OUTSIDE_FROM);
    if inside.len() > MOVERS.len() || outside.iter().any(|part| (part.0 - OUTSIDE_FROM) as usize >= STATIONS * 4) {
        return None;
    }
    let mut files = Vec::new();
    let used: std::collections::BTreeSet<u32> = inside.iter().chain(&outside).map(|part| part.0).collect();
    for picture in used {
        let name = format!("wp_sala_{picture}");
        files.extend([
            (format!("{DIR}/{name}.tobj"), crate::game_mod::tobj(&format!("/{DIR}/{name}.dds"))),
            (format!("{DIR}/{name}.dds"), std::fs::read(dir.join(format!("sala_{picture}.dds"))).ok()?),
            (format!("{DIR}/{name}.mat"), material(true, &name).into_bytes()),
        ]);
    }
    let inside = inside.into_iter().zip(MOVERS).enumerate().map(|(i, (part, mover))| (part, mover.to_owned(), format!("wp_salap{i}")));
    let yards = outside_parts(outside);
    for ((picture, vertices, indices), mover, name) in inside.chain(yards) {
        files.extend([
            (format!("{DIR}/{name}.pmd"), described(&format!("wp_sala_{picture}"))),
            (format!("{DIR}/{name}.pmg"), made(&name, vertices, indices)),
            unit(&mover, &name),
        ]);
    }
    Some(files)
}

pub(crate) type Part<'a> = (u32, &'a [u8], &'a [u8]);

/// What's outside goes by its picture: the station, by day or by night, the half.
fn outside_parts<'a>(parts: Vec<Part<'a>>) -> impl Iterator<Item = (Part<'a>, String, String)> {
    parts.into_iter().map(|part| {
        let which = (part.0 - OUTSIDE_FROM) as usize;
        (part, outside(which), format!("wp_fora{which}"))
    })
}

/// What stands on its shelves (`pilhas.bin`, kept as `sala.bin` is, and `pilhas.dds`): for each thing, one alone and
/// each number of them together (the number after its thing's times sixteen in the picture's place). `None` with any missing.
fn goods(dir: &Path) -> Option<Vec<(String, Vec<u8>)>> {
    const NAME: &str = "wp_pilhas";
    let kept = std::fs::read(dir.join("pilhas.bin")).ok()?;
    let parts = parts(&kept)?;
    let mut files = vec![
        (format!("{DIR}/{NAME}.tobj"), crate::game_mod::tobj(&format!("/{DIR}/{NAME}.dds"))),
        (format!("{DIR}/{NAME}.dds"), std::fs::read(dir.join("pilhas.dds")).ok()?),
        (format!("{DIR}/{NAME}.mat"), material(true, NAME).into_bytes()),
    ];
    for item in 0..HAD_ITEMS.len() {
        for count in 0..=FULL[item] {
            let (_, vertices, indices) = parts.iter().find(|part| part.0 == item as u32 * 16 + count)?;
            let name = format!("wp_it{item}_{count}");
            files.extend([
                (format!("{DIR}/{name}.pmd"), described(NAME)),
                (format!("{DIR}/{name}.pmg"), made(&name, vertices, indices)),
                unit(&run(item, count), &name),
            ]);
        }
    }
    Some(files)
}

/// The room's files (paths in the game's file system).
pub fn files() -> Vec<(String, Vec<u8>)> {
    let dir = crate::own_character::dir().map(|dir| dir.join("sala"));
    let mut files = dir.as_deref().and_then(furnished).unwrap_or_else(plain);
    files.extend(dir.as_deref().and_then(goods).unwrap_or_default());
    files.extend(basket());
    files
}

static BASKET_SHAPE: &[u8] = include_bytes!("../assets/basket.bin");

/// The basket (`cesta.js`): its picture is only its two colours, from in the dark to in the light.
fn basket() -> Vec<(String, Vec<u8>)> {
    const NAME: &str = "wp_basket";
    // Blue, green, red, alpha: red plastic above, the handle's dark grip below.
    let picture: Vec<u8> = (0..16 * 16)
        .flat_map(|i| {
            let light = 0.22 + 0.78 * (i % 16) as f32 / 15.0;
            let [b, g, r] = if i < 128 { [34.0, 26.0, 205.0] } else { [70.0, 66.0, 64.0f32] }.map(|c| (c * light) as u8);
            [b, g, r, 255]
        })
        .collect();
    vec![
        (format!("{DIR}/{NAME}.tobj"), crate::game_mod::tobj(&format!("/{DIR}/{NAME}.dds"))),
        (format!("{DIR}/{NAME}.dds"), crate::game_mod::screen_dds(16, 16, &picture)),
        (format!("{DIR}/{NAME}.pmd"), described(&format!("{NAME}_all"))),
        (format!("{DIR}/{NAME}.pmg"), shaped(NAME, BASKET_SHAPE)),
        (format!("{DIR}/{NAME}_all.mat"), material(true, NAME).into_bytes()),
        unit(BASKET, NAME),
    ]
}

fn plain() -> Vec<(String, Vec<u8>)> {
    let side = (SQUARE * 2) as u32;
    let mut files = vec![
        (format!("{DIR}/{TEXTURE}.tobj"), crate::game_mod::tobj(&format!("/{DIR}/{TEXTURE}.dds"))),
        (format!("{DIR}/{TEXTURE}.dds"), crate::game_mod::screen_dds(side, side, &picture())),
    ];
    for (i, (name, mover)) in NAMES.iter().zip(MOVERS).enumerate() {
        let shape = if i == 0 { walls() } else { things() };
        files.extend([
            (format!("{DIR}/{name}.pmd"), described(&format!("{name}_all"))),
            (format!("{DIR}/{name}.pmg"), shaped(name, &shape)),
            (format!("{DIR}/{name}_all.mat"), material(i == 0, TEXTURE).into_bytes()),
            unit(mover, name),
        ]);
    }
    files
}

#[cfg(test)]
mod tests {
    use super::*;
    use westplay_mapdata::buildings;

    #[test]
    fn the_room_is_as_big_as_one_walks_in_and_seen_from_inside() {
        let triangles = buildings::model_triangles(&shaped(NAMES[0], &walls())).unwrap();
        assert_eq!(triangles.len(), 24);
        // The first twelve are the inside's: their front (round the game's way) to the middle.
        for t in &triangles[..12] {
            let [a, b, c] = *t;
            let (p, q): ([f32; 3], [f32; 3]) = (std::array::from_fn(|i| b[i] - a[i]), std::array::from_fn(|i| c[i] - a[i]));
            let cross = [p[1] * q[2] - p[2] * q[1], p[2] * q[0] - p[0] * q[2], p[0] * q[1] - p[1] * q[0]];
            let middle = [0.0, HIGH as f32 / 2.0, 0.0];
            let to: f32 = (0..3).map(|i| cross[i] * (middle[i] - a[i])).sum();
            assert!(to < 0.0, "{t:?}");
            assert!(t.iter().all(|v| v[0].abs() <= HALF[0] as f32 && v[2].abs() <= HALF[1] as f32), "{t:?}");
        }
    }

    #[test]
    fn a_furnished_one_is_read_part_by_part() {
        let dir = std::env::temp_dir().join(format!("westplay_sala_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let corner = |x: f32, y: f32| {
            let mut v: Vec<u8> = [x, y, 0.0, 0.0, 0.0, 1.0].iter().flat_map(|f| f.to_le_bytes()).collect();
            v.extend([90, 90, 90, 255]);
            v.extend([x, y].iter().flat_map(|f| f.to_le_bytes()));
            v
        };
        let mut kept = b"SAL1".to_vec();
        kept.extend(2u32.to_le_bytes());
        for picture in [0u32, 1] {
            kept.extend([picture, 3, 3].iter().flat_map(|w| w.to_le_bytes()));
            kept.extend([corner(0.0, 0.0), corner(1.0, 0.0), corner(0.0, 1.0)].concat());
            // (Three indices: two bytes over, to be passed.)
            kept.extend([0u16, 1, 2, 0].iter().flat_map(|w| w.to_le_bytes()));
        }
        std::fs::write(dir.join("sala.bin"), &kept).unwrap();
        std::fs::write(dir.join("sala_0.dds"), b"DDS a").unwrap();
        assert!(furnished(&dir).is_none());
        std::fs::write(dir.join("sala_1.dds"), b"DDS b").unwrap();
        let files = furnished(&dir).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(files.len(), 2 * 3 + 2 * 3);
        let of = |path: &str| &files.iter().find(|(p, _)| p == path).unwrap().1;
        assert_eq!(buildings::model_triangles(of("model/westplay/wp_salap1.pmg")).unwrap().len(), 1);
        assert!(String::from_utf8_lossy(of("model/westplay/wp_salap1.pmd")).contains("/model/westplay/wp_sala_1.mat"));
        assert!(String::from_utf8_lossy(of("def/world/mover.westplay_wp_salap1.sii")).contains("mover_model : mover.wp_room1\n"));
        assert!(parts(&kept[..kept.len() - 20]).is_none());
    }

    #[test]
    fn the_basket_hangs_from_its_handle_beside_the_leg() {
        use westplay_shared::shop_room::BASKET_DEEP;
        let triangles = buildings::model_triangles(&shaped("wp_basket", BASKET_SHAPE)).unwrap();
        let size = [0, 1, 2].map(|i| {
            let all = triangles.iter().flatten().map(|c| c[i]);
            (all.clone().fold(f32::MAX, f32::min), all.fold(f32::MIN, f32::max))
        });
        assert!(size[1].1 < 0.03 && (size[1].0 + BASKET_DEEP).abs() < 0.02, "{size:?}");
        assert!(size[0].1 - size[0].0 < 0.32 && (0.36..0.48).contains(&(size[2].1 - size[2].0)), "{size:?}");
        let files = basket();
        assert!(files.iter().any(|(path, _)| path == "def/world/mover.westplay_wp_basket.sii"));
    }

    /// What's outside goes by its picture, not by its place among the parts.
    #[test]
    fn the_yard_outside_has_movers_of_its_own() {
        let dir = std::env::temp_dir().join(format!("westplay_fora_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut kept = b"SAL1".to_vec();
        kept.extend(3u32.to_le_bytes());
        for picture in [0u32, 20, 35] {
            kept.extend([picture, 3, 3].iter().flat_map(|w| w.to_le_bytes()));
            kept.extend([0u8; 3 * STRIDE]);
            kept.extend([0u16, 1, 2, 0].iter().flat_map(|w| w.to_le_bytes()));
        }
        std::fs::write(dir.join("sala.bin"), &kept).unwrap();
        for picture in [0, 20, 35] {
            std::fs::write(dir.join(format!("sala_{picture}.dds")), b"DDS a").unwrap();
        }
        let files = furnished(&dir).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        for (name, mover) in [("wp_salap0", MOVERS[0]), ("wp_fora0", "mover.wp_out0"), ("wp_fora15", "mover.wp_out15")] {
            let unit = &files.iter().find(|(path, _)| *path == format!("def/world/mover.westplay_{name}.sii")).expect(name).1;
            assert!(String::from_utf8_lossy(unit).contains(&format!("mover_model : {mover}\n")));
            assert!(mover.split('.').all(|part| part.len() <= 12), "{mover}");
        }
    }

    #[test]
    fn its_files_name_one_another() {
        let files = plain();
        assert_eq!(files.len(), 10);
        for (name, mover) in NAMES.iter().zip(MOVERS) {
            let text = |path: String| String::from_utf8_lossy(&files.iter().find(|(p, _)| *p == path).unwrap().1).into_owned();
            assert!(mover.split('.').all(|part| part.len() <= 12), "{mover}");
            let unit = text(format!("def/world/mover.westplay_{name}.sii"));
            assert!(unit.contains(&format!("mover_model : {mover}\n")) && unit.contains(&format!("/{DIR}/{name}.pmd")));
            assert!(text(format!("{DIR}/{name}.pmd")).contains(&format!("/{DIR}/{name}_all.mat")));
            assert!(text(format!("{DIR}/{name}_all.mat")).contains(&format!("/{DIR}/{TEXTURE}.tobj")));
        }
    }
}
