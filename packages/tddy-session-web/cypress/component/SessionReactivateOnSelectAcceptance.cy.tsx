/**
 * Acceptance: selecting a session that is not running but should be brings it back without a
 * second click (`#live-truth` 5/5). A was-live session streams one resume, a disconnected one one
 * re-attach-only call ("Reconnecting…", the reason and Retry on failure), a stopped one nothing; the
 * Resume toast shows the progress, and selecting another session cancels it. The project main
 * entry switches to main first, then streams its ensure.
 *
 * The daemon is in memory and keeps listing each session as it was, so a toast that changes can
 * only have changed from the reactivation itself.
 *
 * PRD: docs/ft/web/1-WIP/PRD-2026-12-07-click-to-reactivate.md
 */

import React from "react";
import { create } from "@bufbuild/protobuf";
import { Code, ConnectError } from "@connectrpc/connect";
import {
  EnsureProjectHomeSessionEventSchema,
  ResumeMode,
  ResumeSessionEventSchema,
  SessionLiveness,
  StartPhase_Boundary,
  StartPhase_Step,
  StartPhaseSchema,
  type EnsureProjectHomeSessionEvent,
  type ResumeSessionEvent,
} from "tddy-client-web/gen/session_pb";
import type { ProjectEntry } from "tddy-client-web/gen/project_pb";
import { SessionsDrawerScreen } from "../../src/SessionsDrawerScreen";
import { DEFAULT_TEST_DAEMON, withSelectedDaemon } from "../support/rpc/withSelectedDaemon";
import { mountWithRpc } from "../support/rpc/inMemory";
import { aSessionServiceBackend, type SessionServiceBackend } from "../support/rpc/daemonSessionHostBackend";
import { sessionsDrawerPage } from "../support/pages/sessionsDrawerPage";
import { dormantAgentTabPage } from "../support/pages/dormantAgentTabPage";
import { byTestId, sessionsDrawerProjectHome } from "../support/testIds";

const PROJECT = "qape-hq";

/** A session of the project the listing reports as `liveness` — never active, since none is live. */
function aListedSession(sessionId: string, liveness: SessionLiveness) {
  return {
    sessionId,
    createdAt: "2026-12-07T15:00:00Z",
    status: "active",
    repoPath: `/home/coder/.tddy/repos/qape-hq/.worktrees/${sessionId}`,
    pid: 0,
    isActive: false,
    liveness,
    projectId: PROJECT,
    daemonInstanceId: "local",
    sessionType: "claude-cli",
    pendingElicitation: false,
  };
}

const WAS_LIVE = aListedSession("grafana-panorama-0000-0000-0000-000000000001", SessionLiveness.WAS_LIVE);
const DISCONNECTED = aListedSession("auto-pilot-0000-0000-0000-0000-000000000002", SessionLiveness.UNREACHABLE);
const STOPPED = aListedSession("chat-pictures-0000-0000-0000-000000000003", SessionLiveness.STOPPED);

function aPhase(step: StartPhase_Step, boundary: StartPhase_Boundary): ResumeSessionEvent {
  return create(ResumeSessionEventSchema, {
    event: { case: "phase", value: create(StartPhaseSchema, { step, boundary }) },
  });
}

/** A gate a streamed fixture waits on until the spec opens it. */
function aGate() {
  let open: () => void = () => {};
  const opened = new Promise<void>((resolve) => {
    open = resolve;
  });
  return { opened, open: () => open() };
}

/** A daemon listing the three sessions, whose streamed resume does what `streamed` says. */
function aDaemon(streamed?: (sessionId: string, mode: number) => AsyncIterable<ResumeSessionEvent>) {
  return aSessionServiceBackend({
    sessions: [WAS_LIVE, DISCONNECTED, STOPPED],
    streamResumeSession: streamed,
  });
}

/** Select `sessionId` in the drawer. A was-live or unreachable row sits with the active sessions
 *  (`#live-truth` 4/5), so its row is clicked where it stands. */
function selects(backend: SessionServiceBackend, sessionId: string) {
  mountWithRpc(withSelectedDaemon(<SessionsDrawerScreen />), backend);
  sessionsDrawerPage.drawerItem(sessionId).click();
}

/** Select the stopped `sessionId`, whose row sits under its project group's More fold. */
function selectsStopped(backend: SessionServiceBackend, sessionId: string) {
  mountWithRpc(withSelectedDaemon(<SessionsDrawerScreen />), backend);
  sessionsDrawerPage.selectEndedSession(sessionId);
}

const { toast, toastResume, toastError, toastProgressStep } = dormantAgentTabPage;

describe("Selecting a session that is not running (#live-truth 5/5)", () => {
  beforeEach(() => {
    cy.viewport(1280, 800);
    cy.clearLocalStorage();
    cy.clearAllSessionStorage();
    window.localStorage.setItem("tddy_session_token", "fake-token");
  });

  it("shows a was-live session's pane at once and streams one resume, with its progress in the toast", () => {
    // Given a resume that has re-attached and now places the session's files
    const gate = aGate();
    const backend = aDaemon(async function* (_sessionId, _mode) {
      yield aPhase(StartPhase_Step.REATTACH, StartPhase_Boundary.BEGIN);
      yield aPhase(StartPhase_Step.REATTACH, StartPhase_Boundary.END);
      yield aPhase(StartPhase_Step.SESSION_FILES, StartPhase_Boundary.BEGIN);
      await gate.opened;
    });

    // When the was-live session is selected
    selects(backend, WAS_LIVE.sessionId);

    // Then its pane is up, one resume streams, and the toast says so with its steps
    sessionsDrawerPage.expectSessionSelected(WAS_LIVE.sessionId);
    toast().should("contain.text", "Resuming");
    toast().within(() => {
      toastProgressStep("Re-attaching the tmux session").should("have.attr", "data-state", "done");
      toastProgressStep("Placing the session's files").should("have.attr", "data-state", "running");
    });
    cy.wrap(backend).should((b: SessionServiceBackend) => {
      expect(b.streamedResumes).to.deep.equal([{ sessionId: WAS_LIVE.sessionId, mode: ResumeMode.RESUME }]);
    });
    cy.then(() => gate.open());
  });

  it("re-attaches a disconnected session only, and says it is reconnecting", () => {
    // Given a re-attach that is still asking the target
    const gate = aGate();
    const backend = aDaemon(async function* () {
      yield aPhase(StartPhase_Step.REATTACH, StartPhase_Boundary.BEGIN);
      await gate.opened;
    });

    // When the disconnected session is selected
    selects(backend, DISCONNECTED.sessionId);

    // Then one re-attach-only call streams, and the toast reads Reconnecting
    toast().should("contain.text", "Reconnecting");
    cy.wrap(backend).should((b: SessionServiceBackend) => {
      expect(b.streamedResumes).to.deep.equal([
        { sessionId: DISCONNECTED.sessionId, mode: ResumeMode.REATTACH_ONLY },
      ]);
    });
    cy.then(() => gate.open());
  });

  it("names why a reconnect failed and offers Retry", () => {
    // Given a re-attach the daemon refuses
    const backend = aDaemon(async function* () {
      yield aPhase(StartPhase_Step.REATTACH, StartPhase_Boundary.BEGIN);
      throw new ConnectError(
        "the vault holding this session's Coder account is locked: unlock it and try again",
        Code.FailedPrecondition,
      );
    });

    // When the disconnected session is selected
    selects(backend, DISCONNECTED.sessionId);

    // Then the toast names the reason, and its action is Retry
    toastError().should("contain.text", "vault holding this session's Coder account is locked");
    toastResume().should("contain.text", "Retry");
  });

  it("starts nothing for a stopped session, and offers Resume", () => {
    // Given
    const backend = aDaemon();

    // When the stopped session is selected
    selectsStopped(backend, STOPPED.sessionId);

    // Then the toast offers Resume, and nothing was streamed
    toastResume().should("contain.text", "Resume");
    cy.wrap(backend).should((b: SessionServiceBackend) => {
      expect(b.streamedResumes).to.deep.equal([]);
    });
  });

  it("cancels a running reactivation when another session is selected", () => {
    // Given a resume of the was-live session that is held until its call is let go, and notes when
    // that happens — the in-memory transport cancels a stream only when its handler observes the
    // call's abort, as a daemon's handler would.
    let letGo = false;
    const backend = aDaemon(async function* (sessionId, _mode, context) {
      if (sessionId !== WAS_LIVE.sessionId) return;
      try {
        yield aPhase(StartPhase_Step.REATTACH, StartPhase_Boundary.BEGIN);
        await new Promise<void>((resolve) =>
          context.signal.addEventListener("abort", () => resolve(), { once: true }),
        );
      } finally {
        letGo = true;
      }
    });
    selects(backend, WAS_LIVE.sessionId);
    toast().should("contain.text", "Resuming");

    // When the stopped session is selected instead
    sessionsDrawerPage.selectEndedSession(STOPPED.sessionId);

    // Then the was-live session's stream was let go
    cy.wrap(null).should(() => {
      expect(letGo, "the reactivation's stream was cancelled").to.equal(true);
    });
  });
});

describe("Clicking the project main entry (#live-truth 5/5)", () => {
  const MAIN_SESSION_ID = "home-qape-0000-0000-0000-000000000009";
  const QAPE_WITH_MAIN: Partial<ProjectEntry> = {
    projectId: PROJECT,
    name: "qape-hq",
    mainBranchRef: "origin/main",
    homeSessionId: MAIN_SESSION_ID,
    daemonInstanceId: DEFAULT_TEST_DAEMON.instanceId,
  };

  beforeEach(() => {
    cy.viewport(1280, 800);
    cy.clearLocalStorage();
    cy.clearAllSessionStorage();
    window.localStorage.setItem("tddy_session_token", "fake-token");
  });

  it("shows main's pane before the ensure answers, with the ensure's progress in the toast", () => {
    // Given a stopped main whose streamed ensure is fast-forwarding its worktree
    const gate = aGate();
    const backend = aSessionServiceBackend({
      sessions: [
        {
          ...aListedSession(MAIN_SESSION_ID, SessionLiveness.WAS_LIVE),
          sessionRole: "project-home",
          managedCodebase: true,
        },
      ],
      projectsOverride: [QAPE_WITH_MAIN],
      streamEnsureProjectHomeSession: async function* (): AsyncGenerator<EnsureProjectHomeSessionEvent> {
        yield create(EnsureProjectHomeSessionEventSchema, {
          event: {
            case: "phase",
            value: create(StartPhaseSchema, {
              step: StartPhase_Step.WORKTREE,
              boundary: StartPhase_Boundary.BEGIN,
            }),
          },
        });
        await gate.opened;
      },
    });
    mountWithRpc(withSelectedDaemon(<SessionsDrawerScreen />), backend);

    // When the project's main entry is clicked
    byTestId(sessionsDrawerProjectHome(PROJECT), { timeout: 10000 }).click();

    // Then main is selected while the ensure still runs, and the toast lists its step
    byTestId(sessionsDrawerProjectHome(PROJECT)).should("have.attr", "aria-current", "true");
    toast().within(() => {
      toastProgressStep("Updating the worktree").should("have.attr", "data-state", "running");
    });
    cy.then(() => gate.open());
  });
});
