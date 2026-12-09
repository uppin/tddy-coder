# 2026-12-09 — The host service is wired with a caller resolver

**Type:** Fix (security)

`runtime::open_served` hands the host service the session identity's caller resolver
(`SessionCallerResolver`), so its prompt handlers can tell an operator's own sign-in from an
agent's or a relay's token. Wiring only — the gate itself and its tests live in `tddy-host-service`.
