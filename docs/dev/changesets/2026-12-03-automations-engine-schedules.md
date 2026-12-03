# 2026-12-03 — Orchestrators schedule turns and messages with cron and interval automations

**Type:** Feature · **PR:** #1097 (`#automations` 2/4)

Orchestrators create **automations** — a trigger (5-field `cron` in the daemon host's local time
zone, or an `interval` of 60 s to 7 days anchored where the trigger was set) plus an action
(`send_turn` into the target's terminal, `post_message` into its inbox from the automation's creator)
— through four project-home tools, and the daemon runs them: a new `tddy-automations` crate keeps
them per project in `automations.json` and its engine runs what is due, holding a run for a busy
target until its `became_idle`, skipping a run for a stopped target and never catching up a run
missed while the daemon was down. The daemon ticks the engine every second, feeds it the host's
`became_idle` records, and delivers through its own turn and message ports.

Per-package accounts: `packages/tddy-automations/docs/changesets/`,
`packages/tddy-tool-engine/docs/changesets/`, `packages/tddy-daemon-rpc/docs/changesets/`,
`packages/tddy-tools/docs/changesets/`, `packages/tddy-daemon/docs/changesets/`,
`packages/tddy-session-lifecycle/docs/changesets/` — same date and slug.

Feature: [docs/ft/daemon/automations.md](../../ft/daemon/automations.md).
Targets are this host's only (deferred:
`docs/dev/todo/2026-12-03-automations-targets-are-this-host-only.md`); event triggers, the
stop/resume actions and the web surface are not in this change.
