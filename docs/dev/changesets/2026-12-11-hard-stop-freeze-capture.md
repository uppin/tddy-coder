# 2026-12-11 — A frozen agent is captured before it is killed

**Type:** Feature
**PR:** [#1192](https://github.com/uppin/tddy-coder/pull/1192) (`#hard-stop` 2/5)
**Scope:** `tddy-process-capture` (new leaf crate), `tddy-agent-launch`,
`tddy-daemon-kernel`, `tddy-daemon-rpc`, `tddy-service`, `tddy-session-lifecycle`
(plus `captured: None` literals in `tddy-session-activity`, `tddy-host-roster`,
`tddy-telegram-control`, `tddy-tool-engine`, `tddy-desktop` tests, and generated
`activity_pb`/`session_pb` in `tddy-client-web` / `tddy-rust-typescript-tests`)

When a termination task's grace runs out while the agent is still the same process,
the task captures it before the SIGKILL: root deep, tree shallow, per-tool timeouts,
one total budget (`session_stop.capture_budget_secs`, default 10). The capture goes to
`<session dir>/artifacts/freeze-captures/<UTC>-stop-grace-expired/` with a
`summary.json`; the task log names the directory and each tool's outcome, the daemon
logs it at warn, the stop answers `capture_path`, and an AttentionRequired
`AGENT_CAPTURED` notification carries a structured `CaptureNotice`. A failed or timed
out tool is recorded, never delays the kill; a cancel abandons the capture and kills
at once. `stop_answer_deadline()` is now grace + capture budget + slack. The grace,
which stops escalate, and cancel semantics are unchanged from #1189.

Resolved backlog: none (nothing marked ✅ RESOLVED HERE — the web-viewer todo
`docs/dev/todo/2026-12-09-freeze-captures-are-not-viewable-on-the-web.md` is this PR's
planned follow-up and stays; the macOS-capture prereq record stays ⚠ DURING).
Added for later: `docs/dev/todo/2026-12-11-hard-stop-n2-oversized-files-deferred-to-post-stack.md`
(post-stack splits: `terminate_task.rs` 387 → 592, `session_notifications.rs`
499 → 504, `svc_signal_delete_session.rs` 680 → 740, `activity.rs` 609 → 610;
generated `*_pb.ts` excluded).

Validation (2026-12-11, scoped, this tree): `cargo fmt` clean; `cargo clippy`
(`--all-targets -- -D warnings`, 8 crates) shows only the pre-existing master failure
in untouched `tddy-session-activity/src/session_deletion.rs`, zero errors in this PR's
files; `tddy-process-capture` all pass incl. the macOS `sample`/`footprint`/`vmmap`
run; `tddy-agent-launch`, `tddy-daemon-kernel` package runs green;
`terminate_session_acceptance` 12/12; `agent_capture_notification` 1/1. Remaining
suites (`tddy-session-activity`, `tddy-telegram-control`, `tddy-tool-engine`, full
`tddy-session-lifecycle`) per the recorded green run on this exact code tree
(changeset Validation Results, same tree — the wrap commit touches docs only).

Shipped state: [Session stops run as tasks](../../ft/daemon/background-tasks.md#session-stops-run-as-tasks),
[`session_stop`](../../packages/tddy-daemon-kernel/docs/daemon-kernel.md#session_stop--how-long-a-session-stop-waits-before-sigkill),
[session notifications](../../ft/daemon/session-notifications.md#what-is-notified).
