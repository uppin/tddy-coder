mod uncommitted;

use crate::metrics_api::MetricsRecorder;
use crate::session_activity_feed::{activity_frame, ActivityTail};
use crate::session_room::checkout_measurement::MeasuredWorktree;
use crate::session_room::checkout_measurement::{Measurement, WorktreeSource};
use crate::session_room::delta_store::SessionDeltaStore;
use crate::session_room::git_diff::{activity_between, room_metadata_json};
use crate::session_room::registry::WipRefRelease;
use crate::session_room::tick::{tick_activity, BroadcastActivityRows, TickAttributionTarget};
use log::warn;
use prost::Message as _;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tddy_changeset_api::api::agent_activity::AgentActivityRecord;
use tddy_daemon_extensions::split_rooms::WorktreeSnapshot;
use tddy_git_exec_contract::GitProgram;
use tddy_livekit::{BroadcastPublisher, RoomMetadataClient};
use tddy_service_interface::session_activity::SESSION_ACTIVITY_TOPIC;
use tddy_service_interface::worktree_activity::WORKTREE_ACTIVITY_TOPIC;
use tddy_worktree_service_api::api::host_worktrees::RoomGit;

/// How many consecutive failed metadata writes a room complains about before it goes quiet about
/// them.
///
/// A write the server keeps rejecting — a payload it will not take, a room deleted underneath the
/// host — fails the same way every tick. Reporting it forever turns one broken room into a log an
/// operator stops reading; reporting the first few, then only on recovery, keeps the fact and drops
/// the repetition. The change itself is still retried, because the next tick measures again.
const METADATA_WRITE_FAILURES_BEFORE_QUIET: u32 = 3;

/// The loop that keeps a room's metadata and its participants current with the checkout.
pub(super) struct SessionRoomPoll {
    pub(super) git: GitProgram,
    /// How this room writes its WIP tree, its delta and its ref.
    pub(super) room_git: Arc<dyn RoomGit>,
    /// Where the checkout and the activity log are read.
    pub(super) fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
    pub(super) room_name: String,
    /// The daemon's metrics, when the runtime built a registry — publish failures are counted
    /// only then.
    pub(super) metrics: Option<Arc<dyn MetricsRecorder>>,
    /// The session the room belongs to, which is what its WIP ref is named after — a room name
    /// would not do: a client fetches `refs/tddy/session/{session_id}/wip` from the project's
    /// repository, where rooms do not exist.
    pub(super) session_id: String,
    /// The checkout on this host, when there is one. `None` under split placement, where the files
    /// are on the codebase daemon: a tick then measures through [`RemoteCheckout`] and produces no
    /// delta and no WIP ref, because both are made out of the objects of a repository this host
    /// does not have.
    pub(super) worktree_root: Option<PathBuf>,
    /// Set on the first `NotARepository` measurement: from then on the poll tails the activity log
    /// only and never measures the checkout again, because there is nothing for git to measure.
    pub(super) not_a_repository: bool,
    /// Set when seeding the opening uncommitted state gave up after a definite no-git-dir probe:
    /// the checkout is not a repository, so no later tick retries the seed.
    pub(super) seed_unavailable: bool,
    /// The budget one tick's git work gets, the same `session_room.git_timeout_ms` the measurement
    /// spends.
    pub(super) git_timeout: Duration,
    /// Where each tick's picture of the checkout comes from — local git today, see
    /// [`WorktreeSource`].
    pub(super) source: Arc<dyn WorktreeSource>,
    pub(super) metadata: RoomMetadataClient,
    pub(super) publisher: BroadcastPublisher,
    /// Where this loop puts the agent's own calls, on `session.activity` — the same publisher the
    /// registry hands out, because the two must be one connection: a second one would be a second
    /// participant in a room whose whole claim is that only this daemon is in it.
    pub(super) activity: Arc<BroadcastPublisher>,
    /// The ring this loop records each tick's delta in, shared with the RPC surface that serves
    /// slices of it.
    pub(super) deltas: Arc<Mutex<SessionDeltaStore>>,
    /// The rows of the activity log this loop has already broadcast. Held by the loop rather than by
    /// the room, because it is the loop's own place in a log nothing else reads.
    pub(super) broadcast_rows: BroadcastActivityRows,
    /// The incremental tail of this session's activity log. Behind a mutex because
    /// [`Self::read_activity_log`] takes `&self` and runs the tail on the blocking pool.
    pub(super) activity_tail: Arc<Mutex<ActivityTail>>,
    /// See [`WipRefRelease`]: held across this loop's publish so a tick cannot outlive the close
    /// that released its ref.
    pub(super) wip_ref_released: WipRefRelease,
    pub(super) interval: Duration,
    /// The last measurement that was successfully announced. Only advanced once the room reflects
    /// it, so a failed announcement is retried rather than skipped.
    pub(super) previous: WorktreeSnapshot,
    /// The WIP tree of the last tick that produced one — the tree every next delta is taken from.
    ///
    /// Beside [`Self::previous`] rather than inside it, because `previous` is compared against a    /// fresh measurement to decide whether a tick has anything to say at all, and a measurement
    /// deliberately carries no tree. Folding the tree into it would
    /// make every measurement differ from it and turn an idle room into one that rewrites its
    /// metadata, stages the whole checkout and publishes a ref at the poll rate.
    ///
    /// Left where it was when a tick's tree could not be written, rather than cleared: the ref
    /// still points at it, so its objects are still reachable and the next tick that succeeds takes
    /// a patch spanning both ticks. Clearing it would cost the *following* tick its delta too, and
    /// that pair of changes would then exist in no delta at all.
    pub(super) previous_wip_tree: String,
    /// The attachment list last written to the room's metadata. Compared alongside the snapshot
    /// because attaching a document to a running session changes what the room advertises (PRD
    /// FR11) without touching the checkout at all — gating on git alone would leave the new
    /// attachment invisible until some unrelated edit happened to fire.
    pub(super) previous_attachments: Vec<String>,
    pub(super) next_seq: u64,
    /// The tick the last delta this room produced carried — its **own** sequence, not the one
    /// [`Self::next_seq`] numbers activity events with. `None` until it has produced one, and
    /// [`tddy_service_interface::session_activity::next_tick`] is what turns either answer into the next
    /// number.
    ///
    /// Two counters because the two streams are de-duplicated separately and a gap means the same
    /// thing in both: "one was lost". A delta numbered out of the event space would inherit the
    /// events' gaps — a tick that announced a commit and a file change consumes two of those — and
    /// every one of them would read to a client as a delta that never arrived, sending it to fetch
    /// the WIP ref for nothing. It advances only when a delta was actually produced, so an idle
    /// tick, an unmeasurable one, and a tick whose tree did not change all cost nothing: what a
    /// client sees is `1, 2, 3, …` with a gap only where a delta really was lost.
    ///
    /// Numbered from [`tddy_service_interface::session_activity::FIRST_TICK`] (1) rather than 0, because 0 is
    /// the wire's [`tddy_service_interface::session_activity::NO_TICK`] — an `AgentActivityRecord` no tick
    /// has covered yet carries it — so a first delta numbered 0 could not be told from "no delta
    /// yet". Held as the *last* rather than the next so there is one place the rule lives.
    pub(super) last_delta_seq: Option<u64>,
    /// Set when this room stops being hosted, by `close`/`Drop` or by the serving task noticing the
    /// connection ended. Polling past that point measures a checkout to broadcast into a connection
    /// that is gone.
    pub(super) stopped: Arc<AtomicBool>,
}

impl SessionRoomPoll {
    pub(super) async fn run(mut self) {
        let mut failed_metadata_writes = 0u32;
        loop {
            tokio::time::sleep(self.interval).await;
            if self.stopped.load(Ordering::Relaxed) {
                log::debug!(
                    "session_room: {} is no longer hosted; stopped measuring its checkout",
                    self.room_name
                );
                return;
            }
            // The activity log is cut **before** the measurement, and only the rows in that cut are
            // attributed to this tick.
            //
            // A call is stamped with the seq of a delta, and that delta has to be able to hold the
            // call's change. Reading the log *after* measuring admitted rows the measurement could
            // not possibly have seen: a tool writes its file and then records the completed call, so
            // a call appended during the measure-and-announce span — a git shell-out and a metadata
            // write, a large fraction of a poll interval — was stamped with a delta cut before its
            // write existed. Its `DELTA_SCOPE_CALL` patch is then empty forever, and the bytes it
            // declared show up in the residual instead. Cutting first leaves those rows for the next
            // tick, whose measurement is later than the write they describe.
            let log = self.read_activity_log().await;
            if self.not_a_repository {
                self.broadcast_activity_without_checkout(log).await;
                continue;
            }
            let measured = match self.source.measure().await {
                Measurement::Taken(measured) => measured,
                // Costs the whole tick, the activity log included: a call attributed to a window
                // that was never measured would name a delta that does not exist, and the tail
                // picks the rows up on the next tick anyway — nothing is lost by waiting for one
                // that knows what the checkout looks like.
                Measurement::Unavailable | Measurement::HeadUnread { .. } => continue,
                Measurement::NotARepository { reason } => {
                    log::info!(
                        "session_room: {} stopped measuring its checkout: {reason}",
                        self.room_name
                    );
                    self.not_a_repository = true;
                    self.broadcast_activity_without_checkout(log).await;
                    continue;
                }
                // A checkout that is gone is not a checkout that changed: a missing directory
                // answers every git question with silence, which would read as "HEAD moved to the
                // empty sha" and broadcast a commit event for a commit that never happened.
                // `DeleteSession` and `RemoveWorktree` both close the room first; this covers
                // whatever removes a checkout without saying so.
                Measurement::Gone => {
                    warn!(
                        "session_room: {} stopped measuring: its checkout is gone",
                        self.room_name
                    );
                    return;
                }
            };
            self.finish_measured_tick(&mut failed_metadata_writes, log, measured)
                .await;
        }
    }

    async fn finish_measured_tick(
        &mut self,
        failed_metadata_writes: &mut u32,
        log: Option<Vec<AgentActivityRecord>>,
        measured: MeasuredWorktree,
    ) {
        // Read before the announcement, which consumes the measurement: an empty delta has to
        // name the commit the checkout is standing on *now*, and `self.previous` is deliberately
        // left behind when a metadata write fails.
        let head_commit = measured.snapshot.head_commit.clone();

        // Before the change check, because a *quiet* session never reaches it. The WIP ref is
        // what a participant restores its own copy of the checkout from, and until this ran it
        // did not exist: `announce` publishes it, and `announce` only runs when the checkout has
        // moved. A client that attached to a session nobody is editing therefore had nothing to
        // restore from and stayed at whatever it happened to check out — indefinitely.
        if self.previous_wip_tree.is_empty() && !self.seed_unavailable {
            self.seed_uncommitted_state(&measured.snapshot).await;
        }

        // A tick that measured no change still tails the activity log — it just has nothing to
        // announce, and leaves the metadata-failure count exactly where it was. A `Read`, a
        // `Grep`, a `Bash` that printed something: none of them move the checkout, and every one
        // of them is a call a participant in the room is entitled to hear about. Gating the log
        // on the checkout would make "the agent did something that changed nothing"
        // indistinguishable from silence.
        let mut recorded_delta_seq = None;
        if measured.snapshot != self.previous || measured.attachments != self.previous_attachments {
            let announced = self.announce(measured, *failed_metadata_writes).await;
            recorded_delta_seq = announced.delta_seq;
            if announced.metadata_written {
                *failed_metadata_writes = 0;
            } else {
                *failed_metadata_writes = failed_metadata_writes.saturating_add(1);
            }
        }
        self.broadcast_new_activity(log, recorded_delta_seq, &head_commit)
            .await;
    }

    /// Publish one change: **metadata first, then the events**.
    ///
    /// That order is the contract a receiver relies on. It makes "an event was observed" imply "the
    /// room's metadata already reflects it", so a participant woken by an event never reads a
    /// snapshot older than the event that woke it — and a late joiner that saw no event at all
    /// still reads the current summary (PRD FR9, AC7). Publishing first and writing after would
    /// leave a window in which both are wrong for whoever reacted fastest.
    async fn announce(&mut self, measured: MeasuredWorktree, previous_failures: u32) -> Announced {
        let at_unix_ms = unix_ms();
        let metadata_json =
            room_metadata_json(&measured.snapshot, &measured.attachments, at_unix_ms);
        if let Err(e) = self
            .metadata
            .set_metadata(&self.room_name, &metadata_json)
            .await
        {
            // `previous` is deliberately left where it was: the next tick measures again and takes
            // this whole step from the top, rather than announcing a change whose state never
            // landed.
            if previous_failures < METADATA_WRITE_FAILURES_BEFORE_QUIET {
                warn!(
                    "session_room: {} metadata write failed, holding the change back: {e}",
                    self.room_name
                );
            } else if previous_failures == METADATA_WRITE_FAILURES_BEFORE_QUIET {
                warn!(
                    "session_room: {} metadata write has failed {} times in a row ({e}); staying quiet about it until one succeeds",
                    self.room_name,
                    previous_failures + 1
                );
            }
            return Announced::held_back();
        }
        if previous_failures > METADATA_WRITE_FAILURES_BEFORE_QUIET {
            log::info!(
                "session_room: {} metadata write succeeded again after {previous_failures} failures",
                self.room_name
            );
        }

        let events = activity_between(
            &self.previous,
            &measured.snapshot,
            self.next_seq,
            at_unix_ms,
        );
        // Between the two, because it needs both snapshots alive: the tree it writes is diffed
        // against the previous tick's, and the events above are about the pair it sits between.
        //
        // And before the events go out, for the reason the metadata write is: it makes "an event
        // was observed" imply the delta and the WIP ref for that tick already exist, so a receiver
        // that reacts to an event by fetching the session's uncommitted state cannot be handed the
        // one from before the event that woke it. What it costs is the tick's git work of latency
        // on the event, bounded by the same `session_room.git_timeout_ms` everything else here is.
        let delta_seq = self.record_uncommitted_state(&measured.snapshot).await;
        self.previous = measured.snapshot;
        self.previous_attachments = measured.attachments;
        self.next_seq += events.len() as u64;
        for event in events {
            // A publish that fails still consumed its sequence number. `seq` is documented as
            // monotonic with gaps meaning "an event was lost", so a receiver can tell that from a
            // renumbered stream in which nothing appears to have gone missing.
            if let Err(e) = self.publisher.publish(&event.encode_to_vec()).await {
                if let Some(metrics) = &self.metrics {
                    metrics.livekit_publish_failed(WORKTREE_ACTIVITY_TOPIC);
                }
                warn!(
                    "session_room: {} could not broadcast activity seq={}: {e}",
                    self.room_name, event.seq
                );
            }
        }
        Announced {
            metadata_written: true,
            delta_seq,
        }
    }

    async fn broadcast_activity_without_checkout(&mut self, log: Option<Vec<AgentActivityRecord>>) {
        self.broadcast_new_activity(log, None, "").await;
    }

    async fn broadcast_new_activity(
        &mut self,
        log: Option<Vec<AgentActivityRecord>>,
        recorded_delta_seq: Option<u64>,
        head_commit: &str,
    ) {
        let Some(log) = log else {
            return;
        };

        let target = self.attribution_target(recorded_delta_seq, head_commit);
        let decided = tick_activity(&self.broadcast_rows, &log, &target);
        if decided.broadcast.is_empty() {
            return;
        }
        // The seq the empty delta this tick had to record carries, when it recorded one — read
        // before the delta is moved into the ring, because that is the tick this room has now
        // produced and the next one follows it.
        let numbered_a_delta = decided.empty_delta.as_ref().map(|delta| delta.seq);
        {
            // Recorded before the calls are attributed to it, so no lookup can find a call whose
            // tick is not in the ring yet. One lock for both, and never held across the publish
            // below: it is a `std::sync::Mutex` guarding a ring the RPC surface reads.
            let mut store = self.deltas.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(delta) = decided.empty_delta {
                store.record(delta);
            }
            for record in &decided.broadcast {
                store.attribute(&record.call_id, record.activity_seq, &record.changed_paths);
            }
        }
        if let Some(numbered) = numbered_a_delta {
            self.last_delta_seq = Some(numbered);
        }

        for record in decided.broadcast {
            // Marked before the publish, and marked even when the publish fails: a row that went
            // back into the queue would be attributed again on a later tick, and `attribute`
            // re-points the call at *that* tick — moving the call's delta to a window that does not
            // hold its change. A lost broadcast is a gap the client's own `seq` de-duplication
            // already describes; a re-attributed call is a wrong answer.
            self.broadcast_rows.mark_broadcast(&record);
            let frame =
                activity_frame(record, tddy_livekit::broadcast::MAX_BROADCAST_PAYLOAD_BYTES);
            if let Err(e) = self.activity.publish(&frame).await {
                if let Some(metrics) = &self.metrics {
                    metrics.livekit_publish_failed(SESSION_ACTIVITY_TOPIC);
                }
                warn!(
                    "session_room: {} could not broadcast an activity record: {e}",
                    self.room_name
                );
            }
        }
    }

    /// Where this tick's calls belong: the delta it recorded, an empty one it has to record, or
    /// nothing at all when this room measures no checkout of its own.
    fn attribution_target(
        &self,
        recorded_delta_seq: Option<u64>,
        head_commit: &str,
    ) -> TickAttributionTarget {
        if self.worktree_root.is_none() || self.not_a_repository {
            return TickAttributionTarget::NoCheckout;
        }
        match recorded_delta_seq {
            Some(seq) => TickAttributionTarget::ThisTicksDelta { seq },
            None => TickAttributionTarget::AnEmptyDelta {
                next_seq: tddy_service_interface::session_activity::next_tick(self.last_delta_seq),
                base_commit: head_commit.to_string(),
            },
        }
    }
}

/// What one tick's announcement did.
struct Announced {
    /// Whether the room's metadata took the change, which is what the loop counts consecutive
    /// failures with.
    metadata_written: bool,
    /// The seq of the delta this tick recorded, if it recorded one — where the calls this tick
    /// finds in the activity log are attributed.
    delta_seq: Option<u64>,
}

impl Announced {
    /// The metadata write failed, so nothing else in the tick ran: the change is held back and the
    /// next tick takes the whole step from the top.
    fn held_back() -> Self {
        Self {
            metadata_written: false,
            delta_seq: None,
        }
    }
}

/// Now, in milliseconds since the epoch. A clock set before 1970 reads as 0 rather than taking a
/// poll loop down with it.
pub(super) fn unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|since| since.as_millis() as u64)
        .unwrap_or_default()
}
