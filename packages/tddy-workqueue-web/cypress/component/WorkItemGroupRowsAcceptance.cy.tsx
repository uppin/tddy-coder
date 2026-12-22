/**
 * Acceptance (`#pr-groups` 2/5): the work-queue view shows a group item as one collapsed row with its
 * roll-up — phase, `merged/total`, summed checks, attention — and none of its members at the top
 * level; expanding it nests the members in group order (each stack bottom first, then the free PRs),
 * each a full row. A collapsed group costs no branch queries, and the expansion is remembered per
 * viewer.
 *
 * The queue arrives over `WatchWorkQueue` and the roll-up over `StreamWorkQueueStatus`, both from an
 * in-memory host; `QueryBranch` calls are recorded on the view's own host.
 *
 * PRD: docs/ft/coder/1-WIP/PRD-2026-12-03-work-item-group-rows.md
 */

import React from "react";
import { create } from "@bufbuild/protobuf";
import { createClient } from "@connectrpc/connect";
import { anInMemoryRpcBackend } from "tddy-connectrpc-testkit";
import {
  GroupAttentionViewSchema,
  GroupRollupViewSchema,
  QueryBranchResponseSchema,
  WorkItemStatusSchema,
  WorkQueueService,
  WorkQueueStatusViewSchema,
  type QueryBranchRequest,
  type WorkQueueStatusView,
} from "tddy-client-web/gen/work_queue_pb";
import { WorkQueueView } from "../../src";
import { prStackScreenPage } from "../support/pages/prStackScreenPage";
import { aPlannedNode, aWorkQueueJson, type WorkItemFixture } from "../support/rpc/prStackFixtures";
import { aWorkQueueWatchFeed } from "../support/rpc/workQueueWatchFeed";

const THE_QUEUE = { projectId: "proj-groups", queueId: "0190e000-0000-7000-8000-0000000000bb", daemonInstanceId: "" };
const TOKEN = "fake-token";
const byTestId = (id: string) => cy.get(`[data-testid="${id}"]`, { timeout: 6000 });

function aMember(itemId: string, number: number, displayOrder: number): WorkItemFixture {
  return aPlannedNode({
    itemId,
    title: `PR #${number}`,
    branch: `feat/automations-${number}`,
    memberOf: "g1",
    displayOrder,
    pr: { number, url: `https://github.com/acme/app/pull/${number}`, headBranch: `feat/automations-${number}` },
  });
}

/** `#automations` as a group: stack #1100 = #1096 under #1097, and #1099 free; plus a plain item. */
const PLAIN = aPlannedNode({ itemId: "n9", title: "An unrelated fix", displayOrder: 0 });
const GROUP = aPlannedNode({
  itemId: "g1",
  title: "#automations",
  displayOrder: 1,
  group: { stacks: [{ number: 1100, members: ["n1", "n2"] }], free: ["n4"] },
});
const MEMBERS = [aMember("n1", 1096, 2), aMember("n2", 1097, 3), aMember("n4", 1099, 4)];

function aStatusWith(attention: { itemId: string; reason: string }[]): WorkQueueStatusView {
  return create(WorkQueueStatusViewSchema, {
    items: [
      create(WorkItemStatusSchema, {
        itemId: "g1",
        group: create(GroupRollupViewSchema, {
          phase: "open",
          memberCount: 3,
          merged: 1,
          open: 2,
          checksRunning: 1,
          checksFailed: 1,
          checksSucceeded: 4,
          attention: attention.map((a) => create(GroupAttentionViewSchema, a)),
        }),
      }),
    ],
  });
}

/** The view on the queue, its status stream answering `status`; answers the branches it queried. */
function theViewOf(nodes: WorkItemFixture[], status: WorkQueueStatusView): string[] {
  const queried: string[] = [];
  const feed = aWorkQueueWatchFeed();
  feed.onSubscribe((subscription) => subscription.send(2, aWorkQueueJson(1, nodes, 2)));
  const holdingHost = anInMemoryRpcBackend().implement(WorkQueueService, {
    watchWorkQueue: feed.impl,
    async *streamWorkQueueStatus() {
      yield status;
      await new Promise<never>(() => undefined);
    },
  });
  const viewHost = anInMemoryRpcBackend().implement(WorkQueueService, {
    queryBranch: (request: QueryBranchRequest) => {
      queried.push(request.branch);
      return create(QueryBranchResponseSchema, {});
    },
  });
  cy.mountWithClients(
    <WorkQueueView
      onChildStartHandedOff={() => undefined}
      address={THE_QUEUE}
      workQueueClient={createClient(WorkQueueService, viewHost.transport())}
      watchClient={createClient(WorkQueueService, holdingHost.transport())}
      sessionToken={TOKEN}
    />,
    viewHost,
  );
  return queried;
}

beforeEach(() => {
  cy.viewport(1280, 900);
  cy.clearLocalStorage();
});

it("shows a group as one collapsed row with its rollup and no member rows", () => {
  // Given / When
  theViewOf([PLAIN, GROUP, ...MEMBERS], aStatusWith([]));

  // Then — the queue rendered (the plain item is there), and the group is one row
  prStackScreenPage.workItemRow("n9").should("exist");
  byTestId("work-item-group-row-g1").should("contain.text", "#automations");
  byTestId("work-item-group-phase-g1").should("have.attr", "data-phase", "open");
  byTestId("work-item-group-count-g1").should("have.text", "1/3 merged");
  byTestId("work-item-group-checks-g1").should("contain.text", "1").and("contain.text", "4");
  prStackScreenPage.workItemRowNodeIds().should("deep.equal", ["n9"]);
});

it("expands a group into its members, stacks bottom first then free PRs", () => {
  // Given
  theViewOf([PLAIN, GROUP, ...MEMBERS], aStatusWith([]));

  // When
  byTestId("work-item-group-toggle-g1").click();

  // Then
  byTestId("work-item-group-section-g1-0").should("have.attr", "data-kind", "stack").and("contain.text", "stack #1100");
  byTestId("work-item-group-section-g1-1").should("have.attr", "data-kind", "free").and("contain.text", "free PRs");
  prStackScreenPage.workItemRowNodeIds().should("deep.equal", ["n9", "n1", "n2", "n4"]);
});

it("marks a group whose member needs attention with the count and reasons", () => {
  // Given / When
  theViewOf(
    [PLAIN, GROUP, ...MEMBERS],
    aStatusWith([
      { itemId: "n2", reason: "checks-failed" },
      { itemId: "n4", reason: "conflicts" },
    ]),
  );

  // Then
  byTestId("work-item-group-attention-g1")
    .should("contain.text", "2")
    .and("have.attr", "title")
    .and("match", /n2.*checks-failed/)
    .and("match", /n4.*conflicts/);
});

it("issues no branch queries for the members of a collapsed group", () => {
  // Given
  const queried = theViewOf([PLAIN, GROUP, ...MEMBERS], aStatusWith([]));
  byTestId("work-item-group-row-g1").should("exist");

  // When — the first poll round has run
  cy.wait(1500);

  // Then
  cy.wrap(queried).should((branches) => {
    expect(branches.filter((b) => b.startsWith("feat/automations-")), "no member branch").to.deep.equal([]);
  });
});

it("remembers a group's expansion across a remount and renders without storage", () => {
  // Given — expanded once
  theViewOf([PLAIN, GROUP, ...MEMBERS], aStatusWith([]));
  byTestId("work-item-group-toggle-g1").click();
  prStackScreenPage.workItemRow("n1").should("exist");

  // When — the view is mounted again
  theViewOf([PLAIN, GROUP, ...MEMBERS], aStatusWith([]));

  // Then — still expanded
  prStackScreenPage.workItemRow("n1").should("exist");

  // And — with storage refusing every access, the view still renders, collapsed
  cy.window().then((win) => {
    cy.stub(win.localStorage, "getItem").throws(new Error("blocked"));
    cy.stub(win.localStorage, "setItem").throws(new Error("blocked"));
  });
  theViewOf([PLAIN, GROUP, ...MEMBERS], aStatusWith([]));
  byTestId("work-item-group-row-g1").should("exist");
});
