/**
 * The Work queue pane of an orchestrator shows its pending waits: a count at the top of the pane,
 * whose dropdown lists each wait — what it waits for and since when — and each can be cancelled.
 * Only the orchestrator's own waits are listed; another session's wait is not.
 *
 * The waits come from the daemon's `project.ProjectService.ListPendingWaits` through the in-memory
 * backend; no `cy.intercept`.
 *
 * Changeset: docs/dev/1-WIP/2026-11-30-visible-cancellable-waits.md
 */

import React from "react";
import { ProjectService } from "tddy-client-web/gen/project_pb";
import { WorkQueueService } from "tddy-client-web/gen/work_queue_pb";
import { SessionsDrawerScreen } from "../../src/SessionsDrawerScreen";
import { withSelectedDaemon } from "../support/rpc/withSelectedDaemon";
import { mountWithRpc } from "../support/rpc/inMemory";
import { aSessionsDrawerBackend } from "../support/rpc/vncBackend";
import { sessionsDrawerPage } from "../support/pages/sessionsDrawerPage";

const NOW = Date.now();
const TWO_MINUTES_AGO = NOW - 2 * 60_000;

function aSession(sessionId: string, ownsWorkQueue: boolean) {
  return {
    sessionId,
    createdAt: "2026-11-22T09:00:00Z",
    status: "idle",
    repoPath: `/home/dev/${sessionId}`,
    pid: 0,
    isActive: false,
    projectId: "proj-wait-indicator",
    daemonInstanceId: "",
    workflowGoal: "",
    pendingElicitation: false,
    orchestratorSessionId: "",
    recipe: "",
    sessionType: "claude-cli",
    sessionRole: "",
    ownsWorkQueue,
    prNumber: 7n,
    prState: "open",
  };
}

const ORCHESTRATOR = aSession("orchestrator-0000-0000-0000-000000000001", true);

function aPendingWait(waitId: string, ownerSessionId: string) {
  return {
    waitId,
    ownerSessionId,
    osUser: "dev",
    watchIds: ["w-1"],
    sessionIds: ["child-1"],
    kinds: ["question"],
    startedAtUnixMs: BigInt(TWO_MINUTES_AGO),
    deadlineUnixMs: BigInt(NOW + 30 * 60_000),
  };
}

function mountingThePaneWith(waits: ReturnType<typeof aPendingWait>[]) {
  const cancelled: string[] = [];
  const backend = aSessionsDrawerBackend([ORCHESTRATOR])
    .onUnary(WorkQueueService.method.getWorkQueue, () => ({
      workQueueJson: JSON.stringify({ version: 1, nodes: [] }),
    }))
    .onUnary(ProjectService.method.listPendingWaits, () => ({ waits }))
    .onUnary(ProjectService.method.cancelPendingWait, (req) => {
      cancelled.push(req.waitId);
      return { cancelled: true };
    });
  mountWithRpc(withSelectedDaemon(<SessionsDrawerScreen />), backend);
  sessionsDrawerPage.selectEndedSession(ORCHESTRATOR.sessionId);
  return { cancelled };
}

const byTestId = (id: string) => cy.get(`[data-testid="${id}"]`, { timeout: 5000 });

beforeEach(() => {
  cy.viewport(1280, 800);
  cy.clearLocalStorage();
  cy.clearAllSessionStorage();
  window.localStorage.setItem("tddy_session_token", "fake-token");
});

it("the work queue pane counts the orchestrator's pending waits", () => {
  // Given the orchestrator waits on its child's questions
  mountingThePaneWith([aPendingWait("s-1", ORCHESTRATOR.sessionId)]);

  // Then the pane's bar counts the one wait
  byTestId("work-queue-bar-waits").should("have.attr", "aria-label", "1 pending wait");
});

it("the bar's waits list what the wait waits for and since when, and cancel it", () => {
  // Given the orchestrator waits on its child's questions
  const served = mountingThePaneWith([aPendingWait("s-1", ORCHESTRATOR.sessionId)]);

  // When the operator opens the bar's waits and cancels the wait
  byTestId("work-queue-bar-waits").click();
  byTestId("pending-wait-s-1")
    .should("contain.text", "question")
    .and("contain.text", "child-1")
    .and("contain.text", "2 min");
  byTestId("pending-wait-cancel-s-1").click();

  // Then the daemon was asked to cancel that wait
  cy.wrap(served.cancelled).should("deep.equal", ["s-1"]);
});

it("a wait another session holds is not the orchestrator's to see", () => {
  // Given the orchestrator waits, and so does another session of the project
  mountingThePaneWith([
    aPendingWait("s-1", ORCHESTRATOR.sessionId),
    aPendingWait("s-2", "another-session-0000-0000-0000-000000000002"),
  ]);

  // Then the bar counts this orchestrator's wait alone
  byTestId("work-queue-bar-waits").should("have.attr", "aria-label", "1 pending wait");
});
