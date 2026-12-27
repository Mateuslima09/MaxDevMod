//! A second way for two players to find each other, for a network that blocks UDP (the DHT search needs it; GitHub test,
//! 2026-12-23): all over HTTPS, with no server of ours. Each leaves its node's key in a signed note at n0's public
//! address service (the one iroh already uses), under a key made from the room's secret and its own name in the session;
//! who has the room and that name in their session makes the same key, and reads it. The link then goes through n0's
//! relays, over HTTPS too.
//!
//! A test, behind `Probe::WebPath` (owner, 2026-12-23): only the characters go this way, not the voice.

use anyhow::Context;
use iroh::address_lookup::{N0_DNS_PKARR_RELAY_PROD, PkarrRelayClient, UserData};
use iroh::endpoint_info::EndpointInfo;
use iroh::{EndpointId, SecretKey};

/// How long a note may be kept by others (seconds).
const TTL: u32 = 30;

pub struct Notes {
    client: PkarrRelayClient,
    secret: Vec<u8>,
}

impl Notes {
    pub fn new(endpoint: &iroh::Endpoint, secret: Vec<u8>) -> anyhow::Result<Self> {
        let client = PkarrRelayClient::new(
            N0_DNS_PKARR_RELAY_PROD.parse()?,
            endpoint.tls_config().clone(),
            endpoint.dns_resolver()?.clone(),
        );
        Ok(Self { client, secret })
    }

    /// Leaves the note of the player called `name`: their node is `me`.
    pub async fn leave(&self, name: &str, me: EndpointId) -> anyhow::Result<()> {
        let key = note_key(&self.secret, name);
        let said: UserData = me.to_string().parse()?;
        let note = EndpointInfo::new(key.public()).with_user_data(Some(said)).to_pkarr_signed_packet(&key, TTL)?;
        Ok(self.client.publish(&note).await?)
    }

    /// The node of the player called `name`, if they left a note.
    pub async fn read(&self, name: &str) -> anyhow::Result<EndpointId> {
        let note = self.client.resolve(note_key(&self.secret, name).public()).await?;
        let info = EndpointInfo::from_pkarr_signed_packet(&note)?;
        Ok(info.user_data().context("an empty note")?.as_ref().parse()?)
    }
}

/// The key a player's note is under: the room's secret and their name.
fn note_key(secret: &[u8], name: &str) -> SecretKey {
    let mut from = blake3::hash(secret).as_bytes().to_vec();
    from.extend_from_slice(name.as_bytes());
    SecretKey::from_bytes(&blake3::derive_key("maxdevmod convoy note v1", &from))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_note_is_found_only_with_the_same_room_and_name() {
        let key = |secret: &[u8], name: &str| note_key(secret, name).public();
        assert_eq!(key(b"sala", "Amigo"), key(b"sala", "Amigo"));
        assert_ne!(key(b"sala", "Amigo"), key(b"sala", "Motorista"));
        assert_ne!(key(b"sala", "Amigo"), key(b"outra", "Amigo"));
        assert_ne!(key(b"salaA", "migo"), key(b"sala", "Amigo"));
    }
}
