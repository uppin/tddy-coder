# `tddy-session-split`: module layout

Split and sandboxed-codebase sessions: an agent paired with a codebase on a sandboxed checkout, with its
session room, its context read from the codebase host, and its teardown. About **3.4k production lines**
in 17 modules, none over 500. Standing findings are in [`code-issues/`](code-issues/).

The crate names no LiveKit crate. A split session's room is hosted, and its agent's join issued,
through the `SplitRoomHosting` port in
[`tddy-daemon-extensions`](../../tddy-daemon-extensions/docs/extension-ports.md#the-split-rooms-port-split_rooms);
`split_session::SplitAgentRoom::issued_by` asks it for the join (`SplitAgentJoin`) before the
`StartSession` forward, so a daemon with no room integration refuses the placement before anything
is created on the peer. `RoomPollTokenMinter` (`agent_credentials.rs`) and `HostWorktreeSnapshots` (`split_ports.rs`) implement the port
module's `SessionTokenMinter` and `RemoteSnapshotSource`.

The topic runs over `SplitSessions` (`split_ports.rs`), an owned handle over the host's split fields
(`config`, `tddy_data_dir`, `session_files`, `context_dirs`, `peer_routing`, `split_rooms`, `reachable_sessions`, `workspace_jails`,
`claude_cli_manager`, `session_tokens`, `agent_tool_sockets`), plus the agent topic's
`AgentRoster` handle and `host: Arc<dyn SplitHost>`. `SplitSessions` is `Clone` and built per call by
`DaemonSessionHost::split_sessions()` in `tddy-session-lifecycle`. `trait SplitHost: AgentHostCallbacks`
has `start_workspace_session`, `delete_session`, `session_files` and `session_agents`; the host
implements it once.

| Module | Holds |
|---|---|
| `split_ports.rs` | `SplitSessions`, `trait SplitHost`, and the alias of the agent service surface its callbacks return (`SplitSessionAgents`; the session files are `tddy-session-files/api`'s `LocalSessionFiles`). `SplitSessions::session_tokens_cloned() -> Option<SessionTokens>` lends the host's token signer (`None` on a host that signs none) to `tddy-agent-launch`, whose [token-file renewal](../../tddy-agent-launch/docs/agent-token-renewal.md) renews a local CLI session's agent token through it |
| `svc_spawn_split_agent.rs` | `spawn_split_agent(&SplitAgentStart, room, req, progress)` (the agent half of a split session; `SplitAgentStart` carries who it is for and which two halves it pairs), cut into `prepare_split_launch` (session dir, attached prompt, tool wiring, room, first changeset — handing back a `SplitLaunch`), `split_agent_launch_args`, `ensure_split_agent_alive` and `split_start_response`, with `host_split_room` (the session room over the remote checkout, through `SplitRoomHosting::host_remote_worktree`; a jailed-codebase start opens none), `split_agent_context_and_args` and `write_split_agent_metadata`, with `SplitAgentProcess<'a>`; `SplitSessions::agent_session_token_for` (`pub`) mints an agent's own credential from the verified caller — split and jailed-codebase agents, and the project-home main. After the spawn it registers the agent's `main` recording and runs the startup watch in `svc_spawn_split_agent/startup.rs` (`SplitAgentStartup` from the daemon's `spawn_startup_grace_period_ms` / `spawn_startup_poll_interval_ms`); an agent that exits inside the window fails the start with `split agent exited during startup (<outcome>): <last ≤ 20 lines, escapes stripped>`, and the caller's agent-step error path tears down the codebase half |
| `svc_paired_codebase_teardown.rs` | `delete_paired_codebase_session`: tearing down the paired codebase session through `SplitHost::delete_session`; `refuse_an_unreachable_paired_codebase`: its read-only pre-check, refusing `FAILED_PRECONDITION` a session paired with a half on another daemon while no common room is configured or joined, so `DeleteSession` refuses before it tears anything down |
| `split_claude_cli_start.rs`, `split_start.rs` | `start_split_claude_cli_session(…, cancel)` (brackets the local agent spawn with `STEP_AGENT`; races the forward against the start's `CancellationToken` and checks it again before the agent spawn, and on cancel calls `cancel_codebase_half`, which forwards `CancelTask` for the codebase host's reported task (`peer_calls::forward_cancel_task`) and tears the workspace session down under the id this daemon chose (`PeerSilent`), returning `CANCELLED`; `CodebaseHalf` names that half); `SplitStartFailure::{PeerAnswered, PeerSilent}` (from the kernel's `ForwardedStartFailure`; only `PeerSilent` keeps the orphan warning at teardown) and split-placement resolution |
| `split_forward_stream.rs` | `forward_split_start(…, task)`: the codebase half of a split start, forwarded with `forward_start_session_relaying` so the codebase host's `started`, worktree step and keep-alives reach the caller's sink; no overall deadline. The codebase host's `started` is relayed as it came (its own task id) and remembered in `CodebaseStartTask` (`reported()`) |
| `svc_split_context_from_codebase_host.rs` | the split agent's context read from the codebase host, and `PrefetchedContext`, the `ContextSource` over the bytes it fetched |
| `svc_start_sandboxed_codebase_session.rs` | a workspace start combined with `spawn_split_agent`, through `SplitHost::start_workspace_session` |
| `svc_resume_split_wiring.rs` | the split half of a resume: `resume_split_wiring` and `split_roster_from_codebase_host` (reads the roster through `SplitHost::session_agents`) |
| `svc_provision_workspace_tool_sandbox.rs` | `provision_workspace_tool_sandbox`, through the `WorkspaceJails` port (`tddy-daemon-sandbox/api`) the host installs as `SplitSessions.workspace_jails` |
| `attached_initial_prompt.rs` | `attached_initial_prompt`, over the `LaunchSessionFiles` port; the split agent and the launch topic's CLI starts call it |
| `svc_resolve_tddy_tools_path.rs` | `resolve_tddy_tools_path` and `agent_tool_socket_of(os_user)`, both on the handle; the binary is looked for, through the filesystem port, in the `TddyToolchain` that `SplitSessions.toolchain` carries (`resolve_tddy_tools_path(fs, toolchain)` is the same lookup without the handle). `agent_tool_socket_of` is `AgentToolSocketBinder::ensure_bound_blocking` (the port `SplitSessions.agent_tool_sockets` holds) for the session's OS user — the socket a split, jailed-codebase or co-located agent reports its hooks and makes its tool calls over (`TDDY_REMOTE_DAEMON_SOCKET`, the hooks' `--daemon-socket`); a user the daemon cannot give one (under the supervisor, one `users.yaml` does not map) fails the start `FAILED_PRECONDITION` naming `users.yaml`. `spawn_split_agent`, `resume_split_wiring` and `start_sandboxed_codebase_session` take the `os_user` for it |
| `coding_agent_wiring.rs` | `CodingAgentToolHost { config, toolchain, fs, tddy_data_dir, agent_tool_sockets, tokens }::tool_server(session_id, os_user, caller_token)`: a managed ACP agent's `tddy-tools --mcp` server and its `TDDY_REMOTE_*` env, reaching the daemon over `os_user`'s agent-tool socket (`ensure_bound_blocking`, since the tool-server resolver is synchronous) |
| `service_util.rs` | the helpers several start, resume and spawn paths share. `supervised_shell_for_user` answers another OS user's shell on a supervised host, from the `UserShells` port `tddy-daemon` installs with `set_user_shells` |
| `workspace_session.rs` | `workspace_sandbox_spec`, which sandbox provisioning and the jail rebuild both call, and the workspace session's own `.session.yaml` reads |
| `split_session.rs`, `agent_argv.rs`, `agent_credentials.rs` | split-session start; native-tool constants, roster withdrawals and `split_claude_extra_args`. The split agent's spec is read from the host's registry, operator overrides included: `split_agent_spec(&CodingAgentRegistry)` (`SplitSessions.coding_agents`) resolves it once per call and every renderer takes the spec. `split_claude_extra_args(spec, session_dir, tddy_tools_path, tool_server_env, withdrawals)` (built from `host_variant_args` and `split_denied_tools`) takes the spec's `host_agent` variant (`--strict-mcp-config --setting-sources user`, the natives withdrawn through `tool_deny`), then the slots, with the roster's withdrawals added to `--disallowedTools` without repeats; it registers `tddy-tools --mcp` with `tool_server_env` — the `TDDY_REMOTE_*` transport and the roster seed — so the agent process itself carries no `TDDY_*` variable. `split_session_pointer(remote, context_dir, session_dir)` builds the `session.json` the agent's context dir holds while it runs (the same transport by variable name, owned by this daemon, no socket); `SplitAgentWiring.session_pointer` carries it. `SplitSessionPointers` (`split_ports.rs`) is the port that places it as `<context_dir>/session.json` plus `<session_dir>/bin/tddy-tools` on the split agent's `PATH`, returning the exit hook that removes both, and `remove`s them when a spawn fails after placing; `tddy-agent-launch::split_session_pointers::HostSplitSessionPointers` implements it with the generic launch's helpers. No pointer is ever written into a worktree. The resume places the pointer its wiring was re-derived with, and refuses a split session whose wiring carries none. `NATIVE_FILESYSTEM_TOOLS` is pinned equal to the variant's `withdraw_native` by a test; the token TTL, `mint_agent_session_token`, `verified_caller` (refuses as "cannot sign for the caller") and `RoomPollTokenMinter` |
| `svc_split_agent_metadata.rs` | `write_split_agent_metadata`: the split agent's `.session.yaml` once it has spawned |

## `service_util.rs`

Each of these is the one definition several start, resume and spawn paths call: `find_registered_project`
and `project_repo_root` (the project registered for an OS user, and its checkout, refused if missing);
`starting_session_metadata`; `write_initial_changeset` (the filesystem port, the session directory and an `InitialChangeset`); `create_session_worktree` (cut under the spawn
deadline); `index_session_worktree` (asks the `SemanticIndexer` it is handed (`//packages/tddy-semantic-index/api`), blocks until the
index is terminal and answers the database's path; a missing embedder or failed index is an error, with no unindexed fallback); `spawn_blocking_with_timeout` and `await_supervised_with_timeout`
(public, for the RPC handlers above the wiring crate); `push_new_branch_to_origin_if_requested` (it and `create_session_worktree` take the git program and the filesystem port as `WorktreePorts`);
`resume_agent_and_recipe`; and `write_claude_hooks_settings`. A split agent's `claude` binary is
`SplitSessions.claude_binary` — the host's `claude` coding agent as it resolves on that host, refused
when found nowhere (`#agent-tools` 19/19) — so the interactive and sandboxed paths never pick
differently. The "trim, and treat empty as unset" conversion is `tddy_daemon_kernel_api::api::trim_to_option`.

## Edges

`tddy-session-split` depends on `tddy-cli-sessions`, `tddy-session-agents`, `tddy-session-files/api`,
`tddy-session-activity`, the daemon kernel's `:api`, config and privilege libraries, `tddy-daemon-livekit` and `tddy-daemon-sandbox` among the
receivers. It does not depend on `tddy-agent-launch` (that crate depends on it) or on
`tddy-session-lifecycle`.

## The split agent's environment

`svc_spawn_split_agent::split_agent_pty` holds `spawn_split_agent_pty` and `SplitAgentPty`: the split
agent's PTY starts from the registry's computed agent env (`AgentEnvBase::agent_env` over the spec's
`pass_env`), spawned on `PtyEnvBase::Cleared`, so no daemon variable outside the base set, the spec's
`pass_env` and what the launch sets reaches the agent. Test:
`split_agent_pty_tests.rs::the_split_agents_pty_sees_no_unlisted_daemon_variable`.