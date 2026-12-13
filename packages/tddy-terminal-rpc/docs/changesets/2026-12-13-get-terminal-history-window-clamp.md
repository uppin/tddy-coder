# 2026-12-13 — GetTerminalHistory window clamp

**Type:** Feature

`GetTerminalHistoryRequest.window_lines` — when non-zero, the effective `from_offset` is clamped
up to the byte offset where the last `window_lines` retained lines begin, on both the live path
(`bridge.rs`, clamping against `TerminalCapture::window_start_offset`) and the recorded path
(`service/recorded_history.rs`, against `CaptureRecording::window_start_offset`). Chunks report
the clamped `start_offset` and `at_oldest` as before; `window_lines = 0` — and an unset field —
answers byte-identically to the unwindowed fill. A stopped terminal's recorded history pages
through the same clamp, so its window matches the live terminal's.
