//! The game first: WebView2's processes (Chromium's) drawing the cab, the phone and the music pages take the
//! graphics card and the processor only when the game doesn't need them.
//!
//! On a laptop's GPU the game is at its limit (owner 2026-11-01: an RTX 2050 at 99%), its frames each just
//! inside the screen's 16.7 ms: any frame of Chromium's drawn in the middle of one (the phone sliding, a video
//! in YouTube Music, a page scrolled) pushes it past, the screen shows the frame before twice, and the game
//! stutters (owner 2026-12-01: "micro travadinhas, principalmente quando eu tô usando o telefone"). Windows'
//! GPU scheduler runs a process's work by its class ([`D3DKMTSetProcessSchedulingPriorityClass`]): Chromium's
//! below normal, the game's waits for none of it. Chromium also may raise its GPU process to a high
//! processor class (`GpuProcessHighPriorityWin`, turned off in webview.rs too): back to normal here.
//!
//! The host's own process is left as it is: it writes the textures the game reads (under their keyed mutex),
//! and the game's copy waits on the GPU for that write; slowed, the game would wait for it (a priority
//! inversion). Only Chromium's work is put behind.
//!
//! The sound is the exception: a picture a moment late isn't noticed, a gap in the music is (owner 2026-12-30, a
//! friend streaming as they played: the sound of a video dropping and coming back, its picture going on). The
//! processes that make it (Chromium's audio service and the players' pages) come a step before the ordinary ones on
//! the processor, and Windows doesn't slow them for being out of sight ([`BehindTheGame::sound_first`]). Their work on
//! the graphics card stays behind the game's.
//!
//! `D3DKMTSetProcessSchedulingPriorityClass` is gdi32's, looked up by name (it's in no import library the
//! `windows` crate links); lowering a class takes no privilege.

use std::collections::{HashMap, HashSet};

use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows::Win32::System::Threading::{
    ABOVE_NORMAL_PRIORITY_CLASS, GetPriorityClass, HIGH_PRIORITY_CLASS, NORMAL_PRIORITY_CLASS, OpenProcess,
    PROCESS_POWER_THROTTLING_CURRENT_VERSION, PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
    PROCESS_POWER_THROTTLING_IGNORE_TIMER_RESOLUTION, PROCESS_POWER_THROTTLING_STATE,
    PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_INFORMATION, ProcessPowerThrottling, REALTIME_PRIORITY_CLASS,
    SetPriorityClass, SetProcessInformation,
};
use windows::core::{s, w};

/// `D3DKMT_SCHEDULINGPRIORITYCLASS`'s values.
const GPU_BELOW_NORMAL: i32 = 1;
const GPU_CLASS_NAMES: [&str; 6] = ["idle", "below normal", "normal", "above normal", "high", "realtime"];

type SetGpuClass = unsafe extern "system" fn(HANDLE, i32) -> i32;
type GetGpuClass = unsafe extern "system" fn(HANDLE, *mut i32) -> i32;

/// The processes already put behind the game (each once: a process id is reused only after it's gone, and
/// then Chromium's new one is put behind as well, at worst one round late).
#[derive(Default)]
pub struct BehindTheGame {
    done: HashSet<u32>,
    /// What each process seen was started as (its command line's part that matters here).
    roles: HashMap<u32, Role>,
}

/// What a process of Chromium's is, as far as the sound goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Role {
    Sound,
    Page,
    Other,
}

fn role(command: &str) -> Role {
    if command.contains("audio.mojom.AudioService") {
        Role::Sound
    } else if command.contains("--type=renderer") {
        Role::Page
    } else {
        Role::Other
    }
}

/// The parts (performance.rs) whose pages play music or videos.
const PLAYERS: [&str; 3] = ["YouTube", "Spotify", "Apple Music"];

impl BehindTheGame {
    /// Puts each of `pids` not yet done behind the game (the host's own left out), logging what each was.
    pub fn put(&mut self, pids: &[u32]) {
        let own = std::process::id();
        let functions = gpu_functions();
        for &pid in pids {
            if pid == own || self.done.contains(&pid) {
                continue;
            }
            // SAFETY: a handle opened for these questions and changes, closed after them; the functions are
            // gdi32's own, called with that live handle and a local to write.
            unsafe {
                let Ok(process) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SET_INFORMATION, false, pid)
                else {
                    continue;
                };
                self.done.insert(pid);
                let mut said = Vec::new();
                if let Some((set, get)) = functions {
                    let mut before = -1;
                    let _ = get(process, &mut before);
                    let status = set(process, GPU_BELOW_NORMAL);
                    let name = usize::try_from(before).ok().and_then(|i| GPU_CLASS_NAMES.get(i)).unwrap_or(&"?");
                    said.push(if status >= 0 {
                        format!("GPU {name} -> below normal")
                    } else {
                        format!("GPU {name}, not changed ({status:#x})")
                    });
                }
                let class = GetPriorityClass(process);
                let raised = [ABOVE_NORMAL_PRIORITY_CLASS, HIGH_PRIORITY_CLASS, REALTIME_PRIORITY_CLASS];
                if raised.iter().any(|raised| raised.0 == class) {
                    let changed = SetPriorityClass(process, NORMAL_PRIORITY_CLASS).is_ok();
                    said.push(format!(
                        "processor class {class:#x} -> {}",
                        if changed { "normal" } else { "not changed" }
                    ));
                }
                let _ = CloseHandle(process);
                if !said.is_empty() {
                    crate::log!("behind the game: process {pid}: {}", said.join(", "));
                }
            }
        }
        // Forget the ones gone.
        self.done.retain(|pid| pids.contains(pid));
    }

    /// Of `pids`, those that make the sound put before the ordinary ones on the processor, and not slowed by Windows
    /// (asked again each time: Chromium may set its own). `parts`: what WebView2 says each is.
    pub fn sound_first(&mut self, pids: &[u32], parts: &HashMap<u32, &'static str>) {
        self.roles.retain(|pid, _| pids.contains(pid));
        for &pid in pids {
            if pid == std::process::id() {
                continue;
            }
            // SAFETY: a handle opened for these questions and changes, closed after them; the state is a local of the
            // size said.
            unsafe {
                let Ok(process) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SET_INFORMATION, false, pid)
                else {
                    continue;
                };
                let role = *self.roles.entry(pid).or_insert_with(|| role(&command_line(process).unwrap_or_default()));
                let plays = role == Role::Sound
                    || role == Role::Page && parts.get(&pid).is_some_and(|part| PLAYERS.contains(part));
                if plays && GetPriorityClass(process) != ABOVE_NORMAL_PRIORITY_CLASS.0 {
                    let raised = SetPriorityClass(process, ABOVE_NORMAL_PRIORITY_CLASS).is_ok();
                    let state = PROCESS_POWER_THROTTLING_STATE {
                        Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
                        ControlMask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED
                            | PROCESS_POWER_THROTTLING_IGNORE_TIMER_RESOLUTION,
                        StateMask: 0,
                    };
                    let unslowed = SetProcessInformation(
                        process,
                        ProcessPowerThrottling,
                        (&raw const state).cast(),
                        size_of_val(&state) as u32,
                    )
                    .is_ok();
                    crate::log!("the sound first: process {pid} ({role:?}): raised {raised}, not slowed {unslowed}");
                }
                let _ = CloseHandle(process);
            }
        }
    }
}

/// The command line a process was started with (ntdll's `NtQueryInformationProcess`, its class 60: a `UNICODE_STRING`
/// and its text after it).
fn command_line(process: HANDLE) -> Option<String> {
    type Query = unsafe extern "system" fn(HANDLE, i32, *mut u64, u32, *mut u32) -> i32;
    const COMMAND_LINE: i32 = 60;
    let mut buffer = vec![0u64; 8192];
    let bytes = size_of_val(&buffer[..]);
    // SAFETY: ntdll is always loaded, the function cast to its documented signature; it writes no more than the buffer
    // said, and the text is read only where it lies inside it.
    unsafe {
        let ntdll = LoadLibraryW(w!("ntdll.dll")).ok()?;
        let query = GetProcAddress(ntdll, s!("NtQueryInformationProcess"))?;
        let query = std::mem::transmute::<unsafe extern "system" fn() -> isize, Query>(query);
        let mut written = 0;
        if query(process, COMMAND_LINE, buffer.as_mut_ptr(), bytes as u32, &mut written) < 0 {
            return None;
        }
        let units = std::slice::from_raw_parts(buffer.as_ptr().cast::<u16>(), bytes / 2);
        let length = usize::from(units[0]) / 2;
        let at = (buffer[1] as usize).checked_sub(buffer.as_ptr() as usize)? / 2;
        Some(String::from_utf16_lossy(units.get(at..at + length)?))
    }
}

/// gdi32's `D3DKMTSetProcessSchedulingPriorityClass` and `D3DKMTGetProcessSchedulingPriorityClass`, if it has them.
fn gpu_functions() -> Option<(SetGpuClass, GetGpuClass)> {
    // SAFETY: gdi32 is a system library, loaded (already, in a process with windows) for good; the functions
    // looked up are cast to their documented signatures.
    unsafe {
        let gdi = LoadLibraryW(w!("gdi32.dll")).ok()?;
        let set = GetProcAddress(gdi, s!("D3DKMTSetProcessSchedulingPriorityClass"))?;
        let get = GetProcAddress(gdi, s!("D3DKMTGetProcessSchedulingPriorityClass"))?;
        Some((
            std::mem::transmute::<unsafe extern "system" fn() -> isize, SetGpuClass>(set),
            std::mem::transmute::<unsafe extern "system" fn() -> isize, GetGpuClass>(get),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tells_what_a_process_is_by_how_it_was_started() {
        // SAFETY: this process's own pseudo-handle.
        let own = command_line(unsafe { windows::Win32::System::Threading::GetCurrentProcess() }).unwrap();
        let exe = std::env::current_exe().unwrap();
        assert!(own.contains(&*exe.file_stem().unwrap().to_string_lossy()), "{own}");
        assert_eq!(role(&own), Role::Other);
        assert_eq!(role("x.exe --type=utility --utility-sub-type=audio.mojom.AudioService --lang=pt"), Role::Sound);
        assert_eq!(role("x.exe --type=renderer --lang=pt"), Role::Page);
        assert_eq!(role("x.exe --type=gpu-process"), Role::Other);
    }
}
