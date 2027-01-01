//! The interface of `tddy-credentials`: what identifies a credential, the values that hold one,
//! and what it takes to read them. No crypto, no storage, no I/O.
//!
//! The types live in `tddy-credentials-contract`, which a test double may also name.

pub use tddy_credentials_contract::{
    from_hex, to_hex, AccountId, Clock, CredentialRecord, CredentialVault, CredentialVaultPorts,
    CredentialVaults, ProviderId, Reset, Retained, SecretBytes, SecretString, ThrottleStopped,
    Throttled, Tombstone, UnlockGate, UnlockKey, UnlockTurn, VaultEntry, VaultError, VaultState,
    FIRST_VERSION, FREE_WRONG_PASSPHRASES, MAX_PASSPHRASE_CHARS, MIN_PASSPHRASE_CHARS,
    PENDING_LOGIN_LIFETIME,
};
