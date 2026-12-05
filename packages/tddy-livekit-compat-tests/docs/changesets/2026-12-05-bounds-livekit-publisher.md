# 2026-12-05 — A dropped participant leaves its room; failed joins leave no signalling behind

**Type:** Fix · PR [#1142](https://github.com/uppin/tddy-coder/pull/1142) (`#bounds` 10/13, stack `limits`)

New suite `tests/failed_join_signalling.rs` against a real LiveKit server. `dropping_a_participant_takes_it_out_of_the_room`
connects a participant, drops it, and asserts the server stops listing it well before its own
departure timeout — the behavioural half of `tddy-livekit`'s room-close fix. The other two are
regression guards recorded by the #bounds dig: joins that fail at ICE (relay-only transport with
no TURN server) and joins cancelled while waiting for ICE leave no signalling connection open
(counted with `lsof` against the testkit port, with a connected-participant sanity check that the
probe can see a live connection).

Validation: the full scoped compat run (`./test -p tddy-livekit -p tddy-livekit-compat-tests`
against the testkit server) passed 34 suites, 133 passed, 0 failed on 2026-12-05; this suite
passed 3/3 in 64.72 s with no `wait_pc_connection` flake.

Package account: [tddy-livekit](../../../tddy-livekit/docs/changesets/2026-12-05-bounds-livekit-publisher.md).
