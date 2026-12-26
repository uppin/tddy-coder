//! Encrypting an operator's answer for the peer that raised the prompt (`#vault-prompt` 4/5).
//!
//! The operator types a peer's passphrase in plaintext on this machine; this daemon — not the
//! browser — encrypts it under the key the peer published with the prompt (RSA-OAEP, SHA-256, the
//! scheme [`crate::host_keypair::HostKeypair::decrypt`] undoes) and forwards only the ciphertext.
//! The plaintext is never kept: the caller drops it as soon as this returns.

/// Why an answer could not be encrypted for a peer. Never carries the plaintext.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AnswerEncryptionError {
    /// The peer's published key is not an RSA SPKI DER public key.
    NotAPublicKey(String),
    /// The answer does not fit one OAEP payload under that key.
    TooLong,
}

/// `plaintext` encrypted with RSA-OAEP(SHA-256) under the SPKI DER public key `spki_der`.
///
/// The production twin of `test_util::encrypt_for_host`: that one goes through the `rsa` crate's
/// public API alone on purpose, so a round trip whose halves share code is still pinned against an
/// independent encryptor. The shape is the same because the peer's [`HostKeypair::decrypt`] is the
/// same.
pub fn encrypt_for_host(
    spki_der: &[u8],
    plaintext: &[u8],
) -> Result<Vec<u8>, AnswerEncryptionError> {
    use rsa::pkcs8::DecodePublicKey;
    use rsa::{Oaep, RsaPublicKey};

    let public_key = RsaPublicKey::from_public_key_der(spki_der)
        .map_err(|e| AnswerEncryptionError::NotAPublicKey(e.to_string()))?;
    public_key
        .encrypt(
            &mut rand::thread_rng(),
            Oaep::new::<sha2::Sha256>(),
            plaintext,
        )
        // Encryption under a parsed key fails only when the answer does not fit one OAEP payload;
        // the RNG failure the signature admits does not happen with a threaded RNG.
        .map_err(|_| AnswerEncryptionError::TooLong)
}

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq;

    use super::*;
    use crate::host_keypair::{FileHostKeypair, HostKeypair};

    const THE_ANSWER: &[u8] = b"correct horse battery staple";

    #[test]
    fn encryption_round_trips_with_the_hosts_own_keypair() {
        // Given a host's keypair and the key it publishes
        let dir = tempfile::tempdir().unwrap();
        let keypair = FileHostKeypair::with_fs(dir.path(), tddy_fs_testing::disk_fs());
        let published = keypair.published().unwrap();

        // When an answer is encrypted for it
        let ciphertext = encrypt_for_host(&published.spki_der, THE_ANSWER).unwrap();

        // Then only that host's keypair reads it back, and the ciphertext does not carry it
        assert_eq!(
            (
                keypair.decrypt(&ciphertext).unwrap(),
                ciphertext
                    .windows(THE_ANSWER.len())
                    .any(|w| w == THE_ANSWER),
            ),
            (THE_ANSWER.to_vec(), false)
        );
    }

    #[test]
    fn a_key_that_is_not_a_public_key_is_refused() {
        assert!(matches!(
            encrypt_for_host(b"not a key", THE_ANSWER),
            Err(AnswerEncryptionError::NotAPublicKey(_))
        ));
    }
}
