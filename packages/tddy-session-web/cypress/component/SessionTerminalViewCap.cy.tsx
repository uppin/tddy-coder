/**
 * Cypress component acceptance: a session's terminals keep streaming, but at most four of them —
 * across every attached session and tab — have a rendered view; the least recently shown gives way.
 *
 * PRD: docs/ft/web/1-WIP/PRD-2026-12-11-terminal-view-cap.md
 *
 * Driven over the host-served path (`connectSession` returns an empty `livekitRoom`), so every
 * terminal is a `GrpcSessionTerminal` on the in-memory `TerminalSessionService` fake, which records
 * each stream the browser opens and closes.
 */

import React from "react";
import { SessionsDrawerScreen } from "../../src/SessionsDrawerScreen";
import { withSelectedDaemon } from "../support/rpc/withSelectedDaemon";
import { mountWithRpc } from "../support/rpc/inMemory";
import { aSessionServiceBackend, type SessionServiceBackend } from "../support/rpc/daemonSessionHostBackend";
import { sessionsDrawerPage } from "../support/pages/sessionsDrawerPage";
import { sessionTerminalTabsPage as tabs } from "../support/pages/sessionTerminalTabsPage";

const SESSION = {
  sessionId: "view-cap-aaaaaaaa-0000-0000-0000-000000000001",
  createdAt: "2026-12-11T09:00:00Z",
  status: "active",
  repoPath: "/home/dev/feature-alpha",
  pid: 91001,
  isActive: true,
  projectId: "proj-view-cap",
  daemonInstanceId: "local",
  pendingElicitation: false,
};

/** Five shell tabs beside the Agent tab: six terminals, two more than the cap. */
const SHELL_TABS = ["bash-1", "bash-2", "bash-3", "bash-4", "bash-5"];

function aSessionWithFiveShellTabs(): SessionServiceBackend {
  return aSessionServiceBackend({
    sessions: [SESSION],
    connectSession: () => ({ livekitRoom: "", livekitUrl: "", livekitServerIdentity: "" }),
    terminals: SHELL_TABS.map((terminalId) => ({ terminalId })),
  });
}

/** Attach the session and show every shell tab in turn (the Agent tab was shown first). */
function attachAndShowEveryTab(backend: SessionServiceBackend) {
  mountWithRpc(withSelectedDaemon(<SessionsDrawerScreen />), backend);
  sessionsDrawerPage.drawerItem(SESSION.sessionId).click();
  tabs.tabs().should("exist");
  for (const id of SHELL_TABS) {
    tabs.tab(id).click();
    cy.get(`[data-testid='sessions-terminal-pane-${id}'] [data-testid='terminal']`, { timeout: 10000 }).should("exist");
  }
}

const renderedTerminalViews = () => cy.get("[data-testid='terminal']");
const streamsOpenedFor = (backend: SessionServiceBackend, terminalId: string) =>
  backend.streamedTerminals.filter((s) => s.terminalId === terminalId).length;

describe("SessionTerminalViewCap — at most four terminal views", () => {
  beforeEach(() => {
    cy.viewport(1280, 800);
    cy.clearLocalStorage();
    cy.clearAllSessionStorage();
    window.localStorage.setItem("tddy_session_token", "fake-token");
  });

  it("keeps at most four terminal views across a session's tabs", () => {
    // Given / When — six terminals shown one after another
    attachAndShowEveryTab(aSessionWithFiveShellTabs());

    // Then — only the four most recently shown have a view; the Agent and bash-1 gave theirs up
    renderedTerminalViews().should("have.length", 4);
    cy.get("[data-testid='sessions-terminal-pane-bash-1'] [data-testid='terminal']").should("not.exist");
  });

  // Guard: holds today too (nothing is ever unmounted); it pins that a restore is not a re-open.
  it("brings an evicted tab's view back without opening a new stream", () => {
    // Given — bash-1 evicted
    const backend = aSessionWithFiveShellTabs();
    attachAndShowEveryTab(backend);

    // When
    tabs.tab("bash-1").click();

    // Then — its view is back and its one stream is the one it always had
    cy.get("[data-testid='sessions-terminal-pane-bash-1'] [data-testid='terminal']", { timeout: 10000 }).should("exist");
    cy.wrap(backend).should((b) => expect(streamsOpenedFor(b, "bash-1"), "streams opened for bash-1").to.equal(1));
  });

  // Guard: closing an evicted tab still ends its stream.
  it("closing a tab closes its stream even while its view is evicted", () => {
    // Given — bash-1 evicted
    const backend = aSessionWithFiveShellTabs();
    attachAndShowEveryTab(backend);

    // When
    tabs.tabClose("bash-1").click();

    // Then
    cy.wrap(backend, { timeout: 10000 }).should((b) =>
      expect(b.closedTerminalStreams.map((s) => s.terminalId)).to.include("bash-1"),
    );
  });

  // Guard: eviction takes the view only — every terminal keeps its stream.
  it("keeps every evicted terminal's stream open", () => {
    // Given / When
    const backend = aSessionWithFiveShellTabs();
    attachAndShowEveryTab(backend);

    // Then — six streams opened, none closed
    cy.wrap(backend).should((b) => {
      expect(b.streamedTerminals.filter((s) => s.sessionId === SESSION.sessionId)).to.have.length(6);
      expect(b.closedTerminalStreams).to.have.length(0);
    });
  });
});
