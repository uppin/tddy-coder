# 2026-12-21 — The start ledger records an attached launch call

**Type:** Feature

PR [#1272](https://github.com/uppin/tddy-coder/pull/1272) (`#start-tab` 2/8).

`start_ledger/remote_calls.rs`: `RemoteCallOutcome` gains `Attached` (serde `"attached"`) and
`remote_call_record` folds `StartRemoteCall.Outcome.OUTCOME_ATTACHED` to it, with no exit code.
A settled launch call leaves `in_flight_remote_calls` and joins `remote_calls` like any ended call.

Cross-package record: [2026-12-21-start-tab-launch-call.md](../../../../docs/dev/changesets/2026-12-21-start-tab-launch-call.md).
