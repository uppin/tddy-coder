# 2026-12-27 — The first reply on a new LiveKit connection takes about 2.9 s

**Category:** Future enhancement
**Source:** the fix for the flaky `realtime_bidi_delivers_before_the_stream_closes`
(`docs/dev/changesets/2026-12-27-livekit-echo-tests-connect-first.md`)

LiveKit's Rust SDK connects a participant's publisher side at its first packet (`ensure_publisher_connected` in
`livekit` 0.12.2, `rtc_engine/rtc_session.rs`). A `LiveKitParticipant` that serves RPC sends nothing until it
answers, so its first reply waits for that connection.

**Measured** on one developer host, with a local LiveKit server and an echo service: 2.85 s median and 2.91 s at most
in 571 runs, the same with 4 and with 40 copies at once; 3 ms once both sides had sent. Not measured: which step of
the connection takes the time, and what a browser client sees.

**To decide:** connect the publisher when the participant joins (an empty packet, or an SDK option if one exists), so
the first caller does not wait. Find out first where the time goes: it barely changes with load, which suggests a
fixed delay rather than work.
