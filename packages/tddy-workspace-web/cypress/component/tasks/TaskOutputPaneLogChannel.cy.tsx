/**
 * The Tasks screen shows a log channel in the line-log view and a PTY channel in the terminal view.
 *
 * Feature: docs/ft/web/1-WIP/PRD-2026-12-04-host-roster-task-output-view.md
 */

import React from "react";
import { anAuthDouble } from "tddy-client-web/testkit";
import { ChannelKindProto, TaskStatusProto } from "tddy-client-web/gen/tasks_pb";
import { TasksScreen } from "../../../src/tasks/TasksScreen";
import {
  aTaskInfo,
  aTaskLogBackend,
  aTaskServiceBackend,
  logLines,
  snapshotTaskAdded,
} from "../../support/rpc/taskRpcs";
import { tasksDrawerPage } from "../../support/pages/tasksDrawerPage";

const LOG_TASK = aTaskInfo({
  taskId: "task-host-stop-00000-0000-000000000002",
  kind: "host_stop",
  status: TaskStatusProto.TASK_STATUS_RUNNING,
  channels: [{ channelId: "log", name: "log", kind: ChannelKindProto.CHANNEL_KIND_LOG }],
});

const PTY_TASK = aTaskInfo({
  taskId: "task-shell-000000-0000-0000-000000000003",
  kind: "shell",
  status: TaskStatusProto.TASK_STATUS_RUNNING,
  channels: [{ channelId: "0", name: "pty", kind: ChannelKindProto.CHANNEL_KIND_PTY }],
});

const mountTasks = (backend: Parameters<typeof cy.mountWithClients>[1]) =>
  cy.mountWithClients(<TasksScreen />, backend, { auth: anAuthDouble({ sessionToken: "fake-token" }) });

describe("TaskOutputPane — the view follows the channel kind", () => {
  it("shows the log view for a log channel", () => {
    // Given
    const backend = aTaskLogBackend(LOG_TASK, logLines(3));

    // When
    mountTasks(backend);
    tasksDrawerPage.drawerItem(LOG_TASK.taskId).click();

    // Then
    cy.get('[data-testid="task-log-view"]', { timeout: 5000 }).should("exist");
    cy.get('[data-testid="task-log-line-2"]', { timeout: 5000 }).should("contain.text", "line 2");
  });

  it("shows the terminal view for a pty channel", () => {
    // Given
    const backend = aTaskServiceBackend({
      watchTaskListEvents: [snapshotTaskAdded(PTY_TASK)],
      watchTaskOutput: "$ whoami\n",
    });

    // When
    mountTasks(backend);
    tasksDrawerPage.drawerItem(PTY_TASK.taskId).click();

    // Then
    tasksDrawerPage.channelOutput(PTY_TASK.taskId, "0").should("contain.text", "whoami");
    cy.get('[data-testid="task-log-view"]').should("not.exist");
  });
});
