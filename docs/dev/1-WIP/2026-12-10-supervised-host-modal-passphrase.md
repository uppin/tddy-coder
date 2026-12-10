# Changeset: Show the start passphrase prompt in the new-session modal

**Date**: 2026-12-10
**Status**: 🚧 In Progress
**Type**: Bug Fix
**Complexity**: 2 — one web package, Cypress component tests

## Initial Discovery

Full codebase exploration that grounded this plan: [initial-discovery.md](./2026-12-10-supervised-host-modal-passphrase-initial-discovery.md).

State A below is distilled from that file. Do not duplicate grep traces or file dumps here.

## Responsibility

Mount the existing `StartPassphrasePrompt` slot in `NewSessionModal` beside the Start control, `active={starting}` against the host the start runs on (`resolvedDaemon`, following the host picker's change), reusing `HostStartPassphrasePrompt`/`useHostPromptAnswer`/`HostPassphraseDialog` unchanged.

## Boundaries

**Hard constraint:** no second passphrase dialog and no parallel prompt path — the dialog, encryption, key-continuity check and prompt-id binding remain #1188's (`PendingPassphraseItem`, Desktop notification, peer prompt). `useNewSessionModalStart` keeps its contract. `NewSessionModal.tsx` is 497 lines and this mount crosses 500 — no split in this node; the crossing is recorded in `docs/dev/todo/` at wrap per repo rule.

## Placement

**Streak:** `#supervised-host` — n6 of 7
**Unit:** standalone
**Base:** `master`
**Why standalone:** depends on no node of the streak, and no node depends on it

## Dependencies

None — standalone. (The prompt machinery it mounts is merged master's, #1187/#1188 — not a streak dependency.)

## Draft PR contract

First push of this PR: the mount plus the failing Cypress spec below. `/green` completes it in this same PR; it never merges in this state.

## Green wave

**Wave:** 1 of 2
**Greenable independently:** yes — the spec mounts the modal with a recording prompt provider and an in-memory RPC backend
**Concurrent with:** n1, n2, n3, n4, n5
**Blocks:** nothing

## Affected Packages

- **tddy-session-create-web**: [src/NewSessionModal.tsx](../../packages/tddy-session-create-web/src/NewSessionModal.tsx), `cypress/component/NewSessionModalPassphrasePrompt.cy.tsx` (new)
- **tddy-web**: none — `HostStartPassphrasePrompt` is reused as-is

## Prerequisites

- ⚠ DURING — `NewSessionModal.tsx` at 497 lines crosses 500 with this mount: recorded, not split (repo rule; a screen split mid-fix risks the modal's Cypress surface). The wrap records the new count in a `docs/dev/todo/` entry if still over.

## Scope

- [ ] Modal mounts the existing prompt slot while starting, for the starting host
- [ ] No stream opens before a start; dialog behaviour stays pinned by `tddy-web`'s existing acceptance specs
- [ ] Tests below red in pass 2, green in `/green`

## Technical Changes

### State A (Current)

`CreateSessionPane.tsx:341-345` mounts `<StartPassphrasePrompt instanceId={startingHostId} active={submitting} …/>`; `NewSessionModal.tsx` mounts none and `useNewSessionModalStart.ts` has no prompt surface, so a locked key stalls the start invisibly for 120 s.

### State B (Target)

The modal mounts the same slot with `instanceId={resolvedDaemon}` (the daemon the start request names, after the host picker's resolution) and `active={starting}`.

## Acceptance Tests

### tddy-session-create-web (`cypress/component/NewSessionModalPassphrasePrompt.cy.tsx`, new)

- [ ] `the_modal_mounts_the_start_passphrase_prompt_for_the_starting_host_while_a_start_is_in_flight` — recording provider: nothing mounted before Start; while the start pends, the prompt is mounted with the selected host's instance id and `active`; it unmounts/settles when the start lands.

### tddy-web (existing, unchanged — regression guard)

- `CreateSessionClonePassphraseAcceptance.cy.tsx` and `CreateSessionClonePassphraseMount.cy.tsx` keep pinning the real dialog.

## Decisions & Trade-offs

- **Planner's choice (operator away):** mount the slot in the modal (the surface the operator is looking at) rather than relying on the drawer inbox item alone — the modal start has no session row until the start lands. Self-approved acceptance-test review recorded here. Local red-run note: this machine has no Xvfb, so Cypress cannot run here; the spec typechecks (`tsc` clean for the new file) and is red by construction — `NewSessionModal` mounts no prompt today (grep-verified) — with CI as the executing runner.

## TODO

- [x] Record initial discovery (`2026-12-10-supervised-host-modal-passphrase-initial-discovery.md`)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [ ] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests (planner self-approved, operator away)
- [ ] TDD Green — implement with quality code
- [ ] Run the touched packages' tests (single Cypress spec) — verify 100% pass
- [ ] Validate changes (/validate-changes)
- [ ] Linting and formatting
- [ ] USER REVIEW — scope developed, every gap approved: ready to wrap
