//! The player's own speakers in each truck's cab (owner 2026-12-10: "put the speaker wherever I want in the cab
//! and add more: the bass, the mids and the tweeters; a blue dot the bass, a green one the mids, a red one the
//! tweeters"), in place of the ones speakers.rs places by hand or finds in the truck's parts.
//!
//! Each truck model keeps its own list ([`CabSpeakers::layouts`], by its SDK model id without `vehicle.`): what
//! each speaker plays ([`Kind`]), where it is (cab space, as speakers.rs's: the SDK's head space, metres, x right,
//! y up, z back, x = 0 the cab's middle) and how loud against the rest. They play as a car's system splits the
//! sound ([`to_speakers`]): the bass under 80 Hz from the bass units (both sides mixed, as a subwoofer), the mids
//! from 80 Hz to 3 kHz and the highs from 3 kHz from each side's own (a speaker left of the cab's middle the left
//! side's, right of it the right's, in the middle both). What a side has decides its bands: with no tweeter on a
//! side its mids play to the top, with no bass units anywhere the mids play from the bottom.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use westplay_shared::{KIND_BASS, KIND_MID, KIND_TWEETER, MOST_LEVEL, MOST_SPEAKERS, SpeakerDot};

use crate::speakers::{Channel, Speaker};

/// What a speaker plays.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    /// The bass (a woofer, a subwoofer): blue.
    Bass,
    /// The mids, the body of the sound and the voices: green.
    Mid,
    /// The highs (a tweeter): red.
    Tweeter,
}

/// One of the player's speakers.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CabSpeaker {
    pub kind: Kind,
    /// Where it is (cab space, metres).
    pub at: [f32; 3],
    /// How loud, against the rest (dB, [`MOST_LEVEL`] either way).
    #[serde(default)]
    pub level: f32,
}

/// Each truck model's own speakers, by its SDK model id without `vehicle.` (none: the truck's own, as speakers.rs
/// knows them).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CabSpeakers {
    pub layouts: BTreeMap<String, Vec<CabSpeaker>>,
}

/// A truck's key in [`CabSpeakers::layouts`]: its model id without `vehicle.`.
pub fn key(truck_id: &str) -> &str {
    truck_id.strip_prefix("vehicle.").unwrap_or(truck_id)
}

impl CabSpeakers {
    /// The player's speakers for this truck (its SDK model id, with or without `vehicle.`), if they placed their own:
    /// the sound ones, no more than a cab takes. An empty list is kept as placed: a cab without speakers is silent.
    pub fn of(&self, truck_id: &str) -> Option<Vec<CabSpeaker>> {
        self.layouts.get(key(truck_id)).map(|list| cleaned(list))
    }

    /// This truck's speakers placed (`None`: back to the truck's own).
    pub fn set(&mut self, truck_id: &str, list: Option<&[CabSpeaker]>) {
        let key = key(truck_id).to_owned();
        if key.is_empty() || key.len() > 64 {
            return;
        }
        match list {
            Some(list) => {
                self.layouts.insert(key, cleaned(list));
            }
            None => {
                self.layouts.remove(&key);
            }
        }
    }
}

impl CabSpeaker {
    /// A place in a cab and a sensible level.
    pub fn is_sound(&self) -> bool {
        self.dot().is_sound()
    }

    pub fn dot(&self) -> SpeakerDot {
        let kind = match self.kind {
            Kind::Bass => KIND_BASS,
            Kind::Mid => KIND_MID,
            Kind::Tweeter => KIND_TWEETER,
        };
        SpeakerDot { at: self.at, level: self.level, kind }
    }

    /// The speaker a dot is, if it's one of a kind there is.
    pub fn of_dot(dot: &SpeakerDot) -> Option<Self> {
        let kind = match dot.kind {
            KIND_BASS => Kind::Bass,
            KIND_MID => Kind::Mid,
            KIND_TWEETER => Kind::Tweeter,
            _ => return None,
        };
        dot.is_sound().then_some(Self { kind, at: dot.at, level: dot.level })
    }
}

/// The sound ones, no more than [`MOST_SPEAKERS`], each level within [`MOST_LEVEL`] (rounded to a tenth of a dB).
pub fn cleaned(list: &[CabSpeaker]) -> Vec<CabSpeaker> {
    list.iter()
        .map(|s| CabSpeaker { level: (s.level.clamp(-MOST_LEVEL, MOST_LEVEL) * 10.0).round() / 10.0, ..*s })
        .filter(CabSpeaker::is_sound)
        .take(MOST_SPEAKERS)
        .collect()
}

/// Where the bass hands over to the mids, and the mids to the highs (Hz): a car system's usual.
pub const BASS_TOP: f32 = 80.0;
pub const MID_TOP: f32 = 3000.0;
/// Within this of the cab's middle (metres), a mid or a tweeter plays both sides.
pub const MIDDLE: f32 = 0.15;

/// Which side's sound a speaker plays: the bass both (mixed, as a subwoofer); a mid or a tweeter its side of the
/// cab's middle, or near the middle both.
pub fn channel(speaker: &CabSpeaker) -> Channel {
    match speaker.kind {
        Kind::Bass => Channel::Both,
        _ if speaker.at[0] < -MIDDLE => Channel::Left,
        _ if speaker.at[0] > MIDDLE => Channel::Right,
        _ => Channel::Both,
    }
}

/// The player's speakers as the cab's sound plays them (speakers.rs's [`Speaker`]): each kind its band, its side's
/// sound, its level less 3 dB for each doubling of the speakers sharing its kind and side (so that four tweeters on
/// a side aren't four times as loud as one).
pub fn to_speakers(list: &[CabSpeaker]) -> Vec<Speaker> {
    let list = cleaned(list);
    let sides_meet = |a: Channel, b: Channel| a == b || a == Channel::Both || b == Channel::Both;
    let any = |kind: Kind, side: Channel| list.iter().any(|s| s.kind == kind && sides_meet(channel(s), side));
    let bass = list.iter().any(|s| s.kind == Kind::Bass);
    let mids = list.iter().any(|s| s.kind != Kind::Bass);
    list.iter()
        .map(|s| {
            let side = channel(s);
            let band = match s.kind {
                Kind::Bass => [0.0, if mids { BASS_TOP } else { 0.0 }],
                Kind::Mid => [if bass { BASS_TOP } else { 0.0 }, if any(Kind::Tweeter, side) { MID_TOP } else { 0.0 }],
                // A tweeter alone on its side (no mids there) plays what the mids would.
                Kind::Tweeter if any(Kind::Mid, side) => [MID_TOP, 0.0],
                Kind::Tweeter => [if bass { BASS_TOP } else { 0.0 }, 0.0],
            };
            let sharing = list.iter().filter(|o| o.kind == s.kind && channel(o) == side).count();
            let shared = if sharing > 1 { (-100.0 * (sharing as f32).log10()).round() / 10.0 } else { 0.0 };
            Speaker { band, level: s.level + shared, channel: side, at: s.at, delay: 0.0 }
        })
        .collect()
}

/// A truck's own speakers (speakers.rs's, or its parts') as dots to start placing from: each by what it plays (a top
/// at 200 Hz or under the bass, a bottom from 1.5 kHz the highs, the rest the mids), at 0 dB but a quiet fill's.
pub fn from_speakers(speakers: &[Speaker]) -> Vec<CabSpeaker> {
    speakers
        .iter()
        .map(|s| {
            let kind = if s.band[1] > 0.0 && s.band[1] <= 200.0 {
                Kind::Bass
            } else if s.band[0] >= 1500.0 {
                Kind::Tweeter
            } else {
                Kind::Mid
            };
            // The roof's pair of bass units at -6 dB each, the fills quieter: only a fill's own quiet is kept.
            let level = if s.level <= -8.0 { s.level.max(-MOST_LEVEL) } else { 0.0 };
            CabSpeaker { kind, at: s.at, level }
        })
        .take(MOST_SPEAKERS)
        .collect()
}

/// Speakers to start from in a truck whose own aren't known, around the driver's default head (cab space): a mid
/// low in each door, a tweeter high in each A-pillar and a bass unit in the roof, where the Scania S has them
/// against its head (speakers.rs's `SCANIA_S`).
pub fn starter(head: [f32; 3]) -> Vec<CabSpeaker> {
    let [_, y, z] = head;
    let at = |x: f32, dy: f32, dz: f32| [x, y + dy, z + dz];
    vec![
        CabSpeaker { kind: Kind::Mid, at: at(-1.065, -0.72, -0.60), level: 0.0 },
        CabSpeaker { kind: Kind::Mid, at: at(1.065, -0.72, -0.60), level: 0.0 },
        CabSpeaker { kind: Kind::Tweeter, at: at(-1.015, 0.05, -0.97), level: 0.0 },
        CabSpeaker { kind: Kind::Tweeter, at: at(1.015, 0.05, -0.97), level: 0.0 },
        CabSpeaker { kind: Kind::Bass, at: at(0.0, 1.0, -0.30), level: 0.0 },
    ]
}

/// The hotel room's computer's (owner 2026-12-31): one each side of its monitor, from the monitor's middle.
pub fn beside_monitor() -> Vec<CabSpeaker> {
    let one = |kind, x: f32, y: f32| CabSpeaker { kind, at: [x, y, 0.05], level: 0.0 };
    vec![
        one(Kind::Mid, -0.42, -0.15),
        one(Kind::Mid, 0.42, -0.15),
        one(Kind::Tweeter, -0.42, -0.05),
        one(Kind::Tweeter, 0.42, -0.05),
        one(Kind::Bass, 0.0, -0.6),
    ]
}

/// What the Launcher's "Som da cabine" shows of the truck played: which it is, where the driver's head is by
/// default (cab space), its own speakers as dots (or, `known` false, [`starter`]'s) and the player's, if placed.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CabStatus {
    pub truck_id: String,
    pub truck_name: String,
    pub head: [f32; 3],
    pub own: Vec<CabSpeaker>,
    pub known: bool,
    pub placed: Option<Vec<CabSpeaker>>,
    /// Being placed in the cab itself right now.
    pub placing: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(kind: Kind, x: f32) -> CabSpeaker {
        CabSpeaker { kind, at: [x, 1.0, -0.5], level: 0.0 }
    }

    #[test]
    fn a_two_way_pair_and_a_sub_split_as_a_car_system() {
        let list =
            [s(Kind::Mid, -1.0), s(Kind::Mid, 1.0), s(Kind::Tweeter, -1.0), s(Kind::Tweeter, 1.0), s(Kind::Bass, 0.4)];
        let out = to_speakers(&list);
        assert_eq!(out.len(), 5);
        assert_eq!((out[0].band, out[0].channel), ([BASS_TOP, MID_TOP], Channel::Left));
        assert_eq!((out[1].band, out[1].channel), ([BASS_TOP, MID_TOP], Channel::Right));
        assert_eq!((out[2].band, out[2].channel), ([MID_TOP, 0.0], Channel::Left));
        assert_eq!((out[3].band, out[3].channel), ([MID_TOP, 0.0], Channel::Right));
        // The bass both sides, wherever it is.
        assert_eq!((out[4].band, out[4].channel), ([0.0, BASS_TOP], Channel::Both));
        assert!(out.iter().all(|o| o.level == 0.0 && o.delay == 0.0));
        assert!(crate::speakers::are_sound(&out));
    }

    #[test]
    fn what_a_side_has_decides_its_bands() {
        // No bass anywhere: the mids from the bottom. No tweeter on the right: its mid to the top.
        let out = to_speakers(&[s(Kind::Mid, -1.0), s(Kind::Mid, 1.0), s(Kind::Tweeter, -1.0)]);
        assert_eq!(out[0].band, [0.0, MID_TOP]);
        assert_eq!(out[1].band, [0.0, 0.0]);
        assert_eq!(out[2].band, [MID_TOP, 0.0]);
        // A tweeter in the middle plays both sides: both mids hand over to it.
        let out = to_speakers(&[s(Kind::Mid, -1.0), s(Kind::Mid, 1.0), s(Kind::Tweeter, 0.05)]);
        assert_eq!((out[0].band, out[1].band), ([0.0, MID_TOP], [0.0, MID_TOP]));
        assert_eq!(out[2].channel, Channel::Both);
        // Only bass: all of it, with nothing above.
        assert_eq!(to_speakers(&[s(Kind::Bass, 0.0)])[0].band, [0.0, 0.0]);
        // A tweeter alone: the mids' band too.
        assert_eq!(to_speakers(&[s(Kind::Bass, 0.0), s(Kind::Tweeter, 1.0)])[1].band, [BASS_TOP, 0.0]);
    }

    #[test]
    fn speakers_sharing_a_job_are_quieter_each() {
        let out = to_speakers(&[s(Kind::Tweeter, -1.0), s(Kind::Tweeter, -0.8), s(Kind::Tweeter, 1.0)]);
        assert_eq!((out[0].level, out[1].level, out[2].level), (-3.0, -3.0, 0.0));
        let out = to_speakers(&[CabSpeaker { level: 4.0, ..s(Kind::Bass, 0.0) }]);
        assert_eq!(out[0].level, 4.0);
    }

    #[test]
    fn unsound_speakers_and_too_many_are_left_out() {
        let mut list = vec![s(Kind::Mid, 0.5); 20];
        list[0].at[1] = f32::NAN;
        list[1].level = 40.0;
        let kept = cleaned(&list);
        assert_eq!(kept.len(), MOST_SPEAKERS);
        assert_eq!(kept[0].level, MOST_LEVEL, "a level too high is brought down, not dropped");
        assert!(kept.iter().all(CabSpeaker::is_sound));
    }

    #[test]
    fn each_truck_keeps_its_own_and_can_go_back_to_the_trucks() {
        let mut all = CabSpeakers::default();
        assert_eq!(all.of("vehicle.scania.s_2016"), None);
        all.set("vehicle.scania.s_2016", Some(&[s(Kind::Bass, 0.0)]));
        assert_eq!(all.of("scania.s_2016").unwrap().len(), 1);
        assert_eq!(all.layouts.keys().collect::<Vec<_>>(), ["scania.s_2016"]);
        all.set("vehicle.scania.s_2016", Some(&[]));
        assert_eq!(all.of("scania.s_2016"), Some(vec![]), "an empty cab is kept: silent");
        all.set("scania.s_2016", None);
        assert_eq!(all.of("scania.s_2016"), None);
    }

    #[test]
    fn the_trucks_own_become_dots_by_what_they_play() {
        let own = from_speakers(crate::speakers::in_truck("scania.s_2016").unwrap());
        let kinds: Vec<Kind> = own.iter().map(|s| s.kind).collect();
        assert_eq!(kinds, [Kind::Mid, Kind::Mid, Kind::Tweeter, Kind::Tweeter, Kind::Bass, Kind::Bass]);
        assert!(own.iter().all(|s| s.level == 0.0));
        // Placed back as they were, they split as the truck's own: the doors 80 Hz up, the pillars the highs.
        let again = to_speakers(&own);
        assert_eq!(again[0].band, [BASS_TOP, MID_TOP]);
        assert_eq!(again[2].band, [MID_TOP, 0.0]);
        assert_eq!(again[4].band, [0.0, BASS_TOP]);
    }

    #[test]
    fn the_starter_is_a_two_way_pair_and_a_sub_around_the_head() {
        let list = starter([-0.683, 1.41, 0.384]);
        assert_eq!(list.len(), 5);
        assert!(list.iter().all(CabSpeaker::is_sound));
        let s = crate::speakers::in_truck("scania.s_2016").unwrap();
        // The door's where the Scania S's is.
        assert!((list[0].at[1] - s[0].at[1]).abs() < 0.02 && (list[0].at[2] - s[0].at[2]).abs() < 0.02);
    }

    #[test]
    fn dots_go_both_ways() {
        let speaker = CabSpeaker { kind: Kind::Tweeter, at: [0.9, 1.4, -0.6], level: -2.5 };
        assert_eq!(CabSpeaker::of_dot(&speaker.dot()), Some(speaker));
        assert_eq!(CabSpeaker::of_dot(&SpeakerDot { kind: 7, ..speaker.dot() }), None);
    }

    #[test]
    fn the_settings_read_as_written_and_a_bad_one_is_skipped() {
        let json =
            r#"{"layouts":{"daf.xd":[{"kind":"bass","at":[0,2,0]},{"kind":"tweeter","at":[1,1.5,-0.8],"level":-3}]}}"#;
        let read: CabSpeakers = serde_json::from_str(json).unwrap();
        let list = read.of("vehicle.daf.xd").unwrap();
        assert_eq!(list[0], CabSpeaker { kind: Kind::Bass, at: [0.0, 2.0, 0.0], level: 0.0 });
        assert_eq!(list[1].level, -3.0);
        let again: CabSpeakers = serde_json::from_str(&serde_json::to_string(&read).unwrap()).unwrap();
        assert_eq!(again, read);
    }
}
