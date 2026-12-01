//! Controllers' buttons for the keybinds (owner 2026-12-01: "configurar uma tecla do volante, ou de um controle do
//! Xbox, ou do PlayStation"): a steering wheel's, a gamepad's, any game controller's.
//!
//! Each keybind may have a controller's button besides its key ([`PadButton`]), carried by the bridge as two numbers
//! ([`PadButton::value`], [`PadButton::device`]). Both the plugin (in the game, every frame) and the Launcher (to
//! catch the button the player presses for a keybind) read the controllers the same way, through a [`Pads`] poller:
//!
//! - **DirectInput** for wheels, joysticks and gamepads (PlayStation's, and most others): every attached game
//!   controller, read in our own data format (128 buttons, 4 hats), nonexclusive and in the background, so the game
//!   reads them as ever. A button is its number in the device (as Windows' "Game Controllers" panel shows it, from
//!   1), a hat direction its hat and direction; the device is its product (vendor and product ids), so the same model
//!   is the same device whichever USB port it's on.
//! - **XInput** for Xbox controllers (and pads Steam or DS4Windows make look like one): their buttons and triggers.
//!   An Xbox controller shows in DirectInput too, but the game reads it through XInput: a press seen on both is
//!   taken as XInput's ([`Pads::wait_press`]).

use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Buttons read on a DirectInput device (`DIJOYSTATE2` has 128), and hats.
pub const DI_BUTTONS: usize = 128;
pub const DI_HATS: usize = 4;

/// The device of every XInput (Xbox) controller: any of them, whichever player number Windows gave it.
pub const XINPUT_DEVICE: u32 = 0;

/// XInput's buttons by their bit in `XINPUT_GAMEPAD::wButtons`, then the triggers (16 left, 17 right), with their
/// names on an Xbox controller.
pub const XINPUT_NAMES: [&str; 18] = [
    "Direcional ↑",
    "Direcional ↓",
    "Direcional ←",
    "Direcional →",
    "Start / Menu",
    "Back / View",
    "L3 (analógico esq.)",
    "R3 (analógico dir.)",
    "LB",
    "RB",
    "Guide",
    "?",
    "A",
    "B",
    "X",
    "Y",
    "LT",
    "RT",
];
/// How far a trigger goes down to count as pressed (of 255).
const TRIGGER_PRESSED: u8 = 100;

/// Hat directions as bits (up, right, down, left).
pub const HAT_UP: u8 = 1;
pub const HAT_RIGHT: u8 = 2;
pub const HAT_DOWN: u8 = 4;
pub const HAT_LEFT: u8 = 8;

/// A controller's button bound to a keybind.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PadButton {
    /// A DirectInput device's button (`0..DI_BUTTONS`, Windows' button 1 is 0), on the device of that product.
    Button { device: u32, index: u8 },
    /// A DirectInput device's hat (`0..DI_HATS`) pushed one way (one of the `HAT_*` bits).
    Hat { device: u32, hat: u8, direction: u8 },
    /// An XInput controller's button ([`XINPUT_NAMES`]' index), on any of them.
    XInput { index: u8 },
}

const KIND_BUTTON: u32 = 1;
const KIND_HAT: u32 = 2;
const KIND_XINPUT: u32 = 3;

impl PadButton {
    /// The button as the bridge and the settings carry it, with [`Self::device`] (0: none).
    pub fn value(self) -> u32 {
        match self {
            Self::Button { index, .. } => (KIND_BUTTON << 24) | u32::from(index),
            Self::Hat { hat, direction, .. } => (KIND_HAT << 24) | (u32::from(hat) << 8) | u32::from(direction & 0xf),
            Self::XInput { index } => (KIND_XINPUT << 24) | u32::from(index),
        }
    }

    /// The device it's on: a DirectInput product ([`device_of_product`]), or [`XINPUT_DEVICE`].
    pub fn device(self) -> u32 {
        match self {
            Self::Button { device, .. } | Self::Hat { device, .. } => device,
            Self::XInput { .. } => XINPUT_DEVICE,
        }
    }

    /// The button from [`Self::value`] and [`Self::device`] (`None`: none, or not a button).
    pub fn of(value: u32, device: u32) -> Option<Self> {
        let low = (value & 0xff) as u8;
        match value >> 24 {
            KIND_BUTTON if usize::from(low) < DI_BUTTONS => Some(Self::Button { device, index: low }),
            KIND_HAT => {
                let hat = ((value >> 8) & 0xff) as u8;
                let direction = low & 0xf;
                (usize::from(hat) < DI_HATS && direction.count_ones() == 1).then_some(Self::Hat {
                    device,
                    hat,
                    direction,
                })
            }
            KIND_XINPUT if usize::from(low) < XINPUT_NAMES.len() => Some(Self::XInput { index: low }),
            _ => None,
        }
    }

    /// Whether it's down in `state`.
    pub fn down_in(self, state: &PadState) -> bool {
        match self {
            Self::Button { device, index } => state
                .dinput
                .iter()
                .any(|d| d.device == device && d.buttons[usize::from(index) / 64] & (1 << (index % 64)) != 0),
            Self::Hat { device, hat, direction } => state
                .dinput
                .iter()
                .any(|d| d.device == device && hat_directions(d.hats[usize::from(hat)]) & direction != 0),
            Self::XInput { index } => state.xinput.iter().flatten().any(|&buttons| buttons & (1 << index) != 0),
        }
    }

    /// Its name for the player: "Botão 5", "Direcional ↑", "A", "Quadrado"..., without the device's.
    pub fn name(self) -> String {
        match self {
            Self::Button { device, index } => playstation_name(device, index)
                .map(str::to_owned)
                .unwrap_or_else(|| format!("Botão {}", u32::from(index) + 1)),
            Self::Hat { hat, direction, .. } => {
                let arrow = match direction {
                    HAT_UP => "↑",
                    HAT_RIGHT => "→",
                    HAT_DOWN => "↓",
                    _ => "←",
                };
                if hat == 0 { format!("Direcional {arrow}") } else { format!("Direcional {} {arrow}", hat + 1) }
            }
            Self::XInput { index } => XINPUT_NAMES[usize::from(index)].to_owned(),
        }
    }
}

/// A DirectInput device's product GUID's first part (its vendor and product ids, `MAKELONG(vid, pid)`): the device
/// as a binding names it. Never 0 ([`XINPUT_DEVICE`]): a product of 0 is taken as 1.
pub fn device_of_product(data1: u32) -> u32 {
    data1.max(1)
}

/// Sony's PlayStation controllers' buttons by their DirectInput number (DualShock 4 and DualSense, without Steam or
/// DS4Windows in between).
fn playstation_name(device: u32, index: u8) -> Option<&'static str> {
    const SONY: u32 = 0x054c;
    const PADS: [u32; 5] = [0x05c4, 0x09cc, 0x0ba0, 0x0ce6, 0x0df2];
    if device & 0xffff != SONY || !PADS.contains(&(device >> 16)) {
        return None;
    }
    const NAMES: [&str; 14] = [
        "Quadrado",
        "X (Cruz)",
        "Círculo",
        "Triângulo",
        "L1",
        "R1",
        "L2",
        "R2",
        "Share / Create",
        "Options",
        "L3",
        "R3",
        "PS",
        "Touchpad",
    ];
    NAMES.get(usize::from(index)).copied()
}

/// The directions (`HAT_*` bits) a DirectInput hat's value points (hundredths of a degree clockwise from up; centred
/// is `0xFFFF` in its low word): diagonals are both of theirs.
pub fn hat_directions(value: u32) -> u8 {
    if value & 0xffff == 0xffff || value >= 36_000 {
        return 0;
    }
    let mut bits = 0;
    if value <= 6_750 || value >= 29_250 {
        bits |= HAT_UP;
    }
    if (2_250..=15_750).contains(&value) {
        bits |= HAT_RIGHT;
    }
    if (11_250..=24_750).contains(&value) {
        bits |= HAT_DOWN;
    }
    if (20_250..=33_750).contains(&value) {
        bits |= HAT_LEFT;
    }
    bits
}

/// One DirectInput controller as last read.
#[derive(Clone, Debug, PartialEq)]
pub struct DiPad {
    /// Its product ([`device_of_product`]).
    pub device: u32,
    /// Its name as Windows gives it ("Logitech G29 Driving Force Racing Wheel USB").
    pub name: String,
    /// Each button's bit, down or not (`DI_BUTTONS` of them).
    pub buttons: [u64; 2],
    /// Each hat's value (DirectInput's: see [`hat_directions`]).
    pub hats: [u32; DI_HATS],
}

/// Every controller as last read.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PadState {
    pub dinput: Vec<DiPad>,
    /// Each XInput player's buttons (bits as [`XINPUT_NAMES`]), `None` while not connected.
    pub xinput: [Option<u32>; 4],
}

impl PadState {
    /// Every button down now.
    pub fn down(&self) -> Vec<PadButton> {
        let mut down = Vec::new();
        for (_, buttons) in self.xinput.iter().enumerate().filter_map(|(i, b)| b.map(|b| (i, b))) {
            down.extend(
                (0..XINPUT_NAMES.len() as u8)
                    .filter(|i| buttons & (1 << i) != 0)
                    .map(|index| PadButton::XInput { index }),
            );
        }
        for pad in &self.dinput {
            for index in 0..DI_BUTTONS as u8 {
                if pad.buttons[usize::from(index) / 64] & (1 << (index % 64)) != 0 {
                    down.push(PadButton::Button { device: pad.device, index });
                }
            }
            for (hat, &value) in pad.hats.iter().enumerate() {
                let directions = hat_directions(value);
                for direction in [HAT_UP, HAT_RIGHT, HAT_DOWN, HAT_LEFT] {
                    if directions & direction != 0 {
                        down.push(PadButton::Hat { device: pad.device, hat: hat as u8, direction });
                    }
                }
            }
        }
        down
    }

    /// A DirectInput device's name, if it's connected (XInput's: "Controle Xbox").
    pub fn device_name(&self, device: u32) -> Option<String> {
        if device == XINPUT_DEVICE {
            return self.xinput.iter().any(Option::is_some).then(|| "Controle Xbox".to_owned());
        }
        self.dinput.iter().find(|pad| pad.device == device).map(|pad| pad.name.clone())
    }
}

/// `XInputGetState` (the plugin gives the game's own, unhooked: its hook hides bound buttons from the game).
pub type XInputGetStateFn = unsafe extern "system" fn(u32, *mut c_void) -> u32;

thread_local! {
    static POLLER_THREAD: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Whether this is a [`Pads`] poller's thread: the plugin's DirectInput hooks leave its reads alone.
pub fn on_poller_thread() -> bool {
    POLLER_THREAD.with(std::cell::Cell::get)
}

/// Every controller read on a thread of its own, often (`PERIOD`), its state kept for [`Pads::state`].
pub struct Pads {
    state: Arc<Mutex<PadState>>,
    stop: Arc<AtomicBool>,
    thread: Mutex<Option<std::thread::JoinHandle<()>>>,
}

/// How often the controllers are read: a short press (a tap of a wheel's button is ~50 ms) is never missed.
const PERIOD: Duration = Duration::from_millis(8);
/// How often the attached controllers are looked for again (one plugged in, one gone).
const LOOK_AGAIN: Duration = Duration::from_secs(3);

impl Pads {
    /// Starts reading. `xinput`: the `XInputGetState` to call, else Windows' own (`xinput1_4.dll`, else 1_3, else
    /// 9_1_0).
    pub fn start(xinput: Option<XInputGetStateFn>) -> Self {
        let state = Arc::new(Mutex::new(PadState::default()));
        let stop = Arc::new(AtomicBool::new(false));
        let (thread_state, thread_stop) = (state.clone(), stop.clone());
        let started = std::thread::Builder::new().name("maxdev-pads".into()).spawn(move || {
            POLLER_THREAD.with(|on| on.set(true));
            let xinput = xinput.or_else(windows_xinput);
            let mut dinput = os::DirectInput::new();
            let mut looked = None::<Instant>;
            while !thread_stop.load(Ordering::Acquire) {
                if let Some(dinput) = dinput.as_mut()
                    && looked.is_none_or(|at| at.elapsed() >= LOOK_AGAIN)
                {
                    dinput.look_for_devices();
                    looked = Some(Instant::now());
                }
                let read = PadState {
                    dinput: dinput.as_mut().map(os::DirectInput::read).unwrap_or_default(),
                    xinput: xinput.map(read_xinput).unwrap_or_default(),
                };
                *thread_state.lock().unwrap_or_else(|e| e.into_inner()) = read;
                std::thread::sleep(PERIOD);
            }
        });
        if started.is_err() {
            stop.store(true, Ordering::Release);
        }
        Self { state, stop, thread: Mutex::new(started.ok()) }
    }

    /// Stops reading, and waits for the poller's thread to end (the plugin, before the game unloads it).
    pub fn stop(&self) {
        self.stop.store(true, Ordering::Release);
        if let Some(thread) = self.thread.lock().unwrap_or_else(|e| e.into_inner()).take() {
            let _ = thread.join();
        }
    }

    /// Every controller as last read.
    pub fn state(&self) -> PadState {
        self.state.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// Waits for the player to press a controller's button (one not already down as it starts), for `wait` at most,
    /// or until `cancel`: that button. Pressed on an Xbox controller it shows on both XInput and DirectInput at once:
    /// XInput's is taken.
    pub fn wait_press(&self, wait: Duration, cancel: &AtomicBool) -> Option<PadButton> {
        let started = Instant::now();
        let mut before = self.state().down();
        while started.elapsed() < wait && !cancel.load(Ordering::Acquire) {
            std::thread::sleep(PERIOD);
            let now = self.state().down();
            let new: Vec<PadButton> = now.iter().copied().filter(|b| !before.contains(b)).collect();
            if !new.is_empty() {
                // An instant more for the same press to reach the other API.
                std::thread::sleep(PERIOD * 4);
                let state = self.state();
                if let Some(xinput) =
                    state.down().into_iter().find(|b| matches!(b, PadButton::XInput { .. }) && !before.contains(b))
                {
                    return Some(xinput);
                }
                return new.into_iter().next();
            }
            before = now;
        }
        None
    }
}

impl Drop for Pads {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
    }
}

/// `XINPUT_STATE`: the packet number, then `XINPUT_GAMEPAD`.
#[repr(C)]
#[derive(Default)]
struct XInputState {
    packet: u32,
    buttons: u16,
    left_trigger: u8,
    right_trigger: u8,
    thumbs: [i16; 4],
}

fn read_xinput(get_state: XInputGetStateFn) -> [Option<u32>; 4] {
    std::array::from_fn(|player| {
        let mut state = XInputState::default();
        // SAFETY: `XInputGetState` fills an `XINPUT_STATE` (laid out as `XInputState`) for a player from 0 to 3.
        let result = unsafe { get_state(player as u32, &mut state as *mut XInputState as *mut c_void) };
        (result == 0).then(|| {
            u32::from(state.buttons)
                | (u32::from(state.left_trigger >= TRIGGER_PRESSED) << 16)
                | (u32::from(state.right_trigger >= TRIGGER_PRESSED) << 17)
        })
    })
}

fn windows_xinput() -> Option<XInputGetStateFn> {
    use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
    use windows::core::{s, w};
    // SAFETY: loading a system DLL and looking up an export of the signature `XInputGetStateFn` describes.
    unsafe {
        let module = [w!("xinput1_4.dll"), w!("xinput1_3.dll"), w!("xinput9_1_0.dll")]
            .into_iter()
            .find_map(|name| LoadLibraryW(name).ok())?;
        let found = GetProcAddress(module, s!("XInputGetState"))?;
        Some(std::mem::transmute::<unsafe extern "system" fn() -> isize, XInputGetStateFn>(found))
    }
}

mod os {
    use std::ffi::c_void;

    use windows::Win32::Devices::HumanInterfaceDevice::{
        DI8DEVCLASS_GAMECTRL, DIDATAFORMAT, DIDEVICEINSTANCEW, DIDF_ABSAXIS, DIDFT_ANYINSTANCE, DIDFT_BUTTON,
        DIDFT_POV, DIEDFL_ATTACHEDONLY, DIOBJECTDATAFORMAT, DIRECTINPUT_VERSION, DirectInput8Create, GUID_POV,
        IDirectInput8W, IDirectInputDevice8W,
    };
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::core::{BOOL, GUID, Interface};

    use super::{DI_BUTTONS, DI_HATS, DiPad, device_of_product};

    /// `DIDFT_OPTIONAL` (not in the `windows` crate): the format's object may be missing on the device.
    const DIDFT_OPTIONAL: u32 = 0x8000_0000;

    /// Our data format: the hats first (4 bytes each), then a byte per button.
    #[repr(C)]
    struct Report {
        hats: [u32; DI_HATS],
        buttons: [u8; DI_BUTTONS],
    }

    struct Device {
        instance: GUID,
        device: IDirectInputDevice8W,
        pad: DiPad,
    }

    pub struct DirectInput {
        input: IDirectInput8W,
        devices: Vec<Device>,
        objects: Box<[DIOBJECTDATAFORMAT; DI_HATS + DI_BUTTONS]>,
    }

    // SAFETY: the DirectInput objects are made and used on the poller's thread alone.
    unsafe impl Send for DirectInput {}

    const DIENUM_CONTINUE: BOOL = BOOL(1);

    impl DirectInput {
        pub fn new() -> Option<Self> {
            // SAFETY: DirectInput made for this module (the exe's handle is valid for its whole life).
            unsafe {
                let instance = GetModuleHandleW(None).ok()?;
                let mut input: Option<IDirectInput8W> = None;
                DirectInput8Create(
                    instance.into(),
                    DIRECTINPUT_VERSION,
                    &IDirectInput8W::IID,
                    &mut input as *mut _ as _,
                    None,
                )
                .ok()?;
                let objects = Box::new(std::array::from_fn(|i| {
                    if i < DI_HATS {
                        DIOBJECTDATAFORMAT {
                            pguid: &GUID_POV,
                            dwOfs: (i * 4) as u32,
                            dwType: DIDFT_POV | DIDFT_OPTIONAL | DIDFT_ANYINSTANCE,
                            dwFlags: 0,
                        }
                    } else {
                        DIOBJECTDATAFORMAT {
                            pguid: std::ptr::null(),
                            dwOfs: (DI_HATS * 4 + (i - DI_HATS)) as u32,
                            dwType: DIDFT_BUTTON | DIDFT_OPTIONAL | DIDFT_ANYINSTANCE,
                            dwFlags: 0,
                        }
                    }
                }));
                Some(Self { input: input?, devices: Vec::new(), objects })
            }
        }

        /// The attached game controllers looked for: new ones opened, gone ones dropped.
        pub fn look_for_devices(&mut self) {
            unsafe extern "system" fn each(instance: *mut DIDEVICEINSTANCEW, found: *mut c_void) -> BOOL {
                // SAFETY: DirectInput passes a valid instance, and `found` is the `Vec` given to `EnumDevices`.
                unsafe {
                    let found = &mut *(found as *mut Vec<(GUID, GUID, String)>);
                    let instance = &*instance;
                    let name = &instance.tszProductName;
                    let length = name.iter().position(|&c| c == 0).unwrap_or(name.len());
                    found.push((
                        instance.guidInstance,
                        instance.guidProduct,
                        String::from_utf16_lossy(&name[..length]),
                    ));
                }
                DIENUM_CONTINUE
            }
            let mut found: Vec<(GUID, GUID, String)> = Vec::new();
            // SAFETY: `each` matches the callback's signature and gets `found` for as long as the call lasts.
            let listed = unsafe {
                self.input.EnumDevices(
                    DI8DEVCLASS_GAMECTRL,
                    Some(each),
                    &mut found as *mut _ as *mut c_void,
                    DIEDFL_ATTACHEDONLY,
                )
            };
            if listed.is_err() {
                return;
            }
            self.devices.retain(|d| found.iter().any(|(instance, ..)| *instance == d.instance));
            for (instance, product, name) in found {
                if self.devices.iter().any(|d| d.instance == instance) {
                    continue;
                }
                if let Some(device) = self.open(&instance) {
                    self.devices.push(Device {
                        instance,
                        device,
                        pad: DiPad {
                            device: device_of_product(product.data1),
                            name,
                            buttons: [0; 2],
                            hats: [u32::MAX; DI_HATS],
                        },
                    });
                }
            }
        }

        fn open(&mut self, instance: &GUID) -> Option<IDirectInputDevice8W> {
            // SAFETY: a device made from DirectInput's own instance GUID, given our format (`objects` lives as long
            // as `self`; DirectInput copies the format anyway). No cooperative level is set: a nonexclusive,
            // background device, as the default is.
            unsafe {
                let mut device: Option<IDirectInputDevice8W> = None;
                self.input.CreateDevice(instance, &mut device, None).ok()?;
                let device = device?;
                let mut format = DIDATAFORMAT {
                    dwSize: size_of::<DIDATAFORMAT>() as u32,
                    dwObjSize: size_of::<DIOBJECTDATAFORMAT>() as u32,
                    dwFlags: DIDF_ABSAXIS,
                    dwDataSize: size_of::<Report>() as u32,
                    dwNumObjs: self.objects.len() as u32,
                    rgodf: self.objects.as_mut_ptr(),
                };
                device.SetDataFormat(&mut format).ok()?;
                let _ = device.Acquire();
                Some(device)
            }
        }

        /// Every device read (one that can't be, as all up).
        pub fn read(&mut self) -> Vec<DiPad> {
            for d in &mut self.devices {
                let mut report = Report { hats: [u32::MAX; DI_HATS], buttons: [0; DI_BUTTONS] };
                // SAFETY: the device's state in our format is `Report`'s size.
                let read = unsafe {
                    let _ = d.device.Poll();
                    d.device
                        .GetDeviceState(size_of::<Report>() as u32, &mut report as *mut Report as *mut c_void)
                        .or_else(|_| {
                            d.device.Acquire()?;
                            let _ = d.device.Poll();
                            d.device
                                .GetDeviceState(size_of::<Report>() as u32, &mut report as *mut Report as *mut c_void)
                        })
                };
                if read.is_ok() {
                    d.pad.hats = report.hats;
                    d.pad.buttons = [0; 2];
                    for (i, &b) in report.buttons.iter().enumerate() {
                        if b & 0x80 != 0 {
                            d.pad.buttons[i / 64] |= 1 << (i % 64);
                        }
                    }
                } else {
                    d.pad.hats = [u32::MAX; DI_HATS];
                    d.pad.buttons = [0; 2];
                }
            }
            self.devices.iter().map(|d| d.pad.clone()).collect()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_button_goes_through_the_bridge_and_back() {
        for button in [
            PadButton::Button { device: 0x0c24_046d, index: 0 },
            PadButton::Button { device: 7, index: 127 },
            PadButton::Hat { device: 0x0c24_046d, hat: 0, direction: HAT_LEFT },
            PadButton::Hat { device: 3, hat: 3, direction: HAT_UP },
            PadButton::XInput { index: 12 },
            PadButton::XInput { index: 17 },
        ] {
            assert_eq!(PadButton::of(button.value(), button.device()), Some(button));
        }
        assert_eq!(PadButton::of(0, 0), None);
        assert_eq!(PadButton::of((2 << 24) | 3, 1), None, "a hat with two directions");
    }

    #[test]
    fn a_hat_points_its_way_and_both_on_a_diagonal() {
        assert_eq!(hat_directions(0xffff_ffff), 0);
        assert_eq!(hat_directions(0), HAT_UP);
        assert_eq!(hat_directions(9_000), HAT_RIGHT);
        assert_eq!(hat_directions(18_000), HAT_DOWN);
        assert_eq!(hat_directions(27_000), HAT_LEFT);
        assert_eq!(hat_directions(4_500), HAT_UP | HAT_RIGHT);
    }

    #[test]
    fn a_button_is_down_on_its_own_device_only() {
        let state = PadState {
            dinput: vec![DiPad {
                device: 5,
                name: "Volante".into(),
                buttons: [1 << 4, 0],
                hats: [9_000, 0xffff, 0xffff, 0xffff],
            }],
            xinput: [None, Some(1 << 12), None, None],
        };
        assert!(PadButton::Button { device: 5, index: 4 }.down_in(&state));
        assert!(!PadButton::Button { device: 6, index: 4 }.down_in(&state));
        assert!(PadButton::Hat { device: 5, hat: 0, direction: HAT_RIGHT }.down_in(&state));
        assert!(PadButton::XInput { index: 12 }.down_in(&state));
        assert_eq!(PadButton::XInput { index: 12 }.name(), "A");
        assert_eq!(PadButton::Button { device: 5, index: 4 }.name(), "Botão 5");
        assert_eq!(PadButton::Button { device: (0x09cc << 16) | 0x054c, index: 0 }.name(), "Quadrado");
    }
}
