//! Filesystem-safe deletion of session directories under a resolved sessions tree.
//!
//! The directory is removed after the caller has stopped the session's processes. The pid a
//! `.session.yaml` records is never signalled here: the OS may have reissued it, so a session's
//! processes are stopped through what holds them (its terminals and process tab).

use std::path::{Path, PathBuf};
use tddy_git_exec_contract::GitProgram;

use std::time::Duration;

use tddy_changeset_api::api::session_lifecycle::{
    unified_session_dir_path, validate_session_id_segment,
};
use tddy_changeset_api::api::session_metadata::read_session_metadata_on;
use tddy_projects_api::api::ProjectStore;
use tddy_rpc::Status;
use tddy_worktree_service_api::api::host_worktrees::HostWorktrees;
use tddy_worktree_service_rules::removal::no_worktree_operations;

use crate::session_reader::is_pid_alive;

mod worktree_cleanup;

/// Pure: does `worktree` sit under the daemon's managed worktree layout?
///
/// Every worktree the daemon creates for a claude-cli/cursor-cli session lives under a
/// `.worktrees` directory inside the project's main repo (see `tddy_git_api::api::worktree_dir`).
/// A session started against a client-supplied `repo_path` (an arbitrary local checkout) does not,
/// so this returns `false` for it — the signal used to keep the user's checkout from being removed
/// on session deletion.
pub fn is_daemon_managed_worktree(worktree: &Path) -> bool {
    worktree
        .components()
        .any(|c| c.as_os_str() == std::ffi::OsStr::new(".worktrees"))
}

/// Whether the session in `session_dir` records `worktree` as the worktree the daemon cut for it —
/// the signal that its removal (a close's, or a delete's) removes something this session owns.
///
/// The changeset gains `worktree` only when the daemon cut a worktree for the session; a session
/// started against a client-supplied `repo_path` — an arbitrary checkout, or another session's or
/// a project's home worktree, which a path that happens to sit under `.worktrees` also is —
/// records none. A changeset that cannot be read records nothing either: nothing is removed on a
/// record this decision cannot read.
pub fn records_its_own_worktree(
    fs: &dyn tddy_fs_contract::Fs,
    session_dir: &Path,
    worktree: &Path,
) -> bool {
    tddy_changeset_api::api::store::read_changeset_on(fs, session_dir)
        .ok()
        .and_then(|changeset| changeset.worktree)
        .is_some_and(|recorded| Path::new(&recorded) == worktree)
}

/// Whether a session of this type owns the worktree its `.session.yaml` records, and therefore
/// whether `DeleteSession` should remove it.
///
/// An agent session (a session type a coding agent declares) and a no-agent (`workspace`) session each get a worktree cut for them alone —
/// a workspace session *is* its worktree and nothing else, so leaving it behind leaks the only
/// thing the session was for (see `docs/ft/daemon/remote-managed-worktree.md` § Teardown). A
/// `tool` (tddy-coder) session records the project's shared checkout instead, and an empty type is a
/// legacy file predating `session_type`; removing either would delete a tree other sessions depend
/// on.
///
/// An agent that declares `keep_worktree_on_delete` (Cursor, which predates this rule: including
/// it would change behaviour for sessions that already exist, so it is tracked in
/// `docs/dev/TODO.md` rather than fixed in passing) leaves its worktree on disk.
pub fn worktree_removal_applies_to(
    agents: Option<&dyn tddy_coding_agent_specs_api::api::CodingAgents>,
    session_type: &str,
) -> bool {
    if tddy_workflow::is_no_agent_session_type(session_type) {
        return true;
    }
    agents
        .and_then(|agents| agents.for_session_type(session_type))
        .is_some_and(|spec| {
            !spec.has(tddy_coding_agent_specs_api::api::Capability::KeepWorktreeOnDelete)
        })
}

/// After SIGKILL the child may be a zombie until its parent reaps it; `kill(pid, 0)` still succeeds.
#[cfg(all(unix, target_os = "linux"))]
fn pid_is_zombie(fs: &dyn tddy_fs_contract::Fs, pid: u32) -> bool {
    // `/proc` is the host's process table, not session disk: read through the port on the real
    // disk, as the `std::fs` call it replaces did.
    let path = format!("/proc/{pid}/stat");
    let Ok(contents) = fs.read_to_string(std::path::Path::new(&path)) else {
        return true;
    };
    let Some(rparen) = contents.find(')') else {
        return false;
    };
    let rest = contents[rparen + 1..].trim_start();
    rest.starts_with('Z')
}

#[cfg(all(unix, not(target_os = "linux")))]
fn pid_is_zombie(_fs: &dyn tddy_fs_contract::Fs, _pid: u32) -> bool {
    false
}

#[cfg(unix)]
fn pid_stopped_or_zombie(fs: &dyn tddy_fs_contract::Fs, pid: u32) -> bool {
    !is_pid_alive(pid) || pid_is_zombie(fs, pid)
}

/// Validates `session_id` for use as a single path segment under the sessions base.
#[inline]
pub fn validate_session_id_for_delete(session_id: &str) -> Result<(), Status> {
    validate_session_id_segment(session_id).map_err(|e| {
        log::debug!("validate_session_id_for_delete: {:?}", e);
        Status::invalid_argument(e.message())
    })
}

/// Resolves `{sessions_base}/sessions/{session_id}/` after validating the id (directory may not exist yet).
pub fn resolve_session_directory_for_delete(
    sessions_base: &Path,
    session_id: &str,
) -> Result<PathBuf, Status> {
    validate_session_id_for_delete(session_id)?;
    let joined = unified_session_dir_path(sessions_base, session_id.trim());
    log::debug!(
        "resolve_session_directory_for_delete: resolved {:?}",
        joined
    );
    Ok(joined)
}

// The pid signal lives in the crate's interface (`api::process_probe`); re-exported here at the
// deletion path's old spelling.
pub use tddy_session_activity_api::api::process_probe::signal_pid;

/// Kill the workspace jail runner recorded under `<session_dir>/sandbox/runner.pid`.
///
/// Best-effort: a missing file, an invalid pid, or a process already gone must not fail the delete.
#[cfg(unix)]
fn teardown_workspace_sandbox(
    fs: &dyn tddy_fs_contract::Fs,
    session_dir: &Path,
    metadata: &tddy_changeset_api::api::session_metadata::SessionMetadata,
) {
    if metadata.sandbox != Some(true) {
        return;
    }
    let pid_path = session_dir
        .join("sandbox")
        .join(tddy_daemon_sandbox_api::api::RUNNER_PID_FILE);
    let Ok(contents) = fs.read_to_string(&pid_path) else {
        return;
    };
    let Ok(pid) = contents.trim().parse::<u32>() else {
        log::warn!(
            "teardown_workspace_sandbox: invalid pid in {:?}: {:?}",
            pid_path,
            contents
        );
        return;
    };
    log::debug!(
        "teardown_workspace_sandbox: terminating jail runner pid={} from {:?}",
        pid,
        pid_path
    );
    if let Err(e) = terminate_session_process(fs, pid) {
        log::warn!(
            "teardown_workspace_sandbox: failed to terminate jail runner pid={}: {}",
            pid,
            e
        );
    }
    // The jail runner this daemon recorded was spawned by a *previous* daemon process; after a
    // restart it is not our child, so `waitpid` returns `ECHILD` and this is a no-op. In a
    // single-process test the host that spawned the runner is also the one running the delete, so
    // the dead child is left as a zombie that `kill(pid, 0)` still reports as alive — reap it so
    // the post-delete liveness check sees `ESRCH` rather than a zombie.
    reap_child_if_ours(pid as i32);
}

#[cfg(not(unix))]
fn teardown_workspace_sandbox(
    _fs: &dyn tddy_fs_contract::Fs,
    _session_dir: &Path,
    _metadata: &tddy_changeset_api::api::session_metadata::SessionMetadata,
) {
}

/// Reap `pid` when this process is its parent. A reparented orphan returns immediately with `ECHILD`.
#[cfg(unix)]
fn reap_child_if_ours(pid: i32) {
    let mut status: i32 = 0;
    let deadline = std::time::Instant::now() + Duration::from_secs(3);
    loop {
        let ret = unsafe { libc::waitpid(pid, &mut status, libc::WNOHANG) };
        if ret == pid {
            return;
        }
        if ret == 0 {
            if std::time::Instant::now() >= deadline {
                return;
            }
            std::thread::sleep(Duration::from_millis(50));
            continue;
        }
        let err = std::io::Error::last_os_error();
        if err.raw_os_error() == Some(libc::ECHILD) {
            return;
        }
        log::warn!("reap_child_if_ours: waitpid({pid}): {err}");
        return;
    }
}

/// SIGTERM, wait, then SIGKILL if the PID from session metadata is still alive.
#[cfg(unix)]
fn terminate_session_process(fs: &dyn tddy_fs_contract::Fs, pid: u32) -> Result<(), Status> {
    if pid_stopped_or_zombie(fs, pid) {
        return Ok(());
    }
    let pid_i = pid as i32;
    signal_pid(pid_i, libc::SIGTERM)?;
    if wait_until_pid_stopped(fs, pid, Duration::from_secs(5), Duration::from_millis(100)) {
        return Ok(());
    }
    signal_pid(pid_i, libc::SIGKILL)?;
    // SIGKILL cannot be blocked or ignored; the process is dead. On some platforms (macOS) the
    // zombie remains visible to kill(pid,0) until the parent calls waitpid, so we do a brief
    // best-effort wait but do not return an error — the process has no running threads.
    let _ = wait_until_pid_stopped(fs, pid, Duration::from_secs(3), Duration::from_millis(100));
    Ok(())
}

#[cfg(unix)]
fn wait_until_pid_stopped(
    fs: &dyn tddy_fs_contract::Fs,
    pid: u32,
    total: Duration,
    step: Duration,
) -> bool {
    let mut waited = Duration::ZERO;
    loop {
        if pid_stopped_or_zombie(fs, pid) {
            return true;
        }
        if waited >= total {
            return pid_stopped_or_zombie(fs, pid);
        }
        std::thread::sleep(step);
        waited += step;
    }
}

/// Stop hosting the LiveKit room a session opened for its worktree, if it opened one.
///
/// Call this **before** [`delete_session_directory_on`]: it stops the room's poll loop from starting
/// another measurement, so the checkout is not being polled every couple of seconds while it is
/// removed. It does not promise the directory is untouched the instant this returns — a `git` the
/// loop had already started keeps running until it exits or its own budget kills it
/// ([`crate::session_room`]). What it does guarantee is that the loop stops, rather than warning
/// about a missing directory at the poll rate for the life of the daemon.
///
/// A session that is not hosting a room has nothing registered under its id and this does nothing —
/// which is the ordinary case, not the exception: a room is opened when something first connects to
/// the session over LiveKit (`SessionRoomRegistry::ensure_open`), so a
/// session nobody connected to, and every session on a daemon with no LiveKit credentials, has
/// none.
pub fn close_session_room(rooms: &dyn tddy_daemon_extensions::SessionRooms, session_id: &str) {
    rooms.close(session_id.trim());
}

/// The worktree a delete of this session removes: its `repo_path`, when its kind owns one and its
/// changeset records it as the worktree the daemon cut for it. A client-supplied `repo_path`
/// records none, and wiping one would destroy a checkout the session never owned
/// ([`records_its_own_worktree`]).
fn removable_worktree(
    fs: &dyn tddy_fs_contract::Fs,
    session_dir: &Path,
    metadata: &tddy_changeset_api::api::session_metadata::SessionMetadata,
    agents: Option<&dyn tddy_coding_agent_specs_api::api::CodingAgents>,
) -> Option<String> {
    if !worktree_removal_applies_to(agents, metadata.session_type.as_deref().unwrap_or_default()) {
        return None;
    }
    metadata
        .repo_path
        .clone()
        .filter(|worktree| records_its_own_worktree(fs, session_dir, Path::new(worktree)))
}

/// [`removable_worktree`] of the session recorded in `session_dir`; `None` when it has no readable
/// record.
pub fn own_worktree_of(
    fs: &dyn tddy_fs_contract::Fs,
    session_dir: &Path,
    agents: Option<&dyn tddy_coding_agent_specs_api::api::CodingAgents>,
) -> Option<String> {
    let metadata = read_session_metadata_on(fs, session_dir).ok()?;
    removable_worktree(fs, session_dir, &metadata, agents)
}

/// Deletes a session directory. It signals no process: the caller stops the session's processes first.
///
/// `projects_dir` is optional but recommended for sessions that own a worktree
/// ([`worktree_removal_applies_to`]): when provided, the linked git worktree is removed via
/// `git worktree remove` (git-aware). When absent, the directory is removed with
/// `std::fs::remove_dir_all` (leaving a dangling git worktree registration). `agents` says which
/// agent sessions own a worktree; `None` for a caller with no registry, whose agent sessions are then
/// treated as owning none. `worktrees` removes the worktree: a session that records one of its own
/// is refused without it, before anything is removed.
pub fn delete_session_directory_on(
    git: &GitProgram,
    fs: &dyn tddy_fs_contract::Fs,
    sessions_base: &Path,
    session_id: &str,
    projects: Option<(&dyn ProjectStore, &Path)>,
    agents: Option<&dyn tddy_coding_agent_specs_api::api::CodingAgents>,
    worktrees: Option<&dyn HostWorktrees>,
) -> Result<(), Status> {
    let session_id = session_id.trim();
    let session_dir = resolve_session_directory_for_delete(sessions_base, session_id)?;
    log::debug!(
        "delete_session_directory: session_dir={:?} session_id={} sessions_base={:?}",
        session_dir,
        session_id,
        sessions_base
    );

    // `metadata_follow`, as before: `is_dir` follows a link.
    if !matches!(fs.metadata_follow(&session_dir), Ok(m) if m.kind == tddy_fs_contract::FsKind::Dir)
    {
        log::info!(
            "delete_session_directory: no session directory on this daemon (session_id={}); refusing as wrong routing / ownership",
            session_id
        );
        return Err(Status::failed_precondition(
            "session is not present on this daemon; use the daemon that owns it (check routing / host)",
        ));
    }

    let metadata = match read_session_metadata_on(fs, &session_dir) {
        Ok(m) => Some(m),
        Err(e) => {
            log::warn!(
                "delete_session_directory: no readable .session.yaml in {:?}: {} — removing directory without PID termination",
                session_dir,
                e
            );
            None
        }
    };

    // Extract the session-owned worktree path before the cfg blocks consume or shadow `metadata`.
    let session_worktree = metadata
        .as_ref()
        .and_then(|m| removable_worktree(fs, &session_dir, m, agents));

    // For session types that own their worktree, remove the linked git worktree.
    let owned = match (session_worktree.as_deref(), worktrees) {
        (None, _) => None,
        (Some(_), Some(worktrees)) => Some(worktrees),
        (Some(worktree), None) => {
            return Err(no_worktree_operations(&format!(
                "the delete of session {session_id}, whose worktree {worktree} would be left behind,"
            )));
        }
    };
    if let Some(worktrees) = owned {
        worktree_cleanup::remove_session_worktree(
            git,
            fs,
            worktrees,
            projects,
            session_id,
            &metadata,
            &session_worktree,
        );
    }

    if let Some(ref m) = metadata {
        teardown_workspace_sandbox(fs, &session_dir, m);
    }

    fs.remove_dir_all(&session_dir).map_err(|e| {
        log::error!(
            "delete_session_directory: remove_dir_all failed for session_id={}: {}",
            session_id,
            e
        );
        Status::internal("failed to remove session directory")
    })?;
    log::info!(
        "delete_session_directory: removed session directory for {}",
        session_id
    );

    if let Some(worktree) = session_worktree
        .as_deref()
        .map(PathBuf::from)
        .filter(|w| w.starts_with(&session_dir) && !fs.exists(w))
    {
        worktree_cleanup::prune_worktree_registration(
            git,
            projects,
            metadata.as_ref(),
            &worktree,
            session_id,
        );
    }
    Ok(())
}

/// Remove only the daemon-owned session directory (and tear down any workspace sandbox state
/// recorded in it) without running in-process git or `remove_dir_all` on the user's worktree.
/// Used by supervised callers that have already removed the user's worktree through `OsUserShell`.
pub fn delete_session_directory_keeping_worktree(
    fs: &dyn tddy_fs_contract::Fs,
    sessions_base: &Path,
    session_id: &str,
) -> Result<(), Status> {
    let session_id = session_id.trim();
    let session_dir = resolve_session_directory_for_delete(sessions_base, session_id)?;
    if !matches!(fs.metadata_follow(&session_dir), Ok(m) if m.kind == tddy_fs_contract::FsKind::Dir)
    {
        return Err(Status::failed_precondition(
            "session is not present on this daemon; use the daemon that owns it (check routing / host)",
        ));
    }
    if let Ok(m) = read_session_metadata_on(fs, &session_dir) {
        teardown_workspace_sandbox(fs, &session_dir, &m);
    }
    fs.remove_dir_all(&session_dir).map_err(|e| {
        log::error!(
            "delete_session_directory: remove_dir_all failed for session_id={}: {}",
            session_id,
            e
        );
        Status::internal("failed to remove session directory")
    })?;
    log::info!(
        "delete_session_directory: removed session directory for {}",
        session_id
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tddy_changeset_api::api::session_lifecycle::unified_session_dir_path;
    use tddy_changeset_api::api::session_metadata::SessionMetadata;

    fn write_dead_pid_session(dir: &Path, sid: &str, pid: u32) {
        let metadata = SessionMetadata {
            owner_subject: None,
            display_name: None,
            effort: None,
            session_id: sid.to_string(),
            project_id: "proj-u".to_string(),
            created_at: "2026-03-21T10:00:00Z".to_string(),
            updated_at: "2026-03-21T10:00:00Z".to_string(),
            status: "exited".to_string(),
            repo_path: Some("/tmp".to_string()),
            pid: Some(pid),
            tool: None,
            livekit_room: None,
            pending_elicitation: false,
            previous_session_id: None,
            session_type: None,
            model: None,
            cursor_chat_id: None,
            harness_resume_token: None,
            activity_status: None,
            hook_token: None,
            sandbox: None,
            agent: None,
            recipe: None,
            agents: Vec::new(),
            agents_rev: 0,
            legacy_specialized_agents: Vec::new(),
            codebase_daemon_instance_id: None,
            codebase_session_id: None,
            agent_daemon_instance_id: None,
            agent_session_id: None,
            ssh_config_host: None,
            target: None,
            managed_codebase: false,
            session_role: None,
            tmux_session: None,
            orchestration_mark: None,
            agent_conversations: Vec::new(),
        };
        tddy_changeset_api::api::session_metadata::write_session_metadata_on(
            &tddy_fs_testing::DiskFs,
            dir,
            &metadata,
        )
        .unwrap();
    }

    /// Lower-level: non-empty session ids should be accepted once validation exists.
    #[test]
    fn validate_accepts_typical_session_id() {
        let r = validate_session_id_for_delete("inactive-delete-me");
        assert!(r.is_ok(), "expected valid session id to pass validation");
    }

    /// Lower-level: resolution should yield a directory under the base for safe ids.
    #[test]
    fn resolve_returns_directory_under_sessions_base() {
        let base = Path::new("/tmp/tddy-sessions-test");
        let r = resolve_session_directory_for_delete(base, "abc-def-123");
        assert!(r.is_ok(), "expected resolved path under base");
        assert_eq!(r.unwrap(), unified_session_dir_path(base, "abc-def-123"));
    }

    /// Lower-level: delete succeeds when `.session.yaml` is missing (orphan dir).
    #[test]
    fn delete_removes_directory_without_session_metadata() {
        let temp = tempfile::tempdir().unwrap();
        let base = temp.path().join("tddy-home");
        let sid = "unit-no-yaml-sid";
        let dir = unified_session_dir_path(&base, sid);
        std::fs::create_dir_all(dir.join("logs")).unwrap();

        let r = delete_session_directory_on(
            &tddy_workspace_bins::git_stub::git_program(),
            &tddy_fs_testing::DiskFs,
            &base,
            sid,
            None,
            None,
            None,
        );
        assert!(r.is_ok(), "expected delete to succeed without metadata");
        assert!(!dir.exists(), "directory should be removed");
    }

    /// Lower-level: full delete succeeds for an inactive fixture directory.
    #[test]
    fn delete_inactive_removes_session_directory() {
        let mut child = std::process::Command::new("true").spawn().unwrap();
        let pid = child.id();
        let _ = child.wait();

        let temp = tempfile::tempdir().unwrap();
        let base = temp.path().join("tddy-home");
        let sid = "unit-inactive-sid";
        let dir = unified_session_dir_path(&base, sid);
        std::fs::create_dir_all(&dir).unwrap();
        write_dead_pid_session(&dir, sid, pid);

        let r = delete_session_directory_on(
            &tddy_workspace_bins::git_stub::git_program(),
            &tddy_fs_testing::DiskFs,
            &base,
            sid,
            None,
            None,
            None,
        );
        assert!(r.is_ok(), "expected delete to succeed for inactive session");
        assert!(!dir.exists(), "directory should be removed");
    }

    #[test]
    fn validate_rejects_dot_dot() {
        let e = validate_session_id_for_delete("..").unwrap_err();
        assert_eq!(e.code, tddy_rpc::Code::InvalidArgument);
    }

    #[test]
    fn validate_rejects_slash_in_session_id() {
        let e = validate_session_id_for_delete("evil/id").unwrap_err();
        assert_eq!(e.code, tddy_rpc::Code::InvalidArgument);
    }

    /// Delete for a session id not present on this daemon’s tree signals wrong-daemon / routing (failed_precondition).
    #[test]
    fn delete_missing_session_uses_failed_precondition_for_cross_daemon_routing() {
        let temp = tempfile::tempdir().unwrap();
        let base = temp.path().join("sessions_this_daemon");
        std::fs::create_dir_all(&base).unwrap();
        let err = delete_session_directory_on(
            &tddy_workspace_bins::git_stub::git_program(),
            &tddy_fs_testing::DiskFs,
            &base,
            "session-owned-on-another-daemon",
            None,
            None,
            None,
        )
        .unwrap_err();
        assert_eq!(err.code, tddy_rpc::Code::FailedPrecondition);
    }

    #[test]
    fn daemon_managed_worktree_recognised_by_dot_worktrees_layout() {
        // Given — a worktree created under a project's `.worktrees` dir
        let worktree = Path::new("/home/dev/my-repo/.worktrees/claude-cli-abc123");

        // When / Then
        assert!(is_daemon_managed_worktree(worktree));
    }

    #[test]
    fn client_supplied_checkout_is_not_treated_as_daemon_managed() {
        // Given — an arbitrary local checkout passed via `repo_path`
        let checkout = Path::new("/home/dev/some-project");

        // When / Then
        assert!(!is_daemon_managed_worktree(checkout));
    }

    #[test]
    fn a_worktree_the_changeset_records_is_the_sessions_own() {
        // Given a session whose changeset records the worktree the daemon cut for it
        let temp = tempfile::tempdir().unwrap();
        let dir = unified_session_dir_path(temp.path(), "cut-for-me");
        std::fs::create_dir_all(&dir).unwrap();
        tddy_changeset_api::api::store::write_changeset_on(
            &tddy_fs_testing::DiskFs,
            &dir,
            &tddy_changeset_api::api::changeset::Changeset {
                worktree: Some("/repo/.worktrees/claude-cli-cut-for-me".to_string()),
                ..tddy_changeset_api::api::changeset::Changeset::default()
            },
        )
        .unwrap();

        // When the recorded path is asked about
        // Then it is the session's own
        assert!(records_its_own_worktree(
            &tddy_fs_testing::DiskFs,
            &dir,
            Path::new("/repo/.worktrees/claude-cli-cut-for-me")
        ));
    }

    #[test]
    fn a_client_supplied_repo_path_records_no_worktree_of_its_own() {
        // Given a session started against a client-supplied checkout that happens to sit under
        // `.worktrees` — another session's worktree, or a project's home — so its changeset
        // records no worktree at all
        let temp = tempfile::tempdir().unwrap();
        let dir = unified_session_dir_path(temp.path(), "client-supplied");
        std::fs::create_dir_all(&dir).unwrap();
        tddy_changeset_api::api::store::write_changeset_on(
            &tddy_fs_testing::DiskFs,
            &dir,
            &tddy_changeset_api::api::changeset::Changeset::default(),
        )
        .unwrap();

        // When the checkout it was handed is asked about
        // Then it is nobody's to remove
        assert!(!records_its_own_worktree(
            &tddy_fs_testing::DiskFs,
            &dir,
            Path::new("/repo/.worktrees/<project>/home")
        ));
    }

    #[test]
    fn a_changeset_that_names_another_worktree_records_none_for_this_path() {
        // Given a session whose changeset names one worktree
        let temp = tempfile::tempdir().unwrap();
        let dir = unified_session_dir_path(temp.path(), "one-worktree");
        std::fs::create_dir_all(&dir).unwrap();
        tddy_changeset_api::api::store::write_changeset_on(
            &tddy_fs_testing::DiskFs,
            &dir,
            &tddy_changeset_api::api::changeset::Changeset {
                worktree: Some("/repo/.worktrees/claude-cli-one-worktree".to_string()),
                ..tddy_changeset_api::api::changeset::Changeset::default()
            },
        )
        .unwrap();

        // When another path is asked about
        // Then it is not the session's own
        assert!(!records_its_own_worktree(
            &tddy_fs_testing::DiskFs,
            &dir,
            Path::new("/repo/.worktrees/claude-cli-something-else")
        ));
    }

    /// A `repo_path` session records the user's checkout as its worktree. Deleting the session must
    /// terminate/clean the session dir but never remove that external checkout.
    #[test]
    #[cfg(unix)]
    fn terminate_session_process_kills_a_running_child() {
        use std::process::Command;

        let mut child = Command::new("sleep").arg("120").spawn().unwrap();
        let pid = child.id();
        terminate_session_process(&tddy_fs_testing::DiskFs, pid).expect("terminate should succeed");
        // `terminate_session_process` signals the child but does not reap it; the caller owns the
        // `Child` handle and reaps. A killed-but-unreaped child is a zombie that `kill(pid, 0)`
        // still reports as alive, so reap through the handle before asserting liveness.
        child.wait().expect("child should have been signalled");
        let ret = unsafe { libc::kill(pid as i32, 0) };
        assert_ne!(ret, 0, "child should no longer respond to kill(pid, 0)");
    }

    #[test]
    #[cfg(unix)]
    fn delete_kills_workspace_jail_runner_recorded_in_runner_pid() {
        use std::process::Command;

        let temp = tempfile::tempdir().unwrap();
        let base = temp.path();
        let sid = "sandbox-runner-sid";
        let dir = unified_session_dir_path(base, sid);
        let sandbox_dir = dir.join("sandbox");
        std::fs::create_dir_all(&sandbox_dir).unwrap();

        let child = Command::new("sleep").arg("120").spawn().unwrap();
        let pid = child.id();
        std::fs::write(
            sandbox_dir.join(tddy_daemon_sandbox_api::api::RUNNER_PID_FILE),
            pid.to_string(),
        )
        .unwrap();

        let metadata = SessionMetadata {
            owner_subject: None,
            display_name: None,
            effort: None,
            session_id: sid.to_string(),
            project_id: "proj-u".to_string(),
            created_at: "2026-03-21T10:00:00Z".to_string(),
            updated_at: "2026-03-21T10:00:00Z".to_string(),
            status: "active".to_string(),
            repo_path: None,
            pid: None,
            tool: None,
            livekit_room: None,
            pending_elicitation: false,
            previous_session_id: None,
            session_type: Some("workspace".to_string()),
            model: None,
            cursor_chat_id: None,
            harness_resume_token: None,
            activity_status: None,
            hook_token: None,
            sandbox: Some(true),
            agent: None,
            recipe: None,
            agents: Vec::new(),
            agents_rev: 0,
            legacy_specialized_agents: Vec::new(),
            codebase_daemon_instance_id: None,
            codebase_session_id: None,
            agent_daemon_instance_id: None,
            agent_session_id: None,
            ssh_config_host: None,
            target: None,
            managed_codebase: false,
            session_role: None,
            tmux_session: None,
            orchestration_mark: None,
            agent_conversations: Vec::new(),
        };
        tddy_changeset_api::api::session_metadata::write_session_metadata_on(
            &tddy_fs_testing::DiskFs,
            &dir,
            &metadata,
        )
        .unwrap();

        let r = delete_session_directory_on(
            &tddy_workspace_bins::git_stub::git_program(),
            &tddy_fs_testing::DiskFs,
            base,
            sid,
            None,
            None,
            None,
        );
        assert!(r.is_ok(), "delete should succeed: {r:?}");
        assert!(!dir.exists(), "session directory should be removed");

        let ret = unsafe { libc::kill(pid as i32, 0) };
        assert_ne!(ret, 0, "jail runner should be terminated");
        assert_eq!(
            std::io::Error::last_os_error().raw_os_error(),
            Some(libc::ESRCH)
        );
        std::mem::forget(child);
    }

    #[test]
    fn delete_preserves_a_client_supplied_repo_path_checkout() {
        // Given — an external checkout with a file the user would lose if it were wiped
        let temp = tempfile::tempdir().unwrap();
        let checkout = temp.path().join("external-checkout");
        std::fs::create_dir_all(&checkout).unwrap();
        std::fs::write(checkout.join("keep-me.txt"), b"important").unwrap();

        // And — a claude-cli session whose worktree IS that checkout
        let base = temp.path().join("tddy-home");
        let sid = "unit-repo-path-sid";
        let dir = unified_session_dir_path(&base, sid);
        std::fs::create_dir_all(&dir).unwrap();
        let metadata = SessionMetadata {
            owner_subject: None,
            display_name: None,
            effort: None,
            session_id: sid.to_string(),
            project_id: String::new(),
            created_at: "2026-07-11T10:00:00Z".to_string(),
            updated_at: "2026-07-11T10:00:00Z".to_string(),
            status: "exited".to_string(),
            repo_path: Some(checkout.to_string_lossy().to_string()),
            pid: None,
            tool: None,
            livekit_room: None,
            pending_elicitation: false,
            previous_session_id: None,
            session_type: Some("claude-cli".to_string()),
            model: Some("claude-opus-4-8".to_string()),
            cursor_chat_id: None,
            harness_resume_token: None,
            activity_status: None,
            hook_token: None,
            sandbox: Some(true),
            agent: None,
            recipe: None,
            agents: Vec::new(),
            agents_rev: 0,
            legacy_specialized_agents: Vec::new(),
            codebase_daemon_instance_id: None,
            codebase_session_id: None,
            agent_daemon_instance_id: None,
            agent_session_id: None,
            ssh_config_host: None,
            target: None,
            managed_codebase: false,
            session_role: None,
            tmux_session: None,
            orchestration_mark: None,
            agent_conversations: Vec::new(),
        };
        tddy_changeset_api::api::session_metadata::write_session_metadata_on(
            &tddy_fs_testing::DiskFs,
            &dir,
            &metadata,
        )
        .unwrap();

        // When — the session is deleted with no projects dir (external checkout, no project)
        let r = delete_session_directory_on(
            &tddy_workspace_bins::git_stub::git_program(),
            &tddy_fs_testing::DiskFs,
            &base,
            sid,
            None,
            None,
            None,
        );

        // Then — the session dir is gone but the user's checkout is left intact
        assert!(r.is_ok(), "expected delete to succeed");
        assert!(!dir.exists(), "session directory should be removed");
        assert!(checkout.is_dir(), "external checkout must not be removed");
        assert!(
            checkout.join("keep-me.txt").exists(),
            "files in the external checkout must be preserved"
        );
    }

    #[test]
    fn delete_of_a_session_with_its_own_worktree_is_refused_without_worktree_operations() {
        // Given a workspace session whose changeset records the worktree the daemon cut for it
        let temp = tempfile::tempdir().unwrap();
        let worktree = temp.path().join("repo/.worktrees/workspace-unit");
        std::fs::create_dir_all(&worktree).unwrap();
        let base = temp.path().join("tddy-home");
        let sid = "unit-own-worktree-sid";
        let dir = unified_session_dir_path(&base, sid);
        std::fs::create_dir_all(&dir).unwrap();
        write_dead_pid_session(&dir, sid, 1);
        let mut metadata = tddy_changeset_api::api::session_metadata::read_session_metadata_on(
            &tddy_fs_testing::DiskFs,
            &dir,
        )
        .unwrap();
        metadata.repo_path = Some(worktree.to_string_lossy().to_string());
        metadata.pid = None;
        metadata.session_type = Some("workspace".to_string());
        tddy_changeset_api::api::session_metadata::write_session_metadata_on(
            &tddy_fs_testing::DiskFs,
            &dir,
            &metadata,
        )
        .unwrap();
        tddy_changeset_api::api::store::write_changeset_on(
            &tddy_fs_testing::DiskFs,
            &dir,
            &tddy_changeset_api::api::changeset::Changeset {
                worktree: Some(worktree.to_string_lossy().to_string()),
                ..tddy_changeset_api::api::changeset::Changeset::default()
            },
        )
        .unwrap();

        // When it is deleted by a caller given no worktree operations
        let refusal = delete_session_directory_on(
            &tddy_workspace_bins::git_stub::git_program(),
            &tddy_fs_testing::DiskFs,
            &base,
            sid,
            None,
            None,
            None,
        )
        .unwrap_err();

        // Then the delete is refused by name and nothing was removed
        assert_eq!(refusal.code, tddy_rpc::Code::FailedPrecondition);
        assert!(refusal.message.contains("no worktree operations"));
        assert!(dir.is_dir(), "the session directory must be left");
        assert!(worktree.is_dir(), "the worktree must be left");
    }

    #[test]
    fn remove_managed_worktree_dir_reports_permission_denied_instead_of_claiming_removal() {
        // Given a filesystem whose remove_dir_all fails with PermissionDenied (the daemon user
        // cannot delete a directory inside another user's home)
        #[derive(Debug)]
        struct PermissionDeniedFs;

        fn denied<T>() -> std::io::Result<T> {
            Err(std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                "permission denied",
            ))
        }

        impl tddy_fs_testing::Fs for PermissionDeniedFs {
            fn read(&self, _: &Path) -> std::io::Result<Vec<u8>> {
                denied()
            }
            fn read_to_string(&self, _: &Path) -> std::io::Result<String> {
                denied()
            }
            fn write(&self, _: &Path, _: &[u8]) -> std::io::Result<()> {
                denied()
            }
            fn create_new(&self, _: &Path, _: &[u8]) -> std::io::Result<()> {
                denied()
            }
            fn create_new_with_mode(&self, _: &Path, _: &[u8], _: u32) -> std::io::Result<()> {
                denied()
            }
            fn append(&self, _: &Path, _: &[u8]) -> std::io::Result<()> {
                denied()
            }
            fn write_atomic(&self, _: &Path, _: &[u8], _: Option<u32>) -> std::io::Result<()> {
                denied()
            }
            fn create_dir_all_with_mode(&self, _: &Path, _: u32) -> std::io::Result<()> {
                denied()
            }
            fn create_dir_all(&self, _: &Path) -> std::io::Result<()> {
                denied()
            }
            fn hard_link(&self, _: &Path, _: &Path) -> std::io::Result<()> {
                denied()
            }
            fn copy(&self, _: &Path, _: &Path) -> std::io::Result<()> {
                denied()
            }
            fn remove_file(&self, _: &Path) -> std::io::Result<()> {
                denied()
            }
            fn remove_dir(&self, _: &Path) -> std::io::Result<()> {
                denied()
            }
            fn remove_dir_all(&self, _: &Path) -> std::io::Result<()> {
                denied()
            }
            fn rename(&self, _: &Path, _: &Path) -> std::io::Result<()> {
                denied()
            }
            fn metadata_follow(&self, _: &Path) -> std::io::Result<tddy_fs_testing::FsMetadata> {
                denied()
            }
            fn metadata(&self, _: &Path) -> std::io::Result<tddy_fs_testing::FsMetadata> {
                denied()
            }
            fn read_dir(&self, _: &Path) -> std::io::Result<Vec<PathBuf>> {
                denied()
            }
            fn set_mode(&self, _: &Path, _: u32) -> std::io::Result<()> {
                denied()
            }
            fn canonicalize(&self, _: &Path) -> std::io::Result<PathBuf> {
                denied()
            }
        }

        // When the fallback removal runs on a daemon-managed worktree path
        let outcome = worktree_cleanup::remove_managed_worktree_dir(
            &PermissionDeniedFs,
            Path::new("/home/dev/repo/.worktrees/sess-1"),
            "sess-1",
        );

        // Then it reports Failed rather than claiming Removed
        assert!(
            matches!(outcome, worktree_cleanup::FallbackRemovalOutcome::Failed(ref msg) if msg.contains("permission denied")),
            "expected Failed(permission denied), got {outcome:?}"
        );
    }
}
