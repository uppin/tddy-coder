/**
 * The Hosts section, props in and callbacks out: a Coder host's deadline with Extend and Cancel,
 * Start/Stop only when advertised, an unreachable host's reason, low disk with its age, the Add host
 * picker's candidates, Remove.
 *
 * Changeset: docs/dev/1-WIP/2026-12-04-host-roster-roster-web.md
 */

import React from "react";
import { HostsRosterSection, type AddableHostView, type RosterHostRowView } from "../../src";

const NOW = Date.UTC(2026, 11, 4, 16, 30);
const GIB = 1024 ** 3;
const DEVBOX = "laptop/coder/coder-3f1c9a52@coder.example.com/ada/devbox";
const BUILD_BOX = "laptop/ssh/build-box";
const UDOO = "mantas-udoo-ros";

const allOps = { start: true, stop: true, setShutdown: true, extendShutdown: true, cancelShutdown: true };
const noOps = { start: false, stop: false, setShutdown: false, extendShutdown: false, cancelShutdown: false };

function aHost(overrides: Partial<RosterHostRowView>): RosterHostRowView {
  return {
    hostId: DEVBOX,
    label: "devbox (work)",
    kind: "coder",
    manual: false,
    viaSessionIds: ["child-a1b2c3d4"],
    reachable: true,
    unreachableReason: "",
    power: "running",
    shutdownAtUnixMs: null,
    operations: allOps,
    runningTask: null,
    disk: { freeBytes: 412 * GIB, totalBytes: 1024 * GIB, low: false, observedUnixMs: NOW },
    diskNeedsNewerDaemon: false,
    ...overrides,
  };
}

function mountTheSection(hosts: RosterHostRowView[], candidates: AddableHostView[] = []) {
  const calls = {
    onAdd: cy.stub().as("onAdd"),
    onRemove: cy.stub().as("onRemove"),
    onStart: cy.stub().as("onStart"),
    onStop: cy.stub().as("onStop"),
    onExtend: cy.stub().as("onExtend"),
    onCancelShutdown: cy.stub().as("onCancelShutdown"),
  };
  cy.mount(
    <HostsRosterSection
      hosts={hosts}
      candidates={candidates}
      nowUnixMs={NOW}
      error={null}
      {...calls}
      renderTaskOutput={(task) => <pre data-testid="a-task-output">{task.taskId}</pre>}
    />,
  );
  return calls;
}

const row = (hostId: string, part = "") => cy.get(`[data-testid="hosts-roster-row-${hostId}${part}"]`, { timeout: 5000 });

beforeEach(() => {
  cy.viewport(1280, 800);
});

it("shows a coder host's deadline with extend and cancel and calls back with the chosen extension", () => {
  // Given — stops at :30, two hours from now
  const deadline = new Date(NOW + 2 * 60 * 60 * 1000);
  const hhmm = `${String(deadline.getHours()).padStart(2, "0")}:${String(deadline.getMinutes()).padStart(2, "0")}`;
  mountTheSection([aHost({ shutdownAtUnixMs: NOW + 2 * 60 * 60 * 1000 })]);

  // Then
  row(DEVBOX, "-shutdown").should("contain.text", hhmm).and("contain.text", "in 2 h");
  row(DEVBOX, "-cancel-shutdown").should("be.visible");

  // When
  row(DEVBOX, "-extend-4h").click();

  // Then
  cy.get("@onExtend").should("have.been.calledOnceWith", DEVBOX, 4 * 60 * 60 * 1000);
});

it("shows start and stop only when the host advertises them", () => {
  // Given — a stopped Coder host and an SSH host with no lifecycle
  mountTheSection([
    aHost({ power: "stopped" }),
    aHost({ hostId: BUILD_BOX, label: "build-box", kind: "ssh", operations: noOps, power: "unknown" }),
  ]);

  // Then
  row(DEVBOX, "-start").should("be.visible");
  row(DEVBOX, "-stop").should("not.exist");
  row(BUILD_BOX, "-start").should("not.exist");
  row(BUILD_BOX, "-stop").should("not.exist");

  // When
  row(DEVBOX, "-start").click();

  // Then
  cy.get("@onStart").should("have.been.calledOnceWith", DEVBOX);
});

it("shows an unreachable host with its reason", () => {
  // When
  mountTheSection([aHost({ reachable: false, unreachableReason: "did not answer within 15 s" })]);

  // Then
  row(DEVBOX, "-state").should("contain.text", "unreachable").and("contain.text", "did not answer within 15 s");
});

it("shows a daemon whose build predates the disk probe as reachable, asking for an update to see disk", () => {
  // Given — a daemon host that answers but cannot report disk until it is updated
  mountTheSection([
    aHost({
      hostId: UDOO,
      label: "mantas-udoo-ros (this daemon)",
      kind: "daemon",
      operations: noOps,
      power: "unknown",
      disk: null,
      diskNeedsNewerDaemon: true,
    }),
  ]);

  // Then — reachable, with the older-daemon wording at the disk's place, never unreachable
  row(UDOO, "-state").should("not.contain.text", "unreachable");
  row(UDOO, "-disk-older-daemon")
    .should("contain.text", "older daemon")
    .and("contain.text", "update it to see disk");
  row(UDOO, "-disk").should("not.exist");
});

it("marks low free disk and shows its age when stale", () => {
  // When — 12 GiB free, measured 45 minutes ago
  mountTheSection([aHost({ disk: { freeBytes: 12 * GIB, totalBytes: 100 * GIB, low: true, observedUnixMs: NOW - 45 * 60_000 } })]);

  // Then
  row(DEVBOX, "-disk")
    .should("have.attr", "data-low", "true")
    .and("contain.text", "12 GiB free of 100 GiB")
    .and("contain.text", "45 min ago");
});

it("lists only hosts not yet on the roster in the add picker", () => {
  // Given
  const calls = mountTheSection(
    [aHost({})],
    [{ hostId: "laptop/vm/ci-runner", label: "ci-runner", kind: "vm" }],
  );

  // When
  cy.get('[data-testid="hosts-roster-add"]').click();
  cy.get('[data-testid="hosts-roster-add-option-laptop/vm/ci-runner"]').click();

  // Then
  cy.get(`[data-testid="hosts-roster-add-option-${DEVBOX}"]`).should("not.exist");
  cy.wrap(calls.onAdd).should("have.been.calledOnceWith", "laptop/vm/ci-runner");
});

it("calls back to remove a row and shows a running task's output inline", () => {
  // Given — a start task is running
  mountTheSection([aHost({ power: "starting", runningTask: { taskId: "t-1", daemonInstanceId: "laptop", kind: "host_start" } })]);

  // Then
  row(DEVBOX, "-task-output").find('[data-testid="a-task-output"]').should("contain.text", "t-1");

  // When
  row(DEVBOX, "-remove").click();

  // Then
  cy.get("@onRemove").should("have.been.calledOnceWith", DEVBOX);
});
