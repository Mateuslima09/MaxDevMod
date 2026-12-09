//! Which probes and diagnostics run (owner 2026-12-09: "toda sonda ou diagnóstico nasce atrás de uma chave na tela de
//! administrador do Launcher, desligada por padrão"): the engine's [`westplay_shared::HostBlock::probes`], taken once
//! a frame so the hooks ask a plain atomic. Off without the engine, and until it says otherwise: a probe that's off
//! reads nothing, logs nothing and hooks nothing.

use std::sync::atomic::{AtomicU32, Ordering};

pub use westplay_shared::probes::Probe;

use crate::{bridge, log};

/// The probes running now ([`westplay_shared::probes::effective`]'s bits).
static ON: AtomicU32 = AtomicU32::new(0);

/// Whether `probe` runs now.
#[inline]
pub fn on(probe: Probe) -> bool {
    ON.load(Ordering::Relaxed) & probe.bit() != 0
}

/// At each present (and the game's frame): the engine's switches taken; a change logged.
pub fn refresh() {
    let value = bridge::get().map_or(0, |bridge| bridge.host.probes.load(Ordering::Acquire));
    let now = westplay_shared::probes::effective(value);
    let before = ON.swap(now, Ordering::Relaxed);
    if before != now {
        log!("probes: {}", said(now));
    }
}

/// `on seat, dirt` / `all off`.
fn said(bits: u32) -> String {
    let names: Vec<&str> = Probe::ALL.iter().filter(|p| bits & p.bit() != 0).map(|p| p.name()).collect();
    if names.is_empty() { "all off".to_owned() } else { format!("on {}", names.join(", ")) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_which_are_on() {
        assert_eq!(said(0), "all off");
        assert_eq!(said(Probe::Seat.bit() | Probe::Dirt.bit()), "on seat, dirt");
    }

    #[test]
    fn off_by_default() {
        for probe in Probe::ALL {
            assert!(!on(probe));
        }
    }
}
