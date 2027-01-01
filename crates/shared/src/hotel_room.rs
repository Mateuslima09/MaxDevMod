//! The hotel walked into (owner 2026-12-31: "a desk to rent the night, a corridor, your room's door, a bed, a
//! bathroom"): what its model (`tools/hotel/hotel.py`, in the mod by `westplay-setup`'s `hotel`) and where one walks and
//! what one does in it (the plugin's `character/hotel.rs`) both go by.
//!
//! Metres, from the middle of its floor: `x` right, `z` toward the way in (one comes in looking along `-z`), `y` up.

pub const HALF: [f64; 2] = [5.5, 7.5];
pub const HIGH: f64 = 2.9;

/// What stands in it, walls too: its corners `[x0, z0, x1, z1]`, from how high to how high.
pub const THINGS: [([f64; 4], f64, f64); 33] = [
    // The walls: beside the corridor, the bathroom's.
    ([-5.5, -7.5, -1.2, 1.5], 0.0, HIGH),
    ([0.8, -0.8, 5.5, 1.5], 0.0, HIGH),
    ([0.8, -0.95, 0.95, -0.8], 0.0, HIGH),
    ([0.8, -7.5, 0.95, -1.95], 0.0, HIGH),
    ([0.95, -7.5, 1.05, -5.15], 0.0, HIGH),
    ([1.95, -5.25, 3.1, -5.15], 0.0, HIGH),
    ([3.0, -7.5, 3.1, -5.15], 0.0, HIGH),
    // The reception.
    ([-5.5, 1.5, -1.75, 3.15], 0.0, 1.1),
    ([4.55, 2.9, 5.5, 5.3], 0.0, 0.85),
    ([2.95, 2.25, 3.85, 3.05], 0.0, 0.85),
    ([3.0, 3.75, 3.8, 4.55], 0.0, 0.45),
    ([4.8, 6.5, 5.3, 7.0], 0.0, 1.2),
    ([-5.2, 6.4, -4.7, 6.9], 0.0, 1.2),
    ([-5.5, 4.2, -5.1, 5.6], 0.0, 1.0),
    // The corridor's end.
    ([-0.72, -7.5, 0.32, -7.15], 0.0, 0.85),
    // The room: the bed and its tables, the bench, the dresser, the desk and its chair, the armchair, the wardrobe.
    ([0.95, -4.4, 3.15, -2.6], 0.0, 0.62),
    ([0.95, -4.8, 1.35, -4.4], 0.0, 0.55),
    ([0.95, -2.6, 1.47, -2.17], 0.0, 0.55),
    ([3.3, -4.17, 3.74, -2.83], 0.0, 0.46),
    ([5.0, -4.42, 5.5, -2.48], 0.0, 0.78),
    ([4.82, -6.95, 5.5, -5.45], 0.0, 0.76),
    ([3.95, -6.5, 4.7, -5.9], 0.0, 0.9),
    ([3.22, -7.1, 3.98, -6.4], 0.0, 0.85),
    ([2.2, -1.4, 3.7, -0.8], 0.0, 2.25),
    // The bathroom: the shower, the toilet, the basin.
    ([1.95, -7.5, 3.0, -6.52], 0.0, 2.05),
    ([1.15, -7.5, 1.6, -6.8], 0.0, 0.85),
    ([2.48, -5.98, 3.0, -5.25], 0.0, 0.95),
    // Over the doorways, and the lower ceilings past the reception.
    ([0.8, -1.95, 0.95, -0.95], 2.12, HIGH),
    ([1.05, -5.25, 1.95, -5.15], 2.12, HIGH),
    ([-1.2, -7.5, 0.8, 1.5], 2.6, HIGH),
    ([0.95, -5.15, 5.5, -0.8], 2.6, HIGH),
    ([3.1, -7.5, 5.5, -5.15], 2.6, HIGH),
    ([1.05, -7.5, 3.0, -5.25], 2.45, HIGH),
];

/// Where one stands just come in; where one stands (`x`, `z`) and the balloon is (`x`, `y`, `z`) for the way out, the desk,
/// the bed and the bathroom.
pub const ENTRY: [f64; 2] = [0.0, 5.9];
pub const WAY_OUT: ([f64; 2], [f64; 3]) = ([0.0, 6.75], [0.0, 2.0, 7.4]);
pub const DESK: ([f64; 2], [f64; 3]) = ([-3.3, 3.75], [-3.3, 1.9, 2.0]);
pub const BED: ([f64; 2], [f64; 3]) = ([2.4, -2.1], [2.0, 1.3, -3.2]);
pub const BATH: ([f64; 2], [f64; 3]) = ([1.6, -6.1], [1.9, 1.9, -6.9]);
/// The desk's computer: where one stands for it, its balloon; and its screen, as the shop's (`shop_room::MONITOR`): its middle,
/// which way it faces and leans back (degrees), half as wide and as high as it is.
pub const COMPUTER: ([f64; 2], [f64; 3]) = ([4.3, -5.6], [5.2, 1.25, -6.2]);
/// Its chair: the middle of its seat's front edge, the desk along `x`.
pub const CHAIR: [f64; 2] = [4.62, -6.2];
pub const COMPUTER_SCREEN: [f64; 7] = [5.297, 1.06, -6.2, -90.0, 0.0, 0.30, 0.16];
/// The wall television: where one stands for it, its balloon; and its screen (same shape as `COMPUTER_SCREEN`).
pub const TV: ([f64; 2], [f64; 3]) = ([4.35, -3.5], [5.437, 1.435, -3.5]);
pub const TV_SCREEN: [f64; 7] = [5.437, 1.435, -3.5, -90.0, 0.0, 0.66, 0.365];
/// Where the receptionist stands, looking along `z`.
pub const CLERK: [f64; 2] = [-3.3, 2.3];

/// The player's room, always this one, and its door: where one stands for it in the corridor and in the room, its balloon.
pub const ROOM: u32 = 101;
pub const ROOM_DOOR: ([[f64; 2]; 2], [f64; 3]) = ([[0.3, -1.45], [1.75, -1.45]], [0.875, 1.6, -1.45]);
/// Its leaf turns on this (`x`, `z`), from shut along `-z` to so many degrees into the room; where it is shut, and open.
pub const HINGE: [f64; 2] = [0.945, -0.955];
pub const OPENS: f32 = 88.0;
pub const SHUT: ([f64; 4], f64, f64) = ([0.86, -1.95, 0.95, -0.95], 0.0, 2.12);
pub const OPENED: ([f64; 4], f64, f64) = ([0.95, -1.0, 1.93, -0.9], 0.0, 2.12);
/// Nobody may be here for it to move.
pub const SWINGS: [f64; 4] = [0.6, -2.1, 2.05, -0.8];
/// The others' doors: their number, where one stands, the balloon. They stay locked.
pub const OTHERS: [(u32, [f64; 2], [f64; 3]); 2] =
    [(102, [-0.6, -2.4], [-1.15, 1.6, -2.4]), (103, [-0.6, -5.4], [-1.15, 1.6, -5.4])];

/// What a night costs, in the game's own money (as the phone's page has it), and how long it's good for (the game's minutes).
pub const NIGHT: u32 = 60;
pub const STAYS: u32 = 24 * 60;

/// Its movers in the mod, one for each picture of `hotel.bin`; the last is the door's leaf, its hinge at the origin.
pub const MOVERS: [&str; 10] = [
    "mover.wp_hotel0",
    "mover.wp_hotel1",
    "mover.wp_hotel2",
    "mover.wp_hotel3",
    "mover.wp_hotel4",
    "mover.wp_hotel5",
    "mover.wp_hotel6",
    "mover.wp_hotel7",
    "mover.wp_hotel8",
    "mover.wp_hotel9",
];
pub const LEAF: usize = MOVERS.len() - 1;

/// What's seen outside is the shop's (`shop_room::outside`), made for its glass at `z` 4.5: from the reception's, and turned
/// half round from the room's window.
pub const LOBBY_VIEW: [f64; 3] = [0.0, 0.0, 3.0];
pub const WINDOW_VIEW: [f64; 3] = [4.35, 0.0, -3.0];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_night_costs_what_the_page_says() {
        let page = include_str!("../../../ui/src/handset/hotel/night.ts");
        assert!(page.contains(&format!("NIGHT = {NIGHT}\n")));
    }

    #[test]
    fn what_hangs_over_is_over_ones_head() {
        for (thing, low, high) in THINGS {
            assert!(high <= HIGH && low < high && (low == 0.0 || low > 2.0), "{thing:?}");
        }
    }
}
