/**
 * The missing-tmux prompt (`#target-tmux-default` 2/2): when the daemon refuses a target start
 * because the target has no tmux, the operator is offered **Start without tmux** or **Cancel**.
 * These tests mount the prompt on its own; the pane's wiring (keying it to that refusal and
 * retrying with an explicit opt-out) is asserted by the pane acceptance spec in Green.
 */
import React from "react";
import { CreateSessionMissingTmuxPrompt } from "../../src/CreateSessionMissingTmuxPrompt";
import { byTestId } from "../support/testIds";

describe("CreateSession missing-tmux prompt", () => {
  it("names the target and offers to start without tmux", () => {
    // Given a refused start on the target buildbox
    const onStartWithoutTmux = cy.stub();
    cy.mount(
      <CreateSessionMissingTmuxPrompt
        targetLabel="buildbox"
        onStartWithoutTmux={onStartWithoutTmux}
        onCancel={cy.stub()}
      />,
    );

    // Then the prompt names the target and what is missing
    byTestId("create-session-missing-tmux-prompt").should("contain.text", "buildbox");
    byTestId("create-session-missing-tmux-prompt").should("contain.text", "no tmux");

    // When the operator chooses to start without tmux
    byTestId("create-session-start-without-tmux").click();

    // Then that choice is reported
    cy.wrap(onStartWithoutTmux).should("have.been.calledOnce");
  });

  it("reports a cancel without starting anything", () => {
    // Given a refused start on the target buildbox
    const onCancel = cy.stub();
    cy.mount(
      <CreateSessionMissingTmuxPrompt
        targetLabel="buildbox"
        onStartWithoutTmux={cy.stub()}
        onCancel={onCancel}
      />,
    );

    // When the operator cancels
    byTestId("create-session-missing-tmux-cancel").click();

    // Then that choice is reported
    cy.wrap(onCancel).should("have.been.calledOnce");
  });
});
