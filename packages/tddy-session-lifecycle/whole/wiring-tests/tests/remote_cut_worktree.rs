//! `#remote-shell` 10/11: a target session's checkout is cut under the target user's home,
//! on the branch the start asked for.
//!
//! The target's shell is the double; the checkout runs the real commands of `tddy-git`.

use std::sync::Arc;
use std::time::Duration;

use tddy_agent_launch::cli_session_worktree::{
    cut_worktree, remote_worktree_through, CliWorktreeStart, CutHost,
};
use tddy_git_api::api::HostGit;
use tddy_remote_shell_testing::{ExecOutput, InMemoryShell};

const QAPE_HQ: &str = "git@github.com:wix-private/qape-hq.git";
const SESSION: &str = "01a1b2c3-remote-dev";
const WORKSPACE_HOME: &str = "/home/coder";

/// A workspace whose user's home is /home/coder, whose clone of the project holds
/// `origin/master` once fetched, and whose git commands all succeed.
/// The home probe is answered as a pty-merging transport delivers it: the shell's
/// start marker, then the probe's sentinels around the home (they spell exactly what
/// `remote_checkout_root` prints around `$HOME`). The cut's base probe is answered with
/// `origin/master` between the sentinels `tddy-git`'s `remote_checkout` prints around it. The cut's
/// base probes are answered with a commit and two commits behind.
/// A session directory holding the changeset every start writes before its worktree is cut
/// (`write_initial_changeset`), which the cut records its branch in.
fn a_session_dir_with_its_changeset() -> tempfile::TempDir {
    let session_dir = tempfile::tempdir().expect("session dir");
    tddy_core::write_changeset_on(
        &tddy_fs_testing::DiskFs,
        session_dir.path(),
        &tddy_core::Changeset::default(),
    )
    .expect("the start's changeset is written");
    session_dir
}

fn a_workspace() -> InMemoryShell {
    let shell = InMemoryShell::new("coder.remote-dev");
    shell.answers_when(|request| {
        request.command.contains("TDDY_REMOTE_BASE_BEGIN").then(|| {
            ExecOutput::succeeded(
                b"TDDY_REMOTE_BASE_BEGIN:origin/master:TDDY_REMOTE_BASE_END\n".to_vec(),
            )
        })
    });
    shell.answers_when(|request| {
        request
            .command
            .contains("'rev-parse' 'HEAD'")
            .then(|| ExecOutput::succeeded(b"4ba506396\n".to_vec()))
    });
    shell.answers_when(|request| {
        request
            .command
            .contains("'rev-list' '--count'")
            .then(|| ExecOutput::succeeded(b"2\n".to_vec()))
    });
    shell.answers_when(|request| {
        request.command.contains("$HOME").then(|| {
            ExecOutput::succeeded(
                format!(
                    "tddy-coder-shell: the command is running\r\n\
                     TDDY_REMOTE_HOME_BEGIN:{WORKSPACE_HOME}:TDDY_REMOTE_HOME_END\r\n"
                )
                .into_bytes(),
            )
        })
    });
    shell.answers_when(|request| {
        request
            .command
            .contains("git ")
            .then(|| ExecOutput::succeeded(Vec::new()))
    });
    shell
}

#[tokio::test]
async fn a_target_checkout_is_cut_under_the_targets_home_from_the_requested_branch_and_base() {
    // Given a start on a Coder target asking for feature/hooks off origin/main
    let session_dir = a_session_dir_with_its_changeset();
    let sessions_base = tempfile::tempdir().expect("sessions base");
    let tddy_data = tempfile::tempdir().expect("tddy data");
    let workspace = a_workspace();
    let start = CliWorktreeStart {
        session_type: "claude-cli",
        session_role: "",
        cut_label: "cut the session worktree",
        session_id: SESSION,
        session_dir: session_dir.path(),
        sessions_base: sessions_base.path(),
        tddy_data_dir: tddy_data.path(),
        os_user: "testdev",
        project_id: "proj-1",
        repo_path: "",
        branch_worktree_intent: "new_branch_from_base",
        new_branch_name: "feature/hooks",
        selected_integration_base_ref: "origin/main",
        selected_branch_to_work_on: "",
        create_remote_branch: false,
        intent: tddy_core::BranchWorktreeIntent::NewBranchFromBase,
        timeout: Duration::from_secs(5),
        ssh_alias: "",
        shell: Some(Arc::new(workspace.clone())),
    };

    // When the checkout is cut on the target
    let worktree = remote_worktree_through(
        &tddy_git::GitCli,
        &tddy_fs_testing::DiskFs,
        &start,
        QAPE_HQ,
        &workspace,
        Some("origin/main".to_string()),
        &tddy_session_files_api::api::attachment_progress::AttachmentProgressSink::discarding(),
    )
    .await
    .expect("the cut succeeds");

    // Then it is under the workspace user's home, on the requested branch from its base
    let root = format!("{WORKSPACE_HOME}/.tddy/repos/qape-hq");
    assert_eq!(
        worktree.to_string_lossy(),
        format!("{root}/.worktrees/{SESSION}")
    );
    let run = workspace.commands_run().join("\n");
    assert!(
        run.contains("worktree add -b 'feature/hooks'")
            && run.contains("'origin/main'")
            && !run.contains("/home/dev")
            && !run.contains("tddy-"),
        "the requested branch, from its base, under the target's home:\n{run}"
    );
}

#[tokio::test]
async fn a_start_that_named_no_branch_is_cut_on_the_branch_its_changeset_generated() {
    // Given a start that named no branch, whose changeset generated one for its session
    let session_dir = tempfile::tempdir().expect("session dir");
    let sessions_base = tempfile::tempdir().expect("sessions base");
    let tddy_data = tempfile::tempdir().expect("tddy data");
    tddy_core::write_changeset_on(
        &tddy_fs_testing::DiskFs,
        session_dir.path(),
        &tddy_core::Changeset {
            workflow: Some(tddy_core::ChangesetWorkflow {
                branch_worktree_intent: Some(tddy_core::BranchWorktreeIntent::NewBranchFromBase),
                new_branch_name: Some("claude-cli/01a1b2c3".to_string()),
                ..tddy_core::ChangesetWorkflow::default()
            }),
            ..tddy_core::Changeset::default()
        },
    )
    .expect("the changeset the start resolved is written");
    let workspace = a_workspace();
    let start = CliWorktreeStart {
        session_type: "claude-cli",
        session_role: "",
        cut_label: "cut the session worktree",
        session_id: SESSION,
        session_dir: session_dir.path(),
        sessions_base: sessions_base.path(),
        tddy_data_dir: tddy_data.path(),
        os_user: "testdev",
        project_id: "proj-1",
        repo_path: "",
        branch_worktree_intent: "",
        new_branch_name: "",
        selected_integration_base_ref: "",
        selected_branch_to_work_on: "",
        create_remote_branch: false,
        intent: tddy_core::BranchWorktreeIntent::NewBranchFromBase,
        timeout: Duration::from_secs(5),
        ssh_alias: "",
        shell: Some(Arc::new(workspace.clone())),
    };

    // When the checkout is cut on the target
    remote_worktree_through(
        &tddy_git::GitCli,
        &tddy_fs_testing::DiskFs,
        &start,
        QAPE_HQ,
        &workspace,
        Some("origin/master".to_string()),
        &tddy_session_files_api::api::attachment_progress::AttachmentProgressSink::discarding(),
    )
    .await
    .expect("the cut succeeds");

    // Then the branch cut is the generated one the changeset names, never an empty name
    let run = workspace.commands_run().join("\n");
    assert!(
        run.contains("worktree add -b 'claude-cli/01a1b2c3'"),
        "the generated branch from the changeset is cut:\n{run}"
    );
    // And the changeset records it, as a local cut records the branch it made: the session is
    // listed with it, and `GetSessionStart` keeps it after the start succeeds (findings:
    // docs/dev/changesets/2026-11-22-coder-target-back-channel.md, problem 3)
    let recorded = tddy_core::read_changeset_on(&tddy_fs_testing::DiskFs, session_dir.path())
        .expect("the changeset reads")
        .branch;
    assert_eq!(recorded.as_deref(), Some("claude-cli/01a1b2c3"));
}

/// Findings: docs/dev/changesets/2026-11-22-coder-target-back-channel.md, problem 5
/// — an agent on a target cannot read the daemon host's session directory, where the start
/// materialized its attachments.
#[tokio::test]
async fn a_target_cut_copies_the_sessions_attachments_into_its_worktree() {
    // Given a start on a target whose session holds an attachment
    let session_dir = tempfile::tempdir().expect("session dir");
    let sessions_base = tempfile::tempdir().expect("sessions base");
    let tddy_data = tempfile::tempdir().expect("tddy data");
    tddy_core::write_changeset_on(
        &tddy_fs_testing::DiskFs,
        session_dir.path(),
        &tddy_core::Changeset {
            workflow: Some(tddy_core::ChangesetWorkflow {
                branch_worktree_intent: Some(tddy_core::BranchWorktreeIntent::NewBranchFromBase),
                new_branch_name: Some("feature/probe".to_string()),
                ..tddy_core::ChangesetWorkflow::default()
            }),
            ..tddy_core::Changeset::default()
        },
    )
    .expect("the changeset the start resolved is written");
    let attachments = tddy_workflow::session_attachments_root(session_dir.path());
    std::fs::create_dir_all(&attachments).unwrap();
    std::fs::write(attachments.join("attachment-probe.md"), b"# Probe\n").unwrap();
    let workspace = a_workspace();
    workspace.answers_when(|request| {
        request
            .command
            .contains("info/exclude")
            .then(|| ExecOutput::succeeded(Vec::new()))
    });
    let start = CliWorktreeStart {
        session_type: "claude-cli",
        session_role: "",
        cut_label: "cut the session worktree",
        session_id: SESSION,
        session_dir: session_dir.path(),
        sessions_base: sessions_base.path(),
        tddy_data_dir: tddy_data.path(),
        os_user: "testdev",
        project_id: "proj-1",
        repo_path: "",
        branch_worktree_intent: "",
        new_branch_name: "",
        selected_integration_base_ref: "",
        selected_branch_to_work_on: "",
        create_remote_branch: false,
        intent: tddy_core::BranchWorktreeIntent::NewBranchFromBase,
        timeout: Duration::from_secs(5),
        ssh_alias: "",
        shell: Some(Arc::new(workspace.clone())),
    };

    // When the checkout is cut on the target
    let worktree = remote_worktree_through(
        &tddy_git::GitCli,
        &tddy_fs_testing::DiskFs,
        &start,
        QAPE_HQ,
        &workspace,
        Some("origin/master".to_string()),
        &tddy_session_files_api::api::attachment_progress::AttachmentProgressSink::discarding(),
    )
    .await
    .expect("the cut succeeds");

    // Then the attachment is in the worktree, where the first prompt names it, kept out of git
    let copy = worktree.join(".tddy/attachments/attachment-probe.md");
    assert_eq!(
        workspace.file(&copy.to_string_lossy()),
        Some(b"# Probe\n".to_vec())
    );
    assert!(
        workspace
            .commands_run()
            .iter()
            .any(|command| command.contains("'/.tddy/attachments/'")),
        "the copy is git-excluded"
    );
}

#[tokio::test]
async fn a_target_cut_reports_the_commit_it_was_cut_from_and_how_far_behind_it_was() {
    // Given a start on a target whose cut worktree is at a commit two behind its upstream
    let session_dir = a_session_dir_with_its_changeset();
    let sessions_base = tempfile::tempdir().expect("sessions base");
    let tddy_data = tempfile::tempdir().expect("tddy data");
    let workspace = a_workspace();
    let start = CliWorktreeStart {
        session_type: "claude-cli",
        session_role: "",
        cut_label: "cut the session worktree",
        session_id: SESSION,
        session_dir: session_dir.path(),
        sessions_base: sessions_base.path(),
        tddy_data_dir: tddy_data.path(),
        os_user: "testdev",
        project_id: "proj-1",
        repo_path: "",
        branch_worktree_intent: "new_branch_from_base",
        new_branch_name: "feature/hooks",
        selected_integration_base_ref: "origin/main",
        selected_branch_to_work_on: "",
        create_remote_branch: false,
        intent: tddy_core::BranchWorktreeIntent::NewBranchFromBase,
        timeout: Duration::from_secs(5),
        ssh_alias: "",
        shell: Some(Arc::new(workspace.clone())),
    };
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();

    // When the checkout is cut on the target
    remote_worktree_through(
        &tddy_git::GitCli,
        &tddy_fs_testing::DiskFs,
        &start,
        QAPE_HQ,
        &workspace,
        Some("origin/main".to_string()),
        &tddy_session_files_api::api::attachment_progress::AttachmentProgressSink::streaming(tx),
    )
    .await
    .expect("the cut succeeds");

    // Then the start reported its worktree ready with the base it was cut from
    let mut ready = None;
    while let Ok(event) = rx.try_recv() {
        if let Some(
            tddy_service_interface::proto::session::start_session_event::Event::WorktreeReady(
                worktree_ready,
            ),
        ) = event.expect("no failure").event
        {
            ready = Some((worktree_ready.base_commit, worktree_ready.base_behind));
        }
    }
    assert_eq!(ready, Some(("4ba506396".to_string(), 2)));
}

/// The base the target's `git worktree add -b` was given: its last argument, unquoted.
fn the_base_the_target_cut_from(workspace: &InMemoryShell) -> Option<String> {
    workspace
        .commands_run()
        .iter()
        .find(|command| command.contains("worktree add -b"))
        .and_then(|command| command.rsplit(' ').next().map(str::to_string))
        .map(|base| base.trim_matches('\'').to_string())
}

/// A `new_branch_from_base` start on a target that names no base and has no stack parent is
/// cut from the literal `HEAD` of the target's clone: the clone's local `master`, which the
/// cut's `git fetch --all` never moves. A long-lived clone (a Coder workspace's
/// `~/.tddy/repos/qape-hq`) then branches every new session from a stale commit, where a cut
/// on this host branches from the freshly fetched `origin/master`.
#[tokio::test]
async fn a_target_start_naming_no_base_is_cut_from_the_projects_fetched_main_branch() {
    // Given a workspace whose clone holds origin/master, and a start naming no base
    let session_dir = a_session_dir_with_its_changeset();
    let sessions_base = tempfile::tempdir().expect("sessions base");
    let tddy_data = tempfile::tempdir().expect("tddy data");
    let project_checkout = tempfile::tempdir().expect("this host's checkout");
    let workspace = a_workspace();
    let start = CliWorktreeStart {
        session_type: "claude-cli",
        session_role: "",
        cut_label: "cut the session worktree",
        session_id: SESSION,
        session_dir: session_dir.path(),
        sessions_base: sessions_base.path(),
        tddy_data_dir: tddy_data.path(),
        os_user: "testdev",
        project_id: "proj-1",
        repo_path: "",
        branch_worktree_intent: "new_branch_from_base",
        new_branch_name: "test-coder-remote-dev",
        selected_integration_base_ref: "",
        selected_branch_to_work_on: "",
        create_remote_branch: false,
        intent: tddy_core::BranchWorktreeIntent::NewBranchFromBase,
        timeout: Duration::from_secs(30),
        ssh_alias: "",
        shell: Some(Arc::new(workspace.clone())),
    };
    let host_git: Arc<dyn HostGit> = Arc::new(tddy_git::GitCli);

    // When the session's worktree is cut, with no stack parent to base it on
    cut_worktree(
        &CutHost {
            git: &tddy_workspace_bins::git_stub::git_program(),
            fs: &tddy_fs_testing::disk_fs(),
            host_git: &host_git,
            worktree_cut: None,
        },
        &start,
        project_checkout.path(),
        QAPE_HQ,
        None,
        &tddy_session_files_api::api::attachment_progress::AttachmentProgressSink::discarding(),
    )
    .await
    .expect("the cut succeeds");

    // Then the target branched from its clone's fetched main branch, not the clone's HEAD
    assert_eq!(
        the_base_the_target_cut_from(&workspace),
        Some("origin/master".to_string())
    );
}
