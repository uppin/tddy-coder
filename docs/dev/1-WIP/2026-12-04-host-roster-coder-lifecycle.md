# Changeset: a Coder workspace host advertises its lifecycle and starts or stops as a task with live output

**Date**: 2026-12-04
**Status**: 🚧 In Progress
**Type**: Feature
**Complexity**: 5 — more than one crate (tddy-host-service, tddy-service proto, daemon wiring), a proto contract change, two I/O seams (Coder REST over reqwest, a spawned `coder` CLI)
**Streak**: `#host-roster` 3/10 — `feature/host-roster/coder-lifecycle`
**PR**: [#1122](https://github.com/uppin/tddy-coder/pull/1122) (draft)

## Initial Discovery

[2026-12-04-host-roster-coder-lifecycle-initial-discovery.md](./2026-12-04-host-roster-coder-lifecycle-initial-discovery.md)
— Exploration 2 (hosts, Coder, derived hosts, peer routing) is the State A source.

## Prerequisites

| Entry | Verdict |
|---|---|
| [2026-11-16-coder-hosts-never-run-against-a-real-deployment.md](../todo/2026-11-16-coder-hosts-never-run-against-a-real-deployment.md) | **During.** Build-status words and the workspace-detail shape are taken from Coder's API docs and pinned by a recorded fake; a live run stays the entry's to close. Not claimed. |
| [2026-11-30-coder-exec-that-never-connects-reports-a-timeout.md](../todo/2026-11-30-coder-exec-that-never-connects-reports-a-timeout.md) | **Unrelated** to start/stop (which use `coder start/stop`, not `coder ssh`). |
| `tddy-daemon/CLAUDE.md` "wiring only" | **Respected:** the new REST client lives in `tddy-host-service` (`reqwest` approved 2026-12-04); today's `HttpCoderWorkspaceSource` in the daemon is left where it is. |

## Affected Packages

- **tddy-host-service**: [README.md](../../../packages/tddy-host-service/README.md) — `host_lifecycle` port + resolver, `coder_lifecycle` provider, `coder_rest` client, handlers
- **tddy-service**: `proto/host.proto` — lifecycle messages + 3 RPCs
- **tddy-daemon**: wiring (`with_host_lifecycles`, the shared `TaskRegistry`, the `coder` CLI path)

## Related Feature Documentation

- PRD: [docs/ft/daemon/1-WIP/PRD-2026-12-04-host-roster-coder-lifecycle.md](../../ft/daemon/1-WIP/PRD-2026-12-04-host-roster-coder-lifecycle.md)
- [docs/ft/web/hosts-screen.md](../../ft/web/hosts-screen.md) — derived hosts

## Summary

Introduces the **host lifecycle** abstraction (capabilities + power state + scheduled shutdown time +
operations, refusing what a host does not support) and its first provider, **Coder**: state over REST,
start/stop as kept, `host`-labelled `LoggedProcess` tasks running `coder start <ws>` / `coder stop -y
<ws>`. Three `HostService` RPCs serve it, routed to the host's parent daemon.

## Responsibility

- `tddy_host_service::host_lifecycle` — `HostLifecycleCapabilities` (+ `NONE`, `START_STOP`),
  `HostPower`, `HostLifecycleState`, `LifecycleOp`, `HostLifecycleError`, `StartedTask`, trait
  `HostLifecycle` (schedule methods default to `Unsupported`), trait `HostLifecycleResolver`,
  `HostLifecycles` (the resolver dispatching on the host id's kind segment), trait `HostLifecycleKind`
  (a per-kind provider factory: `fn resolve(&self, subject, host_id) -> Result<Arc<dyn HostLifecycle>, HostLifecycleError>`,
  how n6 registers `vm`), `NoLifecycle`
  (daemon / SSH hosts), `HOST_START_TASK_KIND`, `HOST_STOP_TASK_KIND`, `host_kind_of(host_id)`,
  `parent_instance_of(host_id)`. Errors implement `Display` by hand (the crate has no `thiserror`).
- `tddy_host_service::coder_rest` — `CoderRestClient`, `CoderWorkspaceDetail`, `CoderRestError`,
  trait `CoderWorkspaceApi` (the seam the provider is tested through).
- `tddy_host_service::coder_lifecycle` — `CoderHostLifecycle`, `CoderLifecycleKind` (Coder ids → a provider
  with the subject's credentials for the id's account), `coder_power_of(status, transition)`.
- `tddy_host_service::coder_rest::workspace_detail_of(json)` — the answer reader the unit tests pin.
- `host.proto` — `HostLifecycleCapabilities`, `HostPowerState`, `HostLifecycleState`,
  `GetHostLifecycle`, `StartHost`, `StopHost` and their messages; `HostServiceImpl::with_host_lifecycles`,
  `with_task_registry`, the three handlers.

## Boundaries

- No schedule implementation (n7 `coder-schedule` implements set/extend/cancel for Coder and its RPCs).
- No VM provider (n6). No roster (n4), tools (n9), activities (n8), UI (n10).
- `--disable-autostart` stays on every session transport; derived-host listing / `usable` unchanged.
- Does not move `HttpCoderWorkspaceSource` / `HttpCoderDeploymentProbe` out of the daemon.

## Placement

**Streak:** `#host-roster` — n3 of 10
**Unit:** stack `task-log` — position 3 of 10 (n1 · n2 · **n3** · n4 · … · n10)
**Base:** `feature/host-roster/task-output-view` (n2)
**Why stacked:** its start/stop tasks are n1's `LoggedProcess` with n1's labels and retention. Sits
above n2 only because the stack is a line (no edge to n2).

## Dependencies

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n1` task-log (#1120) | `LoggedProcess`, `TaskSpec{labels, retention: Kept, with_log}`, `TaskRegistry::spawn_with`, `LABEL_HOST`, `TaskLog` read/tail | start/stop spawn a kept `LoggedProcess` labelled `host=<id>`; tests read the task's log | change task types, retention, or the store; add another process runner |

## Draft PR contract

First push: the types, traits and signatures under Responsibility (bodies `// TODO(coder-lifecycle):
implement`), the `host.proto` additions with handlers returning `unimplemented`, the builder methods,
and the failing tests below.

## Green wave

**Wave:** 2 of 3
**Greenable independently:** after n1 is green — its acceptance tests read the task log of a real
`LoggedProcess` (behaviour need on n1). Coder is a fake `CoderWorkspaceApi` + a stub `coder` script.
**Concurrent with:** n4, n5, n6
**Blocks:** n7 (behaviour: `state()` re-read after a schedule op); n4, n6, n8, n9, n10 (surface)

    n1 ⇒ n3, n4, n5, n6, n8, n9      n1 → n2
    n3 ⇒ n7                          n3 → n4, n6, n8, n9, n10
    n4 ⇒ n8, n9                      n4 → n5, n10
    n5 ⇒ n9      n7 → n9, n10      n2 → n10

## Scope

- [ ] Port, capabilities, states, errors, resolver, `NoLifecycle`
- [ ] `CoderRestClient` (workspace detail) + `CoderWorkspaceApi` seam
- [ ] `CoderHostLifecycle`: state mapping, start/stop as tasks
- [ ] `host.proto` + handlers, peer routing to the parent daemon, refusals with reasons
- [ ] Daemon wiring
- [ ] `reqwest` dependency in `tddy-host-service` (approved 2026-12-04)

## Technical Changes

### State A

- `DerivedHostSource { kind(), list(os_user) }` (`tddy-host-service/src/derived_hosts.rs:56`);
  Coder ids `<parent>/coder/<account_id>/<owner>/<ws>` (`coder_derived_hosts.rs`); SSH
  `<parent>/ssh/<alias>`; `CoderCredentialSource::credentials_for(subject, account_id)`
  (`coder_workspaces.rs`); REST only in the daemon (`coder_workspace_source.rs`, reads
  `latest_build.status`); `CoderShell` always `--disable-autostart` (`tddy-remote-shell/src/coder.rs`).
- Per-host RPCs: `{session_token, daemon_instance_id}` + `PeerRouting::rpc_served_by_peer`
  (`peer_routing.rs`); builders in `service/builders.rs`.
- Nothing starts/stops/reads the schedule of a workspace.

### State B

```rust
// tddy_host_service::host_lifecycle
pub struct HostLifecycleCapabilities { pub start: bool, pub stop: bool, pub set_shutdown: bool,
                                       pub extend_shutdown: bool, pub cancel_shutdown: bool }
pub enum HostPower { Running, Stopped, Starting, Stopping, Failed(String), Unknown(String) }
pub struct HostLifecycleState { pub host_id: String, pub power: HostPower,
                                pub shutdown_at_unix_ms: Option<u64>,
                                pub capabilities: HostLifecycleCapabilities, pub observed_unix_ms: u64 }
pub enum LifecycleOp { Start, Stop, SetShutdown, ExtendShutdown, CancelShutdown }
pub enum HostLifecycleError { Unsupported { op: LifecycleOp, reason: String },
                              NotApplicable { op: LifecycleOp, reason: String },
                              Unreachable(String), Rejected(String), UnknownHost(String) }
pub struct StartedTask { pub task_id: tddy_task::TaskId, pub daemon_instance_id: String }
#[async_trait] pub trait HostLifecycle: Send + Sync {
    fn host_id(&self) -> &str;
    fn capabilities(&self) -> HostLifecycleCapabilities;
    async fn state(&self) -> Result<HostLifecycleState, HostLifecycleError>;
    async fn start(&self, tasks: &tddy_task::TaskRegistry, requested_by: &str) -> Result<StartedTask, HostLifecycleError>;
    async fn stop(&self, tasks: &tddy_task::TaskRegistry, requested_by: &str) -> Result<StartedTask, HostLifecycleError>;
    async fn set_shutdown(&self, at_unix_ms: u64) -> Result<HostLifecycleState, HostLifecycleError> { /* Unsupported */ }
    async fn extend_shutdown(&self, by_ms: u64) -> Result<HostLifecycleState, HostLifecycleError> { /* Unsupported */ }
    async fn cancel_shutdown(&self) -> Result<HostLifecycleState, HostLifecycleError> { /* Unsupported */ }
}
#[async_trait] pub trait HostLifecycleResolver: Send + Sync {
    async fn resolve(&self, subject: &str, host_id: &str) -> Result<Arc<dyn HostLifecycle>, HostLifecycleError>;
}
pub struct HostLifecycles { /* coder factory, extra kind providers (n6 registers vm) */ }
impl HostLifecycles { pub fn new(…) -> Self; pub fn with_kind_provider(self, kind: &'static str, p: Arc<dyn HostLifecycleKind>) -> Self; }
pub struct NoLifecycle { /* host id + "SSH hosts have no lifecycle" / "a tddy daemon host has no lifecycle" */ }

// tddy_host_service::coder_rest
#[async_trait] pub trait CoderWorkspaceApi: Send + Sync {
    async fn workspace(&self, creds: &CoderCredentials, owner: &str, name: &str) -> Result<CoderWorkspaceDetail, CoderRestError>;
}
pub struct CoderWorkspaceDetail { pub id: String, pub owner: String, pub name: String,
    pub build_status: String, pub build_transition: String,
    pub deadline_unix_ms: Option<u64>, pub max_deadline_unix_ms: Option<u64>, pub ttl_ms: Option<u64> }
pub enum CoderRestError { Rejected(String), NotFound(String), Unreachable(String), Unusable(String) }
pub struct CoderRestClient { /* reqwest::Client */ }   // GET {url}/api/v2/users/{owner}/workspace/{name}

// tddy_host_service::coder_lifecycle
pub struct CoderHostLifecycle { /* host id, CoderWorkspaceRef, CoderCredentials, Arc<dyn CoderWorkspaceApi>, coder CLI path */ }
pub fn coder_power_of(status: &str, transition: &str) -> HostPower;
```

Status mapping: `running`→Running; `stopped`→Stopped; `starting`, or `pending` + transition `start`
→Starting; `stopping`, or `pending` + `stop`→Stopping; `failed`→Failed("the last build failed");
anything else→Unknown(word). `shutdown_at_unix_ms` = the build `deadline` while running and non-zero.
Capabilities: `START_STOP` (schedule flags false until n7). Start refuses `NotApplicable` when already
running/starting; stop when stopped/stopping. The task: kind `host_start`/`host_stop`, labels
`host=<id>`, `Kept`, session = the requesting session id; program `coder`, args `start <owner>/<ws>` or
`stop -y <owner>/<ws>`, `env_clear` + `PATH`, `HOME`, `CODER_URL`, `CODER_SESSION_TOKEN`.

```proto
message HostLifecycleCapabilities { bool start = 1; bool stop = 2; bool set_shutdown = 3; bool extend_shutdown = 4; bool cancel_shutdown = 5; }
enum HostPowerState { HOST_POWER_UNKNOWN = 0; HOST_POWER_RUNNING = 1; HOST_POWER_STOPPED = 2;
                      HOST_POWER_STARTING = 3; HOST_POWER_STOPPING = 4; HOST_POWER_FAILED = 5; }
message HostLifecycleState { string host_id = 1; HostPowerState power = 2; string power_detail = 3;
                             optional uint64 shutdown_at_unix_ms = 4; HostLifecycleCapabilities capabilities = 5;
                             uint64 observed_unix_ms = 6; }
rpc GetHostLifecycle (GetHostLifecycleRequest) returns (GetHostLifecycleResponse);
rpc StartHost (HostLifecycleOpRequest) returns (HostLifecycleOpResponse);
rpc StopHost (HostLifecycleOpRequest) returns (HostLifecycleOpResponse);
message GetHostLifecycleRequest { string session_token = 1; string host_id = 2; }
message GetHostLifecycleResponse { HostLifecycleState state = 1; }
message HostLifecycleOpRequest { string session_token = 1; string host_id = 2; string requested_by_session_id = 3; }
message HostLifecycleOpResponse { string task_id = 1; string task_daemon_instance_id = 2; HostLifecycleState state = 3; }
```

Routing: the parent instance id is the host id's first segment (a daemon host id is its own parent);
the handler forwards with `rpc_served_by_peer` when it is not this daemon. `Unsupported` /
`NotApplicable` → `FAILED_PRECONDITION` with the reason; `UnknownHost` → `NOT_FOUND`; `Unreachable`
→ `UNAVAILABLE`; `Rejected` → `PERMISSION_DENIED`.

### Delta

- **tddy-host-service**: `src/host_lifecycle.rs`, `src/coder_rest.rs`, `src/coder_lifecycle.rs`,
  `src/service/host_lifecycle.rs` (handlers), `service/builders.rs` (two builders), `lib.rs` exports,
  `Cargo.toml` (+ `reqwest`; `tddy-task` is already a dependency).
- **tddy-service**: `proto/host.proto`.
- **tddy-client-web** / **tddy-rust-typescript-tests**: regenerated `host_pb.ts` (committed generated code).
- **tddy-daemon**: mount `HostLifecycles::new(coder credentials, CoderRestClient, coder CLI path from
  tooling)` and the shared `TaskRegistry` into `HostServiceImpl`.

## Implementation Milestones

- [ ] Port + resolver + `NoLifecycle`
- [ ] REST client + mapping
- [ ] Coder start/stop tasks
- [ ] Proto + handlers + routing
- [ ] Wiring

## Testing Plan

`tddy-host-service` integration tests: the provider through a fake `CoderWorkspaceApi` and a stub
`coder` shell script (prints build lines to stdout/stderr, exits with a chosen code; first-exec
warm-up, no timing asserts); the handler in-process with a real `TaskRegistry`; `CoderRestClient`
against a local HTTP stub answering a recorded workspace JSON (pass 2 picks the dev-dep already used
in the workspace; none is added without asking).

## Acceptance Tests

**tddy-host-service** — `packages/tddy-host-service/tests/coder_lifecycle_acceptance.rs`
- `a_running_coder_workspace_reports_running_its_deadline_and_start_stop_only`
- `starting_a_stopped_workspace_returns_a_kept_task_whose_log_carries_the_cli_output`
- `stopping_a_running_workspace_runs_coder_stop_without_a_prompt`
- `a_coder_cli_that_exits_non_zero_ends_the_task_with_its_exit_code_and_its_stderr_readable` — a
  non-zero exit is `Completed{exit_code: Some(n)}` (n1's `LoggedProcess` status); n8 reads it as a failed
  lifecycle task
- `starting_a_running_workspace_is_refused_as_not_applicable`
- `the_start_task_runs_coder_with_only_the_deployment_url_and_token_in_its_environment`

**tddy-host-service** — `packages/tddy-host-service/tests/host_lifecycle_rpc_acceptance.rs`
- `get_host_lifecycle_answers_the_coder_state_and_capabilities`
- `stop_host_on_a_running_coder_host_answers_its_stop_task_on_this_daemon`
- `start_host_on_an_ssh_host_is_refused_naming_the_host_kind`
- `stop_host_on_a_daemon_host_is_refused_naming_the_host_kind`
- `a_host_whose_parent_is_another_daemon_is_served_by_that_daemon`
- `an_unknown_host_kind_is_not_found`

**tddy-host-service** — unit tests in `src/coder_lifecycle.rs` / `src/coder_rest.rs`
- `coder_power_of` table (each status/transition pair)
- the workspace JSON → `CoderWorkspaceDetail` (deadline/ttl read; zero deadline and null ttl → `None`;
  no `latest_build` → `Unusable`)

## Technical Debt & Production Readiness

_(populated during development)_

**Red-step baseline (2026-12-04):** `./dev cargo clippy -p tddy-host-service --all-targets --no-deps -- -D warnings`
clean. Red: 6 provider acceptance tests (`coder_lifecycle.rs` / `coder_rest.rs` TODOs), 6 RPC acceptance tests
(handlers `unimplemented`), 4 unit tests (`coder_power_of`, `workspace_detail_of`). Run the two test targets
separately (`--no-fail-fast` or one `--test` each): the first failing binary stops cargo.

## Decisions & Trade-offs

- **CLI for start/stop, REST for state** (operator, 2026-12-04): the CLI streams the build log for
  free; REST gives the deadline/ttl the CLI does not print.
- **Schedule methods on the trait with an `Unsupported` default**: every provider answers them
  honestly (SSH, daemon, VM refuse) without n7 touching each one.
- **Complexity 5**: the boundary was checked — splitting start from stop or the REST read from the
  tasks yields nodes that are not independently useful.

## Refactoring Needed

### From /validate-changes
### From /validate-tests
### From /validate-prod-ready
### From /analyze-clean-code

## Validation Results

### /validate-changes
### /validate-tests
### /validate-prod-ready
### /analyze-clean-code

## TODO

- [x] Record initial discovery (`2026-12-04-host-roster-coder-lifecycle-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests
- [x] TDD Red — write failing unit/integration tests
- [ ] TDD Green — implement with quality code
- [ ] Update documentation with progress
- [ ] Repeat Red→Green→Update cycle until feature complete
- [ ] Run the touched packages' tests (`./test -p {package}` per package) — verify 100% pass
- [ ] Validate changes (/validate-changes)
- [ ] Refactor issues from change validation
- [ ] USER REVIEW — development complete
- [ ] Validate tests (/validate-tests)
- [ ] Refactor test issues
- [ ] Validate production readiness (/validate-prod-ready)
- [ ] Refactor production readiness issues
- [ ] Analyze code quality (/analyze-clean-code)
- [ ] Refactor code quality issues
- [ ] Final validation (/validate-changes)
- [ ] Linting and formatting (`cargo clippy -p {package} -- -D warnings`, `cargo fmt`)
- [ ] USER REVIEW — scope developed, every gap approved: ready to wrap
