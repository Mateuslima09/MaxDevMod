//! The radio's roger beeps: the tones real radios send as the button's let go, made here (nothing recorded).
//!
//! The notes are measurements of real radios: most from Oona Räisänen's list of two-way radio beeps
//! (windytan.com, `tones.cc`), Quindar's from NASA's history pages (2475 Hz, 250 ms), the plain one within the
//! 1200 to 2000 Hz of the circuit in the Cobra 148 GTL and Galaxy; K in Morse is what operators end with.

/// Each beep's notes: a frequency (Hz, 0 a pause) and how long (ms).
pub const BEEPS: [&[(f32, u32)]; 12] = [
    // 1 Clássico: one plain tone.
    &[(1600.0, 180)],
    // 2 Cobra: the Cobra AM845's, up by octaves.
    &[(435.0, 100), (872.0, 100), (1742.0, 100)],
    // 3 Escadinha.
    &[(656.0, 50), (812.0, 50), (1000.0, 50)],
    // 4 Duplo.
    &[(606.0, 50), (0.0, 50), (606.0, 50)],
    // 5 Vai e volta.
    &[(500.0, 50), (640.0, 50), (500.0, 50)],
    // 6 Dois tons: the Baofeng UV-5RC's.
    &[(1120.0, 135), (861.0, 200)],
    // 7 Repique.
    &[(800.0, 30), (600.0, 30), (700.0, 30), (800.0, 50)],
    // 8 NASA: Quindar's closing tone.
    &[(2475.0, 250)],
    // 9 Motorola: the TLKR T80's.
    &[(1190.0, 50), (992.0, 50), (807.0, 50), (1190.0, 50), (992.0, 50), (807.0, 50), (1190.0, 50), (992.0, 50), (807.0, 50)],
    // 10 Grilo: the TLKR T40's.
    &[(2000.0, 50), (2200.0, 50), (2000.0, 50), (2200.0, 50), (2000.0, 50), (2200.0, 50), (2000.0, 50), (2200.0, 50)],
    // 11 Trinado.
    &[(593.0, 55), (849.0, 55), (593.0, 55), (849.0, 55), (593.0, 55), (849.0, 55), (593.0, 55), (849.0, 55)],
    // 12 Morse K (dah-dit-dah).
    &[(1000.0, 180), (0.0, 60), (1000.0, 60), (0.0, 60), (1000.0, 180)],
];

/// How long beep `index` lasts (seconds).
pub fn lasts(index: usize) -> f32 {
    BEEPS.get(index).map_or(0.0, |notes| notes.iter().map(|n| n.1).sum::<u32>() as f32 / 1000.0)
}

/// Beep `index` as samples: through a small loudspeaker (a little of its harmonics), a touch of air under it.
pub fn made(index: usize, rate: u32) -> Vec<f32> {
    let mut out = Vec::new();
    let mut phase = 0.0f32;
    let mut noise = Noise::new(0x7a31_55c9 ^ index as u32);
    for &(hz, ms) in BEEPS[index] {
        let long = (rate * ms / 1000) as usize;
        let edge = rate as f32 * 0.003;
        for i in 0..long {
            phase = (phase + hz / rate as f32).fract();
            let turn = phase * std::f32::consts::TAU;
            let near = (i as f32).min((long - i) as f32) / edge;
            let tone = if hz > 0.0 { (turn.sin() * 1.6).tanh() * near.min(1.0) } else { 0.0 };
            out.push(tone * 0.42 + noise.speaker() * 0.02);
        }
    }
    // The receiver's squelch shutting: a breath of noise after it.
    let tail = (rate as usize * 70) / 1000;
    out.extend((0..tail).map(|i| noise.speaker() * 0.20 * (1.0 - i as f32 / tail as f32)));
    out
}

/// The open squelch's noise, two seconds that loop without a seam.
pub fn static_noise(rate: u32) -> Vec<f32> {
    let (long, fade) = (rate as usize * 2, rate as usize / 10);
    let mut noise = Noise::new(0x1b87_3593);
    let raw: Vec<f32> = (0..long + fade).map(|_| noise.speaker() * 0.5).collect();
    (0..long)
        .map(|i| {
            if i >= fade {
                return raw[i];
            }
            let t = i as f32 / fade as f32 * std::f32::consts::FRAC_PI_2;
            raw[i] * t.sin() + raw[long + i] * t.cos()
        })
        .collect()
}

/// White noise through a CB radio's loudspeaker (some 300 to 3000 Hz).
struct Noise {
    seed: u32,
    low: f32,
    lower: f32,
    under: f32,
}

impl Noise {
    fn new(seed: u32) -> Self {
        Self { seed: seed | 1, low: 0.0, lower: 0.0, under: 0.0 }
    }

    fn speaker(&mut self) -> f32 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 17;
        self.seed ^= self.seed << 5;
        let white = self.seed as f32 / u32::MAX as f32 * 2.0 - 1.0;
        self.low += (white - self.low) * 0.5;
        self.lower += (self.low - self.lower) * 0.5;
        self.under += (self.lower - self.under) * 0.075;
        self.lower - self.under
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How strong `hz` is in `samples` (Goertzel).
    fn power(samples: &[f32], hz: f32, rate: f32) -> f32 {
        let c = 2.0 * (std::f32::consts::TAU * hz / rate).cos();
        let (mut a, mut b) = (0.0f32, 0.0f32);
        for s in samples {
            (a, b) = (s + c * a - b, a);
        }
        (a * a + b * b - c * a * b) / samples.len() as f32
    }

    #[test]
    fn each_beep_has_its_own_notes_and_does_not_clip() {
        let rate = 24_000u32;
        for (index, notes) in BEEPS.iter().enumerate() {
            let samples = made(index, rate);
            assert!(samples.iter().all(|s| s.abs() < 0.8), "beep {index} clips");
            assert!((samples.len() as f32 / rate as f32 - lasts(index) - 0.07).abs() < 0.01);
            let mut at = 0;
            for &(hz, ms) in *notes {
                let long = (rate * ms / 1000) as usize;
                let note = &samples[at..at + long];
                if hz > 0.0 {
                    assert!(power(note, hz, rate as f32) > 20.0 * power(note, hz * 1.37, rate as f32), "beep {index}: {hz}");
                }
                at += long;
            }
        }
    }

    #[test]
    fn the_static_loops_without_a_jump() {
        let noise = static_noise(24_000);
        let step = |i: usize| (noise[(i + 1) % noise.len()] - noise[i]).abs();
        let most = (0..noise.len() - 1).map(step).fold(0.0, f32::max);
        assert!(step(noise.len() - 1) <= most * 1.2);
    }
}
