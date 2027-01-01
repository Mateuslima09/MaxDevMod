//! The hotel walked into (`westplay_shared::hotel_room`): the one `tools/hotel/hotel.py` made, its light baked into its
//! pictures, kept with the people (`own_character::dir`, `hotel/`: `hotel.bin`, as the store's `sala.bin` is, and
//! `hotel_<n>.dds`). Without those files there's none: the plugin says it isn't available.

use std::path::Path;

use westplay_shared::hotel_room::MOVERS;

use crate::nozzle::{described, made};
use crate::room::{DIR, material, parts, unit};

fn furnished(dir: &Path) -> Option<Vec<(String, Vec<u8>)>> {
    let kept = std::fs::read(dir.join("hotel.bin")).ok()?;
    let parts = parts(&kept)?;
    if parts.len() != MOVERS.len() {
        return None;
    }
    let mut files = Vec::new();
    for (i, mover) in MOVERS.iter().enumerate() {
        // Each part goes by its picture: the last is the door's leaf.
        let (_, vertices, indices) = parts.iter().find(|part| part.0 as usize == i)?;
        let name = format!("wp_hotel{i}");
        files.extend([
            (format!("{DIR}/{name}.tobj"), crate::game_mod::tobj(&format!("/{DIR}/{name}.dds"))),
            (format!("{DIR}/{name}.dds"), std::fs::read(dir.join(format!("hotel_{i}.dds"))).ok()?),
            (format!("{DIR}/{name}.mat"), material(true, &name).into_bytes()),
            (format!("{DIR}/{name}.pmd"), described(&name)),
            (format!("{DIR}/{name}.pmg"), made(&name, vertices, indices)),
            unit(mover, &name),
        ]);
    }
    Some(files)
}

/// The hotel's files (paths in the game's file system).
pub fn files() -> Vec<(String, Vec<u8>)> {
    crate::own_character::dir().and_then(|dir| furnished(&dir.join("hotel"))).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_takes_all_its_parts_by_their_pictures_or_none() {
        let dir = std::env::temp_dir().join(format!("westplay_hotel_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut kept = b"SAL1".to_vec();
        kept.extend((MOVERS.len() as u32).to_le_bytes());
        // (The other way round in the file.)
        for picture in (0..MOVERS.len() as u32).rev() {
            kept.extend([picture, 3, 3].iter().flat_map(|w| w.to_le_bytes()));
            for (x, y) in [(0.0f32, 0.0f32), (1.0 + picture as f32, 0.0), (0.0, 1.0)] {
                kept.extend([x, y, 0.0, 0.0, 0.0, 1.0].iter().flat_map(|f: &f32| f.to_le_bytes()));
                kept.extend([128, 128, 128, 255]);
                kept.extend([x, y].iter().flat_map(|f| f.to_le_bytes()));
            }
            kept.extend([0u16, 1, 2, 0].iter().flat_map(|w| w.to_le_bytes()));
        }
        std::fs::write(dir.join("hotel.bin"), &kept).unwrap();
        for i in 0..MOVERS.len() - 1 {
            std::fs::write(dir.join(format!("hotel_{i}.dds")), b"DDS").unwrap();
        }
        assert!(furnished(&dir).is_none());
        std::fs::write(dir.join(format!("hotel_{}.dds", MOVERS.len() - 1)), b"DDS").unwrap();
        let files = furnished(&dir).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(files.len(), MOVERS.len() * 6);
        let model = |i: usize| {
            let path = format!("{DIR}/wp_hotel{i}.pmg");
            westplay_mapdata::buildings::model_triangles(&files.iter().find(|(p, _)| *p == path).unwrap().1).unwrap()
        };
        for i in 0..MOVERS.len() {
            assert!(model(i)[0].iter().any(|v| (v[0] - 1.0 - i as f32).abs() < 0.01), "{i}");
        }
    }
}
