//! D3D11/DXGI hooks.
//!
//! Hooks `ID3D11Device::CreateTexture2D` (texture inventory for diagnostics), `CreatePixelShader` (the dirt
//! probe's shader catalogue, see `dirt_probe`), `CreateShaderResourceView` (the
//! tablet's screen texture as the game makes its view: see `screens`),
//! `ID3D11DeviceContext::OMSetRenderTargets*` and `PSSetShaderResources` (screen takeover, see `screens`)
//! and `IDXGISwapChain::Present`/`Present1` (frame clock, heartbeat, renderer info).
//!
//! Function addresses come from the vtables of a throwaway device + swap chain. MinHook patches the
//! function bodies inside d3d11.dll/dxgi.dll, so the hooks apply to the game's own device too.

use std::cell::Cell;
use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU8, AtomicU64, AtomicUsize, Ordering};
use std::sync::{LazyLock, Mutex};

use windows::Win32::Foundation::{HMODULE, HWND, RECT};
use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_HARDWARE;
use windows::Win32::Graphics::Direct3D11::{
    D3D11_CREATE_DEVICE_FLAG, D3D11_MAP, D3D11_MAPPED_SUBRESOURCE, D3D11_SDK_VERSION, D3D11_SUBRESOURCE_DATA,
    D3D11_TEXTURE2D_DESC, D3D11CreateDeviceAndSwapChain, ID3D11Device, ID3D11DeviceContext,
};
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_R8G8B8A8_UNORM, DXGI_MODE_DESC, DXGI_SAMPLE_DESC};
use windows::Win32::Graphics::Dxgi::{
    DXGI_PRESENT_PARAMETERS, DXGI_SWAP_CHAIN_DESC, DXGI_SWAP_EFFECT_DISCARD, DXGI_USAGE_RENDER_TARGET_OUTPUT,
    IDXGIDevice, IDXGISwapChain,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Memory::{PAGE_PROTECTION_FLAGS, PAGE_READWRITE, VirtualProtect};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, GetForegroundWindow, GetWindowRect, IsIconic, IsWindowVisible, WINDOW_EX_STYLE,
    WS_OVERLAPPEDWINDOW,
};
use windows::core::{BOOL, HRESULT, Interface, w};

use crate::hooks::{guarded, hook};
use crate::{bridge, log, screens};

// vtable slots (IUnknown = 0..2)
const VTBL_DEVICE_CREATE_TEXTURE2D: usize = 5;
const VTBL_DEVICE_CREATE_SHADER_RESOURCE_VIEW: usize = 7;
const VTBL_DEVICE_CREATE_PIXEL_SHADER: usize = 15;
const VTBL_CONTEXT_PS_SET_SHADER_RESOURCES: usize = 8;
const VTBL_CONTEXT_MAP: usize = 14;
const VTBL_CONTEXT_UNMAP: usize = 15;
const VTBL_SWAPCHAIN_PRESENT: usize = 8;
const VTBL_SWAPCHAIN1_PRESENT1: usize = 22;
const VTBL_CONTEXT_OM_SET_RENDER_TARGETS: usize = 33;
const VTBL_CONTEXT_OM_SET_RENDER_TARGETS_AND_UAVS: usize = 34;

type CreateTexture2DFn = unsafe extern "system" fn(
    *mut c_void,
    *const D3D11_TEXTURE2D_DESC,
    *const D3D11_SUBRESOURCE_DATA,
    *mut *mut c_void,
) -> HRESULT;
type CreateShaderResourceViewFn =
    unsafe extern "system" fn(*mut c_void, *mut c_void, *const c_void, *mut *mut c_void) -> HRESULT;
type CreatePixelShaderFn =
    unsafe extern "system" fn(*mut c_void, *const c_void, usize, *mut c_void, *mut *mut c_void) -> HRESULT;
type PSSetShaderResourcesFn = unsafe extern "system" fn(*mut c_void, u32, u32, *const *mut c_void);
type ContextMapFn = unsafe extern "system" fn(
    *mut c_void,
    *mut c_void,
    u32,
    D3D11_MAP,
    u32,
    *mut D3D11_MAPPED_SUBRESOURCE,
) -> HRESULT;
type ContextUnmapFn = unsafe extern "system" fn(*mut c_void, *mut c_void, u32);
type PresentFn = unsafe extern "system" fn(*mut c_void, u32, u32) -> HRESULT;
type Present1Fn = unsafe extern "system" fn(*mut c_void, u32, u32, *const DXGI_PRESENT_PARAMETERS) -> HRESULT;
type OMSetRenderTargetsFn = unsafe extern "system" fn(*mut c_void, u32, *const *mut c_void, *mut c_void);
type OMSetRenderTargetsAndUavsFn = unsafe extern "system" fn(
    *mut c_void,
    u32,
    *const *mut c_void,
    *mut c_void,
    u32,
    u32,
    *const *mut c_void,
    *const u32,
);

static ORIG_CREATE_TEXTURE2D: AtomicUsize = AtomicUsize::new(0);
static ORIG_CREATE_SHADER_RESOURCE_VIEW: AtomicUsize = AtomicUsize::new(0);
static ORIG_CREATE_PIXEL_SHADER: AtomicUsize = AtomicUsize::new(0);
static ORIG_PS_SET_SHADER_RESOURCES: AtomicUsize = AtomicUsize::new(0);
static ORIG_PRESENT: AtomicUsize = AtomicUsize::new(0);
static ORIG_PRESENT1: AtomicUsize = AtomicUsize::new(0);
static PRESENT_SLOT: AtomicUsize = AtomicUsize::new(0);
static PRESENT1_SLOT: AtomicUsize = AtomicUsize::new(0);
static ORIG_OM_SET_RENDER_TARGETS: AtomicUsize = AtomicUsize::new(0);
static ORIG_OM_SET_RENDER_TARGETS_AND_UAVS: AtomicUsize = AtomicUsize::new(0);
static REAL_CONTEXT_MAP: AtomicUsize = AtomicUsize::new(0);
static REAL_CONTEXT_UNMAP: AtomicUsize = AtomicUsize::new(0);

static FRAME: AtomicU64 = AtomicU64::new(0);
static FIRST_PRESENT_LOGGED: AtomicBool = AtomicBool::new(false);
static OM_CALLS_WITHOUT_PRESENT: AtomicU64 = AtomicU64::new(0);
static PRESENT_INLINE_UPGRADED: AtomicBool = AtomicBool::new(false);

/// Calls `d3d11.dll`'s real `ID3D11DeviceContext::Map` directly, bypassing any vtable wrapper (e.g. SnowyMoon).
///
/// # Safety
/// Live immediate `ID3D11DeviceContext` and `ID3D11Resource` on the render thread.
pub unsafe fn call_real_map(
    context: *mut c_void,
    resource: *mut c_void,
    subresource: u32,
    map_type: D3D11_MAP,
    map_flags: u32,
    mapped: *mut D3D11_MAPPED_SUBRESOURCE,
) -> HRESULT {
    let addr = REAL_CONTEXT_MAP.load(Ordering::Acquire);
    if addr != 0 {
        // SAFETY: `addr` was read from `d3d11.dll`'s real `ID3D11DeviceContext` vtable slot 14.
        let f: ContextMapFn = unsafe { std::mem::transmute(addr) };
        return unsafe { f(context, resource, subresource, map_type, map_flags, mapped) };
    }
    unsafe {
        if let Some(ctx) = ID3D11DeviceContext::from_raw_borrowed(&context)
            && let Some(res) = windows::Win32::Graphics::Direct3D11::ID3D11Resource::from_raw_borrowed(&resource)
        {
            return ctx.Map(res, subresource, map_type, map_flags, Some(mapped)).into();
        }
    }
    HRESULT(-1)
}

/// Calls `d3d11.dll`'s real `ID3D11DeviceContext::Unmap` directly, bypassing any vtable wrapper (e.g. SnowyMoon).
///
/// # Safety
/// Live immediate `ID3D11DeviceContext` and `ID3D11Resource` previously mapped on the render thread.
pub unsafe fn call_real_unmap(context: *mut c_void, resource: *mut c_void, subresource: u32) {
    let addr = REAL_CONTEXT_UNMAP.load(Ordering::Acquire);
    if addr != 0 {
        // SAFETY: `addr` was read from `d3d11.dll`'s real `ID3D11DeviceContext` vtable slot 15.
        let f: ContextUnmapFn = unsafe { std::mem::transmute(addr) };
        unsafe { f(context, resource, subresource) };
        return;
    }
    unsafe {
        if let Some(ctx) = ID3D11DeviceContext::from_raw_borrowed(&context)
            && let Some(res) = windows::Win32::Graphics::Direct3D11::ID3D11Resource::from_raw_borrowed(&resource)
        {
            ctx.Unmap(res, subresource);
        }
    }
}

/// Calls `d3d11.dll`'s real `ID3D11DeviceContext::OMSetRenderTargets` directly, bypassing any vtable wrapper
/// (e.g. SnowyMoon) so mid-G-buffer private tagging never confuses external lighting/skybox pass trackers.
///
/// # Safety
/// Live immediate `ID3D11DeviceContext`, valid RTV pointer array of length `count`, and optional DSV pointer.
pub unsafe fn call_real_om_set_render_targets(
    context: *mut c_void,
    count: u32,
    views: *const *mut c_void,
    dsv: *mut c_void,
) {
    let addr = ORIG_OM_SET_RENDER_TARGETS.load(Ordering::Acquire);
    if addr != 0 {
        // SAFETY: trampoline to `d3d11.dll`'s real `OMSetRenderTargets` stored at `install`.
        let f: OMSetRenderTargetsFn = unsafe { std::mem::transmute(addr) };
        unsafe { f(context, count, views, dsv) };
    }
}

/// `d3d11.dll`'s own `ID3D11DeviceContext` functions for the state calls the dirt tag pass makes, read from the
/// throwaway context's vtable at [`install`] (none of these slots is hooked, so the addresses are the real bodies).
///
/// The tag pass must read *and* restore the game's pipeline state through one and the same path. Mixing the two
/// (getters and some setters through a proxy's wrapped vtable such as SnowyMoon's, `OMSetRenderTargets` and the draw
/// straight into `d3d11.dll`) crashed the game inside SnowyMoon's `dxgi.dll` on the first tagged draw (owner,
/// 2026-12-19 14:04: ACCESS_VIOLATION in `d3d11.dll` called by `dxgi.dll` called by the plugin, as the truck appeared):
/// the wrapper's view of the state and the real one drifted apart. Going through `d3d11.dll` for every call keeps the
/// pass invisible to the proxy and costs nothing of its per-call overhead (the FPS / GPU-use drop).
pub mod real_ctx {
    use std::ffi::c_void;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use windows::Win32::Graphics::Direct3D11::{
        D3D11_VIEWPORT, ID3D11BlendState, ID3D11Buffer, ID3D11DepthStencilState, ID3D11DepthStencilView,
        ID3D11PixelShader, ID3D11RasterizerState, ID3D11RenderTargetView,
    };
    use windows::core::Interface;

    pub(super) const PS_SET_SHADER: usize = 9;
    pub(super) const PS_SET_CONSTANT_BUFFERS: usize = 16;
    pub(super) const OM_SET_BLEND_STATE: usize = 35;
    pub(super) const OM_SET_DEPTH_STENCIL_STATE: usize = 36;
    pub(super) const RS_SET_STATE: usize = 43;
    pub(super) const PS_GET_SHADER: usize = 74;
    pub(super) const PS_GET_CONSTANT_BUFFERS: usize = 77;
    pub(super) const OM_GET_RENDER_TARGETS: usize = 89;
    pub(super) const OM_GET_BLEND_STATE: usize = 91;
    pub(super) const OM_GET_DEPTH_STENCIL_STATE: usize = 92;
    pub(super) const RS_GET_STATE: usize = 94;
    pub(super) const RS_GET_VIEWPORTS: usize = 95;

    pub(super) const SLOTS: [usize; 12] = [
        PS_SET_SHADER,
        PS_SET_CONSTANT_BUFFERS,
        OM_SET_BLEND_STATE,
        OM_SET_DEPTH_STENCIL_STATE,
        RS_SET_STATE,
        PS_GET_SHADER,
        PS_GET_CONSTANT_BUFFERS,
        OM_GET_RENDER_TARGETS,
        OM_GET_BLEND_STATE,
        OM_GET_DEPTH_STENCIL_STATE,
        RS_GET_STATE,
        RS_GET_VIEWPORTS,
    ];

    /// Indexed by vtable slot (only [`SLOTS`] are filled).
    pub(super) static FNS: [AtomicUsize; 96] = [const { AtomicUsize::new(0) }; 96];

    /// Whether every function was found (else the tag pass must not run on a proxied context).
    pub fn ready() -> bool {
        SLOTS.iter().all(|&s| FNS[s].load(Ordering::Acquire) != 0)
    }

    fn f(slot: usize) -> usize {
        FNS[slot].load(Ordering::Acquire)
    }

    fn raw<T: Interface>(v: Option<&T>) -> *mut c_void {
        v.map_or(std::ptr::null_mut(), |v| v.as_raw())
    }

    /// # Safety
    /// For all below: `ctx` is the game's live immediate context, on the render thread, and [`ready`] is true.
    pub unsafe fn rs_get_viewports(ctx: *mut c_void, count: &mut u32, vp: *mut D3D11_VIEWPORT) {
        type F = unsafe extern "system" fn(*mut c_void, *mut u32, *mut D3D11_VIEWPORT);
        unsafe { std::mem::transmute::<usize, F>(f(RS_GET_VIEWPORTS))(ctx, count, vp) }
    }

    /// # Safety
    /// See [`rs_get_viewports`].
    pub unsafe fn om_get_render_targets(
        ctx: *mut c_void,
        rtvs: &mut [Option<ID3D11RenderTargetView>; 8],
        dsv: &mut Option<ID3D11DepthStencilView>,
    ) {
        type F = unsafe extern "system" fn(*mut c_void, u32, *mut *mut c_void, *mut *mut c_void);
        let mut r = [std::ptr::null_mut(); 8];
        let mut d = std::ptr::null_mut();
        unsafe {
            std::mem::transmute::<usize, F>(f(OM_GET_RENDER_TARGETS))(ctx, 8, r.as_mut_ptr(), &mut d);
            for (out, p) in rtvs.iter_mut().zip(r) {
                *out = (!p.is_null()).then(|| ID3D11RenderTargetView::from_raw(p));
            }
            *dsv = (!d.is_null()).then(|| ID3D11DepthStencilView::from_raw(d));
        }
    }

    /// # Safety
    /// See [`rs_get_viewports`].
    pub unsafe fn om_get_depth_stencil_state(ctx: *mut c_void) -> (Option<ID3D11DepthStencilState>, u32) {
        type F = unsafe extern "system" fn(*mut c_void, *mut *mut c_void, *mut u32);
        let mut p = std::ptr::null_mut();
        let mut stencil_ref = 0u32;
        unsafe {
            std::mem::transmute::<usize, F>(f(OM_GET_DEPTH_STENCIL_STATE))(ctx, &mut p, &mut stencil_ref);
            ((!p.is_null()).then(|| ID3D11DepthStencilState::from_raw(p)), stencil_ref)
        }
    }

    /// # Safety
    /// See [`rs_get_viewports`].
    pub unsafe fn om_get_blend_state(ctx: *mut c_void) -> (Option<ID3D11BlendState>, [f32; 4], u32) {
        type F = unsafe extern "system" fn(*mut c_void, *mut *mut c_void, *mut f32, *mut u32);
        let mut p = std::ptr::null_mut();
        let mut factor = [0.0f32; 4];
        let mut mask = 0xFFFF_FFFFu32;
        unsafe {
            std::mem::transmute::<usize, F>(f(OM_GET_BLEND_STATE))(ctx, &mut p, factor.as_mut_ptr(), &mut mask);
            ((!p.is_null()).then(|| ID3D11BlendState::from_raw(p)), factor, mask)
        }
    }

    /// # Safety
    /// See [`rs_get_viewports`].
    pub unsafe fn ps_get_shader(ctx: *mut c_void) -> Option<ID3D11PixelShader> {
        type F = unsafe extern "system" fn(*mut c_void, *mut *mut c_void, *mut *mut c_void, *mut u32);
        let mut p = std::ptr::null_mut();
        let mut n = 0u32;
        unsafe {
            std::mem::transmute::<usize, F>(f(PS_GET_SHADER))(ctx, &mut p, std::ptr::null_mut(), &mut n);
            (!p.is_null()).then(|| ID3D11PixelShader::from_raw(p))
        }
    }

    /// # Safety
    /// See [`rs_get_viewports`].
    pub unsafe fn ps_get_constant_buffer0(ctx: *mut c_void) -> Option<ID3D11Buffer> {
        type F = unsafe extern "system" fn(*mut c_void, u32, u32, *mut *mut c_void);
        let mut p = std::ptr::null_mut();
        unsafe {
            std::mem::transmute::<usize, F>(f(PS_GET_CONSTANT_BUFFERS))(ctx, 0, 1, &mut p);
            (!p.is_null()).then(|| ID3D11Buffer::from_raw(p))
        }
    }

    /// # Safety
    /// See [`rs_get_viewports`].
    pub unsafe fn rs_get_state(ctx: *mut c_void) -> Option<ID3D11RasterizerState> {
        type F = unsafe extern "system" fn(*mut c_void, *mut *mut c_void);
        let mut p = std::ptr::null_mut();
        unsafe {
            std::mem::transmute::<usize, F>(f(RS_GET_STATE))(ctx, &mut p);
            (!p.is_null()).then(|| ID3D11RasterizerState::from_raw(p))
        }
    }

    /// # Safety
    /// See [`rs_get_viewports`].
    pub unsafe fn om_set_depth_stencil_state(ctx: *mut c_void, ds: Option<&ID3D11DepthStencilState>, stencil_ref: u32) {
        type F = unsafe extern "system" fn(*mut c_void, *mut c_void, u32);
        unsafe { std::mem::transmute::<usize, F>(f(OM_SET_DEPTH_STENCIL_STATE))(ctx, raw(ds), stencil_ref) }
    }

    /// # Safety
    /// See [`rs_get_viewports`].
    pub unsafe fn om_set_blend_state(ctx: *mut c_void, bs: Option<&ID3D11BlendState>, factor: Option<&[f32; 4]>, mask: u32) {
        type F = unsafe extern "system" fn(*mut c_void, *mut c_void, *const f32, u32);
        let factor = factor.map_or(std::ptr::null(), |f| f.as_ptr());
        unsafe { std::mem::transmute::<usize, F>(f(OM_SET_BLEND_STATE))(ctx, raw(bs), factor, mask) }
    }

    /// # Safety
    /// See [`rs_get_viewports`].
    pub unsafe fn rs_set_state(ctx: *mut c_void, rs: Option<&ID3D11RasterizerState>) {
        type F = unsafe extern "system" fn(*mut c_void, *mut c_void);
        unsafe { std::mem::transmute::<usize, F>(f(RS_SET_STATE))(ctx, raw(rs)) }
    }

    /// # Safety
    /// See [`rs_get_viewports`].
    pub unsafe fn ps_set_shader(ctx: *mut c_void, ps: Option<&ID3D11PixelShader>) {
        type F = unsafe extern "system" fn(*mut c_void, *mut c_void, *const *mut c_void, u32);
        unsafe { std::mem::transmute::<usize, F>(f(PS_SET_SHADER))(ctx, raw(ps), std::ptr::null(), 0) }
    }

    /// # Safety
    /// See [`rs_get_viewports`].
    pub unsafe fn ps_set_constant_buffer0(ctx: *mut c_void, cb: Option<&ID3D11Buffer>) {
        type F = unsafe extern "system" fn(*mut c_void, u32, u32, *const *mut c_void);
        let p = raw(cb);
        unsafe { std::mem::transmute::<usize, F>(f(PS_SET_CONSTANT_BUFFERS))(ctx, 0, 1, &p) }
    }
}

/// Whether a proxy `dxgi.dll` (such as SnowyMoon Lighting v2) was detected bypassing the system swapchain vtable.
pub fn has_proxy_dxgi() -> bool {
    PRESENT_INLINE_UPGRADED.load(Ordering::Relaxed)
}

thread_local! {
    static IN_ORIGINAL_PRESENT: Cell<bool> = const { Cell::new(false) };
}

struct OriginalPresentGuard(bool);

impl OriginalPresentGuard {
    fn enter() -> Self {
        Self(IN_ORIGINAL_PRESENT.with(|flag| flag.replace(true)))
    }
}

impl Drop for OriginalPresentGuard {
    fn drop(&mut self) {
        IN_ORIGINAL_PRESENT.with(|flag| flag.set(self.0));
    }
}

/// Whether this thread is currently inside the original `Present`/`Present1` chain
/// (where external overlays like RTSS / MSI Afterburner draw their OSD).
pub fn in_original_present() -> bool {
    IN_ORIGINAL_PRESENT.with(Cell::get)
}
/// How often (game frames) the game's window is looked at, and how it was as last logged (0: not yet;
/// [`window_mode`]'s).
const WINDOW_EVERY_FRAMES: u64 = 120;
static WINDOW_MODE: AtomicU8 = AtomicU8::new(0);
/// The game's window (its swap chain's), as last looked at (0: not yet).
static GAME_WINDOW: AtomicIsize = AtomicIsize::new(0);
static TEXTURES_DIRTY: AtomicBool = AtomicBool::new(false);

/// How often (in presented frames) the texture table is rewritten to disk.
const DUMP_EVERY_FRAMES: u64 = 300;

#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
struct TexKey {
    width: u32,
    height: u32,
    mips: u32,
    array: u32,
    format: i32,
    samples: u32,
    usage: i32,
    bind: u32,
    cpu: u32,
    misc: u32,
    initial_data: bool,
}

#[derive(Clone, Copy)]
struct TexStat {
    count: u64,
    first_frame: u64,
    last_frame: u64,
}

static TEXTURES: LazyLock<Mutex<HashMap<TexKey, TexStat>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

/// # Safety
/// In the game's process, before the hooks are switched on ([`crate::hooks::enable_all`]).
pub unsafe fn install() -> Result<(), String> {
    // SAFETY: the vtables are d3d11.dll's and dxgi.dll's own (`dummy_vtables`), each slot within them (the
    // slot numbers are the interfaces' fixed layout); hooked with detours of their exact signatures (below).
    unsafe {
        let DummyVtables { device: device_vtbl, context: context_vtbl, swapchain: swapchain_vtbl } = dummy_vtables()?;

        let create_texture2d = *device_vtbl.add(VTBL_DEVICE_CREATE_TEXTURE2D);

        hook(create_texture2d, create_texture2d_hook as *mut c_void, &ORIG_CREATE_TEXTURE2D, "CreateTexture2D")?;
        hook(
            *device_vtbl.add(VTBL_DEVICE_CREATE_SHADER_RESOURCE_VIEW),
            create_shader_resource_view_hook as *mut c_void,
            &ORIG_CREATE_SHADER_RESOURCE_VIEW,
            "CreateShaderResourceView",
        )?;
        hook(
            *device_vtbl.add(VTBL_DEVICE_CREATE_PIXEL_SHADER),
            create_pixel_shader_hook as *mut c_void,
            &ORIG_CREATE_PIXEL_SHADER,
            "CreatePixelShader",
        )?;
        hook(
            *context_vtbl.add(VTBL_CONTEXT_PS_SET_SHADER_RESOURCES),
            ps_set_shader_resources_hook as *mut c_void,
            &ORIG_PS_SET_SHADER_RESOURCES,
            "PSSetShaderResources",
        )?;
        // Vtable-hook Present / Present1 instead of inline-patching dxgi.dll with MinHook, so overlays
        // like RTSS / MSI Afterburner see an unmodified dxgi.dll prologue and never crash on unload.
        hook_vtable_slot(
            swapchain_vtbl,
            VTBL_SWAPCHAIN_PRESENT,
            present_hook as *const () as usize,
            &ORIG_PRESENT,
            &PRESENT_SLOT,
            "Present",
        )?;
        hook_vtable_slot(
            swapchain_vtbl,
            VTBL_SWAPCHAIN1_PRESENT1,
            present1_hook as *const () as usize,
            &ORIG_PRESENT1,
            &PRESENT1_SLOT,
            "Present1",
        )?;
        REAL_CONTEXT_MAP.store(*context_vtbl.add(VTBL_CONTEXT_MAP), Ordering::Release);
        REAL_CONTEXT_UNMAP.store(*context_vtbl.add(VTBL_CONTEXT_UNMAP), Ordering::Release);
        for slot in real_ctx::SLOTS {
            real_ctx::FNS[slot].store(*context_vtbl.add(slot), Ordering::Release);
        }
        hook(
            *context_vtbl.add(VTBL_CONTEXT_OM_SET_RENDER_TARGETS),
            om_set_render_targets_hook as *mut c_void,
            &ORIG_OM_SET_RENDER_TARGETS,
            "OMSetRenderTargets",
        )?;
        hook(
            *context_vtbl.add(VTBL_CONTEXT_OM_SET_RENDER_TARGETS_AND_UAVS),
            om_set_render_targets_and_uavs_hook as *mut c_void,
            &ORIG_OM_SET_RENDER_TARGETS_AND_UAVS,
            "OMSetRenderTargetsAndUnorderedAccessViews",
        )?;
        // The mirrors' camera probe's calls (`mirror_camera_probe`).
        // Its context is an ID3D11DeviceContext1 too on Windows 8 and later (the plugin needs Windows 10).
        let context1 = true;
        crate::mirror_camera_probe::install(context_vtbl, context1);
        crate::query_probe::install(device_vtbl, context_vtbl)?;
        Ok(())
    }
}

/// Diagnostics and vtable restoration on unload (MinHook hooks are removed by `hooks::remove_all`).
pub fn on_unload() {
    // SAFETY: slots were saved by `hook_vtable_slot` from `dxgi.dll`'s live swapchain vtable.
    unsafe {
        restore_vtable_slot(&PRESENT_SLOT, &ORIG_PRESENT);
        restore_vtable_slot(&PRESENT1_SLOT, &ORIG_PRESENT1);
    }
    if crate::probes::on(crate::probes::Probe::Textures) {
        dump_textures();
    }
    screens::log_stats();
}

unsafe fn hook_vtable_slot(
    vtbl: *const usize,
    slot: usize,
    detour: usize,
    original: &AtomicUsize,
    slot_addr: &AtomicUsize,
    name: &str,
) -> Result<(), String> {
    unsafe {
        let entry = vtbl.add(slot) as *mut usize;
        let orig = *entry;
        original.store(orig, Ordering::Release);
        let mut old = PAGE_PROTECTION_FLAGS(0);
        VirtualProtect(entry as *const c_void, std::mem::size_of::<usize>(), PAGE_READWRITE, &mut old)
            .map_err(|e| format!("VirtualProtect {name}: {e}"))?;
        std::ptr::write_volatile(entry, detour);
        let _ = VirtualProtect(entry as *const c_void, std::mem::size_of::<usize>(), old, &mut old);
        slot_addr.store(entry as usize, Ordering::Release);
        log!("vtable-hooked {name} at slot {slot} ({orig:#x})");
        Ok(())
    }
}

unsafe fn restore_vtable_slot(slot_addr: &AtomicUsize, original: &AtomicUsize) {
    let addr = slot_addr.swap(0, Ordering::AcqRel);
    let orig = original.load(Ordering::Acquire);
    if addr == 0 || orig == 0 {
        return;
    }
    unsafe {
        let entry = addr as *mut usize;
        let mut old = PAGE_PROTECTION_FLAGS(0);
        if VirtualProtect(entry as *const c_void, std::mem::size_of::<usize>(), PAGE_READWRITE, &mut old).is_ok() {
            std::ptr::write_volatile(entry, orig);
            let _ = VirtualProtect(entry as *const c_void, std::mem::size_of::<usize>(), old, &mut old);
        }
    }
}

struct DummyVtables {
    device: *const usize,
    context: *const usize,
    swapchain: *const usize,
}

/// Creates a hidden window + D3D11 device + swap chain and returns their vtable pointers.
///
/// # Safety
/// On a thread that may own a window (the game's main thread, at init).
unsafe fn dummy_vtables() -> Result<DummyVtables, String> {
    // SAFETY: a hidden window of the system's own `STATIC` class, made and destroyed here, its strings static.
    unsafe {
        let hinstance = GetModuleHandleW(None).map_err(|e| format!("GetModuleHandleW: {e}"))?;
        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("STATIC"),
            w!("westplay-dummy"),
            WS_OVERLAPPEDWINDOW,
            0,
            0,
            64,
            64,
            None,
            None,
            Some(hinstance.into()),
            None,
        )
        .map_err(|e| format!("CreateWindowExW: {e}"))?;

        let result = create_dummy_device(hwnd);
        let _ = DestroyWindow(hwnd);
        result
    }
}

/// # Safety
/// `hwnd` is a live window of this thread's.
unsafe fn create_dummy_device(hwnd: HWND) -> Result<DummyVtables, String> {
    // SAFETY: a throwaway device and swap chain on `hwnd` (the caller's, alive through the call), their
    // descriptions locals; their vtables stay valid after they go (they're the DLLs', not the objects').
    unsafe {
        let desc = DXGI_SWAP_CHAIN_DESC {
            BufferDesc: DXGI_MODE_DESC {
                Width: 64,
                Height: 64,
                Format: DXGI_FORMAT_R8G8B8A8_UNORM,
                ..Default::default()
            },
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
            BufferCount: 1,
            OutputWindow: hwnd,
            Windowed: BOOL::from(true),
            SwapEffect: DXGI_SWAP_EFFECT_DISCARD,
            Flags: 0,
        };
        let mut swapchain: Option<IDXGISwapChain> = None;
        let mut device: Option<ID3D11Device> = None;
        let mut context: Option<ID3D11DeviceContext> = None;
        D3D11CreateDeviceAndSwapChain(
            None,
            D3D_DRIVER_TYPE_HARDWARE,
            HMODULE::default(),
            D3D11_CREATE_DEVICE_FLAG(0),
            None,
            D3D11_SDK_VERSION,
            Some(&desc),
            Some(&mut swapchain),
            Some(&mut device),
            None,
            Some(&mut context),
        )
        .map_err(|e| format!("D3D11CreateDeviceAndSwapChain: {e}"))?;

        let device = device.ok_or("no dummy device")?;
        let context = context.ok_or("no dummy context")?;
        let swapchain = swapchain.ok_or("no dummy swap chain")?;
        // vtables live in d3d11.dll/dxgi.dll and stay valid after the dummy objects are released.
        Ok(DummyVtables {
            device: vtable(device.as_raw()),
            context: vtable(context.as_raw()),
            swapchain: vtable(swapchain.as_raw()),
        })
    }
}

/// # Safety
/// `object` is a live COM object.
unsafe fn vtable(object: *mut c_void) -> *const usize {
    // SAFETY: a COM object starts with its vtable's address.
    unsafe { *(object as *const *const usize) }
}

/// # Safety
/// Called in place of `ID3D11Device::CreateTexture2D`, with its arguments.
unsafe extern "system" fn create_texture2d_hook(
    this: *mut c_void,
    desc: *const D3D11_TEXTURE2D_DESC,
    initial_data: *const D3D11_SUBRESOURCE_DATA,
    texture: *mut *mut c_void,
) -> HRESULT {
    // SAFETY: the trampoline was stored before the hooks were switched on (`install`, then `enable_all`), so it's
    // the original function, called with the game's arguments as they came; the description is
    // looked at only when set.
    unsafe {
        let original: CreateTexture2DFn = std::mem::transmute(ORIG_CREATE_TEXTURE2D.load(Ordering::Acquire));
        let result = original(this, desc, initial_data, texture);
        if !crate::hires::in_blit()
            && let Some(desc) = desc.as_ref()
        {
            guarded(|| record_texture(desc, !initial_data.is_null()));
        }
        result
    }
}

/// # Safety
/// Called in place of `ID3D11Device::CreateShaderResourceView`, with its arguments.
unsafe extern "system" fn create_shader_resource_view_hook(
    this: *mut c_void,
    resource: *mut c_void,
    desc: *const c_void,
    view: *mut *mut c_void,
) -> HRESULT {
    // SAFETY: the trampoline was stored before the hooks were switched on (`install`, then `enable_all`), so it's
    // the original function, called with the game's arguments as they came; the view it made (and the resource
    // the game gave) are looked at only when it made one.
    unsafe {
        let original: CreateShaderResourceViewFn =
            std::mem::transmute(ORIG_CREATE_SHADER_RESOURCE_VIEW.load(Ordering::Acquire));
        let result = original(this, resource, desc, view);
        if !crate::hires::in_blit() && result.is_ok() && !resource.is_null() && !view.is_null() && !(*view).is_null() {
            let made = *view;
            guarded(|| screens::on_view_created(resource, made));
        }
        result
    }
}

/// # Safety
/// Called in place of `ID3D11Device::CreatePixelShader`, with its arguments.
unsafe extern "system" fn create_pixel_shader_hook(
    this: *mut c_void,
    bytecode: *const c_void,
    length: usize,
    linkage: *mut c_void,
    shader: *mut *mut c_void,
) -> HRESULT {
    // SAFETY: the trampoline was stored before the hooks were switched on (`install`, then `enable_all`), so it's
    // the original function, called with the game's arguments as they came; the bytecode (`length` bytes, the
    // game's) is read only when a shader was made from it.
    unsafe {
        let original: CreatePixelShaderFn = std::mem::transmute(ORIG_CREATE_PIXEL_SHADER.load(Ordering::Acquire));
        let result = original(this, bytecode, length, linkage, shader);
        if result.is_ok() && !bytecode.is_null() && length > 0 && !shader.is_null() && !(*shader).is_null() {
            let made = *shader as usize;
            let bytes = std::slice::from_raw_parts(bytecode as *const u8, length);
            guarded(|| crate::dirt_probe::on_pixel_shader_created(bytes, made));
        }
        result
    }
}
/// # Safety
/// Called in place of `ID3D11DeviceContext::PSSetShaderResources`, with its arguments.
unsafe extern "system" fn ps_set_shader_resources_hook(
    this: *mut c_void,
    start_slot: u32,
    count: u32,
    views: *const *mut c_void,
) {
    // SAFETY: the game's own arguments, looked at before they're bound (`on_set_shader_resources`); then
    // the trampoline was stored before the hooks were switched on (`install`, then `enable_all`), so it's
    // the original function, called with the game's arguments as they came (or with our high-res GPS SRV swapped in).
    unsafe {
        let original: PSSetShaderResourcesFn =
            std::mem::transmute(ORIG_PS_SET_SHADER_RESOURCES.load(Ordering::Acquire));
        if crate::hires::in_blit()
            || crate::dirt_render::in_draw()
            || in_original_present()
            || crate::telemetry::paused()
        {
            return original(this, start_slot, count, views);
        }
        let mut swapped = std::mem::MaybeUninit::<[*mut c_void; 128]>::uninit();
        let mut replaced = false;
        guarded(|| {
            screens::on_set_shader_resources(this, count, views);
            crate::hide_virtual::on_ps_resources(start_slot, count, views);
            crate::mirror::on_ps_resources(this, count, views);
            if crate::hires::wants_substitution() {
                let buf = swapped.as_mut_ptr();
                replaced = crate::hires::substitute_views(count, views, &mut *buf);
            }
        });
        let bound = if replaced { swapped.as_ptr() as *const *mut c_void } else { views };
        original(this, start_slot, count, bound)
    }
}

/// Fallback when a proxy `dxgi.dll` (such as SnowyMoon) bypasses the system `dxgi.dll` swapchain vtable by calling
/// the saved `Present`/`Present1` function pointer directly: restores the vtable slots and installs inline MinHooks
/// on the underlying `dxgi.dll` functions so our visual overlays (floating screen, phone, HUDs) still render.
unsafe fn maybe_upgrade_present_to_inline() {
    if FIRST_PRESENT_LOGGED.load(Ordering::Relaxed) || PRESENT_INLINE_UPGRADED.load(Ordering::Relaxed) {
        return;
    }
    if OM_CALLS_WITHOUT_PRESENT.fetch_add(1, Ordering::Relaxed) < 200 {
        return;
    }
    if PRESENT_INLINE_UPGRADED.swap(true, Ordering::AcqRel) {
        return;
    }
    let orig_p = ORIG_PRESENT.load(Ordering::Acquire);
    let orig_p1 = ORIG_PRESENT1.load(Ordering::Acquire);
    // SAFETY: restoring the vtable slots we patched in `install`, then inline-hooking the original functions.
    unsafe {
        restore_vtable_slot(&PRESENT_SLOT, &ORIG_PRESENT);
        restore_vtable_slot(&PRESENT1_SLOT, &ORIG_PRESENT1);
        let mut ok = false;
        if orig_p != 0 && hook(orig_p, present_hook as *mut c_void, &ORIG_PRESENT, "Present (inline)").is_ok() {
            if crate::hooks::enable(orig_p).is_ok() {
                ok = true;
            }
        }
        if orig_p1 != 0 && hook(orig_p1, present1_hook as *mut c_void, &ORIG_PRESENT1, "Present1 (inline)").is_ok() {
            if crate::hooks::enable(orig_p1).is_ok() {
                ok = true;
            }
        }
        log!(
            "present: vtable hook bypassed (proxy dxgi.dll); inline fallback {}",
            if ok { "active" } else { "failed" }
        );
    }
}

/// # Safety
/// Called in place of `ID3D11DeviceContext::OMSetRenderTargets`, with its arguments.
unsafe extern "system" fn om_set_render_targets_hook(
    this: *mut c_void,
    count: u32,
    views: *const *mut c_void,
    depth_stencil: *mut c_void,
) {
    // SAFETY: the game's own arguments, looked at first (`on_set_render_targets`); then
    // the trampoline was stored before the hooks were switched on (`install`, then `enable_all`), so it's
    // the original function, called with the game's arguments as they came.
    unsafe {
        let original: OMSetRenderTargetsFn = std::mem::transmute(ORIG_OM_SET_RENDER_TARGETS.load(Ordering::Acquire));
        if crate::hires::in_blit() || crate::dirt_render::in_draw() || in_original_present() {
            return original(this, count, views, depth_stencil);
        }
        guarded(|| maybe_upgrade_present_to_inline());
        guarded(|| screens::on_set_render_targets(count, views));
        guarded(|| crate::mirror_probe::on_set_render_targets(this, count, views));
        guarded(|| crate::mirror::on_set_render_targets(this, count, views));
        guarded(|| crate::hide_virtual::on_set_render_targets(this, count, views));
        guarded(|| crate::mirror_camera_probe::hook_context(this));
        guarded(|| crate::mirror_camera_probe::on_set_render_targets(this, count, views));
        guarded(|| crate::float_screen::on_set_render_targets(this, count, views, depth_stencil));
        guarded(|| crate::brake_smoke::on_set_render_targets(this, count, views, depth_stencil));
        original(this, count, views, depth_stencil);
        guarded(|| crate::brake_smoke::after_set_render_targets(this));
    }
}

/// # Safety
/// Called in place of `OMSetRenderTargetsAndUnorderedAccessViews`, with its arguments.
#[allow(clippy::too_many_arguments)]
unsafe extern "system" fn om_set_render_targets_and_uavs_hook(
    this: *mut c_void,
    rtv_count: u32,
    views: *const *mut c_void,
    depth_stencil: *mut c_void,
    uav_start: u32,
    uav_count: u32,
    uavs: *const *mut c_void,
    uav_initial_counts: *const u32,
) {
    // SAFETY: the game's own arguments, looked at first unless it keeps its targets; then
    // the trampoline was stored before the hooks were switched on (`install`, then `enable_all`), so it's
    // the original function, called with the game's arguments as they came.
    unsafe {
        let original: OMSetRenderTargetsAndUavsFn =
            std::mem::transmute(ORIG_OM_SET_RENDER_TARGETS_AND_UAVS.load(Ordering::Acquire));
        if crate::hires::in_blit() || crate::dirt_render::in_draw() || in_original_present() {
            return original(this, rtv_count, views, depth_stencil, uav_start, uav_count, uavs, uav_initial_counts);
        }
        // D3D11_KEEP_RENDER_TARGETS_AND_DEPTH_STENCIL leaves the current targets bound.
        if rtv_count != u32::MAX {
            guarded(|| screens::on_set_render_targets(rtv_count, views));
            guarded(|| crate::mirror_probe::on_set_render_targets(this, rtv_count, views));
            guarded(|| crate::mirror::on_set_render_targets(this, rtv_count, views));
            guarded(|| crate::hide_virtual::on_set_render_targets(this, rtv_count, views));
            guarded(|| crate::float_screen::on_set_render_targets(this, rtv_count, views, depth_stencil));
            guarded(|| crate::brake_smoke::on_set_render_targets(this, rtv_count, views, depth_stencil));
        }
        original(this, rtv_count, views, depth_stencil, uav_start, uav_count, uavs, uav_initial_counts);
        if rtv_count != u32::MAX {
            guarded(|| crate::brake_smoke::after_set_render_targets(this));
        }
    }
}

/// # Safety
/// Called in place of `IDXGISwapChain::Present`, with its arguments.
unsafe extern "system" fn present_hook(this: *mut c_void, sync_interval: u32, flags: u32) -> HRESULT {
    // SAFETY: the game's swap chain, alive through its call; then
    // the trampoline was stored before the hooks were switched on (`install`, then `enable_all`), so it's
    // the original function, called with the game's arguments as they came.
    unsafe {
        guarded(|| on_present(this));
        let original: PresentFn = std::mem::transmute(ORIG_PRESENT.load(Ordering::Acquire));
        let _guard = OriginalPresentGuard::enter();
        original(this, sync_interval, flags)
    }
}

/// # Safety
/// Called in place of `IDXGISwapChain1::Present1`, with its arguments.
unsafe extern "system" fn present1_hook(
    this: *mut c_void,
    sync_interval: u32,
    flags: u32,
    params: *const DXGI_PRESENT_PARAMETERS,
) -> HRESULT {
    // SAFETY: the game's swap chain, alive through its call; then
    // the trampoline was stored before the hooks were switched on (`install`, then `enable_all`), so it's
    // the original function, called with the game's arguments as they came.
    unsafe {
        guarded(|| on_present(this));
        let original: Present1Fn = std::mem::transmute(ORIG_PRESENT1.load(Ordering::Acquire));
        let _guard = OriginalPresentGuard::enter();
        original(this, sync_interval, flags, params)
    }
}

fn record_texture(desc: &D3D11_TEXTURE2D_DESC, initial_data: bool) {
    // The inventory is a diagnostic: only with its switch (the Launcher's admin screen, off by default).
    if !crate::probes::on(crate::probes::Probe::Textures) {
        return;
    }
    let key = TexKey {
        width: desc.Width,
        height: desc.Height,
        mips: desc.MipLevels,
        array: desc.ArraySize,
        format: desc.Format.0,
        samples: desc.SampleDesc.Count,
        usage: desc.Usage.0,
        bind: desc.BindFlags,
        cpu: desc.CPUAccessFlags,
        misc: desc.MiscFlags,
        initial_data,
    };
    let frame = FRAME.load(Ordering::Relaxed);
    let mut textures = TEXTURES.lock().unwrap_or_else(|e| e.into_inner());
    match textures.get_mut(&key) {
        Some(stat) => {
            stat.count += 1;
            stat.last_frame = frame;
        }
        None => {
            textures.insert(key, TexStat { count: 1, first_frame: frame, last_frame: frame });
            drop(textures);
            log!("new texture kind @frame {frame}: {}", describe(&key));
        }
    }
    TEXTURES_DIRTY.store(true, Ordering::Relaxed);
}

/// Temporary live isolation mode read from `Documents\MaxDevMod\logs\rtss_isolate.txt`:
/// 0 = normal, 1 = skip all on_present draws, 2 = skip HUDs, 3 = skip brake_smoke/dirt,
/// 4 = skip mirror/hires/handset/float, 5 = skip hide_virtual.
static RTSS_ISOLATE: AtomicU8 = AtomicU8::new(0);

pub fn rtss_isolate_mode() -> u8 {
    RTSS_ISOLATE.load(Ordering::Relaxed)
}

fn poll_rtss_isolate() {
    let path = crate::log::log_dir().join("rtss_isolate.txt");
    let next = std::fs::read_to_string(path).ok().map_or(0, |s| match s.trim().to_ascii_lowercase().as_str() {
        "1" | "all" => 1,
        "2" | "hud" => 2,
        "3" | "smoke" => 3,
        "4" | "mirror" => 4,
        "5" | "hide" => 5,
        _ => 0,
    });
    if RTSS_ISOLATE.swap(next, Ordering::Relaxed) != next {
        log!("rtss_isolate: mode -> {next}");
    }
}

/// # Safety
/// `swapchain` is the game's, alive through its `Present`.
unsafe fn on_present(swapchain: *mut c_void) {
    // SAFETY: the game's live swap chain (the caller's contract).
    unsafe {
        let frame = FRAME.fetch_add(1, Ordering::Relaxed) + 1;
        if frame == 1 || frame.is_multiple_of(60) {
            poll_rtss_isolate();
        }
        let iso = RTSS_ISOLATE.load(Ordering::Relaxed);
        // The probes' switches first: everything below asks them.
        crate::probes::refresh();
        crate::game_menu::on_present();
        crate::menu_probe::on_frame();
        screens::on_frame(frame);
        // The interaction key's toggle, then the keybinds (which may need it).
        crate::input::on_frame();
        crate::keybinds::on_frame();
        if iso != 1 {
            // The cab found in this frame's draws (the floating screen's and the ceiling light's place).
            crate::float_screen::begin_present();
            // 3D brake smoke in the scene, behind UI overlays (floating screen, phone, HUD); the cab's ceiling light.
            if iso != 3 {
                crate::brake_smoke::on_present(swapchain);
            }
            // The phone's Câmera: the game's view as it is, before MaxDevMod draws over it.
            if let Some(sc) = IDXGISwapChain::from_raw_borrowed(&swapchain) {
                crate::photo_camera::on_present(sc);
            }
            // The other players' names, under everything else MaxDevMod draws.
            if iso != 2 {
                crate::name_tags::on_present(swapchain);
            }
            // The floating screen under the phone and the hints (they're over the cab, it's in it).
            if iso != 4 {
                crate::float_screen::on_present(swapchain);
                crate::air_hose::on_present(swapchain);
                crate::radio_px::on_present(swapchain);
                crate::cab_hands::on_present(swapchain);
                crate::handset::on_present(swapchain);
            }
            if iso != 2 {
                crate::hints::on_present(swapchain);
                crate::fuel_meter::on_present(swapchain);
                crate::fuel_bubble::on_present(swapchain);
                crate::hose_draw::on_present(swapchain);
                crate::seat_bubble::on_present(swapchain);
                crate::voice_hud::on_present(swapchain);
                crate::gesture_wheel::on_present(swapchain);
                crate::brake_hud::on_present(swapchain);
                crate::gear_hud::on_present(swapchain);
                crate::needs::draw_rings(swapchain);
                crate::speaker_place::on_present(swapchain);
            }
            if iso != 4 {
                crate::mirror_probe::on_present(swapchain, frame);
                crate::mirror::on_present(swapchain);
            }
            if iso != 2 {
                crate::job_transition::on_present(swapchain);
            }
            if iso != 4 {
                crate::hires::on_present(swapchain);
            }
            // Last, over everything: the screen faded to black and back (run over on foot: `character`).
            if iso != 2 {
                crate::drunk::on_present(swapchain);
                crate::needs::draw_eyes(swapchain);
                crate::fade::on_present(swapchain);
            }
        }
        crate::mirror_camera_probe::on_present(frame);
        crate::rear_camera::on_present(frame);
        crate::hide_virtual::on_present();
        crate::virtual_toggle::on_present(frame);
        crate::query_probe::on_present(frame);
        if let Some(bridge) = bridge::get() {
            bridge.plugin.heartbeat.store(frame, Ordering::Release);
        }
        if !FIRST_PRESENT_LOGGED.swap(true, Ordering::Relaxed) {
            log_renderer(swapchain);
        }
        if frame == 1 || frame.is_multiple_of(WINDOW_EVERY_FRAMES) {
            log_window_mode(swapchain);
        }
        if frame.is_multiple_of(DUMP_EVERY_FRAMES) && crate::probes::on(crate::probes::Probe::Textures) {
            if TEXTURES_DIRTY.swap(false, Ordering::Relaxed) {
                dump_textures();
            }
            if frame.is_multiple_of(DUMP_EVERY_FRAMES * 10) {
                screens::log_stats();
            }
        }
    }
}

/// The game's window as it is now, logged when it changes: exclusive fullscreen, borderless (a window covering
/// its monitor), or a window; and whether it's in the background (another window in front). Windows composes
/// WestPlay's hidden screen differently in each, so a log of a slow or frozen screen says which it was.
///
/// # Safety
/// As [`on_present`].
unsafe fn log_window_mode(swapchain: *mut c_void) {
    // SAFETY: the game's live swap chain (the caller's contract), only asked about itself; the window and output
    // it names are asked about, not changed.
    unsafe {
        let Some(swapchain) = IDXGISwapChain::from_raw_borrowed(&swapchain) else { return };
        let mut fullscreen = BOOL::default();
        let exclusive = swapchain.GetFullscreenState(Some(&mut fullscreen), None).is_ok() && fullscreen.as_bool();
        let Ok(desc) = swapchain.GetDesc() else { return };
        GAME_WINDOW.store(desc.OutputWindow.0 as isize, Ordering::Relaxed);
        let mut rect = RECT::default();
        let covers = !exclusive
            && GetWindowRect(desc.OutputWindow, &mut rect).is_ok()
            && swapchain.GetContainingOutput().and_then(|output| output.GetDesc()).is_ok_and(|said| {
                let monitor = said.DesktopCoordinates;
                rect.left <= monitor.left
                    && rect.top <= monitor.top
                    && rect.right >= monitor.right
                    && rect.bottom >= monitor.bottom
            });
        let behind = GetForegroundWindow() != desc.OutputWindow;
        let mode = window_mode(exclusive, covers, behind);
        if WINDOW_MODE.swap(mode, Ordering::Relaxed) != mode {
            log!("game window: {}", window_said(mode));
        }
    }
}

/// Whether the game's window shows: shown and not minimised, in front or not (Lossless Scaling's window is in
/// front of the game it scales: owner 2026-10-28, whenever the game shows, WestPlay works). Not yet known: no.
pub fn game_shown() -> bool {
    let window = HWND(GAME_WINDOW.load(Ordering::Relaxed) as *mut c_void);
    // SAFETY: plain queries about a window handle (one gone answers no).
    !window.is_invalid() && unsafe { IsWindowVisible(window).as_bool() && !IsIconic(window).as_bool() }
}

/// Whether the player is in the game, for its keys and buttons (owner 2026-12-01: "quando eu saio da tela do ETS, mesmo
/// com o jogo aberto, e clico na segunda tela e mexo em alguma tecla, o plugin reconhece"): the game's window shown
/// and in front, or in front of it a window of the game's own or Lossless Scaling's (owner 2026-10-28: its window
/// is in front of the game it scales). Windows tells the keys pressed anywhere, so without this the mod's keys
/// worked while the player typed in another window.
pub fn game_has_keys() -> bool {
    if !game_shown() {
        return false;
    }
    // SAFETY: a plain query.
    let foreground = unsafe { GetForegroundWindow() };
    if foreground.is_invalid() {
        return false;
    }
    if game_window() == Some(foreground) {
        return true;
    }
    // Asked once per window in front (a window's process never changes).
    let key = foreground.0 as isize;
    if FOREGROUND_ASKED.load(Ordering::Relaxed) == key {
        return FOREGROUND_PLAYS.load(Ordering::Relaxed);
    }
    let plays = ours_or_scaler(foreground);
    FOREGROUND_PLAYS.store(plays, Ordering::Relaxed);
    FOREGROUND_ASKED.store(key, Ordering::Relaxed);
    if !plays {
        log!("keys: another program's window in front, the mod's keys off until the game's is");
    }
    plays
}

static FOREGROUND_ASKED: AtomicIsize = AtomicIsize::new(0);
static FOREGROUND_PLAYS: AtomicBool = AtomicBool::new(false);

/// Whether `window` is the game's process's own, or Lossless Scaling's.
fn ours_or_scaler(window: HWND) -> bool {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{
        GetCurrentProcessId, OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
        QueryFullProcessImageNameW,
    };
    use windows::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId;
    use windows::core::PWSTR;
    let mut pid = 0u32;
    // SAFETY: plain queries about a window and its process; the process's handle is closed after the one question,
    // and the name is read only as long as Windows said it is.
    unsafe {
        GetWindowThreadProcessId(window, Some(&mut pid));
        if pid == 0 {
            return false;
        }
        if pid == GetCurrentProcessId() {
            return true;
        }
        let Ok(process) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return false };
        let mut name = [0u16; 1024];
        let mut length = name.len() as u32;
        let named = QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, PWSTR(name.as_mut_ptr()), &mut length);
        let _ = CloseHandle(process);
        named.is_ok() && is_scaler(&String::from_utf16_lossy(&name[..length as usize]))
    }
}

/// Lossless Scaling's program, by its path.
fn is_scaler(path: &str) -> bool {
    let file = path.rsplit(['\\', '/']).next().unwrap_or(path);
    file.eq_ignore_ascii_case("LosslessScaling.exe")
}

/// The game's window (its swap chain's), once looked at.
pub fn game_window() -> Option<HWND> {
    let window = HWND(GAME_WINDOW.load(Ordering::Relaxed) as *mut c_void);
    (!window.is_invalid()).then_some(window)
}

/// The window's mode as one number (never 0): exclusive 1, borderless 2, a window 3; 4 added in the background.
fn window_mode(exclusive: bool, covers: bool, behind: bool) -> u8 {
    (if exclusive {
        1
    } else if covers {
        2
    } else {
        3
    }) | if behind { 4 } else { 0 }
}

fn window_said(mode: u8) -> String {
    let shape = match mode & 3 {
        1 => "exclusive fullscreen",
        2 => "borderless fullscreen",
        _ => "a window",
    };
    if mode & 4 != 0 { format!("{shape}, in the background") } else { shape.to_owned() }
}

/// # Safety
/// As [`on_present`].
unsafe fn log_renderer(swapchain: *mut c_void) {
    // SAFETY: the game's live swap chain (the caller's contract), only asked about itself.
    unsafe {
        let d3d12_loaded = GetModuleHandleW(w!("d3d12.dll")).is_ok();
        log!("first Present; d3d12.dll loaded: {d3d12_loaded}");
        let Some(swapchain) = IDXGISwapChain::from_raw_borrowed(&swapchain) else { return };
        if let Ok(desc) = swapchain.GetDesc() {
            log!(
                "swap chain: {}x{} format {} buffers {} swap effect {} windowed {}",
                desc.BufferDesc.Width,
                desc.BufferDesc.Height,
                desc.BufferDesc.Format.0,
                desc.BufferCount,
                desc.SwapEffect.0,
                desc.Windowed.as_bool()
            );
        }
        match swapchain.GetDevice::<ID3D11Device>() {
            Ok(device) => {
                log!("renderer: Direct3D 11 (feature level {:#x})", device.GetFeatureLevel().0);
                publish_adapter(&device);
            }
            Err(_) => log!("renderer: NOT Direct3D 11 (swap chain device is not an ID3D11Device)"),
        }
    }
}

/// Tells the app which GPU the game renders on, so it creates the shared frame texture there.
///
/// # Safety
/// `device` is the game's live device.
unsafe fn publish_adapter(device: &ID3D11Device) {
    // SAFETY: the game's live device, only asked which adapter it's on.
    unsafe {
        let Some(bridge) = bridge::get() else { return };
        let Ok(adapter) = device.cast::<IDXGIDevice>().and_then(|d| d.GetAdapter()) else { return };
        let Ok(desc) = adapter.GetDesc() else { return };
        let plugin = &bridge.plugin;
        plugin.adapter_luid_low.store(desc.AdapterLuid.LowPart, Ordering::Relaxed);
        plugin.adapter_luid_high.store(desc.AdapterLuid.HighPart, Ordering::Relaxed);
        plugin.pid.store(std::process::id(), Ordering::Release);
        let name = String::from_utf16_lossy(&desc.Description);
        log!(
            "adapter: {} (LUID {:#x}:{:#x})",
            name.trim_end_matches('\0'),
            desc.AdapterLuid.HighPart,
            desc.AdapterLuid.LowPart
        );
    }
}

/// Writes the texture kinds seen to `textures.txt`, on the log's thread (the table copied under its lock,
/// which texture creation takes too, the text made and written after).
fn dump_textures() {
    log::write_file_later("textures.txt", || {
        let mut rows: Vec<(TexKey, TexStat)> = {
            let textures = TEXTURES.lock().unwrap_or_else(|e| e.into_inner());
            textures.iter().map(|(key, stat)| (*key, *stat)).collect()
        };
        rows.sort_by_key(|(key, _)| *key);
        let mut out = String::from("# texture kinds seen by CreateTexture2D (sorted by size)\n");
        out += &format!("# frame {}\n", FRAME.load(Ordering::Relaxed));
        out += "#   count  first_frame  last_frame  description\n";
        for (key, stat) in rows {
            out +=
                &format!("{:>9}  {:>11}  {:>10}  {}\n", stat.count, stat.first_frame, stat.last_frame, describe(&key));
        }
        out
    });
}

fn describe(key: &TexKey) -> String {
    format!(
        "{}x{} mips={} array={} fmt={} samples={} usage={} bind={:#x} cpu={:#x} misc={:#x} init={}",
        key.width,
        key.height,
        key.mips,
        key.array,
        key.format,
        key.samples,
        key.usage,
        key.bind,
        key.cpu,
        key.misc,
        key.initial_data
    )
}

/// Pure D3D11.0 pipeline state guard used in place of `ID3D11DeviceContext1::SwapDeviceContextState`
/// so external overlays like RTSS 7.3.5 / MSI Afterburner keep rendering when driving overlays activate.
pub struct D3dStateGuard<'a> {
    ctx: &'a ID3D11DeviceContext,
    rtvs: [Option<windows::Win32::Graphics::Direct3D11::ID3D11RenderTargetView>; 8],
    dsv: Option<windows::Win32::Graphics::Direct3D11::ID3D11DepthStencilView>,
    blend: Option<windows::Win32::Graphics::Direct3D11::ID3D11BlendState>,
    blend_factor: [f32; 4],
    sample_mask: u32,
    depth_stencil: Option<windows::Win32::Graphics::Direct3D11::ID3D11DepthStencilState>,
    stencil_ref: u32,
    rasterizer: Option<windows::Win32::Graphics::Direct3D11::ID3D11RasterizerState>,
    viewports: [windows::Win32::Graphics::Direct3D11::D3D11_VIEWPORT; 16],
    num_viewports: u32,
    scissors: [RECT; 16],
    num_scissors: u32,
    input_layout: Option<windows::Win32::Graphics::Direct3D11::ID3D11InputLayout>,
    topology: windows::Win32::Graphics::Direct3D::D3D_PRIMITIVE_TOPOLOGY,
    vbs: [Option<windows::Win32::Graphics::Direct3D11::ID3D11Buffer>; 2],
    vb_strides: [u32; 2],
    vb_offsets: [u32; 2],
    ib: Option<windows::Win32::Graphics::Direct3D11::ID3D11Buffer>,
    ib_format: windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT,
    ib_offset: u32,
    vs: Option<windows::Win32::Graphics::Direct3D11::ID3D11VertexShader>,
    vs_cbs: [Option<windows::Win32::Graphics::Direct3D11::ID3D11Buffer>; 4],
    ps: Option<windows::Win32::Graphics::Direct3D11::ID3D11PixelShader>,
    ps_cbs: [Option<windows::Win32::Graphics::Direct3D11::ID3D11Buffer>; 4],
    ps_srvs: [Option<windows::Win32::Graphics::Direct3D11::ID3D11ShaderResourceView>; 12],
    ps_samplers: [Option<windows::Win32::Graphics::Direct3D11::ID3D11SamplerState>; 4],
    gs: Option<windows::Win32::Graphics::Direct3D11::ID3D11GeometryShader>,
    hs: Option<windows::Win32::Graphics::Direct3D11::ID3D11HullShader>,
    ds: Option<windows::Win32::Graphics::Direct3D11::ID3D11DomainShader>,
}

impl<'a> D3dStateGuard<'a> {
    /// Saves the game's D3D11.0 immediate context state and clears optional shader stages for clean overlay drawing.
    ///
    /// # Safety
    /// `ctx` must be the game's live immediate `ID3D11DeviceContext` on its render thread.
    pub unsafe fn save(ctx: &'a ID3D11DeviceContext) -> Self {
        use windows::Win32::Graphics::Direct3D11::D3D11_VIEWPORT;
        use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT;
        unsafe {
            let mut rtvs = std::array::from_fn(|_| None);
            let mut dsv = None;
            ctx.OMGetRenderTargets(Some(&mut rtvs), Some(&mut dsv));

            let mut blend = None;
            let mut blend_factor = [0.0f32; 4];
            let mut sample_mask = 0u32;
            ctx.OMGetBlendState(Some(&mut blend), Some(&mut blend_factor), Some(&mut sample_mask));

            let mut depth_stencil = None;
            let mut stencil_ref = 0u32;
            ctx.OMGetDepthStencilState(Some(&mut depth_stencil), Some(&mut stencil_ref));

            let rasterizer = ctx.RSGetState().ok();

            let mut viewports = [D3D11_VIEWPORT::default(); 16];
            let mut num_viewports = 16u32;
            ctx.RSGetViewports(&mut num_viewports, Some(viewports.as_mut_ptr()));

            let mut scissors = [RECT::default(); 16];
            let mut num_scissors = 16u32;
            ctx.RSGetScissorRects(&mut num_scissors, Some(scissors.as_mut_ptr()));

            let input_layout = ctx.IAGetInputLayout().ok();
            let topology = ctx.IAGetPrimitiveTopology();

            let mut vbs = std::array::from_fn(|_| None);
            let mut vb_strides = [0u32; 2];
            let mut vb_offsets = [0u32; 2];
            ctx.IAGetVertexBuffers(0, 2, Some(vbs.as_mut_ptr()), Some(vb_strides.as_mut_ptr()), Some(vb_offsets.as_mut_ptr()));

            let mut ib = None;
            let mut ib_format = DXGI_FORMAT(0);
            let mut ib_offset = 0u32;
            ctx.IAGetIndexBuffer(Some(&mut ib), Some(&mut ib_format), Some(&mut ib_offset));

            let mut vs = None;
            ctx.VSGetShader(&mut vs, None, None);
            let mut vs_cbs = std::array::from_fn(|_| None);
            ctx.VSGetConstantBuffers(0, Some(&mut vs_cbs));

            let mut ps = None;
            ctx.PSGetShader(&mut ps, None, None);
            let mut ps_cbs = std::array::from_fn(|_| None);
            ctx.PSGetConstantBuffers(0, Some(&mut ps_cbs));
            let mut ps_srvs = std::array::from_fn(|_| None);
            ctx.PSGetShaderResources(0, Some(&mut ps_srvs));
            let mut ps_samplers = std::array::from_fn(|_| None);
            ctx.PSGetSamplers(0, Some(&mut ps_samplers));

            let mut gs = None;
            ctx.GSGetShader(&mut gs, None, None);
            let mut hs = None;
            ctx.HSGetShader(&mut hs, None, None);
            let mut ds = None;
            ctx.DSGetShader(&mut ds, None, None);

            // Start overlay draws from a clean state (matching what SwapDeviceContextState provided).
            ctx.GSSetShader(None, None);
            ctx.HSSetShader(None, None);
            ctx.DSSetShader(None, None);
            ctx.IASetInputLayout(None);
            ctx.OMSetDepthStencilState(None, 0);
            ctx.OMSetBlendState(None, None, u32::MAX);
            ctx.RSSetScissorRects(None);

            Self {
                ctx,
                rtvs,
                dsv,
                blend,
                blend_factor,
                sample_mask,
                depth_stencil,
                stencil_ref,
                rasterizer,
                viewports,
                num_viewports,
                scissors,
                num_scissors,
                input_layout,
                topology,
                vbs,
                vb_strides,
                vb_offsets,
                ib,
                ib_format,
                ib_offset,
                vs,
                vs_cbs,
                ps,
                ps_cbs,
                ps_srvs,
                ps_samplers,
                gs,
                hs,
                ds,
            }
        }
    }
}

impl Drop for D3dStateGuard<'_> {
    fn drop(&mut self) {
        unsafe {
            self.ctx.OMSetRenderTargets(Some(&self.rtvs), self.dsv.as_ref());
            self.ctx.OMSetBlendState(self.blend.as_ref(), Some(&self.blend_factor), self.sample_mask);
            self.ctx.OMSetDepthStencilState(self.depth_stencil.as_ref(), self.stencil_ref);
            self.ctx.RSSetState(self.rasterizer.as_ref());
            self.ctx.RSSetViewports(Some(&self.viewports[..self.num_viewports as usize]));
            self.ctx.RSSetScissorRects(Some(&self.scissors[..self.num_scissors as usize]));
            self.ctx.IASetInputLayout(self.input_layout.as_ref());
            self.ctx.IASetPrimitiveTopology(self.topology);
            self.ctx.IASetVertexBuffers(0, 2, Some(self.vbs.as_ptr()), Some(self.vb_strides.as_ptr()), Some(self.vb_offsets.as_ptr()));
            self.ctx.IASetIndexBuffer(self.ib.as_ref(), self.ib_format, self.ib_offset);
            self.ctx.VSSetShader(self.vs.as_ref(), None);
            self.ctx.VSSetConstantBuffers(0, Some(&self.vs_cbs));
            self.ctx.PSSetShader(self.ps.as_ref(), None);
            self.ctx.PSSetConstantBuffers(0, Some(&self.ps_cbs));
            self.ctx.PSSetShaderResources(0, Some(&self.ps_srvs));
            self.ctx.PSSetSamplers(0, Some(&self.ps_samplers));
            self.ctx.GSSetShader(self.gs.as_ref(), None);
            self.ctx.HSSetShader(self.hs.as_ref(), None);
            self.ctx.DSSetShader(self.ds.as_ref(), None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_the_games_window_as_it_is() {
        assert_eq!(window_said(window_mode(true, false, false)), "exclusive fullscreen");
        assert_eq!(window_said(window_mode(false, true, false)), "borderless fullscreen");
        assert_eq!(window_said(window_mode(false, false, true)), "a window, in the background");
        // Never 0, the mode not logged yet.
        assert!((0..8).all(|n| window_mode(n & 1 != 0, n & 2 != 0, n & 4 != 0) != 0));
    }

    #[test]
    fn knows_lossless_scaling_by_its_program() {
        assert!(is_scaler(r"C:\Program Files (x86)\Steam\steamapps\common\Lossless Scaling\LosslessScaling.exe"));
        assert!(is_scaler("losslessscaling.exe"));
        assert!(!is_scaler(r"C:\Windows\explorer.exe"));
        assert!(!is_scaler(r"C:\Lossless Scaling\notepad.exe"));
    }
}
