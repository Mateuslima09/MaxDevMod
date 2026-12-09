//! DirectX 11 3D renderer for the Hose Minigame (`HoseRenderer`).
//!
//! Renders camera-relative 3D spiral hoses, gladhand connectors, and cab/trailer panels using the
//! game's live view-projection matrices and day/night lighting, with full D3D11 state save/restore.

use std::ffi::c_void;
use std::mem::size_of;
use std::sync::Mutex;

use windows::Win32::Graphics::Direct3D::Fxc::D3DCompile;
use windows::Win32::Graphics::Direct3D::{D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST, ID3DBlob};
use windows::Win32::Graphics::Direct3D11::{
    D3D11_BIND_CONSTANT_BUFFER, D3D11_BIND_VERTEX_BUFFER, D3D11_BLEND_DESC, D3D11_BLEND_INV_SRC_ALPHA, D3D11_BLEND_ONE,
    D3D11_BLEND_OP_ADD, D3D11_BLEND_SRC_ALPHA, D3D11_BUFFER_DESC, D3D11_COLOR_WRITE_ENABLE_ALL, D3D11_COMPARISON_LESS,
    D3D11_CPU_ACCESS_WRITE, D3D11_CULL_NONE, D3D11_DEPTH_STENCIL_DESC, D3D11_DEPTH_WRITE_MASK_ALL, D3D11_FILL_SOLID,
    D3D11_INPUT_ELEMENT_DESC, D3D11_INPUT_PER_VERTEX_DATA, D3D11_MAP_WRITE_DISCARD, D3D11_MAPPED_SUBRESOURCE,
    D3D11_RASTERIZER_DESC, D3D11_RENDER_TARGET_BLEND_DESC, D3D11_TEXTURE2D_DESC, D3D11_USAGE_DEFAULT,
    D3D11_USAGE_DYNAMIC, D3D11_VIEWPORT, ID3D11BlendState, ID3D11Buffer, ID3D11DepthStencilState,
    ID3D11DepthStencilView, ID3D11Device, ID3D11InputLayout, ID3D11PixelShader,
    ID3D11RasterizerState, ID3D11RenderTargetView, ID3D11Texture2D, ID3D11VertexShader,
};
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_FORMAT_D24_UNORM_S8_UINT, DXGI_FORMAT_R32G32B32_FLOAT, DXGI_FORMAT_R32G32B32A32_FLOAT, DXGI_SAMPLE_DESC,
};
use windows::Win32::Graphics::Dxgi::IDXGISwapChain;
use windows::core::{Interface, PCSTR, s};

use crate::brake_smoke::math::{M3, M4};
use crate::log;

use super::geometry::HoseVertex;

const MAX_VERTS: usize = 24_576;

const SHADER_HLSL: &[u8] = br#"
cbuffer HoseCB : register(b0) {
    float4x4 viewProj;
    float4 lightDir; // xyz = sun dir, w = daylight (0.2..1.0)
};

struct VSIn {
    float3 pos    : POSITION;
    float3 normal : NORMAL;
    float4 color  : COLOR;
};

struct PSIn {
    float4 pos    : SV_POSITION;
    float3 normal : NORMAL;
    float4 color  : COLOR;
    float3 relPos : TEXCOORD0;
};

PSIn vs_main(VSIn i) {
    PSIn o;
    o.pos = mul(viewProj, float4(i.pos, 1.0));
    o.normal = i.normal;
    o.color = i.color;
    o.relPos = i.pos;
    return o;
}

float4 ps_main(PSIn i) : SV_TARGET {
    float3 n = normalize(i.normal);
    float3 l = normalize(lightDir.xyz);
    float3 v = normalize(-i.relPos);
    float3 h = normalize(l + v);

    float ndotl = saturate(dot(n, l));
    float hemi = n.y * 0.5 + 0.5;
    float day = lightDir.w;

    float ambient = lerp(0.24, 0.44, hemi) * (0.45 + 0.55 * day);
    float diff = ndotl * (0.35 + 0.65 * day);
    float spec = pow(saturate(dot(n, h)), 28.0) * (0.18 + 0.25 * day);

    float3 rgb = i.color.rgb * (ambient + diff) + spec.xxx;
    return float4(saturate(rgb), i.color.a);
}
"#;

#[repr(C)]
struct HoseCB {
    view_proj: [[f32; 4]; 4],
    light_dir: [f32; 4],
}

struct Gpu {
    device_raw: usize,
    vs: ID3D11VertexShader,
    ps: ID3D11PixelShader,
    layout: ID3D11InputLayout,
    vb: ID3D11Buffer,
    cb: ID3D11Buffer,
    blend: ID3D11BlendState,
    rs: ID3D11RasterizerState,
    ds: ID3D11DepthStencilState,
    depth_dsv: Option<(u32, u32, ID3D11DepthStencilView)>,
}

// SAFETY: accessed only behind `GPU` mutex on the D3D11 render thread inside `Present`.
unsafe impl Send for Gpu {}

static GPU: Mutex<Option<Gpu>> = Mutex::new(None);

/// Renders the 3D hose scene onto the swapchain backbuffer using the game's live camera matrices.
///
/// # Safety
/// Must be called on the game's render thread inside `IDXGISwapChain::Present` with a live swapchain.
pub unsafe fn draw_3d(
    swapchain: *mut c_void,
    rot: &M3,
    proj: &M4,
    daylight: f32,
    verts: &[HoseVertex],
) {
    if verts.is_empty() {
        return;
    }
    // SAFETY: caller guarantees `swapchain` is a live `IDXGISwapChain`.
    let Some(sc) = (unsafe { IDXGISwapChain::from_raw_borrowed(&swapchain) }) else { return };
    // SAFETY: live swapchain.
    let Ok(backbuf) = (unsafe { sc.GetBuffer::<ID3D11Texture2D>(0) }) else { return };
    let Ok(device) = (unsafe { sc.GetDevice::<ID3D11Device>() }) else { return };
    let Ok(ctx) = (unsafe { device.GetImmediateContext() }) else { return };

    let mut bb_desc = D3D11_TEXTURE2D_DESC::default();
    // SAFETY: valid texture.
    unsafe { backbuf.GetDesc(&mut bb_desc) };
    let (w, h) = (bb_desc.Width.max(1), bb_desc.Height.max(1));

    let mut rtv: Option<ID3D11RenderTargetView> = None;
    // SAFETY: creating temporary RTV on swapchain backbuffer.
    if unsafe { device.CreateRenderTargetView(&backbuf, None, Some(&mut rtv)) }.is_err() {
        return;
    }
    let Some(rtv) = rtv else { return };

    let mut guard = GPU.lock().unwrap_or_else(|e| e.into_inner());
    let dev_raw = device.as_raw() as usize;
    if guard.as_ref().is_none_or(|g| g.device_raw != dev_raw) {
        *guard = init_gpu(&device);
    }
    let Some(gpu) = guard.as_mut() else { return };

    // Ensure matching local depth buffer so 3D spiral coils self-occlude cleanly.
    if gpu.depth_dsv.as_ref().is_none_or(|(dw, dh, _)| *dw != w || *dh != h) {
        gpu.depth_dsv = create_depth_dsv(&device, w, h).map(|dsv| (w, h, dsv));
    }
    let Some((_, _, ref dsv)) = gpu.depth_dsv else { return };

    let count = verts.len().min(MAX_VERTS);
    let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
    // SAFETY: dynamic vertex buffer created with `D3D11_CPU_ACCESS_WRITE`.
    if unsafe { ctx.Map(&gpu.vb, 0, D3D11_MAP_WRITE_DISCARD, 0, Some(&mut mapped)) }.is_err() {
        return;
    }
    // SAFETY: `count <= MAX_VERTS` fits inside the allocated vertex buffer.
    unsafe {
        std::ptr::copy_nonoverlapping(verts.as_ptr(), mapped.pData.cast::<HoseVertex>(), count);
        ctx.Unmap(&gpu.vb, 0);
    }

    // Build ViewProj = Proj * ViewRot (camera-relative coordinates, so translation is 0).
    let view_proj = mul_proj_rot(proj, rot);
    let cb_data = HoseCB {
        view_proj,
        light_dir: [0.45, 0.82, 0.35, daylight.clamp(0.2, 1.0)],
    };
    // SAFETY: valid constant buffer and matching struct size.
    unsafe { ctx.UpdateSubresource(&gpu.cb, 0, None, (&cb_data as *const HoseCB).cast(), 0, 0) };

    // Save essential pipeline state.
    let mut prev_rtv: [Option<ID3D11RenderTargetView>; 1] = [None];
    let mut prev_dsv: Option<ID3D11DepthStencilView> = None;
    let mut prev_vp = [D3D11_VIEWPORT::default(); 1];
    let mut num_vp = 1u32;
    let mut prev_blend: Option<ID3D11BlendState> = None;
    let mut prev_bf = [0.0f32; 4];
    let mut prev_mask = 0u32;
    let mut prev_ds: Option<ID3D11DepthStencilState> = None;
    let mut prev_stencil = 0u32;

    // SAFETY: valid D3D11 immediate context on the render thread.
    let prev_rs = unsafe {
        ctx.OMGetRenderTargets(Some(&mut prev_rtv), Some(&mut prev_dsv));
        ctx.RSGetViewports(&mut num_vp, Some(prev_vp.as_mut_ptr()));
        ctx.OMGetBlendState(Some(&mut prev_blend), Some(&mut prev_bf), Some(&mut prev_mask));
        let prev_rs = ctx.RSGetState().ok();
        ctx.OMGetDepthStencilState(Some(&mut prev_ds), Some(&mut prev_stencil));
        prev_rs
    };

    // SAFETY: valid D3D11 immediate context on the render thread.
    unsafe {

        // Clear local depth buffer for clean 3D self-occlusion of coils & panels.
        ctx.ClearDepthStencilView(dsv, 1, 1.0, 0);

        let vp = D3D11_VIEWPORT { TopLeftX: 0.0, TopLeftY: 0.0, Width: w as f32, Height: h as f32, MinDepth: 0.0, MaxDepth: 1.0 };
        ctx.RSSetViewports(Some(&[vp]));
        ctx.OMSetRenderTargets(Some(&[Some(rtv)]), dsv);
        ctx.OMSetBlendState(&gpu.blend, Some(&[0.0; 4]), u32::MAX);
        ctx.RSSetState(&gpu.rs);
        ctx.OMSetDepthStencilState(&gpu.ds, 0);

        ctx.IASetInputLayout(&gpu.layout);
        ctx.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
        let stride = size_of::<HoseVertex>() as u32;
        let offset = 0u32;
        ctx.IASetVertexBuffers(0, 1, Some(&Some(gpu.vb.clone())), Some(&stride), Some(&offset));

        ctx.VSSetShader(&gpu.vs, None);
        ctx.PSSetShader(&gpu.ps, None);
        ctx.VSSetConstantBuffers(0, Some(&[Some(gpu.cb.clone())]));
        ctx.PSSetConstantBuffers(0, Some(&[Some(gpu.cb.clone())]));

        ctx.Draw(count as u32, 0);

        // Restore previous pipeline state.
        ctx.OMSetRenderTargets(Some(&prev_rtv), prev_dsv.as_ref());
        if num_vp > 0 {
            ctx.RSSetViewports(Some(&prev_vp[..num_vp as usize]));
        }
        ctx.OMSetBlendState(prev_blend.as_ref(), Some(&prev_bf), prev_mask);
        ctx.RSSetState(prev_rs.as_ref());
        ctx.OMSetDepthStencilState(prev_ds.as_ref(), prev_stencil);
    }
}

/// Drops cached GPU resources on plugin unload.
pub fn reset() {
    *GPU.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

fn compile_hlsl(entry: PCSTR, target: PCSTR) -> Option<ID3DBlob> {
    if let Some(blob) = crate::shaders::cached(SHADER_HLSL, entry, target) {
        return Some(blob);
    }
    let mut blob: Option<ID3DBlob> = None;
    let mut err: Option<ID3DBlob> = None;
    // SAFETY: valid static HLSL source and null-terminated entry/target strings.
    let hr = unsafe {
        D3DCompile(
            SHADER_HLSL.as_ptr().cast(),
            SHADER_HLSL.len(),
            s!("hose_minigame.hlsl"),
            None,
            None,
            entry,
            target,
            0,
            0,
            &mut blob,
            Some(&mut err),
        )
    };
    if hr.is_err() {
        log!("hose_minigame: shader compile failed");
        return None;
    }
    let blob = blob?;
    crate::shaders::keep(SHADER_HLSL, entry, target, &blob);
    Some(blob)
}

fn init_gpu(device: &ID3D11Device) -> Option<Gpu> {
    let vs_blob = compile_hlsl(s!("vs_main"), s!("vs_5_0"))?;
    let ps_blob = compile_hlsl(s!("ps_main"), s!("ps_5_0"))?;

    // SAFETY: compiled shader bytecode blobs are valid for the duration of creation.
    let vs_bytes = unsafe { std::slice::from_raw_parts(vs_blob.GetBufferPointer().cast::<u8>(), vs_blob.GetBufferSize()) };
    let ps_bytes = unsafe { std::slice::from_raw_parts(ps_blob.GetBufferPointer().cast::<u8>(), ps_blob.GetBufferSize()) };

    let mut vs = None;
    let mut ps = None;
    // SAFETY: valid D3D11 device and bytecode slices.
    unsafe {
        device.CreateVertexShader(vs_bytes, None, Some(&mut vs)).ok()?;
        device.CreatePixelShader(ps_bytes, None, Some(&mut ps)).ok()?;
    }

    let elems = [
        D3D11_INPUT_ELEMENT_DESC {
            SemanticName: s!("POSITION"),
            Format: DXGI_FORMAT_R32G32B32_FLOAT,
            AlignedByteOffset: 0,
            InputSlotClass: D3D11_INPUT_PER_VERTEX_DATA,
            ..Default::default()
        },
        D3D11_INPUT_ELEMENT_DESC {
            SemanticName: s!("NORMAL"),
            Format: DXGI_FORMAT_R32G32B32_FLOAT,
            AlignedByteOffset: 12,
            InputSlotClass: D3D11_INPUT_PER_VERTEX_DATA,
            ..Default::default()
        },
        D3D11_INPUT_ELEMENT_DESC {
            SemanticName: s!("COLOR"),
            Format: DXGI_FORMAT_R32G32B32A32_FLOAT,
            AlignedByteOffset: 24,
            InputSlotClass: D3D11_INPUT_PER_VERTEX_DATA,
            ..Default::default()
        },
    ];
    let mut layout = None;
    // SAFETY: valid input element array matching `HoseVertex`.
    unsafe { device.CreateInputLayout(&elems, vs_bytes, Some(&mut layout)).ok()? };

    let vb_desc = D3D11_BUFFER_DESC {
        ByteWidth: (MAX_VERTS * size_of::<HoseVertex>()) as u32,
        Usage: D3D11_USAGE_DYNAMIC,
        BindFlags: D3D11_BIND_VERTEX_BUFFER.0 as u32,
        CPUAccessFlags: D3D11_CPU_ACCESS_WRITE.0 as u32,
        ..Default::default()
    };
    let mut vb = None;
    // SAFETY: valid buffer descriptor.
    unsafe { device.CreateBuffer(&vb_desc, None, Some(&mut vb)).ok()? };

    let cb_desc = D3D11_BUFFER_DESC {
        ByteWidth: size_of::<HoseCB>() as u32,
        Usage: D3D11_USAGE_DEFAULT,
        BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32,
        ..Default::default()
    };
    let mut cb = None;
    // SAFETY: valid constant buffer descriptor (16-byte aligned).
    unsafe { device.CreateBuffer(&cb_desc, None, Some(&mut cb)).ok()? };

    let mut blend_desc = D3D11_BLEND_DESC::default();
    blend_desc.RenderTarget[0] = D3D11_RENDER_TARGET_BLEND_DESC {
        BlendEnable: true.into(),
        SrcBlend: D3D11_BLEND_SRC_ALPHA,
        DestBlend: D3D11_BLEND_INV_SRC_ALPHA,
        BlendOp: D3D11_BLEND_OP_ADD,
        SrcBlendAlpha: D3D11_BLEND_ONE,
        DestBlendAlpha: D3D11_BLEND_INV_SRC_ALPHA,
        BlendOpAlpha: D3D11_BLEND_OP_ADD,
        RenderTargetWriteMask: D3D11_COLOR_WRITE_ENABLE_ALL.0 as u8,
    };
    let mut blend = None;
    // SAFETY: valid blend state descriptor.
    unsafe { device.CreateBlendState(&blend_desc, Some(&mut blend)).ok()? };

    let rs_desc = D3D11_RASTERIZER_DESC {
        FillMode: D3D11_FILL_SOLID,
        CullMode: D3D11_CULL_NONE,
        DepthClipEnable: true.into(),
        ..Default::default()
    };
    let mut rs = None;
    // SAFETY: valid rasterizer descriptor.
    unsafe { device.CreateRasterizerState(&rs_desc, Some(&mut rs)).ok()? };

    let ds_desc = D3D11_DEPTH_STENCIL_DESC {
        DepthEnable: true.into(),
        DepthWriteMask: D3D11_DEPTH_WRITE_MASK_ALL,
        DepthFunc: D3D11_COMPARISON_LESS,
        ..Default::default()
    };
    let mut ds = None;
    // SAFETY: valid depth-stencil descriptor.
    unsafe { device.CreateDepthStencilState(&ds_desc, Some(&mut ds)).ok()? };

    Some(Gpu {
        device_raw: device.as_raw() as usize,
        vs: vs?,
        ps: ps?,
        layout: layout?,
        vb: vb?,
        cb: cb?,
        blend: blend?,
        rs: rs?,
        ds: ds?,
        depth_dsv: None,
    })
}

fn create_depth_dsv(device: &ID3D11Device, w: u32, h: u32) -> Option<ID3D11DepthStencilView> {
    let desc = D3D11_TEXTURE2D_DESC {
        Width: w,
        Height: h,
        MipLevels: 1,
        ArraySize: 1,
        Format: DXGI_FORMAT_D24_UNORM_S8_UINT,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Usage: D3D11_USAGE_DEFAULT,
        BindFlags: 0x40, // D3D11_BIND_DEPTH_STENCIL
        ..Default::default()
    };
    let mut tex = None;
    // SAFETY: valid 2D depth texture descriptor.
    unsafe { device.CreateTexture2D(&desc, None, Some(&mut tex)).ok()? };
    let tex = tex?;
    let mut dsv = None;
    // SAFETY: valid depth texture.
    unsafe { device.CreateDepthStencilView(&tex, None, Some(&mut dsv)).ok()? };
    dsv
}

/// Multiplies `proj` (4x4) by the 3x3 view rotation `rot` (extended to 4x4) and transposes for HLSL column-major `mul`.
fn mul_proj_rot(proj: &M4, rot: &M3) -> [[f32; 4]; 4] {
    let mut out = [[0.0f32; 4]; 4];
    for r in 0..4 {
        for c in 0..3 {
            out[r][c] = proj[r][0] * rot[0][c] + proj[r][1] * rot[1][c] + proj[r][2] * rot[2][c];
        }
        out[r][3] = proj[r][3];
    }
    // Convert standard ETS2 reverse-Z projection to standard [0..1] depth for local depth buffer if needed.
    if out[2][3] > 0.0 && out[2][2].abs() < 0.01 {
        // Reverse-Z: remap z_clip so closer points have smaller depth (z' = w - z).
        for c in 0..4 {
            out[2][c] = out[3][c] - out[2][c];
        }
    }
    // HLSL `cbuffer` defaults to column-major, so transpose for `mul(viewProj, vec)`.
    let mut t = [[0.0f32; 4]; 4];
    for r in 0..4 {
        for c in 0..4 {
            t[c][r] = out[r][c];
        }
    }
    t
}
