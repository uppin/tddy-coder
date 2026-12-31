# 2026-12-31 — The handler contract is an api, the rules are a library

**Type:** Refactor

- `api/` holds `WorkQueueHandler`, the stream types and `WORK_QUEUE_SERVICE`; `rpc` is gone.
- `rules/` holds the lineage, waves, schedules, groups, item annotations, links and files, statuses,
  numbering and the pure parts of the node views, commit flow and PR reads.
- `group_stack_sync` takes its own `StackOnGithub` / `PullOnStack` instead of GitHub's values.
- The service adapter moved to `tddy-daemon-rpc`.

Node n72 of `#flat-t4` (#1633).
