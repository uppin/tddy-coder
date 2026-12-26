use crate::common_room_supervisor::cloned_entries;
use crate::metrics_api::{JoinResult, LiveKitRoomKind};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

/// The first wait before rejoining a common room the RPC participant lost, and the wait after a
/// connection that did join and then ended: one second is long enough not to hammer a server that
/// just dropped this daemon, and short next to how long a remote client tolerates a silent host.
pub(super) const REJOIN_BACKOFF_INITIAL: Duration = Duration::from_secs(1);

/// The longest wait between two attempts to rejoin. Join failures double the wait up to this, so a
/// server that is down for hours costs one attempt every half minute rather than a tight loop, and
/// a server that comes back is rejoined within half a minute.
pub(super) const REJOIN_BACKOFF_MAX: Duration = Duration::from_secs(30);

/// How often a backoff wait looks at the shutdown flag — the same cadence the serve loop checks it
/// at, so a departing participant leaves well inside [`PARTICIPANT_LEAVE_GRACE`] whichever of the
/// two it is in.
const SHUTDOWN_POLL_INTERVAL: Duration = Duration::from_millis(100);

/// The wait before the next attempt to rejoin, growing while joins keep failing.
#[derive(Debug)]
pub(super) struct RejoinBackoff {
    next: Duration,
}

impl RejoinBackoff {
    pub(super) fn new() -> Self {
        Self {
            next: REJOIN_BACKOFF_INITIAL,
        }
    }

    /// The wait after a failed join: the current one, doubling the next up to
    /// [`REJOIN_BACKOFF_MAX`].
    pub(super) fn after_a_failed_join(&mut self) -> Duration {
        let wait = self.next;
        self.next = (self.next * 2).min(REJOIN_BACKOFF_MAX);
        wait
    }

    /// The wait after a connection that joined and then ended: the server was reachable, so the
    /// growth a run of failed joins built up no longer describes it.
    pub(super) fn after_a_lost_connection(&mut self) -> Duration {
        self.next = REJOIN_BACKOFF_INITIAL;
        self.after_a_failed_join()
    }
}

/// Sleep for `wait`, or less if `shutdown` is set first. Returns whether shutdown was requested.
pub(super) async fn wait_unless_shutdown(wait: Duration, shutdown: &AtomicBool) -> bool {
    let deadline = tokio::time::Instant::now() + wait;
    loop {
        if shutdown.load(Ordering::Relaxed) {
            return true;
        }
        let now = tokio::time::Instant::now();
        if now >= deadline {
            return false;
        }
        tokio::time::sleep((deadline - now).min(SHUTDOWN_POLL_INTERVAL)).await;
    }
}

/// Serve the RPC roster in `room` as this daemon's RPC participant until `shutdown` is set,
/// rejoining whenever the connection ends or a join fails.
///
/// A LiveKit connection ends on its own more often than the daemon asks it to: the SDK gives up
/// reconnecting after a long enough network outage, and the server removes participants. Nothing
/// below this rejoins — [`tddy_livekit::JoinedParticipant::serve`] returns when its connection ends
/// and leaves saying so to its caller — while the discovery loop *does* reconnect for ever, so
/// without this loop the daemon would stay advertised in the room with nobody there to answer the
/// RPCs its advertisement invites.
///
/// The loop lives here rather than in `tddy-livekit` so the supervisor's down-then-up rule holds
/// unchanged: this task is the one participant claiming `daemon-{instance}`, it runs one connection
/// at a time, and [`RunningCommonRoom::disconnect`] stopping it stops every rejoin with it. The
/// identity is fixed by `token_generator`, which mints a fresh token for every attempt.
// The two counting handles are arguments like the rest; the crate's own `LiveKitParticipant::join`
// carries the same allowance.
#[allow(clippy::too_many_arguments)]
pub(super) async fn serve_rpc_participant_until_shutdown(
    url: String,
    room: String,
    token_generator: tddy_livekit::TokenGenerator,
    entries: Vec<tddy_rpc::ServiceEntry>,
    shutdown: Arc<AtomicBool>,
    ice_gathering: tddy_daemon_kernel::config::IceGathering,
    metrics: Option<Arc<dyn crate::metrics_api::MetricsRecorder>>,
    open_rooms: Option<Arc<crate::connection_counters::OpenRooms>>,
) {
    let mut backoff = RejoinBackoff::new();
    loop {
        // A roster per connection: joining consumes the service it serves, and every one is a list
        // of the same `Arc`ed implementations. Instrumented when the runtime built a registry, so
        // the calls this room serves are counted under the `livekit` listener.
        let multi = tddy_rpc::MultiRpcService::new(cloned_entries(&entries));
        let roster: Arc<dyn tddy_rpc::RpcService> = match &metrics {
            Some(metrics) => {
                let recorder = Arc::clone(metrics) as Arc<dyn tddy_rpc::RpcCallRecorder>;
                Arc::new(tddy_rpc::InstrumentedRpcService::new(
                    multi,
                    recorder,
                    tddy_rpc::listeners::LIVEKIT_ROSTER,
                ))
            }
            None => Arc::new(multi),
        };
        let joined = tddy_livekit::LiveKitParticipant::join(
            &url,
            &token_generator,
            roster,
            tddy_livekit::tddy_room_options(crate::ice_gathering_policy(ice_gathering)),
            None,
            None,
            None,
        )
        .await;
        let wait = match joined {
            Ok(joined) => {
                if let Some(metrics) = &metrics {
                    metrics.livekit_join(LiveKitRoomKind::Common, JoinResult::Joined);
                }
                // This connection is the daemon's presence in the common room; the guard's drop
                // (connection ended, or shutdown) takes the room back out of the count.
                let _open_room = open_rooms.as_ref().map(|rooms| rooms.opened());
                joined.serve(shutdown.clone()).await;
                if shutdown.load(Ordering::Relaxed) {
                    return;
                }
                let wait = backoff.after_a_lost_connection();
                log::warn!(
                    target: "tddy_daemon::common_room",
                    "the RPC participant lost common room {room} at {url} — rejoining in {wait:?}"
                );
                wait
            }
            Err(e) => {
                if let Some(metrics) = &metrics {
                    metrics.livekit_join(LiveKitRoomKind::Common, JoinResult::Failed);
                }
                if shutdown.load(Ordering::Relaxed) {
                    return;
                }
                let wait = backoff.after_a_failed_join();
                log::warn!(
                    target: "tddy_daemon::common_room",
                    "the RPC participant could not join common room {room} at {url}: {e:#} — \
                     retrying in {wait:?}"
                );
                wait
            }
        };
        if wait_unless_shutdown(wait, &shutdown).await {
            return;
        }
        log::info!(
            target: "tddy_daemon::common_room",
            "the RPC participant is rejoining common room {room} at {url}"
        );
    }
}
