# 2026-12-05 — Explicit participant-absence helper for livekit 0.12

**Type:** Fix · PR [#1151](https://github.com/uppin/tddy-coder/pull/1151) (`#bounds` 2/14)

`LiveKitTestkit::ensure_participant_absent` removes a participant when present and accepts only
the LiveKit server's twirp `not_found` as proof that the participant already left; all other
errors still fail. `remove_participant` remains strict. Since livekit 0.12, an aborted
participant leaves promptly because its cancelled signalling closes, so the daemon-away
acceptance step uses the explicit absence helper rather than requiring a redundant removal.
