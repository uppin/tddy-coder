# Changeset: Bazel for the Rust crates, streak 2 — the crate sweep: five undiagnosed exclusions

**Date**: 2026-12-23
**Status**: 🚧 In Progress
**Type**: Feature (build infrastructure)
**Complexity**: 4 — root-causing five failures, one of them a crash in wasmtime's macOS trap handler
**Snapshot mode:** full
**Branch**: `feature/bazel-rust-2/crate-sweep` · **Title**: `build(bazel): root-cause the five undiagnosed test exclusions of the crate stack (#bazel-rust-2 20/20)`

## Prerequisites

- [`2026-12-22-bazel-tests-tddy-zed-extensions.md`](../todo/2026-12-22-bazel-tests-tddy-zed-extensions.md), [`…-tddy-index-daemon.md`](../todo/2026-12-22-bazel-tests-tddy-index-daemon.md), [`…-tddy-host-roster.md`](../todo/2026-12-22-bazel-tests-tddy-host-roster.md), [`…-tddy-agent-launch.md`](../todo/2026-12-22-bazel-tests-tddy-agent-launch.md) — the rows for the five files are ✅ RESOLVED HERE when a file runs, or rewritten with the proven cause when it does not.
- Code issues: none claimed by an open PR.

## Summary and background

The crate stack (#1314–#1317) left five test files out with the cause not found: `tddy-zed-extensions`' `language_server_acceptance` (the test process aborts, SIGABRT, about 1 run in 20 under host load — wasmtime's macOS Mach-port trap-handler thread, so possibly a real crash for the daemon and Desktop), `tddy-index-daemon`'s `code_index_service_acceptance` and `live_plans_acceptance` (plan applies), and `tddy-host-roster`'s `host_launch_tools_shim_acceptance` and `tddy-agent-launch`'s `host_launch_delivery_acceptance` (the `send` answer is not one JSON line). Flaky is red: each is root-caused here, fixed in the open layer and re-enabled, or its TODO records the proven cause.

Out of scope: host tools (tmux, sshd, rg, qemu), seatbelt, host git, LiveKit and Tauri.

## Responsibility

- the cause of each of the five, found by reproduction (the wasmtime abort under parallel load at 8 jobs; the `send` answer through `bazel run -- --nocapture`; the plan applies compared with cargo)
- the fix, where it is Bazel-side (a macro option, `BUILD.bazel`, a test's path lookup) or a defect in the code under test; a change to production wasmtime configuration is called out in the PR and the report
- the `excluded_tests` lines, the `bazel/acceptance/crate-sweep.txt` list, the four crate TODOs and lesson 56

## Boundaries

- No fix by serialising a test, `--spawn_strategy=local` or `no-sandbox`: they hide a race (operator, flaky is red)
- No change to `Cargo.toml`, `Cargo.lock`, `flake.nix`, `./test`, `./dev`; no CI job
- A Rust change is the smallest that removes the cause and keeps cargo green

## Placement

**Streak:** `#bazel-rust-2` — n20 (a sweep node, after n19)
**Unit:** stack `sibling-sources` — position 11 (… · n18 · n19 · **n20**), on `feature/bazel-rust-2/zed-cmake`
**Why stacked:** it changes the crates n18 and n19 moved, and reads their TODOs

## Dependencies

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n19 (#1317)` zed-cmake | `tddy-zed-extensions`, `tddy-index-daemon`, `tddy-lsp-executor`, `tddy-tools`, `tddy-sandbox-app` on Bazel, the cmake toolchain | re-enables two of their files | rework the cmake toolchain |
| `n18 (#1316)` agent-launch | `tddy-agent-launch`, `tddy-host-roster` on Bazel | re-enables their `send` tests | touch their other exclusions |

## Draft PR contract

The first push: `bazel/acceptance/crate-sweep.txt` (below) and this changeset. Red: the five labels do not exist (`no such target`), the files being `excluded`.

## Green wave

**Wave:** 8 · **Greenable independently:** once n19 (#1317) is on its branch · **Blocks:** none

## Scope

- [ ] `language_server_acceptance`: reproduce the SIGABRT under load, root-cause it, fix it, 20/20 at 8 jobs, re-enable
- [ ] `host_launch_tools_shim_acceptance` and `host_launch_delivery_acceptance`: root-cause the non-JSON `send` answer, fix or record the proof
- [ ] `code_index_service_acceptance` and `live_plans_acceptance`: root-cause the plan applies, fix or record the proof
- [ ] `scripts/bazel-acceptance.sh bazel/acceptance/crate-sweep.txt`, then `--all`; the stress run
- [ ] Lesson 56 in the skill; cause TODOs updated

## Acceptance tests

**Check:** `scripts/bazel-acceptance.sh bazel/acceptance/crate-sweep.txt` (exit 0), then `scripts/bazel-acceptance.sh --all`.

`bazel/acceptance/crate-sweep.txt`:

```
test  //packages/tddy-zed-extensions:test-language_server_acceptance
test  //packages/tddy-index-daemon:test-code_index_service_acceptance
test  //packages/tddy-index-daemon:test-live_plans_acceptance
test  //packages/tddy-host-roster:test-host_launch_tools_shim_acceptance
test  //packages/tddy-agent-launch:test-host_launch_delivery_acceptance
```
