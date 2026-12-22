//! The multiplayer's voices (`docs/multiplayer/ESTUDO.md`, step 3): each other player's sound, as it comes over the
//! network, played by the Launcher through one sound stream of its own (`waveOut`, stereo), as loud as they are
//! near and from their side. Behind the multiplayer's probe, as all of it (`mp.rs`).
//!
//! The sound travels as 16 kHz G.711 µ-law (8 bits a sample, 16 KB/s a talker): telephone-like, enough for a
//! first test and for 10 players; Opus can come later.

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use windows::Win32::Media::Audio::{
    CALLBACK_NULL, HWAVEOUT, WAVE_FORMAT_PCM, WAVE_MAPPER, WAVEFORMATEX, WAVEHDR, WHDR_DONE, waveOutClose, waveOutOpen,
    waveOutPrepareHeader, waveOutReset, waveOutUnprepareHeader, waveOutWrite,
};

/// Samples a second, of the network's sound and of the stream.
pub const RATE: u32 = 16_000;
/// Samples in one of the network's sound frames (20 ms).
pub const FRAME: usize = 320;
/// The stream's buffers: stereo frames in each (20 ms), and how many are queued (120 ms).
const BUFFER: usize = 320;
const BUFFERS: usize = 6;
/// How much of a talker's sound is held before it plays (absorbs the network's unevenness), and the most kept
/// (more is dropped: it would only lag).
const START_AT: usize = 960;
const KEEP_AT_MOST: usize = 8_000;
/// The stream closes this long after the last sound (it isn't held open for nothing).
const IDLE_CLOSE: Duration = Duration::from_secs(3);
/// How much louder the voices play than they came (owner 2026-12-21: "está um pouquinho baixo"); a soft limit keeps
/// the loudest from cracking.
const BOOST: f32 = 2.2;

/// One talker: their sound waiting to play, and how loud and from which side (as last placed).
#[derive(Default)]
struct Source {
    queue: VecDeque<i16>,
    playing: bool,
    gain: f32,
    pan: f32,
    /// What the last buffer ended at, so a change of gain ramps instead of clicking.
    left: f32,
    right: f32,
    heard: Option<Instant>,
}

/// The talkers mixed into the Launcher's stream.
#[derive(Default)]
pub struct Mixer {
    sources: Mutex<HashMap<u64, Source>>,
    /// How loud, percent of the usual (0: not said, the usual).
    volume: std::sync::atomic::AtomicU32,
}

impl std::fmt::Debug for Mixer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Mixer")
    }
}

impl Mixer {
    /// A mixer and the thread that plays it.
    pub fn start() -> Arc<Self> {
        let mixer = Arc::new(Self::default());
        let shared = mixer.clone();
        let _ = std::thread::Builder::new().name("multijogador-som".into()).spawn(move || shared.play());
        mixer
    }

    /// How loud the voices play: percent of the usual (the Launcher's Multijogador).
    pub fn set_volume(&self, percent: u32) {
        self.volume.store(percent, std::sync::atomic::Ordering::Relaxed);
    }

    /// A talker's sound as it came (µ-law).
    pub fn push(&self, talker: u64, ulaw: &[u8]) {
        let Ok(mut sources) = self.sources.lock() else { return };
        let source = sources.entry(talker).or_default();
        source.queue.extend(ulaw.iter().map(|&u| ulaw_decode(u)));
        if source.queue.len() > KEEP_AT_MOST {
            let extra = source.queue.len() - START_AT;
            source.queue.drain(..extra);
        }
        source.heard = Some(Instant::now());
    }

    /// How loud a talker is now (0..1) and from which side (-1 left, 1 right).
    pub fn place(&self, talker: u64, gain: f32, pan: f32) {
        if let Ok(mut sources) = self.sources.lock()
            && let Some(source) = sources.get_mut(&talker)
        {
            source.gain = gain.clamp(0.0, 1.0);
            source.pan = pan.clamp(-1.0, 1.0);
        }
    }

    /// Forgets a talker (gone from the session).
    pub fn forget(&self, talker: u64) {
        if let Ok(mut sources) = self.sources.lock() {
            sources.remove(&talker);
        }
    }

    /// The stream's thread: open while there's sound, each finished buffer mixed again.
    fn play(&self) {
        let mut stream: Option<Stream> = None;
        let mut last_sound = Instant::now();
        loop {
            let any = self.sources.lock().map(|s| s.values().any(|s| !s.queue.is_empty())).unwrap_or(false);
            if any {
                last_sound = Instant::now();
                if stream.is_none() {
                    // SAFETY: closed below (or when the thread ends, never: it runs for the Launcher's life).
                    stream = unsafe { Stream::open() };
                }
            } else if let Some(open) = stream.take_if(|_| last_sound.elapsed() > IDLE_CLOSE) {
                // SAFETY: the stream was opened above.
                unsafe { open.close() };
            }
            if let Some(open) = stream.as_mut() {
                // SAFETY: the stream is open.
                unsafe { open.feed(|buffer| self.mix(buffer)) };
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// One buffer of the talkers mixed (stereo, interleaved).
    fn mix(&self, buffer: &mut [i16]) {
        let mut out = [0f32; BUFFER * 2];
        if let Ok(mut sources) = self.sources.lock() {
            for source in sources.values_mut() {
                if !source.playing {
                    source.playing = source.queue.len() >= START_AT;
                }
                if !source.playing {
                    continue;
                }
                // Equal power from side to side.
                let angle = (source.pan + 1.0) * std::f32::consts::FRAC_PI_4;
                let (left, right) = (angle.cos() * source.gain, angle.sin() * source.gain);
                for i in 0..BUFFER {
                    let Some(sample) = source.queue.pop_front() else {
                        // Ran dry: hold again until enough has come.
                        source.playing = false;
                        break;
                    };
                    let t = i as f32 / BUFFER as f32;
                    let sample = f32::from(sample);
                    out[2 * i] += sample * (source.left + (left - source.left) * t);
                    out[2 * i + 1] += sample * (source.right + (right - source.right) * t);
                }
                (source.left, source.right) = (left, right);
            }
            sources.retain(|_, s| s.heard.is_some_and(|h| h.elapsed() < Duration::from_secs(30)));
        }
        let percent = match self.volume.load(std::sync::atomic::Ordering::Relaxed) {
            0 => 100,
            p => p,
        };
        let boost = BOOST * percent as f32 / 100.0;
        for (to, from) in buffer.iter_mut().zip(out) {
            *to = (32_767.0 * (from * boost / 32_767.0).tanh()) as i16;
        }
    }
}

/// The Launcher's sound stream: a `waveOut` device (stereo, 16 bits) and its buffers, refilled as each is played
/// (as the plugin's steps, `plugin/src/character/steps.rs`).
struct Stream {
    device: HWAVEOUT,
    headers: Box<[WAVEHDR; BUFFERS]>,
    data: Box<[[i16; BUFFER * 2]; BUFFERS]>,
}

impl Stream {
    /// # Safety
    /// Closed with `close` before it's dropped.
    unsafe fn open() -> Option<Self> {
        let format = WAVEFORMATEX {
            wFormatTag: WAVE_FORMAT_PCM as u16,
            nChannels: 2,
            nSamplesPerSec: RATE,
            nAvgBytesPerSec: RATE * 4,
            nBlockAlign: 4,
            wBitsPerSample: 16,
            cbSize: 0,
        };
        let mut device = HWAVEOUT::default();
        // SAFETY: a format on the stack, read during the call; no callback.
        if unsafe { waveOutOpen(Some(&mut device), WAVE_MAPPER, &format, None, None, CALLBACK_NULL) } != 0 {
            crate::log!("multijogador: não abriu o som");
            return None;
        }
        let mut stream = Stream {
            device,
            headers: Box::new([WAVEHDR::default(); BUFFERS]),
            data: Box::new([[0; BUFFER * 2]; BUFFERS]),
        };
        for i in 0..BUFFERS {
            let header = &mut stream.headers[i];
            header.lpData = windows::core::PSTR(stream.data[i].as_mut_ptr().cast());
            header.dwBufferLength = (BUFFER * 4) as u32;
            // SAFETY: the header and its data are boxed: they stay put while the device has them.
            unsafe { waveOutPrepareHeader(device, header, size_of::<WAVEHDR>() as u32) };
            // Marked played, so the first `feed` fills and sends it.
            header.dwFlags |= WHDR_DONE;
        }
        Some(stream)
    }

    /// Each buffer the device is done with filled by `fill` and sent again.
    ///
    /// # Safety
    /// The stream open.
    unsafe fn feed(&mut self, mut fill: impl FnMut(&mut [i16])) {
        for i in 0..BUFFERS {
            let header: *mut WAVEHDR = &mut self.headers[i];
            // SAFETY: the device sets the flag from its own thread: read it as it is now.
            let flags = unsafe { std::ptr::addr_of!((*header).dwFlags).read_volatile() };
            if flags & WHDR_DONE == 0 {
                continue;
            }
            fill(&mut self.data[i]);
            // SAFETY: a prepared header of this device, its data filled.
            unsafe { waveOutWrite(self.device, header, size_of::<WAVEHDR>() as u32) };
        }
    }

    /// # Safety
    /// The stream open.
    unsafe fn close(mut self) {
        // SAFETY: reset gives every buffer back; then each is unprepared and the device closed.
        unsafe {
            waveOutReset(self.device);
            for header in self.headers.iter_mut() {
                waveOutUnprepareHeader(self.device, header, size_of::<WAVEHDR>() as u32);
            }
            waveOutClose(self.device);
        }
    }
}

const ULAW_BIAS: i32 = 0x84;

/// A sample as G.711 µ-law.
pub fn ulaw_encode(sample: i16) -> u8 {
    let mut x = i32::from(sample);
    let sign = if x < 0 {
        x = -x;
        0x80
    } else {
        0
    };
    x = x.min(32_635) + ULAW_BIAS;
    let mut exponent = 7;
    let mut mask = 0x4000;
    while exponent > 0 && x & mask == 0 {
        exponent -= 1;
        mask >>= 1;
    }
    let mantissa = (x >> (exponent + 3)) & 0x0F;
    !(sign | (exponent << 4) | mantissa) as u8
}

/// A G.711 µ-law byte as a sample.
pub fn ulaw_decode(byte: u8) -> i16 {
    let u = i32::from(!byte);
    let exponent = (u >> 4) & 7;
    let x = (((u & 0x0F) << 3) + ULAW_BIAS) << exponent;
    let x = x - ULAW_BIAS;
    (if u & 0x80 != 0 { -x } else { x }) as i16
}

/// How loud a talker `distance` metres away is (0..1): full within 3 m, falling as the distance grows, gone
/// past 45 m (a voice in the open).
pub fn gain_at(distance: f64) -> f32 {
    let near = (3.0 / distance.max(3.0)) as f32;
    let fade = (1.0 - ((distance - 30.0) / 15.0).clamp(0.0, 1.0)) as f32;
    near * fade
}

/// From which side a talker is heard (-1 left, 1 right): `from` the listener, facing `heading` (radians, the
/// game's way: 0 north, to the left as it grows; north is -z, east +x).
pub fn pan_of(from: [f64; 3], to: [f64; 3], heading: f64) -> f32 {
    let (dx, dz) = (to[0] - from[0], to[2] - from[2]);
    let length = (dx * dx + dz * dz).sqrt();
    if length < 0.01 {
        return 0.0;
    }
    let (right_x, right_z) = (heading.cos(), -heading.sin());
    ((dx * right_x + dz * right_z) / length) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ulaw_comes_back_close() {
        for sample in [-32_000i16, -8_000, -100, 0, 100, 8_000, 32_000] {
            let back = ulaw_decode(ulaw_encode(sample));
            let tolerance = (i32::from(sample).abs() / 16).max(8);
            assert!((i32::from(back) - i32::from(sample)).abs() <= tolerance, "{sample} came back {back}");
        }
    }

    #[test]
    fn near_is_loud_far_is_silent() {
        assert_eq!(gain_at(1.0), 1.0);
        assert!(gain_at(10.0) < gain_at(5.0));
        assert_eq!(gain_at(50.0), 0.0);
    }

    #[test]
    fn east_is_on_the_right_facing_north() {
        let me = [0.0, 0.0, 0.0];
        assert!((pan_of(me, [10.0, 0.0, 0.0], 0.0) - 1.0).abs() < 1e-6);
        assert!((pan_of(me, [-10.0, 0.0, 0.0], 0.0) + 1.0).abs() < 1e-6);
        // Facing west (a quarter turn to the left), north is on the right.
        assert!((pan_of(me, [0.0, 0.0, -10.0], std::f64::consts::FRAC_PI_2) - 1.0).abs() < 1e-6);
    }
}
