import type { Meta, StoryObj } from "@storybook/react";
import { AutomationsSection, type AutomationView } from "tddy-workqueue-web";

/**
 * The Work queue pane's read-only Automations section (`#automations` 4/4): one row per automation
 * with its trigger and action as the daemon words them, when it runs next, what its last run did,
 * and a run waiting for its target to become idle. Editing stays with the orchestrator's tools.
 */

const NOW = 1_796_200_000_000;
const MINUTE = 60_000;

const MORNING_REVIEW: AutomationView = {
  automationId: "0196d1a1-0000-7000-8000-aabb00000901",
  name: "morning review",
  enabled: true,
  triggerSummary: "cron 0 9 * * 1-5",
  actionSummary: "send a turn to 01900000",
  targetSessionId: "01900000-0000-7000-8000-AABB00000901",
  createdBySessionId: "01900000-0000-7000-8000-AABB00000901",
  nextRunAtUnixMs: NOW + 4 * MINUTE,
  lastRun: { atUnixMs: NOW - 12 * MINUTE, outcome: "delivered", detail: "" },
  pending: null,
};

const STACK_STATUS: AutomationView = {
  automationId: "0196d1a1-0000-7000-8000-aabb00000903",
  name: "stack status",
  enabled: true,
  triggerSummary: "every 30 min",
  actionSummary: "post a message to 01900003",
  targetSessionId: "01900000-0000-7000-8000-AABB00000903",
  createdBySessionId: "01900000-0000-7000-8000-AABB00000901",
  nextRunAtUnixMs: NOW + 20 * MINUTE,
  lastRun: { atUnixMs: NOW - 10 * MINUTE, outcome: "skipped", detail: "target_stopped" },
  pending: {
    sinceUnixMs: NOW - 3 * MINUTE,
    waitingForSessionId: "01900000-0000-7000-8000-AABB00000903",
  },
};

const meta: Meta<typeof AutomationsSection> = {
  title: "WorkQueue/AutomationsSection",
  component: AutomationsSection,
  decorators: [
    (Story) => (
      <div style={{ width: 420 }}>
        <Story />
      </div>
    ),
  ],
};
export default meta;

type Story = StoryObj<typeof AutomationsSection>;

export const TwoAutomations: Story = {
  render: () => (
    <AutomationsSection automations={[MORNING_REVIEW, STACK_STATUS]} nowUnixMs={NOW} error={null} />
  ),
};

export const Disabled: Story = {
  render: () => (
    <AutomationsSection
      automations={[{ ...MORNING_REVIEW, enabled: false, nextRunAtUnixMs: null }]}
      nowUnixMs={NOW}
      error={null}
    />
  ),
};

export const NoAutomations: Story = {
  render: () => <AutomationsSection automations={[]} nowUnixMs={NOW} error={null} />,
};

export const Unreadable: Story = {
  render: () => (
    <AutomationsSection
      automations={[]}
      nowUnixMs={NOW}
      error="permission denied: user not mapped to OS user"
    />
  ),
};
