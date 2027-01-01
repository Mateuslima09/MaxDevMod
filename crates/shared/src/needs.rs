//! The driver's needs (owner 2026-12-28: "rings for hunger, thirst and sleep, with a key that hides them, their size,
//! see-through and place, and levels as the dirt's"): the app keeps the count (host's `needs.rs`), the plugin draws the
//! rings, closes the eyes and lets the driver sleep on the bed. What each hands the other, packed in a word.

/// Hunger, thirst, sleep, and (owner 2026-12-28, the second part) the bladder and the calm: each 100 when well, 0 when
/// out. The last two are shown the other way round, filling up as they get worse ([`fills_up`]).
pub const NEEDS: usize = 5;
pub const HUNGER: usize = 0;
pub const THIRST: usize = 1;
pub const SLEEP: usize = 2;
pub const BATHROOM: usize = 3;
pub const CALM: usize = 4;

/// Whether the player sees it filling as it gets worse: the need to pee and the stress.
pub const fn fills_up(need: usize) -> bool {
    need >= BATHROOM
}

/// What the player just had from the backpack, in the low four bits of [`crate::HostBlock::needs_had`]; over them which of
/// [`HAD_ITEMS`] (from 1) and, from bit 8, a count.
pub const HAD_FOOD: u32 = 1;
pub const HAD_DRINK: u32 = 2;
pub const HAD_SMOKE: u32 = 3;

/// Everything there is to eat, drink and smoke, by the backpack's names.
pub const HAD_ITEMS: [&str; 13] = [
    "cafe",
    "agua",
    "refrigerante",
    "suco",
    "energetico",
    "coxinha",
    "paoDeQueijo",
    "sanduiche",
    "batata",
    "chocolate",
    "cigarro",
    "cervejaLata",
    "cervejaGarrafa",
];

/// `item` as the low byte of [`crate::HostBlock::needs_had`]; 0 for nothing of these.
pub fn had_word(item: &str) -> u32 {
    let Some(at) = HAD_ITEMS.iter().position(|i| *i == item) else { return 0 };
    let kind = match at {
        0..=4 | 11 | 12 => HAD_DRINK,
        10 => HAD_SMOKE,
        _ => HAD_FOOD,
    };
    kind | (at as u32 + 1) << 4
}

/// Under this a ring is amber, and under [`CRITICAL`] red.
pub const LOW: u8 = 30;
pub const CRITICAL: u8 = 15;

const SAID: u64 = 1 << 63;

/// How the rings look on the screen ([`crate::HostBlock::needs_look`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NeedsLook {
    pub shown: bool,
    /// Only while one of them is low.
    pub only_low: bool,
    /// -1 at the left edge or the top, 0 in the middle, 1 at the right edge or the bottom.
    pub across: i8,
    pub down: i8,
    /// Moved from there, percent of the screen.
    pub offset_x: i8,
    pub offset_y: i8,
    /// Percent.
    pub size: u8,
    pub opacity: u8,
    /// Not the rings': whether the fuel stations have a convenience store (owner 2026-12-29: "an option to turn it off").
    pub shop: bool,
    /// The store looked for by itself; if not, only where the player marked it (owner 2026-12-29).
    pub shop_auto: bool,
    /// The pump likewise (owner 2026-12-30).
    pub pump_auto: bool,
    /// Each ring in a colour of its own (owner 2026-12-29), or all white.
    pub coloured: bool,
    /// Configured diesel price per litre/gallon in cents (0 = use the game's station price; default 620 = R$ 6.20).
    pub fuel_price_cents: u16,
    /// Configured refuelling flow rate in 0.1 L/s steps (5..=200 => 0.5..=20.0 L/s; 255 = full game speed; 0 = 2.0 L/s).
    pub fuel_speed: u8,
}

impl NeedsLook {
    pub fn pack(self) -> u64 {
        let place = (self.across.clamp(-1, 1) + 1) as u64 + 3 * (self.down.clamp(-1, 1) + 1) as u64;
        SAID | u64::from(self.shown)
            | u64::from(self.only_low) << 1
            | place << 2
            | u64::from(!self.shop) << 6
            | u64::from(self.coloured) << 7
            | u64::from(self.offset_x as u8) << 8
            | u64::from(self.offset_y as u8) << 16
            | u64::from(self.size) << 24
            | u64::from(self.opacity) << 32
            | u64::from(!self.shop_auto) << 40
            | u64::from(!self.pump_auto) << 41
            | u64::from(self.fuel_price_cents.min(0x0FFF)) << 42
            | u64::from(self.fuel_speed) << 54
    }

    pub fn unpack(word: u64) -> Option<Self> {
        let place = (word >> 2 & 0xf).min(8) as i8;
        (word & SAID != 0).then_some(Self {
            shown: word & 1 != 0,
            only_low: word & 2 != 0,
            across: place % 3 - 1,
            down: place / 3 - 1,
            offset_x: (word >> 8) as u8 as i8,
            offset_y: (word >> 16) as u8 as i8,
            size: (word >> 24) as u8,
            opacity: (word >> 32) as u8,
            shop: word & 1 << 6 == 0,
            coloured: word & 1 << 7 != 0,
            shop_auto: word & 1 << 40 == 0,
            pump_auto: word & 1 << 41 == 0,
            fuel_price_cents: ((word >> 42) & 0x0FFF) as u16,
            fuel_speed: ((word >> 54) & 0xFF) as u8,
        })
    }
}

/// The needs as they are ([`crate::HostBlock::needs_now`]): `None` with the whole thing off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NeedsNow {
    /// `None`: that one isn't counted.
    pub levels: [Option<u8>; NEEDS],
    /// Falling asleep at the wheel when out of sleep.
    pub nods: bool,
    /// The view shaking and the heart beating when stressed out.
    pub shakes: bool,
    /// No running when starving or bursting, and the view dim at its edges when parched.
    pub weak: bool,
    /// How drunk (percent, owner 2026-12-30), whatever else is counted.
    pub drunk: u8,
}

impl NeedsNow {
    pub fn pack(self) -> u64 {
        self.levels.iter().enumerate().fold(SAID | u64::from(self.drunk.min(100)) << 56 | u64::from(self.nods) << 8 | u64::from(self.shakes) << 9 | u64::from(self.weak) << 10, |word, (i, level)| match level {
            Some(level) => word | 1 << i | u64::from((*level).min(100)) << (16 + 8 * i),
            None => word,
        })
    }

    pub fn unpack(word: u64) -> Option<Self> {
        (word & SAID != 0).then(|| Self {
            levels: std::array::from_fn(|i| (word >> i & 1 != 0).then_some(((word >> (16 + 8 * i)) as u8).min(100))),
            nods: word >> 8 & 1 != 0,
            shakes: word >> 9 & 1 != 0,
            weak: word >> 10 & 1 != 0,
            drunk: ((word >> 56 & 0x7F) as u8).min(100),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_look_and_the_levels_come_back_as_they_went() {
        for (across, down) in [(-1, -1), (0, 1), (1, 0), (-1, 1)] {
            let look = NeedsLook {
                shown: true, only_low: false, across, down, offset_x: -50, offset_y: 37, size: 180, opacity: 35, shop: across == 0, coloured: down == 0, shop_auto: across == 1, pump_auto: down == 1,
                fuel_price_cents: 620, fuel_speed: 20,
            };
            assert_eq!(NeedsLook::unpack(look.pack()), Some(look));
        }
        let now = NeedsNow { levels: [Some(100), None, Some(7), Some(0), Some(99)], nods: true, shakes: false, weak: true, drunk: 87 };
        assert_eq!(NeedsNow::unpack(now.pack()), Some(now));
        assert_eq!(NeedsLook::unpack(0), None);
        assert_eq!(NeedsNow::unpack(0), None);
    }
}
