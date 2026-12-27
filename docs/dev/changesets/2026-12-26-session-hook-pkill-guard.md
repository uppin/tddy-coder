# 2026-12-26 — Session hooks refuse pattern kills that reach other sessions

**Type:** Bug Fix

[#1429](https://github.com/uppin/tddy-coder/pull/1429).

On 2026-12-26 an agent session in another repository ran `pkill -f 'du -sk' -u <user>`. BSD `pkill`
(macOS) stops reading options at the first operand, so `-u` and `<user>` became two more `-f`
patterns: SIGTERM went to every process whose command line held the user's name — every local agent
session, the coder ssh streams and Tddy Desktop's spawn worker, after which no project could be
created until the app restarted. It was the second pattern-kill incident on the host (a
`pkill -f "Cypress"` on 2026-11-22 killed another worker's session).

Every Claude session the daemon launches now carries the guard in its catch-all `PreToolUse` hook,
whatever repository it works in ([tools entry](../../../packages/tddy-tools/docs/changesets/2026-12-26-session-hook-pkill-guard.md)):

- `refusal_for(command)` (`session_hook::process_kill_guard`) splits the Bash command into simple
  commands (quotes, escapes, `;` `&&` `||` `|` `&`, `$(…)`, backticks, redirections, comments),
  finds a `pkill` / `pgrep` run directly or through a wrapper (`sudo`, `timeout`, `env`, `nice`,
  `xargs`, …) and refuses `pkill -f` / `--full` anywhere in the options (`-lf`, `-9 -f`) and an
  option written after the pattern of a `pkill` or a `pgrep` — BSD reads it as another pattern.
- Exact kills (`pkill -x name`), signals (`-9`, `-TERM`), `--` and redirections stay allowed, as
  does `pgrep -f` with its options before the pattern: listing exactly what a kill would reach is
  the recommended way to choose pids. Text that only mentions pkill (`echo`, `git commit -m`) passes.
- The denial is Claude's `permissionDecision: "deny"` with a reason that explains the BSD parsing
  and the safe alternatives (keep `$!` and kill that pid, or list with `pgrep -lf` and kill the
  exact pids), printed before any daemon report, so a slow or unreachable daemon never lets the
  call through.

Decisions:

- **In the daemon-installed session hook, not a repo `.claude/settings.json` hook** — the incident
  came from a session in another repository; a hook in this repo's settings would have protected
  only sessions working on tddy-coder.
- **Claude protocol only** — Antigravity has its own guard and decision shape; Muse takes the same
  hook commands and ignores a deny it does not read; sessions on a coder target run a POSIX hook
  with no `tddy-tools` and are not covered.
- **`pgrep -f x | xargs kill` not refused** — the guard targets the two forms that caused incidents.
- **A hand-written splitter, no new dependency** (no `shlex`): the guard needs simple-command
  boundaries and quote removal, not a full shell grammar.

Tests: `process_kill_guard.rs` unit tests over the incident command, every `-f` placement and
wrapper, options after the pattern for both programs, the allowed forms and the Claude deny shape;
`tests/session_hook_process_kill_guard.rs` for the decision through
`pre_tool_use_guard_decision` and that only the catch-all Claude `PreToolUse` hook decides.

Product changelog:
[docs/ft/daemon/changelog/2026-12-26-session-hook-pkill-guard.md](../../ft/daemon/changelog/2026-12-26-session-hook-pkill-guard.md).
