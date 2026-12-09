//! Discrete synthesized sound effects for the 3D Hose Minigame (`HoseAudio`).
//!
//! Plays short, non-blocking PCM cues through a dedicated background thread using Windows `waveOut`
//! (zero external audio files, zero stutter on the game thread).

use std::f32::consts::TAU;
use std::sync::mpsc::{Sender, channel};
use std::sync::{Mutex, OnceLock};

use windows::Win32::Media::Audio::{
    CALLBACK_NULL, HWAVEOUT, WAVE_FORMAT_PCM, WAVE_MAPPER, WAVEFORMATEX, WAVEHDR, WHDR_DONE, waveOutClose, waveOutOpen,
    waveOutPrepareHeader, waveOutUnprepareHeader, waveOutWrite,
};

const RATE: u32 = 24_000;

/// Discrete audio cues for hose manipulation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HoseSfx {
    /// Metallic click when grabbing a connector.
    Grab,
    /// Short pneumatic hiss + metallic lock click (Red / Yellow lines).
    PneumaticLock,
    /// Firm electrical plug detent click (Electric cable).
    ElectricLock,
    /// Pneumatic depressurization puff + unlatch on disconnect.
    Disconnect,
    /// Muted metallic knock on wrong socket or misaligned release.
    Error,
}

static TX: OnceLock<Mutex<Sender<HoseSfx>>> = OnceLock::new();

/// Queues a discrete sound effect without blocking the caller.
pub fn play(sfx: HoseSfx) {
    let tx = TX.get_or_init(|| {
        let (tx, rx) = channel::<HoseSfx>();
        let _ = std::thread::Builder::new().name("hose-audio".into()).spawn(move || {
            while let Ok(cue) = rx.recv() {
                play_blocking(&synthesize(cue));
            }
        });
        Mutex::new(tx)
    });
    if let Ok(guard) = tx.lock() {
        let _ = guard.send(sfx);
    }
}

fn synthesize(sfx: HoseSfx) -> Vec<i16> {
    let mut seed = 0x6d2b_79f5u32;
    let mut noise = || -> f32 {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        ((seed as f32) / (u32::MAX as f32)) * 2.0 - 1.0
    };

    let dur_ms: usize = match sfx {
        HoseSfx::Grab => 65,
        HoseSfx::PneumaticLock => 240,
        HoseSfx::ElectricLock => 130,
        HoseSfx::Disconnect => 260,
        HoseSfx::Error => 180,
    };
    let len = (RATE as usize * dur_ms) / 1000;
    let mut out = Vec::with_capacity(len);

    for i in 0..len {
        let t = i as f32 / RATE as f32;
        let sample = match sfx {
            HoseSfx::Grab => {
                let env = (-t * 60.0).exp();
                (TAU * 1380.0 * t).sin() * 0.24 * env + noise() * 0.08 * env
            }
            HoseSfx::PneumaticLock => {
                // Short air hiss followed by metallic gladhand latch clack at 90 ms.
                let hiss_env = (-t * 14.0).exp();
                let hiss = noise() * 0.18 * hiss_env;
                let click_t = (t - 0.085).max(0.0);
                let click = if t >= 0.085 {
                    let e = (-click_t * 55.0).exp();
                    ((TAU * 920.0 * click_t).sin() * 0.30 + (TAU * 2150.0 * click_t).sin() * 0.16) * e
                } else {
                    0.0
                };
                hiss + click
            }
            HoseSfx::ElectricLock => {
                let env = (-t * 36.0).exp();
                ((TAU * 760.0 * t).sin() * 0.24 + (TAU * 1840.0 * t).sin() * 0.16) * env
            }
            HoseSfx::Disconnect => {
                // Quick unlatch click + gentle air release puff.
                let click = (-t * 75.0).exp() * (TAU * 620.0 * t).sin() * 0.22;
                let puff_env = (t * 28.0).min(1.0) * (-(t * 11.0)).exp();
                click + noise() * 0.22 * puff_env
            }
            HoseSfx::Error => {
                let env = (-t * 20.0).exp();
                let freq = 240.0 - t * 280.0;
                (TAU * freq.max(110.0) * t).sin() * 0.28 * env
            }
        };
        out.push((sample.clamp(-0.9, 0.9) * i16::MAX as f32) as i16);
    }
    out
}

fn play_blocking(samples: &[i16]) {
    if samples.is_empty() {
        return;
    }
    let fmt = WAVEFORMATEX {
        wFormatTag: WAVE_FORMAT_PCM as u16,
        nChannels: 1,
        nSamplesPerSec: RATE,
        nAvgBytesPerSec: RATE * 2,
        nBlockAlign: 2,
        wBitsPerSample: 16,
        cbSize: 0,
    };
    let mut handle = HWAVEOUT::default();
    // SAFETY: valid PCM format struct and output handle pointer.
    let res = unsafe { waveOutOpen(Some(&mut handle), WAVE_MAPPER, &fmt, None, None, CALLBACK_NULL) };
    if res != 0 {
        return;
    }
    let mut hdr = WAVEHDR {
        lpData: windows::core::PSTR(samples.as_ptr() as *mut u8),
        dwBufferLength: (samples.len() * 2) as u32,
        ..Default::default()
    };
    // SAFETY: `samples` stays pinned on stack until `waveOutUnprepareHeader` completes.
    unsafe {
        if waveOutPrepareHeader(handle, &mut hdr, std::mem::size_of::<WAVEHDR>() as u32) == 0 {
            let _ = waveOutWrite(handle, &mut hdr, std::mem::size_of::<WAVEHDR>() as u32);
            let mut waited = 0u32;
            while (hdr.dwFlags & WHDR_DONE) == 0 && waited < 600 {
                std::thread::sleep(std::time::Duration::from_millis(10));
                waited += 10;
            }
            let _ = waveOutUnprepareHeader(handle, &mut hdr, std::mem::size_of::<WAVEHDR>() as u32);
        }
        let _ = waveOutClose(handle);
    }
}
