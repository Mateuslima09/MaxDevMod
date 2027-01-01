//! MAXDEV MOD contextual Liquid Glass interaction HUD (`hints`).
//!
//! Paints the icon at the screen's right edge, halfway up, and the list of keys it opens (owner 2026-12-22: the bar
//! at the bottom had grown over the gauges), in the MAXDEV MOD identity:
//! - Palette: crimson `#D71920`, obsidian/graphite `#101010` / `#25282C`, pure white `#FFFFFF`, silver `#AEB4BA`.
//! - Painted once when what they show or the screen's height changes, uploaded as a premultiplied BGRA texture.
//! - Drawn by `HudQuad`: a short fade and glide in from the edge and back, a red pulse on a pressed key.

use std::ffi::c_void;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{COLORREF, SIZE};
use windows::Win32::Graphics::Direct3D::Fxc::D3DCompile;
use windows::Win32::Graphics::Direct3D::{D3D_PRIMITIVE_TOPOLOGY_TRIANGLESTRIP, ID3DBlob};
use windows::Win32::Graphics::Direct3D11::{
    D3D11_BIND_CONSTANT_BUFFER, D3D11_BLEND_DESC, D3D11_BLEND_INV_SRC_ALPHA, D3D11_BLEND_ONE, D3D11_BLEND_OP_ADD,
    D3D11_BUFFER_DESC, D3D11_COLOR_WRITE_ENABLE_ALL, D3D11_CULL_NONE,
    D3D11_FILL_SOLID, D3D11_FILTER_MIN_MAG_MIP_LINEAR, D3D11_RASTERIZER_DESC, D3D11_RENDER_TARGET_BLEND_DESC,
    D3D11_SAMPLER_DESC, D3D11_TEXTURE_ADDRESS_CLAMP, D3D11_TEXTURE2D_DESC, D3D11_USAGE_DEFAULT,
    D3D11_VIEWPORT, ID3D11BlendState, ID3D11Buffer, ID3D11Device, ID3D11DeviceContext,
    ID3D11DeviceContext1, ID3D11PixelShader, ID3D11RasterizerState, ID3D11SamplerState, ID3D11ShaderResourceView,
    ID3D11Texture2D, ID3D11VertexShader, };
use windows::Win32::Graphics::Dxgi::IDXGISwapChain;
use windows::Win32::Graphics::Gdi::{
    ANTIALIASED_QUALITY, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CLIP_DEFAULT_PRECIS, CreateCompatibleDC,
    CreateDIBSection, CreateFontW, DEFAULT_CHARSET, DIB_RGB_COLORS, DeleteDC, DeleteObject, FW_BOLD, FW_EXTRABOLD,
    FW_SEMIBOLD, GdiFlush, GetTextExtentPoint32W, HDC, HFONT, HGDIOBJ, OUT_DEFAULT_PRECIS, SelectObject, SetBkMode,
    SetTextColor, TRANSPARENT, TextOutW,
};
use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
use windows::core::{PCSTR, s, w};

use westplay_shared::hints_look::HintsLook;

use crate::hints::types::{Action, Hint};
use crate::speaker_card::{fill, glass, rim};

/// Animation timings specified in the MAXDEV MOD HUD design document (§5).
const ENTER_DURATION: Duration = Duration::from_millis(200);
const EXIT_DURATION: Duration = Duration::from_millis(170);
const KEY_FEEDBACK_DURATION: Duration = Duration::from_millis(120);

/// Screen proportions, at the size it has at first.
pub(crate) const LETTERS_OF_SCREEN: f32 = 0.013;
const TILE_LETTERS_OF_SCREEN: f32 = 0.0125;
const OPEN_LETTERS_OF_SCREEN: f32 = 0.0175;
const EDGE_GAP_OF_SCREEN: f32 = 0.012;
const SLIDE_OFFSET_OF_SCREEN: f32 = 0.015;
const MAX_HEIGHT_OF_SCREEN: f32 = 0.72;

/// Brand palette (RGB).
pub(crate) const RED: [f32; 3] = [215.0, 25.0, 32.0]; // #D71920
pub(crate) const OBSIDIAN: [f32; 3] = [16.0, 16.0, 16.0]; // #101010
pub(crate) const GRAPHITE: [f32; 3] = [37.0, 40.0, 44.0]; // #25282C
pub(crate) const SILVER: [f32; 3] = [174.0, 180.0, 186.0]; // #AEB4BA
pub(crate) const WHITE: [f32; 3] = [255.0, 255.0, 255.0]; // #FFFFFF

/// Painted HUD surface and the UV rectangle `[u0, v0, u1, v1]` of each hint's key capsule.
pub(crate) struct PaintedHud {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
    pub capsules_uv: Vec<[f32; 4]>,
}

/// Smooth entry, exit, width-glide and key-press feedback state.
pub(crate) struct Animator {
    visible: bool,
    opacity: f32,
    last_tick: Option<Instant>,
    was_down: Vec<bool>,
    active_slot: Option<(usize, Instant)>,
}

impl Animator {
    pub const fn new() -> Self {
        Self {
            visible: false,
            opacity: 0.0,
            last_tick: None,
            was_down: Vec::new(),
            active_slot: None,
        }
    }

    /// Advances visibility (`want_visible`) and key-press feedback for `hints` at `now`.
    /// Returns `(opacity, slide_progress, active_capsule_index_and_pulse)` when the HUD should be drawn.
    pub fn step(&mut self, want_visible: bool, hints: &[Hint], now: Instant) -> Option<(f32, f32, Option<(usize, f32)>)> {
        let dt = self
            .last_tick
            .map_or(0.016, |prev| now.saturating_duration_since(prev).as_secs_f32().clamp(0.0, 0.1));
        self.last_tick = Some(now);
        self.visible = want_visible;

        if want_visible {
            let step = dt / ENTER_DURATION.as_secs_f32();
            self.opacity = (self.opacity + step).min(1.0);
        } else {
            let step = dt / EXIT_DURATION.as_secs_f32();
            self.opacity = (self.opacity - step).max(0.0);
        }

        if self.opacity <= 0.001 {
            self.was_down.clear();
            self.active_slot = None;
            return None;
        }

        // Poll bound keys for discrete 120 ms press feedback while visible.
        if want_visible {
            if self.was_down.len() != hints.len() {
                self.was_down.resize(hints.len(), false);
            }
            for (idx, hint) in hints.iter().enumerate() {
                let down = key_is_pressed(hint.vk, hint.second_vk);
                if down && !self.was_down[idx] {
                    self.active_slot = Some((idx, now));
                }
                self.was_down[idx] = down;
            }
        }

        let pulse = self.active_slot.and_then(|(idx, started)| {
            let elapsed = now.saturating_duration_since(started);
            if elapsed >= KEY_FEEDBACK_DURATION {
                None
            } else {
                let t = elapsed.as_secs_f32() / KEY_FEEDBACK_DURATION.as_secs_f32();
                // Smooth bell/decay curve: instant crisp response, gentle fade.
                let strength = (1.0 - t) * (1.0 - t * 0.5);
                Some((idx, strength))
            }
        });
        if pulse.is_none() {
            self.active_slot = None;
        }

        // Cubic ease-out on entry, smooth ease-in on exit.
        let eased = if want_visible {
            1.0 - (1.0 - self.opacity).powi(3)
        } else {
            self.opacity * self.opacity * (3.0 - 2.0 * self.opacity)
        };
        let slide = 1.0 - eased;
        Some((eased, slide, pulse))
    }
}

fn key_is_pressed(vk: u32, second_vk: u32) -> bool {
    if vk == 0 || !crate::d3d::game_has_keys() {
        return false;
    }
    let down = |code: u32| -> bool {
        let mut is_down = false;
        // SAFETY: GetAsyncKeyState is a plain Win32 query taking an integer virtual-key code.
        crate::hooks::guarded(|| is_down = unsafe { GetAsyncKeyState(code as i32) } as u16 & 0x8000 != 0);
        is_down
    };
    if second_vk != 0 {
        down(vk) && down(second_vk)
    } else {
        down(vk)
    }
}

/// Clip-space placement `[left, top, right, bottom]` on a `screen_w x screen_h` screen, where the player put it
/// (`look`): a gap from its edge past the `taken` pixels there (across, down), moved towards the edge by `slide`
/// (`0..1`).
pub(crate) fn place_on(
    screen_w: f32,
    screen_h: f32,
    (w, h): (f32, f32),
    look: HintsLook,
    taken: (f32, f32),
    slide: f32,
) -> [f32; 4] {
    let gap = screen_h * EDGE_GAP_OF_SCREEN;
    let slide = slide * screen_h * SLIDE_OFFSET_OF_SCREEN;
    let along = |side: i8, screen: f32, long: f32, taken: f32, slide: f32| match side {
        ..0 => gap + taken - slide,
        0 => (screen - long) * 0.5,
        1.. => screen - long - gap - taken + slide,
    };
    let left = along(look.across, screen_w, w, taken.0, slide).round();
    // In the middle across, it comes from above or below.
    let top = along(look.down, screen_h, h, taken.1, if look.across == 0 { slide } else { 0.0 }).round();
    let (right, bottom) = (left + w, top + h);
    [
        left / screen_w * 2.0 - 1.0,
        1.0 - top / screen_h * 2.0,
        right / screen_w * 2.0 - 1.0,
        1.0 - bottom / screen_h * 2.0,
    ]
}

#[repr(C)]
#[derive(Clone, Copy)]
struct HudConstants {
    rect: [f32; 4],
    active_uv: [f32; 4],
    opacity: f32,
    pulse: f32,
    _pad: [f32; 2],
}

const HUD_SHADERS: &str = r"
cbuffer HudParams : register(b0) {
    float4 rect;
    float4 active_uv;
    float opacity;
    float pulse;
    float2 _pad;
};
struct Vertex { float4 position : SV_Position; float2 uv : TEXCOORD0; };
Vertex vs(uint id : SV_VertexID) {
    float2 corner = float2(id & 1, id >> 1);
    Vertex v;
    v.position = float4(lerp(rect.x, rect.z, corner.x), lerp(rect.y, rect.w, corner.y), 0, 1);
    v.uv = corner;
    return v;
}
Texture2D hud_tex : register(t0);
SamplerState smooth_sampler : register(s0);
float4 ps(Vertex v) : SV_Target {
    float4 base = hud_tex.Sample(smooth_sampler, v.uv);
    if (pulse > 0.001 && active_uv.z > active_uv.x) {
        float2 center = 0.5 * (active_uv.xy + active_uv.zw);
        float2 half_ext = max(0.5 * (active_uv.zw - active_uv.xy), float2(0.001, 0.001));
        float2 d = abs(v.uv - center) / half_ext;
        float inside = saturate(1.25 - max(d.x, d.y));
        float rim = saturate(1.0 - abs(max(d.x, d.y) - 0.96) * 8.0);
        float3 red = float3(0.843, 0.098, 0.125);
        float boost = pulse * (inside * 0.32 + rim * 0.55) * saturate(base.a * 2.0);
        base.rgb = saturate(base.rgb + red * boost);
        base.a = saturate(base.a + boost * 0.25);
    }
    return base * opacity;
}
";

/// Dedicated D3D11 quad renderer for the HUD, keeping `handset::Quad` untouched.
pub(crate) struct HudQuad {
    vertex: ID3D11VertexShader,
    pixel: ID3D11PixelShader,
    constants: ID3D11Buffer,
    blend: ID3D11BlendState,
    rasterizer: ID3D11RasterizerState,
    sampler: ID3D11SamplerState,
}

impl HudQuad {
    /// # Safety
    /// `device` is the game's live D3D11 device on its render thread.
    pub unsafe fn new(device: &ID3D11Device) -> windows::core::Result<Self> {
        // SAFETY: `device` is live on the render thread; all descriptors and shader blobs are local.
        unsafe {
            let vs_blob = compile_shader(s!("vs"), s!("vs_4_0"))?;
            let ps_blob = compile_shader(s!("ps"), s!("ps_4_0"))?;
            let mut vertex = None;
            device.CreateVertexShader(blob_slice(&vs_blob), None, Some(&mut vertex))?;
            let mut pixel = None;
            device.CreatePixelShader(blob_slice(&ps_blob), None, Some(&mut pixel))?;
            let mut constants = None;
            device.CreateBuffer(
                &D3D11_BUFFER_DESC {
                    ByteWidth: std::mem::size_of::<HudConstants>() as u32,
                    Usage: D3D11_USAGE_DEFAULT,
                    BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32,
                    ..Default::default()
                },
                None,
                Some(&mut constants),
            )?;
            let mut blend_desc = D3D11_BLEND_DESC::default();
            blend_desc.RenderTarget[0] = D3D11_RENDER_TARGET_BLEND_DESC {
                BlendEnable: true.into(),
                SrcBlend: D3D11_BLEND_ONE,
                DestBlend: D3D11_BLEND_INV_SRC_ALPHA,
                BlendOp: D3D11_BLEND_OP_ADD,
                SrcBlendAlpha: D3D11_BLEND_ONE,
                DestBlendAlpha: D3D11_BLEND_INV_SRC_ALPHA,
                BlendOpAlpha: D3D11_BLEND_OP_ADD,
                RenderTargetWriteMask: D3D11_COLOR_WRITE_ENABLE_ALL.0 as u8,
            };
            let mut blend = None;
            device.CreateBlendState(&blend_desc, Some(&mut blend))?;
            let mut rasterizer = None;
            device.CreateRasterizerState(
                &D3D11_RASTERIZER_DESC {
                    FillMode: D3D11_FILL_SOLID,
                    CullMode: D3D11_CULL_NONE,
                    DepthClipEnable: true.into(),
                    ..Default::default()
                },
                Some(&mut rasterizer),
            )?;
            let mut sampler = None;
            device.CreateSamplerState(
                &D3D11_SAMPLER_DESC {
                    Filter: D3D11_FILTER_MIN_MAG_MIP_LINEAR,
                    AddressU: D3D11_TEXTURE_ADDRESS_CLAMP,
                    AddressV: D3D11_TEXTURE_ADDRESS_CLAMP,
                    AddressW: D3D11_TEXTURE_ADDRESS_CLAMP,
                    MaxLOD: f32::MAX,
                    ..Default::default()
                },
                Some(&mut sampler),
            )?;
            let empty = windows::core::Error::empty;
            Ok(Self {
                vertex: vertex.ok_or_else(empty)?,
                pixel: pixel.ok_or_else(empty)?,
                constants: constants.ok_or_else(empty)?,
                blend: blend.ok_or_else(empty)?,
                rasterizer: rasterizer.ok_or_else(empty)?,
                sampler: sampler.ok_or_else(empty)?,
            })
        }
    }

    /// # Safety
    /// `device`, `context`, `swapchain`, and `view` belong to the game's live D3D11 device on its render thread.
    pub unsafe fn draw(
        &self,
        device: &ID3D11Device,
        context: &ID3D11DeviceContext,
        swapchain: &IDXGISwapChain,
        view: &ID3D11ShaderResourceView,
        rect: [f32; 4],
        opacity: f32,
        active: Option<([f32; 4], f32)>,
    ) -> windows::core::Result<()> {
        // SAFETY: swaps into our isolated device context state, draws the premultiplied HUD quad onto the back
        // buffer, and restores the game's exact device context state before returning.
        unsafe {
            let back: ID3D11Texture2D = swapchain.GetBuffer(0)?;
            let mut desc = D3D11_TEXTURE2D_DESC::default();
            back.GetDesc(&mut desc);
            let mut target = None;
            device.CreateRenderTargetView(&back, None, Some(&mut target))?;
            let (active_uv, pulse) = active.unwrap_or(([0.0; 4], 0.0));
            let params = HudConstants { rect, active_uv, opacity, pulse, _pad: [0.0; 2] };

            let _state_guard = crate::d3d::D3dStateGuard::save(context);
            context.UpdateSubresource(&self.constants, 0, None, (&params as *const HudConstants).cast(), 0, 0);
            context.OMSetRenderTargets(Some(&[target]), None);
            context.RSSetViewports(Some(&[D3D11_VIEWPORT {
                TopLeftX: 0.0,
                TopLeftY: 0.0,
                Width: desc.Width as f32,
                Height: desc.Height as f32,
                MinDepth: 0.0,
                MaxDepth: 1.0,
            }]));
            context.RSSetState(&self.rasterizer);
            context.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLESTRIP);
            context.VSSetShader(&self.vertex, None);
            context.VSSetConstantBuffers(0, Some(&[Some(self.constants.clone())]));
            context.PSSetShader(&self.pixel, None);
            context.PSSetConstantBuffers(0, Some(&[Some(self.constants.clone())]));
            context.PSSetShaderResources(0, Some(&[Some(view.clone())]));
            context.PSSetSamplers(0, Some(&[Some(self.sampler.clone())]));
            context.OMSetBlendState(&self.blend, None, u32::MAX);
            context.Draw(4, 0);
            context.OMSetRenderTargets(None, None);
            context.PSSetShaderResources(0, Some(&[None]));
            Ok(())
        }
    }
}

/// Compiled once on this PC and kept (shaders.rs): from then on handed over without compiling on the game's
/// render thread (owner 2026-12-01: the game hitched entering the cab).
fn compile_shader(entry: PCSTR, target: PCSTR) -> windows::core::Result<ID3DBlob> {
    if let Some(blob) = crate::shaders::cached(HUD_SHADERS.as_bytes(), entry, target) {
        return Ok(blob);
    }
    let blob = compile_shader_uncached(entry, target)?;
    crate::shaders::keep(HUD_SHADERS.as_bytes(), entry, target, &blob);
    Ok(blob)
}

fn compile_shader_uncached(entry: PCSTR, target: PCSTR) -> windows::core::Result<ID3DBlob> {
    let mut code = None;
    // SAFETY: `HUD_SHADERS` is static ASCII HLSL source; outputs into `code`.
    unsafe {
        D3DCompile(
            HUD_SHADERS.as_ptr().cast(),
            HUD_SHADERS.len(),
            None,
            None,
            None,
            entry,
            target,
            0,
            0,
            &mut code,
            None,
        )?;
    }
    code.ok_or_else(windows::core::Error::empty)
}

fn blob_slice(blob: &ID3DBlob) -> &[u8] {
    // SAFETY: `blob` owns a contiguous buffer of `GetBufferSize()` bytes for its lifetime.
    unsafe { std::slice::from_raw_parts(blob.GetBufferPointer() as *const u8, blob.GetBufferSize()) }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

/// Fonts of a painting and the DC they're measured and written with; let go of together.
struct Pen {
    dc: HDC,
    fonts: Vec<HFONT>,
}

/// A text to write: which font, where (its top left), its colour (`0x00BBGGRR`).
type Word = (usize, i32, i32, COLORREF, Vec<u16>);

impl Pen {
    /// Fonts by height, weight and slant.
    fn new(fonts: &[(i32, u32, bool)]) -> Option<Self> {
        // SAFETY: GDI objects made on this thread, deleted with `self`.
        unsafe {
            let dc = CreateCompatibleDC(None);
            if dc.is_invalid() {
                return None;
            }
            let fonts = fonts
                .iter()
                .map(|&(height, weight, italic)| {
                    CreateFontW(
                        -height,
                        0,
                        0,
                        0,
                        weight as i32,
                        u32::from(italic),
                        0,
                        0,
                        DEFAULT_CHARSET,
                        OUT_DEFAULT_PRECIS,
                        CLIP_DEFAULT_PRECIS,
                        ANTIALIASED_QUALITY,
                        0,
                        w!("Segoe UI"),
                    )
                })
                .collect();
            Some(Self { dc, fonts })
        }
    }

    fn measure(&self, font: usize, text: &[u16]) -> (i32, i32) {
        let mut size = SIZE::default();
        // SAFETY: this pen's own DC and font.
        unsafe {
            SelectObject(self.dc, HGDIOBJ(self.fonts[font].0));
            let _ = GetTextExtentPoint32W(self.dc, text, &mut size);
        }
        (size.cx, size.cy)
    }

    /// The words on black (their brightness is their coverage), as `composite_text` takes them.
    fn write(&self, width: i32, height: i32, words: &[Word]) -> Option<Vec<u8>> {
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
        // SAFETY: a DIB of our own of `width * height * 4` bytes, flushed before it's read, deleted after.
        unsafe {
            let bitmap = CreateDIBSection(Some(self.dc), &info, DIB_RGB_COLORS, &mut bits, None, 0).ok()?;
            let old = SelectObject(self.dc, HGDIOBJ(bitmap.0));
            SetBkMode(self.dc, TRANSPARENT);
            for (font, x, y, colour, text) in words {
                SelectObject(self.dc, HGDIOBJ(self.fonts[*font].0));
                SetTextColor(self.dc, *colour);
                let _ = TextOutW(self.dc, *x, *y, text);
            }
            let _ = GdiFlush();
            let written = std::slice::from_raw_parts(bits as *const u8, (width * height * 4) as usize).to_vec();
            SelectObject(self.dc, old);
            let _ = DeleteObject(HGDIOBJ(bitmap.0));
            Some(written)
        }
    }
}

impl Drop for Pen {
    fn drop(&mut self) {
        // SAFETY: this pen's own objects; the DC first, so no font is still selected in it.
        unsafe {
            let _ = DeleteDC(self.dc);
            for font in &self.fonts {
                let _ = DeleteObject(HGDIOBJ(font.0));
            }
        }
    }
}

const INK: COLORREF = COLORREF(0x00FF_FFFF);
const INK_RED: COLORREF = COLORREF(0x0020_19D7);
const INK_SILVER: COLORREF = COLORREF(0x00BA_B4AE);

/// The brand: "MA" white, "X" red, "DEV " silver, "MOD" red.
const BRAND: [(&str, COLORREF); 4] = [("MA", INK), ("X", INK_RED), ("DEV ", INK_SILVER), ("MOD", INK_RED)];

/// The brand written from `x` on, its width returned.
fn brand(pen: &Pen, font: usize, x: i32, y: i32, words: &mut Vec<Word>) -> i32 {
    let mut at = x;
    for (text, colour) in BRAND {
        let text = wide(text);
        let (w, _) = pen.measure(font, &text);
        words.push((font, at, y, colour, text));
        at += w;
    }
    at - x
}

/// The icon at the screen's right edge (owner 2026-12-22): a keyboard on the brand's glass, red lit, the key that
/// opens the list under it.
pub(crate) fn paint_tile(hint: &Hint, screen_h: u32, size: u32) -> Option<PaintedHud> {
    let em = (screen_h as f32 * TILE_LETTERS_OF_SCREEN * size as f32 / 100.0).clamp(7.0, 90.0);
    let pen = Pen::new(&[(em.round() as i32, FW_BOLD.0, false)])?;
    let key = wide(&hint.key);
    let (kw, kh) = pen.measure(0, &key);
    let icon = (em * 2.5).round();
    let pad = (em * 0.6).round();
    let width = (kw as f32 + 2.0 * pad).max(icon + 2.4 * pad).round();
    let (key_top, height) = (pad + icon * 0.72 + em * 0.35, pad * 1.6 + icon * 0.72 + em * 0.35 + kh as f32);
    let height = height.round();
    let text = pen.write(width as i32, height as i32, &[(0, (width as i32 - kw) / 2, key_top.round() as i32, INK, key)])?;

    let (w, h) = (width as u32, height as u32);
    let mut pixels = vec![0u8; (w * h * 4) as usize];
    let radius = em * 0.7;
    glass(&mut pixels, w, h, radius);
    let whole = [0.5, 0.5, width - 0.5, height - 0.5];
    rim(&mut pixels, w, h, whole, radius, RED, 0.9);
    let (x0, y0) = ((width - icon) / 2.0, pad - icon * 0.14);
    draw_action_icon(&mut pixels, w, h, x0, y0, icon, Action::HideBar);
    // Its space bar, in the brand's red.
    let bar = [x0 + icon * 0.30, y0 + icon * 0.60, x0 + icon * 0.70, y0 + icon * 0.69];
    fill(&mut pixels, w, h, bar, icon * 0.045, RED, 1.0);
    composite_text(&mut pixels, &text, w, h);
    Some(PaintedHud { width: w, height: h, pixels, capsules_uv: vec![[0.0, 0.0, 1.0, 1.0]] })
}

/// The keys and what each does, one under another on the brand's glass: `open`, the whole list with the brand over
/// it, in larger letters (`size` percent of them); otherwise only what can be done right here, small. Never taller than
/// [`MAX_HEIGHT_OF_SCREEN`].
pub(crate) fn paint_list(hints: &[Hint], open: bool, screen_h: u32, size: u32, language: &str) -> Option<PaintedHud> {
    let of_screen = if open { OPEN_LETTERS_OF_SCREEN } else { LETTERS_OF_SCREEN };
    let em = (screen_h as f32 * of_screen * size as f32 / 100.0).clamp(8.0, 100.0);
    let first = paint_list_at(hints, open, em, language)?;
    let most = screen_h as f32 * MAX_HEIGHT_OF_SCREEN;
    if first.height as f32 <= most {
        return Some(first);
    }
    paint_list_at(hints, open, (em * most / first.height as f32).max(9.0), language)
}

fn paint_list_at(hints: &[Hint], open: bool, em: f32, language: &str) -> Option<PaintedHud> {
    if hints.is_empty() {
        return None;
    }
    let px = |ems: f32| (em * ems).round() as i32;
    let pen = Pen::new(&[
        (px(1.0), FW_SEMIBOLD.0, false),
        (px(0.9), FW_BOLD.0, false),
        (px(0.95), FW_EXTRABOLD.0, true),
    ])?;
    let (pad, key_pad, row_h, key_h) = (px(0.85), px(0.5), px(2.15), px(1.65));
    let icon = px(1.1);
    let encoded: Vec<_> =
        hints.iter().map(|h| (wide(&h.key), wide(h.action.words(language)), h.action)).collect();
    let key_w = |text: &[u16]| (pen.measure(1, text).0 + 2 * key_pad).max(px(1.9));
    let keys = encoded.iter().map(|(key, ..)| key_w(key)).max()?;
    let labels = encoded.iter().map(|(_, label, _)| pen.measure(0, label).0).max()?;
    let icon_x = pad + keys + px(0.65);
    let label_x = icon_x + icon + px(0.5);

    let mut words = Vec::new();
    let head = if open { px(2.0) } else { 0 };
    let top = head + px(if open { 0.45 } else { 0.3 });
    let mut width = label_x + labels + pad;
    if open {
        let (_, tall) = pen.measure(2, &wide("M"));
        let long = brand(&pen, 2, pad, (head - tall) / 2 + px(0.15), &mut words);
        width = width.max(long + 2 * pad);
    }
    let height = top + row_h * encoded.len() as i32 + px(if open { 0.45 } else { 0.3 });
    let mut rows = Vec::new();
    for (i, (key, label, action)) in encoded.into_iter().enumerate() {
        let middle = top + row_h * i as i32 + row_h / 2;
        let ((kw, kh), (_, lh)) = (pen.measure(1, &key), pen.measure(0, &label));
        rows.push((middle, action));
        words.push((1, pad + (keys - kw) / 2, middle - kh / 2, INK, key));
        words.push((0, label_x, middle - lh / 2, INK, label));
    }
    let text = pen.write(width, height, &words)?;

    let (w, h) = (width as u32, height as u32);
    let mut pixels = vec![0u8; (w * h * 4) as usize];
    let radius = em * 0.8;
    glass(&mut pixels, w, h, radius);
    let whole = [0.5, 0.5, width as f32 - 0.5, height as f32 - 0.5];
    rim(&mut pixels, w, h, whole, radius, RED, if open { 0.75 } else { 0.55 });
    if open {
        // Under the brand: red at the left, fading to silver.
        for x in pad..width - pad {
            let red = (1.0 - (x - pad) as f32 / (width - 2 * pad).max(1) as f32 * 1.6).clamp(0.0, 1.0);
            let rgb = [0, 1, 2].map(|i| SILVER[i] + (RED[i] - SILVER[i]) * red);
            blend_over(&mut pixels[((head as u32 * w + x as u32) * 4) as usize..][..4], rgb, 0.22 + 0.6 * red);
        }
    }
    let mut capsules_uv = Vec::with_capacity(rows.len());
    for (middle, action) in rows {
        let key_top = middle - key_h / 2;
        let cap = [pad, key_top, pad + keys, key_top + key_h].map(|v| v as f32);
        compose_key_capsule(&mut pixels, w, h, cap, key_h as f32 * 0.3);
        capsules_uv.push([cap[0] / w as f32, cap[1] / h as f32, cap[2] / w as f32, cap[3] / h as f32]);
        draw_action_icon(&mut pixels, w, h, icon_x as f32, (middle - icon / 2) as f32, icon as f32, action);
    }
    composite_text(&mut pixels, &text, w, h);
    Some(PaintedHud { width: w, height: h, pixels, capsules_uv })
}

/// Signed distance to a rounded rectangle `[x0, y0, x1, y1]` with corner `radius`. Negative inside, positive outside.
#[inline]
pub(crate) fn sd_round_rect(px: f32, py: f32, [x0, y0, x1, y1]: [f32; 4], radius: f32) -> f32 {
    let cx = 0.5 * (x0 + x1);
    let cy = 0.5 * (y0 + y1);
    let hx = 0.5 * (x1 - x0) - radius;
    let hy = 0.5 * (y1 - y0) - radius;
    let dx = (px - cx).abs() - hx;
    let dy = (py - cy).abs() - hy;
    let out = dx.max(0.0).hypot(dy.max(0.0));
    let inside = dx.max(dy).min(0.0);
    out + inside - radius
}

/// Alpha-over blend (`src` non-premultiplied RGB `0..255` + `alpha 0..1`) onto premultiplied BGRA `dst`.
#[inline]
pub(crate) fn blend_over(dst: &mut [u8], rgb: [f32; 3], alpha: f32) {
    let a = alpha.clamp(0.0, 1.0);
    if a <= 0.001 {
        return;
    }
    let inv = 1.0 - a;
    dst[0] = (rgb[2] * a + f32::from(dst[0]) * inv).round().clamp(0.0, 255.0) as u8;
    dst[1] = (rgb[1] * a + f32::from(dst[1]) * inv).round().clamp(0.0, 255.0) as u8;
    dst[2] = (rgb[0] * a + f32::from(dst[2]) * inv).round().clamp(0.0, 255.0) as u8;
    let out_a = a * 255.0 + f32::from(dst[3]) * inv;
    dst[3] = out_a.round().clamp(0.0, 255.0) as u8;
}

/// Draws a recessed/elevated Liquid Glass keycap capsule (`#25282C` -> `#121417` with `#AEB4BA` specular rim).
pub(crate) fn compose_key_capsule(pixels: &mut [u8], width: u32, height: u32, rect: [f32; 4], radius: f32) {
    let [x0, y0, x1, y1] = rect;
    let cap_h = (y1 - y0).max(1.0);
    let min_x = (x0.floor() as i32 - 2).max(0) as u32;
    let max_x = (x1.ceil() as i32 + 2).min(width as i32) as u32;
    let min_y = (y0.floor() as i32 - 2).max(0) as u32;
    let max_y = (y1.ceil() as i32 + 2).min(height as i32) as u32;

    for y in min_y..max_y {
        let py = y as f32 + 0.5;
        let v = ((py - y0) / cap_h).clamp(0.0, 1.0);
        for x in min_x..max_x {
            let px = x as f32 + 0.5;
            let d = sd_round_rect(px, py, rect, radius);
            let out = &mut pixels[((y * width + x) * 4) as usize..][..4];

            let cov = (0.5 - d).clamp(0.0, 1.0);
            if cov > 0.0 {
                // Crisp smoked glass keycap body.
                let top_sheen = (1.0 - v).powi(2);
                let r = 20.0 + 32.0 * top_sheen;
                let g = 22.0 + 34.0 * top_sheen;
                let b = 25.0 + 38.0 * top_sheen;
                blend_over(out, [r, g, b], 0.92 * cov);
            }

            // Crisp metallic silver border (brighter on top specular edge).
            let border = (1.05 - (d + 0.5).abs()).clamp(0.0, 1.0);
            if border > 0.0 {
                let spec = 1.0 - 0.55 * v;
                blend_over(out, SILVER, border * 0.68 * spec);
            }
        }
    }
}

/// Composites GDI antialiased text glyphs (with a 1px soft shadow below) onto `pixels`.
pub(crate) fn composite_text(pixels: &mut [u8], text_dib: &[u8], width: u32, height: u32) {
    // Pass 1: subtle 1px drop shadow for crisp readability over sunlit dashboards/roads.
    for y in 1..height {
        for x in 0..width {
            let src = &text_dib[(((y - 1) * width + x) * 4) as usize..][..4];
            let lum = src[0].max(src[1]).max(src[2]);
            if lum > 8 {
                let dst = &mut pixels[((y * width + x) * 4) as usize..][..4];
                blend_over(dst, [0.0, 0.0, 0.0], (f32::from(lum) / 255.0) * 0.55);
            }
        }
    }
    // Pass 2: crisp coloured glyphs.
    for i in 0..(width * height) as usize {
        let src = &text_dib[i * 4..i * 4 + 4];
        let b = f32::from(src[0]);
        let g = f32::from(src[1]);
        let r = f32::from(src[2]);
        let a = r.max(g).max(b) / 255.0;
        if a > 0.01 {
            let scale = 1.0 / a.max(0.001);
            let rgb = [(r * scale).min(255.0), (g * scale).min(255.0), (b * scale).min(255.0)];
            blend_over(&mut pixels[i * 4..i * 4 + 4], rgb, a);
        }
    }
}

/// Anti-aliased geometric icon primitives in normalized `[0..1] x [0..1]` icon space.
pub(crate) fn sd_segment(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let (vx, vy) = (bx - ax, by - ay);
    let (wx, wy) = (px - ax, py - ay);
    let len2 = vx * vx + vy * vy;
    let t = if len2 > 1e-6 { ((wx * vx + wy * vy) / len2).clamp(0.0, 1.0) } else { 0.0 };
    (wx - vx * t).hypot(wy - vy * t)
}

fn draw_action_icon(pixels: &mut [u8], width: u32, height: u32, x0: f32, y0: f32, size: f32, action: Action) {
    let min_x = (x0.floor() as i32 - 1).max(0) as u32;
    let max_x = ((x0 + size).ceil() as i32 + 1).min(width as i32) as u32;
    let min_y = (y0.floor() as i32 - 1).max(0) as u32;
    let max_y = ((y0 + size).ceil() as i32 + 1).min(height as i32) as u32;
    let stroke = (1.55 / size).clamp(0.055, 0.095);
    let aa = 0.95 / size;

    for y in min_y..max_y {
        let v = (y as f32 + 0.5 - y0) / size;
        for x in min_x..max_x {
            let u = (x as f32 + 0.5 - x0) / size;
            let d = icon_sdf(u, v, stroke, action);
            let alpha = ((aa - d) / (2.0 * aa)).clamp(0.0, 1.0);
            if alpha > 0.005 {
                let dst = &mut pixels[((y * width + x) * 4) as usize..][..4];
                blend_over(dst, WHITE, alpha * 0.95);
            }
        }
    }
}

/// Signed distance for each `Action`'s vector glyph in `[0..1]²` (`< 0` inside the glyph).
fn icon_sdf(u: f32, v: f32, w: f32, action: Action) -> f32 {
    let line = |ax: f32, ay: f32, bx: f32, by: f32| sd_segment(u, v, ax, ay, bx, by) - w;
    let ring = |cx: f32, cy: f32, r: f32| ((u - cx).hypot(v - cy) - r).abs() - w;
    let disc = |cx: f32, cy: f32, r: f32| (u - cx).hypot(v - cy) - r;
    let box_outline = |x0: f32, y0: f32, x1: f32, y1: f32, r: f32| sd_round_rect(u, v, [x0, y0, x1, y1], r).abs() - w;

    match action {
        Action::GetOut => {
            // Cab door frame + arrow pointing out to left/right
            let door = line(0.55, 0.16, 0.22, 0.16)
                .min(line(0.22, 0.16, 0.22, 0.84))
                .min(line(0.22, 0.84, 0.55, 0.84));
            let arrow = line(0.42, 0.50, 0.84, 0.50)
                .min(line(0.68, 0.34, 0.84, 0.50))
                .min(line(0.68, 0.66, 0.84, 0.50));
            door.min(arrow)
        }
        Action::GetIn => {
            // Cab door frame on right + arrow pointing inside
            let door = line(0.48, 0.16, 0.82, 0.16)
                .min(line(0.82, 0.16, 0.82, 0.84))
                .min(line(0.82, 0.84, 0.48, 0.84));
            let arrow = line(0.16, 0.50, 0.62, 0.50)
                .min(line(0.46, 0.34, 0.62, 0.50))
                .min(line(0.46, 0.66, 0.62, 0.50));
            door.min(arrow)
        }
        Action::Phone => {
            // Smartphone silhouette + bottom home indicator
            box_outline(0.28, 0.12, 0.72, 0.88, 0.09).min(line(0.43, 0.76, 0.57, 0.76))
        }
        Action::Screen => {
            // Multimedia screen frame + play triangle inside
            let frame = box_outline(0.14, 0.20, 0.86, 0.80, 0.08);
            let play = line(0.43, 0.38, 0.43, 0.62)
                .min(line(0.43, 0.38, 0.63, 0.50))
                .min(line(0.43, 0.62, 0.63, 0.50));
            frame.min(play)
        }
        Action::Character => {
            // Clean person head + shoulders silhouette (filled)
            let head = disc(0.50, 0.31, 0.16);
            let shoulders = sd_round_rect(u, v, [0.22, 0.54, 0.78, 0.86], 0.16);
            head.min(shoulders)
        }
        Action::Couple | Action::Uncouple | Action::LowerLegs | Action::RaiseLegs => {
            // Interlocking chain/fifth-wheel links (matches PDF "Próximo da carreta")
            let left_link = ring(0.38, 0.54, 0.19);
            let right_link = ring(0.62, 0.46, 0.19);
            let base = left_link.min(right_link);
            if action == Action::Uncouple {
                base.min(line(0.22, 0.80, 0.78, 0.20))
            } else {
                base
            }
        }
        Action::SignNote => {
            // Freight clipboard / document with signature lines
            box_outline(0.22, 0.14, 0.78, 0.86, 0.07)
                .min(line(0.35, 0.38, 0.65, 0.38))
                .min(line(0.35, 0.54, 0.65, 0.54))
                .min(line(0.35, 0.70, 0.53, 0.70))
        }
        Action::Refuel
        | Action::StopRefuel
        | Action::PumpFuel
        | Action::TakeHose
        | Action::MarkPump
        | Action::PutHose
        | Action::AimNozzle
        | Action::PutNozzleIn => {
            // Fuel pump + nozzle hose
            let pump = box_outline(0.20, 0.22, 0.60, 0.84, 0.06).min(line(0.28, 0.42, 0.52, 0.42));
            let hose = line(0.60, 0.38, 0.78, 0.38)
                .min(line(0.78, 0.38, 0.78, 0.66))
                .min(line(0.68, 0.66, 0.78, 0.66));
            pump.min(hose)
        }
        Action::EnterShop
        | Action::MarkShop
        | Action::TakeProduct
        | Action::BuyAtShop
        | Action::UseBathroom
        | Action::UseToilet
        | Action::LeaveShop
        | Action::LeaveHotel => {
            // Shopping bag
            box_outline(0.20, 0.36, 0.80, 0.86, 0.06)
                .min(line(0.36, 0.36, 0.40, 0.18))
                .min(line(0.40, 0.18, 0.60, 0.18))
                .min(line(0.60, 0.18, 0.64, 0.36))
        }
        Action::UseComputer | Action::LeaveComputer | Action::UseTv | Action::LeaveTv => {
            // A monitor on its foot
            box_outline(0.14, 0.20, 0.86, 0.66, 0.04).min(line(0.50, 0.66, 0.50, 0.82)).min(line(0.32, 0.82, 0.68, 0.82))
        }
        Action::EnterHotel | Action::MarkHotel | Action::OpenDoor | Action::ShutDoor | Action::SleepAtHotel | Action::LieOnBed | Action::LeaveBed => {
            // A bed: its head, the mattress, the legs
            line(0.14, 0.24, 0.14, 0.80)
                .min(line(0.14, 0.66, 0.86, 0.66))
                .min(line(0.86, 0.50, 0.86, 0.80))
                .min(line(0.14, 0.50, 0.86, 0.50))
                .min(box_outline(0.22, 0.34, 0.44, 0.50, 0.04))
        }
        Action::PayFuel | Action::PayShop | Action::RentRoom => {
            // Payment card
            box_outline(0.14, 0.24, 0.86, 0.76, 0.07)
                .min(line(0.16, 0.41, 0.84, 0.41))
                .min(line(0.26, 0.60, 0.44, 0.60))
        }
        Action::Flashlight | Action::FlashlightOff | Action::FlashlightMode => {
            // Flashlight body + light rays
            let body = box_outline(0.18, 0.38, 0.58, 0.62, 0.05);
            let rays = line(0.68, 0.32, 0.84, 0.22)
                .min(line(0.70, 0.50, 0.86, 0.50))
                .min(line(0.68, 0.68, 0.84, 0.78));
            let base = body.min(rays);
            if action == Action::FlashlightOff {
                base.min(line(0.20, 0.82, 0.80, 0.18))
            } else {
                base
            }
        }
        Action::TakePhoto => {
            // Camera body + lens ring + shutter button
            box_outline(0.16, 0.28, 0.84, 0.78, 0.08)
                .min(line(0.36, 0.20, 0.64, 0.20))
                .min(ring(0.50, 0.53, 0.14))
                .min(disc(0.74, 0.38, 0.04))
        }
        Action::PhotoBack => {
            // Arrow back (left)
            line(0.22, 0.50, 0.78, 0.50).min(line(0.22, 0.50, 0.44, 0.30)).min(line(0.22, 0.50, 0.44, 0.70))
        }
        Action::Camera => {
            // Camera body + lens ring
            box_outline(0.16, 0.28, 0.84, 0.78, 0.08)
                .min(line(0.36, 0.20, 0.64, 0.20))
                .min(ring(0.50, 0.53, 0.14))
        }
        Action::Crouch => {
            // Double downward chevron
            line(0.26, 0.30, 0.50, 0.52)
                .min(line(0.74, 0.30, 0.50, 0.52))
                .min(line(0.26, 0.54, 0.50, 0.76))
                .min(line(0.74, 0.54, 0.50, 0.76))
        }
        Action::Gestures => {
            // A person waving.
            ring(0.46, 0.24, 0.10)
                .min(line(0.46, 0.42, 0.46, 0.80))
                .min(line(0.46, 0.46, 0.26, 0.66))
                .min(line(0.46, 0.46, 0.72, 0.42))
                .min(line(0.72, 0.42, 0.78, 0.18))
        }
        Action::HideBar => {
            // A keyboard: its outline, two rows of keys (the space bar is painted red, `paint_tile`).
            let keys = [0.24, 0.41, 0.59, 0.76].map(|x| disc(x, 0.36, 0.045).min(disc(x, 0.50, 0.045)));
            box_outline(0.06, 0.20, 0.94, 0.80, 0.12).min(keys.into_iter().fold(f32::MAX, f32::min))
        }
        Action::WashWap | Action::StopWashWap | Action::SprayWap | Action::SwitchToWater => {
            // Pressure-washer wand + fan spray rays
            let wand = line(0.18, 0.76, 0.54, 0.44).min(line(0.18, 0.76, 0.26, 0.86));
            let rays = line(0.60, 0.38, 0.84, 0.20)
                .min(line(0.62, 0.44, 0.86, 0.44))
                .min(line(0.60, 0.50, 0.84, 0.66));
            let base = wand.min(rays);
            if action == Action::StopWashWap {
                base.min(line(0.20, 0.82, 0.80, 0.18))
            } else {
                base
            }
        }
        Action::SpraySoap | Action::SwitchToSoap => {
            // Cluster of 3 soap foam bubbles!
            ring(0.36, 0.62, 0.21).min(ring(0.64, 0.42, 0.17)).min(ring(0.42, 0.26, 0.11))
        }
        Action::Backpack => {
            // Backpack silhouette: body + top handle + front pocket
            let body = box_outline(0.24, 0.24, 0.76, 0.86, 0.10);
            let handle = line(0.38, 0.24, 0.38, 0.14)
                .min(line(0.38, 0.14, 0.62, 0.14))
                .min(line(0.62, 0.14, 0.62, 0.24));
            let pocket = box_outline(0.34, 0.54, 0.66, 0.76, 0.04);
            body.min(handle).min(pocket)
        }
        Action::ChangeSeat => {
            // A seat seen from the side (backrest, cushion, its foot) and an arrow over it, to the next one.
            let seat = line(0.26, 0.30, 0.34, 0.66)
                .min(line(0.34, 0.66, 0.66, 0.66))
                .min(line(0.50, 0.66, 0.50, 0.86));
            let arrow = line(0.48, 0.24, 0.84, 0.24).min(line(0.72, 0.13, 0.84, 0.24)).min(line(0.72, 0.35, 0.84, 0.24));
            seat.min(arrow)
        }
        Action::RadioTalk
        | Action::RadioUse
        | Action::RadioLeave
        | Action::RadioMove
        | Action::RadioPut
        | Action::RadioZoom
        | Action::RadioLocked => {
            // The radio: its box, its display and its aerial.
            let case = line(0.18, 0.44, 0.82, 0.44)
                .min(line(0.82, 0.44, 0.82, 0.80))
                .min(line(0.82, 0.80, 0.18, 0.80))
                .min(line(0.18, 0.80, 0.18, 0.44));
            let inside = line(0.32, 0.62, 0.54, 0.62).min(line(0.68, 0.62, 0.69, 0.62));
            case.min(inside).min(line(0.28, 0.44, 0.62, 0.16))
        }
        Action::GrabAirHose | Action::PutAirHose | Action::BlowAirHose | Action::AimAirHose | Action::AirHosePlaced => {
            // Air blow gun + air stream lines
            let grip = line(0.30, 0.78, 0.36, 0.44);
            let barrel = line(0.26, 0.44, 0.62, 0.44);
            let jet = line(0.68, 0.44, 0.86, 0.36)
                .min(line(0.68, 0.44, 0.88, 0.44))
                .min(line(0.68, 0.44, 0.86, 0.52));
            let base = grip.min(barrel).min(jet);
            if action == Action::PutAirHose { base.min(line(0.20, 0.82, 0.80, 0.18)) } else { base }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_icon_and_the_list_are_painted_and_fit() {
        let hint = |key: &str, action| Hint::single(key.into(), 0, action);
        let few = [hint("E", Action::Couple)];
        let many = [
            hint("F8", Action::GetOut),
            hint("Alt", Action::Screen),
            hint("Mouse 5", Action::GrabAirHose),
            hint("V", Action::RadioTalk),
            hint("B", Action::RadioUse),
            hint("Alt + 4", Action::Phone),
            hint("Alt + 5", Action::Character),
            hint("Alt + 8", Action::Backpack),
        ];
        let tile = paint_tile(&hint("Alt + 6", Action::HideBar), 1080, 100).unwrap();
        let moment = paint_list(&few, false, 1080, 100, "pt").unwrap();
        let open = paint_list(&many, true, 1080, 100, "pt").unwrap();
        assert!(tile.width < 90 && tile.height < 90, "{} x {}", tile.width, tile.height);
        assert!(moment.height < open.height && open.capsules_uv.len() == many.len());
        let crowd: Vec<_> = many.iter().cycle().take(40).cloned().collect();
        assert!(paint_list(&crowd, true, 1080, 200, "pt").unwrap().height as f32 <= 1080.0 * MAX_HEIGHT_OF_SCREEN + 24.0);
        for (name, p) in [("tile", &tile), ("moment", &moment), ("open", &open)] {
            assert_eq!(p.pixels.len(), (p.width * p.height * 4) as usize);
            // Premultiplied invariant: RGB never exceeds alpha.
            assert!(p.pixels.chunks_exact(4).all(|px| px[0] <= px[3] && px[1] <= px[3] && px[2] <= px[3]));
            if let Ok(dest) = std::env::var("MAXDEV_HUD_PREVIEW") {
                let mut out = format!("{} {}\n", p.width, p.height).into_bytes();
                out.extend_from_slice(&p.pixels);
                let _ = std::fs::write(format!("{dest}/{name}.bgra"), out);
            }
        }
    }

    #[test]
    fn animator_fades_in_and_out_without_blinking() {
        let mut anim = Animator::new();
        let t0 = Instant::now();
        let hints = [Hint { key: "F8".into(), action: Action::GetOut, vk: 0, second_vk: 0 }];
        assert!(anim.step(false, &hints, t0).is_none());
        let (op1, slide1, _) = anim.step(true, &hints, t0 + Duration::from_millis(100)).unwrap();
        assert!(op1 > 0.1 && op1 < 1.0 && slide1 > 0.0);
        let (op2, slide2, _) = anim.step(true, &hints, t0 + Duration::from_millis(350)).unwrap();
        assert!((op2 - 1.0).abs() < 1e-4 && slide2.abs() < 1e-4);
        // Switching off keeps drawing during exit fade rather than vanishing abruptly.
        let (op3, slide3, _) = anim.step(false, &hints, t0 + Duration::from_millis(420)).unwrap();
        assert!(op3 > 0.0 && op3 < 1.0 && slide3 > 0.0);
        assert!(anim.step(false, &hints, t0 + Duration::from_millis(700)).is_none());
    }
}
