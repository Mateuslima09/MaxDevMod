//! The driver's own sounds (owner 2026-12-28: "and don't forget the sounds"), made here: the heart beating when
//! stressed, a yawn, the empty stomach, the lighter and the breaths of a cigarette, and peeing, down to the last drops.
//! Played through the steps' stream ([`super::steps`]), in [`Sound`]'s order.

use super::steps::RATE;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Sound {
    Heart,
    Yawn,
    Stomach,
    Lighter,
    Inhale,
    Exhale,
    Zip,
    Drop,
    /// A can opened; a gulp or two; something crisp and something soft bitten, and chewed.
    CanOpen,
    Sip,
    Crunch,
    Bite,
    Chew,
    /// Something taken off a shelf.
    Take,
    /// The till's scanner.
    Beep,
    /// The toilet's, as it's left.
    Flush,
    /// A room's door, opened or shut; and one that's locked.
    Door,
    Locked,
    /// These loop.
    Stream,
    Shower,
}

pub(super) fn all() -> [Vec<f32>; 20] {
    [heart(), yawn(), recorded(STOMACH), lighter(), breath(1.3, 1_500.0, true), breath(1.9, 760.0, false), zip(), drop(), can_open(), sip(), crunch(), bite(), chew(), take(), beep(), recorded(FLUSH), door(false), door(true), stream(), recorded(SHOWER)]
}

const TAU: f32 = std::f32::consts::TAU;

fn samples(seconds: f32) -> usize {
    (seconds * RATE as f32) as usize
}

fn at(i: usize) -> f32 {
    i as f32 / RATE as f32
}

/// White noise, the same every time.
struct Noise(u32);

impl Noise {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as f32 / u32::MAX as f32 * 2.0 - 1.0
    }

    /// From 0 to 1.
    fn chance(&mut self) -> f32 {
        self.next() * 0.5 + 0.5
    }
}

/// A band let through, around `hz` (which may move), narrower with `q`.
#[derive(Default)]
struct Band {
    low: f32,
    band: f32,
}

impl Band {
    fn pass(&mut self, input: f32, hz: f32, q: f32) -> f32 {
        let f = 2.0 * (std::f32::consts::PI * (hz / RATE as f32).min(0.16)).sin();
        self.low += f * self.band;
        let high = input - self.low - self.band / q;
        self.band += f * high;
        self.band / q
    }
}

/// Up over `rise`, down over `fall`, of `long` seconds.
fn swell(t: f32, long: f32, rise: f32, fall: f32) -> f32 {
    let smooth = |x: f32| {
        let x = x.clamp(0.0, 1.0);
        x * x * (3.0 - 2.0 * x)
    };
    smooth(t / rise) * smooth((long - t) / fall)
}

/// Brought to peak at `peak`.
fn level(mut out: Vec<f32>, peak: f32) -> Vec<f32> {
    let most = out.iter().fold(1e-6f32, |m, s| m.max(s.abs()));
    out.iter_mut().for_each(|s| *s *= peak / most);
    out
}

/// Its end brought into its beginning, to go on and on.
fn looped(raw: &[f32], seconds: f32) -> Vec<f32> {
    let n = samples(seconds);
    let fade = raw.len() - n;
    let mut out = raw[..n].to_vec();
    for i in 0..fade {
        let turn = i as f32 / fade as f32 * TAU / 4.0;
        out[i] = out[i] * turn.sin() + raw[n + i] * turn.cos();
    }
    out
}

fn heart() -> Vec<f32> {
    let thump = |t: f32, from: f32, hz: f32, long: f32| {
        let t = t - from;
        if t < 0.0 {
            return 0.0;
        }
        // The pitch falls as it dies away.
        let phase = hz * t + hz * 0.035 * (1.0 - (-t / 0.03).exp());
        (TAU * phase).sin() * (t / 0.006).min(1.0) * (-t / long).exp()
    };
    let out = (0..samples(0.6)).map(|i| {
        let t = at(i);
        (thump(t, 0.0, 52.0, 0.055) + 0.72 * thump(t, 0.24, 64.0, 0.042)) * ((0.6 - t) / 0.1).min(1.0)
    });
    level(out.collect(), 0.6)
}

/// Soft, natural sleepy exhale/sigh when settling in to sleep (pure shaped breath air + gentle fabric settle, no synth buzz).
fn yawn() -> Vec<f32> {
    let long = 2.4;
    let (mut noise, mut low_air, mut mid_air, mut warm, mut cloth) =
        (Noise(0x51a7_93c1), Band::default(), Band::default(), Band::default(), Band::default());
    let mut brown = 0.0f32;
    let out: Vec<f32> = (0..samples(long))
        .map(|i| {
            let t = at(i);
            let w = noise.next();
            brown = brown * 0.965 + w * 0.035;
            // Gentle breath in through nose (0.05..0.85s), calm relaxed sigh out (0.95..2.25s).
            let inhale = swell(t - 0.05, 0.80, 0.32, 0.35) * f32::from((0.05..0.85).contains(&t));
            let exhale = swell(t - 0.92, 1.38, 0.24, 0.92) * f32::from(t > 0.92);
            let p = ((t - 0.92) / 1.38).clamp(0.0, 1.0);
            let in_air = mid_air.pass(w, 1_150.0 + 260.0 * t, 1.1) * inhale * 0.38;
            let out_air = low_air.pass(w, 640.0 - 220.0 * p, 1.3) * 0.72
                + warm.pass(brown * 4.0, 320.0 - 90.0 * p, 1.6) * 0.55;
            // Subtle soft pillow/sheet settle right as the driver lies back.
            let rustle = cloth.pass(w, 420.0 + 180.0 * p, 0.8) * swell(t - 0.20, 0.75, 0.18, 0.45) * f32::from((0.20..0.95).contains(&t)) * 0.22;
            in_air + out_air * exhale + rustle
        })
        .collect();
    level(closed(out, 1_900.0), 0.22)
}

fn can_open() -> Vec<f32> {
    let long = 1.0;
    let (mut noise, mut tin, mut gas) = (Noise(0x3b52_9e17), Band::default(), Band::default());
    let out = (0..samples(long)).map(|i| {
        let (t, hiss) = (at(i), noise.next());
        // The ring's click, the tear, then the gas let go.
        let click = |from: f32, hz: f32| {
            let t = t - from;
            f32::from(t > 0.0) * (t.max(0.0) / 0.001).min(1.0) * (-t.max(0.0) / 0.012).exp() * (TAU * hz * t).sin()
        };
        let tear = tin.pass(hiss, 2_600.0, 1.6) * swell(t - 0.09, 0.12, 0.01, 0.08) * f32::from((0.09..0.21).contains(&t));
        let fizz = gas.pass(hiss, 6_200.0 - 1_500.0 * t, 0.8) * swell(t - 0.1, 0.85, 0.012, 0.8) * f32::from(t > 0.1);
        0.8 * click(0.01, 2_100.0) + click(0.09, 1_450.0) + tear * 1.2 + fizz * 0.9
    });
    level(out.collect(), 0.32)
}

/// Drunk from: the liquid let in past the lips (small bubbles, no two alike, over a faint rush), then two swallows heard from
/// inside the closed mouth: the throat's soft knock, the liquid going down, and a fainter knock as it opens again.
fn sip() -> Vec<f32> {
    let mut noise = Noise(0x64c1_5d03);
    let mut out = vec![0.0f32; samples(1.7)];
    let mut rush = Band::default();
    for (i, slot) in out.iter_mut().take(samples(0.5)).enumerate() {
        *slot += rush.pass(noise.next(), 950.0, 0.9) * 0.10 * swell(at(i), 0.5, 0.15, 0.25);
    }
    let bubbles = |out: &mut [f32], noise: &mut Noise, (from, long): (f32, f32), hz: [f32; 2], many: f32, loud: f32| {
        let mut start = from;
        while start < from + long {
            let tone = hz[0] * (hz[1] / hz[0]).powf(noise.chance());
            let (force, lasts) = (loud * (0.15 + 0.85 * noise.chance().powi(2)), (3.5 + 3.0 * noise.chance()) / tone);
            let force = force * swell(start - from, long, long * 0.3, long * 0.5);
            for (i, slot) in out.iter_mut().skip(samples(start)).take(samples(lasts * 6.0)).enumerate() {
                *slot += bubble(at(i), tone, lasts) * force;
            }
            start += (0.2 + 1.6 * noise.chance()) / many;
        }
    };
    bubbles(&mut out, &mut noise, (0.05, 0.45), [420.0, 1_100.0], 34.0, 0.16);
    for (from, force) in [(0.58, 1.0), (1.12, 0.75)] {
        for (later, hz, loud) in [(0.0, 145.0, 0.55), (0.23, 200.0, 0.24)] {
            for (i, slot) in out.iter_mut().skip(samples(from + later)).take(samples(0.16)).enumerate() {
                let t = at(i);
                *slot += (TAU * hz * (t - 0.9 * t * t)).sin() * loud * force * (t / 0.007).min(1.0) * (-t / 0.026).exp();
            }
        }
        bubbles(&mut out, &mut noise, (from + 0.03, 0.2), [300.0, 760.0], 46.0, 0.62 * force);
    }
    let long = out.len();
    for (i, slot) in out.iter_mut().enumerate() {
        *slot *= ((long - i) as f32 / samples(0.1) as f32).min(1.0);
    }
    level(closed(out, 1_500.0), 0.24)
}

/// Food giving way between the teeth: a great many tiny breaks, each its own size and pitch (between `hz`), `many` a second at
/// the most, thick as the teeth close (`swell`) and nearly all of them faint, as in the real thing.
fn breaks(out: &mut [f32], noise: &mut Noise, (from, long): (f32, f32), hz: [f32; 2], many: f32, loud: f32) {
    let mut start = from;
    while start < from + long {
        start += -(1.0 - noise.chance() * 0.98).ln() / many;
        let along = (start - from) / long;
        if along >= 1.0 {
            break;
        }
        // Rising fast, dying slower.
        let thick = (along / 0.28).min(1.0) * ((1.0 - along) / 0.72).min(1.0);
        if noise.chance() > thick {
            continue;
        }
        let tone = hz[0] * (hz[1] / hz[0]).powf(noise.chance());
        let force = loud * (0.05 + 0.95 * noise.chance().powi(5));
        let dies = 0.0007 + 1.6 / tone * (0.5 + noise.chance());
        let (phase, bent) = (noise.chance() * TAU, 1.0 - 0.25 * noise.chance());
        for (i, slot) in out.iter_mut().skip(samples(start)).take(samples(dies * 7.0)).enumerate() {
            let t = at(i);
            *slot += (TAU * tone * bent * t + phase).sin() * force * (t / 0.0003).min(1.0) * (-t / dies).exp();
        }
    }
}

/// The soft of it pressed: a low, dull rub, with no beat to it.
fn press(out: &mut [f32], noise: &mut Noise, (from, long): (f32, f32), hz: f32, loud: f32) {
    let (mut low, mut slow) = (Band::default(), 0.0f32);
    for (i, slot) in out.iter_mut().skip(samples(from)).take(samples(long)).enumerate() {
        let (t, hiss) = (at(i), noise.next());
        // Its strength wanders a little, never evenly.
        slow += (noise.next() - slow) * 0.0009;
        *slot += low.pass(hiss, hz, 0.8) * loud * (0.7 + 9.0 * slow).clamp(0.2, 1.4) * swell(t, long, long * 0.35, long * 0.6);
    }
}

/// Heard through the closed mouth: the highs over `hz` left behind.
fn closed(mut out: Vec<f32>, hz: f32) -> Vec<f32> {
    let keep = 1.0 - (-TAU * hz / RATE as f32).exp();
    let mut held = [0.0f32; 2];
    for slot in &mut out {
        held[0] += (*slot - held[0]) * keep;
        held[1] += (held[0] - held[1]) * keep;
        *slot = held[1];
    }
    out
}

/// So many strokes of the jaw, the mouth closed, each softer than the last and none on the beat: the teeth closing, then the
/// food coming off them.
fn strokes(noise: &mut Noise, seconds: f32, many: usize, crisp: f32) -> Vec<f32> {
    let mut out = vec![0.0; samples(seconds)];
    let mut from = 0.03;
    for k in 0..many {
        let left = 1.0 - k as f32 / many as f32;
        let long = 0.17 + 0.05 * noise.chance();
        let force = (0.55 + 0.45 * left) * (0.8 + 0.4 * noise.chance());
        breaks(&mut out, noise, (from, long), [350.0, 1_900.0], 500.0 + 900.0 * crisp * left, (0.25 + 0.75 * crisp * left) * force);
        press(&mut out, noise, (from + 0.01, long + 0.05), 260.0, 0.32 * force);
        breaks(&mut out, noise, (from + long + 0.07, 0.09), [500.0, 1_500.0], 240.0, 0.13 * force);
        from += 0.55 + 0.13 * noise.chance();
    }
    out
}

/// A crisp: the snap at the lips, then ground down with the mouth closed.
fn crunch() -> Vec<f32> {
    let mut noise = Noise(0x1f83_d9ab);
    let mut snap = vec![0.0; samples(2.5)];
    breaks(&mut snap, &mut noise, (0.01, 0.13), [1_100.0, 5_200.0], 2_600.0, 1.0);
    breaks(&mut snap, &mut noise, (0.12, 0.1), [900.0, 3_800.0], 700.0, 0.5);
    let ground = closed(strokes(&mut noise, 2.05, 3, 1.0), 2_300.0);
    for (slot, s) in snap.iter_mut().skip(samples(0.45)).zip(level(ground, 0.5)) {
        *slot += s;
    }
    level(closed(snap, 7_000.0), 0.26)
}

/// The teeth through a thin crust and what's soft in it.
fn bite() -> Vec<f32> {
    let mut noise = Noise(0x5be0_cd19);
    let mut out = vec![0.0; samples(0.45)];
    breaks(&mut out, &mut noise, (0.02, 0.2), [600.0, 3_000.0], 1_500.0, 0.8);
    press(&mut out, &mut noise, (0.04, 0.3), 330.0, 0.4);
    level(closed(out, 3_600.0), 0.17)
}

fn chew() -> Vec<f32> {
    let mut noise = Noise(0x428a_2f98);
    level(closed(strokes(&mut noise, 2.2, 3, 0.25), 1_300.0), 0.13)
}

fn lighter() -> Vec<f32> {
    let long = 1.1;
    let (mut noise, mut flint, mut flame) = (Noise(0x77d1_02ab), Band::default(), Band::default());
    let out = (0..samples(long)).map(|i| {
        let (t, hiss) = (at(i), noise.next());
        // The wheel twice (it catches the second time), then the flame.
        let strike = |from: f32| {
            let t = t - from;
            f32::from((0.0..0.09).contains(&t)) * (1.0 - t / 0.09) * (0.55 + 0.45 * (TAU * 190.0 * t).sin())
        };
        let scratch = flint.pass(hiss, 4_300.0, 1.3) * (0.7 * strike(0.02) + strike(0.3));
        let burning = flame.pass(hiss, 330.0, 0.9) * swell(t - 0.33, 0.75, 0.05, 0.55) * f32::from(t > 0.33);
        scratch * 1.5 + burning * 0.55
    });
    level(out.collect(), 0.3)
}

/// A breath of a cigarette: drawn in through it (its embers crackling), or blown out.
fn breath(long: f32, hz: f32, drawn: bool) -> Vec<f32> {
    let (mut noise, mut band, mut wide) = (Noise(if drawn { 0x1f35_88e3 } else { 0x6b8b_4567 }), Band::default(), Band::default());
    let mut crackle = 0.0f32;
    let out = (0..samples(long)).map(|i| {
        let (t, hiss) = (at(i), noise.next());
        let (rise, fall) = if drawn { (0.35, 0.25) } else { (0.12, 1.3) };
        let air = band.pass(hiss, hz * if drawn { 0.8 + 0.3 * t } else { 1.15 - 0.2 * t }, 1.3) + 0.35 * wide.pass(hiss, hz * 2.1, 1.0);
        crackle *= 0.93;
        if drawn && noise.chance() < 0.0016 {
            crackle = 0.4 + 0.5 * noise.chance();
        }
        (air + crackle * hiss * 0.7) * swell(t, long, rise, fall)
    });
    level(out.collect(), if drawn { 0.16 } else { 0.2 })
}

fn zip() -> Vec<f32> {
    let long = 0.38;
    let (mut noise, mut band, mut phase) = (Noise(0x3ade_68b1), Band::default(), 0.0f32);
    let out = (0..samples(long)).map(|i| {
        let t = at(i);
        phase = (phase + (75.0 + 210.0 * t / long) / RATE as f32).fract();
        let tooth = (-phase * 9.0).exp();
        band.pass(noise.next() * tooth, 3_100.0 + 1_300.0 * t / long, 1.6) * swell(t, long, 0.04, 0.07)
    });
    level(out.collect(), 0.2)
}

/// A bubble of water: `hz` rising as it closes.
fn bubble(t: f32, hz: f32, lasts: f32) -> f32 {
    (TAU * hz * (t + 4.0 * t * t)).sin() * (t / 0.002).min(1.0) * (-t / lasts).exp()
}

fn drop() -> Vec<f32> {
    let (mut noise, mut band) = (Noise(0x4f1b_bcdc), Band::default());
    let out = (0..samples(0.14)).map(|i| {
        let t = at(i);
        bubble(t, 1_050.0, 0.018) + band.pass(noise.next(), 3_200.0, 1.2) * (t / 0.002).min(1.0) * (-t / 0.008).exp()
    });
    level(out.collect(), 0.2)
}

/// On the ground: a patter of small splashes over a soft hiss.
/// A packet's rustle as it's lifted, and the shelf's tap.
/// The handle pressed down, the latch, the leaf's low knock as it moves; or, locked, the handle twice for nothing.
fn door(locked: bool) -> Vec<f32> {
    let long = if locked { 0.55 } else { 0.75 };
    let (mut noise, mut metal, mut air) = (Noise(0x7b1d_44e9), Band::default(), Band::default());
    let knock = |t: f32, from: f32, hz: f32, fades: f32| {
        let t = t - from;
        if t < 0.0 { 0.0 } else { (TAU * hz * t).sin() * (t / 0.002).min(1.0) * (-t / fades).exp() }
    };
    let clicks: &[(f32, f32)] = if locked { &[(0.02, 0.8), (0.13, 1.0), (0.27, 0.8), (0.38, 0.9)] } else { &[(0.02, 0.6), (0.12, 1.0)] };
    let out = (0..samples(long)).map(|i| {
        let (t, n) = (at(i), noise.next());
        let hit: f32 = clicks.iter().filter(|(from, _)| t >= *from).map(|(from, much)| much * ((t - from) / 0.001).min(1.0) * (-(t - from) / 0.012).exp()).sum();
        let ring: f32 = clicks.iter().map(|(from, much)| much * (0.35 * knock(t, *from, 1_340.0, 0.016) + 0.5 * knock(t, *from, 190.0, 0.03))).sum();
        let moves = if locked { 0.0 } else { air.pass(n, 420.0, 0.8) * swell((t - 0.16).max(0.0), 0.55, 0.2, 0.3) * 0.35 };
        (metal.pass(n, 2_600.0, 1.4) * hit * 1.5 + ring + moves) * ((long - t) / 0.05).min(1.0)
    });
    level(out.collect(), 0.45)
}

fn take() -> Vec<f32> {
    let long = 0.32;
    let (mut noise, mut crisp, mut grain) = (Noise(0x2f6e_2b1d), Band::default(), 0.0f32);
    let out = (0..samples(long)).map(|i| {
        let t = at(i);
        let n = noise.next();
        // Its crackle comes and goes, a grain at a time.
        if i % 140 == 0 {
            grain = noise.chance().powi(2);
        }
        let tap = (TAU * 210.0 * t).sin() * (t / 0.003).min(1.0) * (-t / 0.018).exp() * 0.5;
        tap + crisp.pass(n, 3_600.0, 1.2) * grain * swell(t, long, 0.05, 0.2) * 1.6
    });
    level(out.collect(), 0.4)
}

/// The till's scanner reading a price: one short high note, a little hollow.
fn beep() -> Vec<f32> {
    let long = 0.13;
    let tone = |i: usize| {
        let t = at(i);
        let edge = (t / 0.004).min(1.0) * ((long - t) / 0.012).clamp(0.0, 1.0);
        ((TAU * 2_093.0 * t).sin() + 0.28 * (TAU * 3.0 * 2_093.0 * t).sin()) * edge
    };
    level((0..samples(long)).map(tone).collect(), 0.3)
}

/// The toilet's button, the water rushing down and the last of it gurgling away; and a shower turned on and running, longer
/// than one lasts in the game (it isn't heard going round). Real ones (owner 2026-12-31: "nothing like a flush", "only a
/// hiss"; `tools/sons/banheiro.py`, THIRD_PARTY_NOTICES.md), like the steps' (mono, 16-bit, 24 kHz).
/// Real recorded empty-stomach rumble (CC0 1.0, Freesound #473989 by yrdn, THIRD_PARTY_NOTICES.md), mono 16-bit 24 kHz.
const STOMACH: &[u8] = include_bytes!("../../assets/stomach.raw");
const FLUSH: &[u8] = include_bytes!("../../assets/flush.raw");
const SHOWER: &[u8] = include_bytes!("../../assets/shower.raw");

fn recorded(raw: &[u8]) -> Vec<f32> {
    raw.as_chunks().0.iter().map(|&b| f32::from(i16::from_le_bytes(b)) / f32::from(i16::MAX)).collect()
}

fn stream() -> Vec<f32> {
    let (long, tail) = (2.6, 0.25);
    let (mut noise, mut hiss, mut body) = (Noise(0x9e37_79b9), Band::default(), Band::default());
    let mut raw: Vec<f32> = (0..samples(long + tail))
        .map(|_| {
            let n = noise.next();
            hiss.pass(n, 2_100.0, 0.9) * 0.45 + body.pass(n, 1_050.0, 1.0) * 0.4
        })
        .collect();
    let n = raw.len();
    for _ in 0..(430.0 * long) as usize {
        let (from, hz) = ((noise.chance() * n as f32) as usize, 700.0 + 1_900.0 * noise.chance().powi(2));
        let loud = 0.1 + 0.32 * noise.chance().powi(3);
        for (i, slot) in raw.iter_mut().skip(from).take(samples(0.03)).enumerate() {
            *slot += loud * bubble(at(i), hz, 0.006);
        }
    }
    level(looped(&raw, long), 0.26)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_is_heard_and_begins_and_ends_quietly() {
        for (which, sound) in all().iter().enumerate() {
            assert!(sound.iter().all(|s| s.is_finite() && s.abs() < 0.7), "{which}");
            let loud = (sound.iter().map(|s| s * s).sum::<f32>() / sound.len() as f32).sqrt();
            assert!(loud > 0.008, "{which}: {loud}");
            if which < Sound::Stream as usize {
                assert!(sound[0].abs() < 0.05 && sound[sound.len() - 1].abs() < 0.03, "{which}: a click");
            }
        }
    }

    #[test]
    fn the_stream_goes_on_with_no_seam() {
        for sound in [stream(), recorded(SHOWER)] {
            let step = |a: f32, b: f32| (a - b).abs();
            let most = sound.windows(2).map(|w| step(w[0], w[1])).fold(0.0, f32::max);
            assert!(step(sound[sound.len() - 1], sound[0]) <= most);
        }
    }

    #[test]
    fn a_shower_is_over_before_its_sound() {
        assert!(SHOWER.len() / 2 > 8 * RATE as usize);
    }

    /// Writes each as a .wav to listen to: `BODY_WAVS=<folder>`.
    #[test]
    #[ignore]
    fn wavs() {
        let Ok(folder) = std::env::var("BODY_WAVS") else { return };
        for (which, sound) in all().iter().enumerate() {
            let data: Vec<u8> = sound.iter().flat_map(|s| ((s * 32_767.0) as i16).to_le_bytes()).collect();
            let mut file = b"RIFF".to_vec();
            file.extend((36 + data.len() as u32).to_le_bytes());
            file.extend(b"WAVEfmt ");
            for v in [16u32, 1 | 1 << 16, RATE, RATE * 2, 2 | 16 << 16] {
                file.extend(v.to_le_bytes());
            }
            file.extend(b"data");
            file.extend((data.len() as u32).to_le_bytes());
            file.extend(data);
            std::fs::write(std::path::Path::new(&folder).join(format!("{which}.wav")), file).unwrap();
        }
    }
}
