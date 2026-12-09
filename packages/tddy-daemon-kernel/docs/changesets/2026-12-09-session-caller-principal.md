# 2026-12-09 — The kernel publishes who holds a session token

**Type:** Feature

`SessionCaller { login, principal }`, `CallerPrincipal { Operator, Agent, Relay }` and
`SessionCallerResolver` sit beside `SessionUserResolver`: the same resolver shape, carrying the
kind of credential the token is as well as the login it acts for. Plain types with no behaviour;
the surfaces that must tell an operator's own sign-in from an agent's token resolve through them.
