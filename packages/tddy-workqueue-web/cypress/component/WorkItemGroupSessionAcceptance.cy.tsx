/**
 * Acceptance (`#pr-groups` 5/5): the group row offers Start group session, disabled with the reason
 * when a session cannot be started, and shows the group's live session once there is one.
 *
 * PRD: docs/ft/coder/1-WIP/PRD-2026-12-03-work-item-group-session.md
 */

import React from "react";
import { WorkItemGroupRow, type GroupRollupViewModel, type GroupSection, type WorkItem } from "../../src";
import { aPlannedNode } from "../support/rpc/prStackFixtures";

const byTestId = (id: string) => cy.get(`[data-testid="${id}"]`, { timeout: 5000 });

function anItem(itemId: string, title: string, overrides: Partial<WorkItem> = {}): WorkItem {
  const fixture = aPlannedNode({ itemId, title });
  return {
    itemId,
    title,
    description: fixture.description ?? "",
    branchSuggestion: null,
    branch: null,
    sessionId: null,
    parents: [],
    prStatus: null,
    childState: null,
    childRecipe: "tdd",
    internalStatus: null,
    displayOrder: null,
    pr: null,
    linkedSessions: [],
    labels: [],
    badges: [],
    files: [],
    ...overrides,
  };
}

const N2 = anItem("n2", "PR #1097", { branch: "feat/1097", memberOf: "g1" });
const GROUP = anItem("g1", "#automations", { group: { stacks: [{ number: 1100, members: ["n2"] }], free: [] } });
const SECTIONS: GroupSection[] = [{ kind: "stack", number: 1100, members: [N2] }];
const ROLLUP: GroupRollupViewModel = {
  phase: "open",
  memberCount: 1,
  merged: 0,
  open: 1,
  planned: 0,
  closed: 0,
  checks: { running: 0, failed: 0, succeeded: 3 },
  attention: [],
};

function theRow(props: Partial<React.ComponentProps<typeof WorkItemGroupRow>>) {
  cy.mount(
    <WorkItemGroupRow
      group={GROUP}
      rollup={ROLLUP}
      sections={SECTIONS}
      expanded={false}
      onToggleExpanded={() => undefined}
      renderMember={(member) => <div>{member.title}</div>}
      {...props}
    />,
  );
}

it("offers start group session on a group row and calls it for the group", () => {
  // Given
  const onStart = cy.stub().as("start");
  theRow({ onStartGroupSession: onStart, startGroupBlocker: null });

  // When
  byTestId("work-item-group-start-session-g1").click();

  // Then
  cy.get("@start").should("have.been.calledOnceWith", "g1");
});

it("disables start group session with the reason when a group session is live", () => {
  // Given / When
  theRow({ onStartGroupSession: cy.stub(), startGroupBlocker: "group session sess-group is running" });

  // Then
  byTestId("work-item-group-start-session-g1")
    .should("be.disabled")
    .and("have.attr", "title", "group session sess-group is running");
});

it("shows the live group session on the group row and opens it", () => {
  // Given
  const onOpen = cy.stub().as("open");
  theRow({
    groupSession: { sessionId: "sess-group", indicator: <span data-testid="dot-sess-group" /> },
    onOpenSession: onOpen,
  });

  // When
  byTestId("work-item-group-session-g1").click();

  // Then
  byTestId("dot-sess-group").should("exist");
  cy.get("@open").should("have.been.calledOnceWith", "sess-group");
});
