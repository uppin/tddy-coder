/**
 * Acceptance: the Claude CLI new-session form's "Managed codebase" control (an explicit checkbox —
 * see docs/ft/coder/managed-codebase-workflow.md) lets the user attach one or more specialized
 * subagents to the session. Absent for the "tool" session type. Enabling the checkbox sets the
 * explicit `managed_codebase` flag (the recipe dimension is covered in CreateSessionManagedWorkflow).
 *
 * Uses the in-memory ConnectRPC backend (not `cy.intercept`) so the test asserts on the typed
 * `StartSession` request the component actually sent — mirrors
 * `CreateSessionSandboxToggle.cy.tsx`, the newest precedent in this file's sibling suite.
 */
import React from "react";
import { servedAgentWire, withDeclaredSessionTypes } from "../support/servedAgents";
import { createClient } from "@connectrpc/connect";
import { anInMemoryRpcBackend } from "tddy-connectrpc-testkit";
import { CreateSessionPane } from "../../src/CreateSessionPane";
import { SessionService } from "tddy-client-web/gen/session_pb";
import { ProjectService } from "tddy-client-web/gen/project_pb";
import { CatalogService } from "tddy-client-web/gen/catalog_pb";
import { SessionFilesService } from "tddy-client-web/gen/session_files_pb";
import { WorktreeService } from "tddy-client-web/gen/worktree_pb";
import { TEST_IDS, byTestId, createSessionAgentOption } from "../support/testIds";

/** The daemon serving this form. Its agents are offered under `<name>@<host>`: a bare name cannot
 *  say which host an agent lives on once more than one offers a def of that name, so the picker
 *  lists and submits qualified ids (docs/ft/daemon/session-agent-roster.md § Web UI). */
const HOST = "local";

const FASTCONTEXT = `fastcontext@${HOST}`;
const MY_EXPLORER = `my-explorer@${HOST}`;

/** A backend seeded with every RPC `CreateSessionPane` calls on mount, including two stubbed
 * specialized subagents, plus a StartSession stub. */
function aCreateSessionBackend() {
  return anInMemoryRpcBackend()
    .onUnary(SessionService.method.listSessions, () => ({ sessions: [] }))
    .onUnary(CatalogService.method.listAgentModels, () => ({
      models: [{ id: "claude-opus-4-8", label: "Claude Opus 4.8" }],
      defaultModel: "claude-opus-4-8",
    }))
    .onUnary(ProjectService.method.listProjects, () => ({
      projects: [{ projectId: "proj-1", name: "Test Project", mainRepoPath: "/repo" }],
    }))
    .onUnary(CatalogService.method.listAgents, () => withDeclaredSessionTypes({
      agents: [
        { id: "claude", label: "Claude", ...servedAgentWire("claude") },
      ],
    }))
    .onUnary(CatalogService.method.listTools, () => ({ tools: [] }))
    .onUnary(CatalogService.method.listSubagents, () => ({
      subagents: [
        {
          name: "fastcontext",
          label: "FastContext",
          model: "microsoft/FastContext-1.0-4B-RL",
          daemonInstanceId: HOST,
          agentId: `fastcontext@${HOST}`,
        },
        {
          name: "my-explorer",
          label: "My Explorer",
          model: "qwen2.5-coder:7b",
          daemonInstanceId: HOST,
          agentId: `my-explorer@${HOST}`,
        },
      ],
    }))
    .onUnary(SessionService.method.startSession, () => ({ sessionId: "managed-new-1" }));
}

function mountCreatePane(backend: ReturnType<typeof aCreateSessionBackend>) {
  const client = createClient(SessionService, backend.transport());
  const projectClient = createClient(ProjectService, backend.transport());
  const catalogClient = createClient(CatalogService, backend.transport());
  // The same host over the same wire, under the service that now serves the worktree RPCs.
  const sessionFilesClient = createClient(SessionFilesService, backend.transport());
  const worktreeClient = createClient(WorktreeService, backend.transport());
  cy.mount(
    <CreateSessionPane
      onHandedOff={cy.stub().as("onHandedOff")}
      client={client}
      projectClient={projectClient}
      catalogClient={catalogClient}
      sessionFilesClient={sessionFilesClient}
      worktreeClient={worktreeClient}
      sessionToken="tok"
      onCancel={cy.stub()}
      onCreated={cy.stub()}
    />,
  );
}

describe("CreateSession managed-codebase specialized-subagent picker", () => {
  beforeEach(() => {
    cy.viewport(1280, 800);
  });

  it("does not show the Managed codebase section for tool sessions", () => {
    // Given — the "tool" session type is selected by default
    mountCreatePane(aCreateSessionBackend());

    // Then
    byTestId(TEST_IDS.createSessionManagedCodebaseToggle).should("not.exist");
  });

  it("shows an unchecked Managed codebase control for claude-cli sessions", () => {
    // Given
    mountCreatePane(aCreateSessionBackend());

    // When
    byTestId(TEST_IDS.createSessionTypeClaudeCliBtn).click();

    // Then — the checkbox is present and unchecked. The subagent list is shown regardless: an
    // agent is attachable on any placement, so the orchestration toggle does not gate it.
    byTestId(TEST_IDS.createSessionManagedCodebaseToggle).should("be.visible").and("not.be.checked");
    byTestId(TEST_IDS.createSessionAgentPickerSection).should("be.visible");
  });

  it("enabling Managed codebase lists every subagent returned by ListSubagents", () => {
    // Given
    mountCreatePane(aCreateSessionBackend());
    byTestId(TEST_IDS.createSessionTypeClaudeCliBtn).click();

    // When
    byTestId(TEST_IDS.createSessionManagedCodebaseToggle).check();

    // Then
    byTestId(TEST_IDS.createSessionAgentPickerSection).should("be.visible");
    byTestId(createSessionAgentOption(FASTCONTEXT)).should("be.visible");
    byTestId(createSessionAgentOption(MY_EXPLORER)).should("be.visible");
  });

  it("creating a session with two selected subagents sends managedCodebase and both qualified ids", () => {
    // Given
    const backend = aCreateSessionBackend();
    mountCreatePane(backend);
    byTestId(TEST_IDS.createSessionTypeClaudeCliBtn).click();
    byTestId(TEST_IDS.createSessionProjectSelect).select("proj-1");
    byTestId(TEST_IDS.createSessionManagedCodebaseToggle).check();

    // When
    byTestId(createSessionAgentOption(FASTCONTEXT)).click();
    byTestId(createSessionAgentOption(MY_EXPLORER)).click();
    byTestId(TEST_IDS.createSessionSubmitBtn).should("not.be.disabled").click();

    // Then — the typed StartSession request carried managedCodebase + both qualified ids
    cy.wrap(null).should(() => {
      const calls = backend.callsTo(SessionService.method.startSession);
      expect(calls).to.have.length(1);
      expect(calls[0].sessionType).to.eq("claude-cli");
      expect(calls[0].managedCodebase).to.eq(true);
      expect(calls[0].specializedAgents).to.deep.equal([FASTCONTEXT, MY_EXPLORER]);
    });
  });
});
