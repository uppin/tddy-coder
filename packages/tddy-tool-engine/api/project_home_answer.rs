//! What the two answer tools need from their host.

use async_trait::async_trait;
use serde_json::Value;
use tddy_discovery_api::api::subagent::PermissionAnswer;
use tddy_service_interface::proto::activity::QuestionAnswer;
use tddy_worktree_service_rules::session_target::{HomeCaller, SessionTarget};

use crate::api::project_home::ProjectHomePort;

/// What the tool needs from the daemon beyond the target resolver: delivering an answer to a hook
/// waiting on this host.
#[async_trait]
pub trait ProjectHomeAnswerPort: ProjectHomePort {
    /// Deliver `home`'s `answer` to the permission prompt `target`'s hook waits on, with `message`
    /// for a rejection. An error names why it was refused: the caller is not the target's
    /// orchestrator, the request was already answered (by whom), no such request is pending, or it
    /// is a question rather than a permission.
    ///
    /// The default refuses, so a port that serves no answers need not name it.
    async fn answer_permission(
        &self,
        home: &HomeCaller,
        target: &SessionTarget,
        answer: PermissionAnswer,
        message: Option<String>,
    ) -> Result<Value, String> {
        // The daemon, which owns this host's `PendingAnswers`, implements this.
        let _ = (home, target, answer, message);
        Err("this host serves no permission answers".to_string())
    }

    /// Deliver `home`'s `answers` to the question `target`'s hook waits on under `request_id`
    /// (`#home-inbox` 8/9). An error names why it was refused: the caller is not the target's
    /// orchestrator, the request was already answered (by whom), no such request is pending, it is
    /// a permission rather than a question, it carries no `request_id`, or the answers do not fit
    /// the question (which index, which label).
    ///
    /// The default refuses, so a port that serves no answers need not name it.
    async fn answer_question(
        &self,
        home: &HomeCaller,
        target: &SessionTarget,
        request_id: &str,
        answers: Vec<QuestionAnswer>,
    ) -> Result<Value, String> {
        // The daemon, which owns this host's `PendingAnswers`, implements this.
        let _ = (home, target, request_id, answers);
        Err("this host serves no question answers".to_string())
    }
}
