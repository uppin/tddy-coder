# Create-session package (`tddy-session-create-web`)

**Package:** `packages/tddy-session-create-web`
**Applies to:** every surface that starts a session — the drawer's create pane, the PR-stack screen's
Start-session dialog, project-home setup
**Added:** 2026-11-07 (#web-split 7/17, PR #844)

## Overview

The create-session experience is one package: the form, its fields and sections, the request it
sends, attachment staging and the hand-off of a streamed start to its Progress tab. It reaches daemons only through
`tddy-client-web` and renders with `tddy-ui-web`; it does not depend on the web app or on LiveKit.
The web app mounts it and supplies the one thing it cannot own: the Hosts screen's passphrase dialog,
shown while a start clones over SSH.

## Behaviour

- Every create-session behaviour, field and request is as before
  ([session-agent-catalog-fan-out.md](session-agent-catalog-fan-out.md),
  [tool-session-model-selection.md](tool-session-model-selection.md),
  [web-workspace-setup.md](web-workspace-setup.md)).
- A start that asks for a key passphrase shows the Hosts screen's dialog over the form, as before. A start whose vault is locked shows it too — "Unlock the credential vault on <daemon>" — answered through the serving daemon's prompt store.
- A **"With work queue"** checkbox (`create-session-with-work-queue`, unchecked by default) starts
  the session owning an empty work queue (`StartSessionRequest.with_work_queue`). A queue is created
  only at start, so a session started without it has none — and no work queue sidebar
  ([session-drawer.md § Work queue sidebar](session-drawer.md#work-queue-sidebar)).
- The Host field groups the hosts a daemon reaches through a remote shell (its SSH config aliases
  and its Coder workspaces) under that daemon. Choosing one starts the session on the parent daemon with the derived host as
  its target, and the form says that permission prompts are answered in the terminal.
- A derived host that cannot be used — a Coder workspace that is not running, or one on a daemon
  without the `coder` CLI — is shown with its reason and cannot be chosen. The web reads this from
  a non-empty unusable reason, so a host carrying no reason stays choosable.
- Each daemon's derived hosts are listed on their own: one daemon that never answers withholds
  only its own hosts, an earlier answer is kept until a newer one arrives, and a daemon is asked
  again when it connects, when a Coder account is connected and when the vault is unlocked. A
  daemon whose listing failed says so beside the Host field — "Could not list the hosts <parent>
  reaches: <reason>" — while its own daemon entry stays offered.
- A derived host's session offers **"Forward my SSH agent"** (`create-session-forward-ssh-agent`):
  unchecked every time and never remembered, since a forwarded agent lives only as long as the
  connection that carries it. Ticking it sends `StartSessionRequest.forward_ssh_agent = true`
  together with the start's `target` — never without one — and the form warns that git over SSH in
  that session stops working when this computer sleeps or disconnects. Choosing another host
  clears the choice. The daemon's own host, an orchestrator start and a project-home start offer
  no forwarding control.
- A start the daemon refuses shows its reason as plain text — announced as an alert, its line
  breaks kept, without the RPC code prefix — so a multi-line refusal (the target key check names
  the target, the key and the fixes) reads as it was written.
- The form accepts `initialValues`: what NewSessionModal's **More options** hands over
  (`SessionMainPaneCreateInitialValues`). Opened any other way, the form is unchanged.

## The create pane and the PR-stack dialog

The drawer's create pane (`CreateSessionPane`, at `/sessions/new`) and the PR-stack **Start
session** dialog (`CreateSessionDialog`, hosting the same pane) stream their start through the
hand-off store: on `started` the pane leaves for the start's Progress tab and the dialog closes,
the start's row appears in the list, and the store keeps reading the stream. The pane shows no
step list or start Cancel and raises no branch-conflict or missing-tmux prompt after `started`;
the tab offers the cancel, the three branch-conflict choices and **Start without tmux**. A
refusal before the task keeps the form open with the reason. The dialog's `onCreated(sessionId)`
runs once the handed-off start succeeds, so a PR-stack start binds its work item to the session
once it exists. Per-attachment materialising progress after `started` is shown in the tab for
the handing browser.

## New session modal

The project header's **"+"** opens **NewSessionModal** (`packages/tddy-session-create-web/src/`),
a dialog mounted over the drawer, that starts any of four kinds of session from one prompt box:

| Kind | What it starts | Placement |
|---|---|---|
| **Coding** | A coding-agent CLI session with any served agent, model and provider | A new branch of the project, on a daemon or a target |
| **Orchestrator** | An orchestrator (`session_role: orchestrator`) | Its own read-only home checkout, as before |
| **Main checkout** | A coding-agent CLI session, **writable** | The project's primary checkout, held by one live session at a time |
| **Shell** | A `workspace` session (no agent), with a Bash or tmux tab open | The home directory, a new worktree or an existing worktree, on a daemon or a target |

- **Dialog.** `role="dialog"`, `aria-modal`, a "New session" heading, a **Close** button; Escape
  and the backdrop close it. The screen returns to the route the modal opened over. The modal
  streams its start (`StreamStartSession`) and closes as soon as the host names the start's task:
  the start's row appears in the list and its Progress tab opens, and a screen-level hand-off
  store keeps reading the stream after the modal has closed. A refusal before the task keeps the
  modal open with the reason under the box. A Shell start opens its terminal tab once its session
  is ready; a tab that fails to open leaves the session started, with the reason as a notice on
  the screen. A Coding start that names a branch sends `onBranchConflict: "reject"`, so a taken
  branch is refused with its conflict instead of silently renamed; the Progress tab then offers
  the create pane's three choices — switch to the session that owns the branch, add another agent
  on this branch, or use a different branch name — and a start refused for missing tmux offers
  **Start without tmux** there. Each choice is a new handed-off start with its own Progress tab.
- **Kind picker** (`new-session-modal-kind-<kind>`), Coding · Orchestrator · Main checkout · Shell,
  preselects the kind last started from the modal in this browser (`localStorage`, key
  `tddy.newSessionModal.kind`, read and written through a try/catch-guarded
  `readLastUsedKind`/`rememberLastUsedKind`); on first use, or when storage is unreadable, it
  preselects **Orchestrator**. A kind the chosen host cannot serve is disabled with the reason on
  its button — no served agent declares `project_home_main`, the project has no primary checkout on
  this host, or the host is a target.
- **Shared controls.** The prompt box, attachments and host sit above the kind's own fields. The
  prompt box is the first prompt for an agent kind; Shell has none. Enter, or **Start**, starts the
  session; a refusal is shown under the box (`new-session-modal-error`) with the daemon's reason,
  and every value is kept.
- **Coding** (`NewSessionModalCodingFields`): every served coding-agent CLI as the agent
  (`new-session-modal-agent-select`), a roster-filtered **model**, the agent's **effort** levels,
  a **provider** account, daemons and derived hosts as the host, an optional **branch name**
  (`new-session-modal-branch-input`; blank means the daemon generates one), attachments, and
  **More options**. The start always sends `new_branch_from_base` from the project's default base.
- **Orchestrator:** only the agents that declare `project_home_main` are offered; any other served
  agent is listed disabled with its reason ("cannot be held read-only",
  `new-session-modal-agent-reason-<sessionType>`). The initial agent (`session_type`), model,
  effort and provider pre-fill from the project's saved orchestrator defaults for the chosen host
  (`resolveOrchestratorSessionType` picks the saved `session_type` when the host serves it,
  falling back to the first capable agent; switching agents or falling back does not apply
  model/effort/provider defaults saved for another agent); a change made here is for this start
  only. Host offers daemons only, because an orchestrator refuses a target. The request is
  `buildOrchestratorComposerRequest` plus the chosen agent's session type.
- **Main checkout:** agent, model, effort and provider as Coding; daemons only, since the primary
  checkout lives on a daemon. The start sends `repo_path` set to the project's `main_repo_path` on
  that host plus the project, and no branch fields. When another live agent session holds the
  checkout, the daemon's refusal names that session.
- **Shell** (`NewSessionModalShellFields`): daemons and derived hosts; a **directory** —
  **Home directory** (the default), **New worktree** (optional branch name) or **Existing
  worktree** (from `ListWorktreesForProject`, daemon-only); a **terminal** — **Bash** or **tmux**
  (a new tmux session, optional name). It starts a `workspace` session, then opens the terminal tab
  on it: kind `""` or `tmux-new`, with wrappers `[target]` on a derived host.
- **Model roster** (`modelRoster.ts`): the modal alone applies the harness ↔ model pairing —
  see [Models and agents](models-and-agents.md#the-modals-roster). The daemon serves and accepts
  any model; the roster is the modal's alone by decision
  (see the daemon-side roster TODO in `docs/dev/todo/`).
- **More options** (Coding only, `new-session-modal-more-options`) opens `/sessions/new`
  pre-filled with the modal's Coding values (`moreOptionsValues`): session type, project, host,
  model, effort, prompt, `new_branch_from_base` and the branch name. Attachments are not carried
  over, and the link says so.

Implementation: `NewSessionModal.tsx`, `NewSessionModalKindPicker.tsx`,
`NewSessionModalCodingFields.tsx`, `NewSessionModalShellFields.tsx`,
`NewSessionModalAgentField.tsx`, `modelRoster.ts`, `newSessionModalRequest.ts` (one request
builder per kind, plus `shellTerminalRequest` and `moreOptionsValues`),
`useNewSessionModalStart.ts` (the streamed start and the Shell tab follow-up),
`handedOffStarts.tsx` (the hand-off store: `HandedOffStartsProvider`, `useHandOffStart`,
`useHandedOffStart`, `useRetryHandedOffStart`), `lib/startRefusals.ts`, `useNewSessionModalCatalog.ts`,
`lastUsedKind.ts`.

## Acceptance criteria

- [x] Create-session lives in `tddy-session-create-web` and imports nothing from `tddy-web` or LiveKit (rule test).
- [x] Its specs pass from the package's own Cypress config and PR check.
- [x] `tddy-web` renders it unchanged (its drawer and PR-stack start-session specs pass).
- [x] A derived host is offered under its parent daemon, and starting on it sends the parent as
      `daemon_instance_id` with the derived host's target (`CreateSessionDerivedHostAcceptance`).
- [x] A Coder workspace is offered the same way with its Coder target, and a stopped workspace
      cannot be chosen (`CreateSessionCoderHostAcceptance`).
- [x] A parent's listing failure is shown beside the Host field and the daemon stays offered
      (`CreateSessionDerivedHostAcceptance`).
- [x] Checking "With work queue" starts the session with a queue (`CreateSessionWorkQueueOptionAcceptance`).
- [x] "Forward my SSH agent" is offered unchecked once a derived host is chosen, and is not offered
      on the daemon's own host (`CreateSessionForwardAgentAcceptance`).
- [x] A start with it ticked sends `forward_ssh_agent` together with the target; an unticked start
      does not (`CreateSessionForwardAgentAcceptance`, `CreateSessionRequestBuilder`).
- [x] The form warns while the choice is ticked, and choosing another host clears it
      (`CreateSessionForwardAgentAcceptance`).
- [x] A refused start shows the daemon's reason without the RPC code prefix, announced as an alert
      (`CreateSessionForwardAgentAcceptance`).
- [x] "+" opens NewSessionModal as a dialog with the last-used kind preselected (Orchestrator on
      first use); Close and Escape return to the drawer (`NewSessionModalAcceptance`).
- [x] Coding starts a CLI session with the chosen agent, model, effort, provider, host or target,
      branch name and attachments (`NewSessionModalKindsAcceptance`).
- [x] Orchestrator offers only `project_home_main` agents, lists the others disabled with a reason,
      and pre-fills saved defaults (including `session_type` when served on the host)
      (`NewSessionModalKindsAcceptance`).
- [x] Main checkout starts a writable session on the project's primary checkout, and shows the
      daemon's claim refusal naming the holder (`NewSessionModalKindsAcceptance`).
- [x] Shell starts a workspace session in the home directory, a new worktree or an existing
      worktree (on a daemon) or on a target, then opens a Bash or tmux tab on it
      (`NewSessionModalShellAcceptance`).
- [x] The modal offers Claude models only to claude-cli, `gpt-*` only to codex-cli, and `glm-*`
      plus `glm-5p3-flash` only to cursor-cli; Composer appears only after **Use Composer** is
      ticked; unrostered harnesses keep their served models (`NewSessionModalRosterAcceptance`).
- [x] More options opens `/sessions/new` pre-filled with the Coding values
      (`SessionMainPaneCreateInitialValues`).

Technical reference: [packages/tddy-session-create-web/docs/README.md](../../../packages/tddy-session-create-web/docs/README.md).
