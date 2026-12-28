//! The beach chair the player sits on (owner 2026-12-27, after their photos: "truckers use these chairs a lot"), the wheel's
//! ninth gesture. Its shape and stripes are WestPlay's own, made in Blender (`tools/personagem/base/cadeira/modelo.py`) and
//! kept here ready (`assets/chair.bin`, `assets/chair.dds`); its files are written as the pump's nozzle's are (`nozzle`).
//!
//! Its space: metres, `+x` the right of who sits, `+y` up, `-z` ahead; the origin on the ground under the seat's front edge.

use crate::nozzle::{described, shaped};

const DIR: &str = "model/westplay";
const NAME: &str = "chair";
/// Its mover (each part of the name 12 characters at most: the game drops the file otherwise).
pub const MOVER: &str = "mover.wp_chair";
const MATERIAL: &str = "chair_all";

static SHAPE: &[u8] = include_bytes!("../assets/chair.bin");
static TEXTURE: &[u8] = include_bytes!("../assets/chair.dds");

/// The chair's files: model, material, texture and mover (paths in the game's file system).
pub fn files() -> Vec<(String, Vec<u8>)> {
    let mover = format!(
        "SiiNunit\n{{\nmover_model : {MOVER}\n{{\n\tmover_name: \"westplay chair\"\n\tmodel_desc: \"/{DIR}/{NAME}.pmd\"\n}}\n}}\n"
    );
    let material = format!(
        "effect : \"eut2.dif.spec.rfx\" {{\n\tadditional_ambient : 0.000000\n\tdiffuse : {{ 1.000000 , 1.000000 , 1.000000 }}\n\treflection : 0.000000\n\tshininess : 40.000000\n\tspecular : {{ 0.120000 , 0.120000 , 0.120000 }}\n\ttexture : \"texture_base\" {{\n\t\tsource : \"/{DIR}/{NAME}.tobj\"\n\t\tu_address : clamp\n\t\tv_address : clamp\n\t}}\n}}\n"
    );
    vec![
        (format!("{DIR}/{NAME}.pmd"), described(MATERIAL)),
        (format!("{DIR}/{NAME}.pmg"), shaped(NAME, SHAPE)),
        (format!("{DIR}/{NAME}.tobj"), crate::game_mod::tobj(&format!("/{DIR}/{NAME}.dds"))),
        (format!("{DIR}/{NAME}.dds"), TEXTURE.to_vec()),
        ("def/world/mover.westplay_chair.sii".into(), mover.into_bytes()),
        (format!("{DIR}/{MATERIAL}.mat"), material.into_bytes()),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use westplay_mapdata::buildings;

    #[test]
    fn the_chair_stands_on_the_ground_as_big_as_the_real_one() {
        let (vertices, indices) = crate::nozzle::counts(SHAPE);
        assert_eq!(SHAPE.len(), 8 + vertices * 32 + indices * 2);
        let triangles = buildings::model_triangles(&shaped(NAME, SHAPE)).unwrap();
        assert_eq!(triangles.len(), indices / 3);
        let size = [0, 1, 2].map(|i| {
            let all = triangles.iter().flatten().map(|c| c[i]);
            (all.clone().fold(f32::MAX, f32::min), all.fold(f32::MIN, f32::max))
        });
        // 54.5 cm across (the armrests' pins a little more), 72.5 high, 53 deep, the front edge at the origin.
        assert!(size[0].0 < -0.26 && size[0].1 > 0.26 && size[0].1 < 0.3, "{size:?}");
        assert!((0.0..0.012).contains(&size[1].0) && (0.70..0.74).contains(&size[1].1), "{size:?}");
        assert!((0.0..0.03).contains(&size[2].0) && (0.49..0.54).contains(&size[2].1), "{size:?}");
    }

    #[test]
    fn its_files_name_one_another() {
        let files = files();
        let text = |end: &str| {
            let bytes = &files.iter().find(|(path, _)| path.ends_with(end)).unwrap().1;
            String::from_utf8_lossy(bytes).into_owned()
        };
        assert!(text(".sii").contains("mover_model : mover.wp_chair") && text(".sii").contains("/model/westplay/chair.pmd"));
        assert!(text(".pmd").contains("/model/westplay/chair_all.mat") && text(".mat").contains("/model/westplay/chair.tobj"));
        // The texture: the size its header says, with all its smaller ones (DXT1).
        let word = |at: usize| u32::from_le_bytes(TEXTURE[at..at + 4].try_into().unwrap());
        assert_eq!((word(12), word(16), word(28)), (64, 256, 9));
        let blocks: u32 = (0..9).map(|n| (64u32 >> n).max(1).div_ceil(4) * (256u32 >> n).max(1).div_ceil(4)).sum();
        let header = if TEXTURE[84..88] == *b"DX10" { 148 } else { 128 };
        assert_eq!(TEXTURE.len() as u32, header + blocks * 8);
    }
}
