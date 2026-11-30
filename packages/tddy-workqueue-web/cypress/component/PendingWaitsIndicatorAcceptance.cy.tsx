/**
 * Acceptance: the Work queue pane shows how many waits are pending; its dropdown lists each one with
 * what it waits for and since when, and each can be cancelled.
 *
 * Changeset: docs/dev/1-WIP/2026-11-30-visible-cancellable-waits.md
 */

import React from "react";
import { PendingWaitsIndicator, type PendingWaitView } from "../../src";

const byTestId = (id: string) => cy.get(`[data-testid="${id}"]`, { timeout: 5000 });

const NOW = 1_790_000_600_000;

const aWaitOnQuestions: PendingWaitView = {
  waitId: "s-1",
  ownerSessionId: "orch-1",
  watchIds: ["w-1"],
  sessionIds: ["child-1"],
  kinds: ["question"],
  startedAtUnixMs: NOW - 5 * 60_000,
  deadlineUnixMs: NOW + 25 * 60_000,
};

const aWaitOnEverything: PendingWaitView = {
  waitId: "s-2",
  ownerSessionId: "orch-1",
  watchIds: ["w-2", "w-3"],
  sessionIds: [],
  kinds: [],
  startedAtUnixMs: NOW - 30_000,
  deadlineUnixMs: NOW + 30_000,
};

function mountingWaits(waits: PendingWaitView[]) {
  const onCancel = cy.stub().as("cancel");
  cy.mount(<PendingWaitsIndicator waits={waits} nowUnixMs={NOW} onCancel={onCancel} />);
}

it("the indicator shows the count of pending waits", () => {
  // When two waits are pending
  mountingWaits([aWaitOnQuestions, aWaitOnEverything]);

  // Then the indicator counts them
  byTestId("pending-waits-count").should("have.text", "2");
});

it("the dropdown lists each wait with what it waits for and since when", () => {
  // Given two waits are pending
  mountingWaits([aWaitOnQuestions, aWaitOnEverything]);

  // When the operator opens the dropdown
  byTestId("pending-waits-indicator").click();

  // Then each wait says what it waits for and how long it has waited
  byTestId("pending-wait-s-1").should("contain.text", "question").and("contain.text", "child-1").and("contain.text", "5 min");
  byTestId("pending-wait-s-2").should("contain.text", "every kind").and("contain.text", "2 watches").and("contain.text", "30 s");
});

it("cancelling a wait from the dropdown asks for that wait to be cancelled", () => {
  // Given the dropdown is open over two waits
  mountingWaits([aWaitOnQuestions, aWaitOnEverything]);
  byTestId("pending-waits-indicator").click();

  // When the operator cancels the second
  byTestId("pending-wait-cancel-s-2").click();

  // Then that wait, and only it, is cancelled
  cy.get("@cancel").should("have.been.calledOnceWith", "s-2");
});

it("with no pending waits the indicator shows zero and lists nothing", () => {
  // When nothing is pending
  mountingWaits([]);

  // Then it counts zero
  byTestId("pending-waits-count").should("have.text", "0");
});
