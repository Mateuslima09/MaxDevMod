//! D3D11 HLSL shaders, instanced particle renderer, and zero-stall depth-mode probe for 3D brake smoke.

use std::ffi::c_void;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use windows::Win32::Graphics::Direct3D::Fxc::D3DCompile;
use windows::Win32::Graphics::Direct3D::{D3D_PRIMITIVE_TOPOLOGY_TRIANGLESTRIP, ID3DBlob};
use windows::Win32::Graphics::Direct3D11::{
    D3D11_BIND_CONSTANT_BUFFER, D3D11_BIND_RENDER_TARGET, D3D11_BLEND_DESC, D3D11_BLEND_INV_SRC_ALPHA, D3D11_BLEND_ONE,
    D3D11_BLEND_OP_ADD, D3D11_BUFFER_DESC, D3D11_COLOR_WRITE_ENABLE_ALL, D3D11_COMPARISON_LESS_EQUAL,
    D3D11_CPU_ACCESS_READ, D3D11_CPU_ACCESS_WRITE, D3D11_CREATE_DEVICE_SINGLETHREADED, D3D11_CULL_NONE,
    D3D11_DEPTH_STENCIL_DESC, D3D11_DEPTH_WRITE_MASK_ZERO, D3D11_FILL_SOLID, D3D11_MAP_READ, D3D11_MAP_WRITE_DISCARD,
    D3D11_MAPPED_SUBRESOURCE, D3D11_RASTERIZER_DESC, D3D11_RENDER_TARGET_BLEND_DESC, D3D11_SDK_VERSION,
    D3D11_TEXTURE2D_DESC, D3D11_USAGE_DEFAULT, D3D11_USAGE_DYNAMIC, D3D11_USAGE_STAGING, D3D11_VIEWPORT,
    ID3D11BlendState, ID3D11Buffer, ID3D11DepthStencilState, ID3D11Device, ID3D11Device1, ID3D11DeviceContext,
    ID3D11DeviceContext1, ID3D11PixelShader, ID3D11RasterizerState, ID3D11RenderTargetView, ID3D11ShaderResourceView,
    ID3D11Texture2D, ID3D11VertexShader, ID3DDeviceContextState,
};
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_R32_FLOAT, DXGI_SAMPLE_DESC};
use windows::Win32::Graphics::Dxgi::IDXGISwapChain;
use windows::core::{Interface, PCSTR, s};

use crate::log;

use super::math::M4;
use super::sim::MAX_PARTICLES;

/// Re-entrancy guard while Drawing::render_into binds its own render targets inside Present.
pub(super) static IN_DRAW: AtomicBool = AtomicBool::new(false);

// ---------------------------------------------------------------------------------------------------------------
// D3D11 instanced smoke shader & drawing (pixel-shader SRV soft depth testing against snapshotted G-buffer depth).

pub(super) const SHADERS: &str = r"
cbuffer Camera : register(b0) {
    row_major float4x4 proj;
    float4 depth_params;
    float4 depth_extra;
};
cbuffer Particles : register(b1) {
    float4 pos_radius[384];
    float4 meta[384];
};
Texture2D<float> scene_depth : register(t0);

struct Vertex {
    float4 position   : SV_Position;
    float2 uv         : TEXCOORD0;
    float4 meta       : TEXCOORD1;
    float2 depth_info : TEXCOORD2;
};

Vertex vs(uint vid : SV_VertexID, uint iid : SV_InstanceID) {
    float2 corner = float2((vid & 1) ? 1.0 : -1.0, (vid >> 1) ? -1.0 : 1.0);
    float4 pr = pos_radius[iid];
    float4 m  = meta[iid];
    float s = sin(m.y);
    float c = cos(m.y);
    float2 rot = float2(corner.x * c - corner.y * s, corner.x * s + corner.y * c);
    float4 view_pos = float4(pr.xy + rot * pr.w, pr.z, 1.0);
    Vertex v;
    v.position = mul(proj, view_pos);
    v.uv = corner;
    v.meta = m;
    // True linear distance (-view_z) plus gentle volumetric wrap bias around the outer tyre/rim.
    v.depth_info = float2(-pr.z, min(pr.w * 0.65, 0.45));
    return v;
}

float hash21(float2 p) {
    p = frac(p * float2(123.34, 456.21));
    p += dot(p, p + 45.32);
    return frac(p.x * p.y);
}

float noise(float2 p) {
    float2 i = floor(p);
    float2 f = frac(p);
    f = f * f * (3.0 - 2.0 * f);
    float a = hash21(i);
    float b = hash21(i + float2(1.0, 0.0));
    float c = hash21(i + float2(0.0, 1.0));
    float d = hash21(i + float2(1.0, 1.0));
    return lerp(lerp(a, b, f.x), lerp(c, d, f.x), f.y);
}

float fbm(float2 p) {
    float v = 0.0;
    float amp = 0.52;
    v += amp * noise(p); p *= 2.03; amp *= 0.5;
    v += amp * noise(p); p *= 2.01; amp *= 0.5;
    v += amp * noise(p); p *= 2.02; amp *= 0.5;
    v += amp * noise(p);
    return v;
}

float4 ps(Vertex v) : SV_Target {
    float age = v.meta.x;
    float opacity = v.meta.z;
    float intensity = v.meta.w;
    float r = length(v.uv);
    if (r >= 1.0) discard;

    float2 seed_off = float2(v.meta.y * 1.7 + age * 0.55, v.meta.y * 2.3 - age * 0.75);
    float warp = fbm(v.uv * 1.65 + seed_off);
    float n = fbm(v.uv * 2.65 + seed_off * 1.3 + float2(warp - 0.5, 0.5 - warp) * 0.65);
    float radial = saturate(1.0 - r * r);
    float edge = r + (n - 0.5) * 0.55;
    float shape = (1.0 - smoothstep(0.04, 0.94, edge)) * radial;
    float cloud = shape * (0.58 + 0.62 * n);

    float fade_in  = smoothstep(0.0, 0.16, age);
    float fade_out = 1.0 - smoothstep(0.32, 1.0, age);
    float alpha = saturate(cloud * fade_in * fade_out * opacity);
    if (alpha < 0.004) discard;

    if (depth_params.x > 0.5) {
        int2 max_px = int2(int(depth_params.w), int(depth_extra.x));
        int2 px = clamp(int2(v.position.xy * depth_params.yz), int2(0, 0), max_px);
        float raw_d = scene_depth.Load(int3(px, 0));
        float vp_min = depth_extra.y;
        float vp_span = max(depth_extra.z, 1e-5);
        float scene_dist;
        if (depth_params.x < 1.5) {
            // Reversed-Z (ETS2 uses MinDepth = 0.01, MaxDepth = 1.0; sky is cleared to 0.0 < vp_min).
            if (raw_d <= vp_min + 1e-6) {
                scene_dist = 1e6;
            } else {
                float ndc_d = (raw_d - vp_min) / vp_span;
                scene_dist = proj[2][3] / max(ndc_d + proj[2][2], 1e-5);
            }
        } else if (depth_params.x < 2.5) {
            float ndc_d = saturate((raw_d - vp_min) / vp_span);
            scene_dist = proj[2][3] / max((1.0 - ndc_d) + proj[2][2], 1e-5);
        } else {
            float ndc_d = saturate((raw_d - vp_min) / vp_span);
            scene_dist = (-proj[2][3]) / max((-proj[2][2]) - ndc_d, 1e-5);
        }
        float diff = scene_dist - v.depth_info.x;
        float soft = smoothstep(-0.08, 0.35, diff + v.depth_info.y);
        alpha *= soft;
        if (alpha < 0.004) discard;
    }

    // Natural smoke palette:
    // - Orange (intensity 0.08..0.40, 290..360 C): airy light whitish-grey wisps
    // - Red    (intensity 0.40..0.75, 360..400 C): fuller medium-dark grey
    // - Very hot / no brakes (0.75..1.0, 400..425+ C): dark smoky charcoal (both solo truck & trailer)
    float mid_t  = smoothstep(0.12, 0.52, intensity);
    float hot_t  = smoothstep(0.48, 0.88, intensity);
    float lit = saturate(0.56 - v.uv.y * 0.28 + (n - 0.5) * 0.32);
    float3 light_col = lerp(float3(0.86, 0.87, 0.89), float3(0.50, 0.49, 0.51), mid_t);
    light_col = lerp(light_col, float3(0.24, 0.23, 0.24), hot_t);
    float3 dark_col  = lerp(float3(0.62, 0.64, 0.67), float3(0.26, 0.25, 0.27), mid_t);
    dark_col = lerp(dark_col, float3(0.10, 0.10, 0.11), hot_t);
    float3 col = lerp(dark_col, light_col, lit);
    return float4(col * alpha, alpha);
}
";

pub(super) const PROBE_SHADER: &str = r"
cbuffer ProbeCoords : register(b0) {
    uint4 coords[4];
};
Texture2D<float> scene_depth : register(t0);

float4 probe_vs(uint vid : SV_VertexID) : SV_Position {
    float2 p = float2((vid & 1) ? 1.0 : -1.0, (vid >> 1) ? -1.0 : 1.0);
    return float4(p, 0.0, 1.0);
}

float probe_ps(float4 pos : SV_Position) : SV_Target {
    uint idx = min(uint(pos.x), 3u);
    return scene_depth.Load(int3(coords[idx].xy, 0));
}
";

#[repr(C)]
#[derive(Clone, Copy)]
struct CameraConstants {
    proj: M4,
    depth_params: [f32; 4],
    depth_extra: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy)]
pub(super) struct ProbeCoords {
    pub(super) coords: [[u32; 4]; 4],
}

/// Classifies the snapshotted depth buffer from 4 probed pixels `[top_center, top_left, bottom_road, p0]`:
/// - `0`: constant/empty/invalid depth buffer (fall back to analytical OBB occlusion so smoke never disappears)
/// - `1`: Reversed-Z matching `proj` (`0 = far, 1 = near`, `proj[2][3] > 0`)
/// - `2`: Standard-Z `1 - z_rev` (`1 = far, 0 = near`, while `proj[2][3] > 0`)
/// - `3`: Standard-Z matching `proj` (`1 = far, 0 = near`, `proj[2][3] <= 0`)
pub(super) fn classify_depth_mode(samples: [f32; 4], proj_z_offset: f32) -> u32 {
    if !samples.iter().all(|v| v.is_finite()) {
        return 0;
    }
    let [d_top, d_corner, d_road, d_p0] = samples;
    let min_d = d_top.min(d_corner).min(d_road).min(d_p0);
    let max_d = d_top.max(d_corner).max(d_road).max(d_p0);
    if (max_d - min_d) < 1e-6 {
        return 0;
    }
    let std_mode = if proj_z_offset > 0.0 { 2 } else { 3 };
    if d_top < 0.5 && d_corner < 0.5 && d_road < 0.5 {
        1
    } else if d_top > 0.5 && d_corner > 0.5 && d_road > 0.5 {
        std_mode
    } else if d_top <= d_road {
        1
    } else {
        std_mode
    }
}

pub(super) fn depth_mode_name(mode: u32) -> &'static str {
    match mode {
        1 => "rev-z",
        2 => "inv-z",
        3 => "std-z",
        _ => "off",
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
pub(super) struct ParticleConstants {
    pub(super) pos_radius: [[f32; 4]; MAX_PARTICLES],
    pub(super) meta: [[f32; 4]; MAX_PARTICLES],
}

pub(super) struct Drawing {
    pub(super) device: ID3D11Device,
    state: ID3DDeviceContextState,
    vertex: ID3D11VertexShader,
    pixel: ID3D11PixelShader,
    probe_vs: ID3D11VertexShader,
    probe_ps: ID3D11PixelShader,
    camera_buf: ID3D11Buffer,
    particle_buf: ID3D11Buffer,
    probe_buf: ID3D11Buffer,
    probe_rt: ID3D11Texture2D,
    probe_rtv: ID3D11RenderTargetView,
    probe_staging: ID3D11Texture2D,
    probe_pending: u64,
    probe_last_present: u64,
    pub(super) probe_samples: Option<[f32; 4]>,
    blend: ID3D11BlendState,
    rasterizer: ID3D11RasterizerState,
    depth_off: ID3D11DepthStencilState,
}

// SAFETY: used only on the game's render thread, through `DRAWING`.
unsafe impl Send for Drawing {}

pub(super) static DRAWING: Mutex<Option<Result<Drawing, ()>>> = Mutex::new(None);
pub(super) static FAILURES: AtomicU64 = AtomicU64::new(0);

impl Drawing {
    /// # Safety
    /// Live D3D11 device on the game's render thread.
    pub(super) unsafe fn new(device: &ID3D11Device) -> windows::core::Result<Self> {
        // SAFETY: local descriptors, static shader source, live device.
        unsafe {
            let device1: ID3D11Device1 = device.cast()?;
            let flags = if device.GetCreationFlags() & D3D11_CREATE_DEVICE_SINGLETHREADED.0 != 0 { 1 } else { 0 };
            let mut state = None;
            device1.CreateDeviceContextState(
                flags,
                &[device.GetFeatureLevel()],
                D3D11_SDK_VERSION,
                &ID3D11Device::IID,
                None,
                Some(&mut state),
            )?;
            let vs_blob = compile_src(SHADERS, s!("vs"), s!("vs_4_0"))?;
            let ps_blob = compile_src(SHADERS, s!("ps"), s!("ps_4_0"))?;
            let pvs_blob = compile_src(PROBE_SHADER, s!("probe_vs"), s!("vs_4_0"))?;
            let pps_blob = compile_src(PROBE_SHADER, s!("probe_ps"), s!("ps_4_0"))?;
            let mut vertex = None;
            device.CreateVertexShader(blob_bytes(&vs_blob), None, Some(&mut vertex))?;
            let mut pixel = None;
            device.CreatePixelShader(blob_bytes(&ps_blob), None, Some(&mut pixel))?;
            let mut probe_vs = None;
            device.CreateVertexShader(blob_bytes(&pvs_blob), None, Some(&mut probe_vs))?;
            let mut probe_ps = None;
            device.CreatePixelShader(blob_bytes(&pps_blob), None, Some(&mut probe_ps))?;

            let mut camera_buf = None;
            device.CreateBuffer(
                &D3D11_BUFFER_DESC {
                    ByteWidth: std::mem::size_of::<CameraConstants>() as u32,
                    Usage: D3D11_USAGE_DEFAULT,
                    BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32,
                    ..Default::default()
                },
                None,
                Some(&mut camera_buf),
            )?;
            let mut particle_buf = None;
            device.CreateBuffer(
                &D3D11_BUFFER_DESC {
                    ByteWidth: std::mem::size_of::<ParticleConstants>() as u32,
                    Usage: D3D11_USAGE_DYNAMIC,
                    BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32,
                    CPUAccessFlags: D3D11_CPU_ACCESS_WRITE.0 as u32,
                    ..Default::default()
                },
                None,
                Some(&mut particle_buf),
            )?;
            let mut probe_buf = None;
            device.CreateBuffer(
                &D3D11_BUFFER_DESC {
                    ByteWidth: std::mem::size_of::<ProbeCoords>() as u32,
                    Usage: D3D11_USAGE_DEFAULT,
                    BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32,
                    ..Default::default()
                },
                None,
                Some(&mut probe_buf),
            )?;
            let mut probe_rt = None;
            device.CreateTexture2D(
                &D3D11_TEXTURE2D_DESC {
                    Width: 4,
                    Height: 1,
                    MipLevels: 1,
                    ArraySize: 1,
                    Format: DXGI_FORMAT_R32_FLOAT,
                    SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                    Usage: D3D11_USAGE_DEFAULT,
                    BindFlags: D3D11_BIND_RENDER_TARGET.0 as u32,
                    ..Default::default()
                },
                None,
                Some(&mut probe_rt),
            )?;
            let probe_rt = probe_rt.unwrap();
            let mut probe_rtv = None;
            device.CreateRenderTargetView(&probe_rt, None, Some(&mut probe_rtv))?;
            let mut probe_staging = None;
            device.CreateTexture2D(
                &D3D11_TEXTURE2D_DESC {
                    Width: 4,
                    Height: 1,
                    MipLevels: 1,
                    ArraySize: 1,
                    Format: DXGI_FORMAT_R32_FLOAT,
                    SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                    Usage: D3D11_USAGE_STAGING,
                    CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
                    ..Default::default()
                },
                None,
                Some(&mut probe_staging),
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
                    DepthClipEnable: false.into(),
                    ..Default::default()
                },
                Some(&mut rasterizer),
            )?;
            let mut depth_off = None;
            device.CreateDepthStencilState(
                &D3D11_DEPTH_STENCIL_DESC {
                    DepthEnable: false.into(),
                    DepthWriteMask: D3D11_DEPTH_WRITE_MASK_ZERO,
                    DepthFunc: D3D11_COMPARISON_LESS_EQUAL,
                    ..Default::default()
                },
                Some(&mut depth_off),
            )?;
            log!("brake smoke: ready to be drawn");
            Ok(Self {
                device: device.clone(),
                state: state.unwrap(),
                vertex: vertex.unwrap(),
                pixel: pixel.unwrap(),
                probe_vs: probe_vs.unwrap(),
                probe_ps: probe_ps.unwrap(),
                camera_buf: camera_buf.unwrap(),
                particle_buf: particle_buf.unwrap(),
                probe_buf: probe_buf.unwrap(),
                probe_rt,
                probe_rtv: probe_rtv.unwrap(),
                probe_staging: probe_staging.unwrap(),
                probe_pending: 0,
                probe_last_present: 0,
                probe_samples: None,
                blend: blend.unwrap(),
                rasterizer: rasterizer.unwrap(),
                depth_off: depth_off.unwrap(),
            })
        }
    }

    /// Reads back the 4×1 depth probe if a previous probe finished at least 2 frames ago (zero GPU stall).
    ///
    /// # Safety
    /// Live immediate context of this device on the render thread.
    pub(super) unsafe fn poll_probe(&mut self, context: &ID3D11DeviceContext, presents: u64, force_sync: bool) {
        if self.probe_pending == 0 || (!force_sync && presents < self.probe_pending + 2) {
            return;
        }
        // SAFETY: `probe_staging` is a 4×1 R32_FLOAT staging texture on this device.
        unsafe {
            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            if context.Map(&self.probe_staging, 0, D3D11_MAP_READ, 0, Some(&mut mapped)).is_ok() {
                let vals = std::slice::from_raw_parts(mapped.pData as *const f32, 4);
                self.probe_samples = Some([vals[0], vals[1], vals[2], vals[3]]);
                context.Unmap(&self.probe_staging, 0);
            }
            self.probe_pending = 0;
        }
    }

    /// Draws `count` sorted view-space particles into `rtv` (`width` × `height`), sampling `depth_srv` in the pixel
    /// shader for smooth soft-particle occlusion when `depth_mode != 0`. Optionally issues a 4×1 probe pass.
    ///
    /// # Safety
    /// Live immediate context, render target, and optional depth SRV of this device; `count <= MAX_PARTICLES`.
    #[allow(clippy::too_many_arguments)]
    pub(super) unsafe fn render_into(
        &mut self,
        context: &ID3D11DeviceContext,
        rtv: &ID3D11RenderTargetView,
        width: u32,
        height: u32,
        proj: &M4,
        data: &ParticleConstants,
        count: u32,
        depth_srv: Option<(&ID3D11ShaderResourceView, u32, u32, f32, f32)>,
        depth_mode: u32,
        probe_coords: Option<ProbeCoords>,
        presents: u64,
    ) -> windows::core::Result<()> {
        if count == 0 {
            return Ok(());
        }
        // SAFETY: live device/context/views; DeviceContextState restores the game's D3D state cleanly.
        unsafe {
            let context1: ID3D11DeviceContext1 = context.cast()?;
            let mut previous = None;
            IN_DRAW.store(true, Ordering::Relaxed);
            context1.SwapDeviceContextState(&self.state, Some(&mut previous));

            // Optional 4×1 depth probe (runs at most once per ~1 s or on first frame with depth SRV).
            if let (Some((srv, _, _, _, _)), Some(coords)) = (depth_srv, probe_coords) {
                context.UpdateSubresource(
                    &self.probe_buf,
                    0,
                    None,
                    &coords as *const ProbeCoords as *const c_void,
                    0,
                    0,
                );
                let vp = D3D11_VIEWPORT {
                    TopLeftX: 0.0,
                    TopLeftY: 0.0,
                    Width: 4.0,
                    Height: 1.0,
                    MinDepth: 0.0,
                    MaxDepth: 1.0,
                };
                context.RSSetViewports(Some(&[vp]));
                context.RSSetState(&self.rasterizer);
                context.OMSetRenderTargets(Some(&[Some(self.probe_rtv.clone())]), None);
                context.OMSetDepthStencilState(&self.depth_off, 0);
                context.OMSetBlendState(None, None, u32::MAX);
                context.IASetInputLayout(None);
                context.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLESTRIP);
                context.VSSetShader(&self.probe_vs, None);
                context.PSSetShader(&self.probe_ps, None);
                context.PSSetConstantBuffers(0, Some(&[Some(self.probe_buf.clone())]));
                context.PSSetShaderResources(0, Some(&[Some(srv.clone())]));
                context.Draw(4, 0);
                context.OMSetRenderTargets(Some(&[None]), None);
                context.PSSetShaderResources(0, Some(&[None]));
                context.CopyResource(&self.probe_staging, &self.probe_rt);
                self.probe_pending = presents;
                self.probe_last_present = presents;
            }

            let cam_consts = if let Some((_, dw, dh, vp_min, vp_max)) = depth_srv.filter(|_| depth_mode != 0) {
                CameraConstants {
                    proj: *proj,
                    depth_params: [
                        depth_mode as f32,
                        dw as f32 / width.max(1) as f32,
                        dh as f32 / height.max(1) as f32,
                        dw.saturating_sub(1) as f32,
                    ],
                    depth_extra: [dh.saturating_sub(1) as f32, vp_min, (vp_max - vp_min).max(1e-5), 0.0],
                }
            } else {
                CameraConstants { proj: *proj, depth_params: [0.0; 4], depth_extra: [0.0; 4] }
            };
            context.UpdateSubresource(
                &self.camera_buf,
                0,
                None,
                &cam_consts as *const CameraConstants as *const c_void,
                0,
                0,
            );
            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            if context.Map(&self.particle_buf, 0, D3D11_MAP_WRITE_DISCARD, 0, Some(&mut mapped)).is_ok() {
                std::ptr::copy_nonoverlapping(
                    data as *const ParticleConstants as *const u8,
                    mapped.pData as *mut u8,
                    std::mem::size_of::<ParticleConstants>(),
                );
                context.Unmap(&self.particle_buf, 0);
            }

            let viewport = D3D11_VIEWPORT {
                TopLeftX: 0.0,
                TopLeftY: 0.0,
                Width: width as f32,
                Height: height as f32,
                MinDepth: 0.0,
                MaxDepth: 1.0,
            };
            context.RSSetViewports(Some(&[viewport]));
            context.RSSetState(&self.rasterizer);
            context.OMSetRenderTargets(Some(&[Some(rtv.clone())]), None);
            context.OMSetDepthStencilState(&self.depth_off, 0);
            context.OMSetBlendState(&self.blend, None, u32::MAX);
            context.IASetInputLayout(None);
            context.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLESTRIP);
            context.VSSetShader(&self.vertex, None);
            context.VSSetConstantBuffers(0, Some(&[Some(self.camera_buf.clone()), Some(self.particle_buf.clone())]));
            context.PSSetShader(&self.pixel, None);
            context.PSSetConstantBuffers(0, Some(&[Some(self.camera_buf.clone())]));
            if let Some((srv, _, _, _, _)) = depth_srv.filter(|_| depth_mode != 0) {
                context.PSSetShaderResources(0, Some(&[Some(srv.clone())]));
            }
            context.DrawInstanced(4, count, 0, 0);
            context.PSSetShaderResources(0, Some(&[None]));
            context.OMSetRenderTargets(Some(&[None]), None);

            if let Some(previous) = previous {
                context1.SwapDeviceContextState(&previous, None);
            }
            IN_DRAW.store(false, Ordering::Relaxed);
            Ok(())
        }
    }

    /// Draws `count` sorted view-space particles into the swapchain backbuffer, sampling `depth_srv` in the pixel
    /// shader for smooth depth occlusion.
    ///
    /// # Safety
    /// Live swapchain on the game's render thread; `count <= MAX_PARTICLES`.
    #[allow(clippy::too_many_arguments)]
    pub(super) unsafe fn draw(
        &mut self,
        swapchain: &IDXGISwapChain,
        proj: &M4,
        data: &ParticleConstants,
        count: u32,
        depth_srv: Option<(&ID3D11ShaderResourceView, u32, u32, f32, f32)>,
        depth_mode: u32,
        p0_view: Option<[f32; 3]>,
        presents: u64,
    ) -> windows::core::Result<()> {
        if count == 0 {
            return Ok(());
        }
        // SAFETY: live device/context/swapchain on the render thread.
        unsafe {
            let back: ID3D11Texture2D = swapchain.GetBuffer(0)?;
            let mut desc = D3D11_TEXTURE2D_DESC::default();
            back.GetDesc(&mut desc);
            let mut rtv = None;
            self.device.CreateRenderTargetView(&back, None, Some(&mut rtv))?;
            let rtv = rtv.unwrap();

            let context: ID3D11DeviceContext = self.device.GetImmediateContext()?;
            self.poll_probe(&context, presents, false);

            let want_probe = depth_srv.is_some()
                && self.probe_pending == 0
                && (self.probe_samples.is_none() || presents.saturating_sub(self.probe_last_present) >= 60);
            let probe_coords = if want_probe && let Some((_, dw, dh, _, _)) = depth_srv {
                let p0_px = p0_view
                    .and_then(|v| {
                        let cw = proj[3][2] * v[2];
                        if cw <= 0.05 {
                            return None;
                        }
                        let nx = (proj[0][0] * v[0] + proj[0][2] * v[2]) / cw;
                        let ny = (proj[1][1] * v[1] + proj[1][2] * v[2]) / cw;
                        let px = ((nx * 0.5 + 0.5) * dw as f32).clamp(0.0, dw.saturating_sub(1) as f32) as u32;
                        let py = ((0.5 - ny * 0.5) * dh as f32).clamp(0.0, dh.saturating_sub(1) as f32) as u32;
                        Some([px, py])
                    })
                    .unwrap_or([dw / 2, dh / 2]);
                Some(ProbeCoords {
                    coords: [
                        [dw / 2, 8.min(dh.saturating_sub(1)), 0, 0],
                        [8.min(dw.saturating_sub(1)), 8.min(dh.saturating_sub(1)), 0, 0],
                        [dw / 2, dh.saturating_sub(16), 0, 0],
                        [p0_px[0], p0_px[1], 0, 0],
                    ],
                })
            } else {
                None
            };

            self.render_into(
                &context,
                &rtv,
                desc.Width,
                desc.Height,
                proj,
                data,
                count,
                depth_srv,
                depth_mode,
                probe_coords,
                presents,
            )
        }
    }
}

/// Compiled once on this PC and kept (shaders.rs): from then on handed over without compiling on the game's
/// render thread (owner 2026-12-01: the game hitched entering the cab).
pub(super) fn compile_src(source: &str, entry: PCSTR, target: PCSTR) -> windows::core::Result<ID3DBlob> {
    if let Some(blob) = crate::shaders::cached(source.as_bytes(), entry, target) {
        return Ok(blob);
    }
    let blob = compile_src_uncached(source, entry, target)?;
    crate::shaders::keep(source.as_bytes(), entry, target, &blob);
    Ok(blob)
}

fn compile_src_uncached(source: &str, entry: PCSTR, target: PCSTR) -> windows::core::Result<ID3DBlob> {
    let mut code = None;
    let mut errors = None;
    // SAFETY: `source`, `entry`, and `target` are static slices/C-strings.
    let result = unsafe {
        D3DCompile(
            source.as_ptr() as *const c_void,
            source.len(),
            None,
            None,
            None,
            entry,
            target,
            0,
            0,
            &mut code,
            Some(&mut errors),
        )
    };
    if let Err(err) = result {
        if let Some(blob) = errors {
            let text = String::from_utf8_lossy(blob_bytes(&blob));
            log!("brake smoke: shader compile error: {text}");
        }
        return Err(err);
    }
    Ok(code.unwrap())
}

fn blob_bytes(blob: &ID3DBlob) -> &[u8] {
    // SAFETY: valid D3D blob returned by `D3DCompile`.
    unsafe { std::slice::from_raw_parts(blob.GetBufferPointer() as *const u8, blob.GetBufferSize()) }
}
