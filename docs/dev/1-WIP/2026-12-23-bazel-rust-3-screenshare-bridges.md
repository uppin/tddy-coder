# Changeset: Bazel for the Rust crates, streak 3 — build tddy-screenshare and the remote display bridge crates

**Date**: 2026-12-23
**Status**: 🚧 In Progress
**Type**: Feature (build infrastructure)
**Complexity**: 3 — 5 crates (19 integration + unit tests), macOS xcap/objc2 frameworks (Linux xcap/pipewire note)
**Snapshot mode:** full
**PR**: [#1342](https://github.com/uppin/tddy-coder/pull/1342) · **Branch**: `feature/bazel-rust-3/screenshare-bridges` · **Title**: `build(bazel): build tddy-screenshare and the remote display bridge crates (#bazel-rust-3 4/10)`

## Initial Discovery

Full codebase exploration that grounded this plan: [initial-discovery.md](./2026-12-23-bazel-rust-3-screenshare-bridges-initial-discovery.md).

State A below is distilled from that file. Do not duplicate grep traces or file dumps here.

## Prerequisites

Step 2b verdicts (`docs/dev/todo/` and `packages/*/docs/code-issues/`):

- [`2026-12-22-bazel-livekit-webrtc.md`](../todo/2026-12-22-bazel-livekit-webrtc.md) — **⚠ DURING**: Drops the 5 screenshare/bridge rows (`tddy-screenshare`, `tddy-rdp`, `tddy-vnc`, `tddy-ios-emulator`, `tddy-livekit-screen-capture`); `n10` claims final deletion.
- [`2026-12-22-bazel-rust-3-native-sdks.md`](../todo/2026-12-22-bazel-rust-3-native-sdks.md) — **⚠ DURING**: Completes step 2's bridge crates; `n10` claims final deletion.
- **Code issues:** None of these 5 crates has a `docs/code-issues/` directory (unanalyzed; 0 claimed issues).

## Affected packages

- [`tddy-screenshare`](../../../packages/tddy-screenshare/)
- [`tddy-rdp`](../../../packages/tddy-rdp/)
- [`tddy-vnc`](../../../packages/tddy-vnc/)
- [`tddy-ios-emulator`](../../../packages/tddy-ios-emulator/)
- [`tddy-livekit-screen-capture`](../../../packages/tddy-livekit-screen-capture/)
- Bazel layer: `bazel/acceptance/screenshare-bridges.txt`, root `BUILD.bazel`

## Related feature documentation

- PRD: [`docs/ft/build/1-WIP/PRD-2026-12-23-bazel-rust-3-screenshare-bridges.md`](../../ft/build/1-WIP/PRD-2026-12-23-bazel-rust-3-screenshare-bridges.md) (amends [`docs/ft/build/bazel.md`](../../ft/build/bazel.md) at wrap)
- Guide: [`docs/dev/guides/bazel.md`](../guides/bazel.md) · Skill: [`migration-to-bazel`](../../../.agents/skills/migration-to-bazel/SKILL.md)

## Summary and background

Move `tddy-screenshare` and the 4 remote-display / screen-capture bridge crates (`tddy-rdp`, `tddy-vnc`, `tddy-ios-emulator`, `tddy-livekit-screen-capture`) onto Bazel, covering all 5 libraries, 4 binaries, unit tests, and 19 integration tests.

Streak `#bazel-rust-3` finishes the Rust workspace migration started in `#bazel-rust` (#1292–#1304) and `#bazel-rust-2`
(#1306–#1338): it moves the remaining 20 crates — the LiveKit/webrtc graph (`webrtc-sys`'s prebuilt `libwebrtc`
pinned at `webrtc-a545de4`) and Tauri Desktop (`packages/tddy-desktop/src-tauri`) — onto the host-only Bazel build
beside cargo.

## Responsibility

- `packages/tddy-screenshare/BUILD.bazel` (`tddy-screenshare` lib + `-unit` + 1 integration test)
- `packages/tddy-rdp/BUILD.bazel` (lib + `bin-tddy-rdp` + `-unit` + 4 integration tests)
- `packages/tddy-vnc/BUILD.bazel` (lib + `bin-tddy-vnc` + `-unit` + 4 integration tests)
- `packages/tddy-ios-emulator/BUILD.bazel` (lib + `bin-tddy-ios-emulator` + `-unit` + 8 integration tests, `test_bins` for `tddy-ios-emulator`)
- `packages/tddy-livekit-screen-capture/BUILD.bazel` (lib + `bin-tddy-livekit-screen-capture` + `-unit` + 2 integration tests)
- Root `BUILD.bazel`: move all 5 crates from `_OFF_BAZEL` to `_ON_BAZEL`
- `bazel/acceptance/screenshare-bridges.txt`

## Boundaries

- Does not change `MODULE.bazel` unless a third-party build script in `xcap`/`ironrdp`/`vnc-rs` actually fails and needs a `crate.annotation` (Lesson 19; more than an annotation on Linux `xcap`/pipewire is documented/escalated per skill rule)
- Does not touch `tddy-livekit`, `tddy-daemon-livekit`, or the CLI crates (`n1 (#1339)`–`n3 (#1341)` own them)
- No CI workflow change; no change to `Cargo.toml`, `Cargo.lock`, `flake.nix`, `./test`, `./dev`

## Placement

**Streak:** `#bazel-rust-3` — n4 of 10
**Unit:** stack `libwebrtc-livekit` — position 4 of 10 (n1 · n2 · n3 · **n4** · n5 · n6 · n7 · n8 · n9 · n10)
**Base:** `feature/bazel-rust-3/livekit-clis` (`n3 (#1341)`)
**Snapshot mode:** full — Bazel and Rust paths (`scripts/ci-web-only.ts` classifies them `full`); the worktree builds Rust normally
**Why stacked:** depends on `//packages/tddy-livekit` (`n1 (#1339)`); sorted at the back of Wave 2 (0 transitive dependents) behind Wave 2 blockers `n2 (#1340)` (6) and `n3 (#1341)` (6)

## Dependencies

What each node this PR depends on delivers that this PR consumes. These surfaces are **theirs to create**; implementing one here collides with the PR that owns it.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n1 (#1339)` libwebrtc-livekit (`feature/bazel-rust-3/libwebrtc-livekit`) | `//packages/tddy-livekit`, pinned `libwebrtc`, macOS `-ObjC` | `tddy-screenshare` and `tddy-livekit-screen-capture` link `//packages/tddy-livekit` | modify `MODULE.bazel` libwebrtc annotations or `tddy-livekit/BUILD.bazel` |

## Draft PR contract

The first push of this PR — commit 2, never this PR's deliverable:

- `bazel/acceptance/screenshare-bridges.txt`, the acceptance list below
- Red reason: the listed packages have no `BUILD.bazel` yet (`no such package`), and any new Cargo/Bun guard test fails for its own missing implementation. `/green` implements this node in this same PR until the list passes.

## Green wave

**Wave:** 2 of 6
**Greenable independently:** once `n1 (#1339)` (`libwebrtc-livekit`) is green: all 5 crates depend only on `//packages/tddy-livekit` among off-Bazel crates (`n2 (#1340)` and `n3 (#1341)` sit below only because `gh stack` is linear)
**Concurrent with:** `n2 (#1340)` (`daemon-livekit`), `n3 (#1341)` (`livekit-clis`)
**Blocks:** none (leaf of Wave 2; `n5` sits above it only because `gh stack` is linear)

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
- Wave 2: `n2 (#1340)` (6), `n3 (#1341)` (6), `n4` (0)
- Wave 3: `n5` (4), `n6` (0)
- Wave 4: `n7` (2), `n8` (2)
- Wave 5: `n9` (1)
- Wave 6: `n10` (0)

Flattening: `n3 (#1341)` above `n2 (#1340)`, `n4` above `n3 (#1341)`, `n6` above `n5`, and `n8` above `n7` only because `gh stack` is linear — each wave's members can be greened concurrently once their wave's dependencies are green.

## Scope

- [ ] Bazel targets for `tddy-screenshare`, `tddy-rdp`, `tddy-vnc`, `tddy-ios-emulator`, `tddy-livekit-screen-capture` through `tddy_rust_crate`, features as cargo resolves them
- [ ] `bazel/acceptance/screenshare-bridges.txt` passes with `scripts/bazel-acceptance.sh`, without nix on `PATH`
- [ ] `scripts/bazel-acceptance.sh --all` still passes (no earlier list regressed)
- [ ] Root `BUILD.bazel` updated (`_OFF_BAZEL` → `_ON_BAZEL`) and `//packages/tddy-daemon-extensions:test-livekit_is_a_satellite` stays green
- [ ] Every excluded test recorded in its crate's TODO with the real cause it failed for when run
- [ ] Lessons recorded in `.agents/skills/migration-to-bazel/SKILL.md`
- [ ] cargo, nix, `./test` and CI unchanged — the PR's CI run is green

## Technical changes

### State A

On `feature/bazel-rust-3/livekit-clis`, `tddy-screenshare`, `tddy-rdp`, `tddy-vnc`, `tddy-ios-emulator`, `tddy-livekit-screen-capture` are in `_OFF_BAZEL` in root `BUILD.bazel` with no `BUILD.bazel` of their own. All 116 earlier workspace crates are on Bazel (`#bazel-rust` + `#bazel-rust-2`).

### State B

`scripts/bazel-acceptance.sh bazel/acceptance/screenshare-bridges.txt` and `scripts/bazel-acceptance.sh --all` exit 0 outside nix; `tddy-screenshare`, `tddy-rdp`, `tddy-vnc`, `tddy-ios-emulator`, `tddy-livekit-screen-capture` live in `_ON_BAZEL` in root `BUILD.bazel`; any tests unblocked in already-on-Bazel crates are re-enabled and passing; cargo and CI are unchanged and green.

### Delta

| Crate | `lib` | `bins` | Cargo-resolved features | Workspace `deps` | Workspace `dev_deps` | Integration tests (initial screen) |
|---|---|---|---|---|---|---|
| [`tddy-screenshare`](../../../packages/tddy-screenshare/) | `True` | — | — | `tddy-daemon-extensions`, `tddy-livekit`, `tddy-rpc`, `tddy-service` | — | 1 incl / 0 excl |
| [`tddy-rdp`](../../../packages/tddy-rdp/) | `True` | `tddy-rdp` | — | `tddy-screenshare` | — | 4 incl / 0 excl |
| [`tddy-vnc`](../../../packages/tddy-vnc/) | `True` | `tddy-vnc` | — | `tddy-screenshare` | `tddy-screenshare` | 4 incl / 0 excl |
| [`tddy-ios-emulator`](../../../packages/tddy-ios-emulator/) | `True` | `tddy-ios-emulator` | — | `tddy-screenshare` | `tddy-screenshare` | 8 incl / 0 excl |
| [`tddy-livekit-screen-capture`](../../../packages/tddy-livekit-screen-capture/) | `True` | `tddy-livekit-screen-capture` | — | `tddy-fs`, `tddy-livekit` | `tddy-fs` | 2 incl / 0 excl |


## Green steps

Numbered; `/green` works them in order and ticks them here and in the PR's Progress section.

1. [ ] Rebase onto `feature/bazel-rust-3/livekit-clis` (`/pr-stack-rebase`) and confirm `scripts/bazel-acceptance.sh bazel/acceptance/livekit-clis.txt` passes. Confirm `bazel/acceptance/screenshare-bridges.txt` fails with missing packages.
2. [ ] Write `BUILD.bazel` files in dependency order: `tddy-screenshare`, then `tddy-rdp`, `tddy-vnc`, `tddy-ios-emulator` (`test_bins = {"tddy-ios-emulator": ":bin-tddy-ios-emulator"}`), and `tddy-livekit-screen-capture`.
3. [ ] Move all 5 crates from `_OFF_BAZEL` to `_ON_BAZEL` in root `BUILD.bazel`; confirm `//packages/tddy-daemon-extensions:test-livekit_is_a_satellite` stays green.
4. [ ] Run `scripts/bazel-acceptance.sh bazel/acceptance/screenshare-bridges.txt` (Lesson 34: screen all 19 tests first; if `tddy-ios-emulator`'s `simulator_production.rs` needs macOS `xcrun simctl` / booted simulator and fails, exclude with a crate TODO; if `xcap` on macOS needs a framework linkopt, check `crate.annotation` per Lesson 19; note Linux `xcap` pipewire/wayland `pkg-config` requirements in `docs/dev/guides/bazel.md`).
5. [ ] Diff `bazel query 'kind(rust_test, //packages/<crate>:all)'` against the list (Lessons 27, 28). Run `fs_port` negative control on `tddy-livekit-screen-capture` (Lesson 13).
6. [ ] Stress any child-spawning tests (`bridge_binary`, `rdp_*`, `vnc_*`) with `--nocache_test_results --runs_per_test=20`; then run `scripts/bazel-acceptance.sh --all`.
7. [ ] Update cause TODO rows, record lessons in `.agents/skills/migration-to-bazel/SKILL.md`, commit, and push.

## Testing plan

**Level:** build + test targets under Bazel, run by `scripts/bazel-acceptance.sh`, plus scoped cargo/Bun tests for any Rust or script change this node introduces.
**Why this level:** the deliverable is a build layer; its observable behaviour is that every listed target builds and passes inside Bazel's sandbox with no nix on `PATH`.
**Regression:** `scripts/bazel-acceptance.sh --all` re-runs every earlier list; CI's cargo run proves nothing in cargo broke.

## Acceptance tests

**Check:** `scripts/bazel-acceptance.sh bazel/acceptance/screenshare-bridges.txt` (exit 0 on macOS outside nix), then `scripts/bazel-acceptance.sh --all`.

**Red (pass 2, 2026-12-23):** `bazel/acceptance/screenshare-bridges.txt` (`9 build`, `24 test`, `0 excluded`): list syntax and `excluded` TODO validation pass (`problems=0` across 0 new crate TODO file(s)); every target crate (`packages/tddy-screenshare`, `packages/tddy-rdp`, `packages/tddy-vnc`, `packages/tddy-ios-emulator`, `packages/tddy-livekit-screen-capture`) has no `BUILD.bazel` yet (`no such package` under `scripts/bazel-acceptance.sh` on the macOS `/green` host, per operator decision A3).

`bazel/acceptance/screenshare-bridges.txt`:

```
# build(bazel): build tddy-screenshare and the remote display bridge crates (#bazel-rust-3 4/10)
# Checked with: scripts/bazel-acceptance.sh bazel/acceptance/screenshare-bridges.txt
build //packages/tddy-screenshare:tddy-screenshare
test  //packages/tddy-screenshare:tddy-screenshare-unit
test  //packages/tddy-screenshare:test-rgba_to_i420
build //packages/tddy-rdp:tddy-rdp
build //packages/tddy-rdp:bin-tddy-rdp
test  //packages/tddy-rdp:tddy-rdp-unit
test  //packages/tddy-rdp:test-rdp_client_integration
test  //packages/tddy-rdp:test-rdp_inspect_integration
test  //packages/tddy-rdp:test-rdp_nla_integration
test  //packages/tddy-rdp:test-wheel_pdus
build //packages/tddy-vnc:tddy-vnc
build //packages/tddy-vnc:bin-tddy-vnc
test  //packages/tddy-vnc:tddy-vnc-unit
test  //packages/tddy-vnc:test-vnc_client_integration
test  //packages/tddy-vnc:test-vnc_inspect_integration
test  //packages/tddy-vnc:test-vnc_security_integration
test  //packages/tddy-vnc:test-wheel_buttons
build //packages/tddy-ios-emulator:tddy-ios-emulator
build //packages/tddy-ios-emulator:bin-tddy-ios-emulator
test  //packages/tddy-ios-emulator:tddy-ios-emulator-unit
test  //packages/tddy-ios-emulator:test-bridge_binary
test  //packages/tddy-ios-emulator:test-client_acceptance
test  //packages/tddy-ios-emulator:test-device_listing
test  //packages/tddy-ios-emulator:test-dtuhid_wire
test  //packages/tddy-ios-emulator:test-geometry
test  //packages/tddy-ios-emulator:test-keysyms
test  //packages/tddy-ios-emulator:test-simctl_parse
test  //packages/tddy-ios-emulator:test-simulator_production
build //packages/tddy-livekit-screen-capture:tddy-livekit-screen-capture
build //packages/tddy-livekit-screen-capture:bin-tddy-livekit-screen-capture
test  //packages/tddy-livekit-screen-capture:tddy-livekit-screen-capture-unit
test  //packages/tddy-livekit-screen-capture:test-cli_help
test  //packages/tddy-livekit-screen-capture:test-fs_port
```

### Initially screened excluded tests

None planned up front (Lesson 34: `/green` screens every test first and excludes only proven non-owned causes).

### Links revised in pass 2

- **No link changed** for `n4 (#1342)`: acceptance list and excluded-test screen confirm the exact crate and ancestor dependencies planned in Pass 1.

## Decisions & trade-offs

- **Operator decisions (2026-12-23):**
  1. **10-node linear stack (`stack libwebrtc-livekit`):** keep all 20 remaining crates in one `#bazel-rust-3` stack so `_OFF_BAZEL` reaches 0 at `n10`, accepting the flattening cost of leaves `n4` and `n6` inside Waves 2 and 3.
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

- [x] Record initial discovery (`2026-12-23-bazel-rust-3-screenshare-bridges-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests (pre-approved by operator after `n1` review, 2026-12-23)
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
