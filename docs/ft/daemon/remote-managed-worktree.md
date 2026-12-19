# Remote Managed Worktree — choose which daemon holds the codebase

> Extends [managed-codebase mode](remote-codebase-mode.md). That feature made the agent reach its
> codebase only through `mcp__tddy-tools__*` exec tools; this one lets the codebase live on a
> **different daemon** than the agent, chosen per session from the web UI.

## Summary

Today a session has exactly one host axis: `StartSessionRequest.daemon_instance_id` decides where
the agent *and* its git worktree go, together. Managed-codebase mode already removes the agent's
native filesystem access, but the worktree it proxies to is still created on the same daemon that
runs the agent.

This feature splits that axis. A session gains a second, independent placement:

- **`daemon_instance_id`** — where the agent process runs (host A). Unchanged.
- **`codebase_daemon_instance_id`** — where the git worktree lives (host B). New.

When the two differ, host A's daemon creates a `workspace` session on host B (over the existing
LiveKit peer-forward path), spawns the agent locally with **no repo on disk**, and the agent's
`tddy-tools --mcp` reaches the worktree by calling `ConnectionService/ExecuteTool` **directly on
daemon B over LiveKit RPC**.

This is the same tool-proxy model the sandbox already uses over stdio — `tddy-tools` speaks
`tddy-rpc`, and LiveKit is simply another binding for it, alongside stdio and HTTP/Connect.

```
host A                                    host B
┌────────────────────────────┐            ┌──────────────────────────┐
│ claude (claude-cli)        │            │ tddy-daemon (B)          │
│   no Read/Write/Bash       │            │   workspace session      │
│   ↓ MCP (stdio)            │            │   git worktree  ← real   │
│ tddy-tools --mcp           │            │   tool_engine::execute   │
│   ↓ tddy-rpc               │            └──────────▲───────────────┘
│   LiveKit RpcClient        │  LiveKit data channel │
│     → daemon-B ────────────┼───────────────────────┘
└────────────────────────────┘
  tddy-daemon (A): spawns the agent, mints the room token,
                   owns the paired B-side session's lifecycle
```

## User Story

As an operator, I want to start an agent session on my laptop while the repository it works on
stays on my workstation — because the workstation has the checkout, the build cache, and the
toolchain — so that I can drive a coding agent against a codebase I have not cloned locally, and
choose that placement from the new-session form rather than a CLI flag.

## Placement model

| `daemon_instance_id` | `codebase_daemon_instance_id` | Result |
|---|---|---|
| `A` | empty | Co-located. Exactly today's behaviour. |
| `A` | `A` | Co-located. Explicit form of the above. |
| `A` | `B` | **Split.** Agent on A, worktree on B. |

A fourth placement is requested by its own field rather than by a host id:

| Request | Result |
|---|---|
| `sandboxed_codebase = true` | **Sandboxed codebase.** Agent and worktree on this daemon, the worktree inside a `--workspace-tools` jail the agent reaches only through `mcp__tddy-tools__*`. |

`codebase_daemon_instance_id` is only meaningful together with `managed_codebase = true`: an agent
that still has native filesystem tools has nothing to proxy through. A split placement without
`managed_codebase` is a request error, not a silently co-located session.

Every start path records `managed_codebase` in the session's `.session.yaml` (`false` is never
written, so an older file reads as not managed), and `ListSessions` reports it as
`SessionEntry.managed_codebase`. The web opens the agent activity sidebar by default for such a
session ([agent activity pane](../web/agent-activity-pane.md#right-sidebar-open-by-default-for-managed-sessions)).

A split placement needs a room integration (LiveKit): the agent's only route to its checkout is the
session room the agent's daemon hosts. A daemon without one refuses the start with
`FailedPrecondition` "cannot place a session's codebase on another daemon: …", before anything is
created on the codebase daemon. The split-session code reaches the room through the daemon's
extension ports, and the LiveKit integration implements them.

### Co-located: SSH Host alias (`ssh_config_host`)

On a co-located managed `claude-cli` session, `StartSessionRequest.ssh_config_host` names an
OpenSSH `Host` alias from the session host's `~/.ssh/config`. The code-managing daemon remains the
SSH client; `tddy-tools` inside the jail does not open SSH.

| `ssh_config_host` | Worktree | Exec catalog |
|---|---|---|
| empty | Created on the daemon's local disk (today) | `LocalShell` — `execute_tool` on the local root |
| set | Materialized on the SSH target via `setup_remote_worktree`, at `$HOME/.tddy/repos/<repository>/.worktrees/<session>` on the target, resolved through its shell | `RemoteShell` — the tool-engine shell over the `tddy-remote-shell` port (`SshShell` on the alias, one option set: `BatchMode=yes`, `ConnectTimeout=15`, `ServerAliveInterval=5`, `ServerAliveCountMax=3`) against the remote worktree path |

The alias is persisted on `.session.yaml` and listed on `SessionEntry`. Failed SSH (unknown host,
BatchMode, missing agent key) surfaces as start or tool failure; there is no fallback to local
filesystem reads or writes.

The create-session form offers aliases from `ListSshConfigHosts` on the session host plus an empty
(local) choice (`create-session-ssh-config-select`).

### Agent on the target (`StartSessionRequest.target`)

The second SSH mode names a **target** instead of an exec host: the agent itself runs on the
machine the daemon reaches through the remote-shell port, with no tddy software on it. The
worktree is created on the target, the agent starts there in an interactive remote shell, and
its terminal, stop, exit status and resume behave as a local session's do. `ssh_config_host`
keeps the meaning above — agent local, tools remote — and the two fields are mutually exclusive
on a start. Session targets are specified in
[claude-cli-session.md](claude-cli-session.md#the-generic-cli-spec-launch-serves-claudes-needs).

The agent is the **target's own**: a start or resume reads its spec and runs its bare command from the
target login's `PATH`, so the daemon's host needs no copy of the agent. Before the worktree is cut the
target's login shell is asked for that command; a target without it fails the start or resume
`FAILED_PRECONDITION`, naming the command, and an unreachable one `UNAVAILABLE`.

A target session's **secondary tabs** open on the target as well: a shell tab "On target" runs the target
user's login shell in the session's worktree there, and an agent tab "On target" runs the agent there by its
bare command, through the same remote shell; each is recorded and restored as such — see [Session liveness § A target session's tabs](session-liveness.md#a-target-sessions-tabs).

### Split: SSH Host alias (`ssh_config_host`)

When `codebase_daemon_instance_id` names a different host than `daemon_instance_id`, the **codebase
host (B)** is the OpenSSH client — it holds the checkout and runs `RemoteShell` when
`ssh_config_host` is set. The agent host (A) must not list A's aliases or open `ssh(1)` locally.

| Piece | Behaviour |
|---|---|
| Create-session list | `ListSshConfigHosts` with `daemon_instance_id` = B (`sshConfigListDaemonId`) |
| Operator choice | Same `ssh_config_host` field as co-located; forwarded on the workspace `StartSession` (`workspace_start_request` clones the operator request) |
| SSH client daemon | `ssh_client_daemon_instance_id` returns B when split, A when co-located |
| Agent on A | No worktree, no SSH — tools reach B over LiveKit `ExecuteTool` as today |

End-to-end exec on the SSH target (e.g. a split `Read` returning bytes from T) is `RemoteShell` on B
(stack node 2); this node only retargets the dropdown and pins the forward so A never consumes the
alias locally.

Tools a specialized agent has taken over are still refused before dispatch; they are not routed over
SSH. `ReadLints`, LSP tools, and `SemanticSearch` are unavailable over `RemoteShell` and return an
explicit error.

## Sandboxed codebase placement

`StartSessionRequest.sandboxed_codebase = true` jails this daemon's own checkout and runs
`claude-cli` beside it, unconfined, with every native filesystem and shell tool withdrawn. It is the
split orchestration with the peer hop removed: a **local** `workspace` session holds the worktree
with `sandbox: Some(true)`, the same `JailedWorkspaceSandboxProvisioner` jails it, and the agent's
MCP addresses that workspace session — so `exec_tool_route`'s existing predicate
(`session_type == "workspace" && sandbox == Some(true)`) lands every tool call in the jail.

The agent's tool environment names this daemon over HTTP and carries **no LiveKit fields**, so the
placement needs no common room, no peer discovery and no join token. A daemon with LiveKit
unconfigured serves it.

### What it confines, per platform

| Host | Jail | Confines |
|---|---|---|
| macOS | Seatbelt | the checkout, the build, and filesystem access outside it |
| Linux | cgroups | process and network — **not** filesystem writes outside the checkout, because the jail shares the host filesystem root |

Each daemon advertises what its jail confines, as `sandboxed_codebase: { confines_filesystem }`, on
both surfaces it describes itself over: the LiveKit common-room advertisement and `/api/config`.
A daemon that advertises neither does not serve the placement, and the web disables the control
naming that host rather than offering a session it would refuse.

### What a sandboxed-codebase session cannot also ask for

The placement is mutually exclusive with every other one, and each combination is refused naming
both so the caller learns which field to drop:

| Combined with | Refused because |
|---|---|
| `managed_codebase` | that placement jails the agent; this one jails the code |
| `sandbox` | the same inversion, in the opposite direction |
| `codebase_daemon_instance_id` | that is this inversion across two hosts, already served by a split |
| `session_type` ≠ `claude-cli` | no other agent's tool surface can be withdrawn |
| `recipe` | a recipe resolves `TDDY_REPO_DIR` where the agent is, not where the code is |
| `dangerously_skip_permissions` | the confinement claim rests on the deny list that flag bypasses |

### What a split session cannot also ask for

One otherwise-valid option cannot be served on a split placement. It is **refused** with
`invalid_argument` naming the field, rather than silently dropped — a session that came up without
its recipe looks exactly like the session that was asked for.

| Field | Why it cannot be served here |
|---|---|
| `recipe` | A workflow recipe's tooling resolves `TDDY_REPO_DIR` on the agent's host |

It needs a repository on the daemon running the agent, which a split session does not have. This
mirrors the v1 restriction the original remote-codebase mode already carries (recipes other than
`free-prompting` were out of scope there too).

**`specialized_agents` and `semantic_index` are not among them.** Both were refused here once, on
the premise that a peer's agent is admitted to the session's room only after the spawn opens it. The
premise was false — claiming a clone opens that room itself — and both are answered by the rule the
rest of this document is built on: *the work goes where the worktree is.*

| Field | Where a split placement serves it |
|---|---|
| `specialized_agents` | On the codebase host, which is the host holding the roster. An agent owned by that host reads the authoritative worktree with no clone; an agent owned by any other host gets a clone, exactly as an attach gives it one |
| `semantic_index` | On the codebase host, against the worktree that exists there — the index is built beside the code it indexes |

Where an agent runs decides **how the session is split across hosts**, never whether it may be seeded
([session-agent-roster.md](session-agent-roster.md) § Seeding at start). Nothing about the placement
is a gate on the selection.

**The UI must not offer what is refused.** `CreateSessionPane` defaults `recipe` to `"tdd"` and sends
it whenever managed codebase is on — so without a matching gate, the *only* thing the codebase-host
selector could produce is a request the daemon rejects. The form therefore withdraws the Recipe
control once a codebase host is chosen, and sends an empty `recipe`. Putting the codebase back on
the session's own host restores it: the withdrawal is a property of the split, not a one-way door.
The specialized-agent picker and the Semantic index toggle are **not** withdrawn — on every
placement they are served, so on every placement they are offered.

The **Sandbox** control is also withdrawn on a split placement today, on the same terms the Recipe
control is. The daemon no longer refuses `sandbox = true` on a split placement (see § Sandbox:
placement-dependent semantics below), but the web form still hides the checkbox there until a
separate PR (`web-split-sandbox-toggle`) exposes it — so the daemon admits a combination the UI
does not yet offer.

### Sandbox: placement-dependent semantics

On a **co-located** placement (`codebase_daemon_instance_id` empty or self), `sandbox = true` keeps
today's meaning: it jails the *agent* on the daemon running it, and that jail resolves its worktree
on the same daemon.

On a **split** placement, the same flag is **inverted**: it confines the **codebase half**, not the
agent half. The agent runs unsandboxed on A; the `workspace` session on B is sandboxed via the
existing `workspace-tool-sandbox` path (`run_exec_tool_locally` dispatch + per-session jail
provisioning), which reads `sandbox: Some(true)` off the workspace metadata the codebase host
persists from the forwarded request.

| Half | Sandbox | Why |
|------|---------|-----|
| Agent (daemon A) | **Unsandboxed** — `sandbox: None` metadata | The agent runs on the operator's host with managed MCP tools; jailing it there would confine nothing that touches the repository, which lives on B. Keeping the agent half unsandboxed also preserves the existing `spawn_split_agent` path and resume routing. |
| Codebase (daemon B) | **Sandboxed** — `sandbox: Some(true)` metadata | The workspace session on B holds the checkout, so the workspace tool sandbox is the jail that confines the repository-side `Shell`/`Write` work the agent proxies to it. |

The inversion is a property of the split placement, not of the flag: co-located sandbox is
unchanged. Validation gates for split+sandbox are the same as split today (`managed_codebase`,
`session_type = claude-cli`, eligible codebase daemon); `recipe` is still refused on a split
placement. Resume/relaunch of the sandboxed codebase half after a stop or daemon restart is a
separate PR (`split-sandbox-resume`).

### Why claude-cli only

v1 restricts split placement to `session_type: "claude-cli"`. A `cursor-cli` request carrying
`codebase_daemon_instance_id` is refused with a clear error rather than silently co-located.

The reason is enforceability. For claude-cli, managed-codebase is enforced by construction:
`build_claude_allowlist` maps the discovered exec tools to `mcp__tddy-tools__*` and emits
`--allowedTools`, plus `--disallowedTools` covering the native aliases. A native `Read` or `Bash`
call is impossible, not merely discouraged.

`cursor-agent` has no `--allowedTools`/`--disallowedTools` equivalent anywhere in this codebase, so
a split cursor session could only be *guided* — via `REMOTE_APPENDIX` and a `.cursor/rules/*.mdc`
entry — never *prevented* from attempting native filesystem access. It would also need a context
dir, an MCP config, tool-relay env, and resume-env plumbing that the non-sandboxed cursor path
does not have today (`cursor_cli_spawn.rs` only records `managed_codebase` in the session's metadata). That is
substantial work for a materially weaker guarantee, so it is deferred and tracked in
`docs/dev/TODO.md`.

## API surface

### `StartSessionRequest` (connection.proto)

```proto
// Daemon instance whose filesystem holds this session's git worktree. Empty or matching
// `daemon_instance_id` = co-located (the pre-existing behaviour). When it names a different
// eligible daemon, that daemon creates a `workspace` session holding the worktree and the agent
// reaches it only via mcp__tddy-tools__* over LiveKit.
// Requires managed_codebase = true and session_type = "claude-cli". A cursor-cli request
// carrying this field is refused (see § Why claude-cli only).
string codebase_daemon_instance_id = 32;
```

```proto
// Session id the caller wants the new session created under, instead of a freshly minted one.
// Honoured only for session_type "workspace"; any other type is a request error rather than a
// silently ignored field. Refused with already_exists if it names a session that already exists.
string requested_session_id = 33;
```

This exists so a split start can name the B-side session **before** contacting B. Without it, a
forward that times out leaves A knowing a session may have been created but not what it is called,
and the teardown cannot run — see § Teardown.

```proto
// The agent half of a split placement: which session, on which daemon, works in the worktree the
// `workspace` session being created holds. Honoured only for session_type "workspace" — and never
// alongside `agent_clone`, since a checkout cannot be both a clone's mirror and a split session's
// working tree. Both fields or neither: a daemon named with no session on it names a host but
// nothing that works in the checkout.
message SplitAgentPlacement {
  string session_id = 1;
  string agent_daemon_instance_id = 2;
}
SplitAgentPlacement split_agent = 35;
```

B cannot derive this from anything else in the request, and it needs it: B runs no agent, so
"is a withdrawal attached to this checkout enforced anywhere, and where" is answerable only from
what A tells it. The `workspace` session persists it, which is what makes the pairing readable from
**either** half — the agent half already records the codebase half. See
[session-agent-roster.md](session-agent-roster.md) § Enforced at two layers.

### `SessionEntry` (connection.proto)

```proto
// Daemon instance holding this session's worktree, when it is not the daemon running the agent.
// Empty for co-located sessions. Lets the web render "agent on A / codebase on B".
string codebase_daemon_instance_id = 29;
// The paired `workspace` session on that daemon whose worktree this session works in.
// Empty for co-located sessions.
string codebase_session_id = 30;
```

### `SessionMetadata` (`.session.yaml`, tddy-core)

```rust
/// Daemon instance holding this session's worktree. Absent for co-located sessions and legacy
/// files. Persisted, unlike `SessionEntry.daemon_instance_id`, which is stamped at read time —
/// a split session cannot be attributed by "who answered ListSessions", because two daemons
/// each legitimately hold one half.
pub codebase_daemon_instance_id: Option<String>,
/// The paired `workspace` session id on that daemon. Absent for co-located sessions.
pub codebase_session_id: Option<String>,
/// The other direction, written on the B-side `workspace` session: the daemon running the agent
/// that works in *this* worktree, and the session on it. Absent for every session but the codebase
/// half of a split placement — a standalone workspace session and an agent clone's mirror included.
pub agent_daemon_instance_id: Option<String>,
pub agent_session_id: Option<String>,
```

The back-pointer is load-bearing rather than informational. A tool the roster withdraws from a split
session's main agent is refused inside the jail the **agent** half runs, and the attach that
withdraws it is routed to the **codebase** half, where it reads that session's metadata. Without the
pairing, a `workspace` session no agent works in is indistinguishable from one that is, and a
tool-replacing agent is accepted onto it while nothing enforces the withdrawal.

For a split session, host A's `.session.yaml` has **`repo_path: None`** — there is no repository on
A. Every consumer that reads `repo_path` to reach a worktree must treat a split session as
"worktree is elsewhere", not as a malformed session.

### `RemoteToolEnv` (tddy-core)

Gains the credential needed for the LiveKit binding. The existing `livekit_url`, `livekit_room`
and `server_identity` fields are populated for the first time.

```rust
/// Scoped LiveKit join token minted by the spawning daemon. Exported as
/// TDDY_REMOTE_LIVEKIT_TOKEN. Grants room-join for exactly this session's room under a pinned
/// participant identity — never the daemon's `livekit.api_secret`, which would let the agent
/// join any room as any identity.
pub livekit_token: Option<String>,
```

No new minting machinery is needed: `tddy_livekit::TokenGenerator::new(api_key, api_secret, room,
identity, ttl).generate()` already produces exactly this shape, with grants `room_join`,
`can_publish`, `can_subscribe`, `can_publish_data` and `can_update_own_metadata` — `can_publish_data`
being the one the RPC data channel requires. The daemon calls it at spawn with the common room and
a session-scoped participant identity.

This deliberately does **not** follow the precedent in `tddy-spawn`'s `spawner.rs`, which passes
`--livekit-api-secret` to spawned `tddy-coder` on the command line, where it is readable from
`/proc/<pid>/cmdline`. An agent process running model-authored code is not the place for a
credential that mints tokens for any room.

Env contract exported to the agent process:

| Variable | Meaning |
|---|---|
| `TDDY_REMOTE_LIVEKIT_URL` | LiveKit server URL |
| `TDDY_REMOTE_LIVEKIT_ROOM` | Common room name |
| `TDDY_REMOTE_LIVEKIT_TOKEN` | Scoped join JWT (new) |
| `TDDY_REMOTE_SERVER_IDENTITY` | `daemon-{B}` — the RPC-server participant to address |
| `TDDY_REMOTE_SESSION_ID` | The **B-side workspace session id** |
| `TDDY_REMOTE_SESSION_TOKEN` | Caller's session token, verified on B |
| `TDDY_REMOTE_DAEMON_INSTANCE_ID` | `B` |

### `SessionToolTransport` (tddy-tools)

A third variant beside the existing two. `tddy_livekit::RpcClient` already implements
`tddy_rpc::RpcClientTransport`, so the dispatch function is reused unchanged apart from carrying
the request envelope (see below).

```rust
pub enum SessionToolTransport {
    SandboxIpc { socket_path: PathBuf },
    DaemonHttp { /* … */ },
    /// Direct LiveKit RPC to a remote daemon's ConnectionService.
    LiveKit {
        url: String,
        room: String,
        token: String,
        server_identity: String,
        session_id: String,
        session_token: String,
        daemon_instance_id: String,
    },
}
```

Detection order in `detect_session_tool_transport()` is `SandboxIpc` → `LiveKit` → `DaemonHttp`, so
an in-jail session keeps its stdio path even when LiveKit env is also present.

### `StreamExecuteTool` (connection.proto)

The unary `ExecuteTool` returns `result_json` as one string. Over LiveKit any response above
`MAX_CHUNK_FRAME_BYTES` (60 000) is chunk-framed, and chunk reassembly is best-effort and
index-keyed — a lost frame wedges the call permanently with no error. A `Read` of a large file or a
broad `Grep` crosses that on day one.

A server-streaming sibling carries the result in bounded frames, following the discipline
`session_files.SessionFilesService`'s `StreamReadHostDocument` already proves:

```proto
rpc StreamExecuteTool(ExecuteToolRequest) returns (stream ExecuteToolChunk);

message ExecuteToolChunk {
  bytes  result_chunk   = 1;  // successive slices of result_json's UTF-8 bytes
  bool   is_error       = 2;  // set on the final frame
  string error_message  = 3;
  string job_id         = 4;
  bool   job_running    = 5;
  bool   last           = 6;  // final frame marker
}
```

- Frame budget `EXEC_TOOL_FRAME_BYTES = 48 KiB`, pinned by a compile-time assert against
  `MAX_CHUNK_FRAME_BYTES` with envelope headroom — the same guard as `HOST_DOCUMENT_FRAME_BYTES`.
- Cross-host it rides `forward_server_stream_to_peer`, which terminates a stalled stream as an
  **error** rather than a clean end, so a truncated tool result can never look complete.
- The unary `ExecuteTool` is unchanged and still serves the stdio and HTTP paths.

## Behavior

### Session start

1. `StartSession` on A validates the split request: `managed_codebase` must be true, `session_type`
   must be `claude-cli`, and `codebase_daemon_instance_id` must name an eligible daemon in the
   common room. Any failure is a request error before anything is created.
2. A calls `StartSession` on B over the existing peer-forward path with `session_type: "workspace"`,
   the same `project_id`, and the branch/worktree intent from the original request. B resolves the
   project (auto-provisioning by clone if it does not have it yet) and creates the worktree.
3. A mints a scoped LiveKit join token for the session and spawns the agent with the
   `TDDY_REMOTE_*` env above, a read-only context directory, and an allowlist that excludes every
   native filesystem tool. The launch also carries `--settings <context>/.claude/settings.local.json`
   (the `host_agent` variant's `hooks_flag`), loading the hooks file A writes there explicitly:
   `--setting-sources user` stays, to keep the checkout's own settings out, but on its own it
   would also skip that hooks file.
4. A writes `.session.yaml` recording `codebase_daemon_instance_id` and `codebase_session_id`, with
   `repo_path: None`.
5. Before the agent is spawned, A reads the branch B lists for its codebase half and writes the
   agent half's first changeset with that branch (and the orchestrator that started it, when one
   did). The agent half therefore lists with the codebase branch while its `repo_path` stays
   empty. A branch that cannot be read fails the start, and the codebase half is torn down as
   for any other failed agent step. The branch is recorded at start; a branch renamed later on
   B is not followed.

The spawned agent's `main` terminal is recorded in its session directory
(`terminals/main.capture`, rewritten while it runs and once more when it exits), as every other
agent's is. The start then watches the agent for the daemon's startup window
(`spawn_startup_grace_period_ms`): if the agent exits inside it, the start fails — naming how it
ended and quoting the tail of what it printed — and the worktree created on B is removed, as for
any other failed agent step. An agent that dies after the window leaves the start succeeded; its
exit is logged with its real status and its recording kept.

If step 2 or 3 fails, the whole start fails and any worktree already created on B is removed — no
half-built split session is left behind.

**Two things are required to actually deliver that**, and the obvious implementation has neither:

1. **A knows the B-side session id before it asks.** The peer-forward deadline
   (`peer_forward_timeout_secs`, 30 s by default) is short, but B's own
   worktree creation is bounded by `spawn_worker_request_timeout` (300 s by default) and B may
   `git clone` the project first. A forward that times out therefore tells A nothing about whether
   B went on to build the worktree — and without a name for it, teardown is impossible. A generates
   the id and sends it as `requested_session_id`, so a failed forward can still issue the delete.
   If B answers with a *different* id (an older peer that ignores the field), A tears down the id B
   reported and refuses the start: a peer that cannot honour the request cannot give the guarantee.
2. **The forward outlives B's own work.** With only the caller-chosen id, a deadline on A would
   tear down while B carried on building the worktree. The split forward therefore has **no overall
   deadline**: A forwards a *streamed* start (`forward_start_session_relaying`) and relays B's events —
   its worktree step, keep-alives and attachment progress — into the operator's start stream as they
   arrive. B sends a keep-alive every 5 s for the whole life of the start, so the only bound is the
   relay's per-frame idle timeout (`PEER_FORWARD_STREAM_IDLE_TIMEOUT`, 30 s): a live B is never cut off,
   a silent one is.

The outcome is classified from the stream, not from a status code:

| Outcome | Classified as | Teardown | Orphan warning |
|---|---|---|---|
| B answered with any status (including its own `DEADLINE_EXCEEDED`), or the transport refused before the stream opened | `PeerAnswered` — reported as B's answer | delete the requested id | no |
| B was silent for the idle window (stream never opened, or no frame for 30 s) | `PeerSilent` | delete the requested id | yes — B may still create the session after silence |

A split start reports its steps: the worktree step relayed from B, and the agent step (`STEP_AGENT`)
from A around the local agent spawn. A codebase daemon whose RPC participant has vanished surfaces after
the 30 s idle window, not after a fixed budget.

### Cancelling a split start

A streamed split start is a task on A, like any streamed start
([Background tasks § Session starts run as tasks](background-tasks.md#session-starts-run-as-tasks)). B runs
its half as a task of its own and names it first; A relays that `started` event into the operator's
stream with B's task id and instance id, after A's own. The create pane cancels the last task it was
told about, so on a split start **Cancel** addresses B's task, and A forwards the `CancelTask` to B.

Cancelling A's own task does the same from the other side:

1. While the forward is running, A stops waiting on it. If B has named its task, A sends B a
   `CancelTask` for it over the common room. B's clone stops, or B finishes its worktree cut and
   deletes the workspace session it made.
2. A then tears down the workspace session under the id it chose (`codebase_session_id`), whatever B
   had built, as it does for a failed start (`PeerSilent`). B may never have reported a task at all.
3. If the forward has already answered, A spawns no agent and tears down B's workspace session the
   same way.
4. If A's agent spawn was already running, the start finishes and A then deletes the session. That
   deletes B's paired workspace session too (see [Teardown](#teardown)).

Either way the start ends `CANCELLED`, and neither host keeps a workspace session, a worktree or a
partial clone.

### Agent working directory

There is no repository on A, so the agent's cwd is a context directory holding the
`REMOTE_APPENDIX` notice — telling the agent the real codebase is elsewhere and reachable only
through `mcp__tddy-tools__*`.

**It does not yet carry the codebase host's own `CLAUDE.md` / `AGENTS.md` / skills.** The
co-located managed path copies those from the worktree it sits beside; a split session's worktree
is on another daemon, so fetching them means bounded reads over the peer link plus a decision about
what a failed fetch means — which is a fallback decision, so it is deferred and marked in
`split_session.rs`. A split agent therefore sees the notice but not the project's own guidance.
Note also that the directory is deliberately **writable**, unlike `RemoteContextDir`: the agent has
no other scratch space on A.

### Tool dispatch

Each tool call becomes one `StreamExecuteTool` to `daemon-{B}`, addressed at B's RPC-server
participant identity. B resolves the worktree from the **B-side** workspace session id and its own
sessions base, then runs `tool_engine::execute_tool` against it — the same handler that serves
co-located managed sessions. **Connection status.** A forward the codebase host never answers — a
unary call or a stream open that outlives the forward deadline — is recorded as unanswered, and a
silent codebase host is shown disconnected.

**Long-running tools.** A forwarded stream is terminated after
`PEER_FORWARD_STREAM_IDLE_TIMEOUT` (30 s) without a frame. A tool whose result cannot begin within
that window must be driven through the existing background-job protocol — `Shell` with
`block_until_ms: 0` returns a `job_id` immediately, and `Await` is called in sub-deadline slices —
rather than one long blocking call. This is a constraint on the client, not a new keepalive
mechanism.

### Resume

A split session's `.session.yaml` has no `repo_path`, and the `TDDY_REMOTE_*` env was injected at
spawn time. Resume must therefore re-derive the remote wiring from the persisted
`codebase_daemon_instance_id` / `codebase_session_id` and mint a fresh join token — it cannot
reuse the original, which is scoped to a lifetime that may have elapsed.

`SplitSessions::resume_split_wiring` (`tddy-session-split`) re-derives that wiring, and the one CLI
resume every claude-cli session takes (`LaunchSessions::resume_cli_harness`) calls it first. A split
session resumes in its context directory with no commit identity of its own, and is given the
pre-rendered split flags ahead of its role's and the `TDDY_REMOTE_*` transport, as its split spawn
gives them. A codebase host that cannot be read refuses the resume.

**Resume reads the roster from the codebase daemon.** A split session's own `.session.yaml` never
holds a roster — its agents are recorded beside the codebase, on the workspace session the pairing
names — so the tools a resumed agent may call cannot be derived locally. Resume therefore issues a
routed `ListSessionAgents` (`session_agents.SessionAgentService`) against
`codebase_daemon_instance_id` and builds the spawn's `--allowedTools` / `--disallowedTools` from
what comes back. Claude's flags are fixed for the life
of the process, so this is the only moment a withdrawal can be imposed
(session-agent-roster.md AC25).

**An unreachable codebase daemon fails the resume.** "The peer is unreachable" and "nothing is
attached" produce the same empty roster, and reading the second from the first is how a relaunch
silently restores a tool the operator gave away. A split session whose codebase host cannot be
reached has no working tool call in any case, so the resume is refused with a message naming the
host — the same rule Teardown applies below.

### Teardown

`DeleteSession` on A deletes the paired workspace session on B before removing A's own session
directory. A failure to reach B fails the delete with a message naming the orphaned worktree — it
does not silently drop the B-side.

**"B says it has no such session" is not a failure.** B's workspace session is an ordinary, listable
session an operator can delete directly, and a delete that succeeded on B can still fail locally
afterwards. Treating B's `failed_precondition` as an error would make the A-side session
undeletable through the API from then on, with an error naming a worktree that no longer exists. So
"peer does not have it" is treated as already torn down and the deletion continues; only
*unreachable or failed* refuses. That is idempotency, not a swallowed leak — the distinction is
which of the two answers B gave.

**This requires fixing an existing gap.** `session_deletion.rs` gates worktree removal on
`session_type == "claude-cli"` only:

```rust
let claude_cli_worktree = metadata
    .as_ref()
    .filter(|m| m.session_type.as_deref() == Some("claude-cli"))
    .and_then(|m| m.repo_path.clone());
```

So deleting a `workspace` session removes its session directory but leaves the git worktree and its
`git worktree` registration behind — despite
[remote-codebase-mode.md](remote-codebase-mode.md) criterion 3 asserting otherwise. The filter must
widen to include `"workspace"`, and the local binding and its log strings renamed off `claude_cli_`.
Without this, every split session leaks a worktree on B.

`cursor-cli` sessions leak the same way. That is a pre-existing bug outside this changeset's scope
— widening the filter for it would change behaviour for sessions this feature does not touch — and
is recorded in `docs/dev/TODO.md` instead.

### Preconditions

Both daemons must already share the same `livekit.common_room` (and the LiveKit credentials to
join it): peer routing and the tool RPC both ride that room, and it is where each daemon advertises
the public key it signs session tokens with, so B verifies A's tokens against A's advertised key —
no secret is shared for authentication. The authenticated
GitHub user must map to an OS user on **both** daemons; B runs the tools as its own mapped user.

### Trust model

**The agent process holds the caller's session token.** `TDDY_REMOTE_SESSION_TOKEN` is the user's own
session token, because that is what B authenticates against to resolve the worktree as the right OS
user. It is not scoped to `ExecuteTool` or to this session: it authenticates every RPC taking a
session token on **both** daemons, whichever service now declares it — `DeleteSession` against any
of the user's sessions, `StartSession`, project mutations. No co-located path hands an agent this
credential today (the sandbox uses `SandboxIpc` with an empty token).

This is a deliberate v1 property, not an oversight: the alternative is a session-scoped tool token
(audience = this session id, exec-tool methods only), which is recorded in `docs/dev/TODO.md`. Weigh
it before enabling split placement for users whose agents you would not trust with their own account.

**The agent is a room participant, and room participants are how daemons are discovered.** Peer
eligibility is decided from self-declared participant metadata, filtered only by identity prefix
(`web-`, `browser-`, `server`, `daemon-`). The split agent joins as `split-agent-<session_id>`,
which passed that filter — so an agent running model-authored code could publish a daemon
advertisement and insert an arbitrary host into every daemon's eligible list and the web's host
picker. `split-agent-` is now a reserved prefix that discovery rejects.

The join token still carries `can_update_own_metadata` because `TokenGenerator` is shared by every
LiveKit participant in the repo and narrowing it belongs in `tddy-livekit`, not here. The split
agent never calls `set_metadata`, so a narrowed variant should be free — recorded in
`docs/dev/TODO.md`. The identity filter is the robust half and is in place.

Unchanged from the existing multi-host model: any participant able to join the common room is an
eligible daemon. A split session lets an agent on A run arbitrary `Shell` in a worktree on B as B's
mapped OS user. That is the same authority `AddProjectToHost` and forwarded `StartSession` already
confer; this feature exposes it through the session form rather than adding new authority. The
scoped join token narrows only what the *agent process* holds — it cannot join other rooms or
impersonate another participant.

## Web UI

`CreateSessionPane` gains a **Codebase host** `<select>` inside the **claude-cli** managed-codebase
block, sourced from the same shared common-room daemon list as the existing Host selector.

- Rendered only when `sessionType` is `claude-cli`, `managedCodebase` is checked, and the common
  room advertises at least one daemon — so single-daemon usage is unchanged, and the control never
  appears where the request would be refused.
- Defaults to **"Same as host"** (empty value) — co-located, today's behaviour.
- Choosing a different daemon threads `codebaseDaemonInstanceId` into `StartSession`.
- Unchecking **Managed codebase** clears the selection, so the invalid combination cannot be sent,
  matching the existing convention where `specializedAgents` and `semanticIndex` are sent empty
  unless the block is open.

Note for implementation: the managed-codebase block exists **twice** in `CreateSessionPane` — once
in the cursor-cli branch and once in the claude-cli branch — sharing the same state and the same
`data-testid`s, so only one is mounted at a time. The new selector goes in the **claude-cli copy
only**. Because both copies share state, the claude-cli branch must also send an empty
`codebaseDaemonInstanceId` when the session type is cursor-cli, so a value chosen before switching
type cannot leak into a request that would be refused. One predicate (`isSplitCodebase`) governs
the selector's visibility, the Recipe, Sandbox and Dangerously-skip-permissions withdrawals, and what
the request carries for those three fields, so they cannot drift apart. It governs nothing else — in particular it never touches the
specialized-agent picker or the Semantic index toggle, which are offered and submitted on every
placement.

The sessions list renders a split session's placement as agent host and codebase host, sourced from
the new `SessionEntry` fields rather than inferred from which daemon answered.

## Non-goals

- **Web observability of the B side.** Long-lived streams (`StreamSessionActivity` and
  `StreamAcpReplay` on `activity.ActivityService`, `StreamTerminalOutput` on
  `terminal_session.TerminalSessionService`) do not cross daemons; the agent's own terminal
  and activity live on A and are unaffected. Watching B's worktree from the web is out of scope.
- **Multi-hop.** A addresses B directly; no chains of intermediate daemons.
- **Migrating the stdio or HTTP tool paths to `StreamExecuteTool`.** They keep the unary call.
- **A generic RPC router.** Each cross-host RPC remains a hand-written arm.
- **Splitting `cursor-cli` or `tool` (tddy-coder) sessions.** Only `claude-cli` in v1; see
  § Why claude-cli only.
- **Fixing the pre-existing `cursor-cli` worktree leak** in `session_deletion.rs`. Recorded in
  `docs/dev/TODO.md`.
- **Making `tddy-coder --remote` work.** Its bootstrap is still unimplemented
  (`run.rs:4000-4003`); this feature delivers the daemon/UI path instead and leaves the CLI
  entry point as it is.
- **Retiring `tddy-daemon --relay`.** The CLI `tddy-coder --remote` path keeps its relay; this
  feature does not change it.

## Related documentation

- [Remote-codebase mode](remote-codebase-mode.md) — the tool-proxy model this extends
- [Managed-codebase mode + discovery subagents](../coder/managed-codebase-subagents.md)
- [Projects screen & multi-host projects](../web/projects-screen-multi-host.md) — `AddProjectToHost`, auto-provisioning
- [Daemon selector + LiveKit-only RPC routing](../web/daemon-selector-livekit-rpc.md) — the shared daemon list the new selector reuses
- [RPC multi-transport](../coder/rpc-multi-transport.md) — why LiveKit is just another `tddy-rpc` binding
- [LiveKit peer discovery and host selection](livekit-peer-discovery.md) — `forward_to_peer`, routing, trust
