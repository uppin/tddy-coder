//! The vault's value types: why a vault operation did not happen, how long a passphrase may be,
//! and the key a browser session lineage holds. No crypto, no storage, no I/O — the key bytes
//! stay behind [`UnlockKey`]'s own methods, and the slot they open is unwrapped by the vault.

use subtle::ConstantTimeEq;
use zeroize::{Zeroize, Zeroizing};

use super::hex::{from_hex, to_hex};
use super::secret::SecretBytes;

/// The longest passphrase a vault is created, reset or unlocked with, in characters.
///
/// Far beyond any passphrase a person types, and small enough that nobody can make the daemon
/// hash a megabyte for every guess.
pub const MAX_PASSPHRASE_CHARS: usize = 1024;

/// The shortest passphrase a vault is created or reset under, in characters.
///
/// The passphrase is the one secret that opens the vault after a restart with no browser key, and
/// Argon2id only slows guessing down; it cannot make a four-letter word safe.
pub const MIN_PASSPHRASE_CHARS: usize = 8;

/// Why a vault operation did not happen.
///
/// `Locked` is deliberately distinct from `Crypto`. A wrong key is an ordinary event — a mistyped
/// passphrase, an unlock key rotated since — and the remedy is to try again or reset; a crypto
/// failure on a key that does open the vault is corruption, and the remedy is not the same.
/// Collapsing them would tell the operator to do the wrong thing.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum VaultError {
    /// The key presented does not unwrap the data key — a wrong passphrase, or an unlock key whose
    /// slot has been rotated or removed. **Nothing is re-initialised**, and there is no second key.
    #[error("the credential vault is locked: that key does not open it")]
    Locked,

    /// The file's header names a format or KDF this build does not produce.
    #[error("the credential store is in {found} format; this build writes {expected}")]
    FormatMismatch { expected: String, found: String },

    /// There is no vault to open — the user has not chosen a passphrase yet.
    #[error("the credential vault has not been created yet; choose a passphrase to create it")]
    Uninitialized,

    /// A vault already exists where one was to be created. Replacing it is a reset.
    #[error("a credential vault already exists; unlock it with its passphrase, or reset it")]
    AlreadyInitialized,

    /// A first passphrase or a reset was asked for with no credential from a fresh sign-in
    /// waiting for the vault. Only a login proves possession of the account a vault is for, so a
    /// session token alone can neither create a vault nor replace one.
    #[error(
        "choosing a credential vault passphrase needs a fresh GitHub sign-in on this daemon, and \
         the last one has expired or was never made; sign in to GitHub again, then choose it"
    )]
    NoFreshLogin,

    /// A reset was asked for while the vault is open on this daemon — nothing was forgotten.
    #[error("the credential vault is open on this daemon; it is not reset while it is open")]
    AlreadyOpen,

    /// A reset would set aside one vault more than `MAX_SET_ASIDE_VAULTS`. Nothing is deleted
    /// to make room: an old vault is removed from the daemon's disk by hand first.
    #[error(
        "{kept} earlier credential vaults are already set aside on this daemon; remove one before \
         resetting again"
    )]
    TooManySetAside { kept: usize },

    /// Reading or replacing the file failed. Names server-side detail — for the log, not the client.
    #[error("{0}")]
    Io(String),

    /// A sealed unit did not authenticate under a key that does open the vault: corruption, or
    /// tampering with a record's label, metadata or secret.
    #[error("a stored credential failed to authenticate; the store has been altered")]
    Crypto,
}

/// The key to one unlock slot: what a browser session lineage holds so that its refresh can reopen
/// the vault after a daemon restart without a new login.
///
/// **A wrap key, not a stored credential.** Alone it opens nothing — it is useful only together
/// with the vault file, which never leaves the daemon's disk — and it is rotated on every refresh
/// that presents it. The trade-off is stated in `docs/credential-store.md`: it crosses the same
/// plain-http LAN origin the session token does, and a copy of it is worth nothing without the
/// daemon's `auth_storage`.
///
/// Carries the subject and slot id beside the key, so a logout can find and remove its slot from
/// the key alone, whether or not its access token is still valid.
pub struct UnlockKey {
    subject: String,
    slot_id: String,
    key: SecretBytes,
}

impl UnlockKey {
    /// A key over key material the caller owns — the vault mints one for each unlock slot it
    /// wraps. The bytes stay behind this type's methods from here on.
    #[must_use]
    pub fn new(subject: impl Into<String>, slot_id: impl Into<String>, key: SecretBytes) -> Self {
        Self {
            subject: subject.into(),
            slot_id: slot_id.into(),
            key,
        }
    }

    /// Whose vault this opens.
    #[must_use]
    pub fn subject(&self) -> &str {
        &self.subject
    }

    /// Which unlock slot of that vault this opens.
    #[must_use]
    pub fn slot_id(&self) -> &str {
        &self.slot_id
    }

    /// The opaque form a client stores and sends back: `<hex subject>.<slot id>.<hex key>`.
    pub fn to_wire(&self) -> String {
        format!(
            "{}.{}.{}",
            to_hex(self.subject.as_bytes()),
            self.slot_id,
            to_hex(self.key.expose())
        )
    }

    /// Parse [`Self::to_wire`]'s form; `None` for anything else, including an empty string.
    pub fn from_wire(wire: &str) -> Option<Self> {
        let mut parts = wire.split('.');
        let (subject, slot_id, key) = (parts.next()?, parts.next()?, parts.next()?);
        if parts.next().is_some() || slot_id.is_empty() || from_hex(slot_id).is_none() {
            return None;
        }
        let subject = String::from_utf8(from_hex(subject)?).ok()?;
        let key = Zeroizing::new(from_hex(key)?);
        let mut bytes = <[u8; 32]>::try_from(key.as_slice()).ok()?;
        let key = SecretBytes::new(bytes);
        bytes.zeroize();
        Some(Self {
            subject,
            slot_id: slot_id.to_string(),
            key,
        })
    }

    /// Borrow the key bytes for the vault's key derivation — the length of one derivation. Never
    /// copy them out.
    #[must_use]
    pub fn expose_key(&self) -> &[u8; 32] {
        self.key.expose()
    }

    /// A second owned copy, for a registry to hand a racing refresh the same successor.
    pub fn duplicate(&self) -> Self {
        let mut bytes = *self.key.expose();
        let key = SecretBytes::new(bytes);
        bytes.zeroize();
        Self {
            subject: self.subject.clone(),
            slot_id: self.slot_id.clone(),
            key,
        }
    }

    /// Whether `other` is this very key — same vault, same slot, same key bytes, compared in
    /// constant time.
    pub fn is_the_same_key_as(&self, other: &Self) -> bool {
        self.subject == other.subject
            && self.slot_id == other.slot_id
            && bool::from(self.key.expose().ct_eq(other.key.expose()))
    }
}

impl std::fmt::Debug for UnlockKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("UnlockKey")
            .field("subject", &self.subject)
            .field("slot_id", &self.slot_id)
            .field("key", &self.key)
            .finish()
    }
}
