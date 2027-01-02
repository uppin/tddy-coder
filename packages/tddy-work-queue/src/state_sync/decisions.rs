//! Questions the queue's owner puts to the operator about an item, and their answers
//! (`#queue-truth` 9/12). An open question shows on the item as `operator.waiting`; an answer records
//! an [`ItemDecision`](tddy_changeset_api::api::changeset::ItemDecision), clears the question, wakes
//! the owner and is appended to the item's PR body under `## Decisions`. A failed PR write is told in
//! the answer and retried on the next one — never silently lost.

use std::sync::Arc;

use tddy_changeset_api::api::changeset::{ItemDecision, OperatorQuestion, WorkItem};
use tddy_changeset_api::api::session_work_queue::{SessionWorkQueueError, SessionWorkQueues};
use tddy_work_queue_rules::item_signals::{SignalValue, SignalWrite, MAX_SIGNAL_TEXT_CHARS};
use tddy_work_queue_rules::operator_decisions::{
    chosen_option, with_decision, OPERATOR_ANSWER_KEY, OPERATOR_WAITING_KEY,
};

use crate::api::state_sync::{
    AnswerOutcome, AskOperator, DecisionError, PrBodies, QueueStateSync, SessionItemRef,
    StateSyncError,
};

/// The source decision signals are written as.
pub const OPERATOR_DECISIONS_SOURCE: &str = "operator-decisions";

pub struct OperatorDecisions {
    queues: SessionWorkQueues,
    door: Arc<dyn QueueStateSync>,
    pr_bodies: Arc<dyn PrBodies>,
    clock: Arc<dyn Fn() -> u64 + Send + Sync>,
}

impl OperatorDecisions {
    pub fn new(
        queues: SessionWorkQueues,
        door: Arc<dyn QueueStateSync>,
        pr_bodies: Arc<dyn PrBodies>,
        clock: Arc<dyn Fn() -> u64 + Send + Sync>,
    ) -> Self {
        Self {
            queues,
            door,
            pr_bodies,
            clock,
        }
    }

    /// Put `ask` to the operator about `item`; a question already open is replaced.
    pub async fn ask(&self, item: &SessionItemRef, ask: AskOperator) -> Result<(), DecisionError> {
        check_offer(&ask)?;
        let question = OperatorQuestion {
            question: ask.question,
            options: ask.options,
            recommendation: ask.recommendation,
            rationale: ask.rationale,
            asked_at_unix_ms: (self.clock)(),
            asked_by: ask.asked_by,
        };
        let waiting = signal_text("waiting on you", &question.question);
        self.edit_item(item, |it| it.operator_question = Some(question))?;
        self.door
            .apply(
                item,
                &[
                    SignalWrite {
                        key: OPERATOR_ANSWER_KEY.to_string(),
                        value: None,
                    },
                    warning(OPERATOR_WAITING_KEY, waiting),
                ],
                OPERATOR_DECISIONS_SOURCE,
            )
            .await
            .map_err(door_error)?;
        self.mirror_pending(item).await?;
        Ok(())
    }

    /// Withdraw `item`'s open question without an answer.
    pub async fn withdraw(&self, item: &SessionItemRef) -> Result<(), DecisionError> {
        let mut open = false;
        self.edit_item(item, |it| open = it.operator_question.take().is_some())?;
        if !open {
            return Err(DecisionError::Refused(
                "the item has no open question".to_string(),
            ));
        }
        self.door
            .apply(
                item,
                &[SignalWrite {
                    key: OPERATOR_WAITING_KEY.to_string(),
                    value: None,
                }],
                OPERATOR_DECISIONS_SOURCE,
            )
            .await
            .map_err(door_error)?;
        Ok(())
    }

    /// The operator chose `option_id`.
    pub async fn answer(
        &self,
        item: &SessionItemRef,
        option_id: &str,
        decided_by: &str,
    ) -> Result<AnswerOutcome, DecisionError> {
        let decided_at_unix_ms = (self.clock)();
        let mut recorded = Err(DecisionError::UnknownItem);
        self.edit_item(item, |it| {
            recorded = record_answer(it, option_id, decided_by, decided_at_unix_ms);
        })?;
        let decision = recorded?;
        self.door
            .apply(
                item,
                &[
                    SignalWrite {
                        key: OPERATOR_WAITING_KEY.to_string(),
                        value: None,
                    },
                    warning(
                        OPERATOR_ANSWER_KEY,
                        signal_text(
                            &format!("answered {}", decision.chosen.label),
                            &decision.question,
                        ),
                    ),
                ],
                OPERATOR_DECISIONS_SOURCE,
            )
            .await
            .map_err(door_error)?;
        let mirrored = self
            .mirror_pending(item)
            .await?
            .into_iter()
            .find(|(decided, _)| same_decision(decided, &decision))
            .map_or(Ok(()), |(_, result)| result);
        let decision = self
            .decisions_of(item)?
            .into_iter()
            .find(|kept| same_decision(kept, &decision))
            .unwrap_or(decision);
        Ok(AnswerOutcome { decision, mirrored })
    }

    /// Change `item` under the queue's record lock; `UnknownItem` when the queue holds no such item.
    fn edit_item(
        &self,
        item: &SessionItemRef,
        change: impl FnOnce(&mut WorkItem),
    ) -> Result<(), DecisionError> {
        let mut found = false;
        self.queues
            .update(&item.queue_owner_session_id, |queue| {
                if let Some(target) = queue.nodes.iter_mut().find(|n| n.node_id == item.item_id) {
                    found = true;
                    change(target);
                }
            })
            .map_err(store_error)?;
        found.then_some(()).ok_or(DecisionError::UnknownItem)
    }

    fn decisions_of(&self, item: &SessionItemRef) -> Result<Vec<ItemDecision>, DecisionError> {
        Ok(self.item_of(item)?.decisions)
    }

    fn item_of(&self, item: &SessionItemRef) -> Result<WorkItem, DecisionError> {
        self.queues
            .read(&item.queue_owner_session_id)
            .map_err(store_error)?
            .and_then(|record| {
                record
                    .queue
                    .nodes
                    .into_iter()
                    .find(|n| n.node_id == item.item_id)
            })
            .ok_or(DecisionError::UnknownItem)
    }

    /// Write every decision of `item` that is not in its PR body yet, and keep what each write
    /// came to on the decision: mirrored, or the reason it was not.
    async fn mirror_pending(
        &self,
        item: &SessionItemRef,
    ) -> Result<Vec<(ItemDecision, Result<(), String>)>, DecisionError> {
        let current = self.item_of(item)?;
        let pr_number = current.pr.as_ref().map(|pr| pr.number);
        let mut results = Vec::new();
        for decision in current.decisions.iter().filter(|d| !d.mirrored) {
            let result = match pr_number {
                Some(number) => self.append_to_pr_body(number, decision).await,
                None => Err("the item has no pull request yet".to_string()),
            };
            results.push((decision.clone(), result));
        }
        if results.is_empty() {
            return Ok(results);
        }
        self.edit_item(item, |it| {
            for kept in it.decisions.iter_mut() {
                if let Some((_, result)) = results.iter().find(|(d, _)| same_decision(d, kept)) {
                    kept.mirrored = result.is_ok();
                    kept.mirror_error = result.clone().err();
                }
            }
        })?;
        Ok(results)
    }

    async fn append_to_pr_body(&self, number: u64, decision: &ItemDecision) -> Result<(), String> {
        let body = self.pr_bodies.body(number).await?;
        let updated = with_decision(&body, decision);
        if updated != body {
            self.pr_bodies.set_body(number, &updated).await?;
        }
        Ok(())
    }
}

/// Move `item`'s open question into a decision recorded on it, or say why not; the item is left as
/// it was when refused.
fn record_answer(
    item: &mut WorkItem,
    option_id: &str,
    decided_by: &str,
    decided_at_unix_ms: u64,
) -> Result<ItemDecision, DecisionError> {
    let question = item.operator_question.as_ref();
    let chosen = chosen_option(question, option_id)
        .map_err(|refusal| DecisionError::Refused(refusal.to_string()))?
        .clone();
    let asked = item
        .operator_question
        .take()
        .expect("an option was chosen from the open question");
    let decision = ItemDecision {
        question: asked.question,
        chosen,
        recommended: asked.recommendation,
        decided_by: decided_by.to_string(),
        decided_at_unix_ms,
        mirrored: false,
        mirror_error: None,
    };
    item.decisions.push(decision.clone());
    Ok(decision)
}

fn same_decision(a: &ItemDecision, b: &ItemDecision) -> bool {
    a.decided_at_unix_ms == b.decided_at_unix_ms && a.question == b.question
}

fn check_offer(ask: &AskOperator) -> Result<(), DecisionError> {
    if ask.options.is_empty() {
        return Err(DecisionError::Refused(
            "a question offers at least one option".to_string(),
        ));
    }
    let recommended_is_offered = |id: &String| ask.options.iter().any(|o| &o.id == id);
    match &ask.recommendation {
        Some(id) if !recommended_is_offered(id) => Err(DecisionError::Refused(format!(
            "the recommendation `{id}` is not one of the options offered"
        ))),
        _ => Ok(()),
    }
}

fn warning(key: &str, text: String) -> SignalWrite {
    SignalWrite {
        key: key.to_string(),
        value: Some(SignalValue {
            text,
            tone: tddy_changeset_api::api::changeset::BadgeTone::Warning,
        }),
    }
}

/// `lead`, a colon and `subject`, cut to what a signal may hold.
fn signal_text(lead: &str, subject: &str) -> String {
    let text = format!(
        "{lead}: {}",
        subject.split_whitespace().collect::<Vec<_>>().join(" ")
    );
    if text.chars().count() <= MAX_SIGNAL_TEXT_CHARS {
        return text;
    }
    let mut cut: String = text.chars().take(MAX_SIGNAL_TEXT_CHARS - 1).collect();
    cut.push('…');
    cut
}

fn store_error(error: SessionWorkQueueError) -> DecisionError {
    DecisionError::Store(error.to_string())
}

fn door_error(error: StateSyncError) -> DecisionError {
    match error {
        StateSyncError::Refused(reason) => DecisionError::Refused(reason),
        other => DecisionError::Store(other.to_string()),
    }
}
