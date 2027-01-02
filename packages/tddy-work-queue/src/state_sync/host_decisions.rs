//! [`QueueOperatorDecisions`] over the queues a host holds (`#queue-truth` 9/12): each call builds
//! the [`OperatorDecisions`] of the calling OS user's queues from their doors, and the PR bodies of
//! the item's project the caller brought.

use std::sync::Arc;

use async_trait::async_trait;

use super::decisions::OperatorDecisions;
use crate::api::state_sync::{
    AnswerOutcome, AskOperator, DecisionError, PrBodies, QueueDoors, QueueOperatorDecisions,
    SessionItemRef,
};

pub struct HostOperatorDecisions {
    doors: Arc<dyn QueueDoors>,
    clock: Arc<dyn Fn() -> u64 + Send + Sync>,
}

impl HostOperatorDecisions {
    /// Decisions over `doors`, stamped with `clock` (unix ms).
    pub fn new(doors: Arc<dyn QueueDoors>, clock: Arc<dyn Fn() -> u64 + Send + Sync>) -> Self {
        Self { doors, clock }
    }

    fn decisions_of(
        &self,
        os_user: &str,
        bodies: Arc<dyn PrBodies>,
    ) -> Result<OperatorDecisions, DecisionError> {
        let (queues, door) = self.doors.doors_for(os_user).ok_or_else(|| {
            DecisionError::Store(format!("OS user {os_user} holds no work queues here"))
        })?;
        Ok(OperatorDecisions::new(
            queues,
            door,
            bodies,
            Arc::clone(&self.clock),
        ))
    }
}

#[async_trait]
impl QueueOperatorDecisions for HostOperatorDecisions {
    async fn ask(
        &self,
        os_user: &str,
        item: &SessionItemRef,
        ask: AskOperator,
        bodies: Arc<dyn PrBodies>,
    ) -> Result<(), DecisionError> {
        self.decisions_of(os_user, bodies)?.ask(item, ask).await
    }

    async fn withdraw(
        &self,
        os_user: &str,
        item: &SessionItemRef,
        bodies: Arc<dyn PrBodies>,
    ) -> Result<(), DecisionError> {
        self.decisions_of(os_user, bodies)?.withdraw(item).await
    }

    async fn answer(
        &self,
        os_user: &str,
        item: &SessionItemRef,
        option_id: &str,
        decided_by: &str,
        bodies: Arc<dyn PrBodies>,
    ) -> Result<AnswerOutcome, DecisionError> {
        self.decisions_of(os_user, bodies)?
            .answer(item, option_id, decided_by)
            .await
    }
}
