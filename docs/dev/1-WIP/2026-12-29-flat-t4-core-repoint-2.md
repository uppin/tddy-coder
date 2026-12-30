# flat-t4 CORE2: repoint twelve callers off the tddy-core facade (#flat-t4 25)

**Type**: Refactor
**Complexity**: 3/5
**Snapshot mode:** full

## Responsibility

- Twelve callers that use only what `tddy-core` re-exports (no core-owned module) name the owning crate's api/library/contract directly, as #1539 did for nine callers. No `tddy-core` api is created; the facade is not widened.

## Rows cut

**As implemented:** P50, P112, P155, P189, P198, P206, P230. P4, P59, P220, P242 and P385 stand — see `## Decisions`. Planned:

P4 `tddy-acp` -> `tddy-core`, P50 `tddy-bsp` -> `tddy-core`, P59 `tddy-cli-sessions` -> `tddy-core`, P112 `tddy-daemon-livekit` -> `tddy-core`, P155 `tddy-daemon-sandbox` -> `tddy-core`, P189 `tddy-host-service` -> `tddy-core`, P198 `tddy-index-daemon` -> `tddy-core`, P206 `tddy-lsp-executor` -> `tddy-core`, P220 `tddy-projects` -> `tddy-core`, P230 `tddy-sandbox-runner` -> `tddy-core`, P242 `tddy-service` -> `tddy-core`, P385 `tddy-tui` -> `tddy-core`.

## Boundaries

- Classes: callers are deep modules (and wiring where noted in their own docs); owners are interfaces/libraries/contracts. New edges: caller -> the owner's `:api`/library only.
- This change **adds no edge from a deep module to the implementation of another** and **adds no allowlist row**. No caller gains a `tddy_core::` path.
- Out of scope: callers that use core-owned modules (`changeset`, `error`, `output`, `ssh_exec`, `testing`) — they need those modules housed first (follow-up CORE3, recorded in `docs/dev/todo/` by this node's wrap). `tddy-core` itself is not deleted here.

- Size: Callers measured per crate at implementation; `tddy-core` itself unchanged in size. Treatment: none.

## Prerequisites

- [2026-12-25 — flat-dependencies split order](../todo/2026-12-25-flat-dependencies-split-order.md) — considered: targets over 10,000 lines state treatment `none` in `## Boundaries`; their splits are separate planned work, not absorbed here. No entry is claimed or deleted by this node.


## Placement

**Streak:** `#flat-t4` — node 25 of the tranche planned 2026-12-29 (nodes 15-25)
**Unit:** standalone
**Base:** `master`
**Branch:** `feature/flat-t4/core-repoint-2`
**Snapshot mode:** full — the implementer worktree builds Rust normally
**Why standalone:** depends on no node of this tranche, and no node of this tranche depends on it (placement rule 2). Sequencing facts on already-open PRs outside the tranche are in `## Dependencies`; they order `/green`, they do not stack this branch.

## Dependencies

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| #1539 (merged) | the repoint pattern and the `spawn-env`/api homes for facade items | applies the same pattern to twelve more callers | house core-owned modules |

## Draft PR contract

Pass 1 (this document, commit 1) publishes the plan. Pass 2 (commit 2, stacked on this branch) deletes the allowlist row files named in `## Rows cut`, so `//tools/flat-dependencies:guard_test` fails on exactly those edges until `/green` cuts them. The contract an executor compiles against is the guard failure plus the signatures named in `## Plan` — no stub code is published, and this PR must never merge before `/green` implements it. Labelled `ready-for-impl` when both commits are pushed.

## Green wave

**Wave:** 1 of 1 in this tranche
**Greenable independently:** yes — every test mounts this node's own crates or injects a double for the new port; no test needs another tranche node's behaviour
**Concurrent with:** every other node of nodes 15-25 (each touches a different target api; shared manifest lines are neighbouring-line conflicts resolved by whoever lands second)
**Blocks:** nothing in this tranche

## Plan

1. Per caller, list every `tddy_core::` path (`src` + `tests`) and map it to its owner (agent-backend, agent-skills, changeset, log, presenter, session-actions, session-worktree, toolcall, workflow-engine/workflow) using `packages/tddy-core/src/lib.rs` re-exports as the key.
2. Repoint caller by caller: imports, BUILD deps (`:api`/library targets), Cargo stand-in lines per house rule.
3. Any item whose owner has no api/library home yet: name it in this PR's Decisions and leave that caller's row for CORE3 — do not widen the facade or invent a home inline.
4. Delete the row files (pass 2). Guard, scoped builds, the twelve crates' tests.

## Decisions

Taken at `/green` (implementing agent), against master `2f8b2adcd`.

- **Cut seven rows: P50, P112, P155, P189, P198, P206, P230.** The plan's "these twelve touch no core-owned module" was not enough: an item can live in a deep module with no interface, and repointing to it only swaps one forbidden edge for another.
- **Restored five rows byte-identical** (alternatives: invent new `:api` crates or port redesigns inline, which the plan's step 3 rules out):
  - **P4** (`tddy-acp`), **P242** (`tddy-service`), **P385** (`tddy-tui`): they name `PresenterEvent`, `ActivityEntry`, `AppMode`, `PresenterState`, `UserIntent`, `ViewConnection` and the like. They live in `tddy-presenter`, a deep module with no `:api`.
  - **P59** (`tddy-cli-sessions`): `WorkflowController` and `WorkflowRecipe` (`tddy-workflow-engine`, no `:api`), `ToolcallRpcService`, `stdio_framing` and `StubBackend` (implementations).
  - **P220** (`tddy-projects`): `detect_default_remote_name`, `resolve_default_integration_base_ref_with_remote` and `validate_chain_pr_integration_base_ref` are `tddy-git`'s. Cutting needs a new `GitPlumbing` method, the rule moved into the api, and a port threaded through the `effective_*` functions' callers in five crates: a port change of its own, not a repoint.
- **HEAD reading is a new library, `tddy-session-worktree/head`** (P112, P155), re-exported at `tddy_session_worktree::git_head`. Alternative: inject `HeadReader`, which adds a parameter to `dial_and_bridge`'s already over-long list and threads it through `tddy-agent-launch`. It is a pure reading rule over the `Fs` port.
- **The relay's port traits and wire values moved into `tddy-toolcall/api`** (P189, P206): `LspExecutor`, `RestructureExecutor` with their registries, `ConversationSpawnHandler`, `GithubCredentialHandler`, the host-service method names and the conversation wire formats. `tddy-toolcall` re-exports them at their old paths.
- **P50 takes two injections.** `BspServiceDeps` gains `actions: Arc<dyn ActionSummaryLister>`; `build_cli` takes a `ToolcallRelay` port that `tddy-tools-cli` implements. `DaemonBspService::new` and `build_bsp_service_entry` take a `DaemonBspDeps` struct (an eighth parameter would have exceeded the lint).
- **P230 injects the stderr redirect** (`install_stderr_redirect`, installed by `tddy-sandbox-runner/whole`). `tddy-log` is deep and the redirect is a raw syscall, so it is no library's. A missing installation is an error when `--stdio` would redirect.

Earlier, at planning:

- Split from the remaining core callers by surface, not alphabet: these twelve touch no core-owned module (verified by grep in the discovery companion), so the node is purely mechanical. The rest wait for CORE3, which first houses `changeset`/`error`/`output`/`ssh_exec`/`testing`.

- Draft PRs for this tranche are labelled `ready-for-impl` so an executor session can pick a node up with `/green` (which rebases onto its base and checks `## Dependencies` first).
- One borderline call, recorded for the orchestrator to overrule: the tranche stays standalone-per-node (the pattern nodes 1-14 landed with) rather than registering a `gh stack`, because no node consumes another tranche node's surface.

## TODO

- [x] Record initial discovery (companion file)
- [x] Create changeset (this file)
- [x] Pass 2: delete the row files in `## Rows cut` (stacked contract commit)
- [x] `/green`: implement per `## Plan`, guard green, scoped builds + tests quoted in the PR
- [ ] `/validate-changes`, then `/pr-wrap` (wrap docs, correct the title, ready the PR)
