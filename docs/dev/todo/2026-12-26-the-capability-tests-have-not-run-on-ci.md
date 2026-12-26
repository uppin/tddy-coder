# 2026-12-26 — The `Bazel` check's capability run has not run on CI, and the jail suites have never run there

**Category:** Deferred from `#bazel-only-rust` 2/16
**Source:** [#1399](https://github.com/uppin/tddy-coder/pull/1399)

## What is not known

The runner's `--capabilities` and its skip check were run on a developer host. The workflow around them needs a real
run:

- the package install, the `kernel.apparmor_restrict_unprivileged_userns=0` step and the
  `systemd-run -p Delegate=yes` unit: its environment, exit status, output and the ownership of Bazel's output base
  for the steps after it;
- every Linux jail case under `--config=cgroups`, and whether the cgroup subtree of the unit is enough for them;
- `grep_context_acceptance` and `search_window_engine`, which need `rg`;
- the hermetic jail tests of `tddy-session-lifecycle`, which skipped themselves while user namespaces were refused.

## Why deferred

No pull request run had happened when the change was wrapped, and no developer host of the change had root, `rg` or
unprivileged user namespaces.

## What would close it

Read the first `Bazel` run that reaches these targets and fix what it reports. A skipped jail test fails it by name.
