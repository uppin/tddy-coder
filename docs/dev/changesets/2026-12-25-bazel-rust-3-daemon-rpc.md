# 2026-12-25 — Bazel for the Rust crates, streak 3 (7/12): `tddy-daemon-rpc`

**Type:** Feature (build infrastructure)
**PR:** [#1345](https://github.com/uppin/tddy-coder/pull/1345) · **Branch:** `feature/bazel-rust-3/daemon-rpc`
**Snapshot mode:** full

## Summary

Moved `tddy-daemon-rpc` (the daemon's RPC-family handlers: 39 workspace dependencies, 144 integration suites) onto Bazel
(`_OFF_BAZEL` → `_ON_BAZEL`), aligned with the flat-dependency policy (`#1357`). Two `:api` contracts are split out
(`//packages/tddy-daemon-rpc/api`, `//packages/tddy-session-tool-client/api`), the two suites that drive
`tddy-session-tool-client`'s implementation move into a `wiring_tests_only` part
(`packages/tddy-daemon-rpc/whole/wiring-tests`), and allowlist rows `P147` and `T10` are cut. 138 suites run hermetically,
three that run host tools run under `--config=host-tools`, and the three macOS Seatbelt suites stay with cargo. Running
them under Bazel exposed one suite that leaked a child process; that is fixed in the test.

## Technical changes

- **`packages/tddy-daemon-rpc/BUILD.bazel`:** `tddy_rust_crate` with `has_api`, `deps` on
  `//packages/tddy-session-tool-client/api` (not its implementation), `test_bins` for `tddy-acp-stub`, `tddy-askpass` and
  `tddy-tools` (staged, `stage_test_bins`), `test_run_env = {"TDDY_TOOLCHAIN_DIR": <the staged dir>}` so the daemon under
  test finds `tddy-tools` where cargo's `target/debug` sibling would be, `per_test_data` giving `//:workspace-cargo-files`
  to `rpc_handlers_shape` alone, `nonhermetic_tag = "host-tools"` for `async_start_acceptance`,
  `settling_git_key_gate_acceptance` (OpenSSH) and `orchestrator_reach_acceptance` (ripgrep), and three Seatbelt
  `excluded_tests` (`docs/dev/todo/2026-12-22-bazel-tests-tddy-daemon-rpc.md`).
- **`:api` splits:** `tddy-session-tool-client/api` (session-tool transport and envelope types, the token-renewal
  constants, `RenewalOutcome`, the approval bounds) and `tddy-daemon-rpc/api` (RPC-family handler contracts); each
  implementation re-exports its interface (`#[cfg(tddy_bazel_api)]`, `#![allow(unexpected_cfgs)]` at the crate root).
- **`packages/tddy-daemon-rpc/whole/wiring-tests`:** new Cargo member and Bazel package (`testonly`) holding
  `approval_round_trip_through_the_tool_client` and `remote_codebase_clone_placement_acceptance`; registered in the root
  `Cargo.toml`, `crates.json`, `FLAT_DEPENDENCY_PACKAGES` and `//:workspace-cargo-files`.
- **`tddy-room-testkit`:** `session_room_exec_tool_acceptance` (moved there by `#1358`) runs on Bazel with `tddy-tools`
  staged and `TDDY_TOOLCHAIN_DIR` set.
- **`project_home_terminal_keys_acceptance`:** its stand-in jail runner (`sleep 300`) was registered with the daemon and
  never stopped; cargo does not wait for it, Bazel's runner does, so the suite took 300 s and timed out. The fixture
  holds the jail state and stops it on drop (0.7 s).
- **Flat dependencies:** `P147` (`tddy-daemon-rpc` → `tddy-session-tool-client`) and `T10` (dead `tddy-livekit`
  dev-dependency) deleted with their `MAY_STAY` lines; `waits_for: "#1345"` cleared on the remaining rows. No row added.

## Metrics (`tools/flat-dependencies/lines.py`, base `#1344` → this PR)

| Target | Production lines before / after | Test lines before / after | Treatment |
|---|---|---|---|
| `tddy-daemon-rpc` | 24,803 / 24,780 (+ `:api` 42) | 48,094 / 47,505 | none (operator Step 6e, 2026-12-25; split order in `docs/dev/todo/2026-12-25-flat-dependencies-split-order.md`) |
| `tddy-session-tool-client` | 1,874 / 1,833 (+ `:api` 59) | 1,490 / 1,490 | none |
| `tddy-daemon-rpc/whole/wiring-tests` | — / 0 | — / 600 | new part |

## Verification

- Linux host, `linux-sandbox`, branch on `#1344` `11814637b`:
  - `bazel/acceptance/daemon-rpc.txt` build and test lines plus `//tools/flat-dependencies:guard_test` and `:lines_test`:
    **144/144 pass**.
  - `--config=host-tools`: `async_start_acceptance` and `settling_git_key_gate_acceptance` pass; with the OpenSSH tools
    taken off `PATH` both fail (`ssh-keygen runs: NotFound`). `orchestrator_reach_acceptance` fails on this host, which has
    no `rg` (`Grep: spawn failed`); it needs `rg` on the forwarding host's `PATH` (the nix dev shell has it).
  - fs_port negative control: a `std::fs::metadata` call added to `src/lib.rs` fails `test-fs_port`
    (`src/lib.rs:41`); reverted, it passes.
  - `rustfmt --edition 2021 --check` on every changed `.rs` file: clean.
- Cargo and the full workspace are CI's (the PR's checks).
