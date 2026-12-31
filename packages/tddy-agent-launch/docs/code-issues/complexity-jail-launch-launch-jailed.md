# complexity: launch_jailed

**Location:** `packages/tddy-agent-launch/src/jail_launch.rs:135` — `LaunchSessions::launch_jailed`
**Category:** complexity
**Detected:** 2026-11-02 — `/pr-wrap` step 4 (`/analyze-clean-code`) on PR #794 (`#agent-tools` 5/12)
**Metrics:** **156 lines** (fn line to closing brace) · 5 parameters + `self` · budget 60 lines, 5 parameters
**Thresholds breached:** length 147 > 60
**Restructure:** `extract_method` — `/code-restructuring` territory
**Status:** Open — deferred to the #agent-tools sweep node (developer, 2026-11-02) — **unclaimed**

## Measurement history

| Run | Metric | Note |
|---|---|---|
| 2026-11-02 | 147 lines | first detection; new in this PR |
| 2026-11-06 | 150 → 151 | **worse by 1** in #823 (`#agent-tools` 17/19); measured fn line to closing brace on `origin/feature/agent-tools/spec-backend` (`d325fba73`) and HEAD; no coverage run. Not split: restructuring deferred to the `#agent-tools` sweep node (n20) by the developer |
| 2026-11-11 | 151 → 161 | **worse by 10** in #891 (`#usage-binding 2/5`): the usage context is recorded with the jail's home once `lower_tool_jail` has resolved it (a 2-line comment and a 7-line call); br |
| 2026-11-21 | 161 → 156 | **better by 5** in #966 (`#session-liveness` 7/8): the egress-shim port choice is `pick_egress_shim_port`, shared with the tab-jail launch (which `launch_jailed` therefore did not grow to serve). Still open — the three cuts below are untouched. Measured fn line to closing brace on `origin/feature/session-liveness/target-shell-tab` and HEAD |
| 2026-12-30 | 181 → 178 | **better** by 3 (#flat-t4 49): the jail's conversation calls come from the injected source. Still over budget; stays open |
| 2026-12-31 | unchanged | #1623 (`#flat-t4` 47) changes only the file's imports and one doc link; the function body is untouched |

## What the tool found

The shared jail launcher, added by #794. One body records the role, lowers the closure (`lower_tool_jail`), picks the shim port, writes the exec plan, builds the runner argv and spawn, spawns, waits for ready, dials and bridges, and registers the session state. Each step is a few lines, but the body is their sequence, and it is the function #796 and #797 will call.

## What would close it

Three cuts along the existing steps: the spawn (argv → `SandboxRunnerSpawn` → `spawn_sandbox_plan`), the ready wait with its egress-log error, and the bridge-and-register tail. Each takes the `JailedSession` fields it reads, so no new parameter appears.
