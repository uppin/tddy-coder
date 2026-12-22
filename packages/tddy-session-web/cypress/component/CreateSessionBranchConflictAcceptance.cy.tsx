/**
 * Acceptance tests: creating a session on a branch another session already owns prompts the operator
 * instead of silently creating a `<branch>-1` suffixed branch.
 *
 * The daemon refuses the creation and reports `StartSessionResponse.branch_conflict` (a populated
 * response field, not an RPC error — see the PRD for why). Once the start is handed off
 * (`#start-tab` 8/8) its Progress tab offers the three choices the create pane's dialog offered:
 * switch to the owning session, add a second agent on the same branch, or name a different branch.
 *
 * PRD: docs/ft/daemon/session-branch-conflict.md
 */

import React from "react";
import { create } from "@bufbuild/protobuf";
import { Code, ConnectError } from "@connectrpc/connect";
import type { InMemoryRpcBackend } from "tddy-connectrpc-testkit";
import { SessionsDrawerScreen } from "../../src/SessionsDrawerScreen";
import { DEFAULT_TEST_DAEMON, withSelectedDaemon } from "../support/rpc/withSelectedDaemon";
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
import { mountWithRecordingLiveKitRpc } from "../support/rpc/recordingLiveKitRpc";
import { aSessionServiceBackend } from "../support/rpc/daemonSessionHostBackend";
import { sessionsDrawerPage } from "../support/pages/sessionsDrawerPage";
import { createSessionPage } from "../support/pages/createSessionPage";
import { sessionStartPage } from "../support/pages/sessionStartPage";
import { appLocationPage } from "../support/pages/appLocationPage";

// ---------------------------------------------------------------------------
// Fixtures
// ---------------------------------------------------------------------------

const HOST = DEFAULT_TEST_DAEMON.instanceId;
const PROJECT_ID = "proj-branch-conflict";
const AGENT_ID = "claude";

/**
 * The Agent select's option value. Qualified by the host that offers the agent while the common room
 * advertises daemons — this fixture advertises one, so the bare id names no option.
 */
const AGENT_OPTION = `${AGENT_ID}@${HOST}`;
/** The branch the operator asks for, already owned by OWNER_SESSION_ID. */
const OWNED_BRANCH = "feat/auth";
/** The name the daemon suggests instead — what the legacy suffixing path would have created. */
const SUGGESTED_BRANCH = "feat/auth-1";
const FREE_BRANCH = "feat/auth-rewrite";

const OWNER_SESSION_ID = "owner-session-0000-0000-0000-000000000001";
const CREATED_SESSION_ID = "created-session-0000-0000-0000-000000000002";

const OWNER_SESSION: Partial<SessionEntry> = {
  sessionId: OWNER_SESSION_ID,
  createdAt: "2026-07-30T09:00:00Z",
  status: "active",
  repoPath: "/home/dev/branch-conflict-project/feat-auth",
  pid: 4242,
  isActive: true,
  projectId: PROJECT_ID,
  branch: OWNED_BRANCH,
  orchestratorSessionId: "",
};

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
          owner: { exists: true, sessionId: OWNER_SESSION_ID, isActive: true, status: "active" },
          suggestedBranchName: `${branch}-1`,
        }),
      },
    },
  });
const created = () =>
  create(StartSessionEventSchema, { event: { case: "result", value: { sessionId: CREATED_SESSION_ID } } });

/**
 * A start player that refuses its first `refusals` starts with a branch conflict naming the branch
 * each start requested, then creates the session. `TaskService` serves each start's task as the
 * script leaves it, the way the host's start task would.
 */
function aBackendRefusing(refusals: number) {
  const tasks = new Map<string, TaskStatusProto>();
  const startRequests: StartSessionRequest[] = [];
  const taskInfo = (taskId: string) => {
    const status = tasks.get(taskId);
    if (status === undefined) throw new ConnectError(`no task ${taskId}`, Code.NotFound);
    return create(TaskInfoSchema, {
      taskId,
      kind: "start_session",
      status,
      errorMessage: status === TaskStatusProto.TASK_STATUS_FAILED ? "the branch is owned" : "",
      logNextOffset: 0n,
      kept: true,
    });
  };
  const streamStartSession = (request: StartSessionRequest) => {
    startRequests.push(request);
    const attempt = startRequests.length;
    const taskId = `start-task-${attempt}`;
    return (async function* (): AsyncGenerator<StartSessionEvent> {
      tasks.set(taskId, TaskStatusProto.TASK_STATUS_RUNNING);
      yield started(taskId);
      if (attempt <= refusals) {
        tasks.set(taskId, TaskStatusProto.TASK_STATUS_FAILED);
        yield branchTaken(request.newBranchName);
        return;
      }
      yield created();
    })();
  };
  const backend: InMemoryRpcBackend = aSessionServiceBackend({
    sessions: [OWNER_SESSION],
    projectsOverride: [{ projectId: PROJECT_ID, name: "Branch Conflict Project" }],
    agents: [{ id: AGENT_ID, label: "Claude (opus)" }],
    connectSession: { livekitRoom: `room-${OWNER_SESSION_ID}` },
    streamStartSession,
  }).implement(TaskService, {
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
  return Object.assign(backend, { startRequests });
}

/** Fill the creation form for a tool session on `branch` and submit it. */
function createSessionOnBranch(branch: string) {
  sessionsDrawerPage.newSessionBtn().click();
  createSessionPage.selectProject(PROJECT_ID);
  createSessionPage.selectAgent(AGENT_OPTION);
  createSessionPage.typeNewBranchName(branch);
  sessionsDrawerPage.createSessionSubmitBtn().should("not.be.disabled").click();
}

// ---------------------------------------------------------------------------
// Setup
// ---------------------------------------------------------------------------

beforeEach(() => {
  cy.viewport(1280, 800);
  cy.clearLocalStorage();
  cy.clearAllSessionStorage();
  // `SessionsDrawerScreen` reads the route on mount, and a test that navigates leaves the hash
  // behind for the next one — reset it so every test starts on the session list.
  window.location.hash = "";
  window.localStorage.setItem("tddy_session_token", "fake-token");
});

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

it("asks the daemon to reject an owned branch instead of suffixing it", () => {
  // Given
  const backend = aBackendRefusing(0);

  // When
  mountWithRecordingLiveKitRpc(withSelectedDaemon(<SessionsDrawerScreen />), backend);
  createSessionOnBranch(FREE_BRANCH);

  // Then — without this field the daemon silently creates `<branch>-1`.
  cy.wrap(backend).should((b) => {
    expect(b.startRequests).to.have.length(1);
    expect(b.startRequests[0].onBranchConflict).to.equal("reject");
  });
});

it("opens the start's Progress tab with the branch-conflict choices when the branch is owned", () => {
  // Given
  const backend = aBackendRefusing(1);

  // When
  mountWithRecordingLiveKitRpc(withSelectedDaemon(<SessionsDrawerScreen />), backend);
  createSessionOnBranch(OWNED_BRANCH);

  // Then — the start leaves the form for its Progress tab, which offers every choice.
  appLocationPage.expectPath("/sessions/start/start-task-1");
  sessionsDrawerPage.createSessionPane().should("not.exist");
  sessionStartPage.switchToBranchOwner().should("be.visible");
  sessionStartPage.retryOnExistingBranch().should("be.visible");
  sessionStartPage.renameBranchInput().should("be.visible");
});

it("names the owning session in the Progress tab", () => {
  // Given
  const backend = aBackendRefusing(1);

  // When
  mountWithRecordingLiveKitRpc(withSelectedDaemon(<SessionsDrawerScreen />), backend);
  createSessionOnBranch(OWNED_BRANCH);

  // Then — the operator can tell what they would be switching to.
  sessionStartPage.switchToBranchOwner().should("be.visible");
  cy.get("[data-testid='session-start-view']").should("contain.text", OWNER_SESSION_ID);
});

it("attaches to the owning session when Switch is chosen, without creating a session", () => {
  // Given
  const backend = aBackendRefusing(1);

  // When
  mountWithRecordingLiveKitRpc(withSelectedDaemon(<SessionsDrawerScreen />), backend);
  createSessionOnBranch(OWNED_BRANCH);
  sessionStartPage.switchToBranchOwner().click();

  // Then — the owning session is attached and no second creation was attempted.
  cy.wrap(backend).should((b) => {
    const connects = b.callsTo(SessionService.method.connectSession);
    expect(connects.map((c) => c.sessionId)).to.include(OWNER_SESSION_ID);
    expect(b.startRequests).to.have.length(1);
  });
});

it("starts a second agent on the owned branch when Add another agent is chosen", () => {
  // Given
  const backend = aBackendRefusing(1);

  // When
  mountWithRecordingLiveKitRpc(withSelectedDaemon(<SessionsDrawerScreen />), backend);
  createSessionOnBranch(OWNED_BRANCH);
  sessionStartPage.retryOnExistingBranch().click();

  // Then — the re-submission joins the existing branch, which reuses the owner's worktree.
  cy.wrap(backend).should((b) => {
    expect(b.startRequests).to.have.length(2);
    expect(b.startRequests[1].branchWorktreeIntent).to.equal("work_on_selected_branch");
    expect(b.startRequests[1].selectedBranchToWorkOn).to.equal(OWNED_BRANCH);
    expect(b.startRequests[1].newBranchName).to.equal("");
  });
  // The retry succeeds, so its session opens.
  appLocationPage.expectPath(`/sessions/${CREATED_SESSION_ID}`);
});

it("pre-fills the rename field with the branch name the daemon suggests", () => {
  // Given
  const backend = aBackendRefusing(1);

  // When
  mountWithRecordingLiveKitRpc(withSelectedDaemon(<SessionsDrawerScreen />), backend);
  createSessionOnBranch(OWNED_BRANCH);

  // Then — the suffix the legacy path would have used is offered explicitly, not applied silently.
  sessionStartPage.renameBranchInput().should("have.value", SUGGESTED_BRANCH);
});

it("creates the session under the typed branch name when the rename is submitted", () => {
  // Given
  const backend = aBackendRefusing(1);

  // When
  mountWithRecordingLiveKitRpc(withSelectedDaemon(<SessionsDrawerScreen />), backend);
  createSessionOnBranch(OWNED_BRANCH);
  sessionStartPage.renameBranchInput().clear().type(FREE_BRANCH);
  cy.get("[data-testid='session-start-conflict-rename']").click();

  // Then
  cy.wrap(backend).should((b) => {
    expect(b.startRequests).to.have.length(2);
    expect(b.startRequests[1].branchWorktreeIntent).to.equal("new_branch_from_base");
    expect(b.startRequests[1].newBranchName).to.equal(FREE_BRANCH);
  });
  // The retry succeeds, so its session opens.
  appLocationPage.expectPath(`/sessions/${CREATED_SESSION_ID}`);
});

it("offers the choices again when the typed branch name is also owned", () => {
  // Given — every creation is refused, so the renamed branch collides too.
  const backend = aBackendRefusing(2);

  // When
  mountWithRecordingLiveKitRpc(withSelectedDaemon(<SessionsDrawerScreen />), backend);
  createSessionOnBranch(OWNED_BRANCH);
  sessionStartPage.renameBranchInput().clear().type(FREE_BRANCH);
  cy.get("[data-testid='session-start-conflict-rename']").click();

  // Then — the retry's tab offers the choices again and now suggests a suffix of the typed name.
  appLocationPage.expectPath("/sessions/start/start-task-2");
  sessionStartPage.renameBranchInput().should("have.value", `${FREE_BRANCH}-1`);
});

it("starts nothing more until a choice is taken in the Progress tab", () => {
  // Given
  const backend = aBackendRefusing(1);

  // When
  mountWithRecordingLiveKitRpc(withSelectedDaemon(<SessionsDrawerScreen />), backend);
  createSessionOnBranch(OWNED_BRANCH);

  // Then — the choices are on offer and no second start was sent on its own.
  sessionStartPage.switchToBranchOwner().should("be.visible");
  cy.wrap(backend).should((b) => {
    expect(b.startRequests).to.have.length(1);
  });
});
