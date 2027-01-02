//! Questions a host is waiting on an operator to answer.
//!
//! Nothing in tddy asked the UI a question before this. The one existing mechanism is the ACP bidi
//! stream (`AcpService.Session`), which was considered and not chosen: a server-stream plus a unary
//! reply mirrors `StreamWorktreeStats` + `CalculateWorktreeSize`, keeps correlation an explicit
//! `prompt_id` rather than an envelope sequence, and leaves the reply a unary call that can be
//! transport-restricted the way `mint_local_token` is.
//!
//! # Four properties this type exists to guarantee
//!
//! - **Ownership.** A prompt belongs to the operator whose session raised it. It is shown to
//!   nobody else and answerable by nobody else: replayed to every subscriber it would disclose the
//!   private-key path one operator named to every other operator watching, and hand each of them
//!   the chance to spend a single-use prompt that is not theirs.
//! - **Expiry.** An unanswered prompt must not pin an operation forever.
//! - **Single use.** Answering twice must not add a key twice, and must not turn the endpoint into a
//!   passphrase-guessing oracle that silently accepts repeated attempts against one prompt.
//! - **No plaintext at rest.** The registry passes the *ciphertext* straight to the operation
//!   waiting on the prompt and keeps no copy of it; it never stores a decrypted answer, and never
//!   logs either form.

use std::time::Duration;
use tokio::sync::{broadcast, oneshot};

mod about;
mod reply;

pub use about::{PromptAbout, PromptOperation};
pub use reply::{PromptEvent, PromptReply};

/// How long a prompt stays answerable.
pub const PROMPT_TTL: Duration = Duration::from_secs(120);

/// The reply to one prompt — ciphertext, a plaintext answer typed on this machine, or a decline —
/// delivered once to the operation waiting on it (`#vault-prompt` 2/5).
///
/// A channel rather than a value the caller polls for: an operation waiting on somebody typing must
/// not wake on a timer to find out they have, and a poll interval is latency added to every answer.
pub type AnswerHandoff = oneshot::Receiver<PromptReply>;

/// What the host is asking for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PromptKind {
    /// The passphrase unlocking a private key, so it can be added to this host's ssh-agent.
    SshKeyPassphrase,
    /// The credential one of this host's remote desktops signs in with, shaped by the method the
    /// desktop advertises (`#host-desktops 8/8`). The answer's plaintext is a protobuf-encoded
    /// `screen_sharing.DesktopCredentialAnswer` rather than a bare password: a method, and the
    /// username, domain and password it needs, and whether the operator asked for it to be
    /// remembered.
    DesktopCredentials,
    /// The passphrase of the issued-for operator's credential vault on this daemon, which is locked
    /// (`#vault-prompt` 3/5). Its subject names the vault's owner and the daemon; the answer is
    /// handed over in plaintext and opens the vault without an unlock slot.
    VaultPassphrase,
    /// Whether a session on another host may set something up on this one (`#remote-deploy` 1/9).
    /// The subject names the requesting session, its host, the project, the action and the target;
    /// the answer's plaintext is a protobuf-encoded `host.CrossHostApprovalAnswer`.
    CrossHostApproval,
}

/// A question awaiting an answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingPrompt {
    pub prompt_id: String,
    /// The operator this question belongs to, as the **GitHub user** their session resolves to.
    ///
    /// The GitHub user and not the mapped OS user, because that is the identity all three RPCs in
    /// this flow already have: `StreamHostPrompts` and `AnswerHostPrompt` resolve a session to a
    /// GitHub user and stop there, and only `AddHostKey` goes on to map it to an OS user. Keying
    /// on the OS user would also merge two operators who share one — they would see and be able to
    /// burn each other's prompts, which is the very thing this field exists to prevent.
    pub issued_for: String,
    pub kind: PromptKind,
    /// Human-readable subject — the key being unlocked. **Never a secret.**
    pub subject: String,
    pub expires_at_unix_ms: i64,
    /// The session and operation the prompt is about, when it belongs to one (`#key-unlock` 2/7).
    /// `None` for a host-level prompt (the Hosts screen's add-key, a desktop's credentials).
    pub context: Option<PromptAbout>,
}

/// How a prompt stopped being answerable (`#key-unlock` 2/7).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PromptResolution {
    /// Its operator answered it.
    Answered,
    /// Nobody answered before it expired.
    Expired,
    /// Its operator cancelled it, or the operation waiting on it gave up.
    Cancelled,
    /// Its operator turned it down (`#vault-prompt` 2/5).
    Declined,
}

/// Told when the registry issues a prompt and when one stops being answerable, so the daemon can
/// show a session's pending passphrase in its inbox (`#key-unlock` 2/7). Both default to doing
/// nothing.
pub trait PromptLifecycleSink: Send + Sync {
    /// `prompt` was issued.
    fn issued(&self, prompt: &PendingPrompt) {
        let _ = prompt;
    }

    /// The prompt `prompt_id` was resolved `how`.
    fn resolved(&self, prompt_id: &str, how: PromptResolution) {
        let _ = (prompt_id, how);
    }
}

/// Why an answer was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AnswerRejection {
    /// No prompt with that id — never issued, or already reaped.
    UnknownPrompt,
    /// The prompt's TTL elapsed before the answer arrived.
    Expired,
    /// Already answered. A prompt is single-use.
    AlreadyAnswered,
}

/// One prompt to issue: who is asked, what about, for how long and for which operation
/// (`#key-unlock` 1/7).
#[derive(Debug, Clone, Copy)]
pub struct PromptIssue<'a> {
    pub issued_for: &'a str,
    pub kind: PromptKind,
    /// Human-readable subject. **Never a secret.**
    pub subject: &'a str,
    /// How long the prompt stays answerable: the key loader's `PromptWait::ttl()`.
    pub ttl: Duration,
    /// The session and operation the prompt is about. Not stored by `#key-unlock` 1/7; node 2
    /// carries it on the prompt.
    pub context: Option<&'a PromptAbout>,
    pub now_unix_ms: i64,
}

/// Issues prompts and accepts exactly one answer for each.
///
/// A trait so the RPC layer can be handed a deterministic double, and so time can be injected —
/// expiry asserted with a real sleep would be slow and flaky.
pub trait HostPromptRegistry: Send + Sync {
    /// Register a question `issued_for` is being asked, and return it stamped with its expiry.
    fn issue(
        &self,
        issued_for: &str,
        kind: PromptKind,
        subject: &str,
        now_unix_ms: i64,
    ) -> PendingPrompt;

    /// [`Self::issue`], answerable for `issue.ttl` rather than [`PROMPT_TTL`].
    fn issue_with(&self, issue: PromptIssue<'_>) -> PendingPrompt;

    /// Every prompt of `issued_for`'s that is still answerable at `now_unix_ms`.
    ///
    /// Another operator's outstanding prompts are not merely uninteresting here: the subject of a
    /// prompt is a path on this host that somebody named, and this is the call a feed primes
    /// itself from.
    fn pending(&self, issued_for: &str, now_unix_ms: i64) -> Vec<PendingPrompt>;

    /// Submit `answered_by`'s **encrypted** answer for `prompt_id`.
    ///
    /// Takes ciphertext, not plaintext: decryption belongs to whoever holds the private key, and
    /// keeping the registry ignorant of the secret means it cannot leak one through a log or a
    /// debug impl.
    ///
    /// A prompt raised by somebody other than `answered_by` is refused as
    /// [`AnswerRejection::UnknownPrompt`] — the same refusal a prompt id that was never issued
    /// gets, so the endpoint cannot be used to find out which ids are live — and, crucially, is
    /// **not consumed**: a prompt answers once, and that one answer belongs to the operator who
    /// raised it.
    fn answer(
        &self,
        prompt_id: &str,
        answered_by: &str,
        encrypted_answer: Vec<u8>,
        now_unix_ms: i64,
    ) -> Result<(), AnswerRejection>;

    /// Claim the handoff carrying `prompt_id`'s answer, for the one operation waiting on it.
    ///
    /// The handoff is created with the prompt rather than here, so an answer that arrives between
    /// [`Self::issue`] and this call is still delivered — issuing puts the prompt on the feed, so a
    /// browser can answer before the operation that raised it has claimed anything.
    ///
    /// Expiry is not signalled through it. The waiter already holds the prompt's
    /// `expires_at_unix_ms` and bounds itself by it; a reaped prompt drops its sender, which ends
    /// the wait the same way.
    ///
    /// `None` when no such prompt is outstanding, or when its handoff has already been claimed — a
    /// prompt has one waiting operation, the same way it has one answer.
    fn awaited_answer(&self, prompt_id: &str) -> Option<AnswerHandoff>;

    /// Withdraw `prompt_id`: the operation that raised it stopped waiting (its start was cancelled
    /// or ran out of time), so it is no longer shown nor answerable, and it resolves
    /// [`PromptResolution::Cancelled`]. Nothing happens for a prompt that is unknown or already
    /// resolved. The default withdraws nothing — for a registry double that never holds a prompt.
    fn withdraw(&self, prompt_id: &str) {
        let _ = prompt_id;
    }

    /// A feed of prompts as they are issued, for `StreamHostPrompts` to forward.
    ///
    /// A feed rather than a poll: a prompt is worth nothing to the operator who raised it if it
    /// reaches their browser a poll interval later, and a subscription that woke on a timer would
    /// still be running when its subscriber had gone. Each subscriber gets every prompt issued
    /// after it subscribed; prompts already outstanding come from [`Self::pending`].
    fn subscribe(&self) -> broadcast::Receiver<PendingPrompt>;

    /// Submit `answered_by`'s **plaintext** answer for `prompt_id`, typed on this machine and taken
    /// by the operator prompt store (`#vault-prompt` 2/5). Ownership, single use and expiry are
    /// [`Self::answer`]'s; the operation waiting on the prompt receives [`PromptReply::Plaintext`].
    fn answer_plaintext(
        &self,
        prompt_id: &str,
        answered_by: &str,
        answer: tddy_ssh_key_api::api::Passphrase,
        now_unix_ms: i64,
    ) -> Result<(), AnswerRejection>;

    /// `declined_by` turns `prompt_id` down: the operation waiting on it receives
    /// [`PromptReply::Declined`] at once, and it resolves [`PromptResolution::Declined`]. Refused,
    /// and left answerable, exactly as [`Self::answer`] refuses a prompt that is not the caller's.
    fn decline(
        &self,
        prompt_id: &str,
        declined_by: &str,
        now_unix_ms: i64,
    ) -> Result<(), AnswerRejection>;

    /// A feed of every prompt issued and every prompt resolved, for the operator prompt store
    /// (`#vault-prompt` 2/5). Prompts already outstanding come from [`Self::pending`].
    fn events(&self) -> broadcast::Receiver<PromptEvent>;
}

/// The ciphertext answering `prompt`, or `None` once it can no longer arrive.
///
/// Bounded by the prompt's own expiry rather than by a timeout of the caller's choosing, so the
/// operation releases at exactly the moment the prompt stops being answerable — and never later,
/// whatever the operator does. A dropped sender, which is how the registry reaps an expired prompt,
/// ends the wait the same way.
///
/// Lives beside the registry rather than beside either of its callers: `AddHostKey` and
/// `StartHostStream` both block an operator's call on somebody typing, and two copies of "wait
/// exactly as long as this prompt is answerable" are two chances for one of them to wait longer.
pub async fn answer_before_expiry(
    handoff: AnswerHandoff,
    prompt: &PendingPrompt,
) -> Option<PromptReply> {
    let remaining = prompt
        .expires_at_unix_ms
        .saturating_sub(crate::api::host_registry::now_unix_ms());
    let remaining = Duration::from_millis(u64::try_from(remaining).unwrap_or(0));
    tokio::time::timeout(remaining, handoff).await.ok()?.ok()
}
