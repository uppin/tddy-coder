# 2026-12-26 — The developer commands build with Bazel (`#bazel-only-rust` 11/16)

**Type:** Architecture Change
**PR:** [#1408](https://github.com/uppin/tddy-coder/pull/1408) · **Branch:** `feature/bazel-only-rust/dev-scripts`
**Snapshot mode:** full

## Summary

`./test`, `./verify`, `./web-dev`, `./desktop-dev`, `./run-index-daemon`, `./claude-sandbox` and
`./snapshot-mode build-local` build Rust with Bazel. Arguments and `.verify-result.txt` are what they were.
`tauri dev`, `./release --desktop`, `./vm-tests` and CI's tests and lint still use cargo.

## Technical changes

- `scripts/bazel-test.sh` maps cargo's arguments to Bazel targets; `scripts/bazel-package.sh` maps a Cargo package
  name to its Bazel package. A name that matches no test fails, and `--test` naming a file Bazel leaves out says why.
- The launchers stage through `scripts/bazel-bins.sh`, which leaves an unchanged binary in place.
  `scripts/dev-runtime-binaries.sh` is deleted: the `dev` set of `bazel/binaries.tsv` is the one list.
- Snapshot mode refuses every Bazel invocation, as it refuses cargo: `scripts/bazel-run.sh`,
  `scripts/bazel-acceptance.sh`, `./dev` and the wrappers. A Bazel file counts as a Rust change.
- `./web-dev` and `./desktop-dev` take the user name from the process when `USER` is not set.
- `./test` no longer passes `--test-threads=1`. Two `tddy-tools` lib tests that only a serial run kept apart are fixed.
- `./test` no longer sources `scripts/ssh-exec-test-fixture.sh`.
- The missing-binary hints of the web tests name `scripts/bazel-bins.sh`; `examples/echo_terminal` is a row of the
  `fixtures` set, which both `Rust build` jobs build.

Guide: [bazel.md § Tests and launchers](../guides/bazel.md#tests-and-launchers). Feature docs:
[build/bazel.md](../../ft/build/bazel.md), [web/local-web-dev.md](../../ft/web/local-web-dev.md).

A worktree that is already in snapshot mode has no Bazel wrappers: `./dev` says so, and `./snapshot-mode on` again
writes them.

## Backlog entries closed

- *`./test` reports success on a failing suite, and skips binaries its tests need* (2026-09-09): the script returns
  Bazel's status through its `tee` (`scripts/bazel-test-script.test.ts`), and a suite's binaries are declared in its
  `test_bins`, so Bazel builds them.
- *`./test` hides every target after the first failure* (2026-08-02): every run is `bazel test --keep_going`.
- *`spawn_conversation_errors_when_tddy_socket_is_unset` races an env-setting test* (2026-10-25): the test is
  `#[serial]`.

## Not proven when this was written

macOS (bash 3.2, `./claude-sandbox`), arm64, the workflow changes, `./web-dev` with Vite and `./desktop-dev` with
`tauri dev` in a nix shell, and the Cypress and Playwright files that carry new hints had no run.
