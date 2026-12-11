/**
 * Behaviour spec (`#hard-stop` 1/5): a Terminate answers only once the agent is gone — up to the
 * daemon's SIGTERM grace (30 s by default) for an agent that ignores SIGTERM — so the Terminate
 * button reads "Terminating…", and cannot be clicked again, until `SignalSession` answers.
 *
 * PRD: docs/ft/daemon/1-WIP/PRD-2026-12-09-hard-stop-terminate-task.md
 */

import React from "react";
import { SessionService, Signal, StopOutcome } from "tddy-client-web/gen/session_pb";
import { SessionsDrawerScreen } from "../../src/SessionsDrawerScreen";
import { withSelectedDaemon } from "../support/rpc/withSelectedDaemon";
import { aSessionServiceBackend, type SessionServiceBackend } from "../support/rpc/daemonSessionHostBackend";
import { mountWithRecordingLiveKitRpc } from "../support/rpc/recordingLiveKitRpc";
import { sessionsDrawerPage } from "../support/pages/sessionsDrawerPage";

const RUNNING_SESSION = {
  sessionId: "terminate-pending-aaaaaaaa-0000-0000-0000-000000000001",
  createdAt: "2026-12-09T12:00:00Z",
  status: "active",
  repoPath: "/home/dev/terminate-pending-branch",
  pid: 20002,
  isActive: true,
  projectId: "proj-terminate-pending-1",
  daemonInstanceId: "",
  workflowGoal: "Session whose agent ignores SIGTERM",
  pendingElicitation: false,
};

/** A stop the test holds open, as a daemon holds one open for an agent's grace. */
function aStopTheTestReleases() {
  let release: () => void = () => {};
  const released = new Promise<void>((resolve) => {
    release = resolve;
  });
  return { released, release: () => release() };
}

function mountAndSelect(backend: SessionServiceBackend) {
  mountWithRecordingLiveKitRpc(withSelectedDaemon(<SessionsDrawerScreen />), backend);
  sessionsDrawerPage.drawerItem(RUNNING_SESSION.sessionId).click();
  sessionsDrawerPage.inspectorToggle().click();
  sessionsDrawerPage.inspectorDrawer().should("have.attr", "data-state", "open");
  sessionsDrawerPage.inspectorDetailsTab().click();
}

describe("SessionsDrawerScreen — Terminate waits for the agent to be gone", () => {
  beforeEach(() => {
    cy.viewport(1280, 800);
    cy.clearLocalStorage();
    cy.clearAllSessionStorage();
    window.localStorage.setItem("tddy_session_token", "fake-token");
  });

  it("the terminate button reads Terminating… until the stop answers", () => {
    // Given a daemon whose stop of this session answers only when the test releases it
    const stop = aStopTheTestReleases();
    let ended = false;
    const backend = aSessionServiceBackend({
      listSessionsFactory: () => [{ ...RUNNING_SESSION, isActive: !ended }],
      connectSession: { livekitRoom: "room-a", livekitUrl: "ws://127.0.0.1:7880", livekitServerIdentity: "server" },
    }).onUnary(SessionService.method.signalSession, async () => {
      await stop.released;
      ended = true;
      return { ok: true, taskId: "task-1", outcome: StopOutcome.KILLED_AFTER_GRACE };
    });
    mountAndSelect(backend);

    // When Terminate is clicked
    sessionsDrawerPage.inspectorTerminateBtn(RUNNING_SESSION.sessionId).click();
    cy.wrap(backend).should((b) => {
      const calls = b.callsTo(SessionService.method.signalSession);
      expect(calls).to.have.length(1);
      expect(calls[0].signal).to.equal(Signal.SIGTERM);
    });

    // Then, while the stop is in flight, the button says so and cannot be clicked again
    sessionsDrawerPage
      .inspectorTerminateBtn(RUNNING_SESSION.sessionId)
      .should("contain.text", "Terminating…")
      .and("be.disabled");

    // And once the stop answers, the ended session offers no Terminate
    cy.then(() => stop.release());
    sessionsDrawerPage.inspectorTerminateBtn(RUNNING_SESSION.sessionId).should("not.exist");
  });
});
