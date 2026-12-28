# oversized-file: spawn.rs

**Location:** `packages/tddy-sandbox-app/src/spawn.rs`
**Category:** oversized-file
**Detected:** 2026-10-22 by `/pr-wrap` step 3.5 file-length gate on PR #670 (`#provider-route` 9/9)
**Metrics:** **668 production lines** (2026-11-07, after #832) (counted to the first `#[cfg(test)]`) · budget 500
**Thresholds breached:** length 823 > 500
**Restructure:** required — not designed, `/code-restructuring` territory
**Status:** Open — **unclaimed**

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-10-22 | 823 | first record; 788 at PR #670's merge-base (`655970c72`), already over budget. +35 in #670: `AgentKind::{OpenCode, Muse}`, their parsing, and `unstarted_agent_kind` (the refusal for both, see `docs/dev/todo/2026-10-22-sandbox-app-cannot-start-opencode-or-muse.md`). |
| 2026-11-03 | 663 | **better** by 160 in PR #799 (`#agent-tools` 10/12): `AgentKind` and the per-agent home seeding are gone, and the jail is launched from the spec (`agent_exec_plan_for_jail`, `lower_tool_jail`). Rendering lives in the new `agent_spec.rs` (289 lines). Still 163 over |
| 2026-11-07 | 668 | **better** by 2 over the 670 at #832's merge-base (`#agent-tools` 24/28): the runner argv no longer carries `--model`. Still 168 over. Not split: this PR did not grow it |
| 2026-12-25 | 684 | **worse** by 2 (682 → 684): `#flat-deps` 2/15 (#1372) threads `git: &GitProgram` through it (signature growth); split deferred, see the PR |
| 2026-12-26 | 690 | **worse** by 6 (684 → 690): `#flat-deps` 1/15 (#1371) passes the filesystem port at its sandbox calls. Split deferred, see the PR |
| 2026-12-26 | 693 | **worse** by 3 (690 → 693): `#flat-deps` 14/15 (#1384), signature growth from passing the `Fs` port. Split deferred: under the 5-line bound this streak restores |
| 2026-12-28 | 693 | **unchanged** (693 → 693) in #1473 (`#flat-ports` 3/16): only the sandbox socket-path call's name changed (`short_ipc_socket_path_on`). Not split: this PR did not grow it |

## What the tool found

The awk count to the first `#[cfg(test)]`, the one `/pr-wrap` step 3.5 uses. Complexity, nesting and
CRAP were not measured (no `analyze coverage` run: the disk on the measuring host was too tight for an
instrumented build).

## Why it matters here

The file was over budget before #670 and is a little further over now. Every PR that adds a few lines
here looks fine in review, which is how a file gets this size.

## What would close it

The agent-kind surface (`AgentKind`, its parsing, the refusal) is a self-contained seam of about 45 lines; the larger seam is `spawn_claude_sandbox` (~300 lines) against the env and replacement builders above it. Plan both with `restructure check --deep`.

## Verified by hand

2026-10-22 — Confirmed both counts with the gate's awk, and read #670's diff of the file. Not
decomposed in #670: the orchestrator scoped that PR's decomposition to files it pushed past 500.
