# 2026-12-19 — Split `tddy-host-roster/src/roster.rs` under the 500-line budget

**Category:** Technical debt
**Source:** `2026-12-19-install-answers-recorded-hashes` (#1256)

`packages/tddy-host-roster/src/roster.rs` is 519 production lines (budget 500), recorded as
`packages/tddy-host-roster/docs/code-issues/oversized-file-roster.md`. #1256 grew it by one line (the
install answer re-reads the recorded set) and did not split it.

**Why deferred:** #1256 is a one-line bug fix; the operator's brief for it defers splits of files over
500 lines to a record plus this entry, so the fix stays reviewable. The split is a mechanical
restructure (`/code-restructuring`) that deserves its own `Type: Refactor` PR.

**What would close it:** the code issue's own `## What would close it` — move the worktree scope (key
normalisation and set storage) beside the host scope it extends, leaving only the roster dispatch in
`roster.rs`; then delete both records.
