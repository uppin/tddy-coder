/**
 * Acceptance: the new-session modal hands a start off to its Progress tab and closes (`#start-tab`
 * 7/8). The modal streams its start; once the host names the start's task the modal closes, the start
 * is in the list, and its Progress tab is open. A refusal before that keeps the modal open. A Shell
 * start opens its terminal tab once its session is ready, and a start that found its branch taken or
 * tmux missing offers the retry in its Progress tab — a new start, handed off the same way.
 *
 * One host, in memory: `StreamStartSession` plays a script per attempt (held at a gate where the spec
 * needs the in-between state), `TaskService` serves each start's task as the script leaves it, and
 * `StartTerminalSession` records the Shell start's tab.
 *
 * PRD: docs/ft/web/1-WIP/PRD-2026-12-20-start-modal-handoff.md
 */

import React from "react";
import { create } from "@bufbuild/protobuf";
import { Code, ConnectError } from "@connectrpc/connect";
import { AgentInfoSchema, CatalogService, ListAgentsResponseSchema, type AgentInfo } from "tddy-client-web/gen/catalog_pb";
import type { ProjectEntry } from "tddy-client-web/gen/project_pb";
import {
  BranchConflictSchema,
  StartSessionEventSchema,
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
import {
  StartTerminalSessionResponseSchema,
  TerminalSessionService,
  type StartTerminalSessionRequest,
} from "tddy-client-web/gen/terminal_session_pb";
import { SessionsDrawerScreen } from "../../src/SessionsDrawerScreen";
import { DEFAULT_TEST_DAEMON, withSelectedDaemon } from "../support/rpc/withSelectedDaemon";
import { aSessionServiceBackend } from "../support/rpc/daemonSessionHostBackend";
import { mountWithRpc } from "../support/rpc/inMemory";
import { servedAgentWire, withDeclaredSessionTypes } from "../support/servedAgents";
import { appLocationPage } from "../support/pages/appLocationPage";
import { projectComposerPage as modal } from "../support/pages/projectComposerPage";
import { sessionStartPage } from "../support/pages/sessionStartPage";
import { sessionStartRowsPage } from "../support/pages/sessionStartRowsPage";

const HOST = DEFAULT_TEST_DAEMON.instanceId;
const PROJECT = "proj-beta";
const TASK = "start-task-1";
const RETRY_TASK = "start-task-2";
/** The session that already owns the branch a conflicting start asked for. */
const OWNER_SESSION = "s-7";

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
const resultFor = (sessionId: string) =>
  create(StartSessionEventSchema, { event: { case: "result", value: { sessionId } } });
const branchTaken = (branch: string) =>
  create(StartSessionEventSchema, {
    event: {
      case: "result",
      value: {
        sessionId: "",
        branchConflict: create(BranchConflictSchema, {
          branch,
          owner: { exists: true, sessionId: OWNER_SESSION, isActive: true, status: "active" },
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

/**
 * The host: listing `beta`, serving Claude, playing `script(attempt, tasks)` for each streamed start.
 * The script sets each start's task state as it goes, the way the host's start task would.
 */
function aHost(script: (attempt: number, tasks: Map<string, TaskState>) => AsyncGenerator<StartSessionEvent>) {
  const tasks = new Map<string, TaskState>();
  const startRequests: StartSessionRequest[] = [];
  const tabRequests: StartTerminalSessionRequest[] = [];
  const agents = [
    create(AgentInfoSchema, {
      id: "claude",
      label: "Claude",
      ...(servedAgentWire("claude") as Omit<Partial<AgentInfo>, "$typeName" | "$unknown">),
    }),
  ];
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
  const backend = aSessionServiceBackend({
    projectsOverride: [
      { projectId: PROJECT, name: "beta", mainBranchRef: "origin/master", homeSessionId: "", daemonInstanceId: HOST },
    ] as Partial<ProjectEntry>[],
    streamStartSession(request: StartSessionRequest) {
      startRequests.push(request);
      return script(startRequests.length, tasks);
    },
  })
    .onUnary(CatalogService.method.listAgents, () =>
      create(ListAgentsResponseSchema, { agents, sessionTypes: withDeclaredSessionTypes({ agents }).sessionTypes }),
    )
    .implement(TaskService, {
      getTask: async (request) => create(GetTaskResponseSchema, { task: taskInfo(request.taskId) }),
      readTaskOutput: async (request) =>
        create(ReadTaskOutputResponseSchema, { task: taskInfo(request.taskId), lines: [], nextOffset: 0n }),
      watchTask: async function* (request) {
        const info = taskInfo(request.taskId);
        if (info.status !== TaskStatusProto.TASK_STATUS_RUNNING) {
          yield create(TaskOutputEventSchema, { channelId: request.channelId, status: info.status });
        }
      },
    })
    .implement(TerminalSessionService, {
      startTerminalSession: async (request: StartTerminalSessionRequest) => {
        tabRequests.push(request);
        return create(StartTerminalSessionResponseSchema, { terminalId: "t-1" });
      },
    });
  mountWithRpc(withSelectedDaemon(<SessionsDrawerScreen />), backend);
  return { startRequests, tabRequests };
}

const running = (): TaskState => ({ status: TaskStatusProto.TASK_STATUS_RUNNING, error: "" });
const failed = (error: string): TaskState => ({ status: TaskStatusProto.TASK_STATUS_FAILED, error });
const succeeded = (): TaskState => ({ status: TaskStatusProto.TASK_STATUS_COMPLETED, error: "" });

beforeEach(() => {
  cy.viewport(1280, 800);
  cy.clearLocalStorage();
  cy.clearAllSessionStorage();
  window.localStorage.setItem("tddy_session_token", "fake-token");
  appLocationPage.reset();
});

// ---------------------------------------------------------------------------

describe("NewSessionModal over the sessions screen — handing a start off", () => {
  it("closes the modal and opens the start's Progress tab once the start has a task", () => {
    // Given a start that clones until released
    const cloned = aGate();
    aHost(async function* (_attempt, tasks) {
      tasks.set(TASK, running());
      yield started(TASK);
      await cloned.held;
    });
    modal.openComposerFor(PROJECT);
    modal.write("Fix the flaky test");

    // When
    modal.send();

    // Then
    modal.dialog().should("not.exist");
    appLocationPage.expectPath(`/sessions/start/${TASK}`);
    appLocationPage.expectParam("host", HOST);
    sessionStartPage.progressTab().should("have.attr", "aria-selected", "true");
  });

  it("shows the handed-off start in the session list at once", () => {
    // Given
    aHost(async function* (_attempt, tasks) {
      tasks.set(TASK, running());
      yield started(TASK);
      await aGate().held;
    });
    modal.openComposerFor(PROJECT);
    modal.write("Fix the flaky test");

    // When
    modal.send();

    // Then the row is there before the host's list carries the start
    sessionStartRowsPage.row(TASK).should("have.attr", "data-state", "running").and("contain.text", "Claude");
    sessionStartRowsPage.projectGroup(PROJECT).within(() => sessionStartRowsPage.row(TASK).should("exist"));
  });

  it("keeps the modal open with the daemon's reason when the start is refused before it has a task", () => {
    // Given
    aHost(async function* () {
      throw new ConnectError("claude is not installed on this host", Code.FailedPrecondition);
    });
    modal.openComposerFor(PROJECT);
    modal.write("Fix the flaky test");

    // When
    modal.send();

    // Then
    modal.error().should("contain.text", "claude is not installed on this host");
    modal.box().should("have.value", "Fix the flaky test");
    modal.assertAtComposerFor(PROJECT);
    sessionStartRowsPage.expectNoRow(TASK);
  });

  it("opens a Shell start's terminal tab once its session is ready", () => {
    // Given a Shell start that is ready once released
    const ready = aGate();
    const host = aHost(async function* (_attempt, tasks) {
      tasks.set(TASK, running());
      yield started(TASK);
      await ready.held;
      tasks.set(TASK, succeeded());
      yield resultFor("shell-1");
    });
    modal.openComposerFor(PROJECT);
    modal.chooseKind("shell");
    modal.send();
    modal.dialog().should("not.exist");
    cy.wrap(host).its("tabRequests").should("have.length", 0);

    // When
    cy.wrap(null).then(() => ready.release());

    // Then
    cy.wrap(host).its("tabRequests").should("have.length", 1);
    cy.wrap(host).then(({ tabRequests }) => expect(tabRequests[0].sessionId).to.equal("shell-1"));
  });

  it("offers to use the existing branch when the start finds the branch taken, and hands off the retry", () => {
    // Given a start whose branch another session owns, and whose retry runs
    const host = aHost(async function* (attempt, tasks) {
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
    modal.openComposerFor(PROJECT);
    modal.chooseKind("coding");
    modal.write("Fix the flaky test");
    modal.typeBranch("feat/auth");
    modal.send();

    // When
    sessionStartPage.retryOnExistingBranch().click();

    // Then the first start asked to be refused rather than renamed, and the retry joins the branch
    cy.wrap(host).its("startRequests").should("have.length", 2);
    cy.wrap(host).then(({ startRequests }) => {
      expect([
        { onBranchConflict: startRequests[0].onBranchConflict, newBranch: startRequests[0].newBranchName },
        {
          intent: startRequests[1].branchWorktreeIntent,
          branch: startRequests[1].selectedBranchToWorkOn,
          newBranch: startRequests[1].newBranchName,
          prompt: startRequests[1].initialPrompt,
        },
      ]).to.deep.equal([
        { onBranchConflict: "reject", newBranch: "feat/auth" },
        { intent: "work_on_selected_branch", branch: "feat/auth", newBranch: "", prompt: "Fix the flaky test" },
      ]);
    });
    appLocationPage.expectPath(`/sessions/start/${RETRY_TASK}`);
  });

  it("offers to start without tmux when the target has none, and hands off the retry", () => {
    // Given a start refused for want of tmux after it had its task, and whose retry runs
    const host = aHost(async function* (attempt, tasks) {
      if (attempt === 1) {
        tasks.set(TASK, running());
        yield started(TASK);
        tasks.set(TASK, failed("tmux is not installed on devbox"));
        throw new ConnectError("tmux is not installed on devbox", Code.FailedPrecondition);
      }
      tasks.set(RETRY_TASK, running());
      yield started(RETRY_TASK);
      await aGate().held;
    });
    modal.openComposerFor(PROJECT);
    modal.write("Fix the flaky test");
    modal.send();

    // When
    sessionStartPage.retryWithoutTmux().click();

    // Then
    cy.wrap(host).its("startRequests").should("have.length", 2);
    cy.wrap(host).then(({ startRequests }) => {
      expect({ runInTmux: startRequests[1].runInTmux, prompt: startRequests[1].initialPrompt }).to.deep.equal({
        runInTmux: false,
        prompt: "Fix the flaky test",
      });
    });
    appLocationPage.expectPath(`/sessions/start/${RETRY_TASK}`);
  });
  it("offers to switch to the session that owns a taken branch, and opens it without starting anything", () => {
    // Given a start whose branch another session owns
    const host = aHost(async function* (_attempt, tasks) {
      tasks.set(TASK, running());
      yield started(TASK);
      tasks.set(TASK, failed("branch feat/auth is owned by session s-7"));
      yield branchTaken("feat/auth");
    });
    modal.openComposerFor(PROJECT);
    modal.chooseKind("coding");
    modal.write("Fix the flaky test");
    modal.typeBranch("feat/auth");
    modal.send();

    // When
    sessionStartPage.switchToBranchOwner().click();

    // Then
    appLocationPage.expectPath(`/sessions/${OWNER_SESSION}`);
    cy.wrap(host).its("startRequests").should("have.length", 1);
  });

  it("offers to start on a different branch name when the branch is taken, and hands off the retry", () => {
    // Given a start whose branch another session owns, and whose retry runs
    const host = aHost(async function* (attempt, tasks) {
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
    modal.openComposerFor(PROJECT);
    modal.chooseKind("coding");
    modal.write("Fix the flaky test");
    modal.typeBranch("feat/auth");
    modal.send();

    // When
    sessionStartPage.retryOnBranchNamed("feat/auth-rewrite");

    // Then the retry asks for the new branch, with the same prompt
    cy.wrap(host).its("startRequests").should("have.length", 2);
    cy.wrap(host).then(({ startRequests }) => {
      expect({
        intent: startRequests[1].branchWorktreeIntent,
        newBranch: startRequests[1].newBranchName,
        prompt: startRequests[1].initialPrompt,
      }).to.deep.equal({ intent: "new_branch_from_base", newBranch: "feat/auth-rewrite", prompt: "Fix the flaky test" });
    });
    appLocationPage.expectPath(`/sessions/start/${RETRY_TASK}`);
  });
});
