# 2026-12-23 — The users.yaml watch no longer re-triggers itself on its own reads

**Type:** Fix

On `radxa-cm5-io` the supervisor burned one core from startup: its `notify-rs inoti` thread sat at
~100% CPU, almost all of it kernel time, while `/etc/tddy` never changed. `users_watch.rs` watches
the `users.yaml` directory and re-reads the file for **every** event that touches it. `notify` 7's
inotify mask includes `OPEN`, and re-reading the file opens it — so each check produced the event
that triggered the next check, a self-sustaining loop on the watcher's thread. A valid unchanged
file made the loop silent (no report, no log); an invalid one additionally repeated its refusal
forever.

- The watch callback now ignores `notify::EventKind::Access` events. An edit still arrives as a
  create/modify/rename/remove event and is re-read exactly as before; merely opening the file —
  by this supervisor's own check or by anything else — is not an edit.
- Regression test `an_invalid_edit_is_refused_once_not_in_a_self_retriggering_loop`: one invalid
  save is refused, then the watch must go quiet. It never went quiet before this fix (red), and
  the two pre-existing watch tests (valid save reported, invalid save refused keeping the running
  mapping) still pass (green).

Scoped on the incident host: `./test -p tddy-supervisor` — 272 lib tests plus every integration
suite passed, 0 failed; `cargo clippy -p tddy-supervisor --all-targets -- -D warnings` and
`cargo fmt --check -p tddy-supervisor` clean. Whole-workspace health is CI's call.
