//! MAXDEV INTERACTION — Unified domain facade for player/world/vehicle interactions, input, commands, and HUDs.
//!
//! Organizes the existing interaction systems under a clear architectural entry point for MAXDEV MOD 3.0
//! (ready for future contexts such as sitting, NPC dialogue, vehicle inspection, and custom animations)
//! while preserving 100% of existing hooks, keybinds, and Liquid Glass HUD rendering order.

/// High-level interaction domains supported or planned for MAXDEV MOD 3.0.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)]
pub enum InteractionDomain {
    /// Entering/exiting the truck cab (`character`).
    VehicleCab,
    /// Freight paperwork, fifth-wheel manual coupling, and trailer landing gear (`character::freight`).
    FreightAndCoupling,
    /// Manual fuel pumping and attendant payment (`character::refuel`).
    Refuelling,
    /// First-person WAP pressure washer and exterior cleaning (`wash_mode`).
    VehicleWash,
    /// First-person tactical PBR flashlight (`flashlight_mode`).
    Flashlight,
    /// Future 3.0: conversations with NPCs, sitting, vehicle inspection, emotes/animations.
    WorldSocial,
}

#[allow(unused_imports)]
pub(crate) use crate::{
    brake_hud, commands, fade, flashlight_mode, fuel_bubble, fuel_meter, gear_hud, hints, hud, input, job_transition,
    keybinds, keyboard, typing, wash_mode,
};
#[allow(unused_imports)]
pub(crate) use crate::character::{freight, prompts, refuel};
