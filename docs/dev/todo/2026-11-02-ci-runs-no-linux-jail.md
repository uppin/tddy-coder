# 2026-11-02 — The codebase-jail tests are ignored on Linux

**Category:** Deferred from `#agent-tools` 4/12 (#793)
**Source:** `/fix-pr` on `feature/agent-tools/build-tools` (CI run 41478190972)
**Consent:** the developer chose to defer this on 2026-11-02 during `#agent-tools` 4/12.

## What is missing

CI's job `Test changed Rust code with host tools` creates Linux jails: it lifts the restriction on unprivileged user
namespaces and runs inside a delegated cgroup subtree, and a jail test that cannot create a jail there fails.

Two kinds of jail test still do not run on Linux:

- those marked `#[cfg_attr(target_os = "linux", ignore = ...)]` in `sandboxed_codebase_placement_acceptance` and
  `sandboxed_codebase_lifecycle_acceptance`, whose reason (no CI runner can build a jail) does not hold for that job;
- `a_jailed_shell_tab_cannot_write_outside_its_grants`, which fails until Linux confines writes
  ([pivot_root](2026-06-28-tddy-sandbox-cgroups.md)).

## What would close it

The Linux-ignored codebase-jail tests run or removed.
