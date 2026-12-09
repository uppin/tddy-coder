//! What an askpass request ends as.
//!
//! [`Passphrase`] and [`AskpassOutcome`] live in `tddy-ssh-key` (re-exported from here), so the
//! crates below this one can name a prompt's answer.

pub use tddy_ssh_key::{AskpassOutcome, Passphrase};

/// An outcome with what else the daemon knows about the request.
#[derive(Debug)]
pub struct AskpassReply {
    pub outcome: AskpassOutcome,
    /// This clone already got an answer for the same key, so ssh asking again means that answer
    /// was rejected. Only ever set alongside an [`AskpassOutcome::Answer`].
    pub previous_answer_rejected: bool,
}

impl AskpassReply {
    pub(super) fn of(outcome: AskpassOutcome) -> Self {
        Self {
            outcome,
            previous_answer_rejected: false,
        }
    }
}
