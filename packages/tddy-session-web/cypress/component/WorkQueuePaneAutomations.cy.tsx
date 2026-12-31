/**
 * The Work queue pane of an orchestrator lists its project's automations under the pending waits
 * (`#automations` 4/4). They come from the daemon's `project.ProjectService.ListProjectAutomations`
 * through the in-memory backend; no `cy.intercept`.
 *
 * Changeset: docs/dev/1-WIP/2026-12-02-automations-web-list.md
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

const ORCHESTRATOR = {
  sessionId: "orchestrator-0000-0000-0000-000000000001",
  createdAt: "2026-12-02T09:00:00Z",
  status: "idle",
  repoPath: "/home/dev/orchestrator",
  pid: 0,
  isActive: false,
  projectId: "proj-automations",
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

function mountingThePaneWith(automations: object[]) {
  const asked: string[] = [];
  const backend = aSessionsDrawerBackend([ORCHESTRATOR])
    .onUnary(WorkQueueService.method.getWorkQueue, () => ({
      workQueueJson: JSON.stringify({ version: 1, nodes: [] }),
    }))
    .onUnary(ProjectService.method.listPendingWaits, () => ({ waits: [] }))
    .onUnary(ProjectService.method.listProjectAutomations, (req) => {
      asked.push(req.projectId);
      return { automations };
    });
  mountWithRpc(withSelectedDaemon(<SessionsDrawerScreen />), backend);
  sessionsDrawerPage.selectEndedSession(ORCHESTRATOR.sessionId);
  return { asked };
}

const byTestId = (id: string) => cy.get(`[data-testid="${id}"]`, { timeout: 5000 });

beforeEach(() => {
  cy.viewport(1280, 800);
  cy.clearLocalStorage();
  cy.clearAllSessionStorage();
  window.localStorage.setItem("tddy_session_token", "fake-token");
});

it("the work queue tab lists the project's automations from its top bar", () => {
  // Given the project has one automation on the orchestrator's host
  const served = mountingThePaneWith([
    {
      automationId: "a-1",
      name: "morning review",
      enabled: true,
      triggerSummary: "cron 0 9 * * 1-5",
      actionSummary: "send a turn to orchestr",
      targetSessionId: ORCHESTRATOR.sessionId,
      createdBySessionId: ORCHESTRATOR.sessionId,
      nextRunAtUnixMs: BigInt(NOW + 4 * 60_000),
    },
  ]);

  // Then the bar counts it and lists it, asked for the orchestrator's project
  byTestId("work-queue-bar-automations").should("have.attr", "aria-label", "1 automation").click();
  byTestId("automation-a-1").should("contain.text", "morning review");
  cy.wrap(served.asked).should("include", "proj-automations");
});
