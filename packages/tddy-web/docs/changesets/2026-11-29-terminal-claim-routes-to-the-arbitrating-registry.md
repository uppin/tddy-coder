# 2026-11-29 — The terminal claim routes to the registry that arbitrates the input

**Type:** Fix · PR [#1075](https://github.com/uppin/tddy-coder/pull/1075)

`SessionParticipantRpcRouting` now asserts `ClaimTerminalControl` is daemon-direct: both the
auto-claim and the "Claim terminal" click target the daemon participant — the arbitrating registry —
and none targets the session participant's, whose terminal coordinate keeps no lease of its own.
Cross-package entry:
[docs/dev/changesets/2026-11-29-terminal-claim-routes-to-the-arbitrating-registry.md](../../../../docs/dev/changesets/2026-11-29-terminal-claim-routes-to-the-arbitrating-registry.md).
