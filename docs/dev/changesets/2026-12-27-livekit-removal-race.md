# 2026-12-27 — Making a LiveKit participant absent does not lose to its own departure

**Type:** Bug Fix

**Problem.** `fails_only_the_agents_of_a_daemon_that_goes_away` (tddy-daemon,
`session_agent_remote_acceptance`) failed once in CI (check run 161208708936). After the test aborts
a daemon, `ensure_participant_absent` asked the server to remove the daemon's participant, and the
server answered twirp `unavailable`, "no response from servers". The aborted participant leaves the
room on its own: a removal that arrives after it left is answered `not_found`, which the helper
accepted, but a removal that arrives while it leaves can pass the server's lookup and then find
nobody to handle it — answered `unavailable`, which the helper took as a failure.

**Fix.** `ensure_participant_absent` (tddy-livekit-testkit) sends the removal once. `not_found` is
still proof of absence. On `unavailable` the room is re-listed every 200 ms until no participant of
any state carries the identity, for at most `PARTICIPANT_LEAVE_TIMEOUT` (10 s); a participant still
listed at the deadline fails, with an error naming the identity, the room and the removal's own
answer. A listing that fails is an error too, and every other removal error still fails at once.
`remove_participant` stays strict for callers that need the removal itself to have happened.

**Decisions.** Ask the server who is in the room rather than accept `unavailable`: the same answer
can come from a server that lost its participant's node, and only the listing says the participant
is gone. The deadline is judged on listings, not the clock alone: the wait can overshoot the
timeout by at most one poll interval, but a participant that drops out on time is never declared
gone-late from a listing that predates the deadline. `unavailable` only — any other error means the
removal was refused, and waiting would hide it.

PR: see the commit that added this file.
