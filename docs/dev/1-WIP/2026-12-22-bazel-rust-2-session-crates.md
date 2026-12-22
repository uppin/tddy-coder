# Changeset: Bazel for the Rust crates, streak 2 — build daemon-sandbox, session-activity and the other session crates with Bazel

**Date**: 2026-12-22
**Status**: 🚧 In Progress
**Type**: Feature (build infrastructure)
**Complexity**: 4 — seven crates, a tests-only package the macro cannot express yet, 63 predicted exclusions
**Snapshot mode:** full
**PR**: [#1315](https://github.com/uppin/tddy-coder/pull/1315) · **Branch**: `feature/bazel-rust-2/session-crates` · **Title**: `build(bazel): build daemon-sandbox, session-activity and the other session crates with Bazel (#bazel-rust-2 17/19)`

## Initial Discovery

See [`./2026-12-22-bazel-rust-2-session-crates-initial-discovery.md`](./2026-12-22-bazel-rust-2-session-crates-initial-discovery.md).

## Prerequisites

Step 2b verdicts (`docs/dev/todo/` and `packages/*/docs/code-issues/`):

- [`2026-11-28-bazel9-feasibility.md`](../todo/2026-11-28-bazel9-feasibility.md) — informs, not resolved; nobody deletes it
- Code issues in this node's crates — **unrelated**: code-shape findings; this node adds Bazel files and changes Rust only where Bazel needs it. None is claimed by an open PR.

## Affected packages

- [`tddy-daemon-sandbox`](../../../packages/tddy-daemon-sandbox/)
- [`tddy-session-files`](../../../packages/tddy-session-files/)
- [`tddy-integration-tests`](../../../packages/tddy-integration-tests/)
- [`tddy-bsp`](../../../packages/tddy-bsp/)
- [`tddy-demo-runner`](../../../packages/tddy-demo-runner/)
- [`tddy-session-activity`](../../../packages/tddy-session-activity/)
- [`tddy-session-agents`](../../../packages/tddy-session-agents/)
- Bazel layer: `bazel/rust.bzl`, `bazel/acceptance/session-crates.txt`, root `BUILD.bazel`

## Related feature documentation

- PRD: [`docs/ft/build/1-WIP/PRD-2026-12-22-bazel-rust-2-session-crates.md`](../../ft/build/1-WIP/PRD-2026-12-22-bazel-rust-2-session-crates.md) (amends [`docs/ft/build/bazel.md`](../../ft/build/bazel.md) at wrap)
- Guide: [`docs/dev/guides/bazel.md`](../guides/bazel.md) · Skill: [`migration-to-bazel`](../../../.agents/skills/migration-to-bazel/SKILL.md)

## Summary and background

`daemon-sandbox`, `session-files`, `integration-tests` (a package with only `tests/`, no lib and no bin), `bsp`, `demo-runner`, `session-activity`, `session-agents`.

Streak `#bazel-rust-2` continues `#bazel-rust` (PRs #1292–#1304): it moves the crates that wait on `tddy-service` onto Bazel, wave by wave up the `cargo metadata` graph, and burns down the tests streak 1 excluded, one cause per PR. LiveKit/webrtc and Tauri are left to a later streak (`docs/dev/todo/2026-12-22-bazel-rust-3-native-sdks.md`, written by n19).

## Responsibility

- `packages/tddy-daemon-sandbox/BUILD.bazel`
- `packages/tddy-session-files/BUILD.bazel`
- `packages/tddy-integration-tests/BUILD.bazel`
- `packages/tddy-bsp/BUILD.bazel`
- `packages/tddy-demo-runner/BUILD.bazel`
- `packages/tddy-session-activity/BUILD.bazel`
- `packages/tddy-session-agents/BUILD.bazel`
- `bazel/rust.bzl` — `lib = False` with no `bins` — a tests-only package (`tddy-integration-tests`): only `test-<stem>` targets, no `-unit`; today the macro fails on it
- `bazel/acceptance/session-crates.txt` — this node's acceptance list
- one TODO per crate with excluded tests (`docs/dev/todo/2026-12-22-bazel-tests-<crate>.md`)
- its crates' entries in `//:cargo-files-off-bazel` (removed) and in the satellite tests' `test_data` (added) — n1's rule
- the rows of its crates in the cause TODOs (`2026-12-22-bazel-*.md`)

## Boundaries

- No `BUILD.bazel` for a crate outside this node, and no change to another node's `BUILD.bazel` beyond re-enabling a test that this node's crates unblock (lesson 38)
- Macro changes only for the options listed under Responsibility, each its own commit with defaults that keep existing callers unchanged
- No Rust change except a path lookup Bazel really needs (`CARGO_MANIFEST_DIR`, `include_str!`) or what Responsibility names, each kept cargo-green with a cargo test
- No CI job; no change to `Cargo.toml`, `Cargo.lock`, `flake.nix`, `./test` or `./dev`
- No test that runs git, a workspace binary, a sandbox or docker unless it passes as is — the mechanisms are `#bazel-rust-2` n4 (binaries), n3–n16 (stub git) and n5 (processes), in other units; such tests are `excluded` with a TODO naming the node that closes them

## Placement

**Streak:** `#bazel-rust-2` — n17 of 19
**Unit:** stack `sibling-sources` — position 8 of 10 (n1 · n2 · n7 · n9 · n10 · n12 · n14 · **n17** · n18 · n19)
**Base:** `feature/bazel-rust-2/vm-libs` (n14)
**Snapshot mode:** full — Bazel and Rust paths; `scripts/ci-web-only.ts` classifies them `full`, the worktree builds Rust normally
**Why stacked:** n14 — its crates depend on these targets (a behaviour need: they must build first); n10 — its crates depend on these targets (a behaviour need: they must build first); n12 — its crates depend on these targets (a behaviour need: they must build first); n1 — its crates leave `//:cargo-files-off-bazel` and their `-cargo-files` join the satellite tests' `test_data`

## Dependencies

What each node this PR depends on delivers that this PR consumes. These surfaces are **theirs to create**; implementing one here collides with the PR that owns it.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n14 (#1314)` vm-libs (`feature/bazel-rust-2/vm-libs`) | Bazel targets for `tddy-build-qemu`, `tddy-build-buildroot`, `tddy-sandbox-qemu`, `tddy-vm`, `tddy-vm-build`, `tddy-vm-testkit` | its crates depend on these targets (a behaviour need: they must build first) | change its `BUILD.bazel` files, its macro options or its acceptance list — ask its owner |
| `n10 (#1312)` workflow-recipes (`feature/bazel-rust-2/workflow-recipes`) | Bazel targets for `tddy-workflow-recipes` | its crates depend on these targets (a behaviour need: they must build first) | change its `BUILD.bazel` files, its macro options or its acceptance list — ask its owner |
| `n12 (#1313)` sandbox-runner (`feature/bazel-rust-2/sandbox-runner`) | Bazel targets for `tddy-model-registry`, `tddy-sandbox-runner`, `tddy-screen-sharing`, `tddy-sandbox-darwin`, `tddy-sandbox-testkit` | its crates depend on these targets (a behaviour need: they must build first) | change its `BUILD.bazel` files, its macro options or its acceptance list — ask its owner |
| `n1 (#1306)` sibling-sources (`feature/bazel-rust-2/sibling-sources`) | `<name>-cargo-files` per crate, `//:cargo-files-off-bazel`, the satellite tests' `test_data` | its crates leave `//:cargo-files-off-bazel` and their `-cargo-files` join the satellite tests' `test_data` | change its `BUILD.bazel` files, its macro options or its acceptance list — ask its owner |

## Draft PR contract

The first push of this PR — commit 2, never this PR's deliverable:

- `bazel/acceptance/session-crates.txt`, the acceptance list below
- the TODO of every crate whose tests the list marks `excluded`, so the runner's `excluded` check passes and the only failure is the missing targets
- Red reason: the listed packages have no `BUILD.bazel`, so every label is unknown (`no such package`). `/green` adds the Bazel files in this same PR until the list passes.

## Green wave

**Wave:** 6 of 7
**Greenable independently:** once n14 (#1314), n10 (#1312), n12 (#1313) are green: `bazel build` of this node's targets needs theirs (a behaviour need, not only a surface)
**Concurrent with:** none
**Blocks:** n18, n19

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

- [ ] Bazel targets for `tddy-daemon-sandbox`, `tddy-session-files`, `tddy-integration-tests`, `tddy-bsp`, `tddy-demo-runner`, `tddy-session-activity`, `tddy-session-agents` through `tddy_rust_crate`, features as cargo resolves them
- [ ] `bazel/acceptance/session-crates.txt` passes with `scripts/bazel-acceptance.sh`, without nix on `PATH`
- [ ] `scripts/bazel-acceptance.sh --all` still passes (no earlier list regressed)
- [ ] Every excluded test recorded in its crate's TODO with the reason it failed when run
- [ ] Lessons recorded in the `migration-to-bazel` skill
- [ ] cargo, nix, `./test` and CI unchanged — the PR's CI run is green

## Technical changes

### State A

After n14: Bazel builds and tests every crate of the earlier nodes. This node's crates have no `BUILD.bazel`; they are in `//:cargo-files-off-bazel`.

### State B

`scripts/bazel-acceptance.sh bazel/acceptance/session-crates.txt` passes (and `--all`): every crate below builds under Bazel, every planned test target is green, every excluded test is recorded in a TODO with the cause it failed for.

### Delta

| Crate | Targets | In-crate tests | `tests/*.rs` | Features (cargo-resolved) | Workspace deps (normal · build) | Build script |
|---|---|---|---|---|---|---|
| [`tddy-daemon-sandbox`](../../../packages/tddy-daemon-sandbox/) | lib | 53 (`unit_tests = False`: tddy-tools) | 18 | — | `tddy-actions`, `tddy-build`, `tddy-core`, `tddy-daemon-kernel`, `tddy-fs`, `tddy-rpc`, `tddy-sandbox`, `tddy-sandbox-cgroups`, `tddy-sandbox-darwin`, `tddy-sandbox-qemu`, `tddy-sandbox-recipes`, `tddy-sandbox-runner`, `tddy-service`, `tddy-stdio`, `tddy-subagent-worktree`, `tddy-task`, `tddy-tool-engine` | — |
| [`tddy-session-files`](../../../packages/tddy-session-files/) | lib | 88 (`unit_tests = False`: tddy-livekit) | 9 | — | `tddy-core`, `tddy-daemon-kernel`, `tddy-fs`, `tddy-host-service`, `tddy-rpc`, `tddy-sandbox`, `tddy-service`, `tddy-work-queue`, `tddy-workflow`, `tddy-workflow-recipes`, `tddy-worktree-service` | — |
| [`tddy-integration-tests`](../../../packages/tddy-integration-tests/) | tests only | 0 | 59 | — | `tddy-core`, `tddy-daemon-auth`, `tddy-rpc`, `tddy-sandbox-fixtures`, `tddy-stdio`, `tddy-testing-commons`, `tddy-workflow`, `tddy-workflow-recipes` | — |
| [`tddy-bsp`](../../../packages/tddy-bsp/) | lib | 7 | 2 | — | `tddy-actions`, `tddy-build`, `tddy-build-buildroot`, `tddy-build-docker`, `tddy-build-qemu`, `tddy-build-rust`, `tddy-build-typescript`, `tddy-core`, `tddy-daemon-sandbox`, `tddy-rpc`, `tddy-service`, `tddy-session-catalog`, `tddy-task` | — |
| [`tddy-demo-runner`](../../../packages/tddy-demo-runner/) | lib | 0 | 3 | — | `tddy-vm`, `tddy-workflow-recipes` | — |
| [`tddy-session-activity`](../../../packages/tddy-session-activity/) | lib | 127 | 51 | — | `tddy-changeset`, `tddy-coding-agent-specs`, `tddy-core`, `tddy-daemon-extensions`, `tddy-daemon-kernel`, `tddy-daemon-sandbox`, `tddy-discovery`, `tddy-fs`, `tddy-github`, `tddy-projects`, `tddy-rpc`, `tddy-service`, `tddy-session-files`, `tddy-tool-engine`, `tddy-usage`, `tddy-worktree-service` | — |
| [`tddy-session-agents`](../../../packages/tddy-session-agents/) | lib | 63 | 13 | — | `tddy-agent-backend`, `tddy-coding-agent-specs`, `tddy-coding-subagent`, `tddy-core`, `tddy-daemon-extensions`, `tddy-daemon-kernel`, `tddy-discovery`, `tddy-fs`, `tddy-github`, `tddy-host-service`, `tddy-model-registry`, `tddy-projects`, `tddy-room-client`, `tddy-rpc`, `tddy-service`, `tddy-session-files`, `tddy-session-sync`, `tddy-subagent-worktree`, `tddy-usage`, `tddy-worktree-service` | — |

## Green steps

Numbered; `/green` works them in order and ticks them here and in the PR's Progress section.

1. [ ] Rebase onto `feature/bazel-rust-2/vm-libs` (`/pr-stack-rebase`) and check the predecessor is green there: `scripts/bazel-acceptance.sh bazel/acceptance/vm-libs.txt`. Then run this node's list: every label is unknown (`no such package`) — the red the contract promised.
2. [ ] Macro options this node owns, own commit, defaults keep every existing caller unchanged (`--all` stays green): `lib = False` with no `bins` — a tests-only package (`tddy-integration-tests`): only `test-<stem>` targets, no `-unit`; today the macro fails on it.
3. [ ] Write one `packages/<crate>/BUILD.bazel` per crate (`tddy_rust_crate`): workspace deps by label from the Delta table, `crate_features` from `cargo metadata`'s resolve graph (lesson 15; a self dev-dependency with features counts, lesson 20), `bins` / `alias` for binaries (lessons 25, 28), `unit_tests = False` where the Delta table says so (lesson 29). Order: dependencies first, `tddy-daemon-sandbox` → `tddy-session-files` → `tddy-integration-tests` → `tddy-bsp` → `tddy-demo-runner` → `tddy-session-activity` → `tddy-session-agents`.
4. [ ] Macro, own commit: allow `lib = False, bins = {}` for a tests-only package (integration tests link the package's dependencies directly). Existing callers unchanged.
5. [ ] Take every planned `excluded_tests` entry out, run the list once, and put back only the files that fail (lesson 34); tell a sandbox cause from a build cause with `--spawn_strategy=local` (lesson 31). An in-crate test that needs a host tool is skipped by full name (`unit_test_skips`, lesson 24). Rewrite each crate's TODO to the final set and its real causes.
6. [ ] A third-party build script that fails: a `crate.annotation` in `MODULE.bazel` only after it actually failed (lesson 19); more than an annotation → exclude the crate, write its TODO and tell the orchestrator at once (skill rule).
7. [ ] Diff `bazel query 'kind(rust_test, //packages/<crate>:all)'` against the list's `test` lines for every crate, and add the zero-test `-unit` targets the screen missed (lessons 27, 28).
8. [ ] Negative control on one crate with an `fs_port.rs` guard: plant `std::fs::read("x")` in its `src/lib.rs`, run `test-fs_port`, expect a failure naming the line, restore (lesson 13).
9. [ ] n1's rule: these crates leave `//:cargo-files-off-bazel` and their `-cargo-files` join the satellite tests' `test_data` (`packages/tddy-daemon-extensions/BUILD.bazel`); `test //packages/tddy-daemon-extensions:test-livekit_is_a_satellite` stays green.
10. [ ] Re-enable what these crates unblock (lesson 38): `grep -rn 'excluded crate tddy-daemon-sandbox\|excluded crate tddy-session-files\|excluded crate tddy-integration-tests …' docs/dev/todo` (every crate of this node), and `unit_tests = False` crates whose blocker is now on Bazel; move each back and add it to this node's list.
11. [ ] `scripts/bazel-acceptance.sh bazel/acceptance/session-crates.txt`, then `scripts/bazel-acceptance.sh --all`.
12. [ ] Update the cause TODOs (`2026-12-22-bazel-protobuf-codegen-build-scripts.md` and the others naming these crates): drop the rows of the crates now on Bazel; a record with no row left is ✅ RESOLVED HERE.
13. [ ] Record every lesson in the skill (§ Lessons learned, newest last, with this PR's number); the guide's *What is not on Bazel* and `docs/ft/build/bazel.md`'s status line are updated at wrap.
14. [ ] Commit, push (`git push origin HEAD`); CI's cargo run is the proof nothing in cargo broke.

## Testing plan

**Level:** build + test targets under Bazel, run by `scripts/bazel-acceptance.sh`. The acceptance is that the crates' **existing** tests run, unchanged, under Bazel; a Rust change (where Responsibility allows one) carries its own cargo test.
**Why this level:** the deliverable is a build; its only observable behaviour is that the targets build and the tests pass in Bazel's sandbox without nix. A cargo test cannot observe that.
**Regression:** `--all` re-runs every earlier list; CI's cargo run proves the Bazel files broke nothing in the cargo build.

## Acceptance tests

**Check:** `scripts/bazel-acceptance.sh bazel/acceptance/session-crates.txt` (exit 0), then `scripts/bazel-acceptance.sh --all`.

**Red (pass 2, 2026-12-22):** `scripts/bazel-acceptance.sh bazel/acceptance/session-crates.txt` exits 1: every label of the 7 packages without a `BUILD.bazel` is `no such package`; the runner's `excluded` check passes against the crates' TODO files (6 written or extended), so the missing targets are the only failure.

`bazel/acceptance/session-crates.txt`:

```
# build(bazel): build daemon-sandbox, session-activity and the other session crates with Bazel (#bazel-rust-2 17/19)
# Checked with: scripts/bazel-acceptance.sh bazel/acceptance/session-crates.txt
build //packages/tddy-daemon-sandbox:tddy-daemon-sandbox
test  //packages/tddy-daemon-sandbox:test-action_service_acceptance
test  //packages/tddy-daemon-sandbox:test-fs_port
test  //packages/tddy-daemon-sandbox:test-jail_terminal_snapshot_acceptance
test  //packages/tddy-daemon-sandbox:test-task_service_log_acceptance
test  //packages/tddy-daemon-sandbox:test-task_service_peer_cancel
test  //packages/tddy-daemon-sandbox:test-tool_catalog_sync
excluded packages/tddy-daemon-sandbox/tests/action_sandbox_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-daemon-sandbox.md
excluded packages/tddy-daemon-sandbox/tests/declared_tools_workspace_jail_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-daemon-sandbox.md
excluded packages/tddy-daemon-sandbox/tests/hermetic_build_action_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-daemon-sandbox.md
excluded packages/tddy-daemon-sandbox/tests/jail_main_recording.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-daemon-sandbox.md
excluded packages/tddy-daemon-sandbox/tests/sandbox_app_dependency_reverses.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-daemon-sandbox.md
excluded packages/tddy-daemon-sandbox/tests/sandbox_runner_inspect.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-daemon-sandbox.md
excluded packages/tddy-daemon-sandbox/tests/sandbox_runner_spawn_smoke.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-daemon-sandbox.md
excluded packages/tddy-daemon-sandbox/tests/sandbox_runner_stdio_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-daemon-sandbox.md
excluded packages/tddy-daemon-sandbox/tests/sandbox_session_stdio_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-daemon-sandbox.md
excluded packages/tddy-daemon-sandbox/tests/sandbox_stdio_seatbelt_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-daemon-sandbox.md
excluded packages/tddy-daemon-sandbox/tests/tool_egress_allowlist_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-daemon-sandbox.md
excluded packages/tddy-daemon-sandbox/tests/workspace_tool_sandbox_plan_unit.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-daemon-sandbox.md
build //packages/tddy-session-files:tddy-session-files
test  //packages/tddy-session-files:test-context_read_deadline_acceptance
test  //packages/tddy-session-files:test-fs_port
test  //packages/tddy-session-files:test-opencode_context_files
test  //packages/tddy-session-files:test-pr_stack_child_doc_attachment_acceptance
test  //packages/tddy-session-files:test-pr_stack_context_docs_acceptance
test  //packages/tddy-session-files:test-staged_attachment_path_validation
test  //packages/tddy-session-files:test-work_queue_file_scope_validation
excluded packages/tddy-session-files/tests/context_file_frames_unit.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-session-files.md
excluded packages/tddy-session-files/tests/context_files_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-session-files.md
test  //packages/tddy-integration-tests:test-codex_oauth_web_relay_acceptance
test  //packages/tddy-integration-tests:test-evaluate_unit
test  //packages/tddy-integration-tests:test-fixtures
test  //packages/tddy-integration-tests:test-log_backend_integration
test  //packages/tddy-integration-tests:test-log_config_acceptance
test  //packages/tddy-integration-tests:test-output_parsing
test  //packages/tddy-integration-tests:test-question_option_serde
test  //packages/tddy-integration-tests:test-red_markers_production_only
test  //packages/tddy-integration-tests:test-refactor_unit
test  //packages/tddy-integration-tests:test-stream_parsing
test  //packages/tddy-integration-tests:test-task_remote_ctx_acceptance
test  //packages/tddy-integration-tests:test-toolcall_relay_presenter_stuck
test  //packages/tddy-integration-tests:test-validate_refactor_unit
test  //packages/tddy-integration-tests:test-workflow_runner_debug_log
excluded packages/tddy-integration-tests/tests/acceptance_async_backend.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-integration-tests.md
excluded packages/tddy-integration-tests/tests/acceptance_tdd_graph_engine.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-integration-tests.md
excluded packages/tddy-integration-tests/tests/acceptance_tests_integration.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-integration-tests.md
excluded packages/tddy-integration-tests/tests/acp_backend_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-integration-tests.md
excluded packages/tddy-integration-tests/tests/acp_host_bridge_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-integration-tests.md
excluded packages/tddy-integration-tests/tests/backend_abstraction.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-integration-tests.md
excluded packages/tddy-integration-tests/tests/backend_args.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-integration-tests.md
excluded packages/tddy-integration-tests/tests/chain_pr_base_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-integration-tests.md
excluded packages/tddy-integration-tests/tests/changeset_failed_on_task_error.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-integration-tests.md
excluded packages/tddy-integration-tests/tests/changeset_integration.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-integration-tests.md
excluded packages/tddy-integration-tests/tests/changeset_transitional_persistence.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-integration-tests.md
excluded packages/tddy-integration-tests/tests/codex_acp_backend.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-integration-tests.md
excluded packages/tddy-integration-tests/tests/codex_backend.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-integration-tests.md
excluded packages/tddy-integration-tests/tests/context_header_integration.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-integration-tests.md
excluded packages/tddy-integration-tests/tests/conversation_output.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-integration-tests.md
excluded packages/tddy-integration-tests/tests/cursor_backend.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-integration-tests.md
excluded packages/tddy-integration-tests/tests/daemon_sessions_layout_regression.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-integration-tests.md
excluded packages/tddy-integration-tests/tests/demo_integration.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-integration-tests.md
excluded packages/tddy-integration-tests/tests/evaluate_integration.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-integration-tests.md
excluded packages/tddy-integration-tests/tests/exploration_artifact_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-integration-tests.md
excluded packages/tddy-integration-tests/tests/full_workflow_integration.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-integration-tests.md
excluded packages/tddy-integration-tests/tests/green_integration.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-integration-tests.md
excluded packages/tddy-integration-tests/tests/green_new_agent_session_contract.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-integration-tests.md
excluded packages/tddy-integration-tests/tests/green_submit_remediation_contract.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-integration-tests.md
excluded packages/tddy-integration-tests/tests/opencode_acp_backend.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-integration-tests.md
excluded packages/tddy-integration-tests/tests/plan_hook_session_allocation_contract.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-integration-tests.md
excluded packages/tddy-integration-tests/tests/planning_integration.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-integration-tests.md
excluded packages/tddy-integration-tests/tests/red_integration.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-integration-tests.md
excluded packages/tddy-integration-tests/tests/refactor_integration.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-integration-tests.md
excluded packages/tddy-integration-tests/tests/sandbox_egress_relay_tls.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-integration-tests.md
excluded packages/tddy-integration-tests/tests/session_chain_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-integration-tests.md
excluded packages/tddy-integration-tests/tests/session_dir_integration.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-integration-tests.md
excluded packages/tddy-integration-tests/tests/session_lifecycle_integration.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-integration-tests.md
excluded packages/tddy-integration-tests/tests/session_uuid_v7_contract.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-integration-tests.md
excluded packages/tddy-integration-tests/tests/single_session_lifecycle_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-integration-tests.md
excluded packages/tddy-integration-tests/tests/stack_child_linking_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-integration-tests.md
excluded packages/tddy-integration-tests/tests/tddy_coder_acp_agent_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-integration-tests.md
excluded packages/tddy-integration-tests/tests/tool_session_provider_route.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-integration-tests.md
excluded packages/tddy-integration-tests/tests/update_docs_integration.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-integration-tests.md
excluded packages/tddy-integration-tests/tests/validate_refactor_integration.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-integration-tests.md
excluded packages/tddy-integration-tests/tests/web_session_creation_contract.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-integration-tests.md
excluded packages/tddy-integration-tests/tests/workflow_artifacts_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-integration-tests.md
excluded packages/tddy-integration-tests/tests/workflow_goal_conditions_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-integration-tests.md
excluded packages/tddy-integration-tests/tests/workflow_graph.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-integration-tests.md
excluded packages/tddy-integration-tests/tests/worktree_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-integration-tests.md
build //packages/tddy-bsp:tddy-bsp
test  //packages/tddy-bsp:tddy-bsp-unit
test  //packages/tddy-bsp:test-fs_port
excluded packages/tddy-bsp/tests/bsp_service_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-bsp.md
build //packages/tddy-demo-runner:tddy-demo-runner
test  //packages/tddy-demo-runner:tddy-demo-runner-unit
test  //packages/tddy-demo-runner:test-demo_orchestrator_acceptance
test  //packages/tddy-demo-runner:test-qemu_args_unit
test  //packages/tddy-demo-runner:test-qemu_vm_unit
build //packages/tddy-session-activity:tddy-session-activity
test  //packages/tddy-session-activity:tddy-session-activity-unit
test  //packages/tddy-session-activity:test-activity_watch_unit
test  //packages/tddy-session-activity:test-answer_refusal_messages
test  //packages/tddy-session-activity:test-answer_wait_unit
test  //packages/tddy-session-activity:test-antigravity_hooks_activity_acceptance
test  //packages/tddy-session-activity:test-claude_cli_transcript_messages
test  //packages/tddy-session-activity:test-clear_answered_question_unit
test  //packages/tddy-session-activity:test-codebase_connection_acceptance
test  //packages/tddy-session-activity:test-codebase_connection_offer_does_not_block
test  //packages/tddy-session-activity:test-conversation_rotation_record
test  //packages/tddy-session-activity:test-cross_host_presence_unit
test  //packages/tddy-session-activity:test-follow_unreachable_record
test  //packages/tddy-session-activity:test-fs_port
test  //packages/tddy-session-activity:test-group_stack_changed_activity
test  //packages/tddy-session-activity:test-hook_decision_question_permission
test  //packages/tddy-session-activity:test-idle_transition_events_acceptance
test  //packages/tddy-session-activity:test-idle_transition_watch_kinds_acceptance
test  //packages/tddy-session-activity:test-idle_transitions_unit
test  //packages/tddy-session-activity:test-model_report_record
test  //packages/tddy-session-activity:test-notification_relay_unit
test  //packages/tddy-session-activity:test-operator_channel_subscriber_acceptance
test  //packages/tddy-session-activity:test-operator_notification_acceptance
test  //packages/tddy-session-activity:test-own_session_rename_acceptance
test  //packages/tddy-session-activity:test-own_session_ssh_key_acceptance
test  //packages/tddy-session-activity:test-pending_answers_unit
test  //packages/tddy-session-activity:test-pending_question_capture_acceptance
test  //packages/tddy-session-activity:test-pending_question_notice
test  //packages/tddy-session-activity:test-permission_answer_acceptance
test  //packages/tddy-session-activity:test-permission_request_view
test  //packages/tddy-session-activity:test-pr_activity_acceptance
test  //packages/tddy-session-activity:test-project_notification_log_acceptance
test  //packages/tddy-session-activity:test-project_notification_log_storage
test  //packages/tddy-session-activity:test-project_notification_log_unit
test  //packages/tddy-session-activity:test-project_notification_started_by
test  //packages/tddy-session-activity:test-question_answer_acceptance
test  //packages/tddy-session-activity:test-question_answer_unit
test  //packages/tddy-session-activity:test-question_decision_unit
test  //packages/tddy-session-activity:test-session_liveness_states
test  //packages/tddy-session-activity:test-session_messages_unit
test  //packages/tddy-session-activity:test-session_notification_event_unit
test  //packages/tddy-session-activity:test-session_room_closing
test  //packages/tddy-session-activity:test-session_usage_stream_acceptance
test  //packages/tddy-session-activity:test-session_waits_unit
test  //packages/tddy-session-activity:test-session_watch_stream_unit
test  //packages/tddy-session-activity:test-session_watch_wake_and_pick_unit
test  //packages/tddy-session-activity:test-session_watches_unit
test  //packages/tddy-session-activity:test-stack_plan_json_from_store
test  //packages/tddy-session-activity:test-trunk_watch_acceptance
test  //packages/tddy-session-activity:test-work_queue_activity_acceptance
test  //packages/tddy-session-activity:test-worktree_removal_eligibility
excluded packages/tddy-session-activity/tests/antigravity_orchestrator_guard_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-session-activity.md
excluded packages/tddy-session-activity/tests/cursor_transcript_activity.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-session-activity.md
build //packages/tddy-session-agents:tddy-session-agents
test  //packages/tddy-session-agents:tddy-session-agents-unit
test  //packages/tddy-session-agents:test-agent_conversation_system_prompt
test  //packages/tddy-session-agents:test-agent_session_status_inference_unit
test  //packages/tddy-session-agents:test-clone_placement_reattach_acceptance
test  //packages/tddy-session-agents:test-conversation_transcript_record
test  //packages/tddy-session-agents:test-fs_port
test  //packages/tddy-session-agents:test-opened_room
test  //packages/tddy-session-agents:test-permission_record_stream_acceptance
test  //packages/tddy-session-agents:test-permission_request_frames
test  //packages/tddy-session-agents:test-permission_transcript_frames_acceptance
test  //packages/tddy-session-agents:test-remote_answer_forward_acceptance
test  //packages/tddy-session-agents:test-roster_ports
test  //packages/tddy-session-agents:test-workspace_roster_admission
excluded packages/tddy-session-agents/tests/headless_coding_agent_opens_as_a_headless_conversation.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-session-agents.md
```

### Excluded tests

| Test | Why it is left out (grep screen) | TODO |
|---|---|---|
| `packages/tddy-daemon-sandbox/tests/action_sandbox_acceptance.rs` | runs a workspace binary; needs a sandbox | `docs/dev/todo/2026-12-22-bazel-tests-tddy-daemon-sandbox.md` |
| `packages/tddy-daemon-sandbox/tests/declared_tools_workspace_jail_acceptance.rs` | spawns a child process; needs a sandbox; writes and runs an executable | `docs/dev/todo/2026-12-22-bazel-tests-tddy-daemon-sandbox.md` |
| `packages/tddy-daemon-sandbox/tests/hermetic_build_action_acceptance.rs` | needs a sandbox; writes and runs an executable | `docs/dev/todo/2026-12-22-bazel-tests-tddy-daemon-sandbox.md` |
| `packages/tddy-daemon-sandbox/tests/jail_main_recording.rs` | spawns a child process | `docs/dev/todo/2026-12-22-bazel-tests-tddy-daemon-sandbox.md` |
| `packages/tddy-daemon-sandbox/tests/sandbox_app_dependency_reverses.rs` | spawns a child process; reads sibling packages | `docs/dev/todo/2026-12-22-bazel-tests-tddy-daemon-sandbox.md` |
| `packages/tddy-daemon-sandbox/tests/sandbox_runner_inspect.rs` | spawns a child process; runs a workspace binary; needs a sandbox | `docs/dev/todo/2026-12-22-bazel-tests-tddy-daemon-sandbox.md` |
| `packages/tddy-daemon-sandbox/tests/sandbox_runner_spawn_smoke.rs` | runs a workspace binary; needs a sandbox | `docs/dev/todo/2026-12-22-bazel-tests-tddy-daemon-sandbox.md` |
| `packages/tddy-daemon-sandbox/tests/sandbox_runner_stdio_acceptance.rs` | spawns a child process; runs a workspace binary | `docs/dev/todo/2026-12-22-bazel-tests-tddy-daemon-sandbox.md` |
| `packages/tddy-daemon-sandbox/tests/sandbox_session_stdio_acceptance.rs` | runs a workspace binary; needs a sandbox | `docs/dev/todo/2026-12-22-bazel-tests-tddy-daemon-sandbox.md` |
| `packages/tddy-daemon-sandbox/tests/sandbox_stdio_seatbelt_acceptance.rs` | runs a workspace binary; needs a sandbox | `docs/dev/todo/2026-12-22-bazel-tests-tddy-daemon-sandbox.md` |
| `packages/tddy-daemon-sandbox/tests/tool_egress_allowlist_acceptance.rs` | spawns a child process; needs a sandbox | `docs/dev/todo/2026-12-22-bazel-tests-tddy-daemon-sandbox.md` |
| `packages/tddy-daemon-sandbox/tests/workspace_tool_sandbox_plan_unit.rs` | needs a sandbox | `docs/dev/todo/2026-12-22-bazel-tests-tddy-daemon-sandbox.md` |
| `packages/tddy-daemon-sandbox/src (unit tests)` | uses excluded crate tddy-tools | `docs/dev/todo/2026-12-22-bazel-tests-tddy-daemon-sandbox.md` |
| `packages/tddy-session-files/tests/context_file_frames_unit.rs` | uses excluded crate tddy-livekit | `docs/dev/todo/2026-12-22-bazel-tests-tddy-session-files.md` |
| `packages/tddy-session-files/tests/context_files_acceptance.rs` | spawns a child process; runs git; reads sibling packages | `docs/dev/todo/2026-12-22-bazel-tests-tddy-session-files.md` |
| `packages/tddy-session-files/src (unit tests)` | uses excluded crate tddy-livekit | `docs/dev/todo/2026-12-22-bazel-tests-tddy-session-files.md` |
| `packages/tddy-integration-tests/tests/acceptance_async_backend.rs` | spawns a child process; runs git; writes and runs an executable; uses excluded crate tddy-coder | `docs/dev/todo/2026-12-22-bazel-tests-tddy-integration-tests.md` |
| `packages/tddy-integration-tests/tests/acceptance_tdd_graph_engine.rs` | spawns a child process; runs git; writes and runs an executable; uses excluded crate tddy-coder | `docs/dev/todo/2026-12-22-bazel-tests-tddy-integration-tests.md` |
| `packages/tddy-integration-tests/tests/acceptance_tests_integration.rs` | spawns a child process; runs git; writes and runs an executable; uses excluded crate tddy-coder | `docs/dev/todo/2026-12-22-bazel-tests-tddy-integration-tests.md` |
| `packages/tddy-integration-tests/tests/acp_backend_acceptance.rs` | spawns a child process; runs a workspace binary; runs git; writes and runs an executable; uses excluded crate tddy-coder | `docs/dev/todo/2026-12-22-bazel-tests-tddy-integration-tests.md` |
| `packages/tddy-integration-tests/tests/acp_host_bridge_acceptance.rs` | runs a workspace binary; uses excluded crate tddy-coder | `docs/dev/todo/2026-12-22-bazel-tests-tddy-integration-tests.md` |
| `packages/tddy-integration-tests/tests/backend_abstraction.rs` | spawns a child process; runs git; writes and runs an executable; uses excluded crate tddy-coder | `docs/dev/todo/2026-12-22-bazel-tests-tddy-integration-tests.md` |
| `packages/tddy-integration-tests/tests/backend_args.rs` | spawns a child process; runs git; writes and runs an executable; uses excluded crate tddy-coder | `docs/dev/todo/2026-12-22-bazel-tests-tddy-integration-tests.md` |
| `packages/tddy-integration-tests/tests/chain_pr_base_acceptance.rs` | spawns a child process; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-integration-tests.md` |
| `packages/tddy-integration-tests/tests/changeset_failed_on_task_error.rs` | spawns a child process; runs git; writes and runs an executable; uses excluded crate tddy-coder | `docs/dev/todo/2026-12-22-bazel-tests-tddy-integration-tests.md` |
| `packages/tddy-integration-tests/tests/changeset_integration.rs` | spawns a child process; runs git; writes and runs an executable; uses excluded crate tddy-coder | `docs/dev/todo/2026-12-22-bazel-tests-tddy-integration-tests.md` |
| `packages/tddy-integration-tests/tests/changeset_transitional_persistence.rs` | spawns a child process; runs git; writes and runs an executable; uses excluded crate tddy-coder | `docs/dev/todo/2026-12-22-bazel-tests-tddy-integration-tests.md` |
| `packages/tddy-integration-tests/tests/codex_acp_backend.rs` | spawns a child process; runs a workspace binary; runs git; writes and runs an executable; uses excluded crate tddy-coder | `docs/dev/todo/2026-12-22-bazel-tests-tddy-integration-tests.md` |
| `packages/tddy-integration-tests/tests/codex_backend.rs` | spawns a child process; runs a workspace binary; runs git; writes and runs an executable; uses excluded crate tddy-coder | `docs/dev/todo/2026-12-22-bazel-tests-tddy-integration-tests.md` |
| `packages/tddy-integration-tests/tests/context_header_integration.rs` | spawns a child process; runs git; writes and runs an executable; uses excluded crate tddy-coder | `docs/dev/todo/2026-12-22-bazel-tests-tddy-integration-tests.md` |
| `packages/tddy-integration-tests/tests/conversation_output.rs` | spawns a child process; runs git; writes and runs an executable; uses excluded crate tddy-coder | `docs/dev/todo/2026-12-22-bazel-tests-tddy-integration-tests.md` |
| `packages/tddy-integration-tests/tests/cursor_backend.rs` | spawns a child process; runs git; writes and runs an executable; uses excluded crate tddy-coder | `docs/dev/todo/2026-12-22-bazel-tests-tddy-integration-tests.md` |
| `packages/tddy-integration-tests/tests/daemon_sessions_layout_regression.rs` | spawns a child process; runs git; writes and runs an executable; uses excluded crate tddy-coder | `docs/dev/todo/2026-12-22-bazel-tests-tddy-integration-tests.md` |
| `packages/tddy-integration-tests/tests/demo_integration.rs` | spawns a child process; runs git; writes and runs an executable; uses excluded crate tddy-coder | `docs/dev/todo/2026-12-22-bazel-tests-tddy-integration-tests.md` |
| `packages/tddy-integration-tests/tests/evaluate_integration.rs` | spawns a child process; runs git; writes and runs an executable; uses excluded crate tddy-coder | `docs/dev/todo/2026-12-22-bazel-tests-tddy-integration-tests.md` |
| `packages/tddy-integration-tests/tests/exploration_artifact_acceptance.rs` | spawns a child process; runs git; writes and runs an executable; uses excluded crate tddy-coder | `docs/dev/todo/2026-12-22-bazel-tests-tddy-integration-tests.md` |
| `packages/tddy-integration-tests/tests/full_workflow_integration.rs` | spawns a child process; runs git; writes and runs an executable; uses excluded crate tddy-coder | `docs/dev/todo/2026-12-22-bazel-tests-tddy-integration-tests.md` |
| `packages/tddy-integration-tests/tests/green_integration.rs` | spawns a child process; runs git; writes and runs an executable; uses excluded crate tddy-coder | `docs/dev/todo/2026-12-22-bazel-tests-tddy-integration-tests.md` |
| `packages/tddy-integration-tests/tests/green_new_agent_session_contract.rs` | spawns a child process; runs git; writes and runs an executable; uses excluded crate tddy-coder | `docs/dev/todo/2026-12-22-bazel-tests-tddy-integration-tests.md` |
| `packages/tddy-integration-tests/tests/green_submit_remediation_contract.rs` | spawns a child process; runs git; writes and runs an executable; uses excluded crate tddy-coder | `docs/dev/todo/2026-12-22-bazel-tests-tddy-integration-tests.md` |
| `packages/tddy-integration-tests/tests/opencode_acp_backend.rs` | spawns a child process; runs a workspace binary; runs git; writes and runs an executable; uses excluded crate tddy-coder | `docs/dev/todo/2026-12-22-bazel-tests-tddy-integration-tests.md` |
| `packages/tddy-integration-tests/tests/plan_hook_session_allocation_contract.rs` | spawns a child process; runs git; writes and runs an executable; uses excluded crate tddy-coder | `docs/dev/todo/2026-12-22-bazel-tests-tddy-integration-tests.md` |
| `packages/tddy-integration-tests/tests/planning_integration.rs` | spawns a child process; runs git; writes and runs an executable; uses excluded crate tddy-coder | `docs/dev/todo/2026-12-22-bazel-tests-tddy-integration-tests.md` |
| `packages/tddy-integration-tests/tests/red_integration.rs` | spawns a child process; runs git; writes and runs an executable; uses excluded crate tddy-coder | `docs/dev/todo/2026-12-22-bazel-tests-tddy-integration-tests.md` |
| `packages/tddy-integration-tests/tests/refactor_integration.rs` | spawns a child process; runs git; writes and runs an executable; uses excluded crate tddy-coder | `docs/dev/todo/2026-12-22-bazel-tests-tddy-integration-tests.md` |
| `packages/tddy-integration-tests/tests/sandbox_egress_relay_tls.rs` | runs a workspace binary; needs a sandbox; writes and runs an executable | `docs/dev/todo/2026-12-22-bazel-tests-tddy-integration-tests.md` |
| `packages/tddy-integration-tests/tests/session_chain_acceptance.rs` | spawns a child process; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-integration-tests.md` |
| `packages/tddy-integration-tests/tests/session_dir_integration.rs` | spawns a child process; runs git; writes and runs an executable; uses excluded crate tddy-coder | `docs/dev/todo/2026-12-22-bazel-tests-tddy-integration-tests.md` |
| `packages/tddy-integration-tests/tests/session_lifecycle_integration.rs` | spawns a child process; runs git; writes and runs an executable; uses excluded crate tddy-coder | `docs/dev/todo/2026-12-22-bazel-tests-tddy-integration-tests.md` |
| `packages/tddy-integration-tests/tests/session_uuid_v7_contract.rs` | spawns a child process; runs git; writes and runs an executable; uses excluded crate tddy-coder | `docs/dev/todo/2026-12-22-bazel-tests-tddy-integration-tests.md` |
| `packages/tddy-integration-tests/tests/single_session_lifecycle_acceptance.rs` | spawns a child process; runs git; writes and runs an executable; uses excluded crate tddy-coder | `docs/dev/todo/2026-12-22-bazel-tests-tddy-integration-tests.md` |
| `packages/tddy-integration-tests/tests/stack_child_linking_acceptance.rs` | spawns a child process; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-integration-tests.md` |
| `packages/tddy-integration-tests/tests/tddy_coder_acp_agent_acceptance.rs` | spawns a child process; runs a workspace binary | `docs/dev/todo/2026-12-22-bazel-tests-tddy-integration-tests.md` |
| `packages/tddy-integration-tests/tests/tool_session_provider_route.rs` | spawns a child process; runs git; writes and runs an executable; uses excluded crate tddy-coder | `docs/dev/todo/2026-12-22-bazel-tests-tddy-integration-tests.md` |
| `packages/tddy-integration-tests/tests/update_docs_integration.rs` | spawns a child process; runs git; writes and runs an executable; uses excluded crate tddy-coder | `docs/dev/todo/2026-12-22-bazel-tests-tddy-integration-tests.md` |
| `packages/tddy-integration-tests/tests/validate_refactor_integration.rs` | spawns a child process; runs git; writes and runs an executable; uses excluded crate tddy-coder | `docs/dev/todo/2026-12-22-bazel-tests-tddy-integration-tests.md` |
| `packages/tddy-integration-tests/tests/web_session_creation_contract.rs` | spawns a child process; runs git; writes and runs an executable; uses excluded crate tddy-coder | `docs/dev/todo/2026-12-22-bazel-tests-tddy-integration-tests.md` |
| `packages/tddy-integration-tests/tests/workflow_artifacts_acceptance.rs` | spawns a child process; runs git; writes and runs an executable; uses excluded crate tddy-coder | `docs/dev/todo/2026-12-22-bazel-tests-tddy-integration-tests.md` |
| `packages/tddy-integration-tests/tests/workflow_goal_conditions_acceptance.rs` | reads sibling packages | `docs/dev/todo/2026-12-22-bazel-tests-tddy-integration-tests.md` |
| `packages/tddy-integration-tests/tests/workflow_graph.rs` | spawns a child process; runs git; writes and runs an executable; uses excluded crate tddy-coder | `docs/dev/todo/2026-12-22-bazel-tests-tddy-integration-tests.md` |
| `packages/tddy-integration-tests/tests/worktree_acceptance.rs` | spawns a child process; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-integration-tests.md` |
| `packages/tddy-bsp/tests/bsp_service_acceptance.rs` | needs docker | `docs/dev/todo/2026-12-22-bazel-tests-tddy-bsp.md` |
| `packages/tddy-session-activity/tests/antigravity_orchestrator_guard_acceptance.rs` | reads sibling packages | `docs/dev/todo/2026-12-22-bazel-tests-tddy-session-activity.md` |
| `packages/tddy-session-activity/tests/cursor_transcript_activity.rs` | reads sibling packages | `docs/dev/todo/2026-12-22-bazel-tests-tddy-session-activity.md` |
| `packages/tddy-session-agents/tests/headless_coding_agent_opens_as_a_headless_conversation.rs` | writes and runs an executable | `docs/dev/todo/2026-12-22-bazel-tests-tddy-session-agents.md` |

## Decisions & trade-offs

- **Operator goal (2026-12-22):** all Rust code under Bazel eventually; every exclusion is backlog. Keep each change minimal: a Bazel layer plus deps nix would normally provide; restructure code only where Bazel needs it.
- **Rules carried from `#bazel-rust`:** no Bazel PR check, CI stays nix + cargo; Bazel runs on this host only; shared `--disk_cache`; never `CARGO_INCREMENTAL=0`, never `--no-verify`.
- **AFK mandate (orchestrator, 2026-12-22):** design forks take the recommended option and record it here; 6e (acceptance-list review) self-approved against these rules.
- **Acceptance = a label list.** `bazel/acceptance/<node>.txt` is the node's failing test; `scripts/bazel-acceptance.sh` checks it and `--all` re-checks every earlier list.
- **Exclusions are a grep screen until run** (lesson 34): the implementer runs every planned exclusion once and keeps only what fails.
- **Git across the two stacks (D1, 2026-12-22):** the stub nodes (n3 · n8 · n11 · n13 · n16) are in the `git-seam` stack, not this one, so a test of a crate moved here that runs git is `excluded` with a TODO naming the stub node it needs, as planned. Whichever of this node and the git-stack node lands second reconciles: it adds `//packages/tddy-git-exec` to the moved crate's `deps` (n3), lets the macro's `git_stub` default (n8) apply, and drops each `excluded` line whose test now passes on the stub or behind its `host_git_until` marker.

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

- [x] Record initial discovery (`2026-12-22-bazel-rust-2-session-crates-initial-discovery.md`)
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
