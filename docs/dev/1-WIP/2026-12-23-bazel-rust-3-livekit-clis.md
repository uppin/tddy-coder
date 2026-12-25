# Changeset: Bazel for the Rust crates, streak 3 — build LiveKit client CLIs and multi-package test_bins staging

**Date**: 2026-12-23
**Status**: 🚧 In Progress
**Type**: Feature (build infrastructure)
**Complexity**: 4 — 4 CLI crates (64 integration tests), bazel/rust.bzl multi-package TDDY_WORKSPACE_BIN_DIR staging rule, fixed temp-dir cleanup if hit under stress
**Snapshot mode:** full
**PR**: [#1341](https://github.com/uppin/tddy-coder/pull/1341) · **Branch**: `feature/bazel-rust-3/livekit-clis` · **Title**: `build(bazel): build LiveKit client CLIs and multi-package test_bins staging (#bazel-rust-3 3/10)`

## Initial Discovery

Full codebase exploration that grounded this plan: [initial-discovery.md](./2026-12-23-bazel-rust-3-livekit-clis-initial-discovery.md).

State A below is distilled from that file. Do not duplicate grep traces or file dumps here.

## Prerequisites

Step 2b verdicts (`docs/dev/todo/` and `packages/*/docs/code-issues/`):

- [`2026-12-22-bazel-tests-tddy-integration-tests.md`](../todo/2026-12-22-bazel-tests-tddy-integration-tests.md) — **⚠ DURING**: Re-enables `tests/tddy_coder_acp_agent_acceptance.rs` via `test_bins` for `tddy-coder`; narrows TODO (3 host-git tests remain for `#bazel-rust-2`'s `git-seam` stack).
- [`2026-12-22-bazel-tests-tddy-daemon-sandbox.md`](../todo/2026-12-22-bazel-tests-tddy-daemon-sandbox.md) — **⚠ DURING**: Updates the `tddy-tools` / multi-package `test_bins` note on `sandbox_session_stdio_acceptance.rs` (nested seatbelt still keeps it excluded).
- [`2026-12-22-bazel-tests-tddy-sandbox-app.md`](../todo/2026-12-22-bazel-tests-tddy-sandbox-app.md) — **⚠ DURING**: Updates the `tddy-tools` / multi-package `test_bins` note on `sandboxed_codebase_seatbelt_acceptance.rs` (nested seatbelt still keeps it excluded).
- [`2026-12-22-bazel-livekit-webrtc.md`](../todo/2026-12-22-bazel-livekit-webrtc.md) — **⚠ DURING**: Drops the 4 CLI crate rows; `n10` claims final deletion.
- [`2026-12-22-bazel-rust-3-native-sdks.md`](../todo/2026-12-22-bazel-rust-3-native-sdks.md) — **⚠ DURING**: Updates progress on steps 2 & 3; `n10` claims final deletion.
- **Code issues:** None of the 4 CLI crates (`tddy-remote-git-repo-cli`, `tddy-session-sync-cli`, `tddy-tools-cli`, `tddy-coder-cli`) has a `docs/code-issues/` directory (unanalyzed; 0 claimed issues).

## Flat-dependency classification & edges

Re-planned 2026-12-25 against the updated flat-dependency policy in `#1357` (`cfc7ccc56c`, [`docs/dev/guides/flat-dependencies.md`](../guides/flat-dependencies.md), planning rules 1, 5, 10 and 11).

| Package / target | Class (`crates.json`) | Role in this PR |
|---|---|---|
| `tddy-coder-cli` (`packages/tddy-coder-cli`) | `wiring` | Moves onto Bazel (`rust_binary` wiring `tddy-coder` to LiveKit) |
| `tddy-tools-cli` (`packages/tddy-tools-cli`) | `wiring` | Moves onto Bazel (`rust_binary` wiring `tddy-tools`, BSP, analysis, restructuring, LiveKit) |
| `tddy-remote-git-repo-cli` (`packages/tddy-remote-git-repo-cli`) | `wiring` | Moves onto Bazel (`rust_binary` wiring `tddy-remote-git-repo` to LiveKit) |
| `tddy-session-sync-cli` (`packages/tddy-session-sync-cli`) | `wiring` | Moves onto Bazel (`rust_binary` wiring `tddy-session-sync` to LiveKit) |
| `tddy-integration-tests` (`packages/tddy-integration-tests`) | `wiring_tests_only` | Re-enables `test-tddy_coder_acp_agent_acceptance` with `test_bins` pointing at `//packages/tddy-coder-cli:bin-tddy-coder` (`wiring_tests_only` → `wiring` is permitted) |

- **Edges added (rule 11):**
  - `//packages/tddy-{coder,tools,remote-git-repo,session-sync}-cli:*` (`wiring`) → their existing workspace dependencies (wiring nodes may depend on any class).
  - `//packages/tddy-integration-tests:test-tddy_coder_acp_agent_acceptance` (`wiring_tests_only`, `testonly = True`) → `//packages/tddy-coder-cli:bin-tddy-coder` (via `test_bins`).
- **Root `BUILD.bazel` `FLAT_DEPENDENCY_PACKAGES`:** move all 4 CLI crates from `_OFF_BAZEL` to `_ON_BAZEL` (auto-included in `FLAT_DEPENDENCY_PACKAGES`).
- **Allowlist rows:** 0 `waits_for` rows, 0 rows cut, 0 rows added (all 4 crates are `wiring`; no deep module depends on them).
- **Important policy note for downstream PRs (`#1343`, `#1345`, `#1346`):** Because `tddy-tools-cli`, `tddy-coder-cli`, `tddy-remote-git-repo-cli`, and `tddy-session-sync-cli` are `wiring` nodes, **no `deep_module` may reference them in `test_bins`** (`guard_test` rejects `deep_module` → `wiring`, even in tests). Multi-package `test_bins` staging in `bazel/rust.bzl` is used by `wiring` and `wiring_tests_only` packages (`tddy-integration-tests`, `tddy-e2e`, `tddy-daemon`, `packages/*/whole/*`).
- **Confirmations (rule 1):** This PR adds **no edge from a deep module to the implementation of another** and adds **no allowlist row**.
- **Size (rule 10 — `tools/flat-dependencies/lines.py` on `origin/master` `23d90ad3d`):**

  | Target | Production lines before / after | Test lines before / after | Treatment |
  |---|---|---|---|
  | `tddy-coder-cli` | 194 / 194 | 2,016 / 2,016 | none |
  | `tddy-tools-cli` | 284 / 284 | **10,659** (over limit) / **10,659** | **none** (Bazel migration adds 0 Rust lines; test split tracked in `docs/dev/todo/2026-12-25-flat-dependencies-split-order.md`) |
  | `tddy-remote-git-repo-cli` | 72 / 72 | 71 / 71 | none |
  | `tddy-session-sync-cli` | 74 / 74 | 43 / 43 | none |
  | `tddy-integration-tests` | 0 / 0 | **13,397** (over limit) / **13,397** | **none** (`BUILD.bazel` re-enable only; 0 Rust lines added; split tracked in `docs/dev/todo/2026-12-25-flat-dependencies-split-order.md`) |

## Affected packages

- [`tddy-remote-git-repo-cli`](../../../packages/tddy-remote-git-repo-cli/)
- [`tddy-session-sync-cli`](../../../packages/tddy-session-sync-cli/)
- [`tddy-tools-cli`](../../../packages/tddy-tools-cli/)
- [`tddy-coder-cli`](../../../packages/tddy-coder-cli/)
- Bazel layer: `bazel/acceptance/livekit-clis.txt`, root `BUILD.bazel`, `bazel/bin_dir.bzl`, `bazel/rust.bzl`, `packages/tddy-integration-tests/BUILD.bazel`

## Related feature documentation

- PRD: [`docs/ft/build/1-WIP/PRD-2026-12-23-bazel-rust-3-livekit-clis.md`](../../ft/build/1-WIP/PRD-2026-12-23-bazel-rust-3-livekit-clis.md) (amends [`docs/ft/build/bazel.md`](../../ft/build/bazel.md) at wrap)
- Guide: [`docs/dev/guides/bazel.md`](../guides/bazel.md) · Skill: [`migration-to-bazel`](../../../.agents/skills/migration-to-bazel/SKILL.md)

## Summary and background

Extend `bazel/rust.bzl`'s `test_bins` to stage symlinks named `<bin_name>` into one directory for `TDDY_WORKSPACE_BIN_DIR` (supporting multiple packages and bin-only crates whose binary name differs from their package name, e.g., `tddy-tools` in `tddy-tools-cli`), move `tddy-remote-git-repo-cli`, `tddy-session-sync-cli`, `tddy-tools-cli` (50 tests), and `tddy-coder-cli` (11 tests) onto Bazel, and re-enable `tddy-integration-tests/tests/tddy_coder_acp_agent_acceptance.rs`.

Streak `#bazel-rust-3` finishes the Rust workspace migration started in `#bazel-rust` (#1292–#1304) and `#bazel-rust-2`
(#1306–#1338): it moves the remaining 20 crates — the LiveKit/webrtc graph (`webrtc-sys`'s prebuilt `libwebrtc`
pinned at `webrtc-a545de4`) and Tauri Desktop (`packages/tddy-desktop/src-tauri`) — onto the host-only Bazel build
beside cargo.

## Responsibility

- `bazel/rust.bzl` (and small Starlark helper in `bazel/bin_dir.bzl`, zero external deps): when `test_bins` is non-empty, stage a runfiles directory holding `<bin_name>` symlinks to every listed binary target and point `TDDY_WORKSPACE_BIN_DIR` at it — removing the single-package / same-name restriction of Lesson 46/54(d)
- `packages/tddy-remote-git-repo-cli/BUILD.bazel` (`lib = False`, `bins = {"tddy-remote-git-repo": "src/main.rs"}`, 1 test)
- `packages/tddy-session-sync-cli/BUILD.bazel` (`lib = False`, `bins = {"tddy-session-sync": "src/main.rs"}`, 2 tests)
- `packages/tddy-tools-cli/BUILD.bazel` (`lib = False`, `bins = {"tddy-tools": "src/main.rs"}`, 50 tests, `test_bins` for `tddy-tools` and `tddy-index-daemon`)
- `packages/tddy-coder-cli/BUILD.bazel` (`lib = True`, `bins = {"tddy-coder": "src/main.rs"}`, 11 tests + `-unit`; make any fixed `temp_dir().join(...)` unique by pid if hit under stress per Lesson 54)
- Root `BUILD.bazel`: move all 4 crates from `_OFF_BAZEL` to `_ON_BAZEL`
- Re-enable `tddy-integration-tests/tests/tddy_coder_acp_agent_acceptance.rs` (add `tddy-coder` to `test_bins` using the new multi-package staging dir alongside `tddy-acp-stub`, remove old `excluded` line from `bazel/acceptance/session-crates.txt`)
- `bazel/acceptance/livekit-clis.txt`

- **Flat-dependency alignment (`#1357` @ `cfc7ccc56c`):**
  - Root `BUILD.bazel`: move `tddy-coder-cli`, `tddy-tools-cli`, `tddy-remote-git-repo-cli`, `tddy-session-sync-cli` from `_OFF_BAZEL` to `_ON_BAZEL` (`FLAT_DEPENDENCY_PACKAGES`)
  - Verify `scripts/flat-dependencies-check.sh` (`//tools/flat-dependencies:guard_test` and `:lines_test`) exits 0 with 0 allowlist changes

## Boundaries

- Does not change `MODULE.bazel` or `tddy-livekit` (`n1 (#1339)` owns them)
- Does not re-enable `tddy-daemon-sandbox`, `tddy-sandbox-app`, or `tddy-agent-launch` tests that ALSO require nested seatbelt or host `sshd` (those remain blocked by seatbelt/sshd; only their `tddy-tools` binary blocker note is updated)
- Does not move `tddy-session-lifecycle` or `tddy-e2e` (`n5`, `n6` own them)
- No CI workflow change; no change to `Cargo.toml`, `Cargo.lock`, `flake.nix`, `./test`, `./dev`

## Placement

**Streak:** `#bazel-rust-3` — n3 of 10
**Unit:** stack `libwebrtc-livekit` — position 3 of 10 (n1 · n2 · **n3** · n4 · n5 · n6 · n7 · n8 · n9 · n10)
**Base:** `feature/bazel-rust-3/daemon-livekit` (`n2 (#1340)`)
**Snapshot mode:** full — Bazel and Rust paths (`scripts/ci-web-only.ts` classifies them `full`); the worktree builds Rust normally
**Why stacked:** depends on `//packages/tddy-livekit` (`n1 (#1339)`); above `n2 (#1340)` due to linear stack flattening inside Wave 2 (both have 6 transitive dependents)

## Dependencies

What each node this PR depends on delivers that this PR consumes. These surfaces are **theirs to create**; implementing one here collides with the PR that owns it.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n1 (#1339)` libwebrtc-livekit (`feature/bazel-rust-3/libwebrtc-livekit`) | `//packages/tddy-livekit`, pinned `libwebrtc`, macOS `-ObjC` | all 4 CLI crates link `//packages/tddy-livekit` | modify `MODULE.bazel` libwebrtc annotations or `tddy-livekit/BUILD.bazel` |
| `#1357` flat-dependencies-policy (standalone off `master`) | `guard_test`, `lines_test`, `FLAT_DEPENDENCY_PACKAGES` | All 4 CLIs are `wiring`, `tddy-integration-tests` is `wiring_tests_only`; 0 allowlist rows added | modify `#1357` or add any allowlist row |

## Draft PR contract

The first push of this PR — commit 2, never this PR's deliverable:

- `bazel/acceptance/livekit-clis.txt`, the acceptance list below
- Red reason: the listed packages have no `BUILD.bazel` yet (`no such package`), and any new Cargo/Bun guard test fails for its own missing implementation. `/green` implements this node in this same PR until the list passes.

## Green wave

**Wave:** 2 of 6
**Greenable independently:** once `n1 (#1339)` (`libwebrtc-livekit`) is green: all 4 CLIs depend only on `//packages/tddy-livekit` among off-Bazel crates (`n2 (#1340)` sits below only because `gh stack` is linear)
**Concurrent with:** `n2 (#1340)` (`daemon-livekit`), `n4` (`screenshare-bridges`)
**Blocks:** `n5` (`session-lifecycle`), `n6` (`livekit-e2e-compat`), `n7` (`daemon-rpc`), `n8` (`telegram-control`), `n9` (`daemon`), `n10` (`tauri-desktop`)

The streak's real dependency edges (`⇐` behaviour need, `←` surface only):

```
n1 libwebrtc-livekit:    —
n2 daemon-livekit:       ⇐ n1
n3 livekit-clis:         ⇐ n1
n4 screenshare-bridges:  ⇐ n1
n5 session-lifecycle:    ⇐ n1, n2, n3
n6 livekit-e2e-compat:   ⇐ n1, n2, n3
n7 daemon-rpc:           ⇐ n1, n2, n3, n5
n8 telegram-control:     ⇐ n3, n5
n9 daemon:               ⇐ n1, n2, n3, n5, n7, n8
n10 tauri-desktop:       ⇐ n5, n9
```

Stack: `libwebrtc-livekit` — `n1 · n2 · n3 · n4 · n5 · n6 · n7 · n8 · n9 · n10` — waves `1 2 2 2 3 3 4 4 5 6` (non-decreasing).
Streak order = waves concatenated, blockers leading each wave (transitive dependents in brackets):
- Wave 1: `n1 (#1339)` (9)
- Wave 2: `n2 (#1340)` (6), `n3` (6), `n4` (0)
- Wave 3: `n5` (4), `n6` (0)
- Wave 4: `n7` (2), `n8` (2)
- Wave 5: `n9` (1)
- Wave 6: `n10` (0)

Flattening: `n3` above `n2 (#1340)`, `n4` above `n3`, `n6` above `n5`, and `n8` above `n7` only because `gh stack` is linear — each wave's members can be greened concurrently once their wave's dependencies are green.

## Scope

- [ ] Bazel targets for `tddy-remote-git-repo-cli`, `tddy-session-sync-cli`, `tddy-tools-cli`, `tddy-coder-cli` through `tddy_rust_crate`, features as cargo resolves them
- [ ] `bazel/acceptance/livekit-clis.txt` passes with `scripts/bazel-acceptance.sh`, without nix on `PATH`
- [ ] `scripts/bazel-acceptance.sh --all` still passes (no earlier list regressed)
- [ ] Root `BUILD.bazel` updated (`_OFF_BAZEL` → `_ON_BAZEL`) and `//packages/tddy-daemon-extensions:test-livekit_is_a_satellite` stays green
- [ ] Every excluded test recorded in its crate's TODO with the real cause it failed for when run
- [ ] Lessons recorded in `.agents/skills/migration-to-bazel/SKILL.md`
- [ ] cargo, nix, `./test` and CI unchanged — the PR's CI run is green

## Technical changes

### State A

On `feature/bazel-rust-3/daemon-livekit`, `tddy-remote-git-repo-cli`, `tddy-session-sync-cli`, `tddy-tools-cli`, `tddy-coder-cli` are in `_OFF_BAZEL` in root `BUILD.bazel` with no `BUILD.bazel` of their own. All 116 earlier workspace crates are on Bazel (`#bazel-rust` + `#bazel-rust-2`).

### State B

`scripts/bazel-acceptance.sh bazel/acceptance/livekit-clis.txt` and `scripts/bazel-acceptance.sh --all` exit 0 outside nix; `tddy-remote-git-repo-cli`, `tddy-session-sync-cli`, `tddy-tools-cli`, `tddy-coder-cli` live in `_ON_BAZEL` in root `BUILD.bazel`; any tests unblocked in already-on-Bazel crates are re-enabled and passing; cargo and CI are unchanged and green.

### Delta

| Crate | `lib` | `bins` | Cargo-resolved features | Workspace `deps` | Workspace `dev_deps` | Integration tests (initial screen) |
|---|---|---|---|---|---|---|
| [`tddy-remote-git-repo-cli`](../../../packages/tddy-remote-git-repo-cli/) | `False` | `tddy-remote-git-repo` | — | `tddy-livekit`, `tddy-remote-git-repo` | — | 1 incl / 0 excl |
| [`tddy-session-sync-cli`](../../../packages/tddy-session-sync-cli/) | `False` | `tddy-session-sync` | — | `tddy-fs`, `tddy-livekit`, `tddy-session-sync` | `tddy-fs` | 2 incl / 0 excl |
| [`tddy-tools-cli`](../../../packages/tddy-tools-cli/) | `False` | `tddy-tools` | — | `tddy-bsp`, `tddy-code-analysis`, `tddy-code-restructuring`, `tddy-coding-agent-specs`, `tddy-discovery`, `tddy-fs`, `tddy-livekit`, `tddy-room-client`, `tddy-tools`, `tddy-zed-extensions` | `tddy-connectrpc`, `tddy-core`, `tddy-fs`, `tddy-rpc`, `tddy-sandbox`, `tddy-service`, `tddy-stdio`, `tddy-testing-commons`, `tddy-tool-engine`, `tddy-workflow-recipes`, `tddy-workspace-bins`, `tddy-zed-extensions` | 50 incl / 0 excl |
| [`tddy-coder-cli`](../../../packages/tddy-coder-cli/) | `True` | `tddy-coder` | — | `tddy-coder`, `tddy-fs`, `tddy-livekit`, `tddy-rpc`, `tddy-service` | `tddy-core`, `tddy-fs`, `tddy-task`, `tddy-terminal-rpc`, `tddy-tool-engine`, `tddy-workflow-recipes`, `tddy-workspace-bins` | 11 incl / 0 excl |

#### Re-enabled tests in already-on-Bazel crates (Lesson 38)

| Crate | Target re-enabled | Previously excluded in | TODO |
|---|---|---|---|
| `tddy-integration-tests` | `test  //packages/tddy-integration-tests:test-tddy_coder_acp_agent_acceptance` | bazel/acceptance/session-crates.txt (excluded line removed) | `docs/dev/todo/2026-12-22-bazel-tests-tddy-integration-tests.md` |


## Green steps

Numbered; `/green` works them in order and ticks them here and in the PR's Progress section.

1. [ ] Rebase onto `feature/bazel-rust-3/daemon-livekit` (`/pr-stack-rebase`) and confirm `scripts/bazel-acceptance.sh bazel/acceptance/daemon-livekit.txt` passes. Confirm `bazel/acceptance/livekit-clis.txt` fails with missing packages.
2. [ ] Implement multi-package `test_bins` staging in `bazel/bin_dir.bzl` + `bazel/rust.bzl` (own commit): create symlinks `<bin_name> -> <binary>` inside one staged runfiles directory, set `TDDY_WORKSPACE_BIN_DIR` to its runfiles-relative path, and keep `CARGO_BIN_EXE_<bin_name>` set at compile and run time. Verify existing `bazel/acceptance/test-bins.txt` stays green.
3. [ ] Write `BUILD.bazel` for `tddy-remote-git-repo-cli`, `tddy-session-sync-cli`, `tddy-tools-cli` (`test_bins = {"tddy-tools": ":tddy-tools-cli", "tddy-index-daemon": "//packages/tddy-index-daemon:bin-tddy-index-daemon"}`; fix any relative `include_str!(concat!(env!("CARGO_MANIFEST_DIR"), ...))` in `branch_worktree_intent_acceptance.rs` per Lesson 32), and `tddy-coder-cli` (`test_bins = {"tddy-coder": ":bin-tddy-coder"}`).
4. [ ] Move all 4 crates from `_OFF_BAZEL` to `_ON_BAZEL` in root `BUILD.bazel`; confirm `//packages/tddy-daemon-extensions:test-livekit_is_a_satellite` stays green.
5. [ ] Re-enable `tddy-integration-tests/tests/tddy_coder_acp_agent_acceptance.rs`: add `"tddy-coder": "//packages/tddy-coder-cli:bin-tddy-coder"` to `packages/tddy-integration-tests/BUILD.bazel`'s `test_bins` alongside `tddy-acp-stub`, proving multi-package `TDDY_WORKSPACE_BIN_DIR` live; remove its old `excluded` line from `bazel/acceptance/session-crates.txt` and narrow `docs/dev/todo/2026-12-22-bazel-tests-tddy-integration-tests.md`.
6. [ ] Run all targets in `bazel/acceptance/livekit-clis.txt` (Lesson 34: screen first, exclude only proven non-owned causes with a crate TODO); stress `tddy-coder-cli` (4 files with `temp_dir().join("...")` — add `std::process::id()` if parallel `--runs_per_test=20 --local_test_jobs=8` collides per Lesson 54) and `tddy-tools-cli`.
7. [ ] Diff `bazel query 'kind(rust_test, //packages/<crate>:all)'` against the list (Lessons 27, 28). Run `fs_port` negative control on `tddy-tools-cli` or `tddy-coder-cli` (Lesson 13).
8. [ ] Run `scripts/bazel-acceptance.sh bazel/acceptance/livekit-clis.txt`, then `scripts/bazel-acceptance.sh --all`.
9. [ ] Update cause TODOs and `tddy-daemon-sandbox` / `tddy-sandbox-app` notes, record lessons in `.agents/skills/migration-to-bazel/SKILL.md`, run scoped `./test -p <crate>` for any crate whose Rust changed, commit, and push.

## Testing plan

**Level:** build + test targets under Bazel, run by `scripts/bazel-acceptance.sh`, plus scoped cargo/Bun tests for any Rust or script change this node introduces.
**Why this level:** the deliverable is a build layer; its observable behaviour is that every listed target builds and passes inside Bazel's sandbox with no nix on `PATH`.
**Regression:** `scripts/bazel-acceptance.sh --all` re-runs every earlier list; CI's cargo run proves nothing in cargo broke.

### Flat-dependency green steps (re-plan 2026-12-25, after `#1357` lands on `master`)

1. [ ] Ensure all 4 CLI crates move from `_OFF_BAZEL` to `_ON_BAZEL` in root `BUILD.bazel` (so `FLAT_DEPENDENCY_PACKAGES` reads them).
2. [ ] Verify `scripts/flat-dependencies-check.sh` (`//tools/flat-dependencies:guard_test` and `:lines_test`) and `scripts/bazel-acceptance.sh bazel/acceptance/livekit-clis.txt` exit 0; record final Metrics before/after in the PR body.

## Acceptance tests

**Check:** `scripts/bazel-acceptance.sh bazel/acceptance/livekit-clis.txt` (exit 0 on macOS outside nix), then `scripts/bazel-acceptance.sh --all`.

**Red (pass 2, 2026-12-23):** `bazel/acceptance/livekit-clis.txt` (`5 build`, `66 test`, `0 excluded`): list syntax and `excluded` TODO validation pass (`problems=0` across 0 new crate TODO file(s)); every target crate (`packages/tddy-remote-git-repo-cli`, `packages/tddy-session-sync-cli`, `packages/tddy-tools-cli`, `packages/tddy-coder-cli`) has no `BUILD.bazel` yet (`no such package` under `scripts/bazel-acceptance.sh` on the macOS `/green` host, per operator decision A3).

`bazel/acceptance/livekit-clis.txt`:

```
# build(bazel): build LiveKit client CLIs and multi-package test_bins staging (#bazel-rust-3 3/10)
# Checked with: scripts/bazel-acceptance.sh bazel/acceptance/livekit-clis.txt
build //packages/tddy-remote-git-repo-cli:tddy-remote-git-repo-cli
test  //packages/tddy-remote-git-repo-cli:test-cli_acceptance
build //packages/tddy-session-sync-cli:tddy-session-sync-cli
test  //packages/tddy-session-sync-cli:test-cli_acceptance
test  //packages/tddy-session-sync-cli:test-fs_port
build //packages/tddy-tools-cli:tddy-tools-cli
test  //packages/tddy-tools-cli:test-actions_cli_acceptance
test  //packages/tddy-tools-cli:test-analyze_cli_acceptance
test  //packages/tddy-tools-cli:test-branch_review_persist_red
test  //packages/tddy-tools-cli:test-branch_worktree_intent_acceptance
test  //packages/tddy-tools-cli:test-build_cli_acceptance
test  //packages/tddy-tools-cli:test-changeset_workflow_cli
test  //packages/tddy-tools-cli:test-cli_integration
test  //packages/tddy-tools-cli:test-demo_build_plugin_acceptance
test  //packages/tddy-tools-cli:test-fs_port
test  //packages/tddy-tools-cli:test-git_ssh_cli
test  //packages/tddy-tools-cli:test-git_ssh_over_daemon_cli
test  //packages/tddy-tools-cli:test-home_session_pointer
test  //packages/tddy-tools-cli:test-index_daemon_client_acceptance
test  //packages/tddy-tools-cli:test-list_models_tools_dir
test  //packages/tddy-tools-cli:test-list_schemas_cli_acceptance
test  //packages/tddy-tools-cli:test-mcp_stdio_dynamic_tools_acceptance
test  //packages/tddy-tools-cli:test-mcp_tool_advertisement_audit
test  //packages/tddy-tools-cli:test-monitor_cli_acceptance
test  //packages/tddy-tools-cli:test-notify_cli_acceptance
test  //packages/tddy-tools-cli:test-post_workflow_pr_elicitation_acceptance
test  //packages/tddy-tools-cli:test-relay_lifecycle_acceptance
test  //packages/tddy-tools-cli:test-remote_cli_acceptance
test  //packages/tddy-tools-cli:test-remote_cli_subcommand_acceptance
test  //packages/tddy-tools-cli:test-remote_wire_protobuf_acceptance
test  //packages/tddy-tools-cli:test-rename_session_cli_acceptance
test  //packages/tddy-tools-cli:test-request_action_mcp_acceptance
test  //packages/tddy-tools-cli:test-restructure_cli_acceptance
test  //packages/tddy-tools-cli:test-restructure_verify_extension
test  //packages/tddy-tools-cli:test-roster_before_tool_list_acceptance
test  //packages/tddy-tools-cli:test-send_and_message_monitor_cli_acceptance
test  //packages/tddy-tools-cli:test-session_context_acceptance
test  //packages/tddy-tools-cli:test-session_hook_await_answer_acceptance
test  //packages/tddy-tools-cli:test-session_hook_cli
test  //packages/tddy-tools-cli:test-session_hook_question_answer_acceptance
test  //packages/tddy-tools-cli:test-session_pointer_submit
test  //packages/tddy-tools-cli:test-session_source_env
test  //packages/tddy-tools-cli:test-startup_refusal_logging
test  //packages/tddy-tools-cli:test-subagent_async_response_acceptance
test  //packages/tddy-tools-cli:test-subagent_diff_mcp_acceptance
test  //packages/tddy-tools-cli:test-subagent_end_mcp_acceptance
test  //packages/tddy-tools-cli:test-subagent_mcp_acceptance
test  //packages/tddy-tools-cli:test-subagent_multi_agent_mcp_acceptance
test  //packages/tddy-tools-cli:test-subagent_pull_mcp_acceptance
test  //packages/tddy-tools-cli:test-subagent_resume_mcp_acceptance
test  //packages/tddy-tools-cli:test-subagent_resume_reset_worktree_mcp
test  //packages/tddy-tools-cli:test-subagent_sync_worktree_mcp
test  //packages/tddy-tools-cli:test-subagent_token_accounting_acceptance
test  //packages/tddy-tools-cli:test-submit_goal_routing_acceptance
test  //packages/tddy-tools-cli:test-submit_relay_no_poll
test  //packages/tddy-tools-cli:test-toolcall_stdio_relay_local_fallback_acceptance
build //packages/tddy-coder-cli:tddy-coder-cli
build //packages/tddy-coder-cli:bin-tddy-coder
test  //packages/tddy-coder-cli:tddy-coder-cli-unit
test  //packages/tddy-coder-cli:test-cli_args
test  //packages/tddy-coder-cli:test-cli_integration
test  //packages/tddy-coder-cli:test-flow_runner_integration
test  //packages/tddy-coder-cli:test-free_prompting_plain_mode_acceptance
test  //packages/tddy-coder-cli:test-fs_port
test  //packages/tddy-coder-cli:test-output_dir_acceptance
test  //packages/tddy-coder-cli:test-remote_mode_acceptance
test  //packages/tddy-coder-cli:test-run_remote_flags_acceptance
test  //packages/tddy-coder-cli:test-sigint_session_output
test  //packages/tddy-coder-cli:test-specialized_agent_backend_acceptance
test  //packages/tddy-coder-cli:test-web_bundle_acceptance
test  //packages/tddy-integration-tests:test-tddy_coder_acp_agent_acceptance
```

### Initially screened excluded tests

None planned up front (Lesson 34: `/green` screens every test first and excludes only proven non-owned causes).

### Links revised in pass 2

- **No link changed** for `n3 (#1341)`: acceptance list and excluded-test screen confirm the exact crate and ancestor dependencies planned in Pass 1.

## Decisions & trade-offs

- **Operator decisions (2026-12-23):**
  1. **10-node linear stack (`stack libwebrtc-livekit`):** keep all 20 remaining crates in one `#bazel-rust-3` stack so `_OFF_BAZEL` reaches 0 at `n10`, accepting the flattening cost of leaves `n4` and `n6` inside Waves 2 and 3.
  2. **External `MODULE.bazel` dependencies approved (`n1 (#1339)`):** `http_archive` for the 4 pinned `webrtc-a545de4` prebuilt `libwebrtc` zips (`github.com/livekit/rust-sdks`) + BCR `platforms` and `rules_cc` (zero new Cargo crates).
  3. **Platform scope & planner host:** pin all 4 host `libwebrtc` archives; macOS is the primary acceptance host; document Linux host prerequisites (`clang++ >= 21`, `pkg-config` for `glib-2.0`/`pipewire`/`webkit2gtk-4.1`). On the 13G-free Linux planner host (`mantas-udoo-ros`), Pass 2 verifies `excluded` TODO checks and Cargo/Bun tests locally while leaving `bazel` execution to the macOS `/green` host.
  4. **Docker/LiveKit-container tests (~36 files across 5 crates):** excluded with per-crate TODOs; all non-Docker tests run under Bazel.
  5. **Tauri Desktop (`n10`) & multi-package `test_bins` (`n3`):** `tddy-desktop` builds and tests in dev mode on Bazel (cargo-neutral `build.rs` staging; `tauri build` packaging stays on cargo); `bazel/rust.bzl` gains a Starlark symlink staging directory for multi-package `TDDY_WORKSPACE_BIN_DIR` in `n3`.
- **Exclusions are a grep screen until run** (Lesson 34): `/green` runs every non-Docker planned exclusion once and keeps only proven failures.
- **Rules carried from `#bazel-rust` / `#bazel-rust-2`:** host-only Bazel, no CI job, cargo stays the build of record, never `CARGO_INCREMENTAL=0`, never `--no-verify`, never `#forcemerge` / `#forcebuild`.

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

- [x] Record initial discovery (`2026-12-23-bazel-rust-3-livekit-clis-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [ ] USER REVIEW — acceptance tests (Step 6e — STOP HERE; re-planned 2026-12-25 against updated flat-dependency policy `#1357` @ `cfc7ccc56c`)
- [x] TDD Red — write failing unit/integration tests (n/a: Bazel-layer node; acceptance list is its red)
- [ ] TDD Green — implement with quality code
- [ ] Update documentation with progress
- [ ] Repeat Red→Green→Update cycle until feature complete
- [ ] Run the touched packages' Bazel lists and scoped cargo tests (`./test -p <pkg>` where Rust changed) — verify 100% pass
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
- [ ] Linting and formatting (`cargo clippy -p <pkg> -- -D warnings`, `cargo fmt` where Rust changed)
- [ ] USER REVIEW — scope developed, every gap approved: ready to wrap
