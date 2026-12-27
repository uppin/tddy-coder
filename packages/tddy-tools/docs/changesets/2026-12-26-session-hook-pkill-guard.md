# 2026-12-26 — Session hooks refuse pattern kills that reach other sessions

**Type:** Bug Fix

[#1429](https://github.com/uppin/tddy-coder/pull/1429). See the
[cross-package entry](../../../../docs/dev/changesets/2026-12-26-session-hook-pkill-guard.md).

- `session_hook/process_kill_guard.rs` (new): `refusal_for(command)` finds the `pkill` / `pgrep` a
  simple command runs (directly, or through `sudo`, `timeout`, `env`, `nice`, `xargs`, …) and
  refuses `pkill -f` / `--full` anywhere in its options, and an option written after the pattern of
  a `pkill` or a `pgrep` (BSD parses it as another pattern). Exact kills, signals, `--`,
  redirections, `pgrep -f` with its options first, and text that only mentions pkill pass.
- `claude_denial(stdin)`: the refusal as Claude's `PreToolUse`
  `{"hookSpecificOutput":{...,"permissionDecision":"deny","permissionDecisionReason":…}}`.
- `session_hook::pre_tool_use_guard_decision`: only the catch-all Claude `PreToolUse` hook decides
  (not `--await-answer`, not Antigravity, not other events), and `try_run_session_hook` prints the
  denial before any daemon report.
