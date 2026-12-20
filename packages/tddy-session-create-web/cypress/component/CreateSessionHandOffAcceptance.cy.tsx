/**
 * Acceptance: the create pane and the PR-stack "Start session" dialog hand a start off (`#start-tab`
 * 8/8). Once the host names the start's task, the pane hands the stream to the screen's
 * `HandedOffStartsProvider` and tells its caller (`onHandedOff`), showing no step list or Cancel of
 * its own; the session id still reaches `onCreated` when the start succeeds. A refusal before the
 * start has a task keeps the form with the host's reason.
 *
 * One host, in memory: `StreamStartSession` plays the script a test gives it, held at a gate where the
 * test needs the in-between state.
 *
 * PRD: docs/ft/web/1-WIP/PRD-2026-12-20-start-pane-handoff.md
 */

import React from "react";
import { aClientsPortDouble } from "tddy-client-web/testkit";
import { Code, ConnectError, createClient } from "@connectrpc/connect";
import { create, type DescMethodUnary, type MessageInitShape, type MessageShape } from "@bufbuild/protobuf";
import { anInMemoryRpcBackend, type InMemoryRpcBackend } from "tddy-connectrpc-testkit";
import type { DaemonHost } from "tddy-client-web";
import { CatalogService } from "tddy-client-web/gen/catalog_pb";
import { ProjectService } from "tddy-client-web/gen/project_pb";
import {
  SessionService,
  StartPhase_Boundary,
  StartPhase_Step,
  StartSessionEventSchema,
  type StartSessionEvent,
} from "tddy-client-web/gen/session_pb";
import { SessionFilesService } from "tddy-client-web/gen/session_files_pb";
import { TaskService } from "tddy-client-web/gen/tasks_pb";
import { WorktreeService } from "tddy-client-web/gen/worktree_pb";
import { CreateSessionPane } from "../../src/CreateSessionPane";
import { CreateSessionDialog } from "../../src/CreateSessionDialog";
import { HandedOffStartsProvider } from "../../src/handedOffStarts";
import { servedAgentWire, withDeclaredSessionTypes } from "../support/servedAgents";
import { createSessionPage } from "../support/pages/createSessionPage";

const HOST = "workstation-1";
const DAEMON_HOSTS: DaemonHost[] = [{ instanceId: HOST, label: "workstation-1 (this daemon)" }];
const CLAUDE_OPTION = `claude@${HOST}`;
const PROJECT = "proj-1";
const TASK = "start-task-1";
const SESSION = "session-1";

// ---------------------------------------------------------------------------
// The host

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

function answering<M extends DescMethodUnary>(
  method: M,
  init: MessageInitShape<M["output"]>,
): () => MessageShape<M["output"]> {
  return () => create<M["output"]>(method.output, init);
}

const started = () =>
  create(StartSessionEventSchema, { event: { case: "started", value: { taskId: TASK, daemonInstanceId: HOST } } });
const cloning = () =>
  create(StartSessionEventSchema, {
    event: { case: "phase", value: { step: StartPhase_Step.CLONE, boundary: StartPhase_Boundary.BEGIN } },
  });
const created = () => create(StartSessionEventSchema, { event: { case: "result", value: { sessionId: SESSION } } });

/** A host whose `StreamStartSession` plays `script`, besides everything the form loads. */
function aHost(script: () => AsyncGenerator<StartSessionEvent>): InMemoryRpcBackend {
  return anInMemoryRpcBackend()
    .onUnary(SessionService.method.listSessions, answering(SessionService.method.listSessions, {}))
    .onUnary(
      CatalogService.method.listAgentModels,
      answering(CatalogService.method.listAgentModels, {
        models: [{ id: "claude-opus-4-8", label: "Claude Opus 4.8" }],
        defaultModel: "claude-opus-4-8",
      }),
    )
    .onUnary(
      ProjectService.method.listProjects,
      answering(ProjectService.method.listProjects, {
        projects: [{ projectId: PROJECT, name: "Test Project", mainRepoPath: "/repo" }],
      }),
    )
    .onUnary(
      CatalogService.method.listAgents,
      answering(
        CatalogService.method.listAgents,
        withDeclaredSessionTypes({ agents: [{ id: "claude", label: "Claude", ...servedAgentWire("claude") }] }),
      ),
    )
    .onUnary(
      CatalogService.method.listTools,
      answering(CatalogService.method.listTools, { tools: [{ path: "/usr/bin/tddy-coder", label: "tddy-coder" }] }),
    )
    .onUnary(CatalogService.method.listSubagents, answering(CatalogService.method.listSubagents, {}))
    .onUnary(
      ProjectService.method.listProjectBranches,
      answering(ProjectService.method.listProjectBranches, { branches: ["origin/main"], defaultRemote: "origin" }),
    )
    .implement(SessionService, { streamStartSession: () => script() });
}

/** The services the form takes, all on `backend`. */
function clientsOf(backend: InMemoryRpcBackend) {
  const transport = backend.transport();
  return {
    client: createClient(SessionService, transport),
    projectClient: createClient(ProjectService, transport),
    catalogClient: createClient(CatalogService, transport),
    sessionFilesClient: createClient(SessionFilesService, transport),
    worktreeClient: createClient(WorktreeService, transport),
    taskClient: createClient(TaskService, transport),
  };
}

/** The create pane under the screen's hand-off store, its callbacks recorded as `@onHandedOff`, `@onCreated`. */
function mountThePaneOver(backend: InMemoryRpcBackend) {
  cy.mountWithClients(
    <HandedOffStartsProvider>
      <CreateSessionPane
        {...clientsOf(backend)}
        sessionToken="fake-token"
        onCancel={cy.stub().as("onCancel")}
        onCreated={cy.stub().as("onCreated")}
        onHandedOff={cy.stub().as("onHandedOff")}
      />
    </HandedOffStartsProvider>,
    backend,
    { clients: aClientsPortDouble(backend, { daemons: DAEMON_HOSTS }) },
  );
}

/** The PR-stack "Start session" dialog, open, under the hand-off store. */
function mountTheDialogOver(backend: InMemoryRpcBackend) {
  cy.mountWithClients(
    <HandedOffStartsProvider>
      <CreateSessionDialog
        open
        {...clientsOf(backend)}
        sessionToken="fake-token"
        onClose={cy.stub().as("onClose")}
        onCreated={cy.stub().as("onCreated")}
        onHandedOff={cy.stub().as("onHandedOff")}
      />
    </HandedOffStartsProvider>,
    backend,
    { clients: aClientsPortDouble(backend, { daemons: DAEMON_HOSTS }) },
  );
}

function startClaudeOnTheProject() {
  createSessionPage.selectProject(PROJECT);
  createSessionPage.selectAgent(CLAUDE_OPTION);
  createSessionPage.submit();
}

/** The start `@onHandedOff` was first called with, as the screen would read it. */
function theHandedOffStart() {
  return cy
    .get("@onHandedOff")
    .should("have.been.calledOnce")
    .its("firstCall.args.0")
    .then((start) => ({
      taskId: start.taskId,
      daemonInstanceId: start.daemonInstanceId,
      projectId: start.projectId,
      outcome: start.outcome,
    }));
}

beforeEach(() => {
  cy.viewport(1280, 800);
});

// ---------------------------------------------------------------------------

describe("Create session pane — handing a start off", () => {
  it("hands the start off once it has a task and no longer shows the step list or Cancel", () => {
    // Given a start that clones until released
    const cloned = aGate();
    mountThePaneOver(
      aHost(async function* () {
        yield started();
        yield cloning();
        await cloned.held;
      }),
    );

    // When
    startClaudeOnTheProject();

    // Then
    theHandedOffStart().should("deep.equal", {
      taskId: TASK,
      daemonInstanceId: HOST,
      projectId: PROJECT,
      outcome: { kind: "running" },
    });
    createSessionPage.startProgress().should("not.exist");
    createSessionPage.startCancelButton().should("not.exist");
    cy.get("@onCreated").should("not.have.been.called");
  });

  it("keeps the form with the daemon's reason when the start is refused before it has a task", () => {
    // Given
    mountThePaneOver(
      aHost(async function* () {
        throw new ConnectError("claude is not installed on this host", Code.FailedPrecondition);
      }),
    );

    // When
    startClaudeOnTheProject();

    // Then
    createSessionPage.error().should("contain.text", "claude is not installed on this host");
    createSessionPage.submitButton().should("not.be.disabled");
    cy.get("@onHandedOff").should("not.have.been.called");
  });

  it("passes the session id to onCreated once the handed-off start succeeds", () => {
    // Given a start that is ready once released
    const ready = aGate();
    mountThePaneOver(
      aHost(async function* () {
        yield started();
        await ready.held;
        yield created();
      }),
    );
    startClaudeOnTheProject();
    theHandedOffStart().its("taskId").should("equal", TASK);
    cy.get("@onCreated").should("not.have.been.called");

    // When
    cy.wrap(null).then(() => ready.release());

    // Then
    cy.get("@onCreated").should("have.been.calledOnceWith", SESSION);
  });
});

describe("PR-stack Start session dialog — handing a start off", () => {
  it("hands the dialog's start off once it has a task, so its caller can close it", () => {
    // Given
    mountTheDialogOver(
      aHost(async function* () {
        yield started();
        await aGate().held;
      }),
    );

    // When
    startClaudeOnTheProject();

    // Then
    theHandedOffStart().its("taskId").should("equal", TASK);
    cy.get("@onClose").should("not.have.been.called");
    cy.get("@onCreated").should("not.have.been.called");
  });
});
