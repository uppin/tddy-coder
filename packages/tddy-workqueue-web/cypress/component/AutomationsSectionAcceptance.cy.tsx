/**
 * Acceptance: the Work queue pane's Automations section lists a project's automations read-only —
 * each with its trigger and action as the daemon words them, when it runs next, what it last did,
 * and a run that waits for its target to become idle (`#automations` 4/4).
 *
 * Changeset: docs/dev/1-WIP/2026-12-02-automations-web-list.md
 */

import React from "react";
import { AutomationsSection, type AutomationView } from "../../src";

const byTestId = (id: string) => cy.get(`[data-testid="${id}"]`, { timeout: 5000 });

const NOW = 1_796_200_000_000;
const MINUTE = 60_000;

const aMorningReview: AutomationView = {
  automationId: "a-1",
  name: "morning review",
  enabled: true,
  triggerSummary: "cron 0 9 * * 1-5",
  actionSummary: "send a turn to 01900000",
  targetSessionId: "01900000-0000-7000-8000-AABB00000901",
  createdBySessionId: "01900000-0000-7000-8000-AABB00000901",
  nextRunAtUnixMs: NOW + 4 * MINUTE,
  lastRun: { atUnixMs: NOW - 12 * MINUTE, outcome: "delivered", detail: "" },
  pending: null,
};

const aStackStatus: AutomationView = {
  automationId: "a-2",
  name: "stack status",
  enabled: true,
  triggerSummary: "every 30 min",
  actionSummary: "post a message to 01900000",
  targetSessionId: "01900000-0000-7000-8000-AABB00000903",
  createdBySessionId: "01900000-0000-7000-8000-AABB00000901",
  nextRunAtUnixMs: NOW + 20 * MINUTE,
  lastRun: { atUnixMs: NOW - 10 * MINUTE, outcome: "skipped", detail: "target_stopped" },
  pending: { sinceUnixMs: NOW - 3 * MINUTE, waitingForSessionId: "01900000-0000-7000-8000-AABB00000903" },
};

function mountingTheSection(
  automations: AutomationView[],
  error: string | null = null,
) {
  cy.mount(<AutomationsSection automations={automations} nowUnixMs={NOW} error={error} />);
}

it("shows a row per automation with its trigger, action, next and last run", () => {
  // Given
  mountingTheSection([aMorningReview, aStackStatus]);

  // Then
  byTestId("automation-a-1")
    .should("contain.text", "morning review")
    .and("contain.text", "cron 0 9 * * 1-5")
    .and("contain.text", "send a turn to 01900000")
    .and("contain.text", "in 4 min")
    .and("contain.text", "delivered 12 min ago");
  byTestId("automation-a-2")
    .should("contain.text", "every 30 min")
    .and("contain.text", "skipped 10 min ago — target_stopped");
});

it("shows a pending run as waiting for its target to become idle", () => {
  // Given
  mountingTheSection([aStackStatus]);

  // Then
  byTestId("automation-pending-a-2").should(
    "contain.text",
    "pending — waiting for 01900000 to become idle",
  );
});

it("dims a disabled automation", () => {
  // Given
  mountingTheSection([{ ...aMorningReview, enabled: false, nextRunAtUnixMs: null }]);

  // Then
  byTestId("automation-a-1")
    .should("have.attr", "data-enabled", "false")
    .and("contain.text", "disabled");
});

it("says there are no automations", () => {
  // Given
  mountingTheSection([]);

  // Then
  byTestId("automations-section").should("contain.text", "No automations");
});

it("shows the error when the list cannot be read", () => {
  // Given
  mountingTheSection([], "permission denied: user not mapped to OS user");

  // Then
  byTestId("automations-error").should(
    "have.text",
    "permission denied: user not mapped to OS user",
  );
});
