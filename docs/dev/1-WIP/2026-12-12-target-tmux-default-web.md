# Changeset: Target sessions run in tmux by default (web prompt)

**Date**: 2026-12-12
**Status**: 🚧 In Progress
**Type**: Feature
**Complexity**: 3 — one package with component-test integration against an in-memory RPC backend

## Initial Discovery

Full codebase exploration that grounded this plan: [initial-discovery.md](./2026-12-12-target-tmux-default-web-initial-discovery.md).

State A below is distilled from that file. Do not duplicate grep traces or file dumps here.

## Affected Packages

- **tddy-session-create-web**: the tmux toggle's state and default, the request builder's tri-state mapping, the missing-tmux prompt

## Related Feature Documentation

- [terminal-sessions.md](../ft/daemon/terminal-sessions.md)
- [2026-12-12-target-tmux-default-web-prd.md](./2026-12-12-target-tmux-default-web-prd.md)

## Summary

The form renders the daemon's new default — tmux on for a target start, with an explicit off — and prompts on the daemon's missing-tmux refusal, retrying once with the opt-out when the operator chooses to start without tmux.

## Background

The daemon node (n1) makes target starts run in tmux by default and refuses a tmux-less target naming the opt-out. A person reading that refusal as a raw error gains nothing; the prompt turns it into the choice the operator directed (2026-12-12): start without tmux, or cancel and install tmux first.

## Responsibility

What this PR owns:

- The form's tmux choice as a tri-state in `createSessionRequest`: unset by default, explicit `false` only when the operator turned the toggle off, explicit `true` when turned on for a non-target start. The daemon's placement suppressions still withhold the choice (sandbox, sandboxed codebase, split), as today.
- The toggle's rendered default: on when the start names a target (the pane's `sessionTarget`), off otherwise, following target changes without discarding an operator's explicit toggle.
- The missing-tmux prompt: keyed to the daemon's `FAILED_PRECONDITION` refusal naming tmux on a start that did not explicitly opt out; names the target; **Start without tmux** retries the identical start once with `run_in_tmux = false`; **Cancel** starts nothing and preserves the form.
- The failing-then-green tests under Testing Plan.

## Boundaries

What this PR explicitly does not do:

- No daemon, proto or tool change — the tri-state field, the default and the refusal are n1's (`feature/target-tmux-default/daemon-default`).
- No prompt for an explicitly opted-out start or for any other refusal; those errors render exactly as today.
- No change to how the start's progress, branch conflicts or other form errors are shown.
- No retry beyond the single explicit-off retry the operator chooses.

## Placement

**Streak:** `#target-tmux-default` — n2 of 2
**Unit:** stack `daemon-default` — position 2 of 2 (n1 · **n2**)
**Base:** `feature/target-tmux-default/daemon-default` (n1)
**Why stacked:** compiles against n1's regenerated `BoolValue` TypeScript bindings and answers n1's refusal wording.

## Dependencies

What each node this PR depends on delivers that this PR consumes. These surfaces are **theirs to create**; implementing one here collides with the PR that owns it.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n1` daemon-default | `run_in_tmux` as `google.protobuf.BoolValue` in the generated `session_pb.ts`; the missing-tmux `FAILED_PRECONDITION` naming tmux and the opt-out | the request builder sets/unsets the wrapper; the prompt keys on that refusal | change the proto, the daemon's default, or the refusal's wording/code |

## Draft PR contract

What lands first (API + failing tests) to unblock dependents: the tri-state form state and request mapping against n1's bindings, the prompt component with its props, and the failing tests under Testing Plan. No successor depends on this node.

## Green wave

**Wave:** 1 of 2
**Greenable independently:** yes — every test mounts this node's own pane or request builder and injects an in-memory RPC backend (`mountWithRpc` + `anInMemoryRpcBackend`); the daemon's behaviour is never exercised, only its published bindings and refusal wording.
**Concurrent with:** n1
**Blocks:** nothing.

Real dependency edges, as opposed to the branch line:

    n1 → n2 (surface only; no behaviour need)

## Scope

- [x] Tri-state tmux choice in the form and request builder, default following the target
- [x] Missing-tmux prompt with a single explicit-off retry
- [x] Tests under Testing Plan green; the touched package's component specs verified scoped

## State A

Toggle defaults off as a plain bool; a tmux-less target start (only reachable by opting in) shows the raw refusal. See the discovery companion.

## State B

The form shows tmux on for target starts, sends an explicit off only when the operator chose it, and turns the daemon's missing-tmux refusal into a named choice with one deliberate retry.

## Testing Plan

Cypress component tests in fluent style, in-memory RPC backend, no `cy.intercept`. Existing specs: `CreateSessionRequestBuilder.cy.ts`, the pane specs under `packages/tddy-session-create-web/cypress/component/`.

| Test | File | Validates |
|---|---|---|
| `sends no tmux choice for a target start the operator did not touch` | `packages/tddy-session-create-web/cypress/component/CreateSessionRequestBuilder.cy.ts` | unset is sent for a target start |
| `sends an explicit tmux off for a target start the operator turned off` | same | `run_in_tmux = false` |
| `keeps the plain choice for a non-target start` | same | non-target behaviour unchanged |
| `prompts to start without tmux when the target has none` | pane spec (new or existing CreateSession spec) | refusal ⇒ prompt naming the target; Start without tmux retries with `false` and starts; Cancel starts nothing |
| `shows the error without prompting for any other refusal` | same | non-tmux failures never prompt |

## TODO

- [x] Record initial discovery (`2026-12-12-target-tmux-default-web-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests
- [x] TDD Red — write failing unit/integration tests
- [x] TDD Green — implement with quality code
- [x] Update documentation with progress
- [ ] Repeat Red→Green→Update cycle until feature complete
- [x] Run the touched package's component specs (scoped) — verify 100% pass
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
- [ ] Linting and formatting
- [ ] USER REVIEW — scope developed, every gap approved: ready to wrap

## Green steps (for the implementer)

1. Regenerate/consume n1's `BoolValue` bindings; change the form state to a tri-state (`unset | on | off`) whose rendered default follows `sessionTarget`, preserving an operator's explicit toggle across target changes. Verify with the request-builder specs.
2. Map the tri-state in `createSessionRequest` (unset ⇒ field absent; off ⇒ `false`; on ⇒ `true`), keeping today's placement suppressions. Verify the builder specs, including non-target starts.
3. Add the missing-tmux prompt: detect the daemon's missing-tmux `FAILED_PRECONDITION` on a start that did not explicitly opt out, render the named-target prompt, and retry once with `false` on **Start without tmux**. Verify the pane specs for prompt, retry, cancel, and no-prompt cases.
4. Scoped gate: the single touched spec files via the package's Cypress component runner; note any pre-existing failures separately.
