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
//! `D3DKMTSetProcessSchedulingPriorityClass` is gdi32's, looked up by name (it's in no import library the
//! `windows` crate links); lowering a class takes no privilege.

use std::collections::HashSet;

use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows::Win32::System::Threading::{
    ABOVE_NORMAL_PRIORITY_CLASS, GetPriorityClass, HIGH_PRIORITY_CLASS, NORMAL_PRIORITY_CLASS, OpenProcess,
    PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_INFORMATION, REALTIME_PRIORITY_CLASS, SetPriorityClass,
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
}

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
