//! A start's passphrase prompt, asked through the MCP client: a locked key the start's git-key
//! settle cannot open on its own becomes a `KEY_UNLOCK` step that `session_status` shows, and the
//! client answers it with `answer_key_prompt`. The passphrase is held only until `ssh-add` is given
//! it on its stdin — never logged, never answered back, never on an argument list.

use std::sync::Mutex;
use std::time::Duration;

use async_trait::async_trait;
use tddy_ssh_key::{AskpassOutcome, OperatorPassphrase, Passphrase, PassphraseRequest};
use tokio::sync::oneshot;

/// The start step a waiting prompt is shown as — the daemon's own start step's name.
pub const KEY_UNLOCK_STEP: &str = "KEY_UNLOCK";

/// The prompt a start is waiting on, if any.
struct Asking {
    /// What the passphrase unlocks, as shown: `<key> on <machine>`. Never a secret.
    subject: String,
    answer: oneshot::Sender<Vec<u8>>,
}

/// The driver's one passphrase prompt slot: what the start's settle asks through, and what
/// `session_status` and `answer_key_prompt` read and answer.
pub struct KeyPrompt {
    asking: Mutex<Option<Asking>>,
    /// The key being asked about, for a client waiting for a prompt to appear.
    shown: tokio::sync::watch::Sender<Option<String>>,
    /// How long an unanswered prompt waits, at most — the request's own wait is the other bound.
    wait: Duration,
}

impl KeyPrompt {
    pub fn new(wait: Duration) -> Self {
        Self {
            asking: Mutex::new(None),
            shown: tokio::sync::watch::Sender::new(None),
            wait,
        }
    }

    /// The key a start is waiting for the passphrase of, when one is.
    pub fn asking(&self) -> Option<String> {
        self.lock().as_ref().map(|asking| asking.subject.clone())
    }

    /// The key a start is asking about, once one is, waiting up to `timeout`; `None` when nothing
    /// asked within it.
    pub async fn wait_for_prompt(&self, timeout: Duration) -> Option<String> {
        let mut shown = self.shown.subscribe();
        let asked = tokio::time::timeout(timeout, shown.wait_for(Option::is_some)).await;
        match asked {
            Ok(Ok(key)) => key.clone(),
            _ => None,
        }
    }

    /// Answer the waiting prompt with `passphrase`; refused when nothing is asking.
    pub fn answer(&self, passphrase: String) -> Result<String, String> {
        let asking = self
            .lock()
            .take()
            .ok_or_else(|| "no passphrase prompt is waiting".to_string())?;
        self.shown.send_replace(None);
        asking
            .answer
            .send(passphrase.into_bytes())
            .map_err(|_| format!("the prompt for {} stopped waiting", asking.subject))?;
        Ok(asking.subject)
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Option<Asking>> {
        self.asking
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

#[async_trait]
impl OperatorPassphrase for KeyPrompt {
    async fn ask(&self, request: PassphraseRequest<'_>) -> AskpassOutcome {
        let (answer, answered) = oneshot::channel();
        *self.lock() = Some(Asking {
            subject: request.subject.to_string(),
            answer,
        });
        self.shown.send_replace(Some(request.subject.to_string()));
        let wait = self.wait.min(request.wait.ttl());
        let outcome = match tokio::time::timeout(wait, answered).await {
            Ok(Ok(bytes)) => AskpassOutcome::Answer(Passphrase::from_plaintext(bytes)),
            Ok(Err(_)) => AskpassOutcome::Refused("the prompt was dropped".to_string()),
            Err(_) => AskpassOutcome::Expired,
        };
        // An answer already took the prompt out; an expired one is taken out here.
        self.lock().take();
        self.shown.send_replace(None);
        outcome
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tddy_ssh_key::{KeyOperation, PromptContext, PromptWait};

    fn a_request<'a>(context: &'a PromptContext) -> PassphraseRequest<'a> {
        PassphraseRequest {
            operator: "ada",
            subject: "~/.ssh/id_ed25519 on devbox",
            wait: PromptWait::AtStart,
            context,
        }
    }

    #[tokio::test]
    async fn a_prompt_is_shown_until_it_is_answered_and_the_answer_reaches_the_asker() {
        // Given a start asking for a key's passphrase
        let prompt = std::sync::Arc::new(KeyPrompt::new(Duration::from_secs(30)));
        let context = PromptContext {
            session_id: None,
            operation: KeyOperation::Clone,
        };
        let asker = std::sync::Arc::clone(&prompt);
        let asked = tokio::spawn(async move {
            let context = context;
            match asker.ask(a_request(&context)).await {
                AskpassOutcome::Answer(passphrase) => passphrase.as_bytes().to_vec(),
                other => panic!("the prompt ended without an answer: {other:?}"),
            }
        });
        while prompt.asking().is_none() {
            tokio::task::yield_now().await;
        }

        // When the client answers it
        let shown = prompt.asking();
        let answered = prompt.answer("correct horse".to_string());

        // Then the prompt named the key, the answer reached the asker, and nothing asks any more
        assert_eq!(shown.as_deref(), Some("~/.ssh/id_ed25519 on devbox"));
        assert_eq!(answered.as_deref(), Ok("~/.ssh/id_ed25519 on devbox"));
        assert_eq!(asked.await.expect("the asker ends"), b"correct horse");
        assert_eq!(prompt.asking(), None);
    }

    #[test]
    fn an_answer_with_nothing_asking_is_refused() {
        let prompt = KeyPrompt::new(Duration::from_secs(30));
        assert!(prompt.answer("anything".to_string()).is_err());
    }

    #[tokio::test]
    async fn an_unanswered_prompt_expires_and_is_no_longer_shown() {
        // Given a prompt that waits no time at all
        let prompt = KeyPrompt::new(Duration::ZERO);
        let context = PromptContext {
            session_id: None,
            operation: KeyOperation::Clone,
        };

        // When nobody answers it
        let outcome = prompt.ask(a_request(&context)).await;

        // Then it expired, and the slot is empty again
        assert!(matches!(outcome, AskpassOutcome::Expired), "{outcome:?}");
        assert_eq!(prompt.asking(), None);
    }
}
