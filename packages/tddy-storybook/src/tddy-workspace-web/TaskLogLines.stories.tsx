import type { Meta, StoryObj } from "@storybook/react";
import type { ReactElement } from "react";
import { TaskStatusProto } from "tddy-client-web/gen/tasks_pb";
import { TaskLogLines, type TaskLogLineView, type TaskLogStream } from "tddy-workspace-web";

// A task's line log: a Coder workspace start streaming its build log, finished, failed, empty and
// long. The connected `TaskLogView` feeds this from `ReadTaskOutput` / `WatchTask`.
// Changeset: docs/dev/1-WIP/2026-12-04-host-roster-task-output-view.md

function line(offset: number, text: string, stream: TaskLogStream = "stdout"): TaskLogLineView {
  return { offset: BigInt(offset), unixMs: 1_796_000_000_000n + BigInt(offset) * 900n, stream, text };
}

const coderStart = [
  line(0, "Starting workspace ada/devbox…", "info"),
  line(1, "==> ⧗ Queued"),
  line(2, "==> ✔ Queued [12ms]"),
  line(3, "==> ⧗ Running"),
  line(4, "Terraform 1.9.8"),
  line(5, "coder_agent.main: Plan to create"),
  line(6, "docker_container.workspace[0]: Creating..."),
];

function inABox(Story: () => ReactElement) {
  return (
    <div style={{ height: 280, width: 640, display: "flex", flexDirection: "column", border: "1px solid #ccc" }}>
      <Story />
    </div>
  );
}

const meta: Meta<typeof TaskLogLines> = {
  title: "components/tasks/TaskLogLines",
  component: TaskLogLines,
  decorators: [inABox],
  args: {
    lines: coderStart,
    hasEarlier: false,
    onLoadEarlier: () => {},
    status: TaskStatusProto.TASK_STATUS_RUNNING,
    following: true,
    onFollowingChange: () => {},
  },
};

export default meta;

type Story = StoryObj<typeof TaskLogLines>;

export const Running: Story = {};

export const FinishedOk: Story = {
  args: {
    lines: [...coderStart, line(7, "==> ✔ Running [41s]"), line(8, "Workspace ada/devbox is running")],
    status: TaskStatusProto.TASK_STATUS_COMPLETED,
    exitCode: 0,
  },
};

export const FailedWithStderr: Story = {
  args: {
    lines: [
      ...coderStart,
      line(7, "error: workspace build failed: quota exceeded for template \"devbox\"", "stderr"),
    ],
    status: TaskStatusProto.TASK_STATUS_FAILED,
    errorMessage: "coder exited with status 1",
  },
};

export const Empty: Story = { args: { lines: [] } };

export const LongLogScrolledAway: Story = {
  args: {
    lines: Array.from({ length: 200 }, (_, n) => line(4_800 + n, `apt-get: unpacking package ${n}…`)),
    hasEarlier: true,
    following: false,
  },
};
