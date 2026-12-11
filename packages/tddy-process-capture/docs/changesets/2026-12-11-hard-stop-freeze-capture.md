# 2026-12-11 — Root-deep, tree-shallow capture with a budget

**Type:** Feature
**PR:** [#1192](https://github.com/uppin/tddy-coder/pull/1192) (`#hard-stop` 2/5)

New leaf crate (no new external dependency; only `tddy-metrics` for `ProcessTree::walk`):
`capture_process` (the platform's root and tree tool lists) and `capture_with` (the
bounded runner tests drive), `CaptureTrigger::StopGraceExpired`, `CaptureReport`
(also the `summary.json` content), `ToolStatus::{Ok, Failed, TimedOut,
SkippedOverBudget}`, `read_summary`. macOS writes `sample.txt`/`footprint.txt`/
`vmmap.txt`; Linux writes `proc.txt`; every tree writes `ps.txt`.
