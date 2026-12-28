# 2026-12-27 — A gRPC client that connects late is sent the current state

**Type:** Fix

With `--grpc` in the full workflow, `TddyRemote` was served from the raw presenter handle, which carries live events
only: a client that connected after a question was asked never saw it, and the workflow waited for an answer.
`run_full_workflow_tui` now serves it with `TddyRemoteService::with_view_factory`, as over stdio, LiveKit and in
`--daemon`, so each opened stream is sent the current state first (operator decision, 2026-12-27). `run.rs` is three
lines shorter. See the [cross-package entry](../../../../docs/dev/changesets/2026-12-27-e2e-rig-of-tddy-coder.md).
