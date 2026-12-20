# PRD — A credential passphrase is accepted only from this machine

**Date**: 2026-12-20
**PRD Type**: Enhancement (security)
**Streak**: `#vault-prompt` 1/5 (stack `loopback-secret-transport`, root)

## Affected features

- [session-auth.md](../session-auth.md) § GitHub access-token retention — `UnlockVault` / `ResetVault`
  refuse a passphrase that did not arrive from this machine
- [daemon-settings.md](../daemon-settings.md) — the web listener stays network-reachable; the rule is
  per call, not a bind
- [../../web/accounts-screen.md](../../web/accounts-screen.md) / the sign-in vault prompt — what a
  dashboard opened over the LAN is told

## Summary

The dashboard reaches its daemon over plain `http://` on a LAN address, and `UnlockVault` /
`ResetVault` carry the vault passphrase in plaintext over whatever transport they arrive on — LAN
HTTP, and the LiveKit common room through forwarding. The operator's rule (2026-12-20): **a
plaintext secret is accepted only from this machine** — Tddy Desktop's IPC, or a browser on
`localhost` / `127.0.0.1` / `::1`. This node gives every call a trustworthy answer to "did this come
from this machine?" and applies it to the two vault passphrase RPCs. Later nodes of the streak apply
the same rule to the new prompt store's answer.

## Proposed changes

- Every RPC the daemon serves over HTTP records the connection's peer address, stamped by the
  daemon, never read from the request. A call is **local** when it arrived over Desktop IPC
  (in-process), a Unix-domain socket, an in-process direct call, or HTTP from a loopback address
  **without** a `Forwarded` / `X-Forwarded-For` header (a same-host proxy would otherwise make every
  remote caller look local). Everything else — LAN HTTP, LiveKit, a peer forward, gRPC, stdio pipes —
  is **not local**.
- `UnlockVault` and `ResetVault` refuse a call that is not local with `permission_denied`: "the vault
  passphrase can only be typed in Tddy Desktop or in a browser on this machine (http://localhost:…)".
  Nothing is derived, no backoff attempt is counted, nothing is logged but the refusal and the login.
- The dashboard's vault prompt shows that refusal in place of the passphrase field when the page is
  not on a loopback origin, and still shows the vault state.
- The web listener's bind (`listen.web_host`) is unchanged: peers still reach `/rpc` over the network
  for the calls that carry no secret.

## Out of scope

The prompt store (n2), vault prompts (n3), peers' prompts (n4). `UnlockVncVault` (vnc.proto) has no
handler, so there is nothing to gate.

## Acceptance criteria

- [ ] An HTTP call from `127.0.0.1` or `::1` with no forwarding header is local; from a LAN address it is not
- [ ] A loopback HTTP call carrying `X-Forwarded-For` or `Forwarded` is not local
- [ ] Desktop IPC (in-process), Unix socket and direct calls are local; LiveKit, gRPC and pipe calls are not
- [ ] `UnlockVault` from a non-local caller is refused `permission_denied`, the vault stays locked, and no wrong-passphrase backoff is counted
- [ ] `ResetVault` from a non-local caller is refused the same way and sets nothing aside
- [ ] `UnlockVault` from a local caller behaves exactly as today
- [ ] A dashboard on a non-loopback origin shows the refusal instead of a passphrase field
