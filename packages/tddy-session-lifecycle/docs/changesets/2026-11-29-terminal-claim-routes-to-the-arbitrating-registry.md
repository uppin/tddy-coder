# 2026-11-29 — The terminal claim routes to the registry that arbitrates the input

**Type:** Fix · PR [#1075](https://github.com/uppin/tddy-coder/pull/1075)

`tests/terminal_input_while_holding_control.rs` pins the lease semantics the claim fix relies on,
at the RPC surface over a live session: a screen that holds the lease types into the stream it
opened before its claim resolved; a same-screen re-claim leaves the held token valid; a displaced
screen that steals control back is served; and a stale chunk queued while displaced is refused
(`terminal controlled by another screen`) while the keystroke after the re-claim is served.
Cross-package entry:
[docs/dev/changesets/2026-11-29-terminal-claim-routes-to-the-arbitrating-registry.md](../../../../docs/dev/changesets/2026-11-29-terminal-claim-routes-to-the-arbitrating-registry.md).
