//! A project's sessions on this host, as deleting the project needs them: the ordinary ones still
//! running, which refuse the delete, and the project-home ones, which the delete stops. Nothing
//! here removes a session's data.

use std::path::Path;

use tddy_changeset_format::session_lifecycle::unified_session_dir_path;
use tddy_changeset_format::session_metadata::PROJECT_HOME_ROLE;
use tddy_daemon_kernel_api::api::live_sessions::LiveSessions;
use tddy_rpc::Status;
use tddy_session_activity_api::api::session_records::{SessionEntry, SessionRecords};
use tddy_session_lifecycle::terminal_session_adapter::DaemonTerminalSessionStore;

/// This host's sessions of `project_id` whose agent may be running: held live, or held while
/// their location cannot be asked (`#live-truth` 3/5).
fn running_sessions(
    records: &dyn SessionRecords,
    sessions_base: &Path,
    project_id: &str,
    live: &LiveSessions,
) -> Result<Vec<SessionEntry>, Status> {
    Ok(records
        .sessions_in(sessions_base, live)
        .map_err(|e| Status::internal(format!("list sessions: {e}")))?
        .into_iter()
        .filter(|s| s.project_id == project_id && live.may_be_running(&s.session_id))
        .collect())
}

/// The project's running sessions that block a delete — every one but its project-home sessions —
/// each as `<id> (<name>) on <host>`, or just `<id> on <host>` when the session has no name.
pub(super) fn sessions_blocking_a_delete(
    records: &dyn SessionRecords,
    fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
    sessions_base: &Path,
    project_id: &str,
    host: &str,
    live: &LiveSessions,
) -> Result<Vec<String>, Status> {
    Ok(running_sessions(records, sessions_base, project_id, live)?
        .into_iter()
        .filter(|s| s.session_role != PROJECT_HOME_ROLE)
        .map(|s| {
            let dir = unified_session_dir_path(sessions_base, &s.session_id);
            match tddy_changeset_api::api::store::read_changeset_on(fs.as_ref(), &dir)
                .ok()
                .and_then(|c| c.name)
            {
                Some(name) => format!("{} ({name}) on {host}", s.session_id),
                None => format!("{} on {host}", s.session_id),
            }
        })
        .collect())
}

/// Stop the project's running project-home sessions as `terminate_session` tasks — the path the
/// project-home `TerminateSession` tool takes — keeping each session's record, worktree and
/// branch. Each session waits its own stop, and the stops run concurrently, so N frozen agents
/// cost one grace, not N (`#hard-stop` 1/5). Returns the ids it stopped; one whose process ended
/// meanwhile is skipped.
pub(super) async fn stop_project_home_sessions(
    records: &dyn SessionRecords,
    terminals: &DaemonTerminalSessionStore,
    sessions_base: &Path,
    project_id: &str,
    os_user: &str,
) -> Result<Vec<String>, Status> {
    use tddy_agent_launch::terminate_task::StopCause;
    use tddy_service_interface::proto::session::StopOutcome;
    let live = terminals.live_sessions().await;
    let mut stops = tokio::task::JoinSet::new();
    for session in running_sessions(records, sessions_base, project_id, &live)? {
        if session.session_role != PROJECT_HOME_ROLE {
            continue;
        }
        let dir = unified_session_dir_path(sessions_base, &session.session_id);
        let (store, user, id) = (
            terminals.clone(),
            os_user.to_string(),
            session.session_id.clone(),
        );
        stops.spawn(async move {
            let report = store
                .terminate_session_with_cause(&user, &dir, &id, StopCause::ProjectDelete)
                .await;
            (id, report)
        });
    }
    let mut stopped = Vec::new();
    while let Some(ended) = stops.join_next().await {
        let (session_id, report) =
            ended.map_err(|e| Status::internal(format!("a project stop did not finish: {e}")))?;
        match report {
            Ok(report) if report.outcome != StopOutcome::AlreadyGone => stopped.push(session_id),
            Ok(_) => {
                log::info!("stop_project_home_sessions: session {session_id} had already ended")
            }
            Err(status) => log::info!(
                "stop_project_home_sessions: session {session_id} not signalled: {}",
                status.message
            ),
        }
    }
    Ok(stopped)
}
