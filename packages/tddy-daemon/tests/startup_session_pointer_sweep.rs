//! Acceptance: building `tddy-daemon` sweeps dead-owner `session.json` pointers under
//! `<tddy_data_dir>` (`sessions/`, `sessions/*/context/`, `headless/`) while keeping live,
//! remote-host, ownerless, and corrupt pointers intact (`#session-isolation` 2/5).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use tddy_core::session_pointer::{SessionPointer, SessionPointerOwner, SESSION_POINTER_FILENAME};
use tddy_daemon::config::DaemonConfig;
use tddy_daemon::runtime::{self, RuntimeOptions};
use tokio::net::TcpListener;

async fn a_free_tcp_port() -> u16 {
    let listener = TcpListener::bind(("127.0.0.1", 0))
        .await
        .expect("no loopback port was available");
    listener
        .local_addr()
        .expect("the bound listener has no address")
        .port()
}

fn a_daemon_config_over(data_dir: &Path, web_port: u16) -> DaemonConfig {
    let yaml = format!(
        r#"
listen:
  web_port: {web_port}
  web_host: 127.0.0.1
tddy_data_dir: {data_dir}
github:
  stub: true
"#,
        data_dir = data_dir.display(),
    );
    serde_yaml::from_str(&yaml).expect("the config fixture did not parse")
}

fn an_exited_process_on_this_host() -> SessionPointerOwner {
    let mut child = std::process::Command::new("true")
        .spawn()
        .expect("spawn true");
    let pid = child.id();
    child.wait().expect("reap");
    SessionPointerOwner {
        pid,
        host: SessionPointerOwner::this_process().host,
    }
}

fn a_pointer_owned_by(socket: &str, owner: Option<SessionPointerOwner>) -> SessionPointer {
    SessionPointer {
        socket: Some(PathBuf::from(socket)),
        repo_dir: PathBuf::from("/srv/checkouts/app"),
        session_dir: None,
        remote: BTreeMap::new(),
        notify: BTreeMap::new(),
        owner,
    }
}

fn write_pointer(path: &Path, pointer: &SessionPointer) {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).expect("create pointer parent dir");
    }
    std::fs::write(path, serde_json::to_vec(pointer).expect("encode pointer"))
        .expect("write pointer");
}

#[tokio::test]
async fn building_the_daemon_clears_dead_owner_session_pointers_and_keeps_live_ones() {
    // Given — a data dir holding dead-owner pointers across `sessions/`, `sessions/*/context/`,
    // and `headless/`, alongside live-owned, remote-host, ownerless, and corrupt pointers
    let data_dir = tempfile::tempdir().expect("a data directory");
    let dead = an_exited_process_on_this_host();
    let live = SessionPointerOwner::this_process();
    let remote = SessionPointerOwner {
        pid: dead.pid,
        host: format!("{}-other-host", live.host),
    };

    let dead_session = data_dir
        .path()
        .join("sessions/sess-dead")
        .join(SESSION_POINTER_FILENAME);
    let dead_split_context = data_dir
        .path()
        .join("sessions/sess-split-dead/context")
        .join(SESSION_POINTER_FILENAME);
    let dead_headless = data_dir
        .path()
        .join("headless/conv-dead")
        .join(SESSION_POINTER_FILENAME);
    let live_session = data_dir
        .path()
        .join("sessions/sess-live")
        .join(SESSION_POINTER_FILENAME);
    let remote_session = data_dir
        .path()
        .join("sessions/sess-remote")
        .join(SESSION_POINTER_FILENAME);
    let ownerless_session = data_dir
        .path()
        .join("sessions/sess-legacy")
        .join(SESSION_POINTER_FILENAME);
    let corrupt_session = data_dir
        .path()
        .join("sessions/sess-corrupt")
        .join(SESSION_POINTER_FILENAME);

    write_pointer(
        &dead_session,
        &a_pointer_owned_by("/run/tddy/dead.sock", Some(dead.clone())),
    );
    write_pointer(
        &dead_split_context,
        &a_pointer_owned_by("/run/tddy/dead-split.sock", Some(dead.clone())),
    );
    write_pointer(
        &dead_headless,
        &a_pointer_owned_by("/run/tddy/dead-headless.sock", Some(dead)),
    );
    write_pointer(
        &live_session,
        &a_pointer_owned_by("/run/tddy/live.sock", Some(live)),
    );
    write_pointer(
        &remote_session,
        &a_pointer_owned_by("/run/tddy/remote.sock", Some(remote)),
    );
    write_pointer(
        &ownerless_session,
        &a_pointer_owned_by("/run/tddy/legacy.sock", None),
    );
    std::fs::create_dir_all(corrupt_session.parent().unwrap()).expect("corrupt dir");
    std::fs::write(&corrupt_session, "{ not valid json").expect("write corrupt pointer");

    // When — the daemon runtime is built over that data dir
    let _runtime = runtime::build(
        a_daemon_config_over(data_dir.path(), a_free_tcp_port().await),
        RuntimeOptions::for_binary(tddy_spawn::supervisor_client::SpawnBackendChoice::ForkedWorker),
    )
    .await
    .expect("the binary runtime did not build");

    // Then — every dead local-owner pointer is gone, and every live/remote/ownerless/corrupt one stays
    assert!(
        !dead_session.exists(),
        "dead session pointer must be removed"
    );
    assert!(
        !dead_split_context.exists(),
        "dead split-context pointer must be removed"
    );
    assert!(
        !dead_headless.exists(),
        "dead headless pointer must be removed"
    );
    assert!(live_session.exists(), "live session pointer must be kept");
    assert!(
        remote_session.exists(),
        "remote-host session pointer must be kept"
    );
    assert!(
        ownerless_session.exists(),
        "ownerless session pointer must be kept"
    );
    assert!(
        corrupt_session.exists(),
        "corrupt session pointer must be kept"
    );
}
