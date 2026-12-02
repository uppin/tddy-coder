# Automations in the Work queue pane (read-only) - PRD

**Date**: 2026-12-02
**PRD Type**: Enhancement
**Status**: 🚧 In Progress
**Streak**: `#automations` n4 of 4

## Affected Features

- `docs/ft/daemon/automations.md` — the RPC
- Web: the orchestrator's Work queue tab (`tddy-session-web` `SessionWorkQueueTab`, the pane that already
  shows pending waits, #1091)

## Summary

The operator sees a project's automations, read-only, in an **Automations** section of the orchestrator's
Work queue tab: name, trigger, action and target, enabled, next run, last run with its outcome, and
whether a run is pending (and on what). Served by a new `ProjectService.ListProjectAutomations` RPC.
Editing stays with the orchestrator tools.

## Proposed Changes

### What's Changing

- **RPC** `ListProjectAutomations { session_token, project_id }` →
  `{ automations: [{ automation_id, name, enabled, trigger_summary, action_summary, target_session_id,
  created_by_session_id, next_run_at_unix_ms?, last_run?: {at_unix_ms, outcome, detail}, pending?:
  {since_unix_ms, waiting_for} }] }` — this host's store for the project, filtered to the caller's OS user.
  `trigger_summary` / `action_summary` are the daemon's own one-line wording (`every weekday 09:00`,
  `cron 0 9 * * 1-5`, `every 30 min`, `on became_idle of main + 10 min`, `send turn to main`).
- **View** — an `Automations` section under the pending-waits indicator: one row per automation, a
  disabled one dimmed, an empty project shows "No automations", a failed load shows its error. Times are
  shown relative ("in 4 min", "12 min ago") with the absolute time as a tooltip. Refreshes on the same
  cadence as the pending-waits indicator.
- Registered in the unbundle residual-method list (`tddy-service/tests/unbundle_service_split.rs`).

### What's Staying the Same

- No web create / edit / delete / pause.

## Acceptance Criteria

- [ ] The RPC answers a project's automations with their run state; another user's are not listed; an
      unknown project answers empty.
- [ ] The Work queue tab shows a row per automation with name, trigger, action, next and last run.
- [ ] A pending run shows "pending — waiting for <session> to become idle".
- [ ] No automations → "No automations"; an RPC error → the error text.

## References

- #1091 (pending waits) — the pattern this follows
- `docs/dev/todo/2026-11-16-session-watches-are-not-shown-on-the-web.md` — sibling gap, not closed here
