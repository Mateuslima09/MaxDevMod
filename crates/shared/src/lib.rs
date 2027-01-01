//! Bridge between the game plugin (`westplay.dll`, inside ETS2/ATS) and the WestPlay app.
//!
//! - **Frames** travel through a shared D3D11 texture created by the app and opened by the plugin by
//!   name ([`frame_texture_name`]). Its keyed mutex is used as a plain lock (both sides use
//!   [`FRAME_KEY`]): the app overwrites it with every new frame, the plugin copies it whenever
//!   `frame_seq` changed. Each side holds it only for one copy and acquires with a zero timeout, so
//!   neither the game nor the app ever waits; on contention the frame is simply picked up next time.
//! - **Everything else** lives in one shared-memory block, [`Bridge`], mapped by both processes. All
//!   fields are atomics or plain data guarded by a [`SeqLock`], so either side may start first.
//!
//! Organized into domain submodules ([`bridge`], [`economy`], [`input`], [`screens`], [`seqlock`], [`telemetry`])
//! while re-exporting all public items at the crate root for full backwards compatibility.

pub mod bridge;
pub mod cab_speakers;
pub mod cityhash;
pub mod dirt_rates;
pub mod economy;
pub mod hints_look;
pub mod input;
pub mod names;
pub mod navigator;
pub mod needs;
pub mod pad;
pub mod probes;
pub mod hotel_room;
pub mod shop_room;
pub mod radio;
pub mod screens;
pub mod seats;
pub mod seqlock;
pub mod telemetry;

pub use bridge::*;
pub use cab_speakers::*;
pub use economy::*;
pub use input::*;
pub use screens::*;
pub use seats::*;
pub use seqlock::*;
pub use telemetry::*;
