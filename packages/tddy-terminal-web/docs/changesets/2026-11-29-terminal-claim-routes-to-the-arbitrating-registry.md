# 2026-11-29 — The terminal claim routes to the registry that arbitrates the input

**Type:** Fix · PR [#1075](https://github.com/uppin/tddy-coder/pull/1075)

`useTerminalControl` claims through the one client it already watches with — the owning daemon's,
the registry that arbitrates the session's terminal input and re-validates every input chunk. The
`buildSessionClient` parameter is gone: a claim answered by the session's own participant used to
put a token into `connected` that the arbitrating lease never issued, and daemon-served input was
then refused (`terminal controlled by another screen`) while the daemon's own lease still named the
screen that claimed. Cross-package entry:
[docs/dev/changesets/2026-11-29-terminal-claim-routes-to-the-arbitrating-registry.md](../../../../docs/dev/changesets/2026-11-29-terminal-claim-routes-to-the-arbitrating-registry.md).
