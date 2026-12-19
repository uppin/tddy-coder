# 2026-12-19 — A start's key prompt is a bounded, cancellable start step (n125, PR #1255)

- `start_key_unlock`: `StartKeyAsker` (step `STEP_KEY_UNLOCK` with detail, `info` log,
  `PromptWait::Within` up to `KEY_PROMPT_MARGIN` (30 s) before the deadline, cancel race) and
  `StartBounds { cancel, expires_at }`, threaded `start_here` → `start_here_body` →
  `start_cli_harness`.
- `settle_the_start_connection_key` / `settle_the_start_git_key` replace the inline settles in
  `start_cli_harness` (453 → 411 production lines in `cli_branch_starts.rs`).
- A start's prompt context carries `orchestrator_session_id` as its session.
- `StartDeadline`'s relay keeps the running step's detail; the expiry message appends it.

Cross-package: [docs/dev/changesets/2026-12-19-target-key-unlock-in-start.md](../../../../docs/dev/changesets/2026-12-19-target-key-unlock-in-start.md)
