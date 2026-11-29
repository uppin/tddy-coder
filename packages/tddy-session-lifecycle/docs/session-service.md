# `session.SessionService` (tddy-session-lifecycle)

Twelve RPCs over a session's whole life: listing, starting (unary or streamed with attachment
materialization), connecting, resuming, setting up the project's main, signalling, deleting,
renaming, measuring a checkout for a session room, and closing a session (with its preview). The proto is `packages/tddy-service/proto/session.proto`; handlers live under
`packages/tddy-session-lifecycle/src/` (the modules moved from `tddy-daemon` in `#unbundle` node 9),
laid out as [module-layout.md](module-layout.md) describes. Listing's enrichment, reading and
deletion are `tddy-session-activity`'s modules, reached here through facades.

## The surface

| RPC | Shape | What it does |
|---|---|---|
| `ListSessions` | unary | Sessions for the caller's OS user, enriched with agent status, activity and branch views |
| `StartSession` | unary | Start an agent session (non-interactive callers) |
| `StreamStartSession` | server stream | Same start path, reporting attachment materialization and the start's phases (worktree, semantic index, agent) before the one terminal result |
| `ConnectSession` | unary | Dial-in metadata for an existing session; reports the reach through the [`SessionReach` port](../../tddy-daemon-extensions/docs/extension-ports.md) and never awaits LiveKit for a caller that did not arrive over it |
| `ResumeSession` | unary | Resume a stopped session |
| `SignalSession` | unary | Deliver a signal to a running session |
| `DeleteSession` | unary | Tear down a session |
| `RenameSession` | unary | Record or clear the session's name (`display_name` in `.session.yaml`) on the daemon holding it — a client sends it to the session's owning host, as it does `DeleteSession`. `NOT_FOUND` for a session this daemon does not hold, `INVALID_ARGUMENT` for a name over 80 characters or with a control character (`tddy_agent_launch::svc_rename_session`) |
| `GetWorktreeSnapshot` | unary | One checkout measurement for a session room (local or peer-fetched) |
| `PreviewCloseSession` | unary | What closing the session would lose, per worktree it owns, the tabs it would end, and a fingerprint of all of it ([Closing a session](#closing-a-session-svc_close_session)) |
| `CloseSession` | server stream | Terminate every tab of the session and remove every worktree it owns, as a `close_session` task: `started`, typed steps, one terminal `needs_confirmation` or `outcome` |

`types.proto` types (`HostDocumentScope`, `SessionAgentStatus`, `SessionAgentActivity`,
`BranchSession`) are imported by this proto because listing and start reach them.

## Start phases

`start_session_core` is the one implementation behind `StartSession` and `StreamStartSession`; the
`AttachmentProgressSink` it is handed is the only difference. The stream's sink forwards, the unary
one discards. Each session type's start reports its slow steps through the sink —
`begin_phase(step)` before and `end_phase(step)` after — and the wire contract is
[`StartPhase`](../../tddy-service/docs/start-session-phases.md).

| Start | Steps reported |
|---|---|
| every CLI agent (claude-cli, cursor-cli, any session type declared with the `agent_cli` launch) | clone when the project is not on the host (`provision_project_for_start`, with git's progress), worktree and semantic index when requested (`cli_session_worktree::provision_cli_worktree`), agent (`opencode_cli_spawn::start_cli_harness_session`; `svc_start_sandboxed_cli_harness_session` in a jail) |
| workspace | worktree (the seed), semantic index when requested; the jail is built after the index and reports nothing |

A step that fails reports no end. `stream_start_session_at_session_coordinate` sends the terminal
event only after the task forwarding the sink's events has drained, so a result never overtakes a
phase's end; a forwarding task that ends abnormally is logged.

**Not covered.** The tool start and the split start
report no phases and announce no worktree. Children spawned by a grill-me conversation (`GrillMeConversationSpawnHandler`) pass a discarding
sink and announce nothing.

## Naming a session at its start

`StartSessionRequest.display_name` is held to `RenameSession`'s rules in `start_session_core`, before
a start is forwarded to a peer or anything is created, so a refused name creates nothing. A
`tddy_coder` session type that carries a name is refused (`refuse_a_named_tool_start`): its
`.session.yaml` is written by its own process after spawn, so a name this daemon wrote would race that
write. Every other start records the name once, centrally, after a **local** start answers with its
session id (`record_the_started_sessions_name` in `start_session_on_request`); a forwarded start is
named by the peer that creates it, and a start refused for an owned branch created nothing to name.

## The worktree observer port

What a daemon does with a started session's worktree lives in crates above this one, so the host
reaches it through a port, `SessionWorktreeObserver` (`connection_service/session_worktree_observer.rs`):

```rust
pub trait SessionWorktreeObserver: Send + Sync {
    fn worktree_ready(&self, session_id: &str, worktree: &Path);
}
```

- `DaemonSessionHost::with_worktree_observer(Arc<dyn SessionWorktreeObserver>)` installs it. A host
  with none installed announces nothing.
- `announce_worktree_ready(sessions_base, session_id)` calls it once per successfully started
  claude-cli, cursor-cli or workspace session, after the start has finished and from the start's own
  task, for the unary and the streamed start alike. It reads the worktree back from the session's
  `.session.yaml`, the one place every session type records it; a record that cannot be read is
  logged, not failed, since the session already started.
- An implementation must return promptly and put slow work on a task of its own: starting a session
  never waits on it.

`tddy-daemon-rpc`'s `IndexWarmupObserver` is the implementation the daemon installs, which warms the
session's code index
([code index warm-up](../../tddy-daemon-rpc/docs/architecture.md#code-index-warm-up)).

## Ownership

This crate owns **`TaskRegistry`**, which originates in `CliSessionManager` and was previously
re-exported through the dissolved `ConnectionServiceImpl`. Peer services that need the registry take
it from here, not from `tddy-daemon`.

The sandbox-IPC **`HostRpcHandler` bridge** lives in **`tddy-daemon-sandbox`** (not here): it is the
only caller that needed an `Arc` back into the old god object.

**This crate names nothing Telegram.** The Telegram control plane is
[`tddy-telegram-control`](../../tddy-telegram-control/README.md), which depends on this crate, and
neither `tddy-telegram` nor `teloxide` is in this manifest — the ratchet
`tddy-daemon-extensions/tests/telegram_is_a_satellite.rs` fails on either. The host reaches an
operator's chat only through the kernel's `OperatorChannel` port (below). `session_list_enrichment`,
which reads a session's pending elicitation, is
[`tddy-session-activity`](../../tddy-session-activity/README.md)'s.

## RPC families served above this crate

`DaemonSessionHost` implements the session family and the session-files, session-agents, activity,
terminal and demo-VM families. The **Project, Catalog, ExecTool and PR-stack** families are served
by handler structs in [`tddy-daemon-rpc`](../../tddy-daemon-rpc/docs/architecture.md), a crate that
depends on this one. This crate has no dependency on `tddy-daemon-rpc` of any kind, normal or dev.

### The `DaemonRpcFamilies` port

Session code needs those families in two places, and reaches them only through a port this crate
defines (`rpc_families.rs`, re-exported as `tddy_session_lifecycle::DaemonRpcFamilies`):

| Method | Used by |
|---|---|
| `work_queue_handler() -> Arc<dyn WorkQueueHandler>` | session start, when its stack parent is owned by a peer (`resolve_chain_base_ref_status` → `resolve_work_item_base`) or it names a stack node (`record_spawn_on_stack_node` → `link_work_item`) — the same path, peer routing and refusals included, as a client's `ResolveWorkItemBase` / `LinkWorkItem` |
| `service_entries() -> Vec<ServiceEntry>` | `session_room_roster()`, which serves them beside this crate's own six family entries in every session room |
| `attach_session_start(LaunchSessions)` (default: nothing) | called once by `with_rpc_families` with a launch snapshot of the host, for a family that answers a session start (the project-home tools). The snapshot holds its families through `WeakRpcFamilies`, a `Weak` forwarder, so families → snapshot → families forms no `Arc` cycle |

- `DaemonSessionHost::with_rpc_families(Arc<dyn DaemonRpcFamilies>)` installs it. The composition
  root calls it **last**, after every other `with_*`, through `tddy_daemon_rpc::RpcHandlers::install`:
  the handlers are built from this host's state and share it. The setters that feed handler state
  (`with_model_registry`, `with_credential_vaults`, `with_idle_tracker`,
  `with_eligible_daemon_source`) `debug_assert` that the port is not installed yet.
- `rpc_families()` returns the port, or **`FAILED_PRECONDITION`** naming the missing wiring when it
  was never installed. A host without it refuses the two paths above rather than opening a room that
  has silently lost four families or skipping a stack link. The port is a plain `Option` set at
  construction, not a late-bound `OnceLock`.
- **It is required only when a session room actually opens.** `SessionRoomRegistry::ensure_open` and
  `open_measured_by` take the roster as a builder and call it after the LiveKit-credentials check,
  so a daemon with no LiveKit credentials opens no room and never asks for its families —
  `ConnectSession` on such a host answers with an empty LiveKit block rather than refusing.

### Extending a session's reach

`DaemonSessionHost::with_session_reach(Arc<dyn SessionReach>)` (a `#[must_use]` builder, called before
`with_rpc_families`) installs what extends a session beyond this host; without it the host holds
`NoSessionReach`. `ConnectSession` hands the integration the host itself as an
`Arc<dyn ReachableSessions>`, implemented in `svc_reachable_sessions.rs`:

| Method | Implementation |
|---|---|
| `resolve(token, session_id)` | The connect handler's token → user → session-directory path, then the `facilitated_checkout` rule: `failed_precondition` for a session type this daemon does not facilitate or one that records no checkout. The result's `arrived_over` is `Direct`. |
| `session_services()` | The session-room roster, the RPC surface a room serves. |
| `expose_terminal(session_id)` | `expose_session_terminal` (`terminal_bridge_impl.rs`): hands the session's PTY to the host's `TerminalExposure` port, putting the participant that serves the session's terminal into the lobby. |

`test_util::RpcFamiliesNotUnderTest` is the fixture for a suite that opens a session room without
exercising any of the four families: its room serves none of them, and its `work_queue_handler`
panics with a message sending the suite to `tddy-daemon-rpc`.

### Shared components

The behaviour the four families share with session code is exposed as small `pub` components, held
by both the host and the handlers. Each is shared, not copied: `Clone` hands out the same underlying
`Arc`s.

| Component | Where | What it is |
|---|---|---|
| `RpcActivity` | `relay_idle` (`tddy-daemon-kernel`, re-exported here) | the daemon's idle tracker, when it has one; `record()` is what every RPC handler bumps so a relay daemon does not shut down mid-session. `RpcActivity::on(tracker)`, or `Default` for none |
| `PeerRouting` | `peer_routing` (`tddy-host-service`, re-exported here) | this daemon's routing identity, the eligible peers and the `CommonRoom` handle (room slot and forward deadline): `classify_addressed_daemon_route`, `common_room_slot`, `rpc_served_by_peer`, `eligible_daemon_source`, `common_room_livekit_room`. A session RPC and an exec-tool RPC addressed at the same daemon therefore agree on who owns the call |
| `LocalExecTools` | `connection_service` | where a tool runs on this daemon — a sandboxed session's jail, the session's own checkout, or a hosted agent clone — over the task registry, workspace sandboxes, hosted clones and a `WorkspaceSandboxProvisioner`: `run_exec_tool_locally`, `run_hosted_clone_tool`, `hosted_clone_for`. A roster agent's turn loop and the `ExecuteTool` RPC take this one path |

Free functions over the fields they read, so a handler behaves exactly as the host does without
holding it (all re-exported from `connection_service`):

| Function | What it answers |
|---|---|
| `resolve_os_user` | a caller's session token → the OS user this daemon runs its work as |
| `authorize_exec_tool_caller` | authenticates an exec-tool caller before the hosted-clone branch, naming **this** daemon in both refusals. Defined in `tddy_session_agents::exec_tool_caller` |
| `resolve_exec_tool_worktree` | the worktree an exec-tool call resolves to |
| `resolve_tddy_tools_path` | the `tddy-tools` binary from the daemon's toolchain config — what session start and the catalogue's model probe both use |
| `resolvable_agent_defs` | YAML defs under `<tddy_data_dir>/agents` plus the model registry's assistants, the registry winning a name tie — the one list session start, roster attach and `ListSubagents` all resolve against |

`handler_state.rs` gives the handlers their inputs: `DaemonSessionHost::{config, user_resolver,
tddy_data_dir, eligible_daemon_source, spawn_client, common_room_livekit_room, model_registry,
credential_vaults, rpc_activity, peer_routing, local_exec_tools}`, each shared value handed out as
a clone of the same handle. `credential_vaults()` is the daemon's one `tddy_credentials::SessionVaults`
registry (re-exported as `tddy_daemon_auth::SessionVaults`), `None` when `auth_storage` is unset; the
PR-stack handler reads a caller's GitHub token from it.

### The jail rebuild lives here because nothing else sits under all three entries

A jailed call comes back as `ToolDispatchOutcome`: the tool **ran** (whatever it answered,
`is_error` included), or the call **never reached a tool**. Only the second is repairable, and
`run_exec_tool_locally` repairs it — tear the jail down, re-provision through
`jail_relaunch::JailRelaunch`, re-insert into the registry, and run that call once in the
replacement.

Three properties, each deliberate:

- **Exactly once, and only on a transport failure.** A non-zero exit is ordinary traffic on a
  healthy jail. A second transport failure in a freshly spawned runner is not a transient, so it is
  reported rather than retried again.
- **Serialised per session**, so two concurrent calls cannot rebuild twice.
- **Never a route onto the host worktree.** A rebuild that cannot be made, and a replacement that
  dies the same way, answer with the failure. That is the whole reason the two outcomes are
  distinguished at all, and it is not licence to treat them differently anywhere else.

`LocalExecTools` is the only layer holding the sandbox registry *and* sitting beneath all three
dispatch entries — the unary RPC, the streaming RPC, and a roster agent's own turn loop. The jail
type itself holds neither its spec nor a provisioner, and giving it both would make the `Arc` handed
out by `registry.get()` mutable in place.

A retry can **re-run a mutating call that already executed** — a transport failure says the answer
did not come back, not that the tool did not run. Accepted, and recorded in
[`docs/dev/todo/2026-09-26-a-jail-rebuild-can-re-run-a-tool-call-that-already-executed.md`](../../../docs/dev/todo/2026-09-26-a-jail-rebuild-can-re-run-a-tool-call-that-already-executed.md).
The seam is covered by `connection_service/jail_relaunch_unit_tests.rs` against a recording
provisioner (in-crate, because `LocalExecTools::new` is `pub(crate)` and the path under test is the
private `local_agent_codebase_access`); nothing proves a real `tddy-sandbox-runner` comes back up,
because the real-jail suite runs on no CI machine
([`2026-09-12`](../../../docs/dev/todo/2026-09-12-the-in-jail-conversation-suite-runs-nowhere.md)).

`work_queue_rpc` is a facade re-exporting `WorkQueueHandler`, `WorkQueueServiceImpl` and
`build_pr_stack_entry` from [`tddy_work_queue::rpc`](../../tddy-work-queue/docs/architecture.md#rpcrs--the-pr-stack-rpc-family),
also re-exported at the crate root. `family_proto_bridge::wire_same` and
`await_supervised_with_timeout` / `spawn_blocking_with_timeout` are `pub` for the handlers.

## The presenter observer

When a workflow session starts, `DaemonSessionHost::maybe_spawn_presenter_observer` builds
`PresenterObserverDeps` (the data root and the two consumers below) and calls its
`maybe_spawn_presenter_observer`, which calls
`presenter_observer_task::spawn_presenter_observer_task`, which connects to the child's
`PresenterObserver` gRPC stream (90 attempts, 100 ms apart) and hands each event to **two
independent consumers**:

| Consumer | Held as | What it does |
|---|---|---|
| operator channel | `operator_channel: SharedOperatorChannel` — the [`tddy-daemon-kernel` port](../../tddy-daemon-kernel/docs/daemon-kernel.md#ports) | Telegram's chat surface on a daemon that has one; `NoOperatorChannel` otherwise |
| notification publishing | the host's session-notification bus, plus the caller's sessions base | publishes a `Presenter` notification so the session's drawer row shows a dot |

The observer is spawned when the channel `follows_presenter_events()` **or** a bus is present, and
not at all when neither is. `NoOperatorChannel` follows none, so on a daemon without a `telegram:`
block the observer runs for the bus alone and the indicator still lights.

`DaemonSessionHost::new` takes the channel as a parameter and installs **no** notification bus.
`tddy-daemon`'s `runtime.rs` installs the daemon's bus with `with_session_notification_bus`,
because the `StreamSessionNotifications` subscriber on it must be the very one the RPC handler
subscribes to. A test that needs a bus installs one the same way; a test with no chat surface passes
`Arc::new(NoOperatorChannel)`. With no bus, the observer runs for the channel alone.

## Transports

`session.SessionService` registers on the daemon's HTTP `/rpc`, LiveKit common and session rooms, and
the local Unix socket (alongside the other services `runtime.rs` assembles).

Product docs: [claude-cli-session.md](../../../docs/ft/daemon/claude-cli-session.md),
[cursor-cli-session.md](../../../docs/ft/daemon/cursor-cli-session.md).

## Closing a session (`svc_close_session`)

Product contract: [session-liveness.md § Closing a session](../../../docs/ft/daemon/session-liveness.md#closing-a-session).
Both RPCs are answered by the daemon holding the session: a session id with no directory here is
refused `FAILED_PRECONDITION` carrying `peer_session_answer::SESSION_NOT_HELD_HERE`, and a record that
cannot be read is `INTERNAL`.

| File (`connection_service/svc_close_session/`) | Holds |
|---|---|
| `../svc_close_session.rs` | the two handlers, `CloseContext`, the local force removal and the forwarded `CloseSession` |
| `close_plan.rs` | `ClosePlan`, `PlannedWorktree`, `Removal`; the session's own worktree — only one the changeset records as the daemon's cut for this session, and only while no other live session records it as its own — here or on its target, the codebase half (asked here for a jailed codebase, forwarded otherwise), `fingerprint_of` |
| `worktree_reads.rs` | reading one worktree: recorded base and branch, local and target branch, loss → wire view |
| `conversation_worktrees.rs` | every clone-placed conversation worktree under the session's own |
| `close_tabs.rs` | ending the main, the tabs and the conversations, the survivor checks, the tabs a close lists; `impl SessionTabEnding` (what `DeleteSession` ends through) |
| `close_task.rs` (`steps.rs`, `codebase.rs`) | the task: check, terminate, re-check, remove, record; streaming a step; closing the codebase half |
| `closes_in_flight.rs` | `SessionCloses`: one running close per session, released on drop |

**The plan.** A session owns a worktree when its changeset records it as the one the daemon cut for
it (`tddy_session_activity::session_deletion::records_its_own_worktree`): a session started against
a client-supplied `repo_path` — an arbitrary checkout, or another session's or a project's home
worktree — owns none, and a changeset that cannot be read owns none either. Nor is a worktree
planned while another session this daemon holds a live agent for records it as its own checkout
(`LiveSessions::ids` over the user's session records; the closing session never counts). Every
worktree is read for what removing it would lose (`worktree_loss`), or carries
why it could not be read. Presence is read with its error: a path that cannot be looked at is
unreadable, never gone (`worktrees::path_is_present`, `target_worktrees::target_path_is_present`),
and `Removal::Local`/`Removal::Target` carry whether the plan found the worktree there. A
conversation worktrees' directory that cannot be listed is one unreadable worktree. The codebase half
is gone only when its daemon answers the exact not-held-here refusal
(`peer_does_not_hold_the_session`); any other refusal leaves it unreadable. A tab roster that cannot
be read is `ClosePlan::unreadable_tabs`.

**The task** (`CloseTask`, registered under `close_session`, its one output channel `progress`):

1. **Check** — an unreadable tab roster fails the step and ends the close with every removal and the
   record skipped; anything unreadable, or a loss the request did not confirm with the preview's
   fingerprint, ends it `needs_confirmation`.
2. **Terminate** — `end_the_main`, `end_every_tab_beside_main`, `end_every_conversation`, then
   `check_that_no_tab_survived`: stop what holds the worktree and wait (`ENDED_WITHIN`, 10 s) for
   every ended tab to be gone. A local tmux that cannot be asked (`tmux_session_lives`), a target
   tmux that cannot be told, a workspace jail registered again and a local conversation whose
   interrupted turn still holds its session (`ClosedTurnLoop::turn_still_runs`) are survivors. A
   survivor fails its step and skips every removal.
3. **Re-check** — the plan again; anything not confirmed ends `needs_confirmation`, tabs ended and
   nothing removed.
4. **Remove** — every worktree, one step each: a worktree planned gone that is there again is refused,
   the session's own worktree is kept once a conversation worktree inside it failed to go, and each
   removal is verified afterwards (gone from disk, unlisted by its clone). Each agent clone is torn
   down (`AgentRoster::tear_down_agent_clone`, which also drops the clone from `.session.yaml
   agents[]`).
5. **Record** — `worktree_removed_marker::record_worktree_removed`, only when every removal went.

A `needs_confirmation` ending is `Completed(0)`; a cancelled task skips the removals and is
`Cancelled`. While a close holds a session, `SessionCloses::refuse_while_closing` refuses
`ALREADY_EXISTS` to its resume and delete (through `tddy-agent-launch`'s `SessionClosesInFlight`
port of `LaunchSessions`) and to a new tab (the terminal roster's `start`).
