//! Verifying any daemon's session token.

use std::future::Future;
use std::pin::pin;
use std::sync::Arc;
use std::task::{Context, Poll, Waker};
use std::time::SystemTime;

use async_trait::async_trait;
use tddy_github_session_token::{
    Ed25519VerifyingKey as VerifyingKey, KeyId, SessionClaims, SessionTokenAuthority,
    SessionTokenError, SessionTokenVerifier,
};

use crate::key_directory::KeyDirectory;

/// Verifies any daemon's session token: reads the `kid`, resolves it, then checks the signature.
///
/// The local key is held directly rather than looked up, so a daemon can always verify the tokens
/// it minted itself — including a desktop daemon whose directory knows nobody.
pub struct DirectorySessionTokenVerifier {
    local_key_id: KeyId,
    local_public_key: VerifyingKey,
    directory: Arc<dyn KeyDirectory>,
}

impl DirectorySessionTokenVerifier {
    pub fn new(local_public_key: VerifyingKey, directory: Arc<dyn KeyDirectory>) -> Self {
        Self {
            local_key_id: KeyId::of(&local_public_key),
            local_public_key,
            directory,
        }
    }

    /// Verify `token`, resolving whichever daemon signed it.
    ///
    /// Returns [`SessionTokenError::UnknownKeyId`] when the token is well-formed but names a key
    /// this daemon has not learned — the one rejection a later retry can resolve.
    pub async fn verify(&self, token: &str) -> Result<SessionClaims, SessionTokenError> {
        let key_id = SessionTokenVerifier::key_id_of(token)?;
        let key = if key_id == self.local_key_id {
            self.local_public_key
        } else {
            match self.directory.public_key_for(&key_id).await {
                Ok(Some(key)) => key,
                Ok(None) => return Err(SessionTokenError::UnknownKeyId(key_id)),
                Err(e) => {
                    log::warn!(
                        target: crate::AUTH_LOG_TARGET,
                        "could not look up the public key for session-token key id {key_id}: {e}"
                    );
                    return Err(SessionTokenError::UnknownKeyId(key_id));
                }
            }
        };
        SessionTokenVerifier::verify(token, &key, SystemTime::now())
    }

    /// [`Self::verify`], for the synchronous gates every daemon RPC authenticates through.
    ///
    /// **Polls the verification exactly once**, with a no-op waker, and never again. A verification
    /// that is `Ready` on that poll is the answer; one that is `Pending` is refused as
    /// [`SessionTokenError::UnknownKeyId`] and dropped — it is not waited for, re-polled or
    /// retried, because blocking an RPC worker on a directory's I/O would stall every caller
    /// behind it, and this gate (`SessionUserResolver`) is a synchronous closure with 60-odd call
    /// sites.
    ///
    /// Safe with the directories that exist: the local key is compared without a lookup,
    /// [`StandaloneKeyDirectory`](crate::StandaloneKeyDirectory) answers immediately, and the
    /// common-room directory reads an in-memory snapshot behind a `std` lock — none of them ever
    /// awaits, so the single poll is the whole verification. A **future I/O-backed directory** (a
    /// network fetch, a file read, an async lock) must not await inside `public_key_for` on this
    /// path: it must keep a local view that a background task refreshes and answer from it, as the
    /// common-room directory does. One that awaited would not fail loudly — it would refuse every
    /// peer token as an unknown key, with a warning in the log naming the key id.
    pub fn verify_now(&self, token: &str) -> Result<SessionClaims, SessionTokenError> {
        let mut verification = pin!(self.verify(token));
        match verification
            .as_mut()
            .poll(&mut Context::from_waker(Waker::noop()))
        {
            Poll::Ready(outcome) => outcome,
            Poll::Pending => {
                let key_id = SessionTokenVerifier::key_id_of(token)?;
                log::warn!(
                    target: crate::AUTH_LOG_TARGET,
                    "the key directory could not answer for key id {key_id} without waiting; \
                     refusing the token"
                );
                Err(SessionTokenError::UnknownKeyId(key_id))
            }
        }
    }
}

#[async_trait]
impl SessionTokenAuthority for DirectorySessionTokenVerifier {
    async fn verify(&self, token: &str) -> Result<SessionClaims, SessionTokenError> {
        DirectorySessionTokenVerifier::verify(self, token).await
    }
}

#[cfg(test)]
mod tests {
    use async_trait::async_trait;
    use tddy_github_session_token::{Ed25519SigningKey, GitHubUser, SessionTokenSigner};

    use super::*;

    #[test]
    fn refuses_a_peer_token_whose_key_the_directory_cannot_answer_for_without_waiting() {
        // Given a peer's token, and a directory whose lookup would have to wait on I/O
        let daemon = a_signer(1);
        let peer = a_signer(2);
        let token = peer.mint_access(&an_operator());
        let verifier =
            DirectorySessionTokenVerifier::new(daemon.verifying_key(), Arc::new(AlwaysWaiting));

        // When the synchronous gate verifies it
        let refusal = verifier.verify_now(&token);

        // Then it is refused as an unknown key rather than blocking the RPC worker
        assert_eq!(
            refusal.map(|_| ()),
            Err(SessionTokenError::UnknownKeyId(peer.key_id().clone()))
        );
    }

    #[test]
    fn refuses_a_peer_token_as_an_unknown_key_when_the_directory_lookup_fails() {
        // Given a peer's token, and a directory whose lookup fails
        let daemon = a_signer(1);
        let peer = a_signer(2);
        let token = peer.mint_access(&an_operator());
        let verifier =
            DirectorySessionTokenVerifier::new(daemon.verifying_key(), Arc::new(AlwaysFailing));

        // When the synchronous gate verifies it
        let refusal = verifier.verify_now(&token);

        // Then it is refused as an unknown key, never accepted on a failed lookup
        assert_eq!(
            refusal.map(|_| ()),
            Err(SessionTokenError::UnknownKeyId(peer.key_id().clone()))
        );
    }

    /// A directory whose every lookup is still in flight.
    struct AlwaysWaiting;

    #[async_trait]
    impl KeyDirectory for AlwaysWaiting {
        async fn public_key_for(&self, _: &KeyId) -> anyhow::Result<Option<VerifyingKey>> {
            std::future::pending().await
        }
    }

    /// A directory whose every lookup fails.
    struct AlwaysFailing;

    #[async_trait]
    impl KeyDirectory for AlwaysFailing {
        async fn public_key_for(&self, _: &KeyId) -> anyhow::Result<Option<VerifyingKey>> {
            anyhow::bail!("the fleet is unreachable")
        }
    }

    fn a_signer(seed: u8) -> SessionTokenSigner {
        SessionTokenSigner::new(Ed25519SigningKey::from_bytes(&[seed; 32]))
    }

    fn an_operator() -> GitHubUser {
        GitHubUser {
            id: 1,
            login: "operator".to_string(),
            avatar_url: String::new(),
            name: "operator".to_string(),
        }
    }
}
