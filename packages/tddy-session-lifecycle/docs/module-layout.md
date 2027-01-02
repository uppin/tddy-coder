# Module layout

`tddy-session-lifecycle` is the daemon's **wiring crate**: it holds `DaemonSessionHost`, the builders
that assemble it, the port implementations that connect the host to the crates that own each topic, and
the facades that keep every `tddy_session_lifecycle::…` path resolving. It holds no topic code: every
topic lives in a receiver crate below it, and no receiver depends on this crate, normal or dev. The RPC
surface is [session-service.md](session-service.md); the test suites are [test-suites.md](test-suites.md).

## Sizes, and how they are counted

About **5.6k production lines** in 39 non-test `src/*.rs` files. The largest whole file is
`coding_agent_launcher.rs` (1,071 lines); `connection_service.rs` came under budget with the
`#bounds` daemon-host sweep (413 whole lines, 288 by `tddy-tools restructure lines`), which closed
its [`code-issues/`](code-issues/oversized-file-connection-service.md) record. One function is over 150
lines, `handle_rpc` in `daemon_rpc_handler.rs` (185, the RPC dispatch table),
in [`code-issues/`](code-issues/complexity-daemon-rpc-handler-handle-rpc.md). The size is above the ~4.5k the
wiring definition projected, by the 366-line `test_util` (ungated: the tests of `tddy-daemon` and
`tddy-daemon-rpc` name `tddy_session_lifecycle::test_util`, so a `test-util` feature would put feature lines
in their manifests) and by the facade lines for each receiver, in
[`docs/dev/todo/2026-10-08-session-lifecycle-test-util-is-not-gated-behind-a-test-util-feature.md`](../../../docs/dev/todo/2026-10-08-session-lifecycle-test-util-is-not-gated-behind-a-test-util-feature.md).

A **production line** is a line of a `src/` file outside every `#[cfg(test)] mod x { … }` block, with test
files excluded: those declared behind `#[cfg(test)] mod x;` and `*_tests.rs`. This is the
**inline-test-block rule**; the script that applies it is in the change history,
[`2026-09-23-carve-lifecycle-destructure`](../../../docs/dev/changesets/2026-09-23-carve-lifecycle-destructure.md#loc-assessment).
Counting only to a file's first `#[cfg(test)]` gets this crate wrong: `connection_service.rs` declares
`#[cfg(test)] use` lines near its top.

**The wiring definition:** no function in this crate does more than construct, delegate or implement a
port. The exceptions are listed under [What stays, and why](#what-stays-and-why).

## What the host is assembled over

`DaemonSessionHost::new` takes a `HostAssembly` (the `contract/` part): the sandbox ports, the git resolver and the stdio framing. The
OpenSSH shells are installed with `with_ssh_shells`; a host without them refuses a tool call of a session on an ssh host. The program
that builds the host chooses every implementation, and a test takes `a_host_assembly()` from the `testing/` part.

## `connection_service`: the RPC host

`connection_service.rs` holds `DaemonSessionHost` (every field private), its `mod` declarations, and the
`pub use` blocks that re-export each receiver's modules at their old paths. Each `svc_*` file is a child
module, so it reads the host's private fields directly and needs `pub(super)` at most.

| File | Holds |
|---|---|
| `connection_service.rs` | the struct — its 43 constant fields regrouped into `svc_host_groups.rs`'s `HostPorts` (`ports`), `HostInstalls` (`pub(crate) installs`) and `HostRegistries` (`registries`), one field per group, every other field as it was — the `mod` lines, the facade blocks ([facades](#modules-that-live-below-this-crate-and-their-facades)), the re-export of `ROSTER_KEEPALIVE_INTERVAL` (the constant itself is in `connection_service/roster_keepalive.rs`) and the compile-time check that two keepalives fit inside a relay's idle deadline |
| `svc_host_groups.rs` | the host's constant field groups, regrouped out of the struct by the `#bounds` daemon-host sweep (operator-consented hand regrouping): `HostPorts::unwired()` (the no-op ports), `HostInstalls` (the `None` slots the `with_*` builders fill; its `rpc_families` field is `pub(crate)`, the reach the field had on the host) and `HostRegistries` (the fresh in-memory stores) — the fields' doc comments moved with them |
| `svc_host_builders.rs` (children `rpc_activity.rs`, `svc_room_builders.rs`, `stores.rs`, `svc_credential_builders.rs`) | `DaemonSessionHost::new(…, coding_agents)` (its `agent_tool_sockets` defaults to a `PerOsUser` `AgentToolSockets`; `with_agent_tool_sockets` installs the runtime's, `agent_tool_sockets()` shares it; `with_host_sessions_merged(merged)` serves the host-session service on those per-user sockets for a binary host, while an embedded host keeps binding its own host sockets) and every `with_*` / `set_*` builder — the five room-port builders (`with_room_admission`, `_directory`, `_broadcast`, `_tokens`, `_connector`) in `svc_room_builders.rs` — and the "sandbox RPC bridge not installed" refusal a sandboxed start meets when the runtime never called `install_sandbox_rpc_bridge` |
| `svc_reachable_sessions.rs` | `with_session_reach` and `impl ReachableSessions for DaemonSessionHost`, the host as a [session-reach extension](../../tddy-daemon-extensions/docs/extension-ports.md) sees it |
| `handler_state.rs` | the per-topic builders: `agent_roster()`, `split_sessions()`, `launch_sessions()`, `attachment_state()`, `presenter_observer_deps()`, and the free-function delegate `session_dir_for` |
| `daemon_rpc_handler.rs` | `DaemonRpcHandler` — the struct and its `host()` upgrade (moved here from `connection_service.rs` by the `#bounds` daemon-host sweep; `pub(super)`, constructed by `svc_host_builders.rs`) — and its `HostRpcHandler` impl: `handle_rpc` dispatches what a jail's bridge relays (family B, `SessionAgentService`), and `BoundJailSession` names the session the jail serves |
| `svc_agent_host_ports.rs` (child `session_room_opening.rs`) | the one `impl AgentHostCallbacks`, `impl SplitHost` and `impl LaunchHost` for the host, and the host's `ensure_session_room` |
| `svc_agent_roster_wiring.rs`, `svc_conversation_worktree_wiring.rs`, `svc_session_identity_wiring.rs` | the host's `RemoteSnapshotSource` impl, its serving of a jail-relayed `ConversationWorktree` request, and the session-identity methods (up to 57 lines each) |
| `svc_list_exec_tools_wiring.rs` | `list_exec_tools_from_jail`: a jail-relayed `ListExecTools`, answered by the installed `OfferedTools` for the jail's own session's recorded role; a request naming another session is `PERMISSION_DENIED`, and a host with no tools installed answers `FAILED_PRECONDITION` |
| `svc_host_builders/svc_session_tools_builder.rs` | `with_session_tools`, which takes the three exec-tool ports of `tddy-tool-engine/api` (`SessionTools`) and hands the local one to `tddy-daemon-sandbox` |
| `svc_agent_roster_delegators.rs`, `svc_launch_delegators.rs`, `svc_split_delegators.rs` | the one-line host methods a consumer or an in-crate test still calls, forwarding to the topic handle |
| `svc_resolve_os_user.rs` | the host's routing delegations and its `resolve_exec_tool_worktree`; `resolve_os_user` is the receiver's, re-exported here as `connection_service::resolve_os_user` |
| `local_exec_tools.rs` (children `local_exec_tool_dispatch.rs`, `user_tool_shells.rs`) | where an exec tool runs on this daemon (a jail, a session's checkout — routed through `OsUserShell` for cross-user supervised sessions via `UserToolShells` — or a hosted agent clone), shared by the host and `tddy-daemon-rpc`'s exec-tool family |
| `svc_shut_down_children.rs`, `terminal_bridge_impl.rs` | shutdown of a host's children — first the termination phase (`svc_shutdown_terminations.rs`: one `terminate_session` task with `StopCause::Shutdown` per non-tmux main, process tab and sandbox runner, awaited together with 5 s progress lines), then the CLI sessions, the workspace jails, then (last, so an agent still reporting is answered) `AgentToolSockets::stop_serving`; the host's terminal bridge |
| `svc_demo_vm_ports.rs` | `with_demo_vm`, which installs the `demo_vm.DemoVmService` the daemon built, `demo_vm_entry`, and the service of a host given none, which refuses every call |
| `svc_close_session.rs` (children under `svc_close_session/`) | `PreviewCloseSession` and `CloseSession`, the close task and the closes in flight — laid out in [session-service.md § Closing a session](session-service.md#closing-a-session-svc_close_session) |
| `svc_terminal_ports/session_tabs.rs` | a session's tabs beside its main as its end sees them (`tabs_beside_main`, which refuses an unreadable roster), ending each with its session, and the survivor checks (`local_tmux_survives`) |

### Ports, and the peer-routed wrappers

| File | Holds |
|---|---|
| `svc_session_lifecycle_ports.rs` | the `SessionHandler` / `SessionService` impls, each entry a call to the launch handle |
| `svc_session_agent_ports.rs` | the host's session-agents impl |
| `svc_session_agent_ports/svc_session_agent_port_adapters.rs` | the five port adapters, which hold the `AgentRoster` handle and call it |
| `svc_session_agent_ports/svc_peer_routed_session_agents.rs` | `PeerRoutedSessionAgents`: routes on `daemon_instance_id` and forwards the request to the owning peer |
| `svc_session_files_ports.rs` | the host's session-files impl |
| `svc_session_files_ports/svc_peer_routed_session_files.rs` | `PeerRoutedSessionFiles` |
| `svc_activity_ports.rs` (children `hook_delivery.rs`, `orchestrator_message.rs`, `orchestrator_presence.rs`), `svc_terminal_ports.rs` | the activity and terminal families' ports. `orchestrator_message.rs`: `DaemonSessionHost::post_remote_message_to_orchestrator`, which `hook_delivery.rs`'s `post_message_to_orchestrator` serves — a target child's `TddyMessage` published as the `message` record `PostSessionMessage` writes, to the orchestrator the child's changeset names on this daemon (refused for no bus, no orchestrator, one on another daemon, or a text `PostSessionMessage` refuses) |
| `svc_terminal_ports.rs` — `TmuxMainReattach` | the daemon's `MainReattach` port (`#tmux-agent` 2/3): re-attaches a tmux-run session's `main` terminal on the first stream, input or history read that finds none, through `tddy_agent_launch::claude_cli_tmux::reattach_recorded_main` with the daemon's data dir; single-flight per session (a per-session gate, forgotten by the last access out), and a main already registered when the gate opens answers `true` without attaching |
| `svc_terminal_ports/recorded_tabs.rs` | what the daemon's `CliManagerTerminalRoster` does beyond spawning (`#session-liveness` 2/4): `start_tab` — one method per kind (`start_shell_tab`, `start_agent_tab` — through `new_agent_tab`, which records the tab's `conversation_id` and `resumable`, `start_tmux_attach_tab`, `start_tmux_new_tab`, `start_agent_in_tmux`) returning the tab with the chain it was launched through; `record_started` (a tab that cannot be recorded is stopped and its start fails); `close_tab` (end the tab — its tmux session first, for a wrapped one — and `forget` it from the roster); `recorded_chains` for `launch_chains`. `wrapping.rs` holds `WrappingTmux` / `wrapping_tmux` — the tmux session a tab's recorded chain says wraps its agent, here or on the session's target. A submodule, so `connection_service.rs` declares nothing for it |
| `svc_terminal_ports/jailed_tabs.rs` | a sandboxed session's jailed shell and agent tabs (`#session-liveness` 5/8, 7/8): `start_jailed_agent_tab` (the same refusals and launch as the shell's; the tab's conversation minted by `new_agent_tab`'s rule, the jail started with `TabJails::start_agent`, `[sandbox, agent]` recorded, the jail stopped when the roster cannot be written) and `start_jailed_shell_tab` (refuses a session that is not sandboxed `FAILED_PRECONDITION`; builds the `TabJailLaunch` for the session's OS user, login shell and the request's token; starts the jail through `TabJails` and the roster's `TabJailSpawn`; records `[sandbox, shell]`, stopping the jail when the roster cannot be written) and `listed_jailed_tabs` (each live tab jail, listed as `bash`, or as its agent's kind for an agent tab). `DaemonTerminalSessionStore` resolves any non-main id of a sandboxed session through `tab_terminal` (a tab jail, else the terminal manager), and `shut_down_children` stops every main jail and every tab jail. A submodule, so `connection_service.rs` declares only the two host fields |
| `svc_terminal_ports/target_tabs.rs` | a target session's shell tab (`#session-liveness` 6/8): `start_target_shell_tab` (the session's target resolved through the roster's `TabTargetShell` as the caller's `subject`, the login shell launched on the target by `launch_tab_on_target` in the session's worktree there, `[target, shell]` recorded — a tab that cannot be recorded is stopped), `target_sessions_host_directory` (where a tab "On this host" of a target session runs: the session's directory here) and `records_a_target`. `DaemonSessionHost::with_tab_target_shell` injects a double. A submodule, so `connection_service.rs` declares only the host field |
| `svc_terminal_ports/target_agent_tabs.rs` | a target session's agent tab (`#session-liveness` 8/8): `start_target_agent_tab` — the target resolved as for a shell tab, the tab settled by `new_target_agent_tab` (bare command, chat minted on the target), launched by `launch_agent_tab_on_target`, `[target, agent]` recorded (a tab that cannot be recorded is stopped). Routed from `TerminalRoster::start` ahead of the host path |
| `svc_reattach_live_tmux_tabs.rs` | `DaemonSessionHost::reattach_live_tmux_tabs() -> ReattachReport { reattached: Vec<ReattachedTab>, left: Vec<LeftTab { reason }> }`: once at daemon startup, every session under the data dir's roster is read and each `tmux` node whose tmux session is alive is re-attached as the OS user it records — `main` through the single-flight `TmuxMainReattach::attach`, a tab through `reattach_terminal` after serving that user's agent-tool socket; a tab with no OS user, agent or worktree, or a gone tmux session, is left with the reason. A session whose [agent-run record](../../../ft/daemon/session-liveness.md#the-agent-run-record) says its agent ended, or that carries the `worktree-removed` marker, is left for the whole session without probing (`AgentEnded`, then `Closed`); a session with no record re-attaches as before. A session with no roster falls back to `.session.yaml`'s main `tmux_session`, the OS user being the configured one whose tmux holds it. A re-attached `main` also resumes its token-file renewal from the token file on disk (`LaunchSessions::resume_session_token_file_renewal`, [session token file](../../tddy-agent-launch/docs/agent-token-renewal.md)). Its own module because `connection_service.rs` is over its size budget |
| `svc_terminal_ports/tmux_host.rs` | `HostTmux`, the daemon's `TmuxHost`: `list` runs `tddy_cli_sessions::tmux::list_tmux_sessions_with_runner` as the asking OS user, off the executor. The tmux helpers the roster builds tabs with (`tmux_attach_argv`, `tmux_session_name`, `tmux_binary`, `ensure_reachable_here`, `ensure_tmux_new_tab_session`, `AgentTmuxStart`) live in `tddy_cli_sessions::tmux`. Every tab the roster starts is given the session's `os_user` (`recorded_tabs.rs`, `jailed_tabs.rs`): shell and agent tabs spawn through the supervisor when it brokers that user, a new agent tab resolves and mints as the user (`new_agent_tab(…, os_user)`), and a tmux-wrapped agent tab's pane environment is written by the user (`supervised_shell_for_user`). A submodule, so `connection_service.rs` declares nothing for it |
| `svc_terminal_ports/recorded_worktree.rs` | `recorded_worktree`: where a stopped session's tabs start — the worktree its session directory records under the daemon's data dir, or `FAILED_PRECONDITION` naming the session. A submodule, so `connection_service.rs` declares nothing for it |

The `PeerRouted*` wrappers stay in this crate rather than in `tddy-session-agents` and `tddy-session-files`:
the routing needs the eligible-daemon roster and the common room slot (`PeerRouting`, from `tddy-host-service`),
and those crates deliberately do not grow a transport.

### Other files at the crate root

| File | Holds |
|---|---|
| `lib.rs` | the facades below, `SessionError`, and the `pub mod` declarations |
| `handler.rs`, `service.rs` | `SessionHandler`, `SessionStartEventStream`, `SessionServiceImpl`, `build_session_entry` |
| `rpc_families.rs` | the `DaemonRpcFamilies` port ([session-service.md](session-service.md)) |
| `terminal_session_adapter.rs` | the terminal RPC adapter over `CliSessionManager` |
| `session_dir_recorded_history.rs` | `SessionDirRecordedHistory`, the daemon's `RecordedTerminalHistory`: a stopped session's `main` answered from `<data dir>/sessions/<id>/terminals/main.capture` (any other terminal id, a missing file and an unreadable one — logged — are `None`); re-exports `main_capture_recording_path` / `MAIN_CAPTURE_RECORDING` from `tddy-cli-sessions` |
| `session_agent_clone.rs` | `clone_worktree_path`, plus a re-export of `tddy_session_agents::session_agent_clone`; the function is unreferenced |
| `session_notifications.rs` | a facade over `tddy_session_activity::session_notifications` and `session_notification_publishing` |
| `agent_run_records.rs` | `record_agent_runs(starts, ends, sessions_base_for, daemon_os_user)`: the forwarder that writes each session's [agent-run record](../../../ft/daemon/session-liveness.md#the-agent-run-record) from the terminal manager's announcements — `running` from a start, `ended <outcome>` from an end whose cause is not the daemon's shutdown, in `<sessions base of its OS user>/sessions/<id>`; an announcement whose owner has no sessions base is logged and dropped |
| `claude_cli_session.rs`, `work_queue_rpc.rs` | historical-path re-exports of `cli_session_manager` and `tddy_work_queue::rpc` |
| `test_util.rs` | the shared fixtures of the integration suites (ungated; see above). Its tool hosts are `tddy_test_hosts::a_tool_host()` — `tddy-test-hosts` is a normal dependency because this module is public, which is why that crate carries no sandbox dependency |

## What stays, and why

- **The host, its builders and its port impls**: they name `DaemonSessionHost`'s private fields. A receiver
  cannot, so each topic sees the host through an owned handle it defines (`AgentRoster`, `SplitSessions`,
  `LaunchSessions`) and a callback trait (`AgentHostCallbacks`, `SplitHost`, `LaunchHost`) the host
  implements here.
- **`PeerRouted*` and the port adapters**: see above.
- **`local_exec_tools.rs`**: the local exec-tool dispatch, kept in the wiring crate with its
  `run_exec_tool_locally` child because the host and `tddy-daemon-rpc` share it.
- **`svc_resolve_os_user.rs`**: routing delegations and `resolve_exec_tool_worktree`, which read host fields.
- **`coding_agent_launcher.rs`, `coding_agent_as_user.rs`, `coding_agent_relay.rs`**: the daemon's
  `CodingAgentLauncher` — the port implementation that needs the daemon's config, vaults, tokens and
  privilege, so it cannot live in `tddy-coding-subagent`, whose interface declares the port. See [coding-agent-launcher.md](coding-agent-launcher.md).

## Per-topic state, and who defines it

Each topic reads the host fields its bodies need through a value the host builds in `handler_state.rs`.
The value and its methods are defined in the receiver, so an inherent `impl` moves with its type.

| Topic | State value | Defined in | Built by `DaemonSessionHost::…` |
|---|---|---|---|
| Agent clones and roster | `AgentRoster` (the twelve roster fields owned, plus `host: Arc<dyn AgentHostCallbacks>`) | `tddy-session-agents` (`agent_host_callbacks.rs`) | `agent_roster()` |
| Split sessions | `SplitSessions` (the host's split fields, the `AgentRoster` handle and `host: Arc<dyn SplitHost>`) | `tddy-session-split` (`split_ports.rs`) | `split_sessions()` |
| Launch | `LaunchSessions` (the host's launch fields and the topic handles) | `tddy-agent-launch` (`launch_ports.rs`) | `launch_sessions()` |
| Attachments | `AttachmentState<'a>`, borrowed for one call | `tddy-session-files` (`svc_materialize_staged_attachment.rs`) | `attachment_state()` |
| Presenter observer | `PresenterObserverDeps` | `tddy-session-activity` (`presenter_observer_spawn.rs`) | `presenter_observer_deps()` |

The three callback traits are implemented once, in `svc_agent_host_ports.rs`:
`AgentHostCallbacks` (the agent topic's), `SplitHost: AgentHostCallbacks` (`start_workspace_session`,
`delete_session`, `session_files`, `session_agents`) and `LaunchHost` (`sandbox_rpc_handler`, `work_queue`,
`session_account_access`, `session_identity`).

## Modules that live below this crate, and their facades

Each topic keeps its `tddy_session_lifecycle::…` path through a facade in `lib.rs` (or, for a `pub(crate)`
module, in `connection_service.rs`), so `tddy-daemon-rpc`, `tddy-daemon` and `tddy-telegram-control` name
them exactly as they name this crate's own modules.

| Module | Lives in | Facade here |
|---|---|---|
| `cli_session_manager`, `session_toolcall` | `tddy-cli-sessions` | `pub use tddy_cli_sessions::{cli_session_manager, session_toolcall};` |
| `cursor_cli_spawn` and the other launch modules a consumer names | `tddy-agent-launch` | `pub use tddy_agent_launch::cursor_cli_spawn;`, and `pub use tddy_agent_launch::{…}` blocks in `connection_service.rs` |
| the split topic's public items (`resolve_tddy_tools_path`, `service_util`'s two `pub use`, `workspace_session`) | `tddy-session-split` | `pub use tddy_session_split::{…}` in `connection_service.rs` |
| `config`, `relay_idle`, `local_token_tonic_adapter` | `tddy-daemon-kernel` | `pub use tddy_daemon_kernel::config;` and `pub use tddy_daemon_kernel::*;` (`agent_list_mapping` moved into the kernel's `:api`; its callers import `tddy_daemon_kernel_api::api::agent_list_mapping` directly) |
| `peer_routing` | `tddy-host-service` | `pub use tddy_host_service::peer_routing;` |
| the ten session-file modules, `attachment_progress`, `svc_materialize_staged_attachment`, `session_attachment_materialization` | `tddy-session-files` | `pub use tddy_session_files::{…};`, and `pub(crate) use tddy_session_files::attachment_progress::*;` |
| `session_reader`, `user_sessions_path`, `session_deletion`, `session_list_enrichment`, `presenter_intent_client`, `presenter_observer_task`, `remote_git_pack_execution`, `session_notification_publishing`, `session_notification_subscribers` | `tddy-session-activity` | `pub use tddy_session_activity::{…};` |
| `agent_host_callbacks`, `agent_roster`, `roster_replacement`, `seeded_clone_guard`, `seed_codebase`, `peer_session_answer`, `session_dir_lookup`, `svc_provision_agent_clone`, `svc_start_hosted_agent_clone`, `svc_ensure_session_room_for_agents`, `svc_resolve_listed_worktree`, `svc_turn_end_reporter` | `tddy-session-agents` | `pub use tddy_session_agents::{…};` in `connection_service.rs` |
| `task_service`, `action_service` | `tddy-daemon-sandbox` | `pub use tddy_daemon_sandbox::*;` |
| the worktree, host and project modules | `tddy-worktree-service`, `tddy-host-service`, `tddy-projects` | named `pub use` lines in `lib.rs` |

A facade is named rather than globbed wherever the receiver has a module this crate also declares: a root
glob of `tddy-terminal-rpc` would re-export its `service`, which this crate's private `mod service;`
shadows (`hidden_glob_reexports`). Four `#[cfg(test)]` glob re-exports in `connection_service.rs`
(`service_util::*`, `agent_roster::*`, `stack_child_spawn::*`, `conversation_spawn::*`) let the host's
in-crate tests name the moved items as they always did. 37 of the named facade modules have no user in this
crate or in a consumer; they are the node's public facade by contract.

The topic detail of each receiver is in its own docs: [`tddy-agent-launch`](../../tddy-agent-launch/docs/module-layout.md),
[`tddy-session-split`](../../tddy-session-split/docs/module-layout.md),
[`tddy-cli-sessions`](../../tddy-cli-sessions/docs/module-layout.md),
[`tddy-session-agents`](../../tddy-session-agents/docs/agent-clone-roster.md),
[`tddy-session-files`](../../tddy-session-files/docs/attachment-materialization.md),
[`tddy-session-activity`](../../tddy-session-activity/docs/presenter-observer.md) and
[`tddy-daemon-kernel`](../../tddy-daemon-kernel/docs/daemon-kernel.md).

## Definitions this crate takes from below

| From | What | Instead of |
|---|---|---|
| `tddy-pty-terminal` (re-exported by `tddy-pty`) | `strip_resize`, the decoder for the in-band OSC resize `\x1b]resize;{cols};{rows}\x07` a terminal client writes into a PTY's input | a copy in the CLI session manager. `tddy-coder`'s session participant and `tddy-sandbox-runner` use the same one |
| `tddy-worktree-service` | `MpscResultStream` (with `into_receiver`), re-exported at `connection_service::MpscResultStream` | a copy in `connection_service.rs` |
| `tddy-session-activity` | the activity delta framing (`activity_delta_frames`) and the `SessionDeltaStores` port the host answers `StreamAgentActivityDelta` through, re-exported as `tddy_session_lifecycle::activity_service`. The frame-headroom `const _: assert!` moved to `tddy-daemon-livekit`'s `lib.rs`, the one crate that sees both the frame size and LiveKit's packet budget | a stale copy |
| `tddy-daemon-kernel` | `trim_to_option` | ten inline copies |

## Coupling

- **Inside the crate.** Every `svc_*` file is a child of `connection_service`, so it reads
  `DaemonSessionHost`'s private fields directly.
- **Out of the crate.** Each topic crate sees the host only through its handle and its callback trait. No
  receiver names `tddy_session_lifecycle`; the crate graph has no edge into this crate from below
  (`cargo tree -i tddy-session-lifecycle -e normal,dev --workspace` lists `tddy-daemon`, `tddy-daemon-rpc`,
  `tddy-desktop`, `tddy-telegram-control` and the dev users `tddy-model-registry`, `tddy-tool-engine`,
  `tddy-worktree-service`).
- **Between receivers.** `tddy-agent-launch` depends on `tddy-session-split`, `tddy-cli-sessions`,
  `tddy-session-agents` and `tddy-session-files`; `tddy-session-split` depends on `tddy-cli-sessions`,
  `tddy-session-agents` and `tddy-session-files`, and not on `tddy-agent-launch`; `tddy-session-agents`
  depends on neither launch, split nor `tddy-cli-sessions`; `tddy-session-files` on none of the agents,
  split or launch crates; `tddy-cli-sessions` on neither split nor launch nor agents.
- **Reverse dependencies.** `tddy-daemon-rpc`, `tddy-daemon` and `tddy-telegram-control` depend on this
  crate; `tddy-desktop` builds on CI only.

## The terminal surface

The host answers who may reach its terminals, which ones run and who drives them
(`DaemonSessionHost::terminal_session_ports`). `tddy-daemon` builds
`terminal_session.TerminalSessionService` over those answers, and a session room serves it through the
`TerminalServing` port installed with `with_terminal_serving`; a host without it refuses to open a room. The
crate names the terminal surface's interface (`tddy-terminal-rpc`'s `api/`) and its protocol
(`tddy-terminal-rpc-interface`), not its implementation. The suites that drive the real service are the
`whole/terminal-tests` (terminals, tabs, control) and `whole/cli-agent-tests` (the CLI agents) parts; the
fixtures they share with the other parts stay in `tests/`.
