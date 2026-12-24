# Changeset: Bazel for the Rust crates, streak 2 — run tddy-code-restructuring's and tddy-git-clone's remaining tests under Bazel

**Date**: 2026-12-22
**Status**: 🚧 In Progress
**Type**: Feature (build infrastructure)
**Complexity**: 4 — the largest test group (74 files + 21 in-crate), a binary, git and the toolchain's cargo and rustfmt together
**Snapshot mode:** full
**PR**: [#1324](https://github.com/uppin/tddy-coder/pull/1324) · **Branch**: `feature/bazel-rust-2/restructuring-tests` · **Title**: `build(bazel): run tddy-code-restructuring's and tddy-git-clone's remaining tests under Bazel (#bazel-rust-2 15/19)`

## Initial Discovery

See [`./2026-12-22-bazel-rust-2-restructuring-tests-initial-discovery.md`](./2026-12-22-bazel-rust-2-restructuring-tests-initial-discovery.md).

## Prerequisites

Step 2b verdicts (`docs/dev/todo/` and `packages/*/docs/code-issues/`):

- [`2026-12-22-bazel-tests-tddy-code-restructuring.md`](../todo/2026-12-22-bazel-tests-tddy-code-restructuring.md) — ⚠ NARROWED HERE (16 integration files and all 21 in-crate `runner::tidy` skips closed; 58 live `rust-analyzer` files stay excluded with proven `ServerNotFound("rust-analyzer")` cause per `## Boundaries` — `/wrap-context-docs` must **keep** this file)
- [`2026-12-22-bazel-tests-tddy-git-clone.md`](../todo/2026-12-22-bazel-tests-tddy-git-clone.md) — ✅ RESOLVED HERE (`clone_helper.rs` passes on `tddy-git-stub`; `/wrap-context-docs` deletes it)
- [`2026-11-28-bazel9-feasibility.md`](../todo/2026-11-28-bazel9-feasibility.md) — informs, not resolved; nobody deletes it
- Code issues in this node's crates — **unrelated**: code-shape findings; this node adds Bazel files and changes Rust only where Bazel needs it. None is claimed by an open PR.

## Affected packages

- [`tddy-code-restructuring`](../../../packages/tddy-code-restructuring/)
- [`tddy-git-clone`](../../../packages/tddy-git-clone/)
- Bazel layer: `bazel/acceptance/restructuring-tests.txt`

## Related feature documentation

- PRD: [`docs/ft/build/1-WIP/PRD-2026-12-22-bazel-rust-2-restructuring-tests.md`](../../ft/build/1-WIP/PRD-2026-12-22-bazel-rust-2-restructuring-tests.md) (amends [`docs/ft/build/bazel.md`](../../ft/build/bazel.md) at wrap)
- Guide: [`docs/dev/guides/bazel.md`](../guides/bazel.md) · Skill: [`migration-to-bazel`](../../../.agents/skills/migration-to-bazel/SKILL.md)

## Summary and background

`tddy-code-restructuring`'s 74 remaining test files run `fake_lsp` (n4's `test_bins`) over git repositories (the stub git, `#bazel-rust-2` n3–n13); its 21 skipped in-crate tests run `cargo` and `rustfmt`, which come from the Rust toolchain as test data (lesson 37's `CARGO` pattern, plus `RUSTFMT`). `tddy-git-clone`'s `clone_helper.rs` needs its own binary and git.

Streak `#bazel-rust-2` continues `#bazel-rust` (PRs #1292–#1304): it moves the crates that wait on `tddy-service` onto Bazel, wave by wave up the `cargo metadata` graph, and burns down the tests streak 1 excluded, one cause per PR. LiveKit/webrtc and Tauri are left to a later streak (`docs/dev/todo/2026-12-22-bazel-rust-3-native-sdks.md`, written by n19).

## Responsibility

- `packages/tddy-code-restructuring/BUILD.bazel`: the 74 files leave `excluded_tests`, the 21 names leave `unit_test_skips`; `test_bins` for `fake_lsp`; `test_data` + `test_run_env` for the toolchain's `cargo` and `rustfmt`
- `packages/tddy-git-clone/BUILD.bazel`: `clone_helper.rs` back, its binary through `test_bins`
- a Rust change only where the runfiles path or a missing tool path forces one (lesson 37's canonicalization), each with a cargo test
- `bazel/acceptance/restructuring-tests.txt`; the old `excluded` lines; both TODOs

## Boundaries

- Does not change `test_bins` or the stub git — their nodes own them; a missing stub command is raised on the stub's PR; a gap is raised with their owner
- No rust-analyzer: a test that needs a real language server (not `fake_lsp`) stays excluded with that reason
- No crate moves onto Bazel here; no CI job; no change to `Cargo.toml`, `Cargo.lock`, `flake.nix`, `./test`, `./dev`
- Never forces a test green: a file that fails for a cause this node does not own goes back to `excluded` with that cause

## Placement

**Streak:** `#bazel-rust-2` — n15 of 19
**Unit:** stack `git-seam` — position 6 of 7 (n3 · n4 · n8 · n11 · n13 · **n15** · n16)
**Base:** `feature/bazel-rust-2/git-stub-diff` (n13)
**Snapshot mode:** full — Bazel and Rust paths; `scripts/ci-web-only.ts` classifies them `full`, the worktree builds Rust normally
**Why stacked:** n4 — `test_bins` for `fake_lsp` and `tddy-git-clone`'s helper; n13 — the stub's commands up to that capability, and the `git_stub` macro option

## Dependencies

What each node this PR depends on delivers that this PR consumes. These surfaces are **theirs to create**; implementing one here collides with the PR that owns it.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n4 (#1319)` test-bins (`feature/bazel-rust-2/test-bins`) | the `test_bins` macro option (binaries as runfiles, `CARGO_BIN_EXE_*` set to them) | `test_bins` for `fake_lsp` and `tddy-git-clone`'s helper | change its `BUILD.bazel` files, its macro options or its acceptance list — ask its owner |
| `n13 (#1323)` git-stub-diff (`feature/bazel-rust-2/git-stub-diff`) | `diff`, `apply --3way`, `check-ignore`, `rev-list`, `merge-base` in `tddy-git-stub` (n16 adds merge, rebase and stash above this node) | the stub's commands up to that capability; the macro gives every test the stub since n8 (#1320) | change its `BUILD.bazel` files, its macro options or its acceptance list — ask its owner |

## Draft PR contract

The first push of this PR — commit 2, never this PR's deliverable:

- `bazel/acceptance/restructuring-tests.txt` with the 74 + 1 `test` labels and the `-unit` target
- the two `BUILD.bazel` files without those exclusions and skips
- Red reason: per test from the first run on top of n4 + n13 (missing `cargo`/`rustfmt`, a relative binary path after `current_dir`, or a sandbox denial)

## Green wave

**Wave:** 5 of 7
**Greenable independently:** once n4 (#1319), n13 (#1323) are green: its tests use their mechanisms
**Concurrent with:** n14 (#1314), n16
**Blocks:** none (n16 sits above it only because a stack is a line)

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

- [ ] The re-enabled tests pass under `scripts/bazel-acceptance.sh bazel/acceptance/restructuring-tests.txt`, without nix on `PATH` (exploratory pass via `/home/mantas/.local/bin/bazelisk --nohome_rc`: 18/18 targets, 360/360 across 20 parallel sandboxed runs; awaiting `/usr/local/bin/bazelisk` symlink for official runner gate)
- [ ] `scripts/bazel-acceptance.sh --all` still passes (awaiting `/usr/local/bin/bazelisk` symlink and `#1321`/`#1323` rebase)
- [x] Every test still left out carries its real cause in its TODO; closed TODOs marked ✅ RESOLVED HERE (58 live `rust-analyzer` files verified 58/58 `ServerNotFound("rust-analyzer")`; `tddy-git-clone` TODO closed)
- [x] Lessons recorded in the `migration-to-bazel` skill (Lesson 60)
- [x] cargo, nix, `./test` and CI unchanged — scoped cargo fmt/clippy/test green (`tddy-git-clone` 4/4; `tddy-code-restructuring` 1,172 unit + 157 integration across 18 targets)

## Technical changes

### State A

On `master` (or the predecessor in its stack), these crates are on Bazel with the tests below excluded or skipped and named in their TODOs.

### State B

`scripts/bazel-acceptance.sh bazel/acceptance/restructuring-tests.txt` passes (and `--all`): the tests run under Bazel unchanged; their `excluded` lines and TODO rows are gone.

### Delta

| Crate | Tests re-enabled | Today excluded in | TODO |
|---|---|---|---|
| [`tddy-code-restructuring`](../../../packages/tddy-code-restructuring/) | 74: `anchors_command_acceptance.rs`, `anchors_package_relative_path.rs`, `apply_code_action.rs`, `apply_compile_gate_acceptance.rs`, `apply_preflight_acceptance.rs`, `apply_tidy_acceptance.rs`, `cluster_move_acceptance.rs`, `crate_move_test_modules.rs`, `detach_method_acceptance.rs`, `escaping_types_acceptance.rs`, `every_spawn_is_recorded.rs`, `extract_facade_acceptance.rs`, `extract_method_clean_acceptance.rs`, `extract_method_control_flow_acceptance.rs`, `extract_method_guard_lift_acceptance.rs`, `extract_method_signature_acceptance.rs`, `extract_variable_acceptance.rs`, `extraction_defects_acceptance.rs`, `facade_cycle_acceptance.rs`, `impl_item_anchor_acceptance.rs`, `impl_seam_acceptance.rs`, `import_pass_acceptance.rs`, `index_health_acceptance.rs`, `inline_paths_acceptance.rs`, `item_anchor_acceptance.rs`, `language_support_acceptance.rs`, `library_returns_its_results.rs`, `live_plans_acceptance.rs`, `move_facades_acceptance.rs`, `move_fidelity_acceptance.rs`, `move_impl_members_acceptance.rs`, `move_item_acceptance.rs`, `move_item_beyond_the_basics_acceptance.rs`, `move_item_creates_module_acceptance.rs`, `move_item_into_an_existing_module_acceptance.rs`, `move_item_of_an_item_the_destination_imports_acceptance.rs`, `move_item_outside_facade_acceptance.rs`, `move_item_path_attribute_acceptance.rs`, `move_item_paths_acceptance.rs`, `move_module_to_crate_acceptance.rs`, `move_paths_acceptance.rs`, `move_to_crate_widening_acceptance.rs`, `multi_seam_extract_acceptance.rs`, `nested_module_move_acceptance.rs`, `plan_store_acceptance.rs`, `plan_store_resume_acceptance.rs`, `prelude_shadow_acceptance.rs`, `read_fields_through_acceptance.rs`, `read_fields_through_plan_lines.rs`, `relative_visibility_acceptance.rs`, `rename_cross_file_acceptance.rs`, `reparent_module_acceptance.rs`, `reparent_module_beyond_the_basics_acceptance.rs`, `reparent_module_through_the_old_parents_import_acceptance.rs`, `repoint_call_acceptance.rs`, `repoint_call_plan_acceptance.rs`, `repoint_facade_imports_acceptance.rs`, `repoint_facade_imports_live_acceptance.rs`, `retarget_impl_acceptance.rs`, `retarget_impl_delegator_acceptance.rs`, `retarget_impl_plan_lines.rs`, `same_crate_deep_check_acceptance.rs`, `same_crate_widening_acceptance.rs`, `sibling_module_paths_acceptance.rs`, `signature_assists_acceptance.rs`, `signature_rewrites_acceptance.rs`, `spawn_record_acceptance.rs`, `static_check_item_anchors.rs`, `test_module_reference_acceptance.rs`, `transactional_groups_acceptance.rs`, `unlinked_file_acceptance.rs`, `verify_by_support.rs`, `wait_heartbeat_acceptance.rs`, `workspace_root_acceptance.rs` | `bazel/acceptance/restructure-git.txt` | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| [`tddy-git-clone`](../../../packages/tddy-git-clone/) | 1: `clone_helper.rs` | `bazel/acceptance/process-libs.txt` | `docs/dev/todo/2026-12-22-bazel-tests-tddy-git-clone.md` |
| `tddy-code-restructuring` (in-crate) | 21 `runner::tidy` tests (`unit_test_skips`) | `packages/tddy-code-restructuring/BUILD.bazel` | same |

## Green steps

Numbered; `/green` works them in order and ticks them here and in the PR's Progress section.

1. [x] Rebase onto the stub-diff node (`/pr-stack-rebase`; rebased onto `#1323` `f70e3e67e`). All `tddy-code-restructuring` fixture helpers already used `tddy_workspace_bins::git_stub::command()`; moved `tddy-git-clone/tests/clone_helper.rs` from host `the_git_on_path()` to `tddy_workspace_bins::git_stub::program()`.
2. [x] Toolchain tools: `runner::tidy`, `runner::tidy::format`, and `runner::compile_gate` spawn `cargo` and `rustfmt` by name on `PATH`. Wired the 5 `@rules_rust//rust/toolchain:current_*_files` targets into `test_data` + `TDDY_TOOLCHAIN_{CARGO,RUSTC,RUSTFMT}` in `test_run_env` (matching `#1338` with `FIXME(#1338)` to collapse to `test_toolchain = True` once `git-seam` rebases onto `master`) and added test-only `ensure_toolchain_on_path()` helpers in `src/runner/tidy.rs` (with unit tests) and `tests/harness/mod.rs`.
3. [x] Run the `-unit` target without the 21 skips: all 1,172 unit tests pass (20/20 parallel sandboxed runs).
4. [x] Ran all 74 files under Bazel: 8 passed as-is, 8 passed after wrapping the 6 remaining `CARGO_BIN_EXE_fake_lsp` sites in `tddy_workspace_bins::absolute_program`, wiring the toolchain, and adding Bazel's `bin-tddy-git-stub` name to `spawn_record/redact.rs` (with unit test) and `spawn_record_acceptance.rs`. All 16 + `-unit` passed 20/20 parallel sandboxed runs (0 flakes).
5. [x] `tddy-git-clone`: added `test_bins = {"tddy-git-clone": ":tddy-git-clone"}`, wrapped `CARGO_BIN_EXE_tddy-git-clone` in `absolute_program`, switched `--git` to `git_stub::program()`; `test-clone_helper` passed 20/20 parallel sandboxed runs.
6. [x] Verified all 58 remaining `tddy-code-restructuring` files after fixes: 58/58 failed exclusively with `ServerNotFound("rust-analyzer: No such file or directory (os error 2)")`. Returned them to `excluded_tests` with narrowed TODO (`docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md`).
7. [ ] `scripts/bazel-acceptance.sh bazel/acceptance/restructuring-tests.txt`, then `--all` (exploratory `bazelisk` run: 18/18 passed 20/20 = 360/360; official `scripts/bazel-acceptance.sh` run pending `/usr/local/bin/bazelisk` symlink and `#1323` rebase).
8. [x] Removed the 16 re-enabled `excluded` lines from `bazel/acceptance/restructure-git.txt` and `clone_helper.rs` from `bazel/acceptance/process-libs.txt`; narrowed `2026-12-22-bazel-tests-tddy-code-restructuring.md` to the 58 live `rust-analyzer` files; kept `2026-12-22-bazel-tests-tddy-git-clone.md` marked `✅ RESOLVED HERE`.
9. [x] Recorded Lesson 60 in `.agents/skills/migration-to-bazel/SKILL.md`.

## Testing plan

**Level:** build + test targets under Bazel, run by `scripts/bazel-acceptance.sh`. The acceptance is that the crates' **existing** tests run, unchanged, under Bazel; a Rust change (where Responsibility allows one) carries its own cargo test.
**Why this level:** the deliverable is a build; its only observable behaviour is that the targets build and the tests pass in Bazel's sandbox without nix. A cargo test cannot observe that.
**Regression:** `--all` re-runs every earlier list; CI's cargo run proves the Bazel files broke nothing in the cargo build.

## Acceptance tests

**Check:** `scripts/bazel-acceptance.sh bazel/acceptance/restructuring-tests.txt` (exit 0), then `scripts/bazel-acceptance.sh --all`.

**Red (pass 2, 2026-12-22):** `scripts/bazel-acceptance.sh bazel/acceptance/restructuring-tests.txt` exits 1: none of the 75 integration-test targets compiles — `environment variable CARGO_BIN_EXE_fake_lsp not defined at compile time` in the shared `tests/harness/mod.rs` (and `CARGO_BIN_EXE_tddy-git-clone` in `tddy-git-clone`'s `clone_helper`), the `test_bins` mechanism #1319 owns. Run alone, `tddy-code-restructuring-unit` (its 21 `unit_test_skips` removed) FAILS: 1149 passed, 21 failed with `rustfmt runs: Io(NotFound)` / `the tidy runs: Io(NotFound)` — this node's own cause, the toolchain's `rustfmt` and `cargo` missing from the test's data.

`bazel/acceptance/restructuring-tests.txt`:

```
# build(bazel): run tddy-code-restructuring's and tddy-git-clone's remaining tests under Bazel (#bazel-rust-2 15/19)
# Checked with: scripts/bazel-acceptance.sh bazel/acceptance/restructuring-tests.txt
test  //packages/tddy-code-restructuring:tddy-code-restructuring-unit
test  //packages/tddy-code-restructuring:test-anchors_command_acceptance
test  //packages/tddy-code-restructuring:test-anchors_package_relative_path
test  //packages/tddy-code-restructuring:test-apply_code_action
test  //packages/tddy-code-restructuring:test-apply_compile_gate_acceptance
test  //packages/tddy-code-restructuring:test-apply_preflight_acceptance
test  //packages/tddy-code-restructuring:test-apply_tidy_acceptance
test  //packages/tddy-code-restructuring:test-cluster_move_acceptance
test  //packages/tddy-code-restructuring:test-crate_move_test_modules
test  //packages/tddy-code-restructuring:test-detach_method_acceptance
test  //packages/tddy-code-restructuring:test-escaping_types_acceptance
test  //packages/tddy-code-restructuring:test-every_spawn_is_recorded
test  //packages/tddy-code-restructuring:test-extract_facade_acceptance
test  //packages/tddy-code-restructuring:test-extract_method_clean_acceptance
test  //packages/tddy-code-restructuring:test-extract_method_control_flow_acceptance
test  //packages/tddy-code-restructuring:test-extract_method_guard_lift_acceptance
test  //packages/tddy-code-restructuring:test-extract_method_signature_acceptance
test  //packages/tddy-code-restructuring:test-extract_variable_acceptance
test  //packages/tddy-code-restructuring:test-extraction_defects_acceptance
test  //packages/tddy-code-restructuring:test-facade_cycle_acceptance
test  //packages/tddy-code-restructuring:test-impl_item_anchor_acceptance
test  //packages/tddy-code-restructuring:test-impl_seam_acceptance
test  //packages/tddy-code-restructuring:test-import_pass_acceptance
test  //packages/tddy-code-restructuring:test-index_health_acceptance
test  //packages/tddy-code-restructuring:test-inline_paths_acceptance
test  //packages/tddy-code-restructuring:test-item_anchor_acceptance
test  //packages/tddy-code-restructuring:test-language_support_acceptance
test  //packages/tddy-code-restructuring:test-library_returns_its_results
test  //packages/tddy-code-restructuring:test-live_plans_acceptance
test  //packages/tddy-code-restructuring:test-move_facades_acceptance
test  //packages/tddy-code-restructuring:test-move_fidelity_acceptance
test  //packages/tddy-code-restructuring:test-move_impl_members_acceptance
test  //packages/tddy-code-restructuring:test-move_item_acceptance
test  //packages/tddy-code-restructuring:test-move_item_beyond_the_basics_acceptance
test  //packages/tddy-code-restructuring:test-move_item_creates_module_acceptance
test  //packages/tddy-code-restructuring:test-move_item_into_an_existing_module_acceptance
test  //packages/tddy-code-restructuring:test-move_item_of_an_item_the_destination_imports_acceptance
test  //packages/tddy-code-restructuring:test-move_item_outside_facade_acceptance
test  //packages/tddy-code-restructuring:test-move_item_path_attribute_acceptance
test  //packages/tddy-code-restructuring:test-move_item_paths_acceptance
test  //packages/tddy-code-restructuring:test-move_module_to_crate_acceptance
test  //packages/tddy-code-restructuring:test-move_paths_acceptance
test  //packages/tddy-code-restructuring:test-move_to_crate_widening_acceptance
test  //packages/tddy-code-restructuring:test-multi_seam_extract_acceptance
test  //packages/tddy-code-restructuring:test-nested_module_move_acceptance
test  //packages/tddy-code-restructuring:test-plan_store_acceptance
test  //packages/tddy-code-restructuring:test-plan_store_resume_acceptance
test  //packages/tddy-code-restructuring:test-prelude_shadow_acceptance
test  //packages/tddy-code-restructuring:test-read_fields_through_acceptance
test  //packages/tddy-code-restructuring:test-read_fields_through_plan_lines
test  //packages/tddy-code-restructuring:test-relative_visibility_acceptance
test  //packages/tddy-code-restructuring:test-rename_cross_file_acceptance
test  //packages/tddy-code-restructuring:test-reparent_module_acceptance
test  //packages/tddy-code-restructuring:test-reparent_module_beyond_the_basics_acceptance
test  //packages/tddy-code-restructuring:test-reparent_module_through_the_old_parents_import_acceptance
test  //packages/tddy-code-restructuring:test-repoint_call_acceptance
test  //packages/tddy-code-restructuring:test-repoint_call_plan_acceptance
test  //packages/tddy-code-restructuring:test-repoint_facade_imports_acceptance
test  //packages/tddy-code-restructuring:test-repoint_facade_imports_live_acceptance
test  //packages/tddy-code-restructuring:test-retarget_impl_acceptance
test  //packages/tddy-code-restructuring:test-retarget_impl_delegator_acceptance
test  //packages/tddy-code-restructuring:test-retarget_impl_plan_lines
test  //packages/tddy-code-restructuring:test-same_crate_deep_check_acceptance
test  //packages/tddy-code-restructuring:test-same_crate_widening_acceptance
test  //packages/tddy-code-restructuring:test-sibling_module_paths_acceptance
test  //packages/tddy-code-restructuring:test-signature_assists_acceptance
test  //packages/tddy-code-restructuring:test-signature_rewrites_acceptance
test  //packages/tddy-code-restructuring:test-spawn_record_acceptance
test  //packages/tddy-code-restructuring:test-static_check_item_anchors
test  //packages/tddy-code-restructuring:test-test_module_reference_acceptance
test  //packages/tddy-code-restructuring:test-transactional_groups_acceptance
test  //packages/tddy-code-restructuring:test-unlinked_file_acceptance
test  //packages/tddy-code-restructuring:test-verify_by_support
test  //packages/tddy-code-restructuring:test-wait_heartbeat_acceptance
test  //packages/tddy-code-restructuring:test-workspace_root_acceptance
test  //packages/tddy-git-clone:test-clone_helper
```

### Excluded tests

Nothing new is excluded; a re-enabled test that fails for a cause this node does not own goes back with that cause.

### Links revised in pass 2

- **Every integration test waits on #1319 (test-bins) first**: the shared `tests/harness/mod.rs` reads `env!("CARGO_BIN_EXE_fake_lsp")` (69 of the 75 errors; `tddy-git-clone`'s `clone_helper` reads `CARGO_BIN_EXE_tddy-git-clone`), so no test target compiles until #1319's `test_bins` exists. That was already a behaviour need (n4 ⇐) and an ancestor; it is now confirmed to be the *first* cause for all 75, so the per-test causes this node owns appear only once #1319 is green. No edge moves.
- **The unit target shows this node's own cause today**: 1149 pass and 21 fail, all with `rustfmt runs` / `the tidy runs: Io(NotFound)` — the toolchain's `rustfmt` and `cargo` are not test data. The fix is the toolchain-as-`test_data` pattern `tddy-testing-commons` already uses for `CARGO` (lesson 37).

## Decisions & trade-offs

- **Operator goal (2026-12-22):** all Rust code under Bazel eventually; every exclusion is backlog. Keep each change minimal: a Bazel layer plus deps nix would normally provide; restructure code only where Bazel needs it.
- **Rules carried from `#bazel-rust`:** no Bazel PR check, CI stays nix + cargo; Bazel runs on this host only; shared `--disk_cache`; never `CARGO_INCREMENTAL=0`, never `--no-verify`.
- **AFK mandate (orchestrator, 2026-12-22):** design forks take the recommended option and record it here; 6e (acceptance-list review) self-approved against these rules.
- **Acceptance = a label list.** `bazel/acceptance/<node>.txt` is the node's failing test; `scripts/bazel-acceptance.sh` checks it and `--all` re-checks every earlier list.
- **Exclusions are a grep screen until run** (lesson 34): the implementer runs every planned exclusion once and keeps only what fails.
- **Stub git, not host or hermetic git (operator decision, 2026-12-22, relayed by the orchestrator as `m-53cc8eb8`).** Tests run against `tddy-git-stub`, our own Rust binary implementing the git CLI contract our code and tests rely on, failing loudly on anything outside it, with no fallback to real git. The executable is overridable by `TDDY_GIT_BIN` at one resolution point (`tddy-git-exec`). The planning probe (two of `tddy-git`'s three excluded tests passed with host `/usr/bin/git` in the darwin sandbox) is kept as evidence in the discovery, not as the route.
- **Cut by capability**: resolution point (n3) → local repositories and worktrees (n8) → local-path remotes (n11) → diffs, patches, ignore rules, history queries (n13). Each node re-enables exactly the tests its capability completes; the stub's refusal names the missing command, so the classification checks itself. The planning screen put worktrees with the local repository (one test needed them alone).
- **Pending with the operator (D1–D3, asked 2026-12-22; recommendations applied until answered):** D1 — only Bazel sets `TDDY_GIT_BIN`, cargo keeps real git, so the same tests check the stub against git continuously; D2 — the variable is `TDDY_GIT_BIN` (like `TDDY_INDEX_DAEMON_BIN`); D3 — two new workspace crates (`tddy-git-exec`, `tddy-git-stub`), no new external dependency (`sha1`, `hex` are already in `Cargo.lock`).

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

- [x] Record initial discovery (`2026-12-22-bazel-rust-2-restructuring-tests-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests (self-approved under the AFK mandate, orchestrator 2026-12-22)
- [x] TDD Red — write failing unit/integration tests (n/a: a Bazel-layer node; its acceptance list is its red)
- [x] TDD Green — implement with quality code
- [x] Update documentation with progress
- [x] Repeat Red→Green→Update cycle until feature complete
- [ ] Run the touched packages' Bazel lists and cargo tests (`./test -p {package}` where Rust changed) — verify 100% pass (scoped cargo tests passed; awaiting `scripts/bazel-acceptance.sh` gate after `#1323` rebase + `/usr/local/bin/bazelisk` symlink)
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
- [x] Linting and formatting (`cargo clippy -p tddy-code-restructuring -p tddy-git-clone --tests -- -D warnings`, `cargo fmt --all --check`)
- [ ] USER REVIEW — scope developed, every gap approved: ready to wrap
