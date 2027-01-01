//! The convenience store walked into (owner 2026-12-29): what its model (`tools/conveniencia/interior.py`, in the mod by
//! `westplay-setup`'s `room`) and where one walks and what one does in it (the plugin's `character/room.rs`) both go by.
//!
//! Metres, from the middle of its floor: `x` right, `z` toward the door (one comes in looking along `-z`), `y` up.

use crate::needs::HAD_ITEMS;

/// Half its size along `x` and `z`, and its height.
pub const HALF: [f64; 2] = [6.0, 4.5];
pub const HIGH: f64 = 3.0;

/// What stands in it: its corners `[x0, z0, x1, z1]` and its height. The first is the counter, with what's behind it.
pub const THINGS: [([f64; 4], f64); 14] = [
    ([-6.0, -1.95, -3.3, 2.15], 1.05),
    ([-4.0, -1.8, -3.42, 0.1], 1.6),
    ([-3.0, -4.5, 2.9, -3.7], 2.55),
    ([0.88, -1.8, 1.82, 1.5], 1.54),
    ([3.23, -1.8, 4.17, 1.5], 1.54),
    ([5.55, -3.35, 6.0, 0.95], 2.3),
    ([5.34, 1.57, 6.0, 3.73], 1.5),
    ([5.15, 3.85, 5.65, 4.35], 1.0),
    // The bin and the postcards by the door, the high table and its stools by the window, the ice cream's freezer, the stack
    // on offer, the wet floor's sign.
    ([-1.8, 3.95, -1.4, 4.35], 0.75),
    ([-2.62, 3.72, -2.12, 4.22], 1.6),
    ([-5.65, 3.05, -3.85, 4.0], 1.1),
    ([2.2, 3.68, 3.9, 4.4], 0.95),
    ([0.95, 1.6, 1.75, 2.35], 1.1),
    ([3.1, -4.2, 3.45, -3.85], 0.65),
];

/// Where one stands just come in; where one goes out, washes and pays: where one stands for it (`x`, `z`), and where its
/// balloon is (`x`, `y`, `z`).
pub const ENTRY: [f64; 2] = [0.0, 2.9];
pub const DOOR: ([f64; 2], [f64; 3]) = ([0.0, 3.75], [0.0, 2.0, 4.45]);
pub const BATH: ([f64; 2], [f64; 3]) = ([4.35, -3.75], [4.35, 1.9, -4.4]);
pub const TILL: ([f64; 2], [f64; 3]) = ([-2.85, 0.75], [-4.75, 1.9, 0.75]);
/// Where the clerk stands, behind the counter, looking along `x`.
pub const CLERK: [f64; 2] = [-4.27, 0.75];

/// Something taken: which of [`HAD_ITEMS`], where one stands for it (`x`, `z`), its balloon's place, and where the ones left
/// stand ([`run`]): the middle of the front row's foot, and which way it faces (degrees: 0 to the door, 90 along `x`).
#[derive(Clone, Copy, Debug)]
pub struct Spot {
    pub item: usize,
    pub stands: [f64; 2],
    pub balloon: [f64; 3],
    pub run: [f64; 3],
    pub faces: f64,
}

const fn spot(item: usize, stands: [f64; 2], balloon: [f64; 3], run: [f64; 3], faces: f64) -> Spot {
    Spot { item, stands, balloon, run, faces }
}

/// The fridges' five doors (the last with the two beers), the gondolas' sides, the wall's shelves, the coffee, the hot case's three, the cigarettes.
pub const SPOTS: [Spot; 22] = [
    spot(1, [-2.37, -3.1], [-2.37, 1.2, -3.85], [-2.37, 1.01, -3.87], 0.0),
    spot(2, [-1.21, -3.1], [-1.21, 1.2, -3.85], [-1.21, 1.01, -3.87], 0.0),
    spot(3, [-0.05, -3.1], [-0.05, 1.2, -3.85], [-0.05, 1.01, -3.87], 0.0),
    spot(4, [1.11, -3.1], [1.11, 1.2, -3.85], [1.11, 1.01, -3.87], 0.0),
    spot(11, [2.0, -3.1], [2.0, 1.2, -3.85], [2.0, 1.01, -3.87], 0.0),
    spot(12, [2.54, -3.1], [2.54, 1.2, -3.85], [2.54, 1.01, -3.87], 0.0),
    spot(8, [0.4, -0.95], [0.99, 1.3, -0.95], [0.99, 1.04, -0.95], 270.0),
    spot(9, [0.4, 0.65], [0.99, 1.3, 0.65], [0.99, 1.04, 0.65], 270.0),
    spot(9, [2.3, -0.95], [1.71, 1.3, -0.95], [1.71, 1.04, -0.95], 90.0),
    spot(8, [2.3, 0.65], [1.71, 1.3, 0.65], [1.71, 1.04, 0.65], 90.0),
    spot(8, [2.75, -0.95], [3.34, 1.3, -0.95], [3.34, 1.04, -0.95], 270.0),
    spot(9, [2.75, 0.65], [3.34, 1.3, 0.65], [3.34, 1.04, 0.65], 270.0),
    spot(9, [4.65, -0.95], [4.06, 1.3, -0.95], [4.06, 1.04, -0.95], 90.0),
    spot(8, [4.65, 0.65], [4.06, 1.3, 0.65], [4.06, 1.04, 0.65], 90.0),
    spot(1, [5.0, -2.6], [5.67, 1.3, -2.6], [5.67, 1.04, -2.6], 270.0),
    spot(8, [5.0, -1.2], [5.67, 1.3, -1.2], [5.67, 1.04, -1.2], 270.0),
    spot(9, [5.0, 0.2], [5.67, 1.3, 0.2], [5.67, 1.04, 0.2], 270.0),
    spot(0, [4.85, 3.1], [5.6, 1.15, 3.25], [5.58, 0.92, 3.25], 270.0),
    spot(5, [-2.85, -1.45], [-3.55, 1.45, -1.45], [-3.51, 1.345, -1.45], 90.0),
    spot(6, [-2.85, -0.85], [-3.55, 1.45, -0.85], [-3.51, 1.345, -0.85], 90.0),
    spot(7, [-2.85, -0.25], [-3.55, 1.45, -0.25], [-3.51, 1.345, -0.25], 90.0),
    spot(10, [-2.85, 1.7], [-5.7, 1.9, 1.1], [-5.83, 1.63, 0.9], 90.0),
];

/// How many of each a full spot has, and how long it takes to be filled again (the game's minutes).
pub const FULL: [u32; HAD_ITEMS.len()] = [10, 10, 10, 10, 10, 10, 10, 6, 10, 10, 10, 10, 10];
pub const REFILLS: u32 = 6 * 60;

/// What each weighs, grams (as the backpack's `items.ts`; the cigarettes a pack).
pub const GRAMS: [u32; HAD_ITEMS.len()] = [200, 500, 400, 300, 300, 200, 100, 300, 100, 100, 100, 400, 600];

/// The mover of `count` of an item standing together (`interior.py`: the last row filled first, so that the front one is
/// the first to go); `0` is one alone, its foot's middle at the origin, for the basket and the counter.
pub fn run(item: usize, count: u32) -> String {
    format!("mover.wp_it{item}_{count}")
}

/// The clerk passing one thing over the scanner: where her hand has it, from her feet (the share of a pass, to her right,
/// up, ahead), read by `passa.py` too. Calm (owner 2026-12-30: "very odd and very fast"): down to it, gripped, over the
/// glass, put down, back.
pub const SCAN: [[f32; 4]; 10] = [
    [0.0, 0.31, 1.25, 0.34],
    [0.10, 0.34, 1.17, 0.37],
    [0.18, 0.34, 1.15, 0.37],
    [0.32, 0.26, 1.29, 0.33],
    [0.47, 0.06, 1.20, 0.33],
    [0.56, -0.01, 1.18, 0.33],
    [0.70, -0.19, 1.18, 0.34],
    [0.76, -0.22, 1.14, 0.34],
    [0.88, -0.02, 1.25, 0.31],
    [1.0, 0.31, 1.25, 0.34],
];
/// When in it the thing is in her hand, when the scanner beeps, and when it's let go of.
pub const GRIPS: f32 = 0.17;
pub const BEEPS_AT: f32 = 0.5;
pub const LETS_GO: f32 = 0.76;
/// Her animation (seconds, `passa.py`): from standing to the first thing, one pass, back to standing.
pub const LEAD: f32 = 0.8;
pub const PASS: f32 = 2.4;
pub const CLIP: f32 = LEAD + PASS + LEAD;
/// On the counter: the basket's floor while she empties it, where what's passed is put, the card machine, and the screen
/// the buyer sees (its middle; which way it faces, 90 along `x`; leant back; half as wide and as high), read by
/// `interior.py` too.
pub const ON_COUNTER: f64 = 1.05;
pub const EMPTIED: [f64; 2] = [-3.86, 1.10];
pub const PASSED: [f64; 2] = [-3.92, 0.42];
pub const TERMINAL: [f64; 3] = [-3.52, 1.35, 0.95];
pub const MONITOR: [f64; 7] = [-3.38, 1.565, 0.30, 72.0, 8.0, 0.26, 0.165];

/// Where her hand is `t` of the way (0 to 1): to her right, up, ahead; smooth through each key, still at both ends.
pub fn scanning(t: f32) -> [f32; 3] {
    let t = t.clamp(0.0, 1.0);
    let k = SCAN[1..SCAN.len() - 1].iter().take_while(|key| key[0] <= t).count();
    let slope = |at: usize, i: usize| {
        if at == 0 || at == SCAN.len() - 1 {
            return 0.0;
        }
        (SCAN[at + 1][i] - SCAN[at - 1][i]) / (SCAN[at + 1][0] - SCAN[at - 1][0])
    };
    let long = SCAN[k + 1][0] - SCAN[k][0];
    let s = (t - SCAN[k][0]) / long;
    let (s2, s3) = (s * s, s * s * s);
    std::array::from_fn(|i| {
        let i = i + 1;
        SCAN[k][i] * (2.0 * s3 - 3.0 * s2 + 1.0)
            + slope(k, i) * long * (s3 - 2.0 * s2 + s)
            + SCAN[k + 1][i] * (3.0 * s2 - 2.0 * s3)
            + slope(k + 1, i) * long * (s3 - s2)
    })
}

/// What each costs, in the game's money, in [`HAD_ITEMS`]' order (as the page's `shop/basket.ts`), and the most of one.
pub const PRICES: [u32; HAD_ITEMS.len()] = [5, 4, 7, 9, 12, 8, 6, 14, 10, 7, 12, 8, 11];
pub const MOST_OF_ONE: u32 = 10;

/// Its movers in the mod, as many as `interior.py`'s parts can be; those it has none for aren't made.
pub const MOVERS: [&str; 18] = [
    "mover.wp_room0",
    "mover.wp_room1",
    "mover.wp_room2",
    "mover.wp_room3",
    "mover.wp_room4",
    "mover.wp_room5",
    "mover.wp_room6",
    "mover.wp_room7",
    "mover.wp_room8",
    "mover.wp_room9",
    "mover.wp_room10",
    "mover.wp_room11",
    "mover.wp_room12",
    "mover.wp_room13",
    "mover.wp_room14",
    "mover.wp_room15",
    "mover.wp_room16",
    "mover.wp_room17",
];

/// What's seen through its windows (`fora.py`), four stations: each the left and the right half, by day then by night, the
/// pictures of `sala.bin` from this one on; and which of them a shop's door has, always the same.
pub const STATIONS: usize = 4;
pub const OUTSIDE_FROM: u32 = 20;
pub fn outside(which: usize) -> String {
    format!("mover.wp_out{which}")
}
pub fn station([x, _, z]: [f64; 3]) -> usize {
    let cell = |v: f64| (v / 16.0).round() as i64 as u64;
    let mixed = cell(x).wrapping_mul(73_856_093) ^ cell(z).wrapping_mul(19_349_663);
    // (By its top bits: the low ones are the same for every other door.)
    (mixed.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 32) as usize % STATIONS
}

/// The basket carried once something is taken, its origin the middle of its handle, `+x` the right of who carries it, `-z`
/// ahead (`tools/conveniencia/cesta.py`); and how far under that its floor is.
pub const BASKET: &str = "mover.wp_basket";
pub const BASKET_DEEP: f32 = 0.405;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_costs_what_the_page_says() {
        let page = include_str!("../../../ui/src/handset/shop/basket.ts");
        for (item, price) in HAD_ITEMS.iter().zip(PRICES) {
            assert!(page.contains(&format!("{{ id: '{item}', price: {price} }}")), "{item} {price}");
        }
    }

    #[test]
    fn everything_sold_is_somewhere() {
        for item in 0..HAD_ITEMS.len() {
            assert!(SPOTS.iter().any(|spot| spot.item == item), "{}", HAD_ITEMS[item]);
        }
    }

    #[test]
    fn it_weighs_what_the_backpack_says() {
        let page = include_str!("../../../ui/src/handset/backpack/items.ts");
        for (item, grams) in HAD_ITEMS.iter().zip(GRAMS) {
            let from = page.find(&format!("id: '{item}',")).unwrap();
            let words = page[from..].split_once("weightKg: ").unwrap().1;
            let kg: f64 = words[..words.find(',').unwrap()].parse().unwrap();
            let each = if *item == "cigarro" { 20.0 } else { 1.0 };
            assert_eq!((kg * each * 1000.0).round() as u32, grams, "{item}");
        }
    }

    #[test]
    fn the_hand_goes_round_without_a_jump() {
        for i in 0..200 {
            let [a, b] = [i, i + 1].map(|i| scanning(i as f32 / 200.0));
            assert!((0..3).all(|k| (a[k] - b[k]).abs() < 0.03), "{i}");
        }
        assert_eq!(scanning(0.0), scanning(1.0));
    }

    #[test]
    fn a_door_has_its_station_and_not_all_have_the_same() {
        let of = |x: f64| station([x, 3.0, -4000.0]);
        assert!((0..40).map(|i| of(f64::from(i) * 160.0)).collect::<std::collections::HashSet<_>>().len() == STATIONS);
        assert_eq!(of(1000.0), of(1001.0));
    }
}
