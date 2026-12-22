/**
 * Acceptance: a planned PR's "Start session" dialog hands its start off (`#start-tab` 8/8). Once the
 * host names the start's task the dialog closes and the view tells its caller
 * (`onChildStartHandedOff`), so the screen can open the start's Progress tab; the work item is still
 * bound to the child session (`onChildSessionStarted`) once the start has created it.
 *
 * The view is mounted on its own under the screen's hand-off store, over one in-memory host whose
 * `StreamStartSession` is held at a gate. The drawer-driven twin is
 * `tddy-session-web`'s `CreateSessionHandOffScreenAcceptance`.
 *
 * PRD: docs/ft/web/1-WIP/PRD-2026-12-20-start-pane-handoff.md
 */

import React from "react";
import { createClient } from "@connectrpc/connect";
import { create } from "@bufbuild/protobuf";
import { anInMemoryRpcBackend } from "tddy-connectrpc-testkit";
import { HandedOffStartsProvider } from "tddy-session-create-web";
import { CatalogService } from "tddy-client-web/gen/catalog_pb";
import { WorkQueueService } from "tddy-client-web/gen/work_queue_pb";
import { ProjectService } from "tddy-client-web/gen/project_pb";
import { SessionService, StartSessionEventSchema, type StartSessionEvent } from "tddy-client-web/gen/session_pb";
import { SessionFilesService } from "tddy-client-web/gen/session_files_pb";
import { WorktreeService } from "tddy-client-web/gen/worktree_pb";
import { WorkQueueView } from "../../src";
import { prStackScreenPage } from "../support/pages/prStackScreenPage";
import { aPlannedNode, aWorkQueueJson } from "../support/rpc/prStackFixtures";

const HOST = "local";
const TASK = "start-task-1";
const CHILD_SESSION = "child-session";

const THE_STACK = {
  projectId: "proj-pr-stack",
  queueId: "0190b000-0000-7000-8000-0000000000ab",
  daemonInstanceId: HOST,
};

const THE_PLAN = aWorkQueueJson(1, [
  aPlannedNode({
    itemId: "n1",
    title: "Add token store",
    description: "Persist and retrieve auth tokens",
    branchSuggestion: "feature/auth-stack/token-store",
  }),
]);

interface Gate {
  held: Promise<void>;
  release: () => void;
}

function aGate(): Gate {
  let release: () => void = () => undefined;
  const held = new Promise<void>((resolve) => {
    release = resolve;
  });
  return { held, release: () => release() };
}

const started = () =>
  create(StartSessionEventSchema, { event: { case: "started", value: { taskId: TASK, daemonInstanceId: HOST } } });
const created = () =>
  create(StartSessionEventSchema, { event: { case: "result", value: { sessionId: CHILD_SESSION } } });

/** The host: the stack, everything the dialog loads, and a `StreamStartSession` that plays `script`. */
function aHost(script: () => AsyncGenerator<StartSessionEvent>) {
  return anInMemoryRpcBackend()
    .onUnary(WorkQueueService.method.getWorkQueue, () =>
      create(WorkQueueService.method.getWorkQueue.output, { workQueueJson: THE_PLAN }),
    )
    .onUnary(ProjectService.method.listProjects, () =>
      create(ProjectService.method.listProjects.output, {
        projects: [
          {
            projectId: THE_STACK.projectId,
            name: "pr-stack-project",
            mainRepoPath: "/home/dev/pr-stack-project",
            daemonInstanceId: HOST,
          },
        ],
      }),
    )
    .onUnary(CatalogService.method.listAgents, () =>
      create(CatalogService.method.listAgents.output, {
        agents: [{ id: "claude", label: "Claude", sessionType: "claude-cli" }],
        sessionTypes: [
          { sessionType: "tool", label: "Tool", launch: "tddy_coder" },
          { sessionType: "claude-cli", label: "Claude", launch: "agent_cli" },
        ],
      }),
    )
    .onUnary(CatalogService.method.listAgentModels, () =>
      create(CatalogService.method.listAgentModels.output, {
        models: [{ id: "claude-opus-4-8", label: "Claude Opus 4.8" }],
        defaultModel: "claude-opus-4-8",
      }),
    )
    .onUnary(CatalogService.method.listTools, () =>
      create(CatalogService.method.listTools.output, { tools: [{ path: "/usr/bin/tddy-coder", label: "tddy-coder" }] }),
    )
    .onUnary(CatalogService.method.listSubagents, () =>
      create(CatalogService.method.listSubagents.output, { subagents: [] }),
    )
    .onUnary(ProjectService.method.listProjectBranches, () =>
      create(ProjectService.method.listProjectBranches.output, { branches: [], defaultRemote: "origin" }),
    )
    .onUnary(SessionService.method.listSessions, () => create(SessionService.method.listSessions.output, {}))
    .implement(SessionService, { streamStartSession: () => script() });
}

/** The view under the hand-off store, its callbacks recorded as `@onChildStartHandedOff`, `@onChildSessionStarted`. */
function mountViewOver(backend: ReturnType<typeof aHost>) {
  const transport = backend.transport();
  cy.mountWithClients(
    <HandedOffStartsProvider>
      <WorkQueueView
        address={THE_STACK}
        workQueueClient={createClient(WorkQueueService, transport)}
        watchClient={createClient(WorkQueueService, transport)}
        client={createClient(SessionService, transport)}
        projectClient={createClient(ProjectService, transport)}
        catalogClient={createClient(CatalogService, transport)}
        sessionFilesClient={createClient(SessionFilesService, transport)}
        worktreeClient={createClient(WorktreeService, transport)}
        sessionToken="fake-token"
        onChildStartHandedOff={cy.stub().as("onChildStartHandedOff")}
        onChildSessionStarted={cy.stub().as("onChildSessionStarted")}
      />
    </HandedOffStartsProvider>,
    backend,
  );
}

/** Start a Claude session for planned PR `n1` from its dialog. */
function startTheNodeAsClaude() {
  prStackScreenPage.startSessionBtn("n1").click();
  prStackScreenPage.dialogSwitchToClaudeCliSession();
  prStackScreenPage.dialogSubmitBtn().should("not.be.disabled").click();
}

beforeEach(() => {
  cy.viewport(1280, 800);
});

it("closes the PR-stack start dialog once the start has a task", () => {
  // Given a start that clones until released
  mountViewOver(
    aHost(async function* () {
      yield started();
      await aGate().held;
    }),
  );

  // When
  startTheNodeAsClaude();

  // Then
  prStackScreenPage.createSessionDialog().should("not.exist");
  cy.get("@onChildStartHandedOff").should("have.been.calledOnce").its("firstCall.args.0.taskId").should("equal", TASK);
  cy.get("@onChildSessionStarted").should("not.have.been.called");
});

it("binds the work item to the session once the dialog's start succeeds", () => {
  // Given a start that is ready once released, its dialog already closed
  const ready = aGate();
  mountViewOver(
    aHost(async function* () {
      yield started();
      await ready.held;
      yield created();
    }),
  );
  startTheNodeAsClaude();
  prStackScreenPage.createSessionDialog().should("not.exist");

  // When
  cy.wrap(null).then(() => ready.release());

  // Then
  cy.get("@onChildSessionStarted")
    .should("have.been.calledOnce")
    .its("firstCall.args.0")
    .should("deep.include", { sessionId: CHILD_SESSION, projectId: THE_STACK.projectId });
});
