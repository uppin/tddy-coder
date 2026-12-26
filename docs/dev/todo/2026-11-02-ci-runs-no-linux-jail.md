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
`hermetic_build_action_acceptance`; one of those that skips itself fails the check. It is not a required check.

It holds the jail suites of `tddy-session-lifecycle` too (`sandbox_shell_tab_jail_linux`,
`sandboxed_claude_cli_acceptance`, `sandboxed_cli_harness_acceptance`, `sandboxed_cursor_cli_acceptance`) and
`tddy-sandbox-cgroups`' `bind_mount_acceptance`. Two kinds of jail test there still do not run: those marked
`#[cfg_attr(target_os = "linux", ignore = ...)]` in `sandboxed_codebase_placement_acceptance` and
`sandboxed_codebase_lifecycle_acceptance`, whose reason (no CI runner can build a jail) no longer holds for this
check, and `a_jailed_shell_tab_cannot_write_outside_its_grants`, which fails until Linux confines writes
([pivot_root](2026-06-28-tddy-sandbox-cgroups.md)).

## What would close it

The cargo test jobs going (`#bazel-only-rust` 15/16), and the Linux-ignored codebase-jail tests run or
removed.
