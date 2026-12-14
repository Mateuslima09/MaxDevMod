//! Changing seats in the cab (owner 2026-12-10: "three seats in the truck, the driver's, the passenger's and the
//! bed, and I look at one and a balloon says press E to go there"): the app's choices, as
//! [`crate::HostBlock::cab_seats`] carries them to the plugin.

/// The key changing seats at first: E (the owner's example), a Windows virtual-key code.
pub const SEAT_KEY: u32 = 0x45;
/// How far behind the driver's head the eyes go sitting on the bed at first, and the most and least it can be set
/// to (centimetres, along the truck). 100 at first put them at the cab's back wall (owner's test, 2026-12-10).
pub const BED_DISTANCE: u32 = 55;
pub const BED_DISTANCE_LEAST: u32 = 20;
pub const BED_DISTANCE_MOST: u32 = 100;

/// What the player chose in the app.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CabSeats {
    /// Changing seats in the cab at all.
    pub enabled: bool,
    /// The balloon over the seat looked at ("press E to go to ..."); hidden, the key still works.
    pub bubble: bool,
    /// The bed among the places to go (a cab without one: off).
    pub bed: bool,
    /// Getting in by the passenger's door too (Modo Personagem), onto the passenger's seat.
    pub passenger_door: bool,
    /// Staying on (and changing to) any seat with the truck moving (owner 2026-12-10: "if they want to drive from the
    /// passenger's seat, or the bed, they turn it on"); off at first: moving off takes them back to the driver's.
    pub while_moving: bool,
    /// The key, a Windows virtual-key code (1 to 254).
    pub key: u32,
    /// How far behind the driver's head the bed is (centimetres).
    pub bed_distance: u32,
}

impl Default for CabSeats {
    fn default() -> Self {
        Self {
            enabled: true,
            bubble: true,
            bed: true,
            passenger_door: true,
            while_moving: false,
            key: SEAT_KEY,
            bed_distance: BED_DISTANCE,
        }
    }
}

/// Set once the app has said (a bridge of zeroes is "not said yet": the defaults).
const SAID: u32 = 1 << 31;

impl CabSeats {
    /// As [`crate::HostBlock::cab_seats`] carries it: bit 31 said, bits 0..5 the switches (on, balloon, bed,
    /// passenger's door, while moving), bits 8..16 the key, bits 16..24 the bed's distance.
    pub fn pack(self) -> u32 {
        let key = if (1..=254).contains(&self.key) { self.key } else { SEAT_KEY };
        let bed = self.bed_distance.clamp(BED_DISTANCE_LEAST, BED_DISTANCE_MOST);
        SAID | u32::from(self.enabled)
            | u32::from(self.bubble) << 1
            | u32::from(self.bed) << 2
            | u32::from(self.passenger_door) << 3
            | u32::from(self.while_moving) << 4
            | key << 8
            | bed << 16
    }

    /// Back from [`Self::pack`]; the defaults until the app has said.
    pub fn unpack(bits: u32) -> Self {
        if bits & SAID == 0 {
            return Self::default();
        }
        let key = (bits >> 8) & 0xff;
        let bed = (bits >> 16) & 0xff;
        Self {
            enabled: bits & 1 != 0,
            bubble: bits & 1 << 1 != 0,
            bed: bits & 1 << 2 != 0,
            passenger_door: bits & 1 << 3 != 0,
            while_moving: bits & 1 << 4 != 0,
            key: if (1..=254).contains(&key) { key } else { SEAT_KEY },
            bed_distance: bed.clamp(BED_DISTANCE_LEAST, BED_DISTANCE_MOST),
        }
    }
}

/// The most a seat's camera is moved each way (centimetres).
pub const NUDGE_MOST: i32 = 60;

/// Where the cab's camera sits on a seat, moved from its place (owner 2026-12-12: "the bed's higher on some trucks,
/// I end up inside it: up and down, forward and back, to the sides, for each place"): centimetres, as sitting facing
/// the windscreen. Set on the phone's Personagem app, as [`crate::HostBlock::seat_nudges`] carries it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SeatNudge {
    /// To the right (+) or left (-).
    pub side: i32,
    pub up: i32,
    /// Toward the windscreen (+) or back (-).
    pub forward: i32,
}

impl SeatNudge {
    /// Bit 31 said; bits 0..8, 8..16, 16..24: side, up, forward, each plus 128.
    pub fn pack(self) -> u32 {
        let b = |v: i32| (v.clamp(-NUDGE_MOST, NUDGE_MOST) + 128) as u32;
        SAID | b(self.side) | b(self.up) << 8 | b(self.forward) << 16
    }

    /// Back from [`Self::pack`]; none until said.
    pub fn unpack(bits: u32) -> Self {
        if bits & SAID == 0 {
            return Self::default();
        }
        let v = |shift: u32| (((bits >> shift) & 0xff) as i32 - 128).clamp(-NUDGE_MOST, NUDGE_MOST);
        Self { side: v(0), up: v(8), forward: v(16) }
    }

    /// In the truck's own space (metres: x right, y up, z backwards).
    pub fn metres(self) -> [f64; 3] {
        [f64::from(self.side) / 100.0, f64::from(self.up) / 100.0, -f64::from(self.forward) / 100.0]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_seats_camera_place_goes_across_and_back() {
        for n in [
            SeatNudge::default(),
            SeatNudge { side: -60, up: 60, forward: 0 },
            SeatNudge { side: 7, up: -13, forward: -42 },
        ] {
            assert_eq!(SeatNudge::unpack(n.pack()), n);
        }
        assert_eq!(SeatNudge::unpack(0), SeatNudge::default());
        assert_eq!(SeatNudge::unpack(SeatNudge { side: 500, up: -500, forward: 1 }.pack()).up, -NUDGE_MOST);
        assert_eq!(SeatNudge { side: 10, up: 20, forward: 30 }.metres(), [0.1, 0.2, -0.3]);
    }

    #[test]
    fn the_choices_go_across_and_come_back_as_they_were() {
        for seats in [
            CabSeats::default(),
            CabSeats {
                enabled: false,
                bubble: false,
                bed: false,
                passenger_door: false,
                while_moving: true,
                key: 0x47,
                bed_distance: 60,
            },
            CabSeats {
                enabled: true,
                bubble: false,
                bed: true,
                passenger_door: false,
                while_moving: false,
                key: 0xfe,
                bed_distance: 100,
            },
        ] {
            assert_eq!(CabSeats::unpack(seats.pack()), seats);
        }
    }

    #[test]
    fn nothing_said_yet_is_the_defaults_and_odd_values_are_put_right() {
        assert_eq!(CabSeats::unpack(0), CabSeats::default());
        let odd = CabSeats { key: 0, bed_distance: 900, ..CabSeats::default() };
        let back = CabSeats::unpack(odd.pack());
        assert_eq!((back.key, back.bed_distance), (SEAT_KEY, BED_DISTANCE_MOST));
    }
}
