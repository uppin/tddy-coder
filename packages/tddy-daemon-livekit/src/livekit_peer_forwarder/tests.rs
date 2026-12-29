//! A forward whose deadline the common room saw expire is reported as an unanswered call
//! (`#deaf-peer` 4/5). No room is connected: the deadline report needs none.
//!
//! The forwarder asserts on its own port here, through a recording double. The watcher's
//! half of the scenario — unanswered, then after the debounce `Disconnected
//! { DidNotAnswer }` — is pinned in
//! `tddy-session-activity/tests/codebase_connection_acceptance.rs`.

use std::sync::{Arc, Mutex};

use tddy_rpc::Status;
use tddy_session_activity_api::api::codebase_host_reports::CodebaseHostReports;
use tokio::sync::RwLock;

use super::LiveKitPeerForwarder;
use tddy_daemon_extensions::PeerForwarder;

const UDOO: &str = "mantas-udoo-ros";
const THE_TIMEOUT: &str =
    "forwarding work_queue.WorkQueueService/ResolveWorkItemBase to daemon mantas-udoo-ros: no answer within 30 s";

/// A `CodebaseHostReports` double that records every unanswered call it is told about.
#[derive(Default)]
struct RecordedReports {
    unanswered: Mutex<Vec<(String, String)>>,
}

impl CodebaseHostReports for RecordedReports {
    fn peers_visible(&self, _visible: &[String], _now_unix_ms: u64) {}

    fn call_unanswered(&self, host: &str, failure: &str, _now_unix_ms: u64) {
        self.unanswered
            .lock()
            .unwrap()
            .push((host.to_string(), failure.to_string()));
    }

    fn call_answered(&self, _host: &str, _now_unix_ms: u64) {}

    fn settle_due(&self, _now_unix_ms: u64) {}
}

#[test]
fn a_forward_whose_deadline_elapsed_is_reported_as_unanswered_by_the_codebase_watcher() {
    // Given a forwarder reporting to a recording codebase-host port
    let reports = Arc::new(RecordedReports::default());
    let forwarder = LiveKitPeerForwarder::new(Arc::new(RwLock::new(None)))
        .with_codebase_watcher_wired(Some(Arc::clone(&reports) as _));

    // When the common room reports a forward to udoo whose deadline elapsed
    forwarder.on_deadline_elapsed(UDOO, &Status::deadline_exceeded(THE_TIMEOUT));

    // Then the forwarder reported udoo unanswered, with the timeout as the failure
    assert_eq!(
        reports.unanswered.lock().unwrap().as_slice(),
        [(UDOO.to_string(), THE_TIMEOUT.to_string())]
    );
}
