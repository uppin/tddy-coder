# oversized-file: test_util (held agents)

**Location:** `packages/tddy-session-lifecycle/src/test_util.rs`
**Category:** oversized-file
**Detected:** 2026-12-11 by `/pr-wrap` 3.5 file-length gate
**Metrics:** 531 → 544 production lines (+13 by `#hard-stop` 1/5, PR #1189: the
termination-task test helpers)
**Restructure:** required — a split of the held-agent stubs (`held_agents.rs` already
exists beside it; move the remaining builders there or into per-suite helpers)
**Status:** Open

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-11 | 531 → 544 | first detection, at the gate; #1189's `held_agents` stub wiring grew it by 13 lines |
| 2026-12-20 | 544 → 554 | **worse** by 10 in #1275 (`#start-tab` 3/8): the test host's `dismiss_session_start` forwarding stub. Still open; the split below is unchanged |
| 2026-12-26 | 559 | unchanged (559 → 559): `#flat-deps` 12/15 (#1382) passed the `Fs` port through a call here and did not grow the file |
| 2026-12-26 | 560 | **worse** by 1 (559 → 560): `#flat-deps` 13/15 (#1383), signature growth: the `Fs` port is passed on to the crates that now take it. Split deferred: under the 5-line bound this streak restores |
| 2026-12-26 | 560 | unchanged (560 → 560): `#flat-deps` 14/15 (#1384) passed the `Fs` port through a call here and did not grow the file |
| 2026-12-26 | 561 | **worse** by 1 (560 → 561): `#flat-deps` 15/15 (#1385), signature growth from passing the `Fs` port. Split deferred: under the 5-line bound this streak restores |
| 2026-12-28 | 561 | unchanged (561 → 561): `#flat-api` 5/9 (#1460) rewrote import paths only (`tddy_actions::testing` → `tddy_actions_testing`); still open |
| 2026-12-30 | 621 → 625 | **worse** by 4 in #1605 (`#flat-t4` 37): the test hosts install a manifest source and it is declared here; the source itself is in `test_util/no_known_recipes.rs`. Split deferred: [the todo entry](../../../../docs/dev/todo/2026-12-30-recipe-port-injection-grew-oversized-files.md) |
| 2026-12-31 | 638 → 648 | **worse** by 10 in #1635 (`#flat-t4` 23b): `TestDaemon::with_host_worktrees`. Split not done: the node adds only injection |
| 2026-12-31 | 648 → 651 | **worse** by 3 in #1656 (`#flat-t4` 53): `NoCachedLaunchScripts` and its install on the test host. Split not done: the node adds only injection |
| 2027-01-02 | 689 → 685 | **better** by 4 (`#flat-t4` 39b): the test hosts take one `HostAssembly`. Still over budget |

## What the tool found

The `/pr-wrap` 3.5 gate counts non-test production lines over the PR range (`git diff
--name-status -M <merge-base>..HEAD`, lines before the first `#[cfg(test)]`). The file was
already at 531 lines before this PR.

## Why it matters here

Test helpers accrete the same way production code does: each new suite's stub lands as
another builder, and the shared file keeps absorbing them.

## What would close it

Move the remaining builders into `held_agents.rs` or the suites that use them, leaving
`test_util.rs` as the thin re-export. Deferred here: nodes further up the `#hard-stop`
stack touch this file, so splitting it now would cascade conflicts through their diffs.
Defer to a follow-up branch after the stack lands.

## Verified by hand

2026-12-11 — measured directly at the gate (command above). Not re-derived by an
analyzer.
