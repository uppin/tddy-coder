import type { Meta, StoryObj } from "@storybook/react";
import { SessionStartView } from "tddy-session-web";
import { HandedOffStartsProvider, StartPassphraseProvider } from "tddy-session-create-web";

/**
 * A starting session's Progress tab (`#start-tab` 5/8): Progress active, Agent disabled until the
 * session is ready, the steps and log lines folded from the start task's tagged log on its host.
 * Mounted over the storybook port doubles, whose in-memory backend holds no such start, so the
 * view shows its no-longer-known state.
 */

function APassphrasePrompt({ instanceId }: { instanceId: string }) {
  return <div>Enter the passphrase for {instanceId}</div>;
}

const meta: Meta<typeof SessionStartView> = {
  title: "tddy-session-web/SessionStartView",
  component: SessionStartView,
  decorators: [
    (Story) => (
      <HandedOffStartsProvider>
        <StartPassphraseProvider prompt={APassphrasePrompt}>
          <div style={{ width: 720, height: 480, display: "flex" }}>
            <Story />
          </div>
        </StartPassphraseProvider>
      </HandedOffStartsProvider>
    ),
  ],
  args: {
    taskId: "task-1",
    host: "host-a",
    sessionToken: "story-token",
    onReady: () => undefined,
    onDismissed: () => undefined,
  },
};

export default meta;

type Story = StoryObj<typeof SessionStartView>;

export const UnknownStart: Story = {};
