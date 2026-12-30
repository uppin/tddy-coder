//! The daemon gives its session host the OS's own agent capturer (`#flat-t4` 40): the host of a
//! `runtime::build` daemon captures an agent that outlives its stop grace, before killing it.
//!
//! A host that was given none refuses every capture and kills the agent all the same, so nothing
//! else of a running daemon would show the capturer missing.

use std::path::Path;

use tddy_daemon::config::DaemonConfig;
use tddy_daemon::runtime::{self, RuntimeOptions};
use tddy_session_lifecycle::test_util::{StandInTemperament, TestDaemon};
use tokio::net::TcpListener;

const SESSION: &str = "captured-at-shutdown";

async fn a_free_tcp_port() -> u16 {
    let listener = TcpListener::bind(("127.0.0.1", 0))
        .await
        .expect("no loopback port was available");
    listener
        .local_addr()
        .expect("the bound listener has no address")
        .port()
}

/// GitHub auth is stubbed: the session host is built only when the runtime has a user resolver.
fn a_daemon_config_with_a_grace_of_one_second(data_dir: &Path, web_port: u16) -> DaemonConfig {
    let yaml = format!(
        r#"
listen:
  web_port: {web_port}
  web_host: 127.0.0.1
tddy_data_dir: {data_dir}
github:
  stub: true
session_stop:
  grace_secs: 1
"#,
        data_dir = data_dir.display(),
    );
    serde_yaml::from_str(&yaml).expect("the config fixture did not parse")
}

/// The record a started session has under `data_dir`.
fn a_recorded_session(data_dir: &Path) -> std::path::PathBuf {
    let session_dir = data_dir.join("sessions").join(SESSION);
    std::fs::create_dir_all(&session_dir).expect("the session dir is created");
    std::fs::write(
        session_dir.join(".session.yaml"),
        format!(
            "session_id: {SESSION}\n\
             project_id: a-project\n\
             created_at: 2026-12-30T00:00:00Z\n\
             updated_at: 2026-12-30T00:00:00Z\n\
             status: active\n\
             session_type: claude-cli\n"
        ),
    )
    .expect("the session metadata is written");
    session_dir
}

#[tokio::test]
async fn an_agent_outliving_its_grace_at_shutdown_is_captured_by_the_daemon() {
    // Given a built daemon whose grace is one second, holding a session whose agent ignores SIGTERM
    let data_dir = tempfile::tempdir().expect("a data directory");
    let session_dir = a_recorded_session(data_dir.path());
    let runtime = runtime::build(
        a_daemon_config_with_a_grace_of_one_second(data_dir.path(), a_free_tcp_port().await),
        RuntimeOptions::for_binary(tddy_spawn::supervisor_client::SpawnBackendChoice::ForkedWorker),
    )
    .await
    .expect("the binary runtime did not build");
    let host = runtime
        .session_host
        .clone()
        .expect("an authenticated server hosts sessions");
    let agent = TestDaemon::from_arc(host)
        .holds_a_main_agent_that(SESSION, StandInTemperament::IgnoresSigterm)
        .await;

    // When the daemon's children are shut down
    runtime.children().shut_down().await;

    // Then the agent is gone, and one capture of it was written first
    assert!(!agent.is_running(), "the shutdown left the agent running");
    let captures: Vec<_> = std::fs::read_dir(session_dir.join("artifacts/freeze-captures"))
        .expect("a captures directory")
        .map(|entry| entry.expect("a capture").path())
        .collect();
    assert_eq!(captures.len(), 1, "{captures:?}");
    assert!(captures[0].join("summary.json").is_file(), "{captures:?}");
}
