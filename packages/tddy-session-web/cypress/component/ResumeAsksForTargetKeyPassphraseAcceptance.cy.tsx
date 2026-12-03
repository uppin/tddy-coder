/**
 * Cypress component acceptance: while a Resume is in flight, the sessions pane listens for the
 * passphrase question the session's host may raise (`#target-key` 3/3).
 *
 * A session on a target whose key the target's own agent lost (after a restart) cannot resume until
 * the key is loaded again. The daemon asks the operator for its passphrase as it does during a start
 * from the New-session form — and the pane is the only surface the operator is looking at. So the
 * pane mounts the host application's passphrase slot (`StartPassphrasePrompt`) for the session's host
 * while the resume waits, and drops it once the resume lands.
 *
 * The slot is filled here by a recording stand-in, so the test reads which host and whose session the
 * prompt was mounted for. Driven over the in-memory daemon (`aSessionServiceBackend`), whose
 * `ResumeSession` answers only when the spec says so.
 *
 * PRD: docs/ft/daemon/1-WIP/PRD-2026-12-03-target-session-ssh-key.md.
 */

import React from "react";
import { StartPassphraseProvider, type StartPassphrasePromptProps } from "tddy-session-create-web";
import { SessionsDrawerScreen } from "../../src/SessionsDrawerScreen";
import { withSelectedDaemon } from "../support/rpc/withSelectedDaemon";
import { mountWithRpc } from "../support/rpc/inMemory";
import { aSessionServiceBackend, type SessionServiceBackend } from "../support/rpc/daemonSessionHostBackend";
import { sessionsDrawerPage } from "../support/pages/sessionsDrawerPage";
import { sessionActivitiesPage } from "../support/pages/sessionActivitiesPage";

// ---------------------------------------------------------------------------
// Fixture — a stopped claude-cli session on a target, hosted by the daemon `local`
// ---------------------------------------------------------------------------

const STOPPED = {
  sessionId: "resume-key-aaaaaaaa-0000-0000-0000-000000000001",
  createdAt: "2026-12-03T09:00:00Z",
  status: "exited",
  repoPath: "/home/coder/feature-alpha",
  pid: 0,
  isActive: false,
  projectId: "proj-resume-key",
  daemonInstanceId: "local",
  sessionType: "claude-cli",
  agent: "claude-cli",
  pendingElicitation: false,
};

/** The passphrase slot, standing in for the Hosts screen's dialog: it says what it was mounted for. */
function ARecordingPassphraseSlot({ instanceId, active, sessionToken }: StartPassphrasePromptProps) {
  return (
    <div
      data-testid="resume-passphrase-slot"
      data-instance-id={instanceId}
      data-active={String(active)}
      data-session-token={sessionToken}
    />
  );
}

/** A daemon whose stopped session resumes only once `land()` is called — until then it is waiting. */
function aStoppedSessionWhoseResumeWaits(): { backend: SessionServiceBackend; land: () => void } {
  let land: () => void = () => undefined;
  const landed = new Promise<void>((resolve) => {
    land = resolve;
  });
  let resumed = false;
  const backend = aSessionServiceBackend({
    listSessionsFactory: () =>
      resumed ? [{ ...STOPPED, status: "active", pid: 4242, isActive: true }] : [STOPPED],
    connectSession: () => ({ livekitRoom: "", livekitUrl: "", livekitServerIdentity: "" }),
    resumeSession: async (sessionId) => {
      await landed;
      resumed = true;
      return { sessionId, livekitRoom: "", livekitUrl: "", livekitServerIdentity: "" };
    },
  });
  return { backend, land: () => land() };
}

function selectTheStoppedSession(backend: SessionServiceBackend) {
  mountWithRpc(
    withSelectedDaemon(
      <StartPassphraseProvider prompt={ARecordingPassphraseSlot}>
        <SessionsDrawerScreen />
      </StartPassphraseProvider>,
    ),
    backend,
  );
  sessionsDrawerPage.selectEndedSession(STOPPED.sessionId);
}

const theSlot = () => cy.get("[data-testid=resume-passphrase-slot]");

// ---------------------------------------------------------------------------

describe("Resume listens for the session host's passphrase question", () => {
  beforeEach(() => {
    cy.viewport(1280, 800);
    cy.clearLocalStorage();
    cy.clearAllSessionStorage();
    // Queued after the clears above: a synchronous setItem would run before they do and be wiped.
    cy.window().then((win) => win.localStorage.setItem("tddy_session_token", "fake-token"));
  });

  it("a resume in flight shows the passphrase prompt for the session's host", () => {
    // Given a stopped session whose resume will wait on its host
    const { backend } = aStoppedSessionWhoseResumeWaits();
    selectTheStoppedSession(backend);
    theSlot().should("not.exist");

    // When the operator resumes it
    sessionActivitiesPage.resume(STOPPED.sessionId);

    // Then the passphrase slot listens on the session's host, for the operator's session
    theSlot()
      .should("have.attr", "data-instance-id", "local")
      .and("have.attr", "data-active", "true")
      .and("have.attr", "data-session-token", "fake-token");
  });

  it("no prompt is listened for once the resume lands", () => {
    // Given a resume waiting on its host, with the slot mounted
    const { backend, land } = aStoppedSessionWhoseResumeWaits();
    selectTheStoppedSession(backend);
    sessionActivitiesPage.resume(STOPPED.sessionId);
    theSlot().should("exist");

    // When the resume lands
    cy.then(() => land());

    // Then the session is live and nothing listens for a passphrase any more
    sessionActivitiesPage.resumeBtn(STOPPED.sessionId).should("not.exist");
    theSlot().should("not.exist");
  });
});
