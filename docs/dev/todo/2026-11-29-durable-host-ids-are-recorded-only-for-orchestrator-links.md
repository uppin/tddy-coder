# 2026-11-29 — Other durable records still stamp the per-run routing id

**Category:** Known gap
**Source:** n16 (cross-host watch + back channel fail after daemon restart, session 01a20f10),
found during the cross-host token investigation (PR: the durable-orchestrator-host fix)

A daemon that mints its routing id per run (`daemon_instance_id_append_startup_timestamp`, the
shipped desktop template) leaves the id it answered under dead in every record that outlives the
process. The orchestrator link is fixed — a spawn records the durable
`local_base_instance_id_for_config`, and `PeerRouting::classify_*` resolves a recorded durable id
through `EligibleDaemonSource::routing_instance_id_of` — but the same stamp survives elsewhere,
each with its own delivery consequence after the recording daemon restarts:

- `packages/tddy-session-agents/src/svc_provision_agent_clone.rs:87` —
  `facilitating_daemon_instance_id`, recorded on a hosted clone: a split agent's facilitation
  address dies with the run.
- `packages/tddy-session-agents/src/hosted_clone_start.rs:44` — `owning_daemon_instance_id`, the
  hosted clone's owner: the same shape.
- `packages/tddy-session-lifecycle/src/connection_service/svc_session_files_ports.rs:124` — the
  session-files port's self-address, carried into records it writes.
- The work queue's address (`WorkQueueAddress.daemon_instance_id`) as the tools and the spawn
  parent record it (`packages/tddy-daemon-rpc/src/exec_tool/work_item_git_tools/item_git_legs.rs:202`,
  `packages/tddy-agent-launch/src/work_queue_parent.rs`) — a queue owner's per-run id recorded into
  item links; item tools address the queue through it.

Each needs the same two halves as the orchestrator link: record the durable id, and resolve a
recorded durable id where it is used to address a call. The resolution half is already in place
(one choke point, `PeerRouting`), so each site is a recording change plus a test.

## What would close it

Work the list above site by site, each with a test proving the record's consumer still reaches the
host after a restart, in the same in-memory two-daemon world.

## Recommendation

Fold into whatever change next touches each path — never a fallback: a record that still names a
dead routing id after these sites are converted stays dead (the kernel forbids recovering a
durable id by stripping a suffix — `tddy-daemon-kernel/src/daemon_identity.rs:50-60`), so legacy
rows are accepted loss rather than guessed back.
