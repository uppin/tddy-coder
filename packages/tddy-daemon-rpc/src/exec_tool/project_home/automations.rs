//! The four automation tools answered on this host (`#automations` 2/4): an orchestrator creates,
//! lists, updates and deletes its project's automations in the host's store.
//!
//! The role gate is upstream ([`super::caller::project_home_caller`]): every caller here is a
//! project-home or orchestrator session. What this port adds is the automation's own scope — the
//! caller's project and OS user — and the one rule the tools' arguments cannot carry: the action's
//! target is a session of the caller's project on this host.

use async_trait::async_trait;
use serde_json::{json, Value};
use tddy_agent_launch::conversation_spawn::session_tool_role;
use tddy_automations_api::api::model::{
    Action, AutomationPatch, NewAutomation, ProjectScope, Trigger,
};
use tddy_changeset_format::session_lifecycle::unified_session_dir_path;
use tddy_daemon_kernel_api::api::daemon_identity::local_instance_id_for_config;
use tddy_rpc::Status;
use tddy_service_interface::proto::exec_tools::{ExecuteToolRequest, ExecuteToolResponse};
use tddy_tool_engine_api::api::automation::{AutomationToolPort, NO_AUTOMATIONS};
use tddy_tool_engine_api::api::project_home_tools::HomeToolCall;
use tddy_tool_engine_api::api::session_tool_role::SessionToolRole;
use tddy_tool_engine_contract::ToolOutcome;
use tddy_worktree_service_rules::session_target::HomeCaller;

use super::super::ExecToolRpcHandler;
use crate::exec_tool::project_home::daemon_home::DaemonProjectHome;

#[async_trait]
impl AutomationToolPort for DaemonProjectHome {
    async fn create_automation(
        &self,
        home: &HomeCaller,
        request: NewAutomation,
    ) -> Result<Value, String> {
        let store = self.automations.as_deref().ok_or(NO_AUTOMATIONS)?;
        self.refuse_sessions_outside_the_project(home, &request.action, Some(&request.trigger))?;
        let automation = store
            .create(&self.automation_scope(home), request, store.now_unix_ms())
            .map_err(|e| e.to_string())?;
        serde_json::to_value(&automation)
            .map_err(|e| format!("the automation could not be answered: {e}"))
    }

    async fn list_automations(&self, home: &HomeCaller) -> Result<Value, String> {
        let store = self.automations.as_deref().ok_or(NO_AUTOMATIONS)?;
        let automations = store.list(&self.automation_scope(home));
        let automations = serde_json::to_value(&automations)
            .map_err(|e| format!("the automations could not be answered: {e}"))?;
        Ok(json!({ "automations": automations }))
    }

    async fn update_automation(
        &self,
        home: &HomeCaller,
        automation_id: &str,
        patch: AutomationPatch,
    ) -> Result<Value, String> {
        let store = self.automations.as_deref().ok_or(NO_AUTOMATIONS)?;
        if let Some(action) = &patch.action {
            self.refuse_sessions_outside_the_project(home, action, patch.trigger.as_ref())?;
        } else if let Some(trigger) = &patch.trigger {
            self.refuse_event_sessions_outside_the_project(home, trigger)?;
        }
        let automation = store
            .update(
                &self.automation_scope(home),
                automation_id,
                patch,
                store.now_unix_ms(),
            )
            .map_err(|e| e.to_string())?;
        serde_json::to_value(&automation)
            .map_err(|e| format!("the automation could not be answered: {e}"))
    }

    async fn delete_automation(
        &self,
        home: &HomeCaller,
        automation_id: &str,
    ) -> Result<Value, String> {
        let store = self.automations.as_deref().ok_or(NO_AUTOMATIONS)?;
        store
            .delete(&self.automation_scope(home), automation_id)
            .map_err(|e| e.to_string())?;
        Ok(json!({ "automation_id": automation_id, "deleted": true }))
    }
}

impl ExecToolRpcHandler {
    /// Serve `req`'s automation tool for its caller. The one gate these tools add beyond the
    /// port's: their caller must be an orchestrator session, and the refusal is the tool's own
    /// answer — an ordinary session's agent sees why, not a failed RPC.
    pub(super) async fn run_automation_tool(
        &self,
        req: &ExecuteToolRequest,
        sessions_base: &std::path::Path,
    ) -> Result<ExecuteToolResponse, Status> {
        let caller = orchestrator_caller_of(&self.fs, sessions_base, req)?;
        let port = self.project_home_port(
            req,
            self.os_user_of(&req.session_token)?,
            sessions_base,
            // An automation's targets are sessions of this host: nothing to fan out for.
            None,
            local_instance_id_for_config(&self.config),
        )?;
        let outcome = match caller {
            None => not_an_orchestrator(&req.tool_name),
            Some(home) => {
                let call = HomeToolCall {
                    fs: &port.fs,
                    home: &home,
                    tool_name: &req.tool_name,
                    args_json: &req.args_json,
                };
                port.tools.project_home.execute(&port, call).await
            }
        };
        Ok(ExecuteToolResponse {
            result_json: outcome.result_json,
            is_error: outcome.is_error,
            error_message: outcome.error_message,
            job_id: outcome.job_id,
            job_running: outcome.job_running,
        })
    }
}

/// `req`'s calling session and its project, when its record names an orchestrator role; `None`
/// for any other role, which the tool answers itself. A record that cannot be read is refused:
/// the role cannot be known.
fn orchestrator_caller_of(
    fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
    sessions_base: &std::path::Path,
    req: &ExecuteToolRequest,
) -> Result<Option<HomeCaller>, Status> {
    let session_dir = unified_session_dir_path(sessions_base, &req.session_id);
    let metadata = tddy_changeset_api::api::session_metadata::read_session_metadata_on(
        fs.as_ref(),
        &session_dir,
    )
    .map_err(|e| {
        Status::permission_denied(format!(
            "tool {} is refused: cannot read session {}'s record ({e})",
            req.tool_name, req.session_id
        ))
    })?;
    if session_tool_role(&metadata) != SessionToolRole::ProjectHome {
        return Ok(None);
    }
    Ok(Some(HomeCaller {
        session_id: req.session_id.clone(),
        project_id: metadata.project_id,
    }))
}

/// A served refusal for a session that is not an orchestrator: `is_error` with the reason, here
/// and in the result's `"error"` key.
fn not_an_orchestrator(tool_name: &str) -> ToolOutcome {
    let message =
        format!("{tool_name}: only an orchestrator of the project manages its automations");
    ToolOutcome {
        result_json: serde_json::json!({ "error": message }).to_string(),
        is_error: true,
        error_message: message,
        job_id: String::new(),
        job_running: false,
    }
}

impl DaemonProjectHome {
    /// The scope every automation of `home`'s call is kept and read under: its project, as the
    /// caller's own record names it, and its OS user, as the caller's token maps to.
    fn automation_scope(&self, home: &HomeCaller) -> ProjectScope {
        ProjectScope {
            project_id: home.project_id.clone(),
            os_user: self.os_user.clone(),
        }
    }

    /// Refuse an action whose target session, or an event trigger whose watched session, is not
    /// one of `home`'s project on this host, naming it. The rule is checked here, against the
    /// session's own record, for the same reason the role is: what the call claims is not what is
    /// enforced.
    pub(super) fn refuse_sessions_outside_the_project(
        &self,
        home: &HomeCaller,
        action: &Action,
        trigger: Option<&Trigger>,
    ) -> Result<(), String> {
        self.refuse_a_session_outside_the_project(home, action.target_session_id(), "target")?;
        match trigger {
            Some(trigger) => self.refuse_event_sessions_outside_the_project(home, trigger),
            None => Ok(()),
        }
    }

    /// Refuse an event trigger that watches a session that is not one of `home`'s project.
    fn refuse_event_sessions_outside_the_project(
        &self,
        home: &HomeCaller,
        trigger: &Trigger,
    ) -> Result<(), String> {
        let Trigger::Event { session_ids, .. } = trigger else {
            return Ok(());
        };
        session_ids
            .iter()
            .try_for_each(|id| self.refuse_a_session_outside_the_project(home, id, "watched"))
    }

    fn refuse_a_session_outside_the_project(
        &self,
        home: &HomeCaller,
        session_id: &str,
        role: &str,
    ) -> Result<(), String> {
        let session_dir = tddy_changeset_format::session_lifecycle::unified_session_dir_path(
            &self.sessions_base,
            session_id,
        );
        let metadata = tddy_changeset_api::api::session_metadata::read_session_metadata_on(
            self.fs.as_ref(),
            &session_dir,
        )
        .map_err(|e| {
            format!("the {role} session {session_id} has no readable record on this host ({e})")
        })?;
        if metadata.project_id == home.project_id {
            Ok(())
        } else {
            Err(format!(
                "the {role} session {session_id} is a session of project {}, not of this automation's project",
                metadata.project_id
            ))
        }
    }
}
