# Changeset: the orchestrator's host is recorded by its durable id

**Date**: 2026-11-29
**Status**: 🚧 In Progress
**Type**: Bug Fix

## Affected Packages

`tddy-agent-launch`, `tddy-daemon-rpc`, `tddy-host-service`, `tddy-session-split`,
`tddy-session-activity`, `tddy-daemon-livekit`

## Related Feature Documentation

- [docs/ft/daemon/project-concept.md](../../ft/daemon/project-concept.md) — § Watching sessions; session messages (n5/n6 cross-host watches and messages)
- Work item n16 (queue `01a20f10-4a30-7df1-8c63-d12aec760d68`): cross-host watch + back channel fail after daemon restart

## Summary

A start records the orchestrator's host in the started session's changeset as the daemon's
**per-run routing id** (`local_instance_id_for_config`). On a daemon that mints its routing id per
run — `daemon_instance_id_append_startup_timestamp`, which the shipped desktop template
(`desktop.yaml.production`) turns **on** — that id dies with the process. After the orchestrator's
daemon restarts, the child's `tddy-tools send --to <orchestrator>` is accepted (the addressing rule
trusts the recorded host without a roster check) but the message is **never delivered**: the
notification relay addresses its forward at the dead id and `PeerRouting::classify_*` refuses it as
"unknown or not connected daemon_instance_id" forever. The child's cross-host watch events die the
same way through `orchestrator_elsewhere` in the relay.

## Background

Symptoms of 2026-11-26..28 on the LT/udoo room: after the LT (Tddy Desktop) daemon restarted, a
long-running orchestrator lost its back channel. Two independent causes:

1. **Version skew (the observed refusals):** the installed udoo daemon predates #1036
   (binary Nov 25 07:34 vs merge 11:20); its pre-#1036 code refuses any message recipient not held
   in its own sessions directory, including the caller's own cross-host orchestrator.
2. **The routing bug this changeset fixes (at HEAD):** the recorded per-run id above.

The token refusals of the same window are the 24 h agent-token expiry without renewal, which #1064
(landed 2026-11-28) closes; the signing key already persists across restarts
(`tddy-daemon-auth/src/signing_key.rs`), so no key-storage change is made here.

## Scope

- [x] A start records the orchestrator's host by the **durable** id
      (`local_base_instance_id_for_config`) at every spawn site that writes
      `orchestrator_daemon_instance_id`.
- [x] A recorded durable id resolves to the routing id the host's current run answers under, at the
      routing choke point, through the existing `EligibleDaemonSource::routing_instance_id_of`
      (#remote-shell 9/11) — no new resolution mechanism.
- [x] "Is the orchestrator on this daemon?" comparisons accept both spellings (routing and durable)
      so a locally-spawned child never records a remote link to itself.
- [x] Failing tests first, in the in-memory two-daemon world.

## Technical Changes

**State A**: `conversation_spawn_handler.rs` (spawn_conversation's orchestrator link and queue
parent), `project_home/port.rs` (the StartSession tool) and `split_codebase_branch.rs` stamp
`local_instance_id_for_config`; `PeerRouting::classify_daemon_route` /
`classify_addressed_daemon_route` match the requested id against the roster's routing ids only; the
relay addresses and names its forward with the recorded value verbatim.

**State B**: those sites stamp `local_base_instance_id_for_config`;
`PeerRouting::addressed_as` resolves a non-listed id through
`EligibleDaemonSource::routing_instance_id_of` (the LiveKit source's roster pairs each peer's
durable `host_id` with the routing id it answers under, from the same registry rows discovery
already keeps) before classifying; `DaemonRelayPorts::relay` resolves the destination the same way
before it builds the forward, so the request's body names the id the receiving daemon looks for;
`OrchestratorLink::of_request` filters both local spellings; the relay's `destinations_of` and the
session-messages `reach_of` accept the local durable id as "this host".

**Delta**: the recorded orchestrator host is restart-surviving; a recorded durable id is routable
everywhere a call is classified; a local orchestrator is never recorded as a remote one.

## Implementation Milestones

- [x] Red: `start_session_tool_acceptance` — a start made by a daemon that mints its routing id per
      run records the durable id
- [x] Red: `cross_host_back_channel_after_restart` — a child's message to its orchestrator arrives
      after the orchestrator's daemon restarted under a fresh routing id (real registry resolver)
- [x] Red: `OrchestratorLink::of_request` unit tests — local durable id links no host
- [x] Green: the production changes above
- [ ] Scoped gates green + clippy, PR opened

## Acceptance Tests

- `tddy-daemon-rpc`: `start_session_tool_acceptance::a_start_records_the_orchestrators_durable_host_not_its_routing_id`
- `tddy-daemon-rpc`: `cross_host_back_channel_after_restart::a_message_a_child_sends_its_orchestrator_arrives_after_the_orchestrators_daemon_restarted`
- `tddy-daemon-livekit`: `the_source_resolves_a_peers_durable_host_id_to_the_routing_id_it_answers_under`
- `tddy-session-split`: the three `OrchestratorLink::of_request` unit tests

## Technical Debt & Production Readiness

- Legacy changesets that already hold a dead per-run id stay dead — recovery by suffix-stripping is
  forbidden (`tddy-daemon-kernel/src/daemon_identity.rs:50-60`); accepted loss, recorded in
  `docs/dev/todo/2026-11-29-durable-host-ids-are-recorded-only-for-orchestrator-links.md`.
- The watch-follow registration still names the per-run id: tracked as
  `docs/dev/todo/2026-11-29-cross-host-watch-follow-names-a-per-run-routing-id.md`.

## Decisions & Trade-offs

- **Record durable, resolve at use** rather than re-pointing recorded ids on daemon start: a daemon
  cannot know which recorded suffixed id was its own predecessor's, and a migration touching every
  changeset on every boot is a bigger hammer than one choke-point resolution.
- Resolution is applied at the two points an id **enters addressing** — body construction (the
  relay) and route classification (everything else) — not at every caller.
- No fallbacks: an id the roster answers neither way is kept as asked, so refusals still name what
  was asked for, and nothing is guessed.

## Validation Results

- Scoped local gates (incremental builds on; `TMPDIR` on the data disk):
  - `./test -p tddy-daemon-rpc --test cross_host_back_channel_after_restart --test start_session_tool_acceptance` — 2/2 pass.
  - `./test -p tddy-daemon-rpc` over the eight routing-adjacent suites (`cross_host_watch`, `cross_host_answer_wait`, `cross_host_stack_parent`, `relay_peer_forwarding`, `session_messages`, `list_sessions_across_hosts`, plus the two above) — 66/66 pass.
  - `./test -p tddy-host-service` — 264/264 pass.
  - `./test -p tddy-session-activity -p tddy-daemon-livekit -p tddy-session-split -p tddy-agent-launch --lib` — 729/729 pass.
  - `cargo clippy -p` over the six touched crates, `-D warnings` — clean.
- Red verification: with the recording, classification-resolution and relay-resolution changes
  reverted, the two acceptance tests fail for the right reasons — the start records
  `host-a-<startup-ms>` and the child's message never arrives (15 s bound) — and pass again when
  restored.
- Whole-workspace health is CI's: read the PR checks after push.

## Status

Ready for PR.

## References

- `docs/dev/changesets/2026-10-25-start-parity-start-tool.md` — the recorded field's origin
- `docs/dev/changesets/2026-11-28-agent-session-token-renewal.md` — the expiry half of the symptoms

- `docs/dev/changesets/2026-10-25-start-parity-start-tool.md` — the recorded field's origin
- `docs/dev/changesets/2026-11-28-agent-session-token-renewal.md` — the expiry half of the symptoms
