# 2026-12-04 — The Work queue pane lists a project's automations

**Type:** Feature · **PR:** #1099 (`#automations` 4/4)

`project.ProjectService` gains `ListProjectAutomations(session_token, project_id)`: the automations
of the project **on this host** that belong to the caller's OS user, each
`{automation_id, name, enabled, trigger_summary, action_summary, target_session_id,
created_by_session_id, next_run_at_unix_ms?, last_run?: {at_unix_ms, outcome, detail}, pending?:
{since_unix_ms, waiting_for_session_id}}`. `trigger_summary` / `action_summary` are the daemon's
own one-line wording — `Trigger::summary` (`every 30 min`, `every 1 min`, `every 2 h`, `every 90 s`,
`cron 0 9 * * 1-5`, `on became_idle of <session> + 10 min`, `on turn_finished or ended of
<session>`) and `Action::summary` (`send a turn to <session>`, `post a message to <session>`,
`stop <session>`, `resume <session>`) — one wording the web and the later tools read instead of
parsing cron. The handler answers the host's `AutomationStore::list` for the caller's OS user; an
unknown project answers empty, a host with no automations installed answers `failed_precondition`,
and a pending run names the action's target as the session it waits for.

On the web, the orchestrator's Work queue pane lists them read-only under the pending-waits
indicator: `useAutomations` polls the new RPC on the pending waits' cadence, and
`AutomationsSection` shows one row per automation — name, trigger, action, next run and last run
with its outcome, relative times ("in 4 min", "12 min ago") with the absolute time as a tooltip, a
pending run as "pending — waiting for <session> to become idle", a disabled automation dimmed, "No
automations" when there are none, the error text when the listing fails. Editing stays with the
orchestrator tools.

Per-package accounts: `packages/tddy-service/docs/changesets/`,
`packages/tddy-daemon-rpc/docs/changesets/`, `packages/tddy-projects/docs/changesets/`,
`packages/tddy-automations/docs/changesets/`, `packages/tddy-client-web/docs/changesets/`,
`packages/tddy-session-web/docs/changesets/`, `packages/tddy-workqueue-web/docs/changesets/` —
same date and slug.

Feature: [docs/ft/daemon/automations.md § On the web](../../ft/daemon/automations.md#on-the-web).
