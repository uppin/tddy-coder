# Changeset: The New-session form offers "Forward my SSH agent" for a target, and shows why a target start was refused

**Date**: 2026-12-03
**Status**: 🚧 In Progress
**Type**: Feature
**Complexity**: 3 — one web package plus one story and one shared error path; Cypress component tests with an in-memory RPC backend; no new RPC
**Stack**: `#target-key` 2/3 — PR #1103, branch `feature/target-key/forward-agent-checkbox`, base `fix/remote-session-ssh-key-resolution` (#1102)

## Initial Discovery

[2026-12-03-target-key-forward-checkbox-initial-discovery.md](./2026-12-03-target-key-forward-checkbox-initial-discovery.md)

## Prerequisites

- `tddy-session-create-web` has no `docs/code-issues/` directory, so the package has **not been
  analyzed**, which is not the same as clean. Its README links a `code-issues/` directory that does
  not exist.
- No `docs/dev/todo/` entry is in this node's path.

## Affected Packages

- `tddy-session-create-web` — the checkbox, its hook, the request builder, the start error text,
  and their Cypress specs
- `tddy-storybook` — the checkbox's stories
- `tddy-client-web` — none; it already exports `rpcFailureText`, and `session_pb.ts` is
  regenerated on the base (#1102)

## Related Feature Documentation

- [PRD-2026-12-03-target-session-ssh-key.md](../../ft/daemon/1-WIP/PRD-2026-12-03-target-session-ssh-key.md) — § What's Changing 4 (node 2)
- [create-session-package.md](../../ft/web/create-session-package.md) — gains a Behaviour bullet and
  acceptance criteria at the wrap

## Summary

- When the operator picks a derived host (an SSH alias or a Coder workspace), the New-session form
  offers **"Forward my SSH agent"**. It is unchecked every time, never remembered.
- Ticking it sends `StartSessionRequest.forward_ssh_agent = true` with the start's `target`, and the
  form warns that git over SSH in that session then stops working when this computer sleeps or
  disconnects.
- A start the daemon refuses (node 1's key check) shows the daemon's reason as plain text, without
  the `[failed_precondition]` prefix and with its line breaks kept. The operator can then act on the
  fixes it names.

## Background

Node 1 (#1102) makes forwarding opt-in, and refuses a target start whose key would need this
machine. Without this node the form can neither opt in nor show the refusal cleanly. Today it
prints `err.message`, which carries the RPC code.

## Scope

- [ ] `CreateSessionForwardAgentToggle` + `useForwardSshAgentToggle(sessionTarget)`, exported from the package root
- [ ] Shown beside the host field only for a derived host, never for an orchestrator or a project-home start
- [ ] `CreateSessionFormValues.forwardSshAgent`; the builder sends `forwardSshAgent: true` only together with `target`
- [ ] The choice is cleared whenever the selected target changes or goes away
- [ ] The warning while it is ticked
- [ ] The start error is `rpcFailureText(err)`, rendered with `role="alert"` and preserved line breaks
- [ ] Stories: `Off`, `OnWithWarning`
- [ ] The parity spec covers a derived-host start with forwarding

**Out of scope:**
- the passphrase prompt (node 3);
- showing a session's forwarding state in the drawer or inspector (a TODO at the wrap if wanted).

## Technical Changes

### State A (Current)

- No forwarding control.
- `buildStartSessionRequest` sends `target` for a derived host (`createSessionRequest.ts:164`).
- A start error is `err.message` (`useCreateSessionSubmit.ts:126`), rendered in a plain `<p>`
  (`CreateSessionActions.tsx:45-49`).

### State B (Target)

- **`src/CreateSessionForwardAgentToggle.tsx`**
  - `CreateSessionForwardAgentToggle({ forwardSshAgent, setForwardSshAgent })`: a checkbox
    `create-session-forward-ssh-agent` labelled "Forward my SSH agent".
  - While ticked, a warning `create-session-forward-ssh-agent-warning`: "Git over SSH in this session
    uses this computer's ssh agent, and stops working when this computer sleeps or disconnects."
  - `useForwardSshAgentToggle(sessionTarget)` returns `{ forwardSshAgent, forwardSshAgentToggle }`.
    The element is `null` when `sessionTarget` is undefined. The choice resets to `false` whenever
    the target changes (compared by value).
- **`useCreateSessionPaneState`** feeds the hook from `sessionTarget`, and adds `forwardSshAgent` to
  `form`.
- **`CreateSessionPane`** renders the toggle under the host field when `!projectHome && !asOrchestrator`.
- **`createSessionRequest.ts`**
  - `CreateSessionFormValues.forwardSshAgent?: boolean`.
  - `commonParams` adds `forwardSshAgent: true` only when `form.target !== undefined && form.forwardSshAgent`.
  - The orchestrator and project-home builders stay target-free, so they send no forwarding choice.
- **`useCreateSessionSubmit.ts`**: `setError(rpcFailureText(err))`.
- **`CreateSessionActions.tsx`**: the error paragraph gains `role="alert"` and `whitespace-pre-line`.
- **`packages/tddy-storybook/src/tddy-session-create-web/CreateSessionForwardAgentToggle.stories.tsx`**:
  `Off` and `OnWithWarning`.

### Delta (What's Changing)

#### tddy-session-create-web
- New: `src/CreateSessionForwardAgentToggle.tsx`.
- Edited:
  - `src/index.ts`: the export;
  - `src/useCreateSessionPaneState.tsx` and `src/CreateSessionPane.tsx`: the wiring;
  - `src/createSessionRequest.ts`: the form field and the request rule;
  - `src/useCreateSessionSubmit.ts` and `src/CreateSessionActions.tsx`: the error text;
  - `cypress/support/testIds.ts` and `cypress/support/pages/createSessionPage.ts`: ids and accessors.
- Specs:
  - New: `cypress/component/CreateSessionForwardAgentAcceptance.cy.tsx`.
  - Extended: `cypress/component/createSessionRequestParity.cy.ts` and
    `cypress/component/CreateSessionRequestBuilder.cy.ts`.

#### tddy-storybook
- New: `src/tddy-session-create-web/CreateSessionForwardAgentToggle.stories.tsx`.

## Implementation Milestones

- [ ] The toggle component and its stories render
- [ ] The hook and the pane wiring: shown for a derived host only, cleared on host change
- [ ] The request rule, with the builder and parity specs green
- [ ] The start error text, with the refusal spec green

## Testing Plan

**Storybook first**: the stories are written in the contract commit, before the component works.
`storiesRender.test.tsx` renders them. The Cypress component specs mount the real pane with
`cy.mountWithClients` and an `anInMemoryRpcBackend` holding a derived host, and assert on the
recorded `StartSession` request and on what the operator sees. There is no `cy.intercept`.

Scoped runs only:
- `./dev bun run cypress:component --spec <file>`, from `packages/tddy-session-create-web`, with an
  unsandboxed shell;
- `bun test src/storiesRender.test.tsx`, in `packages/tddy-storybook`.

## Acceptance Tests

### tddy-session-create-web — `cypress/component/CreateSessionForwardAgentAcceptance.cy.tsx`
- `offers "Forward my SSH agent", unchecked, once a derived host is chosen`
- `does not offer it on the daemon's own host`
- `a start with it ticked forwards the operator's agent to the target`
- `a start that leaves it unticked does not forward the agent`
- `warns that git stops working when this computer sleeps, once it is ticked`
- `choosing another host clears the choice`
- `a target start the daemon refuses shows its reason without the RPC code`

### tddy-session-create-web — `cypress/component/CreateSessionRequestBuilder.cy.ts`
- `sends forwardSshAgent only together with a target`

### tddy-session-create-web — `cypress/component/createSessionRequestParity.cy.ts`
- The existing parity test, run over a derived-host form with forwarding ticked.
- It is **red until node 1 is green**: the fixture gains `forward_ssh_agent` when the tool offers it.

### tddy-storybook — `src/storiesRender.test.tsx`
- Renders `CreateSessionForwardAgentToggle` `Off` and `OnWithWarning`.

**Red verified 2026-12-03 (scoped, macOS, `cypress run --component --spec …`):**
- 5 of the 7 acceptance tests fail: the checkbox never renders, and the error carries the RPC code.
  `does not offer it on the daemon's own host` and `a start that leaves it unticked does not forward
  the agent` already pass by design, since the default is off.
- The builder test fails: `forwardSshAgent` is not sent.
- The parity spec passes today, because the form sends no `forwardSshAgent` yet. It turns red when
  green sends the field, until #1102's fixture lists it.
- `bun test src/storiesRender.test.tsx` passes (16), because the stub renders nothing.

## Technical Debt & Production Readiness

## Decisions & Trade-offs

- **The checkbox lives in the pane, not in the CLI fields or the host field.** A tool session starts
  on a target too. The host field is shared with the orchestrator composer, which sends no target.
- **Never remembered** (operator's choice): depending on this computer is a fresh decision every time.
- **Sent only together with `target`**: the daemon refuses it otherwise, and a stale tick must never
  reach a start on the daemon's own host.
- **The error fix is for every start error, not only the key refusal.** Removing the RPC code
  prefix matches what the rest of the package already shows (`rpcFailureText`). Existing specs
  assert with `contain.text`, so they keep passing.

## Responsibility

The New-session form's side of `#target-key`:
- offering and sending the forwarding choice for a derived host, with its warning;
- showing a refused start's reason cleanly.

## Boundaries

- No daemon change.
- No proto change: `forward_ssh_agent` is #1102's.
- No passphrase dialog: that is node 3.
- The orchestrator composer and project-home starts are unchanged.
- The tool parity fixture is not edited by hand. #1102's green regenerates it.

## Placement

**Streak:** `#target-key` — n2 of 3
**Unit:** stack `target-key` — position 2 of 3 (#1102 · **n2** · n3)
**Base:** `fix/remote-session-ssh-key-resolution` (#1102)
**Why stacked:** it consumes #1102's `StartSessionRequest.forward_ssh_agent` (surface). Its parity
spec needs #1102's tool to offer the field (behaviour).

## Dependencies

What each node this PR depends on delivers that this PR consumes. These surfaces are **theirs to
create**; implementing one here collides with the PR that owns it.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| n1 #1102 | `StartSessionRequest.forward_ssh_agent` (proto field 52, plus the regenerated `session_pb.ts`) | the builder sets `forwardSshAgent` | add or rename the proto field, or regenerate the TS |
| n1 #1102 | the `StartSession` tool offering `forward_ssh_agent`, and the regenerated `start-session-tool-fields.json` | the parity spec expects the key to be offered | edit the fixture, or the tool schema |
| n1 #1102 | the refusal text, which names the target, key and fixes, including "Forward my SSH agent" | the form shows it as given; the checkbox label matches it | rephrase or parse it |

## Draft PR contract

- **Surface:**
  - `CreateSessionForwardAgentToggle`, rendering nothing, marked `// TODO(forward-agent-checkbox): implement`;
  - `useForwardSshAgentToggle(sessionTarget)`, returning `{ forwardSshAgent: false, forwardSshAgentToggle: null }`, with the same TODO;
  - their export from `src/index.ts`;
  - `CreateSessionFormValues.forwardSshAgent`;
  - the test ids and page-object accessors;
  - the stories.
- **Failing tests:** every Cypress test above. The parity spec stays red until #1102 is green.

## Green wave

**Wave:** 2 of 2
**Greenable independently:** partly. Every acceptance and builder test needs only the generated
`forwardSshAgent` field, which is on the base. The **parity spec** needs #1102's green, because the
tool must offer `forward_ssh_agent` and the fixture must list it.
**Concurrent with:** n3. It touches the form's submit path only through the existing passphrase
slot, so the two share no files.
**Blocks:** nothing (n3 sits above it only because `gh stack` is a line).

Real edges (behaviour needs `⇒`):

    n1 ⇒ n2 (tool fixture; proto surface)      n1 ⇒ n3 (typed refusal + real check)      n2, n3: none

## Refactoring Needed

### From @ft-dev (Acceptance Test Creation)
### From @red (TDD Red Phase)
### From @validate-changes (Change Validation)
### From @validate-tests (Test Quality)
### From @prod-ready (Production Readiness)
### From @analyze-clean-code (Code Quality)
### From @refactor (Completed Refactorings)

## Validation Results

### /validate-changes
### /validate-tests
### /validate-prod-ready
### /analyze-clean-code

## TODO

- [x] Record initial discovery (`2026-12-03-target-key-forward-checkbox-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation (the shared `#target-key` PRD on #1102)
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests (approved 2026-12-03)
- [x] TDD Red — write failing unit/integration tests
- [ ] TDD Green — implement with quality code
- [ ] Update documentation with progress
- [ ] Repeat Red→Green→Update cycle until feature complete
- [ ] Run the touched packages' tests (the specs above, `bun test` in `tddy-storybook`) — verify 100% pass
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
- [ ] Linting and formatting (package typecheck, `bun test` in touched packages)
- [ ] USER REVIEW — scope developed, every gap approved: ready to wrap
