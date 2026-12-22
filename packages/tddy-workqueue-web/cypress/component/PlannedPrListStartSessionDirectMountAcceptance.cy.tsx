/**
 * Acceptance: starting a planned PR from the planned-PR list opens the create-session dialog
 * (`tddy-session-create-web`) pre-filled from the node, and starts nothing until the operator submits.
 *
 * The list reports the click and `WorkQueueView` owns the dialog, so the spec mounts the view on
 * its own: one in-memory backend answers the stack and the dialog's own loads, with no drawer in the
 * tree. The drawer-driven twin is `PrStackStartSessionModalAcceptance`.
 *
 * PRD: docs/ft/web/1-WIP/PRD-2026-11-10-stack-web-by-id.md.
 */

import React from "react";
import { createClient } from "@connectrpc/connect";
import { create } from "@bufbuild/protobuf";
import { anInMemoryRpcBackend } from "tddy-connectrpc-testkit";
import { CatalogService } from "tddy-client-web/gen/catalog_pb";
import { WorkQueueService } from "tddy-client-web/gen/work_queue_pb";
import { ProjectService } from "tddy-client-web/gen/project_pb";
import { SessionService } from "tddy-client-web/gen/session_pb";
import { SessionFilesService } from "tddy-client-web/gen/session_files_pb";
import { WorktreeService } from "tddy-client-web/gen/worktree_pb";
import { WorkQueueView } from "../../src";
import { prStackScreenPage } from "../support/pages/prStackScreenPage";
import { aPlannedNode, aWorkQueueJson } from "../support/rpc/prStackFixtures";

const NODE_TITLE = "Add token store";
const NODE_DESCRIPTION = "Persist and retrieve auth tokens";
const NODE_BRANCH = "feature/auth-stack/token-store";

const THE_STACK = {
  projectId: "proj-pr-stack",
  queueId: "0190b000-0000-7000-8000-0000000000aa",
  daemonInstanceId: "local",
};

const THE_PLAN = aWorkQueueJson(1, [
  aPlannedNode({ itemId: "n1", title: NODE_TITLE, description: NODE_DESCRIPTION, branchSuggestion: NODE_BRANCH }),
]);

/** The backend answers what the dialog loads on mount; a StartSession is recorded, never expected here. */
function aDaemon() {
  return anInMemoryRpcBackend()
    .onUnary(WorkQueueService.method.getWorkQueue, () =>
      create(WorkQueueService.method.getWorkQueue.output, { workQueueJson: THE_PLAN }),
    )
    .onUnary(ProjectService.method.listProjects, () => create(ProjectService.method.listProjects.output, {
      projects: [{ projectId: "proj-pr-stack", name: "pr-stack-project", mainRepoPath: "/home/dev/pr-stack-project", daemonInstanceId: "local" }],
    }))
    .onUnary(CatalogService.method.listAgents, () => create(CatalogService.method.listAgents.output, {
      agents: [{ id: "claude", label: "Claude", sessionType: "claude-cli" }],
      sessionTypes: [
        { sessionType: "tool", label: "Tool", launch: "tddy_coder" },
        { sessionType: "claude-cli", label: "Claude", launch: "agent_cli" },
      ],
    }))
    .onUnary(CatalogService.method.listAgentModels, () => create(CatalogService.method.listAgentModels.output, { models: [{ id: "claude-opus-4-8", label: "Claude Opus 4.8" }], defaultModel: "claude-opus-4-8" }))
    .onUnary(CatalogService.method.listTools, () => create(CatalogService.method.listTools.output, { tools: [{ path: "/usr/bin/tddy-coder", label: "tddy-coder" }] }))
    .onUnary(CatalogService.method.listSubagents, () => create(CatalogService.method.listSubagents.output, { subagents: [] }))
    .onUnary(ProjectService.method.listProjectBranches, () => create(ProjectService.method.listProjectBranches.output, { branches: [], defaultRemote: "origin" }))
    .onUnary(SessionService.method.startSession, () =>
      create(SessionService.method.startSession.output, { sessionId: "child-session", livekitRoom: "", livekitUrl: "", livekitServerIdentity: "" }),
    );
}

function mountViewOver(backend: ReturnType<typeof aDaemon>) {
  const transport = backend.transport();
  cy.mountWithClients(
    <WorkQueueView
      onChildStartHandedOff={() => undefined}
      address={THE_STACK}
      workQueueClient={createClient(WorkQueueService, transport)}
      watchClient={createClient(WorkQueueService, transport)}
      client={createClient(SessionService, transport)}
      projectClient={createClient(ProjectService, transport)}
      catalogClient={createClient(CatalogService, transport)}
      sessionFilesClient={createClient(SessionFilesService, transport)}
      worktreeClient={createClient(WorktreeService, transport)}
      sessionToken="fake-token"
    />,
    backend,
  );
}

beforeEach(() => {
  cy.viewport(1280, 800);
});

it("opens the create-session dialog when Start session is clicked, without starting a session yet", () => {
  // Given
  const backend = aDaemon();
  mountViewOver(backend);

  // When
  prStackScreenPage.startSessionBtn("n1").click();

  // Then
  prStackScreenPage.createSessionDialog().should("be.visible");
  cy.wrap(backend).should((b) => {
    expect(b.callsTo(SessionService.method.startSession)).to.have.length(0);
  });
});

it("pre-fills the planned PR's branch and prompt in the dialog", () => {
  // Given
  mountViewOver(aDaemon());

  // When — the stack has no session whose type the child could follow, so the operator picks one
  prStackScreenPage.startSessionBtn("n1").click();
  prStackScreenPage.dialogSwitchToClaudeCliSession();

  // Then
  prStackScreenPage.dialogNewBranchNameInput().should("have.value", NODE_BRANCH);
  prStackScreenPage.dialogInitialPromptInput().should("have.value", `${NODE_TITLE}\n\n${NODE_DESCRIPTION}`);
});
