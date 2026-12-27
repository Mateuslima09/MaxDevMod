#![doc = include_str!("../README.md")]

mod config;
mod crypto;
mod dht;

#[cfg(feature = "iroh-gossip")]
mod gossip;
#[cfg(feature = "iroh-gossip")]
pub use gossip::{
    AutoDiscoveryGossip, Bootstrap, BubbleMerge, GossipReceiver, GossipRecordContent, GossipSender,
    MessageOverlapMerge, Publisher, Topic,
};

pub use config::{
    BootstrapConfig, BootstrapConfigBuilder, BubbleMergeConfig, BubbleMergeConfigBuilder, Config,
    ConfigBuilder, DhtConfig, DhtConfigBuilder, MergeConfig, MergeConfigBuilder,
    MessageOverlapMergeConfig, MessageOverlapMergeConfigBuilder, PublisherConfig,
    PublisherConfigBuilder, TimeoutConfig, TimeoutConfigBuilder, 
};
pub use crypto::{
    DefaultSecretRotation, EncryptedRecord, Record, RecordPublisher, RotationHandle,
    SecretRotation, TopicId, encryption_keypair, salt, signing_keypair,
};
pub use dht::Dht;

/// These are part of the on-wire format: DO NOT CHANGE without increasing protocol version.
pub const MAX_RECORD_PEERS: usize = 5;
pub const MAX_MESSAGE_HASHES: usize = 5;

/// The time as last given to [`set_time`], and when that was. MaxDevMod's addition (see MUDANCAS.md).
static TIME: std::sync::RwLock<Option<(f64, std::time::Instant)>> = std::sync::RwLock::new(None);

/// From here on, goes by this time (seconds since 1970) and what has passed since, not by the PC's clock.
pub fn set_time(unix_seconds: f64) {
    *TIME.write().unwrap_or_else(|e| e.into_inner()) = Some((unix_seconds, std::time::Instant::now()));
}

fn now() -> i64 {
    match *TIME.read().unwrap_or_else(|e| e.into_inner()) {
        Some((then, at)) => (then + at.elapsed().as_secs_f64()) as i64,
        None => chrono::Utc::now().timestamp(),
    }
}

/// Get the current Unix minute timestamp, optionally offset.
///
/// # Arguments
///
/// * `minute_offset` - Offset in minutes from now (can be negative)
///
/// # Example
///
/// ```ignore
/// let now = unix_minute(0);
/// let prev_minute = unix_minute(-1);
/// ```
#[doc(hidden)]
pub fn unix_minute(minute_offset: i64) -> u64 {
    ((now() / 60).saturating_add(minute_offset))
        .try_into()
        .expect("timestamp overflow")
}
