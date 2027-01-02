//! The port session code reaches the RPC families through, now that they live above this crate.
//!
//! A session start routes its peer-owned stack-base and named-node questions through the PR-stack
//! handler, and a session room serves the four families' entries. Neither can name
//! `tddy-daemon-rpc`, so both read the port the composition root installs — and a host never given
//! it must say so, not quietly serve a room with four families missing.

use std::sync::Arc;

use tddy_daemon_extensions::ReachableSessions;
use tddy_rpc::{Code, MultiRpcService, ServiceEntry};
use tddy_session_lifecycle::test_util::test_service;
use tddy_session_lifecycle::DaemonRpcFamilies;
use tddy_terminal_rpc_api::api::{TerminalServing, TerminalSessionPorts};
use tddy_work_queue_api::api::rpc::WorkQueueHandler;

/// Families serving nothing, so that a session room can be opened over them.
struct NoRpcEntries;

impl DaemonRpcFamilies for NoRpcEntries {
    fn work_queue_handler(&self) -> Arc<dyn WorkQueueHandler> {
        unreachable!("opening a session room routes nothing")
    }

    fn service_entries(&self) -> Vec<ServiceEntry> {
        Vec::new()
    }
}

/// A terminal service answering at a name of its own, so a room serving it is told apart from one
/// serving any other.
struct ATerminalServiceDouble;

const THE_DOUBLE: &str = "terminal_double.TerminalDoubleService";

impl TerminalServing for ATerminalServiceDouble {
    fn entry(&self, _ports: TerminalSessionPorts) -> ServiceEntry {
        ServiceEntry {
            name: THE_DOUBLE,
            service: Arc::new(MultiRpcService::new(Vec::new())),
        }
    }
}

#[test]
fn a_host_without_a_terminal_service_refuses_a_session_room_naming_what_is_missing() {
    // Given a host with its families installed and no terminal service
    let sessions = tempfile::tempdir().expect("a sessions base");
    let host = test_service(
        tddy_fs_testing::disk_fs(),
        sessions.path().to_path_buf(),
        tddy_session_lifecycle_testing::a_host_assembly(),
    )
    .connection()
    .clone()
    .with_rpc_families(Arc::new(NoRpcEntries));

    // When a session room's services are asked for
    let refusal = host
        .session_services()
        .err()
        .expect("a host with no terminal service served a room");

    // Then it is refused as a wiring fault, naming what is missing
    assert_eq!(refusal.code(), Code::FailedPrecondition);
    assert!(
        refusal.message().contains("with_terminal_serving"),
        "the refusal does not name the missing builder: {:?}",
        refusal.message()
    );
}

#[test]
fn a_session_room_serves_the_terminals_of_the_service_the_host_was_given() {
    // Given a host given a terminal service
    let sessions = tempfile::tempdir().expect("a sessions base");
    let host = test_service(
        tddy_fs_testing::disk_fs(),
        sessions.path().to_path_buf(),
        tddy_session_lifecycle_testing::a_host_assembly(),
    )
    .connection()
    .clone()
    .with_terminal_serving(Arc::new(ATerminalServiceDouble))
    .with_rpc_families(Arc::new(NoRpcEntries));

    // When a session room's services are asked for
    let room = host.session_services().expect("a wired host serves a room");

    // Then the room serves that service's entry
    assert!(
        room.service_names().contains(&THE_DOUBLE),
        "the room serves {:?}",
        room.service_names()
    );
}

/// Families that are only ever handed back, never called: what is under test is which ones the
/// host holds.
struct SomeRpcFamilies;

impl DaemonRpcFamilies for SomeRpcFamilies {
    fn work_queue_handler(&self) -> Arc<dyn WorkQueueHandler> {
        unreachable!("the port is only inspected here, never routed through")
    }

    fn service_entries(&self) -> Vec<ServiceEntry> {
        unreachable!("the port is only inspected here, never served")
    }
}

#[test]
fn a_host_built_without_rpc_families_reports_the_missing_wiring() {
    // Given a host nobody installed the families on
    let sessions = tempfile::tempdir().expect("a sessions base");
    let daemon = test_service(
        tddy_fs_testing::disk_fs(),
        sessions.path().to_path_buf(),
        tddy_session_lifecycle_testing::a_host_assembly(),
    );

    // When session code asks for them
    let refusal = daemon
        .connection()
        .rpc_families()
        .err()
        .expect("a host with no families installed handed some back");

    // Then it is refused as a wiring fault, naming what is missing
    assert_eq!(refusal.code(), Code::FailedPrecondition);
    assert!(
        refusal.message().contains("DaemonRpcFamilies"),
        "the refusal does not name the missing port: {:?}",
        refusal.message()
    );
}

#[test]
fn a_host_given_rpc_families_hands_back_the_ones_it_was_given() {
    // Given a host with families installed
    let sessions = tempfile::tempdir().expect("a sessions base");
    let families: Arc<dyn DaemonRpcFamilies> = Arc::new(SomeRpcFamilies);
    let host = test_service(
        tddy_fs_testing::disk_fs(),
        sessions.path().to_path_buf(),
        tddy_session_lifecycle_testing::a_host_assembly(),
    )
    .connection()
    .clone()
    .with_rpc_families(Arc::clone(&families));

    // When session code asks for them
    let installed = host
        .rpc_families()
        .expect("a host with families installed refused them");

    // Then they are the very ones installed, not a copy or a default
    assert!(Arc::ptr_eq(installed, &families));
}
