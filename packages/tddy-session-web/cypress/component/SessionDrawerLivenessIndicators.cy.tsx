/**
 * Acceptance: the sessions drawer draws a live, a broken-connection and a was-live session apart
 * (`#live-truth` 4/5) — solid green, a broken-connection icon and a hollow green ring — keeps all
 * three with the active sessions, and folds only stopped ones under More.
 *
 * PRD: docs/ft/web/1-WIP/PRD-2026-12-07-drawer-liveness-indicators.md
 */

import React from "react";
import { create } from "@bufbuild/protobuf";
import { SessionEntrySchema, SessionLiveness, type SessionEntry } from "tddy-client-web/gen/session_pb";
import { SessionDrawer } from "../../src/SessionDrawer";
import { SessionIndicatorDot } from "../../src/SessionIndicatorDot";
import { TooltipProvider } from "tddy-ui-web";
import { byTestId, sessionsDrawerItem, TEST_IDS } from "../support/testIds";

/** A session the listing reports as `liveness`, active exactly when it is live. */
function aSessionThatIs(sessionId: string, liveness: SessionLiveness, orchestratorSessionId = ""): SessionEntry {
  return create(SessionEntrySchema, {
    sessionId,
    createdAt: "2026-12-07T15:00:00Z",
    status: "active",
    repoPath: `/home/coder/.tddy/repos/qape-hq/.worktrees/${sessionId}`,
    pid: 0,
    isActive: liveness === SessionLiveness.LIVE,
    liveness,
    projectId: "qape-hq",
    pendingElicitation: false,
    orchestratorSessionId,
  });
}

function aDrawerListing(sessions: SessionEntry[]) {
  cy.mount(
    <TooltipProvider delayDuration={0}>
      <SessionDrawer
        sessions={sessions}
        selectedSessionId={null}
        onSelectSession={cy.stub()}
        isOpen
        onClose={cy.stub()}
        onOpen={cy.stub()}
        crossHostSessionsVisible
        selectionMode={false}
      />
    </TooltipProvider>,
  );
}

const statusDot = (sessionId: string) => byTestId(`sessions-drawer-item-status-${sessionId}`);
const row = (sessionId: string) => byTestId(sessionsDrawerItem(sessionId));

describe("Sessions drawer — how live each session is (#live-truth 4/5)", () => {
  beforeEach(() => {
    cy.viewport(1280, 800);
  });

  it("draws each liveness with its own indicator", () => {
    // Given / When
    aDrawerListing([
      aSessionThatIs("live", SessionLiveness.LIVE),
      aSessionThatIs("lost", SessionLiveness.UNREACHABLE),
      aSessionThatIs("paused", SessionLiveness.WAS_LIVE),
    ]);

    // Then
    statusDot("live").should("have.attr", "data-status", "connected");
    statusDot("lost").should("have.attr", "data-status", "unreachable");
    statusDot("paused").should("have.attr", "data-status", "was-live");
  });

  it("keeps unreachable and was-live sessions with the active ones, and stopped ones under More", () => {
    // Given / When
    aDrawerListing([
      aSessionThatIs("live", SessionLiveness.LIVE),
      aSessionThatIs("lost", SessionLiveness.UNREACHABLE),
      aSessionThatIs("paused", SessionLiveness.WAS_LIVE),
      aSessionThatIs("done", SessionLiveness.STOPPED),
    ]);

    // Then — More is collapsed by default, so only the active group's rows are visible
    row("lost").should("be.visible");
    row("paused").should("be.visible");
    row("done").should("not.be.visible");
    byTestId(TEST_IDS.sessionsDrawerSeparatorRemaining).invoke("text").should("equal", "More (1)");
  });

  it("draws the project main's house in its liveness", () => {
    // Given / When
    cy.mount(
      <SessionIndicatorDot session={aSessionThatIs("main", SessionLiveness.WAS_LIVE)} shape="home" />,
    );

    // Then
    statusDot("main").should("have.attr", "data-status", "was-live");
  });

  it("does not paint an orchestrator live when its only session was live before the restart", () => {
    // Given / When — an orchestrator that stopped, and the session it started, was-live
    aDrawerListing([
      aSessionThatIs("orchestrator", SessionLiveness.STOPPED),
      aSessionThatIs("worker", SessionLiveness.WAS_LIVE, "orchestrator"),
    ]);

    // Then
    statusDot("orchestrator").should("have.attr", "data-status", "disconnected");
  });
});
