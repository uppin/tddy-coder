/**
 * Component tests: the eval approval prompt (`#app-debug` n3, decision D2, threats T7 and T8).
 *
 * PRD: docs/ft/coder/1-WIP/PRD-2026-12-06-app-debug-eval-browser.md.
 */

import React from "react";
import {
  AppDebugEvalApproval,
  APP_DEBUG_EVAL_APPROVAL_TEST_IDS as IDS,
} from "../../src/components/appDebug/AppDebugEvalApproval";

const A_PROMPT = {
  script: "return localStorage.getItem('tddy_refresh_token');",
  sessionId: "session-1",
  sessionName: "fix the drawer",
  projectId: "tddy-coder",
  principal: "agent",
};

const byId = (id: string) => cy.get(`[data-testid="${id}"]`);

function mountThePrompt(options: { topLevel?: boolean; timeoutMs?: number } = {}) {
  const onDecision = cy.stub().as("decision");
  cy.mount(
    <AppDebugEvalApproval
      prompt={A_PROMPT}
      onDecision={onDecision}
      timeoutMs={options.timeoutMs}
      isTopLevel={() => options.topLevel ?? true}
    />,
  );
}

describe("AppDebugEvalApproval", () => {
  it("shows the full script, the session asking, and the sign-in warning", () => {
    // Given / When a prompt for a script
    mountThePrompt();

    // Then the operator sees all of it
    byId(IDS.script).should("have.text", A_PROMPT.script);
    byId(IDS.session).should("contain.text", "fix the drawer").and("contain.text", "tddy-coder");
    byId(IDS.warning).should("contain.text", "sign-in");
  });

  it("focuses Deny", () => {
    // Given / When the prompt appears
    mountThePrompt();

    // Then Deny holds the focus, so Enter cannot run the script by accident
    byId(IDS.deny).should("have.focus");
  });

  it("approves on Run", () => {
    // Given the prompt
    mountThePrompt();

    // When the operator clicks Run
    byId(IDS.run).click();

    // Then it is approved, once
    cy.get("@decision").should("have.been.calledOnceWithExactly", true);
  });

  it("denies on Deny", () => {
    // Given the prompt
    mountThePrompt();

    // When the operator clicks Deny
    byId(IDS.deny).click();

    // Then it is denied, once
    cy.get("@decision").should("have.been.calledOnceWithExactly", false);
  });

  it("denies when the operator does not decide in time", () => {
    // Given the prompt with its clock under the test's control
    cy.clock();
    mountThePrompt({ timeoutMs: 60_000 });
    byId(IDS.dialog).should("be.visible");

    // When 60 s pass without a click
    cy.tick(60_000);

    // Then it is denied
    cy.get("@decision").should("have.been.calledOnceWithExactly", false);
  });

  it("denies at once in a framed window without showing anything", () => {
    // Given / When the prompt mounts inside a frame
    mountThePrompt({ topLevel: false });

    // Then nothing is shown and the prompt is denied
    byId(IDS.dialog).should("not.exist");
    cy.get("@decision").should("have.been.calledOnceWithExactly", false);
  });
});
