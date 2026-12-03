# 2026-12-03 — Stories for the New-session form's "Forward my SSH agent" toggle

**Type:** Feature

Node 2 of `#target-key` (PR #1103): `CreateSessionForwardAgentToggle` stories `Off` (the default —
the session uses the target's own ssh agent) and `OnWithWarning` (ticked, with the warning that git
over SSH stops working when this computer sleeps or disconnects). Component:
`tddy-session-create-web`'s `CreateSessionForwardAgentToggle` — see
[`docs/dev/changesets/2026-12-03-target-key-forward-checkbox.md`](../../../dev/changesets/2026-12-03-target-key-forward-checkbox.md).
