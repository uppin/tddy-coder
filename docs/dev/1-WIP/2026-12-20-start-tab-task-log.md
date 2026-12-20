# Changeset: a session start keeps its progress as its task's tagged log (#start-tab 1/8)

**Date**: 2026-12-20
**Status**: 🚧 In Progress — contract pushed (surface + failing tests)
**PR**: [#1268](https://github.com/uppin/tddy-coder/pull/1268)
**Type**: Feature
**Complexity**: 4 — three crates (tddy-task, tddy-agent-launch, tddy-daemon-sandbox) + a proto change (`TaskLogLine.tag`) + generated TS; integration tests over a real streamed start
**Snapshot mode:** full — the node changes Rust and a proto; the worktree builds Rust normally

## Initial Discovery

[2026-12-20-start-tab-task-log-initial-discovery.md](./2026-12-20-start-tab-task-log-initial-discovery.md)

## Prerequisites

| Item | Verdict | What this change does |
|---|---|---|
| [`2026-10-03-start-phases-and-code-index-warm-skip-sandboxed-tool-and-split-starts.md`](../todo/2026-10-03-start-phases-and-code-index-warm-skip-sandboxed-tool-and-split-starts.md) | ⚠ DURING | Sandboxed, tool and stack-child starts emit no phases, so their log holds only call and end lines. Not fixed here; the log renders whatever the start emits. |
| [`2026-08-01-session-attach-ui-follow-ups.md`](../todo/2026-08-01-session-attach-ui-follow-ups.md) | ℹ ANSWERED (for this streak) | `WatchTask` still refuses forwarding; the streak reads a start's log on the host that holds it (per-host client), so no forwarding is needed. Entry stays open. |
| `packages/tddy-task/docs/code-issues/oversized-file-terminal-capture.md` | — Unrelated | not touched |

## Affected Packages

- **tddy-task**: [README.md](../../../packages/tddy-task/README.md), [docs/task-log.md](../../../packages/tddy-task/docs/task-log.md) — tagged log lines.
- **tddy-service**: `proto/tasks.proto` — `TaskLogTag`, `TaskLogLine.tag`.
- **tddy-daemon-sandbox**: `src/task_view.rs` — the tag on the wire.
- **tddy-agent-launch**: `src/start_task.rs`, new `src/start_task_log.rs`, `src/session_coordinate_handlers.rs`.
- **tddy-client-web**, **tddy-rust-typescript-tests**: regenerated `src/gen/tasks_pb.ts` / `gen/tasks_pb.ts`.
- **tddy-session-lifecycle**: acceptance tests only.

## Related Feature Documentation

- [PRD-2026-12-20-start-task-log.md](../../ft/daemon/1-WIP/PRD-2026-12-20-start-task-log.md)
- [background-tasks.md](../../ft/daemon/background-tasks.md) § Session starts run as tasks, § the line log

## Summary

The streamed start's task (`start_session`) is spawned with a line log, `Retention::Kept` and owner
labels; every `StartSessionEvent` it forwards is also appended to that log as one human line with a
structured tag (`LogTag { kind, attributes }`, new in `tddy-task`); the end of the start is a final
`start.end` line, and a succeeded start's task result is `{"session_id": …}`.

## Background

See the PRD. Nothing can read a start after it begins except the caller holding its stream; the
task registry already offers a durable, followable log (`with_log`, `Kept`, `ReadTaskOutput`,
`WatchTask`, web `useTaskLog`) that the start does not use.

## Responsibility

- `tddy-task`: `LogTag`, `LogLine.tag`, `TaskLog::append_tagged`, tag persistence in `log.jsonl`.
- `tasks.proto`: `TaskLogTag`, `TaskLogLine.tag = 5`; `tddy-daemon-sandbox::task_view::log_line_to_proto` maps it; regenerated TS.
- `tddy-agent-launch::start_task_log` (new, `pub`): the tag vocabulary (`START_*_TAG` kinds,
  `START_LABEL_*` label keys), `StartLogRenderer` (event → lines, with the clone-progress gate),
  `start_end_line`.
- `tddy-agent-launch::start_task`: `start_task_spec`, logging in `StartTask::run` / `run_start`, the
  task result.
- The spawn in `session_coordinate_handlers.rs::stream_start_session_at_session_coordinate`.

## Boundaries

- Does not list starts anywhere (n3 `list-starts`), nor render them in the web (n4/n5).
- Does not change `StreamStartSession` events, their order, or cancel semantics.
- Does not make the unary `StartSession` a task.
- Does not record the interactive launch call (n2 `launch-call`, standalone) — it renders any
  `remote_call` the start emits, whatever its outcome.
- Does not change the orchestrator's start ledger.

## Placement

**Streak:** `#start-tab` — n1 of 8
**Unit:** stack `task-log` — position 1 of 7 (**n1** · n3 · n4 · n5 · n6 · n7 · n8)
**Base:** `master`
**Snapshot mode:** full
**Why stacked:** n3 lists starts from this node's kept, labelled start tasks and their log tails; n5 folds this node's tags.

## Dependencies

None — this is the stack's root.

## Draft PR contract

The first push of this PR publishes, with failing tests:

- `tddy_task::{LogTag, LogLine { tag }, TaskLog::append_tagged}` (signatures; bodies `todo!()`-free:
  `append_tagged` marked `// TODO(task-log): implement` and returning the untagged append's offset so
  the crate builds);
- `tasks.proto` `TaskLogTag` + `TaskLogLine.tag` and the regenerated TS;
- `tddy_agent_launch::start_task_log::{START_STEP_TAG, START_CLONE_TAG, START_CALL_TAG,
  START_WORKTREE_TAG, START_END_TAG, START_LABEL_OS_USER, START_LABEL_PROJECT_ID,
  START_LABEL_SESSION_TYPE, START_LABEL_AGENT, START_LABEL_DISPLAY_NAME, START_LABEL_TARGET,
  START_LABEL_ORCHESTRATOR_SESSION_ID, StartLogLine, StartLogRenderer, start_end_line}`;
- the acceptance and unit tests below, failing for this node's missing implementation.

## Green wave

**Wave:** 1 of 5
**Greenable independently:** yes — its tests start sessions in-process and read this node's own log.
**Concurrent with:** n2 `launch-call` (#1272)
**Blocks:** n3 `list-starts` (#1275) — behaviour: its tests list starts by this node's labels, state and log tail; n5 #1279 reads its log (surface)

Real dependency edges (behaviour needs `⇒`, surface-only `→`):

    n1 ⇒ n3      n1 → n5      n3 → n4 ⇒ n5 ⇒ n7 ⇒ n8      n4 ⇒ n7, n8      n5 ⇒ n8      n3 ⇒ n6      (n2: standalone)

    stack line and waves (pass 2, final): n1 1 · n3 2 · n4 2 · n5 3 · n6 peer-starts 3 · n7 modal-handoff 4 · n8 pane-handoff 5

## Scope

- [ ] Tagged log lines in `tddy-task` (memory, `log.jsonl`, follow)
- [ ] `TaskLogLine.tag` on the wire (`ReadTaskOutput`, `GrepTaskOutput`, `WatchTask`) + regenerated TS
- [ ] Start task spawned with log, `Kept`, owner labels
- [ ] Every forwarded start event rendered as a tagged line; end line; result JSON
- [ ] Package docs updated at wrap (`tddy-task/docs/task-log.md`, `background-tasks.md` via PRD)

## Technical Changes

### State A

- `tddy-task/src/task_log.rs:64-69` `LogLine { offset, unix_ms, stream, text }`; `append(stream, text) -> u64` (:220); `encode_log_line`/`decode_log_line` (:328-367) write `{"offset","unix_ms","stream","text"}`.
- `tasks.proto:212-217` `TaskLogLine { offset, unix_ms, stream, text }`; `tddy-daemon-sandbox/src/task_view.rs:37` `log_line_to_proto`.
- `session_coordinate_handlers.rs:320-334`: `self.task_registry.spawn(StartTask{..}, START_TASK_KIND, "", Vec::new())` — no log, no labels, default retention; `resolve_os_user(..)?` at :285 is computed and discarded.
- `start_task.rs`: `StartTask::run` (:44-83) sends `Started`, runs `run_start` (:205-246; its forwarding task :214-220 relays every progress event into `tx`), then `Result` or `Err`.
- `tddy-task`: `TaskSpec { kind, session_id, labels, retention, channels, with_log }` (`task.rs:39-49`), `TaskRegistry::spawn_with` (`registry.rs:105`), `TaskContext::log()` (:326), `TaskContext::set_result(json)` (:316), restore marks a running kept task `Failed{"daemon restarted"}` (`registry_restore.rs:15-22`).

### State B

- A log line may carry `tag: Option<LogTag>`; tagged lines persist and restore; the wire carries `TaskLogLine.tag`.
- Each streamed start is a kept `start_session` task with a log and labels `os_user`, `project_id`, `session_type`, `agent`, and when set `display_name`, `target`, `orchestrator_session_id`.
- Its log: one line per forwarded event per the PRD table, then one `start.end` line; result `{"session_id": "<id>"}` on success.

### Delta

#### tddy-task
- `task_log.rs`: `pub struct LogTag { pub kind: String, pub attributes: BTreeMap<String, String> }`; `LogLine.tag: Option<LogTag>`; `TaskLog::append_tagged(&self, stream: LogStream, text: &str, tag: LogTag) -> u64`; `append` delegates with `None`; jsonl adds `"tag":{"kind":…,"attributes":{…}}` only when present; decode treats a missing `tag` as `None` (old logs stay readable).
- `lib.rs`: export `LogTag`.
#### tddy-service
- `tasks.proto`: `message TaskLogTag { string kind = 1; map<string, string> attributes = 2; }`; `TaskLogLine { …; TaskLogTag tag = 5; }`.
#### tddy-daemon-sandbox
- `task_view.rs::log_line_to_proto` sets `tag`.
#### tddy-agent-launch
- New `src/start_task_log.rs` (`pub mod start_task_log` in `lib.rs`).
- `start_task.rs`: `pub(crate) fn start_task_spec(req: &StartSessionRequest, os_user: &str) -> TaskSpec`; `StartTask::run` logs; `run_start` takes `Option<Arc<TaskLog>>` and appends in its forwarding loop.
- `session_coordinate_handlers.rs`: keep `let os_user = resolve_os_user(..)?;`, spawn with `spawn_with(StartTask{..}, start_task_spec(&req, &os_user))`.
#### tddy-client-web, tddy-rust-typescript-tests
- Regenerated `tasks_pb.ts`.

## Implementation — numbered green steps

Each step ends green for the tests it names; commit after each step whose tests pass; push at
milestones 3 and 6. Run every command from the repo root.

1. **Tagged lines in `tddy-task`.** In `packages/tddy-task/src/task_log.rs` add `LogTag`, the
   `tag` field, `append_tagged`, and the jsonl encoding/decoding above; fix every `LogLine { … }`
   literal in the workspace (`grep -rn "LogLine {" packages/*/src packages/*/tests`) with `tag: None`.
   Prove: `./dev cargo test -p tddy-task --test task_log_tags` (all pass) and
   `./dev cargo test -p tddy-task --test task_log_acceptance --test kept_tasks_acceptance` (still pass).
2. **The tag on the wire.** Edit `packages/tddy-service/proto/tasks.proto` as in the Delta; map it in
   `packages/tddy-daemon-sandbox/src/task_view.rs::log_line_to_proto`; regenerate TS with
   `./dev scripts/generated-code.sh write packages/tddy-client-web` and
   `./dev scripts/generated-code.sh write packages/tddy-rust-typescript-tests`.
   Prove: `./dev cargo test -p tddy-daemon-sandbox --test task_service_log_acceptance` and
   `./dev bun run generated-code` (no drift).
3. **The renderer.** Implement `packages/tddy-agent-launch/src/start_task_log.rs`:
   - `StartLogRenderer::new()`; `fn lines_for(&mut self, event: &StartSessionEvent) -> Vec<StartLogLine>` per the PRD table
     (`Phase` → `start.step` with `step` from `start_phase::Step` as snake_case — `clone`,
     `worktree`, `semantic_index`, `agent`, `key_unlock`, `reattach`, `session_files` — and
     `boundary` `begin`/`end`, `detail` when non-empty; `CloneProgress` → `start.clone` only when the
     stage changes or the percent reaches the next multiple of 5; `RemoteCallActivity::Started` →
     `start.call phase=started`; `RemoteCallActivity::StderrLine` → stream `Stderr`,
     `start.call phase=output`; `RemoteCall` → `start.call phase=ended` with `outcome`
     (`exited`/`timed_out`/`unreachable`/any other value as its proto name lower-cased),
     `exit_code` when exited, `duration_ms`; `WorktreeReady` → `start.worktree`; `KeepAlive`,
     `AttachmentProgress`, `Started`, `Result` → none);
   - `fn start_end_line(ended: &Result<StartSessionResponse, Status>) -> StartLogLine` (`state`
     `succeeded` + `session_id` / `cancelled` when `Code::Cancelled` / `failed` + `error` + `code`
     (the status code's snake_case name, e.g. `failed_precondition`); a response carrying
     `branch_conflict` is `failed` too, with `branch`, `owner_session_id`, `suggested_branch` and
     the error "The branch <b> is already used by session <id>" — it created no session).
   Text is human: step labels match the web's `STEP_ROWS` ("Cloning repository", "Unlocking SSH
   key", "Worktree", "Semantic index", "Agent"); a call is `▶ <host>: <command>` /
   `✓ <host>: <command> (<s> s)` / `✗ <host>: <command> — exit <code>` / `✗ … — timed out` /
   `✗ … — unreachable`.
   Prove: `./dev cargo test -p tddy-agent-launch --test start_task_log_lines`.
4. **The spec.** `start_task_spec` in `start_task.rs`: kind `START_TASK_KIND`, `with_log: true`,
   `retention: Retention::Kept`, labels from the request (`project_id`, `session_type`, `agent`,
   `display_name`, the target's host id from `req.target` when set, `orchestrator_session_id`) and
   `os_user`; use it at the spawn in `session_coordinate_handlers.rs` with `spawn_with`.
   Prove: `./dev cargo test -p tddy-session-lifecycle --test start_task_log_acceptance a_streamed_start_is_a_kept_task`.
5. **Logging the start.** In `StartTask::run`: take `ctx.log()`; append a first INFO line naming the
   start (`Starting <session_type> in <project_id> on <host>`, no tag); pass the log to `run_start`,
   whose forwarding loop appends `renderer.lines_for(&event)` for each `Ok` event **before** sending
   it; after the start ends, append `start_end_line(&ended)` and, on success,
   `ctx.set_result(serde_json::json!({"session_id": response.session_id}).to_string())`. A
   branch-conflict response is still sent on the stream unchanged, but the task body returns an
   error with the end line's message, so the task ends `Failed` (n3 lists it failed, not succeeded). The undo of
   a cancelled start keeps its current behaviour; its end line is `cancelled` (or `failed` with the
   undo's message when the undo failed).
   Prove: `./dev cargo test -p tddy-session-lifecycle --test start_task_log_acceptance`.
6. **Scoped gates.** `./dev cargo clippy -p tddy-task -p tddy-agent-launch -p tddy-daemon-sandbox -- -D warnings`;
   `./dev cargo fmt --all --check`;
   `./dev cargo test -p tddy-task -p tddy-daemon-sandbox`;
   `./dev cargo test -p tddy-agent-launch --test start_task_log_lines --test start_keepalive --test session_start_deadline`;
   `./dev cargo test -p tddy-session-lifecycle --test start_task_log_acceptance --test start_cancel_acceptance --test start_phase_acceptance`.
   Then push and read CI (`scripts/ci-status.sh --watch` in the background, `--failures` after).
7. **Docs** (during `/pr-wrap`): `packages/tddy-task/docs/task-log.md` (tags), the PRD applied to
   `docs/ft/daemon/background-tasks.md`.

## Testing Plan

- **Integration (acceptance)** — `packages/tddy-session-lifecycle/tests/start_task_log_acceptance.rs`,
  reusing the in-process `DaemonSessionHost` harness of `start_cancel_acceptance.rs` /
  `start_phase_acceptance.rs` (a project whose origin is itself; `/bin/cat` as the claude binary;
  `a_daemon_cloning_from(url)` for a clone and for a failing clone). The task is read through
  `service.task_registry()` (`get_by_str`, `TaskHandle::log()`, `labels()`, `retention()`,
  `status()`), never by sleeping: the stream is drained to its end first.
- **Unit** — `packages/tddy-agent-launch/tests/start_task_log_lines.rs`: `StartLogRenderer` over
  hand-built events.
- **tddy-task** — `packages/tddy-task/tests/task_log_tags.rs` over `TaskLog` and a store-backed
  registry (as `kept_tasks_acceptance.rs` does).
- **Wire** — a new test in `packages/tddy-daemon-sandbox/tests/task_service_log_acceptance.rs` (its in-process `TaskServiceImpl` harness): `ReadTaskOutput` returns the tag.

## Acceptance Tests

### tddy-session-lifecycle — `tests/start_task_log_acceptance.rs`
- `a_streamed_start_is_a_kept_task_with_a_line_log_and_its_owner_labels`
- `the_start_log_tells_each_step_beginning_and_ending_in_the_order_the_stream_sent_them`
- `the_start_log_ends_with_the_session_it_created_and_the_task_result_names_it`
- `a_start_whose_clone_fails_ends_its_log_with_the_error`
- `a_cancelled_start_ends_its_log_cancelled`
- `a_start_refused_for_a_taken_branch_ends_failed_naming_the_branch_and_its_owner`

### tddy-agent-launch — `tests/start_task_log_lines.rs`
- `a_step_beginning_is_one_line_tagged_with_its_step_and_boundary`
- `a_waiting_step_carries_its_detail`
- `clone_progress_is_logged_when_its_stage_changes_and_every_five_percent`
- `a_remote_call_is_logged_when_it_starts_for_each_stderr_line_and_when_it_ends`
- `a_failed_remote_call_names_its_exit_code`
- `a_ready_worktree_names_its_branch_and_checkout`
- `keep_alives_and_attachment_progress_write_no_line`
- `the_end_line_names_the_session_a_start_created`
- `the_end_line_of_a_failed_start_carries_its_error`
- `the_end_line_of_a_cancelled_start_says_so`
- `the_end_line_of_a_branch_conflict_is_failed_with_the_branch_and_suggestion`

### tddy-task — `tests/task_log_tags.rs`
- `a_tagged_line_reads_back_with_its_kind_and_attributes`
- `an_untagged_line_reads_back_without_a_tag`
- `a_follower_receives_a_lines_tag`
- `a_persisted_logs_tagged_line_reads_back_from_its_file`
- `a_kept_tasks_tagged_lines_survive_a_restore`
- `a_log_written_before_tags_existed_still_reads`

### tddy-daemon-sandbox — `tests/task_service_log_acceptance.rs` (new test)
- `read_task_output_answers_a_lines_tag`

## TODO

- [x] Record initial discovery (`2026-12-20-start-tab-task-log-initial-discovery.md`)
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

## Technical Debt & Production Readiness

### Red state at the contract commit (2026-12-20)

- ❌ 24 new tests, failing for this node's missing implementation: 6 in `start_task_log_acceptance.rs`
  (the start task has no log, labels or kept retention), 1 in `task_service_log_acceptance.rs`
  (`log_line_to_proto` sends no tag), 10 in `start_task_log_lines.rs` (the renderer writes nothing),
  4 in `task_log_tags.rs` (`append_tagged` drops the tag).
- ✅ Guards passing by design: `an_untagged_line_reads_back_without_a_tag`,
  `a_log_written_before_tags_existed_still_reads`, `keep_alives_and_attachment_progress_write_no_line`,
  and the 7 existing `task_service_log_acceptance` tests.
- ✅ Neighbouring suites green on the surface: `start_cancel_acceptance` 5/5, `start_phase_acceptance` 3/3.
- ⚠️ Pre-existing, not this node's: `cargo clippy -p tddy-agent-launch -- -D warnings` stops in
  `tddy-session-activity` (`src/session_deletion.rs:10`, unused import `tddy_fs::Fs`), on master too.
  Scoped clippy of this node's own crates is blocked by it until master is fixed.

## Decisions & Trade-offs

- **One source: the task's log** (operator, 2026-12-20: "the task's output is the natural source";
  step header from tagged lines). A tag is `{kind, attributes}` rather than a string grammar, so
  both the Rust writer and the TS fold read fields, not parse text.
- **Kept retention for every start**: a failed start must outlive the 5-minute default (operator:
  stays until dismissed). Succeeded starts are kept too; the list (n3) hides them once their session
  is listed.
- **Clone progress every 5 % or stage change**: the row (n4) shows the latest line and the tab (n5)
  the clone percent; finer steps would flood the log on a large clone.

## Refactoring Needed

_(populated by validation phases)_

## Validation Results

_(populated by validation commands)_
