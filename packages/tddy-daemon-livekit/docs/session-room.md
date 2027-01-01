# Session room module (`tddy_daemon_livekit::session_room`)

## Role

Names a session's LiveKit room, measures the checkout behind it, turns consecutive measurements into
broadcast events, and owns the task that hosts the room. Product contract:
[session-room.md](../../../docs/ft/daemon/session-room.md).

Since the worktree-sync work the room is sufficient to **reconstruct** the checkout, not merely to
learn that it moved: each tick stages a WIP tree, publishes it as a fetchable ref, and keeps the
patch between consecutive ticks. See [Reconstructing the checkout](#reconstructing-the-checkout) and
[session-worktree-sync.md](../../../docs/ft/daemon/session-worktree-sync.md).

The file is two layers with a one-way dependency: naming, snapshotting and the snapshot→event rules
are pure (or pure plus `git`), and the room lifecycle at the bottom is built on them. Nothing in the
lower layer knows about LiveKit.

## Public API (summary)

| Item | Role |
|------|------|
| **`session_room_name`** | `session-{session_id}`. Derived from an id the facilitating daemon already owns, so the room's name never travels as a field. |
| **`WORKTREE_ACTIVITY_TOPIC`** | Re-export of the topic constant from `tddy-service`, where the payload schema lives — `tddy-tools` receives on the same topic and depends on `tddy-service` unconditionally. |
| **`WorktreeActivityEvent`**, **`WorktreeActivityKind`** | Re-exports of the generated broadcast types, so one import reaches both the topic and its payload. |
| **`WorktreeSnapshot`** | `head_commit`, `branch`, `changed_paths`, `changed_files`, `lines_added`, `lines_removed`, `untracked_files`, `wip_tree`. Re-exported from `tddy_daemon_extensions::split_rooms`, where it is defined. |
| **`RoomGit`** (`tddy_worktree_service_api::api::host_worktrees`) | The port a room measures through: `WorktreeMeasurement` plus `BoundedGit` (git commands killed at a deadline). `SessionRoomRegistry::new(git, fs, room_git)` takes it, the daemon passes `GitHostWorktrees`, and `diff_between`, `changed_paths_between`, `write_wip_tree_within`, `tick_delta`, `publish_wip_ref` and `delete_wip_ref` take it first. This crate names the worktree api only; `GetWorktreeSnapshot` (`tddy-agent-launch`) takes the same measurement in the worktree service. |
| **`activity_between`** | Two snapshots plus a starting `seq` → the events that announce the difference. Pure. |
| **`room_metadata_json`** | The room's metadata document, `changed_paths` capped at **`MAX_METADATA_CHANGED_PATHS`** (200) with `changed_paths_truncated` when it is. |
| **`WorktreeSource`** | One measurement, however obtained. Implemented by `LocalCheckout` (in `session_room::checkout_measurement`, with `Measurement` and `MeasuredWorktree`) and **`RemoteCheckout`**. |
| **`probe_checkout`** / **`CheckoutProbe`** (`checkout_probe.rs`) | What a checkout's `.git` says about it, read without a subprocess: `Repository`, `NoGitDir`, or `MissingGitDir` (a `.git` file naming a gitdir that does not exist — a pruned worktree). |
| **`RemoteSnapshotSource`**, **`SessionTokenMinter`** | One `GetWorktreeSnapshot` call, and the per-poll credential it carries. Re-exported from `tddy_daemon_extensions::split_rooms`; session-split supplies the implementations. |
| **`RemoteCheckout`** | A `WorktreeSource` that measures by asking the codebase daemon. |
| **`LiveKitSplitRooms`** (`split_rooms.rs`) | The plugin's `SplitRoomHosting`: `host_remote_worktree` opens the split session's room in this registry, measured by a `RemoteCheckout` (no LiveKit credentials → no room, `Ok`); `agent_join` takes the common room's URL and mints through the `RoomTokenMinter`, refusing with `FailedPrecondition` when the common room cannot be resolved. `tests/split_rooms.rs` verifies the join with LiveKit's own verifier and checks no field carries the API secret. |
| **`SessionTerminalBridge`** | Puts a participant serving a session's terminal into the room a remote client drives it from. A trait so the registry can establish it in the same breath as the room without knowing what a PTY is. |
| **`DaemonRoomHosting`** | This daemon as a host of rooms; `for_worktree` (local) and `for_remote_worktree` (split) build a `SessionRoomHosting`. |
| **`SessionRoomRegistry`** | `ensure_open`, `ensure_open_staged`, `open`, `open_measured_by`, `hosts`, `close`, `close_for_worktree`. Holds the live rooms, keyed by session. |
| **`RoomOpenFailure`** | Which stage of an open failed: `Server` (creating or joining the room on the LiveKit server) or `Elsewhere` (the session's services, its checkout, its terminal bridge, the session going away mid-open). `ensure_open_staged` returns it so a caller reporting on the LiveKit server tells the two apart; `ensure_open` maps either to its `Status`. |
| **`SESSION_ACTIVITY_TOPIC`** | Re-export of `session.activity`, the topic each `AgentActivityRecord` is broadcast on. Distinct from `worktree.activity`, which still carries only *that* the checkout moved. |
| **`activity_frame`** (`session_activity_feed.rs`) | The `session.activity` broadcast payload: the `AgentActivityRecord` proto with `input` and `result` unset, `changed_paths` trimmed from the end to fit `MAX_BROADCAST_PAYLOAD_BYTES`. |
| **`ActivityTail`** (`session_activity_feed.rs`) | Incremental reader of `agent-activity.jsonl`: reads from its offset, leaves a partial row for the next read, restarts at 0 on truncation, coalesces by `call_id` with `superseded`, capped at `AGENT_ACTIVITY_READ_CAP`. The poll uses both `activity_frame` and `ActivityTail`. |
| **`write_wip_tree_within`** | Stage the whole checkout into a **scratch index** and `write-tree` it. Returns `""` on any failure, since a poll's only recourse is the next tick. |
| **`tick_delta`** | Two snapshots plus a `seq` → the `ActivityDelta` between their WIP trees, or `None`. |
| **`wip_ref_name`** / **`publish_wip_ref`** / **`delete_wip_ref`** | `refs/tddy/session/{id}/wip`, the commit published under it, and its removal at close. |
| **`ActivityDelta`** | One patch plus what a client needs to place it: `seq`, `prev_seq`, `base_commit`, `patch`, `scoped_paths`. |
| **`SessionDeltaStore`** | The bounded ring of recent ticks and the `call_id → seq` index over it; `delta_for_call` narrows a tick to one call's files. |
| **`RoomsHostedByThisDaemon`** (`session_delta_stores.rs`) | `tddy_session_activity::SessionDeltaStores` over the registry's rings: `NoRoomHere` for a session with no room here, else the ring's answer with the scope and lookup error translated (`UnknownCall`, `AgedOut { seq }`). The daemon installs it with `with_livekit_room_ports`. |
| **`OpenedRoom`** | Room, url and server identity of a room that was opened: `tddy_daemon_extensions::OpenedRoom`, what `SessionReach::open_now` answers. |

## Measurement

The measurement (`WorktreeMeasurement::snapshot_worktree_within`) runs `git rev-parse HEAD`, `git rev-parse --abbrev-ref HEAD`,
`git diff --numstat HEAD` and `git status --porcelain` under a single deadline, killing any child
that overruns it. The function behind the port is `tddy_worktree_service::worktree_measurement::snapshot_worktree_within`. The numstat is parsed by `tddy_worktree_service::worktrees::parse_git_diff_numstat` — the same parser the
Worktrees screen reads — so a room and that screen can never quote different totals for one checkout.

A checkout git cannot read snapshots as empty rather than failing: this feeds a periodic poll whose
only recourse is the next tick. `HEAD` is the exception, and it is asked for first, so that a slow diff
cannot use up its time. When git gives no `HEAD` but the checkout's own files name one
(`read_head_commit_on`), `LocalCheckout` measures `Measurement::HeadUnread`: nothing is announced or
published, and the next tick tries again. A room that is being opened opens all the same, so that a slow
disk does not keep a session from starting. Its metadata is an empty summary with
`summary_unavailable: true` (`unavailable_room_metadata_json`), and the first tick that reads `HEAD`
replaces it with the real one. A branch with no commit yet is measured as usual, with an empty
`head_commit`.

A local checkout is probed before any git runs (`probe_checkout`): with no `.git`, or a `.git`
file naming a gitdir that does not exist, `LocalCheckout` measures `Measurement::NotARepository`
with the reason instead of shelling out. The room opens with an empty snapshot; its poll logs the
reason once, stops measuring, and keeps tailing the session's activity log, and seeding the
uncommitted state is not retried. A directory that does not exist at all measures `Gone` and stops
the poll.

`RemoteCheckout` returns `Measurement::Unavailable` when the peer cannot be reached, never an empty
snapshot. An empty `head_commit` differs from the previous one, so reporting it would broadcast a
`commit` to the empty sha on every network hiccup.

## Event rules

- HEAD changed → one `Commit`.
- Tracked diff changed (`changed_paths`, `changed_files`, `lines_added`, `lines_removed`) → one
  `FilesChanged`.
- Both → both, **commit first**, with consecutive `seq`.
- Identical snapshots → nothing.
- `branch` alone → nothing; it is state, carried in metadata.
- `untracked_files` alone → nothing, but metadata still refreshes. See
  `WorktreeSnapshot::tracked_diff_differs` for why.

## The hosting task

`ensure_open` is what almost everything calls: `open` unless the session's room is already open, and
where it is either way. It exists because a room is created when something first needs to reach the
session over LiveKit rather than when the session is created, so the callers are reaches
([`LiveKitSessionReach`](./livekit-service.md#livekitsessionreach--opening-the-room-for-a-reached-session)),
`OpenSessionRoom` calls and attaches, arriving in any order and possibly at once. `open` and `open_measured_by` are called
directly only by a split session's start, whose agent is handed a token for the room before anything
could have connected.

`ensure_open` holds a per-session `tokio::sync::Mutex` for the whole open, which is what makes it
single-flight rather than merely idempotent. The registry offers no idempotency of its own: `hosts`
followed by `open` is two steps, `register` replaces the entry and drops — therefore aborts — the
previous room's tasks, and a second join under `daemon-{instance_id}` has LiveKit disconnect the
participant already there, so two concurrent opens would leave the registered room served by a
dropped connection. `already_open` derives the answer for the reusing caller from the session id, the
instance id and the config rather than storing a second copy of three values that cannot disagree.
The lock entry is removed by `close`, so the map holds one entry per session connected to rather than
one per session ever seen.

The terminal bridge is asked for under the same lock, on every pass rather than only the pass that
created the room: "already open" is a fact about the room alone, so a connect whose bridge failed
after its room succeeded leaves the next connect to finish the job. Nothing loops, waits or retries
on its own — it is the same *ensure*, done when the work is next wanted.

`ensure_open` and `open_measured_by` take the room's RPC surface as a **builder**,
`impl FnOnce() -> Result<S, Status>`, and call it only after the LiveKit-credentials check has
passed. A daemon with no LiveKit credentials returns `Ok(None)` — it keeps its worktree and hosts no
room — without ever building the surface, so a surface that would refuse (the session host's roster
refuses with `FAILED_PRECONDITION` when its RPC families were never wired) cannot turn "no room" into
an error. A builder that fails once a room will open fails the open. `open` takes a built service and
wraps it.

`open` (local) and `open_measured_by` (any source) take the first measurement *before* the room
exists, so its opening metadata already describes the checkout, then create the room, join it as
`daemon-{instance_id}`, and register two tasks under the session's id:

- **serve** — the RPC surface, so participants reach every file-access method without a second
  connection anywhere. When it ends on its own the daemon logs at `error` and flips the shared
  `stopped` flag; nothing reconnects, matching how the common-room participant behaves.
- **poll** — measure, and on any change write metadata *then* publish events, which is what makes
  "an event was observed" imply "the metadata already reflects it". A failed metadata write does not
  advance `previous`, so the next tick retries the whole announce; a failed publish does, and burns
  the `seq`, because the schema documents a gap as a lost event.

Both observe one `stopped` flag, so the poll loop can never outlive the connection it publishes on.
`SessionRoomTask` has a `Drop` that aborts both.

`SessionRoomHosting::worktree_root` is `Option<&Path>`: a split room has no local checkout, so no
local path names it and `close_for_worktree` correctly never matches one.

The registry holds `Arc`s and each serving task owns the `MultiRpcService` the daemon built for the
room — five coordinates (`session_files.SessionFilesService`, `session_agents.SessionAgentService`,
`activity.ActivityService`, `terminal_session.TerminalSessionService` and
`connection.ConnectionService`), every entry of it an `Arc` of the one `ConnectionServiceImpl`,
which holds the registry. That cycle is deliberate and is broken by `close` — called from
`DeleteSession`, from the Telegram delete path, and from `RemoveWorktree` (by path).

Roster snapshots leave through `room_outbox::RoomOutbox`: one drain task per room and, per room,
only the latest unsent frame — a newer roster replaces an older unsent one, and a room whose
publishes stall delays only itself. `close` and a serving task that notices its connection ended
deregister the room, dropping its unsent frame and releasing its publishers. Unsent depth and
replaced frames read on the `livekit.room_outbox` limit. Dropping a `RunningCommonRoom` without
`disconnect` (Desktop quitting) aborts its discovery and participant tasks and closes its room.

## Reconstructing the checkout

Three things the poll loop does beyond measuring, all so a participant can rebuild the worktree
rather than merely notice it changed.

**A WIP tree per tick.** `write_wip_tree_within` copies the agent's index to a scratch index inside
the git directory, `add -A`s into that, and `write-tree`s it — so the agent's own index is never
touched. The scratch index is seeded from the agent's rather than started empty because `git add -A`
against an empty index re-hashes the whole checkout; the copy carries git's stat cache, so a tick
hashes only what moved. It lives inside the git dir deliberately: under the worktree it would stage
itself into the tree being measured, and in the system temp dir it would usually cross a filesystem
and copy a possibly-huge index byte for byte every tick.

**The tree is published as a fetchable ref.** `publish_wip_ref` wraps the tree in a commit parented
on the measured `HEAD` and points `refs/tddy/session/{id}/wip` at it. Under `refs/tddy/` rather than
`refs/heads/` so it is never a branch an agent sees, pushes to, or can `git checkout` by name. The
commit is authored by a fixed `tddy-daemon@tddy.invalid` identity — the object is a machine-made
snapshot, not signed work, and `commit-tree` refuses outright in a repository with no configured
identity. This is what makes reconciliation an ordinary `git fetch`: the mirror is a clone of the
same repository, so git moves only the objects it lacks, where a cumulative patch would resend the
whole dirty tree each time a client fell a tick behind. An unborn `HEAD` yields a parentless
commit rather than no ref at all. A `HEAD` that git did not read yields neither: that tick measures
`HeadUnread`, and the ref stays where it was.

**A bounded ring of patches.** `tick_delta` diffs consecutive WIP trees; `SessionDeltaStore` retains
them, bounded on **both** axes — `SESSION_DELTA_RING_TICKS` (64, about two minutes at the shipped
2 s interval) and `SESSION_DELTA_RING_BYTES` (16 MiB). Neither bound alone suffices: a tick count
bounds a busy session only if its patches are small, and a byte budget bounds one enormous change
but not a million tiny ones. A client further behind than the ring reconciles by fetching the WIP
ref, which is cheaper than the longer ring would have been. `delta_for_call` narrows a tick to the
paths one call declared, and serves what no call declared as that tick's residual — so every call
scope plus the residual reconstructs the whole tick.

`tick_delta` returns `None`, never an empty delta, whenever a tick **cannot be described**: no
previous tree, no current tree, identical trees, an unreadable `HEAD`, or a diff git refused. The
distinction is the safety property — an empty patch means "this tick moved nothing" and lets a
client record the tick and advance its sequence, so an empty patch standing in for a failure is a
change the mirror never learns about and never reconciles.

**Records are stamped and broadcast.** An `AgentActivityRecord` reaching the daemon is stamped with
the commit the checkout was on and the worktree-relative paths the call declared, then broadcast on
`SESSION_ACTIVITY_TOPIC`. The coder does not push these over a transport of its own: the poll loop
tails the `agent-activity.jsonl` the coder already writes and the daemon already owns, which is why
no new coder credential or channel exists.

**Close releases the ref under an interlock.** Deletion happens in `close`, not `Drop`, and takes
`wip_ref_released` for the whole release — so a tick already measuring either published before it
and is deleted here, or finds the ref released and publishes nothing. The cost is that a close waits
out a publish in flight, bounded by that tick's git budget. A failure is logged at `error`: what is
left behind is a worktree of blobs pinned in a repository shared by every checkout of the project.

## Configuration

`session_room.poll_interval_ms` (2000) and `session_room.git_timeout_ms` (5000), each overridable by
`TDDY_SESSION_ROOM_*`. Out-of-range values are **rejected at config load** rather than clamped: a
clamp would turn `poll_interval_ms: 0` into a 1 ms loop spawning git subprocesses per room.

## Tests

**The suites are split across two crates, and the split is the crate boundary itself.** A suite that
drives `ConnectionServiceImpl` or `tddy_daemon::test_util` stays in `tddy-daemon`, because moving it
would put `tddy-daemon` back on this crate's dependency path — the one property the extraction
exists to establish, pinned by `tests/dependency_boundary_unit.rs`.

### In `tddy-daemon-livekit`

| Suite | Covers |
|---|---|
| `tests/session_room_livekit_acceptance.rs` | One daemon, real LiveKit: the tick ring, the WIP ref's parentage and its release at close, a call served the patch its tick produced, and a record broadcast into the room stamped with its tick. |
| `whole/wiring-tests/tests/session_room_wiring_acceptance.rs` | The registry's contract without a LiveKit deployment: what `open` and `ensure_open` promise, and what they refuse. |
| `tests/livekit_integration_status.rs` | `LiveKitSessionReach::open_now` against the status board: a room that cannot be opened reports `Unreachable` with the failure the caller received, no `livekit:` block opens no room and reports `Disabled`, a terminal or room services that cannot be provided fail the open and leave the entry alone, and a room opened on a reachable server reports `Connected` (real LiveKit). |
| `tests/common_room_integration_status.rs` | The common-room discovery loop's reports: `Connected` once the room is joined, `Unreachable` when the server does not answer (real LiveKit). |
| `tests/livekit_peer_daemons_acceptance.rs` | Common-room peer discovery listing another daemon. |
| `tests/common_room_duplicate_identity_repro.rs`, `tests/common_room_set_metadata_handshake_repro.rs` | The two common-room repros. |
| `tests/stream_livekit_rooms_rpc.rs` | `livekit.LiveKitService.StreamLiveKitRooms` — snapshot, changes, and clean termination. |
| `tests/dependency_boundary_unit.rs` | Neither `tddy-daemon` nor `tddy-daemon-auth` is on this crate's dependency path, read from [`WorkspaceGraph`](../../tddy-testing-commons/docs/dependency-graph.md). |

**The four Docker-backed suites contend with one another.** They are `#[serial]` *within* a binary,
but cargo runs binaries in parallel, and they are four of a small crate's suites rather than four of
`tddy-daemon`'s twenty-five — so a whole-crate run starts them closer together against one shared
LiveKit container. `--test-threads=1` across the four is the reliable invocation. And **nothing
skips without Docker**: `LiveKitTestkit::start()` returns `Err` and every caller `.expect()`s it, so
an absent `/var/run/docker.sock` makes these suites *fail*, loudly, naming
`LIVEKIT_TESTKIT_WS_URL` as the alternative.

### In `tddy-daemon`

| Suite | Covers |
|---|---|
| `whole/wiring-tests/tests/worktree_activity.rs` | Naming, snapshotting a real checkout, every event rule, metadata shape, the log line. No LiveKit. |
| `whole/wiring-tests/tests/session_room_acceptance.rs` (of `tddy-session-lifecycle`, which owns the session host) | One daemon, real LiveKit: that a start dials LiveKit not at all; that a `ConnectSession` from a local caller answers within two seconds against a LiveKit that never answers or refuses connections, and a host without the plugin never contacts LiveKit; that a caller that arrived over LiveKit still hears a room failure naming the room; that `OpenSessionRoom` is loud, names the room and the daemon waiting in it, and refuses a session type this daemon does not facilitate; that a locally connected session becomes drivable over LiveKit in the background and reports `Connected`, or `Unreachable` when its room could not be opened; that a second open reuses the room and the terminal bridge and two at once produce one of each; plus first-joiner, file access, broadcast fan-out, idle silence, late-joiner metadata, attachments, no-credentials, and that a `workspace` session gets no room. |
| `tests/session_room_cross_host_acceptance.rs` | Two daemons, a real split session: a forwarded read is indistinguishable from a local one, and a commit on the codebase daemon is broadcast in the facilitating daemon's room. |
| `whole/wiring-tests/tests/session_activity_delta_acceptance.rs` | Real git repositories, ticks driven explicitly, no LiveKit: staging a WIP tree without touching the agent's index, delta scoping per call, the residual, and ring eviction. |
| `whole/wiring-tests/tests/session_activity_wiring_acceptance.rs` | `read_head_commit` checked against what git itself reports, and what one tick produces. |
| `whole/wiring-tests/tests/session_activity_attribution_acceptance.rs` | `tick_activity` as a pure function: which tick a call belongs to, decided without a room. |
| `tests/agent_activity_stamping_acceptance.rs` | The real `ReportAgentActivity` handler: head-commit stamping, and crediting a call with the worktree-relative paths it declared. |
| `tests/stream_agent_activity_delta_rpc_acceptance.rs` | The delta RPC across its scopes, including an unknown `call_id` distinguished from one that aged out. |

## Related

- [Session rooms (product)](../../../docs/ft/daemon/session-room.md)
- [Connection service](../../tddy-daemon/docs/connection-service.md) — `GetWorktreeSnapshot` and the peer routing it reuses
- [Worktrees module](../../tddy-worktree-service/docs/worktrees.md) — the shared numstat parser
- [Session worktree sync (product)](../../../docs/ft/daemon/session-worktree-sync.md) — what the WIP ref and the delta ring are for
- [`tddy-session-sync`](../../tddy-session-sync/docs/mirroring.md) — the client that consumes them
- [LiveKit service (this crate)](./livekit-service.md) — the crate this module belongs to
- [changesets/](./changesets/)

## The session's git identity

`session_git_environment(&ActingIdentity) -> Vec<(String, String)>` (`src/session_git.rs`) renders the
four `GIT_AUTHOR_*` / `GIT_COMMITTER_*` pairs of the account a project acts as
([resolution](../../tddy-accounts/docs/github-identity-resolution.md)). It returns pairs rather than
applying them to a `Command` — the caller that spawns the process knows which process they belong on —
and **excludes the token**, which reaches a session's tools only by being asked for. This crate has a
path dependency on `tddy-accounts`; the reverse edge does not exist.

The WIP snapshot above is **not** signed with it: `WIP_COMMIT_IDENTITY_NAME` / `_EMAIL` (`tddy-daemon`)
stay fixed, because the snapshot is machine-made, not the agent's work.
