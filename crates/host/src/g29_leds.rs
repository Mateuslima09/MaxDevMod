//! Logitech G29 (and compatible G27 / G923) RPM shift-indicator LEDs over native Win32 HID.
//!
//! Sends Logitech's 5-LED shift-indicator command (`[0x00, 0xF8, 0x12, mask, 0...]`) directly to the
//! wheel's joystick HID interface (`UsagePage = 0x0001`, `Usage = 0x0004`) with shared read/write access,
//! so it works cleanly alongside Logitech G HUB and ETS2/ATS DirectInput without exclusive grabs.

use std::time::{Duration, Instant};

/// Logitech USB Vendor ID.
#[cfg(windows)]
const LOGITECH_VID: u16 = 0x046D;

/// Supported Logitech racing wheel PIDs with the 5-pair RPM LED bar (`0xF8 0x12` HID command).
#[cfg(windows)]
const SUPPORTED_PIDS: &[u16] = &[
    0xC24F, // G29 Driving Force (PS4 / PC mode)
    0xC260, // G29 Driving Force (PS3 mode)
    0xC266, // G923 TrueForce (PlayStation)
    0xC26E, // G923 TrueForce (Xbox)
    0xC29B, // G27 Racing Wheel
];

/// Minimum interval between HID re-enumeration scans when no wheel is connected.
#[cfg(windows)]
const RESCAN_INTERVAL: Duration = Duration::from_secs(3);

/// Duration of each step in the toggle-on startup sweep (`0x01 -> 0x03 -> 0x07 -> 0x0F -> 0x1F -> 0x00`).
const SWEEP_STEP_MS: u64 = 75;
const SWEEP_MASKS: [u8; 6] = [0x01, 0x03, 0x07, 0x0F, 0x1F, 0x00];

/// Redline shift-flash half-period (ms).
const FLASH_PERIOD_MS: u64 = 90;

/// Computes the 5-bit Logitech RPM LED mask from current engine RPM and redline limit.
///
/// Tuned for diesel truck engines (typical idle ~550-650 RPM, redline ~2200-2500 RPM):
/// - `< 42%` of limit: off (`0x00`)
/// - `42%..54%`: 1 green pair (`0x01`)
/// - `54%..66%`: 2 green pairs (`0x03`)
/// - `66%..76%`: +1 amber pair (`0x07`)
/// - `76%..86%`: +2 amber pairs (`0x0F`)
/// - `86%..93%`: +red pair (`0x1F`)
/// - `>= 93%`: shift-light flash (`0x1F` / `0x00`)
pub(crate) fn rpm_mask(rpm: f32, rpm_limit: f32, elapsed_ms: u64) -> u8 {
    if !rpm.is_finite() || rpm <= 1.0 {
        return 0x00;
    }
    let limit = if rpm_limit.is_finite() && rpm_limit > 100.0 {
        rpm_limit.clamp(1500.0, 6000.0)
    } else {
        2500.0
    };
    let ratio = (rpm / limit).clamp(0.0, 1.5);
    if ratio < 0.42 {
        0x00
    } else if ratio < 0.54 {
        0x01
    } else if ratio < 0.66 {
        0x03
    } else if ratio < 0.76 {
        0x07
    } else if ratio < 0.86 {
        0x0F
    } else if ratio < 0.93 {
        0x1F
    } else if (elapsed_ms / FLASH_PERIOD_MS).is_multiple_of(2) {
        0x1F
    } else {
        0x00
    }
}

/// Computes the startup sweep LED mask at `elapsed_ms` since sweep start, or `None` once finished.
pub(crate) fn sweep_mask(elapsed_ms: u64) -> Option<u8> {
    let idx = (elapsed_ms / SWEEP_STEP_MS) as usize;
    SWEEP_MASKS.get(idx).copied()
}

pub(crate) struct G29Leds {
    started: Instant,
    was_enabled: bool,
    sweep_since: Option<Instant>,
    last_mask: Option<u8>,
    #[cfg(windows)]
    device: Option<HidWheel>,
    #[cfg(windows)]
    last_scan: Option<Instant>,
}

impl G29Leds {
    pub(crate) fn new() -> Self {
        Self {
            started: Instant::now(),
            was_enabled: false,
            sweep_since: None,
            last_mask: None,
            #[cfg(windows)]
            device: None,
            #[cfg(windows)]
            last_scan: None,
        }
    }

    /// Updates the G29 RPM LEDs according to the user setting and live engine telemetry.
    pub(crate) fn update(&mut self, enabled: bool, active: bool, rpm: f32, rpm_limit: f32, now: Instant) {
        if !enabled {
            if self.was_enabled {
                self.was_enabled = false;
                self.sweep_since = None;
                self.turn_off_and_close();
            }
            return;
        }

        if !self.was_enabled {
            self.was_enabled = true;
            // Play a brief LED sweep right when the user flips the switch ON so they get instant feedback.
            self.sweep_since = Some(now);
            self.last_mask = None;
            #[cfg(windows)]
            {
                self.last_scan = None;
            }
        }

        let mask = if let Some(since) = self.sweep_since {
            let ms = now.saturating_duration_since(since).as_millis() as u64;
            if let Some(m) = sweep_mask(ms) {
                m
            } else {
                self.sweep_since = None;
                if active {
                    rpm_mask(rpm, rpm_limit, now.saturating_duration_since(self.started).as_millis() as u64)
                } else {
                    0x00
                }
            }
        } else if active {
            rpm_mask(rpm, rpm_limit, now.saturating_duration_since(self.started).as_millis() as u64)
        } else {
            0x00
        };

        self.apply_mask(mask, now);
    }

    #[cfg(windows)]
    fn apply_mask(&mut self, mask: u8, now: Instant) {
        if self.device.is_none() {
            let should_scan = self.last_scan.is_none_or(|t| now.saturating_duration_since(t) >= RESCAN_INTERVAL);
            if !should_scan {
                return;
            }
            self.last_scan = Some(now);
            self.device = HidWheel::open_first();
            if self.device.is_none() {
                return;
            }
            self.last_mask = None;
        }

        if self.last_mask == Some(mask) {
            return;
        }

        if let Some(wheel) = &self.device {
            if wheel.write_leds(mask) {
                self.last_mask = Some(mask);
            } else {
                crate::log!("[g29] HID write failed; closing wheel handle to retry");
                self.device = None;
                self.last_mask = None;
                self.last_scan = Some(now);
            }
        }
    }

    #[cfg(not(windows))]
    fn apply_mask(&mut self, mask: u8, _now: Instant) {
        self.last_mask = Some(mask);
    }

    #[cfg(windows)]
    fn turn_off_and_close(&mut self) {
        if let Some(wheel) = self.device.take() {
            let _ = wheel.write_leds(0x00);
        }
        self.last_mask = None;
    }

    #[cfg(not(windows))]
    fn turn_off_and_close(&mut self) {
        self.last_mask = None;
    }
}

impl Drop for G29Leds {
    fn drop(&mut self) {
        self.turn_off_and_close();
    }
}

#[cfg(windows)]
mod win_hid {
    use std::ffi::c_void;
    use std::ptr::{null, null_mut};

    use super::{LOGITECH_VID, SUPPORTED_PIDS};

    type Handle = isize;
    const INVALID_HANDLE_VALUE: Handle = -1;

    const GENERIC_READ: u32 = 0x8000_0000;
    const GENERIC_WRITE: u32 = 0x4000_0000;
    const FILE_SHARE_READ: u32 = 0x0000_0001;
    const FILE_SHARE_WRITE: u32 = 0x0000_0002;
    const OPEN_EXISTING: u32 = 3;

    const DIGCF_PRESENT: u32 = 0x0000_0002;
    const DIGCF_DEVICEINTERFACE: u32 = 0x0000_0010;
    const HIDP_STATUS_SUCCESS: i32 = 0x0011_0000;

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct Guid {
        data1: u32,
        data2: u16,
        data3: u16,
        data4: [u8; 8],
    }

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct SpDeviceInterfaceData {
        cb_size: u32,
        interface_class_guid: Guid,
        flags: u32,
        reserved: usize,
    }

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct HiddAttributes {
        size: u32,
        vendor_id: u16,
        product_id: u16,
        version_number: u16,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct HidpCaps {
        usage: u16,
        usage_page: u16,
        input_report_byte_length: u16,
        output_report_byte_length: u16,
        feature_report_byte_length: u16,
        reserved: [u16; 17],
        number_link_collection_nodes: u16,
        number_input_button_caps: u16,
        number_input_value_caps: u16,
        number_input_data_indices: u16,
        number_output_button_caps: u16,
        number_output_value_caps: u16,
        number_output_data_indices: u16,
        number_feature_button_caps: u16,
        number_feature_value_caps: u16,
        number_feature_data_indices: u16,
    }

    impl Default for HidpCaps {
        fn default() -> Self {
            // SAFETY: all-zero is a valid representation for plain integer fields.
            unsafe { std::mem::zeroed() }
        }
    }

    #[link(name = "hid")]
    unsafe extern "system" {
        fn HidD_GetHidGuid(hid_guid: *mut Guid);
        fn HidD_GetAttributes(hid_device: Handle, attributes: *mut HiddAttributes) -> u8;
        fn HidD_GetPreparsedData(hid_device: Handle, preparsed_data: *mut *mut c_void) -> u8;
        fn HidD_FreePreparsedData(preparsed_data: *mut c_void) -> u8;
        fn HidP_GetCaps(preparsed_data: *mut c_void, capabilities: *mut HidpCaps) -> i32;
    }

    #[link(name = "setupapi")]
    unsafe extern "system" {
        fn SetupDiGetClassDevsW(
            class_guid: *const Guid,
            enumerator: *const u16,
            hwnd_parent: Handle,
            flags: u32,
        ) -> Handle;
        fn SetupDiEnumDeviceInterfaces(
            device_info_set: Handle,
            device_info_data: *mut c_void,
            interface_class_guid: *const Guid,
            member_index: u32,
            device_interface_data: *mut SpDeviceInterfaceData,
        ) -> i32;
        fn SetupDiGetDeviceInterfaceDetailW(
            device_info_set: Handle,
            device_interface_data: *mut SpDeviceInterfaceData,
            device_interface_detail_data: *mut c_void,
            device_interface_detail_data_size: u32,
            required_size: *mut u32,
            device_info_data: *mut c_void,
        ) -> i32;
        fn SetupDiDestroyDeviceInfoList(device_info_set: Handle) -> i32;
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn CreateFileW(
            file_name: *const u16,
            desired_access: u32,
            share_mode: u32,
            security_attributes: *const c_void,
            creation_disposition: u32,
            flags_and_attributes: u32,
            template_file: Handle,
        ) -> Handle;
        fn WriteFile(
            file: Handle,
            buffer: *const u8,
            number_of_bytes_to_write: u32,
            number_of_bytes_written: *mut u32,
            overlapped: *mut c_void,
        ) -> i32;
        fn CloseHandle(object: Handle) -> i32;
    }

    pub(super) struct HidWheel {
        handle: Handle,
        out_len: usize,
    }

    impl HidWheel {
        pub(super) fn open_first() -> Option<Self> {
            // SAFETY: Win32 SetupAPI + HID enumeration following standard MS docs; all handles are freed.
            unsafe {
                let mut guid = Guid::default();
                HidD_GetHidGuid(&mut guid);
                let dev_info = SetupDiGetClassDevsW(
                    &guid,
                    null(),
                    0,
                    DIGCF_PRESENT | DIGCF_DEVICEINTERFACE,
                );
                if dev_info == INVALID_HANDLE_VALUE || dev_info == 0 {
                    return None;
                }

                let mut found = None;
                let mut index = 0u32;
                loop {
                    let mut iface = SpDeviceInterfaceData {
                        cb_size: std::mem::size_of::<SpDeviceInterfaceData>() as u32,
                        ..Default::default()
                    };
                    if SetupDiEnumDeviceInterfaces(dev_info, null_mut(), &guid, index, &mut iface) == 0 {
                        break;
                    }
                    index += 1;

                    let mut required = 0u32;
                    let _ = SetupDiGetDeviceInterfaceDetailW(
                        dev_info,
                        &mut iface,
                        null_mut(),
                        0,
                        &mut required,
                        null_mut(),
                    );
                    if required < 8 || required > 4096 {
                        continue;
                    }

                    let mut detail_buf = vec![0u8; required as usize];
                    // `SP_DEVICE_INTERFACE_DETAIL_DATA_W.cbSize` is 8 on x86_64 (u32 + WCHAR[1] padded) or 6 on x86.
                    let cb_size: u32 = if cfg!(target_pointer_width = "64") { 8 } else { 6 };
                    detail_buf[..4].copy_from_slice(&cb_size.to_ne_bytes());
                    if SetupDiGetDeviceInterfaceDetailW(
                        dev_info,
                        &mut iface,
                        detail_buf.as_mut_ptr().cast(),
                        required,
                        null_mut(),
                        null_mut(),
                    ) == 0
                    {
                        continue;
                    }

                    // DevicePath (NUL-terminated UTF-16) starts at byte offset 4.
                    let path_u16: Vec<u16> = detail_buf[4..]
                        .chunks_exact(2)
                        .map(|c| u16::from_ne_bytes([c[0], c[1]]))
                        .collect();
                    if path_u16.is_empty() {
                        continue;
                    }

                    let handle = CreateFileW(
                        path_u16.as_ptr(),
                        GENERIC_READ | GENERIC_WRITE,
                        FILE_SHARE_READ | FILE_SHARE_WRITE,
                        null(),
                        OPEN_EXISTING,
                        0,
                        0,
                    );
                    if handle == INVALID_HANDLE_VALUE || handle == 0 {
                        continue;
                    }

                    let mut attrs = HiddAttributes {
                        size: std::mem::size_of::<HiddAttributes>() as u32,
                        ..Default::default()
                    };
                    let ok_attrs = HidD_GetAttributes(handle, &mut attrs) != 0;
                    if !ok_attrs
                        || attrs.vendor_id != LOGITECH_VID
                        || !SUPPORTED_PIDS.contains(&attrs.product_id)
                    {
                        CloseHandle(handle);
                        continue;
                    }

                    let mut preparsed = null_mut();
                    let mut caps = HidpCaps::default();
                    let ok_caps = HidD_GetPreparsedData(handle, &mut preparsed) != 0 && {
                        let status = HidP_GetCaps(preparsed, &mut caps);
                        HidD_FreePreparsedData(preparsed);
                        status == HIDP_STATUS_SUCCESS
                    };

                    // Target the main wheel joystick HID interface (Generic Desktop / Joystick),
                    // skipping auxiliary vendor collections whose output reports are incompatible.
                    if ok_caps
                        && caps.usage_page == 0x0001
                        && caps.usage == 0x0004
                        && (8..=64).contains(&caps.output_report_byte_length)
                    {
                        crate::log!(
                            "[g29] connected Logitech wheel PID={:#06x} (out={} bytes)",
                            attrs.product_id,
                            caps.output_report_byte_length
                        );
                        found = Some(Self {
                            handle,
                            out_len: caps.output_report_byte_length as usize,
                        });
                        break;
                    }

                    CloseHandle(handle);
                }

                SetupDiDestroyDeviceInfoList(dev_info);
                found
            }
        }

        pub(super) fn write_leds(&self, mask: u8) -> bool {
            let mut report = vec![0u8; self.out_len];
            report[0] = 0x00; // Report ID
            report[1] = 0xF8; // Logitech extended command
            report[2] = 0x12; // Set RPM LEDs
            report[3] = mask & 0x1F;
            let mut written = 0u32;
            // SAFETY: valid open HID handle and owned buffer of `self.out_len` bytes.
            let ok = unsafe {
                WriteFile(
                    self.handle,
                    report.as_ptr(),
                    report.len() as u32,
                    &mut written,
                    null_mut(),
                ) != 0
            };
            ok && written as usize == report.len()
        }
    }

    impl Drop for HidWheel {
        fn drop(&mut self) {
            if self.handle != 0 && self.handle != INVALID_HANDLE_VALUE {
                // SAFETY: owned handle opened in `open_first`.
                unsafe {
                    CloseHandle(self.handle);
                }
                self.handle = INVALID_HANDLE_VALUE;
            }
        }
    }
}

#[cfg(windows)]
use win_hid::HidWheel;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rpm_mask_steps_across_diesel_bands_and_flashes_at_redline() {
        let limit = 2500.0;
        assert_eq!(rpm_mask(0.0, limit, 0), 0x00);
        assert_eq!(rpm_mask(600.0, limit, 0), 0x00);
        assert_eq!(rpm_mask(1000.0, limit, 0), 0x00); // 40%
        assert_eq!(rpm_mask(1150.0, limit, 0), 0x01); // 46% -> green 1
        assert_eq!(rpm_mask(1500.0, limit, 0), 0x03); // 60% -> green 1+2
        assert_eq!(rpm_mask(1750.0, limit, 0), 0x07); // 70% -> +amber 1
        assert_eq!(rpm_mask(2000.0, limit, 0), 0x0F); // 80% -> +amber 2
        assert_eq!(rpm_mask(2225.0, limit, 0), 0x1F); // 89% -> +red
        // Shift flash >= 93% (2325+ RPM) alternates on/off every FLASH_PERIOD_MS.
        assert_eq!(rpm_mask(2400.0, limit, 0), 0x1F);
        assert_eq!(rpm_mask(2400.0, limit, FLASH_PERIOD_MS), 0x00);
        assert_eq!(rpm_mask(2400.0, limit, FLASH_PERIOD_MS * 2), 0x1F);
    }

    #[test]
    fn rpm_mask_handles_invalid_and_fallback_limits() {
        assert_eq!(rpm_mask(f32::NAN, 2500.0, 0), 0x00);
        assert_eq!(rpm_mask(-50.0, 2500.0, 0), 0x00);
        // Zero limit falls back to 2500 RPM.
        assert_eq!(rpm_mask(2000.0, 0.0, 0), 0x0F);
    }

    #[test]
    fn startup_sweep_walks_all_five_led_pairs_then_finishes() {
        assert_eq!(sweep_mask(0), Some(0x01));
        assert_eq!(sweep_mask(SWEEP_STEP_MS), Some(0x03));
        assert_eq!(sweep_mask(SWEEP_STEP_MS * 2), Some(0x07));
        assert_eq!(sweep_mask(SWEEP_STEP_MS * 3), Some(0x0F));
        assert_eq!(sweep_mask(SWEEP_STEP_MS * 4), Some(0x1F));
        assert_eq!(sweep_mask(SWEEP_STEP_MS * 5), Some(0x00));
        assert_eq!(sweep_mask(SWEEP_STEP_MS * 6), None);
    }
}
