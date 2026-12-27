//! The start request a project's main (project-home session) runs from: the New-session spec
//! `EnsureProjectHomeSession` carries, refused where main could not honour it, and with every field
//! that says where main runs overwritten by the daemon.
//!
//! Location (project, worktree, branch, managed mode, role) is the daemon's by definition of main,
//! so it is overwritten rather than refused. A placement and a role are refused: dropping them
//! silently would start something other than what the operator asked for.
//!
//! Feature doc: docs/ft/daemon/project-concept.md § Project-home session.

use tddy_coding_agent_specs::Capability;
use tddy_rpc::Status;
use tddy_service_interface::proto::session::StartSessionRequest;

use crate::spec_launch::HostCodingAgents;

/// Refuses a spec asking for what main cannot be given: a standing role (granted by the daemon,
/// never requested — see `LaunchSessions::start_session_core`) or a placement other than the home
/// worktree on this host (a sandboxed codebase, another codebase host, an SSH exec target, an agent clone or
/// a split agent).
pub(crate) fn refuse_what_main_cannot_honour(spec: &StartSessionRequest) -> Result<(), Status> {
    if !spec.session_role.trim().is_empty() {
        return Err(Status::permission_denied(format!(
            "a session's role is granted by the daemon, not requested: main's start spec may not \
             set session_role (got {:?})",
            spec.session_role
        )));
    }
    refuse_a_placement_off_the_home_worktree("main", spec)
}

/// Refuses a spec asking for what an orchestrator cannot be given: a jail (`sandbox` — a jailed
/// session gets none of the tool wiring an orchestrator's reach is made of, see
/// `docs/dev/todo/2026-10-24-sandboxed-main-needs-session-role.md`) or any placement main is
/// refused. Both are `INVALID_ARGUMENT` naming the field.
pub(crate) fn refuse_what_an_orchestrator_cannot_honour(
    spec: &StartSessionRequest,
) -> Result<(), Status> {
    if spec.sandbox {
        return Err(Status::invalid_argument(
            "an orchestrator runs on its project's home worktree on this host, unjailed: its \
             start spec may not set sandbox",
        ));
    }
    refuse_a_placement_off_the_home_worktree("an orchestrator", spec)
}

/// Refuses a placement other than the home worktree on this host (a sandboxed codebase, another
/// codebase host, an SSH exec target, an agent clone or a split agent) for `who`.
fn refuse_a_placement_off_the_home_worktree(
    who: &str,
    spec: &StartSessionRequest,
) -> Result<(), Status> {
    let placement = [
        (spec.sandboxed_codebase, "sandboxed_codebase"),
        (
            !spec.codebase_daemon_instance_id.trim().is_empty(),
            "codebase_daemon_instance_id",
        ),
        // An SSH exec target runs the agent on a host that does not hold the home worktree.
        (!spec.ssh_config_host.trim().is_empty(), "ssh_config_host"),
        // A session target runs the agent on a machine that does not hold the home worktree.
        (spec.target.is_some(), "target"),
        (spec.agent_clone.is_some(), "agent_clone"),
        (spec.split_agent.is_some(), "split_agent"),
    ];
    if let Some((_, field)) = placement.iter().find(|(set, _)| *set) {
        return Err(Status::invalid_argument(format!(
            "{who} runs on its project's home worktree on this host: its start spec may not set \
             {field}"
        )));
    }
    Ok(())
}

/// Refuses a start whose session type cannot be held read-only: one whose agent's spec does not
/// declare `project_home_main` (`#agent-tools 14/19` — it was the literal `claude-cli`). `req` is the
/// start after its harness profile was applied, so a profile cannot swap the type in after this
/// check. Cursor CLI has no tool allowlist to hold it to
/// (`docs/dev/todo/2026-08-13-cursor-cli-cannot-enforce-managed-codebase-mode.md`), and the other
/// CLI harnesses and tool sessions have no managed mode at all: none of them declares it.
pub(crate) fn refuse_a_type_main_cannot_run(
    agents: Option<&HostCodingAgents>,
    req: &StartSessionRequest,
) -> Result<(), Status> {
    let session_type = req.session_type.trim();
    let registry = agents.map(HostCodingAgents::agents);
    let runs_main = registry
        .and_then(|agents| agents.for_session_type(session_type))
        .is_some_and(|spec| spec.has(Capability::ProjectHomeMain));
    if runs_main {
        return Ok(());
    }
    let can_run_main: Vec<&str> = registry
        .map(|agents| {
            agents
                .all()
                .into_iter()
                .filter(|spec| spec.has(Capability::ProjectHomeMain))
                .filter_map(|spec| agents.session_type_of(&spec.id))
                .collect()
        })
        .unwrap_or_default();
    let named = if session_type.is_empty() {
        "session with no session_type".to_string()
    } else {
        format!("{session_type} session")
    };
    Err(Status::failed_precondition(format!(
        "a {named} cannot enforce managed-codebase mode, so main could not be kept read-only; \
         only {} can run main",
        can_run_main.join(", ")
    )))
}

/// `spec` placed as `project_id`'s `role` session (main's `project-home`, or `orchestrator`): managed, with that role, on
/// this host with no checkout of its own named yet — the start's provisioning cuts the session's
/// **own** home worktree, a detached checkout of the project at its trunk ref
/// (`cut_session_home_worktree`). Everything else the spec chose (model, account,
/// agent, permission mode, initial prompt, specialized agents, semantic index, …) is kept.
pub(crate) fn on_home_worktree(
    spec: StartSessionRequest,
    role: &str,
    project_id: &str,
) -> StartSessionRequest {
    StartSessionRequest {
        project_id: project_id.to_string(),
        repo_path: String::new(),
        managed_codebase: true,
        session_role: role.to_string(),
        daemon_instance_id: String::new(),
        branch_worktree_intent: String::new(),
        selected_branch_to_work_on: String::new(),
        new_branch_name: String::new(),
        selected_integration_base_ref: String::new(),
        create_remote_branch: false,
        on_branch_conflict: String::new(),
        work_queue_parent: String::new(),
        work_queue_parent_daemon_instance_id: String::new(),
        work_item_id: String::new(),
        ..spec
    }
}

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq;
    use tddy_rpc::Code;
    use tddy_service_interface::proto::session::{
        session_target, CoderTarget, SessionTarget, SshTarget,
    };

    use super::*;

    #[test]
    fn a_main_whose_start_spec_names_a_target_is_refused() {
        // Given a project-home start spec that names a session target
        let spec = StartSessionRequest {
            target: Some(SessionTarget {
                kind: Some(session_target::Kind::Ssh(SshTarget {
                    config_host: "buildbox".to_string(),
                })),
            }),
            ..Default::default()
        };

        // When it is refused what main cannot honour
        let refused =
            refuse_what_main_cannot_honour(&spec).map_err(|status| (status.code, status.message));

        // Then the refusal is an argument error naming the target field
        assert_eq!(
            refused,
            Err((
                Code::InvalidArgument,
                "main runs on its project's home worktree on this host: its start spec may not \
                 set target"
                    .to_string()
            ))
        );
    }

    #[test]
    fn a_main_whose_start_spec_names_a_coder_target_is_refused() {
        // Given a project-home start spec that names a Coder workspace as its target
        let spec = StartSessionRequest {
            target: Some(SessionTarget {
                kind: Some(session_target::Kind::Coder(CoderTarget {
                    account_id: "coder-3f1c9a52@coder.example.com".to_string(),
                    owner: "ada".to_string(),
                    workspace: "devbox".to_string(),
                    agent: String::new(),
                })),
            }),
            ..Default::default()
        };

        // When it is refused what main cannot honour
        let refused =
            refuse_what_main_cannot_honour(&spec).map_err(|status| (status.code, status.message));

        // Then the refusal is the same argument error an SSH target gets, naming the target field
        assert_eq!(
            refused,
            Err((
                Code::InvalidArgument,
                "main runs on its project's home worktree on this host: its start spec may not \
                 set target"
                    .to_string()
            ))
        );
    }
}
