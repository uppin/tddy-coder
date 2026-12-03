# 2026-12-03 — An action cannot target "the session of the event"

**Category:** Future enhancement
**Source:** `docs/dev/changesets/2026-12-03-automations-event-triggers.md` (`#automations` 3/4, PR
[#1098](https://github.com/uppin/tddy-coder/pull/1098))

An automation's action names its target session explicitly, and an event trigger names the sessions
it watches. The natural composition — an action whose target is **the session the event came from**
(`session_id: "event"` or the action taking no session when the trigger is an event) — is not
offered: every action is written against an explicit session today.

**Why deferred.** It is a model change before it is a delivery one: the action's target stops being
a value known at creation (`Action::target_session_id` is called without the event in hand), so the
engine has to carry the event's session into the run, the store's armed runs have to resolve it, and
the tool schemas and the project check need a story for a target known only at run time. No node of
the `#automations` stack carries it.

**What remains.** Decide the shape (a placeholder session id, or an action kind that inherits the
event's session), thread the event's session through the engine's run, and settle how the
creation-time project check applies to a target known only at run time.
