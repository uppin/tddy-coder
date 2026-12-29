# tddy-session-create-web documentation

The create-session flow: `CreateSessionPane`, `CreateSessionDialog`, `ProjectHomeSetupPane`, every field
and section, their hooks, the request builder (`buildStartSessionRequest`, `buildProjectHomeStartSpec`),
codebase placement, attachment staging (`attachments/`) and start progress. `tddy-web` mounts it; it
imports nothing from `tddy-web` or `livekit-client` (`src/packageBoundary.test.ts`).

- **Orchestrator composer**: `OrchestratorComposer` — the centred prompt box a project header's "+" opens, with model, effort, provider account, host (`CreateSessionHostField`) and attachments; `buildOrchestratorComposerRequest` sends `session_role: orchestrator` with no placement fields. Product: [Session drawer § Orchestrator composer](../../../docs/ft/web/session-drawer.md#orchestrator-composer)
- **Project orchestrator defaults**: `ProjectSettingsPane` lets operators configure per-host orchestrator defaults (`sessionType` agent selector when more than one `project_home_main` agent is served, plus model, effort and provider account; changing agent clears incompatible model/effort/provider selections). `useNewSessionModalCatalog` resolves the initial Orchestrator `sessionType` through `resolveOrchestratorSessionType`, honoring the saved `sessionType` when served on the chosen host and falling back to the first `project_home_main` agent otherwise.
- **Name field**: `CreateSessionNameField` (`create-session-name-input`), the session's optional name; `buildStartSessionRequest` and the orchestrator request send it trimmed as `display_name`, never for a `tddy_coder` session type, whose field is hidden (as on the main variant)
- **Provider field (vendor or provider account for a CLI session)**: [create-session-provider.md](create-session-provider.md)
- **Start progress, cancelling a start, keep-alive events**: [start-progress.md](start-progress.md)
- **Passphrase prompt while a start clones (a slot the host application fills)**: [start-passphrase-prompt.md](start-passphrase-prompt.md)
- **Changeset history**: [changesets/](changesets/)
- **Open code issues**: [code-issues/](code-issues/)

## What it consumes

- `tddy-client-web` — generated clients, `useDaemonClient` / `useHostClient` / `useHostFanOut`, the host
  connection status, `rpcFailureText`, `fileUploadChunks`, `safeTestIdPart`.
- `tddy-ui-web` — primitives and `WorktreeFileTree`.
- From the host application: a `StartPassphraseProvider` above every create-session surface.

## Tests

`bun test src` (helpers, the boundary rule, the passphrase slot) and `bun run cypress:component` — the
component specs mount with `cy.mountWithClients` and per-host in-memory backends (`cypress/support/mounts.tsx`).
CI: `.github/workflows/bazel-web.yml` (`Web lint` typechecks it; `Web tests` and its shards run its suites).
