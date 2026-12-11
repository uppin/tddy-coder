# 2026-12-11 — A quiet-too-long session mid-turn is flagged once per episode

**Type:** Feature
**PR:** [#1197](https://github.com/uppin/tddy-coder/pull/1197) (`#hard-stop` 4/5)

`session_activity::freeze_watchdog` (new): `FreezeWatchdog::observe` takes one
`Observation { phase, last_report_at, pty_end_offset, tree_cpu_seconds, at }`
per session and returns a `FreezeVerdict { session_id, quiet_for }` exactly once
per quiet episode. Any later change of phase, report time or PTY offset, or a CPU
change past 0.05 s, resets `quiet_since` and clears `flagged`; a session that was
never active, is waiting, or goes quiet for less than `quiet` is never flagged.
The 0.05 s epsilon sits 100× above the ~1 ms accounting noise a blocked agent
accrues between ticks and 10× below the 0.5 s growth the unit tests pin as
activity. `forget` drops a session. Seven unit tests pin the machine with
explicit instants — no clock, no sleeps.
