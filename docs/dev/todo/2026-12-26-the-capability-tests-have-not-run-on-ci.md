# 2026-12-26 — The `Bazel` check's capability run has not run on CI, and the jail suites have never run there

**Category:** Deferred from `#bazel-only-rust` 2/16
**Source:** [#1399](https://github.com/uppin/tddy-coder/pull/1399)

## What is not known

The first run that reached these targets (51953621325) showed the package install, the user-namespace step and the
delegated unit working, `grep_context_acceptance` and `search_window_engine` passing, and the jail cases failing.
The causes were fixed afterwards and proven in a container on a developer host, not yet on CI:

- every Linux jail case under `--config=cgroups`, in the delegated cgroup subtree of the runner's unit;
- the `Bazel result` job, which posts a dispatched run's and its shards' outcomes on its commit, and the
  `bazel-report-*` artifacts it and `scripts/ci-status.sh` read.

## Why deferred

The developer host refuses unprivileged user namespaces, so the jail cases ran there only inside a container.

## What would close it

Read a `Bazel` run of the fixed head and fix what it reports. A skipped jail test fails it by name.
