import React, { useMemo, useRef, useState } from "react";
import type { Client } from "@connectrpc/connect";
import type { SessionEntry, SessionService } from "tddy-client-web/gen/session_pb";
import type { ProjectService } from "tddy-client-web/gen/project_pb";
import type { CatalogService } from "tddy-client-web/gen/catalog_pb";
import type { WorkQueueService, WorkQueueAddress as WireWorkQueueAddress } from "tddy-client-web/gen/work_queue_pb";
import type { SessionFilesService } from "tddy-client-web/gen/session_files_pb";
import type { WorktreeService } from "tddy-client-web/gen/worktree_pb";
import type { TaskService } from "tddy-client-web/gen/tasks_pb";
import { WorkItemList, type WorkItemListProps } from "./WorkItemList";
import { WorkQueueToolbar } from "./WorkQueueToolbar";
import { connectorEdgesOf, useWorkQueueGraph } from "./useWorkQueueGraph";
import { SchedulesPanel, type ScheduleViewModel } from "./SchedulesPanel";
import { AddWorkItemForm, type AddWorkItemFormSubmission } from "./AddWorkItemForm";
import { parseWorkQueue, type WorkItem } from "./workQueue";
import { useWorkQueueWatch } from "./useWorkQueueWatch";
import { failedToLoad, WorkQueueLiveNotice, WorkQueueLoadError } from "./WorkQueueLiveStatus";
import { hydrateWorkItems } from "./hydrateWorkItems";
import { workItemSessions, type StackChildMetadata } from "./workItemSessions";
import { useQueryBranch } from "./useQueryBranch";
import { buildBranchQueries } from "./branchQueries";
import { DirtyWorktreeDialog } from "./DirtyWorktreeDialog";
import { CreateSessionDialog, type HandedOff } from "tddy-session-create-web";
import { startSessionInitialValues } from "./startSessionInitialValues";
import { groupSessionInitialValues, startGroupSessionBlocker } from "./groupSessionStart";
import { WorkItemChainHealthContext, type ItemChainHealth } from "./WorkItemChainHealth";
import { LandPropagateContext, useLandPropagate } from "./landPropagate";
import { WorkItemCommitCountsContext, useWorkQueueCommitCounts } from "./workItemCommitCounts";
import { WorkItemLinksContext } from "./workItemLinks";
import { useWorkItemLinksState } from "./useWorkItemLinksState";
import { useGroupExpansion } from "./useGroupExpansion";
import { useWorkQueueMutations } from "./useWorkQueueMutations";

/** The fields of a `work_queue.WorkQueueAddress` the view is opened on. */
export type WorkQueueAddress = Pick<WireWorkQueueAddress, "projectId" | "queueId" | "daemonInstanceId">;

export interface WorkQueueViewProps {
  /**
   * The queue to show — its owning session's (`queue_id` is that session's id, `#workqueue` 5/14):
   * every request the view makes carries this address, and the daemon it names serves them —
   * forwarded there by whichever daemon the view's clients reach. A queue is created only when its
   * session starts, so the view never makes one.
   */
  address: WorkQueueAddress;
  /** `work_queue.WorkQueueService` — `QueryBranch` and every planned-PR control. */
  workQueueClient?: Client<typeof WorkQueueService>;
  /**
   * `work_queue.WorkQueueService` on **the host that holds the queue** (`address.daemon_instance_id`):
   * the queue is loaded and kept current through its `WatchWorkQueue`, and its item status through its
   * `StreamWorkQueueStatus` — streams are served only by that host. `null` when that host is not
   * reachable from here: the view then says so instead of showing a queue.
   */
  watchClient: Client<typeof WorkQueueService> | null;
  sessionToken?: string;
  /** The full session list (all hosts) — each planned node's child session is resolved from it. */
  sessions?: SessionEntry[];
  /** The `session` metadata block each live participant publishes, keyed by session id (D37, D38). */
  sessionMetadataBySessionId?: ReadonlyMap<string, StackChildMetadata>;
  /** The project's default branch (`ProjectEntry.main_branch_ref`); empty for a legacy project (D20). */
  defaultBranch?: string;
  /** The project's default remote (`ProjectEntry.default_remote`); the view falls back to `origin`. */
  defaultRemote?: string;
  /** Select and attach a session — how a spawned row's status chip opens its child. */
  onOpenSession?: (sessionId: string) => void;
  /** Fired after a child session is spawned from a row, so the caller can show it in the drawer. */
  onChildSessionStarted?: (entry: { sessionId: string; recipe: string; projectId: string }) => void;
  /**
   * The Start-session dialog handed its start off (`#start-tab` 8/8): the dialog has closed and the
   * caller adds the start's row and opens its Progress tab. `onChildSessionStarted` (the work-item
   * binding) still fires, once the start has created its session. Required: a dialog that hands
   * off with nobody to open the tab is a bug, not a mode.
   */
  onChildStartHandedOff: (start: HandedOff) => void;
  /** The Start-session dialog's clients, on the host the stack lives on. The dialog is offered only with all five. */
  client?: Client<typeof SessionService>;
  projectClient?: Client<typeof ProjectService>;
  catalogClient?: Client<typeof CatalogService>;
  sessionFilesClient?: Client<typeof SessionFilesService>;
  worktreeClient?: Client<typeof WorktreeService>;
  taskClient?: Client<typeof TaskService>;
  /**
   * Reads an attached session's activity and paints a task's status icon (or a group's dot) with it;
   * the caller owns the session registry. See `WorkItemList`'s `renderSessionActivity`.
   */
  renderSessionActivity?: WorkItemListProps["renderSessionActivity"];
}

const NO_SESSION_METADATA: ReadonlyMap<string, StackChildMetadata> = new Map();

/**
 * The **stack view** (`#orchestrators` 9/11): one of a project's PR stacks, opened by its id from the
 * drawer's Stacks row at `/sessions/project/:projectId/queue/:queueId`. Today's Planned PRs panel at
 * full width — the planned-PR list with every control it has (start session, repoint, reorder, add
 * planned PR, pull base) — loaded with `GetWorkQueue` and acting on the stack by its address, so it
 * needs no orchestrator session at all.
 *
 * The row mutations live in `useWorkQueueMutations`; this view holds the queue itself, its live
 * streams and the panels around the list.
 *
 * PRD: docs/ft/web/1-WIP/PRD-2026-11-10-stack-web-by-id.md
 */
export function WorkQueueView(props: WorkQueueViewProps): React.ReactElement {
  const {
    address,
    workQueueClient,
    watchClient,
    sessionToken = "",
    sessions = [],
    sessionMetadataBySessionId = NO_SESSION_METADATA,
    defaultBranch = "",
    defaultRemote = "",
    onOpenSession,
    onChildSessionStarted,
    onChildStartHandedOff,
    client,
    projectClient,
    catalogClient,
    sessionFilesClient,
    worktreeClient,
    taskClient,
    renderSessionActivity,
  } = props;
  // The queue, live from the host that holds it; every mutation's answer is offered to it too, and
  // the newest copy wins (a late snapshot never undoes an edit).
  const {
    workQueueJson,
    createdBySessionId,
    loaded,
    liveness,
    apply: applyWorkQueueJson,
  } = useWorkQueueWatch(watchClient, sessionToken, address);
  const [isAddingPlannedPr, setIsAddingPlannedPr] = useState(false);
  const [startSessionNode, setStartSessionNode] = useState<WorkItem | null>(null);

  const stack = useMemo(() => parseWorkQueue(workQueueJson), [workQueueJson]);
  const commitCounts = useWorkQueueCommitCounts(workQueueClient, sessionToken, address, workQueueJson);
  const childSessions = useMemo(
    () => workItemSessions(sessions, sessionMetadataBySessionId),
    [sessions, sessionMetadataBySessionId],
  );
  const nodes = useMemo(
    () => hydrateWorkItems(stack.nodes, childSessions, createdBySessionId),
    [stack.nodes, childSessions, createdBySessionId],
  );
  // The label the operator chose to filter by (`#workqueue` 7/14); empty shows every item.
  const [labelFilter, setLabelFilter] = useState("");
  const everyLabel = useMemo(
    () => [...new Set(nodes.flatMap((node) => node.labels))].sort(),
    [nodes],
  );
  // A chosen label nobody carries any more (removed meanwhile) filters nothing: the control would
  // otherwise hide with the list still emptied by it.
  const activeLabel = everyLabel.includes(labelFilter) ? labelFilter : "";
  const shownNodes = useMemo(
    () => (activeLabel ? nodes.filter((node) => node.labels.includes(activeLabel)) : nodes),
    [nodes, activeLabel],
  );
  // The groups the viewer has expanded, remembered per queue in browser storage (`#pr-groups` 2/5).
  // Decides both which member rows are rendered (through the list) and which members' branches are
  // polled (below): a collapsed group costs no `QueryBranch` calls.
  const groupExpansion = useGroupExpansion(address.queueId);
  const branchQueryNodes = useMemo(
    () =>
      nodes.filter(
        (node) => !node.memberOf || groupExpansion.expandedGroupIds.has(node.memberOf),
      ),
    [nodes, groupExpansion.expandedGroupIds],
  );
  const branchQueries = useMemo(
    () => buildBranchQueries(branchQueryNodes, defaultBranch),
    [branchQueryNodes, defaultBranch],
  );
  const { resolutionByBranch: branchResolutionByBranch, setResolution } = useQueryBranch(
    workQueueClient,
    sessionToken,
    { stack: address },
    branchQueries,
  );

  // The row mutations — repoint, reorder, pull from the base, the explicit lifecycle status — with
  // their shared in-flight set and per-row refusals.
  const mutations = useWorkQueueMutations({
    workQueueClient,
    sessionToken,
    address,
    nodes,
    branchResolutionByBranch,
    defaultBranch,
    setResolution,
    applyWorkQueueJson,
  });

  const handleAddPlannedPr = async (input: AddWorkItemFormSubmission) => {
    if (!workQueueClient) return;
    const res = await workQueueClient.addWorkItem({
      sessionToken,
      stack: address,
      title: input.title,
      description: input.description,
      branchSuggestion: input.branchSuggestion,
      parents: input.parents,
      childRecipe: "",
    });
    applyWorkQueueJson(res.workQueueJson);
    if (input.startSession) {
      const added = parseWorkQueue(res.workQueueJson).nodes.find((node) => node.itemId === res.itemId);
      if (!added) {
        throw new Error(
          "The added planned PR is missing from the returned stack plan — no session was started.",
        );
      }
      setStartSessionNode(added);
    }
    setIsAddingPlannedPr(false);
  };

  // `#workqueue` 12/14: leaks and line state ride on the same stream.
  const [chainHealth, setChainHealth] = useState<ReadonlyMap<string, ItemChainHealth>>(new Map());
  // `#workqueue` 13/14: armed merges and propagations, re-evaluated by the daemon on every update.
  const [schedules, setSchedules] = useState<ScheduleViewModel[]>([]);
  // `#workqueue` 14/14: the waves the daemon derives (read off the status stream), land and propagate.
  const [waveCount, setWaveCount] = useState(0);
  const landPropagate = useLandPropagate(workQueueClient, sessionToken, address, () => {
    workQueueClient
      ?.getWorkQueue({ sessionToken, stack: address })
      .then((res) => applyWorkQueueJson(res.workQueueJson))
      .catch(() => undefined); // keep what is shown; the next status update brings the change
  });
  // `#workqueue` 6/14: a row's PR and session links, and its live check counts.
  const workItemLinks = useWorkItemLinksState({
    workQueueClient,
    statusClient: watchClient,
    sessionToken,
    address,
    sessions,
    onWorkQueueJson: applyWorkQueueJson,
    onChainHealth: setChainHealth,
    onSchedules: setSchedules,
    onWaveCount: setWaveCount,
  });

  // The brackets between linked tasks: PR-stack line edges between two tasks of the queue, and
  // stored dependencies. Nothing is drawn until the daemon answers — never a guess.
  const graph = useWorkQueueGraph(workQueueClient, sessionToken, address, workQueueJson);
  const connectors = useMemo(() => connectorEdgesOf(graph), [graph]);
  // The PR-stack relations stay out of the way until asked for from the queue's "⋯" menu.
  const [showRelations, setShowRelations] = useState(false);

  const handleStartSession = (node: WorkItem) => {
    if (!client) return;
    setStartSessionNode(node);
  };

  // A group's row starts its one session through the same dialog (`#pr-groups` 5/5) — the group
  // item is the node the dialog opens for.
  const handleStartGroupSession = (groupId: string) => {
    const group = nodes.find((node) => node.itemId === groupId);
    if (group) handleStartSession(group);
  };

  const startSessionInitial = startSessionNode
    ? startSessionNode.group
      ? groupSessionInitialValues(startSessionNode, nodes, {
          address,
          workQueueParent: createdBySessionId,
        })
      : startSessionInitialValues(startSessionNode, nodes, {
          address,
          defaultBranch,
          remote: defaultRemote || "origin",
          workQueueParent: createdBySessionId,
        })
    : undefined;

  // `#pr-groups` 5/5: the sessions the fleet reports running — the same liveness the member rows
  // read off the session list (`resolveNodeSession`'s `isActive`).
  const liveSessionIds = useMemo(
    () => new Set(sessions.filter((session) => session.isActive).map((session) => session.sessionId)),
    [sessions],
  );
  const startGroupBlockerByGroupId = useMemo(() => {
    const byGroupId = new Map<string, string | null>();
    for (const node of nodes) {
      if (node.group) {
        byGroupId.set(node.itemId, startGroupSessionBlocker(node, nodes, liveSessionIds));
      }
    }
    return byGroupId;
  }, [nodes, liveSessionIds]);

  // The node a handed-off start belongs to, kept after its dialog closes: the work-item binding
  // still needs it when the start creates its session (`#start-tab` 8/8).
  const handedOffNode = useRef<WorkItem | null>(null);

  const handleDialogHandedOff = (start: HandedOff) => {
    handedOffNode.current = startSessionNode;
    setStartSessionNode(null);
    onChildStartHandedOff(start);
  };

  const handleChildSessionCreated = (sessionId: string) => {
    const node = handedOffNode.current ?? startSessionNode;
    handedOffNode.current = null;
    setStartSessionNode(null);
    if (!node) return;
    onChildSessionStarted?.({
      sessionId,
      recipe: node.childRecipe,
      projectId: address.projectId,
    });
  };

  return (
    <div
      data-testid="work-queue-view"
      data-stack-id={address.queueId}
      className="flex-1 min-h-0 flex flex-col overflow-hidden"
    >
      <WorkQueueToolbar
        onNewTask={() => setIsAddingPlannedPr(true)}
        land={
          landPropagate.canLand && waveCount > 0
            ? { waveCount, onLand: landPropagate.land, results: landPropagate.results }
            : undefined
        }
        limits={
          workQueueClient
            ? {
                limits: stack.limits,
                onSave: async (next) => {
                  const res = await workQueueClient.setWorkQueueLimits({
                    sessionToken,
                    queue: address,
                    ciSlots: next.ciSlots,
                    laneCap: next.laneCap,
                    diskFloorBytes: next.diskFloorBytes === undefined ? undefined : BigInt(next.diskFloorBytes),
                  });
                  applyWorkQueueJson(res.workQueueJson);
                },
              }
            : undefined
        }
        relations={
          connectors.length > 0
            ? { shown: showRelations, onToggle: () => setShowRelations((shown) => !shown) }
            : undefined
        }
      />
      {isAddingPlannedPr && (
        <AddWorkItemForm
          nodes={nodes}
          onSubmit={handleAddPlannedPr}
          onCancel={() => setIsAddingPlannedPr(false)}
        />
      )}
      {everyLabel.length > 0 && (
        <div className="flex-shrink-0 flex items-center gap-2 px-3 pt-2 text-xs">
          <label htmlFor="work-queue-label-filter">Label</label>
          <select
            id="work-queue-label-filter"
            data-testid="work-queue-label-filter"
            value={activeLabel}
            onChange={(event) => setLabelFilter(event.target.value)}
            className="rounded border border-border bg-background px-2 py-1"
          >
            <option value="">All</option>
            {everyLabel.map((label) => (
              <option key={label} value={label}>
                {label}
              </option>
            ))}
          </select>
        </div>
      )}
      {failedToLoad(loaded, liveness) ? (
        <WorkQueueLoadError liveness={liveness} />
      ) : (
      <>
      {loaded && <WorkQueueLiveNotice liveness={liveness} />}
      <WorkItemLinksContext.Provider value={workItemLinks}>
      <WorkItemCommitCountsContext.Provider value={commitCounts}>
      <WorkItemChainHealthContext.Provider value={chainHealth}>
      <LandPropagateContext.Provider value={landPropagate.canPropagate ? landPropagate.context : null}>
      <WorkItemList
        nodes={shownNodes}
        onStartSession={handleStartSession}
        startingNodeId={startSessionNode?.itemId ?? null}
        sessions={sessions}
        branchResolutionByBranch={branchResolutionByBranch}
        onRepoint={mutations.onRepoint}
        defaultBranch={defaultBranch}
        repointErrorByNodeId={mutations.repointErrorByNodeId}
        branchMutatingNodeIds={mutations.branchMutatingNodeIds}
        onReorder={mutations.onReorder}
        reorderErrorByNodeId={mutations.reorderErrorByNodeId}
        reorderingNodeIds={mutations.reorderingNodeIds}
        onSyncFromBase={mutations.onSyncFromBase}
        syncErrorByNodeId={mutations.syncErrorByNodeId}
        statusErrorByNodeId={mutations.statusErrorByNodeId}
        onSetStatus={mutations.onSetStatus}
        onOpenSession={onOpenSession}
        childSessions={childSessions}
        orchestratorSessionId={createdBySessionId}
        branchQueries={branchQueries}
        connectors={connectors}
        showConnectors={showRelations}
        groupExpansion={groupExpansion}
        onStartGroupSession={handleStartGroupSession}
        startGroupBlockerByGroupId={startGroupBlockerByGroupId}
        renderSessionActivity={renderSessionActivity}
        onMove={labelFilter ? undefined : mutations.onMove}
      />
      </LandPropagateContext.Provider>
      </WorkItemChainHealthContext.Provider>
      </WorkItemCommitCountsContext.Provider>
      </WorkItemLinksContext.Provider>
      </>
      )}
      {schedules.length > 0 && <SchedulesPanel schedules={schedules} />}
      {graph?.unavailableReason && (
        <p data-testid="work-queue-graph-unavailable" className="flex-shrink-0 px-3 pb-2 text-xs text-muted-foreground">
          Pull request bases could not be read ({graph.unavailableReason}); showing planned bases.
        </p>
      )}
      <DirtyWorktreeDialog
        prompt={mutations.dirtyWorktreePrompt}
        onCommitAndPull={mutations.onCommitDirtyWorktreeAndPull}
        onCancel={() => mutations.setDirtyWorktreePrompt(null)}
      />
      {client && projectClient && catalogClient && sessionFilesClient && worktreeClient && (
        <CreateSessionDialog
          open={startSessionNode !== null}
          client={client}
          projectClient={projectClient}
          catalogClient={catalogClient}
          sessionFilesClient={sessionFilesClient}
          worktreeClient={worktreeClient}
          taskClient={taskClient}
          sessionToken={sessionToken}
          initialValues={startSessionInitial}
          onClose={() => setStartSessionNode(null)}
          onCreated={handleChildSessionCreated}
          onHandedOff={handleDialogHandedOff}
        />
      )}
    </div>
  );
}
