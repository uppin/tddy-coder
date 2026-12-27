# Changeset: making a LiveKit participant absent does not lose to its own departure

**Date**: 2026-12-27
**Status**: ✅ Complete
**Type**: Bug Fix (tests)
**Complexity**: 1/5 — one helper in one test-only crate
**Snapshot mode:** full

## Affected packages

- `tddy-livekit-testkit`

## Summary

`fails_only_the_agents_of_a_daemon_that_goes_away` (tddy-daemon, `session_agent_remote_acceptance`)
failed once in CI (check run 161208708936): after it aborts a daemon, `ensure_participant_absent`
asked the server to remove the daemon's participant, and the server answered twirp `unavailable`,
"no response from servers".

The aborted participant leaves the room on its own. A removal that arrives after it left is answered
`not_found`, which the helper accepts. A removal that arrives while it leaves can pass the server's
lookup and then find nobody to handle it, and that is answered `unavailable`. The helper took that as
a failure.

## Scope

- [x] Failing tests against a stand-in for the room API (`participant_absence_tests`)
- [x] `ensure_participant_absent`: on `unavailable`, wait until the server no longer lists the
      participant, for at most `PARTICIPANT_LEAVE_TIMEOUT`. Still listed then: an error that names
      the participant and the removal's answer. `not_found` still means absent, and every other error
      still fails at once
- [x] The helper's doc comment and `packages/tddy-livekit-testkit/docs/livekit-testkit.md` say so

## Boundaries

- The removal is sent once, never again: the helper waits for the state it promises.
- `remove_participant` stays strict.
- The test in tddy-daemon does not change.

## Decisions

- **Ask the server who is in the room, rather than accept `unavailable`.** The same answer can come
  from a server that lost its participant's node; only the listing says the participant is gone.
- **`unavailable` only.** Any other error means the removal was refused, and waiting would hide it.
- **The deadline is judged on listings, not on the clock alone** (implementation-stage decision,
  2026-12-27). The room is listed every 200 ms while the deadline has not passed, and the failure
  is declared at the first listing made after it — so a wait can overshoot `PARTICIPANT_LEAVE_TIMEOUT`
  by at most one poll interval, but a participant that drops out on time is never declared gone-late
  from a listing that predates the deadline. Alternatives: an exact-deadline check (races the last
  poll) or a next-wakeup check (fails before the deadline has elapsed).
- **The failure names the removal's own answer verbatim** (implementation-stage decision,
  2026-12-27): the error text carries the identity, the room and the removal error's display, so a
  caller can see both what was waited for and why the wait started.
