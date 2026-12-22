# Changeset: Bazel for the Rust crates, streak 2 — build tddy-zed-extensions with a hermetic cmake, then index-daemon, lsp-executor, tools and sandbox-app

**Date**: 2026-12-22
**Status**: 🚧 In Progress
**Type**: Feature (build infrastructure)
**Complexity**: 5 — a new Bazel module (rules_foreign_cc cmake), a crate_universe annotation on a third-party build script, one more codegen script, five crates
**Snapshot mode:** full
**PR**: [#1317](https://github.com/uppin/tddy-coder/pull/1317) · **Branch**: `feature/bazel-rust-2/zed-cmake` · **Title**: `build(bazel): build tddy-zed-extensions with a hermetic cmake, then index-daemon, lsp-executor, tools and sandbox-app (#bazel-rust-2 19/19)`

## Initial Discovery

See [`./2026-12-22-bazel-rust-2-zed-cmake-initial-discovery.md`](./2026-12-22-bazel-rust-2-zed-cmake-initial-discovery.md).

## Prerequisites

Step 2b verdicts (`docs/dev/todo/` and `packages/*/docs/code-issues/`):

- [`2026-12-22-bazel-tests-tddy-zed-extensions.md`](../todo/2026-12-22-bazel-tests-tddy-zed-extensions.md) — ✅ RESOLVED HERE (this node closes it; `/wrap-context-docs` deletes it)
- [`2026-12-22-bazel-protobuf-codegen-build-scripts.md`](../todo/2026-12-22-bazel-protobuf-codegen-build-scripts.md) — 🔶 partly: this node closes (root `tddy-index-daemon` and its dependents); the record stays for the rest
- [`2026-11-28-bazel9-feasibility.md`](../todo/2026-11-28-bazel9-feasibility.md) — informs, not resolved; nobody deletes it
- Code issues in this node's crates — **unrelated**: code-shape findings; this node adds Bazel files and changes Rust only where Bazel needs it. None is claimed by an open PR.

## Affected packages

- [`tddy-zed-extensions`](../../../packages/tddy-zed-extensions/)
- [`tddy-index-daemon`](../../../packages/tddy-index-daemon/)
- [`tddy-lsp-executor`](../../../packages/tddy-lsp-executor/)
- [`tddy-tools`](../../../packages/tddy-tools/)
- [`tddy-sandbox-app`](../../../packages/tddy-sandbox-app/)
- Bazel layer: `bazel/acceptance/zed-cmake.txt`, root `BUILD.bazel`, `MODULE.bazel`

## Related feature documentation

- PRD: [`docs/ft/build/1-WIP/PRD-2026-12-22-bazel-rust-2-zed-cmake.md`](../../ft/build/1-WIP/PRD-2026-12-22-bazel-rust-2-zed-cmake.md) (amends [`docs/ft/build/bazel.md`](../../ft/build/bazel.md) at wrap)
- Guide: [`docs/dev/guides/bazel.md`](../guides/bazel.md) · Skill: [`migration-to-bazel`](../../../.agents/skills/migration-to-bazel/SKILL.md)

## Summary and background

`wasmtime-c-api-impl`'s build script runs `cmake`; nix provides cmake (`flake.nix`), so by the migration's rule it comes through Bazel: `rules_foreign_cc`'s prebuilt cmake toolchain, handed to that build script by a `crate.annotation` (`build_script_tools`, `CMAKE`/`PATH`). Then `tddy-zed-extensions`, `tddy-index-daemon` (codegen script), `tddy-lsp-executor`, `tddy-tools` and `tddy-sandbox-app`. Also records the native-SDK backlog this streak leaves (LiveKit/webrtc, Tauri) in one TODO naming what releases it.

Streak `#bazel-rust-2` continues `#bazel-rust` (PRs #1292–#1304): it moves the crates that wait on `tddy-service` onto Bazel, wave by wave up the `cargo metadata` graph, and burns down the tests streak 1 excluded, one cause per PR. LiveKit/webrtc and Tauri are left to a later streak (`docs/dev/todo/2026-12-22-bazel-rust-3-native-sdks.md`, written by n19).

## Responsibility

- `packages/tddy-zed-extensions/BUILD.bazel`
- `packages/tddy-index-daemon/BUILD.bazel`
- `packages/tddy-lsp-executor/BUILD.bazel`
- `packages/tddy-tools/BUILD.bazel`
- `packages/tddy-sandbox-app/BUILD.bazel`
- `MODULE.bazel` — `rules_foreign_cc` and the `wasmtime-c-api-impl` annotation
- `bazel/acceptance/zed-cmake.txt` — this node's acceptance list
- one TODO per crate with excluded tests (`docs/dev/todo/2026-12-22-bazel-tests-<crate>.md`)
- its crates' entries in `//:cargo-files-off-bazel` (removed) and in the satellite tests' `test_data` (added) — n1's rule
- the rows of its crates in the cause TODOs (`2026-12-22-bazel-*.md`)
- `docs/dev/todo/2026-12-22-bazel-rust-3-native-sdks.md` — the LiveKit/Tauri backlog and what releases it

## Boundaries

- No `BUILD.bazel` for a crate outside this node, and no change to another node's `BUILD.bazel` beyond re-enabling a test that this node's crates unblock (lesson 38)
- Macro changes only for the options listed under Responsibility, each its own commit with defaults that keep existing callers unchanged
- No Rust change except a path lookup Bazel really needs (`CARGO_MANIFEST_DIR`, `include_str!`) or what Responsibility names, each kept cargo-green with a cargo test
- No CI job; no change to `Cargo.toml`, `Cargo.lock`, `flake.nix`, `./test` or `./dev`
- No test that runs git, a workspace binary, a sandbox or docker unless it passes as is — the mechanisms are `#bazel-rust-2` n4 (binaries), n3–n16 (stub git) and n5 (processes), in other units; such tests are `excluded` with a TODO naming the node that closes them

## Placement

**Streak:** `#bazel-rust-2` — n19 of 19
**Unit:** stack `sibling-sources` — position 10 of 10 (n1 · n2 · n7 · n9 · n10 · n12 · n14 · n17 · n18 · **n19**)
**Base:** `feature/bazel-rust-2/agent-launch` (n18)
**Snapshot mode:** full — Bazel and Rust paths; `scripts/ci-web-only.ts` classifies them `full`, the worktree builds Rust normally
**Why stacked:** in stack `sibling-sources` because n17, n12, n9, n2, n1 sits below it; above n18 only because `gh stack` needs a line (flattening — see Green wave)

## Dependencies

What each node this PR depends on delivers that this PR consumes. These surfaces are **theirs to create**; implementing one here collides with the PR that owns it.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n17 (#1315)` session-crates (`feature/bazel-rust-2/session-crates`) | Bazel targets for `tddy-daemon-sandbox`, `tddy-session-files`, `tddy-integration-tests`, `tddy-bsp`, `tddy-demo-runner`, `tddy-session-activity`, `tddy-session-agents`; macro: `lib = False` with no `bins` | its crates depend on these targets (a behaviour need: they must build first) | change its `BUILD.bazel` files, its macro options or its acceptance list — ask its owner |
| `n12 (#1313)` sandbox-runner (`feature/bazel-rust-2/sandbox-runner`) | Bazel targets for `tddy-model-registry`, `tddy-sandbox-runner`, `tddy-screen-sharing`, `tddy-sandbox-darwin`, `tddy-sandbox-testkit` | its crates depend on these targets (a behaviour need: they must build first) | change its `BUILD.bazel` files, its macro options or its acceptance list — ask its owner |
| `n9 (#1311)` daemon-kernel (`feature/bazel-rust-2/daemon-kernel`) | Bazel targets for `tddy-acp`, `tddy-coding-subagent`, `tddy-daemon-kernel`, `tddy-daemon-auth`, `tddy-spawn`, `tddy-telegram`, `tddy-terminal-rpc`, `tddy-worktree-service`, `tddy-app-debug`, `tddy-host-service`, `tddy-tool-engine` | its crates depend on these targets (a behaviour need: they must build first) | change its `BUILD.bazel` files, its macro options or its acceptance list — ask its owner |
| `n2 (#1307)` codegen (`feature/bazel-rust-2/codegen`) | Bazel targets for `tddy-supervisor`, `tddy-build`, `tddy-service`; macro: `build_deps`; `build_script_srcs` | builds against `tddy-service` / `tddy-build`; uses `build_deps` / `protoc` | change its `BUILD.bazel` files, its macro options or its acceptance list — ask its owner |
| `n1 (#1306)` sibling-sources (`feature/bazel-rust-2/sibling-sources`) | `<name>-cargo-files` per crate, `//:cargo-files-off-bazel`, the satellite tests' `test_data` | its crates leave `//:cargo-files-off-bazel` and their `-cargo-files` join the satellite tests' `test_data` | change its `BUILD.bazel` files, its macro options or its acceptance list — ask its owner |

## Draft PR contract

The first push of this PR — commit 2, never this PR's deliverable:

- `bazel/acceptance/zed-cmake.txt`, the acceptance list below
- the TODO of every crate whose tests the list marks `excluded`, so the runner's `excluded` check passes and the only failure is the missing targets
- Red reason: the listed packages have no `BUILD.bazel`, so every label is unknown (`no such package`). `/green` adds the Bazel files in this same PR until the list passes.

## Green wave

**Wave:** 7 of 7
**Greenable independently:** once n17 (#1315), n12 (#1313), n9 (#1311), n2 (#1307) are green: `bazel build` of this node's targets needs theirs (a behaviour need, not only a surface)
**Concurrent with:** n18 (#1316)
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

- [ ] Bazel targets for `tddy-zed-extensions`, `tddy-index-daemon`, `tddy-lsp-executor`, `tddy-tools`, `tddy-sandbox-app` through `tddy_rust_crate`, features as cargo resolves them
- [ ] `bazel/acceptance/zed-cmake.txt` passes with `scripts/bazel-acceptance.sh`, without nix on `PATH`
- [ ] `scripts/bazel-acceptance.sh --all` still passes (no earlier list regressed)
- [ ] Every excluded test recorded in its crate's TODO with the reason it failed when run
- [ ] Lessons recorded in the `migration-to-bazel` skill
- [ ] cargo, nix, `./test` and CI unchanged — the PR's CI run is green

## Technical changes

### State A

After n18: Bazel builds and tests every crate of the earlier nodes. This node's crates have no `BUILD.bazel`; they are in `//:cargo-files-off-bazel`.

### State B

`scripts/bazel-acceptance.sh bazel/acceptance/zed-cmake.txt` passes (and `--all`): every crate below builds under Bazel, every planned test target is green, every excluded test is recorded in a TODO with the cause it failed for.

### Delta

| Crate | Targets | In-crate tests | `tests/*.rs` | Features (cargo-resolved) | Workspace deps (normal · build) | Build script |
|---|---|---|---|---|---|---|
| [`tddy-zed-extensions`](../../../packages/tddy-zed-extensions/) | lib · bin `fake_lsp` (alias: source in another package) | 43 | 7 | `testkit` | `tddy-code-restructuring`, `tddy-fs`, `tddy-lsp`, `tddy-session-store` | — |
| [`tddy-index-daemon`](../../../packages/tddy-index-daemon/) | lib · bin `fake_lsp` (alias: source in another package) · bin `tddy-index-daemon` | 100 | 17 | — | `tddy-code-analysis`, `tddy-code-restructuring`, `tddy-core`, `tddy-fs`, `tddy-lsp`, `tddy-rpc`, `tddy-service`, `tddy-stdio`, `tddy-task`, `tddy-zed-extensions` · build: `tddy-codegen` | yes |
| [`tddy-lsp-executor`](../../../packages/tddy-lsp-executor/) | lib · bin `fake_lsp` (alias: source in another package) | 14 | 4 | — | `tddy-build`, `tddy-core`, `tddy-fs`, `tddy-index-daemon`, `tddy-lsp`, `tddy-task` | — |
| [`tddy-tools`](../../../packages/tddy-tools/) | lib · bin `execute-tool-stdio-fixture` | 121 | 40 | — | `tddy-code-restructuring`, `tddy-core`, `tddy-discovery`, `tddy-fs`, `tddy-index-daemon`, `tddy-lsp-executor`, `tddy-room-client`, `tddy-rpc`, `tddy-sandbox`, `tddy-sandbox-runner`, `tddy-service`, `tddy-session-activity`, `tddy-session-tool-client`, `tddy-ssh-key`, `tddy-stdio`, `tddy-terminal-rpc`, `tddy-tool-engine`, `tddy-workflow`, `tddy-workflow-recipes` | — |
| [`tddy-sandbox-app`](../../../packages/tddy-sandbox-app/) | lib · bin `tddy-sandbox-app` | 110 | 4 | — | `tddy-actions`, `tddy-coding-agent-specs`, `tddy-core`, `tddy-daemon-sandbox`, `tddy-discovery`, `tddy-fs`, `tddy-lsp`, `tddy-lsp-executor`, `tddy-rpc`, `tddy-sandbox`, `tddy-sandbox-darwin`, `tddy-sandbox-runner`, `tddy-service`, `tddy-stdio`, `tddy-task`, `tddy-terminal-rpc`, `tddy-tool-engine`, `tddy-usage` | — |

## Green steps

Numbered; `/green` works them in order and ticks them here and in the PR's Progress section.

1. [ ] Rebase onto `feature/bazel-rust-2/agent-launch` (`/pr-stack-rebase`) and check the predecessor is green there: `scripts/bazel-acceptance.sh bazel/acceptance/agent-launch.txt`. Then run this node's list: every label is unknown (`no such package`) — the red the contract promised.
2. [ ] Write one `packages/<crate>/BUILD.bazel` per crate (`tddy_rust_crate`): workspace deps by label from the Delta table, `crate_features` from `cargo metadata`'s resolve graph (lesson 15; a self dev-dependency with features counts, lesson 20), `bins` / `alias` for binaries (lessons 25, 28), `unit_tests = False` where the Delta table says so (lesson 29). Order: dependencies first, `tddy-zed-extensions` → `tddy-index-daemon` → `tddy-lsp-executor` → `tddy-tools` → `tddy-sandbox-app`.
3. [ ] `MODULE.bazel`, own commit: `bazel_dep(name = "rules_foreign_cc", version = <BCR release ≥ 2 weeks old>)` and its prebuilt cmake toolchain; record why next to it (nix provides cmake; lesson 26). Pin the cmake version.
4. [ ] `crate.annotation(crate = "wasmtime-c-api-impl", build_script_tools = [<cmake>], build_script_env = {"CMAKE": "$(execpath <cmake>)"})` — check how its `build.rs` finds cmake (the `cmake` crate reads `CMAKE`) before choosing; prove with `bazel aquery` that the cmake run is the toolchain's.
5. [ ] Negative control: without the annotation the build fails with `failed to spawn cmake`.
6. [ ] `tddy-zed-extensions`: `bins` alias `bin-fake_lsp` → `//packages/tddy-lsp:bin-fake_lsp` (lesson 25), feature `testkit` (lesson 27).
7. [ ] `tddy-index-daemon`: `build_script = True, protoc = True, build_deps = ["//packages/tddy-codegen"]`; its `fake_lsp` bin is the alias too.
8. [ ] Write `docs/dev/todo/2026-12-22-bazel-rust-3-native-sdks.md`: LiveKit/webrtc (20 crates) and Tauri (`tddy-desktop`) are the rest of the backlog, released now (every non-native dependency of theirs is on Bazel); point the LiveKit and Tauri cause records at it.
9. [ ] Delete-at-wrap: `2026-12-22-bazel-tests-tddy-zed-extensions.md` (its tests left out become a `tests` TODO if any stay out); `2026-12-22-bazel-protobuf-codegen-build-scripts.md` is closed when its last root is done — ✅ RESOLVED HERE.
10. [ ] Take every planned `excluded_tests` entry out, run the list once, and put back only the files that fail (lesson 34); tell a sandbox cause from a build cause with `--spawn_strategy=local` (lesson 31). An in-crate test that needs a host tool is skipped by full name (`unit_test_skips`, lesson 24). Rewrite each crate's TODO to the final set and its real causes.
11. [ ] A third-party build script that fails: a `crate.annotation` in `MODULE.bazel` only after it actually failed (lesson 19); more than an annotation → exclude the crate, write its TODO and tell the orchestrator at once (skill rule).
12. [ ] Diff `bazel query 'kind(rust_test, //packages/<crate>:all)'` against the list's `test` lines for every crate, and add the zero-test `-unit` targets the screen missed (lessons 27, 28).
13. [ ] Negative control on one crate with an `fs_port.rs` guard: plant `std::fs::read("x")` in its `src/lib.rs`, run `test-fs_port`, expect a failure naming the line, restore (lesson 13).
14. [ ] n1's rule: these crates leave `//:cargo-files-off-bazel` and their `-cargo-files` join the satellite tests' `test_data` (`packages/tddy-daemon-extensions/BUILD.bazel`); `test //packages/tddy-daemon-extensions:test-livekit_is_a_satellite` stays green.
15. [ ] Re-enable what these crates unblock (lesson 38): `grep -rn 'excluded crate tddy-zed-extensions\|excluded crate tddy-index-daemon\|excluded crate tddy-lsp-executor …' docs/dev/todo` (every crate of this node), and `unit_tests = False` crates whose blocker is now on Bazel; move each back and add it to this node's list.
16. [ ] `scripts/bazel-acceptance.sh bazel/acceptance/zed-cmake.txt`, then `scripts/bazel-acceptance.sh --all`.
17. [ ] Update the cause TODOs (`2026-12-22-bazel-protobuf-codegen-build-scripts.md` and the others naming these crates): drop the rows of the crates now on Bazel; a record with no row left is ✅ RESOLVED HERE.
18. [ ] Record every lesson in the skill (§ Lessons learned, newest last, with this PR's number); the guide's *What is not on Bazel* and `docs/ft/build/bazel.md`'s status line are updated at wrap.
19. [ ] Commit, push (`git push origin HEAD`); CI's cargo run is the proof nothing in cargo broke.

## Testing plan

**Level:** build + test targets under Bazel, run by `scripts/bazel-acceptance.sh`. The acceptance is that the crates' **existing** tests run, unchanged, under Bazel; a Rust change (where Responsibility allows one) carries its own cargo test.
**Why this level:** the deliverable is a build; its only observable behaviour is that the targets build and the tests pass in Bazel's sandbox without nix. A cargo test cannot observe that.
**Regression:** `--all` re-runs every earlier list; CI's cargo run proves the Bazel files broke nothing in the cargo build.

## Acceptance tests

**Check:** `scripts/bazel-acceptance.sh bazel/acceptance/zed-cmake.txt` (exit 0), then `scripts/bazel-acceptance.sh --all`.

**Red (pass 2, 2026-12-22):** `scripts/bazel-acceptance.sh bazel/acceptance/zed-cmake.txt` exits 1: every label of the 5 packages without a `BUILD.bazel` is `no such package`; the runner's `excluded` check passes against the crates' TODO files (5 written or extended), so the missing targets are the only failure.

`bazel/acceptance/zed-cmake.txt`:

```
# build(bazel): build tddy-zed-extensions with a hermetic cmake, then index-daemon, lsp-executor, tools and sandbox-app (#bazel-rust-2 19/19)
# Checked with: scripts/bazel-acceptance.sh bazel/acceptance/zed-cmake.txt
build //packages/tddy-zed-extensions:tddy-zed-extensions
build //packages/tddy-zed-extensions:bin-fake_lsp
test  //packages/tddy-zed-extensions:tddy-zed-extensions-unit
test  //packages/tddy-zed-extensions:test-cli_acceptance
test  //packages/tddy-zed-extensions:test-fs_port
test  //packages/tddy-zed-extensions:test-install_acceptance
test  //packages/tddy-zed-extensions:test-outline_acceptance
excluded packages/tddy-zed-extensions/tests/code_actions.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-zed-extensions.md
excluded packages/tddy-zed-extensions/tests/language_server_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-zed-extensions.md
excluded packages/tddy-zed-extensions/tests/wasm_command_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-zed-extensions.md
build //packages/tddy-index-daemon:tddy-index-daemon
build //packages/tddy-index-daemon:bin-fake_lsp
build //packages/tddy-index-daemon:bin-tddy-index-daemon
test  //packages/tddy-index-daemon:tddy-index-daemon-unit
test  //packages/tddy-index-daemon:test-fs_port
test  //packages/tddy-index-daemon:test-warm_index_production
excluded packages/tddy-index-daemon/tests/activity_log_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-index-daemon.md
excluded packages/tddy-index-daemon/tests/code_index_service_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-index-daemon.md
excluded packages/tddy-index-daemon/tests/detached_daemon_production.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-index-daemon.md
excluded packages/tddy-index-daemon/tests/dual_transport_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-index-daemon.md
excluded packages/tddy-index-daemon/tests/extension_anchors.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-index-daemon.md
excluded packages/tddy-index-daemon/tests/extension_readiness.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-index-daemon.md
excluded packages/tddy-index-daemon/tests/extension_references.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-index-daemon.md
excluded packages/tddy-index-daemon/tests/extension_verify.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-index-daemon.md
excluded packages/tddy-index-daemon/tests/language_servers_on_first_use_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-index-daemon.md
excluded packages/tddy-index-daemon/tests/live_plans_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-index-daemon.md
excluded packages/tddy-index-daemon/tests/ping_answers_only_a_live_listener.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-index-daemon.md
excluded packages/tddy-index-daemon/tests/root_progress_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-index-daemon.md
excluded packages/tddy-index-daemon/tests/spawn_record_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-index-daemon.md
excluded packages/tddy-index-daemon/tests/tree_changes_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-index-daemon.md
excluded packages/tddy-index-daemon/tests/wait_heartbeat_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-index-daemon.md
build //packages/tddy-lsp-executor:tddy-lsp-executor
build //packages/tddy-lsp-executor:bin-fake_lsp
test  //packages/tddy-lsp-executor:tddy-lsp-executor-unit
test  //packages/tddy-lsp-executor:test-fs_port
test  //packages/tddy-lsp-executor:test-lsp_tools_via_index
test  //packages/tddy-lsp-executor:test-restructure_tools_via_index
excluded packages/tddy-lsp-executor/tests/e2e_test.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-lsp-executor.md
build //packages/tddy-tools:tddy-tools
build //packages/tddy-tools:bin-execute-tool-stdio-fixture
test  //packages/tddy-tools:tddy-tools-unit
test  //packages/tddy-tools:test-approval_prompt_deny_paths
test  //packages/tddy-tools:test-clone_placement_exec_dispatch_acceptance
test  //packages/tddy-tools:test-dynamic_tool_router_acceptance
test  //packages/tddy-tools:test-dynamic_tool_router_wiring_acceptance
test  //packages/tddy-tools:test-fs_port
test  //packages/tddy-tools:test-list_models_opencode_path
test  //packages/tddy-tools:test-lsp_tool_advertisement_acceptance
test  //packages/tddy-tools:test-monitor_message_line
test  //packages/tddy-tools:test-permission_answer_arg_acceptance
test  //packages/tddy-tools:test-permission_decision_json
test  //packages/tddy-tools:test-permission_deferral_arg_acceptance
test  //packages/tddy-tools:test-permission_deferral_withdrawal_acceptance
test  //packages/tddy-tools:test-persist_changeset_github_tools_acceptance
test  //packages/tddy-tools:test-pr_stack_tool_dispatch_acceptance
test  //packages/tddy-tools:test-relay_conversation_link_acceptance
test  //packages/tddy-tools:test-relay_dispatch_acceptance
test  //packages/tddy-tools:test-remote_mcp_proxy_acceptance
test  //packages/tddy-tools:test-session_agent_conversation_client_acceptance
test  //packages/tddy-tools:test-session_agent_roster_client_acceptance
test  //packages/tddy-tools:test-session_hook_conversation_rotation
test  //packages/tddy-tools:test-session_hook_pending_question
test  //packages/tddy-tools:test-session_tool_livekit_dispatch
test  //packages/tddy-tools:test-session_tool_livekit_room_cache
test  //packages/tddy-tools:test-session_tool_streaming_dispatch
test  //packages/tddy-tools:test-spawn_conversation_universal
test  //packages/tddy-tools:test-ssh_exec_replaces_refusal
test  //packages/tddy-tools:test-subagent_cancel_actor_acceptance
test  //packages/tddy-tools:test-subagent_cancel_keeps_a_kept_conversation
test  //packages/tddy-tools:test-subagent_resume_defer_acceptance
test  //packages/tddy-tools:test-subagent_resume_withdrawal_acceptance
test  //packages/tddy-tools:test-subagent_status_wait_acceptance
test  //packages/tddy-tools:test-subagent_system_prompt_mcp_surface
test  //packages/tddy-tools:test-subagent_tool_advertisement_acceptance
test  //packages/tddy-tools:test-worktree_route_acceptance
excluded packages/tddy-tools/tests/git_ssh_unit.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-tools.md
excluded packages/tddy-tools/tests/list_models_catalog.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-tools.md
excluded packages/tddy-tools/tests/session_action_jobs_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-tools.md
excluded packages/tddy-tools/tests/session_action_pipeline_integration.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-tools.md
excluded packages/tddy-tools/tests/session_source_unit.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-tools.md
excluded packages/tddy-tools/tests/session_tool_stdio_rpc_dispatch.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-tools.md
build //packages/tddy-sandbox-app:tddy-sandbox-app
build //packages/tddy-sandbox-app:bin-tddy-sandbox-app
test  //packages/tddy-sandbox-app:tddy-sandbox-app-unit
test  //packages/tddy-sandbox-app:test-fs_port
test  //packages/tddy-sandbox-app:test-unbundle_tools_dependency_dropped
excluded packages/tddy-sandbox-app/tests/agent_from_spec_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-sandbox-app.md
excluded packages/tddy-sandbox-app/tests/sandboxed_codebase_seatbelt_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-sandbox-app.md
```

### Excluded tests

| Test | Why it is left out (grep screen) | TODO |
|---|---|---|
| `packages/tddy-zed-extensions/tests/code_actions.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-zed-extensions.md` |
| `packages/tddy-zed-extensions/tests/language_server_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-zed-extensions.md` |
| `packages/tddy-zed-extensions/tests/wasm_command_acceptance.rs` | runs a workspace binary | `docs/dev/todo/2026-12-22-bazel-tests-tddy-zed-extensions.md` |
| `packages/tddy-index-daemon/tests/activity_log_acceptance.rs` | runs a workspace binary | `docs/dev/todo/2026-12-22-bazel-tests-tddy-index-daemon.md` |
| `packages/tddy-index-daemon/tests/code_index_service_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-index-daemon.md` |
| `packages/tddy-index-daemon/tests/detached_daemon_production.rs` | spawns a child process; runs a workspace binary; writes and runs an executable | `docs/dev/todo/2026-12-22-bazel-tests-tddy-index-daemon.md` |
| `packages/tddy-index-daemon/tests/dual_transport_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-index-daemon.md` |
| `packages/tddy-index-daemon/tests/extension_anchors.rs` | reads sibling packages | `docs/dev/todo/2026-12-22-bazel-tests-tddy-index-daemon.md` |
| `packages/tddy-index-daemon/tests/extension_readiness.rs` | runs a workspace binary | `docs/dev/todo/2026-12-22-bazel-tests-tddy-index-daemon.md` |
| `packages/tddy-index-daemon/tests/extension_references.rs` | spawns a child process; runs a workspace binary; runs git; reads sibling packages | `docs/dev/todo/2026-12-22-bazel-tests-tddy-index-daemon.md` |
| `packages/tddy-index-daemon/tests/extension_verify.rs` | runs a workspace binary | `docs/dev/todo/2026-12-22-bazel-tests-tddy-index-daemon.md` |
| `packages/tddy-index-daemon/tests/language_servers_on_first_use_acceptance.rs` | spawns a child process; runs a workspace binary; runs git; reads sibling packages | `docs/dev/todo/2026-12-22-bazel-tests-tddy-index-daemon.md` |
| `packages/tddy-index-daemon/tests/live_plans_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-index-daemon.md` |
| `packages/tddy-index-daemon/tests/ping_answers_only_a_live_listener.rs` | spawns a child process; runs a workspace binary | `docs/dev/todo/2026-12-22-bazel-tests-tddy-index-daemon.md` |
| `packages/tddy-index-daemon/tests/root_progress_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-index-daemon.md` |
| `packages/tddy-index-daemon/tests/spawn_record_acceptance.rs` | spawns a child process; runs a workspace binary | `docs/dev/todo/2026-12-22-bazel-tests-tddy-index-daemon.md` |
| `packages/tddy-index-daemon/tests/tree_changes_acceptance.rs` | runs a workspace binary | `docs/dev/todo/2026-12-22-bazel-tests-tddy-index-daemon.md` |
| `packages/tddy-index-daemon/tests/wait_heartbeat_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-index-daemon.md` |
| `packages/tddy-lsp-executor/tests/e2e_test.rs` | runs a workspace binary | `docs/dev/todo/2026-12-22-bazel-tests-tddy-lsp-executor.md` |
| `packages/tddy-tools/tests/git_ssh_unit.rs` | runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-tools.md` |
| `packages/tddy-tools/tests/list_models_catalog.rs` | writes and runs an executable | `docs/dev/todo/2026-12-22-bazel-tests-tddy-tools.md` |
| `packages/tddy-tools/tests/session_action_jobs_acceptance.rs` | writes and runs an executable | `docs/dev/todo/2026-12-22-bazel-tests-tddy-tools.md` |
| `packages/tddy-tools/tests/session_action_pipeline_integration.rs` | writes and runs an executable | `docs/dev/todo/2026-12-22-bazel-tests-tddy-tools.md` |
| `packages/tddy-tools/tests/session_source_unit.rs` | spawns a child process | `docs/dev/todo/2026-12-22-bazel-tests-tddy-tools.md` |
| `packages/tddy-tools/tests/session_tool_stdio_rpc_dispatch.rs` | spawns a child process; runs a workspace binary | `docs/dev/todo/2026-12-22-bazel-tests-tddy-tools.md` |
| `packages/tddy-sandbox-app/tests/agent_from_spec_acceptance.rs` | writes and runs an executable | `docs/dev/todo/2026-12-22-bazel-tests-tddy-sandbox-app.md` |
| `packages/tddy-sandbox-app/tests/sandboxed_codebase_seatbelt_acceptance.rs` | spawns a child process; runs a workspace binary; needs a sandbox; writes and runs an executable | `docs/dev/todo/2026-12-22-bazel-tests-tddy-sandbox-app.md` |

## Decisions & trade-offs

- **Operator goal (2026-12-22):** all Rust code under Bazel eventually; every exclusion is backlog. Keep each change minimal: a Bazel layer plus deps nix would normally provide; restructure code only where Bazel needs it.
- **Rules carried from `#bazel-rust`:** no Bazel PR check, CI stays nix + cargo; Bazel runs on this host only; shared `--disk_cache`; never `CARGO_INCREMENTAL=0`, never `--no-verify`.
- **AFK mandate (orchestrator, 2026-12-22):** design forks take the recommended option and record it here; 6e (acceptance-list review) self-approved against these rules.
- **Acceptance = a label list.** `bazel/acceptance/<node>.txt` is the node's failing test; `scripts/bazel-acceptance.sh` checks it and `--all` re-checks every earlier list.
- **Exclusions are a grep screen until run** (lesson 34): the implementer runs every planned exclusion once and keeps only what fails.
- **Git across the two stacks (D1, 2026-12-22):** the stub nodes (n3 · n8 · n11 · n13 · n16) are in the `git-seam` stack, not this one, so a test of a crate moved here that runs git is `excluded` with a TODO naming the stub node it needs, as planned. Whichever of this node and the git-stack node lands second reconciles: it adds `//packages/tddy-git-exec` to the moved crate's `deps` (n3), lets the macro's `git_stub` default (n8) apply, and drops each `excluded` line whose test now passes on the stub or behind its `host_git_until` marker.
- **Hermetic cmake from the BCR is within the rules:** nix provides `cmake` (`flake.nix`), and the migration's rule is that what nix provides comes through Bazel (as protoc did, `toolchains_protoc`). A new `bazel_dep` of that kind is pre-approved by the rule; libwebrtc (not in nix) is not, which is one reason LiveKit is left to a later streak.
- **Complexity 5** is a warning that the boundary may be wrong: if the cmake annotation does not hold, split the node — `tddy-zed-extensions` + cmake alone, then the four dependents — rather than growing it.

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

- [x] Record initial discovery (`2026-12-22-bazel-rust-2-zed-cmake-initial-discovery.md`)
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
