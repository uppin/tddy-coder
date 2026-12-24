# 2026-12-24 — Three load-sensitive flaky tests: the relay stall, `users_watch`, the CLI-harness report

**Type:** Fix
**Packages:** `tddy-supervisor`, `tddy-terminal-rpc`, `tddy-session-lifecycle` (tests)
**Found by:** #1321's CI (run 51387527090): `users_watch` failed twice then passed (job 158780356710), a relay test stalled for 48 minutes in the same job, and the muse argv test failed once (job 158780356462).

## The relay stall (`tddy-supervisor` `relay.rs`)

The hangup watcher is a `spawn_blocking` poll loop on the stream's descriptor. Under load it could start only after the runtime had dropped the relay tasks and closed the socket; `poll` on a closed descriptor reports `POLLNVAL`, which never ended the loop, and a runtime's drop waits for every blocking task — a stall, and in production a spinning thread polling a descriptor number another socket may have reused.
- The watcher polls a duplicate of the descriptor, owned by the watcher.
- The stdout task's done flag is raised by a drop guard, so its cancellation raises it too.
- `POLLNVAL` ends the loop.
- Test `a_runtime_that_ends_before_the_hangup_watcher_starts_does_not_wait_for_it` (a one-thread blocking pool, the runtime dropped before the watcher runs): red before, green after. Under 24 CPU hogs, 8 of 40 runs hung before; 60 of 60 passed after.

## `users_watch` (`tddy-supervisor`)

A save that truncates then writes left a blank file, which parses as an empty mapping; the watcher applied it — every user's listener dropped and the daemon restarted until the real write arrived (CI: `got Changed(UsersFile { rows: [] })`, 2 of 80 runs under load). A blank file is now a save in progress: the running mapping stays, nothing is reported, a warning is logged; `[]` still maps no users. **Behaviour change**, written into [tddy-supervisor § The user mapping](ft/supervisor/tddy-supervisor.md#the-user-mapping-usersyaml). The tests save through a sibling file and a rename, as an editor does; a blank file, `[]` and an in-place truncating save each have a test. After: 100 of 100 on each of the six tests under load.

## The CLI-harness report (`tddy-terminal-rpc` `bridge.rs`)

A `FROM_OFFSET` open read the replay and subscribed to live output afterwards, so output written in between was in neither — a hole in a reconnecting client's terminal, and the report of a stub harness losing lines (`cwd`, `env:HOME`) on a loaded host. The tip and the subscription are now taken under the capture lock every producer holds while it appends and broadcasts, and the catch-up is bounded at that tip. Test `from_offset_sequence_point`: 13 of 20 runs failed under load before, 30 of 30 pass after. The CLI-harness tests read a report through `FROM_OFFSET` 0, since `TAIL` resizes and drains by design.

## Left open

- macOS: `half_closing_stdin…` fails every run under cargo ([todo](todo/2026-12-24-supervisor-relay-half-close-reports-gone-on-macos.md)).
- A multi-write `users.yaml` save ([todo](todo/2026-12-24-users-yaml-multi-write-save-can-apply-a-prefix.md)).

## Checks

Scoped: `tddy-supervisor` lib tests (all but the macOS half-close), `tddy-terminal-rpc`, `harness_clis_from_spec_acceptance` (10 of 10; the muse test 40 of 40 under 24 CPU hogs). CI is the whole-workspace proof.
