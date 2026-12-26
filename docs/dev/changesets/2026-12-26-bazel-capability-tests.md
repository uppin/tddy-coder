# 2026-12-26 — Run the capability tests under Bazel in CI (`#bazel-only-rust` 2/16)

**Type:** Architecture (build and test infrastructure)
**PR:** [#1399](https://github.com/uppin/tddy-coder/pull/1399) · **Branch:** `feature/bazel-only-rust/capability-tests`

## Summary

The acceptance runner takes the capabilities a host offers and runs those sets after the hermetic run; a capability
not named stays build-only. The `Bazel` check offers `host-tools`, `host-root` and `cgroups`. Only cargo ran these
tests before, so the cargo test jobs could not go.

## Technical changes

- **`scripts/bazel-acceptance.sh --capabilities`**, with `scripts/bazel-capabilities.sh` as the preflight and
  `scripts/bazel-run.sh` as the one way to call Bazel. For a named capability the runner passes
  `--test_arg=--show-output`, reads each target's `test.log` written by this run, and fails on a line starting `SKIP:`
  or `Skipping:`, or on a passing target with no log.
- **`bazel/rust.bzl`:** `nonhermetic_tests` also takes a dict of file → capability, or a list of capabilities for a
  file that needs a different one per platform. `scripts/bazel-affected.ts` lists such a target once per capability,
  and treats a change to the preflight as a full rebuild.
- **`.github/workflows/bazel.yml`:** installs tmux, OpenSSH and ripgrep, sets
  `kernel.apparmor_restrict_unprivileged_userns=0` and runs the runner under `systemd-run -p Delegate=yes` as the
  runner user. `.bazelrc` keeps `build:ci` on `processwrapper-sandbox`.
- **Ported to Bazel:** the tmux, OpenSSH and ripgrep suites of `tddy-agent-launch`, `tddy-cli-sessions`,
  `tddy-tool-engine`, `tddy-worktree-service` and `tddy-session-lifecycle`; `tddy-supervisor`'s nine remaining
  real-binary suites (`host-root`); `tddy-daemon-sandbox`'s five files and the seatbelt suites of `tddy-daemon-rpc`
  and `tddy-sandbox-app`.
- **Tests:** `ssh_exec_start_acceptance` and `remote_shell_exec_acceptance` make their own stand-in target, and the
  jail runner test uses a work directory short enough for `AF_UNIX`. No assertion changed.

## TODO entries

- Resolved and deleted: *Bazel: `tddy-agent-launch` tests left out of the Bazel build*
  (`2026-12-22-bazel-tests-tddy-agent-launch`) and *Bazel: `tddy-cli-sessions` tests left out of the Bazel build*
  (`2026-12-22-bazel-tests-tddy-cli-sessions`).
- Added: [the capability run has not run on CI](../todo/2026-12-26-the-capability-tests-have-not-run-on-ci.md).
- Narrowed: the Linux-jail entry (`2026-11-02`) and the `tddy-supervisor`, `tddy-daemon-sandbox`, `tddy-tool-engine`,
  `tddy-worktree-service`, `tddy-session-lifecycle`, `tddy-daemon-rpc` and `tddy-sandbox-app` Bazel entries.

## Verification

A Linux host with Bazel and no cargo, no `rg`, no root and unprivileged user namespaces refused:

- every script test in `ci.yml`'s list passes but the two `vite-prebundle` ones, which need `node_modules`;
- clippy (`-Dwarnings`) and rustfmt are clean on every target of the nine changed packages;
- their hermetic tests and the two flat-dependency guards: 422 of 423 targets pass, and
  `target_back_channel_shell_acceptance` needs `zsh`, which the host has not;
- `--config=host-tools`, all but the two files that need `rg`: 42 of 43 targets pass, and
  `orchestrator_reach_acceptance` needs `rg` too. No tmux, sshd or ssh-agent process outlived the run;
- the thirteen `host-root` targets pass through `--capabilities host-root`;
- `--capabilities cgroups` fails, naming the five jail tests that skipped while Bazel reported their targets as passed.

Not run anywhere: the workflow change, a jail case on Linux, `grep_context_acceptance`, `search_window_engine`, and
the macOS seatbelt suites.
