/**
 * Acceptance: the Work Queue pane's top bar holds Hosts, pending waits and Automations on one line —
 * the host counts (active, stopped, and a yellow indicator while one is starting), and each section
 * opens in a popover on hover and on tap.
 */

import React from "react";
import { WorkQueueStatusBar, type RosterHostRowView } from "../../src";

const byTestId = (id: string) => cy.get(`[data-testid="${id}"]`, { timeout: 5000 });

const NOW = 1_790_000_600_000;
const NO_OPS = { start: false, stop: false, setShutdown: false, extendShutdown: false, cancelShutdown: false };

function host(hostId: string, overrides: Partial<RosterHostRowView> = {}): RosterHostRowView {
  return {
    hostId,
    label: hostId,
    kind: "daemon",
    manual: true,
    viaSessionIds: [],
    reachable: true,
    unreachableReason: "",
    power: "unknown",
    shutdownAtUnixMs: null,
    operations: NO_OPS,
    runningTask: null,
    disk: null,
    diskNeedsNewerDaemon: false,
    ...overrides,
  };
}

function mountingBar(hosts: RosterHostRowView[]) {
  const noop = () => undefined;
  cy.mount(
    <WorkQueueStatusBar
      hosts={{
        hosts,
        candidates: [],
        nowUnixMs: NOW,
        error: null,
        onAdd: noop,
        onRemove: noop,
        onStart: noop,
        onStop: noop,
        onExtend: noop,
        onCancelShutdown: noop,
        renderTaskOutput: () => null,
      }}
      automations={{ automations: [], nowUnixMs: NOW, error: null }}
      waits={{
        waits: [
          {
            waitId: "s-1",
            ownerSessionId: "orch-1",
            watchIds: ["w-1"],
            sessionIds: [],
            kinds: ["question"],
            startedAtUnixMs: NOW - 60_000,
            deadlineUnixMs: NOW + 60_000,
          },
        ],
        nowUnixMs: NOW,
        onCancel: noop,
      }}
    />,
  );
}

it("the bar counts active and stopped hosts on one line", () => {
  mountingBar([host("a"), host("b", { power: "running" }), host("c", { power: "stopped" })]);
  byTestId("work-queue-bar-hosts-active").should("have.text", "2 active");
  byTestId("work-queue-bar-hosts-stopped").should("have.text", "1 stopped");
  byTestId("work-queue-bar-hosts-starting-indicator").should("not.exist");
  byTestId("hosts-roster").should("not.exist");
});

it("a starting host lights the yellow indicator", () => {
  mountingBar([host("a"), host("b", { power: "starting" })]);
  byTestId("work-queue-bar-hosts-starting-indicator").should("be.visible");
});

it("hovering the hosts summary opens the roster, and leaving closes it", () => {
  mountingBar([host("laptop-01")]);
  byTestId("work-queue-bar-hosts").trigger("pointerover", { pointerType: "mouse" });
  byTestId("work-queue-bar-hosts-popover").within(() => byTestId("hosts-roster").should("contain.text", "laptop-01"));
  byTestId("work-queue-bar-hosts").trigger("pointerout", { pointerType: "mouse", relatedTarget: document.body });
  byTestId("work-queue-bar-hosts-popover").should("not.exist");
});

it("tapping the hosts summary pins the roster open until tapped again", () => {
  mountingBar([host("laptop-01")]);
  byTestId("work-queue-bar-hosts").click();
  byTestId("work-queue-bar-hosts-popover").should("be.visible");
  byTestId("work-queue-bar-hosts").trigger("pointerout", { pointerType: "mouse", relatedTarget: document.body });
  byTestId("work-queue-bar-hosts-popover").should("be.visible");
  byTestId("work-queue-bar-hosts").click();
  byTestId("work-queue-bar-hosts-popover").should("not.exist");
});

it("the waits and automations icons open their sections", () => {
  mountingBar([host("a")]);
  byTestId("work-queue-bar-waits").should("contain.text", "1").click();
  byTestId("work-queue-bar-waits-popover").within(() => byTestId("pending-wait-s-1").should("exist"));
  byTestId("work-queue-bar-waits").click();
  byTestId("work-queue-bar-automations").click();
  byTestId("work-queue-bar-automations-popover").within(() => byTestId("automations-empty").should("exist"));
});
