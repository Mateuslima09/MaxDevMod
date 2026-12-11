//! Placing the truck's speakers in the cab itself (owner 2026-12-10: "I look inside the cab and put the dots where I
//! want the sound to come from, with the mouse"): the app's side of it. It starts a session with the speakers there
//! are (the bridge's `HostBlock::speaker_dots`), the plugin draws them over the cab and moves, adds and takes them
//! away as the player does (crates/plugin speaker_place.rs), saying them back (`PluginBlock::speaker_edit`); the
//! cab's sound plays them as they are at once, and they're kept in the settings (`cab_layout`) a moment after the
//! player stops changing them, and when they finish.

use std::time::{Duration, Instant};

use westplay_shared::{HostBlock, PluginBlock, SpeakerDots};

use crate::cab_layout::CabSpeaker;

/// Kept this long after the last change (not on every move of a dot being dragged).
const KEEP_AFTER: Duration = Duration::from_millis(1200);

/// A session of placing in one truck.
#[derive(Debug)]
pub struct Placing {
    pub session: u32,
    /// The truck's SDK model id.
    pub truck: String,
    pub list: Vec<CabSpeaker>,
    seen: u32,
    /// Changed since last kept, and when last.
    unkept: Option<Instant>,
}

/// What came of the plugin's latest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Said {
    Nothing,
    /// The speakers changed (in [`Placing::list`]).
    Changed,
    /// The player finished placing.
    Done,
}

/// A session number not 0, unlike the last.
pub fn next_session(last: u32) -> u32 {
    // From the clock, so a session of an app started again isn't one the plugin had (it keeps its dots then).
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u32);
    let next = now | 1;
    if next == last { next.wrapping_add(2) } else { next }
}

impl Placing {
    /// Starts placing `list` in the truck `truck`: the plugin's told (`host`).
    pub fn start(host: &HostBlock, session: u32, truck: &str, list: Vec<CabSpeaker>) -> Self {
        let mut dots = SpeakerDots { session, ..Default::default() };
        dots.set_list(&list.iter().map(CabSpeaker::dot).collect::<Vec<_>>());
        host.speaker_dots.write(&dots);
        Self { session, truck: truck.to_owned(), list, seen: 0, unkept: None }
    }

    /// Takes the plugin's latest (`plugin`), if of this session and new.
    pub fn take(&mut self, plugin: &PluginBlock, now: Instant) -> Said {
        let Some(edit) = plugin.speaker_edit.read() else { return Said::Nothing };
        self.take_dots(&edit, now)
    }

    fn take_dots(&mut self, edit: &SpeakerDots, now: Instant) -> Said {
        if edit.session != self.session || edit.seq == self.seen {
            return Said::Nothing;
        }
        self.seen = edit.seq;
        let list: Vec<CabSpeaker> = edit.list().iter().filter_map(CabSpeaker::of_dot).collect();
        let changed = list != self.list;
        if changed {
            self.list = list;
            self.unkept = Some(now);
        }
        if edit.done != 0 {
            Said::Done
        } else if changed {
            Said::Changed
        } else {
            Said::Nothing
        }
    }

    /// Whether to keep the speakers now: changed, and not again for a moment. Once said, kept.
    pub fn due(&mut self, now: Instant) -> bool {
        let due = self.unkept.is_some_and(|at| now.saturating_duration_since(at) >= KEEP_AFTER);
        if due {
            self.unkept = None;
        }
        due
    }

    /// Ends placing: the plugin's told.
    pub fn stop(self, host: &HostBlock) {
        host.speaker_dots.write(&SpeakerDots::default());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cab_layout::Kind;
    use westplay_shared::{KIND_TWEETER, SpeakerDot};

    fn placing() -> Placing {
        let list = vec![CabSpeaker { kind: Kind::Mid, at: [-1.0, 0.7, -0.2], level: 0.0 }];
        Placing { session: 7, truck: "scania.s_2016".into(), list, seen: 0, unkept: None }
    }

    #[test]
    fn takes_the_plugins_dots_of_its_session_once_and_keeps_them_after_a_moment() {
        let mut p = placing();
        let t = Instant::now();
        let dot = SpeakerDot { at: [1.0, 1.5, -0.9], level: -2.0, kind: KIND_TWEETER };
        let mut edit = SpeakerDots { session: 7, seq: 1, ..Default::default() };
        edit.set_list(&[dot]);
        assert_eq!(p.take_dots(&edit, t), Said::Changed);
        assert_eq!(p.list, [CabSpeaker { kind: Kind::Tweeter, at: dot.at, level: -2.0 }]);
        // The same again: nothing.
        assert_eq!(p.take_dots(&edit, t), Said::Nothing);
        // Another session's: nothing.
        assert_eq!(p.take_dots(&SpeakerDots { session: 8, seq: 5, ..edit }, t), Said::Nothing);
        assert!(!p.due(t + Duration::from_millis(500)));
        assert!(p.due(t + KEEP_AFTER));
        assert!(!p.due(t + KEEP_AFTER * 2), "kept once");
        // Done.
        assert_eq!(p.take_dots(&SpeakerDots { seq: 2, done: 1, ..edit }, t), Said::Done);
    }

    #[test]
    fn a_dot_of_no_kind_is_left_out() {
        let mut p = placing();
        let mut edit = SpeakerDots { session: 7, seq: 3, ..Default::default() };
        edit.set_list(&[SpeakerDot { at: [0.0, 1.0, 0.0], level: 0.0, kind: 9 }]);
        assert_eq!(p.take_dots(&edit, Instant::now()), Said::Changed);
        assert!(p.list.is_empty());
    }

    #[test]
    fn a_session_is_never_0_nor_the_last() {
        let a = next_session(0);
        assert_ne!(a, 0);
        assert_ne!(next_session(a), a);
    }
}
