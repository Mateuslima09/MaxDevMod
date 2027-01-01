//! The probes' and diagnostics' switches (owner 2026-12-09: "toda sonda ou diagnóstico nasce atrás de uma chave na tela
//! de administrador do Launcher, desligada por padrão"). The game had got heavy in the cities with every test
//! running at once, so each probe runs only with its own switch and the general one on: [`HostBlock::probes`]
//! carries them, bit [`Probe`] each and [`ALL_ON`] for the general one. Nothing set (a fresh install, an older
//! engine, the engine not running): everything off.
//!
//! [`HostBlock::probes`]: crate::HostBlock::probes

/// One probe or diagnostic of the plugin's, by its bit in [`crate::HostBlock::probes`]. The Launcher's admin screen
/// lists the same bits (`launcher/ui/js/08-admin.js`, `SONDAS`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum Probe {
    /// Where the game keeps the seat's adjustment (`character/seat_probe.rs`): about 1 MB read 5 times a second.
    Seat = 0,
    /// Where the game keeps a person's animation time (`character/probe.rs`), and two people made for the test.
    Animation = 1,
    /// The walk's timing measured every frame (`character/meter.rs`).
    Measure = 2,
    /// The mirrors' passes and camera, read back from the GPU in reverse (`mirror_probe`, `mirror_camera_probe`).
    Mirror = 3,
    /// The game's GPU queries counted (`query_probe`: its own hooks, made only once this is on).
    Queries = 4,
    /// The interface's draws and the virtual mirrors (`hide_virtual`).
    Interface = 5,
    /// What is drawn into the reversing camera's picture (`rear_camera`).
    RearCamera = 6,
    /// The dirt's shaders and pieces (`dirt_probe`'s summaries and scene sampling; `dirt_trace` with Ver peças).
    Dirt = 7,
    /// The brakes' smoke and fade, in the log every second or three.
    Brakes = 8,
    /// The cab's ceiling light, in the log every 10 s.
    CabLight = 9,
    /// The floating screen's search for the cab, in the log every 10 s.
    FloatScreen = 10,
    /// Every kind of texture the game makes (`textures.txt`, rewritten every 5 s).
    Textures = 11,
    /// Mapa Vivo's probe: the game's memory read for its map, once a session (it was a file in Documents before).
    MapaVivo = 12,
    /// Multiplayer: who is in the Convoy session, read from the game's log, in the host's log when it changes.
    Multiplayer = 13,
    /// A fake player in the multiplayer's room, in the Launcher itself, named after a real player of the session: to
    /// test alone (the owner has no second PC).
    FakePlayer = 14,
    /// What Windows shows of the mouse (cursor, its clip, raw input) as the game's menus open and close in a
    /// Convoy, where the game doesn't pause: to find the menus there.
    GameMenu = 15,
    /// The PX radio's test (`radio_px/echo.rs`): what's said with its talk key held comes back as over the radio,
    /// with the beep.
    RadioEcho = 16,
    /// The cab's depth written to files, four times (`depth_probe`), and hiding by it on meanwhile (`cab_depth`).
    CabDepth = 17,
    /// Multiplayer: players also find each other over HTTPS (`host/web_find.rs`), for a network that blocks UDP; only
    /// their characters go that way.
    WebPath = 18,
    /// The trailer's legs of the game's own moved as the player cranks them (`character/legs.rs`).
    TrailerLegs = 19,
    /// The convenience store walked into, its shelves, clerk and bathroom, till the owner has tried it
    /// (`character/room.rs`).
    ShopRoom = 20,
    /// The hotel (`character/hotel.rs`): marked, walked into, its room rented, till the owner has tried it.
    Hotel = 21,
}

impl Probe {
    pub const ALL: [Probe; 22] = [
        Probe::Seat,
        Probe::Animation,
        Probe::Measure,
        Probe::Mirror,
        Probe::Queries,
        Probe::Interface,
        Probe::RearCamera,
        Probe::Dirt,
        Probe::Brakes,
        Probe::CabLight,
        Probe::FloatScreen,
        Probe::Textures,
        Probe::MapaVivo,
        Probe::Multiplayer,
        Probe::FakePlayer,
        Probe::GameMenu,
        Probe::RadioEcho,
        Probe::CabDepth,
        Probe::WebPath,
        Probe::TrailerLegs,
        Probe::ShopRoom,
        Probe::Hotel,
    ];

    pub const fn bit(self) -> u32 {
        1 << self as u32
    }

    /// Its short name in the log (`probes: on seat, dirt`).
    pub const fn name(self) -> &'static str {
        match self {
            Probe::Seat => "seat",
            Probe::Animation => "animation",
            Probe::Measure => "measure",
            Probe::Mirror => "mirror",
            Probe::Queries => "queries",
            Probe::Interface => "interface",
            Probe::RearCamera => "rear camera",
            Probe::Dirt => "dirt",
            Probe::Brakes => "brakes",
            Probe::CabLight => "cab light",
            Probe::FloatScreen => "floating screen",
            Probe::Textures => "textures",
            Probe::MapaVivo => "mapa vivo",
            Probe::Multiplayer => "multiplayer",
            Probe::FakePlayer => "fake player",
            Probe::GameMenu => "game menu",
            Probe::RadioEcho => "radio echo",
            Probe::CabDepth => "cab depth",
            Probe::WebPath => "web path",
            Probe::TrailerLegs => "trailer legs",
            Probe::ShopRoom => "shop room",
            Probe::Hotel => "hotel",
        }
    }
}

/// The general switch: without it, no probe runs whatever its own switch says.
pub const ALL_ON: u32 = 1 << 31;

/// Every probe's bit, the general one's too: what a saved value is held to.
pub const KNOWN: u32 = ALL_ON | ((1 << Probe::ALL.len()) - 1);

/// The probes that run with `value` (as [`crate::HostBlock::probes`] carries it): its own bits, if the general one is
/// set; none otherwise.
pub const fn effective(value: u32) -> u32 {
    if value & ALL_ON != 0 { value & KNOWN & !ALL_ON } else { 0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn off_unless_the_general_switch_is_on() {
        assert_eq!(effective(0), 0);
        assert_eq!(effective(Probe::Seat.bit() | Probe::Dirt.bit()), 0);
        assert_eq!(effective(ALL_ON), 0);
        assert_eq!(effective(ALL_ON | Probe::Seat.bit()), Probe::Seat.bit());
    }

    #[test]
    fn unknown_bits_are_dropped() {
        assert_eq!(effective(ALL_ON | 1 << 22 | Probe::MapaVivo.bit()), Probe::MapaVivo.bit());
    }

    #[test]
    fn bits_are_distinct_and_in_order() {
        for (i, probe) in Probe::ALL.iter().enumerate() {
            assert_eq!(probe.bit(), 1 << i);
        }
    }
}
