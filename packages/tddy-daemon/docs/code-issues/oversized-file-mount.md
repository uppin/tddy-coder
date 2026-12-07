# oversized-file: `packages/tddy-daemon/src/runtime/mount.rs`

**Location:** `packages/tddy-daemon/src/runtime/mount.rs`
**Category:** oversized-file
**Detected:** 2026-12-06 by `/pr-wrap` step 3.5 file-length gate on #1128
**Metrics:** 514 production lines (519 on `origin/master` before #1177's rebase) — counted to the first `#[cfg(test)]`, whole PR range `origin/master...HEAD`
**Thresholds breached:** length 505 > 500
**Restructure:** required — split the per-family mount stages (`mount_local_socket`, `mount_session_entries`, `mount_family_entries`, `mount_host_entries`, `mount_model_entries`, `mount_remote_entries`, `mount_action_entries`, `mount_vm_entry`) into sibling modules under `runtime/mount/`, `/code-restructuring` territory
**Status:** Open — split deferred with the operator's consent during #1128's run (the operator's brief: "NO code restructuring or file splits: where a size or code-issues gate asks for one, write a deferral record instead"), recorded in `docs/dev/todo/2026-12-06-host-tools-deferred-oversized-file-splits.md`. The 16 lines this PR added are the host-tools attach block beside the task-tools attach (`#host-roster` 9/10).

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-06, #1128 gate | 489 → 505 | pushed past the 500 budget by the host-tools attach block; split deferred with the operator's consent |
| 2026-12-06, #1145 gate | 513 → 515 (+2) | #1145 (`#bounds` 13/13): the `PeerDiscoveryHandles` fill gains its metrics/open-rooms fields. The split stays deferred to the #bounds sweep node (operator 2026-12-05) |
| 2026-12-06, #1160 gate | 515 → 519 (+4) | #1160 (`#app-debug` n1): the app-debug build/mount call sites beside the other families. The split stays deferred (operator 2026-12-06, same standing instruction), recorded in `docs/dev/todo/2026-12-06-app-debug-deferred-oversized-file-splits.md` |
| 2026-12-07, #1177 rebase gate | 519 → 514 (−5) | #1177 (optional `github:`), re-based over #1160: the `let … else` early return goes — the session identity is unconditional, so `mount_session_services` clones its three inputs instead of taking Options. Improved, still over; the split stays deferred to the #bounds sweep node (operator: no restructuring in this PR) |
