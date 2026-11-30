//! MAXDEV GAME INTEGRATION — Unified plugin-side facade for SCS SDK, ETS2/ATS memory adapters, and D3D11 rendering.
//!
//! Organizes the game-specific telemetry, memory, and DirectX 11 integration modules under a single domain boundary
//! while preserving 100% of existing hook ordering, TruckersMP safety guards, and ETS2/ATS 1.62 compatibility.

#[allow(unused_imports)]
pub(crate) use crate::{
    bank, brake_smoke, cab_windows, camera, d3d, dirt, dirt_render, fleet, float_screen, frame, handset, headlights,
    hide_virtual, hires, job_market, mirror, mirror_camera_probe, mirror_memory_scan, mirror_probe, mirror_stack,
    mod_mount, money, navigation, query_probe, ray, rear_camera, reversing, screens, scs, telemetry, truckersmp,
    virtual_toggle,
};
