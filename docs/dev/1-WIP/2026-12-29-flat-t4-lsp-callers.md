# flat-t4 CI1b: code-restructuring, index-daemon and zed-extensions behind the lsp api (#flat-t4 19)

**Type**: Refactor
**Complexity**: 3/5
**Snapshot mode:** full

## Responsibility

- The three remaining direct callers of the `tddy-lsp` implementation take the registry through the `LspServers`/`LspQueries` ports #1545 put in the `tddy_lsp_api` crate (`tddy-lsp/api`). Wiring (`tddy-daemon`, `tddy-index-daemon/whole`, zed-extensions' host) builds the `LspRegistry` and injects it.

## Rows cut

P67 `tddy-code-restructuring` -> `tddy-lsp`, P199 `tddy-index-daemon` -> `tddy-lsp`, P411 `tddy-zed-extensions` -> `tddy-lsp`.

## Boundaries

- Classes: all four crates are deep modules; injectors are wiring. New edges: -> `//packages/tddy-lsp/api` only.
- This change **adds no edge from a deep module to the implementation of another** and **adds no allowlist row**.
- Out of scope: P208 (cut by #1545), T11 (`tddy-daemon-rpc` test-only -> `tddy-lsp`).

- Size: `tddy-code-restructuring` 41,588 production lines (over the limit before this change; its split is separate planned work — this change moves no production code into it). Treatment: none.

## Prerequisites

- [2026-12-25 — flat-dependencies split order](../todo/2026-12-25-flat-dependencies-split-order.md) — considered: targets over 10,000 lines state treatment `none` in `## Boundaries`; their splits are separate planned work, not absorbed here. No entry is claimed or deleted by this node.


## Placement

**Streak:** `#flat-t4` — node 19 of the tranche planned 2026-12-29 (nodes 15-25)
**Unit:** standalone
**Base:** `master`
**Branch:** `feature/flat-t4/lsp-callers`
**Snapshot mode:** full — the implementer worktree builds Rust normally
**Why standalone:** depends on no node of this tranche, and no node of this tranche depends on it (placement rule 2). Sequencing facts on already-open PRs outside the tranche are in `## Dependencies`; they order `/green`, they do not stack this branch.

## Dependencies

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| #1545 (merged) | `tddy_lsp_api` with `LspServers`/`LspQueries`; `LspRegistry` injected by wiring | calls the same ports from three more callers | widen the ports without naming the replaced method |

## Draft PR contract

Pass 1 (this document, commit 1) publishes the plan. Pass 2 (commit 2, stacked on this branch) deletes the allowlist row files named in `## Rows cut`, so `//tools/flat-dependencies:guard_test` fails on exactly those edges until `/green` cuts them. The contract an executor compiles against is the guard failure plus the signatures named in `## Plan` — no stub code is published, and this PR must never merge before `/green` implements it. Labelled `ready-for-impl` when both commits are pushed.

## Green wave

**Wave:** 1 of 1 in this tranche
**Greenable independently:** yes — every test mounts this node's own crates or injects a double for the new port; no test needs another tranche node's behaviour
**Concurrent with:** every other node of nodes 15-25 (each touches a different target api; shared manifest lines are neighbouring-line conflicts resolved by whoever lands second)
**Blocks:** nothing in this tranche

## Plan

1. Inventory `tddy_lsp::` uses in `tddy-code-restructuring`, `tddy-index-daemon`, `tddy-zed-extensions` (`src` + `tests`); for each, name the port method it maps to (extend the port only where a production caller needs a method it lacks).
2. Repoint the three crates to `tddy_lsp_api`; swap BUILD deps to `//packages/tddy-lsp/api`.
3. Inject `LspRegistry` at the three wiring sites.
4. Suites needing the real registry move to the callers' `whole/wiring-tests` (index-daemon already has one from #1545).
5. Delete the row files (pass 2). Guard, scoped builds, the three crates' tests.

## Decisions

- One node for all three callers: they share one port surface, so splitting would serialize the same api edits.

- Draft PRs for this tranche are labelled `ready-for-impl` so an executor session can pick a node up with `/green` (which rebases onto its base and checks `## Dependencies` first).
- One borderline call, recorded for the orchestrator to overrule: the tranche stays standalone-per-node (the pattern nodes 1-14 landed with) rather than registering a `gh stack`, because no node consumes another tranche node's surface.

## TODO

- [x] Record initial discovery (companion file)
- [x] Create changeset (this file)
- [ ] Pass 2: delete the row files in `## Rows cut` (stacked contract commit)
- [ ] `/green`: implement per `## Plan`, guard green, scoped builds + tests quoted in the PR
- [ ] `/validate-changes`, then `/pr-wrap` (wrap docs, correct the title, ready the PR)
