# 2026-12-09 — The sessions drawer draws live, broken-connection and was-live sessions apart

**Type:** Feature · `#live-truth` 4/5, PR [#1183](https://github.com/uppin/tddy-coder/pull/1183)

The drawer's status dot follows `SessionEntry.liveness` ([session-liveness](../../daemon/session-liveness.md))
instead of the single `isActive` bit: a **live** session keeps its solid green dot (blinking while
working, yellow while it needs input), a session held while its **target cannot be asked**
(`UNREACHABLE`) draws a broken-connection icon — "Connection lost — the agent may still run" — and a
session that **was running before the daemon stopped** (`WAS_LIVE`) draws a hollow green ring —
"Was running — click to resume". Solid green stays strictly *running now* (operator decision,
2026-12-07).

All three non-stopped states sit in the **Active** partition with their close × and dormant pane
(Activities view, Resume) reachable; only stopped sessions fold under **More**. The project main
entry's house icon follows the same states, and the orchestrator painting rule counts `LIVE`
children only. A listing from a daemon that predates `liveness` (`UNSPECIFIED`) is read from
`isActive`, a compatibility mapping marked `TODO(remove once every daemon sends liveness)`.

Feature: [session-drawer.md § Indicator Token](../session-drawer.md#indicator-token),
[§ Active / Remaining Partition Separator](../session-drawer.md#active--remaining-partition-separator).
