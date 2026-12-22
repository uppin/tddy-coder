import type React from "react";
import type { Client } from "@connectrpc/connect";
import type { SessionEntry } from "tddy-client-web/gen/session_pb";
import { WorkQueueService } from "tddy-client-web/gen/work_queue_pb";
import { useHostClient, useSelectedDaemon } from "tddy-client-web";
import { ProjectService, type ProjectEntry } from "tddy-client-web/gen/project_pb";
import type { CatalogService } from "tddy-client-web/gen/catalog_pb";
import type { TaskService } from "tddy-client-web/gen/tasks_pb";
import {
  AutomationsSection,
  HostsRosterSection,
  PendingWaitsIndicator,
  WorkQueueView,
} from "tddy-workqueue-web";
import { TaskLogView } from "tddy-workspace-web";
import { cancelPendingWait, usePendingWaits } from "./usePendingWaits";
import { useAutomations } from "./useAutomations";
import { useHostRoster } from "./useHostRoster";
import { SessionIndicatorDot } from "./SessionIndicatorDot";
import { SESSION_INDICATOR_DOT_STYLES } from "./sessionIndicatorDotStyles";

type WorkQueueViewProps = React.ComponentProps<typeof WorkQueueView>;

/** What the inspector's Work queue tab needs beyond the clients every inspector tab shares. */
export interface SessionWorkQueueTabInputs {
  /** The Work queue tab's Start-session dialog reads the project registry, the catalog and the start's
   *  task through these, on the same host as `client`. The dialog is offered only with all of them. */
  projectClient?: Client<typeof ProjectService>;
  catalogClient?: Client<typeof CatalogService>;
  taskClient?: Client<typeof TaskService>;
  /** The projects the drawer lists — the Work queue tab reads its project's default branch from them. */
  projects?: ReadonlyArray<ProjectEntry>;
  /** `work_queue.WorkQueueService` on the selected daemon — the Work queue tab's queue is read and edited through it. */
  workQueueClient?: Client<typeof WorkQueueService>;
  sessionMetadataBySessionId?: WorkQueueViewProps["sessionMetadataBySessionId"];
  onChildSessionStarted?: WorkQueueViewProps["onChildSessionStarted"];
  /** The tab's Start-session dialog handed its start off (`#start-tab` 8/8): passed to the view. */
  onChildStartHandedOff: WorkQueueViewProps["onChildStartHandedOff"];
}

export interface SessionWorkQueueTabProps extends SessionWorkQueueTabInputs {
  /** The session whose own work queue the tab shows. */
  session: SessionEntry;
  sessions: ReadonlyArray<SessionEntry>;
  sessionToken: string;
  onOpenSession?: WorkQueueViewProps["onOpenSession"];
  client: WorkQueueViewProps["client"];
  sessionFilesClient: WorkQueueViewProps["sessionFilesClient"];
  worktreeClient: WorkQueueViewProps["worktreeClient"];
}

/**
 * The inspector's Work queue tab (`#workqueue` 5/14): the session's own queue — its id is the
 * session's — shown in the queue view, addressed at the daemon that holds the session. The queue is
 * watched on that daemon's own connection (a session with no host named is the selected daemon's).
 */
export function SessionWorkQueueTab({
  session,
  projects = [],
  sessions,
  ...rest
}: SessionWorkQueueTabProps) {
  const { selectedInstanceId } = useSelectedDaemon();
  const watchClient = useHostClient(WorkQueueService, session.daemonInstanceId || selectedInstanceId);
  // The pending waits live on the daemon the orchestrator calls from, beside the stream leases
  // they describe — the same host the queue is watched on.
  const projectHostClient = useHostClient(
    ProjectService,
    session.daemonInstanceId || selectedInstanceId,
  );
  const { waits, error: waitsError } = usePendingWaits(
    projectHostClient ?? undefined,
    rest.sessionToken,
    session.projectId,
  );
  const { automations, error: automationsError } = useAutomations(
    projectHostClient ?? undefined,
    rest.sessionToken,
    session.projectId,
  );
  // The indicator shows this orchestrator's own waits: the pane is mounted for a session that owns
  // a work queue, and the waits it lists are the ones that session holds.
  const ownWaits = waits.filter((wait) => wait.ownerSessionId === session.sessionId);
  return (
    <>
    <style>{SESSION_INDICATOR_DOT_STYLES}</style>
    {/* The roster first in the pane: the hosts the session's work runs on, above everything the
     * work itself is shown with. */}
    <SessionWorkQueueRoster sessionId={session.sessionId} daemonInstanceId={session.daemonInstanceId} />
    {projectHostClient && (
      <div className="flex items-start px-2 pt-2">
        <PendingWaitsIndicator
          waits={ownWaits}
          nowUnixMs={Date.now()}
          onCancel={(waitId) => {
            void cancelPendingWait(
              projectHostClient,
              rest.sessionToken,
              session.projectId,
              waitId,
            );
          }}
        />
        {waitsError && (
          <span className="ml-2 text-xs text-muted-foreground">{waitsError}</span>
        )}
      </div>
    )}
    {projectHostClient && (
      <div className="px-2">
        <AutomationsSection
          automations={automations}
          nowUnixMs={Date.now()}
          error={automationsError}
        />
      </div>
    )}
    <WorkQueueView
      address={{
        projectId: session.projectId,
        queueId: session.sessionId,
        daemonInstanceId: session.daemonInstanceId,
      }}
      defaultBranch={
        projects.find((project) => project.projectId === session.projectId)?.mainBranchRef ?? ""
      }
      sessions={[...sessions]}
      watchClient={watchClient}
      // An attached session shows the activity dot the drawer paints for it: green and breathing while
      // it works, green when idle, yellow when it needs input, grey when disconnected.
      renderSessionIndicator={(sessionId) => {
        const attached = sessions.find((candidate) => candidate.sessionId === sessionId);
        return attached ? (
          <SessionIndicatorDot
            session={attached}
            sizeClassName="h-3 w-3"
            testId={`work-item-session-indicator-${sessionId}`}
          />
        ) : null;
      }}
      {...rest}
    />
    </>
  );
}

/**
 * The pane's Hosts section (`#host-roster` 10/10), fed from the session's daemon's roster — its own
 * component boundary so the tab above stays thin. The live output of a running start/stop is the
 * task log the pane already reads tasks through.
 */
function SessionWorkQueueRoster({
  sessionId,
  daemonInstanceId,
}: {
  sessionId: string;
  daemonInstanceId: string;
}): React.ReactElement {
  const roster = useHostRoster(sessionId, daemonInstanceId);
  // One clock per render, worded against by every relative moment in the section.
  const nowUnixMs = Date.now();
  return (
    <div className="px-2">
      <HostsRosterSection
        hosts={roster.hosts}
        candidates={roster.candidates}
        nowUnixMs={nowUnixMs}
        error={roster.error}
        onAdd={(hostId) => void roster.add(hostId)}
        onRemove={(hostId) => void roster.remove(hostId)}
        onStart={(hostId) => void roster.start(hostId)}
        onStop={(hostId) => void roster.stop(hostId)}
        onExtend={(hostId, byMs) => void roster.extend(hostId, byMs)}
        onCancelShutdown={(hostId) => void roster.cancelShutdown(hostId)}
        renderTaskOutput={(task) => (
          <TaskLogView taskId={task.taskId} daemonInstanceId={task.daemonInstanceId} />
        )}
      />
    </div>
  );
}
