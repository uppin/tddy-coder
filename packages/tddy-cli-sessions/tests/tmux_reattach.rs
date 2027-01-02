//! A tmux-run main's exit is classified by whether its tmux session lives, and a daemon shutdown
//! ends the tmux *client* only (`#tmux-agent` 2/3).

#[path = "support/own_user_processes.rs"]
mod own_user_processes;

use std::cell::Cell;
use std::process::Command;

use tddy_cli_sessions::cli_session_manager::{
    classify_main_exit, CliSessionManager, ClientMain, MainExit, TmuxRun,
};
use tddy_cli_sessions::tmux::tmux_attach_argv;
use tddy_cli_sessions::tmux_location::{TmuxClient, TmuxLocation, TmuxUnreachable};
use tddy_testing_commons::wait::eventually;
use tddy_testing_commons::wait::eventually_awaiting;

#[test]
fn a_tmux_run_main_whose_tmux_session_is_alive_ended_as_a_client_only() {
    // Given a probe that finds the session alive
    let probed = Cell::new(None);

    // When the main's process ends
    let exit = classify_main_exit(Some("tddy-1234abcd"), |name| {
        probed.set(Some(name.to_string()));
        Ok(true)
    });

    // Then only the client ended, and the probe was asked about the recorded session
    assert_eq!(exit, MainExit::ClientOnly);
    assert_eq!(probed.take().as_deref(), Some("tddy-1234abcd"));
}

#[test]
fn a_tmux_run_main_whose_tmux_session_is_gone_ended_with_its_agent() {
    // When the main's process ends and tmux no longer has its session
    let exit = classify_main_exit(Some("tddy-1234abcd"), |_| Ok(false));

    // Then the agent ended
    assert_eq!(exit, MainExit::AgentEnded);
}

#[test]
fn a_pty_run_main_ended_with_its_agent_without_asking_tmux() {
    // When a main with no tmux session ends
    let exit = classify_main_exit(None, |_| {
        panic!("a PTY-run main has no tmux session to probe")
    });

    // Then the agent ended
    assert_eq!(exit, MainExit::AgentEnded);
}

#[tokio::test]
async fn kill_all_ends_a_tmux_run_mains_client_but_not_its_tmux_session() {
    // Given a private tmux server with an agent session, and a main attached to it as a client
    let socket_dir = tempfile::tempdir().unwrap();
    std::env::set_var("TMUX_TMPDIR", socket_dir.path());
    std::env::remove_var("TMUX");
    own_user_processes::install();
    let tmux = |args: &[&str]| {
        Command::new("tmux")
            .env("TMUX_TMPDIR", socket_dir.path())
            .args(args)
            .output()
            .expect("tmux runs")
    };
    assert!(tmux(&["new-session", "-d", "-s", "agent", "sleep", "300"])
        .status
        .success());
    let worktree = tempfile::tempdir().unwrap();
    let manager = CliSessionManager::new(tddy_fs_testing::disk_fs())
        .with_pty_spawner(tddy_pty_testing::a_pty_spawner());
    let user = std::env::var("USER").expect("USER names the OS user running the test");
    manager
        .start_tmux_terminal(
            "session-1",
            worktree.path().to_path_buf(),
            &user,
            tmux_attach_argv("tmux", "agent"),
            "agent",
        )
        .await
        .expect("the client attaches");
    eventually(
        "the client to attach",
        std::time::Duration::from_secs(10),
        || {
            let clients = tmux(&["list-clients", "-t", "agent"]).stdout.len();
            (clients > 0)
                .then_some(())
                .ok_or_else(|| "no client attached yet".to_string())
        },
    )
    .await;

    // When the daemon shuts down
    manager.kill_all().await;

    // Then the client is gone and the tmux session — the agent — is still running
    assert!(tmux(&["has-session", "-t", "agent"]).status.success());
    eventually(
        "the client to detach",
        std::time::Duration::from_secs(10),
        || {
            let clients = tmux(&["list-clients", "-t", "agent"]).stdout.len();
            (clients == 0)
                .then_some(())
                .ok_or_else(|| "the client is still attached".to_string())
        },
    )
    .await;
    let _ = tmux(&["kill-server"]);
}

/// A tmux location that can never be asked — a Coder workspace that is down, a vault that is locked.
struct AnUnreachableTarget;

#[async_trait::async_trait]
impl TmuxLocation for AnUnreachableTarget {
    fn describe(&self) -> String {
        "an unreachable target".to_string()
    }

    async fn session_lives(&self, _name: &str) -> Result<bool, TmuxUnreachable> {
        Err(TmuxUnreachable::new(
            "the target cannot be reached".to_string(),
        ))
    }

    async fn attach_client(&self, _name: &str) -> Result<TmuxClient, TmuxUnreachable> {
        Err(TmuxUnreachable::new(
            "the target cannot be reached".to_string(),
        ))
    }

    async fn kill(&self, _name: &str) -> Result<(), TmuxUnreachable> {
        Err(TmuxUnreachable::new(
            "the target cannot be reached".to_string(),
        ))
    }
}

/// Whether `manager` holds `session_id` live.
async fn holds(manager: &CliSessionManager, session_id: &str) -> bool {
    manager.live_agent_sessions().await.contains(session_id)
}

/// Whether a watcher holds `session_id` while it cannot ask its location (`#live-truth` 3/5).
async fn holds_unreachable(manager: &CliSessionManager, session_id: &str) -> bool {
    manager
        .unreachable_agent_sessions()
        .await
        .contains(&session_id.to_string())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_stop_without_hold_releases_a_session_a_watcher_holds_while_its_target_cannot_be_asked() {
    // Given a tmux-run main — the local client of an agent on a target that cannot be asked
    let worktree = tempfile::tempdir().unwrap();
    let manager = CliSessionManager::new(tddy_fs_testing::disk_fs())
        .with_pty_spawner(tddy_pty_testing::a_pty_spawner());
    let user = std::env::var("USER").expect("USER names the OS user running the test");
    manager
        .spawn_rendered_client_main(
            "session-1",
            ClientMain {
                session_type: "claude-cli".to_string(),
                worktree_path: worktree.path().to_path_buf(),
                model: String::new(),
                argv: vec!["sleep".to_string(), "300".to_string()],
                env: vec![("PATH".to_string(), std::env::var("PATH").unwrap())],
                os_user: None,
                on_exit: None,
                exit_code_in_output: None,
                tmux_run: TmuxRun::with_location(
                    Some("tddy-session-1"),
                    Some(&user),
                    Some(std::sync::Arc::new(AnUnreachableTarget)),
                ),
            },
        )
        .await
        .expect("the client main spawned");
    // … whose client dropped, as a lost connection drops it, so a watcher holds the session —
    // unreachable, never live (`#live-truth` 3/5 superseded the hold this test used to wait for)
    let pid = manager
        .get("session-1")
        .await
        .expect("the main is registered")
        .pid;
    // SAFETY: a plain kill(2) of the client this test spawned.
    unsafe { libc::kill(pid as i32, libc::SIGKILL) };
    eventually_awaiting(
        "the dropped client's watcher to hold the session unreachable",
        std::time::Duration::from_secs(10),
        || async {
            if manager.get("session-1").await.is_none()
                && holds_unreachable(&manager, "session-1").await
            {
                Ok(())
            } else {
                Err("the client is still registered, or no watcher holds the session".to_string())
            }
        },
    )
    .await;

    // When a close stops the session without a hold
    manager.stop_session_unheld("session-1").await;

    // Then nothing holds the session any more — live or unreachable
    eventually_awaiting(
        "nothing to hold the session",
        std::time::Duration::from_secs(10),
        || async {
            if holds(&manager, "session-1").await || holds_unreachable(&manager, "session-1").await
            {
                Err("a watcher still holds the session".to_string())
            } else {
                Ok(())
            }
        },
    )
    .await;
}

/// A tmux location whose reachability and whose one session's life the test switches.
struct ASwitchableTarget {
    reachable: std::sync::atomic::AtomicBool,
    alive: std::sync::atomic::AtomicBool,
}

impl ASwitchableTarget {
    fn unreachable() -> std::sync::Arc<Self> {
        std::sync::Arc::new(Self {
            reachable: std::sync::atomic::AtomicBool::new(false),
            alive: std::sync::atomic::AtomicBool::new(true),
        })
    }

    fn answers_again(&self) {
        self.reachable
            .store(true, std::sync::atomic::Ordering::SeqCst);
    }

    fn stops_answering(&self) {
        self.reachable
            .store(false, std::sync::atomic::Ordering::SeqCst);
    }
}

#[async_trait::async_trait]
impl TmuxLocation for ASwitchableTarget {
    fn describe(&self) -> String {
        "a switchable target".to_string()
    }

    async fn session_lives(&self, _name: &str) -> Result<bool, TmuxUnreachable> {
        if self.reachable.load(std::sync::atomic::Ordering::SeqCst) {
            Ok(self.alive.load(std::sync::atomic::Ordering::SeqCst))
        } else {
            Err(TmuxUnreachable::new(
                "the target cannot be reached".to_string(),
            ))
        }
    }

    async fn attach_client(&self, _name: &str) -> Result<TmuxClient, TmuxUnreachable> {
        Err(TmuxUnreachable::new(
            "not attachable in this test".to_string(),
        ))
    }

    async fn kill(&self, _name: &str) -> Result<(), TmuxUnreachable> {
        Ok(())
    }
}

/// A manager whose watchers probe every few milliseconds.
fn a_quickly_probing_manager() -> CliSessionManager {
    CliSessionManager::new(tddy_fs_testing::disk_fs())
        .with_pty_spawner(tddy_pty_testing::a_pty_spawner())
        .with_detach_watch_backoff(
            std::time::Duration::from_millis(10),
            std::time::Duration::from_millis(20),
            std::time::Duration::from_millis(60),
        )
}

/// Wait until `session_id` is (`live`, `unreachable`) on `manager`.
async fn until_it_reads(manager: &CliSessionManager, session_id: &str, wanted: (bool, bool)) {
    eventually_awaiting(
        &format!("{session_id} to read (live, unreachable) = {wanted:?}"),
        std::time::Duration::from_secs(10),
        || async {
            let now = (
                manager.live_agent_sessions().await.contains(session_id),
                manager
                    .unreachable_agent_sessions()
                    .await
                    .contains(&session_id.to_string()),
            );
            (now == wanted)
                .then_some(())
                .ok_or_else(|| format!("(live, unreachable) = {now:?}"))
        },
    )
    .await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_watcher_that_cannot_ask_its_target_holds_the_session_unreachable_not_live() {
    // Given a detached agent on a target that cannot be asked
    let manager = a_quickly_probing_manager();
    let target = ASwitchableTarget::unreachable();

    // When a watcher takes it over
    manager
        .watch_detached("session-1", "main", "tddy-session-1", target, "user")
        .await;

    // Then the session is held unreachable, and is not live
    until_it_reads(&manager, "session-1", (false, true)).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_unreachable_session_turns_live_once_its_target_answers_alive() {
    // Given a session held unreachable
    let manager = a_quickly_probing_manager();
    let target = ASwitchableTarget::unreachable();
    manager
        .watch_detached(
            "session-1",
            "main",
            "tddy-session-1",
            target.clone(),
            "user",
        )
        .await;
    until_it_reads(&manager, "session-1", (false, true)).await;

    // When its target answers that the tmux session lives
    target.answers_again();

    // Then it is live, and no longer unreachable
    until_it_reads(&manager, "session-1", (true, false)).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_live_session_turns_unreachable_when_its_target_stops_answering() {
    // Given a session held live by a watcher whose target answers alive
    let manager = a_quickly_probing_manager();
    let target = ASwitchableTarget::unreachable();
    target.answers_again();
    manager
        .watch_detached(
            "session-1",
            "main",
            "tddy-session-1",
            target.clone(),
            "user",
        )
        .await;
    until_it_reads(&manager, "session-1", (true, false)).await;

    // When its target stops answering
    target.stops_answering();

    // Then it is unreachable, and no longer live — however long that lasts
    until_it_reads(&manager, "session-1", (false, true)).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_client_that_drops_while_its_target_cannot_be_asked_leaves_its_session_unreachable_not_live(
) {
    // Given a tmux-run main — the local client of an agent on a target that cannot be asked
    let worktree = tempfile::tempdir().unwrap();
    let manager = a_quickly_probing_manager();
    let user = std::env::var("USER").expect("USER names the OS user running the test");
    manager
        .spawn_rendered_client_main(
            "session-1",
            ClientMain {
                session_type: "claude-cli".to_string(),
                worktree_path: worktree.path().to_path_buf(),
                model: String::new(),
                argv: vec!["sleep".to_string(), "300".to_string()],
                env: vec![("PATH".to_string(), std::env::var("PATH").unwrap())],
                os_user: None,
                on_exit: None,
                exit_code_in_output: None,
                tmux_run: TmuxRun::with_location(
                    Some("tddy-session-1"),
                    Some(&user),
                    Some(ASwitchableTarget::unreachable()),
                ),
            },
        )
        .await
        .expect("the client main spawned");

    // When its client drops, as a lost connection drops it
    let pid = manager
        .get("session-1")
        .await
        .expect("the main is registered")
        .pid;
    // SAFETY: a plain kill(2) of the client this test spawned.
    unsafe { libc::kill(pid as i32, libc::SIGKILL) };

    // Then the session is held unreachable, not live — its agent may run, nobody can tell
    until_it_reads(&manager, "session-1", (false, true)).await;
}
