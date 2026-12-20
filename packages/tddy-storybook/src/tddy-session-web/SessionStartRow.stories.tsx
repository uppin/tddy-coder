import type { Meta, StoryObj } from "@storybook/react";
import { SessionStartRow, type SessionStart } from "tddy-session-web";

/**
 * A session's start as the session list shows it (`#start-tab` 4/8): running with its latest
 * progress line, failed or cancelled with a dismiss control, and Ready once its session exists.
 */

function aStart(overrides: Partial<SessionStart>): SessionStart {
  return {
    taskId: "task-1",
    daemonInstanceId: "host-a",
    projectId: "widgets",
    label: "Fix the flaky test",
    state: "running",
    latestLine: "Cloning repository…",
    error: "",
    sessionId: "",
    startedUnixMs: 1_797_000_000_000,
    ...overrides,
  };
}

const meta: Meta<typeof SessionStartRow> = {
  title: "tddy-session-web/SessionStartRow",
  component: SessionStartRow,
  decorators: [
    (Story) => (
      <div style={{ width: 340, padding: 12 }}>
        <Story />
      </div>
    ),
  ],
};

export default meta;

type Story = StoryObj<typeof SessionStartRow>;

export const Running: Story = {
  args: { start: aStart({}), onDismiss: () => undefined },
};

export const Failed: Story = {
  args: {
    start: aStart({ state: "failed", error: "repository not found", latestLine: "Start failed: repository not found" }),
    onDismiss: () => undefined,
  },
};

export const Cancelled: Story = {
  args: {
    start: aStart({ state: "cancelled", latestLine: "Start cancelled" }),
    onDismiss: () => undefined,
  },
};

export const Ready: Story = {
  args: {
    start: aStart({ state: "succeeded", sessionId: "s-9", latestLine: "Session started" }),
    onDismiss: () => undefined,
  },
};
