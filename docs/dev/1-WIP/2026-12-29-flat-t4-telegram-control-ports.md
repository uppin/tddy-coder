# flat-t4 TC1: take session access through ports in its own api (#flat-t4 15)

**Type**: Refactor
**Complexity**: 3/5
**Snapshot mode:** full

## Responsibility

- `tddy-telegram-control` stops naming `tddy-session-lifecycle` and `tddy-session-activity` implementations. The session operations it uses (list/read sessions, enrich list entries, delete/close a session, resolve the acting identity, spawn the presenter observer) become ports in a new `packages/tddy-telegram-control/api`, injected by `tddy-daemon` wiring.
- `LastDeliveredPerSession` and the chat-side Telegram state stay in `tddy-telegram-control`; only the cross-crate calls move behind the ports.
- Suites that build a real `DaemonSessionHost` move to `packages/tddy-telegram-control/whole/wiring-tests`.

## Rows cut

P357 `tddy-telegram-control` -> `tddy-session-activity`, P358 `tddy-telegram-control` -> `tddy-session-lifecycle`, T40 `tddy-telegram-control` -> `tddy-agent-launch` (test-only).

## Boundaries

- Classes: `tddy-telegram-control`, `tddy-session-lifecycle`, `tddy-session-activity`, `tddy-agent-launch` are deep modules; `tddy-daemon` is wiring; the new `whole/wiring-tests` part is wiring (tests only). New edges: `tddy-telegram-control` -> `//packages/tddy-telegram-control/api` (its own interface) and `tddy-daemon` -> the implementations it already builds. No other new edge.
- This change **adds no edge from a deep module to the implementation of another** and **adds no allowlist row**. It adds no `tddy_core::` path.
- Out of scope: cutting `tddy-session-lifecycle`'s other callers; any new `tddy-session-lifecycle/api` (the ports live in the consumer's api, as named in #1570's TC1 follow-up).

- Size: `tddy-telegram-control` 6,614 production lines before; the api is new (~150 lines). `tddy-session-lifecycle` 19,697 (over the limit before this change; its split is its own planned work). Treatment: none.

## Prerequisites

- [2026-12-25 — flat-dependencies split order](../todo/2026-12-25-flat-dependencies-split-order.md) — considered: targets over 10,000 lines state treatment `none` in `## Boundaries`; their splits are separate planned work, not absorbed here. No entry is claimed or deleted by this node.


## Placement

**Streak:** `#flat-t4` — node 15 of the tranche planned 2026-12-29 (nodes 15-25)
**Unit:** standalone
**Base:** `master`
**Branch:** `feature/flat-t4/telegram-control-ports`
**Snapshot mode:** full — the implementer worktree builds Rust normally
**Why standalone:** depends on no node of this tranche, and no node of this tranche depends on it (placement rule 2). Sequencing facts on already-open PRs outside the tranche are in `## Dependencies`; they order `/green`, they do not stack this branch.

## Dependencies

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| #1570 SE1 (open) | `tddy-session-activity/api` ports (`SessionDeltaStores`, `CodebaseHostReports`) | names the api paths the ports mirror | cut P119/P254/T22/T44/T55 |
| #1546 LK1 (merged) | `tddy-session-catalog/api`, Telegram state moved into `tddy-telegram-control` | builds on the moved state | redo the catalog cut |
Sequencing fact: implementation starts after #1570 lands, so the session-activity api shape is final.

## Draft PR contract

Pass 1 (this document, commit 1) publishes the plan. Pass 2 (commit 2, stacked on this branch) deletes the allowlist row files named in `## Rows cut`, so `//tools/flat-dependencies:guard_test` fails on exactly those edges until `/green` cuts them. The contract an executor compiles against is the guard failure plus the signatures named in `## Plan` — no stub code is published, and this PR must never merge before `/green` implements it. Labelled `ready-for-impl` when both commits are pushed.

## Green wave

**Wave:** 1 of 1 in this tranche
**Greenable independently:** yes — every test mounts this node's own crates or injects a double for the new port; no test needs another tranche node's behaviour
**Concurrent with:** every other node of nodes 15-25 (each touches a different target api; shared manifest lines are neighbouring-line conflicts resolved by whoever lands second)
**Blocks:** nothing in this tranche

## Plan

1. Inventory every `tddy_session_lifecycle::` and `tddy_session_activity::` use in `packages/tddy-telegram-control/src` (evidence: discovery companion) and group by operation: listing (`session_reader::list_sessions_in_dir_on`, `session_list_enrichment`), deletion (`session_deletion::close_session_room`, `delete_session_directory_on`), identity (`connection_service::session_acting_identity`, `git_resolver`), presenter (`presenter_observer_task::spawn_presenter_observer_task`, `presenter_intent_client`), config values (`config::DaemonConfig`/`TelegramConfig`, `project_storage::ProjectData`, `user_sessions_path::projects_path_for_user`).
2. Create `packages/tddy-telegram-control/api` (`tddy_rust_api(crate_name = "tddy_telegram_control")`, root `BUILD.bazel` package list entry, `has_api = True`): value types first (config/list values re-exported from their owners' apis where they exist), then one port trait per operation group with the exact signatures the call sites use today.
3. Repoint `telegram_session_control/{mod,chaining_and_listing,session_list_entries,workflow_launch,workflow_spawn,project_refs,pickers,callbacks}.rs` and `telegram_notifier.rs` to the ports/values; delete the `tddy-session-lifecycle` and `tddy-session-activity` deps from `BUILD.bazel` (keep the `Cargo.toml` stand-in lines per house rule).
4. In `tddy-daemon` wiring, construct the lifecycle-backed adapters and inject them where `tddy-telegram-control` is built.
5. Move the `DaemonSessionHost` suites to `packages/tddy-telegram-control/whole/wiring-tests` (new `wiring_tests_only` part, row in `crates.json`); unit tests stay and use recording doubles for the ports.
6. Delete the row files (pass 2 contract, stacked on this branch). Run the guard, scoped builds and `tddy-telegram-control` tests.

## Decisions

- Ports live in `tddy-telegram-control/api`, not a new `tddy-session-lifecycle/api`: #1570's pass-2 review named TC1 this way, and lifecycle's own api is a larger node of its own. The orchestrator may overrule.
- WT1's `branch_owner` reading is consumed as a port method here; WT1/#flat-t4 23 owns the worktree-service side.

- Draft PRs for this tranche are labelled `ready-for-impl` so an executor session can pick a node up with `/green` (which rebases onto its base and checks `## Dependencies` first).
- One borderline call, recorded for the orchestrator to overrule: the tranche stays standalone-per-node (the pattern nodes 1-14 landed with) rather than registering a `gh stack`, because no node consumes another tranche node's surface.
- Resumed 2026-12-29 after the first worker died on API quota (429) mid-flight: the remote carried only pass 1 + the contract; the implementation was salvaged from its retained worktree by classification against `master`, not copied blind (below).
- Rebased by hand onto `0211b7170` (#1570 landed, so the `## Dependencies` sequencing fact is satisfied): the two contract commits replayed cleanly; the salvage was then taken as the diff against `master`, so the #1570 delta already upstream dropped out instead of being re-applied.
- Salvage rule: a salvaged file counts only where it differs from `master` and serves a `## Plan` clause. Everything identical to `master` (the #1570 fallout, the P119/P254/T22/T44/T55 row deletions) was discarded; the telegram ports, adapters, repointed callers, test doubles and the three moved suites were kept after checking each against the operation it replaces (e.g. `close_session_room` was `rooms.close(id.trim())` verbatim; the identity port's body is the old `telegram_git_environment` body verbatim).
- `LastDeliveredPerSession` moved into `telegram_session_subscriber.rs` verbatim and out of `tddy-session-activity`, per `## Responsibility` (the chat-side state stays in this crate); its one remaining mention is prose in that crate's docs, corrected at wrap.
- `tddy-daemon`'s BUILD gained `//packages/tddy-projects/api:api`: the new `telegram_ports` adapter names `tddy_projects_api::api::ProjectData`, and every other crate naming that api lists the edge (not in the changeset's edge list because the daemon already depended on the implementation; the api edge is the same class the changeset allows itself).
- The new wiring-tests member's `Cargo.lock` stanza was written by hand per [bazel.md](../../guides/bazel.md) and `bun scripts/cargo-lock.ts` is green on the staged tree (it reads members through `git ls-files`, so it only sees the new member once staged).
- Docs are not wrapped yet: `/pr-wrap` follows CI green, because no Rust was compiled locally (the worker contract forbids it) and wrapping first would delete this plan before its builds have spoken. `#forcebuild` withheld per the CI cap; the orchestrator triggers the builds.

## TODO

- [x] Record initial discovery (companion file)
- [x] Create changeset (this file)
- [x] Pass 2: delete the row files in `## Rows cut` (stacked contract commit)
- [x] `/green`: implement per `## Plan` (see `## Decisions` — resumed after the first worker died on API quota; local checks in the PR, builds/tests on CI)
- [ ] `/validate-changes`, then `/pr-wrap` (wrap docs, correct the title, ready the PR)
