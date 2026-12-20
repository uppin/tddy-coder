# 2026-12-20 — split the six over-budget files the host-level launch script store grew

**Category:** Deferred from the host-level launch script store fix (`fix/agent-launch/home-roster-launch-gate`)
**Source:** `/pr-wrap` file-length gate, range `origin/master` (`c99b4d94`)`..HEAD`, production lines
counted to the first `#[cfg(test)]`
**Consent:** the operator deferred all six splits on 2026-12-20 (option A). No sweep is planned

The fix moves launch scripts from each session's `host-roster.yaml` to the host-level
`<tddy home>/hosts/launch-scripts.yaml`, so a start on a host finds the script whichever session
installed it. It grew six files that were already over the 500-production-line budget on `origin/master`.
None is decomposed here. In `tddy-host-roster`, `store.rs` shrank (251 → 72), and the new
`launch_script_store.rs` (271) holds what moved out of it.

| File | Production lines (`origin/master` → this fix) | What this fix added | Record |
|---|---|---|---|
| `packages/tddy-agent-launch/src/launch_manifest.rs` | 635 → 677 | the gate reads the host-level store and returns a `Result`, logs its decision at INFO; `tddy_home_of_session_dir` | `packages/tddy-agent-launch/docs/code-issues/oversized-file-launch-manifest.md` |
| `packages/tddy-agent-launch/src/opencode_cli_spawn/resume.rs` | 584 → 594 | the resume's tddy home, the gate and worktree scripts read from the store, failing on a store error | `packages/tddy-agent-launch/docs/code-issues/oversized-file-opencode-cli-spawn-resume.md` |
| `packages/tddy-host-roster/src/roster.rs` | 519 → 530 | `HostRosterDeps.launch_scripts`; put / get / install / worktree scripts use the store under the caller's tddy home | `packages/tddy-host-roster/docs/code-issues/oversized-file-roster.md` |
| `packages/tddy-agent-launch/src/opencode_cli_spawn.rs` | 544 → 549 | the start's gate and worktree scripts read from the store, failing on a store error | `packages/tddy-agent-launch/docs/code-issues/oversized-file-opencode-cli-spawn.md` |
| `packages/tddy-agent-launch/src/opencode_cli_spawn/harness_launch.rs` | 584 → 585 | doc wording | `packages/tddy-agent-launch/docs/code-issues/oversized-file-opencode-cli-spawn-harness-launch.md` |
| `packages/tddy-daemon/src/host_roster_wiring.rs` | 629 → 630 | constructing `HostRosterDeps.launch_scripts` | `packages/tddy-daemon/docs/code-issues/oversized-file-host-roster-wiring.md` |

**Why deferred.** It is a bug fix, and each file was over budget before it. The obvious seam for
`launch_manifest.rs` is moving the gate (`TargetLaunchGate`, `decide_target_launch`,
`gate_for_launch`, `cached_script_for_launch`, `worktree_scripts_for_launch`, the host id helpers and
`tddy_home_of_session_dir`) into its own `launch_gate` module, which would take it under 500 by itself.

**What would close it:** the splits the six records describe, each done as its own change. This
entry is deleted with the last record.
