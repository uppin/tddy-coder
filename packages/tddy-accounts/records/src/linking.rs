//! What a linked account's vault record is read by: the metadata keys, who the provider said the
//! account is, and the record with that identity written onto it. Linking itself — making those
//! records — is `tddy-accounts`'s.

use tddy_credentials_contract::CredentialRecord;

/// Metadata key holding the provider's own immutable identifier for the account.
///
/// **Dedup is on this and never on [`META_SUBJECT`]**: a GitHub login can be changed and the old
/// name re-registered by someone else, so a record keyed on the name would eventually attach a
/// stranger's token to a person's project.
pub const META_SUBJECT_ID: &str = "subject_id";

/// Metadata key holding the display name at the provider — a GitHub login. Mutable, and shown
/// beside the label as `AccountSummary.subject`.
pub const META_SUBJECT: &str = "subject";

/// Who a completed authorization turned out to be, in terms no provider owns.
///
/// Two fields because they have different lifetimes: [`subject_id`](Self::subject_id) is what the
/// provider will still call this person after they rename themselves, and
/// [`login`](Self::login) is what a person recognises on a screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkedIdentity {
    /// The provider's immutable id — a GitHub user id, rendered as text. Never reused by the
    /// provider, which is what makes it safe to dedup on.
    pub subject_id: String,
    /// The provider's display handle — a GitHub login. Changeable, and therefore never an identity.
    pub login: String,
}

/// The record with `identity`'s identifiers written into its metadata — the backfill half of
/// deriving a commit identity from the token.
///
/// For a record the vault already holds that predates the identifiers (or whose login has gone
/// stale since): unlike linking, this mints nothing and matches nothing — the caller names the
/// record. Account, label and secret are preserved exactly; the version is bumped and
/// `updated_at` set to `stamped_at`, as a re-link is, so the sync engine reads the stamped record
/// as newer than the one it replaces.
#[must_use]
pub fn stamped_record(
    record: &CredentialRecord,
    identity: &LinkedIdentity,
    stamped_at: u64,
) -> CredentialRecord {
    let mut stamped = record.clone();
    stamped
        .metadata
        .insert(META_SUBJECT_ID.to_string(), identity.subject_id.clone());
    stamped
        .metadata
        .insert(META_SUBJECT.to_string(), identity.login.clone());
    stamped.updated_at = stamped_at;
    stamped.version = stamped.version.saturating_add(1);
    stamped
}
