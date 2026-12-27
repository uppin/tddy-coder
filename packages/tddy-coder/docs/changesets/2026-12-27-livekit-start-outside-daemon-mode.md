# 2026-12-27 — `tddy-coder` starts with LiveKit flags in a terminal and with `--stdio`
**Type:** Bug Fix

`run_full_workflow_tui` spawned the ACP transcript writer on the main thread, before the thread that owns the LiveKit
runtime was started, so the program panicked with `there is no reactor running`. The writer now runs in that runtime. It
goes on when the participant ends, as the session does. `packages/tddy-coder-cli/tests/livekit_start_acceptance.rs` pins it.
