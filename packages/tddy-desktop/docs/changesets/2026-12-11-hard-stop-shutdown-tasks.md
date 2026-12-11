# 2026-12-11 — The quit deadline covers the shutdown's termination phase

**Type:** Fix
**PR:** [#1194](https://github.com/uppin/tddy-coder/pull/1194) (`#hard-stop` 3/5)

`bounded_shutdown.rs`: `quit_deadline(stop)` replaces the fixed 10 s `QUIT_DEADLINE` —
the hosted daemon's stop grace plus its capture budget plus 10 s slack. `daemon_host`
reads the deadline from the hosted daemon's own stop config before the config moves
into the runtime.
