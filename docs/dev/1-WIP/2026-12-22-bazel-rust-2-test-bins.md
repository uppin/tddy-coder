# Changeset: Bazel for the Rust crates, streak 2 — run the tests that start workspace binaries, with the binaries as runfiles

**Date**: 2026-12-22
**Status**: 🚧 In Progress
**Type**: Feature (build infrastructure)
**Complexity**: 3 — one macro option over six crates' tests, a compile-time CARGO_BIN_EXE path that must survive a changed working directory
**Snapshot mode:** full
**PR**: [#1319](https://github.com/uppin/tddy-coder/pull/1319) · **Branch**: `feature/bazel-rust-2/test-bins` · **Title**: `build(bazel): run the tests that start workspace binaries, with the binaries as runfiles (#bazel-rust-2 4/19)`

## Initial Discovery

See [`./2026-12-22-bazel-rust-2-test-bins-initial-discovery.md`](./2026-12-22-bazel-rust-2-test-bins-initial-discovery.md).

## Prerequisites

Step 2b verdicts (`docs/dev/todo/` and `packages/*/docs/code-issues/`):

- [`2026-12-22-bazel-tests-tddy-lsp.md`](../todo/2026-12-22-bazel-tests-tddy-lsp.md) — ✅ RESOLVED HERE (this node closes it; `/wrap-context-docs` deletes it)
- [`2026-12-22-bazel-tests-tddy-askpass.md`](../todo/2026-12-22-bazel-tests-tddy-askpass.md) — ✅ RESOLVED HERE (this node closes it; `/wrap-context-docs` deletes it)
- [`2026-12-22-bazel-tests-tddy-workspace-bins.md`](../todo/2026-12-22-bazel-tests-tddy-workspace-bins.md) — ✅ RESOLVED HERE (this node closes it; `/wrap-context-docs` deletes it)
- [`2026-12-22-bazel-tests-tddy-stdio.md`](../todo/2026-12-22-bazel-tests-tddy-stdio.md) — ✅ RESOLVED HERE (this node closes it; `/wrap-context-docs` deletes it)
- [`2026-12-22-bazel-tests-tddy-agent-backend.md`](../todo/2026-12-22-bazel-tests-tddy-agent-backend.md) — 🔶 partly: this node closes (3 rows); the record stays for the rest
- [`2026-12-22-bazel-tests-tddy-code-restructuring.md`](../todo/2026-12-22-bazel-tests-tddy-code-restructuring.md) — 🔶 partly: this node closes (3 rows); the record stays for the rest
- [`2026-11-28-bazel9-feasibility.md`](../todo/2026-11-28-bazel9-feasibility.md) — informs, not resolved; nobody deletes it
- Code issues in this node's crates — **unrelated**: code-shape findings; this node adds Bazel files and changes Rust only where Bazel needs it. None is claimed by an open PR.

## Affected packages

- [`tddy-lsp`](../../../packages/tddy-lsp/)
- [`tddy-askpass`](../../../packages/tddy-askpass/)
- [`tddy-workspace-bins`](../../../packages/tddy-workspace-bins/)
- [`tddy-stdio`](../../../packages/tddy-stdio/)
- [`tddy-agent-backend`](../../../packages/tddy-agent-backend/)
- [`tddy-code-restructuring`](../../../packages/tddy-code-restructuring/)
- Bazel layer: `bazel/rust.bzl`, `bazel/acceptance/test-bins.txt`

## Related feature documentation

- PRD: [`docs/ft/build/1-WIP/PRD-2026-12-22-bazel-rust-2-test-bins.md`](../../ft/build/1-WIP/PRD-2026-12-22-bazel-rust-2-test-bins.md) (amends [`docs/ft/build/bazel.md`](../../ft/build/bazel.md) at wrap)
- Guide: [`docs/dev/guides/bazel.md`](../guides/bazel.md) · Skill: [`migration-to-bazel`](../../../.agents/skills/migration-to-bazel/SKILL.md)

## Summary and background

Tests that start a workspace binary — `env!("CARGO_BIN_EXE_<bin>")` at compile time or `tddy_workspace_bins::workspace_bin` at run time — get the binary as a runfile. A `test_bins` macro option maps each binary name to its Bazel target, adds it to the test's data and sets `CARGO_BIN_EXE_<bin>` to its runfiles path. 21 test files in six crates come back.

Streak `#bazel-rust-2` continues `#bazel-rust` (PRs #1292–#1304): it moves the crates that wait on `tddy-service` onto Bazel, wave by wave up the `cargo metadata` graph, and burns down the tests streak 1 excluded, one cause per PR. LiveKit/webrtc and Tauri are left to a later streak (`docs/dev/todo/2026-12-22-bazel-rust-3-native-sdks.md`, written by n19).

## Responsibility

- `bazel/rust.bzl`: `test_bins = {"<bin>": "<label>"}` on `tddy_rust_crate` — each label joins every test target's `data`, `CARGO_BIN_EXE_<bin>` is set at compile time to its runfiles path (`$(rlocationpath …)`), and `TDDY_WORKSPACE_BIN_DIR` is set at run time for `workspace_bin` callers when every binary they name lands in one directory
- the `BUILD.bazel` of the six crates: their 21 tests leave `excluded_tests`, `test_bins` names their binaries
- a Rust change only where a relative runfiles path breaks — a test that starts the binary after changing its working directory resolves it first (one helper, its own cargo test), as lesson 37 did for `CARGO`
- `bazel/acceptance/test-bins.txt`; the 21 `excluded` lines leave the old lists; the TODO rows it closes

## Boundaries

- No git: a test that needs git as well as a binary belongs to `restructuring-tests` or a stub-git node
- No production sibling-binary lookup changes (the daemon finding `tddy-sandbox-runner` next to its own executable) — those crates are not on Bazel
- No crate moves onto Bazel here; no CI job; no change to `Cargo.toml`, `Cargo.lock`, `flake.nix`, `./test`, `./dev`
- Never forces a test green: a file that fails for a cause this node does not own goes back to `excluded` with that cause

## Placement

**Streak:** `#bazel-rust-2` — n4 of 19
**Unit:** stack `git-seam` — position 2 of 7 (n3 · **n4** · n8 · n11 · n13 · n15 · n16)
**Base:** `feature/bazel-rust-2/git-seam` (n3)
**Snapshot mode:** full — Bazel and Rust paths; `scripts/ci-web-only.ts` classifies them `full`, the worktree builds Rust normally
**Why stacked:** in stack `git-seam` because its stack sits below it; above n3 only because `gh stack` needs a line (flattening — see Green wave)

## Dependencies

None: this node depends on no other node of the streak, and is based on `master`.

## Draft PR contract

The first push of this PR — commit 2, never this PR's deliverable:

- `bazel/acceptance/test-bins.txt` with the 21 `test` labels
- the six `BUILD.bazel` files without those `excluded_tests` entries, so the targets exist
- Red reason: `CARGO_BIN_EXE_<bin>` is undefined under Bazel (`environment variable not defined at compile time`) or `workspace_bin` points next to the test executable where no binary is (`… is not built`)

## Green wave

**Wave:** 1 of 7
**Greenable independently:** yes — its tests need only `master` plus its own changes
**Concurrent with:** n1 (#1306), n2 (#1307), n3 (#1318), n5 (#1308), n6 (#1309)
**Blocks:** n15

The streak's dependency edges (`⇐` behaviour need, `←` surface only):

    n1 sibling-sources: —
    n2 codegen: ← n1 (surface)
    n3 git-seam: —
    n4 test-bins: —
    n5 process-tests: —
    n6 serde-order: —
    n7 service-clients: ⇐ n2  ← n1 (surface)
    n8 git-stub-local: ⇐ n3
    n9 daemon-kernel: ⇐ n7  ← n1 (surface)
    n10 workflow-recipes: ⇐ n7  ← n1, n2 (surface)
    n11 git-stub-remotes: ⇐ n8
    n12 sandbox-runner: ⇐ n9  ← n1 (surface)
    n13 git-stub-diff: ⇐ n11
    n14 vm-libs: ⇐ n12, n9, n2  ← n1 (surface)
    n15 restructuring-tests: ⇐ n4, n13
    n16 git-stub-merge: ⇐ n13  ← n8 (surface)
    n17 session-crates: ⇐ n14, n10, n12  ← n1 (surface)
    n18 agent-launch: ⇐ n17  ← n1 (surface)
    n19 zed-cmake: ⇐ n17, n12, n9, n2  ← n1 (surface)

Stacks: `sibling-sources` n1 · n2 · n7 · n9 · n10 · n12 · n14 · n17 · n18 · n19 — waves 1 1 2 3 3 4 5 6 7 7; `git-seam` n3 · n4 · n8 · n11 · n13 · n15 · n16 — waves 1 1 2 3 4 5 5; standalone n5, n6. Streak order = the waves concatenated, blockers first (transitive dependents in brackets) — wave 1: n1 (9), n2 (8), n3 (5), n4 (1), n5 (0), n6 (0); wave 2: n7 (7), n8 (4); wave 3: n9 (5), n10 (3), n11 (3, after n10: its earliest dependency is later); wave 4: n12 (4), n13 (2); wave 5: n14 (3), n15 (0), n16 (0, after n15 for the same reason); wave 6: n17 (2); wave 7: n18 (0), n19 (0). The zed node is last, as the brief asked; the git stack ends on its last stub node, after which no test runs real git.
Flattening: n4 above n3, n8 above n4, n10 above n9, n12 above n10, n16 above n15, n19 above n18 only because a stack is a line — each pair could be greened in parallel.

## Scope

- [ ] The re-enabled tests pass under `scripts/bazel-acceptance.sh bazel/acceptance/test-bins.txt`, without nix on `PATH`
- [ ] `scripts/bazel-acceptance.sh --all` still passes
- [ ] Every test still left out carries its real cause in its TODO; closed TODOs marked ✅ RESOLVED HERE
- [ ] Lessons recorded in the `migration-to-bazel` skill
- [ ] cargo, nix, `./test` and CI unchanged — the PR's CI run is green

## Technical changes

### State A

On `master` (or the predecessor in its stack), these crates are on Bazel with the tests below excluded or skipped and named in their TODOs.

### State B

`scripts/bazel-acceptance.sh bazel/acceptance/test-bins.txt` passes (and `--all`): the tests run under Bazel unchanged; their `excluded` lines and TODO rows are gone.

### Delta

| Crate | Tests re-enabled | Today excluded in | TODO |
|---|---|---|---|
| [`tddy-lsp`](../../../packages/tddy-lsp/) | 12: `apply_edit_capture.rs`, `bind_target_document_sync_test.rs`, `client_roundtrip_test.rs`, `fake_lsp_busy_modes_test.rs`, `notification_observation_test.rs`, `registry_reuse_test.rs`, `request_abandon_test.rs`, `server_body_test.rs`, `server_start_failure_test.rs`, `spawn_observer_test.rs`, `warm_host_document_sync_test.rs`, `workspace_configuration_test.rs` | `bazel/acceptance/runtime-libs.txt` | `docs/dev/todo/2026-12-22-bazel-tests-tddy-lsp.md` |
| [`tddy-askpass`](../../../packages/tddy-askpass/) | 1: `stdin_relay.rs` | `bazel/acceptance/leaf-crates.txt` | `docs/dev/todo/2026-12-22-bazel-tests-tddy-askpass.md` |
| [`tddy-workspace-bins`](../../../packages/tddy-workspace-bins/) | 1: `workspace_bins_acceptance.rs` | `bazel/acceptance/leaf-crates.txt` | `docs/dev/todo/2026-12-22-bazel-tests-tddy-workspace-bins.md` |
| [`tddy-stdio`](../../../packages/tddy-stdio/) | 1: `rpc_over_stdio.rs` | `bazel/acceptance/rpc-transports.txt` | `docs/dev/todo/2026-12-22-bazel-tests-tddy-stdio.md` |
| [`tddy-agent-backend`](../../../packages/tddy-agent-backend/) | 3: `acp_driver_acceptance.rs`, `acp_driver_stream_acceptance.rs`, `claude_acp_on_driver_acceptance.rs` | `bazel/acceptance/agent-backend.txt` | `docs/dev/todo/2026-12-22-bazel-tests-tddy-agent-backend.md` |
| [`tddy-code-restructuring`](../../../packages/tddy-code-restructuring/) | 3: `cancellation_acceptance.rs`, `silent_server_acceptance.rs`, `wedged_request_acceptance.rs` | `bazel/acceptance/restructure-git.txt` | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |

## Green steps

Numbered; `/green` works them in order and ticks them here and in the PR's Progress section.

1. [ ] Rebase onto `master`; run the list and record each target's failure (compile error vs run-time `not built`).
2. [ ] Macro, own commit: `test_bins` (default empty). Check that rules_rust expands `$(rlocationpath)` in `rustc_env` for a label in `data`; if it does not, set the value from `$(rootpath)` and document why.
3. [ ] `tddy-lsp`: `test_bins = {"fake_lsp": ":bin-fake_lsp"}`; run the 12. A test whose `LaunchSpec` sets a working directory gets the absolute path from a shared helper in `tddy-lsp`'s test support (cargo-neutral: an absolute `CARGO_BIN_EXE_*` is returned unchanged), with a cargo test.
4. [ ] `tddy-askpass`, `tddy-stdio`, `tddy-workspace-bins`: their own binaries. `workspace_bins_acceptance.rs` checks the profile-directory logic; under Bazel `TDDY_WORKSPACE_BIN_DIR` is the override it already honours.
5. [ ] `tddy-agent-backend`: the three ACP driver tests start `tddy-acp-stub` (`//packages/tddy-acp-stub`); `claude_acp_on_driver_acceptance.rs` names the binary it needs — read it before wiring.
6. [ ] `tddy-code-restructuring`: `test_bins = {"fake_lsp": ":bin-fake_lsp"}` (the alias) for `cancellation_acceptance.rs`, `silent_server_acceptance.rs`, `wedged_request_acceptance.rs` only.
7. [ ] Any file that still fails for a reason other than the binary goes back to `excluded` with its TODO row rewritten to the real cause (lesson 34) — never forced green.
8. [ ] `scripts/bazel-acceptance.sh bazel/acceptance/test-bins.txt`, then `--all`.
9. [ ] Remove the 21 `excluded` lines from the old lists and the rows from the TODOs; a TODO left with no row is ✅ RESOLVED HERE (wrap deletes it).
10. [ ] Lessons into the skill; guide § *Conventions* documents `test_bins`.

## Testing plan

**Level:** build + test targets under Bazel, run by `scripts/bazel-acceptance.sh`. The acceptance is that the crates' **existing** tests run, unchanged, under Bazel; a Rust change (where Responsibility allows one) carries its own cargo test.
**Why this level:** the deliverable is a build; its only observable behaviour is that the targets build and the tests pass in Bazel's sandbox without nix. A cargo test cannot observe that.
**Regression:** `--all` re-runs every earlier list; CI's cargo run proves the Bazel files broke nothing in the cargo build.

## Acceptance tests

**Check:** `scripts/bazel-acceptance.sh bazel/acceptance/test-bins.txt` (exit 0), then `scripts/bazel-acceptance.sh --all`.

**Red (pass 2, 2026-12-22):** `scripts/bazel-acceptance.sh bazel/acceptance/test-bins.txt` exits 1 — 17 test targets do not compile: `environment variable CARGO_BIN_EXE_fake_lsp not defined at compile time` (the 12 `tddy-lsp` tests and the 3 `tddy-code-restructuring` ones), `CARGO_BIN_EXE_stdio-echo-fixture` (`tddy-stdio` rpc_over_stdio), `CARGO_BIN_EXE_tddy-askpass` (`stdin_relay`). The other four, run on their own, FAIL at run time: the three `tddy-agent-backend` ACP tests panic `tddy-acp-stub not built. Run: cargo build -p tddy-acp-stub` (`workspace_bin` looks next to the test executable), and `workspace_bins_acceptance` asserts a bin dir its runfiles do not have. Every failure is the missing `test_bins` mechanism this node owns.

`bazel/acceptance/test-bins.txt`:

```
# build(bazel): run the tests that start workspace binaries, with the binaries as runfiles (#bazel-rust-2 4/19)
# Checked with: scripts/bazel-acceptance.sh bazel/acceptance/test-bins.txt
test  //packages/tddy-lsp:test-apply_edit_capture
test  //packages/tddy-lsp:test-bind_target_document_sync_test
test  //packages/tddy-lsp:test-client_roundtrip_test
test  //packages/tddy-lsp:test-fake_lsp_busy_modes_test
test  //packages/tddy-lsp:test-notification_observation_test
test  //packages/tddy-lsp:test-registry_reuse_test
test  //packages/tddy-lsp:test-request_abandon_test
test  //packages/tddy-lsp:test-server_body_test
test  //packages/tddy-lsp:test-server_start_failure_test
test  //packages/tddy-lsp:test-spawn_observer_test
test  //packages/tddy-lsp:test-warm_host_document_sync_test
test  //packages/tddy-lsp:test-workspace_configuration_test
test  //packages/tddy-askpass:test-stdin_relay
test  //packages/tddy-workspace-bins:test-workspace_bins_acceptance
test  //packages/tddy-stdio:test-rpc_over_stdio
test  //packages/tddy-agent-backend:test-acp_driver_acceptance
test  //packages/tddy-agent-backend:test-acp_driver_stream_acceptance
test  //packages/tddy-agent-backend:test-claude_acp_on_driver_acceptance
test  //packages/tddy-code-restructuring:test-cancellation_acceptance
test  //packages/tddy-code-restructuring:test-silent_server_acceptance
test  //packages/tddy-code-restructuring:test-wedged_request_acceptance
```

### Excluded tests

Nothing new is excluded; a re-enabled test that fails for a cause this node does not own goes back with that cause.

## Decisions & trade-offs

- **Operator goal (2026-12-22):** all Rust code under Bazel eventually; every exclusion is backlog. Keep each change minimal: a Bazel layer plus deps nix would normally provide; restructure code only where Bazel needs it.
- **Rules carried from `#bazel-rust`:** no Bazel PR check, CI stays nix + cargo; Bazel runs on this host only; shared `--disk_cache`; never `CARGO_INCREMENTAL=0`, never `--no-verify`.
- **AFK mandate (orchestrator, 2026-12-22):** design forks take the recommended option and record it here; 6e (acceptance-list review) self-approved against these rules.
- **Acceptance = a label list.** `bazel/acceptance/<node>.txt` is the node's failing test; `scripts/bazel-acceptance.sh` checks it and `--all` re-checks every earlier list.
- **Exclusions are a grep screen until run** (lesson 34): the implementer runs every planned exclusion once and keeps only what fails.
- **Tests of crates still off Bazel that need a binary or git** (supervisor, worktree-service, …) are excluded by the crate-move nodes and wait for this node's mechanism; they are re-enabled by whichever of the two lands second (their TODO says which node).

## Technical debt & production readiness

_Populated during development._

## Refactoring needed

### From /validate-changes
### From /validate-tests
### From /validate-prod-ready
### From /analyze-clean-code

## Validation results

### /validate-changes
### /validate-tests
### /validate-prod-ready
### /analyze-clean-code

## TODO

- [x] Record initial discovery (`2026-12-22-bazel-rust-2-test-bins-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests (self-approved under the AFK mandate, orchestrator 2026-12-22)
- [x] TDD Red — write failing unit/integration tests (n/a: a Bazel-layer node; its acceptance list is its red)
- [ ] TDD Green — implement with quality code
- [ ] Update documentation with progress
- [ ] Repeat Red→Green→Update cycle until feature complete
- [ ] Run the touched packages' Bazel lists and cargo tests (`./test -p {package}` where Rust changed) — verify 100% pass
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
- [ ] Linting and formatting (`cargo clippy -p {package} -- -D warnings`, `cargo fmt` where Rust changed)
- [ ] USER REVIEW — scope developed, every gap approved: ready to wrap
