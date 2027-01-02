/**
 * Acceptance (`#queue-truth` 6/12): an item whose needs are met but which a limit holds back reads
 * *held* with the reason, Start's warning names it while Start still works, a released hold leaves
 * the row, and the owner sets the limits from the queue's toolbar.
 *
 * Feature: docs/ft/coder/1-WIP/PRD-2027-01-01-queue-truth-readiness-limits.md
 */

import React from "react";
import { createClient } from "@connectrpc/connect";
import { anInMemoryRpcBackend } from "tddy-connectrpc-testkit";
import { WorkQueueService } from "tddy-client-web/gen/work_queue_pb";
import { WorkQueueToolbar, WorkQueueView } from "../../src";
import { aPlannedNode, aWorkQueueJson, type WorkItemFixture } from "../support/rpc/prStackFixtures";
import { aWorkQueueWatchFeed, type WorkQueueWatchFeed } from "../support/rpc/workQueueWatchFeed";

const THE_QUEUE = { projectId: "proj-holds", queueId: "0190f000-0000-7000-8000-0000000000bb", daemonInstanceId: "" };

const CI_SLOTS_HOLD = {
  key: "limits.ci_slots",
  text: "held: CI slots 2/2",
  tone: "info",
  source: "readiness-holds",
  since_unix_ms: 1_798_800_000_000,
};

const THE_ITEM = (signals: WorkItemFixture["signals"]): WorkItemFixture => ({
  ...aPlannedNode({ itemId: "n3", title: "The third item", displayOrder: 0 }),
  signals,
});

function theViewWatching(): WorkQueueWatchFeed {
  const feed = aWorkQueueWatchFeed();
  const viewHost = anInMemoryRpcBackend();
  const holdingHost = anInMemoryRpcBackend().implement(WorkQueueService, { watchWorkQueue: feed.impl });
  cy.mountWithClients(
    <WorkQueueView
      onChildStartHandedOff={() => undefined}
      address={THE_QUEUE}
      workQueueClient={createClient(WorkQueueService, viewHost.transport())}
      watchClient={createClient(WorkQueueService, holdingHost.transport())}
      sessionToken="fake-token"
    />,
    viewHost,
  );
  return feed;
}

const byTestId = (id: string) => cy.get(`[data-testid="${id}"]`, { timeout: 5000 });

beforeEach(() => {
  cy.viewport(1280, 800);
});

it("a held item's Start warns with the hold, and Start still works", () => {
  // When — the queue arrives with n3 held on the CI slots
  const feed = theViewWatching();
  feed.onSubscribe((subscription) => subscription.send(5, aWorkQueueJson(1, [THE_ITEM([CI_SLOTS_HOLD])], 5)));

  // Then — the readiness text and Start's warning name the hold; Start is marked, not disabled
  byTestId("work-item-signal-n3-limits.ci_slots").should("contain.text", "held: CI slots 2/2");
  byTestId("work-item-start-warning-n3").should("contain.text", "held: CI slots 2/2");
  byTestId("work-item-start-session-n3")
    .should("have.attr", "title")
    .and("contain", "held: CI slots 2/2");
  byTestId("work-item-start-session-n3").should("not.be.disabled");
});

it("a released hold leaves the row", () => {
  // Given
  const feed = theViewWatching();
  feed.onSubscribe((subscription) => subscription.send(5, aWorkQueueJson(1, [THE_ITEM([CI_SLOTS_HOLD])], 5)));
  byTestId("work-item-start-warning-n3").should("exist");

  // When — the daemon clears it at revision 6
  cy.then(() => feed.subscriptions[0].send(6, aWorkQueueJson(1, [THE_ITEM([])], 6)));

  // Then
  cy.get('[data-testid="work-item-start-warning-n3"]').should("not.exist");
  cy.get('[data-testid="work-item-signal-n3-limits.ci_slots"]').should("not.exist");
});

it("the owner sets the queue's limits from the toolbar, empty meaning no limit", () => {
  // Given — a queue with one limit set
  const onSave = cy.stub().resolves(undefined).as("save");
  cy.mount(<WorkQueueToolbar onNewTask={() => undefined} limits={{ limits: { ciSlots: 2 }, onSave }} />);
  byTestId("work-queue-limits").click();
  byTestId("work-queue-limits-ci-slots").should("have.value", "2");

  // When — the lane cap and a 15 GiB disk floor are added, and the CI slots emptied
  byTestId("work-queue-limits-lane-cap").type("3");
  byTestId("work-queue-limits-disk-floor-gib").type("15");
  byTestId("work-queue-limits-ci-slots").clear();
  byTestId("work-queue-limits-save").click();

  // Then — the whole set is sent
  cy.get("@save").should("have.been.calledOnceWith", { laneCap: 3, diskFloorBytes: 15 * 1024 ** 3 });
});
