import type { Meta, StoryObj } from "@storybook/react";
import type { ReactElement } from "react";
import { OrchestratorComposer } from "tddy-session-create-web";
import { aDaemonWorld, inDaemonWorld, PROJECT_TDDY, WORKSTATION, type DaemonWorldOptions } from "./fixtures/daemonWorld";

/**
 * The **orchestrator composer** a project header's "+" opens (`/sessions/project/:projectId/new`),
 * against the daemon world of `fixtures/daemonWorld.tsx`. Its session type is not a control: it is
 * the first agent the host serves that declares `project_home_main` (Claude Code today).
 */

interface ComposerStoryArgs {
  world: DaemonWorldOptions;
  /** Render with no daemon connection at all — the host-not-connected text. */
  disconnected?: boolean;
}

const PANE = (
  <div style={{ height: 600, display: "flex", flexDirection: "column" }}>
    <OrchestratorComposer projectId={PROJECT_TDDY} daemonInstanceId={WORKSTATION} sessionToken="story-token" onStarted={() => {}} />
  </div>
);

function renderComposer({ world, disconnected }: ComposerStoryArgs): ReactElement {
  // Disconnected: the preview's default world, whose hosts serve nothing the composer can use.
  return disconnected ? PANE : inDaemonWorld(PANE, aDaemonWorld(world));
}

const meta: Meta<ComposerStoryArgs> = {
  title: "tddy-session-create-web/OrchestratorComposer",
  render: renderComposer,
  args: { world: {} },
};

export default meta;

type Story = StoryObj<ComposerStoryArgs>;

/** Claude Code served: model, effort, provider account, host and attachments under the box. */
export const Ready: Story = {};

/** The project saved orchestrator defaults on this host (settings pane): they pre-fill the controls. */
export const SavedDefaults: Story = {
  args: {
    world: {
      projectRow: { orchestratorDefaults: { model: "sonnet", effort: "high", providerAccountId: "acct-bedrock" } as never },
    },
  },
};

/** The host serves only agents that cannot be held read-only (Codex, Cursor): Send stays disabled. */
export const NoMainCapableAgent: Story = { args: { world: { agents: ["codex", "cursor"] } } };

/** `ListAgents` has not answered yet. */
export const LoadingAgents: Story = { args: { world: { agentsPending: true } } };

/** The daemon refuses the start; the reason shows under the box once Send is pressed. */
export const StartRefused: Story = {
  args: { world: { startRefusal: "orchestrator refused: the project's home worktree is held by another session" } },
};

/** The preview's default world: what the old `Empty` story rendered. */
export const DefaultWorld: Story = { args: { disconnected: true } };
