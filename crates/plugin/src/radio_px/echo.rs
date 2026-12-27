//! The radio's test (owner 2026-12-22; `Probe::RadioEcho`, off by default): what's said with the talk key held is
//! kept in memory, and comes back once it's let go as another radio would give it: the voice through a CB's narrow
//! band, its compressor and the band's noise, then the roger beep. Nothing is written or sent anywhere.

use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use windows::Win32::Media::Audio::{
    CALLBACK_NULL, HWAVEIN, WAVE_FORMAT_PCM, WAVE_MAPPER, WAVEFORMATEX, WAVEHDR, WHDR_DONE, waveInAddBuffer,
    waveInClose, waveInOpen, waveInPrepareHeader, waveInReset, waveInStart, waveInUnprepareHeader,
};

use westplay_shared::radio::beeps;
use westplay_shared::radio::voice::{RadioVoice, hiss_amount, hiss_of};

use crate::character::steps::{RATE, play_made};
use crate::log;

/// The longest recording, and what's still taken after the key's let go (the word's end).
const LONGEST: Duration = Duration::from_secs(15);
const AFTER: Duration = Duration::from_millis(120);
/// Between letting go and hearing it.
const TURN_ROUND: Duration = Duration::from_millis(450);

/// The press going on or last played (each one's number), and the one whose key is still held (0: none).
static PRESS: AtomicU32 = AtomicU32::new(0);
static HELD: AtomicU32 = AtomicU32::new(0);
/// The press being heard back (0: none): the radio's meter shows it.
static HEARD: AtomicU32 = AtomicU32::new(0);
/// The beep to end with (0 none, from 1), the band (0 AM, 1 FM, 2 USB, 3 LSB) the volume and the noise (0..10), as let go.
static ENDING: AtomicU32 = AtomicU32::new(0);

fn on() -> bool {
    crate::probes::on(crate::probes::Probe::RadioEcho)
}

/// The talk key pressed: a recording starts (whatever was being heard stops). Nothing with the switch off.
pub fn start() {
    if !on() {
        return;
    }
    let press = PRESS.fetch_add(1, Ordering::AcqRel) + 1;
    HELD.store(press, Ordering::Release);
    if let Err(e) = std::thread::Builder::new().name("radio-px-teste".into()).spawn(move || run(press)) {
        log!("radio px test: no thread: {e}");
        HELD.store(0, Ordering::Release);
    }
}

/// The key let go; whether it was recorded (its beep comes with it, not now).
pub fn release(beep: u8, mode: u8, volume: u8, hiss: u8) -> bool {
    let ending = u32::from_le_bytes([beep, mode, volume, hiss]);
    ENDING.store(ending, Ordering::Release);
    HELD.swap(0, Ordering::AcqRel) != 0
}

/// Dropped: a menu opened, out of the cab, the radio switched off.
pub fn cancel() {
    if HELD.swap(0, Ordering::AcqRel) != 0 || HEARD.load(Ordering::Acquire) != 0 {
        PRESS.fetch_add(1, Ordering::AcqRel);
    }
}

pub fn heard_now() -> bool {
    HEARD.load(Ordering::Acquire) != 0
}

fn run(press: u32) {
    let ours = || PRESS.load(Ordering::Acquire) == press;
    let voice = record(press);
    if !ours() {
        return;
    }
    let ending = ENDING.load(Ordering::Acquire);
    let (beep, mode, volume) = (ending & 0xff, ending >> 8 & 0xff, (ending >> 16 & 0xff) as f32 / 10.0);
    let loudest = voice.iter().fold(0.0f32, |m, s| m.max(s.abs()));
    log!("radio px test: {:.1} s recorded, loudest {:.0}%", voice.len() as f32 / RATE as f32, loudest * 100.0);
    let (hiss, mut radio) = (hiss_of(mode as u8) * hiss_amount((ending >> 24) as u8), RadioVoice::new(RATE));
    let mut sound = radio.opening(hiss);
    sound.extend(voice.iter().map(|s| radio.run(*s, hiss)));
    match (beep as usize).checked_sub(1).filter(|i| *i < beeps::BEEPS.len()) {
        Some(index) => sound.extend(beeps::made(index, RATE)),
        None => sound.extend(radio.closing()),
    }
    for s in &mut sound {
        *s *= volume;
    }
    std::thread::sleep(TURN_ROUND);
    if !ours() {
        return;
    }
    HEARD.store(press, Ordering::Release);
    if !play_made(&sound, ours) {
        log!("radio px test: no sound device");
    }
    let _ = HEARD.compare_exchange(press, 0, Ordering::AcqRel, Ordering::Acquire);
}

const BUFFERS: usize = 6;
const BUFFER: usize = RATE as usize / 50;

/// Windows' default microphone while `press`'s key is held (and a moment after); empty if it doesn't open.
fn record(press: u32) -> Vec<f32> {
    let format = WAVEFORMATEX {
        wFormatTag: WAVE_FORMAT_PCM as u16,
        nChannels: 1,
        nSamplesPerSec: RATE,
        nAvgBytesPerSec: RATE * 2,
        nBlockAlign: 2,
        wBitsPerSample: 16,
        cbSize: 0,
    };
    let held = || HELD.load(Ordering::Acquire) == press;
    let mut out = Vec::new();
    let mut device = HWAVEIN::default();
    // SAFETY: a format on the stack, read during the call; no callback.
    if unsafe { waveInOpen(Some(&mut device), WAVE_MAPPER, &format, None, None, CALLBACK_NULL) } != 0 {
        log!("radio px test: the microphone didn't open (none, or Windows keeps programs from it)");
        while held() {
            std::thread::sleep(Duration::from_millis(20));
        }
        return out;
    }
    let mut data = Box::new([[0i16; BUFFER]; BUFFERS]);
    let mut headers = Box::new([WAVEHDR::default(); BUFFERS]);
    let size = size_of::<WAVEHDR>() as u32;
    // The device's own from here: reached only through these until it's closed.
    let (data, headers) = (data.as_mut_ptr(), headers.as_mut_ptr());
    // SAFETY: the headers and their data are boxed and outlive the device's use of them (reset, unprepared and closed
    // below); a buffer is read only once the device has marked it done.
    unsafe {
        for i in 0..BUFFERS {
            let header = headers.add(i);
            (*header).lpData = windows::core::PSTR(data.add(i).cast());
            (*header).dwBufferLength = (BUFFER * 2) as u32;
            waveInPrepareHeader(device, header, size);
            waveInAddBuffer(device, header, size);
        }
        waveInStart(device);
        let started = Instant::now();
        let mut let_go = None;
        let mut next = 0;
        loop {
            // In the order they were given.
            while std::ptr::addr_of!((*headers.add(next)).dwFlags).read_volatile() & WHDR_DONE != 0 {
                let header = headers.add(next);
                let filled = ((*header).dwBytesRecorded as usize / 2).min(BUFFER);
                let samples = std::slice::from_raw_parts(data.add(next).cast::<i16>(), filled);
                if started.elapsed() < LONGEST {
                    out.extend(samples.iter().map(|s| f32::from(*s) / 32_768.0));
                }
                (*header).dwFlags &= !WHDR_DONE;
                waveInAddBuffer(device, header, size);
                next = (next + 1) % BUFFERS;
            }
            if !held() && let_go.get_or_insert_with(Instant::now).elapsed() >= AFTER {
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        waveInReset(device);
        for i in 0..BUFFERS {
            waveInUnprepareHeader(device, headers.add(i), size);
        }
        waveInClose(device);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// On this PC only: a second from the microphone (kept nowhere), then as long of silence played.
    #[test]
    #[ignore]
    fn this_pcs_microphone_and_speakers() {
        HELD.store(7, Ordering::Release);
        let recorder = std::thread::spawn(|| record(7));
        std::thread::sleep(Duration::from_secs(1));
        HELD.store(0, Ordering::Release);
        let voice = recorder.join().unwrap();
        let seconds = voice.len() as f32 / RATE as f32;
        println!("{seconds:.2} s, loudest {:.3}", voice.iter().fold(0.0f32, |m, s| m.max(s.abs())));
        assert!(seconds > 0.7 && seconds < 1.3);
        let started = Instant::now();
        assert!(play_made(&vec![0.0; RATE as usize], || true));
        println!("played in {:.2} s", started.elapsed().as_secs_f32());
        assert!(started.elapsed() > Duration::from_millis(900) && started.elapsed() < Duration::from_secs(2));
    }
}
