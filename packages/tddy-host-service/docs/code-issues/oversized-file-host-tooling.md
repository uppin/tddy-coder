# oversized-file: host_tooling

**Location:** `packages/tddy-host-service/src/host_tooling.rs`
**Category:** oversized-file
**Detected:** 2026-12-19 by `/pr-wrap` 3.5 file-length gate
**Metrics:** 542 → 544 production lines (+2 by `#supervised-rpi5` 2/5, PR #1250:
the `subprocess::{exit_status_from_code, probe_output_from_user_run,
ProbeOutput}` re-export)
**Restructure:** required — a split of the probe/runnable surface from the
eligibility/routing helpers, a `/code-restructuring` job of its own
**Status:** Open

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-19 | 542 → 544 | first detection, at the gate; #1250 grew it by 2 lines |
| 2026-12-26 | 542 | **better** by 2 (544 → 542): `#flat-deps` 12/15 (#1382), the three program lookups share one closure over the `Fs` port. Still over budget |
| 2026-12-26 | 545 | **worse** by 3 (542 → 545): `#flat-deps` 13/15 (#1383), signature growth: the `Fs` port is passed on to the crates that now take it. Split deferred: under the 5-line bound this streak restores |
| 2026-12-28 | 545 → 547 | #1456 (`#flat-api` 1/9): touched by it and grown by 2 — rustfmt reflow of the mechanical `tddy_service::` → `tddy_service_interface::` rename, no content added. Not split: a no-behaviour-change refactor node may not restructure its callers, and dependent #1478 shares files of this streak. Still over budget, stays open |
| 2026-12-28 | 547 | **unchanged** by #1481 (`#flat-ports` 10/16): the tooling probes reach the run machinery through `tddy_spawn::spawn_as_user` instead of the kernel (use-path and doc-comment lines only). Still over budget, stays open |
| 2026-12-28 | 547 | **unchanged** by #1488 (`#flat-ports` 16/16): the routing vocabulary and the daemon ids now come from the kernel `:api` (use-path and doc-comment lines only). Still over budget, stays open |
| 2026-12-30 | 547 → 541 | **better** by 6 in #1599 (`#flat-t4` 29): the probe takes the `UserProcesses` port in its constructor. Still over budget |

## What the tool found

The `/pr-wrap` 3.5 gate counts non-test production lines over the PR range (`git
diff --name-status -M <merge-base>..HEAD`, lines before the first `#[cfg(test)]`).
The file was already at 542 lines before this PR.

## What would close it

A deliberate split of this module. Deferred: the growth is a 2-line re-export
of this PR's own helpers, and dependent `#supervised-rpi5` nodes share the file,
so a split here cascades through their diffs. Defer to a follow-up branch after
the stack lands — pending operator consent (see
`docs/dev/todo/2026-12-19-host-tooling-split.md`).

## Verified by hand

2026-12-19 — measured directly at the gate (command above). Not re-derived by an
analyzer.
