//! The multiplayer's network (`docs/multiplayer/ESTUDO.md`): MaxDevMod players in a Convoy session find each other
//! with no server of ours, then talk straight to each other.
//!
//! - **Finding** (step 2): each joins one room on the BitTorrent DHT (`distributed-topic-tracker`), and says hello
//!   in it over `iroh-gossip` every few seconds with its Steam name and its node's key. Whoever hears a name checks
//!   it in its own list of the session (`convoy::Roster`): only those in it are in the same server.
//! - **Talking** (step 3): two players of the same session link directly (iroh: straight between the PCs, through
//!   n0's free relays when a network blocks that; the lower key dials) and send each other, as datagrams, where
//!   they are (10 times a second) and their sound (`voice.rs`: as loud as they are near, from their side, only
//!   the nearest: 5 to 20, the player's choice).
//!
//! - **PX radio** (owner 2026-12-22): with the radio's talk key held, the voice goes over it instead, to every linked
//!   player whatever the distance, with its channel; only who has the radio on that channel plays it (`Heard`). One
//!   speaks at a time: while someone does, the others' presses wait for the channel (`Air`).
//!
//! - **Private rooms** (owner 2026-12-21): with a code (and a password, if they want one) the players join a room of
//!   their own instead, whose topic and secret come from both: without them no one finds it, and only its players are
//!   seen and heard. There the names needn't match the session's list, but a player who is plainly in another
//!   session (the two lists have no one in common) is still left out.
//!
//! For now only behind the probes (the Launcher's admin screen, off by default): "Multijogador (Convoy)" joins the
//! room; "Jogador de teste" adds a fake player in this same Launcher, named after a real player of the session,
//! that walks around the player and says back what they say, so the owner can test alone (he has no second PC); it
//! leaves by itself while a real player is linked, and no other Launcher in the room minds it.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use distributed_topic_tracker::{AutoDiscoveryGossip, Config, RecordPublisher, TopicId};
use iroh::EndpointId;
use iroh::endpoint::Connection;
use iroh_gossip::Event;

use crate::mic::{Mic, Said, Talk};
use crate::voice::{self, Mixer};
use westplay_shared::radio::link::{Link, Radio, Watch};
use westplay_shared::radio::voice::{farther, hiss_amount, hiss_of};

/// The room every MaxDevMod player in a Convoy of ETS2 joins (the session itself is checked by name afterwards).
const ROOM: &str = "maxdevmod-convoy-ets2-v1";
/// The room's shared secret (the DHT's records are encrypted with it: only MaxDevMod reads them).
const ROOM_SECRET: &[u8] = b"maxdevmod-convoy-v1";
/// The direct link's protocol.
const ALPN: &[u8] = b"maxdevmod/mp/1";
/// How often a node says hello, and sends where it is.
const HELLO_EVERY: Duration = Duration::from_secs(3);
const PLACE_EVERY: Duration = Duration::from_millis(100);
const MARKED_EVERY: Duration = Duration::from_secs(1);
/// Over HTTPS (`web_find`): how often a node leaves its note again, and reads those of the players not linked yet.
const NOTE_EVERY: Duration = Duration::from_secs(120);
const NOTES_READ_EVERY: Duration = Duration::from_secs(5);
/// The player's voice goes to those within this (metres): past 45 m it isn't heard (`voice::gain_at`), and one copy
/// goes to each, so with many players this keeps the upload to who hears it. A margin for where they were last said to be.
const VOICE_WITHIN: f64 = 70.0;
/// The fake player's walk around the player: how far, and how fast it goes round (radians a second).
const FAKE_RADIUS: f64 = 8.0;
const FAKE_TURN: f64 = 0.2;
/// How far the player may go from the fake player's spot before it moves to them (metres).
const FAKE_MOVES_PAST: f64 = 300.0;

/// The channel the fake player's PX radio is on (the radio's own first one): on another, no one answers.
const FAKE_CHANNEL: u8 = 19;
/// The PX radio at its volume's most against a voice nearby at its loudest.
const RADIO_LOUD: f32 = 0.5;
/// The end of a stretch on the radio is said this many times (a datagram may be lost).
const END_TIMES: usize = 3;
/// The frames that still go over the radio after its key's let go: the end of the word.
const RADIO_TAIL: u32 = 5;

/// Counts since the Launcher started (the network test below waits on them).
pub static FOUND: AtomicUsize = AtomicUsize::new(0);
pub static LINKED: AtomicUsize = AtomicUsize::new(0);
pub static PLACES_HEARD: AtomicUsize = AtomicUsize::new(0);

/// A private room: its code (as [`crate::settings::MultiplayerSettings::private_room`] cleans it) and password (may
/// be empty).
#[derive(Clone, PartialEq, Eq)]
pub struct PrivateRoom {
    pub code: String,
    pub password: String,
}

// Neither goes into a log.
impl std::fmt::Debug for PrivateRoom {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("PrivateRoom")
    }
}

/// Turns of the hash between a code with its password and the room's keys: each guess of a password costs them.
const ROOM_TURNS: u32 = 200_000;

/// The room's name on the DHT and its secret: everyone's, or a private one's, out of its code and password.
fn room_keys(private: Option<&PrivateRoom>) -> (String, Vec<u8>) {
    let Some(PrivateRoom { code, password }) = private else { return (ROOM.to_owned(), ROOM_SECRET.to_vec()) };
    let mut key = blake3::derive_key("maxdevmod convoy private room v1", format!("{code}\0{password}").as_bytes());
    for _ in 0..ROOM_TURNS {
        key = *blake3::hash(&key).as_bytes();
    }
    let topic = blake3::Hash::from(blake3::derive_key("maxdevmod convoy private room topic v1", &key)).to_hex();
    let secret = blake3::derive_key("maxdevmod convoy private room secret v1", &key);
    (format!("maxdevmod-sala-v1-{topic}"), secret.to_vec())
}

/// The most names of the session a hello in a private room carries (as hashes, the smallest: two lists of the same
/// session give mostly the same ones), and the fewest both sides need for "no one in common" to mean anything.
const SESSION_HASHES: usize = 40;
const SESSION_TELLS: usize = 4;

/// The session's players as hashes, the player themself with them.
fn session_hashes(session: &BTreeSet<String>, me: &str) -> Vec<u32> {
    let mut hashes: Vec<u32> = session
        .iter()
        .map(String::as_str)
        .chain([me])
        .map(|name| {
            let hash = blake3::hash(name.as_bytes());
            let b = hash.as_bytes();
            u32::from_le_bytes([b[0], b[1], b[2], b[3]])
        })
        .collect();
    hashes.sort_unstable();
    hashes.dedup();
    hashes.truncate(SESSION_HASHES);
    hashes
}

/// Whether two players' lists are plainly of different sessions: enough names in both, none in common.
fn another_session(mine: &[u32], theirs: &[u32]) -> bool {
    mine.len() >= SESSION_TELLS && theirs.len() >= SESSION_TELLS && !theirs.iter().any(|h| mine.contains(h))
}

/// Two clocks of the same Convoy are at most this far apart (in-game minutes, 3 s each: the hello's way and the two
/// PCs' readings); once linked, this far (one of them in a menu, its clock standing).
const CLOCK_MEETS: i64 = 5;
const CLOCK_KEEPS: i64 = 240;

/// Whether two players' Convoy clocks are of the same session (`linked`: taken for it before).
fn same_clock(mine: Option<i64>, theirs: Option<i64>, linked: bool) -> bool {
    let most = if linked { CLOCK_KEEPS } else { CLOCK_MEETS };
    mine.zip(theirs).is_some_and(|(a, b)| a.abs_diff(b) <= most.unsigned_abs())
}

/// A player linked with this one, for the Launcher's list of who's in the room.
#[derive(Clone, Debug, PartialEq)]
pub struct RoomPlayer {
    pub name: String,
    /// How far, in metres, once both places are known.
    pub metres: Option<f64>,
    pub on_foot: bool,
}

/// How the room is, for the Launcher's screen ([`room_status`]).
struct Status {
    wanted: bool,
    /// When the player's node last was in a room, and who it's linked with there.
    inside: Option<Instant>,
    people: Vec<RoomPlayer>,
    /// The players of the private room heard in another Convoy session, and when last.
    elsewhere: Vec<(String, Instant)>,
}

/// One heard in another session counts as there this long (hellos come every 3 s).
const ELSEWHERE_FOR: Duration = Duration::from_secs(12);

static STATUS: Mutex<Status> =
    Mutex::new(Status { wanted: false, inside: None, people: Vec::new(), elsewhere: Vec::new() });

/// The room now: `("fora", [])` not looking (no game, no Convoy session, or off), `"procurando"` no one in it yet,
/// `"naSala"` with the players linked.
pub fn room_status() -> (&'static str, Vec<RoomPlayer>) {
    let status = STATUS.lock().unwrap_or_else(|e| e.into_inner());
    if !status.wanted {
        ("fora", Vec::new())
    } else if status.inside.is_some_and(|at| at.elapsed() < Duration::from_secs(2)) && !status.people.is_empty() {
        ("naSala", status.people.clone())
    } else {
        ("procurando", Vec::new())
    }
}

/// How many times the player asked to look again ([`search_again`]).
pub static AGAIN: AtomicUsize = AtomicUsize::new(0);

/// Looks for the others from the start (the Launcher's button, owner 2026-12-24), when no one is linked.
pub fn search_again() {
    if room_status().1.is_empty() {
        AGAIN.fetch_add(1, Ordering::Relaxed);
    }
}

/// The players of the private room who are in another Convoy session (they don't see nor hear the player).
pub fn room_elsewhere() -> Vec<String> {
    let status = STATUS.lock().unwrap_or_else(|e| e.into_inner());
    if !status.wanted {
        return Vec::new();
    }
    status.elsewhere.iter().filter(|(_, at)| at.elapsed() < ELSEWHERE_FOR).map(|(name, _)| name.clone()).collect()
}

/// Keeps `list` with `name` heard now in another session, or no longer.
fn note_elsewhere(list: &mut Vec<(String, Instant)>, name: &str, there: bool) {
    list.retain(|(n, at)| n != name && at.elapsed() < ELSEWHERE_FOR);
    if there {
        list.push((name.to_owned(), Instant::now()));
        list.sort_by(|a, b| a.0.cmp(&b.0));
        list.truncate(westplay_shared::MOST_TALKERS);
    }
}

/// What the host's loop wants, as it last said.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Wanted {
    /// In the room: the probe on, in a session, the Steam name known.
    pub me: Option<String>,
    /// The fake player, by the name it borrows from the session's list.
    pub fake: Option<String>,
    /// The other players of the session, by name.
    pub session: BTreeSet<String>,
    /// The game's log doesn't tell who's in the session (cut short, or nothing in it): the clock does.
    pub blind: bool,
    /// The Convoy's clock (in-game minutes): the same for everyone in it, no two servers' alike.
    pub clock: Option<i64>,
    /// The private room to be in, instead of everyone's.
    pub room: Option<PrivateRoom>,
    /// Look for the others over HTTPS too (`Probe::WebPath`).
    pub web: bool,
}

/// Where the player is (world, metres: the camera's, else the truck's) and which way they face (radians, the
/// game's way: 0 north, to the left as it grows).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Here {
    pub pos: [f64; 3],
    pub heading: f64,
    /// The ground under the player: their feet on foot, else the truck's place.
    pub ground: [f64; 3],
    /// The player on foot, as their plugin says (`PluginBlock::walker`); `None` in the cab.
    pub walker: Option<westplay_shared::Walker>,
}

/// What the network's thread shares with the host's loop.
struct Shared {
    wanted: Mutex<Wanted>,
    here: Mutex<Option<Here>>,
    /// Whether the voices are played (not in the tests).
    sound: bool,
    mixer: OnceLock<Arc<Mixer>>,
    /// What opens the microphone, as [`Net::talk`] last said.
    talk: Arc<Talk>,
    /// The player's PX radio, as the plugin last said (off without the game).
    radio: Mutex<Radio>,
    /// Whether the player's voice is going over the radio now (its key may be held, waiting for the channel).
    on_air: AtomicBool,
    /// Whether the player is speaking now (the microphone's gate open).
    talking: AtomicBool,
    /// Whether a real player is linked: the fake one leaves the room meanwhile (it would answer on the radio, over them).
    real: AtomicBool,
    /// The voices' volume (percent) and whether the card of who's speaking shows, as [`Net::voice`] last said.
    volume: AtomicU32,
    card: AtomicBool,
    /// Whether the players' names go over their heads.
    names: AtomicBool,
    /// How many players are heard and shown, the nearest.
    nearest: AtomicUsize,
    /// Who's speaking, for the plugin's voice card ([`Net::talkers`]).
    talkers: Mutex<westplay_shared::Talkers>,
    /// The other players on foot, for the plugin to put their people in the game ([`Net::avatars`]).
    avatars: Mutex<westplay_shared::Avatars>,
    /// The stores and hotels the player marked ([`Net::marked`]) and the others' ([`Net::friends_marked`]).
    marked: Mutex<westplay_shared::Marked>,
    friends_marked: Mutex<crate::mp_marks::Friends>,
    #[cfg(test)]
    linked_places: AtomicUsize,
    #[cfg(test)]
    linked_people: Mutex<Vec<String>>,
    /// The last character heard, and how many times.
    #[cfg(test)]
    linked_body: Mutex<(usize, Option<Body>)>,
}

impl Shared {
    #[cfg(test)]
    fn people(&self) -> Vec<String> {
        self.linked_people.lock().unwrap().clone()
    }

    /// The player's radio, `talking` only while their voice is really going out: waiting for the channel, they hear it.
    fn radio(&self) -> Radio {
        let radio = self.radio.lock().map(|r| *r).unwrap_or_default();
        Radio { talking: self.on_air.load(Ordering::Relaxed), ..radio }
    }
}

/// The network's thread, told what's wanted by [`Net::want`] and where the player is by [`Net::here`].
pub struct Net {
    shared: Arc<Shared>,
}

impl Net {
    /// Starts the thread (it idles until something is wanted).
    pub fn start(sound: bool) -> Self {
        let shared = Arc::new(Shared {
            wanted: Mutex::new(Wanted::default()),
            here: Mutex::new(None),
            sound,
            mixer: OnceLock::new(),
            talk: Arc::new(Talk::default()),
            radio: Mutex::new(Radio::default()),
            on_air: AtomicBool::new(false),
            talking: AtomicBool::new(false),
            real: AtomicBool::new(false),
            volume: AtomicU32::new(100),
            card: AtomicBool::new(true),
            names: AtomicBool::new(true),
            nearest: AtomicUsize::new(10),
            talkers: Mutex::new(westplay_shared::Talkers::default()),
            avatars: Mutex::new(westplay_shared::Avatars::default()),
            marked: Mutex::new(westplay_shared::Marked::default()),
            friends_marked: Mutex::new(crate::mp_marks::Friends::default()),
            #[cfg(test)]
            linked_places: AtomicUsize::new(0),
            #[cfg(test)]
            linked_people: Mutex::new(Vec::new()),
            #[cfg(test)]
            linked_body: Mutex::new((0, None)),
        });
        let thread = shared.clone();
        let _ = std::thread::Builder::new().name("multijogador".into()).spawn(move || {
            let runtime = match tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build() {
                Ok(runtime) => runtime,
                Err(e) => {
                    crate::log!("multijogador: sem rede ({e})");
                    return;
                }
            };
            runtime.block_on(run(thread));
        });
        Self { shared }
    }

    pub fn want(&self, wanted: Wanted) {
        STATUS.lock().unwrap_or_else(|e| e.into_inner()).wanted = wanted.me.is_some();
        if let Ok(mut now) = self.shared.wanted.lock()
            && *now != wanted
        {
            *now = wanted;
        }
    }

    /// How many players are heard and shown, the nearest (at most what the bridge carries).
    pub fn nearest(&self, players: usize) {
        self.shared.nearest.store(players.clamp(1, westplay_shared::MOST_TALKERS), Ordering::Relaxed);
    }

    /// How the microphone opens: by itself, or only while `key` (a virtual-key code) or `pad` is held.
    pub fn talk(&self, push_to_talk: bool, key: u32, pad: Option<westplay_shared::pad::PadButton>) {
        self.shared.talk.set(push_to_talk, key, pad);
    }

    /// How loud the others play (percent), whether the card of who's speaking shows, and the names over their heads.
    pub fn voice(&self, volume: u16, card: bool, names: bool) {
        self.shared.volume.store(u32::from(volume), Ordering::Relaxed);
        self.shared.card.store(card, Ordering::Relaxed);
        self.shared.names.store(names, Ordering::Relaxed);
    }

    /// Who's speaking now: the player, and the nearest players heard (none with the card off).
    pub fn talkers(&self) -> westplay_shared::Talkers {
        if !self.shared.card.load(Ordering::Relaxed) {
            return westplay_shared::Talkers::default();
        }
        self.shared.talkers.lock().map(|t| *t).unwrap_or_default()
    }

    /// The other players on foot near the player, the nearest first.
    pub fn avatars(&self) -> westplay_shared::Avatars {
        self.shared.avatars.lock().map(|a| *a).unwrap_or_default()
    }

    /// The stores and hotels the player marked by them.
    pub fn marked(&self, marked: westplay_shared::Marked) {
        if let Ok(mut now) = self.shared.marked.lock() {
            *now = marked;
        }
    }

    /// The nearest to the player of those the others marked.
    pub fn friends_marked(&self) -> westplay_shared::Marked {
        let Some(here) = self.shared.here.lock().ok().and_then(|here| *here) else { return Default::default() };
        self.shared.friends_marked.lock().map(|friends| friends.near(here.pos, Instant::now())).unwrap_or_default()
    }

    pub fn here(&self, here: Option<Here>) {
        if let Ok(mut now) = self.shared.here.lock() {
            *now = here;
        }
    }
}

/// Keeps the nodes as wanted: started, stopped, renamed.
async fn run(shared: Arc<Shared>) {
    let mut me: Option<Running> = None;
    let mut fake: Option<Running> = None;
    let mut again = AGAIN.load(Ordering::Relaxed);
    loop {
        let asked = AGAIN.load(Ordering::Relaxed);
        if again != asked {
            again = asked;
            crate::log!("multijogador: procurar de novo");
            // Stopped here, and started again just below.
            keep(&mut me, None, &None, &shared, false, false);
        }
        let now = shared.wanted.lock().map(|w| w.clone()).unwrap_or_default();
        keep(&mut me, now.me.clone(), &now.room, &shared, false, now.web);
        let alone = !shared.real.load(Ordering::Relaxed);
        keep(&mut fake, now.fake.clone().filter(|_| alone), &now.room, &shared, true, false);
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
}

/// A node under way: its name, its room, its task, when it began and whether it looks over HTTPS too.
type Running = (String, Option<PrivateRoom>, tokio::task::JoinHandle<()>, Instant, bool);

/// A node that ended by itself (no internet as it joined, the room's network lost) is started again this long after it
/// began: it stayed out until the game's session changed.
const AGAIN_AFTER: Duration = Duration::from_secs(15);

fn keep(
    slot: &mut Option<Running>,
    name: Option<String>,
    room: &Option<PrivateRoom>,
    shared: &Arc<Shared>,
    fake: bool,
    web: bool,
) {
    let ended = slot.as_ref().is_some_and(|(_, _, task, began, _)| task.is_finished() && began.elapsed() > AGAIN_AFTER);
    if !ended
        && slot.as_ref().map(|(n, ..)| n) == name.as_ref()
        && slot.as_ref().is_none_or(|(_, r, .., w)| r == room && *w == web)
    {
        return;
    }
    if let Some((old, _, task, ..)) = slot.take() {
        task.abort();
        if !fake {
            STATUS.lock().unwrap_or_else(|e| e.into_inner()).elsewhere.clear();
        }
        crate::log!("multijogador: {} saiu da sala", label(&old, fake));
    }
    if let Some(name) = name {
        // Joining waits until someone else is in the room: on a task of its own, so the other node (the fake
        // player) starts meanwhile.
        let (who, shared, private) = (name.clone(), shared.clone(), room.clone());
        let task = tokio::spawn(async move {
            if let Err(e) = node(who.clone(), shared, fake, private, web).await {
                crate::log!("multijogador: {} não entrou na sala ({e:#})", label(&who, fake));
            }
        });
        *slot = Some((name, room.clone(), task, Instant::now(), web));
    }
}

fn label(name: &str, fake: bool) -> String {
    if fake { format!("jogador de teste \"{name}\"") } else { format!("\"{name}\"") }
}

/// One player in the room, as its node knows it.
struct Room {
    me: EndpointId,
    name: String,
    fake: bool,
    /// In a private room (its players needn't be in the session's list by name).
    private: bool,
    shared: Arc<Shared>,
    endpoint: iroh::Endpoint,
    /// The nodes heard to be of the same session, by name.
    allowed: Mutex<HashMap<EndpointId, String>>,
    /// Those of them that are this Launcher's fake player.
    fakes: Mutex<HashSet<EndpointId>>,
    links: Mutex<HashMap<EndpointId, Connection>>,
    /// Found only over HTTPS so far: their character comes and goes, not the voice (a test, `web_find`).
    by_web: Mutex<HashSet<EndpointId>>,
    dialing: Mutex<HashSet<EndpointId>>,
    /// Where each linked player last said they were.
    places: Mutex<HashMap<EndpointId, [f64; 3]>>,
    /// The dials under way, stopped with the node.
    tasks: Mutex<Vec<tokio::task::AbortHandle>>,
    /// The fake player's echo of the player's voice.
    echo: Mutex<Echo>,
    /// When each linked player's voice was last heard.
    spoke: Mutex<HashMap<EndpointId, Instant>>,
    /// Who has the PX radio's channel.
    air: Mutex<Air>,
    /// Who was last heard on the PX radio, when and on which channel.
    on_radio: Mutex<HashMap<EndpointId, (Instant, u8)>>,
    /// Each linked player on foot, as they last said (`A`), and when.
    bodies: Mutex<HashMap<EndpointId, (Body, Instant)>>,
}

/// A player on foot as they say it: their feet, their body's heading (radians, the game's way) and their person (what
/// they wear: `westplay_shared::person_word`), and the wheel's gesture they're at (`westplay_shared::doing_word`).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Body {
    feet: [f64; 3],
    yaw: f32,
    person: u32,
    doing: u32,
    held: westplay_shared::Held,
}

impl Body {
    /// As a datagram: `A`, 1 on foot (0: in the cab, nothing after), the person, the feet (3 f64), the heading, what
    /// they wear (3 bytes: an older version leaves them out, and doesn't read them), their gesture (1 byte, the same), what they hold
    /// (`Held::bytes`, the same: nothing for empty hands).
    fn datagram(body: Option<Body>) -> Vec<u8> {
        let mut datagram = Vec::with_capacity(35);
        datagram.push(b'A');
        datagram.push(u8::from(body.is_some()));
        if let Some(body) = body {
            datagram.push(body.person as u8);
            for v in body.feet {
                datagram.extend_from_slice(&v.to_le_bytes());
            }
            datagram.extend_from_slice(&body.yaw.to_le_bytes());
            datagram.extend_from_slice(&body.person.to_le_bytes()[1..]);
            datagram.push(body.doing as u8);
            datagram.extend(body.held.bytes());
        }
        datagram
    }

    /// From a datagram: `Some(None)` in the cab, `None` not one.
    fn read(datagram: &[u8]) -> Option<Option<Body>> {
        match datagram {
            [b'A', 0, ..] => Some(None),
            [b'A', 1, person, rest @ ..] if rest.len() >= 28 => {
                let f = |i: usize| f64::from_le_bytes(rest[i * 8..i * 8 + 8].try_into().unwrap_or_default());
                let feet = [f(0), f(1), f(2)];
                let yaw = f32::from_le_bytes(rest[24..28].try_into().unwrap_or_default());
                let outfit = rest.get(28..31).map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], 0]));
                (feet.iter().all(|v| v.is_finite()) && yaw.is_finite()).then_some(Some(Body {
                    feet,
                    yaw,
                    person: u32::from(*person) | outfit << 8,
                    doing: rest.get(31).copied().map_or(0, u32::from),
                    held: rest.get(32..).and_then(westplay_shared::Held::read).unwrap_or_default(),
                }))
            }
            _ => None,
        }
    }
}

/// A player on foot not heard of for this long is taken for gone (their person let go).
const BODY_FOR: Duration = Duration::from_secs(2);
/// The fake player's eyes over its feet (metres): where its voice comes from.
const FAKE_EYES: f64 = 1.6;

/// The fake player's echo (owner 2026-12-21, to test the voice alone): what the player says, kept, and once they
/// stop, sent back from where the fake player is.
#[derive(Default)]
struct Echo {
    heard: Vec<Heard>,
    last_heard: Option<Instant>,
    playing: std::collections::VecDeque<Heard>,
}

/// A piece of a player's voice as it goes between them.
#[derive(Clone, Debug, PartialEq)]
enum Heard {
    /// Nearby: `O`, a frame number, the Opus frame.
    Near(Vec<u8>),
    /// Over the PX radio: `R`, a frame number, the channel, the mode, the Opus frame.
    Radio { channel: u8, mode: u8, frame: Vec<u8> },
    /// The radio's talk key let go: `r`, the number after the last frame's, the channel, the beep.
    End { channel: u8, beep: u8 },
}

impl Heard {
    fn datagram(&self, n: u32) -> Vec<u8> {
        let (head, mid, frame): (u8, &[u8], &[u8]) = match self {
            Heard::Near(frame) => (b'O', &[], frame),
            Heard::Radio { channel, mode, frame } => (b'R', &[*channel, *mode], frame),
            Heard::End { channel, beep } => (b'r', &[*channel, *beep], &[]),
        };
        let mut datagram = Vec::with_capacity(5 + mid.len() + frame.len());
        datagram.push(head);
        datagram.extend_from_slice(&n.to_le_bytes());
        datagram.extend_from_slice(mid);
        datagram.extend_from_slice(frame);
        datagram
    }

    fn read(datagram: &[u8]) -> Option<(u32, Heard)> {
        let (head, rest) = datagram.split_first()?;
        let (n, rest) = rest.split_first_chunk::<4>()?;
        let heard = match (head, rest) {
            (b'O', [_, ..]) => Heard::Near(rest.to_vec()),
            (b'R', [channel, mode, frame @ ..]) if !frame.is_empty() => {
                Heard::Radio { channel: *channel, mode: *mode, frame: frame.to_vec() }
            }
            (b'r', [channel, beep, ..]) => Heard::End { channel: *channel, beep: *beep },
            _ => return None,
        };
        Some((u32::from_le_bytes(*n), heard))
    }
}

/// Who's speaking on a channel of the PX radio: one at a time (owner 2026-12-22), the first to come. Everyone keeps it
/// for themselves, by the voices that reach them.
#[derive(Default)]
struct Air {
    /// Each speaker, their channel, and when their last frame came.
    speakers: HashMap<u8, (EndpointId, Instant)>,
}

impl Air {
    /// A frame of `id`'s on `channel`: whether it's theirs to speak. `mine`: the player's own key, if they're speaking
    /// there too (both pressed at once, before hearing each other): the lower key goes on, the other stops.
    fn take(&mut self, id: EndpointId, channel: u8, mine: Option<EndpointId>) -> bool {
        if mine.is_some_and(|me| me.as_bytes() < id.as_bytes()) {
            return false;
        }
        if self.speaker(channel).is_some_and(|other| other != id) {
            return false;
        }
        self.speakers.insert(channel, (id, Instant::now()));
        true
    }

    fn end(&mut self, id: EndpointId, channel: u8) {
        if self.speakers.get(&channel).is_some_and(|(speaker, _)| *speaker == id) {
            self.speakers.remove(&channel);
        }
    }

    /// Who's speaking there now (gone quiet without an end: let go).
    fn speaker(&self, channel: u8) -> Option<EndpointId> {
        self.speakers.get(&channel).filter(|(_, when)| when.elapsed() < TALKING_FOR).map(|(id, _)| *id)
    }
}

/// A player's number for the mixer on the PX radio (apart from their voice nearby).
fn radio_key(id: &EndpointId) -> u64 {
    key(id) ^ 0x5058_5241_4449_4f21
}

/// The most of the player's voice the fake player keeps to say back (10 s).
const ECHO_MOST: usize = 500;
impl Echo {
    /// A piece of the player's voice kept; over the radio, only what comes on the fake player's channel.
    fn keep(&mut self, heard: Heard) {
        if let Heard::Radio { channel, .. } | Heard::End { channel, .. } = heard
            && channel != FAKE_CHANNEL
        {
            return;
        }
        // The end is said more than once; one with nothing before it is a repeat too.
        let end = matches!(heard, Heard::End { .. });
        if end && matches!(self.heard.last(), None | Some(Heard::End { .. })) || !end && self.heard.len() >= ECHO_MOST {
            return;
        }
        self.heard.push(heard);
        self.last_heard = Some(Instant::now());
    }
}

/// The microphone let go of the radio's key, and the radio off, once the node ends.
struct RadioQuiet(Arc<Shared>);

impl Drop for RadioQuiet {
    fn drop(&mut self) {
        self.0.talk.radio.store(false, Ordering::Relaxed);
        self.0.on_air.store(false, Ordering::Relaxed);
        if let Ok(mut radio) = self.0.radio.lock() {
            *radio = Radio::default();
        }
    }
}

/// Whether the next frame goes over the radio: from its key pressed, on the channel it had then, to a few frames after
/// it's let go (what's left; 0: the last).
fn next_on_air(on_air: Option<(u8, u8, u32)>, radio: Radio) -> Option<(u8, u8, u32)> {
    match on_air {
        Some((channel, mode, _)) if radio.talking => Some((channel, mode, RADIO_TAIL)),
        Some((channel, mode, left)) => Some((channel, mode, left.saturating_sub(1))),
        None => radio.talking.then_some((radio.channel, radio.mode, RADIO_TAIL)),
    }
}

/// The player is done speaking after this much quiet, and the fake player says it back.
const ECHO_AFTER: Duration = Duration::from_millis(700);

impl Room {
    fn label(&self) -> String {
        label(&self.name, self.fake)
    }

    fn name_of(&self, id: &EndpointId) -> String {
        self.allowed.lock().ok().and_then(|a| a.get(id).cloned()).unwrap_or_else(|| id.fmt_short().to_string())
    }

    /// A linked player, until the link drops.
    async fn serve(self: Arc<Self>, connection: Connection) {
        let id = connection.remote_id();
        // The newest link stands: one that dropped on their side only may still look alive here.
        let old = self.links.lock().ok().and_then(|mut links| links.insert(id, connection.clone()));
        if let Some(old) = old {
            old.close(0u32.into(), b"linked again");
        }
        LINKED.fetch_add(1, Ordering::Relaxed);
        crate::log!("multijogador: {} ligado direto com \"{}\"", self.label(), self.name_of(&id));
        while let Ok(datagram) = connection.read_datagram().await {
            self.take(&id, &datagram);
        }
        // Linked again meanwhile: the new link, and all that's known by it, stays (taken off here, they went on sending
        // and this side no longer did: heard one way only).
        let stands = self.links.lock().is_ok_and(|mut links| {
            let ours = links.get(&id).is_some_and(|now| now.stable_id() == connection.stable_id());
            if ours {
                links.remove(&id);
            }
            !ours && links.contains_key(&id)
        });
        if stands {
            return;
        }
        if let Ok(mut places) = self.places.lock() {
            places.remove(&id);
        }
        if let Ok(mut bodies) = self.bodies.lock() {
            bodies.remove(&id);
        }
        if let Some(mixer) = self.shared.mixer.get() {
            mixer.forget(key(&id));
            mixer.forget(radio_key(&id));
        }
        crate::log!("multijogador: {} perdeu a ligação com \"{}\"", self.label(), self.name_of(&id));
    }

    /// A datagram from a linked player: where they are (`P`, then x, y, z as f64) or their sound (`O`, then a
    /// frame number and the Opus frame).
    fn take(&self, id: &EndpointId, datagram: &[u8]) {
        match datagram.first() {
            Some(b'P') if datagram.len() >= 25 => {
                let at = |i: usize| {
                    let mut bytes = [0u8; 8];
                    bytes.copy_from_slice(&datagram[1 + 8 * i..9 + 8 * i]);
                    f64::from_le_bytes(bytes)
                };
                let place = [at(0), at(1), at(2)];
                if place.iter().all(|v| v.is_finite())
                    && let Ok(mut places) = self.places.lock()
                {
                    places.insert(*id, place);
                    #[cfg(test)]
                    self.shared.linked_places.fetch_add(1, Ordering::Relaxed);
                    PLACES_HEARD.fetch_add(1, Ordering::Relaxed);
                }
            }
            Some(b'A') => {
                #[cfg(test)]
                if let (Some(body), Ok(mut last)) = (Body::read(datagram), self.shared.linked_body.lock()) {
                    *last = (last.0 + 1, body);
                }
                if let Some(body) = Body::read(datagram)
                    && let Ok(mut bodies) = self.bodies.lock()
                {
                    match body {
                        Some(body) => {
                            bodies.insert(*id, (body, Instant::now()));
                        }
                        None => {
                            bodies.remove(id);
                        }
                    }
                }
            }
            Some(b'M') if !self.fake => {
                if let Some(said) = crate::mp_marks::read(datagram)
                    && let Ok(mut friends) = self.shared.friends_marked.lock()
                {
                    friends.heard(key(id), said, Instant::now());
                }
            }
            Some(b'O' | b'R' | b'r') if !self.only_web(id) => {
                if let Some((n, heard)) = Heard::read(datagram) {
                    self.take_voice(id, n, heard);
                }
            }
            _ => {}
        }
    }

    fn take_voice(&self, id: &EndpointId, n: u32, heard: Heard) {
        if self.fake {
            if let Ok(mut echo) = self.echo.lock() {
                echo.keep(heard);
            }
            return;
        }
        let mixer = self.shared.mixer.get();
        let radio = self.shared.radio();
        // Whether it's this player's turn on the channel.
        let turn = match &heard {
            Heard::Radio { channel, .. } => {
                let mine = (radio.talking && radio.channel == *channel).then_some(self.me);
                self.air.lock().is_ok_and(|mut air| air.take(*id, *channel, mine))
            }
            Heard::End { channel, .. } => {
                if let Ok(mut air) = self.air.lock() {
                    air.end(*id, *channel);
                }
                true
            }
            Heard::Near(_) => true,
        };
        match heard {
            Heard::Near(frame) => {
                if let Ok(mut spoke) = self.spoke.lock() {
                    spoke.insert(*id, Instant::now());
                }
                if let Some(mixer) = mixer {
                    mixer.push(key(id), n, &frame);
                }
            }
            // Another channel, the radio off, sending, or someone else speaking there: nothing's heard.
            Heard::Radio { channel, mode, frame } if turn && radio.hears(channel) => {
                if let Ok(mut on_radio) = self.on_radio.lock() {
                    on_radio.insert(*id, (Instant::now(), channel));
                }
                let here = self.shared.here.lock().ok().and_then(|h| *h);
                let there = self.places.lock().ok().and_then(|p| p.get(id).copied());
                let metres = here.zip(there).map_or(0.0, |(here, there)| {
                    here.pos.iter().zip(there).map(|(a, b)| (a - b).powi(2)).sum::<f64>().sqrt()
                });
                if let Some(mixer) = mixer {
                    mixer.push_radio(
                        radio_key(id),
                        n,
                        &frame,
                        hiss_of(mode) * hiss_amount(radio.hiss) * farther(metres),
                    );
                    mixer.place(radio_key(id), radio_gain(radio, channel), 0.0);
                }
                if let Some(link) = Link::get().filter(|_| self.shared.sound) {
                    link.note_heard();
                }
            }
            Heard::Radio { .. } => {}
            Heard::End { channel, beep } => {
                if radio.hears(channel)
                    && let Some(mixer) = mixer
                {
                    mixer.end_radio(radio_key(id), n, beep);
                }
            }
        }
    }

    /// Who the player is linked with, for the Launcher's screen.
    fn tell_status(&self) {
        if self.fake {
            return;
        }
        let links: Vec<EndpointId> = self.links.lock().map(|l| l.keys().copied().collect()).unwrap_or_default();
        let fakes = self.fakes.lock().map(|f| f.clone()).unwrap_or_default();
        self.shared.real.store(links.iter().any(|id| !fakes.contains(id)), Ordering::Relaxed);
        let here = self.shared.here.lock().ok().and_then(|h| *h).map(|h| h.pos);
        let places = self.places.lock().map(|p| p.clone()).unwrap_or_default();
        let on_foot: HashSet<EndpointId> = self
            .bodies
            .lock()
            .map(|b| b.iter().filter(|(_, (_, when))| when.elapsed() < BODY_FOR).map(|(id, _)| *id).collect())
            .unwrap_or_default();
        let mut people: Vec<RoomPlayer> = links
            .iter()
            .map(|id| RoomPlayer {
                name: self.name_of(id),
                metres: here.zip(places.get(id)).map(|(a, b)| metres_between(a, *b)),
                on_foot: on_foot.contains(id),
            })
            .collect();
        people.sort_by(|a, b| a.name.cmp(&b.name));
        #[cfg(test)]
        {
            *self.shared.linked_people.lock().unwrap() = people.iter().map(|p| p.name.clone()).collect();
        }
        let mut status = STATUS.lock().unwrap_or_else(|e| e.into_inner());
        status.inside = Some(Instant::now());
        status.people = people;
    }

    /// A hello heard: of the same session, linked (the lower key dials); else let go.
    fn heard(
        self: &Arc<Self>,
        id: EndpointId,
        name: &str,
        theirs: &[u32],
        clock: Option<i64>,
        told: &mut HashMap<String, bool>,
    ) {
        if id == self.me || name == self.name {
            return;
        }
        let before = self.allowed.lock().is_ok_and(|a| a.contains_key(&id));
        let same = match self.shared.wanted.lock() {
            // The fake player links only to the player it plays for.
            Ok(wanted) if self.fake => wanted.me.as_deref() == Some(name),
            Ok(wanted) => {
                wanted.session.contains(name)
                    || self.private
                        && (wanted.blind || !another_session(&session_hashes(&wanted.session, &self.name), theirs))
                    || !self.private && wanted.blind && same_clock(wanted.clock, clock, before)
            }
            Err(_) => false,
        };
        if self.private && !self.fake {
            note_elsewhere(&mut STATUS.lock().unwrap_or_else(|e| e.into_inner()).elsewhere, name, !same);
        }
        if !self.fake && told.get(name) != Some(&same) {
            told.insert(name.to_owned(), same);
            if same {
                FOUND.fetch_add(1, Ordering::Relaxed);
                crate::log!(
                    "multijogador: achou \"{name}\"{}",
                    if self.private { " na sala privada" } else { ", que está na mesma sessão" }
                );
            } else {
                crate::log!(
                    "multijogador: achou \"{name}\", que {}: ignorado",
                    if self.private {
                        "tem o código da sala, mas está em outro servidor"
                    } else {
                        "não está na lista desta sessão"
                    }
                );
            }
        }
        if !same {
            if let Ok(mut allowed) = self.allowed.lock() {
                allowed.remove(&id);
            }
            if let Some(link) = self.links.lock().ok().and_then(|l| l.get(&id).cloned()) {
                link.close(0u32.into(), b"not in the session");
            }
            return;
        }
        if let Ok(mut allowed) = self.allowed.lock() {
            allowed.insert(id, name.to_owned());
        }
        self.gone_before(id, name);
        let linked = self.links.lock().is_ok_and(|l| l.contains_key(&id));
        if linked || self.me.as_bytes() > id.as_bytes() {
            return;
        }
        let Ok(mut dialing) = self.dialing.lock() else { return };
        if !dialing.insert(id) {
            return;
        }
        drop(dialing);
        let room = self.clone();
        let task = tokio::spawn(async move {
            match room.endpoint.connect(id, ALPN).await {
                Ok(connection) => room.clone().serve(connection).await,
                Err(e) => crate::log!("multijogador: {} não ligou com \"{}\" ({e})", room.label(), room.name_of(&id)),
            }
            if let Ok(mut dialing) = room.dialing.lock() {
                dialing.remove(&id);
            }
        });
        if let Ok(mut tasks) = self.tasks.lock() {
            tasks.retain(|t| !t.is_finished());
            tasks.push(task.abort_handle());
        }
    }

    /// Someone back with a new key (their game or Launcher started again): the link with their old one closed at once,
    /// not half a minute later, seen and listed twice meanwhile.
    fn gone_before(&self, id: EndpointId, name: &str) {
        let fakes = self.fakes.lock().map(|f| f.clone()).unwrap_or_default();
        if fakes.contains(&id) {
            return;
        }
        let Ok(mut allowed) = self.allowed.lock() else { return };
        let old: Vec<EndpointId> =
            allowed.iter().filter(|(o, n)| **o != id && *n == name && !fakes.contains(*o)).map(|(o, _)| *o).collect();
        for old in old {
            allowed.remove(&old);
            if let Some(link) = self.links.lock().ok().and_then(|l| l.get(&old).cloned()) {
                link.close(0u32.into(), b"back with a new key");
            }
        }
    }

    /// Whether a player called `name` is linked.
    fn linked_by_name(&self, name: &str) -> bool {
        let ids: Vec<EndpointId> = self
            .allowed
            .lock()
            .map(|a| a.iter().filter(|(_, n)| *n == name).map(|(id, _)| *id).collect())
            .unwrap_or_default();
        self.links.lock().is_ok_and(|l| ids.iter().any(|id| l.contains_key(id)))
    }

    /// Whether a player was found only over HTTPS so far.
    fn only_web(&self, id: &EndpointId) -> bool {
        self.by_web.lock().is_ok_and(|w| w.contains(id))
    }

    /// Sends a datagram to every linked player (the voice, not to those found only over HTTPS).
    fn send(&self, datagram: Vec<u8>) {
        let voice = !matches!(datagram.first(), Some(b'P' | b'A' | b'M'));
        let datagram = bytes::Bytes::from(datagram);
        let links: Vec<(EndpointId, Connection)> =
            self.links.lock().map(|l| l.iter().map(|(id, link)| (*id, link.clone())).collect()).unwrap_or_default();
        for (id, link) in links {
            if voice && self.only_web(&id) {
                continue;
            }
            let _ = link.send_datagram(datagram.clone());
        }
    }

    /// Sends the player's voice to every linked player near enough to hear it (or whose place isn't known yet).
    fn send_near(&self, datagram: Vec<u8>) {
        let Some(here) = self.shared.here.lock().ok().and_then(|h| *h) else { return self.send(datagram) };
        let places = self.places.lock().map(|p| p.clone()).unwrap_or_default();
        let links: Vec<(EndpointId, Connection)> =
            self.links.lock().map(|l| l.iter().map(|(id, link)| (*id, link.clone())).collect()).unwrap_or_default();
        let datagram = bytes::Bytes::from(datagram);
        for (id, link) in links {
            if !self.only_web(&id) && places.get(&id).is_none_or(|at| hears(here.pos, *at)) {
                let _ = link.send_datagram(datagram.clone());
            }
        }
    }

    /// Where this node is now: the player's place, or, for the fake player, a walk around a spot of its own: where
    /// the player first was (owner 2026-12-21: it followed the player, so walking away didn't make it quieter); a
    /// new spot only once the player is over [`FAKE_MOVES_PAST`] away (driven off).
    /// With it, the body on foot (`None`: in the cab): the player's as their plugin says, the fake player's
    /// always, walking its circle on the player's ground.
    fn place(&self, since: Instant, spot: &mut Option<([f64; 3], bool)>) -> Option<([f64; 3], Option<Body>)> {
        let here = (*self.shared.here.lock().ok()?)?;
        if !self.fake {
            let body = here.walker.map(|w| Body { feet: w.feet, yaw: w.yaw, person: w.person, doing: w.doing, held: w.held });
            return Some((here.pos, body));
        }
        let far = |at: &[f64; 3]| {
            let (dx, dz) = (at[0] - here.ground[0], at[2] - here.ground[2]);
            (dx * dx + dz * dz).sqrt() > FAKE_MOVES_PAST
        };
        // Where the player first is; again once they're on foot (it walked around the truck, through it).
        let on_foot = here.walker.is_some();
        if spot.as_ref().is_none_or(|(at, was_on_foot)| far(at) || (on_foot && !was_on_foot)) {
            *spot = Some((here.ground, on_foot));
        }
        let (center, _) = (*spot)?;
        let angle = since.elapsed().as_secs_f64() * FAKE_TURN;
        let (sin, cos) = angle.sin_cos();
        let feet = [center[0] + FAKE_RADIUS * cos, center[1], center[2] + FAKE_RADIUS * sin];
        // Facing the way it walks (the angle growing: along (-sin, cos)), the game's way (`atan2(-dx, -dz)`).
        let yaw = (sin.atan2(-cos) as f32).rem_euclid(std::f32::consts::TAU);
        Some((
            [feet[0], feet[1] + FAKE_EYES, feet[2]],
            Some(Body { feet, yaw, person: westplay_shared::AVATAR_FINDS_GROUND, doing: 0, held: Default::default() }),
        ))
    }

    /// The linked players as heard now: the nearest ([`Net::nearest`]) as loud as they are near, the rest silent; a line
    /// in the log every few seconds.
    fn place_voices(&self, log: bool) {
        // Only the player hears (the fake player only speaks).
        if self.fake {
            return;
        }
        let mut talkers = westplay_shared::Talkers {
            me_talking: u32::from(self.shared.talking.load(Ordering::Relaxed)),
            ..Default::default()
        };
        let Some(mixer) = self.shared.mixer.get() else { return self.tell(talkers) };
        mixer.set_volume(self.shared.volume.load(Ordering::Relaxed));
        let Some(here) = self.shared.here.lock().ok().and_then(|h| *h) else { return self.tell(talkers) };
        let spoke: HashMap<EndpointId, Instant> = self.spoke.lock().map(|s| s.clone()).unwrap_or_default();
        let places: Vec<(EndpointId, [f64; 3])> =
            self.places.lock().map(|p| p.iter().map(|(id, at)| (*id, *at)).collect()).unwrap_or_default();
        let radio = self.shared.radio();
        let on_radio = self.on_radio.lock().map(|r| r.clone()).unwrap_or_default();
        for (id, (_, channel)) in &on_radio {
            mixer.place(radio_key(id), radio_gain(radio, *channel), 0.0);
        }
        let speaks_on_radio = |id: &EndpointId| on_radio.get(id).is_some_and(|(when, _)| when.elapsed() < TALKING_FOR);
        let mut near: Vec<(f64, EndpointId, [f64; 3])> = places
            .into_iter()
            .map(|(id, at)| {
                let (dx, dy, dz) = (at[0] - here.pos[0], at[1] - here.pos[1], at[2] - here.pos[2]);
                ((dx * dx + dy * dy + dz * dz).sqrt(), id, at)
            })
            .collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        let nearest = self.shared.nearest.load(Ordering::Relaxed);
        for (rank, (distance, id, at)) in near.iter().enumerate() {
            let gain = if rank < nearest { voice::gain_at(*distance) } else { 0.0 };
            mixer.place(key(id), gain, voice::pan_of(here.pos, *at, here.heading));
            let over_radio = speaks_on_radio(id);
            if (rank < nearest && gain > 0.0 || over_radio) && (talkers.count as usize) < westplay_shared::MOST_TALKERS
            {
                let talking = over_radio || spoke.get(id).is_some_and(|when| when.elapsed() < TALKING_FOR);
                talkers.talkers[talkers.count as usize] =
                    westplay_shared::Talker::new(&self.name_of(id), talking, *distance as f32);
                talkers.count += 1;
            }
            if log {
                crate::log!("multijogador: \"{}\" a {distance:.0} m (volume {:.0}%)", self.name_of(id), gain * 100.0);
            }
        }
        self.tell(talkers);
        // The players on foot, the nearest first, for the plugin to put their people in the game.
        let bodies: Vec<(EndpointId, Body)> = self
            .bodies
            .lock()
            .map(|b| {
                b.iter().filter(|(_, (_, when))| when.elapsed() < BODY_FOR).map(|(id, (b, _))| (*id, *b)).collect()
            })
            .unwrap_or_default();
        let mut on_foot: Vec<(f64, EndpointId, Body)> = bodies
            .into_iter()
            .map(|(id, body)| {
                let (dx, dy, dz) = (body.feet[0] - here.pos[0], body.feet[1] - here.pos[1], body.feet[2] - here.pos[2]);
                ((dx * dx + dy * dy + dz * dz).sqrt(), id, body)
            })
            .collect();
        on_foot.sort_by(|a, b| a.0.total_cmp(&b.0));
        let names = self.shared.names.load(Ordering::Relaxed);
        let mut avatars = westplay_shared::Avatars::default();
        for (_, id, body) in on_foot.into_iter().take(nearest) {
            avatars.list[avatars.count as usize] = westplay_shared::Avatar {
                id: key(&id),
                feet: body.feet,
                yaw: body.yaw,
                person: body.person,
                name: if names { westplay_shared::name_bytes(&self.name_of(&id)) } else { [0; 32] },
                talking: u32::from(spoke.get(&id).is_some_and(|when| when.elapsed() < TALKING_FOR)),
                doing: body.doing,
                held: body.held,
            };
            avatars.count += 1;
        }
        if let Ok(mut now) = self.shared.avatars.lock() {
            *now = avatars;
        }
    }
}

/// A voice heard this recently counts as speaking (frames come every 20 ms; a gap is the network's).
const TALKING_FOR: Duration = Duration::from_millis(400);

impl Room {
    /// Who's speaking, for the plugin's voice card.
    fn tell(&self, talkers: westplay_shared::Talkers) {
        if let Ok(mut now) = self.shared.talkers.lock() {
            *now = talkers;
        }
    }
}

/// How loud the PX radio plays what comes on `channel`: its own volume, nothing off it.
fn radio_gain(radio: Radio, channel: u8) -> f32 {
    if radio.hears(channel) { f32::from(radio.volume.min(10)) / 10.0 * RADIO_LOUD } else { 0.0 }
}

/// Whether someone at `there` may hear the player at `here` ([`VOICE_WITHIN`]).
fn metres_between(a: [f64; 3], b: [f64; 3]) -> f64 {
    a.iter().zip(b).map(|(a, b)| (a - b).powi(2)).sum::<f64>().sqrt()
}

fn hears(here: [f64; 3], there: [f64; 3]) -> bool {
    here.iter().zip(there).map(|(a, b)| (a - b).powi(2)).sum::<f64>() <= VOICE_WITHIN * VOICE_WITHIN
}

/// A player's number for the mixer.
fn key(id: &EndpointId) -> u64 {
    let mut bytes = [0u8; 8];
    bytes.copy_from_slice(&id.as_bytes()[..8]);
    u64::from_le_bytes(bytes)
}

/// The direct links' door: a link is kept only from a node heard to be of the same session (it may be heard a
/// moment after it dials).
#[derive(Clone)]
struct Door(Arc<Room>);

impl std::fmt::Debug for Door {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Door")
    }
}

impl iroh::protocol::ProtocolHandler for Door {
    async fn accept(&self, connection: Connection) -> Result<(), iroh::protocol::AcceptError> {
        let id = connection.remote_id();
        let started = Instant::now();
        while !self.0.allowed.lock().is_ok_and(|a| a.contains_key(&id)) {
            if started.elapsed() > Duration::from_secs(15) {
                connection.close(1u32.into(), b"not in the session");
                return Ok(());
            }
            tokio::time::sleep(Duration::from_millis(250)).await;
        }
        self.0.clone().serve(connection).await;
        Ok(())
    }
}

/// Stops a node's dials and closes its links when it ends (stopped or failed).
struct Leave(Arc<Room>);

impl Drop for Leave {
    fn drop(&mut self) {
        if let Ok(mut tasks) = self.0.tasks.lock() {
            for task in tasks.drain(..) {
                task.abort();
            }
        }
        if let Ok(links) = self.0.links.lock() {
            for link in links.values() {
                link.close(0u32.into(), b"left");
            }
        }
        // No one speaking any more, no one on foot (the player's node: the fake one never tells).
        if !self.0.fake {
            self.0.shared.real.store(false, Ordering::Relaxed);
            self.0.shared.talking.store(false, Ordering::Relaxed);
            self.0.tell(westplay_shared::Talkers::default());
            if let Ok(mut avatars) = self.0.shared.avatars.lock() {
                *avatars = westplay_shared::Avatars::default();
            }
            if let Ok(mut friends) = self.0.shared.friends_marked.lock() {
                *friends = Default::default();
            }
        }
    }
}

/// One player in the room, until stopped.
async fn node(
    name: String,
    shared: Arc<Shared>,
    fake: bool,
    private: Option<PrivateRoom>,
    web: bool,
) -> anyhow::Result<()> {
    let started = Instant::now();
    let is_private = private.is_some();
    // Off the network's threads: the many turns of the hash.
    let (topic, secret) = tokio::task::spawn_blocking(move || room_keys(private.as_ref())).await?;
    let secret_key = iroh::SecretKey::generate();
    let signing_key = ed25519_dalek::SigningKey::from_bytes(&secret_key.to_bytes());
    let mut endpoint = iroh::Endpoint::builder(iroh::endpoint::presets::N0).secret_key(secret_key);
    // A test of a network that blocks UDP: the relays alone, over HTTPS.
    if cfg!(test) && std::env::var_os("MAXDEV_SEM_UDP").is_some() {
        endpoint = endpoint.clear_ip_transports();
    }
    let endpoint = endpoint.bind().await?;
    if !fake && shared.sound {
        let _ = shared.mixer.get_or_init(Mixer::start);
    }
    let room = Arc::new(Room {
        me: endpoint.id(),
        name: name.clone(),
        fake,
        private: is_private,
        shared,
        endpoint: endpoint.clone(),
        allowed: Mutex::new(HashMap::new()),
        fakes: Mutex::new(HashSet::new()),
        links: Mutex::new(HashMap::new()),
        by_web: Mutex::new(HashSet::new()),
        dialing: Mutex::new(HashSet::new()),
        places: Mutex::new(HashMap::new()),
        tasks: Mutex::new(Vec::new()),
        echo: Mutex::new(Echo::default()),
        spoke: Mutex::new(HashMap::new()),
        air: Mutex::new(Air::default()),
        on_radio: Mutex::new(HashMap::new()),
        bodies: Mutex::new(HashMap::new()),
    });
    let _leave = Leave(room.clone());
    let gossip = iroh_gossip::Gossip::builder().spawn(endpoint.clone());
    let _router = iroh::protocol::Router::builder(endpoint.clone())
        .accept(iroh_gossip::ALPN, gossip.clone())
        .accept(ALPN, Door(room.clone()))
        .spawn();
    let notes = if web { Some(crate::web_find::Notes::new(&endpoint, secret.clone())?) } else { None };
    let publisher = RecordPublisher::new(TopicId::new(topic), signing_key, None, secret, Config::default());
    // Told once in the room: the rest begins then (at once with the search over HTTPS, which needs no room).
    let (inside, mut is_inside) = tokio::sync::watch::channel(web);
    // The room, over the DHT.
    let search = async {
        // A test of the HTTPS way alone.
        if cfg!(test) && std::env::var_os("MAXDEV_SEM_BUSCA").is_some() {
            return std::future::pending().await;
        }
        crate::clock::ready().await;
        crate::log!("multijogador: {} procurando a sala{}", room.label(), if is_private { " privada" } else { "" });
        let (sender, mut receiver) = gossip.subscribe_and_join_with_auto_discovery(publisher).await?.split().await?;
        crate::log!("multijogador: {} entrou na sala em {:.0} s", room.label(), started.elapsed().as_secs_f32());
        let _ = inside.send(true);

        let hello = async {
            let line = |n: u64| {
                let mut line = serde_json::json!({ "v": 1, "hello": name, "id": room.me.to_string(), "n": n });
                if fake {
                    line["fake"] = true.into();
                }
                if is_private && !fake {
                    // Who's in the session, as hashes: the others tell by it whether they're in the same one.
                    // An old list (the log cut short) tells nothing: none sent.
                    let session = room.shared.wanted.lock().ok().filter(|w| !w.blind).map(|w| w.session.clone());
                    line["s"] = session.map(|s| session_hashes(&s, &name)).unwrap_or_default().into();
                }
                // In everyone's room, the Convoy's clock: for those whose game's log doesn't tell who's in it.
                if !is_private
                    && !fake
                    && let Some(clock) = room.shared.wanted.lock().ok().and_then(|w| w.clock)
                {
                    line["c"] = clock.into();
                }
                line.to_string()
            };
            for n in 0u64.. {
                if sender.broadcast(line(n).into_bytes()).await.is_err() {
                    break;
                }
                tokio::time::sleep(HELLO_EVERY).await;
            }
        };
        let listen = async {
            // What was last told about each name heard, so the log says it once.
            let mut told: HashMap<String, bool> = HashMap::new();
            while let Ok(event) = receiver.next().await {
                let Event::Received(msg) = event else { continue };
                let Ok(said) = serde_json::from_slice::<serde_json::Value>(&msg.content) else { continue };
                let (Some(heard), Some(id)) = (
                    said.get("hello").and_then(|v| v.as_str()),
                    said.get("id").and_then(|v| v.as_str()).and_then(|v| v.parse::<EndpointId>().ok()),
                ) else {
                    continue;
                };
                // A fake player is only for the Launcher it's in, never for the others in the room.
                if said.get("fake").and_then(serde_json::Value::as_bool) == Some(true) {
                    let ours = room.shared.wanted.lock().is_ok_and(|w| w.fake.as_deref() == Some(heard));
                    if room.fake || !ours {
                        continue;
                    }
                    if let Ok(mut fakes) = room.fakes.lock() {
                        fakes.insert(id);
                    }
                }
                let theirs: Vec<u32> = said
                    .get("s")
                    .and_then(|v| v.as_array())
                    .map(|list| {
                        list.iter().take(SESSION_HASHES).filter_map(|v| u32::try_from(v.as_u64()?).ok()).collect()
                    })
                    .unwrap_or_default();
                if let Ok(mut by_web) = room.by_web.lock() {
                    by_web.remove(&id);
                }
                let clock = said.get("c").and_then(serde_json::Value::as_i64);
                room.heard(id, heard, &theirs, clock, &mut told);
            }
        };
        tokio::select! {
            _ = hello => {}
            _ = listen => {}
        }
        anyhow::Ok(())
    };
    // The others of the session, over HTTPS: this node's note left now and then, theirs read until they're linked.
    let over_https = async {
        let Some(notes) = &notes else { return std::future::pending::<()>().await };
        let mut told: HashMap<String, bool> = HashMap::new();
        let (mut left, mut said): (Option<Instant>, Option<bool>) = (None, None);
        loop {
            if left.is_none_or(|at| at.elapsed() > NOTE_EVERY) {
                let done = notes.leave(&name, room.me).await;
                if said != Some(done.is_ok()) {
                    said = Some(done.is_ok());
                    match &done {
                        Ok(()) => crate::log!("multijogador: por site, endereço publicado"),
                        Err(e) => crate::log!("multijogador: por site, não publicou o endereço ({e:#})"),
                    }
                }
                left = done.is_ok().then(Instant::now);
            }
            let session = room.shared.wanted.lock().map(|w| w.session.clone()).unwrap_or_default();
            for other in session.iter().filter(|other| **other != name) {
                if room.linked_by_name(other) {
                    continue;
                }
                let Ok(id) = notes.read(other).await else { continue };
                if room.linked_by_name(other) {
                    continue;
                }
                if !told.contains_key(other) {
                    crate::log!("multijogador: por site, achou o endereço de \"{other}\"");
                }
                if !room.allowed.lock().is_ok_and(|a| a.contains_key(&id))
                    && let Ok(mut by_web) = room.by_web.lock()
                {
                    by_web.insert(id);
                }
                room.heard(id, other, &[], None, &mut told);
            }
            tokio::time::sleep(NOTES_READ_EVERY).await;
        }
    };
    let places = async {
        let mut every = tokio::time::interval(PLACE_EVERY);
        let mut logged = Instant::now();
        let mut spot = None;
        let mut marked = Instant::now();
        loop {
            every.tick().await;
            if let Some((at, body)) = room.place(started, &mut spot) {
                let mut datagram = Vec::with_capacity(25);
                datagram.push(b'P');
                for v in at {
                    datagram.extend_from_slice(&v.to_le_bytes());
                }
                room.send(datagram);
                room.send(Body::datagram(body));
                if !fake && marked.elapsed() > MARKED_EVERY {
                    marked = Instant::now();
                    let mine = room.shared.marked.lock().map(|mine| *mine).unwrap_or_default();
                    room.send(crate::mp_marks::datagram(at, &mine));
                }
            }
            let log = logged.elapsed() > Duration::from_secs(5);
            if log {
                logged = Instant::now();
            }
            room.place_voices(log);
            room.tell_status();
        }
    };
    // The player's voice, from the microphone, while they speak (not in the tests: no microphone there).
    let speak = async {
        if fake || !room.shared.sound {
            return std::future::pending::<()>().await;
        }
        let (out, mut said) = tokio::sync::mpsc::unbounded_channel();
        let _mic = Mic::open(out, room.shared.talk.clone());
        let Some(mut encoder) = voice::Encoder::new() else {
            crate::log!("multijogador: a voz não abriu (codec)");
            return std::future::pending::<()>().await;
        };
        let (mut n, mut frames): (u32, u32) = (0, 0);
        // On the PX radio: the channel and mode it began on, and the frames left once its key's let go.
        let mut on_air: Option<(u8, u8, u32)> = None;
        let beep = || room.shared.radio.lock().map_or(0, |r| r.beep);
        let end = |n: u32, channel: u8, beep: u8| {
            for _ in 0..END_TIMES {
                room.send(Heard::End { channel, beep }.datagram(n));
            }
        };
        while let Some(what) = said.recv().await {
            match what {
                Said::Frame(samples) => {
                    let Some(packet) = encoder.encode(&samples) else { continue };
                    let radio = room.shared.radio.lock().map(|r| *r).unwrap_or_default();
                    let channel = on_air.map_or(radio.channel, |a| a.0);
                    let busy = room.air.lock().is_ok_and(|air| air.speaker(channel).is_some());
                    if busy && (on_air.is_some() || radio.talking) {
                        // Someone's speaking there: the press waits (still held once they end, it goes on).
                        if let Some((channel, _, _)) = on_air.take() {
                            room.shared.on_air.store(false, Ordering::Relaxed);
                            end(n, channel, 0);
                        }
                        continue;
                    }
                    on_air = next_on_air(on_air, radio);
                    room.shared.on_air.store(on_air.is_some(), Ordering::Relaxed);
                    match on_air {
                        Some((channel, mode, left)) => {
                            room.send(Heard::Radio { channel, mode, frame: packet }.datagram(n));
                            if left == 0 {
                                end(n.wrapping_add(1), channel, beep());
                                on_air = None;
                                room.shared.on_air.store(false, Ordering::Relaxed);
                            }
                        }
                        // Speaking on the game's own radio: everyone hears them there already.
                        None if radio.game => {
                            room.shared.talking.store(false, Ordering::Relaxed);
                            continue;
                        }
                        None => room.send_near(Heard::Near(packet).datagram(n)),
                    }
                    n = n.wrapping_add(1);
                    frames += 1;
                    room.shared.talking.store(true, Ordering::Relaxed);
                }
                Said::Done => {
                    if let Some((channel, _, _)) = on_air.take() {
                        end(n, channel, beep());
                    }
                    room.shared.on_air.store(false, Ordering::Relaxed);
                    room.shared.talking.store(false, Ordering::Relaxed);
                    crate::log!("multijogador: você falou {:.1} s", frames as f32 * 0.02);
                    frames = 0;
                }
            }
        }
    };
    // The fake player's voice: what the player said, said back once they stop; quiet otherwise.
    let says_back = async {
        if !fake {
            return std::future::pending::<()>().await;
        }
        let mut every = tokio::time::interval(Duration::from_millis(20));
        let mut n: u32 = 0;
        loop {
            every.tick().await;
            let frame = room.echo.lock().ok().and_then(|mut echo| {
                if echo.last_heard.is_some_and(|at| at.elapsed() > ECHO_AFTER) && !echo.heard.is_empty() {
                    let heard = std::mem::take(&mut echo.heard);
                    crate::log!(
                        "multijogador: jogador de teste repetindo {:.1} s do que você falou",
                        heard.len() as f32 * 0.02
                    );
                    echo.playing.extend(heard);
                    echo.last_heard = None;
                }
                echo.playing.pop_front()
            });
            let Some(frame) = frame else { continue };
            if matches!(frame, Heard::End { .. }) {
                for _ in 0..END_TIMES {
                    room.send(frame.datagram(n));
                }
                continue;
            }
            room.send(frame.datagram(n));
            n = n.wrapping_add(1);
        }
    };
    // The PX radio as the plugin has it, for the microphone and for what's heard.
    let radio = async {
        let Some(link) = Link::get().filter(|_| !fake && room.shared.sound) else {
            return std::future::pending::<()>().await;
        };
        let mut watch = Watch::default();
        let mut every = tokio::time::interval(Duration::from_millis(10));
        let _quiet = RadioQuiet(room.shared.clone());
        loop {
            every.tick().await;
            let now = watch.radio(link);
            if let Ok(mut radio) = room.shared.radio.lock() {
                *radio = now;
            }
            room.shared.talk.radio.store(now.talking, Ordering::Relaxed);
        }
    };
    let rest = async {
        let _ = is_inside.wait_for(|inside| *inside).await;
        tokio::select! {
            _ = radio => {}
            _ = places => {}
            _ = says_back => {}
            _ = speak => {}
        }
    };
    let search = async {
        let ended = search.await;
        // The room lost: the links made over HTTPS stay while they last, then it all starts again.
        while web && room.links.lock().is_ok_and(|l| !l.is_empty()) {
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
        ended
    };
    tokio::select! {
        ended = search => ended?,
        _ = over_https => {}
        _ = rest => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Over the real network (the DHT, n0's servers): the player and the fake one, in this one process, find each
    /// other as in the game, link directly and the player hears where the fake one is. Takes up to two minutes.
    #[test]
    #[ignore]
    fn the_player_finds_links_and_places_the_fake_player() {
        let net = Net::start(false);
        net.here(Some(Here { pos: [100.0, 5.0, 200.0], heading: 0.0, ground: [100.0, 3.4, 200.0], walker: None }));
        net.want(Wanted {
            web: false,
            blind: false,
            clock: None,
            me: Some("Teste-Eu".into()),
            fake: Some("Teste-Falso".into()),
            session: ["Teste-Falso".to_string()].into(),
            room: std::env::var("MAXDEV_SALA").ok().map(|code| PrivateRoom {
                code,
                password: std::env::var("MAXDEV_SENHA").unwrap_or_else(|_| "senha de teste".into()),
            }),
        });
        let started = Instant::now();
        let reached = |what: &AtomicUsize, at_least: usize| what.load(Ordering::Relaxed) >= at_least;
        while !(reached(&FOUND, 1) && reached(&LINKED, 2) && reached(&PLACES_HEARD, 10)) {
            assert!(started.elapsed() < Duration::from_secs(120), "not linked in two minutes");
            std::thread::sleep(Duration::from_millis(500));
        }
        println!("found, linked and placed in {:.0} s", started.elapsed().as_secs_f32());
        let (phase, people) = room_status();
        assert_eq!((phase, people.len(), people[0].name.as_str()), ("naSala", 1, "Teste-Falso"));
        assert!(people[0].on_foot && people[0].metres.is_some_and(|m| m < 50.0), "{people:?}");
    }

    /// Over the real network, run twice at once with the same `MAXDEV_SALA` and another `MAXDEV_NOME`: two PCs, one of them
    /// with its clock `MAXDEV_ATRASO` seconds late (and, with `MAXDEV_SEM_HORA`, going by it).
    #[test]
    #[ignore]
    fn meets_a_player_on_another_pc() {
        let var = |name: &str| std::env::var(name).unwrap_or_default();
        let net = Net::start(false);
        let walker = westplay_shared::Walker {
            on_foot: 1,
            person: 3,
            feet: [100.0, 3.4, 200.0],
            yaw: 1.5,
            ..Default::default()
        };
        net.here(Some(Here {
            pos: [100.0, 5.0, 200.0],
            heading: 0.0,
            ground: [100.0, 3.4, 200.0],
            walker: Some(walker),
        }));
        net.want(Wanted {
            me: Some(var("MAXDEV_NOME")),
            fake: None,
            session: Some(var("MAXDEV_OUTRO")).filter(|n| !n.is_empty()).into_iter().collect(),
            room: Some(PrivateRoom { code: var("MAXDEV_SALA"), password: "senha de teste".into() }),
            web: !var("MAXDEV_SITE").is_empty(),
            blind: false,
            clock: None,
        });
        // Longer when the other PC takes a while to start (GitHub's: docs/multiplayer/ESTUDO.md).
        let most = Duration::from_secs(var("MAXDEV_ESPERA").parse().unwrap_or(60));
        let started = Instant::now();
        // The Launcher's "Procurar de novo", so many seconds in.
        let mut again = var("MAXDEV_DE_NOVO").parse().ok().map(Duration::from_secs);
        while net.shared.linked_places.load(Ordering::Relaxed) < 10 {
            assert!(started.elapsed() < most, "not met in {} s", most.as_secs());
            if again.take_if(|at| started.elapsed() > *at).is_some() {
                search_again();
            }
            std::thread::sleep(Duration::from_millis(200));
        }
        let (times, body) = *net.shared.linked_body.lock().unwrap();
        println!("met in {:.0} s; character heard {times} times, {body:?}", started.elapsed().as_secs_f32());
        let body = body.expect("no character");
        assert_eq!((body.feet, body.person), ([100.0, 3.4, 200.0], 3));
        // The other one has yet to hear as much.
        std::thread::sleep(Duration::from_secs(4));
    }

    /// Over the real network: two players, each with a Launcher of their own (two `Net`s), in a private room; the fake
    /// player leaves as the friend comes; the friend's game closes and opens again, and both hear each other again.
    #[test]
    #[ignore]
    fn two_friends_meet_in_a_private_room_and_again_after_one_leaves() {
        let code =
            blake3::hash(format!("{:?} {}", std::time::SystemTime::now(), std::process::id()).as_bytes()).to_hex();
        let room = Some(PrivateRoom { code: code[..10].to_uppercase(), password: "senha de teste".into() });
        let here = |x: f64| Some(Here { pos: [x, 5.0, 200.0], heading: 0.0, ground: [x, 3.4, 200.0], walker: None });
        let (me, friend) = (Net::start(false), Net::start(false));
        me.here(here(100.0));
        friend.here(here(110.0));
        let mut shop = westplay_shared::Marked::default();
        shop.put(0, [104.0, 3.4, 203.0]);
        me.marked(shop);
        let want = |name: &str, fake: Option<&str>| Wanted {
            me: Some(name.into()),
            fake: fake.map(Into::into),
            session: BTreeSet::new(),
            room: room.clone(),
            web: false,
            blind: false,
            clock: None,
        };
        let places = |net: &Net| net.shared.linked_places.load(Ordering::Relaxed);
        let until = |what: &str, done: &dyn Fn() -> bool| {
            let started = Instant::now();
            while !done() {
                assert!(started.elapsed() < Duration::from_secs(150), "{what}: not in two and a half minutes");
                std::thread::sleep(Duration::from_millis(200));
            }
            println!("{what}: {:.0} s", started.elapsed().as_secs_f32());
        };
        me.want(want("Teste-Eu", Some("Teste-Falso")));
        friend.want(want("Teste-Amigo", None));
        until("the two linked, both ways", &|| places(&me) > 20 && places(&friend) > 20);
        until("only the friend, no fake player", &|| {
            me.shared.people() == ["Teste-Amigo"] && friend.shared.people() == ["Teste-Eu"]
        });
        until("the friend sees the shop marked", &|| friend.friends_marked() == shop);
        me.marked(Default::default());
        until("and it's gone once taken away", &|| friend.friends_marked() == Default::default());
        friend.want(Wanted::default());
        std::thread::sleep(Duration::from_secs(4));
        friend.want(want("Teste-Amigo", None));
        std::thread::sleep(Duration::from_secs(3));
        let before = (places(&me), places(&friend));
        until("linked again, both ways", &|| places(&me) > before.0 + 30 && places(&friend) > before.1 + 30);
        until("the friend once, not twice", &|| me.shared.people() == ["Teste-Amigo"]);
    }

    #[test]
    fn the_radio_goes_across_with_its_channel_and_ends_once() {
        let all = [
            Heard::Near(vec![1, 2]),
            Heard::Radio { channel: 19, mode: 2, frame: vec![9; 30] },
            Heard::End { channel: 19, beep: 4 },
        ];
        for heard in &all {
            assert_eq!(Heard::read(&heard.datagram(70_000)), Some((70_000, heard.clone())));
        }
        assert_eq!(Heard::read(b"R12"), None);
        // From the key pressed to a few frames after, on the channel it began on.
        let on = Radio { on: true, talking: true, channel: 7, mode: 1, ..Default::default() };
        let off = Radio { talking: false, channel: 8, ..on };
        let mut air = next_on_air(None, on);
        let mut frames = 1;
        while air.is_some_and(|a| a.2 > 0) {
            air = next_on_air(air, off);
            frames += 1;
        }
        assert_eq!((air, frames), (Some((7, 1, 0)), 1 + RADIO_TAIL));
        assert_eq!(next_on_air(None, off), None);
        // Loud by its own volume, on its channel only.
        let listening = Radio { talking: false, volume: 10, ..on };
        assert_eq!((radio_gain(listening, 7), radio_gain(listening, 8), radio_gain(on, 7)), (RADIO_LOUD, 0.0, 0.0));
    }

    #[test]
    fn one_speaks_at_a_time_on_a_channel() {
        let mut ids = [1u8, 2, 3].map(|b| iroh::SecretKey::from_bytes(&[b; 32]).public());
        ids.sort_by(|a, b| a.as_bytes().cmp(b.as_bytes()));
        let [a, b, c] = ids;
        let mut air = Air::default();
        assert!(air.take(b, 19, None) && air.speaker(19) == Some(b));
        assert!(!air.take(a, 19, None), "someone's speaking");
        assert!(air.take(a, 20, None), "another channel");
        air.end(a, 19);
        assert_eq!(air.speaker(19), Some(b), "only the speaker ends it");
        air.end(b, 19);
        assert!(air.take(a, 19, None));
        // Both at once: the lower key goes on, on both sides.
        let mut air = Air::default();
        assert!(!air.take(c, 19, Some(b)) && air.speaker(19).is_none());
        assert!(air.take(a, 19, Some(b)) && air.speaker(19) == Some(a));
    }

    #[test]
    fn the_fake_player_answers_only_on_its_channel() {
        let mut echo = Echo::default();
        let said = |channel| Heard::Radio { channel, mode: 0, frame: vec![1] };
        echo.keep(said(FAKE_CHANNEL + 1));
        echo.keep(Heard::End { channel: FAKE_CHANNEL, beep: 1 });
        assert!(echo.heard.is_empty());
        echo.keep(said(FAKE_CHANNEL));
        for _ in 0..END_TIMES {
            echo.keep(Heard::End { channel: FAKE_CHANNEL, beep: 1 });
        }
        assert_eq!(echo.heard.len(), 2);
    }

    #[test]
    fn the_voice_goes_to_everyone_who_would_hear_it() {
        for metres in [0.0, 20.0, 45.0, 60.0] {
            assert!(hears([100.0, 0.0, 0.0], [100.0 + metres, 0.0, 0.0]));
        }
        assert!(!hears([0.0; 3], [100.0, 0.0, 0.0]));
        assert_eq!(voice::gain_at(VOICE_WITHIN), 0.0);
    }

    #[test]
    fn a_private_room_is_its_code_and_password_and_no_one_elses() {
        let room =
            |code: &str, password: &str| room_keys(Some(&PrivateRoom { code: code.into(), password: password.into() }));
        assert_eq!(room("ABCDE23456", ""), room("ABCDE23456", ""));
        let all = [room_keys(None), room("ABCDE23456", ""), room("ABCDE23457", ""), room("ABCDE23456", "x")];
        for (i, a) in all.iter().enumerate() {
            for b in &all[i + 1..] {
                assert!(a.0 != b.0 && a.1 != b.1);
            }
        }
        // As typed, with a hyphen or in small letters: the same room; nothing typed: none.
        let mut settings = crate::settings::MultiplayerSettings { room: " abcde-23456 ".into(), ..Default::default() };
        assert_eq!(settings.private_room().unwrap().code, "ABCDE23456");
        settings.room = " - ".into();
        assert!(settings.private_room().is_none());
    }

    #[test]
    fn players_of_plainly_different_sessions_are_told_apart() {
        let session = |names: &[&str]| names.iter().map(|n| (*n).to_owned()).collect::<BTreeSet<_>>();
        let mine = session_hashes(&session(&["Ana", "Bia", "Caio"]), "Eu");
        let same = session_hashes(&session(&["Bia", "Caio", "Eu"]), "Ana");
        let other = session_hashes(&session(&["Davi", "Enzo", "Fábio"]), "Gil");
        assert!(!another_session(&mine, &same) && another_session(&mine, &other));
        // Too few names to tell (two friends alone): not left out.
        assert!(!another_session(&mine, &session_hashes(&session(&["X"]), "Gil")));
        assert!(!another_session(&mine, &[]));
        let many: BTreeSet<String> = (0..128).map(|i| format!("Jogador {i}")).collect();
        assert_eq!(session_hashes(&many, "Eu").len(), SESSION_HASHES);
    }

    /// The owner's case (2026-12-27): no names from the game's log on either PC, the same Convoy. Over the network, in
    /// everyone's room: `cargo test -p westplay-host --release -- --ignored two_friends_without_a_log --nocapture`.
    #[test]
    #[ignore]
    fn two_friends_without_a_log_meet_by_the_convoys_clock() {
        // Far from any real session's clock, and one more in another session.
        let clock = 900_000_000 + i64::from(std::process::id());
        let want = |name: &str, clock: i64| Wanted {
            me: Some(name.into()),
            blind: true,
            clock: Some(clock),
            ..Wanted::default()
        };
        let nets = [Net::start(false), Net::start(false), Net::start(false)];
        nets[0].want(want("Teste-Relogio-A", clock));
        nets[1].want(want("Teste-Relogio-B", clock + 2));
        nets[2].want(want("Teste-Relogio-C", clock + 5_000));
        let linked = |net: &Net| net.shared.real.load(Ordering::Relaxed);
        let started = Instant::now();
        while !(linked(&nets[0]) && linked(&nets[1])) {
            assert!(started.elapsed() < Duration::from_secs(150), "A and B didn't meet");
            std::thread::sleep(Duration::from_millis(500));
        }
        println!("A and B met in {:.0} s", started.elapsed().as_secs_f32());
        std::thread::sleep(Duration::from_secs(20));
        assert!(linked(&nets[0]) && linked(&nets[1]), "still linked");
        assert!(!linked(&nets[2]), "C is in another Convoy");
    }

    /// The owner's friend (2026-12-27): in the Convoy, out of the private room, to the automatic mode, where the owner
    /// has been waiting alone for a while. Over the network, as the one above.
    #[test]
    #[ignore]
    fn a_friend_leaving_the_private_room_meets_who_waits_without_one() {
        let clock = 800_000_000 + i64::from(std::process::id());
        let want = |name: &str, room: Option<PrivateRoom>| Wanted {
            me: Some(name.into()),
            blind: true,
            clock: Some(clock),
            room,
            ..Wanted::default()
        };
        let room = PrivateRoom { code: format!("SAIDA{}", std::process::id()), password: String::new() };
        let nets = [Net::start(false), Net::start(false)];
        nets[0].want(want("Teste-Espera", None));
        nets[1].want(want("Teste-Sai", Some(room)));
        let linked = |net: &Net| net.shared.real.load(Ordering::Relaxed);
        std::thread::sleep(Duration::from_secs(45));
        assert!(!linked(&nets[0]) && !linked(&nets[1]), "one in the room, the other not");
        nets[1].want(want("Teste-Sai", None));
        let started = Instant::now();
        while !(linked(&nets[0]) && linked(&nets[1])) {
            assert!(started.elapsed() < Duration::from_secs(150), "they didn't meet");
            std::thread::sleep(Duration::from_millis(500));
        }
        println!("they met {:.0} s after leaving the room", started.elapsed().as_secs_f32());
    }

    #[test]
    fn the_convoys_clock_tells_the_session() {
        assert!(same_clock(Some(9_000), Some(9_004), false) && same_clock(Some(9_004), Some(9_000), false));
        assert!(!same_clock(Some(9_000), Some(9_020), false), "another server");
        assert!(same_clock(Some(9_000), Some(9_020), true), "linked: one of them in a menu");
        assert!(!same_clock(Some(9_000), Some(12_000), true), "gone to another server");
        assert!(!same_clock(None, Some(9_000), true) && !same_clock(Some(9_000), None, true));
    }

    #[test]
    fn a_friend_in_another_server_is_told_until_they_come() {
        let mut list = Vec::new();
        note_elsewhere(&mut list, "Bia", true);
        note_elsewhere(&mut list, "Ana", true);
        note_elsewhere(&mut list, "Bia", true);
        assert_eq!(list.iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>(), ["Ana", "Bia"]);
        note_elsewhere(&mut list, "Bia", false);
        assert_eq!(list.len(), 1);
    }

    #[test]
    fn a_body_on_foot_goes_and_comes_back_whole() {
        let body = Body { feet: [12_345.5, 7.25, -98_765.125], yaw: 1.5, person: 3, doing: 0, held: Default::default() };
        assert_eq!(Body::read(&Body::datagram(Some(body))), Some(Some(body)));
        let dressed = Body { person: 7 | 0xfedcba << 8, ..body };
        assert_eq!(Body::read(&Body::datagram(Some(dressed))), Some(Some(dressed)));
        // At a gesture; and as a version before the gestures says it.
        for which in 0..13 {
            let at_it = Body { doing: westplay_shared::doing_word(Some(which)), ..dressed };
            let sent = Body::datagram(Some(at_it));
            let read = Body::read(&sent).flatten().unwrap();
            assert_eq!((read, westplay_shared::gesture_in(read.doing)), (at_it, Some(which)));
            assert_eq!(Body::read(&sent[..sent.len() - 1]), Some(Some(dressed)));
        }
        // Something had sitting: sitting still, for a version before it too.
        for what in [None, Some(10), Some(11), Some(12)] {
            let doing = westplay_shared::doing_word(Some(8)) | westplay_shared::seated_word(what);
            assert_eq!((westplay_shared::gesture_in(doing), westplay_shared::seated_in(doing)), (Some(8), what));
            assert!(doing < 32);
        }
        assert_eq!(westplay_shared::seated_in(westplay_shared::doing_word(Some(10))), None);
        // Crouched, no gesture.
        let low = Body { doing: westplay_shared::DOING_CROUCHED, ..dressed };
        assert_eq!(Body::read(&Body::datagram(Some(low))), Some(Some(low)));
        assert_eq!(westplay_shared::gesture_in(low.doing), None);
        // The nozzle in the hand; cut short, or as a version before reads it: empty hands.
        let held = westplay_shared::Held {
            flags: westplay_shared::Held::NOZZLE,
            pump: [12_340.0, 7.0, -98_760.0],
            side: [2.5, 0.0, -0.25],
            rise: [-3; 32],
            ..Default::default()
        };
        let sent = Body::datagram(Some(Body { held, ..dressed }));
        assert!(sent.len() < 200, "{}", sent.len());
        assert_eq!(Body::read(&sent), Some(Some(Body { held, ..dressed })));
        assert_eq!(Body::read(&sent[..sent.len() - 1]), Some(Some(dressed)));
        // As a version before the outfits says it: the person alone.
        let old = Body::read(&Body::datagram(Some(dressed))[..31]);
        assert_eq!(old, Some(Some(Body { person: 7, ..body })));
        assert_eq!(Body::read(&Body::datagram(None)), Some(None), "in the cab");
        assert_eq!(Body::read(&[b'A', 1, 0, 1, 2]), None, "cut short");
        assert_eq!(Body::read(b"P123"), None);
    }

    #[test]
    fn the_fake_player_walks_its_circle_facing_the_way_it_goes() {
        // The game's way: 0 north (-z), growing to the left; facing the way the circle goes (the angle growing).
        let heading = |dx: f64, dz: f64| ((-dx).atan2(-dz) as f32).rem_euclid(std::f32::consts::TAU);
        for angle in [0.0f64, 0.7, 2.0, 4.0] {
            let (sin, cos) = angle.sin_cos();
            let yaw = (sin.atan2(-cos) as f32).rem_euclid(std::f32::consts::TAU);
            let (dx, dz) = (-sin, cos);
            assert!((yaw - heading(dx, dz)).abs() < 1e-4, "at {angle}: {yaw} vs {}", heading(dx, dz));
        }
    }
}
