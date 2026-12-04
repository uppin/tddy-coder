# 2026-12-04 — The Work queue pane lists a project's automations

**Type:** Feature · **PR:** #1099 (`#automations` 4/4)

The dashboard's Work queue pane of a session that owns a work queue now shows the project's
automations, read-only, in an **Automations** section under the pending-waits indicator. `project.
ProjectService` gains `ListProjectAutomations(session_token, project_id)`: the automations of the
project on this host that belong to the caller's OS user, each with its name, whether it is
enabled, the daemon's one-line wording of its trigger and action (`every 30 min`, `cron 0 9 * *
1-5`, `on became_idle of <session> + 10 min`; `send a turn to <session>`, `post a message to
<session>`, `stop <session>`, `resume <session>`), its target and creator sessions, when it runs
next, what its last run did (`delivered`, `failed`, `skipped`, `coalesced`, with the refusal or
skip reason as the detail), and whether a run is pending and on what session. The wording is the
daemon's own (`Trigger::summary` / `Action::summary`), so the web parses no cron expression.

The section polls the RPC on the pending waits' cadence: a disabled automation is dimmed, a
pending run reads "pending — waiting for <session> to become idle", times are relative ("in 4
min", "12 min ago") with the absolute time as a tooltip, an empty project shows "No automations",
and a failed listing shows its error. Create, edit and delete stay with the
[orchestrator tools](automations.md#the-tools).

Feature: [docs/ft/daemon/automations.md § On the web](../automations.md#on-the-web).
