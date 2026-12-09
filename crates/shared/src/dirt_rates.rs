//! How fast the dirt builds in each situation (owner 2026-12-09: "um controle deslizante por situação, Mais devagar
//! à esquerda, Mais rápido à direita", and presets like the game's graphics options: Leve, Realista, Intenso, Teste
//! and Personalizado). Each situation has a step: 0 is the Realistic pace, every [`STEPS_PER_DOUBLING`] steps twice as
//! fast (or half as fast below 0). A preset is a set of steps; moving any slider makes it Personalizado, keeping them.
//! The engine sends the steps in force to the plugin in [`crate::HostBlock::dirt_rates`], and how long the ground
//! stays muddy after the rain stops in [`crate::HostBlock::dirt_mud_after`].

/// One situation the dirt has its own pace in, by its place in the steps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum DirtSituation {
    /// Dry asphalt and concrete: a thin film of dust and soot.
    AsphaltDry = 0,
    /// Wet asphalt (raining or just after): the grey spray of water and road soot.
    AsphaltWet = 1,
    /// Dry earth, gravel and grass: dust.
    EarthDry = 2,
    /// Wet earth, gravel and grass: mud.
    EarthWet = 3,
    /// Mud roads and puddles (the map's mud), wet: heavy mud.
    Mud = 4,
    /// The rain rinsing it (the loose dust off, the mud softened).
    RainRinse = 5,
    /// The wash at a gas station (the gradual one).
    Wash = 6,
    /// The dirt drying after it got wet.
    Drying = 7,
}

pub const SITUATIONS: usize = 8;
/// The slowest and fastest steps: a quarter of the Realistic pace up to about 12 times it (Teste's).
pub const STEP_MIN: i8 = -10;
pub const STEP_MAX: i8 = 18;
pub const STEPS_PER_DOUBLING: f32 = 5.0;

/// How long the ground stays muddy after the rain stops, in the game's minutes: the most a slider takes.
pub const MUD_AFTER_MAX_MIN: u16 = 600;

/// The pace a step gives, against the Realistic one (1.0).
pub fn factor(step: i8) -> f32 {
    2f32.powf(f32::from(step.clamp(STEP_MIN, STEP_MAX)) / STEPS_PER_DOUBLING)
}

/// The steps as the bridge carries them: four a word, each a byte (two's complement), in [`DirtSituation`]'s order.
pub fn pack(steps: [i8; SITUATIONS]) -> [u32; 2] {
    let word = |part: &[i8]| part.iter().enumerate().fold(0u32, |w, (i, s)| w | u32::from(*s as u8) << (8 * i));
    [word(&steps[..4]), word(&steps[4..])]
}

/// The other way round ([`pack`]); each step held within [`STEP_MIN`]..=[`STEP_MAX`].
pub fn unpack(words: [u32; 2]) -> [i8; SITUATIONS] {
    std::array::from_fn(|i| ((words[i / 4] >> (8 * (i % 4))) as u8 as i8).clamp(STEP_MIN, STEP_MAX))
}

/// [`crate::HostBlock::dirt_mud_after`]: the minutes, marked as set (an older engine leaves it 0: the default then).
pub const MUD_AFTER_SET: u32 = 1 << 31;

pub fn pack_mud_after(minutes: u16) -> u32 {
    MUD_AFTER_SET | u32::from(minutes.min(MUD_AFTER_MAX_MIN))
}

/// The minutes, if the engine set them.
pub fn unpack_mud_after(word: u32) -> Option<u16> {
    (word & MUD_AFTER_SET != 0).then(|| (word & 0xFFFF).min(u32::from(MUD_AFTER_MAX_MIN)) as u16)
}

/// The dirt's level, as the phone chooses it (`settings.dirt_intensity`).
pub const LEVEL_OFF: u8 = 0;
pub const LEVEL_LIGHT: u8 = 1;
pub const LEVEL_REALISTIC: u8 = 2;
pub const LEVEL_INTENSE: u8 = 3;
pub const LEVEL_TEST: u8 = 4;
pub const LEVEL_CUSTOM: u8 = 5;

/// A preset's steps and minutes of mud after the rain (`None`: Off or Personalizado, which have none of their own).
/// Leve, Intenso and Teste keep the pace the single levels had before (0.12, 0.65 and 3.0 against Realistic's 0.28: -6,
/// +6 and +17 steps), the rain rinsing as fast as they dirty, as it did.
pub fn preset(level: u8) -> Option<([i8; SITUATIONS], u16)> {
    let all = |dirty: i8, rinse: i8, wash: i8, drying: i8| [dirty, dirty, dirty, dirty, dirty, rinse, wash, drying];
    match level {
        LEVEL_LIGHT => Some((all(-6, 0, 3, 0), 45)),
        LEVEL_REALISTIC => Some((all(0, 0, 0, 0), 90)),
        LEVEL_INTENSE => Some((all(6, 6, 0, -2), 180)),
        LEVEL_TEST => Some((all(17, 17, 10, 5), 10)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_go_through_the_bridge_unchanged() {
        let steps = [-10, -1, 0, 1, 5, 17, 18, -6];
        assert_eq!(unpack(pack(steps)), steps);
        assert_eq!(unpack([0, 0]), [0; SITUATIONS]);
    }

    #[test]
    fn five_steps_double_the_pace() {
        assert!((factor(0) - 1.0).abs() < 1e-6);
        assert!((factor(5) - 2.0).abs() < 1e-5);
        assert!((factor(-10) - 0.25).abs() < 1e-5);
        assert_eq!(factor(100), factor(STEP_MAX));
    }

    #[test]
    fn the_presets_keep_the_old_levels_pace() {
        let realistic = 0.28;
        for (level, old) in [(LEVEL_LIGHT, 0.12), (LEVEL_INTENSE, 0.65), (LEVEL_TEST, 3.0)] {
            let (steps, _) = preset(level).unwrap();
            let pace = realistic * factor(steps[DirtSituation::EarthDry as usize]);
            assert!((pace - old).abs() / old < 0.06, "level {level}: {pace} vs {old}");
        }
        assert!(preset(LEVEL_OFF).is_none() && preset(LEVEL_CUSTOM).is_none());
    }

    #[test]
    fn mud_after_is_known_only_when_set() {
        assert_eq!(unpack_mud_after(0), None);
        assert_eq!(unpack_mud_after(pack_mud_after(90)), Some(90));
        assert_eq!(unpack_mud_after(pack_mud_after(9999)), Some(MUD_AFTER_MAX_MIN));
        assert_eq!(unpack_mud_after(pack_mud_after(0)), Some(0));
    }
}
