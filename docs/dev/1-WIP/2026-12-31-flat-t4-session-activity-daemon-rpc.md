# flat-t4 n70b: the RPC handlers on session activity's api (#flat-t4 70b)

**Type**: Refactor
**Complexity**: 4/5
**Snapshot mode:** full

## Responsibility

- Second of two PRs that take callers of `tddy-session-activity` off its implementation; the first is 70,
  `feature/flat-t4/session-activity-api`.
- `tddy-daemon-rpc` stops naming `tddy-session-activity`, tests included. Watches, waits, inbox, notification log, relay,
  answers, path access and the pull-request watch are ports of the api. Two modules only `tddy-daemon-rpc` uses move there.
- No behaviour changes in a daemon: every port method calls the method that is called today, with the same arguments.

## Rows cut

| Row | From | To |
|---|---|---|
| P144 | `tddy-daemon-rpc` | `tddy-session-activity` |

P26 and P331 are 70's. P303 (`tddy-session-lifecycle`) stays with n81; 70's changeset says why. n85 loses P144.

## Boundaries

- Classes touched: `tddy-daemon-rpc`, `tddy-session-activity`, `tddy-session-lifecycle` (deep modules);
  `//packages/tddy-session-activity/api:api` (interface); `tddy-session-activity/rules` (library); `tddy-daemon` (wiring);
  the tests-only wiring parts of `tddy-daemon-rpc`.
- New package: `packages/tddy-daemon-rpc/whole/activity-tests` (tests-only wiring).
- New edges:
  - `tddy-daemon-rpc` -> `//packages/tddy-session-activity/api:api` and `tddy-session-activity/rules`;
  - `tddy-session-activity/api` -> `tddy-discovery/api` (the question and permission values), `tddy-changeset/format`
    (library). Neither reaches `tddy-session-activity` on `master`;
  - `tddy-session-activity/rules` -> `tddy-changeset/format`; the crates `regex`, `serde`, `serde_json`;
  - the new part -> `tddy-daemon-rpc`, `tddy-session-activity` and what its suites already use.
- No external crate is new to the workspace, and no allowlist row is added.
- Not touched: `tddy-spawn`, `tddy-supervisor`, `tddy-remote-shell`, every proto, and how a target or another OS user is
  reached.
- Size (`lines.py`, production / tests; "after" is an estimate and includes #1633, #1634, #1635, #1637, #1640 and 70):

| Package | Now | After, about |
|---|---|---|
| `tddy-daemon-rpc` | 25,668 / 40,200 (over the limit) | 26,560 / 22,300 |
| `tddy-daemon-rpc/whole/activity-tests` | - | 0 / 7,500 |
| `tddy-session-activity` | 11,315 / 11,692 (over the limit) | 10,100 / 9,900 |
| `tddy-session-activity:api` | 432 / 0 | 1,500 / 0 |
| `tddy-session-activity/rules` | 254 / 214 | 700 / 450 |
| `tddy-session-lifecycle` | 20,087 / 44,916 (over the limit) | 20,120 / 39,400 |

  Treatment of `tddy-daemon-rpc`: about 7,200 test lines leave it. Its production code gains about 280 lines, the two
  modules that have no other user. `tddy-session-activity` gets close to the limit without a split.

## Placement

**Streak:** `#flat-t4`, node 70, slice 2 of 2
**Unit:** standalone
**Base:** `master`
**Branch:** `feature/flat-t4/session-activity-daemon-rpc`
**Why standalone:** all it needs lands on `master` before it is implemented. The draft holds only the plan and the
contract; it is rebased onto `master` before `/green`.

## Dependencies

Landing order: **#1629, #1633, #1634, #1635 to #1638, #1640, 70, then this PR.**

| PR | What it shares with this one |
|---|---|
| 70 | **Needed.** `SessionRecords` and `DaemonSessionHost::session_records()`, `SessionNotificationSubscriber`, `SessionEntry`, `CodebaseHostSubscription` in the rules |
| #1634 (n72b, draft) | `work_queue/{land,stack_follow}.rs`, `exec_tool/work_item_git_tools/**`, `exec_tool.rs`, `families.rs`; nine suites it moves |
| #1637 (n23d, draft) | the same files, `tests/support/mod.rs` and its hook for wiring parts; `orchestrator_reach_acceptance`, which it moves |
| #1629, #1633 | `exec_tool.rs`, `work_queue.rs`, `svc_host_groups.rs`, `runtime/mount*.rs` |
| #1620, #1625, #1628, #1632 | manifests, `exec_tool.rs`, `families.rs`, `tests/support/mod.rs` |
| #1640 (n55b, P246) | **Overlap** in one name: `resolve_session_label`. Here its three callers go to a port, so the type #1640 gives its `agents` parameter does not matter |

P144 needs neither n84 nor n31, which the node map puts before n85: those cut edges to other crates.

The user is changing how the daemon, the supervisor and the per-user services are spawned, and the SSH and Coder
protocol. Nothing here moves or edits those items.

## Draft PR contract

- [ ] Commit 1: this changeset.
- [ ] Commit 2: `P144.json` is deleted. `guard_test` then fails on exactly that edge.
- No stubs are pushed.

## Green wave

After 70 and #1637. One lane.

## Plan

### 1. Two modules move to their only user

| Module | To | Goes with |
|---|---|---|
| `work_queue_activity` (`Actor`, `WorkQueueChange`, `WorkQueueEvent`, `WorkQueueActivities`, `wakes_owner`) | `tddy-daemon-rpc/src/work_queue/activity.rs` | `tests/{work_queue_activity_acceptance,group_stack_changed_activity}.rs` |
| `lsp_roots` (`AddedLspRoot`, `SessionLspRoots`, `LSP_ROOTS_FILE`) | `tddy-daemon-rpc/src/exec_tool/lsp_root_store.rs` | its unit tests |

`WorkQueueActivities` then publishes on `Arc<dyn NotificationPublisher<SessionNotification>>`. The text it makes and the kind
it gives do not change.

### 2. Values

To `rules`, because they name no interface type:

| Module | Items |
|---|---|
| `activity_filter` | `ActivityFilter` and `ActivityFilterRefusal`; `ActivityStatus` and `ActivityItemNotice` stay in `tddy-changeset/format` and are named there. The compiled expression a filter keeps is a field of the value, not a static |
| `path_grants` | `PathGrant`, `PathGrantMode`, `mode_name` |
| `path_access` | `PATH_ACCESS_QUESTION_KIND`, `PATH_ACCESS_WAIT`, `PendingPathAccess` (its `into_proto` becomes a function of the service), `PathAccessOutcome`, `PathAccessAnswerError` |
| `notification_relay` | `RELAY_SESSION_NOTIFICATIONS`, `FOLLOW_SESSION_NOTIFICATIONS`, `is_relay_tool`, `RelayedRecord`, `RelayRequest`, `RelayAck`, `FollowRequest` |
| `pull_requests` | `PrRepo` |
| `session_messages` | `MAX_MESSAGE_BYTES`, `refuse_a_bad_message_text(text: &str) -> Result<(), String>` |
| `orchestrator_presence` | `PEER_PRESENCE_TIMEOUT` |

To `api`, because they name a notification or its record, with the methods they have:

| Module | Items |
|---|---|
| `project_notifications` | `ProjectNotificationRecord`, `ProjectNotificationScope`, `NotificationRead`, `NotificationWait`, `RelayedBatch`, `RelayedAppend`, `SessionsBaseFor`, `PROJECT_NOTIFICATION_CAPACITY`, `record_json_on`, `record_from_json`; `ProjectNotificationLog::records` becomes `ProjectNotificationRecord::is_kept_of(notification: &SessionNotification) -> bool` |
| `session_watches` | `WatchKind`, `WatchFilter`, `WatchOwner`, `WatchOptions`, `SessionWatch`, `ListedWatch`, `WatchDelivery`, `WatchEnd`, `WatchEndReason`, `StreamPick`, `StreamRefusal`, `StreamBatch`, `StreamedEvent`, `MAX_WATCH_TTL_SECS` |
| `session_waits` | `WaitScope`, `PendingWait`, `WaitRegistration`, `ReplacedWait`, `WaitStopped`, `WaitStopRefusal`, `WaitStopCause` |
| `session_inbox` | `InboxMessage`, `InboxRead` |
| `session_answers` | `AnsweringCaller`, `QuestionAnswer`, `AnsweredPermission`, `AnsweredQuestion`, `AnswerRefusal` |

`record_json_on` and `record_from_json` are codecs of a value, as the hook codecs the api holds already.

### 3. Ports

```rust
// api::session_watches. The implementation holds the log beside the store, so no method takes it.
pub type WakeDelivery = Box<dyn FnOnce(WatchDelivery) -> Pin<Box<dyn Future<Output = Result<(), String>> + Send>> + Send>;
#[async_trait] pub trait SessionWatches: Send + Sync {
    async fn create(&self, owner: &WatchOwner, filter: WatchFilter, options: WatchOptions, ttl: Duration, now_unix_ms: u64) -> Result<SessionWatch, String>;
    async fn list(&self, owner: &WatchOwner, now_unix_ms: u64) -> Vec<ListedWatch>;
    async fn renew(&self, owner: &WatchOwner, watch_id: &str, ttl: Duration, wake_when_idle: Option<bool>, now_unix_ms: u64) -> Result<SessionWatch, String>;
    async fn cancel(&self, owner: &WatchOwner, watch_id: &str) -> Result<(), String>;
    async fn take_delivery_leaving(&self, owner: &WatchOwner, now_unix_ms: u64, left: &[String]) -> WatchDelivery;
    async fn deliver_wake(&self, owner: &WatchOwner, now_unix_ms: u64, deliver: WakeDelivery) -> Result<bool, String>;
    async fn has_live_waking_watches(&self, owner: &WatchOwner, now_unix_ms: u64) -> bool;
    async fn take_stream_batch_picking(&self, owner: &WatchOwner, stream_id: Option<&str>, watch_ids: &[String],
        ack_seq: Option<u64>, pick: &StreamPick, now_unix_ms: u64) -> Result<StreamBatch, StreamRefusal>;
    // asked by the activity service's host, `tddy-session-lifecycle`
    async fn has_activity_watch(&self, project_id: &str) -> bool;
    async fn wants_activity(&self, project_id: &str, session_id: &str, orchestrator_session_id: Option<&str>) -> bool;
}
// api::session_waits
pub trait SessionWaits: Send + Sync {
    fn register_wait(&self, owner: &WatchOwner, wait_id: &str, scope: WaitScope, deadline_unix_ms: u64, now_unix_ms: u64) -> WaitRegistration;
    fn pending_waits_of(&self, owner: &WatchOwner, now_unix_ms: u64) -> Vec<PendingWait>;
    fn pending_waits_in_project(&self, project_id: &str, now_unix_ms: u64) -> Vec<PendingWait>;
    fn stop_own_wait(&self, owner: &WatchOwner, wait_id: &str, now_unix_ms: u64) -> Result<WaitStopped, WaitStopRefusal>;
    fn cancel_wait(&self, project_id: &str, wait_id: &str, os_user: &str, now_unix_ms: u64) -> Result<WaitStopped, WaitStopRefusal>;
    fn watch_wait_stop(&self, wait_id: &str) -> tokio::sync::watch::Receiver<Option<WaitStopCause>>;
}
// api::session_inbox
#[async_trait] pub trait SessionInbox: Send + Sync {
    async fn read_messages(&self, recipient: &WatchOwner, after_message_id: Option<&str>, limit: Option<usize>, now_unix_ms: u64) -> Result<InboxRead, String>;
    fn received_message(&self, recipient: &WatchOwner, message_id: &str) -> Option<InboxMessage>;
}
/// What a session host keeps for its orchestrators, given as one object.
pub trait SessionFollowing: SessionWatches + SessionWaits + SessionInbox {}

// api::project_notifications
#[async_trait] pub trait ProjectNotifications: Send + Sync {
    fn read(&self, scope: &ProjectNotificationScope, cursor: &str, limit: Option<usize>) -> Result<NotificationRead, String>;
    async fn wait(&self, scope: &ProjectNotificationScope, cursor: &str, timeout: Duration) -> Result<NotificationWait, String>;
    fn head_seq(&self, project_id: &str) -> u64;
    fn append_relayed(&self, batch: RelayedBatch) -> anyhow::Result<RelayedAppend>;
    /// The body of today's `record_unreachable_follow` in `project_home_watches.rs`.
    fn record_unreachable_follow(&self, project_id: &str, follow: &CodebaseHostSubscription, reason: &str, now_unix_ms: u64) -> anyhow::Result<()>;
    /// The body of today's `record_follow_recovery`.
    fn record_follow_recovery(&self, project_id: &str, follow: &CodebaseHostSubscription, now_unix_ms: u64) -> anyhow::Result<()>;
    /// `NotificationRelay::open_on`, over this log.
    fn open_relay(self: Arc<Self>, ports: Arc<dyn RelayPorts>, state_dir: &Path) -> anyhow::Result<Arc<dyn NotificationRelaying>>;
}
// api::notification_relay, with `RelayPorts` as it is
#[async_trait] pub trait NotificationRelaying: Send + Sync {
    async fn run(self: Arc<Self>, retry: Duration);
    fn follow(&self, request: &FollowRequest);
    fn has_activity_interest(&self, project_id: &str, session_id: &str) -> bool;
}
// api::session_answers
pub trait SessionAnswers: Send + Sync {
    fn answer_permission(&self, sessions_base: &Path, this_daemon_instance_id: &str, caller: &AnsweringCaller, target: &str,
        answer: PermissionAnswer, message: Option<String>) -> Result<AnsweredPermission, AnswerRefusal>;
    fn answer_question(&self, sessions_base: &Path, this_daemon_instance_id: &str, caller: &AnsweringCaller, target: &str,
        request_id: &str, answers: Vec<QuestionAnswer>) -> Result<AnsweredQuestion, AnswerRefusal>;
}
// api::path_access
#[async_trait] pub trait PathAccess: Send + Sync {
    fn request(&self, session_dir: &Path, session_id: &str, paths: Vec<PathBuf>, mode: PathGrantMode, reason: String) -> Result<PendingPathAccess, String>;
    fn withdraw(&self, request_id: &str);
    async fn wait(&self, request_id: &str, wait: Duration) -> PathAccessOutcome;
    /// `PathGrantStore::open_on(fs, session_dir).grants()`.
    fn grants(&self, session_dir: &Path) -> std::io::Result<Vec<PathGrant>>;
}
// api::pull_request_watch
#[async_trait] pub trait PullRequestWatch: Send + Sync {
    fn subscriptions_of(&self, session_id: &str) -> Vec<(PrRepo, u64)>;
    async fn sync_session(&self, os_user: &str, project_id: &str, session_id: &str, repo: &PrRepo, assigned: &[u64]);
}
```

Implemented in `tddy-session-activity`: `SessionFollowing` by a new `LoggedSessionWatches { store: Arc<SessionWatchStore>, log:
Arc<ProjectNotificationLog> }`; `ProjectNotifications` by `ProjectNotificationLog`; `NotificationRelaying` by
`NotificationRelay`; `SessionAnswers` by a new `HostSessionAnswers { pending: Arc<PendingAnswers>, fs: Arc<dyn Fs> }`; `PathAccess`
by `PathAccessRequests`; `PullRequestWatch` by `PrWatcher`. `deliver_wake` calls `deliver_wake_with`.

### 4. Injection, and what happens without it

`DaemonSessionHost` hands the ports out. `tddy-session-lifecycle` keeps naming the implementation until n81.

| Accessor | Answers | Where it comes from |
|---|---|---|
| `session_watches()`, `with_session_watches(…)` | `Option<Arc<dyn SessionFollowing>>` | `tddy-daemon`: `mount.rs` builds `LoggedSessionWatches` from what `open_shared.rs` opens |
| `project_notification_log()`, `with_project_notification_log(…)` | `Option<Arc<dyn ProjectNotifications>>` | `tddy-daemon`: `mount_host.rs` |
| `session_notification_bus()` | `Option<Arc<dyn NotificationPublisher<SessionNotification>>>` | the bus `tddy-daemon` installs; the host keeps the concrete one for `subscribe_clients` |
| `session_answers()` | `Arc<dyn SessionAnswers>` | the host's `PendingAnswers` and `fs` |
| `path_access()` | `Arc<dyn PathAccess>` | the host's `PathAccessRequests` |
| `pr_watcher()` | `Option<Arc<dyn PullRequestWatch>>` | the host's watcher |
| `notification_relay_handle()` | `Arc<OnceLock<Arc<dyn NotificationRelaying>>>` | filled by `start_notification_relay`, as today |
| `labels_without_agents()` | `Arc<dyn SessionLabels>` | `SessionLabelRule::new(fs, None)` |

What a missing port does, so that nothing is dropped in silence:

- **Watches, waits, inbox, log**: the refusals of today, `NO_SESSION_WATCHES` and `NO_NOTIFICATION_LOG`. A host can no longer have
  watches without a log.
- **Bus**: `PostSessionMessage` and an automation's message refuse, as today. Two places drop a notice without a word today
  and get a warning that names the session: the announcement of a path-access request, and a work-queue change
  (`ActivitySink::on`, `publish`). Both go on as before.
- **Unreachable follow without a log**: today it returns in silence; it gets a warning naming the session and the host.
- **Relay**: a host without a log starts none, as today; a relay that does not open is an error in the log, as today.
- **PR watch**: a host with none syncs none. It gets a debug line, not a warning: every edit of a queue passes there, and a
  host without a GitHub inbox has nothing to watch.

### 5. Callers in `tddy-daemon-rpc`

| File (`src/`) | What it uses now |
|---|---|
| `exec_tool.rs`, `work_queue.rs`, `project.rs` | the accessors above |
| `exec_tool/project_home_watches.rs` | `SessionFollowing`, `ProjectNotifications`; the two record functions keep their log lines and call the port |
| `exec_tool/project_home_watch_stream.rs` | the streams, waits and log ports |
| `exec_tool/project_home_inbox.rs`, `exec_tool/watch_events.rs` | the log port, `take_delivery_leaving` |
| `exec_tool/watch_wake.rs` | `deliver_wake`, `session_records().sessions_in(…)`; the closure is boxed |
| `exec_tool/session_messages.rs`, `session_messages/{inbox_watch,remote_recipient}.rs` | the inbox, publisher and label ports |
| `exec_tool/automation_runner.rs` | `WatchKind::of_notification`, `is_kept_of`, `phase_of` from the rules, publisher and labels |
| `exec_tool/notification_relay.rs`, `exec_tool/ports.rs` | `open_relay`, `RelayPorts`, `append_relayed`, the relay values |
| `exec_tool/{path_access,orchestrator_reach,role_guard}.rs` | `PathAccess`. `granted_write`, `granted_write_path` and `build_reach` take `&dyn PathAccess` for the grants |
| `exec_tool/lsp_roots.rs` | the store of step 1 |
| `exec_tool/project_home/{answer,daemon_home,listing}.rs`, `project/{project_sessions,pending_waits}.rs` | `SessionAnswers`, `SessionRecords`, `SessionWaits` |
| `exec_tool/work_queue_tools/{pr_watch_sync,stack_tools,group_stack_sync}.rs`, `work_queue/links.rs` | `PullRequestWatch`, `PrRepo` |
| `work_queue/{land,move_activity,stack_follow,work_queue_queries}.rs`, `exec_tool/work_item_git_tools.rs`, `work_item_git_tools/{item_git_legs,git_work/land_ops}.rs` | the module of step 1 and the publisher |
| `work_queue/{pull_base_rpc,branch_reads}.rs` | `session_records().branch_claims(live)` for the `DaemonSessionListing` they reach through `tddy-session-lifecycle` |
| `work_queue/{repoint_rpc,item_writes,work_queue_queries}.rs` | `session_records().work_queue_json(…)` for `session_list_enrichment::work_queue_json_of`, reached the same way |

Names that `tddy-daemon-rpc` no longer uses, because a port method stands for them: `AnswerContext`;
`codebase_connection_activity`, `unreachable_host_activity`, `follow_refusal_needs_recording`, `follow_recovery_needed` and
`CodebaseHostTransition` (the two record methods); `list_sessions_in_dir_on` (`sessions_in`); `SessionNotificationBus` (the
publisher), and `RecordingSessionNotificationSubscriber` in unit tests (step 6). `idle_transitions::{phase_of, ActivityPhase}`
are in the rules already: a path edit.

In `tddy-session-lifecycle`: `svc_session_watches_wiring.rs`, `svc_project_notification_log_wiring.rs`, `svc_host_builders.rs`,
`svc_host_groups.rs`, `svc_activity_ports.rs` (`SessionsAWatchOrFollowAsksFor` holds the ports), `tests/project_home_support/mod.rs`
(it builds `LoggedSessionWatches`). Path edits for the moved values: `tddy-daemon`, `tddy-session-lifecycle`.

### 6. Suites

They keep every assertion. To the new `whole/activity-tests`, because they open the real stores, fixtures named with
`#[path]`: `activity_watch`, `cross_host_watch`, `notify_operator_tool`, `path_access_elicitation`, `project_automations_rpc`,
`project_home_automation_events`, `project_home_automation_tools`, `project_home_pending_waits`,
`project_home_session_ended`, `project_home_session_watch`, `project_home_wait`, `project_home_watch_stream`,
`project_home_watch_wait_windows`, `project_home_watch_wake`, `session_messages`, `watch_follow_unreachable_host` (each
`_acceptance.rs`).

- The store builders of `tests/support/mod.rs` go with them, into the part's own support file: `a_host_logging_notifications`,
  `a_host_recording_notifications`, `a_host_relaying*`, `a_host_running_automations`, `a_host_signing_without_relay`,
  `a_host_streaming_watches*`, `a_host_waking_orchestrators`, `a_host_watching_sessions`. They use the hook #1637 adds.
- `cross_host_answer_wait_acceptance` stays: it names one constant, now in the rules. `async_start_acceptance` stays: it lists
  sessions through the host's `session_records()`.
- `orchestrator_reach_acceptance` is in `whole/worktree-tests` after #1637. That part gains `tddy-session-activity`.
- Unit tests of `work_queue/{land/tests,move_activity,stack_follow}.rs` and the two suites of step 1 publish on a
  `NotificationPublisher` double that keeps what it is given, in place of a bus with a recording subscriber.
- `watch_wake.rs` and `exec_tool.rs`: their unit tests take path edits.
- The other suites get their answers, path access and records from the host, which builds them, so they do not move. Before
  `/green` moves a suite it runs those once; one that fails for want of a store moves too, and is added here. The list comes
  from reading, not a run.
- **New:** a wake that the boxed delivery refuses leaves its events for the next answer; the three warnings of step 4; the two
  record functions of `ProjectNotifications` (`tests/follow_unreachable_record.rs` has their cases).

### 7. Manifests and docs

- `BUILD.bazel` of `tddy-daemon-rpc`: the api and the rules for the crate. `Cargo.toml` keeps `tddy-session-activity` with a
  comment, because an api has no Cargo package.
- The new part: `Cargo.toml`, `BUILD.bazel`, README, root `Cargo.toml` and `BUILD.bazel`, `crates.json`; the labels in
  `bazel/acceptance/`.
- `tddy-session-activity/docs/{session-notifications,agent-activity}.md` and its api README; `docs/architecture.md` of
  `tddy-daemon-rpc`.
- For `/green`: `//tools/flat-dependencies:all`; units and suites of `tddy-session-activity` and its wiring part; the units of
  `tddy-daemon-rpc`, the suites that move and those that stay; every test target of `tddy-session-lifecycle`, `tddy-daemon`,
  `tddy-room-testkit` and `tddy-desktop` built.

## Decisions

- **Ports, not a library.** The stores keep state between calls and write files; an api may hold neither, nor may a library.
- **The watch port has no log parameter.** Every method of the store that reads the log takes it from the caller today, and
  each caller passes the host's one log. The implementation holds both.
- **`work_queue_activity` and `lsp_roots` move instead of getting a port.** `tddy-daemon-rpc` is their only user, as with the
  cache #1637 moves. A port would have one implementation and hide a formatting function.
- **The two codebase-follow records become methods of the log.** They read the newest record, decide and append: rules of
  the log. The alternative puts the text of a notification into the api.
- **Labels without agents are kept apart.** The three callers pass `None` today, so a session without a name or a worktree can
  be called by its workflow goal here and by its short id in the drawer. The port keeps that. Whether it should is a
  question for a later change, not for a refactor.
- **Three silent drops become warnings.** They are log lines; what is returned does not change.
- **One PR.** P144 is gone only with the last use. By area it would be three PRs that each rewrite `ProjectHomeHost`, the host
  accessors and the support file.
- **4/5, not 5/5**: about 60 files, but each edit is a type or a path. The two risky places are the boxed wake delivery and
  the pairing of store and log.
- **Self-review of the contract (2026-12-31):** commit 2 deletes one file. Every name a grep of `src/` and `tests/` finds has a
  line in steps 1 to 6. The five uses that go through re-exports of `tddy-session-lifecycle` are no edge of this row; they
  are taken along so that n81 can drop the re-exports.

## TODO

- [ ] Rebase onto `master` after 70 and #1637; repeat the greps of steps 5 and 6.
- [x] The two moved modules (`work_queue/activity.rs`, `exec_tool/lsp_root_store.rs`), with the two suites of the first
  on a publisher double. Built and run with `-Dwarnings`: the unit tests of `tddy-daemon-rpc` and the two suites.
  Package docs of `tddy-session-activity` still name the old place; they change at wrap.
- [ ] Values to rules and api, in commits of their own. Every inherent and `From` impl of a value moves with it (orphan
  rule); `StreamPick::picks` becomes a function of the store; `record_json_on` and `record_from_json` take `storage/dto.rs`
  with them; the api gains `tool-engine/api`; no old path is re-exported, so the suites of `tddy-session-activity` change too.
- [ ] Ports, implementations, accessors, `tddy-daemon`.
- [ ] Callers; warnings.
- [ ] Suites and support moved; doubles; new tests.
- [ ] `lines.py`; numbers corrected here. Manifests, docs; guard green with the row gone.
