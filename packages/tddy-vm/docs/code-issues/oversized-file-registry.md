# oversized-file: registry.rs

**Location:** `packages/tddy-vm/src/registry.rs`
**Category:** oversized-file
**Detected:** 2026-12-05 — `/pr-wrap` step 3.5 on PR #1125 (`#host-roster` 6/10)
**Metrics:** **552 production lines** (no `#[cfg(test)]` block) · budget 500 · **1.1× over**
**Thresholds breached:** length 552 > 500
**Restructure:** `move_impl_members` of the run-record persistence methods to `run_record.rs` — refused by the engine (see Measurement history)
**Status:** Open — **unclaimed**

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-05 | 495 → 552 | PR #1125 added the run-record write/remove on `start`/`stop` plus `run_record_path` / `write_run_record` / `remove_run_record` (57 lines). `tddy-tools restructure check --deep` on a `move_impl_members` plan (those three methods → `tddy_vm::run_record`) refused the seam: the members use `VmRunRecord`, `VmHandle` and `Storage`, all private to the `registry` module, and the engine does not widen a private field or method of a type it splits. Per the PR's instructions the split was not done by hand; this record is the deferral. |
| 2026-12-26 | 549 | **better** by 3 (552 → 549): `#flat-deps` 12/15 (#1382), the registry takes the `Fs` port. Still over budget |

## What the tool found

`VmManager`'s registry — spec storage (JSON file or manifest library), define/start/stop/status/
remove — shares one file with the per-VM run-record persistence a started VM leaves beside its
manifest.

## Why it matters here

The run record is read at daemon restart by `reconcile_run_records` (in `run_record.rs`), so its
persistence belongs with that module; keeping the write side in `registry.rs` splits one concern
across two files and pushed this one over budget.

## What would close it

Move `run_record_path`, `write_run_record` and `remove_run_record` into the `impl VmManager` block
in `run_record.rs` with the restructure engine, once the engine can cut the seam (or the private
items they use move first). Re-prove with `restructure check --deep`, then re-measure this file
under 500 production lines.
