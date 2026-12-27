//! What the game's screen says of the Convoy's multiplayer (owner 2026-12-23: "algo visual para falar que conectou, que
//! deu certo … hoje a gente é no escuro"): looking for the others, someone connected, someone left. One at a time, a few
//! seconds each, over the voice card's slot in the bridge (`westplay_shared::Talkers::set_notice`), at the top of the screen.
//! The looking is told for as long as [`LOOKING_FOR`] (owner 2026-12-24: 20 or 30 s), then that no one was found; the
//! search goes on all the same, so a friend who comes later is told as found.

use std::collections::{BTreeMap, VecDeque};
use std::time::{Duration, Instant};

use westplay_shared::Notice;

/// How long each stays.
const SHOWN_FOR: Duration = Duration::from_secs(6);
/// How long the looking is told: two players in the room find each other in 12 to 17 s.
const LOOKING_FOR: Duration = Duration::from_secs(30);
/// Someone whose link drops is told as gone only after this: a link made again meanwhile says nothing.
const GONE_AFTER: Duration = Duration::from_secs(8);

#[derive(Default)]
pub struct Notices {
    /// Who's known to be linked, and when they were last seen so.
    known: BTreeMap<String, Instant>,
    /// When the looking began to be told, and whether it's still so.
    looking: Option<(Instant, bool)>,
    waiting: VecDeque<(Notice, String)>,
    showing: Option<(Notice, String, Instant)>,
}

impl Notices {
    /// The player asked to look again (the Launcher's button): told from the start.
    pub fn again(&mut self) {
        *self = Self::default();
    }

    /// What to show now. `looking`: the multiplayer on, in a session; `linked`: who the player is linked with. Call it
    /// only while the game is played (not in a menu or loading, when the card is hidden).
    pub fn tick(&mut self, now: Instant, looking: bool, linked: &[String]) -> Option<(Notice, String)> {
        if !looking {
            *self = Self::default();
            return None;
        }
        let (since, telling) = self.looking.get_or_insert((now, true));
        if *telling && !linked.is_empty() {
            *telling = false;
        } else if *telling && now.duration_since(*since) >= LOOKING_FOR {
            *telling = false;
            self.waiting.push_back((Notice::NotFound, String::new()));
        }
        let telling = *telling;
        for name in linked {
            if self.known.insert(name.clone(), now).is_none() {
                // Found: no more use in saying no one was.
                self.waiting.retain(|(kind, _)| *kind != Notice::NotFound);
                self.showing.take_if(|(kind, ..)| *kind == Notice::NotFound);
                self.waiting.push_back((Notice::Connected, name.clone()));
            }
        }
        let waiting = &mut self.waiting;
        self.known.retain(|name, seen| {
            let here = now.duration_since(*seen) < GONE_AFTER;
            if !here {
                waiting.push_back((Notice::Left, name.clone()));
            }
            here
        });
        self.showing.take_if(|(_, _, since)| now.duration_since(*since) >= SHOWN_FOR);
        if self.showing.is_none() {
            self.showing = self.waiting.pop_front().map(|(kind, name)| (kind, name, now));
        }
        match &self.showing {
            Some((kind, name, _)) => Some((*kind, name.clone())),
            None => telling.then(|| (Notice::Searching, String::new())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_says_looking_then_connected_then_left() {
        let mut notices = Notices::default();
        let start = Instant::now();
        let at = |s: u64| start + Duration::from_secs(s);
        let ana = ["Ana".to_owned()];
        assert_eq!(notices.tick(at(0), false, &[]), None);
        assert_eq!(notices.tick(at(1), true, &[]), Some((Notice::Searching, String::new())));
        assert_eq!(notices.tick(at(2), true, &ana), Some((Notice::Connected, "Ana".into())), "at once, over the looking");
        assert_eq!(notices.tick(at(9), true, &ana), None, "once only");
        assert_eq!(notices.tick(at(11), true, &[]), None, "a link that drops and comes back says nothing");
        assert_eq!(notices.tick(at(12), true, &ana), None);
        assert_eq!(notices.tick(at(21), true, &[]), Some((Notice::Left, "Ana".into())));
        assert_eq!(notices.tick(at(30), true, &[]), None);
        assert_eq!(notices.tick(at(31), true, &ana), Some((Notice::Connected, "Ana".into())), "back");
    }

    #[test]
    fn no_one_in_half_a_minute_is_told_once_and_a_friend_later_still() {
        let mut notices = Notices::default();
        let start = Instant::now();
        let at = |s: u64| start + Duration::from_secs(s);
        let looking = Some((Notice::Searching, String::new()));
        assert_eq!(notices.tick(at(0), true, &[]), looking);
        assert_eq!(notices.tick(at(29), true, &[]), looking);
        assert_eq!(notices.tick(at(30), true, &[]), Some((Notice::NotFound, String::new())));
        assert_eq!(notices.tick(at(37), true, &[]), None);
        assert_eq!(notices.tick(at(90), true, &["Ana".to_owned()]), Some((Notice::Connected, "Ana".into())));
        notices.again();
        assert_eq!(notices.tick(at(100), true, &[]), looking);
    }

    #[test]
    fn two_at_once_are_told_one_after_the_other_and_off_forgets() {
        let mut notices = Notices::default();
        let start = Instant::now();
        let at = |s: u64| start + Duration::from_secs(s);
        let two = ["Ana".to_owned(), "Bia".to_owned()];
        assert_eq!(notices.tick(at(0), true, &two), Some((Notice::Connected, "Ana".into())));
        assert_eq!(notices.tick(at(6), true, &two), Some((Notice::Connected, "Bia".into())));
        assert_eq!(notices.tick(at(7), false, &[]), None);
        assert_eq!(notices.tick(at(8), true, &[]), Some((Notice::Searching, String::new())), "a new session, from the start");
    }
}
