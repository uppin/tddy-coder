# tddy-workqueue-web documentation

The project stack's screens:

- **`WorkQueueView`** — one project stack, loaded and kept current by `useWorkQueueWatch` over
  `WatchWorkQueue` on `watchClient` (required: `WorkQueueService` on the host that holds the queue, or
  `null` when it is unreachable), keeping the newest copy by revision (`queueRevision`) across snapshots
  and mutation answers, with its load-error and live notices in `WorkQueueLiveStatus`: the
  planned-PR list (`WorkItemList`, the row, badges and details, `AddWorkItemForm`,
    `DirtyWorktreeDialog`), "New stack", reorder and repoint, and the Start-session flow, which opens
  `tddy-session-create-web`'s dialog pre-filled from the node (`startSessionInitialValues`). `StartPassphraseProvider` is the host
  application's to mount (as for `CreateSessionPane`). A group item renders as one row with its
  roll-up (`WorkItemGroupRow`), folding its members out of the top level (`groupedRows`) and back
  into its expanded sections, each member a full row; the expansion is remembered per queue
  (`useGroupExpansion`) and a collapsed group's members are not polled.
- **Hosts roster** — `HostsRosterSection` (`hosts-roster`), the section the Work Queue pane opens
  with: one `HostsRosterRow` per roster host — label, kind, origin, state chip, the scheduled
  shutdown with **Extend** +1 h / +4 h and **Cancel** where advertised, **Start** / **Stop** where
  advertised and applicable to the state, free disk (low marked with `data-low`, a stale reading
  worded with its age, or the explicit **older daemon — update it to see disk** note for a daemon
  whose build predates the disk probe — reachable, never unreachable) and **Remove**, and a running start/stop's output rendered through the
  pane-provided `renderTaskOutput`; `AddRosterHostPicker` offers the candidates not already on the
  roster. `hostsRosterView.ts` maps `HostService.WatchHostRoster`'s `RosterHost`s to the row views
  (`rosterRowViewOf`); the section is pure — props in, callbacks out.
- **Pane top bar and menus** — `WorkQueueStatusBar` (`work-queue-bar`): the hosts summary
  (`hostsSummary`: active / stopped / starting-or-stopping), then the pending-waits (`PendingWaitsList`)
  and Automations icons, each opening its section in a `HoverPopover` (hover opens, a click pins, a
  second click, Escape or an outside click closes). `WorkQueueToolbar`: **+ New task** and the queue's
  `OverflowMenu` (relations toggle, `LandWaves`). The row's `OverflowMenu` holds `PropagateMenuItem` and
  `WorkItemStatusControl` (the Set status list). `WorkItemRowCta` is the row's front slot: the
  `WorkItemStatusIcon` (shape from `taskStatusOf`, colour from the `SessionActivity` the host paints
  through `renderSessionActivity`, since this package cannot read sessions) or Start;
  `WorkItemWaitingOn` is a planned child's hourglass. Stories: `WorkQueue/WorkQueuePane` in
  `tddy-storybook`, at phone viewports.
- **Live status** — `useQueryBranch`, `branchQueries`, `queryBranchPacing`, `baseSyncStatus`, `orderWorkItems`,
  `parentTitles`, `boundChildSession`, `nodeChildSession`, `isNodeOrphaned`, `resolveNodeSession`,
  `workItemSessions` (joins children through `StackChildMetadata`, the three fields it reads),
  `startBlockers`, `deriveStackBaseBranch`, `baseBranchChoice`, `prioritiseBaseBranchOptions`,
  `hydrateWorkItems`, `stackPlan`.
- **Workflow chat** — `WorkflowChatScreen`, every tddy-coder workflow session's main pane, which opens
  its own presenter room through `MediaPort.usePresenterRoom` and renders `tddy-chat-web`'s `AgentChat`.

The package imports nothing from `tddy-web` and nothing from LiveKit (`src/packageBoundary.test.ts`).

Product behaviour: [docs/ft/coder/pr-stacking.md](../../../docs/ft/coder/pr-stacking.md),
[docs/ft/coder/pr-stack-live-status.md](../../../docs/ft/coder/pr-stack-live-status.md),
[docs/ft/web/session-drawer.md § Project stack view](../../../docs/ft/web/session-drawer.md#work-queue-view).

- **Changeset history**: [changesets/](changesets/)

## Tests

`bun test src` (the live-status helpers, stack plan and children, the boundary rule; builders in
`test-utils/builders.ts`) and `bun run cypress:component` — the project stack view, its rows, menus
and top bar, the planned-PR list's Start-session flow, and the workflow chat's resume and presenter
room. The
drawer-driven planned-PR row specs live in `tddy-session-web` and open the stack view at its route.
CI: `.github/workflows/bazel-web.yml` (`Web lint` typechecks it; `Web tests` and its shards run its suites).
