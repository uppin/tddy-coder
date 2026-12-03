# 2026-12-03 — An automation's targets are this host's only

**Category:** Future enhancement
**Source:** `docs/dev/changesets/2026-12-03-automations-engine-schedules.md` (`#automations` 2/4, PR
[#1097](https://github.com/uppin/tddy-coder/pull/1097))

An automation's action acts on a session of its project **on this host**: the target is checked
against the caller's project on this host at creation, `AutomationDelivery::target_state` reads
liveness and status from this host, and a `send_turn` is pasted into a terminal this daemon holds.
A session on another host cannot be targeted — `CreateAutomation` refuses it as having no readable
record here.

**Why deferred.** Delivering to another host needs the engine's ports to reach over the peer
forwarding a turn paste and an inbox post can ride — a turn paste needs the target's live terminal,
which only its own daemon holds, so a cross-host `send_turn` is a relay protocol, not a port call.
No node of the `#automations` stack carries it; it is recorded here so the next planner sees the
boundary and its cost.

**What remains.** Decide the shape: either `post_message` learns the relay a cross-host
`PostSessionMessage` already has (the notification relay), while `send_turn` stays local; or both
actions grow a cross-host route through the peer forward. Both need the engine's target state to
read the remote host's answer, which is its own design question.
