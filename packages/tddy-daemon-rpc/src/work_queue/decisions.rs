//! `AnswerWorkItemQuestion` (`#queue-truth` 9/12): the operator chooses one of the options an item's
//! question offered. The decision is kept on the item, the question cleared, the owner woken and the
//! decision appended to the item's pull request as the project's account; a failed pull-request
//! write is answered, not failed, and retried on the next write.

use std::sync::Arc;

use tddy_rpc::{Request, Response, Status};
use tddy_service_interface::proto::work_queue::{
    AnswerWorkItemQuestionRequest, AnswerWorkItemQuestionResponse,
};
use tddy_work_queue_api::api::state_sync::{DecisionError, SessionItemRef};

use super::activity::Actor;
use super::WorkQueueRpcHandler;
use crate::exec_tool::work_queue_tools::decision_ops::ProjectPrBodies;

impl WorkQueueRpcHandler {
    pub(super) async fn answer_work_item_question_rpc(
        &self,
        request: Request<AnswerWorkItemQuestionRequest>,
    ) -> Result<Response<AnswerWorkItemQuestionResponse>, Status> {
        let req = request.into_inner();
        let call = self.link_call(&req.session_token, req.queue.as_ref())?;
        if let Some(answered) = self
            .forward_addressed::<_, AnswerWorkItemQuestionResponse>(
                "AnswerWorkItemQuestion",
                &call.address.daemon_instance_id,
                &req,
            )
            .await?
        {
            return Ok(Response::new(answered));
        }
        if req.item_id.trim().is_empty() || req.option_id.trim().is_empty() {
            return Err(Status::invalid_argument(
                "item_id and option_id are required",
            ));
        }
        let decisions = self
            .operator_decisions
            .get()
            .ok_or_else(|| Status::failed_precondition("this host keeps no operator questions"))?;
        let (login, _) = self.authenticated_user(&req.session_token)?;
        let sessions_base = self.sessions_base(&call.os_user)?;
        let store = self.stack_store(&sessions_base);
        let env = self
            .git_env_source(&req.session_token)
            .env_of(
                store.clone(),
                &sessions_base,
                &call.os_user,
                &call.address,
                Actor::User {
                    login: login.clone(),
                },
            )
            .await?;
        let bodies = Arc::new(ProjectPrBodies::new(Box::new(move || env.github_client())));
        let item = SessionItemRef {
            queue_owner_session_id: call.address.queue_id.clone(),
            item_id: req.item_id.clone(),
        };
        let outcome = decisions
            .answer(&call.os_user, &item, &req.option_id, &login, bodies)
            .await
            .map_err(status_of)?;
        let record = store
            .read(&call.address.project_id, &call.address.queue_id)
            .map_err(super::project_stacks::store_status)?;
        let work_queue_json =
            serde_json::to_string(&record.stack).map_err(|e| Status::internal(e.to_string()))?;
        Ok(Response::new(AnswerWorkItemQuestionResponse {
            work_queue_json,
            mirrored: outcome.mirrored.is_ok(),
            mirror_error: outcome.mirrored.err().unwrap_or_default(),
        }))
    }
}

fn status_of(error: DecisionError) -> Status {
    match error {
        DecisionError::UnknownItem => Status::not_found(error.to_string()),
        DecisionError::Refused(_) => Status::failed_precondition(error.to_string()),
        DecisionError::Store(_) => Status::internal(error.to_string()),
    }
}
