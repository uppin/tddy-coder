# oversized-file: build.rs

**Location:** `packages/tddy-vm/src/build.rs`
**Category:** oversized-file
**Detected:** 2026-12-26 — `/pr-wrap` step 3.5 on PR #1398 (`#bazel-only-rust` 1/16)
**Metrics:** **1,306 production lines** (to the first `#[cfg(test)]`) · budget 500 · **2.6× over**
**Thresholds breached:** length 1306 > 500
**Status:** Open — **unclaimed**

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-26 | 1324 → 1323 | Already over before PR #1398, which compiled the toolchain Dockerfile in without growing the file. Not split there: the restructure engine drives rust-analyzer through cargo, which that stage did not run. |
| 2026-12-26 | 1305 | **better** by 18 (1323 → 1305): `#flat-deps` 12/15 (#1382) passes the filesystem port in. Still over budget, not split |
| 2026-12-28 | 1305 → 1305 | #1456 (`#flat-api` 1/9): touched by it and **unchanged by it** — the mechanical `tddy_service::` → `tddy_service_interface::` path rename only (rustfmt reflow on the renamed lines). Still over budget, stays open |
| 2026-12-28 | 1305 → 1306 | **worse** by 1 in #1484 (`#flat-ports 12/16`): `build_vm_image` takes the injected engine and drives discover → find → lower → build through the port. Still over budget, stays open |
| 2026-12-28 | 1324 → 1321 | **better, not closed** — #1544 (`#flat-t4`): values moved to the crate's `:api` and wiring; nothing else split |

## What the tool found

Listing built images, choosing and preparing the host toolchain (native or Docker), the Docker
volume and mirroring helpers, the Buildroot pipeline and the RPC task bodies share one file.

## What would close it

Move the toolchain concern (`HostToolchain`, the Dockerfile and its image, the volume and mirroring
helpers) into a `build::toolchain` module with the restructure engine, then the Buildroot pipeline
into one of its own, and re-measure.
