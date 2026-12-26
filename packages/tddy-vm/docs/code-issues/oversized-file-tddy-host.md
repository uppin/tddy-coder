# oversized-file: tddy_host.rs

**Location:** `packages/tddy-vm/src/tddy_host.rs`
**Category:** oversized-file
**Detected:** 2026-12-26 — `/pr-wrap` step 3.5 on PR #1398 (`#bazel-only-rust` 1/16)
**Metrics:** **525 production lines** (no `#[cfg(test)]` block) · budget 500 · **1.05× over**
**Thresholds breached:** length 525 > 500
**Status:** Open — **unclaimed**

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-26 | 522 → 525 | PR #1398 added the guest's `./release` prerequisites. Their definitions went to `guest_toolchain.rs`; what is left here is the call, the package and the step it documents. Not split further: the restructure engine drives rust-analyzer through cargo, which that stage did not run. |

## What the tool found

The tddy host's user-data recipe, the daemon config it writes, and the bake and lifecycle calls that
boot the image share one file.

## What would close it

Move the daemon config rendering (`daemon_config_yaml` and its types) into its own module with the
restructure engine, and re-measure.
