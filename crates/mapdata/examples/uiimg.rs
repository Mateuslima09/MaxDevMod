//! Dev tool: saves game textures (`.tobj`) as one PNG, stacked top to bottom on a grey background, at `scale`.
//! `cargo run -p westplay-mapdata --example uiimg -- <game folder> <out.png> <scale> <tobj>...`

use std::path::Path;

use westplay_mapdata::files::GameFiles;
use westplay_mapdata::texture::Texture;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let files = GameFiles::install(Path::new(&args[1])).expect("the game");
    let scale: u32 = args[3].parse().unwrap_or(1);
    let texs: Vec<Texture> = args[4..]
        .iter()
        .map(|p| files.read_texture(p).expect("readable").unwrap_or_else(|| panic!("{p} not in the game")))
        .collect();
    let w = texs.iter().map(|t| t.width).max().unwrap_or(1);
    let h: u32 = texs.iter().map(|t| t.height).sum();
    let (ow, oh) = (w * scale, h * scale);
    let mut rgba = vec![0u8; (ow * oh * 4) as usize];
    for px in rgba.chunks_exact_mut(4) {
        px.copy_from_slice(&[60, 60, 64, 255]);
    }
    let mut y0 = 0;
    for t in &texs {
        for y in 0..t.height * scale {
            for x in 0..t.width * scale {
                let s = (((y / scale) * t.width + x / scale) * 4) as usize;
                let d = (((y0 + y) * ow + x) * 4) as usize;
                let a = u32::from(t.rgba[s + 3]);
                for c in 0..3 {
                    rgba[d + c] = ((u32::from(t.rgba[s + c]) * a + u32::from(rgba[d + c]) * (255 - a)) / 255) as u8;
                }
            }
        }
        y0 += t.height * scale;
    }
    let out = Texture { width: ow, height: oh, rgba };
    std::fs::write(&args[2], out.png()).expect("written");
    println!("{} {}x{}", args[2], ow, oh);
}
