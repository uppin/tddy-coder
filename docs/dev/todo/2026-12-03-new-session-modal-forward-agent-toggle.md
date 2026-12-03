# 2026-12-03 — NewSessionModal does not offer "Forward my SSH agent"

**Category:** Future enhancement
**Source:** docs/dev/1-WIP/2026-12-03-new-session-modal.md (n34)

#1103 (`#target-key` 2/3) adds `CreateSessionForwardAgentToggle` to the New-session form for a
derived host, and sends `StartSessionRequest.forward_ssh_agent`. NewSessionModal's Coding and Shell
kinds also start on derived hosts, but n34 is planned off `master`, where the field does not exist.

**Why deferred:** stacking n34 on the open `#target-key` stack would make a single shippable PR
wait on three others.

**What closing it takes:** once #1102 and #1103 merge, render the toggle under the modal's host
field for a derived host on the Coding and Shell kinds, and send the field from
`buildCodingRequest` / `buildShellRequest`, with one spec each.
