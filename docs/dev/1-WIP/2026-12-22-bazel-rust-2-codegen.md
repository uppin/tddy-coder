# Changeset: Bazel for the Rust crates, streak 2 — build tddy-service, tddy-supervisor and tddy-build with their protobuf build scripts

**Date**: 2026-12-22
**Status**: 🚧 In Progress
**Type**: Feature (build infrastructure)
**Complexity**: 4 — three crates, two macro options, a build script with #[path] modules that rewrites its own OUT_DIR output
**Snapshot mode:** full
**PR**: [#1307](https://github.com/uppin/tddy-coder/pull/1307) · **Branch**: `feature/bazel-rust-2/codegen` · **Title**: `build(bazel): build tddy-service, tddy-supervisor and tddy-build with their protobuf build scripts (#bazel-rust-2 2/19)`

## Initial Discovery

See [`./2026-12-22-bazel-rust-2-codegen-initial-discovery.md`](./2026-12-22-bazel-rust-2-codegen-initial-discovery.md).

## Prerequisites

Step 2b verdicts (`docs/dev/todo/` and `packages/*/docs/code-issues/`):

- [`2026-12-22-bazel-tests-tddy-connectrpc.md`](../todo/2026-12-22-bazel-tests-tddy-connectrpc.md) — ✅ RESOLVED HERE (this node closes it; `/wrap-context-docs` deletes it)
- [`2026-12-22-bazel-protobuf-codegen-build-scripts.md`](../todo/2026-12-22-bazel-protobuf-codegen-build-scripts.md) — 🔶 partly: this node closes (rows `tddy-build`, `tddy-service`, `tddy-supervisor`); the record stays for the rest
- [`2026-11-28-bazel9-feasibility.md`](../todo/2026-11-28-bazel9-feasibility.md) — informs, not resolved; nobody deletes it
- Code issues in this node's crates — **unrelated**: code-shape findings; this node adds Bazel files and changes Rust only where Bazel needs it. None is claimed by an open PR.

## Affected packages

- [`tddy-supervisor`](../../../packages/tddy-supervisor/)
- [`tddy-build`](../../../packages/tddy-build/)
- [`tddy-service`](../../../packages/tddy-service/)
- Bazel layer: `bazel/rust.bzl`, `bazel/acceptance/codegen.txt`, root `BUILD.bazel`

## Related feature documentation

- PRD: [`docs/ft/build/1-WIP/PRD-2026-12-22-bazel-rust-2-codegen.md`](../../ft/build/1-WIP/PRD-2026-12-22-bazel-rust-2-codegen.md) (amends [`docs/ft/build/bazel.md`](../../ft/build/bazel.md) at wrap)
- Guide: [`docs/dev/guides/bazel.md`](../guides/bazel.md) · Skill: [`migration-to-bazel`](../../../.agents/skills/migration-to-bazel/SKILL.md)

## Summary and background

The three protobuf-codegen roots go onto Bazel: `tddy-supervisor` (prost + the workspace generator `tddy-codegen`), `tddy-build` (prost with serde attributes) and `tddy-service` (29 `compile_protos` calls in four `#[path]` modules, tonic, and a fix-up of its own `OUT_DIR` output). This unblocks every crate that reaches `tddy-service` — 74 of the 79 still off Bazel.

Streak `#bazel-rust-2` continues `#bazel-rust` (PRs #1292–#1304): it moves the crates that wait on `tddy-service` onto Bazel, wave by wave up the `cargo metadata` graph, and burns down the tests streak 1 excluded, one cause per PR. LiveKit/webrtc and Tauri are left to a later streak (`docs/dev/todo/2026-12-22-bazel-rust-3-native-sdks.md`, written by n19).

## Responsibility

- `packages/tddy-supervisor/BUILD.bazel`
- `packages/tddy-build/BUILD.bazel`
- `packages/tddy-service/BUILD.bazel`
- `bazel/rust.bzl` — `build_deps` — workspace crates the build script depends on (labels; `tddy-codegen`), added to the `cargo_build_script`'s `deps` next to `all_crate_deps(build = True)`; `build_script_srcs` — extra Rust sources of the build script (`build/*.rs` behind `#[path]`) and files it `include_str!`s, given to the `cargo_build_script` as `srcs` / `compile_data`
- `bazel/acceptance/codegen.txt` — this node's acceptance list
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

**Streak:** `#bazel-rust-2` — n2 of 19
**Unit:** stack `sibling-sources` — position 2 of 10 (n1 · **n2** · n7 · n9 · n10 · n12 · n14 · n17 · n18 · n19)
**Base:** `feature/bazel-rust-2/sibling-sources` (n1)
**Snapshot mode:** full — Bazel and Rust paths; `scripts/ci-web-only.ts` classifies them `full`, the worktree builds Rust normally
**Why stacked:** n1 — its crates leave `//:cargo-files-off-bazel` and their `-cargo-files` join the satellite tests' `test_data`

## Dependencies

What each node this PR depends on delivers that this PR consumes. These surfaces are **theirs to create**; implementing one here collides with the PR that owns it.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n1 (#1306)` sibling-sources (`feature/bazel-rust-2/sibling-sources`) | `<name>-cargo-files` per crate, `//:cargo-files-off-bazel`, the satellite tests' `test_data` | its crates leave `//:cargo-files-off-bazel` and their `-cargo-files` join the satellite tests' `test_data` | change its `BUILD.bazel` files, its macro options or its acceptance list — ask its owner |

## Draft PR contract

The first push of this PR — commit 2, never this PR's deliverable:

- `bazel/acceptance/codegen.txt`, the acceptance list below
- the TODO of every crate whose tests the list marks `excluded`, so the runner's `excluded` check passes and the only failure is the missing targets
- Red reason: the listed packages have no `BUILD.bazel`, so every label is unknown (`no such package`). `/green` adds the Bazel files in this same PR until the list passes.

## Green wave

**Wave:** 1 of 7
**Greenable independently:** yes — its tests need only `master` plus its own changes (its other links are surface or flattening)
**Concurrent with:** n1 (#1306), n3, n4, n5, n6
**Blocks:** n7, n14, n19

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

- [ ] Bazel targets for `tddy-supervisor`, `tddy-build`, `tddy-service` through `tddy_rust_crate`, features as cargo resolves them
- [ ] `bazel/acceptance/codegen.txt` passes with `scripts/bazel-acceptance.sh`, without nix on `PATH`
- [ ] `scripts/bazel-acceptance.sh --all` still passes (no earlier list regressed)
- [ ] Every excluded test recorded in its crate's TODO with the reason it failed when run
- [ ] Lessons recorded in the `migration-to-bazel` skill
- [ ] cargo, nix, `./test` and CI unchanged — the PR's CI run is green

## Technical changes

### State A

After n1: Bazel builds and tests every crate of the earlier nodes. This node's crates have no `BUILD.bazel`; they are in `//:cargo-files-off-bazel`.

### State B

`scripts/bazel-acceptance.sh bazel/acceptance/codegen.txt` passes (and `--all`): every crate below builds under Bazel, every planned test target is green, every excluded test is recorded in a TODO with the cause it failed for.

### Delta

| Crate | Targets | In-crate tests | `tests/*.rs` | Features (cargo-resolved) | Workspace deps (normal · build) | Build script |
|---|---|---|---|---|---|---|
| [`tddy-supervisor`](../../../packages/tddy-supervisor/) | lib · bin `tddy-supervisor` | 236 | 15 | — | `tddy-fs`, `tddy-rpc`, `tddy-stdio`, `tddy-users-file` · build: `tddy-codegen` | yes |
| [`tddy-build`](../../../packages/tddy-build/) | lib | 43 | 7 | — | `tddy-actions`, `tddy-fs`, `tddy-task` | yes |
| [`tddy-service`](../../../packages/tddy-service/) | lib | 113 (`unit_tests = False`: tddy-workflow-recipes) | 12 | — | `tddy-core`, `tddy-fs`, `tddy-rpc`, `tddy-tui`, `tddy-workflow` · build: `tddy-codegen` | yes |

## Green steps

Numbered; `/green` works them in order and ticks them here and in the PR's Progress section.

1. [ ] Rebase onto `feature/bazel-rust-2/sibling-sources` (`/pr-stack-rebase`) and check the predecessor is green there: `scripts/bazel-acceptance.sh bazel/acceptance/sibling-sources.txt`. Then run this node's list: every label is unknown (`no such package`) — the red the contract promised.
2. [ ] Macro options this node owns, own commit, defaults keep every existing caller unchanged (`--all` stays green): `build_deps` — workspace crates the build script depends on (labels; `tddy-codegen`), added to the `cargo_build_script`'s `deps` next to `all_crate_deps(build = True)`; `build_script_srcs` — extra Rust sources of the build script (`build/*.rs` behind `#[path]`) and files it `include_str!`s, given to the `cargo_build_script` as `srcs` / `compile_data`.
3. [ ] Write one `packages/<crate>/BUILD.bazel` per crate (`tddy_rust_crate`): workspace deps by label from the Delta table, `crate_features` from `cargo metadata`'s resolve graph (lesson 15; a self dev-dependency with features counts, lesson 20), `bins` / `alias` for binaries (lessons 25, 28), `unit_tests = False` where the Delta table says so (lesson 29). Order: dependencies first, `tddy-supervisor` → `tddy-build` → `tddy-service`.
4. [ ] Macro first, its own commit: `build_deps` and `build_script_srcs` on `tddy_rust_crate` (both default empty, so every existing caller is unchanged; `--all` stays green).
5. [ ] `tddy-supervisor` first (24-line script): `build_script = True, protoc = True, build_deps = ["//packages/tddy-codegen"]`; confirm `PROTOC` comes from the toolchain (`bazel aquery … | grep -o 'PROTOC=[^,]*'`, lesson 23).
6. [ ] `tddy-build`: `build_script = True, protoc = True`.
7. [ ] `tddy-service`: `build_script_srcs = glob(["build/*.rs"]) + ["exec_tool_tonic_adapter_supplement.rs"]`, `build_deps = ["//packages/tddy-codegen"]`; check `tddy-codegen` is built with feature `tonic` for the exec configuration too (lesson 15). Its in-crate tests import `tddy-workflow-recipes` (off Bazel until n10) → `unit_tests = False`, named in its TODO.
8. [ ] Re-enable `tddy-connectrpc`'s `acceptance.rs` (it waited only on `tddy-service`, lesson 38): drop it from `excluded_tests` and from `rpc-transports.txt`, add its `test` line to this node's list.
9. [ ] Follow n1's rule: the three crates leave `cargo-files-off-bazel` and their `-cargo-files` join the satellite tests' `test_data`.
10. [ ] Update `2026-12-22-bazel-protobuf-codegen-build-scripts.md`: the three roots are done; `terminal-rpc` (n9) and `index-daemon` (n19) remain.
11. [ ] Take every planned `excluded_tests` entry out, run the list once, and put back only the files that fail (lesson 34); tell a sandbox cause from a build cause with `--spawn_strategy=local` (lesson 31). An in-crate test that needs a host tool is skipped by full name (`unit_test_skips`, lesson 24). Rewrite each crate's TODO to the final set and its real causes.
12. [ ] A third-party build script that fails: a `crate.annotation` in `MODULE.bazel` only after it actually failed (lesson 19); more than an annotation → exclude the crate, write its TODO and tell the orchestrator at once (skill rule).
13. [ ] Diff `bazel query 'kind(rust_test, //packages/<crate>:all)'` against the list's `test` lines for every crate, and add the zero-test `-unit` targets the screen missed (lessons 27, 28).
14. [ ] Negative control on one crate with an `fs_port.rs` guard: plant `std::fs::read("x")` in its `src/lib.rs`, run `test-fs_port`, expect a failure naming the line, restore (lesson 13).
15. [ ] n1's rule: these crates leave `//:cargo-files-off-bazel` and their `-cargo-files` join the satellite tests' `test_data` (`packages/tddy-daemon-extensions/BUILD.bazel`); `test //packages/tddy-daemon-extensions:test-livekit_is_a_satellite` stays green.
16. [ ] Re-enable what these crates unblock (lesson 38): `grep -rn 'excluded crate tddy-supervisor\|excluded crate tddy-build\|excluded crate tddy-service' docs/dev/todo` (every crate of this node), and `unit_tests = False` crates whose blocker is now on Bazel; move each back and add it to this node's list.
17. [ ] `scripts/bazel-acceptance.sh bazel/acceptance/codegen.txt`, then `scripts/bazel-acceptance.sh --all`.
18. [ ] Update the cause TODOs (`2026-12-22-bazel-protobuf-codegen-build-scripts.md` and the others naming these crates): drop the rows of the crates now on Bazel; a record with no row left is ✅ RESOLVED HERE.
19. [ ] Record every lesson in the skill (§ Lessons learned, newest last, with this PR's number); the guide's *What is not on Bazel* and `docs/ft/build/bazel.md`'s status line are updated at wrap.
20. [ ] Commit, push (`git push origin HEAD`); CI's cargo run is the proof nothing in cargo broke.

## Testing plan

**Level:** build + test targets under Bazel, run by `scripts/bazel-acceptance.sh`. The acceptance is that the crates' **existing** tests run, unchanged, under Bazel; a Rust change (where Responsibility allows one) carries its own cargo test.
**Why this level:** the deliverable is a build; its only observable behaviour is that the targets build and the tests pass in Bazel's sandbox without nix. A cargo test cannot observe that.
**Regression:** `--all` re-runs every earlier list; CI's cargo run proves the Bazel files broke nothing in the cargo build.

## Acceptance tests

**Check:** `scripts/bazel-acceptance.sh bazel/acceptance/codegen.txt` (exit 0), then `scripts/bazel-acceptance.sh --all`.

**Red (pass 2, 2026-12-22):** `scripts/bazel-acceptance.sh bazel/acceptance/codegen.txt` exits 1: every label is `no such package` (`packages/tddy-supervisor`, `packages/tddy-build`, `packages/tddy-service` have no `BUILD.bazel`); the runner's `excluded` check passes against the three new TODO files, so the missing targets are the only failure.

`bazel/acceptance/codegen.txt`:

```
# build(bazel): build tddy-service, tddy-supervisor and tddy-build with their protobuf build scripts (#bazel-rust-2 2/19)
# Checked with: scripts/bazel-acceptance.sh bazel/acceptance/codegen.txt
build //packages/tddy-supervisor:tddy-supervisor
build //packages/tddy-supervisor:bin-tddy-supervisor
test  //packages/tddy-supervisor:tddy-supervisor-unit
test  //packages/tddy-supervisor:test-fs_port
test  //packages/tddy-supervisor:test-supervisor_call_deadline
excluded packages/tddy-supervisor/tests/relayed_io.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-supervisor.md
excluded packages/tddy-supervisor/tests/spawn_pty.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-supervisor.md
excluded packages/tddy-supervisor/tests/supervisor_authorization.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-supervisor.md
excluded packages/tddy-supervisor/tests/supervisor_cgroups.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-supervisor.md
excluded packages/tddy-supervisor/tests/supervisor_lifecycle.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-supervisor.md
excluded packages/tddy-supervisor/tests/supervisor_names_no_coding_agent.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-supervisor.md
excluded packages/tddy-supervisor/tests/supervisor_relay.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-supervisor.md
excluded packages/tddy-supervisor/tests/supervisor_sandbox.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-supervisor.md
excluded packages/tddy-supervisor/tests/supervisor_service_environment.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-supervisor.md
excluded packages/tddy-supervisor/tests/supervisor_session_lifetime.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-supervisor.md
excluded packages/tddy-supervisor/tests/supervisor_socket_handoff.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-supervisor.md
excluded packages/tddy-supervisor/tests/supervisor_streamed_spawn.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-supervisor.md
excluded packages/tddy-supervisor/tests/supervisor_user_sockets.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-supervisor.md
build //packages/tddy-build:tddy-build
test  //packages/tddy-build:tddy-build-unit
test  //packages/tddy-build:test-fs_port
test  //packages/tddy-build:test-logging
test  //packages/tddy-build:test-manifest_open_config
test  //packages/tddy-build:test-plugin_registry
excluded packages/tddy-build/tests/build_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-build.md
excluded packages/tddy-build/tests/build_tools_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-build.md
excluded packages/tddy-build/tests/example_pipeline.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-build.md
build //packages/tddy-service:tddy-service
test  //packages/tddy-service:test-auth_passphrase_redaction
test  //packages/tddy-service:test-awaiting_user_fold_acceptance
test  //packages/tddy-service:test-conversation_row_fold_acceptance
test  //packages/tddy-service:test-conversation_row_source_marker
test  //packages/tddy-service:test-fs_port
test  //packages/tddy-service:test-linking_mints_no_session
test  //packages/tddy-service:test-screen_sharing_carries_no_passphrase
test  //packages/tddy-service:test-service_coordinates
test  //packages/tddy-service:test-session_agent_conversation_wire
test  //packages/tddy-service:test-session_proto_reserved_fields
test  //packages/tddy-service:test-subagent_conversation_replay_acceptance
excluded packages/tddy-service/tests/unbundle_service_split.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-service.md
test  //packages/tddy-connectrpc:test-acceptance
```

### Excluded tests

| Test | Why it is left out (grep screen) | TODO |
|---|---|---|
| `packages/tddy-supervisor/tests/relayed_io.rs` | spawns a child process; runs a workspace binary; needs a sandbox; writes and runs an executable | `docs/dev/todo/2026-12-22-bazel-tests-tddy-supervisor.md` |
| `packages/tddy-supervisor/tests/spawn_pty.rs` | spawns a child process; runs a workspace binary; needs a sandbox; writes and runs an executable | `docs/dev/todo/2026-12-22-bazel-tests-tddy-supervisor.md` |
| `packages/tddy-supervisor/tests/supervisor_authorization.rs` | spawns a child process; runs a workspace binary; needs a sandbox; writes and runs an executable | `docs/dev/todo/2026-12-22-bazel-tests-tddy-supervisor.md` |
| `packages/tddy-supervisor/tests/supervisor_cgroups.rs` | spawns a child process; runs a workspace binary; needs a sandbox; writes and runs an executable | `docs/dev/todo/2026-12-22-bazel-tests-tddy-supervisor.md` |
| `packages/tddy-supervisor/tests/supervisor_lifecycle.rs` | spawns a child process; runs a workspace binary; needs a sandbox; writes and runs an executable | `docs/dev/todo/2026-12-22-bazel-tests-tddy-supervisor.md` |
| `packages/tddy-supervisor/tests/supervisor_names_no_coding_agent.rs` | needs a sandbox | `docs/dev/todo/2026-12-22-bazel-tests-tddy-supervisor.md` |
| `packages/tddy-supervisor/tests/supervisor_relay.rs` | spawns a child process; runs a workspace binary; needs a sandbox; writes and runs an executable | `docs/dev/todo/2026-12-22-bazel-tests-tddy-supervisor.md` |
| `packages/tddy-supervisor/tests/supervisor_sandbox.rs` | spawns a child process; runs a workspace binary; needs a sandbox; writes and runs an executable; reads sibling packages | `docs/dev/todo/2026-12-22-bazel-tests-tddy-supervisor.md` |
| `packages/tddy-supervisor/tests/supervisor_service_environment.rs` | spawns a child process; runs a workspace binary; needs a sandbox; writes and runs an executable | `docs/dev/todo/2026-12-22-bazel-tests-tddy-supervisor.md` |
| `packages/tddy-supervisor/tests/supervisor_session_lifetime.rs` | spawns a child process; runs a workspace binary; needs a sandbox; writes and runs an executable | `docs/dev/todo/2026-12-22-bazel-tests-tddy-supervisor.md` |
| `packages/tddy-supervisor/tests/supervisor_socket_handoff.rs` | spawns a child process; runs a workspace binary; needs a sandbox; writes and runs an executable | `docs/dev/todo/2026-12-22-bazel-tests-tddy-supervisor.md` |
| `packages/tddy-supervisor/tests/supervisor_streamed_spawn.rs` | spawns a child process; runs a workspace binary; needs a sandbox; writes and runs an executable | `docs/dev/todo/2026-12-22-bazel-tests-tddy-supervisor.md` |
| `packages/tddy-supervisor/tests/supervisor_user_sockets.rs` | spawns a child process; runs a workspace binary; needs a sandbox; writes and runs an executable | `docs/dev/todo/2026-12-22-bazel-tests-tddy-supervisor.md` |
| `packages/tddy-build/tests/build_acceptance.rs` | writes and runs an executable | `docs/dev/todo/2026-12-22-bazel-tests-tddy-build.md` |
| `packages/tddy-build/tests/build_tools_acceptance.rs` | writes and runs an executable | `docs/dev/todo/2026-12-22-bazel-tests-tddy-build.md` |
| `packages/tddy-build/tests/example_pipeline.rs` | writes and runs an executable | `docs/dev/todo/2026-12-22-bazel-tests-tddy-build.md` |
| `packages/tddy-service/tests/unbundle_service_split.rs` | reads sibling packages | `docs/dev/todo/2026-12-22-bazel-tests-tddy-service.md` |
| `packages/tddy-service/src (unit tests)` | uses excluded crate tddy-workflow-recipes | `docs/dev/todo/2026-12-22-bazel-tests-tddy-service.md` |

## Decisions & trade-offs

- **Operator goal (2026-12-22):** all Rust code under Bazel eventually; every exclusion is backlog. Keep each change minimal: a Bazel layer plus deps nix would normally provide; restructure code only where Bazel needs it.
- **Rules carried from `#bazel-rust`:** no Bazel PR check, CI stays nix + cargo; Bazel runs on this host only; shared `--disk_cache`; never `CARGO_INCREMENTAL=0`, never `--no-verify`.
- **AFK mandate (orchestrator, 2026-12-22):** design forks take the recommended option and record it here; 6e (acceptance-list review) self-approved against these rules.
- **Acceptance = a label list.** `bazel/acceptance/<node>.txt` is the node's failing test; `scripts/bazel-acceptance.sh` checks it and `--all` re-checks every earlier list.
- **Exclusions are a grep screen until run** (lesson 34): the implementer runs every planned exclusion once and keeps only what fails.
- **Git across the two stacks (D1, 2026-12-22):** the stub nodes (n3 · n8 · n11 · n13 · n16) are in the `git-seam` stack, not this one, so a test of a crate moved here that runs git is `excluded` with a TODO naming the stub node it needs, as planned. Whichever of this node and the git-stack node lands second reconciles: it adds `//packages/tddy-git-exec` to the moved crate's `deps` (n3), lets the macro's `git_stub` default (n8) apply, and drops each `excluded` line whose test now passes on the stub or behind its `host_git_until` marker.
- **LiveKit/webrtc and Tauri are out of this streak** (code-driven revision of the brief's order): LiveKit's needs are waves 1–3, so in the main stack it would sit low and block the VM/session moves behind a risky native fix, or high where the waves step back. n19 records them in `docs/dev/todo/2026-12-22-bazel-rust-3-native-sdks.md`.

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

- [x] Record initial discovery (`2026-12-22-bazel-rust-2-codegen-initial-discovery.md`)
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
