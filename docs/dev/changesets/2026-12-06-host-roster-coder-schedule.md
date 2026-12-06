# 2026-12-06 — A Coder host's scheduled shutdown can be set, extended and cancelled

The seventh node of the `#host-roster` streak ([#1126](https://github.com/uppin/tddy-coder/pull/1126)),
based on master after #1125 squash-merged (the branch was rebased onto `origin/master` and its
base repointed).

- **tddy-service** — `host.proto`: `SetHostShutdown`, `ExtendHostShutdown`, `CancelHostShutdown`
  (each with the session token and host id; set carries `at_unix_ms`, extend `by_ms`) answering
  `HostShutdownResponse{state}`; the generated `host_pb.ts` in `tddy-client-web` and
  `tddy-rust-typescript-tests` regenerated.
- **tddy-host-service** — the whole implementation: the two `CoderWorkspaceApi` change methods
  (`put_ttl` / `put_extend`, defaulted to a refusal), their `CoderRestClient` overrides (wire
  format and error mapping in
  `packages/tddy-host-service/docs/changesets/2026-12-06-host-roster-coder-schedule.md`), the
  three provider operations with their refusals and the re-read, `HostLifecycleCapabilities::ALL_OPS`,
  `NoLifecycle`'s kind-naming schedule refusals, and the three RPC handlers in a new
  `service/host_shutdown.rs` (n3's `service/host_lifecycle.rs` gained only `pub(crate)` on two
  helpers). n3's capability assertions were updated for the advertised operations, as planned
  and approved in the red phase.

Decisions worth finding later: the provider polices the past and lets Coder judge the future
(the same split as the re-read decision); the schedule test fixtures are clock-relative so the
suite survives the calendar; a 400/403 on a change endpoint is `Rejected`, not `Unusable`.
The regenerated `host_pb.ts` grew past the file-length budget's alert line again (2,503 → 2,627
whole-file lines, its `packages/tddy-rust-typescript-tests/docs/code-issues/oversized-file-host-pb.md`
record carries the row) — generated, not split. This PR also left the first CRAP record for
this package: `offset_of`'s untested ±HH:MM branch. The streak's successors consume the RPC
surface: n9 (agents), n10 (UI).
