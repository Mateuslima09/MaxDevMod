//! How a voice sounds over the PX radio: a CB's narrow band, its compressor, the band's noise. A sample at a time, so
//! the plugin's own test and the app's voices between players are the same.

use super::beeps;

/// The band's noise is made at this rate, whatever the voice's.
const NOISE_RATE: u32 = 24_000;

/// How loud the band's noise is in each mode (0 AM, 1 FM, 2 USB, 3 LSB): FM the cleanest.
pub fn hiss_of(mode: u8) -> f32 {
    if mode == 1 { 0.30 } else { 0.55 }
}

/// The noise times this at the player's own setting (0..10, the listener's; owner 2026-12-22): 0 none, 5 as it was
/// made, 10 twice.
pub fn hiss_amount(set: u8) -> f32 {
    f32::from(set.min(10)) / 5.0
}

/// The noise times this for someone `metres` away in the game's world: as it is up to 1 km, half as much again at 15.
pub fn farther(metres: f64) -> f32 {
    1.0 + 0.5 * ((metres - 1_000.0) / 14_000.0).clamp(0.0, 1.0) as f32
}

/// One talker's way through the radio: the lows and highs cut (400 to 2500 Hz), quiet and loud brought together,
/// overdriven. Not a clean channel (owner 2026-12-22: "muito límpido ainda... mais chiado"): the signal comes and goes
/// a little, the noise rising as it goes and between the words, with a crackle now and then.
pub struct RadioVoice {
    rate: u32,
    noise: Vec<f32>,
    at: usize,
    before: [Biquad; 3],
    after: [Biquad; 2],
    rise: f32,
    fall: f32,
    slow: f32,
    level: f32,
    speaking: f32,
    crackle: f32,
    seed: u32,
    time: f32,
}

impl RadioVoice {
    pub fn new(rate: u32) -> Self {
        let made = beeps::static_noise(NOISE_RATE);
        let long = made.len() * rate as usize / NOISE_RATE as usize;
        let noise = (0..long)
            .map(|i| {
                let at = i as f32 * NOISE_RATE as f32 / rate as f32;
                let (k, t) = (at as usize, at.fract());
                made[k % made.len()] * (1.0 - t) + made[(k + 1) % made.len()] * t
            })
            .collect();
        Self {
            rate,
            noise,
            at: 0,
            before: [Biquad::high(400.0, rate), Biquad::high(400.0, rate), Biquad::low(2500.0, rate)],
            after: [Biquad::low(2500.0, rate), Biquad::low(2900.0, rate)],
            rise: step(0.004, rate),
            fall: step(0.18, rate),
            slow: step(0.09, rate),
            level: 0.0,
            speaking: 0.0,
            crackle: 0.0,
            seed: 0x2F6E_2B1D,
            time: 0.0,
        }
    }

    fn noise(&mut self) -> f32 {
        self.at = (self.at + 1) % self.noise.len();
        self.noise[self.at]
    }

    /// The squelch opening, before the voice.
    pub fn opening(&mut self, hiss: f32) -> Vec<f32> {
        let loud = if hiss > 0.0 { hiss.clamp(0.35, 0.8) } else { 0.0 };
        (0..self.rate as usize * 60 / 1000).map(|_| self.noise() * loud).collect()
    }

    /// Without a beep: the squelch shutting alone.
    pub fn closing(&mut self) -> Vec<f32> {
        let long = self.rate as usize * 70 / 1000;
        (0..long).map(|i| self.noise() * 0.4 * (1.0 - i as f32 / long as f32)).collect()
    }

    /// One sample of the voice (-1..1), `hiss` the band's noise.
    pub fn run(&mut self, s: f32, hiss: f32) -> f32 {
        let s = self.before.iter_mut().fold(s, |s, f| f.run(s));
        self.level += (s.abs() - self.level) * if s.abs() > self.level { self.rise } else { self.fall };
        // At most 14 times louder: the room's own noise isn't brought up to a voice.
        let s = s * (0.30 / self.level.max(0.0214));
        // How far the signal has faded, 0..1: two slow waves that don't meet.
        self.time = (self.time + 1.0 / self.rate as f32) % 1_000.0;
        let faded = 0.5 - 0.25 * ((self.time * 2.9).sin() + (self.time * 7.3 + 1.0).sin());
        self.speaking += (f32::from(u8::from(self.level > 0.02)) - self.speaking) * self.slow;
        // Some five crackles a second, each a few milliseconds long.
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 17;
        self.seed ^= self.seed << 5;
        if hiss > 0.0 && self.seed.is_multiple_of(self.rate / 5) {
            self.crackle = if self.seed & 0x1_0000 == 0 { hiss } else { -hiss };
        }
        self.crackle *= 1.0 - 700.0 / self.rate as f32;
        let driven = (s * 2.6).tanh() * 0.56 * (1.0 - 0.30 * faded) + self.crackle;
        let s = self.after.iter_mut().fold(driven, |s, f| f.run(s));
        let under = hiss * (0.75 + 0.45 * faded) * (1.45 - 0.45 * self.speaking);
        (s + self.noise() * under).clamp(-0.95, 0.95)
    }
}

/// How much of the way a sample goes, to be there in about `seconds`.
fn step(seconds: f32, rate: u32) -> f32 {
    1.0 - (-1.0 / (seconds * rate as f32)).exp()
}

/// A second order filter (Butterworth), 12 dB an octave.
struct Biquad {
    b: [f32; 3],
    a: [f32; 2],
    x: [f32; 2],
    y: [f32; 2],
}

impl Biquad {
    fn low(hz: f32, rate: u32) -> Self {
        Self::made(hz, rate, |c| [(1.0 - c) / 2.0, 1.0 - c, (1.0 - c) / 2.0])
    }

    fn high(hz: f32, rate: u32) -> Self {
        Self::made(hz, rate, |c| [(1.0 + c) / 2.0, -1.0 - c, (1.0 + c) / 2.0])
    }

    fn made(hz: f32, rate: u32, b: impl Fn(f32) -> [f32; 3]) -> Self {
        let w = std::f32::consts::TAU * hz / rate as f32;
        let alpha = w.sin() * std::f32::consts::FRAC_1_SQRT_2;
        let whole = 1.0 + alpha;
        Self {
            b: b(w.cos()).map(|b| b / whole),
            a: [-2.0 * w.cos() / whole, (1.0 - alpha) / whole],
            x: [0.0; 2],
            y: [0.0; 2],
        }
    }

    fn run(&mut self, s: f32) -> f32 {
        let out = self.b[0] * s + self.b[1] * self.x[0] + self.b[2] * self.x[1] - self.a[0] * self.y[0] - self.a[1] * self.y[1];
        (self.x, self.y) = ([s, self.x[0]], [out, self.y[0]]);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 48_000;

    fn over_the_radio(voice: &[f32], rate: u32, hiss: f32) -> Vec<f32> {
        let mut radio = RadioVoice::new(rate);
        let mut out = radio.opening(hiss);
        out.extend(voice.iter().map(|s| radio.run(*s, hiss)));
        out
    }

    #[test]
    fn the_setting_goes_from_no_noise_to_twice() {
        let quiet = vec![0.0f32; RATE as usize];
        let noise = |set| level(&over_the_radio(&quiet, RATE, hiss_of(0) * hiss_amount(set))[RATE as usize / 2..]);
        assert_eq!(hiss_amount(5), 1.0);
        assert!(noise(0) < 1e-4, "none at all");
        assert!(noise(2) < noise(5) * 0.6 && noise(10) > noise(5) * 1.6, "{} {} {}", noise(2), noise(5), noise(10));
    }

    fn tone(hz: f32, loud: f32) -> Vec<f32> {
        (0..RATE).map(|i| (i as f32 * std::f32::consts::TAU * hz / RATE as f32).sin() * loud).collect()
    }

    fn level(s: &[f32]) -> f32 {
        (s.iter().map(|s| s * s).sum::<f32>() / s.len() as f32).sqrt()
    }

    /// The noise is well heard under the voice, more between the words, and never over it.
    #[test]
    fn the_band_hisses_under_the_voice() {
        for (mode, least, most) in [(0, 9.0, 17.0), (1, 14.0, 22.0)] {
            let hiss = hiss_of(mode);
            let voice = level(&over_the_radio(&tone(1000.0, 0.2), RATE, 0.0)[16_000..]);
            let with = over_the_radio(&tone(1000.0, 0.2), RATE, hiss);
            let without = over_the_radio(&tone(1000.0, 0.2), RATE, 0.0);
            let under: Vec<f32> = with.iter().zip(&without).map(|(a, b)| a - b).collect();
            let quiet = level(&over_the_radio(&vec![0.0; RATE as usize], RATE, hiss)[16_000..]);
            let under = level(&under[16_000..]);
            let db = 20.0 * (voice / under).log10();
            println!("mode {mode}: voice {voice:.3}, noise {db:.1} dB under it, {quiet:.3} in the pauses");
            assert!((least..most).contains(&db), "mode {mode}: {db}");
            assert!(quiet > under * 1.1 && quiet < voice);
        }
    }

    #[test]
    fn the_voice_is_narrowed_evened_and_never_clips() {
        // Past the opening and the compressor's start.
        let heard = |hz, loud| level(&over_the_radio(&tone(hz, loud), RATE, 0.0)[16_000..]);
        let voice = heard(1000.0, 0.2);
        assert!(voice > 0.2, "{voice}");
        assert!(heard(1000.0, 0.05) > voice * 0.7, "a quiet voice is brought up");
        assert!(heard(60.0, 0.05) < voice * 0.15, "the rumble's cut");
        assert!(heard(8000.0, 0.05) < voice * 0.15, "the hiss's cut");
        assert!(heard(1000.0, 0.001) < voice * 0.15, "silence isn't made loud");
        let whole = over_the_radio(&tone(700.0, 1.0), RATE, 0.55);
        assert!(whole.iter().all(|s| s.abs() <= 0.95 && s.is_finite()));
        assert_eq!(over_the_radio(&[], RATE, 0.05).len(), RATE as usize * 60 / 1000);
    }
}
