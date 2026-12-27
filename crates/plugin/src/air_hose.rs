//! 3D Cabin-Anchored Compressed Air Blow Gun & Coiled Blue Hose (D3D11 + Synthesized Audio).
//!
//! Renders a realistic, organically sculpted 3D coiled blue PU air hose and matte-black/chrome
//! blow gun directly inside the truck's cab space using the cab `modelview` and `projection`
//! matrices captured by [`crate::float_screen::cab_this_frame`]:
//! - Independent 3D placement for both the **Base Mount** (`base_x/y/z`) and the **Nozzle/Pistol
//!   Rest Spot** (`gun_x/y/z`, `gun_yaw`, `gun_pitch`), both anchored in cab space so neither
//!   turns with the camera when resting.
//! - Live hot-reload of `mangueira-ar.txt` (~150 ms) so the companion Configurator App can toggle
//!   on/off, adjust base & nozzle positions/angles, scale, and rebind keys in real time.
//! - Default keys (all customizable):
//!   - **`E`** (`key_grab`): grab / holster the blow gun.
//!   - **Left Mouse Button** (`key_blow`): blow compressed air (animated trigger + 3D jet + linear audio).
//!   - **Right Mouse Button** (`key_aim`): freeze cab camera and move/aim **only the nozzle**.
//!   - **`F9`** (`key_edit`): toggle in-cab 3D Position Mode (`Tab` switches Base vs. Nozzle).
//!   - **`F10`** (`key_toggle`): show / hide the air hose.

use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::{LazyLock, Mutex};
use std::time::{Instant, SystemTime};

use windows::Win32::Graphics::Direct3D::Fxc::D3DCompile;
use windows::Win32::Graphics::Direct3D::{D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST, ID3DBlob};
use windows::Win32::Graphics::Direct3D11::{
    D3D11_BIND_CONSTANT_BUFFER, D3D11_BIND_DEPTH_STENCIL, D3D11_BIND_VERTEX_BUFFER, D3D11_BLEND_DESC,
    D3D11_BLEND_INV_SRC_ALPHA, D3D11_BLEND_ONE, D3D11_BLEND_OP_ADD, D3D11_BLEND_SRC_ALPHA, D3D11_BUFFER_DESC,
    D3D11_CLEAR_DEPTH, D3D11_COLOR_WRITE_ENABLE_ALL, D3D11_COMPARISON_GREATER_EQUAL, D3D11_CPU_ACCESS_WRITE,
    D3D11_CULL_NONE, D3D11_DEPTH_STENCIL_DESC, D3D11_DEPTH_WRITE_MASK_ALL, D3D11_DEPTH_WRITE_MASK_ZERO,
    D3D11_FILL_SOLID, D3D11_INPUT_ELEMENT_DESC, D3D11_INPUT_PER_VERTEX_DATA, D3D11_MAP_WRITE_DISCARD,
    D3D11_MAPPED_SUBRESOURCE, D3D11_RASTERIZER_DESC, D3D11_RENDER_TARGET_BLEND_DESC, D3D11_TEXTURE2D_DESC,
    D3D11_USAGE_DEFAULT, D3D11_USAGE_DYNAMIC, D3D11_VIEWPORT, ID3D11BlendState, ID3D11Buffer,
    ID3D11DepthStencilState, ID3D11DepthStencilView, ID3D11Device, ID3D11DeviceContext, ID3D11InputLayout, ID3D11PixelShader,
    ID3D11RasterizerState, ID3D11RenderTargetView, ID3D11Texture2D, ID3D11VertexShader,
};
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_FORMAT_D32_FLOAT, DXGI_FORMAT_R32G32B32_FLOAT, DXGI_FORMAT_R32G32B32A32_FLOAT, DXGI_SAMPLE_DESC,
};
use windows::Win32::Graphics::Dxgi::IDXGISwapChain;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, VK_ADD, VK_DOWN, VK_ESCAPE, VK_F9, VK_F10, VK_LBUTTON, VK_LEFT, VK_NEXT, VK_OEM_MINUS,
    VK_OEM_PLUS, VK_PRIOR, VK_RBUTTON, VK_RIGHT, VK_SUBTRACT, VK_TAB, VK_UP,
};
use windows::core::{Interface, PCSTR, s};

use crate::dirt_render::{M4, invert_m4};
use crate::air_hose_place as place;
use crate::log;

/// Whether the 3D cabin air hose is visible/enabled (off until the owner turns it on in the phone app: owner, 2026-12-19).
static ON: AtomicBool = AtomicBool::new(false);
/// Whether the air hose shortcut appears on the bottom HUD bar.
static SHOW_HUD: AtomicBool = AtomicBool::new(true);
/// Whether the player is currently holding the blow gun in hand.
static GRABBED: AtomicBool = AtomicBool::new(false);
/// Whether the aim key (default RMB) is currently held while grabbed (freezes cab camera).
static AIMING_NOZZLE: AtomicBool = AtomicBool::new(false);
/// Pending mouse deltas accumulated by `input.rs` while `AIMING_NOZZLE` is active.
static AIM_DX: AtomicI32 = AtomicI32::new(0);
static AIM_DY: AtomicI32 = AtomicI32::new(0);
/// Cached virtual keys for HUD display without locking `STATE` on the game thread.
static HUD_KEY_GRAB: AtomicI32 = AtomicI32::new(0x45);
static HUD_KEY_BLOW: AtomicI32 = AtomicI32::new(0x01);
static HUD_KEY_AIM: AtomicI32 = AtomicI32::new(0x02);
static HUD_KEY_EDIT: AtomicI32 = AtomicI32::new(0x78);

/// The resting nozzle: to the windshield, a little to the left so it's seen to be a nozzle (owner 2026-12-23).
const NOZZLE_YAW: f32 = -15.0;
/// How far from the driver's head each may be: the least and the most across, up and back.
const REACH: [(f32, f32); 3] = [(-1.8, 2.6), (-1.6, 1.0), (-2.2, 1.0)];

const VK_E_DEFAULT: i32 = 0x45;
const VK_Q: i32 = 0x51;
const VK_R: i32 = 0x52;

const MAX_SOLID_VERTS: usize = 32_000;
const MAX_JET_VERTS: usize = 6_400;
const MAX_PUFFS: usize = 64;
const MAX_DUST: usize = 160;

pub fn is_on() -> bool {
    ON.load(Ordering::Relaxed)
}

/// Whether the cab's depth is needed: its place being measured, or moved with the mouse.
pub fn needs_depth() -> bool {
    is_on() && place::needs_depth()
}

/// The position mode's key while its mouse is in use, for the hints.
pub fn editing_key() -> Option<u32> {
    (is_on() && place::takes_mouse()).then(|| HUD_KEY_EDIT.load(Ordering::Relaxed).max(0) as u32)
}

pub fn show_on_hud() -> bool {
    ON.load(Ordering::Relaxed) && SHOW_HUD.load(Ordering::Relaxed)
}

pub fn keys_for_hud() -> (u32, u32, u32) {
    (
        HUD_KEY_GRAB.load(Ordering::Relaxed).max(0) as u32,
        HUD_KEY_BLOW.load(Ordering::Relaxed).max(0) as u32,
        HUD_KEY_AIM.load(Ordering::Relaxed).max(0) as u32,
    )
}

pub fn is_grabbed() -> bool {
    ON.load(Ordering::Relaxed) && GRABBED.load(Ordering::Acquire)
}

pub fn takes_mouse_aim() -> bool {
    is_grabbed() && AIMING_NOZZLE.load(Ordering::Acquire)
}

pub fn aim_delta(dx: i32, dy: i32) {
    if dx != 0 {
        AIM_DX.fetch_add(dx, Ordering::Relaxed);
    }
    if dy != 0 {
        AIM_DY.fetch_add(dy, Ordering::Relaxed);
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Vertex {
    pos: [f32; 3],
    norm: [f32; 3],
    color: [f32; 4], // rgb = albedo, a = metallic/gloss hint (0=matte, 0.5=glossy PU, 1.0=chrome)
}

#[repr(C)]
#[derive(Clone, Copy)]
struct SolidCB {
    mvp: M4,
    mv: M4,
    light_dir: [f32; 4],
    params: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy)]
struct JetCB {
    mvp: M4,
    params: [f32; 4],
}

const SOLID_HLSL: &str = r"
cbuffer SolidCB : register(b0) {
    row_major float4x4 mvp;
    row_major float4x4 mv;
    float4 light_dir;
    float4 params;
};
struct VSIn {
    float3 pos   : POSITION;
    float3 norm  : NORMAL;
    float4 color : COLOR;
};
struct PSIn {
    float4 pos   : SV_Position;
    float3 vpos  : TEXCOORD0;
    float3 vnorm : TEXCOORD1;
    float4 color : COLOR;
};
PSIn SolidVS(VSIn i) {
    PSIn o;
    o.pos   = mul(mvp, float4(i.pos, 1.0));
    o.vpos  = mul(mv,  float4(i.pos, 1.0)).xyz;
    o.vnorm = normalize(mul((float3x3)mv, i.norm));
    o.color = i.color;
    return o;
}
float4 SolidPS(PSIn i) : SV_Target {
    float3 N = normalize(i.vnorm);
    float3 V = normalize(-i.vpos);
    if (dot(N, V) < 0.0) N = -N;

    float3 L1 = normalize(float3(0.35, 0.78, 0.52));
    float3 L2 = normalize(float3(-0.65, 0.25, 0.72));
    float3 H1 = normalize(L1 + V);
    float3 H2 = normalize(L2 + V);

    float ndl1 = saturate(dot(N, L1));
    float ndl2 = saturate(dot(N, L2));
    float fresnel = pow(1.0 - saturate(dot(N, V)), 3.0);

    float3 base = i.color.rgb;
    float mat = i.color.a;

    float shininess = lerp(22.0, 96.0, mat);
    float spec_str  = lerp(0.16, 0.92, mat);
    float spec1 = pow(saturate(dot(N, H1)), shininess) * spec_str;
    float spec2 = pow(saturate(dot(N, H2)), shininess * 0.7) * spec_str * 0.45;

    float3 ambient = base * 0.34;
    float3 diffuse = base * (ndl1 * 0.72 + ndl2 * 0.28);
    float3 spec_col = lerp(float3(1.0, 1.0, 1.0), base * 0.5 + 0.5, mat * 0.6);
    float3 rim = lerp(float3(0.55, 0.75, 1.0), float3(0.95, 0.98, 1.0), mat) * fresnel * (0.14 + 0.28 * mat);

    float3 col = ambient + diffuse + spec_col * (spec1 + spec2) + rim;
    return float4(saturate(col), 1.0);
}
";

const JET_HLSL: &str = r"
cbuffer JetCB : register(b0) {
    row_major float4x4 mvp;
    float4 params;
};
struct VSIn {
    float3 pos   : POSITION;
    float3 norm  : NORMAL;
    float4 color : COLOR;
};
struct PSIn {
    float4 pos   : SV_Position;
    float3 uv_t  : TEXCOORD0;
    float4 color : COLOR;
};
PSIn JetVS(VSIn i) {
    PSIn o;
    o.pos   = mul(mvp, float4(i.pos, 1.0));
    o.uv_t  = i.norm;
    o.color = i.color;
    return o;
}
float4 JetPS(PSIn i) : SV_Target {
    // uv_t.z >= 0: billboard dust/puff particle (soft radial disc)
    // uv_t.z < 0 : pressurized air cone (-uv_t.z = axial fraction 0..1, uv_t.x = angle)
    if (i.uv_t.z < 0.0) {
        float axial = saturate(-i.uv_t.z);
        float ang = i.uv_t.x;
        // High-speed animated airflow streaks & turbulence along the jet axis
        float flow1 = sin(axial * 28.0 - params.x * 58.0 + ang * 3.0) * 0.5 + 0.5;
        float flow2 = sin(axial * 52.0 - params.x * 84.0 - ang * 5.0) * 0.5 + 0.5;
        float streak = 0.58 + 0.28 * flow1 + 0.14 * flow2;
        float fade_out = pow(1.0 - axial, 1.35);
        float fade_in = saturate(axial * 12.0 + 0.25);
        float a = i.color.a * fade_out * fade_in * streak * params.y;
        return float4(i.color.rgb, a);
    }
    float r2 = dot(i.uv_t.xy, i.uv_t.xy);
    float soft = saturate(1.0 - r2);
    // Crisp tiny dust specks (uv_t.z > 1.5) vs soft mist/dust clouds
    float edge = (i.uv_t.z > 1.5) ? pow(soft, 0.75) : (soft * soft);
    float a = i.color.a * edge * params.y;
    return float4(i.color.rgb, a);
}
";

#[derive(Clone, Copy)]
struct AirPuff {
    pos: [f32; 3],
    vel: [f32; 3],
    age: f32,
    life: f32,
    size: f32,
}

/// Swirling cabin dust specks & fine dust clouds kicked up across the cab/screen when blowing.
#[derive(Clone, Copy)]
struct DustMote {
    pos: [f32; 3],
    vel: [f32; 3],
    swirl_phase: f32,
    age: f32,
    life: f32,
    size: f32,
    /// `true` = crisp tiny dust grain/speck, `false` = soft billowing dust cloud haze.
    is_speck: bool,
    tint: [f32; 3],
}

#[derive(Clone, Copy)]
struct Config {
    /// Fixed 3D position of the hose base mount in cab space (metres from driver head).
    base: [f32; 3],
    /// Independent 3D rest position of the blow gun/nozzle in cab space (separated from base!).
    gun: [f32; 3],
    /// Horizontal rotation of the resting blow gun in degrees (0 = pointing straight forward -Z).
    gun_yaw: f32,
    /// Vertical pitch tilt of the resting blow gun in degrees.
    gun_pitch: f32,
    scale: f32,
    flip: bool,
    /// Customizable Win32 virtual keys.
    key_grab: i32,
    key_blow: i32,
    key_aim: i32,
    key_edit: i32,
    key_toggle: i32,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            base: [0.34, -0.44, -0.52],
            gun: [0.18, -0.34, -0.50],
            gun_yaw: NOZZLE_YAW,
            gun_pitch: 0.0,
            scale: 1.0,
            flip: false,
            key_grab: VK_E_DEFAULT,
            key_blow: VK_LBUTTON.0 as i32,
            key_aim: VK_RBUTTON.0 as i32,
            key_edit: VK_F9.0 as i32,
            key_toggle: VK_F10.0 as i32,
        }
    }
}

struct State {
    cfg: Config,
    loaded: bool,
    last_cfg_check: Instant,
    last_cfg_mtime: Option<SystemTime>,
    edit_mode: bool,
    /// 0 = editing Base mount, 1 = editing Nozzle/Pistol rest position & rotation.
    edit_target: u8,
    /// Against the cab's panel as they're moved (base, pistol), and still to be measured for it.
    at_panel: [bool; 2],
    to_measure: [bool; 2],
    /// Moved with the arrows in the position mode: measured once it's left.
    by_keys: [bool; 2],
    placing: place::Placing,
    /// The truck they were last measured in.
    truck: String,
    grab_blend: f32,
    trigger_pull: f32,
    blowing: bool,
    aim_x: f32,
    aim_y: f32,
    sway_pos: [f32; 2],
    sway_vel: [f32; 2],
    last_speed: f32,
    last_heading: f32,
    last_time: Instant,
    start_time: Instant,
    was_grab: bool,
    was_edit: bool,
    was_toggle: bool,
    was_esc: bool,
    was_r: bool,
    was_tab: bool,
    read_once: bool,
    /// Native Win32 key-capture mode triggered from the in-game phone app (`"grab"`, `"blow"`, `"aim"`).
    listen_mode: Option<u8>, // 1=grab, 2=blow, 3=aim
    listen_ready_at: Instant,
    choice: crate::key_choice::Choice,
    puffs: Vec<AirPuff>,
    dust: Vec<DustMote>,
    rng: u32,
}

impl State {
    fn new() -> Self {
        let now = Instant::now();
        Self {
            cfg: Config::default(),
            loaded: false,
            last_cfg_check: now,
            last_cfg_mtime: None,
            edit_mode: false,
            edit_target: 0,
            at_panel: [true; 2],
            to_measure: [true; 2],
            by_keys: [false; 2],
            placing: place::Placing::new(),
            truck: String::new(),
            grab_blend: 0.0,
            trigger_pull: 0.0,
            blowing: false,
            aim_x: 0.0,
            aim_y: 0.0,
            sway_pos: [0.0, 0.0],
            sway_vel: [0.0, 0.0],
            last_speed: 0.0,
            last_heading: 0.0,
            last_time: now,
            start_time: now,
            was_grab: false,
            was_edit: false,
            was_toggle: false,
            was_esc: false,
            was_r: false,
            was_tab: false,
            read_once: false,
            listen_mode: None,
            listen_ready_at: now,
            choice: Default::default(),
            puffs: Vec::with_capacity(MAX_PUFFS),
            dust: Vec::with_capacity(MAX_DUST),
            rng: 0x1337_cafe,
        }
    }

    fn rand01(&mut self) -> f32 {
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng = x;
        (x as f32) / (u32::MAX as f32)
    }

    fn config_path() -> std::path::PathBuf {
        crate::log::game_dir().join("mangueira-ar.txt")
    }

    fn load_from_disk(&mut self) {
        let path = Self::config_path();
        if let Ok(meta) = std::fs::metadata(&path) {
            self.last_cfg_mtime = meta.modified().ok();
        }
        let Ok(text) = std::fs::read_to_string(&path) else {
            // Write initial default file so the Configurator App sees it right away
            self.save();
            return;
        };
        let was = [self.cfg.base, self.cfg.gun];
        let first = !self.read_once;
        self.read_once = true;
        let (mut nozzle_fixed, mut edit) = (false, false);
        for line in text.lines() {
            if let Some((k, v)) = line.split_once('=') {
                let v = v.trim();
                match k.trim() {
                    "bico" => nozzle_fixed = true,
                    "base_panel" => self.at_panel[0] = v != "0",
                    "gun_panel" => self.at_panel[1] = v != "0",
                    "base_ask" => self.to_measure[0] = v != "0",
                    "gun_ask" => self.to_measure[1] = v != "0",
                    "truck" => self.truck = v.to_string(),
                    "edit" => edit = v == "1",
                    "on" => ON.store(v != "0" && v != "false", Ordering::Relaxed),
                    "show_hud" => SHOW_HUD.store(v != "0" && v != "false", Ordering::Relaxed),
                    "base_x" | "x" => {
                        if let Ok(val) = v.parse::<f32>() {
                            self.cfg.base[0] = val.clamp(REACH[0].0, REACH[0].1);
                        }
                    }
                    "base_y" | "y" => {
                        if let Ok(val) = v.parse::<f32>() {
                            self.cfg.base[1] = val.clamp(REACH[1].0, REACH[1].1);
                        }
                    }
                    "base_z" | "z" => {
                        if let Ok(val) = v.parse::<f32>() {
                            self.cfg.base[2] = val.clamp(REACH[2].0, REACH[2].1);
                        }
                    }
                    "gun_x" => {
                        if let Ok(val) = v.parse::<f32>() {
                            self.cfg.gun[0] = val.clamp(REACH[0].0, REACH[0].1);
                        }
                    }
                    "gun_y" => {
                        if let Ok(val) = v.parse::<f32>() {
                            self.cfg.gun[1] = val.clamp(REACH[1].0, REACH[1].1);
                        }
                    }
                    "gun_z" => {
                        if let Ok(val) = v.parse::<f32>() {
                            self.cfg.gun[2] = val.clamp(REACH[2].0, REACH[2].1);
                        }
                    }
                    "gun_yaw" => {
                        if let Ok(val) = v.parse::<f32>() {
                            self.cfg.gun_yaw = val.clamp(-180.0, 180.0);
                        }
                    }
                    "gun_pitch" => {
                        if let Ok(val) = v.parse::<f32>() {
                            self.cfg.gun_pitch = val.clamp(-85.0, 85.0);
                        }
                    }
                    "scale" => {
                        if let Ok(val) = v.parse::<f32>() {
                            self.cfg.scale = val.clamp(0.45, 2.0);
                        }
                    }
                    "flip" => self.cfg.flip = v == "1" || v == "true",
                    "key_grab" => {
                        if let Ok(vk) = v.parse::<i32>()
                            && vk > 0
                        {
                            self.cfg.key_grab = vk;
                        }
                    }
                    "key_blow" => {
                        if let Ok(vk) = v.parse::<i32>()
                            && vk > 0
                        {
                            self.cfg.key_blow = vk;
                        }
                    }
                    "key_aim" => {
                        if let Ok(vk) = v.parse::<i32>()
                            && vk > 0
                        {
                            self.cfg.key_aim = vk;
                        }
                    }
                    "key_edit" => {
                        if let Ok(vk) = v.parse::<i32>()
                            && vk > 0
                        {
                            self.cfg.key_edit = vk;
                        }
                    }
                    "key_toggle" => {
                        if let Ok(vk) = v.parse::<i32>()
                            && vk > 0
                        {
                            self.cfg.key_toggle = vk;
                        }
                    }
                    "listen" => {
                        let mode = match v {
                            "grab" => Some(1),
                            "blow" => Some(2),
                            "aim" => Some(3),
                            _ => None,
                        };
                        if mode.is_some() && self.listen_mode != mode {
                            self.listen_mode = mode;
                            self.choice = crate::key_choice::Choice::asked(|key| key_down(key as i32));
                            self.listen_ready_at = Instant::now() + std::time::Duration::from_millis(350);
                            log!("air_hose: listening for any PC key (mode={v})");
                        } else if mode.is_none() {
                            self.listen_mode = None;
                        }
                    }
                    _ => {}
                }
            }
        }
        HUD_KEY_GRAB.store(self.cfg.key_grab, Ordering::Relaxed);
        HUD_KEY_BLOW.store(self.cfg.key_blow, Ordering::Relaxed);
        HUD_KEY_AIM.store(self.cfg.key_aim, Ordering::Relaxed);
        HUD_KEY_EDIT.store(self.cfg.key_edit, Ordering::Relaxed);
        for (i, now) in [self.cfg.base, self.cfg.gun].into_iter().enumerate() {
            if !first && (0..3).any(|k| (now[k] - was[i][k]).abs() > 0.002) {
                self.placing.forget(i);
                self.to_measure[i] = self.at_panel[i];
            }
        }
        // Kept from before the nozzle looked ahead: turned once, and both put against the panel.
        if !nozzle_fixed {
            (self.cfg.gun_yaw, self.cfg.gun_pitch) = (NOZZLE_YAW, 0.0);
            (self.at_panel, self.to_measure) = ([true; 2], [true; 2]);
            log!("air_hose: nozzle turned to the windshield, base and pistol to go against the panel");
        }
        // Asked in the phone: the mouse is taken once the phone is closed.
        if edit && !first {
            self.start_edit();
        }
        if !nozzle_fixed || edit {
            self.save();
        }
    }

    fn start_edit(&mut self) {
        self.edit_mode = true;
        self.by_keys = [false; 2];
        GRABBED.store(false, Ordering::Release);
        AIMING_NOZZLE.store(false, Ordering::Release);
        self.blowing = false;
        crate::character::air_hose_loop(false, 0.0);
    }

    fn end_edit(&mut self) {
        self.edit_mode = false;
        self.placing.leave();
        for i in 0..2 {
            if std::mem::take(&mut self.by_keys[i]) && self.at_panel[i] {
                self.placing.forget(i);
                self.to_measure[i] = true;
            }
        }
        self.save();
    }

    fn set_spot(&mut self, which: usize, to: [f32; 3]) {
        let to = std::array::from_fn(|i| to[i].clamp(REACH[i].0, REACH[i].1));
        if which == place::BASE { self.cfg.base = to } else { self.cfg.gun = to }
    }

    /// Another truck: its panel is elsewhere.
    fn poll_truck(&mut self) {
        let truck = crate::bridge::get().and_then(|b| b.plugin.truck.read()).map(|t| t.id.as_str().to_string()).unwrap_or_default();
        if !truck.is_empty() && truck != self.truck {
            self.truck = truck;
            for i in 0..2 {
                self.placing.forget(i);
                self.to_measure[i] = self.at_panel[i];
            }
            self.save();
        }
    }

    fn poll_hot_reload(&mut self) {
        if !self.loaded {
            self.loaded = true;
            self.load_from_disk();
            return;
        }
        if self.edit_mode || self.last_cfg_check.elapsed().as_millis() < 150 {
            return;
        }
        self.last_cfg_check = Instant::now();
        if ON.load(Ordering::Relaxed) {
            self.poll_truck();
        }
        let path = Self::config_path();
        if let Ok(meta) = std::fs::metadata(&path)
            && let Ok(mtime) = meta.modified()
            && self.last_cfg_mtime != Some(mtime)
        {
            self.load_from_disk();
        }
    }

    fn save(&mut self) {
        let body = format!(
            "on={}\nshow_hud={}\nbase_x={:.3}\nbase_y={:.3}\nbase_z={:.3}\ngun_x={:.3}\ngun_y={:.3}\ngun_z={:.3}\ngun_yaw={:.1}\ngun_pitch={:.1}\nscale={:.2}\nflip={}\nkey_grab={}\nkey_blow={}\nkey_aim={}\nkey_edit={}\nkey_toggle={}\nbico=1\nbase_panel={}\ngun_panel={}\nbase_ask={}\ngun_ask={}\ntruck={}\n",
            if ON.load(Ordering::Relaxed) { 1 } else { 0 },
            if SHOW_HUD.load(Ordering::Relaxed) { 1 } else { 0 },
            self.cfg.base[0],
            self.cfg.base[1],
            self.cfg.base[2],
            self.cfg.gun[0],
            self.cfg.gun[1],
            self.cfg.gun[2],
            self.cfg.gun_yaw,
            self.cfg.gun_pitch,
            self.cfg.scale,
            if self.cfg.flip { 1 } else { 0 },
            self.cfg.key_grab,
            self.cfg.key_blow,
            self.cfg.key_aim,
            self.cfg.key_edit,
            self.cfg.key_toggle,
            u8::from(self.at_panel[0]),
            u8::from(self.at_panel[1]),
            u8::from(self.to_measure[0]),
            u8::from(self.to_measure[1]),
            self.truck,
        );
        let path = Self::config_path();
        if std::fs::write(&path, body).is_ok()
            && let Ok(meta) = std::fs::metadata(&path)
        {
            self.last_cfg_mtime = meta.modified().ok();
        }
    }
}

static STATE: LazyLock<Mutex<State>> = LazyLock::new(|| Mutex::new(State::new()));

struct Renderer {
    device: ID3D11Device,
    solid_vs: ID3D11VertexShader,
    solid_ps: ID3D11PixelShader,
    jet_vs: ID3D11VertexShader,
    jet_ps: ID3D11PixelShader,
    layout: ID3D11InputLayout,
    solid_vb: ID3D11Buffer,
    jet_vb: ID3D11Buffer,
    solid_cb: ID3D11Buffer,
    jet_cb: ID3D11Buffer,
    raster: ID3D11RasterizerState,
    opaque_blend: ID3D11BlendState,
    alpha_blend: ID3D11BlendState,
    ds_solid: ID3D11DepthStencilState,
    ds_jet: ID3D11DepthStencilState,
    depth: Option<((u32, u32), ID3D11Texture2D, ID3D11DepthStencilView)>,
}

// SAFETY: accessed only on the game's D3D11 render thread under `RENDERER`.
unsafe impl Send for Renderer {}

static RENDERER: LazyLock<Mutex<Option<Result<Renderer, ()>>>> = LazyLock::new(|| Mutex::new(None));

fn compile_shader(src: &str, entry: PCSTR, target: PCSTR) -> Result<ID3DBlob, String> {
    let mut blob = None;
    let mut err = None;
    // SAFETY: valid HLSL UTF-8 slice and null-terminated entry/target strings.
    let res = unsafe {
        D3DCompile(
            src.as_ptr() as *const c_void,
            src.len(),
            None,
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
    if let Err(e) = res {
        let msg = err
            .map(|b| unsafe {
                std::str::from_utf8_unchecked(std::slice::from_raw_parts(
                    b.GetBufferPointer() as *const u8,
                    b.GetBufferSize(),
                ))
                .to_owned()
            })
            .unwrap_or_else(|| e.to_string());
        return Err(msg);
    }
    blob.ok_or_else(|| "shader blob null".into())
}

impl Renderer {
    fn new(device: &ID3D11Device) -> Result<Self, String> {
        let svs_b = compile_shader(SOLID_HLSL, s!("SolidVS"), s!("vs_4_0"))?;
        let sps_b = compile_shader(SOLID_HLSL, s!("SolidPS"), s!("ps_4_0"))?;
        let jvs_b = compile_shader(JET_HLSL, s!("JetVS"), s!("vs_4_0"))?;
        let jps_b = compile_shader(JET_HLSL, s!("JetPS"), s!("ps_4_0"))?;

        // SAFETY: live D3D11 device and compiled shader bytecode.
        unsafe {
            let make_vs = |b: &ID3DBlob| -> Result<ID3D11VertexShader, String> {
                let mut vs = None;
                device
                    .CreateVertexShader(
                        std::slice::from_raw_parts(b.GetBufferPointer() as *const u8, b.GetBufferSize()),
                        None,
                        Some(&mut vs),
                    )
                    .map_err(|e| format!("VS: {e}"))?;
                vs.ok_or_else(|| "VS null".into())
            };
            let make_ps = |b: &ID3DBlob| -> Result<ID3D11PixelShader, String> {
                let mut ps = None;
                device
                    .CreatePixelShader(
                        std::slice::from_raw_parts(b.GetBufferPointer() as *const u8, b.GetBufferSize()),
                        None,
                        Some(&mut ps),
                    )
                    .map_err(|e| format!("PS: {e}"))?;
                ps.ok_or_else(|| "PS null".into())
            };
            let make_dyn_buf = |bytes: usize, bind: u32| -> Result<ID3D11Buffer, String> {
                let desc = D3D11_BUFFER_DESC {
                    ByteWidth: ((bytes + 15) & !15) as u32,
                    Usage: D3D11_USAGE_DYNAMIC,
                    BindFlags: bind,
                    CPUAccessFlags: D3D11_CPU_ACCESS_WRITE.0 as u32,
                    ..Default::default()
                };
                let mut buf = None;
                device.CreateBuffer(&desc, None, Some(&mut buf)).map_err(|e| format!("Buf: {e}"))?;
                buf.ok_or_else(|| "Buf null".into())
            };

            let solid_vs = make_vs(&svs_b)?;
            let solid_ps = make_ps(&sps_b)?;
            let jet_vs = make_vs(&jvs_b)?;
            let jet_ps = make_ps(&jps_b)?;

            let layout_desc = [
                D3D11_INPUT_ELEMENT_DESC {
                    SemanticName: s!("POSITION"),
                    SemanticIndex: 0,
                    Format: DXGI_FORMAT_R32G32B32_FLOAT,
                    InputSlot: 0,
                    AlignedByteOffset: 0,
                    InputSlotClass: D3D11_INPUT_PER_VERTEX_DATA,
                    InstanceDataStepRate: 0,
                },
                D3D11_INPUT_ELEMENT_DESC {
                    SemanticName: s!("NORMAL"),
                    SemanticIndex: 0,
                    Format: DXGI_FORMAT_R32G32B32_FLOAT,
                    InputSlot: 0,
                    AlignedByteOffset: 12,
                    InputSlotClass: D3D11_INPUT_PER_VERTEX_DATA,
                    InstanceDataStepRate: 0,
                },
                D3D11_INPUT_ELEMENT_DESC {
                    SemanticName: s!("COLOR"),
                    SemanticIndex: 0,
                    Format: DXGI_FORMAT_R32G32B32A32_FLOAT,
                    InputSlot: 0,
                    AlignedByteOffset: 24,
                    InputSlotClass: D3D11_INPUT_PER_VERTEX_DATA,
                    InstanceDataStepRate: 0,
                },
            ];
            let mut layout = None;
            device
                .CreateInputLayout(
                    &layout_desc,
                    std::slice::from_raw_parts(svs_b.GetBufferPointer() as *const u8, svs_b.GetBufferSize()),
                    Some(&mut layout),
                )
                .map_err(|e| format!("Layout: {e}"))?;
            let layout = layout.ok_or("Layout null")?;

            let solid_vb =
                make_dyn_buf(MAX_SOLID_VERTS * std::mem::size_of::<Vertex>(), D3D11_BIND_VERTEX_BUFFER.0 as u32)?;
            let jet_vb = make_dyn_buf(MAX_JET_VERTS * std::mem::size_of::<Vertex>(), D3D11_BIND_VERTEX_BUFFER.0 as u32)?;
            let solid_cb = make_dyn_buf(std::mem::size_of::<SolidCB>(), D3D11_BIND_CONSTANT_BUFFER.0 as u32)?;
            let jet_cb = make_dyn_buf(std::mem::size_of::<JetCB>(), D3D11_BIND_CONSTANT_BUFFER.0 as u32)?;

            let raster_desc = D3D11_RASTERIZER_DESC {
                FillMode: D3D11_FILL_SOLID,
                CullMode: D3D11_CULL_NONE,
                DepthClipEnable: true.into(),
                ..Default::default()
            };
            let mut raster = None;
            device.CreateRasterizerState(&raster_desc, Some(&mut raster)).map_err(|e| format!("Rast: {e}"))?;
            let raster = raster.ok_or("Rast null")?;

            let mut opaque_desc = D3D11_BLEND_DESC::default();
            opaque_desc.RenderTarget[0] = D3D11_RENDER_TARGET_BLEND_DESC {
                BlendEnable: false.into(),
                RenderTargetWriteMask: D3D11_COLOR_WRITE_ENABLE_ALL.0 as u8,
                ..Default::default()
            };
            let mut opaque_blend = None;
            device.CreateBlendState(&opaque_desc, Some(&mut opaque_blend)).map_err(|e| format!("Blend0: {e}"))?;
            let opaque_blend = opaque_blend.ok_or("Blend0 null")?;

            let mut alpha_desc = D3D11_BLEND_DESC::default();
            alpha_desc.RenderTarget[0] = D3D11_RENDER_TARGET_BLEND_DESC {
                BlendEnable: true.into(),
                SrcBlend: D3D11_BLEND_SRC_ALPHA,
                DestBlend: D3D11_BLEND_INV_SRC_ALPHA,
                BlendOp: D3D11_BLEND_OP_ADD,
                SrcBlendAlpha: D3D11_BLEND_ONE,
                DestBlendAlpha: D3D11_BLEND_INV_SRC_ALPHA,
                BlendOpAlpha: D3D11_BLEND_OP_ADD,
                RenderTargetWriteMask: D3D11_COLOR_WRITE_ENABLE_ALL.0 as u8,
            };
            let mut alpha_blend = None;
            device.CreateBlendState(&alpha_desc, Some(&mut alpha_blend)).map_err(|e| format!("Blend1: {e}"))?;
            let alpha_blend = alpha_blend.ok_or("Blend1 null")?;

            let ds_solid_desc = D3D11_DEPTH_STENCIL_DESC {
                DepthEnable: true.into(),
                DepthWriteMask: D3D11_DEPTH_WRITE_MASK_ALL,
                DepthFunc: D3D11_COMPARISON_GREATER_EQUAL,
                ..Default::default()
            };
            let mut ds_solid = None;
            device.CreateDepthStencilState(&ds_solid_desc, Some(&mut ds_solid)).map_err(|e| format!("DS0: {e}"))?;
            let ds_solid = ds_solid.ok_or("DS0 null")?;

            let ds_jet_desc = D3D11_DEPTH_STENCIL_DESC {
                DepthEnable: true.into(),
                DepthWriteMask: D3D11_DEPTH_WRITE_MASK_ZERO,
                DepthFunc: D3D11_COMPARISON_GREATER_EQUAL,
                ..Default::default()
            };
            let mut ds_jet = None;
            device.CreateDepthStencilState(&ds_jet_desc, Some(&mut ds_jet)).map_err(|e| format!("DS1: {e}"))?;
            let ds_jet = ds_jet.ok_or("DS1 null")?;

            Ok(Self {
                device: device.clone(),
                solid_vs,
                solid_ps,
                jet_vs,
                jet_ps,
                layout,
                solid_vb,
                jet_vb,
                solid_cb,
                jet_cb,
                raster,
                opaque_blend,
                alpha_blend,
                ds_solid,
                ds_jet,
                depth: None,
            })
        }
    }

    unsafe fn ensure_depth(&mut self, w: u32, h: u32) -> Option<&ID3D11DepthStencilView> {
        let needs = match &self.depth {
            Some(((dw, dh), _, _)) => *dw != w || *dh != h,
            None => true,
        };
        if needs {
            let desc = D3D11_TEXTURE2D_DESC {
                Width: w,
                Height: h,
                MipLevels: 1,
                ArraySize: 1,
                Format: DXGI_FORMAT_D32_FLOAT,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                Usage: D3D11_USAGE_DEFAULT,
                BindFlags: D3D11_BIND_DEPTH_STENCIL.0 as u32,
                ..Default::default()
            };
            let mut tex = None;
            if unsafe { self.device.CreateTexture2D(&desc, None, Some(&mut tex)) }.is_err() {
                return None;
            }
            let tex = tex?;
            let mut dsv = None;
            if unsafe { self.device.CreateDepthStencilView(&tex, None, Some(&mut dsv)) }.is_err() {
                return None;
            }
            self.depth = Some(((w, h), tex, dsv?));
        }
        self.depth.as_ref().map(|(_, _, dsv)| dsv)
    }

    /// The hose, then its air, over the picture.
    ///
    /// # Safety
    /// The device's own context and view, on its thread.
    unsafe fn draw(
        &mut self,
        ctx: &ID3D11DeviceContext,
        rtv: &ID3D11RenderTargetView,
        size: (u32, u32),
        solid: &[Vertex],
        jet: &[Vertex],
        (mvp, mv): (&M4, &M4),
        params: [f32; 4],
    ) {
        // SAFETY: as the caller says.
        unsafe {
        let Some(dsv) = self.ensure_depth(size.0, size.1).cloned() else { return };
        let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
        if ctx.Map(&self.solid_vb, 0, D3D11_MAP_WRITE_DISCARD, 0, Some(&mut mapped)).is_ok() {
            std::ptr::copy_nonoverlapping(solid.as_ptr(), mapped.pData as *mut Vertex, solid.len());
            ctx.Unmap(&self.solid_vb, 0);
        }
        if ctx.Map(&self.solid_cb, 0, D3D11_MAP_WRITE_DISCARD, 0, Some(&mut mapped)).is_ok() {
            *(mapped.pData as *mut SolidCB) = SolidCB {
                mvp: *mvp,
                mv: *mv,
                light_dir: [0.35, 0.78, 0.52, 0.0],
                params,
            };
            ctx.Unmap(&self.solid_cb, 0);
        }

        let vp = D3D11_VIEWPORT {
            TopLeftX: 0.0,
            TopLeftY: 0.0,
            Width: size.0 as f32,
            Height: size.1 as f32,
            MinDepth: 0.0,
            MaxDepth: 1.0,
        };
        // The game's projection is reversed Z: 0 the farthest, the greater nearer. Compared the other way round, the nozzle
        // was painted over the pistol and looked turned to the driver's face (owner 2026-12-24).
        ctx.ClearDepthStencilView(&dsv, D3D11_CLEAR_DEPTH.0 as u32, 0.0, 0);
        ctx.OMSetRenderTargets(Some(&[Some(rtv.clone())]), &dsv);
        ctx.RSSetViewports(Some(&[vp]));
        ctx.RSSetState(&self.raster);
        ctx.IASetInputLayout(&self.layout);
        ctx.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);

        let stride = std::mem::size_of::<Vertex>() as u32;
        let offset = 0u32;
        ctx.OMSetBlendState(&self.opaque_blend, None, 0xFFFF_FFFF);
        ctx.OMSetDepthStencilState(&self.ds_solid, 0);
        ctx.VSSetShader(&self.solid_vs, None);
        ctx.PSSetShader(&self.solid_ps, None);
        ctx.VSSetConstantBuffers(0, Some(&[Some(self.solid_cb.clone())]));
        ctx.PSSetConstantBuffers(0, Some(&[Some(self.solid_cb.clone())]));
        ctx.IASetVertexBuffers(0, 1, Some(&Some(self.solid_vb.clone())), Some(&stride), Some(&offset));
        ctx.Draw(solid.len() as u32, 0);

        if !jet.is_empty() {
            if ctx.Map(&self.jet_vb, 0, D3D11_MAP_WRITE_DISCARD, 0, Some(&mut mapped)).is_ok() {
                std::ptr::copy_nonoverlapping(jet.as_ptr(), mapped.pData as *mut Vertex, jet.len());
                ctx.Unmap(&self.jet_vb, 0);
            }
            if ctx.Map(&self.jet_cb, 0, D3D11_MAP_WRITE_DISCARD, 0, Some(&mut mapped)).is_ok() {
                *(mapped.pData as *mut JetCB) = JetCB { mvp: *mvp, params: [params[0], 1.0, 0.0, 0.0] };
                ctx.Unmap(&self.jet_cb, 0);
            }
            ctx.OMSetBlendState(&self.alpha_blend, None, 0xFFFF_FFFF);
            ctx.OMSetDepthStencilState(&self.ds_jet, 0);
            ctx.VSSetShader(&self.jet_vs, None);
            ctx.PSSetShader(&self.jet_ps, None);
            ctx.VSSetConstantBuffers(0, Some(&[Some(self.jet_cb.clone())]));
            ctx.PSSetConstantBuffers(0, Some(&[Some(self.jet_cb.clone())]));
            ctx.IASetVertexBuffers(0, 1, Some(&Some(self.jet_vb.clone())), Some(&stride), Some(&offset));
            ctx.Draw(jet.len() as u32, 0);
        }

        ctx.OMSetRenderTargets(None, None);
        }
    }
}

// ---------------- 3D Math Helpers ----------------
fn add3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn sub3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn scale3(a: [f32; 3], s: f32) -> [f32; 3] {
    [a[0] * s, a[1] * s, a[2] * s]
}
fn dot3(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn len3(a: [f32; 3]) -> f32 {
    dot3(a, a).sqrt()
}
fn norm3(a: [f32; 3]) -> [f32; 3] {
    let l = len3(a);
    if l > 1e-6 { scale3(a, 1.0 / l) } else { [0.0, 1.0, 0.0] }
}
fn lerp3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

fn mul_m4(a: &M4, b: &M4) -> M4 {
    let mut out = [[0.0f32; 4]; 4];
    for r in 0..4 {
        for c in 0..4 {
            out[r][c] = a[r][0] * b[0][c] + a[r][1] * b[1][c] + a[r][2] * b[2][c] + a[r][3] * b[3][c];
        }
    }
    out
}

fn transform_point(m: &M4, p: [f32; 3]) -> [f32; 3] {
    [
        m[0][0] * p[0] + m[0][1] * p[1] + m[0][2] * p[2] + m[0][3],
        m[1][0] * p[0] + m[1][1] * p[1] + m[1][2] * p[2] + m[1][3],
        m[2][0] * p[0] + m[2][1] * p[1] + m[2][2] * p[2] + m[2][3],
    ]
}

fn transform_dir(m: &M4, d: [f32; 3]) -> [f32; 3] {
    norm3([
        m[0][0] * d[0] + m[0][1] * d[1] + m[0][2] * d[2],
        m[1][0] * d[0] + m[1][1] * d[1] + m[1][2] * d[2],
        m[2][0] * d[0] + m[2][1] * d[1] + m[2][2] * d[2],
    ])
}

#[derive(Clone, Copy)]
struct Basis {
    origin: [f32; 3],
    right: [f32; 3],
    up: [f32; 3],
    fwd: [f32; 3],
    scale: f32,
}

impl Basis {
    fn pt(&self, lx: f32, ly: f32, lz: f32) -> [f32; 3] {
        let s = self.scale;
        add3(
            self.origin,
            add3(scale3(self.right, lx * s), add3(scale3(self.up, ly * s), scale3(self.fwd, lz * s))),
        )
    }

    fn dir(&self, lx: f32, ly: f32, lz: f32) -> [f32; 3] {
        norm3(add3(scale3(self.right, lx), add3(scale3(self.up, ly), scale3(self.fwd, lz))))
    }
}

// ---------------- Smooth Organic 3D Mesh Builders ----------------
fn push_tri(out: &mut Vec<Vertex>, a: [f32; 3], b: [f32; 3], c: [f32; 3], color: [f32; 4]) {
    if out.len() + 3 > MAX_SOLID_VERTS {
        return;
    }
    let n = norm3(cross3(sub3(b, a), sub3(c, a)));
    out.push(Vertex { pos: a, norm: n, color });
    out.push(Vertex { pos: b, norm: n, color });
    out.push(Vertex { pos: c, norm: n, color });
}

fn push_cylinder(
    out: &mut Vec<Vertex>,
    p0: [f32; 3],
    p1: [f32; 3],
    r0: f32,
    r1: f32,
    sides: usize,
    color: [f32; 4],
    cap0: bool,
    cap1: bool,
) {
    let axis = sub3(p1, p0);
    if len3(axis) < 1e-6 {
        return;
    }
    let w = norm3(axis);
    let tmp = if w[1].abs() < 0.9 { [0.0, 1.0, 0.0] } else { [1.0, 0.0, 0.0] };
    let u = norm3(cross3(tmp, w));
    let v = cross3(w, u);

    for i in 0..sides {
        let a0 = (i as f32 / sides as f32) * std::f32::consts::TAU;
        let a1 = ((i + 1) as f32 / sides as f32) * std::f32::consts::TAU;
        let d0 = add3(scale3(u, a0.cos()), scale3(v, a0.sin()));
        let d1 = add3(scale3(u, a1.cos()), scale3(v, a1.sin()));

        let v00 = add3(p0, scale3(d0, r0));
        let v01 = add3(p0, scale3(d1, r0));
        let v10 = add3(p1, scale3(d0, r1));
        let v11 = add3(p1, scale3(d1, r1));

        if out.len() + 6 <= MAX_SOLID_VERTS {
            out.push(Vertex { pos: v00, norm: d0, color });
            out.push(Vertex { pos: v01, norm: d1, color });
            out.push(Vertex { pos: v11, norm: d1, color });

            out.push(Vertex { pos: v00, norm: d0, color });
            out.push(Vertex { pos: v11, norm: d1, color });
            out.push(Vertex { pos: v10, norm: d0, color });
        }
        if cap0 {
            push_tri(out, p0, v01, v00, color);
        }
        if cap1 {
            push_tri(out, p1, v10, v11, color);
        }
    }
}

/// Smooth UV sphere for rounded joints, ergonomic palm swells, and capsule end-caps.
fn push_ellipsoid(
    out: &mut Vec<Vertex>,
    b: &Basis,
    center: [f32; 3],
    radii: [f32; 3],
    stacks: usize,
    slices: usize,
    color: [f32; 4],
) {
    for i in 0..stacks {
        let phi0 = (i as f32 / stacks as f32) * std::f32::consts::PI;
        let phi1 = ((i + 1) as f32 / stacks as f32) * std::f32::consts::PI;
        for j in 0..slices {
            let th0 = (j as f32 / slices as f32) * std::f32::consts::TAU;
            let th1 = ((j + 1) as f32 / slices as f32) * std::f32::consts::TAU;

            let eval = |phi: f32, th: f32| -> ([f32; 3], [f32; 3]) {
                let lx = phi.sin() * th.cos();
                let ly = phi.cos();
                let lz = phi.sin() * th.sin();
                let p = b.pt(center[0] + lx * radii[0], center[1] + ly * radii[1], center[2] + lz * radii[2]);
                let n = b.dir(lx / radii[0].max(1e-4), ly / radii[1].max(1e-4), lz / radii[2].max(1e-4));
                (p, n)
            };

            let (p00, n00) = eval(phi0, th0);
            let (p01, n01) = eval(phi0, th1);
            let (p10, n10) = eval(phi1, th0);
            let (p11, n11) = eval(phi1, th1);

            if out.len() + 6 <= MAX_SOLID_VERTS {
                out.push(Vertex { pos: p00, norm: n00, color });
                out.push(Vertex { pos: p10, norm: n10, color });
                out.push(Vertex { pos: p11, norm: n11, color });

                out.push(Vertex { pos: p00, norm: n00, color });
                out.push(Vertex { pos: p11, norm: n11, color });
                out.push(Vertex { pos: p01, norm: n01, color });
            }
        }
    }
}

/// Smooth lofted elliptical profile along a list of `(center_local, rx, ry, rz_scale)` stations.
/// Used for the organic curved pistol grip and smooth rounded receiver (zero blocky boxes!).
fn push_lofted_grip(out: &mut Vec<Vertex>, b: &Basis, rings: &[([f32; 3], f32, f32)], sides: usize, color: [f32; 4]) {
    if rings.len() < 2 {
        return;
    }
    let mut prev: Vec<([f32; 3], [f32; 3])> = Vec::with_capacity(sides);
    let mut curr: Vec<([f32; 3], [f32; 3])> = Vec::with_capacity(sides);

    for (idx, &(ctr, rx, rz)) in rings.iter().enumerate() {
        curr.clear();
        for s in 0..sides {
            let a = (s as f32 / sides as f32) * std::f32::consts::TAU;
            let ca = a.cos();
            let sa = a.sin();
            let p = b.pt(ctr[0] + ca * rx, ctr[1], ctr[2] + sa * rz);
            let n = b.dir(ca / rx.max(1e-4), 0.0, sa / rz.max(1e-4));
            curr.push((p, n));
        }
        if idx > 0 && out.len() + sides * 6 <= MAX_SOLID_VERTS {
            for s in 0..sides {
                let s1 = (s + 1) % sides;
                let (p00, n00) = prev[s];
                let (p01, n01) = prev[s1];
                let (p10, n10) = curr[s];
                let (p11, n11) = curr[s1];
                out.push(Vertex { pos: p00, norm: n00, color });
                out.push(Vertex { pos: p01, norm: n01, color });
                out.push(Vertex { pos: p11, norm: n11, color });
                out.push(Vertex { pos: p00, norm: n00, color });
                out.push(Vertex { pos: p11, norm: n11, color });
                out.push(Vertex { pos: p10, norm: n10, color });
            }
        }
        std::mem::swap(&mut prev, &mut curr);
    }
}

/// Builds a subtle 3D indicator ring around whichever target (Base or Nozzle) is being edited in F9 mode.
fn build_edit_ring(out: &mut Vec<Vertex>, center: [f32; 3], scale: f32, active: bool) {
    let col = if active { [0.18, 0.90, 1.0, 0.90] } else { [0.45, 0.55, 0.65, 0.35] };
    let segs = 20;
    let r = (if active { 0.044 } else { 0.028 }) * scale;
    let thick = (if active { 0.0028 } else { 0.0016 }) * scale;
    for i in 0..segs {
        let a0 = (i as f32 / segs as f32) * std::f32::consts::TAU;
        let a1 = ((i + 1) as f32 / segs as f32) * std::f32::consts::TAU;
        let p0 = add3(center, [a0.cos() * r, 0.005 * scale, a0.sin() * r]);
        let p1 = add3(center, [a1.cos() * r, 0.005 * scale, a1.sin() * r]);
        push_cylinder(out, p0, p1, thick, thick, 4, col, false, false);
    }
}

/// Builds the fixed metallic air-line anchor fitting mounted inside the cab.
fn build_anchor_mount(out: &mut Vec<Vertex>, anchor: [f32; 3], scale: f32, edit_mode: bool, editing_base: bool) {
    let chrome = [0.74, 0.78, 0.84, 0.95];
    let dark_metal = [0.22, 0.25, 0.30, 0.75];
    let pu_blue = [0.06, 0.36, 0.96, 0.65];

    push_cylinder(
        out,
        add3(anchor, [0.0, -0.012 * scale, 0.0]),
        anchor,
        0.017 * scale,
        0.017 * scale,
        14,
        dark_metal,
        true,
        true,
    );
    push_cylinder(
        out,
        anchor,
        add3(anchor, [0.0, 0.013 * scale, 0.0]),
        0.0105 * scale,
        0.0105 * scale,
        6,
        chrome,
        true,
        true,
    );
    push_cylinder(
        out,
        add3(anchor, [0.0, 0.013 * scale, 0.0]),
        add3(anchor, [0.0, 0.022 * scale, 0.0]),
        0.0068 * scale,
        0.0058 * scale,
        10,
        pu_blue,
        false,
        true,
    );

    if edit_mode {
        build_edit_ring(out, anchor, scale, editing_base);
    }
}

/// Builds a realistic 3D coiled blue PU spiral hose from `start` (fixed cab base) to `end` (gun fitting).
fn build_coiled_hose(out: &mut Vec<Vertex>, start: [f32; 3], end: [f32; 3], scale: f32) {
    let pu_blue = [0.05, 0.35, 0.96, 0.68];

    // Lead-in leaves the base smoothly toward the gun (never pokes up into the ceiling when mounted overhead!)
    let to_end = norm3(sub3(end, start));
    let p_start = add3(start, scale3(to_end, 0.018 * scale));
    let p_end = add3(end, scale3(to_end, -0.016 * scale));
    push_cylinder(out, start, p_start, 0.0040 * scale, 0.0040 * scale, 6, pu_blue, false, false);
    push_cylinder(out, p_end, end, 0.0040 * scale, 0.0040 * scale, 6, pu_blue, false, false);

    let dist = len3(sub3(p_end, p_start));
    // Gentle sag when short/hanging, pulls cleanly taut when stretched so it doesn't droop into the dashboard
    let sag = ((0.14 * scale) - dist * 0.16).clamp(0.015 * scale, 0.14 * scale);
    let mid = add3(lerp3(p_start, p_end, 0.5), [0.0, -sag, 0.0]);

    let sample_spine = |t: f32| -> [f32; 3] {
        let u = 1.0 - t;
        [
            u * u * p_start[0] + 2.0 * u * t * mid[0] + t * t * p_end[0],
            u * u * p_start[1] + 2.0 * u * t * mid[1] + t * t * p_end[1],
            u * u * p_start[2] + 2.0 * u * t * mid[2] + t * t * p_end[2],
        ]
    };

    let coils = 24.0f32;
    let steps_per_coil = 8usize;
    let total_rings = (coils as usize) * steps_per_coil;
    let sides = 6usize;

    let stretch = (dist / (0.28 * scale)).clamp(0.8, 2.8);
    let coil_r = (0.021 * scale) / (0.82 + 0.18 * stretch);
    let tube_r = 0.0040 * scale;

    let mut helix_pts = Vec::with_capacity(total_rings + 1);
    let init_t = norm3(sub3(sample_spine(0.01), p_start));
    let mut ref_n = if init_t[1].abs() < 0.9 {
        norm3(cross3(init_t, [0.0, 1.0, 0.0]))
    } else {
        norm3(cross3(init_t, [1.0, 0.0, 0.0]))
    };

    for i in 0..=total_rings {
        let frac = i as f32 / total_rings as f32;
        let c = sample_spine(frac);
        let c_next = sample_spine((frac + 0.005).min(1.0));
        let c_prev = sample_spine((frac - 0.005).max(0.0));
        let tang = norm3(sub3(c_next, c_prev));

        let proj = scale3(tang, dot3(ref_n, tang));
        ref_n = norm3(sub3(ref_n, proj));
        let ref_b = cross3(tang, ref_n);

        let taper = (frac * 14.0).min(1.0) * ((1.0 - frac) * 14.0).min(1.0);
        let angle = frac * coils * std::f32::consts::TAU;
        let r = coil_r * taper;
        let offset = add3(scale3(ref_n, angle.cos() * r), scale3(ref_b, angle.sin() * r));
        helix_pts.push(add3(c, offset));
    }

    let mut prev_ring: Vec<([f32; 3], [f32; 3])> = Vec::with_capacity(sides);
    let mut cur_ring: Vec<([f32; 3], [f32; 3])> = Vec::with_capacity(sides);
    let mut tube_n = [0.0, 1.0, 0.0];

    for i in 0..helix_pts.len() {
        let p = helix_pts[i];
        let tang = if i == 0 {
            norm3(sub3(helix_pts[1], helix_pts[0]))
        } else if i + 1 == helix_pts.len() {
            norm3(sub3(helix_pts[i], helix_pts[i - 1]))
        } else {
            norm3(sub3(helix_pts[i + 1], helix_pts[i - 1]))
        };

        if i == 0 {
            let tmp = if tang[1].abs() < 0.9 { [0.0, 1.0, 0.0] } else { [1.0, 0.0, 0.0] };
            tube_n = norm3(cross3(tmp, tang));
        } else {
            let proj = scale3(tang, dot3(tube_n, tang));
            tube_n = norm3(sub3(tube_n, proj));
        }
        let tube_b = cross3(tang, tube_n);

        cur_ring.clear();
        for s in 0..sides {
            let a = (s as f32 / sides as f32) * std::f32::consts::TAU;
            let n = add3(scale3(tube_n, a.cos()), scale3(tube_b, a.sin()));
            cur_ring.push((add3(p, scale3(n, tube_r)), n));
        }

        if i > 0 && out.len() + sides * 6 <= MAX_SOLID_VERTS {
            for s in 0..sides {
                let s1 = (s + 1) % sides;
                let (p00, n00) = prev_ring[s];
                let (p01, n01) = prev_ring[s1];
                let (p10, n10) = cur_ring[s];
                let (p11, n11) = cur_ring[s1];

                out.push(Vertex { pos: p00, norm: n00, color: pu_blue });
                out.push(Vertex { pos: p01, norm: n01, color: pu_blue });
                out.push(Vertex { pos: p11, norm: n11, color: pu_blue });

                out.push(Vertex { pos: p00, norm: n00, color: pu_blue });
                out.push(Vertex { pos: p11, norm: n11, color: pu_blue });
                out.push(Vertex { pos: p10, norm: n10, color: pu_blue });
            }
        }
        std::mem::swap(&mut prev_ring, &mut cur_ring);
    }
}

/// Builds the smooth, organically rounded matte-black & chrome 3D air blow gun (matching the photo, zero blocky boxes!).
/// Returns `(bottom_fitting_cab, nozzle_tip_cab, nozzle_dir_cab)`.
fn build_blow_gun(out: &mut Vec<Vertex>, b: &Basis, trigger_pull: f32) -> ([f32; 3], [f32; 3], [f32; 3]) {
    let body_black = [0.11, 0.12, 0.14, 0.20];
    let grip_dark = [0.065, 0.072, 0.085, 0.10];
    let chrome = [0.80, 0.84, 0.89, 0.96];
    let steel = [0.56, 0.60, 0.66, 0.85];

    // 1. Organic lofted ergonomic pistol grip (smooth curved profile from bottom collar to rounded top crown)
    let grip_rings: [([f32; 3], f32, f32); 11] = [
        ([0.0, -0.084, -0.013], 0.0115, 0.0135),
        ([0.0, -0.074, -0.012], 0.0125, 0.0155),
        ([0.0, -0.060, -0.010], 0.0128, 0.0165),
        ([0.0, -0.046, -0.008], 0.0124, 0.0160),
        ([0.0, -0.032, -0.005], 0.0118, 0.0150),
        ([0.0, -0.020, -0.001], 0.0115, 0.0145),
        ([0.0, -0.010,  0.001], 0.0112, 0.0145),
        ([0.0,  0.000, -0.002], 0.0116, 0.0170),
        ([0.0,  0.008, -0.004], 0.0122, 0.0205),
        ([0.0,  0.016, -0.005], 0.0110, 0.0195),
        ([0.0,  0.022, -0.005], 0.0060, 0.0130),
    ];
    push_lofted_grip(out, b, &grip_rings, 14, body_black);

    // Subtle contoured anti-slip grip ribs along the lower handle
    for r in 0..6 {
        let y = -0.070 + r as f32 * 0.0085;
        let z = -0.011 + r as f32 * 0.0017;
        push_cylinder(
            out,
            b.pt(0.0, y, z),
            b.pt(0.0, y + 0.0026, z + 0.0004),
            0.0136 * b.scale,
            0.0136 * b.scale,
            12,
            grip_dark,
            false,
            false,
        );
    }

    // Smooth curved middle-finger spur on the front of the grip (like the photo)
    push_cylinder(
        out,
        b.pt(0.0, -0.022, 0.006),
        b.pt(0.0, -0.025, 0.023),
        0.0058 * b.scale,
        0.0036 * b.scale,
        10,
        body_black,
        false,
        true,
    );
    push_ellipsoid(out, b, [0.0, -0.025, 0.023], [0.0036, 0.0036, 0.0036], 5, 8, body_black);

    // 2. Smooth rounded tubular upper barrel/crown (NO square boxes!)
    push_cylinder(
        out,
        b.pt(0.0, 0.012, -0.032),
        b.pt(0.0, 0.012, 0.030),
        0.0112 * b.scale,
        0.0102 * b.scale,
        16,
        body_black,
        true,
        true,
    );
    // Rounded back & front shoulder caps so the upper crown looks molded polymer
    push_ellipsoid(out, b, [0.0, 0.012, -0.031], [0.0112, 0.0112, 0.009], 6, 12, body_black);
    push_ellipsoid(out, b, [0.0, 0.012, 0.029], [0.0102, 0.0102, 0.007], 6, 12, body_black);

    // 3. Rear metallic hanging knob / valve button (rounded, proportional to the photo)
    push_cylinder(
        out,
        b.pt(0.0, 0.012, -0.044),
        b.pt(0.0, 0.012, -0.033),
        0.0048 * b.scale,
        0.0058 * b.scale,
        12,
        steel,
        true,
        true,
    );
    push_cylinder(
        out,
        b.pt(0.0, 0.012, -0.049),
        b.pt(0.0, 0.012, -0.043),
        0.0085 * b.scale,
        0.0075 * b.scale,
        14,
        chrome,
        true,
        true,
    );
    push_ellipsoid(out, b, [0.0, 0.012, -0.049], [0.0085, 0.0085, 0.0032], 5, 12, chrome);

    // 4. Tapered chrome/silver front blow nozzle with machined collar
    push_cylinder(
        out,
        b.pt(0.0, 0.012, 0.032),
        b.pt(0.0, 0.012, 0.040),
        0.0072 * b.scale,
        0.0068 * b.scale,
        12,
        steel,
        false,
        true,
    );
    push_cylinder(
        out,
        b.pt(0.0, 0.012, 0.040),
        b.pt(0.0, 0.012, 0.056),
        0.0060 * b.scale,
        0.0042 * b.scale,
        12,
        chrome,
        false,
        true,
    );
    push_cylinder(
        out,
        b.pt(0.0, 0.012, 0.056),
        b.pt(0.0, 0.012, 0.072),
        0.0042 * b.scale,
        0.0030 * b.scale,
        12,
        chrome,
        false,
        true,
    );

    // 5. Sleek curved animated trigger (pivots smoothly backward when pressed)
    let pull = trigger_pull * 0.010;
    push_cylinder(
        out,
        b.pt(0.0, 0.002, 0.016 - pull * 0.4),
        b.pt(0.0, -0.016, 0.022 - pull),
        0.0042 * b.scale,
        0.0035 * b.scale,
        10,
        grip_dark,
        true,
        true,
    );
    push_ellipsoid(out, b, [0.0, -0.016, 0.022 - pull], [0.0036, 0.0042, 0.0036], 5, 8, grip_dark);

    // 6. Chrome/brass quick-connect fitting at bottom of grip
    push_cylinder(
        out,
        b.pt(0.0, -0.097, -0.014),
        b.pt(0.0, -0.083, -0.013),
        0.0080 * b.scale,
        0.0088 * b.scale,
        6,
        chrome,
        true,
        true,
    );
    push_cylinder(
        out,
        b.pt(0.0, -0.106, -0.015),
        b.pt(0.0, -0.097, -0.014),
        0.0062 * b.scale,
        0.0070 * b.scale,
        10,
        steel,
        true,
        false,
    );

    let fitting_pos = b.pt(0.0, -0.106, -0.015);
    let nozzle_tip = b.pt(0.0, 0.012, 0.074);
    let nozzle_dir = b.dir(0.0, 0.0, 1.0);
    (fitting_pos, nozzle_tip, nozzle_dir)
}

/// Builds multi-layer realistic 3D compressed-air jet + mist puffs + swirling cabin dust specks/clouds.
fn build_air_jet(
    out: &mut Vec<Vertex>,
    tip: [f32; 3],
    dir: [f32; 3],
    cam_right: [f32; 3],
    cam_up: [f32; 3],
    puffs: &[AirPuff],
    dust: &[DustMote],
    blowing: bool,
    scale: f32,
) {
    if blowing {
        let tmp = if dir[1].abs() < 0.9 { [0.0, 1.0, 0.0] } else { [1.0, 0.0, 0.0] };
        let u = norm3(cross3(tmp, dir));
        let v = cross3(dir, u);
        let sides = 14usize;

        // Dual-layer volumetric cone: (inner tight high-pressure core, outer expanding turbulent sheath)
        let layers: [(f32, f32, f32, [f32; 4]); 2] = [
            (0.38 * scale, 0.0028 * scale, 0.028 * scale, [0.94, 0.98, 1.0, 0.42]),
            (0.72 * scale, 0.0045 * scale, 0.092 * scale, [0.82, 0.92, 1.0, 0.22]),
        ];
        for (len, r0, r1, c_base) in layers {
            let rings = 4usize;
            for k in 0..rings {
                let t0 = k as f32 / rings as f32;
                let t1 = (k + 1) as f32 / rings as f32;
                let p0 = add3(tip, scale3(dir, len * t0));
                let p1 = add3(tip, scale3(dir, len * t1));
                let rad0 = r0 + (r1 - r0) * t0;
                let rad1 = r0 + (r1 - r0) * t1;
                for i in 0..sides {
                    let a0 = (i as f32 / sides as f32) * std::f32::consts::TAU;
                    let a1 = ((i + 1) as f32 / sides as f32) * std::f32::consts::TAU;
                    let d0 = add3(scale3(u, a0.cos()), scale3(v, a0.sin()));
                    let d1 = add3(scale3(u, a1.cos()), scale3(v, a1.sin()));
                    let v00 = add3(p0, scale3(d0, rad0));
                    let v01 = add3(p0, scale3(d1, rad0));
                    let v10 = add3(p1, scale3(d0, rad1));
                    let v11 = add3(p1, scale3(d1, rad1));
                    if out.len() + 6 <= MAX_JET_VERTS {
                        // Negative z encodes axial fraction (-0.001..-1.0) for animated airflow shader
                        let z0 = -(t0.max(0.001));
                        let z1 = -(t1.max(0.001));
                        out.push(Vertex { pos: v00, norm: [a0, 0.0, z0], color: c_base });
                        out.push(Vertex { pos: v01, norm: [a1, 0.0, z0], color: c_base });
                        out.push(Vertex { pos: v11, norm: [a1, 0.0, z1], color: c_base });
                        out.push(Vertex { pos: v00, norm: [a0, 0.0, z0], color: c_base });
                        out.push(Vertex { pos: v11, norm: [a1, 0.0, z1], color: c_base });
                        out.push(Vertex { pos: v10, norm: [a0, 0.0, z1], color: c_base });
                    }
                }
            }
        }
    }

    // Fast pressurized air puffs leaving the nozzle tip
    for pf in puffs {
        if out.len() + 6 > MAX_JET_VERTS {
            break;
        }
        let t = (pf.age / pf.life).clamp(0.0, 1.0);
        let alpha = (1.0 - t) * (1.0 - t) * 0.30;
        let sz = pf.size * (0.6 + 1.8 * t);
        let rx = scale3(cam_right, sz);
        let ry = scale3(cam_up, sz);
        let col = [0.90, 0.96, 1.0, alpha];

        let bl = sub3(sub3(pf.pos, rx), ry);
        let br = sub3(add3(pf.pos, rx), ry);
        let tr = add3(add3(pf.pos, rx), ry);
        let tl = add3(sub3(pf.pos, rx), ry);

        out.push(Vertex { pos: bl, norm: [-1.0, -1.0, t], color: col });
        out.push(Vertex { pos: br, norm: [1.0, -1.0, t], color: col });
        out.push(Vertex { pos: tr, norm: [1.0, 1.0, t], color: col });
        out.push(Vertex { pos: bl, norm: [-1.0, -1.0, t], color: col });
        out.push(Vertex { pos: tr, norm: [1.0, 1.0, t], color: col });
        out.push(Vertex { pos: tl, norm: [-1.0, 1.0, t], color: col });
    }

    // Swirling 3D cabin dust grains & billowing dust clouds flying across the cab/screen!
    for dm in dust {
        if out.len() + 6 > MAX_JET_VERTS {
            break;
        }
        let t = (dm.age / dm.life).clamp(0.0, 1.0);
        let fade_in = (t * 8.0).min(1.0);
        let fade_out = (1.0 - t) * (1.0 - t);
        let (alpha, sz, kind_z) = if dm.is_speck {
            (fade_in * fade_out * 0.78, dm.size * (0.85 + 0.35 * t), 2.0)
        } else {
            (fade_in * fade_out * 0.19, dm.size * (0.75 + 1.65 * t), 0.5)
        };
        let rx = scale3(cam_right, sz);
        let ry = scale3(cam_up, sz);
        let col = [dm.tint[0], dm.tint[1], dm.tint[2], alpha];

        let bl = sub3(sub3(dm.pos, rx), ry);
        let br = sub3(add3(dm.pos, rx), ry);
        let tr = add3(add3(dm.pos, rx), ry);
        let tl = add3(sub3(dm.pos, rx), ry);

        out.push(Vertex { pos: bl, norm: [-1.0, -1.0, kind_z], color: col });
        out.push(Vertex { pos: br, norm: [1.0, -1.0, kind_z], color: col });
        out.push(Vertex { pos: tr, norm: [1.0, 1.0, kind_z], color: col });
        out.push(Vertex { pos: bl, norm: [-1.0, -1.0, kind_z], color: col });
        out.push(Vertex { pos: tr, norm: [1.0, 1.0, kind_z], color: col });
        out.push(Vertex { pos: tl, norm: [-1.0, 1.0, kind_z], color: col });
    }
}

/// Where the resting nozzle points: yaw 0 is straight ahead (-Z in the cab), more of it to the right.
fn nozzle_way(yaw: f32, pitch: f32) -> [f32; 3] {
    let (yaw, pitch) = (yaw.to_radians(), pitch.to_radians());
    norm3([yaw.sin() * pitch.cos(), pitch.sin(), -yaw.cos() * pitch.cos()])
}

/// Where the nozzle points in the hand, seen from the eyes (-Z ahead): away from the driver, a little to the left, and
/// after the aim.
fn held_way(aim_x: f32, aim_y: f32) -> [f32; 3] {
    norm3([(-0.14 + aim_x * 0.50).clamp(-0.65, 0.65), (-0.04 + aim_y * 0.40).clamp(-0.55, 0.55), -1.0])
}

/// A turn in degrees, kept within half a round each way.
fn turned(yaw: f32, by: f32) -> f32 {
    (yaw + by + 180.0).rem_euclid(360.0) - 180.0
}

fn key_down(vk: i32) -> bool {
    if vk <= 0 {
        return false;
    }
    // SAFETY: stateless Win32 key state query.
    unsafe { (GetAsyncKeyState(vk) as u16) & 0x8000 != 0 }
}

/// Called once per frame inside `d3d::on_present` right after `float_screen::on_present`.
///
/// # Safety
/// Must be called on the game's D3D11 render thread with a valid live `IDXGISwapChain` raw pointer.
pub unsafe fn on_present(swapchain: *mut c_void) {
    let paused = crate::telemetry::paused();
    let walking = crate::character::walking();
    let cab = if paused || walking { None } else { crate::float_screen::cab_this_frame() };

    let mut st = STATE.lock().unwrap_or_else(|e| e.into_inner());
    st.poll_hot_reload();

    let now = Instant::now();
    let dt = now.saturating_duration_since(st.last_time).as_secs_f32().clamp(0.001, 0.05);
    st.last_time = now;

    let can_input = cab.is_some()
        && crate::d3d::game_has_keys()
        && !crate::typing::typing()
        && !crate::input::interaction_active();

    // Native Win32 key-capture mode (works even while the in-game phone is open!)
    if let Some(mode) = st.listen_mode {
        if now >= st.listen_ready_at && crate::d3d::game_has_keys() {
            if key_down(VK_ESCAPE.0 as i32) {
                st.listen_mode = None;
                st.save();
                log!("air_hose: key capture cancelled");
            } else {
                // The left mouse button only for blowing.
                let picked = st.choice.pressed(if mode == 2 { 0x01 } else { 0x02 }, |key| key_down(key as i32)).map(|vk| vk as i32);
                if let Some(vk) = picked {
                    match mode {
                        1 => st.cfg.key_grab = vk,
                        2 => st.cfg.key_blow = vk,
                        3 => st.cfg.key_aim = vk,
                        _ => {}
                    }
                    HUD_KEY_GRAB.store(st.cfg.key_grab, Ordering::Relaxed);
                    HUD_KEY_BLOW.store(st.cfg.key_blow, Ordering::Relaxed);
                    HUD_KEY_AIM.store(st.cfg.key_aim, Ordering::Relaxed);
                    st.listen_mode = None;
                    st.was_grab = true;
                    st.save();
                    crate::character::air_hose_click();
                    log!("air_hose: bound mode={mode} to VK 0x{vk:02X}");
                }
            }
        }
    }

    let toggle_now = can_input && key_down(st.cfg.key_toggle);
    if toggle_now && !st.was_toggle {
        let next = !ON.load(Ordering::Relaxed);
        ON.store(next, Ordering::Relaxed);
        if !next {
            GRABBED.store(false, Ordering::Release);
            AIMING_NOZZLE.store(false, Ordering::Release);
            st.edit_mode = false;
            st.placing.leave();
            st.blowing = false;
            crate::character::air_hose_loop(false, 0.0);
        }
        st.save();
        log!("air_hose: visible={next}");
    }
    st.was_toggle = toggle_now;

    place::set_measuring(st.to_measure[0] || st.to_measure[1]);
    if !ON.load(Ordering::Relaxed) || cab.is_none() {
        st.placing.leave();
        if GRABBED.swap(false, Ordering::AcqRel) {
            AIMING_NOZZLE.store(false, Ordering::Release);
        }
        if st.blowing {
            st.blowing = false;
            crate::character::air_hose_loop(false, 0.0);
        }
        return;
    }

    // Grab / holster key (default E)
    let grab_now = can_input && !st.edit_mode && key_down(st.cfg.key_grab);
    if grab_now && !st.was_grab {
        let next = !GRABBED.load(Ordering::Acquire);
        GRABBED.store(next, Ordering::Release);
        crate::character::air_hose_click();
        if !next {
            AIMING_NOZZLE.store(false, Ordering::Release);
            st.blowing = false;
            crate::character::air_hose_loop(false, 0.0);
            st.aim_x = 0.0;
            st.aim_y = 0.0;
            st.sway_vel[0] += 0.30;
        }
        log!("air_hose: grabbed={next}");
    }
    st.was_grab = grab_now;

    // Position Mode key (default F9)
    let edit_now = can_input && key_down(st.cfg.key_edit);
    if edit_now && !st.was_edit {
        if st.edit_mode {
            st.end_edit();
        } else {
            st.start_edit();
        }
        log!("air_hose: edit_mode={} target={}", st.edit_mode, st.edit_target);
    }
    st.was_edit = edit_now;

    // Esc = exit edit mode or holster
    let esc_now = can_input && key_down(VK_ESCAPE.0 as i32);
    if esc_now && !st.was_esc {
        if st.edit_mode {
            st.end_edit();
        } else if GRABBED.swap(false, Ordering::AcqRel) {
            AIMING_NOZZLE.store(false, Ordering::Release);
            st.blowing = false;
            crate::character::air_hose_loop(false, 0.0);
            st.aim_x = 0.0;
            st.aim_y = 0.0;
        }
    }
    st.was_esc = esc_now;

    // Position Mode adjustments: Tab toggles Base (0) vs Nozzle (1)
    if st.edit_mode && can_input {
        let tab_now = key_down(VK_TAB.0 as i32);
        if tab_now && !st.was_tab {
            st.edit_target = 1 - st.edit_target;
            log!("air_hose: edit_target={}", if st.edit_target == 0 { "base" } else { "gun" });
        }
        st.was_tab = tab_now;

        let which = usize::from(st.edit_target);
        if [VK_LEFT, VK_RIGHT, VK_PRIOR, VK_NEXT].iter().any(|k| key_down(k.0 as i32)) {
            st.by_keys[which] = true;
        }
        // Nearer or further by hand: it stays where it's put.
        if [VK_UP, VK_DOWN].iter().any(|k| key_down(k.0 as i32)) {
            (st.at_panel[which], st.to_measure[which]) = (false, false);
        }
        let move_spd = 0.42 * dt;
        let target = if st.edit_target == 0 { &mut st.cfg.base } else { &mut st.cfg.gun };
        if key_down(VK_LEFT.0 as i32) {
            target[0] = (target[0] - move_spd).clamp(REACH[0].0, REACH[0].1);
        }
        if key_down(VK_RIGHT.0 as i32) {
            target[0] = (target[0] + move_spd).clamp(REACH[0].0, REACH[0].1);
        }
        if key_down(VK_UP.0 as i32) {
            target[2] = (target[2] - move_spd).clamp(REACH[2].0, REACH[2].1);
        }
        if key_down(VK_DOWN.0 as i32) {
            target[2] = (target[2] + move_spd).clamp(REACH[2].0, REACH[2].1);
        }
        if key_down(VK_PRIOR.0 as i32) {
            target[1] = (target[1] + move_spd).clamp(REACH[1].0, REACH[1].1);
        }
        if key_down(VK_NEXT.0 as i32) {
            target[1] = (target[1] - move_spd).clamp(REACH[1].0, REACH[1].1);
        }
        if st.edit_target == 1 {
            // Rotate resting nozzle yaw with Q / E
            if key_down(VK_Q) {
                st.cfg.gun_yaw = (st.cfg.gun_yaw - 90.0 * dt).clamp(-180.0, 180.0);
            }
            if key_down(VK_E_DEFAULT) {
                st.cfg.gun_yaw = (st.cfg.gun_yaw + 90.0 * dt).clamp(-180.0, 180.0);
            }
        }
        if key_down(VK_OEM_PLUS.0 as i32) || key_down(VK_ADD.0 as i32) {
            st.cfg.scale = (st.cfg.scale + 0.65 * dt).clamp(0.45, 2.0);
        }
        if key_down(VK_OEM_MINUS.0 as i32) || key_down(VK_SUBTRACT.0 as i32) {
            st.cfg.scale = (st.cfg.scale - 0.65 * dt).clamp(0.45, 2.0);
        }
        let r_now = key_down(VK_R);
        if r_now && !st.was_r {
            st.cfg.flip = !st.cfg.flip;
        }
        st.was_r = r_now;
    }

    let grabbed = GRABBED.load(Ordering::Acquire);
    let aim_down = grabbed && can_input && key_down(st.cfg.key_aim);
    AIMING_NOZZLE.store(aim_down, Ordering::Release);

    let dx = AIM_DX.swap(0, Ordering::Relaxed);
    let dy = AIM_DY.swap(0, Ordering::Relaxed);
    if aim_down {
        // Wide full-screen nozzle range (no tight center box limiter!)
        st.aim_x = (st.aim_x + dx as f32 * 0.00095).clamp(-0.85, 0.85);
        st.aim_y = (st.aim_y - dy as f32 * 0.00095).clamp(-0.50, 0.55);
    }

    let blow_down = grabbed && can_input && key_down(st.cfg.key_blow);
    if blow_down != st.blowing {
        st.blowing = blow_down;
        if blow_down {
            crate::character::air_hose_click();
        }
        crate::character::air_hose_loop(blow_down, 0.78);
    }

    let target_grab = if grabbed { 1.0 } else { 0.0 };
    st.grab_blend += (target_grab - st.grab_blend) * (dt * 10.5).min(1.0);
    let target_trig = if blow_down { 1.0 } else { 0.0 };
    st.trigger_pull += (target_trig - st.trigger_pull) * (dt * 22.0).min(1.0);

    // Realistic 3D pendulum sway driven by truck acceleration & steering
    let truck = crate::telemetry::truck();
    let accel_z = ((truck.speed - st.last_speed) / dt).clamp(-12.0, 12.0);
    let mut d_head = truck.heading - st.last_heading;
    if d_head > 0.5 {
        d_head -= 1.0;
    } else if d_head < -0.5 {
        d_head += 1.0;
    }
    let lat_g = (d_head * std::f32::consts::TAU * truck.speed / dt).clamp(-10.0, 10.0);
    st.last_speed = truck.speed;
    st.last_heading = truck.heading;

    let k = 28.0f32;
    let damp = 4.2f32;
    let fx = -st.sway_pos[0] * k - st.sway_vel[0] * damp - lat_g * 0.006;
    let fz = -st.sway_pos[1] * k - st.sway_vel[1] * damp + accel_z * 0.005;
    st.sway_vel[0] += fx * dt;
    st.sway_vel[1] += fz * dt;
    st.sway_pos[0] = (st.sway_pos[0] + st.sway_vel[0] * dt).clamp(-0.06, 0.06);
    st.sway_pos[1] = (st.sway_pos[1] + st.sway_vel[1] * dt).clamp(-0.06, 0.06);

    let (cab_mv, proj) = cab.unwrap();
    let Some(cab_inv) = invert_m4(&cab_mv) else { return };
    let mvp = mul_m4(&proj, &cab_mv);

    // SAFETY: the game's live swap chain (the caller's contract).
    let picture = unsafe { IDXGISwapChain::from_raw_borrowed(&swapchain).and_then(|sc| sc.GetDesc().ok()) };
    let mut pointer = None;
    if let Some(desc) = picture {
        let view = place::View {
            picture: [desc.BufferDesc.Width.max(1) as f32, desc.BufferDesc.Height.max(1) as f32],
            projection: &proj,
            modelview: &cab_mv,
            from_view: &cab_inv,
        };
        let spots = [st.cfg.base, st.cfg.gun];
        if st.edit_mode && can_input {
            let chosen = usize::from(st.edit_target);
            // SAFETY: on the game's render thread (the caller's contract).
            let moved = unsafe { st.placing.mouse(spots, chosen, dt, &view) };
            st.edit_target = moved.chosen as u8;
            pointer = Some(moved.pointer);
            if let Some((to, on_panel)) = moved.to {
                st.set_spot(moved.chosen, to);
                (st.at_panel[moved.chosen], st.to_measure[moved.chosen]) = (on_panel, false);
                st.by_keys[moved.chosen] = false;
            }
            if moved.notches != 0 && moved.chosen == place::GUN {
                st.cfg.gun_yaw = turned(st.cfg.gun_yaw, moved.notches as f32 * 5.0);
            }
        } else {
            st.placing.leave();
            for i in 0..2 {
                if st.edit_mode || !st.to_measure[i] {
                    continue;
                }
                // SAFETY: as above.
                if let Some(done) = unsafe { st.placing.measure(i, spots[i], &view) } {
                    if let Some(to) = done {
                        st.set_spot(i, to);
                    }
                    st.to_measure[i] = false;
                    st.save();
                    log!("air_hose: {} {}: {:.3?}", ["base", "pistol"][i], if done.is_some() { "against the panel" } else { "left, no panel behind it" }, [st.cfg.base, st.cfg.gun][i]);
                }
            }
        }
    }

    let base = st.cfg.base;
    let scale = st.cfg.scale;
    let side = if st.cfg.flip { 1.0f32 } else { -1.0f32 };

    // Independent resting pose for the nozzle in cab space (with user yaw/pitch + gentle sway)
    // (It only leans with the truck: its place stays, as the radio's.)
    let rest_origin = st.cfg.gun;
    let rest_fwd = nozzle_way(st.cfg.gun_yaw, st.cfg.gun_pitch);
    let rest_up_ref = norm3([st.sway_pos[0] * 1.8, 1.0, st.sway_pos[1] * 1.8]);
    let rest_right = norm3(cross3(rest_fwd, rest_up_ref));
    let rest_up = norm3(cross3(rest_right, rest_fwd));

    // Held pose: natural right-hand position with the rear knob facing the driver and the
    // tapered silver nozzle pointing into the dashboard (-Z), slightly angled left (~8 deg).
    let recoil_x = if blow_down { (st.rand01() - 0.5) * 0.0025 } else { 0.0 };
    let recoil_y = if blow_down { (st.rand01() - 0.5) * 0.0025 } else { 0.0 };
    let hand_view = [0.16 + st.aim_x + recoil_x, -0.14 + st.aim_y + recoil_y, -0.38];
    let hand_origin = transform_point(&cab_inv, hand_view);

    // Into the windshield, a little to the left as at rest.
    let v_fwd = held_way(st.aim_x, st.aim_y);
    let v_right = norm3(cross3(v_fwd, [0.0, 1.0, 0.0]));
    let v_up = norm3(cross3(v_right, v_fwd));

    let hand_fwd = transform_dir(&cab_inv, v_fwd);
    let hand_up = transform_dir(&cab_inv, v_up);

    let g = st.grab_blend;
    let gun_origin = lerp3(rest_origin, hand_origin, g);
    let gun_fwd = norm3(lerp3(rest_fwd, hand_fwd, g));
    let gun_up_raw = norm3(lerp3(rest_up, hand_up, g));
    let gun_right = norm3(cross3(gun_fwd, gun_up_raw));
    let gun_up = norm3(cross3(gun_right, gun_fwd));

    let gun_basis = Basis {
        origin: gun_origin,
        right: gun_right,
        up: gun_up,
        fwd: gun_fwd,
        scale,
    };

    let mut solid_verts = Vec::with_capacity(8_000);
    build_anchor_mount(&mut solid_verts, base, scale, st.edit_mode, st.edit_target == 0);
    if st.edit_mode {
        build_edit_ring(&mut solid_verts, st.cfg.gun, scale, st.edit_target == 1);
    }
    if let Some(at) = pointer {
        let b = Basis { origin: at, right: [1.0, 0.0, 0.0], up: [0.0, 1.0, 0.0], fwd: [0.0, 0.0, 1.0], scale: 1.0 };
        push_ellipsoid(&mut solid_verts, &b, [0.0; 3], [0.0026; 3], 6, 10, [0.98, 0.55, 0.10, 0.0]);
    }
    let (fitting_pos, nozzle_tip, nozzle_dir) = build_blow_gun(&mut solid_verts, &gun_basis, st.trigger_pull);
    build_coiled_hose(&mut solid_verts, base, fitting_pos, scale);

    let cam_right = transform_dir(&cab_inv, [1.0, 0.0, 0.0]);
    let cam_up = transform_dir(&cab_inv, [0.0, 1.0, 0.0]);
    let cam_fwd = transform_dir(&cab_inv, [0.0, 0.0, -1.0]);

    if blow_down {
        for _ in 0..4 {
            if st.puffs.len() < MAX_PUFFS {
                let s1 = (st.rand01() - 0.5) * 0.24;
                let s2 = (st.rand01() - 0.5) * 0.24;
                let spd = (1.8 + st.rand01() * 1.6) * scale;
                let vel = scale3(
                    norm3(add3(nozzle_dir, add3(scale3(gun_right, s1), scale3(gun_up, s2)))),
                    spd,
                );
                let life = 0.14 + st.rand01() * 0.14;
                let size = (0.011 + st.rand01() * 0.015) * scale;
                st.puffs.push(AirPuff { pos: nozzle_tip, vel, age: 0.0, life, size });
            }
        }
        // Spawn swirling 3D dust specks & billowing dust haze clouds lifted by the air jet across the cab/screen!
        for _ in 0..5 {
            if st.dust.len() < MAX_DUST {
                let is_speck = st.rand01() > 0.24;
                // Spawn mostly from the blast zone ahead of the nozzle, plus some near the viewport for full-screen dust feel
                let near_cam = st.rand01() < 0.40;
                let pos = if near_cam {
                    let vx = (st.rand01() - 0.5) * 1.30;
                    let vy = (st.rand01() - 0.5) * 0.80;
                    let vz = -(0.35 + st.rand01() * 0.55);
                    transform_point(&cab_inv, [vx, vy, vz])
                } else {
                    let dist = (0.28 + st.rand01() * 0.45) * scale;
                    let sx = (st.rand01() - 0.5) * 0.24 * scale;
                    let sy = (st.rand01() - 0.5) * 0.18 * scale;
                    add3(
                        add3(nozzle_tip, scale3(nozzle_dir, dist)),
                        add3(scale3(cam_right, sx), scale3(cam_up, sy)),
                    )
                };
                // Burst outward/upward in a swirling cloud across the cab
                let vx = (st.rand01() - 0.5) * 1.35;
                let vy = 0.18 + st.rand01() * 0.85;
                let vz = (st.rand01() - 0.35) * 0.90;
                let vel = add3(
                    scale3(cam_right, vx),
                    add3(scale3(cam_up, vy), scale3(cam_fwd, vz)),
                );
                let warmth = st.rand01();
                let tint = if is_speck {
                    [0.82 + warmth * 0.14, 0.76 + warmth * 0.12, 0.64 + warmth * 0.12]
                } else {
                    [0.76 + warmth * 0.08, 0.72 + warmth * 0.07, 0.64 + warmth * 0.06]
                };
                let size = if is_speck {
                    (0.0028 + st.rand01() * 0.0048) * scale
                } else {
                    (0.038 + st.rand01() * 0.055) * scale
                };
                let life = if is_speck { 1.3 + st.rand01() * 1.3 } else { 1.1 + st.rand01() * 1.1 };
                let phase = st.rand01() * std::f32::consts::TAU;
                st.dust.push(DustMote { pos, vel, swirl_phase: phase, age: 0.0, life, size, is_speck, tint });
            }
        }
    }
    st.puffs.retain_mut(|p| {
        p.age += dt;
        p.pos = add3(p.pos, scale3(p.vel, dt));
        p.vel = scale3(p.vel, 0.92);
        p.age < p.life
    });
    let t_now = st.start_time.elapsed().as_secs_f32();
    st.dust.retain_mut(|d| {
        d.age += dt;
        // Gentle 3D vortex turbulence + light upward lift then slow settling
        let swirl_x = (t_now * 3.4 + d.swirl_phase).sin() * 0.35;
        let swirl_y = (t_now * 2.3 + d.swirl_phase * 1.7).cos() * 0.18 - 0.10;
        d.vel[0] = d.vel[0] * 0.955 + swirl_x * dt;
        d.vel[1] = d.vel[1] * 0.955 + swirl_y * dt;
        d.vel[2] *= 0.955;
        d.pos = add3(d.pos, scale3(d.vel, dt));
        d.age < d.life
    });

    let mut jet_verts = Vec::with_capacity(1_800);
    build_air_jet(&mut jet_verts, nozzle_tip, nozzle_dir, cam_right, cam_up, &st.puffs, &st.dust, blow_down, scale);

    let time_s = st.start_time.elapsed().as_secs_f32();
    let edit_f = if st.edit_mode { 1.0 } else { 0.0 };
    let blow_f = if blow_down { 1.0 } else { 0.0 };
    drop(st);

    // ---------------- D3D11 Draw ----------------
    // SAFETY: live swapchain on the game's render thread.
    unsafe {
        let Some(sc) = IDXGISwapChain::from_raw_borrowed(&swapchain) else { return };
        let Ok(back) = sc.GetBuffer::<ID3D11Texture2D>(0) else { return };
        let mut desc = D3D11_TEXTURE2D_DESC::default();
        back.GetDesc(&mut desc);
        let Ok(device) = sc.GetDevice::<ID3D11Device>() else { return };
        let Ok(ctx) = device.GetImmediateContext() else { return };

        let mut guard = RENDERER.lock().unwrap_or_else(|e| e.into_inner());
        let needs_init = match guard.as_ref() {
            Some(Ok(r)) => r.device != device,
            _ => true,
        };
        if needs_init {
            match Renderer::new(&device) {
                Ok(r) => *guard = Some(Ok(r)),
                Err(e) => {
                    log!("air_hose: D3D11 init failed: {e}");
                    *guard = Some(Err(()));
                    return;
                }
            }
        }
        let Some(Ok(r)) = guard.as_mut() else { return };

        let mut rtv: Option<ID3D11RenderTargetView> = None;
        if device.CreateRenderTargetView(&back, None, Some(&mut rtv)).is_err() {
            return;
        }
        let Some(rtv) = rtv else { return };

        r.draw(&ctx, &rtv, (desc.Width, desc.Height), &solid_verts, &jet_verts, (&mvp, &cab_mv), [time_s, edit_f, blow_f, 0.0]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_WARP;
    use windows::Win32::Graphics::Direct3D11::*;
    use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_R8G8B8A8_UNORM;

    #[test]
    fn the_nozzle_looks_at_the_windshield_a_little_to_the_side() {
        let cfg = Config::default();
        let way = nozzle_way(cfg.gun_yaw, cfg.gun_pitch);
        assert!(way[2] < -0.9, "ahead: {way:?}");
        assert!((0.1..0.45).contains(&way[0].abs()), "a little aside: {way:?}");
        assert!((turned(-178.0, -5.0) - 177.0).abs() < 1e-3);
    }

    /// Drawn on Windows' own software device, seen from the driver's eyes (`AIR_HOSE_DUMP`: raw, into that folder).
    #[test]
    fn the_hose_is_drawn() {
        let (w, h) = (1280u32, 720u32);
        // The game's lens: reversed Z, the near greater.
        let lens: M4 = [[1.4, 0.0, 0.0, 0.0], [0.0, 2.49, 0.0, 0.0], [0.0, 0.0, 0.0, 0.05], [0.0, 0.0, -1.0, 0.0]];
        let shoot = |name: &str, solid: &[Vertex], mv: M4| {
            // SAFETY: a device of this test's own.
            let bytes = unsafe {
                let (mut device, mut context) = (None, None);
                D3D11CreateDevice(None, D3D_DRIVER_TYPE_WARP, Default::default(), D3D11_CREATE_DEVICE_FLAG(0), None, D3D11_SDK_VERSION, Some(&mut device), None, Some(&mut context)).unwrap();
                let (device, context): (ID3D11Device, ID3D11DeviceContext) = (device.unwrap(), context.unwrap());
                let texture = |usage, bind: i32, cpu: i32| {
                    let mut made = None;
                    device.CreateTexture2D(&D3D11_TEXTURE2D_DESC { Width: w, Height: h, MipLevels: 1, ArraySize: 1, Format: DXGI_FORMAT_R8G8B8A8_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: usage, BindFlags: bind as u32, CPUAccessFlags: cpu as u32, ..Default::default() }, None, Some(&mut made)).unwrap();
                    made.unwrap()
                };
                let picture: ID3D11Texture2D = texture(D3D11_USAGE_DEFAULT, D3D11_BIND_RENDER_TARGET.0, 0);
                let staging: ID3D11Texture2D = texture(D3D11_USAGE_STAGING, 0, D3D11_CPU_ACCESS_READ.0);
                let mut over = None;
                device.CreateRenderTargetView(&picture, None, Some(&mut over)).unwrap();
                let over = over.unwrap();
                context.ClearRenderTargetView(&over, &[0.55, 0.57, 0.6, 1.0]);
                Renderer::new(&device).unwrap().draw(&context, &over, (w, h), solid, &[], (&mul_m4(&lens, &mv), &mv), [0.0; 4]);
                context.CopyResource(&staging, &picture);
                let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
                context.Map(&staging, 0, D3D11_MAP_READ, 0, Some(&mut mapped)).unwrap();
                let mut bytes = Vec::new();
                for y in 0..h {
                    bytes.extend_from_slice(std::slice::from_raw_parts((mapped.pData as *const u8).add((y * mapped.RowPitch) as usize), w as usize * 4));
                }
                context.Unmap(&staging, 0);
                if let Ok(folder) = std::env::var("AIR_HOSE_DUMP") {
                    std::fs::write(format!("{folder}/{name}.rgba"), &bytes).unwrap();
                }
                assert!(bytes.chunks(4).filter(|p| p[..3] != bytes[..3]).count() > 3_000, "{name}: seen");
                bytes
            };
            bytes
        };
        let look = |name: &str, yaw: f32, pitch: f32| {
            let cfg = Config { gun_yaw: yaw, gun_pitch: pitch, ..Default::default() };
            let fwd = nozzle_way(yaw, pitch);
            let right = norm3(cross3(fwd, [0.0, 1.0, 0.0]));
            let b = Basis { origin: cfg.gun, right, up: norm3(cross3(right, fwd)), fwd, scale: 1.0 };
            let mut solid = Vec::new();
            build_anchor_mount(&mut solid, cfg.base, 1.0, false, false);
            let (fitting, _, _) = build_blow_gun(&mut solid, &b, 0.0);
            build_coiled_hose(&mut solid, cfg.base, fitting, 1.0);
            // The look a little down and to the right.
            let (down, aside) = (30f32.to_radians(), 25f32.to_radians());
            let ry: M4 = [[aside.cos(), 0.0, aside.sin(), 0.0], [0.0, 1.0, 0.0, 0.0], [-aside.sin(), 0.0, aside.cos(), 0.0], [0.0, 0.0, 0.0, 1.0]];
            let rx: M4 = [[1.0, 0.0, 0.0, 0.0], [0.0, down.cos(), -down.sin(), 0.0], [0.0, down.sin(), down.cos(), 0.0], [0.0, 0.0, 0.0, 1.0]];
            let mv = mul_m4(&rx, &ry);
            shoot(name, &solid, mv);
        };
        look("agora", NOZZLE_YAW, 0.0);
        look("antes", -60.0, 85.0);
        // In the hand, as the driver sees it: its back to them, the nozzle on the far side.
        let still: M4 = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]];
        let held = held_way(0.0, 0.0);
        let right = norm3(cross3(held, [0.0, 1.0, 0.0]));
        let b = Basis { origin: [0.16, -0.14, -0.38], right, up: norm3(cross3(right, held)), fwd: held, scale: 1.24 };
        let mut solid = Vec::new();
        let (fitting, _, _) = build_blow_gun(&mut solid, &b, 0.0);
        build_coiled_hose(&mut solid, [-0.5, 0.5, -0.9], fitting, 1.24);
        shoot("na_mao", &solid, still);
        // Whatever is nearer covers what's further, drawn after it too.
        let ball = |solid: &mut Vec<Vertex>, z: f32, colour: [f32; 4]| {
            let b = Basis { origin: [0.0, 0.0, z], right: [1.0, 0.0, 0.0], up: [0.0, 1.0, 0.0], fwd: [0.0, 0.0, 1.0], scale: 1.0 };
            push_ellipsoid(solid, &b, [0.0; 3], [0.1; 3], 8, 12, colour);
        };
        let mut solid = Vec::new();
        ball(&mut solid, -0.5, [0.9, 0.0, 0.0, 0.0]);
        ball(&mut solid, -1.0, [0.0, 0.0, 0.9, 0.0]);
        let bytes = shoot("perto_cobre", &solid, still);
        let middle = &bytes[((h / 2 * w + w / 2) * 4) as usize..][..4];
        assert!(middle[0] > middle[2], "the near one over the far one: {middle:?}");
    }
}
