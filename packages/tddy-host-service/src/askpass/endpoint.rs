//! The prompt-and-wait behind a key's passphrase: the daemon asks the session's GitHub user and
//! decrypts the answer.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;

use super::outcome::{AskpassOutcome, Passphrase};
use crate::host_keypair::HostKeypair;
use crate::host_prompts::{HostPromptRegistry, PendingPrompt, PromptKind, PROMPT_TTL};
use crate::host_registry::now_unix_ms;

/// What asks are decided against; shared with the [`OperatorPassphrase`](super::OperatorPassphrase)
/// impl.
pub(super) struct Core {
    pub(super) prompts: Arc<dyn HostPromptRegistry>,
    keypair: Arc<dyn HostKeypair>,
    answer_window_ms: AtomicU64,
}
/// The daemon's end of a key passphrase: it raises the host prompt (`PromptKind::SshKeyPassphrase`)
/// for the one GitHub user an operation names, waits for the browser's RSA-OAEP-encrypted answer,
/// decrypts it with the host's private key and hands the plaintext to the key loader — and to
/// nothing else. The loader runs `ssh-add` with the passphrase on the askpass helper's stdin, so no
/// ssh process is ever given it.
pub struct AskpassEndpoint {
    pub(super) core: Arc<Core>,
}

impl AskpassEndpoint {
    /// Assemble the prompt asker over `prompts` and `keypair`. Binds nothing: since
    /// `#key-unlock` 1/7 the passphrase reaches `ssh-add` through the loader's own stdin, not
    /// through a loopback helper, and there is no route to serve.
    pub fn new(prompts: Arc<dyn HostPromptRegistry>, keypair: Arc<dyn HostKeypair>) -> Self {
        let core = Arc::new(Core {
            prompts,
            keypair,
            answer_window_ms: AtomicU64::new(millis(PROMPT_TTL)),
        });
        Self { core }
    }

    /// Cap how long a direct ask waits for an answer. Defaults to the prompt's own lifetime.
    #[must_use]
    pub fn answer_window(self, window: Duration) -> Self {
        self.core
            .answer_window_ms
            .store(millis(window), Ordering::Relaxed);
        self
    }

    /// Ask `operator` (a GitHub user) for the passphrase of `subject`: raise an `SshKeyPassphrase`
    /// prompt only they are shown, wait for their answer within the prompt's lifetime and this
    /// endpoint's answer window, and decrypt it. `subject` is shown as it is, and is never a
    /// secret.
    ///
    /// The key loader's own asks go through the [`OperatorPassphrase`](super::OperatorPassphrase)
    /// impl, which carries the request's wait; this is the fixed-lifetime form.
    pub async fn ask_operator(&self, operator: &str, subject: &str) -> AskpassOutcome {
        let prompt = self.core.prompts.issue(
            operator,
            PromptKind::SshKeyPassphrase,
            subject,
            now_unix_ms(),
        );
        self.core
            .answer_of(
                prompt,
                Some(Duration::from_millis(
                    self.core.answer_window_ms.load(Ordering::Relaxed),
                )),
            )
            .await
    }
}

impl Core {
    /// Wait for `prompt`'s answer within its own expiry — and `window`, when one is set — and
    /// decrypt it. What every ask of this endpoint ends through.
    pub(super) async fn answer_of(
        &self,
        prompt: PendingPrompt,
        window: Option<Duration>,
    ) -> AskpassOutcome {
        // Claimed immediately after issuing, because issuing puts the prompt on the feed and a
        // browser may answer at once.
        let Some(handoff) = self.prompts.awaited_answer(&prompt.prompt_id) else {
            log::warn!("askpass: prompt vanished before it could be awaited");
            return AskpassOutcome::Expired;
        };
        let until_expiry = prompt.expires_at_unix_ms.saturating_sub(now_unix_ms());
        let until_expiry = Duration::from_millis(u64::try_from(until_expiry).unwrap_or(0));
        let bound = match window {
            Some(window) => until_expiry.min(window),
            None => until_expiry,
        };
        // An ask dropped while it waits — its start was cancelled, or ran out of time — takes its
        // prompt off the operator's screen and inbox rather than leaving it answerable for nothing.
        let mut withdrawal = Withdrawal {
            prompts: self.prompts.as_ref(),
            prompt_id: &prompt.prompt_id,
            armed: true,
        };
        let waited = tokio::time::timeout(bound, handoff).await;
        let reply = match waited {
            Ok(Ok(reply)) => {
                // Answered or declined: the registry resolved the prompt when the answer was
                // delivered, so there is nothing to withdraw.
                withdrawal.armed = false;
                reply
            }
            _ => {
                // The wait ended unanswered: take the prompt off the operator's screen with it
                // (`withdrawal` drops armed here and withdraws) rather than leaving it pending
                // until its real-clock expiry or the next prompt reaps it.
                log::info!("askpass: passphrase prompt expired unanswered");
                return AskpassOutcome::Expired;
            }
        };
        // A plaintext answer typed on this machine needs no decryption: it arrives as the
        // passphrase itself, straight from the operator prompt store (`#vault-prompt` 2/5). A
        // declined prompt refuses rather than expiring: the operator said no, and waiting out the
        // TTL would report the wrong outcome for it.
        let ciphertext = match reply {
            crate::host_prompts::PromptReply::Plaintext(passphrase) => {
                log::info!("askpass: passphrase answered in plaintext");
                return AskpassOutcome::Answer(passphrase);
            }
            crate::host_prompts::PromptReply::Declined => {
                return AskpassOutcome::Refused("the operator declined the prompt".to_string());
            }
            crate::host_prompts::PromptReply::Encrypted(ciphertext) => ciphertext,
        };

        // An RSA decrypt blocks, so it runs on the blocking pool rather than parking a worker.
        let keypair = Arc::clone(&self.keypair);
        let decrypted = tokio::task::spawn_blocking(move || keypair.decrypt(&ciphertext)).await;
        match decrypted {
            Ok(Ok(plaintext)) => {
                log::info!("askpass: passphrase answered");
                AskpassOutcome::Answer(Passphrase::from_plaintext(plaintext))
            }
            Ok(Err(_)) | Err(_) => {
                log::warn!("askpass: the answer did not decrypt");
                AskpassOutcome::Refused("the answer could not be decrypted".to_string())
            }
        }
    }
}

/// Withdraws a prompt when dropped while still armed: the ask that raised it stopped waiting.
struct Withdrawal<'a> {
    prompts: &'a dyn HostPromptRegistry,
    prompt_id: &'a str,
    armed: bool,
}

impl Drop for Withdrawal<'_> {
    fn drop(&mut self) {
        if self.armed {
            self.prompts.withdraw(self.prompt_id);
        }
    }
}

fn millis(duration: Duration) -> u64 {
    u64::try_from(duration.as_millis()).unwrap_or(u64::MAX)
}
