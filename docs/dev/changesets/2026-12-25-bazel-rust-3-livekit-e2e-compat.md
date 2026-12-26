# 2026-12-25 — Bazel for the Rust crates, streak 3 (6/12): `tddy-e2e` and `tddy-livekit-compat-tests`

**Type:** Feature (build infrastructure)
**PR:** [#1344](https://github.com/uppin/tddy-coder/pull/1344) · **Branch:** `feature/bazel-rust-3/livekit-e2e-compat`
**Snapshot mode:** full

## Summary

Moved `tddy-e2e` (all 24 integration suites plus its unit target) and `tddy-livekit-compat-tests` (library, unit target and
the `livekit_test_placement` guard) onto Bazel (`_OFF_BAZEL` → `_ON_BAZEL`), both `wiring_tests_only` and so `testonly = True`.
The 25 LiveKit-container suites of `tddy-livekit-compat-tests` stay with cargo (`excluded_tests`, operator decision 2026-12-23).
Running the suites under Bazel exposed two races that were already there under cargo; both are fixed with signalling.

## Technical changes

- **`packages/tddy-e2e/BUILD.bazel`:** `crate_features = ["default", "livekit"]` (cargo unifies `livekit` through
  `tddy-livekit-compat-tests`), `stage_test_bins` with `tddy-coder` (`//packages/tddy-coder-cli:bin-tddy-coder`) and
  `tddy-demo`, `test_data = ["//:e2e-root-files"]`, and `per_test_data` giving `install_supervisor` the agent spec files
  (`//packages/tddy-coding-agent-specs:specs`).
- **Root `BUILD.bazel`:** the `testonly` `//:e2e-root-files` filegroup (every root script and template the script-contract
  tests read: `install`, `release`, `test`, `web-dev`, `desktop-dev`, `publish.sh`, `*.yaml.production`, `scripts/dev-*.sh`,
  `scripts/package-deb.sh`, `.config/livekit-server.image`); both crates moved to `_ON_BAZEL`.
- **`packages/tddy-livekit-compat-tests/BUILD.bazel`:** `test_data = ["//:workspace-cargo-files"]` for the placement guard,
  no `dev_deps`, 25 `excluded_tests`.
- **Script tests under Bazel:** `test-setup.sh` puts `.` first on `PATH`, so the `install` script, run from a temp checkout,
  resolved its own `install -m 0755` to itself. `install_script`, `install_supervisor` and `sandbox_runner_shipping_acceptance`
  pass the child `tddy_e2e::test_util::path_without_relative_entries()` (new; the same value under cargo).
  `dev_process_script` makes its repo root absolute and counts a killed-but-unreaped zombie as gone (`ps -o stat=`).
- **`grpc_full_workflow` race:** the presenter was started with an initial prompt and the test also sent
  `SubmitFeatureInput`, which the running workflow took as an answer to whichever question was open: 19, 23, 27 or 31
  transitions depending on scheduling, and the test had grown four expected lists (with and without a demo, short and long) to tolerate it. It now starts with no prompt,
  so the intent sent over its subscribed stream starts the workflow, and it asserts the one 19-transition sequence.
- **`stdio_remote_control_acceptance` race:** the test probed a free port, released it and handed it to
  `tddy-coder --stdio --grpc`; under load another test took it. The child now binds `--grpc 0` with a known `--session-dir`,
  and the test connects to the address the child logs. `tddy-coder`'s `--stdio --grpc` listener logs its bound address
  (`gRPC server listening on <addr>`) instead of the requested port, as the daemon listener already did.

## Metrics (`tools/flat-dependencies/lines.py`)

| Target | Production lines before / after | Test lines before / after | Treatment |
|---|---|---|---|
| `tddy-e2e` | 1,033 / 1,038 | 6,681 / 6,597 (four expected lists collapsed into one) | none |
| `tddy-livekit-compat-tests` | 0 / 0 | 5,618 / 5,618 | none |
| `tddy-coder` | 6,285 / 6,285 | 8,946 / 8,946 | none |

No allowlist row added or cut; no deep-to-deep edge added. `packages/tddy-coder/docs/code-issues/oversized-file-run.md`:
touched, not grown (2,360 → 2,360).

## Verification

- Linux host, `linux-sandbox`, branch rebased on `#1343` `0b21fa0ad` (master with the hermetic C/C++ toolchain):
  - `bazel/acceptance/livekit-e2e-compat.txt` plus `//tools/flat-dependencies:guard_test` and `:lines_test`: **29/29 pass**.
  - Every `tddy-e2e` suite at `--runs_per_test=10 --nocache_test_results`, all running concurrently: **250/250 runs pass**.
  - `grpc_full_workflow`, `stdio_remote_control_acceptance`, `dev_process_script`, `install_script` and
    `install_supervisor` at `--runs_per_test=20`: **20/20 each**.
  - `rustfmt --edition 2021 --check` on every changed `.rs` file: clean.
- Cargo and the full workspace are CI's (the PR's checks).
