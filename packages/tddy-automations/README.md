# tddy-automations

Per-project automations: a **trigger** (cron in the host's local time zone, or an interval) and an
**action** (`send_turn`, `post_message`), kept per project on this host and run by the daemon's
engine. The `tddy-tool-engine` tools and the `tddy-daemon-rpc` ports sit above it.

## Quick Start

### Testing
```bash
cargo test -p tddy-automations
```

## Architecture

- `model` — what an automation is, and its run state; serde `tag = "kind"`, `rename_all =
  "snake_case"`, so adding a trigger or action variant is additive.
- `schedule` — `validate_trigger` and `next_run_after`: the first match strictly after a `now`,
  cron in local time, intervals anchored at `trigger_set_at_unix_ms`.
- `store` — `AutomationStore`: one JSON file per project
  (`<data dir>/projects/<project_id>/automations.json`), atomic whole-file rewrite, reload that
  skips runs missed while closed and keeps pending ones. Holds the **automations clock**: opened at
  a `now`, advanced by the engine to every `now` it acts at; the tools anchor at it, so trigger and
  engine never disagree about what "now" is.
- `engine` — `AutomationEngine::tick(now)` runs what is due; `on_session_event` releases a pending
  run when its target's `became_idle` arrives. Delivery goes through the `AutomationPorts` trait,
  which the daemon implements over its own turn and message delivery.

## Documentation

### Technical Implementation (How)
- [Feature document](../../../docs/ft/daemon/automations.md) — what automations do
- [Changesets](./docs/changesets/) — applied changeset history
