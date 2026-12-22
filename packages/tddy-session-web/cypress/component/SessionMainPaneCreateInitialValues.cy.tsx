/**
 * Acceptance: the New-session form opens with what NewSessionModal's **More options** handed over
 * (n34) — the drawer screen passes the values to `SessionMainPane`, which forwards them to the form.
 *
 * Feature: docs/ft/web/1-WIP/PRD-2026-12-03-new-session-modal.md § Web — the `/sessions/new` form (10)
 */

import React from "react";
import { create } from "@bufbuild/protobuf";
import { createClient } from "@connectrpc/connect";
import { anInMemoryRpcBackend } from "tddy-connectrpc-testkit";
import { CatalogService, ListAgentModelsResponseSchema, ListAgentsResponseSchema, ListSubagentsResponseSchema, ListToolsResponseSchema } from "tddy-client-web/gen/catalog_pb";
import { ListProjectsResponseSchema, ProjectService } from "tddy-client-web/gen/project_pb";
import { ListSessionsResponseSchema, SessionService } from "tddy-client-web/gen/session_pb";
import { SessionFilesService } from "tddy-client-web/gen/session_files_pb";
import { WorktreeService } from "tddy-client-web/gen/worktree_pb";
import { SessionMainPane } from "tddy-session-web";
import { TEST_IDS, byTestId } from "../support/testIds";

const PROJECT = "p-tddy";

/** A daemon serving one project and the Codex agent. */
function aDaemonServingCodex() {
  const agents = [{ id: "codex", label: "Codex", sessionType: "codex-cli", defaultModel: "gpt-5.3-codex", placements: ["host"] }];
  return anInMemoryRpcBackend()
    .onUnary(SessionService.method.listSessions, () => create(ListSessionsResponseSchema, { sessions: [] }))
    .onUnary(ProjectService.method.listProjects, () =>
      create(ListProjectsResponseSchema, { projects: [{ projectId: PROJECT, name: "tddy-coder", mainRepoPath: "/home/dev/tddy-coder" }] }),
    )
    .onUnary(CatalogService.method.listAgents, () =>
      create(ListAgentsResponseSchema, {
        agents,
        sessionTypes: [
          { sessionType: "tool", label: "Tool", launch: "tddy_coder" },
          { sessionType: "codex-cli", label: "Codex", launch: "agent_cli" },
        ],
      }),
    )
    .onUnary(CatalogService.method.listAgentModels, () =>
      create(ListAgentModelsResponseSchema, { models: [{ id: "gpt-5.3-codex", label: "gpt-5.3-codex" }], defaultModel: "gpt-5.3-codex" }),
    )
    .onUnary(CatalogService.method.listTools, () => create(ListToolsResponseSchema, { tools: [] }))
    .onUnary(CatalogService.method.listSubagents, () => create(ListSubagentsResponseSchema, { subagents: [] }));
}

describe("SessionMainPane — the New-session form's pre-fill", () => {
  it("the New-session form opens with the values a More options hand-off carried", () => {
    // Given
    const backend = aDaemonServingCodex();
    const transport = backend.transport();

    // When
    cy.mountWithClients(
      <SessionMainPane
        onStartHandedOff={() => undefined}
        host={null}
        selectedSession={null}
        attachment={{ status: "idle" }}
        inspectorState="closed"
        onToggleInspector={() => undefined}
        onInspectorClose={() => undefined}
        onInspectorExpand={() => undefined}
        onInspectorRestore={() => undefined}
        onResume={() => undefined}
        onResumeSession={() => Promise.resolve()}
        onDelete={() => undefined}
        onTerminate={() => undefined}
        isCreating
        client={createClient(SessionService, transport)}
        projectClient={createClient(ProjectService, transport)}
        catalogClient={createClient(CatalogService, transport)}
        sessionFilesClient={createClient(SessionFilesService, transport)}
        worktreeClient={createClient(WorktreeService, transport)}
        sessionToken="tok"
        createInitialValues={{
          sessionType: "codex-cli",
          projectId: PROJECT,
          initialPrompt: "Fix the flaky test",
          branchIntent: "new_branch_from_base",
          newBranchName: "fix/flaky-test",
        }}
      />,
      backend,
    );

    // Then
    byTestId(TEST_IDS.createSessionInitialPromptInput, { timeout: 5000 }).should("have.value", "Fix the flaky test");
    byTestId(TEST_IDS.createSessionNewBranchNameInput, { timeout: 5000 }).should("have.value", "fix/flaky-test");
  });
});
