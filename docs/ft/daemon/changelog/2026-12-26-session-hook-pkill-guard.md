# 2026-12-26 — Claude sessions refuse to kill processes by pattern

Every Claude session the daemon launches now denies, in its `PreToolUse` hook, a Bash command that
would kill processes by pattern across the shared OS user: `pkill -f` / `--full` in any option
position, or an option written after the pattern of a `pkill` / `pgrep` — BSD parses that as another
pattern, and on 2026-12-26 `pkill -f 'du -sk' -u <user>` SIGTERMed every agent on the host. Exact
kills (`pkill -x`) and `pgrep -f` with its options before the pattern stay allowed
([#1429](https://github.com/uppin/tddy-coder/pull/1429)).

- Updated [The reporting hook refuses pattern kills](../claude-cli-session.md#the-reporting-hook-refuses-pattern-kills).
