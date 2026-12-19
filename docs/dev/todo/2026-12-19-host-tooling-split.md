# TODO: Split `tddy-host-service/src/host_tooling.rs` (544 production lines)

**Status:** Open — deferred, needs operator consent to schedule.
**Detected:** 2026-12-19 by the `/pr-wrap` 3.5 file-length gate on PR #1250
(`#supervised-rpi5` 2/5).

`packages/tddy-host-service/src/host_tooling.rs` carries 544 production lines
(budget 500), measured to the first `#[cfg(test)]`. PR #1250 grew it 542 → 544
with the `subprocess::{exit_status_from_code, probe_output_from_user_run,
ProbeOutput}` re-export. The file was already over budget before that PR.

**Why deferred:** a split now cascades through the dependent `#supervised-rpi5`
nodes (`3/5`–`5/5`), which share the file. Schedule as a follow-up branch after
the stack lands.

**What would close it:** a deliberate split of the probe/runnable surface from
the eligibility/routing helpers. Recorded in
[oversized-file-host-tooling.md](../../packages/tddy-host-service/docs/code-issues/oversized-file-host-tooling.md).
