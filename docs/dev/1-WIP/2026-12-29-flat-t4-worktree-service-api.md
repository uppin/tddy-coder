# flat-t4 WS1: a worktree-service api for its remaining callers (#flat-t4 23)

**Type**: Refactor
**Complexity**: 4/5
**Snapshot mode:** full

## Responsibility

- New `packages/tddy-worktree-service/api`: the stream/value vocabulary callers share (`MpscResultStream`, session-target and branch-owner values, worktree-file validation values) plus ports for the operations that do I/O (measurement snapshots, remote-git pack execution, home-worktree creation, target listing). The implementation stays in `tddy-worktree-service` and re-exports the api.
- Every remaining caller repoints to the api; operations arrive by injection from the wiring (`tddy-daemon`, hosts). WT1 (P256) is folded into this node (see Decisions).

## Rows cut

P37 `tddy-agent-launch` -> `tddy-worktree-service`, P120 `tddy-daemon-livekit` -> `tddy-worktree-service`, P153 `tddy-daemon-rpc` -> `tddy-worktree-service`, P187 `tddy-host-roster` -> `tddy-worktree-service`, P195 `tddy-host-service` -> `tddy-worktree-service`, P256 `tddy-session-activity` -> `tddy-worktree-service`, P271 `tddy-session-agents` -> `tddy-worktree-service`, P278 `tddy-session-files` -> `tddy-worktree-service`, P316 `tddy-session-lifecycle` -> `tddy-worktree-service`, P335 `tddy-session-split` -> `tddy-worktree-service`, P370 `tddy-tool-engine` -> `tddy-worktree-service`.

## Boundaries

- Classes: `tddy-worktree-service` and all callers are deep modules; injectors are wiring. New edges: callers -> `//packages/tddy-worktree-service/api` only.
- This change **adds no edge from a deep module to the implementation of another** and **adds no allowlist row**.
- Out of scope: P406 (cut by #1541), P405 (`tddy-worktree-service` -> `tddy-github-inbox`, #1572's row — the reverse direction).

- Size: `tddy-worktree-service` 6,180 production lines before; api new (~300). Treatment: none.

## Prerequisites

- [2026-12-25 — flat-dependencies split order](../todo/2026-12-25-flat-dependencies-split-order.md) — considered: targets over 10,000 lines state treatment `none` in `## Boundaries`; their splits are separate planned work, not absorbed here. No entry is claimed or deleted by this node.


## Placement

**Streak:** `#flat-t4` — node 23 of the tranche planned 2026-12-29 (nodes 15-25)
**Unit:** standalone
**Base:** `master`
**Branch:** `feature/flat-t4/worktree-service-api`
**Snapshot mode:** full — the implementer worktree builds Rust normally
**Why standalone:** depends on no node of this tranche, and no node of this tranche depends on it (placement rule 2). Sequencing facts on already-open PRs outside the tranche are in `## Dependencies`; they order `/green`, they do not stack this branch.

## Dependencies

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| #1541 (merged) | `tddy-projects/api` `ProjectStore` port pattern | mirrors the api layout (`tddy_rust_api`, re-export) | cut projects rows |
| #1572 (open) | `tddy-worktree-service/whole/wiring-tests` exists | reuses it for real-git suites | create a second wiring-tests part |
Sequencing fact: no behaviour need on an open node; if #1572 is still open at implementation, create the wiring-tests part here and let #1572 rebase onto it.

## Draft PR contract

Pass 1 (this document, commit 1) publishes the plan. Pass 2 (commit 2, stacked on this branch) deletes the allowlist row files named in `## Rows cut`, so `//tools/flat-dependencies:guard_test` fails on exactly those edges until `/green` cuts them. The contract an executor compiles against is the guard failure plus the signatures named in `## Plan` — no stub code is published, and this PR must never merge before `/green` implements it. Labelled `ready-for-impl` when both commits are pushed.

## Green wave

**Wave:** 1 of 1 in this tranche
**Greenable independently:** yes — every test mounts this node's own crates or injects a double for the new port; no test needs another tranche node's behaviour
**Concurrent with:** every other node of nodes 15-25 (each touches a different target api; shared manifest lines are neighbouring-line conflicts resolved by whoever lands second)
**Blocks:** nothing in this tranche

## Plan

1. Inventory per caller (discovery companion): agent-launch (home worktrees, claims, removal marker), daemon-livekit/daemon-rpc (measurement, session targets, git key gate), host-roster/host-service, session-activity (remote-git pack, branch owner — the WT1/P256 surface), session-agents/session-split/tool-engine (stream, targets), session-files (listed files, path validation), session-lifecycle (loss/sync).
2. Sort each item: pure value/rule -> api values; I/O operation -> api port. `validate_rel_path_shape` and the stream vocabulary are values/pure; measurement and pack execution are ports.
3. Create the api; implement the ports in worktree-service; re-export from its `lib.rs`.
4. Repoint callers group by group (values first, then port call sites); swap BUILD deps; thread injection from wiring.
5. Suites needing real git/worktrees move to `tddy-worktree-service/whole/wiring-tests` (or the caller's own wiring-tests where the suite is really about the caller).
6. Delete the row files (pass 2). Guard, scoped builds, worktree-service + caller tests.

## Decisions

- WT1 folds into WS1: P256 is one caller edge into the same new api, and #1570 already routes its `branch_owner_unit.rs` move through whoever cuts P256. A separate one-row node would create the api twice.
- Ports in the owner's api (not per-caller apis): one worktree vocabulary for the repo.

- Draft PRs for this tranche are labelled `ready-for-impl` so an executor session can pick a node up with `/green` (which rebases onto its base and checks `## Dependencies` first).
- One borderline call, recorded for the orchestrator to overrule: the tranche stays standalone-per-node (the pattern nodes 1-14 landed with) rather than registering a `gh stack`, because no node consumes another tranche node's surface.

### Decisions taken in `/green`

- **This node cuts four rows: P187, P195, P271 and P335.** The other seven row files are restored byte-identical, because each needs a much larger cascade than planned. Alternatives: cut all eleven in one PR (388 references in 12 crates); the decision keeps the finished cuts landable. Measured references per caller at implementation time:
  - P37 `tddy-agent-launch` (30): home-worktree creation, primary-checkout claims, removal marker, cut base, pull-request port and target removal are separate I/O operations, each needing its own port.
  - P120 `tddy-daemon-livekit` (6): few references, but they are the git process runners (`git_output`, `git_stdout`, `git_stdout_with`, `snapshot_worktree_within`), called from deep inside the session-room measurement, WIP-ref and diff paths and re-exported publicly; a port has to be threaded through all of them.
  - P153 `tddy-daemon-rpc` (116): git operations, session-target resolution, base freshness, sync state and the size calculator.
  - P256 `tddy-session-activity` (15): pack execution, the removal marker and git-aware worktree removal sit under session deletion and listing, which many crates call.
  - P278 `tddy-session-files` (11): a listing port means a parameter-struct rewrite of the public context-file and host-document readers (already at seven or more parameters) and of their callers.
  - P316 `tddy-session-lifecycle` (42) and P370 `tddy-tool-engine` (69): loss/sync reads, the size calculator, session targets and git operations.
- New api: `branch_intent`, `filesystem_space` (values, the `df` parser, `FilesystemSpaceProbe`), `session_worktree_removal` (`SessionWorktreeRemoval`), `stream::MpscResultStream`.
- `GetHostDisk` on a host service with no probe wired is `FAILED_PRECONDITION`; `tddy-daemon` wires `DfFilesystemSpaceProbe`.
- `tddy-session-split` takes `SessionWorktreeRemoval` by injection (`SplitSessions::worktree_removal`, `AsUserDeletion`). `tddy-session-lifecycle` and `tddy-agent-launch` name `ShellSessionWorktreeRemoval` over their still-allowlisted edges (P316, P37); whoever cuts those moves the choice to `tddy-daemon`.

## TODO

- [x] Record initial discovery (companion file)
- [x] Create changeset (this file)
- [x] Pass 2: delete the row files in `## Rows cut` (stacked contract commit)
- [ ] `/green`: implement per `## Plan`, guard green, scoped builds + tests quoted in the PR
- [ ] `/validate-changes`, then `/pr-wrap` (wrap docs, correct the title, ready the PR)
