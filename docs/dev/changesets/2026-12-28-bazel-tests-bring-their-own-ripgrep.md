# 2026-12-28 — Bazel tests bring their own ripgrep

**Type:** Bug Fix (test infrastructure)

The Bazel tests whose `Grep` runs ripgrep needed the host's `rg` on `PATH`, so they sat outside the hermetic
run as `nonhermetic-test host-tools`. A host without `rg` could not run them, and a host with a different
one answered with its own results.

- `Grep` now runs the binary `TDDY_RG_BINARY` names when it is set and not empty, else `rg` from `PATH` as
  before. A value with a path separator is made absolute against the process's own directory first,
  because the child's working directory is the searched worktree, not ours.
- `MODULE.bazel` pins ripgrep 16.0.0 archives for the three host platforms, each `testonly`; `//bazel:ripgrep`
  selects the archive of the execution platform. The product never touches it: the rule in the archive
  carries `testonly` itself, since Bazel ignores the attribute on an alias.
- The suites of `tddy-tool-engine` and `tddy-daemon-rpc` that only needed `rg` get the pinned binary as
  `test_data` and name it through `TDDY_RG_BINARY`. `grep_context_acceptance`, `search_window_engine` and
  `orchestrator_reach_acceptance` moved back to the hermetic run; `remote_shell_exec_acceptance` stays
  non-hermetic, for OpenSSH's `ssh`.
- The `host-tools` capability asks for the host's `rg` on macOS only, where one jail test still runs it.
