//! The daemon gives its session host the gate a locked credential vault is asked for through
//! (`#flat-t4` 34c).
//!
//! A host that was given no gate compiles, settles nothing and asks nobody, so only a build of the
//! real daemon shows that it installs one.

use tddy_daemon::config::DaemonConfig;
use tddy_daemon::runtime::{self, RuntimeOptions};
use tempfile::TempDir;
use tokio::net::TcpListener;

#[tokio::test]
async fn a_daemon_that_keeps_vaults_has_a_session_host_with_a_vault_gate() {
    // Given a stub-GitHub config with `auth_storage`, so the daemon keeps credential vaults
    let dir = tempfile::tempdir().expect("a temporary directory");
    let config = a_stub_config_in(&dir).await;

    // When the daemon is built
    let runtime = runtime::build(
        config,
        RuntimeOptions::for_binary(tddy_spawn::supervisor_client::SpawnBackendChoice::ForkedWorker),
    )
    .await
    .expect("the daemon runtime builds");

    // Then its host settles a running session's vault, which only a host with a gate does
    let host = runtime
        .session_host
        .expect("a daemon with authentication has a session host");
    assert!(
        host.session_vault_settle().is_some(),
        "the daemon's session host was given no vault gate"
    );
}

/// Stub GitHub, a `users:` row, and `auth_storage` and the data directory under `dir`.
async fn a_stub_config_in(dir: &TempDir) -> DaemonConfig {
    let yaml = format!(
        "listen:\n  web_port: {port}\n  web_host: 127.0.0.1\n\
         tddy_data_dir: \"{data_dir}\"\n\
         auth_storage: \"{auth_storage}\"\n\
         github:\n  stub: true\n  stub_codes: \"testuser-code:testuser\"\n\
         users:\n  - github_user: testuser\n    os_user: testuser\n",
        port = a_free_tcp_port().await,
        data_dir = dir.path().join("tddy").display(),
        auth_storage = dir.path().join("auth").display(),
    );
    serde_yaml::from_str(&yaml).expect("the config fixture parses")
}

/// A port that is free at this moment, so nothing in the fixture competes for a fixed one.
async fn a_free_tcp_port() -> u16 {
    TcpListener::bind(("127.0.0.1", 0))
        .await
        .expect("no loopback port was available")
        .local_addr()
        .expect("the bound listener has no address")
        .port()
}
