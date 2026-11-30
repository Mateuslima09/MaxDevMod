//! MAXDEV LIFE — Behavior Manager contracts (3.0 foundation).
//!
//! Defines lightweight, allocation-free interfaces for autonomous NPC/character behaviors (such as freight clerks,
//! fuel-station attendants, and future ambient or interactive characters) without altering the existing `freight`
//! and `refuel` implementations.

/// High-level role of an autonomous world character managed by MAXDEV LIFE.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)]
pub enum NpcRole {
    /// Freight clerk beside the pickup/delivery trailer (`character::freight`).
    FreightClerk,
    /// Fuel-station attendant near the pump (`character::refuel`).
    FuelAttendant,
    /// Future ambient or conversational NPC in MAXDEV MOD 3.0.
    Ambient,
}

/// High-level lifecycle state of a character behavior.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[allow(dead_code)]
pub enum BehaviorState {
    #[default]
    Idle,
    Approaching,
    Interacting,
    Leaving,
}

/// Read-only per-frame world snapshot passed to behaviors.
#[derive(Clone, Copy, Debug, Default)]
#[allow(dead_code)]
pub struct BehaviorContext {
    pub dt: f32,
    pub player_on_foot: bool,
    pub player_world: Option<[f64; 3]>,
}

/// Extension contract for independent character/NPC behaviors in MAXDEV MOD 3.0.
#[allow(dead_code)]
pub trait Behavior {
    fn role(&self) -> NpcRole;
    fn state(&self) -> BehaviorState;
    fn tick(&mut self, ctx: &BehaviorContext);
    fn reset(&mut self);
}
