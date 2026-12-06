# 2026-12-06 — Orchestrator host tools: the `host_tools` family

**Type:** Feature

The `tddy-tool-engine` half of `#host-roster` 9/10 ([#1128](https://github.com/uppin/tddy-coder/pull/1128)).

- **Family** (`host_tools.rs`) — the six names (`LIST_HOSTS`, `ADD_HOST`, `REMOVE_HOST`,
  `START_HOST`, `STOP_HOST`, `SCHEDULE_HOST_SHUTDOWN`, `HOST_TOOL_NAMES` in catalogue
  order), `is_host_tool`, `host_tool_defs()` (schemas: `host_id` required everywhere but
  `ListHosts`; `ScheduleHostShutdown` also takes `at_unix_ms` / `extend_by_ms` /
  `cancel`), and the refusals `NO_HOSTS` and `not_on_roster(host_id)`.
- **Arguments** — `schedule_args_of` reads `ScheduleHostShutdown`'s args: `host_id` and
  exactly one of `at_unix_ms` (whole number of ms), `extend_by_ms` (≥ 1) and
  `cancel: true`; anything else is refused naming the field ("exactly one of
  at_unix_ms, extend_by_ms, cancel").
- **Port** — `HostToolPort`, standalone with `NO_HOSTS` defaults like n5's
  `TaskToolPort`: `list_hosts`, `add_host`, `remove_host`, `start_host`, `stop_host`,
  `schedule_host_shutdown`.
- **Dispatch** — `execute_host_tool` refuses an unknown tool name and malformed
  `args_json` before the port is asked, and a refusal the port answers travels verbatim:
  the provider's reason is the answer.
- **Registration** — the family joins the project-home catalogue (after the task
  tools), the read-only allow-list (the daemon's port applies the per-tool
  write/readiness), the pinned tool lists in `tddy-tools`' admission test, and the
  project-home prompt's roster paragraph.
