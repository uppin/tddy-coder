# 2026-12-27 — The LiveKit echo tests connect both sides before they time a reply

**Problem.** `realtime_bidi_delivers_before_the_stream_closes` (`tddy-livekit-compat-tests`, `rpc_scenarios`)
failed now and then on CI with "timeout waiting for first echo". LiveKit connects the side a participant sends on
only at its first packet, so the test's 3 s limit also covered the server's connection. Measured on a developer
host against one LiveKit server: the first echo took 2.85 s (median) and up to 2.91 s in 571 runs, with 4 and with
40 copies at once. In 1,129 earlier runs with a 60 s limit no echo was lost, and one of the 217 whose time was
recorded took 5.1 s.

**Fix.** Both tests that bound the first echo of a stream (`realtime_bidi_delivers_before_the_stream_closes` and
`bidi_stream_survives_delay_without_app_reconnect`) make one unary call first (`both_sides_have_sent`), so the bound
measures the stream. The limits are unchanged. The first echo then took 3 ms (median) and at most 200 ms in 408 runs.

**The test still fails for its reason**: with an echo server that answers only once the stream has ended, it times
out as before.

**Left open.** The first reply on a new connection really takes that long:
`docs/dev/todo/2026-12-27-first-livekit-reply-waits-for-the-publisher-connection.md`.
