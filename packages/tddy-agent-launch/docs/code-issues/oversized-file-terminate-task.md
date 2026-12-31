# oversized-file: terminate_task

**Location:** `packages/tddy-agent-launch/src/terminate_task.rs`
**Category:** oversized-file
**Detected:** 2026-12-11 by `/pr-wrap` 3.5 file-length gate
**Metrics:** 387 → 592 production lines (+205 by `#hard-stop` 2/5, PR #1192: the
capture step in `TerminateAgent::run` — grace-expiry capture, cancel-abandons-capture,
per-tool outcome logging, `KilledAfterGrace.capture`)
**Restructure:** required — the capture step (`CaptureStep` use, select-over-cancel,
outcome logging) out of the grace/SIGKILL core, a `/code-restructuring` job of its own
**Status:** Open — regressed 2026-12-19 (595 → 597, +2 by `#orch-git-ssh` 2/2, PR #1249: the token-file renewal cancel in `spawn_termination`); split deferred by the operator — unclaimed

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-11 | 387 → 592 | first detection, at #1192's wrap gate; the file crossed the 500-line budget in this PR |
| 2026-12-11 | 592 → 595 | re-measured at #1194's wrap gate; +3 is the `Shutdown` stop-cause this PR owns (variant + label + test entry), not capture growth; split still deferred for the reason below |
| 2026-12-19 | 595 → 597 | #1249 (`#orch-git-ssh` 2/2): `spawn_termination` ends the session's token-file renewal before the stop (+2: the call and its comment). Measured to the first `#[cfg(test)]` on `origin/master` (`876280622`) and HEAD. Not split: the operator deferred the split on 2026-12-19 (`docs/dev/todo/2026-12-19-agent-launch-oversized-files-grown-by-token-renewal.md`) |
| 2026-12-26 | 589 → 591 | a stop now waits for what it killed to be gone: the wait is a new child module, `terminate_task/exit.rs`; +2 here is its `mod` declaration. Measured to the first `#[cfg(test)]` |
| 2026-12-26 | 573 | **better** by 18 (591 → 573): `#flat-deps` 15/15 (#1385) passes the `Fs` port here and moves a block into a child module. Still over budget |
| 2026-12-30 | 571 → 574 | **worse** by 3: #1610 (`#flat-t4` 32), rustfmt reflow of the task-port imports. Not split: no concern moved in |
| 2026-12-30 | 574 → 576 | **worse** by 2 in #1615 (`#flat-t4` 40): the capture values and port moved to `tddy-process-capture/api`, and rustfmt wraps the longer import paths. Split deferred: under the 5-line bound |

## What the tool found

The `/pr-wrap` 3.5 gate counts non-test production lines over the PR range
(`git diff --name-status -M <merge-base>..HEAD`, lines before the first `#[cfg(test)]`).
The file was at 387 lines at `origin/feature/hard-stop/terminate-task`; the capture step
grew it by 205.

## Why it matters here

This file is n1's termination task with n2's capture spliced into its hottest path:
grace expiry, capture, cancel, SIGKILL and outcome logging now share one `run`.
Every later stop cause and every capture-tool change will pull reviews across both.

## What would close it

A deliberate split — the capture interlude out of the grace/SIGKILL core — as a
`/code-restructuring` job of its own. Deferred here: n1 owns this task and n3's own
`3895920af` touches this file, so splitting it now would cascade conflicts through the
stack. Defer to a follow-up branch after the stack lands.

## Verified by hand

2026-12-11 — measured directly at the gate (command above); the count is production
lines to the first `#[cfg(test)]`. Not re-derived by an analyzer.
