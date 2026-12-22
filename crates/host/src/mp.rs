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
//! - **Private rooms** (owner 2026-12-21): with a code (and a password, if they want one) the players join a room of
//!   their own instead, whose topic and secret come from both: without them no one finds it, and only its players are
//!   seen and heard. There the names needn't match the session's list, but a player who is plainly in another
//!   session (the two lists have no one in common) is still left out.
//!
//! For now only behind the probes (the Launcher's admin screen, off by default): "Multijogador (Convoy)" joins the
//! room; "Jogador de teste" adds a fake player in this same Launcher, named after a real player of the session,
//! that walks around the player and says back what they say, so the owner can test alone (he has no second PC).

use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use distributed_topic_tracker::{AutoDiscoveryGossip, Config, RecordPublisher, TopicId};
use iroh::EndpointId;
use iroh::endpoint::Connection;
use iroh_gossip::Event;

use crate::mic::{Mic, Said};
use crate::voice::{self, Mixer};

/// The room every MaxDevMod player in a Convoy of ETS2 joins (the session itself is checked by name afterwards).
const ROOM: &str = "maxdevmod-convoy-ets2-v1";
/// The room's shared secret (the DHT's records are encrypted with it: only MaxDevMod reads them).
const ROOM_SECRET: &[u8] = b"maxdevmod-convoy-v1";
/// The direct link's protocol.
const ALPN: &[u8] = b"maxdevmod/mp/1";
/// How often a node says hello, and sends where it is.
const HELLO_EVERY: Duration = Duration::from_secs(3);
const PLACE_EVERY: Duration = Duration::from_millis(100);
/// The player's voice goes to those within this (metres): past 45 m it isn't heard (`voice::gain_at`), and one copy
/// goes to each, so with many players this keeps the upload to who hears it. A margin for where they were last said to be.
const VOICE_WITHIN: f64 = 70.0;
/// The fake player's walk around the player: how far, and how fast it goes round (radians a second).
const FAKE_RADIUS: f64 = 8.0;
const FAKE_TURN: f64 = 0.2;
/// How far the player may go from the fake player's spot before it moves to them (metres).
const FAKE_MOVES_PAST: f64 = 300.0;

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

/// How the room is, for the Launcher's screen ([`room_status`]).
struct Status {
    wanted: bool,
    /// When the player's node last was in a room, and who it's linked with there.
    inside: Option<Instant>,
    people: Vec<String>,
}

static STATUS: Mutex<Status> = Mutex::new(Status { wanted: false, inside: None, people: Vec::new() });

/// The room now: `("fora", [])` not looking (no game, no Convoy session, or off), `"procurando"` no one in it yet,
/// `"naSala"` with the players linked.
pub fn room_status() -> (&'static str, Vec<String>) {
    let status = STATUS.lock().unwrap_or_else(|e| e.into_inner());
    if !status.wanted {
        ("fora", Vec::new())
    } else if status.inside.is_some_and(|at| at.elapsed() < Duration::from_secs(2)) && !status.people.is_empty() {
        ("naSala", status.people.clone())
    } else {
        ("procurando", Vec::new())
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
    /// The private room to be in, instead of everyone's.
    pub room: Option<PrivateRoom>,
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
    /// The push-to-talk key (0: the microphone opens by itself), as [`Net::voice`] last said.
    talk_key: Arc<AtomicU32>,
    /// Whether the player is speaking now (the microphone's gate open).
    talking: AtomicBool,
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
            talk_key: Arc::new(AtomicU32::new(0)),
            talking: AtomicBool::new(false),
            volume: AtomicU32::new(100),
            card: AtomicBool::new(true),
            names: AtomicBool::new(true),
            nearest: AtomicUsize::new(10),
            talkers: Mutex::new(westplay_shared::Talkers::default()),
            avatars: Mutex::new(westplay_shared::Avatars::default()),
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

    /// How the microphone opens (by itself, or only while `key`, a virtual-key code, is held), how loud the others
    /// play (percent) and whether the card of who's speaking shows.
    pub fn voice(&self, push_to_talk: bool, key: u32, volume: u16, card: bool, names: bool) {
        self.shared.talk_key.store(if push_to_talk { key } else { 0 }, Ordering::Relaxed);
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
    loop {
        let now = shared.wanted.lock().map(|w| w.clone()).unwrap_or_default();
        keep(&mut me, now.me.clone(), &now.room, &shared, false);
        keep(&mut fake, now.fake.clone(), &now.room, &shared, true);
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
}

/// A node under way: its name, its room and its task.
type Running = (String, Option<PrivateRoom>, tokio::task::JoinHandle<()>);

fn keep(
    slot: &mut Option<Running>,
    name: Option<String>,
    room: &Option<PrivateRoom>,
    shared: &Arc<Shared>,
    fake: bool,
) {
    if slot.as_ref().map(|(n, _, _)| n) == name.as_ref() && slot.as_ref().is_none_or(|(_, r, _)| r == room) {
        return;
    }
    if let Some((old, _, task)) = slot.take() {
        task.abort();
        crate::log!("multijogador: {} saiu da sala", label(&old, fake));
    }
    if let Some(name) = name {
        // Joining waits until someone else is in the room: on a task of its own, so the other node (the fake
        // player) starts meanwhile.
        let (who, shared, private) = (name.clone(), shared.clone(), room.clone());
        let task = tokio::spawn(async move {
            if let Err(e) = node(who.clone(), shared, fake, private).await {
                crate::log!("multijogador: {} não entrou na sala ({e:#})", label(&who, fake));
            }
        });
        *slot = Some((name, room.clone(), task));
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
    links: Mutex<HashMap<EndpointId, Connection>>,
    dialing: Mutex<HashSet<EndpointId>>,
    /// Where each linked player last said they were.
    places: Mutex<HashMap<EndpointId, [f64; 3]>>,
    /// The dials under way, stopped with the node.
    tasks: Mutex<Vec<tokio::task::AbortHandle>>,
    /// The fake player's echo of the player's voice.
    echo: Mutex<Echo>,
    /// When each linked player's voice was last heard.
    spoke: Mutex<HashMap<EndpointId, Instant>>,
    /// Each linked player on foot, as they last said (`A`), and when.
    bodies: Mutex<HashMap<EndpointId, (Body, Instant)>>,
}

/// A player on foot as they say it: their feet, their body's heading (radians, the game's way) and their person.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Body {
    feet: [f64; 3],
    yaw: f32,
    person: u32,
}

impl Body {
    /// As a datagram: `A`, 1 on foot (0: in the cab, nothing after), the person, the feet (3 f64), the heading.
    fn datagram(body: Option<Body>) -> Vec<u8> {
        let mut datagram = Vec::with_capacity(31);
        datagram.push(b'A');
        datagram.push(u8::from(body.is_some()));
        if let Some(body) = body {
            datagram.push(body.person.min(255) as u8);
            for v in body.feet {
                datagram.extend_from_slice(&v.to_le_bytes());
            }
            datagram.extend_from_slice(&body.yaw.to_le_bytes());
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
                (feet.iter().all(|v| v.is_finite()) && yaw.is_finite())
                    .then_some(Some(Body { feet, yaw, person: u32::from(*person) }))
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
    heard: Vec<Vec<u8>>,
    last_heard: Option<Instant>,
    playing: std::collections::VecDeque<Vec<u8>>,
}

/// The most of the player's voice the fake player keeps to say back (10 s).
const ECHO_MOST: usize = 500;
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
        if let Ok(mut links) = self.links.lock() {
            links.insert(id, connection.clone());
        }
        LINKED.fetch_add(1, Ordering::Relaxed);
        crate::log!("multijogador: {} ligado direto com \"{}\"", self.label(), self.name_of(&id));
        while let Ok(datagram) = connection.read_datagram().await {
            self.take(&id, &datagram);
        }
        if let Ok(mut links) = self.links.lock() {
            links.remove(&id);
        }
        if let Ok(mut places) = self.places.lock() {
            places.remove(&id);
        }
        if let Ok(mut bodies) = self.bodies.lock() {
            bodies.remove(&id);
        }
        if let Some(mixer) = self.shared.mixer.get() {
            mixer.forget(key(&id));
        }
        crate::log!("multijogador: {} perdeu a ligação com \"{}\"", self.label(), self.name_of(&id));
    }

    /// A datagram from a linked player: where they are (`P`, then x, y, z as f64) or their sound (`V`, then a
    /// frame number and the µ-law samples).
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
                    PLACES_HEARD.fetch_add(1, Ordering::Relaxed);
                }
            }
            Some(b'A') => {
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
            Some(b'V') if datagram.len() > 5 && self.fake => {
                if let Ok(mut echo) = self.echo.lock()
                    && echo.heard.len() < ECHO_MOST
                {
                    echo.heard.push(datagram[5..].to_vec());
                    echo.last_heard = Some(Instant::now());
                }
            }
            Some(b'V') if datagram.len() > 5 => {
                if let Ok(mut spoke) = self.spoke.lock() {
                    spoke.insert(*id, Instant::now());
                }
                if let Some(mixer) = self.shared.mixer.get() {
                    mixer.push(key(id), &datagram[5..]);
                }
            }
            _ => {}
        }
    }

    /// Who the player is linked with, for the Launcher's screen.
    fn tell_status(&self) {
        if self.fake {
            return;
        }
        let links: Vec<EndpointId> = self.links.lock().map(|l| l.keys().copied().collect()).unwrap_or_default();
        let mut people: Vec<String> = links.iter().map(|id| self.name_of(id)).collect();
        people.sort();
        let mut status = STATUS.lock().unwrap_or_else(|e| e.into_inner());
        status.inside = Some(Instant::now());
        status.people = people;
    }

    /// A hello heard: of the same session, linked (the lower key dials); else let go.
    fn heard(self: &Arc<Self>, id: EndpointId, name: &str, theirs: &[u32], told: &mut HashMap<String, bool>) {
        if id == self.me || name == self.name {
            return;
        }
        let same = match self.shared.wanted.lock() {
            // The fake player links only to the player it plays for.
            Ok(wanted) if self.fake => wanted.me.as_deref() == Some(name),
            Ok(wanted) => {
                wanted.session.contains(name)
                    || self.private && !another_session(&session_hashes(&wanted.session, &self.name), theirs)
            }
            Err(_) => false,
        };
        if !self.fake && told.get(name) != Some(&same) {
            told.insert(name.to_owned(), same);
            if same {
                FOUND.fetch_add(1, Ordering::Relaxed);
                crate::log!("multijogador: achou \"{name}\"{}", if self.private { " na sala privada" } else { ", que está na mesma sessão" });
            } else {
                crate::log!("multijogador: achou \"{name}\", que não está na lista desta sessão: ignorado");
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

    /// Sends a datagram to every linked player.
    fn send(&self, datagram: Vec<u8>) {
        let datagram = bytes::Bytes::from(datagram);
        let links: Vec<Connection> = self.links.lock().map(|l| l.values().cloned().collect()).unwrap_or_default();
        for link in links {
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
            if places.get(&id).is_none_or(|at| hears(here.pos, *at)) {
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
            let body = here.walker.map(|w| Body { feet: w.feet, yaw: w.yaw, person: w.person });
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
        Some(([feet[0], feet[1] + FAKE_EYES, feet[2]], Some(Body { feet, yaw, person: westplay_shared::AVATAR_FINDS_GROUND })))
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
            if rank < nearest && gain > 0.0 {
                let talking = spoke.get(id).is_some_and(|when| when.elapsed() < TALKING_FOR);
                talkers.talkers[talkers.count as usize] =
                    westplay_shared::Talker::new(&self.name_of(id), talking, *distance as f32);
                talkers.count += 1;
            }
            if log {
                crate::log!(
                    "multijogador: \"{}\" a {distance:.0} m (volume {:.0}%)",
                    self.name_of(id),
                    gain * 100.0
                );
            }
        }
        self.tell(talkers);
        // The players on foot, the nearest first, for the plugin to put their people in the game.
        let bodies: Vec<(EndpointId, Body)> = self
            .bodies
            .lock()
            .map(|b| b.iter().filter(|(_, (_, when))| when.elapsed() < BODY_FOR).map(|(id, (b, _))| (*id, *b)).collect())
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
                spare: 0,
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

/// Whether someone at `there` may hear the player at `here` ([`VOICE_WITHIN`]).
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
            self.0.shared.talking.store(false, Ordering::Relaxed);
            self.0.tell(westplay_shared::Talkers::default());
            if let Ok(mut avatars) = self.0.shared.avatars.lock() {
                *avatars = westplay_shared::Avatars::default();
            }
        }
    }
}

/// One player in the room, until stopped.
async fn node(name: String, shared: Arc<Shared>, fake: bool, private: Option<PrivateRoom>) -> anyhow::Result<()> {
    let started = Instant::now();
    let is_private = private.is_some();
    // Off the network's threads: the many turns of the hash.
    let (topic, secret) = tokio::task::spawn_blocking(move || room_keys(private.as_ref())).await?;
    let secret_key = iroh::SecretKey::generate();
    let signing_key = ed25519_dalek::SigningKey::from_bytes(&secret_key.to_bytes());
    let endpoint = iroh::Endpoint::builder(iroh::endpoint::presets::N0).secret_key(secret_key).bind().await?;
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
        links: Mutex::new(HashMap::new()),
        dialing: Mutex::new(HashSet::new()),
        places: Mutex::new(HashMap::new()),
        tasks: Mutex::new(Vec::new()),
        echo: Mutex::new(Echo::default()),
        spoke: Mutex::new(HashMap::new()),
        bodies: Mutex::new(HashMap::new()),
    });
    let _leave = Leave(room.clone());
    let gossip = iroh_gossip::Gossip::builder().spawn(endpoint.clone());
    let _router = iroh::protocol::Router::builder(endpoint.clone())
        .accept(iroh_gossip::ALPN, gossip.clone())
        .accept(ALPN, Door(room.clone()))
        .spawn();
    let publisher =
        RecordPublisher::new(TopicId::new(topic), signing_key, None, secret, Config::default());
    crate::log!("multijogador: {} procurando a sala{}", room.label(), if is_private { " privada" } else { "" });
    let (sender, mut receiver) = gossip.subscribe_and_join_with_auto_discovery(publisher).await?.split().await?;
    crate::log!("multijogador: {} entrou na sala em {:.0} s", room.label(), started.elapsed().as_secs_f32());

    let hello = async {
        let line = |n: u64| {
            let mut line = serde_json::json!({ "v": 1, "hello": name, "id": room.me.to_string(), "n": n });
            if is_private && !fake {
                // Who's in the session, as hashes: the others tell by it whether they're in the same one.
                let session = room.shared.wanted.lock().map(|w| w.session.clone()).unwrap_or_default();
                line["s"] = session_hashes(&session, &name).into();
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
            let theirs: Vec<u32> = said
                .get("s")
                .and_then(|v| v.as_array())
                .map(|list| list.iter().take(SESSION_HASHES).filter_map(|v| u32::try_from(v.as_u64()?).ok()).collect())
                .unwrap_or_default();
            room.heard(id, heard, &theirs, &mut told);
        }
    };
    let places = async {
        let mut every = tokio::time::interval(PLACE_EVERY);
        let mut logged = Instant::now();
        let mut spot = None;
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
        let _mic = Mic::open(out, room.shared.talk_key.clone());
        let (mut n, mut frames): (u32, u32) = (0, 0);
        while let Some(what) = said.recv().await {
            match what {
                Said::Frame(samples) => {
                    let mut datagram = Vec::with_capacity(5 + samples.len());
                    datagram.push(b'V');
                    datagram.extend_from_slice(&n.to_le_bytes());
                    datagram.extend(samples.iter().map(|&s| voice::ulaw_encode(s)));
                    room.send_near(datagram);
                    n = n.wrapping_add(1);
                    frames += 1;
                    room.shared.talking.store(true, Ordering::Relaxed);
                }
                Said::Done => {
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
                    crate::log!("multijogador: jogador de teste repetindo {:.1} s do que você falou", heard.len() as f32 * 0.02);
                    echo.playing.extend(heard);
                    echo.last_heard = None;
                }
                echo.playing.pop_front()
            });
            let Some(frame) = frame else { continue };
            let mut datagram = Vec::with_capacity(5 + voice::FRAME);
            datagram.push(b'V');
            datagram.extend_from_slice(&n.to_le_bytes());
            datagram.extend_from_slice(&frame);
            room.send(datagram);
            n = n.wrapping_add(1);
        }
    };
    tokio::select! {
        _ = hello => {}
        _ = listen => {}
        _ = places => {}
        _ = says_back => {}
        _ = speak => {}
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
            me: Some("Teste-Eu".into()),
            fake: Some("Teste-Falso".into()),
            session: ["Teste-Falso".to_string()].into(),
            room: std::env::var("MAXDEV_SALA")
                .ok()
                .map(|code| PrivateRoom { code, password: "senha de teste".into() }),
        });
        let started = Instant::now();
        let reached = |what: &AtomicUsize, at_least: usize| what.load(Ordering::Relaxed) >= at_least;
        while !(reached(&FOUND, 1) && reached(&LINKED, 2) && reached(&PLACES_HEARD, 10)) {
            assert!(started.elapsed() < Duration::from_secs(120), "not linked in two minutes");
            std::thread::sleep(Duration::from_millis(500));
        }
        println!("found, linked and placed in {:.0} s", started.elapsed().as_secs_f32());
        assert_eq!(room_status(), ("naSala", vec!["Teste-Falso".to_owned()]));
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
        let room = |code: &str, password: &str| {
            room_keys(Some(&PrivateRoom { code: code.into(), password: password.into() }))
        };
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

    #[test]
    fn a_body_on_foot_goes_and_comes_back_whole() {
        let body = Body { feet: [12_345.5, 7.25, -98_765.125], yaw: 1.5, person: 3 };
        assert_eq!(Body::read(&Body::datagram(Some(body))), Some(Some(body)));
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
