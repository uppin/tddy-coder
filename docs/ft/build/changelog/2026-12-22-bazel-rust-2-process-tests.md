# 2026-12-22 — Bazel runs the tests that spawn child processes

Fifteen integration tests that were left out of Bazel because they spawn a child process run there: `tddy-task`, `tddy-metrics`,
`tddy-metrics-store`, `tddy-process-capture` (four), `tddy-remote-shell` (three), `tddy-agent-backend` (two) and `tddy-sandbox-cgroups`
(three, Linux-only, so compile-only on macOS). Fourteen ran unchanged. One, which runs a shell stub it writes under a short deadline, flaked
on macOS's slow first exec of a new file; every test now writes its stub through one shared writer that runs it once, untimed, before any timed call (it fixed `headless_driver_acceptance` and `headless_renderer_port` too, which failed under host load on `master`). See [bazel.md](../bazel.md).
