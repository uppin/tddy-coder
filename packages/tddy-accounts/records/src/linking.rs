//! What a linked account's vault record is read by: the metadata keys, and who the provider said
//! the account is. Linking itself — writing those records — is `tddy-accounts`'s.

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
