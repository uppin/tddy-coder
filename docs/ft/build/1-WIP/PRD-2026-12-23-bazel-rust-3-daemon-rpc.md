# PRD: Bazel for the Rust crates, streak 3 — build tddy-daemon-rpc with Bazel

**Date**: 2026-12-23
**PRD type**: Feature (development build infrastructure)
**Status**: Draft — `#bazel-rust-3 7/10`

## Affected features

- Repository build (developer tooling): the host-only Bazel build of the Rust workspace beside nix + cargo
  ([`docs/ft/build/bazel.md`](../bazel.md)). No product feature changes; `tddy-build` (the product's own engine) is
  unaffected.

## Summary

Move `tddy-daemon-rpc` (39 workspace deps, 16 workspace dev-deps, 147 integration tests + unit tests) onto Bazel, wiring its `test_bins` and `test_data` and excluding only the tests proven to need nested seatbelt or host `ssh-keygen`/`ssh-agent`.

## Background

The operator's goal is all of the repository's Rust code on Bazel, with every exclusion a backlog to burn down
(2026-12-22). `#bazel-rust` (PRs #1292–#1304) and `#bazel-rust-2` (PRs #1306–#1338) put 116 workspace crates on
Bazel, leaving 20 crates behind LiveKit/webrtc (`webrtc-sys`'s prebuilt `libwebrtc`) and Tauri Desktop
(`packages/tddy-desktop/src-tauri`). Streak `#bazel-rust-3` moves all 20 remaining crates onto Bazel across 10
independently mergeable PRs in one linear stack (`stack libwebrtc-livekit`).

## Proposed changes

**Changing:** `tddy-daemon-rpc` — moved onto Bazel via `tddy_rust_crate` (and any unblocked tests in already-on-Bazel
crates re-enabled).

**Staying the same:** every `Cargo.toml`, `Cargo.lock`, `flake.nix`, `./test`, `./dev`, `.cargo/config.toml`, CI
workflows, and the crates' Rust sources except where the changeset's Responsibility explicitly names a Bazel-required
adaptation (each kept cargo-green with its own cargo test).

## Impact analysis

- **Technical:** Bazel files (and any explicitly scoped Rust/script adaptations); a Bazel-only diff runs the full
  cargo CI (`scripts/ci-web-only.ts` fails closed), proving nothing in cargo broke.
- **Users / developers:** none unless they run Bazel (`scripts/bazel-acceptance.sh`).

## Implementation plan

See the changeset `docs/dev/1-WIP/2026-12-23-bazel-rust-3-daemon-rpc.md` (§ Green steps).

## Flat-dependency policy alignment (2026-12-25)

Re-planned against `#1357` (`cfc7ccc56c`, `docs/dev/guides/flat-dependencies.md`):
- **Cuts forbidden test edge `tddy-daemon-rpc` → `tddy-room-testkit`** by moving `tests/session_room_exec_tool_acceptance.rs` (plus the 2 tool-client round-trip wiring tests) into `packages/tddy-daemon-rpc/whole/wiring-tests/` (`wiring_tests_only`, `testonly = True`).
- Splits `//packages/tddy-session-tool-client/api` and `//packages/tddy-daemon-rpc/api` (`FLAT_DEPENDENCY_PACKAGES`).
- Cuts allowlist rows `P147` (`tddy-daemon-rpc` → `tddy-session-tool-client`) and `T10` (dead `tddy-livekit`, 0 refs) + their `MAY_STAY` lines; clears `waits_for: "#1345"` on the remaining 37 rows.
- Keeps `packages/tddy-daemon-rpc/BUILD.bazel` `test_bins` strictly to `tddy-acp-stub` (`library_for_tests`), avoiding `tddy-tools-cli` (`wiring`) and `tddy-sandbox-runner` (unallowlisted).
- Documents Rule 10 size counts (`tddy-daemon-rpc` 24,803 prod / 48,408 test, shrinking slightly; `none` here, split order tracked in `docs/dev/todo/2026-12-25-flat-dependencies-split-order.md`) and adds `guard_test` + `lines_test` to the acceptance list.

## Acceptance criteria

- [ ] `scripts/bazel-acceptance.sh bazel/acceptance/daemon-rpc.txt` exits 0 on a macOS host with no nix on `PATH`
- [ ] `scripts/bazel-acceptance.sh --all` exits 0 (no earlier list regressed)
- [ ] Every test left out is recorded in its crate's `docs/dev/todo/` file with the real cause it failed for
- [ ] The PR's cargo CI is green
- [ ] `scripts/flat-dependencies-check.sh` (`//tools/flat-dependencies:guard_test` and `:lines_test`) exits 0
