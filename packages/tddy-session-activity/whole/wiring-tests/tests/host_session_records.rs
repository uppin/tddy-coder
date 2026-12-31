//! `HostSessionRecords` answers what the functions behind it answer, with the host's coding agents.

use std::path::Path;
use std::sync::Arc;

use pretty_assertions::assert_eq;
use tddy_coding_agent_specs::CodingAgentRegistry;
use tddy_daemon_kernel::live_sessions::LiveSessions;
use tddy_session_activity::session_notification_publishing::resolve_session_label;
use tddy_session_activity::session_records::HostSessionRecords;
use tddy_session_activity_api::api::session_labels::SessionLabels;
use tddy_session_activity_api::api::session_records::{SessionCatalog, SessionDeletion};

/// The shipped coding agents, as a host holds them.
fn the_coding_agents() -> Arc<CodingAgentRegistry> {
    Arc::new(CodingAgentRegistry::builtin().expect("the built-in specs form a registry"))
}

fn the_records() -> HostSessionRecords {
    HostSessionRecords::new(tddy_fs_testing::disk_fs(), Some(the_coding_agents()))
}

/// A claude-cli session under `sessions_base`, with no name and no repository path.
fn a_recorded_claude_cli_session(sessions_base: &Path, session_id: &str) {
    let session_dir =
        tddy_core::session_lifecycle::unified_session_dir_path(sessions_base, session_id);
    std::fs::create_dir_all(&session_dir).unwrap();
    std::fs::write(
        session_dir.join(".session.yaml"),
        format!(
            "session_id: {session_id}\nproject_id: proj-1\ncreated_at: '2026-10-25T05:51:58Z'\nupdated_at: '2026-10-25T05:53:10Z'\nstatus: active\nsession_type: claude-cli\n"
        ),
    )
    .unwrap();
}

#[test]
fn a_sessions_label_is_the_one_the_label_rule_resolves() {
    // Given a recorded session
    let base = tempfile::tempdir().unwrap();
    a_recorded_claude_cli_session(base.path(), "0190-label-session");

    // When its label is asked of the records
    let label = the_records().label_for(base.path(), "0190-label-session");

    // Then it is the rule's answer over the same filesystem and agents
    let agents = the_coding_agents();
    assert_eq!(
        label,
        resolve_session_label(
            &tddy_fs_testing::disk_fs(),
            Some(&*agents),
            base.path(),
            "0190-label-session",
        )
    );
}

#[test]
fn a_listed_session_is_read_as_the_session_reader_reads_it() {
    // Given a recorded session nothing holds live
    let base = tempfile::tempdir().unwrap();
    a_recorded_claude_cli_session(base.path(), "0190-listed-session");

    // When the records list the sessions
    let listed: Vec<(String, String, bool)> = the_records()
        .sessions_in(base.path(), &LiveSessions::none())
        .unwrap()
        .into_iter()
        .map(|session| (session.session_id, session.session_type, session.is_active))
        .collect();

    // Then the one session is listed, as recorded
    assert_eq!(
        listed,
        vec![(
            "0190-listed-session".to_string(),
            "claude-cli".to_string(),
            false
        )]
    );
}

#[test]
fn worktree_ownership_by_session_type_follows_the_coding_agents() {
    // Given the records of a host with the shipped agents
    let records = the_records();

    // When each session type is asked about
    let answers = [
        records.worktree_removal_applies_to("claude-cli"),
        records.worktree_removal_applies_to("cursor-cli"),
        records.worktree_removal_applies_to("workspace"),
    ];

    // Then an agent that keeps its worktree is told apart from the rest
    assert_eq!(answers, [true, false, true]);
}

#[test]
fn a_session_deleted_through_the_records_leaves_no_directory() {
    // Given a recorded session with no worktree
    let base = tempfile::tempdir().unwrap();
    a_recorded_claude_cli_session(base.path(), "0190-deleted-session");

    // When the records delete it
    let deleted = the_records()
        .delete_session_directory(
            &tddy_workspace_bins::git_stub::git_program(),
            base.path(),
            "0190-deleted-session",
            None,
            None,
        )
        .map_err(|status| status.message);

    // Then its directory is gone
    let session_dir =
        tddy_core::session_lifecycle::unified_session_dir_path(base.path(), "0190-deleted-session");
    assert_eq!((deleted, session_dir.exists()), (Ok(()), false));
}
