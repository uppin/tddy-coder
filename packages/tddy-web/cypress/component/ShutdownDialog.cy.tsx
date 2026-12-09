/**
 * Behaviour spec (`#hard-stop` 5/5): while Tddy Desktop quits with agents still running, the
 * shutdown dialog shows how far the quit has come and what it waits on, and Force quit asks the
 * app to force it. Driven by a fake bridge standing in for the host application.
 *
 * PRD: docs/ft/desktop/1-WIP/PRD-2026-12-09-hard-stop-quit-dialog.md
 */

import type { ShutdownBridge, ShutdownProgress } from "tddy-tauri-web";
import { ShutdownDialog } from "../../src/app/shutdown/ShutdownDialog";
import { shutdownDialogPage as dialog } from "../support/pages/shutdownDialogPage";

/** A host application whose quit the test reports, recording each Force quit. */
function aQuittingApp() {
  let listener: ((progress: ShutdownProgress) => void) | null = null;
  const app = {
    forceQuits: 0,
    listening: false,
    reports: (progress: ShutdownProgress) => listener?.(progress),
    bridge: {
      listen: async (onProgress) => {
        listener = onProgress;
        app.listening = true;
        return () => {
          listener = null;
          app.listening = false;
        };
      },
      forceQuit: async () => {
        app.forceQuits += 1;
      },
    } satisfies ShutdownBridge,
  };
  return app;
}

/** Mount the dialog over `app`, and send `progress` once the dialog listens. */
function mountReporting(app: ReturnType<typeof aQuittingApp>, progress: ShutdownProgress) {
  cy.mount(<ShutdownDialog bridge={app.bridge} />);
  cy.wrap(app).its("listening").should("equal", true);
  cy.then(() => app.reports(progress));
}

const ONE_OF_THREE_STOPPED: ShutdownProgress = {
  total: 3,
  remaining: [
    { sessionId: "s-1", label: "fix login", taskId: "t-1", step: "waiting for exit", elapsedMs: 4_000 },
    { sessionId: "s-2", label: "api gateway", taskId: "t-2", step: "capturing", elapsedMs: 31_000 },
  ],
};

describe("ShutdownDialog", () => {
  it("shows progress, the remaining count and an expandable task list", () => {
    // Given a quit with one of three agents stopped
    const app = aQuittingApp();
    mountReporting(app, ONE_OF_THREE_STOPPED);

    // Then the dialog shows how far it has come, with the list collapsed
    dialog.dialog().should("be.visible");
    dialog.summary().should("contain.text", "1 of 3 agents stopped");
    dialog.progress().should("have.attr", "aria-valuenow", "1").and("have.attr", "aria-valuemax", "3");
    dialog.rows().should("not.exist");

    // When the list is expanded
    dialog.listToggle().click();

    // Then each remaining task shows its session and its step
    dialog.rows().should("have.length", 2);
    dialog.rows().eq(0).should("contain.text", "fix login").and("contain.text", "waiting for exit");
    dialog.rows().eq(1).should("contain.text", "api gateway").and("contain.text", "capturing");
  });

  it("asks the app to force the quit", () => {
    // Given a quit still waiting on agents
    const app = aQuittingApp();
    mountReporting(app, ONE_OF_THREE_STOPPED);

    // When Force quit is pressed
    dialog.forceQuit().click();

    // Then the app is asked to force the quit
    cy.wrap(app).its("forceQuits").should("equal", 1);
  });

  it("shows nothing for a quit with nothing to wait for", () => {
    // Given a quit whose report names no task
    const app = aQuittingApp();
    mountReporting(app, { total: 0, remaining: [] });

    // Then no dialog is shown
    dialog.dialog().should("not.exist");
  });
});
