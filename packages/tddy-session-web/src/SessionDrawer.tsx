import React, { useEffect, useState } from "react";
import { ChevronLeft, ChevronRight, Loader2, RefreshCw, Settings } from "lucide-react";
import type { SessionEntry } from "tddy-client-web/gen/session_pb";
import type { SessionMetadata } from "./lib/sessionParticipantMetadata";
import { groupSessionsByProject } from "./utils/sessionProjectGroups";
import {
  projectHomeSlot,
  withEveryProjectGroup,
  withProjectHomeGroups,
  type ProjectHomeInfo,
} from "./utils/projectHomeGroups";
import { SessionProjectGroup, projectGroupKey } from "./SessionProjectGroup";
import { SessionDrawerStacksBox, useProjectStacks } from "./ProjectWorkQueuesRow";
import type { Client } from "@connectrpc/connect";
import type { WorkQueueService, WorkQueueSummary } from "tddy-client-web/gen/work_queue_pb";
import { ProjectHomeEntry } from "./ProjectHomeEntry";
import { readCollapsedProjects, writeCollapsedProjects } from "./projectGroupCollapse";
import { ScrollArea, cn } from "tddy-ui-web";
import { SESSION_INDICATOR_DOT_STYLES } from "./sessionIndicatorDotStyles";
import {
  CollapsedSessionDot,
  SessionGroupBody,
  pinProjectsWithActiveSessions,
  projectGroupKeyContaining,
  type OwningHostInfo,
} from "./SessionDrawerGroups";
import { SessionStartRow } from "./SessionStartRow";
import type { SessionStart } from "./sessionStarts";
import type { DismissOutcome } from "./useDismissSessionStart";


interface SessionDrawerProps {
  sessions: SessionEntry[];
  selectedSessionId: string | null;
  onSelectSession: (sessionId: string) => void;
  onCreateSession?: () => void;
  isOpen: boolean;
  onClose: () => void;
  onOpen: () => void;
  /** On mobile the open list is a full-width overlay (out of flow) so it doesn't resize the terminal. */
  isMobile?: boolean;
  /** The currently selected host — rows owned by it get no badge. Defaults to `""`. */
  selectedInstanceId?: string;
  /** Turn a daemon instance id into its display label. Defaults to the identity function. */
  hostLabelForInstance?: (instanceId: string) => string;
  /**
   * Whether the connection in scope can see sessions on hosts other than the selected one — the
   * answer `SessionsDrawerScreen` gets from `useHasCapability(hostConnection, "presence")`.
   *
   * A cross-host row is a live LiveKit coder participant, so on a wire with no presence the union
   * quietly narrows to what `ListSessions` reports for the selected host. Required, and required to
   * be answered rather than defaulted, because the failure it guards against is silence: a list that
   * has lost rows looks exactly like a list that never had them. When it is `false` the drawer shows
   * the rows it does have and says which ones it cannot see (PRD AC 5).
   */
  crossHostSessionsVisible: boolean;
  /** Parsed `session` participant-metadata, keyed by session id (req 4). Defaults to empty. */
  sessionMetadataBySessionId?: ReadonlyMap<string, SessionMetadata>;
  /** Session ids ticked for bulk delete. When provided, each row renders a selection checkbox. */
  selectedForDelete?: ReadonlySet<string>;
  /** Toggle a row's bulk-delete selection. Required (with selection mode on) for row checkboxes. */
  onToggleSelect?: (sessionId: string) => void;
  /** Whether bulk-selection mode is active — drives the bottom minibar layout. */
  selectionMode?: boolean;
  /** Activate selection mode from the bottom minibar (reveals per-row checkboxes). */
  onEnterSelectionMode?: () => void;
  /** Exit selection mode and clear the current selection. */
  onExitSelectionMode?: () => void;
  /** Toggle select-all / select-none across the visible sessions. */
  onSelectAll?: () => void;
  /** Delete the currently selected sessions. */
  onBulkDelete?: () => void;
  /** Session id → what its running close is doing now; each such row shows a mini spinner. */
  closingSessions?: ReadonlyMap<string, string>;
  /**
   * Close a row's session — the × on an active row, the trash bin on an ended row that still holds
   * a worktree (docs/ft/web/session-drawer.md § Closing a session). Absent, rows offer neither.
   */
  onCloseSession?: (session: SessionEntry) => void;
  /**
   * Failures about the list itself — it could not be loaded, a bulk delete left rows behind —
   * shown under the header, above the rows they are about. Rendered only while the list is open.
   */
  notices?: React.ReactNode;
  /**
   * Projects the drawer knows by name — the headers of its per-project groups (`#project-home`
   * 2/7). A session whose project is not here lands in the trailing **Other** group.
   */
  projects?: ReadonlyArray<{ projectId: string; name: string }>;
  /** Each project group's pinned **main** entry (`#project-home` 4/7); absent: no pinned entry. */
  projectHomes?: ReadonlyArray<ProjectHomeInfo>;
  /**
   * Bring the project's home session back (`#live-truth` 5/5): given the `homeSessionId` the
   * entry's click targets, the screen selects it and then streams the ensure.
   */
  onEnsureProjectHome?: (projectId: string, homeSessionId: string) => void;
  /** Take the operator to set main up for a project that has none — its pinned entry's click. */
  onSetUpProjectHome?: (projectId: string) => void;
  /**
   * Open the orchestrator composer for a project — the "+" on each project header
   * (`#orchestrators` 8/11). Given, every listed project gets a group, so its "+" is reachable even
   * with no main and no session; absent, no header shows a "+".
   */
  onNewOrchestrator?: (projectId: string) => void;
  /** `work_queue.WorkQueueService` on the selected daemon — the Stacks box lists every project's stacks through it. */
  workQueueClient?: Client<typeof WorkQueueService> | null;
  sessionToken?: string;
  /** Open one of a project's stacks in the stack view, by the address its listing carried. */
  onOpenProjectStack?: (summary: WorkQueueSummary) => void;
  /**
   * Open a project's settings pane — the gear in each project header's actions slot
   * (`sessions-drawer-project-settings-<projectId>`, `#orchestrators` 11/11): main's setup and
   * Replace main, and the defaults a new orchestrator starts with. Absent, no header shows a gear.
   */
  onOpenProjectSettings?: (projectId: string) => void;
  /**
   * TODO(temporary): ask for the list's repair — the stop-gap for a `WatchSessions` feed that has
   * gone quiet, until the feed itself is proven reliable (the quiet-stream watchdog was declined;
   * see docs/dev/todo/2026-12-06-drawer-list-has-no-watchdog-for-a-quiet-stream.md). Resolves once
   * the repair has settled; while it runs the button shows its spinner and refuses further clicks.
   */
  onManualRefresh?: () => Promise<void>;
  /** The starts listed beside the sessions (`#start-tab` 4/8), each in its project's group. */
  starts?: SessionStart[];
  /** Dismiss a start on the host that ran it; the outcome says whether it went. */
  onDismissStart?: (start: SessionStart) => Promise<DismissOutcome>;
  /** Drop a start its host has dismissed. */
  onRemoveStart?: (daemonInstanceId: string, taskId: string) => void;
}

export type { ProjectHomeInfo } from "./utils/projectHomeGroups";

export function SessionDrawer({
  sessions,
  selectedSessionId,
  onSelectSession,
  onCreateSession,
  isOpen,
  onClose,
  onOpen,
  isMobile = false,
  selectedInstanceId = "",
  crossHostSessionsVisible,
  hostLabelForInstance = (instanceId) => instanceId,
  sessionMetadataBySessionId = new Map(),
  selectedForDelete,
  onToggleSelect,
  selectionMode = false,
  onEnterSelectionMode,
  onExitSelectionMode,
  onSelectAll,
  onBulkDelete,
  closingSessions,
  onCloseSession,
  notices,
  projects = [],
  projectHomes = [],
  onEnsureProjectHome,
  onSetUpProjectHome,
  onNewOrchestrator,
  workQueueClient,
  sessionToken = "",
  onOpenProjectStack,
  onOpenProjectSettings,
  onManualRefresh,
  starts = [],
  onDismissStart,
  onRemoveStart,
}: SessionDrawerProps) {
  const owningHost: OwningHostInfo = {
    selectedInstanceId,
    hostLabelForInstance,
  };
  const [collapsedProjects, setCollapsedProjects] = useState<Set<string>>(readCollapsedProjects);
  // The refresh button's spinner: in flight from the ask until the repair's promise settles.
  const [manualRefreshing, setManualRefreshing] = useState(false);
  const handleManualRefresh = () => {
    if (manualRefreshing) return;
    setManualRefreshing(true);
    void onManualRefresh?.().finally(() => setManualRefreshing(false));
  };
  // A project with a main but no listed session still gets its group, when its entry can act.
  const homeGroups = withProjectHomeGroups(
    groupSessionsByProject(sessions, projects),
    projects,
    onEnsureProjectHome ? projectHomes : [],
  );
  const projectGroups = pinProjectsWithActiveSessions(
    onNewOrchestrator || onOpenProjectSettings ? withEveryProjectGroup(homeGroups, projects) : homeGroups,
  );
  const projectStacks = useProjectStacks(
    onOpenProjectStack ? projects : [],
    workQueueClient,
    sessionToken,
  );
  const selectedGroupKey = projectGroupKeyContaining(projectGroups, selectedSessionId);

  // Selecting a session expands its project group; the viewer can still collapse it afterwards.
  useEffect(() => {
    if (selectedGroupKey === null) return;
    setCollapsedProjects((prev) => {
      if (!prev.has(selectedGroupKey)) return prev;
      const next = new Set(prev);
      next.delete(selectedGroupKey);
      return next;
    });
  }, [selectedGroupKey]);

  useEffect(() => {
    writeCollapsedProjects(collapsedProjects);
  }, [collapsedProjects]);

  const toggleProjectGroup = (key: string) => {
    setCollapsedProjects((prev) => {
      const next = new Set(prev);
      if (next.has(key)) next.delete(key);
      else next.add(key);
      return next;
    });
  };
  // A start's dismiss, on the host that ran it; a refusal stays on its row (`#start-tab` 4/8).
  const [dismissRefusals, setDismissRefusals] = useState<ReadonlyMap<string, string>>(new Map());
  const startKey = (start: SessionStart) => `${start.daemonInstanceId}:${start.taskId}`;
  const handleDismissStart = (start: SessionStart) => {
    if (!onDismissStart) return;
    void onDismissStart(start).then((outcome) => {
      if (outcome.dismissed) onRemoveStart?.(start.daemonInstanceId, start.taskId);
      else setDismissRefusals((prev) => new Map(prev).set(startKey(start), outcome.reason));
    });
  };
  const groupedProjectIds = new Set(
    projectGroups.map((g) => g.projectId).filter((id): id is string => id !== null),
  );
  const startsOfGroup = (group: (typeof projectGroups)[number]): SessionStart[] =>
    starts.filter((s) =>
      group.projectId !== null ? s.projectId === group.projectId : !groupedProjectIds.has(s.projectId),
    );
  if (!isOpen) {
    // Strip mode on desktop; hidden on mobile (mobile uses the floating overlay
    // open button rendered by SessionsDrawerScreen).
    return (
      <div
        data-testid="sessions-drawer"
        data-drawer-state="closed"
        className="hidden md:flex flex-col h-full border-r border-border bg-background flex-shrink-0 w-12"
      >
        <style>{SESSION_INDICATOR_DOT_STYLES}</style>
        {/* Open button */}
        <div className="border-b border-border flex items-center justify-center py-2">
          <button
            type="button"
            data-testid="sessions-drawer-open-btn"
            onClick={onOpen}
            className="p-1 rounded hover:bg-muted transition-colors text-muted-foreground hover:text-foreground"
            title="Open session list"
          >
            <ChevronRight className="h-4 w-4" />
          </button>
        </div>

        {/* Status dots — one per session, clickable */}
        <div className="py-2 flex flex-col items-center gap-2 overflow-y-auto">
          {sessions.map((session) => (
            <CollapsedSessionDot
              key={session.sessionId}
              session={session}
              isSelected={session.sessionId === selectedSessionId}
              onSelectSession={onSelectSession}
            />
          ))}
          {starts.map((start) => (
            <span
              key={`${start.daemonInstanceId}:${start.taskId}`}
              data-testid={`sessions-start-dot-${start.taskId}`}
              title={start.label}
              className={cn(
                "h-2.5 w-2.5 rounded-full",
                start.state === "failed" || start.state === "cancelled"
                  ? "bg-destructive"
                  : "bg-muted-foreground animate-pulse",
              )}
            />
          ))}
        </div>
      </div>
    );
  }

  const partitionBodyProps = {
    selectedSessionId,
    onSelectSession,
    owningHost,
    sessionMetadataBySessionId,
    selectedForDelete,
    onToggleSelect,
    closingSessions,
    onCloseSession,
  };
  const selectedCount = selectedForDelete?.size ?? 0;
  const allSelected =
    sessions.length > 0 && sessions.every((s) => selectedForDelete?.has(s.sessionId));

  // On mobile, the open list is a full-width overlay (absolute, out of flow) so it
  // sits on top of the terminal instead of resizing it. On desktop it's an in-flow
  // 280px column.
  return (
    <div
      data-testid="sessions-drawer"
      data-drawer-state="open"
      className={cn(
        "flex flex-col h-full border-r border-border bg-background",
        isMobile ? "w-full" : "flex-shrink-0 w-[280px]",
      )}
      style={isMobile ? { position: "absolute", inset: 0, width: "100%", zIndex: 30 } : undefined}
    >
      <style>{SESSION_INDICATOR_DOT_STYLES}</style>
      <div className="px-3 py-2 border-b border-border flex items-center gap-1">
        <span className="text-xs font-semibold uppercase tracking-wide text-muted-foreground flex-1">
          Sessions
        </span>
        {onCreateSession && (
          <button
            type="button"
            data-testid="sessions-drawer-new-btn"
            onClick={onCreateSession}
            className="text-xs text-muted-foreground hover:text-foreground transition-colors"
            title="New session"
          >
            + New session
          </button>
        )}
        <button
          type="button"
          data-testid="sessions-drawer-close-btn"
          onClick={onClose}
          className="p-1 rounded hover:bg-muted transition-colors text-muted-foreground hover:text-foreground"
          title="Close session list"
        >
          <ChevronLeft className="h-4 w-4" />
        </button>
      </div>
      {notices && <div className="px-3 py-2 border-b border-border space-y-1">{notices}</div>}
      {/* Radix wraps the viewport's content in a `display: table` div that grows to the widest row,
          and with no horizontal scrollbar the excess is only clipped — the rows' right-hand items
          with it. A block of the viewport's width makes the rows truncate their labels instead. */}
      <ScrollArea className="flex-1 min-h-0 [&_[data-radix-scroll-area-viewport]>div]:block!">
        <div className="py-1 px-2 space-y-0.5">
          {projectGroups.map((group) => {
            const key = projectGroupKey(group);
            const { home, homeSession, rows } = projectHomeSlot(group, projectHomes);
            return (
              <SessionProjectGroup
                key={key}
                group={group}
                collapsed={collapsedProjects.has(key)}
                onToggle={() => toggleProjectGroup(key)}
                onNew={
                  group.projectId !== null && onNewOrchestrator
                    ? () => onNewOrchestrator(group.projectId as string)
                    : undefined
                }
                actions={
                  group.projectId !== null && onOpenProjectSettings ? (
                    <button
                      type="button"
                      data-testid={`sessions-drawer-project-settings-${group.projectId}`}
                      onClick={() => onOpenProjectSettings(group.projectId as string)}
                      className="flex flex-shrink-0 items-center px-0.5 py-1 text-muted-foreground opacity-0 transition-opacity hover:text-foreground focus-visible:opacity-100 group-hover:opacity-100"
                      title={`Settings for ${group.label}`}
                      aria-label={`Settings for ${group.label}`}
                    >
                      <Settings className="h-3.5 w-3.5" />
                    </button>
                  ) : undefined
                }
              >
                {home && onEnsureProjectHome && (
                  <ProjectHomeEntry
                    home={home}
                    homeSession={homeSession}
                    selected={homeSession !== null && homeSession.sessionId === selectedSessionId}
                    onEnsure={onEnsureProjectHome}
                    onSetUpProjectHome={onSetUpProjectHome}
                  />
                )}
                {startsOfGroup(group).map((start) => (
                  <SessionStartRow
                    key={`${start.daemonInstanceId}:${start.taskId}`}
                    start={start}
                    onDismiss={handleDismissStart}
                    dismissRefusal={dismissRefusals.get(startKey(start)) ?? null}
                  />
                ))}
                <SessionGroupBody
                  sessions={rows}
                  selectionMode={selectionMode}
                  partitionBodyProps={partitionBodyProps}
                />
              </SessionProjectGroup>
            );
          })}
          {!projectGroups.some((g) => g.projectId === null) &&
            starts.some((s) => !groupedProjectIds.has(s.projectId)) && (
              <SessionProjectGroup
                group={{ projectId: null, label: "Other", sessions: [] }}
                collapsed={collapsedProjects.has("other")}
                onToggle={() => toggleProjectGroup("other")}
              >
                {starts
                  .filter((s) => !groupedProjectIds.has(s.projectId))
                  .map((start) => (
                    <SessionStartRow
                      key={`${start.daemonInstanceId}:${start.taskId}`}
                      start={start}
                      onDismiss={handleDismissStart}
                      dismissRefusal={dismissRefusals.get(startKey(start)) ?? null}
                    />
                  ))}
              </SessionProjectGroup>
            )}
          {sessions.length === 0 && starts.length === 0 && (
            <div className="px-3 py-4 text-sm text-muted-foreground text-center">
              No sessions
            </div>
          )}
          {/* Under the rows, not over them: the list is still the answer to "what is running", and
              this is the footnote saying which part of the question it could not reach. */}
          {!crossHostSessionsVisible && (
            <div
              data-testid="sessions-drawer-cross-host-unavailable"
              className="border-t border-border px-3 py-2 text-xs text-muted-foreground"
            >
              Sessions on other hosts are not visible from this connection.
            </div>
          )}
        </div>
      </ScrollArea>
      {onManualRefresh && (
        <div className="border-t border-border px-2 py-1 flex justify-center">
          {/* TODO(temporary): the manual repair for a quiet WatchSessions feed — removed once the
              feed is proven reliable; the watchdog was declined, the feed is to be fixed instead
              (docs/dev/todo/2026-12-06-drawer-list-has-no-watchdog-for-a-quiet-stream.md). */}
          <button
            type="button"
            data-testid="sessions-drawer-refresh-btn"
            data-refreshing={manualRefreshing ? "true" : "false"}
            onClick={handleManualRefresh}
            disabled={manualRefreshing}
            className="p-1.5 rounded hover:bg-muted transition-colors text-muted-foreground hover:text-foreground disabled:opacity-50 disabled:pointer-events-none"
            title="Refresh sessions"
            aria-label="Refresh sessions"
          >
            {manualRefreshing ? (
              <Loader2 className="h-3.5 w-3.5 animate-spin" aria-hidden />
            ) : (
              <RefreshCw className="h-3.5 w-3.5" aria-hidden />
            )}
          </button>
        </div>
      )}
      {onOpenProjectStack && (
        <SessionDrawerStacksBox
          projectStacks={projectStacks}
          sessions={sessions}
          onOpenStack={onOpenProjectStack}
        />
      )}
      {sessions.length > 0 && (
        <div
          data-testid="sessions-drawer-select-bar"
          className="flex items-center gap-1 border-t border-border px-2 py-1.5"
        >
          {selectionMode ? (
            <>
              <button
                type="button"
                data-testid="sessions-drawer-select-all"
                onClick={onSelectAll}
                className="rounded px-1.5 py-1 text-xs text-muted-foreground transition-colors hover:bg-muted hover:text-foreground"
              >
                {allSelected ? "Deselect all" : "Select all"}
              </button>
              <span className="flex-1 text-center text-xs text-muted-foreground">
                {selectedCount} selected
              </span>
              <button
                type="button"
                data-testid="sessions-drawer-bulk-delete"
                onClick={onBulkDelete}
                disabled={selectedCount === 0}
                className="rounded px-1.5 py-1 text-xs text-destructive transition-colors hover:bg-destructive/10 disabled:pointer-events-none disabled:opacity-40"
              >
                Delete
              </button>
              <button
                type="button"
                data-testid="sessions-drawer-select-cancel"
                onClick={onExitSelectionMode}
                className="rounded px-1.5 py-1 text-xs text-muted-foreground transition-colors hover:bg-muted hover:text-foreground"
              >
                Cancel
              </button>
            </>
          ) : (
            <button
              type="button"
              data-testid="sessions-drawer-select-mode"
              onClick={onEnterSelectionMode}
              className="rounded px-1.5 py-1 text-xs text-muted-foreground transition-colors hover:bg-muted hover:text-foreground"
            >
              Select
            </button>
          )}
        </div>
      )}
    </div>
  );
}
