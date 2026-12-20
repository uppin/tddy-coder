/**
 * Acceptance: a starting session shows in the session list at once (`#start-tab` 4/8). The list's
 * `WatchSessions` feed carries the host's starts beside its sessions; the drawer shows each in its
 * project's group — a spinner and its newest progress line while it runs, its error and a × once it
 * failed, which dismisses it on the host that ran it — until its session is listed.
 *
 * The feed is an in-memory `WatchSessions` the spec pushes events into; the hosts are in-memory
 * `SessionService` backends, one per daemon where a test needs two.
 *
 * PRD: docs/ft/web/1-WIP/PRD-2026-12-20-start-rows.md
 */

import React from "react";
import { create, type MessageInitShape } from "@bufbuild/protobuf";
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
import { SessionsDrawerScreen } from "../../src/SessionsDrawerScreen";
import { withSelectedDaemon } from "../support/rpc/withSelectedDaemon";
import { aSessionServiceBackend, type SessionServiceBackend } from "../support/rpc/daemonSessionHostBackend";
import { mountWithPerDaemonLiveKitRpc } from "../support/rpc/perDaemonLiveKitRpc";
import { sessionsDrawerPage } from "../support/pages/sessionsDrawerPage";
import { sessionStartRowsPage } from "../support/pages/sessionStartRowsPage";

// ---------------------------------------------------------------------------
// Fixtures

const HOST_A: DaemonHost = { instanceId: "host-a", label: "Host A" };
const HOST_B: DaemonHost = { instanceId: "host-b", label: "Host B" };
const PROJECT = "widgets";

type StartInit = Omit<MessageInitShape<typeof SessionStartEntrySchema>, "$typeName">;
type SessionInit = Omit<MessageInitShape<typeof SessionEntrySchema>, "$typeName">;

/** A start of a claude session in `widgets`, running on host A, cloning. */
function aStart(overrides: StartInit = {}) {
  return create(SessionStartEntrySchema, {
    taskId: "task-1",
    daemonInstanceId: HOST_A.instanceId,
    projectId: PROJECT,
    sessionType: "claude-cli",
    agent: "claude",
    displayName: "Fix the flaky test",
    state: SessionStartState.SESSION_START_RUNNING,
    latestLine: "Cloning repository…",
    startedUnixMs: BigInt(Date.parse("2026-12-20T09:00:00Z")),
    ...overrides,
  });
}

/** The session a start created. */
function itsSession(overrides: SessionInit = {}) {
  return create(SessionEntrySchema, {
    sessionId: "s-9",
    createdAt: "2026-12-20T09:01:00Z",
    status: "active",
    repoPath: "/home/dev/widgets-fix",
    pid: 52001,
    isActive: true,
    projectId: PROJECT,
    daemonInstanceId: HOST_A.instanceId,
    pendingElicitation: false,
    ...overrides,
  });
}

const aSnapshotOf = (starts: ReturnType<typeof aStart>[]): SessionListEvent =>
  create(SessionListEventSchema, { event: { case: "snapshot", value: { sessions: [], starts } } });
const anUpsertOf = (start: ReturnType<typeof aStart>): SessionListEvent =>
  create(SessionListEventSchema, { event: { case: "startUpsert", value: start } });
const aSessionUpsertOf = (session: ReturnType<typeof itsSession>): SessionListEvent =>
  create(SessionListEventSchema, { event: { case: "upsert", value: session } });
const aStartRemovalOf = (taskId: string, daemonInstanceId: string): SessionListEvent =>
  create(SessionListEventSchema, { event: { case: "startRemoved", value: { taskId, daemonInstanceId } } });

// ---------------------------------------------------------------------------
// World: hosts whose session list is a feed the spec pushes into

/** One host: its `WatchSessions` feed, and what it answers to `DismissSessionStart`. */
function aHost(host: DaemonHost) {
  const queued: SessionListEvent[] = [];
  let wake: (() => void) | null = null;
  const state = {
    snapshot: aSnapshotOf([]),
    watchRequests: [] as WatchSessionsRequest[],
    dismissRequests: [] as DismissSessionStartRequest[],
    refuseDismissWith: null as string | null,
  };
  const watchSessions = async function* (request: WatchSessionsRequest, context: { signal: AbortSignal }) {
    state.watchRequests.push(request);
    yield state.snapshot;
    while (!context.signal.aborted) {
      const next = queued.shift();
      if (next) {
        yield next;
        continue;
      }
      await new Promise<void>((resolve) => {
        wake = resolve;
        context.signal.addEventListener("abort", () => resolve(), { once: true });
      });
    }
  };
  const dismissSessionStart = async (request: DismissSessionStartRequest) => {
    state.dismissRequests.push(request);
    if (state.refuseDismissWith) throw new ConnectError(state.refuseDismissWith, Code.FailedPrecondition);
    return {};
  };
  const backend: SessionServiceBackend = aSessionServiceBackend({
    projectsOverride: [{ projectId: PROJECT, name: "Widgets", daemonInstanceId: host.instanceId }],
  }).implement(SessionService, { watchSessions, dismissSessionStart });
  // `aSessionServiceBackend` registered `SessionService` once already, and the unary-backed-stream
  // detection reads that first registration — so the feed is also registered where it looks first.
  (backend as unknown as { onUnary(method: unknown, handler: unknown): void }).onUnary(
    SessionService.method.watchSessions,
    watchSessions,
  );

  const driver = {
    backend,
    state,
    /** What the feed's first snapshot lists. */
    startsWith(starts: ReturnType<typeof aStart>[]) {
      state.snapshot = aSnapshotOf(starts);
      return driver;
    },
    /** The host's next feed event. Enqueued on Cypress's command queue, after what came before. */
    says(event: SessionListEvent) {
      cy.wrap(null).then(() => {
        queued.push(event);
        wake?.();
      });
      return driver;
    },
    /** The host's answer to the next dismiss: refused, with this reason. */
    refusesDismissWith(reason: string) {
      state.refuseDismissWith = reason;
      return driver;
    },
  };
  return driver;
}

/** The drawer over host A (selected) and host B, each answering with its own backend. */
function aDrawerOver(hostA: ReturnType<typeof aHost>, hostB: ReturnType<typeof aHost> = aHost(HOST_B)) {
  mountWithPerDaemonLiveKitRpc(
    withSelectedDaemon(<SessionsDrawerScreen />, [HOST_A, HOST_B]),
    {
      [daemonRpcIdentity(HOST_A.instanceId)]: hostA.backend,
      [daemonRpcIdentity(HOST_B.instanceId)]: hostB.backend,
    },
    { httpBackend: hostA.backend },
  );
  return { hostA, hostB };
}

beforeEach(() => {
  cy.viewport(1280, 800);
  cy.clearLocalStorage();
  cy.clearAllSessionStorage();
  window.localStorage.setItem("tddy_session_token", "fake-token");
});

// ---------------------------------------------------------------------------

describe("SessionsDrawerScreen — a starting session's row", () => {
  it("asks the daemon for starts when it opens the session list watch", () => {
    // Given
    const hostA = aHost(HOST_A);

    // When
    aDrawerOver(hostA);

    // Then
    cy.wrap(hostA.state)
      .its("watchRequests")
      .should("have.length.at.least", 1)
      .then((requests) => {
        expect((requests as WatchSessionsRequest[]).map((r) => [r.includePeers, r.includeStarts])[0]).to.deep.equal([
          true,
          true,
        ]);
      });
  });

  it("shows a running start in its project group with a spinner and its latest line", () => {
    // Given a host whose feed lists a running start
    const hostA = aHost(HOST_A).startsWith([aStart()]);

    // When
    aDrawerOver(hostA);

    // Then
    sessionStartRowsPage.projectGroup(PROJECT).within(() => {
      sessionStartRowsPage.row("task-1").should("contain.text", "Fix the flaky test");
    });
    sessionStartRowsPage.spinner("task-1").should("be.visible");
    sessionStartRowsPage.latestLine("task-1").should("have.text", "Cloning repository…");
  });

  it("updates the start's latest line as the daemon sends upserts", () => {
    // Given
    const hostA = aHost(HOST_A).startsWith([aStart()]);
    aDrawerOver(hostA);
    sessionStartRowsPage.latestLine("task-1").should("have.text", "Cloning repository…");

    // When
    hostA.says(anUpsertOf(aStart({ latestLine: "Receiving objects: 45%" })));

    // Then
    sessionStartRowsPage.latestLine("task-1").should("have.text", "Receiving objects: 45%");
  });

  it("replaces the start row with the session row once the session is listed", () => {
    // Given a start that has just succeeded with session s-9
    const hostA = aHost(HOST_A).startsWith([
      aStart({ state: SessionStartState.SESSION_START_SUCCEEDED, sessionId: "s-9", latestLine: "Session started" }),
    ]);
    aDrawerOver(hostA);
    sessionStartRowsPage.row("task-1").should("exist");

    // When its session is listed
    hostA.says(aSessionUpsertOf(itsSession()));

    // Then
    sessionsDrawerPage.drawerItem("s-9").should("exist");
    sessionStartRowsPage.expectNoRow("task-1");
  });

  it("shows a failed start's error and a dismiss control", () => {
    // Given
    const hostA = aHost(HOST_A).startsWith([
      aStart({
        state: SessionStartState.SESSION_START_FAILED,
        error: "repository not found",
        latestLine: "Start failed: repository not found",
      }),
    ]);

    // When
    aDrawerOver(hostA);

    // Then
    sessionStartRowsPage.error("task-1").should("contain.text", "repository not found");
    sessionStartRowsPage.dismiss("task-1").should("be.visible");
  });

  it("shows a cancelled start as cancelled, without an error, and offers the same dismiss", () => {
    // Given
    const hostA = aHost(HOST_A).startsWith([
      aStart({ state: SessionStartState.SESSION_START_CANCELLED, latestLine: "Start cancelled" }),
    ]);

    // When
    aDrawerOver(hostA);

    // Then
    sessionStartRowsPage.row("task-1").should("have.attr", "data-state", "cancelled").and("contain.text", "Cancelled");
    sessionStartRowsPage.expectNoError("task-1");
    sessionStartRowsPage.dismiss("task-1").should("be.visible");
  });

  it("dismisses a failed start on the host that ran it and removes the row", () => {
    // Given host A's list carries a start host B ran, which failed
    const hostB = aHost(HOST_B);
    const hostA = aHost(HOST_A).startsWith([
      aStart({
        daemonInstanceId: HOST_B.instanceId,
        state: SessionStartState.SESSION_START_FAILED,
        error: "repository not found",
      }),
    ]);
    aDrawerOver(hostA, hostB);

    // When the user dismisses it
    sessionStartRowsPage.dismiss("task-1").click();

    // Then host B was asked, host A was not, and the row is gone
    cy.wrap(hostB.state)
      .its("dismissRequests")
      .should("have.length", 1)
      .then((requests) => {
        expect((requests as DismissSessionStartRequest[])[0].taskId).to.equal("task-1");
      });
    cy.wrap(hostA.state).its("dismissRequests").should("have.length", 0);
    sessionStartRowsPage.expectNoRow("task-1");
  });

  it("shows the daemon's reason on the row when a dismiss is refused", () => {
    // Given a cancelled start whose host refuses the dismiss
    const hostA = aHost(HOST_A)
      .startsWith([aStart({ state: SessionStartState.SESSION_START_CANCELLED })])
      .refusesDismissWith("the start is still running; cancel it first");
    aDrawerOver(hostA);

    // When
    sessionStartRowsPage.dismiss("task-1").click();

    // Then the row stays and says why
    sessionStartRowsPage.error("task-1").should("contain.text", "cancel it first");
    sessionStartRowsPage.row("task-1").should("exist");
  });

  it("removes the start row when the daemon says the start was removed", () => {
    // Given
    const hostA = aHost(HOST_A).startsWith([aStart({ state: SessionStartState.SESSION_START_FAILED })]);
    aDrawerOver(hostA);
    sessionStartRowsPage.row("task-1").should("exist");

    // When another viewer dismissed it
    hostA.says(aStartRemovalOf("task-1", HOST_A.instanceId));

    // Then
    sessionStartRowsPage.expectNoRow("task-1");
  });
});
