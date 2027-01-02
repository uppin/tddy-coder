# 2027-01-02 — A usage limit is detected for Claude Code only, and a target's reset time is read on the daemon's clock

**Category:** Deferred from `#queue-truth` 8/12
**Source:** `usage-limit` changeset (PR #1704)

Claude Code's `StopFailure` hook event is the one source of a usage-limit stop (`tddy_session_activity_rules::usage_limit`).
Two gaps remain:

- **Other agents.** Codex, Cursor and Muse Code have no such event the installers wire, so a session of theirs
  stopped by a limit still ends as `Done` and nothing marks its item. Each needs its own source and a decision
  on it: no fallback between sources (`AGENTS.md`), and no text-matching of a UI string.
- **A target's zone.** The agent prints its reset time (`resets 15:00`) on its own clock. `usage_limit.resets_at`
  is worked out on the daemon's clock, which is the agent's for a session on the daemon's host and may not be for a
  session on a target. A time with a zone in parentheses records no instant, because resolving it needs a zone database.

**Why deferred:** a fix for either needs a source that does not exist in this stack (an agent event, or a zone the hook
reports with the time).

**What would close it:** a per-agent source for the three agents, and the hook reporting the host's UTC offset beside
the event so the daemon need not assume one.
