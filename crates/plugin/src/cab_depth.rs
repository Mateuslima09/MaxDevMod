//! What the game drew inside the cab this frame (the steering wheel, the driver's hands, the stalks), as depth, so
//! what MaxDevMod draws in the cab goes behind it (owner 2026-12-22: "the screen doesn't go behind the steering
//! wheel"): the floating screen (`float_screen`) and the PX radio (`radio_px`).
//!
//! The copy is the brake smoke's (`brake_smoke::cab_depth_view`), the one the ceiling light reads. The game draws the
//! interior in its own depth range, past the world's (measured 2026-12-06: the world 0.01..0.90, the interior
//! 0.90..1), so only the interior hides anything: never the road through the glass.

use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::core::Interface;

use crate::dirt_render::M4;

/// For the shaders: `cab_size` (depth texels per pixel, x and y; the texture's last texel) and `cab_lens` (where the
/// interior's range starts, one over its length, the projection's two depth numbers). All zero: nothing hides.
#[repr(C)]
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct CabDepth {
    pub size: [f32; 4],
    pub lens: [f32; 4],
}

/// `cab_open(pixel, distance, slack)`: 1 where the point is seen, 0 where the interior has something nearer by more
/// than `slack` metres (the slack keeps what's let into the dashboard from being cut by it).
pub const HLSL: &str = r"
float cab_open(Texture2D<float> cab_depth, float4 cab_size, float4 cab_lens, float2 pixel, float away, float slack) {
    if (cab_lens.y <= 0) return 1;
    float raw = cab_depth.Load(int3(clamp(int2(pixel * cab_size.xy), int2(0, 0), int2(cab_size.zw)), 0));
    if (raw <= cab_lens.x + 1e-5) return 1;
    float there = cab_lens.w / max((raw - cab_lens.x) * cab_lens.y + cab_lens.z, 1e-5);
    return smoothstep(slack, slack * 0.6, away - there);
}
";

/// Whether the depth is to be kept this frame: something of ours is in the cab, and the cab can be on screen.
pub fn wanted() -> bool {
    (crate::float_screen::is_on() || crate::radio_px::is_on() || crate::air_hose::needs_depth()) && crate::float_screen::cab_possible()
}

/// The numbers for a picture `width` x `height`, a depth copy of `size`, and the world's range ending at `world_end`.
pub fn numbers(width: f32, height: f32, size: (u32, u32), world_end: f32, projection: &M4) -> CabDepth {
    let span = 1.0 - world_end;
    if span < 0.01 || width < 1.0 || height < 1.0 || size.0 == 0 || size.1 == 0 {
        return CabDepth::default();
    }
    CabDepth {
        size: [size.0 as f32 / width, size.1 as f32 / height, size.0 as f32 - 1.0, size.1 as f32 - 1.0],
        lens: [world_end, 1.0 / span, projection[2][2], projection[2][3]],
    }
}

/// The interior's depth at one pixel, read back without waiting for the graphics card (a frame or two later): what the
/// mouse points at in the cab, for putting the PX radio on it.
pub struct Reader<T> {
    /// The one-texel copy (its device, its format).
    pub(crate) texel: Option<(ID3D11Device, DXGI_FORMAT, ID3D11Texture2D)>,
    /// What was asked: the numbers then, what goes with the answer, how many times it wasn't ready.
    pub(crate) asked: Option<(CabDepth, T, u32)>,
}

/// A depth texel's number, by its texture's format.
fn number_of(format: DXGI_FORMAT, b: [u8; 4]) -> Option<f32> {
    match format {
        DXGI_FORMAT_R32G8X24_TYPELESS | DXGI_FORMAT_R32_TYPELESS | DXGI_FORMAT_R32_FLOAT => Some(f32::from_le_bytes(b)),
        DXGI_FORMAT_R24G8_TYPELESS => Some((u32::from_le_bytes(b) & 0xFF_FFFF) as f32 / 16_777_215.0),
        DXGI_FORMAT_R16_TYPELESS => Some(f32::from(u16::from_le_bytes([b[0], b[1]])) / 65_535.0),
        _ => None,
    }
}

/// How far ahead (metres along the look) the interior is there; `None`: no interior (the road through the glass).
fn away_of(numbers: &CabDepth, raw: f32) -> Option<f32> {
    let [start, over_span, a, b] = numbers.lens;
    let away = b / ((raw - start) * over_span + a).max(1e-5);
    (raw > start + 1e-5 && (0.05..5.0).contains(&away)).then_some(away)
}

impl<T> Reader<T> {
    pub fn forget(&mut self) {
        self.asked = None;
    }

    /// The answer to an earlier ask, if it's there: how far the interior was (`None` inside: none), what went with it.
    /// Then asks for `pixel` of this frame's picture, if nothing is waited for.
    ///
    /// # Safety
    /// On the game's render thread.
    pub unsafe fn step(&mut self, pixel: [f32; 2], picture: [f32; 2], projection: &M4, with: T) -> Option<(Option<f32>, T)> {
        let mut answer = None;
        // SAFETY: live objects of the game's device on its own thread; one texel read from a one-texel copy.
        unsafe {
            if let (Some((device, format, texel)), Some((numbers, with, tries))) = (&self.texel, self.asked.take()) {
                let context = device.GetImmediateContext().ok()?;
                let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
                if context.Map(texel, 0, D3D11_MAP_READ, D3D11_MAP_FLAG_DO_NOT_WAIT.0 as u32, Some(&mut mapped)).is_ok() {
                    let bytes = if *format == DXGI_FORMAT_R16_TYPELESS {
                        let two = mapped.pData.cast::<[u8; 2]>().read_unaligned();
                        [two[0], two[1], 0, 0]
                    } else {
                        mapped.pData.cast::<[u8; 4]>().read_unaligned()
                    };
                    context.Unmap(texel, 0);
                    answer = Some((number_of(*format, bytes).and_then(|raw| away_of(&numbers, raw)), with));
                } else {
                    if tries < 30 {
                        self.asked = Some((numbers, with, tries + 1));
                    }
                    return None;
                }
            }
            let Some((numbers, view)) = this_frame(picture[0], picture[1], projection) else { return answer };
            let Ok(source) = view.GetResource().and_then(|r| r.cast::<ID3D11Texture2D>()) else { return answer };
            let Ok(device) = source.GetDevice() else { return answer };
            let mut desc = D3D11_TEXTURE2D_DESC::default();
            source.GetDesc(&mut desc);
            if !self.texel.as_ref().is_some_and(|t| t.0 == device && t.1 == desc.Format) {
                let mut made = None;
                let one = D3D11_TEXTURE2D_DESC {
                    Width: 1,
                    Height: 1,
                    MipLevels: 1,
                    ArraySize: 1,
                    Format: desc.Format,
                    SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                    Usage: D3D11_USAGE_STAGING,
                    CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
                    ..Default::default()
                };
                self.texel = device
                    .CreateTexture2D(&one, None, Some(&mut made))
                    .ok()
                    .and(made)
                    .map(|made| (device.clone(), desc.Format, made));
            }
            let (Some((_, _, texel)), Ok(context)) = (&self.texel, device.GetImmediateContext()) else { return answer };
            let at = [0, 1].map(|i| (pixel[i] * numbers.size[i]).clamp(0.0, numbers.size[i + 2]) as u32);
            let from = D3D11_BOX { left: at[0], top: at[1], front: 0, right: at[0] + 1, bottom: at[1] + 1, back: 1 };
            context.CopySubresourceRegion(texel, 0, 0, 0, 0, &source, 0, Some(&from));
            self.asked = Some((numbers, with, 0));
        }
        answer
    }
}

/// This frame's, if there is one: what hides the screen and the radio. (Off from 2026-12-22 to 2026-12-25: the depth
/// kept was the frame's last, with holes all over the interior; `scene_capture::SAVED_CAB_DEPTH` has it whole.)
pub fn this_frame(width: f32, height: f32, projection: &M4) -> Option<(CabDepth, ID3D11ShaderResourceView)> {
    let (view, w, h, world_end) = crate::brake_smoke::cab_depth_view()?;
    let made = numbers(width, height, (w, h), world_end, projection);
    (made != CabDepth::default()).then_some((made, view))
}

#[cfg(test)]
mod reader_tests {
    use super::*;

    #[test]
    fn the_depth_under_the_mouse_is_metres_and_the_road_is_nothing() {
        let lens: M4 = [[0.9, 0.0, 0.0, 0.0], [0.0, 1.7, 0.0, 0.0], [0.0, 0.0, 0.0066, 0.1], [0.0, 0.0, -1.0, 0.0]];
        let numbers = numbers(1920.0, 1080.0, (1920, 1080), 0.9, &lens);
        let raw = 0.9 + (0.1 / 0.7 - 0.0066) * 0.1;
        assert!((away_of(&numbers, raw).unwrap() - 0.7).abs() < 1e-3);
        assert_eq!(away_of(&numbers, 0.5), None);
        let packed = ((raw * 16_777_215.0) as u32 | 0x5500_0000).to_le_bytes();
        assert!((number_of(DXGI_FORMAT_R24G8_TYPELESS, packed).unwrap() - raw).abs() < 1e-5);
        assert_eq!(number_of(DXGI_FORMAT_R32G8X24_TYPELESS, raw.to_le_bytes()), Some(raw));
    }
}
