# oversized-file: builder.rs

**Location:** `packages/tddy-sandbox/contract/src/builder.rs` (was `packages/tddy-sandbox/src/builder.rs`)
**Category:** oversized-file
**Detected:** 2026-10-22 by `/pr-wrap` step 3.5 file-length gate on PR #670 (`#provider-route` 9/9)
**Metrics:** **598 production lines** (2026-12-28, after #1473) (counted to the first `#[cfg(test)]`) · budget 500
**Thresholds breached:** length 598 > 500
**Restructure:** required — not designed, `/code-restructuring` territory
**Status:** Open — unclaimed
**Moved:** 2026-12-28 (#1473, `#flat-ports` 3/16): the file is the sandbox `:api`'s `api/builder.rs`
now; the values it held are the interface's. 30 lines left it (`session_id_from`,
`short_ipc_socket_path`'s derivation) but it is still over budget.

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-10-22 | 573 | first record; 562 at PR #670's merge-base (`655970c72`), already over budget. +11 in #670: a hand-written `Debug` for `SecretSource`, so a literal secret in a plan never reaches a log line. |
| 2026-11-02 | 577 | **worse** by 4 in PR #792 (`#agent-tools` 3/12): `NetworkSpec.egress` and its doc. `EgressPolicy` itself is in the new `network.rs`. Not split: stack-shared |
| 2026-11-02 | 596 | **worse** by 19 in PR #794 (`#agent-tools` 5/12): `SandboxPlan::add_secret` (a plan assembled before its secrets were known) and the `secret_file_var` helper it shares with `SandboxBuilder::build`. Not split: stack-shared, and deferred to the #agent-tools sweep node (developer, 2026-11-02) |
| 2026-11-03 | 628 | **worse** by 32 in PR #799 (`#agent-tools` 10/12): `SandboxPlan.{context_dir, stdio}` and the matching `SandboxBuilder` setters, which the backends now read instead of sniffing the runner's argv. Not split: deferred to the #agent-tools sweep node (developer) |

## What the tool found

The awk count to the first `#[cfg(test)]`, the one `/pr-wrap` step 3.5 uses. Complexity, nesting and
CRAP were not measured (no `analyze coverage` run: the disk on the measuring host was too tight for an
instrumented build).

## Why it matters here

The file was over budget before #670 and is a little further over now. Every PR that adds a few lines
here looks fine in review, which is how a file gets this size.

## What would close it

The policy and env spec types (`PolicySpec`, `EnvSpec`, `SecretSpec`, `SecretSource`) are a data-only seam that would take the file under budget on its own.

## Verified by hand

2026-10-22 — Confirmed both counts with the gate's awk, and read #670's diff of the file. Not
decomposed in #670: the orchestrator scoped that PR's decomposition to files it pushed past 500.
