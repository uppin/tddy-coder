# 2026-12-27 — A stub agent's report is read from the start of its terminal

**Problem.** `yaml_only_agent_acceptance` (`tddy-session-lifecycle`) failed now and then with "the stub finished its
report within 90s", on master too. The tests start a stub agent that prints a report ending in `STUB-END`, and the
helper waited for that line on a `TAIL` stream. By design a `TAIL` open replays the last output, resizes the terminal
and then discards what was printed meanwhile. When that included `STUB-END`, the helper waited until its limit.

**Fix.** `stub_report` in `agent_registry_support`, `claude_jail_support` and `cursor_cli_support` opens the stream
`FROM_OFFSET` 0, which replays everything retained and continues live without a gap. `harness_clis_support` has done
so since #1350. The first helper needed two opens to get a whole report and now needs one.

**Measured** with 40 copies of one of these tests at once: 17 of 3,269 runs failed before, 0 of 3,261 after.

Tests only. The `TAIL` mode itself is unchanged.
