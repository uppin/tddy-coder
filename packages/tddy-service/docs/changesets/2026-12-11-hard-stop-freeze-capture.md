# 2026-12-11 — Capture path and the captured-agent source

**Type:** Feature
**PR:** [#1192](https://github.com/uppin/tddy-coder/pull/1192) (`#hard-stop` 2/5)

`SignalSessionResponse.capture_path = 5` carries the capture directory; the proto
`activity.proto` gains the `AGENT_CAPTURED` session-notification source.
