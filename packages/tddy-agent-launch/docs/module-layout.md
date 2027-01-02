# `tddy-agent-launch`: module layout

The agent launch: how a session starts, resumes and relaunches, and how a started session spawns children.
The crate holds the topic code of what the daemon runs as `session.SessionService`'s start, resume, list,
connect, signal and delete handlers; `tddy-session-lifecycle` wires it to the host
([module-layout](../../tddy-session-lifecycle/docs/module-layout.md)) and re-exports it at the old
`tddy_session_lifecycle::…` paths.

About **9.5k production lines** in the crate's modules, under the 10k receiver budget. No production file is over 500 (by the count to the first `#[cfg(test)]`):
`remote_agent_launch.rs` is a module whose startup wait, window and settled output live in
`remote_agent_launch/startup.rs`, whose target resolution and proto conversions live in
`remote_agent_launch/target.rs`, and whose launch plan and the files it writes on the target
(`plan_the_launch`, the slot files, and `write_rendered_session_files`, which copies an argv file of
this host's session directory into the worktree's `.tddy/` there and rewrites the argument) live in
`remote_agent_launch/session_files.rs`. A **tab** on a target (`#session-liveness` 6/8) is
`remote_agent_launch/target_tab.rs`: `launch_tab_on_target(manager, session_id, terminal_id, TargetTab)` and
`target_shell_tab_command(worktree)` (`cd '<wt>' && exec "${SHELL:-/bin/sh}" -l`, the login's own environment, not
`target_login_exec`'s `env -i`). It reaches the target first with `cd '<wt>'` through the port, so an unreachable
target fails the tab before anything is registered; it writes no pid file, places no pointer, waits for no startup
window and never stops the session. It shares `transport_client` with `launch_on_target`, which it does not edit.
An **agent** tab on a target (`#session-liveness` 8/8) is `remote_agent_launch/target_agent_tab.rs`:
`launch_agent_tab_on_target(manager, session_id, terminal_id, TargetTab, &TargetAgentTab { kind, argv, env })`
reaches the worktree and registers the client through the two steps `target_tab.rs` shares with the shell tab
(`reach_the_worktree`, `spawn_tab_client`), writes any session-directory file the argv names into the worktree's
`.tddy/` on the target (`write_rendered_session_files`, over a `SessionFilesPlace`), and runs
`cd '<wt>' && <target_login_exec(argv, env)>` — the agent's bare command under `env -i` with exactly the tab's
environment. With `tmux_session` it runs `remote_agent_launch/target_tmux_tab.rs`'s
`target_agent_tmux_tab_command` instead (the dropped client waited out first
(`wait_for_dropped_clients_fragment`), create detached, clipboard forwarding enabled on the session,
then attach as a `-T clipboard` client); the main's post-start enablement is
`enable_target_tmux_clipboard` (`_logged`: a refusal is logged, not fatal).
Before it spawns, the target's login shell is asked for the agent's bare command (`remote_agent_launch/agent_probe.rs`:
`probe_agent_on_target(shell, worktree, command)`, one call, `command -v` quoted with `tddy_core::ssh_exec::shell_single_quote`;
non-zero is `RemoteLaunchError::AgentNotOnTarget { command }`; `#tab-hardening` 1/4). Every target tab's failed launch
maps to one status through `remote_agent_launch/tab_launch_status.rs` (`tab_launch_status`: `Shell` and `Trust(Shell)`
`UNAVAILABLE`, `Spawn` `INTERNAL`, the rest `FAILED_PRECONDITION`).
`launch_on_target` spawns the session's local PTY (the transport's client) on a cleared environment
carrying the transport's credentials, `SSH_AUTH_SOCK` and the daemon's own `PATH`, so a bare `coder` or
`ssh` resolves; the agent's environment still travels inside the remote command.
The remote command is `cd '<worktree>' && mkdir -p .tddy/agents && printf %s "$$" > '.tddy/agents/<session id>.pid' && <target_login_exec>`
— the pid file is the session's own (`remote_agent_pid_file(session_id)`), so agents sharing a worktree
never overwrite each other's; `launch_on_target` clears only that file before it starts
(`clear_the_agent_pid_file`), and `wait_for_agent_start` and `record_remote_owner` read it by session id.
The local PTY is spawned through `CliSessionManager::spawn_rendered_client_main` with the transport's
`InteractiveExit` as a `tddy_pty::ExitCodeInOutput`, so the terminal's status is the agent's even when
the client exits with a constant code (Coder's 1).
In the remote command, `target_login_exec(argv, env)` `exec`s the target's login shell (`"${SHELL:-/bin/sh}" -lc`), which `exec`s
`env -i HOME="$HOME" PATH="$PATH" TMPDIR="${TMPDIR:-/tmp}"` (expanded **on the target**), then exactly the
spec's explicit `env` — a launch `PATH` (the session `bin` dir) keeping its entries first with the
target login's own `PATH` behind it (`PATH='<bin>':"$PATH"`) — then the spec's **bare command**
(`plan_the_launch` renders with `tool.binary = tool.command`, no node launcher, and binds the
`on_target` flag a spec may render on — Cursor's `--trust`). `target_agent_one_shot` is the same form for a one-shot such as Cursor's
`create-chat`. `RemoteLaunch.clone_root` (from `clone_root_of_worktree(worktree, session_id)`, the
`<root>/.worktrees/<session id>` layout; any other is `None`) lets a start whose spec's hooks adapter is
Claude's run `target_trust::pre_trust_clone_root` first: probe `$HOME`, read `~/.claude.json` (absent is
`{}`), set `projects["<clone root>"].hasTrustDialogAccepted` and add every `.mcp.json` server to
`disabledMcpjsonServers` (removing it from `enabledMcpjsonServers`), and write it `OwnerOnly` only when it
changed. A failure is `RemoteLaunchError::Trust`, before any terminal is registered. Claude itself
migrates that key into the project's `.claude/settings.local.json` at startup (verified on Claude
2.1.327). Each start probe
(`wait_for_agent_start`'s pid file, `exits_during_startup`'s `kill -0`) is bounded by the time left in
its start bound or startup window, not a fixed few seconds, because one round trip to a remote
deployment can take 6-8 s.
Standing findings are in [`code-issues/`](code-issues/). A production line is any line of a `src/` file
outside an inline `#[cfg(test)] mod x { … }` block, excluding `*_tests.rs`.

## Launch sessions

`launch_ports.rs` defines `LaunchSessions`, an owned handle over the launch fields of the daemon host
(`config`, `tddy_data_dir`, `staging_base_dir`, `peer_routing`, `claude_cli_manager`, `sandbox_manager`,
`task_registry`, `session_stdio`, `agent_activity_hub`, `user_resolver`, `spawn_client`,
`workspace_sandboxes`, `rpc_activity`, `session_agent_inference`, `session_rooms`, `hosted_agent_clones`,
`session_admissions`, `session_reach`, `reachable_sessions`, `host_session_sockets`, `agent_tool_sockets`, and the agent topic's `AgentRoster` and
the split topic's `SplitSessions` handles), and `trait LaunchHost`, the four callbacks the host implements:
`sandbox_rpc_handler` (the dispatch a jail relays family B to, bound to a session), `work_queue` (the PR-stack
handler, or `FAILED_PRECONDITION` when the host has no RPC families), `session_account_access` (what a
session's vault reads go through) and `session_identity` (the commit pairs and the `github-token` handler a
session is launched with). The seed-clone claimant is not a callback: it holds the roster handle.

The launch methods are `impl LaunchSessions` in the files they are declared in. A task a method spawns
clones the handle, as do the child-spawn handler, the conversation-spawn handler and the host-session
socket. `impl WorkQueueParentHost` is on the handle.

## Session start

`svc_start_session_core.rs` holds `start_session_core`, the one implementation behind `StartSession` and
`StreamStartSession`: it checks the request, routes it, and dispatches by placement and by how the
session type is launched. The session types are the ones the host's tool files declare
([Session types are declared](../../../docs/ft/daemon/session-agent-roster.md#session-types-are-declared)):
`harness_from_spec::requested_session_launch` reads the request's into a `SessionLaunch`
(`NoAgent` / `AgentCli(CliSessionType)` / `TddyCoder`), and nothing dispatches on the session type's
spelling. An empty session type, or one that is neither `workspace` nor declared, is `INVALID_ARGUMENT`
naming the value refused and every session type the host offers.
`start_session_on_request` checks the session type after routing and before the placement is
classified, decides the route and the placement, refuses an orchestrated `tddy_coder` start
(`start_request_checks::refuse_an_orchestrated_tool_start` — such a session's changeset is written by
its own `tddy-coder`) and a named one (`refuse_a_named_tool_start`, for the same reason: its
`.session.yaml` is its own process's), then calls `start_here` (the per-launch start) and records the
requested name in the started session's `.session.yaml` (`record_the_started_sessions_name`, in
`svc_start_session_core/started_session_name.rs`, once,
for every session type this daemon writes the record of). The name itself is validated earlier, in
`start_session_core_cancellable` (`start_request_checks::requested_display_name`), before routing. `start_here_body` reads the
`SessionLaunch` again, so every local start — operator-keyed ones included — is checked, and refuses a
`TddyCoder` start whose `tool_path` is empty or not in `allowed_tools`
(`refuse_a_tool_path_the_daemon_does_not_allow`, naming the allowlist; no default tool is picked). When the request names an
orchestrator (`orchestrator_session_id`, and `orchestrator_daemon_instance_id` when it is another
daemon), `svc_start_session_core/orchestrator_record.rs` (`LaunchSessions::record_orchestrator`) writes
it into the new session's changeset once the start has returned — on the daemon that created the
session, so a start forwarded from the orchestrator's host is linked where it lives. Its steps are in
sibling modules:

| Module | Holds |
|---|---|
| `harness_profile_request.rs` | `LaunchSessions::start_session_core` is a wrapper: it applies the [harness profile](../../../docs/ft/daemon/harness-profiles.md) named by `req.agent` (looked up in `<tddy_data_dir>/agents`) before the allowed-agents check and peer forwarding, then calls `start_session_on_request` (`pub(crate)`, in `svc_start_session_core.rs`). `start_session_core` refuses a requested role with `PERMISSION_DENIED` (`refuse_a_requested_role`) and applies the profile; `start_session_with_role` (`pub(crate)`) takes a request whose profile is already applied — `EnsureProjectHomeSession` is its one caller, and applies the profile itself (`apply_harness_profile`, `pub(crate)`) so it can check the session type the profile resolves to. `request_on_profile` puts the profile's account at the `agent_definition` level beside the request's own session-level choice, runs `choose_route` once, resolves the winner in the starter's vault and writes its **id** into `provider_account_id`; the profile's model is used only when the request gives none. Refusals name the profile and the account |
| `harness_profile_start.rs` | `profile_start(&HarnessProfile) -> ProfileStart { session_type, agent, choice: RouteChoice::Account, model }`: a harness some coding agent declares as its session type (`claude-cli`, `opencode-cli`, `muse-cli`, `warp-cli`, `cursor-cli`) becomes the session type; a tool-session harness (`claude`, `claude-acp`, `codex`, `codex-acp`, `opencode`, `cursor` — an agent with an ACP or headless section) becomes the agent, with the session type the host declares for the `tddy_coder` launch (`CodingAgentRegistry::sole_session_type_launching`), refused when the host does not declare exactly one; any other is `INVALID_ARGUMENT` |
| `provider_account_lookup.rs` | `find_provider_account`, behind `SessionAccountAccess::provider_account`: an id first, then a unique label; none is `NOT_FOUND`, a label on two accounts `SessionIdentityRefusal::AmbiguousLabel` (`INVALID_ARGUMENT`), never a guess |
| `start_request_checks.rs` | `refuse_a_cli_start_without_a_model` (an agent whose spec declares `requires_model` needs a model; shared by `start_session_on_request` and the project-home up-front check), `effective_run_in_tmux(req)` (whether the start's agent runs in tmux, resolving the tri-state `StartSessionRequest.run_in_tmux` `BoolValue`: `true`/`false` honoured, an unset choice is the daemon's default — a start naming a target (`names_a_target`, through `session_target_of_proto`) runs in tmux, a start on this host does not), `refuse_a_conflicting_tmux_run_start(req, agents)` (an effective tmux run of any CLI agent session type — `runs_in_tmux`, a session type a coding agent declares with the `agent_cli` launch — with `sandbox`, `sandboxed_codebase` or a split placement is `invalid_argument` naming the conflict; an explicit `run_in_tmux = false` asks for no tmux and is admitted; called by `start_session_core_cancellable` after the harness profile, before routing), `refuse_an_orchestrated_tool_start(req, agents)` (an orchestrator on a session type declared with the `tddy_coder` launch is `FAILED_PRECONDITION`), `refuse_a_tool_path_the_daemon_does_not_allow(req, config)` (a `tddy_coder` start's `tool_path` empty or not in `allowed_tools` is `INVALID_ARGUMENT` naming the allowlist), `LaunchSessions::refuse_a_start_before_it_begins` (the up-front checks a caller that answers with a handle asks first: the declared session type, the `tool_path`, the model, the orchestrator, an owned branch), `refuse_an_unsupported_cli_session_start(spec, session_type, req)` (a generic CLI agent start over a managed codebase is `invalid_argument` naming the agent unless its spec declares `managed_workflow`; tests in `managed_workflow_tests`), `forward_start_session` (a start owned by a peer, forwarded through `forward_start_session_relaying` into a discarding sink — no deadline; bounded by the peer's keep-alives and the relay's idle timeout), `provision_project_for_start` (keeps a streamed start alive while it waits) |
| `workspace_branch_start.rs` | `seed_and_start_workspace_session` |
| `cli_branch_starts.rs` | the start of every CLI agent — claude-cli, cursor-cli and every other session type declared with the `agent_cli` launch alike: `cli_start_prelude` (sessions base, new id, attachments and initial prompt, returned as a `CliStart`); `start_cli_harness(kind, …)` (the agent resolved from its spec first, with no side effect — `resolve_session_agent`, `FAILED_PRECONDITION` without coding agents; then `refuse_an_unsupported_cli_session_start` over a managed codebase and, for a sandboxed start, `require_sandbox_placement` — the sandboxed `warp-cli` refusal — before any provider route is resolved; then the prelude; then the jailed start when `sandbox` is set and the PTY start otherwise); `refuse_a_claude_cli_start_up_front` (the refusals an unsandboxed CLI start would answer before it creates anything — model, caller-chosen id, recipe via `managed_recipe_for`, the agent the session type names, provider route — for a caller that must stop something first); `start_spawned_cli_child(SpawnedChild)` (a conversation child, started through `opencode_cli_spawn::start_cli_harness_session` as its **parent's** agent — `harness_from_spec::child_session_type` of the parent's recorded session type; a host without coding agents, a parent recording no session type or one that is no CLI agent's is `FAILED_PRECONDITION` before anything is cut) |
| `cli_session_worktree.rs` | what a daemon-cut CLI session's worktree needs, shared by every CLI agent's host and jailed start: `provision_cli_worktree(&CliWorktreeStart, …) -> CliWorktree { path, project }` — a project-home or orchestrator start (`is_orchestrator_role`) cuts the session's **own** home worktree, a detached checkout of the project at its trunk ref under `<repo>/.worktrees/<project_id>/homes/<session_id>`, recorded in the changeset like every cut; any other start cuts or adopts the worktree (`session_worktree_source`) and pushes the new branch when asked — and `semantic_index_env`. A cut on a target runs through `recorded_by(shell, progress)`, a `RecordedShell` whose sink tells
the start's stream what each call is doing while it runs (`remote_call_activity`: `started`, then
each stderr line, all under one `call_id`) and turns each ended call into the start's `remote_call`
event, and reports `worktree_ready { branch, worktree, base }` once the checkout exists — a local cut reads its base from the worktree itself, a cut on a target through the target's shell with the same git invocations; `opencode_cli_spawn` wraps the target's shell the same way for every later start step (conversation, slot files, pointer, trust, launch). The sink holds the progress stream weakly, so a shell the session keeps past its start neither holds the stream open nor reports after it. A clone error's text is scrubbed of credentials before it becomes the start's `Status`. The remote setup is wrapped in `tddy_git::remote_worktree_setup_budget(start.timeout)` — the start's clone/spawn budget (`spawn_worker_request_timeout_secs`), but never less than the clone's own 4 h transfer deadline; the whole start's `session_start_timeout_secs` still bounds it (`docs/dev/todo/2026-11-30-session-start-deadline-cuts-a-long-remote-clone.md`). `cli_session_worktree/recorded_shell.rs` is the remote shell that reports its commands to the start's progress |
| `opencode_cli_spawn.rs` | the host start and resume of the [OpenCode](../../../docs/ft/daemon/opencode-cli-session.md), [Muse Code](../../../docs/ft/daemon/muse-cli-session.md) and [Warp](../../../docs/ft/daemon/warp-cli-session.md) sessions, from `opencode.yaml` / `muse.yaml` / `warp.yaml`: `start_cli_harness_session` (route first, then worktree on `harness_from_spec::cli_branch_intent`, seeded clones, commit identity, the spec rendered with `harness_template_params` and launched through `launch_host_pty`, with the spec's resume adapter as its `on_exit` hook when it declares one, `.session.yaml`, the [session pointer](#the-cli-spawns) (`<session_dir>/session.json` plus the `bin/tddy-tools` wrapper) placed under `<tddy_home>`, then the recorder armed) and `LaunchSessions::resume_cli_harness` (a tmux-run session first `cli_harness_tmux::settle_unwatched_agent_exit`, then `settled_resume_token`, then the spec's resume argv: `resume` for `--continue`, `resume_token` for Warp; argv hooks rendered again from the recorded token, a file adapter's file kept as the start wrote it; route re-resolved; refused when the worktree is gone; the pointer written again). `start_session_core` and `resume_session_at_session_coordinate` reach it for every session type declared with the `agent_cli` launch — `SessionLaunch::AgentCli` from `requested_session_launch` on a start, from `recorded_session_launch` on a resume — a sandboxed session through `svc_{start,resume}_sandboxed_cli_harness_session` instead. It is the one CLI launch: claude-cli and cursor-cli start, resume and re-attach through it, `claude.yaml`'s and `cursor.yaml`'s needs included, through `cli_agent_steps`. `opencode_cli_spawn/session_start.rs` holds what one start reads (`CliSessionStart` — including its caller subject and Coder credential source) and `shell_for_session_target`, the shell that reaches the start's target. `opencode_cli_spawn/resume.rs` holds the resume (`LaunchSessions::resume_cli_harness`, `resume_cli_harness_session`; 490 production lines) and its progress reporting (`#live-truth` 2/5), backed by `opencode_cli_spawn/resume/tmux_probe.rs` (`TmuxAgentState`, `the_recorded_tmux_agent_state`, `the_reattach_only_refusal` — a `REATTACH_ONLY` resume re-attaches a living tmux session and refuses anything else, never relaunching) and `opencode_cli_spawn/resume/session_record.rs` (`ResumedSession`, `resumed_worktree`, `refuse_a_resume_without_its_worktree`, `SplitLaunchParts`, `split_launch_parts`, `hooks_append_to_the_target_log`, `record_the_resumed_*`, `resumed_session_response`); the streamed resume reports `REATTACH`, `SESSION_FILES` and `AGENT` through the start's `AttachmentProgressSink`, wraps the target's shell with `cli_session_worktree::recorded_by` so its remote calls are reported, and keep-alives the agent launch (`start_keepalive`). `opencode_cli_spawn/resume_guard.rs` holds what keeps a resume to one agent per session: `claim_the_main_launch` (the resume's first step, held until it returns — another resume in flight is refused `already being resumed`, a session whose `main` is registered `already running`, both `FAILED_PRECONDITION`) and the resume's two `info` lines, `log_resuming` and `log_resumed` (with the target host and the launched pid). `opencode_cli_spawn/start_steps.rs` holds the start's smaller steps (`log_hooks_on_the_target`, `place_slot_files_and_pointer` — shared with the resume — `node_launcher_for`, `report_the_started_session`). `opencode_cli_spawn/harness_launch.rs` is the launch both take: `launch(cli_manager, HarnessSession, HarnessSpecLaunch, HarnessRun)` — the spec through `launch_host_pty`, or, for a tmux-run start or resume (`#tmux-agent` 3/3), `plan_host_pty_on`'s argv through `cli_harness_tmux::start_harness_in_tmux` / `resume_harness_in_tmux`. `opencode_cli_spawn/harness_followers.rs` holds the followers that launch starts once the agent is up — the target hook log's (`follow_the_hook_log`, from the session's persisted offset) and, for a spec whose `activity` reads a transcript, the agent's own (`follow_the_transcript`: on a target through its shell, alive while the hook log is; on this host through `LocalShell`, alive while the session's lease file is) — and `stopping_followers_on_exit`, the exit hook that stops them, except when the exit is a tmux client's and `tmux has-session` says the agent still runs. `harness_launch/tmux_pane.rs` holds the pane a harness runs in (PTY session, environment, tmux start or resume) and `resume/reporting.rs` what a resume reports to |
| `cli_agent_steps.rs` | the generic CLI launch's spec-keyed steps (`#agent-tools 14/19`): `render_host_launch_slots(HostLaunchSlots)` (hooks, MCP / tool-list from the role's `AgentToolset`, the appended system prompt, `{home}`, and `session_id` for overlay `{session_id}` expansion), `write_slot_files_on_target` (an ssh checkout's slot files through `slot_file_over_ssh`, `DEADLINE_EXCEEDED` naming the host), `start_conversation` / `resumed_conversation` / `resumed_or_adopted_conversation` (a record without the conversation its spec mints adopts a fresh one, recorded for every later resume) → `LaunchConversation::{SessionId, Minted, Worktree, ResumeToken, HookReported}` (`bound`, `recorded_chat_id`; `HookReported` reads the latest id from `agent_conversations` on resume and binds `conversation_id`, or `None` to fall back to `--continue`; a mint past its deadline is `conversation_mint_refused`; `ConversationStart.env_base: &AgentEnvBase` makes `start_conversation` run the mint on `env_base.agent_env(spec, std::env::vars_os(), env)`, for host and sandboxed starts and resumes alike, since the mint always runs on the host), `refuse_a_role_the_agent_cannot_hold` (`project_home_main`), and `wire_session_agent` / `LaunchSessions::resumed_session_wiring` (hooks and operator notify for a spec declaring them, the managed workflow for `managed_workflow`, a main's tool restriction; `carry_on_the_tool_server` registers `tddy-tools --mcp` for both `McpSlot::File` and `McpSlot::OverlayDir`, and every `TDDY_*` pair they produce goes to the tool server's `env` or the session pointer, never the agent process). The conversation steps (`LaunchConversation`, `ConversationStart` and the functions from `start_conversation` to `refuse_a_role_the_agent_cannot_hold`) live in `cli_agent_steps/conversation.rs`. The resume's wiring (`ResumedWiring`, `LaunchSessions::resumed_session_wiring`) lives in `cli_agent_steps/resumed_wiring.rs`. Tests in `cli_agent_steps/cli_agent_steps_tests.rs` |
| `harness_from_spec.rs` | what every CLI agent spec binds: `OPENCODE_AGENT_ID` / `MUSE_AGENT_ID` / `WARP_AGENT_ID`, `HarnessLaunch` → `harness_template_params` (`model`, `prompt`, `resume`, `resume_token`, `conversation_id`, the conversation's `session_id` / `chat_id`, `permission_mode`, `dangerously_skip_permissions`, `node_launcher` / `node_entry`, blanks dropped; a resume by id re-binds the model, a resume by worktree or token binds neither model nor prompt), `require_spec_placement` (`FAILED_PRECONDITION` naming the spec's placements — the sandboxed `warp-cli` refusal), `SessionLaunch { NoAgent, AgentCli(CliSessionType), TddyCoder }` (how a session of a session type is launched, from the host's declarations), `requested_session_launch(agents, st)` (a start's: empty or undeclared is `INVALID_ARGUMENT` naming the value and the offered types), `recorded_session_launch(agents, session_type, tool)` (a resume's and `ConnectSession`'s: a recorded type the host no longer declares is `FAILED_PRECONDITION`; a legacy record naming no session type is `TddyCoder` when it records a `tool` and refused otherwise — `TODO(session-types)`), `cli_launcher(agents, st) -> Result<Option<CliSessionType>, Status>` (`None` for a declared type that is no agent's CLI launch — `tool`, `workspace`; a host with no coding agents or an undeclared type is `FAILED_PRECONDITION`; nothing reads which agent it is; the source of `recorded_cli_session_type` and `child_session_type`), `recorded_cli_session_type` (the re-attach's source: `None` for a record without a session type, never a default agent), `child_session_type` (a conversation or pr-stack child runs its parent's agent), `cli_branch_intent(kind, spec)` (`BranchIntentPolicy::cli_agent(session type, spec.has(BranchNameRequired))`, the one branch-intent source of every CLI start), `cli_session_type(agents, st)` (session type → spec id and route harness, both interned names; no spec is an error, never a hand-built launch), `resolve_session_agent` (`FAILED_PRECONDITION` without coding agents), `resume_token_adapter`, `recorded_resume_token_adapter` (the adapter a tmux re-attach reads from the host's installed coding agents) and `LaunchSessions::require_sandbox_placement`. Unit tests in `harness_from_spec/cli_agent_dispatch_unit_tests.rs` |
| `cli_resume_token.rs` | the resume token a CLI agent prints as it exits (Warp's `warp --resume <TOKEN>`): `resume_token_recorder(session_dir, adapter) -> (ExitHook, ResumeTokenArm)` — the hook the host launch passes as `on_exit`, run once the process has exited and its output is complete, before the terminal is deregistered; it reads the capture through the spec's `warp-resume-token` adapter and writes only `harness_resume_token`, only when a token was found. It waits for `ResumeTokenArm::arm`, which the start and the resume fire once they have written the whole metadata; a dropped arm records nothing. `settled_resume_token` waits on `CliSessionManager::exit_hook_settled` and re-reads the token. Only a spec with a `resume` adapter gets the hook |
| `opencode_cli_spawn/restore_tabs.rs` (+ `restore_tabs/`) | the roster restore a resume runs after main (`#session-liveness` 4/4), re-exported as `tddy_agent_launch::restore_tabs`. `plan.rs`: `restore_plan(entry, &LiveTabs) -> TabRestore` — pure, per roster entry (`LeaveLive`, `ResumeAgent`, `FreshAgent`, `ReattachTmux`, `RelaunchTmux`, `FreshShell`, `JailedShell`, `JailedAgent`, `TargetShell`, `TargetAgent { harness, resume_conversation }`, `ReattachTmuxAttach`, `Drop { reason }`), with `RESUMABLE_PROPERTY`; a chain holding a kind it does not know is `Drop`. `roster.rs`: `restore_tab_roster(RosterRestore) -> Vec<RestoredTab>` — carries each plan out under the recorded id through `start_terminal_under_id` / `reattach_terminal` / `attach_terminal_to_tmux`, forgets a dropped tab through the roster's one writer, never fails the resume. `new_tab.rs`: `new_agent_tab` (a tab's conversation — a fresh id, or a chat the agent mints — and argv), `agent_tab_argv(spec, binary, conversation, resume)`, `agent_launch_node`, `tab_conversation_is_resumable` (carries the `TODO(opencode-cli)` / `TODO(muse-cli)` / `TODO(warp-cli)` gaps), shared by a tab's start and its restore. `new_target_tab.rs`: the target variant (`#session-liveness` 8/8) — `target_agent_tab(coding_agents, harness, conversation, resume)` (the spec's bare command as `{binary}`, `on_target` rendered, `pass_env` and `run.env` carried; nothing resolved on this host) and `new_target_agent_tab(.., &TabTarget)` (the conversation minted on the target through `ConversationStart { target: Some(..) }`). `roster/wrapped_tabs.rs`: the per-kind restores of a jailed or target tab (`restore_jailed_shell` / `restore_jailed_agent` / `restore_target_shell` / `restore_target_agent`), a child of `roster.rs` so it reads its private helpers. `on_resume.rs`: `LaunchSessions::restore_roster_on_resume`, the one call of every resume path (host, sandboxed, target). Unit tests in `restore_tabs_tests.rs` |
| `tab_jail_agent.rs` | what a jailed **agent** tab's jail is (`#session-liveness` 7/8): `TabJailAgentPlanner::plan` / `plan_on_route` — the agent's grants lowered from its tool closure as the main's jail is (`lower_tool_jail`, on the session's route), its argv rendered from the spec in the **tab's** conversation (`agent_tab_argv`), and the exec plan written under the tab's own `TabJailPaths`; a persistent agent home is used as is. `plan_on_route_with_resolved(launch, agent, route, resolved)` is the synchronous core over an already-resolved agent, and async `plan_on_route_for_user(launch, agent, route, os_user, user_shell)` resolves through `HostCodingAgents::resolve_for_user` first, so a supervised cross-user tab runs the session user's binary. It writes none of the session's records (`record_role_of_session_type_before_spawn`, `record_usage_context` are the main's). Needs no kernel sandbox, so its unit tests (`tab_jail_agent_tests.rs`) run `lower_tool_jail` over stub binaries |
| `tab_jail_launch.rs` | the daemon's `TabJailSpawn` for a sandboxed session's tabs (`#session-liveness` 5/8, 7/8): `impl TabJailSpawn for LaunchSessions` (`spawn_agent` — the tab's agent pre-resolved once for the tab's `os_user` via `tab_agent_of` / `resolve_session_agent_for_user` and fed into the jail [`tab_jail_agent`] plans, spawned, waited for and bridged as a shell's; `spawn_shell` — the session's grants lowered as its main jail's are, `lower_tool_jail` over its agent's closure resolved for the session's `os_user` by async `session_agent_of_tab`, on the session's provider route; the session's worktree mounted writable as the tab's cwd), `tab_route` (the account the session's start recorded, re-resolved from the owner's vault as a resume's is — a removed account or locked vault refuses the tab; the route's credentials never reach the shell), `plan_tab_jail` / `tab_runner_spawn` / `bridge_tab_terminal` (the runner over the tab's own `TabJailPaths`, then its terminal and relay), and `LaunchSessions::tab_jail_spawn` (a test's double, or this launch). The shell is `TabJailLaunch::login_shell`; a tab jail writes no usage context and no capture recording. It shares `jail_launch.rs`'s extracted pieces (`jail_path`, `write_exec_plan`, `RunnerArgv`, `runner_argv`, `host_home`) rather than growing `launch_jailed`. Route tests in `tab_jail_launch_tests.rs` |
| `tab_target_shell.rs` | where a target session's tab runs (`#session-liveness` 6/8): the `TabTargetShell` port (`target_of(session_dir, subject) -> TabTarget { shell, worktree }`) and the daemon's `SessionTargetShells` — the session's `.session.yaml` `target` and `repo_path`, resolved with `shell_for_session_target` as the caller's subject (the owner of the vault a Coder account is read from); a session with no target or worktree, a locked vault and a missing account are `FAILED_PRECONDITION`. `LaunchSessions::tab_target_shell` (a test's double, or this launch). Unit tests in `tab_target_shell_tests.rs` |
| `tool_session_spawn.rs` | `spawn_tool_session` and `spawn_tddy_coder`: the one `tddy-coder` spawn, for both a start and a resume |
| `tool_process_tab.rs` | a tool session's `tddy-coder` as a process tab: `ToolBackend` (supervisor or owned), `SpawnedToolChild`, the `ProcessTabHolder` of each backend, and `observe` (the ended flag `watch_until_stopped` reads). An owned child signals through its backend's `ToolSignal` behind the injectable `Deliver` seam (`#tab-hardening` 2/4): a signal the backend found ended is refused as ended, and a stop of one sends no `SIGKILL` after the grace |
| `target_shells.rs` | `SessionTargetShells`: the worktree service's `TargetShells` port over `shell_for_session_target` — an ssh target's transport, or a Coder workspace with the caller's vault credentials (a locked vault is `FAILED_PRECONDITION`). `DeleteSession` removes a target worktree through `tddy_worktree_service::target_worktrees::remove_target_worktree` |
| `target_start_agent.rs` | the agent of a session started or resumed on a target (`#tab-hardening` 4/4): `resolve_session_agent_for_target(agents, kind)` reads the spec with its bare command as the tool's `command` **and** `binary` (`HostCodingAgents::resolve_for_target` — no host lookup of the agent; its `tddy-tools` closure stays host-resolved), `require_the_agent_on_the_target(shell, agent)` is one `probe_agent_on_target` from the login's own directory (`.`) mapped by `tab_launch_status`, and `LaunchSessions::agent_to_launch(kind, &target_shell)` dispatches — host `resolve_session_agent`, or the two above — for `start_cli_harness` (before the prelude and the worktree cut, after `start_target_shell`) and `resume_cli_harness` (before anything is re-wired). A missing agent is `FAILED_PRECONDITION` naming the command, an unreachable target `UNAVAILABLE`; sandboxed starts, `start_spawned_cli_child` and `tab_jail_launch` never run on a target and keep `resolve_session_agent`. The target's git key is settled the same way (`#key-unlock` 1/7): the `KeySettler` port (`LaunchSessions::key_settler`, filled by the loader in `tddy-ssh-key`), asked for the host the git URL reaches over SSH, runs at `start_cli_harness` right after `agent_to_launch` with `the_git_url_of_a_target_start` (the registered project's `git_url`, or for a `repo_path` start the repo's `origin` read on the target) and the prompting `start_key_prompting(req, operator, asker)` chooses (`FailFast` for a start an agent tool made — a non-empty `orchestrator_session_id` — and for a daemon with no askpass endpoint or a caller with no GitHub user; `AskOperator` otherwise, waiting `PromptWait::AtStart` about the start's clone), `resume_cli_harness` through `settle_the_resumed_git_key_on_the_target` with `the_origin_of_the_repo_on_the_target` reading the worktree's `origin` on the target — always asking its caller when the daemon can raise the prompt, about the session's own git (`AgentGit`). The load is `LaunchSessions::the_target_key_loading()` — `KeySite::Target` with the configured `ssh_keys.agent_lifetime_seconds` lifetime. A repo with no `origin`, and a start that names no project, are not asked |
| `svc_signal_session.rs` | the signal half of the signal/delete pair: `LaunchSessions::live_sessions` / `signal_session_dir`, `signal_held_session` (re-exported from `svc_signal_delete_session.rs`), the process-tab signal and `deliver_signal`. `svc_signal_delete_session/target_records.rs` reads what a session's record says about an agent run in tmux on a target |
| `tool_session_route.rs` | a tool session's provider route as route-file JSON: `tool_session_route_json`, `resumed_tool_session_route_json`; see [Provider route of a session](#provider-route-of-a-session) |
| `tool_spawn_plan.rs` | `ToolSpawnPlan` (what the child is spawned with, including `provider_route_json`) and `ToolSpawnPurpose` (`Start` / `Resume`) |
| `svc_ensure_project_available_for_start.rs`, `svc_index_workspace_worktree.rs` | project provisioning for a start; the semantic index over a workspace worktree |
| `svc_ensure_project_home.rs` | `EnsureProjectHomeSession`: forwards a request naming another daemon, then holds a process-wide lock **before** reading the project, so two set-ups cannot both find no main; `caller_home_scope` (OS user, sessions base, projects dir, registered project); `recorded_main` (the session `ProjectData.home_session_id` names — cleared when its directory is gone, `INTERNAL` when its record is unreadable). Without `start`, `reach_recorded_main`: none → `NOT_FOUND`, running (pid alive or terminal served) → unchanged, stopped → the home worktree's `STEP_WORKTREE` phases around `fast_forward_home` (the session's own worktree, from its record), then `resume_session_reporting_to` (`#live-truth` 2/5). With `start`, `set_up_main`: `refuse_what_main_cannot_honour`, `apply_harness_profile`, `refuse_a_type_main_cannot_run`, `on_home_worktree`, `refuse_a_claude_cli_start_up_front` — every check before anything stops; then `stop_previous_main` (stop a served recorded main; its own home worktree stays with it) and `start_and_record_main` (`start_session_with_role` with the caller's progress sink, then `project_storage::set_project_home_session`; a main that cannot be recorded is stopped again). `EnsureOutcome`: `started` / `replaced` / `resumed` / `running`. The streamed twin (`spawn_ensure_project_home_reporting_to`) refuses a peer-routed request with `UNIMPLEMENTED` — a relay would carry the result but none of the progress — and reports the ensure's steps through the same sink |
| `project_home_start_spec.rs` | the start request main runs from: `refuse_what_main_cannot_honour` (a requested `session_role` → `PERMISSION_DENIED`; `sandboxed_codebase`, `codebase_daemon_instance_id`, `ssh_config_host`, `agent_clone`, `split_agent` → `INVALID_ARGUMENT`), `refuse_a_type_main_cannot_run` (anything but `claude-cli`, checked after the profile is applied → `FAILED_PRECONDITION`), `on_home_worktree` (sets project, `managed_codebase`, the role; clears `repo_path` — the start's provisioning cuts the session's own home worktree — and the branch, stack and `daemon_instance_id` fields; keeps the rest of the spec) |
| `claude_cli_spawn_steps.rs` (role) | `record_role_of_session_type_before_spawn` writes a session's role into its initial `.session.yaml` before the agent is spawned (nothing for an ordinary session); the generic CLI launch and `launch_jailed` call it |
| `project_home_launch.rs` | what a session's role adds to its claude-cli agent's launch. `StartRole { name, main: Option<MainLaunchPlan> }` replaces a bare role name on the spawn (`StartRole::ordinary()` for every caller with no role); `LaunchSessions::start_role` and `resumed_role` mint a main's agent credential (`SplitSessions::agent_session_token_for`, from the verified caller) through `main_plan` and nothing for any other role. `MainLaunchPlan::launch` is the one place that resolves the toolchain's `tddy-tools` and calls `project_home_wiring`. That writes the role prompt (`project_home_prompt.md`, `include_str!`) into the session dir and returns a `RoleWiring { main: Option<MainAgentFlags>, env }`, where `env` is the `colocated_jail_tool_env` pairs (agent-tool socket on an embedded host, local URL otherwise). A main's `MainAgentFlags` (the role's allowed tools, as the host's `SessionTools::offered` lists them, read after the token is minted; a host given no `SessionTools` refuses the launch, every `NATIVE_FILESYSTEM_TOOLS` entry withdrawn, `tddy-tools --mcp` as its only MCP server, the role prompt) render through `MainAgentFlags::spec_launch` / `spec_launch_for` (via `spec_role_launch_for`): an `AgentToolset` for the spec's slots, plus the role prompt flag for Claude, or the role prompt file for an overlay-instructions spec such as Antigravity, whose toolset is the fail-closed `--settings` allow and deny patterns. A start's plan is carried out by the generic CLI start (`cli_branch_starts.rs`), after every check, so a refused start writes nothing. A resume carries it out in `resumed_role` (`cli_agent_steps::resumed_session_wiring`) |
| `clone_planner.rs`, `clone_backend.rs`, `clone_ssh_env.rs`, `clone_stopper.rs`, `start_keepalive.rs` | how a clone reaches its remote, runs and is stopped; see [Cloning a project](#cloning-a-project-for-a-start) |
| `start_task.rs` | the streamed start as a task; see [A streamed start is a task](#a-streamed-start-is-a-task) |
| `terminate_task.rs` | every per-session stop as a kept task (`TERMINATE_TASK_KIND = "terminate_session"`, `StopCause` carried as the `stop_cause` label, `TerminationOutcome` → `StopOutcome`): SIGTERM the target, wait the grace, capture it, then SIGKILL the pid and its own group on expiry, kill at once on cancel (a cancel during the capture abandons it); the line log names each step and each tool's outcome. The pid never goes in the task's `pid_slot`, so the registry's cancel safety net cannot race the escalation. `spawn_termination` spawns it, `termination_outcome` awaits its terminal status; unit tests under the tokio clock. `terminate_task/kill.rs` signals the pid and kills the tmux session |
| `agent_token_renewal` (module) | the session token file and its renewal (`#orch-git-ssh` 2/2): `SESSION_TOKEN_FILE_NAME`, `SESSION_TOKEN_FILE_MODE`, `session_token_file_path`, `write_session_token_file` (atomic, `0600`, in `<session_dir>`), `run_agent_token_renewal_step` (→ `TokenRenewalStepOutcome`), `spawn_session_token_file_renewal` (the cancellable loop; a check every 15 min, renewing inside `RENEWAL_MARGIN`), `cancel_session_token_file_renewal` (called by `spawn_termination`), `SESSION_TOKEN_FILE_ENV` (`TDDY_REMOTE_SESSION_TOKEN_FILE`) and `LaunchSessions::resume_session_token_file_renewal` (the startup tmux re-attach's). Start and resume write the file and arm the `agent-token-renewal` registry task through it; see [session token file and its renewal](./agent-token-renewal.md) |
| `terminate_capture.rs` | the capture step inside the termination task (`CaptureStep { capturer, into, budget, announce }` over the `AgentCapturer` port of `tddy-process-capture/api`, which the session host is handed (`OsCapturer` in `tddy-process-capture`), `CaptureAnnouncer`, `notification_for_capture`): between grace expiry and SIGKILL, bounded by the budget, abandoned on cancel. `freeze_captures_dir` is the session's `artifacts/freeze-captures`; an agent that exits on SIGTERM is never captured |
| `stop_target.rs` | what a stop signals: `StopTarget::resolve` (the process tab, the local tmux run's pane with its roster `START_PROPERTY`, the sandbox runner, the main PTY child — each pid with its start, `None` when nothing is held) and `group_to_kill` (`Some` only when the agent leads a group other than the daemon's) |
| `svc_start_claude_cli_session.rs` | what a CLI start binds to a managed session's toolcall listener: `managed_spawn_handler` (a grill-me session's conversation spawner, none for any other recipe), `conversation_spawn_handler_for`, and the tool session's host-socket registration (`register_tool_session_on_host_socket`, `ToolSessionHostRegistration`, `tool_session_spawned`) |
| `svc_resume_claude_cli_session.rs` | `resumed_recipe`: the recipe a resume prepares a managed workflow for — none when the agent is live in tmux and this daemon still serves its workflow (a new listener would unlink the socket the agent uses). Every CLI resume is `opencode_cli_spawn::LaunchSessions::resume_cli_harness`, or `resume_sandboxed_cli_harness` for a sandboxed session |

### The start deadline

`start_here` runs its body (`start_here_body`) under `start_deadline::StartDeadline::new(config.session_start_timeout())`.
Both entry points reach it: `start_session_core_cancellable` → `start_session_with_role` →
`start_session_on_request` → `start_here`, and `start_session_for_os_user` → `start_here`.

`StartDeadline::run(progress, cancel, start, undo)` hands `start` a sink of its own and reads that
sink's channel **in the task that polls the start** (`Relay`), so the begun-and-not-ended phase it
names at expiry is exact; a forwarding task would lag the timer. It races `sleep_until` against the
start rather than wrapping it in `tokio::time::timeout`, because the grace (`START_CANCEL_GRACE`, 30 s,
`with_cancel_grace` for tests) must keep polling the same future after the deadline. On expiry: cancel
the token, poll for the grace, `undo` a session that came back, drop a start that did not, drain the
relay, return `DEADLINE_EXCEEDED`. The message also names the remote call the start was still
waiting on — the command, its target and the last stderr line it wrote — from the
`remote_call_activity` events the relay tracks alongside the phases; a `remote_call` for that id
takes it off the list. A failure of `undo` is logged here, as the deadline is the caller's answer; after
a caller's cancel it is what the start ends with. The relay also keeps
the running step's `StartPhase.detail` (set on its `BEGIN`, cleared on its `END`), and the message
appends it: `it was on its key_unlock step: waiting for the passphrase of …`.

`start_here` also hands its body a `start_key_unlock::StartBounds { cancel, expires_at }` — the
start's cancellation token and the instant its deadline expires — which `start_here_body` passes to
`start_cli_harness`. There the target's two keys are settled through
`LaunchSessions::settle_the_start_connection_key` (before `agent_to_launch`, whose probe is the first
dial of the target) and `settle_the_start_git_key` (after it), each asking through a
`start_key_unlock::StartKeyAsker` wrapped around the daemon's askpass endpoint. The asker makes a
raised prompt a `STEP_KEY_UNLOCK` phase of the start (`AttachmentProgressSink::begin_phase_about`
with `waiting for the passphrase of <key on machine>`, ended on an answer), logs it at `info` with
the operator asked, bounds its wait to `PromptWait::Within(min(request ttl, expires_at −
KEY_PROMPT_MARGIN − now))` (`KEY_PROMPT_MARGIN` = 30 s; no time left is `Expired` without asking),
and races it against the cancel — a cancel drops the inner ask, which withdraws its prompt, and is
`Refused("the session start was cancelled")`. A start's prompt context carries
`orchestrator_session_id` (trimmed, `None` when empty) as its session, so an agent tool's start
reaches the orchestrator's inbox.

The caller's own cancel is watched in the same select: a start whose step ignores its token is
given the same grace, a session it returns inside it is undone, one that does not come back is
dropped — which stops what it still runs — and the caller gets `CANCELLED`; a start that refuses
on its own inside the grace returns that refusal as it is. An undo that fails ends the start `INTERNAL`,
`start cancelled, but …`, naming what was left. A start that finishes before this select sees the
cancel is returned as it is, and `StartTask` undoes it (`undo_a_cancelled_start`) and answers in the same
words, so which of the two notices first does not change what the caller reads.

The undo is `start_task::undo_a_stopped_start`, keyed by OS user because an operator start carries
no token: `remove_what_a_start_created` reads the cut branch (`branch_a_start_cut_as`), deletes the
session (`delete_session_as`, the body of `DeleteSession` after `os_user_of_session_token`), then the
branch. `undo_a_cancelled_start` (the streamed start's cancel) resolves its token with
`os_user_of_session_token` and runs the same teardown. An operator start has no peer-held part to
undo: `start_session_for_os_user` (`operator_start.rs`) refuses `INVALID_ARGUMENT`, naming the field,
a request that sets `codebase_daemon_instance_id`, `sandboxed_codebase`, `specialized_agents` or
`clone_placed_agents` (`refuse_peer_held_parts`), before anything is created.

`delete_session_as` first runs `refuse_a_delete_a_peer_would_refuse`, before the tmux kill and the
pointer removal: a codebase half on another daemon
(`SplitSessions::refuse_an_unreachable_paired_codebase`) or a recorded agent clone
(`AgentRoster::refuse_an_unreachable_clone_host`) while no common room is configured or joined is
refused `FAILED_PRECONDITION` with the session and its agent still running. A peer that is reachable
at the check but fails at its delete still fails after the local teardown began.

The wiring tests are in `tddy-session-lifecycle/tests/session_start_deadline_acceptance.rs` (the
`DaemonSessionHost` harness cannot be a dependency of this crate); their stuck step is an SSH clone to
192.0.2.1 (TEST-NET-1), as in `start_cancel_acceptance`.

## Cloning a project for a start

`ensure_project_available_for_start` clones the project's checkout when the host has none, with no
deadline. The cloner it hands `tddy-projects` (`clone_as_a_start_step`, in
`svc_ensure_project_available_for_start.rs`) captures the start's `AttachmentProgressSink`: it begins
`STEP_CLONE`, feeds each line of git's progress into the sink as a `CloneProgress` event
(`clone_backend::clone_progress_event`), and ends the step when the clone succeeds — so the
`Fn(&str, &Path) -> Result<(), String>` cloner signature in `tddy-projects` carries no progress parameter.
How the clone reaches its remote is decided per clone, on the blocking pool, where the URL being cloned is
known:

| Module | Holds |
|---|---|
| `clone_planner.rs` | `ClonePlanner` and `PlannedClone`: a facilitator clone runs with only its transport shim. An SSH remote's key is settled first (`settle_the_key` — the loader in `tddy-ssh-key`, run as the session's OS user through `tddy-spawn`'s `OsUserShell`, awaiting through the cloner closure's runtime handle), and the clone then runs in batch mode through the OS user's agent, with no askpass helper, URL or token in its environment; the OpenSSH version no longer matters, because no ssh process is ever given a passphrase. A refusal (a locked key, an unreachable agent lookup, an unresolvable session) is kept and returned as its own `Status`. |
| `clone_ssh_env.rs` | `ClonePlan::{Facilitator, Ssh}`, `agent_socket_for` and `CloneAgentError` (`NoAgentReachable` and `LookupFailed`, kept distinct), `is_ssh_url`, `resolve_askpass_path` (the loader's stdin askpass beside the daemon executable, then `PATH`) |
| `clone_backend.rs` | `CloneBackend::clone_repo(url, dest, env, on_started, on_progress)`: the supervised, forked-worker and in-process backends, each carrying the plan's environment. The forked worker's `WorkerEvent::CloneProgress` events (`SpawnClient::clone_repo_observed`) and the in-process `clone_run::clone_with_progress` reach `on_progress`. `on_started` receives the `CloneHandle` that stops the clone once git runs: from the supervised and in-process runners directly, and as `CloneHandle::for_process_group(pid)` from the forked worker's `WorkerEvent::Started` |
| `clone_stopper.rs` | `CloneStopper::watching(cancel, runtime)`: watches the start's `CancellationToken` from the async runtime while the clone blocks a pool thread, and stops the clone through the handle `started(handle)` records — at once if the token was already cancelled when git began. Dropping it stops the watch. `ensure_project_available_for_start` answers `CANCELLED` (`start_task::refuse_a_cancelled_start`) for a clone that ended because it was stopped, not the error its killed git left |
| `start_keepalive.rs` | `with_activity_keepalive(sink, interval, activity, work)`: awaits `work` and emits `StartKeepAlive` naming `activity` every `START_KEEPALIVE_INTERVAL` (5 s) until it ends. A streamed start wraps its whole life in it (`STARTING_ACTIVITY`); `with_keepalive` is the `PROVISIONING_ACTIVITY` form around provisioning, so two keep-alives tick per interval while a project provisions |

## A streamed start is a task

`stream_start_session_at_session_coordinate` spawns a `StartTask` (`start_task.rs`, `TaskBody`) in
`LaunchSessions.task_registry` under kind `start_session` and returns the stream its events go to. The
task sends `started` (`StartTaskStarted { task_id, daemon_instance_id }`) first, then runs
`start_session_core_cancellable(req, sink, cancel)` (`harness_profile_request.rs`) with the task's
token inside the whole-start keep-alive, forwarding progress through its own task so the terminal
event cannot overtake a phase's end. `start_session_core` is that call with a token nothing signals,
which is what the unary `StartSession` and `EnsureProjectHomeSession` use.

The token reaches the start in three places:

- the clone, through `StartHandles { progress, cancel }` → `ProjectClone.cancel` → `CloneStopper`;
- `start_task::refuse_a_cancelled_start` after the clone in `start_session_on_request`, so a cancelled
  start cuts no worktree and spawns no agent;
- the split start (`SplitSessions::start_split_claude_cli_session`, in `tddy-session-split`), which
  races its forward against it.

When the start answers successfully but the token was cancelled meanwhile (a worktree cut or agent
spawn is not interrupted), `undo_a_cancelled_start` deletes the session it created through
`delete_session_at_session_coordinate` and the stream ends `Status::cancelled("start cancelled")`
(`START_CANCELLED`). If that delete fails, it ends `INTERNAL` naming the session. The task's status is
`Cancelled` for a `CANCELLED` end, `Failed` for any other error, `Completed` otherwise.

`LaunchSessions.askpass` is `OperatorAskers`: the daemon's one askpass endpoint by its two ports, the SSH key's
`OperatorPassphrase` and the credential vault's `VaultPassphraseAsker` (`None` on a host the daemon runtime did
not build, whose SSH clones are given no helper). Where an OS user's ssh-agent is, a clone and a target start
ask `tddy-session-split`'s `InstalledAgentSockets`, which `tddy-daemon` installs; with none installed, a start
that needs it is refused saying so. Behaviour:
[cloning over SSH](../../../docs/ft/daemon/clone-ssh-passphrase.md); the endpoint:
[clone askpass](../../tddy-host-service/docs/clone-askpass.md).

## The CLI spawns

| Module | Holds |
|---|---|
| `claude_cli_spawn.rs`, `claude_cli_spawn_steps.rs` | what is left of the claude-cli spawn, shared by every CLI agent: `record_main_terminal` (a running `main` terminal recorded in its session directory, rewritten while it runs and once more at exit), `ClaudeCliHooks` / `claude_cli_hooks` (the hooks' `tddy-tools` path, daemon URL, the session OS user's agent-tool socket — always given, so hooks report over it on every host — and a per-session token), `claude_cli_hooks_with_token` / `resumed_argv_hooks` (a resume's argv hooks rebuilt around the recorded token, for an argv adapter only), `record_hook_answer_wait` / `record_answer_wait_secs`, the re-exported notify wiring (`notify_env`) and `record_role_of_session_type_before_spawn`. No start or resume is built here: every CLI agent starts through `opencode_cli_spawn::start_cli_harness_session` |
| `claude_cli_tmux.rs` | the tmux main terminal every CLI agent shares: `TmuxLaunched` (the attached main and the pane pid the session records), `in_tmux_blocking` (tmux calls on the blocking pool), `agent_tmux_session_is_alive` (the bounded probe) and `reattach_recorded_main(manager, agents: Option<&HostCodingAgents>, data_dir, os_user, session_id)` — the lazy re-attach `tddy-session-lifecycle`'s `MainReattach` port calls (`TmuxMainReattach` passes the host's coding agents). It reads `.session.yaml`, re-attaches only a session that ran in tmux (`tmux_main_roster::main_ran_in_tmux`) whose tmux session lives, resolves the agent from the recorded session type through `recorded_cli_session_type` and hands it to `cli_harness_tmux::reattach_recorded_harness`, then registers the main recording. It answers a `ReattachOutcome` — `Reattached`, or `Skipped(ReattachSkip)` naming why not. A record without a session type is skipped with a warning (no default agent); a host without coding agents re-attaches nothing (logged as the `FAILED_PRECONDITION` a start gets); any other refusal is a logged skip |
| `tmux_main_roster.rs` | the main's tmux run in the session's tab roster (`#session-liveness` 2/4): `record_tmux_main(manager, session_dir, harness, tmux_session, os_user, start)` records `main` as `[tmux, agent]` through the manager's `TabRosterStore` — the `tmux` node carrying the agent's `start` (`tab_roster::START_PROPERTY`, whole seconds) when it could be read — and `recorded_tmux_main_start(session_dir)` reads it back (none for a session without a roster, a tmux main or a start; a non-numeric start is an error), and `main_ran_in_tmux(session_dir, metadata)` answers whether the roster records a `tmux` node for `main` or, for a session recorded before rosters, `.session.yaml` names a tmux session. An unreadable roster is a skip (`UnreadableRecord`), never a guess |
| `tmux_agent_end.rs` | ending a tmux-run session's agent, not only its tmux session (`#tab-hardening` 2/4): `end_tmux_run_agent(os_user, name, recorded_start, grace)` reads the pane's pid and start (`pane_pid_and_start`), kills the tmux session, then `SIGTERM`s the pid and `SIGKILL`s it after `AGENT_END_GRACE` (5 s) — each only while `process_start(pid)` still equals the roster's recorded start, or, for a roster that kept none, the start read before the kill. `DeleteSession` (`svc_signal_delete_session::kill_recorded_tmux_session`) is its caller |
| `cli_harness_tmux.rs` | every CLI agent **in tmux** (claude-cli, cursor-cli, opencode, muse, warp; `#tmux-agent` 3/3): `HarnessTmuxLaunch` (argv already built, pane env, `on_exit`), `start_harness_in_tmux` (`start_agent_tmux_session` with `remain_on_exit = on_exit.is_some()`, then `attach_and_record_main` — attach the main and record its tmux run, stopping the tmux session when either fails — then `CliSessionManager::run_exit_hook_on_agent_exit`), `resume_harness_in_tmux` (re-attach a running pane, re-register the hook; a dead or gone one is ended and started fresh — a re-attach-only resume's run refuses the dead or gone one instead, so the mode never relaunches the agent), `recorded_host_tmux_agent_state` (the pane probe a resume decides its re-attach step and its re-attach-only refusal from), `reattach_recorded_harness` (the lazy re-attach for a recorded session: kind = session type, the hook re-registered — `recorded_exit_hook`, the resume-token recorder for a spec with a resume adapter and none for an agent resumed by its worktree, armed at once; a dead pane runs the hook and attaches nothing) and `settle_unwatched_agent_exit` (before a Resume reads the token: a dead pane's final screen through the hook, then the tmux session ended) |
| `cursor_cli_spawn.rs`, `chat.rs` | `chat` holds one re-export, `parse_created_chat_id` (the chat id `cursor-agent create-chat` printed); `cursor_cli_spawn` re-exports `chat`. Every cursor-cli start, resume and re-attach is the generic CLI launch, rendering `cursor.yaml`; Telegram's hand-built helpers went with `#agent-tools 18/19` |
| `operator_start.rs` | `LaunchSessions::start_session_for_os_user`: the generic start for an operator a satellite already identified by OS user — no token, no peer daemon — behind the `SessionStarter` port (`tddy-daemon-extensions`) |
| `cursor_from_spec.rs` | `node_launcher_of_on` (the bundled `node` and `index.js` beside a launcher-script binary, as `NodeLauncher`) |
| `spec_launch.rs` | the spec-driven host PTY launcher. `HostCodingAgents` (the agent registry plus the `ToolHost` it resolves against) and `resolve(id, binary_override)` produce a `HostAgent { spec, tool, deps }`. `plan_host_pty_on(fs, agent, params, slots) -> HostPtyPlan { argv, env }` refuses a non-`pty` transport (`SpecLaunchError::TransportNotPty`), writes the slot files and renders `run.argv` with the slot flags spliced; `launch_host_pty(agent, params, slots, worktree, HostPtySession)` spawns that plan through `CliSessionManager::spawn_rendered_main`; a tmux-run start or resume starts `plan_host_pty_on`'s argv in tmux instead (`cli_harness_tmux`). `HostAgent.env_base` is the registry's base set; the launch gives the agent `env_base.agent_env(spec, std::env::vars_os(), launch)` and `spawn_rendered_main` starts it on `PtyEnvBase::Cleared`, so the child sees exactly that env, plus the PTY's own `TERM=xterm-256color` and `COLORTERM=truecolor`, which stand over any the agent env names (the daemon's `TERM` names the daemon's terminal). In tmux, `in_a_pane_with_only_the_agent_env` unsets in the pane every name the agent env does not set, except the pane's own terminal variables (`spec_launch::PANE_TERMINAL_VARIABLES`: `TERM`, `COLORTERM`, `TMUX`, `TMUX_PANE`); the pane env file never sets those (`without_the_panes_terminal_variables`). `AgentToolset` / `McpRegistration` carry a role's tool flags into the slots. `resolve_for_user(id, binary_override, os_user, user_shell)` resolves the same agent for a supervised cross-user launch: daemon-owned deps (`tddy-tools`) on the daemon host, the agent binary in `os_user`'s environment (`command -v` with `<home>/.local/bin` + `spawn_path_extra` + `PATH`) over `RemoteShell`, failing fast with `ToolError::Unresolvable` when absent |
| `slot_file_over_ssh.rs` | `write_slot_file_over_ssh(alias, path, bytes)`: an ssh session's slot file written on the ssh target (`mkdir -p` + `cat >`). Every command on the target goes through `run_over_ssh(ssh, alias, path, remote, stdin, deadline)`, which runs the shell command `remote` with `stdin` on its standard input over `ssh -o BatchMode=yes -o ConnectTimeout=15 -o ServerAliveInterval=5 -o ServerAliveCountMax=3`, serves stdin, stdout and stderr off the waiting thread, and returns what the command printed (a stdout that cannot be read is the command's error). Bounded by `SLOT_FILE_OVER_SSH_DEADLINE` (60 s): past it the ssh is killed and the launch refused with `SpecLaunchError::SlotFileOverSshTimedOut { host, path, after }`; a non-zero exit is `SpecLaunchError::SlotFile` carrying the target's stderr |
| `host_coding_agents.rs` | `host_coding_agents(fs, tool_host, tddy_data_dir)`: `load_agent_registry(fs, <tddyhome>/tools)` resolved against `daemon_tool_host(tool_host)`, the host the calling program hands in (`ProcessToolHost` in `tddy-daemon` and `tddy-session-driver`; there is no default) — the spec's `binary.env`, then `$HOME/.local/bin`, then `PATH` without wrapper shims, `tddy-tools` defaulting to the daemon binary's sibling, with no daemon.yaml input; a binary found nowhere is refused naming every place searched (`#agent-tools 19/19`). `no_coding_agents(tool_host)` is the registry of a host that installed none: no coding agent, but the built-in session tools (`builtin_session_tools()` — `tddy-coder.yaml`, which declares `tool`), since a tool session never depended on an agent being installed. `tddy-daemon`'s `runtime::build` calls it once and fails the start on an error — a tool file that does not load, or an override that drops its built-in's `extensions.session` (`tddy-daemon/tests/host_registry_load.rs`); the one `Arc` is handed to `DaemonSessionHost::new`, Telegram and the reserved-ids step, and reaches launches as `LaunchSessions::coding_agents` |
| `hooks_and_urls.rs` | the hook and URL helpers a spawn uses |
| `notify_env.rs`, `agent_notify_guidance.md` | what an agent is given so `tddy-tools notify` reaches its operator — and `tddy-tools rename-session` names its session, which the guidance also tells the agent: `notify_env_pairs` (session, OS user, hook token, and the daemon socket **or** URL; a daemon-launched agent is always given its OS user's agent-tool socket), `AGENT_NOTIFY_GUIDANCE`, and `agent_notify_launch_on` / `resumed_agent_notify_launch` (`AgentNotifyLaunch` → `AgentNotifyWiring`: the pairs plus `<session dir>/agent-system-prompt.md`, the guidance, then `AgentNotifyLaunch.back_channel_guidance` when an orchestrator started the session, composed with a managed recipe's prompt), which `cli_agent_steps` applies for a spec declaring `operator_notify`. The pairs are not exported to the agent: they go into the session pointer's `notify` map (`cli_session_pointer`), which a shell-run `tddy-tools notify` reads. A session with a standing role gets neither. Every CLI start and resume mints (or reuses) a `hook_token`, whatever the spec declares, and a spec **without** `operator_notify` gets `own_session_env` — the same pairs in the pointer's `notify` map but no `agent-system-prompt.md` — so `tddy-tools git-ssh` can authenticate its `SettleOwnSshKey`; hooks and the answer-wait stay with `Capability::Hooks` |
| `cli_session_pointer.rs` | the session pointer (`tddy_agent_backend::session_pointer::SessionPointer`) the generic CLI launch writes as `<session_dir>/session.json` (`session_pointer_path`) plus the per-session `bin/tddy-tools` wrapper (`session_tools_bin_dir`) with `<session_dir>/bin` on the agent's `PATH` at every start and resume, so a `tddy-tools submit` / `transition` / `ask` / `notify` the agent runs from its own shell reaches the session from any cwd with no `TDDY_*` variable in the agent process ([session resolution](../../tddy-tools/docs/session-resolution.md)). No pointer is ever written into a worktree or a git checkout. `session_pointer_of(tool_server_env, notify, worktree)` (the managed workflow's `TDDY_SOCKET` / `TDDY_SESSION_DIR` / `TDDY_REPO_DIR`, the `TDDY_REMOTE_*` pair and the notify pairs; `None` when there is neither socket nor notify). The pointer's `owner` is the daemon (`SessionPointerOwner::this_process()`). `PointerHost::{Local, Ssh, Remote}` is where the session runs; `PointerPlacement { session_dir, session_id, real_tddy_tools }` is what a placement needs beyond the pointer. `place_session_pointer(fs, pointer, placement, host) -> Option<PlacedSessionPointer { path, bin_dir, host }>`: on this host `place_session_pointer_locally` writes owner-only `0600` plus the wrapper execing `real_tddy_tools`, never git-excluded; on an ssh or remote target `place_session_pointer_through` writes `$HOME/.tddy/sessions/<session_id>/session.json` plus its wrapper through one bounded remote-shell command (`target_session_pointer_path` names the same path), every path single-quoted; a failure is `DEADLINE_EXCEEDED` past the deadline, else `INTERNAL` naming the host. A placement with no wrapper (`bin_dir: None` — a target with no `tddy-tools` to wrap) leaves the agent's `PATH` alone. `removing_session_pointer_on_exit` chains the removal ahead of the launch's `on_exit` (on a PTY always; in tmux only when the launch has an exit hook, since only a hook keeps the pane) and runs it on a blocking thread, since a target's removal is a bounded `rm -f` over the shell; `remove_pointer_file(fs, path)` is the same removal for `DeleteSession`. A removal that fails on the target is logged, not raised. `record_remote_owner(placed, pointer)` (tests) and `REMOTE_AGENT_PID_FILE` (`.tddy/agents/<id>.pid`) rewrite a target pointer with the remote agent as its owner — one bounded command through the remote-shell port reads and removes the pid file, reads `hostname`, validates both and rewrites the pointer `umask 077`. A jailed session writes none: its shell relay carries the session env. Unit tests in `cli_session_pointer/cli_session_pointer_unit_tests.rs` (the ssh ones through a stub `ssh` that records the remote command and runs it locally). `cli_session_pointer/remote_owner.rs` records a target agent's pid, read back from its target, as the session's remote owner |
| `session_hooks_worktree.rs` | `prepare_worktree_for_session_hooks(fs, spec, worktree, slots, host, as_user)`, run by the generic start and resume before slot files are written, when rendered hooks files lie under `.tddy/hooks/` or `.tddy/agy/`: the checkout's `info/exclude` gets `/.tddy/hooks/` and/or `/.tddy/agy/`, and the adapter's legacy shared file (Claude's `.claude/settings.local.json`) has the daemon's entries released — rewritten or removed, everything else kept. On this host through the filesystem — or, on a supervised host for another user (`as_user`), through that user's shell, the same command a target runs; on a target (`PointerHost::{Ssh, Remote}`) one bounded remote-shell command excludes the matching directories and prints the legacy file, then `write_file` or `rm -f`. Resumes render every adapter's hooks again (`claude_cli_spawn_steps::resumed_hooks`, the route's plain env pinned as on a start), so a session's hooks always name the running daemon's socket. Unit tests in `session_hooks_worktree/tests.rs` (the target case through `LocalShell`) |
| `split_session_pointers.rs` | `HostSplitSessionPointers`, the `tddy-session-split::split_ports::SplitSessionPointers` port on this host: `place` writes a split agent's pointer as `<context_dir>/session.json` plus `<session_dir>/bin/tddy-tools` on the split agent's `PATH` with `cli_session_pointer`'s helpers (always the local host — a split agent runs where its daemon does) and returns the exit hook that removes both; `remove` is for a spawn that failed after placing. The generic resume places a split session's own `SplitAgentWiring.session_pointer` instead of the wiring's, and refuses a split session without one |
| `session_pointer_sweep.rs` | `StalePointerSweepReport`, `sweep_stale_session_pointers_on(fs, tddy_data_dir)`: scans `<tddy_data_dir>/sessions/*/session.json`, `<tddy_data_dir>/sessions/*/context/session.json`, and `<tddy_data_dir>/headless/*/session.json` (`tddy_core::session_pointer::SESSION_POINTER_FILENAME`) through `tddy_fs::Fs`. Removes a pointer only when it parses as `SessionPointer`, has `owner = Some(owner)`, `owner.is_on_this_host()`, and `!owner.is_running()`. Preserves live local-owner, remote-host-owned, ownerless, and unparseable/unreadable files (recording non-fatal warnings and continuing across remaining entries). Missing `sessions/` or `headless/` directories return an empty report. Never scans or mutates git repositories or worktrees. Unit tests in `tests/session_pointer_sweep.rs` |
| `log_follower.rs` | the byte-offset reader behind the hook log (streamed) and an agent's transcript (polled, n2 — atomic rewrites): `FileFollower::start(shell, FollowedFile, FollowOffset, LineSink)` runs `tail_command` — `stty -opost 2>/dev/null; tail -c +<offset+1> -f|-F '<file>' 2>/dev/null`, beside a background watch that kills the `tail` within a second of `alive_while`'s removal (ending the client does not end a remote command) — through the shell's streamed exec, and on a stream end reopens from the byte **delivered** after a back-off (200 ms, doubling to 30 s while reopening delivers nothing): the offset counts whole lines delivered (a `\r\n` counted as the file's one `\n`, so a pty's `onlcr` cannot push it past what was delivered; a torn last line is read again; a line over `MAX_LINE_BYTES` is skipped, its bytes counted). `FollowOffset` is in memory or persisted to a host file with the path it counts (`persisted_at_on`; `load` / `save` take the followed path, and another file's offset reads as 0; `forget`). Start, each break and each reopen are logged at INFO with the path and the offset. `abort` stops a follower being replaced. The offset-persistence group itself (`FollowOffset` with its impls, `remove_if_present_on`, `write_atomically`) lives in `log_follower/offset.rs` since the 2026-12-07 bounds-sweep split |
| `remote_hook_follower.rs` | how a target session's hooks reach the daemon: `create_remote_hook_log` (empty, owner-only, git-excluded through `info/exclude`; a log already there — a resume's — is kept, asked in the same round trip), `RemoteHookFollower::start` (reads the log from its first byte and delivers every hook it holds: the session driver's) / `start_resuming(…, FollowOffset)` (reads on from a remembered byte and catches up what was logged meanwhile, as `remote_hook_backlog.rs` says: a daemon's), both a `log_follower::FileFollower` over `follow_command`, the log its own watch, `HookLine::parse` (the token is checked first; a wrong token, an event no adapter installs — other than `TddyMessage` — or a non-JSON payload is dropped, counted in `dropped_lines` and logged with its reason (never its content); an event written `<event>@<nonce>` is a waiting hook and carries `answer_nonce`), `HookSink` (where a followed line goes; the production sink, the delivery trait and `HookDeliveryError` are `remote_hook_delivery.rs`'s, re-exported here so other packages' paths are unchanged), `RemoteHookFollowers` (per session: the hook-log follower with its shell and worktree, and the transcript follower with its host lease; `abort_hook_follower` / `abort_transcript_follower` stop the registered one before a re-attach starts its own, and `insert` / `insert_transcript` abort any they still replace; a session's exit, stop (`terminate_session_dir` after ending a tmux run) or delete calls `stop_and_remove_log`, which stops both, removes the log and `.tddy/answers/` with `remove_remote_hook_log`, forgets the hook offset only once that removal succeeded, and keeps the transcript's). `remote_agent_launch::launch_on_target` creates the log before the agent starts and registers the follower after it; its startup window runs from the agent's recorded pid (`.tddy/agent.pid`), and an agent that never records one is refused as `AgentNeverStarted` |
| `transcript_follower.rs` | an agent's own transcript (`coding_agent.activity.transcript`): `transcript_path` renders the spec's path from the session's `usage-context.json` with the agent machine's home (`home_on(shell)`: `$HOME` on a target), `follow_transcript` starts a polling `FileFollower` (a rewrite delivers only its new suffix; a file that does not exist yet reads as empty) whose lines are mapped by the spec and delivered as `TranscriptLine`s through `HookReportDelivery::record_transcript_line`, held while the session is not registered yet (n1); `transcript_offset` / `hook_log_offset` / `host_follow_lease` name the session's `followers/` files |
| `remote_attachments.rs` | `copy_attachments_to_target`: a target session's attachments, copied after its remote cut into `<worktree>/.tddy/attachments/` (owner-only, git-excluded through `info/exclude`) — the path its first prompt names them by (`tddy_session_files::attachment_prompt`); the daemon host's session directory is out of a target agent's reach. `cli_session_worktree::remote_worktree_through` also records the cut branch in the session's changeset (`record_the_cut_branch`), as a local cut does |
| `remote_hook_answer.rs` | the daemon end of a target's waiting hook: `hold_and_answer` holds for the orchestrator's answer to the reported `request_id` (in a task the sink spawns, so the log's reader never stalls), builds Claude's decision with `tddy_session_activity::hook_decision::permission_decision_json` — or, for a line that is a question (`HookLine::question_input`: a `PreToolUse` of `AskUserQuestion`, or the `PermissionRequest` Claude fires for it, defined here so `remote_hook_follower.rs` does not grow), `question_decision_json_for(HeldHook.event, …)` over the call's `tool_input`, so a `PermissionRequest` holding an `AskUserQuestion` is answered with `updatedInput` too — and writes it — or an empty file for no decision — to `<worktree>/.tddy/answers/<nonce>` through the session's shell (`umask 077`, a temporary file then `mv`, so the polling hook never reads half an answer; a nonce other than `[A-Za-z0-9_-]+` is refused) |
| `remote_hook_delivery.rs` | the daemon end of a followed hook log: `HookReportDelivery` answering `HookDeliveryError` (implemented on the session host — `report_session_status` returns the report's `request_id`, `await_question_answer` serves the `AwaitQuestionAnswer` hold, `report_agent_activity`, `post_message_to_orchestrator` and `record_transcript_line`, which refuse by default) and `ActivityHookSink`, the production `HookSink`: each line mapped by `tddy_session_activity::hook_request` and served through the delivery, held and retried while the session is not registered yet (n1); `answering_through(shell, worktree, answer_wait_secs)` answers waiting hooks and removes an answer still on the target once the hook's wait has passed, and a `TddyMessage` line goes to `remote_hook_message` |
| `remote_hook_message.rs` | a target child's report to its orchestrator (`#orchestra` 2/9): `message_of` reads a `TddyMessage` line's non-empty `text` into a `back_channel::RemoteMessage`, and `post_reported_message` posts it through `HookReportDelivery::post_message_to_orchestrator`; a line without text and a refused post are logged, never stopping the follower |
| `back_channel.rs` | how a child of an orchestrator reports back ([project concept § Reporting to the orchestrator](../../../docs/ft/daemon/project-concept.md#reporting-to-the-orchestrator)): `BackChannel::{NativePeer, ToolsSend, HookLog}` chosen by `back_channel_for(BackChannelInputs)` from the child's `ChildPlacement` (`ChildPlacement::of(on_target, hook_token)`) and both agents' `coding_agent.peer_name`; `back_channel_guidance` renders it (a `HookLog` command is `remote_hook_command` under `sh -c`, so the target's login shell — zsh on Coder workspaces — cannot empty the piped report); `ReportsTo::guidance_for` is what a start or resume calls (an orchestrator whose agent is unknown offers no native channel); `first_prompt_with` puts guidance an agent's system prompt cannot carry ahead of its first prompt; `native_peer_name_of` (`tddy-<session id>`), `peer_name_args` and `launches_under_peer_name` (an orchestrator, or a child reporting to one, on this host). `LaunchSessions::reports_to_of` / `resumed_orchestrator_link` (`svc_start_session_core/orchestrator_link.rs`) resolve the orchestrator on start and resume; `cli_agent_steps::wire_session_agent` puts the guidance in the operator-notify system prompt or `SessionWiring.first_prompt_guidance`, minting a hook token for a target child whose agent installs no hooks |

## A supervised start runs as the session's user

On a supervised host `tddy-supervisor` runs this daemon as an account of its own, which can neither
become the session's user nor reach their home or repository. Every process a start or resume runs
for the session is the supervisor's to spawn, as that user — the agent's own PTY already was
(`supervised_pty_backend_for`); the steps around it go through the session user's shell,
`cli_agent_steps::conversation::session_user_shell(os_user)` (`supervised_shell_for_user`: an
`OsUserShell` relaying to the supervisor, `Some` only when supervised and the user is not the
daemon's own):

| Step | Through the user's shell |
|---|---|
| Mint (`start_conversation`, `ConversationStart::as_user`) | `AgentAsUser` runs `cd '<worktree>' && exec env -i HOME="$HOME" USER="$USER" LOGNAME="$LOGNAME" <agent env> '<resolved binary>' <mint args>` within the start's deadline, through `mint_on_target`. The binary was resolved as the user (`resolve_for_user`); the account variables are the user's, never the daemon's. Passed by the host start and resume and the sandboxed start and resume |
| Hooks prep (`prepare_worktree_for_session_hooks`) | `prepare_through`: `git rev-parse` and the `info/exclude` write, as on a target |
| Slot files (`host_launch_slots::write_slot_files_on_target`) | `write_slot_files_through_shell`; the slots are taken, so `plan_host_pty_on` writes none as the daemon |
| Cancelled start (`start_cut_branch::CutBranch::delete`) | `delete_as_the_user`: `git -C '<repo>' show-ref --verify --quiet` then `branch -D`; an absent branch is the state asked for |
| Tmux-run main (`start_harness_in_tmux`, `HarnessTmuxLaunch::as_user`) and its dead-pane resume | `AgentTmuxStart::start(Some(shell))`: the pane's environment file is written by the user (`start_agent_tmux_session_via_shell`), never chowned to them by the daemon |
| New agent tab (`restore_tabs::new_agent_tab(…, os_user)` → `new_agent_tab_as`) | the agent resolved with `resolve_for_user`, its chat minted with `ConversationStart::as_user`; the tab's PTY is the supervisor's (`start_terminal_under_id`'s `os_user`) |
| Restored agent tab (`roster.rs` `tab_argv` → `tab_argv_as`), tmux relaunch included | the agent resolved with `resolve_for_user`; a tmux relaunch starts through `AgentTmuxStart` with the user's shell and is reachable when supervised (`ensure_reachable_here`) |

With no user shell (`None` — no supervisor brokers this host, or the session's user is the
daemon's own) each step runs in-process as before.
`tests/user_session_spawn_guard.rs` reads this crate's production code (`tddy_fs_testing::production_code_in`)
and fails on any local process (`Command::new`, `CommandBuilder::new`, `.spawn_command`) or mint
without a user shell (`as_user: None`) not on its `ALLOWED` list, each entry carrying why it never
runs a user's process as the daemon — and on an entry whose site is gone. Paths still run as the
daemon are recorded in `docs/dev/todo/` (`2026-12-21-supervised-*`, the target-tab transport
question, `OsUserShell::interactive`'s `sudo`). The main terminal's own tmux client attach and its
reattach on resume were already the supervisor's: `HostTmux::attach_client` runs as the session's
user and every tmux command goes through the brokered runner.

## The sandboxed starts and relaunch

Every sandboxed CLI start and its relaunch — claude-cli, cursor-cli, opencode-cli, muse-cli — run
through the **shared jail launcher**, by one generic path (`svc_start_sandboxed_cli_harness_session`,
`svc_resume_sandboxed_cli_harness_session`, `cli_harness_jail`): the agent is launched from its tool
definition alone, and no module on this path names an agent.

| Module | Holds |
|---|---|
| `jail_launch.rs` | `LaunchSessions::launch_jailed(JailSpec, &TemplateParams, &RenderedSlots, JailedSession, role) -> Result<u32, Status>`. `JailSpec { agent: &HostAgent, defs: &[ToolDef], host: &dyn ToolHost }` is the agent's resolved closure and the definitions it came from; `JailedSession` is the session's jail, directories, host-side `session_env`, the daemon-added `env`, the managed workflow, `managed_codebase` and the provider route. In order: `record_role_of_session_type_before_spawn` writes the role into the session's metadata; `tddy_daemon_sandbox::tool_jail::lower_tool_jail` lowers the closure's `home`, `files`, `secrets`, `policy` and `network` (the route's base-URL host admitted); the agent's argv is rendered with the slot flags spliced and written with its env and slot files as the runner's `ExecPlan` at `<session>/sandbox/exec-plan.json` (`EXEC_PLAN_FILE`); `tddy-sandbox-runner --exec-plan` is spawned on `build_tool_jail_plan`'s plan; then ready (`JAIL_READY_TIMEOUT`, 120 s), `dial_and_bridge_with_egress` (the host relay held to the jail's `EgressGuard`) and registration in the sandbox manager. The plan's env is the spec's `run.env`, the daemon's non-`TDDY_*` additions, the definition's overlays and `HOME`, and `PATH` = the jail's tool `bin/` ahead of the jail baseline. `jail_home` resolves the definition's persistent home before lowering, so a placed `{home}` slot renders against it. `mcp_server_env` is the `env` of the `tddy-tools --mcp` server a jailed agent registers: `TDDY_SANDBOX_TOOL_IPC`, `TDDY_SANDBOX_SESSION_ID`, `TDDY_TOOLS_LOG_FILE`, `TDDY_TOOLS_ACCOUNTING_FILE`, `RUST_LOG` and the daemon's `TDDY_*` additions — the agent process itself sees no `TDDY_*` variable |
| `svc_start_sandboxed_claude_cli_session.rs` | the parameter structs every jailed start shares: `JailSession<'a>`, `JailDirs`, `type ManagedJailEnv` |
| `jail_launch_steps.rs` | `jail_relay_identity`, `managed_jail_env` and `record_jailed_main` — every jailed start and relaunch (`launch_jailed` included) registers the session's `main` recording right after inserting its sandbox state |
| `jail_session_files.rs` | `prepare_jail_dirs`, `prepare_jail_context_dir`, `write_jail_session_metadata` (records `session_role`) |
| `svc_relaunch_sandboxed_runner.rs` | `type RelaunchManagedEnv`, which the sandboxed resume uses, and the re-export of `relaunch_jail_dirs` and `relaunch_jail_steps` |
| `relaunch_jail_dirs.rs`, `relaunch_jail_steps.rs`, `jail_relaunch.rs` | `prepare_relaunch_dirs`, `refresh_relaunch_context_dir`; `relaunch_managed_workflow` (the one step `relaunch_jail_steps.rs` keeps); the jail relauncher's `rebuild` |
| `svc_start_sandboxed_cli_harness_session.rs` | `start_sandboxed_cli_harness_from_request` (provider account and `route.required_in_jail` first) and `start_sandboxed_cli_harness_session` for every jailed CLI agent: the pre-launch sequence (worktree on `cli_branch_intent`, a file adapter's hooks written into the worktree reporting over the in-jail tool-IPC socket when its spec declares `hooks` — `write_jail_hooks`; an argv adapter installs nothing in a jail), then `launch_jailed_cli_agent` → `launch_jailed` with `JailSession` / `JailDirs`. A first prompt goes through the spec's argv; a blank model is not refused. `warp-cli` never reaches it (`require_spec_placement`). `jail_hooks.rs` under it writes the hooks of a jailed harness into its worktree |
| `svc_resume_sandboxed_cli_harness_session.rs` | `resume_sandboxed_cli_harness`, `relaunch_sandboxed_cli_harness` — the jail relaunched with `--resume` on the re-resolved route |
| `cli_harness_jail.rs` | what a jailed CLI agent launches from, read from its spec: `CliJail`, `JailWiring`, `launch_jailed_cli_agent` (its slots rendered for jail paths — the `tddy-tools` MCP registration, the roster's allow- and deny-lists and permission prompt for a spec taking them, the managed workflow's prompt as its append-system-prompt flag or rules file), `require_jail_route` (`route.required_in_jail`), `jail_route_config_env` (`route.config_env`), and the agent's argv rendered from `run:`; the daemon's `TDDY_*` additions go only to the `tddy-tools --mcp` server env. The MCP slot is rendered without its strict flag (`jailed`), so the agent also loads the project's `.mcp.json` ([todo](../../../docs/dev/todo/2026-11-02-jailed-claude-loads-project-mcp-json.md)), and `prompt_ahead_of_slots` puts the first prompt ahead of the then-variadic MCP flag. The legacy runner-hosted jail below the old `--agent-kind` line (`sandboxed_agent_kind`, `require_sandbox_hosts`, `sandboxed_runner_model`, `refuse_first_prompt`, `require_provider_route`, `resolve_cli_jail_binaries`, `cli_harness_runner_argv`) was deleted by the `#agent-tools` sweep (#828); `canonical_exec_path` is still used by the jail launcher |
| `jail_env_builders.rs` | `specialized_subagent_env`, `jail_daemon_identity_env`, `lsp_tools_env`, which every sandboxed path uses |

Coverage: `tddy-session-lifecycle`'s `sandboxed_claude_launch_baseline` and
`claude_cli_jail_from_spec_acceptance` (macOS Seatbelt), see
[test suites](../../tddy-session-lifecycle/docs/test-suites.md).

## GitHub identity of a session

`session_acting_identity.rs` resolves what a session acts as, from one of two sources, into a
`SessionIdentity { git_environment, github_credential, local_gh_hostname, is_local_gh }`
(behaviour: [session identity](../../tddy-session-lifecycle/docs/session-identity.md)).

- `ProjectGithub::{Vault(&[AccountAssignment]), LocalGh { os_user, git_url }}` names the source.
  `SessionAccountAccess::project_session_identity` resolves it; `session_identity_in` picks the source
  (the session's recorded `github-source.yaml`, else the row's `local_gh`) and resolves it.
- `SessionAccountAccess::with_github_cli(impl HostGithubCli)` gives the `gh` the Local gh resolution asks
  (the port is `tddy-host-service/api`'s). There is no default: with none given, a Local gh session gets its
  source and no commit identity, and says why in a warning.
- `SessionAccountAccess::acting_identity` is the paired resolution for commits and pushes; a record
  with no provider identifiers has them derived (`GET /user` with the account's token, asked through
  the `AccountIdentityProbe` the host gives with `with_user_probe` or `with_host_user_probe`; an
  access given none refuses the derivation) and stamped
  back into the vault, so only a failed derivation refuses. `acting_token` is the token-only
  resolution for reads and PR-API calls; `project_github_token` is its daemon-side form.
- A Local gh identity carries the four commit pairs of the `gh` login plus `TDDY_GITHUB_SOURCE`, and a
  `github_credential` that only refuses. When `gh` cannot answer the pairs are absent and the source
  entry is still present; when the git URL names no host, neither is.
- `is_local_gh` is set independently of the hostname, so the relay guard cannot be bypassed by a
  project whose git URL names no host.
- `SessionIdentity::relayed_by(RelayUser, logged_out_gh_config)` is what the jail launch and relaunch
  (`jail_launch_steps.rs`) apply to the host-side relay: the identity unchanged when the relay runs as
  the session's OS user (`RelayUser::SessionUser`, compared by uid) and for any vault identity;
  otherwise, for a Local gh identity, only `GH_CONFIG_DIR=<empty dir under the data dir>`, so `gh` in
  the relay's commands is logged out instead of acting as another user's login.
- `local_gh_github_token(&GithubCli, os_user, git_url)` is what daemon-side operations use
  (`RepointWorkItem`): the host's `gh` token as the session's OS user, refused in `gh`'s or the
  resolver's words.
- `session_vault_settle.rs` settles the owner's vault before a running session's interactive
  vault reads (`SessionVaultSettle::mid_session`, ten-minute wait, prompt naming session and
  operation; `before_resume` for resumes). `SessionGithubCredential::github_token` settles first,
  then answers from its start-pinned account; a pin refused because the start met the vault locked
  re-resolves once that settle opens it, every other refusal stays pinned.

`start_request_checks.rs` holds the forwarding half: `forwarded_start_request(req, local_row)` fills an
unset `StartSessionRequest.github_source` from this host's row before a start is forwarded to a peer
(a request that already names one keeps it; no row names none), and `record_requested_github_source`
writes the source a start named into the new session's directory (`github-source.yaml`, owned by
`tddy-changeset`). A start that named none records nothing.

## Provider route of a session

`session_provider_route.rs` applies a [provider route](../../tddy-agent-backend/docs/architecture.md#provider-routes-provider_route)
to a claude-cli session (behaviour:
[Claude Code CLI session § Running on a provider account](../../../docs/ft/daemon/claude-cli-session.md#running-on-a-provider-account)).

- `SessionAccountAccess::provider_account(account_id)` (in `session_acting_identity.rs`) reads the
  model-provider account from the session owner's vault through the same `held_accounts` read the
  GitHub identity uses, with the same `SessionIdentityRefusal`s. The account is matched by id, then by a
  unique label (`provider_account_lookup.rs`); nothing matching is `Vault(NotFound)`, a shared label
  `AmbiguousLabel`.
- `session_route_sources(&StartSessionRequest)` maps `provider_account_id` / `provider_built_in` to
  `RouteSources.session` (the account wins when both are sent).
- `session_route_sources_with_default(req, harness, access)` adds `RouteSources.user_default` from
  `SessionAccountAccess::default_provider_account(harness)` — read only when the request names no
  account and no "built in". `default_provider_account` is `Ok(None)` without vaults or with an
  uninitialized vault, and any other vault refusal (locked, no such session) is returned and mapped
  like `provider_account`'s. Every CLI start uses it — the unsandboxed one in `cli_branch_starts.rs`
  and the sandboxed one in `svc_start_sandboxed_cli_harness_session.rs`.
- `resolve_session_route(access, harness, sources, model)` applies `choose_route` and, for an
  account (`route_on_account`), first refuses a harness that cannot be routed at all
  (`harness_routable` — Cursor, Warp — named in the refusal), then an empty model
  (`INVALID_ARGUMENT`), then reads the account and resolves the route.
  Vault refusals map to `FAILED_PRECONDITION` (no vaults, locked, uninitialized), `UNAUTHENTICATED`
  (no such session), `NOT_FOUND`, `INTERNAL` (vault unavailable); `RouteRefusal::NotYetRoutable` is
  `UNIMPLEMENTED` and every other refusal `INVALID_ARGUMENT`.
- `start_route(...)` → `Option<StartRoute { env, account }>`: a start's route resolved before the
  session directory exists (`refuse_a_claude_cli_start_up_front` checks with it); `StartRoute::record_in`
  writes `provider-account.yaml` once the directory is created. The generic CLI launch resolves and
  records its route through `cli_route_launch::{start_cli_route, resume_cli_route}`.
- `pty_route_env(&HarnessRoute)` flattens `env` and `secret_env` into PTY pairs. The route's `args`
  are applied by the caller (the generic launch appends them to the argv).
- `route_sources_on_resume(session_dir)` / `resume_route_env(access, harness, session_dir)` re-read
  the record and re-resolve it against the vault.
- `sandboxed_start_route_on(fs, access, harness, sources, model, session_dir)` is the sandboxed starts'
  route: `None` when nothing was chosen, else the account's route, resolved before anything is cut
  and recorded in `provider-account.yaml` (never the key). `resume_route(access, harness, session_dir)`
  re-resolves that record for a jail relaunch; `resume_route_env` flattens it for a PTY. The jail
  receives the route through `SandboxRunnerSpawn.route`.
- `cli_route_launch.rs` applies a route to any [CLI harness](../../tddy-agent-backend/docs/architecture.md#cli-harnesses-cli_harness):
  `cli_route_launch(spec, route, session_dir) -> CliRouteLaunch { env, args }` writes the route's
  files `0600` (`write_atomic_with_mode`) into the session directory and points the spec's
  `route.config_env` (`OPENCODE_CONFIG`) at the first; `None` adds and writes nothing.
  `start_cli_route(access, agent, spec, sources, model, session_dir)` (`agent` the spec's `RoutedAgent`) resolves the chosen account
  (`route_on_account`), writes the files and records `provider-account.yaml`; `resume_cli_route`
  re-resolves the record and writes the files again. opencode-cli and muse-cli use them.
  `launch_model_for(spec, routed, model)` is the model the launch names itself: blank for a routed
  spec with a `route.config_env` (OpenCode — the route's `--model tddy-route/<model>` names it), the
  session's own otherwise (Muse Code's route is the key alone).
- `tool_session_route.rs` routes a **tool session** (headless `tddy-coder`):
  `tool_session_route_json(access, agent, sources, model) -> Result<Option<String>, Status>` returns
  `None` when nothing is chosen (the vault is never read), refuses `INVALID_ARGUMENT` for an empty
  agent and for an agent that is not a harness (`stub`, a specialized definition), and otherwise
  resolves through `resolve_session_route` (Cursor refused there) into
  [route-file JSON](../../tddy-agent-backend/docs/architecture.md#routed-backends-provider_route_file-backendrouted).
  `spawn_tool_session` resolves it before anything is created and sets
  `ToolSpawnPlan.provider_route_json`; `tddy-spawn` writes it to `<session_dir>/provider-route.json`
  (`0600`, chowned to the session user) and passes `--provider-route-path`. Resume calls
  `resumed_tool_session_route_json`, which re-resolves the start's `provider-account.yaml` record.
- `GrillMeConversationSpawnHandler` passes `RouteSources::default()`: a spawned conversation runs on
  its vendor.

Tests: `src/session_provider_route_tests.rs` — an unlocked in-memory vault holding a Meta account gives the
PTY env and records the account and model but never the key; a start choosing nothing, a locked
vault, an unknown account, Cursor, an empty model and a sandboxed start are each refused or left on
the vendor as above; the request mapping; and resume with a record, with none, and after the account
was removed. `src/tool_session_route_tests.rs` — a Codex tool session on Meta gets a route file with
the Responses provider and the key; Cursor, a specialized definition and an empty agent are refused;
choosing nothing gives no file; every Responses preset in `tddy_accounts_records::presets()` is declared to
Codex under its own label. `src/default_route_tests.rs` — over an in-memory vault whose Meta account is the
claude-cli default: a start naming nothing reads it and runs on Meta; an explicit built-in choice
overrides it and needs no unlocked vault; a locked vault refuses a start naming nothing; another
harness has no default.

The vaults reach this crate as `CredentialVaults` (`tddy_credentials_api::api`), read through
`tddy_accounts_records` (`records_of`, `stamp_account_identity`), and the prompt for a locked one as
`VaultGate` (`tddy_accounts_api::api`); it names no implementation of either. The daemon installs
`tddy_accounts::DaemonVaultGate`; a host with no gate asks nobody. The suites that unlock a sealed
vault are in `tddy-session-lifecycle/whole/wiring-tests`.

## Placement and the session's git environment

`placement.rs` classifies where a start's codebase goes: `CodebasePlacement` (co-located, split, or
sandboxed), `PlacementRequest` (everything a start says about it, gathered into one value) and
`classify_placement`, which refuses any request asking for more than one placement and names both it
found. `classify_start_placement` applies it to a `StartSessionRequest` (refusal as `INVALID_ARGUMENT`)
for `svc_start_session_core.rs`, and `LaunchSessions::managed_recipe_for` resolves the workflow recipe
a managed codebase runs. Every recipe is resolved through the `WorkflowRecipes` port of
`tddy-workflow-recipes`' api, which the composition root installs on the session host
(`DaemonSessionHost::with_workflow_recipes`); without it a start or resume that names a recipe is
refused with `FAILED_PRECONDITION`, "this session host was given no workflow recipes".

`session_git.rs` builds the git environment a session's own commits are made under:
`session_git_environment(&ActingIdentity)` (and `session_git_environment_of(&GitIdentity)`) returns the four
`GIT_AUTHOR_*` / `GIT_COMMITTER_*` variables plus `GIT_SSH_COMMAND` pointing at the session's
`git-ssh` wrapper (`session_ssh_key.rs::AGENT_GIT_SSH_COMMAND`), from the identity and nothing else, so the identity and the token that pushes it come from one value.
It is not the identity of a work-in-progress snapshot, which the daemon signs as itself.
`session_acting_identity.rs` is its caller; the suite is `tests/session_git_identity.rs`.

`session_ssh_key.rs` answers a local session's agent's `ssh-key` toolcall request
(`SessionSshKeyHandler`, the sibling of `session_acting_identity`'s `github-token` handler): it
settles the key the request's destination needs as the session's OS user —
through the `KeySettler` port over `OsUserShell`, the owner asked with the mid-session
wait and the `{session, AgentGit}` context, the key loaded for the configured lifetime — and
answers `Ready` (carrying the settled agent's socket as `agent_socket` when the key is in an agent on this host), `Refused`, `Expired` or `Cancelled`. It publishes no notification itself; the
prompt registry that raises the prompt does.

`target_ssh_key.rs` is the activity service's `OwnSessionSshKeys` port (`DaemonOwnSessionSshKeys`, built by
`TargetSessionsSshKeys` from `LaunchSessions`): a session whose record names no target is settled on this
host by `SessionSshKeyHandler` (its OS user's agent socket from the `AgentSocketResolver`); one with a target
by `TargetSshKeyHandler`. Both need the session's recorded `owner_subject`, which every CLI start, resume
(backfilled from the caller when absent) and spawned child now records — `SessionAccountAccess::subject()` is the
child's.

A target start of an agent **without** `Capability::Hooks` now installs the `tddy-tools` shim on the target
and follows its hook log: `harness_launch.rs` keys both on the hook token, and every CLI start has one. That is
what lets the target's `git-ssh` reach the real `tddy-tools` through the shim.

Neither module names LiveKit, and `tddy-daemon-livekit` declares neither.

## Session RPC handlers

`session_coordinate_handlers.rs` holds list, start, connect, the worktree snapshot and the streamed start,
as `impl LaunchSessions`. The list builds each entry with the free function `session_entry_from_listing`;
how an entry's orchestration mark and liveness are spelled on the wire is `session_entry_wire.rs`.
Its siblings `svc_resume_session.rs` (`resume_session_at_session_coordinate`), `svc_signal_delete_session.rs`
and `svc_rename_session.rs` (`rename_session_at_session_coordinate`: token → OS user → session directory →
`tddy_core::session_display_name::rename_session`; a missing record is `NOT_FOUND`, a refused name
`INVALID_ARGUMENT`) are also `impl LaunchSessions`. A listed entry carries the record's `display_name`. `DeleteSession` kills a tmux-run session's tmux session first (`kill_recorded_tmux_session`, as the
session's OS user): a recorded one that cannot be killed refuses the delete with the session intact; with an
unreadable `.session.yaml` it kills `tddy-<session id>` anyway and only logs a tmux that cannot be run.

`LaunchSessions::live_sessions()` (`svc_signal_session.rs`) is the daemon's live set — the terminal
manager's `live_agent_sessions()` united with the sandbox manager's `live_sessions()` — which `ListSessions`,
the ensure-home check and the branch-owner scan of a start read ([Session
liveness](../../../docs/ft/daemon/session-liveness.md)). Every stop runs as a `terminate_session`
task (`terminate_task.rs`) and the RPC answers once the agent is gone; see [Session stops run as
tasks](../../../docs/ft/daemon/background-tasks.md#session-stops-run-as-tasks). `DeleteSession` runs the
termination first and then stops every terminal of the session (`cli_manager.stop_session`) and its sandbox,
and signals no recorded pid. `terminate_session_dir` resolves the session's `StopTarget` (`stop_target.rs`:
the process tab, the local tmux run's pane, the sandbox runner, or the main PTY child — each by pid and
start time) and spawns the task with the caller's `StopCause`; with nothing held it answers `ALREADY_GONE`.
A `tool` session, which holds no terminal, is stopped through its process tab's holder.
It then removes the session pointer (`<session_dir>/session.json` plus the `bin/tddy-tools`
wrapper) the `.session.yaml` records, on the ssh target it records when it records one
(`remove_recorded_session_pointer`, on a blocking thread), so a kept session directory points no
shell-run `tddy-tools` at a session that is gone.

`delete_session_as` is refused `ALREADY_EXISTS` while a close holds the session, and so is
`resume_session_at_session_coordinate`, through the **`SessionClosesInFlight`** port of
`LaunchSessions` (`session_closes`; the host's `SessionCloses`). `end_everything_running` ends the main
— not on the target of a session a close already ended (`worktree-removed` marker and a target tmux
run: `closed_on_its_target`) — then every other tab and conversation through the **`SessionTabEnding`**
port (`session_tabs`, the host's close code), which refuses a tab roster that cannot be read.
`delete_what_peers_hold` deletes the split codebase half and every agent clone;
`remove_the_target_worktree` removes the worktree on the session's target while the record still names
it, and leaves a closed session's target alone.

### `ConnectSession` and the session-reach port

`ConnectSession` resolves the session, then reports a **reach**: for a session whose type this daemon
facilitates and which records a checkout, `tell_the_reach` calls
[`SessionReach::session_reached`](../../tddy-daemon-extensions/docs/extension-ports.md) with the
session and the transport the request arrived on (`request.metadata().transport()`, stamped by the
receiving host). The port decides what that costs the caller, and its error fails the request, so
`ConnectSession` itself opens no room and awaits LiveKit for no caller: a host with nothing wired
holds `NoSessionReach`, and with the LiveKit plugin wired only a caller that arrived over LiveKit
waits. The reply is dial-in metadata: the session's terminal room for a session whose recorded type
launches `tddy_coder` (`recorded_session_launch`), and empty LiveKit coordinates for every other — a
CLI harness session (`claude-cli`, `cursor-cli`, `opencode-cli`) or a `workspace` session (the room
those coordinates would name is the session's *terminal* room, which those types do not have).

"Facilitated here, over a checkout this daemon holds" is one rule, `facilitated_checkout(metadata)`,
answering `NotFacilitated`, `NoCheckout` or `Checkout(path)`. `ConnectSession` and an integration's
own RPC (through `ReachableSessions::resolve`) both apply it, so the two cannot disagree about which
sessions get a room. Its type half is `session_type_is_facilitated_here(session_type)` — every CLI
harness session type the registry holds (`claude-cli`, `cursor-cli`, `opencode-cli`) runs an agent
here, so it has a session room of its own; a `workspace` or `tool`
session does not. It lives here rather than in the LiveKit plugin because it is a statement about
session types, not about any transport.

This crate names no LiveKit crate. It reaches the plugin only through ports: `LaunchSessions` holds
`Arc<dyn SessionRooms>` and `Arc<dyn RoomAdmission>`, routes with
`tddy_host_service::peer_routing::PeerRouting` and `tddy_daemon_kernel::peer_forwarding::classify_peer_route`,
forwards a start with `tddy_daemon_kernel::peer_calls`, and measures a checkout for
`GetWorktreeSnapshot` with `tddy_worktree_service::worktree_measurement::snapshot_worktree_within`.

## Stacked, child and conversation spawns

| Module | Holds |
|---|---|
| `work_item_start_files.rs` | `work_item_files_for_start` and `LaunchSessions::start_request_with_work_item_files`: wherever a start request names a work-queue parent and a `work_item_id`, the item's files are appended to its attachments — as `HostDocumentRef`s under the `WORK_QUEUE_FILE` scope naming the queue owner's host and session, read from the queue through this daemon's handler (which forwards an address a peer holds). Applied at every materialization seam — `svc_start_session_core`, `tool_session_spawn` and the CLI harness prelude — so a child of an item carries the item's files however it was started; a start naming neither returns untouched, so a host without the work-queue families serves ordinary starts |
| `work_queue_parent.rs` | `WorkQueueParentHost` on the handle |
| `conversation_spawn.rs`, `conversation_spawn_handler.rs` | `recipe_enables_conversation_spawn`, `session_tool_role` (a session's project-home tool entitlement: project-home, conversation spawner, ordinary), `conversation_branch_slug`, `GrillMeConversationSpawnHandler`, and its `impl` (the universal start: `start_conversation` / `conversation_start_status` / `cancel_conversation_start` over the orchestrator's start ledger) |
| `conversation_start.rs` | `LaunchSessions::begin_recorded_start` (refuse-before-begin, the streamed start, recorded in a start ledger) and `cancel_recorded_start` (local task or the peer's `CancelTask`), and `StartedSessionListings` — shared by the project-home `StartSession` tools and the conversation-spawn handler |
| `svc_pr_status_for_caller.rs` | the managed-workflow helpers and the stack-link half (`resolve_chain_base_ref_status`, `link_work_item_to_spawned_branch`, `record_spawn_on_stack_node`) |
| `managed_launch.rs`, `worktree_source.rs` | `ManagedLaunch`, `prepare_managed_workflow_inner`; `WorktreeSource` and `refuse_a_home_checkout_path` — the refusal a start that names a project's home area (`<repo>/.worktrees/<project>/homes/<session_id>`, or the legacy shared `<project>/home`) as its `repo_path` is answered with, naming the home's session: a session is never placed in another session's home |
| `conversation_worktree_op.rs`, `family_proto_bridge.rs` | the conversation-worktree operation a jail relays; the family proto bridge |
| `session_acting_identity.rs` | `SessionAccountAccess::session_identity`, `SessionIdentity`, `SessionGithubCredential` (pinned to the start's outcome) and `project_github_token`; see [session identity](../../tddy-session-lifecycle/docs/session-identity.md). `session_acting_identity/local_gh.rs` holds a Local gh session's credential handling |
| `host_session_service.rs` | `HostSessionService`, its registry and the session probe: the JSON service behind the host-session socket; see [host-session service](./host-session-service.md) |
| `host_session_socket.rs` | `HostSessionSockets`: the registry and session probe of the host-session service, built with `new(framing, fs)`: the wiring passes in the stdio framing and the filesystem port. On a server daemon `serve_on(agent_tool_sockets)` serves it on each OS user's one daemon socket, registered as a `UserScopedService` (`HostSessionUserService`), and `ensure_bound` answers that socket's path; an embedded host binds its own `<data dir>/run/<user>/host.sock` through `tddy_daemon_kernel::owner_socket::bind_owner_only_on` (`OwnerSocketKind::HOST_SESSION`). The supervisor hands a daemon only its `user.<os user>` sockets, so there is no inherited host-session socket to adopt |
| (agent-tool socket) | not here: `LaunchSessions.agent_tool_sockets` is `tddy_daemon_kernel::agent_tool_sockets::AgentToolSockets`. `LaunchSessions::agent_tool_socket_of(os_user)` (`cli_agent_steps.rs`) resolves the session user's daemon socket (`<data dir>/run/<user>/daemon.sock`, or the one `tddy-supervisor` handed over) with `ensure_bound` **before anything is cut**, mapping a refusal to `FAILED_PRECONDITION`; every CLI start and resume (`cli_branch_starts.rs`, `opencode_cli_spawn.rs` via `CliSessionStart.agent_tool_socket`, `resumed_session_wiring`) passes the path down to the hooks, the notify pairs and the project-home main's `TDDY_REMOTE_DAEMON_SOCKET` (`project_home_launch.rs`). `hooks_report_over_the_agent_tool_socket(spec)` probes the spec's adapter alone |

## Edges

`tddy-agent-launch` depends on `tddy-session-split`, `tddy-cli-sessions`, `tddy-session-agents`,
`tddy-session-files`, `tddy-session-activity`, `tddy-daemon-livekit` and `tddy-daemon-kernel` among the
receivers, and on none of `tddy-session-lifecycle`. Nothing in `tddy-session-split`,
`tddy-session-agents`, `tddy-session-files` or `tddy-cli-sessions` depends on it.
