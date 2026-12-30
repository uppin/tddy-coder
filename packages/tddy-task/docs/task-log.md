# The task line log, labels and the kept-task store (tddy-task)

A task may carry a **line log** — stdout / stderr / info lines with absolute offsets — and **labels**;
a kept task is persisted through the `tddy-fs` port and restored by the next registry on the same
store. The RPC surface over it lives in [`tddy-daemon-sandbox`](../../tddy-daemon-sandbox/docs/task-and-action-services.md);
the feature picture is [background tasks](../../../docs/ft/daemon/background-tasks.md).

## `task_log` — the line log

`TaskLog` holds `LogLine { offset, unix_ms, stream, text, tag }` where `stream` is `Stdout`, `Stderr` or
`Info` (a line the task body wrote about its own progress). Offsets count lines from the first line
the log ever held: dropping the oldest lines past the cap advances `first_offset` and never renumbers
a line, so an offset a reader holds stays meaningful across the log's whole life.

- **Bounded**: a byte budget (`DEFAULT_LOG_CAP_BYTES`, 8 MiB) bounds the held lines' text; the oldest
  lines are dropped past it, always keeping at least one line.
- **Read**: `read(from_offset, limit)` clamps to the oldest held line and to `MAX_READ_LINES`
  (2 000); `tail(lines)` answers the last lines with the offset to follow from. A `LogPage` carries
  the window, `first_offset`, `next_offset` and whether lines before the window were dropped.
- **Grep**: a `regex` pattern with case insensitivity, context lines (capped at `MAX_GREP_CONTEXT`,
  20) and capped matches (`MAX_GREP_MATCHES`, 500); an invalid pattern is
  `TaskLogError::InvalidPattern` naming the regex problem.
- **Live**: `subscribe()` answers a `broadcast::Receiver<LogLine>`; a follower that falls further
  behind than the broadcast's capacity misses lines and sees `Lagged`.
- **Persisted**: `TaskLog::persisted(fs, path, cap)` loads an existing JSONL (one JSON object per
  line) and mirrors every append through the `tddy_fs::Fs` port; a write failure is warn-logged and
  the line lives on in memory — the mirror is best-effort, the log itself is the record.
- **Tagged**: a line may carry `tag: Option<LogTag>`, where `LogTag { kind, attributes }` holds a
  machine-readable kind (e.g. `start.step`) and string attributes, so a reader reads fields instead
  of parsing the text. `TaskLog::append_tagged(stream, text, tag)` writes a tagged line; `append`
  writes an untagged one. A tagged line's JSONL carries `"tag":{"kind":…,"attributes":{…}}`; an
  untagged line writes no `tag` field, and decoding treats a missing `tag` as `None`, so a log
  written before tags existed still reads. Followers receive the tag with the line, and a kept
  task's tagged lines survive a restore.

The JSON the log and the store write is encoded and decoded by `json_wire`, a private hand-rolled
codec (strings, integers, booleans — the crate has no `serde`), pinned by round-trip unit tests.

## `logged_process` — a body that streams its output

`LoggedProcess { program, args, env_clear, env, cwd }` names one program to run, and the
`LoggedProcesses` port (`api/logged_process.rs`) makes the `TaskBody` that runs it and appends its
stdout and stderr lines to the task's log as they are produced; `OsLoggedProcesses` implements it. It takes its environment
only from its caller — `env_clear` plus an explicit `env` — and adds nothing, so a caller never
inherits the daemon's environment by accident; it is not a git runner. Exit status `n` ends the task
`Completed { exit_code: Some(n) }`, a spawn failure `Failed`, and a cancel kills the child and ends
the task `Cancelled`.

## Labels, retention and filtered listing

`TaskSpec` carries `labels` (`TaskLabels`; `LABEL_HOST` is the well-known `host` label, whose value
is a host id such as `<parent>/coder/<account>/<owner>/<ws>`), a `retention` (`Default` or `Kept`)
and `with_log`. `TaskRegistry::spawn_with(body, spec)` registers the task with them — a logged task
exposes its log as a `ChannelKind::Log` channel with `channel_id = "log"` — and
`TaskRegistry::list_matching(&TaskFilter)` answers the tasks matching a kind prefix, a host label, a
session id and a set of states (`TaskState`), oldest first.

`TaskHandle` answers `labels()`, `retention()`, `log()` and `finished_unix_ms()`; a task body reads
its log through `TaskContext::log()`.

## `task_store` — where kept tasks live

`TaskStore::new(fs, root)` names the on-disk home: `<root>/<task_id>/task.json` (kind, session,
labels, created, status, finished) and `<root>/<task_id>/log.jsonl`. The registry writes a kept
task's record when it is spawned — so one still running at a restart is restorable — and rewrites it
just before its terminal status is published, race-free against a reader that observes the status.

`TaskRegistry::restore_kept()` registers the kept tasks found in the store as finished tasks: a
stored non-terminal status becomes `Failed { message: DAEMON_RESTARTED }`, the log is rebuilt from
`log.jsonl`, and entries older than `KEPT_TASK_TTL` (24 h) are dropped. It answers how many restored
and fails — loudly — when the store cannot be read; the daemon mounts the store under its data
directory and calls it at start.

## Module layout

| Module | Holds |
|---|---|
| `task.rs` | `TaskId`, `TaskStatus`, `TaskSpec`, `TaskLabels`, `Retention`, `TaskFilter` is in `registry`; `TaskHandle`, `TaskBody`, `TaskContext`, `ChannelKind` |
| `task_channel.rs` | `TaskChannel` and `AppliedOffset` — the byte channels and the stdin applied-offset ACK |
| `task_log.rs` | `TaskLog`, `LogLine`, `LogTag`, `LogStream`, `LogPage`, `GrepQuery`/`GrepMatch`/`GrepResult`, `TaskLogError` |
| `logged_process.rs` | `OsLoggedProcesses`, the body that runs a `LoggedProcess` |
| `task_store.rs` | `TaskStore`, `KEPT_TASK_TTL`, `DAEMON_RESTARTED`, the record encode/decode |
| `registry.rs` | `TaskRegistry` (spawn/spawn_with, list_matching, cancel), `TaskFilter`, `TaskState` |
| `registry_restore.rs` | `restore_kept` and the restored-status mapping |
| `registry_monitor.rs` | the exit monitor (retention TTL + cap) and the cancel escalation |
| `json_wire.rs` | the private JSON codec for the store's two files |

`terminal_capture.rs` and its modules are the PTY channels' capture/replay machinery — a line log is
not a terminal capture, and the two never mix.

## Tests

| Suite | What it pins |
|---|---|
| `tests/task_log_acceptance.rs` | a logged process streaming while it runs, tail and offset paging, grep with context and caps, the invalid-pattern refusal, the cap dropping the oldest lines, live followers, cancel |
| `tests/task_log_tags.rs` | a tagged line reading back with its kind and attributes, an untagged line without a tag, a follower receiving the tag, persistence and kept-task restore of tagged lines, a pre-tag log still reading |
| `tests/kept_tasks_acceptance.rs` | kept tasks outliving the 200-task window, restore by the next registry, running-at-restart → `Failed { DAEMON_RESTARTED }`, filtered listing, the broken-store → `Failed` contract |
| `tests/fs_port.rs` | the crate's own I/O goes through the `tddy_fs::Fs` port, never the disk directly |
