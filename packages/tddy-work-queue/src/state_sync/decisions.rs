//! Questions the queue's owner puts to the operator about an item, and their answers
//! (`#queue-truth` 9/12). An open question shows on the item as `operator.waiting`; an answer records
//! an [`ItemDecision`](tddy_changeset_api::api::changeset::ItemDecision), clears the question, wakes
//! the owner and is appended to the item's PR body under `## Decisions`. A failed PR write is told in
//! the answer and retried on the next one — never silently lost.

use std::sync::Arc;

use tddy_changeset_api::api::session_work_queue::SessionWorkQueues;

use crate::api::state_sync::{
    AnswerOutcome, AskOperator, DecisionError, PrBodies, QueueStateSync, SessionItemRef,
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
        // TODO(operator-decisions): implement
        let _ = (&self.queues, &self.door, &self.pr_bodies, &self.clock);
        let _ = (item, ask);
        Err(DecisionError::Refused("not implemented yet".to_string()))
    }

    /// Withdraw `item`'s open question without an answer.
    pub async fn withdraw(&self, item: &SessionItemRef) -> Result<(), DecisionError> {
        // TODO(operator-decisions): implement
        let _ = item;
        Err(DecisionError::Refused("not implemented yet".to_string()))
    }

    /// The operator chose `option_id`.
    pub async fn answer(
        &self,
        item: &SessionItemRef,
        option_id: &str,
        decided_by: &str,
    ) -> Result<AnswerOutcome, DecisionError> {
        // TODO(operator-decisions): implement
        let _ = (item, option_id, decided_by);
        Err(DecisionError::Refused("not implemented yet".to_string()))
    }
}
