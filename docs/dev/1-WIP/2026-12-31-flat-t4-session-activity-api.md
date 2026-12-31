# flat-t4 n70: agent launch and split sessions on session activity's api (#flat-t4 70)

**Type**: Refactor
**Complexity**: 3/5
**Snapshot mode:** full

## Responsibility

- First of two PRs that take callers of `tddy-session-activity` off its implementation.
- `tddy-agent-launch` and `tddy-session-split` stop naming `tddy-session-activity`, tests included. They name its api.
- The api gets the session listing, the row enrichment, session deletion, the answer-wait record, the presenter observers,
  the codebase-host watch and the notification subscriber. They are shaped for
  `tddy-daemon-rpc` (70b) and `tddy-session-lifecycle` (n81) as well.
- No behaviour changes: every port method calls the function that is called today, with the same arguments.

## Rows cut

| Row | From | To |
|---|---|---|
| P26 | `tddy-agent-launch` | `tddy-session-activity` |
| P331 | `tddy-session-split` | `tddy-session-activity` |

The other two rows the node map names:

- P144 (`tddy-daemon-rpc`) is cut by 70b, `feature/flat-t4/session-activity-daemon-rpc`, planned now. n85 loses the row.
- P303 (`tddy-session-lifecycle`) stays with n81. The reason, and what n81 gets from here, is in _P303_ below.

P246 (`tddy-session-activity` to `tddy-coding-agent-specs`) belongs to #1640 and P256 to #1635. Neither is touched here.

## Boundaries

- Classes touched: `tddy-session-activity`, `tddy-agent-launch`, `tddy-session-split`, `tddy-session-lifecycle` (deep
  modules); `//packages/tddy-session-activity/api:api` (interface); `tddy-session-activity/rules` (library);
  `tddy-session-lifecycle/whole/wiring-tests` and `tddy-worktree-service/whole/wiring-tests` (tests-only wiring).
- No new package, no new external crate in the workspace, no new allowlist row.
- New edges:
  - `tddy-session-activity/api` -> the interfaces `tddy-daemon-kernel/api`, `tddy-changeset/api`, `tddy-toolcall/api`,
    `tddy-coding-agent-specs/api`, `tddy-session-files/api`, `tddy-projects/api`, `tddy-worktree-service/api`; the contract
    `tddy-git-exec/contract`; the library `tddy-worktree-service/rules` (new in #1635); the crates `anyhow` and `tokio`.
    None of these reaches `tddy-session-activity` on `master` (read from the BUILD files). Check it again after #1635,
    which adds four interfaces to `tddy-worktree-service/api`;
  - `tddy-agent-launch` and `tddy-session-split` -> `//packages/tddy-session-activity/api:api`, and to
    `tddy-session-activity/rules` where they name a rule.
- An api holds no behaviour: the new modules are port traits, values and one protocol constant.
- Not touched: `tddy-spawn`, `tddy-supervisor`, `tddy-remote-shell`, every proto, and how a target or another OS user is
  reached.
- Size (`lines.py`, production / tests; "after" is an estimate and does not count what #1635 and #1640 move first):

| Package | Now | After, about |
|---|---|---|
| `tddy-session-activity` | 11,315 / 11,692 (over the limit) | 11,220 / 11,750 |
| `tddy-session-activity:api` | 432 / 0 | 740 / 0 |
| `tddy-session-activity/rules` | 254 / 214 | 280 / 230 |
| `tddy-agent-launch` | 36,145 / 20,991 (over the limit) | 36,130 / 20,850 |
| `tddy-session-split` | 4,227 / 2,264 | 4,220 / 2,320 |
| `tddy-session-lifecycle` | 20,087 / 44,916 (over the limit) | 20,110 / 44,916 |
| `tddy-session-lifecycle/whole/wiring-tests` | 0 / 3,740 | 0 / 3,950 |

  Treatment of the three packages over the limit: values and traits leave `tddy-session-activity`; `tddy-session-lifecycle`
  gains about 20 lines of injection. Splitting them is not this node's work.

## Placement

**Streak:** `#flat-t4`, node 70, slice 1 of 2
**Unit:** standalone
**Base:** `master`
**Branch:** `feature/flat-t4/session-activity-api`
**Why standalone:** what it needs lands on `master` first. The draft holds only the plan and the contract; it is rebased
onto `master` before `/green`.

## Dependencies

Landing order: **#1629, #1633, #1634, #1635 to #1638, #1640, then 70, 70b.**

| PR | What it shares with this one |
|---|---|
| #1635 (n23b, draft) | **Needed.** `HostWorktrees`, `tddy-worktree-service/rules::branch_owner`, the changed `delete_session_directory_on` and `AsUserDeletion`. Same files in `tddy-agent-launch`, `tddy-session-split` and `tddy-session-activity` |
| #1640 (n55b, P246, draft) | **Overlap.** It changes the `agents` parameter of `resolve_session_label`, `apply_session_list_status_to_proto`, `worktree_removal_applies_to` and `delete_session_directory_on` to `Option<&dyn CodingAgents>`, and edits their call sites in `session_coordinate_handlers.rs`, `as_user_session_deletion.rs`, `split_ports.rs`. After this PR those call sites pass no agents at all: `HostSessionRecords` holds them. This PR does not need #1640, but it is smaller the other way round |
| #1633 (n72, draft) | `launch_ports.rs`, lifecycle `lib.rs`, `test_util.rs` |
| #1629 (n41, draft) | `handler_state.rs` |
| #1620, #1625, #1628, #1631, #1632 | manifests; textual only, as far as their file lists show |

If #1640 has not landed, `HostSessionRecords` holds `Option<Arc<CodingAgentRegistry>>` in place of
`Option<Arc<dyn CodingAgents>>`. No port names either type, so nothing else differs.

The user is changing how the daemon, the supervisor and the per-user services are spawned, and the SSH and Coder
protocol. Nothing here moves or edits those items.

## Draft PR contract

- [ ] Commit 1: this changeset.
- [ ] Commit 2: `P26.json` and `P331.json` are deleted. `guard_test` then fails on exactly those two edges.
- No stubs are pushed.

## Green wave

After #1635, and after #1640 if it is ready. One lane.

## Plan

### 1. Values and constants that move

Moved as they are. The implementation imports them; it re-exports nothing at the old path, so every caller, here and in
the crates that keep the implementation, names the new one.

| Item | From | To |
|---|---|---|
| `SessionEntry`, `SessionLiveness` | `session_reader` | `api::session_records` |
| `TranscriptLine` | `service/transcript_lines.rs` | `api::transcript_line` |
| `SESSION_NOT_REGISTERED_YET` (`"session not found"`) | `service.rs` | `api::hook_request` |
| `SessionNotificationSubscriber` | `session_notifications` | `api::notification_subscriber` |
| `OwnSessionSshKeys`, `SharedOwnSessionSshKeys` | `service/own_session_ssh_key.rs` | `api::own_session_ssh_keys` |
| `CodebaseHostSubscription` | `codebase_connection` | `rules::codebase_connection` |
| `is_daemon_managed_worktree(worktree: &Path) -> bool` | `session_deletion` | `rules::managed_worktree` |

The two traits keep their signatures:

```rust
#[async_trait] pub trait SessionNotificationSubscriber: Send + Sync {
    fn name(&self) -> &'static str;
    fn wants(&self, notification: &SessionNotification) -> bool;
    async fn deliver(&self, notification: &SessionNotification) -> anyhow::Result<()>;
    fn client_relay(&self) -> Option<broadcast::Receiver<SessionNotification>> { None }
}
#[async_trait] pub trait OwnSessionSshKeys: Send + Sync {
    async fn settle(&self, os_user: &str, session_id: &str, request: SshKeyRequest) -> SshKeyResponse;
}
```

Already in the api, so only the path changes: `hook_decision::{question_decision_json_for, permission_decision_json}`,
`hook_request::{session_status_request, agent_activity_request}`, `process_probe::is_pid_alive`.

### 2. The ports

`api::session_records`:

```rust
/// The sessions a sessions directory holds.
pub trait SessionCatalog: Send + Sync {
    /// `session_reader::list_sessions_in_dir_on`.
    fn sessions_in(&self, sessions_base: &Path, live: &LiveSessions) -> anyhow::Result<Vec<SessionEntry>>;
    /// `session_reader::DaemonSessionListing`, as the branch-owner rule reads it.
    fn branch_claims(&self, live: LiveSessions) -> Box<dyn branch_owner::SessionListing>;
    /// `session_list_enrichment::apply_session_list_status_to_proto`.
    fn enrich_row(&self, context_docs: &dyn SessionContextDocs, session_dir: &Path, entry: &mut ProtoSessionEntry) -> anyhow::Result<()>;
    /// `session_list_enrichment::work_queue_json_of`; first caller in 70b.
    fn work_queue_json(&self, session_dir: &Path) -> String;
}
/// The deletion of a session's record, and what decides whether its worktree goes with it.
pub trait SessionDeletion: Send + Sync {
    fn worktree_removal_applies_to(&self, session_type: &str) -> bool;
    fn records_its_own_worktree(&self, session_dir: &Path, worktree: &Path) -> bool;
    fn delete_session_directory(&self, git: &GitProgram, sessions_base: &Path, session_id: &str,
        projects: Option<(&dyn ProjectStore, &Path)>, worktrees: Option<&dyn HostWorktrees>) -> Result<(), Status>;
    fn delete_session_directory_keeping_worktree(&self, sessions_base: &Path, session_id: &str) -> Result<(), Status>;
}
pub trait AnswerWaitRecord: Send + Sync {
    /// `answer_wait::record_answer_wait_on`.
    fn record_answer_wait(&self, session_dir: &Path, wait: Duration) -> std::io::Result<()>;
}
/// What a session host asks of its session records, given as one object.
pub trait SessionRecords: SessionLabels + SessionCatalog + SessionDeletion + AnswerWaitRecord {}
```

`api::presenter_observers` and `api::codebase_host_reports`:

```rust
pub trait PresenterObservers: Send + Sync {
    fn maybe_spawn_presenter_observer(&self, os_user: &str, session_id: &str, grpc_port: u16);
}
pub trait CodebaseHostWatch: Send + Sync {
    fn subscribe(&self, subscription: CodebaseHostSubscription);
}
```

Implemented in `tddy-session-activity`:

- `SessionRecords` by a new `HostSessionRecords { fs: Arc<dyn Fs>, agents: Option<Arc<dyn CodingAgents>> }` in
  `src/session_records.rs`. Each method is one call of today's function. `SessionLabelRule`, which holds the same two
  fields, stays for its other users.
- `PresenterObservers` by `PresenterObserverDeps`; `CodebaseHostWatch` by `CodebaseConnectionWatcher`.
- `NotificationPublisher<SessionNotification>` exists, and `SessionNotificationBus` implements it already.

### 3. Injection, and what happens without it

`tddy-session-lifecycle` holds the implementation until n81 cuts P303, so `handler_state.rs` builds the ports from what it
hands over today. n81 moves the construction to `tddy-daemon`.

| Field | Today | Becomes |
|---|---|---|
| `LaunchSessions.session_records`, `SplitSessions.session_records` | - | `Arc<dyn SessionRecords>`, from `DaemonSessionHost::session_records()`: the host's `fs` and its `launch_coding_agents().agents_shared()` |
| `LaunchSessions.presenter_observer_deps` | `PresenterObserverDeps` | `presenter_observers: Arc<dyn PresenterObservers>` |
| `LaunchSessions.session_notification_bus` | `Option<Arc<SessionNotificationBus>>` | `Option<Arc<dyn NotificationPublisher<SessionNotification>>>` |
| `CaptureAnnouncer.bus` | `Arc<SessionNotificationBus>` | `Arc<dyn NotificationPublisher<SessionNotification>>` |
| `SplitSessions.codebase_connections` | `Option<Arc<CodebaseConnectionWatcher>>` | `Option<Arc<dyn CodebaseHostWatch>>` |
| `LaunchSessions.session_watches` | the watch store and the log | **removed**: written in `handler_state.rs`, read nowhere |

- `session_records` and `presenter_observers` are not optional: a host that gives none does not compile.
- `SplitSessions::watch_codebase_host` without a watcher logs a warning naming the session and its codebase host. Today it
  returns in silence. A daemon always installs the watcher (`runtime/mount.rs`), so only a bare host reaches this.
- A `None` bus keeps its documented meaning: the capture is taken, logged and not announced.

### 4. Callers in `tddy-agent-launch`

| File | Uses today | Becomes |
|---|---|---|
| `session_coordinate_handlers.rs` | `SessionEntry`, `list_sessions_in_dir_on`, `apply_session_list_status_to_proto` | the value; `sessions_in`; `enrich_row`. `ListingHost` and `read_and_enrich_own_sessions` also take the records; `coding_agents` stays, because the conversation tail reads it |
| `session_list_feed_ports.rs` (61, 346) | calls `read_and_enrich_own_sessions` | passes the records |
| `svc_ensure_project_home.rs` | `list_sessions_in_dir_on`, `SessionEntry` | `sessions_in`; the value |
| `supervised_start_checks.rs`, `svc_pr_status_for_caller.rs` (443) | `DiskSessionListing` over `list_sessions_in_dir_on` | the same adapter over `sessions_in(base, &LiveSessions::none())` |
| `svc_pr_status_for_caller.rs` (308) | `DaemonSessionListing::new(fs, live)` | `branch_claims(live)` |
| `session_entry_wire.rs` | `SessionLiveness` | the value |
| `supervised_signal.rs`, `svc_signal_session.rs` | `session_reader::is_pid_alive` | `api::process_probe` |
| `svc_signal_delete_session.rs` | `resolve_session_label`, `close_session_room`, the deletion | `label_for`; `self.session_rooms.close(session_id.trim())`, which is all the function does; `AsUserDeletion.records` |
| `workspace_branch_start.rs` | the deletion with `agents: None` | the records (see _Decisions_) |
| `claude_cli_spawn_steps.rs`, `cli_agent_steps.rs`, `opencode_cli_spawn.rs`, `svc_start_sandboxed_cli_harness_session/jail_hooks.rs` | `record_answer_wait_on(fs, …)` | `SessionWiringInputs` and the jail step take `&dyn AnswerWaitRecord` |
| `terminate_capture.rs`, `launch_ports.rs` | the bus, the observer deps, the watch store and log | step 3 |
| `target_messages.rs` | `SessionNotificationSubscriber` | the api trait |
| `target_ssh_key.rs` | `OwnSessionSshKeys`, `SharedOwnSessionSshKeys` | the api trait |
| `remote_hook_answer.rs`, `remote_hook_delivery.rs`, `transcript_follower.rs` | hook codecs, `SESSION_NOT_REGISTERED_YET`, `TranscriptLine` | the api path |
| `start_cut_branch.rs` | `is_daemon_managed_worktree` | `rules::managed_worktree` |

### 5. Callers in `tddy-session-split`

| File | Uses today | Becomes |
|---|---|---|
| `split_claude_cli_start.rs`, `svc_resume_split_wiring.rs`, `split_ports.rs` | `CodebaseHostSubscription` | the rules path |
| `split_ports.rs` | `CodebaseConnectionWatcher::subscribe`, `resolve_session_label` | `CodebaseHostWatch`; `label_for` |
| `svc_spawn_split_agent/launch.rs` | `record_answer_wait_on` | `record_answer_wait` |
| `as_user_session_deletion.rs` | the five deletion items | `AsUserDeletion` gets `records: &dyn SessionDeletion`; `delete_session_directory_as_user` and `delete_session_directory_via_shell` lose `agents` |
| `svc_start_sandboxed_codebase_session.rs` | the deletion with `agents: None` | the records |

### 6. Other crates that name a moved item

Path edits only, in a commit of their own. They keep their rows, or are wiring:

- `tddy-session-lifecycle`: `svc_activity_ports.rs`, `svc_activity_ports/hook_delivery.rs`, `svc_freeze_watchdog.rs`,
  `svc_shutdown_terminations.rs`, `session_notifications.rs` (its glob re-export no longer carries the subscriber trait);
- `tddy-daemon-rpc`: `automation_runner.rs`, `watch_wake.rs` (the subscriber), `project_home_watches.rs` (the
  subscription), `project_home/listing.rs`, `project/project_sessions.rs` (`SessionEntry`);
- `tddy-daemon`: `runtime/mount_host.rs` and `runtime/mount_host/open_shared.rs`; `tddy-desktop` and the wiring suites that
  implement the subscriber. `/green` lists them with a grep of each moved name before the first compile.

### 7. Suites

They keep every assertion.

| Suite | Change |
|---|---|
| `tddy-agent-launch/tests/host_launch_delivery_acceptance.rs` | moves to `tddy-session-lifecycle/whole/wiring-tests`: it delivers over the real bus. That part has every crate it uses |
| `tddy-agent-launch/tests/{transcript_follower_acceptance,local_own_session_ssh_key}.rs` | path edits |
| `tddy-agent-launch/src/host_session_socket_tests.rs` | `username_for_uid` becomes `id -un`, as `tests/support/mod.rs` reads it: a test needs no api for that |
| `tddy-agent-launch/src/cli_agent_steps/cli_agent_steps_tests.rs` | two sites that build `SessionWiringInputs` pass a double that keeps the recorded wait |
| `tddy-session-split/tests/split_room_hosting_port.rs` | a double of `SessionRecords`; the start under test stops at the room |
| `supervised_delete_worktree.rs` (in `tddy-worktree-service/whole/wiring-tests` after #1635) | passes `HostSessionRecords`; that part gains `tddy-session-activity` |

New tests:

- `HostSessionRecords` answers what the functions behind it answer, one test for each method that carries `agents`: the
  label, the row, `worktree_removal_applies_to`, the deletion;
- the split start records the wait it launches with, through the port;
- `watch_codebase_host` hands over the subscription it is given.

### 8. Manifests and docs

- `BUILD.bazel` of both callers: the api label for the crate's. An api has no Cargo package, so `Cargo.toml` keeps
  `tddy-session-activity` with a comment. The test dependencies follow.
- `bazel/acceptance/`: the label of the moved suite.
- `tddy-session-activity/api/README.md`, `docs/session-catalog.md`, `docs/session-notifications.md`.
- For `/green`: `//tools/flat-dependencies:all`; the units and suites of the two callers and of `tddy-session-activity`;
  every test target of `tddy-session-lifecycle`, `tddy-daemon-rpc`, `tddy-daemon` and `tddy-desktop` built.

## Every item the four callers use

The api is shaped for all of them. What each caller uses, from a grep of `src/` and `tests/`:

| Area | agent-launch, split (here) | daemon-rpc (70b) | session-lifecycle (n81) |
|---|---|---|---|
| Records | listing, branch claims, row, deletion, label, answer wait | listing, branch claims, `work_queue_json_of`, label | label, the two worktree questions of a close |
| Notifications | bus (publish), subscriber | the same, `ProjectNotificationLog` and its records, the relay | the same, and `has_activity_interest` of the relay |
| Watches | none | `SessionWatchStore`, waits, streams, inbox messages | `has_activity_watch`, `wants_activity` |
| Answers | none | `answer_permission`, `answer_question`, path access, path grants, LSP roots | `PendingAnswers`, `PathAccessRequests` (it makes both) |
| Watchers | codebase host: `subscribe` | `PrWatcher::sync_session`, the codebase-connection records | trunk, PR and codebase watchers, the freeze watchdog |
| Work queue | none | `WorkQueueActivities` and its event | none |
| Service | `TranscriptLine`, the refusal text, own SSH keys, presenter observers | none | `ActivityServiceImpl` and its ports |

The names for 70b are in its changeset. It adds ports to the api and changes none of this PR's.

## P303: why not now, and what n81 gets

None of the code P303 needs comes from the PRs n81 waits for (n66, n73, n78, n80). What makes it more than a PR is its
suites:

- Without the row, `tddy-session-lifecycle` cannot build the session records or the activity service, not even in a test:
  the guard takes no new `T` row. Of its 119 suites (36,522 lines without comments) 78 start, list or delete a session or ask the activity
  service (27,086 lines, by grep), and so do 10 unit-test modules (3,605 lines). A double of the records would weaken them,
  so they move to tests-only wiring parts. At 10,000 lines a part, that is three or more parts.
- n81 cuts P290, P304 and P306 as well, whose suites are expected to be largely the same. Moving them once is cheaper.

What it does then, on top of 70, 70b and #1640:

1. **The service.** `ActivityPorts`, `AnswerWaitPorts`, `WantsSessionActivity`, `OrchestratorPresence` and
   `PEER_PRESENCE_TIMEOUT` go to the api; every field is an interface type or, after 70b, a port. A factory port there,
   `fn activity_service(&self, parts: ActivityParts) -> Arc<dyn LocalActivity>`, builds what `svc_activity_ports.rs` builds
   with the `with_…` methods. `LocalActivity` is `ActivityService` with its streams named, plus `record_transcript_line`.
   It takes the agents as `Arc<dyn CodingAgents>`, so #1640 has to land first.
2. **The watchers.** Ports for `TrunkWatcher` (`subscribe`, `step`), `PrWatcher` (`watched_repos`, `watched_prs`,
   `on_pr_changed`, `sweep`) and `CodebaseConnectionWatcher` (`settle`). `TrunkSource`, `PrSnapshotSource` and
   `SubscriberLiveness`, which the host implements, go to the api. `TrunkPoller` is a type the host makes: the factory of
   the trunk watcher takes the feed, the repository and the branch in its place.
3. **Rules.** The freeze watchdog (`FreezeWatchdog`, `FreezeVerdict`, `Observation`) is a state machine without I/O that its
   caller owns.
4. **Construction** of `HostSessionRecords`, the answers, the path access and the stores moves from `handler_state.rs` and
   `svc_host_groups.rs` to `tddy-daemon`. The suites of `tddy-daemon-rpc` that rely on a host's own records then need the
   support hook that #1637 and 70b use.
5. **Re-exports go** (`lib.rs`, `src/session_notifications.rs`): `tddy-daemon`, `tddy-desktop`, `tddy-telegram-control` and
   the suites name the owner. `username_for_uid` needs a home that `coding_agent_launcher.rs` may use.

## Decisions

- **Two PRs, not one.** P26 and P331 share one injection point and the deletion chain, so they go together. P144 is a
  different surface: the stores, about 90 names and 18 suites. One PR would not be reviewable.
- **P144 does not wait for its stack (n84, n31, n85).** Nothing it uses from `tddy-session-activity` passes through the
  crates that stack cuts, and its suites keep a host with real records for as long as P303 stands.
- **P303 stays with n81**, for the reason in its section. Alternative: a PR per wiring part now, then the cut. It would move
  about 30,000 test lines ahead of the node that has three other rows on them.
- **One port object for the session records, holding the coding agents.** Every function behind it takes the registry. As
  a parameter it would put the registry, or the lookup port of #1640, in each signature and each caller.
- **Reads and writes go behind ports, not into a library over `&dyn Fs`.** The records are files, and a library does no
  I/O.
- **The two deletions that pass `agents: None` get the host's records.** Both delete a `workspace` session, which owns its
  worktree whatever agents exist: `worktree_removal_applies_to` answers `true` before it asks the registry. So the result
  is the same, and one parameter goes.
- **`daemon-rpc` keeps labels without agents.** It passes `None` to `resolve_session_label`, which can name a session by a
  workflow goal where the drawer does not. 70b keeps that with a `SessionLabels` of its own; it does not reuse the records.
- **A missing codebase watcher is logged, not refused.** A refusal would fail a start that works today on a bare host.
- **`LaunchSessions.session_watches` is deleted, not ported.** No code reads it. What asks for live waking watches is
  `watch_wake.rs` in `tddy-daemon-rpc`, through the store the session host gives it.
- **Self-review of the contract (2026-12-31):** commit 2 deletes two files, and each name the grep finds in the two crates,
  tests included, has a line in steps 3 to 7. Not proven until `/green` compiles it: the list in step 6, and that the
  split suite stops before it records a wait.

## TODO

- [ ] Rebase onto `master` after #1635 (and #1640); repeat the greps of steps 4 to 6.
- [ ] Values, traits, `HostSessionRecords`; path edits in a commit of their own.
- [ ] Callers, injection, doubles; the moved suite; new tests.
- [ ] `lines.py` for the packages above; numbers corrected here.
- [ ] Manifests, acceptance labels, docs; guard green with both rows gone.
