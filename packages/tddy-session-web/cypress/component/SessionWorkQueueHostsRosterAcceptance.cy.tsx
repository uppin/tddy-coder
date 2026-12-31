/**
 * The Work Queue pane opens with the session's hosts roster, fed by `HostService.WatchHostRoster`
 * through the in-memory backend: in the pane's top bar, above the items; Extend calls
 * `ExtendHostShutdown` and shows the answered deadline; Start shows the start task's live output;
 * work item rows carry no worktree disk cell (host free disk lives on the roster).
 *
 * Changeset: docs/dev/1-WIP/2026-12-04-host-roster-roster-web.md
 */

import React from "react";
import { create } from "@bufbuild/protobuf";
import {
  HostLifecycleStateSchema,
  HostPowerState,
  HostRosterEventSchema,
  HostService,
  RosterHostKindProto,
  RosterHostSchema,
  type RosterHost,
} from "tddy-client-web/gen/host_pb";
import { ProjectService } from "tddy-client-web/gen/project_pb";
import { LogStreamProto, TaskLogLineSchema, TaskOutputEventSchema, TaskService, TaskStatusProto } from "tddy-client-web/gen/tasks_pb";
import { WorkQueueService } from "tddy-client-web/gen/work_queue_pb";
import { WorktreeService, WorktreeSizeStatus } from "tddy-client-web/gen/worktree_pb";
import { SessionsDrawerScreen } from "../../src/SessionsDrawerScreen";
import { withSelectedDaemon } from "../support/rpc/withSelectedDaemon";
import { mountWithRpc } from "../support/rpc/inMemory";
import { aSessionsDrawerBackend } from "../support/rpc/vncBackend";
import { sessionsDrawerPage } from "../support/pages/sessionsDrawerPage";

const HOUR = 60 * 60 * 1000;
const DEADLINE = Date.now() + 2 * HOUR;
const DEVBOX = "laptop/coder/coder-3f1c9a52@coder.example.com/ada/devbox";
const GIB = 1024n ** 3n;

const ORCHESTRATOR = {
  sessionId: "orchestrator-0000-0000-0000-000000000001",
  createdAt: "2026-12-04T09:00:00Z",
  status: "idle",
  repoPath: "/home/dev/orchestrator",
  pid: 0,
  isActive: false,
  projectId: "proj-hosts",
  daemonInstanceId: "",
  workflowGoal: "",
  pendingElicitation: false,
  orchestratorSessionId: "",
  recipe: "",
  sessionType: "claude-cli",
  sessionRole: "",
  ownsWorkQueue: true,
  prNumber: 7n,
  prState: "open",
};

const CHILD = {
  ...ORCHESTRATOR,
  sessionId: "child-a1b2c3d4-0000-0000-000000000002",
  repoPath: "/home/dev/child",
  ownsWorkQueue: false,
  orchestratorSessionId: ORCHESTRATOR.sessionId,
  prNumber: 0n,
  prState: "",
};

function theDevbox(power: HostPowerState, deadline: number | undefined, runningTaskId?: string): RosterHost {
  return create(RosterHostSchema, {
    hostId: DEVBOX,
    label: "devbox (work)",
    kind: RosterHostKindProto.ROSTER_HOST_KIND_CODER,
    viaSessionIds: [CHILD.sessionId],
    reachable: true,
    lifecycle: create(HostLifecycleStateSchema, {
      hostId: DEVBOX,
      power,
      shutdownAtUnixMs: deadline === undefined ? undefined : BigInt(deadline),
      capabilities: { start: true, stop: true, setShutdown: true, extendShutdown: true, cancelShutdown: true },
    }),
    runningTask: runningTaskId ? { taskId: runningTaskId, daemonInstanceId: "", kind: "host_start" } : undefined,
    disk: { freeBytes: 412n * GIB, totalBytes: 1024n * GIB, low: false, observedUnixMs: BigInt(Date.now()) },
  });
}

/** The pane over a backend whose roster starts as `initial`; `next` is what the watch sends after an action. */
function mountingThePaneWith(initial: RosterHost[]) {
  const calls = { extended: [] as bigint[], started: [] as string[] };
  let pushRoster: (hosts: RosterHost[]) => void = () => {};
  const backend = aSessionsDrawerBackend([ORCHESTRATOR, CHILD])
    .onUnary(WorkQueueService.method.getWorkQueue, () => ({
      workQueueJson: JSON.stringify({ version: 1, nodes: [{ node_id: "n2", branch: "feature/x", session_id: CHILD.sessionId, title: "child work" }] }),
    }))
    .onUnary(ProjectService.method.listPendingWaits, () => ({ waits: [] }))
    .onUnary(ProjectService.method.listProjectAutomations, () => ({ automations: [] }))
    .implement(WorktreeService, {
      streamWorktreeStats: async function* () {
        yield {
          snapshot: [
            { path: CHILD.repoPath, sizeStatus: WorktreeSizeStatus.CACHED, diskBytes: 3n * GIB, filesystemFreeBytes: 95n * GIB, filesystemTotalBytes: 926n * GIB },
          ],
        };
      },
    })
    .implement(HostService, {
      watchHostRoster: async function* () {
        yield create(HostRosterEventSchema, { hosts: initial });
        for (;;) {
          const hosts = await new Promise<RosterHost[]>((resolve) => {
            pushRoster = resolve;
          });
          yield create(HostRosterEventSchema, { hosts });
        }
      },
      extendHostShutdown: async (req) => {
        calls.extended.push(req.byMs);
        const state = theDevbox(HostPowerState.HOST_POWER_RUNNING, DEADLINE + Number(req.byMs)).lifecycle;
        pushRoster([theDevbox(HostPowerState.HOST_POWER_RUNNING, DEADLINE + Number(req.byMs))]);
        return { state };
      },
      startHost: async (req) => {
        calls.started.push(req.hostId);
        pushRoster([theDevbox(HostPowerState.HOST_POWER_STARTING, undefined, "task-start-1")]);
        return { taskId: "task-start-1", taskDaemonInstanceId: "" };
      },
      listKnownHosts: async () => ({ hosts: [] }),
      listDerivedHosts: async () => ({ hosts: [] }),
    })
    .implement(TaskService, {
      readTaskOutput: async () => ({
        lines: [create(TaskLogLineSchema, { offset: 0n, stream: LogStreamProto.LOG_STREAM_STDOUT, text: "==> ⧗ Queued" })],
        firstOffset: 0n,
        nextOffset: 1n,
      }),
      watchTask: async function* (req) {
        yield create(TaskOutputEventSchema, {
          channelId: req.channelId,
          logLine: create(TaskLogLineSchema, { offset: 1n, stream: LogStreamProto.LOG_STREAM_STDOUT, text: "Workspace ada/devbox is running" }),
        });
        yield create(TaskOutputEventSchema, { channelId: req.channelId, status: TaskStatusProto.TASK_STATUS_COMPLETED });
      },
    });
  mountWithRpc(withSelectedDaemon(<SessionsDrawerScreen />), backend);
  sessionsDrawerPage.selectEndedSession(ORCHESTRATOR.sessionId);
  return calls;
}

const byTestId = (id: string) => cy.get(`[data-testid="${id}"]`, { timeout: 5000 });

beforeEach(() => {
  cy.viewport(1280, 800);
  cy.clearLocalStorage();
  cy.clearAllSessionStorage();
  window.localStorage.setItem("tddy_session_token", "fake-token");
});

/** The roster lives in the bar's Hosts popover: a tap pins it open. */
function openingTheRoster() {
  byTestId("work-queue-bar-hosts").click();
  byTestId("work-queue-bar-hosts-popover").should("be.visible");
}

it("the work queue pane opens with the hosts summary in its top bar, above the work items", () => {
  // When
  mountingThePaneWith([theDevbox(HostPowerState.HOST_POWER_RUNNING, DEADLINE)]);

  // Then — the summary counts the running devbox, the bar comes first, and the roster opens from it
  byTestId("work-queue-bar-hosts-active").should("have.text", "1 active");
  byTestId("work-queue-bar").then(($bar) => {
    const queue = Cypress.$('[data-testid^="work-item-row"]').first();
    if (queue.length) {
      expect($bar[0].compareDocumentPosition(queue[0]) & Node.DOCUMENT_POSITION_FOLLOWING).to.be.greaterThan(0);
    }
  });
  openingTheRoster();
  byTestId(`hosts-roster-row-${DEVBOX}`).should("contain.text", "devbox (work)");
});

it("extending a host's shutdown by one hour shows the deadline the daemon answered", () => {
  // Given
  const calls = mountingThePaneWith([theDevbox(HostPowerState.HOST_POWER_RUNNING, DEADLINE)]);

  // When
  openingTheRoster();
  byTestId(`hosts-roster-row-${DEVBOX}-extend-1h`).click();

  // Then
  cy.wrap(calls).its("extended").should("deep.equal", [BigInt(HOUR)]);
  const answered = new Date(DEADLINE + HOUR);
  const hhmm = `${String(answered.getHours()).padStart(2, "0")}:${String(answered.getMinutes()).padStart(2, "0")}`;
  byTestId(`hosts-roster-row-${DEVBOX}-shutdown`).should("contain.text", hhmm);
});

it("starting a host shows its start task's live output in the row", () => {
  // Given — the devbox is stopped
  const calls = mountingThePaneWith([theDevbox(HostPowerState.HOST_POWER_STOPPED, undefined)]);

  // When
  openingTheRoster();
  byTestId(`hosts-roster-row-${DEVBOX}-start`).click();

  // Then
  cy.wrap(calls).its("started").should("deep.equal", [DEVBOX]);
  byTestId(`hosts-roster-row-${DEVBOX}-task-output`).should("contain.text", "Workspace ada/devbox is running");
});

it("a work item row shows no worktree disk cell", () => {
  // Given — the child's worktree has a cached size and free space on the stats stream
  mountingThePaneWith([theDevbox(HostPowerState.HOST_POWER_RUNNING, DEADLINE)]);

  // Then — the item is listed, without the disk cell #1088 put on it
  byTestId("work-queue-bar-hosts").should("exist");
  cy.contains("child work", { timeout: 5000 }).should("exist");
  cy.get('[data-testid="work-item-worktree-disk-n2"]').should("not.exist");
});
