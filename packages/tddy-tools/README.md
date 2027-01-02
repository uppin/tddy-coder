# tddy-tools

The library behind the `tddy-tools` binary an agent talks to. Three things in one executable: a CLI
of machine-readable subcommands an agent invokes over its session's toolcall socket, a Claude Code
`--permission-prompt-tool` decision engine, and an `rmcp` MCP server over stdio that routes every
tool a session can call. The binary itself is built by
[`tddy-tools-cli`](../tddy-tools-cli/README.md), which binds the LiveKit room transport; this crate
names no LiveKit crate and has no `livekit` feature.

## Quick Start

### Build
```bash
scripts/bazel-run.sh build //packages/tddy-tools-cli:all   # builds the `tddy-tools` binary
```

### Run
```bash
tddy-tools --mcp                       # MCP server over stdio
tddy-tools submit --goal red --data '…'
tddy-tools list-schemas
```

### Test
```bash
./test -p tddy-tools       # the library
./test -p tddy-tools-cli   # the suites that run the binary
```

## Architecture

`tddy-tools-cli`'s `main.rs` parses arguments, installs the room connector and dispatches into this
crate's public command modules (`cli`, `index_client`, `index_console`, `notify_cli`, `pty_relay`,
`remote_cli`, `session_hook`); `server.rs` is the MCP server. `cli.rs` dispatches the subcommands; its session-tool
listing and call (`cli/session_tools.rs`), the schema listing and changeset-context subcommands (`cli/changeset_commands.rs`) and
the relay legs, each a `#[cfg(unix)]` / `#[cfg(not(unix))]` pair (`cli/relay.rs`), are its child
modules. Almost nothing else is implemented here. Each subcommand's logic lives in the crate that
owns its domain —
`tddy_bsp::build_cli`, `tddy_code_analysis::analyze_cli`,
`tddy_code_restructuring::restructure_cli`, `tddy_workflow_recipes::schema`,
`tddy_toolcall::toolcall` — and each MCP tool's implementation likewise, in
`tddy_tool_engine`, `tddy_lsp_executor_api::api::lsp_tools` and
this crate's own `session_agents` and `subagent_runtime`, over the
subagent vocabulary of `tddy_discovery_api`. What this crate contributes is the *shape* those
things take on the wire: the clap surface, the `#[tool]` advertisement, and the router that assembles
them into one server. The six `restructure_*` tool definitions are in `restructure_tools.rs`, merged by
`PermissionServer::new` only when `TDDY_RESTRUCTURE_TOOLS` is set by the host.

What acts on the host or a session directory — the toolcall relay client (`ToolcallClient`), the
session-action engine (`SessionDirActions`) and the models adapters of `list-models` — is handed to
this library by its program: `host_ports::install_host_ports`, once at startup, and a parameter of
`run_list_models`. A use without an installation is an error. This crate names no `tddy-core`.

The crate names the interface of `tddy-tool-engine` only. The static catalog and `StartSession`'s
arguments are read from it; the other exec tools' definitions are given to it as an `AgentToolDefs`,
which `tddy-tools-cli` fills from the engine and passes to `PermissionServer`, `list-tools` and
`call-tool`. A tool added to the engine needs no edit here.

## The rule that decides what lives here

**The shape of an interface belongs to the crate that speaks that interface.** MCP shapes stay where
`rmcp` is; clap surfaces stay where arguments are parsed; stdout stays in the command modules the
`tddy-tools` binary dispatches to, never in a library the TUI links (nothing but `tddy-tools-cli` and
one dev-dependency link this crate). So the permission-decision engine, the `ServerHandler` router, the 14 `pr_*`
MCP tools' advertisement, the dynamic tool list, and `PtyRelayArgs`' twenty flags are all here — while
the PR-stack functions behind those tools, the relay behind those flags, and the exec-tool catalog
behind that list are not.

The consequence is a small crate with a wide reach: thirteen public modules over 24 `src` files,
most of them thin shapes over another crate's domain. `session_agents` is the live agent roster this
server follows and `subagent_runtime` the table of open conversations ([the roster and the
runtime](./docs/roster-and-subagent-runtime.md)). What reaches the host is handed in by the program:
`session_ports::install_session_tool_client` (the session tool client) and
`session_ports::install_defined_agents` (what opens a conversation with a defined agent). This crate
links neither `tddy-session-tool-client` nor `tddy-discovery`, only their interfaces.

## The MCP surface

A session advertises **46** tools when its host claims it serves the session-action surface
(`TDDY_SESSION_ACTION_TOOLS`), and **43** when it does not — `request_action`, `list_actions` and
`invoke_action` are the difference. A transport alone cannot answer that question: the in-jail socket
serves both a handler that implements all three and one that implements none, and the server cannot
tell them apart from the socket. Only the host knows, so only the host says.

`tests/mcp_tool_advertisement_audit.rs` pins both sets **by name** over the real `--mcp` stdio wire,
and pins the difference as a difference. A tool added to both paths keeps it green; one added to only
the claiming path fails.

Exec-catalog tools (the static `tool_catalog()` and the definitions the server is given) are registered at
construction, so any of them dispatches by name, but `tools/list` advertises one only when the daemon
admits it for this session: each listing asks `session_exec_tool_answer()`
(`src/exec_tool_admission.rs`) and keeps the exec tools in the answer. A failed ask fails `tools/list`
with an MCP error naming the reason (logged at error level), withholding every tool rather than
offering a catalog of this crate's own; with no transport configured no exec tool is admitted. Tools
outside the exec catalog are unaffected. `advertised_tools()` keeps the static answer.

## Conversation worktrees

With Managed access each conversation's subagent loop is built with its own dispatch closure, which
names the conversation: the daemon runs its calls in the conversation's worktree and each mutating
call's result carries `worktreeChange`. `subagent_end { sessionId }` (`src/subagent_end.rs`) refuses
while a turn is outstanding, pulls the conversation's work into the caller's worktree as uncommitted
changes, closes the conversation as `subagent_cancel` does, and answers `{ended, pulled}`;
`subagent_cancel` removes the worktree without pulling. A conversation whose loop runs on the daemon
has no conversation worktree, so there is nothing to pull or remove.

`subagent_resume { fromMessageId }` also takes the conversation's worktree back to the rewind point.
The `resetWorktree` boolean (default `true`; `false` rewinds the transcript only; a non-boolean is
refused by name) is read by `reset_worktree_choice` (`src/reset_worktree_choice.rs`, its own module
because `server.rs` is over the file budget). Each Managed conversation is built with a
`ConversationWorktreeResetPort` (`src/worktree_reset_port.rs`) beside its dispatch closure; it sends
`ConversationWorktree { reset }` through `tddy_session_tool_client::reset_conversation_worktree` and
maps the answer — `{"reset": {to, droppedCommits}}`, `{"reset": null}` for no worktree, or an error
body that refuses the resume. The turn outcome then carries `worktreeReset`.

Every `subagent_prompt` and `subagent_resume` first merges the caller's current files into the
conversation's worktree. Each Managed conversation is also built with a
`ConversationWorktreeSyncPort` (`src/worktree_sync_port.rs`), wired in
`subagent_config_for_conversation`; it sends `ConversationWorktree { sync }` through
`tddy_session_tool_client::sync_conversation_worktree` and maps the answer — `{"sync": {…}}` to a
merge, `{"sync": null}` to nothing merged (no worktree yet, the caller unchanged, or a recorded merge
that changed no file), `{"conflicts": [...], "moreConflicts": n}` to a conflict that refuses the turn,
and an error body (or an answer it cannot read, quoted) to a refusal. The reset and sync ports share
their answer parsing in `src/worktree_answer.rs`. The `syncWorktree` boolean on both tools (default
`true`; `false` runs the turn on the worktree as it stands; a non-boolean is refused by name) is read
by `with_sync_worktree_choice`, and its schema property written once by `sync_worktree_property`
(`src/sync_worktree_choice.rs`, `SYNC_WORKTREE_ARG`). A turn that merged something carries
`worktreeSync { commit, files, lines, paths, morePaths }` on its outcome, and the subagent got a notice
naming the changed files.

`subagent_diff { sessionId, from?, to? }` (`src/subagent_diff.rs`) is read-only and takes no lock on
the conversation, so it answers while a turn runs. It sends `ConversationWorktree { diff }` through
`tddy_session_tool_client::diff_conversation_worktree` and answers the daemon's `diff` object —
`{from, to, files, lines, diff, truncated, includesCallerChanges}`, the diff text capped at 64 KiB while the counts cover the
whole range; `includesCallerChanges` is `true` when the range spans a caller sync. An unknown
conversation, one that never wrote, and a commit the conversation does not have (a dropped one or a
sync merge included) are refused by name.

`subagent_pull { sessionId, from?, to? }` (`src/subagent_pull.rs`) takes a range of the subagent's
commits — never a caller sync's merge — into the caller's worktree while the conversation carries on; `subagent_end` takes the same
`from` / `to`. Both bounds are **inclusive** (unlike `subagent_diff`'s `from..to`), `from` defaults to
the earliest commit not yet pulled and `to` to the tip, and both send `ConversationWorktree { pull_range }`
through `tddy_session_tool_client::pull_conversation_range`, answering `{pulled: {commits, skipped, files,
lines, conflicts} | null}`. Each is refused while a turn is outstanding. The commits a conversation has
pulled are its **ledger** (`PullLedger`, `src/pull_ledger.rs`): every pull carries it so the daemon skips
what was taken, it is not persisted, and it is dropped when the conversation closes. When a rewind drops
commits that were pulled, the turn outcome's `worktreeReset` gains `droppedPulledCommits` (what was
pulled stays in the caller's worktree; nothing is un-applied).

## `restructure`

`restructure` is `tddy_code_restructuring::restructure_cli` for the command line, or the
`code_index.CodeIndexService` of a running `tddy-index-daemon` when **`TDDY_INDEX_SOCKET`** is set
(`index_client.rs`, rendered by `index_console.rs`). `load`, `unload`, `plans` and `warm` need the daemon
(`warm` loads the tree's crate graph into it and waits until it is queryable); `snapshot` stays in process
for a plan with no item anchors, and for one with item anchors is the daemon's `Snapshot` RPC, which
re-resolves them on the warm index. `--items` is read by `tddy_code_restructuring::item_anchor::parse_item_list`,
the same rule as the other front ends. The stale operations a daemon reports on `ListPlans`,
`PlanStatus` and `Check` are printed by `console::stale_operations`, the renderer the in-process CLI
uses, so the two paths read alike; `Apply` refuses a stale operation (`FailedPrecondition`) before
writing anything. See [Rust code restructuring](../../docs/ft/coder/rust-code-restructuring.md#live-plans).

## `git-ssh`

`git-ssh` is the `GIT_SSH_COMMAND` a session's agent runs git with: before ssh runs it asks the
session host (`TDDY_SOCKET`) to make the SSH key for git's destination usable — the session's owner
unlocks a locked key in their inbox, and the host loads it into the OS user's agent for the
configured lifetime — then execs `ssh -o BatchMode=yes` with git's arguments. It prints one waiting
line to stderr past a short grace, fails readably when there is no session to ask, and never holds
a passphrase or a token. With no toolcall socket (an orchestrated worker, any unmanaged local CLI
session, a target's agent) it asks the session's daemon through the own-session `SettleOwnSshKey`
call, authenticated by the `hook_token` in the session pointer — every CLI agent has one, whatever
its capabilities. A `Ready` answer may carry the `agent_socket` the host loaded the key into;
`exec_ssh` exports it as `SSH_AUTH_SOCK` for that one ssh (and leaves the variable alone when the
answer carries none). See [An agent's own git](../../docs/ft/daemon/clone-ssh-passphrase.md).

## The environment is the real interface

Twenty-one `TDDY_*` variables, `TDDY_SOCKET` read at 43 sites, are how an in-jail agent reaches its
host and how a host declares what it serves. They are not renamed — an agent inside a jail has no
other way in — and several are now read from other crates under their original spellings.
A headless coding agent is the exception: its environment carries no `TDDY_*` variable, and the
`tddy-tools` it runs finds its session through `--socket`, `--session-file`, session-naming
environment variables (`TDDY_REMOTE_SESSION_ID`, `TDDY_REMOTE_DAEMON_SOCKET`,
`TDDY_SANDBOX_TOOL_IPC`, `TDDY_SESSION_ID`, `TDDY_SOCKET`), or the nearest `.tddy/session.json` at
or above its cwd, and adopts what it found into its own environment at start-up
— see [Session resolution](./docs/session-resolution.md).
`TDDY_TOOLS_LOG_FILE` redirects `env_logger` to a file (append), so an in-jail server's logs land
where the host can read them instead of vanishing into a captured stderr.

## Testing

The test suites here test the library in process. The one suite that talks to a real child process
over its pipes, `session_tool_stdio_rpc_dispatch.rs`, and the `execute-tool-stdio-fixture` binary it
drives, are in the tests-only part [`whole/`](./whole/README.md). The 35 suites that drive the built binary from outside —
`assert_cmd` over the real `--mcp` stdio wire, or the real CLI — live in `tddy-tools-cli/tests/`,
because `cargo_bin_cmd!` resolves only in the package that builds the binary. They prove the surface
regardless of which crate implements it.

## Documentation

### Technical implementation (how)
- [Session resolution](./docs/session-resolution.md) — `--socket`, `--session-file`, session-naming environment variables, and the session pointer; `adopt_session`
- [GitHub credential](./docs/github-credential.md) — how the PR tools ask the session's host for the project account's token
- [Changesets](./docs/changesets/) — applied changeset history
- [JSON Schema embedding and validation](../tddy-workflow-recipes/docs/json-schema.md) — the schema library behind `submit` / `get-schema` / `list-schemas`

### Product requirements (what)
- [Session actions](../../docs/ft/coder/session-actions.md) — `list-actions`, `invoke-action`, `request_action`
- [GitHub pull request tools (MCP)](../../docs/ft/coder/github-pr-tools-mcp.md)
- [Sandboxed codebase mode](../../docs/ft/coder/sandboxed-codebase-mode.md) — the jail this runs inside
- [Session agent roster](../../docs/ft/daemon/session-agent-roster.md) — the roster this server follows

## Related packages
- [`tddy-session-tool-client`](../tddy-session-tool-client/README.md) — how a tool call reaches this session's daemon
- [the live agent roster and the subagent conversation runtime](./docs/roster-and-subagent-runtime.md)
- [`tddy-tool-engine`](../tddy-tool-engine/README.md) — the exec-tool catalog and its execution
- [`tddy-workflow-recipes`](../tddy-workflow-recipes/docs/workflow-schemas.md) — `goals.json`, the schemas, and the PR-stack functions
- [`tddy-toolcall`](../tddy-toolcall/README.md), [`tddy-session-actions`](../tddy-session-actions/README.md), [`tddy-agent-backend`](../tddy-agent-backend/README.md) — the toolcall wire, session actions, and the model backends, whose interfaces this crate names
- [`tddy-tools-cli`](../tddy-tools-cli/README.md) — builds the `tddy-tools` binary and wires LiveKit into it
- [`tddy-terminal-rpc`](../tddy-terminal-rpc/) — the PTY relay behind `pty-relay`
