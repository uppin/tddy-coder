# 2026-12-27 — Making a LiveKit participant absent does not lose to its own departure

**Type:** Bug Fix

**Problem.** A removal that arrives while its participant is leaving the room is answered twirp
`unavailable` ("no response from servers") — the server looked the participant up, then found nobody to
handle the removal. `ensure_participant_absent` accepted `not_found` as proof the participant already left,
but took that `unavailable` as a failure, so an aborted daemon whose participant was mid-departure
failed the "the daemon is gone" check.

**Fix.** `ensure_participant_absent` sends the removal once. `not_found` is still proof of absence.
On `unavailable` the room is re-listed every 200 ms until no participant of any state carries the
identity, for at most `PARTICIPANT_LEAVE_TIMEOUT` (10 s); a participant still listed at the
deadline fails, with an error naming the identity, the room and the removal's own answer. A listing
that fails is an error too, and every other removal error still fails at once.
`remove_participant` stays strict for callers that need the removal itself to have happened.

See the [cross-package entry](../../../../docs/dev/changesets/2026-12-27-livekit-removal-race.md).
