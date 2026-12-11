# 2026-12-11 — The daemon's children stop after the session host

**Type:** Feature
**PR:** [#1199](https://github.com/uppin/tddy-coder/pull/1199) (`#hard-stop` 5/5)

`DaemonChildren::shut_down_after_host`: stops what the session host does not own (the index
daemon), after the host's side is done. The desktop quit calls it once the shutdown terminations
have all ended, before it exits.
