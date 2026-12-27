# 2026-12-26 — fix(tools): session hooks refuse pattern kills that reach other sessions

**Type:** Bug fix (safety guard)
**Branch:** `fix/session-hook-pkill-guard` (base `master`)
**Packages:** `tddy-tools`
**Status:** ✅ Complete

## Why

On 2026-12-26 an agent session in another repository ran `pkill -f 'du -sk' -u <user>`. BSD
`pkill` (macOS) stops reading options at the first operand, so `-u` and `<user>` became two more
`-f` patterns. SIGTERM went to every process whose command line held the user's name: every local
agent session (exit 143), the coder ssh streams, and Tddy Desktop's spawn worker, after which no
project could be created until the app restarted. It was the second pattern-kill incident on this
host: on 2026-11-22 a `pkill -f "Cypress"` killed another worker's session.

## Change

- `packages/tddy-tools/src/session_hook/process_kill_guard.rs` (new): `refusal_for(command)` splits
  a Bash command into simple commands (quotes, escapes, `;` `&&` `||` `|` `&`, `$(…)`, backticks,
  redirections, comments), finds a `pkill` / `pgrep` run directly or through a wrapper (`sudo`,
  `timeout`, `env`, `nice`, `xargs`, …), and refuses:
  - **`pkill -f` / `--full`**, wherever the `f` sits in a cluster (`-lf`, `-9 -f`);
  - **an option after the pattern**, for `pkill` and `pgrep` (`pkill node -u me`, `pgrep x -f`).
  `pgrep -f` with its options first, exact kills (`pkill -x name`), signals (`-9`, `-TERM`) and
  `--` stay allowed. So does text that only mentions pkill (`echo`, `grep`, `git commit -m`).
- `claude_denial(stdin)` answers Claude Code's
  `{"hookSpecificOutput":{"hookEventName":"PreToolUse","permissionDecision":"deny","permissionDecisionReason":…}}`.
  The reason explains the BSD parsing and the safe alternatives: keep `$!`, or `pgrep -lf` and kill
  exact pids.
- `session_hook::pre_tool_use_guard_decision`: only the catch-all Claude `PreToolUse` hook decides
  (not `--await-answer`, not Antigravity, not other events). `try_run_session_hook` prints the
  denial before any daemon report, so a slow or unreachable daemon never lets the call through.

## Decisions

- **In the daemon-installed session hook, not a repo `.claude/settings.json` hook.** The incident
  came from a session working in another repository. Every Claude session the daemon launches
  carries `tddy-tools session-hook` on `PreToolUse`, whatever repository it is in. A hook in this
  repo's settings would have protected only sessions working on tddy-coder.
- **Claude protocol only.** Antigravity has its own decision shape (`--orchestrator-guard`). Muse
  takes the same hook commands, and a Claude-shaped deny it does not read is harmless. Sessions on a
  coder target run a POSIX hook with no tddy-tools, and are not covered.
- **`pgrep -f` stays allowed** when its options come first: listing exactly what a kill would reach
  is the recommended way to choose pids.
- **Wrapped programs only:** a pkill named after an unrelated program (`echo pkill -f`) is text, not
  a kill. `pgrep -f x | xargs kill` is not refused; the guard targets the two forms that caused
  incidents.
- **A hand-written splitter, no new dependency** (no `shlex`): the guard needs simple-command
  boundaries and quote removal, not a full shell grammar.

## Tests

- `process_kill_guard` unit tests: the incident command; every `-f` placement and wrapper; options
  after the pattern for both programs; allowed listing, exact kills, signals, `--` and redirections;
  text that only mentions pkill; the Claude deny shape.
- `tests/session_hook_process_kill_guard.rs`: the decision through `pre_tool_use_guard_decision`, and
  that only the catch-all Claude `PreToolUse` hook decides.

## Docs to update at wrap

`packages/tddy-tools/docs/`: the session-hook doc gets a § on the process-kill guard.

## Validation Results

### Change Validation (@validate-changes)

**Last Run**: 2026-12-27
**Status**: ✅ Passed

- Diff against `origin/master` carries only this PR's files (changeset, `session_hook.rs`, the new
  guard, its integration test); no leaks, no unplanned deletions. Ordinary branch, base `master`.
- Guard behaviour re-read against the settled contract: refuses `pkill -f` / `--full` anywhere in
  the options and an option after the pattern for `pkill` / `pgrep`; allows exact kills, `pgrep -f`
  with its options first, signals, `--`, redirections, and text that only mentions pkill. Matches
  the tests.
- Fixed in this stage: the example commands carried the incident's real user name after `-u`;
  replaced by `<user>` in code comments and tests.
- Dead code removed: `"time"` sat in both `SHELL_KEYWORDS` and `WRAPPERS`; the keyword branch always
  matched first, so the wrapper entry was unreachable. `basename` rewritten with `rsplit_once`.
- No behaviour change: the guard's parser and refusals are untouched.

