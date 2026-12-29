# 2026-12-29 — Seven tests are ignored because no run gives them their tool

**Category:** Found while stopping tests from skipping themselves and passing

## What is wrong

These tests are `#[ignore]`d, and no CI job runs them. Each fails, naming what is missing, when it is asked for without
its tool (`--test_arg=--ignored`):

| Test | Needs |
|---|---|
| `packages/tddy-build/whole/tests/example_monorepo.rs` `ts_monorepo_builds_with_real_bun`, `ts_cache_hits_then_misses_after_source_edit` | `bun` on the test's `PATH` |
| `packages/tddy-build/whole/tests/example_workspace.rs` `rust_workspace_builds_with_real_cargo`, `rust_cache_hits_then_misses_after_source_edit` | `cargo` on the test's `PATH` |
| `packages/tddy-session-lifecycle/tests/acceptance_daemon.rs` `acceptance_daemon_starts_and_serves_config` | a built `tddy-daemon` and `packages/tddy-web/dist` |
| `packages/tddy-sandbox-darwin/whole/wiring-tests/tests/seatbelt_confinement_acceptance.rs` `a_strict_profile_still_lets_the_claude_binary_report_its_version`, `a_strict_profile_denies_reading_a_path_not_on_the_allow_list` | macOS and `claude` on the `PATH` |

## What would close it

Bazel targets that deliver each tool (or a capability that offers it), run by a CI job with `--test_arg=--ignored` or
with the `#[ignore]` removed.
