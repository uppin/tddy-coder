# oversized-file: `packages/tddy-session-activity/src/session_notifications.rs`

**Location:** `packages/tddy-session-activity/src/session_notifications.rs`
**Category:** oversized-file
**Detected:** 2026-12-11 by `/pr-wrap` step 3.5 file-length gate
**Metrics:** 499 → 504 production lines (to first `#[cfg(test)]`) — measured
`awk '/^[[:space:]]*#\[cfg\(.*test[),]/ {exit} {n++} END {print n+0}'` over the PR range
`origin/feature/hard-stop/terminate-task..HEAD`
**Restructure:** required — split along its per-kind constructors
(`notification_for_activity_status`, `notification_for_idle_transition`,
`notification_for_pending_question`, `notification_for_agent_tool_call`,
`notification_for_presenter_event`, …) into a constructors module, `/code-restructuring`
territory
**Status:** Open

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-28 | 504 → 504 | touched by #1475 (`#flat-ports` 5/16): the `tddy_changeset::agent_activity` → `tddy_changeset_format::agent_activity` use-path change only; no lines added or removed. Split still deferred to the post-stack follow-up |
| 2026-12-11 | 499 → 504 | first detection, at #1192's (`#hard-stop` 2/5) wrap gate: +5 (`captured: None` in the five full-field `SessionNotification` literals for the new `AgentCaptured` source). No other `#hard-stop` node touches this file in the stack tip's history; split deferred to the post-stack follow-up so all four of #1192's over-budget files land in one coordinated restructure |
| 2026-12-28 | 504 → 515 | worse by 11 (#flat-ports 8/16, #1478): the bus's `publish` is reached through the api's `NotificationPublisher` port and the imports it needs. Split measured and prepared, **not taken**: #1475 (`feature/flat-ports/changeset-format`), which lands next in the streak, also modifies this file, and a split here would conflict on its landing rebase — left for the stack sweep |

## What the tool found

The file sat one literal under the 500-production-line budget; the operator-approved
structured `CaptureNotice` field (one `captured: None` per existing constructor, per the
changeset's Decisions & Trade-offs) pushed it 5 lines over.

## Why it matters here

Every new notification source lands as another full-field literal in every constructor:
the file grows by construction, and at this size each wording change pulls reviews
across all kinds.

## What would close it

A `/code-restructuring` split of the per-kind constructors out of the shared core,
with the green baseline and the same green after. Deferred to the post-stack
follow-up (see `docs/dev/todo/2026-12-11-hard-stop-n2-oversized-files-deferred-to-post-stack.md`).

## Verified by hand

2026-12-11 — counted directly from the file at HEAD (`88870320c`); the five added lines
are `captured: None` literals, confirmed in the PR-range diff. Not re-derived by an
analyzer.
