# 2026-12-10 — The target agent's git key handler, and the daemon-wide settle behind it

**Type:** Feature
**PR:** [#1196](https://github.com/uppin/tddy-coder/pull/1196) (`#key-unlock` 7/7)

`TargetSshKeyHandler` (`target_ssh_key.rs`) answers one target session's `ssh-key` requests: it
builds the destination from the request, asks the session's owner with the mid-session wait and the
context `{session, AgentGit}`, and settles the key **on the target** through
`settle_key_for_ssh_host` — a forwarded-agent shell skips the whole check, a locked key is loaded
with `ssh-add -t <lifetime>`, and the loader's refusals map onto the wrapper's outcomes (`Expired`,
`Cancelled`, `Refused` with its reason).

`TargetSessionsSshKeys` is the daemon-wide side the activity service holds
(`LaunchSessions::own_session_ssh_keys`): it resolves the session a request names to its recorded
owner (`owner_subject`, never guessed from the OS user) and its target's shell — the same
`TabTargetShell` seam a target tab resolves through — and hands the request to that session's
handler. A session with no readable record, no recorded owner or an unresolvable target is refused
with the reason.

The start rule changes (`target_start_agent.rs`): a start an agent tool made —
`orchestrator_session_id` set — asks the orchestrating session's owner through the inbox with the
mid-session wait instead of failing fast, for the clone and the target connection key alike; a
daemon with no askpass endpoint or a caller with no GitHub user still fails fast. Shipped state:
[A target session's git key](../../../docs/ft/daemon/target-session-ssh-key.md).
