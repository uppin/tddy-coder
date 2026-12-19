# complexity: wire_session_agent

**Location:** `packages/tddy-agent-launch/src/cli_agent_steps.rs:110` — `wire_session_agent`
**Category:** complexity
**Detected:** 2026-11-05 by `/pr-wrap` on PR #820 (`#agent-tools` 14/19), measured on `origin/feature/agent-tools/route-support` (`3c29698cd`) and HEAD at #820's wrap
**Metrics:** **84 lines** (fn line to closing brace)
**Thresholds breached:** length 80 > 60 (`/analyze-clean-code`)
**Status:** Open — partially fixed 2026-11-07 by #834 (87 → 84), still over 60 — unclaimed
**Verified:** ⚠ **not hand-verified** — the line count is machine-measured

## Measurement history

| Run | Lines | Note |
|---|---|---|
| 2026-11-05 | 0 → 80 | first detection — #820: the hooks, the managed workflow (`prepare_managed_workflow_inner`, eleven arguments), the operator-notify guidance and the role, each routing its `TDDY_*` pairs to the tool server. Not split: restructuring deferred to the `#agent-tools` sweep node (n20) by the developer (2026-11-04) |
| 2026-11-06 | 80 → 87 | **worse by 7** in #823 (`#agent-tools` 17/19): the operator-notify pairs go to the session pointer, not the agent process (`notify_env`, `session_pointer_of`); measured fn line to closing brace on `origin/feature/agent-tools/spec-backend` (`d325fba73`) and HEAD; no coverage run. Not split: restructuring deferred to the `#agent-tools` sweep node (n20) by the developer |
| 2026-11-07 | 87 → 84 | **better by 3** in #834 (`#agent-tools` 26/28): the hooks are given the session user's socket (`agent_tool_socket` input) instead of probing for one, so the `hook_socket` fallback is gone; measured fn line to closing brace on `origin/feature/agent-tools/split-remote-env` (`cd9026d9d`) and HEAD; no coverage run. Still over 60 |
| 2026-11-16 | 84 → 84 | #921 (`#remote-shell` 7/7): re-measured, brace-matched on `origin/feature/remote-shell/remote-hooks` (`529e4c653`) and HEAD — unchanged; this PR's `cli_agent_steps` growth is the shell slot writer beside it |
| 2026-11-19 | 84 → 84 | route-env pin: re-measured, brace-matched on this branch's HEAD — unchanged; the function is untouched, its file's slot-render group moved out to `cli_agent_steps/host_launch_slots.rs` (file 571 → 484 production lines) and `hook_params` gained the route's `route_env` param beside it |
| 2026-11-21 | 96 → 96 | #980 (`#orchestra` 2/9): the back channel (guidance, the hook token minted for a target child, the peer-name args, `first_prompt_guidance`) went in without growing it — the session tool transport moved out to `session_tool_env` and the hooks rule to `has_hooks`; brace-matched fn line to closing brace on `origin/feature/orchestra/path-reach` (`c4dace05c`) and HEAD. The 84 of the last row was measured by another counter; this one reads 96 on the base. Unchanged, still over 60 |
| 2026-12-19 | 105 → 117 | #1243 (`#orch-git-ssh` 1/2): every CLI start now mints a hook token and a spec without `operator_notify` gets `own_session_env` — +12 lines, brace-matched on `origin/master` (`b1cc9d7c1`) and HEAD. Not split: record kept, unclaimed; the own-session block is the next helper candidate beside the notify block |
| 2026-12-19 | 117 → 117 | #1249 (`#orch-git-ssh` 2/2): unchanged — the token file is begun by the caller, not here; brace-matched on `origin/master` (`876280622`) and HEAD |

## What would close it

Extract the managed-workflow block into `wire_managed_workflow(&ManagedWiring, …) -> ManagedLaunch` and the notify block into a helper with `code-restructuring` (`extract_method`); the shared tail (role toolset, tool-server env) is the same in `resumed_session_wiring` and can be one helper for both.
