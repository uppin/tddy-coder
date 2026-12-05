# PR-stack package (`tddy-workqueue-web`)

**Package:** `packages/tddy-workqueue-web`
**Applies to:** the PR-Stack screen and its chat, and the workflow chat screen in the session drawer
**Added:** 2026-11-07 (#web-split 14/17, PR #850)

## Overview

The PR-stack orchestrator's screens are one package: the planned-PR list and panel with live branch,
PR and base-sync status, reorder and repoint, starting a planned PR's session, the orchestrator chat and
the workflow chat screen. It reaches daemons only through `tddy-client-web`, renders with `tddy-ui-web`,
opens sessions through `tddy-session-create-web` and chat through `tddy-chat-web`; it does not depend on
the web app or on LiveKit.

## Behaviour

- PR-stack behaviour is as before ([pr-stacking.md](../coder/pr-stacking.md),
  [pr-stack-live-status.md](../coder/pr-stack-live-status.md),
  [session-drawer.md § PR-Stack Chat Screen](session-drawer.md)).
- The queue view (`WorkQueueView`) shows one session's own work queue, addressed by that session's
  id, and creates no queue: a queue exists only because its session was started with one, and a
  `session_id`-addressed mutation from a session that owns none is refused with the hint
  ([pr-stacking.md § Opening a session's work queue](../coder/pr-stacking.md#opening-a-sessions-work-queue)).
- An expanded work-item row assigns an existing PR by number, removes it, links a session from the
  session list and unlinks one; a refusal is shown inline on that row. An item with an assigned PR
  shows its checks' running, failed and succeeded counts and, expanded, each check as the session PR
  tab's `CheckRow` (this package depends on `tddy-workspace-web` for it), kept live by the queue's
  `StreamWorkQueueStatus`, opened on the host that holds the queue — never polled
  ([pr-stacking.md § An item's assigned PR and linked sessions](../coder/pr-stacking.md#an-items-assigned-pr-and-linked-sessions-added-2026-11-22)).
- A work-item row shows its labels as chips and its badges by tone, apart from the derived status badge;
  a label selector above the list filters the queue to the items carrying a chosen label, and an
  expanded row edits its labels and clears a badge by key
  ([pr-stacking.md § Labels and badges on a work item](../coder/pr-stacking.md#labels-and-badges-on-a-work-item-added-2026-11-22)).
- A group item (`#pr-groups` 2/5) renders as one collapsed row — its title, roll-up phase,
  `merged/total`, the checks summed over its members' heads and an attention marker naming how many
  members need action and why — and expands into its members: a sub-header per stack (`stack #N`, or
  `stack` when unregistered) with its members bottom first, then `free PRs`, each member a full
  `WorkItemRow`. The expansion is the viewer's, remembered per queue in browser storage; a collapsed
  group's members issue no branch queries, and a member whose group is gone renders as a plain row
  ([pr-stacking.md § Work item groups](../coder/pr-stacking.md#work-item-groups)).
- A group row offers **Start group session** (`#pr-groups` 5/5): pressed, it opens the start form
  pre-filled for the group — the first unmerged member's branch to work on, the group item as the
  session's work item, the group's title and description as the first prompt — and disabled with the
  reason when a session cannot start (a live group session, or nothing left to work on), the same
  refusals `work_group_spawn_session` serves. Once the group has a live session, the row shows its
  chip (the same session indicator a member row renders) and clicking it opens that session.

## Acceptance criteria

- [x] PR-stack lives in `tddy-workqueue-web` and imports nothing from `tddy-web` or LiveKit (rule test).
- [x] Its specs pass from the package (`web.yml` runs them; `Web lint` typechecks it).
- [x] The drawer renders PR-stack sessions as before (`tddy-web`'s drawer-driven PR-stack specs pass).

Technical reference: [packages/tddy-workqueue-web/docs/README.md](../../../packages/tddy-workqueue-web/docs/README.md).
