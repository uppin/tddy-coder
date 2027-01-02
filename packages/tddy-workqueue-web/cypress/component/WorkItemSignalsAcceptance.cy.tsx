/**
 * Acceptance (`#queue-truth` 1/12): a queue row shows the state tddy set on its item — its
 * **signals** — apart from the agent's badges and marked as tddy's, and a newer copy of the queue
 * that clears a signal removes it from the row without leaving the view.
 *
 * Feature: docs/ft/coder/1-WIP/PRD-2027-01-01-queue-truth-state-sync.md
 */

import React from "react";
import { createClient } from "@connectrpc/connect";
import { anInMemoryRpcBackend } from "tddy-connectrpc-testkit";
import { WorkQueueService } from "tddy-client-web/gen/work_queue_pb";
import { WorkQueueView } from "../../src";
import { aPlannedNode, aWorkQueueJson, type WorkItemFixture } from "../support/rpc/prStackFixtures";
import { aWorkQueueWatchFeed, type WorkQueueWatchFeed } from "../support/rpc/workQueueWatchFeed";

const THE_QUEUE = { projectId: "proj-signals", queueId: "0190f000-0000-7000-8000-0000000000aa", daemonInstanceId: "" };

const WAITING = {
  key: "session.lifecycle",
  text: "waiting on a permission prompt",
  tone: "warning",
  source: "session-lifecycle",
  since_unix_ms: 1_798_800_000_000,
};

const WORKER_ITEM = (signals: WorkItemFixture["signals"]): WorkItemFixture => ({
  ...aPlannedNode({ itemId: "n1", title: "The foundation", displayOrder: 0 }),
  badges: [{ key: "qa", text: "passed", tone: "success" }],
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

it("a queue row shows the signals tddy set, apart from the agent's badges", () => {
  // When — the queue arrives with a lifecycle signal on n1
  const feed = theViewWatching();
  feed.onSubscribe((subscription) => subscription.send(5, aWorkQueueJson(1, [WORKER_ITEM([WAITING])], 5)));

  // Then — the signal shows with its tone, marked as tddy's, and the agent's badge stays its own
  byTestId("work-item-signal-n1-session.lifecycle")
    .should("have.attr", "data-tone", "warning")
    .and("have.attr", "data-set-by", "tddy")
    .and("contain.text", "waiting on a permission prompt");
  byTestId("work-item-badge-n1-qa").should("contain.text", "passed").and("not.have.attr", "data-set-by");
});

it("a newer copy of the queue that clears a signal removes it from the row", () => {
  // Given — the row shows the waiting signal
  const feed = theViewWatching();
  feed.onSubscribe((subscription) => subscription.send(5, aWorkQueueJson(1, [WORKER_ITEM([WAITING])], 5)));
  byTestId("work-item-signal-n1-session.lifecycle").should("exist");

  // When — the daemon clears it at revision 6
  cy.then(() => feed.subscriptions[0].send(6, aWorkQueueJson(1, [WORKER_ITEM([])], 6)));

  // Then
  cy.get('[data-testid="work-item-signal-n1-session.lifecycle"]').should("not.exist");
  byTestId("work-item-badge-n1-qa").should("exist");
});
