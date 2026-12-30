# flat-t4 UP: spawning a session's process behind tddy-spawn's api (#flat-t4 63)

**Type**: Refactor
**Complexity**: 3/5
**Snapshot mode:** full

## Responsibility

- `tddy-spawn/api` gains the port `SessionSpawner`: start a session's tool process as an OS user. It hides whether `tddy-supervisor`, the forked worker or this process does it.
- `tddy-spawn` implements it as `BackendSessionSpawner`.
- `tddy-telegram-control` names the api only. `tddy-daemon` injects the implementation.
- The LiveKit credentials of a spawn and the two pure functions that read them from `DaemonConfig` move to the library `tddy-daemon-kernel-config`.

## Rows cut

P359 `tddy-telegram-control` -> `tddy-spawn`.

**Left out:** none of this node. P30, P148 and P308 stay; § 6 says what of each the port serves.

## Boundaries

- Classes: `tddy-spawn`, `tddy-telegram-control`, `tddy-agent-launch` and `tddy-session-lifecycle` are deep modules, `tddy-daemon` is wiring, `tddy-telegram-control/whole/wiring-tests` is wiring for tests, `tddy-daemon-kernel-config` is a library. An `:api` needs no row in `crates.json`; no class changes.
- New edges: `tddy-telegram-control` and `tddy-agent-launch` -> `tddy-spawn/api`; `tddy-agent-launch` and `tddy-session-lifecycle` -> `tddy-daemon-kernel/config`; `tddy-spawn/api` -> `tddy-daemon-kernel/config`.
- **No edge from a deep module to another's implementation, and no allowlist row, is added.** No new external crate: the api takes `anyhow`, `serde` and `async-trait`, all in `tddy-spawn`'s manifest already.
- Size (`lines.py`, production, before): `tddy-spawn` 4,687, about even; its api 50, about 90 arrive; `tddy-telegram-control` 6,624, about 80 leave; `tddy-daemon-kernel/config` 1,665, about 60 arrive; `tddy-daemon` 6,839, about even. Over the limit already and changed in import paths only: `tddy-agent-launch` 35,984, `tddy-session-lifecycle` 19,799. Treatment: none.
- `tddy-telegram-control/Cargo.toml` keeps `tddy-spawn`: an api has its Bazel form alone. The comment says so.
- **Out of scope:** any `tddy-userd` work, any second backend, and every `tddy-remote-shell` item.

## Placement

**Streak:** `#flat-t4` — node 63
**Unit:** standalone
**Base:** `master`
**Branch:** `feature/flat-t4/session-spawn-port`
**Why standalone:** its needs, #1599 (n29) and #1596 (n30), are on master.

## Dependencies

No behaviour need on an open node. Shared files:

| PR | Shared files | Order |
|---|---|---|
| #1602 (n59, ready) | `workflow_spawn.rs`, `workflow_launch.rs`, `telegram_session_control/mod.rs`, `telegram_wiring.rs`, the seven wiring suites of § 4, manifests of `tddy-telegram-control`, its wiring tests and `tddy-daemon`. It adds a field two lines below the two this node replaces | **#1602 first**, then `/green` here |
| #1598 (n26, ready) | `spawner.rs` and `tests/usage_context_spawn.rs` of `tddy-spawn`; manifests of `tddy-spawn`, `tddy-agent-launch`, `tddy-session-lifecycle`; `Cargo.lock` | neighbouring lines; whoever lands second rebases |
| n62 `feature/flat-t4/cli-sessions-spawn` (being planned, no PR yet) | `tddy-spawn/api/mod.rs` and its `BUILD.bazel`, `docs/spawning-as-another-user.md` | each adds a module of its own; whoever lands second rebases |
| #1605, #1608, #1609 | none | - |
| #1564 (not flat-t4) | none: it edits a shell suite and the supervisor's host socket | - |

Needed by: n77 (P30), n82 (P308), n86 (P148), and the operator's change of the daemon, supervisor and per-user service.

## Draft PR contract

Commit 1 is this plan. Commit 2 deletes the row file, so `//tools/flat-dependencies:guard_test` fails on exactly that edge until `/green` cuts it. No stub code is published. This PR must not merge before `/green`.

## Green wave

**Wave:** 2
**Greenable independently:** yes; best after #1602
**Blocks:** n77, n82, n86

## Plan

### 1. `tddy-spawn/api`: the new module `session_spawn`

`BUILD.bazel` gains `crates = ["anyhow", "serde"]`, `proc_macro_crates = ["async-trait"]` and the dep `//packages/tddy-daemon-kernel/config:tddy-daemon-kernel-config`.

| Item | From | Change |
|---|---|---|
| `SpawnResult { session_id: String, livekit_room: String, livekit_server_identity: String, livekit_url: String, pid: u32, grpc_port: u16 }`, derives `Debug, Serialize, Deserialize` | `src/spawner.rs` | none |
| `SpawnOptions<'a>`, its thirteen fields as today (`resume_session_id`, `new_session_id`, `project_id`, `agent`, `agent_def_json`, `provider_route_json`, `mouse`, `recipe`, `work_queue_parent`, `work_item_id`, `model`, `host_session_socket`, `git_environment: &'a [(String, String)]`), derives `Debug, Clone, Copy, Default` | `src/spawner.rs` | doc links to private functions become plain text |
| `SessionSpawnRequest`, `SessionSpawnError`, `SessionSpawner` | new | below |

```rust
/// The process of one session, as its caller decided it. What the host's own configuration decides
/// (log routing, data directory, startup watch, deadline) is the spawner's.
#[derive(Debug, Clone, Copy)]
pub struct SessionSpawnRequest<'a> {
    pub os_user: &'a str,
    pub tool_path: &'a str,
    pub repo_path: &'a Path,
    pub livekit: &'a LiveKitCreds,
    pub options: SpawnOptions<'a>,
}

/// Why no session process was started.
#[derive(Debug)]
pub enum SessionSpawnError {
    /// The spawn did not answer within the host's deadline. `via` names the service that was asked,
    /// `None` when this daemon spawns for itself.
    TimedOut { via: Option<&'static str>, after: Duration },
    /// It was refused or it failed.
    Failed(anyhow::Error),
}

/// Starts the processes of sessions as this host's OS users. A process that cannot be started as
/// its user is an error, never one started as the daemon's own user instead.
#[async_trait]
pub trait SessionSpawner: Send + Sync {
    /// Start it, and answer once it has outlived the host's startup watch.
    async fn spawn_session(
        &self,
        request: SessionSpawnRequest<'_>,
    ) -> Result<SpawnResult, SessionSpawnError>;
}
```

`Display` and `std::error::Error` are written by hand, as in `tddy-supervisor/api`. `TimedOut` reads `spawn via tddy-supervisor timed out after 300s` or `spawn timed out after 300s`, today's two texts. `Failed` shows its error's own text and passes on its source chain, so `{e}` and `{e:#}` both print what they print today.

### 2. `tddy-daemon-kernel/config`: the new module `livekit_creds`

Moved from `tddy-spawn/src/spawner.rs` as they are, with the test modules `livekit_creds_from_config_tests` and `livekit_spawn_instance_id_tests`:

- `LiveKitCreds { url: String, api_key: String, api_secret: String, common_room: Option<String>, daemon_instance_id: Option<String> }`
- `livekit_creds_from_config(config: &DaemonConfig, daemon_instance_id: &str) -> Option<LiveKitCreds>`
- `livekit_spawn_daemon_instance_id(config: &DaemonConfig, daemon_instance_id: &str) -> Option<String>`, and the private `livekit_common_room_is_set` it calls

They read a value and return a value: no I/O, no environment. `resolve_livekit_room_name` and `livekit_server_identity_for_session` stay in `tddy-spawn`; this node has no use for them (n77 and n82 do, and can move them here).

### 3. `tddy-spawn`

- New `src/session_spawner.rs`:

```rust
pub struct BackendSessionSpawner { /* backend, worker, config, tddy_data_dir, fs */ }

impl BackendSessionSpawner {
    pub fn new(
        backend: SpawnBackendChoice,
        worker: Option<Arc<SpawnClient>>,
        config: Arc<DaemonConfig>,
        tddy_data_dir: PathBuf,
        fs: Arc<dyn Fs>,
    ) -> Self;
}
```

- `spawn_session` is the body of today's `TelegramWorkflowSpawn::{spawn_session, spawn_blocking}` without the input resolution:
  - **Supervisor:** `coder_log_config_yaml_on`, `build_spawn_request`, then `spawn_session_via_supervisor` under `spawn_worker_request_timeout()`. That function already reaches the supervisor through `tddy-supervisor/api` (`Supervisors`, `SupervisorCalls`).
  - **Forked worker:** on the blocking pool under the same deadline, `SpawnClient::spawn`; without a worker, `spawner::spawn_as_user`. A lost task stays `spawn task join: ..`.
  - An unreachable supervisor is `Failed`. Nothing is spawned here instead.
- `spawner.rs` loses the moved items and re-exports none of them. `child_exit.rs`, `spawn_worker.rs`, `spawn_worker/client.rs` and `supervisor_spawn.rs` import them from `crate::api::session_spawn` and `tddy_daemon_kernel_config::livekit_creds`.

### 4. Every use `tddy-telegram-control` makes of `tddy-spawn`

From a grep of `tddy_spawn`, `spawner::` and `spawn_worker` over the package. Its own `tests/` make none.

| Use | Goes to |
|---|---|
| fields `spawn_client: Option<Arc<SpawnClient>>` and `spawn_backend: SpawnBackendChoice` of `TelegramWorkflowSpawn` | one field `session_spawner: Arc<dyn SessionSpawner>` |
| `SpawnBackendChoice::{Supervisor, ForkedWorker}`, `spawn_session_via_supervisor`, `build_spawn_request`, `SpawnClient::spawn`, `spawn_as_user`, `coder_log_config_yaml_on`, `child_log_yaml_tuning`, `StartupWatch::from_config` | `BackendSessionSpawner` (§ 3) |
| `SpawnOptions` in `telegram_spawn_options` | `api::session_spawn`; the function stays, its comments with it |
| `SpawnResult` in `workflow_launch.rs` (twice) and `workflow_spawn.rs` | `api::session_spawn` |
| `LiveKitCreds`, `livekit_creds_from_config` in `resolve_spawn_inputs` | `tddy_daemon_kernel_config::livekit_creds` |

`TelegramWorkflowSpawn::spawn_blocking` has no caller outside its file and goes. `spawn_session` keeps its signature, resolves the inputs on the blocking pool under `spawn_worker_request_timeout()`, then calls the port.

### 5. Other files that change

| File | Change |
|---|---|
| `tddy-daemon/src/runtime/telegram_wiring.rs` | `build_telegram` builds `BackendSessionSpawner::new(options.spawn_backend.clone(), spawn_client_for_telegram(options), config, tddy_data_dir, DiskFs)` and gives it to `TelegramWorkflowSpawn` |
| `tddy-agent-launch`: `svc_start_session_core.rs`, `svc_resume_session.rs`, `session_coordinate_handlers.rs`, `svc_start_claude_cli_session.rs`, `tool_session_spawn.rs`, `tool_spawn_plan.rs` | import paths of the moved items. It still picks the backend itself |
| `tddy-session-lifecycle`: `connection_service/terminal_bridge_impl.rs`, `tests/supervisor_spawn_delegation.rs` | import paths |
| `tddy-spawn` tests: `src/{daemon_data_dir_passthrough,daemon_toolchain_resolution,startup_grace_period}_tests.rs`, `tests/{agent_def_spawn_argv_unit,child_exit_acceptance,session_git_environment,usage_context_spawn}.rs` | import paths |
| `tddy-telegram-control/whole/wiring-tests`: eight literals in `telegram_{deleted_project_picker,start_agent_from_spec,start_claude_acceptance,start_cursor_acceptance,branch_conflict_acceptance,workflow_launch_acceptance}.rs` and `telegram_session_control_integration.rs` (two) | the field pair becomes a double from a new `tests/support/session_spawner.rs`. No case there reaches a spawn, so it answers every request with an error that says so |
| manifests of the packages under _Boundaries_, `Cargo.lock` | the new edges |

No suite moves. `tddy-daemon/tests/unbundle_endpoint.rs` lists the files of the daemon; none is added.

New tests:

- `tddy-spawn/tests/backend_session_spawner.rs`, over `spawn_worker_over` and pipes: a stand-in tool starts and its result comes back; a worker that never answers is `TimedOut { via: None, .. }` after a 1 s deadline.
- `tddy-spawn/tests/backend_session_spawner_supervised.rs`, alone in its binary because it fills the process's supervisor slot with a stub: a refusal is reported and the stand-in tool never ran; a supervisor that never answers is `TimedOut { via: Some("tddy-supervisor"), .. }`.
- `tddy-telegram-control/tests/telegram_workflow_spawn.rs`, with a recording double: the operator's pick reaches the port with its project, agent, recipe and session id; the chat is told the session and port that come back; a refusal reaches the operator word for word and announces nothing.
- In the api: the texts of `SessionSpawnError`, chain included.

### 6. What the later nodes find

| Row | Its uses that spawn a session | The port serves them |
|---|---|---|
| P30 `tddy-agent-launch` (n77) | `tool_session_spawn.rs` `spawn_tddy_coder`, for a start and a resume | The request carries every field of its `ToolSpawnPlan` except `purpose`, which is its own log label. `TimedOut` and `Failed` are its `DEADLINE_EXCEEDED` and `INTERNAL`. **Missing on purpose:** it also needs the child's end and a way to signal and stop it (`SpawnedTool`, `ToolBackend`). n77 adds a second method for that; `ExitReceiver` is in `tddy-task/api` already |
| P308 `tddy-session-lifecycle` (n82) | none of its own: `DaemonSessionHost` keeps the worker and backend and hands both to `LaunchSessions` | the host can hold `Arc<dyn SessionSpawner>` in their place. Its shells, `gh` runs and coding-agent relay are not session spawns |
| P148 `tddy-daemon-rpc` (n86) | **none**: it uses the worker and backend to clone repositories (`project/coordinate_handlers.rs`), and `BackendUserRunner` and `run_capture_as_user` for probes | not this port. A clone needs a port of its own, which P30's `clone_backend.rs` needs too, so n77 should define it |

### 7. Gates

Guard; `-Dwarnings` builds and tests of `tddy-spawn`, its api, `tddy-daemon-kernel/config`, `tddy-telegram-control` and its wiring tests. Builds of the libraries of `tddy-agent-launch`, `tddy-session-lifecycle`, `tddy-daemon`, and of the one edited suite of `tddy-session-lifecycle`. The rest is CI's.

## Decisions

- **The port takes one request and has one method.** Rejected: `SpawnBackendChoice` as an api value. A caller would match on it, and a third way to spawn would then change every caller.
- **The spawner owns the deadline.** Its length is the host's setting, and today's text says who did not answer, which a caller that does not know the backend cannot say. `via` carries a name for messages, not a choice to act on.
- **The error is typed**, though Telegram only prints it: P30 answers a timeout and a failure with different status codes.
- **One timing changes. This is the call most open to challenge.** Today an unsupervised start resolves its inputs inside the spawn's deadline, and a supervised one resolves them before it, on the runtime's thread. A caller that cannot see the backend can do only one thing: it resolves on the blocking pool under a deadline of the same length and text, then the spawn has its own. So the clock of an unsupervised spawn starts after the inputs are resolved, and a stalled disk on a supervised host is reported instead of waited for. The slow step there, asking `gh`, is already bounded at 5 s a call. Rejected: a request made by a closure the spawner runs, which keeps the timing exactly but puts the caller's work inside the port for good.
- **`SpawnOptions` moves whole**, with fields Telegram sets to `None`. It is the existing type, every field has a caller today, and `telegram_spawn_options` already names each with its reason. Rejected: a smaller request, which n77 would have to widen.
- **`LiveKitCreds` goes to the config library, not the api.** A library may not take a type from an api, and `livekit_creds_from_config` is a pure reading of the config that P30 and P308 also make.
- **`tddy_telegram_control` keeps refusing "LiveKit not configured" itself**, before it looks up the project, so the order of refusals stays.
- **No default spawner in the api.** The field is required, so a missing one is a compile error.
- **The name.** `SessionStarter` in `tddy-daemon-extensions` starts a whole session (worktree, identity, terminal); `SessionSpawner` starts its process.
- **Nothing for `tddy-userd`** beyond `via` being a name instead of a flag, which today's text already needs.
- **Remote-shell code is not touched.** The port has no shell, host or transport in it. Its crate, `tddy_spawn_api`, already depends on `tddy-remote-shell/contract` for `UserShells`, so a change of that contract rebuilds the users of this port too.
- **Still true, not changed here:** a Telegram start asks `gh` without the supervisor. `telegram_ports.rs` now gives `GithubCli` a runner, since #1599 made it a required argument, but one fixed to `SpawnBackendChoice::ForkedWorker`. Recorded in `docs/dev/todo/2026-12-30-as-user-process-port-follow-ups.md`.
- **Contract self-review:** the guard fails on `tddy-telegram-control -> tddy-spawn` and nothing else; every use in § 4 has a home; no row is left out.
