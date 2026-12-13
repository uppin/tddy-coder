# 2026-12-13 — Page the history forward-fill to the scrollback budget

**Type:** Feature

The web terminal's "Load earlier output" fill transferred the whole retained capture from offset
`0` even though the history page keeps only its last 50,000 lines. The daemon now answers where
that window begins, and the fill asks only for it.

- `tddy-task`: `TerminalCapture::window_start_offset(max_lines)` — the absolute byte offset at
  which the last `max_lines` retained lines begin, escape-boundary safe (a newline inside a
  sequence's payload is payload, not a line break). One bounded pass over the ring, in
  `terminal_capture/paging.rs` beside `forward_chunk`, shared with the on-disk
  `CaptureRecording::window_start_offset`, so a stopped terminal's recorded history answers the
  same window its live capture did.
- `tddy-terminal-rpc`: `GetTerminalHistoryRequest.window_lines` — when non-zero, the effective
  `from_offset` is clamped up to the window start, on both the live path (`bridge.rs`) and the
  recorded path (`service/recorded_history.rs`). Zero — and an unset field — answers exactly as
  before.
- `tddy-client-web`: regenerated `terminal_session_pb`, the loader's `windowLines` parameter, and
  `TerminalHistoryFetcher` carrying the window, so the window survives the feed seam.
- `tddy-terminal-web`: the fill constructs its loader with `PAGE_SCROLLBACK` (50,000) lines.
- `tddy-livekit-web` / `tddy-session-web`: the room feed and the gRPC pane's feed lambda type-check
  against the window-carrying fetcher seam.

Backlog items closed (entries narrowed, not deleted — their PageList remainder stays open):
the **Paged forward-fill** item of
`2026-07-28-terminal-native-scrolling-model.md` and of
`2026-07-28-terminal-lazy-scroll-up-livekit-transport-unified-surface.md`.

Code-issue re-measurement at wrap (tddy-task, tddy-terminal-rpc):
`oversized-file-terminal-capture.md` 697 → 705 production lines (+8: the method beside
`replay_from`; the scan itself lives in `paging.rs`), regressed, unclaimed;
`complexity-terminal-capture-feed.md` unchanged (`feed` untouched);
`oversized-file-bridge.md` 829 → 839 (+10: the window clamp branch), regressed, unclaimed.
