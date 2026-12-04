# 2026-12-04 — NewSessionModal, one launcher for four session kinds

**Type:** Feature

The project header's **"+"** opens **NewSessionModal** — a dialog with four session kinds: Coding
(any served agent, roster-filtered model, provider, branch, host or target), Orchestrator
(`project_home_main` agents only, saved defaults pre-filled), Main checkout (a writable agent
session on the project's primary checkout, guarded by a daemon claim) and Shell (a `workspace`
session in the home directory, a new worktree or an existing worktree, with a Bash or tmux tab).
The modal replaces `OrchestratorComposer`; `/sessions/new` stays and gains the **More options**
pre-fill. The modal applies the harness ↔ model pairing to the models it offers. The daemon learns
three new `workspace` placements (a target, an adopted `repo_path`, the home directory — field 53;
master's #1103 took field 52 for `forward_ssh_agent`) and refuses a second live agent session on a
project's primary checkout.

Feature documentation:
[Session drawer § New session modal](../../ft/web/session-drawer.md#new-session-modal),
[Create-session package § New session modal](../../ft/web/create-session-package.md#new-session-modal),
[Models and agents § The new-session modal's roster](../../ft/web/models-and-agents.md#the-new-session-modals-roster),
[Session terminal tabs](../../ft/web/session-terminal-tabs.md),
[Remote-codebase mode § Workspace placement](../../ft/daemon/remote-codebase-mode.md#workspace-placement),
[Project concept § The primary-checkout claim](../../ft/daemon/project-concept.md#the-primary-checkout-claim).

## Acceptance tests

- `tddy-session-lifecycle`: `workspace_session_placement_acceptance` (8) — home directory, adopted
  directory, no project, and the refusals naming their field; `remote_target_session_acceptance`
  (+4) — a workspace session on a target, its deletion, the target user's home, and the
  `repo_path`-with-target refusal; `primary_checkout_claim_acceptance` (4) — both refusals naming
  the holder, plus the release and own-worktree guards.
- `tddy-session-create-web`: four Cypress component specs (25) over the in-memory backend —
  dialog and kind memory, the kinds' requests, the roster, Shell and its tab; 31 `bun test` unit
  tests over `modelRoster`, `newSessionModalRequest` and `lastUsedKind`.
- `tddy-session-web`: `SessionMainPaneCreateInitialValues` (1) — the More-options hand-off.
- `tddy-storybook`: ten `NewSessionModal` stories — one per kind plus loading, no agents, error,
  refused and kind-disabled — rendered by `storiesRender.test.tsx`.

## Deferred and filed debt

- `docs/dev/todo/2026-12-03-daemon-side-model-roster.md` — the roster is the modal's alone; the
  daemon serves and accepts any model on any harness, and the other start surfaces stay unguarded.
- `docs/dev/todo/2026-12-03-new-session-modal-forward-agent-toggle.md` — the "Forward my SSH agent"
  toggle is #1103's; the modal's target hosts gain it after #1103 merges.
- `docs/dev/todo/2026-12-03-primary-checkout-claim-is-not-checked-on-resume.md` — resuming a
  stopped holder whose checkout another session took is not checked at resume.
- `docs/dev/todo/2026-12-03-work-on-selected-branch-can-reuse-a-home-worktree.md` — the claim is by
  canonical path; a home worktree reused by `HEAD` match is not covered.
- `docs/dev/todo/2026-11-24-cursor-model-list-lacks-tui-models.md` — answered here: the modal
  always offers `glm-5p3-flash` for cursor-cli; the daemon's served list is unchanged, so the entry
  stays open.

## Code-issue measurements at the wrap

- `packages/tddy-session-web/docs/code-issues/oversized-file-session-main-pane.md` — **closed**:
  `SessionMainPane.tsx` measured **504 → 488** production lines at the wrap (master slimmed it to
  486; n34 added the one forwarded `createInitialValues` prop, +2). Under the 500 budget, so the
  record is deleted with this entry.
- `packages/tddy-agent-launch/docs/code-issues/oversized-file-cli-session-worktree.md` — unchanged
  at **576** production lines (the `pub(crate)` on `remote_worktree_through`); still open.
- `packages/tddy-agent-launch/docs/code-issues/complexity-svc-start-session-core-start-session-core.md`
  — `start_session_on_request` **76 → 76** (the two new admission rules joined as one named call
  each), `start_here_body` **256 → 263** (the workspace placement routed through
  `workspace_placement::resolve`); still open.
- `packages/tddy-worktree-service/docs/code-issues/complexity-branch-intent-resolve-branch-workflow.md`
  — unchanged at **86** lines; the adoptive placements skip resolution entirely; still open.
- `docs/dev/todo/2026-12-04-sessions-drawer-screen-over-500-lines.md` — `SessionsDrawerScreen.tsx`
  grew **510 → 551** (the modal's screen-side state and handlers); the split is deferred by the
  operator's standing approval for files crossing the budget.
