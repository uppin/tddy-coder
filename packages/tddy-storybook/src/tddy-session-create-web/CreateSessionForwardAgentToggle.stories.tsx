import type { Meta, StoryObj } from "@storybook/react";
import { CreateSessionForwardAgentToggle } from "tddy-session-create-web";

/**
 * "Forward my SSH agent" on the New-session form (`#target-key` 2/3): offered for a derived host,
 * unchecked by default, and warning once ticked that the session's git over SSH then depends on this
 * computer staying awake.
 */
const meta: Meta<typeof CreateSessionForwardAgentToggle> = {
  title: "tddy-session-create-web/CreateSessionForwardAgentToggle",
  component: CreateSessionForwardAgentToggle,
  args: { setForwardSshAgent: () => {} },
  decorators: [
    (Story) => (
      <div style={{ maxWidth: 480, padding: 16 }}>
        <Story />
      </div>
    ),
  ],
};
export default meta;

type Story = StoryObj<typeof CreateSessionForwardAgentToggle>;

/** The default: the session uses the target's own ssh agent. */
export const Off: Story = { args: { forwardSshAgent: false } };

/** Ticked: this computer's agent is forwarded, and the form says what that costs. */
export const OnWithWarning: Story = { args: { forwardSshAgent: true } };
