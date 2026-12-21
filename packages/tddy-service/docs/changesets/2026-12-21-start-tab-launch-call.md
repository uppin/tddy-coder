# 2026-12-21 — `OUTCOME_ATTACHED` for the agent launch call

**Type:** Feature

PR [#1272](https://github.com/uppin/tddy-coder/pull/1272) (`#start-tab` 2/8).

`proto/session.proto`: `StartRemoteCall.Outcome` gains `OUTCOME_ATTACHED = 4` — an interactive
call whose command started and keeps running, settled once the agent outlived its startup window.
The TypeScript bindings (`tddy-client-web`, `tddy-rust-typescript-tests`) are regenerated.

Cross-package record: [2026-12-21-start-tab-launch-call.md](../../../../docs/dev/changesets/2026-12-21-start-tab-launch-call.md).
