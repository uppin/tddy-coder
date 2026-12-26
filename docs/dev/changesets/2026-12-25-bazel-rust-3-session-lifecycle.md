# 2026-12-25 — Bazel for the Rust crates, streak 3 (5/12): `tddy-session-lifecycle`, its `whole/tools-cli-tests` part, and three cut rows

**Type:** Feature (build infrastructure)
**PR:** [#1343](https://github.com/uppin/tddy-coder/pull/1343) · **Branch:** `feature/bazel-rust-3/session-lifecycle`
**Snapshot mode:** full

## Summary

Moved `tddy-session-lifecycle` (51 workspace dependencies, 140+ integration suites) onto Bazel (`_OFF_BAZEL` →
`_ON_BAZEL`). Its three tests that need `tddy-tools-cli`, `tddy-coder` or `tddy-session-sync` moved into a
`wiring_tests_only` part, `packages/tddy-session-lifecycle/whole/tools-cli-tests`. That cut allowlist rows `P283`,
`P301` and `P307`. The tests of `tddy-tool-engine` and `tddy-worktree-service` that waited for the crate are back on
Bazel. Running the crate's suites in Bazel's clean environment exposed two tmux bugs in `tddy-cli-sessions`, both
fixed here.

## Technical changes

- **Bazel targets:** `packages/tddy-session-lifecycle/BUILD.bazel` (`tddy_rust_crate`, all deps, `dev_deps` with
  `tddy-sandbox-cgroups` on Linux, staged `test_bins` for `tddy-acp-stub`, `tddy-demo-tui` and `tddy-tools`,
  `per_test_data` for the two suites that read sibling files). `bazel/rust.bzl` gains `per_test_data`. There is no
  `:api`: every port names a deep module's types (lesson 74a).
- **`whole/tools-cli-tests`** (`wiring_tests_only`, `testonly`, `lib = False`) holds `cli_spec_features_acceptance.rs`,
  `tool_session_host_socket.rs` and `session_sync_livekit_acceptance.rs` (still excluded: Docker). `P283`, `P301` and
  `P307` are deleted from `allowlist.json` and `MAY_STAY`. `waits_for: "#1343"` is cleared on the remaining rows.
- **Finding the build's own binaries under Bazel:**
  - `tddy_workspace_bins::bin_exe(name)` reads `CARGO_BIN_EXE_<name>` at run time as an absolute path, else
    `workspace_bin`. Under Bazel that variable is runfiles-relative, so the 14 helpers that linked it into a stub
    `tool-bin/` left a dangling link: `tool tddy-tools is unavailable`.
  - `test_run_env = {"TDDY_TOOLCHAIN_DIR": …-test-bin-dir}` hands the daemon's `TddyToolchain` the staged directory,
    which stands in for cargo's sibling-of-exe `target/debug`.
  - `runner_paths.rs` absolutizes `CARGO_BIN_EXE_tddy-tools` / `_tddy-sandbox-runner`.
- **`tddy-cli-sessions` (behaviour changes):**
  - `remain-on-exit` is chained onto the agent's `new-window` in the same tmux invocation
    (`new-window … ; set-option … remain-on-exit on`). A later invocation raced a fast agent's exit, and the window,
    session and server were gone first (`server exited unexpectedly`). This closes the known limitation in
    `docs/ft/daemon/warp-cli-session.md`.
  - `list-sessions` runs as `tmux -u …`, on the host and on a target. Without a UTF-8 locale the tmux client prints
    the `-F` format's tabs as `_`, so no session was listed. A daemon under systemd hits the same.
- **Test races fixed by waiting on state, never a timer:**
  - `tool_session_host_socket`: each stand-in coder is held on its own gate file, and the test waits for the
    earlier one's reap (it used to `sleep 1600ms`).
  - `agent_registry_support::stop`: waits until the daemon has let go of the killed agent's terminal.
  - `task_service_acceptance`: the long-lived PTY tool is `/bin/cat`; `/bin/sleep` with no operand exits at once.
  - `claude_cli_session`, `managed_codebase_workflow`, `claude_cli_permission_mode`: stubs that echoed and
    exited stay up (`exec cat`), so the session is still in the manager when looked up.
  - `session_list_starts_acceptance`: the list is read once the start task has ended; the stream's result can
    come before the task is marked succeeded.
  - `tddy-cli-sessions` `exposed_terminals`: each session gets a stub script of its own. Rewriting one script
    under a running `sh` ended the first session.
  - `session_branch_conflict_acceptance`: the owner worktree gets its own temp dir instead of a fixed
    `$TMPDIR/feat-auth-owner`.
- **Host tools:** 23 files that run the host's `tmux`, `ssh` or `ssh-keygen` are `nonhermetic_tests` under a new
  `host-tools` tag (`.bazelrc`: `test:host-tools --test_env=PATH`). `ssh_exec_start_acceptance` is excluded: it needs
  a real SSH host named `buildbox`. `docs/dev/todo/2026-12-22-bazel-tests-tddy-session-lifecycle.md` gives each cause.

## Metrics (`tools/flat-dependencies/lines.py`, `origin/master` → this PR)

| Target | Production lines | Test lines | Treatment |
|---|---|---|---|
| `packages/tddy-session-lifecycle` | 18,986 → 18,986 | 54,291 → 52,603 (+ `whole/tools-cli-tests` 1,736) | none (split order: `docs/dev/todo/2026-12-25-flat-dependencies-split-order.md`) |
| `packages/tddy-cli-sessions` | 4,800 → 4,795 | 3,204 → 3,237 | none |
| `packages/tddy-workspace-bins` | 244 → 255 | 190 → 190 | none |

Allowlist: `P283`, `P301`, `P307` deleted; no row added.

## Verification

See PR #1343 § Progress for the scoped Bazel runs (hermetic list, `--config=host-tools`, the unit targets of the
touched crates, `guard_test`, `lines_test`, and the `fs_port` negative control).
