/**
 * Acceptance: no work-queue row content renders beyond the row (or the panel), however many status
 * chips a row carries or however long a base-branch name is, and a title keeps a readable width.
 * Base sync is a text-free icon (the design's linearity vocabulary) with the full text in its tooltip,
 * "unavailable" is one compact "?" per row, and a row stays one line.
 */

import React from "react";
import { WorkItemList } from "../../src";
import { LandPropagateContext } from "../../src/landPropagate";
import type { WorkItem } from "../../src";

const LONG_BASE = "origin/plan/target-session-reconnect";
const PANEL_WIDTH = 420;
const MIN_TITLE_WIDTH = 100;

function node(itemId: string, title: string, overrides: Partial<WorkItem> = {}): WorkItem {
  return {
    itemId, title, description: "", branchSuggestion: null, branch: `feat/${itemId}`, sessionId: null,
    parents: [], prStatus: null, childState: null, childRecipe: "tdd", internalStatus: null,
    displayOrder: null, pr: null, linkedSessions: [], labels: [], badges: [], files: [], ...overrides,
  };
}

const READY = { kind: "ready-to-merge", note: null } as never;
const NODES = [
  node("a", "fix(agent-launch): make the tmux stand-ins win on macOS", { internalStatus: READY, displayOrder: 0 }),
  node("b", "fix(daemon): a long title for a row that has three chips", { internalStatus: READY, displayOrder: 1 }),
  node("c", "target-session-reconnect: TmuxLocation port", { displayOrder: 2 }),
  node("d", "Investigate: terminal input refused", { displayOrder: 3 }),
];

const RESOLUTIONS = {
  "feat/a": { pr: { unavailable: false }, baseSync: { baseBranch: "origin/master", behindCount: 0, hasConflicts: false, unavailable: false } },
  "feat/b": {
    pr: { exists: false, unavailable: true, unavailableReason: "no GitHub credential" },
    baseSync: { baseBranch: "origin/master", behindCount: 0, hasConflicts: true, conflictedPaths: ["x.rs"], unavailable: false },
  },
  "feat/c": {
    pr: { exists: false, unavailable: true, unavailableReason: "no GitHub credential" },
    baseSync: { baseBranch: LONG_BASE, behindCount: 9, hasConflicts: false, unavailable: false },
  },
  "feat/d": {
    pr: { exists: false, unavailable: true, unavailableReason: "no GitHub credential" },
    baseSync: { baseBranch: "origin/master", behindCount: 0, hasConflicts: false, unavailable: true, unavailableReason: "base unreadable" },
  },
} as never;

function mountPanel() {
  cy.mount(
    <LandPropagateContext.Provider value={{ propagate: () => undefined, refusals: {}, propagating: new Set() }}>
      <div data-testid="panel" style={{ width: PANEL_WIDTH }}>
        <WorkItemList nodes={NODES} onStartSession={() => undefined} startingNodeId={null} branchResolutionByBranch={RESOLUTIONS} />
      </div>
    </LandPropagateContext.Provider>,
  );
}

describe("work queue row overflow", () => {
  beforeEach(mountPanel);

  it("renders nothing beyond the panel's right edge", () => {
    cy.get('[data-testid="panel"]').then(($panel) => {
      const limit = $panel[0].getBoundingClientRect().right;
      cy.get('[data-testid^="work-item-row-"] *').each(($el) => {
        const r = $el[0].getBoundingClientRect();
        if (r.width === 0) return;
        expect(r.right, `${$el[0].tagName} ${$el.text().slice(0, 30)}`).to.be.at.most(limit + 1);
      });
    });
  });

  it("keeps the title readable on every row", () => {
    cy.get('[data-testid^="work-item-toggle-"]').each(($t) => {
      expect($t[0].getBoundingClientRect().width).to.be.at.least(MIN_TITLE_WIDTH);
    });
  });

  it("states base sync as a count badge or icon, never a text chip, with the full text in the tooltip", () => {
    cy.get('[data-testid="work-item-base-conflicts-b"]').should("have.text", "!")
      .and("have.attr", "title").and("include", "origin/master");
    cy.get('[data-testid="work-item-base-behind-c"]').should("have.text", "9")
      .and("have.attr", "title").and("include", LONG_BASE).and("include", "9");
    cy.get('[data-testid="work-item-base-in-sync-a"]').should("have.text", "")
      .and("have.attr", "aria-label").and("include", "in sync");
  });

  it("collapses PR status unavailable into a compact indicator", () => {
    cy.get('[data-testid="work-item-pr-unavailable-b"]').should("have.text", "")
      .and("have.attr", "title").and("include", "no GitHub credential");
  });

  it("shows one question mark per row, however many lookups were unavailable", () => {
    cy.get('[data-testid="work-item-row-d"]').find('[aria-label$="unavailable"]').should("have.length", 1)
      .and("have.attr", "title").and("include", "no GitHub credential").and("include", "base unreadable");
  });

  it("keeps every row on one line, Propagate included", () => {
    cy.get('[data-testid^="work-item-row-"]').each(($row) => {
      expect($row[0].getBoundingClientRect().height).to.be.at.most(48);
    });
  });

  it("shows at most two status chips per row", () => {
    cy.get('[data-testid="work-item-row-b"]').find('[data-chip="status"]').should("have.length.at.most", 2);
  });
});
