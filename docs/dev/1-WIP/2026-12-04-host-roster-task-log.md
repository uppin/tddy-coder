# Changeset: tasks carry labels and a persisted line log; TaskService lists, pages, follows and greps it

**Date**: 2026-12-04
**Status**: 🚧 In Progress
**Type**: Feature
**Complexity**: 4 — three crates (tddy-task, tddy-service proto, tddy-daemon-sandbox), proto contract change, file persistence through the tddy-fs port, concurrent append/follow
**Streak**: `#host-roster` 1/10 — `feature/host-roster/task-log`
**PR**: [#1120](https://github.com/uppin/tddy-coder/pull/1120) (draft)

## Initial Discovery

[2026-12-04-host-roster-task-log-initial-discovery.md](./2026-12-04-host-roster-task-log-initial-discovery.md)
— Exploration 4 (tddy-task, TaskService) is the State A source for this node.

## Prerequisites

| Entry | Verdict |
|---|---|
| [oversized-file-terminal-capture.md](../../../packages/tddy-task/docs/code-issues/oversized-file-terminal-capture.md) | **Reference.** The line log is a new module (`task_log.rs`); `terminal_capture.rs` must not grow. |
| [complexity-terminal-capture-feed.md](../../../packages/tddy-task/docs/code-issues/complexity-terminal-capture-feed.md) | **Unrelated** — not touched. |
| [2026-09-15-rpcservice-has-no-cancellation-surface.md](../todo/2026-09-15-rpcservice-has-no-cancellation-surface.md) | **Reference.** A `WatchTask` log follow whose caller is gone keeps its broadcast receiver until the task ends; bounded, not fixed here. |

## Affected Packages

- **tddy-task**: [README.md](../../../packages/tddy-task/README.md) — `task_log`, `logged_process`, `task_store` modules; labels, retention, filtered listing
- **tddy-service**: `proto/tasks.proto` — fields, log channel kind, two RPCs
- **tddy-client-web**, **tddy-rust-typescript-tests**: regenerated `tasks_pb.ts`
- **tddy-daemon-sandbox**: `src/task_service.rs` — the handler
- **tddy-daemon**: runtime wiring of the store root (`<tddy data dir>/tasks`) and restore at start

## Related Feature Documentation

- PRD: [docs/ft/daemon/1-WIP/PRD-2026-12-04-host-roster-task-log.md](../../ft/daemon/1-WIP/PRD-2026-12-04-host-roster-task-log.md)
- [docs/ft/daemon/background-tasks.md](../../ft/daemon/background-tasks.md)

## Summary

A task may carry a **line log** — stdout/stderr/info lines with absolute offsets — kept bounded on
disk for tasks that ask to be **kept** (24 h, outside the 200-task cap, restored at daemon start). Tasks
carry **labels** (well-known `host`). A **logged process** body runs a program and streams its lines
live into the log. `TaskService` filters `ListTasks`, follows a log from an offset, reads by offset or
tail, and greps.

## Responsibility

- `tddy_task::task_log` — `TaskLog`, `LogLine`, `LogStream`, `LogPage`, `GrepQuery`, `GrepMatch`,
  `GrepResult`, `TaskLogError`, `DEFAULT_LOG_CAP_BYTES`.
- `tddy_task::logged_process` — `LoggedProcess` (a `TaskBody`).
- `tddy_task::task_store` — `TaskStore`, `KEPT_TASK_TTL`, `DAEMON_RESTARTED`.
- `tddy_task` task metadata — `TaskLabels`, `LABEL_HOST`, `Retention`, `TaskSpec`, `TaskFilter`,
  `TaskState`; `TaskHandle::{labels, retention, log, finished_unix_ms}`, `TaskContext::log`;
  `TaskRegistry::{spawn_with, list_matching, with_store, restore_kept}`.
- `tasks.proto` — `CHANNEL_KIND_LOG`, `LogStreamProto`, `TaskLogLine`, the new `TaskInfo` /
  `ListTasksRequest` / `WatchTaskRequest` / `TaskOutputEvent` fields, `ReadTaskOutput`,
  `GrepTaskOutput` and their messages.
- `TaskServiceImpl` handling of all of the above.

## Boundaries

- No agent tool (n5 `task-tools`), no web view (n2 `task-output-view`), no host label producer (n3).
- No session scoping of `TaskService` (it stays operator-wide, as today).
- `LoggedProcess` is **not** a git runner (#1119): it takes its environment from its caller
  (`env_clear` + explicit `env`) and adds nothing.
- PTY/byte channels, `TerminalCapture`, `SendInput`, `WatchTaskList`, the default 5 min / 200 retention.

## Placement

**Streak:** `#host-roster` — n1 of 10
**Unit:** stack `task-log` — position 1 of 10 (**n1** · n2 · n3 · n4 · n5 · n6 · n7 · n8 · n9 · n10)
**Base:** `master`
**Why stacked:** every other node consumes its surface; it is the stack root.

## Dependencies

None — stack root. It consumes only `master`.

## Draft PR contract

The first push of this PR publishes:
- the `tddy-task` types and method signatures listed under Responsibility, bodies
  `// TODO(task-log): implement`;
- the `tasks.proto` changes (generated code builds), the two new `TaskServiceImpl` methods returning
  `unimplemented`;
- the failing acceptance and unit tests below.

## Green wave

**Wave:** 1 of 3
**Greenable independently:** yes — its tests use only its own types, a `MemFs`/tempdir store and a
stub shell script.
**Concurrent with:** n2 `task-output-view`
**Blocks:** n3, n4, n5, n6, n8, n9 (behaviour: tasks with a log and labels); n2 (surface only)

The streak's dependency edges (behaviour needs `⇒`, surface only `→`):

    n1 ⇒ n3, n4, n5, n6, n8, n9      n1 → n2
    n3 ⇒ n7                          n3 → n4, n6, n8, n9, n10
    n4 ⇒ n8, n9                      n4 → n5, n10
    n5 ⇒ n9      n7 → n9, n10      n2 → n10

## Scope

- [x] `TaskLog` in memory and persisted, bounded, with read / tail / grep / subscribe
- [x] `LoggedProcess` streams stdout and stderr lines live; exit status; cancel
- [x] Labels, retention, `spawn_with`, `list_matching`
- [x] `TaskStore`: kept tasks written and restored; running-at-restart reads failed
- [x] `tasks.proto` + `TaskServiceImpl`: filters, `from_offset`, log-line events, `ReadTaskOutput`, `GrepTaskOutput`
- [x] Daemon wiring: store root, restore at start
- [x] `regex` dependency in `tddy-task` (approved by the operator 2026-12-04)

## Technical Changes

### State A

- `TaskHandle { id, session_id, kind, created_unix_ms, status, channels, cancel, pid_slot,
  result_json }` (`packages/tddy-task/src/task.rs:268`); `TaskRegistry::spawn(body, kind, session_id,
  channels)` (`registry.rs:102`); `TERMINAL_TASK_TTL = 5 min`, cap 200 (`registry.rs:14`, exit
  monitor). Output: per-channel broadcast(256) + 64 KiB `TerminalCapture`. Nothing persisted.
- `tasks.proto`: `ListTasks{session_token, daemon_instance_id}`, `TaskInfo` fields 1–8,
  `WatchTask{task_id, channel_id}` replays the whole ring, `TaskOutputEvent{channel_id, data,
  is_replay, status}`.
- Handler: `packages/tddy-daemon-sandbox/src/task_service.rs`; the daemon's one shared registry is
  `connection_arc.task_registry()`.

### State B

```rust
// tddy_task::task_log
pub const DEFAULT_LOG_CAP_BYTES: usize = 8 * 1024 * 1024;
pub enum LogStream { Stdout, Stderr, Info }
pub struct LogLine { pub offset: u64, pub unix_ms: u64, pub stream: LogStream, pub text: String }
pub struct LogPage { pub lines: Vec<LogLine>, pub first_offset: u64, pub next_offset: u64, pub truncated_before: bool }
pub struct GrepQuery { pub pattern: String, pub case_insensitive: bool, pub context_lines: u32, pub max_matches: u32 }
pub struct GrepMatch { pub line: LogLine, pub before: Vec<LogLine>, pub after: Vec<LogLine> }
pub struct GrepResult { pub matches: Vec<GrepMatch>, pub truncated: bool }
pub enum TaskLogError { InvalidPattern(String), Io(String) }
pub struct TaskLog { /* lines + byte budget + broadcast + optional file */ }
impl TaskLog {
    pub fn in_memory(cap_bytes: usize) -> Self;
    pub fn persisted(fs: Arc<dyn tddy_fs::Fs>, path: PathBuf, cap_bytes: usize) -> Result<Self, TaskLogError>;
    pub fn append(&self, stream: LogStream, text: &str) -> u64;        // returns the line's offset
    pub fn read(&self, from_offset: u64, limit: usize) -> LogPage;
    pub fn tail(&self, lines: usize) -> LogPage;
    pub fn grep(&self, query: &GrepQuery) -> Result<GrepResult, TaskLogError>;
    pub fn subscribe(&self) -> tokio::sync::broadcast::Receiver<LogLine>;
    pub fn next_offset(&self) -> u64;
}

// tddy_task (task.rs / registry.rs)
pub const LABEL_HOST: &str = "host";
pub struct TaskLabels(pub BTreeMap<String, String>);
pub enum Retention { Default, Kept }
pub struct TaskSpec { pub kind: String, pub session_id: String, pub labels: TaskLabels,
                      pub retention: Retention, pub channels: Vec<Arc<TaskChannel>>, pub with_log: bool }
pub enum TaskState { Pending, Running, Completed, Failed, Cancelled }
pub struct TaskFilter { pub kind_prefix: Option<String>, pub host: Option<String>,
                        pub session_id: Option<String>, pub states: Vec<TaskState> }
impl TaskHandle { pub fn labels(&self) -> &TaskLabels; pub fn retention(&self) -> Retention;
                  pub fn log(&self) -> Option<Arc<TaskLog>>; pub fn finished_unix_ms(&self) -> Option<u64>; }
impl TaskContext { pub fn log(&self) -> Option<Arc<TaskLog>>; }
impl TaskRegistry {
    pub fn with_store(self, store: Arc<TaskStore>) -> Self;
    pub async fn spawn_with<B: TaskBody>(&self, body: B, spec: TaskSpec) -> Arc<TaskHandle>;
    pub async fn list_matching(&self, filter: &TaskFilter) -> Vec<Arc<TaskHandle>>;
    pub async fn restore_kept(&self) -> Result<usize, TaskLogError>;
}

// tddy_task::task_store
pub const KEPT_TASK_TTL: Duration = Duration::from_secs(24 * 60 * 60);
pub const DAEMON_RESTARTED: &str = "daemon restarted";
pub struct TaskStore { /* root dir + fs */ }
impl TaskStore { pub fn new(fs: Arc<dyn tddy_fs::Fs>, root: PathBuf) -> Self; }

// tddy_task::logged_process
pub struct LoggedProcess { pub program: PathBuf, pub args: Vec<OsString>, pub env_clear: bool,
                           pub env: Vec<(OsString, OsString)>, pub cwd: Option<PathBuf> }
impl TaskBody for LoggedProcess { /* lines → log as they arrive; exit → Completed{exit_code}; cancel → TERM */ }
```

```proto
enum ChannelKindProto { …; CHANNEL_KIND_LOG = 5; }
enum LogStreamProto { LOG_STREAM_UNKNOWN = 0; LOG_STREAM_STDOUT = 1; LOG_STREAM_STDERR = 2; LOG_STREAM_INFO = 3; }
message TaskLogLine { uint64 offset = 1; uint64 unix_ms = 2; LogStreamProto stream = 3; string text = 4; }
message TaskInfo { …; string session_id = 9; map<string, string> labels = 10; uint64 finished_unix_ms = 11;
                   uint64 log_next_offset = 12; bool kept = 13; }
message ListTasksRequest { …; string kind_prefix = 3; string host = 4; string session_id = 5; repeated TaskStatusProto states = 6; }
message WatchTaskRequest { …; optional uint64 from_offset = 5; }
message TaskOutputEvent { …; TaskLogLine log_line = 5; }
rpc ReadTaskOutput (ReadTaskOutputRequest) returns (ReadTaskOutputResponse);
message ReadTaskOutputRequest { string session_token = 1; string task_id = 2; string daemon_instance_id = 3;
                                optional uint64 from_offset = 4; uint32 limit = 5; uint32 tail = 6; }
message ReadTaskOutputResponse { TaskInfo task = 1; repeated TaskLogLine lines = 2; uint64 first_offset = 3;
                                 uint64 next_offset = 4; bool truncated_before = 5; }
rpc GrepTaskOutput (GrepTaskOutputRequest) returns (GrepTaskOutputResponse);
message GrepTaskOutputRequest { string session_token = 1; string task_id = 2; string daemon_instance_id = 3;
                                string pattern = 4; bool case_insensitive = 5; uint32 context_lines = 6; uint32 max_matches = 7; }
message TaskGrepMatch { TaskLogLine line = 1; repeated TaskLogLine before = 2; repeated TaskLogLine after = 3; }
message GrepTaskOutputResponse { repeated TaskGrepMatch matches = 1; bool truncated = 2; }
```

A log task exposes one `CHANNEL_KIND_LOG` channel (`channel_id = "log"`) in `TaskInfo.channels`.
`WatchTask` on it with `from_offset` replays `read(from_offset, ∞)` as `is_replay` log-line events,
then live lines, then a final status event. Store layout: `<root>/<task_id>/task.json` (kind, session,
labels, created, status, finished) + `<root>/<task_id>/log.jsonl`. `restore_kept` drops entries older
than `KEPT_TASK_TTL` and turns a non-terminal status into `Failed{DAEMON_RESTARTED}`. Limits: grep
`max_matches` capped at 500, `context_lines` at 20; `limit` capped at 2 000 lines.

### Delta

- **tddy-task**: new `task_log.rs`, `logged_process.rs`, `task_store.rs`, `json_wire.rs` (🆕 during
  green: the hand-rolled JSON codec the store's two files need, no `serde` in this crate);
  `task.rs` (labels, retention, log, finished time, 🆕 `ChannelKind::Log`), `registry.rs`
  (`spawn_with`, filter, store, kept tasks excluded from the cap and the 5 min TTL — they use
  `KEPT_TASK_TTL`); `Cargo.toml` + `regex = "1"` (plus the `io-util` feature of the existing
  `tokio` dependency, for the line reader).
- **tddy-service**: `proto/tasks.proto` as above.
- **tddy-client-web** / **tddy-rust-typescript-tests**: regenerated `tasks_pb.ts` (committed generated
  code, `scripts/generated-code.sh` is a CI gate).
- **tddy-daemon-sandbox**: `task_service.rs` — filters, info fields, `from_offset`, two RPCs.
- **Existing tests** (mechanical, for the new proto fields): `..Default::default()` on 11
  `ListTasksRequest` / `WatchTaskRequest` literals in `tddy-daemon-sandbox/tests/action_{service,sandbox}_acceptance.rs`
  and `tddy-session-lifecycle/tests/task_service_acceptance.rs`.
- **tddy-daemon**: the shared registry gets `with_store(TaskStore::new(fs, data_dir/tasks))` and
  `restore_kept()` at runtime mount.

## Implementation Milestones

- [x] `TaskLog` in memory: append/read/tail/grep/subscribe/cap
- [x] `TaskLog` persisted + `TaskStore` + `restore_kept`
- [x] Labels, retention, `spawn_with`, `list_matching`
- [x] `LoggedProcess`
- [x] Proto + handler
- [x] Daemon wiring

## Testing Plan

Integration tests in `tddy-task/tests/` (they also pin the unit-level edges — tail, offset paging,
grep windows, the cap — so no separate `#[cfg(test)]` module was written in the red step) with a stub POSIX shell script for `LoggedProcess` (the
macOS first-exec warm-up applies — no timing asserts) and `MemFs`/tempdir for the store; the handler
tested in-process against a real `TaskRegistry` (no transport). Unit tests for paging edges and grep
windows inside `task_log.rs`.

## Acceptance Tests

**tddy-task** — `packages/tddy-task/tests/task_log_acceptance.rs`
- `a_logged_process_streams_its_stdout_and_stderr_lines_in_order_while_it_runs`
- `a_logged_process_that_exits_non_zero_completes_with_its_exit_code`
- `tail_returns_the_last_lines_and_the_offset_to_follow_from`
- `reading_from_an_offset_pages_forward_and_says_where_to_resume`
- `grep_returns_each_match_with_its_context_and_stops_at_max_matches`
- `grep_matches_case_insensitively_when_asked`
- `an_invalid_grep_pattern_is_refused_naming_the_error`
- `the_log_drops_its_oldest_lines_past_its_cap_and_advances_its_first_offset`
- `a_follower_receives_each_line_appended_after_it_subscribed`
- `a_cancelled_logged_process_ends_cancelled_and_its_process_is_gone`

**tddy-task** — `packages/tddy-task/tests/kept_tasks_acceptance.rs`
- `a_kept_task_outlives_three_hundred_later_terminal_tasks`
- `a_kept_task_and_its_log_are_restored_by_a_new_registry_on_the_same_store`
- `a_task_running_when_the_registry_stopped_is_restored_failed_daemon_restarted`
- `list_matching_filters_by_kind_prefix_host_session_and_state`
- `a_kept_task_ends_failed_naming_the_error_when_its_store_is_broken`

**tddy-daemon-sandbox** — `packages/tddy-daemon-sandbox/tests/task_service_log_acceptance.rs`
- `read_task_output_with_tail_answers_the_last_lines_and_next_offset`
- `watch_task_from_an_offset_replays_from_it_then_follows_new_lines`
- `grep_task_output_answers_matches_and_says_when_truncated`
- `grep_task_output_refuses_an_invalid_pattern_as_invalid_argument`
- `list_tasks_filters_by_host_label_and_state`
- `task_info_carries_session_labels_and_the_log_channel`

## Technical Debt & Production Readiness

_(populated during development)_

**Red-step baseline (2026-12-04):** `./dev cargo clippy -p tddy-task -p tddy-service -p tddy-daemon-sandbox --all-targets --no-deps -- -D warnings`
is clean. Without `--no-deps` it stops on a pre-existing `unused import: tddy_fs::Fs` in
`tddy-session-activity/src/session_deletion.rs:10` (on master, not this node's). Red: the 20 acceptance tests
fail at `TODO(task-log)` (`registry.rs` `with_store`/`spawn_with`, `task_log.rs` `append`).

## Decisions & Trade-offs

- **Line offsets, not byte offsets**: paging and grep are line-oriented; a line is the unit both the
  web and the tools render. Bytes stay on the PTY/byte channels.
- **Kept = persisted**: the operator chose a file-backed log (2026-12-04); only kept tasks touch disk.
- **`WatchTask` extended, not a new stream RPC** (operator choice): log lines ride `TaskOutputEvent.log_line`.
- **#1119**: `LoggedProcess` never inherits the daemon's environment implicitly.
- **A kept task whose log cannot be persisted ends Failed** (operator decision 2026-12-04, after
  green): no degradation to an in-memory log — the task registers and ends `Failed` straight away,
  the store's error named in its status, its body never run (`spawn_with` still answers the handle).
- **`json_wire`, a hand-rolled JSON codec**: `tddy-task` has no `serde` and no new dependency was
  in scope; the store's two files carry only strings, integers and booleans, so the format is
  encoded and decoded in one private module, pinned by round-trip unit tests.

## Restructuring (wrap step 3.5 — file-length gate)

The gate measured four files at or over 500 production lines over `origin/master..HEAD`; three were
decomposed here, engine-driven through `tddy-tools restructure` (item anchors, `check --deep` before
each apply, `verify --against` after; green baseline before, same green after — 36 scoped targets,
0 failed):

| File | Before → after (production lines) | Split |
|---|---|---|
| `packages/tddy-task/src/task.rs` | 541 → 344 | `TaskChannel` + `AppliedOffset` → `task_channel.rs` (201); callers keep the `tddy_task::TaskChannel` facade |
| `packages/tddy-task/src/registry.rs` | 601 → 465 | `restore_kept`/`restored_status` → `registry_restore.rs` (64); `exit_monitor`/`escalation_safety_net` → `registry_monitor.rs` (97) |
| `packages/tddy-daemon-sandbox/src/task_service.rs` | 635 → ~415 | the free proto-mapping helpers and the log-follow machinery → `task_view.rs` (218); the RPC impl stays |
| `packages/tddy-rust-typescript-tests/gen/tasks_pb.ts` | 606 → 967 | **not split** — committed generated code under the CI drift gate (`scripts/generated-code.manifest`); a split would be reverted by the next regeneration. Alert-only |

Two supporting changes the engine required, recorded here because they touch files the changeset
does not otherwise claim:

- **`chore(daemon-sandbox)`: the `#[path]`-mounted tests modules** (`jail_exit_watch`,
  `tab_jail_paths`, `tab_jails`) moved to their conventional `<module>/tests.rs` locations and the
  attributes dropped — the restructure engine's module-tree reader refuses a crate that carries
  them, which would have blocked this and every later node's engine-driven split in this package.
- The engine's first `task_channel` attempt re-pointed cross-crate callers onto the new module path;
  rolled back and re-applied with `reexport: "outside"` so callers outside `tddy-task` keep the
  `lib.rs` facade and the diff stays in this package.

## Refactoring Needed

### From /validate-changes
### From /validate-tests

Run 2026-12-04; every finding below was either fixed in this run or carries the reason it was not.

- ✅ **[MAJOR] Missing edge case — a log longer than one read page is never watched** (`task_service_log_acceptance.rs`). No test exercised `WatchTask` on a log holding more than `MAX_READ_LINES`; that gap hid a production bug (blocker 1 under `/validate-prod-ready`). **Fixed**: the bug fixed in production and covered by the new `watching_a_log_longer_than_the_read_limit_replays_every_line_it_holds`.
- ✅ **[MINOR] The published limits are enforced but pinned by no test** (`task_log_acceptance.rs`). `read` clamps at `MAX_READ_LINES`, `grep` at `MAX_GREP_MATCHES` / `MAX_GREP_CONTEXT`; nothing failed if the clamps were dropped. **Fixed**: new `a_read_is_capped_at_the_published_line_limit_even_when_asked_for_more` and `a_grep_caps_its_matches_and_context_at_the_published_limits`.
- ⏸ **[MINOR] The `_acceptance` file suffix** (`task_log_acceptance.rs`, `kept_tasks_acceptance.rs`, `task_service_log_acceptance.rs`). The fluent-tests guideline accepts `unit` / `integration` / `e2e` as scope markers and says `acceptance` partitions nothing. **Not applied**: the suffix is this repo's established convention (`action_service_acceptance.rs`, `task_service_acceptance.rs`, …) and this changeset's Acceptance-Tests contract names these exact files; renaming on a stack root churns every successor for a name. Deferred to a repo-wide renaming decision.
- ⏸ **[MINOR] `wait_terminal` / `wait_for_line` helpers duplicated** across `task_log_acceptance.rs`, `kept_tasks_acceptance.rs` and (a variant in) `registry.rs` tests. **Not applied**: the third suite lives in `tddy-daemon-sandbox`, so sharing needs a test-support module; ~10 duplicated lines per file don't justify that churn on a stack root.
- Reviewed, acceptable: `the_log_drops_its_oldest_lines_past_its_cap_and_advances_its_first_offset` bounds `first_offset > 0` and `held <= 100` loosely — justified by the comment: the exact drop count depends on byte accounting, and the exact anchors (last line text, `next_offset`) are asserted exactly.

### From /validate-prod-ready

- ✅ **[BLOCKER] `WatchTask` replay dropped every held line past the first read page** (`task_view.rs` `follow_log`). The replay was one `read(from_offset, MAX_READ_LINES)` (2 000 lines) although the contract — this changeset's § Technical Changes and the proto doc comment — is `read(from_offset, ∞)`; the live filter was then seeded with the log's frontier (`page.next_offset`), so a follower on a log holding more than one page silently lost every held line between the replay's end and the frontier. **Fixed**: `replay_held_lines` pages through everything the log holds and the live filter is seeded with the last replayed line + 1.
- ✅ **[MINOR] Channel kinds mapped to bare literals** (`task_view.rs` `handle_to_proto`): `1..5` duplicated the proto enum's values. **Fixed**: `ChannelKindProto::*` casts.
- ✅ **[MINOR] Stale `TODO(green)` in `list_tasks`** (`task_service.rs`): "filter by session_id once per-session scoping is implemented" — the function now *does* filter by `session_id` (as a query). **Fixed**: the comment now names the actual gap (auth scoping; the field is a query filter, not scoping).
- ✅ **[MINOR] `TaskStore::root()` referenced nowhere** (`task_store.rs`). **Fixed**: removed.
- ⚠️ **Recorded — per-line persistence failure of a kept log is warn-logged, not fatal** (`task_log.rs` `append`): the line still lives in memory; a later-restored log may be missing it. Accepted: the mirror is best-effort by design and the failure is named in the log; failing the task for a mirror hiccup would stretch the "kept task whose log cannot be persisted ends Failed" decision past its scope (the log's construction, not per-line mirroring). Known debt.
- ⚠️ **Recorded — a kept task on a store-less registry silently degrades** (`registry.rs` `build_log`): it gets an in-memory log and writes no record, while `restore_kept` on a store-less registry errors. Inconsistent strictness; the daemon always wires a store, and refusing kept spawns on a store-less registry would change `spawn_with`'s infallible signature. Needs an operator decision — deferred.
- Acceptable: `restore_kept` fails the whole mount when one stored `log.jsonl` is unreadable — deliberate, matches the `Result`-returning no-fallback design (already recorded by `/validate-changes`).
- Acceptable: `logged_process.rs` `expect("stdout was piped at spawn")` — a spawn invariant, the message names it.

### From /analyze-clean-code

- ✅ **[MUST REFACTOR] `logged_process.rs` `run` — 66 lines.** **Fixed**: the command building extracted into `LoggedProcess::build_command`; `run` is now ~51 lines (needs-attention band; the select's two arms are the remaining bulk).
- ✅ **[MUST REFACTOR] `task_store.rs` `decode_task_record` — 68 lines.** **Fixed**: the status decoding extracted into `decode_status`; the reader is now ~45 lines.
- ✅ **[MUST REFACTOR] `task_view.rs` `follow_log` — ~85 lines** (after the replay fix). **Fixed**: the paging replay extracted into `replay_held_lines` in the same file — no file split; `follow_log` is now ~45 lines.
- ⏸ **[MUST REFACTOR] `task_service.rs` `watch_task` — ~128 lines.** Not applied: the file is frozen for this stack (successor nodes rework the handler); the byte-follow loop belongs in `task_view.rs` beside `follow_log`, which is the successor's move. Deferred to the node that owns the handler.
- ⏸ **[MUST REFACTOR] `task.rs` `TaskHandle::with_spec` — 7 parameters.** An options struct would fit, but `task.rs` is frozen for the stack. Deferred to a follow-up outside the stack.
- ⚠️ **[NEEDS ATTENTION] recorded**: `logged_process.rs` `run` (~51), `task_view.rs` `handle_to_proto` (~55, and 5-parameter `follow_log`), `registry.rs` `spawn_with` (~55) and `register_and_launch` (~53), `json_wire.rs` `parse_string` (~47) — all in or beside frozen files, all inside the 41–60 band.
- ⚠️ **[MINOR] Magic value recorded**: `registry.rs` `broadcast::channel(256)` (twice) — a pre-existing value now living in a frozen file; deferred with the file.
- ⏸ **Duplication recorded**: the kept-record write (`kept_task_record` + `save_task` + error log) appears in both `spawn_with` and `register_and_launch` (`registry.rs`) — frozen file; deferred. Test-helper duplication is listed under `/validate-tests`.


## Validation Results

### /validate-changes

Ran 2026-12-04 on `origin/master..HEAD` (base verified current; leak check clean — the range is
this PR's four commits only):

- **Stack gate**: ✅ base `master`, branch contains `origin/master@174770510`; `origin/master..HEAD`
  holds only this PR's commits.
- **Diff scope**: ✅ only this PR's files — `tddy-task` (impl + its two acceptance suites),
  `tddy-service` proto, regenerated `tasks_pb.ts` in `tddy-client-web` / `tddy-rust-typescript-tests`,
  `tddy-daemon-sandbox` (handler + its acceptance suite + the two mechanical `..Default::default()`
  test-literal files), `tddy-daemon` runtime wiring, the planning documents, `Cargo.lock`.
- **Scope items**: 7/7 implemented; no silent drops.
- **Responsibility delivered**: ✅ no `todo!` / `unimplemented` left in the touched crates
  (`grep -rn 'todo!(' packages/tddy-task/src packages/tddy-daemon-sandbox/src` is clean).
- **Dependencies**: none (stack root) — nothing parent-owned to trespass on.
- **Boundaries held**: no agent tool, no web view, no host-label producer, no session scoping, no
  git runner, no PTY/byte-channel change; `terminal_capture.rs` untouched (its code-issue record
  requires it not to grow).
- **No dependent's behaviour**: ✅ nothing asserts a later node's surface.
- **No unplanned deletions**: ✅ none.
- **Risks**: one INFO — `restore_kept` fails the whole call (and so the daemon's mount) when one
  stored `log.jsonl` is unreadable; recorded for the wrap's attention, matches the changeset's
  `Result`-returning design.
- **Build validation**: `tddy-task`, `tddy-daemon-sandbox`, `tddy-daemon` build clean (clippy
  `--all-targets --no-deps -D warnings` clean; fmt clean).
### /validate-tests

Ran 2026-12-04 on `origin/master..HEAD` (base verified current), against the fluent-tests standard
(`generic-guidelines.md` + `rust/std-test.md` read first):

- **Tests analyzed**: 24 — the three suites this PR adds
  (`task_log_acceptance.rs` 12, `kept_tasks_acceptance.rs` 5, `task_service_log_acceptance.rs` 7),
  plus the mechanical `..Default::default()` literal edits in three pre-existing acceptance files
  and the four content-unchanged `tests.rs` moves.
- **Compliance**: three-act Given/When/Then throughout; intent-revealing names; exact-value
  assertions (tuples, exact offsets and texts); bounded waits on observable state (30 s deadline +
  poll, never sleeps-as-sync); no `#[ignore]`, no skips, no branching; `BrokenFs` is a hand-written
  in-memory fake, no mock ceremony; no wire-format handling in test bodies.
- **Issues found**: 4 — 1 Major (fixed), 3 Minor (2 fixed, 2 deferred). Details and reasons under
  **Refactoring Needed → From /validate-tests**.
- **Verification after the fixes**: `./test -p tddy-task -p tddy-daemon-sandbox` — 36 targets,
  0 failed (the pre-fix baseline plus the three new tests, all passing).

### /validate-prod-ready

Ran 2026-12-04 on the diff's 16 production files (test files and `#[cfg(test)]` modules excluded;
the four `tests.rs` moves are renames):

| Category | Count | Status |
|----------|-------|--------|
| Mock code | 0 | ✅ |
| Dev fallbacks | 0 | ✅ |
| TODO/FIXME | 1 (clarified) | ✅ |
| Unused code | 1 (removed) | ✅ |
| Debug output | 0 | ✅ |

- **Blockers**: 1 — the `WatchTask` replay dropped every held log line past the first 2 000-line
  read page, and the live filter was seeded from the log's frontier, so the lines in between were
  lost silently (`task_view.rs` `follow_log`). **Fixed**; covered by a new regression test.
- **Warnings**: 4 fixed (channel-kind literals → proto enum casts, stale `TODO(green)` reworded,
  `TaskStore::root()` removed), 2 recorded as known debt with reasons (per-line log-mirror
  persistence failures are warn-logged; a kept task on a store-less registry silently degrades —
  needs an operator decision). Details under **Refactoring Needed → From /validate-prod-ready**.
- Status after fixes: ✅ Ready (the two recorded warnings are named, bounded and deliberate).

### /analyze-clean-code

Ran 2026-12-04 on the diff's production files (whole-file lengths; the four `tests.rs` moves
excluded as renames). **Overall score: C** — after this run's fixes, 2 must-refactor items remain,
both in files frozen for the stack (recorded under **Refactoring Needed → From /analyze-clean-code**).

| Metric | Excellent | Acceptable | Needs Attention | Must Refactor |
|--------|-----------|------------|-----------------|---------------|
| File length | — | 16 (all ≤ 500) | 0 | 0 |
| Function length | most | 6 | 5 | 1 after fixes |
| Nesting depth | all (≤ 3) | — | — | — |
| Parameter count | most | — | 1 (`follow_log`, 5) | 1 (`TaskHandle::with_spec`, 7) |

- **Priority fixes applied this run**: `logged_process.rs` `run` (66 → ~51, `build_command`
  extracted), `task_store.rs` `decode_task_record` (68 → ~45, `decode_status` extracted),
  `task_view.rs` `follow_log` (~85 → ~45, `replay_held_lines` extracted in the same file — no file
  split).
- **Oversized files**: none. Every changed production file is ≤ 500 lines (largest:
  `registry.rs`, 465 production lines after the restructure). `terminal_capture.rs` (697) is *not*
  changed by this PR and is covered by its own code-issue record.
- **Magic values**: fixed this run — the channel-kind literals in `task_view.rs` and the 100 ms
  poll / 2 s SIGTERM grace in `registry_monitor.rs` (`CANCEL_POLL_INTERVAL`, `SIGTERM_GRACE`).
  One recorded: `broadcast::channel(256)` in the frozen `registry.rs`.
- **Duplication**: the kept-record write appears twice in the frozen `registry.rs`; the test-helper
  duplication is recorded under `/validate-tests`. Both deferred with reasons.


## TODO

- [x] Record initial discovery (`2026-12-04-host-roster-task-log-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests
- [x] TDD Red — write failing unit/integration tests
- [x] TDD Green — implement with quality code
- [x] Update documentation with progress
- [x] Repeat Red→Green→Update cycle until feature complete
- [x] Run the touched packages' tests (`./test -p {package}` per package) — verify 100% pass
- [x] Validate changes (/validate-changes)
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
