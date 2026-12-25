# Changeset: Bazel for the Rust crates, streak 3 — build tddy-desktop with Bazel and finish the workspace migration

**Date**: 2026-12-23
**Status**: 🚧 In Progress
**Type**: Feature (build infrastructure)
**Complexity**: 4 — Tauri build.rs Bazel staging (with cargo test), nested package path in root BUILD.bazel, 100% workspace on Bazel + closing all 3 cause TODOs
**Snapshot mode:** full
**PR**: [#1348](https://github.com/uppin/tddy-coder/pull/1348) · **Branch**: `feature/bazel-rust-3/tauri-desktop` · **Title**: `build(bazel): build tddy-desktop with Bazel and finish the workspace migration (#bazel-rust-3 10/10)`

## Initial Discovery

Full codebase exploration that grounded this plan: [initial-discovery.md](./2026-12-23-bazel-rust-3-tauri-desktop-initial-discovery.md).

State A below is distilled from that file. Do not duplicate grep traces or file dumps here.

## Prerequisites

Step 2b verdicts (`docs/dev/todo/` and `packages/*/docs/code-issues/`):

- [`2026-12-22-bazel-livekit-webrtc.md`](../todo/2026-12-22-bazel-livekit-webrtc.md) — **✅ RESOLVED HERE**: Removes the final row (`tddy-desktop`); every LiveKit/webrtc crate is now on Bazel. `/wrap-context-docs` deletes this file.
- [`2026-12-22-bazel-tauri-desktop.md`](../todo/2026-12-22-bazel-tauri-desktop.md) — **✅ RESOLVED HERE**: `tddy-desktop` builds and runs all its Rust tests under Bazel in dev mode (packaging stays on cargo per operator decision 2026-12-23). `/wrap-context-docs` deletes this file.
- [`2026-12-22-bazel-rust-3-native-sdks.md`](../todo/2026-12-22-bazel-rust-3-native-sdks.md) — **✅ RESOLVED HERE**: All 20 native-SDK crates are now on Bazel (`_OFF_BAZEL` is empty). `/wrap-context-docs` deletes this file.
- [`2026-11-28-bazel9-feasibility.md`](../todo/2026-11-28-bazel9-feasibility.md) — **ℹ INFORMATIVE**: Historical feasibility study; stays as reference.
- **Code issues:** `packages/tddy-desktop` / `packages/tddy-desktop/src-tauri` has no `docs/code-issues/` directory (unanalyzed; 0 claimed issues).

## Flat-dependency classification & edges

Re-planned 2026-12-25 against the updated flat-dependency policy in `#1357` (`cfc7ccc56c`, [`docs/dev/guides/flat-dependencies.md`](../guides/flat-dependencies.md), planning rules 1, 10 and 11).

| Package / target | Class (`crates.json`) | Role in this PR |
|---|---|---|
| `tddy-desktop` (`packages/tddy-desktop/src-tauri`) | `wiring` | Final `_OFF_BAZEL` workspace crate moved onto Bazel; closes `_OFF_BAZEL` to **0 crates** (100% of Cargo workspace members + all `api/` and `whole/` packages read by `//:flat_dependency_rules`) |

- **Edges added (rule 11):**
  - `//packages/tddy-desktop/src-tauri:*` (`wiring`) → its existing workspace dependencies (a wiring node may depend on any class).
- **Root `BUILD.bazel` `FLAT_DEPENDENCY_PACKAGES` & `workspace-cargo-files`:**
  - Remove `"tddy-desktop/src-tauri"` from `_OFF_BAZEL` (`_OFF_BAZEL = []`, empty!).
  - Add `"tddy-desktop/src-tauri"` to `FLAT_DEPENDENCY_PACKAGES` (note: `guard_test.py::test_a_target_named_api_stands_apart_from_the_rest_of_its_crate` already verifies `node_of("//packages/tddy-desktop/src-tauri:tddy-desktop") == "tddy-desktop/src-tauri"`!).
  - Wire `//packages/tddy-desktop/src-tauri:tddy-desktop-cargo-files` into `workspace-cargo-files` (note that the package path `tddy-desktop/src-tauri` differs from the crate target name `tddy-desktop`, so `workspace-cargo-files` must reference `//packages/tddy-desktop/src-tauri:tddy-desktop-cargo-files` explicitly rather than `"//packages/%s:%s-cargo-files"`).
- **Allowlist rows:** 0 `waits_for` rows remain anywhere in `tools/flat-dependencies/allowlist.json`; 0 rows added.
- **Confirmations (rule 1):** This PR adds **no edge from a deep module to the implementation of another** and adds **no allowlist row**.
- **Size (rule 10 — `tools/flat-dependencies/lines.py` on `origin/master` `23d90ad3d`):**

  | Target | Production lines before / after | Test lines before / after | Treatment |
  |---|---|---|---|
  | `tddy-desktop` (`packages/tddy-desktop/src-tauri`) | 1,749 / ~1,790 (`build_staging.rs` helper) | 1,669 / ~1,740 | none |

## Affected packages

- [`tddy-desktop`](../../../packages/tddy-desktop/src-tauri/)
- Bazel layer: `bazel/acceptance/tauri-desktop.txt`, root `BUILD.bazel`, `packages/tddy-desktop/src-tauri/build.rs`

## Related feature documentation

- PRD: [`docs/ft/build/1-WIP/PRD-2026-12-23-bazel-rust-3-tauri-desktop.md`](../../ft/build/1-WIP/PRD-2026-12-23-bazel-rust-3-tauri-desktop.md) (amends [`docs/ft/build/bazel.md`](../../ft/build/bazel.md) at wrap)
- Guide: [`docs/dev/guides/bazel.md`](../guides/bazel.md) · Skill: [`migration-to-bazel`](../../../.agents/skills/migration-to-bazel/SKILL.md)

## Summary and background

Move `tddy-desktop` (`packages/tddy-desktop/src-tauri`, lib + `bin-tddy-desktop`, unit tests + 3 integration tests) onto Bazel in dev mode (no `tddy-web/dist` required; `tauri build` packaging/signing stays on cargo), adapt `packages/tddy-desktop/src-tauri/build.rs` with a cargo-neutral Bazel `OUT_DIR`/ACL staging helper pinned by a cargo test, generalize root `BUILD.bazel` for nested crate paths and empty `_OFF_BAZEL` (all 136 Rust workspace crates on Bazel), and close all three native-SDK cause TODOs.

Streak `#bazel-rust-3` finishes the Rust workspace migration started in `#bazel-rust` (#1292–#1304) and `#bazel-rust-2`
(#1306–#1338): it moves the remaining 20 crates — the LiveKit/webrtc graph (`webrtc-sys`'s prebuilt `libwebrtc`
pinned at `webrtc-a545de4`) and Tauri Desktop (`packages/tddy-desktop/src-tauri`) — onto the host-only Bazel build
beside cargo.

## Responsibility

- `packages/tddy-desktop/src-tauri/build.rs` + `build_staging.rs` (tested by a cargo test in `packages/tddy-desktop/src-tauri/tests/build_staging_unit.rs`): cargo-neutral helper that stages a writable `build/tddy-desktop/out` working directory under `OUT_DIR` when `OUT_DIR` lacks a Cargo `build` ancestor (satisfying `tauri-build 2.7.4`'s `target_dir_from_out_dir` and `acl::build` writes to `./permissions/autogenerated/` and `./gen/schemas/` without writing to the source tree) and copies the generated ACL files back into `OUT_DIR`
- `packages/tddy-desktop/src-tauri/BUILD.bazel`: `tddy_rust_crate` with `name = "tddy-desktop"`, `build_script = True`, `bins = {"tddy-desktop": "src/main.rs"}`, `test_data = ["//:dev.desktop.yaml"]` (for `config_source.rs` unit test), unit tests + all 3 integration tests (`native_notifications_acceptance`, `native_notifications_unit`, `quit_flow_terminations`, plus `build_staging_unit`)
- Root `BUILD.bazel`: generalize `_ON_BAZEL` / `workspace-cargo-files` so nested `packages/tddy-desktop/src-tauri:tddy-desktop-cargo-files` is included cleanly, and empty `_OFF_BAZEL` (0 crates left off Bazel!)
- Close `docs/dev/todo/2026-12-22-bazel-livekit-webrtc.md`, `docs/dev/todo/2026-12-22-bazel-tauri-desktop.md`, and `docs/dev/todo/2026-12-22-bazel-rust-3-native-sdks.md` (✅ RESOLVED HERE)
- `bazel/acceptance/tauri-desktop.txt`

- **Flat-dependency alignment (`#1357` @ `cfc7ccc56c`):**
  - Root `BUILD.bazel`: empty `_OFF_BAZEL` to `[]`, add `"tddy-desktop/src-tauri"` to `FLAT_DEPENDENCY_PACKAGES`, and add `//packages/tddy-desktop/src-tauri:tddy-desktop-cargo-files` explicitly to `workspace-cargo-files`
  - Confirm `tools/flat-dependencies/allowlist.json` has **0 `waits_for` rows** left and `scripts/flat-dependencies-check.sh` passes over 100% of workspace packages

## Boundaries

- Does not build a Tauri `.app`/`.dmg`/`.deb`/AppImage bundle or embed `packages/tddy-web/dist` under Bazel (`tauri build` / `./release --desktop` stays on cargo, operator decision 2026-12-23)
- Does not bring Linux `webkit2gtk-4.1`/`gtk+-3.0` system libraries into Bazel (documents the Linux host `pkg-config` prerequisites in `docs/dev/guides/bazel.md`)
- Does not change `tddy-daemon` or `tddy-session-lifecycle` (`n5 (#1343)`, `n9 (#1347)` own them)
- No CI workflow change; no change to `Cargo.toml`, `Cargo.lock`, `flake.nix`, `./test`, `./dev`

## Placement

**Streak:** `#bazel-rust-3` — n10 of 10
**Unit:** stack `libwebrtc-livekit` — position 10 of 10 (n1 · n2 · n3 · n4 · n5 · n6 · n7 · n8 · n9 · **n10**)
**Base:** `feature/bazel-rust-3/daemon` (`n9 (#1347)`)
**Snapshot mode:** full — Bazel and Rust paths (`scripts/ci-web-only.ts` classifies them `full`); the worktree builds Rust normally
**Why stacked:** depends on `n9 (#1347)` (`tddy-daemon`) and `n5 (#1343)` (`tddy-session-lifecycle`); final node of `stack libwebrtc-livekit`

## Dependencies

What each node this PR depends on delivers that this PR consumes. These surfaces are **theirs to create**; implementing one here collides with the PR that owns it.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n5 (#1343)` session-lifecycle (`feature/bazel-rust-3/session-lifecycle`) | `//packages/tddy-session-lifecycle` | `tddy-desktop` normal dep + `quit_flow_terminations.rs` | modify `n5 (#1343)`'s Bazel targets |
| `n9 (#1347)` daemon (`feature/bazel-rust-3/daemon`) | `//packages/tddy-daemon` | `tddy-desktop` normal dep | modify `n9 (#1347)`'s Bazel targets |
| `#1357` flat-dependencies-policy (standalone off `master`) | `guard_test`, `lines_test`, `FLAT_DEPENDENCY_PACKAGES` | Closes `_OFF_BAZEL` to 0 so `//:flat_dependency_rules` covers 100% of Cargo workspace members + `api/` + `whole/` | leave any `_OFF_BAZEL` crate or `waits_for` row, or add any allowlist row |

## Draft PR contract

The first push of this PR — commit 2, never this PR's deliverable:

- `bazel/acceptance/tauri-desktop.txt`, the acceptance list below
- `packages/tddy-desktop/src-tauri/src/build_staging.rs` (owned API surface with `todo!()` bodies) + `packages/tddy-desktop/src-tauri/tests/build_staging_unit.rs` (failing fluent-tests unit/integration tests pinning the staging layout and ACL copy-back contract, verified failing under `./test -p tddy-desktop`)
- Red reason: the listed packages have no `BUILD.bazel` yet (`no such package`), and any new Cargo/Bun guard test fails for its own missing implementation. `/green` implements this node in this same PR until the list passes.

## Green wave

**Wave:** 6 of 6
**Greenable independently:** once `n5 (#1343)` (`session-lifecycle`) and `n9 (#1347)` (`daemon`) are green: `tddy-desktop` links both
**Concurrent with:** none (final node of the streak, Wave 6)
**Blocks:** none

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
- Wave 2: `n2 (#1340)` (6), `n3 (#1341)` (6), `n4 (#1342)` (0)
- Wave 3: `n5 (#1343)` (4), `n6 (#1344)` (0)
- Wave 4: `n7 (#1345)` (2), `n8 (#1346)` (2)
- Wave 5: `n9 (#1347)` (1)
- Wave 6: `n10` (0)

Flattening: `n3 (#1341)` above `n2 (#1340)`, `n4 (#1342)` above `n3 (#1341)`, `n6 (#1344)` above `n5 (#1343)`, and `n8 (#1346)` above `n7 (#1345)` only because `gh stack` is linear — each wave's members can be greened concurrently once their wave's dependencies are green.

## Scope

- [ ] Bazel targets for `tddy-desktop` through `tddy_rust_crate`, features as cargo resolves them
- [ ] `bazel/acceptance/tauri-desktop.txt` passes with `scripts/bazel-acceptance.sh`, without nix on `PATH`
- [ ] `scripts/bazel-acceptance.sh --all` still passes (no earlier list regressed)
- [ ] Root `BUILD.bazel` updated (`_OFF_BAZEL` → `_ON_BAZEL`) and `//packages/tddy-daemon-extensions:test-livekit_is_a_satellite` stays green
- [ ] Every excluded test recorded in its crate's TODO with the real cause it failed for when run
- [ ] Lessons recorded in `.agents/skills/migration-to-bazel/SKILL.md`
- [ ] cargo, nix, `./test` and CI unchanged — the PR's CI run is green

## Technical changes

### State A

On `feature/bazel-rust-3/daemon`, `tddy-desktop` are in `_OFF_BAZEL` in root `BUILD.bazel` with no `BUILD.bazel` of their own. All 116 earlier workspace crates are on Bazel (`#bazel-rust` + `#bazel-rust-2`).

### State B

`scripts/bazel-acceptance.sh bazel/acceptance/tauri-desktop.txt` and `scripts/bazel-acceptance.sh --all` exit 0 outside nix; `tddy-desktop` live in `_ON_BAZEL` in root `BUILD.bazel`; any tests unblocked in already-on-Bazel crates are re-enabled and passing; cargo and CI are unchanged and green.

### Delta

| Crate | `lib` | `bins` | Cargo-resolved features | Workspace `deps` | Workspace `dev_deps` | Integration tests (initial screen) |
|---|---|---|---|---|---|---|
| [`tddy-desktop`](../../../packages/tddy-desktop/src-tauri/) | `True` | `tddy-desktop` | — | `tddy-app-debug`, `tddy-core`, `tddy-daemon`, `tddy-daemon-kernel`, `tddy-metrics`, `tddy-rpc`, `tddy-session-activity`, `tddy-session-lifecycle`, `tddy-spawn`, `tddy-tauri-rpc` | `tddy-core`, `tddy-testing-commons` | 3 incl / 0 excl |


## Green steps

Numbered; `/green` works them in order and ticks them here and in the PR's Progress section.

1. [ ] Rebase onto `feature/bazel-rust-3/daemon` (`/pr-stack-rebase`) and confirm `scripts/bazel-acceptance.sh bazel/acceptance/daemon.txt` passes. Confirm `build_staging_unit` fails under `./test -p tddy-desktop` and `bazel/acceptance/tauri-desktop.txt` fails with missing `//packages/tddy-desktop/src-tauri`.
2. [ ] Implement `packages/tddy-desktop/src-tauri/src/build_staging.rs` (included via `#[path = "src/build_staging.rs"]` in `build.rs`, following Lesson 50's pattern for `tddy-workflow-recipes/build/generate.rs`) so when `OUT_DIR` lacks a `build` ancestor, `build.rs` stages `Cargo.toml`, `tauri.conf.json`, `capabilities/`, `icons/` into a writable `$OUT_DIR/_tauri_stage/build/tddy-desktop/out`, runs `tauri_build::try_build` there, and copies generated `acl-manifests.json`, `capabilities.json`, `allowed-commands.json` (and any other outputs) back into `OUT_DIR`. Verify `./test -p tddy-desktop --test build_staging_unit` and `./test -p tddy-desktop` pass under cargo.
3. [ ] Write `packages/tddy-desktop/src-tauri/BUILD.bazel` (`name = "tddy-desktop"`, `build_script = True`, `build_script_srcs = ["src/build_staging.rs"]`, `bins = {"tddy-desktop": "src/main.rs"}`, `deps`, `dev_deps`, `test_data = ["//:dev.desktop.yaml"]`).
4. [ ] Check `tauri 2.12.5`'s own `build.rs` (`permissions/*/autogenerated/` writes in Bazel's sandbox): if it succeeds as-is, add no annotation (Lesson 19); if it hits read-only symlinks in the crate repo, add a targeted `crate.annotation` in `MODULE.bazel` (and document why) or escalate per skill rule.
5. [ ] Update root `BUILD.bazel`: support nested crate path `("tddy-desktop/src-tauri", "tddy-desktop")` in `workspace-cargo-files`, empty `_OFF_BAZEL` (0 crates left off Bazel!), and confirm `//packages/tddy-daemon-extensions:test-livekit_is_a_satellite` and `//packages/tddy-testing-commons:test-dependency_graph` stay green.
6. [ ] Diff `bazel query 'kind(rust_test, //packages/tddy-desktop/src-tauri:all)'` against `bazel/acceptance/tauri-desktop.txt` (Lessons 27, 28).
7. [ ] Run `scripts/bazel-acceptance.sh bazel/acceptance/tauri-desktop.txt`, then `scripts/bazel-acceptance.sh --all` (100% of workspace crates on Bazel!).
8. [ ] Document Linux Tauri `pkg-config` prerequisites (`webkit2gtk-4.1`, `gtk+-3.0`, `libsoup-3.0`) and `tauri build` packaging boundary in `docs/dev/guides/bazel.md`, record lessons in `.agents/skills/migration-to-bazel/SKILL.md`, run `./test -p tddy-desktop` and `cargo clippy -p tddy-desktop -- -D warnings`, commit, and push.

## Testing plan

**Level:** build + test targets under Bazel, run by `scripts/bazel-acceptance.sh`, plus scoped cargo/Bun tests for any Rust or script change this node introduces.
**Why this level:** the deliverable is a build layer; its observable behaviour is that every listed target builds and passes inside Bazel's sandbox with no nix on `PATH`.
**Regression:** `scripts/bazel-acceptance.sh --all` re-runs every earlier list; CI's cargo run proves nothing in cargo broke.

### Flat-dependency green steps (re-plan 2026-12-25, after `#1357` lands on `master`)

1. [ ] In root `BUILD.bazel`: remove `"tddy-desktop/src-tauri"` from `_OFF_BAZEL` (leaving `_OFF_BAZEL = []`), add `"tddy-desktop/src-tauri"` to `FLAT_DEPENDENCY_PACKAGES`, and wire `//packages/tddy-desktop/src-tauri:tddy-desktop-cargo-files` explicitly into `workspace-cargo-files`.
2. [ ] Confirm `tools/flat-dependencies/allowlist.json` contains **0 `waits_for` entries** across the entire workspace.
3. [ ] Verify `scripts/flat-dependencies-check.sh`, `scripts/bazel-acceptance.sh bazel/acceptance/tauri-desktop.txt`, and `scripts/bazel-acceptance.sh --all` exit 0; record final cumulative Wave-3 Metrics before/after in the PR body.

## Acceptance tests

**Check:** `scripts/bazel-acceptance.sh bazel/acceptance/tauri-desktop.txt` (exit 0 on macOS outside nix), then `scripts/bazel-acceptance.sh --all`.

**Red (pass 2, 2026-12-23):** `bazel/acceptance/tauri-desktop.txt` (`2 build`, `5 test`, `0 excluded`): list syntax passes (`problems=0`) and `packages/tddy-desktop/src-tauri/BUILD.bazel` does not exist yet (`no such package` on the macOS `/green` host, per operator decision A3). Published `tddy_desktop::build_staging` surface (`packages/tddy-desktop/src-tauri/src/build_staging.rs`, exported in `src/lib.rs`) passes `./dev cargo fmt --all --check`, `./dev cargo clippy -p tddy-desktop --tests -- -D warnings`, and `./dev cargo test -p tddy-desktop --lib` (`61 passed; 0 failed`); `./dev cargo test -p tddy-desktop --test build_staging_unit` fails `0 passed; 5 failed` (exit 101) on `not yet implemented: tauri-desktop: implement {needs_bazel_staging, stage_manifest_dir, copy_acl_outputs_back}`.

`bazel/acceptance/tauri-desktop.txt`:

```
# build(bazel): build tddy-desktop with Bazel and finish the workspace migration (#bazel-rust-3 10/10)
# Checked with: scripts/bazel-acceptance.sh bazel/acceptance/tauri-desktop.txt
build //packages/tddy-desktop/src-tauri:tddy-desktop
build //packages/tddy-desktop/src-tauri:bin-tddy-desktop
test  //packages/tddy-desktop/src-tauri:tddy-desktop-unit
test  //packages/tddy-desktop/src-tauri:test-native_notifications_acceptance
test  //packages/tddy-desktop/src-tauri:test-native_notifications_unit
test  //packages/tddy-desktop/src-tauri:test-quit_flow_terminations
test  //packages/tddy-desktop/src-tauri:test-build_staging_unit
```

### Initially screened excluded tests

None planned up front (Lesson 34: `/green` screens every test first and excludes only proven non-owned causes).

### Links revised in pass 2

- **No link changed** for `n10 (#1348)`: `build_staging` is self-contained inside `tddy-desktop` (`std`-only), and `bazel/acceptance/tauri-desktop.txt` confirms the exact `n5 (#1343)` and `n9 (#1347)` dependencies planned in Pass 1.

## Decisions & trade-offs

- **Operator decisions (2026-12-23):**
  1. **10-node linear stack (`stack libwebrtc-livekit`):** keep all 20 remaining crates in one `#bazel-rust-3` stack so `_OFF_BAZEL` reaches 0 at `n10`, accepting the flattening cost of leaves `n4 (#1342)` and `n6 (#1344)` inside Waves 2 and 3.
  2. **External `MODULE.bazel` dependencies approved (`n1 (#1339)`):** `http_archive` for the 4 pinned `webrtc-a545de4` prebuilt `libwebrtc` zips (`github.com/livekit/rust-sdks`) + BCR `platforms` and `rules_cc` (zero new Cargo crates).
  3. **Platform scope & planner host:** pin all 4 host `libwebrtc` archives; macOS is the primary acceptance host; document Linux host prerequisites (`clang++ >= 21`, `pkg-config` for `glib-2.0`/`pipewire`/`webkit2gtk-4.1`). On the 13G-free Linux planner host (`mantas-udoo-ros`), Pass 2 verifies `excluded` TODO checks and Cargo/Bun tests locally while leaving `bazel` execution to the macOS `/green` host.
  4. **Docker/LiveKit-container tests (~36 files across 5 crates):** excluded with per-crate TODOs; all non-Docker tests run under Bazel.
  5. **Tauri Desktop (`n10`) & multi-package `test_bins` (`n3 (#1341)`):** `tddy-desktop` builds and tests in dev mode on Bazel (cargo-neutral `build.rs` staging; `tauri build` packaging stays on cargo); `bazel/rust.bzl` gains a Starlark symlink staging directory for multi-package `TDDY_WORKSPACE_BIN_DIR` in `n3 (#1341)`.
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

- [x] Record initial discovery (`2026-12-23-bazel-rust-3-tauri-desktop-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [ ] USER REVIEW — acceptance tests (Step 6e — STOP HERE; re-planned 2026-12-25 against updated flat-dependency policy `#1357` @ `cfc7ccc56c`)
- [x] TDD Red — write failing unit/integration tests (5 failing tests in `packages/tddy-desktop/src-tauri/tests/build_staging_unit.rs`)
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
