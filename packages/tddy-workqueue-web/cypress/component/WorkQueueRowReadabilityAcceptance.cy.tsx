/**
 * Acceptance: a work-queue row keeps its title readable, states its status in words, never
 * overlaps its icons, and offers only the actions that apply to it.
 *
 * Reproduces the operator's 2026-11-30 screenshot at the sidebar's narrow width: three items whose
 * titles share a prefix, the middle one unstarted with a file attached and its PR status unavailable,
 * the last one an unstarted child of that unstarted parent.
 */

import React from "react";
import { WorkItemList } from "../../src";
import { LandPropagateContext } from "../../src/landPropagate";
import type { WorkItem } from "../../src";

const PANEL_WIDTH = 380;
const MIN_TITLE_WIDTH = 120;

const PARENT_TITLE = "fix(remote-shell): a start's in-flight remote calls are visible";
const CHILD_TITLE = "fix(remote-shell): a dead start kills its remote process group";

function node(itemId: string, title: string, overrides: Partial<WorkItem> = {}): WorkItem {
  return {
    itemId, title, description: "", branchSuggestion: null, branch: null, sessionId: null,
    parents: [], prStatus: null, childState: null, childRecipe: "tdd", internalStatus: null,
    displayOrder: null, pr: null, linkedSessions: [], labels: [], badges: [], files: [], ...overrides,
  };
}

const FILE = { basename: "Screenshot.png", sizeBytes: 1024 };
const UNAVAILABLE = { exists: false, unavailable: true, unavailableReason: "no GitHub credential" };

const NODES: WorkItem[] = [
  node("n18", "fix(accounts): an expired GitHub sign-in shows a badge", {
    branch: "fix/accounts", internalStatus: { kind: "ready-to-merge", note: null, source: "" } as never, displayOrder: 0,
  }),
  node("n19", PARENT_TITLE, { files: [FILE], displayOrder: 1 }),
  node("n20", CHILD_TITLE, { parents: ["n19"], files: [FILE], branchSuggestion: "fix/n20", displayOrder: 2 }),
];

const RESOLUTIONS = {
  "fix/accounts": { pr: UNAVAILABLE, baseSync: { baseBranch: "origin/master", behindCount: 0, hasConflicts: false, unavailable: false } },
  "fix/n20": { pr: UNAVAILABLE },
} as never;

function mountPanel() {
  cy.mount(
    <LandPropagateContext.Provider value={{ propagate: () => undefined, refusals: {}, propagating: new Set() }}>
      <div data-testid="panel" style={{ width: PANEL_WIDTH }}>
        <WorkItemList
          nodes={NODES}
          onStartSession={() => undefined}
          startingNodeId={null}
          branchResolutionByBranch={RESOLUTIONS}
          defaultBranch="origin/master"
          onRepoint={() => undefined}
          onSetStatus={() => undefined}
          connectors={[{ kind: "line", from: "n19", to: "n20" }]}
        />
      </div>
    </LandPropagateContext.Provider>,
  );
}

function rect($el: JQuery<HTMLElement>) {
  return $el[0].getBoundingClientRect();
}

function intersects(a: DOMRect, b: DOMRect) {
  return a.left < b.right - 0.5 && b.left < a.right - 0.5 && a.top < b.bottom - 0.5 && b.top < a.bottom - 0.5;
}

describe("work queue row readability", () => {
  beforeEach(mountPanel);

  describe("the title", () => {
    it("keeps a readable width on every row at the sidebar's narrow width", () => {
      cy.get('[data-testid^="work-item-toggle-"]').each(($toggle) => {
        expect(rect($toggle).width, $toggle.text()).to.be.at.least(MIN_TITLE_WIDTH);
      });
    });

    it("offers the full title on hover", () => {
      cy.get('[data-testid="work-item-toggle-n20"]').should("have.attr", "title", CHILD_TITLE);
      cy.get('[data-testid="work-item-toggle-n19"]').should("have.attr", "title", PARENT_TITLE);
    });
  });

  describe("the status control, in the row's ⋯ menu", () => {
    it("shows the derived status as its value when no explicit status is set", () => {
      cy.get('[data-testid="work-item-menu-n18"]').click();
      cy.get('[data-testid="work-item-status-current-n18"]').invoke("text").should("match", /ready to merge/i);
    });

    it("shows 'not started' for an item that has no branch and no status", () => {
      cy.get('[data-testid="work-item-menu-n19"]').click();
      cy.get('[data-testid="work-item-status-current-n19"]').invoke("text").should("match", /not started/i);
    });

    it("never shows an empty value", () => {
      cy.get('[data-testid^="work-item-menu-"]:not([data-testid$="-content"])').each(($menu) => {
        const itemId = $menu.attr("data-testid")!.replace("work-item-menu-", "");
        cy.wrap($menu).click();
        cy.get(`[data-testid="work-item-status-current-${itemId}"]`).invoke("text").should("not.match", /^\s*$/);
        cy.get("body").type("{esc}");
      });
    });
  });

  describe("the icons", () => {
    it("does not overlap the attachment badge and the unavailable '?' on any row", () => {
      cy.get('[data-testid^="work-item-row-"]').each(($row) => {
        const icons = $row.find('[data-testid^="work-item-attachments-"], [data-testid^="work-item-pr-unavailable-"]');
        const boxes = icons.toArray().map((el) => el.getBoundingClientRect()).filter((r) => r.width > 0);
        for (let i = 0; i < boxes.length; i++) {
          for (let j = i + 1; j < boxes.length; j++) {
            expect(intersects(boxes[i], boxes[j]), `${$row.attr("data-testid")} icons ${i}/${j}`).to.equal(false);
          }
        }
      });
    });

    it("does not overlap any two header controls on any row", () => {
      cy.get('[data-testid^="work-item-row-"]').each(($row) => {
        const header = $row.children().filter((_, el) => el.classList.contains("flex-nowrap")).first();
        const boxes = header.children().toArray().map((el) => el.getBoundingClientRect()).filter((r) => r.width > 0);
        for (let i = 0; i < boxes.length; i++) {
          for (let j = i + 1; j < boxes.length; j++) {
            expect(intersects(boxes[i], boxes[j]), `${$row.attr("data-testid")} controls ${i}/${j}`).to.equal(false);
          }
        }
      });
    });
  });

  describe("an unstarted child of an unstarted parent", () => {
    it("offers no repoint", () => {
      cy.get('[data-testid="work-item-row-n20"]').should("exist");
      cy.get('[data-testid="work-item-repoint-n20"]').should("not.exist");
    });

    it("shows its plain start action, not an alarm", () => {
      cy.get('[data-testid="work-item-start-session-n20"]').should("exist");
      cy.get('[data-testid="work-item-start-session-blocked-icon-n20"]').should("not.exist");
      cy.get('[data-testid="work-item-start-warning-n20"]').should("not.exist");
    });

    it("explains the wait in a popover that opens on click and closes again", () => {
      cy.get('[data-testid="work-item-start-waiting-popover-n20"]').should("not.exist");
      cy.get('[data-testid="work-item-start-waiting-n20"]').click();
      cy.get('[data-testid="work-item-start-waiting-popover-n20"]')
        .should("be.visible")
        .and("contain.text", PARENT_TITLE);
      cy.get("body").type("{esc}");
      cy.get('[data-testid="work-item-start-waiting-popover-n20"]').should("not.exist");
    });

    it("does not cover the row's title when the popover is open", () => {
      cy.get('[data-testid="work-item-start-waiting-n20"]').click();
      cy.get('[data-testid="work-item-start-waiting-popover-n20"]').then(($popover) => {
        cy.get('[data-testid="work-item-toggle-n20"]').then(($title) => {
          expect(intersects(rect($popover), rect($title))).to.equal(false);
        });
      });
    });
  });

  describe("an unstarted root", () => {
    it("offers no repoint either", () => {
      cy.get('[data-testid="work-item-repoint-n19"]').should("not.exist");
    });
  });

  describe("the dependency bracket", () => {
    it("spans the parent and child rows vertically once rows change height", () => {
      cy.get('[data-testid="work-item-row-n19"]').then(($parent) => {
        cy.get('[data-testid="work-item-row-n20"]').then(($child) => {
          cy.get('[data-testid="work-item-connector-n19-n20"]').then(($bracket) => {
            const b = rect($bracket);
            const p = rect($parent);
            const c = rect($child);
            expect(b.top, "bracket starts inside the parent row").to.be.within(p.top, p.bottom);
            expect(b.bottom, "bracket ends inside the child row").to.be.within(c.top, c.bottom);
          });
        });
      });
    });
  });
});
