//! The smaller steps of a CLI harness start (split out of `opencode_cli_spawn.rs`): pointing a
//! target's hooks at its log, placing the slot files and the session pointer (shared with the
//! resume), the node launcher, and the start's answer.
//!
//! TODO(restructure-path-attr): moved here by hand, without running `tddy-tools restructure` on
//! this move — on the inference that the refusal it gave `remote_hook_follower.rs`'s split in this
//! crate (`#[path]` test modules, "plan is malformed") would hit it too. See
//! `docs/dev/todo/2026-11-21-restructure-ignores-path-attribute-modules.md`.

use std::sync::Arc;
use tddy_git_exec_contract::GitProgram;

use tddy_rpc::{Response, Status};
use tddy_service_interface::proto::session::StartSessionResponse;

use crate::cli_agent_steps::host_launch_slots::write_slot_files_on_target;
use crate::cli_agent_steps::host_launch_slots::write_slot_files_through_shell;
use crate::cli_session_pointer::{
    place_session_pointer, PlacedSessionPointer, PointerHost, PointerPlacement,
};
use crate::cursor_from_spec::node_launcher_of_on;

pub(super) fn log_hooks_on_the_target(
    target: &Option<tddy_core::SessionTarget>,
    worktree_path: &std::path::Path,
    wiring: &mut crate::cli_agent_steps::SessionWiring,
) {
    if target.is_some() {
        if let Some(hooks) = &mut wiring.hooks {
            hooks.point_at_the_target_log(worktree_path);
        }
    }
}

/// What removes a one-call launch's script-placed pointer when the agent exits: the session-home
/// path the script writes, with the shell that reaches it. `None` without a pointer or a target.
pub(super) fn script_placed_pointer(
    session_id: &str,
    has_pointer: bool,
    target_shell: Option<&Arc<dyn tddy_remote_shell::RemoteShell>>,
    target_tooling: Option<&crate::slot_files_over_shell::TargetSessionTooling>,
) -> Option<PlacedSessionPointer> {
    match (has_pointer, target_shell, target_tooling) {
        (true, Some(shell), Some(tooling)) => Some(PlacedSessionPointer {
            path: std::path::PathBuf::from(format!(
                "{}/.tddy/sessions/{}/session.json",
                tooling.home, session_id
            )),
            bin_dir: Some(std::path::PathBuf::from(format!(
                "{}/.tddy/sessions/{}/bin",
                tooling.home, session_id
            ))),
            host: PointerHost::Remote {
                shell: Arc::clone(shell),
            },
        }),
        _ => None,
    }
}

/// Write a launch's slot files and its session pointer — the session's directory on this host,
/// its `$HOME` session home on a target, the session user's own `~/.tddy/sessions/<id>` on this
/// host when the agent runs as another OS user — once the worktree is ready for the session's own
/// hooks file. Shared by the start and the resume.
#[allow(clippy::too_many_arguments)]
pub(super) async fn place_slot_files_and_pointer(
    git: &GitProgram,
    fs: &dyn tddy_fs_contract::Fs,
    spec: &tddy_coding_agent_specs::CodingAgentSpec,
    worktree_path: &std::path::Path,
    target_shell: &Option<Arc<dyn tddy_remote_shell::RemoteShell>>,
    session_pointer: Option<&tddy_core::session_pointer::SessionPointer>,
    placement: &PointerPlacement<'_>,
    remote_host: Option<&str>,
    slots: &mut tddy_coding_agent_specs::slots::RenderedSlots,
    as_user: Option<&dyn tddy_remote_shell::RemoteShell>,
    agent_home: &crate::agent_session_home::AgentSessionHome,
) -> Result<Option<PlacedSessionPointer>, Status> {
    let host = match target_shell {
        Some(shell) => PointerHost::Remote {
            shell: Arc::clone(shell),
        },
        None => match agent_home {
            crate::agent_session_home::AgentSessionHome::User(home) => {
                PointerHost::AsUser(home.clone())
            }
            crate::agent_session_home::AgentSessionHome::Daemon(_) => PointerHost::of(remote_host),
        },
    };
    crate::session_hooks_worktree::prepare_worktree_for_session_hooks(
        git,
        fs,
        spec,
        worktree_path,
        slots,
        &host,
        as_user,
    )
    .await?;
    match target_shell {
        Some(shell) => write_slot_files_through_shell(slots, shell.as_ref()).await?,
        None => write_slot_files_on_target(slots, remote_host, as_user).await?,
    }
    place_session_pointer(fs, session_pointer, placement, &host).await
}

pub(super) fn node_launcher_for(
    fs: &dyn tddy_fs_contract::Fs,
    agent: &crate::spec_launch::HostAgent,
    target_shell: &Option<Arc<dyn tddy_remote_shell::RemoteShell>>,
) -> Option<crate::cursor_from_spec::NodeLauncher> {
    match target_shell {
        Some(_) => None,
        None => node_launcher_of_on(fs, &agent.tool.binary),
    }
}

pub(super) fn report_the_started_session(
    kind: crate::harness_from_spec::CliSessionType,
    os_user: &str,
    session_id: &str,
    worktree_path: std::path::PathBuf,
    pid: u32,
) -> Result<Response<StartSessionResponse>, Status> {
    log::info!(
        target: "tddy_daemon::connection_service",
        "started {} session {session_id} pid={pid} worktree={} user={os_user}",
        kind.name,
        worktree_path.display()
    );

    Ok(Response::new(StartSessionResponse {
        session_id: session_id.to_string(),
        livekit_room: String::new(),
        livekit_url: String::new(),
        livekit_server_identity: String::new(),
        branch_conflict: None,
    }))
}
