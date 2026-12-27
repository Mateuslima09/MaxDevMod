//! The radio drawn over the game's picture: on a target of its own with its edges smoothed, then laid over, hidden by
//! whatever the cab has in front of it (`cab_depth`).

use std::sync::LazyLock;

use windows::Win32::Graphics::Direct3D::Fxc::D3DCompile;
use windows::Win32::Graphics::Direct3D::{D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST, ID3DBlob};
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::IDXGISwapChain;
use windows::core::{Error, PCSTR, Result, s};

use super::lcd;
use super::math::*;
use super::model::{MODEL, Vertex};
use crate::cab_depth::CabDepth;

/// The cord's vertices, at the most.
const CORD_MOST: usize = 24_000;

const SHADERS: &str = r"
cbuffer Frame : register(b0) {
    row_major float4x4 cab_to_clip;
    float4 cab_size; float4 cab_lens;
    float4 eye;      // xyz: the eyes in the cab; w: the day's light, 0..1
    float4 lcd;      // x: its light, 0..1 (0: no power); y: sending; z: the cab's lamp; w: the picture's own gamma
    float4 mic;      // xyz: the microphone's middle in the cab; w: how near the radio it is, 0..1
    float4 cursor;   // xy: its pixel; z: 1 shown; w: its size
    float4 zoom;     // the game's own pixel is this one's * x + yz
};
cbuffer Part : register(b1) {
    row_major float4x4 to_cab;
    float4 part;     // x: under the mouse; y: its letters lit
};
Texture2D<float> cab_depth : register(t0);
Texture2D<float> ink : register(t1);
Texture2D<float4> drawn : register(t2);
SamplerState smooth_ : register(s0);

struct In { float3 at : POSITION; float4 normal : NORMAL; float4 colour : COLOR; };
struct V {
    float4 position : SV_Position;
    float3 local : TEXCOORD0;
    float3 cab : TEXCOORD1;
    float3 normal : TEXCOORD2;
    float away : TEXCOORD3;
    nointerpolation float4 colour : COLOR;
};

V vs(In i) {
    V v;
    float4 cab = mul(to_cab, float4(i.at, 1));
    v.position = mul(cab_to_clip, cab);
    v.local = i.at;
    v.cab = cab.xyz;
    v.normal = mul((float3x3)to_cab, i.normal.xyz);
    v.away = v.position.w;
    v.colour = float4(pow(i.colour.rgb, 2.2), round(i.normal.w * 127));
    return v;
}

// What a shiny face mirrors in a cab: the dark floor, the windows' band, the pale roof.
float around(float3 r) {
    float band = smoothstep(-0.05, 0.25, r.y) * (1 - smoothstep(0.55, 0.85, r.y));
    return 0.06 + 0.95 * band + 0.30 * smoothstep(0.6, 1.0, r.y) + 0.10 * saturate(-r.y);
}

float4 ps(V v) : SV_Target {
    float open = cab_open(cab_depth, cab_size, cab_lens, v.position.xy * zoom.x + zoom.yz, v.away, 0.03);
    if (open <= 0.003) return 0;
    float3 n = normalize(v.normal);
    float3 e = normalize(eye.xyz - v.cab);
    if (dot(n, e) < 0) n = -n;
    int kind = (int)v.colour.a;
    float3 base = v.colour.rgb;
    // Each material's roughness and how much it mirrors.
    float rough = 0.55, mirror = 0.045;
    if (kind == 1) { rough = 0.42; mirror = 0.06; }
    if (kind == 2) { rough = 0.80; mirror = 0.03; }
    if (kind == 3) { rough = 0.12; mirror = 0.80; base *= 0.15; }
    if (kind == 7) { rough = 0.9; mirror = 0.01; }
    float3 key = normalize(float3(0.25, 0.80, 0.52)), side = normalize(float3(-0.80, 0.30, 0.50));
    // At night the cab is all but black (owner 2026-12-25: it stayed light in the dark): the light falls off as
    // the evening's does, to a trace of it.
    float day = lerp(0.0025, 1.0, eye.w * eye.w);
    float3 sun = float3(1.0, 0.98, 0.95) * day, sky = float3(0.86, 0.93, 1.0) * day, warm = float3(1.0, 0.80, 0.55) * lcd.z;
    float up = n.y * 0.5 + 0.5;
    float3 light = sky * lerp(0.35, 0.85, up) + sun * saturate(dot(n, key)) * 0.95 + sky * saturate(dot(n, side)) * 0.40
        + warm * lerp(0.15, 0.6, up);
    float power = exp2(9.0 * (1 - rough) + 2.0);
    float gloss = (power + 8) / 26.0;
    float shine = pow(saturate(dot(n, normalize(key + e))), power) + 0.4 * pow(saturate(dot(n, normalize(side + e))), power);
    float edge = pow(1 - saturate(dot(n, e)), 5);
    float f = mirror + (1 - mirror) * edge * (1 - rough) * 0.55;
    float3 c = base * light + f * (around(reflect(-e, n)) * (sky + warm * 0.4) * lerp(1.0, 0.45, rough) + shine * gloss * sun * 0.8);
    // The microphone's shade on the radio under it.
    float3 under = v.cab - mic.xyz;
    if (kind <= 1 && mic.w > 0) c *= 1 - 0.6 * mic.w * exp(-dot(under, under) / 0.0024) * saturate(up * 1.6 - 0.6);
    // The display's light on what's round it.
    float3 glow = float3(1.0, 0.13, 0.015);
    if (kind == 5) {
        float2 at = float2((v.local.x + 0.0375) / 0.069, (0.01105 - v.local.y) / 0.0245);
        float dark = ink.Sample(smooth_, at);
        float shade = ink.Sample(smooth_, at - float2(0.004, 0.010));
        float lamp = lcd.x;
        float3 lit = glow * lamp * (0.82 + 0.18 * (1 - 2 * abs(at.y - 0.5))) * 0.95;
        float3 plate = lamp > 0 ? float3(0.42, 0.13, 0.05) : float3(0.060, 0.058, 0.050);
        c = plate * light * 0.55 + lit;
        if (lamp > 0) c *= (1 - 0.90 * dark) * (1 - 0.16 * shade);
        c += 0.03 * around(reflect(-e, n)) * sky;
    }
    if (kind == 6) c = lcd.x > 0 && lcd.y > 0 ? float3(0.12, 1.0, 0.22) : float3(0.01, 0.05, 0.015) * light + shine * 0.2 * sun;
    if (kind == 4) c = base * light * 0.95 + base * glow * 1.4 * part.y * lcd.x * (1 - eye.w * 0.85);
    // Under the mouse.
    c += part.x * (base * 0.8 + float3(0.055, 0.030, 0.012));
    c = pow(saturate(c / (1 + max(0, max(c.r, max(c.g, c.b)) - 0.9) * 0.5)), 1 / 2.2);
    return float4(c * open, open);
}

float4 over_vs(uint i : SV_VertexID) : SV_Position {
    return float4(i == 1 ? 3 : -1, i == 2 ? 3 : -1, 0, 1);
}

// The game's picture, magnified (drawn is a copy of it here).
float4 zoom_ps(float4 position : SV_Position) : SV_Target {
    float2 size;
    drawn.GetDimensions(size.x, size.y);
    return float4(drawn.SampleLevel(smooth_, (position.xy * zoom.x + zoom.yz) / size, 0).rgb, 1);
}

float4 over_ps(float4 position : SV_Position) : SV_Target {
    float4 c = drawn.Load(int3(position.xy, 0));
    if (cursor.z > 0) {
        float d = length(position.xy - cursor.xy) / cursor.w;
        float dot_ = 1 - smoothstep(0.28, 0.42, d);
        float ring = 1 - smoothstep(0.10, 0.22, abs(d - 0.85));
        float dim = (1 - smoothstep(0.42, 0.60, d)) * 0.7 + (1 - smoothstep(0.18, 0.36, abs(d - 0.85))) * 0.5;
        float a = saturate(max(dot_, ring) + dim);
        float3 paint = max(dot_, ring) * float3(1, 0.62, 0.30);
        c = float4(paint + c.rgb * (1 - a), a + c.a * (1 - a));
    }
    if (lcd.w > 0 && c.a > 0) c.rgb = pow(saturate(c.rgb / c.a), 2.2) * c.a;
    return c;
}
";

static SOURCE: LazyLock<String> = LazyLock::new(|| format!("{}{SHADERS}", crate::cab_depth::HLSL));

#[repr(C)]
#[derive(Clone, Copy)]
struct FrameNumbers {
    cab_to_clip: M4,
    cab: CabDepth,
    eye: [f32; 4],
    lcd: [f32; 4],
    mic: [f32; 4],
    cursor: [f32; 4],
    zoom: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy)]
struct PartNumbers {
    to_cab: M4,
    part: [f32; 4],
}

/// What to draw this frame.
pub struct Scene {
    pub cab_to_clip: M4,
    pub eye: V3,
    /// The day's light and the cab's lamp, 0..1.
    pub day: f32,
    pub lamp: f32,
    /// The display's light, 0..1 (0 with no power).
    pub bright: f32,
    pub sending: bool,
    /// Where each of the model's parts is in the cab, whether it's under the mouse, and its letters lit.
    pub parts: Vec<(M4, bool, bool)>,
    /// The microphone's middle, and how near its rest (1 there).
    pub mic: (V3, f32),
    pub cord: Vec<Vertex>,
    pub cursor: Option<[f32; 2]>,
    /// The game's own pixel of one here: times the first, plus the next two (1, 0, 0: not magnified).
    pub zoom: [f32; 3],
}

struct Target {
    size: (u32, u32),
    many: ID3D11Texture2D,
    many_view: ID3D11RenderTargetView,
    depth: ID3D11DepthStencilView,
    one: ID3D11Texture2D,
    one_view: ID3D11ShaderResourceView,
}

pub struct Drawing {
    pub device: ID3D11Device,
    vertex: ID3D11VertexShader,
    pixel: ID3D11PixelShader,
    over_vertex: ID3D11VertexShader,
    over_pixel: ID3D11PixelShader,
    zoom_pixel: ID3D11PixelShader,
    /// The game's picture copied to be magnified (its size and format), and whether this frame's is in it.
    picture: Option<(u32, u32, DXGI_FORMAT, ID3D11Texture2D, ID3D11ShaderResourceView)>,
    magnify: bool,
    layout: ID3D11InputLayout,
    model: ID3D11Buffer,
    cord: ID3D11Buffer,
    frame: ID3D11Buffer,
    part: ID3D11Buffer,
    deeper: ID3D11DepthStencilState,
    flat: ID3D11DepthStencilState,
    blend: ID3D11BlendState,
    rasterizer: ID3D11RasterizerState,
    sampler: ID3D11SamplerState,
    ink: ID3D11Texture2D,
    ink_view: ID3D11ShaderResourceView,
    inked: Option<lcd::Said>,
    target: Option<Target>,
}

fn compile(entry: PCSTR, target: PCSTR) -> Result<ID3DBlob> {
    let source = SOURCE.as_bytes();
    if let Some(blob) = crate::shaders::cached(source, entry, target) {
        return Ok(blob);
    }
    let (mut blob, mut wrong) = (None, None);
    // SAFETY: the source and the names live through the call.
    let done = unsafe {
        D3DCompile(source.as_ptr().cast(), source.len(), None, None, None, entry, target, 0, 0, &mut blob, Some(&mut wrong))
    };
    if let Err(e) = done {
        let said = wrong.map(|w: ID3DBlob| {
            // SAFETY: the blob's own bytes, while it's alive.
            unsafe { String::from_utf8_lossy(std::slice::from_raw_parts(w.GetBufferPointer().cast::<u8>(), w.GetBufferSize())).into_owned() }
        });
        crate::log!("radio px: shader: {}", said.unwrap_or_default());
        return Err(e);
    }
    let blob = blob.ok_or_else(Error::empty)?;
    crate::shaders::keep(source, entry, target, &blob);
    Ok(blob)
}

impl Drawing {
    pub fn new(device: &ID3D11Device) -> Result<Self> {
        // SAFETY: plain resource creation on a live device, every pointer to something alive through its call.
        unsafe {
            let bytes = |b: &ID3DBlob| std::slice::from_raw_parts(b.GetBufferPointer().cast::<u8>(), b.GetBufferSize()).to_vec();
            let made = Error::empty;
            let vs = bytes(&compile(s!("vs"), s!("vs_5_0"))?);
            let (mut vertex, mut over_vertex, mut pixel, mut over_pixel) = (None, None, None, None);
            device.CreateVertexShader(&vs, None, Some(&mut vertex))?;
            device.CreateVertexShader(&bytes(&compile(s!("over_vs"), s!("vs_5_0"))?), None, Some(&mut over_vertex))?;
            device.CreatePixelShader(&bytes(&compile(s!("ps"), s!("ps_5_0"))?), None, Some(&mut pixel))?;
            device.CreatePixelShader(&bytes(&compile(s!("over_ps"), s!("ps_5_0"))?), None, Some(&mut over_pixel))?;
            let mut zoom_pixel = None;
            device.CreatePixelShader(&bytes(&compile(s!("zoom_ps"), s!("ps_5_0"))?), None, Some(&mut zoom_pixel))?;
            let element = |name, format, at| D3D11_INPUT_ELEMENT_DESC {
                SemanticName: name,
                SemanticIndex: 0,
                Format: format,
                InputSlot: 0,
                AlignedByteOffset: at,
                InputSlotClass: D3D11_INPUT_PER_VERTEX_DATA,
                InstanceDataStepRate: 0,
            };
            let mut layout = None;
            device.CreateInputLayout(
                &[
                    element(s!("POSITION"), DXGI_FORMAT_R32G32B32_FLOAT, 0),
                    element(s!("NORMAL"), DXGI_FORMAT_R8G8B8A8_SNORM, 12),
                    element(s!("COLOR"), DXGI_FORMAT_R8G8B8A8_UNORM, 16),
                ],
                &vs,
                Some(&mut layout),
            )?;
            let vertices = &MODEL.vertices;
            let mut model = None;
            device.CreateBuffer(
                &D3D11_BUFFER_DESC {
                    ByteWidth: size_of_val(vertices.as_slice()) as u32,
                    Usage: D3D11_USAGE_IMMUTABLE,
                    BindFlags: D3D11_BIND_VERTEX_BUFFER.0 as u32,
                    ..Default::default()
                },
                Some(&D3D11_SUBRESOURCE_DATA { pSysMem: vertices.as_ptr().cast(), ..Default::default() }),
                Some(&mut model),
            )?;
            let changing = |size: usize, bind: D3D11_BIND_FLAG| -> Result<ID3D11Buffer> {
                let mut buffer = None;
                device.CreateBuffer(
                    &D3D11_BUFFER_DESC {
                        ByteWidth: size as u32,
                        Usage: D3D11_USAGE_DYNAMIC,
                        BindFlags: bind.0 as u32,
                        CPUAccessFlags: D3D11_CPU_ACCESS_WRITE.0 as u32,
                        ..Default::default()
                    },
                    None,
                    Some(&mut buffer),
                )?;
                buffer.ok_or_else(Error::empty)
            };
            let depth_state = |on: bool| -> Result<ID3D11DepthStencilState> {
                let mut state = None;
                device.CreateDepthStencilState(
                    &D3D11_DEPTH_STENCIL_DESC {
                        DepthEnable: on.into(),
                        DepthWriteMask: if on { D3D11_DEPTH_WRITE_MASK_ALL } else { D3D11_DEPTH_WRITE_MASK_ZERO },
                        // The game's lens has the near at 1.
                        DepthFunc: D3D11_COMPARISON_GREATER_EQUAL,
                        ..Default::default()
                    },
                    Some(&mut state),
                )?;
                state.ok_or_else(Error::empty)
            };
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
                    DepthClipEnable: false.into(),
                    MultisampleEnable: true.into(),
                    ..Default::default()
                },
                Some(&mut rasterizer),
            )?;
            let mut sampler = None;
            device.CreateSamplerState(
                &D3D11_SAMPLER_DESC {
                    Filter: D3D11_FILTER_ANISOTROPIC,
                    MaxAnisotropy: 8,
                    AddressU: D3D11_TEXTURE_ADDRESS_CLAMP,
                    AddressV: D3D11_TEXTURE_ADDRESS_CLAMP,
                    AddressW: D3D11_TEXTURE_ADDRESS_CLAMP,
                    MaxLOD: f32::MAX,
                    MipLODBias: -0.4,
                    ..Default::default()
                },
                Some(&mut sampler),
            )?;
            let (mut ink, mut ink_view) = (None, None);
            device.CreateTexture2D(
                &D3D11_TEXTURE2D_DESC {
                    Width: lcd::WIDTH as u32,
                    Height: lcd::HEIGHT as u32,
                    MipLevels: 0,
                    ArraySize: 1,
                    Format: DXGI_FORMAT_R8_UNORM,
                    SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                    Usage: D3D11_USAGE_DEFAULT,
                    BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
                    ..Default::default()
                },
                None,
                Some(&mut ink),
            )?;
            let ink: ID3D11Texture2D = ink.ok_or_else(made)?;
            device.CreateShaderResourceView(&ink, None, Some(&mut ink_view))?;
            Ok(Self {
                device: device.clone(),
                vertex: vertex.ok_or_else(made)?,
                pixel: pixel.ok_or_else(made)?,
                over_vertex: over_vertex.ok_or_else(made)?,
                over_pixel: over_pixel.ok_or_else(made)?,
                zoom_pixel: zoom_pixel.ok_or_else(made)?,
                picture: None,
                magnify: false,
                layout: layout.ok_or_else(made)?,
                model: model.ok_or_else(made)?,
                cord: changing(CORD_MOST * size_of::<Vertex>(), D3D11_BIND_VERTEX_BUFFER)?,
                frame: changing(size_of::<FrameNumbers>(), D3D11_BIND_CONSTANT_BUFFER)?,
                part: changing(size_of::<PartNumbers>(), D3D11_BIND_CONSTANT_BUFFER)?,
                deeper: depth_state(true)?,
                flat: depth_state(false)?,
                blend: blend.ok_or_else(made)?,
                rasterizer: rasterizer.ok_or_else(made)?,
                sampler: sampler.ok_or_else(made)?,
                ink,
                ink_view: ink_view.ok_or_else(made)?,
                inked: None,
                target: None,
            })
        }
    }

    fn target(&mut self, size: (u32, u32)) -> Result<()> {
        if self.target.as_ref().is_some_and(|t| t.size == size) {
            return Ok(());
        }
        self.target = None;
        // Smoothed less on a very big picture: its pixels are small, and the memory isn't.
        let samples = if u64::from(size.0) * u64::from(size.1) > 4_000_000 { 2 } else { 4 };
        // SAFETY: plain resource creation on a live device.
        unsafe {
            let texture = |format, samples, bind: i32| -> Result<ID3D11Texture2D> {
                let mut texture = None;
                self.device.CreateTexture2D(
                    &D3D11_TEXTURE2D_DESC {
                        Width: size.0,
                        Height: size.1,
                        MipLevels: 1,
                        ArraySize: 1,
                        Format: format,
                        SampleDesc: DXGI_SAMPLE_DESC { Count: samples, Quality: 0 },
                        Usage: D3D11_USAGE_DEFAULT,
                        BindFlags: bind as u32,
                        ..Default::default()
                    },
                    None,
                    Some(&mut texture),
                )?;
                texture.ok_or_else(Error::empty)
            };
            let many = texture(DXGI_FORMAT_R8G8B8A8_UNORM, samples, D3D11_BIND_RENDER_TARGET.0)?;
            let deep = texture(DXGI_FORMAT_D32_FLOAT, samples, D3D11_BIND_DEPTH_STENCIL.0)?;
            let one = texture(DXGI_FORMAT_R8G8B8A8_UNORM, 1, D3D11_BIND_SHADER_RESOURCE.0)?;
            let (mut many_view, mut depth, mut one_view) = (None, None, None);
            self.device.CreateRenderTargetView(&many, None, Some(&mut many_view))?;
            self.device.CreateDepthStencilView(&deep, None, Some(&mut depth))?;
            self.device.CreateShaderResourceView(&one, None, Some(&mut one_view))?;
            self.target = Some(Target {
                size,
                many,
                many_view: many_view.ok_or_else(Error::empty)?,
                depth: depth.ok_or_else(Error::empty)?,
                one,
                one_view: one_view.ok_or_else(Error::empty)?,
            });
        }
        Ok(())
    }

    /// The game's picture copied, to be drawn magnified under the radio.
    ///
    /// # Safety
    /// `back` is this drawing's device's, on its render thread.
    unsafe fn copy_picture(&mut self, context: &ID3D11DeviceContext, back: &ID3D11Texture2D) -> Result<()> {
        // SAFETY: as the caller says; the copy has the picture's own size and format.
        unsafe {
            let mut desc = D3D11_TEXTURE2D_DESC::default();
            back.GetDesc(&mut desc);
            if !self.picture.as_ref().is_some_and(|p| (p.0, p.1, p.2) == (desc.Width, desc.Height, desc.Format)) {
                let copy = D3D11_TEXTURE2D_DESC {
                    MipLevels: 1,
                    ArraySize: 1,
                    Usage: D3D11_USAGE_DEFAULT,
                    BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
                    CPUAccessFlags: 0,
                    MiscFlags: 0,
                    ..desc
                };
                let (mut made, mut view) = (None, None);
                self.device.CreateTexture2D(&copy, None, Some(&mut made))?;
                let made: ID3D11Texture2D = made.ok_or_else(Error::empty)?;
                self.device.CreateShaderResourceView(&made, None, Some(&mut view))?;
                self.picture = Some((desc.Width, desc.Height, desc.Format, made, view.ok_or_else(Error::empty)?));
            }
            if let Some(picture) = &self.picture {
                context.CopyResource(&picture.3, back);
                self.magnify = true;
            }
        }
        Ok(())
    }

    /// Over the game's picture.
    ///
    /// # Safety
    /// The game's live swap chain, of this drawing's device, on its render thread.
    pub unsafe fn draw(&mut self, swapchain: &IDXGISwapChain, scene: &Scene, said: &lcd::Said, projection: &M4) -> Result<()> {
        // SAFETY: as the caller says; the game's state is put back as it was when `_kept` goes.
        unsafe {
            let context = self.device.GetImmediateContext()?;
            let back: ID3D11Texture2D = swapchain.GetBuffer(0)?;
            let mut desc = D3D11_TEXTURE2D_DESC::default();
            back.GetDesc(&mut desc);
            let mut over = None;
            self.device.CreateRenderTargetView(&back, None, Some(&mut over))?;
            let over = over.ok_or_else(Error::empty)?;
            let linear = crate::handset::view_format(desc.Format) == DXGI_FORMAT_B8G8R8A8_UNORM_SRGB;
            let _kept = crate::d3d::D3dStateGuard::save(&context);
            if scene.zoom[0] < 0.999 && desc.SampleDesc.Count == 1 {
                self.copy_picture(&context, &back)?;
            }
            let cab = crate::cab_depth::this_frame(desc.Width as f32, desc.Height as f32, projection);
            self.render(&context, &over, (desc.Width, desc.Height), linear, scene, said, cab)
        }
    }

    /// # Safety
    /// The context is this drawing's device's, on its thread; its state is changed.
    #[allow(clippy::too_many_arguments)]
    unsafe fn render(
        &mut self,
        context: &ID3D11DeviceContext,
        over: &ID3D11RenderTargetView,
        size: (u32, u32),
        linear: bool,
        scene: &Scene,
        said: &lcd::Said,
        cab: Option<(CabDepth, ID3D11ShaderResourceView)>,
    ) -> Result<()> {
        self.target(size)?;
        // SAFETY: live objects of one device; the copies stay within each buffer's own size.
        unsafe {
            if self.inked != Some(*said) {
                for (level, (w, _, ink)) in lcd::draw(said).into_iter().enumerate() {
                    context.UpdateSubresource(&self.ink, level as u32, None, ink.as_ptr().cast(), w as u32, 0);
                }
                self.inked = Some(*said);
            }
            let Some(target) = &self.target else { return Err(Error::empty()) };
            let (numbers, depth) = cab.map_or((CabDepth::default(), None), |(n, d)| (n, Some(d)));
            let flag = |on: bool| f32::from(u8::from(on));
            let cursor = scene.cursor.unwrap_or_default();
            fill(context, &self.frame, &[FrameNumbers {
                cab_to_clip: scene.cab_to_clip,
                cab: numbers,
                eye: [scene.eye[0], scene.eye[1], scene.eye[2], scene.day],
                lcd: [scene.bright, flag(scene.sending), scene.lamp, flag(linear)],
                mic: [scene.mic.0[0], scene.mic.0[1], scene.mic.0[2], scene.mic.1],
                cursor: [cursor[0], cursor[1], flag(scene.cursor.is_some()), size.1 as f32 * 0.010],
                zoom: [scene.zoom[0], scene.zoom[1], scene.zoom[2], 0.0],
            }])?;
            let cord = &scene.cord[..scene.cord.len().min(CORD_MOST) / 3 * 3];
            fill(context, &self.cord, cord)?;
            let view = D3D11_VIEWPORT { Width: size.0 as f32, Height: size.1 as f32, MaxDepth: 1.0, ..Default::default() };
            if let Some(picture) = self.picture.as_ref().filter(|_| std::mem::take(&mut self.magnify)) {
                context.OMSetRenderTargets(Some(&[Some(over.clone())]), None);
                context.OMSetDepthStencilState(&self.flat, 0);
                context.OMSetBlendState(None, None, u32::MAX);
                context.RSSetViewports(Some(&[view]));
                context.RSSetState(&self.rasterizer);
                context.IASetInputLayout(None);
                context.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
                context.VSSetShader(&self.over_vertex, None);
                context.PSSetShader(&self.zoom_pixel, None);
                context.PSSetConstantBuffers(0, Some(&[Some(self.frame.clone())]));
                context.PSSetSamplers(0, Some(&[Some(self.sampler.clone())]));
                context.PSSetShaderResources(0, Some(&[None, None, Some(picture.4.clone())]));
                context.Draw(3, 0);
                context.PSSetShaderResources(0, Some(&[None, None, None]));
            }
            context.ClearRenderTargetView(&target.many_view, &[0.0; 4]);
            context.ClearDepthStencilView(&target.depth, D3D11_CLEAR_DEPTH.0 as u32, 0.0, 0);
            context.OMSetRenderTargets(Some(&[Some(target.many_view.clone())]), &target.depth);
            context.OMSetDepthStencilState(&self.deeper, 0);
            context.OMSetBlendState(None, None, u32::MAX);
            context.RSSetViewports(Some(&[view]));
            context.RSSetState(&self.rasterizer);
            context.IASetInputLayout(&self.layout);
            context.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            context.VSSetShader(&self.vertex, None);
            context.PSSetShader(&self.pixel, None);
            let buffers = [Some(self.frame.clone()), Some(self.part.clone())];
            context.VSSetConstantBuffers(0, Some(&buffers));
            context.PSSetConstantBuffers(0, Some(&buffers));
            context.PSSetShaderResources(0, Some(&[depth, Some(self.ink_view.clone()), None]));
            context.PSSetSamplers(0, Some(&[Some(self.sampler.clone())]));
            let (stride, zero) = (size_of::<Vertex>() as u32, 0u32);
            context.IASetVertexBuffers(0, 1, Some(&Some(self.model.clone())), Some(&stride), Some(&zero));
            for (part, (to_cab, hover, lit)) in MODEL.parts.iter().zip(&scene.parts) {
                fill(context, &self.part, &[PartNumbers { to_cab: *to_cab, part: [flag(*hover), flag(*lit), 0.0, 0.0] }])?;
                context.Draw(part.count, part.first);
            }
            if !cord.is_empty() {
                fill(context, &self.part, &[PartNumbers { to_cab: moved([0.0; 3]), part: [0.0; 4] }])?;
                context.IASetVertexBuffers(0, 1, Some(&Some(self.cord.clone())), Some(&stride), Some(&zero));
                context.Draw(cord.len() as u32, 0);
            }
            context.OMSetRenderTargets(Some(&[Some(over.clone())]), None);
            context.ResolveSubresource(&target.one, 0, &target.many, 0, DXGI_FORMAT_R8G8B8A8_UNORM);
            context.OMSetDepthStencilState(&self.flat, 0);
            context.OMSetBlendState(&self.blend, None, u32::MAX);
            context.IASetInputLayout(None);
            context.VSSetShader(&self.over_vertex, None);
            context.PSSetShader(&self.over_pixel, None);
            context.PSSetShaderResources(0, Some(&[None, None, Some(target.one_view.clone())]));
            context.Draw(3, 0);
            context.PSSetShaderResources(0, Some(&[None, None, None]));
        }
        Ok(())
    }
}

/// `what` written over the whole of a changing buffer.
///
/// # Safety
/// The buffer is the context's device's, made to change, and holds `what`.
unsafe fn fill<T: Copy>(context: &ID3D11DeviceContext, buffer: &ID3D11Buffer, what: &[T]) -> Result<()> {
    let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
    // SAFETY: as the caller says.
    unsafe {
        context.Map(buffer, 0, D3D11_MAP_WRITE_DISCARD, 0, Some(&mut mapped))?;
        std::ptr::copy_nonoverlapping(what.as_ptr(), mapped.pData.cast::<T>(), what.len());
        context.Unmap(buffer, 0);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_WARP;

    /// The whole of it drawn on Windows' own software device (`RADIO_PX_DUMP`: the pictures, raw, into that folder).
    #[test]
    fn the_radio_is_drawn_and_goes_behind_the_wheel() {
        let (w, h) = (1280u32, 720u32);
        // SAFETY: a device of this test's own.
        unsafe {
            let (mut device, mut context) = (None, None);
            D3D11CreateDevice(None, D3D_DRIVER_TYPE_WARP, Default::default(), D3D11_CREATE_DEVICE_FLAG(0), None, D3D11_SDK_VERSION, Some(&mut device), None, Some(&mut context)).unwrap();
            let (device, context): (ID3D11Device, ID3D11DeviceContext) = (device.unwrap(), context.unwrap());
            let mut drawing = Drawing::new(&device).unwrap();
            let texture = |format, usage, bind: i32, cpu: i32, data: Option<&[f32]>| {
                let mut made = None;
                let init = data.map(|d| D3D11_SUBRESOURCE_DATA { pSysMem: d.as_ptr().cast(), SysMemPitch: w * 4, SysMemSlicePitch: 0 });
                device.CreateTexture2D(&D3D11_TEXTURE2D_DESC { Width: w, Height: h, MipLevels: 1, ArraySize: 1, Format: format, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: usage, BindFlags: bind as u32, CPUAccessFlags: cpu as u32, ..Default::default() }, init.as_ref().map(|i| i as *const _), Some(&mut made)).unwrap();
                made.unwrap()
            };
            let picture: ID3D11Texture2D = texture(DXGI_FORMAT_R8G8B8A8_UNORM, D3D11_USAGE_DEFAULT, D3D11_BIND_RENDER_TARGET.0, 0, None);
            let staging: ID3D11Texture2D = texture(DXGI_FORMAT_R8G8B8A8_UNORM, D3D11_USAGE_STAGING, 0, D3D11_CPU_ACCESS_READ.0, None);
            let mut over = None;
            device.CreateRenderTargetView(&picture, None, Some(&mut over)).unwrap();
            let over = over.unwrap();
            // The wheel: the left third, 0.2 m away.
            let depths: Vec<f32> = (0..w * h).map(|i| if i % w < w / 3 { 0.9 + (0.1 / 0.2 - 0.0066) * 0.1 } else { 0.5 }).collect();
            let wheel: ID3D11Texture2D = texture(DXGI_FORMAT_R32_FLOAT, D3D11_USAGE_DEFAULT, D3D11_BIND_SHADER_RESOURCE.0, 0, Some(&depths));
            let mut wheel_view = None;
            device.CreateShaderResourceView(&wheel, None, Some(&mut wheel_view)).unwrap();
            let lens = |zoom: f32| -> M4 { [[0.943 * zoom, 0.0, 0.0, 0.0], [0.0, 1.676 * zoom, 0.0, 0.0], [0.0, 0.0, 0.0066, 0.1], [0.0, 0.0, -1.0, 0.0]] };
            let numbers = crate::cab_depth::numbers(w as f32, h as f32, (w, h), 0.9, &lens(1.8));
            let mut look = |name: &str, day: f32, held: f32, behind: bool| {
                let lens = |_: f32| lens(if held > 0.5 { 1.0 } else { 1.8 });
                let radio = placed([0.0, -0.06, -0.46], 0.35, 0.42, 0.0, 1.0);
                let (scene, said) = super::super::test_scene(&radio, &lens(1.8), day, held);
                context.ClearRenderTargetView(&over, &[0.42 * day, 0.45 * day, 0.5 * day, 1.0]);
                let cab = behind.then(|| (numbers, wheel_view.clone().unwrap()));
                drawing.render(&context, &over, (w, h), false, &scene, &said, cab).unwrap();
                context.CopyResource(&staging, &picture);
                let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
                context.Map(&staging, 0, D3D11_MAP_READ, 0, Some(&mut mapped)).unwrap();
                let mut bytes = Vec::new();
                for y in 0..h {
                    bytes.extend_from_slice(std::slice::from_raw_parts((mapped.pData as *const u8).add((y * mapped.RowPitch) as usize), w as usize * 4));
                }
                context.Unmap(&staging, 0);
                if let Ok(folder) = std::env::var("RADIO_PX_DUMP") {
                    std::fs::write(format!("{folder}/{name}.rgba"), &bytes).unwrap();
                }
                bytes
            };
            let orange = |bytes: &[u8]| bytes.chunks(4).filter(|p| p[0] > 180 && p[1] < 150 && p[2] < 110).count();
            let day = look("dia", 1.0, 0.0, false);
            assert!(orange(&day) > 5_000, "the display lit: {}", orange(&day));
            look("noite", 0.0, 0.0, false);
            look("falando", 1.0, 1.0, false);
            let hidden = look("volante", 1.0, 0.0, true);
            let left = |b: &[u8]| (0..h).flat_map(|y| (0..w / 3 - 2).map(move |x| ((y * w + x) * 4) as usize)).filter(|i| b[*i] != b[0]).count();
            // Magnified twice about the middle: the picture's left quarter-line lands on the edge, the bars twice as wide.
            let bars: Vec<f32> = (0..w * h).map(|i| f32::from_bits(if i % w < w * 3 / 8 { 0xFF00_00FF } else { 0xFF00_FF00 })).collect();
            let game: ID3D11Texture2D = texture(DXGI_FORMAT_R8G8B8A8_UNORM, D3D11_USAGE_DEFAULT, D3D11_BIND_SHADER_RESOURCE.0, 0, Some(&bars));
            let radio = placed([0.0, -0.06, 0.5], 0.0, 0.0, 0.0, 1.0);
            let (mut scene, said) = super::super::test_scene(&placed([0.0, -0.06, -0.46], 0.35, 0.42, 0.0, 1.0), &lens(1.8), 1.0, 0.0);
            scene.parts.iter_mut().for_each(|p| p.0 = radio);
            scene.cord.clear();
            scene.cursor = None;
            scene.zoom = [0.5, w as f32 * 0.25, h as f32 * 0.25];
            drawing.copy_picture(&context, &game).unwrap();
            drawing.render(&context, &over, (w, h), false, &scene, &said, None).unwrap();
            context.CopyResource(&staging, &picture);
            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            context.Map(&staging, 0, D3D11_MAP_READ, 0, Some(&mut mapped)).unwrap();
            let red = |x: u32| *(mapped.pData as *const u8).add((5 * mapped.RowPitch + x * 4) as usize) > 128;
            assert!(red(w / 4 - 4) && !red(w / 4 + 4), "magnified about the middle");
            context.Unmap(&staging, 0);
            assert!(left(&day) > 500 && left(&hidden) == 0, "behind the wheel: {} {}", left(&day), left(&hidden));
        }
    }
}
