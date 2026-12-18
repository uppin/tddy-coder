# 2026-12-18 — Wire dead-owner session pointer sweep into daemon startup

**Type:** Bug Fix

`#session-isolation` 2/5 ([#1244](https://github.com/uppin/tddy-coder/pull/1244)).

- `runtime/last_run_sweep.rs`: wired `tddy_agent_launch::session_pointer_sweep::sweep_stale_session_pointers(tddy_data_dir)` into `sweep_what_the_last_run_left`, logging the removed count at `info` and each non-fatal warning at `warn` before the session host serves or resumes agents.
- `tests/test_placement.rs`: registered `startup_session_pointer_sweep` in `BELONGS_HERE`.
- Docs: [daemon-endpoint.md](../daemon-endpoint.md). Tests: `tests/startup_session_pointer_sweep.rs`.

See the [cross-package entry](../../../../docs/dev/changesets/2026-12-18-sweep-dead-pointers.md).
