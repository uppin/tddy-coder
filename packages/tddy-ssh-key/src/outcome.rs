//! What asking the operator for a key's passphrase ends as.
//!
//! Moved here from `tddy-host-service::askpass` (which re-exports both) so that crates below the
//! host service — `tddy-worktree-service` among them — can name the answer a passphrase prompt
//! gives.

use std::fmt;

/// A decrypted passphrase. Zeroed when dropped, and never printed: `Debug` redacts it.
pub struct Passphrase(Vec<u8>);

impl Passphrase {
    /// A passphrase held as `plaintext` — what the host's decrypt, or a test double of an
    /// operator, hands on. Zeroed on drop and redacted in `Debug`.
    #[must_use]
    pub fn from_plaintext(plaintext: Vec<u8>) -> Self {
        Self(plaintext)
    }

    /// The bytes `ssh-add`'s askpass helper is given on its stdin.
    #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }
}

impl Drop for Passphrase {
    fn drop(&mut self) {
        for byte in &mut self.0 {
            // SAFETY: `byte` is a valid, exclusive reference; volatile keeps the zeroing from being
            // optimised away as a dead store.
            unsafe { std::ptr::write_volatile(byte, 0) };
        }
        std::sync::atomic::compiler_fence(std::sync::atomic::Ordering::SeqCst);
    }
}

impl fmt::Debug for Passphrase {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Passphrase(<redacted>)")
    }
}

impl PartialEq<&[u8]> for Passphrase {
    fn eq(&self, other: &&[u8]) -> bool {
        self.0 == *other
    }
}

/// How one passphrase request ended.
#[derive(Debug)]
pub enum AskpassOutcome {
    /// The operator answered.
    Answer(Passphrase),
    /// Not asked, or not answerable: the operator cancelled, the request was not one the host
    /// relays, or the answer did not decrypt. The reason never carries a secret.
    Refused(String),
    /// Nobody answered in time.
    Expired,
}
