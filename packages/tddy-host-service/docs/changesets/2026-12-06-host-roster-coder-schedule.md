# 2026-12-06 — A Coder host's scheduled shutdown can be set, extended and cancelled

**Type:** Feature

The seventh node of the `#host-roster` streak ([#1126](https://github.com/uppin/tddy-coder/pull/1126)):
the schedule half of the Coder provider's surface, over `PUT /ttl` and `PUT /extend`.

- **REST** (`src/coder_rest.rs`) — `CoderWorkspaceApi::{put_ttl, put_extend}`: defaulted methods
  that refuse `Unusable(NO_SCHEDULE_CLIENT)` (so the other providers' test fakes keep compiling),
  overridden on `CoderRestClient`. `put_ttl` sends `PUT /api/v2/workspaces/{id}/ttl` with
  `{"ttl_ms": N|null}`; `put_extend` sends `PUT /api/v2/workspaces/{id}/extend` with
  `{"deadline": <RFC3339>}` — encoded through a new `unix_ms_to_rfc3339` / `civil_from_days`
  pair, the no-datetime-crate inverse of the reader n3 shipped. Both share `change_outcome`:
  a 400/401/403 is `Rejected` in Coder's own words (a change refusal is the deployment saying
  no, not an unreadable answer), a 404 is `NotFound`, anything else `Unusable` with the
  truncated body.
- **Provider** (`src/coder_lifecycle.rs`) — `set_shutdown` / `extend_shutdown` / `cancel_shutdown`,
  each reading the workspace first and refusing before any change call: not running,
  the time in the past (the provider polices the past; whether a future time is acceptable is
  Coder's judgement, arriving as `Rejected`), nothing to extend, more than `MAX_EXTEND_BY_MS`
  (24 h, derived from a named `HOUR_MS`). Set turns auto-stop on first when it is off (the
  distance to `at` as the ttl), because Coder refuses an `/extend` on a manual-shutdown
  workspace. Every operation answers `state()` re-read after the change. Capabilities are
  `ALL_OPS`.
- **Port** (`src/host_lifecycle.rs`) — `ALL_OPS` added to `HostLifecycleCapabilities`; `NoLifecycle`
  overrides the three schedule ops to refuse naming its kind ("SSH hosts have no lifecycle"),
  as it already did for start/stop. The trait and its defaults are untouched.
- **RPCs** (`src/service/host_shutdown.rs`, `host.proto`) — `SetHostShutdown` /
  `ExtendHostShutdown` / `CancelHostShutdown` answering `HostShutdownResponse{state}`, served by
  handlers mirroring `service/host_lifecycle.rs` (parent-daemon routing before authentication,
  the caller's identity, `lifecycle_status` / `proto_state` reused). The generated `host_pb.ts`
  in `tddy-client-web` and `tddy-rust-typescript-tests` regenerated.

Tests: `tests/coder_schedule_acceptance.rs` (9 provider tests over a fake `CoderWorkspaceApi`
that mutates its workspace the way Coder does — including the 24 h cap and the past-time
refusal; the schedule fixtures derive their deadline from a clock-relative `a_deadline()`
helper so the suite survives the calendar), `tests/coder_schedule_rest_acceptance.rs` (8 REST
tests against a loopback stub: the wire format, millisecond encoding, Coder's refusal message,
not-found, server failure), `tests/host_shutdown_rpc_acceptance.rs` (4 in-process: extend,
set, cancel, and the SSH kind refusal). Validation closed every finding it raised; the one
test-vs-spec conflict (the past-time refusal against fixtures the calendar had overtaken) was
resolved by clock-relative fixtures plus the planned refusal. Pre-existing code-issue records
untouched except the generated `host_pb.ts` size row (below); `offset_of`'s untested ±HH:MM
branch got its first measurement record this wrap.
