# 2026-12-31 — A daemon's session tokens as a library

**Type:** Refactor

PR #1628 (`#flat-t4` 33).

A daemon's session tokens are a library part, `tddy-daemon-auth/session-tokens`: `SessionTokens`,
`DirectorySessionTokenVerifier`, the `KeyDirectory` port, `StandaloneKeyDirectory`, the agent-token
renewal and `AUTH_LOG_TARGET`. `tddy-agent-launch`, `tddy-app-debug`, `tddy-session-split`,
`tddy-session-lifecycle` and `tddy-daemon-rpc` depend on it instead of the `tddy-daemon-auth`
implementation, so the rows `P12`, `P39`, `P130`, `P288` and `P320` leave the allowlist. No behaviour
changes and nothing is re-exported. `DaemonSigningKey`, sign-in, the vaults and the mints stay.

It is a library and not an `:api` port because what the callers share is stateless rules over signed
claims: a port would have needed test doubles that copy the authentication rules.

Follow-up: `P104` (`tddy-daemon-auth` -> `tddy-service`) stays. It needs a port for the gated token
mint, with the gate a required argument.

Durable reference: [the identity boundary](../../../packages/tddy-daemon-auth/docs/auth-service.md).
