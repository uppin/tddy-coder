# Session rooms

**Status:** Current
**Product area:** Daemon

## Summary

Every session that runs an agent has its own LiveKit room, `session-{session_id}`, hosted by that
session's **facilitating daemon** — the daemon running the agent. The room is created the first time
something needs to reach that session over LiveKit: the facilitating daemon creates it, joins it as
`daemon-{instance_id}`, serves its full RPC surface there, broadcasts worktree activity to every
participant on the **`worktree.activity`** data-channel topic, and keeps the room's *metadata* as the
current working-tree summary. Agents join as peers. A session with no agent — a standalone
`workspace` session — has no facilitating daemon and no room.

**Starting a session does not open its room.** Creating a session is local work — a worktree, a
branch, a session directory, an agent process — and on the ordinary placement, where the agent and
its checkout are on one daemon, a start contacts LiveKit nowhere at all. It therefore costs the same
whether LiveKit is unconfigured, configured and answering, or configured and unreachable, and a
session created while the server was down becomes reachable over LiveKit as soon as the server is,
without being restarted. **Attaching to a session from the same machine does not wait on its room
either**: a desktop window, the daemon's HTTP route and a local socket reach the session without
LiveKit, so a LiveKit server that is down, slow or misconfigured neither delays nor fails a local
attach. See [When the room is created](#when-the-room-is-created) for the places that are
deliberately not lazy.

The room belongs to the **session**, not to the checkout. A session has exactly one agent-running
daemon, but its repo may live elsewhere; keying the room on the worktree would leave it homeless
whenever the two are split. Keying it on the session gives it one unambiguous host in every
placement, and lets the worktree be something the room reports on rather than the thing it belongs
to.

## Roles

| Role | Who it is | When it exists |
|---|---|---|
| **Facilitating daemon** | The daemon **running the session's agent**. Hosts the session room, is its first participant, serves file access to the other participants, publishes activity, owns the room's metadata. Session attachments are materialized here. | Always. |
| **Codebase daemon** | The daemon **holding the checkout** when it is not the facilitating daemon. Hosts no room; answers the facilitating daemon's worktree measurements and tool calls over `tddy-rpc`. | Only when the repo is remote ([split placement](remote-managed-worktree.md)). |

In the ordinary case these are the same process: one daemon runs the agent *and* holds the worktree,
so every measurement and every file read is local. Split placement separates them, and the
facilitating daemon then reaches the checkout the same way the agent already does — over `tddy-rpc`
to the codebase daemon. The room does not move; it stays with the agent it serves.

## When the room is created

A room is opened by the first thing that needs it, and by nothing earlier.

| What opens it | When |
|---|---|
| **`ConnectSession` from a caller that arrived over LiveKit** | A remote browser or desktop client connects to the session. The room is opened before the call answers, and a failure fails the call: that caller needs the room. |
| **`ConnectSession` from any other caller** | The desktop's own window, the daemon's HTTP route, a local socket. Nothing on this host needs the room, so the call answers at once and the room is opened in the background, making the session reachable from elsewhere. The outcome is reported on the [integration status](daemon-settings.md#integration-status), never to the caller. |
| **`OpenSessionRoom`** | A client that is about to join the room asks for it by name: a `tddy-session-sync` mirror, a `tddy-tools pty-relay --livekit-url`. LiveKit's own RPC (`session_room.SessionRoomService`), present only on a daemon that has LiveKit wired. It answers with the room's coordinates once the room is open and fails, naming the room, when it cannot be — and when the daemon has no LiveKit credentials. A session this daemon does not facilitate, or one that records no checkout, is refused. |
| **`AttachSessionAgent`** | An agent owned by another daemon is attached to the session, or a seeded agent's clone is claimed for it. Done before that peer is contacted, so it is never asked to join a room nobody hosts; a daemon with no LiveKit credentials refuses the attach outright rather than recording a roster entry that resolves to nothing. |
| **A [split session](remote-managed-worktree.md)'s start** | The facilitating daemon opens the room itself. The agent it is about to spawn is handed a token minted for exactly that room and no connection precedes it — and LiveKit is that placement's transport to its own checkout rather than an addition to it, so there is nothing to defer. |

Everything else that needs the room arrives through one of those. Participant admission
refuses a session this daemon does not host rather than opening one, and the attach above is what
guarantees there is something to be admitted to. A `tddy-session-sync` mirror and a
`tddy-tools pty-relay --livekit-url` each call `OpenSessionRoom` before joining, because each then
waits for `daemon-{instance_id}` to already be there; `ConnectSession` is not what they ask, since
for a caller that did not arrive over LiveKit it opens nothing they could wait on.

Only sessions this daemon **facilitates** and which record a checkout on it get a room from either
call; any other session type is answered without one (`ConnectSession`) or refused
(`OpenSessionRoom`).

**Lazily, not conditionally.** The alternative was to decide up front which sessions need a room,
and the only signal available that early is the session type — which cannot answer the question. The
types that look exempt, `claude-cli` and `cursor-cli`, are exactly the ones that run agents and
therefore *do* have rooms. `ConnectSession` answering those types with empty LiveKit coordinates is
about a session's **terminal** room, a different room with different participants, and reading it as
"these types do not use LiveKit" is the mistake that framing invites. Deferring asks no question at
all: the room appears when it is first wanted, so every consumer's guarantee holds without anyone
having to predict who the consumers are.

**One room per session, however many callers arrive at once.** Opening is single-flighted per
session: concurrent callers take turns, and all but the first find the room already open and take
that answer. Re-checking under the lock is not the same as checking twice — asking whether a room is
open and then opening it are two steps, registering a room replaces whatever entry was there and
aborts the previous room's tasks, and a second join under `daemon-{instance_id}` has the server
disconnect the participant that was already there. Without the interlock two simultaneous connects
would leave the room the winner registered served by a connection the loser had already been dropped
from.

**A failure is a failure, for the caller that asked for the room.** A caller that arrived over
LiveKit, or that called `OpenSessionRoom`, and could not get a room is told so, naming the room it
could not create. It is *session creation* and *local attach* that do not depend on a reachable
LiveKit server; the room plainly does, and a caller handed coordinates nothing is serving would only
discover that by waiting. A local caller is never told: its attach succeeds whatever LiveKit does,
and the failed background open shows as `Unreachable` in the integration status.

### The terminal bridge shares this lifecycle

A `claude-cli` session's PTY is also served to LiveKit clients, by a participant in the common room
under `daemon-{instance_id}-{session_id}`. That is how a client which is *not* on this host drives
the terminal, and it is LiveKit work for the same reason the room is — so it is established by the
same open, under the same lock: a session cannot end up with a room a remote client can find and
a terminal it cannot type at. The desktop reaches its own host over IPC and drives that terminal
without a bridge at all, so a desktop-only deployment creates neither, ever.

Where the terminal will be served is a pure function of the deployment config and the session id, so
`StartSession` reports those coordinates without contacting anything — deferring *when* the
participant joins does not move *where* it is. A session with no terminal to bridge is not a failure;
a session that has one and could not be bridged is.

The bridged terminal opens like a host-served one: with a snapshot of the current screen at a
sequence point, then offset-stamped live output, and it answers a snapshot request at any time —
never a raw-output replay and a forced redraw. See
[Terminal sessions § Room-carried terminals](terminal-sessions.md#room-carried-terminals-terminalterminalservicestreamterminalio).

A session started from [Telegram](telegram-session-control.md) is the one start that bridges eagerly.
Its reply hands a human the room and identity to attach with, so the LiveKit consumer has already
arrived — the message *is* the asking — and an invitation to a room nobody joined would be no
invitation. That bridge is announced on success and logged on failure, never fatal to the start.

## Membership and identity

| Participant | Identity | Joins |
|---|---|---|
| Facilitating daemon | `daemon-{instance_id}` | When the room is created, as its **first participant** |
| Split session's agent | `split-agent-{session_id}` | When its `tddy-tools --mcp` child connects |
| Further agents (fastcontext, discovery) | Their own | Minting a second token for the same room; no daemon-side registration |

First-joiner-ness is a consequence of ordering, not a race. The daemon creates the room and joins it
before the call that opened it answers, and a participant learns where the room is from that same
answer — `OpenSessionRoom` (or, for a caller that arrived over LiveKit, `ConnectSession`) is both what
puts the daemon in the room and what tells the caller which room to look in, so nothing can arrive
ahead of it. On a split placement the ordering is the older
one: the room is joined while the only thing that could join it, the agent about to be spawned with a
token for it, does not yet exist.

## File access

The facilitating daemon serves the room's file surface at one identity, and every participant
addresses it: `ExecuteTool` and `StreamExecuteTool` on `connection.ConnectionService`,
`ListWorktreeDirectory` and `ReadWorktreeFile` on `worktree.WorktreeService`, `ReadHostDocument` on
`session_files.SessionFilesService`, and the terminal family on
`terminal_session.TerminalSessionService`. When the repo is local it answers from its own filesystem;
when the repo is remote it forwards to the codebase daemon over the peer routing that already exists
(`classify_exec_tool_route` → `forward_to_peer`).

**Participants never learn which case they are in.** That is the point of putting the room on the
agent's daemon rather than on the checkout's — and it is what a split session's agent relies on: its
`TDDY_REMOTE_SERVER_IDENTITY` is the facilitating daemon, and its scoped join token admits it to this
room and no other.

## Activity

The facilitating daemon measures the checkout every `session_room.poll_interval_ms` and compares
consecutive snapshots:

- a changed HEAD is a **`commit`** event;
- a changed tracked-diff summary is a **`files_changed`** event;
- an identical snapshot publishes nothing.

A publish that fails — the room's connection dropped under it — is counted as
`tddy_livekit_publish_failures_total{topic}` (the topics are `worktree.activity` and
`session.activity`), beside the log warning the failure already carried; each hosted room also
holds one open-room slot in `tddy_livekit_rooms_connected` for as long as the daemon hosts it. See
[daemon-settings § Prometheus metrics](daemon-settings.md#prometheus-metrics).

A change in the **untracked** file count alone produces no event but does refresh room metadata. The
event schema carries numstat counts, which are all zero for an untracked path, so such an event would
be a notification with no content — and every write is untracked for the moment between the file
appearing and `git add` staging it, so treating it as activity would put an empty event in front of
the commit that actually describes the work.

**Where the measurement comes from depends only on placement.** A local checkout is measured by
shelling out to git (`rev-parse HEAD`, `status --porcelain`, `diff --numstat HEAD`); a remote one by a
single **`GetWorktreeSnapshot`** RPC to the codebase daemon, which runs exactly the same measurement
against its own filesystem. One poll is one round trip, not three — so a split placement costs
latency, never a different answer. A peer that cannot be reached costs the room a tick and nothing
else: an unreachable measurement is *unavailable*, never an empty snapshot, because an empty
`head_commit` would otherwise broadcast a commit to the empty sha on every network hiccup.

A local checkout that exists but is not a git checkout — no `.git`, or a `.git` file naming a
gitdir that was pruned, as under `.worktrees/<project>/homes/<id>` — is told apart before any git
runs. The room opens with an empty snapshot, logs the reason once, and the poll stops measuring
while it keeps broadcasting the session's agent activity; seeding the uncommitted state is not
retried. A checkout that is a repository is measured as above, and a checkout directory that is
gone altogether still stops the poll.

Events are published **once**, on the reliable data channel, with no `destination_identities` — a
true broadcast, independent of how many peers are connected. They carry `kind`, a monotonic `seq`, a
timestamp, the changed-file count, `+`/`-` line counts and the HEAD sha, encoded as a binary
`worktree_activity.WorktreeActivityEvent`. They carry **no file contents, no diff hunks and no file
paths**: an event says *that* the checkout moved, and reading it is what the file-access RPCs in the
same room are for.

Today every receiver does exactly one thing with an event — emits a single `DEBUG` line through
`tddy_service::worktree_activity::format_worktree_activity_for_log`. Nothing derives state from one.

Agent-activity records are broadcast on `session.activity` as metadata frames: the record without
its `input` and `result` bodies, with `changed_paths` trimmed to fit the 8 KiB broadcast limit. The
poll reads only the bytes appended to `agent-activity.jsonl` since its last tick.

## Room metadata

The room's metadata is the current working-tree summary: `head_commit`, `branch`, `changed_paths`,
`changed_files`, `lines_added`, `lines_removed`, `untracked_files`, `attachments` and
`updated_at_unix_ms`. A participant joining mid-session reads it from `room.metadata()` without
waiting for the next event, so a second agent can start at any time and know where things stand.

JSON rather than protobuf: it is a LiveKit string field browsers read as well as daemons, and a
snapshot rather than a message on a schema-versioned channel.

Two properties worth knowing:

- **Metadata is written before the event that announces it.** "An event was observed" therefore
  implies "the metadata already reflects it", so a participant reacting to an event never reads a
  snapshot older than the event that woke it. A metadata write that fails holds the change back so
  the next tick retries the whole announce; a *publish* failure does not, and burns the `seq` —
  the schema documents a gap as a lost event.
- **`changed_paths` is capped** at 200 entries, with `changed_paths_truncated: true` added when it
  is. The count fields still carry the true totals. Without the cap a large refactor produces
  metadata the server rejects, and the retry-on-failure rule above would then retry the same
  oversized write every tick forever.

Note that `changed_paths` inherits git's presentation — C-quoted names for non-ASCII paths, and
`{old => new}` rename syntax — so it is display-only.

## Attachments

A session's attachments are materialized on the facilitating daemon, in every placement, and served
to that room's participants through `session_files.SessionFilesService`'s `ReadHostDocument` /
`StreamReadHostDocument` under
`scope = SESSION_ARTIFACT`, `relative_path = "attachments/{basename}"`. Their basenames are listed in
room metadata, so a joining agent learns what is shared with no extra round trip.

This is why a split session's forwarded `StartSession` clears `attachments` from the workspace
request: attachments are consumed by the coding agent, the agent runs on the facilitating daemon, and
a copy beside the checkout would move bytes across the network to a host nobody reads them from.

## Configuration

Requires the `livekit:` block. Without credentials no room is created and nothing that connects to a
session asks for one — the room is an addition to a session, never a prerequisite for one. With
credentials the same holds of a session's *start* and of a *local* attach: it is a remote caller, or
a client that asks for the room by name, that needs LiveKit, so a deployment whose server is merely
down goes on starting and attaching to sessions. What LiveKit is doing — disabled, misconfigured,
connecting, connected, unreachable — is readable as the [integration status](daemon-settings.md#integration-status).

Rooms are an optional integration in the code as well as in the configuration. The session host and
the session-launch code reach every room capability through the daemon's extension ports, and the
LiveKit integration implements them; only the daemon's own wiring brings the two together. A daemon
whose wiring leaves LiveKit out starts, attaches to, resumes and deletes sessions as one with no
`livekit:` block does.

| Key | Default | Role |
|---|---|---|
| `session_room.poll_interval_ms` | 2000 | How often the checkout is measured. Lower means fresher activity and heavier git load: every tick spawns git subprocesses per hosted room. Rejected at config load if out of range, rather than clamped — a `0` would otherwise become a silent git storm. |
| `session_room.git_timeout_ms` | 5000 | Ceiling on one measurement, enforced on the git child rather than only on the waiter. A repo that exceeds it (a stale `index.lock`, a stalled network filesystem) loses that tick's freshness and nothing else. |

Both are overridable by `TDDY_SESSION_ROOM_*`, following the daemon's usual
`defaults ← daemon.yaml ← TDDY_*` precedence.

## Lifecycle

A room is closed when its session is deleted — through the `DeleteSession` RPC, through Telegram's
delete, or when `RemoveWorktree` destroys the checkout it was measuring (matched by path). Closing
aborts both the serving connection and the poll loop; without it the room would keep shelling out to
git in a directory that no longer exists. Each of those paths reaches the room through the
`SessionRooms` port, so a daemon with no rooms closes nothing and the code that deletes a session does
not depend on LiveKit.

If the hosting connection ends on its own, the daemon logs at `error` and stops the poll loop rather
than publishing into a dead connection. It does not rejoin — the LiveKit SDK handles connection-level
reconnects underneath, and an SDK give-up is reported rather than papered over. This matches how the
daemon's common-room participant behaves.

## Known limitations

- **A split session's room is not re-opened when the daemon restarts.** The registry starts empty.
  A co-located session recovers by itself, because the next connection to it opens its room again by
  the same path that opened it the first time. A split session's room is opened only by its start and
  its checkout is on another host, so a split agent resumed against a restarted daemon times out on
  its ten-second wait for the participant. Tracked in `docs/dev/TODO.md`.
- **The room-creation call is not bounded by a timeout.** A configured server that accepts a
  connection and then never answers makes the *call that asked for the room* — an `OpenSessionRoom`,
  or a `ConnectSession` that arrived over LiveKit — wait rather than fail fast. A session's start and
  a local attach make no such wait, so it never costs anyone a session. A background open against
  such a server holds that session's opening lock until LiveKit gives up, and an `OpenSessionRoom`
  for the same session waits behind it. Tracked in [`docs/dev/todo/`](../../dev/todo/).
- **A claude-cli split agent cannot read its own attachments.** They are served in its room over
  `session_files.SessionFilesService`'s `ReadHostDocument`, which a browser or a second agent can
  call, but that agent speaks only `ExecuteTool` — whose tools are worktree-rooted with traversal
  rejected. Tracked in [`docs/dev/todo/`](../../dev/todo/).
- **Attachments added after a session starts** are written only to the agent-side session and never
  reach the room's metadata listing.
- **`git diff --numstat HEAD` is HEAD-relative**, so committed-but-unpushed work counts as zero
  changed files. This matches what the Worktrees screen shows for the same checkout; the HEAD sha in
  metadata is what makes commits visible.

## Related documentation

- [Remote managed worktree](remote-managed-worktree.md) — the split placement this builds on
- [LiveKit common-room peer discovery](livekit-peer-discovery.md) — the room this one sits beside
- [Session room module](../../../packages/tddy-daemon-livekit/docs/session-room.md) — the implementation
- [LiveKit session reach](../../../packages/tddy-daemon-livekit/docs/livekit-service.md#livekitsessionreach--opening-the-room-for-a-reached-session) — which callers wait, and how status is reported
- [Daemon settings](daemon-settings.md) — the integration status
- [The identity boundary and the LiveKit service](auth-livekit-services.md) — the crate that owns it, and who mints its room JWTs
- [Daemon changelog](changelog/)
