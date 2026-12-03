# Initial Discovery: The New-session form offers "Forward my SSH agent" for a target, and shows a refused target start's reason

**Changeset**: [2026-12-03-target-key-forward-checkbox.md](./2026-12-03-target-key-forward-checkbox.md)
**Date**: 2026-12-03
**Passes**: 2

## Combined Conclusions

- **Generated TS.**
  - `StartSessionRequest` in TS comes from **committed** `protoc-gen-es` output:
    `packages/tddy-client-web/src/gen/session_pb.ts` and `packages/tddy-rust-typescript-tests/gen/session_pb.ts`.
  - The manifest is `scripts/generated-code.manifest`, and the CI gate is `ci.yml:869` → `scripts/generated-code.sh check`.
  - Node 1's contract added field 52 without regenerating them. That is fixed on #1102 in
    `3f9354d14`, so `forwardSshAgent` exists in TS on this node's base.
- **Where the checkbox goes.**
  - Not in `CreateSessionCliFields`. It renders only for CLI agents, while the derived-host specs
    start a **tool** session; the tool branch keeps `target` through `commonParams`
    (`createSessionRequest.ts:155-172`).
  - Not in `CreateSessionHostField` either: it is shared with `OrchestratorComposer`, whose request
    carries no target.
  - So it goes in `CreateSessionPane` beside `CreateSessionHostAndProjectFields` (`:200-211`), shown
    only while `sessionTarget !== undefined` (`useCreateSessionPlacement.ts:81`, returned from
    `useCreateSessionPaneState.tsx:417`), and never for `asOrchestrator` / `projectHome`.
- **Toggle template.** `CreateSessionWorkQueueToggle.tsx`: the hook owns the state and returns the
  element. Its markup matches `CreateSessionRunInTmuxToggle.tsx`. The test id follows the
  `TEST_IDS` convention (`cypress/support/testIds.ts`), and its accessor goes in
  `cypress/support/pages/createSessionPage.ts`.
- **The request.**
  - `forward_ssh_agent` is refused by the daemon without a `target` (`INVALID_ARGUMENT`, proto `:946`),
    so the builder sends it only together with `target`.
  - The choice is cleared whenever the selected host stops being that derived host, like the tmux
    clear effect at `useCreateSessionPlacement.ts:165-167`.
  - It is never remembered (operator's choice).
- **The refusal text.**
  - The form shows `err.message` (`useCreateSessionSubmit.ts:121-128`), which connect-es renders as
    `[failed_precondition] …`.
  - Other parts of the package use `rpcFailureText` (`tddy-client-web/src/rpcFailure.ts:28-36`),
    which strips the code.
  - `CreateSessionActions.tsx:45-49` renders it in a `<p>` with no `role="alert"` and no line breaks.
    Node 1's refusal names the target, git host, key and the fixes, one of which is the exact label
    `Forward my SSH agent` (`target_git_key.rs` unit test).
- **Parity.**
  - `createSessionRequestParity.cy.ts` requires every form key to be offered by the tool, checked
    against the fixture `cypress/support/fixtures/start-session-tool-fields.json`.
  - That fixture is kept exact by `tddy-tool-engine/tests/start_session_args_parity.rs:125-146`. It
    gains `forward_ssh_agent` when node 1's green offers it in the schema.
  - So this node's parity extension (target + forwarding set) is a **behaviour need** on node 1.
- **Storybook.**
  - Stories live in `packages/tddy-storybook/src/tddy-session-create-web/` (`OrchestratorComposer`,
    `BranchConflictDialog`). Each is imported from the package root, so the new component must be
    exported from `src/index.ts`.
  - `storiesRender.test.tsx` renders every exported story under bun + happy-dom.
    `storyPlacement.test.ts` keeps stories in `tddy-storybook`.
  - No e2e runs create-session stories.
- **Test doubles.**
  - `cy.mountWithClients(<CreateSessionPane …/>, backend, { clients: aClientsPortDouble(backend, { daemons: HOSTS }) })`,
    with an SSH-derived host as in `CreateSessionDerivedHostAcceptance.cy.tsx:46-56,88-108`.
  - A refusal is `backend.failWith(SessionService.method.startSession, Code.FailedPrecondition, msg)`.
    The unary-backed stream (`cypress/support/component.ts:48-55`) turns it into the stream's error.

## Exploration 1 — whole work (copied from node 1's discovery)

See node 1's `2026-12-03-target-key-check-initial-discovery.md` on #1102
(`fix/remote-session-ssh-key-resolution`). This node inherits it through its base branch. Its
Exploration 2 already mapped the New-session UI surface: the host picker, placement, form state,
request builder, the tmux toggle template, and the passphrase slot.

## Exploration 2 — Explore agent: the New-session form surface for the checkbox

### Sequence

1. `git status/log`; `ls` of `packages/tddy-session-create-web/{src,cypress/*,docs}` and
   `packages/tddy-storybook/src/tddy-session-create-web`.
2. `grep -rln withWorkQueue|with_work_queue`; `find buf*.yaml`; `find session_pb*`.
3. `packages/tddy-client-web/buf.gen.yaml`, `buf.yaml`, `packages/tddy-service/buf.gen.yaml`,
   `git ls-files .../gen`, the `generate` scripts.
4. `scripts/generated-code.sh`, `scripts/generated-code.manifest`, `session.proto:920-950`,
   `session_pb.ts:2350-2380`, `grep forwardSshAgent`, `.github/workflows/ci.yml:860-925`.
5. `git show --stat e9b1e4ac9`; `git log -- session_pb.ts`.
6. `CreateSessionRunInTmuxToggle.tsx`, `CreateSessionWorkQueueToggle.tsx`, `CreateSessionPane.tsx`,
   `CreateSessionActions.tsx`.
7. `useCreateSessionPaneState.tsx`, `useCreateSessionPlacement.ts`, `CreateSessionCliFields.tsx`.
8. `createSessionRequest.ts`, `CreateSessionLaunchFields.tsx`, `useDerivedHostSelection.ts`.
9. `CreateSessionRunInTmuxAcceptance.cy.tsx`, `CreateSessionDerivedHostAcceptance.cy.tsx`,
   `CreateSessionCoderHostAcceptance.cy.tsx`.
10. `grep startSessionStreamed`; `hooks/useSessionAttachments.ts:100-140,370-450`.
11. `tddy-connectrpc-testkit/src/backend.ts`; `cypress/support/component.ts`, `mounts.tsx`.
12. `useCreateSessionSubmit.ts`.
13. `grep create-session-error|failWith|FailedPrecondition|ConnectError` over cypress + src; the error
    assertions in `CreateSessionAttachmentProgress.cy.tsx:204-232`, `CreateSessionStartProgress.cy.tsx:265-281`,
    `CreateSessionPane.cy.tsx:423-438`.
14. `cypress/support/testIds.ts`; `cypress/support/pages/createSessionPage.ts`.
15. `CreateSessionHostField.tsx`; the other users of the host field.
16. `tddy-client-web/src/ports/clients.tsx:24-42` (`DaemonHost.parent`/`target`);
    `hostDirectory/{types,daemonHost,derivedSource}.ts`.
17. `createSessionRequestParity.cy.ts`; the fixture; `tddy-tool-engine/tests/start_session_args_parity.rs`;
    `start_session_args.rs:50-75`; `start_session_args/schema.rs:160-215`.
18. Node 1's changeset (boundaries, fixture ownership).
19. `packages/tddy-agent-launch/src/target_git_key.rs` and its acceptance test: the refusal text contract.
20. `packages/tddy-storybook/{src/storyPlacement.test.ts,src/storiesRender.test.tsx,.storybook/main.ts,.storybook/preview.tsx,package.json,README.md}`
    and the create-session, SessionDrawer, AccountsScreen and HostsScreen stories.
21. `tddy-client-web/src/testkit/index.tsx` (`withClients`, `aClientsPortDouble`, `DEFAULT_DAEMONS`);
    `StartPassphrasePrompt.tsx`; `src/index.ts`; `package.json`; `src/packageBoundary.test.ts`.
22. `ls */cypress/e2e`; `packages/tddy-web/cypress/e2e/storybook.cy.ts`.
23. `docs/ft/web/create-session-package.md`; `packages/tddy-session-create-web/docs/`; the PRD.
24. `tddy-client-web/src/rpcFailure.ts`; `tddy-ui-web/src/inline-error.tsx`; `useProjectHomeStartSubmit.ts`.

### Findings (as reported)

**a. Generated TS.**
- Both `session_pb.ts` files end `StartSessionRequest` at `withWorkQueue` (line 2370). The embedded
  descriptor `file_session` lacked field 52.
- `"./gen/*": "./src/gen/*.ts"`: nothing is generated at build time.
- Regenerate with `scripts/generated-code.sh write packages/tddy-client-web packages/tddy-rust-typescript-tests`.
  This needs `node_modules`. It was done on #1102 in `3f9354d14`.
- `docs/dev/guides/ci.md:270-275` still names `packages/tddy-web/src/gen`; the manifest names `tddy-client-web`.

**b. The toggle template.**
- `CreateSessionRunInTmuxToggle`: props `runInTmux`, `setRunInTmux`, `unavailable`; test id
  `create-session-tmux-toggle` (`TEST_IDS.createSessionTmuxToggle`, `testIds.ts:82`).
  - Its "unavailable" rule is at `useCreateSessionPlacement.ts:161`, with the clear effect at `:165-167`.
  - It is built in `useCreateSessionPaneState.tsx:394-400` and rendered by
    `CreateSessionCliFields.tsx:205`, for CLI agents only.
- `useWorkQueueToggle()` (`CreateSessionWorkQueueToggle.tsx:33-41`) returns `{ withWorkQueue, workQueueToggle }`.
- Spec shape (`CreateSessionRunInTmuxAcceptance.cy.tsx`):
  - `aCreateSessionBackend()` (21-42) and `mountCreatePane(backend)` (44-57).
  - Given/When/Then, asserting on `backend.callsTo(SessionService.method.startSession)[0]`.

**c. Start failure today.**
- The form starts over `streamStartSession` (`useSessionAttachments.ts:398`). A unary stub answers it
  through the unary-backed stream (`component.ts:51-55`).
- An error reaches `useCreateSessionSubmit.ts:121-128` → `setError(err.message)` →
  `CreateSessionActions.tsx:45-49`, test id `create-session-error`, page object `createSessionPage.error()` (`:427`).
- `ConnectError.message` reads `"[failed_precondition] <raw>"`. Existing assertions use
  `contain.text`: `CreateSessionAttachmentProgress.cy.tsx:230-232` and
  `CreateSessionStartProgress.cy.tsx:281`.

**d. Storybook.**
- There is no story for `CreateSessionPane`, `CreateSessionHostField` or any toggle.
- Stories are presentational, or use client doubles. They render inside the global decorator
  (`.storybook/preview.tsx:17-40`), which wraps `withClients(…, anInMemoryRpcBackend())` with default
  daemons `[{instanceId:"host-a"}]`.
- A pane story would need its own `withClients` with derived hosts, plus a `StartPassphraseProvider`.
- The rules: stories only in `tddy-storybook` (git-tracked), at least one story per component
  package, and every exported story renders (`storiesRender.test.tsx`). Imports come only from the
  package root.
  `CreateSessionRunInTmuxToggle` / `CreateSessionWorkQueueToggle` are not exported today.

**e. testIds and parity.**
- Static ids are camelCase keys with `create-session-…` values and a JSDoc. Dynamic ids are functions.
- `aFormWithEveryOptionSet` (`createSessionRequestParity.cy.ts:37-76`) sets no `target`.
- `target` is emitted only when set (`createSessionRequest.ts:164`).
- The fixture lists `target`, `run_in_tmux` and `with_work_queue`, but not yet `forward_ssh_agent`.
  The Rust test keeps it exactly equal to `offered_start_fields()`.

**f. Detecting a derived host.**
- Use `sessionTarget !== undefined` from `useCreateSessionPlacement` (`:81`, set only when
  `selectedHostEntry?.parent`).
- `DaemonHost` (`tddy-client-web/src/ports/clients.tsx:24-42`) has `parent?` and `target?: SessionTarget`.
- `buildOrchestratorStartRequest` (`:242-254`) and `buildProjectHomeStartSpec` (`:314-316`) drop `target`.

**g. Docs.**
- `docs/ft/web/create-session-package.md`: `## Behaviour` 16-37 (work-queue bullet 23-26,
  derived-host bullet 27-29); `## Acceptance criteria` 39-50.
- The package docs are `packages/tddy-session-create-web/docs/{README.md,start-progress.md,start-passphrase-prompt.md,create-session-provider.md,changesets/}`.
  The README links a `code-issues/` directory that does not exist.
