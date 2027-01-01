//! Sets WestPlay up on the player's PC, for the companion's onboarding: finds the game (every install, its
//! version and DLCs), the player's profiles and the mods each one plays with, and which of them carry a map.
//! Finding is read-only; building WestPlay's game mod writes only its own file (`game_mod`).

/// MaxDevMod's names on the PC (its Documents folder, plugin and mods), and WestPlay's before them.
pub use westplay_shared::names;
pub mod cab_mark;
pub mod clerk;
pub mod convoy_size;
pub mod developer;
pub mod dlc;
pub mod flashlight;
pub mod nozzle;
pub mod chair;
pub mod room;
mod hotel;
pub mod game;
pub mod game_mod;
pub mod map;
pub mod mod_screens;
pub mod own_character;
pub mod pick;
pub mod places;
pub mod plugin;
pub mod profiles;
pub mod record;
pub mod screen_mesh;
pub mod suspension;
pub mod low_suspension;
pub mod headlights;
pub mod tablet;
pub mod truckersmp;
pub mod trucks;
pub mod uninstall;
pub mod vdf;
