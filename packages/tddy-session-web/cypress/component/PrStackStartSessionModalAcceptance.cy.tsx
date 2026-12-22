/**
 * Acceptance tests: the PR-Stack view's "Start session" CTA opens the shared session-creation
 * modal, pre-filled from the planned-PR node, instead of firing StartSession immediately. This
 * lets the operator review and adjust the branch, prompt, and parent before the child spawns.
 *
 * PRD: docs/ft/web/session-drawer.md § PR-Stack Chat Screen. The modal reuses `CreateSessionPane`
 * (the same form the sessions drawer uses), so it loads its own projects/agents/tools/sessions on
 * mount — the backend seeds those alongside the orchestrator session.
 */

import React from "react";
import { create } from "@bufbuild/protobuf";
import { servedAgentWire, withDeclaredSessionTypes } from "../support/servedAgents";
import { type ProjectEntry } from "tddy-client-web/gen/project_pb";
import { ProjectService } from "tddy-client-web/gen/project_pb";
import { SessionService, StartSessionEventSchema, type SessionEntry } from "tddy-client-web/gen/session_pb";
import { CatalogService } from "tddy-client-web/gen/catalog_pb";
import { aSessionsDrawerBackend } from "../support/rpc/vncBackend";
import { openProjectStackViewOf } from "../support/rpc/openProjectStackView";
import { sessionsDrawerPage } from "../support/pages/sessionsDrawerPage";
import { prStackScreenPage } from "../support/pages/prStackScreenPage";
import { createSessionPage } from "../support/pages/createSessionPage";
import { aPlannedNode, aWorkQueueJson } from "../support/rpc/prStackFixtures";

// ---------------------------------------------------------------------------
// Fixtures
// ---------------------------------------------------------------------------

const ORCHESTRATOR_SESSION_ID = "pr-stack-session-3333-0000-0000-0000-000000000030";
const PROJECT_ID = "proj-pr-stack";
const CHILD_SESSION_ID = "child-session-modal-1";

const NODE_TITLE = "Add token store";
const NODE_DESCRIPTION = "Persist and retrieve auth tokens";
const NODE_BRANCH = "feature/auth-stack/token-store";

const ORCHESTRATOR_SESSION: Partial<SessionEntry> = {
  sessionId: ORCHESTRATOR_SESSION_ID,
  createdAt: "2026-07-02T09:00:00Z",
  status: "idle",
  repoPath: "/home/dev/pr-stack-project",
  pid: 0,
  isActive: false,
  projectId: PROJECT_ID,
  daemonInstanceId: "",
  workflowGoal: "",
  pendingElicitation: false,
  orchestratorSessionId: "",
  recipe: "pr-stack",
  // The child runs as the same kind of session as its orchestrator parent.
  sessionType: "claude-cli",
  workQueueJson: aWorkQueueJson(1, [
    aPlannedNode({
      itemId: "n1",
      title: NODE_TITLE,
      description: NODE_DESCRIPTION,
      branchSuggestion: NODE_BRANCH,
    }),
  ]),
};

const PROJECT: Partial<ProjectEntry> = {
  projectId: PROJECT_ID,
  name: "pr-stack-project",
  gitUrl: "https://example.com/pr-stack.git",
  mainRepoPath: "/home/dev/pr-stack-project",
  daemonInstanceId: "local",
};

/**
 * A backend seeded for the whole flow: the orchestrator session in the drawer, plus every RPC the
 * reused `CreateSessionPane` fetches on mount, plus the streamed start the dialog hands off
 * (`#start-tab` 8/8): it names its task, then creates the child.
 */
function aPrStackModalBackend() {
  const startRequests: unknown[] = [];
  const backend = aSessionsDrawerBackend([ORCHESTRATOR_SESSION])
    .onUnary(ProjectService.method.listProjects, () => ({ projects: [PROJECT] }))
    .onUnary(CatalogService.method.listAgents, () => withDeclaredSessionTypes({ agents: [{ id: "claude", label: "Claude", ...servedAgentWire("claude"), }] }))
    .onUnary(CatalogService.method.listAgentModels, () => ({
      models: [{ id: "claude-opus-4-8", label: "Claude Opus 4.8" }],
      defaultModel: "claude-opus-4-8",
    }))
    .onUnary(CatalogService.method.listTools, () => ({ tools: [{ path: "/usr/bin/tddy-coder", label: "tddy-coder" }] }))
    .onUnary(CatalogService.method.listSubagents, () => ({ subagents: [] }))
    .onUnary(ProjectService.method.listProjectBranches, () => ({ branches: [], defaultRemote: "origin" }))
    .implement(SessionService, {
      streamStartSession: async function* (request: unknown) {
        startRequests.push(request);
        yield create(StartSessionEventSchema, {
          event: { case: "started", value: { taskId: "start-task-modal-1", daemonInstanceId: "local" } },
        });
        yield create(StartSessionEventSchema, {
          event: { case: "result", value: { sessionId: CHILD_SESSION_ID } },
        });
      },
    });
  return Object.assign(backend, { startRequests });
}

// ---------------------------------------------------------------------------
// Setup
// ---------------------------------------------------------------------------

beforeEach(() => {
  cy.viewport(1280, 800);
  cy.clearLocalStorage();
  cy.clearAllSessionStorage();
  window.localStorage.setItem("tddy_session_token", "fake-token");
});

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

it("opens the session-creation dialog when Start session is clicked, without starting a session yet", () => {
  // Given
  const backend = aPrStackModalBackend();

  // When
  openProjectStackViewOf(backend, ORCHESTRATOR_SESSION_ID);
  prStackScreenPage.startSessionBtn("n1").click();

  // Then — the shared creation form appears in a dialog and no StartSession has fired.
  prStackScreenPage.createSessionDialog().should("be.visible");
  prStackScreenPage.createSessionPaneInDialog().should("be.visible");
  cy.wrap(backend).should((b) => {
    expect(b.startRequests).to.have.length(0);
  });
});

it("pre-fills the planned PR's branch and prompt in the dialog", () => {
  // Given
  const backend = aPrStackModalBackend();

  // When — the stack has no session whose type the child could follow, so the operator picks one
  openProjectStackViewOf(backend, ORCHESTRATOR_SESSION_ID);
  prStackScreenPage.startSessionBtn("n1").click();
  createSessionPage.switchToClaudeCliSession();

  // Then — the new-branch name is the planned branch and the prompt is the title + description.
  prStackScreenPage.dialogNewBranchNameInput().should("have.value", NODE_BRANCH);
  prStackScreenPage
    .dialogInitialPromptInput()
    .should("have.value", `${NODE_TITLE}\n\n${NODE_DESCRIPTION}`);
});

it("keeps Create Remote Branch checked for a stack node, so its branch is pushed at start", () => {
  // Given
  const backend = aPrStackModalBackend();

  // When
  openProjectStackViewOf(backend, ORCHESTRATOR_SESSION_ID);
  prStackScreenPage.startSessionBtn("n1").click();
  createSessionPage.switchToClaudeCliSession();
  prStackScreenPage.dialogCreateRemoteBranchToggle().should("be.checked");
  prStackScreenPage.dialogSubmitBtn().click();

  // Then — a node's branch is the base its successors' PRs target, unlike an ad-hoc session's.
  cy.wrap(backend).should((b) => {
    const calls = b.startRequests as Array<{ createRemoteBranch?: boolean }>;
    expect(calls).to.have.length(1);
    expect(calls[0].createRemoteBranch).to.equal(true);
  });
});

it("creates the stack-parented child session when the dialog is submitted", () => {
  // Given
  const backend = aPrStackModalBackend();

  // When
  openProjectStackViewOf(backend, ORCHESTRATOR_SESSION_ID);
  prStackScreenPage.startSessionBtn("n1").click();
  prStackScreenPage.dialogSubmitBtn().click();

  // Then — StartSession is parented to this orchestrator, carries the planned branch as the new
  // branch name, and the child appears in the drawer.
  cy.wrap(backend).should((b) => {
    const calls = b.startRequests as Array<{ workQueueParent?: string; newBranchName?: string }>;
    expect(calls).to.have.length(1);
    expect(calls[0].workQueueParent).to.equal(ORCHESTRATOR_SESSION_ID);
    expect(calls[0].newBranchName).to.equal(NODE_BRANCH);
  });
  sessionsDrawerPage.drawerItem(CHILD_SESSION_ID).should("exist");
});

it("names the planned node the child materializes on the StartSession it submits", () => {
  // Given
  const backend = aPrStackModalBackend();

  // When
  openProjectStackViewOf(backend, ORCHESTRATOR_SESSION_ID);
  prStackScreenPage.startSessionBtn("n1").click();
  prStackScreenPage.dialogSubmitBtn().click();

  // Then — the node id is what links the child to this row. Deriving it from `new_branch_name`
  // instead, as the daemon used to, unlinks the node the moment the operator renames the branch in
  // this dialog — and cannot be derived at all when the child spawns on another host (D34).
  cy.wrap(backend).should((b) => {
    const calls = b.startRequests as Array<{ workItemId?: string }>;
    expect(calls).to.have.length(1);
    expect(calls[0].workItemId).to.equal("n1");
  });
});
