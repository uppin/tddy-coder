/**
 * Five live terminals behind tabs in Storybook, one more than the view cap
 * (`components/Terminal View Cap`).
 *
 * PRD: docs/ft/web/1-WIP/PRD-2026-12-11-terminal-view-cap.md
 */
import { byTestId, TEST_IDS } from "../support/testIds";

const terminalIn = (id: string) => cy.get(`[data-testid='pane-${id}'] [data-testid='${TEST_IDS.terminal}']`, { timeout: 10000 });
const bufferOf = (id: string) => cy.get(`[data-testid='pane-${id}'] [data-testid='${TEST_IDS.terminalBufferText}']`, { timeout: 20000 });

describe("Terminal view cap story", () => {
  it("restores an evicted terminal with the output it kept receiving", () => {
    // Given — t1 has printed some lines, then four other terminals are shown
    cy.visit("/iframe.html?id=components-terminal-view-cap--five-terminals-over-the-cap&viewMode=story");
    terminalIn("t1").should("exist");
    bufferOf("t1").should("contain.text", "line 00010");
    for (const id of ["t2", "t3", "t4", "t5"]) {
      byTestId(`show-${id}`).click();
      terminalIn(id).should("exist");
    }
    cy.get(`[data-testid='pane-t1'] [data-testid='${TEST_IDS.terminal}']`).should("not.exist");

    // When — t1 is shown again
    byTestId("show-t1").click();

    // Then — it has everything, including what it printed while it had no view
    terminalIn("t1").should("exist");
    bufferOf("t1").should("contain.text", "line 00001").and("contain.text", "line 00030");
    cy.get(`[data-testid='${TEST_IDS.terminal}']`).should("have.length", 4);
  });
});
