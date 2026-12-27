//! The radio's model (`assets/radio_px.bin`, made by `docs/multiplayer/radio/radio_jogo.py`): the parts that move on
//! their own, each with its middle, and the microphone's rest on top.

use std::sync::LazyLock;

use super::math::*;

/// The materials the shader knows (`radio_jogo.py` has the same numbers).
pub const RUBBER: u8 = 2;

/// As in the file and in the vertex buffer: 20 bytes.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Vertex {
    pub at: V3,
    normal: [i8; 3],
    material: u8,
    colour: [u8; 4],
}

impl Vertex {
    pub fn new(at: V3, normal: V3, material: u8, colour: [u8; 3]) -> Self {
        Self {
            at,
            normal: normal.map(|v| (v * 127.0).round().clamp(-127.0, 127.0) as i8),
            material,
            colour: [colour[0], colour[1], colour[2], 0],
        }
    }
}

pub struct Part {
    pub name: String,
    pub first: u32,
    pub count: u32,
    pub middle: V3,
}

pub struct Model {
    pub parts: Vec<Part>,
    /// The microphone lying on the radio (its space to the radio's).
    pub on_top: M4,
    pub vertices: Vec<Vertex>,
}

pub static MODEL: LazyLock<Model> =
    LazyLock::new(|| read(include_bytes!("../../assets/radio_px.bin")).unwrap_or(Model {
        parts: Vec::new(),
        on_top: moved([0.0; 3]),
        vertices: Vec::new(),
    }));

fn read(bytes: &[u8]) -> Option<Model> {
    let mut left = bytes.strip_prefix(b"RPX1")?;
    let mut take = |n: usize| {
        let (now, rest) = left.split_at_checked(n)?;
        left = rest;
        Some(now)
    };
    let word = |b: &[u8]| u32::from_le_bytes([b[0], b[1], b[2], b[3]]);
    let real = |b: &[u8]| f32::from_le_bytes([b[0], b[1], b[2], b[3]]);
    let count = word(take(4)?);
    let mut parts = Vec::new();
    for _ in 0..count {
        let b = take(32)?;
        parts.push(Part {
            name: String::from_utf8_lossy(&b[..12]).trim_end_matches('\0').to_string(),
            first: word(&b[12..]),
            count: word(&b[16..]),
            middle: [real(&b[20..]), real(&b[24..]), real(&b[28..])],
        });
    }
    let b = take(64)?;
    let on_top = std::array::from_fn(|r| std::array::from_fn(|c| real(&b[(r * 4 + c) * 4..])));
    let many = word(take(4)?) as usize;
    let b = take(many * 20)?;
    let vertices = b
        .chunks_exact(20)
        .map(|b| Vertex {
            at: [real(b), real(&b[4..]), real(&b[8..])],
            normal: [b[12] as i8, b[13] as i8, b[14] as i8],
            material: b[15],
            colour: [b[16], b[17], b[18], 0],
        })
        .collect();
    Some(Model { parts, on_top, vertices })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_model_has_every_control_where_it_is_pressed() {
        assert_eq!(size_of::<Vertex>(), 20);
        let model = &*MODEL;
        assert_eq!(model.parts.iter().map(|p| p.count).sum::<u32>() as usize, model.vertices.len());
        for (_, name, middle, _) in super::super::state::CONTROLS {
            let part = model.parts.iter().find(|p| p.name == name).unwrap_or_else(|| panic!("{name}"));
            assert!((part.middle[0] * 100.0 - middle[0]).abs() < 0.01 && (part.middle[1] * 100.0 - middle[1]).abs() < 0.01);
        }
        for name in ["corpo", "lcd", "led", "mic", "ptt"] {
            assert!(model.parts.iter().any(|p| p.name == name && p.count > 0), "{name}");
        }
    }
}
