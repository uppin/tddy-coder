# flat-t4 GT1: take git through the GitPlumbing port, drop the git re-export (#flat-t4 17)

**Type**: Refactor
**Complexity**: 4/5
**Snapshot mode:** full

## Responsibility

- `tddy-session-worktree` stops depending on the `tddy-git` implementation and drops `pub use tddy_git::*` (`src/worktree.rs`). The ~20 git functions it calls join the `GitPlumbing` port that #1572 creates in `tddy-git/api`; `GitCli` implements the extended port and the wiring passes it in.
- The ~10 deep crates that consumed git through the re-export are repointed to `tddy-git/api` (or keep taking the values they need from session-worktree's own surface where that is the real owner).

## Rows cut

P341 `tddy-session-worktree` -> `tddy-git`.

## Boundaries

- Classes: `tddy-session-worktree` and `tddy-git` are deep modules; injectors are wiring. New edges: callers -> `//packages/tddy-git/api` only.
- This change **adds no edge from a deep module to the implementation of another** and **adds no allowlist row**.
- Out of scope: P324 (`tddy-session-split` -> `tddy-git`), P134/P16 (interim `GitCli` construction, on the CZ checklist).

- Size: `tddy-session-worktree` measured at implementation; under the limit. Treatment: none.

## Prerequisites

- [2026-12-25 — flat-dependencies split order](../todo/2026-12-25-flat-dependencies-split-order.md) — considered: targets over 10,000 lines state treatment `none` in `## Boundaries`; their splits are separate planned work, not absorbed here. No entry is claimed or deleted by this node.


## Placement

**Streak:** `#flat-t4` — node 17 of the tranche planned 2026-12-29 (nodes 15-25)
**Unit:** standalone
**Base:** `master`
**Branch:** `feature/flat-t4/session-worktree-git-port`
**Snapshot mode:** full — the implementer worktree builds Rust normally
**Why standalone:** depends on no node of this tranche, and no node of this tranche depends on it (placement rule 2). Sequencing facts on already-open PRs outside the tranche are in `## Dependencies`; they order `/green`, they do not stack this branch.

## Dependencies

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| #1572 GH1 (open) | `tddy-git/api` with `GitPlumbing`, implemented by `GitCli` | extends the port with the functions session-worktree calls | re-decide GH1's port shape |
Sequencing fact (behaviour need): implementation starts only after #1572 lands — the port must exist first. This node is standalone (based on `master`); it is not stacked on #1572's branch.

## Draft PR contract

Pass 1 (this document, commit 1) publishes the plan. Pass 2 (commit 2, stacked on this branch) deletes the allowlist row files named in `## Rows cut`, so `//tools/flat-dependencies:guard_test` fails on exactly those edges until `/green` cuts them. The contract an executor compiles against is the guard failure plus the signatures named in `## Plan` — no stub code is published, and this PR must never merge before `/green` implements it. Labelled `ready-for-impl` when both commits are pushed.

## Green wave

**Wave:** 1 of 1 in this tranche
**Greenable independently:** yes — every test mounts this node's own crates or injects a double for the new port; no test needs another tranche node's behaviour
**Concurrent with:** every other node of nodes 15-25 (each touches a different target api; shared manifest lines are neighbouring-line conflicts resolved by whoever lands second)
**Blocks:** nothing in this tranche

## Plan

1. List every `tddy_git::` call in `packages/tddy-session-worktree/src` (`worktree.rs` re-export, `base_sync.rs` `count_divergence`, `persisted_integration_base.rs`, `changeset` helpers) and every external `tddy_session_worktree::<git item>` use in the repo.
2. Extend `GitPlumbing` in `tddy-git/api` with those functions (grouped signatures, parameter structs where a signature would pass seven parameters); implement on `GitCli`.
3. Thread `&dyn GitPlumbing` (or the value the local pattern uses) into session-worktree's entry points from its callers' wiring.
4. Delete `pub use tddy_git::*`; repoint each former re-export consumer to `tddy-git/api` or to the session-worktree surface that owns the item.
5. Tests: session-worktree unit tests take a recording/fake plumbing; suites needing real git move to `whole/wiring-tests`.
6. Delete the row file (pass 2). Guard, scoped builds, `tddy-session-worktree` tests.

## Decisions

- Extending `GitPlumbing` beats a second port: one git port for the repo, per #1572's GT1 text.

- Draft PRs for this tranche are labelled `ready-for-impl` so an executor session can pick a node up with `/green` (which rebases onto its base and checks `## Dependencies` first).
- One borderline call, recorded for the orchestrator to overrule: the tranche stays standalone-per-node (the pattern nodes 1-14 landed with) rather than registering a `gh stack`, because no node consumes another tranche node's surface.

## TODO

- [x] Record initial discovery (companion file)
- [x] Create changeset (this file)
- [ ] Pass 2: delete the row files in `## Rows cut` (stacked contract commit)
- [ ] `/green`: implement per `## Plan`, guard green, scoped builds + tests quoted in the PR
- [ ] `/validate-changes`, then `/pr-wrap` (wrap docs, correct the title, ready the PR)
