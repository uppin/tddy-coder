# 2026-11-02 — CI runs no Linux jail: every cgroups jail suite self-skips there

**Category:** Deferred from `#agent-tools` 4/12 (#793)
**Source:** `/fix-pr` on `feature/agent-tools/build-tools` (CI run 41478190972)
**Consent:** the developer chose to defer this on 2026-11-02 during `#agent-tools` 4/12.

## What is missing

CI's `ubuntu-*` runners restrict unprivileged user namespaces (AppArmor
`kernel.apparmor_restrict_unprivileged_userns`), so `tddy_sandbox_cgroups` cannot create a jail
there and fails fast (`sandbox unsupported on linux: unprivileged user namespaces are unavailable`).
The **cargo test jobs** of `ci.yml` leave it so, and every Linux jail suite they run skips itself and reports
as passing.

The `Bazel` check no longer does (`#bazel-only-rust` 2/16): it lifts the restriction, runs inside a delegated
cgroup subtree and runs the `cgroups` set, which holds `tddy-sandbox-cgroups`' `jail_smoke` and
`stdio_piping_acceptance` and `tddy-daemon-sandbox`'s `action_sandbox_acceptance` and
`hermetic_build_action_acceptance`. It is not a required check.

## What would close it

The cargo test jobs going (`#bazel-only-rust` 15/16), with the `Bazel` check seen to run the jail suites
rather than skip them.
