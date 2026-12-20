# 2026-12-20 — The daemon refuses a vault passphrase from off its machine

Unlocking or resetting the credential vault admits only a caller on the daemon's own machine;
any other caller is refused `permission_denied` before anything is derived or counted. The web
listener stays network-reachable — the rule is per call, not a bind — and a dashboard opened over
the LAN is told where to type the passphrase instead of being offered a field.

Full scope (all five packages): [`2026-12-20-vault-prompt-loopback-secret-transport.md`](../../../dev/changesets/2026-12-20-vault-prompt-loopback-secret-transport.md).
Permanent docs: [session-auth.md](../session-auth.md) (Unlocking), the web
[accounts-screen.md](../../web/accounts-screen.md), and `tddy-rpc`'s request-transport doc.
