//! The multiplayer's microphone (`docs/multiplayer/ESTUDO.md`, step 4): the player's voice, taken from Windows'
//! default microphone (`waveIn`, 48 kHz mono, 20 ms at a time) while their node is in a session, and let through
//! only while they speak (a level gate: it opens on a word and stays open a moment after it, so the ends of words
//! aren't cut). Or, with push-to-talk (the Launcher's Multijogador), only while the key or the wheel's
//! or controller's button set there is held, anywhere in Windows (owner 2026-12-21), and a moment after it's let go.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

use windows::Win32::Media::Audio::{
    CALLBACK_NULL, HWAVEIN, WAVE_FORMAT_PCM, WAVE_MAPPER, WAVEFORMATEX, WAVEHDR, WHDR_DONE, waveInAddBuffer,
    waveInClose, waveInOpen, waveInPrepareHeader, waveInReset, waveInStart, waveInUnprepareHeader,
};

use westplay_shared::pad::{PadButton, Pads};

use crate::voice::{FRAME, RATE};

/// What opens the microphone, as the settings say, read as it changes: by itself, or a key (a virtual-key code, 0
/// none) or a controller's button held ([`PadButton::value`] and its device).
#[derive(Debug, Default)]
pub struct Talk {
    pub hold: AtomicBool,
    pub key: AtomicU64,
    pub pad: AtomicU64,
    /// The PX radio's talk key held (the plugin says so): open, whatever the rest says.
    pub radio: AtomicBool,
}

impl Talk {
    pub fn set(&self, hold: bool, key: u32, pad: Option<PadButton>) {
        self.key.store(u64::from(key), Ordering::Relaxed);
        let pad = pad.map_or(0, |b| (u64::from(b.value()) << 32) | u64::from(b.device()));
        self.pad.store(pad, Ordering::Relaxed);
        self.hold.store(hold, Ordering::Relaxed);
    }

    fn button(&self) -> Option<PadButton> {
        let pad = self.pad.load(Ordering::Relaxed);
        PadButton::of((pad >> 32) as u32, pad as u32)
    }

    /// `None`: by itself; else whether the key or the button is held. The controllers are read only while a button
    /// is set.
    fn held(&self, pads: &mut Option<Pads>) -> Option<bool> {
        let button = self.button().filter(|_| self.hold.load(Ordering::Relaxed));
        match (&button, &pads) {
            (Some(_), None) => *pads = Some(Pads::start(None)),
            (None, Some(open)) => {
                open.stop();
                *pads = None;
            }
            _ => {}
        }
        if self.radio.load(Ordering::Relaxed) {
            return Some(true);
        }
        if !self.hold.load(Ordering::Relaxed) {
            return None;
        }
        let key = self.key.load(Ordering::Relaxed) as u32;
        let pressed = button.zip(pads.as_ref()).is_some_and(|(button, pads)| button.down_in(&pads.state()));
        Some(pressed || key != 0 && key_down(key))
    }
}

/// Buffers queued with the device (20 ms each).
const BUFFERS: usize = 8;
/// The gate: a frame this loud (RMS, of 32,768) opens it; it stays open this many frames after the last one
/// (300 ms), and the frames just before it opened go out with it (the start of the word).
const OPEN_AT: f32 = 700.0;
const HOLD_FRAMES: u32 = 15;
const BEFORE_FRAMES: usize = 3;
/// With push-to-talk, it stays open this many frames after the key is let go (100 ms: the end of the word).
const KEY_HOLD_FRAMES: u32 = 5;

/// A frame of the voice to send, or the end of a stretch of speech.
pub enum Said {
    Frame(Vec<i16>),
    Done,
}

/// The microphone, open until dropped.
pub struct Mic {
    stop: Arc<AtomicBool>,
}

impl Drop for Mic {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

impl Mic {
    /// Opens the microphone; what's said goes to `out`. `talk`: what opens it.
    pub fn open(out: tokio::sync::mpsc::UnboundedSender<Said>, talk: Arc<Talk>) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = stop.clone();
        let _ = std::thread::Builder::new().name("multijogador-microfone".into()).spawn(move || {
            // SAFETY: the device is closed before the thread ends (`close`).
            let Some(mut device) = (unsafe { Device::open() }) else {
                crate::log!(
                    "multijogador: o microfone não abriu (nenhum microfone, ou o Windows não deixa os programas usarem)"
                );
                return;
            };
            crate::log!("multijogador: microfone aberto");
            let mut gate = Gate::default();
            let mut pads = None;
            while !stopped.load(Ordering::Relaxed) {
                let held = talk.held(&mut pads);
                // SAFETY: the device is open.
                unsafe { device.take(|frame| gate.take(frame, held, &out)) };
                std::thread::sleep(Duration::from_millis(5));
            }
            if let Some(pads) = pads {
                pads.stop();
            }
            // SAFETY: opened above.
            unsafe { device.close() };
            crate::log!("multijogador: microfone fechado");
        });
        Self { stop }
    }
}

/// The level gate (see the module's notes).
#[derive(Default)]
struct Gate {
    /// Frames left before it closes (0: closed).
    hold: u32,
    before: std::collections::VecDeque<Vec<i16>>,
}

impl Gate {
    /// A frame from the microphone; `held`: with push-to-talk, whether the key is held (else the level decides).
    fn take(&mut self, frame: &[i16], held: Option<bool>, out: &tokio::sync::mpsc::UnboundedSender<Said>) {
        let (open, hold) = match held {
            Some(held) => (held, KEY_HOLD_FRAMES),
            None => (level(frame) >= OPEN_AT, HOLD_FRAMES),
        };
        if open {
            if self.hold == 0 {
                for early in self.before.drain(..) {
                    let _ = out.send(Said::Frame(early));
                }
            }
            self.hold = hold;
        }
        if self.hold > 0 {
            let _ = out.send(Said::Frame(frame.to_vec()));
            self.hold -= 1;
            if self.hold == 0 {
                let _ = out.send(Said::Done);
            }
        } else {
            self.before.push_back(frame.to_vec());
            while self.before.len() > BEFORE_FRAMES {
                self.before.pop_front();
            }
        }
    }
}

/// Whether a key (or mouse button) is held now, whichever window is in front.
fn key_down(key: u32) -> bool {
    // SAFETY: a plain query.
    let state = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(key as i32) };
    state as u16 & 0x8000 != 0
}

/// A frame's level (RMS).
fn level(frame: &[i16]) -> f32 {
    if frame.is_empty() {
        return 0.0;
    }
    let sum: f64 = frame.iter().map(|&s| f64::from(s) * f64::from(s)).sum();
    (sum / frame.len() as f64).sqrt() as f32
}

/// Windows' default microphone and its buffers, each taken back as it's filled.
struct Device {
    device: HWAVEIN,
    headers: Box<[WAVEHDR; BUFFERS]>,
    data: Box<[[i16; FRAME]; BUFFERS]>,
}

impl Device {
    /// # Safety
    /// Closed with `close` before it's dropped.
    unsafe fn open() -> Option<Self> {
        let format = WAVEFORMATEX {
            wFormatTag: WAVE_FORMAT_PCM as u16,
            nChannels: 1,
            nSamplesPerSec: RATE,
            nAvgBytesPerSec: RATE * 2,
            nBlockAlign: 2,
            wBitsPerSample: 16,
            cbSize: 0,
        };
        let mut device = HWAVEIN::default();
        // SAFETY: a format on the stack, read during the call; no callback.
        if unsafe { waveInOpen(Some(&mut device), WAVE_MAPPER, &format, None, None, CALLBACK_NULL) } != 0 {
            return None;
        }
        let mut this = Device {
            device,
            headers: Box::new([WAVEHDR::default(); BUFFERS]),
            data: Box::new([[0; FRAME]; BUFFERS]),
        };
        for i in 0..BUFFERS {
            let header = &mut this.headers[i];
            header.lpData = windows::core::PSTR(this.data[i].as_mut_ptr().cast());
            header.dwBufferLength = (FRAME * 2) as u32;
            // SAFETY: the header and its data are boxed: they stay put while the device has them.
            unsafe {
                waveInPrepareHeader(device, header, size_of::<WAVEHDR>() as u32);
                waveInAddBuffer(device, header, size_of::<WAVEHDR>() as u32);
            }
        }
        // SAFETY: the device is open, its buffers queued.
        if unsafe { waveInStart(device) } != 0 {
            // SAFETY: opened above.
            unsafe { this.close() };
            return None;
        }
        Some(this)
    }

    /// Each buffer the device has filled handed to `take`, then queued again.
    ///
    /// # Safety
    /// The device open.
    unsafe fn take(&mut self, mut take: impl FnMut(&[i16])) {
        for i in 0..BUFFERS {
            let header: *mut WAVEHDR = &mut self.headers[i];
            // SAFETY: the device sets the flag from its own thread: read it as it is now.
            let (flags, filled) = unsafe {
                (std::ptr::addr_of!((*header).dwFlags).read_volatile(), (*header).dwBytesRecorded as usize)
            };
            if flags & WHDR_DONE == 0 {
                continue;
            }
            take(&self.data[i][..(filled / 2).min(FRAME)]);
            // SAFETY: a prepared header of this device, given back to it.
            unsafe {
                (*header).dwFlags &= !WHDR_DONE;
                waveInAddBuffer(self.device, header, size_of::<WAVEHDR>() as u32);
            }
        }
    }

    /// # Safety
    /// The device open.
    unsafe fn close(mut self) {
        // SAFETY: reset gives every buffer back; then each is unprepared and the device closed.
        unsafe {
            waveInReset(self.device);
            for header in self.headers.iter_mut() {
                waveInUnprepareHeader(self.device, header, size_of::<WAVEHDR>() as u32);
            }
            waveInClose(self.device);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(level: f32) -> Vec<i16> {
        (0..FRAME).map(|i| ((i as f32 * 0.3).sin() * level * 1.414) as i16).collect()
    }

    #[test]
    fn the_gate_lets_speech_through_with_its_start_and_end() {
        let (out, mut said) = tokio::sync::mpsc::unbounded_channel();
        let mut gate = Gate::default();
        for _ in 0..5 {
            gate.take(&tone(50.0), None, &out);
        }
        assert!(said.try_recv().is_err(), "quiet stays quiet");
        gate.take(&tone(3_000.0), None, &out);
        let mut frames = 0;
        while let Ok(Said::Frame(_)) = said.try_recv() {
            frames += 1;
        }
        assert_eq!(frames, BEFORE_FRAMES + 1, "the frames before the word go with it");
        for _ in 0..HOLD_FRAMES {
            gate.take(&tone(50.0), None, &out);
        }
        let mut rest = Vec::new();
        while let Ok(s) = said.try_recv() {
            rest.push(matches!(s, Said::Done));
        }
        assert_eq!(rest.len(), HOLD_FRAMES as usize, "held open a moment after the word, then done");
        assert_eq!(rest.last(), Some(&true));
    }
}

#[cfg(test)]
mod push_to_talk {
    use super::*;

    #[test]
    fn the_button_goes_through_as_set_and_the_controllers_are_read_only_with_one() {
        let talk = Talk::default();
        let mut pads = None;
        assert_eq!(talk.held(&mut pads), None, "by itself");
        let wheel = PadButton::Button { device: 0xc24f_046d, index: 4 };
        talk.set(false, 0, Some(wheel));
        assert_eq!(talk.button(), Some(wheel));
        assert_eq!(talk.held(&mut pads), None);
        assert!(pads.is_none());
        talk.set(true, 0, None);
        talk.radio.store(true, Ordering::Relaxed);
        assert_eq!(talk.held(&mut pads), Some(true), "the radio's key");
        talk.radio.store(false, Ordering::Relaxed);
        assert_eq!(talk.held(&mut pads), Some(false), "nothing set: closed, never open by itself");
        assert!(pads.is_none());
    }

    #[test]
    fn with_the_key_only_its_presses_go_out_loud_or_not() {
        let (out, mut said) = tokio::sync::mpsc::unbounded_channel();
        let mut gate = Gate::default();
        let loud: Vec<i16> = vec![3_000; FRAME];
        let quiet: Vec<i16> = vec![10; FRAME];
        for _ in 0..5 {
            gate.take(&loud, Some(false), &out);
        }
        assert!(said.try_recv().is_err(), "loud, but the key isn't held");
        for _ in 0..4 {
            gate.take(&quiet, Some(true), &out);
        }
        for _ in 0..KEY_HOLD_FRAMES {
            gate.take(&quiet, Some(false), &out);
        }
        let all: Vec<bool> = std::iter::from_fn(|| said.try_recv().ok()).map(|s| matches!(s, Said::Done)).collect();
        assert_eq!(all.len(), BEFORE_FRAMES + 4 + KEY_HOLD_FRAMES as usize, "the start, the press, a moment after");
        assert_eq!(all.iter().filter(|done| **done).count(), 1);
        assert_eq!(all.last(), Some(&true));
    }
}

#[cfg(test)]
mod real {
    /// On this PC only: whether the microphone opens and gives sound (one second, kept nowhere).
    #[test]
    #[ignore]
    fn this_pcs_microphone() {
        // SAFETY: closed below.
        let mut device = unsafe { super::Device::open() }.expect("the microphone didn't open");
        let (mut frames, mut loudest) = (0, 0f32);
        let started = std::time::Instant::now();
        while started.elapsed() < std::time::Duration::from_secs(1) {
            // SAFETY: open.
            unsafe {
                device.take(|frame| {
                    frames += 1;
                    loudest = loudest.max(super::level(frame));
                })
            };
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        // SAFETY: opened above.
        unsafe { device.close() };
        println!("frames: {frames}, loudest: {loudest:.0}");
    }
}
