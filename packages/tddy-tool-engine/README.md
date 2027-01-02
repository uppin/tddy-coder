# tddy-tool-engine

Shared, generic tool-dispatch engine used by **`tddy-daemon`** and **`tddy-coder`** to execute
the operator-facing tool catalog (`Read` / `Write` / `StrReplace` / `Delete` / `Grep` /
`Glob` / `Shell` / `Await` / `ReadLints` / `SemanticSearch`) against a session's worktree.

It is path-contained against a caller-supplied **`worktree_root`** (every path-resolving tool
rejects targets that escape the root) and backed by **[`tddy-task`](../tddy-task/)** for
long-running background jobs (e.g. `Shell` with `block_until_ms = 0`).

## The api (`api/`, `tddy_tool_engine_api`)

A crate that only names tool calls depends on `//packages/tddy-tool-engine/api`, not on the engine.
The api holds types, values and ports:

| Module | Holds |
|--------|-------|
| `catalog` | `tool_catalog()` |
| `exec_tool` | `EXEC_TOOL_SERVICE`, `IN_JAIL_RELAYABLE_EXEC_TOOLS` |
| `follow` | `FollowPage`, `FOLLOW_PAGE_DEFAULT`, `FOLLOW_PAGE_MAX`, `page_size`, `parse_cursor` |
| `watch` | `WATCH_KINDS`, `MAX_EVENTS_PER_WAIT` |
| `inbox` | `MAX_WAIT_MS` (the project notification wait) |
| `exec_tools` | the `ExecTools` port, `execute(ExecToolCall) -> ToolOutcome` |
| `shell_exec_tools` | the `ShellExecTools` port, a call run through a shell |
| `offered_tools` | the `OfferedTools` port, which lists what a session is offered |
| `session_tool_role` | `SessionToolRole` |
| `session_tools` | `SessionTools`, the four ports a session host is given as one |
| `start_ledger` | the values of a recorded start, and the `SessionStartLedger` and `StartLedgers` ports (implemented by `StartLedger` and `EngineStartLedgers`) |
| `start_session_args` | `StartSession`'s arguments, its schema and its mapping onto the request |
| `agent_tools` | `AgentToolDefs`, the definitions an agent's tool server is given (filled by this crate's `agent_tool_defs()`) |

`EngineExecTools` (this crate) implements `ExecTools` over `execute_tool_with_env` and `ShellExecTools`
over the remote-shell dispatch, `EngineOfferedTools` implements `OfferedTools`, and `session_tools()` joins
them. The program's wiring injects them: the daemon gives the session host `session_tools()`, whose
`with_session_tools` installs the local one into `tddy-daemon-sandbox`
(`install_exec_tools`; reaching a jail without it fails with `NoExecTools`), the daemon passes it to
`tddy-model-registry`'s chat entry, and the runner binary passes it to
`run_workspace_tool_runner`. The engine re-exports its api at `tddy_tool_engine::api`, and each item
is also reachable at the engine's module paths.

## The parts below the api

| Part | Holds |
|------|-------|
| [`contract`](contract/README.md) (`tddy_tool_engine_contract`) | `ToolDef`, and `ToolOutcome` with its constructors `ok`, `err`, `err_json` |
| [`session-tools`](session-tools/README.md) (`tddy_tool_engine_session_tools`) | the session tool families that are only names, definitions, arguments, offering rules and a call to a port trait: `work_queue_*`, `work_item_*`, `work_group_*`, `app_debug_tools`, `base_freshness_tools`, `host_tools`, `path_access_tools`, `session_file_tools`, `session_message_tools`, `task_tools`; and what they share, `tool_def` and `target_host` |

Neither is re-exported by the engine: a caller names the part it uses. The work queue's caller is
classified from session records through a `SessionRecordReader` the caller passes in.

## Public API

- `execute_tool(fs, worktree_root, tool_name, args_json, registry, session_id) -> ToolOutcome`
  — dispatch one tool call; `Read`, `Write`, `StrReplace` and `Delete` go through the caller's
  `fs: &dyn Fs` port (the engine builds no filesystem of its own). `registry: &TaskRegistry` holds background jobs spawned by
  `Shell`/`Await`; `session_id` tags jobs.
- `execute_tool_with_env(...)` — variant that forwards an environment map to spawned shells.
  A spawned command inherits neither a credential nor a session: the host's GitHub token variables
  (`GH_TOKEN`, `GITHUB_TOKEN` and their enterprise forms) are removed, and so is every `TDDY_*`
  variable, whether inherited from the host process (a `tddy-tools` that adopted its session, a
  daemon started with some) or passed in the map (which the engine reads for itself, e.g.
  `TDDY_SEMANTIC_INDEX_DB`). A `tddy-tools` the command runs finds its
  session through the `.tddy/session.json` pointer in its cwd
  ([session resolution](../tddy-tools/docs/session-resolution.md)).
- `Shell`, `LocalShell`, `RemoteShell`, `session_shell`, `execute_tool_on_shell` — pick local disk
  vs OpenSSH (`BatchMode=yes`) for managed sessions with `ssh_config_host`; remote dispatch covers
  the full exec catalog with path containment against the remote worktree root.
- `tool_catalog() -> Vec<ToolDef>` — the canonical catalog. `ToolDef { name, description,
  input_schema_json }` is the contract part's own struct (independent of `tddy-service` proto);
  callers map it to their RPC type at the boundary.
- `ToolOutcome` (the contract part) — the execution result; for background jobs it carries `job_id` and
  `job_running`.
- `dynamic_proxy::is_native_tool_denied_in_remote_mode(tool_name) -> bool` — whether a native
  mutation tool (`Write` / `Edit` / `NotebookEdit`) must be hard-**denied** while the agent runs
  against a remote codebase, where the local working directory is not the worktree being edited. A
  denial rather than an absence: the agent needs to be told it was refused, and the replacement is
  this crate's own `Write` against the real worktree.

## Read-only subset

`read_only::is_read_only_tool(name)` and `read_only::read_only_catalog()` name the tools that only
read or search — `Read`, `Grep`, `Glob`, `ReadLints`, `SemanticSearch`, in catalog order. The daemon
uses it to refuse every other tool for a read-only (project-home) session in `ExecuteTool`; see
[project-home session](../../docs/ft/daemon/project-concept.md#project-home-session).
`is_project_home_allowed_tool` is that subset plus the four project-home tools, and
`project_home_allowed_tools()` names them as `mcp__tddy-tools__*` for a claude-cli `--allowedTools`.

## Project-home tools

`project_home_tools` defines `ListProjectSessions`, `StartSession`, `ReadSessionWorktree` and
`DiffSessionWorktree` (`project_home_tool_defs`) and runs them (`execute_project_home_tool`) over a
`ProjectHomePort` the daemon implements: `list_sessions`, `start_session` and `target_records` (every
session's project, worktree, branch, base ref and activity, which
`tddy_worktree_service_rules::session_target` resolves). Target and path refusals are `is_error` outcomes
naming the reason; the role gate is the daemon's. `session_offered_catalog(is_project_home, choices)`
is the one answer to "which exec tools is this session offered" (the project-home catalog for a
project-home session, its `StartSession` schema offering the daemon's eligible hosts and recipes;
`tool_catalog()` otherwise). `api::start_session_args` holds `StartSession`'s arguments — every
`StartSessionRequest` field the New-session form can send, under its proto name — the generated schema
(`start_session_schema`, in `start_session_args/schema.rs`), the mapping onto the request (`StartSessionArgs::into_request`), and the
tables of fields the caller's context fills or the tool withholds. `project_home_diff` takes the worktree's diff
against its base over a temporary `GIT_INDEX_FILE` (`read-tree HEAD`, `add -A`, `diff --cached`), so
untracked files appear and the worktree's own index is never written; an option-shaped base ref is
refused. `ListExecTools` is in `IN_JAIL_RELAYABLE_EXEC_TOOLS`. `project_home_terminal_tools` runs `ReadSessionTerminal`: with `styles: true` its answer adds `styles` (each `StyleRun` as `{from, to}` plus only its set attributes, colours by name) and `highlighted_rows`; with `region` it answers `tddy_task::crop`'s box and echoes the region read. Without either, the answer is exactly the text-only one. JSON is built here, since `tddy-task` has no `serde`. See
[project-home tools](../../docs/ft/daemon/project-concept.md#project-home-tools).

## Project-home git tools

`project_home_git_tools`: the seven git tools a project-home session runs on another session's
worktree (`project_home_git_tool_defs`, `is_project_home_git_tool`); `execute_project_home_tool`
routes them to `execute_project_home_git_tool`, which resolves the target through the
`ProjectHomePort`, reads its `push_identity`, and runs the operation through the port's `run_git_op`.
`ReadSessionWorktree` lists and reads through the port's `worktree_files`.
`read_only::is_project_home_allowed_tool` admits the seven names. See
[project concept § Git tools](../../docs/ft/daemon/project-concept.md#git-tools).

## App debug tools

`app_debug_tools` defines the `AppDebug*` family — session tools that reach the operator's running
dashboard window, a browser tab or the Tddy Desktop webview
([app debug tools](../../docs/ft/coder/app-debug-tools.md)). The engine owns the names and schemas
only: `app_debug_tool_defs()` (`AppDebugListWindows`, `AppDebugReadLogs`, `AppDebugGetLogLevel` and
`AppDebugSetLogLevel` — n2 added the three log tools — `AppDebugEval`, n3, and `AppDebugReadState`
and `AppDebugQueryDom`, n4),
`is_app_debug_tool(name)`, `AppDebugCall` and `execute_app_debug_tool`.
Whether a session is offered the tools, and whether a call is served at all, is the daemon's gate
(`tddy-app-debug`), reached through the `AppDebugPort` trait: `offers(session_token, session_id)`
answers the offered catalog, and `call` answers an admitted call — the daemon's implementation
decides past the gate before handing the call to the port, so the port's refusal reason becomes the
tool's error message and its answer the result. The engine adds nothing to either decision.

## One catalog

`tool_catalog()` is the only exec-tool catalog in the workspace. `tddy-tools` used to hold a
hand-copied clone of it in its MCP shape, with matched guard tests in both crates paying to keep the
two in step; it now derives its `RemoteToolDef`s from this function at the single point that needs
that shape, the same way it derives the `Lsp*` tools from `tddy_lsp_executor`.

The `Lsp*` tools and `ReadLints` are answered by the executor the host registers with
`register_lsp_executor`; with none registered an `Lsp*` call is answered `no language server
available` and `ReadLints` with its no-linter note. The engine's slots are its own: a host that also
serves the tool-call relay registers the same executor there (`tddy-daemon`, `tddy-sandbox-app`).

The six `restructure_*` names are routed (`restructure_tools.rs`) to the executor registered with
`register_restructure_executor`; with none registered the answer is `no warm index available`, and
the `RemoteShell` engine refuses them as it refuses the `Lsp*` tools. The executor itself lives in
`tddy-lsp-executor`, so no index client reaches `tddy-sandbox-runner`.

The MCP shape itself — `RemoteToolDef`, `build_dynamic_tool_list`, `dynamic_tool_router`,
`dispatch_dynamic_tool` — stays in `tddy-tools`, which is the crate that speaks MCP. Putting it here
would mean `rmcp` in a crate every workspace-session host links, and `dispatch_dynamic_tool`
additionally resolves the call against the session's live agent roster, which is a `tddy-service`
concern. Advertisement is **not** filtered by that roster: a tool an agent has taken over is still
advertised and refused at dispatch, because `--allowedTools` is fixed when `claude` spawns.

## `exec_tools.ExecToolService`

The ten tools this crate defines are served at `exec_tools.ExecToolService`
(`tddy_daemon_rpc::build_exec_tool_entry`). The daemon, session rooms, LiveKit participants, local Unix socket, and
`tddy-coder`'s session participant register that entry beside the other unbundled families.
`tddy-session-tool-client` and in-jail relays call `ExecuteTool` / `StreamExecuteTool` on that
coordinate.

The `ExecToolHandler` trait, its `ExecToolServiceImpl` adapter and the entry builder live in
`tddy-daemon-rpc`, which has the trait's one implementor; `EXEC_TOOL_SERVICE` stays in this crate's
interface (`api/`). The session tool-call log is the library part
[`call-log`](call-log/README.md). `ListExecTools` maps `tool_catalog()` to proto
`ToolDef` at the wire boundary; `ListSessionToolCalls` reads the session JSONL log. The daemon's
handler is `tddy_daemon_rpc::ExecToolRpcHandler`
([tddy-daemon-rpc](../tddy-daemon-rpc/docs/architecture.md)), and the suites that drive the service
through it — `tool_call_log_acceptance.rs` among them — live in that crate.

### `ConversationWorktree`

`ExecuteToolRequest.conversation_id` names the subagent conversation a call belongs to (empty: the
session worktree, as before). `ExecToolHandler::conversation_worktree` is the typed RPC for the two
operations that are not tool calls — `Pull` hands a conversation's committed work to the session
worktree, `Remove` deletes it — and `ExecToolServiceImpl` dispatches it to the host.
`IN_JAIL_RELAYABLE_EXEC_TOOLS` names the exec-tool RPCs a jail may relay beside `ExecuteTool`; the
runner and the daemon's host bridge both read it. The mechanics are
[`tddy-subagent-worktree`](../tddy-subagent-worktree/README.md).

## Tools

| Tool | Behaviour |
|------|-----------|
| `Read` | Read a file under the worktree root. `offset` (0-based first line) and `limit` select a line window; the result is `{content, truncated, total_lines}`, where `truncated` says whether lines follow the window and `total_lines` is the file's own length. A window past end-of-file is empty rather than an error. **No default cap**: a bare `Read` returns the whole file byte for byte, trailing newline included. |
| `Write` | Create/overwrite a file under the root. |
| `StrReplace` | Exact string replacement in a file under the root. |
| `Delete` | Delete a file under the root. |
| `Grep` | ripgrep search under the root. |
| `Glob` | Glob file search under the root. |
| `Shell` | Run a shell command under the root; foreground (bounded) or background
  (`block_until_ms = 0` → registers in `TaskRegistry`, returns `job_id`). |
| `Await` | Block on / poll a background job in the `TaskRegistry`. |
| `ReadLints` | Read lint diagnostics for the worktree. |
| `SemanticSearch` | Semantic code search under the root. |

All path-resolving tools are contained: a target that resolves outside `worktree_root` is
rejected.

### The 200-line cap is not here

A subagent's reads are bounded at 200 lines, and that bound lives one layer up, in
`tddy_discovery::subagent`: the Local path applies it to bytes already in hand, and the Managed
path puts it in the request *before* the file crosses the wire, because a cap applied after the
transfer bounds the context but not the wire. The two defaults are deliberately different — this
crate decides what a tool call returns, that one decides how much of it an agent may pull into a
model context.

## Every child process is contained

`contained_shell` is the one way this crate starts a process: the blocking `Shell` path, a
background `ShellTaskBody`, `LocalShell::run`, and the helper binaries a tool spawns directly
(`Grep`'s `rg`) all go through it. A child started any other way inherits two defects that together
cost a session:

- `tokio::process::Command::output()` sets stdout and stderr but, unlike its `std` counterpart,
  leaves **stdin inherited**. Inside a jail that stdin is `tddy-sandbox-runner --stdio`'s tool-IPC
  request pipe, so a command reading standard input becomes a second reader on the daemon→jail
  channel and consumes frames meant for the runner.
- `tokio::time::timeout` only stops *waiting*. The command keeps running, and keeps reading, long
  after the caller has been told it timed out.

So a contained command gets `/dev/null` for standard input and its own **process group**, and on
overrunning its budget the whole group is signalled — `SIGTERM`, then `SIGKILL` after a short grace
— because the descendants of `( sleep 1; touch marker ) & wait` outlive the `sh` the engine
started.

## Callers

- **`tddy-daemon`** — gives the session host `session_tools()`; `tddy-daemon-rpc` registers
  `build_exec_tool_entry` on every transport and reaches the engine through those ports alone.
- **`tddy-coder`** — `CoderSessionToolExecutor` holds the session's `worktree_root` (the
  coder's `agent_working_dir`) and a per-session `tddy_task::TaskRegistry`;
  `coder_session_tool_catalog()` mirrors the shared catalog. The `ToolExecutor` seam is
  `async` to align with the engine's async `execute_tool`. See
  [Session Participant RPC & Metadata](../../docs/ft/coder/session-participant-rpc.md).

## Dependencies

`tddy-task`, `glob`, `bytes`, `serde_json`, `tokio`, `async-trait`, `log`.

## Tests

- `tests/execute_tool_acceptance.rs` — Write→Read round-trip, path-traversal rejection,
  unknown-tool honest error, catalog lists every dispatched tool.
- `tests/shell_containment_red.rs` — a command cannot read the parent's standard input, on the
  blocking path and on a background job; a command that outlives its budget leaves no descendant.
  The two stdin cases **re-exec the test binary** with fd 0 bound to an open pipe holding data:
  under the usual test harness the runner's own stdin is already at end of file, so a case running `cat`
  directly passes against the live defect.
- `tests/read_window_engine_red.rs` — the `Read` window: only the requested lines, a window
  reaching end-of-file is not `truncated`, a window past the end is empty rather than an error, and
  a bare read returns the file unchanged (which catches a lines-and-rejoin implementation dropping
  the trailing newline).
- `tests/engine_exec_tools.rs` — a `Read` and a `Shell` with an extra environment variable, run
  through the `ExecTools` port.
- `api/catalog.rs` — every catalog entry has a unique, non-empty name.
