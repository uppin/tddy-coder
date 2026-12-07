# The sessions drawer shows live, broken and was-live sessions apart — PRD

**Date**: 2026-12-07
**PRD Type**: Enhancement
**Status**: 🚧 In Progress
**Streak**: `#live-truth` 4/5

## Affected Features

- The sessions drawer: its status dot, its Active and Remaining grouping, and the project main entry. These live in `packages/tddy-session-web` and are documented in `docs/ft/web/`.
- [Session liveness](../../daemon/session-liveness.md), consumed via `SessionEntry.liveness` (`#live-truth` 3/5).

## Summary

The drawer reads `SessionEntry.liveness` and draws each state differently:

| `liveness` | Indicator | Group |
|---|---|---|
| `LIVE` | solid green dot (blinking while working; yellow when it needs input), as today | Active |
| `UNREACHABLE` | a **broken-connection** icon (unplugged), with the tooltip "Connection lost — the agent may still run" | Active |
| `WAS_LIVE` | a **hollow green ring**, with the tooltip "Was running — click to resume" | Active |
| `STOPPED` | grey dot, as today | Remaining |

The project main entry's house icon follows the same states. An orchestrator is painted active only while it, or a session it owns, is `LIVE`.

## Background

The operator decided (2026-12-07) that solid green means *running now*. Sessions that cannot be confirmed are shown with a broken-connection indicator next to the active ones, and sessions that were live before a shutdown are shown as a hollow green ring and reactivate on click.

## Proposed Changes

### What's Changing

- **`sessionIndicatorFor`** gains the indicators `"unreachable"` and `"was-live"`. `SessionIndicatorDot` draws them, including in the house shape.
- **`connectionStatusForSession`** and the Active/Remaining partition (`sessionStackGroups.ts`) use `liveness`. The close × stays on all three Active states.
- **A listing from a daemon that predates `liveness`** sends `LIVENESS_UNSPECIFIED`. The drawer reads it from `isActive`: true is live, false is stopped. This is a compatibility mapping for peers on older builds. The operator consented to it on 2026-12-07, and it is marked `TODO(remove once every daemon sends liveness)`.

### What's Staying the Same

- Clicking a session still only selects it. Reactivating on click is `#live-truth` 5/5.
- The colours of the live states.

## Acceptance Criteria

- [ ] A `LIVE` row shows the solid green dot. An `UNREACHABLE` row shows the broken-connection icon. A `WAS_LIVE` row shows the hollow ring. A `STOPPED` row shows the grey dot.
- [ ] `UNREACHABLE` and `WAS_LIVE` rows sit in the Active group, and a `STOPPED` row in Remaining.
- [ ] The project main entry shows the same four looks.
- [ ] An orchestrator whose only owned session is `WAS_LIVE` is not painted live.
