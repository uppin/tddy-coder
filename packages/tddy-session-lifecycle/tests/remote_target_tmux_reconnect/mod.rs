//! Acceptance: a target tmux session stays live when its transport drops and re-attaches on
//! view (`#target-reconnect` 2/3) — the client exit is classified by probing the tmux session
//! **on the target**, a detach watcher holds the session while it lives, and the first stream
//! attaches a new transport client (`attach-session`, never a relaunch).
//!
//! A module of `remote_target_session_acceptance`: the real daemon, and the stand-in ssh target
//! whose tmux is this host's binary on the target's own socket directory.

use std::time::Duration;

use pretty_assertions::assert_eq;
use tddy_core::session_metadata::read_session_metadata_on;
use tddy_rpc::{Code, Request};
use tddy_service_interface::proto::session::{
    ListSessionsRequest, ResumeSessionRequest, SessionService as SessionServiceTrait,
};
use tddy_terminal_rpc::TerminalSessionServiceImpl;
use tddy_terminal_rpc_interface::proto::terminal_session::StreamReplayMode;
use tddy_terminal_rpc_interface::proto::terminal_session::{
    StreamTerminalOutputRequest, TerminalSessionService as TerminalSessionServiceTrait,
};
use tddy_testing_commons::wait::{eventually, eventually_awaiting};

use super::cli_harness_support::{current_os_user, VALID_TOKEN};
use super::{
    a_daemon_with_a_reachable_target, a_start_on_the_target, a_tmux_start_on_the_target,
    tmux_session_of, ADaemonWithATarget, OBSERVE,
};

const MAIN: &str = "main";
/// Longer than two watcher intervals of a default manager (10 s), for a gone tmux to be seen.
const WATCH: Duration = Duration::from_secs(45);

impl ADaemonWithATarget {
    /// Whether `session_id` lists active on this daemon.
    async fn is_listed_active(&self, session_id: &str) -> bool {
        self.service
            .list_sessions(Request::direct(ListSessionsRequest {
                session_token: VALID_TOKEN.to_string(),
                include_peers: false,
                include_starts: false,
            }))
            .await
            .expect("the sessions are listed")
            .into_inner()
            .sessions
            .into_iter()
            .find(|entry| entry.session_id == session_id)
            .is_some_and(|entry| entry.is_active)
    }

    /// The local client of `session_id`'s main ends, as a dropped connection ends it: its
    /// process is killed and nothing is sent to the target.
    async fn the_main_client_drops(&self, session_id: &str) {
        let pid = self
            .manager
            .get(session_id)
            .await
            .expect("a main terminal is registered")
            .pid;
        // SAFETY: a plain kill(2) of the local client this test's daemon spawned.
        unsafe { libc::kill(pid as i32, libc::SIGKILL) };
        self.the_terminal_has_ended(session_id).await;
    }

    /// A client's first stream of `session_id`'s main terminal.
    async fn first_stream_of_the_main(&self, session_id: &str) -> Result<(), tddy_rpc::Status> {
        TerminalSessionServiceImpl::new(self.service.terminal_session_ports())
            .stream_terminal_output(Request::direct(StreamTerminalOutputRequest {
                session_token: VALID_TOKEN.to_string(),
                session_id: session_id.to_string(),
                terminal_id: MAIN.to_string(),
                initial_cols: 0,
                initial_rows: 0,
                mode: StreamReplayMode::Tail as i32,
                from_offset: 0,
                control_token: String::new(),
            }))
            .await
            .map(|_| ())
    }
}

#[tokio::test]
#[serial_test::serial]
async fn a_target_start_records_its_owner_subject() {
    // Given a tmux run started on the target by the test's caller
    let daemon = a_daemon_with_a_reachable_target();
    let session_id = daemon
        .start(a_tmux_start_on_the_target())
        .await
        .expect("a tmux start on a target succeeds");

    // Then the record names who reached the target, for a caller-less re-attach (D3)
    let metadata =
        read_session_metadata_on(&tddy_fs_testing::DiskFs, &daemon.session_dir(&session_id))
            .expect("metadata");
    assert_eq!(
        metadata.owner_subject.as_deref(),
        Some(current_os_user().as_str())
    );
}

#[tokio::test]
#[serial_test::serial]
async fn a_target_session_stays_live_when_its_transport_client_drops() {
    // Given a tmux run on the target
    let daemon = a_daemon_with_a_reachable_target();
    let session_id = daemon
        .start(a_tmux_start_on_the_target())
        .await
        .expect("a tmux start on a target succeeds");
    let agent = daemon.the_agent_on_the_target(&session_id).await;

    // When its transport client drops
    daemon.the_main_client_drops(&session_id).await;

    // Then the session still lists active, its agent and tmux session on the target untouched
    eventually_awaiting("the dropped session to list active", OBSERVE, || async {
        daemon
            .is_listed_active(&session_id)
            .await
            .then_some(())
            .ok_or_else(|| "the session no longer lists active".to_string())
    })
    .await;
    assert_eq!(
        (
            daemon.manager.get(&session_id).await.is_none(),
            agent.is_alive(),
            daemon
                .target
                .has_tmux_session(&tmux_session_of(&session_id)),
        ),
        (true, true, true)
    );
}

#[tokio::test]
#[serial_test::serial]
async fn the_first_stream_reattaches_a_dropped_target_main_without_relaunching() {
    // Given a tmux run on the target whose transport client dropped
    let daemon = a_daemon_with_a_reachable_target();
    let session_id = daemon
        .start(a_tmux_start_on_the_target())
        .await
        .expect("a tmux start on a target succeeds");
    let agent = daemon.the_agent_on_the_target(&session_id).await;
    daemon.the_main_client_drops(&session_id).await;

    // When the main is first streamed
    let streamed = daemon.first_stream_of_the_main(&session_id).await;

    // Then exactly one new client attaches to the same agent: no relaunch, same pane pid
    eventually_awaiting("the main to be re-attached", OBSERVE, || async {
        daemon
            .manager
            .get(&session_id)
            .await
            .map(|_| ())
            .ok_or_else(|| "no main terminal is registered".to_string())
    })
    .await;
    let runs = daemon.agent_runs();
    assert_eq!(
        (
            streamed.map_err(|status| status.message().to_string()),
            runs.len(),
            runs.first().map(|run| run.pid),
            daemon
                .target
                .has_tmux_session(&tmux_session_of(&session_id)),
        ),
        (Ok(()), 1, Some(agent.pid), true)
    );
}

#[tokio::test]
#[serial_test::serial]
async fn a_dropped_target_agent_tab_is_held_by_a_watcher() {
    // Given a [target, tmux, agent] tab of a session on the target
    let daemon = a_daemon_with_a_reachable_target();
    let session_id = daemon.a_session_on_the_target().await;
    daemon.the_agent_on_the_target(&session_id).await;
    let tab = daemon
        .opens_a_tab(&session_id, super::SESSION_TYPE, "", &["target", "tmux"])
        .await
        .expect("an agent-in-tmux tab starts on the target");
    let name = daemon.recorded_tmux_session_of(&session_id, &tab);
    eventually(
        "the tab's tmux session to live on the target",
        OBSERVE,
        || {
            daemon
                .target
                .has_tmux_session(&name)
                .then_some(())
                .ok_or_else(|| format!("tmux session {name} is not there yet"))
        },
    )
    .await;

    // When the tab's local client is killed, as a dropped connection kills it
    let pid = daemon
        .manager
        .get_terminal(&session_id, &tab)
        .await
        .expect("the tab is registered")
        .pid;
    // SAFETY: a plain kill(2) of the tab's local client this test's daemon spawned.
    unsafe { libc::kill(pid as i32, libc::SIGKILL) };
    eventually_awaiting("the tab's terminal to be gone", OBSERVE, || async {
        daemon
            .manager
            .get_terminal(&session_id, &tab)
            .await
            .is_none()
            .then_some(())
            .ok_or_else(|| "the tab is still registered".to_string())
    })
    .await;

    // Then its tmux session and agent live on the target, and the session stays live
    assert_eq!(
        (
            daemon.target.has_tmux_session(&name),
            daemon.is_listed_active(&session_id).await,
        ),
        (true, true)
    );
}

#[tokio::test]
#[serial_test::serial]
async fn a_reattached_target_main_restarts_its_hook_log_follower() {
    // Given a tmux run on the target whose transport client dropped and was re-attached
    let daemon = a_daemon_with_a_reachable_target();
    let session_id = daemon
        .start(a_tmux_start_on_the_target())
        .await
        .expect("a tmux start on a target succeeds");
    daemon.the_agent_on_the_target(&session_id).await;
    daemon.the_main_client_drops(&session_id).await;
    daemon
        .first_stream_of_the_main(&session_id)
        .await
        .expect("the first stream re-attaches");
    eventually_awaiting("the main to be re-attached", OBSERVE, || async {
        daemon
            .manager
            .get(&session_id)
            .await
            .map(|_| ())
            .ok_or_else(|| "no main terminal is registered".to_string())
    })
    .await;

    // When a hook line is appended on the target after the re-attach — the follower was kept
    // with the tmux session, not with the client, so nothing needs restarting for it to be read
    let metadata =
        read_session_metadata_on(&tddy_fs_testing::DiskFs, &daemon.session_dir(&session_id))
            .expect("metadata");
    let token = metadata
        .hook_token
        .expect("the start recorded a hook token");
    let hook_log = daemon.target.hook_log_of(&session_id);
    let mut contents = std::fs::read_to_string(&hook_log).unwrap_or_default();
    contents.push_str(&format!("UserPromptSubmit\t{token}\t{{}}\n"));
    std::fs::write(&hook_log, contents).expect("the hook line is appended");

    // Then the follower reads it: the session's activity moves on
    eventually_awaiting("the hook to be read after re-attach", OBSERVE, || async {
        let status =
            read_session_metadata_on(&tddy_fs_testing::DiskFs, &daemon.session_dir(&session_id))
                .ok()
                .and_then(|metadata| metadata.activity_status);
        match status.as_deref() {
            Some("Running") => Ok(()),
            other => Err(format!("the session's activity so far: {other:?}")),
        }
    })
    .await;
}

#[tokio::test]
#[serial_test::serial]
async fn a_target_session_whose_tmux_ended_while_detached_ends() {
    // Given a tmux run on the target whose transport client dropped
    let daemon = a_daemon_with_a_reachable_target();
    let session_id = daemon
        .start(a_tmux_start_on_the_target())
        .await
        .expect("a tmux start on a target succeeds");
    let _agent = daemon.the_agent_on_the_target(&session_id).await;
    daemon.the_main_client_drops(&session_id).await;
    let mut ends = daemon.manager.agent_ends();

    // When its tmux session ends on the target while detached
    let killed = daemon.target.tmux(&[
        "kill-session",
        "-t",
        &format!("={}", tmux_session_of(&session_id)),
    ]);
    assert!(killed.status.success(), "the tmux session is killed");

    // Then the watcher sees it gone: the session lists inactive and the agent end is announced
    // with no exit code
    eventually_awaiting("the session to list inactive", WATCH, || async {
        (!daemon.is_listed_active(&session_id).await)
            .then_some(())
            .ok_or_else(|| "the session still lists active".to_string())
    })
    .await;
    let end = tokio::time::timeout(WATCH, ends.recv())
        .await
        .expect("the agent end is announced")
        .expect("the channel is open");
    assert_eq!(
        (end.session_id.as_str(), end.exit_code),
        (session_id.as_str(), None)
    );
}

// ---------------------------------------------------------------------------
// Daemon-start re-attach of target chains (`#target-reconnect` 3/3)
// ---------------------------------------------------------------------------

use std::path::PathBuf;
use std::sync::Arc;

use tddy_agent_launch::tab_target_shell::{TabTarget, TabTargetShell};
use tddy_cli_sessions::cli_session_manager::CliSessionManager;
use tddy_core::tab_roster::{LaunchNode, TabEntry, TabRoster};
use tddy_host_roster_api::api::launch_scripts::CachedLaunchScripts;
use tddy_rpc::Status;
use tddy_session_lifecycle::connection_service::DaemonSessionHost;
use tddy_session_lifecycle::test_util::NoCachedLaunchScripts;

use super::cli_harness_support::{a_daemon_config, coding_agents_over};

type SessionsBaseResolver = Arc<dyn Fn(&str) -> Option<PathBuf> + Send + Sync>;
type UserResolver = Arc<dyn Fn(&str) -> Option<String> + Send + Sync>;

include!("../host_git/fixture.rs");

/// Shells that refuse every target with `reason` (a locked vault, an unreachable target).
struct RefusingShells {
    reason: String,
}

impl TabTargetShell for RefusingShells {
    fn target_of(
        &self,
        _session_dir: &std::path::Path,
        _subject: &str,
    ) -> Result<TabTarget, Status> {
        Err(Status::failed_precondition(self.reason.clone()))
    }
}

impl ADaemonWithATarget {
    /// A fresh daemon over this daemon's sessions directory, as a restart stands for: no
    /// terminals registered, the same records and the same target.
    fn a_fresh_daemon(&self) -> (Arc<DaemonSessionHost>, Arc<CliSessionManager>) {
        self.a_fresh_daemon_with(None)
    }

    /// [`Self::a_fresh_daemon`], resolving targets through `shells` when given.
    fn a_fresh_daemon_with(
        &self,
        shells: Option<Arc<dyn TabTargetShell>>,
    ) -> (Arc<DaemonSessionHost>, Arc<CliSessionManager>) {
        self.a_fresh_daemon_built(shells, Some(Arc::new(NoCachedLaunchScripts)))
    }

    /// [`Self::a_fresh_daemon`], on a host that was given no launch scripts.
    fn a_fresh_daemon_with_no_launch_scripts(
        &self,
    ) -> (Arc<DaemonSessionHost>, Arc<CliSessionManager>) {
        self.a_fresh_daemon_built(None, None)
    }

    fn a_fresh_daemon_built(
        &self,
        shells: Option<Arc<dyn TabTargetShell>>,
        launch_scripts: Option<Arc<dyn CachedLaunchScripts>>,
    ) -> (Arc<DaemonSessionHost>, Arc<CliSessionManager>) {
        // The daemon that restarts is gone: nothing of it still listens on its agent-tool sockets,
        // as a restart leaves none (the tmux fixture's `restarted` does the same).
        self.service.agent_tool_sockets().stop_serving();
        let manager = Arc::new(CliSessionManager::new(tddy_fs_testing::disk_fs()));
        let config = a_daemon_config();
        let sessions_base = self.sessions_base.clone();
        let resolver_base = sessions_base.clone();
        let sessions_base_resolver: SessionsBaseResolver =
            Arc::new(move |_| Some(resolver_base.clone()));
        let user = current_os_user();
        let user_resolver: UserResolver = Arc::new(move |token| {
            (token == super::cli_harness_support::VALID_TOKEN).then(|| user.clone())
        });
        let mut host = DaemonSessionHost::new(
            tddy_fs_testing::disk_fs(),
            config.clone(),
            sessions_base_resolver,
            sessions_base,
            user_resolver,
            None,
            tddy_spawn::supervisor_client::SpawnBackendChoice::ForkedWorker,
            tddy_session_lifecycle::peer_routing::PeerRouting::local_only(&config),
            Arc::new(tddy_daemon_kernel::operator_channel::NoOperatorChannel),
            Arc::clone(&manager),
            coding_agents_over(&self.sessions_base),
            tddy_session_lifecycle_testing::a_host_assembly(),
        )
        .with_session_files(std::sync::Arc::new(
            tddy_session_lifecycle::test_util::NoContextDocuments,
        ))
        .with_harness_profiles(std::sync::Arc::new(
            tddy_discovery_api::api::harness_profile::DirectoryHarnessProfiles,
        ))
        .with_host_git(suite_host_git())
        .with_key_settler(Arc::new(tddy_ssh_key::SshKeyLoader));
        if let Some(launch_scripts) = launch_scripts {
            host = host.with_launch_scripts(launch_scripts);
        }
        if let Some(shells) = shells {
            host = host.with_tab_target_shell(shells);
        }
        let host = Arc::new(host);
        host.install_sandbox_rpc_bridge();
        (host, manager)
    }

    /// How live `session_id` lists on `host` (`#live-truth` 3/5).
    async fn liveness_on(
        host: &DaemonSessionHost,
        session_id: &str,
    ) -> tddy_service_interface::proto::session::SessionLiveness {
        use tddy_service_interface::proto::session::SessionService as _;
        host.list_sessions(Request::direct(ListSessionsRequest {
            session_token: super::cli_harness_support::VALID_TOKEN.to_string(),
            include_peers: false,
            include_starts: false,
        }))
        .await
        .expect("the sessions are listed")
        .into_inner()
        .sessions
        .into_iter()
        .find(|entry| entry.session_id == session_id)
        .map(|entry| entry.liveness())
        .unwrap_or_default()
    }

    /// Whether `session_id` lists active on `host`.
    async fn is_listed_active_on(host: &DaemonSessionHost, session_id: &str) -> bool {
        use tddy_service_interface::proto::session::SessionService as _;
        host.list_sessions(Request::direct(ListSessionsRequest {
            session_token: super::cli_harness_support::VALID_TOKEN.to_string(),
            include_peers: false,
            include_starts: false,
        }))
        .await
        .expect("the sessions are listed")
        .into_inner()
        .sessions
        .into_iter()
        .find(|entry| entry.session_id == session_id)
        .is_some_and(|entry| entry.is_active)
    }
}

#[tokio::test]
#[serial_test::serial]
async fn daemon_start_reattaches_a_live_target_main() {
    // Given a tmux run on the target whose client is gone, as a daemon that went away leaves it
    let daemon = a_daemon_with_a_reachable_target();
    let session_id = daemon
        .start(a_tmux_start_on_the_target())
        .await
        .expect("a tmux start on a target succeeds");
    let agent = daemon.the_agent_on_the_target(&session_id).await;
    daemon.the_main_client_drops(&session_id).await;
    let (fresh, fresh_manager) = daemon.a_fresh_daemon();

    // When the fresh daemon re-attaches live tmux tabs at startup
    let report = fresh.reattach_live_tmux_tabs().await;

    // Then the main is re-attached to the same tmux session, its agent not relaunched
    assert_eq!(
        (
            report.reattached.contains(
                &tddy_session_lifecycle::connection_service::ReattachedTab {
                    session_id: session_id.clone(),
                    terminal_id: MAIN.to_string(),
                    tmux_session: tmux_session_of(&session_id),
                }
            ),
            fresh_manager.get(&session_id).await.is_some(),
            daemon.agent_runs().len(),
            agent.is_alive(),
        ),
        (true, true, 1, true)
    );
}

#[tokio::test]
#[serial_test::serial]
async fn daemon_start_reattaches_a_live_target_agent_tab() {
    // Given a [target, tmux, agent] tab whose local client is gone, its tmux session living on
    let daemon = a_daemon_with_a_reachable_target();
    let session_id = daemon.a_session_on_the_target().await;
    daemon.the_agent_on_the_target(&session_id).await;
    let tab = daemon
        .opens_a_tab(&session_id, super::SESSION_TYPE, "", &["target", "tmux"])
        .await
        .expect("an agent-in-tmux tab starts on the target");
    let name = daemon.recorded_tmux_session_of(&session_id, &tab);
    eventually(
        "the tab's tmux session to live on the target",
        OBSERVE,
        || {
            daemon
                .target
                .has_tmux_session(&name)
                .then_some(())
                .ok_or_else(|| format!("tmux session {name} is not there yet"))
        },
    )
    .await;
    let pid = daemon
        .manager
        .get_terminal(&session_id, &tab)
        .await
        .expect("the tab is registered")
        .pid;
    // SAFETY: a plain kill(2) of the tab's local client this test's daemon spawned.
    unsafe { libc::kill(pid as i32, libc::SIGKILL) };
    eventually_awaiting("the tab's terminal to be gone", OBSERVE, || async {
        daemon
            .manager
            .get_terminal(&session_id, &tab)
            .await
            .is_none()
            .then_some(())
            .ok_or_else(|| "the tab is still registered".to_string())
    })
    .await;
    let (fresh, fresh_manager) = daemon.a_fresh_daemon();

    // When the fresh daemon re-attaches at startup
    let report = fresh.reattach_live_tmux_tabs().await;

    // Then the tab is re-attached to its tmux session on the target, not relaunched
    assert_eq!(
        (
            report.reattached.contains(
                &tddy_session_lifecycle::connection_service::ReattachedTab {
                    session_id: session_id.clone(),
                    terminal_id: tab.clone(),
                    tmux_session: name.clone(),
                }
            ),
            fresh_manager
                .get_terminal(&session_id, &tab)
                .await
                .is_some(),
            daemon.target.has_tmux_session(&name),
        ),
        (true, true, true),
        "report: {report:?}; tmux sessions on target: {:?}",
        daemon.target.tmux(&["list-sessions"]).stdout
    );
}

#[tokio::test]
#[serial_test::serial]
async fn daemon_start_leaves_an_unreachable_target_and_watches_it() {
    // Given a tmux run on the target whose client is gone
    let daemon = a_daemon_with_a_reachable_target();
    let session_id = daemon
        .start(a_tmux_start_on_the_target())
        .await
        .expect("a tmux start on a target succeeds");
    daemon.the_agent_on_the_target(&session_id).await;
    daemon.the_main_client_drops(&session_id).await;

    // When a fresh daemon whose target cannot be reached re-attaches at startup
    let shells: Arc<dyn TabTargetShell> = Arc::new(RefusingShells {
        reason: "the stand-in target cannot be reached: ssh: connect failed".to_string(),
    });
    let (fresh, _fresh_manager) = daemon.a_fresh_daemon_with(Some(shells));
    let report = fresh.reattach_live_tmux_tabs().await;

    // Then the main is left naming the unreachability, and a watcher holds the session unreachable —
    // listed not active (`#live-truth` 3/5: "cannot be asked" is never live)
    let left_reason = report
        .left
        .iter()
        .find(|tab| tab.session_id == session_id && tab.terminal_id == MAIN)
        .map(|tab| tab.reason.clone())
        .unwrap_or_default();
    assert_eq!(
        (
            report
                .reattached
                .iter()
                .any(|tab| tab.session_id == session_id),
            left_reason.contains("could not be reached"),
            ADaemonWithATarget::is_listed_active_on(&fresh, &session_id).await,
            ADaemonWithATarget::liveness_on(&fresh, &session_id).await,
        ),
        (
            false,
            true,
            false,
            tddy_service_interface::proto::session::SessionLiveness::Unreachable
        ),
        "left: {left_reason:?}"
    );

    // And when the target is reachable again, a fresh daemon re-attaches it
    let (reachable, reachable_manager) = daemon.a_fresh_daemon();
    let report = reachable.reattach_live_tmux_tabs().await;
    assert_eq!(
        (
            report.reattached.contains(
                &tddy_session_lifecycle::connection_service::ReattachedTab {
                    session_id: session_id.clone(),
                    terminal_id: MAIN.to_string(),
                    tmux_session: tmux_session_of(&session_id),
                }
            ),
            reachable_manager.get(&session_id).await.is_some(),
        ),
        (true, true)
    );
}

#[tokio::test]
#[serial_test::serial]
async fn daemon_start_leaves_a_pre_subject_target_session_for_resume() {
    // Given a tmux run on the target recorded before owner subjects were kept
    let daemon = a_daemon_with_a_reachable_target();
    let session_id = daemon
        .start(a_tmux_start_on_the_target())
        .await
        .expect("a tmux start on a target succeeds");
    daemon.the_agent_on_the_target(&session_id).await;
    daemon.the_main_client_drops(&session_id).await;
    let session_dir = daemon.session_dir(&session_id);
    let mut metadata =
        read_session_metadata_on(&tddy_fs_testing::DiskFs, &session_dir).expect("metadata reads");
    metadata.owner_subject = None;
    tddy_core::session_metadata::write_session_metadata_on(
        &tddy_fs_testing::DiskFs,
        &session_dir,
        &metadata,
    )
    .expect("metadata writes");
    let (fresh, _fresh_manager) = daemon.a_fresh_daemon();

    // When the fresh daemon re-attaches at startup
    let report = fresh.reattach_live_tmux_tabs().await;

    // Then the main is left for Resume, naming the missing owner subject
    let left_reason = report
        .left
        .iter()
        .find(|tab| tab.session_id == session_id && tab.terminal_id == MAIN)
        .map(|tab| tab.reason.clone())
        .unwrap_or_default();
    assert_eq!(
        (
            report
                .reattached
                .iter()
                .any(|tab| tab.session_id == session_id),
            left_reason.contains("records no owner subject"),
        ),
        (false, true),
        "left: {left_reason:?}"
    );
}

#[tokio::test]
#[serial_test::serial]
async fn daemon_start_never_attaches_a_persons_tmux_on_the_target() {
    // Given a session on the target whose roster records a person's own tmux there
    let daemon = a_daemon_with_a_reachable_target();
    let session_id = daemon.a_session_on_the_target().await;
    daemon.the_agent_on_the_target(&session_id).await;
    daemon.stop(&session_id).await;
    let os_user = current_os_user();
    tddy_core::tab_roster::write_tab_roster_on(
        &tddy_fs_testing::DiskFs,
        &daemon.session_dir(&session_id),
        &TabRoster {
            tabs: vec![TabEntry::new(
                "019b-persons-tmux",
                vec![
                    LaunchNode::target(),
                    LaunchNode::tmux_attach("work", &os_user),
                ],
            )],
            ..Default::default()
        },
    )
    .expect("the roster is written");
    let (fresh, _fresh_manager) = daemon.a_fresh_daemon();

    // When the fresh daemon re-attaches at startup
    let report = fresh.reattach_live_tmux_tabs().await;

    // Then the person's tmux tab is never re-attached
    assert!(
        !report
            .reattached
            .iter()
            .any(|tab| tab.terminal_id == "019b-persons-tmux"),
        "reattached: {:?}",
        report.reattached
    );
}

#[tokio::test]
#[serial_test::serial]
async fn daemon_start_leaves_a_target_whose_owner_vault_is_locked() {
    // Given a tmux run on the target whose client is gone
    let daemon = a_daemon_with_a_reachable_target();
    let session_id = daemon
        .start(a_tmux_start_on_the_target())
        .await
        .expect("a tmux start on a target succeeds");
    daemon.the_agent_on_the_target(&session_id).await;
    daemon.the_main_client_drops(&session_id).await;

    // When a fresh daemon whose owner's vault is locked re-attaches at startup
    let shells: Arc<dyn TabTargetShell> = Arc::new(RefusingShells {
        reason: format!(
            "the Coder vault of {} is locked; unlock it",
            current_os_user()
        ),
    });
    let (fresh, _fresh_manager) = daemon.a_fresh_daemon_with(Some(shells));
    let report = fresh.reattach_live_tmux_tabs().await;

    // Then the main is left naming the locked vault
    let left_reason = report
        .left
        .iter()
        .find(|tab| tab.session_id == session_id && tab.terminal_id == MAIN)
        .map(|tab| tab.reason.clone())
        .unwrap_or_default();
    assert_eq!(
        (
            report
                .reattached
                .iter()
                .any(|tab| tab.session_id == session_id),
            left_reason.contains("locked"),
        ),
        (false, true),
        "left: {left_reason:?}"
    );
}

#[tokio::test]
#[serial_test::serial]
async fn daemon_start_restarts_the_hook_log_follower_of_a_reattached_target_main() {
    // Given a tmux run on the target re-attached by a fresh daemon at startup
    let daemon = a_daemon_with_a_reachable_target();
    let session_id = daemon
        .start(a_tmux_start_on_the_target())
        .await
        .expect("a tmux start on a target succeeds");
    daemon.the_agent_on_the_target(&session_id).await;
    daemon.the_main_client_drops(&session_id).await;
    let (fresh, _fresh_manager) = daemon.a_fresh_daemon();
    let report = fresh.reattach_live_tmux_tabs().await;
    assert!(
        report
            .reattached
            .iter()
            .any(|tab| tab.session_id == session_id && tab.terminal_id == MAIN),
        "the main is re-attached: {report:?}"
    );

    // When a hook line is appended on the target after the startup re-attach
    let metadata =
        read_session_metadata_on(&tddy_fs_testing::DiskFs, &daemon.session_dir(&session_id))
            .expect("metadata");
    let token = metadata
        .hook_token
        .expect("the start recorded a hook token");
    let hook_log = daemon.target.hook_log_of(&session_id);
    let mut contents = std::fs::read_to_string(&hook_log).unwrap_or_default();
    contents.push_str(&format!("UserPromptSubmit\t{token}\t{{}}\n"));
    std::fs::write(&hook_log, contents).expect("the hook line is appended");

    // Then the restarted follower reads it: the session's activity moves on
    eventually_awaiting(
        "the hook to be read after startup re-attach",
        OBSERVE,
        || async {
            let status = read_session_metadata_on(
                &tddy_fs_testing::DiskFs,
                &daemon.session_dir(&session_id),
            )
            .ok()
            .and_then(|metadata| metadata.activity_status);
            match status.as_deref() {
                Some("Running") => Ok(()),
                other => Err(format!("the session's activity so far: {other:?}")),
            }
        },
    )
    .await;
}

/// What a fresh daemon's startup pass reports for `session_id`'s main: re-attached, or left with
/// its reason.
fn the_mains_startup_outcome(
    report: &tddy_session_lifecycle::connection_service::ReattachReport,
    session_id: &str,
) -> String {
    if report
        .reattached
        .iter()
        .any(|tab| tab.session_id == session_id && tab.terminal_id == MAIN)
    {
        return "re-attached".to_string();
    }
    report
        .left
        .iter()
        .find(|tab| tab.session_id == session_id && tab.terminal_id == MAIN)
        .map(|tab| tab.reason.clone())
        .unwrap_or_else(|| "not reported".to_string())
}

#[tokio::test]
#[serial_test::serial]
async fn daemon_start_does_not_probe_a_target_session_recorded_ended() {
    // Given a target session whose agent's end was recorded before the daemon went away
    let daemon = a_daemon_with_a_reachable_target();
    let session_id = daemon
        .start(a_tmux_start_on_the_target())
        .await
        .expect("a tmux start on a target succeeds");
    daemon.the_agent_on_the_target(&session_id).await;
    daemon.the_main_client_drops(&session_id).await;
    tddy_core::agent_run_record::record_agent_ended_on(
        &tddy_fs_testing::DiskFs,
        &daemon.session_dir(&session_id),
        "exit code 0",
    )
    .unwrap();

    // When a fresh daemon whose target cannot be reached re-attaches at startup
    let shells: Arc<dyn TabTargetShell> = Arc::new(RefusingShells {
        reason: "the stand-in target cannot be reached: ssh: connect failed".to_string(),
    });
    let (fresh, fresh_manager) = daemon.a_fresh_daemon_with(Some(shells));
    let report = fresh.reattach_live_tmux_tabs().await;

    // Then the main is left as ended without asking the target, and nothing holds it live
    assert_eq!(
        (
            the_mains_startup_outcome(&report, &session_id),
            fresh_manager
                .live_agent_sessions()
                .await
                .contains(&session_id),
        ),
        ("its agent is recorded as ended".to_string(), false)
    );
}

#[tokio::test]
#[serial_test::serial]
async fn daemon_start_does_not_probe_a_closed_target_session() {
    // Given a target session a close removed the worktree of
    let daemon = a_daemon_with_a_reachable_target();
    let session_id = daemon
        .start(a_tmux_start_on_the_target())
        .await
        .expect("a tmux start on a target succeeds");
    daemon.the_agent_on_the_target(&session_id).await;
    daemon.the_main_client_drops(&session_id).await;
    tddy_worktree_service_rules::removed_marker::record_worktree_removed_on(
        &tddy_fs_testing::DiskFs,
        &daemon.session_dir(&session_id),
    )
    .unwrap();

    // When a fresh daemon whose target cannot be reached re-attaches at startup
    let shells: Arc<dyn TabTargetShell> = Arc::new(RefusingShells {
        reason: "the stand-in target cannot be reached: ssh: connect failed".to_string(),
    });
    let (fresh, fresh_manager) = daemon.a_fresh_daemon_with(Some(shells));
    let report = fresh.reattach_live_tmux_tabs().await;

    // Then the main is left as closed without asking the target, and nothing holds it live
    assert_eq!(
        (
            the_mains_startup_outcome(&report, &session_id),
            fresh_manager
                .live_agent_sessions()
                .await
                .contains(&session_id),
        ),
        ("it was closed".to_string(), false)
    );
}

#[tokio::test]
#[serial_test::serial]
async fn daemon_start_reattaches_a_target_session_recorded_running() {
    // Given a target session recorded running, its client gone, its agent alive on the target
    let daemon = a_daemon_with_a_reachable_target();
    let session_id = daemon
        .start(a_tmux_start_on_the_target())
        .await
        .expect("a tmux start on a target succeeds");
    daemon.the_agent_on_the_target(&session_id).await;
    daemon.the_main_client_drops(&session_id).await;
    tddy_core::agent_run_record::record_agent_running_on(
        &tddy_fs_testing::DiskFs,
        &daemon.session_dir(&session_id),
    )
    .unwrap();

    // When a fresh daemon re-attaches at startup
    let (fresh, _fresh_manager) = daemon.a_fresh_daemon();
    let report = fresh.reattach_live_tmux_tabs().await;

    // Then the running session is re-attached as before the record existed
    assert_eq!(
        the_mains_startup_outcome(&report, &session_id),
        "re-attached".to_string()
    );
}

#[tokio::test]
#[serial_test::serial]
async fn a_streamed_resume_of_a_target_session_reports_each_remote_call_it_ran() {
    use futures_util::StreamExt;
    use tddy_service_interface::proto::session::resume_session_event::Event;
    // Given a target session whose daemon went away and whose tmux session on the target is gone
    let daemon = a_daemon_with_a_reachable_target();
    let session_id = daemon
        .start(a_tmux_start_on_the_target())
        .await
        .expect("a tmux start on a target succeeds");
    daemon.the_agent_on_the_target(&session_id).await;
    daemon.the_main_client_drops(&session_id).await;
    let name = tmux_session_of(&session_id);
    assert!(daemon
        .target
        .tmux(&["kill-session", "-t", &name])
        .status
        .success());
    let (fresh, _fresh_manager) = daemon.a_fresh_daemon();

    // When it is resumed as a stream
    let mut stream = fresh
        .stream_resume_session(Request::direct(
            tddy_service_interface::proto::session::StreamResumeSessionRequest {
                session_token: VALID_TOKEN.to_string(),
                session_id: session_id.clone(),
                mode: tddy_service_interface::proto::session::ResumeMode::Resume as i32,
                legacy_connect: false,
            },
        ))
        .await
        .expect("StreamResumeSession starts")
        .into_inner();
    let mut remote_calls = 0;
    let mut result = None;
    while let Some(event) = stream.next().await {
        match event.expect("the streamed resume succeeds").event {
            Some(Event::RemoteCall(_)) => remote_calls += 1,
            Some(Event::Result(done)) => result = Some(done.session_id),
            _ => {}
        }
    }

    // Then every command it ran on the target was reported, before the resumed session
    assert!(
        remote_calls > 0,
        "a target resume reports the commands it ran there"
    );
    assert_eq!(result, Some(session_id));
}

#[tokio::test]
#[serial_test::serial]
async fn a_restarted_daemon_lists_a_session_recorded_running_that_nothing_holds_as_was_live() {
    // Given a target session recorded running whose tmux session on the target is gone, so
    // nothing re-attaches it
    let daemon = a_daemon_with_a_reachable_target();
    let session_id = daemon
        .start(a_tmux_start_on_the_target())
        .await
        .expect("a tmux start on a target succeeds");
    daemon.the_agent_on_the_target(&session_id).await;
    daemon.the_main_client_drops(&session_id).await;
    tddy_core::agent_run_record::record_agent_running_on(
        &tddy_fs_testing::DiskFs,
        &daemon.session_dir(&session_id),
    )
    .unwrap();
    let name = tmux_session_of(&session_id);
    assert!(daemon
        .target
        .tmux(&["kill-session", "-t", &name])
        .status
        .success());

    // When a fresh daemon starts and lists it
    let (fresh, _fresh_manager) = daemon.a_fresh_daemon();
    let _report = fresh.reattach_live_tmux_tabs().await;

    // Then it lists as was-live: not active, reactivated on demand
    assert_eq!(
        (
            ADaemonWithATarget::is_listed_active_on(&fresh, &session_id).await,
            ADaemonWithATarget::liveness_on(&fresh, &session_id).await,
        ),
        (
            false,
            tddy_service_interface::proto::session::SessionLiveness::WasLive
        )
    );
}

#[tokio::test]
#[serial_test::serial]
async fn a_start_on_a_target_is_refused_by_a_host_that_was_given_no_launch_scripts() {
    // Given a host that was given no launch scripts
    let daemon = a_daemon_with_a_reachable_target();
    let (host, _manager) = daemon.a_fresh_daemon_with_no_launch_scripts();

    // When a session is started on the target there
    let refused = host
        .start_session(Request::direct(a_start_on_the_target()))
        .await
        .map(|_| ())
        .expect_err("the start is refused");

    // Then the refusal names what the host was not given, and no agent ran
    assert_eq!(refused.code, Code::FailedPrecondition);
    assert!(
        refused
            .message
            .ends_with("this session host was given no launch scripts"),
        "{}",
        refused.message
    );
    assert_eq!(daemon.agent_runs().len(), 0);
}

#[tokio::test]
#[serial_test::serial]
async fn a_resume_on_a_target_is_refused_by_a_host_that_was_given_no_launch_scripts() {
    // Given a stopped target session, and a host that was given no launch scripts
    let daemon = a_daemon_with_a_reachable_target();
    let session_id = daemon.a_session_on_the_target().await;
    daemon.stop(&session_id).await;
    let (host, _manager) = daemon.a_fresh_daemon_with_no_launch_scripts();

    // When the session is resumed there
    let refused = host
        .resume_session(Request::direct(ResumeSessionRequest {
            session_token: VALID_TOKEN.to_string(),
            session_id: session_id.clone(),
            legacy_connect: false,
        }))
        .await
        .map(|_| ())
        .expect_err("the resume is refused");

    // Then the refusal names what the host was not given
    assert_eq!(refused.code, Code::FailedPrecondition);
    assert!(
        refused
            .message
            .ends_with("this session host was given no launch scripts"),
        "{}",
        refused.message
    );
}

// ── every re-attach of a target main follows its hook log ───────────────────────────────────

impl ADaemonWithATarget {
    /// A client's first stream of `session_id`'s main terminal on `host`.
    async fn first_stream_of_the_main_on(
        host: &DaemonSessionHost,
        session_id: &str,
    ) -> Result<(), tddy_rpc::Status> {
        TerminalSessionServiceImpl::new(host.terminal_session_ports())
            .stream_terminal_output(Request::direct(StreamTerminalOutputRequest {
                session_token: VALID_TOKEN.to_string(),
                session_id: session_id.to_string(),
                terminal_id: MAIN.to_string(),
                initial_cols: 0,
                initial_rows: 0,
                mode: StreamReplayMode::Tail as i32,
                from_offset: 0,
                control_token: String::new(),
            }))
            .await
            .map(|_| ())
    }

    /// Waits until `host` follows `session_id`'s hook log.
    async fn follows_the_hook_log_on(host: &DaemonSessionHost, session_id: &str) {
        eventually("the hook log to be followed", OBSERVE, || {
            host.follows_target_hook_log(session_id)
                .then_some(())
                .ok_or_else(|| "no follower reads the session's hook log".to_string())
        })
        .await;
    }
}

/// Shells standing for a vault that is locked until the test opens it, then resolving every
/// target as the daemon's own shells do.
struct AVaultOpenedLater {
    opened: std::sync::atomic::AtomicBool,
    shells: tddy_agent_launch::tab_target_shell::SessionTargetShells,
}

impl TabTargetShell for AVaultOpenedLater {
    fn target_of(&self, session_dir: &std::path::Path, subject: &str) -> Result<TabTarget, Status> {
        if !self.opened.load(std::sync::atomic::Ordering::SeqCst) {
            return Err(Status::failed_precondition(
                "the vault holding this session's Coder account is locked",
            ));
        }
        self.shells.target_of(session_dir, subject)
    }
}

/// 2027-01-01: after a restart, a client's first stream re-attached a Coder target session's main
/// and started no follower of its hook log — its terminal came back, and every hook and
/// `tddy-tools send` message of its agent stayed on the target, silently.
#[tokio::test]
#[serial_test::serial]
async fn a_restarted_daemon_follows_the_hook_log_of_a_target_main_its_first_stream_reattaches() {
    // Given a tmux run on the target whose client is gone, and a fresh daemon that ran no startup
    // pass
    let daemon = a_daemon_with_a_reachable_target();
    let session_id = daemon
        .start(a_tmux_start_on_the_target())
        .await
        .expect("a tmux start on a target succeeds");
    daemon.the_agent_on_the_target(&session_id).await;
    daemon.the_main_client_drops(&session_id).await;
    let (fresh, _fresh_manager) = daemon.a_fresh_daemon();

    // When a client's first stream of the main re-attaches it
    ADaemonWithATarget::first_stream_of_the_main_on(&fresh, &session_id)
        .await
        .expect("the first stream re-attaches");

    // Then the fresh daemon follows the session's hook log
    ADaemonWithATarget::follows_the_hook_log_on(&fresh, &session_id).await;
}

/// 2027-01-01: the startup pass left a Coder target session whose owner's vault was still locked;
/// once the vault was opened, the first stream re-attached its main with no follower.
#[tokio::test]
#[serial_test::serial]
async fn a_target_main_left_at_startup_for_a_locked_vault_is_followed_once_a_stream_reattaches_it()
{
    // Given a fresh daemon whose startup pass left the main for the locked vault
    let daemon = a_daemon_with_a_reachable_target();
    let session_id = daemon
        .start(a_tmux_start_on_the_target())
        .await
        .expect("a tmux start on a target succeeds");
    daemon.the_agent_on_the_target(&session_id).await;
    daemon.the_main_client_drops(&session_id).await;
    let vault = Arc::new(AVaultOpenedLater {
        opened: std::sync::atomic::AtomicBool::new(false),
        shells: tddy_agent_launch::tab_target_shell::SessionTargetShells::new(
            tddy_fs_testing::disk_fs(),
            daemon.service.coder_credentials(),
        ),
    });
    let (fresh, _fresh_manager) =
        daemon.a_fresh_daemon_with(Some(Arc::clone(&vault) as Arc<dyn TabTargetShell>));
    let report = fresh.reattach_live_tmux_tabs().await;
    assert!(
        the_mains_startup_outcome(&report, &session_id).contains("locked"),
        "the startup pass left the main for the vault: {report:?}"
    );

    // When the vault is opened and a client's first stream re-attaches the main
    vault
        .opened
        .store(true, std::sync::atomic::Ordering::SeqCst);
    ADaemonWithATarget::first_stream_of_the_main_on(&fresh, &session_id)
        .await
        .expect("the first stream re-attaches");

    // Then the fresh daemon follows the session's hook log
    ADaemonWithATarget::follows_the_hook_log_on(&fresh, &session_id).await;
}
