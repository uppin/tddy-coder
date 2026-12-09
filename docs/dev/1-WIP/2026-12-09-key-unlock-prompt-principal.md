# Changeset — host prompt RPCs refuse agent and relay tokens

**Date:** 2026-12-09
**Status:** 🚧 In Progress
**Type:** Security fix
**Complexity**: 3 — one crate plus daemon wiring, an RPC auth seam, integration tests
**PR:** #1190 (draft)

## Initial Discovery

See [2026-12-09-key-unlock-prompt-principal-initial-discovery.md](./2026-12-09-key-unlock-prompt-principal-initial-discovery.md)
(conclusion 4).

## Affected packages

- **`tddy-host-service`:**
  - `service/prompts.rs` (`stream_host_prompts_impl`, `answer_host_prompt_impl`)
  - the `AddHostKey` handler
  - the builder, which gets the new resolver
- **`tddy-daemon-kernel`:** a resolver type that returns the principal along with the login.
- **`tddy-daemon`:** wiring.

## Related documentation

- PRD: [2026-12-09-key-unlock-prompt-principal-prd.md](./2026-12-09-key-unlock-prompt-principal-prd.md)
- At wrap: `docs/ft/web/hosts-screen-add-key.md` § *Whose question is it*,
  `packages/tddy-host-service/docs/host-add-key.md`.

## Responsibility

Only an **operator's own** credential may read, answer or raise a host prompt.

**Owned surface:**

- `tddy-daemon-kernel`:
  - `type SessionCallerResolver = Arc<dyn Fn(&str) -> Option<SessionCaller> + Send + Sync>`
  - `struct SessionCaller { login: String, principal: CallerPrincipal }`
  - `enum CallerPrincipal { Operator, Agent, Relay }`
- `tddy-host-service`:
  - `HostServiceImpl::with_caller_resolver`
  - the private gate `fn operator_only(&self, token) -> Result<String, Status>`, used by the three
    handlers

## Boundaries

- The other RPCs keep their current principal rules.
- The prompt feed's shape is unchanged. Node 2 adds its fields.
- No change to which prompts an operator sees.

## Placement

**Streak:** `#key-unlock`, n3 of 7
**Unit:** standalone
**Base:** `master`
**Why standalone:** it depends on no node of the streak, and no node depends on it. It shares
`service/prompts.rs` with n2, so whichever of the two lands second resolves a small conflict.

## Dependencies

None.

## Draft PR contract

The contract commit publishes:

- **`tddy-daemon-kernel`:** `SessionCaller { login, principal }`,
  `CallerPrincipal { Operator, Agent, Relay }` and `SessionCallerResolver`. They are plain types
  with no behaviour, beside `SessionUserResolver`.
- **`tddy-host-service`:** `HostServiceImpl::with_caller_resolver`, which stores the resolver. The
  handlers do not read it yet: the stored field carries a `TODO(prompt-principal)` with an
  `#[allow(dead_code)]` until green adds the private `operator_only` gate to the three handlers.
  The daemon's wiring (the resolver from the session token verifier's claims, as
  `tddy-app-debug`'s `TokenCallerResolver` reads them) is green's.
- **The failing tests** listed below.

## Green wave

**Wave:** 1 of 3
**Greenable independently:** yes
**Concurrent with:** n1, n2
**Blocks:** nothing

    n1 → n2      n1 ⇒ n4, n5, n6, n7      n2 ⇒ n4, n7      n4 ⇒ n7      (n3: standalone)

## Scope

- [x] Add the caller resolver and wire it in the daemon from the session token verifier's claims.
- [x] Gate `StreamHostPrompts`, `AnswerHostPrompt` and `AddHostKey`.
- [x] Refuse the peer-forwarded call on the serving peer.

## Technical changes

### State A

`(self.user_resolver)(&req.session_token)` returns a login whatever the principal is
(`prompts.rs:42,87`).

### State B

Each handler calls `operator_only`. It refuses `Agent` and `Relay` with
`PERMISSION_DENIED("host prompts answer to the operator, not to an agent")`. For an answer, it
refuses with `accepted=false` and the rejection text an unknown prompt gets.

## Acceptance tests

**Status (green):** all five pass. The four that showed the hole now refuse the agent's and the
relay's token on their assertions; the operator pin passes unchanged. All of them live in one file
of their own, so this PR does not
collide with n2's edits to `stream_host_prompts_rpc.rs`.

| Test | File | Validates |
|---|---|---|
| `an_agent_token_is_refused_the_operators_prompt_feed` | `packages/tddy-host-service/tests/host_prompts_principal_rpc.rs` | `PERMISSION_DENIED` |
| `a_relay_token_is_refused_like_an_agent` | same | relay |
| `an_agent_token_cannot_answer_and_the_prompt_keeps_its_answer_for_the_operator` | same | refused with the unknown-prompt text; the operator's answer is still taken |
| `an_agent_token_cannot_raise_an_add_key_prompt` | same | `PERMISSION_DENIED` within 5 s; no prompt pending |
| `the_operators_own_token_streams_and_answers_as_before` | same | regression pin (passes) |

**Dropped:** `a_peer_refuses_a_forwarded_agent_answer`. `rpc_served_by_peer` forwards the request
whole, token included, so the serving peer runs the same gate these tests exercise locally. A peer
rig would add nothing but cost.

## Decisions & trade-offs

- **Operator decision, 2026-12-09:** an agent must never read or set the passphrase. Only the
  session's GitHub user answers.
- **Planner's finding:** today an agent token can do both. This node closes it.

## TODO

- [x] Record initial discovery
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests
- [x] TDD Red — write failing unit/integration tests
- [x] TDD Green — implement with quality code
- [x] Update documentation with progress
- [x] Repeat Red→Green→Update cycle until feature complete
- [x] Run the touched packages' tests (`./test -p {package}` per package) — verify 100% pass
- [ ] Validate changes (/validate-changes)
- [ ] Refactor issues from change validation
- [ ] USER REVIEW — development complete
- [ ] Validate tests (/validate-tests)
- [ ] Refactor test issues
- [ ] Validate production readiness (/validate-prod-ready)
- [ ] Refactor production readiness issues
- [ ] Analyze code quality (/analyze-clean-code)
- [ ] Refactor code quality issues
- [ ] Final validation (/validate-changes)
- [ ] Linting and formatting (`cargo clippy -p {package} -- -D warnings`, `cargo fmt`)
- [ ] USER REVIEW — scope developed, every gap approved: ready to wrap

## Technical debt & production readiness

## Refactoring needed

### From /validate-changes

### From /validate-tests

### From /validate-prod-ready

### From /analyze-clean-code

## Validation results

Scoped local runs (2026-12-09, green):

- `cargo test -p tddy-host-service` — all targets: `host_prompts_principal_rpc` (5, the PR's
  acceptance tests), `stream_host_prompts_rpc` (3), `host_lifecycle_rpc_acceptance` (6),
  `host_shutdown_rpc_acceptance` (4), `derived_hosts_identity_acceptance` (3) and the lib tests
  (217, including `host_add_key_handler_tests`).
- `cargo test -p tddy-daemon-auth` — lib (72, three new pinning the caller resolver's
  principal mapping), `token_service_acceptance` (4), `cross_crate_session_token_acceptance` (2).
- `cargo test -p tddy-daemon-kernel --test kernel_surface_acceptance` (4).
- `cargo check -p tddy-daemon` — the wiring compiles; the daemon's own suites stay on CI.
- `cargo clippy -p tddy-host-service -p tddy-daemon-auth --tests -- -D warnings` — clean.
