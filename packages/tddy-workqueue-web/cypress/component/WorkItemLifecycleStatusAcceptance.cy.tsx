/**
 * Acceptance: explicit lifecycle statuses on a work-queue row. `done` shows a green ✓ mark; `on-hold`
 * and `blocked` are compact chips (reason in the tooltip); done/merged/closed rows are dimmed and can
 * be hidden; the row's status menu sets an explicit status (a blocked one needs a reason) or clears
 * it back to derived.
 */

import React from "react";
import { WorkItemList } from "../../src";
import type { WorkItem } from "../../src";

function node(itemId: string, title: string, kind: string | null, note: string | null = null, order = 0): WorkItem {
  return {
    itemId, title, description: "", branchSuggestion: null, branch: `feat/${itemId}`, sessionId: null,
    parents: [], prStatus: null, childState: null, childRecipe: "tdd",
    internalStatus: kind ? ({ kind, note, source: "override" } as never) : null,
    displayOrder: order, pr: null, linkedSessions: [], labels: [], badges: [], files: [],
  };
}

const NODES = [
  node("d", "Investigate flaky ICE", "done", null, 0),
  node("h", "Wait for infra", "on-hold", "waiting on infra", 1),
  node("b", "Needs the proto first", "blocked", "needs #12", 2),
  node("m", "Landed already", "merged", null, 3),
  node("x", "Plain row", null, null, 4),
];

const calls: unknown[][] = [];
function mountList(extra: Partial<React.ComponentProps<typeof WorkItemList>> = {}) {
  calls.length = 0;
  cy.mount(
    <div style={{ width: 420 }}>
      <WorkItemList
        nodes={NODES}
        onStartSession={() => undefined}
        startingNodeId={null}
        onSetStatus={(...args: unknown[]) => calls.push(args)}
        {...extra}
      />
    </div>,
  );
}

const byId = (id: string) => cy.get(`[data-testid="${id}"]`);

describe("work item lifecycle status", () => {
  beforeEach(() => mountList());

  it("marks a done item with a green check", () => {
    byId("work-queue-show-finished").click();
    byId("work-item-done-mark-d").should("be.visible").and("contain.text", "✓").and("have.attr", "aria-label", "done");
    byId("work-item-done-mark-x").should("not.exist");
  });

  it("shows on-hold and blocked as compact chips with the reason as tooltip", () => {
    byId("work-item-internal-status-badge-h").should("have.text", "on hold").and("have.attr", "title", "waiting on infra");
    byId("work-item-internal-status-badge-b").should("have.text", "blocked").and("have.attr", "title", "needs #12");
  });

  it("dims finished rows (done, merged) and leaves the others", () => {
    byId("work-queue-show-finished").click();
    byId("work-item-row-d").should("have.attr", "data-finished", "true");
    byId("work-item-row-m").should("have.attr", "data-finished", "true");
    byId("work-item-row-h").should("not.have.attr", "data-finished");
    byId("work-item-row-x").should("not.have.attr", "data-finished");
  });

  it("hides finished rows by default, with Show finished at the tail of the queue", () => {
    byId("work-item-row-d").should("not.exist");
    byId("work-item-row-m").should("not.exist");
    byId("work-item-row-h").should("exist");
    byId("work-queue-show-finished").should("have.text", "Show finished (2)").then(($button) => {
      byId("work-item-row-x").then(($lastRow) => {
        expect($button[0].getBoundingClientRect().top, "after the last unfinished row").to.be.at.least(
          $lastRow[0].getBoundingClientRect().bottom,
        );
      });
    });
    byId("work-queue-show-finished").click();
    byId("work-item-row-d").should("exist");
    byId("work-item-row-m").should("exist");
    byId("work-queue-show-finished").should("have.text", "Hide finished").click();
    byId("work-item-row-d").should("not.exist");
  });

  it("shows finished items, with no toggle, when nothing unfinished is left", () => {
    mountList({ nodes: NODES.filter((n) => ["d", "m"].includes(n.itemId)) });
    byId("work-item-row-d").should("exist");
    byId("work-item-row-m").should("exist");
    byId("work-queue-show-finished").should("not.exist");
  });

  it("leads a task with a session with its status icon, coloured by what the session is doing", () => {
    mountList({
      nodes: [{ ...NODES[4], sessionId: "sess-x", branch: "feat/x" }],
      renderSessionActivity: (_sessionId, paint) => paint("needs-input"),
    });
    byId("work-item-status-icon-x")
      .should("have.attr", "data-status", "branch")
      .and("have.attr", "data-activity", "needs-input")
      .then(($icon) => {
        byId("work-item-toggle-x").then(($title) => {
          expect($icon[0].getBoundingClientRect().right, "in front of the title").to.be.at.most(
            $title[0].getBoundingClientRect().left,
          );
        });
      });
  });

  it("sets an explicit status from the row's ⋯ menu", () => {
    byId("work-item-menu-x").click();
    byId("work-item-status-current-x").should("have.text", "derived");
    byId("work-item-status-option-x-done").click().then(() => expect(calls).to.deep.equal([["x", "done", undefined]]));
  });

  it("asks for a reason before setting blocked", () => {
    byId("work-item-menu-x").click();
    byId("work-item-status-option-x-blocked").click();
    cy.wrap(calls).should("deep.equal", []);
    byId("work-item-status-apply-x").should("be.disabled");
    byId("work-item-status-note-x").type("needs #7");
    byId("work-item-status-apply-x").click().then(() => expect(calls).to.deep.equal([["x", "blocked", "needs #7"]]));
  });

  it("clears an explicit status back to derived", () => {
    byId("work-item-menu-h").click();
    byId("work-item-status-option-h-on-hold").should("have.attr", "aria-checked", "true");
    byId("work-item-status-option-h-derived").click().then(() => expect(calls).to.deep.equal([["h", "derived", undefined]]));
  });

  it("offers exactly the settable kinds plus derived", () => {
    byId("work-item-menu-x").click();
    cy.get('[data-testid^="work-item-status-option-x-"]').then(($o) =>
      expect([...$o].map((o) => o.getAttribute("data-testid")!.replace("work-item-status-option-x-", ""))).to.deep.equal(
        ["done", "on-hold", "blocked", "merged", "closed", "derived"],
      ),
    );
  });

  it("opens the row's ⋯ menu on hover, beside the drag handle on the title's line", () => {
    byId("work-item-menu-x").trigger("pointerover", { pointerType: "mouse" });
    byId("work-item-menu-x-content").should("be.visible");
    byId("work-item-menu-x").then(($menu) => {
      byId("work-item-title-x").then(($title) => {
        const menu = $menu[0].getBoundingClientRect();
        const title = $title[0].getBoundingClientRect();
        expect(menu.top, "on the title's line").to.be.below(title.bottom);
        expect(menu.left, "after the title").to.be.at.least(title.right);
      });
    });
  });
});
