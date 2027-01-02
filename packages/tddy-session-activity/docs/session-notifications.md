# Session notifications (`tddy_session_activity::session_notifications`, `::session_notification_subscribers`)

## Overview

A **session notification** is "something happened in a session that an operator should know about".
The daemon publishes them onto a bus; subscribers declare which ones they want. The daemon's
**operator channel** (Telegram, when one is configured) is one subscriber; the
`StreamSessionNotifications` feed that drives `tddy-web`'s drawer indicators is another.

The bus, the subscriber trait (since a port, `api::notification_subscriber`) and the three builders moved here from `tddy-daemon` with `#unbundle`
node 7, along with the `activity.ActivityService` methods that publish onto them. A session's
**display label** stayed on the daemon's side, read from `session_list_enrichment` serving
`ListSessions` (family C), and `tddy-session-lifecycle` re-exports this module under the same name.

The event types — `SessionNotification`, `SessionNotificationKind`, `SessionNotificationSource` — are
defined in `tddy_daemon_kernel::session_notification`, because the kernel's operator-channel port names
them. They live in the kernel's `:api`, and this crate does not re-export them. This crate names no
Telegram crate.

The crate's reusable surface lives in two parts beside the implementation: `packages/tddy-session-activity/api`
(the hook request / decision codecs, the host's process-table probes, and the
[`NotificationPublisher`](../api/notification_publisher.rs), [`SessionNotificationSubscriber`](../api/notification_subscriber.rs)
and [`SessionLabels`](../api/session_labels.rs) ports) and `packages/tddy-session-activity/rules` (the pure hook-status vocabulary, the active/idle
transitions and the Antigravity guard). Both are re-exported by this crate, except the items that moved there after
the split (the subscriber trait among them), which are named at their `api` or `rules` path; a caller that needs only them takes no edge onto the implementation.

Before this existed, `telegram_notifier` *was* the notification system — one method classified the
event, rendered the copy, resolved the recipients and sent — so a second consumer could not be added
without reaching into it.

## The event

```rust
pub struct SessionNotification {
    pub session_id: String,
    pub label: String,       // the drawer label; see "Naming" below
    pub kind: SessionNotificationKind,     // Activity | AttentionRequired
    pub source: SessionNotificationSource, // ActivityStatus | AgentToolCall | Presenter | Agent | PendingQuestion | SessionEnded
    pub text: String,        // operator-facing line, rendered once at publish
    pub agent: Option<AgentNotification>, // what the agent wrote; Some only for source Agent
    pub ended: Option<SessionEndNotice>,  // how the agent ended; Some only for source SessionEnded
    pub activity_status: Option<String>,   // the status raised for; Some only for source ActivityStatus
    pub at_unix_ms: u64,
    pub os_user: String,     // owner; server-side only, never on the wire
}
```

`agent` carries an agent-written notification's structure — `title`, `body_markdown`, `level`
(`NotificationLevel`: `Info` | `Success` | `Warning` | `Error`), `sound` and the session's web
`link` (`#/sessions/<id>?host=<ActivityPorts::daemon_instance_id>`) — beside a `text` that is the title
alone, because each surface renders the body differently and none can recover structure from a
flattened line. `streams::session_notification_event` maps it onto `SessionNotificationEvent`'s
`title`, `body_markdown`, `level`, `sound` and `link` (empty for every other source).

`ended` carries how a session's agent ended (`SessionEndNotice { outcome, exit_code }`) for a
`SessionEnded` notification, raised by `tddy-session-lifecycle`'s agent-end forwarder when the
session manager announces the end (`#activity-wake` 1/3). The project notification log stores it as
`source: "session_ended"` with an `ended` object (omitted when `None`), so the project-home inbox
tools return it; Telegram declines the source and the drawer's dot ignores it.

`text` is rendered at publish rather than by each subscriber, so a chat message and the drawer's
tooltip read the same sentence. `os_user` is what scopes the stream — see **Authorization**.

## Naming

The label is resolved on the daemon's side of the boundary (`tddy-session-lifecycle`'s
`session_notifications` module, which keeps `SessionNotificationPublishing`), because `workflow_goal` comes from the
session-list enrichment that serves `ListSessions`. This crate receives the resolved label through
[`SessionLabels`](../api/session_labels.rs) — a port of its `api` part, implemented by the shared
rule — which is the seam.

`tddy_changeset_api::api::session_label::session_display_label(display_name, repo_path, workflow_goal, session_id)`
is the one rule: the name the session was given (`display_name`, trimmed; blank counts as none),
else the basename of `repo_path`, else `workflow_goal`, else the first eight characters of the id.
It mirrors `packages/tddy-session-web/src/utils/sessionDrawerLabel.ts` case for case, and the em-dash
display placeholder counts as absent on both sides.

`resolve_session_label(fs, agents, sessions_base, session_id)` reads through the filesystem port it is
given and performs the lookup from **the same four values
`ListSessions` reports** — anything else would agree with the drawer only until the two sources
diverged. It reads `display_name` and `repo_path` from the one `.session.yaml` parse, returns the name
when there is one, asks the worktree next, and pays for the goal lookup only when the rule will
consult it: this runs on every reported hook, twice per agent tool call.

## Classification

| Source | Input | Kind |
|---|---|---|
| `ActivityStatus` | `WaitingForInput`, `Done`, `UsageLimited` | `AttentionRequired` |
| `ActivityStatus` | `Started`, `Running`, `ExecutingTool` | `Activity` |
| `ActivityStatus` | `Ended`, unknown, empty | *no notification* |
| `AgentToolCall` | any `ReportAgentActivity` tool call | `Activity` |
| `AgentToolCall` | a tool call's end (`PostToolUse`), while some watch or follow asks for `activity` on its session | `Activity`, carrying the call's `ActivityItemNotice`; the project log records it — the only tool-call notification a log records |
| `Presenter` | a `ModeChanged` that awaits the operator (`tddy_daemon_kernel::operator_channel::awaits_operator`) | `AttentionRequired` |
| `Presenter` | `StateChanged`, `GoalStarted`, `BackendSelected` | `Activity` |
| `Presenter` | an autonomous mode, or an event carrying none | *no notification* |

## The bus

`SessionNotificationBus::publish` offers the notification to each subscriber whose `wants` returns
true, in registration order, awaiting each. **A `deliver` error is logged and swallowed**: publishing
happens inside `ReportSessionStatus` / `ReportAgentActivity`, which must still return `ok`, and one
subscriber's failure must not starve the others.

Dedupe lives in the **subscriber**, not the bus. The bus publishes every reported status so an
indicator can stay alive; a chat must not receive the repeats.

## Subscribers

**`OperatorChannelSubscriber`** — the bus adapter for the kernel's
[`OperatorChannel`](../../tddy-daemon-kernel/docs/daemon-kernel.md#ports) port.
`OperatorChannelSubscriber::new(channel)` takes a `SharedOperatorChannel`; its `name()` is the
channel's `id()`, `wants` asks the channel's `wants_notification` and `deliver` calls its
`on_notification`. `tddy-daemon`'s `runtime/mount_host.rs` registers one on the daemon's bus with the
same channel it installs on the session host — Telegram's, or `NoOperatorChannel`, which wants
nothing.

Telegram's channel (`TelegramDaemonHooks`, in
[`tddy-telegram-control`](../../tddy-telegram-control/docs/architecture.md)) takes `AttentionRequired`
**from the activity-status path only**. It declines `Activity` (that kind exists for indicators;
sending it would turn every tool call into a message) and declines `Presenter` (those elicitations
already reach the channel through `on_presenter_event`, keyboards and per-chat FIFO included — taking
them here would double-send). It dedupes per session with `LastDeliveredPerSession`, which lives in
`tddy-telegram-control`'s `telegram_session_subscriber` since #1580 (the chat-side state stays in that
crate). Recipients are
tracked-first, falling back to the configured broadcast list; when the tracking map cannot be read at
all it sends **nothing** rather than broadcasting.

**`SessionNotificationStreamSubscriber`** wants everything and pushes onto a `broadcast` channel
that `StreamSessionNotifications` subscribes to. Live-only: a replayed backlog would raise
indicators for turns that finished while the tab was closed.

**`ProjectNotificationLog`** (`project_notification_log`, `#home-inbox` 7/8) wants
`AttentionRequired` and appends it to the log of the session's project, which
`WaitProjectNotifications` and `ReadProjectNotifications` read. `tddy-daemon`'s `mount_host::open_shared`
opens it over the data dir before the bus is assembled and installs the same `Arc` on the session host
(`DaemonSessionHost::with_project_notification_log`).

- **Concurrency.** One `Mutex<ProjectState>` per project is held across the append (and a compaction),
  so the file's lines are in `seq` order and a record is in the window only once it is on disk. A
  per-project `tokio::sync::Notify` is woken with `notify_waiters` after the lock is released; a wait
  creates and `enable`s its `Notified` before it reads the window, so a record appended in between
  always wakes it.
- **Cursor of an empty page** is the newest `seq`, a deliberate divergence from the follow tools'
  "cursor unchanged": an unchanged empty cursor would let a wait "from now" skip what was published
  between two polls.
- **Storage** (`project_notification_log/storage.rs`): one serde DTO is both the file line and the
  tool's answer object. Compaction at twice the window writes a sibling `.jsonl.tmp`, `sync_all`s it,
  renames it over the file and syncs the directory. A torn last line (a crash mid-append) is ended
  with a line break on replay, so the next append does not run on into it.
- **Orchestrator.** `deliver` reads the session's changeset beside its record and stores its
  `orchestrator_session_id` on the `ProjectNotificationRecord` (the DTO omits it when `None`, and a
  line written without it replays as `None`). An unreadable changeset names no orchestrator; the
  record is still kept. `ProjectNotificationScope.started_by: Option<String>` keeps only the records
  naming that orchestrator (`started_by_me`).
- **Errors.** A session of no project is skipped with `Ok`; an unresolvable OS user or an unreadable
  record is an `Err` the bus logs. A failed compaction is logged and retried on the next append.
- **Dependencies.** The paging (`FollowPage`, `page_size`, `parse_cursor`) and `MAX_WAIT_MS` are
  `tddy-tool-engine`'s; the edge is acyclic, since tool-engine's tree holds no session-activity.
- **Activity status.** `notification_for_activity_status` sets `activity_status` to the wire status
  it was raised for; the log's DTO keeps it (`"activity_status"`, omitted when `None`, and a line
  written before records carried it reads back with none), so a finished turn and a wait for input
  stay told apart in a record.

## Session watches (`session_watches`)

An orchestrator's watches over the sessions it can see (`#activity-wake` 2/3): a filter — sessions
by id and/or `started_by_me`, fifteen kinds (`WatchKind`: `question`, `permission`, `turn_finished`,
`waiting_for_input`, `agent_notification`, `ended`, `message`, `trunk_commit`, `work_queue`,
`github_pr`, `activity`, `codebase_connection`, `host`, `became_idle`, `became_active`) — with its own position in the project
notification log and a required TTL of at most 24 hours (`MAX_WATCH_TTL_SECS` = 86 400, at most
`MAX_LIVE_WATCHES` = 16 live per orchestrator).

- **Matching.** `WatchKind::of(record)`: a `pending_question` with a permission question is
  `permission`, any other `pending_question` and a `presenter` record are `question`, an
  `activity_status` of `Done` is `turn_finished` and of `WaitingForInput` with no question is
  `waiting_for_input` (an activity-status record carrying a question matches nothing — its
  `pending_question` record already announced that prompt), an `agent` record is
  `agent_notification`, a `session_ended` record is `ended`, and an `agent_tool_call` record — a
  tool call's end, carrying an `ActivityItemNotice` — is `activity`, and a `became_idle` / `became_active` record is the kind of the same name. A `Host`-source record — a host of the watched
  session's hosts roster changed — is `host`, the roster owner's own activity (`session_watches/matcher.rs` matches it like its own trunk or message records). A record is selected when its
  session is named, or `started_by_me` and its `orchestrator_session_id` is the owner — always
  within the owner's project and OS user (the log's `records_after(project, os_user, seq)`, which
  excludes no session, so a watch can read its own orchestrator's end), and never the owner's own
  session. An `activity` event is further narrowed by the watch's `ActivityFilter`
  (`session_watches/activity.rs`: `tool_names`, `statuses` (`completed`, `error`), `text` — a
  regular expression compiled once per filter, matched per line over the notice's input and output
  — and `paths`, prefixes of the call's changed paths); every field narrows, an empty one matches
  everything.
- **Delivery.** `SessionWatchStore::take_delivery(owner, log, now)` ends what has ended, then reads
  each live watch's records after its position, unions the matches by `seq`, takes the oldest 50
  (`MAX_EVENTS_PER_ANSWER`), advances each watch's position past what it delivered, adds evictions
  to `lost`, and persists — one async lock per project serialises every operation on its state,
  and a per-owner **delivery guard** serialises every hand-over to one owner (below); together they
  make delivery exactly-once across concurrent calls. Nothing waiting is an empty delivery and no
  write. The daemon attaches a non-empty delivery to the orchestrator's tool answers as
  `watchEvents` (`tddy-daemon-rpc`); the store only hands it over.
- **Endings**, checked at every operation on the owner's watches: `now ≥ expires_at` is `expired`;
  the owner's own `session_ended` record after the watch's creation is `orchestrator_ended` (read
  through `records_after`, unscoped by session); every `session_ids` entry having a `session_ended`
  record after creation, with `started_by_me` off, is `sessions_ended`. An ended watch is removed
  and reported once in the next delivery's `ended`.
- **Persistence.** Per project at `<data dir>/projects/<project_id>/session-watches.json`, the
  whole file atomically rewritten (write, sync, rename, sync the directory) on every change and
  read once at open; an unreadable file is an error. Keyed by the orchestrator's session id, which
  `/clear` keeps.
- **The wake is opt-in.** `SessionWatch.wake_when_idle` (`WatchOptions` at `create`, `Some` at
  `renew` turns it on or off; serde default `false`, so a watch kept before the option existed does
  not wake). `deliver_wake_with(owner, log, now, deliver)` computes the delivery of the owner's
  **waking** watches alone — their events and their endings (a pending end carries the flag) — and
  advances positions and removes ended watches only when `deliver` succeeds; on failure nothing
  moves and nothing is persisted, so a wake whose paste failed delivers nothing and what was
  waiting waits on. Nothing waiting never calls `deliver`. A quiet watch's events and endings wait
  for a stream or `take_delivery`.
- **A wake's paste holds no project state.** `deliver` pastes into the orchestrator's terminal and
  waits for its echo — up to 5 s for an agent that never echoes — so it runs outside the project
  lock. Under the lock, `plan_delivery` (`session_watches/delivery.rs`) runs `apply_delivery` on a
  copy of the state and returns a `PlannedDelivery { delivery, commit: DeliveryCommit }`; the lock is
  dropped and `deliver` runs; only on success is the lock taken again and `commit_delivery` applies
  the `DeliveryCommit` — each of the owner's watches still live advances to its planned position,
  never back (a stream or collection that moved it further meanwhile keeps its place), the handed
  endings are taken, and a watch cancelled meanwhile is simply gone. A refused delivery commits
  nothing, so there is nothing to roll back.
- **Per-owner delivery guard.** `SessionWatchStore::deliveries` holds one async mutex per owner
  (`delivery_guard`). Every hand-over to that owner holds it — `deliver_wake_with` for its whole
  paste, `take_delivery`, and `take_stream_batch_picking` for its one locked step, never across a
  stream's wait — so what a wake is still pasting is never handed to the same owner again. Only that
  owner's own hand-overs wait; every other watch operation of the project goes on. The map keeps one
  small entry per owner ever seen and is not pruned.
- **Streaming.** `SessionWatchStore::take_stream_batch(owner, stream_id, watch_ids, ack_seq, log,
  now)` (`#activity-wake` 4/5) hands an orchestrator's watch events to a caller of
  `WaitSessionWatchEvents` — the agent itself or `tddy-tools monitor` — instead of to tool answers
  or a wake; `take_stream_batch_picking(…, pick, …)` hands only what a `StreamPick` picks: at most
  `max_events` (clamped to 1–50), of `kinds`, of `session_ids` (each empty for all). A `stream_id`
  of `None` starts a stream; the batch carries the id every later call presents. Under the project
  lock it first acknowledges — refused, `StreamRefusal`, when `ack_seq` is past what was handed or
  names a watch the stream does not hold — renews the stream's lease, and answers the picked records
  each watch still owes (union by `seq`, oldest first), the `lost` count and the ended watches,
  without advancing past them, so a batch the caller received but did not acknowledge is handed
  again. A new stream of the watch's own orchestrator takes the watch over at once and resumes from
  the last acknowledged position; the superseded stream's wait ends `replaced`, and its held call
  answers `stopped` with that cause — naming the wait that took over — instead of a refusal. A
  watch counts as streamed while a lease is held: the lease is in memory only, renewed by
  each call and lapsed `STREAM_LEASE_GRACE` (15 s; `with_stream_lease_grace` sets it) after the
  last one. Both `take_delivery` and `deliver_wake_with` skip a streamed watch entirely.
- **Exact acknowledgement.** A lease remembers the `seq`s of its watch's records in the stream's
  **latest** answer; `ack_seq` acknowledges those up to it, and nothing else. The watch's position
  then advances to `ack_seq`, but stops just before the first record past it the watch still owes,
  and the acknowledged records past the new position go to `SessionWatch.acked_above` (persisted,
  pruned as the position passes them). A watch **owes** a record (`watch_owes`) past its position,
  not in `acked_above`, that it matches — the test every delivery, `list`'s `waiting` and the
  inbox's already-delivered check use. So a record a pick left out stays pending for a later call,
  another stream or a tool answer, and an acknowledged one is never handed again, across restarts.
  The lease map and the acknowledgement live in `session_watches/stream.rs`; `StreamPick` and
  `StreamRefusal` in `session_watches/stream_call.rs`.
- `has_live_waking_watches(owner, log, now)` is the waker's live check; `has_live_watches` answers
  for any watch. This crate only answers them.
- **Pending waits.** Every held `WaitSessionWatchEvents` stream is a **wait** in the registry
  (`session_watches/waits.rs`, in memory only beside the leases — a daemon restart ends every
  wait): one entry per `stream_id`, holding the owner, the `WaitScope` its calls name, the time its
  first call started and its current call's deadline. `register_wait` records a call's wait — the
  same id re-registers, keeping its start and moving its deadline — and stops, as `replaced`, any
  other pending wait of the same owner holding one of the named watches, naming what it took in the
  answer. A wait past its deadline has ended `timed_out`; a cancel (`cancel_wait`, the operator,
  recording their OS user), an agent stop (`stop_own_wait`) or a replacement ends it at once and
  fires its `watch_wait_stop` receiver, so the held call answers `stopped` with the cause instead
  of holding on. Ended causes are kept one lease grace for the stream's late call;
  `pending_waits_of` / `pending_waits_in_project` list what is still pending, oldest first.

## Idle and active transitions (`idle_transitions`)

`idle_transitions` — part of the crate's pure `rules` library (`tddy_session_activity_rules::idle_transitions`,
re-exported here) — holds the one definition of a session being active: `phase_of(status)` is
`Active` for `Running` / `ExecutingTool`, `Gone` for `Ended`, and `Idle` for anything else — including
no status at all. `transition(previous, reported)` is the crossing a report makes: `BecameActive`
into `Active` from anything else, `BecameIdle` into `Idle` from `Active` or `Gone`, or from no status
at all (a session coming up), and nothing for a report that stays on its side or reports `Ended`.
`IdleTransition::watch_kind_name` is the watch kind it is matched as.

`report_session_status` reads the session's status from the metadata it loaded **before** its write,
so that value is the previous one, and publishes the transition after the status's own notification
as `SessionNotificationSource::BecameIdle` / `BecameActive` (`notification_for_idle_transition`,
`ACTIVITY`, carrying the reported `activity_status`). The project log keeps both; `WatchKind::of`
maps them to `became_idle` / `became_active`. They reach no operator surface:
`SessionNotificationSource::reaches_the_operator` is false for them, and the drawer relay and
`ReadProjectNotifications` ask it.

## The trunk watch (`trunk_watch`)

`TrunkWatcher` (`#orchestra` 5/9) watches each project's remote trunk for its orchestrators. It
holds one `ProjectPoller` per project — a `tddy_github::trunk_feed::TrunkPoller`, the trunk ref it
reports (`origin/main`), when it is next due and its `TrunkSubscription`s (project, OS user, session,
and the subscribing caller's GitHub user).

- **`subscribe`** builds a project's poller for its first subscriber through the `TrunkSource` port
  (the daemon's `HostTrunkSource`: `gh` or REST by the project's `local_gh`); an error names why
  the trunk cannot be watched and nothing is subscribed. **`unsubscribe`** drops a session and a
  poller left with none.
- **`step(now)`** first drops every subscriber the `SubscriberLiveness` port reports gone and every
  poller left with none, then polls each poller due, taking it out of the map while the poll is
  awaited so no lock is held across it. Each change becomes the lines `trunk_activity_text` words
  (one per landed commit, one per rewrite), each published once per subscriber as a
  `SessionNotificationSource::TrunkCommit`, `ACTIVITY`, labelled `orchestrator`, whose `session_id`
  is that subscriber. It returns the earliest next due time, or `None` with no poller left; the
  daemon's task sleeps until then, clamped to 1–5 s.
- **Where the records go.** The project log keeps `TrunkCommit` though it is activity, and the
  waker takes it; `watch_matches` lets a watch match its owner's own record of this source alone;
  `SessionNotificationSource::is_a_sessions_own` keeps it — like a message — out of the drawer's
  stream and `ReadProjectNotifications`.

## The pull-request watch (`pr_activity`)

`PrWatcher` watches the pull requests assigned to a work queue's items for that queue's owner. It
holds no poller: the daemon's `GithubInbox` already reads each repository's events feed, and the
wiring (`svc_pr_watch_wiring.rs`, beside the trunk watch) keeps one inbox subscription per watched
repository and hands it each announcement. The watcher reads the PR's snapshot through the
`PrSnapshotSource` port (the inbox's `pr`, `checks_at` and `conversation` rows, revalidated by
ETag), diffs it against the last one with `pr_changes`, and publishes each change once per
subscriber as a `SessionNotificationSource::GithubPr` activity of that subscriber's own session —
one line, e.g. `acme/app#42 (Add login): checks failed: lint, test`.

- **A queue's own items are no longer watched this way** (`#queue-truth` 7/12). The daemon's
  assignment hooks no longer call `PrWatcher::sync_session`: the queue follows the PRs its items
  carry itself and announces each change as an item change — a `work_queue` record with a `pr.*`
  signal — see the product reference's *PR state on the item*. What follows is the watcher's
  behaviour for any subscriber it still has.
- **Subscribing.** There is no `watch_pr` tool: a subscriber's subscriptions are made by
  `PrWatcher::sync_session`. A PR's first subscriber reads its baseline, which announces nothing;
  later ones share it.
- **A PR leaves the watch one day after it settles** (merged or closed) — until then its
  subscriber still hears of a reopen or a late review. `PrWatcher::sweep` drops it, together with
  every subscriber the `SubscriberLiveness` port reports gone.
- **Where the records go.** The project log keeps `GithubPr` though it is activity; `watch_matches`
  lets a watch match its owner's own record of this source (kind `github_pr`); the waker takes no
  PR event — a wait or a monitor returns it, never an injected turn; `is_a_sessions_own` keeps it
  out of the drawer's stream, Telegram and `ReadProjectNotifications`.

## Work-queue changes

The values and the publisher are `tddy-daemon-rpc`'s `work_queue::activity`, which publishes on the
host's `NotificationPublisher` port.

`WorkQueueActivities::publish` (`#workqueue` 8/14, 14/14) publishes one change of one work item —
`WorkQueueEvent { queue_session_id, project_id, os_user, item_id, item_title, change, actor }`, with
`WorkQueueChange::{Reordered { from, to }, ParentsChanged { before, after }, Landed { sha },
Propagated { onto }, Refused { action, reason }, ScheduleFired { action }}` and
`Actor::{User { login }, Agent { session_id }, Schedule { armed_by }}` — as a
`SessionNotificationSource::WorkQueue` record whose `session_id` is the queue's owner. It awaits the bus.
`wakes_owner` decides the kind: `ATTENTION_REQUIRED` unless the actor is the owner's own agent, then
`ACTIVITY`. Every queue event is a `WorkQueueChange` variant, never a new kind.

- **Where the records go.** The project log keeps both kinds; `watch_matches` lets an owner's
  `work_queue` watch match its own record of this source only when it is `ATTENTION_REQUIRED`, so its
  own moves are recorded but never delivered; no other session's watch matches it.
  `is_a_sessions_own` keeps it out of the drawer's stream, Telegram and `ReadProjectNotifications`.
- **Publish sites** are in `tddy-daemon-rpc`: `work_queue::move_activity` diffs the queue before and
  after a successful `ReorderWorkItem` (session- or address-keyed) or `work_item_set_parents`, and
  publishes nothing when the position or the parents did not change. Landings, propagations and
  refusals are published by `exec_tool::work_item_git_tools::git_work::land_ops` through the
  `ActivitySink` its `GitEnv` carries (the tools, the `PropagateWorkItem` / `LandWorkQueue` RPCs and a
  firing schedule each build one with their actor); a firing by `work_queue::land::DaemonFireSchedule`.

- **A change to an item's signals** (`#queue-truth` 1/12) is a record of the same source, raised by the
  queue's state door (`tddy-work-queue`'s `StoreStateSync`) through `tddy-session-lifecycle`'s
  `QueueActivityPublisher`, not by `tddy-daemon-rpc`. One record per changed signal, after the write that
  made it: `session_id` is the queue's owner, the text names the item, the signal's new text (or
  `cleared <key>`) and the queue revision, and the kind is `ATTENTION_REQUIRED` when the signal now has a
  `warning` or `danger` tone, `ACTIVITY` otherwise. A subscriber (`SessionLifecycleSubscriber`) feeds the
  first signal, `session.lifecycle`, from the session's own `PendingQuestion`, `BecameIdle`,
  `BecameActive` and `SessionEnded` records; it never wants a `WorkQueue` record, so the queue's own
  announcements cannot feed back.
  A session's daemon that cannot reach the daemon holding its queue for two minutes publishes one
  `ATTENTION_REQUIRED` `WorkQueue` record on each local session it holds waiting state for (`RouteNoticePublisher`), and one `ACTIVITY` record when the
  host answers (`#queue-truth` 4/12).
- **A usage-limited stop** (`#queue-truth` 8/12). Claude Code reports a turn that ended on an API error
  as a `StopFailure` hook event, installed beside the other Claude hooks (`CLAUDE_HOOK_EVENTS`).
  `tddy_session_activity_rules::usage_limit::classify_failure` says whether its `error` is a usage limit —
  `rate_limit` whose text (`error_details`, else `error_message`, else `last_assistant_message`) says
  *usage limit* or *hit your limit*, and is not the server throttling requests (*not your usage limit*) —
  and reads the reset time after `resets`. The shared hook mapping (`hook_request::session_status_request`,
  used by `tddy-tools session-hook` and a target's hook-log follower alike) reports it as the status
  `UsageLimited`; any other `StopFailure` reports nothing. The `ReportSessionStatus` handler raises an
  `ATTENTION_REQUIRED` `ActivityStatus` notification (its text from `hook_request::usage_limit_notification_text`) that ends
  *— resets HH:MM* when the event gave the time, and `lifecycle_of` reads that status as
  `SessionLifecycle::UsageLimited { resets_at }`, which the queue records on the item as *stopped by a
  usage limit — resets HH:MM* (`danger`). The idle crossing the same status makes is not read as a
  lifecycle, so it cannot record the session idle over the limit; the next `Running` does.
  The reset time is also a structured value: `lifecycle_of` reads the agent's `HH:MM` / `3pm` as the
  next such time on the session host's clock after the record's `at_unix_ms`
  (`usage_limit::resets_at_unix_ms`), and the recorders write it under `usage_limit.resets_at` as epoch
  milliseconds (`lifecycle_signals`) — cleared by every other lifecycle, absent when the agent gave no
  time or one with a zone in parentheses (no zone database, so none is guessed). A target session's time
  is read on the daemon's clock, not the target's. Nothing clears the signal at the reset itself: the
  session stays stopped until its next turn, and a reader compares the instant with now. An agent with
  no `StopFailure` (Cursor, Codex, Muse) gets no usage-limit signal (`TODO` per agent); a session watch
  has no kind for the status — the queue's own `work_queue` record is what wakes the owner.

## Messages between sessions (`session_messages`)

A `PostSessionMessage` record is activity like any other (`#activity-wake` 5/5): source `Message`
in `tddy_daemon_kernel::session_notification`, carrying a `SessionMessage { to_session_id,
message_id, reply_to, text }`, published `AttentionRequired` so the log, the waker and the long
polls take it unchanged — the operator surfaces (the drawer, Telegram, the desktop,
`ReadProjectNotifications`) skip the source. The log is its only store; this module is how its
recipient reads it, and nothing here keeps a copy.

- **The inbox watch.** `WatchFilter::inbox_of(session_id)` — the kind `message` alone, selecting
  its owner — matches the records addressed to its owner, whoever sent them
  (`watch_matches`'s `message` branch: an inbox watch by recipient, any other `message` watch by
  sender, through the session selection). It is the one watch a session that is not an orchestrator
  may hold; the daemon-rpc layer serves it (`run_inbox_watch_tool`) ahead of the project-home role
  gate. An orchestrator hears what its sessions send through an ordinary watch that includes the
  kind `message`.
- **The inbox position.** Per session, the `seq` up to which it has read the messages addressed to
  it — `ProjectWatches.inbox_positions`, persisted beside the watches in
  `session-watches.json`, keyed by session id, so it survives a restart and a `/clear`.
- **Reading.** `SessionWatchStore::read_messages(recipient, after_message_id, limit, log, now)`
  (`ReadSessionMessages`' body) answers the messages addressed to `recipient` after its inbox
  position — or after `after_message_id`, which must name one it received (`received_message`) —
  oldest first, at most `limit` (default and cap `MAX_MESSAGES_PER_READ` = 50), advancing the
  position past what it answered under the project lock. `refuse_a_bad_message_text` holds the
  text to non-empty and `MAX_MESSAGE_BYTES` (8 KiB). Its `lost` is
  `ProjectNotificationLog::messages_lost_after`: the messages **addressed to the reader** after the
  start that the window evicted — not every evicted record of the project. The window cannot say
  whose a record was once it is gone, so the log notes each evicted message
  (`project_notification_log/evicted_messages.rs`, at most `PROJECT_NOTIFICATION_CAPACITY` of them,
  rebuilt from the file on restart).
- **Delivered once.** `watch_matches` takes the owner's inbox position: a message addressed to the
  owner that the position has passed matches no watch; and a read
  (`read_inbox`, with `skip_watch_delivered`) skips a message a live watch of the reader whose
  position has passed it already delivered — advancing the position past it. Across a reader's own
  watches, the union by `seq` already hands a record once.

## Publish sites

| Site | Source |
|---|---|
| `tddy_session_activity::service::ActivityServiceImpl::report_session_status` | `ActivityStatus`, and `BecameIdle` / `BecameActive` when the report crosses the active/idle line |
| `tddy_session_activity::service::ActivityServiceImpl::report_agent_activity` | `AgentToolCall` |
| `tddy_session_activity::presenter_observer_task` (`deliver_presenter_event`) | `Presenter` |
| `tddy_session_activity::service::ActivityServiceImpl::report_operator_notification` | `Agent` |

The first two and the last are `activity.ActivityService` methods. Before `#unbundle` node 7 they were
`connection.ConnectionService`'s, and the hook clients that call them were re-pointed in the same
PR.

The presenter observer hands each event to the daemon's operator channel and then to the bus,
**independently**: it is spawned when the channel `follows_presenter_events()` or a bus is present.
`NoOperatorChannel` follows none, so on a daemon without a `telegram:` block the observer runs for the
bus alone, and a workflow session's indicator still lights.

## Relaying to other hosts

`notification_relay::NotificationRelay` pushes the project-log records that concern a session held
on another connected daemon to that daemon, where `ProjectNotificationLog::append_relayed` appends
them (n5). Routing is decided when a record is appended (`ProjectNotificationLog::on_append`): a
session whose changeset names an orchestrator on another host, a message whose
`SessionMessage::to_daemon_instance_id` names one, or a session a peer's watch follows
(`NotificationRelay::follow`). Per (project, host) a cursor persisted in
`notification-relay.json` moves only on acknowledgement; routed records evicted before they were
taken are counted as `lost`, and the receiver records a relay gap
(`ProjectNotificationRecord::relay_lost`) that the watches report through `session_watches::relay_gaps`.
Relayed records carry `daemon_instance_id` and `origin_seq`; the receiver deduplicates by origin
`seq`. The transport and its authentication (a `relay`-principal token minted by the sending
daemon) are the daemon's: `tddy-daemon-rpc`'s `exec_tool::notification_relay`.

Feature: [project-concept.md § Watching sessions on other hosts](../../../docs/ft/daemon/project-concept.md#watching-sessions-on-other-hosts)

## Authorization

The bus is **host-wide**, so the relay is the only thing between one operator and another's
sessions. `stream_session_notifications` resolves `os_user_for_github` — through
[`OsUserResolver`](../src/service/ports.rs), a port, because only the daemon holds the `users[]` mapping —
exactly as `stream_session_activity` does (`permission_denied` when unmapped), and
`relay_session_notifications` delivers only on a **positive** owner match — a notification whose
owner is empty reaches nobody.

## Known limitation

A **Telegram-started** workflow session does not publish presenter events: threading the bus onto
`TelegramWorkflowSpawn` touches five inbound-control harnesses that construct it by hand. Its
Telegram surface is unaffected, and web-started and resumed sessions publish normally. Marked
`TODO(session-notifications)` in `tddy-telegram-control`'s `telegram_session_control/workflow_launch.rs`.

## Tests

| Suite | Crate | Covers |
|---|---|---|
| `operator_channel_subscriber_acceptance` | `tddy-session-activity` | a channel on the bus receives what it wants and is not handed what it declines; the subscriber is named after its channel; a select prompt raises attention with no channel wired |
| `presenter_observer_task` (unit) | `tddy-session-activity` | the observer's run condition, per-event delivery to the channel and the bus, and a failing channel or read ending it |
| `session_notification_bus_unit` | `tddy-session-lifecycle` | classification table, fan-out, `wants` filtering, failure isolation |
| `session_notification_presenter_unit` | `tddy-session-lifecycle` | presenter-event classification |
| `session_notification_label_unit` | `tddy-session-lifecycle` | label resolution |
| `session_notifications_stream_acceptance` | `tddy-session-lifecycle` | the RPC, its per-user scoping, and one subscription serving every session |
| `telegram_notification_subscriber_unit` | `tddy-telegram-control` | the Telegram channel's interest filter, tracked-first routing, dedupe |
| `telegram_operator_channel_acceptance` | `tddy-telegram-control` | the Telegram channel's port contract: its id, what it wants and declines, delivery to the tracked chat, one send per unchanged alert |
| `session_notifications_acceptance` | `tddy-telegram-control` | the real `ReportSessionStatus` RPC reaching Telegram, including that neither the hook token nor the bot token reaches a notification |
| `project_notification_log_acceptance` | `tddy-session-activity` | a wait returned by a record published after it began; timeouts and the 20 s cap; cursors across a restart; scoping by project, OS user and own session; `lost`; a question's id and content |
| `project_notification_log_unit` | `tddy-session-activity` | `wants`, cursor parsing, the empty-page cursor, paging and clamping, `lost`, skipping a session of no project, an unknown session's delivery error |
| `project_notification_log_storage` | `tddy-session-activity` | compaction past twice the window keeping `seq` and `lost` across a restart; a damaged line skipped; a torn last line not swallowing the next record |
| `project_home_wait_acceptance` | `tddy-daemon-rpc` | the tool through the exec-tool handler: a home agent receiving a child's notification, a non-home caller refused |
| `session_watches_unit` | `tddy-session-activity` | each kind matching only its records; one record delivered once for two watches and across concurrent calls; the 50 cap; `lost`; expiry and orchestrator-ended endings; reopening the store; a new watch seeing only what follows it |
| `project_notification_log_storage` (status cases) | `tddy-session-activity` | a status record round-tripping its `activity_status`; an older line without one still reading |
| `project_home_watch_tools` | `tddy-tool-engine` | the tools offered to the project-home role; `ttl_seconds` required in the schema; the port handed what was asked, with every kind by default; bad arguments refused before the port; renew and cancel naming the watch |
| `project_home_session_watch_acceptance` | `tddy-daemon-rpc` | the tools and `watchEvents` through the harness: a permission prompt riding on the next answer, delivered once; kinds and sessions told apart; list, renew and cancel; sessions-ended reported once; every refusal; an error answer consuming nothing |
| `session_watch_stream_unit` | `tddy-session-activity` | a stream batch not advancing until acknowledged; `ack_seq` past what was handed refused; `take_delivery` and `deliver_with` skipping a streamed watch; the lease lapsing after its grace; a new stream taking over from the old one |
| `session_watch_wake_and_pick_unit` | `tddy-session-activity` | a watch waking nobody unless it opts in; the wake carrying only waking watches' events; stream picks by count, kind and session leaving the rest pending; watch operations of the project completing while a wake's paste is held open; neither a collection nor a stream call during the paste handed the pasted record; a watch cancelled during the paste staying cancelled |
| `session_messages_unit` | `tddy-session-activity` | a message record round-tripping through the log; the inbox position advancing past what is read; an inbox watch matching only what is addressed to its owner; delivered once across reads and watches; the kind matching only message records; the 8 KiB limit |
| `session_messages_acceptance` | `tddy-daemon-rpc` | the tools through the exec-tool harness with real session records: a child messaging its orchestrator and being read; `reply_to` carried and a reply to a message never received refused; every out-of-rule address refused naming the reaches; the message absent from `ReadProjectNotifications`; each message read once; an orchestrator's `message` watch and the wake; a session's own inbox watch and no other; a Cursor session reading its messages |
| `work_queue_activity_acceptance` | `tddy-daemon-rpc` | a user reorder and a parents change published on the queue owner, naming the item, the change and the actor; the owner's own moves not waking it; the kind named `work_queue` |

⚠ The bus's classification, fan-out and stream are asserted from `tddy-session-lifecycle` and
`tddy-telegram-control`, not from this crate. Recorded in
[`docs/dev/todo/2026-09-12-tddy-session-activity-has-no-tests-of-its-own.md`](../../../docs/dev/todo/2026-09-12-tddy-session-activity-has-no-tests-of-its-own.md).

## Related

- **[activity-service.md](./activity-service.md)** — the eight RPCs this crate serves, two of which publish here.
- **[telegram-notifier.md](../../tddy-telegram/docs/telegram-notifier.md)** — the surface this path was extracted from.
- **[daemon-kernel.md § Ports](../../tddy-daemon-kernel/docs/daemon-kernel.md#ports)** — the operator-channel port and the `awaits_operator` rule.
- **[connection-service.md](../../tddy-daemon/docs/connection-service.md)** — the 33 methods that stayed.
- **[../../../docs/ft/daemon/session-notifications.md](../../../docs/ft/daemon/session-notifications.md)** — product reference.
