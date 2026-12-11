# 2026-12-11 — `CaptureTrigger::QuietTooLong` (`quiet-too-long`)

**Type:** Feature
**PR:** [#1197](https://github.com/uppin/tddy-coder/pull/1197) (`#hard-stop` 4/5)

`CaptureTrigger` gains `QuietTooLong`, labelled `quiet-too-long` for the capture
directory name: the trigger a freeze-watchdog capture carries, consumed by
#1197's `capture_agent` task and told apart from `stop-grace-expired` on
`CaptureNotice.trigger`. The capture itself is unchanged (#1192).
