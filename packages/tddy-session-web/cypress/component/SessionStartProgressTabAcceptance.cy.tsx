/**
 * Acceptance: opening a starting session shows its Progress tab (`#start-tab` 5/8). A start's row
 * opens `/sessions/start/:taskId?host=`: Progress active, Agent disabled until the session is ready,
 * the steps and every log line the start's task logs, Cancel, the passphrase prompt while it waits to
 * unlock the SSH key, and a failed start's error with Dismiss. Once the start succeeds the view hands
 * over to the session. Every read and action goes to the host that runs the start.
 *
 * Two hosts, each an in-memory backend: `SessionService` (its list feed, `DismissSessionStart`) and
 * `TaskService` (the start's tagged line log, `GetTask`, `CancelTask`). The spec appends log lines
 * and ends the task as the start would.
 *
 * PRD: docs/ft/web/1-WIP/PRD-2026-12-20-start-progress-tab.md
 */

import React from "react";
import { create } from "@bufbuild/protobuf";
import { Code, ConnectError } from "@connectrpc/connect";
import { daemonRpcIdentity, type DaemonHost } from "tddy-client-web";
import {
  SessionEntrySchema,
  SessionListEventSchema,
  SessionService,
  SessionStartEntrySchema,
  SessionStartState,
  type DismissSessionStartRequest,
  type SessionListEvent,
  type WatchSessionsRequest,
} from "tddy-client-web/gen/session_pb";
import {
  CancelTaskResponseSchema,
  GetTaskResponseSchema,
  LogStreamProto,
  ReadTaskOutputResponseSchema,
  TaskInfoSchema,
  TaskLogLineSchema,
  TaskOutputEventSchema,
  TaskService,
  TaskStatusProto,
  type TaskLogLine,
} from "tddy-client-web/gen/tasks_pb";
import { StartPassphraseProvider, type StartPassphrasePromptProps } from "tddy-session-create-web";
import { SessionsDrawerScreen } from "../../src/SessionsDrawerScreen";
import { withSelectedDaemon } from "../support/rpc/withSelectedDaemon";
import { aSessionServiceBackend, type SessionServiceBackend } from "../support/rpc/daemonSessionHostBackend";
import { mountWithPerDaemonLiveKitRpc } from "../support/rpc/perDaemonLiveKitRpc";
import { appLocationPage } from "../support/pages/appLocationPage";
import { sessionsDrawerPage } from "../support/pages/sessionsDrawerPage";
import { sessionStartPage } from "../support/pages/sessionStartPage";
import { sessionStartRowsPage } from "../support/pages/sessionStartRowsPage";

// ---------------------------------------------------------------------------
// Fixtures

const HOST_A: DaemonHost = { instanceId: "host-a", label: "Host A" };
const HOST_B: DaemonHost = { instanceId: "host-b", label: "Host B" };
const PROJECT = "widgets";
const TASK = "task-1";

/** The start as host A's list shows it. */
function aListedStart(host: DaemonHost) {
  return create(SessionStartEntrySchema, {
    taskId: TASK,
    daemonInstanceId: host.instanceId,
    projectId: PROJECT,
    sessionType: "claude-cli",
    agent: "claude",
    displayName: "Fix the flaky test",
    state: SessionStartState.SESSION_START_RUNNING,
    latestLine: "Cloning repository…",
  });
}

const tag = (kind: string, attributes: Record<string, string>) => ({ kind, attributes });
const STEP_BEGIN = (step: string, detail?: string) =>
  tag("start.step", detail ? { step, boundary: "begin", detail } : { step, boundary: "begin" });
const STEP_END = (step: string) => tag("start.step", { step, boundary: "end" });

// ---------------------------------------------------------------------------
// World: hosts whose start is a task log the spec writes

/** One host: its list feed, and the start task it may hold. */
function aHost(host: DaemonHost) {
  const lines: TaskLogLine[] = [];
  const waiters: Array<() => void> = [];
  const wake = () => waiters.splice(0).forEach((w) => w());
  const state = {
    holdsTheStart: false,
    status: TaskStatusProto.TASK_STATUS_RUNNING,
    errorMessage: "",
    resultJson: "",
    listedStarts: [] as ReturnType<typeof aListedStart>[],
    listedSessions: [] as ReturnType<typeof create<typeof SessionEntrySchema>>[],
    taskReads: 0,
    cancelRequests: [] as string[],
    dismissRequests: [] as DismissSessionStartRequest[],
  };
  const ended = () =>
    state.status !== TaskStatusProto.TASK_STATUS_RUNNING && state.status !== TaskStatusProto.TASK_STATUS_PENDING;
  const notHeld = () => new ConnectError(`no task ${TASK} on ${host.instanceId}`, Code.NotFound);
  const taskInfo = () =>
    create(TaskInfoSchema, {
      taskId: TASK,
      kind: "start_session",
      status: state.status,
      errorMessage: state.errorMessage,
      resultJson: state.resultJson,
      logNextOffset: BigInt(lines.length),
      kept: true,
    });

  const watchSessions = async function* (_request: WatchSessionsRequest, context: { signal: AbortSignal }) {
    yield create(SessionListEventSchema, {
      event: { case: "snapshot", value: { sessions: state.listedSessions, starts: state.listedStarts } },
    });
    await new Promise<void>((resolve) => context.signal.addEventListener("abort", () => resolve(), { once: true }));
  };
  const backend: SessionServiceBackend = aSessionServiceBackend({
    projectsOverride: [{ projectId: PROJECT, name: "Widgets", daemonInstanceId: host.instanceId }],
  })
    .implement(SessionService, {
      watchSessions,
      dismissSessionStart: async (request: DismissSessionStartRequest) => {
        state.dismissRequests.push(request);
        return {};
      },
    })
    .implement(TaskService, {
      getTask: async () => {
        state.taskReads += 1;
        if (!state.holdsTheStart) throw notHeld();
        return create(GetTaskResponseSchema, { task: taskInfo() });
      },
      readTaskOutput: async (request) => {
        state.taskReads += 1;
        if (!state.holdsTheStart) throw notHeld();
        const window =
          request.fromOffset !== undefined
            ? lines.filter((l) => l.offset >= request.fromOffset!)
            : lines.slice(Math.max(lines.length - request.tail, 0));
        return create(ReadTaskOutputResponseSchema, {
          task: taskInfo(),
          lines: window,
          firstOffset: 0n,
          nextOffset: BigInt(lines.length),
          truncatedBefore: false,
        });
      },
      watchTask: async function* (request) {
        state.taskReads += 1;
        if (!state.holdsTheStart) throw notHeld();
        let sent = Number(request.fromOffset ?? 0n);
        for (;;) {
          while (sent < lines.length) {
            yield create(TaskOutputEventSchema, { channelId: request.channelId, logLine: lines[sent] });
            sent += 1;
          }
          if (ended()) {
            yield create(TaskOutputEventSchema, { channelId: request.channelId, status: state.status });
            return;
          }
          await new Promise<void>((resolve) => waiters.push(resolve));
        }
      },
      cancelTask: async (request) => {
        state.cancelRequests.push(request.taskId);
        return create(CancelTaskResponseSchema, { ok: true, message: "" });
      },
    });
  (backend as unknown as { onUnary(method: unknown, handler: unknown): void }).onUnary(
    SessionService.method.watchSessions,
    watchSessions,
  );

  const write = (text: string, lineTag?: ReturnType<typeof tag>, stream = LogStreamProto.LOG_STREAM_STDOUT) => {
    lines.push(
      create(TaskLogLineSchema, {
        offset: BigInt(lines.length),
        unixMs: 1_797_000_000_000n + BigInt(lines.length),
        stream,
        text,
        tag: lineTag,
      }),
    );
    wake();
  };

  const driver = {
    backend,
    state,
    /** The host runs the start; `logged` is what its log already says. */
    runsTheStart(logged: Array<[string, ReturnType<typeof tag>?]> = []) {
      state.holdsTheStart = true;
      for (const [text, lineTag] of logged) write(text, lineTag);
      return driver;
    },
    /** The host's list carries the start. */
    lists(start: ReturnType<typeof aListedStart>) {
      state.listedStarts = [start];
      return driver;
    },
    /** The start logs a line, on Cypress's command queue. */
    logs(text: string, lineTag?: ReturnType<typeof tag>, stream?: LogStreamProto) {
      cy.wrap(null).then(() => write(text, lineTag, stream));
      return driver;
    },
    /** The start ends, as its task does: the end line, then the task's state. */
    ends(how: { state: "succeeded"; sessionId: string } | { state: "failed"; error: string } | { state: "cancelled" }) {
      cy.wrap(null).then(() => {
        if (how.state === "succeeded") {
          state.resultJson = JSON.stringify({ session_id: how.sessionId });
          state.listedSessions = [
            create(SessionEntrySchema, {
              sessionId: how.sessionId,
              createdAt: "2026-12-20T09:01:00Z",
              status: "active",
              isActive: true,
              projectId: PROJECT,
              daemonInstanceId: host.instanceId,
            }),
          ];
          write(`Session ${how.sessionId} ready`, tag("start.end", { state: "succeeded", session_id: how.sessionId }));
          state.status = TaskStatusProto.TASK_STATUS_COMPLETED;
        } else if (how.state === "failed") {
          state.errorMessage = how.error;
          write(`Start failed: ${how.error}`, tag("start.end", { state: "failed", error: how.error }));
          state.status = TaskStatusProto.TASK_STATUS_FAILED;
        } else {
          write("Start cancelled", tag("start.end", { state: "cancelled" }));
          state.status = TaskStatusProto.TASK_STATUS_CANCELLED;
        }
        wake();
      });
      return driver;
    },
  };
  return driver;
}

/** What the host application's passphrase prompt is, here: a double showing what it was given. */
function APassphrasePromptDouble({ instanceId, active }: StartPassphrasePromptProps) {
  return (
    <div data-testid="start-passphrase-prompt-double" data-instance={instanceId} data-active={String(active)}>
      Enter the passphrase for {instanceId}
    </div>
  );
}

/** The drawer over host A (selected) and host B. */
function aDrawerOver(hostA: ReturnType<typeof aHost>, hostB: ReturnType<typeof aHost>) {
  mountWithPerDaemonLiveKitRpc(
    withSelectedDaemon(
      <StartPassphraseProvider prompt={APassphrasePromptDouble}>
        <SessionsDrawerScreen />
      </StartPassphraseProvider>,
      [HOST_A, HOST_B],
    ),
    {
      [daemonRpcIdentity(HOST_A.instanceId)]: hostA.backend,
      [daemonRpcIdentity(HOST_B.instanceId)]: hostB.backend,
    },
    { httpBackend: hostA.backend },
  );
}

/** The drawer opened straight on the start's view, the start running on `host`. */
function aStartViewOn(host: DaemonHost, hostA: ReturnType<typeof aHost>, hostB: ReturnType<typeof aHost>) {
  appLocationPage.startAt(`/sessions/start/${TASK}?host=${host.instanceId}`);
  aDrawerOver(hostA, hostB);
}

beforeEach(() => {
  cy.viewport(1280, 800);
  cy.clearLocalStorage();
  cy.clearAllSessionStorage();
  window.localStorage.setItem("tddy_session_token", "fake-token");
  appLocationPage.reset();
});

// ---------------------------------------------------------------------------

describe("SessionsDrawerScreen — a starting session's Progress tab", () => {
  it("opens a start's view with the Progress tab active and the Agent tab disabled when its row is clicked", () => {
    // Given host A runs a start its list carries
    const hostA = aHost(HOST_A).runsTheStart([["Cloning repository…", STEP_BEGIN("clone")]]).lists(aListedStart(HOST_A));
    aDrawerOver(hostA, aHost(HOST_B));

    // When
    sessionStartRowsPage.row(TASK).click();

    // Then
    appLocationPage.expectPath(`/sessions/start/${TASK}`);
    appLocationPage.expectParam("host", HOST_A.instanceId);
    sessionStartPage.progressTab().should("have.attr", "aria-selected", "true");
    sessionStartPage
      .agentTab()
      .should("be.disabled")
      .and("have.attr", "title", "Appears when the session is ready");
  });

  it("shows each step as the start's log reports it, with the clone's percentage", () => {
    // Given
    const hostA = aHost(HOST_A).runsTheStart([["Cloning repository…", STEP_BEGIN("clone")]]);
    aStartViewOn(HOST_A, hostA, aHost(HOST_B));
    sessionStartPage.step("clone").should("be.visible");

    // When the clone reports progress, then finishes, and the worktree step begins
    hostA.logs("Receiving objects 42%", tag("start.clone", { stage: "Receiving objects", percent: "42" }));
    sessionStartPage.cloneProgress().should("contain.text", "42%");
    hostA.logs("Cloning repository — done", STEP_END("clone"));
    hostA.logs("Creating the worktree…", STEP_BEGIN("worktree"));

    // Then
    sessionStartPage.step("worktree").should("be.visible");
    sessionStartPage.cloneProgress().should("not.exist");
  });

  it("shows every log line of the start as it arrives, including each remote call", () => {
    // Given
    const hostA = aHost(HOST_A).runsTheStart([["Cloning repository…", STEP_BEGIN("clone")]]);
    aStartViewOn(HOST_A, hostA, aHost(HOST_B));
    sessionStartPage.line(0).should("contain.text", "Cloning repository…");

    // When
    hostA.logs("▶ mantas-ws: git fetch origin", tag("start.call", { call_id: "c-1", host: "mantas-ws", phase: "started" }));
    hostA.logs(
      "  remote: Counting objects: 100% (12/12)",
      tag("start.call", { call_id: "c-1", phase: "output" }),
      LogStreamProto.LOG_STREAM_STDERR,
    );
    hostA.logs(
      "✓ mantas-ws: git fetch origin (6.8 s)",
      tag("start.call", { call_id: "c-1", host: "mantas-ws", phase: "ended", outcome: "exited", exit_code: "0" }),
    );

    // Then
    sessionStartPage.line(1).should("contain.text", "▶ mantas-ws: git fetch origin");
    sessionStartPage.line(2).should("contain.text", "remote: Counting objects");
    sessionStartPage.line(3).should("contain.text", "✓ mantas-ws: git fetch origin (6.8 s)");
  });

  it("cancels the start on the host that runs it and then shows it cancelled", () => {
    // Given
    const hostA = aHost(HOST_A).runsTheStart([["Cloning repository…", STEP_BEGIN("clone")]]);
    aStartViewOn(HOST_A, hostA, aHost(HOST_B));

    // When
    sessionStartPage.cancel().click();
    cy.wrap(hostA.state).its("cancelRequests").should("deep.equal", [TASK]);
    hostA.ends({ state: "cancelled" });

    // Then
    sessionStartPage.view().should("have.attr", "data-state", "cancelled");
    sessionStartPage.cancel().should("not.exist");
    sessionStartPage.dismiss().should("be.visible");
  });

  it("keeps a failed start open with its error and dismisses it back to the list", () => {
    // Given a start whose clone fails
    const hostA = aHost(HOST_A).runsTheStart([["Cloning repository…", STEP_BEGIN("clone")]]);
    aStartViewOn(HOST_A, hostA, aHost(HOST_B));
    hostA.ends({ state: "failed", error: "repository not found" });
    sessionStartPage.error().should("contain.text", "repository not found");
    sessionStartPage.step("clone").should("have.attr", "data-state", "failed");

    // When
    sessionStartPage.dismiss().click();

    // Then
    cy.wrap(hostA.state)
      .its("dismissRequests")
      .should("have.length", 1)
      .then((requests) => expect((requests as DismissSessionStartRequest[])[0].taskId).to.equal(TASK));
    appLocationPage.expectPath("/sessions");
    sessionStartPage.expectNoView();
  });

  it("switches to the session on its Agent tab once the start succeeds", () => {
    // Given
    const hostA = aHost(HOST_A).runsTheStart([["Starting the agent…", STEP_BEGIN("agent")]]);
    aStartViewOn(HOST_A, hostA, aHost(HOST_B));
    sessionStartPage.view().should("exist");

    // When
    hostA.ends({ state: "succeeded", sessionId: "s-9" });

    // Then the start's route is replaced by the session's, and the session is selected
    appLocationPage.expectPath("/sessions/s-9");
    sessionsDrawerPage.expectSessionSelected("s-9");
    sessionStartPage.expectNoView();
  });

  it("reads, cancels and dismisses a start held by another host on that host", () => {
    // Given host B runs the start; host A is the selected host
    const hostA = aHost(HOST_A);
    const hostB = aHost(HOST_B).runsTheStart([["Cloning repository…", STEP_BEGIN("clone")]]);
    aStartViewOn(HOST_B, hostA, hostB);
    sessionStartPage.line(0).should("contain.text", "Cloning repository…");

    // When it is cancelled, ends cancelled, and is dismissed
    sessionStartPage.cancel().click();
    cy.wrap(hostB.state).its("cancelRequests").should("deep.equal", [TASK]);
    hostB.ends({ state: "cancelled" });
    sessionStartPage.dismiss().click();

    // Then everything went to host B, and nothing about the start to host A
    cy.wrap(hostB.state).its("dismissRequests").should("have.length", 1);
    cy.wrap(hostA.state).then((a) => {
      expect({ reads: a.taskReads, cancels: a.cancelRequests, dismisses: a.dismissRequests.length }).to.deep.equal({
        reads: 0,
        cancels: [],
        dismisses: 0,
      });
    });
  });

  it("shows the passphrase prompt while the start waits to unlock the SSH key", () => {
    // Given host B's start is waiting on its SSH key
    const hostB = aHost(HOST_B).runsTheStart([
      ["Unlocking the SSH key… (waiting for the passphrase)", STEP_BEGIN("key_unlock", "waiting for the passphrase")],
    ]);

    // When
    aStartViewOn(HOST_B, aHost(HOST_A), hostB);

    // Then the prompt is the host's, and active
    sessionStartPage
      .passphrasePrompt()
      .should("have.attr", "data-instance", HOST_B.instanceId)
      .and("have.attr", "data-active", "true");
    sessionStartPage.step("key_unlock").should("contain.text", "waiting for the passphrase");
  });

  it("says the start is no longer known when its host does not hold it", () => {
    // Given host B holds no such start
    // When
    aStartViewOn(HOST_B, aHost(HOST_A), aHost(HOST_B));

    // Then
    sessionStartPage.unknown().should("be.visible");
    sessionStartPage.cancel().should("not.exist");
  });
});
