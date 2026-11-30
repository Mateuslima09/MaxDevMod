//! MAXDEV LIFE — Unified domain facade for characters, Movers, animations, and autonomous behaviors.
//!
//! Groups the existing production-tested systems inside `crates/plugin/src/character/` without altering
//! their memory bindings, individual animation clocks, Movers draw hook, or walking-camera physics:
//! - **Character Manager**: [`crate::character`] (lifecycle, 1st/3rd person camera, walking state)
//! - **Mover Manager**: [`mover`] (`character::person` — SCS Mover spawn/update/gather hook)
//! - **Animation Manager**: [`animation`] (`character::animation` — profiles, gaits, clocks, transitions)
//! - **Behavior Manager**: [`behavior`] (`character::behavior` — 3.0 autonomous NPC contracts)

#[allow(unused_imports)]
pub(crate) use crate::character::{
    animation, behavior, body_visible, climb, driver, language, on_frame_end, person as mover, shutdown, steps,
    walking, world_position,
};
