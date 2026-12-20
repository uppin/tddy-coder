# 2026-12-20 — A credential passphrase is accepted only from this machine

**Type:** Feature
**Streak:** `#vault-prompt` 1/5 (`loopback-secret-transport`, #1269, bottom node, base `master`)

Every RPC now carries a stamped answer to "did this come from this machine?", and the two RPCs
that take a plaintext credential vault passphrase refuse any caller that did not.

- `tddy-rpc`: `RequestMetadata` carries the HTTP peer address and the forwarding-header fact
  (`HttpCaller`, `over_http_from`); new `locality.rs` with `caller_locality` (exhaustive over
  `RequestTransport`: `InProcess`, `UnixSocket`, `Direct` and loopback `Http` without a forwarding
  header are `ThisMachine`; everything else is `Elsewhere`) and `require_this_machine`
  (`permission_denied` naming the secret and where to type it).
- `tddy-connectrpc`: `handle_rpc` stamps `over_http` from `ConnectInfo` plus the `Forwarded` /
  `X-Forwarded-For` headers — headers can only subtract locality, never grant it.
- `tddy-coder`: the web server hands every RPC its connection's peer (`ConnectInfo`); new
  `serve_web_bundle_on` serves on a caller-bound listener so tests need no readiness wait.
- `tddy-github`: `UnlockVault` and `ResetVault` call `require_this_machine` before any derivation,
  throttle turn, or backoff count.
- `tddy-workspace-web`: `CredentialVaultPrompt` shows the refusal instead of the passphrase field on
  a non-loopback origin (`isThisMachineOrigin`: `localhost`, `*.localhost`, `127.0.0.0/8`, `[::1]`).

The web listener stays network-reachable: the rule is per call, not a bind. Out of scope, unchanged:
the prompt store (n2), host prompts (n4), `UnlockVncVault` (no handler).

Docs updated: [session-auth.md](../../ft/daemon/session-auth.md) (Unlocking), the accounts screen
([accounts-screen.md](../../ft/web/accounts-screen.md)), and `tddy-rpc`'s
[request-transport.md](../../../packages/tddy-rpc/docs/request-transport.md) (new Caller locality
section).

Deferred with the stack-branch rule, not split here: `auth_service/vault.rs` 515 → 526 production
lines (already over budget; every successor n2–n5 touches it — split in a follow-up after the stack
lands). `handle_rpc` touched 141 → 142 lines, thresholds breached identically, recorded in
`packages/tddy-connectrpc/docs/code-issues/complexity-router-handle-rpc.md`. No `docs/dev/todo/`
entry opened or closed. Validation: scoped `./test` per touched package green
(tddy-rpc + tddy-connectrpc suites; tddy-coder + tddy-daemon-auth 422 passed; tddy-github 155
passed; 3 web unit tests), `cargo clippy -p <pkg> -- -D warnings` and `cargo fmt --check` clean;
the Cypress component spec runs in CI (no Xvfb on the dev machine).
