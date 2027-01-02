/**
 * Acceptance tests: the operator approves or declines a cross-host action (`#remote-deploy` 1/9).
 *
 * Feature: docs/ft/daemon/1-WIP/PRD-2027-01-02-remote-deploy-cross-host-approval.md
 */

import { CrossHostGrantScope } from "tddy-client-web/gen/host_pb";
import {
  CROSS_HOST_APPROVAL_CARD_TEST_ID,
  CrossHostApprovalCard,
} from "../../src/CrossHostApprovalCard";

const SUBJECT =
  "session-1 on mantas-udoo-ros (project expo-app) asks to deploy the Android build to emulator-5554 (Pixel 8)";

function mountCard() {
  const onAllow = cy.stub().as("allow");
  const onDecline = cy.stub().as("decline");
  cy.mount(
    <CrossHostApprovalCard
      hostId="mantas-mac"
      subject={SUBJECT}
      onAllow={onAllow}
      onDecline={onDecline}
    />,
  );
}

const card = () => cy.get(`[data-testid="${CROSS_HOST_APPROVAL_CARD_TEST_ID}"]`);

describe("CrossHostApprovalCard", () => {
  it("shows the requesting session, its host, the action and the target", () => {
    mountCard();
    card().should("contain.text", "session-1");
    card().should("contain.text", "mantas-udoo-ros");
    card().should("contain.text", "deploy the Android build");
    card().should("contain.text", "emulator-5554 (Pixel 8)");
  });

  it("allows with the chosen scope", () => {
    mountCard();
    card().find(`[data-testid="${CROSS_HOST_APPROVAL_CARD_TEST_ID}-scope-session"]`).click();
    card().find(`[data-testid="${CROSS_HOST_APPROVAL_CARD_TEST_ID}-allow"]`).click();
    cy.get("@allow").should("have.been.calledOnceWith", CrossHostGrantScope.SESSION);
    cy.get("@decline").should("not.have.been.called");
  });

  it("allows for this project unless another scope is chosen", () => {
    mountCard();
    card().find(`[data-testid="${CROSS_HOST_APPROVAL_CARD_TEST_ID}-allow"]`).click();
    cy.get("@allow").should("have.been.calledOnceWith", CrossHostGrantScope.PROJECT);
  });

  it("declines", () => {
    mountCard();
    card().find(`[data-testid="${CROSS_HOST_APPROVAL_CARD_TEST_ID}-decline"]`).click();
    cy.get("@decline").should("have.been.calledOnce");
    cy.get("@allow").should("not.have.been.called");
  });
});
