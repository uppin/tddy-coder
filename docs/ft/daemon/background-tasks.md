# Long-running background Tasks

**Product area:** Daemon
**Updated:** 2026-06-29
**Status:** State B — unified actions runtime (backend)

## Unified actions (2026-06-29)

All long-running tools — fast tools, PTY terminals (claude-cli/bash), tddy-coder, tddy-build actions,
and session actions — register in the shared `TaskRegistry` via `packages/tddy-actions` runtimes:

| Runtime | Used for |
|---------|----------|
| `ProcessRuntime` | Subprocess + `Combined` / `StdoutStderr` channels (fast tools, session-action jobs, `tddy-build` actions, sandboxed process actions) |
| `PtyRuntime` | `portable-pty` terminals (`claude-cli`, `bash`); `PtyRegistry` holds resize/control handles keyed by `task_id` |
| `PipelineRuntime` | Input-mapper → primary → output-transform chains (session actions with pipeline steps) |

`ActionSpec` is the shared spawn descriptor (`command`, `cwd`, `env`, `channels`, optional `sandbox`,
`result_kind`). Session YAML manifests and `tddy-build` `BuildAction` values convert to `ActionSpec` at
the call site. Async session-action jobs use `job_id == task_id`.

### ActionService RPC

New `actions.ActionService` (`packages/tddy-service/proto/actions.proto`):

| Method | Purpose |
|--------|---------|
| `ListActionKinds` | Built-in kinds plus session-scoped manifests |
| `StartAction` | Spawn by kind or inline spec; returns `task_id` |
| `GetAction` | Task status and channel manifest |

Existing `tasks.TaskService` is unchanged. PTY and action tasks appear in `ListTasks` with
`ChannelKind::Pty`, `Combined`, or separate stdout/stderr channels.

### Sandbox action execution

When `ActionSpec.sandbox` is set and the host supports the platform backend,
`tddy-daemon-sandbox`'s `sandbox_plan_builder` assembles a `SandboxPlan` from `tddy-sandbox-recipes` and runs the action
inside the jail — no unconfined fallback on unsupported hosts (`failed_precondition`).

| Channel kind | Path |
|--------------|------|
| `Combined` / `StdoutStderr` | `build_process_plan` → `spawn_plan` → egress-log tail → `TaskChannel` |
| `Pty` | `build_action_runner_plan` → `spawn_plan` (`tddy-sandbox-runner` with `--pty-command`) → `wait_for_sandbox_ready` → `run_host_relay(NullToolHandler)` → `TaskChannel` PTY |

`SandboxSpec.cwd` sets the in-jail working directory; `extra_read_paths` add read-only mounts (for
example build-action artifact dirs). `tddy-coder` plan approval uses piped stdin on confined process
actions.

Acceptance: `packages/tddy-session-lifecycle/tests/action_sandbox_acceptance.rs` (tddy-coder, build-action RO
mount, escape denial, PTY, unsupported platform).

## Summary

Introduce a first-class, uniform **Task** abstraction to `tddy-daemon`. A Task is any background
operation — from a 2 ms file read to a 60-minute VM image build — tracked in a shared registry with
observable output channels, a cancellation mechanism, and an RPC service for management.

Previously, background work was represented by two unrelated, incomplete mechanisms:
- `ShellJobRegistry` / `ShellJob` (tool engine) — only for the background `Shell` tool, no cancellation, no
  listing, no PID tracking.
- `build_vm_image_from_spec` (tddy-vm) — streaming to an mpsc channel but unstoppable once started.

This feature replaces both with a single, composable task system.

## Relationship to existing systems

### ShellJobRegistry (deprecated)

`packages/tddy-daemon/src/shell_job_registry.rs` and the `ShellJob` struct are **deleted** by this changeset.
The `TaskRegistry` (new crate `packages/tddy-task`) is a strict superset: it adds listing, PID tracking,
cancellation, and 0–N output channels.

`ConnectionServiceImpl.shell_jobs: Arc<ShellJobRegistry>` is replaced by `task_registry: TaskRegistry`.
The `Await` tool continues to work, now reading from `TaskRegistry.get(id).status_watch()` instead of
`ShellJob.done_receiver()`.

### VM build (tddy-vm)

`build_vm_image_from_spec` is refactored to implement `TaskBody` (from `tddy-task`), gaining cooperative
cancellation. `VmService::BuildVmImage` spawns a `vm_build` Task in the shared `TaskRegistry` and then adapts
its `TaskChannel` output to the existing `BuildVmImageProgress` streaming response — so the external API and
existing tests are unchanged, and the build now appears in `TaskService.ListTasks` and is cancellable via
`TaskService.CancelTask`.

## Task model

### TaskId

A `uuid::Uuid::now_v7()` string — consistent with the existing `job_id` convention in `tool_engine.rs:335`.

### TaskStatus lifecycle

```
Pending → Running → Completed { exit_code }
                  → Failed { message }
                  → Cancelled
```

A cancel request while `Running` does not flip status immediately. The task body observes the cancel
signal, performs its own cleanup (internal SIGINT to children), and then returns `Cancelled`.
The registry stores status behind an `Arc<Mutex<TaskStatus>>` and a `watch::Sender<TaskStatus>` so
`WatchTask` and the `Await` tool can await terminal transitions without polling.

### TaskChannel (0–N per task)

Each task declares zero or more named output channels. A channel:
- Emits bytes over a `broadcast::Sender<Bytes>` for multi-subscriber live streaming.
- Maintains a bounded replay ring buffer (64 KB max, mirroring the `CAPTURE_LIMIT_BYTES` constant in
  `claude_cli_session.rs:27`) so late subscribers receive already-emitted output.
- Optionally accepts stdin via an `mpsc::UnboundedSender<Bytes>`.

Fast synchronous tools (Read/Write/Grep…) declare 0 channels; their result lands in
`TaskHandle.result_json`. The background-Shell tool declares 1 combined channel (stdout+stderr).

A task spawned with a line log (`TaskSpec.with_log`) declares one `ChannelKind::Log` channel,
`channel_id = "log"`: it carries no bytes — its content is the task's `TaskLog` of stdout / stderr /
info lines with absolute offsets, read with `ReadTaskOutput` / `GrepTaskOutput` and followed with
`WatchTask.from_offset`. A `LoggedProcess` body streams its child's stdout and stderr into that log
live, taking its environment only from its caller (`env_clear` + explicit `env` — it never inherits
the daemon's).

### Cancellation (per-task CancellationToken)

Each `TaskHandle` holds a `tokio_util::sync::CancellationToken` (new dependency, approved).
Task bodies `select!` on `ctx.cancel_token().cancelled()` at each subprocess wait point and perform
their own cleanup:

1. Task body sends `SIGINT` to each registered child PID via `libc::kill` (same pattern as
   `SignalSession` in `connection_service.rs`).
2. Body awaits child exit with a grace period, then returns `TaskStatus::Cancelled`.
3. Safety-net (registry-level, fires if body does not terminate within ~5 s):
   `SIGTERM → wait → SIGKILL` (mirroring `session_deletion.rs:66-90`).

Child PIDs are tracked per-task in `TaskHandle.pid_slot: Arc<Mutex<Vec<u32>>>`. A headless agent
turn's processes are tracked by their own process group (`tddy_agent_backend` `turn_process`), so a
cancel reaches that turn and no other.

### Session starts run as tasks

A streamed session start (`StreamStartSession`) is registered as a task of kind `start_session`
(`packages/tddy-agent-launch/src/start_task.rs`). Its first event, before any progress, is
`StartSessionEvent.started` → `StartTaskStarted { task_id, daemon_instance_id }`: the task to cancel and
the daemon that runs it. The unary `StartSession` is not a task and cannot be cancelled.

Cancelling that task (`CancelTask`) stops the start where it stands, and the stream ends with
`CANCELLED` (`start cancelled`) instead of a result or an error:

| Where the start is | What cancelling it does |
|---|---|
| Cloning the project | The clone's git process is stopped through the handle its backend hands back (forked worker, in-process, or the supervisor), and the clone removes its `.partial-*` directory. No repository and no session directory are left |
| Between steps | No later step begins: a cancelled start cuts no worktree and spawns no agent |
| Cutting the worktree, or spawning the agent | That step is not interrupted. When it finishes, the session it created is deleted the way `DeleteSession` deletes one: the agent is stopped, then the worktree and the session directory are removed, and then the branch the start cut (below). Only then does the stream end `CANCELLED` |
| A split start | The codebase host's half is cancelled too; see [Remote-managed worktree § Cancelling a split start](remote-managed-worktree.md#cancelling-a-split-start) |

If the session a cancelled start created cannot be removed, the stream ends `INTERNAL` and names the
session, so it is not left behind silently.

A succeeded split start reports the codebase half's branch and worktree: the agent half holds
no checkout, so the start ledger follows its `codebase_*` pairing to the codebase host's listing
of the codebase half and answers that half's `branch` and `repo_path`. When the codebase host
does not list its half, the start reports neither rather than the agent half's empty values.

**A cancelled start deletes the branch it cut.** When the start's changeset resolved to
`new_branch_from_base` (an empty intent resolves to it) and its worktree is a daemon-managed one
under the project's `.worktrees`, the branch the changeset records is force-deleted
(`git branch -D`) in the project repository on the host that ran the start, after the session is
removed (`packages/tddy-agent-launch/src/start_cut_branch.rs`). The branch is read from the changeset
before the session directory goes. This applies to every cancel of a streamed start — the web UI's
**Cancel** and the orchestrator's `CancelSessionStart` alike.

- A `work_on_selected_branch` start, or a start on a client's own checkout (`repo_path`), never
  deletes a branch.
- A branch already absent is not an error. A branch git refuses to delete (checked out in another
  worktree) ends the stream `INTERNAL`, naming the branch.
- Only the local branch is deleted: a branch the start pushed to origin (`create_remote_branch`)
  stays there (`docs/dev/todo/2026-10-25-cancelled-start-leaves-its-pushed-branch-on-origin.md`).

**The start task is kept, labelled and logged.** A streamed start's task carries a line log,
`Retention::Kept` (24 hours, persisted and restored after a daemon restart), and labels naming its
owner (`os_user`), `project_id`, `session_type` and `agent`, plus `display_name`, `target` and
`orchestrator_session_id` when the request names them. Every event the start forwards is appended
to that log as one human-readable line carrying a structured tag (`TaskLogLine.tag`), in the order
the stream sent it:

| Event | Tag kind | Attributes |
|---|---|---|
| Step beginning / ending | `start.step` | `step`, `boundary=begin\|end`, `detail` when non-empty |
| Clone progress (stage change or every 5 %) | `start.clone` | `stage`, `percent` |
| Remote call started / stderr line / ended | `start.call` | `call_id`, `host`, `phase=started\|output\|ended`, `outcome`, `exit_code` and `duration_ms` when ended |
| Worktree ready | `start.worktree` | `branch`, `worktree` |
| Start ended | `start.end` | `state=succeeded` with `session_id`, `state=cancelled`, or `state=failed` with `error` and `code`; a branch conflict adds `branch`, `owner_session_id` and `suggested_branch`, and the task ends failed |

Keep-alives and attachment-staging progress write no line. A succeeded start sets its task result
to `{"session_id": "<id>"}`. The tag vocabulary lives in
`packages/tddy-agent-launch/src/start_task_log.rs`; the log surface itself is
[the task line log](../../../packages/tddy-task/docs/task-log.md).

**A start is listed while it becomes a session.** With `include_starts`, `ListSessions` and
`WatchSessions` answer the caller's starts on this host as `SessionStartEntry`s (state, latest
log line, error, and the session a succeeded start created); a succeeded start leaves the list
once its session is listed. A failed or cancelled start stays until its owner dismisses it with
`DismissSessionStart`, which forgets the kept task and its stored record; dismissing a running
start, another user's start or an unknown one is refused. The wire and feed behaviour is
[WatchSessions — the pushed session list](../../../packages/tddy-service/docs/watch-sessions.md).

### Session stops run as tasks

Every per-session stop — the web Terminate, `SignalSession` SIGTERM/SIGKILL, the
project-home `TerminateSession` tool, Close, Delete, project delete, a local tmux run's
end — runs as a task of kind `terminate_session`
(`packages/tddy-agent-launch/src/terminate_task.rs`), carrying the stopping session and
a `stop_cause` label (`terminate`, `close`, `delete`, `project_delete`, `shutdown`). The task:

1. SIGTERMs the session's stop target — the process the daemon holds for the agent,
   resolved from the process tab, the local tmux run's pane, the sandbox runner, or the
   main PTY child, each identified by pid **and** start time so a reissued pid is never
   signalled;
2. waits up to `session_stop.grace_secs` (default 30, daemon YAML) for it to exit;
3. captures the agent when the grace runs out while it is still the same process —
   root in depth, tree shallowly, bounded by `session_stop.capture_budget_secs`
   (default 10) — into `<session dir>/artifacts/freeze-captures/<UTC>-stop-grace-expired/`,
   with a `summary.json` naming each tool's outcome;
4. SIGKILLs it — and its process group when the agent leads one
   and that group is not the daemon's own.

The stop answers only once the agent is gone, with the task id, how it ended
(`EXITED_ON_SIGTERM`, `KILLED_AFTER_GRACE`, `KILLED_ON_CANCEL`, `ALREADY_GONE`) and,
when a capture ran, its directory (`capture_path`). The capture directory is also named
in the task log and the daemon log, and published as an AttentionRequired session
notification. Cancelling a termination task SIGKILLs at once — a cancel during the
capture abandons it and kills at once. The task is kept 24 hours with a line
log of each step, so every stop leaves its record in Tasks. SIGINT stays a single
signal. A stop forwarded to another daemon is given a deadline of the grace plus the
capture budget plus slack, not the default forward timeout.

A daemon shutdown issues one `terminate_session` task per agent that dies with it —
every held main that is not tmux-run, every process tab, every sandbox runner — each
labelled `stop_cause = shutdown`, and waits for all of them concurrently before
`kill_all` and the jail stops. While any is still running it logs
`shutdown: N termination task(s) still running: <session ids>` every 5 s. tmux-run
agents are never issued one: they outlive the daemon, and the next start re-attaches
them.

### A quiet session is captured, not killed

A session stuck mid-turn leaves no trace for a stop-time capture: on 2026-12-06
the agents' event loops stopped about 14 minutes before anyone tried to stop
them. So a freeze watchdog ticks every live local session once a minute and
flags one whose agent is mid-turn (`Running` or `ExecutingTool`, never waiting
on the operator or a prompt) and **all quiet** for
`freeze_watchdog.quiet_minutes` (default 50, daemon YAML): no hook status
report, no new PTY output, no CPU time gained by the agent's process tree. A
flagged session is captured **once per quiet episode** through the capture above
with trigger `quiet-too-long` (`CaptureTrigger::QuietTooLong`), in a kept task
of kind `capture_agent`, and the operator is sent an attention notification
naming the capture. Any activity re-arms it. The watchdog **never kills**: the
operator decides, and Terminate escalates. The runtime aborts the watchdog before
the shutdown reap, so a tick racing shutdown never captures an agent the
shutdown is already terminating.

### Retention / cap policy

Because every `ExecuteTool` invocation becomes a task (including instant ones), the registry must be
bounded:
- Terminal tasks (Completed / Failed / Cancelled) are retained for a 5-minute TTL so `ListTasks` /
  `GetTask` still report the final status and replay buffer, then removed automatically.
- Total terminal tasks are capped at 200 (evict oldest-first).
- An exit-monitor task drives both the TTL timer and the cap eviction.
- A task spawned with `Retention::Kept` sits outside both: it is kept 24 hours after it finished
  (`KEPT_TASK_TTL`), never counts toward the 200 cap, and is written to the task store —
  `<tddy data dir>/tasks/<task_id>/task.json` plus `log.jsonl` — through the `tddy-fs` port. The
  daemon's registry mounts that store and restores the kept tasks at start (`restore_kept`); a kept
  task that was still running when its registry stopped is restored `Failed { "daemon restarted" }`,
  and entries older than the TTL are dropped at restore. A kept task whose log cannot be persisted
  (a broken store) ends `Failed` straight away, the store's error named in its status — it never
  silently degrades to an in-memory log.

## RPC surface

`tasks.TaskService` (7 methods):

| Method | Shape | Purpose |
|--------|-------|---------|
| `ListTasks` | Unary | Enumerate tasks with status, kind, channels, created timestamp; filters by kind prefix, `host` label, session id and states |
| `GetTask` | Unary | Fetch one `TaskInfo` by task ID |
| `WatchTask` | **Server-stream** | Replay buffered channel output then stream live bytes; final event carries terminal status. On a log channel, `from_offset` replays the log's held lines from there instead |
| `CancelTask` | Unary | Cooperative cancel (signals the `CancellationToken`; escalates if body stalls) |
| `SendInput` | Unary | Write bytes to a channel's `stdin_tx` (present only on input-capable channels) |
| `ReadTaskOutput` | Unary | A log window: the last `tail` lines, or up to `limit` lines from `from_offset`, with the task's info, the window's first offset and where to resume |
| `GrepTaskOutput` | Unary | Regex over a task's log with context lines, capped matches, case insensitivity; an invalid pattern is `INVALID_ARGUMENT` |

All methods carry `session_token` for auth. Non-list methods scope visibility to the `session_id`
embedded in `TaskHandle`. Each request also carries `daemon_instance_id` for multi-host routing. A
`CancelTask` whose `daemon_instance_id` names another daemon is forwarded to that daemon over the
common room (`tddy_daemon_kernel::peer_calls::forward_cancel_task`) and its answer returned; one naming
this daemon, or none, cancels a local task. `WatchTask`, `ReadTaskOutput` and `GrepTaskOutput` are
local-only and return `failed_precondition` for remote IDs.

`TaskInfo` carries the task's `session_id`, its labels (the well-known one is `host`), when it
finished, the log's next offset (`log_next_offset`), and whether it is kept; a task with a line log
exposes one `CHANNEL_KIND_LOG` channel (`channel_id = "log"`).

### WatchTask replay contract

1. Subscribe to `channel.output_tx` **first** (so no live bytes are missed).
2. Snapshot `channel.capture` and emit all bytes as `TaskOutputEvent { is_replay: true }` chunks.
3. Forward subsequent broadcast messages as `is_replay: false`.
4. When `status_watch` flips terminal, emit a final `TaskOutputEvent { status: <terminal> }` and close
   the stream.

On a `CHANNEL_KIND_LOG` channel with `from_offset`, the replay is the log instead of the byte capture:
subscribe to the log's broadcast first, then replay `read(from_offset, ∞)` — paged at the read limit,
so a log longer than one page is answered whole — as `is_replay` log-line events, forward every live
line from the last replayed offset as `is_replay: false`, and end with the same final status event.

## Orchestrator task tools

Any project-home session has five tools over the task log:

| Tool | Arguments | Answers |
|---|---|---|
| `ListTasks` | `kind_prefix?`, `host_id?`, `session_id?`, `states?[]`, `daemon_instance_id?` | `tasks[]: {task_id, kind, status, exit_code?, session_id, host_id?, created_unix_ms, finished_unix_ms?, log_next_offset}` |
| `ReadTaskOutput` | `task_id`, `tail?` (default 50) or `from_offset` + `limit?`, `daemon_instance_id?` | `{task, lines[]: {offset, stream, text}, first_offset, next_offset, truncated_before}` |
| `WaitForTask` | `task_id`, `timeout_ms?` (at most 10 min), `tail?`, `daemon_instance_id?` | `{finished: bool, task, last_lines[]}` — `finished: false` with `next_offset` on timeout |
| `CancelTask` | `task_id`, `daemon_instance_id?` | `{cancelled: bool, task}` |
| `GrepTaskOutput` | `task_id`, `pattern`, `case_insensitive?`, `context_lines?` (at most 20), `max_matches?` (at most 500, default 50), `daemon_instance_id?` | `{matches[]: {offset, text, before[], after[]}, truncated}` |

A session sees the tasks it started, the tasks of its child sessions (sessions whose
`orchestrator_session_id` names it, or bound to one of its work items), and the lifecycle
tasks (`host_start`/`host_stop`) of the hosts on its roster. A task outside that scope is
refused naming the task.

A tool call carrying a `daemon_instance_id` that names another daemon is forwarded whole
to that daemon at the RPC layer, carrying the session token; the remote daemon applies
the same scope rule with the caller's identity.

## Web UI

A `/tasks` page in the dashboard, modeled on the `/vms` page (`VmsAppPage.tsx`):
- Table of tasks with status, kind, created timestamp, and Cancel button.
- Clicking a task expands a live-output pane consuming `WatchTask` via `for await`.

Minimal in scope — daemon observability is the focus.

The pane's log-channel view is `TaskLogView` (`useTaskLog`, both in `tddy-workspace-web`):
it opens at the tail with `ReadTaskOutput{tail}`, follows live lines with
`WatchTask{channelId: "log", fromOffset: nextOffset}`, pages earlier windows with
`ReadTaskOutput{fromOffset, limit}` while keeping the reader's place, marks stderr lines
(`data-stream`), shows the end state (`exited N`, `failed: <message>`, `cancelled`), and offers
Jump to latest while scrolled away. The in-memory window is bounded at 5 000 lines; older lines
stay one Load earlier away. `TaskOutputPane` renders `TaskLogView` for `CHANNEL_KIND_LOG` and
`TaskChannelOutput` otherwise; a stream the view abandoned is stopped by a per-subscription token
because LiveKit ignores `AbortSignal`.

## Architecture

```
packages/tddy-task (new leaf crate)
├── src/lib.rs      — public re-exports
├── src/task.rs     — TaskId, TaskStatus, ChannelKind, TaskChannel, TaskHandle,
│                     TaskContext, TaskBody trait
└── src/registry.rs — TaskRegistry (register, get, remove, list, spawn, retention)

packages/tddy-service
└── proto/tasks.proto  — TaskService definition → Rust TaskServiceServer + TS client types

packages/tddy-daemon
├── src/task_service.rs    — TaskServiceImpl (auth + per-method handlers)
├── src/action_service.rs  — ActionServiceImpl (ListActionKinds/StartAction/GetAction)
├── src/pty_runtime.rs     — PtyRuntime bridge to TaskRegistry + PtyRegistry
├── src/tool_engine.rs     — every execute_tool call wraps in a Task (via TaskRegistry)
├── src/connection_service.rs — task_registry field replaces shell_jobs
├── src/main.rs            — TaskServiceServer + ActionServiceServer registered
└── src/shell_job_registry.rs — DELETED

packages/tddy-daemon-sandbox
├── src/sandbox_plan_builder.rs — ActionSpec → SandboxPlan assembly
├── src/sandbox_action.rs  — confined process + runner-PTY action execution
└── src/sandbox_runtime.rs — the SandboxRuntime port ActionServiceImpl calls through

packages/tddy-actions (leaf crate)
├── src/spec.rs            — ActionSpec, SandboxRequest, channel kinds
├── src/process_runtime.rs — subprocess + Combined/StdoutStderr TaskChannel
├── src/pipeline.rs        — PipelineRuntime (mapper/primary/transform)
└── src/catalog.rs         — built-in action kinds

packages/tddy-vm
├── src/build.rs    — build_vm_image_from_spec refactored to TaskBody (cancellable)
└── src/service.rs  — BuildVmImage spawns a vm_build Task + adapts channel output

packages/tddy-workspace-web
└── src/tasks/ — TasksScreen.tsx (/tasks content; tddy-web's TasksDrawerScreen is the shell),
                 TaskLogView.tsx + useTaskLog.ts (the log-channel output view)
```

## Requirements

1. `packages/tddy-task` compiles as a leaf crate with no tddy-rpc/tddy-service dependency.
2. `tasks.proto` defines all 5 RPCs; `TaskServiceServer` is registered in `tddy-daemon` and appears in
   gRPC reflection.
3. `TaskRegistry.list()` returns all currently-tracked tasks (running and recently terminal).
4. Every `ExecuteTool` invocation registers a Task; the `task_id` is returned in
   `ExecuteToolResponse.job_id` and resolvable via `GetTask`.
5. Fast-tool Tasks complete near-instantly with 0 channels; the result is stored in `result_json`.
6. Background-`Shell` (block_until_ms=0) Tasks declare a combined channel; the existing `Await` tool
   reads from `TaskRegistry` instead of `ShellJobRegistry`.
7. `CancelTask` sends SIGINT to all registered child PIDs; a 5-second grace then escalates to SIGKILL.
8. `WatchTask` replays the capture buffer before streaming live bytes; `is_replay` distinguishes them.
9. The VM build (`build_vm_image_from_spec`) is cancellable via `CancelTask` and appears in `ListTasks`.
10. Terminal tasks are retained for 5 minutes then evicted; total terminal tasks are capped at 200.

## Out of scope for this changeset

- Streaming multi-host forwarding for `WatchTask` (deferred; returns `failed_precondition` for remote
  `daemon_instance_id`).
- `setpgid` / process-group kill for full subtree cancellation (deferred; current cancellation sends
  SIGINT to the direct child PID only, which may orphan grandchildren of `make`).

## Known gaps / pending design (Updated: 2026-06-24)

- **setpgid subtree kill**: Cancelling a VM build mid-`make` sends SIGINT only to the `make` PID.
  Compiler subprocesses spawned by `make` will not receive the signal and may continue consuming
  resources until they complete. Follow-up: add `setpgid(0, 0)` in a `pre_exec` closure on the `make`
  `Command`, then send `SIGINT` to the negative PGID (`libc::kill(-pgid, SIGINT)`).
- **WatchTask streaming across daemons**: `forward_to_peer` in `tddy_daemon_livekit::livekit_peer_discovery` is unary-only.
  WatchTask on a remote task requires a streaming-forward protocol extension.
