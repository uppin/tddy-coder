# oversized-file: build.rs

**Location:** `packages/tddy-vm/src/build.rs`
**Category:** oversized-file
**Detected:** 2026-12-26 — `/pr-wrap` step 3.5 on PR #1398 (`#bazel-only-rust` 1/16)
**Metrics:** **1323 production lines** (to the first `#[cfg(test)]`) · budget 500 · **2.6× over**
**Thresholds breached:** length 1323 > 500
**Status:** Open — **unclaimed**

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-26 | 1324 → 1323 | Already over before PR #1398, which compiled the toolchain Dockerfile in without growing the file. Not split there: the restructure engine drives rust-analyzer through cargo, which that stage did not run. |

## What the tool found

Listing built images, choosing and preparing the host toolchain (native or Docker), the Docker
volume and mirroring helpers, the Buildroot pipeline and the RPC task bodies share one file.

## What would close it

Move the toolchain concern (`HostToolchain`, the Dockerfile and its image, the volume and mirroring
helpers) into a `build::toolchain` module with the restructure engine, then the Buildroot pipeline
into one of its own, and re-measure.
