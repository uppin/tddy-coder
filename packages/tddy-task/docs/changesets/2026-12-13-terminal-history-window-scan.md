# 2026-12-13 — Terminal capture line-window scan

**Type:** Feature

`TerminalCapture::window_start_offset(max_lines)` answers the absolute byte offset at which the
last `max_lines` retained lines begin, so a paged history fill transfers only the window a
client's page scrollback keeps. A line starts after a newline the stream parser saw between escape
sequences — a newline inside a sequence's payload is that payload's byte, not a line break — so
the answer never lands inside an escape sequence. A ring holding fewer than `max_lines` lines, or
`max_lines = 0`, gives `start_offset()`. The scan is one bounded pass in
`terminal_capture/paging.rs` (`window_start_offset`), shared with
`CaptureRecording::window_start_offset`, so a recording answers the same window its live capture
would have.
