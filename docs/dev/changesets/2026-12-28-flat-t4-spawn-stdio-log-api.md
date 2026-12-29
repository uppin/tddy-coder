# 2026-12-28 — Sandbox-runner and supervisor open channels through the stdio framing port

**Type:** Refactor

PR #1571 (`#flat-t4` 12) cuts the allowlist rows `P478` (`tddy-index-daemon` →
`tddy-stdio`), `P508` (`tddy-sandbox-runner` → `tddy-stdio`) and `P553`
(`tddy-supervisor` → `tddy-stdio`). No wire or file format changes.

- `tddy-sandbox-runner` and `tddy-supervisor` each gain an install slot
  (`src/stdio_framing.rs`, copied from `tddy-daemon-sandbox`'s) and open their
  channels through the `StdioFraming` port in `tddy-stdio-contract` instead of
  building `tddy_stdio::StdioEndpoint`. Programs install
  `tddy_stdio::framing()`; tests install `tddy_stdio_testing::framing()`.
- Supervisor: `SupervisorClient::connect` looks the framing up only after the
  socket answers, so a missing socket still fails `Unavailable` naming its
  path; `serve` takes the framing as a parameter and `run_on` refuses to
  start without one. Installed by `tddy-supervisor-whole`, by
  `tddy-daemon`'s `runtime/build_context.rs` (which covers the daemon and
  the desktop, both via `runtime::build`), and by the supervisor's tests
  and `tddy-spawn`'s through-a-supervisor test.
- Sandbox-runner: the tool IPC server and `--stdio` open through the
  framing (`UnixSocket` and `Pipe` respectively, as before); installed by
  `tddy-sandbox-runner-whole` and by each in-process test run before it
  calls.
- `tddy-index-daemon` drops a dependency it did not use: only its `whole`
  binary names `tddy_stdio`, and the binary keeps its own dependency.
- Restored: `P65`, `P193`, `P359` (spawn callers — follow-ups SPN1/SPN2),
  `P345` (spawn>supervisor — follow-up SC1), `P590` (presenter>log — folds
  into C5). See Decisions in the PR body.

Durable reference:
[`tddy-sandbox-runner architecture`](../../packages/tddy-sandbox-runner/docs/architecture.md),
[`tddy-supervisor architecture`](../../packages/tddy-supervisor/docs/architecture.md),
[`tddy-daemon-sandbox architecture`](../../packages/tddy-daemon-sandbox/docs/architecture.md),
[`tddy-daemon architecture`](../../packages/tddy-daemon/docs/architecture.md),
[`tddy-index-daemon architecture`](../../packages/tddy-index-daemon/docs/architecture.md),
[`StdioEndpoint`](../../packages/tddy-stdio/docs/stdio-endpoint.md).

## Decisions

- **Wrap (this entry):** the WIP changeset
  `docs/dev/1-WIP/2026-12-28-flat-t4-spawn-stdio-log-api.md` is deleted at
  wrap; its lasting content (the two new install slots, who installs them,
  the supervisor's lookup ordering, and index-daemon's dropped dependency)
  now lives in the package architecture pages linked above, and this file
  is the history entry. Docs only — no code changes in the wrap commit.
- **Install slot, not a parameter:** these channels are opened from free
  functions and from `SupervisorClient::connect`, which `tddy-spawn` calls
  in seven places, so a parameter would have to be threaded through all of
  them. The slot matches what `tddy-daemon-sandbox` and
  `tddy-session-tool-client` already do. A missing install fails loudly.
- The `LOCKED_ROWS` lines are deleted along with the row files, as #1540
  and #1544 did.
- **P65, P193, P359 restored.** For each spawn caller the cut is a project
  of its own. Proposed follow-ups: SPN1, an as-user process port
  (`tddy-spawn/api`); SPN2, a session-spawn port.
- **P345 restored.** `tddy-spawn` holds a live `SupervisorClient`, decodes
  its proto stream types and passes fds. Proposed follow-up: SC1, a
  supervisor-client port (P345, P311, and the supervised-PTY part of P65).
- **P590 restored.** The presenter drives the global logger, and the one
  production place that builds a presenter is in `tddy-coder`, itself a
  deep module. Proposed: fold it into C5, or HC1.
