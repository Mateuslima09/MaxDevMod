//! Minimalist MaxDevMod HUD and visible on-screen mouse cursor for the 3D Hose Minigame (`HoseGameUI`).
//!
//! Draws:
//! 1. A compact dark-translucent status pill at the top-center of the screen (graphite, MaxDevMod red
//!    accent, crisp white/gray text, Backspace exit hint).
//! 2. A crisp white-with-black-outline cursor arrow (plus grab/aligned halo) at `state.mouse_uv` so
//!    the mouse pointer is always visible even when ETS2/ATS hides the Windows cursor under DirectInput.

use std::ffi::c_void;
use std::sync::Mutex;

use windows::Win32::Foundation::POINT;
use windows::Win32::Graphics::Direct3D::Fxc::D3DCompile;
use windows::Win32::Graphics::Direct3D::{D3D_PRIMITIVE_TOPOLOGY_TRIANGLESTRIP, ID3DBlob};
use windows::Win32::Graphics::Direct3D11::{
    D3D11_BIND_SHADER_RESOURCE, D3D11_BLEND_DESC, D3D11_BLEND_INV_SRC_ALPHA, D3D11_BLEND_ONE, D3D11_BLEND_OP_ADD,
    D3D11_BLEND_SRC_ALPHA, D3D11_COLOR_WRITE_ENABLE_ALL, D3D11_FILTER_MIN_MAG_MIP_LINEAR,
    D3D11_RENDER_TARGET_BLEND_DESC, D3D11_SAMPLER_DESC, D3D11_SUBRESOURCE_DATA, D3D11_TEXTURE_ADDRESS_CLAMP,
    D3D11_TEXTURE2D_DESC, D3D11_USAGE_IMMUTABLE, D3D11_VIEWPORT, ID3D11BlendState, ID3D11Device, ID3D11PixelShader,
    ID3D11RenderTargetView, ID3D11SamplerState, ID3D11ShaderResourceView, ID3D11Texture2D, ID3D11VertexShader,
};
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC};
use windows::Win32::Graphics::Dxgi::IDXGISwapChain;
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CLEARTYPE_QUALITY, CreateCompatibleDC, CreateDIBSection, CreateFontW,
    CreatePen, CreateSolidBrush, DEFAULT_CHARSET, DIB_RGB_COLORS, DeleteDC, DeleteObject, Ellipse, FW_BOLD,
    FW_EXTRABOLD, FW_SEMIBOLD, GdiFlush, HFONT, HGDIOBJ, NULL_PEN, OUT_DEFAULT_PRECIS, PS_SOLID, Polygon, RoundRect,
    SelectObject, SetBkMode, SetTextColor, TRANSPARENT, TextOutW,
};
use windows::core::{Interface, PCSTR, s};

use super::connection::completed_count;
use super::state::{FeedbackKind, HoseGameState, HoseMode};

const QUAD_HLSL: &[u8] = br#"
Texture2D tex0 : register(t0);
SamplerState samp0 : register(s0);

struct PSIn {
    float4 pos : SV_POSITION;
    float2 uv  : TEXCOORD0;
};

PSIn vs_main(uint id : SV_VertexID) {
    PSIn o;
    float2 uv = float2((id & 1), (id >> 1));
    o.uv = uv;
    o.pos = float4(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.0, 1.0);
    return o;
}

float4 ps_main(PSIn i) : SV_TARGET {
    return tex0.Sample(samp0, i.uv);
}
"#;

struct HudGpu {
    device_raw: usize,
    vs: ID3D11VertexShader,
    ps: ID3D11PixelShader,
    samp: ID3D11SamplerState,
    blend: ID3D11BlendState,
    last_key: String,
    tex_srv: Option<(u32, u32, ID3D11ShaderResourceView)>,
    cursor_normal: Option<ID3D11ShaderResourceView>,
    cursor_grab: Option<ID3D11ShaderResourceView>,
}

// SAFETY: accessed only behind `HUD_GPU` mutex on the D3D11 render thread.
unsafe impl Send for HudGpu {}

static HUD_GPU: Mutex<Option<HudGpu>> = Mutex::new(None);

/// Renders the compact MaxDevMod HUD strip and the visible on-screen mouse cursor.
///
/// # Safety
/// Must be called on the render thread inside `IDXGISwapChain::Present` with a live swapchain.
pub unsafe fn draw_hud(swapchain: *mut c_void, state: &HoseGameState, language: &str) {
    // SAFETY: caller guarantees `swapchain` is live.
    let Some(sc) = (unsafe { IDXGISwapChain::from_raw_borrowed(&swapchain) }) else { return };
    // SAFETY: live swapchain.
    let Ok(backbuf) = (unsafe { sc.GetBuffer::<ID3D11Texture2D>(0) }) else { return };
    let Ok(device) = (unsafe { sc.GetDevice::<ID3D11Device>() }) else { return };
    let Ok(ctx) = (unsafe { device.GetImmediateContext() }) else { return };

    let mut bb_desc = D3D11_TEXTURE2D_DESC::default();
    // SAFETY: valid texture.
    unsafe { backbuf.GetDesc(&mut bb_desc) };
    let (sw, sh) = (bb_desc.Width.max(1) as f32, bb_desc.Height.max(1) as f32);

    let done = completed_count(state);
    let title = match (state.mode, language) {
        (HoseMode::Connect, "pt") => "ENGATE DE MANGUEIRAS",
        (HoseMode::Disconnect, "pt") => "DESENGATE DE MANGUEIRAS",
        (HoseMode::Connect, _) => "HOSE COUPLING",
        (HoseMode::Disconnect, _) => "HOSE UNCOUPLING",
    };
    let subtitle = build_subtitle(state, language);
    let status_bits = [
        state.lines[0].is_connected(),
        state.lines[1].is_connected(),
        state.lines[2].is_connected(),
    ];
    let cache_key = format!("{title}|{done}|{subtitle}|{status_bits:?}");

    let mut guard = HUD_GPU.lock().unwrap_or_else(|e| e.into_inner());
    let dev_raw = device.as_raw() as usize;
    if guard.as_ref().is_none_or(|g| g.device_raw != dev_raw) {
        *guard = init_hud_gpu(&device);
    }
    let Some(gpu) = guard.as_mut() else { return };

    if gpu.last_key != cache_key || gpu.tex_srv.is_none() {
        gpu.tex_srv = paint_banner(&device, title, &subtitle, done, status_bits);
        gpu.last_key = cache_key;
    }

    let mut rtv = None;
    // SAFETY: valid backbuffer.
    if unsafe { device.CreateRenderTargetView(&backbuf, None, Some(&mut rtv)) }.is_err() {
        return;
    }
    let Some(rtv) = rtv else { return };

    let mut prev_rtv: [Option<ID3D11RenderTargetView>; 1] = [None];
    let mut prev_dsv = None;
    let mut prev_vp = [D3D11_VIEWPORT::default(); 1];
    let mut num_vp = 1u32;
    let mut prev_blend = None;
    let mut prev_bf = [0.0f32; 4];
    let mut prev_mask = 0u32;

    // SAFETY: valid render thread context.
    unsafe {
        ctx.OMGetRenderTargets(Some(&mut prev_rtv), Some(&mut prev_dsv));
        ctx.RSGetViewports(&mut num_vp, Some(prev_vp.as_mut_ptr()));
        ctx.OMGetBlendState(Some(&mut prev_blend), Some(&mut prev_bf), Some(&mut prev_mask));

        ctx.OMSetRenderTargets(Some(&[Some(rtv)]), None);
        ctx.OMSetBlendState(&gpu.blend, Some(&[0.0; 4]), u32::MAX);
        ctx.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLESTRIP);
        ctx.VSSetShader(&gpu.vs, None);
        ctx.PSSetShader(&gpu.ps, None);
        ctx.PSSetSamplers(0, Some(&[Some(gpu.samp.clone())]));

        // 1. Top-center minimalist MaxDevMod status pill.
        if let Some((bw, bh, ref srv)) = gpu.tex_srv {
            let x = (sw - bw as f32) * 0.5;
            let y = 20.0f32;
            let vp = D3D11_VIEWPORT {
                TopLeftX: x,
                TopLeftY: y,
                Width: bw as f32,
                Height: bh as f32,
                MinDepth: 0.0,
                MaxDepth: 1.0,
            };
            ctx.RSSetViewports(Some(&[vp]));
            ctx.PSSetShaderResources(0, Some(&[Some(srv.clone())]));
            ctx.Draw(4, 0);
        }

        // 2. Crisp on-screen mouse cursor (arrow or active grab ring).
        let is_grab = state.hovered.is_some() || state.active_hose.is_some();
        let cursor_srv = if is_grab { gpu.cursor_grab.as_ref() } else { gpu.cursor_normal.as_ref() };
        if let Some(csrv) = cursor_srv {
            let csize = 36.0f32;
            let cx = state.mouse_uv[0] * sw - 4.0;
            let cy = state.mouse_uv[1] * sh - 4.0;
            let vp = D3D11_VIEWPORT {
                TopLeftX: cx,
                TopLeftY: cy,
                Width: csize,
                Height: csize,
                MinDepth: 0.0,
                MaxDepth: 1.0,
            };
            ctx.RSSetViewports(Some(&[vp]));
            ctx.PSSetShaderResources(0, Some(&[Some(csrv.clone())]));
            ctx.Draw(4, 0);
        }

        ctx.OMSetRenderTargets(Some(&prev_rtv), prev_dsv.as_ref());
        if num_vp > 0 {
            ctx.RSSetViewports(Some(&prev_vp[..num_vp as usize]));
        }
        ctx.OMSetBlendState(prev_blend.as_ref(), Some(&prev_bf), prev_mask);
    }
}

pub fn reset() {
    *HUD_GPU.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

fn build_subtitle(state: &HoseGameState, language: &str) -> String {
    if let Some(fb) = state.feedback {
        return match (fb.kind, language) {
            (FeedbackKind::Connected(k), "pt") => format!("{} conectada!", k.label("pt")),
            (FeedbackKind::Disconnected(k), "pt") => format!("{} desconectada!", k.label("pt")),
            (FeedbackKind::WrongSocket, "pt") => "Conector incorreto! Encaixe na cor correspondente.".into(),
            (FeedbackKind::NotAligned, "pt") => "Alinhe bem a ponta no conector antes de soltar.".into(),
            (FeedbackKind::Connected(k), _) => format!("{} connected!", k.label("en")),
            (FeedbackKind::Disconnected(k), _) => format!("{} disconnected!", k.label("en")),
            (FeedbackKind::WrongSocket, _) => "Wrong socket! Match the hose color.".into(),
            (FeedbackKind::NotAligned, _) => "Align the connector carefully before releasing.".into(),
        };
    }
    if let Some(active) = state.active_hose {
        return match (state.mode, language) {
            (HoseMode::Connect, "pt") => format!("{} — Arraste até o conector e solte quando ficar verde", active.label("pt")),
            (HoseMode::Disconnect, "pt") => format!("{} — Puxe para trás para destravar", active.label("pt")),
            (HoseMode::Connect, _) => format!("{} — Drag to matching socket and release when green", active.label("en")),
            (HoseMode::Disconnect, _) => format!("{} — Pull back to unlatch", active.label("en")),
        };
    }
    if let Some(hov) = state.hovered {
        return match (state.mode, language) {
            (HoseMode::Connect, "pt") => format!("Segure o botão esquerdo em: {}", hov.label("pt")),
            (HoseMode::Disconnect, "pt") => format!("Segure e puxe para soltar: {}", hov.label("pt")),
            (HoseMode::Connect, _) => format!("Hold left mouse button on: {}", hov.label("en")),
            (HoseMode::Disconnect, _) => format!("Hold and pull to disconnect: {}", hov.label("en")),
        };
    }
    match (state.mode, language) {
        (HoseMode::Connect, "pt") => "Clique e arraste cada mangueira até o conector correspondente · BACKSPACE sair".into(),
        (HoseMode::Disconnect, "pt") => "Segure cada conector na carreta e puxe para desconectar · BACKSPACE sair".into(),
        (HoseMode::Connect, _) => "Click & drag each hose tip to its matching trailer socket · BACKSPACE exit".into(),
        (HoseMode::Disconnect, _) => "Hold each connected plug and pull back to disconnect · BACKSPACE exit".into(),
    }
}

fn paint_cursor(device: &ID3D11Device, highlight: bool) -> Option<ID3D11ShaderResourceView> {
    let size = 36i32;
    // SAFETY: Win32 GDI offscreen bitmap painting; all handles cleaned up before returning.
    unsafe {
        let dc = CreateCompatibleDC(None);
        if dc.is_invalid() {
            return None;
        }
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: size,
                biHeight: -size,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits: *mut c_void = std::ptr::null_mut();
        let Ok(bmp) = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0) else {
            let _ = DeleteDC(dc);
            return None;
        };
        let old_bmp = SelectObject(dc, HGDIOBJ(bmp.0));
        let pixels = std::slice::from_raw_parts_mut(bits.cast::<u32>(), (size * size) as usize);
        pixels.fill(0);

        // Optional highlight ring behind pointer tip when hovering/grabbing a hose.
        if highlight {
            let ring_pen = CreatePen(PS_SOLID, 2, windows::Win32::Foundation::COLORREF(0x0026_26EC));
            let ring_brush = CreateSolidBrush(windows::Win32::Foundation::COLORREF(0x001E_1E40));
            let old_p = SelectObject(dc, HGDIOBJ(ring_pen.0));
            let old_b = SelectObject(dc, HGDIOBJ(ring_brush.0));
            let _ = Ellipse(dc, 1, 1, 15, 15);
            SelectObject(dc, old_p);
            SelectObject(dc, old_b);
            let _ = DeleteObject(HGDIOBJ(ring_pen.0));
            let _ = DeleteObject(HGDIOBJ(ring_brush.0));
        }

        // Crisp pointer arrow with dark outline + bright white fill.
        let pts = [
            POINT { x: 4, y: 4 },
            POINT { x: 4, y: 27 },
            POINT { x: 10, y: 21 },
            POINT { x: 15, y: 31 },
            POINT { x: 19, y: 29 },
            POINT { x: 14, y: 19 },
            POINT { x: 22, y: 19 },
        ];
        let pen = CreatePen(PS_SOLID, 2, windows::Win32::Foundation::COLORREF(0x000A_0A0A));
        let fill = CreateSolidBrush(windows::Win32::Foundation::COLORREF(if highlight { 0x00D8_FAFF } else { 0x00FF_FFFF }));
        let old_p = SelectObject(dc, HGDIOBJ(pen.0));
        let old_b = SelectObject(dc, HGDIOBJ(fill.0));
        let _ = Polygon(dc, &pts);
        SelectObject(dc, old_p);
        SelectObject(dc, old_b);
        let _ = DeleteObject(HGDIOBJ(pen.0));
        let _ = DeleteObject(HGDIOBJ(fill.0));

        let _ = GdiFlush();
        for px in pixels.iter_mut() {
            if *px != 0 {
                *px = 0xFF00_0000 | (*px & 0x00FF_FFFF);
            }
        }

        let tex_desc = D3D11_TEXTURE2D_DESC {
            Width: size as u32,
            Height: size as u32,
            MipLevels: 1,
            ArraySize: 1,
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Usage: D3D11_USAGE_IMMUTABLE,
            BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
            ..Default::default()
        };
        let init_data = D3D11_SUBRESOURCE_DATA {
            pSysMem: bits,
            SysMemPitch: (size * 4) as u32,
            SysMemSlicePitch: 0,
        };
        let mut tex = None;
        let srv = if device.CreateTexture2D(&tex_desc, Some(&init_data), Some(&mut tex)).is_ok() {
            let mut s = None;
            if let Some(t) = tex {
                let _ = device.CreateShaderResourceView(&t, None, Some(&mut s));
            }
            s
        } else {
            None
        };

        SelectObject(dc, old_bmp);
        let _ = DeleteObject(HGDIOBJ(bmp.0));
        let _ = DeleteDC(dc);
        srv
    }
}

fn paint_banner(
    device: &ID3D11Device,
    title: &str,
    subtitle: &str,
    done: usize,
    connected: [bool; 3],
) -> Option<(u32, u32, ID3D11ShaderResourceView)> {
    let w = 600i32;
    let h = 66i32;

    // SAFETY: standard Win32 GDI offscreen DIB painting, all handles deleted before returning.
    unsafe {
        let dc = CreateCompatibleDC(None);
        if dc.is_invalid() {
            return None;
        }
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits: *mut c_void = std::ptr::null_mut();
        let Ok(bmp) = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0) else {
            let _ = DeleteDC(dc);
            return None;
        };
        let old_bmp = SelectObject(dc, HGDIOBJ(bmp.0));
        let pixels = std::slice::from_raw_parts_mut(bits.cast::<u32>(), (w * h) as usize);
        pixels.fill(0);

        let _ = SetBkMode(dc, TRANSPARENT);
        let null_pen = windows::Win32::Graphics::Gdi::GetStockObject(NULL_PEN);
        let old_pen = SelectObject(dc, null_pen);

        let bg_brush = CreateSolidBrush(windows::Win32::Foundation::COLORREF(0x001B_1715));
        let old_brush = SelectObject(dc, HGDIOBJ(bg_brush.0));
        let _ = RoundRect(dc, 0, 0, w, h, 14, 14);
        let _ = DeleteObject(HGDIOBJ(bg_brush.0));

        let red_brush = CreateSolidBrush(windows::Win32::Foundation::COLORREF(0x0026_26DC));
        SelectObject(dc, HGDIOBJ(red_brush.0));
        let _ = RoundRect(dc, 0, 0, 7, h, 6, 6);
        let _ = DeleteObject(HGDIOBJ(red_brush.0));

        let dot_colors = [0x0028_28E0u32, 0x0018_CCF0u32, 0x00B8_B0A8u32];
        for i in 0..3 {
            let cx = w - 82 + (i as i32) * 22;
            let cy = 19;
            let col = if connected[i] { dot_colors[i] } else { 0x003D_3A38 };
            let b = CreateSolidBrush(windows::Win32::Foundation::COLORREF(col));
            SelectObject(dc, HGDIOBJ(b.0));
            let _ = Ellipse(dc, cx - 6, cy - 6, cx + 6, cy + 6);
            let _ = DeleteObject(HGDIOBJ(b.0));
        }

        let mk_font = |size: i32, weight: i32| -> HFONT {
            let face: Vec<u16> = "Segoe UI\0".encode_utf16().collect();
            CreateFontW(
                -size,
                0,
                0,
                0,
                weight,
                0,
                0,
                0,
                DEFAULT_CHARSET,
                OUT_DEFAULT_PRECIS,
                Default::default(),
                CLEARTYPE_QUALITY,
                0,
                windows::core::PCWSTR(face.as_ptr()),
            )
        };
        let f_title = mk_font(16, FW_EXTRABOLD.0 as i32);
        let f_sub = mk_font(13, FW_SEMIBOLD.0 as i32);
        let f_cnt = mk_font(15, FW_BOLD.0 as i32);

        let title_w: Vec<u16> = title.encode_utf16().collect();
        let sub_w: Vec<u16> = subtitle.encode_utf16().collect();
        let prog_str = format!("{done}/3");
        let prog_w: Vec<u16> = prog_str.encode_utf16().collect();

        let old_font = SelectObject(dc, HGDIOBJ(f_title.0));
        let _ = SetTextColor(dc, windows::Win32::Foundation::COLORREF(0x00F6_F4F4));
        let _ = TextOutW(dc, 18, 10, &title_w);

        SelectObject(dc, HGDIOBJ(f_cnt.0));
        let _ = SetTextColor(dc, windows::Win32::Foundation::COLORREF(0x00D8_D4D4));
        let _ = TextOutW(dc, w - 122, 11, &prog_w);

        SelectObject(dc, HGDIOBJ(f_sub.0));
        let _ = SetTextColor(dc, windows::Win32::Foundation::COLORREF(0x00B8_B4B0));
        let _ = TextOutW(dc, 18, 36, &sub_w);

        let _ = GdiFlush();

        for px in pixels.iter_mut() {
            if *px != 0 {
                let b = (*px & 0xFF) as u8;
                let g = ((*px >> 8) & 0xFF) as u8;
                let r = ((*px >> 16) & 0xFF) as u8;
                let alpha: u32 = if r <= 30 && g <= 30 && b <= 35 { 0xD8 } else { 0xFF };
                *px = (alpha << 24) | (*px & 0x00FF_FFFF);
            }
        }

        let tex_desc = D3D11_TEXTURE2D_DESC {
            Width: w as u32,
            Height: h as u32,
            MipLevels: 1,
            ArraySize: 1,
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Usage: D3D11_USAGE_IMMUTABLE,
            BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
            ..Default::default()
        };
        let init_data = D3D11_SUBRESOURCE_DATA {
            pSysMem: bits,
            SysMemPitch: (w * 4) as u32,
            SysMemSlicePitch: 0,
        };
        let mut tex = None;
        let ok = device.CreateTexture2D(&tex_desc, Some(&init_data), Some(&mut tex)).is_ok();
        let srv = if ok {
            let mut s = None;
            if let Some(t) = tex {
                let _ = device.CreateShaderResourceView(&t, None, Some(&mut s));
            }
            s
        } else {
            None
        };

        SelectObject(dc, old_font);
        SelectObject(dc, old_brush);
        SelectObject(dc, old_pen);
        SelectObject(dc, old_bmp);
        let _ = DeleteObject(HGDIOBJ(f_title.0));
        let _ = DeleteObject(HGDIOBJ(f_sub.0));
        let _ = DeleteObject(HGDIOBJ(f_cnt.0));
        let _ = DeleteObject(HGDIOBJ(bmp.0));
        let _ = DeleteDC(dc);

        srv.map(|s| (w as u32, h as u32, s))
    }
}

fn compile_quad(entry: PCSTR, target: PCSTR) -> Option<ID3DBlob> {
    if let Some(blob) = crate::shaders::cached(QUAD_HLSL, entry, target) {
        return Some(blob);
    }
    let mut blob = None;
    let mut err = None;
    // SAFETY: static HLSL source.
    let hr = unsafe {
        D3DCompile(
            QUAD_HLSL.as_ptr().cast(),
            QUAD_HLSL.len(),
            s!("hose_hud.hlsl"),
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
        return None;
    }
    let blob = blob?;
    crate::shaders::keep(QUAD_HLSL, entry, target, &blob);
    Some(blob)
}

fn init_hud_gpu(device: &ID3D11Device) -> Option<HudGpu> {
    let vs_b = compile_quad(s!("vs_main"), s!("vs_5_0"))?;
    let ps_b = compile_quad(s!("ps_main"), s!("ps_5_0"))?;
    // SAFETY: valid bytecode blobs.
    let vs_bytes = unsafe { std::slice::from_raw_parts(vs_b.GetBufferPointer().cast::<u8>(), vs_b.GetBufferSize()) };
    let ps_bytes = unsafe { std::slice::from_raw_parts(ps_b.GetBufferPointer().cast::<u8>(), ps_b.GetBufferSize()) };

    let mut vs = None;
    let mut ps = None;
    // SAFETY: valid device.
    unsafe {
        device.CreateVertexShader(vs_bytes, None, Some(&mut vs)).ok()?;
        device.CreatePixelShader(ps_bytes, None, Some(&mut ps)).ok()?;
    }

    let samp_desc = D3D11_SAMPLER_DESC {
        Filter: D3D11_FILTER_MIN_MAG_MIP_LINEAR,
        AddressU: D3D11_TEXTURE_ADDRESS_CLAMP,
        AddressV: D3D11_TEXTURE_ADDRESS_CLAMP,
        AddressW: D3D11_TEXTURE_ADDRESS_CLAMP,
        ..Default::default()
    };
    let mut samp = None;
    // SAFETY: valid sampler desc.
    unsafe { device.CreateSamplerState(&samp_desc, Some(&mut samp)).ok()? };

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
    // SAFETY: valid blend desc.
    unsafe { device.CreateBlendState(&blend_desc, Some(&mut blend)).ok()? };

    Some(HudGpu {
        device_raw: device.as_raw() as usize,
        vs: vs?,
        ps: ps?,
        samp: samp?,
        blend: blend?,
        last_key: String::new(),
        tex_srv: None,
        cursor_normal: paint_cursor(device, false),
        cursor_grab: paint_cursor(device, true),
    })
}
