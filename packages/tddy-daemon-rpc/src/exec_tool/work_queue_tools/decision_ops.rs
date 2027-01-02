//! `work_item_ask_operator` and `work_item_withdraw_question` (`#queue-truth` 9/12): the queue's
//! owner puts a question to the operator about an item, or takes it back. The queue's own door
//! writes the waiting signal and announces it, so both run on the async path, beside the inbox
//! reads, and go through the port the daemon attaches ([`QueueOperatorDecisions`]).

use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use serde_json::{json, Value};
use tddy_changeset_format::changeset::QuestionOption;
use tddy_tool_engine_session_tools::work_queue_tools::WorkQueueOp;
use tddy_work_queue_api::api::state_sync::{
    AskOperator, DecisionError, PrBodies, QueueOperatorDecisions, SessionItemRef,
};

use super::WorkQueueGithub;

/// How a GitHub client for the item's project is made: the project's account, for its repository.
pub(crate) type GithubClientFactory =
    Box<dyn Fn() -> Result<Box<dyn WorkQueueGithub>, String> + Send>;

/// An item's PR body through the project's GitHub account, read when a body is asked for, never at
/// construction: asking a question reaches no GitHub unless an earlier answer is still to be
/// mirrored.
pub(crate) struct ProjectPrBodies {
    client: Arc<Mutex<GithubClientFactory>>,
}

impl ProjectPrBodies {
    pub(crate) fn new(client: GithubClientFactory) -> Self {
        Self {
            client: Arc::new(Mutex::new(client)),
        }
    }

    fn client_of(client: &Mutex<GithubClientFactory>) -> Result<Box<dyn WorkQueueGithub>, String> {
        (client.lock().unwrap_or_else(|e| e.into_inner()))()
    }
}

#[async_trait]
impl PrBodies for ProjectPrBodies {
    async fn body(&self, number: u64) -> Result<String, String> {
        let client = Arc::clone(&self.client);
        blocking(move || {
            Self::client_of(&client)?
                .get_pr(number)
                .map(|detail| detail.body)
                .map_err(|e| e.to_string())
        })
        .await
    }

    async fn set_body(&self, number: u64, body: &str) -> Result<(), String> {
        let client = Arc::clone(&self.client);
        let body = body.to_string();
        blocking(move || {
            Self::client_of(&client)?
                .patch_pr_title_body(number, None, Some(&body))
                .map_err(|e| e.to_string())
        })
        .await
    }
}

async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|e| format!("the GitHub call failed to finish: {e}"))?
}

/// Run `op` (an ask or a withdraw) on `queue_id`'s queue through `decisions`.
pub(super) async fn run(
    decisions: &Arc<dyn QueueOperatorDecisions>,
    os_user: &str,
    queue_id: &str,
    bodies: Arc<dyn PrBodies>,
    op: WorkQueueOp,
) -> Result<Value, String> {
    match op {
        WorkQueueOp::AskOperator {
            item_id,
            question,
            options,
            recommendation,
            rationale,
        } => {
            let item = item_ref(queue_id, &item_id);
            let ask = AskOperator {
                question,
                options: options
                    .into_iter()
                    .map(|option| QuestionOption {
                        id: option.id,
                        label: option.label,
                        detail: option.detail,
                    })
                    .collect(),
                recommendation,
                rationale,
                asked_by: queue_id.to_string(),
            };
            decisions
                .ask(os_user, &item, ask, bodies)
                .await
                .map_err(refusal)?;
            Ok(json!({ "item_id": item_id, "waiting_on_operator": true }))
        }
        WorkQueueOp::WithdrawQuestion { item_id } => {
            let item = item_ref(queue_id, &item_id);
            decisions
                .withdraw(os_user, &item, bodies)
                .await
                .map_err(refusal)?;
            Ok(json!({ "item_id": item_id, "waiting_on_operator": false }))
        }
        _ => Err("not an operator-question operation".to_string()),
    }
}

fn item_ref(queue_id: &str, item_id: &str) -> SessionItemRef {
    SessionItemRef {
        queue_owner_session_id: queue_id.to_string(),
        item_id: item_id.to_string(),
    }
}

fn refusal(error: DecisionError) -> String {
    error.to_string()
}
