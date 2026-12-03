# 2026-12-03 — The StartSession tool offers forward_ssh_agent, only with a target

**Type:** Feature

Node 1 of `#target-key` (PR #1102). `StartSessionArgs.forward_ssh_agent` (off by default) maps into
`StartSessionRequest.forward_ssh_agent` and is offered in the tool's schema only together with
`target` — an `allOf` rule requires `target` when it is `true`. The web parity fixture is
regenerated with the field.
