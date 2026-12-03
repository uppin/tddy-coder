# Initial Discovery: NewSessionModal (n34 — one launcher for four session kinds)

**Changeset**: [2026-12-03-new-session-modal.md](./2026-12-03-new-session-modal.md)
**Date**: 2026-12-03
**Passes**: 3

## Combined Conclusions

1. **Two start surfaces exist and neither has a design-review story baseline.** `/sessions/new`
   renders `CreateSessionPane` (`tddy-session-web/src/SessionMainPane.tsx:275`, no `initialValues`
   passed — there is no pre-fill path from a route). `/sessions/project/:projectId/new` renders
   `OrchestratorComposer` in the drawer's detail pane (`tddy-session-web/src/SessionsDrawerDetailPane.tsx:66`).
   The work-queue "Start session" uses `CreateSessionDialog` (hand-rolled overlay, no shadcn Dialog).
   Storybook had one composer story (`Empty`) that mounted against the preview's empty in-memory
   backend — no agents, Send permanently disabled — and **no** New-session form story at all.
   Refreshed in this branch: `tddy-storybook/src/tddy-session-create-web/{CreateSessionPane,OrchestratorComposer}.stories.tsx`
   over a spec-mirrored daemon fixture (`fixtures/daemonWorld.tsx`).
2. **The composer's session type is not a control.** `orchestratorSessionTypeFor`
   (`tddy-session-create-web/src/orchestratorStartRequest.ts`) takes the first served agent that
   declares `project_home_main`. Only `specs/claude.yaml:55` declares it.
3. **Orchestrators are read-only by tool list, so only Claude Code can be one.** The daemon applies
   `refuse_a_type_main_cannot_run` + `refuse_a_role_the_agent_cannot_hold`
   (`tddy-agent-launch/.../cli_agent_steps/conversation.rs:293-305`); codex/cursor specs declare
   `tool_allow: unsupported`, so they cannot be held read-only and are refused FAILED_PRECONDITION.
   `session_role: orchestrator` *is* accepted from a person (`harness_profile_request.rs:170-185`,
   `orchestrator_start.rs:32-47`) — the proto comment on field 43 is stale.
4. **Orchestrators and home sessions each own a detached read-only checkout** at
   `<repo>/.worktrees/<project_id>/homes/<session_id>` (#1078; `cli_session_worktree.rs:65-72,159-200`,
   `tddy-worktree-service/src/home_worktree.rs`). Read-only = `--allowedTools` project-home catalog
   at spawn + the daemon's exec-tool role guard (`tddy-daemon-rpc/src/exec_tool/role_guard.rs:29-65`).
5. **The project's primary checkout is unguarded.** `work_on_selected_branch` reuses any registered
   worktree on that branch — the primary checkout included — and, failing that, any `/.worktrees/`
   checkout whose HEAD equals the tip, which can be a detached home (`tddy-session-worktree/src/worktree.rs:308-323`;
   `tddy-git/src/worktree.rs:173-223`). CLI sessions also accept any `repo_path` as-is
   (`cli_session_worktree.rs:126-151`). The only branch check, `owned_branch_conflict`, runs for
   `new_branch_from_base` + `on_branch_conflict=reject` only.
6. **A `workspace` (no-agent) session always cuts a new worktree in a registered project**
   (`tddy-session-split/src/workspace_session.rs:95-154`; `BranchIntentPolicy::workspace()`,
   `tddy-worktree-service/src/branch_intent.rs:80-154`). It has no `repo_path` input. `target` is
   accepted (not refused by `refuse_a_target_combination`, `start_request_checks.rs:66-112`) and
   **silently ignored**; `run_in_tmux` is ignored for non-agent types.
7. **Bash and tmux exist only as terminal-tab kinds.** `StartTerminalSession` kinds `bash`, `tmux`,
   `tmux-new`; a tab runs on a session's target only with `wrappers: [target]`
   (`tddy-terminal-rpc/src/service/ports/terminal_kind.rs:36-58`). Tab cwd: the live main's
   worktree, else the recorded worktree (`svc_terminal_ports.rs:432-440`).
8. **The agent ↔ model pairing rule (AGENTS.md § Agents and models, #1101) is enforced nowhere in
   code.** Start checks only that a model is present (`start_request_checks.rs:182-196`). `cursor.yaml`
   defaults to `composer-2.5` and curates Composer + `gpt-5.3-codex` + a Claude model; its served
   list is `agent --list-models`, unfiltered (`tddy-agent-backend/src/adapters/cursor_models.rs`).
   Claude's and Codex's curated lists already comply.
9. **`forward_ssh_agent` is not on master** — it is #1102 (proto/daemon) and #1103 (web toggle,
   `CreateSessionForwardAgentToggle.tsx`), both open drafts.

## Exploration 1 — web surfaces (parent, Grep/Read)

**Sequence**
1. `git grep -il "new orchestrator" -- 'packages/*.tsx' 'packages/*.ts'` — locate the composer.
2. Read `tddy-session-create-web/src/{OrchestratorComposer.tsx,orchestratorDefaults.ts,orchestratorStartRequest.ts}`.
3. `git ls-files | grep -i "\.stories\."` — session-related stories: only `BranchConflictDialog`,
   `OrchestratorComposer` (create-web), `SessionConnectionOverlay`, `SessionDrawer`, `SessionNameEditor`.
4. Read `tddy-storybook/{README.md,.storybook/preview.tsx,src/storiesRender.test.tsx,src/storyPlacement.test.ts}`,
   `src/tddy-session-create-web/OrchestratorComposer.stories.tsx`, `src/tddy-session-web/SessionDrawer.stories.tsx`.
5. Read `tddy-session-create-web/cypress/support/rpc/orchestratorComposerBackend.tsx`,
   `cypress/support/servedAgents.ts`, `cypress/support/pages/orchestratorComposerPage.ts`,
   `cypress/component/OrchestratorComposerAcceptance.cy.tsx`, `cypress/component/CreateSessionPane.cy.tsx` (head).
6. Read `CreateSessionPane.tsx`, `createSessionPaneProps.ts`, `CreateSessionTypeToggle.tsx`,
   `projectHomeSessionTypes.ts`, `cliHarnessOptions.ts`, `useCreateSessionOrchestrator.tsx`,
   `useDerivedHostSelection.ts`, `CreateSessionDialog.tsx`, `src/index.ts`.
7. Read `tddy-session-web/src/{SessionsDrawerDetailPane.tsx,SessionMainPane.tsx:255-300}`,
   `tddy-client-web/src/appRoutes.ts` (route helpers), `tddy-client-web/src/ports/clients.tsx` (`DaemonHost`).
8. `awk '/^message StartSessionRequest/,/^}/' packages/tddy-service/proto/session.proto`, plus
   `SessionTarget`/`SshTarget`/`CoderTarget`.

**Findings**
- `OrchestratorComposer` (274 lines): clients via `useDaemonClient`; controls = model
  (`CreateSessionModelField`), effort (`useCreateSessionEffort`), provider (`CreateSessionProviderField`),
  host (`CreateSessionHostField`), attachments (`CreateSessionAttachmentsSection`). Saved defaults
  (`orchestratorDefaultsFor`) pre-fill model/effort/provider per project per host. Start via
  `useOrchestratorComposerStart` → unary `startSession`. Test ids `sessions-project-composer-*`.
- `CreateSessionPane` (369 lines) + `useCreateSessionPaneState` (494 lines): type toggle from served
  `session_types` (`sessionTypeOptions`), `NO_AGENT_SESSION_TYPE = "workspace"`, `BASH_KIND`,
  `TMUX_KIND`, `TMUX_NEW_KIND`, `AGENT_CLI_LAUNCH`, `TDDY_CODER_LAUNCH`. Orchestrator switch offered
  only for `project_home_main` agents. Main variant via `projectHome` prop.
- Derived hosts are `DaemonHost` entries with `parent` + `target` (ssh `config_host` / coder
  `account_id, owner, workspace, agent`); `useDerivedHostSelection` maps the chosen host to its parent.
- `SessionMainPane` mounts `CreateSessionPane` with no `initialValues`: a "More options" hand-off
  needs a new pre-fill path.
- Story harness: `withClients(element, backend, { clients: aClientsPortDouble(backend, { daemons, selectedInstanceId }) })`
  nests over the preview's default world; `storiesRender.test.tsx` renders every story synchronously.

## Exploration 2 — agent specs vs fixture (parent, Grep/Read)

**Sequence**
1. `ls packages/tddy-coding-agent-specs/specs` — claude, claude-acp, codex, codex-acp, cursor, muse, opencode, oz, warp, agent-env.
2. `grep -n -A12 -E "capabilities|default_model|models|session_type|effort|placements"` over claude/cursor/codex.yaml.

**Findings**
- claude.yaml: label "Claude Code", capabilities incl. `project_home_main`, effort
  `[low, medium, high, xhigh, max]`, curated models opus/fable/sonnet/haiku + pinned Claude 5 ids.
- codex.yaml: label "Codex", capabilities `[]`, curated `[gpt-5.3-codex]`, placements `[host]`.
- cursor.yaml: label "Cursor", default `composer-2.5`, curated Composer 2.5 / GPT-5.3 Codex /
  Claude 4.6 Sonnet (thinking), `list_command: [{binary}, --list-models]`, adapter `cursor-models`.
  GLM appears only in a comment (`glm-5p3-flash-high` seen reported by hooks).
- `cypress/support/servedAgents.ts` labels agents by id only ("Claude", "Cursor"); the specs' labels
  are "Claude Code" / "Codex" / "Cursor".

## Exploration 3 — daemon facts (Explore agent)

**Sequence** (agent): grep over `tddy-session-split`, `tddy-agent-launch`, `tddy-tool-engine`,
`tddy-daemon-rpc`, `tddy-worktree-service`, `tddy-session-worktree`, `tddy-git`,
`tddy-terminal-rpc`, `tddy-coding-agent-specs`, `tddy-tools/src/list_models.rs`,
`tddy-agent-backend/src/adapters/cursor_models.rs`; reads of the files cited below.

**Findings** (file:line as reported)
- Workspace placement: `workspace_session.rs:95-99` refuses empty `project_id`; `:102-104` resolves
  repo; `:144-154` cuts the worktree. Dispatch `svc_start_session_core.rs:294-424`,
  `workspace_branch_start.rs:69-85`. Branch policy `branch_intent.rs:80-86` (refuses blank
  `new_branch_name`), `:150-154` (empty intent → `workspace/<8-char id>`), `:135-146`
  (`work_on_selected_branch` accepted).
- Target: `start_request_checks.rs:66-112` refuses target only with sandbox / managed_codebase /
  split / `ssh_config_host`; workspace path never reads `req.target`.
- `run_in_tmux`: `start_request_checks.rs:135-139` — only spec-declared session types.
- Tabs: `terminal_kind.rs:36-41,229` (`TargetShell` needs `wrappers:[target]`), `:47-54`
  (`TargetTmux` / `TargetTmuxNew`), `:58` (`TargetTmuxAgent`). cwd `svc_terminal_ports.rs:432-440`;
  target with no live main → session dir on this host (`target_tabs.rs:70-77`).
- Project home: `svc_ensure_project_home.rs:171-185`; `harness_profile_request.rs:144-185`;
  `project_home_start_spec.rs:21-143` (`on_home_worktree`, `refuse_what_main_cannot_honour`,
  `refuse_a_type_main_cannot_run`); read-only `project_home_launch.rs:52-101`,
  `tddy-tool-engine/src/read_only.rs:46`, `role_guard.rs:29-65`.
- Orchestrator: `orchestrator_start.rs:69-93` (`place_an_orchestrator`; own home; refuses sandbox
  and off-home placements incl. target; forwards unplaced to another daemon), `:100-175` (legacy
  shared-home migration).
- Models: `tddy-tools/src/list_models.rs:64-110`; `tddy-daemon-rpc/src/catalog/ports.rs:205-221`.
- `forward_ssh_agent`: absent from every .rs/.proto/.ts/.tsx on this branch.
