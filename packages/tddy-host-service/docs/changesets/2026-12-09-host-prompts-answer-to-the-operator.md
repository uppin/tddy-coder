# 2026-12-09 — The prompt handlers gate on the caller's principal

**Type:** Fix (security)

`StreamHostPrompts`, `AnswerHostPrompt` and `AddHostKey` now answer to the operator's own
credential alone, through the private `operator_only` gate fed by
`HostServiceImpl::with_caller_resolver`. An agent's or a daemon relay's token — both validly
signed for the operator's login — is refused with `PERMISSION_DENIED`; an agent's answer is
refused exactly as an unknown prompt is (`accepted: false`), leaving the prompt unspent for its
operator. A service built without a caller resolver refuses every caller rather than guess.

The gate runs after the routing, and a forwarded call carries its token whole, so the host that
serves the call is the one whose gate decides. The other RPCs keep their current principal rules.

Pinned by `tests/host_prompts_principal_rpc.rs` (five tests).
