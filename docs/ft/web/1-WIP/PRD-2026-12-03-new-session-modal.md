# NewSessionModal — one launcher for four session kinds - PRD

**Date**: 2026-12-03
**PRD Type**: Enhancement
**Status**: 🚧 In Progress
**Work item**: n34 — *generalize the "New orchestrator" screen into a unified new-session launcher*
**Changeset**: [2026-12-03-new-session-modal.md](../../../dev/1-WIP/2026-12-03-new-session-modal.md)

## Affected Features

- **Primary feature:** [Session drawer § Orchestrator composer](../session-drawer.md#orchestrator-composer).
  The composer becomes **NewSessionModal**, a dialog with four session kinds.
- **Related:** [Create-session package](../create-session-package.md). The modal reuses the form's
  field pieces. The `/sessions/new` form stays, and it gains a pre-fill hand-off.
- **Related:** [Models and agents](../models-and-agents.md). The modal applies the agent ↔ model
  pairing rule to the models it offers.
- **Related:** [Session terminal tabs](../session-terminal-tabs.md). A Shell session opens its
  Bash or tmux tab when it starts.
- **Related (daemon):** [Project concept](../../daemon/project-concept.md). Only one live agent
  session may work in a project's primary checkout at a time (the primary-checkout claim).
- **Related (daemon):** [Remote codebase mode § workspace session](../../daemon/remote-codebase-mode.md#remote-daemon-workspace-session).
  A `workspace` session can now run on a target, in an existing directory, or in the home
  directory.

## Summary

A project header's **"+"** opens **NewSessionModal**, a dialog. It starts any of four kinds of
session from one prompt box:

| Kind | What it starts | Placement |
|---|---|---|
| **Coding** | A coding-agent CLI session with any served agent, model and provider | A new branch of the project, on a daemon or a target (SSH alias / Coder workspace) |
| **Orchestrator** | An orchestrator (`session_role: orchestrator`) | Its own read-only home checkout, as today |
| **Main checkout** | A coding-agent CLI session, **writable** | The project's primary checkout, held by one live session at a time |
| **Shell** | A `workspace` session (no agent), with a Bash or tmux tab open | The home directory, a new worktree or an existing worktree, on a daemon or a target |

The modal offers a model only to a harness that runs it: Claude models in Claude Code, GPT models in
Codex, GLM in Cursor, and Composer only when chosen explicitly. The `/sessions/new` form stays.
The modal's **More options** link opens that form, pre-filled with what the modal holds.

## Background

The "+" opens the orchestrator composer today. The composer starts exactly one thing: an
orchestrator. Its session type is not a control (it is the first agent declaring
`project_home_main`), and so it cannot start the other sessions an operator reaches for from a
project:

- a plain coding session,
- a writable session on the project's own checkout,
- a shell.

Each of those needs the full New-session form (`/sessions/new`) or is impossible today:

- A shell is a terminal *tab* inside some other session.
- A `workspace` session always cuts a new worktree and ignores `target`.
- Nothing places a session in the home directory.

Meanwhile the primary checkout is reachable without any guard, through
`work_on_selected_branch = <main branch>` or a `repo_path`. Two agents can write the same checkout
and nothing says so.

Separately, AGENTS.md § *Agents and models* (#1101) fixes which models each harness runs. No start
surface applies that rule. Cursor's spec defaults to `composer-2.5` and lists GPT and Claude models.

## Proposed Changes

### What's Changing

**Web — NewSessionModal** (`tddy-session-create-web`; replaces `OrchestratorComposer`)

1. **A dialog.** It opens over the drawer: `role="dialog"`, `aria-modal`, a heading, a **Close**
   button, and Escape to close. The project "+" opens it at `#/sessions/project/<projectId>/new`
   (the route is unchanged). Closing it returns to the drawer's previous route. A started session
   is selected, as before.
2. **Kind picker:** Coding · Orchestrator · Main checkout · Shell, in that order. The modal
   preselects **the kind last started from it in this browser** (`localStorage`, key
   `tddy.newSessionModal.kind`). On first use, or when storage is unreadable, it preselects
   **Orchestrator**, so "+" first does what it did before. A kind that cannot be offered
   on the chosen host is disabled and states why. For example: no served agent declares
   `project_home_main`, the project has no primary checkout on this host, or the host is a target.
3. **Shared controls.** The prompt box, attachments and host sit above the kind's own fields.
   - The prompt box is the first prompt for an agent kind. Shell has no prompt box.
   - Enter, or **Start**, starts the session. A refusal is shown under the box with the daemon's
     reason, and every value is kept.
4. **Coding:**
   - **Agent:** every served coding-agent CLI (`agent_cli` launch kind).
   - **Model** (roster-filtered), **effort** (the agent's levels), **provider**.
   - **Host:** daemons and derived hosts. A derived host sends its `target`.
   - **Branch name:** blank means a generated name. The start always sends
     `new_branch_from_base` from the project's default base.
   - **Attachments**, and **More options**.
5. **Orchestrator:**
   - **Agent:** only the agents that declare `project_home_main`. Any other served agent is listed
     disabled with its reason ("cannot be held read-only").
   - **Model, effort, provider:** pre-filled from the project's saved orchestrator defaults for
     the chosen host. A change made here is for this start only.
   - **Host:** daemons only, because an orchestrator refuses a target.
   - **Attachments.**
   - The request is today's `buildOrchestratorComposerRequest`, plus the chosen agent's session type.
6. **Main checkout:**
   - **Agent, model, effort, provider:** as Coding.
   - **Host:** daemons only, since the primary checkout lives on a daemon.
   - The start sends `repo_path` set to the project's `main_repo_path` on that host, plus the
     project. It has no branch fields.
   - When another live agent session holds the checkout, the daemon's refusal names that session.
7. **Shell:**
   - **Host:** daemons and derived hosts.
   - **Directory:** **Home directory** (the default), **New worktree** (optional branch name), or
     **Existing worktree** (from `ListWorktreesForProject`). Existing worktree is daemon-only.
   - **Terminal:** **Bash** or **tmux** (a new tmux session, optional name).
   - It starts a `workspace` session, then opens the terminal tab on it: kind `""` or `tmux-new`,
     with wrappers `[target]` on a derived host.
   - If the tab fails to open, the session is still selected and the modal says the tab did not
     open, with the reason. It does not delete the session.
8. **Model roster** (the modal's own table; `modelRoster.ts`):
   - claude-cli offers the served models that are Claude models.
   - codex-cli offers the served `gpt-*` models.
   - cursor-cli offers the served `glm-*` models and **always** `glm-5p3-flash`, which is its
     default. `agent --list-models` omits it today: [2026-11-24 TODO](../../../dev/todo/2026-11-24-cursor-model-list-lacks-tui-models.md).
   - `composer-*` models appear only after the **Use Composer** checkbox is ticked, and that box is
     unchecked on every open.
   - A harness the roster does not name (muse, opencode, warp, oz) is offered with every model it
     serves, unfiltered.
9. **More options** (Coding only) opens `/sessions/new` pre-filled with:
   - session type, project, host,
   - model, effort and the prompt,
   - `new_branch_from_base` and the branch name.

   Attachments are not carried over. The link says so.

**Web — the `/sessions/new` form**

10. `SessionMainPane` passes `CreateSessionPane` the `initialValues` the drawer screen holds from a
    **More options** hand-off. Opened any other way, the form is unchanged.

**Daemon — `StartSession` for a `workspace` session**

11. **On a target.** `target` (ssh or coder) is honoured. The daemon cuts the worktree on the target
    as it does for a CLI target session. It records `target`, the remote `repo_path` and
    `owner_subject`. The refusals are the CLI ones: sandbox, `managed_codebase`, split placement and
    `ssh_config_host`. Deleting the session removes the remote worktree, as for a CLI target session.
12. **In an existing directory.** `repo_path` is honoured: the session runs in that directory as-is.
    It records `repo_path` and not `Changeset.worktree`, so close and delete never remove the
    directory. `project_id` is optional with `repo_path`. Branch fields are refused
    INVALID_ARGUMENT, naming the field.
13. **In the home directory.** A new field `StartSessionRequest.home_directory` (bool) puts the
    session in the OS user's home directory on its host, or in the target user's home on its
    target. `project_id` is optional. It is refused INVALID_ARGUMENT, naming the field, together
    with `repo_path`, any branch field, or any non-`workspace` session type. Close and delete never
    remove the directory.

**Daemon — the primary-checkout claim**

14. A start is refused FAILED_PRECONDITION when two things hold:
    - Its agent session would work in a registered project's **primary checkout** (`main_repo_path`
      on this host). That happens with `repo_path` naming it, or with `work_on_selected_branch`
      reusing it.
    - Another session already works there and holds a live agent on this host (`LiveSessions`).

    The refusal names the holding session's id and display name. A stopped session does not hold
    the claim. `workspace` sessions neither take the claim nor are refused by it.

### What's Staying the Same

- The `/sessions/new` form, its fields and its specs.
- The Project-settings main variant (`ProjectHomeSetupPane` / `CreateSessionPane projectHome`).
- The work-queue Start-session dialog (`CreateSessionDialog`).
- Orchestrator placement and read-only enforcement (own home checkout, the role guard). Main
  (project-home) sessions and their guarantees. Saved orchestrator defaults and the settings pane
  that edits them.
- The project "+" route and where it is reachable (every project group; none on **Other**).
- `StartSession`'s other request fields, and every non-workspace start path other than the
  primary-checkout claim.
- The daemon serves models exactly as today. Roster enforcement is the modal's alone, by decision:
  see the changeset's *Decisions*. A daemon-side rule is a TODO.

## Impact Analysis

### Technical Impact

- **`tddy-session-create-web`:**
  - `OrchestratorComposer` is replaced by `NewSessionModal` and per-kind field components.
  - New: `modelRoster.ts`, `newSessionModalRequest.ts` (one request builder per kind),
    `useNewSessionModalStart.ts` (start, plus the Shell tab).
  - The composer's specs are rewritten for the modal, and a page object `newSessionModalPage.ts` is
    added.
  - No new dependency: the terminal client comes from `tddy-client-web/gen/terminal_session_pb`.
- **`tddy-session-web`:**
  - `SessionsDrawerDetailPane` mounts the modal over the session pane instead of in place of it.
  - `SessionsDrawerScreen` holds the More-options hand-off.
  - `SessionMainPane` forwards it. That file is at 504 of its 500-line budget, so the change must
    add no more than the prop it forwards.
- **`tddy-service`:** `session.proto` gains `StartSessionRequest.home_directory` (field 53; master's
  #1103 took field 52 for `forward_ssh_agent`). The
  stale comment on field 43 (`session_role`) is corrected.
- **`tddy-agent-launch` / `tddy-session-split`:**
  - The workspace start gains a target branch, which reuses `remote_worktree_through` /
    `setup_remote_worktree` and `shell_for_session_target`.
  - It gains a `repo_path` / home arm, which mirrors the CLI `WorktreeSource::RepoPath` arm.
  - `start_workspace_session_on` accepts an empty `project_id` when the session adopts a directory.
- **`tddy-worktree-service`:** a new `primary_checkout_claim` module. It is called from
  `svc_start_session_core` beside `owned_branch_conflict`, and from the `work_on_selected_branch`
  reuse.
- **`tddy-storybook`:** stories for every modal state replace the composer stories.

### User Impact

- "+" opens a dialog instead of a detail-pane screen. An operator who only starts orchestrators sees
  the same controls, with the kind picker above them.
- A shell is one start away: home directory, worktree, SSH or Coder host, and Bash or tmux.
- Two agents can no longer both write a project's primary checkout through the start paths. The
  second is refused and told who holds it.
- Cursor sessions started from the modal default to GLM, not Composer.
- The modal remembers the last kind started from it, per browser. Nothing is shared between
  viewers or devices.

## Implementation Plan

1. Daemon: add the proto field and the workspace placement arms (target, `repo_path`, home), each
   with acceptance tests in `tddy-session-lifecycle`.
2. Daemon: add the primary-checkout claim and its start-path checks, with acceptance tests.
3. Web: add the roster table and the per-kind request builders, with unit tests.
4. Web: build `NewSessionModal`, the kind fields and the Shell tab follow-up, and wire them into the
   drawer, including the More-options hand-off. Add Cypress component acceptance tests over the
   in-memory backend.
5. Storybook: one story per kind, plus loading, no agents, error, refused, and kind disabled.
6. Docs: wrap into `session-drawer.md`, `create-session-package.md`, `models-and-agents.md`,
   `project-concept.md` and `remote-codebase-mode.md`.

Rollout: one PR (n34) off `master`, and fully functional on its own. #1103's "Forward my SSH agent"
toggle is **not** part of this PR. Adding it to the modal's target hosts is a TODO for after #1103
merges, so this PR neither waits on that stack nor duplicates it.

## Acceptance Criteria

- [ ] "+" opens NewSessionModal as a dialog with the last-used kind preselected (Orchestrator on first use). Close and Escape return to the drawer ([Session drawer](../session-drawer.md#orchestrator-composer))
- [ ] Coding starts a CLI session with the chosen agent, model, effort, provider, host or target, branch name and attachments
- [ ] Orchestrator offers only `project_home_main` agents, lists the others disabled with a reason, and pre-fills saved defaults for the host
- [ ] Main checkout starts a writable session on the project's primary checkout, and shows the daemon's claim refusal naming the holder
- [ ] Shell starts a workspace session in the home directory, a new worktree or an existing worktree (on a daemon) or on a target, then opens a Bash or tmux tab on it
- [ ] The modal offers Claude models only to claude-cli, `gpt-*` only to codex-cli, and `glm-*` plus `glm-5p3-flash` only to cursor-cli. Composer appears only after **Use Composer** is ticked. Unrostered harnesses keep their served models ([Models and agents](../models-and-agents.md))
- [ ] More options opens `/sessions/new` pre-filled with the Coding values ([Create-session package](../create-session-package.md))
- [ ] The daemon cuts a `workspace` session's worktree on its `target` and removes it on delete ([Remote codebase mode](../../daemon/remote-codebase-mode.md))
- [ ] The daemon runs a `workspace` session in `repo_path`, or in the home directory with `home_directory`, without a project, and never removes either directory
- [ ] The daemon refuses a second live agent session on a project's primary checkout, through `repo_path` and through `work_on_selected_branch`, naming the holder ([Project concept](../../daemon/project-concept.md))
- [ ] A story exists for every modal kind and for the loading, no-agents, error, refused and kind-disabled states
- [ ] The touched packages' tests pass, and CI is green

## References

### Affected Features (Complete List)

- [session-drawer.md](../session-drawer.md) — the composer becomes NewSessionModal
- [create-session-package.md](../create-session-package.md) — the modal, the roster, the pre-fill hand-off
- [models-and-agents.md](../models-and-agents.md) — the modal's agent ↔ model roster
- [session-terminal-tabs.md](../session-terminal-tabs.md) — the tab a Shell start opens
- [project-concept.md](../../daemon/project-concept.md) — the primary-checkout claim
- [remote-codebase-mode.md](../../daemon/remote-codebase-mode.md) — workspace placement on a target, in a directory, or in the home directory

### Related Documentation

- AGENTS.md § *Agents and models* (#1101)
- #1102 / #1103 (`#target-key`): `forward_ssh_agent` and its form toggle
- Initial discovery: [2026-12-03-new-session-modal-initial-discovery.md](../../../dev/1-WIP/2026-12-03-new-session-modal-initial-discovery.md)
