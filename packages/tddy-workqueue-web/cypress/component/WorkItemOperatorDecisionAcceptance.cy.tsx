/**
 * Acceptance (`#queue-truth` 9/12): an item whose owner asked the operator a question shows it with
 * its options, the recommended one marked; choosing one sends `AnswerWorkItemQuestion`, and the row
 * leaves the waiting state on the next snapshot.
 *
 * Feature: docs/ft/coder/pr-stacking.md (Waiting on the operator)
 */

import React from "react";
import { create } from "@bufbuild/protobuf";
import { createClient } from "@connectrpc/connect";
import { anInMemoryRpcBackend, type InMemoryRpcBackend } from "tddy-connectrpc-testkit";
import { WorkQueueService } from "tddy-client-web/gen/work_queue_pb";
import { WorkQueueView } from "../../src";
import { aPlannedNode, aWorkQueueJson, type WorkItemFixture } from "../support/rpc/prStackFixtures";
import { aWorkQueueWatchFeed, type WorkQueueWatchFeed } from "../support/rpc/workQueueWatchFeed";

const THE_QUEUE = { projectId: "proj-decisions", queueId: "0190f000-0000-7000-8000-0000000000cc", daemonInstanceId: "" };

const WAITING = {
  key: "operator.waiting",
  text: "waiting on you: Squash or merge?",
  tone: "warning",
  source: "operator-decisions",
  since_unix_ms: 1_798_800_000_000,
};

const THE_ITEM = (waiting: boolean): WorkItemFixture => ({
  ...aPlannedNode({ itemId: "n9", title: "The ninth item", displayOrder: 0 }),
  ...(waiting
    ? {
        signals: [WAITING],
        operator_question: {
          question: "Squash or merge?",
          options: [
            { id: "squash", label: "Squash", detail: "one commit per PR" },
            { id: "merge", label: "Merge commits" },
          ],
          recommendation: "squash",
          rationale: "One commit per PR keeps master bisectable.",
          asked_by: "orchestrator",
        },
      }
    : {}),
});

function theViewWatching(): { feed: WorkQueueWatchFeed; viewHost: InMemoryRpcBackend } {
  const feed = aWorkQueueWatchFeed();
  const viewHost = anInMemoryRpcBackend().onUnary(WorkQueueService.method.answerWorkItemQuestion, () =>
    create(WorkQueueService.method.answerWorkItemQuestion.output, {
      workQueueJson: aWorkQueueJson(1, [THE_ITEM(false)], 6),
      mirrored: true,
    }),
  );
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
  return { feed, viewHost };
}

const byTestId = (id: string) => cy.get(`[data-testid="${id}"]`, { timeout: 5000 });

beforeEach(() => {
  cy.viewport(1280, 800);
});

it("the operator answers a waiting item from the queue view", () => {
  // Given — the queue arrives with n9 waiting on a question, and an answer that is recorded
  const { feed, viewHost } = theViewWatching();
  feed.onSubscribe((subscription) => subscription.send(5, aWorkQueueJson(1, [THE_ITEM(true)], 5)));

  // Then — the question is shown, the recommended option marked and the item flagged waiting
  byTestId("work-item-signal-n9-operator.waiting").should("contain.text", "waiting on you");
  byTestId("work-item-operator-question-n9").should("contain.text", "Squash or merge?");
  byTestId("work-item-operator-question-n9").should("contain.text", "One commit per PR keeps master bisectable.");
  byTestId("work-item-operator-option-n9-squash").should("have.attr", "data-recommended", "true");
  byTestId("work-item-operator-option-n9-merge").should("not.have.attr", "data-recommended");

  // When — the operator chooses the recommended option
  byTestId("work-item-operator-option-n9-squash").click();

  // Then — the answer was sent, and the row leaves the waiting state
  cy.wrap(viewHost).should((host) => {
    const calls = host.callsTo(WorkQueueService.method.answerWorkItemQuestion);
    expect(calls).to.have.length(1);
    expect(calls[0]).to.include({ itemId: "n9", optionId: "squash" });
  });
  cy.get('[data-testid="work-item-operator-question-n9"]').should("not.exist");
  cy.get('[data-testid="work-item-signal-n9-operator.waiting"]').should("not.exist");
});
