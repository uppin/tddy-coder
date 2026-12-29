# flat-t4 CI1c: its remaining callers behind its api (#flat-t4 20)

**Type**: Refactor
**Complexity**: 3/5
**Snapshot mode:** full

## Responsibility

- The remaining callers of `tddy-code-restructuring` take coverage/reports/duplicate/complexity (and the test-only surface) through the `CodeAnalysis` port #1545 put in `tddy_code_analysis_api`. `WarmCodeAnalysis` stays the injected implementation.

## Rows cut

P197 `tddy-index-daemon` -> `tddy-code-restructuring`, P410 `tddy-zed-extensions` -> `tddy-code-restructuring`, P372 `tddy-tools` -> `tddy-code-restructuring`, T21 `tddy-lsp-executor` -> `tddy-code-restructuring` (test-only).

## Boundaries

- Classes: the four crates are deep modules; injectors are wiring. New edges: -> the code-analysis api only.
- This change **adds no edge from a deep module to the implementation of another** and **adds no allowlist row**.
- Out of scope: P125 (`tddy-daemon-rpc` -> `tddy-code-restructuring`) and restructuring's internal split for size.

- Size: `tddy-code-restructuring` 41,588 production lines (over before; unchanged by this change). Treatment: none.

## Prerequisites

- [2026-12-25 — flat-dependencies split order](../todo/2026-12-25-flat-dependencies-split-order.md) — considered: targets over 10,000 lines state treatment `none` in `## Boundaries`; their splits are separate planned work, not absorbed here. No entry is claimed or deleted by this node.


## Placement

**Streak:** `#flat-t4` — node 20 of the tranche planned 2026-12-29 (nodes 15-25)
**Unit:** standalone
**Base:** `master`
**Branch:** `feature/flat-t4/code-restructuring-callers`
**Snapshot mode:** full — the implementer worktree builds Rust normally
**Why standalone:** depends on no node of this tranche, and no node of this tranche depends on it (placement rule 2). Sequencing facts on already-open PRs outside the tranche are in `## Dependencies`; they order `/green`, they do not stack this branch.

## Dependencies

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| #1545 (merged) | `tddy_code_analysis_api::CodeAnalysis`, `WarmCodeAnalysis` injected by `tddy-index-daemon/whole` | calls the port from zed-extensions, tools and the executor's tests | change the port's existing methods |

## Draft PR contract

Pass 1 (this document, commit 1) publishes the plan. Pass 2 (commit 2, stacked on this branch) deletes the allowlist row files named in `## Rows cut`, so `//tools/flat-dependencies:guard_test` fails on exactly those edges until `/green` cuts them. The contract an executor compiles against is the guard failure plus the signatures named in `## Plan` — no stub code is published, and this PR must never merge before `/green` implements it. Labelled `ready-for-impl` when both commits are pushed.

## Green wave

**Wave:** 1 of 1 in this tranche
**Greenable independently:** yes — every test mounts this node's own crates or injects a double for the new port; no test needs another tranche node's behaviour
**Concurrent with:** every other node of nodes 15-25 (each touches a different target api; shared manifest lines are neighbouring-line conflicts resolved by whoever lands second)
**Blocks:** nothing in this tranche

## Plan

1. Inventory `tddy_code_restructuring::` uses in the three production callers + the executor's tests; map each to a `CodeAnalysis` method (name any missing method and the call it replaces).
2. Repoint the callers; swap BUILD deps to the api.
3. Inject at the wiring sites (`tddy-index-daemon/whole` already does; add zed/tools hosts).
4. Test-only edge: repoint the executor suite to the api or move it beside the implementation it exercises.
5. Delete the row files (pass 2). Guard, scoped builds, callers' tests.

## Decisions

- CI1b and CI1c stay separate nodes: different owner apis, no shared files except `tddy-index-daemon`'s manifests (neighbouring lines; land in either order and keep both sides).

- Draft PRs for this tranche are labelled `ready-for-impl` so an executor session can pick a node up with `/green` (which rebases onto its base and checks `## Dependencies` first).
- One borderline call, recorded for the orchestrator to overrule: the tranche stays standalone-per-node (the pattern nodes 1-14 landed with) rather than registering a `gh stack`, because no node consumes another tranche node's surface.

## TODO

- [x] Record initial discovery (companion file)
- [x] Create changeset (this file)
- [x] Pass 2: delete the row files in `## Rows cut` (stacked contract commit)
- [ ] `/green`: implement per `## Plan`, guard green, scoped builds + tests quoted in the PR
- [ ] `/validate-changes`, then `/pr-wrap` (wrap docs, correct the title, ready the PR)
