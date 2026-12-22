# Changeset: Bazel for the Rust crates, streak 2 — build sandbox-runner, sandbox-darwin, screen-sharing and the sandbox testkit with Bazel

**Date**: 2026-12-22
**Status**: 🚧 In Progress
**Type**: Feature (build infrastructure)
**Complexity**: 3 — five crates, two binaries, macOS sandbox tests that will mostly stay excluded
**Snapshot mode:** full
**PR**: [#1313](https://github.com/uppin/tddy-coder/pull/1313) · **Branch**: `feature/bazel-rust-2/sandbox-runner` · **Title**: `build(bazel): build sandbox-runner, sandbox-darwin, screen-sharing and the sandbox testkit with Bazel (#bazel-rust-2 12/19)`

## Initial Discovery

See [`./2026-12-22-bazel-rust-2-sandbox-runner-initial-discovery.md`](./2026-12-22-bazel-rust-2-sandbox-runner-initial-discovery.md).

## Prerequisites

Step 2b verdicts (`docs/dev/todo/` and `packages/*/docs/code-issues/`):

- [`2026-12-22-bazel-protobuf-codegen-build-scripts.md`](../todo/2026-12-22-bazel-protobuf-codegen-build-scripts.md) — 🔶 partly: this node closes (5 rows); the record stays for the rest
- [`2026-11-28-bazel9-feasibility.md`](../todo/2026-11-28-bazel9-feasibility.md) — informs, not resolved; nobody deletes it
- Code issues in this node's crates — **unrelated**: code-shape findings; this node adds Bazel files and changes Rust only where Bazel needs it. None is claimed by an open PR.

## Affected packages

- [`tddy-model-registry`](../../../packages/tddy-model-registry/)
- [`tddy-sandbox-runner`](../../../packages/tddy-sandbox-runner/)
- [`tddy-screen-sharing`](../../../packages/tddy-screen-sharing/)
- [`tddy-sandbox-darwin`](../../../packages/tddy-sandbox-darwin/)
- [`tddy-sandbox-testkit`](../../../packages/tddy-sandbox-testkit/)
- Bazel layer: `bazel/acceptance/sandbox-runner.txt`, root `BUILD.bazel`

## Related feature documentation

- PRD: [`docs/ft/build/1-WIP/PRD-2026-12-22-bazel-rust-2-sandbox-runner.md`](../../ft/build/1-WIP/PRD-2026-12-22-bazel-rust-2-sandbox-runner.md) (amends [`docs/ft/build/bazel.md`](../../ft/build/bazel.md) at wrap)
- Guide: [`docs/dev/guides/bazel.md`](../guides/bazel.md) · Skill: [`migration-to-bazel`](../../../.agents/skills/migration-to-bazel/SKILL.md)

## Summary and background

Layers 8–10: `model-registry`, `sandbox-runner` (lib + bin), `screen-sharing`, then `sandbox-darwin`, then `sandbox-testkit` (the test crate split out in #1304). The runner and darwin crates are what the VM and session crates need next.

Streak `#bazel-rust-2` continues `#bazel-rust` (PRs #1292–#1304): it moves the crates that wait on `tddy-service` onto Bazel, wave by wave up the `cargo metadata` graph, and burns down the tests streak 1 excluded, one cause per PR. LiveKit/webrtc and Tauri are left to a later streak (`docs/dev/todo/2026-12-22-bazel-rust-3-native-sdks.md`, written by n19).

## Responsibility

- `packages/tddy-model-registry/BUILD.bazel`
- `packages/tddy-sandbox-runner/BUILD.bazel`
- `packages/tddy-screen-sharing/BUILD.bazel`
- `packages/tddy-sandbox-darwin/BUILD.bazel`
- `packages/tddy-sandbox-testkit/BUILD.bazel`
- `bazel/acceptance/sandbox-runner.txt` — this node's acceptance list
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

**Streak:** `#bazel-rust-2` — n12 of 19
**Unit:** stack `sibling-sources` — position 6 of 10 (n1 · n2 · n7 · n9 · n10 · **n12** · n14 · n17 · n18 · n19)
**Base:** `feature/bazel-rust-2/workflow-recipes` (n10)
**Snapshot mode:** full — Bazel and Rust paths; `scripts/ci-web-only.ts` classifies them `full`, the worktree builds Rust normally
**Why stacked:** in stack `sibling-sources` because n9, n1 sits below it; above n10 only because `gh stack` needs a line (flattening — see Green wave)

## Dependencies

What each node this PR depends on delivers that this PR consumes. These surfaces are **theirs to create**; implementing one here collides with the PR that owns it.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n9 (#1311)` daemon-kernel (`feature/bazel-rust-2/daemon-kernel`) | Bazel targets for `tddy-acp`, `tddy-coding-subagent`, `tddy-daemon-kernel`, `tddy-daemon-auth`, `tddy-spawn`, `tddy-telegram`, `tddy-terminal-rpc`, `tddy-worktree-service`, `tddy-app-debug`, `tddy-host-service`, `tddy-tool-engine` | its crates depend on these targets (a behaviour need: they must build first) | change its `BUILD.bazel` files, its macro options or its acceptance list — ask its owner |
| `n1 (#1306)` sibling-sources (`feature/bazel-rust-2/sibling-sources`) | `<name>-cargo-files` per crate, `//:cargo-files-off-bazel`, the satellite tests' `test_data` | its crates leave `//:cargo-files-off-bazel` and their `-cargo-files` join the satellite tests' `test_data` | change its `BUILD.bazel` files, its macro options or its acceptance list — ask its owner |

## Draft PR contract

The first push of this PR — commit 2, never this PR's deliverable:

- `bazel/acceptance/sandbox-runner.txt`, the acceptance list below
- the TODO of every crate whose tests the list marks `excluded`, so the runner's `excluded` check passes and the only failure is the missing targets
- Red reason: the listed packages have no `BUILD.bazel`, so every label is unknown (`no such package`). `/green` adds the Bazel files in this same PR until the list passes.

## Green wave

**Wave:** 4 of 7
**Greenable independently:** once n9 (#1311) is green: `bazel build` of this node's targets needs theirs (a behaviour need, not only a surface)
**Concurrent with:** n13
**Blocks:** n14, n17, n19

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

- [ ] Bazel targets for `tddy-model-registry`, `tddy-sandbox-runner`, `tddy-screen-sharing`, `tddy-sandbox-darwin`, `tddy-sandbox-testkit` through `tddy_rust_crate`, features as cargo resolves them
- [ ] `bazel/acceptance/sandbox-runner.txt` passes with `scripts/bazel-acceptance.sh`, without nix on `PATH`
- [ ] `scripts/bazel-acceptance.sh --all` still passes (no earlier list regressed)
- [ ] Every excluded test recorded in its crate's TODO with the reason it failed when run
- [ ] Lessons recorded in the `migration-to-bazel` skill
- [ ] cargo, nix, `./test` and CI unchanged — the PR's CI run is green

## Technical changes

### State A

After n10: Bazel builds and tests every crate of the earlier nodes. This node's crates have no `BUILD.bazel`; they are in `//:cargo-files-off-bazel`.

### State B

`scripts/bazel-acceptance.sh bazel/acceptance/sandbox-runner.txt` passes (and `--all`): every crate below builds under Bazel, every planned test target is green, every excluded test is recorded in a TODO with the cause it failed for.

### Delta

| Crate | Targets | In-crate tests | `tests/*.rs` | Features (cargo-resolved) | Workspace deps (normal · build) | Build script |
|---|---|---|---|---|---|---|
| [`tddy-model-registry`](../../../packages/tddy-model-registry/) | lib | 3 (`unit_tests = False`: tddy-daemon) | 6 | — | `tddy-acp`, `tddy-daemon-kernel`, `tddy-discovery`, `tddy-fs`, `tddy-rpc`, `tddy-service`, `tddy-task`, `tddy-tool-engine` | — |
| [`tddy-sandbox-runner`](../../../packages/tddy-sandbox-runner/) | lib · bin `tddy-sandbox-runner` | 38 | 10 | — | `tddy-agent-backend`, `tddy-core`, `tddy-discovery`, `tddy-fs`, `tddy-pty`, `tddy-rpc`, `tddy-sandbox`, `tddy-service`, `tddy-stdio`, `tddy-task`, `tddy-tool-engine` | — |
| [`tddy-screen-sharing`](../../../packages/tddy-screen-sharing/) | lib | 19 (`unit_tests = False`: tddy-livekit) | 10 | — | `tddy-core`, `tddy-credentials`, `tddy-daemon-extensions`, `tddy-daemon-kernel`, `tddy-host-service`, `tddy-rpc`, `tddy-service`, `tddy-ssh-key` | — |
| [`tddy-sandbox-darwin`](../../../packages/tddy-sandbox-darwin/) | lib | 18 | 7 | — | `tddy-fs`, `tddy-sandbox`, `tddy-sandbox-runner`, `tddy-service` | — |
| [`tddy-sandbox-testkit`](../../../packages/tddy-sandbox-testkit/) | lib | 0 | 0 | — | `tddy-sandbox-darwin`, `tddy-sandbox-runner` | — |

## Green steps

Numbered; `/green` works them in order and ticks them here and in the PR's Progress section.

1. [ ] Rebase onto `feature/bazel-rust-2/workflow-recipes` (`/pr-stack-rebase`) and check the predecessor is green there: `scripts/bazel-acceptance.sh bazel/acceptance/workflow-recipes.txt`. Then run this node's list: every label is unknown (`no such package`) — the red the contract promised.
2. [ ] Write one `packages/<crate>/BUILD.bazel` per crate (`tddy_rust_crate`): workspace deps by label from the Delta table, `crate_features` from `cargo metadata`'s resolve graph (lesson 15; a self dev-dependency with features counts, lesson 20), `bins` / `alias` for binaries (lessons 25, 28), `unit_tests = False` where the Delta table says so (lesson 29). Order: dependencies first, `tddy-model-registry` → `tddy-sandbox-runner` → `tddy-screen-sharing` → `tddy-sandbox-darwin` → `tddy-sandbox-testkit`.
3. [ ] Re-enable what waited on `tddy-sandbox-testkit` / `tddy-sandbox-runner` (lesson 38): `grep -rn 'tddy-sandbox-testkit\|tddy-sandbox-runner' docs/dev/todo`.
4. [ ] Take every planned `excluded_tests` entry out, run the list once, and put back only the files that fail (lesson 34); tell a sandbox cause from a build cause with `--spawn_strategy=local` (lesson 31). An in-crate test that needs a host tool is skipped by full name (`unit_test_skips`, lesson 24). Rewrite each crate's TODO to the final set and its real causes.
5. [ ] A third-party build script that fails: a `crate.annotation` in `MODULE.bazel` only after it actually failed (lesson 19); more than an annotation → exclude the crate, write its TODO and tell the orchestrator at once (skill rule).
6. [ ] Diff `bazel query 'kind(rust_test, //packages/<crate>:all)'` against the list's `test` lines for every crate, and add the zero-test `-unit` targets the screen missed (lessons 27, 28).
7. [ ] Negative control on one crate with an `fs_port.rs` guard: plant `std::fs::read("x")` in its `src/lib.rs`, run `test-fs_port`, expect a failure naming the line, restore (lesson 13).
8. [ ] n1's rule: these crates leave `//:cargo-files-off-bazel` and their `-cargo-files` join the satellite tests' `test_data` (`packages/tddy-daemon-extensions/BUILD.bazel`); `test //packages/tddy-daemon-extensions:test-livekit_is_a_satellite` stays green.
9. [ ] Re-enable what these crates unblock (lesson 38): `grep -rn 'excluded crate tddy-model-registry\|excluded crate tddy-sandbox-runner\|excluded crate tddy-screen-sharing …' docs/dev/todo` (every crate of this node), and `unit_tests = False` crates whose blocker is now on Bazel; move each back and add it to this node's list.
10. [ ] `scripts/bazel-acceptance.sh bazel/acceptance/sandbox-runner.txt`, then `scripts/bazel-acceptance.sh --all`.
11. [ ] Update the cause TODOs (`2026-12-22-bazel-protobuf-codegen-build-scripts.md` and the others naming these crates): drop the rows of the crates now on Bazel; a record with no row left is ✅ RESOLVED HERE.
12. [ ] Record every lesson in the skill (§ Lessons learned, newest last, with this PR's number); the guide's *What is not on Bazel* and `docs/ft/build/bazel.md`'s status line are updated at wrap.
13. [ ] Commit, push (`git push origin HEAD`); CI's cargo run is the proof nothing in cargo broke.

## Testing plan

**Level:** build + test targets under Bazel, run by `scripts/bazel-acceptance.sh`. The acceptance is that the crates' **existing** tests run, unchanged, under Bazel; a Rust change (where Responsibility allows one) carries its own cargo test.
**Why this level:** the deliverable is a build; its only observable behaviour is that the targets build and the tests pass in Bazel's sandbox without nix. A cargo test cannot observe that.
**Regression:** `--all` re-runs every earlier list; CI's cargo run proves the Bazel files broke nothing in the cargo build.

## Acceptance tests

**Check:** `scripts/bazel-acceptance.sh bazel/acceptance/sandbox-runner.txt` (exit 0), then `scripts/bazel-acceptance.sh --all`.

**Red (pass 2, 2026-12-22):** `scripts/bazel-acceptance.sh bazel/acceptance/sandbox-runner.txt` exits 1: every label of the 5 packages without a `BUILD.bazel` is `no such package`; the runner's `excluded` check passes against the crates' TODO files (4 written or extended), so the missing targets are the only failure.

`bazel/acceptance/sandbox-runner.txt`:

```
# build(bazel): build sandbox-runner, sandbox-darwin, screen-sharing and the sandbox testkit with Bazel (#bazel-rust-2 12/19)
# Checked with: scripts/bazel-acceptance.sh bazel/acceptance/sandbox-runner.txt
build //packages/tddy-model-registry:tddy-model-registry
test  //packages/tddy-model-registry:test-fs_port
test  //packages/tddy-model-registry:test-model_acp_service_acceptance
test  //packages/tddy-model-registry:test-model_registry_reserved_names_unit
test  //packages/tddy-model-registry:test-ollama_provider_client_integration
excluded packages/tddy-model-registry/tests/model_registry_service_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-model-registry.md
excluded packages/tddy-model-registry/tests/model_registry_store_unit.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-model-registry.md
build //packages/tddy-sandbox-runner:tddy-sandbox-runner
build //packages/tddy-sandbox-runner:bin-tddy-sandbox-runner
test  //packages/tddy-sandbox-runner:tddy-sandbox-runner-unit
test  //packages/tddy-sandbox-runner:test-egress_allowlist_relay_acceptance
test  //packages/tddy-sandbox-runner:test-fs_port
test  //packages/tddy-sandbox-runner:test-hook_report_relay
test  //packages/tddy-sandbox-runner:test-host_relay_dispatch
test  //packages/tddy-sandbox-runner:test-host_relay_terminal_events
test  //packages/tddy-sandbox-runner:test-in_jail_tool_dispatch
test  //packages/tddy-sandbox-runner:test-in_jail_tool_dispatch_logging
test  //packages/tddy-sandbox-runner:test-secret_envs
test  //packages/tddy-sandbox-runner:test-uds_session_channel
excluded packages/tddy-sandbox-runner/tests/runner_cli_surface.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-sandbox-runner.md
build //packages/tddy-screen-sharing:tddy-screen-sharing
test  //packages/tddy-screen-sharing:test-fs_port
test  //packages/tddy-screen-sharing:test-screen_sharing_record_propagation
test  //packages/tddy-screen-sharing:test-screen_sharing_records_unit
test  //packages/tddy-screen-sharing:test-screen_sharing_service_acceptance
test  //packages/tddy-screen-sharing:test-session_vault_target_store_acceptance
excluded packages/tddy-screen-sharing/tests/bridge_readiness_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-screen-sharing.md
excluded packages/tddy-screen-sharing/tests/dead_vnc_service_removed.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-screen-sharing.md
excluded packages/tddy-screen-sharing/tests/host_desktop_sign_in_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-screen-sharing.md
excluded packages/tddy-screen-sharing/tests/ios_simulator_targets_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-screen-sharing.md
excluded packages/tddy-screen-sharing/tests/x11_channels_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-screen-sharing.md
build //packages/tddy-sandbox-darwin:tddy-sandbox-darwin
test  //packages/tddy-sandbox-darwin:tddy-sandbox-darwin-unit
test  //packages/tddy-sandbox-darwin:test-fs_port
test  //packages/tddy-sandbox-darwin:test-unbundle_tools_dependency_dropped
excluded packages/tddy-sandbox-darwin/tests/profile_loopback_validity.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-sandbox-darwin.md
excluded packages/tddy-sandbox-darwin/tests/sandbox_runner_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-sandbox-darwin.md
excluded packages/tddy-sandbox-darwin/tests/sandbox_runner_behavior_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-sandbox-darwin.md
excluded packages/tddy-sandbox-darwin/tests/seatbelt_confinement_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-sandbox-darwin.md
excluded packages/tddy-sandbox-darwin/tests/secret_channel.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-sandbox-darwin.md
build //packages/tddy-sandbox-testkit:tddy-sandbox-testkit
test  //packages/tddy-sandbox-testkit:tddy-sandbox-testkit-unit
```

### Excluded tests

| Test | Why it is left out (grep screen) | TODO |
|---|---|---|
| `packages/tddy-model-registry/tests/model_registry_service_acceptance.rs` | uses excluded crate tddy-daemon; uses excluded crate tddy-session-lifecycle | `docs/dev/todo/2026-12-22-bazel-tests-tddy-model-registry.md` |
| `packages/tddy-model-registry/tests/model_registry_store_unit.rs` | writes and runs an executable | `docs/dev/todo/2026-12-22-bazel-tests-tddy-model-registry.md` |
| `packages/tddy-model-registry/src (unit tests)` | uses excluded crate tddy-daemon | `docs/dev/todo/2026-12-22-bazel-tests-tddy-model-registry.md` |
| `packages/tddy-sandbox-runner/tests/runner_cli_surface.rs` | spawns a child process; runs a workspace binary | `docs/dev/todo/2026-12-22-bazel-tests-tddy-sandbox-runner.md` |
| `packages/tddy-screen-sharing/tests/bridge_readiness_acceptance.rs` | spawns a child process | `docs/dev/todo/2026-12-22-bazel-tests-tddy-screen-sharing.md` |
| `packages/tddy-screen-sharing/tests/dead_vnc_service_removed.rs` | reads sibling packages | `docs/dev/todo/2026-12-22-bazel-tests-tddy-screen-sharing.md` |
| `packages/tddy-screen-sharing/tests/host_desktop_sign_in_acceptance.rs` | spawns a child process | `docs/dev/todo/2026-12-22-bazel-tests-tddy-screen-sharing.md` |
| `packages/tddy-screen-sharing/tests/ios_simulator_targets_acceptance.rs` | spawns a child process | `docs/dev/todo/2026-12-22-bazel-tests-tddy-screen-sharing.md` |
| `packages/tddy-screen-sharing/tests/x11_channels_acceptance.rs` | spawns a child process | `docs/dev/todo/2026-12-22-bazel-tests-tddy-screen-sharing.md` |
| `packages/tddy-screen-sharing/src (unit tests)` | uses excluded crate tddy-livekit | `docs/dev/todo/2026-12-22-bazel-tests-tddy-screen-sharing.md` |
| `packages/tddy-sandbox-darwin/tests/profile_loopback_validity.rs` | spawns a child process; needs a sandbox | `docs/dev/todo/2026-12-22-bazel-tests-tddy-sandbox-darwin.md` |
| `packages/tddy-sandbox-darwin/tests/sandbox_runner_acceptance.rs` | runs a workspace binary; writes and runs an executable | `docs/dev/todo/2026-12-22-bazel-tests-tddy-sandbox-darwin.md` |
| `packages/tddy-sandbox-darwin/tests/sandbox_runner_behavior_acceptance.rs` | runs a workspace binary | `docs/dev/todo/2026-12-22-bazel-tests-tddy-sandbox-darwin.md` |
| `packages/tddy-sandbox-darwin/tests/seatbelt_confinement_acceptance.rs` | spawns a child process; needs a sandbox | `docs/dev/todo/2026-12-22-bazel-tests-tddy-sandbox-darwin.md` |
| `packages/tddy-sandbox-darwin/tests/secret_channel.rs` | needs a sandbox | `docs/dev/todo/2026-12-22-bazel-tests-tddy-sandbox-darwin.md` |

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

- [x] Record initial discovery (`2026-12-22-bazel-rust-2-sandbox-runner-initial-discovery.md`)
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
