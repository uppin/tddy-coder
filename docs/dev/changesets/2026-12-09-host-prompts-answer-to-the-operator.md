# 2026-12-09 — Host prompts answer to the operator's own credential alone

**Type:** Fix (security)

An agent's session token is minted under its operator's login, so a handler that resolved only the
login could not tell the two apart: an agent could read its operator's pending host prompts —
including the private-key paths they name — answer them, and raise an add-key prompt in their name.

- `tddy-daemon-kernel` gains `SessionCaller { login, principal }`, `CallerPrincipal { Operator,
  Agent, Relay }` and `SessionCallerResolver`, beside `SessionUserResolver`.
- `tddy-daemon-auth` builds a caller resolver from the session tokens' verified claims, beside the
  login-only resolver: the principal is read from the signed claims, so a user's token cannot be
  rewritten to claim an agent's. A refresh token resolves to nothing, as before.
- `tddy-host-service` gates `StreamHostPrompts`, `AnswerHostPrompt` and `AddHostKey` behind an
  operator-only check: an agent's or a relay's token is refused with `PERMISSION_DENIED`; an
  agent's answer is refused exactly as an unknown prompt is (`accepted: false`), leaving the prompt
  unspent for the operator. A service built without a caller resolver refuses every caller rather
  than guess. Routing happens first and a forwarded call carries its token whole, so the host that
  serves the call runs the same gate.
- `tddy-daemon` wires the resolver into the host service.

Pinned by `packages/tddy-host-service/tests/host_prompts_principal_rpc.rs` (five tests) and three
unit tests over the resolver's principal mapping in `tddy-daemon-auth`.
