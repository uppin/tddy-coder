# Changeset: NewSessionModal — one launcher for four session kinds (n34)

**Date**: 2026-12-03
**Status**: 🚧 In Progress
**Type**: Feature
**Complexity**: 5. Signals:
- 8 packages across web and daemon.
- A proto contract change (`home_directory`).
- A new admission rule over live sessions (the primary-checkout claim, an ordering-sensitive check
  against `LiveSessions`).
- A two-call client start (workspace session, then its tab).

All of it in one PR, by the operator's decision.

## Initial Discovery

[2026-12-03-new-session-modal-initial-discovery.md](./2026-12-03-new-session-modal-initial-discovery.md)

## Prerequisites

### ⚠ DURING — `packages/tddy-session-web/docs/code-issues/oversized-file-session-main-pane.md`

`SessionMainPane.tsx` is at 504 of its 500-line budget. This change only forwards a
`createInitialValues` prop to `CreateSessionPane`. It must add that one prop and nothing more, or
take the record's extraction first.

### ⚠ DURING — `packages/tddy-agent-launch/docs/code-issues/complexity-svc-start-session-core-start-session-core.md`

The claim check and the workspace placement arms land beside `owned_branch_conflict` in
`start_session_core`. Add them as calls to named functions, never as inline branches. The function
must not grow in cyclomatic complexity beyond one call per rule.

### ⚠ DURING — `packages/tddy-agent-launch/docs/code-issues/oversized-file-cli-session-worktree.md`

The `work_on_selected_branch` reuse check and the workspace target cut both touch this module's
neighbours. New code goes in new modules: `workspace_placement.rs` in `tddy-agent-launch`, and
`primary_checkout_claim.rs` in `tddy-worktree-service`. Reuse `remote_worktree_through` by making it
`pub(crate)`; do not copy it.

### ⚠ DURING — `packages/tddy-agent-launch/docs/code-issues/complexity-remote-agent-launch-launch-on-target.md`

The workspace target cut needs only `shell_for_session_target` and the remote cut. It must not
route through `launch_on_target`, which launches an agent.

### ⚠ DURING — `packages/tddy-worktree-service/docs/code-issues/complexity-branch-intent-resolve-branch-workflow.md`

A workspace with `repo_path` or `home_directory` skips branch-intent resolution entirely. Do not add
a third mode to `resolve_branch_workflow`.

### ⚠ DURING — [2026-11-29-delete-path-worktree-removal-has-no-live-session-guard.md](../todo/2026-11-29-delete-path-worktree-removal-has-no-live-session-guard.md)

A workspace session that adopts a directory (`repo_path` / `home_directory`) never writes
`Changeset.worktree`, so `records_its_own_worktree` is false and neither delete nor close removes
the directory. This change relies on that rule and adds no removal path of its own.

### ℹ ANSWERED — [2026-11-24-cursor-model-list-lacks-tui-models.md](../todo/2026-11-24-cursor-model-list-lacks-tui-models.md)

The modal's roster always offers `glm-5p3-flash` for cursor-cli, whether or not
`agent --list-models` lists it. The entry stays open: the daemon's served list is unchanged.

### ⚠ DURING — [2026-11-07-create-session-package-typecheck-errors.md](../todo/2026-11-07-create-session-package-typecheck-errors.md) / [2026-11-07-session-create-web-specs-do-not-typecheck.md](../todo/2026-11-07-session-create-web-specs-do-not-typecheck.md)

The new specs build fixtures with `create(<Schema>, …)` and typed page objects, so they add no `tsc`
errors to the package's count.

**Not analyzed** (no `docs/code-issues/`): `tddy-session-create-web`, `tddy-client-web`,
`tddy-storybook`, `tddy-git`, `tddy-terminal-web`. No 🚧 claimed issue was found in any touched
package.

## Affected Packages

- [tddy-session-create-web](../../../packages/tddy-session-create-web/README.md): `NewSessionModal`
  replaces `OrchestratorComposer`. Adds the per-kind fields, `modelRoster.ts`,
  `newSessionModalRequest.ts`, `useNewSessionModalStart.ts` and `lastUsedKind.ts`.
- [tddy-session-web](../../../packages/tddy-session-web/README.md): mounts the modal over the drawer
  and carries the More-options hand-off to `/sessions/new`.
- [tddy-storybook](../../../packages/tddy-storybook/README.md): modal stories, plus the refreshed
  New-session form stories and fixture.
- [tddy-service](../../../packages/tddy-service/README.md): `StartSessionRequest.home_directory`
  (52), and a corrected comment on `session_role` (43).
- [tddy-client-web](../../../packages/tddy-client-web/README.md): regenerated `session_pb.ts`.
- [tddy-agent-launch](../../../packages/tddy-agent-launch/README.md): workspace placement on a
  target, in `repo_path`, and in the home directory.
- [tddy-session-split](../../../packages/tddy-session-split/README.md): `start_workspace_session_on`
  accepts an adopted directory without a project.
- [tddy-worktree-service](../../../packages/tddy-worktree-service/README.md): the primary-checkout
  claim.
- [tddy-session-lifecycle](../../../packages/tddy-session-lifecycle/README.md): acceptance tests only.

## Related Feature Documentation

- PRD: [PRD-2026-12-03-new-session-modal.md](../../ft/web/1-WIP/PRD-2026-12-03-new-session-modal.md)
- [session-drawer.md § Orchestrator composer](../../ft/web/session-drawer.md#orchestrator-composer),
  [create-session-package.md](../../ft/web/create-session-package.md),
  [models-and-agents.md](../../ft/web/models-and-agents.md),
  [project-concept.md](../../ft/daemon/project-concept.md),
  [remote-codebase-mode.md](../../ft/daemon/remote-codebase-mode.md)

## Summary

The project "+" opens **NewSessionModal**, a dialog with four kinds: Coding, Orchestrator, Main
checkout and Shell. It starts each through `StartSession`. A Shell start then also calls
`StartTerminalSession`. The daemon learns three new `workspace` placements: a target, an existing
directory (`repo_path`), and the home directory. It also refuses a second live agent on a project's
primary checkout. The modal applies the AGENTS.md harness ↔ model pairing to the models it offers.

## Background

See the PRD. In short:
- The composer starts only orchestrators.
- A shell is a tab, not a session.
- A `workspace` session ignores `target` and always cuts a worktree.
- Nothing guards the primary checkout.
- Nothing applies the model pairing.

## Scope

- [x] Proto: `StartSessionRequest.home_directory` (53 — master's #1103 took 52 for
      `forward_ssh_agent`); fix the stale `session_role` comment (43);
      regenerate the TS bindings
- [x] Daemon: a `workspace` start honours `target` (cut on the target, recorded, removed on delete)
- [x] Daemon: a `workspace` start honours `repo_path` (adopted as-is, never removed; project optional)
- [x] Daemon: a `workspace` start honours `home_directory` (the OS user's or the target user's home;
      project optional; exclusive with `repo_path`, branch fields and other session types)
- [x] Daemon: the primary-checkout claim on `repo_path` and on `work_on_selected_branch` reuse
- [x] Web: `modelRoster.ts` and per-kind request builders
- [x] Web: `NewSessionModal` (dialog, kind picker with last-used memory, the four kinds' fields,
      Shell tab follow-up, refusal text, More options)
- [x] Web: the drawer mounts the modal; `/sessions/new` takes the More-options pre-fill
- [x] Storybook: one story per kind, plus loading, no agents, error, refused and kind disabled
- [x] TODOs filed: daemon-side model roster, the forward-agent toggle, home-worktree reuse, claim on resume

## Technical Changes

### State A (Current)

- `OrchestratorComposer` renders in the drawer's detail pane at `/sessions/project/:projectId/new`.
  - Its controls: prompt, model, effort, provider, host, attachments.
  - Its session type is the first `project_home_main` agent.
  - It sends `buildOrchestratorComposerRequest`.
- `/sessions/new` renders `CreateSessionPane`, with no pre-fill from a route.
- `workspace` StartSession:
  - Requires `project_id`.
  - Always cuts a new local worktree (`workspace_session.rs:95-154`).
  - Ignores `target`.
  - Has no `repo_path` arm.
- Nothing guards the primary checkout:
  - `work_on_selected_branch` reuses it, and so does a CLI `repo_path`.
  - No claim exists.
- No model filtering at any start surface. `cursor.yaml` defaults to `composer-2.5`.

### State B (Target)

- **Web: `NewSessionModal`.**
  - A hand-rolled overlay (`role="dialog"`, `aria-modal`), as `CreateSessionDialog` is.
  - Test ids `new-session-modal`, `new-session-modal-kind-<kind>`, `new-session-modal-input`,
    `new-session-modal-start`, `new-session-modal-error`, `new-session-modal-close`,
    `new-session-modal-more-options`, `new-session-modal-shell-directory`,
    `new-session-modal-shell-terminal`, `new-session-modal-shell-worktree`,
    `new-session-modal-branch-input`, `new-session-modal-agent-select`,
    `new-session-modal-use-composer`.
  - It reuses `create-session-model-select`, `create-session-effort-select`,
    `create-session-provider-select` and `create-session-host-select` from the field pieces.
  - The pre-selected kind comes from `localStorage["tddy.newSessionModal.kind"]`, wrapped in
    try/catch, defaulting to `orchestrator`.
- **Web: request builders** (`newSessionModalRequest.ts`).
  - `buildCodingRequest(values)`:
    - `session_type` is the agent's.
    - `branch_worktree_intent: new_branch_from_base`, with `new_branch_name` (blank means
      generated).
    - `target` when the host is derived.
    - Plus model, effort, provider, prompt and attachments.
  - `buildMainCheckoutRequest(values)`: `repo_path` set to the project's `main_repo_path` on the
    host, `project_id`, and no branch fields or `target`.
  - `buildShellRequest(values)`: `session_type: workspace`, plus exactly one of:
    - `home_directory: true`
    - `repo_path` (existing worktree)
    - `new_branch_from_base` (new worktree)

    It adds `target` when the host is derived.
  - `shellTerminalRequest(sessionId, values)`:
    - `kind ""` (Bash) or `tmux-new` with the tmux name.
    - `wrappers [target]` on a derived host.
  - Orchestrator keeps `buildOrchestratorComposerRequest`, with the chosen agent's session type.
- **Web: `modelRoster.ts`.**
  - `rosterModels(sessionType, served, { composer })` and `rosterDefaultModel(sessionType, served)`.
  - claude-cli: `claude-*`, `opus`, `sonnet`, `haiku`, `fable`.
  - codex-cli: `gpt-*`.
  - cursor-cli: `glm-*` plus `glm-5p3-flash`, which is also the default. `composer-*` only when
    `composer`.
  - Any other session type: served unchanged.
  - `offersComposerChoice(sessionType)` is true for cursor-cli only.
- **Web: More-options hand-off.**
  - `moreOptionsValues(values): CreateSessionInitialValues`.
  - The drawer screen stores it and navigates to `/sessions/new`.
  - `SessionMainPane` forwards it as `initialValues`, and the drawer screen clears it once the form
    is cancelled or created.
- **Daemon: `workspace` placement.** A new `tddy-agent-launch/src/workspace_placement.rs` resolves:
  - `Cut` (today's arm).
  - `CutOnTarget`: `shell_for_session_target` plus `remote_worktree_through`. It records `target`,
    `repo_path` and `owner_subject`.
  - `Adopt(path)`: `repo_path` canonicalized; it must be a directory.
  - `Home`: the OS user's `$HOME`, or the target login's `$HOME` on a target.

  The refusals (INVALID_ARGUMENT, naming the field):
  - `home_directory` together with `repo_path`, any branch field, or a non-`workspace` type.
  - `repo_path` together with `target`.

  `start_workspace_session_on` takes the resolved placement, and requires `project_id` only for
  `Cut` and `CutOnTarget`.
- **Daemon: the primary-checkout claim.** A new `tddy-worktree-service/src/primary_checkout_claim.rs`
  provides `primary_checkout_holder(projects, live_sessions, listing, path) -> Option<SessionClaim>`.
  - The start pipeline calls it beside `owned_branch_conflict`, for an agent session whose
    `repo_path` canonicalizes to a registered project's `main_repo_path`.
  - The worktree resolution calls it when `work_on_selected_branch` would reuse the primary
    checkout.
  - The refusal is FAILED_PRECONDITION: `the project's primary checkout <path> is held by session
    <id> (<name>)`.
  - Liveness comes from `LiveSessions`.
  - A `workspace` session is never checked.

### Delta (What's Changing)

#### tddy-service
- `session.proto`: field 53 `bool home_directory`, with its contract comment (renumbered from 52
  when the rebase onto master met #1103's `forward_ssh_agent = 52`). Field 43's comment
  becomes: a person may name `orchestrator`; `project-home` is the daemon's alone.

#### tddy-agent-launch
- New `workspace_placement.rs`. `workspace_branch_start.rs` and the NoAgent arm of
  `svc_start_session_core.rs` route through it. `remote_worktree_through` becomes `pub(crate)`.
- `svc_start_session_core.rs`: one call to the claim, beside `owned_branch_conflict`.

#### tddy-session-split
- `workspace_session.rs`: `start_workspace_session_on` takes the placement. The project check moves
  into the `Cut` arms.

#### tddy-worktree-service
- New `primary_checkout_claim.rs`, plus its call from the `work_on_selected_branch` reuse.

#### tddy-session-create-web
- New: `NewSessionModal.tsx`, `NewSessionModalKindPicker.tsx`, `NewSessionModalCodingFields.tsx`,
  `NewSessionModalShellFields.tsx`, `NewSessionModalAgentField.tsx`, `modelRoster.ts`,
  `newSessionModalRequest.ts`, `useNewSessionModalStart.ts`, `lastUsedKind.ts`.
- Removed: `OrchestratorComposer.tsx`. Its export is replaced, and `useOrchestratorComposerStart`
  folds into `useNewSessionModalStart`.
- Specs: `NewSessionModalAcceptance.cy.tsx`, `NewSessionModalKindsAcceptance.cy.tsx`,
  `NewSessionModalRosterAcceptance.cy.tsx`, `NewSessionModalShellAcceptance.cy.tsx`.
  - The composer specs are rewritten into these.
  - The page object is `newSessionModalPage.ts`, and the backend `newSessionModalBackend.tsx`.
  - Unit tests: `modelRoster.test.ts`, `newSessionModalRequest.test.ts`, `lastUsedKind.test.ts`.

#### tddy-session-web
- `SessionsDrawerDetailPane.tsx`: renders `NewSessionModal` over `sessionPane`, and wires `onClose`
  and `onMoreOptions`.
- `SessionsDrawerScreen.tsx`: holds `createInitialValues`.
- `SessionMainPane.tsx`: forwards `createInitialValues` (+1 prop).

#### tddy-storybook
- `NewSessionModal.stories.tsx` replaces `OrchestratorComposer.stories.tsx`. Keep
  `CreateSessionPane.stories.tsx` and `fixtures/daemonWorld.tsx`.

## Implementation Milestones

- [x] Proto field + regenerated bindings compile (`cargo build -p tddy-service`, TS gen)
- [x] Workspace placement arms green (`./test -p tddy-session-lifecycle -- workspace_session_placement`)
- [x] Workspace on a target green (`./test -p tddy-session-lifecycle -- workspace_session_on_a_target`)
- [x] Primary-checkout claim green (`./test -p tddy-session-lifecycle -- primary_checkout_claim`)
- [x] Roster + request builders green (`bun test` in `tddy-session-create-web`)
- [ ] Modal component specs green (single specs, unsandboxed) — no Xvfb on this host; CI runs them
- [x] Drawer wiring + More options green
- [x] Stories render (`bun test src/storiesRender.test.tsx` in `tddy-storybook`)

## Testing Plan

### Testing Strategy

- **Daemon behaviour** is tested at acceptance level through the real `DaemonSessionHost`. There
  are three harnesses:
  - `test_service` for workspace placement, which is in-process.
  - The stand-in SSH target (`StandInSshTarget`, serial) for target placement.
  - `tmux_agent_support` (a stub claude in a private tmux, serial) for the claim, which needs a
    *live* agent.
- **Web behaviour** is tested with Cypress component specs over `anInMemoryRpcBackend`, which record
  the `StartSession` and `StartTerminalSession` requests the modal sends. Pure functions (roster,
  request builders, last-used kind) get `bun test` unit tests.
- **No LiveKit** anywhere ([tests-cheap-rpc] rule).

### Testing Options Analysis

- **Option 1 (chosen): daemon acceptance plus web component specs.** These pin the wire contract on
  both sides of `StartSession`, and each half runs on its own.
- **Option 2: an e2e over a running daemon and web.** Rejected: about 50 minutes of Cypress e2e,
  with LiveKit, for no extra contract coverage.
- **Option 3: unit tests only.** Rejected: the claim's liveness and the target cut are I/O seams.

### Coverage Requirements

Every PRD acceptance criterion maps to at least one test below. Refusals are tested for both code
and message.

## Acceptance Tests

### tddy-session-lifecycle

`tests/workspace_session_placement_acceptance.rs` (in-process `test_service`):
- `a_home_directory_workspace_runs_in_the_os_users_home`
- `a_home_directory_workspace_needs_no_project`
- `a_workspace_started_on_an_existing_directory_runs_in_it`
- `a_workspace_on_an_existing_directory_needs_no_project`
- `deleting_a_workspace_on_an_existing_directory_keeps_the_directory`
- `home_directory_with_a_repo_path_is_refused_naming_the_field`
- `home_directory_with_a_branch_is_refused_naming_the_field`
- `home_directory_on_an_agent_session_is_refused_naming_the_field`

`tests/remote_target_session_acceptance.rs` (stand-in SSH target, serial):
- `a_workspace_session_on_a_target_cuts_its_worktree_there`
- `deleting_a_workspace_session_on_a_target_removes_its_worktree_there`
- `a_home_directory_workspace_on_a_target_runs_in_the_target_users_home`
- `a_workspace_on_an_existing_directory_and_a_target_is_refused_naming_the_field`

`tests/primary_checkout_claim_acceptance.rs` (`tmux_agent_support`, serial):
- `a_second_agent_session_on_a_held_primary_checkout_is_refused_naming_the_holder`
- `selecting_the_main_branch_while_the_primary_checkout_is_held_is_refused_naming_the_holder`
- `a_deleted_holder_releases_the_primary_checkout` — guard; passes today
- `a_session_on_its_own_worktree_does_not_hold_the_primary_checkout` — guard; passes today

### tddy-session-create-web

`cypress/component/NewSessionModalAcceptance.cy.tsx`:
- `the "+" opens a dialog with Orchestrator preselected on first use`
- `the dialog preselects the kind last started from it`
- `a start remembers its kind for the next open`
- `Close closes the dialog without starting anything`
- `Escape closes the dialog without starting anything`
- `a refusal is shown under the prompt and the prompt is kept`

`cypress/component/NewSessionModalKindsAcceptance.cy.tsx`:
- `a Coding start sends the chosen agent, model, effort, provider, branch and prompt`
- `a Coding start on a derived host sends its target, on the daemon it is derived from`
- `an Orchestrator start sends the orchestrator role and the chosen capable agent`
- `the Orchestrator kind lists an agent that cannot be held read-only as disabled with the reason`
- `the Orchestrator kind offers daemons only, never a derived host`
- `the Orchestrator kind pre-fills the project's saved defaults for the host`
- `a Main checkout start sends the project's primary checkout as its directory and no branch`
- `a Main checkout refusal names the session holding the checkout`
- `More options hands the Coding values to the New-session form`

`cypress/component/NewSessionModalRosterAcceptance.cy.tsx`:
- `Claude Code is offered only Claude models`
- `Codex is offered only GPT models`
- `Cursor is offered GLM models and glm-5p3-flash by default`
- `Cursor offers Composer only after Use Composer is ticked`
- `an agent the roster does not name keeps every model it serves`

`cypress/component/NewSessionModalShellAcceptance.cy.tsx`:
- `a Shell start in the home directory starts a workspace there and opens a Bash tab`
- `a Shell start on a new worktree sends the branch and opens a tmux tab named as typed`
- `a Shell start on an existing worktree sends its path`
- `a Shell start on a derived host sends the target and opens the tab wrapped in it`
- `a Shell start whose tab fails still hands the session over and says why` (`onStarted(sessionId, notice)`)

Unit (`bun test`), 31 tests:
- `src/modelRoster.test.ts`: the families per harness, glm-5p3-flash first and once, Composer on
  choice, unrostered unchanged, defaults, the Composer choice.
- `src/newSessionModalRequest.test.ts`: the Coding, Main checkout and Shell requests, the Shell tab,
  and More options.
- `src/lastUsedKind.test.ts`: the default, the remembered kind, an invalid value, a throwing
  storage, no storage, write-then-read, a failing write.

### tddy-session-web

`cypress/component/SessionMainPaneCreateInitialValues.cy.tsx`:
- `the New-session form opens with the values a More options hand-off carried`

### tddy-storybook

- `src/storiesRender.test.tsx` renders every `NewSessionModal` story (existing test).

## Technical Debt & Production Readiness

## Decisions & Trade-offs

1. **The composer becomes NewSessionModal, a dialog**, and `/sessions/new` stays as the full form
   (operator, 2026-12-03). There are two start surfaces by design. **More options** bridges them.
2. **One PR for all four kinds** (operator). Complexity is 5. The boundary is wide: if green shows
   the daemon half is separable, propose splitting it out then, rather than silently growing.
3. **The model roster lives in the modal only** (operator, over the recommended spec-level rule).
   The bundle now holds agent-specific knowledge, and the other start paths stay unguarded: TODO
   *daemon-side model roster*. Unrostered harnesses keep their served models (operator).
4. **Orchestrators are offered for `project_home_main` agents only** (operator). The others are
   listed disabled with the reason.
5. **Shell = `workspace` + a tab**, not a new session type (operator). The tab is opened
   client-side after the start, so the two calls are not atomic. A failed tab keeps the session and
   says so, and the operator can open one from the tab menu.
6. **Main checkout = `repo_path` = the primary checkout**, with a daemon claim (operator).
   - The claim is by path, so the existing `work_on_selected_branch` loophole goes through it.
   - A home worktree reused by HEAD match is **not** covered (TODO).
   - A stopped holder does not hold the claim. Resuming it after another session took the checkout
     is not checked (TODO).
7. **Last-used kind is per browser** (`localStorage`) (operator). It is a per-viewer convenience,
   never shared.
8. **This PR is not on #1103.** The forward-agent toggle stays out of the modal until #1103 merges
   (TODO).
9. **No design review in this PR** (operator). The stories exist for review in later PRs.

## Refactoring Needed

### From @ft-dev (Acceptance Test Creation)

- The roster spec chose the kind in `beforeEach`, so one failure skipped the other four. The choice
  moved into each test's Given.
- `NewSessionModal.stories.tsx` is not written yet: a story of the stub renders nothing. Write it in
  green, from the states listed in Scope, and delete `OrchestratorComposer.stories.tsx` with the
  component.
- `tmux_agent_support` gained `primary_checkout()`, an accessor on the registered repo.
### From @red (TDD Red Phase)

The verified red run on 2026-12-03 was scoped to the files listed.

| Suite | Result | Why it fails |
|---|---|---|
| `workspace_session_placement_acceptance` | 0/8 | Each of these: `project_id is required for workspace sessions`; `home_directory` and `repo_path` ignored (a worktree is cut instead); the refused combinations start anyway |
| `remote_target_session_acceptance -- workspace` | 0/4 | `target` is ignored, so the worktree is cut locally; `project_id is required`; `repo_path` plus `target` starts anyway |
| `primary_checkout_claim_acceptance` | 2/4 | The two refusal tests start a second session. The 2 guards pass, as planned |
| `NewSessionModal*Acceptance` (Cypress, 4 specs) | 0/25 | The stub renders nothing, so `new-session-modal*` is never found |
| `SessionMainPaneCreateInitialValues` (Cypress) | 0/1 | The form opens on Tool with a blank branch: `SessionMainPane` does not forward `createInitialValues` |
| `bun test` (3 unit files) | 0/31 | Each stub throws `TODO(n34)` |
### From @validate-changes (Change Validation)

Ran 2026-12-04 on the rebased branch (base `origin/master`, `home_directory` renumbered 52 → 53 in
the rebase because #1103 took field 52 for `forward_ssh_agent`; the regenerated bindings and the
PRD/changeset references updated with it).

- **Diff scope**: `origin/master...HEAD` is n34-only — docs, proto + regenerated bindings, the
  contract commit's failing tests, and the two green commits. No unrelated files.
- **Daemon half** (`tddy-agent-launch`, `tddy-session-split`, `tddy-worktree-service`): built,
  clippy `-D warnings` clean, `cargo fmt` clean; the three new suites green in their scoped runs —
  `workspace_session_placement_acceptance` 8/8 (in-process), `remote_target_session_acceptance`
  workspace subset 4/4 (serial SSH stand-in; full suite rerun 46/46), `primary_checkout_claim_acceptance`
  4/4 (serial, live tmux agent — both refusals plus both guards). Regression sweep over the
  workspace/session start/deletion/seed/roster suites: all passed. The claim check is one named
  call (`refuse_a_held_primary_checkout`) beside `owned_branch_conflict`; the workspace arms live in
  the two new modules the DURING prerequisites named; `remote_worktree_through` is `pub(crate)`,
  reused, not copied.
- **Web half** (`tddy-session-create-web`, `tddy-session-web`, `tddy-storybook`): `bun test src` in
  `tddy-session-create-web` 121/121 (the 31 new unit tests among them); `tsc --noEmit` clean in
  `src/` for all three packages (the remaining spec-fixture errors are the known
  2026-11-07 TODO, unchanged); the storybook render test renders every story (19 files) including
  the 10 new `NewSessionModal` stories.
- **Not run locally**: the Cypress component specs (30) — this host has no Xvfb; CI runs
  `cypress:component:ci`. No workspace-wide build or test ran (AGENTS.md § Verification); the
  worktree's `target/` was deleted mid-run on the 25 G disk rule and not rebuilt.
- **Issues found and fixed during validation**: `index.ts` had dropped the `ProjectSettingsPane`
  export in the rewrite (restored); the new storybook fixture's `projectRows` did not typecheck
  (built with `create(ProjectEntrySchema, …)`).
- **Risk assessment**: no `TODO(n34)` stubs remain; no new dependencies; no fallbacks; no
  stdout/stderr in TUI paths; `SessionMainPane.tsx` took exactly the one forwarded prop. The
  orchestrator kind reuses `buildOrchestratorComposerRequest`, so the orchestrator wire contract is
  unchanged.
### From @validate-tests (Test Quality)
### From @prod-ready (Production Readiness)
### From @analyze-clean-code (Code Quality)
### From @refactor (Completed Refactorings)

## Validation Results

### Change Validation (@validate-changes)
### Test Validation (@validate-tests)
### Production Readiness (@prod-ready)
### Code Quality (@analyze-clean-code)

## TODO

- [x] Record initial discovery (`2026-12-03-new-session-modal-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests (approved 2026-12-03)
- [x] TDD Red — write failing unit/integration tests
- [x] TDD Green — implement with quality code
- [x] Update documentation with progress
- [x] Repeat Red→Green→Update cycle until feature complete
- [ ] Run the touched packages' tests (`./test -p {package}` per package) — verify 100% pass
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

## References

- PRD: [PRD-2026-12-03-new-session-modal.md](../../ft/web/1-WIP/PRD-2026-12-03-new-session-modal.md)
- AGENTS.md § Agents and models (#1101); #1102 / #1103 (`#target-key`)
