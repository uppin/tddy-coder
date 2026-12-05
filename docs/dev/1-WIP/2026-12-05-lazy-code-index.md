# Changeset: Language servers start on first use

**Date**: 2026-12-05
**Status**: 🚧 In Progress
**Type**: Bug Fix
**Complexity**: 4 — five crates plus a web package and a repo script; a background reaper (concurrency against in-flight requests); a port removed across `tddy-agent-launch` / `tddy-session-lifecycle` / `tddy-daemon`; integration tests over `fake_lsp`

## Initial Discovery

[`2026-12-05-lazy-code-index-initial-discovery.md`](2026-12-05-lazy-code-index-initial-discovery.md)

## Prerequisites

### ⚠ DURING — `AddLspRoot` warms a root with an empty symbol query — [`2026-11-21-add-lsp-root-warms-by-symbol-query.md`](../todo/2026-11-21-add-lsp-root-warms-by-symbol-query.md)

The entry's "what would close it" calls `code_index_warmup::warm_for_session_with_supports`, which
this change removes with the session-start warm. Its intent still holds and is unaffected:
`AddLspRoot` is a first use, an agent asking for a root. A later fix dials `Warm` through
`code_navigation::connect_index`. The entry's closing step is updated in this change to name that.

### ℹ ANSWERED — Start phases skip the sandboxed, tool and split starts — [`2026-10-03-start-phases-and-code-index-warm-skip-sandboxed-tool-and-split-starts.md`](../todo/2026-10-03-start-phases-and-code-index-warm-skip-sandboxed-tool-and-split-starts.md)

Its "what would close it" includes "optionally call `DaemonSessionHost::announce_worktree_ready`".
After this change no start warms, so that clause no longer applies and is struck from the entry. The
start-phase half is unaffected and remains open.

### ⚠ DURING — `packages/tddy-index-daemon/docs/code-issues/poisoned-warm-latch-on-interrupted-index.md`

`warm.rs` is touched: `Warm` chooses its servers by language. Do not widen the latch window. An
interrupted warm must not leave a root marked warm with no server, and a reaped root must read
`IDLE`, never warm.

### ⚠ DURING — `packages/tddy-session-lifecycle/docs/code-issues/oversized-file-connection-service.md`

`connection_service.rs` loses the `worktree_observer` field and its re-export. The file shrinks and
nothing is added to it.

### ⚠ DURING — `packages/tddy-code-restructuring/docs/code-issues/complexity-runner-preflight-moves.md`

The record names `tddy-index-daemon/src/apply.rs`. `servers_for_a_run` changes from "Rust first,
always" to "Rust only for a Rust workspace" without adding branches to the functions it measures.

**Claims.** No code issue on the files this change touches carries `**Claimed by:**`.
`packages/tddy-lsp/docs/code-issues/` does not exist: `tddy-lsp` has not been analyzed.

## Affected Packages

- [`tddy-index-daemon`](../../../packages/tddy-index-daemon/README.md): the languages a root
  holds, `Warm` / `servers_for_a_run` start only those, and the service reaps idle servers.
- [`tddy-daemon-rpc`](../../../packages/tddy-daemon-rpc/README.md): the session-start warm
  (`IndexWarmupObserver`, `warm_for_session*`) is removed; `drain_warm` stays.
- [`tddy-daemon`](../../../packages/tddy-daemon/README.md): `install_session_host` stops installing
  the observer (wiring only); `code_index_warmup_acceptance.rs` loses its warm tests.
- [`tddy-session-lifecycle`](../../../packages/tddy-session-lifecycle/README.md): the
  `worktree_observer` field, `with_worktree_observer` and the re-export are removed.
- [`tddy-agent-launch`](../../../packages/tddy-agent-launch/README.md): `SessionWorktreeObserver`,
  `announce_worktree_ready` and its two call sites are removed.
- [`tddy-session-web`](../../../packages/tddy-session-web/README.md): a *not loaded* status, and the
  header renders it.
- Repo script `run-index-daemon`, with its tests in `tddy-index-daemon/tests/detached_daemon_production.rs`.

## Related Feature Documentation

- PRD: [`PRD-2026-12-05-lazy-code-index.md`](../../ft/coder/1-WIP/PRD-2026-12-05-lazy-code-index.md)
- [Warm code-intelligence daemon](../../ft/coder/warm-code-intelligence-daemon.md)
- [Session code pane § Indexing indicator](../../ft/web/session-code-pane.md#indexing-indicator)
- [Sessions drawer § Start progress](../../ft/web/session-drawer.md#start-progress)

## Summary

A language server starts only on a worktree's first use: the Code pane, a navigation request, an
agent code tool, or `tddy-tools restructure`. It starts only for the code's language, rust-analyzer
only for a Rust workspace. The index daemon releases a server after 10 minutes unused. The session
header names an unloaded index, and `./run-index-daemon` no longer warms unless asked.

## Background

On 2026-12-04/05, rust-analyzer instances warmed eagerly by Tddy Desktop at session start, plus
agent-started `./run-index-daemon` instances that never let go, held about 35 GB on a 32 GB Mac. That
contributed to multi-minute daemon stalls and an out-of-memory event. The investigation is in
`docs/dev/todo/2026-12-05-daemon-instability-investigation.md` (PR #1153).

## Scope

- [ ] `tddy-index-daemon`: `languages_served_at(root, supports)`, the languages a root's warm starts
      servers for.
- [ ] `tddy-index-daemon`: `Warm` starts the servers `languages_served_at` names, never Rust for a root
      without `Cargo.toml`.
- [ ] `tddy-index-daemon`: `servers_for_a_run` starts rust-analyzer only for a plan that names a Rust file.
- [ ] `tddy-index-daemon`: the service reaps idle servers on a ticker no slower than
      `min(60 s, registry idle limit)`. A reaped root reads `IDLE` and its next use restarts it.
- [ ] Remove the session-start warm and its observer port (`tddy-daemon-rpc`, `tddy-daemon`,
      `tddy-session-lifecycle`, `tddy-agent-launch`).
- [ ] `tddy-session-web`: a `notLoaded` status for an `IDLE` message, distinct from an ended watch
      (`idle`). The header shows *Index not loaded*; the Code pane strip keeps *Code index starting…*.
- [ ] `run-index-daemon`: no warm by default, `--warm` to opt in, `--no-warm` still accepted.
- [ ] Agent-facing docs: the `code-restructuring` skill, `CLAUDE.md` / `AGENTS.md` row, and the
      index-daemon README.
- [ ] Update the two TODO entries named in Prerequisites.

## Technical Changes

### State A (current)

- **Session-start warm.** `install_session_host` (`tddy-daemon/src/runtime/mount_host.rs:378-394`)
  installs `IndexWarmupObserver`. Each claude-cli, cursor-cli or workspace start whose worktree
  `has_an_index` calls `Warm` through `SessionWorktreeObserver::worktree_ready`
  (`tddy-agent-launch/src/session_worktree_observer.rs`; callers `svc_start_session_core.rs:418` and
  `cli_branch_starts.rs:180`).
- **Rust for every root.** `WorkspaceIndex::client_for` keys `LanguageId::RUST`
  (`tddy-index-daemon/src/index.rs:338-343`). `warm.rs:58` and `apply.rs:96` call it for every root, so
  an extension-only root gets rust-analyzer. Navigation already routes per file.
- **No reaping inside the index daemon.** The `LspRegistry` idle limit is 600 s (`main.rs:180-184`),
  but nothing calls `reap_idle`.
- **The web cannot show "not loaded".** `useCodeIndexProgress` maps both an `IDLE` message and an
  ended watch to `idle`, and the header renders nothing for `idle`.
- **The script warms by default.** `run-index-daemon` runs `tddy-tools restructure warm` unless the
  first argument is `--no-warm`.

### State B (target)

- **No session start warms.** The port, its builder and its call sites are gone.
- **Only the code's languages start.** `languages_served_at(root, supports) -> Vec<LanguageId>`:
  - `[RUST]` for a Rust workspace, extension servers starting later on first request for their files;
  - otherwise each extension language with a server whose files the root holds, walking as
    `serves_workspace` does (`.git`, `target` skipped);
  - otherwise `[]`.

  `Warm` starts exactly those servers. For an extension-only root it reports `READY` once its servers
  are up, under the extension readiness rule (`Readiness::AfterInitialize`). `servers_for_a_run`
  reaches Rust only for a Rust workspace.
- **Idle servers are reaped by the service.** `build_code_index_entry*` spawn a reaper over
  `ports.servers` that ticks every `min(60 s, idle limit)` and ends when the service is dropped. A
  reaped root's watchers see the sender drop and read `IDLE`; its next use spawns again.
  `main.rs`'s TODO(M6) is resolved.
- **The web tells "not loaded" from "watch ended".** `codeIndexStatusOf(IDLE)` → `{kind:"notLoaded"}`;
  an ended watch stays `{kind:"idle"}`. The header renders `notLoaded` as *Index not loaded* (same
  `data-testid`, `data-state="not-loaded"`). `CodeIndexStatusStrip` renders `notLoaded` exactly as it
  renders `idle` today.
- **The script waits to be asked.** `run-index-daemon` defaults to `WARM=0`; `--warm` sets it, and
  `--no-warm` is accepted as a no-op spelling.

### Delta

- **`tddy-index-daemon`**
  - `lib.rs`: `languages_served_at`, built on the walk `serves_workspace` uses.
  - `index.rs` / `index/routing.rs`: a `clients_for_languages(root, &[LanguageId])` that reaches each
    language's server through the existing routes.
  - `warm.rs`: warm via `languages_served_at`; readiness per the chosen languages.
  - `apply.rs`: Rust only for a Rust workspace.
  - `service.rs`: the reaper task.
  - `main.rs`: the TODO(M6) block goes.
- **`tddy-daemon-rpc`**: delete `warm_for_session`, `warm_for_session_with_supports`, `start_warm`,
  `warm` and `IndexWarmupObserver`, plus the two warm tests; keep `drain_warm`. The module doc and
  `architecture.md` change.
- **`tddy-daemon`**: drop the observer install in `mount_host.rs`.
  `tests/code_index_warmup_acceptance.rs` becomes `code_index_watch_acceptance.rs`, keeping only the
  `WatchCodeIndex` tests, and its `support` helpers marked "code_index_warmup_acceptance only" are
  trimmed. `test_placement.rs` is updated.
- **`tddy-session-lifecycle`**: remove `worktree_observer`, `with_worktree_observer`
  (`svc_worktree_observer_wiring.rs`) and the `SessionWorktreeObserver` re-export.
- **`tddy-agent-launch`**: remove `session_worktree_observer.rs`, the `launch_ports.rs` field, the
  `handler_state.rs` hand-off and the two `announce_worktree_ready` calls.
- **`tddy-session-web`**: `useCodeIndexProgress.ts` (`notLoaded`), `SessionIndexingIndicator.tsx`,
  `CodeIndexStatusStrip.tsx` (the `notLoaded` arm), and the page-object doc.
- **`run-index-daemon`**: argument parsing and usage text.

## Implementation Milestones

- [x] M1: `languages_served_at` with its unit tests green.
- [x] M2: `Warm` and runs start only the root's languages; acceptance tests 1-4 green.
- [x] M3: the reaper; acceptance tests 5-7 green; `main.rs` TODO removed.
- [x] M4: the session-start warm and its port removed across four crates; the touched crates' tests green.
- [x] M5: web `notLoaded`; Cypress specs green, the resubscribe spec unchanged.
- [x] M6: `run-index-daemon` flag flip; production tests green when run with `--ignored`.
- [x] M7: agent-facing docs and the two TODO entries updated.

## Testing Plan

### Testing strategy

- **Index daemon** (the bulk): integration tests at the registered coordinate (`handle_rpc`) over a
  host built as production builds it. That is the built-in Rust support plus the installed `demo-toml`
  extension, both launching `tddy-lsp`'s `fake_lsp`, so no real rust-analyzer runs. Which language a
  root's servers were started for is read from the host's own `LspRegistry` (cloned before the entry is
  built), through its public `get(&LspKey)`. Reaping uses an injected idle limit of a few hundred ms.
- **Unit**: `languages_served_at` over temp trees and the in-file `ASupport` stand-in already used by
  `serves_workspace`'s tests.
- **Web**: Cypress component tests on `SessionIndexingIndicator` over `anInMemoryRpcBackend`, with gated
  stub generators so mid-stream states are exact.
- **Script**: the existing `#[ignore]` production suite with its stand-in client.

### No failing test for the session-start removal

No harness starts a real session against a recording index. The daemon suite calls
`warm_for_session` directly, by design (`code_index_warmup_acceptance.rs` module doc). Removing the
trigger is therefore verified:
- structurally, by deleting the API and the observer port (nothing can call it);
- by the existing first-use tests, which keep passing:
  - `code_session_acceptance.rs` `opening_a_code_session_warms_its_worktree_and_streams_progress_until_ready`;
  - `root_progress_acceptance.rs` `watching_a_root_no_server_holds_reports_idle_and_starts_none`.

Adding a full-runtime session-start harness was judged out of proportion to a deletion.

### Coverage

Every PRD acceptance criterion maps to a test below, except "a session start warms nothing", which is
covered as above.

## Acceptance Tests

### `tddy-index-daemon`: `packages/tddy-index-daemon/tests/language_servers_on_first_use_acceptance.rs` (new)

1. `warming_a_tree_without_a_cargo_manifest_starts_no_rust_analyzer`: an extension-only worktree is
   warmed; no `(root, RUST)` server is held. Fails today: `client_for` starts Rust.
2. `warming_a_tree_of_an_extension_language_starts_that_language_s_server`: the same warm holds a
   `(root, demo-toml)` server. Fails today.
3. `warming_a_rust_workspace_starts_rust_analyzer_and_no_other_language_s_server`: a Rust workspace
   holding a `.toml` file is warmed; only `(root, RUST)` is held. Passes today; it guards against a warm
   that starts every language.
4. `a_run_whose_plan_touches_only_an_extension_file_starts_no_rust_analyzer`: a `demo-toml` rename
   plan applied on an extension-only worktree applies, and no `(root, RUST)` server is held. Fails today
   (`servers_for_a_run`).
5. `a_root_unused_past_the_idle_limit_is_let_go_and_its_watcher_reads_idle`: with the idle limit at
   300 ms, a loaded Rust root nobody uses is reported `IDLE` by its open watch and holds no server.
   Fails today: nothing reaps.
6. `a_root_let_go_for_being_unused_is_loaded_again_by_its_next_use`: after the `IDLE`, a definition
   request loads it again and the watch reports it ready. Fails today, at the wait for `IDLE`.
7. `a_root_in_use_is_not_let_go`: requests every 100 ms for 1 s, with a 300 ms limit, keep the same
   server. Passes today; it guards the reaper against reaping a root in use.

### `tddy-index-daemon`: unit, `packages/tddy-index-daemon/src/lib.rs` (`#[cfg(test)]`)

8. `a_rust_workspace_is_served_by_rust_analyzer_alone_even_holding_an_extension_file`
9. `an_extension_only_tree_is_served_by_its_language_s_server_alone`
10. `a_tree_claimed_only_by_a_support_without_a_server_is_served_by_none`
11. `a_stray_rust_file_without_a_cargo_manifest_gets_no_rust_analyzer`
12. `files_under_target_and_git_do_not_make_a_language_served`

All fail today: `languages_served_at` is a `todo!()` stub until green.

### `run-index-daemon`: `packages/tddy-index-daemon/tests/detached_daemon_production.rs` (`#[ignore]`)

13. `starts_without_warming_the_checkout_by_default`: no argument, so the stand-in client never ran.
    Fails today.
14. `warms_the_checkout_when_asked_and_still_exports_when_the_warm_fails`: `--warm` replaces the old
    default-warm test. Fails today (unknown argument).
15. `leaves_the_crate_graph_unloaded_when_told_not_to_warm`: unchanged, so `--no-warm` is still
    accepted.

### `tddy-session-web`: `packages/tddy-session-web/cypress/component/SessionIndexingIndicatorAcceptance.cy.tsx`

16. "the session header says the index is not loaded while nothing holds it": the watch reports
    `IDLE`, and the header reads *Index not loaded*. Fails today (nothing rendered).
17. "the not-loaded note gives way to indexing progress once a load starts": `IDLE`, then `LOADING`
    40% of *Fetching*, reads *Indexing — Fetching 40%*. Fails today at the first step.

The existing `SessionIndexingIndicatorResubscribe.cy.tsx` "the header drops what it last said once
its watch ends mid-load" keeps pinning that an **ended** watch shows nothing.

## Technical Debt & Production Readiness

## Decisions & Trade-offs

- **A run reaches rust-analyzer when its plan names a Rust file, not when the root is a Rust
  workspace** (green, 2026-12-06). Planned as "Rust only for a Rust workspace"; changed because a run
  only ever talks to the servers of the files it edits, and the existing apply suites run Rust plans on
  trees with no manifest — giving them one would make their packages the compile gate's baseline. The
  acceptance test (a `demo-toml`-only plan starts no rust-analyzer) holds under either rule.
  `tddy-code-restructuring` gains `registry_for_waiting_on` (the built-in server optional) and
  `names_a_built_in_file`.
- **`Warm` of a root holding nothing this host serves is refused** (`FAILED_PRECONDITION`) and
  starts nothing: no Cargo.toml and no file of an installed language with a server. Warm suites
  whose trees had no manifest got a virtual `[workspace]` manifest, which declares no package, so no
  compile gate builds it.
- **The reaper does not let go of a busy root.** Each tick first marks used every root whose queue an
  operation holds or whose graph is still loading (`LspRegistry::touch`, new), then reaps. A cold
  rust-analyzer load takes six to ten minutes with no request sent, and must not be reaped half-way.

- **The observer port is removed, not left empty.** The session-start warm was its only implementor,
  and an unused port across three crates is debt with no consumer. The 2026-10-03 TODO's
  "optionally call `announce_worktree_ready`" is struck with it.
- **A Rust workspace's warm starts rust-analyzer only.** Every Rust workspace holds TOML
  (`Cargo.toml`), so starting each language present would start the TOML server on every Rust warm.
  Extension servers start on their first request, which navigation already routes. An extension-only
  root's warm starts its own languages' servers.
- **The reaper lives in `tddy-index-daemon`'s service, not in `main.rs` or `tddy-daemon`.**
  `tddy-daemon` is wiring-only (`packages/tddy-daemon/CLAUDE.md`), and the service already owns the
  registry. Tying the tick to `min(60 s, idle limit)` keeps production at 60 s and lets tests use a short
  limit without a test-only path.
- **`--no-warm` stays accepted.** Agents and docs pass it today. It is now the default's spelling, not
  a fallback.
- **The header shows *Index not loaded* for an indexable root with no server** (developer's choice,
  2026-12-05). An ended watch still shows nothing, so a stopped index daemon is never shown as "not
  loaded".

## Refactoring Needed

### From /validate-changes

### From /validate-tests

### From /validate-prod-ready

### From /analyze-clean-code

## Validation Results

### /validate-changes

### /validate-tests

### /validate-prod-ready

### /analyze-clean-code

## TODO

- [x] Record initial discovery (`2026-12-05-lazy-code-index-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail) — on CI at 16a938d51
- [x] USER REVIEW — acceptance tests (approved 2026-12-06)
- [x] TDD Red — write failing unit/integration tests
- [x] TDD Green — implement with quality code (verified on CI: no local build slot)
- [ ] Update documentation with progress
- [ ] Repeat Red→Green→Update cycle until feature complete
- [ ] Run the touched packages' tests (`./test -p {package}` per package) — verify 100% pass
- [ ] Validate changes (/validate-changes)
- [ ] Refactor issues from change validation
- [ ] USER REVIEW — development complete
- [ ] Validate tests (/validate-tests)
- [ ] Refactor test issues
- [ ] Validate production readiness (/validate-prod-ready)
- [ ] Refactor production readiness issues
- [ ] Analyze code quality (/analyze-clean-code)
- [ ] Refactor code quality issues
- [ ] Final validation (/validate-changes)
- [ ] Linting and formatting (`cargo clippy -p {package} -- -D warnings`, `cargo fmt`)
- [ ] USER REVIEW — scope developed, every gap approved: ready to wrap
