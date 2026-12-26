# 2026-12-26 — Bazel runs the tests that were left out

**Type:** Architecture

Every suite of the crate runs under Bazel. `run_in_conversation_acceptance` is in
`whole/wiring-tests`, a tests-only part, so the crate carries no dependency on `tddy-tool-engine` or `tddy-task`.
