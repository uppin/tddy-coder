# tddy-daemon-rpc architecture

## Overview

Four of the daemon's RPC families are served by handler structs in this crate. Each family's wire
protocol is its own service, served through a `*ServiceImpl<H>` that is generic over its handler;
this crate supplies the `H`.

| Handler | Coordinate | Trait it implements (defined in) | RPCs |
|---|---|---|---|
| `ProjectRpcHandler` | `project.ProjectService` (family D) | `ProjectHandler` (`tddy-projects`) | `ListProjects`, `CreateProject`, `AddProjectToHost`, `ListProjectBranches`, `SetProjectDefaultBranch`, `SetProjectAccounts` |
| `CatalogRpcHandler` | `catalog.CatalogService` (family A) | `CatalogHandler` (this crate, [catalog service](catalog-service.md)) | `ListTools`, `ListAgents`, `ListAgentModels`, `ListSubagents` |
| `ExecToolRpcHandler` | `exec_tools.ExecToolService` (family L) | `ExecToolHandler` (this crate) | `ExecuteTool`, `StreamExecuteTool`, `ListExecTools`, `ListSessionToolCalls` |
| `WorkQueueRpcHandler` | `work_queue.WorkQueueService` (family P) | `WorkQueueHandler` (`tddy-work-queue`) | `AddWorkItem`, `GetPrStatus`, `QueryBranch`, `ResolveWorkItemBase`, `LinkWorkItem`, `RepointWorkItem`, `ReorderWorkItem`, `PullBaseIntoBranch` |

The stack tools, the work-queue family and the schedule watchers run a stack's operations through
the `WorkQueueEngine` port (`tddy-work-queue/api`), which the composition root injects with
`RpcHandlers::attach_work_queue_engine`; this crate does not depend on the implementation. With none
attached a stack operation is refused, naming the missing engine.

The session family (`session.SessionService`), the session-files, session-agents, activity,
terminal and demo-VM families, and the dispatch layer (`daemon_rpc_handler`, `family_proto_bridge`)
are served from `tddy-session-lifecycle`.

## Code navigation

`CodeNavigationServiceImpl` serves `code_navigation.CodeNavigationService` (the code pane's
`CodeSession`, the unary go to definition / references / hover, the header's `WatchCodeIndex`, and the
plan calls). It is not a `from_host` family: it holds an `Arc<dyn ListedWorktrees>` (the daemon's
`WorktreeServiceImpl`), whose `resolve_listed_worktree` authorises every request, an
`Arc<dyn WorktreeFiles>` for the plan file's read, and an optional `Arc<dyn IndexChannelSource>` — the
port through which it reaches the warm code-intelligence index. The daemon implements the port for the
registry that manages the index daemon process, so this crate never names that registry and
`tddy-daemon` keeps only wiring. Without a source every method answers `FailedPrecondition`; there is no
fallback to another language server. The request path and the end-to-end tests are in
[tddy-daemon's code-navigation-service.md](../../tddy-daemon/docs/code-navigation-service.md).

**`IndexChannelSource`**

| Method | Contract |
|---|---|
| `connect()` | a channel to the index daemon, starting it if nothing has yet — the forwarding path, and what refreshes the process's idle timer |
| `connect_if_running()` | a channel only if the index daemon is already running, `None` otherwise; never starts it and does not refresh its idle timer — for a passive watcher |
| `keep_alive()` | counts a long-lived holder of a `connect` channel as use of the running index daemon, so it is not stopped for sitting idle; never starts it |
| `keep_alive_every()` | how often such a holder calls `keep_alive` (the registry answers a third of its idle timeout, clamped to 100 ms–60 s) |

**Unary navigation.** `Definition`, `References` and `Hover` authorise and dial through
`authorise_and_connect`, put the question in the index's terms (`code_navigation/position_query.rs`,
`PositionQuery::{definition, references, hover}`) and pass the index's answer back with its `state`
(`code_navigation/convert.rs`: `web_definition`, `web_references`, `web_hover`, `web_locations`,
`web_progress`, `web_state`). The same query and converters serve the `CodeSession`.

**`WatchCodeIndex(session)`** — the header's passive follow. It authorises through the worktree service's
`resolve_owned_session_dir` — token → OS user → `<sessions base>/sessions/<id>` must exist — before
reading anything, so a foreign session and a missing one answer the same `NotFound`, and a progress
`error` (which can carry paths) is never reachable by another user. It then reads the session's worktree
from its `.session.yaml` (`tddy_changeset_api::api::session_metadata::read_session_metadata_on`; an unreadable record is
`FailedPrecondition`) and follows `code_index.WatchRoot` for it, converting each message, until the
client leaves or the index ends the stream. It never starts a load nor the index daemon: a session whose
record names no worktree yet, a worktree that is not a Rust workspace (`tddy_index_daemon::is_rust_workspace`),
a daemon without an `index_daemon:` section, or an index daemon not already running (`connect_if_running`
answers `None`) ends the stream at once with no message — the web re-watches with backoff. The record is
read directly rather than through `resolve_worktree_root_in_session_dir`, because that helper reports "no
record" and "no worktree recorded yet" as the same `FailedPrecondition`, and here the second is an empty
stream. Streams buffer eight messages (`WATCH_BUFFER`).

### `CodeSession`

`code_session.rs` (with `code_session/ask.rs`, `keep_alive.rs`, `without_an_index.rs`) serves the code
pane's bidirectional `CodeSession`.

- **Open.** The first frame must be `open {session_token, project_id, worktree_path}`, authorised with
  `resolve_listed_worktree`. A query before `open`, a second `open`, or an empty frame ends the stream
  `INVALID_ARGUMENT` (`misplaced_frame`). Opening dials `connect`, calls `code_index.Warm` for the
  worktree — drained through `drain_warm`, a trigger only; a refused warm is logged, since `WatchRoot`
  reports the root `FAILED` with the reason — and then follows `code_index.WatchRoot`, relaying every
  message as a `progress` event for as long as the stream is open. `WatchRoot` ending ends the session
  `UNAVAILABLE`.
- **No index.** A worktree the index does not serve (`without_an_index.rs`) — no `Cargo.toml` at its root,
  and no file an installed extension language with a configured server claims (`has_an_index`, asking
  the `IndexedWorkspaces` port `CodeNavigationServiceImpl::new` takes; `tddy-daemon` hands it `HostIndexedWorkspaces` over
  `tddy_zed_extensions::host_supports`) —
  neither dials the
  index daemon nor warms or follows anything: it sends one `NONE` progress carrying why, and answers every
  query with that `error`.
- **Queries.** Each query is asked of the index on a task of its own (`ask.rs`), so a slow hover never
  delays a probe; every query also calls `keep_alive`. A hover, definition or references the index
  answers `LOADING` is **held**: the session sends `held {request_id}` and asks again once the root
  reports `READY` *after* the query was asked (a progress counter, so a stale `READY` never spins a re-ask
  loop and a `READY` that raced the `LOADING` answer is not missed). A root that reports `FAILED` answers
  every held query with `error: "the code index failed: <reason>"`; a held query stays held through
  `IDLE`. A **probe** never waits: `LOADING` → `UNKNOWN` (no locations, even if the index returned some);
  otherwise `DEFINABLE` with the definition's locations, or `NONE`. A query reusing a `request_id`
  replaces the earlier one; `cancel` drops a query held or in flight, so no answer is sent for it.
- **One loop.** Every event is sent from the one loop that owns the session's state, which reads the pane's
  frames first (`biased`), so a `cancel` sent before the index became ready is applied before the held
  query is released.
- **Keep-alive** (`keep_alive.rs`). An open session is use of both the index-daemon process and its
  root's language server. A heartbeat every `keep_alive_every()` calls `keep_alive` and, when the root is
  `READY` or `LOADING` and no warm of this session is in flight, calls `Warm` again — idempotent, and
  reaching the root's server through `WorkspaceIndex::client_for` is what the index daemon records as the
  root's use. An `IDLE` or `FAILED` root is not warmed by the heartbeat. Should the root be let go anyway —
  it reports `IDLE` after it held a server since the session's last warm (`served_since_warmed`) — the
  session warms it again; an `IDLE` before that starts nothing. A forgotten open tab therefore keeps
  rust-analyzer and the index daemon resident until it closes.

## Restructure plans

`code_navigation/plan.rs` serves the plan half of `CodeNavigationService` (`OpenPlan`, `WatchPlan`,
`RunPlan`). Every call authorises and dials through the same `authorise_and_connect` the navigation calls
use, so a plan file is reachable only where the worktree service would let it be read, and the same
`FailedPrecondition` / `Unavailable` answers apply without an `index_daemon:` section or a reachable
index.

The index daemon answers less than the dialog lists: `LoadPlans` carries an operation count and the stale
list, `PlanStatus` journal counts. So the rows come from the plan file:

| Step | What it does |
|---|---|
| `read_plan_rows` | reads the file through `WorktreeFiles::read_utf8` (the listed-file gate and size cap of `WorktreeService`; a truncated read is refused), parses it with `tddy-code-restructuring`'s `Plan::parse`, assigns the ids the store assigns (`op-<n>`), and keeps each operation's id, kind, anchor item and file, and group |
| `open_snapshot` | `LoadPlans` for the worktree, then `current_snapshot` |
| `current_snapshot` | `PlanStatus`, then `snapshot_of` |
| `snapshot_of` | lays the journal counts over the rows in plan order — completed `APPLIED`, then in flight, then `FAILED`, the rest `PENDING` — and sets each row's `stale_reason` from the store's stale list by op id. Exact for a plan run from its start; approximate for one whose journal does not describe a prefix of the plan |

The plan file is read once per call, and its rows are reused by the watch and run loops. `WatchPlan`
sends the opening snapshot, then `follow` polls `current_snapshot` every second (the store has no change
feed) and sends a snapshot only when it differs from the last; a store failure is the stream's last item.
Streams buffer eight messages (`WATCH_BUFFER`).

`RunPlan` calls `code_index.Apply` with `dry_run`, `resume`, `from` and `stop_after` all unset, so a run
is always the whole plan. `relay_run` maps the index's events: an applied operation, a note and the
outcome carry over; indexing progress and findings are dropped. The outcome and a failure are terminal.
A transactional group that does not compile reaches this service only as a `FailedPrecondition` whose
message begins ``group `<name>` does not compile``; `run_failure` reads the group name from that wording
and lists the ids of every row in that group as `rolled_back`, since the group is restored together. Any
other stream error is a `failure` with no group.

## Loading the code index

A session start loads no code index. The index loads on first use: the code pane's `CodeSession` calls
`code_index.Warm` when it opens (drained through `drain_warm`, a trigger only), a navigation request
reaches the index through `connect_index`, and an agent's code tool reaches it through the executor.
What the index is doing is kept per worktree root in the index daemon, which `WatchCodeIndex` and
`CodeSession` follow through `WatchRoot`, whoever started the load; nothing is recorded here. "Ready" is
the index daemon's `Warm` `ready`, which waits for the graph. Without an `index_daemon:` section nothing
loads.

## Worktree operations

The handlers name no implementation of the worktree operations: they ask the ports of
`tddy-worktree-service`'s api that the host was given. `HostWorktrees` (listing, clean, removal,
diff, sync state, the remote's key, free space, file reads) and `SessionGitOpRunner` (commit, push,
rebase and the other git operations on a session's worktree) come from `DaemonSessionHost`; code
navigation takes `ListedWorktrees` and `WorktreeFiles` in its constructor. A host given none refuses
the work that needs them, by name: a removal, a clean or a push is never skipped, and free disk space
that cannot be measured is a refusal. `work_queue/base_sync_cache.rs` memoises the base comparison of
`QueryBranch`.

## Why a crate above the lifecycle crate

Each handler's body needs session-host state *and* crates that sit between the lifecycle crate and
the family's domain crate. Moving a handler into its domain crate closes a dependency cycle:

| Handler | Domain crate | Cycle it would close |
|---|---|---|
| `CatalogHandler` | `tddy-discovery` | `tddy-daemon-kernel → tddy-discovery`; the body needs `DaemonConfig` |
| `ExecToolHandler` | `tddy-tool-engine` | `tddy-daemon-sandbox → tddy-tool-engine`; the body needs `WorkspaceSandboxRegistry` |
| `ProjectHandler` | `tddy-projects` | `tddy-daemon-livekit → tddy-worktree-service → tddy-projects`; the body needs two LiveKit forwarders |

A crate that depends on `tddy-session-lifecycle` can depend on all of those, so it has none of these
cycles.

**The edge is one-way.** `tddy-session-lifecycle` has no dependency on this crate of any kind —
not normal, not dev. A dev-dependency would build a second copy of the lifecycle crate into its
tests, and the two copies' types would not unify. Session code reaches these families only through
the `DaemonRpcFamilies` port (below).

## The handlers

Each handler is built by `XRpcHandler::from_host(&DaemonSessionHost)` and holds only the fields its
family reads. Shared state is held as **clones of the host's `Arc`s**, or of the lifecycle crate's
shared components built on them, so a handler reads and writes the very idle tracker, task registry,
workspace jails, hosted clones, peer roster and token store the host does. **No handler holds a
`DaemonSessionHost`**, directly or behind an `Arc`.

| Handler | Fields | Budget |
|---|---|---:|
| `ProjectRpcHandler` | `config`, `user_resolver`, `tddy_data_dir`, `eligible_daemon_source`, `spawn_client`, `common_room_livekit_room` | 6 |
| `CatalogRpcHandler` | `config`, `user_resolver`, `tddy_data_dir`, `model_registry`, `rpc_activity` | 5 |
| `ExecToolRpcHandler` | `config`, `user_resolver`, `tddy_data_dir`, `peer_routing`, `rpc_activity`, `local_exec_tools`, `approval_routes` | 10 |
| `WorkQueueRpcHandler` | `config`, `user_resolver`, `tddy_data_dir`, `credential_vaults`, `rpc_activity`, `peer_routing` | 7 |

The budget is each family's measured transitive field set on the host, as an upper bound; a shared
component that bundles several host fields counts as one. `DaemonConfig` is never mutated once the
host is built, so a handler's clone of it cannot diverge.

The shared components (`RpcActivity`, `PeerRouting`, `LocalExecTools`) and the caller-identity,
tool-path and agent-definition free functions the handlers call are defined in
`tddy-session-lifecycle`; see its [session-service.md](../../tddy-session-lifecycle/docs/session-service.md#rpc-families-served-above-this-crate).

### Which git the handlers run

The crate never resolves git itself. Its handlers hold the contract's `GitResolver`
(`tddy-git-exec-contract`) and call it where a git program is needed, so a selection that names no git
is refused at that step, not when the daemon starts. `ProjectRpcHandler`, `WorkQueueRpcHandler` and
`ExecToolRpcHandler` take theirs from `DaemonSessionHost::git()` in `from_host`; the project-home tools
read the one in `LaunchSessions`; `CodeNavigationServiceImpl::new` is given one by the daemon. The
values the work-queue and stack tools build (`GitEnv`, `GitEnvSource`, `GithubSource`, `ScheduleCtx`)
carry it on.

### The ports the handlers take from the host

`from_host` takes `SessionWorktreeGit` (base comparison, chain base, worktree restore), `SessionNames`, the `LspExecutorLookup` and
`SessionRecords` (branch ownership and a row's work-queue JSON) from `DaemonSessionHost`, and reads coding agents through the
`CodingAgents` port; `ListAgents` reads the tool files afresh with `HostCodingAgents::listed_from`.

### `QueryBranch` and the blocking pool

The work-queue view polls `QueryBranch` once per rendered row every few seconds, and four of its
legs are blocking work — the session scan and three git reads (worktree, remote ref, base
comparison). They run in **`QueryBranchLanes`** (`work_queue/blocking_lane.rs`), never straight on
the blocking pool:

- **Coalescing** — a request for a key already in flight (the leg plus its repository, branch and
  base) waits for that job's answer instead of starting another.
- **Bounding** — the four lanes share `QUERY_BRANCH_PERMITS` (4). A permit is held until the job
  itself finishes, not until its caller times out, so a slow git cannot pile up jobs nobody waits
  for. A full lane refuses a new key at once with `Unavailable`.

The worktree, remote and base-sync legs degrade on a refusal or timeout like on any other failure;
a refused session scan fails that one poll, and the next poll retries. Without the lanes a slow git
filled the pool with abandoned `QueryBranch` jobs, and every other RPC that needs the pool —
`ListSessions` among them — timed out behind them.

### Unavailable warnings are de-duplicated

A branch the PR leg cannot look up logs one `log::warn!` line — not one per poll. The work-queue
view polls `QueryBranch` every few seconds per rendered branch, so an unavailable lookup repeated
the same line ~2,200 times an hour (an 81 MB daemon log overnight, investigation #1061).
`pr_status_unavailable` asks **`WarnGate`** (`work_queue/warn_gate.rs`) before logging: a branch's
reason is logged the first time it appears, stays quiet while the same reason repeats, warns again
when the reason changes, and a lookup that **succeeds** clears the branch's key so its next failure
warns again. The gate is process-wide (`WarnGate::shared()`), because a branch is polled by one
`QueryBranch` route whichever handler instance answers it, so the de-duplication must outlive any
single handler's lifetime. The RPC answer itself is unchanged — `unavailable` with the reason still
reaches the row every poll; only the log line is gated.

### `RepointWorkItem` and the GitHub token

`RepointWorkItem` resolves the project's account itself, not through a login-keyed credential: the
orchestrator's project is read from its `.session.yaml`, its `accounts` from the project row, and
`project_github_token(vaults, user_resolver, caller's token, accounts)` runs one token-only
resolution over the caller's own vault
([resolution](../../tddy-accounts/docs/github-identity-resolution.md)): a repoint files a PR change
and authors nothing, so it never needs — and never derives — a commit identity. Only a node that
**owns a branch** needs GitHub (it has a PR to re-target); a plan-only repoint reaches no GitHub call, so it is
never refused and never opens the vault (`guards::token_for_repoint`). A refusal is
`FAILED_PRECONDITION` carrying the resolver's words, returned **before** the plan is rewritten, so a
refused repoint changes nothing.

`RepointWorkItem` of a **Local gh** session (its recorded `github-source.yaml`, else the project row's
`local_gh`) has no vault to open: the repoint closure calls
`local_gh_github_token(&GithubCli, os_user, git_url)`, asking the host's `gh` as the session's OS user,
with the same refusal-before-rewrite behaviour. `SetProjectAccounts` maps `local_gh` both ways and
returns the storage refusal of a GitHub assignment together with it as `InvalidArgument`
(`entries::project_entry_from` maps it onto `ProjectEntry`); there is no separate toggle RPC.
`GetHostTooling` passes `github_hostname` to the probe.

### Caller confirmation (`exec_tool/home_caller_confirmation.rs`)

A project-home tool call forwarded from a daemon holding the caller is served only after the owner
confirms the caller. `confirm_home_caller(asker, session_id, forwarded_by, peers, within)` does
the asking through the `SessionsAsker` trait (`list_sessions(peer)`); the production asker in
`project_home_remote.rs` (`confirm_caller_at_owner`) is `PeerRouting::rpc_served_by_peer` with a
`ListSessionsRequest` carrying the caller's token. The forwarding daemon — `forwarding_daemon` strips the
reserved `daemon-` prefix from the request's sender identity, a hint only — is asked first and alone;
when it does not confirm, every other peer is asked at once (a `JoinSet`), and the first row that names
the session **and** whose `daemon_instance_id` is the peer that reported it wins. Everything runs under
one `timeout_at(start + confirmation_deadline(peer_forward_timeout))`, half the forward timeout and at
least 1 s; the refusal is `PERMISSION_DENIED` naming the session, and — when any peer stayed silent — the seconds and
the peers that never answered, which `confirm_caller_at_owner` prefixes with `tool X is refused:` (an asker task that panics counts as not answering). `ports.rs` reads the hint in
both ExecuteTool handlers before `into_inner()` drops the metadata. Pinned by the module's `tests.rs`
(paused tokio time, an in-memory asker).

### Item state for a queue on another daemon (`exec_tool/queue_sync.rs`)

A session's item state for a queue another daemon holds travels as an `ExecuteTool` call under the internal
name `tddy.queue.ApplyItemSignals` (`APPLY_ITEM_SIGNALS`, [queue-sync wire](../../tddy-changeset/docs/architecture.md)),
forwarded through `PeerRouting::rpc_served_by_peer` like a relay call. It is neither the notification relay
nor a hook-log follower: the host's answer is the acknowledgement, and an error keeps the batch in the
sender's outbox ([tddy-work-queue](../../tddy-work-queue/docs/architecture.md)).

- **Sending.** `PeerQueueRoutes` is the daemon's `QueueHostRoutes`: the route for an OS user maps it to its
  GitHub login, resolves the recorded host id to the id the host answers under now, encodes the batch
  (`RemoteItemSignals::to_call`, `encode_call`) and calls `RelayCredentials::call` with a relay token minted
  for that login. The answer is decoded (`decode_ack`); a failure of either becomes a `RouteError`.
- **Receiving.** `serve_relay_call` hands the name to `serve_item_signals` after the checks every internal
  name passes — the call arrived over the common room from a peer, is addressed at this host and names no
  session. The body's login must match a relay token this fleet minted (`refuse_a_call_without_a_relay_token`),
  the login maps to an OS user (`relayed_user`), and the batch is applied through the
  `RemoteSignalsApplier` the daemon attached (`attach_remote_signals`). `NoQueue` answers `not_found`,
  `Refused` `failed_precondition`, a store error `internal`.
- **Never a tool.** `is_peer_only_tool` is true for the relay's names and this one: `answer_execute_tool`
  routes them to `serve_relay_call`, and `StreamExecuteTool` refuses them.

### The watch waker (`exec_tool/watch_wake.rs`)

`ExecToolRpcHandler::start_watch_waker` spawns `run_watch_waker`, which wakes this host's idle
orchestrators with what their `wake_when_idle` watches matched
([project concept § Watching sessions](../../../docs/ft/daemon/project-concept.md#watching-sessions)).
One loop owns the schedule — an `OwnerWake` per orchestrator: `fire_at` (the armed settle, or the
gap's end), `last_wake`, `in_flight` and `due_after_flight` — and selects over three things: a cue
from the bus's `WakeTrigger` (arming a settle for every concerned owner), a finished wake, and the
earliest `fire_at`.

**Each wake runs as a task of its own.** A due owner whose last wake is not in flight, and whose gap
has passed, is marked `in_flight` and handed to `tokio::spawn`ed `try_wake`, which reports back
`(owner, woke)` on an unbounded channel. A wake pastes through `paste_and_submit_to`, so it waits for
the orchestrator's echo — up to 5 s for one that never echoes — and running it in the loop would
delay every other orchestrator's wake and every cue by that much. An owner coming due while its wake
is in flight is marked `due_after_flight` and re-armed for the moment that wake ends; the gap check
then still applies, measured from `last_wake`, which only a wake that pasted sets. `try_wake` hands
the paste to `SessionWatches::deliver_wake`, which holds no project lock across it
([session-notifications.md § Session watches](../../tddy-session-activity/docs/session-notifications.md#session-watches-session_watches)).

Pinned by `tests/project_home_watch_wake_acceptance.rs`, including
`an_orchestrator_that_never_echoes_does_not_hold_up_anothers_wake`.

### Module layout

| Module | Holds |
|---|---|
| `project` | the struct; `ports.rs` (`ProjectHandler`), `coordinate_handlers.rs` (the RPC bodies), `add_to_host.rs` (the `add_project_to_host` handler, moved out of `coordinate_handlers.rs` in `#orchestrators` 12/12), `coordinate_route.rs` (`coordinate_route`: local or forwarded to the named peer — the one routing rule every per-host setter uses), `entries.rs` (project row → `ProjectEntry`, including the recorded main as `home_session_id`, `merge_listed_projects_with_peers`, default-remote resolution), `clone_destination.rs` (where a clone under the caller's home lands), `fan_out.rs` (`fan_out_to_peers`: a logical-project write forwarded `local_only` to every eligible peer at once over the common room, `not_found` skipped, every other failure an `UnconfirmedHost`), `update.rs` (`UpdateProject`), `soft_delete.rs` (`DeleteProject` — a `preflight_only` round, then one tombstone stamped here — and `RestoreProject`, plus `restore_everywhere` and `ProjectCaller`), `project_sessions.rs` (the project's running sessions that block a delete, and SIGTERM to its project-home sessions through `signal_session_dir`), `lifecycle_listing.rs` (the `ListProjects` reconciliation: newest delete or restore event per project, this host's row healed, deleted projects hidden unless `include_deleted`), `recreate.rs` (`CreateProject` and `AddProjectToHost` meeting a deleted project restore it) |
| `catalog` | the struct; `ports.rs` (`CatalogHandler`), `agent_models.rs` (the `tddy-tools list-models` probe — `--binary-path` when the host resolved the agent's binary, always `--tools-dir <tddyhome>/tools` so the listing is the host registry's — its parse and the short-lived cache in front of it), `subagent_row.rs` (resolved agent def → `ListSubagents` row), `agent_rows.rs` (`listed_agents`, `pub(super)`: the `ListAgents` rows — allowlist, model-registry assistants, harness profiles; each `AgentInfo.session_type` is the one its spec declares (`CodingAgentRegistry::session_type_of`) when that is an `agent_cli` launch — and `ListAgentsResponse.session_types`, a `SessionTypeInfo { session_type, label, launch }` per session type the host's tool files declare (`session_type_infos`; `launch` is `agent_cli` or `tddy_coder`; `workspace` is never among them)) |
| `exec_tool` | the struct; `ports.rs` (`ExecToolHandler`), `agent_token_renewal.rs` (the reserved `tddy.token.RenewAgentSession` call — not a tool, no listing offers it — answered in `ports.rs` before anything routes it, so it is never forwarded to a peer: a call that arrived over LiveKit or names another daemon is `PERMISSION_DENIED`, and otherwise `SessionTokens::renew_agent` re-mints the agent's own token for a full `AGENT_TOKEN_TTL`; an expired token is never revived), `path_guard.rs` (the traversal check every path-bearing tool's arguments pass before any I/O), `role_guard.rs` (`reject_refused_local_exec_tool`: that traversal check plus the project-home read-only rule — a session whose metadata says `session_role: project-home` may run only `tddy_tool_engine::read_only::is_project_home_allowed_tool` tools, `PERMISSION_DENIED` otherwise, and unreadable metadata is refused — applied to every call run from this daemon's own sessions base), `project_home.rs` (`run_locally`, the one place the handlers reach the local runner: the four project-home tools are answered here instead — `PERMISSION_DENIED` unless the caller's own record carries the `project-home` role, or it is a conversation spawner (`tddy_agent_launch::conversation_spawn::session_tool_role`) calling one of the four start tools — over `DaemonProjectHome`, the `ProjectHomePort` that lists and starts through the host's own `list_sessions_at_session_coordinate` / `start_session_at_session_coordinate` as the caller's token — `StartSession`'s arguments become the `StartSessionRequest` (`StartSessionArgs::into_request`) carrying the home session and this daemon as its orchestrator, which the daemon creating the session records; the start and its cancel run through `tddy_agent_launch`'s `LaunchSessions::begin_recorded_start` / `cancel_recorded_start`, shared with the conversation-spawn handler — and records the call; and `offered_catalog`, the `ListExecTools` answer — the set a named session is offered by its recorded role (`session_offered_catalog_for`; a conversation spawner gets the daemon-wide catalog plus the four start tools; a project-home session's `StartSession` schema offering this daemon's eligible hosts and recipes, from `start_choices`), or the daemon-wide catalog with no session), widened after `with_work_and_group_session_tools_offered_to` with the app-debug defs (`app_debug_tool_defs()`) when the attached `AppDebugTools` offer the session the tools — the widening is the one place the family joins the offered set, so `list_exec_tools` itself carries no branch for it), `project_home_start_options.rs` (`describe_start_options`, `DescribeSessionStartOptions` answered on this host: each list from the in-process catalogue, project and host-service handlers `ProjectHomeHost` holds, the provider accounts from the late-bound `ProviderAccountsPort`, and the two stack pickers from the host's `ListSessions` through `tddy_tool_engine::start_options`'s filters; a list a source could not answer is empty with its `*_unavailable` reason), `project_home.rs`'s submodules (`#home-inbox` 11/11): `daemon_home.rs` (`DaemonProjectHome` — the
per-caller port struct, its impl and `registered_project` — moved out of `project_home.rs` by the
`#bounds` sweep), `caller.rs` (`project_home_caller` — the role, read once from the caller's own record and returned with the `HomeCaller` — `refuse_a_spawner_outside_its_own_sessions`, which serves a conversation spawner's `ReadSessionActivity` only for a target whose changeset names it as `orchestrator_session_id`, refusing a missing, unreadable or other target as `PERMISSION_DENIED`, and `record_call`), `listing.rs` (`SessionRow`, `session_rows`), `port.rs` (the whole `impl ProjectHomePort for DaemonProjectHome`; `list_project_sessions` adds each row's `delivery_route`, `#orchestra` 7/9, from `tddy_tool_engine::delivery_route::delivery_route_for` over the row's agent spec, `native_peer_name_of` and whether it runs on a target), `terminal.rs` (the `ProjectHomeTerminalPort` impl: the daemon's terminal store, `main`, the capture's `text_grid`; `release_terminal`, `#orchestra` 7/9, forgets the caller's remembered token and gives the lease back through `TerminalControl::release` when it is still current — the tokens live in `home_terminal_leases.rs`'s `HomeTerminalLeases`, which follows the host's agent ends and drops every claim on a session that ended), `turn.rs` (the `ProjectHomeTurnPort` impl, `#orchestrators` 4/11: the target's agent from its recorded session type through `CodingAgentRegistry::for_session_type`, its `turn_input`, the refusals — no slot, stopped, a `pending-question.json` — and the paste plus submit key typed into the main terminal by `paste_and_submit_to` — `encode_typing`, then `tddy_tool_engine::terminal_keys::type_into` over `LiveTerminal` (the session's `TerminalSession`: its output offset is the capture's `end_offset`, each write a `send_input(…, 0)`), so the submit key is written once the agent echoed the paste, or after 5 s with no echo — never touching the lease, and answering whether the echo was seen (`TurnDelivery::TerminalPaste { echo_seen }`, `ResumeOutcome::Resumed { message }`); `resume_session` calls `LaunchSessions::resume_session_at_session_coordinate` then polls the main terminal until it draws before pasting; `acp_prompt` is refused, `TODO(acp-turn-input)`), `notify.rs` (`impl ProjectHomeNotifyPort`: `NotifyOperator` published through the host's `PeerRoutedActivity` — `ProjectHomeHost.activity` — as `ReportOperatorNotification` in process, with the calling session's `.session.yaml` `hook_token`; a session that is not claude-cli / cursor-cli or records no token is refused before the activity service is asked) and `answer.rs` (the answer port impl); `project_home_session_follow.rs` (`ReadSessionActivity` / `ReadSessionTranscript` read on this host for `DaemonProjectHome`: the target session's whole `agent-activity.jsonl` and `pending-question.json`, the transcript frames `GetAcpReplayPage` pages as `TranscriptItem`s by position, and one tool call's bodies, through `tddy_service::acp_replay`; `DaemonProjectHome::terminate_session` sends SIGTERM through `tddy_agent_launch::svc_signal_delete_session::signal_session_dir`, the body `SignalSession` runs, on the sessions directory the port resolved the target from), `project_home_remote.rs` (a project-home session's reach across hosts, over `PeerRouting::rpc_served_by_peer`: `served_on_target_host` re-issues a target tool call naming another host's `daemon_instance_id` to that host; `PeerSessionLists` fans `ListProjectSessions` out to every other eligible host and names the ones that do not answer; `serve_project_home_for_caller_held_elsewhere` serves a call whose calling session this daemon does not hold only after the owning daemon's `ListSessions` reports it with the `project-home` role, for this host only — no further fan-out or forward — and is tried in both `ExecuteTool` and `StreamExecuteTool` before worktree resolution), `orchestrator_reach.rs` (an orchestrator's `Read`/`Grep`/`Glob` answered from its `ReadReach`, built per call by `orchestrator_read_reach`; and, `#orchestra` 6/9, `run_granted_write` / `granted_write`: its own `Write`, `StrReplace` or `Delete` of an absolute path inside one of its write grants runs confined to that grant — the one write `role_guard.rs` admits for an orchestrator role), `path_access.rs` (`RequestPathAccess` on this host, `#orchestra` 6/9: `DaemonPathAccess` answers the paths already in the caller's reach — or, for `write`, inside a write grant — at once, records the rest in the host's `PathAccessRequests`, announces them as a `path_access` pending-question notification and waits; a dropped call withdraws its request), `app_debug.rs` (the `AppDebug*` tools served through the exec-tool handler: `run_app_debug_tool` decides through the attached `AppDebugTools` once, ahead of the port, so the refusal reaches the caller as the RPC's own status with the class the gate gave it — `permission_denied` for a session the operator did not grant, `failed_precondition` for the tools being off or a call addressed at a peer — and the admitted call is then answered through the `AppDebugPort` (`ServedAppDebug`), which never re-decides and records the outcome under the admission's own audit id; `refuse_a_peer_addressed_app_debug_call` refuses an app-debug call addressed at another daemon **before any peer forward** — the gate decides, so the call is audited and the refusal carries the gate's class, and even a call the gate admitted is refused here rather than sent on, because this handler never forwards one; run from `stream_execute_tool` as well as `execute_tool`, so a streamed call addressed at a peer is refused the same way; `attached_app_debug` reads the set-once cell `RpcHandlers::attach_app_debug` fills, and a composition root that attached none offers nothing and serves nothing — there is no bare gate to fall back to, because one built here would decide over a different switch, grant store and audit trail than the settings service and `AppDebugService` share; n2 (`logs`) extends the arm: the three log tools carry their `window_id` argument into the gate's call (condition 6 weighs it), a malformed call — unparsable JSON, a missing or empty `window_id`, a `SetLogLevel` with neither a string `mask` nor `reset: true`, or a mask naming a namespace outside `tddy:*` — is refused `invalid_argument` ahead of the port, the last two audited as the refusals they are, and the admitted call is answered through the port's dispatch, which sends the log question through the port's `ask` (`tddy-app-debug`'s request pump) and turns the page's answer into the tool's JSON result, the pump's own refusals returned bare because the pump audited them), `result_frames.rs` (`StreamExecuteTool` framing, `EXEC_TOOL_FRAME_BYTES`) |
| `work_queue` | the struct; `ports.rs` (`WorkQueueHandler`: it only delegates — the long bodies are inherent `*_rpc` methods of `WorkQueueRpcHandler` in `branch_reads.rs` (`query_branch`, `get_pr_status`, `resolve_work_item_base`), `item_writes.rs` (`add_work_item`, `link_work_item`), `repoint_rpc.rs` and `pull_base_rpc.rs`, because a trait impl cannot be split across files), `guards.rs` (`token_for_repoint`, `validate_repoint_target` — the refusals a mutation runs before it touches an orchestrator's plan; the recipe guard that stood here was deleted in `#orchestrators` 12/12), `project_stacks.rs` (`require_a_stack` — a `session_id`-addressed mutation refuses a session that owns no work queue, with `NO_WORK_QUEUE_HINT`), `work_queue_queries.rs` (the by-address RPCs; no RPC creates a queue), `pr_status.rs` (the PR leg of a branch resolution, read with the calling operator's GitHub credential; its *unavailable* answer warns through the gate below), `warn_gate.rs` (`WarnGate` — see [Unavailable warnings are de-duplicated](#unavailable-warnings-are-de-duplicated)), `branch_legs.rs` (the base-sync and worktree legs `QueryBranch` / `PullBaseIntoBranch` report), `blocking_lane.rs` (`BlockingLane`, `QueryBranchLanes` — see [`QueryBranch` and the blocking pool](#querybranch-and-the-blocking-pool)), `queue_watch.rs` (`WatchWorkQueue`: a snapshot, then one per new revision; `not_found` when the queue goes; a peer's address is `failed_precondition`, never forwarded), `queue_changes.rs` (`QueueChanges`: a `notify` watch on the queue record's directory — every writer in any process ends in an atomic rename of that file — which `WatchWorkQueue` and `StreamWorkQueueStatus` wake on), `status_stream.rs` (`StreamWorkQueueStatus`, woken by the GitHub inbox and by `QueueChanges`) |
| `families` | `RpcHandlers` and its `DaemonRpcFamilies` implementation |
| `test_util` | the test fixture (below); its `impl WorkQueueService for TestDaemon` forwarders live in `test_util/work_queue_service.rs` |

The crate root also holds the exec family's service adapter, `exec_tool_service.rs`
(`ExecToolHandler`, `ExecToolServiceImpl`) and `exec_tool_entry.rs` (`build_exec_tool_entry`). The
handlers do not name the tool engine: they run a main's tools, build an orchestrator's reach and type
into a terminal through the ports of `SessionTools` (`tddy-tool-engine/api`), which the host is given;
a host with none refuses those by name.

Behaviour at the wire is the lifecycle host's contract: `ExecuteTool` routes to the owning peer
before it authenticates; each family's `RpcActivity` record counts are Catalog 1, ExecTool 3,
PrStack 2, Project 0 per call path; error codes, messages, timeouts and forwarding names are those
the product docs specify.

## `RpcHandlers`

`RpcHandlers` bundles the four handlers, each behind an `Arc`. `Clone` shares them: a clone serves
the same handlers as the original.

| Method | Returns |
|---|---|
| `from_host(&host)` | every handler, built from `host`'s state |
| `install(host) -> (host, handlers)` | `from_host`, then `host.with_rpc_families(Arc::new(handlers.clone()))`; returns both, so the composition root serves the same handlers on its own transports |
| `project_service()` · `catalog_service()` · `exec_tool_service()` · `work_queue_service()` | `ProjectServiceImpl<ProjectRpcHandler>`, `CatalogServiceImpl<CatalogRpcHandler>`, `ExecToolServiceImpl<ExecToolRpcHandler>`, `WorkQueueServiceImpl<WorkQueueRpcHandler>` |
| `attach_provider_accounts(port)` | stores the host's `ProviderAccountsPort` (`ListProviderRoutes` / `ListProviderAccountModels` by the caller's token) in a set-once cell shared with `ExecToolRpcHandler`; `families.rs` implements the port for `tddy_accounts::AccountsServiceImpl` itself (its own `ListProviderRoutes` / `ListProviderAccountModels`, called in process), and the composition root attaches, on a host with credential vaults, the very instance the accounts RPC serves (`tddy-daemon` `runtime/mount_accounts.rs`). A second attach keeps the first (logged). Unattached, `DescribeSessionStartOptions` answers provider routes and account models as unavailable, naming why |
| `attach_app_debug(tools)` | takes the app debug tools as the `AppDebugTools` port of `tddy-app-debug/api`, which is all this crate names of `tddy-app-debug`. The composition root passes its one `AppDebug` instance — the switch, the grants, the attached windows and the audit trail, the same instance the settings service and `AppDebugService` share (`tddy-daemon` `runtime/mount_app_debug.rs`) — and it is kept in the set-once cell `ExecToolRpcHandler` reads in `offered_catalog` and its app-debug arm (`exec_tool/app_debug.rs`). A second attach keeps the first. Unattached, no session is offered an app-debug tool and every app-debug call is refused naming the missing wiring |
| app-debug arm, eval (`exec_tool/app_debug_eval.rs`) | the `AppDebugEval` serving (`#app-debug` n3). The call names its window into the gate like the log tools do, and a missing or non-string `script` is `invalid_argument` ahead of serving, audited `refused`, like a `SetLogLevel` without a mask. The admitted eval is served on the handler, **not** through the port: its approval phase refuses with a class — `permission_denied` for a denial, `unavailable` for an unanswered prompt — and the exec-tool surface returns that class as the RPC's own status, the way the gate's refusals already do; the port's bare-reason error cannot carry it. `run_the_eval` hands the call to the port's `run_eval` with the session's display name (the session id when the port has none), answers a settled value as the tool's JSON result, and a script that threw or rejected as the tool's error — an eval outcome, not a refusal. A log question answered with an eval answer is refused and audited, never misread |
| app-debug arm, inspect (`exec_tool/app_debug_inspect.rs`) | the `AppDebugReadState` and `AppDebugQueryDom` serving (`#app-debug` n4). The two tools carry their `window_id` into the gate's call like the log tools do, and their `WindowRequest` bodies are built here — `ReadState { name }` (an empty name lists the readers) and `QueryDom { selector, root, limit, styles }` — with the argument types the tool schemas declare enforced rather than coerced. `app_debug.rs`'s dispatch sends the request through the request pump and maps the three inspect answers (`StateReaders`, `StateValue`, `DomMatches`) to the tool's JSON result, audited `completed` under the admission's own audit id; an answer of the wrong kind — a log answer to an inspect tool, an inspect answer to a log tool, an eval answer to either — is refused and audited, never misread, and the pump's own refusals pass through bare because the pump audited them |
| `start_armed_schedule_watchers()` | spawns `WorkQueueRpcHandler::reattach_armed_schedules` (`#workqueue` 14/14): at startup, a watcher (`work_queue/schedule_watch.rs`) on every queue that still has armed schedules, acting as the GitHub user `users[]` maps the arming OS user to; a watcher signs a fresh short-lived token for that user at every use (`Armer::Signed`, through `DaemonSessionHost::session_token_signer`). The composition root calls it once after mounting |
| `entries()` | the four families' `ServiceEntry`s, built with `build_catalog_entry`, `build_exec_tool_entry`, `build_project_entry` and `build_pr_stack_entry` |

**Install order is the contract.** Every handler clones the host's `Arc`s when it is built, so
`RpcHandlers::install` runs **after the host's last `with_*`**: a `with_*` applied later would
replace a value the handlers still hold, splitting the host from its handlers. The lifecycle crate
guards this with a `debug_assert` in the setters that feed handler state (`with_model_registry`,
`with_credential_vaults`, `with_idle_tracker`, `with_eligible_daemon_source`). The host keeps a
clone of the bundle, which holds handlers and never the host, so there is no `Arc` cycle.

### The `DaemonRpcFamilies` implementation

`impl DaemonRpcFamilies for RpcHandlers`:

- `work_queue_handler()` returns the bundle's `WorkQueueRpcHandler` as `Arc<dyn WorkQueueHandler>`. Session
  start's peer-owned stack-base resolution and named-node link go through it, so they take the same
  path — peer routing and refusals included — as a client's `ResolveWorkItemBase` / `LinkWorkItem`.
- `service_entries()` returns `entries()`, which a session room's roster serves beside the families
  the lifecycle crate serves itself.
- `attach_session_start(launch)` stores the host's launch snapshot in a set-once cell
  (`Arc<OnceLock<LaunchSessions>>`) shared with `ExecToolRpcHandler`, which is how a project-home
  `StartSession` / `ListProjectSessions` reaches the host's full start and list paths. A second
  attach keeps the first (logged). A handler built with `RpcHandlers::from_host` but never installed
  refuses those tools with `FAILED_PRECONDITION` naming the missing attach.

## The composition root

`tddy-daemon`'s `runtime::build` builds the host with every `with_*`, calls
`RpcHandlers::install(host)`, and takes the four local-socket services and the four transport
entries from the returned handlers. Its `BinaryLocalSocketServices` names the four handler types.
See [daemon-endpoint.md](../../tddy-daemon/docs/daemon-endpoint.md).

## Tests

**`test_util`** wraps `tddy_session_lifecycle::test_util`:

- `TestDaemon` — a lifecycle `TestDaemon` with this crate's `RpcHandlers` installed as its
  `DaemonRpcFamilies` (what `runtime::build` assembles), answering the four families through those
  same handlers. `from_host(host)` installs the handlers on a host that already carries every
  `with_*` the suite wants; `serving(lifecycle_test_daemon)` serves them for a host already behind
  its `Arc` (one a suite installed itself and also serves over LiveKit), built from that same host
  so every `Arc` is shared. `handlers()` exposes the bundle; `with_roster_keepalive_interval` and
  `with_workspace_sandbox_provisioner` forward to the lifecycle fixture.
- `test_service(fs, sessions_base, assembly)` — the default fixture: the lifecycle `test_host` with
  the handlers installed and the sandbox RPC bridge set up. The host has no exec tools.
- `test_service_with_tools(fs, sessions_base, assembly, tools)` — the same, over a host that runs its
  sessions' tools with `tools`.

Neither `test_util` nor `tests/support` installs the tool engine on its own. A suite that needs it
passes `tddy_tool_engine::session_tools()` to its host; the support's hosts install it when the
`real-tools` feature is on, which only the tests-only parts `whole/tool-tests`, `whole/wiring-tests`
and `whole/worktree-tests` turn on. The suites of this package that run real exec tools are in
`whole/tool-tests`.

`pub mod test_util` is compiled unconditionally.

**Suites.** `tests/` holds 35 integration suites: the four families' behaviour suites — the project,
catalogue, session-agent roster, exec-tool (workspace jail, seatbelt, hosted clone, session room,
tool-call log) and PR-stack (planned-PR mutation, query-branch, repoint, cross-host stack parent,
link-stack-node) suites — plus two that pin the crate itself:

| Suite | Asserts |
|---|---|
| `rpc_handlers_acceptance.rs` | each handler, built by `from_host` and served through its own `*ServiceImpl`, answers its family (happy path and refusals); a `CatalogRpcHandler` records activity on the host's own idle tracker |
| `rpc_handlers_shape.rs` | no `impl` of the five family traits for `DaemonSessionHost` and the implementation files absent from the lifecycle crate; no handler holds the host; each handler within its field budget; `WorkQueueHandler` defined in `tddy-work-queue`'s interface, not in the lifecycle crate, and `WorkQueueServiceImpl` declared only here; `tddy-work-queue` depends on neither the lifecycle crate nor the recipes; the lifecycle crate has no edge to this one; `runtime.rs` names the four handler types; the lifecycle crate at least 2,000 production lines under its 22,067 baseline; every crate receiving code (`tddy-daemon-rpc`, `tddy-work-queue`, `tddy-daemon`) at or under 10,000 production lines |

The shape suite's production-line measure is the lines of each `src/` file before the first
`#[cfg(test)]` that opens a `mod`, with `*_tests.rs`, `tests.rs` and `test_util.rs` excluded. The
manifest and source readers fail loudly, naming the path, rather than passing on an unreadable file.

Unit tests beside the code: `catalog/agent_models/{parse,probe}_tests.rs` and
`work_queue/add_work_item_unit_tests.rs`.

`session_room_exec_tool_acceptance` drives a real LiveKit server, so it is a `livekit` target
(`scripts/bazel-livekit.sh`).
