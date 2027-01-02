//! The keypair a host publishes so answers can be encrypted end to end: what it publishes and what
//! it does. Holding one on disk is the implementation's (`tddy_host_service::host_keypair`).

/// A host's published identity for encrypted answers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PublishedKey {
    /// SPKI DER, which is what `SubtleCrypto.importKey("spki", …)` expects.
    pub spki_der: Vec<u8>,
    /// `SHA256:…` over the SPKI DER — shown in the dialog and pinned by the client.
    pub fingerprint: String,
}

/// Holds a host's keypair and decrypts answers addressed to it.
pub trait HostKeypair: Send + Sync {
    /// The public half, for publication with a prompt.
    fn published(&self) -> Result<PublishedKey, String>;

    /// Decrypt an RSA-OAEP(SHA-256) ciphertext produced against [`Self::published`].
    ///
    /// Returns the plaintext for immediate use. The caller must drop it as soon as the key is
    /// unlocked: forward-and-drop is the decision of record, and nothing here persists it.
    fn decrypt(&self, ciphertext: &[u8]) -> Result<Vec<u8>, String>;
}
