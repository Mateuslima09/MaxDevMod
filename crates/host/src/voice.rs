//! The multiplayer's voices (`docs/multiplayer/ESTUDO.md`, step 3): each other player's sound, as it comes over the
//! network, played by the Launcher through one sound stream of its own (`waveOut`, stereo), as loud as they are
//! near and from their side. Behind the multiplayer's probe, as all of it (`mp.rs`).
//!
//! The sound travels as Opus (48 kHz, 32 kbit/s: 4 KB/s a talker; 16 kHz µ-law at first, four times that and like a
//! telephone), each frame of 20 ms numbered: one lost on the way is filled in by the decoder.

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use windows::Win32::Media::Audio::{
    CALLBACK_NULL, HWAVEOUT, WAVE_FORMAT_PCM, WAVE_MAPPER, WAVEFORMATEX, WAVEHDR, WHDR_DONE, waveOutClose, waveOutOpen,
    waveOutPrepareHeader, waveOutReset, waveOutUnprepareHeader, waveOutWrite,
};

use westplay_shared::radio::beeps;
use westplay_shared::radio::voice::RadioVoice;

/// Samples a second, of the network's sound and of the stream.
pub const RATE: u32 = 48_000;
/// Samples in one of the network's sound frames (20 ms).
pub const FRAME: usize = 960;
/// The stream's buffers: stereo frames in each (20 ms), and how many are queued (120 ms).
const BUFFER: usize = 960;
const BUFFERS: usize = 6;
/// How much of a talker's sound is held before it plays (absorbs the network's unevenness), and the most kept
/// (more is dropped: it would only lag).
const START_AT: usize = 2_880;
const KEEP_AT_MOST: usize = 24_000;
/// The PX radio waits for more before it plays (160 ms: over the internet the frames come in gusts, and on a radio, one at
/// a time, a little later isn't noticed; a gap in a word is).
const RADIO_START_AT: usize = 7_680;
/// What's left of a stretch shorter than that plays once nothing more has come for this long.
const REST_AFTER: Duration = Duration::from_millis(200);
/// The same over the PX radio: a beep (up to 0.7 s) may be waiting with what's said right after it.
const RADIO_KEEP_AT_MOST: usize = 60_000;
/// Up to this many frames lost in a row are filled in; past it, the sound just goes on.
const FILL_AT_MOST: u32 = 3;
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
    decoder: Option<Decoder>,
    /// The number of the frame that comes next.
    next: Option<u32>,
    /// Over the PX radio: its sound, and the number its last stretch ended at.
    radio: Option<Box<RadioVoice>>,
    ended: Option<u32>,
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

    /// A talker's frame `n` as it came (Opus): the few lost before it are filled in, one come late is dropped.
    pub fn push(&self, talker: u64, n: u32, packet: &[u8]) {
        let Ok(mut sources) = self.sources.lock() else { return };
        let source = sources.entry(talker).or_default();
        let lost = source.next.map_or(0, |next| n.wrapping_sub(next));
        if lost > u32::MAX / 2 {
            return;
        }
        if source.decoder.is_none() {
            source.decoder = Decoder::new();
        }
        let Some(decoder) = source.decoder.as_mut() else { return };
        source.next = Some(n.wrapping_add(1));
        if lost <= FILL_AT_MOST {
            for _ in 0..lost {
                source.queue.extend(decoder.decode(None));
            }
        }
        source.queue.extend(decoder.decode(Some(packet)));
        if source.queue.len() > KEEP_AT_MOST {
            let extra = source.queue.len() - START_AT;
            source.queue.drain(..extra);
        }
        source.heard = Some(Instant::now());
    }

    /// The same over the PX radio (its own talker number, not the one of the voice nearby): `hiss` the band's noise.
    pub fn push_radio(&self, talker: u64, n: u32, packet: &[u8], hiss: f32) {
        let Ok(mut sources) = self.sources.lock() else { return };
        let source = sources.entry(talker).or_default();
        // One late, of a stretch already ended.
        if source.ended.is_some_and(|end| (1..u32::MAX / 2).contains(&end.wrapping_sub(n))) {
            return;
        }
        let lost = source.next.map_or(0, |next| n.wrapping_sub(next));
        if lost > u32::MAX / 2 {
            return;
        }
        if source.decoder.is_none() {
            source.decoder = Decoder::new();
        }
        let radio = source.radio.get_or_insert_with(|| Box::new(RadioVoice::new(RATE)));
        let Some(decoder) = source.decoder.as_mut() else { return };
        if source.next.is_none() {
            source.queue.extend(radio.opening(hiss).into_iter().map(to_i16));
        }
        source.next = Some(n.wrapping_add(1));
        let filled = if lost <= FILL_AT_MOST { lost } else { 0 };
        for frame in (0..filled).map(|_| None).chain([Some(packet)]) {
            let samples = decoder.decode(frame);
            source.queue.extend(samples.into_iter().map(|s| to_i16(radio.run(f32::from(s) / 32_768.0, hiss))));
        }
        if source.queue.len() > RADIO_KEEP_AT_MOST {
            let extra = source.queue.len() - START_AT;
            source.queue.drain(..extra);
        }
        source.heard = Some(Instant::now());
    }

    /// The talk key let go at `n` (said more than once: done once): their roger beep (0 none), or the squelch shutting.
    pub fn end_radio(&self, talker: u64, n: u32, beep: u8) {
        let Ok(mut sources) = self.sources.lock() else { return };
        let Some(source) = sources.get_mut(&talker).filter(|s| s.next.is_some() && s.ended != Some(n)) else { return };
        let Some(radio) = source.radio.as_mut() else { return };
        let sound = match usize::from(beep).checked_sub(1).filter(|i| *i < beeps::BEEPS.len()) {
            Some(index) => beeps::made(index, RATE),
            None => radio.closing(),
        };
        source.queue.extend(sound.into_iter().map(to_i16));
        (source.next, source.ended) = (None, Some(n));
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
                    let enough = if source.radio.is_some() { RADIO_START_AT } else { START_AT };
                    let rest = !source.queue.is_empty() && source.heard.is_some_and(|h| h.elapsed() > REST_AFTER);
                    source.playing = source.queue.len() >= enough || rest;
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

fn to_i16(s: f32) -> i16 {
    (s.clamp(-1.0, 1.0) * 32_767.0) as i16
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

/// The voice's rate on the network (bits a second), and the most a frame may take (Opus's own limit is 1,275).
const BITS: i32 = 32_000;
const PACKET_MOST: usize = 400;

/// The player's voice as Opus.
pub struct Encoder(std::ptr::NonNull<unsafe_libopus::OpusEncoder>);

// SAFETY: plain memory of its own, used by one thread at a time (`&mut self`).
unsafe impl Send for Encoder {}

impl Encoder {
    pub fn new() -> Option<Self> {
        let mut error = 0;
        // SAFETY: made here, let go in `drop`; the settings are the codec's own.
        unsafe {
            let encoder = std::ptr::NonNull::new(unsafe_libopus::opus_encoder_create(
                RATE as i32,
                1,
                unsafe_libopus::OPUS_APPLICATION_VOIP,
                &mut error,
            ))?;
            unsafe_libopus::opus_encoder_ctl!(encoder.as_ptr(), unsafe_libopus::OPUS_SET_BITRATE_REQUEST, BITS);
            unsafe_libopus::opus_encoder_ctl!(encoder.as_ptr(), unsafe_libopus::OPUS_SET_COMPLEXITY_REQUEST, 5);
            Some(Self(encoder))
        }
    }

    /// A frame of the voice (one cut short is filled with quiet); `None`: the codec refused it.
    pub fn encode(&mut self, samples: &[i16]) -> Option<Vec<u8>> {
        let mut frame = [0i16; FRAME];
        let n = samples.len().min(FRAME);
        frame[..n].copy_from_slice(&samples[..n]);
        let mut packet = vec![0u8; PACKET_MOST];
        // SAFETY: the encoder is alive; `FRAME` samples to read, `PACKET_MOST` bytes to write.
        let size = unsafe {
            unsafe_libopus::opus_encode(
                self.0.as_ptr(),
                frame.as_ptr(),
                FRAME as i32,
                packet.as_mut_ptr(),
                PACKET_MOST as i32,
            )
        };
        packet.truncate(usize::try_from(size).ok().filter(|&s| s > 0)?);
        Some(packet)
    }
}

impl Drop for Encoder {
    fn drop(&mut self) {
        // SAFETY: made in `new`, let go once.
        unsafe { unsafe_libopus::opus_encoder_destroy(self.0.as_ptr()) }
    }
}

/// A talker's voice from Opus (each their own: it follows on from the frame before).
struct Decoder(std::ptr::NonNull<unsafe_libopus::OpusDecoder>);

// SAFETY: plain memory of its own, used by one thread at a time (`&mut self`).
unsafe impl Send for Decoder {}

impl Decoder {
    fn new() -> Option<Self> {
        let mut error = 0;
        // SAFETY: made here, let go in `drop`.
        unsafe { std::ptr::NonNull::new(unsafe_libopus::opus_decoder_create(RATE as i32, 1, &mut error)).map(Self) }
    }

    /// A frame's samples; `None`: one that was lost, made up from those before. Empty for what isn't one of ours.
    fn decode(&mut self, packet: Option<&[u8]>) -> Vec<i16> {
        if packet.is_some_and(|p| p.is_empty() || p.len() > PACKET_MOST) {
            return Vec::new();
        }
        let mut samples = vec![0i16; FRAME];
        let (data, len) = packet.map_or((std::ptr::null(), 0), |p| (p.as_ptr(), p.len() as i32));
        // SAFETY: the decoder is alive; `len` bytes to read, room for `FRAME` samples (a longer frame is refused).
        let got =
            unsafe { unsafe_libopus::opus_decode(self.0.as_ptr(), data, len, samples.as_mut_ptr(), FRAME as i32, 0) };
        samples.truncate(usize::try_from(got).unwrap_or(0));
        samples
    }
}

impl Drop for Decoder {
    fn drop(&mut self) {
        // SAFETY: made in `new`, let go once.
        unsafe { unsafe_libopus::opus_decoder_destroy(self.0.as_ptr()) }
    }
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

    /// A second of a 440 Hz tone, frame by frame.
    fn tone() -> Vec<Vec<i16>> {
        let sample = |i: usize| ((i as f32 * 440.0 * std::f32::consts::TAU / RATE as f32).sin() * 8_000.0) as i16;
        (0..50).map(|f| (0..FRAME).map(|i| sample(f * FRAME + i)).collect()).collect()
    }

    /// Over the radio: the squelch, the voice, one beep however many times it's said, nothing late after it.
    #[test]
    fn over_the_radio_the_voice_ends_in_one_beep() {
        let mixer = Mixer::default();
        let mut encoder = Encoder::new().unwrap();
        let packets: Vec<Vec<u8>> = tone().iter().map(|f| encoder.encode(f).unwrap()).collect();
        let waiting = || mixer.sources.lock().unwrap().get(&9).map_or(0, |s| s.queue.len());
        mixer.end_radio(9, 0, 1);
        assert_eq!(waiting(), 0, "never heard: no beep out of nothing");
        for (n, packet) in packets.iter().take(5).enumerate() {
            mixer.push_radio(9, n as u32, packet, 0.5);
        }
        let voice = waiting();
        assert_eq!(voice, 5 * FRAME + RATE as usize * 60 / 1000);
        for _ in 0..3 {
            mixer.end_radio(9, 5, 8);
        }
        let after = waiting();
        assert_eq!(after - voice, beeps::made(7, RATE).len());
        mixer.push_radio(9, 4, &packets[4], 0.5);
        assert_eq!(waiting(), after, "a late frame");
        mixer.push_radio(9, 5, &packets[5], 0.5);
        assert!(waiting() > after + FRAME, "the next press opens the squelch again");
    }

    fn level(samples: &[i16]) -> f64 {
        (samples.iter().map(|&s| f64::from(s).powi(2)).sum::<f64>() / samples.len().max(1) as f64).sqrt()
    }

    #[test]
    fn the_voice_comes_back_as_loud_in_a_quarter_of_the_bytes() {
        let (mut encoder, mut decoder) = (Encoder::new().unwrap(), Decoder::new().unwrap());
        let (mut bytes, mut back) = (0, Vec::new());
        for frame in tone() {
            let packet = encoder.encode(&frame).unwrap();
            bytes += packet.len();
            back.extend(decoder.decode(Some(&packet)));
        }
        assert_eq!(back.len(), 50 * FRAME);
        assert!(bytes < 6_000, "{bytes} bytes a second");
        let (said, heard) = (level(&tone().concat()), level(&back[10 * FRAME..]));
        assert!((heard / said - 1.0).abs() < 0.2, "{said:.0} came back {heard:.0}");
    }

    #[test]
    fn lost_frames_are_filled_and_late_or_broken_ones_dropped() {
        let mixer = Mixer::default();
        let mut encoder = Encoder::new().unwrap();
        let packets: Vec<Vec<u8>> = tone().iter().take(12).map(|f| encoder.encode(f).unwrap()).collect();
        let queued = || mixer.sources.lock().unwrap()[&1].queue.len() / FRAME;
        mixer.push(1, 0, &packets[0]);
        mixer.push(1, 3, &packets[3]);
        assert_eq!(queued(), 4, "two lost, filled in");
        mixer.push(1, 2, &packets[2]);
        assert_eq!(queued(), 4, "late: its place was filled");
        mixer.push(1, 11, &packets[11]);
        assert_eq!(queued(), 5, "many lost: not made up");
        mixer.push(1, 12, &[]);
        mixer.push(1, 13, &[0xff; 900]);
        assert_eq!(queued(), 5);
        // Bytes that aren't a voice: whatever comes out, never more than a frame, and it goes on.
        for n in 14..200u32 {
            let junk: Vec<u8> = (0..(n % 90 + 1)).map(|i| (n.wrapping_mul(2_654_435_761).rotate_left(i) >> 7) as u8).collect();
            mixer.push(1, n, &junk);
        }
        assert!(mixer.sources.lock().unwrap()[&1].queue.len() <= KEEP_AT_MOST);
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
