# 2026-11-29 — The terminal claim routes to the registry that arbitrates the input

**Type:** Fix · PR [#1075](https://github.com/uppin/tddy-coder/pull/1075)

`SessionRuntime` stops building the claim's session-scoped client: both the auto-claim-on-attach
and the explicit "Claim terminal" steal-claim go through the owning daemon's `TerminalSessionService`
client, the registry that arbitrates the session's terminal input. The session-scoped client
remains what carries the session's terminal I/O. New regression spec
`cypress/component/ClaimRoutesToTheRegistryThatArbitratesInput.cy.tsx` drives the claim and the
terminal input against two registries and asserts the claim reaches the arbitrating one and the
typing is never refused. Cross-package entry:
[docs/dev/changesets/2026-11-29-terminal-claim-routes-to-the-arbitrating-registry.md](../../../../docs/dev/changesets/2026-11-29-terminal-claim-routes-to-the-arbitrating-registry.md).
