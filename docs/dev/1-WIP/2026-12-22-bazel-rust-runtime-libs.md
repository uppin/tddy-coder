# Changeset: Bazel for the Rust crates — build actions, lsp, pty, remote-shell and the other wave-3 crates with Bazel

**Date**: 2026-12-22
**Status**: 🚧 In Progress
**Type**: Feature (build infrastructure)
**Complexity**: 4 — nine crates; ring + aws-lc-sys (actions) and bundled sqlite (metrics-store, semantic-index) through crate_universe; a lib+bin package (lsp)
**Snapshot mode:** full
**PR**: [#1296](https://github.com/uppin/tddy-coder/pull/1296) · **Branch**: `feature/bazel-rust/runtime-libs` · **Title**: `build(bazel): build actions, lsp, pty, remote-shell and the other wave-3 crates with Bazel (#bazel-rust 5/11)`

## Initial Discovery

See [`./2026-12-22-bazel-rust-runtime-libs-initial-discovery.md`](./2026-12-22-bazel-rust-runtime-libs-initial-discovery.md).

## Prerequisites

Step 2b verdicts (`docs/dev/todo/` and `packages/*/docs/code-issues/`):

- Code issues in this node's crates — **unrelated**: each is a code-shape finding; this node adds `BUILD.bazel` files with globbed sources and changes no Rust code except a Bazel-required path lookup. None is claimed by an open PR:
  - `tddy-pty`: `packages/tddy-pty/docs/code-issues/complexity-runtime-spawn-child-and-pump.md`, `packages/tddy-pty/docs/code-issues/complexity-runtime-spawn-pty-writer.md`, `packages/tddy-pty/docs/code-issues/oversized-file-runtime.md`
  - `tddy-sandbox-cgroups`: `packages/tddy-sandbox-cgroups/docs/code-issues/oversized-file-lib.md`

## Affected packages

- [`tddy-actions`](../../../packages/tddy-actions/) — new `packages/tddy-actions/BUILD.bazel`
- [`tddy-credential-sync`](../../../packages/tddy-credential-sync/) — new `packages/tddy-credential-sync/BUILD.bazel`
- [`tddy-lsp`](../../../packages/tddy-lsp/) — new `packages/tddy-lsp/BUILD.bazel`
- [`tddy-metrics-store`](../../../packages/tddy-metrics-store/) — new `packages/tddy-metrics-store/BUILD.bazel`
- [`tddy-process-capture`](../../../packages/tddy-process-capture/) — new `packages/tddy-process-capture/BUILD.bazel`
- [`tddy-pty`](../../../packages/tddy-pty/) — new `packages/tddy-pty/BUILD.bazel`
- [`tddy-remote-shell`](../../../packages/tddy-remote-shell/) — new `packages/tddy-remote-shell/BUILD.bazel`
- [`tddy-sandbox-cgroups`](../../../packages/tddy-sandbox-cgroups/) — new `packages/tddy-sandbox-cgroups/BUILD.bazel`
- [`tddy-semantic-index`](../../../packages/tddy-semantic-index/) — new `packages/tddy-semantic-index/BUILD.bazel`

## Related feature documentation

- PRD: [`docs/ft/build/1-WIP/PRD-2026-12-22-bazel-rust-runtime-libs.md`](../../ft/build/1-WIP/PRD-2026-12-22-bazel-rust-runtime-libs.md)
- Guide (delivered by n1): `docs/dev/guides/bazel.md`
- Background: [`docs/dev/todo/2026-11-28-bazel9-feasibility.md`](../todo/2026-11-28-bazel9-feasibility.md)

## Summary and background

Adds Bazel targets for the nine wave-3 crates that need no protobuf: actions, credential-sync, lsp, metrics-store, process-capture, pty, remote-shell, sandbox-cgroups, semantic-index.

The streak `#bazel-rust` adds Bazel as a second build of the Rust workspace, beside nix + cargo, for this
host only: no CI job, nothing in the cargo build changes, and Bazel needs no nix. It goes up the real
dependency graph (`cargo metadata`) wave by wave, one Cargo package to one Bazel build target plus its
test targets, and leaves protobuf codegen beyond `tddy-rpc`, LiveKit/webrtc, Tauri, VMs, sandboxes and
tests needing external binaries, containers or a nix shell for later, each recorded as a TODO.

## Responsibility

- `packages/tddy-actions/BUILD.bazel`
- `packages/tddy-credential-sync/BUILD.bazel`
- `packages/tddy-lsp/BUILD.bazel`
- `packages/tddy-metrics-store/BUILD.bazel`
- `packages/tddy-process-capture/BUILD.bazel`
- `packages/tddy-pty/BUILD.bazel`
- `packages/tddy-remote-shell/BUILD.bazel`
- `packages/tddy-sandbox-cgroups/BUILD.bazel`
- `packages/tddy-semantic-index/BUILD.bazel`
- the `MODULE.bazel` manifest lines of `tddy-actions`, `tddy-credential-sync`, `tddy-lsp`, `tddy-metrics-store`, `tddy-process-capture`, `tddy-pty`, `tddy-remote-shell`, `tddy-sandbox-cgroups`, `tddy-semantic-index` (from `//:packages/<crate>/Cargo.toml` to `//packages/<crate>:Cargo.toml`), and any `crate.annotation` a third-party crate of these crates needs
- `bazel/acceptance/runtime-libs.txt` — this node's acceptance list
- one TODO per crate with excluded tests: `docs/dev/todo/2026-12-22-bazel-tests-tddy-lsp.md`, `docs/dev/todo/2026-12-22-bazel-tests-tddy-metrics-store.md`, `docs/dev/todo/2026-12-22-bazel-tests-tddy-process-capture.md`, `docs/dev/todo/2026-12-22-bazel-tests-tddy-remote-shell.md`, `docs/dev/todo/2026-12-22-bazel-tests-tddy-sandbox-cgroups.md`
- `.agents/skills/migration-to-bazel/SKILL.md` (created by #1292) — **add this PR's lessons learned**: anything that was not fluent — surprises, workarounds, dead ends, wrong premises in this plan (operator requirement, 2026-12-22). Edit only to add or correct lessons; another node's lesson is corrected, never deleted, unless this PR proves it wrong

## Boundaries

- No `BUILD.bazel` for a crate outside this node, and no change to another node's `BUILD.bazel`.
- No change to `bazel/rust.bzl` or `scripts/bazel-acceptance.sh` beyond what this node's crates strictly need — a macro change is raised with the bootstrap node's owner first and lands as its own commit, keeping existing callers working.
- No Rust change except a path lookup Bazel really needs (`CARGO_MANIFEST_DIR`, `include_str!`), and only when cargo, nix and CI stay green with it (orchestrator rule 1).
- No CI job, no change to `Cargo.toml`, `Cargo.lock`, `flake.nix`, `./test` or `./dev`.
- No test that runs git, a workspace binary, a sandbox, docker or a nix tool — those are listed as `excluded` with a TODO.

## Placement

**Streak:** `#bazel-rust` — n5 of 11
**Unit:** stack `bootstrap` — position 5 of 11 (n1 · n2 · n3 · n4 · **n5** · n6 · n7 · n8 · n9 · n10 · n11)
**Base:** `feature/bazel-rust/process-libs` (n4)
**Snapshot mode:** full — the worktree builds Rust normally (the paths are Bazel and docs files plus Rust packages; `ci-web-only.ts` classifies them `full`)
**Why stacked:** its Bazel targets need targets from n1, n2, n3, n4, so those nodes sit below it

## Dependencies

What each node this PR depends on delivers that this PR consumes. These surfaces are **theirs to create**; implementing one here collides with the PR that owns it.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n1` #1292 bootstrap (`feature/bazel-rust/bootstrap`) | macro, runner, `//packages/tddy-fs` | every `BUILD.bazel` here calls `tddy_rust_crate`; the acceptance list runs through `scripts/bazel-acceptance.sh`; crate lines are edited in `MODULE.bazel`; depends on `tddy-fs` | change its `BUILD.bazel` files, the macro's API or the runner — ask its owner |
| `n2` #1293 leaf-crates (`feature/bazel-rust/leaf-crates`) | `//packages/tddy-limits` | depends on `tddy-limits` | change its `BUILD.bazel` files, the macro's API or the runner — ask its owner |
| `n3` #1294 domain-libs (`feature/bazel-rust/domain-libs`) | `//packages/tddy-credentials` | depends on `tddy-credentials` | change its `BUILD.bazel` files, the macro's API or the runner — ask its owner |
| `n4` #1295 process-libs (`feature/bazel-rust/process-libs`) | `//packages/tddy-metrics`, `//packages/tddy-sandbox`, `//packages/tddy-task` | depends on `tddy-metrics`, `tddy-sandbox`, `tddy-task` | change its `BUILD.bazel` files, the macro's API or the runner — ask its owner |

## Draft PR contract

The first push of this PR — commit 2, never this PR's deliverable:

- `bazel/acceptance/runtime-libs.txt`, the acceptance list below;
- the TODO file of every crate whose tests the list marks `excluded`.

It fails because the listed packages have no `BUILD.bazel`: every label is unknown to `bazel query`. `/green` then adds the Bazel files in this same PR until the list passes.

## Green wave

**Wave:** 4 of 9
**Greenable independently:** once n1, n2, n3, n4 are green: `bazel build` of this node's targets needs theirs to build (a behaviour need, not only a surface)
**Concurrent with:** n6
**Blocks:** n7, n8, n9, n10, n11

The streak's dependency edges (all behaviour needs):

    n2 ⇐ n1
    n3 ⇐ n1
    n4 ⇐ n1, n2
    n5 ⇐ n1, n2, n3, n4
    n6 ⇐ n1, n2, n4
    n7 ⇐ n1, n3, n4, n5
    n8 ⇐ n1, n3, n4, n5, n7
    n9 ⇐ n1, n3, n6, n8
    n10 ⇐ n1, n3, n5, n7, n8, n9
    n11 ⇐ n1, n3, n4, n5, n6, n7, n8, n9, n10
    (every edge is a behaviour need: a Bazel target cannot build until the targets it depends on build)

Stack line n1 · n2 · n3 · n4 · n5 · n6 · n7 · n8 · n9 · n10 · n11 — waves 1 2 2 3 4 4 5 6 7 8 9 (never steps back). Order inside wave 2: n2 before n3 (n2 has 8 transitive dependents, n3 has 6); inside wave 4: n5 before n6 (5 vs 3).

## Scope

- [ ] Bazel targets for `tddy-actions`, `tddy-credential-sync`, `tddy-lsp`, `tddy-metrics-store`, `tddy-process-capture`, `tddy-pty`, `tddy-remote-shell`, `tddy-sandbox-cgroups`, `tddy-semantic-index` through `tddy_rust_crate`, features as cargo resolves them
- [ ] `bazel/acceptance/runtime-libs.txt` passes with `scripts/bazel-acceptance.sh`, without nix on `PATH`
- [ ] `scripts/bazel-acceptance.sh --all` still passes (no earlier node regressed)
- [ ] Every excluded test recorded in its crate's TODO with the reason
- [ ] cargo, nix, `./test` and CI unchanged — the PR's CI run is green


## Technical changes

### State A

After n4: Bazel builds and tests the crates of n1–n4 (their acceptance lists pass under `scripts/bazel-acceptance.sh --all`). This node's crates have no `BUILD.bazel`; their `MODULE.bazel` manifest lines still read `//:packages/<crate>/Cargo.toml`.

### State B

`scripts/bazel-acceptance.sh bazel/acceptance/runtime-libs.txt` passes (and `--all` still passes): every crate below builds under Bazel, every planned test target is green, every excluded test is recorded in a TODO. cargo, nix, `./test` and CI unchanged and green.

### Delta

| Crate | Targets | In-crate tests | `tests/*.rs` | Features (cargo-resolved) | Workspace deps |
|---|---|---|---|---|---|
| [`tddy-actions`](../../../packages/tddy-actions/) | lib | 18 | 5 | — | `tddy-fs`, `tddy-task` |
| [`tddy-credential-sync`](../../../packages/tddy-credential-sync/) | lib | 0 | 6 | — | `tddy-credentials`, `tddy-fs` |
| [`tddy-lsp`](../../../packages/tddy-lsp/) | lib · bin: fake_lsp | 25 | 14 | — | `tddy-fs`, `tddy-task` |
| [`tddy-metrics-store`](../../../packages/tddy-metrics-store/) | lib | 0 | 5 | — | `tddy-fs`, `tddy-limits`, `tddy-metrics` |
| [`tddy-process-capture`](../../../packages/tddy-process-capture/) | lib | 1 | 4 | — | `tddy-metrics` |
| [`tddy-pty`](../../../packages/tddy-pty/) | lib | 13 | 3 | — | `tddy-task` |
| [`tddy-remote-shell`](../../../packages/tddy-remote-shell/) | lib | 43 | 6 | `test-support` | `tddy-credentials` |
| [`tddy-sandbox-cgroups`](../../../packages/tddy-sandbox-cgroups/) | lib | 20 | 4 | — | `tddy-fs`, `tddy-sandbox` |
| [`tddy-semantic-index`](../../../packages/tddy-semantic-index/) | lib | 0 | 7 | — | `tddy-fs`, `tddy-task` |


## Implementation milestones

- [ ] `BUILD.bazel` per crate; `MODULE.bazel` manifest lines switched for these crates
- [ ] `bazel build` of every listed label green
- [ ] `bazel test` of every listed test label green; anything that needs an external binary moved to `excluded` + TODO
- [ ] `scripts/bazel-acceptance.sh --all` green; CI green on the PR
- [ ] Record lessons in the migration-to-bazel skill (`.agents/skills/migration-to-bazel/SKILL.md`)

## Testing plan

**Level:** build + test targets under Bazel, run by `scripts/bazel-acceptance.sh`. Nothing new is written in
Rust: the acceptance is that the crates' **existing** tests run, unchanged, under Bazel.
**Why this level:** the deliverable is a build; its only observable behaviour is that the targets build
and the existing tests pass in Bazel's sandbox without nix. A cargo test cannot observe that.
**Regression:** `--all` re-runs every earlier node's list; CI's cargo run proves the Bazel files broke
nothing in the cargo build. 

## Acceptance tests

**Check:** `scripts/bazel-acceptance.sh bazel/acceptance/runtime-libs.txt` (exit 0), then `scripts/bazel-acceptance.sh --all`.

`bazel/acceptance/runtime-libs.txt`:

```
# build(bazel): build actions, lsp, pty, remote-shell and the other wave-3 crates with Bazel (#bazel-rust 5/11)
# Checked with: scripts/bazel-acceptance.sh bazel/acceptance/runtime-libs.txt
build //packages/tddy-actions:tddy-actions
test  //packages/tddy-actions:tddy-actions-unit
test  //packages/tddy-actions:test-fs_port
test  //packages/tddy-actions:test-pipeline_runtime_unit
test  //packages/tddy-actions:test-spec_unit
test  //packages/tddy-actions:test-tool_registry_acceptance
test  //packages/tddy-actions:test-tool_resolve_unit
build //packages/tddy-credential-sync:tddy-credential-sync
test  //packages/tddy-credential-sync:test-credential_propagation_acceptance
test  //packages/tddy-credential-sync:test-fs_port
test  //packages/tddy-credential-sync:test-peer_admission_unit
test  //packages/tddy-credential-sync:test-reconciliation_unit
test  //packages/tddy-credential-sync:test-sync_journal_unit
test  //packages/tddy-credential-sync:test-wrapped_payload_unit
build //packages/tddy-lsp:tddy-lsp
build //packages/tddy-lsp:bin-fake_lsp
test  //packages/tddy-lsp:tddy-lsp-unit
test  //packages/tddy-lsp:test-fs_port
test  //packages/tddy-lsp:test-workspace_root_test
build //packages/tddy-metrics-store:tddy-metrics-store
test  //packages/tddy-metrics-store:test-daemon_metrics_source
test  //packages/tddy-metrics-store:test-fs_port
test  //packages/tddy-metrics-store:test-sampler_acceptance
test  //packages/tddy-metrics-store:test-store_acceptance
build //packages/tddy-process-capture:tddy-process-capture
test  //packages/tddy-process-capture:tddy-process-capture-unit
build //packages/tddy-pty:tddy-pty
test  //packages/tddy-pty:tddy-pty-unit
test  //packages/tddy-pty:test-adopted_pty
test  //packages/tddy-pty:test-pty_env_base
test  //packages/tddy-pty:test-pty_github_token_environment
build //packages/tddy-remote-shell:tddy-remote-shell
test  //packages/tddy-remote-shell:tddy-remote-shell-unit
test  //packages/tddy-remote-shell:test-pinned_agent_shell_acceptance
test  //packages/tddy-remote-shell:test-recorded_shell
build //packages/tddy-sandbox-cgroups:tddy-sandbox-cgroups
test  //packages/tddy-sandbox-cgroups:tddy-sandbox-cgroups-unit
test  //packages/tddy-sandbox-cgroups:test-fs_port
build //packages/tddy-semantic-index:tddy-semantic-index
test  //packages/tddy-semantic-index:test-embedder_factory_acceptance
test  //packages/tddy-semantic-index:test-fs_port
test  //packages/tddy-semantic-index:test-index_task_acceptance
test  //packages/tddy-semantic-index:test-local_model_smoke
test  //packages/tddy-semantic-index:test-search_acceptance
test  //packages/tddy-semantic-index:test-semantic_index_wiring
test  //packages/tddy-semantic-index:test-store_acceptance
excluded packages/tddy-lsp/tests/apply_edit_capture.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-lsp.md
excluded packages/tddy-lsp/tests/bind_target_document_sync_test.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-lsp.md
excluded packages/tddy-lsp/tests/client_roundtrip_test.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-lsp.md
excluded packages/tddy-lsp/tests/fake_lsp_busy_modes_test.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-lsp.md
excluded packages/tddy-lsp/tests/notification_observation_test.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-lsp.md
excluded packages/tddy-lsp/tests/registry_reuse_test.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-lsp.md
excluded packages/tddy-lsp/tests/request_abandon_test.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-lsp.md
excluded packages/tddy-lsp/tests/server_body_test.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-lsp.md
excluded packages/tddy-lsp/tests/server_start_failure_test.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-lsp.md
excluded packages/tddy-lsp/tests/spawn_observer_test.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-lsp.md
excluded packages/tddy-lsp/tests/warm_host_document_sync_test.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-lsp.md
excluded packages/tddy-lsp/tests/workspace_configuration_test.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-lsp.md
excluded packages/tddy-metrics-store/tests/session_process_metrics.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-metrics-store.md
excluded packages/tddy-process-capture/tests/capture_budget.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-process-capture.md
excluded packages/tddy-process-capture/tests/linux_capture.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-process-capture.md
excluded packages/tddy-process-capture/tests/macos_capture.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-process-capture.md
excluded packages/tddy-process-capture/tests/tree_capture.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-process-capture.md
excluded packages/tddy-remote-shell/tests/coder_shell_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-remote-shell.md
excluded packages/tddy-remote-shell/tests/one_ssh_spawn_site.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-remote-shell.md
excluded packages/tddy-remote-shell/tests/shell_contract.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-remote-shell.md
excluded packages/tddy-remote-shell/tests/ssh_shell_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-remote-shell.md
excluded packages/tddy-sandbox-cgroups/tests/cgroups_spawn.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-sandbox-cgroups.md
excluded packages/tddy-sandbox-cgroups/tests/jail_smoke.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-sandbox-cgroups.md
excluded packages/tddy-sandbox-cgroups/tests/stdio_piping_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-sandbox-cgroups.md
```

**Red (pass 2, commit 2):** `scripts/bazel-acceptance.sh bazel/acceptance/runtime-libs.txt` → exit 2, `ERROR: Bazel 'build' must be invoked from within a workspace` — the bootstrap node (#1292) is at its contract stage, so there is no `MODULE.bazel` yet; once it is green, every label fails as unknown until this node's `BUILD.bazel` files exist. The list validation passes: every `excluded` test is named by its TODO.

**Acceptance review (6e):** self-approved by the planner on the orchestrator's delegation (operator AFK, 2026-12-22), against its rules: every label is one of this node's crates' library / binary / in-crate test / `tests/*.rs` targets; every left-out test is `excluded` with a TODO naming it and the reason; nothing outside the minimal Bazel layer. **Unit/integration red:** none to write — the crates' existing tests are the acceptance, run by the `test` labels.

### Excluded tests

| Test | Why it is left out (detected) | TODO |
|---|---|---|
| `packages/tddy-lsp/tests/apply_edit_capture.rs` | runs a workspace binary | `docs/dev/todo/2026-12-22-bazel-tests-tddy-lsp.md` |
| `packages/tddy-lsp/tests/bind_target_document_sync_test.rs` | runs a workspace binary | `docs/dev/todo/2026-12-22-bazel-tests-tddy-lsp.md` |
| `packages/tddy-lsp/tests/client_roundtrip_test.rs` | runs a workspace binary | `docs/dev/todo/2026-12-22-bazel-tests-tddy-lsp.md` |
| `packages/tddy-lsp/tests/fake_lsp_busy_modes_test.rs` | runs a workspace binary | `docs/dev/todo/2026-12-22-bazel-tests-tddy-lsp.md` |
| `packages/tddy-lsp/tests/notification_observation_test.rs` | runs a workspace binary | `docs/dev/todo/2026-12-22-bazel-tests-tddy-lsp.md` |
| `packages/tddy-lsp/tests/registry_reuse_test.rs` | runs a workspace binary | `docs/dev/todo/2026-12-22-bazel-tests-tddy-lsp.md` |
| `packages/tddy-lsp/tests/request_abandon_test.rs` | runs a workspace binary | `docs/dev/todo/2026-12-22-bazel-tests-tddy-lsp.md` |
| `packages/tddy-lsp/tests/server_body_test.rs` | runs a workspace binary | `docs/dev/todo/2026-12-22-bazel-tests-tddy-lsp.md` |
| `packages/tddy-lsp/tests/server_start_failure_test.rs` | runs a workspace binary | `docs/dev/todo/2026-12-22-bazel-tests-tddy-lsp.md` |
| `packages/tddy-lsp/tests/spawn_observer_test.rs` | runs a workspace binary | `docs/dev/todo/2026-12-22-bazel-tests-tddy-lsp.md` |
| `packages/tddy-lsp/tests/warm_host_document_sync_test.rs` | runs a workspace binary | `docs/dev/todo/2026-12-22-bazel-tests-tddy-lsp.md` |
| `packages/tddy-lsp/tests/workspace_configuration_test.rs` | runs a workspace binary | `docs/dev/todo/2026-12-22-bazel-tests-tddy-lsp.md` |
| `packages/tddy-metrics-store/tests/session_process_metrics.rs` | spawns a child process | `docs/dev/todo/2026-12-22-bazel-tests-tddy-metrics-store.md` |
| `packages/tddy-process-capture/tests/capture_budget.rs` | spawns a child process | `docs/dev/todo/2026-12-22-bazel-tests-tddy-process-capture.md` |
| `packages/tddy-process-capture/tests/linux_capture.rs` | spawns a child process | `docs/dev/todo/2026-12-22-bazel-tests-tddy-process-capture.md` |
| `packages/tddy-process-capture/tests/macos_capture.rs` | spawns a child process | `docs/dev/todo/2026-12-22-bazel-tests-tddy-process-capture.md` |
| `packages/tddy-process-capture/tests/tree_capture.rs` | spawns a child process | `docs/dev/todo/2026-12-22-bazel-tests-tddy-process-capture.md` |
| `packages/tddy-remote-shell/tests/coder_shell_acceptance.rs` | spawns a child process | `docs/dev/todo/2026-12-22-bazel-tests-tddy-remote-shell.md` |
| `packages/tddy-remote-shell/tests/one_ssh_spawn_site.rs` | spawns a child process | `docs/dev/todo/2026-12-22-bazel-tests-tddy-remote-shell.md` |
| `packages/tddy-remote-shell/tests/shell_contract.rs` | spawns a child process | `docs/dev/todo/2026-12-22-bazel-tests-tddy-remote-shell.md` |
| `packages/tddy-remote-shell/tests/ssh_shell_acceptance.rs` | spawns a child process | `docs/dev/todo/2026-12-22-bazel-tests-tddy-remote-shell.md` |
| `packages/tddy-sandbox-cgroups/tests/cgroups_spawn.rs` | needs a sandbox / cgroups | `docs/dev/todo/2026-12-22-bazel-tests-tddy-sandbox-cgroups.md` |
| `packages/tddy-sandbox-cgroups/tests/jail_smoke.rs` | needs a sandbox / cgroups | `docs/dev/todo/2026-12-22-bazel-tests-tddy-sandbox-cgroups.md` |
| `packages/tddy-sandbox-cgroups/tests/stdio_piping_acceptance.rs` | needs a sandbox / cgroups | `docs/dev/todo/2026-12-22-bazel-tests-tddy-sandbox-cgroups.md` |

## Decisions & trade-offs

- **Operator decisions (planning interview, 2026-12-22):** tests in scope are unit tests and integration tests that run on hexagonal ports / in-memory adapters (loopback inside the test process allowed), **including** the `fs_port.rs`-style guards that scan the crate's own `src/` (package files as test data); sandbox/process libraries build, their spawning tests are excluded with a TODO; disk cache capped at 10 GB; protoc via an 8th node (`#bazel-rust 6/11`); lib+bin packages map to `rust_library` + `rust_binary`; a crate whose third-party native build needs more than a crate_universe annotation is **excluded with a TODO and reported**, pre-approved.
- **Orchestrator direction (operator AFK, 2026-12-22):** keep the migration minimal — only a Bazel layer (`MODULE.bazel`, `BUILD.bazel`, `.bazelrc`, `.bzl`, scripts); restructure code only where Bazel really needs it, keeping cargo + nix + CI green; deps nix provides come through Bazel (rules_rust toolchain, BCR `toolchains_protoc`); at every fork take the recommended option and record it here; 6e self-approved against these rules.
- **Acceptance = a label list.** `bazel/acceptance/<node>.txt` is this node's "failing test": `build`/`test` labels that must pass, `excluded` test files with the TODO that records them. `scripts/bazel-acceptance.sh <list>` is the check; `scripts/bazel-acceptance.sh --all` re-checks every earlier node.
- **Exclusion detection is a heuristic** (grep for process spawning, workspace binaries, docker, git, sandboxes, excluded dev-dependencies). The implementer may move a listed test to `excluded` when it turns out to need any of those, writing it into the crate's TODO — never the other way without running it.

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

- [x] Record initial discovery (`2026-12-22-bazel-rust-runtime-libs-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests
- [x] TDD Red — write failing unit/integration tests
- [ ] TDD Green — implement with quality code
- [ ] Record lessons in the migration-to-bazel skill (`.agents/skills/migration-to-bazel/SKILL.md`)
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
