//! Where on the screen the keys' icon stands and how big it is (owner 2026-12-22), in the spare bits of
//! `HostBlock::hints_mask` (its layout as it was).

const PLACE_BIT: u32 = 8;
const SIZE_BIT: u32 = 12;

/// The icon's place and size.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HintsLook {
    /// -1 at the left edge, 0 in the middle, 1 at the right one.
    pub across: i8,
    /// -1 at the top, 0 halfway up, 1 at the bottom.
    pub down: i8,
    /// Percent of its own size.
    pub size: u32,
}

/// At the bottom, in the middle, where the bar before it was (owner 2026-12-22: for who installs it the first time).
impl Default for HintsLook {
    fn default() -> Self {
        Self { across: 0, down: 1, size: 100 }
    }
}

impl HintsLook {
    pub const SIZES: std::ops::RangeInclusive<u32> = 60..=200;

    /// Its bits of `hints_mask`.
    pub fn pack(self) -> u32 {
        let place = (self.across.clamp(-1, 1) + 1) as u32 + 3 * (self.down.clamp(-1, 1) + 1) as u32 + 1;
        let size = self.size.clamp(*Self::SIZES.start(), *Self::SIZES.end()) / 5;
        place << PLACE_BIT | size << SIZE_BIT
    }

    /// From `hints_mask`; what it doesn't say (an older app's) as at first.
    pub fn unpack(mask: u32) -> Self {
        let first = Self::default();
        let (place, size) = (mask >> PLACE_BIT & 0xf, (mask >> SIZE_BIT & 0x3f) * 5);
        let (across, down) = match place {
            1..=9 => (((place - 1) % 3) as i8 - 1, ((place - 1) / 3) as i8 - 1),
            _ => (first.across, first.down),
        };
        Self { across, down, size: if Self::SIZES.contains(&size) { size } else { first.size } }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_place_and_size_comes_back_and_leaves_the_switches_alone() {
        for across in -1..=1 {
            for down in -1..=1 {
                for size in HintsLook::SIZES.step_by(5) {
                    let look = HintsLook { across, down, size };
                    assert_eq!(HintsLook::unpack(look.pack() | 1 << 31 | 0x7f), look);
                    assert_eq!(look.pack() & (1 << 31 | 0x7f), 0);
                }
            }
        }
        assert_eq!(HintsLook::unpack(1 << 31 | 0x7f), HintsLook::default());
    }
}
