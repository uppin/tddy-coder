import type { Meta, StoryObj } from "@storybook/react";
import type { ReactElement } from "react";
import { useDaemonClient } from "tddy-client-web";
import { AccountsService } from "tddy-client-web/gen/accounts_pb";
import { CatalogService } from "tddy-client-web/gen/catalog_pb";
import { ProjectService } from "tddy-client-web/gen/project_pb";
import { SessionFilesService } from "tddy-client-web/gen/session_files_pb";
import { SessionService } from "tddy-client-web/gen/session_pb";
import { WorktreeService } from "tddy-client-web/gen/worktree_pb";
import {
  CreateSessionPane,
  HandedOffStartsProvider,
  StartPassphraseProvider,
  type CreateSessionInitialValues,
  type CreateSessionProjectHome,
} from "tddy-session-create-web";
import { aDaemonWorld, inDaemonWorld, PROJECT_TDDY, WORKSTATION, type DaemonWorldOptions } from "./fixtures/daemonWorld";

/**
 * The **New-session form** (`/sessions/new`) as it renders today, against a daemon world serving
 * Claude Code, Codex and Cursor with their specs' current metadata (`fixtures/daemonWorld.tsx`).
 * One story per session type the form offers, its main variant, and its loading, empty and error
 * states — the baseline the unified launcher (n34) is designed against.
 */

interface PaneStoryArgs {
  world: DaemonWorldOptions;
  initialValues?: CreateSessionInitialValues;
  projectHome?: CreateSessionProjectHome;
}

/** The form with clients from the selected daemon, as `SessionMainPane` hands them. */
function PaneWithDaemonClients({ initialValues, projectHome }: Omit<PaneStoryArgs, "world">): ReactElement | null {
  const client = useDaemonClient(SessionService);
  const projectClient = useDaemonClient(ProjectService);
  const catalogClient = useDaemonClient(CatalogService);
  const accountsClient = useDaemonClient(AccountsService);
  const sessionFilesClient = useDaemonClient(SessionFilesService);
  const worktreeClient = useDaemonClient(WorktreeService);
  if (!client || !projectClient || !catalogClient || !sessionFilesClient || !worktreeClient) return null;
  return (
    <CreateSessionPane
      client={client}
      projectClient={projectClient}
      catalogClient={catalogClient}
      accountsClient={accountsClient ?? undefined}
      sessionFilesClient={sessionFilesClient}
      worktreeClient={worktreeClient}
      sessionToken="story-token"
      onCancel={() => {}}
      onCreated={() => {}}
      onHandedOff={() => {}}
      initialValues={initialValues}
      projectHome={projectHome}
    />
  );
}

/** Stories never clone, so the passphrase slot renders nothing. */
const NoPassphrasePrompt = () => null;

function renderPane({ world, initialValues, projectHome }: PaneStoryArgs): ReactElement {
  return inDaemonWorld(
    <HandedOffStartsProvider>
      <StartPassphraseProvider prompt={NoPassphrasePrompt}>
        <div style={{ height: 900, width: 560, display: "flex", flexDirection: "column" }}>
          <PaneWithDaemonClients initialValues={initialValues} projectHome={projectHome} />
        </div>
      </StartPassphraseProvider>
    </HandedOffStartsProvider>,
    aDaemonWorld(world),
  );
}

const meta: Meta<PaneStoryArgs> = {
  title: "tddy-session-create-web/CreateSessionPane",
  render: renderPane,
  args: { world: {}, initialValues: { projectId: PROJECT_TDDY, daemonInstanceId: WORKSTATION } },
};

export default meta;

type Story = StoryObj<PaneStoryArgs>;

/** The form's first type: a tddy-coder workflow (`tool`) session. */
export const ToolWorkflow: Story = {};

/** A Claude Code CLI session: model, effort, permission mode, placement, orchestrator switch. */
export const ClaudeCode: Story = {
  args: { initialValues: { projectId: PROJECT_TDDY, daemonInstanceId: WORKSTATION, sessionType: "claude-cli" } },
};

/** A Codex CLI session: the spec binds no model, permission or placement param. */
export const Codex: Story = {
  args: { initialValues: { projectId: PROJECT_TDDY, daemonInstanceId: WORKSTATION, sessionType: "codex-cli" } },
};

/** A Cursor CLI session. Its model list is the spec's today — Composer, a GPT and a Claude model. */
export const Cursor: Story = {
  args: { initialValues: { projectId: PROJECT_TDDY, daemonInstanceId: WORKSTATION, sessionType: "cursor-cli" } },
};

/** The main variant (project settings → Set up main): only main-capable types selectable. */
export const ProjectMain: Story = {
  args: {
    initialValues: { projectId: PROJECT_TDDY, daemonInstanceId: WORKSTATION, sessionType: "claude-cli" },
    projectHome: { projectId: PROJECT_TDDY, daemonInstanceId: WORKSTATION, onStart: async () => {} },
  },
};

/** `ListAgents` has not answered yet. */
export const LoadingAgents: Story = { args: { world: { agentsPending: true } } };

/** The host serves no coding agent: only the workflow type is left. */
export const NoCodingAgents: Story = { args: { world: { agents: [] } } };

/** `ListAgents` failed. */
export const AgentsUnavailable: Story = {
  args: { world: { agentsFailure: "catalog unavailable: daemon is restarting" } },
};
