//! What's eaten and drunk on foot, in the hand (`character::meals`): the backpack's things as the cab's hand holds them
//! (`cabine/itens.bin`), drawn over the finished picture, behind whatever the game's depth says is nearer (the
//! fingers), with a depth of its own for its own sides.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use windows::Win32::Graphics::Direct3D::D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::core::s;

use crate::cab_hands::{ITEM_VERTEX, Thing};
use crate::dirt_render::{M4, compile_shader, invert_m4};
use crate::hose_draw::{Scene, unit};
use crate::log;
use crate::till_screen;
use crate::frame::FrameSource;
use westplay_shared::shop_room::MONITOR;
use westplay_shared::needs::HAD_ITEMS;

type V3 = [f32; 3];
type M3 = [[f32; 3]; 3];

/// One in a hand this frame: which of [`HAD_ITEMS`], its place from `feet` in the world, the ways up it and to its side.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Item {
    pub item: usize,
    pub feet: [f64; 3],
    pub at: V3,
    pub up: V3,
    pub side: V3,
    /// Bites taken of it, and whether the last of it is gone (what's bitten; the rest is only empty).
    pub bites: usize,
    pub eaten: bool,
}

/// How high over the hand's middle the animations have the mouth (`come_bebe.py`): eating and drinking. A thing is put
/// so that its top comes there, as far as the hand still holds it.
pub(crate) const TO_MOUTH: [f32; 2] = [0.040, 0.066];
const SLIDES: f32 = 0.025;

static ITEMS: Mutex<[Option<(Instant, Vec<Item>)>; 3]> = Mutex::new([None, None, None]);
const FRESH: Duration = Duration::from_millis(400);

/// The things' files as they're read, by [`HAD_ITEMS`]: asked for, then there or not.
type Read = Option<Option<Arc<Thing>>>;
static READ: Mutex<[Read; HAD_ITEMS.len()]> = Mutex::new([const { None }; HAD_ITEMS.len()]);

/// This frame's: the player's own (0), the other players' (1), or what's in the player's basket (2).
pub(crate) fn set(whose: usize, items: Vec<Item>) {
    for item in &items {
        ask(item.item);
    }
    ITEMS.lock().unwrap_or_else(|e| e.into_inner())[whose] = (!items.is_empty()).then(|| (Instant::now(), items));
}

/// In a room with its own light, whatever the hour.
static INDOORS: AtomicBool = AtomicBool::new(false);
pub(crate) fn set_indoors(indoors: bool) {
    INDOORS.store(indoors, Ordering::Release);
}

pub(crate) fn is_on() -> bool {
    if till_screen::is_on() {
        return true;
    }
    ITEMS.lock().unwrap_or_else(|e| e.into_inner()).iter().flatten().any(|(when, _)| when.elapsed() < FRESH)
}

/// Read once, away from the game's thread.
fn ask(item: usize) {
    let Some(name) = HAD_ITEMS.get(item) else { return };
    let mut all = READ.lock().unwrap_or_else(|e| e.into_inner());
    if all[item].is_some() {
        return;
    }
    all[item] = Some(None);
    drop(all);
    let read = move || {
        let thing = crate::cab_hands::thing(name).map(Arc::new);
        log!("held on foot: {name} {}", if thing.is_some() { "ready" } else { "has no file" });
        READ.lock().unwrap_or_else(|e| e.into_inner())[item] = Some(thing);
    };
    let _ = std::thread::Builder::new().name("westplay-held".into()).spawn(read);
}

const SHADER: &str = r#"
cbuffer HeldCB : register(b0) {
    row_major float4x4 gProj;
    row_major float4x4 gInvProj;
    float4 gPlace[3];  // the thing's rows, from the eye
    float4 gViewport;  // 1/w, 1/h, zMin, zMax
    float4 gDepthInfo; // scale x, y, last x, y
    float4 gLight;     // toward it, w = the day's
    float4 gUp;        // w = 1 for a picture kept linear
    float4 gThing;     // shine, cut above this, how far it's slid along itself, w = 1 for a screen: its own light
    float4 gInside;    // its colour where bitten
};
Texture2D<float> gDepth : register(t0);
Texture2D gColour : register(t1);
SamplerState gSmooth : register(s0);

struct In { float3 pos : POSITION; float4 normal : NORMAL; float2 uv : TEXCOORD0; };
struct Out { float4 clip : SV_Position; float3 view : TEXCOORD0; float3 normal : TEXCOORD1; float2 uv : TEXCOORD2; float3 own : TEXCOORD3; };

Out HeldVS(In v) {
    Out o;
    float4 p = float4(v.pos + float3(0, 0, gThing.z), 1), n = float4(v.normal.xyz, 0);
    o.view = float3(dot(gPlace[0], p), dot(gPlace[1], p), dot(gPlace[2], p));
    o.normal = float3(dot(gPlace[0], n), dot(gPlace[1], n), dot(gPlace[2], n));
    o.clip = mul(gProj, float4(o.view, 1));
    o.clip.z = 0.05;  // nearer is more
    o.uv = v.uv; o.own = v.pos;
    return o;
}

float4 HeldPS(Out v, bool front : SV_IsFrontFace) : SV_Target {
    int2 px = clamp(int2(v.clip.xy * gDepthInfo.xy), int2(0, 0), int2(gDepthInfo.zw));
    float raw = gDepth.Load(int3(px, 0));
    if (raw > gViewport.z + 1e-6) {
        float2 at = v.clip.xy * gViewport.xy;
        float ndcZ = (raw - gViewport.z) / max(abs(gViewport.w - gViewport.z), 1e-4);
        float4 h = mul(gInvProj, float4(at.x * 2.0 - 1.0, 1.0 - at.y * 2.0, ndcZ, 1.0));
        // The fingers round it are nearer. (Nothing stands this near before the till's glass.)
        if (abs(h.w) > 1e-7 && v.view.z < h.z / h.w - (gThing.w > 0.5 ? 0.02 : 0.003)) discard;
    }
    float3 n = normalize(v.normal);
    float3 colour = gColour.Sample(gSmooth, v.uv).rgb;
    float3 eye = normalize(-v.view);
    float shine = gThing.x;
    if (gThing.w > 0.5) return float4(gUp.w < 0.5 ? pow(colour, 1.0 / 2.2) : colour, 1);
    if (gThing.y < 5.0) {
        // Bitten: gone above a line of teeth, its inside seen where it was cut.
        float2 q = v.own.xy * 260.0;
        float teeth = 0.0035 * sin(q.x * 1.3 + 1.7 * sin(q.y)) + 0.0022 * sin(q.y * 2.1 + q.x) - 16.0 * dot(v.own.xy, v.own.xy);
        if (v.own.z > gThing.y + teeth) discard;
        if (!front) {
            float grain = 0.82 + 0.18 * sin(q.x * 3.1 + sin(q.y * 4.3)) * sin(q.y * 3.7 + v.own.z * 900.0);
            colour = gInside.rgb * gInside.rgb * grain; n = normalize(eye + 0.6 * gUp.xyz); shine = 0;
        }
    }
    if (dot(n, eye) < 0) n = normalize(n - 1.02 * dot(n, eye) * eye);
    float key = saturate((dot(n, gLight.xyz) + 0.25) / 1.25);
    float sky = dot(n, gUp.xyz) * 0.5 + 0.5;
    float3 light = lerp(float3(0.20, 0.17, 0.15), float3(0.50, 0.54, 0.60), sky) + float3(0.78, 0.74, 0.67) * key;
    float bright = pow(saturate(dot(n, normalize(eye + gLight.xyz))), 48.0) * shine * 0.5;
    float3 seen = saturate((colour * light + bright) * gLight.w);
    if (gUp.w < 0.5) seen = pow(seen, 1.0 / 2.2);
    return float4(seen, 1);
}
"#;

#[repr(C)]
#[derive(Clone, Copy)]
struct Constants {
    proj: M4,
    inv_proj: M4,
    place: [[f32; 4]; 3],
    viewport: [f32; 4],
    depth_info: [f32; 4],
    light: [f32; 4],
    up: [f32; 4],
    thing: [f32; 4],
    inside: [f32; 4],
}

type Uploaded = (ID3D11Buffer, ID3D11Buffer, u32, ID3D11ShaderResourceView);

/// A lit screen in a room of the plugin's own, and where the room is: the till's, or the hotel room's computer / TV.
enum Screen {
    Till([f64; 3], till_screen::Shown),
    Computer([f64; 3], [f64; 7]),
}

struct Renderer {
    device: ID3D11Device,
    vs: ID3D11VertexShader,
    ps: ID3D11PixelShader,
    layout: ID3D11InputLayout,
    constants: ID3D11Buffer,
    solid: ID3D11BlendState,
    depth: ID3D11DepthStencilState,
    raster: ID3D11RasterizerState,
    smooth: ID3D11SamplerState,
    /// Its own depth, as large as the picture (its size, its samples).
    own_depth: Option<((u32, u32, u32), ID3D11DepthStencilView)>,
    kept: [Option<Uploaded>; HAD_ITEMS.len()],
    /// The till's screen (`till_screen`): its corners, and its picture with what it shows.
    panel: Option<([f64; 2], ID3D11Buffer, ID3D11Buffer)>,
    painted: Option<(till_screen::Shown, ID3D11ShaderResourceView)>,
    /// The hotel room's computer: the app's own frames, and the one drawn.
    frames: FrameSource,
    framed: Option<(ID3D11Texture2D, ID3D11ShaderResourceView)>,
}

// SAFETY: used only on the game's render thread, under `RENDERER`'s lock.
unsafe impl Send for Renderer {}

static RENDERER: Mutex<Option<Result<Renderer, ID3D11Device>>> = Mutex::new(None);

fn said(e: windows::core::Error) -> String {
    e.to_string()
}
const NOTHING: &str = "nothing made";

impl Renderer {
    fn new(device: &ID3D11Device) -> Result<Self, String> {
        let vs = compile_shader(SHADER, s!("HeldVS"), s!("vs_4_0"))?;
        let ps = compile_shader(SHADER, s!("HeldPS"), s!("ps_4_0"))?;
        // SAFETY: a live device; each blob's bytes are its own; every out-pointer is a local.
        unsafe {
            let bytes = |b: &windows::Win32::Graphics::Direct3D::ID3DBlob| std::slice::from_raw_parts(b.GetBufferPointer() as *const u8, b.GetBufferSize());
            let (mut v, mut p, mut layout, mut constants) = (None, None, None, None);
            device.CreateVertexShader(bytes(&vs), None, Some(&mut v)).map_err(said)?;
            device.CreatePixelShader(bytes(&ps), None, Some(&mut p)).map_err(said)?;
            let part = |name, format, at| D3D11_INPUT_ELEMENT_DESC {
                SemanticName: name,
                SemanticIndex: 0,
                Format: format,
                InputSlot: 0,
                AlignedByteOffset: at,
                InputSlotClass: D3D11_INPUT_PER_VERTEX_DATA,
                InstanceDataStepRate: 0,
            };
            let parts = [
                part(s!("POSITION"), DXGI_FORMAT_R32G32B32_FLOAT, 0),
                part(s!("NORMAL"), DXGI_FORMAT_R8G8B8A8_SNORM, 12),
                part(s!("TEXCOORD"), DXGI_FORMAT_R32G32_FLOAT, 16),
            ];
            device.CreateInputLayout(&parts, bytes(&vs), Some(&mut layout)).map_err(said)?;
            let desc = D3D11_BUFFER_DESC {
                ByteWidth: size_of::<Constants>() as u32,
                Usage: D3D11_USAGE_DEFAULT,
                BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32,
                ..Default::default()
            };
            device.CreateBuffer(&desc, None, Some(&mut constants)).map_err(said)?;
            let (mut solid, mut depth, mut raster, mut smooth) = (None, None, None, None);
            let mut desc = D3D11_BLEND_DESC::default();
            // (The picture's own alpha as the game left it.)
            desc.RenderTarget[0].RenderTargetWriteMask = 7;
            device.CreateBlendState(&desc, Some(&mut solid)).map_err(said)?;
            let desc = D3D11_DEPTH_STENCIL_DESC {
                DepthEnable: true.into(),
                DepthWriteMask: D3D11_DEPTH_WRITE_MASK_ALL,
                DepthFunc: D3D11_COMPARISON_GREATER,
                ..Default::default()
            };
            device.CreateDepthStencilState(&desc, Some(&mut depth)).map_err(said)?;
            let desc = D3D11_RASTERIZER_DESC {
                FillMode: D3D11_FILL_SOLID,
                CullMode: D3D11_CULL_NONE,
                FrontCounterClockwise: true.into(),
                DepthClipEnable: true.into(),
                ..Default::default()
            };
            device.CreateRasterizerState(&desc, Some(&mut raster)).map_err(said)?;
            let desc = D3D11_SAMPLER_DESC {
                Filter: D3D11_FILTER_ANISOTROPIC,
                AddressU: D3D11_TEXTURE_ADDRESS_WRAP,
                AddressV: D3D11_TEXTURE_ADDRESS_WRAP,
                AddressW: D3D11_TEXTURE_ADDRESS_WRAP,
                MaxAnisotropy: 4,
                MaxLOD: f32::MAX,
                ..Default::default()
            };
            device.CreateSamplerState(&desc, Some(&mut smooth)).map_err(said)?;
            Ok(Self {
                device: device.clone(),
                vs: v.ok_or(NOTHING)?,
                ps: p.ok_or(NOTHING)?,
                layout: layout.ok_or(NOTHING)?,
                constants: constants.ok_or(NOTHING)?,
                solid: solid.ok_or(NOTHING)?,
                depth: depth.ok_or(NOTHING)?,
                raster: raster.ok_or(NOTHING)?,
                smooth: smooth.ok_or(NOTHING)?,
                own_depth: None,
                kept: [const { None }; HAD_ITEMS.len()],
                panel: None,
                painted: None,
                frames: FrameSource::default(),
                framed: None,
            })
        }
    }

    /// The till's picture, painted again only when it shows something else.
    fn till(&mut self, shown: &till_screen::Shown) -> Result<ID3D11ShaderResourceView, String> {
        if self.painted.as_ref().is_none_or(|(kept, _)| kept != shown) {
            self.painted = Some((shown.clone(), till_screen::upload(&self.device, shown)?));
        }
        Ok(self.painted.as_ref().ok_or(NOTHING)?.1.clone())
    }

    /// The app's newest frame, if it has given one.
    ///
    /// # Safety
    /// The device's live immediate context, on its thread.
    unsafe fn frame(&mut self, context: &ID3D11DeviceContext) -> Result<Option<ID3D11ShaderResourceView>, String> {
        // SAFETY: the caller's contract.
        let Some((texture, _)) = (unsafe { self.frames.update(&self.device, context) }) else { return Ok(None) };
        if self.framed.as_ref().is_none_or(|(kept, _)| *kept != texture) {
            let desc = D3D11_SHADER_RESOURCE_VIEW_DESC {
                Format: DXGI_FORMAT_B8G8R8A8_UNORM_SRGB,
                ViewDimension: windows::Win32::Graphics::Direct3D::D3D_SRV_DIMENSION_TEXTURE2D,
                Anonymous: D3D11_SHADER_RESOURCE_VIEW_DESC_0 { Texture2D: D3D11_TEX2D_SRV { MostDetailedMip: 0, MipLevels: 1 } },
            };
            let mut view = None;
            // SAFETY: a live device and its own texture, typeless with one level (`FrameSource`).
            unsafe { self.device.CreateShaderResourceView(&texture, Some(&desc), Some(&mut view)) }.map_err(said)?;
            self.framed = Some((texture, view.ok_or(NOTHING)?));
        }
        Ok(self.framed.as_ref().map(|(_, view)| view.clone()))
    }

    /// The corners of a screen half as wide and as high as `half`.
    fn panel(&mut self, half: [f64; 2]) -> Result<(ID3D11Buffer, ID3D11Buffer), String> {
        if self.panel.as_ref().is_none_or(|(kept, ..)| *kept != half) {
            let [w, h] = half.map(|v| v as f32);
            let mut corners = Vec::with_capacity(4 * ITEM_VERTEX);
            for (x, y, u, v) in [(-w, -h, 0.0f32, 1.0f32), (w, -h, 1.0, 1.0), (w, h, 1.0, 0.0), (-w, h, 0.0, 0.0)] {
                [x, y, 0.0].iter().for_each(|c| corners.extend(c.to_le_bytes()));
                corners.extend([0u8, 0, 127, 0]);
                [u, v].iter().for_each(|c| corners.extend(c.to_le_bytes()));
            }
            let order: Vec<u8> = [0u16, 1, 2, 0, 2, 3].iter().flat_map(|i| i.to_le_bytes()).collect();
            let still = |data: &[u8], bind: D3D11_BIND_FLAG| {
                let desc = D3D11_BUFFER_DESC {
                    ByteWidth: data.len() as u32,
                    Usage: D3D11_USAGE_IMMUTABLE,
                    BindFlags: bind.0 as u32,
                    ..Default::default()
                };
                let first = D3D11_SUBRESOURCE_DATA { pSysMem: data.as_ptr().cast(), ..Default::default() };
                let mut made = None;
                // SAFETY: a live device; `data` as long as the description says, alive over the call.
                unsafe { self.device.CreateBuffer(&desc, Some(&first), Some(&mut made)) }.map_err(said)?;
                Ok::<_, String>(made.ok_or(NOTHING)?)
            };
            self.panel = Some((half, still(&corners, D3D11_BIND_VERTEX_BUFFER)?, still(&order, D3D11_BIND_INDEX_BUFFER)?));
        }
        self.panel.as_ref().map(|(_, corners, order)| (corners.clone(), order.clone())).ok_or(NOTHING.to_owned())
    }

    fn own_depth(&mut self, (width, height): (u32, u32), samples: DXGI_SAMPLE_DESC) -> Result<ID3D11DepthStencilView, String> {
        let size = (width, height, samples.Count);
        if let Some((_, view)) = self.own_depth.as_ref().filter(|(kept, _)| *kept == size) {
            return Ok(view.clone());
        }
        let desc = D3D11_TEXTURE2D_DESC {
            Width: width,
            Height: height,
            MipLevels: 1,
            ArraySize: 1,
            Format: DXGI_FORMAT_D32_FLOAT,
            SampleDesc: samples,
            Usage: D3D11_USAGE_DEFAULT,
            BindFlags: D3D11_BIND_DEPTH_STENCIL.0 as u32,
            ..Default::default()
        };
        let (mut texture, mut view) = (None, None);
        // SAFETY: a live device; the out-pointers are locals.
        unsafe {
            self.device.CreateTexture2D(&desc, None, Some(&mut texture)).map_err(said)?;
            self.device.CreateDepthStencilView(&texture.ok_or(NOTHING)?, None, Some(&mut view)).map_err(said)?;
        }
        let view = view.ok_or(NOTHING)?;
        self.own_depth = Some((size, view.clone()));
        Ok(view)
    }

    /// # Safety
    /// The device's live immediate context, on its thread; `target` a view of a picture of `size` and `samples`.
    #[allow(clippy::too_many_arguments)]
    unsafe fn draw(
        &mut self,
        context: &ID3D11DeviceContext,
        target: &ID3D11RenderTargetView,
        size: (u32, u32),
        samples: DXGI_SAMPLE_DESC,
        linear: bool,
        scene: &Scene<'_>,
        (rot, cam): (&M3, [f64; 3]),
        items: &[(Item, Arc<Thing>)],
        screen: Option<&Screen>,
    ) -> Result<(), String> {
        let Some(inv_proj) = invert_m4(&scene.proj) else { return Ok(()) };
        for (item, thing) in items {
            if self.kept[item.item].is_none() {
                self.kept[item.item] = Some(thing.upload(&self.device)?);
            }
        }
        // Drawn on the finished picture, already steadied by the game: without the lens's part of a pixel, another each frame
        // (as `float_screen`). The depth is read with the lens as it was.
        let mut lens = scene.proj;
        for row in &mut lens[..2] {
            if row[2].abs() < 0.02 {
                row[2] = 0.0;
            }
        }
        let screen = match screen {
            Some(Screen::Till(room, shown)) => Some((*room, MONITOR, self.till(shown)?)),
            // SAFETY: the caller's contract.
            Some(Screen::Computer(room, monitor)) => unsafe { self.frame(context) }?.map(|picture| (*room, *monitor, picture)),
            None => None,
        };
        let screen = match screen {
            Some((room, monitor, picture)) => Some((room, monitor, self.panel([monitor[5], monitor[6]])?, picture)),
            None => None,
        };
        let own_depth = self.own_depth(size, samples)?;
        let (width, height) = (size.0 as f32, size.1 as f32);
        let turn = |v: V3| -> V3 { std::array::from_fn(|i| (0..3).map(|k| rot[i][k] * v[k]).sum()) };
        let daylight = if INDOORS.load(Ordering::Acquire) { 0.9 } else { scene.daylight.clamp(0.0, 1.0) };
        let [light, up] = [unit([0.35, 0.85, 0.4]), [0.0, 1.0, 0.0]].map(turn);
        // SAFETY: the caller's contract; the game's state is put back by the guard.
        unsafe {
            let _state = crate::d3d::D3dStateGuard::save(context);
            context.ClearDepthStencilView(&own_depth, D3D11_CLEAR_DEPTH.0, 0.0, 0);
            context.RSSetViewports(Some(&[D3D11_VIEWPORT { Width: width, Height: height, MaxDepth: 1.0, ..Default::default() }]));
            context.OMSetRenderTargets(Some(&[Some(target.clone())]), &own_depth);
            context.OMSetBlendState(&self.solid, None, 0xFFFF_FFFF);
            context.OMSetDepthStencilState(&self.depth, 0);
            context.RSSetState(&self.raster);
            context.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            context.IASetInputLayout(&self.layout);
            context.VSSetShader(&self.vs, None);
            context.PSSetShader(&self.ps, None);
            context.VSSetConstantBuffers(0, Some(&[Some(self.constants.clone())]));
            context.PSSetConstantBuffers(0, Some(&[Some(self.constants.clone())]));
            context.PSSetSamplers(0, Some(&[Some(self.smooth.clone())]));
            let depth_info = [
                scene.depth_size.0 as f32 / width,
                scene.depth_size.1 as f32 / height,
                scene.depth_size.0.saturating_sub(1) as f32,
                scene.depth_size.1.saturating_sub(1) as f32,
            ];
            for (item, thing) in items {
                let Some((vertices, indices, count, picture)) = &self.kept[item.item] else { continue };
                if item.eaten && thing.is_bitten() {
                    continue;
                }
                let axes = axes(item);
                let from: V3 = std::array::from_fn(|i| (item.feet[i] - cam[i] + f64::from(item.at[i])) as f32);
                let (from, [x, y, z]) = (turn(from), axes.map(turn));
                // Behind the eye, or right before it.
                if from[2] > -0.15 {
                    continue;
                }
                let constants = Constants {
                    proj: lens,
                    inv_proj,
                    place: std::array::from_fn(|r| [x[r], y[r], z[r], from[r]]),
                    viewport: [1.0 / width, 1.0 / height, scene.z.0, scene.z.1],
                    depth_info,
                    light: [light[0], light[1], light[2], 0.12 + 0.88 * daylight],
                    up: [up[0], up[1], up[2], f32::from(u8::from(linear))],
                    thing: [thing.shine(), thing.left_after(item.bites), slid(item.item, thing.top()), 0.0],
                    inside: thing.inside(),
                };
                context.UpdateSubresource(&self.constants, 0, None, (&raw const constants).cast(), 0, 0);
                let (stride, offset) = (ITEM_VERTEX as u32, 0u32);
                context.IASetVertexBuffers(0, 1, Some(&Some(vertices.clone())), Some(&stride), Some(&offset));
                context.IASetIndexBuffer(indices, DXGI_FORMAT_R16_UINT, 0);
                context.PSSetShaderResources(0, Some(&[Some(scene.depth.clone()), Some(picture.clone())]));
                context.DrawIndexed(*count, 0, 0);
            }
            if let Some((room, monitor, (corners, order), picture)) = &screen {
                let (at, axes) = till_screen::placed(*monitor);
                let from = turn(std::array::from_fn(|i| (room[i] + at[i] - cam[i]) as f32));
                let [x, y, z] = axes.map(turn);
                if from[2] < -0.15 {
                    let constants = Constants {
                        proj: lens,
                        inv_proj,
                        place: std::array::from_fn(|r| [x[r], y[r], z[r], from[r]]),
                        viewport: [1.0 / width, 1.0 / height, scene.z.0, scene.z.1],
                        depth_info,
                        light: [light[0], light[1], light[2], 1.0],
                        up: [up[0], up[1], up[2], f32::from(u8::from(linear))],
                        // (Never bitten; its own light.)
                        thing: [0.0, 10.0, 0.0, 1.0],
                        inside: [0.0; 4],
                    };
                    context.UpdateSubresource(&self.constants, 0, None, (&raw const constants).cast(), 0, 0);
                    let (stride, offset) = (ITEM_VERTEX as u32, 0u32);
                    context.IASetVertexBuffers(0, 1, Some(&Some(corners.clone())), Some(&stride), Some(&offset));
                    context.IASetIndexBuffer(order, DXGI_FORMAT_R16_UINT, 0);
                    context.PSSetShaderResources(0, Some(&[Some(scene.depth.clone()), Some(picture.clone())]));
                    context.DrawIndexed(6, 0, 0);
                }
            }
            context.PSSetShaderResources(0, Some(&[None, None]));
            context.OMSetRenderTargets(Some(&[None]), None);
        }
        Ok(())
    }
}

/// Its side, its other side and the way up it, square to one another.
fn axes(item: &Item) -> [V3; 3] {
    let z = unit(item.up);
    let along: f32 = (0..3).map(|i| item.side[i] * z[i]).sum();
    let x = unit(std::array::from_fn(|i| item.side[i] - z[i] * along));
    [x, [z[1] * x[2] - z[2] * x[1], z[2] * x[0] - z[0] * x[2], z[0] * x[1] - z[1] * x[0]], z]
}

/// How far a thing whose top is at `top` is slid along itself for it to come to the mouth.
fn slid(item: usize, top: f32) -> f32 {
    let drinks = westplay_shared::needs::had_word(HAD_ITEMS[item]) & 0xF == westplay_shared::needs::HAD_DRINK;
    (TO_MOUTH[usize::from(drinks)] - top).clamp(-SLIDES, SLIDES)
}

/// Draws this frame's over the finished picture, seen from `camera`.
///
/// # Safety
/// The game's render thread inside Present; `context` is `device`'s immediate one, `target` a view of `picture`.
pub(crate) unsafe fn render(
    device: &ID3D11Device,
    context: &ID3D11DeviceContext,
    target: &ID3D11RenderTargetView,
    picture: &D3D11_TEXTURE2D_DESC,
    scene: &Scene<'_>,
    camera: (&M3, [f64; 3]),
) {
    let now: Vec<Item> = {
        let kept = ITEMS.lock().unwrap_or_else(|e| e.into_inner());
        kept.iter().flatten().filter(|(when, _)| when.elapsed() < FRESH).flat_map(|(_, items)| items.iter().copied()).collect()
    };
    let items: Vec<_> = {
        let read = READ.lock().unwrap_or_else(|e| e.into_inner());
        now.into_iter().filter_map(|item| Some((item, read.get(item.item)?.as_ref()?.as_ref()?.clone()))).collect()
    };
    till_screen::lens(scene.proj[1][1]);
    let screen = till_screen::now()
        .map(|(room, shown)| Screen::Till(room, shown))
        .or_else(|| till_screen::computer().map(|(room, monitor)| Screen::Computer(room, monitor)));
    if items.is_empty() && screen.is_none() {
        return;
    }
    let mut renderer = RENDERER.lock().unwrap_or_else(|e| e.into_inner());
    let same = match renderer.as_ref() {
        Some(Ok(made)) => made.device == *device,
        Some(Err(failed)) => failed == device,
        None => false,
    };
    if !same {
        *renderer = Some(Renderer::new(device).map_err(|error| {
            log!("held on foot: not drawn ({error})");
            device.clone()
        }));
    }
    let Some(Ok(made)) = renderer.as_mut() else { return };
    let linear = matches!(picture.Format, DXGI_FORMAT_R8G8B8A8_UNORM_SRGB | DXGI_FORMAT_B8G8R8A8_UNORM_SRGB);
    // SAFETY: the caller's contract.
    let drawn = unsafe { made.draw(context, target, (picture.Width, picture.Height), picture.SampleDesc, linear, scene, camera, &items, screen.as_ref()) };
    if let Err(error) = drawn {
        log!("held on foot: not drawn ({error})");
        *renderer = Some(Err(device.clone()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn its_sides_are_square_and_its_top_comes_to_the_mouth() {
        let item = Item { item: 0, feet: [0.0; 3], at: [0.0; 3], up: [0.1, 0.99, 0.0], side: [0.9, 0.2, 0.3], bites: 0, eaten: false };
        let [x, y, z] = axes(&item);
        let dot = |a: V3, b: V3| (0..3).map(|i| a[i] * b[i]).sum::<f32>();
        for (a, b) in [(x, y), (y, z), (z, x)] {
            assert!(dot(a, b).abs() < 1e-5);
        }
        // Right-handed: what's printed on it reads the right way.
        let cross = [x[1] * y[2] - x[2] * y[1], x[2] * y[0] - x[0] * y[2], x[0] * y[1] - x[1] * y[0]];
        assert!(dot(cross, z) > 0.999);
        assert!((slid(1, 0.087) + 0.021).abs() < 1e-6 && (slid(5, 0.044) + 0.004).abs() < 1e-6);
        assert_eq!(slid(9, 0.096), -SLIDES);
    }

    /// Pictures of everything in each hand, to look at (`HABITS_BMP=<folder>`): stood still and at the mouth.
    #[test]
    #[ignore]
    fn pictures() {
        const W: u32 = 960;
        const H: u32 = 540;
        let Ok(folder) = std::env::var("HABITS_BMP") else { return };
        let items: Vec<_> = (0..10)
            .map(|i| {
                let bites = if i >= 5 { i % 3 + 1 } else { 0 };
                let at = [(i % 5) as f32 * 0.16 - 0.32, 0.1 - (i / 5) as f32 * 0.2, -0.65];
                let item = Item { item: i, feet: [0.0; 3], at, up: [0.1, 0.95, 0.25], side: [-1.0, 0.0, 0.2], bites, eaten: false };
                (item, Arc::new(crate::cab_hands::thing(HAD_ITEMS[i]).expect(HAD_ITEMS[i])))
            })
            .collect();
        let seen = crate::hose_draw::tests::pictured::<W, H>([0.35, 0.38, 0.4], 50.0, |_, context, target, scene| {
            // SAFETY: the test's own device and picture.
            unsafe {
                let device = context.GetDevice().unwrap();
                let samples = DXGI_SAMPLE_DESC { Count: 1, Quality: 0 };
                let rot = crate::hose_draw::view_of(0.0, 0.0);
                Renderer::new(&device).unwrap().draw(context, target, (W, H), samples, false, scene, (&rot, [0.0; 3]), &items, None).unwrap();
            }
        });
        let mut file = format!("P6 {W} {H} 255\n").into_bytes();
        file.extend(seen.iter().flat_map(|p| [p[0], p[1], p[2]]));
        std::fs::write(std::path::Path::new(&folder).join("na_mao.ppm"), file).unwrap();
    }
}
