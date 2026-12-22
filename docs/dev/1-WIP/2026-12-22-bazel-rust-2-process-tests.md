# Changeset: Bazel for the Rust crates, streak 2 — run the tests that spawn child processes

**Date**: 2026-12-22
**Status**: 🚧 In Progress
**Type**: Feature (build infrastructure)
**Complexity**: 2 — re-scored in pass 2: 14 of the 15 tests already pass in the sandbox; one writes and runs a script stub that times out (lesson 31)
**Snapshot mode:** full
**PR**: [#1308](https://github.com/uppin/tddy-coder/pull/1308) · **Branch**: `feature/bazel-rust-2/process-tests` · **Title**: `build(bazel): run the tests that spawn child processes (#bazel-rust-2 5/19)`

## Initial Discovery

See [`./2026-12-22-bazel-rust-2-process-tests-initial-discovery.md`](./2026-12-22-bazel-rust-2-process-tests-initial-discovery.md).

## Prerequisites

Step 2b verdicts (`docs/dev/todo/` and `packages/*/docs/code-issues/`):

- [`2026-12-22-bazel-tests-tddy-task.md`](../todo/2026-12-22-bazel-tests-tddy-task.md) — ✅ RESOLVED HERE (this node closes it; `/wrap-context-docs` deletes it)
- [`2026-12-22-bazel-tests-tddy-metrics.md`](../todo/2026-12-22-bazel-tests-tddy-metrics.md) — ✅ RESOLVED HERE (this node closes it; `/wrap-context-docs` deletes it)
- [`2026-12-22-bazel-tests-tddy-metrics-store.md`](../todo/2026-12-22-bazel-tests-tddy-metrics-store.md) — ✅ RESOLVED HERE (this node closes it; `/wrap-context-docs` deletes it)
- [`2026-12-22-bazel-tests-tddy-process-capture.md`](../todo/2026-12-22-bazel-tests-tddy-process-capture.md) — ✅ RESOLVED HERE (this node closes it; `/wrap-context-docs` deletes it)
- [`2026-12-22-bazel-tests-tddy-remote-shell.md`](../todo/2026-12-22-bazel-tests-tddy-remote-shell.md) — ✅ RESOLVED HERE (this node closes it; `/wrap-context-docs` deletes it)
- [`2026-12-22-bazel-tests-tddy-sandbox-cgroups.md`](../todo/2026-12-22-bazel-tests-tddy-sandbox-cgroups.md) — ✅ RESOLVED HERE (this node closes it; `/wrap-context-docs` deletes it)
- [`2026-12-22-bazel-tests-tddy-agent-backend.md`](../todo/2026-12-22-bazel-tests-tddy-agent-backend.md) — 🔶 partly: this node closes (2 rows); the record stays for the rest
- [`2026-11-28-bazel9-feasibility.md`](../todo/2026-11-28-bazel9-feasibility.md) — informs, not resolved; nobody deletes it
- Code issues in this node's crates — **unrelated**: code-shape findings; this node adds Bazel files and changes Rust only where Bazel needs it. None is claimed by an open PR.

## Affected packages

- [`tddy-task`](../../../packages/tddy-task/)
- [`tddy-metrics`](../../../packages/tddy-metrics/)
- [`tddy-metrics-store`](../../../packages/tddy-metrics-store/)
- [`tddy-process-capture`](../../../packages/tddy-process-capture/)
- [`tddy-remote-shell`](../../../packages/tddy-remote-shell/)
- [`tddy-agent-backend`](../../../packages/tddy-agent-backend/)
- [`tddy-sandbox-cgroups`](../../../packages/tddy-sandbox-cgroups/)
- Bazel layer: `bazel/acceptance/process-tests.txt`

## Related feature documentation

- PRD: [`docs/ft/build/1-WIP/PRD-2026-12-22-bazel-rust-2-process-tests.md`](../../ft/build/1-WIP/PRD-2026-12-22-bazel-rust-2-process-tests.md) (amends [`docs/ft/build/bazel.md`](../../ft/build/bazel.md) at wrap)
- Guide: [`docs/dev/guides/bazel.md`](../guides/bazel.md) · Skill: [`migration-to-bazel`](../../../.agents/skills/migration-to-bazel/SKILL.md)

## Summary and background

The tests excluded as "spawns a child process" — `sleep`, `sh`, `kill` and stub executables — mostly run fine in Bazel's sandbox (lesson 34 found two such false positives); the ones that do not get the narrowest exception that works. Also the three Linux-only `tddy-sandbox-cgroups` files, which compile to zero tests on macOS.

Streak `#bazel-rust-2` continues `#bazel-rust` (PRs #1292–#1304): it moves the crates that wait on `tddy-service` onto Bazel, wave by wave up the `cargo metadata` graph, and burns down the tests streak 1 excluded, one cause per PR. LiveKit/webrtc and Tauri are left to a later streak (`docs/dev/todo/2026-12-22-bazel-rust-3-native-sdks.md`, written by n19).

## Responsibility

- the `BUILD.bazel` of the seven crates: the 15 tests leave `excluded_tests`
- for a test that the darwin sandbox really stops (lesson 31: `conversation_id_adapter_unit.rs` writes a `#!/bin/sh` stub into its temp dir and runs it), the narrowest exception: a `test_tags` macro option (`["no-sandbox"]` per test stem) only if a sandbox setting cannot do it; recorded with why
- `tddy-sandbox-cgroups`: on Linux its tests build their own namespaces — they get `no-sandbox` and stay Linux-only by their `#![cfg]`
- `bazel/acceptance/process-tests.txt`; the 15 `excluded` lines leave the old lists; the TODOs it closes

## Boundaries

- No git and no workspace binary (n3–n13, n4)
- No change to what any test asserts
- No crate moves onto Bazel here; no CI job; no change to `Cargo.toml`, `Cargo.lock`, `flake.nix`, `./test`, `./dev`
- Never forces a test green: a file that fails for a cause this node does not own goes back to `excluded` with that cause

## Placement

**Streak:** `#bazel-rust-2` — n5 of 19
**Unit:** standalone
**Base:** `master`
**Snapshot mode:** full — Bazel and Rust paths; `scripts/ci-web-only.ts` classifies them `full`, the worktree builds Rust normally
**Why standalone:** depends on no node of the streak, and no node depends on it

## Dependencies

None: this node depends on no other node of the streak, and is based on `master`.

## Draft PR contract

The first push of this PR — commit 2, never this PR's deliverable:

- `bazel/acceptance/process-tests.txt` with the 15 `test` labels
- the seven `BUILD.bazel` files without those `excluded_tests` entries
- Red reason, per test, from the first run: lesson 34 predicts several already pass — those are recorded as "passed on first run" and the rest carry their real failure

## Green wave

**Wave:** 1 of 7
**Greenable independently:** yes — its tests need only `master` plus its own changes
**Concurrent with:** n1 (#1306), n2 (#1307), n3, n4, n6
**Blocks:** none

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

- [ ] The re-enabled tests pass under `scripts/bazel-acceptance.sh bazel/acceptance/process-tests.txt`, without nix on `PATH`
- [ ] `scripts/bazel-acceptance.sh --all` still passes
- [ ] Every test still left out carries its real cause in its TODO; closed TODOs marked ✅ RESOLVED HERE
- [ ] Lessons recorded in the `migration-to-bazel` skill
- [ ] cargo, nix, `./test` and CI unchanged — the PR's CI run is green

## Technical changes

### State A

On `master` (or the predecessor in its stack), these crates are on Bazel with the tests below excluded or skipped and named in their TODOs.

### State B

`scripts/bazel-acceptance.sh bazel/acceptance/process-tests.txt` passes (and `--all`): the tests run under Bazel unchanged; their `excluded` lines and TODO rows are gone.

### Delta

| Crate | Tests re-enabled | Today excluded in | TODO |
|---|---|---|---|
| [`tddy-task`](../../../packages/tddy-task/) | 1: `cancellation.rs` | `bazel/acceptance/process-libs.txt` | `docs/dev/todo/2026-12-22-bazel-tests-tddy-task.md` |
| [`tddy-metrics`](../../../packages/tddy-metrics/) | 1: `process_tree.rs` | `bazel/acceptance/process-libs.txt` | `docs/dev/todo/2026-12-22-bazel-tests-tddy-metrics.md` |
| [`tddy-metrics-store`](../../../packages/tddy-metrics-store/) | 1: `session_process_metrics.rs` | `bazel/acceptance/runtime-libs.txt` | `docs/dev/todo/2026-12-22-bazel-tests-tddy-metrics-store.md` |
| [`tddy-process-capture`](../../../packages/tddy-process-capture/) | 4: `capture_budget.rs`, `linux_capture.rs`, `macos_capture.rs`, `tree_capture.rs` | `bazel/acceptance/runtime-libs.txt` | `docs/dev/todo/2026-12-22-bazel-tests-tddy-process-capture.md` |
| [`tddy-remote-shell`](../../../packages/tddy-remote-shell/) | 3: `coder_shell_acceptance.rs`, `shell_contract.rs`, `ssh_shell_acceptance.rs` (`one_ssh_spawn_site.rs` moved to n1 in pass 2: it scans sibling crates' sources) | `bazel/acceptance/runtime-libs.txt` | `docs/dev/todo/2026-12-22-bazel-tests-tddy-remote-shell.md` |
| [`tddy-agent-backend`](../../../packages/tddy-agent-backend/) | 2: `spec_headless_turn_deadline.rs`, `conversation_id_adapter_unit.rs` | `bazel/acceptance/agent-backend.txt` | `docs/dev/todo/2026-12-22-bazel-tests-tddy-agent-backend.md` |
| [`tddy-sandbox-cgroups`](../../../packages/tddy-sandbox-cgroups/) | 3: `cgroups_spawn.rs`, `jail_smoke.rs`, `stdio_piping_acceptance.rs` | `bazel/acceptance/runtime-libs.txt` | `docs/dev/todo/2026-12-22-bazel-tests-tddy-sandbox-cgroups.md` |

## Green steps

Numbered; `/green` works them in order and ticks them here and in the PR's Progress section.

1. [ ] Branch is based on `master`; run the list and record per test: pass, timeout (sandbox), or another failure.
2. [ ] For each passing test: nothing more than the BUILD change. For a sandbox timeout: confirm with `--spawn_strategy=local` (lesson 31), then the narrowest fix — a sandbox setting if one exists, else `test_tags = {"<stem>": ["no-sandbox"]}` (macro option, own commit, default empty).
3. [ ] `tddy-sandbox-cgroups`: the three files compile to zero tests on macOS (`#![cfg(target_os = "linux")]`); give them `no-sandbox` so a Linux host runs them, and say in the TODO-deletion note that macOS proves only that they compile.
4. [ ] Anything that fails for another reason goes back to `excluded` with the real cause (lesson 34).
5. [ ] `scripts/bazel-acceptance.sh bazel/acceptance/process-tests.txt`, then `--all`.
6. [ ] Remove the 15 `excluded` lines and the TODO rows; empty TODOs are ✅ RESOLVED HERE.
7. [ ] Lessons into the skill; guide § *What is not on Bazel* loses the "spawns a child process" cause.

## Testing plan

**Level:** build + test targets under Bazel, run by `scripts/bazel-acceptance.sh`. The acceptance is that the crates' **existing** tests run, unchanged, under Bazel; a Rust change (where Responsibility allows one) carries its own cargo test.
**Why this level:** the deliverable is a build; its only observable behaviour is that the targets build and the tests pass in Bazel's sandbox without nix. A cargo test cannot observe that.
**Regression:** `--all` re-runs every earlier list; CI's cargo run proves the Bazel files broke nothing in the cargo build.

## Acceptance tests

**Check:** `scripts/bazel-acceptance.sh bazel/acceptance/process-tests.txt` (exit 0), then `scripts/bazel-acceptance.sh --all`.

**Red (pass 2, 2026-12-22):** first run (lesson 34): 14 of the 15 pass as they are — `tddy-task` cancellation, `tddy-metrics` process_tree, `tddy-metrics-store` session_process_metrics, the four `tddy-process-capture` tests, three `tddy-remote-shell` tests, the three `tddy-sandbox-cgroups` tests (Linux-only bodies, empty on darwin) and `tddy-agent-backend` spec_headless_turn_deadline. **Red:** `//packages/tddy-agent-backend:test-conversation_id_adapter_unit` FAILS — the `#!/bin/sh` stub it writes into its temp dir and runs returns `TimedOut { after: 5s }` where `Ok(chat id)` / `Failed(…)` are expected (lesson 31, this node's cause). Link revised (6h): `tddy-remote-shell/tests/one_ssh_spawn_site.rs` failed with `the scan read 0 files and missed tddy-core/src/lib.rs` — it scans sibling crates' sources, which is n1's capability in the other stack; it moved to n1 (#1306) instead of joining this standalone node to that stack.

`bazel/acceptance/process-tests.txt`:

```
# build(bazel): run the tests that spawn child processes (#bazel-rust-2 5/19)
# Checked with: scripts/bazel-acceptance.sh bazel/acceptance/process-tests.txt
test  //packages/tddy-task:test-cancellation
test  //packages/tddy-metrics:test-process_tree
test  //packages/tddy-metrics-store:test-session_process_metrics
test  //packages/tddy-process-capture:test-capture_budget
test  //packages/tddy-process-capture:test-linux_capture
test  //packages/tddy-process-capture:test-macos_capture
test  //packages/tddy-process-capture:test-tree_capture
test  //packages/tddy-remote-shell:test-coder_shell_acceptance
test  //packages/tddy-remote-shell:test-shell_contract
test  //packages/tddy-remote-shell:test-ssh_shell_acceptance
test  //packages/tddy-agent-backend:test-spec_headless_turn_deadline
test  //packages/tddy-agent-backend:test-conversation_id_adapter_unit
test  //packages/tddy-sandbox-cgroups:test-cgroups_spawn
test  //packages/tddy-sandbox-cgroups:test-jail_smoke
test  //packages/tddy-sandbox-cgroups:test-stdio_piping_acceptance
```

### Excluded tests

Nothing new is excluded; a re-enabled test that fails for a cause this node does not own goes back with that cause.

## Decisions & trade-offs

- **Operator goal (2026-12-22):** all Rust code under Bazel eventually; every exclusion is backlog. Keep each change minimal: a Bazel layer plus deps nix would normally provide; restructure code only where Bazel needs it.
- **Rules carried from `#bazel-rust`:** no Bazel PR check, CI stays nix + cargo; Bazel runs on this host only; shared `--disk_cache`; never `CARGO_INCREMENTAL=0`, never `--no-verify`.
- **AFK mandate (orchestrator, 2026-12-22):** design forks take the recommended option and record it here; 6e (acceptance-list review) self-approved against these rules.
- **Acceptance = a label list.** `bazel/acceptance/<node>.txt` is the node's failing test; `scripts/bazel-acceptance.sh` checks it and `--all` re-checks every earlier list.
- **Exclusions are a grep screen until run** (lesson 34): the implementer runs every planned exclusion once and keeps only what fails.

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

- [x] Record initial discovery (`2026-12-22-bazel-rust-2-process-tests-initial-discovery.md`)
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
