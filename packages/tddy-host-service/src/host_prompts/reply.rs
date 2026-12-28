//! What reaches the operation waiting on a prompt, and what the registry tells its watchers
//! (`#vault-prompt` 2/5).

use super::{PendingPrompt, PromptResolution};

/// The answer handed to the one operation waiting on a prompt.
///
/// Never logged and never kept: it passes from the answering call to the waiting operation through
/// the prompt's single-use channel, and is dropped with it.
pub enum PromptReply {
    /// Ciphertext under the host's published key — an answer that arrived through
    /// `HostService.AnswerHostPrompt`, from a browser or from another daemon.
    Encrypted(Vec<u8>),
    /// The plaintext answer, typed on this machine and taken by the operator prompt store
    /// (`OperatorPromptService.AnswerOperatorPrompt`). Its bytes are a passphrase, or an encoded
    /// desktop credential, depending on the prompt's kind.
    Plaintext(tddy_ssh_key_api::api::Passphrase),
    /// The operator turned the prompt down: the operation stops waiting at once.
    Declined,
}

impl std::fmt::Debug for PromptReply {
    /// Names the shape only: an answer's bytes never reach a debug line.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Encrypted(_) => "PromptReply::Encrypted([redacted])",
            Self::Plaintext(_) => "PromptReply::Plaintext([redacted])",
            Self::Declined => "PromptReply::Declined",
        })
    }
}

/// One change to the prompts a registry holds, for the operator prompt store's feed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PromptEvent {
    /// A prompt was issued.
    Issued(PendingPrompt),
    /// A prompt stopped being answerable. Carries its operator, so a feed shows each operator only
    /// the resolutions of their own prompts.
    Resolved {
        prompt_id: String,
        issued_for: String,
        how: PromptResolution,
    },
}
