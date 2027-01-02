/**
 * The shell's Deployment profiles menu entry (`#remote-deploy` 3/8).
 *
 * Feature: docs/ft/daemon/1-WIP/PRD-2027-01-02-remote-deploy-profiles-ui.md
 */

import React from "react";
import { byTestId, TEST_IDS } from "../support/testIds";
import { DaemonNavMenu } from "../../src/components/shell/DaemonNavMenu";

describe("DaemonNavMenu — Deployment profiles entry", () => {
  it("renders the shell-menu-deploy-profiles menu item", () => {
    // Given
    cy.mount(<DaemonNavMenu onNavigate={cy.stub().as("onNavigate")} />);

    // When
    byTestId(TEST_IDS.shellMenuButton).click();

    // Then
    byTestId(TEST_IDS.shellMenuDeployProfiles).should("be.visible");
  });

  it("clicking shell-menu-deploy-profiles navigates to /deploy-profiles", () => {
    // Given
    cy.mount(<DaemonNavMenu onNavigate={cy.stub().as("onNavigate")} />);
    byTestId(TEST_IDS.shellMenuButton).click();

    // When
    byTestId(TEST_IDS.shellMenuDeployProfiles).click();

    // Then
    cy.get("@onNavigate").should("have.been.calledWith", "/deploy-profiles");
  });
});
