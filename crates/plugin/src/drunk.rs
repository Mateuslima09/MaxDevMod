//! The drunken view (owner 2026-12-30: "too much beer and they get drunk: not a tremble, that soft, swaying sight"): the
//! finished picture drawn again a little nearer, slowly rolling and drifting, bent in waves, doubled and blurred, as much
//! as the app says the driver had (`westplay_shared::needs::NeedsNow::drunk`). Only the picture: nothing here touches the
//! game's camera, the wheel or the pedals. Nothing under TruckersMP.

use std::ffi::c_void;
use std::sync::Mutex;
use std::time::Instant;

use windows::Win32::Graphics::Direct3D::Fxc::D3DCompile;
use windows::Win32::Graphics::Direct3D::{D3D_PRIMITIVE_TOPOLOGY_TRIANGLESTRIP, ID3DBlob};
use windows::Win32::Graphics::Direct3D11::{
    D3D11_BIND_CONSTANT_BUFFER, D3D11_BIND_SHADER_RESOURCE, D3D11_BUFFER_DESC, D3D11_CULL_NONE, D3D11_FILL_SOLID,
    D3D11_FILTER_MIN_MAG_MIP_LINEAR, D3D11_RASTERIZER_DESC, D3D11_SAMPLER_DESC, D3D11_TEXTURE_ADDRESS_CLAMP,
    D3D11_TEXTURE2D_DESC, D3D11_USAGE_DEFAULT, D3D11_VIEWPORT, ID3D11Buffer, ID3D11Device, ID3D11PixelShader,
    ID3D11RasterizerState, ID3D11SamplerState, ID3D11ShaderResourceView, ID3D11Texture2D, ID3D11VertexShader,
};
use windows::Win32::Graphics::Dxgi::IDXGISwapChain;
use windows::core::{Interface, PCSTR, s};

use crate::log;

/// Up to here (percent) nothing is seen: one beer.
const SOBER: f32 = 25.0;
/// The most it comes or goes in a second.
const COMES: f32 = 0.25;

const SHADERS: &str = r"
cbuffer Params : register(b0) {
    float2 shift;
    float roll;
    float zoom;
    float2 apart;
    float wave;
    float blur;
    float aspect;
    float time;
    float2 pad;
};
struct Vertex { float4 position : SV_Position; float2 uv : TEXCOORD0; };
Vertex vs(uint id : SV_VertexID) {
    float2 corner = float2(id & 1, id >> 1);
    Vertex v;
    v.position = float4(corner.x * 2 - 1, 1 - corner.y * 2, 0, 1);
    v.uv = corner;
    return v;
}
Texture2D picture : register(t0);
SamplerState smooth_sampler : register(s0);
float3 soft(float2 at, float much) {
    float3 sum = picture.Sample(smooth_sampler, at).rgb * 2;
    [unroll] for (int i = 0; i < 6; i++) {
        float2 way;
        sincos(i * 1.0472, way.y, way.x);
        sum += picture.Sample(smooth_sampler, at + way * much * float2(1 / aspect, 1)).rgb;
    }
    return sum / 8;
}
float4 ps(Vertex v) : SV_Target {
    float2 p = (v.uv - 0.5) * float2(aspect, 1);
    float from_middle = length(p);
    float c, si;
    sincos(roll, si, c);
    p = float2(p.x * c - p.y * si, p.x * si + p.y * c) * zoom / float2(aspect, 1);
    p += shift + wave * float2(sin(v.uv.y * 5 + time * 1.1), sin(v.uv.x * 4 + time * 0.9));
    float much = blur * (0.45 + 0.9 * from_middle);
    float2 at = p + 0.5;
    return float4(lerp(soft(at - apart, much), soft(at + apart, much), 0.42), 1);
}
";

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
struct Params {
    shift: [f32; 2],
    roll: f32,
    zoom: f32,
    apart: [f32; 2],
    wave: f32,
    blur: f32,
    aspect: f32,
    time: f32,
    pad: [f32; 2],
}

/// How the picture stands `t` seconds in, `much` drunk (0 to 1).
fn swaying(t: f32, much: f32, aspect: f32) -> Params {
    Params {
        shift: [0.012 * much * (t * 0.60).sin(), 0.010 * much * (t * 0.47 + 2.0).sin()],
        roll: much * (0.028 * (t * 0.55).sin() + 0.012 * (t * 0.31 + 1.0).sin()),
        zoom: 1.0 - much * (0.135 + 0.012 * (t * 0.43).sin()),
        apart: [much * (0.008 + 0.006 * (t * 0.70).sin()), much * 0.003 * (t * 0.52).sin()],
        wave: 0.006 * much,
        blur: much * (0.0030 + 0.0016 * (t * 0.50).sin()),
        aspect,
        time: t,
        pad: [0.0; 2],
    }
}

/// How much is seen of `level` (percent): nothing up to [`SOBER`].
fn seen(level: u8) -> f32 {
    ((f32::from(level) - SOBER) / (100.0 - SOBER)).clamp(0.0, 1.0).powf(0.8)
}

struct Made {
    device: ID3D11Device,
    vertex: ID3D11VertexShader,
    pixel: ID3D11PixelShader,
    constants: ID3D11Buffer,
    rasterizer: ID3D11RasterizerState,
    sampler: ID3D11SamplerState,
    copy: Option<(ID3D11Texture2D, ID3D11ShaderResourceView, D3D11_TEXTURE2D_DESC)>,
}

struct State {
    much: f32,
    last: Option<Instant>,
    time: f32,
    made: Option<Made>,
    failed: bool,
}

// SAFETY: used only on the game's render thread, through the mutex.
unsafe impl Send for State {}

static STATE: Mutex<State> = Mutex::new(State { much: 0.0, last: None, time: 0.0, made: None, failed: false });

fn compile(entry: PCSTR, target: PCSTR) -> windows::core::Result<ID3DBlob> {
    if let Some(blob) = crate::shaders::cached(SHADERS.as_bytes(), entry, target) {
        return Ok(blob);
    }
    let mut code = None;
    // SAFETY: `SHADERS` is static ASCII HLSL source; outputs into `code`.
    unsafe { D3DCompile(SHADERS.as_ptr().cast(), SHADERS.len(), None, None, None, entry, target, 0, 0, &mut code, None)? };
    let blob = code.ok_or_else(windows::core::Error::empty)?;
    crate::shaders::keep(SHADERS.as_bytes(), entry, target, &blob);
    Ok(blob)
}

fn bytes(blob: &ID3DBlob) -> &[u8] {
    // SAFETY: the blob owns its buffer of that many bytes for as long as it's borrowed.
    unsafe { std::slice::from_raw_parts(blob.GetBufferPointer().cast(), blob.GetBufferSize()) }
}

/// # Safety
/// `device` is the game's live device, on its render thread.
unsafe fn make(device: &ID3D11Device) -> windows::core::Result<Made> {
    // SAFETY: the caller's contract; every descriptor is local.
    unsafe {
        let (vs, ps) = (compile(s!("vs"), s!("vs_4_0"))?, compile(s!("ps"), s!("ps_4_0"))?);
        let (mut vertex, mut pixel, mut constants, mut rasterizer, mut sampler) = (None, None, None, None, None);
        device.CreateVertexShader(bytes(&vs), None, Some(&mut vertex))?;
        device.CreatePixelShader(bytes(&ps), None, Some(&mut pixel))?;
        let buffer = D3D11_BUFFER_DESC {
            ByteWidth: std::mem::size_of::<Params>() as u32,
            Usage: D3D11_USAGE_DEFAULT,
            BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32,
            ..Default::default()
        };
        device.CreateBuffer(&buffer, None, Some(&mut constants))?;
        let raster = D3D11_RASTERIZER_DESC { FillMode: D3D11_FILL_SOLID, CullMode: D3D11_CULL_NONE, DepthClipEnable: true.into(), ..Default::default() };
        device.CreateRasterizerState(&raster, Some(&mut rasterizer))?;
        let smooth = D3D11_SAMPLER_DESC {
            Filter: D3D11_FILTER_MIN_MAG_MIP_LINEAR,
            AddressU: D3D11_TEXTURE_ADDRESS_CLAMP,
            AddressV: D3D11_TEXTURE_ADDRESS_CLAMP,
            AddressW: D3D11_TEXTURE_ADDRESS_CLAMP,
            MaxLOD: f32::MAX,
            ..Default::default()
        };
        device.CreateSamplerState(&smooth, Some(&mut sampler))?;
        let empty = windows::core::Error::empty;
        Ok(Made {
            device: device.clone(),
            vertex: vertex.ok_or_else(empty)?,
            pixel: pixel.ok_or_else(empty)?,
            constants: constants.ok_or_else(empty)?,
            rasterizer: rasterizer.ok_or_else(empty)?,
            sampler: sampler.ok_or_else(empty)?,
            copy: None,
        })
    }
}

/// # Safety
/// `swapchain` is the game's live swap chain, on its render thread, in `Present`.
unsafe fn draw(state: &mut State, swapchain: &IDXGISwapChain) -> windows::core::Result<()> {
    // SAFETY: the caller's contract; the pipeline's state is put back by the guard.
    unsafe {
        let device: ID3D11Device = swapchain.GetDevice()?;
        if state.made.as_ref().is_none_or(|made| made.device != device) {
            state.made = Some(make(&device)?);
        }
        let Some(made) = state.made.as_mut() else { return Ok(()) };
        let back: ID3D11Texture2D = swapchain.GetBuffer(0)?;
        let mut desc = D3D11_TEXTURE2D_DESC::default();
        back.GetDesc(&mut desc);
        if desc.SampleDesc.Count != 1 || desc.Height == 0 {
            return Err(windows::core::Error::empty());
        }
        if made.copy.as_ref().is_none_or(|(_, _, of)| (of.Width, of.Height, of.Format) != (desc.Width, desc.Height, desc.Format)) {
            let wanted = D3D11_TEXTURE2D_DESC {
                MipLevels: 1,
                ArraySize: 1,
                Usage: D3D11_USAGE_DEFAULT,
                BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
                CPUAccessFlags: 0,
                MiscFlags: 0,
                ..desc
            };
            let (mut texture, mut view) = (None, None);
            device.CreateTexture2D(&wanted, None, Some(&mut texture))?;
            let texture: ID3D11Texture2D = texture.ok_or_else(windows::core::Error::empty)?;
            device.CreateShaderResourceView(&texture, None, Some(&mut view))?;
            made.copy = Some((texture, view.ok_or_else(windows::core::Error::empty)?, desc));
        }
        let Some((texture, view, _)) = made.copy.as_ref() else { return Ok(()) };
        let mut target = None;
        device.CreateRenderTargetView(&back, None, Some(&mut target))?;
        let context = device.GetImmediateContext()?;
        context.CopyResource(texture, &back);
        let params = swaying(state.time, state.much, desc.Width as f32 / desc.Height as f32);
        let _state = crate::d3d::D3dStateGuard::save(&context);
        context.UpdateSubresource(&made.constants, 0, None, (&params as *const Params).cast(), 0, 0);
        context.OMSetRenderTargets(Some(&[target]), None);
        context.OMSetBlendState(None, None, u32::MAX);
        let whole = D3D11_VIEWPORT { Width: desc.Width as f32, Height: desc.Height as f32, MaxDepth: 1.0, ..Default::default() };
        context.RSSetViewports(Some(&[whole]));
        context.RSSetState(&made.rasterizer);
        context.IASetInputLayout(None);
        context.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLESTRIP);
        context.VSSetShader(&made.vertex, None);
        context.PSSetShader(&made.pixel, None);
        context.PSSetConstantBuffers(0, Some(&[Some(made.constants.clone())]));
        context.PSSetShaderResources(0, Some(&[Some(view.clone())]));
        context.PSSetSamplers(0, Some(&[Some(made.sampler.clone())]));
        context.Draw(4, 0);
        context.OMSetRenderTargets(None, None);
        context.PSSetShaderResources(0, Some(&[None]));
        Ok(())
    }
}

/// Bends the finished picture, if the driver had too much.
///
/// # Safety
/// `swapchain` is the game's live swap chain, on its render thread, in `Present`.
pub unsafe fn on_present(swapchain: *mut c_void) {
    let mut state = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let now = Instant::now();
    let dt = state.last.replace(now).map_or(0.0, |last| now.duration_since(last).as_secs_f32().min(0.1));
    if state.failed || crate::telemetry::paused() {
        return;
    }
    let wanted = seen(crate::needs::drunk());
    state.much += (wanted - state.much).clamp(-COMES * dt, COMES * dt);
    if state.much <= 0.002 {
        return;
    }
    state.time = (state.time + dt) % 36_000.0;
    // SAFETY: the caller's contract.
    unsafe {
        let Some(swapchain) = IDXGISwapChain::from_raw_borrowed(&swapchain) else { return };
        if let Err(e) = draw(&mut state, swapchain) {
            log!("drunk: the view can't be bent: {e}");
            state.failed = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_beer_is_not_seen_and_more_is_seen_more() {
        assert_eq!((seen(0), seen(20), seen(100)), (0.0, 0.0, 1.0));
        assert!(seen(40) > 0.1 && seen(80) > seen(40));
    }

    #[test]
    fn the_picture_always_covers_the_screen() {
        for step in 0..4000 {
            for aspect in [1.6, 16.0 / 9.0] {
                let p = swaying(step as f32 * 0.05, 1.0, aspect);
                let (s, c) = p.roll.sin_cos();
                for (x, y) in [(-0.5, -0.5), (0.5, -0.5), (-0.5, 0.5), (0.5, 0.5)] {
                    let (wide, high) = (x * aspect, y);
                    let at = [(wide * c - high * s) * p.zoom / aspect + p.shift[0], (wide * s + high * c) * p.zoom + p.shift[1]];
                    for i in 0..2 {
                        let most = at[i].abs() + p.apart[i].abs() + p.wave;
                        assert!(most <= 0.5, "{most} at {step}");
                    }
                }
            }
        }
    }
}
