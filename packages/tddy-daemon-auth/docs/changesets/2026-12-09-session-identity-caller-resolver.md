# 2026-12-09 — The session identity resolves a caller's principal

**Type:** Feature

`build_session_identity` now also builds a `SessionCallerResolver` beside the login-only
`SessionUserResolver`: it verifies the token the same way — signature and expiry under the key it
names, access-kind only — and maps it to `SessionCaller { login, principal }`, reading the
principal from the token's signed claims. `None` is the operator's own sign-in; a signed
`TokenPrincipal::Agent` names the login the agent acts for; `TokenPrincipal::Relay` is a daemon's
own credential. A user's token cannot be rewritten to claim a principal, because the signature
covers the claims.
