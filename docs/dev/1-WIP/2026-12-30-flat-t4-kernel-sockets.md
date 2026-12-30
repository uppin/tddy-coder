# flat-t4 n65: the agent roster and split sessions off the daemon kernel (#flat-t4 65)

**Type**: Refactor
**Complexity**: 3/5
**Snapshot mode:** full

## Responsibility

- `tddy-session-agents` and `tddy-session-split` stop depending on `tddy-daemon-kernel`. They name its
  api, its config library and its privilege library.
- `tddy-daemon-kernel/api` gains one port: binding an OS user's agent-tool socket.
- The two hook-URL rules move from the kernel to `tddy-daemon-kernel-config`.
- The existing ports `UserDirs`, `AgentActivitySink`, `AgentActivity` and `ConversationFrameFeed` are
  injected into the two crates. No behaviour changes.

## Rows cut

P261 `tddy-session-agents` -> `tddy-daemon-kernel`, P321 `tddy-session-split` -> `tddy-daemon-kernel`.

No row of the node is left out.

## Boundaries

- New edges: `tddy-session-agents` -> `tddy-daemon-kernel/api`, `/config`, `/privilege`;
  `tddy-session-split` -> `/api`, `/privilege` (it has `/config`); `tddy-agent-launch` and
  `tddy-session-lifecycle` -> `/config`. All are interfaces or libraries.
- This change **adds no edge from a deep module to the implementation of another** and **no allowlist row**.
- Out of scope: P13 (`tddy-agent-launch`, n75), P289 (`tddy-session-lifecycle`, n80) and P131
  (`tddy-daemon-rpc`, n83). Those crates are edited here only where a signature or path changes.
- Size (production lines, `lines.py`): `tddy-session-agents` 7,399, `tddy-session-split` 4,179,
  `tddy-daemon-kernel` 2,090, its api 1,384, its config library 1,665. The change is about ±60 lines.
  Treatment: none.

## Prerequisites

- [oversized-file: service_util.rs](../../../packages/tddy-session-split/docs/code-issues/oversized-file-service-util.md)
  (639 lines, unclaimed): gains about 2 lines. Proceed; re-measure at wrap.
- [Two files of #flat-t4 18 over the budget](../todo/2026-12-30-flat-t4-files-over-the-line-budget.md):
  `coding_agent.rs` changes one path. Not absorbed.

## Placement

**Streak:** `#flat-t4`, node 65
**Unit:** standalone
**Base:** `master`
**Branch:** `feature/flat-t4/kernel-sockets`
**Why standalone:** its one need, n28 (#1593), is on master.

## Dependencies

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| n28 #1593 (merged) | `AgentActivitySink`, `AgentActivity`, `ConversationFrameFeed` in the kernel api | injects them | change the ports |
| n64 #1607 (open, ready) | the two crates off `tddy-session-files` | nothing; text overlap only | touch `tddy-session-files` |

Overlap with #1607, which should land first: both `BUILD.bazel` files,
`svc_ensure_session_room_for_agents.rs`, `svc_provision_agent_clone.rs`, `split_ports.rs`, `split_session.rs`, `split_claude_cli_start.rs`, `split_forward_stream.rs`,
`svc_resume_split_wiring.rs`, `svc_spawn_split_agent.rs`, `svc_start_sandboxed_codebase_session.rs`,
`split_room_hosting_port.rs` and the lifecycle's `handler_state.rs`.

Three open drafts plan to edit the same crates. Whoever lands second rebases:

- #1598 (n26, `tddy-usage`): adds a `usage` field to `AgentRoster` at the same three constructors
  (`handler_state.rs`, `clone_host_precheck_tests.rs`, `split_room_hosting_port.rs`), and edits
  `coding_agent.rs` and the session-agents manifests and wiring part.
- #1600 (n35, `tddy-service`): repoints `tddy_service` paths across `tddy-session-agents`, its suites
  included, one of which moves here.
- #1605 (n37, workflow recipes): edits the lifecycle's `handler_state.rs`.

n75, n80 and n83 need this node.

## Draft PR contract

Commit 1 is this plan. Commit 2 deletes `P261.json` and `P321.json`, so `guard_test` fails on exactly
those two edges until `/green` cuts them. No stub code. Do not merge before `/green`.

## Green wave

**Wave:** 3, ready now (n28 is on master).
**Greenable independently:** yes.
**Blocks:** n75, n80, n83.

## Plan

### 1. The socket port: `tddy-daemon-kernel/api/agent_tool_sockets.rs`

```rust
/// Gives each OS user's sessions the daemon socket they report and call tools over.
pub trait AgentToolSocketBinder: Send + Sync {
    /// The path of `os_user`'s socket, bound and served first when it is not yet. Must run inside
    /// a tokio runtime. Refuses a user no owner-only socket can be given to, naming the setting.
    fn ensure_bound_blocking(&self, os_user: &str, data_dir: &Path) -> anyhow::Result<PathBuf>;
}
```

- `AgentToolSockets` implements it by delegating to its inherent method of the same signature. The
  registry, the bind and the serve loop stay in the kernel.
- `SplitSessions.agent_tool_sockets` and `CodingAgentToolHost.agent_tool_sockets` become
  `Arc<dyn AgentToolSocketBinder>`.
- `SplitSessions::agent_tool_socket_of` calls `ensure_bound_blocking`. The inherent async
  `ensure_bound` awaits nothing and makes the same call, so the work and the errors are the same.

### 2. The hook URLs: `tddy-daemon-kernel/config/src/daemon_hook_urls.rs`

```rust
pub fn local_daemon_hook_url(config: &DaemonConfig) -> String
pub fn advertise_daemon_url(config: &DaemonConfig) -> String
const DEFAULT_WEB_PORT: u16 = 8899;
```

The file moves. `trim_to_option` is in the api, which the library may not name, so
`advertise_daemon_url` trims and drops a blank inline, with the same answer. The kernel module goes
without a named re-export. Callers name `tddy_daemon_kernel_config::daemon_hook_urls`:

- session-agents: `svc_provision_agent_clone.rs`
- session-split: `coding_agent_wiring.rs`, `svc_spawn_split_agent.rs`, `svc_spawn_split_agent/launch.rs`,
  `svc_start_sandboxed_codebase_session.rs`
- agent-launch: `claude_cli_spawn_steps.rs`, `cli_agent_steps.rs`, `notify_env.rs`,
  `project_home_launch.rs`, `svc_start_sandboxed_cli_harness_session/jail_hooks.rs`
- session-lifecycle: `tests/ensure_project_home_session_acceptance.rs`,
  `tests/session_tool_env_acceptance.rs`; the unused `pub use` in `connection_service.rs` goes

### 3. `tddy-session-agents` (P261): every use of the kernel

| Item | Files | Becomes |
|---|---|---|
| `config::{DaemonConfig, LiveKitConfig}` | `agent_roster_state`, `agent_host_callbacks`, `exec_tool_caller`, `peer_session_answer`, `coding_agent`, `room_access`; `exec_tool_caller_tests`, `clone_host_precheck_tests`, `tests/roster_ports` | `tddy_daemon_kernel_config` |
| `SessionUserResolver` | `agent_roster_state`, `agent_host_callbacks`, `exec_tool_caller`, `peer_session_answer`, `exec_tool_caller_tests` | api |
| `daemon_identity::local_instance_id_for_config` | `hosted_clone_start`, `svc_resolve_listed_worktree`, `exec_tool_caller`, `svc_start_hosted_agent_clone`, `svc_provision_agent_clone`, `svc_turn_end_reporter`, `svc_ensure_session_room_for_agents` | api |
| `peer_forwarding::{CommonRoom, daemon_rpc_identity, session_room_name}`, `peer_calls` | the three `conversation_*_forward`, `session_agent_clone`, `room_access`, `svc_provision_agent_clone` | api |
| `HOST_DOCUMENT_FRAME_BYTES`, `now_unix_ms` | `service`, `session_agent_status`, `session_agent_inference` | api |
| `worktree_snapshot::WorktreeSnapshot` | `agent_host_callbacks`, `clone_host_precheck_tests` | `tddy_daemon_extensions`, its owner |
| `user_paths::home_dir_for_user` | `coding_agent` | `tddy_daemon_kernel_privilege`, its owner |
| `user_paths::{sessions_base_for_user, projects_path_for_user}` | `peer_session_answer`, `svc_start_hosted_agent_clone` | `UserDirs` |
| `daemon_hook_urls` | `svc_provision_agent_clone` | config library |
| `AgentActivityHub` (publish) | `ports`, `conversation_status`, `conversation_recorder` | `dyn AgentActivitySink` |
| `AgentActivityHub` (subscribe) | `session_agent_inference::ensure_tailing` | `&dyn AgentActivity` |
| `conversation_frames::{ConversationFrame, ConversationFrames}` | `ports`, `conversation_recorder` | api value, `dyn ConversationFrameFeed` |

Signatures that change:

```rust
pub struct AgentRoster { /* … */ pub user_dirs: Arc<dyn UserDirs> }
pub struct SessionAgentPorts { /* … */
    pub conversation_frames: Arc<dyn ConversationFrameFeed>,
    pub activity: Arc<dyn AgentActivitySink>,
}
pub fn ensure_tailing(self: &Arc<Self>, feed: &dyn AgentActivity, session_id: &str, session_dir: &Path)
// Both gain `user_dirs: &dyn UserDirs` before `tddy_data_dir` (6 parameters):
pub fn resolve_exec_tool_worktree(fs, config, user_resolver, user_dirs, tddy_data_dir, req)
    -> Result<(PathBuf, PathBuf), Status>
pub fn resolve_exec_tool_worktree_for_user(fs, config, user_resolver, user_dirs, tddy_data_dir, req)
    -> Result<(String, PathBuf, PathBuf), Status>
```

`ConversationTranscript::open` and `ConversationRecorder::open` take the two feeds as the same `Arc<dyn …>`.

### 4. `tddy-session-split` (P321): every use of the kernel

| Item | Files | Becomes |
|---|---|---|
| `config::DaemonConfig` | `coding_agent_wiring`, `split_ports`, `split_session`, `svc_spawn_split_agent/startup`, `tests/split_room_hosting_port` | config library |
| `daemon_identity::{local_instance_id_for_config, local_base_instance_id_for_config}` | `split_codebase_branch`, `svc_paired_codebase_teardown`, `svc_resume_split_wiring`, `svc_start_sandboxed_codebase_session`, `split_claude_cli_start`, `split_session` | api |
| `SPLIT_AGENT_IDENTITY_PREFIX` | `split_session` (a `pub use` nothing outside reads) | private `use` from `tddy_service_interface`, its owner |
| `peer_forwarding::*`, `peer_calls::*`, `ForwardedStartFailure` | `svc_paired_codebase_teardown`, `split_claude_cli_start`, `split_forward_stream`, `split_start`, `split_session`, `tests/split_room_hosting_port` | api |
| `trim_to_option` | `service_util` | api |
| `privilege_drop::resolve_target_account` | `service_util` | `tddy_daemon_kernel_privilege` |
| `user_paths::*` | `split_ports`, `split_codebase_branch`, `split_claude_cli_start`, `svc_start_sandboxed_codebase_session`, `service_util` | `UserDirs` |
| `daemon_hook_urls` | the four files in step 2 | config library |
| `agent_tool_sockets::AgentToolSockets` | `split_ports`, `coding_agent_wiring`, `tests/split_room_hosting_port` | the new port |
| `worktree_snapshot::WorktreeSnapshot` | `tests/split_room_hosting_port` | `tddy_daemon_extensions` |

Signatures that change:

```rust
pub struct SplitSessions { /* … */ pub user_dirs: Arc<dyn UserDirs> }
pub struct RegisteredProjects<'a> { /* … */ pub user_dirs: &'a dyn UserDirs }
pub fn find_registered_project(projects: &dyn ProjectStore, user_dirs: &dyn UserDirs,
    tddy_data_dir: &Path, os_user: &str, project_id: &str) -> Result<(PathBuf, ProjectData), Status>
```

`start_workspace_session_on` takes `RegisteredProjects` in place of its `tddy_data_dir` and `projects`
parameters, so it loses one parameter (13 to 12) and does not gain one.

### 5. Callers outside the two crates

- `tddy-session-lifecycle`: `handler_state.rs` (`agent_roster`, `split_sessions`) and
  `svc_session_agent_ports.rs` fill the new fields. `Arc::clone(&x)` does not coerce to an
  `Arc<dyn …>` field, so `x.clone()` is used there. `coding_agent_launcher.rs` coerces as written.
  `svc_resolve_os_user.rs`, `svc_session_identity_wiring.rs` and `svc_trunk_watch_wiring.rs` pass
  `&OsUserDirs`.
- `tddy-daemon-rpc`: three calls in `exec_tool/ports.rs` pass `&OsUserDirs`, as its `project_home` does.
- `tddy-agent-launch`: `session_coordinate_handlers.rs` (`resolve_exec_tool_worktree`, and
  `ensure_tailing(&**hub, …)`), `workspace_branch_start.rs` (two `RegisteredProjects`), and the 13
  `find_registered_project` calls in `cli_session_worktree`, `start_cut_branch`,
  `supervised_start_checks`, `orchestrator_start`, `target_start_agent`, `svc_ensure_project_home`,
  `svc_pr_status_for_caller`, `start_request_checks`, `svc_start_session_core` and
  `opencode_cli_spawn/resume`.

### 6. Suites

- **Moves** to `tddy-session-agents/whole/wiring-tests`: `agent_session_status_inference_unit.rs`. Two of
  its tests assert that a record published on the real hub reaches the store.
- **Stay, with a double** in a shared `tests/` module (a feed and a sink that drop what they get):
  `agent_conversation_system_prompt`, `conversation_transcript_record`,
  `remote_answer_forward_acceptance`, `clone_placement_reattach_acceptance`,
  `permission_record_stream_acceptance`. None of them reads a feed; they assert the transcript on disk
  and the RPC answers.
- **Stays, with doubles:** `tddy-session-split/tests/split_room_hosting_port.rs`. Its starts stop at the
  room, before any socket is bound, so the socket double refuses through the suite's own
  `not_reached_before_the_room`. Its `UserDirs` double answers the data directory it is given.
- `clone_host_precheck_tests.rs` gives its `AgentRoster` a `UserDirs` double that is never called.
- `tddy-session-split/whole/wiring-tests` keeps the kernel; a wiring part may.

### 7. Manifests, lists and docs

- `BUILD.bazel` of both crates, `tddy-agent-launch`, `tddy-session-lifecycle` and the session-agents
  wiring part. `tddy-stdio-testing` leaves session-split's `dev_deps`: only the socket fixture used it.
- `Cargo.toml` of the same crates and `Cargo.lock`. The kernel stays in the two manifests, because an
  api has no Cargo package.
- The moved suite's label in `bazel/acceptance/`: `flat-api-github-api.txt`, `session-crates.txt`,
  `flat-deps-fs-session-activity.txt`, `flat-deps-git-program-callers.txt`.
- At wrap: `daemon-kernel.md` (`daemon_hook_urls`, `agent_tool_sockets`), `agent-session-status.md`,
  `session-agent-service.md`, `module-layout.md` and the wiring part's `README.md`.

## Decisions

- **The hook URLs go to the config library, not to the api** as the node map says. They are rules over
  `DaemonConfig` with no I/O, and an api holds no behaviour. Rejected: a port, for a pure function.
- **The socket port has one method.** Both crates only ask for a bound path. Installing the roster,
  adopting sockets and stopping are the composition root's, on the concrete type. Rejected: an async
  method beside it, which would do the same work.
- **`UserDirs` is injected** although every call passes a data directory, as n28 decided, so that the path
  rule has one owner.
- **`tddy-agent-launch`, the lifecycle and `tddy-daemon-rpc` pass `&OsUserDirs` at the call.** They still
  hold the kernel (P13, P289, P131), and `tddy-daemon-rpc` already does this. Rejected: a new field
  through every launch step here. n75, n80 and n83 replace these arguments when they cut their rows.
- **Recorders get `AgentActivitySink`, not `AgentActivity`,** because they only publish.
- **Doubles where a suite ignores the feed, a move where it asserts the hub.**
- **Contract self-review:** every use of `tddy_daemon_kernel` in the two crates, tests included, was
  listed by grep and has a row in steps 3 and 4. Each target is in the api today, in a library, in its
  owner crate, or the one new port. Neither row cascades, and no follow-up node is needed.

## TODO

- [x] Create changeset
- [x] Contract commit: delete `P261.json` and `P321.json`
- [ ] `/green`: implement `## Plan`; guard green; scoped builds and tests quoted in the PR
- [ ] `/validate-changes`, then `/pr-wrap`
