/**
 * Acceptance: the create pane and the PR-stack "Start session" dialog hand a start off to its Progress
 * tab (`#start-tab` 8/8), the way the new-session modal does (7/8). Once the host names the start's
 * task, the `/sessions/new` pane gives way to the start's Progress tab (the dialog closes), the start
 * is in the list, and a start that found its branch taken offers "Use the existing branch" in the tab.
 *
 * One host, in memory: `StreamStartSession` plays a script per attempt (held at a gate where the spec
 * needs the in-between state) and `TaskService` serves each start's task as the script leaves it.
 *
 * PRD: docs/ft/web/1-WIP/PRD-2026-12-20-start-pane-handoff.md
 */

import React from "react";
import { create } from "@bufbuild/protobuf";
import { Code, ConnectError } from "@connectrpc/connect";
import type { InMemoryRpcBackend } from "tddy-connectrpc-testkit";
import { CatalogService } from "tddy-client-web/gen/catalog_pb";
import { ProjectService, type ProjectEntry } from "tddy-client-web/gen/project_pb";
import {
  BranchConflictSchema,
  SessionService,
  StartSessionEventSchema,
  type SessionEntry,
  type StartSessionEvent,
  type StartSessionRequest,
} from "tddy-client-web/gen/session_pb";
import {
  GetTaskResponseSchema,
  ReadTaskOutputResponseSchema,
  TaskInfoSchema,
  TaskOutputEventSchema,
  TaskService,
  TaskStatusProto,
} from "tddy-client-web/gen/tasks_pb";
import { SessionsDrawerScreen } from "../../src/SessionsDrawerScreen";
import { DEFAULT_TEST_DAEMON, withSelectedDaemon } from "../support/rpc/withSelectedDaemon";
import { aSessionServiceBackend } from "../support/rpc/daemonSessionHostBackend";
import { aSessionsDrawerBackend } from "../support/rpc/vncBackend";
import { openProjectStackViewOf } from "../support/rpc/openProjectStackView";
import { mountWithRpc } from "../support/rpc/inMemory";
import { servedAgentWire, withDeclaredSessionTypes } from "../support/servedAgents";
import { aPlannedNode, aWorkQueueJson } from "../support/rpc/prStackFixtures";
import { appLocationPage } from "../support/pages/appLocationPage";
import { createSessionPage } from "../support/pages/createSessionPage";
import { prStackScreenPage } from "../support/pages/prStackScreenPage";
import { sessionsDrawerPage } from "../support/pages/sessionsDrawerPage";
import { sessionStartPage } from "../support/pages/sessionStartPage";
import { sessionStartRowsPage } from "../support/pages/sessionStartRowsPage";

const HOST = DEFAULT_TEST_DAEMON.instanceId;
const PROJECT = "proj-beta";
const AGENT_OPTION = `claude@${HOST}`;
const TASK = "start-task-1";
const RETRY_TASK = "start-task-2";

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

const started = (taskId: string) =>
  create(StartSessionEventSchema, { event: { case: "started", value: { taskId, daemonInstanceId: HOST } } });
const branchTaken = (branch: string) =>
  create(StartSessionEventSchema, {
    event: {
      case: "result",
      value: {
        sessionId: "",
        branchConflict: create(BranchConflictSchema, {
          branch,
          owner: { exists: true, sessionId: "s-7", isActive: true, status: "active" },
          suggestedBranchName: `${branch}-1`,
        }),
      },
    },
  });

/** How the host's task for a start stands, as `TaskService` reports it. */
interface TaskState {
  status: TaskStatusProto;
  error: string;
}

type StartScript = (attempt: number, tasks: Map<string, TaskState>) => AsyncGenerator<StartSessionEvent>;

const running = (): TaskState => ({ status: TaskStatusProto.TASK_STATUS_RUNNING, error: "" });
const failed = (error: string): TaskState => ({ status: TaskStatusProto.TASK_STATUS_FAILED, error });

/**
 * A start player: `streamStartSession` plays `script(attempt, tasks)` for each streamed start, and
 * `serveTasks(backend)` serves each start's task as the script leaves it, the way the host's start
 * task would. `startRequests` are the start requests it received.
 */
function aStartPlayer(script: StartScript) {
  const tasks = new Map<string, TaskState>();
  const startRequests: StartSessionRequest[] = [];
  const taskInfo = (taskId: string) => {
    const task = tasks.get(taskId);
    if (task === undefined) throw new ConnectError(`no task ${taskId}`, Code.NotFound);
    return create(TaskInfoSchema, {
      taskId,
      kind: "start_session",
      status: task.status,
      errorMessage: task.error,
      logNextOffset: 0n,
      kept: true,
    });
  };
  const streamStartSession = (request: StartSessionRequest) => {
    startRequests.push(request);
    return script(startRequests.length, tasks);
  };
  const serveTasks = (backend: InMemoryRpcBackend) =>
    backend.implement(TaskService, {
      getTask: async (request) => create(GetTaskResponseSchema, { task: taskInfo(request.taskId) }),
      readTaskOutput: async (request) =>
        create(ReadTaskOutputResponseSchema, { task: taskInfo(request.taskId), lines: [], nextOffset: 0n }),
      watchTask: async function* (request) {
        const info = taskInfo(request.taskId);
        if (info.status !== TaskStatusProto.TASK_STATUS_RUNNING) {
          yield create(TaskOutputEventSchema, { channelId: request.channelId, status: info.status });
        }
      },
    });
  return { startRequests, streamStartSession, serveTasks };
}

/** The sessions screen over a host listing `beta` and serving Claude, its starts played by `script`. */
function aScreenStartingWith(script: StartScript) {
  const starts = aStartPlayer(script);
  const backend = starts.serveTasks(
    aSessionServiceBackend({
      projectsOverride: [
        { projectId: PROJECT, name: "beta", mainBranchRef: "origin/master", homeSessionId: "", daemonInstanceId: HOST },
      ] as Partial<ProjectEntry>[],
      agents: [{ id: "claude", label: "Claude" }],
      streamStartSession: starts.streamStartSession,
    }),
  );
  mountWithRpc(withSelectedDaemon(<SessionsDrawerScreen />), backend);
  return { startRequests: starts.startRequests };
}

/** Open `/sessions/new` and start Claude on `beta`, on a new branch when one is named. */
function startFromThePane(branch?: string) {
  sessionsDrawerPage.newSessionBtn().click();
  createSessionPage.selectProject(PROJECT);
  createSessionPage.selectAgent(AGENT_OPTION);
  if (branch !== undefined) createSessionPage.typeNewBranchName(branch);
  sessionsDrawerPage.createSessionSubmitBtn().should("not.be.disabled").click();
}

beforeEach(() => {
  cy.viewport(1280, 800);
  cy.clearLocalStorage();
  cy.clearAllSessionStorage();
  window.localStorage.setItem("tddy_session_token", "fake-token");
  appLocationPage.reset();
});

// ---------------------------------------------------------------------------

describe("The /sessions/new pane — handing a start off", () => {
  it("opens the start's Progress tab from the new-session pane once the start has a task", () => {
    // Given a start that clones until released
    aScreenStartingWith(async function* (_attempt, tasks) {
      tasks.set(TASK, running());
      yield started(TASK);
      await aGate().held;
    });

    // When
    startFromThePane();

    // Then
    appLocationPage.expectPath(`/sessions/start/${TASK}`);
    appLocationPage.expectParam("host", HOST);
    sessionStartPage.progressTab().should("have.attr", "aria-selected", "true");
    sessionsDrawerPage.createSessionPane().should("not.exist");
  });

  it("shows the pane's start in the session list at once", () => {
    // Given
    aScreenStartingWith(async function* (_attempt, tasks) {
      tasks.set(TASK, running());
      yield started(TASK);
      await aGate().held;
    });

    // When
    startFromThePane();

    // Then the row is there before the host's list carries the start
    sessionStartRowsPage.row(TASK).should("have.attr", "data-state", "running").and("contain.text", "Claude");
    sessionStartRowsPage.projectGroup(PROJECT).within(() => sessionStartRowsPage.row(TASK).should("exist"));
  });

  it("offers the branch-conflict choices in the Progress tab when a pane start finds its branch taken, and hands off the add-agent retry", () => {
    // Given a start whose branch another session owns, and whose retry runs
    const host = aScreenStartingWith(async function* (attempt, tasks) {
      if (attempt === 1) {
        tasks.set(TASK, running());
        yield started(TASK);
        tasks.set(TASK, failed("branch feat/auth is owned by session s-7"));
        yield branchTaken("feat/auth");
        return;
      }
      tasks.set(RETRY_TASK, running());
      yield started(RETRY_TASK);
      await aGate().held;
    });
    startFromThePane("feat/auth");

    // Then the tab offers every choice the pane's own conflict dialog offered
    sessionStartPage.switchToBranchOwner().should("be.visible");
    sessionStartPage.retryOnExistingBranch().should("be.visible");
    sessionStartPage.renameBranchInput().should("be.visible");

    // When
    sessionStartPage.retryOnExistingBranch().click();

    // Then the retry joins the taken branch, handed off like the first start
    cy.wrap(host).its("startRequests").should("have.length", 2);
    cy.wrap(host).then(({ startRequests }) => {
      expect({
        intent: startRequests[1].branchWorktreeIntent,
        branch: startRequests[1].selectedBranchToWorkOn,
        newBranch: startRequests[1].newBranchName,
      }).to.deep.equal({ intent: "work_on_selected_branch", branch: "feat/auth", newBranch: "" });
    });
    appLocationPage.expectPath(`/sessions/start/${RETRY_TASK}`);
  });
});

// ---------------------------------------------------------------------------

const ORCHESTRATOR_SESSION_ID = "pr-stack-session-3333-0000-0000-0000-000000000031";
const STACK_PROJECT = "proj-pr-stack";

const ORCHESTRATOR_SESSION: Partial<SessionEntry> = {
  sessionId: ORCHESTRATOR_SESSION_ID,
  createdAt: "2026-07-02T09:00:00Z",
  status: "idle",
  repoPath: "/home/dev/pr-stack-project",
  pid: 0,
  isActive: false,
  projectId: STACK_PROJECT,
  daemonInstanceId: "",
  workflowGoal: "",
  pendingElicitation: false,
  orchestratorSessionId: "",
  recipe: "pr-stack",
  sessionType: "claude-cli",
  workQueueJson: aWorkQueueJson(1, [
    aPlannedNode({
      itemId: "n1",
      title: "Add token store",
      description: "Persist and retrieve auth tokens",
      branchSuggestion: "feature/auth-stack/token-store",
    }),
  ]),
};

/** The drawer at the orchestrator's stack view, with everything the Start-session dialog loads. */
function aStackViewStartingWith(script: StartScript) {
  const backend = aSessionsDrawerBackend([ORCHESTRATOR_SESSION])
    .onUnary(ProjectService.method.listProjects, () => ({
      projects: [
        {
          projectId: STACK_PROJECT,
          name: "pr-stack-project",
          gitUrl: "https://example.com/pr-stack.git",
          mainRepoPath: "/home/dev/pr-stack-project",
          daemonInstanceId: "local",
        },
      ],
    }))
    .onUnary(CatalogService.method.listAgents, () =>
      withDeclaredSessionTypes({ agents: [{ id: "claude", label: "Claude", ...servedAgentWire("claude") }] }),
    )
    .onUnary(CatalogService.method.listAgentModels, () => ({
      models: [{ id: "claude-opus-4-8", label: "Claude Opus 4.8" }],
      defaultModel: "claude-opus-4-8",
    }))
    .onUnary(CatalogService.method.listTools, () => ({ tools: [{ path: "/usr/bin/tddy-coder", label: "tddy-coder" }] }))
    .onUnary(CatalogService.method.listSubagents, () => ({ subagents: [] }))
    .onUnary(ProjectService.method.listProjectBranches, () => ({ branches: [], defaultRemote: "origin" }));
  // This backend serves SessionService only through `onUnary` stubs, so the stream is its one
  // service registration and is not shadowed.
  const starts = aStartPlayer(script);
  starts.serveTasks(backend.implement(SessionService, { streamStartSession: starts.streamStartSession }));
  openProjectStackViewOf(backend, ORCHESTRATOR_SESSION_ID);
}

describe("The PR-stack Start session dialog — handing a start off", () => {
  it("closes the dialog and opens the start's Progress tab once the start has a task", () => {
    // Given
    aStackViewStartingWith(async function* (_attempt, tasks) {
      tasks.set(TASK, running());
      yield started(TASK);
      await aGate().held;
    });

    // When
    prStackScreenPage.startSessionBtn("n1").click();
    prStackScreenPage.dialogSubmitBtn().should("not.be.disabled").click();

    // Then
    prStackScreenPage.createSessionDialog().should("not.exist");
    appLocationPage.expectPath(`/sessions/start/${TASK}`);
    sessionStartPage.progressTab().should("have.attr", "aria-selected", "true");
  });
});
