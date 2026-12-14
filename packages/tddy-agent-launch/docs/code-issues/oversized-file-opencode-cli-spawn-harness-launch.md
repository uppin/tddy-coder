# oversized-file: harness_launch.rs

**Location:** `packages/tddy-agent-launch/src/opencode_cli_spawn/harness_launch.rs`
**Category:** oversized-file
**Detected:** 2026-12-14 — `/pr-wrap` step 3.5 file-length gate over PR #1238 (`#host-launch` 4/5);
measured to the first `#[cfg(test)]`
**Metrics:** **638 production lines** (594 on the stack base `357fe826d`) · budget 500 · 1.28× over
**Restructure:** not designed — the one-call manifest-env install block
(`launch_through_the_host_script`) and the legacy remote-command install block are the obvious
seams
**Status:** Open — already over on the base, grown +44 by #1238; split deferred to a follow-up
after the `#host-launch` stack lands, because n5 extends the manifest this file builds —
**unclaimed**

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-14 | 594 → 638 | #1238: the per-session shim install on both launch paths (manifest env for one-call, remote-command env for legacy) with the `PATH` prepend. Not split: n5 works the same manifest seam (stack rule), operator ruling defers splits |

## What would close it

A measured production-line count at or below 500, by moving each launch path's shim-install
block beside the path it serves (or into a shared `shim_install` caller both paths use), leaving
only the manifest assembly in the parent.
