# 2026-12-04 — Tasks carry labels and a persisted line log; TaskService lists, pages, follows and greps it

**Type:** Feature

The first node of the `#host-roster` streak ([#1120](https://github.com/uppin/tddy-coder/pull/1120)):
every later node consumes this surface.

- **tddy-task** — the line log (`TaskLog`: offsets, byte-budget cap that never renumbers, tail /
  offset reads, grep with context, live followers, JSONL persistence through the `tddy-fs` port),
  `LoggedProcess` (a task body that streams its child's output lines live, taking its environment
  only from its caller), `TaskStore` (kept tasks as `task.json` + `log.jsonl`), labels and retention
  on the task metadata, `spawn_with` / `list_matching` / `restore_kept`. The store's JSON is a
  private hand-rolled codec (`json_wire`; no `serde` here). Wrap-driven splits:
  `task_channel.rs`, `registry_restore.rs`, `registry_monitor.rs`.
- **tddy-service** — `tasks.proto`: `CHANNEL_KIND_LOG`, `LogStreamProto`, `TaskLogLine`, the new
  `TaskInfo` / `ListTasksRequest` / `WatchTaskRequest` / `TaskOutputEvent` fields, `ReadTaskOutput`
  and `GrepTaskOutput`; the generated `tasks_pb.ts` in `tddy-client-web` and
  `tddy-rust-typescript-tests` regenerated (a CI drift gate).
- **tddy-daemon-sandbox** — the handler: filtered `ListTasks`, the new `TaskInfo` fields,
  `WatchTask` from an offset on a log channel (the replay pages through everything the log holds —
  the one-page version silently dropped held lines past the first 2 000, found and fixed at the
  wrap), `ReadTaskOutput`, `GrepTaskOutput`; the proto views and the log-follow machinery live in
  `task_view.rs`.
- **tddy-daemon** — wiring only: the shared registry is built with the task store under the daemon's
  data directory, and `restore_kept()` runs at the runtime mount.

Decisions worth finding later: a kept task whose log cannot be persisted ends `Failed` naming the
store's error (operator ruling after green — no silent degradation to memory); line offsets, not
byte offsets (a line is the unit the web and the tools render); `WatchTask` extended rather than a
new stream RPC. The streak's successors are [#1121](https://github.com/uppin/tddy-coder/pull/1121)
and up.
