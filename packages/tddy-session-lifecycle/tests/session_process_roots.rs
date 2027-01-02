//! Which pids each live session's processes descend from — the roots the metrics store walks for
//! the per-session process series: the agent (for a tmux-run agent its pane, verified against the
//! start `tabs.yaml` recorded, never the tmux client), the session's shell terminals, and nothing
//! for a session whose agent runs on another machine.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;

use tddy_changeset_format::tab_roster::{
    write_tab_roster_on, LaunchNode, TabEntry, TabRoster, START_PROPERTY,
};
use tddy_cli_sessions::process_start::process_start;
use tddy_daemon_sandbox::sandbox_session::SandboxSessionManager;
use tddy_session_lifecycle::claude_cli_session::{CliSessionManager, MAIN_TERMINAL_ID};
use tddy_session_lifecycle::terminal_session_adapter::{
    tmux_pane_root, DaemonTerminalSessionStore, PaneRootRefusal,
};

const SHELL: &str = "/bin/sh";
const TMUX_SESSION: &str = "tddy-s-tmux";

fn session_dir(data_dir: &Path, session_id: &str) -> PathBuf {
    let dir = data_dir.join("sessions").join(session_id);
    std::fs::create_dir_all(&dir).expect("the session directory");
    dir
}

/// `.session.yaml` with the required fields plus `extra` (YAML lines), as the daemon writes it.
fn write_metadata(session_dir: &Path, session_id: &str, extra: &str) {
    std::fs::write(
        session_dir.join(".session.yaml"),
        format!(
            "session_id: {session_id}\nproject_id: p1\ncreated_at: 2026-12-06T10:00:00Z\n\
             updated_at: 2026-12-06T10:00:00Z\nstatus: active\n{extra}"
        ),
    )
    .expect("write .session.yaml");
}

/// `tabs.yaml` whose main tab ran in tmux and recorded `start` as its agent's start.
fn write_tmux_main_roster(session_dir: &Path, start_epoch_secs: u64) {
    let mut tmux = LaunchNode::tmux(TMUX_SESSION, "someone");
    tmux.properties
        .insert(START_PROPERTY.to_string(), start_epoch_secs.to_string());
    let roster = TabRoster {
        tabs: vec![TabEntry::new(MAIN_TERMINAL_ID, vec![tmux])],
        ..TabRoster::default()
    };
    write_tab_roster_on(&tddy_fs_testing::DiskFs, session_dir, &roster).expect("write tabs.yaml");
}

fn started_at(pid: u32) -> u64 {
    process_start(pid)
        .expect("a live process has a start")
        .epoch_secs()
}

/// A pane the test holds: `cat` runs until [`release`] closes its stdin. `spawn` returns once the
/// child has exec'd.
fn a_pane() -> Child {
    // under the nix dev shell `cat` is a coreutils multicall symlink, so comm reads `coreutils`
    Command::new("/bin/cat")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .spawn()
        .expect("cat spawns")
}

fn release(mut child: Child) {
    drop(child.stdin.take());
    child.wait().expect("the held pane exits");
}

/// A pid no process holds: a child that has exited and been reaped.
fn a_reaped_pid() -> u32 {
    let mut child = Command::new("true").spawn().expect("true spawns");
    let pid = child.id();
    child.wait().expect("true exits");
    pid
}

async fn an_agent_main(manager: &CliSessionManager, session_id: &str, worktree: &Path) -> u32 {
    manager
        .spawn_rendered_main(
            session_id,
            "cursor-cli",
            worktree.to_path_buf(),
            "",
            // an agent main starts from a cleared environment, so no PATH lookup; `cat` reads its PTY
            // until `kill_all` stops it
            vec!["/bin/cat".to_string()],
            Vec::new(),
            None,
            None,
        )
        .await
        .expect("the main spawns")
        .pid
}

fn a_store_over(manager: &Arc<CliSessionManager>) -> DaemonTerminalSessionStore {
    DaemonTerminalSessionStore::new(
        tddy_fs_testing::disk_fs(),
        Arc::clone(manager),
        Arc::new(SandboxSessionManager::new()),
    )
}

async fn roots_by_session(
    store: &DaemonTerminalSessionStore,
    data_dir: &Path,
) -> BTreeMap<String, BTreeSet<u32>> {
    store
        .session_process_roots(data_dir)
        .await
        .into_iter()
        .map(|roots| (roots.session_id, roots.pids.into_iter().collect()))
        .collect()
}

#[tokio::test]
#[serial_test::serial]
async fn a_pty_run_session_is_rooted_at_its_agent_and_its_shell_terminals() {
    // Given
    let data_dir = tempfile::tempdir().expect("tempdir");
    let worktree = tempfile::tempdir().expect("tempdir");
    let manager = Arc::new(
        CliSessionManager::new(tddy_fs_testing::disk_fs())
            .with_pty_spawner(tddy_pty_testing::a_pty_spawner()),
    );
    write_metadata(&session_dir(data_dir.path(), "s-pty"), "s-pty", "");
    let agent = an_agent_main(&manager, "s-pty", worktree.path()).await;
    let shell = manager
        .start_terminal("s-pty", worktree.path().to_path_buf(), SHELL, None)
        .await
        .expect("the shell starts")
        .pid;

    // When
    let roots = roots_by_session(&a_store_over(&manager), data_dir.path()).await;
    manager.kill_all().await;

    // Then
    assert_eq!(
        roots,
        BTreeMap::from([("s-pty".to_string(), BTreeSet::from([agent, shell]))])
    );
}

#[tokio::test]
#[serial_test::serial]
async fn a_tmux_run_session_is_rooted_at_its_pane_not_the_tmux_client() {
    // Given a live main (standing in for the tmux client) and a pane the session dir records
    let data_dir = tempfile::tempdir().expect("tempdir");
    let worktree = tempfile::tempdir().expect("tempdir");
    let manager = Arc::new(
        CliSessionManager::new(tddy_fs_testing::disk_fs())
            .with_pty_spawner(tddy_pty_testing::a_pty_spawner()),
    );
    let pane = a_pane();
    let dir = session_dir(data_dir.path(), "s-tmux");
    write_metadata(
        &dir,
        "s-tmux",
        &format!("pid: {}\ntmux_session: {TMUX_SESSION}\n", pane.id()),
    );
    write_tmux_main_roster(&dir, started_at(pane.id()));
    an_agent_main(&manager, "s-tmux", worktree.path()).await;

    // When
    let roots = roots_by_session(&a_store_over(&manager), data_dir.path()).await;
    manager.kill_all().await;
    let pane_pid = pane.id();
    release(pane);

    // Then
    assert_eq!(
        roots,
        BTreeMap::from([("s-tmux".to_string(), BTreeSet::from([pane_pid]))])
    );
}

#[tokio::test]
#[serial_test::serial]
async fn a_tmux_run_session_whose_pane_pid_was_reused_is_left_out() {
    // Given a recorded start that is not the start of the process now holding the pid
    let data_dir = tempfile::tempdir().expect("tempdir");
    let worktree = tempfile::tempdir().expect("tempdir");
    let manager = Arc::new(
        CliSessionManager::new(tddy_fs_testing::disk_fs())
            .with_pty_spawner(tddy_pty_testing::a_pty_spawner()),
    );
    let pane = a_pane();
    let dir = session_dir(data_dir.path(), "s-reused");
    write_metadata(
        &dir,
        "s-reused",
        &format!("pid: {}\ntmux_session: {TMUX_SESSION}\n", pane.id()),
    );
    write_tmux_main_roster(&dir, started_at(pane.id()) - 3_600);
    an_agent_main(&manager, "s-reused", worktree.path()).await;

    // When
    let roots = roots_by_session(&a_store_over(&manager), data_dir.path()).await;
    manager.kill_all().await;
    release(pane);

    // Then
    assert_eq!(roots, BTreeMap::new());
}

#[tokio::test]
#[serial_test::serial]
async fn a_target_session_is_left_out() {
    // Given a live main that is only the transport client of an agent on another machine
    let data_dir = tempfile::tempdir().expect("tempdir");
    let worktree = tempfile::tempdir().expect("tempdir");
    let manager = Arc::new(
        CliSessionManager::new(tddy_fs_testing::disk_fs())
            .with_pty_spawner(tddy_pty_testing::a_pty_spawner()),
    );
    write_metadata(
        &session_dir(data_dir.path(), "s-target"),
        "s-target",
        "target:\n  kind: ssh\n  config_host: buildbox\n",
    );
    an_agent_main(&manager, "s-target", worktree.path()).await;

    // When
    let roots = roots_by_session(&a_store_over(&manager), data_dir.path()).await;
    manager.kill_all().await;

    // Then
    assert_eq!(roots, BTreeMap::new());
}

#[test]
fn a_session_that_is_not_tmux_run_has_no_pane_root() {
    // Given
    let data_dir = tempfile::tempdir().expect("tempdir");
    let dir = session_dir(data_dir.path(), "s-pty");
    write_metadata(&dir, "s-pty", "pid: 4242\n");

    // When
    let root = tmux_pane_root(&tddy_fs_testing::disk_fs(), &dir);

    // Then
    assert_eq!(root, Ok(None));
}

#[test]
fn a_pane_whose_recorded_start_matches_is_the_root() {
    // Given
    let data_dir = tempfile::tempdir().expect("tempdir");
    let pane = a_pane();
    let dir = session_dir(data_dir.path(), "s-tmux");
    write_metadata(
        &dir,
        "s-tmux",
        &format!("pid: {}\ntmux_session: {TMUX_SESSION}\n", pane.id()),
    );
    write_tmux_main_roster(&dir, started_at(pane.id()));

    // When
    let root = tmux_pane_root(&tddy_fs_testing::disk_fs(), &dir);
    let pane_pid = pane.id();
    release(pane);

    // Then
    assert_eq!(root, Ok(Some(pane_pid)));
}

#[test]
fn a_pane_whose_pid_now_names_a_later_process_is_refused_as_reused() {
    // Given
    let data_dir = tempfile::tempdir().expect("tempdir");
    let pane = a_pane();
    let actual = started_at(pane.id());
    let dir = session_dir(data_dir.path(), "s-tmux");
    write_metadata(
        &dir,
        "s-tmux",
        &format!("pid: {}\ntmux_session: {TMUX_SESSION}\n", pane.id()),
    );
    write_tmux_main_roster(&dir, actual - 3_600);

    // When
    let root = tmux_pane_root(&tddy_fs_testing::disk_fs(), &dir);
    let pane_pid = pane.id();
    release(pane);

    // Then
    assert_eq!(
        root,
        Err(PaneRootRefusal::Reused {
            pid: pane_pid,
            recorded_start: actual - 3_600,
            actual_start: actual,
        })
    );
}

#[test]
fn a_pane_whose_process_is_gone_is_refused_as_gone() {
    // Given
    let data_dir = tempfile::tempdir().expect("tempdir");
    let gone = a_reaped_pid();
    let dir = session_dir(data_dir.path(), "s-tmux");
    write_metadata(
        &dir,
        "s-tmux",
        &format!("pid: {gone}\ntmux_session: {TMUX_SESSION}\n"),
    );
    write_tmux_main_roster(&dir, 1_796_500_000);

    // When
    let root = tmux_pane_root(&tddy_fs_testing::disk_fs(), &dir);

    // Then
    assert_eq!(root, Err(PaneRootRefusal::Gone { pid: gone }));
}

#[test]
fn a_tmux_run_session_without_a_recorded_start_is_refused_as_not_recorded() {
    // Given a tmux-run session whose tabs.yaml was never written
    let data_dir = tempfile::tempdir().expect("tempdir");
    let pane = a_pane();
    let dir = session_dir(data_dir.path(), "s-tmux");
    write_metadata(
        &dir,
        "s-tmux",
        &format!("pid: {}\ntmux_session: {TMUX_SESSION}\n", pane.id()),
    );

    // When
    let root = tmux_pane_root(&tddy_fs_testing::disk_fs(), &dir);
    release(pane);

    // Then
    assert_eq!(root, Err(PaneRootRefusal::NotRecorded));
}
