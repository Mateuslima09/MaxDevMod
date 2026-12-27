//! The mouse kept from the game while something of ours in the cab uses it: the PX radio's buttons, or the air hose's
//! position mode.

use crate::{air_hose_place, radio_px};

pub fn taken() -> bool {
    radio_px::takes_mouse() || air_hose_place::takes_mouse()
}

pub fn moved(dx: i32, dy: i32) {
    if radio_px::takes_mouse() { radio_px::mouse_moved(dx, dy) } else { air_hose_place::mouse_moved(dx, dy) }
}

pub fn wheel(by: i32) {
    if radio_px::takes_mouse() { radio_px::wheel(by) } else { air_hose_place::wheel(by) }
}

pub fn button(index: usize, down: bool) {
    if radio_px::takes_mouse() { radio_px::button(index, down) } else { air_hose_place::button(index, down) }
}
