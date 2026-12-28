//! Who is in the Convoy session the player is in, read from the game's own log (`game.log.txt` in the game's
//! Documents folder): the game writes `[MP] Game server joined.`, then one `[MP] <name> connected, client_id = N` per
//! player already there and per player who joins later, and `… disconnected, client_id = N` per player who leaves
//! (owner's test on a dedicated server, 2026-12-20). It does not write the server's name or number. Whoever opens the
//! Convoy on their own PC gets `[MP] Lobby created.` instead of the joined line, and their own name with `[you]` after
//! the number (owner's test with a friend, 2026-12-23); whoever joins that Convoy gets `[MP] Lobby joined.` (the wording
//! is in the game's program; the friend's MaxDevMod never searched for want of it, their report of 2026-12-23).
//!
//! First step of the multiplayer (`docs/multiplayer/ESTUDO.md`): two MaxDevMod players are in the same session when
//! each one is in the other's list. Reading the log changes nothing in the game. For now only the "Multijogador"
//! probe uses it, to log the list (the Launcher's admin screen, off by default).

use std::collections::BTreeMap;
use std::io::{Read, Seek, SeekFrom};
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// How often the log is read again.
const READ_EVERY: Duration = Duration::from_secs(2);

/// The session as the log tells it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Roster {
    /// In a Convoy session now (`Game server joined.`, `Lobby created.` for its host or `Lobby joined.` for their guests; or just
    /// `Session running.`, whatever came before; the session not left since).
    pub joined: bool,
    /// The other players in it, by their number in the session (`client_id`).
    pub players: BTreeMap<u32, String>,
    /// The player's own name in the session: the Steam name (the Convoy shows it, not the profile's: owner's test,
    /// 2026-12-20), set from Steam's `loginusers.vdf` by [`Follower`].
    pub me: Option<String>,
    /// The player's own number, when the game says which one is theirs (`[you]`). They are not in `players`.
    pub mine: Option<u32>,
    /// The game stopped writing its log (full of its mods' warnings): what it says of the session is old, or nothing.
    pub cut: bool,
}

/// What the game writes last in a log that got too big (the owner's, 2026-12-27: full a minute into the game, before
/// the Convoy, and the automatic mode never began).
const CUT: &str = "The log file exceeded its limit size";

/// The Convoy's clock (in-game minutes) out of the player's own (`game_time`) and the session's difference from it, and
/// None out of a session. The difference is 0 out of one, but also in one whose clock is the player's own (the friend's
/// PC, 2026-12-27: left the private room and the search never began): with the log `cut`, that can't be told, and the
/// clock goes as it is. Someone playing alone then only looks for a clock like theirs, and finds none.
pub fn clock(game_time: u32, offset: i32, cut: bool) -> Option<i64> {
    (offset != 0 || cut && game_time != 0).then(|| i64::from(game_time) + i64::from(offset))
}

impl Roster {
    /// Takes one line of the log.
    pub fn take(&mut self, line: &str) {
        if line.contains(CUT) {
            self.cut = true;
        }
        // `00:03:29.403 : [MP] MarcosAP connected, client_id = 76 `
        let Some((_, rest)) = line.split_once("[MP] ") else { return };
        let rest = rest.trim_end();
        if let Some((_, id)) = rest.rsplit_once(" disconnected, client_id = ") {
            if let Ok(id) = id.trim().parse::<u32>() {
                self.players.remove(&id);
            }
        } else if let Some((name, id)) = rest.rsplit_once(" connected, client_id = ") {
            if let Some(id) = id.trim().strip_suffix("[you]") {
                self.mine = id.trim().parse().ok();
                self.me = Some(name.to_owned());
            } else if let Ok(id) = id.trim().parse::<u32>() {
                self.players.insert(id, name.to_owned());
            }
        } else if rest.starts_with("Session started") {
            *self = Roster { me: self.me.take(), ..Roster::default() };
        } else if ["Game server joined", "Lobby created", "Lobby joined", "Session running"]
            .iter()
            .any(|said| rest.starts_with(said))
        {
            self.joined = true;
        } else if rest.starts_with("Session") || rest.starts_with("Kicked from lobby") {
            // Any other session line (closure requested, closing, closed, killed, creation failed): not in one any more.
            *self = Roster { me: self.me.take(), ..Roster::default() };
        }
    }

    /// The player's own number in the session, when the list has their name (the game may list only the others).
    pub fn my_id(&self) -> Option<u32> {
        if self.mine.is_some() {
            return self.mine;
        }
        let me = self.me.as_deref()?;
        self.players.iter().find(|(_, name)| name.as_str() == me).map(|(id, _)| *id)
    }

    /// The name to look for the others by, if they're to be looked for: in a session; in a private room (`by_code`)
    /// always, whatever the game's log says (owner, 2026-12-24: a friend's Convoy went unrecognised, and the room with
    /// it). The same with the game itself saying it's in a Convoy (`by_clock`: its session's clock, which needs no
    /// log). There it needn't be Steam's: without it (Steam's file not found) any will do.
    pub fn name_in(&self, by_code: bool, by_clock: bool) -> Option<String> {
        if by_code || by_clock {
            return Some(self.me.clone().unwrap_or_else(|| format!("Jogador {}", std::process::id() % 1000)));
        }
        self.me.clone().filter(|_| self.joined)
    }

    /// Whether `name` with number `id` is in this session.
    #[allow(dead_code)]
    pub fn has(&self, id: u32, name: &str) -> bool {
        self.joined && self.players.get(&id).is_some_and(|n| n == name)
    }
}

/// Follows the log as the game writes it: reads only what was added since the last time, starts over when the game
/// starts a new log (the file shorter than what was read).
pub struct Follower {
    path: PathBuf,
    read: u64,
    partial: String,
    roster: Roster,
    last: Option<Instant>,
}

impl Follower {
    pub fn new(path: PathBuf) -> Self {
        let me = westplay_setup::places::steam()
            .and_then(|steam| std::fs::read_to_string(steam.join("config").join("loginusers.vdf")).ok())
            .and_then(|vdf| steam_name(&vdf));
        Self { path, read: 0, partial: String::new(), roster: Roster { me, ..Roster::default() }, last: None }
    }

    /// The game's ETS2 log, when its Documents folder is found.
    pub fn ets2() -> Option<Self> {
        Some(Self::new(westplay_setup::places::game_documents()?.join("game.log.txt")))
    }

    /// The session as last read (before any reading, only the player's Steam name).
    pub fn roster(&self) -> &Roster {
        &self.roster
    }

    /// Reads what was added, at most every [`READ_EVERY`]; `Some` with the session when it changed.
    pub fn poll(&mut self) -> Option<&Roster> {
        if self.last.is_some_and(|at| at.elapsed() < READ_EVERY) {
            return None;
        }
        self.last = Some(Instant::now());
        let before = self.roster.clone();
        let mut file = std::fs::File::open(&self.path).ok()?;
        let len = file.metadata().ok()?.len();
        if len < self.read {
            self.read = 0;
            self.partial.clear();
            // A new log (the game started again): a new session, the same player.
            self.roster = Roster { me: self.roster.me.take(), ..Roster::default() };
        }
        file.seek(SeekFrom::Start(self.read)).ok()?;
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).ok()?;
        self.read += bytes.len() as u64;
        self.partial.push_str(&String::from_utf8_lossy(&bytes));
        // Only whole lines: the last one may still be being written.
        if let Some(end) = self.partial.rfind('\n') {
            let whole: String = self.partial.drain(..=end).collect();
            for line in whole.lines() {
                self.roster.take(line);
            }
        }
        // The game's last word may have no line end.
        if self.partial.contains(CUT) {
            self.roster.cut = true;
        }
        (self.roster != before).then_some(&self.roster)
    }
}

/// The Steam name of the account Steam last signed in (`"MostRecent" "1"`, else the latest `timestamp`), from
/// `Steam\config\loginusers.vdf`: `"PersonaName" "Motorista"`. Read on this PC only.
pub fn steam_name(vdf: &str) -> Option<String> {
    let value = |line: &str, key: &str| -> Option<String> {
        let rest = line.trim().strip_prefix(&format!("\"{key}\""))?.trim();
        Some(rest.strip_prefix('"')?.strip_suffix('"')?.to_owned())
    };
    let mut best: Option<(bool, u64, String)> = None;
    let mut cur: (bool, u64, Option<String>) = (false, 0, None);
    let mut flush = |cur: &mut (bool, u64, Option<String>)| {
        if let Some(name) = cur.2.take() {
            let candidate = (cur.0, cur.1, name);
            if best.as_ref().is_none_or(|b| (candidate.0, candidate.1) > (b.0, b.1)) {
                best = Some(candidate);
            }
        }
        *cur = (false, 0, None);
    };
    for line in vdf.lines() {
        if line.trim() == "}" {
            flush(&mut cur);
        } else if let Some(name) = value(line, "PersonaName") {
            cur.2 = Some(name);
        } else if let Some(v) = value(line, "MostRecent") {
            cur.0 = v == "1";
        } else if let Some(v) = value(line, "timestamp") {
            cur.1 = v.parse().unwrap_or(0);
        }
    }
    best.map(|b| b.2)
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOG: &str = "00:00:47.461 : Current profile saved.
00:03:28.616 : [MP] Session started.
00:03:28.637 : [MP] Game server joined.
00:03:29.403 : [MP] QRA. FELIPE (FONTANELLA) connected, client_id = 144
00:03:29.403 : [MP] MarcosAP connected, client_id = 76
00:03:30.138 : [MP] Session running.
00:04:19.027 : [MP] Henriqueyzx connected, client_id = 202
00:05:25.215 : [MP] MarcosAP disconnected, client_id = 76
00:07:00.630 : [MP] Xocolla GFM #017 | RBR EXPRESS connected, client_id = 64
";

    fn read(log: &str) -> Roster {
        let mut roster = Roster::default();
        log.lines().for_each(|line| roster.take(line));
        roster
    }

    #[test]
    fn reads_the_owners_session() {
        let roster = read(LOG);
        assert!(roster.joined);
        assert_eq!(roster.players.len(), 3);
        assert!(roster.has(144, "QRA. FELIPE (FONTANELLA)"));
        assert!(roster.has(64, "Xocolla GFM #017 | RBR EXPRESS"));
        assert!(!roster.has(76, "MarcosAP"), "he left");
        assert!(!roster.has(202, "Outro Nome"), "same number, other name");
    }

    /// The owner's own Convoy, opened on his PC for a friend (2026-12-23): it was taken as not being in a session.
    #[test]
    fn the_host_of_a_convoy_is_in_it() {
        let roster = read(
            "00:00:52.458 : [MP] Session started.
00:00:52.483 : [MP] Lobby created.
00:00:52.535 : [MP] Session running.
00:00:52.601 : [MP] Motorista connected, client_id = 1 [you]
00:05:59.411 : [MP] Amigo connected, client_id = 10 
",
        );
        assert!(roster.joined);
        assert_eq!((roster.me.as_deref(), roster.my_id()), (Some("Motorista"), Some(1)));
        assert_eq!(roster.players.into_iter().collect::<Vec<_>>(), [(10, "Amigo".to_owned())], "only the others");
    }

    /// A friend in the owner's Convoy: their search never began (their report, 2026-12-23).
    #[test]
    fn the_guest_of_a_friends_convoy_is_in_it() {
        let log = "00:01:10.100 : [MP] Session started.
00:01:10.200 : [MP] Lobby joined.
00:01:11.000 : [MP] Motorista connected, client_id = 1 
00:01:11.000 : [MP] Amigo connected, client_id = 10 [you]
";
        let roster = read(log);
        assert!(roster.joined);
        assert_eq!((roster.me.as_deref(), roster.players.len()), (Some("Amigo"), 1));
        assert!(roster.has(1, "Motorista"));
        // Another wording for the joining: running says it all the same.
        assert!(read("0 : [MP] Session started.\n0 : [MP] Session running.\n").joined);
        for left in ["Session closing.", "Session killed.", "Kicked from lobby."] {
            assert!(!read(&format!("{log}00:02:00.0 : [MP] {left}\n")).joined, "{left}");
        }
    }

    #[test]
    fn a_room_by_code_waits_for_no_session() {
        let mut roster = Roster { me: Some("Amigo".into()), ..Roster::default() };
        assert_eq!(roster.name_in(false, false), None);
        assert_eq!(roster.name_in(true, false).as_deref(), Some("Amigo"));
        assert_eq!(roster.name_in(false, true).as_deref(), Some("Amigo"), "the Convoy's clock says it");
        roster.joined = true;
        assert_eq!(roster.name_in(false, false).as_deref(), Some("Amigo"));
        assert!(Roster::default().name_in(true, false).is_some_and(|name| name.starts_with("Jogador ")));
    }

    #[test]
    fn reads_the_steam_name() {
        let one = r#""users"
{
	"7656"
	{
		"AccountName"		"x"
		"PersonaName"		"Motorista"
		"timestamp"		"17"
	}
}
"#;
        assert_eq!(steam_name(one).as_deref(), Some("Motorista"));
        let two = r#""users"
{
	"1"
	{
		"PersonaName"	"Old"
		"timestamp"	"99"
	}
	"2"
	{
		"PersonaName"	"Now"
		"MostRecent"	"1"
		"timestamp"	"5"
	}
}
"#;
        assert_eq!(steam_name(two).as_deref(), Some("Now"));
    }

    #[test]
    fn finds_the_players_own_number() {
        let mut roster = read(&format!("{LOG}00:08:00.0 : [MP] Motorista connected, client_id = 9 
00:09:00.0 : [MP] Session started.
00:09:01.0 : [MP] Motorista connected, client_id = 9 
"));
        roster.me = Some("Motorista".into());
        assert_eq!(roster.my_id(), Some(9));
        roster.me = Some("Outro".into());
        assert_eq!(roster.my_id(), None);
    }

    #[test]
    fn a_new_session_starts_empty() {
        let roster = read(&format!("{LOG}00:09:00.000 : [MP] Session started.\n"));
        assert!(!roster.joined);
        assert!(roster.players.is_empty());
    }

    #[test]
    fn outside_a_session_nobody_is_in_it() {
        let roster = read("00:00:01.000 : Current profile saved.\n");
        assert!(!roster.has(1, "x"));
    }

    #[test]
    fn the_convoys_clock_with_and_without_a_difference() {
        // The guest, and the one whose own clock is the session's: the same.
        assert_eq!(clock(10_000, 2_500, true), Some(12_500));
        assert_eq!(clock(12_500, 0, true), Some(12_500));
        assert_eq!(clock(12_500, 0, false), None, "the log tells they're in none");
        assert_eq!(clock(10_000, -400, false), Some(9_600));
        assert_eq!(clock(0, 0, true), None, "the game not begun");
    }

    #[test]
    fn a_log_the_game_stopped_writing_is_known() {
        assert!(!read(LOG).cut);
        assert!(read("********** The log file exceeded its limit size, truncated.\n").cut);
        let path = std::env::temp_dir().join(format!("maxdev-cheio-{}.txt", std::process::id()));
        std::fs::write(&path, "00:00:01.0 : start\n********** The log file exceeded its limit size, truncated.").unwrap();
        let mut follower = Follower::new(path.clone());
        assert_eq!(follower.poll().map(|r| (r.cut, r.joined)), Some((true, false)), "without a line end too");
        // The game started again.
        std::fs::write(&path, "0 : start\n").unwrap();
        follower.last = None;
        assert_eq!(follower.poll().map(|r| r.cut), Some(false));
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn follows_the_file_as_it_grows_and_restarts() {
        let dir = std::env::temp_dir().join(format!("maxdev-convoy-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("game.log.txt");
        std::fs::write(&path, "00:03:28.637 : [MP] Game server joined.\n00:03:29.4 : [MP] A connected, client_id = 1 \n00:03")
            .unwrap();
        let mut follower = Follower::new(path.clone());
        assert_eq!(follower.poll().map(|r| r.players.len()), Some(1));
        // The half-written line finished, and another player.
        let mut text = std::fs::read_to_string(&path).unwrap();
        text.push_str(":30.0 : [MP] B connected, client_id = 2 \n");
        std::fs::write(&path, text).unwrap();
        follower.last = None;
        assert_eq!(follower.poll().map(|r| r.players.len()), Some(2));
        // The game started again: a new, shorter log.
        follower.roster.me = Some("Motorista".into());
        std::fs::write(&path, "00:00:01.0 : start\n").unwrap();
        follower.last = None;
        assert_eq!(follower.poll().map(|r| r.joined), Some(false));
        assert_eq!(follower.roster.me.as_deref(), Some("Motorista"), "the Steam name kept");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

