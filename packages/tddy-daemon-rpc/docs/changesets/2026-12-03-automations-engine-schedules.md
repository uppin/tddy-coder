# 2026-12-03 — Orchestrators schedule turns and messages with cron and interval automations

**Type:** Feature · **PR:** #1097 (`#automations` 2/4)

The automation tools answered on this host: `AutomationToolPort` over the host's store
(`project_home/automations.rs`), the target checked against the caller's project, a session that is
not an orchestrator refused as the tool's own answer. `RpcHandlers::automation_engine()`; the engine
built in `ExecToolRpcHandler::from_host` over the host's store with `AutomationDelivery`
(`automation_runner.rs`) — `target_state` from liveness, the reported status and any pending
question; `send_turn` pasted into the target's terminal; `post_message` published on the bus from
the automation's creator session; the `AutomationTrigger` bus subscriber feeding the engine every
`became_idle`, and `start_automation_runner` ticking it every second.

Cross-package account: [docs/dev/changesets/2026-12-03-automations-engine-schedules.md](../../../../docs/dev/changesets/2026-12-03-automations-engine-schedules.md).
