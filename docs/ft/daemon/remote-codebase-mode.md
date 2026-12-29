# Remote-Codebase Mode

> User-facing note: this mechanism is presented to users as **managed-codebase mode** (see
> [managed-codebase-subagents.md](../coder/managed-codebase-subagents.md), which also adds
> pluggable discovery subagents on top of it). The identifiers, RPCs, and env vars documented
> below (`RemoteToolEnv`, `TDDY_REMOTE_*`, `ExecuteTool`, etc.) keep their existing names for wire
> stability — only the prose a human/agent reads was renamed.

## Summary

Remote-codebase mode lets `tddy-coder` run an agent against a codebase hosted on a **remote
`tddy-daemon`**, without requiring a local checkout. The agent runs locally (inside `claude`), but
every file read, write, grep, glob, shell command, and semantic search is executed by the remote
daemon against a real git worktree. The agent never touches the local filesystem for code ops.

The key architectural pieces:

1. **Remote daemon — workspace session + tool execution engine**: a new `session_type:"workspace"`
   creates a git worktree with no PTY or agent. Two new RPCs — `ExecuteTool` and `ListExecTools` —
   let callers run cursor-compatible file/shell tools against the worktree and discover the tool catalog.
2. **Local relay daemon (`tddy-daemon --relay`)**: a lightweight, lazily-started, single-instance
   `tddy-daemon` that runs locally, joins the LiveKit common room, and forwards RPCs to the remote
   daemon peer. It holds the persistent LiveKit connection across many short-lived `claude` invocations
   and self-stops after an idle timeout.
3. **`tddy-tools` dynamic MCP proxy**: the agent's `tddy-tools --mcp` server discovers the tool catalog
   from the relay at startup via `ListExecTools` and re-exposes those tools as `mcp__tddy-tools__*`
   entries, with no hardcoded remote-tool list. Each tool call is forwarded through the relay to the
   remote daemon via `ExecuteTool`.
4. **`tddy-coder` remote mode**: shells out to `tddy-tools remote …` subcommands for session
   bootstrap, context sync, and tool-name discovery; the agent's working directory is a read-only
   temp dir with synced CLAUDE.md/AGENTS.md/skills and an appended "remote codebase" notice.
5. **The codebase host's connection is watched**: when the codebase daemon stops answering, the
   split session's own `codebase_connection` activity says `disconnected` (with the host and the
   reason) and its agent is told to stop touching the repository; when it answers again — and on
   first establishment — it says `connected`. No flapping: a host that returns inside the
   debounce (15 s) announces nothing.

## User Story

As a developer, I want to start a `tddy-coder` session against a remote codebase (managed by a
remote `tddy-daemon`) so that my agent can plan, read, write, and test code in a remote git worktree
— without checking out the repository locally.

## Acceptance Criteria

### Remote daemon: workspace session

1. `StartSession` with `session_type:"workspace"` and a valid `project_id` creates a git worktree
   (branch from base), writes `.session.yaml` with `session_type: workspace` and a `repo_path`,
   and returns a `session_id`. **No PTY is spawned; no agent process is started.**
2. `ConnectSession` and `ResumeSession` against a workspace session return empty LiveKit credentials
   (the workspace has no terminal to connect to).
3. `DeleteSession` for a workspace session removes the session directory and the worktree.
   **Not true as shipped** — `session_deletion.rs` gated worktree removal on
   `session_type == "claude-cli"`, so a workspace session kept both its worktree and its
   `git worktree` registration. Corrected by
   [Remote Managed Worktree](remote-managed-worktree.md), which needs it: a split session would
   otherwise leak a checkout on the codebase host on every delete. `cursor-cli` still leaks the
   same way (`docs/dev/TODO.md`). Treat the remaining criteria here as claims to verify against
   the code, not as guarantees.

### Workspace placement

A `workspace` session runs in one of four placements, resolved from the start request before
anything of the session exists:

- **A new worktree** (the default): the project's `project_id` is required, the branch workflow
  resolves from the request's branch fields, and the worktree is cut on this host.
- **A worktree on the target**: with `target` (ssh or coder) and no `repo_path`, the worktree is
  cut on the target through the same remote cut an agent session's target start uses — the shell
  the target login gets, the remote `repo_path` and the `owner_subject` recorded with the session.
  Deleting the session removes the worktree there. The refusals are the CLI ones: sandbox,
  `managed_codebase`, split placement and `ssh_config_host`.
- **An adopted directory**: `repo_path` names a directory of this host, which must exist and be a
  directory; the session runs in it as-is. It records the directory as its `repo_path` and no
  worktree of its own, so close and delete never remove it. `project_id` is optional, and the
  branch fields are refused INVALID_ARGUMENT, naming the field.
- **The home directory**: `home_directory` puts the session in the OS user's home directory on the
  serving host, or — with `target` — in the target login's home directory on that machine,
  probed through its shell. `project_id` is optional. It is refused INVALID_ARGUMENT, naming the
  field, together with `repo_path`, any branch field, or any `session_type` other than
  `workspace`. Close and delete never remove the directory.

A `workspace` session is never held back by the [primary-checkout
claim](project-concept.md#the-primary-checkout-claim) and never holds it.

### Remote daemon: tool execution

4. `ListExecTools` returns a list of `ToolDef` records — one per supported tool — each with a non-empty
   `name`, `description`, and a valid JSON Schema in `input_schema_json`.
5. `ExecuteTool` with `tool_name:"Read"` and a valid path returns the file contents as
   `result_json:{content:"...", truncated, total_lines}`. `is_error` is false. `Read` honours the
   `offset` (0-based first line) and `limit` (greatest number of lines) it advertises: a window is
   exactly the lines asked for, `truncated` says whether further lines follow it, and `total_lines`
   is the file's own length rather than the window's. A window starting past the last line is empty
   rather than an error, so a caller paging forward can tell running off the end from a failed
   read. A `Read` with **no** window returns the whole file byte for byte, trailing newline
   included — the engine applies no default cap, because narrowing a bare `Read` would silently
   truncate for every caller that has ever issued one.
6. `ExecuteTool` with `tool_name:"Write"` creates or overwrites a file in the worktree. A subsequent
   `ExecuteTool("Read")` on the same path returns the written content.
7. `ExecuteTool` with a path that escapes the worktree root (e.g. `../../etc/passwd`) returns an
   RPC error with `permission_denied` status — not an `is_error` tool result.
8. `ExecuteTool` with an unknown `tool_name` returns `is_error:true` and a descriptive `error_message`,
   not an RPC error.
9. `ExecuteTool` with `tool_name:"Shell"` and `block_until_ms:0` (background) returns immediately
   with a non-empty `job_id` and `job_running:true`.
10. `ExecuteTool` with `tool_name:"Await"` and the `job_id` from criterion 9 blocks until the
    background shell completes and returns the exit code.

### Remote daemon: connect-by-id

11. `ExecuteTool` against the `session_id` of an existing `claude-cli` session (which has a real
    `repo_path`) executes the tool against that session's worktree — not just `workspace` sessions.

### Local relay daemon (`tddy-daemon --relay`)

12. `tddy-daemon --relay` starts with a config that has **no** `web_bundle_path` and an empty `users`
    list; the daemon starts successfully and binds its Connect HTTP port.
13. An `ExecuteTool` call to the relay daemon, where `daemon_instance_id` matches a remote peer on the
    LiveKit common room, is forwarded to the remote daemon and returns the same result as calling the
    remote daemon directly.
14. The relay daemon shuts down gracefully after `idle_timeout_secs` of no RPC activity.

### tddy-tools dynamic MCP proxy

15. With `TDDY_REMOTE_*` set — in its environment, or adopted from the `remote` map of the session
    pointer it finds at or above its cwd (a headless Codex conversation's, in the conversation
    directory) — and a running relay daemon, `tddy-tools --mcp` reports a
    `tools/list` result that includes `approval_prompt`, `github_create_pull_request`, and
    `github_update_pull_request` (static) **plus** exactly the tools returned by `ListExecTools` —
    no extra tools, no hardcoded remote-tool names.
16. The tddy-tools-side exec-tool catalog (`exec_tool_catalog()`) is a static list mirroring the
    daemon's `tool_catalog()`; a test (`exec_tool_catalog_names_match_workspace_exec_tool_names`)
    guards against the two drifting apart, but a daemon-side catalog rename requires a matching
    manual update in `tddy-tools` — there is no live catalog fetch over either transport
    (`SandboxIpc` has no such message type; it was deliberately scoped out for `DaemonHttp` too).
17. A `call_tool` request for `approval_prompt`, `github_create_pull_request`, or
    `github_update_pull_request` is handled locally (no relay call made).
18. A `call_tool` request for a dynamically-discovered tool name is forwarded to the relay via
    `ExecuteTool` and the `result_json` is returned as the tool result.
19. If `TDDY_REMOTE_*` env vars are not set, `list_tools` returns only the static tools; dynamic
    `call_tool` requests return an error result explaining that remote env is not configured.

### tddy-tools lazy relay lifecycle

20. When `tddy-tools remote start-session` is invoked and no relay daemon is running, the relay daemon
    is started automatically (lazily) and the discovery file `~/.tddy/relay/daemon.json` is created.
21. A second invocation of `tddy-tools remote …` while the relay is already running reuses the same
    relay daemon (same port; no second process started).
22. The relay daemon process survives `tddy-tools` exit; the discovery file remains valid.

### tddy-coder remote mode

23. `tddy-coder --remote --project-id <id> --recipe free-prompting` starts successfully: the relay
    daemon is lazily started, a workspace session is created, context is synced, and the agent is
    invoked.
24. The agent's working directory is a read-only temporary directory. CLAUDE.md (if present in the
    remote repo) is present locally and contains the remote-codebase appendix.
25. The agent's `--allowedTools` list contains `mcp__tddy-tools__<each discovered tool>` and
    `AskUserQuestion`, and **does not contain** `Read`, `Write`, `Edit`, `Glob`, `Grep`, or any bare
    `Bash(...)` pattern.
26. If the agent attempts to call a native file tool (e.g. `Write`), the permission server denies it
    with a message pointing to the `mcp__tddy-tools__*` alternatives.
27. `tddy-coder --remote --session-id <id>` connects to an existing session rather than creating a new
    workspace session.
28. `tddy-coder --remote --resume-from <id>` resumes an existing remote session.

## Local sandbox sibling (darwin, same host)

**Darwin-sandboxed Claude CLI sessions** apply the same *remote codebase* tool model locally:
the agent runs inside a macOS Seatbelt jail and accesses the host git worktree only via
`mcp__tddy-tools__*` calls on a host-initiated gRPC **`SessionChannel`**. There is no LiveKit
relay and no remote daemon — loopback gRPC only, no auth on the sandbox path.

Reuse from this feature area:

- `build_remote_allowlist` / read-only context dir with `REMOTE_APPENDIX`
- `tool_engine::execute_tool` against the host worktree
- Workspace exec tool catalog (`ListExecTools` shapes)

Entry point: `StartSession` with `session_type:"claude-cli"` and `sandbox:true`.
Details: [claude-cli-session.md](claude-cli-session.md#sandbox-mode).

**Cursor Agent CLI** uses the same proxied-tools model when `session_type:"cursor-cli"` and `sandbox:true`:
the `agent` binary runs in a Seatbelt (macOS) or cgroups+namespaces (Linux) jail, reaches the host worktree only via
`mcp__tddy-tools__*`, and egresses through the same `SessionChannel` HTTPS_PROXY tunnel. MCP config is written to
`$HOME/.cursor/mcp.json` inside the jail; headless approval flags (`--approve-mcps`, `--force`, `--trust`) are not
injected by tddy — pass them explicitly when using print mode.

Details: [cursor-cli-session.md](cursor-cli-session.md#sandbox-mode).

**What else a jailed agent may reach.** Besides `exec_tools.ExecToolService/ExecuteTool`, the runner
forwards exactly six roster and conversation operations to the facilitating daemon over the
`SessionChannel` — `StreamSessionAgents`, `OpenAgentConversation`, `PromptAgentConversation`,
`ResumeAgentConversation`, `CancelAgentConversation` and `ReportAgentConversationState`, addressed
at `session_agents.SessionAgentService` (see [session-agent-roster.md](session-agent-roster.md)).
Any other `(service, method)` pair is refused at the jail boundary with `not_found`. The jail side
(`packages/tddy-sandbox-runner/src/runner.rs`) reads the set from
`tddy_service::session_agents::IN_JAIL_RELAYABLE` rather than repeating the strings, because an
allowlist that no longer names the served coordinate fails **closed** — silently, at runtime.

`ResumeAgentConversation` is in the set because a conversation an in-jail `tddy-tools` opened over
this relay is one it must also be able to continue; without the entry every jailed conversation
could be started and never carried on. What the entry costs, stated exactly: it reaches the same
code path as `PromptAgentConversation` under the same authentication, so it opens no route weaker
than one already open. It is **not** the case that a caller is confined to its own session's
conversations — the session token resolves to an OS user and is never cross-checked against the
`session_id`, and a conversation is looked up in a host-global map keyed on its id alone. That gap
is pre-existing (`Prompt` and `Cancel` were already relayable through it) and is recorded in
[`docs/dev/todo/2026-09-26-a-conversation-id-is-not-bound-to-the-session-that-opened-it.md`](../../dev/todo/2026-09-26-a-conversation-id-is-not-bound-to-the-session-that-opened-it.md).
What resume genuinely adds over prompt is a **destructive write** rather than one more turn:
`from_message_id` truncates a transcript and `correction` injects into it.

## Workspace tool sandbox (`session_type:"workspace"`, `sandbox:true`)

The sibling above confines **the agent** and lets it reach the host worktree by asking the host to
run each tool for it. This one is the other half: it confines **tool execution itself**, on the
daemon that holds the worktree.

A `workspace` session started with `sandbox = true` gets a per-session jail rooted at
`<session_dir>/sandbox`, with the session's worktree mounted read-write and nothing else of that
host inside it. Every exec tool the daemon serves for that session runs in the jail.

| | Confines | Tool runs | Entry point |
|---|---|---|---|
| Local sandbox sibling | the agent process | on the host worktree, unconfined | `claude-cli` + `sandbox` |
| **Workspace tool sandbox** | **each tool call** | **inside the jail** | **`workspace` + `sandbox`** |

**Why it exists.** The tool engine bounds a path to the worktree; it does not bound a `Shell`. On a
co-located session the agent's own jail covers that gap. Once the codebase moves to another daemon
the agent's jail is on a host with no repository, so on the host that *has* the repository nothing
bounds anything. Confining the codebase-side tool path is what lets an agent stay unsandboxed
somewhere else while repo-side work stays inside a declared boundary.

**Scope.** This is a property of `session_type:"workspace"` alone. `claude-cli` and `cursor-cli`
sandbox semantics are unchanged, and a `workspace` session started without `sandbox` still runs its
tools directly on the host worktree.

### Behavior

1. `sandbox: Some(true)` is persisted in the workspace `.session.yaml`.
2. The jail is provisioned **after** the worktree is cut, the roster is seeded and — when
   `semantic_index = true` — the index is built. Indexing reads the host worktree, so it runs
   before the jail exists rather than through it.
3. `ExecuteTool`, `StreamExecuteTool` and roster agents' `local_agent_codebase_access` all reach
   the jail, because all three dispatch through `run_exec_tool_locally`.
4. Host → jail tool calls travel on the existing `SessionChannel` as `in_jail_tool_request` /
   `in_jail_tool_response`; the runner executes them against the worktree as mounted inside the
   jail, so the boundary enforced is the kernel's.
5. A platform with no sandbox backend is refused with `failed_precondition`, and a jail that will
   not provision leaves no session behind. **Neither falls back to direct host execution** — a
   session that came up unconfined is indistinguishable from the one that was asked for.
6. A tool call sent into the jail comes back as one of **two outcomes, not one**: the tool *ran*
   inside the jail and this is what it answered — `is_error` included, which is a tool result like
   any other and says nothing about the jail — or the call **never reached a tool**, because the
   jail could not be spoken to or did not answer within the in-jail deadline.
7. A call that never reached a tool leaves the jail unusable, so the jail is torn down,
   re-provisioned, and that call retried **exactly once**. A tool that ran and exited non-zero
   never triggers a rebuild. A second transport failure in the freshly spawned replacement is
   reported to the caller rather than retried again: a host that cannot keep one runner alive will
   not keep the third alive either.
8. **Neither the rebuild nor its failure is a route onto the host worktree.** A jail that cannot be
   rebuilt, and a replacement that dies the same way, answer with the failure. The distinction
   between the two outcomes exists for exactly one decision — whether to rebuild — and for no
   other.

9. **`Grep` runs a declared tool.** At each jail start, before the jail tree is created, the
   provisioner loads the built-in tools plus `<tddyhome>/tools` and resolves `rg` against the
   daemon's process. A bad tool file, or a host that cannot resolve `rg`, refuses the jail as an
   invalid spec naming the tool and what was searched — `Grep` never fails per call with
   `spawn failed`. The jail gets `rg` as one executable file on a jail-local `PATH` entry, not its
   directory. See [Sandbox builder § Declared tools](../coder/sandbox-builder.md#declared-tools).

**What the retry can cost, stated plainly.** A transport failure says the *answer* did not come
back; it does not say the tool did not run. A mutating call retried in a rebuilt jail can therefore
execute twice. That is an accepted risk rather than an oversight, recorded in
[`docs/dev/todo/2026-09-26-a-jail-rebuild-can-re-run-a-tool-call-that-already-executed.md`](../../dev/todo/2026-09-26-a-jail-rebuild-can-re-run-a-tool-call-that-already-executed.md);
the alternative is a session that cannot run another tool for the life of the daemon.

**What the rebuild does not add.** Jail death is still discovered per call rather than watched for
— there is no `child.wait()` observer and no backoff — and the seam is proven with a test double
rather than a real runner, because the real-jail suite runs on no CI machine
([`2026-09-12`](../../dev/todo/2026-09-12-the-in-jail-conversation-suite-runs-nowhere.md)). §2 of
[`2026-09-15`](../../dev/todo/2026-09-15-the-daemon-orphans-its-sandbox-children-on-shutdown.md) is
partly closed by the restart policy above; its shutdown half is untouched.

Split placement (`codebase_daemon_instance_id` together with `sandbox`) is still refused; see
[remote-managed-worktree.md](remote-managed-worktree.md) § What a split session cannot also ask
for. This section is the primitive that refusal is waiting on, not its removal.

## Coding subagents on the codebase host

A main agent in remote-codebase mode can hand work to **coding subagents that run on the codebase
host**, against the workspace session's worktree — where the files, the toolchain and the build cache
are — rather than on the main agent's machine, which has no checkout.

```
laptop: main agent ─MCP─ tddy-tools --mcp ─HTTP─ relay ─LiveKit─ codebase daemon
                                                     SessionAgentService ─► workspace roster ─► coding agent
                                                                                           (workspace worktree, session user)
```

### Opting in

`tddy-tools remote start-session --agent <name@codebase-daemon>` (repeatable) sends each agent as a
`StartSessionRequest.specialized_agents` entry on the `workspace` session. A workspace session started
without any has no roster and no `subagent_*` tools.

### Who may be on a workspace roster

A workspace session's roster holds `coding_agent` entries **owned by the daemon serving it**, and no
others. A `model` agent, or a coding agent another daemon owns, is refused with `invalid_argument`
naming the entry (`tddy_session_agents::workspace_roster::workspace_roster_admits`). The seed is
resolved and admitted **before** anything of the session is written, so a refused entry leaves no
session behind.

Admission applies when the start carries no `split_agent`. A split start (remote-managed worktree) and
the jailed-codebase start that carries the same placement are exempt: their roster already lives on the
agent daemon ([Remote Managed Worktree](remote-managed-worktree.md)). A clone start
(`agent_clone`) seeds no roster.

### The relay carries the roster and conversations

`tddy-tools --mcp` in this mode reaches the relay over the `DaemonHttp` transport
(`TDDY_REMOTE_DAEMON_URL`). That transport is a full Connect client of the relay's `/rpc` mount
(`tddy_session_tool_client::daemon_http_rpc::DaemonHttpRpcClient`): unary calls as `application/proto`,
server streams as enveloped `application/connect+proto`. Over it ride:

- `StreamSessionAgents` — the roster stream, so the `subagent_*` tools are advertised once the roster
  is not empty;
- the conversation RPCs (open, prompt, resume, await, cancel) through `AgentConversationLink`;
- `ConversationWorktree` (diff, pull, reset, …) for `clone` placement;
- `ExecuteTool` and `ListExecTools`.

The relay needs no forward of its own for these: it is an ordinary daemon whose peer routing forwards
each request to the daemon its `daemon_instance_id` names.

Every request on this wire, and every `tddy-tools remote` subcommand's request, is **protobuf** — the
encoding the daemon's `/rpc` mount decodes with the method's generated request type. A
`ConversationWorktree` reply whose `result_json` is empty is an error (`the reply carries no
result_json`) on every conversation transport, since the daemon always answers with a non-empty JSON
document.

`tddy-tools remote` prints each answer as canonical proto3 JSON: camelCase keys, proto3 defaults
omitted.

### Where the agent runs

The codebase daemon launches the coding agent exactly as for a local session: as the workspace
session's OS user, under managed confinement, on the workspace worktree. With `clone` placement it
runs on the per-conversation worktree the codebase daemon serves for the conversation
(`<worktree>/tmp/subagent-worktrees/<conversation_id>`), opened locally on that daemon; diff and pull
travel back over the hop.

### Verification and known gaps

| What | Proven by |
|---|---|
| `--agent` reaches `StartSession` as `specialized_agents` on a `workspace` session | `packages/tddy-tools-cli/tests/remote_wire_protobuf_acceptance.rs`, `remote_cli_subcommand_acceptance.rs` |
| Workspace roster admission, refusal naming the entry, no session left behind | `packages/tddy-session-agents/tests/workspace_roster_admission.rs`, `packages/tddy-session-lifecycle/tests/workspace_seed_admission_integration.rs` |
| `DaemonHttpRpcClient` framing and error mapping | `packages/tddy-session-tool-client/tests/daemon_http_rpc_acceptance.rs` |
| `ExecuteTool`, `ListExecTools` and `ConversationWorktree` speak protobuf to the daemon's `/rpc` mount (`connect_router` over the generated handlers, a recording service behind them) | `packages/tddy-session-tool-client/tests/{execute_tool,list_exec_tools,conversation_reply}_protobuf_acceptance.rs` |
| The roster stream opens over `DaemonHttp` against the daemon's `/rpc` mount | `packages/tddy-daemon-rpc/whole/wiring-tests/tests/roster_stream_over_daemon_http_integration.rs` |
| The conversation link opens over the relay transport | `packages/tddy-tools/tests/relay_conversation_link_acceptance.rs` |
| `clone` placement on a workspace session; diff and pull through the relay's HTTP endpoint reach the codebase host | `packages/tddy-daemon-rpc/tests/remote_codebase_clone_placement_acceptance.rs` — relay and codebase host in **one process**, an in-process forwarder standing in for the LiveKit hop |

**Known gap — the two-daemon LiveKit suite is NOT RUN.** No test joins a relay and a codebase daemon
through a real LiveKit room. The real hop, the two-daemon handshake, and prompt / await / permission
resume / cancel of a conversation through the relay end to end are therefore unverified, as is the
`subagent_*` tool advertisement over the HTTP relay (the roster-before-tool-list test uses the UDS
transport). Recorded in
[`docs/dev/todo/2026-10-25-remote-codebase-two-daemon-suite-not-run.md`](../../dev/todo/2026-10-25-remote-codebase-two-daemon-suite-not-run.md).

## Extension: placing the codebase on another daemon

This document assumes the worktree lives on whichever daemon the caller addressed.
[Remote Managed Worktree](remote-managed-worktree.md) splits that: a session names a
`codebase_daemon_instance_id` separate from the daemon running its agent, and `tddy-tools` reaches
the remote worktree over LiveKit RPC rather than through a local relay. It also supersedes the "no
web UI" non-goal below, for `claude-cli` sessions only.

Note that the CLI entry point described in criteria 23–28 (`tddy-coder --remote`) **is not
implemented**: `run.rs` contacts the relay and then bails with "full session bootstrap is not yet
implemented". See `docs/dev/TODO.md`.

## Non-goals (out of scope)

- Web UI support for remote sessions (no new web screens; operators use the CLI).
  *Superseded for `claude-cli` by [Remote Managed Worktree](remote-managed-worktree.md).*
- Full semantic code indexing with embeddings for `SemanticSearch` (v1 ships a ripgrep-backed fallback).
- Real LSP diagnostics for `ReadLints` (v1 ships a minimal stub: empty result with a note, or
  `cargo clippy --message-format=json` if a `Cargo.toml` exists).
- Multi-hop forwarding (relay→remote via a chain of intermediate daemons).
- Cross-daemon `ExecuteTool` forwarding from the relay daemon itself (the relay forwards to one named
  remote peer; the remote executes locally).
- Recipes other than `free-prompting` in remote mode (v1 restriction).
- Web-bundle serving from the relay daemon (`--relay` skips `web_bundle_path`).
