# 2026-12-20 — A log line keeps its tag

**Type:** Feature

`task_log.rs` grows the tagged line: `LogTag { kind, attributes }` (exported from `lib.rs`),
`LogLine.tag: Option<LogTag>` and `TaskLog::append_tagged(stream, text, tag)`; `append` delegates
with no tag. A tagged line's JSONL carries `"tag":{"kind":…,"attributes":{…}}`; an untagged line
writes no `tag` field, and decoding treats a missing `tag` as `None`, so a log written before tags
existed still reads. Followers receive the tag with the line, and a kept task's tagged lines
survive a restore. Pinned by `tests/task_log_tags.rs` (6 tests). The wire mapping
(`TaskLogLine.tag`) is in `tddy-daemon-sandbox`; the feature picture is
[background tasks](../../../../docs/ft/daemon/background-tasks.md) § Session starts run as tasks.
Cross-package record: [start-tab task-log](../../../../docs/dev/changesets/2026-12-20-start-tab-task-log.md).
