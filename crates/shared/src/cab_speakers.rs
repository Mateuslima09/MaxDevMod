//! The player's own speakers in the cab (owner 2026-12-10: "put the speaker wherever I want in the cab and add
//! more: bass, mids, tweeters, coloured dots"), as the bridge carries them while they're placed in the cab itself:
//! the app ([`crate::HostBlock::speaker_dots`]) says which there are when placing starts, the plugin
//! ([`crate::PluginBlock::speaker_edit`]) says them back as the player moves, adds and takes them away.
//!
//! Each is a dot: what it plays ([`KIND_BASS`], [`KIND_MID`], [`KIND_TWEETER`]), where it is (cab space: the SDK's
//! head space, metres, x right, y up, z back; x = 0 the cab's middle) and how loud against the rest (dB).

use crate::seqlock::Plain;

/// The most speakers a cab can have (the host's `speakers::are_sound` takes no more).
pub const MOST_SPEAKERS: usize = 16;

/// A dot's kind: the bass (blue), the mids (green), the highs (red, a tweeter).
pub const KIND_BASS: u32 = 1;
pub const KIND_MID: u32 = 2;
pub const KIND_TWEETER: u32 = 3;

/// How loud a dot may be against the rest, either way (dB).
pub const MOST_LEVEL: f32 = 12.0;

/// One speaker.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SpeakerDot {
    pub at: [f32; 3],
    pub level: f32,
    pub kind: u32,
}

impl SpeakerDot {
    /// A kind there is, a place in a cab, a sensible level.
    pub fn is_sound(&self) -> bool {
        matches!(self.kind, KIND_BASS | KIND_MID | KIND_TWEETER)
            && self.at.iter().all(|v| v.is_finite() && v.abs() < 10.0)
            && self.level.is_finite()
            && self.level.abs() <= MOST_LEVEL
    }
}

/// The speakers as one side said them.
///
/// The app's ([`crate::HostBlock::speaker_dots`]): `session` 0 while not placing; a new number each time placing
/// starts (the plugin then takes these dots as they are), `count` of `dots`. The plugin's
/// ([`crate::PluginBlock::speaker_edit`]): the app's `session` it's placing in, `seq` one more on each change (the app
/// takes the dots when it changes), and `done` once the player has finished placing (the app ends the session).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SpeakerDots {
    pub session: u32,
    pub seq: u32,
    pub done: u32,
    pub count: u32,
    pub dots: [SpeakerDot; MOST_SPEAKERS],
}

// SAFETY: integers and floats in a `#[repr(C)]` struct: any mix of two values' bytes is a value (`Plain`'s
// contract); a mixed one is thrown away by the lock anyway.
unsafe impl Plain for SpeakerDots {}

impl SpeakerDots {
    /// The dots there are (no more than [`MOST_SPEAKERS`]).
    pub fn list(&self) -> &[SpeakerDot] {
        &self.dots[..(self.count as usize).min(MOST_SPEAKERS)]
    }

    /// `list` in `dots` (its first [`MOST_SPEAKERS`]).
    pub fn set_list(&mut self, list: &[SpeakerDot]) {
        let n = list.len().min(MOST_SPEAKERS);
        self.dots = [SpeakerDot::default(); MOST_SPEAKERS];
        self.dots[..n].copy_from_slice(&list[..n]);
        self.count = n as u32;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_keeps_no_more_than_a_cab_takes() {
        let dot = SpeakerDot { at: [0.5, 1.0, -0.4], level: 0.0, kind: KIND_MID };
        let mut dots = SpeakerDots::default();
        dots.set_list(&[dot; 20]);
        assert_eq!(dots.list().len(), MOST_SPEAKERS);
        dots.set_list(&[dot, dot]);
        assert_eq!(dots.list(), &[dot, dot]);
        assert!(dots.dots[2] == SpeakerDot::default());
        dots.count = 99;
        assert_eq!(dots.list().len(), MOST_SPEAKERS);
    }

    #[test]
    fn a_dot_is_sound_only_of_a_kind_in_a_cab() {
        let dot = SpeakerDot { at: [0.5, 1.0, -0.4], level: -3.0, kind: KIND_BASS };
        assert!(dot.is_sound());
        assert!(!SpeakerDot { kind: 0, ..dot }.is_sound());
        assert!(!SpeakerDot { kind: 4, ..dot }.is_sound());
        assert!(!SpeakerDot { at: [f32::NAN, 0.0, 0.0], ..dot }.is_sound());
        assert!(!SpeakerDot { at: [0.0, 20.0, 0.0], ..dot }.is_sound());
        assert!(!SpeakerDot { level: 30.0, ..dot }.is_sound());
    }
}
