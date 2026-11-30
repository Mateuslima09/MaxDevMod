//! MAXDEV CORE — Unified plugin-side core facade for bridge IPC, panic/SEH-contained hooks, and async logging.
//!
//! Pairs with `westplay-shared` (`bridge`, `seqlock`, `economy`, `input`, `screens`, `telemetry`) and
//! `crates/host/src/protocol.rs` to form the MAXDEV CORE layer without altering any public FFI entry points.

#[allow(unused_imports)]
pub(crate) use crate::{bridge, hooks, log};
