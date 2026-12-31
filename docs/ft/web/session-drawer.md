# Session Drawer Screen

**Route:** `#/sessions` — also the **default** route (`#/` resolves here)
**Component:** `SessionsDrawerScreen` (`packages/tddy-session-web/src/`)

## Overview

A focused session management screen with a left-side drawer listing all sessions and a
main content area on the right. A Session Inspector shows session details and controls;
for connected sessions it is a right-edge overlay drawer (hidden by default), and for
disconnected sessions it **docks as the main pane** (open by default).

This is the default daemon-mode screen: `#/` resolves to it, and it renders inside the
shared [`AppShell`](app-shell.md) (`variant="fullbleed"`), so it carries the unified
top-left hamburger menu. The legacy `ConnectionScreen` (`#/`) it replaced has been removed.
A `#/sessions/<unknown-id>` deep link that matches no known session shows a "session not
found" state with a Home link.

## Layout

```
┌────────────────────┬──────────────────────────────┐
│  SessionDrawer     │  SessionMainPane              │
│  ─────────────     │                               │
│  ● my-feature      │  [when connected]             │
│  ○ old-branch      │  Terminal container           │
│  ◐ waiting         │           ┌──────────────────┤
│                    │           │ SessionInspector  │
│                    │           │ (overlay, ~360px) │
│                    │  [when disconnected]          │
│                    │  "Select a session…"          │
│                    │  (inspector open by default)  │
└────────────────────┴───────────┴──────────────────┘
```

## Drawer Items

Each `SessionDrawerItem` shows:
- A **status dot**: green (`connected`), grey (`disconnected`), yellow (`needs-input`), a
  broken-connection icon (`unreachable`), a hollow green ring (`was-live`)
- A **label** via `sessionDrawerLabel()`:
  1. `displayName` — the name the session was given (see [Session names](#session-names)), trimmed,
     if non-empty
  2. `basename(repoPath)` — if non-empty
  3. `workflowGoal` — fallback (not the `—` placeholder)
  4. `sessionId.slice(0, 8)` — last resort

  The Rust twin `tddy_changeset::session_label::session_display_label` applies the same rule to
  Telegram alerts; the two are pinned case for case.
- A **tooltip** on focus/hover revealing the full session id
- An **orchestrator** badge (`sessions-drawer-item-orchestrator-<id>`) on a session holding the
  `orchestrator` role ([Orchestrator sessions](../daemon/project-concept.md#orchestrator-sessions)).
  Main is marked by its pinned slot instead
- A **mark** badge (`sessions-drawer-item-mark-<id>`) on a session an orchestrator marked
  `paused`, `blocked` or `done` with `SetSessionMark`, its note as the hover text. An unmarked
  session shows none
- The derived host a session runs on, when its entry carries a target (`SessionEntry.target`):
  the machine reached through the session's daemon, named on the item
  (`sessions-drawer-item-derived-host-<id>`)

### Start rows

A start the daemon lists (`WatchSessions` with `includeStarts`) shows as a row in its project's
group, above that group's sessions and never folded under **More**; a start whose project has no
group lands in **Other**, and the collapsed strip shows one dot per start. The row
(`sessions-start-row-<taskId>`, its phase in `data-state`) shows the start's label — its display
name, else its agent and session type — and, by phase: running → a spinner
(`sessions-start-spinner-<taskId>`) and its latest progress line (`sessions-start-latest-<taskId>`);
failed → its error (`sessions-start-error-<taskId>`) and a × (`sessions-start-dismiss-<taskId>`);
cancelled → "Cancelled", no error, the same ×; succeeded → "Ready" (`sessions-start-ready-<taskId>`)
until its session is listed, when the session row replaces it. The × dismisses the start on the host
that ran it (`DismissSessionStart`); a refusal is shown on the row in place of the error. A start the
browser itself just made is shown at once (`addOptimisticStart`) and replaced, not duplicated, when
the feed lists it. Clicking a row opens the start's Progress tab (below); the × stops that click,
so dismissing never navigates.

### A start's Progress tab

Clicking a start row opens the start's view at `/sessions/start/<taskId>?host=<daemonInstanceId>`
(`session-start-view`, the start's state in `data-state`): a tab strip with **Progress**
(`session-start-tab-progress`, active) and a disabled **Agent** tab
(`session-start-tab-agent`, "Appears when the session is ready"), the step list folded from the
start task's tagged log, and below it every log line of the start as it arrives. While the start
runs it offers **Cancel** (`session-start-cancel`); while it waits to unlock the SSH key it shows
that host's passphrase prompt; when it fails or is cancelled it stays open with the error
(`session-start-error`), **Dismiss** (`session-start-dismiss`, back to the list) and the create
flow's failure actions (`session-start-failure-actions`). A start its host no longer holds reads
"This start is no longer known on <host>." (`session-start-unknown`). When the start succeeds the
view replaces its route with the session's (`/sessions/<sessionId>`), keeping the list open, and
the session opens on its Agent tab. Every read and action goes to the host named by the route, so
a start held by a peer daemon is read, cancelled and dismissed on that peer. The view's behaviour
is specified in [Session Terminal Tabs § A starting session's Progress tab](session-terminal-tabs.md#a-starting-sessions-progress-tab).

The New-session form offers a **Session orchestrator** switch (`create-session-orchestrator-toggle`)
for an agent whose spec declares `project_home_main`. On, the start asks for `session_role:
"orchestrator"` and the form hides placement, branch and stack, which the daemon owns.

### The per-session Debug tools switch

A drawer row of an **ordinary** session whose project matches the daemon's app debug URL list
carries a **Debug tools** switch (`session-debug-tools-switch-<sessionId>`) while the daemon reports
the tools effectively on — never on an orchestrator or project-home session, whose allowed tools are
fixed at spawn. Flipping it sends `SetSessionGrant` with the operator's own token; the checkbox reads
what the daemon now holds, never an optimistic flip, and a refused flip leaves the daemon's truth
standing. Grants live in the daemon's memory only: after a daemon restart every switch reads off
again. The gate this grant opens is described in
[app-debug-tools](../coder/app-debug-tools.md).

### Session names

A session has no name until someone gives it one; until then it is called by the derived label
above. Once named, the name is its label everywhere — the drawer row, the inspector, Telegram
activity alerts, and what an orchestrator's tools report (`display_name`).

- **Rules.** Surrounding whitespace is trimmed; an empty name clears it (the session is called by
  its derived label again); at most **80 characters**, on one line — a longer name, or one with a
  control character, is refused rather than cut. Stored as `display_name` in the session's
  `.session.yaml` and listed as `SessionEntry.display_name` (field 39).
- **Rename from the web.** The inspector's Details tab opens with the session's name
  (`SessionNameEditor`): double-click it or press **Rename** (`session-name-rename-<id>`), type, then
  **Enter** saves and **Escape** (or leaving the field) cancels. Saving calls
  `SessionService.RenameSession` on the session's owning host, then refreshes the list. A refusal is
  shown under the field (`session-name-error-<id>`) with the editor kept open. Without a connection to
  the owning host the name is shown with no rename control.
- **Name at start.** The New-session form's optional **Name** field (`create-session-name-input`)
  sends `StartSessionRequest.display_name` (field 49); the daemon validates it before anything is
  created. Hidden for a tool session type, whose record is written by its own `tddy-coder` process —
  name it once it runs.
- **By an orchestrator.** The `RenameSession` project-home tool, and `StartSession`'s `display_name`
  ([Project-home tools](../daemon/project-concept.md#project-home-tools)).
- **By the session's own agent.** `tddy-tools rename-session "<name>"` from inside a claude-cli or
  cursor-cli session, authenticated by the session's hook token like `tddy-tools notify`
  (`ActivityService.RenameOwnSession`); the agent's appended guidance names it.
- A rename is not pushed to other open browsers: they see it on their next list refresh.

The list is split into an **Active** and a **Remaining** partition (see
[Active / Remaining Partition Separator](#active--remaining-partition-separator)), and each
partition has its own order — see [Row order](#row-order). There is no per-session active-first
re-sort (contrast with `sortSessionsForDisplay` used by `ConnectionScreen`).

## Closing a session

**Status:** ✅ Implemented (2026-11-24)

An operator done with a session closes it from its row in one action: **every agent tab of the
session is terminated and every worktree it owns is removed**, as one daemon task
(`CloseSession`, [Closing a session](../daemon/session-liveness.md#closing-a-session)). The
session's record and its branch are kept, so it then lists as ended under **More**, with no
worktree; Restore in the inspector can recreate it from the branch, and Delete stays the separate
step that removes the record.

- An **active** row shows an **×** (`sessions-drawer-item-close-<id>`, label "Close session
  <label>").
- An **inactive** row whose session still holds a worktree (`SessionEntry.holdsWorktree`) shows a
  mini **trash bin** (`sessions-drawer-item-remove-worktree-<id>`, label "Remove worktree of
  <label>"). It runs the same close: any tab still running is terminated too.
- The [pinned main](#pinned-main-entry) shows neither.

Both are routed to the session's owning host, as Terminate and Delete are.

### What a click does

1. The drawer asks the owning host what the close would lose (`PreviewCloseSession`): per worktree
   — the session's own (local, on its target, or on its codebase daemon), and each subagent
   conversation's clone — its uncommitted files (staged, unstaged, deleted, renamed, untracked and
   not ignored) and its commits that no remote has.
2. **Nothing to lose and no live child**: the close runs at once, with no dialog.
3. Otherwise the **close dialog** (`close-session-dialog`) opens **before anything is terminated
   or removed**:
   - one section per worktree (`close-session-dialog-worktree-<n>`): the host it is on, whose it is
     (the session, conversation `<id>`, the codebase half), its branch, each file with its change,
     each commit not on any remote;
   - a worktree that could not be read (target unreachable, Coder vault locked, codebase daemon
     offline) shows the reason and **Retry** (`close-session-dialog-retry`), which asks again;
     **Confirm stays disabled** while any worktree is unreadable — a close never proceeds blind;
   - a session that started others (rows whose `orchestratorSessionId` is this session and that
     are active or hold a worktree) asks what to do with them: **Leave them running** (default,
     `close-session-dialog-children-leave`) or **Close them too**
     (`close-session-dialog-children-close`), which adds each child's own losses to the dialog;
   - **Cancel** (`close-session-dialog-cancel`) closes the dialog and changes nothing;
     **Terminate and remove** (`close-session-dialog-confirm`) runs the close with the list the
     operator saw (its fingerprint). Children chosen are closed after the parent, each with its own —
     and only once the parent's close succeeded: when it fails, no child is closed, the parent's
     failure is shown, and the operator retries the parent and then its children.
4. If the daemon finds more at risk than the operator confirmed (an agent wrote in the meantime),
   the dialog opens again with the new list; nothing was removed.

While the close runs, the row's × (or trash bin) is replaced by a **mini spinner**
(`sessions-drawer-item-closing-<id>`), its hover text the step in progress. A close never blocks the
drawer: the operator can close another session right away, and any number of closes run at once,
each tracked on its own row. A row that is closing cannot be closed again until its close ends;
while it runs the host also refuses a Resume, a new tab and a Delete of that session. A step that
fails — a tab that would not end, a worktree that could not be removed, a host that could not be
reached, a tab roster that could not be read — is reported in the drawer notices, naming the step
and the host; when a tab survives, nothing is removed. The list is refreshed when the close ends.

## Project Groups

The open drawer groups its sessions per project. Each group is a collapsible header showing the
project's name (no session count), followed by the group's body. The name starts at the same x as
a session row's status dot; the collapse chevron sits in the gutter left of it.

- **Order**: projects with at least one active session (a dot that is not grey — live, working,
  needs-input, unreachable or was-live) are pinned to the top;
  the rest follow. Within each of the two runs, groups are ordered by project name, case-insensitive
  (`pinProjectsWithActiveSessions` in `SessionDrawerGroups.tsx`). Project names come from the
  `ListProjects` rows the screen already loads (`SessionsDrawerScreen` passes them as `projects`).
- **Other**: sessions with no project, or whose project the drawer does not know, form a trailing
  **Other** group. It is absent when it would be empty.
- **Body**: inside a group the drawer keeps the active / remaining (**More**) partition and the stack-group
  nesting below, computed over that group's sessions only. A group with no inactive session shows
  no **More**; a group with only inactive sessions shows its pinned main (if any) and **More**.
- **Collapse**: clicking a header collapses or expands the group; groups start expanded. The
  collapsed set is remembered per viewer in browser storage (`tddy.sessionsDrawer.collapsedProjects`,
  keyed by project id, `other` for the trailing group). Storage that cannot be read means every group
  is expanded.
- **Selection**: selecting a session expands the group that holds it, so a selected row is never
  hidden; the viewer can collapse it again afterwards.

The collapsed 12px strip, bulk selection and delete, cross-host badges and deep links are unchanged
by grouping.

**Home icon.** A session whose role is project-home (`SessionEntry.session_role == "project-home"`)
shows a **house instead of its status dot** (`sessions-drawer-home-icon-<sessionId>`, inside
`sessions-drawer-item-status-<sessionId>`). The house *is* the activity indicator: green when
connected, blinking while working, yellow when it needs input, grey when finished, a hollow green
outline when the session was running before the daemon stopped, and the broken-connection icon when
its target cannot be asked. It takes the
dot's width, so titles stay aligned. The pinned **main** entry shows the same house in its session's
colour, muted (`sessions-drawer-home-icon-project-<projectId>`) until that session is listed. It is
decided by role, never by name: an orchestrator named "home" keeps the dot.

### Stacks box

Stacks are not listed inside project groups. One **Stacks** box (`sessions-drawer-stacks-box`, `SessionDrawerStacksBox` in `packages/tddy-session-web/src/ProjectWorkQueuesRow.tsx`) sits directly above the Select bar, showing the total; it is absent when no project has a stack. Clicking it opens a panel **upward** over the list (`sessions-drawer-stacks-panel`) with one section per project (`sessions-drawer-project-queues-<projectId>`, headed by the project's name) listing the project's work queues from `ListProjectWorkQueues` — one entry per queue, that is one per session that owns a queue (`sessions-drawer-project-queue-<queueId>`, where the queue id is the owning session's id), across hosts. An entry is named by the queue's title, else by the owning session's drawer label, and only as a last resort by the raw queue id. A project whose listing did not answer shows no section. Selecting a queue selects its **owning session** and opens on that session's [work queue sidebar](#work-queue-sidebar) (`#/sessions/<sessionId>`). See [PR stacking § Opening a session's work queue](../coder/pr-stacking.md#opening-a-sessions-work-queue).

### New session modal

Each project group's header is a row: the collapse toggle, then a **"+"**
(`sessions-drawer-project-new-<projectId>`, `SessionProjectGroupHeader` in
`packages/tddy-session-web/src/`), then any further header actions. Every project the host lists
gets a group — even one with no session and no main — so the "+" is always reachable
(`withEveryProjectGroup` in `packages/tddy-session-web/src/utils/projectHomeGroups.ts`, applied
only when the drawer offers the "+"). The **Other** group has no "+".

The "+" opens the **New session modal** (`NewSessionModal` in
`packages/tddy-session-create-web/src/`), a dialog mounted **over** the session pane — not in its
place — at `#/sessions/project/<projectId>/new` (`sessionsProjectNewPath` /
`parseSessionsProjectNew` in `packages/tddy-client-web/src/appRoutes.ts`, re-exported by
`packages/tddy-web/src/routing/appRoutes.ts`; detail-area case in `SessionsDrawerScreen`). It is a
hand-rolled overlay with `role="dialog"`, `aria-modal`, a "New session" heading and a **Close**
button; Escape and the backdrop close it. Closing returns the drawer to the route the modal opened
over.

The modal starts any of four kinds of session from one prompt box — see
[Create-session package § New session modal](create-session-package.md#new-session-modal) for the
kinds, their fields and the model roster. The kind picker preselects the kind last started from the
modal in this browser; on first use it preselects **Orchestrator**, so "+" first does what it has
always done. Sending (Enter or **Start**) starts the session and selects it as a created session
is; a refusal is shown under the box with the daemon's reason and every value is kept. A **More
options** link (Coding) opens the [New-session form](create-session-package.md#the-new-session-form)
pre-filled with the modal's values; attachments are not carried over, and the link says so.
Sending streams the start: the modal closes once the start has its task, its row appears in the
list and its Progress tab opens; a refusal before the task keeps the modal open with the reason.
The tab offers the branch-conflict choices and the missing-tmux retry for a start this browser
handed off — see [Create-session package § New session modal](create-session-package.md#new-session-modal).

Implementation: `groupSessionsByProject` (`packages/tddy-session-web/src/utils/sessionProjectGroups.ts`),
`SessionProjectGroup`, `SessionProjectGroupHeader` and `projectGroupCollapse.ts`
(`packages/tddy-session-web/src/`).

### Project settings pane

Each project group's header carries a **gear** (`sessions-drawer-project-settings-<projectId>`, right after the project's name, shown while the pointer is anywhere over the header row `sessions-drawer-project-header-row-<projectId>` — the row is the hover target, so moving from the name onto the gear keeps it shown; keyboard focus also shows it) that opens the project's **session settings** in the detail area at `#/sessions/project/<projectId>/settings` (`sessionsProjectSettingsPath` / `parseSessionsProjectSettings` in `packages/tddy-client-web/src/appRoutes.ts`, re-exported by `packages/tddy-web/src/routing/appRoutes.ts`). The pane (`ProjectSettingsPane` in `packages/tddy-session-create-web/src/`) holds the project's name, two sections, and **Delete project**:

- **Name** — the project's name with **Save**, which sends `UpdateProject`: the daemon renames the project on every host owning it, so the request names no host (`sessions-project-settings-name-<projectId>`). A refusal is shown under the field and the typed name is kept.
- **Main** — the [setup form](#pinned-main-entry) (*Set up main*), or, when main is set up, its model and status and **Replace main**. Replace main lives only here; the pinned entry carries no Replace action.
- **New orchestrators** — defaults the [New session modal](#new-session-modal)'s Orchestrator kind starts with: **agent** (`session_type`, shown when more than one `project_home_main` agent is served on the host), **model**, **effort** and **provider account**, stored per project on the host (`SetProjectOrchestratorDefaults`, listed on `ProjectEntry.orchestrator_defaults`; see [Project concept § Data model](../daemon/project-concept.md#data-model)). Switching the agent clears incompatible model, effort and provider choices and probes the chosen agent's models, effort levels and providers. The modal pre-fills them from its own `ListProjects` answer for the chosen project and host; changing them there affects one start and never saves. A control at its host/agent-default value saves as absent, and saving every control at the default clears the saved defaults.

**Delete project** (`sessions-project-settings-delete-<projectId>`) asks first: the confirmation names the project and says its main checkout, worktrees, sessions and stacks are kept on disk and that it comes back with **Restore** on the [Projects screen](projects-screen-multi-host.md#deleted-projects). Confirming sends `DeleteProject`, re-reads the projects and closes the pane. A refusal — a session of the project still running, named with its host — is shown beside the confirmation.

A soft-deleted project has no group in the drawer, and its sessions are not listed at all — neither under **Other** nor in the bulk-delete selection. The drawer reads `ListProjects` with `include_deleted` for exactly this.

The route carries the host the pane acts on as `?host=<daemon_instance_id>`; absent, the pane acts on the drawer's selected host. `#/sessions/project-home/<id>` and its `/replace` form open the same pane in place (the `/replace` form in replace mode). The Projects card's **Set up main** link opens `#/sessions/project/<id>/settings?host=<daemon_instance_id>` naming the host whose row it read; **Open main** keeps opening the session.

### Pinned main entry

Each **project** group starts with a pinned **main** entry for the project's
[project-home session](../daemon/project-concept.md#project-home-session): the label `main`, the
project's main branch ref, main's model and, once main is listed, its status dot. The project is
*configured* when its `ListProjects` row on the selected host records a main
(`ProjectEntry.home_session_id`); only the selected host's row counts, because main is per host and
the entry acts on that host.

- **Click on a configured entry** selects the session main is recorded as at once — the pane
  switches before anything answers — and then streams `StreamEnsureProjectHomeSession` for the
  project on the selected host with no start spec, bringing main back (`resumed`) or reporting it
  already running. The reactivation toast over the pane lists the ensure's steps while it runs and,
  on a refusal, shows the daemon's reason with **Retry**; the entry itself shows nothing. When the
  daemon answers `NOT_FOUND` (the recorded main no longer exists, and the daemon cleared it), the
  drawer re-reads `ListProjects` and opens the settings pane.
- **No main set up**: the entry starts nothing and shows no hint. Clicking it opens the **settings
  pane** in the detail area at `#/sessions/project/<projectId>/settings` (a pushed history entry, so Back
  returns to what was showing). On mobile the click also closes the session list. The entry is
  `aria-disabled` only where no setup handler is wired (`onSetUpProjectHome` absent).
- **Replace main** lives in the [settings pane](#project-settings-pane), not on the pinned entry.
- **Settings pane (main section)**: *Set up main for &lt;project&gt;* (or *Replace main for &lt;project&gt;*), a line
  saying what main is, and the [New-session form in its main variant](#main-variant). In replace
  mode the pane also says that starting stops the current main and that it stays in the list as an
  ordinary session (`sessions-project-home-setup-replacing-<id>`). **Start main session** calls
  `EnsureProjectHomeSession` with the form's start spec on the selected host, then selects and
  attaches the session it answers as a created session is, which replaces the pane; a refusal is
  shown in the form with the daemon's reason. **Cancel** returns to `#/sessions`. A project id the
  host does not list says so and offers nothing to start
  (`sessions-project-home-setup-unknown-<id>`), and so does a host no wire reaches
  (`sessions-project-home-setup-unreachable-<id>`).
- **Not repeated**: the session the project records as its main is not listed again among the
  group's rows. Any other session carrying the `project-home` role (a main that was replaced) is an
  ordinary row.
- **A project with no session yet** still gets its group when it has a main, so the pinned entry is
  how main is reached; it is placed among the others by the same name order. Every listed project
  gets a group for its "+" (see [New session modal](#new-session-modal)), with or without
  a session or a main.
- The **Other** group has no pinned entry.

Implementation: `ProjectHomeEntry`, `useProjectHomeSetup`, `useEnsureProjectHome`,
`useSessionsDrawerProjectHomes` (`packages/tddy-session-web/src/`), `ProjectHomeSetupPane` and
`useProjectHomeStartSubmit` (`packages/tddy-session-create-web/src/`), `projectHomesOnHost`, `projectHomeSlot` and
`withProjectHomeGroups` (`packages/tddy-session-web/src/utils/projectHomeGroups.ts`),
`sessionsProjectHomeSetupPath` and `parseSessionsProjectHomeSetup`
(`packages/tddy-client-web/src/appRoutes.ts`).

## Indicator Token

The row's dot (`SessionIndicatorDot`, shared by the expanded list and the collapsed strip) shows one
of **six** states, derived by `sessionIndicatorFor(entry, notificationState, nowMs)`
(`packages/tddy-session-web/src/lib/sessionIndicator.ts`) from the session's proto fields plus its live notification feed:

- `"unreachable"` — a **broken-connection icon** (lucide `Unplug`), steady, titled "Connection
  lost — the agent may still run". The daemon holds the session while its target cannot be asked
  (`SessionLiveness.UNREACHABLE`, [session-liveness](../daemon/session-liveness.md)); it sits with
  the active sessions and keeps its close ×.
- `"was-live"` — a **hollow green ring**, steady, titled "Was running — click to resume". The
  session was running before the daemon stopped (`SessionLiveness.WAS_LIVE`); solid green stays
  strictly *running now*. It sits with the active sessions and keeps its close ×.
- `"disconnected"` — grey, steady. The session is stopped (`SessionLiveness.STOPPED`).
- `"needs-input"` — yellow, steady. `pendingElicitation: true`, **or** an `ATTENTION_REQUIRED`
  notification newer than the last time the operator opened the session.
- `"working"` — green, **fading in and out**. An `ACTIVITY` notification newer than the last view,
  within a 30-second blink window.
- `"connected"` — green, steady. Alive with nothing outstanding.

Liveness is read through `livenessOf(entry)` (`packages/tddy-session-web/src/utils/sessionLiveness.ts`),
which returns the `SessionEntry.liveness` the daemon reports. A listing that carries no liveness —
`UNSPECIFIED`, from a peer on an older build — is read from `isActive`: active is live, anything
else is stopped. This compatibility mapping is marked `TODO(remove once every daemon sends
liveness)`.

Notifications arrive on one daemon-level `StreamSessionNotifications` subscription per drawer
(`useSessionNotifications`) and are held per session in `sessionNotificationRegistry`. Selecting a
row marks it seen, which clears the notification-driven yellow and settles a blink — but **not** a
`pendingElicitation`, which stays yellow until the gate is actually answered. See
[session-notifications-as-indicators](../daemon/session-notifications.md).

`connectionStatusForSession(entry)` still exists and maps proto fields to
`connected | needs-input | disconnected | unreachable | was-live` — the same liveness-first
decision without the notification-driven states. It no longer drives the dot. Its remaining callers
ask a narrower question — *is this session live?* (`isLiveStatus`) — for the Active/Remaining partition
(`sessionStackGroups.ts`), base-view selection (`sessionBaseView.ts`) and the close ×, all of which must stay
blind to activity: a row must not change partition because an agent ran a tool.

## Active / Remaining Partition Separator

Inside each [project group](#project-groups), the open drawer splits its sessions into two partitions,
so live sessions stay at the top and finished ones tuck away:

- **Active partition** — sessions whose status dot is **not grey**, i.e. `connectionStatusForSession(entry)`
  is not `"disconnected"`: the green and yellow live states, plus the broken-connection
  (`unreachable`) and hollow-ring (`was-live`) states. A session blocked waiting for human input
  (`"needs-input"`, yellow) counts as active so it is not hidden, and so do the sessions the daemon
  still holds or held at its last stop — their close × and dormant pane stay reachable. Listed
  first, **with no header**.
- **Remaining partition** — sessions whose dot is **grey** (`"disconnected"`), folded under a
  right-aligned **`More (M)`** toggle (`sessions-drawer-separator-remaining`, arrow at the row's right
  edge). Collapsed by default.

`M` is the number of sessions in the remaining partition (parents + children + flat rows).

**Stack-group nesting is preserved within each partition.** Partitioning happens first, keying on
each session's *own* status; each partition is then stack-grouped independently by
`groupSessionsByStack`. A PR-stack whose orchestrator and children share the same activity state
stays nested inside one partition. A **mixed-activity** stack (e.g. a live child under a finished
orchestrator) splits: each session lands in the partition matching its own dot, and a child whose
orchestrator is not present in the same partition renders as a flat row there. The exception is the
drawer's painting rule (`useSessionsDrawerSessionList`): an orchestrator is painted live while a
session it owns is **`LIVE`** — a was-live or unreachable child is not running, so an orchestrator
whose children are all in those states keeps its own liveness.

**More appears whenever the remaining partition is non-empty** — also when nothing is active. The
[pinned main](#pinned-main-entry) is never inside the fold and never counts as one of the group's
rows. So a project where nothing but main is live, or nothing at all, shows main and a collapsed
**More**, not a bare list of ended rows, whether main itself is live or ended. When every session
is active there is no toggle.

### Row order

- **Active partition — newest-started first** (`createdAt` descending, `sortSessionsByCreation`).
- **Remaining partition — most recently touched first**: by the later of the agent's last observed
  activity (`lastActivity.atUnixMs`) and the session's last metadata update (`updatedAt`)
  (`sortSessionsByLastTouched`), so the session that stopped most recently leads. A session with
  neither time known sorts last. Ties break by `sessionId`.
- **Started sessions sit right after their starter.** A session whose `orchestratorSessionId` names
  a session in the same partition is listed directly beneath it, indented; siblings use the
  partition's order, and nesting is recursive (a session started by a child sits under that child).
  The starter keeps its own place among the top-level rows.
- The project's [pinned main](#pinned-main-entry) always comes first, above both partitions.

Known gap: the daemon does not record the moment a session stops. `updatedAt` moves at a
hook-reported end (claude-cli's SessionEnd), but not when an agent crashes or its tmux session is
killed, so such a session is placed by its last hook report. See
[`docs/dev/todo/2026-11-24-session-stop-time-not-recorded.md`](../../dev/todo/2026-11-24-session-stop-time-not-recorded.md).

**Collapse behaviour** mirrors the PR-stack group: clicking **More** toggles the remaining rows. The
active rows have no toggle.

**Bulk delete is unaffected.** Selection mode (the bottom minibar) force-expands both partitions so
every row's checkbox is reachable; select-all and delete operate across both partitions in the
existing selection (insertion) order.

Utility: `partitionSessionsByActivity(sessions)` in `utils/sessionStackGroups.ts` returns
`{ active, remaining, activeCount, remainingCount }` where `active`/`remaining` are each a
`SessionStackGroupResult` (`rows`: the partition's top-level rows in order, each carrying the
sessions it started). Components: `SessionDrawerSeparator`
(`packages/tddy-session-web/src/SessionDrawerSeparator.tsx`) renders one collapsible header + its partition body.

## Cross-Host Active Sessions

The drawer shows the sessions of **every connected host**, each labelled with its host. The list is
the **union** of two sources:

- **Every connected host's sessions** — the drawer follows the selected host's `WatchSessions`
  stream: its first event is a snapshot of every session `ListSessions` would return (with
  `include_peers`, peers' too), then one event per session that appears, changes or goes, and an
  `unreachable` event naming a peer that did not answer (on the wire; the drawer does not show it
  yet). The daemon feeds the stream from one shared listing per OS user: this host is re-listed on
  a nudge (a session notification, a sessions-directory change) or at least every 30 s, and each
  peer on its own pacing — 15 s, stretching to 60 s while its answer does not change. A watch
  opened mid-life nudges the feed and snapshots a listing made after it attached, so a repair's
  first snapshot is the host's current answer. The feed never goes quiet: one that can no longer
  vouch for the list it pushed — its listing task died, or listing this host failed twice in a
  row — ends the stream with the error that says why. The drawer keeps the last good list beside
  any stream error, and reconnects with backoff (1 s doubling to 30 s, reset on the first event).
- **Live cross-host sessions** — every session with a coder participant in the common room, across
  all hosts. A session both listed and live is one row: the listed one, deduplicated by session id.

There is **no backend liveness signal**. Liveness *is* LiveKit
participant presence: a session's coder process joins the shared common room as
`daemon-<instanceId>-<sessionId>` (or `daemon-<sessionId>` on a single daemon), and the LiveKit SDK
keeps that participant alive while the process lives (connection-level keep-alive; a dead process ⇒
`ParticipantDisconnected`). The web is already in that room, so it observes those participants
directly via `useRoomParticipants` — real-time and independent of each owning daemon's version.
`parseSessionParticipantIdentity` (`utils/crossHostSessions.ts`) reads the owning instance id and the
(trailing-UUID) session id straight from the identity; a live session the selected host didn't return
is added as a minimal synthesized row owned by its host (label falls back to the short session id).
*(2026-08-30)* That row is also hydrated with the participant's `branch` and `orchestratorSessionId`,
which were previously left empty — the two keys every PR-stack join uses, and the reason a planned
PR's child running on another host used to vanish from its own stack. Filling them also files a
cross-host child under its orchestrator in the stack grouping below, and lets a live cross-host child
promote its idle orchestrator into the **Active** partition, which was previously impossible. See
[PR-Stack live status § Cross-host planned PRs](../coder/pr-stack-live-status.md).
Cross-host visibility only applies when a common room exists — a single-daemon deployment has one
host and no cross-host case.

**Without presence the drawer says so.** Liveness *is* participant presence, so on a selected host
reached over a wire that carries none, the union silently collapses to that host's `ListSessions` —
which reads exactly like "there is nothing running anywhere else". The drawer therefore keeps the
rows it does have and adds a footnote under them
(`data-testid="sessions-drawer-cross-host-unavailable"`): *Sessions on other hosts are not visible
from this connection.* Under the rows rather than over them — the list is still the answer to "what
is running", and this is the footnote saying which part of the question it could not reach.

A common room that is merely mid-join, or one whose join failed, is **not** that case: the footnote
appears only when nothing is being joined and the wire carries no presence, so it cannot flash on
during every page load. See
[capability gating](../../../packages/tddy-web/docs/capability-gating.md).

### `SessionManager`

The merged list, its refresh, and its change events live in one place: `SessionManager`
(`packages/tddy-session-web/src/sessionManager.ts`), a plain observable store (no React/RPC dependency of its
own — those are injected). It unions the selected host's fetched sessions with the live participants,
de-dupes by `sessionId` (a metadata-carrying fetched row wins over a synthesized one), and sorts
newest-first. `useSessionManager` binds the RPC client, common-room participants, and selected host
into it and exposes the reactive list via `useSyncExternalStore`.

Refresh is decoupled from React through a **window-bound bridge** (`lib/sessionsRefreshBridge.ts`,
mirroring `terminalZoomBridge`): any screen calls `requestSessionsRefresh()` and the manager makes
the list current. While the drawer follows `WatchSessions`, the stream is the list — no pull runs
behind it — so a repair reconciles through the stream itself: the watch is closed and opened fresh,
and its first snapshot is the host's current answer — the reopened watch asks the feed to re-list,
so the snapshot reflects a listing made after the reopen, not the previous one (2026-12-06; before
that, a repair re-served the last listing and a session started without a notification seemed not
to appear). That is also what a tab shown again gets (a
hidden tab closes its stream and asks for nothing), and what a host that answered `Unimplemented`
does not get — its upgrade notice stands instead of re-erroring. Without a watch (a host that does
not serve one) the manager re-pulls `ListSessions` on the bridge and on a two-second poll. (Active
cross-host rows need no refresh — presence updates them live.)

**Manual refresh** *(2026-12-06, temporary)* — a refresh icon button beneath the session list
(`sessions-drawer-refresh-btn`) asks for that repair by hand: the watch is re-opened and its fresh
snapshot reconciles the list, with a spinner and a disabled button while the repair runs. It is a
stop-gap for a feed that can go quiet with no repair ask, marked `TODO(temporary)` in
`SessionDrawer` — removed once the `WatchSessions` feed is proven reliable; the quiet-stream
watchdog was declined and the feed's root cause is to be fixed instead
([the TODO record](../../docs/dev/todo/2026-12-06-drawer-list-has-no-watchdog-for-a-quiet-stream.md)).

**Owning-host badge** — a drawer item whose owning host differs from the selected host renders a
small muted host-label badge (`DaemonHost.label`, with the `" (this daemon)"` suffix stripped).

**Split branch** — a split session's row (one carrying a codebase-host badge) shows the branch
its codebase half works on beside that badge (`sessions-drawer-item-branch-<id>`), when the
agent half recorded one at start. A split row with no recorded branch, and every co-located
row, shows no branch slot.

**Row overflow** *(2026-11-15)* — whatever sits on the right of a drawer row stays in view however
long the label and however narrow the drawer: the project header's "+" and gear; a row's
mark, host, codebase-host and orchestrator badges; the main entry's model. The label truncates with
an ellipsis instead. The host and codebase-host badges are capped and truncate too (full name on
hover), since a host name has no length limit. The pinned **main** entry uses the session rows' box,
so its status dot sits in their dot column.

**Owning-daemon routing** — selecting a cross-host row does **not** change the selected host.
Attach/resume/delete/terminate RPCs for the selected session route to that session's **owning**
daemon (`useDaemonClientFor(ConnectionService, owningHost)`), while the **create** flow targets the
selected host. Because selection never calls `selectDaemon`, the screen does not remount.

## Session Attachment

`useSessionAttachment` hook manages the single-session attach lifecycle:
- `connectSession` → calls `ConnectSession` RPC → reads the reply into a `SessionAttachmentHint`,
  opens the session over the host connection, and reports one `connected` state carrying that
  `SessionConnection`
- `resumeSession` → calls `ResumeSession` RPC → same state transitions
- Clicking a connected session in the drawer auto-calls `connectSession`
- Clicking a disconnected session opens the inspector by default without auto-connecting

There is **one** connected state, whatever wire carries the session. What the session's connection
can do — tracks and a roster, or calls only — is its `capabilities`, so no consumer branches on the
wire. See [session-connections.md](../../../packages/tddy-web/docs/session-connections.md).

## Orchestrator Access Requests

The session pane of an orchestrator (role `project-home` or `orchestrator`) lists the requests its
agent made with `RequestPathAccess` that wait for the operator (`PathAccessRequests`, mounted by
`SessionWithActivitySidebar` above the session's body): each with the paths, the mode (`read` or
`write`) and the agent's reason, and **Allow** / **Deny**. Nothing renders while none waits.

- The list is re-read every 3 s. It is not driven by the `path_access` notification: the
  notification feed is the drawer's one daemon-wide stream (NFR1), and nothing is announced when a
  request is answered elsewhere or times out, so only a re-read sees it leave.
- An answer removes the request from the list. An answer the daemon reports as not found (answered
  elsewhere, or timed out) removes it too; any other failure keeps it and shows why above the list.
- The drawer row lights its attention dot from the request's `path_access` pending-question
  notification, like any other question. See
  [project-concept.md § Access requests](../daemon/project-concept.md#access-requests).

## Fast Session Change

The drawer keeps one self-contained **runtime** per attached session, so switching between
sessions is a focus change — not a disconnect/reconnect. Background sessions stay mounted and
keep streaming; the inspector shows live traffic per session; and session-scoped RPCs target
each session's own connection.

### Per-session runtime registry

`SessionRuntimeRegistry` (keyed by `sessionId`) replaces the single `useSessionAttachment`
singleton. Each `SessionRuntimeState` holds:

- attachment status
- its own `SessionConnection` — the session's route, capabilities and live status — and the
  `SessionAttachmentHint` it was opened with
- its own terminal instance, chosen from the connection's capabilities
- byte counters (in/out), accumulated from the terminal's own I/O events (see below)
- `lastDataReceivedAt` (stamped from inbound terminal output chunks only)
- terminal control state

One `<SessionRuntime>` is mounted per attached session. The focused session's terminal is
CSS-visible; the others are `display:none` but stay subscribed to `streamTerminalIO`.
Selecting a session is a focus switch — no unmount, no `resetAttachment`, no reconnect, no
terminal resize.

### Eviction

Background attachments persist until **explicit disconnect** — there is no cap. Disconnect
removes only that session's runtime. Memory therefore grows with the number of concurrently
attached sessions (one connection + one terminal each); this is intentional for the
fast-switching workflow.

The registry **owns** each runtime's connection: evicting a runtime, replacing its connection on
re-attach, and unmounting the screen (`closeAll()`) all release it. A runtime outlives the focus
that created it, so nothing else is in a position to close one — and an unreleased connection is a
joined room plus a token-refresh timer alive for the life of the page.

### Session-participant RPC routing

An attached session's service clients come from its own connection
(`connection.clientFor(ConnectionService)`, `connection.clientFor(TerminalSessionService)`,
`connection.clientFor(ActivityService)` — a session has **three** coordinates on its participant),
memoised per service so an unchanged route yields one stable client identity. Over a room that
reaches the session's own participant (`daemon-{instanceId}-{sessionId}`); where the host serves the
session itself they are the host's own clients. Session-scoped RPCs route through them:

- `ConnectionService`: `ListExecTools`, `ListSessionToolCalls`, `ExecuteTool`
- `activity.ActivityService`: `StreamSessionActivity`, `StreamAcpReplay`, `GetAcpToolCallDetail`,
  `GetAcpReplayPage` — the methods that read *this* session. The service's other four are the
  daemon's (hook reports, the daemon-wide notification feed, the worktree delta) and the session
  participant refuses them rather than answering about state it does not hold.
- VNC and screen-sharing RPCs

**Daemon-direct** RPCs stay on the daemon participant (`daemon-{instanceId}`), not the session
participant, so lifecycle and bootstrap control still work when the coder participant is stuck:

- `DeleteSession`, `SignalSession` — lifecycle control, daemon-direct.
- `ClaimTerminalControl`, `WatchTerminalControl` — the terminal-control lease, daemon-direct. The
  daemon's registry is the one that arbitrates a session's terminal input and re-validates every
  input chunk; the session's own process keeps no lease of its own, so a claim granted by the
  session participant's coordinate would hand back a token the arbitrating lease never issued —
  and the screen's typing would be refused ("terminal controlled by another screen") while the
  arbitrating lease still names that very screen.
- `ConnectSession`, `ResumeSession`, `StartSession` — attachment bootstrap.
- Directory RPCs: `ListSessions`, `ListProjects`, `ListAgents`, `ListTools`,
  `ListEligibleDaemons`, `ListProjectBranches`.

See [Session Participant RPC & Metadata](../coder/session-participant-rpc.md) for the coder
side of this contract.

### Sessions list metadata from participants

`useRoomParticipants`'s `RoomParticipant` carries a parsed `session` metadata field (sibling of
`owned_project_count` / `codex_oauth`, published by the coder process — see
[LiveKit common room: owned project count](livekit-participant-owned-projects.md)).
`SessionManager.mergeActiveAndFetchedSessions` overlays parsed session metadata onto
synthesized cross-host rows and live-updates fetched rows from participant metadata
(presence-driven, no `ListSessions` fan-out for active rows). A common-room participant with
`session` metadata produces a drawer row showing goal/state/agent/model with no `ListSessions`
call for that row.

### Inspector I/O bytes + last-data-received

The inspector **Details** tab shows bytes in, bytes out (both via `formatBytes`, e.g. `1.2 kB`),
and a "last data received: Ns ago" relative timestamp that advances while the inspector is open.
The source is dual:

- **Attached LiveKit session** — the session's `TerminalSession` fires an `onBytes` event
  per terminal I/O unit: `bytesIn = output.data.length` per received output chunk, and
  `bytesOut = data.length` per batched input yield sent to the coder. These thread up through
  `SessionRuntime` (`onSessionBytes(sessionId, delta)`) → the screen,
  which folds them into the session's runtime counters via `SessionRuntimeRegistry.recordBytes`
  (`makeByteTap`). The registry's `notify()` re-renders the screen (`useSyncExternalStore`), so the
  meter ticks live — even for a backgrounded session. `lastDataReceivedAt` is stamped from inbound
  chunks only, so sending input (typing/paste) never resets the "Ns ago" clock.
- **No LiveKit participant** — a stopped tddy-coder session, or claude-cli / cursor-cli /
  workspace sessions that never join a room — falls back to `SessionEntry` fields
  (`bytes_in`, `bytes_out`, `last_data_received_at`) populated by the daemon `ListSessions`
  RPC (see [Terminal Sessions § Inspector data for sessions with no LiveKit participant](../daemon/terminal-sessions.md#inspector-data-for-sessions-with-no-livekit-participant)).

The inspector renders the live runtime values when a runtime exists, else the daemon-sourced
`SessionEntry` values. (The screen-level footer's [Session Traffic Strip](#session-traffic-strip)
is a separate, transport-level meter — it counts wire payload bytes, not terminal I/O.)

### Out of scope

- claude-cli / cursor-cli / workspace sessions keep their existing gRPC terminal path
  (`GrpcSessionTerminal`); they have no LiveKit participant and are not bound to the
  runtime registry, background-terminal, or participant-routing behaviour.
- `ConnectionScreen` (`#/`) is unchanged; fast session change affects only
  `SessionsDrawerScreen` (`#/sessions`).

## Session Inspector Drawer

The Session Inspector shows session metadata and action controls in `SessionMainPane`. Its
visibility is controlled by a `data-state` attribute with three values, and its **layout** by a
`data-docked` attribute.

### Docked vs Drawer

`data-docked` is derived from the selected session's connection status via the pure
`isInspectorDocked(session)` helper (`inspectorState.ts`): docked iff
`connectionStatusForSession(session) === "disconnected"`.

- `data-docked="true"` (disconnected session) — the inspector **is the main pane**: when not
  `closed`, it uses the full-pane footprint (`left-0 right-0 w-full`), layered opaque over the
  still-mounted runtime layer behind it. `connected` and `needs-input` sessions are never docked.
- `data-docked="false"` (connected / needs-input) — the inspector is a right-edge overlay drawer
  (the historical behaviour).

All header controls (expand / restore / close) and the header "Inspector" toggle are present in
both layouts.

### Open/Expand State

- `data-state="closed"` — hidden (default for connected sessions)
- `data-state="open"` — as a drawer (`data-docked="false"`), an overlay panel ~360px wide floating
  over the terminal without resizing it; as the main pane (`data-docked="true"`), the full-pane
  footprint
- `data-state="expanded"` — fills the full content area to the right of the session list;
  the session list stays visible so the user can switch sessions

State transitions:
- On session select (connected/active): default `closed`; reset `expanded=false`
- On session select (disconnected/inactive): default `open`; reset `expanded=false`
- Toggle button: `closed → open`, `open → closed`
- Expand button: `open → expanded`
- Restore button: `expanded → open`
- Close button: `open → closed`, `expanded → closed`

### Inspector Header

Title "Inspector", plus expand/restore icon button and close icon button.

### Inspector Metadata Section

Opens with the session's name and its Rename control ([Session names](#session-names)). Then all
`SessionEntry` proto fields, empty values omitted. Displayed fields:
- Goal (workflowGoal), Status (status), Repo (repoPath), Session ID (sessionId)
- PID (pid, shown when > 0), Workflow state (workflowState)
- Activity status (activityStatus), Agent (agent), Model (model)
- Created (createdAt), Updated (updatedAt)
- Elapsed (elapsedDisplay), Tool (tool)
- Session type (sessionType)
- LiveKit room (livekitRoom)
- Previous session (previousSessionId)

### Inspector Controls Section

Shown below metadata. Actions depend on session state:
- **Resume** — inactive sessions only (ResumeSession RPC)
- **Delete** — all sessions; two-click confirm required (DeleteSession RPC)
- **Terminate** — active sessions only; stops the agent as a `terminate_session` task via
  SignalSession RPC and holds a **Terminating…** pending state until the stop answers

## Routing

```typescript
SESSIONS_DRAWER_ROUTE = "/sessions"
isSessionsDrawerPath(pathname)                     // /sessions and /sessions/:id
sessionsDrawerPathForSession(sessionId)            // builds /sessions/<encoded-id>
parseSessionsDrawerSessionId(pathname)             // extracts decoded id or null
sessionsDrawerPathForStart(taskId, daemonInstanceId) // builds /sessions/start/<encoded-taskId>?host=<id>
parseSessionsDrawerStart(location)                 // { taskId, host } from that path and its host param, or null
sessionsProjectHomeSetupPath(projectId, { replacing }) // /sessions/project-home/<id>[/replace]
parseSessionsProjectHomeSetup(pathname)            // { projectId, replacing } or null
```

## UI Primitives

Adds to `src/components/ui/`:
- `tooltip.tsx` — shadcn Tooltip (Radix `Tooltip` namespace)
- `scroll-area.tsx` — shadcn ScrollArea (Radix `ScrollArea` namespace)

## RPCs Used

- `ListSessions` — session list with `isActive`, `createdAt`, `repoPath`, `workflowGoal`, `pendingElicitation`; fanned out per-host and merged (see [Cross-Host Active Sessions](#cross-host-active-sessions); liveness is derived client-side from common-room participants, not from this RPC)
- `ConnectSession` / `ResumeSession` — attach to a running or paused session; `StreamResumeSession`
  streams a resume with each start phase reported as it happens (see
  [Inactive session activities](inactive-session-activities.md#reactivating-on-selection))
- `EnsureProjectHomeSession` — the pinned **main** entry: reach or resume the project's recorded main, or set it up (or replace it) from the main variant's start spec (see [Pinned main entry](#pinned-main-entry)); the plain ensure streams as `StreamEnsureProjectHomeSession`, a start-spec ensure stays unary
- `StreamTerminalOutput` / `SendTerminalInput` (`terminal_session.TerminalSessionService`) — gRPC
  terminal stream (claude-cli path)
- `DeleteSession` — delete session (two-click confirm)
- `RenameSession` — name a session or clear its name, on its owning host ([Session names](#session-names))
- `SignalSession` — SIGTERM for active sessions
- `ListPathAccessRequests` / `AnswerPathAccess` — an orchestrator's waiting access requests, and the operator's answer ([Orchestrator Access Requests](#orchestrator-access-requests))

## Inspector Tabs

Two of the strip's tabs are described here:

- **Details** — the metadata + controls section described above.
- **Tools** — per-session tool-call log and an inline invoke panel.

With no tab named in the URL, opening the inspector lands on **PR** when the session's branch has a
pull request (`SessionEntry.pr_number`), otherwise on **Worktree**. A tab the URL names always wins.
See [session-pr-inspector.md § Default tab](session-pr-inspector.md#default-tab) and
[session-worktree-inspector.md](session-worktree-inspector.md).

The rest of the strip is listed under the `inspector` param in
[url-state-routing.md](url-state-routing.md#params).

### Work queue sidebar

A session that **owns a work queue** (`SessionEntry.owns_work_queue`) shows it as a **right sidebar**
(`work-queue-sidebar`, toggle `work-queue-button`), not an inspector tab — `work-queue` is no longer an
`inspector` value, and `?inspector=work-queue` degrades to Details. The sidebar shares the Agent
Activity sidebar's slot (`SessionWithActivitySidebar`): opening one closes the other, and a session
that owns a queue opens on it. It shows the session's own queue in `WorkQueueView` (`tddy-workqueue-web`),
addressed `{ project_id, queue_id: <the session's id>, daemon_instance_id }` on the daemon that holds
the session (`SessionWorkQueueTab` builds the panel in `SessionMainPane`).

The pane opens on **one line** (`WorkQueueStatusBar`, `work-queue-bar`) sized for a phone: the hosts
summary on the left, then the pending-waits and Automations icons on the right. Each opens its full
section in a popover (`HoverPopover`) — on hover with a mouse, pinned open by a tap or click, closed by
a second tap, Escape or an outside click:

- **Hosts** (`work-queue-bar-hosts`) counts the session's roster hosts as **N active** (reachable, and
  running or of unknown power — a daemon reports unknown) and **M stopped** (stopped, failed or
  unreachable); a pulsing yellow dot counts the hosts starting or stopping. Its popover is the
  **Hosts** section (`HostsRosterSection`, `hosts-roster`): one row per host of the session's roster,
  streamed whole by `HostService.WatchHostRoster` on the daemon that holds the session (`useHostRoster`)
  — label, kind, origin ("auto · N sessions" for a host the roster derived through sessions, "manual"
  for one added by hand), state (running / stopped / starting / stopping / failed, or `unreachable`
  with the probe's reason), its scheduled shutdown ("stops 18:30 · in 2 h") with **Extend** +1 h / +4 h
  and **Cancel** where the host's lifecycle advertises them, **Start** / **Stop** where advertised and
  applicable to the state, the host's free disk (low marked; a reading older than 30 min is worded with
  its age) and **Remove**; a host with a running start/stop shows the task's live output inline
  (`TaskLogView`). **Add host** offers the daemon's known hosts and derived hosts that are not on the
  roster yet (`ListKnownHosts` / `ListDerivedHosts`). A work item row carries no disk cell — free disk
  is a property of a host, shown on its roster row.
- **Pending waits** (`work-queue-bar-waits`, counted) — the orchestrator's
  [pending waits](../daemon/project-concept.md), each cancellable.
- **Automations** (`work-queue-bar-automations`, counted) — one read-only row per automation of the
  project, fed by `ProjectService.ListProjectAutomations`. Details:
  [automations § On the web](../daemon/automations.md#on-the-web).

Under the bar, **+ New task** (`work-item-add-btn`) and the queue's **⋯** menu (`work-queue-menu`):
**Show / Hide stack relations** and **Land waves…**.

Tasks stack top-to-bottom, one box per row with a small gap. A row's **first line** leads with one
call to action — the task's **status icon** when it has a session (its shape is the task's status:
planned, branch, draft / open / merged / closed PR, done, on hold, blocked, ready to merge; its colour
is what the session is doing — working, needs input, idle, unreachable), a link to the session; else
**Start session** — then the **full title**, wrapping as it needs, with the PR number and its checks
glued to its last word, and at the row's end the drag handle with the row's **⋯** menu under it. The
row's **⋯** opens like a tooltip and holds **Propagate onto parent** (a task with a branch, where the
daemon can land) and **Set status**: done, on hold, blocked (with a reason), merged, closed, or
derived to clear it, the current reading at its head. A **second line** of badges (files, commits,
behind, Repoint, a planned child's wait on its parent's branch) is rendered only when one shows.

**Finished** tasks (done, merged, closed) are hidden; **Show finished (N)** at the tail of the queue
shows them, and they show anyway when nothing unfinished is left. **PR-stack relations** are hidden
too until shown from the queue's ⋯ menu: then, where `GetWorkQueueGraph` reports a PR-stack line edge
between two tasks, a bracket joins the right sides of their boxes
(`work-item-connector-<parent>-<child>`; stored dependencies are dashed). Hidden or shown, a task bound
to a PR stack (it has a branch or PR, or sits on a line edge) has its drag handle disabled, with a
tooltip; a free task can be dragged, including between stack items, and a drop persists as
`ReorderWorkItem` steps. The user adds, edits and removes work items and starts a session on one through
the view's Start-session dialog. A queue exists only because its session was started with one. See
[PR stacking § Where a stack lives](../coder/pr-stacking.md#where-a-stack-lives).

### Media tabs are offered only where the wire carries video

**VNC** and **Screen Sharing** are published video tracks, so on a host reached over a wire that
carries none they are **absent from the strip** rather than present and disabled — and the panel
dispatch and the `?inspector=` fallback agree with the strip, so a media tab named in the URL
degrades to Details. Details of each feature: [vnc-sessions.md](vnc-sessions.md),
[screen-sharing-sessions.md](screen-sharing-sessions.md).

The gate is the **host's** connection, which the drawer hands the inspector as a required prop. A
dormant session has no session connection at all, so reading one there would answer "no media" to a
question that is unanswerable and strip the tabs from every dormant session. And a common room still
being joined keeps the tabs: the strip would otherwise render seven tabs on load and nine a second
later, reflowing under the operator's cursor. See
[capability gating](../../../packages/tddy-web/docs/capability-gating.md).

### Tools Tab

**Call log**: every `ExecuteTool` RPC call made against the session is durably recorded in
`~/.tddy/sessions/{sessionId}/tool-calls.jsonl` (one JSON record per line, append-only).
The call log survives the in-memory `TaskRegistry` eviction (5 min / 200-entry cap) and
daemon restarts. Each row shows:
- Tool name, status pill (ok / error / running), relative timestamp.
- Expandable detail: **Input** (`args_json`), **Output** (`result_json`), **stdio** (for
  `Shell` tool calls, `stdout` / `stderr` / `exit_code` are embedded in `result_json`).

**Invoke panel**: pick a tool from the `ListExecTools` catalog, edit JSON args seeded from
the tool's `input_schema_json`, click Invoke → calls `ExecuteTool` against the session.
Result or error rendered inline. After a successful invoke the call log auto-refreshes.

**Known limitation**: stdio for background Shell jobs (`block_until_ms: 0`) is non-durable.
Live output is accessible via `TaskService.WatchTask` while the task is in the registry
(~5 min). Once evicted, the log row shows only the `job_id` from `result_json`.

### New RPCs

- `ConnectionService.ListSessionToolCalls(session_token, session_id)` — reads the durable
  JSONL log and returns `ToolCallInfo[]` in chronological order.
- `ConnectionService.ListExecTools` — already existed; used to populate the invoke picker.

## Create Session

A **"+ New session"** button in the `SessionDrawer` header opens a creation form in the
main pane. Clicking it switches `SessionsDrawerScreen` into `"creating"` mode; the drawer
remains visible so the user can see existing sessions while filling the form.

### Session Types

A toggle at the top of the form switches between:

- **Tool** — spawns `tddy-coder` via `StartSession` RPC (requires project + agent)
- **Claude CLI** — spawns the Claude Code CLI directly (requires project + model)
- **Cursor CLI**, **OpenCode**, **Muse Code** — the other registered CLI harnesses (requires project + model)
- **Warp** — spawns Warp's Agent CLI ([Warp CLI session](../daemon/warp-cli-session.md)); requires only
  a project. It shows no **Model** or **Provider** field — Warp's model is chosen inside Warp — and
  sends `sessionType: "warp-cli"` with `model: ""`

### Fields

| Field | Types | Required |
|-------|-------|----------|
| Project | both | yes — dropdown from `ListProjects` |
| Agent/coder | tool | yes — dropdown from `ListAgents` |
| Recipe | tool | no — `<select>` with the workflow recipes (default: `tdd`) |
| Model | claude-cli | yes — dropdown of `CLAUDE_CLI_MODELS` |
| Effort | any CLI agent whose spec declares levels | no — `<select>` (`create-session-effort-select`) beside Model listing the agent's served `AgentInfo.effort_levels`, a **Default** choice first; preselects `default_effort`; hidden for an agent without levels; sends `StartSessionRequest.effort` (field 48), never for a tool session |
| Name | any session type but a tool session | no — text input (`create-session-name-input`); sent trimmed as `StartSessionRequest.display_name` (field 49), omitted when blank — see [Session names](#session-names) |
| Permission mode | claude-cli | no — auto/default/acceptEdits/plan/bypassPermissions |
| Initial prompt | claude-cli | no — textarea |
| Run the agent in tmux | claude-cli, cursor-cli, opencode-cli, muse-cli, warp-cli | no — checkbox (`create-session-tmux-toggle`, one control for every CLI harness type), tri-state (`#target-tmux-default` 2/2): untouched it renders the daemon's default — **on** for a start naming a target (a Coder workspace or SSH host), off on this host — and sends no `run_in_tmux` at all; an explicit on or off renders and sends as chosen across target changes. Sends `StartSessionRequest.run_in_tmux` (field 47) — see [Claude CLI session § tmux mode](../daemon/claude-cli-session.md#tmux-mode-startsessionrequestrun_in_tmux--true) and the harness docs' § tmux mode. Disabled while the sandbox, the sandboxed codebase or a split placement is chosen (the daemon refuses each with it), and choosing one of them clears it to an explicit off, so the request never carries the pair. Switching to a session type without a Sandbox control (opencode, muse, warp, tool) clears the sandbox, and to any type but claude-cli clears the sandboxed codebase, so a placement left on from another type never disables it unseen. Not shown on the [main variant](#main-variant) |
| Branch mode | both | — New branch from base (optional name + base ref) or Work on existing branch (select from `ListProjectBranches`) |
| Create Remote Branch | claude-cli / cursor-cli | no — toggle shown in new-branch mode, **unchecked** by default (pre-checked when starting a PR-stack node); pushes the new branch to `origin` at session start |

The tool binary (`toolPath`) is auto-selected from `ListTools`; shown as a select only
when multiple tools are available.

> **Updated 2026-07-25** — the new-branch option now reads **"New branch from base: `<name>`"**,
> naming the concrete base ref the branch will be created from (`CreateSessionInitialValues.baseBranchLabel`).
> A **"Create Remote Branch"** checkbox (`create-session-create-remote-branch-toggle`, shown only for
> `claude-cli` / `cursor-cli` session types in `new_branch_from_base` mode, **default unchecked** via
> `initialValues?.createRemoteBranch ?? false`; the stack view's Start-session dialog passes `true`) sends `StartSessionRequest.create_remote_branch` (proto
> field 28). When set, the daemon runs `git push -u origin <branch>` after worktree creation
> (`tddy_core::worktree::push_new_branch_to_origin`) and records `Changeset.remote_pushed = true`; a
> push failure fails session start (no fallback).

> **Updated 2026-07-26** — `CreateSessionInitialValues.selectedBranch` pre-fills the **Work on existing
> branch** select, honoured only when `branchIntent === "work_on_selected_branch"`. It is what lets a
> caller open the dialog pre-set to *resume* a branch that already exists instead of creating one — see
> [§ Project stack view § Start session CTA](#start-session-cta).

### Recipe Dropdown

The recipe `<select>` lists the workflow recipes (constant `WORKFLOW_RECIPES` in
`packages/tddy-session-create-web/src/createSessionRecipes.ts`): `tdd`, `tdd-small`, `bugfix`,
`free-prompting`, `grill-me`, `review`, `merge-pr`. Defaults to `tdd`. No stack recipe is offered: a
stack is a project record, planned in the [project stack view](#work-queue-view).

### Stack parent

The form offers no stack picker of its own. A child of a planned PR is started from that PR's row in
the [project stack view](#work-queue-view), which opens the form with `initialValues.stackParent`
and `workItemId` already named; `StartSession` carries them as `stackParent` (proto field 15) and
`workItemId`. The host that owns the stack parent is found from the session list
(`stackParentDaemonInstanceId`); a failed session-list read is shown as
`create-session-sessions-load-error`.

For **tool** sessions the daemon threads `stackParent` as `--stack-parent <id>` to the spawned
`tddy-coder` process, setting `Changeset.orchestrator_session_id` on the child. For **claude-cli**
sessions it writes `orchestrator_session_id` into the child's `changeset.yaml` directly and resolves
the base through the stack (`resolve_chain_integration_base_ref_from_parent_session_on`).

### Start progress

Creating a session may clone the project, cut a worktree and, when asked, build a semantic index
before the agent launches. Nothing on that path gives up on a timer: a start ends when it succeeds,
when it fails (and the error names the cause), when its host goes silent, or when the operator cancels
it in its Progress tab.

The create pane and the PR-stack **Start session** dialog stream their start and hand it off as
soon as the host names its task: the pane leaves for the start's Progress tab and the dialog
closes, the start's row appears in the list, and a screen-level hand-off store keeps reading the
stream after the form has gone. The pane shows no step list of its own. A refusal before the task
keeps the form open with the daemon's reason. The tab folds the start task's tagged log into the
step list and shows every log line as it arrives — see [A start's Progress tab](#a-starts-progress-tab).

The same stream carries each attachment's materialisation progress; see
[Session attachments](../coder/session-attachments.md#streamstartsession--start-with-materialization-progress).
For a start this browser handed off, the tab also shows each attachment's latest materialising
percent from the handed-off stream; the start task's log carries no such line, so other viewers
do not see it.
A start loads no code index. Once the session exists, the session header follows its worktree's code
index: [Indexing indicator](session-code-pane.md#indexing-indicator), which reads *Index not loaded*
until a first use (the Code pane opening, a navigation request, the session agent's first code-tool
call) loads it. The indicator follows the **worktree**, not the session's start, and shows a load
whoever started it, including after the host restarted. It only watches: it never starts a load, nor
the index daemon. When its watch ends — no index daemon is running yet, or it stopped — it shows nothing
and watches again after 1 s, 2 s, 4 s … up to 30 s, so a load started later appears within that wait; a
watch the host refuses is not repeated, and the indicator names why.

#### Cancel

A start is cancelled from its Progress tab, not from the form: **Cancel** there calls `CancelTask`
for the task the start runs as, on the host that runs it. The host stops its work and removes what
the start created, on every host involved — including the branch the start cut for a new-branch
session (see
[Background tasks § Session starts run as tasks](../daemon/background-tasks.md#session-starts-run-as-tasks)).
A start that ends cancelled stays in the tab as cancelled, with **Dismiss** back to the list. A
finished start cannot be cancelled (use Delete).

### Main variant

The [settings pane](#project-settings-pane) renders the form as its **main** variant
(`CreateSessionPane.projectHome`: `projectId`, `daemonInstanceId`, `onStart`):

- The project and host are fixed. The host and project selects, branch mode, PR-stack parent,
  attachments and the placement controls (sandbox, managed codebase, sandboxed codebase, split) are
  not shown: main always runs managed on its project's home worktree on that host.
- The session-type toggle shows every type. Only **Claude CLI** can be chosen, and it is selected
  when the form opens. Every other type is disabled, with its reason listed under the toggle
  (`create-session-type-reason-<type>`, `whyMainCannotRun` in `projectHomeSessionTypes.ts`):
  - **Cursor CLI** has no tool allowlist, so it could still use its own file tools;
  - **Tool**, **OpenCode**, **Muse Code** and **Warp** cannot run in managed-codebase mode.
- Model, provider account, permission mode and initial prompt are offered as for Claude CLI.
- The submit button reads **Start main session**. It hands `buildProjectHomeStartSpec(form)`
  (`createSessionRequest.ts`), the Claude CLI start request without project, branch or placement
  fields, to `onStart` instead of calling `StreamStartSession`; a rejection is shown in the form.

### Post-Create

On success, `SessionsDrawerScreen` navigates to `/sessions/:newId` and auto-attaches
(same behaviour as clicking an active session in the drawer).

A handed-off start that ends because another session already owns the requested branch offers
its three choices in its Progress tab (switch to the owning session / add a second agent on that
branch / name a different branch), each a new handed-off start, instead of silently creating a
`<branch>-1` suffixed branch. See [Session Branch Conflict](../daemon/session-branch-conflict.md).

A handed-off start refused because its target has no tmux — the daemon's `FAILED_PRECONDITION`
naming tmux, for a start that did not explicitly opt out — offers **Start without tmux** in its
Progress tab, re-running the identical start once with `run_in_tmux = false`. A refusal before
the start has its task keeps the form open with the daemon's reason.

### Component

`CreateSessionPane` (`packages/tddy-session-create-web/src/CreateSessionPane.tsx`) — props include
`onHandedOff(start)`, called once the start has its task; `onCreated(sessionId)` runs once the
handed-off start succeeds. The PR-stack dialog (`CreateSessionDialog`) passes `onHandedOff`
through and closes on it; its `onCreated` still runs on success, so the work queue binds the
work item to the session once it exists.

### RPCs Used (Create Session)

- `ListProjects` — project dropdown
- `ListTools` — auto-select tool binary
- `ListAgents` — agent dropdown (tool sessions)
- `ListSessions` — populate the PR stack parent picker and the stack-base picker from one fetch (best-effort; failure hides both)
- `ListProjectBranches` — branch dropdown when "work on existing branch"
- `StreamStartSession` — create + start the session, handed off on `started` and ending with the result; `CancelTask` is called from the start's Progress tab, not the form

## PR-Stack Session Grouping

> **Added: 2026-06-26** — Sessions that are children of a PR-stack orchestrator are now
> displayed nested under their orchestrator in the drawer.

### Data Model

`SessionEntry.orchestratorSessionId` (proto field 21, `string`) carries the back-reference
from a child session to its PR-stack orchestrator. The daemon populates it from
`Changeset.orchestrator_session_id` via `session_list_enrichment.rs`. Empty string for
non-child sessions.

### Grouping Logic

`groupSessionsByStack(sessions, order)` (in `packages/tddy-session-web/src/utils/sessionStackGroups.ts`)
sorts the list by `order` (newest-started first by default) and folds it with
`sessionStackForest` (`packages/tddy-session-web/src/agentTree.ts`, beside the inspector's
`subagentSessionNodes`) into `rows`:

- A **top-level row** is every session no listed session started: plain sessions, orchestrators,
  and orphan children whose orchestrator is not in the list.
- Each row carries the sessions that name it as `orchestratorSessionId`, recursively, in the same
  order — so children follow their starter, newest first in the active partition.
- Every session appears exactly once. A session naming itself is a top-level row; sessions whose
  links only form a cycle are entered at their first member and listed after the other rows.

### Drawer Rendering

`SessionDrawer.tsx` renders:

```
<div data-testid="sessions-drawer-stack-{orch-id}">
  <SessionDrawerItem session={parent} />            ← orchestrator row
  <details><summary /></details>                     ← the fold toggle
  <SessionDrawerItem session={child} depth={1} />   ← each descendant, depth-first,
  <SessionDrawerItem session={grandchild} depth={2} />  indented by its depth
</div>
```

A top-level row that started nothing renders as a plain `SessionDrawerItem`, with no toggle.

- `open` attribute: groups start expanded.
- Clicking `<summary>` collapses/expands the group (native browser `<details>` behaviour).
- `SessionDrawerItem` uses the `depth` prop to set `data-depth` and left-padding, giving
  child sessions a visual indent.
- Orphan children (orchestrator absent from list) render as top-level rows without a group.

### Stack Parent Picker

See [PR Stack Parent Picker](#pr-stack-parent-picker) in the Create Session section above.

## Session Agents (Peer Agent Sessions)

A session detail view (`SessionMainPane`) lists the selected session's **peer agent sessions** —
child sessions linked back to it by `SessionEntry.orchestratorSessionId` (the same field the
PR-stack grouping above uses), each running its own agent backend. The operator switches between
them from the session detail view. There is **no agent-to-agent messaging** — the operator
coordinates them.

> **Updated 2026-08-29 — two different things are called "agent" in this pane, and the header
> button now means the second one.** A **peer** is a whole session, and it arrives from the *agent*
> side: a managed workflow calling [`spawn_conversation`](../coder/spawn-conversation.md), or a
> PR-stack orchestrator spawning a child for a planned PR
> ([PR stacking](../coder/pr-stacking.md)). A **roster agent** is not a session at all — it is a
> specialized agent attached to *this* session
> ([session agent roster](../daemon/session-agent-roster.md)), and it never appears in the peer
> list. The **Add agent** button used to produce the first and now produces the second: the
> peer-spawn flow it drove, its `#/sessions/:id/add-agent` route and `CreateSessionPane`'s peer mode
> are all gone. The two are easy to confuse, so the distinction is worth holding onto — nothing the
> header button does adds a row to the peer list below.

### Add agent

`SessionMainPane`'s header carries an **"Add agent"** button
(`data-testid="session-agent-attach-btn"`, a peer of the `Code` / `Inspector` / activity-overlay
toggles). It **attaches a roster agent to the session on screen** and opens a conversation tab with
it — it does not create a session. The button is only rendered when the pane holds a daemon client:
there is no attach without one, and offering a control that cannot act is worse than not offering
it.

The flow is picker → attach → tab:

1. **Pick.** Clicking the button opens `AgentPicker` (`session-agent-picker`) below the header —
   the same component the Inspector's Agent roster pane mounts, extracted so there is exactly one
   picker and an operator is never told two different things about the same catalog. It is a
   **fan-out**: `ListSubagents` carries no routing field and a daemon answers only for its own defs,
   so the picker reads its home host through the app's transport and addresses every other
   common-room daemon over LiveKit RPC (`useAvailableAgents` over `useHostFanOut`). One host failing
   to answer costs one error row (`session-agent-picker-host-error-<daemonInstanceId>`) and leaves
   the other hosts' agents on offer.
2. **See the cost, then confirm.** Each option
   (`session-agent-picker-option-<agentId>`, with the owning host beside it under
   `…-option-<agentId>-host`) is offered under its **qualified** `name@daemon_instance_id` — two
   hosts routinely offer a def called `explorer`, and only the qualified id says which one. Picking
   one states what the main agent loses (`session-agent-picker-withdrawal-warning`): every tool in
   the def's `replaces` list stops being callable by the main agent for as long as the agent stays
   attached. **Attach** (`session-agent-picker-confirm-btn`) confirms; **Cancel**
   (`session-agent-picker-cancel-btn`) dismisses without attaching.
3. **Attach.** Confirming calls **`AttachSessionAgent`** with the current session's `sessionId` and
   its facilitating `daemonInstanceId`, and the picked agent's qualified `agentId`. The facilitating
   daemon runs a local roster entry in-process and forwards a remote one to its owning host, so the
   web never has to know which host answered. A refusal is rendered in the picker
   (`session-agent-attach-error`) and the picker stays open; only a successful attach closes it. The
   confirm control is disabled while an attach is in flight, because whether a second tab is needed
   is decided from the state visible when the attach *resolves* — two attaches of the same agent
   racing would both find no conversation open.
4. **Talk.** A successful attach mints a `conversation_id`, adds a **conversation tab** to that
   session's [tab strip](session-terminal-tabs.md) and focuses it. The id is minted in the browser
   with `randomUuid` (`src/lib/randomId.ts`) and never `crypto.randomUUID`, which is `undefined` on
   the plain-http LAN origins this app is routinely served from; `OpenAgentConversation` accepts a
   caller-chosen id precisely so the caller can still name — and therefore cancel — what it opened.

Attaching an agent that already has a tab open **focuses that tab** instead of opening a second one.
A repeat `AttachSessionAgent` is a no-op on the roster, so a second tab would claim something the
daemon did not do.

#### The conversation tab

| Element | Test id |
|---|---|
| Tab | `sessions-agent-tab-<conversationId>` |
| Tab close control | `sessions-agent-tab-<conversationId>-close` |
| Tab body (mounted pane) | `sessions-agent-pane-<conversationId>` |
| Transcript | `agent-conversation-transcript` |
| One turn | `agent-conversation-turn-<index>` |
| Composer input | `agent-conversation-input` |
| Send | `agent-conversation-send-btn` |
| Failure line | `agent-conversation-error` |

Tabs are keyed by the **conversation** id, not the agent id: an agent can be attached with no
conversation open, and closing a tab cancels a conversation, not an attachment. The close control is
a *sibling* of the tab button rather than a child — nesting it would make closing a conversation
also a request to look at it, and would put a ✕ inside the tab's accessible name.

The body is `SessionAgentConversationPane`, driven by the `useAgentConversation` hook:

- **`OpenAgentConversation` is issued by the tab's body, not by the header.** One owner for the
  conversation's whole life is what keeps exactly one open per tab — the header opening it as well
  would open every conversation twice — and it is what makes a failed open surface in the tab that
  holds it rather than in a picker that has already closed.
- Sending a prompt calls **`PromptAgentConversation`**. Its `content_chunk` frames accumulate into a
  single agent turn; the final frame's `stop_reason` closes it. A turn carries `data-role`,
  `data-complete` and `data-stop-reason`, and the speaker's name is rendered as a sibling of the
  turn rather than inside it, so an **empty answer reads as an empty completed turn** — the daemon
  guarantees exactly one frame, and "said nothing" must never render as "nothing arrived".
- The composer is closed while an answer is still arriving. A second prompt sent into a live stream
  would strand itself mid-answer and merge two answers into one turn. The gate is in the send
  handler, not on the button, because the button is not the only way in — Enter is.
- A failed open and a failed prompt are each named on their own line. Neither is ever shown as an
  empty transcript, and a failed prompt keeps the operator turn that provoked it.
- Closing the tab unmounts the body, which calls **`CancelAgentConversation`**, and focus returns to
  the Agent terminal tab. The cancel waits on the open it is cancelling: landing first would have
  the daemon answer `NOT_FOUND` for a conversation it had not created yet, and the open would then
  land behind it, leaving an agent session running with nothing left to cancel it.
- Switching tabs or sessions tears nothing down. Every open conversation's body stays mounted and is
  hidden by `display: none`; the visible one is positioned `absolute inset-0` at `z-index: 3` over
  the terminal, stated inline because the terminal states its own stacking inline too and a
  conversation under a still-painting terminal is one the operator cannot type into.

The open conversations and the focused one are held **in `SessionMainPane`**, keyed by session id,
rather than inside `SessionRuntime`: a runtime is backgrounded and not unmounted on a session
switch, and must come back with its conversations intact.

This is a live conversation, never a replay. It is deliberately **not** the Agent Activity overlay
or the [agent activity pane](agent-activity-pane.md), which replay a *session's* recorded ACP
transcript: a roster agent has no session directory and no transcript, so the main agent's own use
of its sub-agents stays visible only as the roster row's status badge and last-activity line.

"Switching sessions tears nothing down" rests on the runtime layer keeping **one slot in the element
tree** in every base-view case — shown, hidden behind a workflow view or a dormant session's
transcript, or absent only because nothing is attached. React unmounts a subtree that moves, and
unmounting a conversation's body cancels its conversation. See
[session-agent-conversation.md](../../../packages/tddy-session-web/docs/session-agent-conversation.md) for
the invariant a refactor here has to preserve.

#### Known limitations

- **Opening the create-session pane still ends every open conversation.** That path replaces the
  whole session-detail block rather than the base view, so the runtime layer — and every conversation
  body under it — unmounts. The tabs survive in state and re-open under ids the daemon has already
  cancelled. Switching *sessions* is unaffected.
- **The button is offered where there is no tab strip.** A workflow, PR-Stack or dormant session has
  no runtime area to put a tab in, so the attach succeeds and nothing visible happens. The agent *is*
  attached — it shows in the Inspector's Agent roster — there is just no way to talk to it there.

Both are tracked in [docs/dev/TODO.md](../../dev/TODO.md).

### Where a session's subagents are listed

The detail pane carries **no** peer list of its own. A session's subagents — the sessions with
`orchestratorSessionId === selectedSession.sessionId` — are a branch of the tree in the Inspector's
**Agents** tab, beside the roster agents attached to the same main agent
([session-agent-roster.md](../daemon/session-agent-roster.md) § Web UI). The tab is the one place the
question "who is working for this agent?" is answered, and it answers it with the *inferred*
`SessionEntry.agent_status` — what the agent inside that session is doing — rather than with
`SessionEntry.status`, which is the session's lifecycle string and says nothing about its agent.

`SessionMainPane` still owns the **Switch** wiring: a subagent row's Switch reaches it as
`onSwitchPeer`, and it selects that session in the drawer exactly as before, focusing its runtime.

> A peer and a PR-stack child are still indistinguishable in the tree (both are children via
> `orchestratorSessionId`). A future filter could distinguish by recipe.

### Reused infrastructure

- `SessionEntry.orchestratorSessionId` (proto field 21) — the back-reference from a child to its
  orchestrator, which is the whole of how the subagent tree is discovered: no new RPC, just the
  `ListSessions` poll the drawer already runs, folded recursively by `agentTree.ts`.
- `SessionsDrawerScreen.onChildSessionStarted` — the optimistic drawer overlay, so a child spawned
  from the project stack view appears without waiting for the next poll.
- `AttachSessionAgent` / `OpenAgentConversation` / `PromptAgentConversation` /
  `CancelAgentConversation` (`session_agents.SessionAgentService`) — the roster and conversation
  RPCs behind **Add agent**, all of which already existed and were already reachable with a
  `session_token`.

No proto or daemon changes; no new external dependencies. Both halves are tddy-web-only.

## Per-Workflow Session Views

> **Added: 2026-07-01** — a session's `recipe` can now select a fully custom main-pane
> screen instead of the terminal.
>
> Chat is the default surface for **every** tddy-coder workflow: every `tool` workflow recipe opens the
> single-pane full-screen [Workflow Chat Screen](#workflow-chat-screen) — including a session still
> recorded with the retired `pr-stack` recipe, which no longer resumes. `claude-cli` / `cursor-cli`
> PTY sessions keep the terminal (they have no Presenter).

### View registry

`SessionMainPane.tsx` gains a resolution step before the existing
`isConnected ? <terminal> : <placeholder>` branch:

```typescript
const customView = resolveWorkflowView(selectedSession);
if (customView) return customView;
```

`resolveWorkflowView(session)` (`packages/tddy-session-web/src/workflowViews.tsx`) is a small
registry keyed by `session.recipe` and `session.sessionType`:

```typescript
resolveWorkflowView({ recipe: "pr-stack", sessionType: "tool" }) → <WorkflowChatScreen session={...} />  // retired recipe
resolveWorkflowView({ recipe: "tdd", sessionType: "tool" })   → <WorkflowChatScreen session={...} />
resolveWorkflowView({ recipe: "tdd", sessionType: "claude-cli" }) → null  // terminal (PTY, no Presenter)
resolveWorkflowView({ recipe: "", sessionType: "claude-cli" }) → null      // terminal
```

The gate for the generic chat screen (`sessionPaneIsWorkflowView`) is a session type whose served
launch kind is `tddy_coder` (`tool`; [Session types are declared](../daemon/session-agent-roster.md#session-types-are-declared)),
or a legacy record's empty one, with `recipe != ""` — only tddy-coder sessions run a Presenter/ACP
surface the chat can reach, so a `claude-cli` /
`cursor-cli` session keeps the terminal even when it carries a managed `recipe`. No recipe has a
screen of its own.

Custom views own their own connection/chrome and render **in place of** the terminal
container — they are not gated on `attachment.status`; a workflow session shows its chat screen
whether or not a terminal is attached, since the whole point is that the operator never needs the
raw terminal for these workflows. Non-tool sessions are unaffected: the existing terminal /
placeholder behaviour is the fallback when no custom view is registered.

### Data source

`SessionEntry.recipe` (proto field 22) and `SessionEntry.sessionType` (proto field 17), both
already surfaced for the create-session form / inspector, are the routing keys — no new field was
needed to decide *which* view opens.

## Project stack view

One project stack, opened by its address at `#/sessions/project/<projectId>/stack/<stackId>`, with
its planned PRs rendered full width. Lets the operator plan the stack ("+ New planned PR", "New
stack"), read each PR's live state, and start, repoint, reorder and pull-base its nodes. See
[PR stacking § Opening a project stack by id](../coder/pr-stacking.md#opening-a-project-stack-by-id).

**Component:** `WorkQueueView` (`packages/tddy-workqueue-web/src/WorkQueueView.tsx`,
`data-testid="work-queue-view"`), with `WorkItemList` / `WorkItemRow` subcomponents.

### Planned-PR list

Reads the stack's `Stack` (see [PR stacking § Stack data model](../coder/pr-stacking.md#stack-data-model))
from the `work_queue_json` (a JSON-serialized `Stack`) of `WatchWorkQueue` — opened on the host that holds
the queue, a snapshot then one per change, whoever makes it — and renders one row per `WorkItem`. A queue
that cannot be loaded says why instead of reading as empty; a dropped watch keeps the list and reconnects
([PR stacking § The queue view stays current](../coder/pr-stacking.md#the-queue-view-stays-current-added-2026-11-24)).

> **Updated 2026-08-01** — rows render in the order the plan **persists** (`WorkItem.display_order`),
> not in `Stack::topo_order`. The reading order and the dependency graph are different facts, and
> deriving one from the other meant a merge, a repoint or a re-parenting silently moved a row the
> operator was reading. `orderWorkItems` falls back to `topoSortWorkItems` **wholesale** for a plan
> that carries no positions at all (a plan authored before this existed); a half-numbered plan takes
> the same fallback, since interleaving real positions with invented ones can render a child above its
> parent. See [PR-Stack live status § Persisted display order](../coder/pr-stack-live-status.md#persisted-display-order).

**Row anatomy** *(2026-08-01)* — a row is a collapsed summary that expands to its full detail:

| Region | Contents | Visibility |
|---|---|---|
| Summary header | the toggle (`pr-stack-row-toggle-<nodeId>`, carrying the title and `aria-expanded`), the badge strip, and the CTA slot | always |
| Detail body (`pr-stack-row-details-<nodeId>`) | description, branch / planned branch, base branch, worktree, node id, parents, child recipe, child state, bound child session, conflicted paths, and the reorder + pull controls | **hidden, never unmounted** |
| Footer | `pr-stack-start-warning-<nodeId>`, `pr-stack-repoint-error-<nodeId>`, `pr-stack-sync-error-<nodeId>`, `pr-stack-reorder-error-<nodeId>` | always |

The detail is hidden with `display:none` rather than unmounted, so expansion, scroll position and the
branch poll set all survive a collapse — and every existing information contract keeps holding. Errors
and blockers sit **outside** the collapse boundary: a reason the operator must expand a row to find is
the dead end D16 exists to remove. The badge strip and CTA are siblings of the toggle, never nested
inside it — a button within a button would swallow the Start-session click.

The detail carries the node's **branch name** (`pr-stack-branch-<nodeId>`) or, when no branch exists yet,
its `branchSuggestion` marked as **planned** (`pr-stack-planned-branch-<nodeId>`, rendered as
`planned: <name>`) — a suggestion names no ref, so the two are never shown the same way — plus the live
**worktree** (`pr-stack-worktree-<nodeId>`) and the **base branch** its child worktree would be created
from (`pr-stack-base-branch-<nodeId>`), whatever its startability. The summary strip carries the
**in-progress** badge, the **PR** link/state (`pr-stack-pr-link-<nodeId>` / `pr-stack-pr-state-<nodeId>`)
or **"PR status unavailable"** (`pr-stack-pr-unavailable-<nodeId>`, reason as its `title`), and the
base-sync badge below. All of it is resolved by branch through the `QueryBranch` RPC (`useQueryBranch`,
per-branch polled). See
[PR-Stack live status § QueryBranch](../coder/pr-stack-live-status.md#api-surface).

**The spawned indicator opens its session** *(2026-08-01)*. When the node's bound child session resolves,
the status chip is **wrapped** (not replaced) in `pr-stack-session-<nodeId>`, which selects and attaches
that session exactly as clicking it in the drawer does. Resolution prefers the session the plan records
and falls back to the branch's current owner, each guarded on the session being one the drawer knows; when
neither resolves the chip stays plain text, because a control that selects nothing is worse than no
control. Navigation is in-app — the PR link remains the row's only new-tab affordance.

The URL follows. `onOpenSession` is wired to the drawer's own `handleSelectSession`, which since
[#374](url-state-routing.md) navigates rather than only setting state — so opening a session from the
panel is URL-addressable and back-button-able for free, with no PR-stack-specific routing. (This was
a documented gap when the panel shipped; the drawer-wide change that closed it landed the same day.)

**Base-sync badges** *(2026-08-01)*, in the summary strip, mutually exclusive:

| State | Badge |
|---|---|
| Behind by N commits, no conflicts | `pr-stack-base-behind-<nodeId>` — "N behind `<base>`" |
| Would conflict | `pr-stack-base-conflicts-<nodeId>`; the paths in the detail (`pr-stack-base-conflict-paths-<nodeId>`) |
| Contains every commit on its base | `pr-stack-base-in-sync-<nodeId>` |
| Comparison could not be made | `pr-stack-base-sync-unavailable-<nodeId>`, reason as its `title` |
| Poll has not answered / older daemon | nothing |

An unavailable comparison is **never** rendered as clean, and "in sync" is a badge rather than silence —
otherwise a healthy row and a row whose poll has not answered would look identical.

**Row controls in the detail** *(2026-08-01)*:

- **Reorder** — `pr-stack-move-up-<nodeId>` / `pr-stack-move-down-<nodeId>`, disabled at the ends of the
  rendered order and while a reorder is in flight, backed by `ReorderWorkItem`.
- **Pull from base** — `pr-stack-sync-merge-<nodeId>` ("Merge N commits from `<base>`", singular at 1) and
  `pr-stack-sync-rebase-<nodeId>`, backed by `PullBaseIntoBranch`. Offered **only** when the row is cleanly
  behind and owns a branch: not at zero commits, not on conflicts, not on an unavailable or unarrived
  comparison. Both disable together while either runs — a concurrent merge and rebase of one branch is
  destructive, not merely wasteful. Merge is the default; rebase is the operator's explicit choice.
- **Dirty worktree** — when the branch's worktree holds uncommitted tracked changes, clicking a pull
  control opens `work-item-dirty-worktree-dialog` naming those paths, offering to commit and push them
  first. Cancelling calls nothing at all.

**The CTA slot holds exactly one of two things**, and a blocked row carries its warning *beside* the
CTA rather than in place of it:

| Node condition | CTA slot | Warning |
|---|---|---|
| No `session_id`, base branch present on `origin` (or the node is a root) | **"Start session"** button (`pr-stack-start-session-<nodeId>`), enabled | — |
| No `session_id`, base branch absent from `origin` / no ancestor branch / a branchless non-merged parent | the same button, **disabled**, with the reasons as its `title` | `pr-stack-start-warning-<nodeId>`, one line per blocking reason |
| `session_id` set, and the branch resolution has not arrived or reports a session | status chip (`pr-stack-status-chip-<nodeId>`) from `pr_status.phase` / `child_state` | — |
| `session_id` set, and the resolution reports **no** session (orphaned) | **"Start session"** button again, pre-filled to resume the node's branch | — |

> **Added 2026-07-26** — a node that already owns a branch is never blocked (its spawn resumes that
> branch and fetches nothing), and a base whose resolution has not arrived is *unknown*, never missing.
> `isNodeOrphaned` / `branchlessNonMergedParent` / `resolveWorkItemBase` are the pure modules behind those
> states; see
> [PR-Stack live status § Startability before the spawn](../coder/pr-stack-live-status.md#startability-before-the-spawn-added-2026-07-26).

> **Revised 2026-07-26** — the blocked state no longer **replaces** the row's contents. It used to
> render a `pr-stack-missing-branch-<nodeId>` indicator in place of the button, which cost the operator
> the CTA and gave them no action; that test id is **gone**. The row now keeps everything it has, the
> button is disabled with its reasons, and a **Repoint** control sits beside it — see
> [PR-Stack live status § Repointing a dead-end planned PR](../coder/pr-stack-live-status.md#repointing-a-dead-end-planned-pr-added-2026-07-26).
> The Repoint control reads **"Repoint to `<target>`"** (`pr-stack-repoint-<nodeId>`), is disabled while
> its call is in flight, and reports a refusal inline as `pr-stack-repoint-error-<nodeId>`.

**"+ New planned PR" can start the node's session too** *(2026-08-13)*. The add form
(`work-item-add-form`) carries two submits: **"Add planned PR"**
(`work-item-add-submit-btn`), which only appends the node, and **"Add & start session"**
(`work-item-add-start-btn`), which appends it and then opens the same
[Start session](#start-session-cta) dialog the new row's CTA would open — pre-filled identically —
so adding a PR and starting work on it is one action rather than a hunt for the row that was just
added. The node is identified by `AddWorkItemResponse.node_id`, named by the daemon rather than
inferred by diffing the returned plan: the orchestrator agent appends to the same stack, so one
response can carry several ids the panel has never seen. A response whose plan does not contain the
node it named still updates the list — the node was appended — but starts nothing and says so in the
form's error strip. See
[PR stacking § Add and start in one step](../coder/pr-stacking.md#add-and-start-in-one-step-added-2026-08-13).

### Start session CTA

Clicking "Start session" on a node opens the shared **`CreateSessionDialog`** — the
same `CreateSessionPane` form the sessions drawer uses — **pre-filled** from the node and its
orchestrator, so the operator can review and adjust before spawning:

- `projectId` and host (`daemonInstanceId`) come from the orchestrator session.
- `stackParent` = this orchestrator session's id; `sessionType` = `"claude-cli"`.
- Branch mode depends on whether the node already **owns** a branch *(2026-07-26)*:
  - **no branch** → `new_branch_from_base`, `newBranchName` = the node's `branchSuggestion`.
  - **owns a branch** (the orphaned-recovery case) → `work_on_selected_branch` with
    `CreateSessionInitialValues.selectedBranch` = that branch, so the session **resumes** it. The
    branch, its worktree and its remote ref outlive the session that made them, so
    `new_branch_from_base` would fail on "branch already exists" — which is exactly the node this
    recovery path exists for. `CreateSessionPane` honours `selectedBranch` only in that mode.
- `baseBranchLabel` = the node's concrete base branch — derived from its stack position by
  `deriveStackBaseBranch(node, nodes, defaultBranch)` (the nearest non-merged ancestor that owns a
  **created `branch`**, collapsing to the project default for a root or all-merged node) — so the
  dialog reads **"New branch from base: `<predecessor branch>`"**. A parent holding only a
  `branchSuggestion` is passed over like an absent one: a suggestion names no ref, so previewing it
  would promise a base the daemon's branch-gated spawn then refuses.
- `createRemoteBranch: true` — pre-checked here (the general default is unchecked), so submitting also pushes the new branch to `origin` (see
  [Create Session § Fields](#fields)).
- Initial prompt = the node's title + description.

Submitting issues the existing `ConnectionService.StartSession` RPC (no new RPC surface — `recipe`
and `work_queue_parent` were already added for the [parent picker](#pr-stack-parent-picker) in #246) and
fires `onChildSessionStarted` so the drawer optimistically shows the child row.

The daemon's existing chain-base-ref resolution (`resolve_chain_integration_base_ref_from_parent_session_on`)
derives the child's base branch from the node's *parents* in the stack — `origin/<parent-branch>`
when the node has an unmerged parent, collapsing to the default branch once all parents are
merged (`effective_base_ref`, [PR stacking § assess decision algorithm](../coder/pr-stacking.md#assess-decision-algorithm-priority-order)).
After the child is spawned, the node is linked via `link_work_item_to_session` and the
row updates from CTA to status chip on the next session-list refresh.

## Workflow Chat Screen

The custom screen for every tddy-coder `tool` workflow session (`tdd`, `tdd-small`,
`bugfix`, `free-prompting`, `grill-me`, `review`, `merge-pr`). Replaces the terminal with a single,
full-screen chat window — no second pane. The operator drives the workflow entirely by prompting and
answering clarifications.

**Component:** `WorkflowChatScreen` (`packages/tddy-workqueue-web/src/WorkflowChatScreen.tsx`) — a thin
single-pane wrapper that derives its own presenter LiveKit room from the session's attachment
(the media port's `usePresenterRoom`) and mounts the reusable [`AgentChat`](#agent-chat)
over the **ACP mirror** (`acp`), matching tddy-coder's ACP-agent direction. Root
marker: `data-testid="workflow-chat-screen"`.

## Agent Chat

`AgentChat` is the recipe-agnostic chat window. It is a thin
UI over a session's remote agent and knows nothing about PR stacks — any recipe can mount it. It
speaks one of two wire protocols over the same LiveKit session connection, chosen by an `acp` prop:
the default Presenter `TddyRemote.Stream`, or the ACP protobuf mirror `AcpService.Session` (see
[acp-protobuf-rpc](../coder/acp-protobuf-rpc.md)). **The workflow chat uses ACP** (`acp`), at full
behavior parity with the Presenter path.

- **Inputs:** `room: Room | null` + `livekitServerIdentity` select the LiveKit transport target;
  `placeholder` is display-only; `acp` selects the ACP transport. There is no dependency on
  `SessionEntry` or any stack type.
- **Behavior:** inbound agent output chunks are merged into one growing agent bubble (mirroring
  the TUI's `AgentOutputActivityLogMerge`); a select / multi-select clarification renders a
  clarification panel; outbound text starts (first message on a fresh connection) or nudges the
  workflow.
- **Export:** an "Export" button downloads a plain-text transcript with ISO timestamps, merging
  chat messages and clarification (elicitation) points into one chronological timeline
  (`chatTranscript.buildChatTranscript` + `downloadTextFile`) — so an operator can see what the
  agent did and when, including where it paused for input. Works on both transports.
- **Test ids:** `agent-chat-*` (e.g. `agent-chat-messages`, `agent-chat-message-<i>`,
  `agent-chat-input`, `agent-chat-option-<i>`, `agent-chat-export-btn`), centralized in
  `cypress/support/testIds.ts`. Storybook: `tddy-storybook`'s `src/tddy-chat-web/AgentChat.stories.tsx` (empty / streaming / select /
  multiSelect / error / connecting).

**Hooks:** `useAgentChat(room, serverIdentity)` owns the `TddyRemote.Stream` bidi RPC;
`useAcpSession(room, serverIdentity)` is its ACP counterpart over `AcpService.Session`. Both return
the identical `UseAgentChatResult` — `messages`, `elicitations`, `sendPrompt`, `pendingQuestion`,
`answerSelect` / `answerOther` / `answerMultiSelect`, and the `streamError` / `sendError` /
`workflowError` surfaces — so `AgentChat` renders either through a shared `AgentChatView`.

### New RPCs / proto fields used

- `WatchWorkQueue` `WorkQueueSnapshot.work_queue_json` — JSON-serialized `Stack` for the planned-PR list, live.
- `TddyRemote.Stream` (existing) — chat window transport.
- `ConnectionService.StartSession` (existing, `recipe` + `work_queue_parent`) — the Start session CTA.

## Session Traffic Strip

> **Relocated: 2026-07-21** — The traffic readout has moved into the screen-level bottom
> **Host Stats Footer** (see [host-stats-footer.md](./host-stats-footer.md)), alongside new
> host-level disk and CPU indicators. It is no longer rendered in the top header row.
>
> **Data-plane rescoped: 2026-07-24** — The data-plane half of the readout now aggregates the
> per-session terminal byte tap across **every attached runtime** (focused + backgrounded), not
> just the focused session's LiveKit room. See § Metering scope below.

A thin `flex-shrink-0` strip showing live RPC throughput and connection health for the
selected session.

### Display

The strip shows five values:

| Field | Description |
|-------|-------------|
| ↓ rate | Live inbound throughput in B/s (or kB/s, MB/s) averaged over the last ~2 s |
| ↑ rate | Live outbound throughput |
| ↓ total | Cumulative session bytes received |
| ↑ total | Cumulative session bytes sent |
| Ping | Round-trip time to the LiveKit gateway in ms, or `—` when unavailable |

### Metering scope

Two planes are metered independently and summed for display:

- **Data plane (session terminal I/O)** — the per-session byte tap (see
  [§ Inspector I/O bytes](#inspector-io-bytes--last-data-received)) **aggregated across every
  attached runtime**, focused and backgrounded. `useAttachedSessionTraffic(runtimes,
  runtimeRegistry)` sums each mounted runtime's cumulative `bytesIn`/`bytesOut` for the totals and
  folds their advances into one shared `TrafficMeter` for the aggregate rate. Because backgrounded
  runtimes keep streaming, a session left in the background still contributes; the total is **not**
  reset when focus moves between sessions.
- **HTTP `/rpc`** (control plane) — app-global; counts the binary-serialised protobuf message body
  of each unary request and response via a Connect `Interceptor`, read from the shared
  `TrafficMeterRegistry` under the `"http"` scope.

(Before 2026-07-24 the data plane was the focused session's LiveKit-room transport meter — a single
room-scoped `TrafficMeterRegistry` entry — which excluded backgrounded sessions and reset on every
focus switch.)

### Ping measurement

Ping uses the WebRTC peer-connection `getStats()` API (`currentRoundTripTime` from the
succeeded candidate-pair), polled every 2 seconds. The value reflects the true network
RTT to the LiveKit gateway. Displayed as `—` when the stats entry is absent or the Room
is not yet connected.

### Component hierarchy

```
SessionMainPane
 ├─ SessionTrafficStrip        ← new, flex-shrink-0 top strip
 ├─ Inspector toggle row       ← existing
 └─ terminal container
```

Round-trip time is read off the attached session's **own** connection (`liveKitRoomOf`), so the
strip measures the wire the session already uses instead of joining its room a second time. A
session its host serves directly has no room to measure and reads `—`.

### Acceptance criteria

1. The strip is visible at the top of `SessionMainPane` when a session is connected.
2. The strip is absent when no session is selected or the attachment is idle.
3. Bytes-in and bytes-out counters start at 0 and grow monotonically within a session.
4. Live rates reset toward 0 when no RPC traffic occurs for ≥ 2 s.
5. Ping shows a numeric ms value when the WebRTC candidate-pair RTT is available.
6. Ping shows `—` when RTT is null (Room not connected, stats unavailable).
7. The data-plane total is the sum of every attached runtime's terminal byte tap (focused +
   backgrounded) and is **not** reset by switching focus; the HTTP meter persists app-wide.
   A disconnected runtime stops contributing.

## Terminal Control — "Claim terminal" CTA

> **Updated: 2026-10-27** — The blocking overlay becomes a toast over a greyed-out terminal: the
> panes stay visible and fitted, and the claim action floats over them.

When a session has an active terminal controller (another browser tab or device), the
`SessionMainPane` shows a **"Claim terminal"** toast at the top of the terminal area. The toast
names the holding screen and provides a button to steal control; the terminal itself stays visible,
greyed out.

### Toast

- Rendered inside `SessionMainPane` when `terminalControl.isController === false`.
- A small floating pill anchored to the top of the terminal area
  (`data-testid="terminal-control-overlay"`), **not** a full-cover scrim: the terminal behind it
  stays mounted, center-fitted and readable.
- The grey-out is applied to the terminal panes themselves (the runtime's `paneClass` adds
  `opacity-60 grayscale` while this screen is not the controller) — the toast carries the
  explanation, the grey-out the state.
- Contains, when a holder is named:
  - A brief message: "Controlled by another screen".
  - The holder screen identifier (`data-testid="terminal-control-holder"`).
- When **nobody holds the lease**, the toast says the claim's state instead of naming a phantom
  holder (`data-testid="terminal-control-claim-notice"`): why the last claim failed — an RPC
  failure or the claim's timeout — while the claim keeps retrying underneath, or that a claim is
  in flight. The holder line renders only when a holder exists.
  - A primary `<Button>` labelled **"Claim terminal"** (`data-testid="terminal-claim-btn"`).
- Clicking the button calls `onClaim()` → `ClaimTerminalControl({steal: true})`.
- When this screen holds control (`isController === true`), no toast is rendered and the panes are
  not greyed out.
- **Disconnected sessions never show it.** The toast is hosted by the *focused* `SessionRuntime`,
  and `SessionMainPane` suppresses the focused runtime while the inspector is docked
  (`focused={!docked && …}`). So a session shown as `disconnected` renders no
  `sessions-detail-terminal-container` and no control toast, even if its runtime is still in the
  registry — the runtime layer stays mounted behind the docked inspector (background sessions keep
  streaming).

### Data flow

1. `SessionsDrawerScreen` owns `useTerminalControl(connectedSessionId, sessionToken)`.
2. On session attach, the hook claims control (`steal: false`) and keeps claiming while nobody
   holds the lease: the attempt re-fires on a capped exponential back-off (1 s doubling to 30 s,
   ±50% jitter — the shared `retryBackoffMs`, the same helper the resume's retry cycle uses)
   until the claim is granted or the daemon names a holder, which stops the loop — a
   `steal:false` claim cannot win against one, and the CTA's steal-claim is the way in. Every
   claim RPC is bounded by a timeout, so a hung daemon fails the attempt like any other failure.
   The loop restarts when the session changes, the connection is replaced, or the lease feed
   reports the lease free after a holder was named. A failure is said on the toast
   (`controlState.failure`) instead of swallowed.
3. The hook then subscribes via `WatchTerminalControl` (reconnecting `for await` loop, same
   pattern as `useTaskListStream`; a stream that ends — cleanly or with an error — is
   subscribed again with the same capped back-off and jitter for as long as the screen is
   mounted). Each `TerminalControlEvent` is folded through
   `applyTerminalControlEvent` (pure reducer, `terminalControlState.ts`).
4. `SessionsDrawerScreen` passes `{ ...controlState, onClaim }` as the `terminalControl` prop
   to `SessionMainPane`.
5. The `control_token` from `ClaimTerminalControlResponse` is stored in the hook and forwarded
   in `SendTerminalInput` and any other control RPCs.

### Screen identity

`getScreenId()` (`src/lib/screenId.ts`) returns a stable per-tab id from `sessionStorage`,
reusing the pattern of `presenceIdentity.ts`. Two browser tabs for the same user get distinct
ids, so they do not share a lease.

### New RPCs used

- `TerminalSessionService.ClaimTerminalControl` — issued daemon-direct, on session attach and on
  "Claim terminal" click: both claims address the owning daemon's registry, the one the terminal
  input is verified against.
- `TerminalSessionService.WatchTerminalControl` — live stream of lease changes.

---

## Resume — spinner and retry cycle

> Added: 2026-12-06.

The **Resume** action — the main pane toolbar's button and the inspector's Details tab — shows a
spinner and is disabled while a resume attempt runs (`ResumeButton`), so a resume in flight is
visible instead of a click that seems to do nothing.

While a resume fails, a retry cycle (`useResumeRetryCycle`) re-fires the attempt on the same
capped exponential back-off with jitter the "Claim terminal" claim uses (`retryBackoffMs`, 1 s
doubling to 30 s) until it lands, the selection moves to another session — the cycle does not
follow — or the operator cancels it. While the cycle runs the drawer shows a notice
(`ResumeRetryNotice`, `data-testid="resume-retry-notice"`) with the current error, a
"retrying in Ns" countdown to the next attempt, and a **Cancel** button; the pane's error slot
stays quiet so the failure is said in one place. A direct `resume()` call — the stopped Agent
tab's toast action — keeps its immediate, no-cycle behaviour.

---

## Known Limitations

- Multi-daemon host filtering (the `daemonInstanceId` grouping in `ConnectionScreen`) is
  deferred — sessions from all daemons appear together in the flat list.
- The old `ConnectionScreen` monolith is not retired by this change.
- Background Shell stdio is not durably captured; only available live via `WatchTask` while
  the task is in the in-memory registry.
- The HTTP `/rpc` meter is app-global (shared across all open sessions); only the LiveKit
  meter is strictly per-session.
- Per-session runtimes have no eviction cap (explicit-disconnect only); memory grows with the
  number of concurrently attached sessions.
