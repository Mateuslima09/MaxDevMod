//! Central de rastreamento (owner 2026-12-11, docs/central/PLANO.md): the plugin's part is only the block.
//!
//! The rules (speed, stops, macros, passwords, the beeps and the voice) run in the phone's page
//! (ui/src/handset/central); when it decides the truck is blocked it says so (`HostBlock::central_block`: 1 blocked,
//! 0 free). Blocked, the engine is cut the way a tracker cuts the fuel: the game's `ignitionoff` given through the
//! plugin's input device ([`crate::commands::ENGINE_OFF`]), so the truck loses its power and coasts (the brakes and the
//! steering stay the player's); stopped, it won't run: each time the engine is on again (the player's key, a
//! wheel's button, anything) it's turned off again a moment later. It never touches anything else of the game's,
//! and never under TruckersMP.

use std::sync::Mutex;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use crate::{bridge, log};

/// How long `ignitionoff` is held each time (the game takes a press, not a hold).
const PRESS: Duration = Duration::from_millis(60);
/// After a press, how long before pressing again if the ignition or engine is still on:
/// fast enough that the engine can never start or move the truck while blocked.
const AGAIN_AFTER: Duration = Duration::from_millis(90);
/// Minimum interval between repeated "engine cut" log lines.
const LOG_EVERY: Duration = Duration::from_secs(2);

struct State {
    blocked: bool,
    pressed_at: Option<Instant>,
    logged_at: Option<Instant>,
    holding: bool,
}

static STATE: Mutex<State> =
    Mutex::new(State { blocked: false, pressed_at: None, logged_at: None, holding: false });

/// Whether the central has the truck blocked now (for the log and other modules).
pub fn blocked() -> bool {
    STATE.lock().unwrap_or_else(|e| e.into_inner()).blocked
}

/// At the end of each of the game's frames (its main thread).
pub fn on_frame_end(speed: f32, paused: bool) {
    let wanted = !crate::truckersmp::loaded()
        && bridge::get().is_some_and(|bridge| bridge.host.central_block.load(Ordering::Acquire) == 1);
    let mut state = STATE.lock().unwrap_or_else(|e| e.into_inner());
    if wanted != state.blocked {
        state.blocked = wanted;
        log!(
            "central: {} (velocidade {:.0} km/h)",
            if wanted { "BLOQUEIO: corte de combustivel" } else { "desbloqueado" },
            speed.abs() * 3.6
        );
        if !wanted && state.holding {
            crate::commands::hold(crate::commands::ENGINE_OFF, false);
            state.holding = false;
        }
        state.pressed_at = None;
    }
    if !state.blocked {
        return;
    }
    let now = Instant::now();
    if paused || state.holding {
        // Let go after a press (and at once in the pause menu, where nothing of the truck's runs).
        if state.holding && (paused || state.pressed_at.is_none_or(|at| now.duration_since(at) >= PRESS)) {
            crate::commands::hold(crate::commands::ENGINE_OFF, false);
            state.holding = false;
        }
        return;
    }
    let due = state.pressed_at.is_none_or(|at| now.duration_since(at) >= AGAIN_AFTER);
    if crate::telemetry::engine_on() && due && crate::commands::registered() {
        crate::commands::hold(crate::commands::ENGINE_OFF, true);
        state.holding = true;
        state.pressed_at = Some(now);
        if state.logged_at.is_none_or(|at| now.duration_since(at) >= LOG_EVERY) {
            state.logged_at = Some(now);
            log!("central: motor desligado pelo bloqueio (velocidade {:.0} km/h)", speed.abs() * 3.6);
        }
    }
}
