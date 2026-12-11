# 2026-12-11 — `shut_down_children` gains a `shut_down_the_rest` tail

**Type:** Feature
**PR:** [#1199](https://github.com/uppin/tddy-coder/pull/1199) (`#hard-stop` 5/5)

`DaemonSessionHost::shut_down_children` keeps its behaviour: it still begins the shutdown
terminations, waits for them all, then runs the rest. The rest is now also available separately
as `shut_down_the_rest`, so the desktop quit can run the terminations itself — reporting each
change of what remains — and finish the shutdown after. Covered by the existing
`shutdown_terminations` suite (5 pass).
