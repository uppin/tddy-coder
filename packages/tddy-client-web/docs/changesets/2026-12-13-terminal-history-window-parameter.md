# 2026-12-13 — Terminal history window parameter

**Type:** Feature

The generated `terminal_session_pb` carries `window_lines` on `GetTerminalHistoryRequest`.
`TerminalHistoryForwardLoader` takes a `windowLines` parameter and passes it on every forward
fetch; `FetchHistoryChunk` and `TerminalHistoryFetcher` carry it too, so the window a page
requests survives the feed seam (`TerminalFeed.history`) instead of being dropped between the
loader and the transport's fetcher. `0` — the default — asks for the whole retained capture,
which is today's behaviour.
