//! The pump's nozzle on its own (owner 2026-12-26, after their photos: a real one, red and metal): in the truck's tank
//! while it fills, or beside a person who has no model holding it. Until then it was a plain one of boxes, with an arm.
//!
//! Its shape and its colours are WestPlay's own, made in Blender (`tools/personagem/base/bico`) and kept here ready
//! (`assets/nozzle.bin`: places, normals, texture places and triangles; `assets/nozzle.dds`); the descriptor `.pmd`
//! version 4 and the geometry `.pmg` 0x15 are written here, as the flashlight's are (`flashlight`).
//!
//! Its space: metres, `+x` the right, `+y` up, `-z` ahead (the game's); the origin 5 cm before the spout's end, the
//! spout ahead and 35 degrees down, as it goes in a tank.

use westplay_mapdata::token::string_to_token;

const DIR: &str = "model/westplay";
const NAME: &str = "nozzle";
/// Its mover (each part of the name 12 characters at most: the game drops the file otherwise).
pub const MOVER: &str = "mover.wp_nozzle";
const MATERIAL: &str = "nozzle_all";

/// How many vertices and indices (two `u32`), then each vertex (8 `f32`: place, normal, texture place), then the
/// indices (`u16`), each triangle's front the game's way.
static SHAPE: &[u8] = include_bytes!("../assets/nozzle.bin");
static TEXTURE: &[u8] = include_bytes!("../assets/nozzle.dds");
const KEPT: usize = 32;

/// Its mover: the model, no animation.
fn mover() -> String {
    format!(
        "SiiNunit\n{{\nmover_model : {MOVER}\n{{\n\tmover_name: \"westplay nozzle\"\n\tmodel_desc: \"/{DIR}/{NAME}.pmd\"\n}}\n}}\n"
    )
}

/// Its material: its texture, a little shine (as the converter writes the person's own nozzle).
fn material() -> String {
    format!(
        "effect : \"eut2.dif.spec.rfx\" {{\n\tadditional_ambient : 0.000000\n\tdiffuse : {{ 1.000000 , 1.000000 , 1.000000 }}\n\treflection : 0.000000\n\tshininess : 60.000000\n\tspecular : {{ 0.318547 , 0.318547 , 0.318547 }}\n\ttexture : \"texture_base\" {{\n\t\tsource : \"/{DIR}/{NAME}.tobj\"\n\t\tu_address : clamp\n\t\tv_address : clamp\n\t}}\n}}\n"
    )
}

/// The nozzle's files: model, material, texture and mover (paths in the game's file system).
pub fn files() -> Vec<(String, Vec<u8>)> {
    vec![
        (format!("{DIR}/{NAME}.pmd"), descriptor()),
        (format!("{DIR}/{NAME}.pmg"), geometry()),
        (format!("{DIR}/{NAME}.tobj"), crate::game_mod::tobj(&format!("/{DIR}/{NAME}.dds"))),
        (format!("{DIR}/{NAME}.dds"), TEXTURE.to_vec()),
        ("def/world/mover.westplay_nozzle.sii".into(), mover().into_bytes()),
        (format!("{DIR}/{MATERIAL}.mat"), material().into_bytes()),
    ]
}

fn token(name: &str) -> u64 {
    string_to_token(name).expect("a token")
}

fn words(out: &mut Vec<u8>, words: &[u32]) {
    for word in words {
        out.extend(word.to_le_bytes());
    }
}

fn floats(out: &mut Vec<u8>, values: &[f32]) {
    for value in values {
        out.extend(value.to_le_bytes());
    }
}

fn align(out: &mut Vec<u8>, to: usize) {
    while !out.len().is_multiple_of(to) {
        out.push(0);
    }
}

/// The descriptor: its material, look `default`, variant `default`, one part, visible (as the flashlight's).
fn descriptor() -> Vec<u8> {
    described(MATERIAL)
}

/// The descriptor of a thing of one material.
pub(crate) fn described(material: &str) -> Vec<u8> {
    let count = 1u32;
    let names = [format!("/{DIR}/{material}.mat\0")];
    let strings_size: usize = names.iter().map(String::len).sum();
    let (looks, variants, ranges, attributes, values, materials) = (0x40u32, 0x48, 0x50, 0x58, 0x68, 0x6c);
    let strings = materials + 4 * count;
    let mut out = Vec::new();
    words(&mut out, &[4, count, 1, 0, 1, 1, 1, 4, strings_size as u32, looks, variants, ranges, values, attributes]);
    words(&mut out, &[materials, strings]);
    out.extend(token("default").to_le_bytes());
    out.extend(token("default").to_le_bytes());
    words(&mut out, &[0, 1]);
    out.extend(token("visible").to_le_bytes());
    words(&mut out, &[0, 0]);
    words(&mut out, &[1]);
    let mut at = strings;
    for name in &names {
        words(&mut out, &[at]);
        at += name.len() as u32;
    }
    for name in &names {
        out.extend(name.as_bytes());
    }
    out
}

/// How many vertices and indices `shape` has.
pub(crate) fn counts(shape: &[u8]) -> (usize, usize) {
    let word = |at: usize| u32::from_le_bytes(shape[at..at + 4].try_into().expect("four bytes")) as usize;
    (word(0), word(4))
}

const PMG_MAGIC: u32 = 0x506d_6715;
/// A vertex: place, normal, colour (its middle: as it is), a texture coordinate.
pub(crate) const STRIDE: usize = 36;
const PIECE: usize = 100;

/// The geometry: one part, one piece, no bones, no locators.
fn geometry() -> Vec<u8> {
    shaped(NAME, SHAPE)
}

/// The geometry of a thing named `name`, of a shape kept as `SHAPE` is.
pub(crate) fn shaped(name: &str, shape: &[u8]) -> Vec<u8> {
    let (vertex_count, _) = counts(shape);
    let (vertices, indices) = shape[8..].split_at(vertex_count * KEPT);
    let mut coloured = Vec::with_capacity(vertex_count * STRIDE);
    for vertex in vertices.chunks_exact(KEPT) {
        coloured.extend(&vertex[..24]);
        coloured.extend([0x80, 0x80, 0x80, 0xff]);
        coloured.extend(&vertex[24..]);
    }
    made(name, &coloured, indices)
}

/// The geometry of a thing named `name`: its vertices as the game keeps them ([`STRIDE`]), its indices (`u16`).
pub(crate) fn made(name: &str, vertices: &[u8], indices: &[u8]) -> Vec<u8> {
    let (vertex_count, index_count) = (vertices.len() / STRIDE, indices.len() / 2);
    let (mut low, mut high) = ([f32::MAX; 3], [f32::MIN; 3]);
    for vertex in vertices.chunks_exact(STRIDE) {
        for i in 0..3 {
            let v = f32::from_le_bytes(vertex[i * 4..i * 4 + 4].try_into().expect("four bytes"));
            low[i] = low[i].min(v);
            high[i] = high[i].max(v);
        }
    }
    let centre: [f32; 3] = std::array::from_fn(|i| (low[i] + high[i]) / 2.0);
    let radius = (0..3).map(|i| ((high[i] - low[i]) / 2.0).powi(2)).sum::<f32>().sqrt();
    let bounds = [centre[0], centre[1], centre[2], radius, low[0], low[1], low[2], high[0], high[1], high[2]];

    const HEADER: usize = 0x70;
    const PARTS: usize = HEADER;
    let locators = PARTS + 24;
    let pieces_at = locators;
    let strings = (pieces_at + PIECE).next_multiple_of(16);
    let vertices_at = strings;
    let vertices_size = vertex_count * STRIDE;
    let indices_at = (vertices_at + vertices_size).next_multiple_of(16);
    let indices_size = (index_count * 2).next_multiple_of(4);

    let at = |at: usize| at as u32;
    let mut out = Vec::new();
    words(&mut out, &[PMG_MAGIC, 1, 1, 0, 0, 0, 0, 0]);
    floats(&mut out, &bounds);
    words(&mut out, &[at(PARTS), at(PARTS), at(locators), at(pieces_at), at(strings), 0]);
    words(&mut out, &[at(vertices_at), at(vertices_size), at(indices_at), at(indices_size)]);
    debug_assert_eq!(out.len(), HEADER);
    // The part: its name, its piece, no locators.
    out.extend(token(name).to_le_bytes());
    words(&mut out, &[1, 0, 0, 0]);
    // The piece: indices, vertices, texture coordinate 0 for the texture, one set, the material; bounds; stride and
    // where position, normal, texture coordinate and colour are (no second colour, tangent, bones); indices.
    let none = u32::MAX;
    words(&mut out, &[index_count as u32, vertex_count as u32, 0xffff_fff0, 1, 0]);
    floats(&mut out, &bounds);
    words(&mut out, &[at(STRIDE), at(vertices_at), at(vertices_at + 12), at(vertices_at + 28), at(vertices_at + 24)]);
    words(&mut out, &[none, none, none, none, at(indices_at)]);
    align(&mut out, 16);
    debug_assert_eq!(out.len(), vertices_at);
    out.extend(vertices);
    out.resize(indices_at, 0);
    out.extend(indices);
    out.resize(indices_at + indices_size, 0);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use westplay_mapdata::buildings;

    #[test]
    fn the_nozzle_is_read_as_its_shape() {
        let (vertices, indices) = counts(SHAPE);
        assert_eq!(SHAPE.len(), 8 + vertices * KEPT + indices * 2);
        assert!(vertices < usize::from(u16::MAX));
        let triangles = buildings::model_triangles(&geometry()).unwrap();
        assert_eq!(triangles.len(), indices / 3);
        // The spout's end a little ahead of the origin and under it, the hose's end behind.
        let foremost = triangles.iter().flatten().map(|c| c[2]).fold(f32::MAX, f32::min);
        let hindmost = triangles.iter().flatten().map(|c| c[2]).fold(f32::MIN, f32::max);
        assert!((-0.07..-0.03).contains(&foremost) && (0.35..0.5).contains(&hindmost), "{foremost} {hindmost}");
    }

    #[test]
    fn the_descriptor_names_its_material() {
        let pmd = descriptor();
        let word = |i: usize| u32::from_le_bytes(pmd[i * 4..i * 4 + 4].try_into().unwrap());
        assert_eq!([word(0), word(1), word(2), word(4), word(5), word(6)], [4, 1, 1, 1, 1, 1]);
        let (table, strings) = (word(14) as usize, word(15) as usize);
        assert_eq!(word(8) as usize, pmd.len() - strings);
        let at = word(table / 4) as usize;
        assert!(pmd[at..].starts_with(b"/model/westplay/nozzle_all.mat\0"));
    }

    /// Its files written out to look at (`WESTPLAY_NOZZLE_OUT`): `cargo test -p westplay-setup nozzle -- --ignored`.
    #[test]
    #[ignore]
    fn writes_its_files_out() {
        let Some(dir) = std::env::var_os("WESTPLAY_NOZZLE_OUT") else { return };
        for (path, bytes) in files() {
            let path = std::path::Path::new(&dir).join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, bytes).unwrap();
        }
    }

    #[test]
    fn its_mover_names_its_model() {
        let files = files();
        let mover = &files.iter().find(|(path, _)| path.starts_with("def/world/mover.")).unwrap().1;
        assert!(String::from_utf8_lossy(mover).contains("mover_model : mover.wp_nozzle"));
        assert!(String::from_utf8_lossy(mover).contains("model_desc: \"/model/westplay/nozzle.pmd\""));
        assert!(files.iter().any(|(path, _)| path == "model/westplay/nozzle_all.mat"));
        assert!(TEXTURE.starts_with(b"DDS "));
    }
}
