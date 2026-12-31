# oversized-file: spec_launch.rs

**Location:** `packages/tddy-agent-launch/src/spec_launch.rs`
**Category:** oversized-file
**Detected:** 2026-12-19 — `/pr-wrap` step 3.5 file-length gate on #1253 (`#supervised-rpi5` 5/5); measured to the first `#[cfg(test)]`
**Metrics:** **520 production lines** · budget 500 · 1.04× over
**Thresholds breached:** length 520 > 500
**Restructure:** required — a split of the per-user resolution path from the host PTY plan/launch helpers, a `/code-restructuring` job of its own
**Status:** Open — pushed past budget 2026-12-19 (434 → 520, still over); split deferred by the operator, 2026-12-19 (PR #1253 wrap); unclaimed

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-19 | 434 → 520 | #1253: `HostCodingAgents::resolve_for_user` (+86) resolving daemon deps on the daemon host and the agent binary in `os_user`'s environment via `OsUserShell`. First detection, at the gate; this PR pushed the file past the budget |
| 2026-12-26 | 518 | **better** by 4 (522 → 518): `#flat-deps` 15/15 (#1385) passes the `Fs` port here and moves a block into a child module. Still over budget |
| 2026-12-30 | 516 → 518 | **worse** by 2: `#flat-t4` 55 (#1618) calls `coding_agent_spec_of` in place of `CodingAgentSpec::of`, which rustfmt wraps. Not split: a call-form change, no concern moved in |

## What the tool found

The `/pr-wrap` 3.5 gate counts non-test production lines over the PR range (`git diff --name-only -M <merge-base>..HEAD`, lines before the first `#[cfg(test)]`). The file was at 434 production lines before this PR.

## What would close it

A deliberate split of the per-user resolution path (`resolve_for_user` and its helpers) from the host PTY plan/launch helpers, keeping both halves at or below 500 production lines. Deferred by operator decision (2026-12-19, PR #1253 wrap): no split lands inside the `#supervised-rpi5` stack tip.

## Verified by hand

2026-12-19 — measured directly at the gate (`awk '/^[[:space:]]*#\[cfg\(.*test[),]/ {exit} {n++} END {print n+0}'`), 520 production lines of 522 total. Not re-derived by an analyzer.
