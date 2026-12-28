//! A forward whose deadline the common room saw expire reaches the codebase-connection watcher as
//! an unanswered call (`#deaf-peer` 4/5). No room is connected: the deadline report needs none.

use std::sync::Arc;

use tddy_rpc::Status;
use tddy_session_activity::codebase_connection::{
    CodebaseConnectionWatcher, CodebaseHostSubscription, CodebaseHostTransition, DisconnectReason,
    SubscriberLiveness,
};
use tddy_session_activity::session_notifications::SessionNotificationBus;
use tokio::sync::RwLock;

use super::LiveKitPeerForwarder;
use tddy_daemon_extensions::PeerForwarder;

const UDOO: &str = "mantas-udoo-ros";
const A_SPLIT_SESSION: &str = "01a1fdd8-0000-7000-8000-0000000000c1";
const DEBOUNCE_MS: u64 = 1_000;
const THE_TIMEOUT: &str =
    "forwarding work_queue.WorkQueueService/ResolveWorkItemBase to daemon mantas-udoo-ros: no answer within 30 s";

struct EverySessionIsLive;

impl SubscriberLiveness for EverySessionIsLive {
    fn is_live(&self, _session_id: &str) -> bool {
        true
    }
}

fn a_watcher_of_a_session_whose_codebase_is_on(host: &str) -> Arc<CodebaseConnectionWatcher> {
    let watcher = Arc::new(CodebaseConnectionWatcher::new(
        Arc::new(SessionNotificationBus::new()),
        Arc::new(EverySessionIsLive),
        DEBOUNCE_MS,
    ));
    watcher.subscribe(CodebaseHostSubscription {
        session_id: A_SPLIT_SESSION.to_string(),
        os_user: "dev".to_string(),
        project_id: "tddy-coder".to_string(),
        label: "tddy-coder".to_string(),
        codebase_host: host.to_string(),
    });
    watcher
}

#[test]
fn a_forward_whose_deadline_elapsed_is_recorded_as_unanswered_by_the_codebase_watcher() {
    // Given a forwarder feeding the watcher of a split session whose codebase is on udoo
    let watcher = a_watcher_of_a_session_whose_codebase_is_on(UDOO);
    let forwarder = LiveKitPeerForwarder::new(Arc::new(RwLock::new(None)))
        .with_codebase_watcher_wired(Some(Arc::clone(&watcher)));

    // When the common room reports a forward to udoo whose deadline elapsed
    forwarder.on_deadline_elapsed(UDOO, &Status::deadline_exceeded(THE_TIMEOUT));

    // Then, once the debounce has passed, udoo is announced as not answering, with the timeout
    let settled = watcher.settle(tddy_daemon_kernel_api::api::now_unix_ms() + 2 * DEBOUNCE_MS);
    assert_eq!(
        settled,
        vec![CodebaseHostTransition::Disconnected {
            codebase_host: UDOO.to_string(),
            reason: DisconnectReason::DidNotAnswer(THE_TIMEOUT.to_string()),
        }]
    );
}
