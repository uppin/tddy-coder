# 2026-12-06 — A daemon with no `github:` block is a whole peer

A headless daemon (no GitHub sign-in configured — a Raspberry Pi in the fleet, say) now starts,
joins its common room, advertises its signing key, mounts every session service and starts sessions
its peers forward to it. The per-daemon Ed25519 signing key is loaded on every daemon: `github:` is
what turns on GitHub sign-in, the credential vaults and first-login enrolment — not the signing
identity beneath them.

What a peer forwards is authenticated, not trusted: a forwarded call that acts for a user carries a
session token the receiver verifies against the signer's advertised key, and the receiver maps that
token's login to an OS user through **its own `users.yaml`** — an unmapped login is refused
`permission_denied`, and an empty mapping admits nobody. There is no default OS user.

Two gates tighten on every daemon: `daemon_config.DaemonConfigService` and `token.TokenService` now
admit a caller only when the token verifies **and** its login is mapped in `users.yaml`. Previously
a valid token alone was enough, so any login any peer vouches for could read and rewrite a daemon's
configuration — LiveKit secret included — and mint room JWTs through it.

The integration status board gains a **GitHub sign-in** entry: `Disabled` with no `github:` block,
`Connected` when a provider is registered, `Misconfigured` for a block naming neither `stub` nor
`client_id`. A daemon with no `github:` block says so once at startup, naming the block and the key
it signs with.

Breaking for a fleet: a login not in a daemon's `users.yaml` can no longer read or write that
daemon's settings or mint room JWTs through it — operators who used the settings page of a peer they
are not mapped on must add their login to that peer's `users.yaml`. The first start after upgrading
creates `signing_key.pem` on daemons that had no `github:` block; `auth_storage` /
`<tddy_data_dir>/auth` must be writable by the daemon user.

See [Cross-daemon session authentication](../session-auth.md) and [LiveKit peer discovery](../livekit-peer-discovery.md).
