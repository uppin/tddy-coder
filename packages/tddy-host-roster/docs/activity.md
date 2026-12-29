# Host activities — `tddy_host_roster::activity`

A session's roster changes are watchable: `activity.rs` turns each roster update and each
lifecycle task's ending into one `host` notification of the roster owner's own session, published
on the `SessionNotificationBus`. The owner's self-watch on the kind `host` hears it; `WaitSessionWatchEvents`,
automations' event triggers and `tddy-tools monitor` deliver it. A change made outside tddy — in
Coder's own UI — is seen on the next poll, because the diff runs over the poller's successive
views, not over tddy's own actions.

## The event and its text

`HostEvent` carries the ten sub-types, all sharing the subject `HostRef { host_id, label, kind }`
(`kind` is the roster's `RosterHostKind` in words: `daemon`, `ssh`, `coder`, `vm`):

| Event | When | Text |
|---|---|---|
| `ShutdownScheduled` | a deadline appears, or moves earlier | `host devbox (coder) shutdown scheduled for 18:30` |
| `ShutdownExtended` | the deadline moves later | `host devbox (coder) shutdown extended to 18:30 (was 17:30)` |
| `ShutdownCancelled` | the deadline disappears | `host devbox (coder) shutdown cancelled (was 17:30)` |
| `AddedManually` | the user adds the host by hand | `host build-box (ssh) added to the roster` |
| `Started` / `Stopped` | power reaches running / stopped | `host devbox (coder) started` |
| `Unreachable` | the host stops answering, past the debounce | `host devbox (coder) unreachable: did not answer within 15 s` |
| `Reachable` | it answers again | `host devbox (coder) reachable again after 3m` |
| `LifecycleTaskFinished` | a start/stop task ends completed | `host devbox (coder) start task m-1a2b finished (exit 0)` |
| `LifecycleTaskFailed` | a start/stop task ends failed | `host devbox (coder) stop task m-1a2b failed: coder exited with status 1` |

Times are UTC `HH:MM`; durations read like a stopwatch (`45s`, `3m`, `2m 05s`). An entry that
leaves the roster emits nothing; an automatic entry that appears emits nothing — only a manual add
is told, from `RosterUpdate::manual_add`.

## The diff — `diff_roster_views`

`diff_roster_views(previous, current, now, &mut UnreachableDebounce) -> Vec<HostEvent>` is pure:
hosts are matched by `entry.host_id`, visited in the current view's order, and only hosts present
in both views are compared. Per host:

- **Deadline** (`lifecycle.shutdown_at_unix_ms`): appeared → scheduled; moved later → extended;
  moved earlier → scheduled again with the old time; disappeared → cancelled; unchanged → nothing.
- **Power**: `Started` only on *reaching* `Running` (not on `Starting`), `Stopped` on reaching
  `Stopped`; identical states and the states in between (`Starting`, `Stopping`, `Failed`,
  `Unknown`) emit nothing.
- **Reachability**: an outage begins silently at the first unreachable sight (earliest sight
  wins), is told once — `Unreachable`, with the reason — once it has lasted the whole
  `DEFAULT_UNREACHABLE_DEBOUNCE_MS` (15 s, as the codebase-connection events), and closes with
  `Reachable { away_ms }`. `Reachability::Unknown` is neither evidence of an outage nor of a
  recovery, so it leaves a recorded outage running. `UnreachableDebounce` holds this state per
  host; the caller owns it across diffs, and hosts that left the roster are pruned from it.

## The publisher — `HostActivityPublisher`

`HostActivityPublisher::new(roster, tasks, bus, owners).spawn()` follows the roster's updates
(`HostRoster::subscribe`) and the task registry's events (`Tasks::subscribe_list`, over the
`Arc<dyn Tasks>` the wiring passes in) until the returned task is aborted. Both subscriptions are taken synchronously in `spawn`, before `tokio::spawn`:
a spawned body is first polled only when its caller yields, and a roster update sent in between
would be lost.

- Every roster update is diffed with a debounce held **per session**; a `manual_add` is told as
  `AddedManually`; every event is published for the roster's owner. Timestamps come from the
  roster's own clock — the clock that timed the views being diffed.
- A `host_start` / `host_stop` task reaching a terminal status is told to its session's roster
  owner: `Finished(exit_code)` (a completed task that reported no code succeeded — `0`),
  `Failed(message)`; a cancelled one announces nothing, since whoever cancelled it acted
  deliberately. The task's session is the one that started it through the roster's lifecycle port;
  the host's label and kind come from that session's last roster view, and an ending for a host the
  view does not hold is skipped with a debug line rather than told in a made-up shape.
- An unresolvable owner delivers to nobody, never guessed.

## Who the owner is — `SessionOwners`

`SessionOwners::owner_of(session_id) -> Option<(os_user, label)>` is a port the wiring answers.
`ConfiguredSessionOwners` (`session_owners.rs`) is built with the filesystem port it looks session
dirs up through. It reads the configured OS users fresh at every
lookup, resolves each user's sessions base through the roster's `SessionsBaseOf`, and the first
user whose `unified_session_dir_path(base, session_id)` is a directory owns the session — the same
first-match rule the daemon's other session-dir lookups apply. The label comes from
`tddy_session_activity::session_notification_publishing::resolve_session_label`, the shared rule; a
session whose metadata is unreadable is still owned and is named by its short id. Reading the
directories (instead of remembering owners as roster calls arrive) keeps the answer working with no
roster call having happened — in particular for a lifecycle task's ending delivered after a restart.

## Tests

- `tests/host_activity_diff_acceptance.rs` — the pure diff: deadline appear/move-later/disappear,
  power reaching running/stopped once each, and the unreachable debounce told once.
- `whole/wiring-tests/tests/host_activity_publisher_acceptance.rs` — a real roster over fakes with a
  manual clock, a real `TaskRegistry` and a real bus with a recording subscriber: manual add vs
  automatic appear, a lifecycle task's ending, and an outside change seen on the next poll. The
  registry is the real one because the publisher hears an ending from the task's `Updated` event.
- `tests/session_owners.rs` — the owner resolution over tempdir sessions bases.
