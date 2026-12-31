# 2026-12-30 — Metrics history and process capture behind apis

**Type:** Refactor

PR #1615 (`#flat-t4` 40) cuts the allowlist rows `P140` (`tddy-daemon-rpc` to `tddy-metrics-store`),
`P296` and `P529` (`tddy-session-lifecycle` to `tddy-metrics-store` and `tddy-metrics`), `P582`, `P594`
and `T71` (`tddy-agent-launch`, `tddy-session-lifecycle` and `tddy-daemon-rpc` to `tddy-process-capture`).

- `packages/tddy-metrics-store/api` holds the series and query values, `StoreError`, `SessionProcessRoots`
  and the `MetricHistory` port; `MetricsStore` implements it.
- `packages/tddy-process-capture/api` holds the capture request, report and trigger values and the
  `AgentCapturer` port. `OsCapturer` is in `tddy-process-capture`.
- `DaemonSessionHost` takes the capturer (`with_agent_capturer`); `tddy-daemon` gives it the OS's own, and
  passes the process reader to the freeze watchdog. A host given no capturer refuses every capture with an
  error naming that builder, and the kill follows.
- The suites that read what a real capture or store leaves on disk are in
  `tddy-daemon-rpc/whole/wiring-tests` and the new `tddy-session-lifecycle/whole/wiring-tests`.

## Decisions

- The process reader is an argument of the watchdog, not a port of the host: forgetting it is a compile
  error, while a failed walk would read as zero CPU time.
- The host holds the capturer, unwired as a refusal, rather than taking it as a constructor parameter
  (149 calls in 140 files).
- `MetricHistory` has the two reads only; the sampler, inside the store's crate, is the one writer.

Durable reference: [`flat-dependencies.md`](../guides/flat-dependencies.md).
