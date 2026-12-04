/**
 * A task's line log in the web: opens at the tail and follows new lines, loads earlier pages,
 * marks stderr, shows the end state, and stops / resumes following.
 *
 * `TaskService` is answered by an in-memory scripted log (`aTaskLogBackend`); no daemon.
 *
 * Feature: docs/ft/web/1-WIP/PRD-2026-12-04-host-roster-task-output-view.md
 */

import React from "react";
import { anAuthDouble } from "tddy-client-web/testkit";
import { ChannelKindProto, LogStreamProto, TaskStatusProto } from "tddy-client-web/gen/tasks_pb";
import { TaskLogView } from "../../../src/tasks/TaskLogView";
import { aLogLine, aTaskInfo, aTaskLogBackend, logLines } from "../../support/rpc/taskRpcs";

const HOST_START = aTaskInfo({
  taskId: "task-host-start-0000-0000-000000000001",
  kind: "host_start",
  status: TaskStatusProto.TASK_STATUS_RUNNING,
  channels: [{ channelId: "log", name: "log", kind: ChannelKindProto.CHANNEL_KIND_LOG }],
});

const taskLog = {
  view: () => cy.get('[data-testid="task-log-view"]', { timeout: 5000 }),
  line: (offset: number) => cy.get(`[data-testid="task-log-line-${offset}"]`, { timeout: 5000 }),
  noLine: (offset: number) => cy.get(`[data-testid="task-log-line-${offset}"]`).should("not.exist"),
  loadEarlier: () => cy.get('[data-testid="task-log-load-earlier"]', { timeout: 5000 }),
  jumpToLatest: () => cy.get('[data-testid="task-log-jump-latest"]', { timeout: 5000 }),
  endState: () => cy.get('[data-testid="task-log-end-state"]', { timeout: 5000 }),
};

function mountTheLogOf(backend: ReturnType<typeof aTaskLogBackend>, pageSize: number) {
  cy.mountWithClients(
    <div style={{ height: 160, display: "flex", flexDirection: "column" }}>
      <TaskLogView taskId={HOST_START.taskId} pageSize={pageSize} />
    </div>,
    backend,
    { auth: anAuthDouble({ sessionToken: "fake-token" }) },
  );
}

describe("TaskLogView — a task's line log, followed live", () => {
  it("opens a running task at its last lines and then shows each new line as it arrives", () => {
    // Given — ten lines so far
    const backend = aTaskLogBackend(HOST_START, logLines(10));

    // When
    mountTheLogOf(backend, 3);

    // Then — the last page shows, older lines do not
    taskLog.line(7).should("contain.text", "line 7");
    taskLog.line(9).should("contain.text", "line 9");
    taskLog.noLine(6);

    // When — a new line is written
    cy.then(() => backend.log.append("Workspace is running"));

    // Then
    taskLog.line(10).should("contain.text", "Workspace is running");
  });

  it("loads the previous page above the first line when Load earlier is pressed", () => {
    // Given
    const backend = aTaskLogBackend(HOST_START, logLines(10));
    mountTheLogOf(backend, 3);
    taskLog.line(7).should("exist");

    // When
    taskLog.loadEarlier().click();

    // Then — lines 4–6 are added above, the tail stays
    taskLog.line(4).should("contain.text", "line 4");
    taskLog.line(6).should("exist");
    taskLog.line(9).should("exist");
    cy.wrap(backend).should((b) => {
      const paged = b.log.readCalls.find((r) => r.fromOffset !== undefined);
      expect(paged?.fromOffset).to.equal(4n);
      expect(paged?.limit).to.equal(3);
    });
  });

  it("marks stderr lines apart from stdout lines", () => {
    // Given
    const backend = aTaskLogBackend(HOST_START, [
      aLogLine(0, "Starting workspace"),
      aLogLine(1, "error: quota exceeded", LogStreamProto.LOG_STREAM_STDERR),
    ]);

    // When
    mountTheLogOf(backend, 50);

    // Then
    taskLog.line(0).should("have.attr", "data-stream", "stdout");
    taskLog.line(1).should("have.attr", "data-stream", "stderr");
  });

  it("shows exited 0 when the task completes", () => {
    // Given
    const backend = aTaskLogBackend(HOST_START, logLines(2));
    mountTheLogOf(backend, 50);
    taskLog.line(1).should("exist");

    // When
    cy.then(() => backend.log.finish(TaskStatusProto.TASK_STATUS_COMPLETED, 0));

    // Then
    taskLog.endState().should("contain.text", "exited 0");
  });

  it("shows the failure message when the task fails", () => {
    // Given
    const backend = aTaskLogBackend(HOST_START, logLines(2));
    mountTheLogOf(backend, 50);
    taskLog.line(1).should("exist");

    // When
    cy.then(() =>
      backend.log.finish(TaskStatusProto.TASK_STATUS_FAILED, 0, "coder exited with status 1"),
    );

    // Then
    taskLog.endState().should("contain.text", "failed: coder exited with status 1");
  });

  it("stops following when scrolled up and resumes on Jump to latest", () => {
    // Given — more lines than the 160px view shows
    const backend = aTaskLogBackend(HOST_START, logLines(60));
    mountTheLogOf(backend, 60);
    taskLog.line(59).should("exist");
    taskLog.jumpToLatest().should("not.exist");

    // When — the reader scrolls to the top
    taskLog.view().scrollTo("top");

    // Then
    taskLog.jumpToLatest().should("be.visible");

    // When — they jump back
    taskLog.jumpToLatest().click();

    // Then — following again: no jump control, and a new line is shown in view
    taskLog.jumpToLatest().should("not.exist");
    cy.then(() => backend.log.append("still booting"));
    taskLog.line(60).should("be.visible");
  });
});
