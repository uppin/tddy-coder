# flat-t4 n40: metrics history and process capture behind apis (#flat-t4 40)

**Type**: Refactor
**Complexity**: 3/5
**Snapshot mode:** full

## Responsibility

- `tddy-metrics-store` and `tddy-process-capture` get an `api/`: the values their callers use and one port each.
- `tddy-agent-launch`, `tddy-session-lifecycle` and `tddy-daemon-rpc` name only those apis and `tddy-metrics/api`.
- `tddy-daemon` gives the session host its agent capturer, and the freeze watchdog its process reader.
- No behaviour changes in the daemon.

## Rows cut

| Row | Edge |
|---|---|
| P140 | `tddy-daemon-rpc` -> `tddy-metrics-store` |
| P296 | `tddy-session-lifecycle` -> `tddy-metrics-store` |
| P529 | `tddy-session-lifecycle` -> `tddy-metrics` |
| P582 | `tddy-agent-launch` -> `tddy-process-capture` |
| P594 | `tddy-session-lifecycle` -> `tddy-process-capture` |
| T71 | `tddy-daemon-rpc` -> `tddy-process-capture` (tests) |

No row of the node is left out. After it, no allowlist row points to any of the three targets.

## Boundaries

- New edges go to `tddy-metrics-store/api`, `tddy-process-capture/api` and `tddy-metrics/api` only, plus those of the
  tests-only wiring parts. No allowlist row is added.
- Not touched: `tddy-spawn`, `tddy-supervisor`, `tddy-remote-shell`, `tddy-metrics` itself, the store's schema, the
  sampler, and what a capture writes.
- Size (production lines, `lines.py`): `tddy-agent-launch` 36,016, `tddy-session-lifecycle` 19,808 and
  `tddy-daemon-rpc` 25,592 are over the 10,000 limit; `tddy-metrics-store` 1,023. The three callers change by a few
  lines each. Treatment: none here.

## Prerequisites

- [oversized-file: terminate_task](../../../packages/tddy-agent-launch/docs/code-issues/oversized-file-terminate-task.md):
  three paths change, no lines added.
- [oversized-file: svc_signal_delete_session](../../../packages/tddy-agent-launch/docs/code-issues/oversized-file-svc-signal-delete-session.md):
  loses two lines. Both are unclaimed; re-measure at wrap.

## Placement

**Streak:** `#flat-t4`, node 40
**Unit:** standalone
**Base:** `master`
**Branch:** `feature/flat-t4/observability`
**Why standalone:** it needs no other node. `ProcessReader` and `MetricsRecorder` are in `tddy-metrics/api` already.

## Dependencies

No PR has to land first. Overlap with open PRs; whoever lands second rebases:

| PR | Shared files |
|---|---|
| #1598 (n26, ready) | root `BUILD.bazel`, `Cargo.toml`, `Cargo.lock`, `crates.json`; manifests of `tddy-agent-launch`, `tddy-session-lifecycle` and `tddy-daemon`; `handler_state.rs`, `svc_host_groups.rs` |
| #1605 (n37, ready) | root `BUILD.bazel`, `Cargo.lock`; `BUILD.bazel` of `tddy-session-lifecycle`, `tddy-daemon-rpc` and `tddy-daemon`; `Cargo.toml` of `tddy-daemon`; `handler_state.rs`, `svc_host_groups.rs`, `tddy-daemon-rpc/tests/support/mod.rs` |
| #1609 (n56, ready) | root `BUILD.bazel`, `Cargo.toml`, `Cargo.lock`, `crates.json` |
| #1612 (n63, draft) | manifests of `tddy-agent-launch` and `tddy-session-lifecycle` |
| #1610 (n32, draft; planned edits) | the same manifests; `launch_ports.rs`, `terminate_task` and its two suites, `handler_state.rs`, `svc_freeze_watchdog.rs`, `svc_shutdown_terminations.rs`, `tests/freeze_watchdog.rs` (moved here), `bazel/acceptance/` |
| #1611 (n39, draft; planned edits) | `BUILD.bazel` of `tddy-daemon-rpc`, `handler_state.rs`, `Cargo.lock` |
| #1564 (draft) | `Cargo.lock` |

#1613 (n62) shares none of the planned files. The operator's own change to the daemon, the supervisor and the per-user service may
meet this node in `tddy-daemon/src/runtime/mount.rs` and `runtime/tasks.rs`: about four lines here.

## Draft PR contract

Commit 1 is this plan. Commit 2 deletes the six row files, so `guard_test` fails on exactly those edges until
`/green` cuts them. No stub code. Do not merge before `/green`.

## Green wave

**Wave:** 1. Best after #1598 and #1605, and before or after #1610, never beside it.
**Greenable independently:** yes.
**Blocks:** no node.

## Plan

### 1. `tddy-metrics-store/api` (new)

Moved from `src/store.rs` and `src/session_processes.rs` with their derives and doc comments:

```rust
pub enum SeriesKind { Gauge, Counter }
pub struct TimeRange { pub from: SystemTime, pub to: SystemTime }
pub struct SeriesInfo { pub name: String, pub labels: BTreeMap<String, String>, pub kind: SeriesKind,
    pub unit: String, pub first: SystemTime, pub last: SystemTime }
pub enum Aggregate { Avg, Min, Max, Last, Rate }
pub struct SeriesQuery { pub name: String, pub labels: BTreeMap<String, String>, pub range: TimeRange,
    pub step: Option<Duration>, pub aggregate: Aggregate, pub max_points: usize }
pub struct Point { pub at: SystemTime, pub value: f64 }
pub struct QueryAnswer { pub points: Vec<Point>, pub truncated: bool }
pub enum StoreError { Sqlite(String), Io(std::io::Error), NotACounter { name: String } }   // with Display and Error
pub struct SessionProcessRoots { pub session_id: String, pub pids: Vec<u32> }
```

New port, the two reads the metrics tools make:

```rust
/// The daemon's recorded series, as a reader sees them.
pub trait MetricHistory: Send + Sync {
    fn list_series(&self, range: TimeRange) -> Result<Vec<SeriesInfo>, StoreError>;
    fn query(&self, query: &SeriesQuery) -> Result<QueryAnswer, StoreError>;
}
```

- `MetricsStore` implements it by delegating to its inherent methods of the same signatures, which stay.
- `MetricsStore`, `StoreConfig`, `Sample`, the sampler, every source, `SessionRootsProvider` and
  `SessionProcessMetrics` stay in `src/`: only `tddy-daemon` and the store's own tests use them.
- `src/lib.rs` has `pub use tddy_metrics_store_api::api;` and drops the moved names from its `pub use` lists. The
  store's own suites (`tests/store_acceptance.rs`, the three in `whole/tests/`) name them through `api`.

### 2. `tddy-process-capture/api` (new; `serde`, `async-trait`, the port's `io` errors)

Moved from `src/lib.rs`:

```rust
pub const DEFAULT_TOOL_TIMEOUT: Duration = Duration::from_secs(5);
pub enum CaptureTrigger { StopGraceExpired, QuietTooLong }        // with pub fn label(self) -> &'static str
pub struct CaptureRequest { pub root_pid: u32, pub trigger: CaptureTrigger, pub out_dir_parent: PathBuf,
    pub budget: Duration, pub tool_timeout: Duration }
pub enum ToolStatus { Ok, Failed(String), TimedOut, SkippedOverBudget }
pub struct ToolOutcome { pub name: String, pub file: String, pub status: ToolStatus, pub duration_ms: u64 }
pub struct CaptureReport { pub dir: PathBuf, pub root_pid: u32, pub trigger: CaptureTrigger,
    pub tree_pids: Vec<u32>, pub tools: Vec<ToolOutcome>, pub duration_ms: u64 }
```

Moved from `tddy-agent-launch/src/terminate_capture.rs`, name and signature unchanged:

```rust
#[async_trait]
pub trait AgentCapturer: Send + Sync {
    async fn capture(&self, request: CaptureRequest) -> io::Result<CaptureReport>;
}
```

- `OsCapturer { pub processes: Arc<dyn ProcessReader> }` and its implementation move to `tddy-process-capture/src`,
  over the unchanged `capture_process`.
- `CaptureTool`, `ToolKind`, `capture_tools`, `capture_with`, `capture_process`, `read_summary`, `SUMMARY_FILE` and
  `PS_FILE` stay in `src/`. The unit test of `label` moves with the enum.
- `src/lib.rs` has `pub use tddy_process_capture_api::api;`; the four files of `whole/tests/` name moved values
  through it.

### 3. `tddy-agent-launch` (P582)

- `terminate_capture.rs` loses the trait and `OsCapturer`; `CaptureStep.capturer` names the api's trait.
- `terminate_task.rs`: `CaptureRequest`, `CaptureTrigger` and `DEFAULT_TOOL_TIMEOUT` by their api paths.
- `launch_ports.rs`: `LaunchSessions.processes: Arc<dyn ProcessReader>` becomes
  `capturer: Arc<dyn AgentCapturer>`. Its one reader is `svc_signal_delete_session.rs`, which built an `OsCapturer`
  around it and now clones the port.
- `tests/termination_capture.rs`, `tests/termination_waits_for_exit.rs`: import paths only.

### 4. `tddy-session-lifecycle` (P296, P529, P594)

```rust
impl DaemonSessionHost {
    pub fn with_metrics_store(self, store: Arc<dyn MetricHistory>) -> Self          // was Arc<MetricsStore>
    pub fn metrics_store(&self) -> Option<Arc<dyn MetricHistory>>
    pub fn with_metrics(self, metrics: Option<Arc<dyn MetricsRecorder>>) -> Self    // was Arc<DaemonMetrics>
    pub(crate) fn metrics(&self) -> Option<Arc<dyn MetricsRecorder>>
    pub fn with_agent_capturer(self, capturer: Arc<dyn AgentCapturer>) -> Self      // new
    pub async fn freeze_observations(&self, processes: &dyn ProcessReader, at: Instant) -> Vec<(String, Observation)>
    pub async fn tick_freeze_watchdog(&self, watchdog: &mut FreezeWatchdog, processes: &dyn ProcessReader, at: Instant)
        -> Vec<Arc<TaskHandle>>
}
pub fn spawn_freeze_watchdog(host: Arc<DaemonSessionHost>, config: &FreezeWatchdogConfig,
    processes: Arc<dyn ProcessReader>) -> Option<JoinHandle<()>>
```

| File | Change |
|---|---|
| `svc_host_groups.rs` | the two install fields hold the ports; `HostPorts` gains `agent_capturer`, unwired as `NoAgentCapturer` |
| `svc_agent_capture_wiring.rs` (new) | `with_agent_capturer`, and `NoAgentCapturer`, whose every capture is an error naming that builder, as `NoWorkspaceSandboxProvisioner` does |
| `svc_metrics_wiring.rs`, `svc_metrics_store_wiring.rs` | signatures above |
| `handler_state.rs` | `capturer` from the ports in place of `processes`; `metrics` needs no cast |
| `svc_shutdown_terminations.rs` | the host's capturer in place of an `OsCapturer` it built |
| `svc_freeze_watchdog.rs` | `QuietCapture` gains `capturer` and calls it; the CPU reading is `processes.walk(&pids)` |
| `terminal_session_adapter/session_process_roots.rs` | the path of `SessionProcessRoots` |

### 5. `tddy-daemon-rpc` (P140, T71)

- `exec_tool.rs`, `exec_tool/project_home/daemon_home.rs`: the `metrics_store` field is `Option<Arc<dyn MetricHistory>>`.
- `exec_tool/project_home/metrics.rs`: import paths; the calls are the port's two methods.
- `tests/support/mod.rs`: `a_host_recording_metrics` takes the port, and a new
  `a_host_capturing_with(instance_id, peers, config, capturer: Arc<dyn AgentCapturer>) -> Host` sits beside it.

### 6. `tddy-daemon` (wiring)

- `runtime/mount.rs`: `.with_metrics(self.metrics.clone().map(|m| m as _))`, and
  `.with_agent_capturer(Arc::new(OsCapturer { processes: Arc::new(OsProcesses) }))` in the same chain, before the host
  is installed.
- `runtime/tasks.rs`: passes `Arc::new(OsProcesses)` to `spawn_freeze_watchdog`.
- `build_context.rs` and `runtime.rs` do not change. The crate gains `//packages/tddy-process-capture`.
- **New test**, `tests/runtime_captures_an_agent_before_killing_it.rs`: the host of a `runtime::build` daemon holds an
  agent that ignores SIGTERM; shutting its children down leaves one capture directory with a `summary.json`. Nothing
  else would notice a missing `with_agent_capturer`.

### 7. Suites

| Suite | Goes to | Why |
|---|---|---|
| `tddy-daemon-rpc/tests/project_home_metrics_tools_acceptance.rs` (whole) | `tddy-daemon-rpc/whole/wiring-tests` | runs over the real SQLite store |
| the three `#hard-stop` 2/5 tests of `tddy-daemon-rpc/tests/terminate_session_acceptance.rs` | the same part, `terminate_session_capture_acceptance.rs` | read the summary and the process listing of a real capture |
| `tddy-session-lifecycle/tests/freeze_watchdog.rs`, `tests/agent_capture_notification.rs` | new part `tddy-session-lifecycle/whole/wiring-tests` | assert the directory and `summary.json` of a real capture |

- Each moved suite installs the real `OsCapturer` or `MetricsStore`; its assertions do not change. The two in the RPC
  part share `tests/support/mod.rs` with `#[path]`, as `tools-cli-tests` does, so the part gains `test_compile_data`
  and the crates that module names.
- `terminate_session_acceptance.rs` keeps its nine other tests and drops the `capture_path` field they do not read.
- Every other suite that stops an agent past its grace (`delete_session_escalation`, `shutdown_terminations`, those
  nine) asserts the outcome, not a capture. On their hosts the capture is now refused, which the task log says, and the kill follows.

### 8. Manifests, lists and docs

- `BUILD.bazel`: `has_api = True` on the two targets; the callers' labels become the apis. `Cargo.toml` of the callers
  keeps the packages, because an api has no Cargo package; `tddy-process-capture` gains `async-trait`, which the
  workspace already has.
- The new wiring part: `Cargo.toml`, `BUILD.bazel`, `README.md`, the root `Cargo.toml` and `BUILD.bazel` lists,
  `Cargo.lock`, `crates.json`. The two apis join the root `BUILD.bazel` list.
- `bazel/acceptance/`: the labels of the three suites that move whole, in `daemon-rpc.txt`, `session-lifecycle.txt`,
  `flat-api-actions-api.txt`, `flat-api-fs-entry-points.txt`, `flat-api-remote-shell-api.txt`, `flat-api-ssh-key-api.txt`,
  `flat-ports-changeset-format.txt`, `flat-ports-discovery-vocabulary.txt` and `flat-ports-sandbox-values.txt`.
- At wrap: the READMEs of the two targets and of the wiring parts, and `tddy-agent-launch/docs/module-layout.md`.

## Decisions

- **The process reader is an argument of the watchdog, not a port of the host.** Forgetting it is then a compile error.
  A host field that refuses would be hidden: the watchdog reads a failed walk as zero CPU time, and a capture reads it
  as an empty tree, so both would carry on with wrong data.
- **The host holds the capturer, unwired as a refusal.** Three places need it: a stop, a shutdown and the watchdog.
  Rejected: a constructor parameter (149 calls in 140 files). A refusal is visible: the task log says
  `capture failed: ...`, no directory is answered, and a suite that expects a capture fails.
- **`AgentCapturer` moves with its name.** It is the port this node needs, and two suites implement it already.
- **`LaunchSessions` holds the capturer in place of the process reader,** which it used only to build one.
- **`MetricHistory` has the two reads and not `record`.** No caller of the three records; the sampler does, inside the store's crate.
- **`PS_FILE` and `read_summary` stay out of the api.** One reads a file, and only suites that move use either.
- **A new wiring part for the lifecycle's two suites.** Its two existing parts are for jails and for the `tddy-tools`
  binary. Rejected: doubles in place, because the suites check what a real capture leaves on disk.
- **Contract self-review:** every use of `tddy_metrics`, `tddy_metrics_store` and `tddy_process_capture` in the three
  callers, `src`, `tests` and `whole`, was listed by grep and has a line in steps 3 to 5 or 7. The apis hold values,
  errors and ports; the only functions are `label` and `Display`. No row cascades, so no follow-up node is needed.

## TODO

- [x] Create changeset
- [x] Contract commit: delete `P140`, `P296`, `P529`, `P582`, `P594` and `T71`
- [ ] `/green`: implement `## Plan`; guard green; scoped builds and tests quoted in the PR
- [ ] `/validate-changes`, then `/pr-wrap`
