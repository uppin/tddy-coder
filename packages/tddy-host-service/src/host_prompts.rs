//! The in-process registry of the questions a host is waiting on an operator to answer. The
//! prompts themselves and the registry port are this crate's interface
//! (`tddy_host_service_api::api::host_prompts`), which this module shows at its own path.

use std::collections::HashMap;
use std::sync::Mutex;
use tokio::sync::{broadcast, oneshot};

pub use tddy_host_service_api::api::host_prompts::{
    answer_before_expiry, AnswerHandoff, AnswerRejection, HostPromptRegistry, PendingPrompt,
    PromptAbout, PromptEvent, PromptIssue, PromptKind, PromptLifecycleSink, PromptOperation,
    PromptReply, PromptResolution, PROMPT_TTL,
};

/// How many issued prompts the feed buffers for a subscriber that has not read yet.
///
/// A prompt is raised by an operator action, one at a time, so this is generous by orders of
/// magnitude — it exists so that a browser mid-reconnect cannot make the *issuing* side block or
/// fail, not because a burst is expected.
const PROMPT_FEED_CAPACITY: usize = 32;

/// How many prompt events the operator store's feed buffers for a subscriber that has not read
/// yet (`#vault-prompt` 2/5).
///
/// Carries issued prompts and resolutions alike, so it is roomier than the issued-only feed — but
/// the same reasoning holds: prompts arrive one operator action at a time.
const PROMPT_EVENT_CAPACITY: usize = 64;

/// The in-process registry behind `StreamHostPrompts` / `AnswerHostPrompt`.
pub struct InMemoryHostPromptRegistry {
    prompts: Mutex<HashMap<String, PromptRecord>>,
    issued: broadcast::Sender<PendingPrompt>,
    /// Every prompt issued and every prompt resolved, for the operator prompt store (`#vault-prompt`
    /// 2/5). Published alongside the issued-only feed and the lifecycle sink, never instead of them.
    events: broadcast::Sender<PromptEvent>,
    sink: std::sync::Arc<dyn PromptLifecycleSink>,
}

/// The sink a registry built with [`InMemoryHostPromptRegistry::new`] reports to: nothing, which
/// is what [`PromptLifecycleSink`]'s default methods do.
struct NoLifecycleSink;

impl PromptLifecycleSink for NoLifecycleSink {}

/// A prompt and the two halves of the channel its answer travels down.
///
/// Holding the sender is what makes a prompt unanswered: single use is the presence of the half
/// that can still deliver an answer, not a flag beside a stored one that could disagree with it.
/// The ciphertext passes through — it is handed to the waiting operation and never kept here — and
/// the plaintext never enters this type at all.
struct PromptRecord {
    prompt: PendingPrompt,
    /// Taken by the first answer. `None` means this prompt has been answered.
    unanswered: Option<oneshot::Sender<PromptReply>>,
    /// Parked until the operation that raised this prompt claims it, so an answer arriving before
    /// the claim waits in the channel rather than being dropped.
    handoff: Option<oneshot::Receiver<PromptReply>>,
}

impl InMemoryHostPromptRegistry {
    #[must_use]
    pub fn new() -> Self {
        Self {
            prompts: Mutex::new(HashMap::new()),
            issued: broadcast::channel(PROMPT_FEED_CAPACITY).0,
            events: broadcast::channel(PROMPT_EVENT_CAPACITY).0,
            sink: std::sync::Arc::new(NoLifecycleSink),
        }
    }

    /// This registry, telling `sink` about every prompt it issues and resolves (`#key-unlock` 2/7).
    #[must_use]
    pub fn with_lifecycle_sink(self, sink: std::sync::Arc<dyn PromptLifecycleSink>) -> Self {
        Self { sink, ..self }
    }

    /// Put `prompt` on the feed with its answer channel, expiring everything that can no longer be
    /// answered. What `issue` and [`Self::issue_with`] do after they have stamped a prompt.
    fn register(&self, prompt: PendingPrompt, now_unix_ms: i64) -> PendingPrompt {
        // Collected under the lock and reported after it: the sink may be slow, and it must never
        // be called back *into* the registry while this map is held.
        let expired = {
            let mut prompts = self.lock();
            // Prompts that can no longer be answered are dead weight, and this is the only moment
            // the registry is guaranteed to be woken — nothing sweeps it on a timer. Without this a
            // long-lived daemon accumulates one entry per prompt ever raised.
            let expired: Vec<PendingPrompt> = prompts
                .values()
                .filter(|record| {
                    // A prompt already answered is not *expiring* — its operator answered it, and
                    // that resolution was reported when it happened. Reporting this one as expired
                    // would publish a second, wrong resolution for the same prompt.
                    record.unanswered.is_some() && now_unix_ms >= record.prompt.expires_at_unix_ms
                })
                .map(|record| record.prompt.clone())
                .collect();
            prompts.retain(|_, record| now_unix_ms < record.prompt.expires_at_unix_ms);
            let (unanswered, handoff) = oneshot::channel();
            prompts.insert(
                prompt.prompt_id.clone(),
                PromptRecord {
                    prompt: prompt.clone(),
                    unanswered: Some(unanswered),
                    handoff: Some(handoff),
                },
            );
            expired
        };
        for expired in &expired {
            self.sink
                .resolved(&expired.prompt_id, PromptResolution::Expired);
            // A prompt the registry reaps between subscribers still owes the store's feed its
            // resolution: a dialog showing it closes on the feed, not on a sweep it cannot see.
            let _ = self.events.send(PromptEvent::Resolved {
                prompt_id: expired.prompt_id.clone(),
                issued_for: expired.issued_for.clone(),
                how: PromptResolution::Expired,
            });
        }
        // Nobody watching is the ordinary case for a host whose operator has no browser open: the
        // prompt is still registered, and `pending` hands it to whoever subscribes next.
        let _ = self.issued.send(prompt.clone());
        let _ = self.events.send(PromptEvent::Issued(prompt.clone()));
        self.sink.issued(&prompt);
        prompt
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<String, PromptRecord>> {
        // What this guards is a map of records with no cross-entry invariant: a thread that
        // panicked while holding it left nothing half-written, and a poisoned lock that refused
        // every later prompt would be a strictly worse outcome than reading what is there.
        self.prompts.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Take the one answer `prompt_id` has, for the operator it was raised for.
    ///
    /// Ownership, single use and expiry are one check wherever the answer travels as ciphertext,
    /// plaintext or a decline — three spellings of the check are three chances for one of them to
    /// drift.
    fn claim_for_answer(
        &self,
        prompt_id: &str,
        answered_by: &str,
        now_unix_ms: i64,
    ) -> Result<(oneshot::Sender<PromptReply>, PendingPrompt), AnswerRejection> {
        let mut prompts = self.lock();
        let record = prompts
            .get_mut(prompt_id)
            .ok_or(AnswerRejection::UnknownPrompt)?;
        // Checked before anything else, and reported as a prompt that does not exist: an answer
        // from a session that did not raise this question is refused in terms that reveal nothing
        // about it — not that it exists, not whose it is, not whether it is still open. It returns
        // *before* the sender is taken, so a stranger cannot spend the one answer this prompt has.
        if record.prompt.issued_for != answered_by {
            return Err(AnswerRejection::UnknownPrompt);
        }
        // Checked before expiry, so a replayed answer is reported as the replay it is rather than
        // as a timeout — the two call for different responses from whoever sent it.
        if record.unanswered.is_none() {
            return Err(AnswerRejection::AlreadyAnswered);
        }
        if now_unix_ms >= record.prompt.expires_at_unix_ms {
            return Err(AnswerRejection::Expired);
        }
        let waiting = record
            .unanswered
            .take()
            .expect("the sender was present a line ago and this map is locked");
        Ok((waiting, record.prompt.clone()))
    }

    /// Hand `reply` to the one operation waiting on `prompt_id`.
    fn deliver(
        &self,
        prompt_id: &str,
        answered_by: &str,
        reply: PromptReply,
        now_unix_ms: i64,
    ) -> Result<(), AnswerRejection> {
        let (waiting, prompt) = self.claim_for_answer(prompt_id, answered_by, now_unix_ms)?;
        // Nobody waiting is an ordinary outcome — an answer to a prompt whose operation has already
        // given up. The prompt still counts as answered, so it cannot be answered again, and the
        // reply goes nowhere: it is dropped with the channel rather than kept here.
        let _ = waiting.send(reply);
        // Reported after the answer is delivered and the lock is dropped: the sink may be slow, and
        // it must never be called back *into* the registry while this map is held.
        self.report_resolved(&prompt, PromptResolution::Answered);
        Ok(())
    }

    /// Tell the sink and the store's feed that `prompt` stopped being answerable `how`.
    fn report_resolved(&self, prompt: &PendingPrompt, how: PromptResolution) {
        self.sink.resolved(&prompt.prompt_id, how);
        // Nobody watching is the ordinary case; the feed's priming covers whoever subscribes next.
        let _ = self.events.send(PromptEvent::Resolved {
            prompt_id: prompt.prompt_id.clone(),
            issued_for: prompt.issued_for.clone(),
            how,
        });
    }
}

impl Default for InMemoryHostPromptRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl HostPromptRegistry for InMemoryHostPromptRegistry {
    fn issue_with(&self, issue: PromptIssue<'_>) -> PendingPrompt {
        let prompt = PendingPrompt {
            prompt_id: uuid::Uuid::now_v7().to_string(),
            issued_for: issue.issued_for.to_string(),
            kind: issue.kind,
            subject: issue.subject.to_string(),
            expires_at_unix_ms: issue.now_unix_ms + issue.ttl.as_millis() as i64,
            context: issue.context.cloned(),
        };
        self.register(prompt, issue.now_unix_ms)
    }

    fn issue(
        &self,
        issued_for: &str,
        kind: PromptKind,
        subject: &str,
        now_unix_ms: i64,
    ) -> PendingPrompt {
        self.issue_with(PromptIssue {
            issued_for,
            kind,
            subject,
            ttl: PROMPT_TTL,
            context: None,
            now_unix_ms,
        })
    }

    fn pending(&self, issued_for: &str, now_unix_ms: i64) -> Vec<PendingPrompt> {
        self.lock()
            .values()
            .filter(|record| {
                record.prompt.issued_for == issued_for
                    && record.unanswered.is_some()
                    && now_unix_ms < record.prompt.expires_at_unix_ms
            })
            .map(|record| record.prompt.clone())
            .collect()
    }

    fn answer(
        &self,
        prompt_id: &str,
        answered_by: &str,
        encrypted_answer: Vec<u8>,
        now_unix_ms: i64,
    ) -> Result<(), AnswerRejection> {
        self.deliver(
            prompt_id,
            answered_by,
            PromptReply::Encrypted(encrypted_answer),
            now_unix_ms,
        )
    }

    fn answer_plaintext(
        &self,
        prompt_id: &str,
        answered_by: &str,
        answer: tddy_ssh_key_api::api::Passphrase,
        now_unix_ms: i64,
    ) -> Result<(), AnswerRejection> {
        self.deliver(
            prompt_id,
            answered_by,
            PromptReply::Plaintext(answer),
            now_unix_ms,
        )
    }

    fn decline(
        &self,
        prompt_id: &str,
        declined_by: &str,
        now_unix_ms: i64,
    ) -> Result<(), AnswerRejection> {
        let (waiting, prompt) = self.claim_for_answer(prompt_id, declined_by, now_unix_ms)?;
        // The operation stops waiting at once: the decline is delivered, not left for the expiry
        // to reap.
        let _ = waiting.send(PromptReply::Declined);
        self.report_resolved(&prompt, PromptResolution::Declined);
        Ok(())
    }

    fn events(&self) -> broadcast::Receiver<PromptEvent> {
        self.events.subscribe()
    }

    fn withdraw(&self, prompt_id: &str) {
        let withdrawn = {
            let mut prompts = self.lock();
            // Only a prompt nobody has answered is withdrawn: an answered one was resolved when it
            // was answered, and this must not report a second, wrong resolution for it.
            if prompts
                .get(prompt_id)
                .is_some_and(|record| record.unanswered.is_some())
            {
                prompts.remove(prompt_id)
            } else {
                None
            }
        };
        // Reported after the lock is dropped, as everywhere here. Dropping the record drops the
        // sender, which releases any operation still awaiting the answer.
        if let Some(withdrawn) = withdrawn {
            self.report_resolved(&withdrawn.prompt, PromptResolution::Cancelled);
        }
    }

    fn awaited_answer(&self, prompt_id: &str) -> Option<AnswerHandoff> {
        self.lock()
            .get_mut(prompt_id)
            .and_then(|record| record.handoff.take())
    }

    fn subscribe(&self) -> broadcast::Receiver<PendingPrompt> {
        self.issued.subscribe()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A registry double is not used here: these are the guarantees of the real type, so the real
    /// type is what must be exercised. Time is injected instead, so expiry needs no sleep.
    fn a_registry() -> impl HostPromptRegistry {
        InMemoryHostPromptRegistry::new()
    }

    const T0: i64 = 1_788_696_000_000;
    fn after(ms: i64) -> i64 {
        T0 + ms
    }

    /// The operator raising the prompts below, and one who is not.
    const RAISED_BY: &str = "ada";
    const SOMEBODY_ELSE: &str = "grace";

    /// An operator who walks away must not pin the operation waiting on them forever.
    #[test]
    fn an_unanswered_prompt_expires_and_releases_its_operation() {
        let registry = a_registry();
        let prompt = registry.issue(RAISED_BY, PromptKind::SshKeyPassphrase, "id_ed25519", T0);

        let past_ttl = after(PROMPT_TTL.as_millis() as i64 + 1);

        assert!(
            registry.pending(RAISED_BY, past_ttl).is_empty(),
            "an expired prompt is no longer pending"
        );
        assert_eq!(
            registry.answer(&prompt.prompt_id, RAISED_BY, vec![1, 2, 3], past_ttl),
            Err(AnswerRejection::Expired),
            "and it can no longer be answered"
        );
    }

    /// Single use. Beyond not adding a key twice, this stops one prompt becoming a guessing oracle
    /// that quietly accepts repeated attempts.
    #[test]
    fn a_prompt_accepts_exactly_one_answer() {
        let registry = a_registry();
        let prompt = registry.issue(RAISED_BY, PromptKind::SshKeyPassphrase, "id_ed25519", T0);

        assert_eq!(
            registry.answer(&prompt.prompt_id, RAISED_BY, vec![1], after(10)),
            Ok(())
        );
        assert_eq!(
            registry.answer(&prompt.prompt_id, RAISED_BY, vec![2], after(20)),
            Err(AnswerRejection::AlreadyAnswered),
            "a second answer to the same prompt is refused"
        );
    }

    #[test]
    fn an_unknown_prompt_id_is_rejected() {
        let registry = a_registry();

        assert_eq!(
            registry.answer("never-issued", RAISED_BY, vec![1], T0),
            Err(AnswerRejection::UnknownPrompt)
        );
    }

    /// A prompt's subject is shown in a dialog, so it must describe the key — never carry the secret
    /// that unlocks it.
    #[test]
    fn a_pending_prompt_names_its_subject_and_its_expiry() {
        let registry = a_registry();
        let prompt = registry.issue(RAISED_BY, PromptKind::SshKeyPassphrase, "id_ed25519", T0);

        let pending = registry.pending(RAISED_BY, after(1));
        assert_eq!(pending.len(), 1);
        assert_eq!(pending[0].subject, "id_ed25519");
        assert_eq!(
            pending[0].expires_at_unix_ms,
            T0 + PROMPT_TTL.as_millis() as i64
        );
        assert_eq!(prompt.kind, PromptKind::SshKeyPassphrase);
    }

    /// A prompt's subject is a path on this host that one operator named. Listed to another, it is
    /// disclosed to them — and offers them a single-use prompt they can spend.
    #[test]
    fn a_prompt_is_not_pending_for_an_operator_who_did_not_raise_it() {
        let registry = a_registry();
        registry.issue(RAISED_BY, PromptKind::SshKeyPassphrase, "id_ed25519", T0);

        assert_eq!(
            registry.pending(SOMEBODY_ELSE, after(1)),
            vec![],
            "another operator was shown this prompt, and the private-key path it names"
        );
    }

    /// Refusing a stranger must not double as a lookup service: were the refusal distinguishable
    /// from an unknown id, any session could enumerate which prompt ids are live.
    #[test]
    fn an_answer_from_another_operator_is_refused_as_an_unknown_prompt_would_be() {
        let registry = a_registry();
        let prompt = registry.issue(RAISED_BY, PromptKind::SshKeyPassphrase, "id_ed25519", T0);

        assert_eq!(
            registry.answer(&prompt.prompt_id, SOMEBODY_ELSE, vec![1], after(10)),
            registry.answer("never-issued", SOMEBODY_ELSE, vec![1], after(10)),
            "a live prompt id must be indistinguishable from a fictional one"
        );
    }

    /// The single answer a prompt has belongs to the operator who raised it. Spent by anybody else,
    /// their add is dead for the whole of the TTL and there is nothing they can do about it.
    #[test]
    fn an_answer_from_another_operator_does_not_consume_the_prompt() {
        let registry = a_registry();
        let prompt = registry.issue(RAISED_BY, PromptKind::SshKeyPassphrase, "id_ed25519", T0);

        let _refused = registry.answer(&prompt.prompt_id, SOMEBODY_ELSE, vec![1], after(10));

        assert_eq!(
            registry.answer(&prompt.prompt_id, RAISED_BY, vec![2], after(20)),
            Ok(()),
            "a stranger's refused answer spent the one answer this prompt had"
        );
    }

    /// A prompt whose operation stopped waiting is taken off the operator's screen and inbox, not
    /// left answerable for nothing until it expires (n125).
    #[test]
    fn a_withdrawn_prompt_is_no_longer_pending_and_resolves_cancelled() {
        // Given a registry that tells a sink how each prompt resolved, and one open prompt
        let resolutions = std::sync::Arc::new(AResolutionLog::default());
        let registry = InMemoryHostPromptRegistry::new().with_lifecycle_sink(resolutions.clone());
        let prompt = registry.issue(RAISED_BY, PromptKind::SshKeyPassphrase, "id_ed25519", T0);

        // When the operation that raised it withdraws it
        registry.withdraw(&prompt.prompt_id);

        // Then it is not pending, it resolved cancelled, and a late answer finds nothing
        assert_eq!(
            (
                registry.pending(RAISED_BY, after(10)),
                resolutions.seen(),
                registry.answer(&prompt.prompt_id, RAISED_BY, vec![1], after(20)),
            ),
            (
                Vec::new(),
                vec![(prompt.prompt_id.clone(), PromptResolution::Cancelled)],
                Err(AnswerRejection::UnknownPrompt),
            )
        );
    }

    /// Every resolution a registry reported, in order.
    #[derive(Default)]
    struct AResolutionLog {
        seen: Mutex<Vec<(String, PromptResolution)>>,
    }

    impl AResolutionLog {
        fn seen(&self) -> Vec<(String, PromptResolution)> {
            self.seen.lock().expect("the log").clone()
        }
    }

    impl PromptLifecycleSink for AResolutionLog {
        fn resolved(&self, prompt_id: &str, how: PromptResolution) {
            self.seen
                .lock()
                .expect("the log")
                .push((prompt_id.to_string(), how));
        }
    }
}
